//! Compress and decompress timings for named models, both implementations, one
//! process, interleaved.
//!
//! Each cell is [`bench::paired_at_least`]: `<rounds>` rounds that alternate which side
//! goes first, each timing a batch of at least `<iters>` calls and at least
//! [`bench::MIN_BATCH_US`], after a warm-up call per side.
//!
//! The timed regions are matched to the C++ shim's on purpose, because that is
//! where a comparison like this usually goes wrong. `draco_profile_reencode_mesh`
//! brackets `EncodeMeshToBuffer` alone -- the encoder, its options and the output
//! buffer are constructed outside the clock -- and `draco_profile_decode`
//! brackets `DecodeMeshFromBuffer` alone. The Rust side below does the same,
//! which in particular means the `Mesh` clone that `set_mesh` needs is paid
//! outside the timer: C++ hands its encoder a `const Mesh&` and never copies,
//! so timing the copy here would charge one side for work the other does not do.
//!
//! Both sides start from the same `.drc`: C++ decodes it internally as setup,
//! and the mesh that decode produces is what this hands the Rust encoder. The
//! decode column then times both on the same bytes.
//!
//! A model is a `.drc`, an `.obj`, or `grid:N`: an `N` x `N` vertex height
//! field generated here, position only, so a mesh of a chosen point count
//! needs no file. `--table=<name>` first records the rows under that table
//! instead of `model_matrix`.
//!
//! ```text
//! DRACO_CPP_BUILD_DIR=... cargo run --release -p draco-cpp-test-bridge \
//!   --example model_matrix -- [--table=<name>] <rounds> <iters> <speed> <qp> \
//!   <name=file.drc|file.obj|grid:N>...
//! ```
use draco_core::decoder_buffer::DecoderBuffer;
use draco_core::encoder_buffer::EncoderBuffer;
use draco_core::mesh::Mesh;
use draco_core::mesh_decoder::MeshDecoder;
use draco_core::mesh_encoder::MeshEncoder;
use draco_core::EncoderOptions;
use draco_cpp_test_bridge::bench;

fn options(mesh: &Mesh, speed: i32, qp: i32) -> EncoderOptions {
    let mut options = EncoderOptions::new();
    options.set_global_int("encoding_speed", speed);
    options.set_global_int("decoding_speed", speed);
    // The *position* attribute, by name rather than by index, which is what the
    // C++ shim's `SetAttributeQuantization(POSITION, ...)` means. Attribute 0 is
    // not always position -- in `car.drc` it is the normal -- and quantizing the
    // wrong one is a difference between the two sides rather than a setting.
    // Anything but position is left unquantized on both sides.
    let position =
        mesh.named_attribute_id(draco_core::geometry_attribute::GeometryAttributeType::Position);
    assert!(position >= 0, "the model has no position attribute");
    options.set_attribute_int(position, "quantization_bits", qp);
    options
}

fn decode_mesh(bytes: &[u8]) -> Mesh {
    let mut buffer = DecoderBuffer::new(bytes);
    let mut mesh = Mesh::new();
    MeshDecoder::new()
        .decode(&mut buffer, &mut mesh)
        .expect("decode");
    mesh
}

/// An `n` x `n` vertex height field, two triangles a cell. Deterministic, so
/// a run names its mesh by `n` alone.
fn grid_mesh(n: usize) -> Mesh {
    use draco_core::draco_types::DataType;
    use draco_core::geometry_attribute::{GeometryAttributeType, PointAttribute};
    use draco_core::geometry_indices::PointIndex;

    assert!(n >= 2, "a grid needs at least 2 x 2 vertices");
    let mut position = PointAttribute::new();
    position.init(
        GeometryAttributeType::Position,
        3,
        DataType::Float32,
        false,
        n * n,
    );
    let mut coords = Vec::with_capacity(n * n * 3);
    for y in 0..n {
        for x in 0..n {
            let (fx, fy) = (x as f32, y as f32);
            coords.extend_from_slice(&[fx, fy, (fx * 0.05).sin() * (fy * 0.07).cos() * 8.0]);
        }
    }
    position.buffer_mut().update_f32s_le(0, &coords);
    position.set_identity_mapping();

    let mut mesh = Mesh::new();
    mesh.set_num_points(n * n);
    mesh.add_attribute(position);
    for y in 0..n - 1 {
        for x in 0..n - 1 {
            let a = (y * n + x) as u32;
            let (b, c, d) = (a + 1, a + n as u32, a + n as u32 + 1);
            mesh.add_face([PointIndex(a), PointIndex(b), PointIndex(c)]);
            mesh.add_face([PointIndex(b), PointIndex(d), PointIndex(c)]);
        }
    }
    mesh
}

/// One `.drc` for the model, whatever it arrived as.
fn source_stream(path: &str, speed: i32, qp: i32) -> Vec<u8> {
    let mesh = if let Some(n) = path.strip_prefix("grid:") {
        grid_mesh(n.parse().expect("grid:N takes a vertex count per side"))
    } else {
        let bytes = std::fs::read(path).unwrap_or_else(|e| panic!("read {path}: {e}"));
        if path.ends_with(".drc") {
            return bytes;
        }
        draco_io::obj_reader::ObjReader::read_from_bytes(&bytes).expect("parse obj")
    };
    let encoder_options = options(&mesh, speed, qp);
    let mut encoder = MeshEncoder::new();
    encoder.set_mesh(mesh);
    let mut buffer = EncoderBuffer::new();
    encoder
        .encode(&encoder_options, &mut buffer)
        .expect("encode obj");
    buffer.data().to_vec()
}

fn rust_encode_us(mesh: &Mesh, options: &EncoderOptions, iters: u32) -> (f64, Vec<u8>) {
    let mut total = 0f64;
    let mut out = Vec::new();
    for _ in 0..iters {
        // Setup, outside the clock, mirroring the shim.
        let mut encoder = MeshEncoder::new();
        encoder.set_mesh(mesh.clone());
        let mut buffer = EncoderBuffer::new();
        let start = std::time::Instant::now();
        encoder.encode(options, &mut buffer).expect("encode");
        total += start.elapsed().as_secs_f64();
        out = buffer.data().to_vec();
    }
    (total * 1e6 / f64::from(iters), out)
}

fn rust_decode_us(stream: &[u8], iters: u32) -> f64 {
    let mut total = 0f64;
    for _ in 0..iters {
        let mut buffer = DecoderBuffer::new(stream);
        let mut mesh = Mesh::new();
        let mut decoder = MeshDecoder::new();
        let start = std::time::Instant::now();
        decoder.decode(&mut buffer, &mut mesh).expect("decode");
        total += start.elapsed().as_secs_f64();
    }
    total * 1e6 / f64::from(iters)
}

fn main() {
    let mut args = std::env::args().skip(1).peekable();
    let table = match args.peek().and_then(|arg| arg.strip_prefix("--table=")) {
        Some(name) => {
            let name = name.to_owned();
            args.next();
            name
        }
        None => "model_matrix".to_owned(),
    };
    let rounds: usize = args.next().expect("rounds").parse().expect("rounds");
    let iters: u32 = args.next().expect("iters").parse().expect("iters");
    let speed: i32 = args.next().expect("speed").parse().expect("speed");
    let qp: i32 = args.next().expect("qp").parse().expect("qp");
    let models: Vec<String> = args.collect();
    assert!(!models.is_empty(), "give at least one name=path");

    println!(
        "speed {speed}, position quantization {qp} bits, {rounds} alternating rounds of \
         at least {iters} calls and {} us",
        bench::MIN_BATCH_US
    );
    println!(
        "{:<8} {:>7} {:>9} {:>11} {:>11} {:>7} {:>11} {:>11} {:>7}",
        "model",
        "faces",
        "bytes",
        "cpp enc us",
        "rust enc us",
        "enc x",
        "cpp dec us",
        "rust dec us",
        "dec x"
    );

    for model in &models {
        let (name, path) = model.split_once('=').expect("name=path");
        let source = source_stream(path, speed, qp);
        let mesh = decode_mesh(&source);
        let encoder_options = options(&mesh, speed, qp);

        // The byte counts come from one untimed call per side.
        let (_, rust_bytes) = rust_encode_us(&mesh, &encoder_options, 1);
        let cpp_bytes =
            draco_cpp_test_bridge::profile_cpp_reencode_mesh(&source, speed, speed, qp, 1)
                .expect("C++ re-encode")
                .output_size;
        let enc = bench::paired_at_least(
            rounds,
            bench::MIN_BATCH_US,
            iters,
            |k| {
                draco_cpp_test_bridge::profile_cpp_reencode_mesh(&source, speed, speed, qp, k)
                    .map(|r| r.encode_time_ns as f64 / 1e3)
            },
            |k| rust_encode_us(&mesh, &encoder_options, k).0,
        )
        .expect("C++ re-encode");
        let dec = bench::paired_at_least(
            rounds,
            bench::MIN_BATCH_US,
            iters,
            |k| {
                draco_cpp_test_bridge::profile_cpp_decode(&rust_bytes, k)
                    .map(|r| r.decode_time_ns as f64 / 1e3)
            },
            |k| rust_decode_us(&rust_bytes, k),
        )
        .expect("C++ decode");

        // The profiler returns only a length. Check the actual bytes outside
        // the timed rounds for the position-only sequential grids.
        if speed == 10 && path.starts_with("grid:") {
            let positions: Vec<_> = mesh
                .attribute(0)
                .buffer()
                .data()
                .as_chunks::<4>()
                .0
                .iter()
                .map(|&v| f32::from_le_bytes(v))
                .collect();
            let faces: Vec<_> = mesh.faces().as_flattened().iter().map(|p| p.0).collect();
            let cpp = draco_cpp_test_bridge::encode_cpp_mesh_sequential(
                &positions, &faces, speed, speed, qp, false,
            )
            .expect("C++ sequential grid encode");
            assert!(cpp == rust_bytes, "{name}: sequential grid bytes differ");
        }

        let (ce, re) = (enc.cpp.median, enc.rust.median);
        let (cd, rd) = (dec.cpp.median, dec.rust.median);
        println!(
            "{:<8} {:>7} {:>9} {:>11.1} {:>11.1} {:>6.2}x {:>11.1} {:>11.1} {:>6.2}x",
            name,
            mesh.num_faces(),
            rust_bytes.len(),
            ce,
            re,
            enc.ratio(),
            cd,
            rd,
            dec.ratio()
        );
        println!(
            "         round ratios, middle half: enc {:.2}..{:.2}, dec {:.2}..{:.2}; cpp wrote {} bytes, rust {}",
            enc.round_ratio.q1,
            enc.round_ratio.q3,
            dec.round_ratio.q1,
            dec.round_ratio.q3,
            cpp_bytes,
            rust_bytes.len()
        );
        draco_cpp_test_bridge::perf_record::record(
            &table,
            vec![
                ("model", name.into()),
                ("points", mesh.num_points().into()),
                ("faces", mesh.num_faces().into()),
                ("speed", speed.into()),
                ("qp", qp.into()),
                ("cpp_enc_us", ce.into()),
                ("cpp_enc_min", enc.cpp.min.into()),
                ("cpp_enc_max", enc.cpp.max.into()),
                ("rust_enc_us", re.into()),
                ("rust_enc_min", enc.rust.min.into()),
                ("rust_enc_max", enc.rust.max.into()),
                ("cpp_dec_us", cd.into()),
                ("cpp_dec_min", dec.cpp.min.into()),
                ("cpp_dec_max", dec.cpp.max.into()),
                ("rust_dec_us", rd.into()),
                ("rust_dec_min", dec.rust.min.into()),
                ("rust_dec_max", dec.rust.max.into()),
                ("enc_ratio_lo", enc.round_ratio.q1.into()),
                ("enc_ratio_hi", enc.round_ratio.q3.into()),
                ("enc_ratio_mid", enc.round_ratio.median.into()),
                ("dec_ratio_lo", dec.round_ratio.q1.into()),
                ("dec_ratio_hi", dec.round_ratio.q3.into()),
                ("dec_ratio_mid", dec.round_ratio.median.into()),
                ("cpp_bytes", cpp_bytes.into()),
                ("rust_bytes", rust_bytes.len().into()),
            ],
        );
    }
}
