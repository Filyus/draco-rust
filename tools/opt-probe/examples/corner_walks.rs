//! Run from the repository root. Speed 10 is the sequential decode control.
use draco_core::{
    decoder_buffer::DecoderBuffer,
    draco_types::DataType,
    encoder_buffer::EncoderBuffer,
    encoder_options::EncoderOptions,
    geometry_attribute::{GeometryAttributeType, PointAttribute},
    geometry_indices::PointIndex,
    mesh::Mesh,
    mesh_decoder::MeshDecoder,
    mesh_encoder::MeshEncoder,
};
use std::{hint::black_box, time::Instant};

fn decode(bytes: &[u8]) -> Mesh {
    let mut mesh = Mesh::new();
    MeshDecoder::new()
        .decode(&mut DecoderBuffer::new(bytes), &mut mesh)
        .unwrap();
    mesh
}

fn synthetic(components: bool) -> Mesh {
    let mut mesh = Mesh::new();
    let n = 8192;
    let points = if components { n * 4 } else { n + 1 };
    mesh.set_num_points(points);
    let mut pos = PointAttribute::new();
    pos.init(
        GeometryAttributeType::Position,
        3,
        DataType::Float32,
        false,
        points,
    );
    for (i, dst) in pos.buffer_mut().data_mut().chunks_exact_mut(12).enumerate() {
        for (out, x) in dst.chunks_exact_mut(4).zip([i % 127, i / 127, i % 5]) {
            out.copy_from_slice(&(x as f32).to_le_bytes());
        }
    }
    mesh.add_attribute(pos);
    for i in 0..n as u32 {
        if components {
            for f in [[0, 1, 2], [0, 3, 1], [1, 3, 2], [2, 3, 0]] {
                mesh.add_face(f.map(|v| PointIndex(i * 4 + v)));
            }
        } else {
            mesh.add_face([0, i + 1, (i + 1) % n as u32 + 1].map(PointIndex));
        }
    }
    mesh
}

fn main() {
    let bunny = decode(&std::fs::read("testdata/bunny_cpp_standard.drc").unwrap());
    for (name, mesh, speed) in [
        ("s7", bunny.clone(), 7),
        ("s0", bunny.clone(), 0),
        ("control", bunny, 10),
        ("tetra", synthetic(true), 7),
        ("fan", synthetic(false), 7),
    ] {
        let mut opts = EncoderOptions::new();
        opts.set_compression_level(10 - speed);
        opts.set_global_int("quantization_bits", 10);
        let mut enc = MeshEncoder::new();
        let faces = mesh.num_faces();
        enc.set_mesh(mesh);
        let mut buf = EncoderBuffer::new();
        enc.encode(&opts, &mut buf).unwrap();
        let bytes = buf.data();
        let hash = bytes.iter().fold(0xcbf29ce484222325u64, |h, b| {
            (h ^ u64::from(*b)).wrapping_mul(0x100000001b3)
        });
        for _ in 0..5 {
            assert_eq!(decode(bytes).num_faces(), faces);
        }
        let mut samples = [0; 51];
        for t in &mut samples {
            let start = Instant::now();
            let out = decode(black_box(bytes));
            *t = start.elapsed().as_nanos();
            black_box(out);
        }
        samples.sort_unstable();
        println!("{name} {hash:016x} {}", samples[25]);
    }
}
