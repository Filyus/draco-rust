//! Atomic writing of materialized primitive geometry into lossless documents.

use crate::json::Value;
use crate::{
    ComponentType, Error, GeometryError, Import, MeshIndex, PackedAttribute, PackedGeometry,
    PrimitiveIndex, Result, ValidationProfile,
};

/// Storage selected for newly written primitive geometry.
#[derive(Clone, Copy, Debug, Default)]
pub enum GeometryEncoding {
    /// Store geometry in ordinary glTF accessors.
    #[default]
    Raw,
    /// Encode geometry with the Draco extension selected by the options.
    #[cfg(feature = "draco-encode")]
    Draco(crate::CompressionOptions),
}

/// Options controlling one geometry write operation.
#[derive(Clone, Copy, Debug, Default)]
pub struct GeometryWriteOptions {
    /// Binary storage used by the destination primitive.
    pub encoding: GeometryEncoding,
}

/// Why source resource bytes were conservatively retained after a write.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreserveReason {
    /// Existing resources may still be referenced by another core object or
    /// by an extension whose binary-reference semantics are not remapped.
    ExistingReferences,
}

/// Measured result of one atomic geometry write.
#[derive(Clone, Debug)]
pub struct GeometryWriteReport {
    /// Primitive changed by the operation.
    pub primitive: PrimitiveIndex,
    /// Storage selected by the caller.
    pub encoding: GeometryEncoding,
    /// Total resolved bytes before the operation.
    pub source_bytes: usize,
    /// Total resolved bytes after the operation.
    pub output_bytes: usize,
    /// Bytes in the newly generated geometry payload.
    pub encoded_bytes: usize,
    /// Bytes proven unreachable and removed.
    pub reclaimed_bytes: usize,
    /// Reasons preventing more aggressive source-resource reclamation.
    pub preserve_reasons: Vec<PreserveReason>,
}

impl Import {
    /// Replaces one primitive's geometry atomically.
    ///
    /// Raw storage is the default. The existing material, `extras`, morph
    /// targets with the same vertex count, and unrelated extensions remain on
    /// the primitive. Shared source accessors are never modified in place.
    pub fn write_primitive(
        &mut self,
        primitive: PrimitiveIndex,
        geometry: &PackedGeometry,
        options: GeometryWriteOptions,
    ) -> Result<GeometryWriteReport> {
        geometry.validate_with_quantization(self.validation_profile(), self.mesh_quantization())?;
        let mut candidate = self.clone();
        let source_bytes = total_bytes(&candidate)?;
        let raw_bytes = candidate.write_raw_primitive_inner(primitive, geometry)?;
        #[allow(unused_mut)]
        let mut report = GeometryWriteReport {
            primitive,
            encoding: options.encoding,
            source_bytes,
            output_bytes: total_bytes(&candidate)?,
            encoded_bytes: raw_bytes,
            reclaimed_bytes: 0,
            preserve_reasons: if source_bytes == 0 {
                Vec::new()
            } else {
                vec![PreserveReason::ExistingReferences]
            },
        };
        #[cfg(feature = "draco-encode")]
        if let GeometryEncoding::Draco(draco) = options.encoding {
            let compressed =
                candidate.compress_primitive(primitive.mesh, primitive.primitive, draco)?;
            report.output_bytes = compressed.output_bytes;
            report.encoded_bytes = compressed.encoded_bytes;
            report.reclaimed_bytes = compressed.reclaimed_bytes;
            if compressed.reclaimed_bytes > 0 {
                report.preserve_reasons.clear();
            }
        }
        candidate.validate_after_write()?;
        *self = candidate;
        Ok(report)
    }

    /// Appends packed geometry to an existing mesh atomically.
    ///
    /// Returns the stable location accepted by [`Import::read_primitive`] and
    /// [`Import::write_primitive`].
    pub fn push_primitive(
        &mut self,
        mesh: MeshIndex,
        geometry: &PackedGeometry,
        options: GeometryWriteOptions,
    ) -> Result<PrimitiveIndex> {
        let mut candidate = self.clone();
        let primitives = candidate
            .document_mut()
            .as_value_mut()
            .get_mut("meshes")
            .and_then(Value::as_array_mut)
            .and_then(|meshes| meshes.get_mut(mesh.0))
            .and_then(|mesh| mesh.get_mut("primitives"))
            .and_then(Value::as_array_mut)
            .ok_or_else(|| Error::Validation(vec!["mesh primitives are invalid".into()]))?;
        let primitive = PrimitiveIndex::new(mesh, primitives.len());
        primitives.push(Value::object([("attributes", Value::Object(Vec::new()))]));
        candidate.write_primitive(primitive, geometry, options)?;
        *self = candidate;
        Ok(primitive)
    }

    /// Creates a minimal scene containing one packed primitive.
    ///
    /// ```
    /// use draco_gltf::{
    ///     ComponentType, GeometryWriteOptions, Import, PackedAttribute,
    ///     PackedGeometry, PrimitiveMode, ValidationProfile,
    /// };
    ///
    /// let position = PackedAttribute::new(
    ///     "POSITION", 1, 3, ComponentType::F32, false, vec![0; 12],
    /// )?;
    /// let geometry = PackedGeometry::new(PrimitiveMode::Points, vec![position], None)?;
    /// let scene = Import::from_geometry(
    ///     &geometry,
    ///     ValidationProfile::Gltf20,
    ///     GeometryWriteOptions::default(),
    /// )?;
    /// assert_eq!(scene.document().meshes().len(), 1);
    /// # Ok::<(), draco_gltf::Error>(())
    /// ```
    pub fn from_geometry(
        geometry: &PackedGeometry,
        profile: ValidationProfile,
        options: GeometryWriteOptions,
    ) -> Result<Self> {
        let quantized = match geometry.validate(profile) {
            Ok(()) => false,
            Err(core_error) => {
                geometry
                    .validate_with_quantization(profile, true)
                    .map_err(|_| core_error)?;
                true
            }
        };
        let version = match profile {
            ValidationProfile::Gltf20 => "2.0",
            ValidationProfile::Gltf21Draft => "2.1",
        };
        let document = format!(
            "{{\"asset\":{{\"version\":\"{version}\"}},\"buffers\":[],\"bufferViews\":[],\"accessors\":[],\"meshes\":[{{\"primitives\":[]}}],\"nodes\":[{{\"mesh\":0}}],\"scenes\":[{{\"nodes\":[0]}}],\"scene\":0}}"
        );
        let mut import = crate::parse(document.as_bytes(), profile)?;
        if quantized {
            let root = import.document_mut().as_value_mut();
            for field in ["extensionsUsed", "extensionsRequired"] {
                root[field] =
                    Value::Array(vec![Value::from(crate::attribute_rules::MESH_QUANTIZATION)]);
            }
        }
        import.push_primitive(MeshIndex(0), geometry, options)?;
        Ok(import)
    }

    pub(crate) fn write_raw_primitive_inner(
        &mut self,
        location: PrimitiveIndex,
        geometry: &PackedGeometry,
    ) -> Result<usize> {
        let primitive = self
            .document()
            .primitive(location.mesh, location.primitive)
            .ok_or_else(|| Error::Validation(vec!["primitive is out of range".into()]))?;
        validate_morph_targets(self, primitive, geometry.vertex_count())?;
        let (encoded_bytes, replaced) =
            self.rewrite_raw_primitive(location, geometry, &mut RootSlots::default())?;
        remove_unused_draco_name(self.document_mut().as_value_mut());
        self.move_unique_ids_to_replacements(&replaced)?;
        Ok(encoded_bytes)
    }

    /// Replaces a primitive's geometry with `geometry`, written uncompressed
    /// into a buffer of its own. Returns the bytes written and the accessors
    /// it replaced, as `(old, new)`, for
    /// [`Self::move_unique_ids_to_replacements`]. Only the primitive and the
    /// arrays it appends to are touched, through the document's tree, so a
    /// caller rewriting many primitives pays for the document once: what spans
    /// it -- the extension lists, unique IDs, validation -- is the caller's,
    /// and so is [`validate_morph_targets`], which reads through a tape: the
    /// tree reads a number's lexeme in full on every read.
    ///
    /// It is not atomic: it appends the buffer and its views before
    /// `position_bounds` can fail. Every caller runs it on a copy it drops on
    /// error -- `write_primitive`, `compress_primitive` and
    /// `decompress_in_place` alike.
    ///
    /// `slots` remembers where the root arrays it writes sit among the root's
    /// members, for a caller rewriting many primitives: a root lookup scans
    /// every member, and a root may carry any number of unknown ones.
    pub(crate) fn rewrite_raw_primitive(
        &mut self,
        location: PrimitiveIndex,
        geometry: &PackedGeometry,
        slots: &mut RootSlots,
    ) -> Result<(usize, Vec<(usize, usize)>)> {
        let (meshes, [accessors, buffer_views, buffers]) =
            slots.locate(self.document_mut().as_value_mut())?;
        let members = self.document().as_value().as_object().unwrap_or(&[]);
        let root_array =
            |slot: Option<usize>| slot.and_then(|slot| members.get(slot)?.1.as_array());
        let source = root_array(meshes)
            .and_then(|meshes| meshes.get(location.mesh.0))
            .and_then(|mesh| mesh.get("primitives"))
            .and_then(Value::as_array)
            .and_then(|primitives| primitives.get(location.primitive))
            .ok_or_else(|| Error::Validation(vec!["primitive is out of range".into()]))?;
        let source_attributes: Vec<(String, usize)> = source
            .get("attributes")
            .and_then(Value::as_object)
            .unwrap_or(&[])
            .iter()
            .filter_map(|(semantic, accessor)| {
                Some((semantic.clone(), usize::try_from(accessor.as_u64()?).ok()?))
            })
            .collect();
        let source_indices = source
            .get("indices")
            .and_then(Value::as_u64)
            .and_then(|index| usize::try_from(index).ok());
        // What a replacement keeps of the accessor it replaces: its `name`
        // and `extras`, which describe the attribute rather than its bytes,
        // and bounds, recomputed from the new values where the old accessor
        // had them. Its `extensions` may describe the old bytes, and go.
        let accessor_of =
            |index: Option<usize>| index.and_then(|index| root_array(Some(accessors))?.get(index));
        let kept = |accessor: Option<&Value>| -> (Vec<(String, Value)>, bool) {
            let Some(accessor) = accessor else {
                return (Vec::new(), false);
            };
            let members = ["name", "extras"]
                .into_iter()
                .filter_map(|name| Some((name.to_owned(), accessor.get(name)?.clone())))
                .collect();
            (
                members,
                accessor.get("min").is_some() || accessor.get("max").is_some(),
            )
        };
        let attribute_kept: Vec<(Vec<(String, Value)>, bool)> = geometry
            .attributes()
            .iter()
            .map(|attribute| {
                let source = source_attributes
                    .iter()
                    .find(|(semantic, _)| semantic == attribute.semantic())
                    .map(|(_, index)| *index);
                kept(accessor_of(source))
            })
            .collect();
        let (index_kept, _) = kept(accessor_of(source_indices));

        let buffer_index = self.resources.buffers.len();
        let mut bytes = Vec::new();
        let mut views = Vec::new();
        for attribute in geometry.attributes() {
            pad_to_four(&mut bytes);
            let offset = bytes.len();
            let width = attribute.component_type().byte_width();
            let element = width * usize::from(attribute.components());
            let stride = element.next_multiple_of(4);
            if stride == element {
                bytes.extend_from_slice(attribute.bytes());
            } else {
                for value in attribute.bytes().chunks_exact(element) {
                    bytes.extend_from_slice(value);
                    pad_to_four(&mut bytes);
                }
            }
            let byte_stride = (stride != element
                || width < 4 && self.validation_profile() == ValidationProfile::Gltf21Draft)
                .then_some(stride);
            views.push((offset, bytes.len() - offset, 34962u32, byte_stride));
        }
        let index_view = if let Some(indices) = geometry.indices() {
            pad_to_four(&mut bytes);
            let offset = bytes.len();
            bytes.extend_from_slice(indices.bytes());
            views.push((offset, indices.bytes().len(), 34963u32, None));
            Some(views.len() - 1)
        } else {
            None
        };
        let encoded_bytes = bytes.len();

        let root_members = self
            .document_mut()
            .as_value_mut()
            .as_object_mut()
            .ok_or_else(|| Error::Validation(vec!["glTF root is not an object".into()]))?;
        // `locate` made each array exist and found it; nothing between there
        // and here adds or removes a root member.
        root_array_at(root_members, buffers)?
            .push(Value::object([("byteLength", Value::from(bytes.len()))]));
        let first_view = root_array_at(root_members, buffer_views)?.len();
        for (offset, length, target, stride) in &views {
            let mut view = Value::object([
                ("buffer", Value::from(buffer_index)),
                ("byteOffset", Value::from(*offset)),
                ("byteLength", Value::from(*length)),
                ("target", Value::from(*target as u64)),
            ]);
            if let Some(stride) = stride {
                view["byteStride"] = Value::from(*stride);
            }
            root_array_at(root_members, buffer_views)?.push(view);
        }

        let first_accessor = root_array_at(root_members, accessors)?.len();
        for (offset, attribute) in geometry.attributes().iter().enumerate() {
            let mut accessor = Value::object([
                ("bufferView", Value::from(first_view + offset)),
                (
                    "componentType",
                    Value::from(attribute.component_type().to_gltf() as u64),
                ),
                ("count", Value::from(attribute.count())),
                ("type", Value::from(accessor_type(attribute.components()))),
            ]);
            if attribute.normalized() {
                accessor["normalized"] = Value::Bool(true);
            }
            let (members, bounded) = &attribute_kept[offset];
            if attribute.semantic() == "POSITION" {
                let (min, max) = position_bounds(attribute)?;
                accessor["min"] = Value::Array(min);
                accessor["max"] = Value::Array(max);
            } else if *bounded && !attribute.normalized() {
                // Bounds glTF does not require are recomputed where they can
                // be; a normalized accessor's would need its normalization.
                if let Ok((min, max)) = position_bounds(attribute) {
                    accessor["min"] = Value::Array(min);
                    accessor["max"] = Value::Array(max);
                }
            }
            for (name, value) in members {
                accessor[name.as_str()] = value.clone();
            }
            root_array_at(root_members, accessors)?.push(accessor);
        }
        let index_accessor = if let (Some(indices), Some(view)) = (geometry.indices(), index_view) {
            let index = root_array_at(root_members, accessors)?.len();
            let mut accessor = Value::object([
                ("bufferView", Value::from(first_view + view)),
                (
                    "componentType",
                    Value::from(indices.component_type().to_gltf() as u64),
                ),
                ("count", Value::from(indices.count())),
                ("type", Value::from("SCALAR")),
            ]);
            for (name, value) in &index_kept {
                accessor[name.as_str()] = value.clone();
            }
            root_array_at(root_members, accessors)?.push(accessor);
            Some(index)
        } else {
            None
        };

        let primitive = root_array_at(
            root_members,
            meshes.ok_or_else(|| Error::Validation(vec!["primitive is out of range".into()]))?,
        )?[location.mesh.0]["primitives"]
            .as_array_mut()
            .and_then(|primitives| primitives.get_mut(location.primitive))
            .ok_or_else(|| Error::Validation(vec!["primitive changed during write".into()]))?;
        primitive["mode"] = Value::from(geometry.mode().to_gltf() as u64);
        primitive["attributes"] = Value::Object(
            geometry
                .attributes()
                .iter()
                .enumerate()
                .map(|(offset, attribute)| {
                    (
                        attribute.semantic().to_owned(),
                        Value::from(first_accessor + offset),
                    )
                })
                .collect(),
        );
        if let Some(index) = index_accessor {
            primitive["indices"] = Value::from(index);
        } else {
            remove_key(primitive, "indices");
        }
        remove_draco_extension(primitive);
        self.resources.buffers.push(bytes);
        let mut replaced: Vec<(usize, usize)> = source_attributes
            .iter()
            .filter_map(|(semantic, source)| {
                let offset = geometry
                    .attributes()
                    .iter()
                    .position(|attribute| attribute.semantic() == semantic)?;
                Some((*source, first_accessor + offset))
            })
            .collect();
        if let (Some(source), Some(index)) = (source_indices, index_accessor) {
            replaced.push((source, index));
        }
        Ok((encoded_bytes, replaced))
    }

    /// A glTF 2.1 unique ID naming an accessor the rewritten primitive no
    /// longer uses, and nothing else does, moves to the accessor that
    /// `replaced` it, as the accessor of the same attribute; whatever the new
    /// accessor lacks then names nothing and is refused. An accessor still
    /// used elsewhere keeps its IDs, and so does every accessor while the
    /// document uses an extension no handler describes.
    pub(crate) fn move_unique_ids_to_replacements(
        &mut self,
        replaced: &[(usize, usize)],
    ) -> Result<()> {
        if replaced.is_empty() || self.document().unique_ids().next().is_none() {
            return Ok(());
        }
        let document = self.document();
        let root = document.as_value();
        // An extension with no handler may hold an accessor index this crate
        // cannot see, so a replaced accessor may still be in use: its IDs
        // then stay with it, still naming what they named.
        let opaque = root
            .get("extensionsUsed")
            .and_then(Value::as_array)
            .is_some_and(|names| {
                names.iter().any(|name| {
                    name.as_str().is_none_or(|name| {
                        !self.extensions.allows_binary_transform(name)
                            && !matches!(
                                name,
                                crate::attribute_rules::MESH_QUANTIZATION
                                    | crate::extensions::EXT_MESHOPT_COMPRESSION
                                    | crate::extensions::KHR_MESHOPT_COMPRESSION
                            )
                    })
                })
            });
        if opaque {
            return document.check_unique_ids_resolve("rewriting a primitive");
        }
        let mut used = vec![false; root["accessors"].as_array().map_or(0, <[Value]>::len)];
        visit_core_accessor_refs(root, &mut used)?;
        let mut views = vec![false; root["bufferViews"].as_array().map_or(0, <[Value]>::len)];
        self.extensions
            .collect_binary_references(document, &mut used, &mut views)?;
        // The first replacement named for an accessor is the one it moves to.
        let mut moves = std::collections::HashMap::new();
        for &(source, new) in replaced {
            if used.get(source) == Some(&false) {
                moves.entry(source).or_insert(new);
            }
        }
        if !moves.is_empty() {
            let root = self.document_mut().as_value_mut();
            if let Some(entries) = root.get_mut("uniqueIds").and_then(Value::as_object_mut) {
                for (_, entry) in entries {
                    let Some(slot) = entry.get_mut("pointer") else {
                        continue;
                    };
                    let moved = slot
                        .as_str()
                        .and_then(|pointer| crate::document::pointer_into("accessors", pointer))
                        .and_then(|(index, rest)| {
                            let new = moves.get(&index)?;
                            Some(format!("/accessors/{new}{rest}"))
                        });
                    if let Some(moved) = moved {
                        *slot = Value::from(moved);
                    }
                }
            }
        }
        self.document()
            .check_unique_ids_resolve("rewriting a primitive")
    }
}

#[derive(Clone, Copy)]
enum BoundScalar {
    Signed(i64),
    Unsigned(u64),
    Float(f64),
}

impl BoundScalar {
    fn is_less_than(self, other: Self) -> bool {
        match (self, other) {
            (Self::Signed(left), Self::Signed(right)) => left < right,
            (Self::Unsigned(left), Self::Unsigned(right)) => left < right,
            (Self::Float(left), Self::Float(right)) => left < right,
            _ => unreachable!("one accessor cannot mix component types"),
        }
    }

    fn into_json(self) -> Value {
        let lexeme = match self {
            Self::Signed(value) => value.to_string(),
            Self::Unsigned(value) => value.to_string(),
            Self::Float(value) => finite_float_lexeme(value),
        };
        Value::Number(lexeme)
    }
}

pub(crate) fn finite_float_lexeme(value: f64) -> String {
    let bits = value.to_bits();
    let negative = bits >> 63 != 0;
    let exponent = ((bits >> 52) & 0x7ff) as i32;
    let fraction = bits & ((1u64 << 52) - 1);
    if exponent == 0 && fraction == 0 {
        return if negative { "-0" } else { "0" }.into();
    }
    let (significand, binary_exponent) = if exponent == 0 {
        (fraction, -1074)
    } else {
        ((1u64 << 52) | fraction, exponent - 1023 - 52)
    };
    let mut digits = significand
        .to_string()
        .bytes()
        .rev()
        .map(|digit| digit - b'0')
        .collect::<Vec<_>>();
    let mut scale = 0usize;
    if binary_exponent >= 0 {
        for _ in 0..binary_exponent {
            multiply_decimal(&mut digits, 2);
        }
    } else {
        scale = (-binary_exponent) as usize;
        for _ in 0..scale {
            multiply_decimal(&mut digits, 5);
        }
        while scale > 0 && digits.first() == Some(&0) {
            digits.remove(0);
            scale -= 1;
        }
    }
    let mut out = String::with_capacity(digits.len() + 3 + scale.saturating_sub(digits.len()));
    if negative {
        out.push('-');
    }
    if scale == 0 {
        out.extend(digits.iter().rev().map(|digit| char::from(b'0' + digit)));
    } else if digits.len() > scale {
        for (index, digit) in digits.iter().rev().enumerate() {
            if index == digits.len() - scale {
                out.push('.');
            }
            out.push(char::from(b'0' + digit));
        }
    } else {
        out.push_str("0.");
        out.extend(std::iter::repeat_n('0', scale - digits.len()));
        out.extend(digits.iter().rev().map(|digit| char::from(b'0' + digit)));
    }
    out
}

fn multiply_decimal(digits: &mut Vec<u8>, factor: u8) {
    let mut carry = 0u16;
    for digit in digits.iter_mut() {
        let value = u16::from(*digit) * u16::from(factor) + carry;
        *digit = (value % 10) as u8;
        carry = value / 10;
    }
    while carry != 0 {
        digits.push((carry % 10) as u8);
        carry /= 10;
    }
}

fn position_bounds(attribute: &PackedAttribute) -> Result<(Vec<Value>, Vec<Value>)> {
    let scalar_width = attribute.component_type().byte_width();
    let row_width = scalar_width
        .checked_mul(attribute.components() as usize)
        .ok_or(GeometryError::ByteSizeOverflow)?;
    let first = attribute
        .bytes()
        .get(..row_width)
        .ok_or(GeometryError::EmptyGeometry)?;
    let mut min = (0..attribute.components())
        .map(|component| {
            read_bound_scalar(
                first,
                component as usize * scalar_width,
                attribute.component_type(),
            )
        })
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let mut max = min.clone();
    for row in attribute.bytes().chunks_exact(row_width).skip(1) {
        for component in 0..attribute.components() as usize {
            let value =
                read_bound_scalar(row, component * scalar_width, attribute.component_type())?;
            if value.is_less_than(min[component]) {
                min[component] = value;
            }
            if max[component].is_less_than(value) {
                max[component] = value;
            }
        }
    }
    Ok((
        min.into_iter().map(BoundScalar::into_json).collect(),
        max.into_iter().map(BoundScalar::into_json).collect(),
    ))
}

fn read_bound_scalar(
    bytes: &[u8],
    offset: usize,
    component_type: ComponentType,
) -> std::result::Result<BoundScalar, GeometryError> {
    let width = component_type.byte_width();
    let end = offset
        .checked_add(width)
        .ok_or(GeometryError::ByteSizeOverflow)?;
    let scalar = bytes.get(offset..end).ok_or(GeometryError::ByteLength {
        kind: "accessor scalar",
        actual: bytes.len().saturating_sub(offset),
        expected: width,
    })?;
    let scalar = match component_type {
        ComponentType::I8 => {
            BoundScalar::Signed(i8::from_le_bytes(read_bytes::<1>(scalar)?) as i64)
        }
        ComponentType::U8 => {
            BoundScalar::Unsigned(u8::from_le_bytes(read_bytes::<1>(scalar)?) as u64)
        }
        ComponentType::I16 => {
            BoundScalar::Signed(i16::from_le_bytes(read_bytes::<2>(scalar)?) as i64)
        }
        ComponentType::U16 => {
            BoundScalar::Unsigned(u16::from_le_bytes(read_bytes::<2>(scalar)?) as u64)
        }
        ComponentType::I32 => {
            BoundScalar::Signed(i32::from_le_bytes(read_bytes::<4>(scalar)?) as i64)
        }
        ComponentType::U32 => {
            BoundScalar::Unsigned(u32::from_le_bytes(read_bytes::<4>(scalar)?) as u64)
        }
        ComponentType::F32 => {
            BoundScalar::Float(f32::from_le_bytes(read_bytes::<4>(scalar)?) as f64)
        }
        ComponentType::F16 => {
            BoundScalar::Float(half_to_f32(u16::from_le_bytes(read_bytes::<2>(scalar)?)) as f64)
        }
        ComponentType::F64 => BoundScalar::Float(f64::from_le_bytes(read_bytes::<8>(scalar)?)),
        ComponentType::I64 => BoundScalar::Signed(i64::from_le_bytes(read_bytes::<8>(scalar)?)),
        ComponentType::U64 => BoundScalar::Unsigned(u64::from_le_bytes(read_bytes::<8>(scalar)?)),
    };
    if matches!(scalar, BoundScalar::Float(value) if !value.is_finite()) {
        return Err(GeometryError::NonFinitePosition);
    }
    Ok(scalar)
}

fn read_bytes<const N: usize>(bytes: &[u8]) -> std::result::Result<[u8; N], GeometryError> {
    crate::byte_reader::array(bytes).ok_or(GeometryError::ByteLength {
        kind: "accessor scalar",
        actual: bytes.len(),
        expected: N,
    })
}

fn half_to_f32(bits: u16) -> f32 {
    let sign = ((bits & 0x8000) as u32) << 16;
    let exponent = (bits >> 10) & 0x1f;
    let fraction = (bits & 0x03ff) as u32;
    let value = match exponent {
        0 if fraction == 0 => sign,
        0 => {
            let leading = fraction.leading_zeros() - 22;
            let normalized = fraction << (leading + 1);
            let exponent = 127 - 15 - leading;
            sign | (exponent << 23) | ((normalized & 0x03ff) << 13)
        }
        0x1f => sign | 0x7f80_0000 | (fraction << 13),
        _ => sign | ((exponent as u32 + 112) << 23) | (fraction << 13),
    };
    f32::from_bits(value)
}

fn total_bytes(import: &Import) -> Result<usize> {
    import
        .resources
        .buffers
        .iter()
        .try_fold(0usize, |total, bytes| {
            total
                .checked_add(bytes.len())
                .ok_or_else(|| Error::ResourceLimit("total resource size overflow".into()))
        })
}

/// Refuses `vertex_count` vertices for a primitive whose morph targets hold
/// another count. Read through the tape, whose long number lexemes are decided
/// once, so a count padded to any length and named by many targets costs its
/// length once.
pub(crate) fn validate_morph_targets(
    import: &Import,
    primitive: crate::PrimitiveRef<'_>,
    vertex_count: usize,
) -> Result<()> {
    for target in primitive.morph_targets() {
        for (_, accessor) in target {
            let count = accessor
                .as_u64()
                .and_then(|index| usize::try_from(index).ok())
                .and_then(|index| import.document().accessor(crate::AccessorIndex(index)))
                .and_then(|accessor| accessor.count())
                .and_then(|count| usize::try_from(count).ok())
                .ok_or_else(|| {
                    Error::Validation(vec!["morph target accessor is invalid".into()])
                })?;
            if count != vertex_count {
                return Err(Error::Geometry(crate::GeometryError::MorphTargetCount {
                    expected: count,
                    actual: vertex_count,
                }));
            }
        }
    }
    Ok(())
}

/// The root array at member `slot`, as [`RootSlots::locate`] found it;
/// nothing between there and the write adds or removes a root member.
fn root_array_at(members: &mut [(String, Value)], slot: usize) -> Result<&mut Vec<Value>> {
    members
        .get_mut(slot)
        .and_then(|(_, value)| value.as_array_mut())
        .ok_or_else(|| Error::Validation(vec!["a root array moved during write".into()]))
}

/// Where `meshes`, `accessors`, `bufferViews` and `buffers` sit among the
/// root's members, kept across the rewrites of one pass so each is found by
/// a scan of the root once rather than on every lookup.
#[derive(Default)]
pub(crate) struct RootSlots([Option<usize>; 4]);

impl RootSlots {
    const NAMES: [&'static str; 4] = ["meshes", "accessors", "bufferViews", "buffers"];

    /// Each array's member index, the first of its name as `Value::get`
    /// finds it. The three a rewrite appends to are created where missing;
    /// `meshes` is not, since without it there is no primitive to rewrite.
    /// A remembered index is trusted only while its member still has the
    /// name, so a root edited between calls is scanned again.
    fn locate(&mut self, root: &mut Value) -> Result<(Option<usize>, [usize; 3])> {
        let members = root
            .as_object_mut()
            .ok_or_else(|| Error::Validation(vec!["glTF root is not an object".into()]))?;
        for (slot, name) in self.0.iter_mut().zip(Self::NAMES) {
            if slot.is_some_and(|at| members.get(at).is_some_and(|(key, _)| key == name)) {
                continue;
            }
            *slot = members.iter().position(|(key, _)| key == name);
            if slot.is_none() && name != "meshes" {
                members.push((name.to_owned(), Value::Array(Vec::new())));
                *slot = Some(members.len() - 1);
            }
            if let Some(at) = *slot {
                if members[at].1.as_array().is_none() {
                    return Err(Error::Validation(vec![format!("{name} is not an array")]));
                }
            }
        }
        let [meshes, rest @ ..] = self.0;
        Ok((meshes, rest.map(|slot| slot.expect("created above"))))
    }
}

fn accessor_type(components: u8) -> &'static str {
    match components {
        1 => "SCALAR",
        2 => "VEC2",
        3 => "VEC3",
        4 => "VEC4",
        _ => unreachable!("PackedAttribute validates component counts"),
    }
}

fn pad_to_four(bytes: &mut Vec<u8>) {
    while !bytes.len().is_multiple_of(4) {
        bytes.push(0);
    }
}

fn remove_key(value: &mut Value, key: &str) {
    if let Some(entries) = value.as_object_mut() {
        entries.retain(|(name, _)| name != key);
    }
}

fn remove_draco_extension(primitive: &mut Value) {
    let Some(extensions) = primitive
        .get_mut("extensions")
        .and_then(Value::as_object_mut)
    else {
        return;
    };
    extensions.retain(|(name, _)| name != crate::KHR_DRACO_MESH_COMPRESSION);
    if let Some((_, splat)) = extensions
        .iter_mut()
        .find(|(name, _)| name == "KHR_gaussian_splatting")
    {
        if let Some(children) = splat.get_mut("extensions") {
            remove_key(children, crate::extensions::SPLAT_DRACO);
            if children
                .as_object()
                .is_some_and(|children| children.is_empty())
            {
                remove_key(splat, "extensions");
            }
        }
    }
    if extensions.is_empty() {
        remove_key(primitive, "extensions");
    }
}

pub(crate) fn remove_unused_draco_name(root: &mut Value) {
    let mut mesh_draco = false;
    let mut splat_draco = false;
    for primitive in root
        .get("meshes")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|mesh| mesh.get("primitives").and_then(Value::as_array))
        .flatten()
    {
        let extensions = primitive.get("extensions");
        mesh_draco |= extensions
            .and_then(|extensions| extensions.get(crate::KHR_DRACO_MESH_COMPRESSION))
            .is_some();
        splat_draco |= extensions
            .and_then(|extensions| extensions.get("KHR_gaussian_splatting"))
            .and_then(|splat| splat.get("extensions"))
            .and_then(|children| children.get(crate::extensions::SPLAT_DRACO))
            .is_some();
    }
    for name in ["extensionsUsed", "extensionsRequired"] {
        if let Some(values) = root.get_mut(name).and_then(Value::as_array_mut) {
            values.retain(|value| match value.as_str() {
                Some(crate::KHR_DRACO_MESH_COMPRESSION) => mesh_draco,
                Some(crate::extensions::SPLAT_DRACO) => splat_draco,
                _ => true,
            });
            if values.is_empty() {
                remove_key(root, name);
            }
        }
    }
}

/// Marks every accessor the core glTF objects reference: primitive
/// attributes, indices and morph targets, skins and animation samplers.
pub(crate) fn visit_core_accessor_refs(root: &Value, used: &mut [bool]) -> Result<()> {
    for mesh in root.get("meshes").and_then(Value::as_array).unwrap_or(&[]) {
        for primitive in mesh
            .get("primitives")
            .and_then(Value::as_array)
            .unwrap_or(&[])
        {
            for (_, value) in primitive
                .get("attributes")
                .and_then(Value::as_object)
                .unwrap_or(&[])
            {
                mark_used(value, used, "accessor")?;
            }
            if let Some(value) = primitive.get("indices") {
                mark_used(value, used, "accessor")?;
            }
            for target in primitive
                .get("targets")
                .and_then(Value::as_array)
                .unwrap_or(&[])
            {
                for (_, value) in target.as_object().unwrap_or(&[]) {
                    mark_used(value, used, "accessor")?;
                }
            }
        }
    }
    for skin in root.get("skins").and_then(Value::as_array).unwrap_or(&[]) {
        if let Some(value) = skin.get("inverseBindMatrices") {
            mark_used(value, used, "accessor")?;
        }
    }
    for animation in root
        .get("animations")
        .and_then(Value::as_array)
        .unwrap_or(&[])
    {
        for sampler in animation
            .get("samplers")
            .and_then(Value::as_array)
            .unwrap_or(&[])
        {
            mark_used(&sampler["input"], used, "accessor")?;
            mark_used(&sampler["output"], used, "accessor")?;
        }
    }
    Ok(())
}

pub(crate) fn mark_used(value: &Value, used: &mut [bool], kind: &str) -> Result<()> {
    let index = value
        .as_u64()
        .and_then(|value| usize::try_from(value).ok())
        .filter(|index| *index < used.len())
        .ok_or_else(|| Error::Validation(vec![format!("{kind} reference is invalid")]))?;
    used[index] = true;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{finite_float_lexeme, read_bound_scalar};
    use crate::{ComponentType, GeometryError};

    #[test]
    fn bound_scalar_rejects_truncated_bytes() {
        let error = read_bound_scalar(&[0], 0, ComponentType::I16)
            .err()
            .expect("truncated scalar must be rejected");
        assert_eq!(
            error,
            GeometryError::ByteLength {
                kind: "accessor scalar",
                actual: 1,
                expected: 2,
            }
        );
    }

    #[test]
    fn exact_float_lexemes_roundtrip() {
        for value in [
            0.0,
            -0.0,
            0.1,
            -12345.75,
            f64::MIN_POSITIVE,
            f64::from_bits(1),
            f64::MAX,
        ] {
            let parsed = finite_float_lexeme(value).parse::<f64>().unwrap();
            assert_eq!(parsed.to_bits(), value.to_bits());
        }
    }
}
