//! Public KD-tree timings for small clouds, repeated points and narrow rows.
//! Run in release mode. Each time is the median of seven batches in ns per
//! call, including input cloning on encode and output drop on both paths.
//! Compare hashes across builds to catch changes in stream or point order.
//! Pass `--order` to repeat the one-bit case before and after other widths.
//! Add `--warm-heap` to exercise the two 48 KiB allocations before the
//! first codec call. Compare with a fresh process without that flag.
//! With `--reuse`, keep the encoder and its input across calls. Each call
//! still creates a fresh output buffer. Compare the same mode across builds.
use draco_core::{
    decoder_buffer::DecoderBuffer,
    draco_types::DataType,
    encoder_buffer::EncoderBuffer,
    encoder_options::EncoderOptions,
    geometry_attribute::{GeometryAttributeType, PointAttribute},
    point_cloud::PointCloud,
    point_cloud_decoder::PointCloudDecoder,
    point_cloud_encoder::PointCloudEncoder,
};
use std::{hint::black_box, time::Instant};

// Match the input clone and PointDVector for 4096 Uint32 XYZ points.
// Both buffers must be live together and touched. On Windows the heap
// can decommit their pages on free early in a run and retain them later.
// Keep this control independent of the codec and out of the timed loop.
fn warm_heap() {
    const BYTES: usize = 4096 * 3 * size_of::<u32>();
    for _ in 0..16_384 {
        let input = black_box(vec![1u8; BYTES]);
        let points = black_box(vec![2u8; BYTES]);
        drop(black_box((input, points)));
    }
}

fn main() {
    let mut order = false;
    let mut warm = false;
    let mut reuse = false;
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--order" => order = true,
            "--warm-heap" => warm = true,
            "--reuse" => reuse = true,
            _ => panic!("expected --order, --warm-heap or --reuse, got {arg}"),
        }
    }
    if warm {
        warm_heap();
    }
    println!("dim points bits encoded_hash decoded_hash encode_ns decode_ns");
    let matrix = [
        (3, 1, 12),
        (3, 16, 12),
        (3, 4096, 0),
        (3, 4096, 1),
        (3, 4096, 2),
        (3, 4096, 12),
        (3, 65_536, 0),
        (3, 65_536, 1),
        (3, 65_536, 2),
        (3, 65_536, 12),
        (1, 4096, 12),
        (2, 4096, 12),
    ];
    let reordered = [(3, 4096, 1), (3, 4096, 0), (3, 4096, 2), (3, 4096, 1)];
    let cases = if order {
        reordered.as_slice()
    } else {
        matrix.as_slice()
    };
    for &(dim, n, bits) in cases {
        let mut cloud = PointCloud::new();
        cloud.set_num_points(n);
        let mut a = PointAttribute::new();
        a.init(
            if dim == 3 {
                GeometryAttributeType::Position
            } else {
                GeometryAttributeType::Generic
            },
            dim,
            DataType::Uint32,
            false,
            n,
        );
        let mut s = 37u32;
        for x in a.buffer_mut().data_mut().as_chunks_mut::<4>().0 {
            s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            *x = ((s >> 8) & ((1 << bits) - 1)).to_le_bytes();
        }
        cloud.add_attribute(a);
        let mut options = EncoderOptions::new();
        options.set_encoding_method(1);
        options.set_compression_level(10);
        let mut encoder = PointCloudEncoder::new();
        if reuse {
            encoder.set_scratch_capacity_limit(usize::MAX);
            encoder.set_point_cloud(cloud.clone());
        }
        let mut enc = || {
            let mut b = EncoderBuffer::new();
            if reuse {
                encoder.encode(&options, &mut b).unwrap();
            } else {
                let mut e = PointCloudEncoder::new();
                e.set_point_cloud(cloud.clone());
                e.encode(&options, &mut b).unwrap();
            }
            b
        };
        let b = enc();
        assert_eq!(b.data()[8], 1);
        assert_eq!(enc().data(), b.data());
        let dec = || {
            let mut q = PointCloud::new();
            PointCloudDecoder::new()
                .decode(&mut DecoderBuffer::new(b.data()), &mut q)
                .unwrap();
            q
        };
        let hash = |d: &[u8]| {
            d.iter()
                .fold(0u64, |h, x| h.wrapping_mul(131) ^ u64::from(*x))
        };
        let h = hash(b.data());
        let v = hash(dec().attribute(0).buffer().data());
        let it = 500_000 / (n + 64);
        let mut encode_ns = vec![];
        let mut decode_ns = vec![];
        for _ in 0..7 {
            let t = Instant::now();
            for _ in 0..it {
                black_box(enc());
            }
            encode_ns.push(t.elapsed().as_nanos() / it as u128);
            let t = Instant::now();
            for _ in 0..it {
                black_box(dec());
            }
            decode_ns.push(t.elapsed().as_nanos() / it as u128);
        }
        encode_ns.sort_unstable();
        decode_ns.sort_unstable();
        println!(
            "{dim} {n} {bits} {h:x} {v:x} {} {}",
            encode_ns[3], decode_ns[3]
        );
    }
}
