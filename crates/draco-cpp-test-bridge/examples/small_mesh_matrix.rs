//! Small meshes against C++ Draco, over quantization and speed.
//!
//! A glTF scene is full of meshes of a few hundred faces, and what they cost is
//! not what a large mesh costs scaled down: a symbol table over a 16-bit
//! alphabet is a fixed price that a large mesh spreads over its faces and a
//! small one does not. The other harnesses start where that price no longer
//! shows.
//!
//! Wavy grids: position-only over the quantization, then with normals and
//! texture coordinates, as glTF meshes come. Both encoders start from the same mesh and both
//! decoders read the same stream; the codec call alone is inside the clock.
//!
//! ```sh
//! cargo run --release --manifest-path crates/Cargo.toml \
//!   -p draco-cpp-test-bridge --example small_mesh_matrix
//! ```

use draco_core::decoder_buffer::DecoderBuffer;
use draco_core::encoder_buffer::EncoderBuffer;
use draco_core::encoder_options::EncoderOptions;
use draco_core::geometry_attribute::GeometryAttributeType;
use draco_core::mesh::Mesh;
use draco_core::mesh_decoder::MeshDecoder;
use draco_core::mesh_encoder::MeshEncoder;
use draco_cpp_test_bridge::{
    bench, encode_cpp_mesh_attributed, profile_cpp_decode, profile_cpp_reencode_mesh_quantized,
    stream_hash, CppMeshAttributes,
};
use std::time::Instant;

/// Vertices along a side: 8 to 722 faces.
const SIDES: [usize; 6] = [3, 5, 8, 12, 15, 20];
/// Bits of positions, normals and texture coordinates; zero is an attribute
/// the mesh does not have. Past 18 bits symbols can no longer take the raw
/// coder, yet C++ still counts them in a table over the alphabet to choose.
const POSITION_ONLY: [[i32; 3]; 6] = [
    [8, 0, 0],
    [11, 0, 0],
    [14, 0, 0],
    [16, 0, 0],
    [18, 0, 0],
    [22, 0, 0],
];
/// The defaults of gltf-pipeline and of glTF Transform, a finer one, and one
/// past the 20 position bits up to which texture coordinates are predicted from
/// positions at the slow speeds.
const WITH_ATTRIBUTES: [[i32; 3]; 4] = [[11, 8, 10], [14, 10, 12], [16, 12, 14], [22, 12, 14]];
const SPEEDS: [i32; 5] = [0, 1, 5, 7, 10];
/// A cell is cheap and there are 300 of them.
const ROUNDS: usize = 8;
const MIN_BATCH_US: f64 = 1000.0;

struct Grid {
    positions: Vec<f32>,
    normals: Vec<f32>,
    uvs: Vec<f32>,
    faces: Vec<u32>,
}

fn grid(side: usize) -> Grid {
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut uvs = Vec::new();
    let mut faces = Vec::new();
    for y in 0..side {
        for x in 0..side {
            let (u, v) = (x as f32, y as f32);
            positions.extend([
                u + (v * 1.7).sin() * 0.2,
                v,
                (u * 0.9).sin() * (v * 0.6).cos() * 2.0,
            ]);
            let slope = [
                -1.8 * (u * 0.9).cos() * (v * 0.6).cos(),
                1.2 * (u * 0.9).sin() * (v * 0.6).sin(),
                1.0,
            ];
            let length = slope.iter().map(|x| x * x).sum::<f32>().sqrt();
            normals.extend(slope.map(|x| x / length));
            uvs.extend([u / side as f32, v / side as f32 + (u * 0.7).sin() * 0.02]);
        }
    }
    for y in 0..side - 1 {
        for x in 0..side - 1 {
            let a = (y * side + x) as u32;
            let c = a + side as u32;
            faces.extend([a, a + 1, c, a + 1, c + 1, c]);
        }
    }
    Grid {
        positions,
        normals,
        uvs,
        faces,
    }
}

fn decode(stream: &[u8]) -> (Mesh, f64) {
    let mut decoder = MeshDecoder::new();
    let mut buffer = DecoderBuffer::new(stream);
    let mut mesh = Mesh::new();
    let start = Instant::now();
    decoder.decode(&mut buffer, &mut mesh).expect("decode");
    (mesh, start.elapsed().as_secs_f64())
}

fn encode(mesh: &Mesh, options: &EncoderOptions) -> (u64, f64) {
    let mut encoder = MeshEncoder::new();
    encoder.set_mesh(mesh.clone());
    let mut buffer = EncoderBuffer::new();
    let start = Instant::now();
    encoder.encode(options, &mut buffer).expect("encode");
    let elapsed = start.elapsed().as_secs_f64();
    (stream_hash(buffer.data()), elapsed)
}

fn table(title: &str, quantizations: &[[i32; 3]]) {
    println!("{title}\n");
    println!(
        "| faces | bits | speed | C++ encode | Rust encode |  | C++ decode | Rust decode |  |"
    );
    println!("| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |");
    for side in SIDES {
        let grid = grid(side);
        let num_faces = grid.faces.len() / 3;
        for &bits in quantizations {
            let [position_bits, normal_bits, uv_bits] = bits;
            let label = if normal_bits == 0 {
                position_bits.to_string()
            } else {
                format!("{position_bits}/{normal_bits}/{uv_bits}")
            };
            for speed in SPEEDS {
                let attributes = CppMeshAttributes {
                    normals: (normal_bits > 0).then_some(&grid.normals[..]),
                    uvs: (uv_bits > 0).then_some(&grid.uvs[..]),
                    normal_bits,
                    uv_bits,
                    ..Default::default()
                };
                let stream = encode_cpp_mesh_attributed(
                    &grid.positions,
                    &grid.faces,
                    attributes,
                    speed,
                    speed,
                    position_bits,
                    None,
                )
                .expect("the C++ bridge is required");
                let (mesh, _) = decode(&stream);
                let mut options = EncoderOptions::new();
                options.set_global_int("encoding_speed", speed);
                options.set_global_int("decoding_speed", speed);
                for id in 0..mesh.num_attributes() {
                    let bits = match mesh.attribute(id).attribute_type() {
                        GeometryAttributeType::Position => position_bits,
                        GeometryAttributeType::Normal => normal_bits,
                        _ => uv_bits,
                    };
                    options.set_attribute_int(id, "quantization_bits", bits);
                }
                let reencode_cpp =
                    |k| profile_cpp_reencode_mesh_quantized(&stream, speed, speed, bits, k);
                assert_eq!(
                    reencode_cpp(1).expect("C++ re-encode").output_hash,
                    encode(&mesh, &options).0,
                    "{num_faces} faces, {label} bits, speed {speed}: not the same bytes",
                );

                let enc = bench::paired(
                    ROUNDS,
                    MIN_BATCH_US,
                    |k| reencode_cpp(k).map(|run| run.encode_time_ns as f64 / 1e3),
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
                    "| {num_faces} | {label} | {speed} | `{:.1}` | `{:.1}` | `{:.2}x` | `{:.1}` | `{:.1}` | `{:.2}x` |",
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
    println!();
}

fn main() {
    println!("microseconds, medians of alternating rounds; above 1x favours Rust\n");
    table("Position only, by position bits", &POSITION_ONLY);
    table(
        "With normals and texture coordinates, by position/normal/texture bits",
        &WITH_ATTRIBUTES,
    );
}
