//! KD-tree point-cloud attribute encoder.
//!
//! [`KdTreeAttributesEncoder`] compresses point-cloud attributes by recursively
//! partitioning points in space and coding positions (and other attributes)
//! against the KD-tree structure. Encode-side counterpart of
//! `KdTreeAttributesDecoder`. Port of Draco's `kd_tree_attributes_encoder.h`.

use crate::attribute_quantization_transform::{
    init_quantization_transform, AttributeQuantizationTransform,
};
use crate::attribute_transform::AttributeTransform;
use crate::draco_types::DataType;
use crate::dynamic_integer_points_kd_tree::{DynamicIntegerPointsKdTreeEncoder, PointDVector};
use crate::encode_stats::EncodedSizeStats;
use crate::encoder_buffer::EncoderBuffer;
use crate::encoder_options::EncoderOptions;
use crate::geometry_indices::PointIndex;
use crate::point_cloud::PointCloud;
use crate::status::{DracoError, Status};

pub struct KdTreeAttributesEncoder {
    attribute_ids: Vec<i32>,
    num_components: u32,
    attribute_quantization_transforms: Vec<(i32, AttributeQuantizationTransform)>,
    min_signed_values: Vec<(i32, i32)>,
    point_vector: Option<PointDVector>,
}

impl KdTreeAttributesEncoder {
    pub fn new(first_att_id: i32) -> Self {
        Self {
            attribute_ids: vec![first_att_id],
            num_components: 0,
            attribute_quantization_transforms: Vec::new(),
            min_signed_values: Vec::new(),
            point_vector: None,
        }
    }

    pub fn add_attribute_id(&mut self, att_id: i32) {
        self.attribute_ids.push(att_id);
    }

    pub fn encode_attributes_encoder_data(
        &self,
        point_cloud: &PointCloud,
        out_buffer: &mut EncoderBuffer,
    ) -> Status {
        // Encode number of attributes
        out_buffer.encode_varint(self.attribute_ids.len() as u64);

        for &att_id in &self.attribute_ids {
            let att = point_cloud.attribute(att_id);
            // Encode attribute metadata
            out_buffer.encode_u8(att.attribute_type() as u8);
            out_buffer.encode_u8(att.data_type() as u8);
            out_buffer.encode_u8(att.num_components());
            out_buffer.encode_u8(if att.normalized() { 1 } else { 0 });
            out_buffer.encode_varint(att.unique_id() as u64);
        }
        Ok(())
    }

    pub fn attribute_ids(&self) -> &[i32] {
        &self.attribute_ids
    }

    pub fn transform_attributes_to_portable_format(
        &mut self,
        point_cloud: &PointCloud,
        options: &EncoderOptions,
    ) -> Status {
        self.transform_with_scratch(point_cloud, options, None)
    }

    pub(crate) fn transform_with_scratch(
        &mut self,
        point_cloud: &PointCloud,
        options: &EncoderOptions,
        spare: Option<PointDVector>,
    ) -> Status {
        self.attribute_quantization_transforms.clear();
        self.min_signed_values.clear();
        self.point_vector = None;

        let num_points = point_cloud.num_points();

        let mut total_components: u32 = 0;
        for &att_id in &self.attribute_ids {
            let att = point_cloud.attribute(att_id);
            total_components += att.num_components() as u32;
        }
        self.num_components = total_components;

        let total_dim = total_components as usize;
        let mut point_vector = PointDVector::for_packing(spare, num_points, total_dim);
        let mut num_processed_components: usize = 0;

        for &att_id in &self.attribute_ids {
            let att = point_cloud.attribute(att_id);
            let num_att_components = att.num_components() as usize;
            let stride = att.byte_stride() as usize;
            let component_size = att.data_type().byte_length();
            let dense_identity = num_att_components > 0
                && att.is_mapping_identity()
                && stride == num_att_components * component_size
                && num_points
                    .checked_mul(stride)
                    .is_some_and(|n| att.buffer().data_size() >= n);

            match att.data_type() {
                DataType::Float32 => {
                    let transform = init_quantization_transform(att, options, att_id, 1)?;
                    transform.transform_strided_u32(
                        att,
                        num_points,
                        total_dim,
                        num_processed_components,
                        point_vector.as_mut_slice(),
                    )?;
                    self.attribute_quantization_transforms
                        .push((att_id, transform));
                }
                DataType::Int32 | DataType::Int16 | DataType::Int8 => {
                    // Determine per-component minimum, then pack shifted unsigned values.
                    let mut min_vals = vec![i32::MAX; num_att_components];
                    for i in 0..num_points {
                        let avi = att.mapped_index(PointIndex(i as u32));
                        let base = avi.0 as usize * stride;
                        for c in 0..num_att_components {
                            let v = read_as_i32(
                                att.buffer(),
                                base + c * component_size,
                                att.data_type(),
                            )?;
                            if v < min_vals[c] {
                                min_vals[c] = v;
                            }
                        }
                    }
                    pack_mapped_points(
                        att,
                        num_points,
                        num_processed_components,
                        &mut point_vector,
                        |buf, off, c| {
                            let signed = read_as_i32(buf, off, att.data_type())?;
                            // Wrapping matches C++ `signed_point[c] - min_signed_values_[..]`
                            // cast to `uint32_t` even across full-range `i32` inputs.
                            Ok(signed.wrapping_sub(min_vals[c]) as u32)
                        },
                    )?;
                    self.min_signed_values
                        .extend(min_vals.into_iter().map(|value| (att_id, value)));
                }
                DataType::Uint32 | DataType::Uint16 | DataType::Uint8 if dense_identity => {
                    let src = &att.buffer().data()[..num_points * stride];
                    let dst = point_vector.as_mut_slice();
                    let columns =
                        num_processed_components..num_processed_components + num_att_components;
                    match att.data_type() {
                        DataType::Uint32 => {
                            pack_dense::<4>(src, dst, total_dim, columns, u32::from_le_bytes)
                        }
                        DataType::Uint16 => pack_dense::<2>(src, dst, total_dim, columns, |raw| {
                            u16::from_le_bytes(raw).into()
                        }),
                        _ => pack_dense::<1>(src, dst, total_dim, columns, |[b]| b.into()),
                    }
                }
                DataType::Uint32 | DataType::Uint16 | DataType::Uint8 => {
                    pack_mapped_points(
                        att,
                        num_points,
                        num_processed_components,
                        &mut point_vector,
                        |buf, off, _| read_as_u32(buf, off, att.data_type()),
                    )?;
                }
                other => {
                    return Err(DracoError::unsupported_feature(format!(
                        "The KD-tree coder does not carry {other:?} attributes"
                    )));
                }
            }

            num_processed_components += num_att_components;
        }

        self.point_vector = Some(point_vector);
        Ok(())
    }

    /// Consumes the `PointDVector` built by
    /// `transform_attributes_to_portable_format` and writes the KD-tree
    /// bitstream. Calling this before `transform_attributes_to_portable_format`
    /// or calling it twice without re-transforming fails before writing to
    /// `out_buffer`.
    pub fn encode_attributes(
        &mut self,
        options: &EncoderOptions,
        out_buffer: &mut EncoderBuffer,
    ) -> Status {
        self.encode_and_return_scratch(options, out_buffer)
            .map(drop)
    }

    pub(crate) fn encode_and_return_scratch(
        &mut self,
        options: &EncoderOptions,
        out_buffer: &mut EncoderBuffer,
    ) -> Result<PointDVector, DracoError> {
        let mut point_vector = self.point_vector.take().ok_or_else(|| {
            DracoError::general(
                "transform_attributes_to_portable_format must run before encode_attributes",
            )
        })?;
        if self.num_components == 0 && point_vector.num_points() > 0 {
            return Err(DracoError::invalid_parameter(
                "KD-tree attributes encoder requires at least one component for non-empty point clouds",
            ));
        }

        // Draco C++: compression_level = min(10 - GetSpeed(), 6), and GetSpeed
        // is the larger of the encoding and decoding speeds.
        let speed = options.get_speed();
        // Saturating because the speed is a caller-set option with no declared
        // range and `10 - i32::MIN` overflows.
        //
        // The lower bound is this crate's, and deliberately so. Upstream writes
        // `std::min(10 - GetSpeed(), 6)` into a `uint8_t`, so a speed above 10
        // makes the subtraction negative and the narrowing turns it into 255 or
        // thereabouts; upstream then encodes that byte and only afterwards hits
        // the `default:` arm of its level switch and fails the encode, leaving a
        // stray level byte in the buffer. Its own `DRACO_DCHECK_LE` on the same
        // line says that state is not intended, so clamping keeps the invariant
        // upstream asserts rather than reproducing what its release build does
        // when the assert is compiled out. Verified against C++ 1.5.7: every
        // speed at or below 10 is byte-identical either way, and at 11 and above
        // upstream's encode fails outright rather than producing a stream this
        // could differ from.
        let mut compression_level: u8 = 10i32.saturating_sub(speed).clamp(0, 6) as u8;
        if compression_level == 6 && self.num_components > 15 {
            compression_level = 5;
        }

        out_buffer.encode_u8(compression_level);

        let mut encoder =
            DynamicIntegerPointsKdTreeEncoder::new(compression_level, self.num_components);
        encoder.encode_points_auto_bits(&mut point_vector, out_buffer);
        Ok(point_vector)
    }

    /// Writes the pre-2.3 layout, as Draco 1.0 to 1.2 wrote it in
    /// `KdTreeAttributesEncoder::EncodeDataNeededByPortableTransforms`.
    ///
    /// Those encoders took one three-component attribute and nothing else. A
    /// `Float32` one goes through `FloatPointsTreeEncoder`: a header of its own
    /// with one range for all three axes, every coordinate quantized against
    /// it by that era's `Quantizer` and offset by the largest quantized value to
    /// make it unsigned, and the tree told the bit length `bits + 1` rather than
    /// measuring it. A `Uint32` one is written as it is, the tree told 32 bits.
    /// Everything that decides a byte follows those encoders, so the output is
    /// theirs: compared against Draco 1.0.0, 1.1.0 and 1.2.5 in the C++ bridge.
    #[cfg(feature = "legacy_bitstream_encode")]
    pub fn encode_pre_2_3(
        &self,
        point_cloud: &PointCloud,
        options: &EncoderOptions,
        out_buffer: &mut EncoderBuffer,
    ) -> Status {
        let att_id = match self.attribute_ids.as_slice() {
            &[att_id] => att_id,
            ids => {
                return Err(DracoError::unsupported_feature(format!(
                    "A pre-2.3 KD-tree carries one attribute, not {}",
                    ids.len()
                )))
            }
        };
        let att = point_cloud.attribute(att_id);
        if att.num_components() != 3 {
            return Err(DracoError::unsupported_feature(format!(
                "A pre-2.3 KD-tree carries three components, not {}",
                att.num_components()
            )));
        }
        let compression_level = 10i32.saturating_sub(options.get_speed()).clamp(0, 6) as u8;
        let num_points = point_cloud.num_points();
        let read = |p: usize| -> [u32; 3] {
            let base =
                att.mapped_index(PointIndex(p as u32)).0 as usize * att.byte_stride() as usize;
            let mut bytes = [0u8; 12];
            att.buffer().read(base, &mut bytes);
            std::array::from_fn(|c| u32::from_le_bytes(bytes[c * 4..][..4].try_into().unwrap()))
        };
        let mut points = PointDVector::new(num_points, 3);

        let bit_length = match att.data_type() {
            DataType::Float32 => {
                let bits = options.get_attribute_int(att_id, "quantization_bits", -1);
                if !(1..=30).contains(&bits) {
                    return Err(DracoError::invalid_parameter(format!(
                        "A pre-2.3 KD-tree quantizes positions to 1..=30 bits, not {bits}"
                    )));
                }
                let bits = bits as u32;
                let coordinates: Vec<[f32; 3]> = (0..num_points)
                    .map(|p| read(p).map(f32::from_bits))
                    .collect();
                // `std::max(std::fabs(c), max_range)`, argument order kept: a
                // NaN coordinate becomes the range, as it does upstream.
                let range = coordinates.iter().flatten().fold(0f32, |max, c| {
                    if c.abs() < max {
                        max
                    } else {
                        c.abs()
                    }
                });
                let max_quantized_value = (1u32 << bits) - 1;

                out_buffer.encode_u8(0); // kKdTreeQuantizationEncoding
                out_buffer.encode_u8(compression_level);
                out_buffer.encode_u32(num_points as u32);
                out_buffer.encode_u32(3); // FloatPointsTreeEncoder::version_
                out_buffer.encode_u8(1); // KDTREE
                out_buffer.encode_u32(bits);
                out_buffer.encode_u32(range.to_bits());
                out_buffer.encode_u32(num_points as u32);
                out_buffer.encode_u32(compression_level as u32);
                if num_points == 0 {
                    return Ok(());
                }
                for (p, point) in coordinates.iter().enumerate() {
                    let dst = points.point_mut(p);
                    for (c, &value) in point.iter().enumerate() {
                        dst[c] = (quantize_pre_2_3(value, range, max_quantized_value) as u32)
                            .wrapping_add(max_quantized_value);
                    }
                }
                bits + 1
            }
            DataType::Uint32 => {
                out_buffer.encode_u8(1); // kKdTreeIntegerEncoding
                out_buffer.encode_u8(compression_level);
                out_buffer.encode_u32(num_points as u32);
                for p in 0..num_points {
                    points.point_mut(p).copy_from_slice(&read(p));
                }
                32
            }
            other => {
                return Err(DracoError::unsupported_feature(format!(
                    "A pre-2.3 KD-tree carries Float32 or Uint32, not {other:?}"
                )))
            }
        };
        DynamicIntegerPointsKdTreeEncoder::new(compression_level, 3).encode_points(
            &mut points,
            bit_length,
            out_buffer,
        );
        Ok(())
    }

    pub fn encode_data_needed_by_portable_transforms(
        &self,
        out_buffer: &mut EncoderBuffer,
    ) -> Status {
        self.encode_data_needed_by_portable_transforms_impl(out_buffer, None)
    }

    pub(crate) fn encode_data_needed_by_portable_transforms_with_stats(
        &self,
        out_buffer: &mut EncoderBuffer,
        stats: &mut EncodedSizeStats,
    ) -> Status {
        self.encode_data_needed_by_portable_transforms_impl(out_buffer, Some(stats))
    }

    fn encode_data_needed_by_portable_transforms_impl(
        &self,
        out_buffer: &mut EncoderBuffer,
        mut stats: Option<&mut EncodedSizeStats>,
    ) -> Status {
        for (att_id, transform) in &self.attribute_quantization_transforms {
            let start = out_buffer.data().len();
            transform.encode_parameters(out_buffer)?;
            if let Some(stats) = stats.as_deref_mut() {
                stats.attribute_mut(*att_id).transform_data_bytes +=
                    out_buffer.data().len() - start;
            }
        }

        for &(att_id, min_value) in &self.min_signed_values {
            let start = out_buffer.data().len();
            out_buffer.encode_varint_signed_i32(min_value);
            if let Some(stats) = stats.as_deref_mut() {
                stats.attribute_mut(att_id).transform_data_bytes += out_buffer.data().len() - start;
            }
        }

        Ok(())
    }
}

/// The `Quantizer::QuantizeFloat` of Draco 1.0 to 1.2: the magnitude divided by
/// the range, scaled, rounded half up, and the sign put back.
///
/// The float-to-integer conversion is `static_cast<int32_t>` as an x86 build
/// performs it, which gives `i32::MIN` for a NaN or a value out of range -- the
/// case for every coordinate of a cloud whose range is zero, where the
/// division is `0 / 0`. Rust's `as` saturates instead, and would write other
/// bytes for the same cloud.
#[cfg(feature = "legacy_bitstream_encode")]
fn quantize_pre_2_3(value: f32, range: f32, max_quantized_value: u32) -> i32 {
    let negative = value < 0.0;
    let magnitude = if negative { -value } else { value } / range;
    let rounded = (magnitude * max_quantized_value as f32 + 0.5).floor();
    let truncated = if rounded.is_nan() || !(-2_147_483_648.0..2_147_483_648.0).contains(&rounded) {
        i32::MIN
    } else {
        rounded as i32
    };
    if negative {
        truncated.wrapping_neg()
    } else {
        truncated
    }
}

fn read_as_i32(
    buffer: &crate::data_buffer::DataBuffer,
    offset: usize,
    data_type: DataType,
) -> Result<i32, DracoError> {
    let err = || DracoError::general("KD-tree signed integer attribute buffer is truncated");
    match data_type {
        DataType::Int8 => {
            let mut bytes = [0u8; 1];
            if !buffer.try_read(offset, &mut bytes) {
                return Err(err());
            }
            Ok(bytes[0] as i8 as i32)
        }
        DataType::Int16 => {
            let mut bytes = [0u8; 2];
            if !buffer.try_read(offset, &mut bytes) {
                return Err(err());
            }
            Ok(i16::from_le_bytes(bytes) as i32)
        }
        DataType::Int32 => {
            let mut bytes = [0u8; 4];
            if !buffer.try_read(offset, &mut bytes) {
                return Err(err());
            }
            Ok(i32::from_le_bytes(bytes))
        }
        _ => Ok(0),
    }
}

/// Packs an attribute stored densely in point order, whose components are
/// `W`-byte little-endian unsigned integers, into `columns` of every
/// `total_dim`-wide point of `dst`.
#[inline(always)]
fn pack_dense<const W: usize>(
    src: &[u8],
    dst: &mut [u32],
    total_dim: usize,
    columns: std::ops::Range<usize>,
    read: impl Fn([u8; W]) -> u32,
) {
    // When this attribute fills each point, successive components are
    // contiguous on both sides, even across a point boundary.
    if columns.len() == total_dim {
        for (d, &raw) in dst.iter_mut().zip(src.as_chunks::<W>().0) {
            *d = read(raw);
        }
        return;
    }
    // A one-component attribute, an intensity or a packed color, is common
    // enough to skip the per-point column loop for.
    if columns.len() == 1 {
        for (raw, dst_entry) in src
            .as_chunks::<W>()
            .0
            .iter()
            .zip(dst.chunks_exact_mut(total_dim))
        {
            dst_entry[columns.start] = read(*raw);
        }
        return;
    }
    let width = columns.len() * W;
    for (src_entry, dst_entry) in src.chunks_exact(width).zip(dst.chunks_exact_mut(total_dim)) {
        for (d, raw) in dst_entry[columns.clone()]
            .iter_mut()
            .zip(src_entry.as_chunks::<W>().0)
        {
            *d = read(*raw);
        }
    }
}

fn pack_mapped_points(
    att: &crate::geometry_attribute::PointAttribute,
    num_points: usize,
    offset: usize,
    point_vector: &mut PointDVector,
    mut read_component: impl FnMut(
        &crate::data_buffer::DataBuffer,
        usize,
        usize,
    ) -> Result<u32, DracoError>,
) -> Status {
    let num_att_components = att.num_components() as usize;
    if num_att_components == 0 || num_points == 0 {
        return Ok(());
    }
    let Ok(stride) = usize::try_from(att.byte_stride()) else {
        return Err(DracoError::general("Negative attribute byte stride"));
    };
    let component_size = att.data_type().byte_length();
    for p in 0..num_points {
        let avi = att.mapped_index(PointIndex(p as u32));
        let base = (avi.0 as usize)
            .checked_mul(stride)
            .ok_or_else(|| DracoError::general("Attribute byte offset overflow"))?;
        let dst = point_vector.point_mut(p);
        for c in 0..num_att_components {
            dst[offset + c] = read_component(att.buffer(), base + c * component_size, c)?;
        }
    }
    Ok(())
}

fn read_as_u32(
    buffer: &crate::data_buffer::DataBuffer,
    offset: usize,
    data_type: DataType,
) -> Result<u32, DracoError> {
    let err = || DracoError::general("KD-tree unsigned integer attribute buffer is truncated");
    match data_type {
        DataType::Uint8 => {
            let mut bytes = [0u8; 1];
            if !buffer.try_read(offset, &mut bytes) {
                return Err(err());
            }
            Ok(bytes[0] as u32)
        }
        DataType::Uint16 => {
            let mut bytes = [0u8; 2];
            if !buffer.try_read(offset, &mut bytes) {
                return Err(err());
            }
            Ok(u16::from_le_bytes(bytes) as u32)
        }
        DataType::Uint32 => {
            let mut bytes = [0u8; 4];
            if !buffer.try_read(offset, &mut bytes) {
                return Err(err());
            }
            Ok(u32::from_le_bytes(bytes))
        }
        _ => Ok(0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry_attribute::{GeometryAttributeType, PointAttribute};

    #[test]
    fn dense_full_rows_preserve_unsigned_components() {
        let values = [0, 1, 255, 256, 65535, 65536, 1 << 31, u32::MAX, 17];
        let mut packed = [0; 9];
        let bytes = values.map(u32::to_le_bytes);
        pack_dense(
            bytes.as_flattened(),
            &mut packed,
            3,
            0..3,
            u32::from_le_bytes,
        );
        assert_eq!(packed, values);
        let words = values.map(|v| (v as u16).to_le_bytes());
        pack_dense(words.as_flattened(), &mut packed, 3, 0..3, |b| {
            u32::from(u16::from_le_bytes(b))
        });
        assert_eq!(packed, values.map(|v| v & 0xffff));
        pack_dense(&values.map(|v| v as u8), &mut packed, 3, 0..3, |[v]| {
            u32::from(v)
        });
        assert_eq!(packed, values.map(|v| v & 0xff));
    }

    #[test]
    fn encode_attributes_requires_fresh_transform_without_mutating_output() {
        let mut pc = PointCloud::new();
        pc.set_num_points(2);
        let mut u8_attr = PointAttribute::new();
        u8_attr.init(GeometryAttributeType::Color, 2, DataType::Uint8, false, 2);
        u8_attr.buffer_mut().write(0, &[1, 2, 3, 4]);
        let id = pc.add_attribute(u8_attr);

        let mut encoder = KdTreeAttributesEncoder::new(id);
        let options = EncoderOptions::default();
        let mut out = EncoderBuffer::new();

        // Calling before `transform_attributes_to_portable_format` fails cleanly.
        assert!(encoder.encode_attributes(&options, &mut out).is_err());
        assert!(out.data().is_empty());

        encoder
            .transform_attributes_to_portable_format(&pc, &options)
            .unwrap();
        encoder.encode_attributes(&options, &mut out).unwrap();
        let len_after_first = out.data().len();
        assert!(len_after_first > 0);

        // Second call without re-transforming fails and writes zero extra bytes.
        assert!(encoder.encode_attributes(&options, &mut out).is_err());
        assert_eq!(out.data().len(), len_after_first);
    }

    #[test]
    fn zero_point_and_zero_component_integer_attributes_do_not_panic() {
        let mut pc = PointCloud::new();
        pc.set_num_points(3);
        let mut pos = PointAttribute::new();
        pos.init(
            GeometryAttributeType::Position,
            3,
            DataType::Uint32,
            false,
            3,
        );
        let pos_id = pc.add_attribute(pos);
        let mut empty_comp = PointAttribute::new();
        empty_comp.init(
            GeometryAttributeType::Generic,
            0,
            DataType::Uint32,
            false,
            3,
        );
        let empty_id = pc.add_attribute(empty_comp);

        let options = EncoderOptions::default();
        let mut only_empty = KdTreeAttributesEncoder::new(empty_id);
        only_empty
            .transform_attributes_to_portable_format(&pc, &options)
            .unwrap();
        let mut only_empty_out = EncoderBuffer::new();
        assert!(only_empty
            .encode_attributes(&options, &mut only_empty_out)
            .is_err());
        assert!(only_empty_out.data().is_empty());

        let mut encoder = KdTreeAttributesEncoder::new(pos_id);
        encoder.add_attribute_id(empty_id);
        encoder
            .transform_attributes_to_portable_format(&pc, &options)
            .unwrap();
        let mut out = EncoderBuffer::new();
        encoder.encode_attributes(&options, &mut out).unwrap();

        pc.set_num_points(0);
        only_empty
            .transform_attributes_to_portable_format(&pc, &options)
            .unwrap();
        only_empty
            .encode_attributes(&options, &mut only_empty_out)
            .unwrap();
        encoder
            .transform_attributes_to_portable_format(&pc, &options)
            .unwrap();
        encoder.encode_attributes(&options, &mut out).unwrap();
    }

    #[cfg(feature = "point_cloud_decode")]
    #[test]
    fn mixed_attributes_full_i32_and_repeated_mapping_roundtrip() {
        use crate::decoder_buffer::DecoderBuffer;
        use crate::geometry_indices::AttributeValueIndex;
        use crate::point_cloud_decoder::PointCloudDecoder;
        use crate::point_cloud_encoder::PointCloudEncoder;

        let num_points = 4usize;
        let mut pc = PointCloud::new();
        pc.set_num_points(num_points);

        let mut pos = PointAttribute::new();
        pos.init(
            GeometryAttributeType::Position,
            3,
            DataType::Float32,
            false,
            4,
        );
        for (i, v) in [
            [0.0f32, 1.0, 2.0],
            [1.0, 2.0, 3.0],
            [2.0, 3.0, 4.0],
            [3.0, 4.0, 5.0],
        ]
        .iter()
        .enumerate()
        {
            for (c, &f) in v.iter().enumerate() {
                pos.buffer_mut().write((i * 3 + c) * 4, &f.to_le_bytes());
            }
        }
        let pos_id = pc.add_attribute(pos);

        let mut rgba = PointAttribute::new();
        rgba.init(GeometryAttributeType::Color, 2, DataType::Uint8, false, 2);
        rgba.buffer_mut().write(0, &[10, 20, 200, 250]);
        rgba.set_explicit_mapping_from(&[
            AttributeValueIndex(1),
            AttributeValueIndex(0),
            AttributeValueIndex(1),
            AttributeValueIndex(0),
        ]);
        let rgba_id = pc.add_attribute(rgba);

        let mut u16_attr = PointAttribute::new();
        u16_attr.init(
            GeometryAttributeType::Generic,
            1,
            DataType::Uint16,
            false,
            4,
        );
        for (i, &val) in [0u16, 1024, 4096, 65535].iter().enumerate() {
            u16_attr.buffer_mut().write(i * 2, &val.to_le_bytes());
        }
        let u16_id = pc.add_attribute(u16_attr);

        let mut u32_attr = PointAttribute::new();
        u32_attr.init(
            GeometryAttributeType::Generic,
            1,
            DataType::Uint32,
            false,
            4,
        );
        for (i, &val) in [1u32, 100_000, 0x1234_5678, u32::MAX].iter().enumerate() {
            u32_attr.buffer_mut().write(i * 4, &val.to_le_bytes());
        }
        let u32_id = pc.add_attribute(u32_attr);

        let mut i32_attr = PointAttribute::new();
        i32_attr.init(GeometryAttributeType::Generic, 1, DataType::Int32, false, 4);
        for (i, &val) in [i32::MIN, -7, 42, i32::MAX].iter().enumerate() {
            i32_attr.buffer_mut().write(i * 4, &val.to_le_bytes());
        }
        let i32_id = pc.add_attribute(i32_attr);

        let mut options = EncoderOptions::default();
        options.set_encoding_method(1);
        options.set_attribute_quantization(pos_id, 11);

        let attr_ids = [pos_id, rgba_id, u16_id, u32_id, i32_id];
        let expected_rows = collect_rows_for(&pc, num_points, attr_ids);

        let mut encoder = PointCloudEncoder::new();
        encoder.set_point_cloud(pc);
        let mut buf = EncoderBuffer::new();
        encoder.encode(&options, &mut buf).unwrap();

        let mut dec_pc = PointCloud::new();
        let mut decoder = PointCloudDecoder::new();
        let mut dec_buf = DecoderBuffer::new(buf.data());
        decoder.decode(&mut dec_buf, &mut dec_pc).unwrap();

        let actual_rows = collect_rows_for(&dec_pc, num_points, attr_ids);
        assert_eq!(actual_rows, expected_rows);
    }

    /// Collects point rows for multiset comparison across mixed attributes.
    ///
    /// Positions are integer coordinates quantized at 11 bits over a range of
    /// ~10 (quantization step ~0.005), so `.round() as i32` tolerates up to
    /// ±0.5 rounding error while verifying attribute-to-position pairing.
    /// Sorting `rows` intentionally ignores KD-tree point permutation, which is
    /// verified separately in exact traversal order by
    /// `fixed_walks_match_generic_walks_byte_and_order_for_dim_3_to_8`.
    #[cfg(feature = "point_cloud_decode")]
    fn collect_rows_for(
        cloud: &PointCloud,
        num_points: usize,
        ids: [i32; 5],
    ) -> Vec<([i32; 3], u8, u8, u16, u32, i32)> {
        let p_att = cloud.attribute(ids[0]);
        let c_att = cloud.attribute(ids[1]);
        let s16 = cloud.attribute(ids[2]);
        let s32 = cloud.attribute(ids[3]);
        let si32 = cloud.attribute(ids[4]);
        let mut rows = Vec::with_capacity(num_points);
        for p in 0..num_points {
            let pt = PointIndex(p as u32);
            let pb = p_att.value_bytes(pt).unwrap();
            let cb = c_att.value_bytes(pt).unwrap();
            let b16 = s16.value_bytes(pt).unwrap();
            let b32 = s32.value_bytes(pt).unwrap();
            let bi32 = si32.value_bytes(pt).unwrap();
            let xyz = [
                f32::from_le_bytes(pb[0..4].try_into().unwrap()).round() as i32,
                f32::from_le_bytes(pb[4..8].try_into().unwrap()).round() as i32,
                f32::from_le_bytes(pb[8..12].try_into().unwrap()).round() as i32,
            ];
            rows.push((
                xyz,
                cb[0],
                cb[1],
                u16::from_le_bytes(b16.try_into().unwrap()),
                u32::from_le_bytes(b32.try_into().unwrap()),
                i32::from_le_bytes(bi32.try_into().unwrap()),
            ));
        }
        rows.sort();
        rows
    }
}
