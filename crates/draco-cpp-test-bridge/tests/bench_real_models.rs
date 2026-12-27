//! Encode-then-decode timing on real models, C++ Draco vs this port.
//!
//! Every mesh here comes from an actual asset rather than a generator, and the
//! stream that gets decoded is one this benchmark produced a moment earlier at
//! Draco's default settings. That matters: the `.drc` files carried in testdata
//! were written by assorted encoder versions at assorted settings, so timing a
//! decode against them measures the fixtures as much as the decoder. Encoding
//! first pins the settings, and lets the same run report compression as well.
//!
//! ```sh
//! cargo test --manifest-path crates/Cargo.toml -p draco-cpp-test-bridge \
//!   --test bench_real_models --release -- --nocapture
//! ```
mod common;

use draco_core::decoder_buffer::DecoderBuffer;
use draco_core::encoder_buffer::EncoderBuffer;
use draco_core::encoder_options::EncoderOptions;
use draco_core::geometry_attribute::GeometryAttributeType;
use draco_core::mesh::Mesh;
use draco_core::mesh_decoder::MeshDecoder;
use draco_core::mesh_encoder::MeshEncoder;
use draco_cpp_test_bridge::bench;
use std::path::{Path, PathBuf};
use std::time::Instant;

/// Draco's own default speed, called out in the output so the numbers a caller
/// gets without tuning anything are easy to find in the matrix.
const DEFAULT_SPEED: i32 = 5;
const QUANTIZATION: i32 = 10;

fn testdata_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .map(|p| p.join("testdata"))
        .expect("testdata directory")
}

struct Model {
    label: &'static str,
    path: &'static [&'static str],
}

/// Real assets, largest first, and every one of them tracked in the repository
/// so this benchmark reproduces for anyone who clones it. Tiny fixtures are
/// deliberately absent: below a few thousand faces the timings are dominated by
/// fixed setup and say nothing about either implementation's geometry work.
const MODELS: &[Model] = &[
    Model {
        label: "Stanford bunny",
        path: &["bun_zipper.ply"],
    },
    Model {
        label: "bunny (drc)",
        path: &["bunny_cpp_standard.drc"],
    },
    Model {
        label: "car",
        path: &["car.drc"],
    },
    Model {
        label: "lamp",
        path: &["lamp_cpp_std.drc"],
    },
];

/// The model as a `.drc` for both sides to decode as setup, so that both
/// encode the same mesh. A `.drc` is taken as it is. A PLY goes through the
/// sequential coder with nothing quantized, which keeps its values and the
/// order of its points and faces.
fn source_stream(path: &Path) -> Option<Vec<u8>> {
    if path.extension()? == "drc" {
        return std::fs::read(path).ok();
    }
    let mesh = draco_io::ply_reader::PlyReader::open(path)
        .ok()?
        .read_mesh()
        .ok()?;
    let mut options = EncoderOptions::new();
    options.set_encoding_method(0);
    options.set_global_int("encoding_speed", 10);
    options.set_global_int("decoding_speed", 10);
    encode_rust(&mesh, &options)
}

fn decode_rust(stream: &[u8]) -> Option<Mesh> {
    let mut mesh = Mesh::new();
    MeshDecoder::new()
        .decode(&mut DecoderBuffer::new(stream), &mut mesh)
        .ok()?;
    Some(mesh)
}

/// Quantizes the position attribute, found by name: it is not always
/// attribute 0 (in `car.drc` that is the normal), and the C++ profiler
/// quantizes POSITION alone.
fn options(mesh: &Mesh, speed: i32) -> EncoderOptions {
    let position = mesh.named_attribute_id(GeometryAttributeType::Position);
    assert!(position >= 0, "the model has no position attribute");
    let mut options = EncoderOptions::new();
    options.set_global_int("encoding_speed", speed);
    options.set_global_int("decoding_speed", speed);
    options.set_attribute_int(position, "quantization_bits", QUANTIZATION);
    options
}

fn encode_rust(mesh: &Mesh, options: &EncoderOptions) -> Option<Vec<u8>> {
    let mut encoder = MeshEncoder::new();
    encoder.set_mesh(mesh.clone());
    let mut buffer = EncoderBuffer::new();
    encoder.encode(options, &mut buffer).ok()?;
    Some(buffer.data().to_vec())
}

#[test]
fn bench_real_models() {
    common::disable_noisy_debug_env();
    if common::skip_if_cpp_bridge_unavailable() {
        return;
    }

    println!("\n=== Real Models: compress, then decompress ===\n");
    println!(
        "{QUANTIZATION}-bit position quantization; median of {} alternating C++/Rust \
         rounds of batches of at least {} us. Speed {DEFAULT_SPEED} is Draco's default.\n",
        bench::ROUNDS,
        bench::MIN_BATCH_US
    );

    let base = testdata_dir();
    let mut measured = 0;

    for model in MODELS {
        let mut path = base.clone();
        for segment in model.path {
            path = path.join(segment);
        }
        let source = source_stream(&path);
        let Some((source, mesh)) = source.and_then(|s| decode_rust(&s).map(|mesh| (s, mesh)))
        else {
            println!("{}: unreadable, skipped\n", model.label);
            continue;
        };
        let faces = mesh.num_faces();
        if faces == 0 {
            continue;
        }

        println!(
            "{} -- {} faces, {} points",
            model.label,
            faces,
            mesh.num_points()
        );
        println!(
            "{:>6}{:>11}{:>11}{:>9}{:>11}{:>11}{:>9}{:>11}",
            "speed", "enc C++", "enc Rust", "ratio", "dec C++", "dec Rust", "ratio", "size"
        );

        for speed in 0..=10 {
            // Compress once up front at this speed. Both decoders are handed
            // this stream; both encoders start from `source`.
            let opts = options(&mesh, speed);
            let Some(stream) = encode_rust(&mesh, &opts) else {
                println!("{speed:>6}   rust encode failed");
                continue;
            };
            let Some(cpp_once) = draco_cpp_test_bridge::profile_cpp_reencode_mesh(
                &source,
                speed,
                speed,
                QUANTIZATION,
                1,
            ) else {
                println!("{speed:>6}   cpp encode failed");
                continue;
            };
            assert_eq!(
                cpp_once.output_hash,
                draco_cpp_test_bridge::stream_hash(&stream),
                "{} at speed {speed}: the two sides did not do the same encode",
                model.label
            );

            // Each side times the codec call only. The mesh is cloned outside
            // the Rust timed region for the same reason the C++ profiler
            // decodes its input outside its own -- neither is the work being
            // compared -- and the C++ figures are what its profiler reports
            // for itself, so crossing the FFI is not charged to it either.
            let Some(enc) = bench::paired(
                bench::ROUNDS,
                bench::MIN_BATCH_US,
                |k| {
                    draco_cpp_test_bridge::profile_cpp_reencode_mesh(
                        &source,
                        speed,
                        speed,
                        QUANTIZATION,
                        k,
                    )
                    .map(|r| r.encode_time_ns as f64 / 1e3)
                },
                |k| {
                    bench::per_run_us(k, || {
                        let mut encoder = MeshEncoder::new();
                        encoder.set_mesh(mesh.clone());
                        let mut buffer = EncoderBuffer::new();
                        let t = Instant::now();
                        let result = encoder.encode(&opts, &mut buffer);
                        let elapsed = t.elapsed().as_secs_f64();
                        result.expect("Rust encode failed");
                        elapsed
                    })
                },
            ) else {
                println!("{speed:>6}   cpp encode profile unavailable");
                continue;
            };
            let Some(dec) = bench::paired(
                bench::ROUNDS,
                bench::MIN_BATCH_US,
                |k| {
                    draco_cpp_test_bridge::profile_cpp_decode(&stream, k)
                        .map(|r| r.decode_time_ns as f64 / 1e3)
                },
                |k| {
                    bench::per_run_us(k, || {
                        // As in the C++ profiler, the decoder and its buffer
                        // are built before the clock and the mesh dropped after.
                        let mut decoder = MeshDecoder::new();
                        let mut buffer = DecoderBuffer::new(&stream);
                        let mut out = Mesh::new();
                        let t = Instant::now();
                        let result = decoder.decode(&mut buffer, &mut out);
                        let elapsed = t.elapsed().as_secs_f64();
                        result.expect("Rust decode failed");
                        elapsed
                    })
                },
            ) else {
                println!("{speed:>6}   cpp decode profile unavailable");
                continue;
            };
            let (enc_cpp, enc_rust) = (enc.cpp.median, enc.rust.median);
            let (dec_cpp, dec_rust) = (dec.cpp.median, dec.rust.median);

            let mark = if speed == DEFAULT_SPEED {
                " <- default"
            } else {
                ""
            };
            println!(
                "{:>6}{:>10.2}ms{:>10.2}ms{:>8.1}x{:>10.2}ms{:>10.2}ms{:>8.1}x{:>10}B{}",
                speed,
                enc_cpp / 1000.0,
                enc_rust / 1000.0,
                enc.ratio(),
                dec_cpp / 1000.0,
                dec_rust / 1000.0,
                dec.ratio(),
                stream.len(),
                mark,
            );
            draco_cpp_test_bridge::perf_record::record(
                "real_models",
                vec![
                    ("model", model.label.into()),
                    ("faces", faces.into()),
                    ("speed", speed.into()),
                    ("enc_cpp_us", enc_cpp.into()),
                    ("enc_rust_us", enc_rust.into()),
                    ("dec_cpp_us", dec_cpp.into()),
                    ("dec_rust_us", dec_rust.into()),
                    ("enc_ratio_lo", enc.round_ratio.q1.into()),
                    ("enc_ratio_hi", enc.round_ratio.q3.into()),
                    ("enc_ratio_mid", enc.round_ratio.median.into()),
                    ("dec_ratio_lo", dec.round_ratio.q1.into()),
                    ("dec_ratio_hi", dec.round_ratio.q3.into()),
                    ("dec_ratio_mid", dec.round_ratio.median.into()),
                    ("bytes", stream.len().into()),
                ],
            );
            measured += 1;
        }
        println!();
    }

    assert!(measured > 0, "no real model could be measured");
}
