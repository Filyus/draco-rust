#![cfg(feature = "decoder")]

use draco_core::{DecodeLimits, ErrorKind, MeshDecoder};

fn check_cut(bytes: &[u8], context: &str) {
    let err = MeshDecoder::new()
        .decode_bytes(bytes, DecodeLimits::default())
        .expect_err("short input");
    assert_eq!(err.kind(), ErrorKind::Buffer, "{err}");
    assert!(err.message().contains(context), "{err}");
    #[cfg(feature = "point_cloud_decode")]
    if bytes[7] == 0 {
        let err = draco_core::PointCloudDecoder::new()
            .decode_bytes(bytes, DecodeLimits::default())
            .expect_err("short input");
        assert_eq!(err.kind(), ErrorKind::Buffer, "{err}");
        assert!(err.message().contains(context), "{err}");
    }
}

#[test]
fn short_flags_keep_the_read_error() {
    for geometry in [0, 1] {
        let mut bytes = b"DRACO\x02\x02\0\0\0".to_vec();
        bytes[7] = geometry;
        check_cut(&bytes[..9], "flags");
        check_cut(&bytes, "flags");
    }
}

#[test]
fn short_metadata_keeps_the_read_error() {
    check_cut(b"DRACO\x02\x02\0\0\0\x80", "metadata");
}

#[test]
fn edgebreaker_distinguishes_missing_and_invalid_traversal_types() {
    let mut bytes = b"DRACO\x02\x02\x01\x01\0\0".to_vec();
    check_cut(&bytes, "traversal decoder type");
    bytes.push(3);
    let err = MeshDecoder::new()
        .decode_bytes(&bytes, DecodeLimits::default())
        .expect_err("invalid traversal type");
    assert_eq!(err.kind(), ErrorKind::General);
    bytes.pop();
    bytes.extend_from_slice(&[0, 3, 1]);
    check_cut(&bytes, "attribute data count");
}

#[cfg(feature = "legacy_bitstream_decode")]
#[test]
fn short_legacy_counts_keep_the_read_error() {
    let mut bytes = b"DRACO\x01\x01\x01\x01\0\0\0".to_vec();
    for field in ["num_new_vertices", "num_encoded_vertices", "num_faces"] {
        check_cut(&bytes, field);
        bytes.extend_from_slice(&0u32.to_le_bytes());
    }
}
