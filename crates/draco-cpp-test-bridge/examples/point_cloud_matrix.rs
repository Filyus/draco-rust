//! Point-cloud encode and decode timings, both implementations, one process,
//! interleaved -- the point-cloud counterpart of `model_matrix`.
//!
//! There is no point-cloud corpus here, so the clouds are generated,
//! deterministically from their shape and size: points scattered over a
//! height field (`surface`, the shape a scan has) and through a box
//! (`volume`), each with POSITION alone and with an 8-bit RGB color beside
//! it. Each is coded sequentially at speed 5 and through the kd-tree at
//! speeds 0, 5 and 8, POSITION quantized to 14 bits.
//!
//! The timed regions match the C++ shim's: `EncodePointCloudToBuffer` and
//! `DecodePointCloudFromBuffer` alone, with the encoder, its options, the
//! buffers and the cloud copy `set_point_cloud` takes built outside the clock.
//! Both sides start from the same lossless stream of the generated cloud and
//! decode it as setup, so each encodes the same cloud, and both decode the
//! stream the Rust side wrote. The bytes the two sides write are compared
//! whole, and the point counts both decoders return checked, on one untimed
//! call per side before the timing.
//!
//! Each cell is [`bench::paired_at_least`]: `<rounds>` rounds that alternate which side
//! goes first, each timing a batch of at least `<iters>` calls (scaled to the
//! cloud size) and at least [`bench::MIN_BATCH_US`], after a warm-up call per
//! side.
//!
//! ```text
//! DRACO_CPP_BUILD_DIR=... cargo run --release -p draco-cpp-test-bridge \
//!   --example point_cloud_matrix -- <rounds> <iters at 200,000 points>
//! ```
use draco_core::decoder_buffer::DecoderBuffer;
use draco_core::draco_types::DataType;
use draco_core::encoder_buffer::EncoderBuffer;
use draco_core::encoder_options::EncoderOptions;
use draco_core::geometry_attribute::{GeometryAttributeType, PointAttribute};
use draco_core::point_cloud::PointCloud;
use draco_core::point_cloud_decoder::PointCloudDecoder;
use draco_core::point_cloud_encoder::PointCloudEncoder;
use draco_cpp_test_bridge::bench;
use std::time::Instant;

const SIZES: [usize; 2] = [20_000, 200_000];
const QP: i32 = 14;
/// `(name, Draco method, speed)`: 0 is sequential, 1 the kd-tree.
const CODERS: [(&str, i32, i32); 4] = [
    ("sequential", 0, 5),
    ("kd-tree", 1, 0),
    ("kd-tree", 1, 5),
    ("kd-tree", 1, 8),
];

struct Xorshift(u64);

impl Xorshift {
    /// Uniform in `[0, 1)`.
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }
}

/// A cloud of `points` in a 10-unit square or cube, with an optional color
/// that follows position plus a little noise, as a scan's would.
fn build(shape: &str, color: bool, points: usize) -> PointCloud {
    let mut random = Xorshift(0x9e37_79b9_7f4a_7c15 ^ points as u64);
    let mut positions = Vec::with_capacity(points * 12);
    let mut colors = Vec::with_capacity(points * 3);
    for _ in 0..points {
        let x = random.next() * 10.0;
        let y = random.next() * 10.0;
        let z = match shape {
            "surface" => {
                (x * 0.7).sin() * 1.5 + (y * 1.3).cos() * 0.8 + (random.next() - 0.5) * 0.02
            }
            _ => random.next() * 10.0,
        };
        for value in [x, y, z] {
            positions.extend_from_slice(&value.to_le_bytes());
        }
        for value in [x, y, z + 2.5] {
            let noise = (random.next() * 8.0) as u8;
            colors.push(((value * 25.0) as u8).wrapping_add(noise));
        }
    }

    let mut cloud = PointCloud::new();
    cloud.set_num_points(points);
    let mut position = PointAttribute::new();
    position.init(
        GeometryAttributeType::Position,
        3,
        DataType::Float32,
        false,
        points,
    );
    position.buffer_mut().write(0, &positions);
    cloud.add_attribute(position);
    if color {
        let mut rgb = PointAttribute::new();
        rgb.init(
            GeometryAttributeType::Color,
            3,
            DataType::Uint8,
            true,
            points,
        );
        rgb.buffer_mut().write(0, &colors);
        cloud.add_attribute(rgb);
    }
    cloud
}

fn options(cloud: &PointCloud, method: i32, speed: i32, qp: i32) -> EncoderOptions {
    let mut options = EncoderOptions::new();
    options.set_encoding_method(method);
    options.set_global_int("encoding_speed", speed);
    options.set_global_int("decoding_speed", speed);
    if qp > 0 {
        let position = cloud.named_attribute_id(GeometryAttributeType::Position);
        options.set_attribute_int(position, "quantization_bits", qp);
    }
    options
}

fn encode(cloud: &PointCloud, options: &EncoderOptions) -> Vec<u8> {
    let mut encoder = PointCloudEncoder::new();
    encoder.set_point_cloud(cloud.clone());
    let mut buffer = EncoderBuffer::new();
    encoder.encode(options, &mut buffer).expect("encode");
    buffer.data().to_vec()
}

fn decode(stream: &[u8]) -> PointCloud {
    let mut cloud = PointCloud::new();
    PointCloudDecoder::new()
        .decode(&mut DecoderBuffer::new(stream), &mut cloud)
        .expect("decode");
    cloud
}

/// The mean nanoseconds of `iters` encodes, and the last one's bytes.
fn rust_encode_ns(cloud: &PointCloud, options: &EncoderOptions, iters: u32) -> (f64, Vec<u8>) {
    let mut total = 0f64;
    let mut out = Vec::new();
    for _ in 0..iters {
        let mut encoder = PointCloudEncoder::new();
        encoder.set_point_cloud(cloud.clone());
        let mut buffer = EncoderBuffer::new();
        let start = Instant::now();
        encoder.encode(options, &mut buffer).expect("encode");
        total += start.elapsed().as_secs_f64();
        out = buffer.data().to_vec();
    }
    (total * 1e9 / f64::from(iters), out)
}

/// The mean nanoseconds of `iters` decodes, and the decoded point count.
fn rust_decode_ns(stream: &[u8], iters: u32) -> (f64, usize) {
    let mut total = 0f64;
    let mut points = 0;
    for _ in 0..iters {
        let mut buffer = DecoderBuffer::new(stream);
        let mut cloud = PointCloud::new();
        let mut decoder = PointCloudDecoder::new();
        let start = Instant::now();
        decoder.decode(&mut buffer, &mut cloud).expect("decode");
        total += start.elapsed().as_secs_f64();
        points = cloud.num_points();
    }
    (total * 1e9 / f64::from(iters), points)
}

fn main() {
    let mut args = std::env::args().skip(1);
    let rounds: usize = args.next().expect("rounds").parse().expect("rounds");
    let base_iters: u32 = args.next().expect("iters").parse().expect("iters");

    println!(
        "position quantization {QP} bits, median of {rounds} alternating rounds, microseconds"
    );
    println!(
        "{:<8} {:<9} {:>7} {:<10} {:>5} {:>9} {:>10} {:>10} {:>6} {:>10} {:>10} {:>6}",
        "shape",
        "attrs",
        "points",
        "coder",
        "speed",
        "bytes",
        "cpp enc",
        "rust enc",
        "enc x",
        "cpp dec",
        "rust dec",
        "dec x"
    );

    for shape in ["surface", "volume"] {
        for (attributes, color) in [("position", false), ("pos+rgb", true)] {
            for points in SIZES {
                let iters = (base_iters * (200_000 / points) as u32).max(1);
                let generated = build(shape, color, points);
                let source = encode(&generated, &options(&generated, 0, 10, 0));
                let cloud = decode(&source);
                assert_eq!(cloud.num_points(), points, "the lossless stream");

                for (coder, method, speed) in CODERS {
                    let encoder_options = options(&cloud, method, speed, QP);
                    let (_, cpp_bytes) = draco_cpp_test_bridge::profile_cpp_point_cloud_encode(
                        &source, method, speed, QP, 1,
                    )
                    .expect("C++ point-cloud encode");
                    let (_, rust_bytes) = rust_encode_ns(&cloud, &encoder_options, 1);
                    let (_, decoded) =
                        draco_cpp_test_bridge::profile_cpp_point_cloud_decode(&rust_bytes, 1)
                            .expect("C++ point-cloud decode");
                    assert_eq!(decoded as usize, points, "C++ decoded point count");
                    let (_, decoded) = rust_decode_ns(&rust_bytes, 1);
                    assert_eq!(decoded, points, "Rust decoded point count");

                    let enc = bench::paired_at_least(
                        rounds,
                        bench::MIN_BATCH_US,
                        iters,
                        |k| {
                            draco_cpp_test_bridge::profile_cpp_point_cloud_encode(
                                &source, method, speed, QP, k,
                            )
                            .map(|(ns, _)| ns / 1e3)
                        },
                        |k| rust_encode_ns(&cloud, &encoder_options, k).0 / 1e3,
                    )
                    .expect("C++ point-cloud encode");
                    let dec = bench::paired_at_least(
                        rounds,
                        bench::MIN_BATCH_US,
                        iters,
                        |k| {
                            draco_cpp_test_bridge::profile_cpp_point_cloud_decode(&rust_bytes, k)
                                .map(|(ns, _)| ns / 1e3)
                        },
                        |k| rust_decode_ns(&rust_bytes, k).0 / 1e3,
                    )
                    .expect("C++ point-cloud decode");
                    let (ce, re) = (enc.cpp, enc.rust);
                    let (cd, rd) = (dec.cpp, dec.rust);
                    let bytes_match = cpp_bytes == rust_bytes;
                    println!(
                        "{shape:<8} {attributes:<9} {points:>7} {coder:<10} {speed:>5} {:>9} {:>10.1} {:>10.1} {:>5.2}x {:>10.1} {:>10.1} {:>5.2}x{}",
                        rust_bytes.len(),
                        ce.median,
                        re.median,
                        enc.ratio(),
                        cd.median,
                        rd.median,
                        dec.ratio(),
                        if bytes_match {
                            String::new()
                        } else {
                            format!("  C++ wrote {} bytes, not the same", cpp_bytes.len())
                        }
                    );
                    draco_cpp_test_bridge::perf_record::record(
                        "point_cloud_matrix",
                        vec![
                            ("shape", shape.into()),
                            ("attributes", attributes.into()),
                            ("points", points.into()),
                            ("coder", coder.into()),
                            ("speed", speed.into()),
                            ("qp", QP.into()),
                            ("cpp_enc_us", ce.median.into()),
                            ("cpp_enc_min", ce.min.into()),
                            ("cpp_enc_max", ce.max.into()),
                            ("rust_enc_us", re.median.into()),
                            ("rust_enc_min", re.min.into()),
                            ("rust_enc_max", re.max.into()),
                            ("cpp_dec_us", cd.median.into()),
                            ("cpp_dec_min", cd.min.into()),
                            ("cpp_dec_max", cd.max.into()),
                            ("rust_dec_us", rd.median.into()),
                            ("rust_dec_min", rd.min.into()),
                            ("rust_dec_max", rd.max.into()),
                            ("enc_ratio_lo", enc.round_ratio.q1.into()),
                            ("enc_ratio_hi", enc.round_ratio.q3.into()),
                            ("enc_ratio_mid", enc.round_ratio.median.into()),
                            ("dec_ratio_lo", dec.round_ratio.q1.into()),
                            ("dec_ratio_hi", dec.round_ratio.q3.into()),
                            ("dec_ratio_mid", dec.round_ratio.median.into()),
                            ("cpp_bytes", cpp_bytes.len().into()),
                            ("rust_bytes", rust_bytes.len().into()),
                            ("bytes_match", bytes_match.into()),
                        ],
                    );
                }
            }
        }
    }
}
