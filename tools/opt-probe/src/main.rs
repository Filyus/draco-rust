use std::hint::black_box;
use std::time::{Duration, Instant};

use draco_core::decoder_buffer::DecoderBuffer;
use draco_core::draco_types::DataType;
use draco_core::dynamic_integer_points_kd_tree::{
    DynamicIntegerPointsKdTreeDecoder, DynamicIntegerPointsKdTreeEncoder, PointDVector,
};
use draco_core::encoder_buffer::EncoderBuffer;
use draco_core::encoder_options::EncoderOptions;
use draco_core::geometry_attribute::{GeometryAttributeType, PointAttribute};
use draco_core::kd_tree_attributes_encoder::KdTreeAttributesEncoder;
use draco_core::mesh::Mesh;
use draco_core::mesh_decoder::MeshDecoder;
use draco_core::mesh_encoder::MeshEncoder;
use draco_core::point_cloud::PointCloud;
use draco_core::point_cloud_decoder::PointCloudDecoder;
use draco_core::point_cloud_encoder::PointCloudEncoder;

fn lcg(state: &mut u64) -> u32 {
    *state = state
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    (*state >> 32) as u32
}

fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

fn median(samples: &mut [Duration]) -> Duration {
    samples.sort_unstable();
    samples[samples.len() / 2]
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

fn build_xyz_cloud(n: usize) -> PointCloud {
    let mut pc = PointCloud::new();
    pc.set_num_points(n);
    let mut pos = PointAttribute::new();
    pos.init(
        GeometryAttributeType::Position,
        3,
        DataType::Float32,
        false,
        n,
    );
    let dst = pos.buffer_mut().data_mut();
    for i in 0..n {
        let t = i as f32 * 0.001;
        let x = (t * 1.7).sin() * 25.0 + (i % 137) as f32 * 0.05;
        let y = (t * 2.3).cos() * 25.0 + ((i / 137) % 137) as f32 * 0.05;
        let z = (t * 0.9).sin() * 4.0 + (i % 29) as f32 * 0.02;
        dst[i * 12..i * 12 + 4].copy_from_slice(&x.to_le_bytes());
        dst[i * 12 + 4..i * 12 + 8].copy_from_slice(&y.to_le_bytes());
        dst[i * 12 + 8..i * 12 + 12].copy_from_slice(&z.to_le_bytes());
    }
    pc.add_attribute(pos);
    pc
}

fn build_lidar_dim5_cloud(n: usize) -> PointCloud {
    let mut pc = build_xyz_cloud(n);
    let mut inten = PointAttribute::new();
    inten.init(
        GeometryAttributeType::Generic,
        1,
        DataType::Uint16,
        false,
        n,
    );
    let idst = inten.buffer_mut().data_mut();
    let mut ring = PointAttribute::new();
    ring.init(GeometryAttributeType::Generic, 1, DataType::Uint8, false, n);
    let rdst = ring.buffer_mut().data_mut();
    for i in 0..n {
        let intensity = ((i * 73) % 4096) as u16;
        idst[i * 2..i * 2 + 2].copy_from_slice(&intensity.to_le_bytes());
        rdst[i] = (i % 64) as u8;
    }
    pc.add_attribute(inten);
    pc.add_attribute(ring);
    pc
}

fn build_rgbd_dim4_u32_cloud(n: usize, high_alpha: bool) -> PointCloud {
    let mut pc = PointCloud::new();
    pc.set_num_points(n);
    let mut pos = PointAttribute::new();
    pos.init(
        GeometryAttributeType::Position,
        3,
        DataType::Float32,
        false,
        n,
    );
    let pdst = pos.buffer_mut().data_mut();
    let mut rgba = PointAttribute::new();
    rgba.init(
        GeometryAttributeType::Generic,
        1,
        DataType::Uint32,
        false,
        n,
    );
    let cdst = rgba.buffer_mut().data_mut();
    for i in 0..n {
        let u = (i % 640) as f32 - 320.0;
        let v = (i / 640) as f32 - 160.0;
        let depth = 1.5 + ((u * 0.02).sin() + (v * 0.02).cos()) * 0.4;
        let x = u * depth * 0.002;
        let y = v * depth * 0.002;
        let z = depth;
        pdst[i * 12..i * 12 + 4].copy_from_slice(&x.to_le_bytes());
        pdst[i * 12 + 4..i * 12 + 8].copy_from_slice(&y.to_le_bytes());
        pdst[i * 12 + 8..i * 12 + 12].copy_from_slice(&z.to_le_bytes());
        let r = ((i * 5) & 0xff) as u32;
        let g = ((i * 11) & 0xff) as u32;
        let b = ((i * 17) & 0xff) as u32;
        let a = if high_alpha { 0xff00_0000 } else { 0 };
        let packed = a | (r << 16) | (g << 8) | b;
        cdst[i * 4..i * 4 + 4].copy_from_slice(&packed.to_le_bytes());
    }
    pc.add_attribute(pos);
    pc.add_attribute(rgba);
    pc
}

fn build_pos_rgb_dim6_cloud(n: usize) -> PointCloud {
    let mut pc = build_xyz_cloud(n);
    let mut col = PointAttribute::new();
    col.init(GeometryAttributeType::Color, 3, DataType::Uint8, false, n);
    let cdst = col.buffer_mut().data_mut();
    for i in 0..n {
        cdst[i * 3] = ((i * 5) & 0xff) as u8;
        cdst[i * 3 + 1] = ((i * 11) & 0xff) as u8;
        cdst[i * 3 + 2] = ((i * 17) & 0xff) as u8;
    }
    pc.add_attribute(col);
    pc
}

fn build_lidar_dim4_u16_cloud(n: usize) -> PointCloud {
    let mut pc = build_xyz_cloud(n);
    let mut inten = PointAttribute::new();
    inten.init(
        GeometryAttributeType::Generic,
        1,
        DataType::Uint16,
        false,
        n,
    );
    let idst = inten.buffer_mut().data_mut();
    for i in 0..n {
        let intensity = ((i * 73) % 4096) as u16;
        idst[i * 2..i * 2 + 2].copy_from_slice(&intensity.to_le_bytes());
    }
    pc.add_attribute(inten);
    pc
}

fn bench_cloud(label: &str, cloud: &PointCloud, bits: i32, speed: i32, iters: usize) {
    let mut opts = EncoderOptions::new();
    opts.set_encoding_method(1);
    opts.set_compression_level(10 - speed);
    opts.set_global_int("quantization_bits", bits);

    let mut enc_times = Vec::with_capacity(iters);
    let mut dec_times = Vec::with_capacity(iters);
    let mut xform_times = Vec::with_capacity(iters);
    let mut attr_enc_times = Vec::with_capacity(iters);

    // Warmup + hash
    let mut encoded = Vec::new();
    for _ in 0..3 {
        let mut enc = PointCloudEncoder::new();
        enc.set_point_cloud(cloud.clone());
        let mut buf = EncoderBuffer::new();
        enc.encode(&opts, &mut buf).unwrap();
        encoded = buf.data().to_vec();
    }

    for _ in 0..iters {
        let c = cloud.clone();
        let t0 = Instant::now();
        let mut enc = PointCloudEncoder::new();
        enc.set_point_cloud(c);
        let mut buf = EncoderBuffer::new();
        enc.encode(&opts, &mut buf).unwrap();
        enc_times.push(t0.elapsed());
        black_box(buf);
    }

    // Stage breakdown inside KdTreeAttributesEncoder (transform vs encode_attributes)
    for _ in 0..iters {
        let mut ke = KdTreeAttributesEncoder::new(0);
        for id in 1..cloud.num_attributes() {
            ke.add_attribute_id(id as i32);
        }
        let t0 = Instant::now();
        ke.transform_attributes_to_portable_format(cloud, &opts)
            .unwrap();
        let t1 = Instant::now();
        let mut buf = EncoderBuffer::new();
        ke.encode_attributes(&opts, &mut buf).unwrap();
        let t2 = Instant::now();
        xform_times.push(t1 - t0);
        attr_enc_times.push(t2 - t1);
        black_box(buf);
    }

    for _ in 0..3 {
        let mut dec_pc = PointCloud::new();
        let mut dbuf = DecoderBuffer::new(&encoded);
        PointCloudDecoder::new()
            .decode(&mut dbuf, &mut dec_pc)
            .unwrap();
        black_box(dec_pc);
    }
    for _ in 0..iters {
        let t0 = Instant::now();
        let mut dec_pc = PointCloud::new();
        let mut dbuf = DecoderBuffer::new(&encoded);
        PointCloudDecoder::new()
            .decode(&mut dbuf, &mut dec_pc)
            .unwrap();
        dec_times.push(t0.elapsed());
        black_box(dec_pc);
    }

    println!(
        "{label:<28} | enc={:>6.2} ms (xform={:>5.2}, tree_attr={:>5.2}) | dec={:>6.2} ms | size={:>7} B | fnv={:016x}",
        ms(median(&mut enc_times)),
        ms(median(&mut xform_times)),
        ms(median(&mut attr_enc_times)),
        ms(median(&mut dec_times)),
        encoded.len(),
        fnv1a64(&encoded)
    );
}

fn bench_raw_kdtree(dim: usize, n: usize, bit_length: u32, cl: u8, iters: usize) {
    let mut state = 0x9e37_79b9_7f4a_7c15u64 ^ (dim as u64);
    let mask = if bit_length == 32 {
        u32::MAX
    } else {
        (1u32 << bit_length) - 1
    };
    let mut base = PointDVector::new(n, dim);
    for v in base.as_mut_slice() {
        *v = lcg(&mut state) & mask;
    }
    // Also test a structured cloud with clustered coords (bits high) if bit_length == 32
    let mut enc_times = Vec::with_capacity(iters);
    let mut dec_times = Vec::with_capacity(iters);
    let mut encoded = Vec::new();
    for _ in 0..3 {
        let mut pts = base.clone();
        let mut enc = DynamicIntegerPointsKdTreeEncoder::new(cl, dim as u32);
        let mut buf = EncoderBuffer::new();
        enc.encode_points(&mut pts, bit_length, &mut buf);
        encoded = buf.data().to_vec();
    }
    for _ in 0..iters {
        let mut pts = base.clone();
        let t0 = Instant::now();
        let mut enc = DynamicIntegerPointsKdTreeEncoder::new(cl, dim as u32);
        let mut buf = EncoderBuffer::new();
        enc.encode_points(&mut pts, bit_length, &mut buf);
        enc_times.push(t0.elapsed());
        black_box(buf);
    }
    for _ in 0..iters {
        let t0 = Instant::now();
        let mut dec = DynamicIntegerPointsKdTreeDecoder::new(cl, dim as u32);
        let mut dbuf = DecoderBuffer::new(&encoded);
        let out = dec.decode_points(&mut dbuf, n as u32).unwrap();
        dec_times.push(t0.elapsed());
        black_box(out);
    }
    println!(
        "raw kdtree dim={dim} bits={bit_length:>2} cl={cl} | enc={:>6.2} ms | dec={:>6.2} ms | size={:>7} B",
        ms(median(&mut enc_times)),
        ms(median(&mut dec_times)),
        encoded.len()
    );
}

fn bench_bunny(iters: usize) {
    let bytes = std::fs::read("testdata/bunny_cpp_standard.drc").expect("read bunny");
    let mut mesh = Mesh::new();
    MeshDecoder::new()
        .decode(&mut DecoderBuffer::new(&bytes), &mut mesh)
        .unwrap();

    for speed in [0, 4, 5, 8, 10] {
        let mut opts = EncoderOptions::new();
        opts.set_compression_level(10 - speed);
        opts.set_global_int("quantization_bits", 10);
        let mut encoded = Vec::new();
        let mut enc_times = Vec::with_capacity(iters);
        let mut dec_times = Vec::with_capacity(iters);
        for _ in 0..3 {
            let mut enc = MeshEncoder::new();
            enc.set_mesh(mesh.clone());
            let mut buf = EncoderBuffer::new();
            enc.encode(&opts, &mut buf).unwrap();
            encoded = buf.data().to_vec();
        }
        for _ in 0..iters {
            let m = mesh.clone();
            let t0 = Instant::now();
            let mut enc = MeshEncoder::new();
            enc.set_mesh(m);
            let mut buf = EncoderBuffer::new();
            enc.encode(&opts, &mut buf).unwrap();
            enc_times.push(t0.elapsed());
            black_box(buf);
        }
        for _ in 0..iters {
            let t0 = Instant::now();
            let mut out = Mesh::new();
            MeshDecoder::new()
                .decode(&mut DecoderBuffer::new(&encoded), &mut out)
                .unwrap();
            dec_times.push(t0.elapsed());
            black_box(out);
        }
        println!(
            "bunny speed={speed:>2} | enc={:>6.2} ms | dec={:>6.2} ms | size={:>7} B",
            ms(median(&mut enc_times)),
            ms(median(&mut dec_times)),
            encoded.len()
        );
    }
}

#[inline(never)]
fn probe_encode_cloud(cloud: PointCloud, opts: &EncoderOptions) -> Vec<u8> {
    let mut enc = PointCloudEncoder::new();
    enc.set_point_cloud(cloud);
    let mut buf = EncoderBuffer::new();
    enc.encode(opts, &mut buf).unwrap();
    buf.data().to_vec()
}

#[inline(never)]
fn probe_decode_cloud(bytes: &[u8]) -> PointCloud {
    let mut out = PointCloud::new();
    PointCloudDecoder::new()
        .decode(&mut DecoderBuffer::new(bytes), &mut out)
        .unwrap();
    out
}

#[inline(never)]
fn probe_encode_mesh(mesh: Mesh, opts: &EncoderOptions) -> Vec<u8> {
    let mut enc = MeshEncoder::new();
    enc.set_mesh(mesh);
    let mut buf = EncoderBuffer::new();
    enc.encode(opts, &mut buf).unwrap();
    buf.data().to_vec()
}

#[inline(never)]
fn probe_decode_mesh(bytes: &[u8]) -> Mesh {
    let mut out = Mesh::new();
    MeshDecoder::new()
        .decode(&mut DecoderBuffer::new(bytes), &mut out)
        .unwrap();
    out
}

fn main() {
    let mode = std::env::args().nth(1).unwrap_or_else(|| "all".to_string());
    if mode.starts_with("cg-") {
        let mut opts = EncoderOptions::new();
        opts.set_encoding_method(1);
        let speed = std::env::args()
            .nth(2)
            .and_then(|s| s.parse::<i32>().ok())
            .unwrap_or(5);
        opts.set_compression_level(10 - speed);
        opts.set_global_int("quantization_bits", 12);
        match mode.as_str() {
            "cg-rgbd" => {
                let c = build_rgbd_dim4_u32_cloud(200_000, true);
                black_box(probe_encode_cloud(c, &opts));
            }
            "cg-lidar" => {
                let c = build_lidar_dim5_cloud(200_000);
                black_box(probe_encode_cloud(c, &opts));
            }
            "cg-lidar4" => {
                let c = build_lidar_dim4_u16_cloud(200_000);
                black_box(probe_encode_cloud(c, &opts));
            }
            "cg-xyz" => {
                let c = build_xyz_cloud(200_000);
                black_box(probe_encode_cloud(c, &opts));
            }
            "cg-rgb6" => {
                let c = build_pos_rgb_dim6_cloud(200_000);
                black_box(probe_encode_cloud(c, &opts));
            }
            "cg-rgbd-dec" => {
                let c = build_rgbd_dim4_u32_cloud(200_000, true);
                let bytes = probe_encode_cloud(c, &opts);
                black_box(probe_decode_cloud(&bytes));
            }
            "cg-bunny-enc" => {
                let bytes = std::fs::read("testdata/bunny_cpp_standard.drc").unwrap();
                let mut mesh = Mesh::new();
                MeshDecoder::new()
                    .decode(&mut DecoderBuffer::new(&bytes), &mut mesh)
                    .unwrap();
                opts.set_global_int("quantization_bits", 10);
                black_box(probe_encode_mesh(mesh, &opts));
            }
            "cg-bunny-dec" => {
                let bytes = std::fs::read("testdata/bunny_cpp_standard.drc").unwrap();
                black_box(probe_decode_mesh(&bytes));
            }
            _ => panic!("unknown mode {mode}"),
        }
        return;
    }
    if mode == "hash-all" {
        let n = 50_000;
        let clouds = [
            ("xyz3", build_xyz_cloud(n)),
            ("lidar4", build_lidar_dim4_u16_cloud(n)),
            ("rgbd4_a0", build_rgbd_dim4_u32_cloud(n, false)),
            ("rgbd4_aff", build_rgbd_dim4_u32_cloud(n, true)),
            ("lidar5", build_lidar_dim5_cloud(n)),
            ("rgb6", build_pos_rgb_dim6_cloud(n)),
        ];
        for speed in 0..=10 {
            let mut opts = EncoderOptions::new();
            opts.set_encoding_method(1);
            opts.set_compression_level(10 - speed);
            opts.set_global_int("quantization_bits", 12);
            for (name, cloud) in &clouds {
                let mut enc = PointCloudEncoder::new();
                enc.set_point_cloud(cloud.clone());
                let mut buf = EncoderBuffer::new();
                enc.encode(&opts, &mut buf).unwrap();
                println!(
                    "{name} speed={speed} len={} fnv={:016x}",
                    buf.data().len(),
                    fnv1a64(buf.data())
                );
            }
        }
        return;
    }
    if mode == "samply-rgbd" {
        let cloud = build_rgbd_dim4_u32_cloud(200_000, true);
        let mut opts = EncoderOptions::new();
        opts.set_encoding_method(1);
        opts.set_compression_level(5);
        opts.set_global_int("quantization_bits", 12);
        for _ in 0..80 {
            let c = cloud.clone();
            let mut enc = PointCloudEncoder::new();
            enc.set_point_cloud(c);
            let mut buf = EncoderBuffer::new();
            enc.encode(&opts, &mut buf).unwrap();
            black_box(buf);
        }
        return;
    }
    if mode == "time-lidar4" || mode == "time-xyz" || mode == "time-rgb6" {
        // Median encode time of the dim=4 lidar cloud, decode of the same
        // bitstream as the control the change cannot touch.
        let speed = std::env::args()
            .nth(2)
            .and_then(|s| s.parse::<i32>().ok())
            .unwrap_or(5);
        let cloud = match mode.as_str() {
            "time-xyz" => build_xyz_cloud(200_000),
            "time-rgb6" => build_pos_rgb_dim6_cloud(200_000),
            _ => build_lidar_dim4_u16_cloud(200_000),
        };
        let mut opts = EncoderOptions::new();
        opts.set_encoding_method(1);
        opts.set_compression_level(10 - speed);
        opts.set_global_int("quantization_bits", 12);
        let mut enc_t = Vec::new();
        let mut dec_t = Vec::new();
        for it in 0..45 {
            let c = cloud.clone();
            let t = Instant::now();
            let mut enc = PointCloudEncoder::new();
            enc.set_point_cloud(c);
            let mut buf = EncoderBuffer::new();
            enc.encode(&opts, &mut buf).unwrap();
            let e = t.elapsed().as_secs_f64() * 1e3;
            let bytes = buf.data().to_vec();
            let t = Instant::now();
            black_box(probe_decode_cloud(&bytes));
            let d = t.elapsed().as_secs_f64() * 1e3;
            if it >= 5 {
                enc_t.push(e);
                dec_t.push(d);
            }
        }
        enc_t.sort_by(f64::total_cmp);
        dec_t.sort_by(f64::total_cmp);
        println!(
            "enc {:.4} dec {:.4}",
            enc_t[enc_t.len() / 2],
            dec_t[dec_t.len() / 2]
        );
        return;
    }
    if mode == "samply-lidar4" {
        let cloud = build_lidar_dim4_u16_cloud(200_000);
        let mut opts = EncoderOptions::new();
        opts.set_encoding_method(1);
        opts.set_compression_level(5);
        opts.set_global_int("quantization_bits", 12);
        for _ in 0..120 {
            let c = cloud.clone();
            let mut enc = PointCloudEncoder::new();
            enc.set_point_cloud(c);
            let mut buf = EncoderBuffer::new();
            enc.encode(&opts, &mut buf).unwrap();
            black_box(buf);
        }
        return;
    }
    if mode == "samply-lidar" {
        let cloud = build_lidar_dim5_cloud(200_000);
        let mut opts = EncoderOptions::new();
        opts.set_encoding_method(1);
        opts.set_compression_level(5);
        opts.set_global_int("quantization_bits", 12);
        for _ in 0..100 {
            let c = cloud.clone();
            let mut enc = PointCloudEncoder::new();
            enc.set_point_cloud(c);
            let mut buf = EncoderBuffer::new();
            enc.encode(&opts, &mut buf).unwrap();
            black_box(buf);
        }
        return;
    }

    let n = 200_000;
    let xyz = build_xyz_cloud(n);
    let lidar4 = build_lidar_dim4_u16_cloud(n);
    let lidar5 = build_lidar_dim5_cloud(n);
    let rgbd4_hi = build_rgbd_dim4_u32_cloud(n, true);
    let rgbd4_lo = build_rgbd_dim4_u32_cloud(n, false);
    let pos_rgb6 = build_pos_rgb_dim6_cloud(n);

    println!("=== Point Clouds (200k points) ===");
    for speed in [0, 5, 8] {
        println!("-- speed {speed} (cl={}) --", 10 - speed);
        bench_cloud("xyz dim=3 12b", &xyz, 12, speed, 11);
        bench_cloud("lidar dim=4 (xyz+u16)", &lidar4, 12, speed, 11);
        bench_cloud("rgbd dim=4 (rgba a=0)", &rgbd4_lo, 12, speed, 11);
        bench_cloud("rgbd dim=4 (rgba a=ff)", &rgbd4_hi, 12, speed, 11);
        bench_cloud("lidar dim=5 (xyz+u16+u8)", &lidar5, 12, speed, 11);
        bench_cloud("pos+rgb dim=6", &pos_rgb6, 12, speed, 11);
    }

    println!("\n=== Raw KD-tree (200k points) ===");
    for cl in [6, 5, 2] {
        for dim in [3, 4, 5, 6] {
            bench_raw_kdtree(dim, n, 14, cl, 11);
        }
        bench_raw_kdtree(4, n, 32, cl, 11);
    }

    println!("\n=== Mesh (Bunny 69k faces) ===");
    bench_bunny(15);
}
