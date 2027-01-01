//! Draco `.drc` reader and writer WASM module.
//!
//! The codec itself lives in `draco-core`; this is the JavaScript surface for
//! the standalone container, the one `draco_encoder`/`draco_decoder` write.
//! Draco inside glTF is a different route entirely — there the payload is a
//! `KHR_draco_mesh_compression` extension and the glTF module owns it.
//!
//! The two halves are independent: build with `--features read` or
//! `--features write` (both are on by default).

use wasm_bindgen::prelude::*;

use js_sys::{Array, Object, Reflect};

// The conversion layer is `wasm-bridge`, shared with the other four modules:
// geometry crosses as typed arrays, and everything read back from JavaScript is
// validated there rather than trusted. Field names stay whatever serde emitted
// before: `type` plus camelCase on the extra attributes, `type` plus
// snake_case on the attribute list and stats.
#[cfg(feature = "read")]
use wasm_bridge::{f32_array_to_js, f64_array_to_js, set_string_array, u32_array_to_js};

#[cfg(feature = "read")]
mod attributes;
#[cfg(feature = "read")]
pub use attributes::decode_draco;
#[cfg(feature = "write")]
use wasm_bridge::{
    f64_array_from_js, get_field, opt_bool_from_js, opt_i32_from_js, optional_f32_array,
    optional_u8_array, required_f32_array, required_u32_array, u8_array_from_js,
};
use wasm_bridge::{set_bool, set_js, set_opt_string, u8_array_to_js};

/// Install the panic hook, so a panic reads as a message rather than a trap.
#[wasm_bindgen(start)]
pub fn init() {
    #[cfg(feature = "console_error_panic_hook")]
    console_error_panic_hook::set_once();
}

/// The version of the npm packages this module belongs to.
#[wasm_bindgen]
pub fn version() -> String {
    include_str!("../../npm/VERSION").trim_ascii().to_owned()
}

/// File extensions this module reads and writes.
#[wasm_bindgen]
pub fn supported_extensions() -> Vec<String> {
    vec!["drc".to_string()]
}

use draco_core::draco_types::DataType;
use draco_core::geometry_attribute::GeometryAttributeType;
#[cfg(feature = "write")]
use draco_core::geometry_attribute::PointAttribute;
use draco_core::geometry_indices::{FaceIndex, PointIndex};
use draco_core::mesh::Mesh;
#[cfg(any(feature = "read", feature = "write"))]
use draco_core::metadata::Metadata;
// ===========================================================================
// Reader
// ===========================================================================

/// Per-call ceilings and worker count for decoding a standalone stream.
#[cfg(feature = "read")]
#[derive(Clone, Copy)]
pub(crate) struct DecodeOptions {
    limits: draco_core::DecodeLimits,
    threads: i32,
}

#[cfg(feature = "read")]
impl Default for DecodeOptions {
    fn default() -> Self {
        Self {
            limits: draco_core::DecodeLimits::default(),
            threads: 1,
        }
    }
}

#[cfg(feature = "read")]
fn decode_option_value<'a>(
    object: &Object,
    names: &[&'a str],
) -> Result<(JsValue, &'a str), String> {
    for &name in names {
        let value = Reflect::get(object, &JsValue::from_str(name))
            .map_err(|_| "decode options could not be read".to_string())?;
        if !value.is_undefined() {
            return Ok((value, name));
        }
    }
    Ok((JsValue::UNDEFINED, ""))
}

#[cfg(feature = "read")]
fn decode_option_u64(object: &Object, names: &[&str]) -> Result<Option<u64>, String> {
    let (value, name) = decode_option_value(object, names)?;
    if value.is_undefined() {
        return Ok(None);
    }
    let number = value
        .as_f64()
        .filter(|number| {
            number.is_finite()
                && number.fract() == 0.0
                && (0.0..=9_007_199_254_740_991.0).contains(number)
        })
        .ok_or_else(|| format!("{name} must be a safe non-negative integer"))?;
    Ok(Some(number as u64))
}

#[cfg(feature = "read")]
pub(crate) fn decode_options_from_js(object: Option<&Object>) -> Result<DecodeOptions, String> {
    let Some(object) = object else {
        return Ok(DecodeOptions::default());
    };
    let mut options = DecodeOptions::default();
    let mut limits = options.limits;
    if let Some(value) = decode_option_u64(object, &["maxPoints", "max_points"])? {
        limits.max_points = value;
    }
    if let Some(value) = decode_option_u64(object, &["maxFaces", "max_faces"])? {
        limits.max_faces = value;
    }
    if let Some(value) = decode_option_u64(object, &["maxDecodedBytes", "max_decoded_bytes"])? {
        limits.max_decoded_bytes = value;
    }
    options.limits = limits;
    if let Some(value) = decode_option_u64(object, &["threads"])? {
        options.threads = i32::try_from(value)
            .map_err(|_| "threads must fit in a non-negative 32-bit integer".to_string())?;
    }
    Ok(options)
}

/// Mesh data produced by the decoder, for JavaScript interop.
#[cfg(feature = "read")]
pub struct MeshData {
    /// Vertex positions as a flat array `[x0, y0, z0, x1, ...]`.
    pub positions: Vec<f32>,
    /// Triangle indices as a flat array.
    pub indices: Vec<u32>,
    /// Vertex normals, empty when the payload carried none.
    pub normals: Vec<f32>,
    /// Texture coordinates, empty when the payload carried none.
    pub uvs: Vec<f32>,
    /// Vertex colors as `[r, g, b, a, ...]`, 0-255, empty when absent.
    pub colors: Vec<u8>,
    /// Everything else the payload carried, unread and unchanged.
    pub extras: Vec<ExtraAttribute>,
}

/// An attribute the flat mesh has no slot for, kept whole so it can be written
/// back exactly as it arrived.
///
/// Draco records enough to reconstruct one without knowing what it means: the
/// type, the component count, the component type, and the id a consumer
/// addresses it by. Nothing here is interpreted — a second texture-coordinate
/// set and a generic attribute holding skin weights travel the same way.
///
/// Values are per point rather than per unique entry, and `f64` rather than
/// bytes: every Draco component type fits a double exactly, so the numbers
/// survive the crossing into JavaScript and back with the declared type still
/// deciding what is written.
#[cfg(any(feature = "read", feature = "write"))]
#[derive(Clone)]
pub struct ExtraAttribute {
    /// `POSITION`, `NORMAL`, `COLOR`, `TEX_COORD` or `GENERIC`.
    pub attribute_type: String,
    /// Scalar components per value.
    pub components: u8,
    /// Component type, as Draco names it.
    pub data_type: String,
    /// The id the payload assigned it.
    pub unique_id: u32,
    /// Whether integer values are to be read as normalized.
    pub normalized: bool,
    /// The name the payload's metadata gives it, when it gives one.
    ///
    /// Draco itself attaches no meaning to a generic attribute -- the type
    /// says `GENERIC` and nothing more -- so a producer that wants one named
    /// puts the name in attribute metadata. That is how a Gaussian-splat
    /// payload says which of its sixty-odd generics is `opacity`, and without
    /// it a consumer has a list of unlabelled columns.
    pub name: Option<String>,
    /// The whole metadata block the payload's attribute metadata carries, when
    /// it carries one, above the `name` it usually also names.
    ///
    /// A writer reads this to put it back; a decoded attribute carries what
    /// its payload declared, and one with no metadata block reports `None`.
    pub metadata: Option<Metadata>,
    /// How many bits to quantize it to when it is written, or `None` to keep
    /// its values exact.
    ///
    /// Only a writer reads this; a decoded attribute always reports `None`.
    /// The named attributes have one slider each in the export panel, and a
    /// payload of sixty generics needs a budget per attribute instead -- a
    /// splat's harmonics and its opacity are not worth the same bits, and the
    /// measurement that says so is the caller's to apply. Without a budget a
    /// float attribute never reaches Draco's integer coder at all, so no
    /// prediction runs on it and it is stored at full width.
    pub quantization_bits: Option<i32>,
    /// The quantization grid to quantize it on when it is written, as
    /// `ExpertEncoder::SetAttributeExplicitQuantization` takes one: one origin
    /// value per component and a single range over them all.
    ///
    /// Only a writer reads this, and only together with `quantization_bits`;
    /// a decoded attribute always reports `None`. Without it the encoder
    /// measures the attribute's own bounds and quantizes against those, which
    /// is what it has always done -- the grid is for a caller who needs the
    /// decoded values to sit on a grid they chose, one payload written next
    /// to another sharing it, or one whose values must not move a grid that a
    /// sidecar file already references.
    ///
    /// The bitstream does not change shape either way: the origin and the
    /// range are written into it as the transform's parameters, exactly where
    /// the measured bounds would have gone, and a decoder reads the stream
    /// the same way.
    pub quantization_origin: Option<Vec<f32>>,
    /// The range of the grid named by `quantization_origin`, which must be a
    /// finite value above zero. Values outside `[origin, origin + range]`
    /// come back on the grid's edges rather than off it.
    pub quantization_range: Option<f32>,
    /// One tuple per point, `components` long.
    pub values: Vec<f64>,
}

/// What the decoder hands back: the mesh, or why there is none.
#[cfg(feature = "read")]
pub struct ParseResult {
    /// Whether a mesh was decoded.
    pub success: bool,
    /// The decoded mesh; a `.drc` holds one.
    pub meshes: Vec<MeshData>,
    /// Why the decode failed, when it did.
    pub error: Option<String>,
    /// Non-fatal remarks about the payload.
    pub warnings: Vec<String>,
    /// Every attribute the payload declared, in the order it declared them.
    pub attributes: Vec<AttributeInfo>,
    /// The metadata the whole geometry carries, when the payload declares any:
    /// global keys such as a splat's `sh_degree` or a producer's format
    /// version ride there, above every attribute's own block.
    pub metadata: Option<Metadata>,
}

/// One attribute as the payload declares it.
///
/// Draco names four types and an open-ended `GENERIC`, and puts no limit on how
/// many of each a payload carries: two texture-coordinate sets are ordinary,
/// and glTF's own Draco extension stores joints and weights as generics. The
/// flat mesh the shell works in has room for one of each named type and nothing
/// generic at all, so this list is what makes the difference visible instead of
/// the extra attributes simply not arriving.
#[cfg(feature = "read")]
pub struct AttributeInfo {
    /// `POSITION`, `NORMAL`, `COLOR`, `TEX_COORD` or `GENERIC`.
    pub attribute_type: String,
    /// Scalar components per value.
    pub components: u8,
    /// Component type, as Draco names it.
    pub data_type: String,
    /// The id the payload assigned, which is how a consumer addresses it.
    pub unique_id: u32,
    /// Unique values stored, before the point mapping is applied.
    pub values: usize,
    /// Whether the flat mesh interpreted this attribute. The rest are carried
    /// through unchanged rather than dropped, but nothing reads their meaning.
    pub read: bool,
    /// The metadata block the payload carries for this attribute, when it
    /// carries one.
    pub metadata: Option<Metadata>,
}

/// Decode a standalone Draco payload.
#[cfg(feature = "read")]
#[wasm_bindgen]
pub fn parse_drc_bytes(data: &[u8], options: Option<Object>) -> JsValue {
    let result = match decode_options_from_js(options.as_ref()) {
        Ok(options) => parse_drc_internal_with_options(data, &options),
        Err(error) => ParseResult {
            success: false,
            meshes: Vec::new(),
            error: Some(error),
            warnings: Vec::new(),
            attributes: Vec::new(),
            metadata: None,
        },
    };
    parse_result_to_js(&result)
}

#[cfg(feature = "read")]
fn extra_attribute_to_js(extra: &ExtraAttribute) -> JsValue {
    let obj = Object::new();
    set_js(&obj, "type", &JsValue::from_str(&extra.attribute_type));
    set_js(&obj, "components", &JsValue::from(extra.components as u32));
    set_js(&obj, "dataType", &JsValue::from_str(&extra.data_type));
    set_js(&obj, "uniqueId", &JsValue::from(extra.unique_id));
    set_bool(&obj, "normalized", extra.normalized);
    set_opt_string(&obj, "name", &extra.name);
    if let Some(metadata) = &extra.metadata {
        set_js(&obj, "metadata", &attributes::metadata_to_js(metadata));
    }
    set_js(&obj, "values", &f64_array_to_js(&extra.values));
    obj.into()
}

#[cfg(feature = "read")]
fn parse_result_to_js(result: &ParseResult) -> JsValue {
    let obj = Object::new();
    set_bool(&obj, "success", result.success);
    let meshes = Array::new();
    for mesh in &result.meshes {
        let mesh_obj = Object::new();
        set_js(&mesh_obj, "positions", &f32_array_to_js(&mesh.positions));
        set_js(&mesh_obj, "indices", &u32_array_to_js(&mesh.indices));
        set_js(&mesh_obj, "normals", &f32_array_to_js(&mesh.normals));
        set_js(&mesh_obj, "uvs", &f32_array_to_js(&mesh.uvs));
        set_js(&mesh_obj, "colors", &u8_array_to_js(&mesh.colors));
        let extras = Array::new();
        for extra in &mesh.extras {
            extras.push(&extra_attribute_to_js(extra));
        }
        set_js(&mesh_obj, "extras", &extras.into());
        meshes.push(&mesh_obj.into());
    }
    set_js(&obj, "meshes", &meshes.into());
    set_opt_string(&obj, "error", &result.error);
    set_string_array(&obj, "warnings", &result.warnings);
    let attributes = Array::new();
    for attribute in &result.attributes {
        let attribute_obj = Object::new();
        set_js(
            &attribute_obj,
            "type",
            &JsValue::from_str(&attribute.attribute_type),
        );
        set_js(
            &attribute_obj,
            "components",
            &JsValue::from(attribute.components as u32),
        );
        set_js(
            &attribute_obj,
            "data_type",
            &JsValue::from_str(&attribute.data_type),
        );
        set_js(
            &attribute_obj,
            "unique_id",
            &JsValue::from(attribute.unique_id),
        );
        set_js(
            &attribute_obj,
            "values",
            &JsValue::from_f64(attribute.values as f64),
        );
        set_bool(&attribute_obj, "read", attribute.read);
        if let Some(metadata) = &attribute.metadata {
            set_js(
                &attribute_obj,
                "metadata",
                &attributes::metadata_to_js(metadata),
            );
        }
        attributes.push(&attribute_obj.into());
    }
    set_js(&obj, "attributes", &attributes.into());
    if let Some(metadata) = &result.metadata {
        set_js(&obj, "metadata", &attributes::metadata_to_js(metadata));
    }
    obj.into()
}

/// Decodes a stream with the decoder this build carries.
#[cfg(feature = "read")]
pub(crate) fn decode_mesh_with_options(
    data: &[u8],
    options: &DecodeOptions,
) -> Result<Mesh, draco_core::DracoError> {
    use draco_core::decoder_buffer::DecoderBuffer;

    let mut mesh = Mesh::new();
    // Only what the build decodes is reachable, which is what keeps the mesh
    // decoder out of a point-cloud-only module.
    #[cfg(feature = "point-cloud-only")]
    let mut decoder = draco_core::PointCloudDecoder::new();
    #[cfg(not(feature = "point-cloud-only"))]
    let mut decoder = draco_core::mesh_decoder::MeshDecoder::new();
    #[cfg(feature = "point-cloud-decode")]
    decoder.set_threads(options.threads);
    let mut buffer = DecoderBuffer::new(data).with_limits(options.limits);
    // Nothing catches a panic here. The decoder returns errors for every
    // malformed payload tried against it -- truncation at each of a payload's
    // byte offsets, and garbage -- and on wasm32 a catch would be theatre
    // anyway: the target has no unwinding, and the release profile aborts on
    // top of that. What actually stands between a trap and a dead page is the
    // shell's own guard around this call.
    decoder.decode(&mut buffer, &mut mesh).map(|()| mesh)
}

#[cfg(feature = "read")]
#[cfg(test)]
fn parse_drc_internal(data: &[u8]) -> ParseResult {
    parse_drc_internal_with_options(data, &DecodeOptions::default())
}

#[cfg(feature = "read")]
fn parse_drc_internal_with_options(data: &[u8], options: &DecodeOptions) -> ParseResult {
    match decode_mesh_with_options(data, options) {
        Ok(mesh) => {
            let mut warnings = Vec::new();
            if mesh.num_faces() == 0 && cfg!(not(feature = "point-cloud-only")) {
                warnings.push(
                    "Draco payload decoded to a point cloud: it carries no faces".to_string(),
                );
            }
            let attributes = describe_attributes(&mesh);
            for attribute in attributes.iter().filter(|attribute| !attribute.read) {
                warnings.push(format!(
                    "Draco payload carries a {} attribute ({} components, id {}) that nothing                      here interprets: it is not shown in the preview, and only a .drc export                      keeps it",
                    attribute.attribute_type, attribute.components, attribute.unique_id,
                ));
            }
            ParseResult {
                success: true,
                attributes,
                meshes: vec![mesh_to_js_data(&mesh)],
                error: None,
                warnings,
                metadata: mesh.metadata().map(|metadata| metadata.metadata().clone()),
            }
        }
        Err(error) => ParseResult {
            success: false,
            meshes: vec![],
            error: Some(error.to_string()),
            warnings: vec![],
            attributes: vec![],
            metadata: None,
        },
    }
}

#[cfg(feature = "read")]
fn describe_attributes(mesh: &Mesh) -> Vec<AttributeInfo> {
    // `named_attribute_id` answers with the first attribute of a type, which is
    // exactly what the flat mesh reads. So the first of each named type is the
    // one marked as received, and every attribute after it -- a second texture
    // coordinate set, a second colour set, anything generic -- is recorded as
    // present and not read rather than not recorded at all.
    let mut seen = Vec::new();
    (0..mesh.num_attributes())
        .map(|id| {
            let attribute = mesh.attribute(id);
            let attribute_type = attribute.attribute_type();
            let first = !seen.contains(&attribute_type);
            seen.push(attribute_type);
            AttributeInfo {
                attribute_type: attribute_type_name(attribute_type).to_string(),
                components: attribute.num_components(),
                data_type: data_type_name(attribute.data_type()).to_string(),
                unique_id: attribute.unique_id(),
                values: attribute.size(),
                read: first && attribute_type != GeometryAttributeType::Generic,
                metadata: mesh
                    .attribute_metadata_by_unique_id(attribute.unique_id())
                    .map(|metadata| metadata.metadata().clone()),
            }
        })
        .collect()
}

#[cfg(feature = "read")]
fn attribute_type_name(attribute_type: GeometryAttributeType) -> &'static str {
    match attribute_type {
        GeometryAttributeType::Position => "POSITION",
        GeometryAttributeType::Normal => "NORMAL",
        GeometryAttributeType::Color => "COLOR",
        GeometryAttributeType::TexCoord => "TEX_COORD",
        GeometryAttributeType::Generic => "GENERIC",
        GeometryAttributeType::Invalid => "INVALID",
    }
}

#[cfg(feature = "read")]
fn mesh_to_js_data(mesh: &Mesh) -> MeshData {
    let mut indices = Vec::with_capacity(mesh.num_faces() * 3);
    for index in 0..mesh.num_faces() {
        let face = mesh.face(FaceIndex(index as u32));
        indices.extend([face[0].0, face[1].0, face[2].0]);
    }
    MeshData {
        positions: read_attribute_as_f32(mesh, GeometryAttributeType::Position, 3),
        indices,
        normals: read_attribute_as_f32(mesh, GeometryAttributeType::Normal, 3),
        uvs: read_attribute_as_f32(mesh, GeometryAttributeType::TexCoord, 2),
        colors: read_colors(mesh),
        extras: read_extra_attributes(mesh),
    }
}

/// Every attribute past the one of each named type the flat mesh reads.
///
/// Which those are is decided the same way `describe_attributes` decides it,
/// and by the same rule the reader itself follows: `named_attribute_id` answers
/// with the first of a type, so the first of each named type is the one that
/// lands in a slot and everything after it comes through here instead.
#[cfg(feature = "read")]
fn read_extra_attributes(mesh: &Mesh) -> Vec<ExtraAttribute> {
    let mut seen: Vec<GeometryAttributeType> = Vec::new();
    let mut extras = Vec::new();
    for id in 0..mesh.num_attributes() {
        let attribute = mesh.attribute(id);
        let attribute_type = attribute.attribute_type();
        let interpreted =
            !seen.contains(&attribute_type) && attribute_type != GeometryAttributeType::Generic;
        seen.push(attribute_type);
        if interpreted {
            continue;
        }
        let components = attribute.num_components();
        let stride = attribute.byte_stride() as usize;
        let width = attribute.data_type().byte_length();
        let data = attribute.buffer().data();
        let mut values = Vec::with_capacity(mesh.num_points() * components as usize);
        for point in 0..mesh.num_points() {
            let value_index = attribute.mapped_index(PointIndex(point as u32)).0 as usize;
            for component in 0..components as usize {
                let offset = value_index * stride + component * width;
                values.push(if offset + width > data.len() {
                    0.0
                } else {
                    scalar_as_f64(attribute.data_type(), &data[offset..offset + width])
                });
            }
        }
        extras.push(ExtraAttribute {
            attribute_type: attribute_type_name(attribute_type).to_string(),
            components,
            data_type: data_type_name(attribute.data_type()).to_string(),
            unique_id: attribute.unique_id(),
            normalized: attribute.normalized(),
            name: attribute_name(mesh, attribute.unique_id()),
            metadata: mesh
                .attribute_metadata_by_unique_id(attribute.unique_id())
                .map(|metadata| metadata.metadata().clone()),
            quantization_bits: None,
            quantization_origin: None,
            quantization_range: None,
            values,
        });
    }
    extras
}

/// The name a payload's metadata gives an attribute, if any.
#[cfg(feature = "read")]
fn attribute_name(mesh: &Mesh, unique_id: u32) -> Option<String> {
    mesh.attribute_metadata_by_unique_id(unique_id)?
        .metadata()
        .get_string("name")
        .map(str::to_string)
}

/// Read an attribute as one float tuple per point, whatever it decoded to.
///
/// Two things make this more than a copy. A Draco attribute is addressed by its
/// own value index rather than by the point id — the encoder deduplicates
/// values and records the mapping, so reading the buffer in point order returns
/// another vertex's data whenever the mapping is not the identity. And a
/// payload whose quantization transform was not applied hands back integers, so
/// the component ladder is not decoration either.
#[cfg(feature = "read")]
fn read_attribute_as_f32(
    mesh: &Mesh,
    attribute_type: GeometryAttributeType,
    components: usize,
) -> Vec<f32> {
    let attribute_id = mesh.named_attribute_id(attribute_type);
    if attribute_id < 0 {
        return Vec::new();
    }
    mesh.attribute(attribute_id)
        .read_f32s(mesh.num_points(), components)
}

/// A component's name, and the same name read back.
///
/// The pair is written together because they are one contract: a name this side
/// cannot parse means an attribute that decoded and cannot be written again.
#[cfg(feature = "read")]
fn data_type_name(data_type: DataType) -> &'static str {
    match data_type {
        DataType::Int8 => "int8",
        DataType::Uint8 => "uint8",
        DataType::Int16 => "int16",
        DataType::Uint16 => "uint16",
        DataType::Int32 => "int32",
        DataType::Uint32 => "uint32",
        DataType::Int64 => "int64",
        DataType::Uint64 => "uint64",
        DataType::Float32 => "float32",
        DataType::Float64 => "float64",
        DataType::Bool => "bool",
        DataType::Invalid => "invalid",
    }
}

#[cfg(feature = "write")]
fn data_type_from_name(name: &str) -> Option<DataType> {
    Some(match name {
        "int8" => DataType::Int8,
        "uint8" => DataType::Uint8,
        "int16" => DataType::Int16,
        "uint16" => DataType::Uint16,
        "int32" => DataType::Int32,
        "uint32" => DataType::Uint32,
        "int64" => DataType::Int64,
        "uint64" => DataType::Uint64,
        "float32" => DataType::Float32,
        "float64" => DataType::Float64,
        "bool" => DataType::Bool,
        _ => return None,
    })
}

#[cfg(feature = "write")]
fn attribute_type_from_name(name: &str) -> Option<GeometryAttributeType> {
    Some(match name {
        "POSITION" => GeometryAttributeType::Position,
        "NORMAL" => GeometryAttributeType::Normal,
        "COLOR" => GeometryAttributeType::Color,
        "TEX_COORD" => GeometryAttributeType::TexCoord,
        "GENERIC" => GeometryAttributeType::Generic,
        _ => return None,
    })
}

/// One component as a double, which every Draco type fits without loss.
#[cfg(feature = "read")]
fn scalar_as_f64(data_type: DataType, bytes: &[u8]) -> f64 {
    match data_type {
        DataType::Float32 => f32::from_le_bytes(bytes.try_into().unwrap()) as f64,
        DataType::Float64 => f64::from_le_bytes(bytes.try_into().unwrap()),
        DataType::Int8 => bytes[0] as i8 as f64,
        DataType::Uint8 | DataType::Bool => bytes[0] as f64,
        DataType::Int16 => i16::from_le_bytes(bytes.try_into().unwrap()) as f64,
        DataType::Uint16 => u16::from_le_bytes(bytes.try_into().unwrap()) as f64,
        DataType::Int32 => i32::from_le_bytes(bytes.try_into().unwrap()) as f64,
        DataType::Uint32 => u32::from_le_bytes(bytes.try_into().unwrap()) as f64,
        DataType::Int64 => i64::from_le_bytes(bytes.try_into().unwrap()) as f64,
        DataType::Uint64 => u64::from_le_bytes(bytes.try_into().unwrap()) as f64,
        DataType::Invalid => 0.0,
    }
}

/// The same value back in the component type it came from, appended to `out`.
#[cfg(feature = "write")]
fn write_scalar_le(data_type: DataType, value: f64, out: &mut Vec<u8>) {
    match data_type {
        DataType::Float32 => out.extend_from_slice(&(value as f32).to_le_bytes()),
        DataType::Float64 => out.extend_from_slice(&value.to_le_bytes()),
        DataType::Int8 => out.extend_from_slice(&(value as i8).to_le_bytes()),
        DataType::Uint8 | DataType::Bool => out.extend_from_slice(&(value as u8).to_le_bytes()),
        DataType::Int16 => out.extend_from_slice(&(value as i16).to_le_bytes()),
        DataType::Uint16 => out.extend_from_slice(&(value as u16).to_le_bytes()),
        DataType::Int32 => out.extend_from_slice(&(value as i32).to_le_bytes()),
        DataType::Uint32 => out.extend_from_slice(&(value as u32).to_le_bytes()),
        DataType::Int64 => out.extend_from_slice(&(value as i64).to_le_bytes()),
        DataType::Uint64 => out.extend_from_slice(&(value as u64).to_le_bytes()),
        DataType::Invalid => {}
    }
}

#[cfg(feature = "read")]
fn read_colors(mesh: &Mesh) -> Vec<u8> {
    let attribute_id = mesh.named_attribute_id(GeometryAttributeType::Color);
    if attribute_id < 0 {
        return Vec::new();
    }
    // The shell wants RGBA bytes; anything wider is scaled here rather than in
    // four places downstream.
    let channels = read_attribute_as_f32(mesh, GeometryAttributeType::Color, 4);
    let attribute = mesh.attribute(attribute_id);
    let float_source = matches!(attribute.data_type(), DataType::Float32 | DataType::Float64);
    let opaque = if attribute.num_components() >= 4 {
        None
    } else {
        Some(255u8)
    };
    let mut colors = Vec::with_capacity(channels.len());
    for (index, value) in channels.iter().enumerate() {
        if index % 4 == 3 {
            if let Some(alpha) = opaque {
                colors.push(alpha);
                continue;
            }
        }
        let scaled = if float_source { value * 255.0 } else { *value };
        colors.push(scaled.clamp(0.0, 255.0) as u8);
    }
    colors
}

// ===========================================================================
// Writer
// ===========================================================================

/// Input mesh data consumed by the encoder, from JavaScript.
#[cfg(feature = "write")]
#[derive(Clone, Default)]
pub struct MeshInput {
    /// Vertex positions as a flat array `[x0, y0, z0, x1, ...]`.
    pub positions: Vec<f32>,
    /// Triangle indices as a flat array.
    pub indices: Vec<u32>,
    /// Vertex normals (optional).
    pub normals: Option<Vec<f32>>,
    /// Texture coordinates (optional).
    pub uvs: Option<Vec<f32>>,
    /// Vertex colors as `[r, g, b, a, ...]`, 0-255 (optional).
    pub colors: Option<Vec<u8>>,
    /// Attributes to write back exactly as they were read, uninterpreted.
    pub extras: Option<Vec<ExtraAttribute>>,
    /// The metadata the whole geometry carries, written into the payload's
    /// geometry metadata block when it holds anything.
    ///
    /// A `.drc -> .drc` recode passes what [`parse_drc_bytes`][crate::parse_drc_bytes]
    /// reported back here and keeps it; a payload whose meaning is in its
    /// metadata -- a splat's `sh_degree`, a producer's format version -- loses
    /// it otherwise.
    pub metadata: Option<Metadata>,
}

/// Encoder options, named as the export panel's controls are.
#[cfg(feature = "write")]
#[derive(Default)]
pub struct ExportOptions {
    /// 0 is the smallest file, 10 the fastest encode. Draco's own scale.
    pub encoding_speed: Option<i32>,
    /// Kept equal to `encoding_speed` when unset, which is Draco's default.
    pub decoding_speed: Option<i32>,
    /// Quantization bits for positions.
    pub position_bits: Option<i32>,
    /// The quantization grid for positions, one origin per component and one
    /// range: `ExpertEncoder::SetAttributeExplicitQuantization`'s terms. Read
    /// only with `position_bits`; without it the encoder quantizes against
    /// the positions' own bounds, as it always has.
    pub position_origin: Option<Vec<f32>>,
    /// The range of the grid named by `position_origin`.
    pub position_range: Option<f32>,
    /// Quantization bits for normals.
    pub normal_bits: Option<i32>,
    /// Quantization bits for texture coordinates.
    pub texcoord_bits: Option<i32>,
    /// Quantization bits for colors.
    pub color_bits: Option<i32>,
    /// Whether to write normals, when the mesh has them.
    pub include_normals: Option<bool>,
    /// Whether to write texture coordinates, when the mesh has them.
    pub include_uvs: Option<bool>,
    /// Whether to write colors, when the mesh has them.
    pub include_colors: Option<bool>,
    /// Forces the mesh connectivity coder, or picks automatically.
    ///
    /// Absent or `0` leaves the choice to the encoder's own default
    /// (sequential at speed 10, EdgeBreaker otherwise); `1` forces
    /// sequential, `2` forces EdgeBreaker. Matches the convention
    /// `gltf-wasm`'s `compressPrimitive` uses for the same control.
    pub encoding_method: Option<i32>,
    /// Encodes the input as a point cloud rather than a mesh.
    ///
    /// Off by default: a caller passing no indices today gets a mesh with no
    /// faces, and switching that silently would change the geometry type its
    /// decoder reports. On, connectivity is dropped and every attribute is
    /// written through Draco's point-cloud coder, which is what a file whose
    /// payload is per-point attributes -- a Gaussian splat, a scan -- actually
    /// is.
    pub point_cloud: Option<bool>,
    /// Lets the encoder choose each attribute's prediction scheme by the
    /// estimated cost of the candidates rather than by upstream's fixed rule.
    ///
    /// Off by default, because this crate's output is otherwise byte-identical
    /// to C++ Draco's for the same input. It costs encode time and nothing
    /// else, and every stream it can produce is one an ordinary decoder reads.
    /// On a Gaussian splat it is worth about 8%, and on data whose attributes
    /// already correlate with their neighbours it finds nothing.
    ///
    /// Acts on the point-cloud coder only, so it does nothing unless
    /// `point_cloud` is on.
    pub prediction_search: Option<bool>,
    /// Emits the points along a Hilbert curve rather than in the order they
    /// were handed in, which gives the difference predictor a spatial
    /// neighbour to predict from.
    ///
    /// Off by default, for the same byte-parity reason, and it is the larger
    /// of the two: 14% on a splat, 32% on a photogrammetry capture. **It
    /// reorders the decoded points**, so anything outside the file that
    /// indexes into it by point number is pointing elsewhere afterwards. It
    /// can also make a file bigger, when an attribute varies along the order
    /// it came in rather than through space.
    ///
    /// Acts on the point-cloud coder only, so it does nothing unless
    /// `point_cloud` is on.
    pub spatial_point_order: Option<bool>,
    /// Runs the order search before the points are written: a Hilbert curve
    /// refined where the other attributes disagree with the positions, kept
    /// only when the coder's own plan prices it under the order the points
    /// came in.
    ///
    /// The difference from [`Self::spatial_point_order`] is the keeping: the
    /// curve option always reorders, this one measures first and declines on a
    /// capture whose own order already prices better -- a scan-line LiDAR
    /// frame, most of the time. Like the curve option it reorders the decoded
    /// points when it does fire, and it costs encode time to measure.
    ///
    /// Acts on the point-cloud coder only, so it does nothing unless
    /// `point_cloud` is on.
    pub point_order_search: Option<bool>,
}

/// Export result. `binary_data` is the stream, which reaches JavaScript as `bytes`.
#[cfg(feature = "write")]
pub struct ExportResult {
    /// Whether the payload was encoded.
    pub success: bool,
    /// The encoded payload.
    pub binary_data: Option<Vec<u8>>,
    /// Why the encode failed, when it did.
    pub error: Option<String>,
    /// What the encoder did, for the compression panel.
    pub draco_stats: Option<DracoStats>,
}

/// What the encoder did, in the shape the export panel already reads.
#[cfg(feature = "write")]
pub struct DracoStats {
    /// Always 1 here: a `.drc` holds one mesh.
    pub primitives: usize,
    /// The speed setting the payload was written at.
    pub speed: i32,
    /// Bytes of Draco payload.
    pub compressed_size: usize,
    /// `edgebreaker` or `sequential`, as the encoder settled it.
    pub method: Option<String>,
    /// The schemes selected per attribute, including their semantic names.
    pub prediction_scheme: Option<String>,
}

#[cfg(feature = "write")]
fn prediction_summary(info: &draco_core::EncodedMeshInfo) -> Option<String> {
    let schemes: Vec<String> = info
        .attributes
        .iter()
        .filter_map(|attribute| {
            let (method, transform) = attribute.prediction?;
            let semantic = match attribute.attribute_type {
                draco_core::geometry_attribute::GeometryAttributeType::Position => "POSITION",
                draco_core::geometry_attribute::GeometryAttributeType::Normal => "NORMAL",
                draco_core::geometry_attribute::GeometryAttributeType::Color => "COLOR",
                draco_core::geometry_attribute::GeometryAttributeType::TexCoord => "TEX_COORD",
                draco_core::geometry_attribute::GeometryAttributeType::Generic => "GENERIC",
                draco_core::geometry_attribute::GeometryAttributeType::Invalid => "INVALID",
            };
            Some(format!(
                "{semantic}: {}",
                prediction_scheme_name(method, transform),
            ))
        })
        .collect();
    (!schemes.is_empty()).then(|| schemes.join("; "))
}

#[cfg(feature = "write")]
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

/// Encodes a mesh or point cloud into a standalone Draco stream.
///
/// The result is `{ success, error, bytes, draco_stats }`, `bytes` the stream,
/// as every writer in these packages returns its output.
#[cfg(feature = "write")]
#[wasm_bindgen]
pub fn encode_draco(mesh_js: JsValue, options_js: JsValue) -> JsValue {
    let mesh = match mesh_input_from_js(&mesh_js) {
        Ok(mesh) => mesh,
        Err(error) => {
            return export_result_to_js(&ExportResult {
                success: false,
                binary_data: None,
                error: Some(error),
                draco_stats: None,
            });
        }
    };
    let options = match export_options_from_js(&options_js) {
        Ok(options) => options,
        Err(error) => {
            return export_result_to_js(&ExportResult {
                success: false,
                binary_data: None,
                error: Some(error),
                draco_stats: None,
            });
        }
    };
    export_result_to_js(&create_drc_internal(&mesh, &options))
}

#[cfg(feature = "write")]
fn export_result_to_js(result: &ExportResult) -> JsValue {
    let obj = Object::new();
    set_bool(&obj, "success", result.success);
    match &result.binary_data {
        Some(bytes) => set_js(&obj, "bytes", &u8_array_to_js(bytes)),
        None => set_js(&obj, "bytes", &JsValue::UNDEFINED),
    }
    set_opt_string(&obj, "error", &result.error);
    match &result.draco_stats {
        Some(stats) => {
            let stats_obj = Object::new();
            set_js(
                &stats_obj,
                "primitives",
                &JsValue::from_f64(stats.primitives as f64),
            );
            set_js(&stats_obj, "speed", &JsValue::from(stats.speed));
            set_js(
                &stats_obj,
                "compressed_size",
                &JsValue::from_f64(stats.compressed_size as f64),
            );
            set_opt_string(&stats_obj, "method", &stats.method);
            set_opt_string(&stats_obj, "prediction_scheme", &stats.prediction_scheme);
            set_js(&obj, "draco_stats", &stats_obj.into());
        }
        None => set_js(&obj, "draco_stats", &JsValue::UNDEFINED),
    }
    obj.into()
}

#[cfg(feature = "write")]
fn mesh_input_from_js(value: &JsValue) -> Result<MeshInput, String> {
    let metadata = match get_field(value, "metadata") {
        None => None,
        Some(metadata) => Some(metadata_from_js(&metadata, "metadata")?),
    };
    Ok(MeshInput {
        positions: required_f32_array(value, "positions")?,
        indices: required_u32_array(value, "indices")?,
        normals: optional_f32_array(value, "normals")?,
        uvs: optional_f32_array(value, "uvs")?,
        colors: optional_u8_array(value, "colors")?,
        extras: optional_extras(value)?,
        metadata,
    })
}

/// Treats `value` as a dictionary object, accepting `Object.create(null)` maps
/// (for which `dyn_ref::<Object>()` fails because `instanceof Object` is false)
/// while rejecting primitives and arrays.
#[cfg(feature = "write")]
fn plain_object(value: &JsValue, error: impl FnOnce() -> String) -> Result<&Object, String> {
    if !value.is_object() || Array::is_array(value) {
        return Err(error());
    }
    Ok(value.unchecked_ref::<Object>())
}

/// Reads a metadata block in the shape [`crate::parse_drc_bytes`] and
/// [`decode_draco`][crate::decode_draco] report one: `entries` of byte arrays
/// keyed by name, and optional nested `subMetadata`.
///
/// `entries` must be present even when empty -- a metadata object that carries
/// nothing is not an error, but one that is not shaped like a metadata object
/// is the caller's to see.
#[cfg(feature = "write")]
fn metadata_from_js(value: &JsValue, label: &str) -> Result<Metadata, String> {
    let entries = get_field(value, "entries")
        .ok_or_else(|| format!("{label} must carry entries, even empty ones"))?;
    let entries = plain_object(&entries, || format!("{label} entries must be an object"))?;
    let mut metadata = Metadata::new();
    for key in Object::keys(entries) {
        let name = key
            .as_string()
            .ok_or_else(|| format!("{label} entries must be keyed by strings"))?;
        let raw = Reflect::get(entries, &key)
            .map_err(|_| format!("{label}: entry {name} could not be read"))?;
        let bytes = u8_array_from_js(&raw, &format!("{label}.{name}"))?;
        metadata
            .set_raw(&name, bytes)
            .map_err(|error| format!("{label}: entry {name}: {error}"))?;
    }
    if let Some(sub) = get_field(value, "subMetadata") {
        let sub = plain_object(&sub, || format!("{label} subMetadata must be an object"))?;
        for key in Object::keys(sub) {
            let name = key
                .as_string()
                .ok_or_else(|| format!("{label} subMetadata must be keyed by strings"))?;
            let child = Reflect::get(sub, &key)
                .map_err(|_| format!("{label}: sub-metadata {name} could not be read"))?;
            let child = metadata_from_js(&child, &format!("{label}.{name}"))?;
            metadata
                .insert_sub_metadata(&name, child)
                .map_err(|error| format!("{label}: sub-metadata {name}: {error}"))?;
        }
    }
    Ok(metadata)
}

#[cfg(feature = "write")]
fn optional_extras(value: &JsValue) -> Result<Option<Vec<ExtraAttribute>>, String> {
    match get_field(value, "extras") {
        None => Ok(None),
        Some(extras) => {
            let array = extras
                .dyn_ref::<Array>()
                .ok_or_else(|| "extras must be an array".to_string())?;
            let mut out = Vec::with_capacity(array.length() as usize);
            for index in 0..array.length() {
                out.push(extra_attribute_from_js(&array.get(index))?);
            }
            Ok(Some(out))
        }
    }
}

#[cfg(feature = "write")]
fn extra_attribute_from_js(value: &JsValue) -> Result<ExtraAttribute, String> {
    let attribute_type = get_field(value, "type")
        .and_then(|value| value.as_string())
        .ok_or_else(|| "an extra attribute must have a type".to_string())?;
    let components = get_field(value, "components")
        .and_then(|value| value.as_f64())
        .ok_or_else(|| "an extra attribute must state its components".to_string())?
        as u8;
    let data_type = get_field(value, "dataType")
        .and_then(|value| value.as_string())
        .ok_or_else(|| "an extra attribute must have a dataType".to_string())?;
    let unique_id = get_field(value, "uniqueId")
        .and_then(|value| value.as_f64())
        .ok_or_else(|| "an extra attribute must have a uniqueId".to_string())?
        as u32;
    let normalized = get_field(value, "normalized")
        .and_then(|value| value.as_bool())
        .unwrap_or(false);
    let name = get_field(value, "name").and_then(|value| value.as_string());
    let metadata = match get_field(value, "metadata") {
        None => None,
        Some(metadata) => Some(metadata_from_js(
            &metadata,
            "an extra attribute's metadata",
        )?),
    };
    let quantization_bits = opt_i32_from_js(value, "quantizationBits");
    let quantization_origin = optional_f32_array(value, "quantizationOrigin")?;
    let quantization_range = get_field(value, "quantizationRange")
        .and_then(|value| value.as_f64())
        .map(|value| value as f32);
    let values = get_field(value, "values")
        .ok_or_else(|| "an extra attribute must have values".to_string())?;
    let values = f64_array_from_js(&values, "values")?;
    Ok(ExtraAttribute {
        attribute_type,
        components,
        data_type,
        unique_id,
        normalized,
        name,
        metadata,
        quantization_bits,
        quantization_origin,
        quantization_range,
        values,
    })
}

#[cfg(feature = "write")]
fn color_bits_from_js(value: &JsValue) -> Result<Option<i32>, String> {
    let Some(value) = get_field(value, "color_bits") else {
        return Ok(None);
    };
    if value.is_null() || value.is_undefined() {
        return Ok(None);
    }
    let Some(bits) = value.as_f64() else {
        return Err("color_bits must be an integer from 0 through 30".to_string());
    };
    if !bits.is_finite() || bits.fract() != 0.0 || !(0.0..=30.0).contains(&bits) {
        return Err("color_bits must be an integer from 0 through 30".to_string());
    }
    Ok((bits > 0.0).then_some(bits as i32))
}

#[cfg(feature = "write")]
fn export_options_from_js(value: &JsValue) -> Result<ExportOptions, String> {
    Ok(ExportOptions {
        encoding_speed: opt_i32_from_js(value, "encoding_speed"),
        decoding_speed: opt_i32_from_js(value, "decoding_speed"),
        position_bits: opt_i32_from_js(value, "position_bits"),
        position_origin: optional_f32_array(value, "position_origin")?,
        position_range: get_field(value, "position_range")
            .and_then(|value| value.as_f64())
            .map(|value| value as f32),
        normal_bits: opt_i32_from_js(value, "normal_bits"),
        texcoord_bits: opt_i32_from_js(value, "texcoord_bits"),
        color_bits: color_bits_from_js(value)?,
        include_normals: opt_bool_from_js(value, "include_normals"),
        include_uvs: opt_bool_from_js(value, "include_uvs"),
        include_colors: opt_bool_from_js(value, "include_colors"),
        encoding_method: opt_i32_from_js(value, "encoding_method"),
        point_cloud: opt_bool_from_js(value, "point_cloud"),
        prediction_search: opt_bool_from_js(value, "prediction_search"),
        spatial_point_order: opt_bool_from_js(value, "spatial_point_order"),
        point_order_search: opt_bool_from_js(value, "point_order_search"),
    })
}

#[cfg(feature = "write")]
fn create_drc_internal(input: &MeshInput, options: &ExportOptions) -> ExportResult {
    use draco_core::encoder_buffer::EncoderBuffer;
    use draco_core::encoder_options::EncoderOptions;
    use draco_core::mesh_encoder::MeshEncoder;

    let (mesh, quantization) = match mesh_input_to_core_mesh(input, options) {
        Ok(built) => built,
        Err(error) => {
            return ExportResult {
                success: false,
                binary_data: None,
                error: Some(error),
                draco_stats: None,
            }
        }
    };

    let speed = options.encoding_speed.unwrap_or(0).clamp(0, 10);
    let mut settings = EncoderOptions::new();
    settings.set_global_int("encoding_speed", speed);
    settings.set_global_int("decoding_speed", options.decoding_speed.unwrap_or(speed));
    // Left untouched for "auto" (absent or 0): the encoder's own default,
    // applied by never calling this, is what every caller got before this
    // option existed.
    match options.encoding_method.unwrap_or(0) {
        1 => settings.set_encoding_method(0), // force sequential
        2 => settings.set_encoding_method(1), // force EdgeBreaker
        _ => {}
    }
    for request in &quantization {
        settings.set_attribute_int(request.attribute_id, "quantization_bits", request.bits);
        if let Some((origin, range)) = &request.grid {
            // The grid lands under the same keys the C++ expert encoder
            // writes, and the bitstream carries it as the transform's own
            // parameters either way.
            settings.set_attribute_explicit_quantization(
                request.attribute_id,
                request.bits,
                origin.len(),
                origin,
                *range,
            );
        }
    }
    // All three are read only by the point-cloud coder, so setting them on
    // the way past costs a mesh encode nothing and keeps the one place
    // options are assembled from the caller's in one piece.
    settings.set_prediction_search(options.prediction_search.unwrap_or(false));
    settings.set_spatial_point_order(options.spatial_point_order.unwrap_or(false));
    settings.set_point_order_search(options.point_order_search.unwrap_or(false));

    if options.point_cloud.unwrap_or(false) {
        return encode_as_point_cloud(mesh, &settings, speed);
    }

    let mut encoder = MeshEncoder::new();
    encoder.set_mesh(mesh);
    let mut output = EncoderBuffer::new();
    // The stats below report what the encoder settled on, so this asks for the
    // description; plain `encode` would not derive it.
    match encoder.encode_with_info(&settings, &mut output) {
        Ok(encoded_info) => {
            let bytes = output.data().to_vec();
            // Which method it settled on is a decision, not an echo of the
            // request: with no explicit choice the encoder takes sequential at
            // speed 10 and edgebreaker below it.
            let info = Some(&encoded_info);
            let method = info.map(|info| match info.encoding_method {
                1 => "edgebreaker".to_string(),
                0 => "sequential".to_string(),
                other => format!("method {other}"),
            });
            let actual_speed = info.map_or(speed, |info| info.speed);
            ExportResult {
                success: true,
                draco_stats: Some(DracoStats {
                    primitives: 1,
                    speed: actual_speed,
                    compressed_size: bytes.len(),
                    method,
                    prediction_scheme: info.and_then(prediction_summary),
                }),
                binary_data: Some(bytes),
                error: None,
            }
        }
        Err(error) => ExportResult {
            success: false,
            binary_data: None,
            error: Some(error.to_string()),
            draco_stats: None,
        },
    }
}

/// Encode the built geometry through Draco's point-cloud coder.
///
/// The mesh is built the same way either way — the attribute ids the bit
/// settings address come from the order attributes were added, and that order
/// does not depend on which coder runs — so this takes the finished mesh and
/// drops the connectivity rather than there being a second builder.
#[cfg(feature = "write")]
fn encode_as_point_cloud(
    mesh: Mesh,
    settings: &draco_core::encoder_options::EncoderOptions,
    speed: i32,
) -> ExportResult {
    use draco_core::encoder_buffer::EncoderBuffer;
    use draco_core::point_cloud_encoder::PointCloudEncoder;

    let mut encoder = PointCloudEncoder::new();
    encoder.set_point_cloud(mesh.into_point_cloud());
    let mut output = EncoderBuffer::new();
    match encoder.encode(settings, &mut output) {
        Ok(()) => {
            let bytes = output.data().to_vec();
            let info = encoder.encoded_point_cloud_info();
            ExportResult {
                success: true,
                draco_stats: Some(DracoStats {
                    primitives: 1,
                    speed: info.map_or(speed, |info| info.speed),
                    compressed_size: bytes.len(),
                    // A point cloud's coders are not the mesh connectivity
                    // coders, so they are named for what they are rather than
                    // reported as `sequential`/`edgebreaker`.
                    method: info.map(|info| match info.encoding_method {
                        1 => "kd-tree".to_string(),
                        0 => "sequential points".to_string(),
                        other => format!("method {other}"),
                    }),
                    // Point-cloud encoding reports no per-attribute prediction
                    // schemes, so claiming any here would be inventing them.
                    prediction_scheme: None,
                }),
                binary_data: Some(bytes),
                error: None,
            }
        }
        Err(error) => ExportResult {
            success: false,
            binary_data: None,
            error: Some(error.to_string()),
            draco_stats: None,
        },
    }
}

/// One attribute's quantization request, resolved against the mesh that was
/// built: the id the settings address it by, its bits, and the grid to
/// quantize on when one was named.
#[cfg(feature = "write")]
struct QuantizationRequest {
    attribute_id: i32,
    bits: i32,
    /// `ExpertEncoder::SetAttributeExplicitQuantization`'s terms, one origin
    /// per component and one range.
    grid: Option<(Vec<f32>, f32)>,
}

/// Build the mesh, and say which attribute id each bit setting belongs to.
///
/// The ids are only knowable here: `set_attribute_int` addresses attributes by
/// the order they were added, so the caller's per-channel bit counts cannot be
/// turned into encoder options until the mesh exists.
#[cfg(feature = "write")]
fn mesh_input_to_core_mesh(
    input: &MeshInput,
    options: &ExportOptions,
) -> Result<(Mesh, Vec<QuantizationRequest>), String> {
    if !input.positions.len().is_multiple_of(3) {
        return Err("positions length must be divisible by 3".to_string());
    }
    if !input.indices.len().is_multiple_of(3) {
        return Err("indices length must be divisible by 3".to_string());
    }
    let vertex_count = input.positions.len() / 3;
    if vertex_count == 0 {
        return Err("mesh has no vertices".to_string());
    }
    if let Some(&highest) = input.indices.iter().max() {
        if highest as usize >= vertex_count {
            return Err("an index points past the last vertex".to_string());
        }
    }

    let mut mesh = Mesh::new();
    mesh.set_num_points(vertex_count);
    let mut quantization = Vec::new();
    // The position grid the caller named, which pairs with `position_bits`.
    // One of the two alone is a half request, and a grid is refused rather
    // than silently ignored.
    let position_grid = match (&options.position_origin, options.position_range) {
        (Some(origin), Some(range)) => {
            if origin.len() != 3 {
                return Err(format!(
                    "position_origin states {} components for a 3-component attribute",
                    origin.len()
                ));
            }
            Some((origin.clone(), range))
        }
        (None, None) => None,
        (Some(_), None) => {
            return Err("position_origin needs position_range to name a grid".to_string())
        }
        (None, Some(_)) => {
            return Err("position_range needs position_origin to name a grid".to_string())
        }
    };
    if position_grid.is_some() && options.position_bits.is_none() {
        return Err("a position grid needs position_bits to be quantized on".to_string());
    }

    let position_id = mesh.add_attribute(float_attribute(
        GeometryAttributeType::Position,
        3,
        &input.positions,
        vertex_count,
    ));
    if let Some(bits) = options.position_bits {
        quantization.push(QuantizationRequest {
            attribute_id: position_id,
            bits,
            grid: position_grid.clone(),
        });
    }

    if options.include_normals.unwrap_or(true) {
        if let Some(normals) = channel(&input.normals, vertex_count * 3) {
            let id = mesh.add_attribute(float_attribute(
                GeometryAttributeType::Normal,
                3,
                normals,
                vertex_count,
            ));
            if let Some(bits) = options.normal_bits {
                quantization.push(QuantizationRequest {
                    attribute_id: id,
                    bits,
                    grid: None,
                });
            }
        }
    }

    if options.include_uvs.unwrap_or(true) {
        if let Some(uvs) = channel(&input.uvs, vertex_count * 2) {
            let id = mesh.add_attribute(float_attribute(
                GeometryAttributeType::TexCoord,
                2,
                uvs,
                vertex_count,
            ));
            if let Some(bits) = options.texcoord_bits {
                quantization.push(QuantizationRequest {
                    attribute_id: id,
                    bits,
                    grid: None,
                });
            }
        }
    }

    if options.include_colors.unwrap_or(true) {
        if let Some(colors) = channel(&input.colors, vertex_count * 4) {
            // Draco's quantization transform is defined for float attributes.
            // Preserve the historical Uint8 stream when the option is absent;
            // when requested, normalize the byte colors so `color_bits` reaches
            // the same transform used for the other named channels.
            let (attribute, quantization_bits) = if let Some(bits) = options.color_bits {
                let normalized: Vec<f32> = colors[..vertex_count * 4]
                    .iter()
                    .map(|value| f32::from(*value) / 255.0)
                    .collect();
                let attribute =
                    float_attribute(GeometryAttributeType::Color, 4, &normalized, vertex_count);
                (attribute, Some(bits))
            } else {
                let mut attribute = PointAttribute::new();
                attribute.init(
                    GeometryAttributeType::Color,
                    4,
                    DataType::Uint8,
                    true,
                    vertex_count,
                );
                attribute.buffer_mut().write(0, &colors[..vertex_count * 4]);
                (attribute, None)
            };
            let id = mesh.add_attribute(attribute);
            if let Some(bits) = quantization_bits {
                quantization.push(QuantizationRequest {
                    attribute_id: id,
                    bits,
                    grid: None,
                });
            }
        }
    }

    // Whatever the flat mesh could not name, put back with the type, component
    // count, component type and id it arrived with. Nothing here decides what
    // the attribute means, which is the point: a .drc that came in with a
    // second UV set or a generic goes out with it still there.
    //
    // The id is preserved rather than reassigned, because it is how a consumer
    // addresses the attribute -- glTF's Draco extension names attributes by it,
    // and renumbering would break a payload extracted from one. `add_attribute`
    // overwrites it with the attribute's position, so the ids the named
    // attributes above already took are the only ones an extra cannot keep.
    let mut taken: Vec<u32> = (0..mesh.num_attributes())
        .map(|id| mesh.attribute(id).unique_id())
        .collect();
    for extra in input.extras.iter().flatten() {
        let attribute_type = attribute_type_from_name(&extra.attribute_type)
            .ok_or_else(|| format!("unknown attribute type {}", extra.attribute_type))?;
        let data_type = data_type_from_name(&extra.data_type)
            .ok_or_else(|| format!("unknown component type {}", extra.data_type))?;
        let components = extra.components as usize;
        if components == 0 || extra.values.len() < vertex_count * components {
            return Err(format!(
                "attribute {} states {components} components and {} values for {vertex_count}                  vertices",
                extra.unique_id,
                extra.values.len(),
            ));
        }
        let width = data_type.byte_length();
        let mut attribute = PointAttribute::new();
        attribute.init(
            attribute_type,
            extra.components,
            data_type,
            extra.normalized,
            vertex_count,
        );
        let mut bytes = Vec::with_capacity(vertex_count * components * width);
        for value in extra.values.iter().take(vertex_count * components) {
            write_scalar_le(data_type, *value, &mut bytes);
        }
        attribute.buffer_mut().write(0, &bytes);
        let unique_id = if taken.contains(&extra.unique_id) {
            (0u32..).find(|id| !taken.contains(id)).unwrap()
        } else {
            extra.unique_id
        };
        attribute.set_unique_id(unique_id);
        taken.push(unique_id);
        let id = mesh.add_attribute_preserve_unique_id(attribute);
        // The grid pairs with the bits the same way the position grid pairs
        // with its own, and is refused the same way when it arrives without
        // them or when the two disagree on the attribute's width.
        let grid = match (&extra.quantization_origin, extra.quantization_range) {
            (Some(origin), Some(range)) => {
                if origin.len() != components {
                    return Err(format!(
                        "attribute {} states a quantization origin of {} components \
                         for {components}-component values",
                        extra.name.as_deref().unwrap_or("without a name"),
                        origin.len(),
                    ));
                }
                if !matches!(data_type, DataType::Float32 | DataType::Float64) {
                    return Err(format!(
                        "attribute {} is {} and cannot take a quantization grid",
                        extra.name.as_deref().unwrap_or("without a name"),
                        extra.data_type,
                    ));
                }
                Some((origin.clone(), range))
            }
            (None, None) => None,
            (Some(_), None) => {
                return Err(format!(
                    "attribute {}: quantizationOrigin needs quantizationRange to name a grid",
                    extra.name.as_deref().unwrap_or("without a name"),
                ))
            }
            (None, Some(_)) => {
                return Err(format!(
                    "attribute {}: quantizationRange needs quantizationOrigin to name a grid",
                    extra.name.as_deref().unwrap_or("without a name"),
                ))
            }
        };
        if let Some(bits) = extra.quantization_bits {
            // Quantization maps a float range onto integers. An attribute that
            // already is integers has nothing to map, and taking the request
            // silently would hand back a file that ignored it.
            if !matches!(data_type, DataType::Float32 | DataType::Float64) {
                return Err(format!(
                    "attribute {} is {} and cannot be quantized",
                    extra.name.as_deref().unwrap_or("without a name"),
                    extra.data_type,
                ));
            }
            quantization.push(QuantizationRequest {
                attribute_id: id,
                bits,
                grid,
            });
        } else if grid.is_some() {
            return Err(format!(
                "attribute {}: a quantization grid needs quantizationBits to be quantized on",
                extra.name.as_deref().unwrap_or("without a name"),
            ));
        }
        // The attribute's metadata goes back under the id the attribute ended
        // up with, which is not always the one it arrived with. Dropping it
        // here would make an export lossy in exactly the way that matters to
        // a payload whose meaning is in its names and its nested tables. A
        // caller-supplied `name` still lands in it as `"name"`, alone or
        // alongside the block that came with the attribute.
        let mut attribute_metadata = extra.metadata.clone().unwrap_or_default();
        if let Some(name) = &extra.name {
            attribute_metadata
                .set_string("name", name.clone())
                .map_err(|error| format!("attribute name {name}: {error}"))?;
        }
        if !attribute_metadata.is_empty() {
            mesh.metadata_or_insert()
                .set_attribute_metadata(unique_id, attribute_metadata);
        }
    }

    // The geometry's own metadata, same as the attributes': recoding a payload
    // that carries one without passing it back would drop exactly the keys a
    // consumer reads the payload by.
    if let Some(metadata) = input
        .metadata
        .as_ref()
        .filter(|metadata| !metadata.is_empty())
    {
        *mesh.metadata_or_insert().metadata_mut() = metadata.clone();
    }

    mesh.set_num_faces(input.indices.len() / 3);
    for (index, chunk) in input.indices.as_chunks::<3>().0.iter().enumerate() {
        mesh.set_face(
            FaceIndex(index as u32),
            [
                PointIndex(chunk[0]),
                PointIndex(chunk[1]),
                PointIndex(chunk[2]),
            ],
        );
    }
    Ok((mesh, quantization))
}

/// An optional channel, only when it covers every vertex.
///
/// A short channel is dropped rather than padded: the encoder would otherwise
/// write zeros that look like data, and a partial normal set is a bug upstream
/// rather than something to preserve.
#[cfg(feature = "write")]
fn channel<T>(values: &Option<Vec<T>>, required: usize) -> Option<&[T]> {
    values
        .as_deref()
        .filter(|values| values.len() >= required && required > 0)
}

#[cfg(feature = "write")]
fn float_attribute(
    attribute_type: GeometryAttributeType,
    components: usize,
    values: &[f32],
    vertex_count: usize,
) -> PointAttribute {
    let mut attribute = PointAttribute::new();
    attribute.init(
        attribute_type,
        components as u8,
        DataType::Float32,
        false,
        vertex_count,
    );
    attribute
        .buffer_mut()
        .update_f32s_le(0, &values[..vertex_count * components]);
    attribute
}

#[cfg(all(test, feature = "read", feature = "write"))]
mod tests {
    use super::*;

    fn declares(attributes: &[AttributeInfo], name: &str) -> bool {
        attributes
            .iter()
            .any(|attribute| attribute.attribute_type == name)
    }

    fn quad() -> MeshInput {
        MeshInput {
            positions: vec![
                0.0, 0.0, 0.0, //
                1.0, 0.0, 0.0, //
                1.0, 1.0, 0.0, //
                0.0, 1.0, 0.0,
            ],
            indices: vec![0, 1, 2, 0, 2, 3],
            normals: Some([0.0, 0.0, 1.0].repeat(4)),
            uvs: Some(vec![0.0, 0.0, 1.0, 0.0, 1.0, 1.0, 0.0, 1.0]),
            colors: None,
            extras: None,
            metadata: None,
        }
    }

    /// The decoded corners, rounded to something quantization cannot move, and
    /// sorted: Draco reorders points as it encodes, so the vertex list comes
    /// back as a set rather than as a sequence.
    fn corner_set(positions: &[f32], indices: &[u32]) -> Vec<[i32; 3]> {
        let mut corners: Vec<[i32; 3]> = indices
            .iter()
            .map(|index| {
                let base = *index as usize * 3;
                [
                    (positions[base] * 1000.0).round() as i32,
                    (positions[base + 1] * 1000.0).round() as i32,
                    (positions[base + 2] * 1000.0).round() as i32,
                ]
            })
            .collect();
        corners.sort_unstable();
        corners
    }

    /// Encode and decode across the two entry points the shell calls. Positions
    /// are quantized, so they come back near rather than equal; the topology
    /// does not get that latitude.
    #[test]
    fn test_roundtrip_through_the_js_entry_points() {
        let exported = create_drc_internal(
            &quad(),
            &ExportOptions {
                position_bits: Some(16),
                texcoord_bits: Some(12),
                ..Default::default()
            },
        );
        assert!(exported.success, "{:?}", exported.error);
        let payload = exported.binary_data.unwrap();
        assert_eq!(exported.draco_stats.unwrap().compressed_size, payload.len());

        let parsed = parse_drc_internal(&payload);
        assert!(parsed.success, "{:?}", parsed.error);
        let mesh = &parsed.meshes[0];
        assert_eq!(mesh.indices.len(), 6);
        assert_eq!(mesh.positions.len(), 12);
        assert!(declares(&parsed.attributes, "POSITION"));
        assert!(declares(&parsed.attributes, "TEX_COORD"));
        // The same six corners at the same places, however the encoder chose to
        // number them.
        assert_eq!(
            corner_set(&mesh.positions, &mesh.indices),
            corner_set(&quad().positions, &quad().indices),
        );
    }

    /// A `.drc` arrives over the network and the decoder trusts lengths the
    /// payload states. Garbage and every truncation of a real payload have to
    /// come back as errors: nothing above this catches a panic, so a panic is a
    /// trap that takes the page with it.
    #[test]
    fn test_malformed_payloads_report_rather_than_panic() {
        let garbage = parse_drc_internal(b"not a draco payload at all, but long enough to try");
        assert!(!garbage.success);
        assert!(garbage.error.is_some());

        let payload = create_drc_internal(&quad(), &ExportOptions::default())
            .binary_data
            .unwrap();
        for cut in 1..payload.len() {
            let result = parse_drc_internal(&payload[..cut]);
            assert!(!result.success, "a payload cut to {cut} bytes decoded");
            assert!(
                result.error.is_some(),
                "cut to {cut} bytes reported nothing"
            );
        }
    }

    /// Colours are the attribute the flat export path used to drop on the
    /// floor, and the encoding method is what the statistics panel had no way
    /// to name. Both are checked where they are produced.
    #[test]
    fn test_colours_survive_and_the_method_is_named() {
        let mut input = quad();
        input.colors = Some(vec![
            255, 0, 0, 255, //
            0, 255, 0, 255, //
            0, 0, 255, 255, //
            255, 255, 0, 255,
        ]);
        let exported = create_drc_internal(&input, &ExportOptions::default());
        assert!(exported.success, "{:?}", exported.error);
        let stats = exported.draco_stats.unwrap();
        assert_eq!(stats.method.as_deref(), Some("edgebreaker"));

        let parsed = parse_drc_internal(&exported.binary_data.unwrap());
        assert!(parsed.success, "{:?}", parsed.error);
        assert!(declares(&parsed.attributes, "COLOR"));
        let colors = &parsed.meshes[0].colors;
        assert_eq!(colors.len(), 16);
        // Draco renumbers the points, so the colours come back as a set.
        let mut seen: Vec<[u8; 4]> = colors.as_chunks::<4>().0.to_vec();
        seen.sort_unstable();
        assert_eq!(
            seen,
            vec![
                [0, 0, 255, 255],
                [0, 255, 0, 255],
                [255, 0, 0, 255],
                [255, 255, 0, 255],
            ],
        );
    }

    /// Sequential is not a request the caller makes here; it is what the
    /// encoder settles on at the fastest speed, and the panel reports the
    /// decision rather than the ask.
    #[test]
    fn test_the_fastest_speed_reports_sequential() {
        let exported = create_drc_internal(
            &quad(),
            &ExportOptions {
                encoding_speed: Some(10),
                ..Default::default()
            },
        );
        assert!(exported.success, "{:?}", exported.error);
        assert_eq!(
            exported.draco_stats.unwrap().method.as_deref(),
            Some("sequential"),
        );
    }

    /// Forcing overrides what speed alone would have picked, in both
    /// directions: EdgeBreaker at speed 10, where auto always chooses
    /// sequential, and sequential well below 10, where auto always chooses
    /// EdgeBreaker.
    /// A splat is positions plus per-point attributes and no connectivity.
    ///
    /// The extras carry what a PLY reader with generic attributes turned on
    /// would have produced, so this is the shape the whole path ends in.
    #[cfg(feature = "write")]
    fn splat_points() -> MeshInput {
        MeshInput {
            positions: vec![0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 1.0, 1.0, 0.0],
            indices: vec![],
            normals: None,
            uvs: None,
            colors: None,
            metadata: None,
            extras: Some(vec![ExtraAttribute {
                attribute_type: "GENERIC".to_string(),
                components: 1,
                data_type: "float32".to_string(),
                unique_id: 7,
                normalized: false,
                name: None,
                metadata: None,
                quantization_bits: None,
                quantization_origin: None,
                quantization_range: None,
                values: vec![-3.0, -2.0, -1.0, 0.0],
            }]),
        }
    }

    /// Metadata rides both ways through the entry points: a geometry-level
    /// block and a per-attribute block written in come back from a decode,
    /// and a name given alongside an attribute's own block loses neither.
    #[test]
    fn test_metadata_round_trips_through_the_entry_points() {
        let mut input = splat_points();
        input.metadata = Some({
            let mut metadata = Metadata::new();
            metadata.set_i32("sh_degree", 3).unwrap();
            metadata.set_string("producer", "test").unwrap();
            metadata
        });
        let extra = &mut input.extras.as_mut().unwrap()[0];
        extra.name = Some("opacity".to_string());
        extra.metadata = Some({
            let mut metadata = Metadata::new();
            metadata
                .set_f64_array("transform", &[1.0, 0.0, 0.0])
                .unwrap();
            metadata
        });
        let exported = create_drc_internal(
            &input,
            &ExportOptions {
                point_cloud: Some(true),
                ..Default::default()
            },
        );
        assert!(exported.success, "{:?}", exported.error);
        let parsed = parse_drc_internal(&exported.binary_data.expect("a payload"));
        assert!(parsed.success, "{:?}", parsed.error);

        let metadata = parsed.metadata.as_ref().expect("geometry metadata");
        assert_eq!(metadata.get_i32("sh_degree"), Some(3));
        assert_eq!(metadata.get_string("producer"), Some("test"));

        let extra = &parsed.meshes[0].extras[0];
        let attribute_metadata = extra.metadata.as_ref().expect("attribute metadata");
        assert_eq!(attribute_metadata.get_string("name"), Some("opacity"));
        assert_eq!(
            attribute_metadata.get_f64_array("transform"),
            Some(vec![1.0, 0.0, 0.0])
        );

        // The declaration list carries the same block, so a reader that never
        // touches the extras still sees it.
        let declared = &parsed.attributes[1];
        assert_eq!(
            declared
                .metadata
                .as_ref()
                .and_then(|metadata| metadata.get_string("name")),
            Some("opacity")
        );
    }

    /// A named generic keeps its name through a write and a read, and takes the
    /// bits it asks for rather than being stored at full width.
    ///
    /// Both halves are what a splat payload depends on: the name is the only
    /// thing that says which of sixty generics is `opacity`, and the bits are
    /// the only way a generic reaches the integer coder at all.
    #[test]
    fn test_a_named_extra_keeps_its_name_and_takes_its_own_bits() {
        let input = |bits: Option<i32>| {
            let mut input = splat_points();
            let extra = &mut input.extras.as_mut().unwrap()[0];
            extra.name = Some("opacity".to_string());
            extra.quantization_bits = bits;
            // Off a two-bit grid on purpose, so quantizing has to move them.
            extra.values = vec![-3.0, -2.2, -0.9, 0.0];
            input
        };
        let options = ExportOptions {
            point_cloud: Some(true),
            ..Default::default()
        };
        let read_back = |input: MeshInput| {
            let exported = create_drc_internal(&input, &options);
            assert!(exported.success, "{:?}", exported.error);
            let parsed = parse_drc_internal(&exported.binary_data.expect("a payload"));
            assert!(parsed.success, "{:?}", parsed.error);
            let extra = parsed.meshes[0].extras[0].clone();
            assert_eq!(extra.name.as_deref(), Some("opacity"), "the name was lost");
            extra.values
        };

        assert_eq!(
            read_back(input(None)),
            vec![-3.0, -2.2f32 as f64, -0.9f32 as f64, 0.0],
            "without a budget the values come back exactly"
        );
        let quantized = read_back(input(Some(2)));
        // Two bits over [-3, 0] is a step of one.
        for (value, expected) in quantized.iter().zip([-3.0, -2.0, -1.0, 0.0]) {
            assert!(
                (value - expected).abs() < 1e-6,
                "{quantized:?} is not on the two-bit grid"
            );
        }
    }

    /// A grid the caller names reaches the encoder and is what the decoded
    /// values sit on: the measured bounds would have put these values on a
    /// different grid entirely, and one value lies outside the named grid and
    /// comes back on its edge.
    #[test]
    fn test_an_explicit_grid_reaches_the_encoder() {
        let mut input = splat_points();
        let extra = &mut input.extras.as_mut().unwrap()[0];
        extra.quantization_bits = Some(8);
        extra.quantization_origin = Some(vec![0.0]);
        extra.quantization_range = Some(2.0);
        // One point inside the grid, one below its origin, one past its top,
        // one on the top edge.
        extra.values = vec![1.0, -1.0, 3.0, 2.0];
        let exported = create_drc_internal(
            &input,
            &ExportOptions {
                point_cloud: Some(true),
                ..Default::default()
            },
        );
        assert!(exported.success, "{:?}", exported.error);
        let parsed = parse_drc_internal(&exported.binary_data.expect("a payload"));
        assert!(parsed.success, "{:?}", parsed.error);
        let step = 2.0f64 / 255.0;
        for value in &parsed.meshes[0].extras[0].values {
            assert!(
                (0.0..=2.0).contains(value),
                "{value} came back off the grid it was clamped onto"
            );
            let distance = (value / step).round() * step - value;
            assert!(distance.abs() < step / 2.0, "{value} is not on the grid");
        }

        // And a half-named grid is refused rather than quietly ignored.
        let mut half = input.clone();
        let extra = &mut half.extras.as_mut().unwrap()[0];
        extra.quantization_range = None;
        let exported = create_drc_internal(
            &half,
            &ExportOptions {
                point_cloud: Some(true),
                ..Default::default()
            },
        );
        assert!(!exported.success);
        assert!(
            exported
                .error
                .as_deref()
                .unwrap_or("")
                .contains("quantizationOrigin"),
            "{:?}",
            exported.error
        );
    }

    /// The position grid rides with `position_bits`, and a grid without its
    /// bits is refused.
    #[test]
    fn test_a_position_grid_needs_its_bits() {
        let grid =
            |options: ExportOptions| create_drc_internal(&quad(), &ExportOptions { ..options });
        let exported = grid(ExportOptions {
            position_bits: Some(10),
            position_origin: Some(vec![-1.0, -1.0, -1.0]),
            position_range: Some(4.0),
            ..Default::default()
        });
        assert!(exported.success, "{:?}", exported.error);

        let refused = grid(ExportOptions {
            position_origin: Some(vec![-1.0, -1.0, -1.0]),
            position_range: Some(4.0),
            ..Default::default()
        });
        assert!(!refused.success);
        assert!(
            refused
                .error
                .as_deref()
                .unwrap_or("")
                .contains("position_bits"),
            "{:?}",
            refused.error
        );
    }

    /// Quantization maps floats onto integers, so asking it of an integer
    /// attribute is refused rather than ignored.
    #[test]
    fn test_quantizing_an_integer_extra_is_refused() {
        let mut input = splat_points();
        let extra = &mut input.extras.as_mut().unwrap()[0];
        extra.data_type = "uint16".to_string();
        extra.values = vec![0.0, 1.0, 2.0, 3.0];
        extra.quantization_bits = Some(4);
        let exported = create_drc_internal(
            &input,
            &ExportOptions {
                point_cloud: Some(true),
                ..Default::default()
            },
        );
        assert!(!exported.success);
        assert!(
            exported
                .error
                .as_deref()
                .unwrap_or("")
                .contains("cannot be quantized"),
            "{:?}",
            exported.error
        );
    }

    /// The two point-cloud options reach the encoder, and only when asked.
    ///
    /// Both are worth whole percents on real data and nothing at all on four
    /// points, so the test that they arrived cannot be a size comparison. It
    /// is a byte comparison instead: off, the stream must be exactly what the
    /// crate wrote before these existed; on, the spatial order must move the
    /// points, which the tag attribute follows.
    #[test]
    fn test_the_point_cloud_options_reach_the_encoder() {
        let points = || MeshInput {
            // Deliberately handed in against the grain of space, so a spatial
            // order has something to change.
            positions: vec![
                0.0, 0.0, 0.0, 9.0, 9.0, 9.0, 1.0, 0.0, 0.0, 9.0, 8.0, 9.0, 0.0, 1.0, 0.0, 8.0,
                9.0, 9.0,
            ],
            indices: vec![],
            normals: None,
            uvs: None,
            colors: None,
            metadata: None,
            extras: Some(vec![ExtraAttribute {
                attribute_type: "GENERIC".to_string(),
                components: 1,
                data_type: "float32".to_string(),
                unique_id: 7,
                normalized: false,
                name: None,
                metadata: None,
                quantization_bits: None,
                quantization_origin: None,
                quantization_range: None,
                values: vec![0.0, 1.0, 2.0, 3.0, 4.0, 5.0],
            }]),
        };
        let encode = |configure: fn(&mut ExportOptions)| {
            let mut options = ExportOptions {
                point_cloud: Some(true),
                encoding_method: Some(1),
                ..Default::default()
            };
            configure(&mut options);
            let exported = create_drc_internal(&points(), &options);
            assert!(exported.success, "{:?}", exported.error);
            exported.binary_data.expect("a payload")
        };

        let plain = encode(|_| {});
        assert_eq!(
            plain,
            encode(|options| {
                options.prediction_search = Some(false);
                options.spatial_point_order = Some(false);
            }),
            "asking for the defaults must write what asking for nothing writes"
        );

        let sorted = encode(|options| options.spatial_point_order = Some(true));
        assert_ne!(plain, sorted, "the spatial order never reached the encoder");

        // And it reordered rather than corrupting: the tags come back as a
        // permutation of what went in.
        let mut decoded = draco_core::PointCloud::new();
        draco_core::PointCloudDecoder::new()
            .decode(&mut draco_core::DecoderBuffer::new(&sorted), &mut decoded)
            .expect("a stream this module wrote must decode");
        assert_eq!(decoded.num_points(), 6);
        let tag = decoded.attribute(1);
        let stride = tag.byte_stride() as usize;
        let mut tags: Vec<i64> = (0..6)
            .map(|point| {
                let mut bytes = [0u8; 4];
                tag.buffer().read(point * stride, &mut bytes);
                f32::from_le_bytes(bytes).round() as i64
            })
            .collect();
        tags.sort_unstable();
        assert_eq!(
            tags,
            vec![0, 1, 2, 3, 4, 5],
            "the reorder lost or duplicated a point"
        );

        // The search is asserted to arrive, not to pay: on six points there is
        // nothing for it to find, so it must leave the stream alone.
        assert_eq!(
            plain,
            encode(|options| options.prediction_search = Some(true)),
            "the search changed a stream it had nothing to improve"
        );
    }

    /// `point_order_search` behaves like its two siblings: on a cloud too
    /// small for anything to be found it writes what asking for nothing
    /// writes, and on a mesh, which the option does not act on, it changes
    /// nothing at all.
    #[test]
    fn test_point_order_search_leaves_small_clouds_and_meshes_alone() {
        let cloud = |configure: fn(&mut ExportOptions)| {
            let mut options = ExportOptions {
                point_cloud: Some(true),
                encoding_method: Some(1),
                ..Default::default()
            };
            configure(&mut options);
            let exported = create_drc_internal(&splat_points(), &options);
            assert!(exported.success, "{:?}", exported.error);
            exported.binary_data.expect("a payload")
        };
        let plain = cloud(|_| {});
        assert_eq!(
            plain,
            cloud(|options| options.point_order_search = Some(true)),
            "the order search changed a stream it had nothing to improve"
        );

        // A mesh with faces: a stream worth protecting from an option that
        // has no business in it.
        let mesh = |configure: fn(&mut ExportOptions)| {
            let mut options = ExportOptions::default();
            configure(&mut options);
            let exported = create_drc_internal(&quad(), &options);
            assert!(exported.success, "{:?}", exported.error);
            exported.binary_data.expect("a payload")
        };
        assert_eq!(
            mesh(|_| {}),
            mesh(|options| options.point_order_search = Some(true)),
            "the order search reached the mesh coder"
        );
    }

    #[test]
    fn test_point_cloud_option_writes_a_point_cloud_and_is_off_by_default() {
        let as_mesh = create_drc_internal(&splat_points(), &ExportOptions::default());
        assert!(as_mesh.success, "{:?}", as_mesh.error);
        let mesh_method = as_mesh.draco_stats.unwrap().method;
        assert!(
            matches!(
                mesh_method.as_deref(),
                Some("sequential") | Some("edgebreaker")
            ),
            "without the option the input is still encoded as a mesh, got {mesh_method:?}"
        );

        let as_points = create_drc_internal(
            &splat_points(),
            &ExportOptions {
                point_cloud: Some(true),
                ..Default::default()
            },
        );
        assert!(as_points.success, "{:?}", as_points.error);
        let stats = as_points.draco_stats.unwrap();
        assert!(
            matches!(
                stats.method.as_deref(),
                Some("kd-tree") | Some("sequential points")
            ),
            "the point-cloud coders are named for what they are, got {:?}",
            stats.method
        );

        // And the stream decodes as a point cloud carrying every point.
        let bytes = as_points.binary_data.expect("a payload");
        let mut decoded = draco_core::PointCloud::new();
        draco_core::PointCloudDecoder::new()
            .decode(&mut draco_core::DecoderBuffer::new(&bytes), &mut decoded)
            .expect("a stream this module wrote must decode");
        assert_eq!(decoded.num_points(), 4);
        assert_eq!(
            decoded.num_attributes(),
            2,
            "position and the carried extra"
        );
    }

    #[test]
    fn test_encoding_method_overrides_the_speed_default() {
        let forced_edgebreaker = create_drc_internal(
            &quad(),
            &ExportOptions {
                encoding_speed: Some(10),
                encoding_method: Some(2),
                ..Default::default()
            },
        );
        assert!(forced_edgebreaker.success, "{:?}", forced_edgebreaker.error);
        assert_eq!(
            forced_edgebreaker.draco_stats.unwrap().method.as_deref(),
            Some("edgebreaker"),
        );

        let forced_sequential = create_drc_internal(
            &quad(),
            &ExportOptions {
                encoding_speed: Some(4),
                encoding_method: Some(1),
                ..Default::default()
            },
        );
        assert!(forced_sequential.success, "{:?}", forced_sequential.error);
        assert_eq!(
            forced_sequential.draco_stats.unwrap().method.as_deref(),
            Some("sequential"),
        );

        // 0 (and absent) still means "auto": unforced, speed 4 is EdgeBreaker.
        let auto = create_drc_internal(
            &quad(),
            &ExportOptions {
                encoding_speed: Some(4),
                encoding_method: Some(0),
                ..Default::default()
            },
        );
        assert_eq!(
            auto.draco_stats.unwrap().method.as_deref(),
            Some("edgebreaker")
        );
    }

    /// A payload may carry more than the flat mesh has room for: Draco puts no
    /// limit on how many attributes of a type it stores, and glTF's own Draco
    /// extension keeps joints and weights as generics. Those used to arrive and
    /// vanish without a word; now the file says what it contains and the shell
    /// is told what it did not get.
    #[test]
    fn test_extra_attributes_are_declared_and_reported() {
        use draco_core::encoder_buffer::EncoderBuffer;
        use draco_core::encoder_options::EncoderOptions;
        use draco_core::mesh_encoder::MeshEncoder;

        let input = quad();
        let (mut mesh, _) = mesh_input_to_core_mesh(&input, &ExportOptions::default()).unwrap();
        let vertices = input.positions.len() / 3;
        // A second texture coordinate set and one generic attribute, which is
        // the shape a lightmapped, skinned asset arrives in.
        mesh.add_attribute(float_attribute(
            GeometryAttributeType::TexCoord,
            2,
            &vec![0.25f32; vertices * 2],
            vertices,
        ));
        mesh.add_attribute(float_attribute(
            GeometryAttributeType::Generic,
            4,
            &vec![0.5f32; vertices * 4],
            vertices,
        ));

        let mut encoder = MeshEncoder::new();
        encoder.set_mesh(mesh);
        let mut output = EncoderBuffer::new();
        encoder.encode(&EncoderOptions::new(), &mut output).unwrap();

        let parsed = parse_drc_internal(output.data());
        assert!(parsed.success, "{:?}", parsed.error);
        assert_eq!(parsed.attributes.len(), 5, "{:?}", parsed.attributes.len());
        let unread: Vec<&str> = parsed
            .attributes
            .iter()
            .filter(|attribute| !attribute.read)
            .map(|attribute| attribute.attribute_type.as_str())
            .collect();
        assert_eq!(unread, vec!["TEX_COORD", "GENERIC"]);
        assert_eq!(parsed.warnings.len(), 2, "{:?}", parsed.warnings);
        assert!(parsed
            .warnings
            .iter()
            .all(|warning| warning.contains("interprets")));
        // And the one of each type the flat mesh does read still arrives.
        assert_eq!(parsed.meshes[0].uvs.len(), vertices * 2);

        // The uninterpreted ones came through whole, and go back out the same.
        let extras = &parsed.meshes[0].extras;
        assert_eq!(extras.len(), 2);
        assert_eq!(extras[0].attribute_type, "TEX_COORD");
        assert_eq!(extras[0].components, 2);
        assert_eq!(extras[0].data_type, "float32");
        assert_eq!(extras[0].values, vec![0.25f64; vertices * 2]);
        assert_eq!(extras[1].attribute_type, "GENERIC");
        assert_eq!(extras[1].components, 4);
        assert_eq!(extras[1].values, vec![0.5f64; vertices * 4]);

        // Ids well past the attribute count, so a writer that renumbers by
        // position rather than preserving them fails here.
        let mut relabelled = extras.clone();
        relabelled[0].unique_id = 11;
        relabelled[1].unique_id = 12;
        let mut again = quad();
        again.extras = Some(relabelled.clone());
        let rewritten = create_drc_internal(&again, &ExportOptions::default());
        assert!(rewritten.success, "{:?}", rewritten.error);
        let reparsed = parse_drc_internal(&rewritten.binary_data.unwrap());
        assert!(reparsed.success, "{:?}", reparsed.error);
        let round_tripped = &reparsed.meshes[0].extras;
        assert_eq!(round_tripped.len(), 2);
        for (before, after) in relabelled.iter().zip(round_tripped.iter()) {
            assert_eq!(after.attribute_type, before.attribute_type);
            assert_eq!(after.components, before.components);
            assert_eq!(after.data_type, before.data_type);
            assert_eq!(after.unique_id, before.unique_id);
            assert_eq!(after.values, before.values);
        }
    }

    #[test]
    fn test_encoder_rejects_an_index_past_the_last_vertex() {
        let mut mesh = quad();
        mesh.indices = vec![0, 1, 99];
        let result = create_drc_internal(&mesh, &ExportOptions::default());
        assert!(!result.success);
        assert!(result.error.unwrap().contains("past the last vertex"));
    }
}
