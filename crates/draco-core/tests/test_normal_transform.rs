#[test]
fn test_normal_octahedron_transform_encoding() {
    use draco_core::prediction_scheme::{
        PredictionSchemeEncodingTransform, PredictionSchemeTransformType,
    };
    use draco_core::prediction_scheme_normal_octahedron_canonicalized_encoding_transform::PredictionSchemeNormalOctahedronCanonicalizedEncodingTransform;

    // 10-bit quantization: max_quantized_value = 1023
    let mut transform = PredictionSchemeNormalOctahedronCanonicalizedEncodingTransform::new(1023);
    assert_eq!(
        transform.get_type(),
        PredictionSchemeTransformType::NormalOctahedronCanonicalized
    );
    transform.set_canonicalized(false);
    assert_eq!(
        transform.get_type(),
        PredictionSchemeTransformType::NormalOctahedron
    );
    transform.set_canonicalized(true);

    // Test the octahedral coords for the 3 normals:
    // Normal (1,0,0) -> (511, 511) - center of diamond
    // Normal (-1,0,0) -> (1022, 1022) - corner
    // Normal (0,1,0) -> (1022, 511) - edge

    // Simulate what Delta encoder does:
    // Process backwards, each element is predicted by the previous

    // For point 2: orig=(1022, 511), pred=(1022, 1022)
    let orig2 = [1022, 511];
    let pred2 = [1022, 1022];
    let mut corr2 = [0i32; 2];
    transform.compute_correction(&orig2, &pred2, &mut corr2);
    println!(
        "Point 2: orig={:?}, pred={:?}, corr={:?}",
        orig2, pred2, corr2
    );

    // For point 1: orig=(1022, 1022), pred=(511, 511)
    let orig1 = [1022, 1022];
    let pred1 = [511, 511];
    let mut corr1 = [0i32; 2];
    transform.compute_correction(&orig1, &pred1, &mut corr1);
    println!(
        "Point 1: orig={:?}, pred={:?}, corr={:?}",
        orig1, pred1, corr1
    );

    // For point 0: orig=(511, 511), pred=(0, 0)
    let orig0 = [511, 511];
    let pred0 = [0, 0];
    let mut corr0 = [0i32; 2];
    transform.compute_correction(&orig0, &pred0, &mut corr0);
    println!(
        "Point 0: orig={:?}, pred={:?}, corr={:?}",
        orig0, pred0, corr0
    );
}

#[test]
fn test_normal_octahedron_transform_decoding() {
    use draco_core::decoder_buffer::DecoderBuffer;
    use draco_core::prediction_scheme::PredictionSchemeDecodingTransform;
    use draco_core::prediction_scheme_normal_octahedron_canonicalized_decoding_transform::PredictionSchemeNormalOctahedronCanonicalizedDecodingTransform;

    // Simulate decoding what we encoded:
    // Encoded corrections (from above):
    // Point 0: corr=(511, 511)
    // Point 1: corr=(511, 511)
    // Point 2: corr=(511, 0)

    let mut transform = PredictionSchemeNormalOctahedronCanonicalizedDecodingTransform::new();

    // Decode transform data (max_quantized_value=1023, center_value=511)
    let mut buffer = DecoderBuffer::new(&[
        0xFF, 0x03, 0x00, 0x00, // 1023 as i32
        0xFF, 0x01, 0x00, 0x00, // 511 as i32
    ]);
    assert!(transform.decode_transform_data(&mut buffer).is_ok());

    // Decode point 0: pred=(0,0), corr=(511, 511)
    let pred0 = [0, 0];
    let corr0 = [511, 511];
    let mut out0 = corr0;
    transform.compute_original_value(&pred0, &mut out0);
    println!(
        "Decoded Point 0: pred={:?}, corr={:?}, out={:?}",
        pred0, corr0, out0
    );

    // Decode point 1: pred=(decoded point 0), corr=(511, 511)
    let pred1 = out0;
    let corr1 = [511, 511];
    let mut out1 = corr1;
    transform.compute_original_value(&pred1, &mut out1);
    println!(
        "Decoded Point 1: pred={:?}, corr={:?}, out={:?}",
        pred1, corr1, out1
    );

    // Decode point 2: pred=(decoded point 1), corr=(511, 0)
    let pred2 = out1;
    let corr2 = [511, 0];
    let mut out2 = corr2;
    transform.compute_original_value(&pred2, &mut out2);
    println!(
        "Decoded Point 2: pred={:?}, corr={:?}, out={:?}",
        pred2, corr2, out2
    );

    // Expected:
    // Point 0: (511, 511) -> normal (1, 0, 0)
    // Point 1: (1022, 1022) -> normal (-1, 0, 0)
    // Point 2: (1022, 511) -> normal (0, 1, 0)
    assert_eq!(out0, [511, 511], "Point 0 should be (511, 511)");
    assert_eq!(out1, [1022, 1022], "Point 1 should be (1022, 1022)");
    assert_eq!(out2, [1022, 511], "Point 2 should be (1022, 511)");
}

fn assert_octahedral_transform_data_position(
    bytes: &[u8],
    version: (u8, u8),
    canonicalized: bool,
    expected_position: usize,
) {
    use draco_core::decoder_buffer::DecoderBuffer;
    use draco_core::prediction_scheme::PredictionSchemeDecodingTransform;
    use draco_core::prediction_scheme_normal_octahedron_canonicalized_decoding_transform::PredictionSchemeNormalOctahedronCanonicalizedDecodingTransform;

    let mut transform = PredictionSchemeNormalOctahedronCanonicalizedDecodingTransform::new();
    transform.set_canonicalized(canonicalized);
    let mut buffer = DecoderBuffer::new(bytes);
    buffer.set_version(version.0, version.1);

    transform
        .decode_transform_data(&mut buffer)
        .expect("octahedral transform data should decode");
    assert_eq!(transform.max_quantized_value(), 1023);
    assert_eq!(transform.quantization_bits(), 10);
    assert_eq!(buffer.position(), expected_position);
}

fn octahedral_transform_data(center_value: Option<i32>) -> Vec<u8> {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&1023i32.to_le_bytes());
    if let Some(center_value) = center_value {
        bytes.extend_from_slice(&center_value.to_le_bytes());
    }
    // Represents the next stream field. The transform parser must leave it unread.
    bytes.extend_from_slice(&[0xA5, 0x5A, 0xC3, 0x3C]);
    bytes
}

#[test]
fn transform_2_in_version_22_leaves_the_following_field_unread() {
    assert_octahedral_transform_data_position(&octahedral_transform_data(None), (2, 2), false, 4);
}

#[test]
fn non_canonical_octahedral_prediction_before_version_22_reads_center() {
    assert_octahedral_transform_data_position(
        &octahedral_transform_data(Some(511)),
        (2, 1),
        false,
        8,
    );
}

#[test]
fn canonicalized_octahedral_prediction_in_version_22_reads_center() {
    assert_octahedral_transform_data_position(
        &octahedral_transform_data(Some(511)),
        (2, 2),
        true,
        8,
    );
}

/// Encodes the transform data for one layout, checks its bytes, then reads it
/// back with the decoder at the same version and checks nothing is left over.
fn assert_octahedral_transform_data_round_trip(
    encoder_version: (u8, u8),
    decoder_version: (u8, u8),
    canonicalized: bool,
    expected: &[u8],
) {
    use draco_core::decoder_buffer::DecoderBuffer;
    use draco_core::prediction_scheme::{
        PredictionSchemeDecodingTransform, PredictionSchemeEncodingTransform,
    };
    use draco_core::prediction_scheme_normal_octahedron_canonicalized_decoding_transform::PredictionSchemeNormalOctahedronCanonicalizedDecodingTransform;
    use draco_core::prediction_scheme_normal_octahedron_canonicalized_encoding_transform::PredictionSchemeNormalOctahedronCanonicalizedEncodingTransform;

    let mut encoder = PredictionSchemeNormalOctahedronCanonicalizedEncodingTransform::new(1023);
    encoder.set_canonicalized(canonicalized);
    encoder.set_bitstream_version(encoder_version.0, encoder_version.1);
    let mut bytes = Vec::new();
    encoder
        .encode_transform_data(&mut bytes)
        .expect("octahedral transform data should encode");
    assert_eq!(bytes, expected, "encoder version {encoder_version:?}");

    let mut decoder = PredictionSchemeNormalOctahedronCanonicalizedDecodingTransform::new();
    decoder.set_canonicalized(canonicalized);
    let mut buffer = DecoderBuffer::new(&bytes);
    buffer.set_version(decoder_version.0, decoder_version.1);
    decoder
        .decode_transform_data(&mut buffer)
        .expect("encoded transform data should decode");
    assert_eq!(decoder.max_quantized_value(), 1023);
    assert_eq!(buffer.position(), bytes.len());
}

const MAX_ONLY: [u8; 4] = [0xFF, 0x03, 0x00, 0x00];
const MAX_AND_CENTER: [u8; 8] = [0xFF, 0x03, 0x00, 0x00, 0xFF, 0x01, 0x00, 0x00];

#[test]
fn transform_2_encodes_without_center_from_version_22() {
    assert_octahedral_transform_data_round_trip((2, 2), (2, 2), false, &MAX_ONLY);
    // (0, 0) is the encoder options' "newest layout".
    assert_octahedral_transform_data_round_trip((0, 0), (2, 2), false, &MAX_ONLY);
}

#[test]
fn transform_2_encodes_center_before_version_22() {
    assert_octahedral_transform_data_round_trip((1, 1), (1, 1), false, &MAX_AND_CENTER);
    assert_octahedral_transform_data_round_trip((2, 1), (2, 1), false, &MAX_AND_CENTER);
}

#[test]
fn transform_3_encodes_center_in_every_version() {
    assert_octahedral_transform_data_round_trip((2, 2), (2, 2), true, &MAX_AND_CENTER);
    assert_octahedral_transform_data_round_trip((0, 0), (2, 2), true, &MAX_AND_CENTER);
    assert_octahedral_transform_data_round_trip((1, 1), (1, 1), true, &MAX_AND_CENTER);
}
