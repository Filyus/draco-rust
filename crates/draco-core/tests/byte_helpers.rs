#![cfg(all(feature = "encoder", feature = "decoder"))]

use draco_core::{
    DataType, DecodeLimits, DecoderBuffer, EncoderBuffer, EncoderOptions, ErrorKind, FaceIndex,
    GeometryAttributeType, Mesh, MeshDecoder, MeshEncoder, PointAttribute, PointIndex,
};

const POSITIONS: [f32; 9] = [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0];

fn positions() -> PointAttribute {
    PointAttribute::from_packed_bytes(
        GeometryAttributeType::Position,
        3,
        DataType::Float32,
        false,
        3,
        POSITIONS.into_iter().flat_map(f32::to_le_bytes).collect(),
    )
    .unwrap()
}

#[test]
fn mesh_byte_helpers_match_buffer_path_and_respect_limits() {
    let mut mesh = Mesh::new();
    mesh.add_attribute(positions());
    mesh.set_num_faces(1);
    mesh.set_face(FaceIndex(0), [PointIndex(0), PointIndex(1), PointIndex(2)]);

    let mut options = EncoderOptions::new();
    options.set_encoding_method(0);
    let mut buffer_encoder = MeshEncoder::new();
    buffer_encoder.set_mesh(mesh.clone());
    let mut buffer = EncoderBuffer::new();
    let info = buffer_encoder
        .encode_with_info(&options, &mut buffer)
        .unwrap();
    let storage = buffer.data().as_ptr();
    let expected = buffer.into_vec();
    assert_eq!(expected.as_ptr(), storage);
    assert_eq!(info.num_encoded_faces, 1);
    assert_eq!(info.num_encoded_points, 3);

    let encoded = MeshEncoder::encode_to_vec(mesh, &options).unwrap();
    assert_eq!(encoded, expected);

    let mut decoder = MeshDecoder::new();
    let mut expected = Mesh::new();
    let limits = DecodeLimits::default().with_max_points(3).with_max_faces(1);
    decoder
        .decode(
            &mut DecoderBuffer::new(&encoded).with_limits(limits),
            &mut expected,
        )
        .unwrap();
    let decoded = decoder.decode_bytes(&encoded, limits).unwrap();
    assert_eq!(decoded.faces(), expected.faces());
    assert_eq!(decoded.num_points(), 3);
    assert_eq!(
        decoded.attribute(0).read_values_strict::<f32>(3).unwrap(),
        POSITIONS
    );
    assert_eq!(
        decoder
            .decode_bytes(&encoded, limits.with_max_faces(0))
            .unwrap_err()
            .kind(),
        ErrorKind::LimitExceeded
    );
}

#[cfg(feature = "point_cloud_decode")]
#[test]
fn point_cloud_byte_helpers_match_buffer_path_and_respect_limits() {
    use draco_core::{PointCloud, PointCloudDecoder, PointCloudEncoder};

    let mut cloud = PointCloud::new();
    cloud.add_attribute(positions());
    let mut options = EncoderOptions::new();
    for method in [0, 1] {
        options.set_encoding_method(method);
        options.set_attribute_quantization(0, 8);
        let mut buffer_encoder = PointCloudEncoder::new();
        buffer_encoder.set_point_cloud(cloud.clone());
        let mut expected = EncoderBuffer::new();
        buffer_encoder.encode(&options, &mut expected).unwrap();

        let bytes = PointCloudEncoder::encode_to_vec(cloud.clone(), &options).unwrap();
        assert_eq!(bytes, expected.data());

        let limits = DecodeLimits::default().with_max_points(3);
        let mut decoder = PointCloudDecoder::new();
        let mut expected = PointCloud::new();
        decoder
            .decode(
                &mut DecoderBuffer::new(&bytes).with_limits(limits),
                &mut expected,
            )
            .unwrap();
        let decoded = decoder.decode_bytes(&bytes, limits).unwrap();
        let values = decoded.attribute(0).read_values_strict::<f32>(3).unwrap();
        assert_eq!(decoded.num_points(), 3);
        assert_eq!(
            values,
            expected.attribute(0).read_values_strict::<f32>(3).unwrap()
        );
        let (decoded_positions, remainder) = values.as_chunks::<3>();
        assert!(remainder.is_empty());
        assert_eq!(decoded_positions.len(), 3);
        for position in POSITIONS.as_chunks::<3>().0 {
            assert!(decoded_positions.contains(position));
        }
        assert_eq!(
            decoder
                .decode_bytes(&bytes, limits.with_max_points(2))
                .unwrap_err()
                .kind(),
            ErrorKind::LimitExceeded
        );
    }
}
