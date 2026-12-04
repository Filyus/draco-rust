use super::splat_quantization::centered_sh_grid;

use super::*;
use crate::{
    ComponentType, DracoPrimitiveEncoding, PackedAttribute, PackedGeometry, PrimitiveMode,
};

#[test]
fn float_rotation_and_integer_splat_attributes_keep_their_precision() {
    let mut options = CompressionOptions {
        allow_points: true,
        quantization: QuantizationBits::GLTF,
        ..CompressionOptions::default()
    };
    options.gaussian_splat_quantization.scale_bits = Some(6);
    options.gaussian_splat_quantization.opacity_bits = Some(6);
    options.gaussian_splat_quantization.sh_degrees[0] = Some(ShQuantization::CenteredOnZero {
        bits: 3,
        max_abs: 0.25,
    });
    let prefix = crate::geometry::KHR_GAUSSIAN_SPLATTING_PREFIX;
    let attr = |name: &str, components, data: &[f32]| {
        PackedAttribute::new(
            name,
            3,
            components,
            ComponentType::F32,
            false,
            data.iter().flat_map(|value| value.to_le_bytes()).collect(),
        )
        .unwrap()
    };
    let rotation = format!("{prefix}ROTATION");
    let scale = format!("{prefix}SCALE");
    let opacity = format!("{prefix}OPACITY");
    let sh = format!("{prefix}SH_DEGREE_0_COEF_0");

    for (rotation_type, normalized, rotation_bytes, method) in [
        (
            ComponentType::F32,
            false,
            [
                std::f32::consts::FRAC_1_SQRT_2,
                0.0,
                0.0,
                std::f32::consts::FRAC_1_SQRT_2,
                0.0,
                0.0,
                0.0,
                1.0,
                1.0,
                0.0,
                0.0,
                0.0,
            ]
            .iter()
            .flat_map(|value| value.to_le_bytes())
            .collect::<Vec<_>>(),
            0,
        ),
        (ComponentType::I8, true, [0, 0, 0, 127].repeat(3), 2),
    ] {
        options.encoding_method = method;
        let geometry = PackedGeometry::new(
            PrimitiveMode::Points,
            vec![
                attr(
                    "POSITION",
                    3,
                    &[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 2.0, 0.0, 0.0],
                ),
                PackedAttribute::new(
                    &rotation,
                    3,
                    4,
                    rotation_type,
                    normalized,
                    rotation_bytes.clone(),
                )
                .unwrap(),
                PackedAttribute::new(&scale, 3, 3, ComponentType::U8, false, vec![3; 9]).unwrap(),
                PackedAttribute::new(&opacity, 3, 1, ComponentType::U8, true, vec![127; 3])
                    .unwrap(),
                attr(&sh, 3, &[0.0; 9]),
            ],
            None,
        )
        .unwrap();
        let encoded = DracoPrimitiveEncoding::encode(&geometry, &options).unwrap();
        let decoded = encoded.decoded().unwrap();
        for source in &geometry.attributes()[1..] {
            let attr = decoded
                .attributes()
                .iter()
                .find(|attr| attr.semantic() == source.semantic())
                .unwrap();
            assert_eq!(attr, source);
        }
        if rotation_type == ComponentType::F32 {
            options.encoding_method = 2;
            let error = DracoPrimitiveEncoding::encode(&geometry, &options).unwrap_err();
            assert!(error
                .to_string()
                .contains("ROTATION must retain its precision"));
        }
    }
}

#[test]
fn sh_coefficient_rules_override_the_degree() {
    let mut splat = GaussianSplatQuantization::default();
    splat.sh_degrees[1] = Some(ShQuantization::Bits(8));
    let full_semantic = "KHR_gaussian_splatting:SH_DEGREE_1_COEF_0";
    splat
        .set_sh_coefficient(full_semantic, Some(ShCoefficientQuantization::Preserve))
        .unwrap();
    assert_eq!(
        splat.sh_rule("SH_DEGREE_1_COEF_0"),
        Some(ShQuantization::Preserve)
    );
    assert_eq!(
        splat.sh_rule("SH_DEGREE_1_COEF_1"),
        Some(ShQuantization::Bits(8))
    );
    assert_eq!(splat.sh_rule("SH_DEGREE_0_COEF_0"), None);
    splat.set_sh_coefficient(full_semantic, None).unwrap();
    assert_eq!(
        splat.sh_rule("SH_DEGREE_1_COEF_0"),
        Some(ShQuantization::Bits(8))
    );
    assert!(splat
        .set_sh_coefficient("KHR_gaussian_splatting:SH_DEGREE_1_COEF_3", None)
        .is_err());
    for suffix in [
        "SH_DEGREE_01_COEF_00",
        "SH_DEGREE_+1_COEF_0",
        "SH_DEGREE_1_COEF_00",
    ] {
        let semantic = format!("{KHR_GAUSSIAN_SPLATTING_PREFIX}{suffix}");
        assert!(splat
            .set_sh_coefficient(&semantic, Some(ShCoefficientQuantization::Preserve))
            .is_err());
        assert!(crate::geometry::supported_semantic_spec(&semantic).is_err());
    }
}

#[test]
fn float_opacity_uses_the_observed_range_when_safe() {
    let semantic = "KHR_gaussian_splatting:OPACITY";
    let attribute = |name, components, values: &[f32]| {
        PackedAttribute::new(
            name,
            3,
            components,
            ComponentType::F32,
            false,
            values
                .iter()
                .flat_map(|value| value.to_le_bytes())
                .collect(),
        )
        .unwrap()
    };
    for source in [[0.0005, 0.001, 0.0015], [0.0013, 0.5, 1.0]] {
        let geometry = PackedGeometry::new(
            PrimitiveMode::Points,
            vec![
                attribute(
                    "POSITION",
                    3,
                    &[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 2.0, 0.0, 0.0],
                ),
                attribute(semantic, 1, &source),
            ],
            None,
        )
        .unwrap();
        let mut options = CompressionOptions {
            allow_points: true,
            encoding_method: 1,
            ..CompressionOptions::default()
        };
        for (generic, opacity) in [(Some(8), None), (None, Some(8))] {
            options.quantization.generic = generic;
            options.gaussian_splat_quantization.opacity_bits = opacity;
            let encoded = DracoPrimitiveEncoding::encode(&geometry, &options).unwrap();
            let opacity = &encoded.decoded().unwrap().attributes()[1];
            let values = opacity
                .bytes()
                .as_chunks::<4>()
                .0
                .iter()
                .copied()
                .map(f32::from_le_bytes)
                .collect::<Vec<_>>();
            assert!(values[0] < values[1] && values[1] < values[2]);
            assert_eq!(values[2], source[2]);
        }
    }
}

#[test]
fn centered_sh_grid_checks_codec_arithmetic() {
    use draco_core::attribute_quantization_transform::AttributeQuantizationTransform;
    for bits in 2..=30 {
        for bound in [0.01, 0.25, 1.0, 170.3] {
            let (origin, range) = centered_sh_grid(bits, bound).unwrap();
            let mut transform = AttributeQuantizationTransform::new();
            transform
                .set_parameters(bits.into(), &origin, range)
                .unwrap();
            assert_eq!(transform.round_trip_component(0, 0.0).unwrap(), 0.0);
        }
    }
    assert!(centered_sh_grid(10, 1e-38).is_err());
    assert!(centered_sh_grid(1, 0.25).is_err());
    assert!(centered_sh_grid(10, f32::MAX).is_err());
}

#[test]
fn gaussian_splat_points_default_to_sequential_in_auto_mode() {
    let prefix = crate::geometry::KHR_GAUSSIAN_SPLATTING_PREFIX;
    let positions = [0.0f32, 0.0, 0.0, 1.0, 0.0, 0.0, 2.0, 0.0, 0.0]
        .iter()
        .flat_map(|value| value.to_le_bytes())
        .collect::<Vec<_>>();
    // 11 total components (below draco-core's 12-component KD-tree cap),
    // with integer ROTATION/SCALE/OPACITY so KD-tree is eligible.
    let geometry = PackedGeometry::new(
        PrimitiveMode::Points,
        vec![
            PackedAttribute::new("POSITION", 3, 3, ComponentType::F32, false, positions).unwrap(),
            PackedAttribute::new(
                format!("{prefix}ROTATION"),
                3,
                4,
                ComponentType::I8,
                true,
                [0, 0, 0, 127].repeat(3),
            )
            .unwrap(),
            PackedAttribute::new(
                format!("{prefix}SCALE"),
                3,
                3,
                ComponentType::U8,
                false,
                vec![3; 9],
            )
            .unwrap(),
            PackedAttribute::new(
                format!("{prefix}OPACITY"),
                3,
                1,
                ComponentType::U8,
                true,
                vec![127; 3],
            )
            .unwrap(),
        ],
        None,
    )
    .unwrap();

    let mut options = CompressionOptions {
        allow_points: true,
        quantization: QuantizationBits::GLTF,
        ..CompressionOptions::default()
    };
    let auto = DracoPrimitiveEncoding::encode(&geometry, &options).unwrap();
    assert_eq!(
        auto.bytes()[8],
        0,
        "KHR_gaussian_splatting POINTS must default to sequential in auto mode"
    );

    // Explicit KD-tree remains available when all attributes are compatible.
    options.encoding_method = 2;
    let forced = DracoPrimitiveEncoding::encode(&geometry, &options).unwrap();
    assert_eq!(forced.bytes()[8], 1);
}

#[test]
fn float_rotation_quantizes_when_rotation_bits_is_set() {
    let prefix = crate::geometry::KHR_GAUSSIAN_SPLATTING_PREFIX;
    let rotation_semantic = format!("{prefix}ROTATION");
    let positions = [0.0f32, 0.0, 0.0, 1.0, 0.0, 0.0, 2.0, 0.0, 0.0]
        .iter()
        .flat_map(|value| value.to_le_bytes())
        .collect::<Vec<_>>();
    let source_rotations = [
        0.123_456_7_f32,
        -0.234_567_8,
        0.345_678_9,
        0.899_123_4,
        0.0,
        0.0,
        0.0,
        1.0,
        -0.5,
        0.5,
        -0.5,
        0.5,
    ];
    let geometry = PackedGeometry::new(
        PrimitiveMode::Points,
        vec![
            PackedAttribute::new("POSITION", 3, 3, ComponentType::F32, false, positions).unwrap(),
            PackedAttribute::new(
                &rotation_semantic,
                3,
                4,
                ComponentType::F32,
                false,
                source_rotations
                    .iter()
                    .flat_map(|value| value.to_le_bytes())
                    .collect(),
            )
            .unwrap(),
        ],
        None,
    )
    .unwrap();

    let mut options = CompressionOptions {
        allow_points: true,
        quantization: QuantizationBits::GLTF,
        ..CompressionOptions::default()
    };
    options.gaussian_splat_quantization.rotation_bits = Some(8);
    let encoded = DracoPrimitiveEncoding::encode(&geometry, &options).unwrap();
    assert_eq!(encoded.bytes()[8], 0);
    let decoded = encoded.decoded().unwrap();
    let decoded_rotations = decoded
        .attributes()
        .iter()
        .find(|attr| attr.semantic() == rotation_semantic)
        .unwrap()
        .bytes()
        .as_chunks::<4>()
        .0
        .iter()
        .copied()
        .map(f32::from_le_bytes)
        .collect::<Vec<_>>();
    assert_ne!(
        decoded_rotations.as_slice(),
        source_rotations.as_slice(),
        "rotation_bits = Some(8) should quantize Float32 ROTATION"
    );
    for (decoded, expected) in decoded_rotations.iter().zip(source_rotations.iter()) {
        assert!(
            (decoded - expected).abs() < 0.02,
            "quantized rotation {decoded} drifted too far from {expected}"
        );
    }

    // With rotation_bits set, forcing KD-tree is allowed.
    options.encoding_method = 2;
    let forced = DracoPrimitiveEncoding::encode(&geometry, &options).unwrap();
    assert_eq!(forced.bytes()[8], 1);

    // Out-of-range rotation_bits is rejected.
    options.encoding_method = 0;
    for invalid in [0, 31] {
        options.gaussian_splat_quantization.rotation_bits = Some(invalid);
        assert!(DracoPrimitiveEncoding::encode(&geometry, &options).is_err());
    }
}
