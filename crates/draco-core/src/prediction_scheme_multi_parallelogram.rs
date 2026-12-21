//! Multi-parallelogram mesh predictor.
//!
//! Averages parallelogram predictions from every triangle incident to a vertex,
//! improving accuracy over the single-parallelogram scheme at higher cost. Port
//! of Draco's `prediction_scheme_multi_parallelogram_*`.

use crate::geometry_attribute::GeometryAttributeType;
use crate::geometry_indices::{CornerIndex, INVALID_CORNER_INDEX};
use crate::mesh_prediction_scheme_data::MeshPredictionSchemeData;
use crate::portable_attribute::PredictionParent;
use crate::prediction_scheme::{
    PredictionScheme, PredictionSchemeMethod, PredictionSchemeTransformType,
};
use crate::prediction_scheme_parallelogram::{
    compute_parallelogram_prediction, ParallelogramDataType,
};
use std::marker::PhantomData;

#[cfg(feature = "decoder")]
use crate::decoder_buffer::DecoderBuffer;
#[cfg(feature = "decoder")]
use crate::prediction_scheme::{PredictionSchemeDecoder, PredictionSchemeDecodingTransform};

#[cfg(feature = "encoder")]
use crate::prediction_scheme::{PredictionSchemeEncoder, PredictionSchemeEncodingTransform};
use crate::status::{DracoError, Status};

#[cfg(feature = "encoder")]
pub struct MeshPredictionSchemeMultiParallelogramEncoder<'a, DataType, CorrType, Transform> {
    transform: Transform,
    mesh_data: MeshPredictionSchemeData<'a>,
    _marker: PhantomData<(DataType, CorrType)>,
}

#[cfg(feature = "encoder")]
impl<'a, DataType, CorrType, Transform>
    MeshPredictionSchemeMultiParallelogramEncoder<'a, DataType, CorrType, Transform>
{
    pub fn new(transform: Transform, mesh_data: MeshPredictionSchemeData<'a>) -> Self {
        Self {
            transform,
            mesh_data,
            _marker: PhantomData,
        }
    }
}

#[cfg(feature = "encoder")]
impl<'a, DataType, CorrType, Transform> PredictionScheme<'a>
    for MeshPredictionSchemeMultiParallelogramEncoder<'a, DataType, CorrType, Transform>
where
    Transform: PredictionSchemeEncodingTransform<DataType, CorrType>,
{
    fn get_prediction_method(&self) -> PredictionSchemeMethod {
        PredictionSchemeMethod::MeshPredictionMultiParallelogram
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
            "The multi-parallelogram prediction scheme takes no parent attribute".to_string(),
        ))
    }

    fn get_transform_type(&self) -> PredictionSchemeTransformType {
        self.transform.get_type()
    }
}

#[cfg(feature = "encoder")]
impl<'a, DataType, CorrType, Transform> PredictionSchemeEncoder<'a, DataType, CorrType>
    for MeshPredictionSchemeMultiParallelogramEncoder<'a, DataType, CorrType, Transform>
where
    DataType: ParallelogramDataType + Copy + Default + From<i32> + Into<i64> + std::fmt::Debug,
    CorrType: Copy + Default,
    Transform: PredictionSchemeEncodingTransform<DataType, CorrType>,
{
    fn encode_prediction_data(&mut self, buffer: &mut Vec<u8>) -> Status {
        self.transform.encode_transform_data(buffer)
    }

    fn compute_correction_values(
        &mut self,
        in_data: &[DataType],
        out_corr: &mut [CorrType],
        size: usize,
        num_components: usize,
        _entry_to_point_id_map: Option<crate::prediction_scheme::EntryToPointIdMap<'_>>,
    ) -> Status {
        if num_components == 0 || !size.is_multiple_of(num_components) {
            return Err(DracoError::invalid_parameter(format!(
                "{size} values do not divide into {num_components} components"
            )));
        }
        if size == 0 {
            // No values, so no entry 0 for the tail of this function to encode.
            return Ok(());
        }

        let missing = |what: &str| {
            DracoError::general(format!("Multi-parallelogram prediction has no {what}"))
        };
        let Some(table) = self.mesh_data.corner_table() else {
            return Err(missing("corner table"));
        };
        let Some(vertex_to_data_map) = self.mesh_data.vertex_to_data_map() else {
            return Err(missing("vertex-to-data map"));
        };
        let Some(data_to_corner_map) = self.mesh_data.data_to_corner_map() else {
            return Err(missing("data-to-corner map"));
        };

        let num_entries = size / num_components;
        if data_to_corner_map.len() < num_entries || in_data.len() < size || out_corr.len() < size {
            return Err(DracoError::general(format!(
                "Multi-parallelogram prediction needs {num_entries} corners and {size} values, has {} corners, {} inputs and {} outputs",
                data_to_corner_map.len(),
                in_data.len(),
                out_corr.len()
            )));
        }

        self.transform.init(in_data, size, num_components);

        let mut pred_vals = vec![DataType::default(); num_components];
        let mut parallelogram_pred_vals = vec![DataType::default(); num_components];

        for p in (1..num_entries).rev() {
            let start_corner_id = CornerIndex(data_to_corner_map[p]);
            if start_corner_id == INVALID_CORNER_INDEX {
                let src_offset = (p - 1) * num_components;
                pred_vals.copy_from_slice(&in_data[src_offset..src_offset + num_components]);
            } else {
                pred_vals.fill(DataType::default());
                let mut num_parallelograms = 0usize;
                let mut corner_id = start_corner_id;

                let mut visits = 0;
                while corner_id != INVALID_CORNER_INDEX {
                    table.visit_fan_corner(corner_id, &mut visits)?;
                    if compute_parallelogram_prediction(
                        p as i32,
                        corner_id,
                        table,
                        vertex_to_data_map,
                        in_data,
                        num_components,
                        &mut parallelogram_pred_vals,
                    ) {
                        for c in 0..num_components {
                            pred_vals[c] = DataType::from(
                                (pred_vals[c].into() + parallelogram_pred_vals[c].into()) as i32,
                            );
                        }
                        num_parallelograms += 1;
                    }

                    corner_id = table.swing_right(corner_id);
                    if corner_id == start_corner_id {
                        corner_id = INVALID_CORNER_INDEX;
                    }
                }

                if num_parallelograms == 0 {
                    let src_offset = (p - 1) * num_components;
                    pred_vals.copy_from_slice(&in_data[src_offset..src_offset + num_components]);
                } else {
                    for value in &mut pred_vals {
                        *value =
                            DataType::from(((*value).into() / num_parallelograms as i64) as i32);
                    }
                }
            }

            let dst_offset = p * num_components;
            self.transform.compute_correction(
                &in_data[dst_offset..dst_offset + num_components],
                &pred_vals,
                &mut out_corr[dst_offset..dst_offset + num_components],
            );
        }

        pred_vals.fill(DataType::default());
        self.transform.compute_correction(
            &in_data[0..num_components],
            &pred_vals,
            &mut out_corr[0..num_components],
        );

        Ok(())
    }
}

#[cfg(feature = "decoder")]
pub struct MeshPredictionSchemeMultiParallelogramDecoder<'a, DataType, Transform> {
    transform: Transform,
    mesh_data: MeshPredictionSchemeData<'a>,
    _marker: PhantomData<DataType>,
}

#[cfg(feature = "decoder")]
impl<'a, DataType, Transform>
    MeshPredictionSchemeMultiParallelogramDecoder<'a, DataType, Transform>
{
    pub fn new(transform: Transform, mesh_data: MeshPredictionSchemeData<'a>) -> Self {
        Self {
            transform,
            mesh_data,
            _marker: PhantomData,
        }
    }
}

#[cfg(feature = "decoder")]
impl<'a, DataType, Transform> PredictionScheme<'a>
    for MeshPredictionSchemeMultiParallelogramDecoder<'a, DataType, Transform>
where
    Transform: PredictionSchemeDecodingTransform<DataType>,
{
    fn get_prediction_method(&self) -> PredictionSchemeMethod {
        PredictionSchemeMethod::MeshPredictionMultiParallelogram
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
            "The multi-parallelogram prediction scheme takes no parent attribute".to_string(),
        ))
    }

    fn get_transform_type(&self) -> PredictionSchemeTransformType {
        self.transform.get_type()
    }
}

#[cfg(feature = "decoder")]
impl<'a, DataType, Transform> PredictionSchemeDecoder<'a, DataType>
    for MeshPredictionSchemeMultiParallelogramDecoder<'a, DataType, Transform>
where
    DataType: ParallelogramDataType + Copy + Default + From<i32> + Into<i64> + std::fmt::Debug,
    Transform: PredictionSchemeDecodingTransform<DataType>,
{
    fn decode_prediction_data(&mut self, buffer: &mut DecoderBuffer) -> Status {
        self.transform.decode_transform_data(buffer)
    }

    fn compute_original_values(
        &mut self,
        data: &mut [DataType],
        size: usize,
        num_components: usize,
        _entry_to_point_id_map: Option<crate::prediction_scheme::EntryToPointIdMap<'_>>,
    ) -> Status {
        if num_components == 0 {
            return Err(DracoError::invalid_parameter(
                "Multi-parallelogram prediction needs at least one component".to_string(),
            ));
        }

        let missing = |what: &str| {
            DracoError::general(format!("Multi-parallelogram prediction has no {what}"))
        };
        let Some(table) = self.mesh_data.corner_table() else {
            return Err(missing("corner table"));
        };
        let Some(vertex_to_data_map) = self.mesh_data.vertex_to_data_map() else {
            return Err(missing("vertex-to-data map"));
        };
        let Some(data_to_corner_map) = self.mesh_data.data_to_corner_map() else {
            return Err(missing("data-to-corner map"));
        };
        // The first value is decoded separately, before the fan walks.
        if data_to_corner_map.is_empty() {
            return if size == 0 {
                Ok(())
            } else {
                Err(missing("corner for the first value"))
            };
        }
        let Some(required_values) = data_to_corner_map.len().checked_mul(num_components) else {
            return Err(DracoError::general(
                "Multi-parallelogram prediction value count overflow".to_string(),
            ));
        };
        if data.len() < required_values {
            return Err(DracoError::general(format!(
                "Multi-parallelogram prediction needs {required_values} values, has {}",
                data.len()
            )));
        }

        self.transform.init(num_components)?;

        let mut pred_vals = vec![DataType::default(); num_components];
        let mut parallelogram_pred_vals = vec![DataType::default(); num_components];

        self.transform
            .compute_original_value(&pred_vals, &mut data[0..num_components]);

        for p in 1..data_to_corner_map.len() {
            let start_corner_id = CornerIndex(data_to_corner_map[p]);
            if start_corner_id == INVALID_CORNER_INDEX {
                let src_offset = (p - 1) * num_components;
                let dst_offset = p * num_components;
                let (decoded, rest) = data.split_at_mut(dst_offset);
                pred_vals.copy_from_slice(&decoded[src_offset..src_offset + num_components]);
                self.transform
                    .compute_original_value(&pred_vals, &mut rest[..num_components]);
                continue;
            }

            pred_vals.fill(DataType::default());
            let mut num_parallelograms = 0usize;
            let mut corner_id = start_corner_id;

            let mut visits = 0;
            while corner_id != INVALID_CORNER_INDEX {
                table.visit_fan_corner(corner_id, &mut visits)?;
                if compute_parallelogram_prediction(
                    p as i32,
                    corner_id,
                    table,
                    vertex_to_data_map,
                    data,
                    num_components,
                    &mut parallelogram_pred_vals,
                ) {
                    for c in 0..num_components {
                        pred_vals[c] =
                            DataType::add_as_unsigned(pred_vals[c], parallelogram_pred_vals[c]);
                    }
                    num_parallelograms += 1;
                }

                corner_id = table.swing_right(corner_id);
                if corner_id == start_corner_id {
                    corner_id = INVALID_CORNER_INDEX;
                }
            }

            let dst_offset = p * num_components;
            if num_parallelograms == 0 {
                let src_offset = (p - 1) * num_components;
                let (head, _) = data.split_at(dst_offset);
                pred_vals.copy_from_slice(&head[src_offset..src_offset + num_components]);
            } else {
                for value in &mut pred_vals {
                    *value = DataType::from(((*value).into() / num_parallelograms as i64) as i32);
                }
            }

            self.transform.compute_original_value(
                &pred_vals,
                &mut data[dst_offset..dst_offset + num_components],
            );
        }

        Ok(())
    }
}

// Every test here decodes; the encoder half joins only for the roundtrip.
#[cfg(all(test, feature = "decoder"))]
mod tests {
    use super::*;
    use crate::corner_table::CornerTable;
    use crate::geometry_indices::VertexIndex;
    use crate::prediction_scheme::{
        PredictionSchemeDecoder, PredictionSchemeDecodingTransform, PredictionSchemeTransformType,
    };
    #[cfg(feature = "encoder")]
    use crate::prediction_scheme::{PredictionSchemeEncoder, PredictionSchemeEncodingTransform};

    #[derive(Clone, Copy)]
    struct IdentityTransform;

    #[cfg(feature = "encoder")]
    impl PredictionSchemeEncodingTransform<i32, i32> for IdentityTransform {
        fn init(&mut self, _orig_data: &[i32], _size: usize, _num_components: usize) {}

        fn compute_correction(
            &self,
            original_vals: &[i32],
            predicted_vals: &[i32],
            out_corr_vals: &mut [i32],
        ) {
            for i in 0..out_corr_vals.len() {
                out_corr_vals[i] = original_vals[i] - predicted_vals[i];
            }
        }

        fn encode_transform_data(&mut self, _buffer: &mut Vec<u8>) -> Status {
            Ok(())
        }

        fn get_type(&self) -> PredictionSchemeTransformType {
            PredictionSchemeTransformType::Delta
        }
    }

    impl PredictionSchemeDecodingTransform<i32> for IdentityTransform {
        fn init(&mut self, _num_components: usize) -> Status {
            Ok(())
        }

        fn compute_original_value(&self, predicted_vals: &[i32], data: &mut [i32]) {
            for i in 0..data.len() {
                data[i] += predicted_vals[i];
            }
        }

        fn decode_transform_data(&mut self, _buffer: &mut DecoderBuffer) -> Status {
            Ok(())
        }

        fn get_type(&self) -> PredictionSchemeTransformType {
            PredictionSchemeTransformType::Delta
        }
    }

    #[test]
    fn multi_parallelogram_decodes_with_fallback() {
        let mut table = CornerTable::new(1);
        assert!(table.init(&[[VertexIndex(0), VertexIndex(1), VertexIndex(2)]]));
        let data_to_corner_map = [0, 1, 2];
        let vertex_to_data_map = [0, 1, 2];
        let mut mesh_data = MeshPredictionSchemeData::new();
        mesh_data.set(&table, &data_to_corner_map, &vertex_to_data_map);

        let mut decoder =
            MeshPredictionSchemeMultiParallelogramDecoder::<i32, IdentityTransform>::new(
                IdentityTransform,
                mesh_data,
            );

        let in_corr = [10, 2, 3];
        let mut out = in_corr;
        assert!(decoder
            .compute_original_values(&mut out, 3, 1, None)
            .is_ok());
        assert_eq!(out, [10, 12, 15]);
    }

    #[test]
    fn empty_corner_map_requires_empty_output() {
        let table = CornerTable::new(0);
        let mut mesh_data = MeshPredictionSchemeData::new();
        mesh_data.set(&table, &[], &[]);
        let mut decoder =
            MeshPredictionSchemeMultiParallelogramDecoder::<i32, IdentityTransform>::new(
                IdentityTransform,
                mesh_data,
            );
        decoder
            .compute_original_values(&mut [], 0, 3, None)
            .unwrap();
        let mut output = [7; 3];
        assert!(decoder
            .compute_original_values(&mut output, 3, 3, None)
            .is_err());
        assert_eq!(output, [7; 3]);
    }

    #[test]
    fn fan_that_never_returns_to_its_start_is_an_error() {
        let mut table = CornerTable::new(2);
        // Right sweep 0 -> 3 -> 3. Neither corner contributes a prediction.
        table.set_opposite(CornerIndex(2), CornerIndex(4));
        table.set_opposite(CornerIndex(5), CornerIndex(4));
        let mut mesh_data = MeshPredictionSchemeData::new();
        mesh_data.set(&table, &[1, 0], &[0, 1]);
        #[cfg(feature = "encoder")]
        {
            let mut encoder = MeshPredictionSchemeMultiParallelogramEncoder::<
                i32,
                i32,
                IdentityTransform,
            >::new(IdentityTransform, mesh_data.clone());
            assert!(encoder
                .compute_correction_values(&[1, 2], &mut [0; 2], 2, 1, None)
                .is_err());
        }
        let mut decoder =
            MeshPredictionSchemeMultiParallelogramDecoder::<i32, IdentityTransform>::new(
                IdentityTransform,
                mesh_data,
            );
        assert!(decoder
            .compute_original_values(&mut [1, 2], 2, 1, None)
            .is_err());
    }

    #[test]
    fn multi_parallelogram_averages_multiple_valid_predictions() {
        let mut table = CornerTable::new(4);
        for (corner, vertex) in [
            (0, 3),
            (1, 4),
            (2, 5),
            (3, 3),
            (4, 6),
            (5, 7),
            (6, 0),
            (7, 1),
            (8, 2),
            (9, 1),
            (10, 2),
            (11, 0),
        ] {
            table.map_corner_to_vertex(CornerIndex(corner), VertexIndex(vertex));
        }
        table
            .vertex_corners
            .resize(8, crate::geometry_indices::INVALID_CORNER_INDEX);
        table.set_opposite(CornerIndex(0), CornerIndex(6));
        table.set_opposite(CornerIndex(3), CornerIndex(9));
        table.set_opposite(CornerIndex(2), CornerIndex(4));
        table.set_opposite(CornerIndex(5), CornerIndex(1));

        let data_to_corner_map = [6, 7, 8, 0];
        let vertex_to_data_map = [0, 1, 2, 3, -1, -1, -1, -1];
        let mut mesh_data = MeshPredictionSchemeData::new();
        mesh_data.set(&table, &data_to_corner_map, &vertex_to_data_map);

        let mut decoder =
            MeshPredictionSchemeMultiParallelogramDecoder::<i32, IdentityTransform>::new(
                IdentityTransform,
                mesh_data,
            );

        let mut out = [10, 20, 20, 5];
        assert!(decoder
            .compute_original_values(&mut out, 4, 1, None)
            .is_ok());
        assert_eq!(out, [10, 30, 50, 55]);
    }

    #[test]
    #[cfg(feature = "encoder")]
    fn multi_parallelogram_encoder_roundtrips_decoder() {
        let mut table = CornerTable::new(4);
        for (corner, vertex) in [
            (0, 3),
            (1, 4),
            (2, 5),
            (3, 3),
            (4, 6),
            (5, 7),
            (6, 0),
            (7, 1),
            (8, 2),
            (9, 1),
            (10, 2),
            (11, 0),
        ] {
            table.map_corner_to_vertex(CornerIndex(corner), VertexIndex(vertex));
        }
        table
            .vertex_corners
            .resize(8, crate::geometry_indices::INVALID_CORNER_INDEX);
        table.set_opposite(CornerIndex(0), CornerIndex(6));
        table.set_opposite(CornerIndex(3), CornerIndex(9));
        table.set_opposite(CornerIndex(2), CornerIndex(4));
        table.set_opposite(CornerIndex(5), CornerIndex(1));

        let data_to_corner_map = [6, 7, 8, 0];
        let vertex_to_data_map = [0, 1, 2, 3, -1, -1, -1, -1];
        let mut mesh_data = MeshPredictionSchemeData::new();
        mesh_data.set(&table, &data_to_corner_map, &vertex_to_data_map);

        let values = [10, 30, 50, 55];
        let mut corrections = [0; 4];
        let mut encoder = MeshPredictionSchemeMultiParallelogramEncoder::<
            i32,
            i32,
            IdentityTransform,
        >::new(IdentityTransform, mesh_data.clone());
        assert!(encoder
            .compute_correction_values(&values, &mut corrections, 4, 1, None)
            .is_ok());

        let mut decoder =
            MeshPredictionSchemeMultiParallelogramDecoder::<i32, IdentityTransform>::new(
                IdentityTransform,
                mesh_data,
            );
        let mut decoded = corrections;
        assert!(decoder
            .compute_original_values(&mut decoded, 4, 1, None)
            .is_ok());
        assert_eq!(decoded, values);
    }
}
