//! Opt-in scene matrix for the single-test counting allocator.
use super::{peak_during, Ordering, CALLS, CURRENT, REQUESTED};
use draco_gltf::{
    CompressionMode, CompressionOptions, Import, JsonValue, PrimitiveIndex, ValidationProfile,
};

fn fixture(path: &str) -> Import {
    draco_gltf::open(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../testdata")
            .join(path),
        ValidationProfile::Gltf20,
    )
    .unwrap()
}

fn repeat(mut scene: Import, n: usize) -> Import {
    let list = scene.document_mut().as_value_mut()["meshes"][0]["primitives"]
        .as_array_mut()
        .unwrap();
    assert_eq!(list.len(), 1);
    list.resize(n, list[0].clone());
    scene
}

fn splats(factor: usize) -> Import {
    let mut input = fixture("GaussianSplats/tiny-splat.gltf");
    if factor > 1 {
        assert_eq!(input.resources.buffers[0].len(), 64 * 236);
        input.resources.buffers[0] = input.resources.buffers[0].repeat(factor);
        let len = input.resources.buffers[0].len();
        let root = input.document_mut().as_value_mut();
        root["buffers"][0]["byteLength"] = len.into();
        root["bufferViews"][0]["byteLength"] = len.into();
        for a in root["accessors"].as_array_mut().unwrap() {
            a["count"] = (64 * factor).into();
        }
    }
    input
}

fn triangle() -> Import {
    super::import(
        r#"{"asset":{"version":"2.0"},
    "buffers":[{"byteLength":36,"uri":"data:application/octet-stream;base64,AAAAAAAAAAAAAAAAAACAPwAAAAAAAAAAAAAAAAAAgD8AAAAA"}],
    "bufferViews":[{"buffer":0,"byteLength":36}],
    "accessors":[{"bufferView":0,"componentType":5126,"type":"VEC3","count":3,"min":[0,0,0],"max":[1,1,0]}],
    "meshes":[{"primitives":[{"attributes":{"POSITION":0}}]}]}"#,
    )
}

fn identical(a: &Import, b: &Import) -> bool {
    a.resources.buffers == b.resources.buffers
        && a.document().to_json_bytes().unwrap() == b.document().to_json_bytes().unwrap()
}

fn compare(name: &str, scene: Import, splat: bool) {
    let mut selected = Vec::new();
    for mesh in scene.document().meshes() {
        selected.extend(
            (0..scene
                .document()
                .mesh(mesh.index())
                .unwrap()
                .primitive_count())
                .map(|i| PrimitiveIndex::new(mesh.index(), i)),
        );
    }
    let n = selected.len();
    assert_ne!(n, 0);
    for mode in [CompressionMode::DracoOnly, CompressionMode::Fallback] {
        let mut options = CompressionOptions::default();
        options.mode = mode;
        options.compress_splats = splat;
        let run = |batch: bool| {
            let mut copy = scene.clone();
            let before = CURRENT.load(Ordering::Relaxed);
            CALLS.store(0, Ordering::Relaxed);
            REQUESTED.store(0, Ordering::Relaxed);
            let (result, peak) = peak_during(|| {
                if batch {
                    copy.compress_primitives(&selected, options)
                } else {
                    selected
                        .iter()
                        .map(|p| copy.compress_primitive(p.mesh, p.primitive, options))
                        .collect()
                }
            });
            let live_peak = super::LIVE_PEAK.load(Ordering::Relaxed) - before;
            assert!(live_peak <= peak);
            let live = CURRENT.load(Ordering::Relaxed) as i64 - before as i64;
            let calls = CALLS.load(Ordering::Relaxed);
            let bytes = REQUESTED.load(Ordering::Relaxed);
            let output: usize = copy.resources.buffers.iter().map(Vec::len).sum();
            eprintln!(
                "MEM {name} {n} {mode:?} {batch} {live_peak} {peak} {live} {calls} {bytes} {output} {:?}",
                result.as_ref().err()
            );
            (copy, result, live_peak)
        };
        let (single, s, loop_peak) = run(false);
        let (batch, b, batch_peak) = run(true);
        if (splat && mode == CompressionMode::Fallback) || name == "morph-duplicates" {
            let reason = if splat {
                "requires DracoOnly"
            } else {
                "vertices in order"
            };
            assert!(s.unwrap_err().to_string().contains(reason));
            assert!(b.unwrap_err().to_string().contains(reason));
            assert!(identical(&batch, &scene));
            continue;
        }
        s.unwrap();
        if name == "splat-2048" {
            // Leave headroom for allocator differences, but catch retaining
            // a full set of decoded clouds alongside the compacted output.
            assert!(batch_peak <= loop_peak + loop_peak / 4);
        }
        let reports = b.unwrap();
        assert_eq!(reports.len(), n);
        assert!(identical(&batch, &single), "loop {name} {mode:?}");
        let mut retry = scene.clone();
        retry.compress_primitives(&selected, options).unwrap();
        assert!(identical(&batch, &retry), "retry {name}");
        // Re-editing must reconstruct exactly the same value from the tape.
        retry.document_mut().as_value_mut();
        assert!(identical(&batch, &retry), "re-edit {name}");
        if n >= 10 {
            let size = reports[0].output_bytes;
            if size > reports.iter().map(|r| r.encoded_bytes).sum::<usize>() {
                let mut limited = scene.clone();
                let mut limit = options;
                limit.max_output_bytes = Some(size - 1);
                assert!(matches!(
                    limited.compress_primitives(&selected, limit),
                    Err(draco_gltf::Error::ResourceLimit(_))
                ));
                assert!(identical(&limited, &scene), "limit {name}");
            }
            // This unrelated error survives until final validation, after
            // DracoOnly has discarded the staged streams.
            let mut bad = scene.clone();
            bad.document_mut().as_value_mut()["scene"] = JsonValue::from(u32::MAX as usize);
            let original = bad.clone();
            let err = bad.compress_primitives(&selected, options).unwrap_err();
            assert!(err.to_string().contains("scene"), "{err}");
            assert!(identical(&bad, &original), "rollback {name}");
        }
    }
}

pub(super) fn run() {
    const MORPH: &str = "KhronosSampleModels/AnimatedMorphCube/glTF/AnimatedMorphCube.gltf";
    for (name, path) in [
        ("box", "Box/glTF_Binary/Box.glb"),
        ("man", "CesiumMan/glTF_Binary/CesiumMan.glb"),
        ("morph", MORPH),
    ] {
        compare(name, fixture(path), false);
    }
    compare("splat", splats(1), true);
    for name in [
        "AnisotropyStrengthTest",
        "TransmissionThinwallTestGrid",
        "TransmissionOrderTest",
    ] {
        compare(
            name,
            fixture(&format!(
                "KhronosSampleModels/{name}/glTF_Binary/{name}.glb"
            )),
            false,
        );
    }
    for n in [1, 32, 256] {
        compare("shared", repeat(triangle(), n), false);
    }
    for n in [32, 256] {
        compare("morph-copies", repeat(fixture(MORPH), n), false);
    }
    for n in [32, 128] {
        compare("splat-copies", repeat(splats(1), n), true);
    }
    compare("splat-2048", repeat(splats(32), 32), true);
    // Larger morph fallback: 512 triangles, the same positions as deltas.
    let mut morph = triangle();
    morph.resources.buffers[0] = morph.resources.buffers[0].repeat(512);
    let root = morph.document_mut().as_value_mut();
    root["buffers"][0] = JsonValue::object([("byteLength", JsonValue::from(36usize * 512))]);
    root["bufferViews"][0]["byteLength"] = (36usize * 512).into();
    root["accessors"][0]["count"] = (3usize * 512).into();
    root["meshes"][0]["primitives"][0]["targets"] =
        JsonValue::parse(br#"[{"POSITION":0}]"#).unwrap();
    compare("morph-duplicates", repeat(morph.clone(), 32), false);
    // Distinguish the triangles so that vertex deduplication cannot
    // invalidate the morph target order.
    for (i, vertex) in morph.resources.buffers[0]
        .as_chunks_mut::<12>()
        .0
        .iter_mut()
        .enumerate()
    {
        vertex[8..12].copy_from_slice(&((i / 3) as f32).to_le_bytes());
    }
    morph.document_mut().as_value_mut()["accessors"][0]["max"][2] = 511usize.into();
    compare("morph-1536", repeat(morph, 32), false);
}
