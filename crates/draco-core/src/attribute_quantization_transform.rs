//! Quantization attribute transform.
//!
//! [`AttributeQuantizationTransform`] maps floating-point attribute values onto
//! a fixed-point integer grid defined by an origin, range, and bit count, and
//! inverts it (dequantizes) on decode. This is the most common transform for
//! positions and texture coordinates. Port of Draco's
//! `attribute_quantization_transform.h`.

use crate::attribute_transform::{AttributeTransform, AttributeTransformType};
use crate::attribute_transform_data::AttributeTransformData;
#[cfg(feature = "decoder")]
use crate::decoder_buffer::DecoderBuffer;
use crate::draco_types::DataType;
#[cfg(feature = "encoder")]
use crate::encoder_buffer::EncoderBuffer;
use crate::geometry_attribute::PointAttribute;
use crate::geometry_indices::PointIndex;
#[cfg(feature = "encoder")]
use crate::parallel::{PASS_MIN_VALUES, PIECE};
use crate::prediction_scheme::EntryToPointIdMap;
use crate::quantization_utils::{Dequantizer, Quantizer};
use crate::status::{DracoError, Status};

/// The quantization bit counts this transform can represent.
///
/// Matches upstream's `AttributeQuantizationTransform::IsQuantizationValid`
/// (`1..=30`); the octahedron transform validates its own narrower `2..=30`
/// separately. A prior version of this constant read `1..=31` on the theory
/// that the two ranges were deliberately different sizes -- they are not: 30
/// is upstream's ceiling on both, and 31 quantizes and encodes but produces a
/// stream no decoder, including this crate's own, can read back, because a
/// prediction residual that wide needs a bit width the tagged symbol decoder
/// could not yet represent.
const VALID_QUANTIZATION_BITS: std::ops::RangeInclusive<i32> = 1..=30;

fn invalid_quantization_bits(bits: i32) -> DracoError {
    DracoError::invalid_parameter(format!(
        "Quantization bits {bits} outside the supported range 1..=30"
    ))
}

#[derive(Clone)]
pub struct AttributeQuantizationTransform {
    quantization_bits: i32,
    min_values: Vec<f32>,
    range: f32,
    /// Threads the forward passes may use; see `set_threads`.
    #[cfg(feature = "encoder")]
    threads: usize,
    /// Whether values outside the grid this transform carries are pulled back
    /// onto it rather than quantized past its ends.
    ///
    /// Parameters computed from the data cover every value they were computed
    /// from, so nothing falls outside and this is left off: quantizing
    /// unclamped is what upstream does, and the crate's output stays
    /// byte-identical to C++ Draco's for the same input. An explicitly set
    /// grid -- `quantization_origin` plus `quantization_range` in the encoder
    /// options -- can be narrower than the data by the caller's choice, and
    /// there a value below the origin would quantize negative and ride the
    /// portable attribute's `u32` storage as its wrap-around, and a value past
    /// the top would push the kd-tree coder's bit length to thirty-two. Both
    /// decode back correctly, but neither is what a caller naming a grid
    /// asked to see, so the explicit path clamps each quantized value into
    /// `[0, max_quantized_value]`.
    clamp_to_grid: bool,
}

impl Default for AttributeQuantizationTransform {
    fn default() -> Self {
        Self {
            quantization_bits: -1,
            min_values: Vec::new(),
            range: 0.0,
            #[cfg(feature = "encoder")]
            threads: 1,
            clamp_to_grid: false,
        }
    }
}

impl AttributeQuantizationTransform {
    pub fn new() -> Self {
        Self::default()
    }

    /// Lets `compute_parameters` and the quantization itself run on `threads`.
    /// Each value is quantized as it is alone, and the bounds are combined
    /// piece by piece in order with the comparison the single pass makes, so
    /// they pick the same value among equals (`0.0` and `-0.0` included): the
    /// result does not depend on the count.
    #[cfg(feature = "encoder")]
    pub(crate) fn set_threads(&mut self, threads: usize) {
        self.threads = threads.max(1);
    }

    /// Pulls quantized values back into `[0, max_quantized_value]`, for the
    /// explicit-grid path; see the field's own comment for why the default
    /// leaves them as they are.
    #[cfg(feature = "encoder")]
    pub(crate) fn set_clamp_to_grid(&mut self, enabled: bool) {
        self.clamp_to_grid = enabled;
    }

    /// One quantized value as the portable attribute stores it: clamped onto
    /// the grid where this transform was given an explicit grid, and as
    /// quantized otherwise.
    fn stored_quantized(&self, q_val: i32, max_quantized_value: i32) -> i32 {
        if self.clamp_to_grid {
            q_val.clamp(0, max_quantized_value)
        } else {
            q_val
        }
    }

    pub fn set_parameters(
        &mut self,
        quantization_bits: i32,
        min_values: &[f32],
        range: f32,
    ) -> Status {
        if !VALID_QUANTIZATION_BITS.contains(&quantization_bits) {
            return Err(invalid_quantization_bits(quantization_bits));
        }
        // What the stream carries is what this takes, without second-guessing
        // it: a range of zero is what C++ writes when every value is the same,
        // and its decoder collapses the attribute onto the origin for it. The
        // kd-tree decoder passes through here with exactly that stream, and
        // the encoder's explicit grid is held to more than this instead, in
        // `init_quantization_transform`, where a caller naming a grid means a
        // finite range above zero over finite origin values.
        self.quantization_bits = quantization_bits;
        self.min_values = min_values.to_vec();
        self.range = range;
        Ok(())
    }

    /// What `value` on component `component` becomes after a quantize /
    /// dequantize round trip through these parameters.
    ///
    /// Both halves are monotonic non-decreasing in the value -- quantization
    /// scales by a non-negative `inverse_delta` then floors, dequantization
    /// scales by a non-negative `delta` -- so the round trip is too. That is
    /// what lets a caller wanting the bounds of a *quantized* attribute fold
    /// the original for its min and max and round-trip those two, instead of
    /// materializing the quantized and dequantized attributes to fold the
    /// result: the extremes map to the extremes. The arithmetic below mirrors
    /// `generate_portable_attribute` and `inverse_transform_attribute` term for
    /// term, and lives here so it cannot drift from them.
    pub fn round_trip_component(&self, component: usize, value: f32) -> Result<f32, DracoError> {
        if !VALID_QUANTIZATION_BITS.contains(&self.quantization_bits) {
            return Err(invalid_quantization_bits(self.quantization_bits));
        }
        let Some(&min_value) = self.min_values.get(component) else {
            return Err(DracoError::invalid_parameter(format!(
                "Quantization parameters cover {} components, asked for {component}",
                self.min_values.len()
            )));
        };
        let max_quantized_value: i32 = ((1u64 << (self.quantization_bits as u32)) - 1) as i32;

        let mut quantizer = Quantizer::new();
        quantizer.init(self.range, max_quantized_value);
        let quantized = self.stored_quantized(
            quantizer.quantize_float(value - min_value),
            max_quantized_value,
        );

        let mut dequantizer = Dequantizer::new();
        if !dequantizer.init(self.range, max_quantized_value) {
            return Err(DracoError::invalid_parameter(format!(
                "Dequantizer rejects range {} over {max_quantized_value} steps",
                self.range
            )));
        }
        Ok(dequantizer.dequantize_float(quantized) + min_value)
    }

    pub fn compute_parameters(
        &mut self,
        attribute: &PointAttribute,
        quantization_bits: i32,
    ) -> Status {
        if !VALID_QUANTIZATION_BITS.contains(&quantization_bits) {
            return Err(invalid_quantization_bits(quantization_bits));
        }
        self.quantization_bits = quantization_bits;
        let num_components = attribute.num_components() as usize;

        let num_entries = attribute.size();
        if num_entries == 0 {
            return Err(DracoError::invalid_parameter(
                "Cannot compute quantization parameters from an empty attribute".to_string(),
            ));
        }

        if attribute.data_type() != DataType::Float32 {
            return Err(DracoError::invalid_parameter(format!(
                "Quantization needs a float32 attribute, got {:?}",
                attribute.data_type()
            )));
        }

        let buffer = attribute.buffer();
        let data = buffer.data();
        let byte_stride = attribute.byte_stride() as usize;

        // The buffer is allocated alongside `size()` on the common path, but
        // `buffer_mut()` is public and geometry handed to the encoder may have
        // been assembled from a file whose loader truncated the buffer
        // independently of the value count it reports. Every read is therefore
        // bounds-checked, as the octahedron transform's counterpart already is,
        // rather than sliced unchecked.
        self.min_values = vec![0.0f32; num_components];
        let mut max_values = vec![0.0f32; num_components];

        let read_component = |start: usize| -> Option<f32> {
            let end = start.checked_add(4)?;
            Some(bytemuck::pod_read_unaligned::<f32>(data.get(start..end)?))
        };

        let truncated = || {
            DracoError::general(
                "Attribute source data is truncated relative to its value count".to_string(),
            )
        };

        // Read the first entry to initialize min/max (matching C++ behavior)
        for c in 0..num_components {
            let Some(val) = read_component(c * 4) else {
                return Err(truncated());
            };
            self.min_values[c] = val;
            max_values[c] = val;
        }

        // The same bounds in pieces, side by side: each piece starts from its
        // first entry and keeps the earliest of equal values, and the pieces
        // are folded in order the same way, so the bounds are the single
        // pass's to the bit. Anything a piece cannot read, or a NaN, leaves the
        // single pass below to say what is wrong as it always has.
        #[cfg(feature = "encoder")]
        let folded = self.threads > 1
            && num_entries.saturating_mul(self.min_values.len()) >= PASS_MIN_VALUES
            && self.fold_bounds_in_pieces(data, byte_stride, num_entries, &mut max_values);
        #[cfg(not(feature = "encoder"))]
        let folded = false;

        // Process remaining entries starting from index 1 (matching C++ loop)
        for i in (if folded { num_entries } else { 1 })..num_entries {
            let Some(offset) = i.checked_mul(byte_stride) else {
                return Err(DracoError::general(
                    "Attribute byte offset overflow".to_string(),
                ));
            };
            // One check for the entry, then the components walked in step with
            // the accumulators. The span is what the loop below reads and
            // nothing more, so the entry's own bound is the only one there is.
            let Some(end) = offset.checked_add(num_components * 4) else {
                return Err(DracoError::general(
                    "Attribute byte offset overflow".to_string(),
                ));
            };
            let Some(entry) = data.get(offset..end) else {
                return Err(truncated());
            };
            for (raw, (component_min, component_max)) in entry
                .as_chunks::<4>()
                .0
                .iter()
                .zip(self.min_values.iter_mut().zip(max_values.iter_mut()))
            {
                let val = f32::from_le_bytes(*raw);

                if val.is_nan() {
                    return Err(DracoError::invalid_parameter(
                        "Attribute value is NaN and cannot be quantized".to_string(),
                    ));
                }
                if *component_min > val {
                    *component_min = val;
                }
                if *component_max < val {
                    *component_max = val;
                }
            }
        }

        // Check for NaN/Inf and compute range (matching C++)
        self.range = 0.0;
        for c in 0..num_components {
            if self.min_values[c].is_nan()
                || self.min_values[c].is_infinite()
                || max_values[c].is_nan()
                || max_values[c].is_infinite()
            {
                return Err(DracoError::invalid_parameter(format!(
                    "Attribute component {c} spans a non-finite range and cannot be quantized"
                )));
            }
            let diff = max_values[c] - self.min_values[c];
            // Two finite ends can still be further apart than an f32 holds.
            // Upstream quantizes against the infinite range anyway, and the
            // stream then dequantizes to NaN.
            if !diff.is_finite() {
                return Err(DracoError::invalid_parameter(format!(
                    "Attribute component {c} spans a range wider than f32 and cannot be quantized"
                )));
            }
            if diff > self.range {
                self.range = diff;
            }
        }

        // Every value the same leaves a zero range, which the quantizer would
        // divide by. Unit length instead, as upstream does, so they all
        // quantize to the same bucket.
        if self.range == 0.0 {
            self.range = 1.0;
        }

        Ok(())
    }

    /// Folds the bounds of entries `1..num_entries` into `min_values` and
    /// `max_values`, which hold entry 0's, a piece a thread. `false`, and the
    /// bounds untouched, where any piece met a NaN or an entry it cannot read.
    #[cfg(feature = "encoder")]
    fn fold_bounds_in_pieces(
        &mut self,
        data: &[u8],
        byte_stride: usize,
        num_entries: usize,
        max_values: &mut [f32],
    ) -> bool {
        let num_components = self.min_values.len();
        let pieces = crate::parallel::map(
            (num_entries - 1).div_ceil(PIECE),
            self.threads,
            |piece| -> Option<(Vec<f32>, Vec<f32>)> {
                let start = 1 + piece * PIECE;
                let end = (start + PIECE).min(num_entries);
                let mut bounds: Option<(Vec<f32>, Vec<f32>)> = None;
                for i in start..end {
                    let offset = i.checked_mul(byte_stride)?;
                    let entry = data.get(offset..offset.checked_add(num_components * 4)?)?;
                    let values = entry
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .map(|raw| f32::from_le_bytes(*raw));
                    match &mut bounds {
                        None => {
                            let values: Vec<f32> = values.collect();
                            if values.iter().any(|value| value.is_nan()) {
                                return None;
                            }
                            bounds = Some((values.clone(), values));
                        }
                        Some((mins, maxs)) => {
                            for (val, (min, max)) in
                                values.zip(mins.iter_mut().zip(maxs.iter_mut()))
                            {
                                if val.is_nan() {
                                    return None;
                                }
                                if *min > val {
                                    *min = val;
                                }
                                if *max < val {
                                    *max = val;
                                }
                            }
                        }
                    }
                }
                bounds
            },
        );
        let Some(pieces) = pieces.into_iter().collect::<Option<Vec<_>>>() else {
            return false;
        };
        for (mins, maxs) in pieces {
            for c in 0..num_components {
                if self.min_values[c] > mins[c] {
                    self.min_values[c] = mins[c];
                }
                if max_values[c] < maxs[c] {
                    max_values[c] = maxs[c];
                }
            }
        }
        true
    }

    /// Quantizes `attribute` into `target_attribute`, reporting what went wrong
    /// when the source cannot supply the values asked of it.
    ///
    /// The source offset is `mapped_index(point) * byte_stride`, and the mapped
    /// index is caller data: an attribute whose point map does not cover the
    /// points this encode walks yields the invalid index, whose offset is past
    /// the end of any buffer. The octahedron transform's counterpart already
    /// refuses a source too short for what it is asked to read; this one
    /// indexed and panicked.
    fn generate_portable_attribute(
        &self,
        attribute: &PointAttribute,
        point_ids: EntryToPointIdMap<'_>,
        target_attribute: &mut PointAttribute,
    ) -> Status {
        if !VALID_QUANTIZATION_BITS.contains(&self.quantization_bits) {
            // Invalid state; caller should have initialized parameters.
            return Err(invalid_quantization_bits(self.quantization_bits));
        }
        let num_points = if point_ids.is_empty() {
            attribute.size()
        } else {
            point_ids.len()
        };
        let num_components = attribute.num_components() as usize;

        // `min_values` was sized by `compute_parameters` from whichever
        // attribute it was given, and nothing ties that to the attribute being
        // transformed here. The loops below index it per component -- the fast
        // path as `min_values[0..3]` literally -- so a transform computed for
        // two components and applied to three panicked, reachable through the
        // public `AttributeTransform::transform_attribute`. The inverse
        // direction has checked exactly this since it was written; this is the
        // forward half of the same check.
        if self.min_values.len() < num_components {
            return Err(DracoError::invalid_parameter(format!(
                "Quantization parameters cover {} components, attribute has {num_components}",
                self.min_values.len()
            )));
        }

        target_attribute.init(
            attribute.attribute_type(),
            num_components as u8,
            DataType::Uint32, // Quantized values are usually stored as integers
            false,
            num_points,
        );

        // quantization_bits tops out at 30, so this fits in i32 either way;
        // the u64 shift is kept so a future range change doesn't have to
        // remember to widen it.
        let max_quantized_value: i32 = ((1u64 << (self.quantization_bits as u32)) - 1) as i32;
        let mut quantizer = Quantizer::new();
        quantizer.init(self.range, max_quantized_value);

        let src_buffer = attribute.buffer();
        let src_stride = attribute.byte_stride() as usize;
        let dst_stride = target_attribute.byte_stride() as usize;
        let dst_buffer = target_attribute.buffer_mut();
        let src_data = src_buffer.data();
        let dst_data = dst_buffer.data_mut();

        // Pre-allocate qvals outside the loop for debug printing.
        #[cfg(feature = "debug_logs")]
        let mut qvals = vec![0i32; num_components];
        #[cfg(feature = "debug_logs")]
        let debug_cmp_cpp = crate::debug_env_enabled("DRACO_DEBUG_CMP_CPP");
        #[cfg(feature = "debug_logs")]
        let debug_cmp_cpp_max_print = std::env::var("DRACO_DEBUG_CMP_MAX_PRINT")
            .ok()
            .and_then(|s| s.parse::<usize>().ok())
            .unwrap_or(20);
        #[cfg(feature = "debug_logs")]
        let debug_cmp_cpp_file = std::env::var("DRACO_DEBUG_CMP_CPP_FILE").ok();

        // The points in pieces, side by side. A point's value is a function of
        // its own source entry, so the pieces write what one pass would; any
        // point a piece cannot read hands the whole attribute to the passes
        // below, which say what is wrong as they always have. The pieces read
        // each point through its map, which the fast path below does not when
        // it is given no point ids; so with none they run only where the map
        // is the identity and the two read the same entries.
        #[cfg(all(feature = "encoder", not(feature = "debug_logs")))]
        if self.threads > 1
            && num_points.saturating_mul(num_components) >= PASS_MIN_VALUES
            && dst_stride == num_components * 4
            && (!point_ids.is_empty() || attribute.is_mapping_identity())
            && self.quantize_in_pieces(attribute, point_ids, dst_data, num_points, num_components)
        {
            return Ok(());
        }

        // Fast path for common case: 3-component float -> 3-component uint32
        // with identity mapping (sequential encoding)
        if num_components == 3 && point_ids.is_empty() {
            for i in 0..num_points {
                let src_offset = i * src_stride;
                let dst_offset = i * dst_stride;
                if src_offset + 12 > src_data.len() || dst_offset + 12 > dst_data.len() {
                    return Err(DracoError::general(
                        "Quantization source or target data is truncated".to_string(),
                    ));
                }

                // Read 3 floats
                let raw_x = f32::from_le_bytes([
                    src_data[src_offset],
                    src_data[src_offset + 1],
                    src_data[src_offset + 2],
                    src_data[src_offset + 3],
                ]);
                let raw_y = f32::from_le_bytes([
                    src_data[src_offset + 4],
                    src_data[src_offset + 5],
                    src_data[src_offset + 6],
                    src_data[src_offset + 7],
                ]);
                let raw_z = f32::from_le_bytes([
                    src_data[src_offset + 8],
                    src_data[src_offset + 9],
                    src_data[src_offset + 10],
                    src_data[src_offset + 11],
                ]);

                // Quantize
                let q_x = self.stored_quantized(
                    quantizer.quantize_float(raw_x - self.min_values[0]),
                    max_quantized_value,
                ) as u32;
                let q_y = self.stored_quantized(
                    quantizer.quantize_float(raw_y - self.min_values[1]),
                    max_quantized_value,
                ) as u32;
                let q_z = self.stored_quantized(
                    quantizer.quantize_float(raw_z - self.min_values[2]),
                    max_quantized_value,
                ) as u32;

                // Write 3 uint32s
                dst_data[dst_offset..dst_offset + 4].copy_from_slice(&q_x.to_le_bytes());
                dst_data[dst_offset + 4..dst_offset + 8].copy_from_slice(&q_y.to_le_bytes());
                dst_data[dst_offset + 8..dst_offset + 12].copy_from_slice(&q_z.to_le_bytes());
            }
        } else {
            // Generic path
            for i in 0..num_points {
                // Use mapped_index to get the correct AttributeValueIndex, matching C++ behavior
                let point_idx = if point_ids.is_empty() {
                    PointIndex(i as u32)
                } else {
                    PointIndex(point_ids.get(i).unwrap_or(u32::MAX))
                };
                let att_val_idx = attribute.mapped_index(point_idx);
                let Some(src_offset) = (att_val_idx.0 as usize).checked_mul(src_stride) else {
                    return Err(DracoError::general(
                        "Attribute byte offset overflow".to_string(),
                    ));
                };
                let dst_offset = i * dst_stride;
                if src_offset + num_components * 4 > src_data.len()
                    || dst_offset + num_components * 4 > dst_data.len()
                {
                    return Err(DracoError::general(
                        "Quantization source or target data is truncated".to_string(),
                    ));
                }

                // The point's components are contiguous on both sides, and the
                // check above already covers the whole span. Taking it as one
                // slice per side leaves the loop with no offset to re-derive
                // and no bound to re-prove per component.
                let src_entry = &src_data[src_offset..src_offset + num_components * 4];
                let dst_entry = &mut dst_data[dst_offset..dst_offset + num_components * 4];
                let mins = &self.min_values[..num_components];
                for (c, (src_component, dst_component)) in src_entry
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .zip(dst_entry.as_chunks_mut::<4>().0.iter_mut())
                    .enumerate()
                {
                    // Read raw component then subtract min to match C++ ordering
                    let raw_val = f32::from_le_bytes(*src_component);
                    let val = raw_val - mins[c];
                    let q_val =
                        self.stored_quantized(quantizer.quantize_float(val), max_quantized_value);

                    #[cfg(feature = "debug_logs")]
                    {
                        qvals[c] = q_val;
                    }

                    *dst_component = (q_val as u32).to_le_bytes();
                }

                // Allow limiting how many points are printed via env var.
                #[cfg(feature = "debug_logs")]
                {
                    if debug_cmp_cpp && i < debug_cmp_cpp_max_print {
                        let orig_pt = point_idx.0;
                        debug_log!("RUST QT orig_pt={} P{}: {:?}", orig_pt, i, qvals);
                        if let Some(fname) = debug_cmp_cpp_file.as_deref() {
                            use std::io::Write;
                            if let Ok(mut f) = std::fs::OpenOptions::new()
                                .create(true)
                                .append(true)
                                .open(fname)
                            {
                                let _ =
                                    writeln!(f, "RUST QT orig_pt={} P{}: {:?}", orig_pt, i, qvals);
                            }
                        }
                    }
                }
            }
        }

        Ok(())
    }

    /// `generate_portable_attribute`'s generic pass over `num_points` tightly
    /// packed target entries, a piece a thread. `false` when a point's source
    /// entry is out of reach, the target then partly written.
    #[cfg(all(feature = "encoder", not(feature = "debug_logs")))]
    fn quantize_in_pieces(
        &self,
        attribute: &PointAttribute,
        point_ids: EntryToPointIdMap<'_>,
        dst_data: &mut [u8],
        num_points: usize,
        num_components: usize,
    ) -> bool {
        let max_quantized_value: i32 = ((1u64 << (self.quantization_bits as u32)) - 1) as i32;
        let width = num_components * 4;
        let src_data = attribute.buffer().data();
        let src_stride = attribute.byte_stride() as usize;
        let mins = &self.min_values[..num_components];
        let failed = std::sync::atomic::AtomicBool::new(false);
        crate::parallel::for_each_chunk_mut(
            &mut dst_data[..num_points * width],
            PIECE * width,
            self.threads,
            |piece, chunk| {
                let mut quantizer = Quantizer::new();
                quantizer.init(self.range, max_quantized_value);
                for (offset, dst_entry) in chunk.chunks_exact_mut(width).enumerate() {
                    let i = piece * PIECE + offset;
                    let point_idx = if point_ids.is_empty() {
                        PointIndex(i as u32)
                    } else {
                        PointIndex(point_ids.get(i).unwrap_or(u32::MAX))
                    };
                    let source = (attribute.mapped_index(point_idx).0 as usize)
                        .checked_mul(src_stride)
                        .and_then(|start| src_data.get(start..start.checked_add(width)?));
                    let Some(src_entry) = source else {
                        failed.store(true, std::sync::atomic::Ordering::Relaxed);
                        return;
                    };
                    for ((src_component, dst_component), &min_value) in src_entry
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .zip(dst_entry.as_chunks_mut::<4>().0.iter_mut())
                        .zip(mins)
                    {
                        let value = f32::from_le_bytes(*src_component) - min_value;
                        *dst_component = (self
                            .stored_quantized(quantizer.quantize_float(value), max_quantized_value)
                            as u32)
                            .to_le_bytes();
                    }
                }
            },
        );
        !failed.into_inner()
    }

    fn prepare_dequantizer(
        &self,
        target_attribute: &PointAttribute,
    ) -> Result<(Dequantizer, usize, usize), DracoError> {
        if target_attribute.data_type() != DataType::Float32 {
            return Err(DracoError::invalid_parameter(format!(
                "Dequantization needs a float32 target, got {:?}",
                target_attribute.data_type()
            )));
        }

        if !VALID_QUANTIZATION_BITS.contains(&self.quantization_bits) {
            return Err(invalid_quantization_bits(self.quantization_bits));
        }

        // quantization_bits tops out at 30, so this fits in i32 either way;
        // the u64 shift is kept so a future range change doesn't have to
        // remember to widen it.
        let max_quantized_value: i32 = ((1u64 << (self.quantization_bits as u32)) - 1) as i32;
        let mut dequantizer = Dequantizer::new();
        if !dequantizer.init(self.range, max_quantized_value) {
            return Err(DracoError::invalid_parameter(format!(
                "Dequantizer rejects range {} over {max_quantized_value} steps",
                self.range
            )));
        }

        let num_components = target_attribute.num_components() as usize;
        if self.min_values.len() < num_components {
            return Err(DracoError::invalid_parameter(format!(
                "Quantization parameters cover {} components, attribute has {num_components}",
                self.min_values.len()
            )));
        }

        let Ok(dst_stride) = usize::try_from(target_attribute.byte_stride()) else {
            return Err(DracoError::general("Negative target byte stride"));
        };

        Ok((dequantizer, num_components, dst_stride))
    }

    /// Dequantizes strided `u32` samples produced by the KD-tree decoder
    /// directly into `target_attribute` without materializing an intermediate
    /// byte-packed `Uint32` portable attribute.
    #[cfg(feature = "point_cloud_decode")]
    pub(crate) fn inverse_transform_strided_u32(
        &self,
        decoded: &[u32],
        num_values: usize,
        total_dimensionality: usize,
        offset: usize,
        target_attribute: &mut PointAttribute,
    ) -> Status {
        let (dequantizer, num_components, dst_stride) =
            self.prepare_dequantizer(target_attribute)?;

        let overflow = || DracoError::general("Attribute byte range overflow");
        let truncated = || DracoError::general("Dequantization source or target data is truncated");
        let alloc_failed = |_| DracoError::general("Failed to allocate dequantized values");

        let Some(offset_end) = offset.checked_add(num_components) else {
            return Err(overflow());
        };
        if offset_end > total_dimensionality {
            return Err(truncated());
        }

        const COMPONENT_SIZE: usize = std::mem::size_of::<u32>();
        let Some(tight_stride) = num_components.checked_mul(COMPONENT_SIZE) else {
            return Err(overflow());
        };
        let Some(required_src) = num_values.checked_mul(total_dimensionality) else {
            return Err(overflow());
        };
        let Some(src) = decoded.get(..required_src) else {
            return Err(truncated());
        };
        let Some(required_dst) = num_values.checked_mul(dst_stride) else {
            return Err(overflow());
        };

        // The only caller dequantizes into attributes the KD-tree decoder
        // declared, which store their components tightly (`init_deferred`).
        // Any other stride is refused before anything is allocated or written,
        // rather than given a path no attribute in this crate takes.
        if num_components > 0 && dst_stride != tight_stride {
            return Err(DracoError::general(format!(
                "Dequantization target stride {dst_stride} is not the tight {tight_stride}"
            )));
        }
        let tight = num_components > 0;
        if tight && target_attribute.buffer().data_size() == 0 {
            let mins = &self.min_values[..num_components];
            return target_attribute
                .buffer_mut()
                .try_fill_with(required_dst, |out| {
                    if num_components == 3 {
                        let [m0, m1, m2] = [mins[0], mins[1], mins[2]];
                        for src_entry in src.chunks_exact(total_dimensionality) {
                            let s = &src_entry[offset..offset + 3];
                            let f0 = dequantizer.dequantize_float(s[0] as i32) + m0;
                            let f1 = dequantizer.dequantize_float(s[1] as i32) + m1;
                            let f2 = dequantizer.dequantize_float(s[2] as i32) + m2;
                            let mut bytes = [0u8; 12];
                            bytes[0..4].copy_from_slice(&f0.to_le_bytes());
                            bytes[4..8].copy_from_slice(&f1.to_le_bytes());
                            bytes[8..12].copy_from_slice(&f2.to_le_bytes());
                            out.extend_from_slice(&bytes);
                        }
                    } else {
                        for src_entry in src.chunks_exact(total_dimensionality) {
                            let src_comp = &src_entry[offset..offset_end];
                            for (&q, &min_value) in src_comp.iter().zip(mins) {
                                let val = dequantizer.dequantize_float(q as i32) + min_value;
                                out.extend_from_slice(&val.to_le_bytes());
                            }
                        }
                    }
                })
                .map_err(alloc_failed);
        }

        if target_attribute.buffer().data_size() < required_dst {
            target_attribute
                .buffer_mut()
                .try_resize(required_dst)
                .map_err(alloc_failed)?;
        }
        if num_components == 0 {
            return Ok(());
        }

        let dst_data = target_attribute.buffer_mut().data_mut();
        if dst_data.len() < required_dst {
            return Err(truncated());
        }

        let mins = &self.min_values[..num_components];
        for (src_entry, dst_entry) in src
            .chunks_exact(total_dimensionality)
            .zip(dst_data[..required_dst].chunks_exact_mut(tight_stride))
        {
            let src_comp = &src_entry[offset..offset_end];
            for ((&q, dst_component), &min_value) in src_comp
                .iter()
                .zip(dst_entry.as_chunks_mut::<4>().0.iter_mut())
                .zip(mins)
            {
                let val = dequantizer.dequantize_float(q as i32) + min_value;
                *dst_component = val.to_le_bytes();
            }
        }
        Ok(())
    }

    /// Quantizes `num_points` entries of `Float32` `attribute` directly into
    /// interleaved `[u32; total_dimensionality]` slots at `offset`, without
    /// materializing an intermediate byte-packed `Uint32` portable attribute.
    #[cfg(feature = "encoder")]
    pub(crate) fn transform_strided_u32(
        &self,
        attribute: &PointAttribute,
        num_points: usize,
        total_dimensionality: usize,
        offset: usize,
        dst: &mut [u32],
    ) -> Status {
        self.transform_strided(
            attribute,
            num_points,
            total_dimensionality,
            offset,
            dst,
            None,
        )
    }

    /// Writes the sequential predictor's integers directly in output order.
    #[cfg(feature = "encoder")]
    pub(crate) fn transform_ordered_i32(
        &self,
        attribute: &PointAttribute,
        point_ids: &[PointIndex],
        dst: &mut [i32],
    ) -> Status {
        let width = attribute.num_components() as usize;
        if point_ids.len().checked_mul(width) != Some(dst.len()) {
            return Err(DracoError::invalid_parameter(
                "Quantization target size does not match the ordered attribute",
            ));
        }
        if width == 0 {
            return Ok(());
        }
        let dst = bytemuck::cast_slice_mut(dst);
        let write = |ids: &[PointIndex], dst: &mut [u32]| {
            self.transform_strided(attribute, ids.len(), width, 0, dst, Some(ids))
        };
        if self.threads <= 1 || dst.len() < PASS_MIN_VALUES {
            return write(point_ids, dst);
        }
        let failure = std::sync::Mutex::new(Ok(()));
        crate::parallel::for_each_chunk_mut(dst, PIECE * width, self.threads, |piece, chunk| {
            let start = piece * PIECE;
            let ids = &point_ids[start..start + chunk.len() / width];
            if let Err(error) = write(ids, chunk) {
                *failure.lock().unwrap() = Err(error);
            }
        });
        failure.into_inner().unwrap()
    }

    #[cfg(feature = "encoder")]
    fn transform_strided(
        &self,
        attribute: &PointAttribute,
        num_points: usize,
        total_dimensionality: usize,
        offset: usize,
        dst: &mut [u32],
        point_ids: Option<&[PointIndex]>,
    ) -> Status {
        if !VALID_QUANTIZATION_BITS.contains(&self.quantization_bits) {
            return Err(invalid_quantization_bits(self.quantization_bits));
        }
        if attribute.data_type() != DataType::Float32 {
            return Err(DracoError::invalid_parameter(format!(
                "Quantization requires Float32 source attribute, got {:?}",
                attribute.data_type()
            )));
        }
        let num_components = attribute.num_components() as usize;
        if self.min_values.len() < num_components {
            return Err(DracoError::invalid_parameter(format!(
                "Quantization parameters cover {} components, attribute has {num_components}",
                self.min_values.len()
            )));
        }

        let overflow = || DracoError::general("Attribute byte offset overflow");
        let truncated = || DracoError::general("Quantization source or target data is truncated");

        let Some(offset_end) = offset.checked_add(num_components) else {
            return Err(overflow());
        };
        if offset_end > total_dimensionality {
            return Err(truncated());
        }
        let Some(required_dst) = num_points.checked_mul(total_dimensionality) else {
            return Err(overflow());
        };
        let Some(dst) = dst.get_mut(..required_dst) else {
            return Err(truncated());
        };
        let Ok(src_stride) = usize::try_from(attribute.byte_stride()) else {
            return Err(DracoError::general("Negative source byte stride"));
        };
        let Some(width) = num_components.checked_mul(4) else {
            return Err(overflow());
        };
        if num_components == 0 || num_points == 0 {
            return Ok(());
        }

        let max_quantized_value: i32 = ((1u64 << (self.quantization_bits as u32)) - 1) as i32;
        let mut quantizer = Quantizer::new();
        quantizer.init(self.range, max_quantized_value);
        let src_data = attribute.buffer().data();

        if point_ids.is_none() && attribute.is_mapping_identity() && src_stride == width {
            if let Some(src) = num_points
                .checked_mul(src_stride)
                .and_then(|n| src_data.get(..n))
            {
                if num_components == 3 {
                    let mins = [self.min_values[0], self.min_values[1], self.min_values[2]];
                    for (raw, dst_entry) in src
                        .as_chunks::<4>()
                        .0
                        .as_chunks::<3>()
                        .0
                        .iter()
                        .zip(dst.chunks_exact_mut(total_dimensionality))
                    {
                        dst_entry[offset..offset + 3].copy_from_slice(&self.quantize_xyz_chunk(
                            raw,
                            mins,
                            &quantizer,
                            max_quantized_value,
                        ));
                    }
                    return Ok(());
                }
                let mins = &self.min_values[..num_components];
                for (src_entry, dst_entry) in src
                    .chunks_exact(width)
                    .zip(dst.chunks_exact_mut(total_dimensionality))
                {
                    let dst_comp = &mut dst_entry[offset..offset_end];
                    for ((raw, d), &min_val) in
                        src_entry.as_chunks::<4>().0.iter().zip(dst_comp).zip(mins)
                    {
                        let val = f32::from_le_bytes(*raw) - min_val;
                        *d = self
                            .stored_quantized(quantizer.quantize_float(val), max_quantized_value)
                            as u32;
                    }
                }
                return Ok(());
            }
        }

        let mins = &self.min_values[..num_components];
        for (i, dst_entry) in dst.chunks_exact_mut(total_dimensionality).enumerate() {
            let point = point_ids.map_or(PointIndex(i as u32), |ids| ids[i]);
            let att_val_idx = attribute.mapped_index(point);
            let Some(src_offset) = (att_val_idx.0 as usize).checked_mul(src_stride) else {
                return Err(overflow());
            };
            let Some(src_end) = src_offset.checked_add(width) else {
                return Err(overflow());
            };
            let Some(src_entry) = src_data.get(src_offset..src_end) else {
                return Err(truncated());
            };
            let dst_comp = &mut dst_entry[offset..offset_end];
            for ((raw, d), &min_val) in src_entry.as_chunks::<4>().0.iter().zip(dst_comp).zip(mins)
            {
                let val = f32::from_le_bytes(*raw) - min_val;
                *d = self.stored_quantized(quantizer.quantize_float(val), max_quantized_value)
                    as u32;
            }
        }

        Ok(())
    }

    #[cfg(feature = "encoder")]
    #[inline(always)]
    fn quantize_xyz_chunk(
        &self,
        components: &[[u8; 4]; 3],
        mins: [f32; 3],
        quantizer: &Quantizer,
        max_quantized_value: i32,
    ) -> [u32; 3] {
        let quantize = |bytes: [u8; 4], min: f32| {
            let val = f32::from_le_bytes(bytes) - min;
            self.stored_quantized(quantizer.quantize_float(val), max_quantized_value) as u32
        };
        [
            quantize(components[0], mins[0]),
            quantize(components[1], mins[1]),
            quantize(components[2], mins[2]),
        ]
    }
}

impl AttributeTransform for AttributeQuantizationTransform {
    fn transform_type(&self) -> AttributeTransformType {
        AttributeTransformType::QuantizationTransform
    }

    fn init_from_attribute(&mut self, attribute: &PointAttribute) -> Status {
        let Some(data) = attribute.attribute_transform_data() else {
            return Err(DracoError::invalid_parameter(
                "Attribute carries no transform data".to_string(),
            ));
        };
        if data.transform_type() != AttributeTransformType::QuantizationTransform {
            return Err(DracoError::invalid_parameter(format!(
                "Attribute carries {:?}, not a quantization transform",
                data.transform_type()
            )));
        }
        let truncated = || {
            DracoError::invalid_parameter(
                "Attribute transform data is shorter than the quantization parameters".to_string(),
            )
        };

        let mut byte_offset = 0;
        let Some(bits) = data.get_parameter_value::<i32>(byte_offset) else {
            return Err(truncated());
        };
        self.quantization_bits = bits;
        byte_offset += 4;

        let num_components = attribute.num_components() as usize;
        self.min_values.resize(num_components, 0.0);
        for i in 0..num_components {
            let Some(val) = data.get_parameter_value::<f32>(byte_offset) else {
                return Err(truncated());
            };
            self.min_values[i] = val;
            byte_offset += 4;
        }

        let Some(range) = data.get_parameter_value::<f32>(byte_offset) else {
            return Err(truncated());
        };
        self.range = range;

        Ok(())
    }

    fn copy_to_attribute_transform_data(&self, out_data: &mut AttributeTransformData) {
        out_data.set_transform_type(AttributeTransformType::QuantizationTransform);
        out_data.append_parameter_value(self.quantization_bits);
        for &val in &self.min_values {
            out_data.append_parameter_value(val);
        }
        out_data.append_parameter_value(self.range);
    }

    fn transform_attribute(
        &self,
        attribute: &PointAttribute,
        point_ids: EntryToPointIdMap<'_>,
        target_attribute: &mut PointAttribute,
    ) -> Status {
        self.generate_portable_attribute(attribute, point_ids, target_attribute)
    }

    fn inverse_transform_attribute(
        &self,
        attribute: &PointAttribute,
        target_attribute: &mut PointAttribute,
    ) -> Status {
        let (dequantizer, num_components, dst_stride) =
            self.prepare_dequantizer(target_attribute)?;
        let num_values = target_attribute.size();
        let Ok(src_stride) = usize::try_from(attribute.byte_stride()) else {
            return Err(DracoError::general(
                "Negative source byte stride".to_string(),
            ));
        };
        let overflow = || DracoError::general("Attribute byte range overflow".to_string());
        let truncated =
            || DracoError::general("Dequantization source or target data is truncated".to_string());

        const COMPONENT_SIZE: usize = std::mem::size_of::<u32>();
        let Some(tight_stride) = num_components.checked_mul(COMPONENT_SIZE) else {
            return Err(overflow());
        };
        let tight = attribute.data_type() == DataType::Uint32
            && num_components > 0
            && src_stride == tight_stride
            && dst_stride == tight_stride;

        // The decode's case: an empty target, both sides tightly packed. The
        // values are appended in order as they are made, so the target is
        // written once, where sizing it first and then writing would fill it
        // with zeros only to overwrite every one.
        if tight && target_attribute.buffer().data_size() == 0 {
            let Some(required) = num_values.checked_mul(tight_stride) else {
                return Err(overflow());
            };
            let Some(src) = attribute.buffer().data().get(..required) else {
                return Err(truncated());
            };
            let (src_values, _) = src.as_chunks::<4>();
            let mins = &self.min_values[..num_components];
            return target_attribute
                .buffer_mut()
                .try_fill_with(required, |out| {
                    for entry in src_values.chunks_exact(num_components) {
                        for (src_component, &min_value) in entry.iter().zip(mins) {
                            let quantized = i32::from_le_bytes(*src_component);
                            out.extend_from_slice(
                                &(dequantizer.dequantize_float(quantized) + min_value)
                                    .to_le_bytes(),
                            );
                        }
                    }
                })
                .map_err(|_| DracoError::general("Failed to allocate dequantized values"));
        }

        // The target arrives unreserved from a decode: the count came out of a
        // header, and reserving for a header is what let a 9 KB stream ask for
        // gigabytes. It is sized here instead, where the values to put in it
        // already exist -- in the source, whose own length is checked below and
        // whose bytes came off the stream. A count the source cannot cover is
        // still refused there rather than reserved for here.
        if let (Some(required_src), Some(required_dst)) = (
            num_values.checked_mul(src_stride),
            num_values.checked_mul(dst_stride),
        ) {
            if attribute.buffer().data_size() >= required_src
                && target_attribute.buffer().data_size() < required_dst
            {
                target_attribute
                    .buffer_mut()
                    .try_resize(required_dst)
                    .map_err(|_| {
                        DracoError::general("Failed to allocate dequantized values".to_string())
                    })?;
            }
        }

        let src_buffer = attribute.buffer();
        let dst_buffer = target_attribute.buffer_mut();
        let src_data = src_buffer.data();
        let dst_data = dst_buffer.data_mut();

        if tight {
            let Some(required_src) = num_values.checked_mul(src_stride) else {
                return Err(overflow());
            };
            let Some(required_dst) = num_values.checked_mul(dst_stride) else {
                return Err(overflow());
            };
            if src_data.len() < required_src || dst_data.len() < required_dst {
                return Err(truncated());
            }

            // Both sides are tightly packed, so an entry is `tight_stride`
            // contiguous bytes on each and a component is four of those. Walking
            // them as chunks leaves the loop with no offset to compute and no
            // bound to re-prove: the two length checks above cover every read
            // and write below, and a four-byte chunk is an array, so reading
            // and writing one carries no check of its own.
            //
            // This replaces an unrolled arm per component count, each indexing
            // the source a byte at a time. It also widens the fast path, which
            // stopped at four components for no reason the arms explained.
            let mins = &self.min_values[..num_components];
            for (src_entry, dst_entry) in src_data[..required_src]
                .chunks_exact(tight_stride)
                .zip(dst_data[..required_dst].chunks_exact_mut(tight_stride))
            {
                for ((src_component, dst_component), &min_value) in src_entry
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .zip(dst_entry.as_chunks_mut::<4>().0.iter_mut())
                    .zip(mins.iter())
                {
                    let quantized = i32::from_le_bytes(*src_component);
                    *dst_component =
                        (dequantizer.dequantize_float(quantized) + min_value).to_le_bytes();
                }
            }

            return Ok(());
        }

        for i in 0..num_values {
            let Some(src_offset) = i.checked_mul(src_stride) else {
                return Err(overflow());
            };
            let Some(dst_offset) = i.checked_mul(dst_stride) else {
                return Err(overflow());
            };

            for c in 0..num_components {
                let Some(component_offset) = c.checked_mul(4) else {
                    return Err(overflow());
                };
                let Some(src_pos) = src_offset.checked_add(component_offset) else {
                    return Err(overflow());
                };
                let Some(src_end) = src_pos.checked_add(4) else {
                    return Err(overflow());
                };
                let Some(src_bytes) = src_data.get(src_pos..src_end) else {
                    return Err(truncated());
                };
                let q_val =
                    i32::from_le_bytes([src_bytes[0], src_bytes[1], src_bytes[2], src_bytes[3]]);

                let val = dequantizer.dequantize_float(q_val) + self.min_values[c];
                let Some(dst_pos) = dst_offset.checked_add(component_offset) else {
                    return Err(overflow());
                };
                let Some(dst_end) = dst_pos.checked_add(4) else {
                    return Err(overflow());
                };
                let Some(dst_bytes) = dst_data.get_mut(dst_pos..dst_end) else {
                    return Err(truncated());
                };
                dst_bytes.copy_from_slice(&val.to_le_bytes());
            }
        }

        Ok(())
    }

    #[cfg(feature = "encoder")]
    fn encode_parameters(&self, encoder_buffer: &mut EncoderBuffer) -> Status {
        // The sibling octahedron transform gates this on `is_initialized`;
        // this one wrote whatever it held. On a transform whose parameters were
        // never computed that is `-1`, which `as u8` truncates to `0xFF` -- a
        // quantization-bits byte no decoder accepts, written into the stream
        // and reported as success. Every in-tree caller computes parameters
        // first and checks that call, so this is the trait method's own
        // contract rather than a live defect.
        if !VALID_QUANTIZATION_BITS.contains(&self.quantization_bits) {
            return Err(invalid_quantization_bits(self.quantization_bits));
        }
        for &val in &self.min_values {
            encoder_buffer.encode(val);
        }
        encoder_buffer.encode(self.range);
        encoder_buffer.encode_u8(self.quantization_bits as u8);
        Ok(())
    }

    #[cfg(feature = "decoder")]
    fn decode_parameters(
        &mut self,
        attribute: &PointAttribute,
        decoder_buffer: &mut DecoderBuffer,
    ) -> Status {
        let num_components = attribute.num_components() as usize;
        let truncated = |what: &str| {
            DracoError::buffer(format!(
                "Stream ends before the quantization {what} it declares"
            ))
        };

        self.min_values.resize(num_components, 0.0);
        for i in 0..num_components {
            let Ok(val) = decoder_buffer.decode::<f32>() else {
                return Err(truncated("minimum values"));
            };
            self.min_values[i] = val;
        }

        let Ok(range) = decoder_buffer.decode::<f32>() else {
            return Err(truncated("range"));
        };
        self.range = range;

        let Ok(bits) = decoder_buffer.decode_u8() else {
            return Err(truncated("bit count"));
        };
        self.quantization_bits = bits as i32;

        if !VALID_QUANTIZATION_BITS.contains(&self.quantization_bits) {
            return Err(invalid_quantization_bits(self.quantization_bits));
        }
        if attribute.data_type() != DataType::Float32 {
            return Err(DracoError::invalid_parameter(format!(
                "Quantization requires Float32 source attribute, got {:?}",
                attribute.data_type()
            )));
        }

        Ok(())
    }

    fn get_transformed_data_type(&self, _attribute: &PointAttribute) -> DataType {
        DataType::Uint32
    }

    fn get_transformed_num_components(&self, attribute: &PointAttribute) -> i32 {
        attribute.num_components() as i32
    }
}

/// Rejects source values that cannot be quantized onto an explicit grid.
///
/// The computed path walks every entry while measuring bounds and rejects an
/// empty attribute, a non-float32 attribute, a truncated buffer, and any `NaN`
/// or infinite value. An explicit grid skips `compute_parameters`, so without
/// this check a `NaN` would pass straight into `Quantizer::quantize_float`,
/// where Rust's saturating float-to-integer cast turns it into `0` and silently
/// places the vertex at the grid's origin.
#[cfg(feature = "encoder")]
fn validate_quantizable_attribute(attribute: &PointAttribute, threads: usize) -> Status {
    let num_entries = attribute.size();
    if num_entries == 0 {
        return Err(DracoError::invalid_parameter(
            "Cannot quantize an empty attribute".to_string(),
        ));
    }
    if attribute.data_type() != DataType::Float32 {
        return Err(DracoError::invalid_parameter(format!(
            "Quantization needs a float32 attribute, got {:?}",
            attribute.data_type()
        )));
    }
    let num_components = attribute.num_components() as usize;
    let byte_stride = attribute.byte_stride() as usize;
    let data = attribute.buffer().data();

    let check_range = |start: usize, end: usize| -> Status {
        let Some(entry_width) = num_components.checked_mul(4) else {
            return Err(DracoError::general(
                "Attribute byte offset overflow".to_string(),
            ));
        };
        for i in start..end {
            let Some(offset) = i.checked_mul(byte_stride) else {
                return Err(DracoError::general(
                    "Attribute byte offset overflow".to_string(),
                ));
            };
            let Some(entry_end) = offset.checked_add(entry_width) else {
                return Err(DracoError::general(
                    "Attribute byte offset overflow".to_string(),
                ));
            };
            let Some(entry) = data.get(offset..entry_end) else {
                return Err(DracoError::general(
                    "Attribute source data is truncated relative to its value count".to_string(),
                ));
            };
            for raw in entry.as_chunks::<4>().0 {
                let val = f32::from_le_bytes(*raw);
                if val.is_nan() {
                    return Err(DracoError::invalid_parameter(
                        "Attribute value is NaN and cannot be quantized".to_string(),
                    ));
                }
                if val.is_infinite() {
                    return Err(DracoError::invalid_parameter(
                        "Attribute value is non-finite and cannot be quantized".to_string(),
                    ));
                }
            }
        }
        Ok(())
    };

    if threads > 1 && num_entries.saturating_mul(num_components) >= PASS_MIN_VALUES {
        let pieces = crate::parallel::map(num_entries.div_ceil(PIECE), threads, |piece| {
            let start = piece * PIECE;
            let end = (start + PIECE).min(num_entries);
            check_range(start, end)
        });
        for piece in pieces {
            piece?;
        }
        return Ok(());
    }

    check_range(0, num_entries)
}

/// The quantization transform one float attribute is encoded through, from the
/// encoder options.
///
/// An explicit grid -- `quantization_origin` and `quantization_range` both set
/// for the attribute, the keys `ExpertEncoder::SetAttributeExplicitQuantization`
/// writes -- is used as it stands, and values outside it are pulled back onto
/// it on the way through: a value below the origin would otherwise quantize
/// negative and ride the portable attribute's `u32` storage as its wrap-around,
/// and one past the top would push the kd-tree coder's bit length to
/// thirty-two. Neither is what a caller naming a grid asked to see. Parameters
/// computed from the data cover every value they were computed from, so the
/// computed path quantizes unclamped, as upstream does, and its bytes are
/// unchanged.
///
/// A grid whose origin does not have one component per attribute component, or
/// whose range is not a finite value above zero, or whose origin is not
/// finite, is refused rather than silently replaced by computed parameters:
/// the caller named the grid, so a fault in it is theirs to see. Source-value
/// refusals -- a non-float attribute, an empty one, a `NaN` or infinite
/// value -- apply on both paths.
///
/// `quantization_bits` below one is refused as well; every caller that reaches
/// here has already decided quantization applies to the attribute, which
/// upstream's own selection makes impossible without it.
#[cfg(feature = "encoder")]
pub(crate) fn init_quantization_transform(
    attribute: &PointAttribute,
    options: &crate::encoder_options::EncoderOptions,
    att_id: i32,
    threads: usize,
) -> Result<AttributeQuantizationTransform, DracoError> {
    let quantization_bits = options.get_attribute_int(att_id, "quantization_bits", -1);
    if quantization_bits < 1 {
        return Err(DracoError::invalid_parameter(format!(
            "Attribute {att_id} is float and needs quantization_bits, which is {quantization_bits}"
        )));
    }
    let origin = options.get_attribute_floats(att_id, "quantization_origin");
    let range = options.get_attribute_float_opt(att_id, "quantization_range");
    let mut transform = AttributeQuantizationTransform::new();
    transform.set_threads(threads);
    if let (Some(origin), Some(range)) = (origin, range) {
        if origin.len() != attribute.num_components() as usize {
            return Err(DracoError::invalid_parameter(format!(
                "Attribute {att_id} declares a quantization origin of {} components \
                 for {}-component values",
                origin.len(),
                attribute.num_components()
            )));
        }
        // The grid is what every value is scaled against: a zero or negative
        // range divides by nothing, and a non-finite one, like a non-finite
        // origin, would write NaN into the stream. `set_parameters` itself
        // takes what a stream carries -- a range of zero is one C++ wrote --
        // so this holds only the grid a caller named.
        if !range.is_finite() || range <= 0.0 {
            return Err(DracoError::invalid_parameter(format!(
                "Attribute {att_id} declares a quantization range of {range}, \
                 which must be a finite value above zero"
            )));
        }
        if let Some(component) = origin.iter().position(|value| !value.is_finite()) {
            return Err(DracoError::invalid_parameter(format!(
                "Attribute {att_id} declares a quantization origin whose \
                 component {component} is not finite"
            )));
        }
        validate_quantizable_attribute(attribute, threads)?;
        transform.set_parameters(quantization_bits, origin, range)?;
        transform.set_clamp_to_grid(true);
    } else {
        transform.compute_parameters(attribute, quantization_bits)?;
    }
    Ok(transform)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry_attribute::{GeometryAttributeType, PointAttribute};

    /// A three-component attribute quantized with parameters computed from a
    /// two-component one is refused, not indexed past the end of `min_values`.
    ///
    /// `compute_parameters` sizes `min_values` from whatever attribute it was
    /// given, and nothing ties that to the attribute later transformed. The
    /// fast path indexes `min_values[0]`, `[1]`, `[2]` literally, so this
    /// panicked with "the len is 2 but the index is 2" -- through
    /// `AttributeTransform::transform_attribute`, which is public. The inverse
    /// direction has always checked the same length.
    #[test]
    fn quantizing_with_parameters_from_a_narrower_attribute_is_refused() {
        let mut narrow = PointAttribute::new();
        narrow.init(
            GeometryAttributeType::Generic,
            2,
            DataType::Float32,
            false,
            4,
        );
        for i in 0..8 {
            narrow.buffer_mut().write(i * 4, &(i as f32).to_le_bytes());
        }
        let mut transform = AttributeQuantizationTransform::new();
        assert!(transform.compute_parameters(&narrow, 12).is_ok());
        assert_eq!(transform.min_values.len(), 2);

        let mut wide = PointAttribute::new();
        wide.init(
            GeometryAttributeType::Generic,
            3,
            DataType::Float32,
            false,
            4,
        );
        for i in 0..12 {
            wide.buffer_mut().write(i * 4, &(i as f32).to_le_bytes());
        }

        let mut target = PointAttribute::default();
        let err = transform
            .transform_attribute(&wide, EntryToPointIdMap::identity(0), &mut target)
            .expect_err("three components against two min_values must be refused");
        assert!(
            err.to_string().contains("cover 2 components"),
            "the error should name the mismatch, got: {err}"
        );
    }

    /// Two finite ends further apart than an f32 holds are refused: quantizing
    /// against the infinite range writes a stream that dequantizes to NaN.
    #[test]
    fn a_range_wider_than_f32_is_refused() {
        let mut attribute = PointAttribute::new();
        attribute.init(
            GeometryAttributeType::Position,
            1,
            DataType::Float32,
            false,
            2,
        );
        attribute.buffer_mut().write(0, &(-f32::MAX).to_le_bytes());
        attribute.buffer_mut().write(4, &f32::MAX.to_le_bytes());
        let err = AttributeQuantizationTransform::new()
            .compute_parameters(&attribute, 14)
            .expect_err("an infinite range must not be quantized against");
        assert!(
            err.to_string().contains("wider than f32"),
            "the error should say why, got: {err}"
        );
    }

    #[cfg(feature = "encoder")]
    /// A transform whose parameters were never computed refuses to write them.
    ///
    /// It used to write `-1 as u8`, that is `0xFF`, as the quantization-bits
    /// byte and report success -- a value no decoder accepts. The sibling
    /// octahedron transform has always gated this on `is_initialized`.
    #[test]
    fn encoding_parameters_from_an_uninitialized_transform_is_refused() {
        let transform = AttributeQuantizationTransform::new();
        let mut buffer = crate::encoder_buffer::EncoderBuffer::new();
        let err = transform
            .encode_parameters(&mut buffer)
            .expect_err("uninitialized parameters must not be written");
        assert!(
            err.to_string().contains("-1"),
            "the error should name the bit count it refused, got: {err}"
        );
        assert!(
            buffer.data().is_empty(),
            "nothing should reach the stream on refusal"
        );
    }

    /// A decode's target arrives empty and is built value by value; a target
    /// sized beforehand is written in place. Both give the same bytes, for one
    /// component and for several.
    #[cfg(feature = "decoder")]
    #[test]
    fn an_empty_target_dequantizes_to_what_a_sized_one_does() {
        for num_components in [1u8, 3] {
            let count = 1000usize;
            let mut source = PointAttribute::new();
            source.init(
                GeometryAttributeType::Generic,
                num_components,
                DataType::Uint32,
                false,
                count,
            );
            for i in 0..count * num_components as usize {
                let quantized = (i as u32).wrapping_mul(2_654_435_761) >> 20;
                source.buffer_mut().write(i * 4, &quantized.to_le_bytes());
            }
            let mins = [-3.5f32, 0.25, 7.0];
            let mut transform = AttributeQuantizationTransform::new();
            transform
                .set_parameters(12, &mins[..num_components as usize], 9.5)
                .unwrap();

            let mut built = PointAttribute::new();
            built
                .init_deferred(
                    GeometryAttributeType::Generic,
                    num_components,
                    DataType::Float32,
                    false,
                    count,
                )
                .unwrap();
            assert_eq!(built.buffer().data_size(), 0, "the target this is about");
            let mut sized = PointAttribute::new();
            sized.init(
                GeometryAttributeType::Generic,
                num_components,
                DataType::Float32,
                false,
                count,
            );
            transform
                .inverse_transform_attribute(&source, &mut built)
                .unwrap();
            transform
                .inverse_transform_attribute(&source, &mut sized)
                .unwrap();
            assert_eq!(
                built.buffer().data(),
                sized.buffer().data(),
                "{num_components} components"
            );
        }
    }

    #[test]
    fn inverse_quantization_rejects_truncated_source_buffer() {
        let mut source = PointAttribute::new();
        source.init(
            GeometryAttributeType::Position,
            3,
            DataType::Uint32,
            false,
            1,
        );
        source.buffer_mut().write(0, &1u32.to_le_bytes());
        source.buffer_mut().write(4, &2u32.to_le_bytes());
        source.buffer_mut().resize(8);

        let mut target = PointAttribute::new();
        target.init(
            GeometryAttributeType::Position,
            3,
            DataType::Float32,
            false,
            1,
        );

        let mut transform = AttributeQuantizationTransform::new();
        assert!(transform.set_parameters(10, &[0.0, 0.0, 0.0], 1.0).is_ok());
        let err = transform
            .inverse_transform_attribute(&source, &mut target)
            .expect_err("a source one component short must be refused");
        assert!(
            err.to_string().contains("truncated"),
            "the error should say the data is short, got: {err}"
        );
    }

    #[test]
    fn compute_parameters_rejects_truncated_value_buffer() {
        // `buffer_mut()` is public, so a loader can truncate the value buffer
        // without updating `size()`. `compute_parameters` used to slice the
        // buffer at `i * byte_stride` unchecked; it now reports a failure, as
        // the octahedron transform's counterpart already does.
        let mut attribute = PointAttribute::new();
        attribute.init(
            GeometryAttributeType::Position,
            3,
            DataType::Float32,
            false,
            4, // reports four values, so the loop below would index past 12 bytes
        );
        attribute.buffer_mut().resize(8); // one value short of two complete entries

        let mut transform = AttributeQuantizationTransform::new();
        let err = transform
            .compute_parameters(&attribute, 8)
            .expect_err("a buffer shorter than the value count must be refused");
        assert!(
            err.to_string().contains("truncated"),
            "the error should say the source is short, got: {err}"
        );
    }

    #[test]
    fn inverse_quantization_rejects_short_min_values() {
        let mut source = PointAttribute::new();
        source.init(
            GeometryAttributeType::Position,
            3,
            DataType::Uint32,
            false,
            1,
        );

        let mut target = PointAttribute::new();
        target.init(
            GeometryAttributeType::Position,
            3,
            DataType::Float32,
            false,
            1,
        );

        let mut transform = AttributeQuantizationTransform::new();
        assert!(transform.set_parameters(10, &[0.0, 0.0], 1.0).is_ok());
        let err = transform
            .inverse_transform_attribute(&source, &mut target)
            .expect_err("two min_values against three components must be refused");
        assert!(
            err.to_string().contains("cover 2 components"),
            "the error should name the mismatch, got: {err}"
        );
    }

    #[cfg(feature = "encoder")]
    /// The three refusals the trait used to report as one indistinguishable
    /// `false` now name themselves.
    ///
    /// This is the whole point of the conversion: "the source is truncated",
    /// "the parameters were never computed" and "the parameters are for a
    /// different component count" are separate faults with separate fixes, and
    /// a caller could not previously tell them apart.
    #[test]
    fn the_three_quantization_refusals_are_distinguishable() {
        let mut attribute = PointAttribute::new();
        attribute.init(
            GeometryAttributeType::Position,
            3,
            DataType::Float32,
            false,
            4,
        );
        attribute.buffer_mut().resize(8);
        let mut truncated = AttributeQuantizationTransform::new();
        let truncated = truncated.compute_parameters(&attribute, 8).unwrap_err();

        let uninitialized = AttributeQuantizationTransform::new()
            .encode_parameters(&mut crate::encoder_buffer::EncoderBuffer::new())
            .unwrap_err();

        let mut narrow = AttributeQuantizationTransform::new();
        narrow.set_parameters(10, &[0.0, 0.0], 1.0).unwrap();
        let mut wide = PointAttribute::new();
        wide.init(
            GeometryAttributeType::Position,
            3,
            DataType::Float32,
            false,
            1,
        );
        let mismatched = narrow
            .transform_attribute(
                &wide,
                EntryToPointIdMap::identity(0),
                &mut PointAttribute::default(),
            )
            .unwrap_err();

        let messages = [
            truncated.to_string(),
            uninitialized.to_string(),
            mismatched.to_string(),
        ];
        for (i, a) in messages.iter().enumerate() {
            for b in &messages[i + 1..] {
                assert_ne!(a, b, "distinct faults must report distinct messages");
            }
        }
    }

    /// Matches upstream's `IsQuantizationValid`: 30 is the ceiling, not 31.
    ///
    /// 31 used to pass this check, and both `compute_parameters` and the
    /// dequantizing half of a round trip would run to completion -- the
    /// stream it produced was simply one no decoder, including this crate's
    /// own, could read back, because a prediction residual that wide needs a
    /// bit width the tagged symbol scheme could not yet represent.
    #[test]
    fn quantization_bits_ceiling_is_30_not_31() {
        let mut attribute = PointAttribute::new();
        attribute.init(
            GeometryAttributeType::Position,
            3,
            DataType::Float32,
            false,
            2,
        );
        for (i, v) in [0.0f32, 0.0, 0.0, 1.0, 1.0, 1.0].iter().enumerate() {
            attribute.buffer_mut().write(i * 4, &v.to_le_bytes());
        }

        let mut at_ceiling = AttributeQuantizationTransform::new();
        assert!(
            at_ceiling.compute_parameters(&attribute, 30).is_ok(),
            "30 is upstream's own ceiling and must still be accepted"
        );

        let mut past_ceiling = AttributeQuantizationTransform::new();
        let err = past_ceiling
            .compute_parameters(&attribute, 31)
            .expect_err("31 must be refused, not silently accepted");
        assert!(
            err.to_string().contains("1..=30"),
            "the error should name the actual supported range, got: {err}"
        );
    }

    /// An explicitly set grid is refused when it cannot be quantized against:
    /// a range that is zero, negative or not finite, or an origin component
    /// that is not finite. Every one of those would write a stream the
    /// quantizer divides by zero or fills with NaN.
    #[cfg(feature = "encoder")]
    #[test]
    fn init_quantization_transform_refuses_a_grid_it_cannot_quantize_against() {
        let refused = |range: f32, origin: &[f32]| {
            let mut attribute = PointAttribute::new();
            attribute.init(
                GeometryAttributeType::Position,
                3,
                DataType::Float32,
                false,
                1,
            );
            let mut options = crate::encoder_options::EncoderOptions::new();
            options.set_attribute_int(0, "quantization_bits", 12);
            options.set_attribute_floats(0, "quantization_origin", origin);
            options.set_attribute_float(0, "quantization_range", range);
            init_quantization_transform(&attribute, &options, 0, 1)
                .err()
                .map(|error| error.to_string())
        };
        for range in [0.0f32, -1.0, f32::NAN, f32::INFINITY] {
            let error = refused(range, &[0.0, 0.0, 0.0])
                .expect("a range outside the grid's own terms must be refused");
            assert!(
                error.contains("range"),
                "the error should name the range, got: {error}"
            );
        }
        for (component, origin) in [
            (1usize, &[0.0f32, f32::NAN, 0.0][..]),
            (0, &[f32::INFINITY, 0.0, 0.0][..]),
        ] {
            let error =
                refused(1.0, origin).expect("a non-finite origin component must be refused");
            assert!(
                error.contains(&format!("component {component}")),
                "the error should name the component, got: {error}"
            );
        }
        // A finite grid over finite values is what every in-tree caller
        // passes, and still passes.
        let mut attribute = PointAttribute::new();
        attribute.init(
            GeometryAttributeType::Position,
            3,
            DataType::Float32,
            false,
            1,
        );
        let mut options = crate::encoder_options::EncoderOptions::new();
        options.set_attribute_int(0, "quantization_bits", 12);
        options.set_attribute_floats(0, "quantization_origin", &[0.0, 0.0, 0.0]);
        options.set_attribute_float(0, "quantization_range", 1.0);
        assert!(init_quantization_transform(&attribute, &options, 0, 1).is_ok());
    }

    /// What the stream carries, `set_parameters` takes: a range of zero is
    /// what C++ writes when every value of an attribute is the same, and its
    /// decoder collapses the attribute onto the origin for it. The kd-tree
    /// decoder passes through here with exactly such a stream, so refusing it
    /// would refuse a real file; the encoder's own grid is held to more, in
    /// `init_quantization_transform`.
    #[test]
    fn set_parameters_takes_what_the_stream_carries_including_a_zero_range() {
        let mut transform = AttributeQuantizationTransform::new();
        assert!(transform.set_parameters(12, &[1.0, 1.0, 1.0], 0.0).is_ok());
        // Everything quantizes to the grid's floor and dequantizes back to
        // the origin the stream named.
        assert_eq!(transform.round_trip_component(0, 1.0).unwrap(), 1.0);
        assert_eq!(transform.round_trip_component(2, 7.5).unwrap(), 1.0);
    }

    /// An explicitly set grid skips `compute_parameters`, so it must still
    /// reject non-finite values (`NaN`, `±Inf`), non-float32 data, and empty
    /// attributes rather than letting `NaN` saturate to `0` at the grid origin.
    #[cfg(feature = "encoder")]
    #[test]
    fn init_quantization_transform_refuses_non_finite_values_with_explicit_grid() {
        let mut options = crate::encoder_options::EncoderOptions::new();
        options.set_attribute_explicit_quantization(0, 12, 3, &[0.0, 0.0, 0.0], 1.0);

        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let mut attribute = PointAttribute::new();
            attribute.init(
                GeometryAttributeType::Position,
                3,
                DataType::Float32,
                false,
                2,
            );
            for (i, value) in [0.1f32, 0.2, 0.3, 0.4, bad, 0.6].iter().enumerate() {
                attribute.buffer_mut().write(i * 4, &value.to_le_bytes());
            }
            let err = init_quantization_transform(&attribute, &options, 0, 1)
                .err()
                .expect("non-finite source value must be refused even with an explicit grid");
            assert!(
                err.to_string().contains("cannot be quantized"),
                "expected quantization refusal for {bad}, got: {err}"
            );
        }

        let mut empty = PointAttribute::new();
        empty.init(
            GeometryAttributeType::Position,
            3,
            DataType::Float32,
            false,
            0,
        );
        assert!(init_quantization_transform(&empty, &options, 0, 1).is_err());

        let mut f64_attr = PointAttribute::new();
        f64_attr.init(
            GeometryAttributeType::Position,
            3,
            DataType::Float64,
            false,
            1,
        );
        assert!(init_quantization_transform(&f64_attr, &options, 0, 1).is_err());
    }

    /// A value outside an explicitly named grid is pulled back onto it rather
    /// than quantized past its ends: below the origin it would ride the
    /// portable attribute's `u32` storage as its wrap-around, and past the top
    /// it would push a kd-tree coder's bit length to thirty-two.
    #[cfg(feature = "encoder")]
    #[test]
    fn values_outside_an_explicit_grid_are_pulled_back_onto_it() {
        let mut attribute = PointAttribute::new();
        attribute.init(
            GeometryAttributeType::Position,
            1,
            DataType::Float32,
            false,
            3,
        );
        // -1.0 and 3.0 sit outside [1.0, 2.0]; the middle one is inside it.
        for (i, value) in [-1.0f32, 1.5, 3.0].iter().enumerate() {
            attribute.buffer_mut().write(i * 4, &value.to_le_bytes());
        }
        let mut transform = AttributeQuantizationTransform::new();
        transform.set_parameters(8, &[1.0], 1.0).unwrap();
        transform.set_clamp_to_grid(true);

        let mut target = PointAttribute::default();
        transform
            .transform_attribute(&attribute, EntryToPointIdMap::identity(3), &mut target)
            .unwrap();

        // Round trip what the portable attribute carries: the outside values
        // come back at the grid's edges, the inside one where it started.
        let mut dequantized = PointAttribute::new();
        dequantized.init(
            GeometryAttributeType::Position,
            1,
            DataType::Float32,
            false,
            3,
        );
        transform
            .inverse_transform_attribute(&target, &mut dequantized)
            .unwrap();
        let data = dequantized.buffer().data();
        let round = |i: usize| f32::from_le_bytes(data[i * 4..i * 4 + 4].try_into().unwrap());
        // Eight bits over a range of one is a step of 1/255; the clamped ends
        // land exactly on it, the inside value wherever the grid puts it.
        let step = 1.0f32 / 255.0;
        let on_grid = |value: f32, expected: f32| {
            let distance = (value - expected).abs();
            assert!(
                distance < step / 2.0,
                "{value} is not where {expected} sits on the grid"
            );
        };
        on_grid(round(0), 1.0);
        on_grid(round(1), 1.5);
        on_grid(round(2), 2.0);

        // And the bounds the grid reports go through the same clamp, so a
        // caller reading them sees what the decoder will produce.
        on_grid(transform.round_trip_component(0, -1.0).unwrap(), 1.0);
        on_grid(transform.round_trip_component(0, 3.0).unwrap(), 2.0);
    }

    #[cfg(feature = "point_cloud_decode")]
    #[test]
    fn inverse_transform_strided_u32_matches_inverse_transform_attribute() {
        let mut transform = AttributeQuantizationTransform::new();
        transform
            .set_parameters(10, &[-2.5, 0.25, 100.0], 12.75)
            .unwrap();

        let entries: [[u32; 3]; 4] = [
            [0, 511, 1023],
            [17, 256, 888],
            [1023, 0, 42],
            [333, 777, 128],
        ];

        // Reference via PointAttribute::inverse_transform_attribute.
        let mut portable = PointAttribute::new();
        portable.init(
            GeometryAttributeType::Position,
            3,
            DataType::Uint32,
            false,
            entries.len(),
        );
        for (i, entry) in entries.iter().enumerate() {
            for (c, &q) in entry.iter().enumerate() {
                portable
                    .buffer_mut()
                    .write((i * 3 + c) * 4, &q.to_le_bytes());
            }
        }
        let mut expected = PointAttribute::new();
        expected.init(
            GeometryAttributeType::Position,
            3,
            DataType::Float32,
            false,
            entries.len(),
        );
        transform
            .inverse_transform_attribute(&portable, &mut expected)
            .unwrap();

        // 1. Tight dim=3 offset=0 into deferred (empty) target buffer.
        let tight_decoded: Vec<u32> = entries.iter().flatten().copied().collect();
        let mut tight_deferred = PointAttribute::new();
        tight_deferred
            .init_deferred(
                GeometryAttributeType::Position,
                3,
                DataType::Float32,
                false,
                entries.len(),
            )
            .unwrap();
        transform
            .inverse_transform_strided_u32(&tight_decoded, entries.len(), 3, 0, &mut tight_deferred)
            .unwrap();
        assert_eq!(tight_deferred.buffer().data(), expected.buffer().data());

        // 2. Strided dim=5 offset=2 into pre-sized target buffer.
        let mut strided_decoded = Vec::with_capacity(entries.len() * 5);
        for entry in &entries {
            strided_decoded.extend_from_slice(&[99, 77]);
            strided_decoded.extend_from_slice(entry);
        }
        let mut strided_presized = PointAttribute::new();
        strided_presized.init(
            GeometryAttributeType::Position,
            3,
            DataType::Float32,
            false,
            entries.len(),
        );
        transform
            .inverse_transform_strided_u32(
                &strided_decoded,
                entries.len(),
                5,
                2,
                &mut strided_presized,
            )
            .unwrap();
        assert_eq!(strided_presized.buffer().data(), expected.buffer().data());

        // 3. Strided dim=5 offset=2 into deferred (empty) target buffer.
        let mut strided_deferred = PointAttribute::new();
        strided_deferred
            .init_deferred(
                GeometryAttributeType::Position,
                3,
                DataType::Float32,
                false,
                entries.len(),
            )
            .unwrap();
        transform
            .inverse_transform_strided_u32(
                &strided_decoded,
                entries.len(),
                5,
                2,
                &mut strided_deferred,
            )
            .unwrap();
        assert_eq!(strided_deferred.buffer().data(), expected.buffer().data());

        // 4. Error cases: offset out of range and truncated decoded slice.
        let mut err_target = PointAttribute::new();
        err_target
            .init_deferred(
                GeometryAttributeType::Position,
                3,
                DataType::Float32,
                false,
                entries.len(),
            )
            .unwrap();
        assert!(transform
            .inverse_transform_strided_u32(&strided_decoded, entries.len(), 5, 3, &mut err_target)
            .is_err());
        assert!(transform
            .inverse_transform_strided_u32(
                &tight_decoded[..tight_decoded.len() - 1],
                entries.len(),
                3,
                0,
                &mut err_target,
            )
            .is_err());
    }

    #[cfg(feature = "encoder")]
    #[test]
    fn transform_strided_u32_matches_transform_attribute() {
        let mut src = PointAttribute::new();
        src.init(
            GeometryAttributeType::Position,
            3,
            DataType::Float32,
            false,
            4,
        );
        let samples: [[f32; 3]; 4] = [
            [-1.5, 0.25, 10.0],
            [0.0, 0.5, 12.5],
            [2.0, -0.5, 15.0],
            [3.25, 1.0, 11.25],
        ];
        for (i, entry) in samples.iter().enumerate() {
            for (c, &v) in entry.iter().enumerate() {
                src.buffer_mut().write((i * 3 + c) * 4, &v.to_le_bytes());
            }
        }

        let mut transform = AttributeQuantizationTransform::new();
        transform.compute_parameters(&src, 11).unwrap();

        let mut expected = PointAttribute::default();
        transform
            .transform_attribute(&src, EntryToPointIdMap::identity(4), &mut expected)
            .unwrap();
        let expected_u32: Vec<u32> = expected
            .buffer()
            .data()
            .as_chunks::<4>()
            .0
            .iter()
            .map(|&c| u32::from_le_bytes(c))
            .collect();

        // 1. Tight dim=3 offset=0.
        let mut tight = vec![0u32; 4 * 3];
        transform
            .transform_strided_u32(&src, 4, 3, 0, &mut tight)
            .unwrap();
        assert_eq!(tight, expected_u32);

        // 1b. Identity-mapped 1-, 2-, and 4-component Float32 attributes (both
        // tight and strided), exercising the generic non-XYZ identity branch.
        for num_components in [1usize, 2, 4] {
            let mut comp_src = PointAttribute::new();
            comp_src.init(
                GeometryAttributeType::Generic,
                num_components as u8,
                DataType::Float32,
                false,
                4,
            );
            for p in 0..4 {
                for c in 0..num_components {
                    let v = (p as f32) * 1.75 - (c as f32) * 0.625;
                    comp_src
                        .buffer_mut()
                        .write((p * num_components + c) * 4, &v.to_le_bytes());
                }
            }
            let mut comp_xform = AttributeQuantizationTransform::new();
            comp_xform.compute_parameters(&comp_src, 11).unwrap();

            let mut comp_expected = PointAttribute::default();
            comp_xform
                .transform_attribute(
                    &comp_src,
                    EntryToPointIdMap::identity(4),
                    &mut comp_expected,
                )
                .unwrap();
            let comp_expected_u32: Vec<u32> = comp_expected
                .buffer()
                .data()
                .as_chunks::<4>()
                .0
                .iter()
                .map(|&b| u32::from_le_bytes(b))
                .collect();

            let total_dim = num_components + 2;
            let offset = 1;
            let mut comp_out = vec![0xA5A5u32; 4 * total_dim];
            comp_xform
                .transform_strided_u32(&comp_src, 4, total_dim, offset, &mut comp_out)
                .unwrap();
            for p in 0..4 {
                assert_eq!(
                    &comp_out[p * total_dim + offset..p * total_dim + offset + num_components],
                    &comp_expected_u32[p * num_components..(p + 1) * num_components],
                    "num_components={num_components} point={p}"
                );
                assert_eq!(comp_out[p * total_dim], 0xA5A5);
                assert_eq!(comp_out[p * total_dim + offset + num_components], 0xA5A5);
            }
        }

        // 2. Strided dim=5 offset=2 with non-identity point map.
        let mut mapped = PointAttribute::new();
        mapped.init(
            GeometryAttributeType::Position,
            3,
            DataType::Float32,
            false,
            4,
        );
        for (i, entry) in samples.iter().enumerate() {
            for (c, &v) in entry.iter().enumerate() {
                mapped.buffer_mut().write((i * 3 + c) * 4, &v.to_le_bytes());
            }
        }
        mapped.set_explicit_mapping_from(&[
            crate::geometry_indices::AttributeValueIndex(3),
            crate::geometry_indices::AttributeValueIndex(1),
            crate::geometry_indices::AttributeValueIndex(0),
            crate::geometry_indices::AttributeValueIndex(2),
        ]);
        let mut expected_mapped = PointAttribute::default();
        let ids: Vec<PointIndex> = (0..4).map(PointIndex).collect();
        transform
            .transform_attribute(
                &mapped,
                EntryToPointIdMap::from_point_indices(&ids),
                &mut expected_mapped,
            )
            .unwrap();
        let expected_mapped_u32: Vec<u32> = expected_mapped
            .buffer()
            .data()
            .as_chunks::<4>()
            .0
            .iter()
            .map(|&c| u32::from_le_bytes(c))
            .collect();

        let reversed_ids = [PointIndex(2), PointIndex(1), PointIndex(3), PointIndex(0)];
        transform
            .transform_attribute(
                &mapped,
                EntryToPointIdMap::from_point_indices(&reversed_ids),
                &mut expected_mapped,
            )
            .unwrap();
        let mut ordered = vec![0i32; 12];
        transform
            .transform_ordered_i32(&mapped, &reversed_ids, &mut ordered)
            .unwrap();
        assert_eq!(
            ordered,
            expected_mapped
                .buffer()
                .data()
                .as_chunks::<4>()
                .0
                .iter()
                .map(|&bytes| i32::from_le_bytes(bytes))
                .collect::<Vec<_>>(),
        );

        let mut strided = vec![77u32; 4 * 5];
        transform
            .transform_strided_u32(&mapped, 4, 5, 2, &mut strided)
            .unwrap();
        for i in 0..4 {
            assert_eq!(
                &strided[i * 5 + 2..i * 5 + 5],
                &expected_mapped_u32[i * 3..i * 3 + 3]
            );
            assert_eq!(&strided[i * 5..i * 5 + 2], &[77, 77]);
        }

        // 3. Explicit grid clamping (`clamp_to_grid`).
        let mut clamped_src = PointAttribute::new();
        clamped_src.init(
            GeometryAttributeType::Position,
            3,
            DataType::Float32,
            false,
            2,
        );
        for (i, &val) in [-0.5f32, 0.5, 1.5, 0.0, 1.0, 2.0].iter().enumerate() {
            clamped_src.buffer_mut().write(i * 4, &val.to_le_bytes());
        }
        let mut clamped_transform = AttributeQuantizationTransform::new();
        clamped_transform
            .set_parameters(8, &[0.0, 0.0, 0.0], 1.0)
            .unwrap();
        clamped_transform.set_clamp_to_grid(true);
        let mut expected_clamped = PointAttribute::default();
        clamped_transform
            .transform_attribute(
                &clamped_src,
                EntryToPointIdMap::identity(2),
                &mut expected_clamped,
            )
            .unwrap();
        let expected_clamped_u32: Vec<u32> = expected_clamped
            .buffer()
            .data()
            .as_chunks::<4>()
            .0
            .iter()
            .map(|&c| u32::from_le_bytes(c))
            .collect();
        let mut actual_clamped = vec![0u32; 2 * 3];
        clamped_transform
            .transform_strided_u32(&clamped_src, 2, 3, 0, &mut actual_clamped)
            .unwrap();
        assert_eq!(actual_clamped, expected_clamped_u32);

        // 4. Zero-component / zero-point guard and error cases: offset past dimensionality,
        // truncated destination, and truncated source buffer.
        let mut zero_comp = PointAttribute::new();
        zero_comp.init(
            GeometryAttributeType::Position,
            0,
            DataType::Float32,
            false,
            2,
        );
        let mut empty_dst: Vec<u32> = Vec::new();
        assert!(transform
            .transform_strided_u32(&zero_comp, 2, 0, 0, &mut empty_dst)
            .is_ok());
        assert!(transform
            .transform_strided_u32(&src, 0, 3, 0, &mut empty_dst)
            .is_ok());

        assert!(transform
            .transform_strided_u32(&src, 4, 5, 3, &mut strided)
            .is_err());
        let mut short_dst = vec![0u32; 4 * 3 - 1];
        assert!(transform
            .transform_strided_u32(&src, 4, 3, 0, &mut short_dst)
            .is_err());
        let mut truncated_src = src.clone();
        truncated_src.buffer_mut().resize(20);
        assert!(transform
            .transform_strided_u32(&truncated_src, 4, 3, 0, &mut tight)
            .is_err());
    }
}
