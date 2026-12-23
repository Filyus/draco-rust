use crate::geometry::KHR_GAUSSIAN_SPLATTING_PREFIX;
use crate::{Error, Import, Result};
use draco_core::{
    encoder_buffer::EncoderBuffer,
    encoder_options::EncoderOptions,
    mesh_encoder::{EncodedAttributeInfo, EncodedMeshInfo, MeshEncoder},
};

#[cfg(test)]
mod position_bounds_tests;
#[cfg(test)]
mod quantization_tests;
mod resource_compaction;
mod splat_quantization;

use resource_compaction::compact_draco_only_resources;
use splat_quantization::set_quantization_options;
pub use splat_quantization::{
    GaussianSplatQuantization, PositionQuantizationGrid, QuantizationBits,
    ShCoefficientQuantization, ShQuantization,
};

/// How the exported primitive exposes its Draco payload.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CompressionMode {
    /// Keep an ordinary-accessor copy for readers without Draco. The extension
    /// is listed in `extensionsUsed`, never `extensionsRequired`.
    ///
    /// The copy is the decoded stream, since both readers share the accessors.
    /// Source accessors stay, as other primitives may reference them.
    Fallback,
    /// Require Draco and remove ordinary geometry payloads owned solely by
    /// the transformed primitive.
    #[default]
    DracoOnly,
}

fn add_extension_name(root: &mut crate::JsonValue, field: &str, name: &str) -> Result<()> {
    if root.get(field).is_none() {
        root[field] = crate::JsonValue::Array(Vec::new());
    }
    let list = root[field]
        .as_array_mut()
        .ok_or_else(|| Error::Validation(vec![format!("{field} is not an array")]))?;
    if !list.iter().any(|value| value.as_str() == Some(name)) {
        list.push(crate::JsonValue::from(name));
    }
    Ok(())
}

/// Points the primitive at copies of its accessors laid out for the Draco
/// stream, and says which accessor each copy replaces.
fn detach_draco_only_accessors(
    root: &mut crate::JsonValue,
    mesh_index: usize,
    primitive_index: usize,
    mapping: &[(String, u32)],
    layout: &DracoGeometryLayout,
) -> Result<Vec<(usize, usize)>> {
    let mut replaced = Vec::new();
    if mapping.len() != layout.attributes.len() {
        return Err(Error::Extension(
            "decoded Draco attributes do not match the extension".into(),
        ));
    }
    for ((semantic, _), attribute) in mapping.iter().zip(&layout.attributes) {
        let source = root["meshes"][mesh_index]["primitives"][primitive_index]["attributes"]
            [semantic.as_str()]
        .as_u64()
        .and_then(|value| usize::try_from(value).ok())
        .ok_or_else(|| Error::Extension(format!("Draco attribute {semantic} has no accessor")))?;
        let accessor = clone_accessor(root, source)?;
        replaced.push((source, accessor));
        root["meshes"][mesh_index]["primitives"][primitive_index]["attributes"]
            [semantic.as_str()] = crate::JsonValue::from(accessor as u64);
        set_draco_accessor_layout(
            root,
            accessor,
            layout.points,
            attribute.components,
            attribute.component_type,
            attribute.position_bounds.as_ref(),
        )?;
    }

    // A point cloud has no faces, so there is no index accessor to detach --
    // and one the source primitive did carry, whose points the encode
    // gathered, must go: it names a bufferView the compressed primitive has
    // no use for, and a count the stream's points may not match. The
    // fallback's own rewrite drops it the same way.
    if layout.point_cloud {
        let primitive = &mut root["meshes"][mesh_index]["primitives"][primitive_index];
        if let Some(entries) = primitive.as_object_mut() {
            entries.retain(|(name, _)| name != "indices");
        }
        return Ok(replaced);
    }

    let source = root["meshes"][mesh_index]["primitives"][primitive_index]
        .get("indices")
        .and_then(crate::JsonValue::as_u64)
        .and_then(|value| usize::try_from(value).ok());
    let accessor = match source {
        Some(source) => {
            let accessor = clone_accessor(root, source)?;
            replaced.push((source, accessor));
            accessor
        }
        None => {
            let accessors = root["accessors"]
                .as_array_mut()
                .ok_or_else(|| Error::Validation(vec!["accessors is not an array".into()]))?;
            let index = accessors.len();
            accessors.push(crate::JsonValue::Object(Vec::new()));
            index
        }
    };
    root["meshes"][mesh_index]["primitives"][primitive_index]["indices"] =
        crate::JsonValue::from(accessor as u64);
    set_draco_accessor_layout(
        root,
        accessor,
        layout.index_count,
        1,
        crate::ComponentType::U32,
        None,
    )?;
    Ok(replaced)
}

/// What one encoded attribute's accessor has to declare.
#[derive(Clone)]
pub(crate) struct DracoAttributeLayout {
    pub(crate) components: u8,
    pub(crate) component_type: crate::ComponentType,
    pub(crate) position_bounds: Option<(Vec<f64>, Vec<f64>)>,
}

/// What the accessors of an encoded primitive declare, from the encoder's
/// report: the spec requires them to "match the decompressed data".
pub(crate) struct DracoGeometryLayout {
    /// Whether the payload is a point cloud, which has no indices to detach.
    pub(crate) point_cloud: bool,
    pub(crate) points: usize,
    pub(crate) index_count: usize,
    /// In the order of the extension's attribute map.
    pub(crate) attributes: Vec<DracoAttributeLayout>,
}

impl DracoGeometryLayout {
    pub(crate) fn from_encoded_info(
        info: &EncodedMeshInfo,
        mapping: &[(String, u32)],
    ) -> Result<Self> {
        let attributes = mapping
            .iter()
            .map(|(semantic, unique_id)| {
                let attribute = info
                    .attributes
                    .iter()
                    .find(|attribute| attribute.unique_id == *unique_id)
                    .ok_or_else(|| {
                        Error::Extension(format!("encoded Draco attribute {unique_id} is missing"))
                    })?;
                let position_bounds = if semantic == "POSITION" {
                    Some((
                        attribute.position_min.clone().ok_or_else(|| {
                            Error::Extension("encoded POSITION min bounds are missing".into())
                        })?,
                        attribute.position_max.clone().ok_or_else(|| {
                            Error::Extension("encoded POSITION max bounds are missing".into())
                        })?,
                    ))
                } else {
                    None
                };
                // glTF requires POSITION bounds and requires them finite, and
                // an unquantized stream carries whatever floats it was given.
                if position_bounds
                    .as_ref()
                    .is_some_and(|(min, max)| min.iter().chain(max).any(|bound| !bound.is_finite()))
                {
                    return Err(Error::Extension(
                        "POSITION holds values that are not finite, which glTF bounds cannot state"
                            .into(),
                    ));
                }
                Ok(DracoAttributeLayout {
                    components: attribute.num_components,
                    component_type: gltf20_component_type(
                        crate::packed::component_type_for_data_type(attribute.data_type)?,
                    )?,
                    position_bounds,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        let index_count = info
            .num_encoded_faces
            .checked_mul(3)
            .ok_or_else(|| Error::ResourceLimit("encoded index count overflows".into()))?;
        Ok(Self {
            point_cloud: false,
            points: info.num_encoded_points,
            index_count,
            attributes,
        })
    }

    /// The layout of a point-cloud encode, from its own decoded stream.
    ///
    /// A point cloud's encoder reports no POSITION bounds -- the kd-tree coder
    /// reports no per-attribute anything -- so the accessors are declared from
    /// what the stream decodes to, which is what the spec asks them to match
    /// anyway. The decode behind this is of the stream this crate just wrote,
    /// under permissive limits, and the caller checks its point count against
    /// what the encoder reported.
    pub(crate) fn from_decoded_point_cloud(
        decoded: &draco_core::Mesh,
        mapping: &[(String, u32)],
    ) -> Result<Self> {
        let attributes = mapping
            .iter()
            .map(|(semantic, unique_id)| {
                let attribute = decoded.attribute_by_unique_id(*unique_id).ok_or_else(|| {
                    Error::Extension(format!("decoded Draco attribute {unique_id} is missing"))
                })?;
                let position_bounds = if semantic == "POSITION" {
                    Some(decoded_position_bounds(attribute, decoded.num_points())?)
                } else {
                    None
                };
                if position_bounds
                    .as_ref()
                    .is_some_and(|(min, max)| min.iter().chain(max).any(|bound| !bound.is_finite()))
                {
                    return Err(Error::Extension(
                        "POSITION holds values that are not finite, which glTF bounds cannot state"
                            .into(),
                    ));
                }
                Ok(DracoAttributeLayout {
                    components: attribute.num_components(),
                    component_type: gltf20_component_type(
                        crate::packed::component_type_for_data_type(attribute.data_type())?,
                    )?,
                    position_bounds,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(Self {
            point_cloud: true,
            points: decoded.num_points(),
            index_count: 0,
            attributes,
        })
    }
}

/// POSITION's bounds as its accessor declares them, from a decoded attribute.
fn decoded_position_bounds(
    attribute: &draco_core::PointAttribute,
    points: usize,
) -> Result<(Vec<f64>, Vec<f64>)> {
    match packed_f32_vec3_bounds(attribute, points) {
        Some(bounds) => Ok(bounds),
        None => general_position_bounds(attribute, points),
    }
}

/// The bounds of the shape a decoded POSITION almost always has -- three
/// `Float32` components packed point after point -- in one pass over the
/// bytes, without the per-component type dispatch and offset arithmetic of
/// [`general_position_bounds`]. `None` for any other shape, and for a buffer
/// too short to hold `points` values, which the general pass reports.
///
/// The comparisons run on `f32` and widen afterwards: widening is exact and
/// monotonic, so the result is the general pass's, value for value.
fn packed_f32_vec3_bounds(
    attribute: &draco_core::PointAttribute,
    points: usize,
) -> Option<(Vec<f64>, Vec<f64>)> {
    if attribute.data_type() != draco_core::DataType::Float32
        || attribute.num_components() != 3
        || attribute.byte_stride() != 12
        || !attribute.is_mapping_identity()
    {
        return None;
    }
    let data = attribute.buffer().data().get(..points.checked_mul(12)?)?;
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    for value in data.as_chunks::<12>().0 {
        for component in 0..3 {
            let bytes = &value[component * 4..component * 4 + 4];
            let value = f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
            min[component] = min[component].min(value);
            max[component] = max[component].max(value);
        }
    }
    Some((min.map(f64::from).to_vec(), max.map(f64::from).to_vec()))
}

/// POSITION's bounds read a component at a time, through the point map, for
/// any component type and layout.
fn general_position_bounds(
    attribute: &draco_core::PointAttribute,
    points: usize,
) -> Result<(Vec<f64>, Vec<f64>)> {
    let components = usize::from(attribute.num_components());
    let stride = usize::try_from(attribute.byte_stride())
        .map_err(|_| Error::Extension("decoded POSITION stride is invalid".into()))?;
    let width = attribute.data_type().byte_length();
    let data = attribute.buffer().data();
    let mut min = vec![f64::INFINITY; components];
    let mut max = vec![f64::NEG_INFINITY; components];
    for point in 0..points {
        let value_index = attribute
            .mapped_index(draco_core::PointIndex(point as u32))
            .0 as usize;
        for component in 0..components {
            let start = value_index
                .checked_mul(stride)
                .and_then(|start| start.checked_add(component * width))
                .ok_or_else(|| Error::Extension("decoded POSITION is out of bounds".into()))?;
            let bytes = start
                .checked_add(width)
                .and_then(|end| data.get(start..end))
                .ok_or_else(|| Error::Extension("decoded POSITION is truncated".into()))?;
            let value = scalar_as_f64(attribute.data_type(), bytes)?;
            min[component] = min[component].min(value);
            max[component] = max[component].max(value);
        }
    }
    Ok((min, max))
}

/// One component as a double, which every Draco type fits without loss.
fn scalar_as_f64(data_type: draco_core::DataType, bytes: &[u8]) -> Result<f64> {
    use draco_core::DataType as Dt;
    fn array<const N: usize>(bytes: &[u8]) -> Result<[u8; N]> {
        crate::byte_reader::array(bytes)
            .ok_or_else(|| Error::Extension("decoded POSITION scalar has invalid width".into()))
    }
    let value = match data_type {
        Dt::Int8 => i8::from_le_bytes(array::<1>(bytes)?) as f64,
        Dt::Uint8 | Dt::Bool => u8::from_le_bytes(array::<1>(bytes)?) as f64,
        Dt::Int16 => i16::from_le_bytes(array::<2>(bytes)?) as f64,
        Dt::Uint16 => u16::from_le_bytes(array::<2>(bytes)?) as f64,
        Dt::Int32 => i32::from_le_bytes(array::<4>(bytes)?) as f64,
        Dt::Uint32 => u32::from_le_bytes(array::<4>(bytes)?) as f64,
        Dt::Int64 => i64::from_le_bytes(array::<8>(bytes)?) as f64,
        Dt::Uint64 => u64::from_le_bytes(array::<8>(bytes)?) as f64,
        Dt::Float32 => f32::from_le_bytes(array::<4>(bytes)?) as f64,
        Dt::Float64 => f64::from_le_bytes(array::<8>(bytes)?),
        Dt::Invalid => 0.0,
    };
    Ok(value)
}

/// A primitive encoded, with what its accessors declare.
pub(crate) struct EncodedPrimitive {
    pub(crate) bytes: Vec<u8>,
    /// `(numeric Draco method, speed)` the encoder settled on, for the report.
    pub(crate) encoding: (i32, i32),
    /// The per-attribute report, for the prediction summary. Empty where the
    /// encoder has no per-attribute choice to report -- the kd-tree point-cloud
    /// coder encodes every attribute through one coder.
    pub(crate) attributes: Vec<EncodedAttributeInfo>,
    /// `(glTF semantic, Draco unique id)`, the extension's attribute map.
    pub(crate) mapping: Vec<(String, u32)>,
    pub(crate) layout: DracoGeometryLayout,
}

/// Encodes a mesh built by `decode_geometry`.
pub(crate) fn encode_primitive(
    mesh: draco_core::Mesh,
    mapping: Vec<(String, u32)>,
    options: &CompressionOptions,
) -> Result<EncodedPrimitive> {
    let (bytes, info) = encode_draco_mesh(mesh, &mapping, options)?;
    let layout = DracoGeometryLayout::from_encoded_info(&info, &mapping)?;
    Ok(EncodedPrimitive {
        encoding: (info.encoding_method, info.speed),
        attributes: info.attributes,
        bytes,
        mapping,
        layout,
    })
}

/// Encodes a `POINTS` primitive's geometry through Draco's point-cloud coder.
///
/// The mesh carries no faces -- `decode_geometry` built it from a mode-0
/// primitive -- and `mesh.into_point_cloud` drops what it does not have, so
/// the same builder feeds both coders. The layout is declared from what the
/// stream decodes back to, not from an encoder report: the kd-tree coder has
/// no per-attribute report and neither coder reports POSITION bounds, and the
/// spec asks the accessors to match the decoded data anyway.
pub(crate) fn encode_point_cloud_primitive(
    mesh: draco_core::Mesh,
    mapping: Vec<(String, u32)>,
    options: &CompressionOptions,
) -> Result<EncodedPrimitive> {
    let num_points = mesh.num_points();
    let (bytes, info) = encode_draco_point_cloud(mesh, &mapping, options)?;
    let decoded = crate::draco_primitive::decode_payload(
        &bytes,
        &crate::DracoDecodeOptions::default().with_limits(draco_core::DecodeLimits::permissive()),
    )?;
    if decoded.num_points() != num_points {
        return Err(Error::Extension(format!(
            "Draco point-cloud encoder reported {num_points} points, its stream decodes to {}",
            decoded.num_points()
        )));
    }
    let layout = DracoGeometryLayout::from_decoded_point_cloud(&decoded, &mapping)?;
    Ok(EncodedPrimitive {
        encoding: (info.encoding_method, info.speed),
        attributes: info.attributes,
        bytes,
        mapping,
        layout,
    })
}

/// Encodes the built geometry through Draco's point-cloud coder.
///
/// Both paths resolve quantization against the glTF attribute mapping. The
/// three point-cloud options are read from
/// [`CompressionOptions`], which leaves them unset for a mesh encode: they
/// name a point order and a prediction search the mesh coder does not take.
fn encode_draco_point_cloud(
    mesh: draco_core::Mesh,
    mapping: &[(String, u32)],
    options: &CompressionOptions,
) -> Result<(Vec<u8>, draco_core::EncodedPointCloudInfo)> {
    use draco_core::point_cloud_encoder::PointCloudEncoder;

    let mut settings = EncoderOptions::new();
    settings.set_global_int("encoding_speed", options.encoding_speed as i32);
    settings.set_global_int("decoding_speed", options.decoding_speed as i32);
    let is_gaussian_splat = mapping
        .iter()
        .any(|(semantic, _)| semantic.starts_with(KHR_GAUSSIAN_SPLATTING_PREFIX));
    // The caller-facing method convention is the mesh one -- 1 sequential,
    // 2 the connectivity coder -- and a point cloud has no connectivity, so 2
    // lands on the kd-tree coder, the other thing the choice is between.
    // Gaussian splats carry many attributes with differing bit budgets, where
    // the kd-tree coder's shared bit depth inflates the stream, so auto mode
    // defaults them to sequential.
    match options.encoding_method {
        1 => settings.set_encoding_method(0), // force sequential
        2 => settings.set_encoding_method(1), // force kd-tree
        0 if is_gaussian_splat => settings.set_encoding_method(0),
        _ => {}
    }
    set_quantization_options(&mut settings, &mesh, mapping, options)?;
    if options.encoding_method == 2
        && options.gaussian_splat_quantization.rotation_bits.is_none()
        && mapping.iter().any(|(semantic, id)| {
            semantic == "KHR_gaussian_splatting:ROTATION"
                && mesh
                    .attribute_by_unique_id(*id)
                    .is_some_and(|attribute| attribute.data_type() == draco_core::DataType::Float32)
        })
    {
        return Err(Error::Extension(
            "kd-tree requires quantized float attributes; Gaussian splat ROTATION must retain its precision unless rotation_bits is set. Use auto, sequential, or set rotation_bits".into(),
        ));
    }
    settings.set_prediction_search(options.prediction_search);
    settings.set_spatial_point_order(options.spatial_point_order);
    settings.set_point_order_search(options.point_order_search);

    let mut encoder = PointCloudEncoder::new();
    encoder.set_point_cloud(mesh.into_point_cloud());
    let mut output = EncoderBuffer::new();
    encoder
        .encode(&settings, &mut output)
        .map_err(|error| Error::Extension(error.to_string()))?;
    let bytes = output.data().to_vec();
    let info = encoder
        .encoded_point_cloud_info()
        .cloned()
        .ok_or_else(|| Error::Extension("the point-cloud encoder reported nothing".into()))?;
    Ok((bytes, info))
}

/// Decodes a stream just encoded, for callers that need the data (a fallback
/// copy, the morph-target order check), and holds the encoder's report to it.
pub(crate) fn decode_encoded(
    bytes: &[u8],
    mapping: &[(String, u32)],
    reported: (usize, usize),
    normalized: &[(String, bool)],
    mode: crate::PrimitiveMode,
) -> Result<crate::PackedGeometry> {
    // Our own stream: the limits for hostile input do not apply.
    let mesh = crate::draco_primitive::decode_payload(
        bytes,
        &crate::DracoDecodeOptions::default().with_limits(draco_core::DecodeLimits::permissive()),
    )?;
    let decoded = crate::PackedGeometry::from_draco_mesh_with_attributes(
        &mesh,
        mapping,
        &|semantic| {
            // The last entry for a semantic wins, as it would in a map built
            // from the same list.
            normalized
                .iter()
                .rev()
                .find(|(name, _)| name == semantic)
                .map(|(_, normalized)| *normalized)
        },
        Vec::new(),
        mode,
    )?;
    let index_count = decoded.indices().map_or(0, crate::PackedIndices::count);
    if (decoded.vertex_count(), index_count) != reported {
        return Err(Error::Extension(format!(
            "Draco encoder reported {} points and {} indices, its stream decodes to {} and {}",
            reported.0,
            reported.1,
            decoded.vertex_count(),
            index_count
        )));
    }
    Ok(decoded)
}

/// Whether every vertex of `source` decodes at its own index, within the
/// position quantization.
pub(crate) fn keeps_vertex_order(
    source: &crate::PackedGeometry,
    decoded: &crate::PackedGeometry,
    position_bits: Option<u8>,
) -> bool {
    let position = |geometry: &crate::PackedGeometry| {
        geometry
            .attributes()
            .iter()
            .find(|attribute| attribute.semantic() == "POSITION")
            .filter(|attribute| attribute.component_type() == crate::ComponentType::F32)
            .map(|attribute| {
                attribute
                    .bytes()
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|v| f32::from_le_bytes(*v))
                    .collect::<Vec<_>>()
            })
    };
    let (Some(source), Some(decoded)) = (position(source), position(decoded)) else {
        return false;
    };
    if source.len() != decoded.len() {
        return false;
    }
    // One quantization step over the largest extent bounds every coordinate.
    let tolerance = match position_bits {
        None => 0.0,
        Some(bits) => {
            let mut min = [f32::INFINITY; 3];
            let mut max = [f32::NEG_INFINITY; 3];
            for vertex in source.as_chunks::<3>().0 {
                for axis in 0..3 {
                    min[axis] = min[axis].min(vertex[axis]);
                    max[axis] = max[axis].max(vertex[axis]);
                }
            }
            let extent = (0..3).map(|axis| max[axis] - min[axis]).fold(0.0, f32::max);
            let steps = ((1u64 << bits.min(31)) - 1).max(1) as f32;
            extent / steps * 1.01
        }
    };
    source
        .iter()
        .zip(&decoded)
        .all(|(source, decoded)| (source - decoded).abs() <= tolerance)
}

fn clone_accessor(root: &mut crate::JsonValue, source: usize) -> Result<usize> {
    let accessors = root["accessors"]
        .as_array_mut()
        .ok_or_else(|| Error::Validation(vec!["accessors is not an array".into()]))?;
    let source = accessors
        .get(source)
        .cloned()
        .ok_or_else(|| Error::Extension("Draco accessor out of range".into()))?;
    let index = accessors.len();
    accessors.push(source);
    Ok(index)
}

fn set_draco_accessor_layout(
    root: &mut crate::JsonValue,
    index: usize,
    count: usize,
    components: u8,
    component_type: crate::ComponentType,
    position_bounds: Option<&(Vec<f64>, Vec<f64>)>,
) -> Result<()> {
    let component_type = gltf20_component_type(component_type)?.to_gltf();
    let accessor_type = match components {
        1 => "SCALAR",
        2 => "VEC2",
        3 => "VEC3",
        4 => "VEC4",
        _ => {
            return Err(Error::Extension(format!(
                "Draco attribute component count {components} cannot be represented by glTF"
            )))
        }
    };
    let accessor = root["accessors"]
        .as_array_mut()
        .and_then(|values| values.get_mut(index))
        .ok_or_else(|| Error::Extension("Draco accessor out of range".into()))?;
    accessor["count"] = crate::JsonValue::from(count);
    accessor["componentType"] = crate::JsonValue::from(component_type as u64);
    accessor["type"] = crate::JsonValue::from(accessor_type);
    if let Some(object) = accessor.as_object_mut() {
        object.retain(|(name, _)| {
            !matches!(
                name.as_str(),
                "bufferView" | "byteOffset" | "sparse" | "min" | "max"
            )
        });
    }
    if let Some((min, max)) = position_bounds {
        accessor["min"] = crate::JsonValue::Array(
            min.iter()
                .map(|value| crate::JsonValue::Number(crate::writer::finite_float_lexeme(*value)))
                .collect(),
        );
        accessor["max"] = crate::JsonValue::Array(
            max.iter()
                .map(|value| crate::JsonValue::Number(crate::writer::finite_float_lexeme(*value)))
                .collect(),
        );
    }
    Ok(())
}

/// Refuses a component type glTF 2.0 cannot declare.
pub(crate) fn gltf20_component_type(
    component_type: crate::ComponentType,
) -> Result<crate::ComponentType> {
    match component_type {
        crate::ComponentType::I8
        | crate::ComponentType::U8
        | crate::ComponentType::I16
        | crate::ComponentType::U16
        | crate::ComponentType::U32
        | crate::ComponentType::F32 => Ok(component_type),
        other => Err(Error::Extension(format!(
            "Draco attribute type {other:?} cannot be represented by glTF 2.0"
        ))),
    }
}

/// Controls document-preserving Draco compression.
///
/// [`CompressionMode::DracoOnly`] is the default: it requires the Draco
/// extension and removes raw geometry owned only by the compressed primitive.
/// Use [`CompressionMode::Fallback`] when non-Draco readers must retain the
/// original accessors.
///
/// ```
/// # use draco_gltf::{CompressionMode, CompressionOptions};
/// let mut options = CompressionOptions::default();
/// options.mode = CompressionMode::Fallback;
/// assert_eq!(options.mode, CompressionMode::Fallback);
/// ```
#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub struct CompressionOptions {
    /// Draco encoder speed in the range accepted by `draco-core`.
    pub encoding_speed: u8,
    /// Draco decoder speed hint in the range accepted by `draco-core`.
    pub decoding_speed: u8,
    /// Whether output requires Draco or retains ordinary geometry as fallback.
    pub mode: CompressionMode,
    /// Maximum number of resolved binary bytes permitted after compression.
    /// The limit includes retained fallback data and four-byte padding.
    pub max_output_bytes: Option<usize>,
    /// Quantization applied per attribute type, or `None` to leave an attribute
    /// in its original floating-point form.
    ///
    /// Without quantization an attribute never reaches Draco's integer coder,
    /// so no prediction scheme runs on it and the entropy stage has nothing to
    /// work with -- a compressed primitive stays close to its uncompressed size
    /// and the encoding speed stops making any difference to it. `None` is the
    /// default so that existing callers keep the bytes they already produce;
    /// anything writing assets for delivery wants values here.
    pub quantization: QuantizationBits,
    /// Overrides the type-wide `generic` bit count for Gaussian splat rotation,
    /// scale, opacity and SH. By default, Float32 rotation and integer splat
    /// accessors retain their precision; Float32 rotation can be quantized
    /// explicitly via [`GaussianSplatQuantization::rotation_bits`]. These
    /// settings apply when [`Self::compress_splats`] or the legacy
    /// [`Self::allow_points`] option enables point-cloud compression.
    pub gaussian_splat_quantization: GaussianSplatQuantization,
    /// Explicit three-dimensional POSITION grid to use with
    /// [`QuantizationBits::position`]. When position quantization is enabled,
    /// `None` keeps Draco's data-derived grid.
    ///
    /// Reusing the same origin and range lets separately encoded primitives,
    /// such as adjacent tiles, share one quantization grid. The range must be
    /// finite and positive, and `quantization.position` must specify 1..=30
    /// bits.
    pub position_quantization_grid: Option<PositionQuantizationGrid>,
    /// Forces the mesh connectivity coder, or picks automatically.
    ///
    /// `0` (the default) leaves the choice to `draco-core`'s own encoder,
    /// which without a forced method falls back to the C++ `ExpertEncoder`
    /// default: EdgeBreaker unless speed is 10. `1` forces sequential, `2`
    /// forces EdgeBreaker. This is the caller-facing convention rather than
    /// `EncoderOptions::set_encoding_method`'s own (`-1`/`0`/`1`) so that the
    /// value an omitted argument coerces to at every FFI boundary above this
    /// -- 0 -- already means "leave it alone" and cannot be mistaken for a
    /// forced choice.
    ///
    /// On a `POINTS` primitive the same two values pick between the point
    /// cloud's own coders instead: `1` forces the sequential coder, `2` the
    /// kd-tree one. There is no EdgeBreaker for a cloud to force.
    /// `KHR_gaussian_splatting` point clouds default to sequential in auto
    /// mode. Forcing kd-tree on a cloud with an unquantized Float32 splat
    /// rotation returns an error unless
    /// [`GaussianSplatQuantization::rotation_bits`] is set.
    pub encoding_method: i32,
    /// Compress `POINTS` using the experimental Draco splat extension.
    ///
    /// Document compression writes `TEST_gaussian_splatting_compression_draco`
    /// for `POINTS` declaring `KHR_gaussian_splatting`. Indexed input is
    /// expanded into points, including repeated indices. This requires
    /// [`CompressionMode::DracoOnly`] and works independently of
    /// [`Self::allow_points`].
    pub compress_splats: bool,
    /// Enable legacy `POINTS` compression for existing callers.
    ///
    /// This mode writes a point cloud under `KHR_draco_mesh_compression`,
    /// whose specification covers triangle primitives. Readers enforcing
    /// that restriction reject these files. For Gaussian splat documents,
    /// use [`Self::compress_splats`].
    pub allow_points: bool,
    /// Orders a point cloud's points along a Hilbert curve before they are
    /// written. Applies to compressed `POINTS` primitives. It reorders the
    /// decoded points and can make a file
    /// larger, when an attribute varies along the order the points came in.
    pub spatial_point_order: bool,
    /// Runs the order search before the points are written and keeps it only
    /// when the coder's own plan prices it under the order they came in. Read
    /// only when compressing a `POINTS` primitive. It
    /// costs encode time, and it reorders the decoded points when it fires.
    pub point_order_search: bool,
    /// Lets the point-cloud coder choose each attribute's prediction scheme by
    /// the estimated cost of the candidates rather than by the fixed rule. Read
    /// only when compressing a `POINTS` primitive. It
    /// costs encode time and nothing else, and every stream it can produce is
    /// one an ordinary decoder reads.
    pub prediction_search: bool,
}
impl Default for CompressionOptions {
    fn default() -> Self {
        Self {
            encoding_speed: 5,
            decoding_speed: 5,
            mode: CompressionMode::DracoOnly,
            max_output_bytes: None,
            quantization: QuantizationBits::default(),
            gaussian_splat_quantization: GaussianSplatQuantization::default(),
            position_quantization_grid: None,
            encoding_method: 0,
            allow_points: false,
            compress_splats: false,
            spatial_point_order: false,
            point_order_search: false,
            prediction_search: false,
        }
    }
}

#[derive(Clone, Debug, Default)]
/// Measured result of one [`Import::compress_primitive`] operation.
pub struct CompressionReport {
    /// Export policy used for the transformed primitive.
    pub mode: CompressionMode,
    /// Number of primitives encoded by the operation.
    pub compressed_primitives: usize,
    /// Bytes in the newly encoded Draco payload.
    pub encoded_bytes: usize,
    /// Total resolved binary bytes before the transform.
    pub source_bytes: usize,
    /// Total resolved binary bytes after the transform.
    pub output_bytes: usize,
    /// Bytes removed from the resolved binary store; zero for a fallback that
    /// retains all ordinary geometry.
    pub reclaimed_bytes: usize,
    /// Numeric Draco method used in the payload. `0` is sequential. `1` is
    /// EdgeBreaker for a mesh or KD-tree for a point cloud.
    pub encoding_method: i32,
    /// Resolved Draco speed used by the encoder.
    pub encoding_speed: i32,
    /// The prediction schemes selected for the encoded attributes, formatted
    /// with their glTF semantic. Absent when no attribute reached the integer
    /// prediction path.
    pub prediction_scheme: Option<String>,
}

fn prediction_scheme_name(
    method: draco_core::prediction_scheme::PredictionSchemeMethod,
    transform: draco_core::prediction_scheme::PredictionSchemeTransformType,
) -> String {
    let method = match method {
        draco_core::prediction_scheme::PredictionSchemeMethod::None => "None",
        draco_core::prediction_scheme::PredictionSchemeMethod::Undefined => "Undefined",
        draco_core::prediction_scheme::PredictionSchemeMethod::Difference => "Difference",
        draco_core::prediction_scheme::PredictionSchemeMethod::MeshPredictionParallelogram => {
            "Parallelogram"
        }
        draco_core::prediction_scheme::PredictionSchemeMethod::MeshPredictionMultiParallelogram => {
            "Multi-parallelogram"
        }
        draco_core::prediction_scheme::PredictionSchemeMethod::MeshPredictionTexCoordsDeprecated => {
            "TexCoords (legacy)"
        }
        draco_core::prediction_scheme::PredictionSchemeMethod::MeshPredictionConstrainedMultiParallelogram => {
            "Constrained multi-parallelogram"
        }
        draco_core::prediction_scheme::PredictionSchemeMethod::MeshPredictionTexCoordsPortable => {
            "TexCoords"
        }
        draco_core::prediction_scheme::PredictionSchemeMethod::MeshPredictionGeometricNormal => {
            "Geometric normal"
        }
    };
    let transform = match transform {
        draco_core::prediction_scheme::PredictionSchemeTransformType::None => "None",
        draco_core::prediction_scheme::PredictionSchemeTransformType::Delta => "Delta",
        draco_core::prediction_scheme::PredictionSchemeTransformType::Wrap => "Wrap",
        draco_core::prediction_scheme::PredictionSchemeTransformType::NormalOctahedron => {
            "Normal octahedron"
        }
        draco_core::prediction_scheme::PredictionSchemeTransformType::NormalOctahedronCanonicalized => {
            "Canonicalized normal octahedron"
        }
        draco_core::prediction_scheme::PredictionSchemeTransformType::Parallelogram => {
            "Parallelogram"
        }
        draco_core::prediction_scheme::PredictionSchemeTransformType::TexCoordsPortable => {
            "TexCoords"
        }
        draco_core::prediction_scheme::PredictionSchemeTransformType::GeometricNormal => {
            "Geometric normal"
        }
        draco_core::prediction_scheme::PredictionSchemeTransformType::MultiParallelogram => {
            "Multi-parallelogram"
        }
        draco_core::prediction_scheme::PredictionSchemeTransformType::ConstrainedMultiParallelogram => {
            "Constrained multi-parallelogram"
        }
    };
    format!("{method} ({transform})")
}

fn prediction_summary(
    attributes: &[EncodedAttributeInfo],
    mapping: &[(String, u32)],
) -> Option<String> {
    let schemes: Vec<String> = mapping
        .iter()
        .filter_map(|(semantic, unique_id)| {
            let attribute = attributes
                .iter()
                .find(|attribute| attribute.unique_id == *unique_id)?;
            let (method, transform) = attribute.prediction?;
            Some(format!(
                "{semantic}: {}",
                prediction_scheme_name(method, transform)
            ))
        })
        .collect();
    (!schemes.is_empty()).then(|| schemes.join("; "))
}

/// Encodes an already decoded mesh to a raw Draco payload and its report.
pub(crate) fn encode_draco_mesh(
    mesh: draco_core::Mesh,
    mapping: &[(String, u32)],
    options: &CompressionOptions,
) -> Result<(Vec<u8>, EncodedMeshInfo)> {
    let mut settings = EncoderOptions::new();
    settings.set_global_int("encoding_speed", options.encoding_speed as i32);
    settings.set_global_int("decoding_speed", options.decoding_speed as i32);
    // Left untouched for "auto" (0): the encoder's own default, applied by
    // never calling this, is what every caller got before this field
    // existed and what `CompressionOptions::default()` still asks for.
    match options.encoding_method {
        1 => settings.set_encoding_method(0), // force sequential
        2 => settings.set_encoding_method(1), // force EdgeBreaker
        _ => {}
    }
    // Quantization is keyed by attribute id here, while the caller names
    // attribute types, so the mapping has to happen against the mesh that is
    // about to be encoded rather than in the options.
    set_quantization_options(&mut settings, &mesh, mapping, options)?;
    let mut encoder = MeshEncoder::new();
    encoder.set_mesh(mesh);
    let mut output = EncoderBuffer::new();
    // The extension needs the description, so this is the entry point that
    // derives it; plain `encode` would leave it uncomputed.
    let info = encoder
        .encode_with_info(&settings, &mut output)
        .map_err(|error| Error::Extension(error.to_string()))?;
    Ok((output.data().to_vec(), info))
}

// Validate batch splats from their final buffer views, one cloud at a time.
enum SplatCheck {
    Single(crate::PackedGeometry),
    Staged {
        mapping: Vec<(String, u32)>,
        normalized: Vec<(String, bool)>,
        counts: (usize, usize),
    },
}

struct Written {
    report: CompressionReport,
    replaced: Vec<(usize, usize)>,
    splat: Option<SplatCheck>,
}

struct Prepared {
    encoded: EncodedPrimitive,
    normalized: Vec<(String, bool)>,
    source_mode: u32,
    splats: bool,
    morph_fallback: Option<crate::PackedGeometry>,
}

fn decode_for_write(
    encoded: &EncodedPrimitive,
    normalized: &[(String, bool)],
) -> Result<crate::PackedGeometry> {
    decode_encoded(
        &encoded.bytes,
        &encoded.mapping,
        (encoded.layout.points, encoded.layout.index_count),
        normalized,
        if encoded.layout.point_cloud {
            crate::PrimitiveMode::Points
        } else {
            crate::PrimitiveMode::Triangles
        },
    )
}

impl Import {
    /// Compresses one ordinary triangle, triangle-strip or triangle-fan
    /// primitive atomically.
    ///
    /// A strip or fan is unwound into a triangle list before Draco ever sees
    /// it -- Draco's connectivity has no notion of either -- and the output
    /// primitive's `mode` is rewritten to `TRIANGLES` to say so truthfully.
    ///
    /// Accessors declare what the stream decodes to, as the spec requires. A
    /// primitive with morph targets is encoded sequentially and refused if its
    /// vertices move, or if `encoding_method` forces EdgeBreaker.
    ///
    /// The document and resolved resources are updated only after encoding,
    /// validation, reference remapping, and output-limit checks all succeed.
    /// In [`CompressionMode::DracoOnly`] the operation rejects extensions
    /// whose binary references cannot be remapped safely, including animation
    /// pointers into collections that the operation compacts.
    pub fn compress_primitive(
        &mut self,
        mesh: crate::MeshIndex,
        primitive: usize,
        options: CompressionOptions,
    ) -> Result<CompressionReport> {
        let location = crate::PrimitiveIndex::new(mesh, primitive);
        let source_bytes = self.compression_source_bytes()?;
        // Snapshot before reading a previously edited document. A read
        // rebuilds its tape, which the rollback copy need not duplicate.
        self.compression_transaction(|target| {
            let item = target.prepare_compression(location, options, true)?;
            let Written {
                mut report,
                replaced,
                splat,
            } = target.append_compressed(location, item, options, None)?;
            let output_bytes = target.finish_compression(
                options,
                &replaced,
                None,
                splat.map(|geometry| (location, geometry)),
            )?;
            report.set_totals(source_bytes, output_bytes);
            Ok(report)
        })
    }

    /// Compresses distinct ordinary primitives atomically, in the given order.
    /// An empty selection does nothing. A singleton has the same behavior as
    /// [`Self::compress_primitive`]. Larger selections validate the final scene
    /// once. Draco-only output compacts shared resources after the last write.
    ///
    /// One report per input describes its stream. The source, output and
    /// reclaimed byte counts in each are totals for the entire transaction,
    /// not additive. `max_output_bytes` bounds the final resolved buffers.
    /// The batch stages encoded streams and decoded morph fallbacks in
    /// memory. It decodes experimental splats one at a time for validation.
    pub fn compress_primitives(
        &mut self,
        locations: &[crate::PrimitiveIndex],
        options: CompressionOptions,
    ) -> Result<Vec<CompressionReport>> {
        if locations.is_empty() {
            return Ok(Vec::new());
        }
        if let &[location] = locations {
            return self
                .compress_primitive(location.mesh, location.primitive, options)
                .map(|report| vec![report]);
        }
        let source_bytes = self.compression_source_bytes()?;
        // Read from the unchanged source tape. Only morph targets need
        // decoded fallback geometry here for the vertex order check.
        let mut seen = std::collections::HashSet::new();
        let mut prepared = Vec::new();
        let mut payload = 0usize;
        for &location in locations {
            if !seen.insert(location) {
                return Err(Error::Extension("primitive selected more than once".into()));
            }
            let item = self.prepare_compression(location, options, prepared.is_empty())?;
            payload = payload
                .checked_add(item.encoded.bytes.len())
                .ok_or_else(|| Error::ResourceLimit("encoded size overflow".into()))?;
            if options
                .max_output_bytes
                .is_some_and(|limit| payload > limit)
            {
                return Err(Error::ResourceLimit(
                    "encoded payload exceeds output limit".into(),
                ));
            }
            prepared.push(item);
        }
        self.compression_transaction(|target| {
            let mut slots = crate::writer::RootSlots::default();
            let original_buffers = target.resources.buffers.len();
            let mut reports = Vec::with_capacity(locations.len());
            let mut replacements = Vec::new();
            let mut splats = Vec::new();
            for (&location, item) in locations.iter().zip(prepared) {
                let Written {
                    report,
                    replaced,
                    splat,
                } = target.append_compressed(
                    location,
                    item,
                    options,
                    Some((&mut slots, reports.is_empty())),
                )?;
                if let Some(geometry) = splat {
                    splats.push((location, geometry));
                }
                reports.push(report);
                // Both ID remappers take the first replacement for a source.
                // Reverse groups so the last primitive sharing that source wins,
                // while the first replacement within each group still wins.
                replacements.extend(replaced.into_iter().rev());
            }
            replacements.reverse();
            let output_bytes = target.finish_compression(
                options,
                &replacements,
                Some(original_buffers),
                splats,
            )?;
            for report in &mut reports {
                report.set_totals(source_bytes, output_bytes);
            }
            Ok(reports)
        })
    }

    fn compression_source_bytes(&self) -> Result<usize> {
        self.resources
            .buffers
            .iter()
            .try_fold(0usize, |total, buffer| {
                total
                    .checked_add(buffer.len())
                    .ok_or_else(|| Error::ResourceLimit("total source buffer size overflow".into()))
            })
    }

    fn compression_transaction<T>(
        &mut self,
        write: impl FnOnce(&mut Self) -> Result<T>,
    ) -> Result<T> {
        // Before compaction every write only appends buffers. The compacted
        // buffer stays private until all checks succeed.
        let checked = self.checked.clone();
        let declared = self.resources.buffers.len();
        let result = write(self);
        if result.is_err() {
            self.checked = checked;
            self.resources.buffers.truncate(declared);
        }
        result
    }

    fn prepare_compression(
        &self,
        location: crate::PrimitiveIndex,
        options: CompressionOptions,
        first: bool,
    ) -> Result<Prepared> {
        let crate::PrimitiveIndex { mesh, primitive } = location;
        let reference = self
            .document()
            .primitive(mesh, primitive)
            .ok_or_else(|| Error::Extension("primitive out of range".into()))?;
        self.ensure_transform_safe(reference)?;
        if first && options.mode == CompressionMode::DracoOnly {
            self.ensure_document_binary_transform_safe()?;
        }
        let source_mode = reference.mode();
        let points = source_mode == 0;
        let splats = points
            && options.compress_splats
            && (reference.extension(crate::splat_draco::BASE).is_some()
                || reference
                    .attribute_indices()
                    .any(|(name, _)| name.starts_with(KHR_GAUSSIAN_SPLATTING_PREFIX)));
        if splats {
            if reference
                .extension(crate::splat_draco::BASE)
                .and_then(crate::JsonRef::as_object)
                .is_none()
            {
                return Err(Error::Extension(
                    "experimental Draco splat compression requires KHR_gaussian_splatting".into(),
                ));
            }
            if options.mode != CompressionMode::DracoOnly {
                return Err(Error::Extension(
                    "experimental Draco splat compression requires DracoOnly".into(),
                ));
            }
        }
        if points {
            // A point cloud sits outside what the extension's own text
            // covers, so it is strictly opt-in; see `CompressionOptions::
            // allow_points`.
            if !options.allow_points && !splats {
                return Err(Error::Extension(format!(
                    "KHR_draco_mesh_compression encoding supports only TRIANGLES (4), \
                     TRIANGLE_STRIP (5) and TRIANGLE_FAN (6), not mode {source_mode}; \
                     use compress_splats for KHR_gaussian_splatting or allow_points for legacy POINTS output"
                )));
            }
            if reference.morph_targets().next().is_some() {
                return Err(Error::Extension(
                    "a primitive with morph targets cannot be point-cloud compressed: \
                     the point cloud carries no connectivity for the targets to ride on"
                        .into(),
                ));
            }
        } else if !matches!(source_mode, 4..=6) {
            return Err(Error::Extension(format!(
                "KHR_draco_mesh_compression encoding supports only TRIANGLES (4), \
                 TRIANGLE_STRIP (5) and TRIANGLE_FAN (6), not mode {source_mode}"
            )));
        }
        // Morph targets stay uncompressed and index vertices in place, and
        // EdgeBreaker renumbers vertices: encode sequentially, then check.
        let has_targets = reference.morph_targets().next().is_some();
        let mut options = options;
        if has_targets {
            if options.encoding_method == 2 {
                return Err(Error::Extension(
                    "a primitive with morph targets cannot be EdgeBreaker-encoded: \
                     EdgeBreaker reorders vertices and the targets index them in place"
                        .into(),
                ));
            }
            options.encoding_method = 1;
        }
        let normalized: Vec<(String, bool)> = reference
            .attribute_indices()
            .map(|(semantic, index)| {
                let normalized = self
                    .document()
                    .accessor(index)
                    .is_some_and(crate::Accessor::normalized);
                (semantic.to_owned(), normalized)
            })
            .collect();
        let (geometry, mapping) = self.decode_geometry_primitive(reference)?;
        let encoded = if points {
            encode_point_cloud_primitive(geometry, mapping, &options)?
        } else {
            encode_primitive(geometry, mapping, &options)?
        };
        let mut morph_fallback = None;
        if has_targets {
            let decoded = decode_for_write(&encoded, &normalized)?;
            let source = self.read_primitive(location)?;
            if !keeps_vertex_order(&source, &decoded, options.quantization.position) {
                return Err(Error::Extension(
                    "cannot compress a primitive with morph targets: Draco did not keep \
                     its vertices in order, and the targets would move the wrong ones"
                        .into(),
                ));
            }
            if options.mode == CompressionMode::Fallback {
                crate::writer::validate_morph_targets(self, reference, decoded.vertex_count())?;
                morph_fallback = Some(decoded);
            }
        }
        Ok(Prepared {
            encoded,
            normalized,
            source_mode,
            splats,
            morph_fallback,
        })
    }

    fn append_compressed(
        &mut self,
        location: crate::PrimitiveIndex,
        item: Prepared,
        options: CompressionOptions,
        batch: Option<(&mut crate::writer::RootSlots, bool)>,
    ) -> Result<Written> {
        let crate::PrimitiveIndex { mesh, primitive } = location;
        let Prepared {
            encoded,
            normalized,
            source_mode,
            splats,
            morph_fallback,
        } = item;
        let decoded = match morph_fallback {
            Some(geometry) => Some(geometry),
            None if (splats && batch.is_none()) || options.mode == CompressionMode::Fallback => {
                Some(decode_for_write(&encoded, &normalized)?)
            }
            None => None,
        };
        let EncodedPrimitive {
            bytes,
            encoding,
            attributes: encoded_attributes,
            mapping,
            layout,
        } = encoded;
        let encoding_method = encoding.0;
        let encoding_speed = encoding.1;
        let prediction_scheme = prediction_summary(&encoded_attributes, &mapping);
        // The spec: fallback data should be "decompressed from the Draco
        // buffer, rather than the original source data".
        let mut replaced = Vec::new();
        if let (CompressionMode::Fallback, Some(decoded)) = (options.mode, &decoded) {
            if let Some((slots, first)) = batch {
                (_, replaced) = self.rewrite_raw_primitive(location, decoded, slots)?;
                if first {
                    // After the first insertion the Draco name is always in use.
                    crate::writer::remove_unused_draco_name(self.document_mut().as_value_mut());
                }
            } else {
                self.write_raw_primitive_inner(location, decoded)?;
            }
        }
        let buffer = self.resources.buffers.len();
        let view;
        {
            let root = self.document_mut().as_value_mut();
            let buffers = root["buffers"]
                .as_array_mut()
                .ok_or_else(|| Error::Extension("buffers is not an array".into()))?;
            buffers.push(crate::JsonValue::object([(
                "byteLength",
                crate::JsonValue::from(bytes.len()),
            )]));
            let views = root["bufferViews"]
                .as_array_mut()
                .ok_or_else(|| Error::Extension("bufferViews is not an array".into()))?;
            view = views.len();
            views.push(crate::JsonValue::object([
                ("buffer", crate::JsonValue::from(buffer)),
                ("byteLength", crate::JsonValue::from(bytes.len())),
            ]));
            let attributes = crate::JsonValue::Object(
                mapping
                    .iter()
                    .map(|(name, id)| (name.clone(), crate::JsonValue::from(*id as u64)))
                    .collect(),
            );
            let extension = crate::JsonValue::object([
                ("bufferView", crate::JsonValue::from(view)),
                ("attributes", attributes),
            ]);
            let extensions = &mut root["meshes"][mesh.0]["primitives"][primitive]["extensions"];
            let name = if splats {
                extensions[crate::splat_draco::BASE]["extensions"]
                    [crate::extensions::SPLAT_DRACO] = extension;
                add_extension_name(root, "extensionsUsed", crate::splat_draco::BASE)?;
                add_extension_name(root, "extensionsRequired", crate::splat_draco::BASE)?;
                crate::extensions::SPLAT_DRACO
            } else {
                extensions[crate::KHR_DRACO_MESH_COMPRESSION] = extension;
                crate::KHR_DRACO_MESH_COMPRESSION
            };
            // A strip or fan was unwound into an ordinary triangle list before
            // Draco ever saw it -- its connectivity has no notion of either --
            // so the primitive now truthfully is TRIANGLES, whatever mode it
            // arrived as. Left untouched when it already was: an explicit
            // `mode: 4` next to an unchanged geometry stream would be a diff
            // with nothing behind it. A compressed point cloud keeps `mode 0`,
            // which is what it is.
            if matches!(source_mode, 5..=6) {
                root["meshes"][mesh.0]["primitives"][primitive]["mode"] =
                    crate::JsonValue::from(4u64);
            }
            add_extension_name(root, "extensionsUsed", name)?;
            if options.mode == CompressionMode::DracoOnly {
                add_extension_name(root, "extensionsRequired", name)?;
                replaced = detach_draco_only_accessors(root, mesh.0, primitive, &mapping, &layout)?;
            }
        }
        let encoded_bytes = bytes.len();
        self.resources.buffers.push(bytes);
        Ok(Written {
            report: CompressionReport {
                mode: options.mode,
                compressed_primitives: 1,
                encoded_bytes,
                encoding_method,
                encoding_speed,
                prediction_scheme,
                ..Default::default()
            },
            replaced,
            splat: if splats {
                Some(match decoded {
                    Some(geometry) => SplatCheck::Single(geometry),
                    None => SplatCheck::Staged {
                        mapping,
                        normalized,
                        counts: (layout.points, layout.index_count),
                    },
                })
            } else {
                None
            },
        })
    }

    fn finish_compression(
        &mut self,
        options: CompressionOptions,
        replacements: &[(usize, usize)],
        batch_start: Option<usize>,
        splats: impl IntoIterator<Item = (crate::PrimitiveIndex, SplatCheck)>,
    ) -> Result<usize> {
        let compacted = if options.mode == CompressionMode::DracoOnly {
            let output = compact_draco_only_resources(
                self.checked.get_mut(),
                &self.resources.buffers,
                &self.extensions,
                replacements,
                options.max_output_bytes,
            )?;
            // Keep the original buffers for rollback, but release staged
            // streams before rebuilding the tape and decoding any clouds.
            if let Some(start) = batch_start {
                self.resources.buffers.truncate(start);
            }
            Some(crate::ResourceStore {
                buffers: vec![output],
            })
        } else {
            if batch_start.is_some() {
                self.move_unique_ids_to_replacements(replacements)?;
            }
            None
        };
        // Check splats after remapping. Reading the edited document after
        // every insertion would rebuild its tape for every splat.
        for (location, check) in splats {
            let reference = self
                .document()
                .primitive(location.mesh, location.primitive)
                .ok_or_else(|| Error::Extension("compressed splat primitive is missing".into()))?;
            let contract = crate::splat_draco::contract(self.document(), reference)?;
            let mut geometry = match check {
                SplatCheck::Single(geometry) => geometry,
                SplatCheck::Staged {
                    mapping,
                    normalized,
                    counts,
                } => decode_encoded(
                    crate::accessor::buffer_view_bytes(
                        self.document(),
                        compacted.as_ref().ok_or_else(|| {
                            Error::Extension("compressed splat requires DracoOnly".into())
                        })?,
                        contract.buffer_view,
                    )?,
                    &mapping,
                    counts,
                    &normalized,
                    crate::PrimitiveMode::Points,
                )?,
            };
            crate::splat_draco::validate_decoded(self.document(), reference, &mut geometry)?;
        }
        let output_bytes = if let Some(store) = &compacted {
            store.buffers[0].len()
        } else {
            self.resources
                .buffers
                .iter()
                .try_fold(0usize, |total, buffer| {
                    total.checked_add(buffer.len()).ok_or_else(|| {
                        Error::ResourceLimit("total output buffer size overflow".into())
                    })
                })?
        };
        if let Some(limit) = options.max_output_bytes {
            if output_bytes > limit {
                return Err(Error::ResourceLimit(format!(
                    "compressed output size {output_bytes} exceeds limit {limit}"
                )));
            }
        }
        if batch_start.is_some() {
            self.validate_once()?;
            self.checked.discard_cached_tree();
        }
        if let Some(store) = compacted {
            self.resources = store;
        }
        Ok(output_bytes)
    }
}

impl CompressionReport {
    fn set_totals(&mut self, source_bytes: usize, output_bytes: usize) {
        self.source_bytes = source_bytes;
        self.output_bytes = output_bytes;
        self.reclaimed_bytes = source_bytes.saturating_sub(output_bytes);
    }
}
