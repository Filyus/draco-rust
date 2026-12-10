//! Extension contracts for the lossless document model.

use std::sync::Arc;

use crate::json::{JsonRef, Value};
#[cfg(feature = "draco-decode")]
use draco_core::Mesh;

#[cfg(feature = "draco-decode")]
use crate::PrimitiveRef;
use crate::{Document, Error, Result};

/// Extension name for the Khronos Draco mesh compression contract.
pub const KHR_DRACO_MESH_COMPRESSION: &str = "KHR_draco_mesh_compression";
pub(crate) const SPLAT_DRACO: &str = "TEST_gaussian_splatting_compression_draco";

#[cfg(feature = "geometry")]
pub(crate) fn splat_draco_extension(primitive: JsonRef<'_>) -> Option<JsonRef<'_>> {
    primitive
        .get("extensions")?
        .get("KHR_gaussian_splatting")?
        .get("extensions")?
        .get(SPLAT_DRACO)
}

/// Extension name for animation channels targeting JSON Pointer properties.
pub const KHR_ANIMATION_POINTER: &str = "KHR_animation_pointer";

/// Extension name for the meshoptimizer buffer view compression contract.
///
/// The import path decodes it eagerly into the fallback buffers, so the rest of
/// the crate never sees a compressed buffer view.
pub const EXT_MESHOPT_COMPRESSION: &str = "EXT_meshopt_compression";

/// The name gltfpack wrote before the extension was ratified under the `EXT_`
/// vendor prefix.
///
/// The extension object, the bitstream and the fallback-buffer convention are
/// identical, so assets carrying the older name decode through exactly the same
/// path. Refusing them means refusing a file over its spelling.
pub const KHR_MESHOPT_COMPRESSION: &str = "KHR_meshopt_compression";

/// Reads a `extensions` object's meshopt entry under either spelling.
pub fn meshopt_extension(extensions: Option<JsonRef<'_>>) -> Option<(&'static str, JsonRef<'_>)> {
    let extensions = extensions?;
    for name in [EXT_MESHOPT_COMPRESSION, KHR_MESHOPT_COMPRESSION] {
        if let Some(value) = extensions.get(name) {
            return Some((name, value));
        }
    }
    None
}

/// The mutable form of [`meshopt_extension`].
pub fn meshopt_extension_mut(extensions: Option<&mut Value>) -> Option<(&'static str, &mut Value)> {
    let extensions = extensions?;
    let name = if extensions.get(EXT_MESHOPT_COMPRESSION).is_some() {
        EXT_MESHOPT_COMPRESSION
    } else if extensions.get(KHR_MESHOPT_COMPRESSION).is_some() {
        KHR_MESHOPT_COMPRESSION
    } else {
        return None;
    };
    extensions.get_mut(name).map(|value| (name, value))
}

/// Extensions whose specifications name no accessor and no buffer view.
///
/// Every entry is an assertion about a published specification, not a guess
/// from the extension's prefix: the JSON these define is factors, colors,
/// names, enum values and indices into `materials`, `textures`, `images`,
/// `nodes` or their own root arrays — never into `accessors` or `bufferViews`. A binary transform
/// therefore cannot invalidate them, and nothing has to be remapped.
///
/// The list matters because the safety check in `Import` is whole-document: an
/// unregistered extension anywhere refuses Draco compression for the entire
/// file. Before this list existed that refused 21 of the 70 corpus assets over
/// extensions that describe how a surface is lit.
pub const BINARY_FREE_EXTENSIONS: &[&str] = &[
    // The layered material model. None of these reach past `materials`.
    "KHR_materials_unlit",
    "KHR_materials_emissive_strength",
    "KHR_materials_ior",
    "KHR_materials_specular",
    "KHR_materials_anisotropy",
    "KHR_materials_transmission",
    "KHR_materials_dispersion",
    "KHR_materials_volume",
    "KHR_materials_iridescence",
    "KHR_materials_sheen",
    "KHR_materials_clearcoat",
    "KHR_materials_diffuse_transmission",
    "KHR_materials_retroreflection",
    // Archived by Khronos, still present in assets, and equally binary-free.
    "KHR_materials_pbrSpecularGlossiness",
    // A boolean each on a node, in the node's own object.
    "KHR_node_visibility",
    "KHR_node_hoverability",
    "KHR_node_selectability",
    // Rides on a texture binding: offset, scale, rotation and a texCoord set.
    "KHR_texture_transform",
    // Name an alternate `images[]` entry; the image itself is an ordinary one.
    "EXT_texture_webp",
    "EXT_texture_avif",
    "KHR_texture_basisu",
    // Scene-level, and both stay in their own index spaces: lights[] and
    // variants[] are root arrays this crate never compacts.
    "KHR_lights_punctual",
    "KHR_materials_variants",
    // Image-based lights: a root `lights[]` of rotations, intensities, inline
    // irradiance coefficients and `specularImages` indices into `images[]`;
    // a scene names one light by index.
    "EXT_lights_image_based",
    // Metadata packets: a root `packets[]` of JSON-LD, and a `packet` index
    // into it on whichever object the packet describes.
    "KHR_xmp_json_ld",
    // Level-of-detail chains: `ids` on a node name other nodes, on a material
    // other materials.
    "MSFT_lod",
    // An alternate DDS `source` on a texture, an `images[]` index like the
    // other texture-source extensions above.
    "MSFT_texture_dds",
    // A permission rather than a payload: it widens the component types an
    // accessor may use, and names none of them.
    "KHR_mesh_quantization",
    // A Cesium vendor extension holding one origin offset, `center: [x, y, z]`.
    "CESIUM_RTC",
    // The one entry that looks like a counter-example and is not. Its
    // `featureIds[].attribute: N` is a *name* — it selects `_FEATURE_ID_N` —
    // and its remaining references are a texture and an index into the root
    // metadata arrays. None of those is an accessor or a buffer view.
    //
    // What it does depend on is the encoder leaving the identifier attributes
    // alone, since a quantized feature ID is a wrong one. Measured on BoxMeta:
    // every vertex record survives compression with its values, its component
    // types and its pairing intact, and the semantics keep their names.
    "EXT_mesh_features",
    // The per-instance counterpart of `EXT_mesh_features` on a node. Its
    // `featureIds[].attribute: N` names `_FEATURE_ID_N` inside
    // `EXT_mesh_gpu_instancing.attributes` (whose accessors
    // `MeshGpuInstancingExtension` already tracks and remaps) and
    // `propertyTable` indexes root `EXT_structural_metadata.propertyTables`.
    // It owns no accessor or buffer-view index itself.
    "EXT_instance_features",
    // Four strings -- `kernel`, `colorSpace`, `projection`, `sortingMethod` --
    // and nothing else. A splat's payload rides in the primitive's own
    // `attributes` under `KHR_gaussian_splatting:ROTATION`, `:SCALE`,
    // `:OPACITY` and `:SH_DEGREE_n_COEF_m`, which the reference walk already
    // follows: it reads every entry of that map by value and never by
    // semantic name.
    //
    // Registering it is what lets an asset that mixes splats with ordinary
    // geometry be compressed at all, since the document-wide transform guard
    // refuses on any unregistered extension anywhere in the file.
    //
    // The splat primitives themselves are POINTS, and compression takes them
    // only when `CompressionOptions::allow_points` asks for it -- the
    // extension's own text covers triangle-shaped connectivity, so a
    // compressed splat sits outside it and is the caller's choice to write.
    //
    // This covers the base extension alone. The compression extensions built
    // on top of it -- which the specification anticipates and which will carry
    // buffer views of their own -- are not named here, so they keep refusing
    // until each one is read.
    "KHR_gaussian_splatting",
];

/// Extension name for per-node GPU instancing.
pub const EXT_MESH_GPU_INSTANCING: &str = "EXT_mesh_gpu_instancing";

/// Extension name for the structural metadata contract.
pub const EXT_STRUCTURAL_METADATA: &str = "EXT_structural_metadata";

/// The three keys a property-table property may use to address a buffer view.
const PROPERTY_TABLE_SLOTS: [&str; 3] = ["values", "arrayOffsets", "stringOffsets"];

/// Every accessor reference `EXT_mesh_gpu_instancing` owns.
///
/// One per instanced node per semantic: `TRANSLATION`, `ROTATION` and `SCALE`
/// each name an accessor of one element per instance. Every semantic is
/// collected rather than those three by name, because an unrecognized one
/// still holds an accessor index, and skipping it would leave a live reference
/// pointing at whatever landed in that slot after compaction.
///
/// This and [`instancing_accessors_mut`] walk the same places and must keep
/// doing so: a reference one of them keeps alive and the other does not
/// rewrite ends up pointing at a slot that moved.
fn instancing_accessors(root: JsonRef<'_>) -> impl Iterator<Item = JsonRef<'_>> {
    root.get("nodes")
        .and_then(JsonRef::as_array)
        .unwrap_or_default()
        .iter()
        .filter_map(|node| {
            node.get("extensions")?
                .get(EXT_MESH_GPU_INSTANCING)?
                .get("attributes")?
                .as_object()
        })
        .flatten()
        .map(|(_, value)| value)
}

/// The mutable form of [`instancing_accessors`].
fn instancing_accessors_mut(root: &mut Value) -> impl Iterator<Item = &mut Value> {
    root.get_mut("nodes")
        .and_then(Value::as_array_mut)
        .map(|nodes| nodes.iter_mut())
        .into_iter()
        .flatten()
        .filter_map(|node| {
            node.get_mut("extensions")?
                .get_mut(EXT_MESH_GPU_INSTANCING)?
                .get_mut("attributes")?
                .as_object_mut()
        })
        .flatten()
        .map(|(_, value)| value)
}

/// Every buffer-view reference `EXT_structural_metadata` owns.
///
/// Property tables hold their columns as raw buffer views rather than as
/// accessors: a column of strings is a byte range plus a range of offsets into
/// it, which no accessor can describe. Those are the only binary references
/// the extension makes — property attributes name vertex attributes by string,
/// and property textures name textures — so they are also the only thing a
/// binary transform can invalidate.
fn property_table_views(root: JsonRef<'_>) -> impl Iterator<Item = JsonRef<'_>> {
    root.get("extensions")
        .and_then(|extensions| extensions.get(EXT_STRUCTURAL_METADATA))
        .and_then(|metadata| metadata.get("propertyTables"))
        .and_then(JsonRef::as_array)
        .unwrap_or_default()
        .iter()
        .filter_map(|table| table.get("properties")?.as_object())
        .flatten()
        .flat_map(|(_, property)| {
            PROPERTY_TABLE_SLOTS
                .iter()
                .filter_map(move |slot| property.get(slot))
        })
}

/// The mutable form of [`property_table_views`].
fn property_table_views_mut(root: &mut Value) -> impl Iterator<Item = &mut Value> {
    root.get_mut("extensions")
        .and_then(|extensions| extensions.get_mut(EXT_STRUCTURAL_METADATA))
        .and_then(|metadata| metadata.get_mut("propertyTables"))
        .and_then(Value::as_array_mut)
        .map(|tables| tables.iter_mut())
        .into_iter()
        .flatten()
        .filter_map(|table| table.get_mut("properties")?.as_object_mut())
        .flatten()
        .flat_map(|(_, property)| {
            property
                .as_object_mut()
                .map(|entries| {
                    entries
                        .iter_mut()
                        .filter(|(key, _)| PROPERTY_TABLE_SLOTS.contains(&key.as_str()))
                        .map(|(_, value)| value)
                })
                .into_iter()
                .flatten()
        })
}

/// Marks one index as still in use, or reports that it never was valid.
fn keep_reference(value: JsonRef<'_>, used: &mut [bool], kind: &str) -> Result<()> {
    let index = value
        .as_u64()
        .and_then(|value| usize::try_from(value).ok())
        .filter(|index| *index < used.len())
        .ok_or_else(|| Error::Extension(format!("{kind} is invalid")))?;
    used[index] = true;
    Ok(())
}

/// Instance transforms, which are accessors like any vertex attribute.
///
/// They differ in that no primitive names them, so compaction sees them as
/// unreferenced and would drop the instances rather than the metadata about
/// them. Keeping them alive and rewriting their indices is the whole handler.
#[derive(Clone, Copy, Debug, Default)]
pub struct MeshGpuInstancingExtension;
impl ExtensionHandler for MeshGpuInstancingExtension {
    fn name(&self) -> &'static str {
        EXT_MESH_GPU_INSTANCING
    }
    fn allows_binary_transform(&self) -> bool {
        true
    }
    fn allows_glb_buffer_consolidation(&self) -> bool {
        true
    }
    fn collect_binary_references(
        &self,
        document: &Document,
        accessors: &mut [bool],
        _buffer_views: &mut [bool],
    ) -> Result<()> {
        for value in instancing_accessors(document.as_json()) {
            keep_reference(value, accessors, "EXT_mesh_gpu_instancing accessor")?;
        }
        Ok(())
    }
    fn remap_binary_references(
        &self,
        document: &mut Document,
        accessors: &[Option<usize>],
        _buffer_views: &[Option<usize>],
    ) -> Result<()> {
        for value in instancing_accessors_mut(document.as_value_mut()) {
            remap_reference(value, accessors, "EXT_mesh_gpu_instancing accessor")?;
        }
        Ok(())
    }
}

/// Property tables, whose columns are buffer views rather than accessors.
#[derive(Clone, Copy, Debug, Default)]
pub struct StructuralMetadataExtension;
impl ExtensionHandler for StructuralMetadataExtension {
    fn name(&self) -> &'static str {
        EXT_STRUCTURAL_METADATA
    }
    fn allows_binary_transform(&self) -> bool {
        true
    }
    fn allows_glb_buffer_consolidation(&self) -> bool {
        true
    }
    fn collect_binary_references(
        &self,
        document: &Document,
        _accessors: &mut [bool],
        buffer_views: &mut [bool],
    ) -> Result<()> {
        for value in property_table_views(document.as_json()) {
            keep_reference(value, buffer_views, "EXT_structural_metadata bufferView")?;
        }
        Ok(())
    }
    fn remap_binary_references(
        &self,
        document: &mut Document,
        _accessors: &[Option<usize>],
        buffer_views: &[Option<usize>],
    ) -> Result<()> {
        for value in property_table_views_mut(document.as_value_mut()) {
            remap_reference(value, buffer_views, "EXT_structural_metadata bufferView")?;
        }
        Ok(())
    }
}

/// An extension that owns no binary references.
///
/// Opting into binary transforms with the trait's own empty
/// [`ExtensionHandler::collect_binary_references`] and
/// [`ExtensionHandler::remap_binary_references`] is exactly the statement
/// "this extension participates and owns nothing": there is nothing to keep
/// alive and nothing to rewrite.
#[derive(Clone, Copy, Debug)]
pub struct BinaryFreeExtension(pub &'static str);
impl ExtensionHandler for BinaryFreeExtension {
    fn name(&self) -> &'static str {
        self.0
    }
    fn allows_binary_transform(&self) -> bool {
        true
    }
    fn allows_glb_buffer_consolidation(&self) -> bool {
        true
    }
}

/// Animation pointers may target any mutable glTF property, including the
/// binary collections Draco-only output compacts. Those targets are checked
/// before a transform; pointers into stable collections need no remapping.
#[derive(Clone, Copy, Debug, Default)]
pub struct AnimationPointerExtension;
impl ExtensionHandler for AnimationPointerExtension {
    fn name(&self) -> &'static str {
        KHR_ANIMATION_POINTER
    }

    fn allows_binary_transform(&self) -> bool {
        true
    }

    fn allows_glb_buffer_consolidation(&self) -> bool {
        true
    }

    fn collect_binary_references(
        &self,
        document: &Document,
        _accessors: &mut [bool],
        _buffer_views: &mut [bool],
    ) -> Result<()> {
        for extension in animation_pointer_extensions(document.as_json()) {
            let pointer = extension
                .get("pointer")
                .and_then(JsonRef::as_str)
                .ok_or_else(|| {
                    Error::Extension(
                        "KHR_animation_pointer pointer is missing or is not a string".into(),
                    )
                })?;
            if pointer.is_empty() {
                return Err(Error::Extension(
                    "KHR_animation_pointer target must point to an asset property; the empty JSON Pointer selects the asset root".into(),
                ));
            }
            if !is_valid_json_pointer(pointer) {
                return Err(Error::Extension(format!(
                    "KHR_animation_pointer target {pointer:?} is not a valid JSON Pointer"
                )));
            }
            if let Some(collection) = binary_collection_targeted_by(pointer) {
                return Err(Error::Extension(format!(
                    "cannot preserve KHR_animation_pointer target {pointer:?} through Draco-only output: /{collection} is compacted"
                )));
            }
        }
        Ok(())
    }
}

fn animation_pointer_extensions(root: JsonRef<'_>) -> Vec<JsonRef<'_>> {
    let mut extensions = Vec::new();
    for animation in root
        .get("animations")
        .and_then(JsonRef::as_array)
        .unwrap_or_default()
    {
        for channel in animation
            .get("channels")
            .and_then(JsonRef::as_array)
            .unwrap_or_default()
        {
            if let Some(extension) = channel
                .get("target")
                .and_then(|target| target.get("extensions"))
                .and_then(|extensions| extensions.get(KHR_ANIMATION_POINTER))
            {
                extensions.push(extension);
            }
        }
    }
    extensions
}

fn is_valid_json_pointer(pointer: &str) -> bool {
    // RFC 6901 permits the empty pointer to identify the whole JSON document.
    if pointer.is_empty() {
        return true;
    }
    let Some(tokens) = pointer.strip_prefix('/') else {
        return false;
    };
    tokens.split('/').all(|token| {
        let mut characters = token.chars();
        while let Some(character) = characters.next() {
            if character == '~' && !matches!(characters.next(), Some('0' | '1')) {
                return false;
            }
        }
        true
    })
}

fn binary_collection_targeted_by(pointer: &str) -> Option<&'static str> {
    let token = pointer.strip_prefix('/')?.split('/').next()?;
    match token {
        "accessors" => Some("accessors"),
        "bufferViews" => Some("bufferViews"),
        // Draco-only compaction consolidates every buffer into buffers[0].
        "buffers" => Some("buffers"),
        _ => None,
    }
}

/// Resolved binary resources indexed by glTF buffer index.
#[derive(Clone, Debug, Default)]
pub struct ResourceStore {
    /// Resolved bytes indexed by glTF `buffers[]` position.
    pub buffers: Vec<Vec<u8>>,
}

/// Narrow validation permissions granted by an extension.
#[derive(Default)]
pub struct ExtensionValidationContext {
    // A set: an exemption is granted once per accessor an extension
    // compresses, and a document may hold any number of them.
    accessors_without_buffer_view: std::collections::HashSet<usize>,
}

impl ExtensionValidationContext {
    /// Allows a registered extension to omit a buffer view for one accessor.
    pub fn allow_accessor_without_buffer_view(&mut self, index: usize) {
        self.accessors_without_buffer_view.insert(index);
    }
    /// Returns whether an accessor has received that narrow exemption.
    pub fn allows_accessor_without_buffer_view(&self, index: usize) -> bool {
        self.accessors_without_buffer_view.contains(&index)
    }
}

/// A registered glTF extension with optional geometry decoding.
pub trait ExtensionHandler: Send + Sync {
    /// Returns the exact glTF extension name handled by this implementation.
    fn name(&self) -> &'static str;
    /// Performs extension-specific strict validation and records narrowly
    /// scoped core-validation exemptions in `context`.
    fn validate(
        &self,
        _document: &Document,
        _context: &mut ExtensionValidationContext,
    ) -> Result<()> {
        Ok(())
    }
    /// Whether a transform may replace accessor and buffer-view binary data
    /// while preserving this extension. Handlers must opt in explicitly after
    /// validating their binary-reference semantics.
    fn allows_binary_transform(&self) -> bool {
        false
    }
    /// Whether GLB export (and buffer compaction) can merge or drop buffers
    /// without rewriting this extension.
    ///
    /// Accessor and buffer-view indices are preserved, while buffer indices and
    /// byte offsets within buffers may change without invoking
    /// [`Self::remap_binary_references`]. Defaults to `false`: opt in only when
    /// the extension does not depend on raw buffer indices or cached byte
    /// offsets derived from `bufferViews`. Extensions attached directly to
    /// buffer objects are checked separately.
    fn allows_glb_buffer_consolidation(&self) -> bool {
        false
    }
    /// Marks every accessor and buffer-view reference owned by this extension.
    ///
    /// A handler that opts into binary transforms must implement this together
    /// with [`Self::remap_binary_references`]. Unknown extension JSON is never
    /// inspected or rewritten by the core document transformer.
    fn collect_binary_references(
        &self,
        _document: &Document,
        _accessors: &mut [bool],
        _buffer_views: &mut [bool],
    ) -> Result<()> {
        Ok(())
    }
    /// Applies the maps produced by binary compaction to references owned by
    /// this extension. This is called only for handlers that explicitly allow
    /// binary transforms.
    fn remap_binary_references(
        &self,
        _document: &mut Document,
        _accessors: &[Option<usize>],
        _buffer_views: &[Option<usize>],
    ) -> Result<()> {
        Ok(())
    }
    /// Decodes geometry for `primitive`, or returns `None` when this handler
    /// does not own that primitive.
    ///
    /// `options` carries the caller's ceilings on what one decode may
    /// produce -- a decode past them fails with `ErrorKind::LimitExceeded`,
    /// which a caller can tell apart from a malformed stream -- and the
    /// threads it may take.
    #[cfg(feature = "draco-decode")]
    fn decode_primitive(
        &self,
        _document: &Document,
        _resources: &ResourceStore,
        _options: &crate::DracoDecodeOptions,
        _primitive: PrimitiveRef<'_>,
    ) -> Option<Result<Mesh>> {
        None
    }
}

#[derive(Clone)]
/// Registry of unique extension handlers used by document validation/transforms.
pub struct ExtensionRegistry {
    handlers: Vec<Arc<dyn ExtensionHandler>>,
}
impl ExtensionRegistry {
    /// Creates the registry containing the built-in Draco handler.
    pub fn new() -> Self {
        Self::default()
    }
    /// Registers one extension handler. Extension names must be unique.
    pub fn register<H: ExtensionHandler + 'static>(&mut self, handler: H) -> Result<()> {
        if self
            .handlers
            .iter()
            .any(|existing| existing.name() == handler.name())
        {
            return Err(Error::Extension(format!(
                "extension handler {} is already registered",
                handler.name()
            )));
        }
        self.handlers.push(Arc::new(handler));
        Ok(())
    }
    /// Returns whether a handler is registered for `name`.
    pub fn contains(&self, name: &str) -> bool {
        self.handlers.iter().any(|handler| handler.name() == name)
    }
    /// Returns whether `name` explicitly supports binary-reference transforms.
    pub fn allows_binary_transform(&self, name: &str) -> bool {
        self.handlers
            .iter()
            .any(|handler| handler.name() == name && handler.allows_binary_transform())
    }
    /// Returns whether a handler registered in this registry for `name`
    /// permits merging `buffers[]` into one GLB chunk while preserving all
    /// accessor and buffer-view indices.
    ///
    /// This queries registered handlers only; GLB export also permits the
    /// built-in binary-free and codec extensions (such as
    /// [`BINARY_FREE_EXTENSIONS`]) even in builds without the `write` feature
    /// where those handlers are not registered by default.
    pub fn allows_glb_buffer_consolidation(&self, name: &str) -> bool {
        self.handlers
            .iter()
            .any(|handler| handler.name() == name && handler.allows_glb_buffer_consolidation())
    }
    /// Validates every registered extension against `document`.
    pub fn validate(&self, document: &Document) -> Result<ExtensionValidationContext> {
        let mut context = ExtensionValidationContext::default();
        for handler in &self.handlers {
            handler.validate(document, &mut context)?;
        }
        Ok(context)
    }
    #[cfg(feature = "write")]
    pub(crate) fn collect_binary_references(
        &self,
        document: &Document,
        accessors: &mut [bool],
        buffer_views: &mut [bool],
    ) -> Result<()> {
        for handler in &self.handlers {
            if handler.allows_binary_transform() {
                handler.collect_binary_references(document, accessors, buffer_views)?;
            }
        }
        Ok(())
    }
    #[cfg(feature = "draco-encode")]
    pub(crate) fn remap_binary_references(
        &self,
        document: &mut Document,
        accessors: &[Option<usize>],
        buffer_views: &[Option<usize>],
    ) -> Result<()> {
        for handler in &self.handlers {
            if handler.allows_binary_transform() {
                handler.remap_binary_references(document, accessors, buffer_views)?;
            }
        }
        Ok(())
    }
    /// Dispatches geometry decoding to the handler that owns `primitive`.
    #[cfg(feature = "draco-decode")]
    pub fn decode_primitive(
        &self,
        document: &Document,
        resources: &ResourceStore,
        options: &crate::DracoDecodeOptions,
        primitive: PrimitiveRef<'_>,
    ) -> Result<Mesh> {
        for handler in &self.handlers {
            if let Some(result) = handler.decode_primitive(document, resources, options, primitive)
            {
                return result;
            }
        }
        Err(Error::Extension(
            "primitive has no registered geometry extension decoder".into(),
        ))
    }
}

/// Default decoder for `KHR_draco_mesh_compression`.
///
/// It opts into binary transforms, and keeps and remaps its buffer view
/// through them, in builds with the `write` feature, which are the builds
/// that can make one. Without it the handler declines them like any other,
/// which keeps the document editing they need out of a reader.
#[derive(Clone, Copy, Debug, Default)]
pub struct DracoExtension;
impl ExtensionHandler for DracoExtension {
    fn name(&self) -> &'static str {
        KHR_DRACO_MESH_COMPRESSION
    }
    fn allows_glb_buffer_consolidation(&self) -> bool {
        true
    }
    #[cfg(feature = "write")]
    fn allows_binary_transform(&self) -> bool {
        true
    }
    #[cfg(feature = "write")]
    fn collect_binary_references(
        &self,
        document: &Document,
        _accessors: &mut [bool],
        buffer_views: &mut [bool],
    ) -> Result<()> {
        collect_draco_views(document, buffer_views, |primitive| {
            primitive.get("extensions")?.get(KHR_DRACO_MESH_COMPRESSION)
        })
    }

    #[cfg(feature = "write")]
    fn remap_binary_references(
        &self,
        document: &mut Document,
        _accessors: &[Option<usize>],
        buffer_views: &[Option<usize>],
    ) -> Result<()> {
        remap_draco_views(document, buffer_views, |primitive| {
            primitive
                .get_mut("extensions")?
                .get_mut(KHR_DRACO_MESH_COMPRESSION)
        })
    }
    fn validate(
        &self,
        document: &Document,
        context: &mut ExtensionValidationContext,
    ) -> Result<()> {
        let accessors = document
            .as_json()
            .get("accessors")
            .and_then(JsonRef::as_array)
            .unwrap_or_default();
        for mesh in document.meshes() {
            for primitive_index in mesh
                .value()
                .get("primitives")
                .and_then(JsonRef::as_array)
                .into_iter()
                .flatten()
                .enumerate()
            {
                let primitive = primitive_index.1;
                let Some(_parsed) = parse_draco_extension(
                    primitive
                        .get("extensions")
                        .and_then(|extensions| extensions.get(KHR_DRACO_MESH_COMPRESSION)),
                )?
                else {
                    continue;
                };
                for accessor in primitive
                    .get("attributes")
                    .and_then(JsonRef::as_object)
                    .into_iter()
                    .flat_map(|attrs| attrs.iter().map(|(_, value)| value))
                    .chain(primitive.get("indices"))
                {
                    if let Some(index) = accessor
                        .as_u64()
                        .and_then(|value| usize::try_from(value).ok())
                    {
                        if accessors.get(index).is_some_and(|value| {
                            value.get("bufferView").is_none() && value.get("sparse").is_none()
                        }) {
                            context.allow_accessor_without_buffer_view(index);
                        }
                    }
                }
            }
        }
        Ok(())
    }
    #[cfg(feature = "draco-decode")]
    fn decode_primitive(
        &self,
        document: &Document,
        resources: &ResourceStore,
        options: &crate::DracoDecodeOptions,
        primitive: PrimitiveRef<'_>,
    ) -> Option<Result<Mesh>> {
        let extension = primitive.extension(self.name())?;
        Some((|| {
            let parsed = parse_draco_extension(Some(extension))?
                .ok_or_else(|| Error::Extension("missing Draco extension".into()))?;
            let payload =
                crate::accessor::buffer_view_bytes(document, resources, parsed.buffer_view)?;
            crate::draco_primitive::decode_payload(payload, options)
        })())
    }
}

#[cfg(feature = "write")]
pub(crate) fn collect_draco_views(
    document: &Document,
    buffer_views: &mut [bool],
    extension: impl for<'a> Fn(JsonRef<'a>) -> Option<JsonRef<'a>>,
) -> Result<()> {
    if buffer_views.is_empty() {
        return Ok(());
    }
    for mesh in document.meshes() {
        for primitive in mesh
            .value()
            .get("primitives")
            .and_then(JsonRef::as_array)
            .unwrap_or_default()
        {
            let Some(extension) = extension(primitive) else {
                continue;
            };
            let index = extension
                .get("bufferView")
                .and_then(JsonRef::as_u64)
                .and_then(|value| usize::try_from(value).ok())
                .filter(|index| *index < buffer_views.len())
                .ok_or_else(|| Error::Extension("Draco bufferView is invalid".into()))?;
            buffer_views[index] = true;
        }
    }
    Ok(())
}
#[cfg(feature = "write")]
pub(crate) fn remap_draco_views(
    document: &mut Document,
    buffer_views: &[Option<usize>],
    extension: impl Fn(&mut Value) -> Option<&mut Value>,
) -> Result<()> {
    if buffer_views.is_empty() {
        return Ok(());
    }
    let Some(meshes) = document
        .as_value_mut()
        .get_mut("meshes")
        .and_then(Value::as_array_mut)
    else {
        return Ok(());
    };
    for mesh in meshes {
        let Some(primitives) = mesh.get_mut("primitives").and_then(Value::as_array_mut) else {
            continue;
        };
        for primitive in primitives {
            let Some(value) = extension(primitive).and_then(|value| value.get_mut("bufferView"))
            else {
                continue;
            };
            remap_reference(value, buffer_views, "Draco bufferView")?;
        }
    }
    Ok(())
}

fn remap_reference(value: &mut Value, map: &[Option<usize>], kind: &str) -> Result<()> {
    let old = value
        .as_u64()
        .and_then(|value| usize::try_from(value).ok())
        .ok_or_else(|| Error::Extension(format!("{kind} is invalid")))?;
    let new = map
        .get(old)
        .and_then(|value| *value)
        .ok_or_else(|| Error::Extension(format!("{kind} was removed")))?;
    *value = Value::from(new);
    Ok(())
}

#[cfg_attr(not(feature = "draco-decode"), allow(dead_code))]
#[derive(Clone, Debug)]
pub(crate) struct DracoContract {
    pub buffer_view: usize,
    pub attributes: Vec<(String, u32)>,
}

pub(crate) fn parse_draco_extension(value: Option<JsonRef<'_>>) -> Result<Option<DracoContract>> {
    let Some(value) = value else {
        return Ok(None);
    };
    let buffer_view = value
        .get("bufferView")
        .and_then(JsonRef::as_u64)
        .and_then(|value| usize::try_from(value).ok())
        .ok_or_else(|| Error::Extension("Draco bufferView is invalid".into()))?;
    let attributes = value
        .get("attributes")
        .and_then(JsonRef::as_object)
        .ok_or_else(|| Error::Extension("Draco attributes is invalid".into()))?
        .iter()
        .map(|(name, value)| {
            value
                .as_u64()
                .and_then(|value| u32::try_from(value).ok())
                .map(|value| (name.to_owned(), value))
                .ok_or_else(|| Error::Extension(format!("Draco attribute {name} is invalid")))
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(Some(DracoContract {
        buffer_view,
        attributes,
    }))
}

impl Default for ExtensionRegistry {
    fn default() -> Self {
        let mut registry = Self {
            handlers: Vec::new(),
        };
        registry
            .register(DracoExtension)
            .expect("built-in extension names are unique");
        #[cfg(feature = "draco-point-cloud-decode")]
        registry
            .register(crate::splat_draco::SplatDracoExtension)
            .expect("built-in extension names are unique");
        // Everything below exists to answer one question — may a binary
        // transform touch this document — which a build that cannot write one
        // never asks. Registering them there would put twenty handlers into a
        // reader whose only use for the registry is decoding Draco geometry,
        // and the WASM reader is measured against a size budget.
        #[cfg(feature = "write")]
        {
            registry
                .register(MeshGpuInstancingExtension)
                .expect("built-in extension names are unique");
            registry
                .register(StructuralMetadataExtension)
                .expect("built-in extension names are unique");
            registry
                .register(AnimationPointerExtension)
                .expect("built-in extension names are unique");
            for name in BINARY_FREE_EXTENSIONS {
                registry
                    .register(BinaryFreeExtension(name))
                    .expect("built-in extension names are unique");
            }
        }
        registry
    }
}
