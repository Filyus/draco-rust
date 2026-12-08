use draco_core::*;

#[test]
fn test_mesh_encoder_basic() {
    // Create a simple triangle mesh
    let mut mesh = Mesh::new();

    // Add position attribute (3 vertices)
    let mut pos_att = PointAttribute::new();
    pos_att.init(
        GeometryAttributeType::Position,
        3, // 3 components
        DataType::Int32,
        false,
        3, // 3 vertices
    );

    // Write vertex data
    {
        let buffer = pos_att.buffer_mut();

        // Vertex 0: (0, 0, 0)
        buffer.write(0, &0i32.to_le_bytes());
        buffer.write(4, &0i32.to_le_bytes());
        buffer.write(8, &0i32.to_le_bytes());

        // Vertex 1: (10, 0, 0)
        buffer.write(12, &10i32.to_le_bytes());
        buffer.write(16, &0i32.to_le_bytes());
        buffer.write(20, &0i32.to_le_bytes());

        // Vertex 2: (0, 10, 0)
        buffer.write(24, &0i32.to_le_bytes());
        buffer.write(28, &10i32.to_le_bytes());
        buffer.write(32, &0i32.to_le_bytes());
    }

    pos_att.set_identity_mapping();

    mesh.add_attribute(pos_att);

    // Add one triangle face
    mesh.add_face([PointIndex(0), PointIndex(1), PointIndex(2)]);

    // Create encoder
    let mut encoder = MeshEncoder::new();
    encoder.set_mesh(mesh);

    // Encode with option to store number of faces
    let mut options = EncoderOptions::default();
    options.set_global_int("store_number_of_encoded_faces", 1);
    let mut out_buffer = EncoderBuffer::new();

    let result = encoder.encode(&options, &mut out_buffer);

    assert!(result.is_ok(), "Encoding should succeed");
    assert!(out_buffer.size() > 0, "Output buffer should not be empty");

    // Check that we encoded 1 face
    assert_eq!(encoder.num_encoded_faces(), 1);
}

#[test]
fn test_mesh_encoder_with_corner_table() {
    // Create a simple quad (2 triangles)
    let mut mesh = Mesh::new();

    // Add position attribute (4 vertices)
    let mut pos_att = PointAttribute::new();
    pos_att.init(
        GeometryAttributeType::Position,
        3, // 3 components
        DataType::Int32,
        false,
        4, // 4 vertices
    );

    // Write vertex data
    {
        let buffer = pos_att.buffer_mut();

        // Vertex 0: (0, 0, 0)
        buffer.write(0, &0i32.to_le_bytes());
        buffer.write(4, &0i32.to_le_bytes());
        buffer.write(8, &0i32.to_le_bytes());

        // Vertex 1: (10, 0, 0)
        buffer.write(12, &10i32.to_le_bytes());
        buffer.write(16, &0i32.to_le_bytes());
        buffer.write(20, &0i32.to_le_bytes());

        // Vertex 2: (10, 10, 0)
        buffer.write(24, &10i32.to_le_bytes());
        buffer.write(28, &10i32.to_le_bytes());
        buffer.write(32, &0i32.to_le_bytes());

        // Vertex 3: (0, 10, 0)
        buffer.write(36, &0i32.to_le_bytes());
        buffer.write(40, &10i32.to_le_bytes());
        buffer.write(44, &0i32.to_le_bytes());
    }

    pos_att.set_identity_mapping();

    mesh.add_attribute(pos_att);

    // Add two triangles forming a quad
    mesh.add_face([PointIndex(0), PointIndex(1), PointIndex(2)]);
    mesh.add_face([PointIndex(0), PointIndex(2), PointIndex(3)]);

    // Create encoder
    let mut encoder = MeshEncoder::new();
    encoder.set_mesh(mesh);

    // Encode
    let options = EncoderOptions::default();
    let mut out_buffer = EncoderBuffer::new();

    let result = encoder.encode(&options, &mut out_buffer);

    assert!(result.is_ok(), "Encoding should succeed");

    // Check corner table was created
    assert!(
        encoder.corner_table().is_some(),
        "Corner table should be created"
    );

    let corner_table = encoder.corner_table().unwrap();
    assert_eq!(corner_table.num_faces(), 2);
    assert_eq!(corner_table.num_corners(), 6); // 2 faces * 3 corners
}

fn build_grid_mesh(grid: usize) -> Mesh {
    let mut mesh = Mesh::new();
    let num_points = grid * grid;
    let mut pos = PointAttribute::new();
    pos.init(
        GeometryAttributeType::Position,
        3,
        DataType::Float32,
        false,
        num_points,
    );
    let mut coords = Vec::with_capacity(num_points * 3);
    for y in 0..grid {
        for x in 0..grid {
            coords.push(x as f32);
            coords.push(y as f32);
            coords.push(((x * 3 + y * 5) % 11) as f32 * 0.1);
        }
    }
    pos.buffer_mut().update_f32s_le(0, &coords);
    pos.set_identity_mapping();
    mesh.add_attribute(pos);

    for y in 0..grid - 1 {
        for x in 0..grid - 1 {
            let p0 = (y * grid + x) as u32;
            let p1 = p0 + 1;
            let p2 = p0 + grid as u32;
            let p3 = p2 + 1;
            mesh.add_face([PointIndex(p0), PointIndex(p1), PointIndex(p2)]);
            mesh.add_face([PointIndex(p1), PointIndex(p3), PointIndex(p2)]);
        }
    }
    mesh
}

#[test]
fn sequential_compress_connectivity_roundtrips_and_shrinks_indices() {
    let mesh = build_grid_mesh(24); // 576 points, 1058 faces

    let mut raw_opts = EncoderOptions::new();
    raw_opts.set_encoding_method(0);
    // Keep unquantized Float32 positions so total remaining payload exceeds
    // C++ Draco's `3 * num_faces` sequential decoder threshold while the
    // connectivity section itself compresses cleanly.
    let mut raw_enc = MeshEncoder::new();
    raw_enc.set_mesh(mesh.clone());
    let mut raw_buf = EncoderBuffer::new();
    let raw_info = raw_enc.encode_with_info(&raw_opts, &mut raw_buf).unwrap();

    let mut comp_opts = raw_opts.clone();
    comp_opts.set_compress_connectivity(true);
    assert!(comp_opts.compress_connectivity());
    let mut comp_enc = MeshEncoder::new();
    comp_enc.set_mesh(mesh.clone());
    let mut comp_buf = EncoderBuffer::new();
    let comp_info = comp_enc
        .encode_with_info(&comp_opts, &mut comp_buf)
        .unwrap();

    assert!(
        comp_info.encode_stats.connectivity_bytes < raw_info.encode_stats.connectivity_bytes,
        "compressed sequential connectivity ({}) should be smaller than raw ({})",
        comp_info.encode_stats.connectivity_bytes,
        raw_info.encode_stats.connectivity_bytes,
    );
    assert_eq!(comp_info.traversal, None);

    // Header is 11 bytes ("DRACO" + major + minor + geom_type + method + u16 flags),
    // followed by varint(num_faces), varint(num_points), connectivity_method.
    let mut probe = DecoderBuffer::new(comp_buf.data());
    let header: [u8; 11] = probe.decode().unwrap();
    assert_eq!(&header[..5], b"DRACO");
    let decoded_faces: u64 = probe.decode_varint().unwrap();
    let decoded_points: u64 = probe.decode_varint().unwrap();
    let connectivity_method = probe.decode_u8().unwrap();
    assert_eq!(decoded_faces as usize, mesh.num_faces());
    assert_eq!(decoded_points as usize, mesh.num_points());
    assert_eq!(connectivity_method, 0);

    let mut dec_buf = DecoderBuffer::new(comp_buf.data());
    let mut decoded = Mesh::new();
    MeshDecoder::new()
        .decode(&mut dec_buf, &mut decoded)
        .unwrap();
    assert_eq!(decoded.num_faces(), mesh.num_faces());
    assert_eq!(decoded.num_points(), mesh.num_points());
    for f in 0..mesh.num_faces() {
        assert_eq!(
            decoded.face(FaceIndex(f as u32)),
            mesh.face(FaceIndex(f as u32))
        );
    }
}

#[test]
fn sequential_compress_connectivity_handles_empty_mesh() {
    let mut mesh = Mesh::new();
    let mut pos = PointAttribute::new();
    pos.init(
        GeometryAttributeType::Position,
        3,
        DataType::Float32,
        false,
        3,
    );
    pos.buffer_mut()
        .update_f32s_le(0, &[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0]);
    pos.set_identity_mapping();
    mesh.add_attribute(pos);

    let mut opts = EncoderOptions::new();
    opts.set_encoding_method(0);
    opts.set_compress_connectivity(true);
    let mut enc = MeshEncoder::new();
    enc.set_mesh(mesh);
    let mut buf = EncoderBuffer::new();
    enc.encode(&opts, &mut buf).unwrap();

    let mut dec_buf = DecoderBuffer::new(buf.data());
    let mut decoded = Mesh::new();
    MeshDecoder::new()
        .decode(&mut dec_buf, &mut decoded)
        .unwrap();
    assert_eq!(decoded.num_faces(), 0);
    assert_eq!(decoded.num_points(), 3);
}

#[test]
fn sequential_compress_connectivity_falls_back_to_raw_when_stream_would_be_unreadable() {
    // 3 vertices and 4096 repetitions of one triangle compress below both
    // C++ Draco's `3 * num_faces` threshold and Rust's 1-bit/symbol check.
    let mut mesh = Mesh::new();
    let mut pos = PointAttribute::new();
    pos.init(
        GeometryAttributeType::Position,
        3,
        DataType::Float32,
        false,
        3,
    );
    pos.buffer_mut()
        .update_f32s_le(0, &[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0]);
    pos.set_identity_mapping();
    mesh.add_attribute(pos);
    for _ in 0..4096 {
        mesh.add_face([PointIndex(0), PointIndex(1), PointIndex(2)]);
    }

    let mut opts = EncoderOptions::new();
    opts.set_encoding_method(0);
    opts.set_compress_connectivity(true);
    let mut enc = MeshEncoder::new();
    enc.set_mesh(mesh);
    let mut buf = EncoderBuffer::new();
    let info = enc.encode_with_info(&opts, &mut buf).unwrap();
    assert_eq!(info.encode_stats.total_bytes, buf.data().len());
    assert!(info.encode_stats.connectivity_bytes >= 4096 * 3);

    let mut probe = DecoderBuffer::new(buf.data());
    let _header: [u8; 11] = probe.decode().unwrap();
    let decoded_faces: u64 = probe.decode_varint().unwrap();
    let _decoded_points: u64 = probe.decode_varint().unwrap();
    let remaining_after_counts = probe.remaining_size();
    let connectivity_method = probe.decode_u8().unwrap();
    assert_eq!(decoded_faces, 4096);
    assert_eq!(connectivity_method, 1);
    assert!(remaining_after_counts >= 4096 * 3);

    let mut dec_buf = DecoderBuffer::new(buf.data());
    let mut decoded = Mesh::new();
    MeshDecoder::new()
        .decode(&mut dec_buf, &mut decoded)
        .unwrap();
    assert_eq!(decoded.num_faces(), 4096);
    assert_eq!(decoded.num_points(), 3);
}

#[test]
fn edgebreaker_method_overrides_speed_and_tiny_mesh_heuristics() {
    use draco_core::mesh_edgebreaker_encoder::EdgebreakerTraversal;

    // Large mesh (>= 1000 faces) at speed 0 defaults to Valence, but edgebreaker_method=0 forces Standard.
    let large = build_grid_mesh(24); // 1058 faces
    let mut std_opts = EncoderOptions::new();
    std_opts.set_global_int("encoding_speed", 0);
    std_opts.set_global_int("decoding_speed", 0);
    std_opts.set_attribute_quantization(0, 12);
    std_opts.set_edgebreaker_method(0);
    assert_eq!(std_opts.get_edgebreaker_method(), 0);

    let mut enc = MeshEncoder::new();
    enc.set_mesh(large.clone());
    let mut std_buf = EncoderBuffer::new();
    let std_info = enc.encode_with_info(&std_opts, &mut std_buf).unwrap();
    assert_eq!(std_info.traversal, Some(EdgebreakerTraversal::Standard));
    // Byte 11 is the EdgeBreaker traversal_decoder_type (0 = Standard, 2 = Valence).
    assert_eq!(std_buf.data()[11], 0);
    let mut dec_large = Mesh::new();
    MeshDecoder::new()
        .decode(&mut DecoderBuffer::new(std_buf.data()), &mut dec_large)
        .unwrap();
    assert_eq!(dec_large.num_faces(), large.num_faces());

    // Tiny mesh (< 1000 faces) at speed 8 defaults to Standard, but edgebreaker_method=2 forces Valence.
    let tiny = build_grid_mesh(3); // 8 faces
    let mut val_opts = EncoderOptions::new();
    val_opts.set_global_int("encoding_speed", 8);
    val_opts.set_global_int("decoding_speed", 8);
    val_opts.set_attribute_quantization(0, 12);
    val_opts.set_edgebreaker_method(2);
    assert_eq!(val_opts.get_edgebreaker_method(), 2);

    #[cfg(all(
        feature = "edgebreaker_valence_encode",
        feature = "edgebreaker_valence_decode"
    ))]
    {
        let mut enc = MeshEncoder::new();
        enc.set_mesh(tiny.clone());
        let mut val_buf = EncoderBuffer::new();
        let val_info = enc.encode_with_info(&val_opts, &mut val_buf).unwrap();
        assert_eq!(val_info.traversal, Some(EdgebreakerTraversal::Valence));
        assert_eq!(val_buf.data()[11], 2);
        let mut dec_tiny = Mesh::new();
        MeshDecoder::new()
            .decode(&mut DecoderBuffer::new(val_buf.data()), &mut dec_tiny)
            .unwrap();
        assert_eq!(dec_tiny.num_faces(), tiny.num_faces());

        // Single-face mesh with forced Valence (zero EdgeBreaker symbols).
        let mut single = Mesh::new();
        let mut pos = PointAttribute::new();
        pos.init(
            GeometryAttributeType::Position,
            3,
            DataType::Float32,
            false,
            3,
        );
        pos.buffer_mut()
            .update_f32s_le(0, &[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0]);
        pos.set_identity_mapping();
        single.add_attribute(pos);
        single.add_face([PointIndex(0), PointIndex(1), PointIndex(2)]);
        let mut enc = MeshEncoder::new();
        enc.set_mesh(single);
        let mut single_buf = EncoderBuffer::new();
        let single_info = enc.encode_with_info(&val_opts, &mut single_buf).unwrap();
        assert_eq!(single_info.traversal, Some(EdgebreakerTraversal::Valence));
        assert_eq!(single_buf.data()[11], 2);
        let mut dec_single = Mesh::new();
        MeshDecoder::new()
            .decode(&mut DecoderBuffer::new(single_buf.data()), &mut dec_single)
            .unwrap();
        assert_eq!(dec_single.num_faces(), 1);
    }
    #[cfg(not(feature = "edgebreaker_valence_encode"))]
    {
        let mut enc = MeshEncoder::new();
        enc.set_mesh(tiny);
        let mut val_buf = EncoderBuffer::new();
        let err = enc.encode(&val_opts, &mut val_buf).unwrap_err();
        assert_eq!(err.kind(), ErrorKind::UnsupportedFeature);
        assert!(val_buf.data().is_empty());
    }
}

#[cfg(feature = "legacy_bitstream_encode")]
#[test]
fn force_predictive_conflicts_with_explicit_edgebreaker_method() {
    let tiny = build_grid_mesh(2);
    let mut opts = EncoderOptions::new();
    opts.set_version(1, 2);
    opts.set_global_int("force_predictive_traversal", 1);
    opts.set_edgebreaker_method(0);

    let mut enc = MeshEncoder::new();
    enc.set_mesh(tiny);
    let mut buf = EncoderBuffer::new();
    let err = enc.encode(&opts, &mut buf).unwrap_err();
    assert_eq!(err.kind(), ErrorKind::InvalidParameter);
    assert!(buf.data().is_empty());
}
