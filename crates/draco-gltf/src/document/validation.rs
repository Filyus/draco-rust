use crate::json::{JsonArray, JsonRef};
use crate::{Error, Result};

use super::{index_value, ComponentType, ValidationProfile};

pub(super) fn validate_references(root: JsonRef<'_>, profile: ValidationProfile) -> Result<()> {
    let mesh_quantization = crate::attribute_rules::mesh_quantization(root);
    let accessors = root
        .get("accessors")
        .and_then(JsonRef::as_array)
        .unwrap_or_default();
    // Every reference is checked against the length of the root array it
    // points into, and a document makes thousands of references into a dozen
    // arrays, so the lengths are taken once. The first member of a name is
    // the one counted, as a lookup by name would find.
    let lengths: Vec<(&str, usize)> = root
        .as_object()
        .unwrap_or_default()
        .iter()
        .map(|(name, value)| (name, value.as_array().map_or(0, JsonArray::len)))
        .collect();
    let len = |name: &str| -> usize {
        lengths
            .iter()
            .find(|(key, _)| *key == name)
            .map_or(0, |(_, len)| *len)
    };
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
    for view in root
        .get("bufferViews")
        .and_then(JsonRef::as_array)
        .unwrap_or_default()
    {
        check(view, "buffer", "buffers")?;
    }
    for accessor in root
        .get("accessors")
        .and_then(JsonRef::as_array)
        .unwrap_or_default()
    {
        check(accessor, "bufferView", "bufferViews")?;
        let component = accessor
            .get("componentType")
            .and_then(JsonRef::as_u64)
            .ok_or_else(|| Error::Validation(vec!["accessor componentType is missing".into()]))?;
        let component = ComponentType::from_gltf(component).ok_or_else(|| {
            Error::Validation(vec![format!(
                "unsupported accessor componentType {component}"
            )])
        })?;
        if !crate::attribute_rules::core_component_type(component) {
            return Err(Error::Validation(vec![format!(
                "accessor componentType {component:?} is not permitted by {profile:?}"
            )]));
        }
        if let Some(normalized) = accessor.get("normalized") {
            let valid = match normalized.as_bool() {
                Some(false) => true,
                Some(true) => !matches!(component, ComponentType::F32 | ComponentType::U32),
                None => false,
            };
            if !valid {
                return Err(Error::Validation(vec![format!(
                    "accessor normalized is invalid for {component:?}"
                )]));
            }
        }
        let kind = accessor
            .get("type")
            .and_then(JsonRef::as_str)
            .ok_or_else(|| Error::Validation(vec!["accessor type is missing".into()]))?;
        if !matches!(
            kind,
            "SCALAR" | "VEC2" | "VEC3" | "VEC4" | "MAT2" | "MAT3" | "MAT4"
        ) {
            return Err(Error::Validation(vec![format!(
                "unsupported accessor type {kind:?}"
            )]));
        }
        if accessor.get("count").and_then(JsonRef::as_u64).is_none() {
            return Err(Error::Validation(vec![
                "accessor count is missing or invalid".into(),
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
    if let Some(asset) = root.get("asset") {
        check(asset, "thumbnail", "images")?;
    }
    for file in root
        .get("files")
        .and_then(JsonRef::as_array)
        .unwrap_or_default()
    {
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
    for asset in root
        .get("externalAssets")
        .and_then(JsonRef::as_array)
        .unwrap_or_default()
    {
        if asset.get("file").and_then(JsonRef::as_u64).is_none() {
            return Err(Error::Validation(vec![
                "external asset file is missing or not an index".into(),
            ]));
        }
        check(asset, "file", "files")?;
        let mime = index_value(asset, "file")
            .and_then(|index| root.get("files")?.as_array()?.get(index))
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
            check(primitive, "material", "materials")?;
            if let Some(attributes) = primitive.get("attributes").and_then(JsonRef::as_object) {
                if let Some(name) = crate::attribute_rules::invalid_attribute_semantic(
                    attributes.iter().map(|(name, _)| name),
                    profile,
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
                        validate_position_accessor(root, index)?;
                    }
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
        check(node, "externalAsset", "externalAssets")?;
        if let Some(volume) = node.get("boundingVolume") {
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
            validate_bounding_volume_transform(node_index, volume)?;
        }
        if let Some(children) = node.get("children").and_then(JsonRef::as_array) {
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
        if let Some(nodes) = scene.get("nodes").and_then(JsonRef::as_array) {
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
        check(skin, "skeleton", "nodes")?;
        if let Some(joints) = skin.get("joints").and_then(JsonRef::as_array) {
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
            if let Some(interpolation) = sampler.get("interpolation").and_then(JsonRef::as_str) {
                if !matches!(interpolation, "LINEAR" | "STEP" | "CUBICSPLINE") {
                    return Err(Error::Validation(vec![format!(
                        "animation sampler interpolation {interpolation:?} is invalid"
                    )]));
                }
            }
        }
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
                // `pointer` is the path KHR_animation_pointer defines, and it
                // targets a JSON pointer rather than a node, which is why the
                // node index is absent on such a channel. The extension is
                // ratified, so a file using it is valid whether or not a
                // reader animates it: rejecting the document would lose the
                // geometry over an animation the reader was free to skip.
                let pointed = path == "pointer"
                    && target
                        .get("extensions")
                        .and_then(|extensions| extensions.get(crate::KHR_ANIMATION_POINTER))
                        .is_some();
                if !pointed && !matches!(path, "translation" | "rotation" | "scale" | "weights") {
                    return Err(Error::Validation(vec![format!(
                        "animation channel target path {path:?} is invalid"
                    )]));
                }
            } else {
                return Err(Error::Validation(vec![
                    "animation channel target is missing".into(),
                ]));
            }
        }
    }
    validate_draco_extension(root, &check)?;
    if profile == ValidationProfile::Gltf21Draft {
        validate_shapes(root)?;
        validate_uids(root)?;
    }
    Ok(())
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
fn validate_position_accessor(root: JsonRef<'_>, index: usize) -> Result<()> {
    let accessor = root
        .get("accessors")
        .and_then(JsonRef::as_array)
        .and_then(|accessors| accessors.get(index))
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
                if primitive_attributes
                    .iter()
                    .all(|(name, _)| name != semantic)
                {
                    return Err(Error::Validation(vec![format!(
                        "Draco attribute {semantic:?} is absent from primitive attributes"
                    )]));
                }
            }
            if required {
                for (semantic, _) in attributes {
                    let accessor = primitive_attributes
                        .iter()
                        .find(|(name, _)| *name == semantic)
                        .and_then(|(_, value)| value.as_u64())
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
                .and_then(|mesh| root.get("meshes")?.as_array()?.get(mesh))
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
#[cfg(feature = "strict-validation")]
fn validate_bounding_volume_transform(node: usize, volume: JsonRef<'_>) -> Result<()> {
    for (name, length) in [("rotation", 4), ("scale", 3), ("translation", 3)] {
        let Some(value) = volume.get(name) else {
            continue;
        };
        let components = value
            .as_array()
            .filter(|components| components.len() == length)
            .and_then(|components| {
                components
                    .iter()
                    .map(JsonRef::as_f64)
                    .collect::<Option<Vec<_>>>()
            })
            .ok_or_else(|| {
                Error::Validation(vec![format!(
                    "nodes[{node}].boundingVolume.{name} is not an array of {length} numbers"
                )])
            })?;
        if name == "rotation" && components.iter().any(|value| value.abs() > 1.0) {
            return Err(Error::Validation(vec![format!(
                "nodes[{node}].boundingVolume.rotation is not a unit quaternion"
            )]));
        }
    }
    Ok(())
}

#[cfg(feature = "strict-validation")]
fn validate_uids(root: JsonRef<'_>) -> Result<()> {
    use std::collections::BTreeMap;

    const KINDS: [&str; 16] = [
        "accessors",
        "animations",
        "buffers",
        "bufferViews",
        "cameras",
        "externalAssets",
        "files",
        "images",
        "materials",
        "meshes",
        "nodes",
        "samplers",
        "scenes",
        "shapes",
        "skins",
        "textures",
    ];
    // Every object of every kind, in the order the checks report them.
    let objects = || {
        KINDS.into_iter().flat_map(|kind| {
            root.get(kind)
                .and_then(JsonRef::as_array)
                .unwrap_or_default()
                .iter()
                .enumerate()
                .map(move |(index, value)| ((kind, index), value))
        })
    };
    // A place is kept as kind and index and spelled out only for a refusal:
    // this runs on every read of a draft document, over every object it has,
    // and almost none of them carry a UID.
    let place = |(kind, index): (&str, usize)| format!("{kind}[{index}]");

    let mut uids = BTreeMap::new();
    for (location, value) in objects() {
        if let Some(uid) = value.get("uid") {
            let uid = uid.as_str().ok_or_else(|| {
                Error::Validation(vec![format!("{}.uid is not a string", place(location))])
            })?;
            if let Some(previous) = uids.insert(uid, location) {
                return Err(Error::Validation(vec![format!(
                    "{}.uid duplicates {}.uid",
                    place(location),
                    place(previous)
                )]));
            }
        }
    }
    if uids.is_empty() {
        return Ok(());
    }

    // Several objects may share a name, so every holder is kept: a UID that
    // equals the name of any other object is a conflict, not only of the last.
    // Only names some UID equals can conflict, so only those are collected.
    let mut names: BTreeMap<&str, Vec<(&str, usize)>> = BTreeMap::new();
    for (location, value) in objects() {
        if let Some(name) = value.get("name").and_then(JsonRef::as_str) {
            if uids.contains_key(name) {
                names.entry(name).or_default().push(location);
            }
        }
    }
    for (uid, location) in &uids {
        if let Some(named) = names
            .get(uid)
            .and_then(|holders| holders.iter().find(|holder| *holder != location))
        {
            return Err(Error::Validation(vec![format!(
                "{}.uid conflicts with {}.name",
                place(*location),
                place(*named)
            )]));
        }
    }
    Ok(())
}
