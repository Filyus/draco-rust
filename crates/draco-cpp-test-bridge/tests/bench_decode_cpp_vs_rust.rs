use draco_core::decoder_buffer::DecoderBuffer;
use draco_core::mesh::Mesh;
use draco_core::mesh_decoder::MeshDecoder;
use draco_cpp_test_bridge::bench;
use std::hint::black_box;
use std::time::{Duration, Instant};

mod common;

fn create_test_mesh_data(grid_size: usize) -> (Vec<f32>, Vec<u32>) {
    let num_points = grid_size * grid_size;
    let num_faces = (grid_size - 1) * (grid_size - 1) * 2;

    let mut positions = Vec::with_capacity(num_points * 3);
    for y in 0..grid_size {
        for x in 0..grid_size {
            positions.push(x as f32);
            positions.push(y as f32);
            positions.push((x as f32 * 0.2).sin() * (y as f32 * 0.2).cos() * 2.0);
        }
    }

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

/// Microseconds per Rust decode over `k` decodes. As in the C++ profiler, the
/// decoder and its buffer are built, and the mesh dropped, outside the clock.
fn rust_decode_us(encoded: &[u8], k: u32) -> f64 {
    let mut elapsed = Duration::ZERO;
    for _ in 0..k {
        let mut buffer = DecoderBuffer::new(encoded);
        let mut mesh = Mesh::new();
        let mut decoder = MeshDecoder::new();
        let start = Instant::now();
        let result = decoder.decode(&mut buffer, &mut mesh);
        elapsed += start.elapsed();
        result.expect("Rust decode failed");
        black_box(&mesh);
    }
    elapsed.as_secs_f64() * 1e6 / f64::from(k)
}

fn winner(speedup: f64) -> &'static str {
    if speedup >= 1.0 {
        "Rust"
    } else {
        "C++"
    }
}

#[test]
fn bench_decode_cpp_vs_rust() {
    common::disable_noisy_debug_env();
    if common::skip_if_cpp_bridge_unavailable() {
        return;
    }

    println!("\nComparing C++ vs Rust decode performance on C++-encoded grids");
    println!(
        "{:>7} {:>5} {:>10} {:>7} {:>8} {:>10} {:>10} {:>20} {:>7}",
        "Grid",
        "Speed",
        "Bytes",
        "Points",
        "Faces",
        "C++ µs",
        "Rust µs",
        "Speedup [range]",
        "Winner"
    );
    println!("{}", "-".repeat(92));

    for grid_size in [20, 50, 100] {
        let (positions, faces) = create_test_mesh_data(grid_size);
        let num_faces = (grid_size - 1) * (grid_size - 1) * 2;
        let mut grid_rust_us = 0.0;
        let mut grid_cpp_us = 0.0;

        for speed in [0, 1, 5, 10] {
            let encoded =
                draco_cpp_test_bridge::encode_cpp_mesh(&positions, &faces, speed, speed, 10)
                    .expect("C++ encode failed");

            let mut mesh = Mesh::new();
            MeshDecoder::new()
                .decode(&mut DecoderBuffer::new(&encoded), &mut mesh)
                .expect("Rust decode failed");
            let cpp_shape =
                draco_cpp_test_bridge::profile_cpp_decode(&encoded, 1).expect("C++ decode failed");
            assert_eq!(mesh.num_points(), cpp_shape.num_points as usize);
            assert_eq!(mesh.num_faces(), cpp_shape.num_faces as usize);

            let timing = bench::paired(
                bench::ROUNDS,
                bench::MIN_BATCH_US,
                |k| {
                    draco_cpp_test_bridge::profile_cpp_decode(&encoded, k)
                        .map(|r| r.decode_time_ns as f64 / 1e3)
                },
                |k| rust_decode_us(&encoded, k),
            )
            .expect("C++ benchmark decode failed");
            let speedup = timing.ratio();
            grid_cpp_us += timing.cpp.median;
            grid_rust_us += timing.rust.median;

            println!(
                "{:>7} {:>5} {:>10} {:>7} {:>8} {:>10.1} {:>10.1} {:>20} {:>7}",
                format!("{grid_size}x{grid_size}"),
                speed,
                encoded.len(),
                mesh.num_points(),
                num_faces,
                timing.cpp.median,
                timing.rust.median,
                format!(
                    "{speedup:.2}x [{:.2}..{:.2}]",
                    timing.round_ratio.q1, timing.round_ratio.q3
                ),
                winner(speedup)
            );
            draco_cpp_test_bridge::perf_record::record(
                "grid_decode",
                vec![
                    ("grid", grid_size.into()),
                    ("faces", num_faces.into()),
                    ("speed", speed.into()),
                    ("cpp_us", timing.cpp.median.into()),
                    ("rust_us", timing.rust.median.into()),
                    ("ratio_mid", timing.round_ratio.median.into()),
                    ("ratio_lo", timing.round_ratio.q1.into()),
                    ("ratio_hi", timing.round_ratio.q3.into()),
                ],
            );
        }
        draco_cpp_test_bridge::perf_record::record(
            "grid_decode_total",
            vec![
                ("grid", grid_size.into()),
                ("faces", num_faces.into()),
                ("cpp_us", grid_cpp_us.into()),
                ("rust_us", grid_rust_us.into()),
            ],
        );

        let speedup = grid_cpp_us / grid_rust_us;
        println!(
            "{:>7} {:>5} {:>10} {:>7} {:>8} {:>10.1} {:>10.1} {:>20} {:>7}",
            format!("{grid_size}x{grid_size}"),
            "all",
            "-",
            grid_size * grid_size,
            num_faces,
            grid_cpp_us,
            grid_rust_us,
            format!("{speedup:.2}x"),
            winner(speedup)
        );
        println!("{}", "-".repeat(92));
    }

    println!("Notes:");
    println!("  Speedup = C++ / Rust; values above 1.0 mean Rust was faster.");
    println!("  Median of alternating rounds; the range is the middle half of the rounds' ratios.");
}
