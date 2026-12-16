// Comprehensive performance and correctness test for all encoding speeds

mod common;

use draco_core::decoder_buffer::DecoderBuffer;
use draco_core::draco_types::DataType;
use draco_core::encoder_buffer::EncoderBuffer;
use draco_core::geometry_attribute::{GeometryAttributeType, PointAttribute};
use draco_core::geometry_indices::{FaceIndex, PointIndex};
use draco_core::mesh::Mesh;
use draco_core::mesh_decoder::MeshDecoder;
use draco_core::mesh_encoder::MeshEncoder;
use draco_core::EncoderOptions;
use draco_cpp_test_bridge::bench;
use std::time::Instant;

fn create_grid_mesh_data(grid_size: usize) -> (Vec<f32>, Vec<u32>) {
    let num_points = grid_size * grid_size;
    let num_faces = (grid_size - 1) * (grid_size - 1) * 2;

    // Create positions
    let mut positions = Vec::with_capacity(num_points * 3);
    for y in 0..grid_size {
        for x in 0..grid_size {
            let px = x as f32;
            let py = y as f32;
            let pz = (x as f32 * 0.2).sin() * (y as f32 * 0.2).cos() * 2.0;
            positions.push(px);
            positions.push(py);
            positions.push(pz);
        }
    }

    // Create faces
    let mut faces = Vec::with_capacity(num_faces * 3);
    for y in 0..grid_size - 1 {
        for x in 0..grid_size - 1 {
            let p0 = (y * grid_size + x) as u32;
            let p1 = (y * grid_size + x + 1) as u32;
            let p2 = ((y + 1) * grid_size + x) as u32;
            let p3 = ((y + 1) * grid_size + x + 1) as u32;

            faces.push(p0);
            faces.push(p1);
            faces.push(p2);

            faces.push(p1);
            faces.push(p3);
            faces.push(p2);
        }
    }

    (positions, faces)
}

fn create_uv_sphere_data(lat_segments: usize, lon_segments: usize) -> (Vec<f32>, Vec<u32>) {
    assert!(lat_segments >= 2);
    assert!(lon_segments >= 3);

    let mut positions = Vec::with_capacity((1 + (lat_segments - 1) * lon_segments + 1) * 3);
    positions.extend_from_slice(&[0.0, 1.0, 0.0]);

    for lat in 1..lat_segments {
        let theta = std::f32::consts::PI * lat as f32 / lat_segments as f32;
        let y = theta.cos();
        let radius = theta.sin();
        for lon in 0..lon_segments {
            let phi = 2.0 * std::f32::consts::PI * lon as f32 / lon_segments as f32;
            positions.push(radius * phi.cos());
            positions.push(y);
            positions.push(radius * phi.sin());
        }
    }

    let bottom = (positions.len() / 3) as u32;
    positions.extend_from_slice(&[0.0, -1.0, 0.0]);

    let ring = |lat_ring: usize, lon: usize| -> u32 {
        1 + ((lat_ring - 1) * lon_segments + lon % lon_segments) as u32
    };

    let mut faces =
        Vec::with_capacity((lon_segments * 2 + (lat_segments - 2) * lon_segments * 2) * 3);

    for lon in 0..lon_segments {
        faces.extend_from_slice(&[0, ring(1, lon + 1), ring(1, lon)]);
    }

    for lat in 1..lat_segments - 1 {
        for lon in 0..lon_segments {
            let a = ring(lat, lon);
            let b = ring(lat, lon + 1);
            let c = ring(lat + 1, lon);
            let d = ring(lat + 1, lon + 1);
            faces.extend_from_slice(&[a, b, c]);
            faces.extend_from_slice(&[b, d, c]);
        }
    }

    for lon in 0..lon_segments {
        faces.extend_from_slice(&[
            ring(lat_segments - 1, lon),
            ring(lat_segments - 1, lon + 1),
            bottom,
        ]);
    }

    (positions, faces)
}

fn create_subdivided_cube_data(subdivisions: usize) -> (Vec<f32>, Vec<u32>) {
    assert!(subdivisions >= 1);

    let mut positions = Vec::with_capacity(6 * (subdivisions + 1) * (subdivisions + 1) * 3);
    let mut faces = Vec::with_capacity(6 * subdivisions * subdivisions * 2 * 3);

    let mut add_face = |axis: usize, sign: f32| {
        let base = (positions.len() / 3) as u32;
        for v in 0..=subdivisions {
            for u in 0..=subdivisions {
                let a = -1.0 + 2.0 * u as f32 / subdivisions as f32;
                let b = -1.0 + 2.0 * v as f32 / subdivisions as f32;
                let p = match axis {
                    0 => [sign, b, if sign > 0.0 { -a } else { a }],
                    1 => [a, sign, if sign > 0.0 { b } else { -b }],
                    _ => [if sign > 0.0 { a } else { -a }, b, sign],
                };
                positions.extend_from_slice(&p);
            }
        }

        let row = subdivisions + 1;
        for v in 0..subdivisions {
            for u in 0..subdivisions {
                let p0 = base + (v * row + u) as u32;
                let p1 = base + (v * row + u + 1) as u32;
                let p2 = base + ((v + 1) * row + u) as u32;
                let p3 = base + ((v + 1) * row + u + 1) as u32;
                faces.extend_from_slice(&[p0, p1, p2]);
                faces.extend_from_slice(&[p1, p3, p2]);
            }
        }
    };

    add_face(0, 1.0);
    add_face(0, -1.0);
    add_face(1, 1.0);
    add_face(1, -1.0);
    add_face(2, 1.0);
    add_face(2, -1.0);

    (positions, faces)
}

fn create_mesh_from_data(positions: &[f32], faces: &[u32]) -> Mesh {
    let num_points = positions.len() / 3;
    let num_faces = faces.len() / 3;

    let mut mesh = Mesh::new();
    mesh.set_num_points(num_points);
    mesh.set_num_faces(num_faces);

    let mut pos_attr = PointAttribute::new();
    pos_attr.init(
        GeometryAttributeType::Position,
        3,
        DataType::Float32,
        false,
        num_points,
    );

    for i in 0..num_points {
        let offset = i * 3 * 4;
        pos_attr
            .buffer_mut()
            .update(&positions[i * 3].to_le_bytes(), Some(offset));
        pos_attr
            .buffer_mut()
            .update(&positions[i * 3 + 1].to_le_bytes(), Some(offset + 4));
        pos_attr
            .buffer_mut()
            .update(&positions[i * 3 + 2].to_le_bytes(), Some(offset + 8));
    }
    mesh.add_attribute(pos_attr);

    for i in 0..num_faces {
        mesh.set_face(
            FaceIndex(i as u32),
            [
                PointIndex(faces[i * 3]),
                PointIndex(faces[i * 3 + 1]),
                PointIndex(faces[i * 3 + 2]),
            ],
        );
    }

    mesh
}

/// Times encode and decode of one mesh at every speed, C++ against Rust, and
/// records a row for each. Correctness comes first and untimed: one encode
/// per side for the byte count, one decode per side for the shape.
fn measure_mesh(label: &str, positions: &[f32], faces: &[u32]) {
    let mesh = create_mesh_from_data(positions, faces);
    println!(
        "\nMesh: {label} ({} points, {} faces)",
        positions.len() / 3,
        faces.len() / 3
    );
    println!(
        "{:>5} {:>8} {:>10} {:>10} {:>16} {:>10} {:>10} {:>16} {:>4}",
        "Speed",
        "Bytes",
        "C++ enc",
        "Rust enc",
        "Enc x [range]",
        "C++ dec",
        "Rust dec",
        "Dec x [range]",
        "OK"
    );

    for speed in 0..=10 {
        let mut options = EncoderOptions::new();
        options.set_global_int("encoding_speed", speed);
        options.set_global_int("decoding_speed", speed);
        options.set_attribute_int(0, "quantization_bits", 10);

        let encode_rust = || {
            let mut encoder = MeshEncoder::new();
            encoder.set_mesh(mesh.clone());
            let mut buffer = EncoderBuffer::new();
            encoder
                .encode(&options, &mut buffer)
                .expect("Rust encode failed");
            buffer.data().to_vec()
        };
        let rust_data = encode_rust();
        let Some(cpp_once) =
            draco_cpp_test_bridge::benchmark_cpp_encode(positions, faces, speed, speed, 10, 1)
        else {
            println!("{speed:>5} {:>8} C++ encode FAILED", rust_data.len());
            continue;
        };
        let size_match = cpp_once.output_size == rust_data.len();
        let Some(cpp_shape) = draco_cpp_test_bridge::profile_cpp_decode(&rust_data, 1) else {
            println!("{speed:>5} {:>8} C++ decode FAILED", rust_data.len());
            continue;
        };
        let mut decoded = Mesh::new();
        MeshDecoder::new()
            .decode(&mut DecoderBuffer::new(&rust_data), &mut decoded)
            .expect("Rust decode failed");
        let shapes_match = decoded.num_points() == cpp_shape.num_points as usize
            && decoded.num_faces() == cpp_shape.num_faces as usize;

        // Both profilers time the codec call alone; the mesh clone and the
        // C++ mesh construction stay outside the timed regions.
        let encode = bench::paired(
            bench::ROUNDS,
            bench::MIN_BATCH_US,
            |k| {
                draco_cpp_test_bridge::benchmark_cpp_encode(positions, faces, speed, speed, 10, k)
                    .map(|r| r.avg_time_ns as f64 / 1e3)
            },
            |k| {
                bench::per_run_us(k, || {
                    let mut encoder = MeshEncoder::new();
                    encoder.set_mesh(mesh.clone());
                    let mut buffer = EncoderBuffer::new();
                    let start = Instant::now();
                    let result = encoder.encode(&options, &mut buffer);
                    let elapsed = start.elapsed().as_secs_f64();
                    result.expect("Rust encode failed");
                    elapsed
                })
            },
        );
        let decode = bench::paired(
            bench::ROUNDS,
            bench::MIN_BATCH_US,
            |k| {
                draco_cpp_test_bridge::profile_cpp_decode(&rust_data, k)
                    .map(|r| r.decode_time_ns as f64 / 1e3)
            },
            |k| {
                bench::per_run_us(k, || {
                    // As in the C++ profiler, the decoder and its buffer are
                    // built before the clock and the mesh dropped after it.
                    let mut decoder = MeshDecoder::new();
                    let mut buffer = DecoderBuffer::new(&rust_data);
                    let mut out = Mesh::new();
                    let start = Instant::now();
                    let result = decoder.decode(&mut buffer, &mut out);
                    let elapsed = start.elapsed().as_secs_f64();
                    result.expect("Rust decode failed");
                    elapsed
                })
            },
        );
        let (Some(encode), Some(decode)) = (encode, decode) else {
            println!("{speed:>5} {:>8} C++ profile FAILED", rust_data.len());
            continue;
        };

        let range = |p: &bench::Paired| {
            format!(
                "{:.2}x [{:.2}..{:.2}]",
                p.ratio(),
                p.round_ratio.q1,
                p.round_ratio.q3
            )
        };
        println!(
            "{speed:>5} {:>8} {:>10.1} {:>10.1} {:>16} {:>10.1} {:>10.1} {:>16} {:>4}",
            rust_data.len(),
            encode.cpp.median,
            encode.rust.median,
            range(&encode),
            decode.cpp.median,
            decode.rust.median,
            range(&decode),
            if size_match && shapes_match {
                "ok"
            } else {
                "DIFF"
            }
        );
        for (operation, paired) in [("encode", encode), ("decode", decode)] {
            draco_cpp_test_bridge::perf_record::record(
                "encode_decode_matrix",
                vec![
                    ("mesh", label.into()),
                    ("operation", operation.into()),
                    ("speed", speed.into()),
                    ("cpp_us", paired.cpp.median.into()),
                    ("rust_us", paired.rust.median.into()),
                    ("ratio_lo", paired.round_ratio.q1.into()),
                    ("ratio_hi", paired.round_ratio.q3.into()),
                    ("ratio_mid", paired.round_ratio.median.into()),
                    ("bytes_match", size_match.into()),
                    ("shapes_match", shapes_match.into()),
                ],
            );
        }
    }
}

fn print_notes() {
    println!("\nNotes:");
    println!(
        "  • Each figure is the median of {} alternating C++/Rust rounds; a round",
        bench::ROUNDS
    );
    println!(
        "    times a batch of at least {} us and reports one call's share of it.",
        bench::MIN_BATCH_US
    );
    println!(
        "  • x = C++ time over Rust time; the range is the middle half of the rounds' own ratios."
    );
    println!("  • OK requires matching encoded byte size and decoded point/face counts.\n");
}

#[test]
fn bench_encode_decode_matrix() {
    common::disable_noisy_debug_env();
    if !draco_cpp_test_bridge::is_available() {
        eprintln!("SKIPPING: C++ test bridge not available");
        return;
    }
    let (major, minor, revision) = draco_cpp_test_bridge::cpp_version();
    println!("\n=== Encode/decode matrix, C++ Draco {major}.{minor}.{revision} vs Rust ===");
    let (positions, faces) = create_grid_mesh_data(100);
    measure_mesh("grid 100x100", &positions, &faces);
    print_notes();
}

#[test]
fn bench_generated_encode_decode_matrix() {
    common::disable_noisy_debug_env();
    if !draco_cpp_test_bridge::is_available() {
        eprintln!("SKIPPING: C++ test bridge not available");
        return;
    }
    println!("\n=== Generated meshes, C++ vs Rust ===");
    for (label, (positions, faces)) in [
        ("sphere 24x48", create_uv_sphere_data(24, 48)),
        ("cube subdiv20", create_subdivided_cube_data(20)),
    ] {
        measure_mesh(label, &positions, &faces);
    }
    print_notes();
}
