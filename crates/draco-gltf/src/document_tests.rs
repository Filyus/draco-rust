use crate::{parse, Document, ValidationProfile};
#[cfg(feature = "draco-encode")]
use crate::{ExtensionHandler, ExtensionRegistry};

#[cfg(feature = "draco-encode")]
struct VendorBinaryLayout;

#[cfg(feature = "draco-encode")]
impl ExtensionHandler for VendorBinaryLayout {
    fn name(&self) -> &'static str {
        "VENDOR_binary_layout"
    }
    fn allows_binary_transform(&self) -> bool {
        true
    }
    fn collect_binary_references(
        &self,
        document: &Document,
        _accessors: &mut [bool],
        buffer_views: &mut [bool],
    ) -> crate::Result<()> {
        let index = document.as_value()["extensions"][self.name()]["bufferView"]
            .as_u64()
            .and_then(|value| usize::try_from(value).ok())
            .filter(|index| *index < buffer_views.len())
            .ok_or_else(|| crate::Error::Extension("vendor bufferView is invalid".into()))?;
        buffer_views[index] = true;
        Ok(())
    }
    fn remap_binary_references(
        &self,
        document: &mut Document,
        _accessors: &[Option<usize>],
        buffer_views: &[Option<usize>],
    ) -> crate::Result<()> {
        let value = &mut document.as_value_mut()["extensions"][self.name()]["bufferView"];
        let index = value
            .as_u64()
            .and_then(|value| usize::try_from(value).ok())
            .and_then(|index| buffer_views.get(index).and_then(|value| *value))
            .ok_or_else(|| crate::Error::Extension("vendor bufferView was removed".into()))?;
        *value = crate::JsonValue::from(index);
        Ok(())
    }
}

/// Holds one accessor through the root extension object, as a vendor
/// extension may: the accessor is used though no primitive names it.
#[cfg(feature = "draco-encode")]
struct VendorAccessorRef;

#[cfg(feature = "draco-encode")]
impl ExtensionHandler for VendorAccessorRef {
    fn name(&self) -> &'static str {
        "VENDOR_accessor_ref"
    }
    fn allows_binary_transform(&self) -> bool {
        true
    }
    fn collect_binary_references(
        &self,
        document: &Document,
        accessors: &mut [bool],
        _buffer_views: &mut [bool],
    ) -> crate::Result<()> {
        let index = document.as_value()["extensions"][self.name()]["accessor"]
            .as_u64()
            .and_then(|value| usize::try_from(value).ok())
            .filter(|index| *index < accessors.len())
            .ok_or_else(|| crate::Error::Extension("vendor accessor is invalid".into()))?;
        accessors[index] = true;
        Ok(())
    }
    fn remap_binary_references(
        &self,
        document: &mut Document,
        accessors: &[Option<usize>],
        _buffer_views: &[Option<usize>],
    ) -> crate::Result<()> {
        let value = &mut document.as_value_mut()["extensions"][self.name()]["accessor"];
        let index = value
            .as_u64()
            .and_then(|value| usize::try_from(value).ok())
            .and_then(|index| accessors.get(index).and_then(|value| *value))
            .ok_or_else(|| crate::Error::Extension("vendor accessor was removed".into()))?;
        *value = crate::JsonValue::from(index);
        Ok(())
    }
}

#[test]
fn document_preserves_untouched_json() {
    let bytes = br#"{"asset":{"version":"2.1"},"unknown":{"a":[1,2,3]}}"#;
    let document = Document::from_json_bytes(bytes).unwrap();
    document.validate(ValidationProfile::Gltf21Draft).unwrap();
    assert_eq!(document.to_json_bytes().unwrap(), bytes);
}

#[test]
fn reads_follow_the_document_from_tape_to_tree_and_back() {
    let bytes = br#"{ "asset": {"version": "2.0"}, "meshes": [{"name": "ab"}] }"#;
    let mut document = Document::from_json_bytes(bytes).unwrap();
    assert_eq!(
        document.mesh(crate::MeshIndex(0)).unwrap().name(),
        Some("ab")
    );
    // Building the tree to look at it changes nothing.
    assert_eq!(
        document.as_value()["meshes"][0]["name"].as_str(),
        Some("ab")
    );
    assert_eq!(document.to_json_bytes().unwrap(), bytes);

    document.as_value_mut()["meshes"][0]["name"] = "c".into();
    assert_eq!(
        document.mesh(crate::MeshIndex(0)).unwrap().name(),
        Some("c")
    );
    assert_eq!(document.as_value()["meshes"][0]["name"].as_str(), Some("c"));
    let edited = br#"{"asset":{"version":"2.0"},"meshes":[{"name":"c"}]}"#;
    assert_eq!(document.to_json_bytes().unwrap(), edited);
    assert_eq!(document.to_minified_json_bytes(), edited);
    // A second edit after a read lands on the tree the read left behind.
    document.as_value_mut()["meshes"][0]["name"] = "d".into();
    assert_eq!(
        document.mesh(crate::MeshIndex(0)).unwrap().name(),
        Some("d")
    );
    let copy = document.clone();
    assert_eq!(copy.as_json(), document.as_json());
}

#[cfg(not(feature = "strict-validation"))]
#[test]
fn basic_validation_defers_scene_graph_checks() {
    let invalid = Document::from_json_bytes(
        br#"{"asset":{"version":"2.0"},"meshes":[{"primitives":[{"attributes":{"POSITION":1}}]}]}"#,
    )
    .unwrap();
    invalid.validate(ValidationProfile::Gltf20).unwrap();
    parse(
        invalid.to_json_bytes().unwrap().as_slice(),
        ValidationProfile::Gltf20,
    )
    .unwrap();
}

#[test]
fn document_serializes_after_mutation() {
    let mut document = Document::from_json_bytes(br#"{"asset":{"version":"2.0"}}"#).unwrap();
    document.as_value_mut()["asset"]["generator"] = "draco-gltf".into();
    assert_eq!(
        document.to_json_bytes().unwrap(),
        br#"{"asset":{"version":"2.0","generator":"draco-gltf"}}"#
    );
}

#[test]
fn draft_profile_accepts_files_shapes_and_core_attributes() {
    let document = Document::from_json_bytes(br#"{"asset":{"version":"2.1"},"files":[{"uri":"child.gltf","mimeType":"model/gltf+json"}],"shapes":[{"type":"box","box":{"size":[2,3,4]}}],"accessors":[{"componentType":5126,"count":1,"type":"VEC3","min":[0,0,0],"max":[0,0,0]},{"componentType":5126,"count":1,"type":"VEC2"}],"meshes":[{"primitives":[{"attributes":{"POSITION":0,"TEXCOORD_0":1}}]}]}"#).unwrap();
    document.validate(ValidationProfile::Gltf21Draft).unwrap();
}

#[test]
fn profiles_validate_asset_versions_and_minimum_versions() {
    for (version, minimum, valid) in [
        ("2.1", None, true),
        ("2.1", Some("2.1"), true),
        ("2.10", Some("2.1"), true),
        ("2.1", Some("2.2"), false),
        ("2.0", Some("2.1"), false),
        ("2.1", Some("2.01"), false),
        ("2.1", Some("2.1.0"), false),
        ("2.01", None, false),
        ("2.1.0", None, false),
        ("2.1suffix", None, false),
        ("3.0", None, false),
    ] {
        let minimum = minimum.map_or(String::new(), |value| format!(r#","minVersion":"{value}""#));
        let json = format!(r#"{{"asset":{{"version":"{version}"{minimum}}}}}"#);
        let document = Document::from_json_bytes(json.as_bytes()).unwrap();
        assert_eq!(
            document.validate(ValidationProfile::Gltf21Draft).is_ok(),
            valid,
            "{json}"
        );
    }
    let document =
        Document::from_json_bytes(br#"{"asset":{"version":"2.0","minVersion":"2.1"}}"#).unwrap();
    assert!(document.validate(ValidationProfile::Gltf20).is_err());
}

#[cfg(feature = "strict-validation")]
#[test]
fn snapshot_validates_indexed_semantics_and_mesh_shapes() {
    let source = r#"{"asset":{"version":"2.1"},"accessors":[{"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[0,0,0]},{"componentType":5126,"count":3,"type":"VEC2"}],"meshes":[{"primitives":[{"attributes":{"POSITION":0,"TEXCOORD_0":1,"TEXCOORD_1":1}}]}],"shapes":[{"type":"mesh","mesh":{"mesh":0}},{"type":"convexMesh","convexMesh":{"mesh":0}}]}"#;
    let document = Document::from_json_bytes(source.as_bytes()).unwrap();
    document.validate(ValidationProfile::Gltf21Draft).unwrap();
    for json in [
        source.replace(r#","TEXCOORD_0":1"#, ""),
        source.replace("TEXCOORD_1", "TEXCOORD_01"),
        source.replace("TEXCOORD_1", "TEXCOORD_1000000000"),
        source.replace(r#""mesh":{"mesh":0}"#, r#""mesh":{"mesh":1}"#),
        source.replace(r#","convexMesh":{"mesh":0}"#, ""),
        source.replace(
            r#""primitives":[{"attributes""#,
            r#""primitives":[{},{"attributes""#,
        ),
        source.replace(
            r#""attributes":{"POSITION":0"#,
            r#""mode":1,"attributes":{"POSITION":0"#,
        ),
        source.replace(r#""attributes":{"POSITION":0,"#, r#""attributes":{"#),
        source.replace(
            r#""convexMesh":{"mesh":0}"#,
            r#""convexMesh":{"mesh":0},"sphere":{}"#,
        ),
    ] {
        let document = Document::from_json_bytes(json.as_bytes()).unwrap();
        assert!(
            document.validate(ValidationProfile::Gltf21Draft).is_err(),
            "{json}"
        );
    }
    let invalid = Document::from_json_bytes(br#"{"asset":{"version":"2.1"},"files":[{"uri":"a.png","mimeType":"image/png"}],"externalAssets":[{"file":0}]}"#).unwrap();
    assert!(invalid.validate(ValidationProfile::Gltf21Draft).is_err());
}

#[cfg(feature = "strict-validation")]
#[test]
fn attribute_declarations_use_distinct_vertex_and_morph_tables() {
    for profile in [ValidationProfile::Gltf20, ValidationProfile::Gltf21Draft] {
        for (semantic, kind, component, normalized, morph, quantized, valid) in [
            ("NORMAL", "VEC3", 5120, true, false, true, true),
            ("NORMAL", "VEC3", 5122, true, false, true, true),
            ("NORMAL", "VEC3", 5120, false, false, true, false),
            ("NORMAL", "VEC3", 5121, true, false, true, false),
            ("POSITION", "VEC3", 5123, false, false, true, true),
            ("TEXCOORD_0", "VEC2", 5122, false, false, true, true),
            ("COLOR_0", "VEC4", 5120, true, false, true, false),
            ("TANGENT", "VEC3", 5120, true, true, true, true),
            ("TANGENT", "VEC4", 5120, true, true, true, false),
            ("POSITION", "VEC3", 5123, true, true, true, false),
            ("POSITION", "VEC3", 5122, false, true, true, true),
            ("TEXCOORD_0", "VEC2", 5120, false, true, true, true),
            ("COLOR_0", "VEC4", 5120, true, true, false, true),
            ("NORMAL", "VEC3", 5120, true, false, false, false),
        ] {
            let version = if profile == ValidationProfile::Gltf20 {
                "2.0"
            } else {
                "2.1"
            };
            let extension = if quantized {
                r#","extensionsUsed":["KHR_mesh_quantization"],"extensionsRequired":["KHR_mesh_quantization"]"#
            } else {
                ""
            };
            let parent_kind = match semantic {
                "TANGENT" | "COLOR_0" => "VEC4",
                "TEXCOORD_0" => "VEC2",
                _ => "VEC3",
            };
            let target = if morph {
                format!(r#","targets":[{{"{semantic}":2}}]"#)
            } else {
                String::new()
            };
            let accessor = if morph { 1 } else { 2 };
            let attributes = if semantic == "POSITION" {
                format!(r#"{{"POSITION":{accessor}}}"#)
            } else {
                format!(r#"{{"POSITION":0,"{semantic}":{accessor}}}"#)
            };
            let bounds = if semantic == "POSITION" {
                r#","min":[0,0,0],"max":[0,0,0]"#
            } else {
                ""
            };
            let json = format!(
                r#"{{
                "asset":{{"version":"{version}"}}{extension},
                "accessors":[
                    {{"componentType":5126,"count":1,"type":"VEC3","min":[0,0,0],"max":[0,0,0]}},
                    {{"componentType":5126,"count":1,"type":"{parent_kind}"{bounds}}},
                    {{"componentType":{component},"normalized":{normalized},"count":1,"type":"{kind}"{bounds}}}
                ],
                "meshes":[{{"primitives":[{{"attributes":{attributes}{target}}}]}}]
            }}"#
            );
            let document = Document::from_json_bytes(json.as_bytes()).unwrap();
            assert_eq!(document.validate(profile).is_ok(), valid, "{json}");
        }
    }
}

#[cfg(feature = "strict-validation")]
#[test]
fn draft_validation_covers_published_scene_links() {
    let document = Document::from_json_bytes(
        br#"{"asset":{"version":"2.1","thumbnail":0},"images":[{"uri":"thumbnail.png","mimeType":"image/png"}],"files":[{"uri":"part.glb","mimeType":"model/gltf-binary"}],"externalAssets":[{"name":"part","file":0}],"shapes":[{"type":"box","box":{"size":[2,3,4]}}],"nodes":[{"externalAsset":0,"boundingVolume":{"shape":0}}]}"#,
    )
    .unwrap();
    document.validate(ValidationProfile::Gltf21Draft).unwrap();
    assert_eq!(document.thumbnail(), Some(crate::ImageIndex(0)));
    assert_eq!(
        document
            .external_asset(crate::ExternalAssetIndex(0))
            .unwrap()
            .file(),
        Some(crate::FileIndex(0))
    );
    assert_eq!(
        document.node(crate::NodeIndex(0)).unwrap().external_asset(),
        Some(crate::ExternalAssetIndex(0))
    );
    assert_eq!(
        document
            .node(crate::NodeIndex(0))
            .unwrap()
            .bounding_volume()
            .unwrap()
            .shape(),
        Some(crate::ShapeIndex(0))
    );
    assert_eq!(
        document.shape(crate::ShapeIndex(0)).unwrap().shape_type(),
        Some("box")
    );

    // A core shape may leave its parameters out, and they take their defaults.
    let defaults = Document::from_json_bytes(
        br#"{"asset":{"version":"2.1"},"shapes":[{"type":"box"},{"type":"sphere","sphere":{}}],"nodes":[{"boundingVolume":{"shape":0}}]}"#,
    )
    .unwrap();
    defaults.validate(ValidationProfile::Gltf21Draft).unwrap();

    let dangling = Document::from_json_bytes(
        br#"{"asset":{"version":"2.1"},"nodes":[{"boundingVolume":{"shape":0}}]}"#,
    )
    .unwrap();
    assert!(dangling.validate(ValidationProfile::Gltf21Draft).is_err());
}

#[cfg(feature = "strict-validation")]
#[test]
fn draft_validation_refuses_degenerate_and_mismatched_shapes() {
    let profile = ValidationProfile::Gltf21Draft;
    let shape = |shape: &str| {
        Document::from_json_bytes(
            format!(r#"{{"asset":{{"version":"2.1"}},"shapes":[{shape}]}}"#).as_bytes(),
        )
        .unwrap()
    };
    for good in [
        r#"{"type":"sphere","sphere":{"radius":0.25}}"#,
        r#"{"type":"box","box":{"size":[1,2,3]}}"#,
        r#"{"type":"capsule","capsule":{"height":1,"radiusTop":0,"radiusBottom":0.5}}"#,
        r#"{"type":"cylinder","cylinder":{"radiusBottom":0}}"#,
        r#"{"type":"plane","plane":{"sizeX":4}}"#,
        r#"{"type":"plane"}"#,
        // A type the core does not define is left to whoever defines it.
        r#"{"type":"torus","torus":{"radius":-1}}"#,
    ] {
        shape(good).validate(profile).expect(good);
    }
    for bad in [
        r#"{"type":"sphere","sphere":{"radius":0}}"#,
        r#"{"type":"sphere","sphere":{"radius":"big"}}"#,
        r#"{"type":"sphere","sphere":5}"#,
        r#"{"type":"box","box":{"size":[1,2]}}"#,
        r#"{"type":"box","box":{"size":[1,0,3]}}"#,
        r#"{"type":"capsule","capsule":{"height":0}}"#,
        r#"{"type":"capsule","capsule":{"radiusTop":-1}}"#,
        r#"{"type":"cylinder","cylinder":{"radiusTop":0,"radiusBottom":0}}"#,
        r#"{"type":"plane","plane":{"sizeZ":0}}"#,
        // A shape must not carry the parameters of another core shape.
        r#"{"type":"box","sphere":{}}"#,
    ] {
        assert!(shape(bad).validate(profile).is_err(), "{bad}");
    }
}

#[cfg(feature = "strict-validation")]
#[test]
fn draft_validation_checks_the_bounding_volume_transform() {
    let profile = ValidationProfile::Gltf21Draft;
    let volume = |volume: &str| {
        Document::from_json_bytes(
            format!(
                r#"{{"asset":{{"version":"2.1"}},"shapes":[{{"type":"sphere"}}],"nodes":[{{"boundingVolume":{volume}}}]}}"#
            )
            .as_bytes(),
        )
        .unwrap()
    };
    volume(r#"{"shape":0,"rotation":[0,0,0,1],"scale":[1,2,3],"translation":[0,-1,5]}"#)
        .validate(profile)
        .unwrap();
    for bad in [
        r#"{"shape":0,"rotation":[0,0,1]}"#,
        r#"{"shape":0,"rotation":[0,0,0,2]}"#,
        r#"{"shape":0,"scale":[1,1]}"#,
        r#"{"shape":0,"translation":"none"}"#,
        r#"{"shape":0,"translation":[0,"y",0]}"#,
    ] {
        assert!(volume(bad).validate(profile).is_err(), "{bad}");
    }
}

#[cfg(feature = "resources")]
#[test]
fn external_asset_models_load_explicitly() {
    let root = parse(
        br#"{"asset":{"version":"2.1"},"files":[{"uri":"part.gltf","mimeType":"model/gltf+json"}],"externalAssets":[{"file":0}]}"#,
        ValidationProfile::Gltf21Draft,
    )
    .unwrap();
    let resolver = |uri: &str| match uri {
        "part.gltf" => Ok(br#"{"asset":{"version":"2.1"}}"#.to_vec()),
        _ => Err(crate::GltfError::ExternalResourceDenied(uri.into())),
    };
    let loaded = root
        .load_external_asset(
            crate::ExternalAssetIndex(0),
            &resolver,
            &crate::ResourceLimits::default(),
            ValidationProfile::Gltf21Draft,
            &crate::ExtensionRegistry::default(),
        )
        .unwrap();
    assert_eq!(loaded.provenance(), ["part.gltf"]);
}

#[cfg(feature = "resources")]
#[test]
fn embedded_external_assets_resolve_their_aliases() {
    let child = br#"{"asset":{"version":"2.1"},"buffers":[{"byteLength":36,"uri":"mesh.bin"}],"bufferViews":[{"buffer":0,"byteLength":36}],"accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]}],"meshes":[{"primitives":[{"attributes":{"POSITION":0}}]}]}"#;
    let mut package = child.to_vec();
    package.extend_from_slice(&[0; 36]);
    let root = format!(
        r#"{{"asset":{{"version":"2.1"}},"buffers":[{{"byteLength":{},"uri":"package.bin"}}],"bufferViews":[{{"buffer":0,"byteLength":{}}},{{"buffer":0,"byteOffset":{},"byteLength":36}}],"files":[{{"bufferView":0,"mimeType":"model/gltf+json","aliases":[{{"alias":"mesh.bin","file":1}}]}},{{"bufferView":1,"mimeType":"application/octet-stream"}}],"externalAssets":[{{"file":0}}]}}"#,
        package.len(),
        child.len(),
        child.len(),
    );
    let resolver = |uri: &str| match uri {
        "package.bin" => Ok(package.clone()),
        _ => Err(crate::GltfError::ExternalResourceDenied(uri.into())),
    };
    let root = crate::parse_with_options(
        root.as_bytes(),
        None,
        Some(&resolver),
        &crate::ResourceLimits::default(),
        &crate::DracoDecodeOptions::default(),
        ValidationProfile::Gltf21Draft,
        &crate::ExtensionRegistry::default(),
    )
    .unwrap();
    let child = root
        .load_external_asset(
            crate::ExternalAssetIndex(0),
            &resolver,
            &crate::ResourceLimits::default(),
            ValidationProfile::Gltf21Draft,
            &crate::ExtensionRegistry::default(),
        )
        .unwrap();
    assert_eq!(child.resources.buffers, vec![vec![0; 36]]);
}

#[cfg(feature = "resources")]
const ALIAS_CHILD: &[u8] = br#"{"asset":{"version":"2.1"},"buffers":[{"byteLength":36,"uri":"mesh.bin"}],"bufferViews":[{"buffer":0,"byteLength":36}],"accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]}],"meshes":[{"primitives":[{"attributes":{"POSITION":0}}]}]}"#;

/// Loads file 0 of `files` from a root whose only buffer holds 36 bytes of 7,
/// with `served` handing out everything else by URI.
#[cfg(feature = "resources")]
fn load_alias_child(
    files: &str,
    served: &dyn Fn(&str) -> std::result::Result<Vec<u8>, crate::GltfError>,
) -> crate::Result<crate::Import> {
    let root = format!(
        r#"{{"asset":{{"version":"2.1"}},"buffers":[{{"byteLength":36,"uri":"package.bin"}}],"bufferViews":[{{"buffer":0,"byteLength":36}}],"files":{files},"externalAssets":[{{"file":0}}]}}"#
    );
    let resolver = |uri: &str| match uri {
        "package.bin" => Ok(vec![7; 36]),
        other => served(other),
    };
    let root = crate::parse_with_options(
        root.as_bytes(),
        None,
        Some(&resolver),
        &crate::ResourceLimits::default(),
        &crate::DracoDecodeOptions::default(),
        ValidationProfile::Gltf21Draft,
        &crate::ExtensionRegistry::default(),
    )?;
    root.load_external_asset(
        crate::ExternalAssetIndex(0),
        &resolver,
        &crate::ResourceLimits::default(),
        ValidationProfile::Gltf21Draft,
        &crate::ExtensionRegistry::default(),
    )
}

/// An alias applies to a nested file read from a URI too, not only to one
/// embedded in a buffer view, and the resolver never sees the aliased URI.
#[cfg(feature = "resources")]
#[test]
fn aliases_redirect_the_uris_of_a_nested_file_read_from_a_uri() {
    let served = |uri: &str| match uri {
        "child.gltf" => Ok(ALIAS_CHILD.to_vec()),
        _ => Err(crate::GltfError::ExternalResourceDenied(uri.into())),
    };
    let child = load_alias_child(
        r#"[{"uri":"child.gltf","mimeType":"model/gltf+json","aliases":[{"alias":"mesh.bin","file":1}]},{"bufferView":0,"mimeType":"application/gltf-buffer"}]"#,
        &served,
    )
    .unwrap();
    assert_eq!(child.resources.buffers, vec![vec![7; 36]]);
}

/// A URI an alias redirects reaches the caller's resolver with the resource
/// quota, so the resolver can refuse an oversized file before reading it.
#[cfg(feature = "resources")]
#[test]
fn aliased_uris_reach_the_resolver_with_the_quota() {
    struct Preflight;
    impl crate::ResourceResolver for Preflight {
        fn resolve(&self, uri: &str) -> std::result::Result<Vec<u8>, crate::GltfError> {
            self.resolve_with_limit(uri, None)
        }
        fn resolve_with_limit(
            &self,
            uri: &str,
            max_bytes: Option<usize>,
        ) -> std::result::Result<Vec<u8>, crate::GltfError> {
            match (uri, max_bytes) {
                ("child.gltf", _) => Ok(ALIAS_CHILD.to_vec()),
                ("huge.bin", Some(_)) => Err(crate::GltfError::ExternalResourceDenied(
                    "huge.bin is over the quota".into(),
                )),
                _ => panic!("{uri} read without a quota"),
            }
        }
    }
    let root = parse(
        br#"{"asset":{"version":"2.1"},"files":[{"uri":"child.gltf","mimeType":"model/gltf+json","aliases":[{"alias":"mesh.bin","file":1}]},{"uri":"huge.bin","mimeType":"application/gltf-buffer"}]}"#,
        ValidationProfile::Gltf21Draft,
    )
    .unwrap();
    let limits = crate::ResourceLimits {
        max_resource_bytes: Some(4096),
        ..crate::ResourceLimits::default()
    };
    let error = root
        .load_asset(
            crate::FileIndex(0),
            &Preflight,
            &limits,
            ValidationProfile::Gltf21Draft,
            &crate::ExtensionRegistry::default(),
        )
        .err()
        .unwrap();
    assert!(error.to_string().contains("over the quota"), "{error}");
}

/// A URI no alias names goes to the caller's resolver, and a file's `name`
/// alone redirects nothing.
#[cfg(feature = "resources")]
#[test]
fn only_a_matching_alias_redirects_a_nested_uri() {
    let served = |uri: &str| match uri {
        "child.gltf" => Ok(ALIAS_CHILD.to_vec()),
        "mesh.bin" => Ok(vec![9; 36]),
        _ => Err(crate::GltfError::ExternalResourceDenied(uri.into())),
    };
    let unaliased = load_alias_child(
        r#"[{"uri":"child.gltf","mimeType":"model/gltf+json","aliases":[{"alias":"other.bin","file":1}]},{"bufferView":0,"mimeType":"application/gltf-buffer"}]"#,
        &served,
    )
    .unwrap();
    assert_eq!(unaliased.resources.buffers, vec![vec![9; 36]]);

    let named = load_alias_child(
        r#"[{"uri":"child.gltf","mimeType":"model/gltf+json"},{"name":"mesh.bin","bufferView":0,"mimeType":"application/gltf-buffer"}]"#,
        &served,
    )
    .unwrap();
    assert_eq!(named.resources.buffers, vec![vec![9; 36]]);
}

/// A nested file's relative URIs are read from its own directory, deeper
/// files' from theirs, and a cycle through `..` is still a cycle.
#[cfg(feature = "resources")]
#[test]
fn nested_assets_resolve_relative_uris_from_their_directory() {
    let asked = std::cell::RefCell::new(Vec::new());
    let resolver = |uri: &str| {
        asked.borrow_mut().push(uri.to_owned());
        match uri {
            "sub/child.gltf" => Ok(br#"{"asset":{"version":"2.1"},"buffers":[{"byteLength":4,"uri":"mesh.bin"},{"byteLength":4,"uri":"../shared.bin"}],"files":[{"uri":"deeper/leaf.gltf","mimeType":"model/gltf+json"},{"uri":"../sub/child.gltf","mimeType":"model/gltf+json"}]}"#.to_vec()),
            "sub/deeper/leaf.gltf" => Ok(br#"{"asset":{"version":"2.1"},"buffers":[{"byteLength":4,"uri":"leaf.bin"}]}"#.to_vec()),
            "sub/mesh.bin" | "shared.bin" | "sub/deeper/leaf.bin" => Ok(vec![1; 4]),
            _ => Err(crate::GltfError::ExternalResourceDenied(uri.into())),
        }
    };
    let root = parse(
        br#"{"asset":{"version":"2.1"},"files":[{"uri":"sub/child.gltf","mimeType":"model/gltf+json"}]}"#,
        ValidationProfile::Gltf21Draft,
    )
    .unwrap();
    let load = |import: &crate::Import, file: usize| {
        import.load_asset(
            crate::FileIndex(file),
            &resolver,
            &crate::ResourceLimits::default(),
            ValidationProfile::Gltf21Draft,
            &crate::ExtensionRegistry::default(),
        )
    };
    let child = load(&root, 0).unwrap();
    let leaf = load(&child, 0).unwrap();
    assert_eq!(
        leaf.provenance(),
        ["sub/child.gltf", "sub/deeper/leaf.gltf"]
    );
    let error = load(&child, 1).err().unwrap();
    assert!(error.to_string().contains("cyclic"), "{error}");
    assert_eq!(
        *asked.borrow(),
        [
            "sub/child.gltf",
            "sub/mesh.bin",
            "shared.bin",
            "sub/deeper/leaf.gltf",
            "sub/deeper/leaf.bin"
        ]
    );
}

/// An alias stays with the import it was loaded for: the nested document's
/// own `files` and images use it after the load, not only its buffers.
#[cfg(feature = "write")]
#[test]
fn aliases_apply_to_a_nested_files_entries_and_images() {
    let served = |uri: &str| {
        match uri {
        "child.gltf" => Ok(br#"{"asset":{"version":"2.1"},"images":[{"uri":"tex.png","mimeType":"image/png"}],"files":[{"uri":"leaf.gltf","mimeType":"model/gltf+json"}]}"#.to_vec()),
        "real-leaf.gltf" => Ok(br#"{"asset":{"version":"2.1"}}"#.to_vec()),
        _ => Err(crate::GltfError::ExternalResourceDenied(uri.into())),
    }
    };
    let mut child = load_alias_child(
        r#"[{"uri":"child.gltf","mimeType":"model/gltf+json","aliases":[{"alias":"tex.png","file":1},{"alias":"leaf.gltf","file":2}]},{"bufferView":0,"mimeType":"image/png"},{"uri":"real-leaf.gltf","mimeType":"model/gltf+json"}]"#,
        &served,
    )
    .unwrap();
    let leaf = child
        .load_asset(
            crate::FileIndex(0),
            &served,
            &crate::ResourceLimits::default(),
            ValidationProfile::Gltf21Draft,
            &crate::ExtensionRegistry::default(),
        )
        .unwrap();
    assert_eq!(leaf.provenance(), ["child.gltf", "leaf.gltf"]);
    let embedded = child
        .embed_images_in_place(Some(&served), &crate::ResourceLimits::default())
        .unwrap();
    assert_eq!(embedded, 1);
    assert_eq!(child.resources.buffers, vec![vec![7; 36]]);
}

/// A nested file embedded in a buffer view is held to the resource quota
/// like one read from a URI, and refused before it is copied.
#[cfg(feature = "resources")]
#[test]
fn embedded_nested_files_are_held_to_the_quota() {
    let root = parse(
        br#"{"asset":{"version":"2.1"},"buffers":[{"byteLength":64,"uri":"data:application/octet-stream;base64,e30gICAgICAgICAgICAgICAgICAgICAgICAgICAgICAgICAgICAgICAgICAgICAgICAgICAgICAgICAgICAgIA=="}],"bufferViews":[{"buffer":0,"byteLength":64}],"files":[{"bufferView":0,"mimeType":"model/gltf+json"}]}"#,
        ValidationProfile::Gltf21Draft,
    )
    .unwrap();
    let load = |max: usize| {
        root.load_asset(
            crate::FileIndex(0),
            &|uri: &str| Err(crate::GltfError::ExternalResourceDenied(uri.into())),
            &crate::ResourceLimits {
                max_resource_bytes: Some(max),
                ..crate::ResourceLimits::default()
            },
            ValidationProfile::Gltf21Draft,
            &crate::ExtensionRegistry::default(),
        )
    };
    let error = load(32).err().unwrap();
    assert!(
        error.to_string().contains("embedded file is 64 bytes"),
        "{error}"
    );
}

#[cfg(feature = "strict-validation")]
#[test]
fn validation_rejects_malformed_file_aliases() {
    let document = |aliases: &str| {
        Document::from_json_bytes(
            format!(
                r#"{{"asset":{{"version":"2.1"}},"files":[{{"uri":"a.gltf","mimeType":"model/gltf+json","aliases":{aliases}}},{{"uri":"a.bin","mimeType":"application/gltf-buffer"}}]}}"#
            )
            .as_bytes(),
        )
        .unwrap()
    };
    let profile = ValidationProfile::Gltf21Draft;
    document(r#"[{"alias":"a.bin","file":1}]"#)
        .validate(profile)
        .unwrap();
    for bad in [
        r#"{"alias":"a.bin","file":1}"#,
        r#"[{"file":1}]"#,
        r#"[{"alias":"a.bin"}]"#,
        r#"[{"alias":"a.bin","file":2}]"#,
        r#"[{"alias":4,"file":1}]"#,
    ] {
        assert!(document(bad).validate(profile).is_err(), "{bad}");
    }
    let listed = document(r#"[{"alias":"a.bin","file":1}]"#);
    let file = listed.file(crate::FileIndex(0)).unwrap();
    assert_eq!(
        file.aliases().collect::<Vec<_>>(),
        [("a.bin", crate::FileIndex(1))]
    );
}

#[cfg(feature = "strict-validation")]
#[test]
fn validation_takes_the_accessor_types_of_the_asset_version() {
    let dangling = Document::from_json_bytes(
        br#"{"asset":{"version":"2.0"},"meshes":[{"primitives":[{"attributes":{"POSITION":1}}]}]}"#,
    )
    .unwrap();
    assert!(dangling.validate(ValidationProfile::Gltf20).is_err());

    for code in [5124, 5130, 5131, 5134, 5135] {
        let json = format!(
            r#"{{"asset":{{"version":"2.0"}},"accessors":[{{"componentType":{code},"count":1,"type":"SCALAR"}}]}}"#
        );
        let document = Document::from_json_bytes(json.as_bytes()).unwrap();
        assert_eq!(document.to_json_bytes().unwrap(), json.as_bytes());
        assert!(document.validate(ValidationProfile::Gltf20).is_err());
        assert!(document.validate(ValidationProfile::Gltf21Draft).is_err());

        // glTF 2.1 defines them, though no built-in attribute takes one, and
        // none of them may be normalized.
        let json = json.replace(r#""version":"2.0""#, r#""version":"2.1""#);
        let document = Document::from_json_bytes(json.as_bytes()).unwrap();
        document.validate(ValidationProfile::Gltf21Draft).unwrap();
        let normalized = json.replace(r#""count""#, r#""normalized":true,"count""#);
        assert!(Document::from_json_bytes(normalized.as_bytes())
            .unwrap()
            .validate(ValidationProfile::Gltf21Draft)
            .is_err());
    }
}

/// An accessor's offset, its view's offset and its view's stride are
/// multiples of the component size.
#[cfg(feature = "strict-validation")]
#[test]
fn validation_requires_offsets_aligned_to_the_component_size() {
    let validate = |component: u32, accessor_offset: u32, view: &str| {
        let json = format!(
            r#"{{"asset":{{"version":"2.1"}},"buffers":[{{"byteLength":64}}],"bufferViews":[{{"buffer":0,"byteLength":48{view}}}],"accessors":[{{"bufferView":0,"byteOffset":{accessor_offset},"componentType":{component},"count":1,"type":"SCALAR"}}]}}"#
        );
        Document::from_json_bytes(json.as_bytes())
            .unwrap()
            .validate(ValidationProfile::Gltf21Draft)
    };
    validate(5130, 8, r#","byteOffset":16,"byteStride":16"#).unwrap();
    assert!(validate(5130, 4, "").is_err());
    assert!(validate(5130, 0, r#","byteOffset":4"#).is_err());
    assert!(validate(5130, 0, r#","byteStride":12"#).is_err());
    validate(5126, 4, r#","byteOffset":4,"byteStride":12"#).unwrap();
    assert!(validate(5126, 2, "").is_err());
    validate(5121, 1, r#","byteOffset":1,"byteStride":5"#).unwrap();
}

/// A sparse accessor's values align to its component size and its indices
/// to theirs, within their views and the views within the buffer.
#[cfg(feature = "strict-validation")]
#[test]
fn validation_requires_sparse_offsets_aligned() {
    let validate_typed = |version: &str,
                          index_type: u32,
                          indices: &str,
                          values: &str,
                          views: &str| {
        let json = format!(
            r#"{{"asset":{{"version":"{version}"}},"buffers":[{{"byteLength":64}}],
            "bufferViews":[{{"buffer":0,"byteLength":16{views}}},{{"buffer":0,"byteOffset":16,"byteLength":32}}],
            "accessors":[{{"componentType":5126,"count":4,"type":"SCALAR",
                "sparse":{{"count":1,"indices":{{"bufferView":0,"componentType":{index_type}{indices}}},
                          "values":{{"bufferView":1{values}}}}}}}]}}"#
        );
        Document::from_json_bytes(json.as_bytes())
            .unwrap()
            .validate(ValidationProfile::Gltf21Draft)
    };
    let validate = |indices: &str, values: &str, views: &str| {
        validate_typed("2.1", 5125, indices, values, views)
    };
    validate(r#","byteOffset":4"#, r#","byteOffset":8"#, "").unwrap();
    assert!(validate(r#","byteOffset":2"#, "", "").is_err());
    assert!(validate("", r#","byteOffset":2"#, "").is_err());
    assert!(validate("", "", r#","byteOffset":2"#).is_err());
    // `uint64` indices are 2.1's and align to eight bytes; a float index
    // type is no index type at all.
    validate_typed("2.1", 5135, r#","byteOffset":8"#, "", "").unwrap();
    assert!(validate_typed("2.1", 5135, r#","byteOffset":4"#, "", "").is_err());
    assert!(validate_typed("2.0", 5135, "", "", "").is_err());
    assert!(validate_typed("2.1", 5126, "", "", "").is_err());
}

/// An integer property may be written with a zero fraction or in exponent
/// notation, as both glTF versions allow, and reads as the integer it is.
#[cfg(feature = "geometry")]
#[test]
fn import_reads_integers_written_as_decimals() {
    let input = br#"{"asset":{"version":"2.0"},
        "buffers":[{"byteLength":36.0,"uri":"data:application/octet-stream;base64,AAAAAAAAAAAAAAAAAACAPwAAAAAAAAAAAAAAAAAAgD8AAAAA"}],
        "bufferViews":[{"buffer":0e0,"byteLength":3.6e1}],
        "accessors":[{"bufferView":0.0,"componentType":5126.0,"count":3e0,"type":"VEC3","min":[0,0,0],"max":[1,1,0]}],
        "meshes":[{"primitives":[{"attributes":{"POSITION":0.0e5},"mode":4.0}]}]}"#;
    for profile in [ValidationProfile::Gltf20, ValidationProfile::Gltf21Draft] {
        let import = parse(input, profile).unwrap();
        let primitive = import
            .read_primitive(crate::PrimitiveIndex::new(crate::MeshIndex(0), 0))
            .unwrap();
        assert_eq!(primitive.attributes()[0].bytes().len(), 36);
    }
}

/// glTF 2.1 sparse indices may be `uint64`, read like the narrower ones.
#[cfg(feature = "geometry")]
#[test]
fn import_materializes_uint64_sparse_indices() {
    let input = br#"{"asset":{"version":"2.1"},
        "buffers":[{"byteLength":20,"uri":"data:application/octet-stream;base64,AgAAAAAAAAAAAIBAAACgQAAAwEA="}],
        "bufferViews":[{"buffer":0,"byteLength":8},{"buffer":0,"byteOffset":8,"byteLength":12}],
        "accessors":[{"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[4,5,6],
            "sparse":{"count":1,"indices":{"bufferView":0,"componentType":5135},"values":{"bufferView":1}}}],
        "meshes":[{"primitives":[{"attributes":{"POSITION":0},"mode":0}]}]}"#;
    let import = parse(input, ValidationProfile::Gltf21Draft).unwrap();
    let primitive = import
        .read_primitive(crate::PrimitiveIndex::new(crate::MeshIndex(0), 0))
        .unwrap();
    let position = primitive.attributes()[0].bytes();
    assert_eq!(&position[..24], &[0; 24]);
    assert_eq!(
        &position[24..],
        &[0, 0, 128, 64, 0, 0, 160, 64, 0, 0, 192, 64]
    );
}

/// Every root array a reference names is checked against its own length:
/// a node's camera, mesh and skin, a scene's nodes.
#[cfg(feature = "strict-validation")]
#[test]
fn validation_checks_every_reference_against_its_target() {
    let document = |camera: u32| {
        format!(
            r#"{{"asset":{{"version":"2.0"}},"cameras":[{{"type":"perspective","perspective":{{"yfov":0.5,"znear":0.1}}}}],"nodes":[{{"camera":{camera}}}],"scenes":[{{"nodes":[0]}}],"scene":0}}"#
        )
    };
    for profile in [ValidationProfile::Gltf20, ValidationProfile::Gltf21Draft] {
        parse(document(0).as_bytes(), profile).unwrap();
        assert!(parse(document(1).as_bytes(), profile).is_err());
    }
}

/// Parsing time does not grow with the product of the root's member
/// count and the references it checks: a root padded with unknown members
/// parses about as fast as the same padding one level down.
#[cfg(feature = "strict-validation")]
#[test]
fn parsing_is_linear_in_unknown_root_members() {
    const N: usize = 20_000;
    let padding: String = (0..N).map(|i| format!(r#""k{i}":0,"#)).collect();
    let children: Vec<String> = (1..=N).map(|i| i.to_string()).collect();
    let arrays = format!(
        r#""buffers":[{{"byteLength":36,"uri":"data:application/octet-stream;base64,AAAAAAAAAAAAAAAAAACAPwAAAAAAAAAAAAAAAAAAgD8AAAAA"}}],"bufferViews":[{{"buffer":0,"byteLength":36}}],"accessors":[{{"bufferView":0,"componentType":5126,"type":"VEC3","count":3,"min":[0,0,0],"max":[1,1,0]}}],"meshes":[{{"primitives":[{}]}}],"files":[{{"uri":"a.gltf","mimeType":"model/gltf+json"}}],"externalAssets":[{}],"nodes":[{{"children":[{}]}}{}]"#,
        vec![r#"{"attributes":{"POSITION":0}}"#; N / 10].join(","),
        vec![r#"{"file":0}"#; N / 10].join(","),
        children.join(","),
        r#",{}"#.repeat(N),
    );
    let before = format!(r#"{{"asset":{{"version":"2.1"}},{padding}{arrays}}}"#);
    let nested = format!(
        r#"{{"asset":{{"version":"2.1"}},"extras":{{{}}},{arrays}}}"#,
        padding.trim_end_matches(',')
    );
    let time = |json: &str| {
        (0..3)
            .map(|_| {
                let start = std::time::Instant::now();
                parse(json.as_bytes(), ValidationProfile::Gltf21Draft).unwrap();
                start.elapsed()
            })
            .min()
            .unwrap()
    };
    let (before, nested) = (time(&before), time(&nested));
    assert!(
        before < nested * 4,
        "{before:?} with the padding in the root, {nested:?} in extras"
    );
}

/// Validating a Draco extension is linear in the attributes it maps: four
/// times as many take about four times as long, not sixteen.
#[cfg(feature = "strict-validation")]
#[test]
fn draco_validation_is_linear_in_attributes() {
    let document = |count: usize| {
        let attributes: String = (0..count).map(|i| format!(r#","_A{i}":0"#)).collect();
        let mapping = (0..count)
            .map(|i| format!(r#""_A{i}":{i}"#))
            .collect::<Vec<_>>()
            .join(",");
        let json = format!(
            r#"{{"asset":{{"version":"2.0"}},"extensionsUsed":["KHR_draco_mesh_compression"],"buffers":[{{"byteLength":0}}],"bufferViews":[{{"buffer":0,"byteLength":0}}],"accessors":[{{"componentType":5126,"count":1,"type":"VEC3","min":[0,0,0],"max":[0,0,0]}}],"meshes":[{{"primitives":[{{"attributes":{{"POSITION":0{attributes}}},"extensions":{{"KHR_draco_mesh_compression":{{"bufferView":0,"attributes":{{{mapping}}}}}}}}}]}}]}}"#
        );
        Document::from_json_bytes(json.as_bytes()).unwrap()
    };
    // A fresh document per run, so each one pays for its member index too.
    let time = |count: usize| {
        (0..3)
            .map(|_| {
                let document = document(count);
                let start = std::time::Instant::now();
                document.validate(ValidationProfile::Gltf20).unwrap();
                start.elapsed()
            })
            .min()
            .unwrap()
    };
    let (few, many) = (time(4_000), time(16_000));
    assert!(
        many < few * 8,
        "{many:?} for 16000 attributes, {few:?} for 4000"
    );
}

/// An offset or stride that is present but not a non-negative integer is
/// refused, whatever the profile: a reader would take it as absent and give
/// out bytes from another place. One that spells an integer is read as it.
#[test]
fn offsets_and_strides_are_integers_when_present() {
    let document = |view: &str, accessor: &str, sparse: &str| {
        format!(
            r#"{{"asset":{{"version":"2.0"}},"buffers":[{{"byteLength":24,"uri":"data:application/octet-stream;base64,AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA"}}],"bufferViews":[{{"buffer":0,"byteLength":24{view}}}],"accessors":[{{"bufferView":0,"componentType":5126,"count":1,"type":"SCALAR"{accessor}{sparse}}}]}}"#
        )
    };
    let sparse = |field: &str, value: &str| {
        let (indices, values) = match field {
            "indices" => (format!(r#","byteOffset":{value}"#), String::new()),
            _ => (String::new(), format!(r#","byteOffset":{value}"#)),
        };
        format!(
            r#","sparse":{{"count":1,"indices":{{"bufferView":0,"componentType":5121{indices}}},"values":{{"bufferView":0{values}}}}}"#
        )
    };
    for profile in [ValidationProfile::Gltf20, ValidationProfile::Gltf21Draft] {
        for value in [
            "-12",
            r#""12""#,
            "12.5",
            "null",
            "true",
            "18446744073709551616",
        ] {
            for json in [
                document(&format!(r#","byteOffset":{value}"#), "", ""),
                document(&format!(r#","byteStride":{value}"#), "", ""),
                document("", &format!(r#","byteOffset":{value}"#), ""),
                document("", "", &sparse("indices", value)),
                document("", "", &sparse("values", value)),
            ] {
                let json = json.replace(
                    r#""version":"2.0""#,
                    match profile {
                        ValidationProfile::Gltf20 => r#""version":"2.0""#,
                        ValidationProfile::Gltf21Draft => r#""version":"2.1""#,
                    },
                );
                assert!(parse(json.as_bytes(), profile).is_err(), "{json}");
            }
        }
        assert!(parse(
            document(r#","byteStride":4"#, "", "").as_bytes(),
            ValidationProfile::Gltf20
        )
        .is_ok());
        assert!(parse(
            document("", r#","byteOffset":4.0"#, "").as_bytes(),
            ValidationProfile::Gltf20
        )
        .is_ok());
    }
}

/// Strict validation follows a material's texture references and a sparse
/// part's buffer view to their arrays, and holds `extensionsRequired` to the
/// names `extensionsUsed` lists.
#[cfg(feature = "strict-validation")]
#[test]
fn strict_validation_follows_texture_and_sparse_references() {
    let document = |extra: &str| {
        format!(
            r#"{{"asset":{{"version":"2.0"}},"buffers":[{{"byteLength":8,"uri":"data:application/octet-stream;base64,AAAAAAAAAAA="}}],"bufferViews":[{{"buffer":0,"byteLength":8}}],"images":[{{"uri":"a.png"}}],"textures":[{{"source":0}}]{extra}}}"#
        )
    };
    let sparse = |indices: &str, values: &str| {
        format!(
            r#","accessors":[{{"componentType":5126,"count":2,"type":"SCALAR","sparse":{{"count":1,"indices":{{"bufferView":{indices},"componentType":5121}},"values":{{"bufferView":{values},"byteOffset":4}}}}}}]"#
        )
    };
    let valid = [
        document(
            r#","materials":[{"pbrMetallicRoughness":{"baseColorTexture":{"index":0}},"normalTexture":{"index":0}}]"#,
        ),
        document(&sparse("0", "0")),
        document(r#","extensionsUsed":["X"],"extensionsRequired":["X"]"#),
    ];
    for json in &valid {
        assert!(
            parse(json.as_bytes(), ValidationProfile::Gltf20).is_ok(),
            "{json}"
        );
    }
    let mut invalid = vec![
        document(&sparse("7", "0")),
        document(&sparse("0", "8")),
        document(r#","extensionsRequired":["X"]"#),
        document(r#","extensionsUsed":["Y"],"extensionsRequired":["X"]"#),
        document(r#","materials":[{"pbrMetallicRoughness":{"baseColorTexture":{}}}]"#),
    ];
    for (owner, field) in [
        ("pbrMetallicRoughness", "baseColorTexture"),
        ("pbrMetallicRoughness", "metallicRoughnessTexture"),
        ("", "normalTexture"),
        ("", "occlusionTexture"),
        ("", "emissiveTexture"),
    ] {
        let info = format!(r#""{field}":{{"index":99}}"#);
        let material = if owner.is_empty() {
            info
        } else {
            format!(r#""{owner}":{{{info}}}"#)
        };
        invalid.push(document(&format!(r#","materials":[{{{material}}}]"#)));
    }
    for json in &invalid {
        assert!(
            parse(json.as_bytes(), ValidationProfile::Gltf20).is_err(),
            "{json}"
        );
    }
}

/// A buffer view names its buffer and length and ends inside the buffer,
/// which every build checks: read
/// lazily, an overrun failed only when the view was read, and a GLB written
/// back, its buffers end to end, gave the view the next buffer's bytes.
#[test]
fn buffer_views_end_inside_their_buffer() {
    let document = |view: &str| {
        format!(
            r#"{{"asset":{{"version":"2.0"}},"buffers":[{{"byteLength":8,"uri":"data:application/octet-stream;base64,AAAAAAAAAAA="}},{{"byteLength":8,"uri":"data:application/octet-stream;base64,AAAAAAAAAAA="}}],"bufferViews":[{{"buffer":0{view}}}]}}"#
        )
    };
    for view in [r#","byteLength":8"#, r#","byteOffset":4,"byteLength":4"#] {
        let json = document(view);
        assert!(
            parse(json.as_bytes(), ValidationProfile::Gltf20).is_ok(),
            "{json}"
        );
    }
    for view in [
        r#","byteLength":9"#,
        r#","byteOffset":4,"byteLength":5"#,
        r#","byteOffset":18446744073709551615,"byteLength":1"#,
        r#","byteLength":"8""#,
        "",
    ] {
        let json = document(view);
        assert!(
            parse(json.as_bytes(), ValidationProfile::Gltf20).is_err(),
            "{json}"
        );
    }
    let json = document(r#","byteLength":8"#).replace(r#"{"buffer":0,"#, "{");
    assert!(
        parse(json.as_bytes(), ValidationProfile::Gltf20).is_err(),
        "{json}"
    );
}

/// Unique IDs resolve through the tape's member index: `n` IDs into an
/// object of `n` members cost about one pass, not a scan per ID.
#[test]
fn unique_ids_into_a_large_object_resolve_in_linear_time() {
    let count = 20_000;
    let members: Vec<String> = (0..count)
        .map(|index| format!(r#""k{index}":{index}"#))
        .collect();
    let ids: Vec<String> = (0..count)
        .map(|index| format!(r#""id{index}":{{"pointer":"/extras/k{index}"}}"#))
        .collect();
    let json = format!(
        r#"{{"asset":{{"version":"2.1"}},"extras":{{{}}},"uniqueIds":{{{}}}}}"#,
        members.join(","),
        ids.join(",")
    );
    let fastest = |run: &dyn Fn() -> std::time::Duration| (0..3).map(|_| run()).min().unwrap();
    let parsed = fastest(&|| {
        let start = std::time::Instant::now();
        std::hint::black_box(Document::from_json_bytes(json.as_bytes()).unwrap());
        start.elapsed()
    });
    let document = Document::from_json_bytes(json.as_bytes()).unwrap();
    let validated = fastest(&|| {
        let start = std::time::Instant::now();
        document.validate(ValidationProfile::Gltf21Draft).unwrap();
        start.elapsed()
    });
    assert!(
        validated < parsed * 20,
        "{validated:?} to validate, {parsed:?} to parse"
    );
}

/// A POSITION accessor's bounds are read once however many primitives share
/// it: read per primitive, a padded lexeme costs the document its length once
/// per primitive, quadratic in the input.
#[cfg(feature = "strict-validation")]
#[test]
fn shared_position_bounds_are_read_once() {
    // Read per use, 2000 primitives cost about 2000 parses of the padding;
    // read once, about one. Each side is the fastest of a few runs, and the
    // bound sits far from both.
    let primitives = vec![r#"{"attributes":{"POSITION":0}}"#; 2_000].join(",");
    let json = format!(
        r#"{{"asset":{{"version":"2.0"}},"accessors":[{{"componentType":5126,"count":1,"type":"VEC3","min":[0.{},0,0],"max":[1,1,1]}}],"meshes":[{{"primitives":[{primitives}]}}]}}"#,
        "0".repeat(200_000)
    );
    let fastest = |run: &dyn Fn() -> std::time::Duration| (0..3).map(|_| run()).min().unwrap();
    let parsed = fastest(&|| {
        let start = std::time::Instant::now();
        std::hint::black_box(Document::from_json_bytes(json.as_bytes()).unwrap());
        start.elapsed()
    });
    let document = Document::from_json_bytes(json.as_bytes()).unwrap();
    let validated = fastest(&|| {
        let start = std::time::Instant::now();
        document.validate(ValidationProfile::Gltf20).unwrap();
        start.elapsed()
    });
    assert!(
        validated < parsed * 20,
        "{validated:?} to validate, {parsed:?} to parse"
    );
}

/// A `uri` is a string and `uint64` sparse indices are glTF 2.1, in every
/// build; under `strict-validation`, aliases belong to a glTF file.
#[test]
fn uris_are_strings_and_uint64_sparse_indices_are_2_1() {
    let parsed = |json: &str, profile| {
        Document::from_json_bytes(json.as_bytes())
            .unwrap()
            .validate(profile)
    };
    for name in ["buffers", "images", "files"] {
        let json =
            format!(r#"{{"asset":{{"version":"2.0"}},"{name}":[{{"byteLength":1,"uri":5}}]}}"#);
        assert!(
            parsed(&json, ValidationProfile::Gltf21Draft).is_err(),
            "{json}"
        );
    }
    let sparse = |version: &str| {
        format!(
            r#"{{"asset":{{"version":"{version}"}},"buffers":[{{"byteLength":8}}],"bufferViews":[{{"buffer":0,"byteLength":8}}],"accessors":[{{"componentType":5126,"count":1,"type":"SCALAR","sparse":{{"count":1,"indices":{{"bufferView":0,"componentType":5135}},"values":{{"bufferView":0}}}}}}]}}"#
        )
    };
    assert!(parsed(&sparse("2.0"), ValidationProfile::Gltf20).is_err());
    parsed(&sparse("2.1"), ValidationProfile::Gltf21Draft).unwrap();

    #[cfg(feature = "strict-validation")]
    {
        let aliases = |mime: &str, used: &str| {
            format!(
                r#"{{"asset":{{"version":"2.1"}}{used},"files":[{{"uri":"a","mimeType":"{mime}","aliases":[{{"alias":"x.bin","file":1}}]}},{{"uri":"b.bin","mimeType":"application/octet-stream"}}]}}"#
            )
        };
        parsed(
            &aliases("model/gltf-binary", ""),
            ValidationProfile::Gltf21Draft,
        )
        .unwrap();
        assert!(parsed(&aliases("image/png", ""), ValidationProfile::Gltf21Draft).is_err());
        parsed(
            &aliases("image/png", r#","extensionsUsed":["X"]"#),
            ValidationProfile::Gltf21Draft,
        )
        .unwrap();
    }
}

/// A reference a reader would take as absent when it is not an index -- an
/// accessor's or sparse part's bufferView, a primitive's indices, attribute
/// or morph target -- is refused by the validation every build runs, so a
/// read-only build does not read zeros, an unindexed draw or a missing
/// attribute where the file named something else.
#[test]
fn references_are_indices_when_present() {
    let document = |accessor: &str, primitive: &str| {
        format!(
            r#"{{"asset":{{"version":"2.0"}},"buffers":[{{"byteLength":24,"uri":"data:application/octet-stream;base64,AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA"}}],"bufferViews":[{{"buffer":0,"byteLength":24}}],"accessors":[{{"componentType":5126,"count":1,"type":"VEC3","min":[0,0,0],"max":[0,0,0]{accessor}}},{{"bufferView":0,"componentType":5121,"count":3,"type":"SCALAR"}}],"meshes":[{{"primitives":[{{"attributes":{{"POSITION":0}}{primitive}}}]}}]}}"#
        )
    };
    let sparse = |part: &str, value: &str| {
        let (indices, values) = match part {
            "indices" => (value, "0"),
            _ => ("0", value),
        };
        format!(
            r#","sparse":{{"count":1,"indices":{{"bufferView":{indices},"componentType":5121}},"values":{{"bufferView":{values}}}}}"#
        )
    };
    let valid = [
        document(r#","bufferView":0"#, r#","indices":1"#),
        document(&sparse("indices", "0"), r#","targets":[{"POSITION":0}]"#),
    ];
    for json in &valid {
        assert!(
            parse(json.as_bytes(), ValidationProfile::Gltf20).is_ok(),
            "{json}"
        );
    }
    for value in ["-1", r#""0""#, "1.5", "null", "true"] {
        for json in [
            document(&format!(r#","bufferView":{value}"#), ""),
            document(&sparse("indices", value), ""),
            document(&sparse("values", value), ""),
            document("", &format!(r#","indices":{value}"#)),
            document(
                "",
                &format!(r#","attributes":{{"POSITION":0,"NORMAL":{value}}}"#),
            )
            .replace(r#""attributes":{"POSITION":0},"#, ""),
            document("", &format!(r#","targets":[{{"POSITION":{value}}}]"#)),
        ] {
            assert!(
                parse(json.as_bytes(), ValidationProfile::Gltf20).is_err(),
                "{json}"
            );
        }
    }
    let json = document("", r#","targets":[5]"#);
    assert!(
        parse(json.as_bytes(), ValidationProfile::Gltf20).is_err(),
        "{json}"
    );
}

/// The shortest of five timings of `run(count)`, for growth tests that compare
/// four times the input with one: linear work takes about four times as long,
/// quadratic sixteen. Five, because a shared CI runner can stretch the best of
/// two past the eightfold bound the tests draw between them.
#[cfg(any(feature = "draco-decode", feature = "write", feature = "resources"))]
fn quadrupled(run: impl Fn(usize) -> std::time::Duration, few: usize) -> (u32, u32) {
    let time = |count| (0..5).map(|_| run(count)).min().unwrap();
    let (few, many) = (time(few), time(few * 4));
    (
        u32::try_from(few.as_micros()).unwrap(),
        u32::try_from(many.as_micros()).unwrap(),
    )
}

/// Extension validation is linear in the accessors a Draco extension exempts
/// from needing a buffer view: each exemption is kept in a set, not a list
/// searched once per accessor. Only that validation is timed, so the rest of
/// parsing does not hide its growth.
#[cfg(feature = "draco-decode")]
#[test]
fn draco_exemptions_are_linear_in_primitives() {
    let (few, many) = quadrupled(
        |count| {
            let accessors = vec![
                r#"{"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]}"#;
                count
            ]
            .join(",");
            let primitives = (0..count)
                .map(|i| {
                    format!(
                        r#"{{"attributes":{{"POSITION":{i}}},"extensions":{{"KHR_draco_mesh_compression":{{"bufferView":0,"attributes":{{"POSITION":0}}}}}}}}"#
                    )
                })
                .collect::<Vec<_>>()
                .join(",");
            let json = format!(
                r#"{{"asset":{{"version":"2.0"}},"extensionsUsed":["KHR_draco_mesh_compression"],"buffers":[{{"byteLength":4,"uri":"data:application/octet-stream;base64,AAAAAA=="}}],"bufferViews":[{{"buffer":0,"byteLength":4}}],"accessors":[{accessors}],"meshes":[{{"primitives":[{primitives}]}}]}}"#
            );
            let document = Document::from_json_bytes(json.as_bytes()).unwrap();
            let registry = crate::ExtensionRegistry::default();
            let start = std::time::Instant::now();
            registry.validate(&document).unwrap();
            start.elapsed()
        },
        4_000,
    );
    assert!(
        many < few * 8,
        "{many} us for 16000 primitives, {few} us for 4000"
    );
}

/// A GLB export that merges buffers past unverified extensions names each
/// once, in a set rather than a list searched once per name.
#[cfg(feature = "write")]
#[test]
fn unverified_extension_names_are_linear() {
    let (few, many) = quadrupled(
        |count| {
            let names: Vec<String> = (0..count).map(|i| format!("VENDOR_{i}")).collect();
            let json = format!(
                r#"{{"asset":{{"version":"2.0"}},"extensionsUsed":[{}],"extensions":{{{}}},"buffers":[{{"byteLength":1,"uri":"data:application/octet-stream;base64,AQ=="}},{{"byteLength":1,"uri":"data:application/octet-stream;base64,Ag=="}}]}}"#,
                names
                    .iter()
                    .map(|name| format!(r#""{name}""#))
                    .collect::<Vec<_>>()
                    .join(","),
                names
                    .iter()
                    .map(|name| format!(r#""{name}":{{}}"#))
                    .collect::<Vec<_>>()
                    .join(","),
            );
            let scene = parse(json.as_bytes(), ValidationProfile::Gltf20).unwrap();
            let options = crate::ExportOptions {
                allow_unverified_extensions: true,
            };
            let start = std::time::Instant::now();
            let export = scene
                .to_bytes_with_options(crate::OutputFormat::GlbV2, &options)
                .unwrap();
            assert_eq!(export.unverified_extensions.len(), count);
            start.elapsed()
        },
        2_000,
    );
    assert!(
        many < few * 8,
        "{many} us for 8000 names, {few} us for 2000"
    );
}

/// A nested asset resolves each of its URIs through its parent's aliases in
/// constant time: a map, not a list searched once per URI.
#[cfg(feature = "resources")]
#[test]
fn alias_lookups_are_linear_in_aliases() {
    let (few, many) = quadrupled(
        |count| {
            let buffers = (0..count)
                .map(|i| format!(r#"{{"byteLength":1,"uri":"b{i}.bin"}}"#))
                .collect::<Vec<_>>()
                .join(",");
            let child = format!(r#"{{"asset":{{"version":"2.1"}},"buffers":[{buffers}]}}"#);
            let aliases = (0..count)
                .map(|i| format!(r#"{{"alias":"b{i}.bin","file":1}}"#))
                .collect::<Vec<_>>()
                .join(",");
            let root = format!(
                r#"{{"asset":{{"version":"2.1"}},"files":[{{"uri":"child.gltf","mimeType":"model/gltf+json","aliases":[{aliases}]}},{{"uri":"data:application/octet-stream;base64,AQ==","mimeType":"application/octet-stream"}}],"externalAssets":[{{"file":0}}]}}"#
            );
            let resolver = |uri: &str| match uri {
                "child.gltf" => Ok(child.clone().into_bytes()),
                _ => Err(crate::GltfError::ExternalResourceDenied(uri.into())),
            };
            let root = parse(root.as_bytes(), ValidationProfile::Gltf21Draft).unwrap();
            let start = std::time::Instant::now();
            let child = root
                .load_asset(
                    crate::FileIndex(0),
                    &resolver,
                    &crate::ResourceLimits::default(),
                    ValidationProfile::Gltf21Draft,
                    &crate::ExtensionRegistry::default(),
                )
                .unwrap();
            assert_eq!(child.resources.buffers.len(), count);
            start.elapsed()
        },
        2_000,
    );
    assert!(
        many < few * 8,
        "{many} us for 8000 aliases, {few} us for 2000"
    );
}

/// Rewriting a primitive reads each morph target's accessor count through
/// the tape, so a count padded to any length and named by many targets costs
/// its length once, not once per target.
#[cfg(feature = "write")]
#[test]
fn morph_target_counts_are_read_once_however_long() {
    const TARGETS: usize = 2_000;
    let scene = |count: &str| {
        let targets = vec![r#"{"POSITION":1}"#; TARGETS].join(",");
        let json = format!(
            r#"{{"asset":{{"version":"2.0"}},"buffers":[{{"byteLength":36,"uri":"data:application/octet-stream;base64,AAAAAAAAAAAAAAAAAACAPwAAAAAAAAAAAAAAAAAAgD8AAAAA"}}],"bufferViews":[{{"buffer":0,"byteLength":36}}],"accessors":[{{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]}},{{"bufferView":0,"componentType":5126,"count":{count},"type":"VEC3","min":[0,0,0],"max":[1,1,0]}}],"meshes":[{{"primitives":[{{"attributes":{{"POSITION":0}},"targets":[{targets}]}}]}}]}}"#
        );
        parse(json.as_bytes(), ValidationProfile::Gltf20).unwrap()
    };
    let location = crate::PrimitiveIndex::new(crate::MeshIndex(0), 0);
    let time = |count: &str| {
        let import = scene(count);
        let geometry = import.read_primitive(location).unwrap();
        (0..2)
            .map(|_| {
                let mut import = import.clone();
                let start = std::time::Instant::now();
                import
                    .write_primitive(location, &geometry, crate::GeometryWriteOptions::default())
                    .unwrap();
                start.elapsed()
            })
            .min()
            .unwrap()
    };
    let padded = format!("3.{}", "0".repeat(100_000));
    let (padded, plain) = (time(&padded), time("3"));
    assert!(
        padded < plain * 4 + std::time::Duration::from_millis(20),
        "{padded:?} with a padded count, {plain:?} with a plain one"
    );
}

/// A primitive `mode` is one of the seven topology types: anything else is
/// refused by validation and read as no mode at all, never as the default.
/// A document declaring an extension may use another integer, a custom
/// topology type the schema admits, and still not a non-integer.
#[test]
fn primitive_mode_is_one_of_seven() {
    for mode in ["4294967297", "4294967300", "\"4\"", "-1", "7", "4.5"] {
        let json = format!(
            r#"{{"asset":{{"version":"2.0"}},"accessors":[{{"componentType":5126,"type":"VEC3","count":3,"min":[0,0,0],"max":[0,0,0]}}],"meshes":[{{"primitives":[{{"attributes":{{"POSITION":0}},"mode":{mode}}}]}}]}}"#
        );
        let document = Document::from_json_bytes(json.as_bytes()).unwrap();
        let primitive = document.primitive(crate::MeshIndex(0), 0).unwrap();
        assert!(primitive.mode() > 6, "{mode}");
        #[cfg(feature = "strict-validation")]
        assert!(
            document.validate(ValidationProfile::Gltf20).is_err(),
            "{mode}"
        );
    }
    #[cfg(feature = "strict-validation")]
    for (mode, valid) in [
        ("7", true),
        ("4294967300", true),
        ("\"4\"", false),
        ("-1", false),
        ("4.5", false),
    ] {
        let json = format!(
            r#"{{"asset":{{"version":"2.0"}},"extensionsUsed":["FOO_topology"],"accessors":[{{"componentType":5126,"type":"VEC3","count":3,"min":[0,0,0],"max":[0,0,0]}}],"meshes":[{{"primitives":[{{"attributes":{{"POSITION":0}},"mode":{mode}}}]}}]}}"#
        );
        let document = Document::from_json_bytes(json.as_bytes()).unwrap();
        assert_eq!(
            document.validate(ValidationProfile::Gltf20).is_ok(),
            valid,
            "{mode}"
        );
    }
    let json = br#"{"asset":{"version":"2.0"},"accessors":[{"componentType":5126,"type":"VEC3","count":3,"min":[0,0,0],"max":[0,0,0]}],"meshes":[{"primitives":[{"attributes":{"POSITION":0},"mode":6.0},{"attributes":{"POSITION":0}}]}]}"#;
    let document = Document::from_json_bytes(json).unwrap();
    assert_eq!(
        document.primitive(crate::MeshIndex(0), 0).unwrap().mode(),
        6
    );
    assert_eq!(
        document.primitive(crate::MeshIndex(0), 1).unwrap().mode(),
        4
    );
}

/// An accessor may have a component type or a type an extension defines, in
/// a document that declares one; the specification's own tables apply
/// otherwise.
#[cfg(feature = "strict-validation")]
#[test]
fn import_accepts_extension_accessor_types() {
    let input = |extensions: &str, component: u32, kind: &str| {
        format!(
            r#"{{"asset":{{"version":"2.0"}}{extensions},
            "buffers":[{{"byteLength":8,"uri":"data:application/octet-stream;base64,AAAAAAAAAAA="}}],
            "bufferViews":[{{"buffer":0,"byteLength":8}}],
            "accessors":[{{"bufferView":0,"componentType":{component},"type":"{kind}","count":1}}]}}"#
        )
    };
    let used = r#","extensionsUsed":["VENDOR_types"]"#;
    for profile in [ValidationProfile::Gltf20, ValidationProfile::Gltf21Draft] {
        parse(input(used, 9999, "SCALAR").as_bytes(), profile).unwrap();
        parse(input(used, 5126, "VENDOR_X").as_bytes(), profile).unwrap();
        assert!(parse(input("", 9999, "SCALAR").as_bytes(), profile).is_err());
        assert!(parse(input("", 5126, "VENDOR_X").as_bytes(), profile).is_err());
    }
}

/// An animation sampler may name a custom interpolation, as both schemas
/// allow, but not one that is no string.
#[cfg(feature = "strict-validation")]
#[test]
fn validation_accepts_a_custom_interpolation() {
    let validate = |interpolation: &str| {
        let json = format!(
            r#"{{"asset":{{"version":"2.0"}},"nodes":[{{}}],
            "buffers":[{{"byteLength":8}}],"bufferViews":[{{"buffer":0,"byteLength":8}}],
            "accessors":[{{"bufferView":0,"componentType":5126,"count":1,"type":"SCALAR","min":[0],"max":[0]}},
                         {{"bufferView":0,"byteOffset":4,"componentType":5126,"count":1,"type":"SCALAR"}}],
            "animations":[{{"samplers":[{{"input":0,"output":1,"interpolation":{interpolation}}}],
                "channels":[{{"sampler":0,"target":{{"node":0,"path":"weights"}}}}]}}]}}"#
        );
        Document::from_json_bytes(json.as_bytes())
            .unwrap()
            .validate(ValidationProfile::Gltf20)
    };
    validate(r#""EXT_SMOOTH""#).unwrap();
    assert!(validate("1").is_err());
}

#[cfg(feature = "strict-validation")]
#[test]
fn draft_validation_checks_unique_ids() {
    let document = |unique_ids: &str| {
        Document::from_json_bytes(
            format!(
                r#"{{"asset":{{"version":"2.1"}},"nodes":[{{"name":"a"}},{{}}],"uniqueIds":{unique_ids}}}"#
            )
            .as_bytes(),
        )
        .unwrap()
    };
    let valid = document(r#"{"root":{"pointer":"/nodes/0"},"name~":{"pointer":"/nodes/0/name"}}"#);
    valid.validate(ValidationProfile::Gltf21Draft).unwrap();
    assert_eq!(
        valid.unique_ids().collect::<Vec<_>>(),
        [("root", "/nodes/0"), ("name~", "/nodes/0/name")]
    );
    assert_eq!(
        valid
            .unique_id("name~")
            .and_then(|name| name.as_str().map(str::to_owned)),
        Some("a".to_owned())
    );
    assert!(valid.unique_id("missing").is_none());

    for invalid in [
        r#"{}"#,
        r#"[]"#,
        r#"{"":{"pointer":"/nodes/0"}}"#,
        r#"{"a.b":{"pointer":"/nodes/0"}}"#,
        r#"{"a%":{"pointer":"/nodes/0"}}"#,
        r#"{"a\u007f":{"pointer":"/nodes/0"}}"#,
        r#"{"a":{"pointer":"/nodes/0"},"a":{"pointer":"/nodes/1"}}"#,
        r#"{"a":{}}"#,
        r#"{"a":{"pointer":""}}"#,
        r#"{"a":{"pointer":"nodes/0"}}"#,
        r#"{"a":{"pointer":"/nodes/~2"}}"#,
        r#"{"a":{"pointer":"/nodes/2"}}"#,
        r#"{"a":{"pointer":"/uniqueIds"}}"#,
        r#"{"a":{"pointer":"/uniqueIds/a"}}"#,
    ] {
        assert!(
            document(invalid)
                .validate(ValidationProfile::Gltf21Draft)
                .is_err(),
            "{invalid}"
        );
    }
    // glTF 2.0 has no `uniqueIds`, `files`, `shapes` or `externalAssets`:
    // there they are unknown properties, which no asset is invalid for and
    // nothing reads, under either profile, however malformed.
    let v20 = Document::from_json_bytes(
        br#"{"asset":{"version":"2.0"},"nodes":[{"externalAsset":9,"boundingVolume":5}],"uniqueIds":{"a":{"pointer":"/nodes/9"}},"files":7,"shapes":[1],"externalAssets":[{"file":3}]}"#,
    )
    .unwrap();
    for profile in [ValidationProfile::Gltf20, ValidationProfile::Gltf21Draft] {
        v20.validate(profile).unwrap();
    }
    assert_eq!(v20.unique_ids().count(), 0);
    assert_eq!(v20.files().len(), 0);
    assert_eq!(v20.shapes().len(), 0);
    assert_eq!(v20.external_assets().len(), 0);
}

/// glTF 2.1 promotes four extensions; under `asset.minVersion` 2.1 their
/// core forms count: quantized attributes without the extension, gaps in
/// `TEXCOORD_n` and `COLOR_n`, and `node.visible` with its animation path.
#[cfg(feature = "strict-validation")]
#[test]
fn draft_validation_follows_minimum_version_promotions() {
    let validate = |min_version: bool, rest: &str| {
        let asset = if min_version {
            r#"{"version":"2.1","minVersion":"2.1"}"#
        } else {
            r#"{"version":"2.1"}"#
        };
        Document::from_json_bytes(format!(r#"{{"asset":{asset},{rest}}}"#).as_bytes())
            .unwrap()
            .validate(ValidationProfile::Gltf21Draft)
    };
    let quantized = r#""accessors":[{"componentType":5122,"count":1,"type":"VEC3","min":[0,0,0],"max":[0,0,0]}],
        "meshes":[{"primitives":[{"attributes":{"POSITION":0}}]}]"#;
    assert!(validate(false, quantized).is_err());
    validate(true, quantized).unwrap();

    let attributes = |names: &str| {
        format!(
            r#""accessors":[{{"componentType":5126,"count":1,"type":"VEC3","min":[0,0,0],"max":[0,0,0]}},
            {{"componentType":5126,"count":1,"type":"VEC2"}},{{"componentType":5126,"count":1,"type":"VEC4"}}],
            "meshes":[{{"primitives":[{{"attributes":{{"POSITION":0,{names}}}}}]}}]"#
        )
    };
    let gap = attributes(r#""TEXCOORD_1":1,"COLOR_2":2"#);
    assert!(validate(false, &gap).is_err());
    validate(true, &gap).unwrap();
    // Joints and weights stay consecutive.
    let joints = attributes(r#""JOINTS_1":2,"WEIGHTS_1":2"#);
    assert!(validate(true, &joints).is_err());

    let visibility = |interpolation: &str| {
        format!(
            r#""nodes":[{{"visible":false}}],
            "accessors":[{{"componentType":5126,"count":1,"type":"SCALAR","min":[0],"max":[0]}},
                {{"componentType":5121,"count":1,"type":"SCALAR"}}],
            "animations":[{{"samplers":[{{"input":0,"output":1,"interpolation":"{interpolation}"}}],
                "channels":[{{"sampler":0,"target":{{"node":0,"path":"visible"}}}}]}}]"#
        )
    };
    // `visible` is recognized only under minVersion 2.1, where only a step
    // sampler with a uint8 output drives it; without it, it is an unknown
    // property and an unknown path.
    validate(false, &visibility("STEP")).unwrap();
    validate(true, &visibility("STEP")).unwrap();
    validate(false, &visibility("LINEAR")).unwrap();
    assert!(validate(true, &visibility("LINEAR")).is_err());
    assert!(validate(true, &visibility("STEP").replace("5121", "5126")).is_err());
    validate(false, r#""nodes":[{"visible":0}]"#).unwrap();
    assert!(validate(true, r#""nodes":[{"visible":0}]"#).is_err());
    // Through KHR_animation_pointer as well.
    let pointed = visibility("LINEAR").replace(
        r#""node":0,"path":"visible""#,
        r#""path":"pointer","extensions":{"KHR_animation_pointer":{"pointer":"/nodes/0/visible"}}"#,
    );
    assert!(validate(true, &pointed).is_err());
    validate(true, &pointed.replace("LINEAR", "STEP")).unwrap();
}

/// A glTF 2.0 document knows neither `node.visible` nor a `visible` path:
/// both are unknown names, which do not make an asset invalid, and the
/// schema lets a channel's `path` be any string.
#[cfg(feature = "strict-validation")]
#[test]
fn validation_accepts_unknown_animation_paths_and_node_properties() {
    let animation = |version: &str, path: &str| {
        format!(
            r#"{{"asset":{{"version":"{version}"}},"nodes":[{{"visible":"yes"}}],
            "accessors":[{{"componentType":5126,"count":1,"type":"SCALAR","min":[0],"max":[0]}}],
            "animations":[{{"samplers":[{{"input":0,"output":0}}],
                "channels":[{{"sampler":0,"target":{{"node":0,"path":"{path}"}}}}]}}]}}"#
        )
    };
    for profile in [ValidationProfile::Gltf20, ValidationProfile::Gltf21Draft] {
        for path in ["visible", "_vendor_opacity"] {
            Document::from_json_bytes(animation("2.0", path).as_bytes())
                .unwrap()
                .validate(profile)
                .unwrap();
        }
    }
    // Under minVersion 2.1 `visible` is the node's boolean; a 2.1 document
    // without it may ignore the property.
    Document::from_json_bytes(animation("2.1", "_vendor_opacity").as_bytes())
        .unwrap()
        .validate(ValidationProfile::Gltf21Draft)
        .unwrap();
    assert!(Document::from_json_bytes(
        animation("2.1", "_vendor_opacity")
            .replace(
                r#""version":"2.1""#,
                r#""version":"2.1","minVersion":"2.1""#
            )
            .as_bytes()
    )
    .unwrap()
    .validate(ValidationProfile::Gltf21Draft)
    .is_err());
}

/// An indexed semantic has at most nine digits whether or not gaps are
/// allowed, as glTF 2.0 already says.
#[cfg(feature = "strict-validation")]
#[test]
fn attribute_indices_have_at_most_nine_digits() {
    use crate::attribute_rules::invalid_attribute_semantic;
    for gaps in [false, true] {
        assert_eq!(
            invalid_attribute_semantic(["TEXCOORD_1234567890"], gaps),
            Some("TEXCOORD_1234567890")
        );
    }
    assert_eq!(
        invalid_attribute_semantic(["TEXCOORD_123456789"], true),
        None
    );
}

/// Elements of these arrays must be unique, as glTF 2.0.2 and 2.1 say.
#[cfg(feature = "strict-validation")]
#[test]
fn validation_refuses_duplicate_array_elements() {
    for json in [
        r#"{"asset":{"version":"2.0"},"nodes":[{}],"scenes":[{"nodes":[0,0]}]}"#,
        r#"{"asset":{"version":"2.0"},"nodes":[{"children":[1,1]},{}]}"#,
        r#"{"asset":{"version":"2.0"},"nodes":[{}],"skins":[{"joints":[0,0]}]}"#,
        r#"{"asset":{"version":"2.0"},"extensionsUsed":["A","A"]}"#,
    ] {
        assert!(
            Document::from_json_bytes(json.as_bytes())
                .unwrap()
                .validate(ValidationProfile::Gltf20)
                .is_err(),
            "{json}"
        );
    }
}

#[test]
fn typed_views_reference_the_lossless_document() {
    let document = Document::from_json_bytes(
        br#"{"asset":{"version":"2.1"},"buffers":[{"byteLength":12,"uri":"mesh.bin"}],"bufferViews":[{"buffer":0,"byteOffset":4,"byteLength":8}],"accessors":[{"bufferView":0,"componentType":5126,"count":2,"type":"VEC3","min":[0,0,0],"max":[0,0,0]}],"images":[{"uri":"albedo.png"}],"textures":[{"source":0}],"materials":[{}],"meshes":[{"primitives":[{"attributes":{"POSITION":0},"indices":0,"material":0,"targets":[{"POSITION":0}]}]}],"nodes":[{"mesh":0}],"scenes":[{"nodes":[0]}],"scene":0,"files":[{"uri":"child.gltf","mimeType":"model/gltf+json"}]}"#,
    )
    .unwrap();
    assert_eq!(
        document.buffer(crate::BufferIndex(0)).unwrap().uri(),
        Some("mesh.bin")
    );
    assert_eq!(
        document
            .buffer_view(crate::BufferViewIndex(0))
            .unwrap()
            .byte_offset(),
        4
    );
    assert_eq!(
        document
            .accessor(crate::AccessorIndex(0))
            .unwrap()
            .component_type(),
        Some(crate::ComponentType::F32)
    );
    assert_eq!(
        document.texture(crate::TextureIndex(0)).unwrap().source(),
        Some(crate::ImageIndex(0))
    );
    assert_eq!(
        document.node(crate::NodeIndex(0)).unwrap().mesh(),
        Some(crate::MeshIndex(0))
    );
    assert_eq!(
        document
            .scene(crate::SceneIndex(0))
            .unwrap()
            .nodes()
            .collect::<Vec<_>>(),
        [crate::NodeIndex(0)]
    );
    let primitive = document.primitive(crate::MeshIndex(0), 0).unwrap();
    assert_eq!(primitive.indices(), Some(crate::AccessorIndex(0)));
    assert_eq!(primitive.material(), Some(crate::MaterialIndex(0)));
    assert_eq!(
        primitive.attribute_indices().collect::<Vec<_>>(),
        [("POSITION", crate::AccessorIndex(0))]
    );
    assert_eq!(primitive.morph_targets().count(), 1);
    assert_eq!(document.default_scene(), Some(crate::SceneIndex(0)));
    assert_eq!(
        document.file(crate::FileIndex(0)).unwrap().uri(),
        Some("child.gltf")
    );
    assert!(document.to_json_bytes().unwrap().starts_with(b"{\"asset\""));
}

/// Strict validation holds the formats core data is read in: index, inverse
/// bind matrix and animation accessors, a node's and a bounding volume's
/// transform, counts of at least one, sparse index types, bounding shapes,
/// morph target bounds, and the STEP a pointer to a boolean is animated with.
#[cfg(feature = "strict-validation")]
#[test]
fn validation_holds_the_formats_core_data_is_read_in() {
    let accessors = r#""accessors":[
        {"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]},
        {"componentType":5125,"count":3,"type":"SCALAR"},
        {"componentType":5126,"count":1,"type":"MAT4"},
        {"componentType":5126,"count":1,"type":"SCALAR","min":[0],"max":[1]},
        {"componentType":5126,"count":1,"type":"VEC3"},
        {"componentType":5121,"count":1,"type":"SCALAR"}]"#;
    let document = |rest: &str| {
        format!(
            r#"{{"asset":{{"version":"2.0"}},{accessors},
            "buffers":[{{"byteLength":4}}],"bufferViews":[{{"buffer":0,"byteLength":4}}],
            "meshes":[{{"primitives":[{{"attributes":{{"POSITION":0}},"indices":1}}]}}],
            "nodes":[{{"mesh":0,"rotation":[0,0,0.7071,0.7071]}}],
            "skins":[{{"joints":[0],"inverseBindMatrices":2}}],{ANIMATION}{rest}}}"#
        )
    };
    const ANIMATION: &str = r#""animations":[{"samplers":[{"input":3,"output":4},{"input":3,"output":5,"interpolation":"STEP"}],"channels":[{"sampler":0,"target":{"node":0,"path":"translation"}}]}]"#;
    // Shapes are glTF 2.1, so a document naming one is checked as that.
    let valid = |json: &str| {
        let (json, profile) = if json.contains(r#""shapes""#) {
            (
                json.replace(r#""version":"2.0""#, r#""version":"2.1""#),
                ValidationProfile::Gltf21Draft,
            )
        } else {
            (json.to_owned(), ValidationProfile::Gltf20)
        };
        Document::from_json_bytes(json.as_bytes())
            .unwrap()
            .validate(profile)
    };
    valid(&document("")).unwrap();
    let with_pointer = |sampler: u8| {
        document(r#","extensionsUsed":["KHR_animation_pointer","KHR_node_visibility"]"#).replace(
            r#""channels":[{"sampler":0,"target":{"node":0,"path":"translation"}}]"#,
            &format!(
                r#""channels":[{{"sampler":{sampler},"target":{{"path":"pointer","extensions":{{"KHR_animation_pointer":{{"pointer":"/nodes/0/extensions/KHR_node_visibility/visible"}}}}}}}}]"#
            ),
        )
    };
    valid(&with_pointer(1)).unwrap();
    let invalid = [
        with_pointer(0),
        document("").replace(r#""count":3,"type":"SCALAR""#, r#""count":0,"type":"SCALAR""#),
        document("").replace(r#""componentType":5125,"count":3"#, r#""componentType":5126,"count":3"#),
        document("").replace(r#""count":1,"type":"MAT4""#, r#""count":1,"type":"MAT3""#),
        document("").replace(r#""type":"SCALAR","min":[0],"max":[1]"#, r#""type":"SCALAR""#),
        document("").replace(r#""count":1,"type":"VEC3"}"#, r#""count":1,"type":"VEC4"}"#),
        document("").replace("[0,0,0.7071,0.7071]", "[0,0,0.5,0.5]"),
        document("").replace(r#""rotation":[0,0,0.7071,0.7071]"#, r#""translation":[0,0,1e999]"#),
        document("").replace(r#""rotation":[0,0,0.7071,0.7071]"#, r#""matrix":[1,0,0,0]"#),
        document(r#","shapes":[{"type":"capsule"}]"#)
            .replace(r#""mesh":0,"#, r#""mesh":0,"boundingVolume":{"shape":0},"#),
        document("").replace(
            r#""attributes":{"POSITION":0},"#,
            r#""attributes":{"POSITION":0},"targets":[{"POSITION":4}],"#,
        ),
        document("").replace(
            r#"{"componentType":5126,"count":1,"type":"VEC3"}"#,
            r#"{"componentType":5126,"count":1,"type":"VEC3","sparse":{"count":0,"indices":{"bufferView":0,"componentType":5121},"values":{"bufferView":0}}}"#,
        ),
        document("").replace(
            r#"{"componentType":5126,"count":1,"type":"VEC3"}"#,
            r#"{"componentType":5126,"count":1,"type":"VEC3","sparse":{"count":1,"indices":{"bufferView":0},"values":{"bufferView":0}}}"#,
        ),
    ];
    for json in &invalid {
        assert!(valid(json).is_err(), "{json}");
    }
    // A shape an extension may allow, with one declared.
    let capsule = document(r#","shapes":[{"type":"capsule"}],"extensionsUsed":["X"]"#)
        .replace(r#""mesh":0,"#, r#""mesh":0,"boundingVolume":{"shape":0},"#);
    valid(&capsule).unwrap();
}

#[cfg(feature = "strict-validation")]
#[test]
fn validation_covers_scene_skin_and_animation_links() {
    let document = Document::from_json_bytes(
        br#"{"asset":{"version":"2.0"},"accessors":[{"componentType":5126,"count":1,"type":"SCALAR","min":[0],"max":[0]},{"componentType":5126,"count":1,"type":"MAT4"},{"componentType":5126,"count":1,"type":"VEC3"}],"nodes":[{}],"scenes":[{"nodes":[0]}],"scene":0,"skins":[{"joints":[0],"inverseBindMatrices":1}],"animations":[{"samplers":[{"input":0,"output":2}],"channels":[{"sampler":0,"target":{"node":0,"path":"translation"}}]}]}"#,
    )
    .unwrap();
    document.validate(ValidationProfile::Gltf20).unwrap();

    let mut invalid = document.clone();
    invalid.as_value_mut()["animations"][0]["channels"][0]["sampler"] = 1u64.into();
    assert!(invalid.validate(ValidationProfile::Gltf20).is_err());
}

/// `KHR_animation_pointer` targets a JSON pointer instead of a node, through a
/// channel path core glTF does not define. Rejecting the document over it would
/// throw away the geometry for the sake of an animation the reader was free to
/// skip - and it did, for every file in the corpus that uses the extension.
#[cfg(feature = "strict-validation")]
#[test]
fn validation_accepts_the_animation_pointer_channel_path() {
    let document = Document::from_json_bytes(
        br#"{"asset":{"version":"2.0"},"extensionsUsed":["KHR_animation_pointer"],"accessors":[{"componentType":5126,"count":1,"type":"SCALAR","min":[0],"max":[0]}],"nodes":[{}],"animations":[{"samplers":[{"input":0,"output":0}],"channels":[{"sampler":0,"target":{"path":"pointer","extensions":{"KHR_animation_pointer":{"pointer":"/materials/0/pbrMetallicRoughness/baseColorFactor"}}}}]}]}"#,
    )
    .unwrap();
    document.validate(ValidationProfile::Gltf20).unwrap();

    // Only with the extension on the target, though: `pointer` on its own says
    // where to write nothing.
    let mut bare = document.clone();
    bare.as_value_mut()["animations"][0]["channels"][0]["target"]
        .as_object_mut()
        .unwrap()
        .retain(|(key, _)| key != "extensions");
    assert!(bare.validate(ValidationProfile::Gltf20).is_err());
}

#[cfg(feature = "strict-validation")]
#[test]
fn validation_requires_finite_ordered_position_bounds() {
    for accessor in [
        r#"{"componentType":5126,"count":1,"type":"VEC3"}"#,
        r#"{"componentType":5126,"count":1,"type":"VEC3","min":[0,0],"max":[1,1,1]}"#,
        r#"{"componentType":5126,"count":1,"type":"VEC3","min":[0,0,0],"max":[1,1,1e9999]}"#,
        r#"{"componentType":5126,"count":1,"type":"VEC3","min":[2,0,0],"max":[1,1,1]}"#,
    ] {
        let json = format!(
            r#"{{"asset":{{"version":"2.0"}},"accessors":[{accessor}],"meshes":[{{"primitives":[{{"attributes":{{"POSITION":0}}}}]}}]}}"#
        );
        let document = Document::from_json_bytes(json.as_bytes()).unwrap();
        assert!(document.validate(ValidationProfile::Gltf20).is_err());
    }

    let valid = Document::from_json_bytes(
        br#"{"asset":{"version":"2.0"},"accessors":[{"componentType":5126,"count":1,"type":"VEC3","min":[-1,0,0],"max":[1,2,3]}],"meshes":[{"primitives":[{"attributes":{"POSITION":0}}]}]}"#,
    )
    .unwrap();
    valid.validate(ValidationProfile::Gltf20).unwrap();
}

#[cfg(feature = "strict-validation")]
#[test]
fn validation_requires_node_hierarchy_to_be_disjoint_trees() {
    for json in [
        br#"{"asset":{"version":"2.0"},"nodes":[{"children":[2]},{"children":[2]},{}]}"#.as_slice(),
        br#"{"asset":{"version":"2.0"},"nodes":[{"children":[1]},{"children":[0]}]}"#.as_slice(),
        br#"{"asset":{"version":"2.0"},"nodes":[{"children":[1]},{}],"scenes":[{"nodes":[1]}]}"#
            .as_slice(),
    ] {
        let document = Document::from_json_bytes(json).unwrap();
        assert!(document.validate(ValidationProfile::Gltf20).is_err());
    }

    let valid = Document::from_json_bytes(
        br#"{"asset":{"version":"2.0"},"nodes":[{"children":[1,2]},{"mesh":0},{"mesh":0}],"meshes":[{"primitives":[]}],"scenes":[{"nodes":[0]}]}"#,
    )
    .unwrap();
    valid.validate(ValidationProfile::Gltf20).unwrap();
}

// Both of these drive `Import::load_asset`, which is `resources`-gated, so the
// tests carry that gate too. Nothing compiled them without it until CI started
// running the feature slices as tests rather than checking them.
#[cfg(feature = "resources")]
#[test]
fn explicit_asset_loading_tracks_provenance_and_rejects_cycles() {
    let root = parse(
        br#"{"asset":{"version":"2.1"},"files":[{"uri":"child.gltf","mimeType":"model/gltf+json"}]}"#,
        ValidationProfile::Gltf21Draft,
    )
    .unwrap();
    let resolver = |uri: &str| {
        match uri {
        "child.gltf" => {
            Ok(br#"{"asset":{"version":"2.1"},"files":[{"uri":"root.gltf","mimeType":"model/gltf+json"}]}"#.to_vec())
        }
        "root.gltf" => {
            Ok(br#"{"asset":{"version":"2.1"},"files":[{"uri":"child.gltf","mimeType":"model/gltf+json"}]}"#.to_vec())
        }
        _ => Err(crate::GltfError::ExternalResourceDenied(uri.into())),
    }
    };
    let child = root
        .load_asset(
            crate::FileIndex(0),
            &resolver,
            &crate::ResourceLimits::default(),
            ValidationProfile::Gltf21Draft,
            &crate::ExtensionRegistry::default(),
        )
        .unwrap();
    assert_eq!(child.provenance(), ["child.gltf"]);
    let root_again = child
        .load_asset(
            crate::FileIndex(0),
            &resolver,
            &crate::ResourceLimits::default(),
            ValidationProfile::Gltf21Draft,
            &crate::ExtensionRegistry::default(),
        )
        .unwrap();
    assert!(root_again
        .load_asset(
            crate::FileIndex(0),
            &resolver,
            &crate::ResourceLimits::default(),
            ValidationProfile::Gltf21Draft,
            &crate::ExtensionRegistry::default(),
        )
        .is_err());
}

#[cfg(feature = "resources")]
#[test]
fn explicit_asset_loading_accepts_embedded_file_buffer_view() {
    let root = parse(
        br#"{"asset":{"version":"2.1"},"buffers":[{"byteLength":27,"uri":"data:application/octet-stream;base64,eyJhc3NldCI6eyJ2ZXJzaW9uIjoiMi4xIn19"}],"bufferViews":[{"buffer":0,"byteLength":27}],"files":[{"bufferView":0,"mimeType":"model/gltf+json"}]}"#,
        ValidationProfile::Gltf21Draft,
    )
    .unwrap();
    let resolver = |_uri: &str| -> Result<Vec<u8>, crate::GltfError> {
        Err(crate::GltfError::ExternalResourceDenied("unused".into()))
    };
    let child = root
        .load_asset(
            crate::FileIndex(0),
            &resolver,
            &crate::ResourceLimits::default(),
            ValidationProfile::Gltf21Draft,
            &crate::ExtensionRegistry::default(),
        )
        .unwrap();
    assert_eq!(
        child.document().as_value()["asset"]["version"].as_str(),
        Some("2.1")
    );
}

/// Files embedded in buffer views nest without forming a cycle, though each
/// level names its file by the same view index.
#[cfg(feature = "resources")]
#[test]
fn explicit_asset_loading_nests_embedded_files() {
    let root = parse(br#"{"asset":{"version":"2.1"},"buffers":[{"byteLength":240,"uri":"data:application/octet-stream;base64,eyJhc3NldCI6eyJ2ZXJzaW9uIjoiMi4xIn0sImJ1ZmZlcnMiOlt7ImJ5dGVMZW5ndGgiOjI3LCJ1cmkiOiJkYXRhOmFwcGxpY2F0aW9uL29jdGV0LXN0cmVhbTtiYXNlNjQsZXlKaGMzTmxkQ0k2ZXlKMlpYSnphVzl1SWpvaU1pNHhJbjE5In1dLCJidWZmZXJWaWV3cyI6W3siYnVmZmVyIjowLCJieXRlTGVuZ3RoIjoyN31dLCJmaWxlcyI6W3siYnVmZmVyVmlldyI6MCwibWltZVR5cGUiOiJtb2RlbC9nbHRmK2pzb24ifV19"}],"bufferViews":[{"buffer":0,"byteLength":240}],"files":[{"bufferView":0,"mimeType":"model/gltf+json"}]}"#, ValidationProfile::Gltf21Draft).unwrap();
    let resolver = |uri: &str| -> Result<Vec<u8>, crate::GltfError> {
        Err(crate::GltfError::ExternalResourceDenied(uri.into()))
    };
    let load = |import: &crate::Import| {
        import.load_asset(
            crate::FileIndex(0),
            &resolver,
            &crate::ResourceLimits::default(),
            ValidationProfile::Gltf21Draft,
            &crate::ExtensionRegistry::default(),
        )
    };
    let child = load(&root).unwrap();
    let leaf = load(&child).unwrap();
    assert!(leaf.document().files().into_iter().next().is_none());
    assert_eq!(leaf.provenance().len(), 2);
}

#[cfg(feature = "resources")]
#[test]
fn explicit_asset_loading_honors_chain_depth_limit() {
    let root = parse(
        br#"{"asset":{"version":"2.1"},"files":[{"uri":"child.gltf","mimeType":"model/gltf+json"}]}"#,
        ValidationProfile::Gltf21Draft,
    )
    .unwrap();
    let resolver = |uri: &str| {
        match uri {
        "child.gltf" => {
            Ok(br#"{"asset":{"version":"2.1"},"files":[{"uri":"leaf.gltf","mimeType":"model/gltf+json"}]}"#.to_vec())
        }
        "leaf.gltf" => Ok(br#"{"asset":{"version":"2.1"}}"#.to_vec()),
        _ => Err(crate::GltfError::ExternalResourceDenied(uri.into())),
    }
    };
    let limits = crate::ResourceLimits {
        max_external_asset_depth: Some(1),
        ..crate::ResourceLimits::default()
    };
    let child = root
        .load_asset(
            crate::FileIndex(0),
            &resolver,
            &limits,
            ValidationProfile::Gltf21Draft,
            &crate::ExtensionRegistry::default(),
        )
        .unwrap();
    assert!(child
        .load_asset(
            crate::FileIndex(0),
            &resolver,
            &limits,
            ValidationProfile::Gltf21Draft,
            &crate::ExtensionRegistry::default(),
        )
        .is_err());
}

#[cfg(feature = "strict-validation")]
#[test]
fn draft_validation_checks_file_reference_form() {
    let both = Document::from_json_bytes(
        br#"{"asset":{"version":"2.1"},"files":[{"uri":"child.gltf","bufferView":0,"mimeType":"model/gltf+json"}],"bufferViews":[{"buffer":0}],"buffers":[{"byteLength":0}]}"#,
    )
    .unwrap();
    assert!(both.validate(ValidationProfile::Gltf21Draft).is_err());
    let neither = Document::from_json_bytes(
        br#"{"asset":{"version":"2.1"},"files":[{"mimeType":"model/gltf+json"}]}"#,
    )
    .unwrap();
    assert!(neither.validate(ValidationProfile::Gltf21Draft).is_err());
    let missing_mime =
        Document::from_json_bytes(br#"{"asset":{"version":"2.1"},"files":[{"uri":"child.gltf"}]}"#)
            .unwrap();
    assert!(missing_mime
        .validate(ValidationProfile::Gltf21Draft)
        .is_err());
}

#[test]
fn import_reads_json() {
    let import = parse(
        br#"{"asset":{"version":"2.1"},"buffers":[]}"#,
        ValidationProfile::Gltf21Draft,
    )
    .unwrap();
    assert_eq!(
        import.document().to_json_bytes().unwrap(),
        br#"{"asset":{"version":"2.1"},"buffers":[]}"#
    );
}

#[cfg(feature = "draco-encode")]
mod compression_tests {
    use super::*;

    /// The accessor decides how decoded Draco integers are read.
    ///
    /// KHR_draco_mesh_compression makes the glTF accessor authoritative. A
    /// Draco attribute carries a normalization flag of its own, and third-party
    /// encoders leave it unset even for a normalized COLOR_0 — reading that
    /// flag handed consumers raw 0..65535 values, which saturate to white.
    ///
    /// Built here rather than round-tripped: this crate's own encoder writes
    /// the flag into the payload, so an encode/decode cycle cannot produce the
    /// disagreement that the files in the wild have.
    #[cfg(feature = "draco-decode")]
    #[test]
    fn draco_reading_takes_normalization_from_the_accessor() {
        use draco_core::{DataType, GeometryAttributeType, Mesh, PointAttribute};

        let mut mesh = Mesh::new();
        mesh.set_num_points(3);
        mesh.set_num_faces(1);
        mesh.set_face(
            draco_core::FaceIndex(0),
            [
                draco_core::PointIndex(0),
                draco_core::PointIndex(1),
                draco_core::PointIndex(2),
            ],
        );

        let mut position = PointAttribute::new();
        position.init(
            GeometryAttributeType::Position,
            3,
            DataType::Float32,
            false,
            3,
        );
        let position_id = mesh.add_attribute(position);

        // As a foreign encoder leaves it: the payload says not normalized.
        let mut color = PointAttribute::new();
        color.init(GeometryAttributeType::Color, 4, DataType::Uint16, false, 3);
        let color_id = mesh.add_attribute(color);

        let unique_id = |id: i32| mesh.attribute(id).unique_id();
        let contract = vec![
            ("POSITION".to_owned(), unique_id(position_id)),
            ("COLOR_0".to_owned(), unique_id(color_id)),
        ];
        let normalized = |semantic: &str| (semantic == "COLOR_0").then_some(true);

        let geometry = crate::PackedGeometry::from_draco_mesh_with_attributes(
            &mesh,
            &contract,
            &normalized,
            Vec::new(),
            crate::PrimitiveMode::Triangles,
        )
        .unwrap();

        let flag = |semantic: &str| {
            geometry
                .attributes()
                .iter()
                .find(|attribute| attribute.semantic() == semantic)
                .map(crate::PackedAttribute::normalized)
        };
        assert_eq!(flag("COLOR_0"), Some(true), "the accessor flag must win");
        assert_eq!(flag("POSITION"), Some(false), "and must not invent one");
    }

    #[test]
    fn draco_reads_quantized_normals_in_and_outside_the_stream() {
        use crate::container::{build_glb_from_json, GltfContainerFormat};
        use draco_core::{
            DataType, EncoderBuffer, EncoderOptions, GeometryAttributeType, Mesh, MeshEncoder,
            PointAttribute,
        };

        let normals = [0, 0, 127].repeat(3);
        for compressed in [false, true] {
            let mut mesh = Mesh::new();
            mesh.set_num_points(3);
            mesh.set_num_faces(1);
            mesh.set_face_from_indices(0, [0, 1, 2]);
            let mut position = PointAttribute::new();
            position.init(
                GeometryAttributeType::Position,
                3,
                DataType::Float32,
                false,
                3,
            );
            let position_id = mesh.add_attribute(position);
            let position_uid = mesh.attribute(position_id).unique_id();
            let normal_mapping = if compressed {
                let mut normal = PointAttribute::new();
                normal.init(GeometryAttributeType::Normal, 3, DataType::Int8, false, 3);
                assert!(normal.buffer_mut().try_write(0, &normals));
                let id = mesh.add_attribute(normal);
                format!(",\"NORMAL\":{}", mesh.attribute(id).unique_id())
            } else {
                String::new()
            };
            let mut options = EncoderOptions::new();
            options.set_global_int("encoding_method", 0);
            let mut encoder = MeshEncoder::new();
            encoder.set_mesh(mesh);
            let mut payload = EncoderBuffer::new();
            encoder.encode(&options, &mut payload).ok().unwrap();
            let mut bin = payload.data().to_vec();
            let payload_len = bin.len();
            bin.resize(payload_len.next_multiple_of(4), 0);
            let offset = bin.len();
            bin.extend_from_slice(&[0, 0, 127, 0].repeat(3));
            let view = if compressed { "" } else { r#""bufferView":1,"# };
            let json = format!(
                r#"{{
                "asset":{{"version":"2.0"}},
                "extensionsUsed":["KHR_draco_mesh_compression","KHR_mesh_quantization"],
                "extensionsRequired":["KHR_draco_mesh_compression","KHR_mesh_quantization"],
                "buffers":[{{"byteLength":{}}}],
                "bufferViews":[{{"buffer":0,"byteLength":{payload_len}}},
                    {{"buffer":0,"byteOffset":{offset},"byteLength":12,"byteStride":4}}],
                "accessors":[
                    {{"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[0,0,0]}},
                    {{{view}"componentType":5120,"normalized":true,"count":3,"type":"VEC3"}}
                ],
                "meshes":[{{"primitives":[{{"attributes":{{"POSITION":0,"NORMAL":1}},
                    "extensions":{{"KHR_draco_mesh_compression":{{"bufferView":0,"attributes":{{"POSITION":{position_uid}{normal_mapping}}}}}}}
                }}]}}]}} "#,
                bin.len()
            );
            let glb =
                build_glb_from_json(json.as_bytes(), &bin, GltfContainerFormat::GlbV2).unwrap();
            let mut import = parse(&glb, ValidationProfile::Gltf20).unwrap();
            let location = crate::PrimitiveIndex::new(crate::MeshIndex(0), 0);
            let geometry = import.read_primitive(location).unwrap();
            let normal = geometry
                .attributes()
                .iter()
                .find(|attr| attr.semantic() == "NORMAL")
                .unwrap();
            assert_eq!(normal.component_type(), crate::ComponentType::I8);
            assert!(normal.normalized());
            assert_eq!(normal.bytes(), normals);
            if compressed {
                let json = crate::JsonValue::parse(
                    format!(r#"{{"bufferView":0,"attributes":{{"POSITION":{position_uid}{normal_mapping}}}}}"#).as_bytes(),
                ).unwrap();
                let extension = crate::DracoPrimitiveExtension::from_json(&json).unwrap();
                let contract = crate::DracoPrimitiveContract::new()
                    .with_profile(ValidationProfile::Gltf20)
                    .with_attribute("POSITION", 3, false)
                    .with_attribute("NORMAL", 3, true);
                assert!(extension.decode(payload.data(), &contract).is_err());
                assert_eq!(
                    extension
                        .decode(payload.data(), &contract.with_mesh_quantization(true))
                        .unwrap(),
                    geometry,
                );
            }
            import.decompress_in_place().unwrap();
            assert_eq!(import.read_primitive(location).unwrap(), geometry);
        }
    }

    /// Compacting the buffers around a Draco payload keeps a `float64` view
    /// on eight bytes, as glTF 2.1 aligns it.
    #[test]
    fn compression_keeps_8_byte_components_aligned() {
        let input = br#"{"asset":{"version":"2.1"},
            "buffers":[{"byteLength":64,"uri":"data:application/octet-stream;base64,AAAAAAAAAAAAAAAAAACAPwAAAAAAAAAAAAAAAAAAgD8AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAD4Pw=="}],
            "bufferViews":[{"buffer":0,"byteLength":36},{"buffer":0,"byteOffset":40,"byteLength":12},
                           {"buffer":0,"byteOffset":56,"byteLength":8}],
            "accessors":[{"bufferView":0,"componentType":5126,"type":"VEC3","count":3,"min":[0,0,0],"max":[1,1,0]},
                         {"bufferView":1,"componentType":5126,"type":"VEC3","count":1,"min":[0,0,0],"max":[0,0,0]},
                         {"bufferView":2,"componentType":5130,"type":"SCALAR","count":1}],
            "meshes":[{"primitives":[{"attributes":{"POSITION":0}}]},
                      {"primitives":[{"attributes":{"POSITION":1,"_D":2},"mode":0}]}]}"#;
        let mut import = parse(input, ValidationProfile::Gltf21Draft).unwrap();
        import
            .compress_primitive(crate::MeshIndex(0), 0, crate::CompressionOptions::default())
            .unwrap();
        let root = import.document().as_value();
        let accessor = root["accessors"]
            .as_array()
            .unwrap()
            .iter()
            .find(|accessor| accessor["componentType"].as_u64() == Some(5130))
            .unwrap();
        let view = accessor["bufferView"].as_u64().unwrap() as usize;
        let offset = root["bufferViews"][view]["byteOffset"]
            .as_u64()
            .unwrap_or(0);
        assert_eq!(offset % 8, 0, "float64 view at {offset}");
        let bytes = &import.resources.buffers[0][offset as usize..][..8];
        assert_eq!(bytes, 1.5f64.to_le_bytes());
    }

    /// Rewriting a primitive's geometry -- the fallback of a compressed one,
    /// or decompression -- moves a unique ID from an accessor nothing uses any
    /// more to the one that replaced it; an accessor still used elsewhere
    /// keeps its ID.
    #[test]
    fn rewriting_a_primitive_moves_unique_ids_with_its_accessors() {
        let input = br#"{"asset":{"version":"2.1"},
            "buffers":[{"byteLength":36,"uri":"data:application/octet-stream;base64,AAAAAAAAAAAAAAAAAACAPwAAAAAAAAAAAAAAAAAAgD8AAAAA"}],
            "bufferViews":[{"buffer":0,"byteLength":36}],
            "accessors":[{"bufferView":0,"componentType":5126,"type":"VEC3","count":3,"min":[0,0,0],"max":[1,1,0]},
                         {"bufferView":0,"componentType":5126,"type":"VEC3","count":3,"min":[0,0,0],"max":[1,1,0]}],
            "meshes":[{"primitives":[{"attributes":{"POSITION":0,"NORMAL":1}}]},
                      {"primitives":[{"attributes":{"POSITION":1},"mode":0}]}],
            "uniqueIds":{"position":{"pointer":"/accessors/0/count"},"shared":{"pointer":"/accessors/1"}}}"#;
        let position = |import: &crate::Import| {
            let document = import.document();
            let accessor = document.as_value()["meshes"][0]["primitives"][0]["attributes"]
                ["POSITION"]
                .as_u64()
                .unwrap();
            let pointers: Vec<(String, String)> = document
                .unique_ids()
                .map(|(uid, pointer)| (uid.to_owned(), pointer.to_owned()))
                .collect();
            (accessor, pointers)
        };
        let fallback = crate::CompressionOptions {
            mode: crate::CompressionMode::Fallback,
            ..crate::CompressionOptions::default()
        };
        let mut import = parse(input, ValidationProfile::Gltf21Draft).unwrap();
        import
            .compress_primitive(crate::MeshIndex(0), 0, fallback)
            .unwrap();
        let (accessor, pointers) = position(&import);
        assert_ne!(accessor, 0);
        assert_eq!(
            pointers,
            [
                ("position".into(), format!("/accessors/{accessor}/count")),
                ("shared".into(), "/accessors/1".into())
            ]
        );
        let mut import = parse(input, ValidationProfile::Gltf21Draft).unwrap();
        import
            .compress_primitive(crate::MeshIndex(0), 0, crate::CompressionOptions::default())
            .unwrap();
        import.decompress_in_place().unwrap();
        let (accessor, pointers) = position(&import);
        assert_eq!(pointers[0].1, format!("/accessors/{accessor}/count"));
    }

    /// A replacement accessor keeps the `name` and `extras` of the one it
    /// replaces, so a unique ID naming either moves with it, and gets bounds
    /// where the old one had them.
    #[test]
    fn rewriting_a_primitive_keeps_what_describes_its_accessors() {
        let input = br#"{"asset":{"version":"2.1"},
            "buffers":[{"byteLength":60,"uri":"data:application/octet-stream;base64,AAAAAAAAAAAAAAAAAACAPwAAAAAAAAAAAAAAAAAAgD8AAAAAAAAAAAAAAAAAAIA/AAAAAAAAAAAAAAA/"}],
            "bufferViews":[{"buffer":0,"byteLength":36},{"buffer":0,"byteOffset":36,"byteLength":24}],
            "accessors":[{"bufferView":0,"componentType":5126,"type":"VEC3","count":3,"min":[0,0,0],"max":[1,1,0],
                          "name":"corner","extras":{"tag":1}},
                         {"bufferView":1,"componentType":5126,"type":"VEC2","count":3,"min":[0,0],"max":[1,1],
                          "name":"uv"}],
            "meshes":[{"primitives":[{"attributes":{"POSITION":0,"TEXCOORD_0":1}}]}],
            "uniqueIds":{"name":{"pointer":"/accessors/0/name"},"tag":{"pointer":"/accessors/0/extras/tag"},
                         "uv":{"pointer":"/accessors/1/max"}}}"#;
        let fallback = crate::CompressionOptions {
            mode: crate::CompressionMode::Fallback,
            ..crate::CompressionOptions::default()
        };
        let mut import = parse(input, ValidationProfile::Gltf21Draft).unwrap();
        import
            .compress_primitive(crate::MeshIndex(0), 0, fallback)
            .unwrap();
        let root = import.document().as_value();
        let attributes = &root["meshes"][0]["primitives"][0]["attributes"];
        let position = &root["accessors"][attributes["POSITION"].as_u64().unwrap() as usize];
        let uv = &root["accessors"][attributes["TEXCOORD_0"].as_u64().unwrap() as usize];
        assert_eq!(position["name"].as_str(), Some("corner"));
        assert_eq!(position["extras"]["tag"].as_u64(), Some(1));
        assert_eq!(uv["name"].as_str(), Some("uv"));
        assert!(uv.get("min").is_some() && uv.get("max").is_some());
        let named: Vec<&str> = import
            .document()
            .unique_ids()
            .filter_map(|(uid, _)| import.document().unique_id(uid).map(|_| uid))
            .collect();
        assert_eq!(named, ["name", "tag", "uv"]);
    }

    /// A unique ID moves to a replacement accessor only as far as the
    /// replacement has what it names: an ID naming a member the replacement
    /// lacks refuses the rewrite, leaving the import as it was, and one
    /// naming an accessor an extension still holds -- or may hold, having no
    /// handler to say -- stays where it is.
    #[test]
    fn rewriting_a_primitive_refuses_or_keeps_ids_it_cannot_move() {
        let input = |unique_ids: &str| {
            format!(
                r#"{{"asset":{{"version":"2.1"}},
                "extensionsUsed":["VENDOR_accessor_ref"],
                "extensions":{{"VENDOR_accessor_ref":{{"accessor":0}}}},
                "buffers":[{{"byteLength":36,"uri":"data:application/octet-stream;base64,AAAAAAAAAAAAAAAAAACAPwAAAAAAAAAAAAAAAAAAgD8AAAAA"}}],
                "bufferViews":[{{"buffer":0,"byteLength":36}}],
                "accessors":[{{"bufferView":0,"byteOffset":0,"componentType":5126,"type":"VEC3","count":3,"min":[0,0,0],"max":[1,1,0]}}],
                "meshes":[{{"primitives":[{{"attributes":{{"POSITION":0}}}}]}}],
                "uniqueIds":{unique_ids}}}"#
            )
        };
        let fallback = crate::CompressionOptions {
            mode: crate::CompressionMode::Fallback,
            ..crate::CompressionOptions::default()
        };
        let parse = |registry: &ExtensionRegistry, json: &str| {
            crate::parse_with_options(
                json.as_bytes(),
                None,
                None,
                &crate::ResourceLimits::default(),
                &crate::DracoDecodeOptions::default(),
                ValidationProfile::Gltf21Draft,
                registry,
            )
            .unwrap()
        };
        let mut registry = ExtensionRegistry::default();
        registry.register(VendorAccessorRef).unwrap();

        // Held by the extension, the accessor keeps its ID.
        let mut held = parse(
            &registry,
            &input(r#"{"p":{"pointer":"/accessors/0/byteOffset"}}"#),
        );
        held.compress_primitive(crate::MeshIndex(0), 0, fallback)
            .unwrap();
        assert_eq!(
            held.document().unique_ids().collect::<Vec<_>>(),
            [("p", "/accessors/0/byteOffset")]
        );
        // Unregistered, the extension may hold it all the same, so it does.
        let mut unknown = parse(
            &ExtensionRegistry::default(),
            &input(r#"{"p":{"pointer":"/accessors/0/byteOffset"}}"#),
        );
        unknown
            .compress_primitive(crate::MeshIndex(0), 0, fallback)
            .unwrap();
        assert_eq!(
            unknown.document().unique_ids().collect::<Vec<_>>(),
            [("p", "/accessors/0/byteOffset")]
        );

        // Not held, it would move to a replacement with no `byteOffset`.
        let mut registry = ExtensionRegistry::default();
        registry.register(VendorAccessorRef).unwrap();
        let json = input(r#"{"p":{"pointer":"/accessors/0/byteOffset"}}"#)
            .replace(r#""accessor":0"#, r#""accessor":1"#)
            .replace(
                r#""max":[1,1,0]}],"#,
                r#""max":[1,1,0]},{"bufferView":0,"componentType":5126,"type":"SCALAR","count":1}],"#,
            );
        let mut orphaned = parse(&registry, &json);
        let before = orphaned.document().to_json_bytes().unwrap();
        assert!(orphaned
            .compress_primitive(crate::MeshIndex(0), 0, fallback)
            .is_err());
        assert_eq!(orphaned.document().to_json_bytes().unwrap(), before);
    }

    /// Compaction keeps `uint64` sparse indices on eight bytes, as glTF 2.1
    /// aligns them, though no accessor has 8-byte components.
    #[test]
    fn compression_keeps_uint64_sparse_indices_aligned() {
        let input = br#"{"asset":{"version":"2.1"},
            "buffers":[{"byteLength":68,"uri":"data:application/octet-stream;base64,AAAAPwAAAAAAAAAAAAAAAAAAAAAAAIA/AAAAAAAAAAAAAAAAAACAPwAAAAAAAAAAAAAAAAAAAAAAAIA/AACAPwAAgD8="}],
            "bufferViews":[{"buffer":0,"byteLength":4},{"buffer":0,"byteOffset":8,"byteLength":36},
                           {"buffer":0,"byteOffset":48,"byteLength":8},{"buffer":0,"byteOffset":56,"byteLength":12}],
            "accessors":[{"bufferView":1,"componentType":5126,"type":"VEC3","count":3,"min":[0,0,0],"max":[1,1,0]},
                         {"componentType":5126,"type":"VEC3","count":1,"min":[1,1,1],"max":[1,1,1],
                           "sparse":{"count":1,"indices":{"bufferView":2,"componentType":5135},"values":{"bufferView":3}}},
                         {"bufferView":0,"componentType":5126,"type":"SCALAR","count":1}],
            "meshes":[{"primitives":[{"attributes":{"POSITION":0}}]},
                      {"primitives":[{"attributes":{"POSITION":1,"_D":2},"mode":0}]}]}"#;
        let mut import = parse(input, ValidationProfile::Gltf21Draft).unwrap();
        import
            .compress_primitive(crate::MeshIndex(0), 0, crate::CompressionOptions::default())
            .unwrap();
        import
            .document()
            .validate(ValidationProfile::Gltf21Draft)
            .unwrap();
    }

    /// Compaction renumbers accessors and buffer views; a unique ID naming
    /// one moves with it, and one naming what compaction drops or rebuilds is
    /// refused with the import unchanged.
    #[test]
    fn compression_keeps_unique_ids_naming_their_element() {
        let input = |unique_ids: &str| {
            format!(
                r#"{{"asset":{{"version":"2.1"}},
            "buffers":[{{"byteLength":64,"uri":"data:application/octet-stream;base64,AAAAAAAAAAAAAAAAAACAPwAAAAAAAAAAAAAAAAAAgD8AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAD4Pw=="}}],
            "bufferViews":[{{"buffer":0,"byteLength":36,"name":"v0"}},
                           {{"buffer":0,"byteOffset":40,"byteLength":12,"name":"v1"}},
                           {{"buffer":0,"byteOffset":56,"byteLength":8,"name":"v2"}}],
            "accessors":[{{"bufferView":0,"componentType":5126,"type":"VEC3","count":3,"min":[0,0,0],"max":[1,1,0]}},
                         {{"bufferView":1,"componentType":5126,"type":"VEC3","count":1,"min":[0,0,0],"max":[0,0,0],"name":"a1"}},
                         {{"bufferView":2,"componentType":5130,"type":"SCALAR","count":1}},
                         {{"bufferView":2,"componentType":5130,"type":"SCALAR","count":1,"name":"a3"}}],
            "meshes":[{{"primitives":[{{"attributes":{{"POSITION":0}}}}]}},
                      {{"primitives":[{{"attributes":{{"POSITION":1,"_D":2}},"mode":0}}]}}],
            "uniqueIds":{unique_ids}}}"#
            )
        };
        let compress = |unique_ids: &str| {
            let mut import =
                parse(input(unique_ids).as_bytes(), ValidationProfile::Gltf21Draft).unwrap();
            let before = import.document().as_value().clone();
            let result = import.compress_primitive(
                crate::MeshIndex(0),
                0,
                crate::CompressionOptions::default(),
            );
            if result.is_err() {
                assert_eq!(import.document().as_value(), &before);
            }
            (import, result)
        };
        let (import, result) = compress(
            r#"{"view":{"pointer":"/bufferViews/1/name"},"accessor":{"pointer":"/accessors/1"},
                "position":{"pointer":"/accessors/0/count"}}"#,
        );
        result.unwrap();
        let document = import.document();
        assert_eq!(document.unique_id("view").unwrap().as_str(), Some("v1"));
        let accessor = document.unique_id("accessor").unwrap();
        assert_eq!(
            accessor.get("name").and_then(crate::JsonRef::as_str),
            Some("a1")
        );
        // The compressed primitive's accessor is replaced by a copy laid out
        // for the Draco stream, and the ID follows it there; the source's
        // `bufferView`, which the copy lacks, is refused below.
        let position = document.as_value()["meshes"][0]["primitives"][0]["attributes"]["POSITION"]
            .as_u64()
            .unwrap();
        let (_, pointer) = document
            .unique_ids()
            .find(|(uid, _)| *uid == "position")
            .unwrap();
        assert_eq!(pointer, format!("/accessors/{position}/count"));
        for pointer in ["/accessors/3", "/buffers/0/uri", "/accessors/0/bufferView"] {
            let (_, result) = compress(&format!(r#"{{"id":{{"pointer":"{pointer}"}}}}"#));
            assert!(result.is_err(), "{pointer}");
        }
    }

    #[test]
    fn compression_appends_a_decodable_draco_payload() {
        let input = br#"{"asset":{"version":"2.0"},"buffers":[{"byteLength":36,"uri":"data:application/octet-stream;base64,AAAAAAAAAAAAAAAAAACAPwAAAAAAAAAAAAAAAAAAgD8AAAAA"}],"bufferViews":[{"buffer":0,"byteLength":36}],"accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]}],"meshes":[{"primitives":[{"attributes":{"POSITION":0}}]}]}"#;
        let mut import = parse(input, ValidationProfile::Gltf20).unwrap();
        let report = import
            .compress_primitive(crate::MeshIndex(0), 0, crate::CompressionOptions::default())
            .unwrap();
        assert_eq!(report.mode, crate::CompressionMode::DracoOnly);
        assert_eq!(report.compressed_primitives, 1);
        assert!(report.encoded_bytes > 0);
        assert!(report.output_bytes >= report.encoded_bytes);
        assert_eq!(
            report.reclaimed_bytes,
            36usize.saturating_sub(report.output_bytes)
        );
        let primitive = import.draco_primitives().next().unwrap();
        assert_eq!(
            import
                .decode_draco_primitive(primitive)
                .unwrap()
                .num_faces(),
            1
        );
        import
            .document()
            .validate(ValidationProfile::Gltf20)
            .unwrap();
        assert!(import.document().as_value()["extensionsRequired"]
            .as_array()
            .unwrap()
            .iter()
            .any(|value| value.as_str() == Some(crate::KHR_DRACO_MESH_COMPRESSION)));
        let accessor = import
            .document()
            .primitive(crate::MeshIndex(0), 0)
            .unwrap()
            .attributes()
            .unwrap()
            .iter()
            .next()
            .unwrap()
            .1
            .as_u64()
            .unwrap() as usize;
        let accessor = import
            .document()
            .accessor(crate::AccessorIndex(accessor))
            .unwrap();
        assert!(accessor.buffer_view().is_none());
        assert_eq!(accessor.count(), Some(3));
        for bound in ["min", "max"] {
            let values = accessor
                .value()
                .get(bound)
                .and_then(crate::JsonRef::as_array);
            assert_eq!(values.map(crate::JsonArray::len), Some(3));
        }
    }

    /// Four points forming a unit-square strip: (0,0,0)-(1,0,0)-(0,1,0)-(1,1,0),
    /// mode 5, no index accessor. Draco has no notion of a strip, so
    /// compression has to unwind it into the two triangles the strip actually
    /// draws -- (0,1,2) and (2,1,3) by glTF's own strip convention -- before
    /// encoding, and the output primitive has to stop claiming `mode: 5`
    /// afterward: nothing about the Draco stream is a strip any more.
    #[test]
    fn compression_unwinds_a_triangle_strip_before_encoding() {
        let input = br#"{"asset":{"version":"2.0"},"buffers":[{"byteLength":48,"uri":"data:application/octet-stream;base64,AAAAAAAAAAAAAAAAAACAPwAAAAAAAAAAAAAAAAAAgD8AAAAAAACAPwAAgD8AAAAA"}],"bufferViews":[{"buffer":0,"byteLength":48}],"accessors":[{"bufferView":0,"componentType":5126,"count":4,"type":"VEC3","min":[0,0,0],"max":[1,1,0]}],"meshes":[{"primitives":[{"mode":5,"attributes":{"POSITION":0}}]}]}"#;
        let mut import = parse(input, ValidationProfile::Gltf20).unwrap();
        import
            .compress_primitive(crate::MeshIndex(0), 0, crate::CompressionOptions::default())
            .unwrap();

        let primitive = import.document().primitive(crate::MeshIndex(0), 0).unwrap();
        assert_eq!(
            primitive.mode(),
            4,
            "a strip has nothing left to mean once Draco has flattened it"
        );

        let triangles = decode_triangle_vertex_sets(
            &import
                .read_primitive(crate::PrimitiveIndex::new(crate::MeshIndex(0), 0))
                .unwrap(),
        );
        assert_triangle_sets_match(
            &triangles,
            &[
                [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
                [[0.0, 1.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0]],
            ],
        );
    }

    /// The same four points, mode 6: a fan roots every triangle at vertex 0,
    /// so it draws (0,1,2) and (0,2,3) instead of the strip's pairing --
    /// different triangles from the same vertices, which is exactly what
    /// distinguishes a fan from a strip and worth pinning separately.
    #[test]
    fn compression_unwinds_a_triangle_fan_before_encoding() {
        let input = br#"{"asset":{"version":"2.0"},"buffers":[{"byteLength":48,"uri":"data:application/octet-stream;base64,AAAAAAAAAAAAAAAAAACAPwAAAAAAAAAAAAAAAAAAgD8AAAAAAACAPwAAgD8AAAAA"}],"bufferViews":[{"buffer":0,"byteLength":48}],"accessors":[{"bufferView":0,"componentType":5126,"count":4,"type":"VEC3","min":[0,0,0],"max":[1,1,0]}],"meshes":[{"primitives":[{"mode":6,"attributes":{"POSITION":0}}]}]}"#;
        let mut import = parse(input, ValidationProfile::Gltf20).unwrap();
        import
            .compress_primitive(crate::MeshIndex(0), 0, crate::CompressionOptions::default())
            .unwrap();

        let primitive = import.document().primitive(crate::MeshIndex(0), 0).unwrap();
        assert_eq!(primitive.mode(), 4);

        let triangles = decode_triangle_vertex_sets(
            &import
                .read_primitive(crate::PrimitiveIndex::new(crate::MeshIndex(0), 0))
                .unwrap(),
        );
        assert_triangle_sets_match(
            &triangles,
            &[
                [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
                [[0.0, 0.0, 0.0], [0.0, 1.0, 0.0], [1.0, 1.0, 0.0]],
            ],
        );
    }

    /// Decodes a compressed primitive's positions and index buffer into one
    /// `[position; 3]` per triangle, with each coordinate snapped to the
    /// nearest of 0.0/1.0 -- the two extremes every fixture in this file
    /// uses -- so a comparison doesn't have to guess how close Draco's
    /// default quantization keeps them.
    fn decode_triangle_vertex_sets(geometry: &crate::PackedGeometry) -> Vec<[[f32; 3]; 3]> {
        let snap = |value: f32| if value > 0.5 { 1.0 } else { 0.0 };
        let positions: Vec<[f32; 3]> = geometry.attributes()[0]
            .bytes()
            .as_chunks::<12>()
            .0
            .iter()
            .map(|point| {
                std::array::from_fn(|component| {
                    let bytes = point[component * 4..component * 4 + 4].try_into().unwrap();
                    snap(f32::from_le_bytes(bytes))
                })
            })
            .collect();
        let indices: Vec<u32> = geometry
            .indices()
            .unwrap()
            .bytes()
            .as_chunks::<4>()
            .0
            .iter()
            .map(|chunk| u32::from_le_bytes(*chunk))
            .collect();
        indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|face| face.map(|index| positions[index as usize]))
            .collect()
    }

    /// Compares two lists of triangles up to face order and up to each
    /// triangle's own corner order -- both of which Draco's connectivity
    /// encoding is free to change without changing the geometry.
    fn assert_triangle_sets_match(actual: &[[[f32; 3]; 3]], expected: &[[[f32; 3]; 3]]) {
        let normalize = |triangle: &[[f32; 3]; 3]| {
            let mut corners = *triangle;
            corners.sort_by(|a, b| a.partial_cmp(b).unwrap());
            corners
        };
        let mut actual: Vec<_> = actual.iter().map(normalize).collect();
        let mut expected: Vec<_> = expected.iter().map(normalize).collect();
        actual.sort_by(|a, b| a.partial_cmp(b).unwrap());
        expected.sort_by(|a, b| a.partial_cmp(b).unwrap());
        assert_eq!(actual, expected);
    }

    /// The caller's Draco ceilings travel from `ImportOptions` through the
    /// import into every decode, and the failure reaches the caller with its
    /// kind intact: `LimitExceeded` is the caller's own policy refusing a
    /// large file, and a generic error would make it indistinguishable from
    /// the decoder refusing a malformed one -- the exact collapse
    /// `draco-core` once had across twelve re-wrapped errors.
    /// A Draco point-cloud stream decodes only with the feature that reads
    /// one, and without it fails with an error that names what is missing.
    #[cfg(feature = "draco-encode")]
    #[test]
    fn point_cloud_streams_decode_only_with_their_feature() {
        use draco_core::{
            DataType, EncoderBuffer, EncoderOptions, GeometryAttributeType, PointAttribute,
            PointCloud, PointCloudEncoder,
        };

        let mut cloud = PointCloud::new();
        cloud.set_num_points(3);
        let mut position = PointAttribute::new();
        position.init(
            GeometryAttributeType::Position,
            3,
            DataType::Float32,
            false,
            3,
        );
        for (index, value) in [0f32, 0., 0., 1., 0., 0., 0., 1., 0.].iter().enumerate() {
            position.buffer_mut().write(index * 4, &value.to_le_bytes());
        }
        cloud.add_attribute(position);
        let mut encoder = PointCloudEncoder::new();
        encoder.set_point_cloud(cloud);
        let mut buffer = EncoderBuffer::new();
        encoder.encode(&EncoderOptions::new(), &mut buffer).unwrap();

        let decoded = crate::draco_primitive::decode_payload(
            buffer.data(),
            &crate::DracoDecodeOptions::default(),
        );
        if cfg!(feature = "draco-point-cloud-decode") {
            assert_eq!(decoded.unwrap().num_points(), 3);
        } else {
            let error = decoded.unwrap_err().to_string();
            assert!(
                error.contains("Point cloud decode support is disabled"),
                "{error}"
            );
        }
    }

    /// The threads a caller sets travel with the limits into the import, and
    /// so to every decode it makes, and a Draco primitive decodes the same on
    /// the machine's threads as on one.
    #[cfg(all(feature = "draco-encode", feature = "draco-decode"))]
    #[test]
    fn draco_decode_threads_travel_with_the_import() {
        use draco_core::DecodeLimits;

        let input = br#"{"asset":{"version":"2.0"},"buffers":[{"byteLength":36,"uri":"data:application/octet-stream;base64,AAAAAAAAAAAAAAAAAACAPwAAAAAAAAAAAAAAAAAAgD8AAAAA"}],"bufferViews":[{"buffer":0,"byteLength":36}],"accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]}],"meshes":[{"primitives":[{"attributes":{"POSITION":0}}]}]}"#;
        let mut import = crate::parse(input, ValidationProfile::Gltf20).unwrap();
        import
            .compress_primitive(crate::MeshIndex(0), 0, crate::CompressionOptions::default())
            .unwrap();
        let glb = import.to_bytes(crate::OutputFormat::GlbV2).unwrap();

        let limits = DecodeLimits::default().with_max_faces(7);
        let decode = |threads: i32| {
            let options = crate::ImportOptions {
                draco_decode_limits: limits,
                draco_decode_threads: threads,
                ..crate::ImportOptions::default()
            };
            let import = crate::import_slice_with_options(&glb, &options).unwrap();
            assert_eq!(
                import.draco_decode,
                crate::DracoDecodeOptions::default()
                    .with_limits(limits)
                    .with_threads(threads)
            );
            let primitive = import.draco_primitives().next().unwrap();
            let mesh = import.decode_draco_primitive(primitive).unwrap();
            (mesh.num_points(), mesh.num_faces())
        };
        assert_eq!(decode(0), decode(1));
        assert_eq!(crate::ImportOptions::default().draco_decode_threads, 1);
    }

    /// A GLB of one mesh with `count` primitives, each a strip of quads of its
    /// own length and depth, and every fifth one left uncompressed so the
    /// ordinary accessor path is read among the Draco ones.
    #[cfg(all(feature = "draco-encode", feature = "draco-decode"))]
    fn glb_of_many_primitives(count: usize) -> Vec<u8> {
        let strip = |primitive: usize| {
            let quads = 2 + primitive % 7;
            let mut positions = Vec::new();
            for column in 0..=quads {
                for row in 0..2 {
                    for value in [column as f32, row as f32, primitive as f32] {
                        positions.extend_from_slice(&value.to_le_bytes());
                    }
                }
            }
            let mut indices = Vec::new();
            for quad in 0..quads as u16 {
                let corner = quad * 2;
                for index in [
                    corner,
                    corner + 2,
                    corner + 1,
                    corner + 1,
                    corner + 2,
                    corner + 3,
                ] {
                    indices.extend_from_slice(&index.to_le_bytes());
                }
            }
            crate::PackedGeometry::new(
                crate::PrimitiveMode::Triangles,
                vec![crate::PackedAttribute::new(
                    "POSITION",
                    (quads + 1) * 2,
                    3,
                    crate::ComponentType::F32,
                    false,
                    positions,
                )
                .unwrap()],
                Some(
                    crate::PackedIndices::new(quads * 6, crate::ComponentType::U16, indices)
                        .unwrap(),
                ),
            )
            .unwrap()
        };
        let mut import = crate::Import::from_geometry(
            &strip(0),
            ValidationProfile::Gltf20,
            crate::GeometryWriteOptions::default(),
        )
        .unwrap();
        for primitive in 1..count {
            import
                .push_primitive(
                    crate::MeshIndex(0),
                    &strip(primitive),
                    crate::GeometryWriteOptions::default(),
                )
                .unwrap();
        }
        for primitive in (0..count).filter(|primitive| primitive % 5 != 3) {
            import
                .compress_primitive(
                    crate::MeshIndex(0),
                    primitive,
                    crate::CompressionOptions::default(),
                )
                .unwrap();
        }
        import.to_bytes(crate::OutputFormat::GlbV2).unwrap()
    }

    #[cfg(all(feature = "draco-encode", feature = "draco-decode"))]
    fn import_with_threads(
        glb: &[u8],
        threads: i32,
        limits: draco_core::DecodeLimits,
    ) -> crate::Import {
        let options = crate::ImportOptions {
            draco_decode_limits: limits,
            draco_decode_threads: threads,
            ..crate::ImportOptions::default()
        };
        crate::import_slice_with_options(glb, &options).unwrap()
    }

    /// Reading primitives together gives what reading them one by one gives,
    /// geometry for geometry and in the order asked, on any thread count.
    #[cfg(all(feature = "draco-encode", feature = "draco-decode"))]
    #[test]
    fn read_primitives_matches_reading_each_on_any_thread_count() {
        let glb = glb_of_many_primitives(24);
        let mut primitives: Vec<_> = (0..24)
            .map(|primitive| crate::PrimitiveIndex::new(crate::MeshIndex(0), primitive))
            .collect();
        // Out of document order, and one primitive twice.
        primitives.reverse();
        primitives.push(crate::PrimitiveIndex::new(crate::MeshIndex(0), 5));

        let one_thread = import_with_threads(&glb, 1, draco_core::DecodeLimits::default());
        let expected: Vec<_> = primitives
            .iter()
            .map(|&primitive| one_thread.read_primitive(primitive).unwrap())
            .collect();
        for threads in [1, 2, 4, 0] {
            let import = import_with_threads(&glb, threads, draco_core::DecodeLimits::default());
            assert_eq!(
                import.read_primitives(&primitives).unwrap(),
                expected,
                "threads {threads}"
            );
        }
        assert!(one_thread.read_primitives(&[]).unwrap().is_empty());
    }

    /// With several primitives over the caller's ceiling, the error is the
    /// first one in the order asked, as a loop of `read_primitive` meets it.
    #[cfg(all(feature = "draco-encode", feature = "draco-decode"))]
    #[test]
    fn read_primitives_reports_the_first_failure_in_order() {
        let glb = glb_of_many_primitives(24);
        let primitives: Vec<_> = (0..24)
            .map(|primitive| crate::PrimitiveIndex::new(crate::MeshIndex(0), primitive))
            .collect();
        // Strips of more than five quads have more than ten faces.
        let limits = draco_core::DecodeLimits::default().with_max_faces(10);

        let one_thread = import_with_threads(&glb, 1, limits);
        let expected = primitives
            .iter()
            .find_map(|&primitive| one_thread.read_primitive(primitive).err())
            .expect("some primitive is over the ceiling")
            .to_string();
        for threads in [1, 2, 4, 0] {
            let import = import_with_threads(&glb, threads, limits);
            let error = import.read_primitives(&primitives).unwrap_err();
            assert_eq!(error.to_string(), expected, "threads {threads}");
        }
    }

    /// Decompressing finds the root arrays it appends to once for the whole
    /// pass: a root lookup scans every member, and a root may carry any
    /// number of unknown ones, so a lookup per primitive was quadratic.
    #[cfg(all(feature = "draco-encode", feature = "draco-decode"))]
    #[test]
    fn decompress_in_place_is_linear_in_root_members() {
        let glb = glb_of_many_primitives(300);
        let bloated = |members: usize| {
            let mut import = parse(&glb, ValidationProfile::Gltf20).unwrap();
            let root = import
                .document_mut()
                .as_value_mut()
                .as_object_mut()
                .unwrap();
            // Ahead of the arrays, where a lookup has to pass every one.
            root.splice(
                0..0,
                (0..members).map(|index| (format!("x{index}"), crate::JsonValue::Null)),
            );
            import
        };
        let fastest = |run: &dyn Fn() -> std::time::Duration| (0..2).map(|_| run()).min().unwrap();
        let decompress = |members: usize| {
            fastest(&|| {
                let mut import = bloated(members);
                let start = std::time::Instant::now();
                import.decompress_in_place().unwrap();
                start.elapsed()
            })
        };
        // What one linear pass over the bloated root costs, as a unit: a
        // lookup per primitive costs some hundreds of them, one per pass a
        // few.
        let pass = fastest(&|| {
            let import = bloated(100_000);
            let start = std::time::Instant::now();
            std::hint::black_box(import.clone());
            start.elapsed()
        });
        let (plain, wide) = (decompress(0), decompress(100_000));
        assert!(
            wide < plain + pass * 40,
            "{wide:?} with 100000 members, {plain:?} without, {pass:?} a pass"
        );
    }

    /// Decompressing a scene in place writes the same file on any thread count.
    #[cfg(all(feature = "draco-encode", feature = "draco-decode", feature = "write"))]
    #[test]
    fn decompress_in_place_writes_the_same_bytes_on_any_thread_count() {
        let glb = glb_of_many_primitives(24);
        let decompressed = |threads: i32| {
            let mut import =
                import_with_threads(&glb, threads, draco_core::DecodeLimits::default());
            import.decompress_in_place().unwrap();
            assert_eq!(import.draco_primitives().count(), 0);
            import.to_bytes(crate::OutputFormat::GlbV2).unwrap()
        };
        let expected = decompressed(1);
        for threads in [2, 4, 0] {
            assert!(decompressed(threads) == expected, "threads {threads}");
        }
    }

    #[cfg(all(feature = "draco-encode", feature = "draco-decode"))]
    #[test]
    fn draco_decode_limits_refuse_a_primitive_over_the_ceiling_and_keep_the_kind() {
        use draco_core::status::ErrorKind;
        use draco_core::DecodeLimits;

        let input = br#"{"asset":{"version":"2.0"},"buffers":[{"byteLength":36,"uri":"data:application/octet-stream;base64,AAAAAAAAAAAAAAAAAACAPwAAAAAAAAAAAAAAAAAAgD8AAAAA"}],"bufferViews":[{"buffer":0,"byteLength":36}],"accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]}],"meshes":[{"primitives":[{"attributes":{"POSITION":0}}]}]}"#;
        let mut import = crate::parse(input, ValidationProfile::Gltf20).unwrap();
        import
            .compress_primitive(crate::MeshIndex(0), 0, crate::CompressionOptions::default())
            .unwrap();
        // A self-contained GLB, so the re-import reads the very buffer the
        // encoder wrote.
        let glb = import.to_bytes(crate::OutputFormat::GlbV2).unwrap();

        // A ceiling of zero faces refuses the one-face primitive outright. The
        // points ceiling is the wrong knob here: a mesh decode checks faces
        // and decoded bytes -- its point count comes out of the connectivity,
        // not the header -- and this fixture is the smallest mesh there is.
        let options = crate::ImportOptions {
            draco_decode_limits: DecodeLimits::default().with_max_faces(0),
            ..crate::ImportOptions::default()
        };
        let import = crate::import_slice_with_options(&glb, &options).unwrap();
        let primitive = import.draco_primitives().next().unwrap();
        let error = import
            .decode_draco_primitive(primitive)
            .expect_err("a decoded face over a ceiling of zero");
        assert!(
            error.is_decode_limit_exceeded(),
            "a caller should be able to ask without matching two levels deep: {error:?}",
        );
        match error {
            crate::Error::Decode(error) => {
                assert_eq!(error.kind(), ErrorKind::LimitExceeded);
            }
            other => panic!("the kind collapsed on the way out: {other:?}"),
        }

        // And the question separates the two refusals rather than answering
        // yes to any decode failure: a truncated payload is the file being
        // wrong, which no ceiling of the caller's produced.
        let mut broken = glb.clone();
        let tail = broken.len() - 8;
        broken.truncate(tail);
        if let Ok(import) = crate::import_slice(&broken, None) {
            if let Some(primitive) = import.draco_primitives().next() {
                if let Err(error) = import.decode_draco_primitive(primitive) {
                    assert!(
                        !error.is_decode_limit_exceeded(),
                        "a malformed stream is not the caller's ceiling: {error:?}",
                    );
                }
            }
        }

        // The same document under the defaults decodes: the refusal is the
        // caller's ceiling, not the file.
        let import = crate::import_slice(&glb, None).unwrap();
        let primitive = import.draco_primitives().next().unwrap();
        let decoded = import.decode_draco_primitive(primitive).unwrap();
        assert_eq!(decoded.num_points(), 3);
        assert_eq!(decoded.num_faces(), 1);
    }

    /// The shape `KHR_gaussian_splatting` actually arrives in.
    ///
    /// The list test above puts its extension on a material, which is the
    /// cheap way to exercise the whole-document check but not how a splat
    /// asset is built: the extension sits on a POINTS primitive whose
    /// attributes carry the payload, next to ordinary geometry that is what
    /// anyone reaches for compression to shrink. This pins the pair --
    /// the triangles compress, and the splat primitive comes through with its
    /// mode, its extension and its own attributes untouched.
    #[cfg(feature = "draco-encode")]
    #[test]
    fn compression_leaves_a_gaussian_splat_primitive_alone_and_compresses_its_neighbour() {
        let document = r#"{"asset":{"version":"2.0"},
            "buffers":[{"byteLength":36,"uri":"data:application/octet-stream;base64,AAAAAAAAAAAAAAAAAACAPwAAAAAAAAAAAAAAAAAAgD8AAAAA"}],
            "bufferViews":[{"buffer":0,"byteLength":36}],
            "accessors":[
                {"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]},
                {"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]},
                {"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]}
            ],
            "meshes":[{"primitives":[
                {"attributes":{"POSITION":0}},
                {"mode":0,"attributes":{"POSITION":1,"KHR_gaussian_splatting:SCALE":2},
                 "extensions":{"KHR_gaussian_splatting":{"kernel":"ellipse","colorSpace":"srgb_rec709_display"}}}
            ]}],
            "extensionsUsed":["KHR_gaussian_splatting"]}"#;

        let mut import = parse(document.as_bytes(), ValidationProfile::Gltf20).unwrap();
        let report = import
            .compress_primitive(crate::MeshIndex(0), 0, crate::CompressionOptions::default())
            .expect("a splat elsewhere in the document must not block compression");
        assert_eq!(report.compressed_primitives, 1);

        let splat = &import.document().as_value()["meshes"][0]["primitives"][1];
        assert_eq!(splat["mode"].as_u64(), Some(0));
        assert_eq!(
            splat["extensions"]["KHR_gaussian_splatting"]["kernel"].as_str(),
            Some("ellipse")
        );
        assert!(
            splat["attributes"]["KHR_gaussian_splatting:SCALE"]
                .as_u64()
                .is_some(),
            "the splat attribute must survive with an accessor index: {splat:?}"
        );
        assert!(
            splat["extensions"]
                .as_object()
                .is_some_and(|extensions| extensions
                    .iter()
                    .all(|(name, _)| name != crate::KHR_DRACO_MESH_COMPRESSION)),
            "the splat primitive must not have been compressed: {splat:?}"
        );
    }

    /// One document, two extensions, two answers.
    ///
    /// The safety check is whole-document, so an extension on a *material*
    /// decides whether the *geometry* may be compressed. That is right when
    /// nobody has read the extension's specification and wrong when someone
    /// has, and this pins both halves of the distinction: a registered
    /// binary-free layer compresses, an unknown vendor name still refuses.
    /// Without the second assertion the first one would be satisfied by simply
    /// deleting the check.
    #[cfg(feature = "draco-encode")]
    #[test]
    fn compression_allows_binary_free_extensions_and_still_refuses_unknown_ones() {
        let document = |extension: &str| {
            format!(
                r#"{{"asset":{{"version":"2.0"}},"buffers":[{{"byteLength":36,"uri":"data:application/octet-stream;base64,AAAAAAAAAAAAAAAAAACAPwAAAAAAAAAAAAAAAAAAgD8AAAAA"}}],"bufferViews":[{{"buffer":0,"byteLength":36}}],"accessors":[{{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]}}],"materials":[{{"extensions":{{"{extension}":{{}}}}}}],"meshes":[{{"primitives":[{{"attributes":{{"POSITION":0}},"material":0}}]}}],"extensionsUsed":["{extension}"]}}"#
            )
        };
        let compress = |extension: &str| {
            parse(document(extension).as_bytes(), ValidationProfile::Gltf20)
                .unwrap()
                .compress_primitive(crate::MeshIndex(0), 0, crate::CompressionOptions::default())
        };

        for extension in crate::BINARY_FREE_EXTENSIONS {
            let report = compress(extension)
                .unwrap_or_else(|error| panic!("{extension} must not block compression: {error}"));
            assert_eq!(report.compressed_primitives, 1);
        }

        let error = compress("VENDOR_unheard_of").unwrap_err().to_string();
        assert!(
            error.contains("VENDOR_unheard_of") && error.contains("transform-safe"),
            "an unregistered extension must still refuse by name, got {error}"
        );
    }

    #[cfg(feature = "draco-encode")]
    #[test]
    fn draco_only_accepts_animation_pointers_outside_compacted_binary_collections() {
        let source = br#"{"asset":{"version":"2.0"},"buffers":[{"byteLength":36,"uri":"data:application/octet-stream;base64,AAAAAAAAAAAAAAAAAACAPwAAAAAAAAAAAAAAAAAAgD8AAAAA"}],"bufferViews":[{"buffer":0,"byteLength":36}],"accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]},{"bufferView":0,"componentType":5126,"count":3,"type":"SCALAR","min":[0],"max":[1]}],"materials":[{"pbrMetallicRoughness":{"baseColorFactor":[1,1,1,1]}}],"nodes":[{"translation":[0,0,0]}],"extensions":{"KHR_lights_punctual":{"lights":[{"intensity":1}]}},"meshes":[{"primitives":[{"attributes":{"POSITION":0}}]}],"animations":[{"samplers":[{"input":1,"output":0}],"channels":[{"sampler":0,"target":{"path":"pointer","extensions":{"KHR_animation_pointer":{"pointer":"/materials/0/pbrMetallicRoughness/baseColorFactor"}}}},{"sampler":0,"target":{"path":"pointer","extensions":{"KHR_animation_pointer":{"pointer":"/nodes/0/translation"}}}},{"sampler":0,"target":{"path":"pointer","extensions":{"KHR_animation_pointer":{"pointer":"/extensions/KHR_lights_punctual/lights/0/intensity"}}}}]}],"extensionsUsed":["KHR_animation_pointer","KHR_lights_punctual"]}"#;
        let mut import = parse(source, ValidationProfile::Gltf20).unwrap();
        import
            .compress_primitive(crate::MeshIndex(0), 0, crate::CompressionOptions::default())
            .unwrap();

        let pointers: Vec<_> = import.document().as_value()["animations"][0]["channels"]
            .as_array()
            .unwrap()
            .iter()
            .map(|channel| {
                channel["target"]["extensions"][crate::KHR_ANIMATION_POINTER]["pointer"]
                    .as_str()
                    .unwrap()
            })
            .collect();
        assert_eq!(
            pointers,
            [
                "/materials/0/pbrMetallicRoughness/baseColorFactor",
                "/nodes/0/translation",
                "/extensions/KHR_lights_punctual/lights/0/intensity",
            ]
        );
    }

    #[cfg(feature = "draco-encode")]
    #[test]
    fn draco_only_rejects_animation_pointers_into_compacted_binary_collections() {
        let template = r#"{"asset":{"version":"2.0"},"buffers":[{"byteLength":36,"uri":"data:application/octet-stream;base64,AAAAAAAAAAAAAAAAAACAPwAAAAAAAAAAAAAAAAAAgD8AAAAA"}],"bufferViews":[{"buffer":0,"byteLength":36}],"accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]},{"bufferView":0,"componentType":5126,"count":3,"type":"SCALAR","min":[0],"max":[1]}],"meshes":[{"primitives":[{"attributes":{"POSITION":0}}]}],"animations":[{"samplers":[{"input":1,"output":0}],"channels":[{"sampler":0,"target":{"path":"pointer","extensions":{"KHR_animation_pointer":POINTER_EXTENSION}}}]}],"extensionsUsed":["KHR_animation_pointer"]}"#;
        for (pointer, expected) in [
            ("/accessors/0/count", "/accessors is compacted"),
            ("/bufferViews/0/byteLength", "/bufferViews is compacted"),
            ("/buffers/0/byteLength", "/buffers is compacted"),
            ("/materials/0/name~2invalid", "not a valid JSON Pointer"),
            ("materials/0/name", "not a valid JSON Pointer"),
            ("", "must point to an asset property"),
        ] {
            let extension = format!(r#"{{"pointer":"{pointer}"}}"#);
            let source = template.replace("POINTER_EXTENSION", &extension);
            let mut import = parse(source.as_bytes(), ValidationProfile::Gltf20).unwrap();
            let before = import.document().to_json_bytes().unwrap();
            let error = import
                .compress_primitive(crate::MeshIndex(0), 0, crate::CompressionOptions::default())
                .unwrap_err()
                .to_string();
            assert!(
                error.contains(expected),
                "{pointer:?} should be rejected with {expected:?}, got {error}"
            );
            assert_eq!(
                import.document().to_json_bytes().unwrap(),
                before,
                "failed compression must leave the source document unchanged"
            );
        }

        for extension in ["{}", r#"{"pointer":42}"#] {
            // Strict parsing rejects malformed pointers. A caller can still
            // introduce one through the editable document before compression.
            let source =
                template.replace("POINTER_EXTENSION", r#"{"pointer":"/nodes/0/translation"}"#);
            let mut import = parse(source.as_bytes(), ValidationProfile::Gltf20).unwrap();
            import.document_mut().as_value_mut()["animations"][0]["channels"][0]["target"]
                ["extensions"][crate::KHR_ANIMATION_POINTER] =
                crate::JsonValue::parse(extension.as_bytes()).unwrap();
            let error = import
                .compress_primitive(crate::MeshIndex(0), 0, crate::CompressionOptions::default())
                .unwrap_err()
                .to_string();
            assert!(
                error.contains("pointer is missing or is not a string"),
                "malformed extension {extension} should fail, got {error}"
            );
        }
    }

    #[cfg(feature = "draco-encode")]
    #[test]
    fn draco_compression_honours_explicit_position_quantization_grid() {
        let source = br#"{"asset":{"version":"2.0"},"buffers":[{"byteLength":36,"uri":"data:application/octet-stream;base64,AAAAAAAAAAAAAAAAAACAPwAAAAAAAAAAAAAAAAAAgD8AAAAA"}],"bufferViews":[{"buffer":0,"byteLength":36}],"accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]}],"meshes":[{"primitives":[{"attributes":{"POSITION":0}}]}]}"#;
        let mut import = parse(source, ValidationProfile::Gltf20).unwrap();
        let mut options = crate::CompressionOptions::default();
        options.quantization.position = Some(10);
        options.position_quantization_grid = Some(crate::PositionQuantizationGrid {
            origin: [-2.0, -2.0, -2.0],
            range: 8.0,
        });
        import
            .compress_primitive(crate::MeshIndex(0), 0, options)
            .expect("compress with explicit position grid");

        // Missing position bits must be rejected.
        let mut import = parse(source, ValidationProfile::Gltf20).unwrap();
        let bad_options = crate::CompressionOptions {
            position_quantization_grid: Some(crate::PositionQuantizationGrid {
                origin: [0.0, 0.0, 0.0],
                range: 4.0,
            }),
            ..Default::default()
        };
        let err = import
            .compress_primitive(crate::MeshIndex(0), 0, bad_options)
            .unwrap_err()
            .to_string();
        assert!(err.contains("requires quantization.position bits"), "{err}");

        // Non-positive range must be rejected.
        let mut bad_range = crate::CompressionOptions::default();
        bad_range.quantization.position = Some(10);
        bad_range.position_quantization_grid = Some(crate::PositionQuantizationGrid {
            origin: [0.0, 0.0, 0.0],
            range: 0.0,
        });
        let err = import
            .compress_primitive(crate::MeshIndex(0), 0, bad_range)
            .unwrap_err()
            .to_string();
        assert!(err.contains("finite and positive"), "{err}");
    }

    /// Extensions added after the list was first written, checked against
    /// their published schemas: factors, booleans, texture bindings and
    /// indices into images, nodes, materials or their own root arrays, no
    /// accessor or buffer view.
    #[test]
    fn the_binary_free_list_covers_the_later_additions() {
        for extension in [
            "KHR_materials_diffuse_transmission",
            "KHR_materials_retroreflection",
            "KHR_node_visibility",
            "KHR_node_hoverability",
            "KHR_node_selectability",
            "EXT_lights_image_based",
            "KHR_xmp_json_ld",
            "MSFT_lod",
            "MSFT_texture_dds",
        ] {
            assert!(
                crate::BINARY_FREE_EXTENSIONS.contains(&extension),
                "{extension} is missing"
            );
        }
    }

    #[cfg(feature = "draco-encode")]
    /// The import validates its document once per state of it: a document
    /// changed through `document_mut` is validated again by the next read, and
    /// a change that breaks it is refused there rather than skipped on the
    /// strength of the earlier pass.
    #[test]
    fn a_changed_document_is_validated_again_before_a_draco_read() {
        let positions = [0.0f32, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0]
            .into_iter()
            .flat_map(f32::to_le_bytes)
            .collect();
        let geometry = crate::PackedGeometry::new(
            crate::PrimitiveMode::Triangles,
            vec![crate::PackedAttribute::new(
                "POSITION",
                3,
                3,
                crate::ComponentType::F32,
                false,
                positions,
            )
            .unwrap()],
            None,
        )
        .unwrap();
        let mut import = crate::Import::from_geometry(
            &geometry,
            ValidationProfile::Gltf20,
            crate::GeometryWriteOptions::default(),
        )
        .unwrap();
        import
            .compress_primitive(crate::MeshIndex(0), 0, crate::CompressionOptions::default())
            .unwrap();
        let read = |import: &crate::Import| {
            let primitive = import.document().primitive(crate::MeshIndex(0), 0).unwrap();
            import.decode_draco_primitive(primitive).map(|_| ())
        };
        read(&import).unwrap();
        read(&import).unwrap();

        import.document_mut().as_value_mut()["asset"]["version"] = "1.0".into();
        assert!(
            matches!(read(&import), Err(crate::Error::Validation(_))),
            "a document changed since it was validated is checked again"
        );

        import.document_mut().as_value_mut()["asset"]["version"] = "2.0".into();
        read(&import).unwrap();
    }

    #[test]
    fn compression_uses_the_encoded_topology_for_accessor_metadata() {
        let positions = [
            0.0f32, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 9.0, 9.0, 9.0,
        ]
        .into_iter()
        .flat_map(f32::to_le_bytes)
        .collect();
        let geometry = crate::PackedGeometry::new(
            crate::PrimitiveMode::Triangles,
            vec![crate::PackedAttribute::new(
                "POSITION",
                4,
                3,
                crate::ComponentType::F32,
                false,
                positions,
            )
            .unwrap()],
            Some(
                crate::PackedIndices::new(
                    3,
                    crate::ComponentType::U16,
                    [0u16, 1, 2]
                        .into_iter()
                        .flat_map(u16::to_le_bytes)
                        .collect(),
                )
                .unwrap(),
            ),
        )
        .unwrap();
        let mut import = crate::Import::from_geometry(
            &geometry,
            ValidationProfile::Gltf20,
            crate::GeometryWriteOptions::default(),
        )
        .unwrap();

        import
            .compress_primitive(crate::MeshIndex(0), 0, crate::CompressionOptions::default())
            .unwrap();

        let primitive = import.document().primitive(crate::MeshIndex(0), 0).unwrap();
        let position = primitive
            .attribute_indices()
            .find_map(|(semantic, index)| (semantic == "POSITION").then_some(index))
            .unwrap();
        assert_eq!(
            import.document().accessor(position).unwrap().count(),
            Some(3)
        );
        let decoded = import.decode_draco_primitive(primitive).unwrap();
        assert_eq!(decoded.num_points(), 3);
        assert_eq!(decoded.num_faces(), 1);

        import.document_mut().as_value_mut()["accessors"][position.0]["count"] = 4u64.into();
        let primitive = import.document().primitive(crate::MeshIndex(0), 0).unwrap();
        assert!(matches!(
            import.decode_draco_primitive(primitive),
            Err(crate::Error::Geometry(
                crate::GeometryError::DracoAccessorCount {
                    decoded: 3,
                    declared: 4,
                    ..
                }
            ))
        ));

        // An accessor that undercounts is what real encoders emit for a mesh
        // with attribute seams, and the decoded stream is self-consistent, so
        // the read must go through with the decoded count.
        import.document_mut().as_value_mut()["accessors"][position.0]["count"] = 2u64.into();
        let primitive = import.document().primitive(crate::MeshIndex(0), 0).unwrap();
        let decoded = import.decode_draco_primitive(primitive).unwrap();
        assert_eq!(decoded.num_points(), 3);
        let geometry = import
            .read_primitive(crate::PrimitiveIndex {
                mesh: crate::MeshIndex(0),
                primitive: 0,
            })
            .unwrap();
        assert_eq!(geometry.vertex_count(), 3);
    }

    #[test]
    fn fallback_compression_keeps_raw_geometry_without_requiring_draco() {
        let input = br#"{"asset":{"version":"2.0"},"buffers":[{"byteLength":36,"uri":"data:application/octet-stream;base64,AAAAAAAAAAAAAAAAAACAPwAAAAAAAAAAAAAAAAAAgD8AAAAA"}],"bufferViews":[{"buffer":0,"byteLength":36}],"accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]}],"meshes":[{"primitives":[{"attributes":{"POSITION":0}}]}]}"#;
        let mut import = parse(input, ValidationProfile::Gltf20).unwrap();
        import
            .compress_primitive(
                crate::MeshIndex(0),
                0,
                crate::CompressionOptions {
                    mode: crate::CompressionMode::Fallback,
                    ..crate::CompressionOptions::default()
                },
            )
            .unwrap();
        import
            .document()
            .validate(ValidationProfile::Gltf20)
            .unwrap();
        assert!(import
            .document()
            .as_value()
            .get("extensionsRequired")
            .is_none());
        assert_eq!(
            import
                .document()
                .accessor(crate::AccessorIndex(0))
                .unwrap()
                .buffer_view(),
            Some(crate::BufferViewIndex(0))
        );
    }

    #[test]
    fn draco_only_preserves_shared_raw_accessor_for_another_primitive() {
        let input = br#"{"asset":{"version":"2.0"},"buffers":[{"byteLength":36,"uri":"data:application/octet-stream;base64,AAAAAAAAAAAAAAAAAACAPwAAAAAAAAAAAAAAAAAAgD8AAAAA"}],"bufferViews":[{"buffer":0,"byteLength":36}],"accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]}],"meshes":[{"primitives":[{"attributes":{"POSITION":0}}]},{"primitives":[{"attributes":{"POSITION":0}}]}]}"#;
        let mut import = parse(input, ValidationProfile::Gltf20).unwrap();
        import
            .compress_primitive(crate::MeshIndex(0), 0, crate::CompressionOptions::default())
            .unwrap();
        import
            .document()
            .validate(ValidationProfile::Gltf20)
            .unwrap();
        assert_eq!(
            import
                .document()
                .primitive(crate::MeshIndex(1), 0)
                .unwrap()
                .attributes()
                .unwrap()
                .iter()
                .next()
                .unwrap()
                .1
                .as_u64(),
            Some(0)
        );
        assert!(import
            .document()
            .accessor(crate::AccessorIndex(0))
            .unwrap()
            .buffer_view()
            .is_some());
        assert_eq!(import.resources.buffers.len(), 1);
        assert_eq!(import.document().buffer_views().len(), 2);
    }

    #[test]
    fn draco_only_preserves_unknown_json_index_like_fields() {
        let input = br#"{"asset":{"version":"2.0"},"custom":{"bufferView":987,"attributes":{"POSITION":123}},"buffers":[{"byteLength":36,"uri":"data:application/octet-stream;base64,AAAAAAAAAAAAAAAAAACAPwAAAAAAAAAAAAAAAAAAgD8AAAAA"}],"bufferViews":[{"buffer":0,"byteLength":36}],"accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]}],"meshes":[{"primitives":[{"attributes":{"POSITION":0}}]}]}"#;
        let mut import = parse(input, ValidationProfile::Gltf20).unwrap();
        import
            .compress_primitive(crate::MeshIndex(0), 0, crate::CompressionOptions::default())
            .unwrap();
        assert_eq!(
            import.document().as_value()["custom"]["bufferView"].as_u64(),
            Some(987)
        );
        assert_eq!(
            import.document().as_value()["custom"]["attributes"]["POSITION"].as_u64(),
            Some(123)
        );
    }

    #[test]
    fn compression_rejects_non_triangle_khr_mode() {
        let input = br#"{"asset":{"version":"2.0"},"buffers":[{"byteLength":36,"uri":"data:application/octet-stream;base64,AAAAAAAAAAAAAAAAAACAPwAAAAAAAAAAAAAAAAAAgD8AAAAA"}],"bufferViews":[{"buffer":0,"byteLength":36}],"accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]}],"meshes":[{"primitives":[{"mode":0,"attributes":{"POSITION":0}}]}]}"#;
        let mut import = parse(input, ValidationProfile::Gltf20).unwrap();
        assert!(import
            .compress_primitive(crate::MeshIndex(0), 0, crate::CompressionOptions::default())
            .is_err());
    }

    /// A Draco-compressed primitive may legally declare `mode: TRIANGLE_STRIP`
    /// per the extension's own spec text ("must be either TRIANGLES or
    /// TRIANGLE_STRIP"), but decoding one never produces strip-shaped
    /// indices -- Draco's connectivity is always an explicit triangle list --
    /// and no real decoder (three.js's `DRACOLoader` among them) treats the
    /// declared mode as anything but TRIANGLES for a Draco primitive.
    /// `from_draco_mesh_with_attributes` must not repeat the primitive's own claim.
    #[test]
    fn draco_decode_ignores_a_strip_mode_the_source_primitive_declared() {
        let input = br#"{"asset":{"version":"2.0"},"buffers":[{"byteLength":36,"uri":"data:application/octet-stream;base64,AAAAAAAAAAAAAAAAAACAPwAAAAAAAAAAAAAAAAAAgD8AAAAA"}],"bufferViews":[{"buffer":0,"byteLength":36}],"accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]}],"meshes":[{"primitives":[{"attributes":{"POSITION":0}}]}]}"#;
        let mut import = parse(input, ValidationProfile::Gltf20).unwrap();
        import
            .compress_primitive(crate::MeshIndex(0), 0, crate::CompressionOptions::default())
            .unwrap();
        // Overwritten by hand: no real encoder emits this combination (see
        // compression_unwinds_a_triangle_strip_before_encoding), but the
        // extension's own spec text permits it on a file this crate merely
        // reads, and decode must not be fooled by it either.
        import.document_mut().as_value_mut()["meshes"][0]["primitives"][0]["mode"] = 5u64.into();

        let geometry = import
            .read_primitive(crate::PrimitiveIndex::new(crate::MeshIndex(0), 0))
            .unwrap();
        assert_eq!(geometry.mode(), crate::PrimitiveMode::Triangles);
    }

    #[test]
    fn strict_validation_rejects_invalid_draco_attribute_ids() {
        let document = Document::from_json_bytes(br#"{"asset":{"version":"2.0"},"extensionsUsed":["KHR_draco_mesh_compression"],"buffers":[{"byteLength":0}],"bufferViews":[{"buffer":0,"byteLength":0}],"accessors":[{"componentType":5126,"count":1,"type":"VEC3","min":[0,0,0],"max":[0,0,0]}],"meshes":[{"primitives":[{"attributes":{"POSITION":0},"extensions":{"KHR_draco_mesh_compression":{"bufferView":0,"attributes":{"POSITION":"bad"}}}}]}]}"#).unwrap();
        assert!(document.validate(ValidationProfile::Gltf20).is_err());
    }

    #[test]
    fn transform_rejects_unregistered_primitive_extensions() {
        let input = br#"{"asset":{"version":"2.0"},"buffers":[{"byteLength":36,"uri":"data:application/octet-stream;base64,AAAAAAAAAAAAAAAAAACAPwAAAAAAAAAAAAAAAAAAgD8AAAAA"}],"bufferViews":[{"buffer":0,"byteLength":36}],"accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]}],"meshes":[{"primitives":[{"attributes":{"POSITION":0},"extensions":{"VENDOR_binary_layout":{}}}]}]}"#;
        let mut import = parse(input, ValidationProfile::Gltf20).unwrap();
        let error = import
            .compress_primitive(crate::MeshIndex(0), 0, crate::CompressionOptions::default())
            .unwrap_err();
        assert!(error.to_string().contains("transform-safe"));
    }

    #[test]
    fn registered_extension_remaps_declared_binary_references() {
        let input = br#"{"asset":{"version":"2.0"},"extensions":{"VENDOR_binary_layout":{"bufferView":0}},"buffers":[{"byteLength":36,"uri":"data:application/octet-stream;base64,AAAAAAAAAAAAAAAAAACAPwAAAAAAAAAAAAAAAAAAgD8AAAAA"}],"bufferViews":[{"buffer":0,"byteLength":36}],"accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]}],"meshes":[{"primitives":[{"attributes":{"POSITION":0}}]}]}"#;
        let mut registry = ExtensionRegistry::default();
        registry.register(VendorBinaryLayout).unwrap();
        let mut import = crate::parse_with_options(
            input,
            None,
            None,
            &crate::ResourceLimits::default(),
            &crate::DracoDecodeOptions::default(),
            ValidationProfile::Gltf20,
            &registry,
        )
        .unwrap();
        import
            .compress_primitive(crate::MeshIndex(0), 0, crate::CompressionOptions::default())
            .unwrap();
        let view = import.document().as_value()["extensions"]["VENDOR_binary_layout"]["bufferView"]
            .as_u64()
            .unwrap() as usize;
        assert!(view < import.document().buffer_views().len());
        assert_eq!(
            import
                .document()
                .buffer_view(crate::BufferViewIndex(view))
                .unwrap()
                .buffer(),
            Some(crate::BufferIndex(0))
        );
    }

    #[test]
    fn compression_roundtrips_through_decompression() {
        let input = br#"{"asset":{"version":"2.0"},"buffers":[{"byteLength":36,"uri":"data:application/octet-stream;base64,AAAAAAAAAAAAAAAAAACAPwAAAAAAAAAAAAAAAAAAgD8AAAAA"}],"bufferViews":[{"buffer":0,"byteLength":36}],"accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]}],"meshes":[{"primitives":[{"attributes":{"POSITION":0}}]}]}"#;
        let mut import = parse(input, ValidationProfile::Gltf20).unwrap();
        import
            .compress_primitive(crate::MeshIndex(0), 0, crate::CompressionOptions::default())
            .unwrap();
        import.decompress_in_place().unwrap();
        let primitive = import.document().primitive(crate::MeshIndex(0), 0).unwrap();
        assert!(primitive
            .extension(crate::KHR_DRACO_MESH_COMPRESSION)
            .is_none());
        assert_eq!(
            import
                .decode_geometry_primitive(primitive)
                .unwrap()
                .0
                .num_faces(),
            1
        );
    }

    /// Decompression is linear in the Draco primitives: four times as many
    /// take about four times as long, not sixteen.
    #[test]
    fn decompression_is_linear_in_primitives() {
        let input = br#"{"asset":{"version":"2.0"},"buffers":[{"byteLength":36,"uri":"data:application/octet-stream;base64,AAAAAAAAAAAAAAAAAACAPwAAAAAAAAAAAAAAAAAAgD8AAAAA"}],"bufferViews":[{"buffer":0,"byteLength":36}],"accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]}],"meshes":[{"primitives":[{"attributes":{"POSITION":0}}]}]}"#;
        let mut compressed = parse(input, ValidationProfile::Gltf20).unwrap();
        compressed
            .compress_primitive(crate::MeshIndex(0), 0, crate::CompressionOptions::default())
            .unwrap();
        let scene = |count: usize| {
            let mut import = compressed.clone();
            let root = import.document_mut().as_value_mut();
            let primitive = root["meshes"][0]["primitives"][0].clone();
            root["meshes"][0]["primitives"] = crate::json::Value::Array(vec![primitive; count]);
            import
        };
        let time = |count: usize| {
            (0..2)
                .map(|_| {
                    let mut import = scene(count);
                    let start = std::time::Instant::now();
                    import.decompress_in_place().unwrap();
                    start.elapsed()
                })
                .min()
                .unwrap()
        };
        let (few, many) = (time(300), time(1_200));
        assert!(
            many < few * 8,
            "{many:?} for 1200 primitives, {few:?} for 300"
        );
    }

    #[test]
    fn decompression_detaches_shared_accessors() {
        let input = br#"{"asset":{"version":"2.0"},"buffers":[{"byteLength":36,"uri":"data:application/octet-stream;base64,AAAAAAAAAAAAAAAAAACAPwAAAAAAAAAAAAAAAAAAgD8AAAAA"}],"bufferViews":[{"buffer":0,"byteLength":36}],"accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]}],"meshes":[{"primitives":[{"attributes":{"POSITION":0}}]},{"primitives":[{"attributes":{"POSITION":0}}]}]}"#;
        let mut import = parse(input, ValidationProfile::Gltf20).unwrap();
        import
            .compress_primitive(crate::MeshIndex(0), 0, crate::CompressionOptions::default())
            .unwrap();
        import.decompress_in_place().unwrap();

        let decoded_accessor = import
            .document()
            .primitive(crate::MeshIndex(0), 0)
            .unwrap()
            .attributes()
            .unwrap()
            .iter()
            .find(|(name, _)| *name == "POSITION")
            .unwrap()
            .1
            .as_u64()
            .unwrap();
        assert_ne!(decoded_accessor, 0);
        assert_eq!(
            import
                .document()
                .primitive(crate::MeshIndex(1), 0)
                .unwrap()
                .attributes()
                .unwrap()
                .iter()
                .next()
                .unwrap()
                .1
                .as_u64(),
            Some(0)
        );
        assert_eq!(
            import
                .document()
                .accessor(crate::AccessorIndex(0))
                .unwrap()
                .buffer_view(),
            Some(crate::BufferViewIndex(0))
        );
    }

    #[test]
    fn glb_serialization_consolidates_append_only_draco_buffers() {
        let input = br#"{"asset":{"version":"2.0"},"buffers":[{"byteLength":36,"uri":"data:application/octet-stream;base64,AAAAAAAAAAAAAAAAAACAPwAAAAAAAAAAAAAAAAAAgD8AAAAA"}],"bufferViews":[{"buffer":0,"byteLength":36}],"accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]}],"meshes":[{"primitives":[{"attributes":{"POSITION":0}}]}]}"#;
        let mut import = parse(input, ValidationProfile::Gltf20).unwrap();
        import
            .compress_primitive(crate::MeshIndex(0), 0, crate::CompressionOptions::default())
            .unwrap();
        let bytes = import.to_bytes(crate::OutputFormat::GlbV2).unwrap();
        let reloaded = parse(&bytes, ValidationProfile::Gltf20).unwrap();
        assert_eq!(reloaded.resources.buffers.len(), 1);
        assert_eq!(reloaded.draco_primitives().count(), 1);
        assert_eq!(
            reloaded
                .decode_draco_primitive(reloaded.draco_primitives().next().unwrap())
                .unwrap()
                .num_faces(),
            1
        );
    }

    #[test]
    fn gltf_output_includes_appended_draco_buffer() {
        let input = br#"{"asset":{"version":"2.0"},"buffers":[{"byteLength":36,"uri":"data:application/octet-stream;base64,AAAAAAAAAAAAAAAAAACAPwAAAAAAAAAAAAAAAAAAgD8AAAAA"}],"bufferViews":[{"buffer":0,"byteLength":36}],"accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]}],"meshes":[{"primitives":[{"attributes":{"POSITION":0}}]}]}"#;
        let mut import = parse(input, ValidationProfile::Gltf20).unwrap();
        import
            .compress_primitive(crate::MeshIndex(0), 0, crate::CompressionOptions::default())
            .unwrap();

        let output = import.to_gltf_output().unwrap();
        assert_eq!(output.resources.len(), 1);
        assert_eq!(output.resources[0].uri, "buffer-0.bin");
        assert!(!output.resources[0].bytes.is_empty());
        let reloaded = crate::parse_with_options(
            &output.json,
            None,
            Some(&|uri: &str| {
                output
                    .resources
                    .iter()
                    .find(|resource| resource.uri == uri)
                    .map(|resource| resource.bytes.clone())
                    .ok_or_else(|| crate::GltfError::ExternalResourceDenied(uri.into()))
            }),
            &crate::ResourceLimits::default(),
            &crate::DracoDecodeOptions::default(),
            ValidationProfile::Gltf20,
            &crate::ExtensionRegistry::default(),
        )
        .unwrap();
        assert_eq!(reloaded.draco_primitives().count(), 1);
    }

    #[test]
    fn json_only_output_rejects_materialized_companion_buffers() {
        let input = br#"{"asset":{"version":"2.0"},"buffers":[{"byteLength":36,"uri":"data:application/octet-stream;base64,AAAAAAAAAAAAAAAAAACAPwAAAAAAAAAAAAAAAAAAgD8AAAAA"}],"bufferViews":[{"buffer":0,"byteLength":36}],"accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]}],"meshes":[{"primitives":[{"attributes":{"POSITION":0}}]}]}"#;
        let mut import = parse(input, ValidationProfile::Gltf20).unwrap();
        import
            .compress_primitive(crate::MeshIndex(0), 0, crate::CompressionOptions::default())
            .unwrap();
        let error = import.to_bytes(crate::OutputFormat::GltfJson).unwrap_err();
        assert!(error.to_string().contains("to_gltf_output"));
    }

    #[test]
    fn compression_output_limit_is_atomic() {
        let input = br#"{"asset":{"version":"2.0"},"buffers":[{"byteLength":36,"uri":"data:application/octet-stream;base64,AAAAAAAAAAAAAAAAAACAPwAAAAAAAAAAAAAAAAAAgD8AAAAA"}],"bufferViews":[{"buffer":0,"byteLength":36}],"accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]}],"meshes":[{"primitives":[{"attributes":{"POSITION":0}}]}]}"#;
        // Draco-only output fails in compaction; Fallback output, which
        // keeps the source bytes, after appending its buffers, at the total.
        for (mode, limit) in [
            (crate::CompressionMode::DracoOnly, 0),
            (crate::CompressionMode::Fallback, 36),
        ] {
            let mut import = parse(input, ValidationProfile::Gltf20).unwrap();
            let before = import.document().to_json_bytes().unwrap();
            let buffers = import.resources.buffers.clone();
            let error = import
                .compress_primitive(
                    crate::MeshIndex(0),
                    0,
                    crate::CompressionOptions {
                        mode,
                        max_output_bytes: Some(limit),
                        ..crate::CompressionOptions::default()
                    },
                )
                .unwrap_err();
            assert!(error.to_string().contains("limit"), "{mode:?}: {error}");
            assert_eq!(import.document().to_json_bytes().unwrap(), before);
            assert_eq!(import.resources.buffers, buffers, "{mode:?}");
        }
    }

    /// Forcing overrides what speed alone would have picked, in both
    /// directions: EdgeBreaker at speed 10, where the encoder's own default
    /// always chooses sequential, and sequential well below 10, where it
    /// always chooses EdgeBreaker. `encoding_method` on the report is
    /// `draco-core`'s own 0/1 (sequential/EdgeBreaker), not this option's
    /// 0/1/2 (auto/sequential/EdgeBreaker) convention.
    #[test]
    fn encoding_method_overrides_the_speed_default() {
        let input = br#"{"asset":{"version":"2.0"},"buffers":[{"byteLength":36,"uri":"data:application/octet-stream;base64,AAAAAAAAAAAAAAAAAACAPwAAAAAAAAAAAAAAAAAAgD8AAAAA"}],"bufferViews":[{"buffer":0,"byteLength":36}],"accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]}],"meshes":[{"primitives":[{"attributes":{"POSITION":0}}]}]}"#;

        let mut forced_edgebreaker = parse(input, ValidationProfile::Gltf20).unwrap();
        let report = forced_edgebreaker
            .compress_primitive(
                crate::MeshIndex(0),
                0,
                crate::CompressionOptions {
                    encoding_speed: 10,
                    encoding_method: 2,
                    ..crate::CompressionOptions::default()
                },
            )
            .unwrap();
        assert_eq!(
            report.encoding_method, 1,
            "speed 10 should not force sequential when EdgeBreaker is requested"
        );

        let mut forced_sequential = parse(input, ValidationProfile::Gltf20).unwrap();
        let report = forced_sequential
            .compress_primitive(
                crate::MeshIndex(0),
                0,
                crate::CompressionOptions {
                    encoding_speed: 4,
                    encoding_method: 1,
                    ..crate::CompressionOptions::default()
                },
            )
            .unwrap();
        assert_eq!(
            report.encoding_method, 0,
            "speed 4 should not force EdgeBreaker when sequential is requested"
        );

        // 0 (and the default) still means "auto": unforced, speed 4 is EdgeBreaker.
        let mut auto = parse(input, ValidationProfile::Gltf20).unwrap();
        let report = auto
            .compress_primitive(
                crate::MeshIndex(0),
                0,
                crate::CompressionOptions {
                    encoding_speed: 4,
                    encoding_method: 0,
                    ..crate::CompressionOptions::default()
                },
            )
            .unwrap();
        assert_eq!(report.encoding_method, 1);
    }

    #[test]
    fn draco_only_deduplicates_overlapping_retained_ranges() {
        let input = br#"{"asset":{"version":"2.0"},"buffers":[{"byteLength":36,"uri":"data:application/octet-stream;base64,AAAAAAAAAAAAAAAAAACAPwAAAAAAAAAAAAAAAAAAgD8AAAAA"}],"bufferViews":[{"buffer":0,"byteLength":36},{"buffer":0,"byteLength":36}],"accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]}],"images":[{"bufferView":1,"mimeType":"application/octet-stream"}],"meshes":[{"primitives":[{"attributes":{"POSITION":0}}]},{"primitives":[{"attributes":{"POSITION":0}}]}]}"#;
        let mut import = parse(input, ValidationProfile::Gltf20).unwrap();
        let report = import
            .compress_primitive(crate::MeshIndex(0), 0, crate::CompressionOptions::default())
            .unwrap();
        // The 36 retained bytes once, after at most 7 bytes of alignment.
        assert!(report.output_bytes <= report.encoded_bytes + 43);
        assert_eq!(import.resources.buffers.len(), 1);
        assert_eq!(import.document().buffer_views().len(), 3);
    }

    #[test]
    fn decompression_failure_is_atomic() {
        let input = br#"{"asset":{"version":"2.0"},"buffers":[{"byteLength":36,"uri":"data:application/octet-stream;base64,AAAAAAAAAAAAAAAAAACAPwAAAAAAAAAAAAAAAAAAgD8AAAAA"}],"bufferViews":[{"buffer":0,"byteLength":36}],"accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]}],"meshes":[{"primitives":[{"attributes":{"POSITION":0}}]}]}"#;
        let mut import = parse(input, ValidationProfile::Gltf20).unwrap();
        import
            .compress_primitive(crate::MeshIndex(0), 0, crate::CompressionOptions::default())
            .unwrap();
        let before = import.document().to_json_bytes().unwrap();
        import.resources.buffers[0][0] ^= 0xff;
        assert!(import.decompress_in_place().is_err());
        assert_eq!(import.document().to_json_bytes().unwrap(), before);
        assert_eq!(import.draco_primitives().count(), 1);
    }
}

#[cfg(feature = "geometry")]
#[test]
fn import_packs_accessor_geometry() {
    let input = br#"{"asset":{"version":"2.0"},"buffers":[{"byteLength":36,"uri":"data:application/octet-stream;base64,AAAAAAAAAAAAAAAAAACAPwAAAAAAAAAAAAAAAAAAgD8AAAAA"}],"bufferViews":[{"buffer":0,"byteLength":36}],"accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]}],"meshes":[{"primitives":[{"attributes":{"POSITION":0}}]}]}"#;
    let import = parse(input, ValidationProfile::Gltf20).unwrap();

    let primitive = import
        .read_primitive(crate::PrimitiveIndex::new(crate::MeshIndex(0), 0))
        .unwrap();
    assert_eq!(primitive.mode(), crate::PrimitiveMode::Triangles);
    assert!(primitive.indices().is_none());
    assert_eq!(primitive.attributes().len(), 1);
    assert_eq!(primitive.attributes()[0].semantic(), "POSITION");
    assert_eq!(
        primitive.attributes()[0].component_type(),
        crate::ComponentType::F32
    );
    assert_eq!(primitive.attributes()[0].components(), 3);
    assert_eq!(primitive.attributes()[0].bytes().len(), 36);

    #[cfg(feature = "accessors")]
    {
        let source = crate::DocumentAccessorSource::new(import.document(), &import.resources);
        let accessor = source.read_accessor(0).unwrap();
        assert_eq!(accessor.count, 3);
        assert_eq!(accessor.accessor_type, "VEC3");
        assert_eq!(accessor.components, 3);
        assert_eq!(accessor.component_type, 5126);
        assert!(!accessor.normalized);
        assert_eq!(accessor.bytes.len(), 36);
        assert_eq!(source.read_buffer_view(0).unwrap(), accessor.bytes);
    }
}

#[cfg(feature = "accessors")]
#[test]
fn accessor_materialization_removes_matrix_column_padding() {
    let input = br#"{"asset":{"version":"2.0"},"buffers":[{"byteLength":12,"uri":"data:application/octet-stream;base64,AQIDAAQFBgAHCAkA"}],"bufferViews":[{"buffer":0,"byteLength":12}],"accessors":[{"bufferView":0,"componentType":5121,"count":1,"type":"MAT3"}]}"#;
    let import = parse(input, ValidationProfile::Gltf20).unwrap();
    let source = crate::DocumentAccessorSource::new(import.document(), &import.resources);

    let accessor = source.read_accessor(0).unwrap();
    assert_eq!(accessor.accessor_type, "MAT3");
    assert_eq!(accessor.components, 9);
    assert_eq!(accessor.bytes, [1, 2, 3, 4, 5, 6, 7, 8, 9]);
    assert_eq!(
        source.read_buffer_view(0).unwrap(),
        [1, 2, 3, 0, 4, 5, 6, 0, 7, 8, 9, 0]
    );
}

/// An accessor reads its own view and nothing past it. The buffer holds two
/// twelve-byte views; one VEC3 fits the first, and a second runs into the
/// other view's bytes, which are there to read but are not the accessor's.
#[cfg(feature = "accessors")]
#[test]
fn an_accessor_does_not_read_past_its_buffer_view() {
    let accessor = |count: usize| {
        let input = format!(
            r#"{{"asset":{{"version":"2.0"}},"buffers":[{{"byteLength":24,"uri":"data:application/octet-stream;base64,AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA"}}],"bufferViews":[{{"buffer":0,"byteLength":12}},{{"buffer":0,"byteOffset":12,"byteLength":12}}],"accessors":[{{"bufferView":0,"componentType":5126,"count":{count},"type":"VEC3"}}]}}"#
        );
        let import = parse(input.as_bytes(), ValidationProfile::Gltf20).unwrap();
        let source = crate::DocumentAccessorSource::new(import.document(), &import.resources);
        source.read_accessor(0).map(|accessor| accessor.bytes.len())
    };
    assert_eq!(accessor(1).unwrap(), 12);
    let past = accessor(2);
    assert!(
        past.as_ref()
            .is_err_and(|e| e.to_string().contains("out of bounds")),
        "{past:?}"
    );
}

/// A sparse accessor with no view is zeros the file does not carry, so its
/// count is backed by nothing. A count of 2^50 VEC3 floats is 12 PiB, more
/// than a 64-bit address space maps, so no overcommit policy lets the
/// reservation succeed; it has to fail as an error rather than abort.
#[cfg(all(feature = "accessors", target_pointer_width = "64"))]
#[test]
fn a_sparse_accessor_without_a_view_fails_to_reserve_rather_than_aborts() {
    let input = br#"{"asset":{"version":"2.0"},"buffers":[{"byteLength":16,"uri":"data:application/octet-stream;base64,AAAAAAAAAAAAAAAAAAAAAA=="}],"bufferViews":[{"buffer":0,"byteLength":4},{"buffer":0,"byteOffset":4,"byteLength":12}],"accessors":[{"componentType":5126,"count":1125899906842624,"type":"VEC3","sparse":{"count":1,"indices":{"bufferView":0,"componentType":5125},"values":{"bufferView":1}}}]}"#;
    let import = parse(input, ValidationProfile::Gltf20).unwrap();
    let source = crate::DocumentAccessorSource::new(import.document(), &import.resources);
    let result = source.read_accessor(0).map(|accessor| accessor.count);
    assert!(
        result
            .as_ref()
            .is_err_and(|e| e.to_string().contains("allocation failed")),
        "{result:?}"
    );
}

/// A sparse accessor without a view is held to the ceiling the import was read
/// with: its zeros are 12,000 bytes, refused under a 10,000-byte
/// `max_resource_bytes` and read without one. A fallible reservation alone
/// does not do this, since Linux grants it and kills the process on the write.
#[cfg(feature = "accessors")]
#[test]
fn a_sparse_accessor_without_a_view_is_held_to_the_import_limits() {
    let input = br#"{"asset":{"version":"2.0"},"buffers":[{"byteLength":16,"uri":"data:application/octet-stream;base64,AAAAAAAAAAAAAAAAAAAAAA=="}],"bufferViews":[{"buffer":0,"byteLength":4},{"buffer":0,"byteOffset":4,"byteLength":12}],"accessors":[{"componentType":5126,"count":1000,"type":"VEC3","sparse":{"count":1,"indices":{"bufferView":0,"componentType":5125},"values":{"bufferView":1}}}]}"#;
    let read = |max_resource_bytes: Option<usize>| {
        let options = crate::ImportOptions {
            limits: crate::ResourceLimits {
                max_resource_bytes,
                ..crate::ResourceLimits::default()
            },
            profile: ValidationProfile::Gltf20,
            ..crate::ImportOptions::default()
        };
        let import = crate::import_slice_with_options(input, &options).unwrap();
        let result = import
            .accessor_source()
            .read_accessor(0)
            .map(|accessor| accessor.bytes.len());
        result
    };
    assert_eq!(read(None).unwrap(), 12_000);
    let limited = read(Some(10_000));
    assert!(
        limited
            .as_ref()
            .is_err_and(|e| e.to_string().contains("materializes 12000 bytes")),
        "{limited:?}"
    );
}

#[cfg(feature = "geometry")]
#[test]
fn import_rejects_proposed_half_float_positions() {
    let input = br#"{"asset":{"version":"2.1"},"buffers":[{"byteLength":12,"uri":"mesh.bin"}],"bufferViews":[{"buffer":0,"byteLength":12}],"accessors":[{"bufferView":0,"componentType":5131,"count":2,"type":"VEC3","min":[0,0,0],"max":[1,1,1]}],"meshes":[{"primitives":[{"mode":0,"attributes":{"POSITION":0}}]}]}"#;
    let resolver = |uri: &str| match uri {
        "mesh.bin" => Ok(vec![0, 60, 0, 64, 0, 66, 0, 68, 0, 69, 0, 70]),
        _ => Err(crate::GltfError::ExternalResourceDenied(uri.into())),
    };
    let result = crate::parse_with_options(
        input,
        None,
        Some(&resolver),
        &crate::ResourceLimits::default(),
        &crate::DracoDecodeOptions::default(),
        ValidationProfile::Gltf21Draft,
        &crate::ExtensionRegistry::default(),
    )
    .and_then(|import| import.read_primitive(crate::PrimitiveIndex::new(crate::MeshIndex(0), 0)));
    assert!(result.is_err_and(|error| error.to_string().contains("F16")));
}

#[cfg(feature = "draco-encode")]
#[test]
fn import_materializes_sparse_accessors() {
    let input = br#"{"asset":{"version":"2.0"},"buffers":[{"byteLength":28,"uri":"mesh.bin"}],"bufferViews":[{"buffer":0,"byteOffset":0,"byteLength":2},{"buffer":0,"byteOffset":4,"byteLength":24}],"accessors":[{"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[3,4,5],"sparse":{"count":2,"indices":{"bufferView":0,"componentType":5121},"values":{"bufferView":1}}}],"meshes":[{"primitives":[{"attributes":{"POSITION":0}}]}]}"#;
    let mut buffer = vec![0, 2, 0, 0];
    for value in [1.0f32, 2.0, 3.0, 4.0, 5.0, 6.0] {
        buffer.extend_from_slice(&value.to_le_bytes());
    }
    let resolver = move |uri: &str| {
        if uri == "mesh.bin" {
            Ok(buffer.clone())
        } else {
            Err(crate::GltfError::ExternalResourceDenied(uri.into()))
        }
    };
    let mut import = crate::parse_with_options(
        input,
        None,
        Some(&resolver),
        &crate::ResourceLimits::default(),
        &crate::DracoDecodeOptions::default(),
        ValidationProfile::Gltf20,
        &crate::ExtensionRegistry::default(),
    )
    .unwrap();

    let primitive = import
        .read_primitive(crate::PrimitiveIndex::new(crate::MeshIndex(0), 0))
        .unwrap();
    let position = &primitive.attributes()[0];
    assert_eq!(position.bytes().len(), 36);
    assert_eq!(
        &position.bytes()[..12],
        &[0, 0, 128, 63, 0, 0, 0, 64, 0, 0, 64, 64]
    );
    assert_eq!(&position.bytes()[12..24], &[0; 12]);
    assert_eq!(
        &position.bytes()[24..],
        &[0, 0, 128, 64, 0, 0, 160, 64, 0, 0, 192, 64]
    );
    import
        .compress_primitive(crate::MeshIndex(0), 0, crate::CompressionOptions::default())
        .unwrap();
    import.decompress_in_place().unwrap();
    assert_eq!(
        import
            .decode_geometry_primitive(import.document().primitive(crate::MeshIndex(0), 0).unwrap())
            .unwrap()
            .0
            .num_points(),
        3
    );
}

#[cfg(feature = "draco-encode")]
#[test]
fn import_packs_draco_geometry() {
    let input = br#"{"asset":{"version":"2.0"},"buffers":[{"byteLength":36,"uri":"data:application/octet-stream;base64,AAAAAAAAAAAAAAAAAACAPwAAAAAAAAAAAAAAAAAAgD8AAAAA"}],"bufferViews":[{"buffer":0,"byteLength":36}],"accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]}],"meshes":[{"primitives":[{"attributes":{"POSITION":0}}]}]}"#;
    let mut import = parse(input, ValidationProfile::Gltf20).unwrap();
    import
        .compress_primitive(crate::MeshIndex(0), 0, crate::CompressionOptions::default())
        .unwrap();

    let primitive = import
        .read_primitive(crate::PrimitiveIndex::new(crate::MeshIndex(0), 0))
        .unwrap();
    assert_eq!(primitive.mode(), crate::PrimitiveMode::Triangles);
    assert_eq!(primitive.indices().unwrap().bytes().len(), 12);
    assert_eq!(primitive.attributes().len(), 1);
    assert_eq!(primitive.attributes()[0].semantic(), "POSITION");
    assert_eq!(primitive.attributes()[0].components(), 3);
    assert_eq!(primitive.attributes()[0].bytes().len(), 36);
}

#[cfg(feature = "write")]
fn packed_triangle(component_type: crate::ComponentType) -> crate::PackedGeometry {
    let bytes = match component_type {
        crate::ComponentType::F32 => [0.0f32, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0]
            .into_iter()
            .flat_map(f32::to_le_bytes)
            .collect(),
        crate::ComponentType::F64 => [0.0f64, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0]
            .into_iter()
            .flat_map(f64::to_le_bytes)
            .collect(),
        _ => unreachable!(),
    };
    crate::PackedGeometry::new(
        crate::PrimitiveMode::Triangles,
        vec![crate::PackedAttribute::new("POSITION", 3, 3, component_type, false, bytes).unwrap()],
        Some(
            crate::PackedIndices::new(
                3,
                crate::ComponentType::U16,
                [0u16, 1, 2]
                    .into_iter()
                    .flat_map(u16::to_le_bytes)
                    .collect(),
            )
            .unwrap(),
        ),
    )
    .unwrap()
}

#[cfg(feature = "write")]
#[test]
fn packed_geometry_rejects_duplicate_semantics_and_bad_indices() {
    let position = crate::PackedAttribute::new(
        "POSITION",
        1,
        3,
        crate::ComponentType::F32,
        false,
        vec![0; 12],
    )
    .unwrap();
    let duplicate = crate::PackedGeometry::new(
        crate::PrimitiveMode::Points,
        vec![position.clone(), position],
        None,
    )
    .unwrap_err();
    assert!(matches!(
        duplicate,
        crate::GeometryError::DuplicateSemantic(_)
    ));

    let indices =
        crate::PackedIndices::new(1, crate::ComponentType::U16, 4u16.to_le_bytes().to_vec())
            .unwrap();
    let error = crate::PackedGeometry::new(
        crate::PrimitiveMode::Points,
        vec![crate::PackedAttribute::new(
            "POSITION",
            1,
            3,
            crate::ComponentType::F32,
            false,
            vec![0; 12],
        )
        .unwrap()],
        Some(indices),
    )
    .unwrap_err();
    assert!(matches!(
        error,
        crate::GeometryError::IndexOutOfRange { .. }
    ));

    let empty = crate::PackedGeometry::new(
        crate::PrimitiveMode::Points,
        vec![crate::PackedAttribute::new(
            "POSITION",
            0,
            3,
            crate::ComponentType::F32,
            false,
            Vec::new(),
        )
        .unwrap()],
        None,
    )
    .unwrap_err();
    assert_eq!(empty, crate::GeometryError::EmptyGeometry);

    let integer_position = crate::PackedGeometry::new(
        crate::PrimitiveMode::Points,
        vec![crate::PackedAttribute::new(
            "POSITION",
            1,
            3,
            crate::ComponentType::U16,
            false,
            vec![0; 6],
        )
        .unwrap()],
        None,
    )
    .unwrap();
    assert!(matches!(
        integer_position.validate(ValidationProfile::Gltf20),
        Err(crate::GeometryError::AttributeComponentType { .. })
    ));
}

#[cfg(feature = "write")]
#[test]
fn raw_writer_roundtrips_every_primitive_mode_and_append() {
    let modes = [
        (crate::PrimitiveMode::Points, vec![0u16, 1, 2]),
        (crate::PrimitiveMode::Lines, vec![0, 1]),
        (crate::PrimitiveMode::LineLoop, vec![0, 1, 2]),
        (crate::PrimitiveMode::LineStrip, vec![0, 1, 2]),
        (crate::PrimitiveMode::Triangles, vec![0, 1, 2]),
        (crate::PrimitiveMode::TriangleStrip, vec![0, 1, 2]),
        (crate::PrimitiveMode::TriangleFan, vec![0, 1, 2]),
    ];
    let positions = [0.0f32, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0]
        .into_iter()
        .flat_map(f32::to_le_bytes)
        .collect::<Vec<_>>();
    let mut import: Option<crate::Import> = None;
    for (mode, values) in modes {
        let indices = crate::PackedIndices::new(
            values.len(),
            crate::ComponentType::U16,
            values.into_iter().flat_map(u16::to_le_bytes).collect(),
        )
        .unwrap();
        let geometry = crate::PackedGeometry::new(
            mode,
            vec![crate::PackedAttribute::new(
                "POSITION",
                3,
                3,
                crate::ComponentType::F32,
                false,
                positions.clone(),
            )
            .unwrap()],
            Some(indices),
        )
        .unwrap();
        if let Some(scene) = import.as_mut() {
            let primitive = scene
                .push_primitive(
                    crate::MeshIndex(0),
                    &geometry,
                    crate::GeometryWriteOptions::default(),
                )
                .unwrap();
            assert_eq!(scene.read_primitive(primitive).unwrap(), geometry);
        } else {
            import = Some(
                crate::Import::from_geometry(
                    &geometry,
                    ValidationProfile::Gltf20,
                    crate::GeometryWriteOptions::default(),
                )
                .unwrap(),
            );
        }
    }
    assert_eq!(
        import
            .unwrap()
            .document()
            .mesh(crate::MeshIndex(0))
            .unwrap()
            .primitive_count(),
        7
    );
}

#[cfg(feature = "write")]
#[test]
fn write_rejects_incompatible_morph_targets_atomically() {
    let input = br#"{"asset":{"version":"2.0"},"buffers":[{"byteLength":24,"uri":"data:application/octet-stream;base64,AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA"}],"bufferViews":[{"buffer":0,"byteLength":12},{"buffer":0,"byteOffset":12,"byteLength":12}],"accessors":[{"bufferView":0,"componentType":5126,"count":1,"type":"VEC3","min":[0,0,0],"max":[0,0,0]},{"bufferView":1,"componentType":5126,"count":1,"type":"VEC3","min":[0,0,0],"max":[0,0,0]}],"meshes":[{"primitives":[{"attributes":{"POSITION":0},"targets":[{"POSITION":1}],"extras":{"keep":true}}]}]}"#;
    let mut import = crate::parse(input, ValidationProfile::Gltf20).unwrap();
    let before = import.document().to_json_bytes().unwrap();
    let error = import
        .write_primitive(
            crate::PrimitiveIndex::new(crate::MeshIndex(0), 0),
            &packed_triangle(crate::ComponentType::F32),
            crate::GeometryWriteOptions::default(),
        )
        .unwrap_err();
    assert!(matches!(
        error,
        crate::Error::Geometry(crate::GeometryError::MorphTargetCount { .. })
    ));
    assert_eq!(import.document().to_json_bytes().unwrap(), before);
}

/// Buffers naming one file write it once, holding the longer of their bytes
/// when one begins the other's; bytes that differ get a file of their own
/// rather than two resources of one name, the second written over the first.
#[cfg(feature = "resources")]
#[test]
fn gltf_output_writes_a_shared_uri_once() {
    let file: Vec<u8> = (1..=8).collect();
    let resolver = |_: &str| Ok(file.clone());
    for spelling in [
        "shared.bin",
        "Shared.bin",
        "./shared.bin",
        "shared%2Ebin",
        "sub/../shared.bin",
        "sub%2F..%2Fshared.bin",
        "sub\\\\..\\\\shared.bin",
        "shared.bin.",
        "shared.bin ",
        "shared.bin%20.",
    ] {
        // The shorter buffer comes first or second: the file holds the longer.
        for (first, second) in [(4, 8), (8, 4)] {
            let input = format!(
                r#"{{"asset":{{"version":"2.0"}},"buffers":[{{"byteLength":{first},"uri":"shared.bin"}},{{"byteLength":{second},"uri":"{spelling}"}}]}}"#
            );
            let mut import = crate::parse_with_options(
                input.as_bytes(),
                None,
                Some(&resolver),
                &crate::ResourceLimits::default(),
                &crate::DracoDecodeOptions::default(),
                ValidationProfile::Gltf20,
                &crate::ExtensionRegistry::default(),
            )
            .unwrap();
            let output = import.to_gltf_output().unwrap();
            assert_eq!(output.resources.len(), 1, "{spelling}");
            assert_eq!(output.resources[0].uri, "shared.bin");
            assert_eq!(output.resources[0].bytes, file);
            let json = crate::json::Value::parse(&output.json).unwrap();
            for index in 0..2 {
                assert_eq!(
                    json["buffers"][index]["uri"].as_str(),
                    Some("shared.bin"),
                    "{spelling}"
                );
            }

            import.resources.buffers[1][0] = 9;
            let output = import.to_gltf_output().unwrap();
            assert_eq!(output.resources.len(), 2, "{spelling}");
            let json = crate::json::Value::parse(&output.json).unwrap();
            for (index, resource) in output.resources.iter().enumerate() {
                assert_eq!(
                    json["buffers"][index]["uri"].as_str(),
                    Some(resource.uri.as_str())
                );
                assert_eq!(resource.bytes, import.resources.buffers[index]);
            }
            assert_ne!(
                output.resources[0].uri.to_ascii_lowercase(),
                output.resources[1].uri.to_ascii_lowercase()
            );
        }
    }
}

/// A name generated for a buffer misses every file the document names: an
/// extension's `uri` as well as an image's, and spellings Windows opens as
/// the same file.
#[cfg(feature = "write")]
#[test]
fn gltf_output_generates_names_no_uri_holds() {
    let json = br#"{"asset":{"version":"2.0"},"extensionsUsed":["X_sound"],"extensions":{"X_sound":{"clips":[{"uri":"buffer-0.bin"}]}},"images":[{"uri":"BUFFER-0-1.bin."},{"uri":"buffer-0-2.bin%20"}],"buffers":[{"byteLength":4}]}"#;
    let glb = crate::container::build_glb_from_json(
        json,
        &[1, 2, 3, 4],
        crate::GltfContainerFormat::GlbV2,
    )
    .unwrap();
    let import = crate::parse(&glb, ValidationProfile::Gltf20).unwrap();
    let output = import.to_gltf_output().unwrap();
    assert_eq!(output.resources.len(), 1);
    assert_eq!(output.resources[0].uri, "buffer-0-3.bin");
}

/// A document with no `buffers` writes as `.gltf` with no companion files,
/// as it writes as a GLB.
#[cfg(feature = "write")]
#[test]
fn gltf_output_of_a_document_without_buffers() {
    let input = br#"{"asset":{"version":"2.0"},"materials":[{"name":"m"}]}"#;
    let import = crate::parse(input, ValidationProfile::Gltf20).unwrap();
    let output = import.to_gltf_output().unwrap();
    assert!(output.resources.is_empty());
    let json = crate::json::Value::parse(&output.json).unwrap();
    assert_eq!(json["materials"][0]["name"].as_str(), Some("m"));
    assert!(import.to_bytes(crate::OutputFormat::GlbV2).is_ok());
}

#[cfg(feature = "write")]
#[test]
fn standalone_raw_geometry_roundtrips_json_and_glb() {
    let geometry = packed_triangle(crate::ComponentType::F32);
    let import = crate::Import::from_geometry(
        &geometry,
        ValidationProfile::Gltf20,
        crate::GeometryWriteOptions::default(),
    )
    .unwrap();
    assert_eq!(import.document().nodes().len(), 1);
    assert_eq!(import.document().scenes().len(), 1);
    assert_eq!(
        import.document().as_value()["accessors"][0]["min"],
        crate::JsonValue::Array(vec![0u64.into(), 0u64.into(), 0u64.into()])
    );
    assert_eq!(
        import.document().as_value()["accessors"][0]["max"],
        crate::JsonValue::Array(vec![1u64.into(), 1u64.into(), 0u64.into()])
    );
    assert_eq!(
        import
            .read_primitive(crate::PrimitiveIndex::new(crate::MeshIndex(0), 0))
            .unwrap(),
        geometry
    );
    let output = import.to_gltf_output().unwrap();
    assert_eq!(output.resources.len(), 1);
    let resolver = |uri: &str| {
        output
            .resources
            .iter()
            .find(|resource| resource.uri == uri)
            .map(|resource| resource.bytes.clone())
            .ok_or_else(|| crate::GltfError::ExternalResourceDenied(uri.into()))
    };
    let reloaded = crate::parse_with_options(
        &output.json,
        None,
        Some(&resolver),
        &crate::ResourceLimits::default(),
        &crate::DracoDecodeOptions::default(),
        ValidationProfile::Gltf20,
        &crate::ExtensionRegistry::default(),
    )
    .unwrap();
    assert_eq!(
        reloaded
            .read_primitive(crate::PrimitiveIndex::new(crate::MeshIndex(0), 0))
            .unwrap(),
        geometry
    );
    for format in [crate::OutputFormat::GlbV2, crate::OutputFormat::GlbV3] {
        let bytes = import.to_bytes(format).unwrap();
        let reloaded = crate::parse(&bytes, ValidationProfile::Gltf20).unwrap();
        assert_eq!(
            reloaded
                .read_primitive(crate::PrimitiveIndex::new(crate::MeshIndex(0), 0))
                .unwrap(),
            geometry
        );
    }
}

#[cfg(feature = "write")]
#[test]
fn write_primitive_preserves_non_geometry_fields_and_is_atomic() {
    let input = br#"{"asset":{"version":"2.0"},"buffers":[{"byteLength":12,"uri":"data:application/octet-stream;base64,AAAAAAAAAAAAAAAA"}],"bufferViews":[{"buffer":0,"byteLength":12}],"accessors":[{"bufferView":0,"componentType":5126,"count":1,"type":"VEC3","min":[0,0,0],"max":[0,0,0]}],"materials":[{}],"meshes":[{"primitives":[{"attributes":{"POSITION":0},"material":0,"extras":{"tag":7},"extensions":{"VENDOR_keep":{"value":9}}}]}]}"#;
    let mut import = crate::parse(input, ValidationProfile::Gltf20).unwrap();
    let before = import.document().to_json_bytes().unwrap();
    let invalid = crate::PackedAttribute::new(
        "POSITION",
        3,
        3,
        crate::ComponentType::F32,
        false,
        vec![0; 8],
    );
    assert!(invalid.is_err());
    assert_eq!(import.document().to_json_bytes().unwrap(), before);

    let geometry = packed_triangle(crate::ComponentType::F32);
    let report = import
        .write_primitive(
            crate::PrimitiveIndex::new(crate::MeshIndex(0), 0),
            &geometry,
            crate::GeometryWriteOptions::default(),
        )
        .unwrap();
    assert_eq!(
        report.preserve_reasons,
        vec![crate::PreserveReason::ExistingReferences]
    );
    let primitive = import.document().primitive(crate::MeshIndex(0), 0).unwrap();
    let field = |path: &[&str]| {
        path.iter()
            .try_fold(primitive.value(), |value, key| value.get(key))
            .and_then(crate::JsonRef::as_u64)
    };
    assert_eq!(field(&["material"]), Some(0));
    assert_eq!(field(&["extras", "tag"]), Some(7));
    assert_eq!(field(&["extensions", "VENDOR_keep", "value"]), Some(9));
}

#[cfg(feature = "write")]
#[test]
fn quantized_normal_roundtrips_through_glb() {
    for (ty, stride, normals) in [
        (crate::ComponentType::I8, 4, [0, 0, 127].repeat(3)),
        (
            crate::ComponentType::I16,
            8,
            [0, 0, 0, 0, 255, 127].repeat(3),
        ),
    ] {
        let mut attributes = packed_triangle(crate::ComponentType::F32)
            .attributes()
            .to_vec();
        attributes.push(crate::PackedAttribute::new("NORMAL", 3, 3, ty, true, normals).unwrap());
        let geometry =
            crate::PackedGeometry::new(crate::PrimitiveMode::Triangles, attributes, None).unwrap();
        for profile in [ValidationProfile::Gltf20, ValidationProfile::Gltf21Draft] {
            assert!(geometry.validate(profile).is_err());
            let scene = crate::Import::from_geometry(
                &geometry,
                profile,
                crate::GeometryWriteOptions::default(),
            )
            .unwrap();
            let bytes = scene.to_bytes(crate::OutputFormat::GlbV2).unwrap();
            let scene = parse(&bytes, profile).unwrap();
            let location = crate::PrimitiveIndex::new(crate::MeshIndex(0), 0);
            assert_eq!(
                scene.document().as_value()["bufferViews"][1]["byteStride"].as_u64(),
                Some(stride)
            );
            assert_eq!(scene.read_primitive(location).unwrap(), geometry);
            assert_eq!(
                scene.read_primitives(&[location]).unwrap().as_slice(),
                std::slice::from_ref(&geometry)
            );
        }
    }
}

#[cfg(feature = "read")]
#[test]
fn quantized_normal_requires_valid_type_and_extension_declaration() {
    use crate::container::{build_glb_from_json, GltfContainerFormat};

    let location = crate::PrimitiveIndex::new(crate::MeshIndex(0), 0);
    let mut bin = vec![0; 36];
    bin.extend_from_slice(&[0, 0, 127, 0].repeat(3));
    for profile in [ValidationProfile::Gltf20, ValidationProfile::Gltf21Draft] {
        let version = if profile == ValidationProfile::Gltf20 {
            "2.0"
        } else {
            "2.1"
        };
        for (used, required, ty, normalized, valid) in [
            (true, true, 5120, true, true),
            (false, false, 5120, true, false),
            (true, false, 5120, true, false),
            (false, true, 5120, true, false),
            (true, true, 5120, false, false),
            (true, true, 5121, true, false),
        ] {
            let declared = |enabled| {
                if enabled {
                    r#"["KHR_mesh_quantization"]"#
                } else {
                    "[]"
                }
            };
            let (used, required) = (declared(used), declared(required));
            let json = format!(
                r#"{{
            "asset":{{"version":"{version}"}},
            "extensionsUsed":{used},"extensionsRequired":{required},
            "buffers":[{{"byteLength":48}}],
            "bufferViews":[{{"buffer":0,"byteLength":36}},{{"buffer":0,"byteOffset":36,"byteLength":12,"byteStride":4}}],
            "accessors":[
                {{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[0,0,0]}},
                {{"bufferView":1,"componentType":{ty},"normalized":{normalized},"count":3,"type":"VEC3"}}
            ],
            "meshes":[{{"primitives":[{{"attributes":{{"POSITION":0,"NORMAL":1}}}}]}}]
        }}"#
            );
            let bytes =
                build_glb_from_json(json.as_bytes(), &bin, GltfContainerFormat::GlbV2).unwrap();
            let result = parse(&bytes, profile).and_then(|scene| scene.read_primitive(location));
            assert_eq!(result.is_ok(), valid, "{json}: {result:?}");
            if let Ok(geometry) = result {
                let normal = geometry
                    .attributes()
                    .iter()
                    .find(|attr| attr.semantic() == "NORMAL")
                    .unwrap();
                assert_eq!(normal.component_type(), crate::ComponentType::I8);
                assert!(normal.normalized());
                assert_eq!(normal.bytes(), [0, 0, 127].repeat(3));
            }
        }
    }
}

#[cfg(feature = "write")]
#[test]
fn quantized_geometry_write_requires_the_destination_extension_and_is_atomic() {
    let core = packed_triangle(crate::ComponentType::F32);
    let geometry = crate::PackedGeometry::new(
        crate::PrimitiveMode::Triangles,
        vec![crate::PackedAttribute::new(
            "POSITION",
            3,
            3,
            crate::ComponentType::I16,
            false,
            [
                (-2i16).to_le_bytes(),
                0i16.to_le_bytes(),
                4i16.to_le_bytes(),
            ]
            .concat()
            .repeat(3),
        )
        .unwrap()],
        None,
    )
    .unwrap();
    let options = crate::GeometryWriteOptions::default();
    let location = crate::PrimitiveIndex::new(crate::MeshIndex(0), 0);
    let mut destination =
        crate::Import::from_geometry(&core, ValidationProfile::Gltf20, options).unwrap();
    let before = destination.to_bytes(crate::OutputFormat::GlbV2).unwrap();
    assert!(destination
        .write_primitive(location, &geometry, options)
        .is_err());
    assert!(destination
        .push_primitive(crate::MeshIndex(0), &geometry, options)
        .is_err());
    assert_eq!(
        destination.to_bytes(crate::OutputFormat::GlbV2).unwrap(),
        before
    );

    let mut quantized =
        crate::Import::from_geometry(&geometry, ValidationProfile::Gltf20, options).unwrap();
    quantized
        .write_primitive(location, &geometry, options)
        .unwrap();
    let appended = quantized
        .push_primitive(crate::MeshIndex(0), &geometry, options)
        .unwrap();
    assert_eq!(quantized.read_primitive(appended).unwrap(), geometry);
    let position = quantized
        .document()
        .accessor(crate::AccessorIndex(1))
        .unwrap();
    assert_eq!(
        position
            .value()
            .get("min")
            .unwrap()
            .as_array()
            .unwrap()
            .get(0)
            .unwrap()
            .as_f64(),
        Some(-2.0)
    );
    assert_eq!(quantized.read_primitive(location).unwrap(), geometry);
    #[cfg(feature = "draco-encode")]
    {
        let before = quantized.to_bytes(crate::OutputFormat::GlbV2).unwrap();
        assert!(quantized
            .compress_primitive(crate::MeshIndex(0), 0, crate::CompressionOptions::default(),)
            .is_err());
        assert_eq!(
            quantized.to_bytes(crate::OutputFormat::GlbV2).unwrap(),
            before
        );
    }
}

#[cfg(feature = "write")]
#[test]
fn raw_writer_rejects_proposed_64_bit_components() {
    let geometry = packed_triangle(crate::ComponentType::F64);
    let result = crate::Import::from_geometry(
        &geometry,
        ValidationProfile::Gltf21Draft,
        crate::GeometryWriteOptions::default(),
    );
    assert!(matches!(
        result,
        Err(crate::Error::Geometry(
            crate::GeometryError::ComponentTypeProfile {
                component_type: crate::ComponentType::F64,
                profile: ValidationProfile::Gltf21Draft,
            }
        ))
    ));
}

#[cfg(feature = "draco-encode")]
#[test]
fn draco_write_roundtrips_and_rejects_f64_without_conversion() {
    let geometry = packed_triangle(crate::ComponentType::F32);
    let options = crate::GeometryWriteOptions {
        encoding: crate::GeometryEncoding::Draco(crate::CompressionOptions::default()),
    };
    let import =
        crate::Import::from_geometry(&geometry, ValidationProfile::Gltf20, options).unwrap();
    assert_eq!(import.draco_primitives().count(), 1);
    let decoded = import
        .read_primitive(crate::PrimitiveIndex::new(crate::MeshIndex(0), 0))
        .unwrap();
    assert_eq!(decoded.mode(), geometry.mode());
    assert_eq!(decoded.attributes(), geometry.attributes());
    assert_eq!(decoded.indices().unwrap().count(), 3);
    assert_eq!(
        decoded.indices().unwrap().bytes(),
        [0u32, 1, 2]
            .into_iter()
            .flat_map(u32::to_le_bytes)
            .collect::<Vec<_>>()
    );

    let f64_geometry = packed_triangle(crate::ComponentType::F64);
    let error =
        crate::Import::from_geometry(&f64_geometry, ValidationProfile::Gltf21Draft, options)
            .err()
            .expect("f64 Draco geometry must be rejected");
    assert!(error.to_string().contains("not permitted") || error.to_string().contains("support"));
}

#[test]
fn minified_json_forces_serialization_and_preserves_order() {
    let document = crate::Document::from_json_bytes(
        br#"{ "asset": { "version": "2.0" }, "extras": { "number": 1.00 } }"#,
    )
    .unwrap();
    assert_eq!(
        document.to_minified_json_bytes(),
        br#"{"asset":{"version":"2.0"},"extras":{"number":1.00}}"#
    );
}

/// The Draco-only safety check walks the whole document, so it has to accept
/// nesting as deep as the parser does.
#[cfg(feature = "draco-encode")]
#[test]
fn deep_documents_survive_the_encode_safety_walk() {
    let depth = 200_000;
    let json = format!(
        r#"{{"asset":{{"version":"2.0"}},"extras":{}1{}}}"#,
        "[".repeat(depth),
        "]".repeat(depth)
    );
    let import = crate::import_slice(json.as_bytes(), None).expect("deep extras import");
    import
        .ensure_document_binary_transform_safe()
        .expect("no extensions, so the check passes");
}

/// The spec's component-type table for the splat attributes, as
/// `validate_semantic_accessor` enforces it: a normalized signed rotation and
/// a scale in either unsigned form are ordinary storage, an unnormalized
/// rotation is not, and the harmonics are float only on an exact pattern.
#[cfg(feature = "draco-encode")]
#[test]
fn splat_semantics_follow_the_spec_component_table() {
    use crate::geometry::{validate_semantic_accessor, GLTF_COMPONENT_FLOAT};

    const BYTE: u32 = 5120;
    const UNSIGNED_BYTE: u32 = 5121;
    const SHORT: u32 = 5122;
    const UNSIGNED_SHORT: u32 = 5123;

    // A quaternion of rotation: float, or a normalized signed integer.
    assert!(validate_semantic_accessor(
        "KHR_gaussian_splatting:ROTATION",
        "VEC4",
        GLTF_COMPONENT_FLOAT,
        false
    )
    .is_ok());
    assert!(
        validate_semantic_accessor("KHR_gaussian_splatting:ROTATION", "VEC4", BYTE, true).is_ok()
    );
    assert!(
        validate_semantic_accessor("KHR_gaussian_splatting:ROTATION", "VEC4", SHORT, true).is_ok()
    );
    assert!(
        validate_semantic_accessor("KHR_gaussian_splatting:ROTATION", "VEC4", BYTE, false).is_err(),
        "an unnormalized signed rotation is not in the spec"
    );
    assert!(
        validate_semantic_accessor(
            "KHR_gaussian_splatting:ROTATION",
            "VEC3",
            GLTF_COMPONENT_FLOAT,
            false
        )
        .is_err(),
        "a rotation is a quaternion"
    );

    // Non-negative extents: float, or an unsigned integer of either width,
    // normalized or not -- the one kind that allows both.
    assert!(validate_semantic_accessor(
        "KHR_gaussian_splatting:SCALE",
        "VEC3",
        GLTF_COMPONENT_FLOAT,
        false
    )
    .is_ok());
    assert!(validate_semantic_accessor(
        "KHR_gaussian_splatting:SCALE",
        "VEC3",
        UNSIGNED_BYTE,
        true
    )
    .is_ok());
    assert!(validate_semantic_accessor(
        "KHR_gaussian_splatting:SCALE",
        "VEC3",
        UNSIGNED_BYTE,
        false
    )
    .is_ok());
    assert!(validate_semantic_accessor(
        "KHR_gaussian_splatting:SCALE",
        "VEC3",
        UNSIGNED_SHORT,
        true
    )
    .is_ok());
    assert!(
        validate_semantic_accessor("KHR_gaussian_splatting:SCALE", "VEC3", SHORT, true).is_err(),
        "a signed scale is not in the spec"
    );
    assert!(
        validate_semantic_accessor(
            "KHR_gaussian_splatting:SCALE",
            "VEC4",
            GLTF_COMPONENT_FLOAT,
            false
        )
        .is_err(),
        "a scale is an extent"
    );

    // A normalized linear opacity: float, or a normalized unsigned integer.
    assert!(validate_semantic_accessor(
        "KHR_gaussian_splatting:OPACITY",
        "SCALAR",
        GLTF_COMPONENT_FLOAT,
        false
    )
    .is_ok());
    assert!(validate_semantic_accessor(
        "KHR_gaussian_splatting:OPACITY",
        "SCALAR",
        UNSIGNED_BYTE,
        true
    )
    .is_ok());
    assert!(
        validate_semantic_accessor(
            "KHR_gaussian_splatting:OPACITY",
            "SCALAR",
            UNSIGNED_BYTE,
            false
        )
        .is_err(),
        "an unnormalized opacity is not in the spec"
    );
    assert!(
        validate_semantic_accessor(
            "KHR_gaussian_splatting:OPACITY",
            "VEC4",
            GLTF_COMPONENT_FLOAT,
            false
        )
        .is_err(),
        "an opacity is a scalar"
    );

    // The harmonics: float only, VEC3, on the pattern the spec names --
    // degree 0..=3 with an order of at most two per degree.
    for semantic in [
        "KHR_gaussian_splatting:SH_DEGREE_0_COEF_0",
        "KHR_gaussian_splatting:SH_DEGREE_1_COEF_2",
        "KHR_gaussian_splatting:SH_DEGREE_2_COEF_4",
        "KHR_gaussian_splatting:SH_DEGREE_3_COEF_6",
    ] {
        assert!(
            validate_semantic_accessor(semantic, "VEC3", GLTF_COMPONENT_FLOAT, false).is_ok(),
            "{semantic} is in the spec"
        );
        assert!(
            validate_semantic_accessor(semantic, "VEC3", UNSIGNED_BYTE, true).is_err(),
            "{semantic} is float only"
        );
        assert!(
            validate_semantic_accessor(semantic, "VEC4", GLTF_COMPONENT_FLOAT, false).is_err(),
            "{semantic} is an RGB coefficient"
        );
    }
    assert!(
        validate_semantic_accessor(
            "KHR_gaussian_splatting:SH_DEGREE_4_COEF_0",
            "VEC3",
            GLTF_COMPONENT_FLOAT,
            false
        )
        .is_err(),
        "the spec stops at degree 3"
    );
    assert!(
        validate_semantic_accessor(
            "KHR_gaussian_splatting:SH_DEGREE_1_COEF_3",
            "VEC3",
            GLTF_COMPONENT_FLOAT,
            false
        )
        .is_err(),
        "degree 1 carries orders 0..=2 only"
    );
    assert!(
        validate_semantic_accessor(
            "KHR_gaussian_splatting:SH_DEGREE_0_COEF_1",
            "VEC3",
            GLTF_COMPONENT_FLOAT,
            false
        )
        .is_err(),
        "degree 0 carries one coefficient only"
    );
    assert!(
        validate_semantic_accessor(
            "KHR_gaussian_splatting:SOMETHING_ELSE",
            "VEC3",
            GLTF_COMPONENT_FLOAT,
            false
        )
        .is_err(),
        "a name the spec does not define is refused"
    );
}

/// A splat primitive: `POSITION` plus one attribute of each kind the
/// `KHR_gaussian_splatting` spec defines, over five points.
#[cfg(feature = "draco-encode")]
fn splat_geometry() -> crate::PackedGeometry {
    use crate::{ComponentType, PackedAttribute, PackedGeometry, PrimitiveMode};

    const POINTS: usize = 5;
    let build = |semantic: &str, components: u8, fill: f32| {
        let mut bytes = Vec::new();
        for point in 0..POINTS {
            for component in 0..u32::from(components) {
                let value =
                    ((point as f32 + 1.0) * fill * (component as f32 + 1.0) + 0.125).to_le_bytes();
                bytes.extend_from_slice(&value);
            }
        }
        PackedAttribute::new(
            semantic,
            POINTS,
            components,
            ComponentType::F32,
            false,
            bytes,
        )
        .unwrap()
    };

    let attributes = vec![
        build("POSITION", 3, 1.0),
        build("KHR_gaussian_splatting:ROTATION", 4, 0.5),
        build("KHR_gaussian_splatting:SCALE", 3, 0.25),
        build("KHR_gaussian_splatting:OPACITY", 1, 0.75),
        build("KHR_gaussian_splatting:SH_DEGREE_0_COEF_0", 3, 0.125),
        build("KHR_gaussian_splatting:SH_DEGREE_1_COEF_2", 3, 0.0625),
    ];
    PackedGeometry::new(PrimitiveMode::Points, attributes, None).unwrap()
}

/// A `KHR_gaussian_splatting` primitive compresses when `allow_points` asks
/// for it: the payload goes through the point-cloud coder, the primitive keeps
/// its `mode: 0`, and no index accessor appears -- a point cloud has no faces,
/// so the extension has no indices to name. What it wrote reads back as what
/// it is, through the document's own reader, splat semantics included.
#[cfg(feature = "draco-encode")]
#[test]
fn a_splat_primitive_compresses_as_a_point_cloud_when_allowed() {
    use crate::{CompressionOptions, GeometryWriteOptions, Import, MeshIndex, QuantizationBits};

    let mut import = Import::from_geometry(
        &splat_geometry(),
        ValidationProfile::Gltf20,
        GeometryWriteOptions::default(),
    )
    .unwrap();
    let report = import
        .compress_primitive(
            MeshIndex(0),
            0,
            CompressionOptions {
                allow_points: true,
                quantization: QuantizationBits {
                    position: Some(14),
                    generic: Some(10),
                    ..QuantizationBits::NONE
                },
                ..CompressionOptions::default()
            },
        )
        .unwrap();
    assert!(report.encoded_bytes > 0);

    let primitive = &import.document().as_value()["meshes"][0]["primitives"][0];
    assert_eq!(primitive["mode"].as_u64(), Some(0));
    assert!(
        primitive.get("indices").is_none(),
        "a point cloud must not gain an index accessor"
    );
    let extension = &primitive["extensions"]["KHR_draco_mesh_compression"];
    assert_eq!(
        extension["attributes"]
            .as_object()
            .map(|object| object.len()),
        Some(6),
        "every splat attribute rides the extension's map"
    );
    assert!(import.document().as_value()["extensionsRequired"]
        .as_array()
        .unwrap()
        .iter()
        .any(|name| name.as_str() == Some("KHR_draco_mesh_compression")));

    let bytes = import.to_bytes(crate::OutputFormat::GlbV2).unwrap();
    let reloaded = parse(&bytes, ValidationProfile::Gltf20).unwrap();
    let geometry = reloaded
        .read_primitive(crate::PrimitiveIndex::new(MeshIndex(0), 0))
        .unwrap();
    assert_eq!(geometry.mode(), crate::PrimitiveMode::Points);
    assert!(geometry.indices().is_none());
    assert_eq!(geometry.attributes().len(), 6);
    for attribute in geometry.attributes() {
        assert_eq!(attribute.count(), 5, "{} lost points", attribute.semantic());
    }
}

#[cfg(feature = "draco-encode")]
fn experimental_splat_scene() -> crate::Import {
    use crate::{
        ComponentType, GeometryWriteOptions, Import, JsonValue, PackedAttribute, PackedGeometry,
        PrimitiveMode,
    };

    fn attribute<const N: usize>(semantic: &str, rows: [[f32; N]; 4]) -> PackedAttribute {
        let bytes = rows
            .into_iter()
            .flatten()
            .flat_map(f32::to_le_bytes)
            .collect();
        PackedAttribute::new(
            semantic,
            rows.len(),
            N as u8,
            ComponentType::F32,
            false,
            bytes,
        )
        .unwrap()
    }

    let geometry = PackedGeometry::new(
        PrimitiveMode::Points,
        vec![
            attribute(
                "POSITION",
                [[0., 0., 0.], [1., 0., 0.], [0., 2., 0.], [0., 0., 3.]],
            ),
            attribute(
                "KHR_gaussian_splatting:ROTATION",
                [
                    [0., 0., 0., 1.],
                    [1., 0., 0., 0.],
                    [0., 1., 0., 0.],
                    [0., 0., 1., 0.],
                ],
            ),
            attribute(
                "KHR_gaussian_splatting:SCALE",
                [[1., 2., 3.], [2., 3., 4.], [3., 4., 5.], [4., 5., 6.]],
            ),
            attribute(
                "KHR_gaussian_splatting:OPACITY",
                [[0.125], [0.25], [0.5], [1.]],
            ),
            attribute(
                "KHR_gaussian_splatting:SH_DEGREE_0_COEF_0",
                [[0., 0., 0.], [0.5, 0., 0.], [0., 0.5, 0.], [0., 0., 0.5]],
            ),
        ],
        None,
    )
    .unwrap();
    let mut scene = Import::from_geometry(
        &geometry,
        ValidationProfile::Gltf20,
        GeometryWriteOptions::default(),
    )
    .unwrap();
    let root = scene.document_mut().as_value_mut();
    let base = crate::splat_draco::BASE;
    root["extensionsUsed"] = JsonValue::Array(vec![JsonValue::from(base)]);
    root["meshes"][0]["primitives"][0]["extensions"][base] = JsonValue::object([
        ("kernel", JsonValue::from("ellipse")),
        ("colorSpace", JsonValue::from("srgb_rec709_display")),
    ]);
    scene
}

#[cfg(feature = "draco-encode")]
#[test]
fn experimental_splat_writer_roundtrips_alongside_a_draco_mesh() {
    use crate::{
        ComponentType, CompressionMode, CompressionOptions, GeometryWriteOptions, MeshIndex,
        OutputFormat, PrimitiveIndex,
    };

    let mut scene = experimental_splat_scene();
    let mesh = MeshIndex(0);
    let splat = PrimitiveIndex::new(mesh, 0);
    let source = scene.read_primitive(splat).unwrap();
    let triangle = packed_triangle(ComponentType::F32);
    let triangle_location = scene
        .push_primitive(mesh, &triangle, GeometryWriteOptions::default())
        .unwrap();

    let mut options = CompressionOptions {
        compress_splats: true,
        mode: CompressionMode::Fallback,
        ..CompressionOptions::default()
    };
    let original = scene.to_bytes(OutputFormat::GlbV2).unwrap();
    assert!(scene.compress_primitive(mesh, 0, options).is_err());
    assert_eq!(scene.to_bytes(OutputFormat::GlbV2).unwrap(), original);

    options.mode = CompressionMode::DracoOnly;
    let mut batch = scene.clone();
    batch
        .compress_primitives(&[splat, triangle_location], options)
        .unwrap();
    scene.compress_primitive(mesh, 0, options).unwrap();
    let primitive = scene.document().primitive(mesh, 0).unwrap();
    assert!(crate::extensions::splat_draco_extension(primitive.value()).is_some());
    assert!(primitive
        .extension(crate::KHR_DRACO_MESH_COMPRESSION)
        .is_none());
    scene
        .compress_primitive(mesh, triangle_location.primitive, options)
        .unwrap();

    let bytes = scene.to_bytes(OutputFormat::GlbV2).unwrap();
    assert_eq!(batch.to_bytes(OutputFormat::GlbV2).unwrap(), bytes);
    let mut scene = parse(&bytes, ValidationProfile::Gltf20).unwrap();
    let decoded = scene.read_primitives(&[splat, triangle_location]).unwrap();
    let assert_splats = |actual: &crate::PackedGeometry| {
        assert_eq!(actual.mode(), source.mode());
        assert!(actual.indices().is_none());
        assert_eq!(actual.attributes().len(), source.attributes().len());
        for expected in source.attributes() {
            assert!(
                actual
                    .attributes()
                    .iter()
                    .any(|attribute| attribute == expected),
                "splat attribute {} differs",
                expected.semantic()
            );
        }
    };
    assert_splats(&decoded[0]);
    assert_eq!(
        decoded[1].indices().unwrap().count(),
        triangle.indices().unwrap().count()
    );
    assert!(scene
        .document()
        .primitive(mesh, triangle_location.primitive)
        .unwrap()
        .extension(crate::KHR_DRACO_MESH_COMPRESSION)
        .is_some());

    scene.decompress_in_place().unwrap();
    assert_splats(&scene.read_primitive(splat).unwrap());
    let root = scene.document().as_value();
    for field in ["extensionsUsed", "extensionsRequired"] {
        let names = root[field].as_array().unwrap();
        assert!(names
            .iter()
            .any(|name| name.as_str() == Some("KHR_gaussian_splatting")));
        assert!(names
            .iter()
            .all(|name| name.as_str() != Some(crate::extensions::SPLAT_DRACO)));
    }
}

/// The same primitive, with a fallback kept: the ordinary accessors are
/// rewritten from what the Draco buffer decodes to, per the spec, and the
/// extension is used but not required.
#[cfg(feature = "draco-encode")]
#[test]
fn a_compressed_point_clouds_fallback_decodes_from_the_draco_buffer() {
    use crate::{
        CompressionMode, CompressionOptions, GeometryWriteOptions, Import, MeshIndex,
        QuantizationBits,
    };

    let mut import = Import::from_geometry(
        &splat_geometry(),
        ValidationProfile::Gltf20,
        GeometryWriteOptions::default(),
    )
    .unwrap();
    let report = import
        .compress_primitive(
            MeshIndex(0),
            0,
            CompressionOptions {
                allow_points: true,
                mode: CompressionMode::Fallback,
                quantization: QuantizationBits {
                    position: Some(14),
                    ..QuantizationBits::NONE
                },
                ..CompressionOptions::default()
            },
        )
        .unwrap();
    assert!(report.encoded_bytes > 0);

    let primitive = &import.document().as_value()["meshes"][0]["primitives"][0];
    assert_eq!(primitive["mode"].as_u64(), Some(0));
    assert!(primitive.get("indices").is_none());
    for semantic in ["POSITION", "KHR_gaussian_splatting:OPACITY"] {
        assert!(
            primitive["attributes"].get(semantic).is_some(),
            "the fallback keeps {semantic} as an ordinary accessor"
        );
    }
    assert!(matches!(
        primitive["extensions"]["KHR_draco_mesh_compression"],
        crate::JsonValue::Object(_)
    ));
    let required = import.document().as_value()["extensionsRequired"].as_array();
    assert!(
        required.is_none()
            || !required
                .unwrap()
                .iter()
                .any(|name| name.as_str() == Some("KHR_draco_mesh_compression")),
        "a fallback is not required"
    );
}

/// An indexed points primitive compresses the points its indices name, and
/// the index accessor goes with them: a compressed cloud has no indices, so
/// the one the source carried -- now naming a buffer of stale gather data --
/// must not survive the transform.
#[cfg(feature = "draco-encode")]
#[test]
fn an_indexed_points_primitive_compresses_without_keeping_its_indices() {
    use crate::{
        ComponentType, CompressionOptions, GeometryWriteOptions, Import, MeshIndex,
        PackedAttribute, PackedGeometry, PackedIndices, PrimitiveMode,
    };

    let positions: Vec<u8> = [[0.0f32, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]
        .iter()
        .flatten()
        .flat_map(|v| v.to_le_bytes())
        .collect();
    let geometry = PackedGeometry::new(
        PrimitiveMode::Points,
        vec![PackedAttribute::new("POSITION", 3, 3, ComponentType::F32, false, positions).unwrap()],
        // Three points named out of three positions, in an order the encode
        // gathers: the encoded cloud has three points and no indices.
        Some(PackedIndices::new(3, ComponentType::U8, vec![0, 2, 1]).unwrap()),
    )
    .unwrap();
    let mut import = Import::from_geometry(
        &geometry,
        ValidationProfile::Gltf20,
        GeometryWriteOptions::default(),
    )
    .unwrap();
    let primitive = &import.document().as_value()["meshes"][0]["primitives"][0];
    assert_eq!(primitive["mode"].as_u64(), Some(0));
    assert!(primitive.get("indices").is_some(), "the source is indexed");

    import
        .compress_primitive(
            MeshIndex(0),
            0,
            CompressionOptions {
                allow_points: true,
                ..CompressionOptions::default()
            },
        )
        .unwrap();

    let primitive = &import.document().as_value()["meshes"][0]["primitives"][0];
    assert_eq!(primitive["mode"].as_u64(), Some(0));
    assert!(
        primitive.get("indices").is_none(),
        "a compressed point cloud must not keep the source's index accessor"
    );

    // And what it wrote reads back as the gathered points, unindexed.
    let bytes = import.to_bytes(crate::OutputFormat::GlbV2).unwrap();
    let reloaded = parse(&bytes, ValidationProfile::Gltf20).unwrap();
    let geometry = reloaded
        .read_primitive(crate::PrimitiveIndex::new(MeshIndex(0), 0))
        .unwrap();
    assert_eq!(geometry.mode(), crate::PrimitiveMode::Points);
    assert!(geometry.indices().is_none());
    assert_eq!(geometry.vertex_count(), 3);
}

#[cfg(feature = "draco-encode")]
#[test]
fn experimental_splat_contract_refuses_non_canonical_sh_names() {
    use crate::{CompressionMode, CompressionOptions, JsonValue, MeshIndex};

    let mut scene = experimental_splat_scene();
    let options = CompressionOptions {
        compress_splats: true,
        mode: CompressionMode::DracoOnly,
        ..CompressionOptions::default()
    };
    scene.compress_primitive(MeshIndex(0), 0, options).unwrap();
    let primitive = scene.document().primitive(MeshIndex(0), 0).unwrap();
    crate::splat_draco::contract(scene.document(), primitive).unwrap();

    // Each spelling names a coefficient only when read as a number, which the
    // spec's one-digit pattern does not; the alias must not pass for one.
    for alias in [
        "SH_DEGREE_00_COEF_0",
        "SH_DEGREE_0_COEF_00",
        "SH_DEGREE_+0_COEF_0",
    ] {
        let mut scene = scene.clone();
        let semantic = format!("KHR_gaussian_splatting:{alias}");
        let root = scene.document_mut().as_value_mut();
        let primitive = &mut root["meshes"][0]["primitives"][0];
        let accessor = primitive["attributes"]["KHR_gaussian_splatting:SH_DEGREE_0_COEF_0"]
            .as_u64()
            .unwrap();
        primitive["attributes"][semantic.as_str()] = JsonValue::from(accessor);
        primitive["extensions"][crate::splat_draco::BASE]["extensions"]
            [crate::extensions::SPLAT_DRACO]["attributes"][semantic.as_str()] =
            JsonValue::from(99u64);
        let primitive = scene.document().primitive(MeshIndex(0), 0).unwrap();
        assert!(
            crate::splat_draco::contract(scene.document(), primitive).is_err(),
            "{alias} was accepted as an SH coefficient"
        );
    }
}

#[cfg(feature = "draco-encode")]
#[test]
fn experimental_splat_writer_expands_repeated_indices() {
    use crate::{
        ComponentType, CompressionOptions, GeometryWriteOptions, MeshIndex, OutputFormat,
        PackedGeometry, PackedIndices, PrimitiveIndex, PrimitiveMode,
    };
    let mut scene = experimental_splat_scene();
    let mesh = MeshIndex(0);
    let primitive = PrimitiveIndex::new(mesh, 0);
    let source = scene.read_primitive(primitive).unwrap();
    let indices = [3u8, 0, 3, 1];
    let indexed = PackedGeometry::new(
        PrimitiveMode::Points,
        source.attributes().to_vec(),
        Some(PackedIndices::new(indices.len(), ComponentType::U8, indices.to_vec()).unwrap()),
    )
    .unwrap();
    scene
        .write_primitive(primitive, &indexed, GeometryWriteOptions::default())
        .unwrap();
    assert!(scene
        .document()
        .primitive(mesh, 0)
        .unwrap()
        .indices()
        .is_some());

    scene
        .compress_primitive(
            mesh,
            0,
            CompressionOptions {
                compress_splats: true,
                encoding_method: 1,
                ..CompressionOptions::default()
            },
        )
        .unwrap();

    let bytes = scene.to_bytes(OutputFormat::GlbV2).unwrap();
    let reopened = parse(&bytes, ValidationProfile::Gltf20).unwrap();
    let reference = reopened.document().primitive(mesh, 0).unwrap();
    assert!(reference.indices().is_none());
    assert!(crate::extensions::splat_draco_extension(reference.value()).is_some());
    let decoded = reopened.read_primitive(primitive).unwrap();
    assert_eq!(decoded.vertex_count(), indices.len());
    assert_eq!(decoded.attributes().len(), source.attributes().len());
    for actual in decoded.attributes() {
        let original = source
            .attributes()
            .iter()
            .find(|attribute| attribute.semantic() == actual.semantic())
            .unwrap();
        let width = usize::from(original.components()) * original.component_type().byte_width();
        let expected: Vec<_> = indices
            .iter()
            .flat_map(|&index| {
                let offset = usize::from(index) * width;
                original.bytes()[offset..offset + width].iter().copied()
            })
            .collect();
        assert_eq!(actual.bytes(), expected, "{}", actual.semantic());
    }
}

/// `POINTS` stays opt-in: without `allow_points` the primitive is refused
/// exactly as it always was, whatever its attributes are named.
#[cfg(feature = "draco-encode")]
#[test]
fn a_points_primitive_is_refused_without_allow_points() {
    use crate::{CompressionOptions, GeometryWriteOptions, Import, MeshIndex};

    let mut import = Import::from_geometry(
        &splat_geometry(),
        ValidationProfile::Gltf20,
        GeometryWriteOptions::default(),
    )
    .unwrap();
    let error = import
        .compress_primitive(MeshIndex(0), 0, CompressionOptions::default())
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("allow_points"),
        "the refusal should say what unlocks it, got: {error}"
    );
}

/// A morph-targeted primitive cannot be point-cloud compressed: the cloud
/// carries no connectivity for targets to ride on, and saying so beats
/// silently dropping them.
#[cfg(feature = "draco-encode")]
#[test]
fn a_points_primitive_with_morph_targets_is_refused() {
    use crate::{CompressionOptions, GeometryWriteOptions, Import, MeshIndex};

    let mut import = Import::from_geometry(
        &splat_geometry(),
        ValidationProfile::Gltf20,
        GeometryWriteOptions::default(),
    )
    .unwrap();
    // Morph targets are added the way a document carries them: a `targets`
    // array on the primitive.
    import.document_mut().as_value_mut()["meshes"][0]["primitives"][0]["targets"] =
        crate::JsonValue::Array(vec![crate::JsonValue::object([(
            "POSITION",
            crate::JsonValue::from(0u64),
        )])]);

    let error = import
        .compress_primitive(
            MeshIndex(0),
            0,
            CompressionOptions {
                allow_points: true,
                ..CompressionOptions::default()
            },
        )
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("morph targets"),
        "the refusal should say why, got: {error}"
    );
}

/// A semantic name the extension does not define is refused at the attribute
/// read, not carried as a custom attribute: the spec names its kinds exactly,
/// and a typo in one is a broken splat, not a generic column.
#[cfg(feature = "draco-encode")]
#[test]
fn an_unknown_splat_semantic_is_refused() {
    use crate::{CompressionOptions, GeometryWriteOptions, Import, MeshIndex};

    let geometry = crate::PackedGeometry::new(
        crate::PrimitiveMode::Points,
        vec![
            crate::PackedAttribute::new(
                "POSITION",
                1,
                3,
                crate::ComponentType::F32,
                false,
                vec![0u8; 12],
            )
            .unwrap(),
            crate::PackedAttribute::new(
                "KHR_gaussian_splatting:Rottaion",
                1,
                4,
                crate::ComponentType::F32,
                false,
                vec![0u8; 16],
            )
            .unwrap(),
        ],
        None,
    )
    .unwrap();
    let mut import = Import::from_geometry(
        &geometry,
        ValidationProfile::Gltf20,
        GeometryWriteOptions::default(),
    )
    .unwrap();
    let error = import
        .compress_primitive(
            MeshIndex(0),
            0,
            CompressionOptions {
                allow_points: true,
                ..CompressionOptions::default()
            },
        )
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("KHR_gaussian_splatting:Rottaion"),
        "the refusal should name the semantic, got: {error}"
    );
}

/// The host-neutral encoder takes a `POINTS` primitive on the same terms
/// [`Import::compress_primitive`](crate::Import::compress_primitive) does --
/// strictly opt-in, no indices to declare, and what its fallback decodes is a
/// point cloud, not a triangle list with none.
#[cfg(feature = "draco-encode")]
#[test]
fn the_host_neutral_encoder_takes_a_points_primitive_when_allowed() {
    use crate::{CompressionOptions, DracoPrimitiveEncoding, PrimitiveMode, QuantizationBits};

    // Refused without the option, exactly as the document path refuses it.
    let refused = DracoPrimitiveEncoding::encode(&splat_geometry(), &CompressionOptions::default())
        .unwrap_err()
        .to_string();
    assert!(
        refused.contains("allow_points"),
        "the refusal should say what unlocks it, got: {refused}"
    );

    let options = CompressionOptions {
        allow_points: true,
        quantization: QuantizationBits {
            position: Some(14),
            generic: Some(10),
            ..QuantizationBits::NONE
        },
        ..CompressionOptions::default()
    };
    let encoded = DracoPrimitiveEncoding::encode(&splat_geometry(), &options).unwrap();
    assert!(encoded.index_count() == 0, "a point cloud has no indices");
    let extension = encoded.extension(0).to_json();
    assert_eq!(
        extension["attributes"]
            .as_object()
            .map(|object| object.len()),
        Some(6)
    );
    let decoded = encoded.decoded().unwrap();
    assert_eq!(decoded.mode(), PrimitiveMode::Points);
    assert!(decoded.indices().is_none());
    assert_eq!(decoded.attributes().len(), 6);
}
