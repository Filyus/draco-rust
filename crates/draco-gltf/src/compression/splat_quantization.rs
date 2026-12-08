use crate::geometry::{sh_coefficient_indices, KHR_GAUSSIAN_SPLATTING_PREFIX};
use crate::{CompressionOptions, Error, Result};
use draco_core::{
    encoder_options::EncoderOptions,
    geometry_attribute::GeometryAttributeType,
    quantization_utils::{Dequantizer, Quantizer},
};

/// Origin and range for a shared three-dimensional POSITION quantization grid.
///
/// Pair this with the `position` bit count in [`CompressionOptions::quantization`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PositionQuantizationGrid {
    /// The minimum coordinate represented by the grid.
    pub origin: [f32; 3],
    /// The shared extent from `origin` to the highest quantized value.
    pub range: f32,
}

/// Quantization settings for `KHR_gaussian_splatting` attributes.
///
/// Unset `scale_bits`, `opacity_bits`, and SH rules inherit
/// [`QuantizationBits::generic`]. Integer accessors keep their original
/// precision, and Float32 rotation quaternions keep their original precision
/// unless [`Self::rotation_bits`] is set explicitly.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GaussianSplatQuantization {
    /// Quantization bits for Float32 `KHR_gaussian_splatting:ROTATION` (1..=30).
    /// `None` (the default) stores Float32 rotation without quantization.
    pub rotation_bits: Option<u8>,
    /// Quantization bits for Float32 `KHR_gaussian_splatting:SCALE` (1..=30).
    pub scale_bits: Option<u8>,
    /// Quantization bits for Float32 `KHR_gaussian_splatting:OPACITY` (1..=30).
    /// Uses the observed range when it can be quantized within [0, 1].
    pub opacity_bits: Option<u8>,
    /// Default rule for all SH coefficients in each degree, indexed 0 through 3.
    pub sh_degrees: [Option<ShQuantization>; 4],
    sh_coefficients: [Option<ShCoefficientQuantization>; 16],
}

impl GaussianSplatQuantization {
    /// Overrides one SH coefficient named by its full glTF semantic.
    /// Pass `None` to remove the override and inherit the degree rule again.
    pub fn set_sh_coefficient(
        &mut self,
        semantic: &str,
        rule: Option<ShCoefficientQuantization>,
    ) -> Result<()> {
        let (degree, index) = semantic
            .strip_prefix(KHR_GAUSSIAN_SPLATTING_PREFIX)
            .and_then(sh_coefficient_indices)
            .ok_or_else(|| {
                Error::Extension(format!("invalid Gaussian splat SH semantic {semantic}"))
            })?;
        self.sh_coefficients[degree * degree + index] = rule;
        Ok(())
    }

    pub(super) fn sh_rule(&self, semantic: &str) -> Option<ShQuantization> {
        let (degree, index) = sh_coefficient_indices(semantic)?;
        self.sh_coefficients[degree * degree + index]
            .map(ShQuantization::from)
            .or(self.sh_degrees[degree])
    }
}

/// An override for one RGB spherical harmonics coefficient.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ShCoefficientQuantization {
    /// Store the source Float32 values without quantization.
    Preserve,
    /// Quantize to 1..=30 bits using bounds derived from this coefficient.
    Bits(u8),
}

/// The default rule for RGB spherical harmonics coefficients in one degree.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum ShQuantization {
    /// Store the source Float32 values without quantization.
    Preserve,
    /// Quantize to 1..=30 bits using bounds derived from each coefficient.
    Bits(u8),
    /// Use the same explicit grid for every coefficient this rule covers.
    /// Values outside the grid are clamped to its nearest endpoint.
    Grid {
        /// Quantization bits, in 1..=30.
        bits: u8,
        /// Grid origin for the R, G and B components.
        origin: [f32; 3],
        /// Shared extent for each component.
        range: f32,
    },
    /// Fit a grid covering `[-max_abs, max_abs]` that decodes zero exactly.
    /// Values beyond the grid are clamped to its nearest endpoint.
    CenteredOnZero {
        /// Quantization bits, in 2..=30.
        bits: u8,
        /// A positive finite bound on the absolute value in all components.
        max_abs: f32,
    },
}

impl From<ShCoefficientQuantization> for ShQuantization {
    fn from(rule: ShCoefficientQuantization) -> Self {
        match rule {
            ShCoefficientQuantization::Preserve => Self::Preserve,
            ShCoefficientQuantization::Bits(bits) => Self::Bits(bits),
        }
    }
}

fn round_up_to_f32(value: f64) -> f32 {
    let rounded = value as f32;
    if f64::from(rounded) < value {
        rounded.next_up()
    } else {
        rounded
    }
}

pub(super) fn centered_sh_grid(
    bits: u8,
    max_abs: f32,
) -> std::result::Result<([f32; 3], f32), &'static str> {
    if !(2..=30).contains(&bits) || !max_abs.is_finite() || max_abs <= 0.0 {
        return Err("a grid centered on zero requires 2..=30 bits and a finite positive max_abs");
    }
    let max_code = (1 << bits) - 1;
    let zero_code = max_code / 2;
    // Round up to keep both sides of the requested interval. Draco decodes
    // using Float32 codes and step, so derive the origin from its decoded
    // offset at the middle code. Adding that same offset then cancels exactly.
    let span = f64::from(max_code as f32);
    let step = round_up_to_f32(f64::from(max_abs) / f64::from(zero_code as f32));
    let range = round_up_to_f32(f64::from(step) * span);
    if let Some(grid) = check_centered_sh_grid(max_code, zero_code, range, max_abs) {
        return Ok(grid);
    }

    // If Float32 rounding moves zero to a different decoded level, use a
    // power-of-two step. Multiplication and division by that step are exact
    // exponent shifts in the normal range. Choose the upper middle code (a
    // power of two), so Draco's Float32 addition of 0.5 also keeps that code.
    let zero_code = (max_code + 1) / 2;
    let zero = f64::from(zero_code as f32);
    let min_step = f64::from(max_abs) / zero.min(span - zero);
    let exponent = min_step.to_bits() & !((1u64 << 52) - 1);
    let step = if f64::from_bits(exponent) < min_step {
        f64::from_bits(exponent + (1u64 << 52))
    } else {
        f64::from_bits(exponent)
    };
    check_centered_sh_grid(max_code, zero_code, (step * span) as f32, max_abs)
        .ok_or("grid cannot cover the requested bounds and represent zero exactly in Float32")
}

fn check_centered_sh_grid(
    max_code: i32,
    zero_code: i32,
    range: f32,
    max_abs: f32,
) -> Option<([f32; 3], f32)> {
    if !range.is_finite() || !(max_code as f32 / range).is_finite() {
        return None;
    }
    let mut decoder = Dequantizer::new();
    decoder.init(range, max_code);
    let offset = decoder.dequantize_float(zero_code);
    let upper = decoder.dequantize_float(max_code) - offset;
    let mut encoder = Quantizer::new();
    encoder.init(range, max_code);
    let encoded_zero = encoder.quantize_float(offset).clamp(0, max_code);
    if offset < max_abs
        || upper < max_abs
        || !upper.is_finite()
        || decoder.dequantize_float(encoded_zero) != offset
    {
        return None;
    }
    Some(([-offset; 3], range))
}

/// Returns whether a glTF semantic is a 3D Tiles / `EXT_mesh_features`
/// per-vertex identifier attribute that must never be quantized.
///
/// Integer feature IDs are already left unquantized by Draco, but 3D Tiles 1.0
/// `_BATCHID` and `EXT_mesh_features` `_FEATURE_ID_N` are also permitted as
/// `FLOAT`, where generic quantization would round discrete IDs onto wrong
/// property-table rows.
fn is_feature_id_semantic(semantic: &str) -> bool {
    semantic == "_BATCHID"
        || semantic
            .strip_prefix("_FEATURE_ID_")
            .is_some_and(|suffix| !suffix.is_empty() && suffix.bytes().all(|b| b.is_ascii_digit()))
}

pub(super) fn set_quantization_options(
    settings: &mut EncoderOptions,
    point_cloud: &draco_core::PointCloud,
    mapping: &[(String, u32)],
    options: &CompressionOptions,
) -> Result<()> {
    let grid = options.position_quantization_grid;
    if let Some(grid) = grid {
        let Some(bits) = options.quantization.position else {
            return Err(Error::Extension(
                "position_quantization_grid requires quantization.position bits".into(),
            ));
        };
        if !(1..=30).contains(&bits) {
            return Err(Error::Extension(format!(
                "position quantization bits must be in 1..=30, got {bits}"
            )));
        }
        if !grid.range.is_finite() || grid.range <= 0.0 {
            return Err(Error::Extension(format!(
                "position quantization grid range must be finite and positive, got {}",
                grid.range
            )));
        }
        if let Some(component) = grid.origin.iter().position(|value| !value.is_finite()) {
            return Err(Error::Extension(format!(
                "position quantization grid origin component {component} is not finite"
            )));
        }

        let mut position_attribute_found = false;
        for attribute_id in 0..point_cloud.num_attributes() {
            let attribute = point_cloud.attribute(attribute_id);
            if attribute.attribute_type() == GeometryAttributeType::Position {
                position_attribute_found = true;
                if attribute.num_components() != 3
                    || attribute.data_type() != draco_core::DataType::Float32
                {
                    return Err(Error::Extension(
                        "position_quantization_grid requires a three-component Float32 POSITION attribute"
                            .into(),
                    ));
                }
            }
        }
        if !position_attribute_found {
            return Err(Error::Extension(
                "position_quantization_grid requires a POSITION attribute".into(),
            ));
        }
    }

    for attribute_id in 0..point_cloud.num_attributes() {
        let attribute_type = point_cloud.attribute(attribute_id).attribute_type();
        if let Some(bits) = options.quantization.for_attribute(attribute_type) {
            if attribute_type == GeometryAttributeType::Position {
                if let Some(grid) = grid {
                    settings.set_attribute_explicit_quantization(
                        attribute_id,
                        bits as i32,
                        3,
                        &grid.origin,
                        grid.range,
                    );
                    continue;
                }
            }
            settings.set_attribute_int(attribute_id, "quantization_bits", bits as i32);
        }
    }

    for (semantic, unique_id) in mapping {
        if is_feature_id_semantic(semantic) {
            let attribute_id = point_cloud.attribute_id_by_unique_id(*unique_id);
            if attribute_id >= 0 {
                settings.set_attribute_int(attribute_id, "quantization_bits", 0);
            }
            continue;
        }
        let Some(splat_semantic) = semantic.strip_prefix(KHR_GAUSSIAN_SPLATTING_PREFIX) else {
            continue;
        };
        let attribute_id = point_cloud.attribute_id_by_unique_id(*unique_id);
        if attribute_id < 0 {
            return Err(Error::Extension(format!(
                "Gaussian splat attribute {semantic} maps to missing Draco unique id {unique_id}"
            )));
        }
        let attribute = point_cloud.attribute(attribute_id);
        let splat = &options.gaussian_splat_quantization;
        if splat_semantic == "OPACITY" && attribute.data_type() == draco_core::DataType::Float32 {
            let bits = splat
                .opacity_bits
                .or(options.quantization.generic.filter(|&bits| bits != 0));
            if let Some(bits) = bits {
                if !(1..=30).contains(&bits) {
                    return Err(Error::Extension(format!(
                        "{semantic}: quantization bits must be in 1..=30"
                    )));
                }
                settings.set_attribute_int(attribute_id, "quantization_bits", bits.into());
                if opacity_needs_unit_grid(attribute, bits) {
                    settings.set_attribute_explicit_quantization(
                        attribute_id,
                        bits.into(),
                        1,
                        &[0.0],
                        1.0,
                    );
                }
            }
            continue;
        }
        let rule = match splat_semantic {
            _ if attribute.data_type() != draco_core::DataType::Float32 => {
                Some(ShQuantization::Preserve)
            }
            // Generic quantization cannot preserve a unit quaternion; only
            // quantize Float32 rotation when requested explicitly.
            "ROTATION" => Some(
                splat
                    .rotation_bits
                    .map_or(ShQuantization::Preserve, ShQuantization::Bits),
            ),
            "SCALE" => splat.scale_bits.map(ShQuantization::Bits),
            _ => splat.sh_rule(splat_semantic),
        };
        if let Some(rule) = rule {
            apply_splat_quantization(settings, attribute_id, rule)
                .map_err(|error| Error::Extension(format!("{semantic}: {error}")))?;
        }
    }
    Ok(())
}

fn opacity_needs_unit_grid(attribute: &draco_core::PointAttribute, bits: u8) -> bool {
    // The glTF geometry builder copies OPACITY's Float32 scalar values into a
    // tightly packed Draco attribute. Use the same Float32 bounds as Draco.
    let mut min = f32::INFINITY;
    let mut max = f32::NEG_INFINITY;
    for bytes in attribute.buffer().data().as_chunks::<4>().0 {
        let value = f32::from_le_bytes(*bytes);
        if !value.is_finite() {
            // Let the encoder report its normal quantization error.
            return false;
        }
        min = min.min(value);
        max = max.max(value);
    }
    if min > max {
        return false;
    }
    if min < 0.0 || max > 1.0 {
        return true;
    }
    let range = max - min;
    if range == 0.0 {
        return false;
    }
    let max_code = (1 << bits) - 1;
    if !(max_code as f32 / range).is_finite() {
        return true;
    }
    // Both transforms are monotone, so checking the largest input is enough.
    let mut encoder = Quantizer::new();
    encoder.init(range, max_code);
    let mut decoder = Dequantizer::new();
    decoder.init(range, max_code);
    decoder.dequantize_float(encoder.quantize_float(range)) + min > 1.0
}

fn apply_splat_quantization(
    settings: &mut EncoderOptions,
    attribute_id: i32,
    rule: ShQuantization,
) -> std::result::Result<(), &'static str> {
    let (bits, grid) = match rule {
        ShQuantization::Preserve => {
            settings.set_attribute_int(attribute_id, "quantization_bits", 0);
            return Ok(());
        }
        ShQuantization::Bits(bits) => (bits, None),
        ShQuantization::Grid {
            bits,
            origin,
            range,
        } => (bits, Some((origin, range))),
        ShQuantization::CenteredOnZero { bits, max_abs } => {
            (bits, Some(centered_sh_grid(bits, max_abs)?))
        }
    };
    if !(1..=30).contains(&bits) {
        return Err("quantization bits must be in 1..=30");
    }
    if let Some((origin, range)) = grid {
        let max_code = (1 << bits) - 1;
        let scale = max_code as f32 / range;
        let step = range / max_code as f32;
        let span = max_code as f32 * step;
        if !scale.is_finite()
            || scale <= 0.0
            || step <= 0.0
            || origin
                .iter()
                .any(|&value| !value.is_finite() || !(value + span).is_finite())
        {
            return Err(
                "grid must have finite Float32 endpoints and a usable positive scale and step",
            );
        }
        settings.set_attribute_explicit_quantization(attribute_id, bits.into(), 3, &origin, range);
    } else {
        settings.set_attribute_int(attribute_id, "quantization_bits", bits.into());
    }
    Ok(())
}

/// Quantization bit counts per attribute type, as the `draco_encoder` CLI's
/// `-qp`/`-qn`/`-qt`/`-qg` express them.
///
/// [`QuantizationBits::NONE`] is the default and quantizes nothing.
/// [`QuantizationBits::GLTF`] carries what Blender's glTF exporter uses, which
/// is the closest thing to a convention for delivered glTF assets.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct QuantizationBits {
    /// Bits for `POSITION`.
    pub position: Option<u8>,
    /// Bits for `NORMAL`.
    pub normal: Option<u8>,
    /// Bits for `TEXCOORD_n`.
    pub tex_coord: Option<u8>,
    /// Bits for `COLOR_n`.
    pub color: Option<u8>,
    /// Bits for every other attribute, `_`-prefixed ones included — except
    /// 3D Tiles / `EXT_mesh_features` identifier semantics (`_FEATURE_ID_N`
    /// and `_BATCHID`), which are always preserved unquantized so Float32 IDs
    /// cannot drift onto the wrong metadata row.
    pub generic: Option<u8>,
}

impl QuantizationBits {
    /// Quantizes nothing, which is what this crate did before the field existed.
    pub const NONE: Self = Self {
        position: None,
        normal: None,
        tex_coord: None,
        color: None,
        generic: None,
    };

    /// What Blender's glTF exporter writes: 14/10/12/10/12.
    pub const GLTF: Self = Self {
        position: Some(14),
        normal: Some(10),
        tex_coord: Some(12),
        color: Some(10),
        generic: Some(12),
    };

    /// The bits for one attribute type, or `None` to leave it unquantized.
    fn for_attribute(self, attribute_type: GeometryAttributeType) -> Option<u8> {
        match attribute_type {
            GeometryAttributeType::Position => self.position,
            GeometryAttributeType::Normal => self.normal,
            GeometryAttributeType::TexCoord => self.tex_coord,
            GeometryAttributeType::Color => self.color,
            _ => self.generic,
        }
    }
}
