#![cfg(feature = "draco-encode")]

use draco_gltf::{
    parse, CompressionMode, CompressionOptions, Error, Import, MeshIndex, PrimitiveIndex,
    ValidationProfile,
};

const MODES: [CompressionMode; 2] = [CompressionMode::DracoOnly, CompressionMode::Fallback];

fn scene() -> Import {
    parse(br#"{
        "asset":{"version":"2.1"},
        "extras":{"untouched":[3.00, "vendor"]},
        "buffers":[{"byteLength":36,"uri":"data:application/octet-stream;base64,AAAAAAAAAAAAAAAAAACAPwAAAAAAAAAAAAAAAAAAgD8AAAAA"}],
        "bufferViews":[{"buffer":0,"byteLength":36}],
        "accessors":[{"bufferView":0,"componentType":5126,"type":"VEC3","count":3,"min":[0,0,0],"max":[1,1,0]}],
        "meshes":[{"primitives":[{"attributes":{"POSITION":0},"extras":{"group":1}},{"attributes":{"POSITION":0},"mode":5}]},
                  {"primitives":[{"attributes":{"POSITION":0},"mode":6}]}],
        "uniqueIds":{"pos":{"pointer":"/accessors/0/count"}}
    }"#,ValidationProfile::Gltf21Draft).unwrap()
}

fn selection() -> [PrimitiveIndex; 3] {
    [
        PrimitiveIndex::new(MeshIndex(1), 0),
        PrimitiveIndex::new(MeshIndex(0), 1),
        PrimitiveIndex::new(MeshIndex(0), 0),
    ]
}

fn snapshot(scene: &Import) -> (Vec<u8>, Vec<Vec<u8>>) {
    (
        scene.document().to_json_bytes().unwrap(),
        scene.resources.buffers.clone(),
    )
}

#[test]
fn shared_accessors_and_ids_follow_the_selection_order() {
    for mode in MODES {
        let mut options = CompressionOptions::default();
        options.mode = mode;
        for n in 0..=3 {
            let order = selection();
            let selected = &order[..n];
            let mut single = scene();
            let mut batch = scene();
            let before = snapshot(&batch);
            let reports = batch.compress_primitives(selected, options).unwrap();
            assert_eq!(reports.len(), n);
            for (&location, report) in selected.iter().zip(&reports) {
                let one = single
                    .compress_primitive(location.mesh, location.primitive, options)
                    .unwrap();
                assert_eq!(report.mode, mode);
                assert_eq!(report.encoded_bytes, one.encoded_bytes);
                assert_eq!(report.encoding_method, one.encoding_method);
                assert_eq!(report.encoding_speed, one.encoding_speed);
                assert_eq!(report.prediction_scheme, one.prediction_scheme);
                assert_eq!(report.source_bytes, 36);
                assert_eq!(
                    report.output_bytes,
                    batch.resources.buffers.iter().map(Vec::len).sum::<usize>()
                );
                assert_eq!(
                    report.reclaimed_bytes,
                    36usize.saturating_sub(report.output_bytes)
                );
            }
            if n == 0 {
                assert_eq!(snapshot(&batch), before);
            }
            assert_eq!(snapshot(&batch), snapshot(&single), "{mode:?} {n}");
            for &location in selected {
                assert_eq!(batch.read_primitive(location).unwrap().vertex_count(), 3);
            }
            assert_eq!(
                batch.document().as_value()["extras"]["untouched"][1].as_str(),
                Some("vendor")
            );
        }
    }
}

#[test]
fn bad_or_repeated_selection_cannot_commit_a_prefix() {
    for mode in MODES {
        let mut options = CompressionOptions::default();
        options.mode = mode;
        let [a, b, _] = selection();
        for bad in [
            a,
            PrimitiveIndex::new(MeshIndex(0), 99),
            PrimitiveIndex::new(MeshIndex(99), 0),
        ] {
            let mut scene = scene();
            let before = snapshot(&scene);
            assert!(scene.compress_primitives(&[a, b, bad], options).is_err());
            assert_eq!(snapshot(&scene), before);
        }
    }
}

#[test]
fn final_buffer_limit_is_inclusive_and_failure_is_atomic() {
    for mode in MODES {
        let mut options = CompressionOptions::default();
        options.mode = mode;
        let selected = &selection()[..2];
        let mut successful = scene();
        let reports = successful.compress_primitives(selected, options).unwrap();
        let size = reports[0].output_bytes;
        // The retained source buffer pushes the final size above the
        // payload alone. Failure must reach the write phase.
        assert!(size > reports.iter().map(|r| r.encoded_bytes).sum::<usize>());
        let mut retry = scene();
        let before = snapshot(&retry);
        options.max_output_bytes = Some(size - 1);
        assert!(matches!(
            retry.compress_primitives(selected, options),
            Err(Error::ResourceLimit(_))
        ));
        assert_eq!(snapshot(&retry), before);
        options.max_output_bytes = Some(size);
        retry.compress_primitives(selected, options).unwrap();
        assert_eq!(snapshot(&retry), snapshot(&successful));
    }
}

#[test]
fn unknown_primitive_extension_on_last_item_is_preserved_on_failure() {
    for mode in MODES {
        let mut options = CompressionOptions::default();
        options.mode = mode;
        let mut scene = scene();
        scene.document_mut().as_value_mut()["meshes"][0]["primitives"][0]["extensions"] =
            draco_gltf::JsonValue::parse(br#"{"VENDOR_layout":{"index":2}}"#).unwrap();
        let before = snapshot(&scene);
        assert!(matches!(
            scene.compress_primitives(&selection(), options),
            Err(Error::Extension(_))
        ));
        assert_eq!(snapshot(&scene), before);
    }
}

#[test]
fn final_validation_error_restores_the_original_document_and_resources() {
    for mode in MODES {
        let mut options = CompressionOptions::default();
        options.mode = mode;
        let mut scene = scene();
        scene.document_mut().as_value_mut()["nodes"] =
            draco_gltf::JsonValue::parse(br#"[{"children":[9]}]"#).unwrap();
        let before = snapshot(&scene);
        assert!(matches!(
            scene.compress_primitives(&selection(), options),
            Err(Error::Validation(_))
        ));
        assert_eq!(snapshot(&scene), before);
    }
}

#[test]
fn mixed_points_and_morph_targets_keep_their_own_layouts() {
    for mode in MODES {
        let mut input = scene();
        let meshes = &mut input.document_mut().as_value_mut()["meshes"];
        meshes[1]["primitives"][0]["mode"] = 0u64.into();
        for i in 0..2 {
            meshes[0]["primitives"][i]["targets"] =
                draco_gltf::JsonValue::parse(br#"[{"POSITION":0}]"#).unwrap();
        }
        let mut options = CompressionOptions::default();
        options.mode = mode;
        options.allow_points = true;
        let mut single = input.clone();
        for p in selection() {
            single
                .compress_primitive(p.mesh, p.primitive, options)
                .unwrap();
        }
        let reports = input.compress_primitives(&selection(), options).unwrap();
        assert_eq!(reports[1].encoding_method, 0);
        assert_eq!(reports[2].encoding_method, 0);
        assert_eq!(snapshot(&input), snapshot(&single));
    }
}

#[test]
fn a_dropped_view_named_by_an_id_aborts_compaction() {
    let mut scene = scene();
    scene.document_mut().as_value_mut()["uniqueIds"]["pos"]["pointer"] = "/bufferViews/0".into();
    let before = snapshot(&scene);
    let error = scene
        .compress_primitives(&selection(), CompressionOptions::default())
        .unwrap_err();
    assert!(error.to_string().contains("pos"), "{error}");
    assert_eq!(snapshot(&scene), before);
}

#[test]
fn unknown_root_extension_blocks_only_the_compacting_mode() {
    let mut scene = scene();
    let root = scene.document_mut().as_value_mut();
    root["extensionsUsed"] = draco_gltf::JsonValue::parse(br#"["VENDOR_layout"]"#).unwrap();
    root["extensions"] =
        draco_gltf::JsonValue::parse(br#"{"VENDOR_layout":{"accessor":0}}"#).unwrap();
    let before = snapshot(&scene);
    let mut options = CompressionOptions::default();
    assert!(scene.compress_primitives(&selection(), options).is_err());
    assert_eq!(snapshot(&scene), before);
    options.mode = CompressionMode::Fallback;
    scene.compress_primitives(&selection(), options).unwrap();
    assert_eq!(
        scene.document().as_value()["extensions"]["VENDOR_layout"]["accessor"].as_u64(),
        Some(0)
    );
    assert_eq!(scene.resources.buffers[0], before.1[0]);
}

#[test]
fn batch_validation_is_reused_until_the_next_edit() {
    use draco_gltf::{
        import_slice_with_options, Document, ExtensionHandler, ExtensionValidationContext,
        ImportOptions,
    };
    use std::sync::{
        atomic::{AtomicUsize, Ordering::Relaxed},
        Arc,
    };

    struct Count(Arc<AtomicUsize>);
    impl ExtensionHandler for Count {
        fn name(&self) -> &'static str {
            "TEST_count"
        }

        fn validate(
            &self,
            _: &Document,
            _: &mut ExtensionValidationContext,
        ) -> draco_gltf::Result<()> {
            self.0.fetch_add(1, Relaxed);
            Ok(())
        }
    }

    let calls = Arc::new(AtomicUsize::new(0));
    let mut settings = ImportOptions::default();
    settings.extensions.register(Count(calls.clone())).unwrap();
    let bytes = scene().document().to_json_bytes().unwrap();
    let [first, second, third] = selection();
    for mode in MODES {
        let mut options = CompressionOptions::default();
        options.mode = mode;
        let mut model = import_slice_with_options(&bytes, &settings).unwrap();
        calls.store(0, Relaxed);
        model
            .compress_primitives(&[first, second], options)
            .unwrap();
        assert_eq!(calls.load(Relaxed), 1);
        for location in [first, second] {
            model.read_primitive(location).unwrap();
            assert_eq!(calls.load(Relaxed), 1, "{mode:?}");
        }

        // An edit invalidates the mark. Failed checks must remain retryable.
        model.document_mut().as_value_mut()["scene"] = 42usize.into();
        for _ in 0..2 {
            assert!(matches!(
                model.read_primitive(first),
                Err(Error::Validation(_))
            ));
        }

        // Single writes still defer validation until the first Draco read.
        let mut model = import_slice_with_options(&bytes, &settings).unwrap();
        calls.store(0, Relaxed);
        model
            .compress_primitive(first.mesh, first.primitive, options)
            .unwrap();
        assert_eq!(calls.load(Relaxed), 0);
        for _ in 0..2 {
            model.read_primitive(first).unwrap();
            assert_eq!(calls.load(Relaxed), 1);
        }

        // A failed final validation must restore the edited, unchecked state.
        model.document_mut().as_value_mut()["scene"] = 42usize.into();
        let before = snapshot(&model);
        assert!(matches!(
            model.compress_primitives(&[second, third], options),
            Err(Error::Validation(_))
        ));
        assert_eq!(snapshot(&model), before);
        assert!(matches!(
            model.read_primitive(first),
            Err(Error::Validation(_))
        ));
    }
}
