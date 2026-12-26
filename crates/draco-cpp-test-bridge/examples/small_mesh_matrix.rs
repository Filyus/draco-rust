//! Small meshes against C++ Draco, over quantization and speed.
//!
//! A glTF scene is full of meshes of a few hundred faces, and what they cost is
//! not what a large mesh costs scaled down: a symbol table over a 16-bit
//! alphabet is a fixed price that a large mesh spreads over its faces and a
//! small one does not. The other harnesses start where that price no longer
//! shows.
//!
//! Position-only wavy grids. Both encoders start from the same mesh and both
//! decoders read the same stream; the codec call alone is inside the clock.
//!
//! ```sh
//! cargo run --release --manifest-path crates/Cargo.toml \
//!   -p draco-cpp-test-bridge --example small_mesh_matrix
//! ```

use draco_core::decoder_buffer::DecoderBuffer;
use draco_core::encoder_buffer::EncoderBuffer;
use draco_core::encoder_options::EncoderOptions;
use draco_core::mesh::Mesh;
use draco_core::mesh_decoder::MeshDecoder;
use draco_core::mesh_encoder::MeshEncoder;
use draco_cpp_test_bridge::{
    bench, encode_cpp_mesh, profile_cpp_decode, profile_cpp_reencode_mesh,
};
use std::time::Instant;

/// Vertices along a side: 8 to 722 faces.
const SIDES: [usize; 6] = [3, 5, 8, 12, 15, 20];
const QUANTIZATION: [i32; 4] = [8, 11, 14, 16];
const SPEEDS: [i32; 5] = [0, 1, 5, 7, 10];
/// A cell is cheap and there are 120 of them.
const ROUNDS: usize = 8;
const MIN_BATCH_US: f64 = 1000.0;

fn grid(side: usize) -> (Vec<f32>, Vec<u32>) {
    let mut positions = Vec::new();
    let mut faces = Vec::new();
    for y in 0..side {
        for x in 0..side {
            let (u, v) = (x as f32, y as f32);
            positions.extend([
                u + (v * 1.7).sin() * 0.2,
                v,
                (u * 0.9).sin() * (v * 0.6).cos() * 2.0,
            ]);
        }
    }
    for y in 0..side - 1 {
        for x in 0..side - 1 {
            let a = (y * side + x) as u32;
            let c = a + side as u32;
            faces.extend([a, a + 1, c, a + 1, c + 1, c]);
        }
    }
    (positions, faces)
}

fn decode(stream: &[u8]) -> (Mesh, f64) {
    let mut decoder = MeshDecoder::new();
    let mut buffer = DecoderBuffer::new(stream);
    let mut mesh = Mesh::new();
    let start = Instant::now();
    decoder.decode(&mut buffer, &mut mesh).expect("decode");
    (mesh, start.elapsed().as_secs_f64())
}

fn encode(mesh: &Mesh, options: &EncoderOptions) -> (usize, f64) {
    let mut encoder = MeshEncoder::new();
    encoder.set_mesh(mesh.clone());
    let mut buffer = EncoderBuffer::new();
    let start = Instant::now();
    encoder.encode(options, &mut buffer).expect("encode");
    (buffer.data().len(), start.elapsed().as_secs_f64())
}

fn main() {
    println!("microseconds, medians of alternating rounds; above 1x favours Rust\n");
    println!(
        "| faces | bits | speed | C++ encode | Rust encode |  | C++ decode | Rust decode |  |"
    );
    println!("| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |");
    for side in SIDES {
        let (positions, faces) = grid(side);
        for bits in QUANTIZATION {
            for speed in SPEEDS {
                let stream = encode_cpp_mesh(&positions, &faces, speed, speed, bits)
                    .expect("the C++ bridge is required");
                let (mesh, _) = decode(&stream);
                let mut options = EncoderOptions::new();
                options.set_global_int("encoding_speed", speed);
                options.set_global_int("decoding_speed", speed);
                options.set_attribute_int(0, "quantization_bits", bits);
                let cpp_once = profile_cpp_reencode_mesh(&stream, speed, speed, bits, 1)
                    .expect("C++ re-encode");
                assert_eq!(
                    cpp_once.output_size,
                    encode(&mesh, &options).0,
                    "{} faces, {bits} bits, speed {speed}: not the same encode",
                    faces.len() / 3
                );

                let enc = bench::paired(
                    ROUNDS,
                    MIN_BATCH_US,
                    |k| {
                        profile_cpp_reencode_mesh(&stream, speed, speed, bits, k)
                            .map(|run| run.encode_time_ns as f64 / 1e3)
                    },
                    |k| bench::per_run_us(k, || encode(&mesh, &options).1),
                )
                .expect("encode rounds");
                let dec = bench::paired(
                    ROUNDS,
                    MIN_BATCH_US,
                    |k| profile_cpp_decode(&stream, k).map(|run| run.decode_time_ns as f64 / 1e3),
                    |k| bench::per_run_us(k, || decode(&stream).1),
                )
                .expect("decode rounds");
                println!(
                    "| {} | {bits} | {speed} | `{:.1}` | `{:.1}` | `{:.2}x` | `{:.1}` | `{:.1}` | `{:.2}x` |",
                    faces.len() / 3,
                    enc.cpp.median,
                    enc.rust.median,
                    enc.ratio(),
                    dec.cpp.median,
                    dec.rust.median,
                    dec.ratio(),
                );
            }
        }
    }
}
