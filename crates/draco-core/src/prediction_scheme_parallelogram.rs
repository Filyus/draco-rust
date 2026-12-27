//! Single-parallelogram mesh predictor.
//!
//! Predicts a vertex value with the parallelogram rule over one adjacent
//! triangle (`v ≈ next + prev - opposite`), found through the corner table. A
//! strong predictor for smooth surfaces and the building block of the multi-
//! and constrained-multi-parallelogram schemes. Port of Draco's
//! `prediction_scheme_parallelogram_*`.

use crate::corner_table::CornerTable;
use crate::geometry_attribute::{GeometryAttributeType, PointAttribute};
#[cfg(feature = "decoder")]
use crate::geometry_indices::VertexIndex;
use crate::geometry_indices::{CornerIndex, INVALID_CORNER_INDEX};
use crate::mesh_prediction_scheme_data::MeshPredictionSchemeData;
use crate::portable_attribute::PredictionParent;
use crate::prediction_scheme::{
    PredictionScheme, PredictionSchemeMethod, PredictionSchemeTransformType,
};
use std::marker::PhantomData;

#[cfg(feature = "decoder")]
use crate::prediction_scheme::{PredictionSchemeDecoder, PredictionSchemeDecodingTransform};

#[cfg(feature = "encoder")]
use crate::prediction_scheme::{PredictionSchemeEncoder, PredictionSchemeEncodingTransform};
use crate::status::{DracoError, Status};

pub trait ParallelogramDataType: Copy + Default + 'static {
    fn compute_parallelogram_prediction(next: Self, prev: Self, opp: Self) -> Self;
    /// Perform addition as unsigned (matching C++ AddAsUnsigned).
    /// This avoids signed overflow by treating the values as unsigned during addition.
    fn add_as_unsigned(a: Self, b: Self) -> Self;
}

impl ParallelogramDataType for i32 {
    fn compute_parallelogram_prediction(next: Self, prev: Self, opp: Self) -> Self {
        // Wrapping i32 rather than exact i64 truncated back: the two agree bit
        // for bit, since truncating to 32 bits is reduction modulo 2^32 and
        // that is what the wrapping operators compute. The i64 form put a pair
        // of sign extensions and a truncation around every component of every
        // prediction; this is the arithmetic upstream performs.
        next.wrapping_add(prev).wrapping_sub(opp)
    }

    fn add_as_unsigned(a: Self, b: Self) -> Self {
        // C++ AddAsUnsigned: cast to unsigned, add, cast back to signed
        // In Rust, this is equivalent to wrapping_add
        (a as u32).wrapping_add(b as u32) as i32
    }
}

// Geometric parallelogram prediction requires 8 parameters: attribute data arrays,
// vertex/corner mappings, face indices, and transform context. This is a mathematical
// computation that genuinely needs all these inputs; grouping them would add indirection.
// Helper function
#[allow(clippy::too_many_arguments)]
pub(crate) fn compute_parallelogram_prediction<DataType: ParallelogramDataType>(
    data_entry_id: i32,
    ci: CornerIndex,
    table: &CornerTable,
    vertex_to_data_map: &[i32],
    in_data: &[DataType],
    num_components: usize,
    out_prediction: &mut [DataType],
) -> bool {
    let oci = table.opposite(ci);
    if oci == INVALID_CORNER_INDEX {
        return false;
    }

    // Get entries from the OPPOSITE corner (oci), not the current corner (ci).
    // The opposite corner (oci) is the tip of the neighbor face.
    // The shared vertices are next(oci) and prev(oci).
    // The opposite vertex is vertex(oci).
    //
    // Fetching all three from oci's face in one bounds-checked slice measured
    // 1.4% *slower* on the Bunny decode than these three accessor calls: the
    // per-call sentinel branches predict perfectly, while the triple returns
    // through memory and adds a rotation the accessors do not pay.
    let vert_opp_idx = table.vertex(oci).0 as usize;
    let vert_next_idx = table.vertex_after(oci).0 as usize;
    let vert_prev_idx = table.vertex_before(oci).0 as usize;

    if vert_opp_idx >= vertex_to_data_map.len()
        || vert_next_idx >= vertex_to_data_map.len()
        || vert_prev_idx >= vertex_to_data_map.len()
    {
        return false;
    }

    let vert_opp = vertex_to_data_map[vert_opp_idx];
    let vert_next = vertex_to_data_map[vert_next_idx];
    let vert_prev = vertex_to_data_map[vert_prev_idx];

    // Ensure all three neighbors have been processed already.
    if vert_opp >= 0
        && vert_next >= 0
        && vert_prev >= 0
        && vert_opp < data_entry_id
        && vert_next < data_entry_id
        && vert_prev < data_entry_id
    {
        let v_opp_off = (vert_opp as usize) * num_components;
        let v_next_off = (vert_next as usize) * num_components;
        let v_prev_off = (vert_prev as usize) * num_components;

        // Slice each neighbour region to exactly num_components so the inner
        // loop is bounds-check-free: the guard above (vert_* < data_entry_id)
        // proves v_*_off + num_components <= data_entry_id * num_components is
        // within in_data, and zipping equal-length slices indexes via iterators
        // rather than `[c]`. Parallelogram: Prediction = (Next + Prev) - Opp.
        let v_opp = &in_data[v_opp_off..v_opp_off + num_components];
        let v_next = &in_data[v_next_off..v_next_off + num_components];
        let v_prev = &in_data[v_prev_off..v_prev_off + num_components];
        for (((o, &n), &pr), &op) in out_prediction.iter_mut().zip(v_next).zip(v_prev).zip(v_opp) {
            *o = DataType::compute_parallelogram_prediction(n, pr, op);
        }

        #[cfg(feature = "debug_logs")]
        if crate::debug_env_enabled("DRACO_VERBOSE") {
            debug_log!(
                "Parallelogram pred p={} c={} (o={}): entries({}, {}, {})",
                data_entry_id,
                ci.0,
                oci.0,
                vert_opp,
                vert_next,
                vert_prev
            );
        }
        return true;
    }
    false
}

#[cfg(feature = "encoder")]
pub struct PredictionSchemeParallelogramEncodingTransform<DataType, CorrType> {
    _marker: PhantomData<(DataType, CorrType)>,
}

#[cfg(feature = "encoder")]
impl<DataType, CorrType> Default
    for PredictionSchemeParallelogramEncodingTransform<DataType, CorrType>
{
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(feature = "encoder")]
impl<DataType, CorrType> PredictionSchemeParallelogramEncodingTransform<DataType, CorrType> {
    pub fn new() -> Self {
        Self {
            _marker: PhantomData,
        }
    }
}

#[cfg(feature = "encoder")]
impl<DataType, CorrType> PredictionSchemeEncodingTransform<DataType, CorrType>
    for PredictionSchemeParallelogramEncodingTransform<DataType, CorrType>
where
    DataType: ParallelogramDataType + Into<i64>,
    CorrType: Copy + Default + From<DataType> + std::ops::Sub<Output = CorrType> + From<i32>,
    i64: From<DataType>,
    i32: From<CorrType>,
{
    fn get_type(&self) -> PredictionSchemeTransformType {
        PredictionSchemeTransformType::Parallelogram
    }

    fn init(&mut self, _orig_data: &[DataType], _size: usize, _num_components: usize) {
        // No init needed
    }

    fn compute_correction(
        &self,
        original_vals: &[DataType],
        predicted_vals: &[DataType],
        out_corr_vals: &mut [CorrType],
    ) {
        for i in 0..original_vals.len() {
            // Simple difference for now, assuming CorrType can handle it
            // In C++, this uses IntType for corrections.
            // We need to be careful about types.
            // For now, assume DataType=i32, CorrType=i32
            let o: i64 = original_vals[i].into();
            let p: i64 = predicted_vals[i].into();
            let diff = (o - p) as i32;
            out_corr_vals[i] = diff.into();
        }
    }

    fn encode_transform_data(&mut self, _buffer: &mut Vec<u8>) -> Status {
        Ok(())
    }
}

#[cfg(feature = "decoder")]
pub struct PredictionSchemeParallelogramDecodingTransform<DataType, CorrType> {
    _marker: PhantomData<(DataType, CorrType)>,
}

#[cfg(feature = "decoder")]
impl<DataType, CorrType> Default
    for PredictionSchemeParallelogramDecodingTransform<DataType, CorrType>
{
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(feature = "decoder")]
impl<DataType, CorrType> PredictionSchemeParallelogramDecodingTransform<DataType, CorrType> {
    pub fn new() -> Self {
        Self {
            _marker: PhantomData,
        }
    }
}

#[cfg(feature = "decoder")]
impl<DataType, CorrType> PredictionSchemeDecodingTransform<DataType>
    for PredictionSchemeParallelogramDecodingTransform<DataType, CorrType>
where
    DataType: ParallelogramDataType + From<i32> + Into<i64>,
{
    fn get_type(&self) -> PredictionSchemeTransformType {
        PredictionSchemeTransformType::Parallelogram
    }

    fn init(&mut self, _num_components: usize) -> Status {
        Ok(())
    }

    fn compute_original_value(&self, predicted_vals: &[DataType], data: &mut [DataType]) {
        for i in 0..predicted_vals.len() {
            let p: i64 = predicted_vals[i].into();
            let c: i64 = data[i].into();
            data[i] = ((p + c) as i32).into();
        }
    }

    fn decode_transform_data(
        &mut self,
        _buffer: &mut crate::decoder_buffer::DecoderBuffer,
    ) -> Status {
        Ok(())
    }
}

#[cfg(feature = "encoder")]
pub struct MeshPredictionSchemeParallelogramEncoder<'a, DataType, CorrType, Transform> {
    #[allow(dead_code)]
    attribute: &'a PointAttribute,
    transform: Transform,
    mesh_data: MeshPredictionSchemeData<'a>,
    _marker: PhantomData<(DataType, CorrType)>,
}

#[cfg(feature = "encoder")]
impl<'a, DataType, CorrType, Transform>
    MeshPredictionSchemeParallelogramEncoder<'a, DataType, CorrType, Transform>
{
    pub fn new(
        attribute: &'a PointAttribute,
        transform: Transform,
        mesh_data: MeshPredictionSchemeData<'a>,
    ) -> Self {
        Self {
            attribute,
            transform,
            mesh_data,
            _marker: PhantomData,
        }
    }
}

#[cfg(feature = "encoder")]
impl<'a, DataType, CorrType, Transform> PredictionScheme<'a>
    for MeshPredictionSchemeParallelogramEncoder<'a, DataType, CorrType, Transform>
where
    Transform: PredictionSchemeEncodingTransform<DataType, CorrType>,
{
    fn get_prediction_method(&self) -> PredictionSchemeMethod {
        PredictionSchemeMethod::MeshPredictionParallelogram
    }

    fn get_transform_type(&self) -> PredictionSchemeTransformType {
        self.transform.get_type()
    }

    fn is_initialized(&self) -> bool {
        self.mesh_data.corner_table().is_some()
    }

    fn get_num_parent_attributes(&self) -> i32 {
        0
    }

    fn get_parent_attribute_type(&self, _i: i32) -> GeometryAttributeType {
        GeometryAttributeType::Invalid
    }

    fn set_parent_attribute(&mut self, _parent: PredictionParent<'a>) -> Status {
        Err(DracoError::invalid_parameter(
            "The parallelogram prediction scheme takes no parent attribute".to_string(),
        ))
    }
}

#[cfg(feature = "encoder")]
impl<'a, DataType, CorrType, Transform> PredictionSchemeEncoder<'a, DataType, CorrType>
    for MeshPredictionSchemeParallelogramEncoder<'a, DataType, CorrType, Transform>
where
    DataType: ParallelogramDataType + std::fmt::Debug,
    CorrType: Copy + Default + std::fmt::Debug,
    Transform: PredictionSchemeEncodingTransform<DataType, CorrType>,
{
    fn compute_correction_values(
        &mut self,
        in_data: &[DataType],
        out_corr: &mut [CorrType],
        size: usize,
        num_components: usize,
        _entry_to_point_id_map: Option<crate::prediction_scheme::EntryToPointIdMap<'_>>,
    ) -> Status {
        self.transform.init(in_data, size, num_components);

        // An attribute with no values has no entry 0, and the tail of this
        // function encodes entry 0 unconditionally. Every prediction scheme
        // that special-cases the first entry needs this guard; the sibling
        // schemes carry the same one.
        if num_components == 0 || !size.is_multiple_of(num_components) {
            return Err(DracoError::invalid_parameter(format!(
                "{size} values do not divide into {num_components} components"
            )));
        }
        if size == 0 {
            return Ok(());
        }

        let table = self.mesh_data.corner_table().unwrap();
        let vertex_to_data_map = self.mesh_data.vertex_to_data_map().unwrap();
        let data_to_corner_map = self.mesh_data.data_to_corner_map().unwrap();

        let num_entries = size / num_components;
        let mut pred_vals = vec![DataType::default(); num_components];

        // Process from the end (highest data_id) down to 1.
        // Index 0 is handled separately at the end.
        for p in (1..num_entries).rev() {
            let corner_id = CornerIndex(data_to_corner_map[p]);
            let dst_offset = p * num_components;

            let is_parallelogram = compute_parallelogram_prediction(
                p as i32,
                corner_id,
                table,
                vertex_to_data_map,
                in_data,
                num_components,
                &mut pred_vals,
            );

            if !is_parallelogram {
                // Delta coding: use previous entry as prediction
                let src_offset = (p - 1) * num_components;
                let original = &in_data[dst_offset..dst_offset + num_components];
                let predicted = &in_data[src_offset..src_offset + num_components];
                let corr = &mut out_corr[dst_offset..dst_offset + num_components];
                self.transform.compute_correction(original, predicted, corr);
            } else {
                let original = &in_data[dst_offset..dst_offset + num_components];
                let corr = &mut out_corr[dst_offset..dst_offset + num_components];
                self.transform
                    .compute_correction(original, &pred_vals, corr);
            }
        }

        // First element: no prediction (use zero as prediction)
        for i in 0..num_components {
            pred_vals[i] = DataType::default();
        }
        let original = &in_data[0..num_components];
        let corr = &mut out_corr[0..num_components];
        self.transform
            .compute_correction(original, &pred_vals, corr);

        Ok(())
    }

    fn encode_prediction_data(&mut self, buffer: &mut Vec<u8>) -> Status {
        self.transform.encode_transform_data(buffer)
    }
}

#[cfg(feature = "decoder")]
pub struct MeshPredictionSchemeParallelogramDecoder<'a, DataType, Transform> {
    #[allow(dead_code)]
    attribute: &'a PointAttribute,
    transform: Transform,
    mesh_data: MeshPredictionSchemeData<'a>,
    _marker: PhantomData<DataType>,
}

#[cfg(feature = "decoder")]
impl<'a, DataType, Transform> MeshPredictionSchemeParallelogramDecoder<'a, DataType, Transform> {
    pub fn new(
        attribute: &'a PointAttribute,
        transform: Transform,
        mesh_data: MeshPredictionSchemeData<'a>,
    ) -> Self {
        Self {
            attribute,
            transform,
            mesh_data,
            _marker: PhantomData,
        }
    }
}

#[cfg(feature = "decoder")]
impl<'a, DataType, Transform> PredictionScheme<'a>
    for MeshPredictionSchemeParallelogramDecoder<'a, DataType, Transform>
where
    Transform: PredictionSchemeDecodingTransform<DataType>,
{
    fn get_prediction_method(&self) -> PredictionSchemeMethod {
        PredictionSchemeMethod::MeshPredictionParallelogram
    }

    fn get_transform_type(&self) -> PredictionSchemeTransformType {
        self.transform.get_type()
    }

    fn is_initialized(&self) -> bool {
        self.mesh_data.corner_table().is_some()
    }

    fn get_num_parent_attributes(&self) -> i32 {
        0
    }

    fn get_parent_attribute_type(&self, _i: i32) -> GeometryAttributeType {
        GeometryAttributeType::Invalid
    }

    fn set_parent_attribute(&mut self, _parent: PredictionParent<'a>) -> Status {
        Err(DracoError::invalid_parameter(
            "The parallelogram prediction scheme takes no parent attribute".to_string(),
        ))
    }
}

/// [`PredictionSchemeDecoder::compute_original_values`] for entries of a known
/// width.
///
/// An entry's prediction usually reads the entry restored just before it, so
/// the values form one dependent chain. With the width fixed they stay in
/// registers from the neighbours to the store; with it at run time the
/// prediction goes through a buffer on the way, a store and a load more for
/// every link of the chain.
#[cfg(feature = "decoder")]
fn restore_entries<const N: usize, DataType, Transform>(
    transform: &Transform,
    table: &CornerTable,
    vertex_to_data_map: &[i32],
    data_to_corner_map: &[u32],
    data: &mut [DataType],
) where
    DataType: ParallelogramDataType,
    Transform: PredictionSchemeDecodingTransform<DataType>,
{
    let (entries, _) = data.as_chunks_mut::<N>();
    // The first entry has nothing before it, and is predicted as zero.
    let mut previous = [DataType::default(); N];
    for (p, &corner) in data_to_corner_map.iter().enumerate() {
        let Some((current, decoded)) = entries.get_mut(..=p).and_then(|e| e.split_last_mut())
        else {
            return;
        };
        let predicted = parallelogram_of(CornerIndex(corner), table, vertex_to_data_map, decoded)
            .unwrap_or(previous);
        transform.compute_original_value(&predicted, current);
        previous = *current;
    }
}

/// The parallelogram prediction at `corner` from the entries in `decoded`, or
/// `None` where one of the three neighbours is missing or not restored yet.
#[cfg(feature = "decoder")]
#[inline(always)]
fn parallelogram_of<const N: usize, DataType: ParallelogramDataType>(
    corner: CornerIndex,
    table: &CornerTable,
    vertex_to_data_map: &[i32],
    decoded: &[[DataType; N]],
) -> Option<[DataType; N]> {
    let opposite = table.opposite(corner);
    if opposite == INVALID_CORNER_INDEX {
        return None;
    }
    // A vertex without an entry maps to a negative id, which as `u32` is past
    // the end of any slice of entries, so one lookup answers both questions.
    let entry = |vertex: VertexIndex| {
        let id = *vertex_to_data_map.get(vertex.0 as usize)?;
        decoded.get(id as u32 as usize)
    };
    let tip = entry(table.vertex(opposite))?;
    let next = entry(table.vertex_after(opposite))?;
    let prev = entry(table.vertex_before(opposite))?;
    Some(std::array::from_fn(|c| {
        DataType::compute_parallelogram_prediction(next[c], prev[c], tip[c])
    }))
}

#[cfg(feature = "decoder")]
impl<'a, DataType, Transform> PredictionSchemeDecoder<'a, DataType>
    for MeshPredictionSchemeParallelogramDecoder<'a, DataType, Transform>
where
    DataType: ParallelogramDataType + std::fmt::Debug,
    Transform: PredictionSchemeDecodingTransform<DataType>,
{
    fn compute_original_values(
        &mut self,
        data: &mut [DataType],
        _size: usize,
        num_components: usize,
        _entry_to_point_id_map: Option<crate::prediction_scheme::EntryToPointIdMap<'_>>,
    ) -> Status {
        self.transform.init(num_components)?;

        if num_components == 0 {
            return Err(DracoError::invalid_parameter(
                "Parallelogram prediction needs at least one component".to_string(),
            ));
        }

        let missing =
            |what: &str| DracoError::general(format!("Parallelogram prediction has no {what}"));
        let Some(table) = self.mesh_data.corner_table() else {
            return Err(missing("corner table"));
        };
        let Some(vertex_to_data_map) = self.mesh_data.vertex_to_data_map() else {
            return Err(missing("vertex-to-data map"));
        };
        let Some(data_to_corner_map) = self.mesh_data.data_to_corner_map() else {
            return Err(missing("data-to-corner map"));
        };
        let Some(required_values) = data_to_corner_map.len().checked_mul(num_components) else {
            return Err(DracoError::general(
                "Parallelogram prediction value count overflow".to_string(),
            ));
        };
        if required_values == 0 || data.len() < required_values {
            return Err(DracoError::general(format!(
                "Parallelogram prediction needs {required_values} values, has {}",
                data.len()
            )));
        }

        // Positions, and the reason the width is worth fixing.
        if num_components == 3 {
            restore_entries::<3, _, _>(
                &self.transform,
                table,
                vertex_to_data_map,
                data_to_corner_map,
                data,
            );
            return Ok(());
        }

        let mut pred_vals = vec![DataType::default(); num_components];

        // Restore the first value.
        let zero_vals = vec![DataType::default(); num_components];
        self.transform
            .compute_original_value(&zero_vals, &mut data[0..num_components]);

        for p in 1..data_to_corner_map.len() {
            let corner_id = CornerIndex(data_to_corner_map[p]);
            let dst_offset = p * num_components;

            let (decoded_data, remaining_data) = data.split_at_mut(dst_offset);
            let current = &mut remaining_data[0..num_components];

            let is_parallelogram = compute_parallelogram_prediction(
                p as i32,
                corner_id,
                table,
                vertex_to_data_map,
                decoded_data,
                num_components,
                &mut pred_vals,
            );

            if !is_parallelogram {
                // Delta coding
                let src_offset = (p - 1) * num_components;
                let predicted = &decoded_data[src_offset..src_offset + num_components];
                pred_vals.copy_from_slice(predicted);
            }
            self.transform.compute_original_value(&pred_vals, current);
        }

        Ok(())
    }

    fn decode_prediction_data(
        &mut self,
        buffer: &mut crate::decoder_buffer::DecoderBuffer,
    ) -> Status {
        self.transform.decode_transform_data(buffer)
    }
}

#[cfg(all(test, feature = "decoder"))]
mod tests {
    use super::*;
    use crate::decoder_buffer::DecoderBuffer;
    use crate::prediction_scheme_wrap::PredictionSchemeWrapDecodingTransform;

    /// Three components at a time restore to what each one restores to alone:
    /// the components do not read each other, and one at a time takes the path
    /// for a width known only at run time. Over a table with boundary edges,
    /// vertices without an entry or whose entry comes later, and corrections
    /// that need the clamp and the wrap.
    #[test]
    fn three_components_restore_as_each_one_does_alone() {
        const SIDE: u32 = 12;
        let faces: Vec<[VertexIndex; 3]> = (0..SIDE - 1)
            .flat_map(|y| (0..SIDE - 1).map(move |x| y * SIDE + x))
            .flat_map(|v| [[v, v + 1, v + SIDE], [v + 1, v + SIDE + 1, v + SIDE]])
            .map(|face| face.map(VertexIndex))
            .collect();
        let mut table = CornerTable::new(0);
        assert!(table.init(&faces));

        let mut seed = 0x2545_f491_4f6c_dd1d_u64;
        let mut draw = |range: u64| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed % range
        };
        let entries = (SIDE * SIDE) as usize;
        let data_to_corner: Vec<u32> = (0..entries)
            .map(|v| table.left_most_corner(VertexIndex(v as u32)).0)
            .collect();
        let vertex_to_data: Vec<i32> = (0..entries as i32)
            .map(|v| match draw(10) {
                0 => -1,
                1 => entries as i32 - 1 - v,
                _ => v,
            })
            .collect();
        let mut mesh_data = MeshPredictionSchemeData::new();
        mesh_data.set(&table, &data_to_corner, &vertex_to_data);

        let attribute = PointAttribute::new();
        let restore = |data: &mut [i32], num_components: usize, bounds: (i32, i32)| {
            let mut bytes = bounds.0.to_le_bytes().to_vec();
            bytes.extend_from_slice(&bounds.1.to_le_bytes());
            let mut decoder = MeshPredictionSchemeParallelogramDecoder::new(
                &attribute,
                PredictionSchemeWrapDecodingTransform::<i32>::new(),
                mesh_data.clone(),
            );
            decoder
                .decode_prediction_data(&mut DecoderBuffer::new(&bytes))
                .expect("a valid range");
            let size = data.len();
            decoder
                .compute_original_values(data, size, num_components, None)
                .expect("a complete table");
        };

        let mut predicted = 0;
        for (p, &corner) in data_to_corner.iter().enumerate() {
            let values = vec![[0i32; 3]; p];
            let corner = CornerIndex(corner);
            predicted +=
                usize::from(parallelogram_of(corner, &table, &vertex_to_data, &values).is_some());
        }
        assert!(
            predicted > 0 && predicted < entries - 1,
            "{predicted} of {entries} entries have a parallelogram"
        );

        for (bounds, spread) in [((0, 2047), 40), ((-100, 155), 256), ((-5, 5), 1 << 32)] {
            let corrections: Vec<i32> = (0..entries * 3)
                .map(|_| (draw(spread) as i64 - spread as i64 / 2) as i32)
                .collect();
            let mut together = corrections.clone();
            restore(&mut together, 3, bounds);
            for c in 0..3 {
                let mut alone: Vec<i32> = corrections.iter().skip(c).step_by(3).copied().collect();
                restore(&mut alone, 1, bounds);
                let of_three: Vec<i32> = together.iter().skip(c).step_by(3).copied().collect();
                assert_eq!(of_three, alone, "component {c}, range {bounds:?}");
            }
        }
    }
}
