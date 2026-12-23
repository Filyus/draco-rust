use crate::json::{JsonArray, JsonRef};
use crate::{Error, Result};

use super::{index_value, ComponentType, ValidationProfile};

pub(super) fn validate_references(root: JsonRef<'_>, profile: ValidationProfile) -> Result<()> {
    let mesh_quantization = crate::attribute_rules::mesh_quantization(root);
    // Functionality glTF 2.1 promotes from extensions counts only in a draft
    // document that sets `asset.minVersion` to 2.1.
    let promoted =
        profile == ValidationProfile::Gltf21Draft && crate::attribute_rules::min_version_2_1(root);
    let version_2_1 =
        profile == ValidationProfile::Gltf21Draft && crate::attribute_rules::version_2_1(root);
    for field in ["extensionsUsed", "extensionsRequired"] {
        if let Some(names) = root.get(field).and_then(JsonRef::as_array) {
            unique_elements(names, field)?;
        }
    }
    // "All glTF extensions required to load and render this asset MUST be
    // listed in extensionsUsed" as well.
    let used: std::collections::HashSet<&str> = root
        .get("extensionsUsed")
        .and_then(JsonRef::as_array)
        .unwrap_or_default()
        .iter()
        .filter_map(JsonRef::as_str)
        .collect();
    for name in root
        .get("extensionsRequired")
        .and_then(JsonRef::as_array)
        .unwrap_or_default()
        .iter()
    {
        if let Some(name) = name.as_str().filter(|name| !used.contains(name)) {
            return Err(Error::Validation(vec![format!(
                "extension {name:?} is required but not listed in extensionsUsed"
            )]));
        }
    }
    let accessors = root
        .get("accessors")
        .and_then(JsonRef::as_array)
        .unwrap_or_default();
    // A POSITION accessor's bounds are checked once, however many primitives
    // and morph targets share it: reading them parses every lexeme, and the
    // input pays for a long one only once.
    let mut position_checked = vec![false; accessors.len()];
    let mut validate_position = |index: usize| -> Result<()> {
        if position_checked
            .get_mut(index)
            .is_some_and(|checked| std::mem::replace(checked, true))
        {
            return Ok(());
        }
        validate_position_accessor(accessors, index)
    };
    // Every reference is checked against the length of the root array it
    // points into, and a document makes thousands of references into a dozen
    // arrays, so the lengths are taken once, in one pass over the root, into
    // a map: a scan of the root members per reference would be quadratic in a
    // root padded with unknown members. The first member of a name is the one
    // counted, as a lookup by name would find.
    let mut lengths: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
    for (name, value) in root.as_object().unwrap_or_default().iter() {
        lengths
            .entry(name)
            .or_insert_with(|| value.as_array().map_or(0, JsonArray::len));
    }
    let len = |name: &str| -> usize { lengths.get(name).copied().unwrap_or(0) };
    let check = |value: JsonRef<'_>, field: &str, target: &str| -> Result<()> {
        if let Some(raw) = value.get(field) {
            let index = raw
                .as_u64()
                .ok_or_else(|| Error::Validation(vec![format!("{field} is not an index")]))?;
            let index = usize::try_from(index).map_err(|_| {
                Error::Validation(vec![format!("{field} does not fit the platform index")])
            })?;
            if index >= len(target) {
                return Err(Error::Validation(vec![format!(
                    "{field} references missing {target}[{index}]"
                )]));
            }
        }
        Ok(())
    };
    let required_index = |value: JsonRef<'_>, field: &str, target: &str| -> Result<()> {
        if value.get(field).is_none() {
            return Err(Error::Validation(vec![format!("{field} is missing")]));
        }
        check(value, field, target)
    };
    let custom_types = root
        .get("extensionsUsed")
        .and_then(JsonRef::as_array)
        .is_some_and(|extensions| !extensions.is_empty());
    let views = root.get("bufferViews").and_then(JsonRef::as_array);
    for view in views.unwrap_or_default() {
        check(view, "buffer", "buffers")?;
    }
    for accessor in root
        .get("accessors")
        .and_then(JsonRef::as_array)
        .unwrap_or_default()
    {
        check(accessor, "bufferView", "bufferViews")?;
        if let Some(sparse) = accessor.get("sparse") {
            for part in ["indices", "values"] {
                if let Some(part) = sparse.get(part) {
                    required_index(part, "bufferView", "bufferViews")?;
                }
            }
            if !sparse
                .get("count")
                .and_then(JsonRef::as_u64)
                .is_some_and(|count| count >= 1)
            {
                return Err(Error::Validation(vec![
                    "sparse count is missing or less than 1".into(),
                ]));
            }
            // The indices' type is the reader's to know whatever the values'
            // type is, so it is checked even for an accessor of a custom one.
            let indices = sparse.get("indices").map(|indices| {
                indices
                    .get("componentType")
                    .map(|component| component.as_u64())
            });
            if let Some(component) = indices {
                let valid = matches!(component, Some(Some(5121 | 5123 | 5125)))
                    || (version_2_1 && component == Some(Some(5135)));
                if !valid {
                    return Err(Error::Validation(vec![
                        "sparse indices componentType is missing or not an unsigned integer type"
                            .into(),
                    ]));
                }
            }
        }
        let component = accessor
            .get("componentType")
            .and_then(JsonRef::as_u64)
            .ok_or_else(|| Error::Validation(vec!["accessor componentType is missing".into()]))?;
        // Component types and accessor types beyond the specification's
        // tables "MAY be added by extensions", so a document that declares an
        // extension may use one; the checks that need a known type are left
        // to whatever reads it.
        let component = match ComponentType::from_gltf(component) {
            Some(component) => Some(component),
            None if custom_types => None,
            None => {
                return Err(Error::Validation(vec![format!(
                    "unsupported accessor componentType {component}"
                )]));
            }
        };
        if let Some(component) = component {
            if !crate::attribute_rules::accessor_component_type(component, version_2_1) {
                return Err(Error::Validation(vec![format!(
                    "accessor componentType {component:?} is not permitted by {profile:?}"
                )]));
            }
            if let Some(normalized) = accessor.get("normalized") {
                let valid = match normalized.as_bool() {
                    Some(false) => true,
                    Some(true) => matches!(
                        component,
                        ComponentType::I8
                            | ComponentType::U8
                            | ComponentType::I16
                            | ComponentType::U16
                    ),
                    None => false,
                };
                if !valid {
                    return Err(Error::Validation(vec![format!(
                        "accessor normalized is invalid for {component:?}"
                    )]));
                }
            }
            // An accessor's offset into its view, the view's offset into its
            // buffer and the view's stride are multiples of the component size;
            // it matters most for the 8-byte components of glTF 2.1, which a
            // reader cannot load in place otherwise.
            let width = component.byte_width() as u64;
            let view = accessor
                .get("bufferView")
                .and_then(JsonRef::as_u64)
                .and_then(|index| usize::try_from(index).ok())
                .and_then(|index| views?.get(index));
            for (owner, field) in [(Some(accessor), "byteOffset")].into_iter().chain(
                [view]
                    .into_iter()
                    .flat_map(|view| [(view, "byteOffset"), (view, "byteStride")]),
            ) {
                if owner
                    .and_then(|owner| owner.get(field))
                    .and_then(JsonRef::as_u64)
                    .is_some_and(|value| value % width != 0)
                {
                    return Err(Error::Validation(vec![format!(
                    "accessor of {component:?} components has a {field} that is not a multiple \
                     of {width}"
                )]));
                }
            }
            // Sparse values align to the component size, sparse indices to their
            // own, both within their view and the view within its buffer.
            // The indices are of an unsigned integer type, `uint64` among them in
            // glTF 2.1.
            let sparse = accessor.get("sparse");
            let index_width = match sparse
                .and_then(|sparse| sparse.get("indices")?.get("componentType"))
                .map(|component| component.as_u64())
            {
                None => None,
                Some(Some(5121)) => Some(1),
                Some(Some(5123)) => Some(2),
                Some(Some(5125)) => Some(4),
                Some(Some(5135)) if version_2_1 => Some(8),
                Some(component) => {
                    return Err(Error::Validation(vec![format!(
                    "sparse indices componentType {} is not an unsigned integer type {profile:?} \
                     permits",
                    component.map_or_else(|| "of a non-integer".into(), |code| code.to_string())
                )]));
                }
            };
            for (name, width) in [("indices", index_width), ("values", Some(width))] {
                let (Some(part), Some(width)) = (sparse.and_then(|sparse| sparse.get(name)), width)
                else {
                    continue;
                };
                let view = part
                    .get("bufferView")
                    .and_then(JsonRef::as_u64)
                    .and_then(|index| usize::try_from(index).ok())
                    .and_then(|index| views?.get(index));
                if [Some(part), view].into_iter().any(|owner| {
                    owner
                        .and_then(|owner| owner.get("byteOffset"))
                        .and_then(JsonRef::as_u64)
                        .is_some_and(|value| value % width != 0)
                }) {
                    return Err(Error::Validation(vec![format!(
                        "sparse {name} of a {component:?} accessor have a byteOffset that is not \
                     a multiple of {width}"
                    )]));
                }
            }
        }
        let kind = accessor
            .get("type")
            .and_then(JsonRef::as_str)
            .ok_or_else(|| Error::Validation(vec!["accessor type is missing".into()]))?;
        if !custom_types
            && !matches!(
                kind,
                "SCALAR" | "VEC2" | "VEC3" | "VEC4" | "MAT2" | "MAT3" | "MAT4"
            )
        {
            return Err(Error::Validation(vec![format!(
                "unsupported accessor type {kind:?}"
            )]));
        }
        if !accessor
            .get("count")
            .and_then(JsonRef::as_u64)
            .is_some_and(|count| count >= 1)
        {
            return Err(Error::Validation(vec![
                "accessor count is missing, invalid or less than 1".into(),
            ]));
        }
    }
    for image in root
        .get("images")
        .and_then(JsonRef::as_array)
        .unwrap_or_default()
    {
        check(image, "bufferView", "bufferViews")?;
    }
    // What glTF 2.1 adds -- the asset's thumbnail, files, external assets,
    // shapes, unique IDs, a node's external asset and bounding volume -- are
    // its properties only in a 2.1 document: in a 2.0 one they are unknown,
    // which no asset is invalid for, as `visible` is without minVersion 2.1.
    if let Some(asset) = root.get("asset").filter(|_| version_2_1) {
        check(asset, "thumbnail", "images")?;
    }
    let list_2_1 = |name: &str| {
        root.get(name)
            .and_then(JsonRef::as_array)
            .filter(|_| version_2_1)
            .unwrap_or_default()
    };
    for file in list_2_1("files") {
        if file.get("mimeType").and_then(JsonRef::as_str).is_none() {
            return Err(Error::Validation(vec![
                "file mimeType is missing or not a string".into(),
            ]));
        }
        let has_uri = match file.get("uri") {
            Some(value) if value.as_str().is_some() => true,
            Some(_) => {
                return Err(Error::Validation(vec!["file uri is not a string".into()]));
            }
            None => false,
        };
        let has_buffer_view = match file.get("bufferView") {
            Some(value) if value.as_u64().is_some() => {
                check(file, "bufferView", "bufferViews")?;
                true
            }
            Some(_) => {
                return Err(Error::Validation(vec![
                    "file bufferView is not an index".into()
                ]));
            }
            None => false,
        };
        if has_uri == has_buffer_view {
            return Err(Error::Validation(vec![
                "file must contain exactly one of uri or bufferView".into(),
            ]));
        }
        if let Some(aliases) = file.get("aliases") {
            let aliases = aliases
                .as_array()
                .ok_or_else(|| Error::Validation(vec!["file aliases is not an array".into()]))?;
            // Aliases redirect the resources of a glTF asset, so only a file
            // of a glTF media type defines them; an extension may allow more.
            let gltf = matches!(
                file.get("mimeType").and_then(JsonRef::as_str),
                Some("model/gltf+json" | "model/gltf-binary")
            );
            if !gltf && !custom_types {
                return Err(Error::Validation(vec![
                    "file aliases belong to a file of a glTF media type".into(),
                ]));
            }
            for entry in aliases {
                if entry.get("alias").and_then(JsonRef::as_str).is_none() {
                    return Err(Error::Validation(vec![
                        "file alias is missing or not a string".into(),
                    ]));
                }
                if entry.get("file").and_then(JsonRef::as_u64).is_none() {
                    return Err(Error::Validation(vec![
                        "file alias target is missing or not an index".into(),
                    ]));
                }
                check(entry, "file", "files")?;
            }
        }
    }
    let files = list_2_1("files");
    for asset in list_2_1("externalAssets") {
        if asset.get("file").and_then(JsonRef::as_u64).is_none() {
            return Err(Error::Validation(vec![
                "external asset file is missing or not an index".into(),
            ]));
        }
        check(asset, "file", "files")?;
        let mime = index_value(asset, "file")
            .and_then(|index| files.get(index))
            .and_then(|file| file.get("mimeType"))
            .and_then(JsonRef::as_str);
        if !matches!(mime, Some("model/gltf+json" | "model/gltf-binary")) {
            return Err(Error::Validation(vec![
                "external asset file must use a glTF media type".into(),
            ]));
        }
    }
    for texture in root
        .get("textures")
        .and_then(JsonRef::as_array)
        .unwrap_or_default()
    {
        check(texture, "sampler", "samplers")?;
        check(texture, "source", "images")?;
    }
    for material in root
        .get("materials")
        .and_then(JsonRef::as_array)
        .unwrap_or_default()
    {
        let pbr = material.get("pbrMetallicRoughness");
        for (owner, field) in [
            (pbr, "baseColorTexture"),
            (pbr, "metallicRoughnessTexture"),
            (Some(material), "normalTexture"),
            (Some(material), "occlusionTexture"),
            (Some(material), "emissiveTexture"),
        ] {
            if let Some(info) = owner.and_then(|owner| owner.get(field)) {
                required_index(info, "index", "textures")?;
            }
        }
    }
    for mesh in root
        .get("meshes")
        .and_then(JsonRef::as_array)
        .unwrap_or_default()
    {
        for primitive in mesh
            .get("primitives")
            .and_then(JsonRef::as_array)
            .unwrap_or_default()
        {
            check(primitive, "indices", "accessors")?;
            if let Some(accessor) =
                index_value(primitive, "indices").and_then(|at| accessors.get(at))
            {
                accessor_format(
                    accessor,
                    "primitive indices",
                    &["SCALAR"],
                    custom_types,
                    |ty, normalized| {
                        !normalized
                            && matches!(
                                ty,
                                ComponentType::U8 | ComponentType::U16 | ComponentType::U32
                            )
                    },
                )?;
            }
            check(primitive, "material", "materials")?;
            // The schema admits any integer as a "custom topology type", as it
            // does component and accessor types, so a document that declares
            // an extension may use one; without one, a mode is one of the
            // seven this specification defines.
            if let Some(mode) = primitive.get("mode") {
                if !mode.as_u64().is_some_and(|mode| mode <= 6 || custom_types) {
                    return Err(Error::Validation(vec![
                        "primitive mode is not one of the seven topology types".into(),
                    ]));
                }
            }
            let attributes = primitive
                .get("attributes")
                .and_then(JsonRef::as_object)
                .filter(|attributes| !attributes.is_empty())
                .ok_or_else(|| {
                    Error::Validation(vec![
                        "primitive requires a non-empty attributes object".into()
                    ])
                })?;
            if let Some(name) = crate::attribute_rules::invalid_attribute_semantic(
                attributes.iter().map(|(name, _)| name),
                promoted,
            ) {
                return Err(Error::Validation(vec![format!(
                    "invalid indexed attribute semantic {name:?}"
                )]));
            }
            for (semantic, index) in attributes {
                let index = index.as_u64().ok_or_else(|| {
                    Error::Validation(vec![format!(
                        "attribute {semantic} is not an accessor index"
                    )])
                })?;
                if usize::try_from(index)
                    .ok()
                    .is_none_or(|index| index >= len("accessors"))
                {
                    return Err(Error::Validation(vec![format!(
                        "attribute {semantic} references missing accessors[{index}]"
                    )]));
                }
                let index = usize::try_from(index).expect("accessor index was range checked");
                validate_attribute_accessor(
                    accessors.get(index).unwrap(),
                    semantic,
                    false,
                    mesh_quantization,
                )?;
                if semantic == "POSITION" {
                    validate_position(index)?;
                }
            }
        }
    }
    for (node_index, node) in root
        .get("nodes")
        .and_then(JsonRef::as_array)
        .unwrap_or_default()
        .iter()
        .enumerate()
    {
        for field in ["camera", "mesh", "skin"] {
            let target = match field {
                "camera" => "cameras",
                "mesh" => "meshes",
                _ => "skins",
            };
            check(node, field, target)?;
        }
        if version_2_1 {
            check(node, "externalAsset", "externalAssets")?;
        }
        validate_transform(&format!("nodes[{node_index}]"), node, &TRANSFORM_FIELDS)?;
        if node.get("matrix").is_some() {
            if let Some(field) = ["translation", "rotation", "scale"]
                .into_iter()
                .find(|field| node.get(field).is_some())
            {
                return Err(Error::Validation(vec![format!(
                    "nodes[{node_index}] defines both matrix and {field}"
                )]));
            }
        }
        // `visible` is recognized only when the asset's minimum version is at
        // least 2.1; otherwise it is an unknown property, which does not make
        // the asset invalid.
        if promoted
            && node
                .get("visible")
                .is_some_and(|visible| visible.as_bool().is_none())
        {
            return Err(Error::Validation(vec![format!(
                "nodes[{node_index}].visible is not a boolean"
            )]));
        }
        if let Some(volume) = node.get("boundingVolume").filter(|_| version_2_1) {
            if !volume.is_object() {
                return Err(Error::Validation(vec![
                    "node boundingVolume is not an object".into(),
                ]));
            }
            if volume.get("shape").and_then(JsonRef::as_u64).is_none() {
                return Err(Error::Validation(vec![
                    "node boundingVolume shape is missing or not an index".into(),
                ]));
            }
            check(volume, "shape", "shapes")?;
            // Box and sphere are the bounding shapes of this specification;
            // an extension may allow more.
            let kind = index_value(volume, "shape")
                .and_then(|shape| root.get("shapes")?.as_array()?.get(shape))
                .and_then(|shape| shape.get("type"))
                .and_then(JsonRef::as_str);
            if let Some(kind) = kind.filter(|kind| !matches!(*kind, "box" | "sphere")) {
                if !custom_types {
                    return Err(Error::Validation(vec![format!(
                        "nodes[{node_index}].boundingVolume names a {kind:?} shape, not a box or a sphere"
                    )]));
                }
            }
            validate_transform(
                &format!("nodes[{node_index}].boundingVolume"),
                volume,
                &TRANSFORM_FIELDS[..3],
            )?;
        }
        if let Some(children) = optional_array(node, "children", "node children")? {
            unique_elements(children, "node children")?;
            for child in children {
                if child.as_u64().is_none_or(|index| {
                    usize::try_from(index)
                        .ok()
                        .is_none_or(|index| index >= len("nodes"))
                }) {
                    return Err(Error::Validation(vec![
                        "node child references a missing node".into(),
                    ]));
                }
            }
        }
    }
    for scene in root
        .get("scenes")
        .and_then(JsonRef::as_array)
        .unwrap_or_default()
    {
        if let Some(nodes) = optional_array(scene, "nodes", "scene nodes")? {
            unique_elements(nodes, "scene nodes")?;
            for node in nodes {
                if node.as_u64().is_none_or(|index| {
                    usize::try_from(index)
                        .ok()
                        .is_none_or(|index| index >= len("nodes"))
                }) {
                    return Err(Error::Validation(vec![
                        "scene references a missing node".into()
                    ]));
                }
            }
        }
    }
    validate_node_hierarchy(root)?;
    check(root, "scene", "scenes")?;
    for skin in root
        .get("skins")
        .and_then(JsonRef::as_array)
        .unwrap_or_default()
    {
        check(skin, "inverseBindMatrices", "accessors")?;
        if let Some(accessor) =
            index_value(skin, "inverseBindMatrices").and_then(|at| accessors.get(at))
        {
            accessor_format(
                accessor,
                "skin inverseBindMatrices",
                &["MAT4"],
                custom_types,
                |ty, normalized| !normalized && ty == ComponentType::F32,
            )?;
        }
        check(skin, "skeleton", "nodes")?;
        if let Some(joints) = skin.get("joints").and_then(JsonRef::as_array) {
            unique_elements(joints, "skin joints")?;
            for joint in joints {
                if joint.as_u64().is_none_or(|index| {
                    usize::try_from(index)
                        .ok()
                        .is_none_or(|index| index >= len("nodes"))
                }) {
                    return Err(Error::Validation(vec![
                        "skin references a missing joint node".into(),
                    ]));
                }
            }
        }
    }
    for mesh in root
        .get("meshes")
        .and_then(JsonRef::as_array)
        .unwrap_or_default()
    {
        for primitive in mesh
            .get("primitives")
            .and_then(JsonRef::as_array)
            .unwrap_or_default()
        {
            for target in primitive
                .get("targets")
                .and_then(JsonRef::as_array)
                .unwrap_or_default()
            {
                if let Some(attributes) = target.as_object() {
                    for (semantic, index) in attributes {
                        let accessor = index
                            .as_u64()
                            .and_then(|index| usize::try_from(index).ok())
                            .and_then(|index| accessors.get(index))
                            .ok_or_else(|| {
                                Error::Validation(vec![format!(
                                "morph target attribute {semantic} references a missing accessor"
                            )])
                            })?;
                        validate_attribute_accessor(accessor, semantic, true, mesh_quantization)?;
                        if semantic == "POSITION" {
                            let index =
                                index.as_u64().and_then(|index| usize::try_from(index).ok());
                            validate_position(index.expect("found above"))?;
                        }
                    }
                }
            }
        }
    }
    for animation in root
        .get("animations")
        .and_then(JsonRef::as_array)
        .unwrap_or_default()
    {
        let samplers = animation
            .get("samplers")
            .and_then(JsonRef::as_array)
            .unwrap_or_default();
        for sampler in samplers {
            required_index(sampler, "input", "accessors")?;
            required_index(sampler, "output", "accessors")?;
            if let Some(input) = index_value(sampler, "input").and_then(|at| accessors.get(at)) {
                accessor_format(
                    input,
                    "animation sampler input",
                    &["SCALAR"],
                    custom_types,
                    |ty, normalized| !normalized && ty == ComponentType::F32,
                )?;
                if input.get("min").is_none() || input.get("max").is_none() {
                    return Err(Error::Validation(vec![
                        "animation sampler input has no min and max".into(),
                    ]));
                }
            }
            // Both schemas allow a custom interpolation mode by any name, as
            // they allow a custom channel path.
            if sampler
                .get("interpolation")
                .is_some_and(|interpolation| interpolation.as_str().is_none())
            {
                return Err(Error::Validation(vec![
                    "animation sampler interpolation is not a string".into(),
                ]));
            }
        }
        let mut animated = std::collections::HashSet::new();
        for channel in animation
            .get("channels")
            .and_then(JsonRef::as_array)
            .unwrap_or_default()
        {
            let sampler = channel.get("sampler").and_then(JsonRef::as_u64);
            if sampler.is_none_or(|index| {
                usize::try_from(index)
                    .ok()
                    .is_none_or(|index| index >= samplers.len())
            }) {
                return Err(Error::Validation(vec![
                    "animation channel references a missing sampler".into(),
                ]));
            }
            if let Some(target) = channel.get("target") {
                check(target, "node", "nodes")?;
                let path = target
                    .get("path")
                    .and_then(JsonRef::as_str)
                    .ok_or_else(|| {
                        Error::Validation(vec!["animation channel target path is missing".into()])
                    })?;
                // The schema lets `path` be any string: the core paths, the
                // `pointer` path of KHR_animation_pointer, glTF 2.1's
                // `visible`, or one an extension or application defines and a
                // reader is free to skip. Refusing an unknown one would lose
                // the whole asset over an animation nobody had to play.
                //
                // `visible` drives glTF 2.1's `node.visible`, which switches,
                // so only a step sampler may animate it -- by path or, through
                // KHR_animation_pointer, by `/nodes/<n>/visible`.
                let pointer = target
                    .get("extensions")
                    .and_then(|extensions| extensions.get(crate::KHR_ANIMATION_POINTER))
                    .map(|extension| {
                        extension
                            .get("pointer")
                            .and_then(JsonRef::as_str)
                            .ok_or_else(|| {
                                Error::Validation(vec![
                                    "KHR_animation_pointer pointer is missing or is not a string"
                                        .into(),
                                ])
                            })
                    })
                    .transpose()?;
                // The extension defines `pointer` as the path of a channel that
                // carries it; without it the path names nothing to write.
                if path == "pointer" && pointer.is_none() {
                    return Err(Error::Validation(vec![
                        "animation channel path \"pointer\" has no KHR_animation_pointer".into(),
                    ]));
                }
                let pointer = pointer.filter(|_| path == "pointer");
                // A boolean a pointer names is animated with STEP, as
                // KHR_animation_pointer requires of every boolean; the 2.1
                // `visible` property only where it is recognized.
                let node_pointer = |suffix: &str| {
                    pointer.is_some_and(|pointer| {
                        pointer
                            .strip_prefix("/nodes/")
                            .and_then(|rest| rest.strip_suffix(suffix))
                            .is_some_and(|index| {
                                !index.is_empty() && index.bytes().all(|byte| byte.is_ascii_digit())
                            })
                    })
                };
                let visible = (promoted && (path == "visible" || node_pointer("/visible")))
                    || node_pointer("/extensions/KHR_node_visibility/visible");
                let sampler = channel
                    .get("sampler")
                    .and_then(JsonRef::as_u64)
                    .and_then(|index| samplers.get(usize::try_from(index).ok()?));
                let output = sampler
                    .and_then(|sampler| index_value(sampler, "output"))
                    .and_then(|at| accessors.get(at));
                // The output of a core path has the format its property takes.
                let float_or_normalized = |ty: ComponentType, normalized: bool| {
                    ty == ComponentType::F32
                        || (normalized
                            && matches!(
                                ty,
                                ComponentType::I8
                                    | ComponentType::U8
                                    | ComponentType::I16
                                    | ComponentType::U16
                            ))
                };
                let format: Option<(&[&str], &AllowedFormat)> = match path {
                    "translation" | "scale" => Some((&["VEC3"], &|ty, normalized| {
                        !normalized && ty == ComponentType::F32
                    })),
                    "rotation" => Some((&["VEC4"], &float_or_normalized)),
                    "weights" => Some((&["SCALAR"], &float_or_normalized)),
                    _ if visible => Some((&["SCALAR"], &|ty, normalized| {
                        !normalized && ty == ComponentType::U8
                    })),
                    _ => None,
                };
                if let (Some(output), Some((types, allowed))) = (output, format) {
                    accessor_format(
                        output,
                        "animation sampler output",
                        types,
                        custom_types,
                        allowed,
                    )?;
                }
                if visible {
                    let interpolation = sampler
                        .and_then(|sampler| sampler.get("interpolation"))
                        .and_then(JsonRef::as_str)
                        .unwrap_or("LINEAR");
                    if interpolation != "STEP" {
                        return Err(Error::Validation(vec![
                            "an animation of node visibility must use STEP interpolation".into(),
                        ]));
                    }
                }
                if let Some(property) = AnimatedProperty::of(target, path, pointer, promoted) {
                    if !animated.insert(property) {
                        return Err(Error::Validation(vec![format!(
                            "animation has more than one channel targeting {property}"
                        )]));
                    }
                }
            } else {
                return Err(Error::Validation(vec![
                    "animation channel target is missing".into(),
                ]));
            }
        }
    }
    validate_draco_extension(root, &check)?;
    if version_2_1 {
        validate_shapes(root)?;
        validate_unique_ids(root)?;
    }
    Ok(())
}

/// The property an animation channel writes, by which the channels of one
/// animation must differ. A pointer to a property that a core path also names
/// is that node property, so the two spellings compare equal.
#[cfg(feature = "strict-validation")]
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum AnimatedProperty<'a> {
    Node { index: usize, name: &'a str },
    Pointer(&'a str),
}

#[cfg(feature = "strict-validation")]
impl<'a> AnimatedProperty<'a> {
    /// `None` for a channel a reader ignores: one with a path this
    /// specification does not define, or a core path without a node.
    fn of(
        target: JsonRef<'_>,
        path: &'a str,
        pointer: Option<&'a str>,
        promoted: bool,
    ) -> Option<Self> {
        let is_node_property = |name: &str| {
            matches!(name, "translation" | "rotation" | "scale" | "weights")
                || (promoted && name == "visible")
        };
        let Some(pointer) = pointer else {
            return index_value(target, "node")
                .filter(|_| is_node_property(path))
                .map(|index| Self::Node { index, name: path });
        };
        let node_property = pointer
            .strip_prefix("/nodes/")
            .and_then(|rest| rest.split_once('/'))
            .filter(|(_, name)| is_node_property(name))
            .and_then(|(digits, name)| {
                // Only the canonical spelling of an index is one in a JSON
                // pointer: `01` and `+1` do not name element 1.
                if digits.starts_with('+') || (digits.starts_with('0') && digits.len() > 1) {
                    return None;
                }
                let index = digits.parse::<usize>().ok()?;
                Some(Self::Node { index, name })
            });
        Some(node_property.unwrap_or(Self::Pointer(pointer)))
    }
}

#[cfg(feature = "strict-validation")]
impl std::fmt::Display for AnimatedProperty<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Node { index, name } => write!(f, "nodes[{index}].{name}"),
            Self::Pointer(pointer) => write!(f, "{pointer:?}"),
        }
    }
}

/// An optional member that must be an array when it is present.
#[cfg(feature = "strict-validation")]
fn optional_array<'a>(
    owner: JsonRef<'a>,
    field: &str,
    what: &str,
) -> Result<Option<JsonArray<'a>>> {
    owner
        .get(field)
        .map(|value| {
            value
                .as_array()
                .ok_or_else(|| Error::Validation(vec![format!("{what} is not an array")]))
        })
        .transpose()
}

#[cfg(feature = "strict-validation")]
fn validate_attribute_accessor(
    accessor: JsonRef<'_>,
    name: &str,
    morph: bool,
    quantized: bool,
) -> Result<()> {
    let Some(semantic) = crate::attribute_rules::Semantic::from_name(name) else {
        return Ok(());
    };
    let kind = accessor.get("type").and_then(JsonRef::as_str);
    let components = match kind {
        Some("VEC2") => 2,
        Some("VEC3") => 3,
        Some("VEC4") => 4,
        _ => 0,
    };
    let ty = accessor
        .get("componentType")
        .and_then(JsonRef::as_u64)
        .and_then(ComponentType::from_gltf);
    let normalized = accessor
        .get("normalized")
        .and_then(JsonRef::as_bool)
        .unwrap_or(false);
    if !semantic.components(morph).contains(&components)
        || !ty.is_some_and(|ty| semantic.allows(ty, normalized, morph, quantized))
    {
        let usage = if morph {
            "morph target"
        } else {
            "vertex attribute"
        };
        return Err(Error::Validation(vec![format!(
            "{usage} {name} has invalid accessor format {kind:?}/{ty:?}/normalized={normalized}"
        )]));
    }
    Ok(())
}

#[cfg(feature = "strict-validation")]
fn validate_position_accessor(accessors: JsonArray<'_>, index: usize) -> Result<()> {
    let accessor = accessors
        .get(index)
        .ok_or_else(|| Error::Validation(vec![format!("POSITION accessor {index} is missing")]))?;
    if accessor.get("type").and_then(JsonRef::as_str) != Some("VEC3") {
        return Err(Error::Validation(vec![format!(
            "POSITION accessor {index} must have type VEC3"
        )]));
    }

    let mut bounds = Vec::with_capacity(2);
    for field in ["min", "max"] {
        let values = accessor
            .get(field)
            .and_then(JsonRef::as_array)
            .filter(|values| values.len() == 3)
            .ok_or_else(|| {
                Error::Validation(vec![format!(
                    "POSITION accessor {index} must define three-component {field} bounds"
                )])
            })?;
        let values = values
            .iter()
            .map(|value| value.as_f64().filter(|value| value.is_finite()))
            .collect::<Option<Vec<_>>>()
            .ok_or_else(|| {
                Error::Validation(vec![format!(
                    "POSITION accessor {index} {field} bounds must be finite numbers"
                )])
            })?;
        bounds.push(values);
    }
    if bounds[0].iter().zip(&bounds[1]).any(|(min, max)| min > max) {
        return Err(Error::Validation(vec![format!(
            "POSITION accessor {index} min bounds exceed max bounds"
        )]));
    }
    Ok(())
}

#[cfg(feature = "strict-validation")]
fn validate_node_hierarchy(root: JsonRef<'_>) -> Result<()> {
    let nodes = root
        .get("nodes")
        .and_then(JsonRef::as_array)
        .unwrap_or_default();
    let mut parents = vec![None; nodes.len()];
    let mut edges = vec![Vec::new(); nodes.len()];

    for (parent, node) in nodes.iter().enumerate() {
        for child in node
            .get("children")
            .and_then(JsonRef::as_array)
            .unwrap_or_default()
        {
            let child = child
                .as_u64()
                .and_then(|value| usize::try_from(value).ok())
                .filter(|child| *child < nodes.len())
                .ok_or_else(|| {
                    Error::Validation(vec!["node child references a missing node".into()])
                })?;
            if let Some(existing) = parents[child] {
                let message = if existing == parent {
                    format!("nodes[{parent}] lists child nodes[{child}] more than once")
                } else {
                    format!(
                        "nodes[{child}] has multiple parents: nodes[{existing}] and nodes[{parent}]"
                    )
                };
                return Err(Error::Validation(vec![message]));
            }
            parents[child] = Some(parent);
            edges[parent].push(child);
        }
    }

    // Iterative depth-first traversal avoids consuming the call stack on large
    // scenes while still detecting back edges in disconnected node trees.
    let mut state = vec![0u8; nodes.len()];
    for start in 0..nodes.len() {
        if state[start] != 0 {
            continue;
        }
        state[start] = 1;
        let mut stack = vec![(start, 0usize)];
        while let Some((node, next_child)) = stack.last_mut() {
            if *next_child == edges[*node].len() {
                state[*node] = 2;
                stack.pop();
                continue;
            }
            let child = edges[*node][*next_child];
            *next_child += 1;
            match state[child] {
                0 => {
                    state[child] = 1;
                    stack.push((child, 0));
                }
                1 => {
                    return Err(Error::Validation(vec![format!(
                        "node hierarchy contains a cycle through nodes[{child}]"
                    )]))
                }
                _ => {}
            }
        }
    }

    for (scene_index, scene) in root
        .get("scenes")
        .and_then(JsonRef::as_array)
        .unwrap_or_default()
        .iter()
        .enumerate()
    {
        for root_node in scene
            .get("nodes")
            .and_then(JsonRef::as_array)
            .unwrap_or_default()
        {
            let root_node = root_node
                .as_u64()
                .and_then(|value| usize::try_from(value).ok())
                .filter(|node| *node < nodes.len())
                .ok_or_else(|| Error::Validation(vec!["scene references a missing node".into()]))?;
            if let Some(parent) = parents[root_node] {
                return Err(Error::Validation(vec![format!(
                    "scenes[{scene_index}] uses nodes[{root_node}] as a root, but it is a child of nodes[{parent}]"
                )]));
            }
        }
    }

    Ok(())
}

#[cfg(feature = "strict-validation")]
fn validate_draco_extension(
    root: JsonRef<'_>,
    check: &impl Fn(JsonRef<'_>, &str, &str) -> Result<()>,
) -> Result<()> {
    const NAME: &str = crate::KHR_DRACO_MESH_COMPRESSION;
    let listed = |field: &str| {
        root.get(field)
            .and_then(JsonRef::as_array)
            .is_some_and(|values| values.iter().any(|value| value.as_str() == Some(NAME)))
    };
    let required = listed("extensionsRequired");
    let used = std::cell::OnceCell::new();
    let accessors = root
        .get("accessors")
        .and_then(JsonRef::as_array)
        .unwrap_or_default();
    for mesh in root
        .get("meshes")
        .and_then(JsonRef::as_array)
        .unwrap_or_default()
    {
        for primitive in mesh
            .get("primitives")
            .and_then(JsonRef::as_array)
            .unwrap_or_default()
        {
            let Some(extension) = primitive
                .get("extensions")
                .and_then(|value| value.get(NAME))
            else {
                continue;
            };
            if !*used.get_or_init(|| listed("extensionsUsed")) {
                return Err(Error::Validation(vec![
                    "KHR_draco_mesh_compression is missing from extensionsUsed".into(),
                ]));
            }
            let mode = primitive.get("mode").and_then(JsonRef::as_u64).unwrap_or(4);
            // The extension's own text covers triangle connectivity only, and
            // a strict reader of its mode table would stop at 4 and 5. This
            // crate's writer also produces POINTS under it, on an explicit
            // `CompressionOptions::allow_points` request, and a stream that
            // decodes as a point cloud is self-consistent geometry whatever a
            // strict reading of the mode table says -- so 0 is accepted here,
            // which is what lets this crate read back what it writes.
            if !matches!(mode, 0 | 4 | 5) {
                return Err(Error::Validation(vec![
                    "KHR_draco_mesh_compression requires TRIANGLES, TRIANGLE_STRIP \
                     or POINTS"
                        .into(),
                ]));
            }
            check(extension, "bufferView", "bufferViews")?;
            let attributes = extension
                .get("attributes")
                .and_then(JsonRef::as_object)
                .ok_or_else(|| {
                    Error::Validation(vec!["Draco extension attributes is not an object".into()])
                })?;
            let primitive_attributes = primitive
                .get("attributes")
                .and_then(JsonRef::as_object)
                .ok_or_else(|| {
                    Error::Validation(vec!["Draco primitive attributes is not an object".into()])
                })?;
            let mut unique_ids = std::collections::BTreeSet::new();
            for (semantic, unique_id) in attributes {
                let unique_id = unique_id
                    .as_u64()
                    .and_then(|value| u32::try_from(value).ok())
                    .ok_or_else(|| {
                        Error::Validation(vec![format!(
                            "Draco attribute {semantic:?} unique id is not a u32"
                        )])
                    })?;
                if !unique_ids.insert(unique_id) {
                    return Err(Error::Validation(vec![format!(
                        "Draco unique id {unique_id} is mapped more than once"
                    )]));
                }
                if primitive_attributes.get(semantic).is_none() {
                    return Err(Error::Validation(vec![format!(
                        "Draco attribute {semantic:?} is absent from primitive attributes"
                    )]));
                }
            }
            if required {
                for (semantic, _) in attributes {
                    let accessor = primitive_attributes
                        .get(semantic)
                        .and_then(JsonRef::as_u64)
                        .and_then(|value| usize::try_from(value).ok())
                        .and_then(|index| accessors.get(index))
                        .ok_or_else(|| {
                            Error::Validation(vec!["Draco accessor is invalid".into()])
                        })?;
                    if accessor.get("bufferView").is_some() || accessor.get("sparse").is_some() {
                        return Err(Error::Validation(vec![
                            "Draco-only accessor must not retain raw buffer data".into(),
                        ]));
                    }
                }
                if let Some(index) = primitive.get("indices") {
                    let accessor = index
                        .as_u64()
                        .and_then(|value| usize::try_from(value).ok())
                        .and_then(|index| accessors.get(index))
                        .ok_or_else(|| {
                            Error::Validation(vec!["Draco index accessor is invalid".into()])
                        })?;
                    if accessor.get("bufferView").is_some() || accessor.get("sparse").is_some() {
                        return Err(Error::Validation(vec![
                            "Draco-only index accessor must not retain raw buffer data".into(),
                        ]));
                    }
                }
            }
        }
    }
    Ok(())
}

#[cfg(feature = "strict-validation")]
const CORE_SHAPE_TYPES: [&str; 7] = [
    "box",
    "capsule",
    "convexMesh",
    "cylinder",
    "mesh",
    "plane",
    "sphere",
];

/// Checks each shape against the draft's schema and its rule against
/// degenerate shapes. A core shape's own object is optional, and its
/// parameters then take their defaults, which are valid.
#[cfg(feature = "strict-validation")]
fn validate_shapes(root: JsonRef<'_>) -> Result<()> {
    let meshes = root
        .get("meshes")
        .and_then(JsonRef::as_array)
        .unwrap_or_default();
    for (index, shape) in root
        .get("shapes")
        .and_then(JsonRef::as_array)
        .unwrap_or_default()
        .iter()
        .enumerate()
    {
        let kind = shape.get("type").and_then(JsonRef::as_str).ok_or_else(|| {
            Error::Validation(vec!["shape type is missing or not a string".into()])
        })?;
        if !CORE_SHAPE_TYPES.contains(&kind) {
            continue;
        }
        if let Some(other) = CORE_SHAPE_TYPES
            .into_iter()
            .find(|other| *other != kind && shape.get(other).is_some())
        {
            return Err(Error::Validation(vec![format!(
                "shapes[{index}] is a {kind:?} and must not define a {other:?} object"
            )]));
        }
        if matches!(kind, "mesh" | "convexMesh") {
            let fail = |reason| Error::Validation(vec![format!("shapes[{index}].{kind} {reason}")]);
            let mesh = shape
                .get(kind)
                .and_then(|definition| index_value(definition, "mesh"))
                .and_then(|mesh| meshes.get(mesh))
                .ok_or_else(|| fail("must reference an existing mesh"))?;
            let primitive = mesh
                .get("primitives")
                .and_then(JsonRef::as_array)
                .filter(|primitives| primitives.len() == 1)
                .and_then(|primitives| primitives.get(0))
                .ok_or_else(|| fail("must reference a mesh with exactly one primitive"))?;
            if !matches!(
                primitive.get("mode").map_or(Some(4), JsonRef::as_u64),
                Some(4..=6)
            ) || primitive
                .get("attributes")
                .and_then(|attributes| attributes.get("POSITION"))
                .is_none()
            {
                return Err(fail("requires a triangle primitive with POSITION"));
            }
        } else if let Some(definition) = shape.get(kind) {
            validate_shape_parameters(index, kind, definition)?;
        }
    }
    Ok(())
}

#[cfg(feature = "strict-validation")]
fn validate_shape_parameters(index: usize, kind: &str, definition: JsonRef<'_>) -> Result<()> {
    let fail = |what: String| Error::Validation(vec![format!("shapes[{index}].{kind}: {what}")]);
    if !definition.is_object() {
        return Err(fail("is not an object".into()));
    }
    let number = |name: &str| -> Result<Option<f64>> {
        definition
            .get(name)
            .map(|value| {
                value
                    .as_f64()
                    .ok_or_else(|| fail(format!("{name} is not a number")))
            })
            .transpose()
    };
    let positive = |name: &str| -> Result<()> {
        match number(name)? {
            Some(value) if value <= 0.0 => Err(fail(format!("{name} must be greater than zero"))),
            _ => Ok(()),
        }
    };
    match kind {
        "sphere" => positive("radius")?,
        "box" => {
            if let Some(size) = definition.get("size") {
                let sizes = size
                    .as_array()
                    .filter(|sizes| sizes.len() == 3)
                    .ok_or_else(|| fail("size is not an array of three numbers".into()))?;
                for value in sizes {
                    match value.as_f64() {
                        Some(value) if value > 0.0 => {}
                        _ => return Err(fail("every size must be a number above zero".into())),
                    }
                }
            }
        }
        "plane" => {
            positive("sizeX")?;
            positive("sizeZ")?;
        }
        _ => {
            positive("height")?;
            let mut radii = [0.5f64; 2];
            for (radius, name) in radii.iter_mut().zip(["radiusBottom", "radiusTop"]) {
                if let Some(value) = number(name)? {
                    if value < 0.0 {
                        return Err(fail(format!("{name} must not be negative")));
                    }
                    *radius = value;
                }
            }
            if radii == [0.0, 0.0] {
                return Err(fail(
                    "radiusTop and radiusBottom must not both be zero".into(),
                ));
            }
        }
    }
    Ok(())
}

/// Checks the transform a bounding volume places its shape with.
/// The transform members a node may carry: their lengths, and whether the
/// array is a quaternion.
#[cfg(feature = "strict-validation")]
const TRANSFORM_FIELDS: [(&str, usize); 4] = [
    ("rotation", 4),
    ("scale", 3),
    ("translation", 3),
    ("matrix", 16),
];

/// A node's or a bounding volume's transform: each member present is an array
/// of its length of finite numbers, and a rotation is a unit quaternion within
/// a margin for the precision it was written at.
#[cfg(feature = "strict-validation")]
fn validate_transform(owner: &str, object: JsonRef<'_>, fields: &[(&str, usize)]) -> Result<()> {
    for &(name, length) in fields {
        let Some(value) = object.get(name) else {
            continue;
        };
        let components = value
            .as_array()
            .filter(|components| components.len() == length)
            .and_then(|components| {
                components
                    .iter()
                    .map(|value| value.as_f64().filter(|value| value.is_finite()))
                    .collect::<Option<Vec<_>>>()
            })
            .ok_or_else(|| {
                Error::Validation(vec![format!(
                    "{owner}.{name} is not an array of {length} finite numbers"
                )])
            })?;
        // "Unit within the margin of floating-point precision": a quaternion
        // written at four significant digits is off by about 1e-4 in its
        // squared norm, so the margin allows a little more than that and
        // nothing near a quaternion that is not meant to be unit.
        let norm: f64 = components.iter().map(|value| value * value).sum();
        if name == "rotation" && (norm - 1.0).abs() > 1e-3 {
            return Err(Error::Validation(vec![format!(
                "{owner}.rotation is not a unit quaternion"
            )]));
        }
    }
    Ok(())
}

/// Whether a component type, normalized or not, is one a usage takes.
#[cfg(feature = "strict-validation")]
type AllowedFormat = dyn Fn(ComponentType, bool) -> bool;

/// An accessor that core data reads -- indices, inverse bind matrices,
/// animation input and output -- has one of `types` and a component type
/// `allowed` takes. A custom component type, which a document declaring an
/// extension may use, is the extension's to define.
#[cfg(feature = "strict-validation")]
fn accessor_format(
    accessor: JsonRef<'_>,
    usage: &str,
    types: &[&str],
    custom_types: bool,
    allowed: impl Fn(ComponentType, bool) -> bool,
) -> Result<()> {
    let kind = accessor.get("type").and_then(JsonRef::as_str);
    let component = accessor.get("componentType").and_then(JsonRef::as_u64);
    let normalized = accessor
        .get("normalized")
        .and_then(JsonRef::as_bool)
        .unwrap_or(false);
    let valid_kind = kind.is_some_and(|kind| types.contains(&kind));
    let valid_component = match component.and_then(ComponentType::from_gltf) {
        Some(ty) => allowed(ty, normalized),
        None => custom_types,
    };
    if !valid_kind || !valid_component {
        return Err(Error::Validation(vec![format!(
            "{usage} accessor has invalid format {kind:?}/{component:?}/normalized={normalized}"
        )]));
    }
    Ok(())
}

/// glTF 2.0.2 and 2.1 require the elements of several arrays to be unique:
/// root nodes of a scene, children of a node, joints of a skin and the
/// extension lists. A duplicate of an index or a name refuses.
#[cfg(feature = "strict-validation")]
fn unique_elements(array: JsonArray<'_>, what: &str) -> Result<()> {
    use std::collections::BTreeSet;

    let mut indices = BTreeSet::new();
    let mut names = BTreeSet::new();
    for element in array.iter() {
        let fresh = match (element.as_u64(), element.as_str()) {
            (Some(index), _) => indices.insert(index),
            (None, Some(name)) => names.insert(name),
            (None, None) => true,
        };
        if !fresh {
            return Err(Error::Validation(vec![format!(
                "{what} contain a duplicate element"
            )]));
        }
    }
    Ok(())
}

/// The root `uniqueIds` object of glTF 2.1: each key is a UID, not empty and
/// free of the characters the draft reserves, and each value names an
/// existing element of the document with a JSON pointer that does not lead
/// back into `uniqueIds`.
#[cfg(feature = "strict-validation")]
fn validate_unique_ids(root: JsonRef<'_>) -> Result<()> {
    use std::collections::BTreeSet;

    let Some(unique_ids) = root.get("uniqueIds") else {
        return Ok(());
    };
    let entries = unique_ids
        .as_object()
        .ok_or_else(|| Error::Validation(vec!["uniqueIds is not an object".into()]))?;
    if entries.is_empty() {
        return Err(Error::Validation(vec!["uniqueIds is empty".into()]));
    }
    let mut seen = BTreeSet::new();
    for (uid, entry) in entries.iter() {
        if uid.is_empty() || uid.chars().any(reserved_in_unique_id) {
            return Err(Error::Validation(vec![format!(
                "unique ID {uid:?} is empty or contains a reserved character"
            )]));
        }
        if !seen.insert(uid) {
            return Err(Error::Validation(vec![format!(
                "unique ID {uid:?} appears twice"
            )]));
        }
        let pointer = entry
            .get("pointer")
            .and_then(JsonRef::as_str)
            .ok_or_else(|| {
                Error::Validation(vec![format!("unique ID {uid:?} has no pointer string")])
            })?;
        if !is_json_pointer(pointer)
            || pointer == "/uniqueIds"
            || pointer.starts_with("/uniqueIds/")
        {
            return Err(Error::Validation(vec![format!(
                "unique ID {uid:?} pointer {pointer:?} is not a JSON pointer outside uniqueIds"
            )]));
        }
        if root.pointer(pointer).is_none() {
            return Err(Error::Validation(vec![format!(
                "unique ID {uid:?} pointer {pointer:?} names nothing in the document"
            )]));
        }
    }
    Ok(())
}

/// The characters a glTF 2.1 unique ID may not contain.
#[cfg(feature = "strict-validation")]
fn reserved_in_unique_id(character: char) -> bool {
    matches!(
        character,
        '"' | '#'
            | '*'
            | ','
            | '.'
            | ':'
            | '|'
            | '?'
            | '@'
            | '<'
            | '>'
            | '{'
            | '}'
            | '['
            | ']'
            | '/'
            | '\\'
            | '%'
    ) || matches!(character, '\u{0}'..='\u{1f}' | '\u{7f}'..='\u{9f}')
}

/// A non-empty JSON pointer whose escapes are only `~0` and `~1`, as the
/// `uniqueIds` schema requires.
#[cfg(feature = "strict-validation")]
fn is_json_pointer(pointer: &str) -> bool {
    pointer.starts_with('/')
        && pointer
            .split('~')
            .skip(1)
            .all(|rest| rest.starts_with('0') || rest.starts_with('1'))
}
