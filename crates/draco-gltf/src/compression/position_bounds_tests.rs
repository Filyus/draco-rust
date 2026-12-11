//! The packed `Float32` VEC3 bounds pass against the general one it shortcuts.

use super::{decoded_position_bounds, general_position_bounds, packed_f32_vec3_bounds};
use draco_core::{
    AttributeValueIndex, DataType, GeometryAttributeType, PointAttribute, PointIndex,
};

fn attribute(data_type: DataType, components: u8, values: usize, bytes: &[u8]) -> PointAttribute {
    let mut attribute = PointAttribute::new();
    attribute.init(
        GeometryAttributeType::Position,
        components,
        data_type,
        false,
        values,
    );
    assert!(attribute.buffer_mut().try_write(0, bytes));
    attribute
}

/// `count` VEC3 values from a fixed xorshift, both signs, with a NaN and the
/// infinities among them.
fn vec3_bytes(count: usize) -> Vec<u8> {
    let mut state = 0x2545_f491_4f6c_dd1d_u64;
    let mut values = Vec::with_capacity(count * 3);
    for _ in 0..count * 3 {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        values.push((state >> 40) as f32 / (1u64 << 24) as f32 * 2000.0 - 1000.0);
    }
    if count >= 3 {
        values[1] = f32::NAN;
        values[3] = f32::INFINITY;
        values[8] = f32::NEG_INFINITY;
    }
    values
        .iter()
        .flat_map(|value| value.to_le_bytes())
        .collect()
}

#[test]
fn packed_float_vec3_bounds_match_the_general_pass() {
    for points in [0, 1, 2, 3, 17, 4096] {
        let bytes = vec3_bytes(points);
        let attribute = attribute(DataType::Float32, 3, points, &bytes);
        let packed = packed_f32_vec3_bounds(&attribute, points)
            .unwrap_or_else(|| panic!("{points} packed points must take the packed pass"));
        let general = general_position_bounds(&attribute, points).unwrap();
        assert_eq!(packed, general, "{points} points");
    }
}

#[test]
fn other_shapes_take_the_general_pass() {
    let bytes = vec3_bytes(8);

    // A buffer shorter than the point count: the general pass names the error.
    let short = attribute(DataType::Float32, 3, 8, &bytes);
    assert!(packed_f32_vec3_bounds(&short, 9).is_none());
    let error = decoded_position_bounds(&short, 9).unwrap_err();
    assert!(error.to_string().contains("truncated"), "{error}");

    // Two components, or a wider type, is not the packed shape.
    let vec2 = attribute(DataType::Float32, 2, 12, &bytes);
    assert!(packed_f32_vec3_bounds(&vec2, 12).is_none());
    let double = attribute(DataType::Float64, 3, 4, &bytes);
    assert!(packed_f32_vec3_bounds(&double, 4).is_none());

    // An explicit map reads values the packed walk would not: every point here
    // maps to the second value, so the others never count. The buffer holds a
    // value per point, so only the map tells the two passes apart.
    let values: Vec<u8> = [
        1.0f32, 2.0, 3.0, -5.0, 10.0, 0.5, 7.0, -8.0, 9.0, 0.0, 0.0, 0.0,
    ]
    .iter()
    .flat_map(|value| value.to_le_bytes())
    .collect();
    let mut mapped = attribute(DataType::Float32, 3, 4, &values);
    mapped.set_explicit_mapping(4);
    for point in 0..4 {
        mapped.set_point_map_entry(PointIndex(point), AttributeValueIndex(1));
    }
    assert!(packed_f32_vec3_bounds(&mapped, 4).is_none());
    let expected = vec![-5.0, 10.0, 0.5];
    assert_eq!(
        decoded_position_bounds(&mapped, 4).unwrap(),
        (expected.clone(), expected)
    );
}
