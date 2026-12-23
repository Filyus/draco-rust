use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::Path;

#[cfg(feature = "write")]
use crate::container::resolve_resource_uri;
use crate::container::{
    parse_gltf_container_with_layout, read_extra_glb_chunks, resolve_glb_layout_buffers,
    GlbChunkOut, GlbExtraChunk,
};
use crate::json::{JsonRef, Patches, Value};

use crate::extensions::{meshopt_extension, EXT_MESHOPT_COMPRESSION, KHR_MESHOPT_COMPRESSION};
#[cfg(feature = "draco-decode")]
use crate::PrimitiveRef;
use crate::{
    meshopt, resolve_gltf_buffers, GltfBufferReference, GltfContainerFormat, MeshoptFilter,
    MeshoptMode, ResourceLimits, ResourceResolver,
};
use crate::{Document, Error, ExtensionRegistry, ResourceStore, Result, ValidationProfile};
#[cfg(feature = "resources")]
use crate::{ExternalAssetIndex, FileIndex};
#[cfg(not(target_arch = "wasm32"))]
use crate::{ExternalFilePolicy, FileResourceResolver};

/// The document, and whether it has passed validation since it last changed.
///
/// Its own type with private fields so that nothing -- in this crate either --
/// reaches the document mutably without dropping the mark. A mark that
/// outlived a change would let a read skip the checks the changed document
/// fails.
mod checked {
    use std::sync::OnceLock;

    use crate::{Document, Result};

    #[derive(Clone)]
    pub(crate) struct CheckedDocument {
        document: Document,
        validated: OnceLock<()>,
    }

    impl CheckedDocument {
        /// `validated` says the document has just passed the checks
        /// [`Self::validate_once`] would run.
        pub(crate) fn new(document: Document, validated: bool) -> Self {
            let mark = OnceLock::new();
            if validated {
                let _ = mark.set(());
            }
            Self {
                document,
                validated: mark,
            }
        }

        pub(crate) fn get(&self) -> &Document {
            &self.document
        }

        /// The document for changing it, which drops the mark.
        pub(crate) fn get_mut(&mut self) -> &mut Document {
            self.validated = OnceLock::new();
            &mut self.document
        }

        /// The tape still describes the same JSON, so dropping the redundant
        /// tree preserves validation without exposing mutable document access.
        #[cfg(feature = "draco-encode")]
        pub(crate) fn discard_cached_tree(&mut self) {
            self.document.discard_cached_tree();
        }

        pub(crate) fn into_inner(self) -> Document {
            self.document
        }

        /// Runs `check` unless the document passed it since it last changed.
        /// A failure is not remembered: the next call checks, and fails,
        /// again.
        #[cfg_attr(
            not(any(feature = "draco-decode", feature = "draco-encode")),
            allow(dead_code)
        )]
        pub(crate) fn validate_once(
            &self,
            check: impl FnOnce(&Document) -> Result<()>,
        ) -> Result<()> {
            if self.validated.get().is_none() {
                check(&self.document)?;
                let _ = self.validated.set(());
            }
            Ok(())
        }
    }
}

/// Lossless glTF document plus its resolved resources.
#[derive(Clone)]
pub struct Import {
    /// Lossless parsed glTF document; see [`Import::document`].
    pub(crate) checked: checked::CheckedDocument,
    /// Resolved buffer resources indexed by document buffer index.
    pub resources: ResourceStore,
    /// Container format from which this import was read.
    pub input_format: GltfContainerFormat,
    /// Chunks of the GLB this import was read from that hold no buffer; see
    /// [`Import::glb_extra_chunks`].
    glb_extra_chunks: Vec<GlbExtraChunk>,
    /// The type and length of every chunk of the GLB this import was read
    /// from, by index, so a buffer that still fills the chunk it names is
    /// written back in a chunk of the same type; see
    /// [`Import::buffer_chunk_kind`].
    glb_chunk_kinds: Vec<(u32, u64)>,
    profile: ValidationProfile,
    pub(crate) extensions: ExtensionRegistry,
    /// Caller's ceilings on what one Draco decode may produce, applied to
    /// every primitive this import decodes -- directly, through
    /// `decompress_in_place`, and in nested assets parsed from this one.
    ///
    /// Gated where the *storage* is: without the decoder nothing reads it.
    /// The parameter that carries it is not gated -- an options struct and a
    /// function signature should not change shape with a feature.
    #[cfg(feature = "draco-decode")]
    pub(crate) draco_decode: crate::DracoDecodeOptions,
    /// The resource quotas this import was read with, which also bound what
    /// its accessors materialize; see [`Import::accessor_source`].
    #[cfg(feature = "geometry")]
    limits: crate::ResourceLimits,
    #[cfg(feature = "resources")]
    provenance: Vec<String>,
    /// Where the URIs this import's document holds lead, for a nested asset;
    /// see [`ResourceScope`].
    #[cfg(feature = "resources")]
    scope: ResourceScope,
}

/// A portable JSON glTF document and the companion resources it references.
///
/// Write `json` to the `.gltf` file and each [`GltfResource`] relative to it.
/// Data URIs remain embedded in `json`; every materialized buffer with a
/// non-data URI is returned exactly once in `resources`.
#[derive(Clone, Debug)]
pub struct GltfOutput {
    /// Serialized JSON document bytes.
    pub json: Vec<u8>,
    /// Companion resources to write relative to the JSON document.
    pub resources: Vec<GltfResource>,
}

/// One companion resource produced by [`Import::to_gltf_output`].
#[derive(Clone, Debug)]
pub struct GltfResource {
    /// Relative URI assigned to the companion resource.
    pub uri: String,
    /// Resource bytes.
    pub bytes: Vec<u8>,
}

/// Default maximum explicit nested-asset depth for [`Import::load_asset`].
pub const DEFAULT_EXTERNAL_ASSET_DEPTH: usize = 32;

/// Where the URIs inside one file lead: to the `files` entries its
/// `aliases` name in the file that referenced it, or else relative to the
/// directory it was read from.
///
/// An alias matches a URI exactly. It applies to the one file that lists it:
/// files nested deeper do not inherit it. It applies to every URI that file
/// holds -- buffers, images and its own `files` -- for as long as the import
/// lives, which is why its targets are kept here rather than borrowed from
/// the referencing import.
#[cfg(feature = "resources")]
#[derive(Clone, Debug, Default)]
struct ResourceScope {
    /// The file's directory as a URI reference from the root document,
    /// ending in `/`; empty for the root and anything beside it.
    base: String,
    /// The first target of each alias the referencing file listed.
    aliases: HashMap<String, AliasTarget>,
}

#[cfg(feature = "resources")]
#[derive(Clone, Debug)]
enum AliasTarget {
    /// A URI as the referencing file resolves it, already placed against its
    /// directory: handed to the caller's resolver, or decoded when `data:`.
    Uri(String),
    /// A file embedded in a buffer view of the referencing file.
    Bytes(std::sync::Arc<[u8]>),
    /// A target with no bytes to give, refused when the alias is used.
    Unusable(String),
}

#[cfg(feature = "resources")]
impl ResourceScope {
    /// Where `uri`, as written in this file, points from the root document's
    /// directory: a relative path is placed against `base`, anything with a
    /// scheme or an absolute path is left alone.
    fn locate<'u>(&self, uri: &'u str) -> std::borrow::Cow<'u, str> {
        if self.base.is_empty() || !is_relative_path_reference(uri) {
            return std::borrow::Cow::Borrowed(uri);
        }
        std::borrow::Cow::Owned(merge_relative_path(&self.base, uri))
    }

    /// The directory of a file read from `located`, for its own URIs.
    fn base_of(located: &str) -> String {
        let path = &located[..located.find(['?', '#']).unwrap_or(located.len())];
        path.rfind('/')
            .map_or_else(String::new, |slash| path[..=slash].to_owned())
    }
}

/// Whether `uri` is a relative-path reference (RFC 3986, section 4.2): no
/// scheme, and not starting with `/`.
#[cfg(feature = "resources")]
fn is_relative_path_reference(uri: &str) -> bool {
    if uri.starts_with('/') {
        return false;
    }
    let first_segment = &uri[..uri.find(['/', '?', '#']).unwrap_or(uri.len())];
    let Some(colon) = first_segment.find(':') else {
        return true;
    };
    let scheme = &first_segment.as_bytes()[..colon];
    !(scheme.first().is_some_and(u8::is_ascii_alphabetic)
        && scheme
            .iter()
            .all(|byte| byte.is_ascii_alphanumeric() || b"+-.".contains(byte)))
}

/// `base` and the relative path `uri` merged, with dot segments removed as
/// RFC 3986 (section 5.2.4) removes them. A `..` with nothing left to remove
/// stays, so a file above the root's directory is still named from there.
#[cfg(feature = "resources")]
fn merge_relative_path(base: &str, uri: &str) -> String {
    let split = uri.find(['?', '#']).unwrap_or(uri.len());
    let (path, suffix) = uri.split_at(split);
    let merged = format!("{base}{path}");
    let parts: Vec<&str> = merged.split('/').collect();
    let mut kept: Vec<&str> = Vec::with_capacity(parts.len());
    for (index, part) in parts.iter().enumerate() {
        let last = index + 1 == parts.len();
        match *part {
            "." => {}
            ".." => {
                if kept.last().is_some_and(|segment| *segment != "..") {
                    kept.pop();
                } else {
                    kept.push("..");
                }
            }
            segment => {
                kept.push(segment);
                continue;
            }
        }
        // A path ending in a dot segment names a directory.
        if last {
            kept.push("");
        }
    }
    let mut located = kept.join("/");
    located.push_str(suffix);
    located
}

/// Resolves the URIs one file holds through its [`ResourceScope`], handing
/// what no alias names to the caller's resolver.
#[cfg(feature = "resources")]
struct ScopedResolver<'a> {
    scope: &'a ResourceScope,
    fallback: Option<&'a dyn ResourceResolver>,
}

#[cfg(feature = "resources")]
impl ResourceResolver for ScopedResolver<'_> {
    fn resolve(&self, uri: &str) -> std::result::Result<Vec<u8>, crate::GltfError> {
        self.resolve_with_limit(uri, None)
    }

    fn resolve_with_limit(
        &self,
        uri: &str,
        max_bytes: Option<usize>,
    ) -> std::result::Result<Vec<u8>, crate::GltfError> {
        match self.scope.aliases.get(uri) {
            Some(AliasTarget::Bytes(bytes)) => {
                crate::container::check_limit(bytes.len(), max_bytes, uri)?;
                Ok(bytes.to_vec())
            }
            Some(AliasTarget::Uri(target)) => {
                crate::resolve_resource_uri(target, self.fallback, max_bytes)
            }
            Some(AliasTarget::Unusable(reason)) => Err(crate::GltfError::InvalidGltf(format!(
                "alias {uri:?} {reason}"
            ))),
            None => {
                let located = self.scope.locate(uri);
                crate::resolve_resource_uri(&located, self.fallback, max_bytes)
            }
        }
    }
}

impl Import {
    /// The lossless parsed glTF document.
    pub fn document(&self) -> &Document {
        self.checked.get()
    }

    /// The document, for changing it.
    ///
    /// The import remembers that its document passed validation, and the
    /// reads that need a valid document -- [`Self::read_primitive`],
    /// [`Self::read_primitives`], the Draco decodes -- skip checking it again
    /// until it changes. Reaching it through here counts as a change: the next
    /// such read validates the document as it is then.
    pub fn document_mut(&mut self) -> &mut Document {
        self.checked.get_mut()
    }

    /// The document, giving up the import.
    pub fn into_document(self) -> Document {
        self.checked.into_inner()
    }

    /// [`Self::validate`] against the import's own registry, run once per
    /// state of the document rather than on every read.
    #[cfg(any(feature = "draco-decode", feature = "draco-encode"))]
    pub(crate) fn validate_once(&self) -> Result<()> {
        self.checked.validate_once(|document| {
            document.validate(self.profile)?;
            self.extensions.validate(document).map(drop)
        })
    }

    /// An accessor source over this import's document and buffers, held to the
    /// resource limits the import was read with.
    #[cfg(feature = "geometry")]
    pub fn accessor_source(&self) -> crate::DocumentAccessorSource<'_> {
        crate::DocumentAccessorSource::new(self.document(), &self.resources)
            .with_limits(self.limits)
    }

    #[cfg(feature = "write")]
    pub(crate) const fn validation_profile(&self) -> ValidationProfile {
        self.profile
    }

    #[cfg(feature = "geometry")]
    pub(crate) fn mesh_quantization(&self) -> bool {
        crate::attribute_rules::mesh_quantization(self.document().as_json())
    }

    #[cfg(feature = "write")]
    pub(crate) fn validate_after_write(&self) -> Result<()> {
        self.document().validate(self.profile)?;
        #[cfg(feature = "draco-decode")]
        self.extensions.validate(self.document())?;
        Ok(())
    }

    /// Validates the document and all registered extension handlers.
    ///
    /// With `strict-validation`, this also checks the complete scene graph.
    ///
    /// An extension named in `extensionsRequired` that no handler claims is
    /// not an error, and the omission is deliberate. glTF puts that refusal on
    /// clients that render the asset; this crate reads geometry out and writes
    /// the rest back from the JSON DOM it parsed, so an extension it has no
    /// handler for rides through untouched and refusing would reject assets it
    /// transcodes correctly. The case where the difference is real -- one where
    /// accessors and buffer views are renumbered under an extension whose
    /// binary references are unknown -- is covered instead by
    /// [`ExtensionRegistry::allows_binary_transform`], which is false for
    /// anything unregistered and makes the transform refuse by name.
    pub fn validate(&self, extensions: &ExtensionRegistry) -> Result<()> {
        self.document().validate(self.profile)?;
        extensions.validate(self.document())?;
        Ok(())
    }

    #[cfg(all(feature = "write", feature = "draco-decode"))]
    pub(crate) fn ensure_transform_safe(&self, primitive: PrimitiveRef<'_>) -> Result<()> {
        let Some(extensions) = primitive
            .value()
            .get("extensions")
            .and_then(JsonRef::as_object)
        else {
            return Ok(());
        };
        for (name, _) in extensions {
            if !self.extensions.allows_binary_transform(name) {
                return Err(Error::Extension(format!(
                    "cannot transform primitive with extension {name:?}: its binary-reference semantics are not registered as transform-safe"
                )));
            }
        }
        Ok(())
    }

    #[cfg(feature = "draco-encode")]
    pub(crate) fn ensure_document_binary_transform_safe(&self) -> Result<()> {
        // Walked with an explicit stack: the document's nesting is the input's,
        // and `json::Value` accepts any depth the input pays for.
        fn visit(root: JsonRef<'_>, registry: &ExtensionRegistry) -> Result<()> {
            let mut stack = vec![root];
            while let Some(value) = stack.pop() {
                if let Some(values) = value.as_array() {
                    stack.extend(values.iter().rev());
                } else if let Some(values) = value.as_object() {
                    let values: Vec<_> = values.iter().collect();
                    for (name, value) in values.into_iter().rev() {
                        if name == "extensions" {
                            let extensions = value.as_object().ok_or_else(|| {
                                Error::Extension("extensions is not an object".into())
                            })?;
                            for (extension, _) in extensions {
                                if !registry.allows_binary_transform(extension) {
                                    return Err(Error::Extension(format!(
                                            "cannot produce Draco-only output with extension {extension:?}: its binary-reference semantics are not registered as transform-safe"
                                        )));
                                }
                            }
                        }
                        stack.push(value);
                    }
                }
            }
            Ok(())
        }
        let document = self.document();
        let root = document.as_json();
        visit(root, &self.extensions)?;

        // Some registered extensions are transform-safe only for particular
        // documents. Collecting references validates those contracts before
        // encoding starts; `compact_draco_only_resources` repeats the walk to
        // build its actual keep sets after adding the Draco payload.
        let mut accessors = vec![
            false;
            root.get("accessors")
                .and_then(JsonRef::as_array)
                .map_or(0, |values| values.len())
        ];
        let mut buffer_views = vec![
            false;
            root.get("bufferViews")
                .and_then(JsonRef::as_array)
                .map_or(0, |values| values.len())
        ];
        self.extensions
            .collect_binary_references(document, &mut accessors, &mut buffer_views)
    }

    /// Iterates primitives carrying the built-in Draco extension.
    #[cfg(feature = "draco-decode")]
    pub fn draco_primitives(&self) -> impl Iterator<Item = PrimitiveRef<'_>> + '_ {
        self.document()
            .meshes()
            .into_iter()
            .flat_map(move |mesh| {
                let count = mesh
                    .value()
                    .get("primitives")
                    .and_then(JsonRef::as_array)
                    .map_or(0, |values| values.len());
                (0..count)
                    .filter_map(move |primitive| self.document().primitive(mesh.index(), primitive))
            })
            .filter(|primitive| {
                primitive
                    .extension(crate::KHR_DRACO_MESH_COMPRESSION)
                    .is_some()
            })
    }

    /// Decodes a primitive through the supplied extension registry.
    #[cfg(feature = "draco-decode")]
    pub fn decode_draco_primitive(&self, primitive: PrimitiveRef<'_>) -> Result<draco_core::Mesh> {
        let (mesh, contract) = self.decode_draco_mesh(primitive)?;
        crate::draco_primitive::validate_decoded_counts(&mesh, &contract)?;
        Ok(mesh)
    }

    /// Decodes `primitive` unchecked, with the contract to check it against.
    #[cfg(feature = "draco-decode")]
    fn decode_draco_mesh(
        &self,
        primitive: PrimitiveRef<'_>,
    ) -> Result<(draco_core::Mesh, crate::DracoPrimitiveContract)> {
        self.decode_draco_mesh_with(primitive, &self.draco_decode, false)
    }

    /// Decodes `primitive` with `options`, validating the document first
    /// unless the caller already has.
    #[cfg(feature = "draco-decode")]
    fn decode_draco_mesh_with(
        &self,
        primitive: PrimitiveRef<'_>,
        options: &crate::DracoDecodeOptions,
        validated: bool,
    ) -> Result<(draco_core::Mesh, crate::DracoPrimitiveContract)> {
        if !validated {
            self.validate_once()?;
        }
        let mesh = self.extensions.decode_primitive(
            self.document(),
            &self.resources,
            options,
            primitive,
        )?;
        Ok((mesh, self.draco_contract(primitive)?))
    }

    /// What the document declares about a Draco primitive's accessors.
    #[cfg(feature = "draco-decode")]
    fn draco_contract(&self, primitive: PrimitiveRef<'_>) -> Result<crate::DracoPrimitiveContract> {
        let mut contract = crate::DracoPrimitiveContract::new()
            .with_limits(self.draco_decode.limits)
            .with_threads(self.draco_decode.threads)
            .with_profile(self.profile)
            .with_mesh_quantization(self.mesh_quantization());
        // The declared mode rides the contract: it is what makes a compressed
        // `POINTS` primitive come back as points rather than failing
        // element-count validation against a mesh's shape, and what leaves
        // the index accessor's count unchecked for anything but triangles.
        let mode = crate::PrimitiveMode::from_gltf(primitive.mode()).ok_or_else(|| {
            Error::Geometry(crate::GeometryError::InvalidPrimitiveMode(primitive.mode()))
        })?;
        contract = contract.with_mode(mode);
        for (semantic, index) in primitive.attribute_indices() {
            let accessor = self.document().accessor(index);
            let count = accessor.and_then(crate::Accessor::count).ok_or_else(|| {
                Error::Validation(vec![format!(
                    "Draco attribute {semantic:?} accessor count is missing"
                )])
            })?;
            // The accessor, not the Draco attribute, defines how the decoded
            // integers are read. KHR_draco_mesh_compression makes the accessor
            // authoritative, and encoders leave the Draco flag unset, so a
            // normalized COLOR_0 would otherwise reach the consumer as raw
            // 0..65535 values.
            let normalized = accessor.is_some_and(crate::Accessor::normalized);
            contract = contract.with_attribute(semantic, count, normalized);
        }
        if primitive.mode() == crate::PrimitiveMode::Triangles.to_gltf() {
            if let Some(index) = primitive.indices() {
                let count = self
                    .document()
                    .accessor(index)
                    .and_then(|accessor| accessor.count())
                    .ok_or_else(|| {
                        Error::Validation(vec!["Draco index accessor count is missing".into()])
                    })?;
                contract = contract.with_indices(count);
            }
        }
        Ok(contract)
    }

    /// Reads one ordinary or Draco-compressed primitive into packed buffers.
    ///
    /// Sparse overlays and byte strides are materialized without changing
    /// component types or normalization flags. Draco is decoded only when the
    /// `draco-decode` feature is enabled.
    #[cfg(feature = "geometry")]
    pub fn read_primitive(
        &self,
        primitive: crate::PrimitiveIndex,
    ) -> Result<crate::PackedGeometry> {
        #[cfg(feature = "draco-decode")]
        return self.read_primitive_with(primitive, &self.draco_decode, false);
        #[cfg(not(feature = "draco-decode"))]
        return self.read_primitive_with(primitive);
    }

    /// Reads several primitives into packed buffers, in the order given.
    ///
    /// The same as calling [`read_primitive`](Self::read_primitive) for each,
    /// geometry and errors included: on a failure this returns the error of the
    /// first primitive in `primitives` that fails. With the `draco-decode`
    /// feature the primitives are read side by side on the threads
    /// [`ImportOptions::draco_decode_threads`](crate::ImportOptions::draco_decode_threads)
    /// allows, each on one thread, and the document is validated once for all
    /// of them rather than once a primitive. A scene of many Draco primitives
    /// is where this pays: each one is a stream of its own, so they decode
    /// without waiting on one another.
    ///
    /// Up to that many primitives are decoded at once, each held to the Draco
    /// ceilings on its own, so the peak is that many decodes in flight. On
    /// WebAssembly every primitive is read on the calling thread.
    #[cfg(feature = "geometry")]
    pub fn read_primitives(
        &self,
        primitives: &[crate::PrimitiveIndex],
    ) -> Result<Vec<crate::PackedGeometry>> {
        #[cfg(feature = "draco-decode")]
        {
            let workers = crate::parallel::resolve_threads(self.draco_decode.threads)
                .min(primitives.len())
                .max(1);
            // Several primitives side by side take one thread each, so the
            // threads asked for are not multiplied by a point cloud's own.
            let options = if workers > 1 {
                self.draco_decode.with_threads(1)
            } else {
                self.draco_decode
            };
            // Validated once here. A document that fails is left to each Draco
            // primitive to validate again, so the error lands where a loop of
            // `read_primitive` calls would have met it.
            let validated = self.validate_once().is_ok();
            crate::parallel::try_map_indexed(primitives.len(), workers, |index| {
                self.read_primitive_with(primitives[index], &options, validated)
            })
        }
        #[cfg(not(feature = "draco-decode"))]
        primitives
            .iter()
            .map(|&primitive| self.read_primitive_with(primitive))
            .collect()
    }

    /// [`read_primitive`](Self::read_primitive) with the Draco options to
    /// decode under, and whether the document has already been validated.
    #[cfg(feature = "geometry")]
    fn read_primitive_with(
        &self,
        primitive: crate::PrimitiveIndex,
        #[cfg(feature = "draco-decode")] draco: &crate::DracoDecodeOptions,
        #[cfg(feature = "draco-decode")] validated: bool,
    ) -> Result<crate::PackedGeometry> {
        let reference = self
            .document()
            .primitive(primitive.mesh, primitive.primitive)
            .ok_or_else(|| Error::Extension("primitive out of range".into()))?;
        let mode = crate::PrimitiveMode::from_gltf(reference.mode()).ok_or_else(|| {
            Error::Geometry(crate::GeometryError::InvalidPrimitiveMode(reference.mode()))
        })?;
        if crate::extensions::splat_draco_extension(reference.value()).is_some() {
            #[cfg(feature = "draco-point-cloud-decode")]
            {
                let parsed = crate::splat_draco::contract(self.document(), reference)?;
                let extension = crate::DracoPrimitiveExtension::from_contract(parsed);
                let (decoded, contract) =
                    self.decode_draco_mesh_with(reference, draco, validated)?;
                let mut geometry = extension.pack(&decoded, &contract, Vec::new())?;
                crate::splat_draco::validate_decoded(self.document(), reference, &mut geometry)?;
                return Ok(geometry);
            }
            #[cfg(not(feature = "draco-point-cloud-decode"))]
            return Err(Error::Extension(
                "Draco splats require point-cloud decoding".into(),
            ));
        }
        if reference
            .extension(crate::KHR_DRACO_MESH_COMPRESSION)
            .is_some()
        {
            #[cfg(feature = "draco-decode")]
            {
                let extension = crate::extensions::parse_draco_extension(
                    reference.extension(crate::KHR_DRACO_MESH_COMPRESSION),
                )?
                .map(crate::DracoPrimitiveExtension::from_contract)
                .ok_or_else(|| Error::Extension("missing Draco extension".into()))?;
                let (decoded, contract) =
                    self.decode_draco_mesh_with(reference, draco, validated)?;
                // The spec: attributes the extension does not list "must be
                // processed as usual". Their count must match the stream.
                let source = self.accessor_source();
                let mut attributes = Vec::new();
                for (semantic, index) in reference.attribute_indices() {
                    if extension.unique_id(semantic).is_none() {
                        attributes.push(read_packed_attribute(&source, semantic, index)?);
                    }
                }
                return extension.pack(&decoded, &contract, attributes);
            }
            #[cfg(not(feature = "draco-decode"))]
            return Err(Error::Extension(
                "Draco primitive reading requires feature draco-decode".into(),
            ));
        }

        let source = self.accessor_source();
        let attributes = reference
            .attribute_indices()
            .map(|(semantic, index)| read_packed_attribute(&source, semantic, index))
            .collect::<Result<Vec<_>>>()?;
        let indices = reference
            .indices()
            .map(|index| {
                let data = source.read_geometry_accessor(index.0)?;
                let component_type = crate::ComponentType::from_gltf(data.component_type as u64)
                    .ok_or_else(|| {
                        Error::Extension(format!(
                            "unsupported index componentType {}",
                            data.component_type
                        ))
                    })?;
                crate::PackedIndices::new(data.count, component_type, data.bytes)
                    .map(|indices| indices.with_source_accessor(index.0))
                    .map_err(Error::Geometry)
            })
            .transpose()?;
        let geometry = crate::PackedGeometry::new(mode, attributes, indices)?;
        geometry.validate_with_quantization(self.profile, self.mesh_quantization())?;
        Ok(geometry)
    }

    /// Decodes an ordinary (non-Draco) triangle or point primitive through the
    /// same packed geometry contract used by readers and writers.
    #[cfg(feature = "draco-encode")]
    pub(crate) fn decode_geometry_primitive(
        &self,
        primitive: PrimitiveRef<'_>,
    ) -> Result<(draco_core::Mesh, Vec<(String, u32)>)> {
        if crate::extensions::splat_draco_extension(primitive.value()).is_some()
            || primitive
                .extension(crate::KHR_DRACO_MESH_COMPRESSION)
                .is_some()
        {
            return Err(Error::Extension("primitive uses Draco compression".into()));
        }
        let value = primitive.value();
        let attributes = value
            .get("attributes")
            .and_then(JsonRef::as_object)
            .ok_or_else(|| Error::Extension("primitive attributes are invalid".into()))?
            .iter()
            .map(|(semantic, value)| {
                value
                    .as_u64()
                    .and_then(|value| usize::try_from(value).ok())
                    .map(|index| (semantic.to_owned(), index))
                    .ok_or_else(|| Error::Extension(format!("attribute {semantic} is invalid")))
            })
            .collect::<Result<Vec<_>>>()?;
        let indices = value
            .get("indices")
            .and_then(JsonRef::as_u64)
            .and_then(|value| usize::try_from(value).ok());
        let mode = primitive.mode();
        let source = self.accessor_source();
        Ok(crate::decode_geometry(&source, mode, &attributes, indices)?)
    }

    /// Serializes this import into the requested container format.
    ///
    /// [`crate::OutputFormat::GltfJson`] is valid only when every materialized
    /// buffer already has an embedded or external URI. For transformed scenes
    /// that need newly generated companion buffers, use
    /// [`Import::to_gltf_output`] instead.
    ///
    /// GLB output embeds every resolved buffer. A glTF 2.1 document written as
    /// [`crate::OutputFormat::GlbV3`] gives each buffer a BIN chunk of its own
    /// and keeps every buffer index. Otherwise the buffers are merged into the
    /// one BIN chunk, which refuses when an extension may depend on the
    /// original buffer layout; see [`Import::to_bytes_with_options`].
    ///
    /// ```
    /// # use draco_gltf::{import_slice, OutputFormat};
    /// # let input = br#"{"asset":{"version":"2.0"},"buffers":[],"meshes":[]}"#;
    /// let scene = import_slice(input, None)?;
    /// let glb = scene.to_bytes(OutputFormat::GlbV2)?;
    /// assert_eq!(&glb[0..4], b"glTF");
    /// # Ok::<(), draco_gltf::Error>(())
    /// ```
    pub fn to_bytes(&self, output: crate::OutputFormat) -> Result<Vec<u8>> {
        self.to_bytes_with_options(output, &crate::ExportOptions::default())
            .map(|export| export.bytes)
    }

    /// Serializes like [`Import::to_bytes`] under `options`, and reports what
    /// the output carried without this crate vouching for it.
    ///
    /// Merging several buffers into one GLB BIN chunk changes buffer indices
    /// and offsets. By default an extension this crate does not know refuses
    /// that merge, since it could hold a raw buffer index. With
    /// [`crate::ExportOptions::allow_unverified_extensions`] the merge goes
    /// ahead and names such extensions in
    /// [`crate::ExportOutput::unverified_extensions`]. An extension on a buffer
    /// object, or an animation pointer into `/buffers`, still refuses: the
    /// merge would certainly lose what it says.
    ///
    /// ```
    /// # use draco_gltf::{import_slice, ExportOptions, OutputFormat};
    /// let input = br#"{"asset":{"version":"2.0"},
    ///     "extensionsUsed":["VENDOR_tag"],"extensions":{"VENDOR_tag":{}},
    ///     "buffers":[
    ///         {"byteLength":1,"uri":"data:application/octet-stream;base64,AQ=="},
    ///         {"byteLength":1,"uri":"data:application/octet-stream;base64,Ag=="}]}"#;
    /// let scene = import_slice(input, None)?;
    /// assert!(scene.to_bytes(OutputFormat::GlbV2).is_err());
    ///
    /// let mut options = ExportOptions::default();
    /// options.allow_unverified_extensions = true;
    /// let export = scene.to_bytes_with_options(OutputFormat::GlbV2, &options)?;
    /// assert_eq!(export.unverified_extensions, ["VENDOR_tag"]);
    /// # Ok::<(), draco_gltf::Error>(())
    /// ```
    pub fn to_bytes_with_options(
        &self,
        output: crate::OutputFormat,
        options: &crate::ExportOptions,
    ) -> Result<crate::ExportOutput> {
        let format = match output {
            crate::OutputFormat::GltfJson => crate::GltfContainerFormat::Gltf,
            crate::OutputFormat::SameAsInput => self.input_format,
            crate::OutputFormat::GlbV2 => crate::GltfContainerFormat::GlbV2,
            crate::OutputFormat::GlbV3 => crate::GltfContainerFormat::GlbV3,
        };
        if format.is_glb() {
            return self.glb_bytes(format, options);
        }
        self.ensure_no_glb_extra_chunks()?;
        if self.document().buffers().into_iter().any(|buffer| {
            buffer
                .value()
                .get("uri")
                .and_then(JsonRef::as_str)
                .is_none()
                && self
                    .resources
                    .buffers
                    .get(buffer.index().0)
                    .is_some_and(|bytes| !bytes.is_empty())
        }) {
            return Err(Error::Extension(
                "GltfJson cannot carry materialized companion buffers; use to_gltf_output()".into(),
            ));
        }
        Ok(crate::ExportOutput {
            bytes: self.document().to_json_bytes()?,
            unverified_extensions: Vec::new(),
            moved_glb_chunks: Vec::new(),
        })
    }

    /// Serializes a self-contained `.gltf` output bundle.
    ///
    /// Unlike [`Import::to_bytes`] with [`crate::OutputFormat::GltfJson`],
    /// this method returns companion buffer payloads as well. Buffers without
    /// a URI (for example a Draco payload appended during compression) receive
    /// a deterministic companion URI in the returned JSON, using
    /// `buffer-{index}.bin` when that name is available.
    ///
    /// ```
    /// # use draco_gltf::import_slice;
    /// # let input = br#"{"asset":{"version":"2.0"},"buffers":[],"meshes":[]}"#;
    /// let scene = import_slice(input, None)?;
    /// let output = scene.to_gltf_output()?;
    /// assert!(!output.json.is_empty());
    /// assert!(output.resources.is_empty());
    /// # Ok::<(), draco_gltf::Error>(())
    /// ```
    pub fn to_gltf_output(&self) -> Result<GltfOutput> {
        self.ensure_no_glb_extra_chunks()?;
        let declared = self.document().buffers().len();
        if declared != self.resources.buffers.len() {
            return Err(Error::ResourceLimit(format!(
                "document declares {declared} buffers but resource store has {}",
                self.resources.buffers.len()
            )));
        }
        let root = self.document().as_json();
        // Every file the document names, wherever it names it: an
        // extension's or a nested object's `uri` is as much a file beside
        // the output as a buffer's, and a generated name must miss them all.
        let mut used_uris = HashSet::new();
        for uri in every_uri_member(root) {
            if !uri.starts_with("data:") {
                used_uris.insert(companion_file_key(uri));
            }
            if let Some(name) = reserved_root_companion_name(uri) {
                used_uris.insert(name);
            }
        }
        // A meshopt fallback buffer the reader decodes into is written as it
        // is, with no file: its bytes are the decoder's to produce.
        let derived = untagged_meshopt_placeholders(root);
        let mut document = self.document().clone();
        let mut resources: Vec<GltfResource> = Vec::new();
        // The resource each written file went to, by the file a URI names
        // whatever its spelling (`a.bin`, `A.bin`, `./a.bin`, `a%2Ebin`): two
        // buffers naming one file must not become two files of one name, the
        // second written over the first.
        let mut written: HashMap<String, usize> = HashMap::new();
        // A document with no `buffers` has none to write.
        let buffers = match document.as_value_mut().get_mut("buffers") {
            None => &mut [][..],
            Some(buffers) => buffers
                .as_array_mut()
                .ok_or_else(|| Error::Validation(vec!["buffers is not an array".into()]))?
                .as_mut_slice(),
        };
        for (index, (buffer, bytes)) in buffers.iter_mut().zip(&self.resources.buffers).enumerate()
        {
            if derived.get(index).copied().unwrap_or(false) {
                if let Some(entries) = buffer.as_object_mut() {
                    entries.retain(|(key, _)| key != "chunk");
                }
                continue;
            }
            let uri = buffer.get("uri").and_then(Value::as_str).map(str::to_owned);
            // A buffer reads a prefix of its file, so one file serves two
            // buffers when the bytes of one begin the other's; it then holds
            // the longer. Bytes that differ get a file of their own.
            let shared = uri.as_ref().and_then(|uri| {
                let slot = *written.get(&companion_file_key(uri))?;
                let kept = &mut resources[slot];
                if kept.bytes.starts_with(bytes) {
                    Some(Some(kept.uri.clone()))
                } else if bytes.starts_with(&kept.bytes) {
                    kept.bytes.clone_from(bytes);
                    Some(Some(kept.uri.clone()))
                } else {
                    Some(None)
                }
            });
            let uri = match (uri, shared) {
                (Some(uri), _) if uri.starts_with("data:") => continue,
                (Some(_), Some(Some(kept))) => {
                    // One spelling for one file, the one it is written under.
                    buffer["uri"] = Value::from(kept.as_str());
                    continue;
                }
                (Some(uri), None) => uri,
                (Some(_), Some(None)) | (None, _) => {
                    let mut uri = format!("buffer-{index}.bin");
                    let mut suffix = 1;
                    while used_uris.contains(&companion_file_key(&uri)) {
                        uri = format!("buffer-{index}-{suffix}.bin");
                        suffix += 1;
                    }
                    buffer["uri"] = Value::from(uri.as_str());
                    // The bytes leave the GLB chunk for a companion file.
                    if let Some(entries) = buffer.as_object_mut() {
                        entries.retain(|(key, _)| key != "chunk");
                    }
                    used_uris.insert(companion_file_key(&uri));
                    uri
                }
            };
            written.insert(companion_file_key(&uri), resources.len());
            resources.push(GltfResource {
                uri,
                bytes: bytes.clone(),
            });
        }
        document.check_unique_ids_resolve(".gltf output")?;
        Ok(GltfOutput {
            json: document.to_json_bytes()?,
            resources,
        })
    }

    /// Chunks of the GLB this import was read from that hold no buffer: chunks
    /// of a type this crate does not know, which the GLB specification sets
    /// aside for extensions, and in version 3 BIN chunks no buffer names and
    /// JSON chunks after the document's own.
    ///
    /// GLB output writes them back. Version 3 keeps each at its index and
    /// places the BIN chunks around them; version 2 writes them after the BIN
    /// chunk in their old order, and refuses a second BIN chunk, a version 3
    /// encoding or a length it would pad. `.gltf` output has nowhere to put them and refuses while any
    /// remain; [`Import::retain_glb_extra_chunks`] drops them first.
    pub fn glb_extra_chunks(&self) -> &[GlbExtraChunk] {
        &self.glb_extra_chunks
    }

    /// Keeps the [extra GLB chunks](Import::glb_extra_chunks) `keep` accepts
    /// and returns the rest, for output that cannot carry them or a caller
    /// that does not want them. `retain_glb_extra_chunks(|_| false)` drops
    /// all of them; [`GlbExtraChunk::fits_glb_v2`] picks those GLB v2 holds.
    pub fn retain_glb_extra_chunks(
        &mut self,
        mut keep: impl FnMut(&GlbExtraChunk) -> bool,
    ) -> Vec<GlbExtraChunk> {
        let (kept, dropped) = std::mem::take(&mut self.glb_extra_chunks)
            .into_iter()
            .partition(|chunk| keep(chunk));
        self.glb_extra_chunks = kept;
        dropped
    }

    /// The index of the document's JSON chunk in the GLB this import was read
    /// from: the first JSON chunk, which version 3 lets other chunks precede.
    fn source_json_chunk(&self) -> usize {
        self.glb_chunk_kinds
            .iter()
            .position(|&(kind, _)| kind == crate::container::GLB_CHUNK_JSON)
            .unwrap_or(0)
    }

    /// Where version 3 output puts the document's JSON chunk: right after the
    /// last extra chunk kept from before it in the source, and first when
    /// none is. Binary chunks are recommended after the JSON chunk, so it
    /// moves up rather than leave empty fillers in front of it.
    fn output_json_chunk(&self) -> usize {
        let source = self.source_json_chunk();
        self.glb_extra_chunks
            .iter()
            .map(|chunk| chunk.index)
            .filter(|&index| index < source)
            .max()
            .map_or(0, |index| index + 1)
    }

    /// The chunk type `buffer`, holding `bytes`, is written back in: that of
    /// the source chunk it still names, since glTF 2.1 lets a buffer name a
    /// chunk of any type, and BIN otherwise.
    ///
    /// The chunk is written with the buffer's bytes alone, so the type is kept
    /// only while those are as long as the source chunk: a buffer may hold
    /// just a prefix, and a prefix of a JSON chunk is no JSON. The document's
    /// own JSON chunk is rewritten, so a buffer that named it gets BIN.
    fn buffer_chunk_kind(&self, buffer: JsonRef<'_>, bytes: &[u8]) -> u32 {
        let main_json = self.source_json_chunk();
        buffer
            .get("chunk")
            .and_then(JsonRef::as_u64)
            .and_then(|chunk| usize::try_from(chunk).ok())
            .filter(|&chunk| chunk != main_json)
            .and_then(|chunk| self.glb_chunk_kinds.get(chunk).copied())
            .filter(|&(_, length)| length == bytes.len() as u64)
            .map_or(crate::container::GLB_CHUNK_BIN, |(kind, _)| kind)
    }

    fn ensure_no_glb_extra_chunks(&self) -> Result<()> {
        if self.glb_extra_chunks.is_empty() {
            return Ok(());
        }
        let indices: Vec<String> = self
            .glb_extra_chunks
            .iter()
            .map(|chunk| chunk.index.to_string())
            .collect();
        Err(Error::Extension(format!(
            "the source GLB has chunks that hold no buffer ({}), which .gltf output cannot \
             carry; write a GLB, or drop them with Import::retain_glb_extra_chunks",
            indices.join(", ")
        )))
    }

    /// Writes a GLB container holding every resolved buffer and every extra
    /// chunk of the source GLB.
    ///
    /// A glTF 2.1 document bound for version 3 keeps its buffers apart, one
    /// BIN chunk each, so no index moves and nothing needs checking. Any other
    /// GLB with more than one buffer goes through the merge below.
    fn glb_bytes(
        &self,
        format: GltfContainerFormat,
        options: &crate::ExportOptions,
    ) -> Result<crate::ExportOutput> {
        let declared = self.document().buffers().len();
        if declared != self.resources.buffers.len() {
            return Err(Error::ResourceLimit(format!(
                "document declares {declared} buffers but resource store has {}",
                self.resources.buffers.len()
            )));
        }
        let version_2_1 = crate::document::version_at_least_2_1(self.document().as_json());
        let glb_2_1 = format == GltfContainerFormat::GlbV3 && version_2_1;
        let extras = &self.glb_extra_chunks;
        if glb_2_1 && declared > 1 {
            // Buffer 0 without a chunk would read chunk 1, so it keeps one.
            let mut derived = self.meshopt_derived_buffers(declared);
            if let Some(first) = derived.first_mut() {
                *first = false;
            }
            let derived = |index: usize| derived.get(index).copied().unwrap_or(false);
            let preferred: Vec<Option<usize>> = self
                .document()
                .buffers()
                .into_iter()
                .map(|buffer| {
                    buffer
                        .value()
                        .get("chunk")
                        .and_then(JsonRef::as_u64)
                        .and_then(|chunk| usize::try_from(chunk).ok())
                })
                .collect();
            let stored: Vec<Option<usize>> = preferred
                .iter()
                .enumerate()
                .filter(|(index, _)| !derived(*index))
                .map(|(_, preferred)| *preferred)
                .collect();
            let placement = place_v3_bin_chunks(extras, &stored, self.output_json_chunk())?;
            let mut placed = placement.bins.iter().copied();
            let chunks: Vec<Option<usize>> = (0..declared)
                .map(|index| if derived(index) { None } else { placed.next() })
                .collect();
            let json = chunked_glb_json(self.document(), &self.resources.buffers, &chunks)?;
            check_unique_ids_survive(self.document(), &json)?;
            let bins: Vec<GlbChunkOut<'_>> = self
                .document()
                .buffers()
                .into_iter()
                .zip(&self.resources.buffers)
                .enumerate()
                .filter(|(index, _)| !derived(*index))
                .map(|(_, (buffer, bytes))| {
                    GlbChunkOut::buffer(self.buffer_chunk_kind(buffer.value(), bytes), bytes)
                })
                .collect();
            let chunks = placement.chunks(&json, extras, &bins);
            return Ok(crate::ExportOutput {
                bytes: crate::container::build_glb(&chunks, format)?,
                unverified_extensions: Vec::new(),
                moved_glb_chunks: Vec::new(),
            });
        }
        let unverified_extensions = if declared > 1 {
            check_glb_buffer_merge(
                self.document().as_json(),
                &self.extensions,
                options.allow_unverified_extensions,
            )?
        } else {
            Vec::new()
        };
        let derived = self.meshopt_derived_buffers(declared);
        let (offsets, bin) = self.consolidated_glb_bin(&derived)?;
        // A declared buffer needs its chunk even when it is empty: buffer 0
        // without one is read from chunk 1 and fails to load where it is
        // missing.
        let bins: &[&[u8]] = if declared == 0 { &[] } else { &[&bin] };
        if format == GltfContainerFormat::GlbV3 {
            // A glTF 2.0 document has no `chunk` property, so its one buffer
            // is found at chunk 1 or not at all; glTF 2.1 names the chunk.
            let preferred = if glb_2_1 {
                self.document()
                    .buffers()
                    .into_iter()
                    .next()
                    .and_then(|buffer| buffer.value().get("chunk").and_then(JsonRef::as_u64))
                    .and_then(|chunk| usize::try_from(chunk).ok())
                    .or(Some(1))
            } else {
                Some(1)
            };
            // A glTF 2.0 document reads its buffer from chunk 1 only when its
            // JSON is chunk 0. An extra chunk of the source in either place
            // moves behind them, as version 2 output moves it, keeping the
            // order of the extra chunks; the output says where each went.
            if !glb_2_1 && extras.iter().any(|extra| extra.index < 1 + bins.len()) {
                let json =
                    consolidated_glb_json(self.document(), &offsets, &derived, bin.len(), None)?;
                check_unique_ids_survive(self.document(), &json)?;
                let first = 1 + bins.len();
                let chunks: Vec<GlbChunkOut<'_>> = std::iter::once(GlbChunkOut::json(&json))
                    .chain(bins.iter().map(|bin| GlbChunkOut::bin(bin)))
                    .chain(extras.iter().map(GlbChunkOut::extra))
                    .collect();
                let moved_glb_chunks = extras
                    .iter()
                    .enumerate()
                    .map(|(position, extra)| (extra.index, first + position))
                    .filter(|(from, to)| from != to)
                    .collect();
                return Ok(crate::ExportOutput {
                    bytes: crate::container::build_glb(&chunks, format)?,
                    unverified_extensions,
                    moved_glb_chunks,
                });
            }
            let json_chunk = if glb_2_1 { self.output_json_chunk() } else { 0 };
            let placement = place_v3_bin_chunks(extras, &vec![preferred; bins.len()], json_chunk)?;
            let chunk = placement.bins.first().copied();
            let json = consolidated_glb_json(
                self.document(),
                &offsets,
                &derived,
                bin.len(),
                chunk.filter(|_| glb_2_1),
            )?;
            check_unique_ids_survive(self.document(), &json)?;
            // A 2.1 document's one buffer is all of the merged chunk, so it
            // keeps the type of the chunk it named.
            let kind = match self.document().buffers().into_iter().next() {
                Some(buffer) if glb_2_1 => self.buffer_chunk_kind(buffer.value(), &bin),
                _ => crate::container::GLB_CHUNK_BIN,
            };
            let bins: Vec<GlbChunkOut<'_>> = bins
                .iter()
                .map(|bin| GlbChunkOut::buffer(kind, bin))
                .collect();
            let chunks = placement.chunks(&json, extras, &bins);
            return Ok(crate::ExportOutput {
                bytes: crate::container::build_glb(&chunks, format)?,
                unverified_extensions,
                moved_glb_chunks: Vec::new(),
            });
        }
        // Version 2 has one BIN chunk and no chunk index in the JSON;
        // chunks of other types follow the first two in their old order. With
        // no buffer to fill it, the BIN chunk may be a lone extra one -- a
        // version 2 source can carry a BIN chunk no buffer reads -- which then
        // goes first, where version 2 keeps its BIN chunk.
        let lone_bin = bins.is_empty()
            && extras
                .iter()
                .filter(|extra| extra.kind == crate::container::GLB_CHUNK_BIN)
                .count()
                == 1;
        let fits = |extra: &GlbExtraChunk| {
            extra.fits_glb_v2()
                || lone_bin
                    && extra.kind == crate::container::GLB_CHUNK_BIN
                    && extra.encoding == 0
                    && extra.data.len().is_multiple_of(4)
        };
        let mut extras: Vec<&GlbExtraChunk> = extras.iter().collect();
        extras.sort_by_key(|extra| extra.kind != crate::container::GLB_CHUNK_BIN);
        if let Some(extra) = extras.iter().find(|extra| !fits(extra)) {
            return Err(Error::Extension(format!(
                "GLB v2 cannot hold chunk {} of the source GLB: it is a second BIN or \
                 JSON chunk, has a version 3 encoding, or is not a multiple of four bytes \
                 long; drop it with retain_glb_extra_chunks",
                extra.index
            )));
        }
        // The merged chunk keeps the type of the chunks the buffers named,
        // where they agree; version 2 has room for no second buffer chunk to
        // keep a second type in.
        let kind = if version_2_1 {
            let mut kinds = self
                .document()
                .buffers()
                .into_iter()
                .zip(&self.resources.buffers)
                .map(|(buffer, bytes)| self.buffer_chunk_kind(buffer.value(), bytes));
            let first = kinds.next().unwrap_or(crate::container::GLB_CHUNK_BIN);
            if kinds.any(|kind| kind != first) {
                return Err(Error::Extension(
                    "the buffers name GLB chunks of different types, which GLB v2 cannot keep \
                     apart; write GLB v3"
                        .into(),
                ));
            }
            first
        } else {
            crate::container::GLB_CHUNK_BIN
        };
        // glTF 2.1 buffers should name their chunk, even the one GLB v2 holds.
        let json = consolidated_glb_json(
            self.document(),
            &offsets,
            &derived,
            bin.len(),
            (version_2_1 && !bins.is_empty()).then_some(1),
        )?;
        check_unique_ids_survive(self.document(), &json)?;
        let chunks: Vec<GlbChunkOut<'_>> = bins
            .iter()
            .map(|bin| GlbChunkOut::buffer(kind, bin))
            .chain(extras.iter().map(|extra| GlbChunkOut::extra(extra)))
            .collect();
        let first = bins.len() + 1;
        let moved_glb_chunks = extras
            .iter()
            .enumerate()
            .map(|(position, extra)| (extra.index, first + position))
            .filter(|(from, to)| from != to)
            .collect();
        Ok(crate::ExportOutput {
            bytes: crate::container::build_glb_chunks(&json, &chunks, format)?,
            unverified_extensions,
            moved_glb_chunks,
        })
    }

    /// The buffers a merge leaves out of the BIN chunk: meshopt fallback
    /// buffers a reader fills by decoding, whose bytes nothing reads. Only a
    /// merge of more than one buffer leaves any out, and none while a unique
    /// ID names a buffer, which a new buffer index would leave naming
    /// another.
    fn meshopt_derived_buffers(&self, declared: usize) -> Vec<bool> {
        let root = self.document().as_json();
        let ids_name_buffers = self
            .document()
            .unique_ids()
            .any(|(_, pointer)| pointer.starts_with("/buffers"));
        if declared < 2 || ids_name_buffers {
            return Vec::new();
        }
        untagged_meshopt_placeholders(root)
    }

    /// Concatenates the resolved buffers and says where each one starts: on
    /// eight bytes, the widest alignment glTF 2.1 asks of a component, so
    /// every view keeps the alignment it had in its own buffer -- also one
    /// only an extension reads, whose components the document does not name.
    ///
    /// A buffer `derived` marks is left out, its offset zero: it keeps a
    /// buffer of its own, which holds no bytes.
    fn consolidated_glb_bin(&self, derived: &[bool]) -> Result<(Vec<usize>, Vec<u8>)> {
        let align = 8;
        let mut offsets = Vec::with_capacity(self.resources.buffers.len());
        let mut bin = Vec::new();
        for (index, resource) in self.resources.buffers.iter().enumerate() {
            if derived.get(index).copied().unwrap_or(false) {
                offsets.push(0);
                continue;
            }
            while !bin.len().is_multiple_of(align) {
                bin.push(0);
            }
            offsets.push(bin.len());
            bin.try_reserve(resource.len())
                .map_err(|_| Error::ResourceLimit("GLB consolidation allocation failed".into()))?;
            bin.extend_from_slice(resource);
        }
        Ok((offsets, bin))
    }

    /// Materializes Draco primitives as ordinary mesh or point geometry.
    #[cfg(all(feature = "write", feature = "draco-decode"))]
    pub fn decompress_in_place(&mut self) -> Result<()> {
        let mut candidate = self.clone();
        self.decompress_into(&mut candidate)?;
        *self = candidate;
        Ok(())
    }

    /// Decodes every Draco primitive of this import into `target`, a copy of
    /// it. The primitives are read from this import, whose document does not
    /// change, so it is validated once and its tape is never rebuilt; each
    /// write touches only the target's tree, and what spans the document -- the
    /// extension lists, unique IDs, validation -- runs once at the end. A
    /// rewrite per primitive through `write_raw_primitive_inner` is quadratic
    /// in the primitives.
    #[cfg(all(feature = "write", feature = "draco-decode"))]
    fn decompress_into(&self, target: &mut Self) -> Result<()> {
        let mut primitives = Vec::new();
        for mesh in self.document().meshes() {
            let count = mesh
                .value()
                .get("primitives")
                .and_then(JsonRef::as_array)
                .map_or(0, |values| values.len());
            for primitive_index in 0..count {
                let primitive = self
                    .document()
                    .primitive(mesh.index(), primitive_index)
                    .unwrap();
                if primitive
                    .extension(crate::KHR_DRACO_MESH_COMPRESSION)
                    .is_none()
                    && crate::extensions::splat_draco_extension(primitive.value()).is_none()
                {
                    continue;
                }
                self.ensure_transform_safe(primitive)?;
                primitives.push(crate::PrimitiveIndex::new(mesh.index(), primitive_index));
            }
        }
        // An accessor several rewritten primitives used moves its unique IDs
        // to the replacement of the last of them, as a rewrite at a time
        // would: until then another primitive still uses it. Within one
        // primitive the first replacement named wins.
        let mut replaced = std::collections::HashMap::new();
        // As many primitives at a time as there are threads to decode them, so
        // no more decoded geometry is held at once than there are workers.
        let batch = crate::parallel::resolve_threads(self.draco_decode.threads);
        let mut slots = crate::writer::RootSlots::default();
        for primitives in primitives.chunks(batch) {
            let geometries = self.read_primitives(primitives)?;
            for (&primitive, geometry) in primitives.iter().zip(&geometries) {
                // The targets and their accessors are the same in both
                // documents; this one's tape is never rebuilt.
                crate::writer::validate_morph_targets(
                    self,
                    self.document()
                        .primitive(primitive.mesh, primitive.primitive)
                        .ok_or_else(|| {
                            Error::Validation(vec!["primitive is out of range".into()])
                        })?,
                    geometry.vertex_count(),
                )?;
                let (_, moves) = target.rewrite_raw_primitive(primitive, geometry, &mut slots)?;
                let mut seen = std::collections::HashSet::new();
                for (source, new) in moves {
                    if seen.insert(source) {
                        replaced.insert(source, new);
                    }
                }
            }
        }
        crate::writer::remove_unused_draco_name(target.document_mut().as_value_mut());
        let replaced: Vec<(usize, usize)> = replaced.into_iter().collect();
        target.move_unique_ids_to_replacements(&replaced)?;
        target.document().validate(target.profile)?;
        target.extensions.validate(target.document())?;
        Ok(())
    }

    /// Strips `EXT_meshopt_compression` and `KHR_meshopt_compression` metadata
    /// now that import has decoded every meshopt buffer view into its target
    /// buffer, dropping orphaned compressed source buffers when no extension
    /// could depend on existing buffer indices.
    ///
    /// Any buffer whose contents were written by a meshopt buffer view has its
    /// stale `uri`/`chunk` cleared so subsequent `.gltf` export via
    /// [`Import::to_gltf_output`] emits the materialized bytes rather than a
    /// pre-decode payload.
    ///
    /// Returns `Ok(true)` when meshopt metadata was present and materialized,
    /// or `Ok(false)` when the document did not use meshopt compression.
    /// Buffer-view and accessor indices are preserved; after this call the
    /// scene can be exported as an ordinary uncompressed GLB/glTF or
    /// recompressed with Draco via `compress_in_place`.
    #[cfg(feature = "write")]
    pub fn materialize_meshopt_in_place(&mut self) -> Result<bool> {
        // Only the document is kept to roll back to: the buffers change after
        // the last check that can fail, and they are most of an import.
        let checked = self.checked.clone();
        let result = self.materialize_meshopt_in_place_inner();
        if result.is_err() {
            self.checked = checked;
        }
        result
    }

    #[cfg(feature = "write")]
    fn materialize_meshopt_in_place_inner(&mut self) -> Result<bool> {
        let has_meshopt = document_uses_meshopt(self.document().as_json());
        if !has_meshopt {
            return Ok(false);
        }
        let declared = self.document().buffers().len();
        if declared != self.resources.buffers.len() {
            return Err(Error::ResourceLimit(format!(
                "document declares {declared} buffers but resource store has {}",
                self.resources.buffers.len()
            )));
        }

        let preserve_buffer_indices =
            !can_compact_buffers_safely(self.document().as_json(), &self.extensions);
        // Buffers that hold compressed ranges, which nothing reads once their
        // views are materialized.
        let mut held_compressed = vec![false; declared];
        if let Some(views) = self
            .document()
            .as_json()
            .get("bufferViews")
            .and_then(JsonRef::as_array)
        {
            for view in views {
                if let Some(flag) = meshopt_extension(view.get("extensions"))
                    .and_then(|(_, extension)| extension.get("buffer"))
                    .and_then(JsonRef::as_u64)
                    .and_then(|index| usize::try_from(index).ok())
                    .and_then(|index| held_compressed.get_mut(index))
                {
                    *flag = true;
                }
            }
        }
        let lengths: Vec<usize> = self.resources.buffers.iter().map(Vec::len).collect();
        let mut compactions = Vec::new();
        let mut keep_buffers: Option<Vec<bool>> = None;
        {
            let root = self.document_mut().as_value_mut();
            let mut materialized_buffers = vec![false; declared];
            if let Some(views) = root.get_mut("bufferViews").and_then(Value::as_array_mut) {
                for view in views {
                    if remove_meshopt_extension(view) {
                        if let Some(index) = view
                            .get("buffer")
                            .and_then(Value::as_u64)
                            .and_then(|value| usize::try_from(value).ok())
                        {
                            if index < materialized_buffers.len() {
                                materialized_buffers[index] = true;
                            }
                        }
                    }
                }
            }
            if let Some(buffers) = root.get_mut("buffers").and_then(Value::as_array_mut) {
                for (index, buffer) in buffers.iter_mut().enumerate() {
                    remove_meshopt_extension(buffer);
                    if materialized_buffers.get(index).copied().unwrap_or(false) {
                        // In-memory bytes were overwritten by meshopt decoding,
                        // so any pre-decode data:/external URI or chunk pointer
                        // is stale and must not be reused on `.gltf` export.
                        remove_json_key(buffer, "uri");
                        remove_json_key(buffer, "chunk");
                    }
                }
            }
            for field in ["extensionsUsed", "extensionsRequired"] {
                let Some(values) = root.get_mut(field).and_then(Value::as_array_mut) else {
                    continue;
                };
                // Where each entry goes, so a unique ID naming one follows
                // it; one naming a meshopt entry names nothing afterwards.
                let mut next = 0;
                let remap: Vec<Option<usize>> = values
                    .iter()
                    .map(|value| {
                        let meshopt = matches!(
                            value.as_str(),
                            Some(EXT_MESHOPT_COMPRESSION | KHR_MESHOPT_COMPRESSION)
                        );
                        (!meshopt).then(|| {
                            next += 1;
                            next - 1
                        })
                    })
                    .collect();
                values.retain(|value| {
                    !matches!(
                        value.as_str(),
                        Some(EXT_MESHOPT_COMPRESSION | KHR_MESHOPT_COMPRESSION)
                    )
                });
                if values.is_empty() {
                    remove_json_key(root, field);
                }
                if let Some(entries) = root.get_mut("uniqueIds").and_then(Value::as_object_mut) {
                    for (uid, entry) in entries {
                        let Some(slot) = entry.get_mut("pointer") else {
                            continue;
                        };
                        let Some((index, rest)) = slot
                            .as_str()
                            .and_then(|pointer| crate::document::pointer_into(field, pointer))
                        else {
                            continue;
                        };
                        match remap.get(index) {
                            Some(Some(new_index)) => {
                                *slot = Value::String(format!("/{field}/{new_index}{rest}"));
                            }
                            Some(None) => {
                                return Err(Error::Validation(vec![format!(
                                    "materializing meshopt drops {field}[{index}], which \
                                     unique ID {uid:?} names"
                                )]));
                            }
                            None => {}
                        }
                    }
                }
            }

            if !preserve_buffer_indices {
                compactions = compact_buffer_views(root, &held_compressed, &lengths);
                for &(buffer, _, length) in &compactions {
                    let entry = &mut root["buffers"][buffer];
                    entry["byteLength"] = Value::from(length);
                    remove_json_key(entry, "uri");
                    remove_json_key(entry, "chunk");
                }
            }

            if !preserve_buffer_indices && declared > 0 {
                let mut used_buffers = vec![false; declared];
                if let Some(views) = root.get("bufferViews").and_then(Value::as_array) {
                    for view in views {
                        if let Some(index) = view
                            .get("buffer")
                            .and_then(Value::as_u64)
                            .and_then(|value| usize::try_from(value).ok())
                        {
                            if index < used_buffers.len() {
                                used_buffers[index] = true;
                            }
                        }
                    }
                }
                // A buffer a unique ID names stays, so the ID keeps naming it.
                if let Some(entries) = root.get("uniqueIds").and_then(Value::as_object) {
                    for (_, entry) in entries {
                        if let Some(used) = entry
                            .get("pointer")
                            .and_then(Value::as_str)
                            .and_then(|pointer| crate::document::pointer_into("buffers", pointer))
                            .and_then(|(index, _)| used_buffers.get_mut(index))
                        {
                            *used = true;
                        }
                    }
                }
                if used_buffers.iter().any(|&used| !used) {
                    let mut remap = vec![None; declared];
                    let mut next_index = 0usize;
                    for (old_index, &used) in used_buffers.iter().enumerate() {
                        if used {
                            remap[old_index] = Some(next_index);
                            next_index += 1;
                        }
                    }
                    if let Some(buffers) = root.get_mut("buffers").and_then(Value::as_array_mut) {
                        let old_buffers = std::mem::take(buffers);
                        for (old_index, buffer) in old_buffers.into_iter().enumerate() {
                            if used_buffers[old_index] {
                                buffers.push(buffer);
                            }
                        }
                        if buffers.is_empty() {
                            remove_json_key(root, "buffers");
                        }
                    }
                    if let Some(views) = root.get_mut("bufferViews").and_then(Value::as_array_mut) {
                        for view in views {
                            if let Some(slot) = view.get_mut("buffer") {
                                if let Some(old_index) =
                                    slot.as_u64().and_then(|value| usize::try_from(value).ok())
                                {
                                    if let Some(new_index) =
                                        remap.get(old_index).and_then(|value| *value)
                                    {
                                        *slot = Value::from(new_index);
                                    }
                                }
                            }
                        }
                    }
                    if let Some(entries) = root.get_mut("uniqueIds").and_then(Value::as_object_mut)
                    {
                        for (_, entry) in entries {
                            let Some(slot) = entry.get_mut("pointer") else {
                                continue;
                            };
                            let moved = slot
                                .as_str()
                                .and_then(|pointer| {
                                    crate::document::pointer_into("buffers", pointer)
                                })
                                .and_then(|(old_index, rest)| {
                                    let new_index = remap.get(old_index).copied().flatten()?;
                                    Some(format!("/buffers/{new_index}{rest}"))
                                });
                            if let Some(moved) = moved {
                                *slot = Value::String(moved);
                            }
                        }
                    }
                    keep_buffers = Some(used_buffers);
                }
            }
        }
        self.document().validate(self.profile)?;
        self.extensions.validate(self.document())?;

        // Nothing past this point fails, so the buffers change only once the
        // document is known to be good.
        for (buffer, moves, length) in compactions {
            let bytes = &mut self.resources.buffers[buffer];
            for (start, end, new_start) in moves {
                bytes.copy_within(start..end, new_start);
            }
            bytes.truncate(length);
        }
        if let Some(used_buffers) = keep_buffers {
            let old_resources = std::mem::take(&mut self.resources.buffers);
            for (old_index, bytes) in old_resources.into_iter().enumerate() {
                if used_buffers[old_index] {
                    self.resources.buffers.push(bytes);
                }
            }
        }
        Ok(true)
    }

    /// Resolves every URI-backed entry in `images[]` and embeds its bytes into
    /// a binary `bufferView` (setting `mimeType` and removing `uri`), so a
    /// subsequent [`Import::to_bytes`] with [`crate::OutputFormat::GlbV2`] or
    /// [`crate::OutputFormat::GlbV3`] produces a self-contained GLB.
    ///
    /// The bytes are appended to `buffers[0]` when that buffer carries no
    /// extension and no animation pointer targets `/buffers`; otherwise they go
    /// into one new buffer. Appending drops the URI of `buffers[0]`, `data:` or
    /// external, and its GLB `chunk`, since none holds the grown buffer: afterwards
    /// [`crate::OutputFormat::GltfJson`] refuses and [`Import::to_gltf_output`]
    /// writes the buffer under a companion name.
    ///
    /// The `mimeType` an image declares is kept. Without one it is taken from
    /// the bytes' signature, then from an `image/*` media type of a `data:`
    /// URI, then from the file extension.
    ///
    /// Existing `bufferView` and `accessor` indices are unchanged. Returns the
    /// number of images embedded (`0` when every image already used a
    /// `bufferView` or the document has no `images`).
    #[cfg(feature = "write")]
    pub fn embed_images_in_place(
        &mut self,
        resolver: Option<&dyn ResourceResolver>,
        limits: &ResourceLimits,
    ) -> Result<usize> {
        // Only what the inner step changes is kept to roll back to: the
        // document, and where the buffers ended.
        let checked = self.checked.clone();
        let buffer_count = self.resources.buffers.len();
        let first_length = self.resources.buffers.first().map(Vec::len);
        let result = self.embed_images_in_place_inner(resolver, limits);
        if result.is_err() {
            self.checked = checked;
            self.resources.buffers.truncate(buffer_count);
            if let (Some(first), Some(length)) = (self.resources.buffers.first_mut(), first_length)
            {
                first.truncate(length);
            }
        }
        result
    }

    #[cfg(feature = "write")]
    fn embed_images_in_place_inner(
        &mut self,
        resolver: Option<&dyn ResourceResolver>,
        limits: &ResourceLimits,
    ) -> Result<usize> {
        // The image URIs are this file's, read through its aliases and from
        // its directory; the scope is copied out since the loop edits `self`.
        let scope = self.scope.clone();
        let image_uris: Vec<(usize, String, Option<String>)> = {
            let Some(images) = self
                .document()
                .as_json()
                .get("images")
                .and_then(JsonRef::as_array)
            else {
                return Ok(0);
            };
            images
                .iter()
                .enumerate()
                .filter_map(|(index, image)| {
                    if image.get("bufferView").is_some() {
                        return None;
                    }
                    let uri = image.get("uri").and_then(JsonRef::as_str)?;
                    let mime = image
                        .get("mimeType")
                        .and_then(JsonRef::as_str)
                        .map(str::to_owned);
                    Some((index, uri.to_owned(), mime))
                })
                .collect()
        };
        if image_uris.is_empty() {
            return Ok(0);
        }

        let declared = self.document().buffers().len();
        if declared != self.resources.buffers.len() {
            return Err(Error::ResourceLimit(format!(
                "document declares {declared} buffers but resource store has {}",
                self.resources.buffers.len()
            )));
        }

        // Appending to a buffer the document already has keeps the buffer
        // count, so a one-buffer document still exports as a GLB with nothing
        // to merge. Only `buffers[0]` is used, and only while its object means
        // nothing past its bytes: an extension on it (a meshopt fallback
        // marker, a vendor tag) or an animation pointer into `/buffers` could
        // depend on its length or its contents.
        let append_to_first = self
            .document()
            .as_json()
            .get("buffers")
            .and_then(JsonRef::as_array)
            .and_then(|buffers| buffers.get(0))
            .is_some_and(|buffer| buffer.get("extensions").is_none())
            && !has_buffer_animation_pointer(self.document().as_json());
        let lead_padding = if append_to_first {
            (4 - self.resources.buffers[0].len() % 4) % 4
        } else {
            0
        };
        let existing_bytes = self
            .resources
            .buffers
            .iter()
            .try_fold(lead_padding, |acc, buf| acc.checked_add(buf.len()))
            .ok_or_else(|| Error::ResourceLimit("existing buffer size overflow".into()))?;
        if let Some(limit) = limits.max_total_buffer_bytes {
            if existing_bytes > limit {
                return Err(Error::ResourceLimit(format!(
                    "existing buffer bytes {existing_bytes} exceeds limit {limit}"
                )));
            }
        }

        let mut image_buffer = Vec::new();
        // One view per distinct URI, with the type its bytes show; images
        // that share a URI share its view.
        let mut views: Vec<(usize, usize, Option<String>)> = Vec::new();
        let mut view_of_uri = std::collections::HashMap::<String, usize>::new();
        let mut new_images = Vec::with_capacity(image_uris.len());
        for (image_index, uri, declared_mime) in image_uris {
            if let Some(&slot) = view_of_uri.get(&uri) {
                let mime = declared_mime
                    .or_else(|| views[slot].2.clone())
                    .ok_or_else(|| {
                        Error::Extension(format!(
                            "images[{image_index}]: cannot determine mimeType for embedded image {uri:?}"
                        ))
                    })?;
                new_images.push((image_index, slot, mime));
                continue;
            }
            let padding = (4 - (image_buffer.len() % 4)) % 4;
            let used_before = existing_bytes
                .checked_add(image_buffer.len())
                .and_then(|size| size.checked_add(padding))
                .ok_or_else(|| Error::ResourceLimit("embedded image size overflow".into()))?;
            let remaining_total = match limits.max_total_buffer_bytes {
                Some(limit) => Some(limit.checked_sub(used_before).ok_or_else(|| {
                    Error::ResourceLimit(format!(
                        "embedded image total buffer bytes {used_before} exceeds limit"
                    ))
                })?),
                None => None,
            };
            let effective_limit = match (limits.max_resource_bytes, remaining_total) {
                (Some(single), Some(rem)) => Some(single.min(rem)),
                (Some(single), None) => Some(single),
                (None, Some(rem)) => Some(rem),
                (None, None) => None,
            };

            let scoped = ScopedResolver {
                scope: &scope,
                fallback: resolver,
            };
            let bytes = resolve_resource_uri(&uri, Some(&scoped), effective_limit)?;
            let inferred = infer_image_mime_type(&uri, &bytes).map(str::to_owned);
            let mime = declared_mime.or_else(|| inferred.clone()).ok_or_else(|| {
                Error::Extension(format!(
                    "images[{image_index}]: cannot determine mimeType for embedded image {uri:?}"
                ))
            })?;

            let byte_length = bytes.len();
            if remaining_total.is_some_and(|rem| byte_length > rem) {
                return Err(Error::ResourceLimit(
                    "embedded image total buffer bytes exceeds limit".into(),
                ));
            }
            let needed = padding
                .checked_add(byte_length)
                .ok_or_else(|| Error::ResourceLimit("embedded image size overflow".into()))?;
            image_buffer.try_reserve(needed).map_err(|_| {
                Error::ResourceLimit("unable to reserve embedded image buffer".into())
            })?;
            image_buffer.resize(image_buffer.len() + padding, 0);
            let byte_offset = image_buffer.len();
            image_buffer.extend_from_slice(&bytes);
            view_of_uri.insert(uri, views.len());
            new_images.push((image_index, views.len(), mime));
            views.push((byte_offset, byte_length, inferred));
        }

        let embedded_count = new_images.len();
        let new_views = views;
        let (target_buffer, base_offset) = if append_to_first {
            let first = &mut self.resources.buffers[0];
            first
                .try_reserve(lead_padding + image_buffer.len())
                .map_err(|_| {
                    Error::ResourceLimit("unable to reserve embedded image buffer".into())
                })?;
            first.resize(first.len() + lead_padding, 0);
            let base_offset = first.len();
            first.extend_from_slice(&image_buffer);
            (0, base_offset)
        } else {
            self.resources.buffers.push(image_buffer);
            (self.resources.buffers.len() - 1, 0)
        };
        let target_length = self.resources.buffers[target_buffer].len();
        {
            let root = self.document_mut().as_value_mut();
            if append_to_first {
                let first = &mut root["buffers"][0];
                first["byteLength"] = Value::from(target_length);
                // Neither a `data:` URI, an external file nor the source chunk
                // holds the grown buffer, so the URI and chunk go: JSON-only output then refuses
                // instead of declaring bytes no file has, and `.gltf` output
                // writes the buffer to a companion file of its own.
                remove_json_key(first, "uri");
                remove_json_key(first, "chunk");
            } else {
                let buffer_entry = Value::object([("byteLength", Value::from(target_length))]);
                match root.get_mut("buffers").and_then(Value::as_array_mut) {
                    Some(buffers) => buffers.push(buffer_entry),
                    None => root["buffers"] = Value::Array(vec![buffer_entry]),
                }
            }
            if root.get("bufferViews").and_then(Value::as_array).is_none() {
                root["bufferViews"] = Value::Array(Vec::new());
            }
            let base_view_index = root
                .get("bufferViews")
                .and_then(Value::as_array)
                .map_or(0, <[Value]>::len);
            if let Some(views) = root.get_mut("bufferViews").and_then(Value::as_array_mut) {
                for &(byte_offset, byte_length, _) in &new_views {
                    views.push(Value::object([
                        ("buffer", Value::from(target_buffer)),
                        ("byteOffset", Value::from(base_offset + byte_offset)),
                        ("byteLength", Value::from(byte_length)),
                    ]));
                }
            }
            if let Some(images) = root.get_mut("images").and_then(Value::as_array_mut) {
                for (image_index, slot, mime) in new_images {
                    if let Some(image) = images.get_mut(image_index) {
                        remove_json_key(image, "uri");
                        image["bufferView"] = Value::from(base_view_index + slot);
                        image["mimeType"] = Value::from(mime.as_str());
                    }
                }
            }
        }

        self.document().validate(self.profile)?;
        self.extensions.validate(self.document())?;
        Ok(embedded_count)
    }

    /// Lists declared glTF 2.1 `files` entries without resolving them.
    #[cfg(feature = "resources")]
    pub fn external_files(&self) -> impl Iterator<Item = FileIndex> + '_ {
        self.document().files().into_iter().map(|file| file.index())
    }

    /// Explicitly resolves and parses an external-asset model declaration.
    #[cfg(feature = "resources")]
    pub fn load_external_asset(
        &self,
        asset: ExternalAssetIndex,
        resolver: &dyn ResourceResolver,
        limits: &ResourceLimits,
        profile: ValidationProfile,
        extensions: &ExtensionRegistry,
    ) -> Result<Self> {
        let file = self
            .document()
            .external_asset(asset)
            .and_then(|asset| asset.file())
            .ok_or_else(|| {
                Error::Extension(format!("external asset {} is out of range", asset.0))
            })?;
        self.load_asset(file, resolver, limits, profile, extensions)
    }

    /// URI chain leading to this import. It is intended for diagnostics and
    /// explicit cycle detection; it never triggers recursive loading itself.
    #[cfg(feature = "resources")]
    pub fn provenance(&self) -> &[String] {
        &self.provenance
    }

    /// Explicitly resolves and parses one nested glTF file.
    #[cfg(feature = "resources")]
    pub fn load_asset(
        &self,
        file: FileIndex,
        resolver: &dyn ResourceResolver,
        limits: &ResourceLimits,
        profile: ValidationProfile,
        extensions: &ExtensionRegistry,
    ) -> Result<Self> {
        self.load_asset_with_depth(
            file,
            resolver,
            limits,
            profile,
            extensions,
            DEFAULT_EXTERNAL_ASSET_DEPTH,
        )
    }

    /// Explicitly loads one nested asset with a caller-selected graph depth limit.
    #[cfg(feature = "resources")]
    pub fn load_asset_with_depth(
        &self,
        file: FileIndex,
        resolver: &dyn ResourceResolver,
        limits: &ResourceLimits,
        profile: ValidationProfile,
        extensions: &ExtensionRegistry,
        max_depth: usize,
    ) -> Result<Self> {
        let max_depth = limits
            .max_external_asset_depth
            .map_or(max_depth, |limit| limit.min(max_depth));
        if self.provenance.len() >= max_depth {
            return Err(Error::ResourceLimit(format!(
                "nested glTF asset depth exceeds {max_depth}"
            )));
        }
        let entry = self
            .document()
            .file(file)
            .ok_or_else(|| Error::Extension(format!("file {} is out of range", file.0)))?;
        // A file stored in a buffer view is part of this document, so it
        // cannot be an ancestor: its key names the parent it lives in, which
        // keeps it apart from a view of the same index one level up or down.
        let source = entry
            .uri()
            .map(|uri| self.scope.locate(uri).into_owned())
            .unwrap_or_else(|| {
                format!(
                    "{}#bufferView:{}",
                    self.provenance.last().map_or("", String::as_str),
                    entry
                        .value()
                        .get("bufferView")
                        .and_then(JsonRef::as_u64)
                        .unwrap_or(u64::MAX)
                )
            });
        if self.provenance.iter().any(|ancestor| ancestor == &source) {
            return Err(Error::Extension(format!(
                "cyclic external glTF asset reference: {source}"
            )));
        }
        let own = ScopedResolver {
            scope: &self.scope,
            fallback: Some(resolver),
        };
        let bytes = if let Some(uri) = entry.uri() {
            crate::resolve_resource_uri(uri, Some(&own), limits.max_resource_bytes)?
        } else {
            self.embedded_file_bytes(entry.value(), limits.max_resource_bytes)?
        };
        let scope = ResourceScope {
            // An aliased or embedded file has no directory of its own; its
            // URIs are read from the referencing file's.
            base: match entry.uri() {
                Some(uri) if !self.scope.aliases.contains_key(uri) && !uri.starts_with("data:") => {
                    ResourceScope::base_of(&source)
                }
                _ => self.scope.base.clone(),
            },
            aliases: {
                let mut aliases = HashMap::new();
                for (alias, file) in entry.aliases() {
                    if !aliases.contains_key(alias) {
                        let target = self.alias_target(file, limits.max_resource_bytes);
                        aliases.insert(alias.to_owned(), target);
                    }
                }
                aliases
            },
        };
        let mut loaded = parse_with_options(
            &bytes,
            None,
            Some(&ScopedResolver {
                scope: &scope,
                fallback: Some(resolver),
            }),
            limits,
            #[cfg(feature = "draco-decode")]
            &self.draco_decode,
            #[cfg(not(feature = "draco-decode"))]
            &crate::DracoDecodeOptions::default(),
            profile,
            extensions,
        )?;
        loaded.provenance = self.provenance.clone();
        loaded.provenance.push(source);
        loaded.scope = scope;
        Ok(loaded)
    }

    /// What an alias naming `file` of this document leads to, read now so
    /// the nested import can use it after this one is gone. An embedded
    /// file is copied, refused before the copy when over `max_bytes`; a URI
    /// is kept as this file resolves it, through its own aliases and
    /// directory.
    #[cfg(feature = "resources")]
    fn alias_target(&self, file: FileIndex, max_bytes: Option<usize>) -> AliasTarget {
        let Some(file) = self.document().file(file) else {
            return AliasTarget::Unusable("names a missing file".into());
        };
        if file.value().get("bufferView").is_some() {
            return match self.embedded_file_bytes(file.value(), max_bytes) {
                Ok(bytes) => AliasTarget::Bytes(bytes.into()),
                Err(error) => AliasTarget::Unusable(format!("names an unreadable file: {error}")),
            };
        }
        match file.value().get("uri").and_then(JsonRef::as_str) {
            Some(uri) => self
                .scope
                .aliases
                .get(uri)
                .cloned()
                .unwrap_or_else(|| AliasTarget::Uri(self.scope.locate(uri).into_owned())),
            None => AliasTarget::Unusable("names a file with no source".into()),
        }
    }

    #[cfg(feature = "resources")]
    fn embedded_file_bytes(&self, file: JsonRef<'_>, max_bytes: Option<usize>) -> Result<Vec<u8>> {
        let view = file
            .get("bufferView")
            .and_then(JsonRef::as_u64)
            .and_then(|index| usize::try_from(index).ok())
            .ok_or_else(|| Error::Extension("file has neither uri nor bufferView".into()))?;
        let view = self
            .document()
            .buffer_view(crate::BufferViewIndex(view))
            .ok_or_else(|| Error::Extension("file bufferView is out of range".into()))?;
        let buffer = view
            .buffer()
            .ok_or_else(|| Error::Extension("file bufferView has no buffer".into()))?;
        let bytes = self
            .resources
            .buffers
            .get(buffer.0)
            .ok_or_else(|| Error::ResourceLimit("file buffer is not materialized".into()))?;
        let start = usize::try_from(view.byte_offset())
            .map_err(|_| Error::ResourceLimit("file byteOffset exceeds this platform".into()))?;
        let length = view
            .byte_length()
            .and_then(|length| usize::try_from(length).ok())
            .ok_or_else(|| Error::Extension("file bufferView has no byteLength".into()))?;
        let end = start
            .checked_add(length)
            .filter(|end| *end <= bytes.len())
            .ok_or_else(|| Error::Extension("file bufferView is outside its buffer".into()))?;
        crate::container::check_limit(length, max_bytes, "embedded file")?;
        Ok(bytes[start..end].to_vec())
    }
}

/// The JSON of a GLB whose buffers are consolidated into one binary chunk:
/// every buffer view, and the range inside a meshopt view's extension, points
/// into buffer 0 at `offsets[buffer]` past where it pointed, and `buffers` is
/// that one buffer of `bin_len` bytes.
///
/// It is written from the parsed document with the references patched on the
/// way, rather than through an edited copy of the document.
fn consolidated_glb_json(
    document: &Document,
    offsets: &[usize],
    derived: &[bool],
    bin_len: usize,
    explicit_chunk: Option<usize>,
) -> Result<Vec<u8>> {
    let root = document.as_json();
    let mut patches = Patches::default();
    // Where each declared buffer lands: a stored one inside buffer 0 at its
    // offset, a derived one in a buffer of its own after it.
    let mut kept = 0;
    let targets: Vec<(usize, usize)> = offsets
        .iter()
        .enumerate()
        .map(|(index, &offset)| {
            if derived.get(index).copied().unwrap_or(false) {
                kept += 1;
                (kept, 0)
            } else {
                (0, offset)
            }
        })
        .collect();
    let offsets = &targets[..];
    if let Some(views) = root.get("bufferViews").and_then(JsonRef::as_array) {
        for (index, view) in views.iter().enumerate() {
            // The compressed range of a meshopt view names its own buffer,
            // so it has to follow the view onto the consolidated buffer.
            if let Some((name, extension)) = meshopt_extension(view.get("extensions")) {
                rebase_buffer_reference(
                    extension,
                    offsets,
                    &format!("bufferViews[{index}].extensions.{name}"),
                    &mut patches,
                )?;
            }
            rebase_buffer_reference(
                view,
                offsets,
                &format!("bufferViews[{index}]"),
                &mut patches,
            )?;
        }
    }
    let existing_buffers = root.get("buffers");
    let single_buffer = existing_buffers
        .and_then(JsonRef::as_array)
        .filter(|buffers| buffers.len() == 1)
        .and_then(|buffers| buffers.get(0));
    if kept > 0 {
        // The derived buffers keep their own objects -- the meshopt
        // `fallback` tag a reader decodes into them included -- without the
        // `uri` or `chunk` that would store bytes nobody reads.
        let mut buffers = vec![Value::object([("byteLength", Value::from(bin_len))])];
        if let Some(chunk) = explicit_chunk {
            buffers[0]["chunk"] = Value::from(chunk);
        }
        for (buffer, _) in existing_buffers
            .and_then(JsonRef::as_array)
            .unwrap_or_default()
            .iter()
            .zip(derived)
            .filter(|(_, derived)| **derived)
        {
            let mut output = buffer.to_value();
            if let Some(members) = output.as_object_mut() {
                members.retain(|(name, _)| !matches!(name.as_str(), "uri" | "chunk"));
            }
            buffers.push(output);
        }
        if let Some(value) = existing_buffers {
            patches.replace(value, Value::Array(buffers).to_vec());
        }
    } else if let Some(buffer) = single_buffer {
        let mut output = buffer.to_value();
        if let Some(members) = output.as_object_mut() {
            members.retain(|(name, _)| !matches!(name.as_str(), "uri" | "chunk" | "byteLength"));
        }
        output["byteLength"] = Value::from(bin_len);
        if let Some(chunk) = explicit_chunk {
            output["chunk"] = Value::from(chunk);
        }
        patches.replace(buffer, output.to_vec());
    } else if offsets.is_empty() {
        // No buffer to merge, so none is declared: a buffer without bytes or a
        // chunk to hold them would not load.
    } else {
        let chunk = explicit_chunk.map_or_else(String::new, |chunk| format!(r#","chunk":{chunk}"#));
        let buffers = format!(r#"[{{"byteLength":{bin_len}{chunk}}}]"#);
        match existing_buffers {
            Some(value) => patches.replace(value, buffers.into_bytes()),
            None => patches.append(root, format!(r#""buffers":{buffers}"#).into_bytes()),
        }
    }
    let mut json = Vec::new();
    root.write_patched(&mut json, &patches);
    Ok(json)
}

/// Where the chunks of a GLB v3 output go among the extra chunks of its
/// source, which keep their indices.
struct V3ChunkPlacement {
    /// The chunk index of the JSON chunk.
    json: usize,
    /// The chunk index of each buffer chunk.
    bins: Vec<usize>,
    /// Chunks in the output, the JSON chunk included.
    count: usize,
}

impl V3ChunkPlacement {
    /// Every chunk: the JSON chunk, each extra and each buffer chunk at its
    /// index, and an empty BIN chunk in any index left over, so that nothing
    /// after it moves.
    fn chunks<'a>(
        &self,
        json: &'a [u8],
        extras: &'a [GlbExtraChunk],
        bins: &[GlbChunkOut<'a>],
    ) -> Vec<GlbChunkOut<'a>> {
        let mut chunks = vec![GlbChunkOut::bin(&[]); self.count];
        chunks[self.json] = GlbChunkOut::json(json);
        for extra in extras {
            chunks[extra.index] = GlbChunkOut::extra(extra);
        }
        for (&index, &bin) in self.bins.iter().zip(bins) {
            chunks[index] = bin;
        }
        chunks
    }
}

/// Places the JSON chunk at `json` and one buffer chunk per entry of
/// `preferred` around `extras`.
///
/// Every extra chunk keeps its index, since an extension addresses it by
/// that number, and so does the JSON chunk of a version 3 source, which need
/// not be first. A buffer chunk takes the index it prefers while that is free
/// and within the chunks the output needs, and otherwise the lowest free
/// index past the JSON chunk, where the specification recommends binary
/// chunks go. A buffer is addressed by its own index, so moving its chunk
/// only rewrites its `chunk`.
fn place_v3_bin_chunks(
    extras: &[GlbExtraChunk],
    preferred: &[Option<usize>],
    json: usize,
) -> Result<V3ChunkPlacement> {
    let mut taken: BTreeSet<usize> = extras.iter().map(|extra| extra.index).collect();
    if !taken.insert(json) {
        return Err(Error::Extension(format!(
            "an extra chunk of the source GLB sits at index {json}, where GLB output writes JSON"
        )));
    }
    let needed = extras.len() + preferred.len() + 1;
    let bound = taken.last().map_or(needed, |last| needed.max(last + 1));
    let mut bins: Vec<Option<usize>> = preferred
        .iter()
        .map(|preferred| preferred.filter(|&index| index < bound && taken.insert(index)))
        .collect();
    let mut next = json + 1;
    for bin in bins.iter_mut().filter(|bin| bin.is_none()) {
        while taken.contains(&next) {
            next += 1;
        }
        taken.insert(next);
        *bin = Some(next);
    }
    Ok(V3ChunkPlacement {
        json,
        bins: bins.into_iter().flatten().collect(),
        count: taken.last().map_or(1, |last| last + 1),
    })
}

/// The JSON of a glTF 2.1 GLB whose buffers each keep a BIN chunk of their
/// own: buffer `i` names chunk `chunks[i]`.
///
/// Only the buffer objects change. Each loses its `uri`, since the bytes now
/// ride in the container, and its `byteLength` becomes the length it is
/// written at; its name, extras and extensions stay. No index moves, so
/// buffer views, meshopt ranges and any extension keep addressing what they
/// addressed.
/// `chunks` holds each buffer's chunk, or `None` for a derived meshopt
/// fallback buffer, which keeps no chunk and no URI.
fn chunked_glb_json(
    document: &Document,
    buffers: &[Vec<u8>],
    chunks: &[Option<usize>],
) -> Result<Vec<u8>> {
    let root = document.as_json();
    let declared = root
        .get("buffers")
        .and_then(JsonRef::as_array)
        .ok_or_else(|| Error::Validation(vec!["buffers is not an array".into()]))?;
    let mut patches = Patches::default();
    for (index, ((buffer, bytes), &chunk)) in declared.iter().zip(buffers).zip(chunks).enumerate() {
        let mut output = buffer.to_value();
        let members = output
            .as_object_mut()
            .ok_or_else(|| Error::Validation(vec![format!("buffers[{index}] is not an object")]))?;
        members.retain(|(name, _)| !matches!(name.as_str(), "uri" | "chunk" | "byteLength"));
        output["byteLength"] = Value::from(bytes.len());
        if let Some(chunk) = chunk {
            output["chunk"] = Value::from(chunk);
        }
        patches.replace(buffer, output.to_vec());
    }
    let mut json = Vec::new();
    root.write_patched(&mut json, &patches);
    Ok(json)
}

/// Rebases one `{buffer, byteOffset}` pair onto the consolidated GLB buffer,
/// as patches to the document's JSON.
///
/// `offsets` holds where each declared buffer starts in the merged binary
/// chunk, indexed the way the document declared them. Each field is replaced
/// where it is, and a missing `byteOffset` is added at the end of the object,
/// which is where assigning it on a tree would put it.
fn rebase_buffer_reference(
    value: JsonRef<'_>,
    offsets: &[(usize, usize)],
    label: &str,
    patches: &mut Patches,
) -> Result<()> {
    let field = value.get("buffer");
    let buffer = field
        .and_then(JsonRef::as_u64)
        .and_then(|value| usize::try_from(value).ok())
        .ok_or_else(|| Error::Validation(vec![format!("{label}.buffer is not a valid index")]))?;
    let (target, prefix) = *offsets.get(buffer).ok_or_else(|| {
        Error::Validation(vec![format!(
            "{label}.buffer references missing buffer {buffer}"
        )])
    })?;
    let declared = value.get("byteOffset");
    let offset = declared.and_then(JsonRef::as_u64).unwrap_or(0);
    let offset = usize::try_from(offset)
        .ok()
        .and_then(|offset| prefix.checked_add(offset))
        .ok_or_else(|| Error::ResourceLimit(format!("{label} byteOffset overflow")))?;
    if let Some(field) = field {
        patches.replace(field, target.to_string().into_bytes());
    }
    match declared {
        Some(declared) => patches.replace(declared, offset.to_string().into_bytes()),
        None => patches.append(value, format!(r#""byteOffset":{offset}"#).into_bytes()),
    }
    Ok(())
}

/// Every string `uri` member of the document, at any depth.
fn every_uri_member(root: JsonRef<'_>) -> Vec<&str> {
    let mut uris = Vec::new();
    let mut pending = vec![root];
    while let Some(value) = pending.pop() {
        if let Some(object) = value.as_object() {
            for (key, member) in object.iter() {
                match member.as_str() {
                    Some(uri) if key == "uri" => uris.push(uri),
                    _ => pending.push(member),
                }
            }
        } else if let Some(items) = value.as_array() {
            pending.extend(items.iter());
        }
    }
    uris
}

/// A path segment as Windows opens it: trailing dots and spaces dropped, so
/// `a.bin.` and `a.bin ` are the file `a.bin`. `.` and `..` keep theirs.
fn windows_segment(segment: &str) -> &str {
    match segment {
        "." | ".." => segment,
        _ => segment.trim_end_matches(['.', ' ']),
    }
}

/// The file a relative URI names, as one key for every spelling of it: the
/// query and fragment dropped, escapes decoded (`%2F` is a slash), `.` and
/// `..` segments resolved, either slash, trailing dots and spaces of a
/// segment dropped as Windows drops them, ASCII case folded. A URI that
/// names no relative file keys as its case-folded self.
fn companion_file_key(uri: &str) -> String {
    let path = uri.split(['?', '#']).next().unwrap_or(uri);
    if uri.starts_with("data:") || uri.contains("://") {
        return uri.to_ascii_lowercase();
    }
    let decoded = crate::container::percent_decode(path)
        .ok()
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .unwrap_or_else(|| path.to_owned());
    let mut segments: Vec<&str> = Vec::new();
    let mut above = 0usize;
    for segment in decoded.split(['/', '\\']).map(windows_segment) {
        match segment {
            "" | "." => {}
            ".." => {
                if segments.pop().is_none() {
                    above += 1;
                }
            }
            other => segments.push(other),
        }
    }
    let mut key = String::from(if decoded.starts_with(['/', '\\']) {
        "/"
    } else {
        ""
    });
    key.push_str(&"../".repeat(above));
    key.push_str(&segments.join("/"));
    key.to_ascii_lowercase()
}

/// Returns the lowercase root-directory filename that a relative companion
/// `uri` resolves to (accounting for percent-encoding, `./`, `sub/../`,
/// trailing dots and spaces, and case-insensitive filesystems), or `None`
/// when `uri` is a `data:` URI, has an explicit URI scheme, or stays inside a
/// subdirectory.
fn reserved_root_companion_name(uri: &str) -> Option<String> {
    if uri.starts_with("data:") || uri.contains("://") {
        return None;
    }
    let path_part = uri.split(['?', '#']).next().unwrap_or(uri);
    let decoded_bytes = crate::container::percent_decode(path_part).ok();
    let candidate = decoded_bytes
        .as_deref()
        .and_then(|bytes| std::str::from_utf8(bytes).ok())
        .unwrap_or(path_part);
    if candidate.starts_with(['/', '\\'])
        || (candidate.as_bytes().get(1) == Some(&b':')
            && candidate
                .as_bytes()
                .first()
                .is_some_and(u8::is_ascii_alphabetic))
    {
        return None;
    }
    let mut segments: Vec<&str> = Vec::new();
    let mut escaped_root = false;
    for segment in candidate.split(['/', '\\']).map(windows_segment) {
        match segment {
            "" | "." => continue,
            ".." => {
                if segments.pop().is_none() {
                    escaped_root = true;
                }
            }
            other => segments.push(other),
        }
    }
    if !escaped_root && segments.len() == 1 {
        Some(segments[0].to_ascii_lowercase())
    } else if escaped_root {
        segments.last().map(|name| name.to_ascii_lowercase())
    } else {
        None
    }
}

#[cfg(feature = "write")]
fn remove_json_key(object: &mut Value, key: &str) {
    if let Some(entries) = object.as_object_mut() {
        entries.retain(|(name, _)| name != key);
    }
}

#[cfg(feature = "write")]
fn remove_meshopt_extension(object: &mut Value) -> bool {
    let mut removed = false;
    let empty = if let Some(extensions) =
        object.get_mut("extensions").and_then(Value::as_object_mut)
    {
        let before = extensions.len();
        extensions
            .retain(|(name, _)| name != EXT_MESHOPT_COMPRESSION && name != KHR_MESHOPT_COMPRESSION);
        removed = extensions.len() != before;
        extensions.is_empty()
    } else {
        false
    };
    if empty {
        remove_json_key(object, "extensions");
    }
    removed
}

/// Which buffers are meshopt placeholders without the `fallback` tag, which
/// the extension calls optional: a buffer with no URI, in a document that
/// requires meshopt, that only meshopt-compressed views name as their
/// `buffer` -- no plain view, and no compressed stream, reads it. Such a
/// buffer has no bytes of its own; the decoder fills it, as it fills a
/// tagged one.
fn untagged_meshopt_placeholders(root: JsonRef<'_>) -> Vec<bool> {
    let required = root
        .get("extensionsRequired")
        .and_then(JsonRef::as_array)
        .unwrap_or_default()
        .iter()
        .any(|name| {
            matches!(
                name.as_str(),
                Some(EXT_MESHOPT_COMPRESSION | KHR_MESHOPT_COMPRESSION)
            )
        });
    let buffers = root
        .get("buffers")
        .and_then(JsonRef::as_array)
        .unwrap_or_default();
    if !required {
        return vec![false; buffers.len()];
    }
    // Per buffer: named by a compressed view's target, named any other way.
    let mut targeted = vec![false; buffers.len()];
    let mut read = vec![false; buffers.len()];
    let index = |value: Option<JsonRef<'_>>| {
        value
            .and_then(JsonRef::as_u64)
            .and_then(|index| usize::try_from(index).ok())
            .filter(|&index| index < buffers.len())
    };
    for view in root
        .get("bufferViews")
        .and_then(JsonRef::as_array)
        .unwrap_or_default()
    {
        let extension = meshopt_extension(view.get("extensions")).map(|(_, value)| value);
        if let Some(buffer) = index(view.get("buffer")) {
            if extension.is_some() {
                targeted[buffer] = true;
            } else {
                read[buffer] = true;
            }
        }
        if let Some(buffer) = index(extension.and_then(|value| value.get("buffer"))) {
            read[buffer] = true;
        }
    }
    buffers
        .iter()
        .enumerate()
        .map(|(at, buffer)| buffer.get("uri").is_none() && targeted[at] && !read[at])
        .collect()
}

#[cfg(feature = "write")]
fn document_uses_meshopt(root: JsonRef<'_>) -> bool {
    let list_has_meshopt = |field: &str| {
        root.get(field)
            .and_then(JsonRef::as_array)
            .is_some_and(|items| {
                items.iter().any(|item| {
                    matches!(
                        item.as_str(),
                        Some(EXT_MESHOPT_COMPRESSION | KHR_MESHOPT_COMPRESSION)
                    )
                })
            })
    };
    if list_has_meshopt("extensionsUsed") || list_has_meshopt("extensionsRequired") {
        return true;
    }
    for array_key in ["bufferViews", "buffers"] {
        if root
            .get(array_key)
            .and_then(JsonRef::as_array)
            .is_some_and(|items| {
                items
                    .iter()
                    .any(|item| meshopt_extension(item.get("extensions")).is_some())
            })
        {
            return true;
        }
    }
    false
}

const CESIUM_PRIMITIVE_OUTLINE: &str = "CESIUM_primitive_outline";

fn extension_supports_buffer_reindexing(name: &str, registry: &ExtensionRegistry) -> bool {
    matches!(
        name,
        crate::KHR_DRACO_MESH_COMPRESSION
            | crate::extensions::SPLAT_DRACO
            | EXT_MESHOPT_COMPRESSION
            | KHR_MESHOPT_COMPRESSION
            | crate::EXT_MESH_GPU_INSTANCING
            | crate::EXT_STRUCTURAL_METADATA
            | crate::KHR_ANIMATION_POINTER
            // Names an accessor of outline indices, and accessor indices are
            // what buffer reindexing leaves alone.
            | CESIUM_PRIMITIVE_OUTLINE
    ) || crate::BINARY_FREE_EXTENSIONS.contains(&name)
        || registry.allows_glb_buffer_consolidation(name)
}

/// A range of a buffer moved towards its start: `(start, end, new start)`.
#[cfg(feature = "write")]
type ByteMove = (usize, usize, usize);

/// Plans moving the bytes of each `held` buffer its views still read to the
/// front of it, and rebases those views. Each range keeps its offset modulo
/// eight, so no accessor loses its alignment, and moves only towards the
/// start, so the moves can be made in place in order. Returns, for each
/// buffer that shrinks, its index, the moves, as `(start, end, new start)`,
/// and the new length. One pass sorts the views by buffer, so the plan costs
/// the views once rather than once per buffer.
#[cfg(feature = "write")]
fn compact_buffer_views(
    root: &mut Value,
    held: &[bool],
    lengths: &[usize],
) -> Vec<(usize, Vec<ByteMove>, usize)> {
    let Some(views) = root.get_mut("bufferViews").and_then(Value::as_array_mut) else {
        return Vec::new();
    };
    let span = |view: &Value| {
        let buffer = view
            .get("buffer")
            .and_then(Value::as_u64)
            .and_then(|index| usize::try_from(index).ok())
            .filter(|&index| held.get(index).copied().unwrap_or(false))?;
        let offset = match view.get("byteOffset") {
            None => 0,
            Some(offset) => offset
                .as_u64()
                .and_then(|offset| usize::try_from(offset).ok())?,
        };
        let byte_length = view
            .get("byteLength")
            .and_then(Value::as_u64)
            .and_then(|length| usize::try_from(length).ok())?;
        Some((buffer, offset, offset.checked_add(byte_length)?))
    };
    // `(buffer, start, end, view)`, sorted, so each buffer's views are one run.
    let mut spans: Vec<(usize, usize, usize, usize)> = views
        .iter()
        .enumerate()
        .filter_map(|(view, value)| span(value).map(|(b, s, e)| (b, s, e, view)))
        .collect();
    spans.sort_unstable();
    let mut compactions = Vec::new();
    for run in spans.chunk_by(|left, right| left.0 == right.0) {
        let (buffer, length) = (run[0].0, lengths[run[0].0]);
        let mut merged: Vec<(usize, usize)> = Vec::with_capacity(run.len());
        for &(_, start, end, _) in run {
            match merged.last_mut() {
                Some(last) if start <= last.1 => last.1 = last.1.max(end),
                _ => merged.push((start, end)),
            }
        }
        // A buffer a view overruns is left for validation to refuse.
        if merged.last().is_some_and(|range| range.1 > length) {
            continue;
        }
        let mut moves = Vec::with_capacity(merged.len());
        let mut cursor = 0usize;
        for (start, end) in merged {
            // The ranges are disjoint and sorted, so `cursor <= start`, and the
            // first offset from `cursor` congruent to `start` is at most `start`.
            let new_start = cursor + (start % 8 + 8 - cursor % 8) % 8;
            moves.push((start, end, new_start));
            cursor = new_start + (end - start);
        }
        if cursor >= length {
            continue;
        }
        for &(_, start, _, view) in run {
            let (range_start, _, new_start) = moves[moves.partition_point(|m| m.0 <= start) - 1];
            if range_start != new_start {
                views[view]["byteOffset"] = Value::from(start - (range_start - new_start));
            }
        }
        compactions.push((buffer, moves, cursor));
    }
    // A held buffer no view reads has no run, and is dropped whole.
    compactions
}

/// Refuses GLB output in which a glTF 2.1 unique ID of `document` would name
/// nothing: a buffer the merge folds into the first, or the `uri` the bytes
/// leave for a chunk. GLB output moves no other element, so an ID that still
/// resolves in `json` names what it named.
fn check_unique_ids_survive(document: &Document, json: &[u8]) -> Result<()> {
    if document.unique_ids().next().is_none() {
        return Ok(());
    }
    let output = crate::json::Tape::parse(json).map_err(Error::Json)?;
    let root = output.root();
    for (uid, pointer) in document.unique_ids() {
        if root.pointer(pointer).is_none() {
            return Err(Error::Validation(vec![format!(
                "GLB output removes {pointer:?}, which unique ID {uid:?} names"
            )]));
        }
    }
    Ok(())
}

#[cfg(feature = "write")]
fn can_compact_buffers_safely(root: JsonRef<'_>, registry: &ExtensionRegistry) -> bool {
    if has_buffer_animation_pointer(root) {
        return false;
    }
    if let Some(buffers) = root.get("buffers").and_then(JsonRef::as_array) {
        for buffer in buffers {
            if let Some(extensions) = buffer.get("extensions") {
                let Some(entries) = extensions.as_object() else {
                    return false;
                };
                for (extension, _) in entries {
                    if !matches!(extension, EXT_MESHOPT_COMPRESSION | KHR_MESHOPT_COMPRESSION) {
                        return false;
                    }
                }
            }
        }
    }
    for field in ["extensionsUsed", "extensionsRequired"] {
        if let Some(items) = root.get(field).and_then(JsonRef::as_array) {
            for item in items {
                let Some(name) = item.as_str() else {
                    return false;
                };
                if !extension_supports_buffer_reindexing(name, registry) {
                    return false;
                }
            }
        }
    }
    let mut stack = vec![root];
    while let Some(value) = stack.pop() {
        if let Some(values) = value.as_array() {
            stack.extend(values.iter());
        } else if let Some(values) = value.as_object() {
            for (name, child) in values {
                if name == "extras" {
                    continue;
                }
                if name == "extensions" {
                    let Some(extensions) = child.as_object() else {
                        return false;
                    };
                    for (extension, _) in extensions {
                        if !extension_supports_buffer_reindexing(extension, registry) {
                            return false;
                        }
                    }
                }
                stack.push(child);
            }
        }
    }
    true
}

/// Verifies that merging `buffers[0..N]` into a single GLB `buffers[0]` is
/// safe with respect to extensions, naming the blocking extension on failure.
///
/// GLB consolidation preserves every `bufferView` and `accessor` index and
/// rebases `bufferViews[*].buffer` plus `{EXT,KHR}_meshopt_compression.buffer`,
/// so extensions that refer only to those stable indices can be preserved.
/// Extensions attached to a buffer object would lose that object during the
/// merge. A meshopt fallback buffer whose bytes a reader decodes keeps its
/// own object, and with it the marker, while one that stores bytes is merged
/// and the marker dropped, since the BIN chunk then stores those bytes.
///
/// Those two refusals, and an animation pointer into `/buffers`, stand in
/// every mode: each is a loss the merge would certainly cause. An extension
/// this crate does not know elsewhere in the document is only a possible one
/// -- it could hold a raw buffer index or offset, though none in the Khronos
/// registry besides meshopt does -- so with `allow_unverified` it is merged
/// and returned by name, in first-seen order, instead of refused.
fn check_glb_buffer_merge(
    root: JsonRef<'_>,
    registry: &ExtensionRegistry,
    allow_unverified: bool,
) -> Result<Vec<String>> {
    // The names in the order first met, and a set to meet each once.
    let mut unverified: Vec<String> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    if has_buffer_animation_pointer(root) {
        return Err(Error::Extension(
            "GLB export cannot merge buffers safely when KHR_animation_pointer targets /buffers; use to_gltf_output()"
                .into(),
        ));
    }
    if let Some(buffers) = root.get("buffers").and_then(JsonRef::as_array) {
        for (index, buffer) in buffers.iter().enumerate() {
            if let Some(extensions) = buffer.get("extensions") {
                let Some(entries) = extensions.as_object() else {
                    return Err(Error::Extension(format!(
                        "GLB export cannot merge buffers safely: buffers[{index}].extensions is not an object"
                    )));
                };
                for (extension, _) in entries {
                    if !matches!(extension, EXT_MESHOPT_COMPRESSION | KHR_MESHOPT_COMPRESSION) {
                        return Err(Error::Extension(format!(
                            "GLB export cannot merge buffers safely because buffers[{index}] carries extension {extension:?}; use to_gltf_output()"
                        )));
                    }
                }
            }
        }
    }
    let mut stack = vec![root];
    while let Some(value) = stack.pop() {
        if let Some(values) = value.as_array() {
            stack.extend(values.iter());
        } else if let Some(values) = value.as_object() {
            for (name, child) in values {
                if name == "extras" {
                    continue;
                }
                if name == "extensions" {
                    let Some(extensions) = child.as_object() else {
                        return Err(Error::Extension(
                            "GLB export cannot merge buffers safely: extensions is not an object"
                                .into(),
                        ));
                    };
                    for (extension, _) in extensions {
                        if extension_supports_buffer_reindexing(extension, registry) {
                            continue;
                        }
                        if !allow_unverified {
                            return Err(Error::Extension(format!(
                                "GLB export cannot merge buffers safely with extension {extension:?}: its buffer-reference semantics are not registered; register BinaryFreeExtension / ExtensionHandler::allows_glb_buffer_consolidation, set ExportOptions::allow_unverified_extensions, or use to_gltf_output()"
                            )));
                        }
                        if seen.insert(extension) {
                            unverified.push(extension.to_owned());
                        }
                    }
                }
                stack.push(child);
            }
        }
    }
    Ok(unverified)
}

fn has_buffer_animation_pointer(root: JsonRef<'_>) -> bool {
    root.get("animations")
        .and_then(JsonRef::as_array)
        .unwrap_or_default()
        .iter()
        .filter_map(|animation| animation.get("channels")?.as_array())
        .flatten()
        .filter_map(|channel| {
            channel
                .get("target")?
                .get("extensions")?
                .get(crate::KHR_ANIMATION_POINTER)?
                .get("pointer")?
                .as_str()
        })
        .any(|pointer| pointer == "/buffers" || pointer.starts_with("/buffers/"))
}

#[cfg(feature = "write")]
fn infer_image_mime_type<'a>(uri: &'a str, bytes: &[u8]) -> Option<&'a str> {
    // The signature goes first: a `data:` URI is often labelled
    // `application/octet-stream`, which no `images[].mimeType` may be.
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Some("image/png");
    }
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return Some("image/jpeg");
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Some("image/webp");
    }
    if bytes.starts_with(b"\xABKTX 20\xBB\r\n\x1A\n") {
        return Some("image/ktx2");
    }
    if bytes.len() >= 12
        && &bytes[4..8] == b"ftyp"
        && (&bytes[8..12] == b"avif" || &bytes[8..12] == b"avis")
    {
        return Some("image/avif");
    }
    if let Some(rest) = uri.strip_prefix("data:") {
        let header = rest.split_once(',')?.0;
        let media = header.split(';').next()?.trim();
        // Only a type some `images[].mimeType` may hold: core glTF's two and
        // those of the texture extensions.
        return [
            "image/png",
            "image/jpeg",
            "image/webp",
            "image/ktx2",
            "image/avif",
        ]
        .into_iter()
        .find(|known| known.eq_ignore_ascii_case(media));
    }
    let path = uri.split(['?', '#']).next().unwrap_or(uri);
    let ext = path.rsplit('.').next()?;
    if ext.eq_ignore_ascii_case("png") {
        Some("image/png")
    } else if ext.eq_ignore_ascii_case("jpg") || ext.eq_ignore_ascii_case("jpeg") {
        Some("image/jpeg")
    } else if ext.eq_ignore_ascii_case("webp") {
        Some("image/webp")
    } else if ext.eq_ignore_ascii_case("ktx2") {
        Some("image/ktx2")
    } else if ext.eq_ignore_ascii_case("avif") {
        Some("image/avif")
    } else {
        None
    }
}

/// Byte ranges of a document's meshopt views -- the compressed sources or the
/// decoded targets -- as `(buffer, start, end)` sorted, with the furthest end
/// reached by each prefix of a buffer's ranges, so an overlap is two searches
/// rather than a scan per view.
struct MeshoptRanges {
    ranges: Vec<(usize, usize, usize)>,
    reach: Vec<usize>,
}

impl MeshoptRanges {
    fn new(ranges: impl Iterator<Item = (usize, usize, usize)>) -> Self {
        let mut ranges: Vec<_> = ranges.filter(|&(_, start, end)| start < end).collect();
        ranges.sort_unstable();
        let mut reach = Vec::with_capacity(ranges.len());
        for (at, &(buffer, _, end)) in ranges.iter().enumerate() {
            let before = match at.checked_sub(1).map(|before| ranges[before].0) {
                Some(previous) if previous == buffer => reach[at - 1],
                _ => 0,
            };
            reach.push(end.max(before));
        }
        Self { ranges, reach }
    }

    /// Whether two of the ranges share a byte.
    fn any_overlap(&self) -> bool {
        (1..self.ranges.len()).any(|at| {
            self.ranges[at - 1].0 == self.ranges[at].0 && self.ranges[at].1 < self.reach[at - 1]
        })
    }

    /// Whether `start..end` of `buffer` shares a byte with any range.
    fn overlap(&self, buffer: usize, start: usize, end: usize) -> bool {
        if start >= end {
            return false;
        }
        let first = self.ranges.partition_point(|&(other, ..)| other < buffer);
        let past = self
            .ranges
            .partition_point(|&(other, from, _)| (other, from) < (buffer, end));
        past > first && self.reach[past - 1] > start
    }
}

/// Expands every `EXT_meshopt_compression` buffer view into its target buffer.
///
/// The extension stores compressed views in a real buffer and points the plain
/// glTF view at a zero-filled fallback buffer, so decoding here keeps every
/// downstream accessor read unaware of the compression.
fn decode_meshopt_buffer_views(document: &Document, buffers: &mut [Vec<u8>]) -> Result<()> {
    let Some(views) = document
        .as_json()
        .get("bufferViews")
        .and_then(JsonRef::as_array)
    else {
        return Ok(());
    };
    let number = |value: Option<JsonRef<'_>>| {
        value
            .and_then(JsonRef::as_u64)
            .and_then(|value| usize::try_from(value).ok())
    };
    let sources = MeshoptRanges::new(views.iter().filter_map(|view| {
        let (_, extension) = meshopt_extension(view.get("extensions"))?;
        let buffer = number(extension.get("buffer"))?;
        let start = number(extension.get("byteOffset")).unwrap_or(0);
        let end = start.checked_add(number(extension.get("byteLength"))?)?;
        Some((buffer, start, end))
    }));
    // Two views decoding into the same bytes leave only the later one's, and
    // many of them over one region multiply the decoding the file asks for
    // by their number.
    let targets = MeshoptRanges::new(views.iter().filter_map(|view| {
        meshopt_extension(view.get("extensions"))?;
        let buffer = number(view.get("buffer"))?;
        let start = number(view.get("byteOffset")).unwrap_or(0);
        let end = start.checked_add(number(view.get("byteLength"))?)?;
        Some((buffer, start, end))
    }));
    if targets.any_overlap() {
        return Err(Error::Extension(
            "meshopt buffer views decode into overlapping ranges".into(),
        ));
    }
    for (index, view) in views.iter().enumerate() {
        let Some((_, extension)) = meshopt_extension(view.get("extensions")) else {
            continue;
        };
        let fail = |message: &str| Error::Extension(format!("bufferViews[{index}]: {message}"));

        let source_buffer = number(extension.get("buffer"))
            .filter(|buffer| *buffer < buffers.len())
            .ok_or_else(|| fail("meshopt buffer is invalid"))?;
        // Absent, the offset is 0 and the filter NONE; present, each is what
        // the extension's schema says, or the view would decode other bytes,
        // or unfiltered ones, and a GLB written back would keep them.
        let source_offset = match extension.get("byteOffset") {
            None => 0,
            offset => number(offset).ok_or_else(|| fail("meshopt byteOffset is invalid"))?,
        };
        let source_length = number(extension.get("byteLength"))
            .ok_or_else(|| fail("meshopt byteLength is invalid"))?;
        let source = buffers[source_buffer]
            .get(source_offset..)
            .and_then(|bytes| bytes.get(..source_length))
            .ok_or_else(|| fail("meshopt range is outside its buffer"))?
            .to_vec();

        let count =
            number(extension.get("count")).ok_or_else(|| fail("meshopt count is invalid"))?;
        let stride = number(extension.get("byteStride"))
            .ok_or_else(|| fail("meshopt byteStride is invalid"))?;
        let mode = MeshoptMode::from_name(
            extension
                .get("mode")
                .and_then(JsonRef::as_str)
                .ok_or_else(|| fail("meshopt mode is missing"))?,
        )?;
        let filter = match extension.get("filter") {
            None => MeshoptFilter::None,
            Some(name) => MeshoptFilter::from_name(
                name.as_str()
                    .ok_or_else(|| fail("meshopt filter is not a string"))?,
            )?,
        };

        let target_buffer = number(view.get("buffer"))
            .filter(|buffer| *buffer < buffers.len())
            .ok_or_else(|| fail("buffer is invalid"))?;
        let target_offset = number(view.get("byteOffset")).unwrap_or(0);
        let target_length =
            number(view.get("byteLength")).ok_or_else(|| fail("byteLength is invalid"))?;
        // Decoding writes the target in place, and the document keeps the
        // extension, so a target over any compressed range -- its own or
        // another view's -- leaves a stream that no longer decodes.
        if target_offset
            .checked_add(target_length)
            .is_some_and(|end| sources.overlap(target_buffer, target_offset, end))
        {
            return Err(fail("buffer view overlaps a meshopt compressed range"));
        }
        let target = buffers[target_buffer]
            .get_mut(target_offset..)
            .and_then(|bytes| bytes.get_mut(..target_length))
            .ok_or_else(|| fail("buffer view is outside its buffer"))?;

        meshopt::decode_buffer_view(target, &source, mode, filter, count, stride)?;
    }
    Ok(())
}

/// Parses glTF or GLB bytes and applies the selected profile's basic checks.
///
/// Enable `strict-validation` to check every core index against its array
/// before loading.
pub fn parse(bytes: &[u8], profile: ValidationProfile) -> Result<Import> {
    parse_with_options(
        bytes,
        None,
        None,
        &ResourceLimits::default(),
        &crate::DracoDecodeOptions::default(),
        profile,
        &ExtensionRegistry::default(),
    )
}

#[cfg(not(target_arch = "wasm32"))]
/// Opens a glTF or GLB file and applies the selected profile's basic checks.
pub fn open(path: impl AsRef<Path>, profile: ValidationProfile) -> Result<Import> {
    let path = path.as_ref();
    let bytes = std::fs::read(path)?;
    let resolver = FileResourceResolver::new(
        path.parent().unwrap_or_else(|| Path::new(".")),
        ExternalFilePolicy::ConfineToBase,
    );
    parse_with_options(
        &bytes,
        path.parent(),
        Some(&resolver),
        &ResourceLimits::default(),
        &crate::DracoDecodeOptions::default(),
        profile,
        &ExtensionRegistry::default(),
    )
}

/// A `files` entry may take its bytes from a JSON chunk through a buffer, but
/// never from the first one, which holds the document itself (glTF 2.1, File
/// References).
fn reject_files_in_the_main_json_chunk(
    document: &Document,
    references: &[GltfBufferReference<'_>],
    layout: &crate::container::GlbLayout,
) -> Result<()> {
    let Some(main_json) = layout
        .chunks
        .iter()
        .position(|chunk| chunk.kind == crate::container::GLB_CHUNK_JSON)
    else {
        return Ok(());
    };
    for file in document.files() {
        let Some(chunk) = document
            .file(file.index())
            .and_then(|file| file.buffer_view())
            .and_then(|view| document.buffer_view(view))
            .and_then(|view| view.buffer())
            .and_then(|buffer| references.get(buffer.0))
            .and_then(|buffer| buffer.chunk)
        else {
            continue;
        };
        if chunk == main_json {
            return Err(Error::Validation(vec![format!(
                "file {} is stored in GLB chunk {chunk}, the document's own JSON chunk",
                file.index().0
            )]));
        }
    }
    Ok(())
}

/// Parses a container with explicit resource, quota, profile and extension options.
///
/// `draco` travels with the import rather than being set on it
/// afterwards. The difference matters only if parsing ever decodes something:
/// it does not today, and an import built with the defaults and corrected a
/// line later would be right by that fact alone, which is not a thing to rely
/// on.
#[cfg_attr(not(feature = "draco-decode"), allow(unused_variables))]
pub fn parse_with_options(
    bytes: &[u8],
    _base: Option<&Path>,
    resolver: Option<&dyn ResourceResolver>,
    limits: &ResourceLimits,
    draco: &crate::DracoDecodeOptions,
    profile: ValidationProfile,
    extensions: &ExtensionRegistry,
) -> Result<Import> {
    let (container, layout) = parse_gltf_container_with_layout(bytes)?;
    let document = Document::from_json_bytes(container.json)?;
    document.validate(profile)?;
    extensions.validate(&document)?;
    // `buffer.chunk` and free GLB v2 padding are glTF 2.1; a 2.0 document's
    // `chunk` is an unknown property, ignored like any other.
    let version_2_1 = crate::document::version_at_least_2_1(document.as_json());
    let placeholders = untagged_meshopt_placeholders(document.as_json());
    let mut references = Vec::new();
    for buffer in document.buffers() {
        let uri = buffer.value().get("uri").and_then(JsonRef::as_str);
        let byte_length = buffer
            .value()
            .get("byteLength")
            .and_then(JsonRef::as_u64)
            .and_then(|value| usize::try_from(value).ok())
            .ok_or_else(|| {
                Error::Validation(vec![format!(
                    "buffer {} byteLength is invalid",
                    buffer.index().0
                )])
            })?;
        let chunk = match buffer.value().get("chunk").filter(|_| version_2_1) {
            None => None,
            Some(value) => Some(
                value
                    .as_u64()
                    .and_then(|value| usize::try_from(value).ok())
                    .ok_or_else(|| {
                        Error::Validation(vec![format!(
                            "buffer {} chunk is not a chunk index",
                            buffer.index().0
                        )])
                    })?,
            ),
        };
        // `fallback` is a boolean; read as false, any other value would make
        // the placeholder's zeros a buffer of stored bytes that is not there.
        let tag = meshopt_extension(buffer.value().get("extensions"))
            .and_then(|(_, value)| value.get("fallback"));
        if tag.is_some_and(|tag| tag.as_bool().is_none()) {
            return Err(Error::Validation(vec![format!(
                "buffer {} meshopt fallback is not a boolean",
                buffer.index().0
            )]));
        }
        let meshopt_fallback = tag.is_some_and(|value| value.as_bool() == Some(true))
            || placeholders.get(buffer.index().0).copied().unwrap_or(false);
        references.push(GltfBufferReference {
            uri,
            chunk,
            byte_length,
            meshopt_fallback,
            any_glb_v2_padding: version_2_1,
        });
    }
    // Every GLB resolves its buffers from the chunk layout: a 2.1 buffer may
    // name a chunk of any type in either version, and the extra chunks are
    // read from the same layout below.
    let layout = match layout {
        Some(layout) => Some(layout),
        None if container.format.is_glb() => Some(crate::container::inspect_glb(
            &mut std::io::Cursor::new(bytes),
        )?),
        None => None,
    };
    if let Some(layout) = layout.as_ref() {
        reject_files_in_the_main_json_chunk(&document, &references, layout)?;
    }
    let mut buffers = if let Some(layout) = layout.as_ref() {
        resolve_glb_layout_buffers(
            &references,
            container.format,
            bytes,
            layout,
            resolver,
            limits,
        )?
    } else {
        resolve_gltf_buffers(
            &references,
            container.format,
            &container.bin_chunks,
            resolver,
            limits,
        )?
    };
    let (glb_extra_chunks, glb_chunk_kinds) = if let Some(layout) = layout {
        let resolved = buffers.iter().map(Vec::len).sum::<usize>();
        let max_total = limits
            .max_total_buffer_bytes
            .map(|limit| limit.saturating_sub(resolved));
        let extras = read_extra_glb_chunks(
            bytes,
            &layout,
            &references,
            limits.max_resource_bytes,
            max_total,
        )?;
        (
            extras,
            layout
                .chunks
                .iter()
                .map(|chunk| (chunk.kind, chunk.length))
                .collect(),
        )
    } else {
        (Vec::new(), Vec::new())
    };
    decode_meshopt_buffer_views(&document, &mut buffers)?;
    Ok(Import {
        // Validated above, against the same profile and registry the import
        // keeps, so the first read need not check it again.
        checked: checked::CheckedDocument::new(document, true),
        resources: ResourceStore { buffers },
        input_format: container.format,
        glb_extra_chunks,
        glb_chunk_kinds,
        profile,
        extensions: extensions.clone(),
        #[cfg(feature = "draco-decode")]
        draco_decode: *draco,
        #[cfg(feature = "geometry")]
        limits: *limits,
        #[cfg(feature = "resources")]
        provenance: Vec::new(),
        #[cfg(feature = "resources")]
        scope: ResourceScope::default(),
    })
}

/// Materializes one ordinary attribute accessor.
#[cfg(feature = "geometry")]
fn read_packed_attribute(
    source: &crate::DocumentAccessorSource<'_>,
    semantic: &str,
    index: crate::AccessorIndex,
) -> Result<crate::PackedAttribute> {
    let data = source.read_geometry_accessor(index.0)?;
    let component_type =
        crate::ComponentType::from_gltf(data.component_type as u64).ok_or_else(|| {
            Error::Extension(format!(
                "unsupported accessor componentType {}",
                data.component_type
            ))
        })?;
    crate::PackedAttribute::new(
        semantic,
        data.count,
        data.components,
        component_type,
        data.normalized,
        data.bytes,
    )
    // Only the uncompressed path can name a source accessor. A
    // Draco primitive's bytes come from its own codec stream, so
    // two primitives naming one accessor say nothing about whether
    // their vertex data is the same.
    .map(|attribute| attribute.with_source_accessor(index.0))
    .map_err(Error::Geometry)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::container::build_glb_from_json;

    /// Relative paths merge with the directory and lose their dot segments;
    /// anything with a scheme or an absolute path is left as written.
    #[cfg(feature = "resources")]
    #[test]
    fn scope_locates_relative_paths_from_its_directory() {
        let scope = ResourceScope {
            base: "a/b/".into(),
            ..ResourceScope::default()
        };
        for (uri, expected) in [
            ("mesh.bin", "a/b/mesh.bin"),
            ("./mesh.bin", "a/b/mesh.bin"),
            ("../mesh.bin", "a/mesh.bin"),
            ("../../../up.bin", "../up.bin"),
            ("c/./d/../e.bin?x=../y#f", "a/b/c/e.bin?x=../y#f"),
            ("..", "a/"),
            ("c:d", "c:d"),
            ("data:,x", "data:,x"),
            ("https://host/x.bin", "https://host/x.bin"),
            ("/x.bin", "/x.bin"),
            ("1c:d", "a/b/1c:d"),
        ] {
            assert_eq!(scope.locate(uri), expected, "{uri}");
        }
        assert_eq!(ResourceScope::default().locate("./x.bin"), "./x.bin");
        assert_eq!(ResourceScope::base_of("a/b/c.gltf?v=1/2"), "a/b/");
        assert_eq!(ResourceScope::base_of("c.gltf"), "");
    }

    /// What the GLB JSON is by definition: the document as a tree, with each
    /// reference assigned its new value and `buffers` replaced.
    fn consolidated_glb_json_on_a_tree(
        document: &Document,
        offsets: &[usize],
        bin_len: usize,
    ) -> Result<Vec<u8>> {
        fn rebase(value: &mut Value, offsets: &[usize]) -> Result<()> {
            let buffer = value
                .get("buffer")
                .and_then(Value::as_u64)
                .and_then(|value| usize::try_from(value).ok())
                .ok_or_else(|| Error::Validation(vec!["buffer".into()]))?;
            let prefix = *offsets
                .get(buffer)
                .ok_or_else(|| Error::Validation(vec!["missing".into()]))?;
            let offset = value.get("byteOffset").and_then(Value::as_u64).unwrap_or(0);
            value["buffer"] = Value::from(0usize);
            value["byteOffset"] = Value::from(prefix + offset as usize);
            Ok(())
        }
        let mut document = document.clone();
        let root = document.as_value_mut();
        if let Some(views) = root.get_mut("bufferViews").and_then(Value::as_array_mut) {
            for view in views {
                if let Some((_, extension)) =
                    crate::extensions::meshopt_extension_mut(view.get_mut("extensions"))
                {
                    rebase(extension, offsets)?;
                }
                rebase(view, offsets)?;
            }
        }
        root["buffers"] = Value::Array(vec![Value::object([("byteLength", Value::from(bin_len))])]);
        Ok(document.to_minified_json_bytes())
    }

    #[test]
    fn glb_json_patched_on_the_tape_matches_the_tree_edit() {
        let offsets = [0, 64, 4096];
        let documents = [
            // Offsets present and missing, three buffers, a view not first.
            r#"{"asset":{"version":"2.0"},"buffers":[{"byteLength":3},{"byteLength":5,"uri":"a.bin"},{"byteLength":7}],"bufferViews":[{"buffer":1,"byteLength":2},{"byteOffset":4,"buffer":2,"byteLength":1,"target":34962},{"byteLength":1,"buffer":0,"byteOffset":0,"extras":{"buffer":9}}]}"#,
            // Meshopt views under both names, and one with no offset at all.
            r#"{"asset":{"version":"2.0"},"bufferViews":[{"buffer":0,"byteLength":4,"extensions":{"EXT_meshopt_compression":{"buffer":2,"byteOffset":8,"byteLength":4}}},{"buffer":1,"byteLength":4,"extensions":{"KHR_meshopt_compression":{"buffer":1,"byteLength":4,"count":1}}}],"buffers":[{"byteLength":4},{"byteLength":4},{"byteLength":12}]}"#,
            // No `buffers` at all, and duplicate keys: the first is the one.
            r#"{"asset":{"version":"2.0"},"bufferViews":[{"buffer":2,"buffer":0,"byteOffset":1,"byteOffset":3,"byteLength":1},{"buffer":1,"byteLength":0}],"extras":[]}"#,
            // No views, escaped text kept as written.
            r#"{"asset":{"version":"2.0","generator":"ab\"c"},"buffers":[]}"#,
        ];
        for source in documents {
            let document = Document::from_json_bytes(source.as_bytes()).unwrap();
            let tree = consolidated_glb_json_on_a_tree(&document, &offsets, 5000).unwrap();
            let tape = consolidated_glb_json(&document, &offsets, &[], 5000, None).unwrap();
            assert_eq!(
                String::from_utf8_lossy(&tape),
                String::from_utf8_lossy(&tree),
                "{source}"
            );
        }
    }

    /// One vertex of four zero deltas, so the decoded value is the tail
    /// baseline `[1, 2, 3, 4]`. Every byte group uses the literal encoding.
    fn meshopt_vertex_stream() -> Vec<u8> {
        let mut stream = vec![0xa0u8];
        for _ in 0..4 {
            stream.push(0x03);
            stream.resize(stream.len() + 16, 0);
        }
        stream.resize(stream.len() + 28, 0);
        stream.extend_from_slice(&[1, 2, 3, 4]);
        stream
    }

    #[test]
    fn meshopt_buffer_views_decode_into_the_fallback_buffer() {
        let bin = meshopt_vertex_stream();
        let json = format!(
            r#"{{"asset":{{"version":"2.0"}},
            "extensionsUsed":["EXT_meshopt_compression"],
            "extensionsRequired":["EXT_meshopt_compression"],
            "buffers":[{{"byteLength":{}}},
                       {{"byteLength":4,"extensions":{{"EXT_meshopt_compression":{{"fallback":true}}}}}}],
            "bufferViews":[{{"buffer":1,"byteOffset":0,"byteLength":4,"byteStride":4,
                "extensions":{{"EXT_meshopt_compression":{{"buffer":0,"byteOffset":0,"byteLength":{},
                "byteStride":4,"mode":"ATTRIBUTES","count":1}}}}}}]}}"#,
            bin.len(),
            bin.len()
        );
        let glb = build_glb_from_json(json.as_bytes(), &bin, GltfContainerFormat::GlbV2).unwrap();

        let import = parse(&glb, ValidationProfile::Gltf20).unwrap();

        assert_eq!(import.resources.buffers[1], vec![1, 2, 3, 4]);
    }

    /// The `fallback` tag is optional: a buffer with no URI that only
    /// compressed views target, in a document requiring meshopt, is a
    /// placeholder the decoder fills, in a GLB or a `.gltf`. Read any other
    /// way, or with meshopt optional, it is still a buffer with no bytes.
    #[test]
    fn an_untagged_placeholder_is_a_fallback_buffer() {
        let bin = meshopt_vertex_stream();
        let document = |required: &str, plain_view: &str, uri: &str| {
            format!(
                r#"{{"asset":{{"version":"2.0"}},
                "extensionsUsed":["EXT_meshopt_compression"]{required},
                "buffers":[{{"byteLength":{}{uri}}},{{"byteLength":4}}],
                "bufferViews":[{{"buffer":1,"byteLength":4,"byteStride":4,
                    "extensions":{{"EXT_meshopt_compression":{{"buffer":0,"byteLength":{},
                    "byteStride":4,"mode":"ATTRIBUTES","count":1}}}}}}{plain_view}]}}"#,
                bin.len(),
                bin.len()
            )
        };
        let required = r#","extensionsRequired":["EXT_meshopt_compression"]"#;
        let glb = |json: String| {
            let glb =
                build_glb_from_json(json.as_bytes(), &bin, GltfContainerFormat::GlbV2).unwrap();
            parse(&glb, ValidationProfile::Gltf20)
        };
        let import = glb(document(required, "", "")).unwrap();
        assert_eq!(import.resources.buffers[1], vec![1, 2, 3, 4]);
        let written = import.to_bytes(crate::OutputFormat::GlbV2).unwrap();
        let reread = parse(&written, ValidationProfile::Gltf20).unwrap();
        let views = reread.document().as_json().get("bufferViews").unwrap();
        let view = views.as_array().unwrap().get(0).unwrap();
        let offset = view
            .get("byteOffset")
            .map_or(0, |value| value.as_u64().unwrap() as usize);
        let buffer = view.get("buffer").unwrap().as_u64().unwrap() as usize;
        assert_eq!(
            reread.resources.buffers[buffer][offset..offset + 4],
            [1, 2, 3, 4]
        );

        let resolver = |name: &str| match name {
            "stream.bin" => Ok(bin.clone()),
            _ => Err(crate::GltfError::ExternalResourceDenied(name.into())),
        };
        let json = document(required, "", r#","uri":"stream.bin""#);
        let import = crate::parse_with_options(
            json.as_bytes(),
            None,
            Some(&resolver),
            &crate::ResourceLimits::default(),
            &crate::DracoDecodeOptions::default(),
            ValidationProfile::Gltf20,
            &ExtensionRegistry::default(),
        )
        .unwrap();
        assert_eq!(import.resources.buffers[1], vec![1, 2, 3, 4]);

        assert!(glb(document("", "", "")).is_err());
        assert!(glb(document(required, r#",{"buffer":1,"byteLength":4}"#, "")).is_err());
        // A tag that is not a boolean is refused, not read as false.
        for tag in ["1", r#""true""#, "null"] {
            let json = document(required, "", "").replace(
                r#"{"byteLength":4}]"#,
                &format!(r#"{{"byteLength":4,"extensions":{{"EXT_meshopt_compression":{{"fallback":{tag}}}}}}}]"#),
            );
            assert!(glb(json).is_err(), "{tag}");
        }
    }

    /// A meshopt `byteOffset` or `filter` that is present but not of its type
    /// is refused rather than read as absent, which would decode other bytes,
    /// or unfiltered ones, and write them back as if they were the data.
    #[test]
    fn meshopt_extension_fields_are_typed_when_present() {
        let bin = meshopt_vertex_stream();
        let parse_with = |field: &str| {
            let json = format!(
                r#"{{"asset":{{"version":"2.0"}},
                "extensionsUsed":["EXT_meshopt_compression"],
                "extensionsRequired":["EXT_meshopt_compression"],
                "buffers":[{{"byteLength":{}}},
                           {{"byteLength":4,"extensions":{{"EXT_meshopt_compression":{{"fallback":true}}}}}}],
                "bufferViews":[{{"buffer":1,"byteLength":4,"byteStride":4,
                    "extensions":{{"EXT_meshopt_compression":{{"buffer":0,"byteLength":{},
                    "byteStride":4,"mode":"ATTRIBUTES","count":1{field}}}}}}}]}}"#,
                bin.len(),
                bin.len()
            );
            let glb =
                build_glb_from_json(json.as_bytes(), &bin, GltfContainerFormat::GlbV2).unwrap();
            parse(&glb, ValidationProfile::Gltf20)
        };
        assert!(parse_with(r#","byteOffset":0,"filter":"NONE""#).is_ok());
        for value in [r#""0""#, "-1", "1.5", "null", "true"] {
            assert!(
                parse_with(&format!(r#","byteOffset":{value}"#)).is_err(),
                "{value}"
            );
        }
        for value in ["1", "null", "true"] {
            assert!(
                parse_with(&format!(r#","filter":{value}"#)).is_err(),
                "{value}"
            );
        }
    }

    /// A view that decodes over a compressed range, its own or another
    /// view's, is refused: the document keeps the extension, so the stream it
    /// overwrote would no longer decode once written back.
    #[test]
    fn meshopt_targets_may_not_overlap_compressed_ranges() {
        let bin = meshopt_vertex_stream();
        let view = |buffer: usize, offset: usize| {
            format!(
                r#"{{"buffer":{buffer},"byteOffset":{offset},"byteLength":4,"byteStride":4,
                "extensions":{{"EXT_meshopt_compression":{{"buffer":0,"byteOffset":0,"byteLength":{},
                "byteStride":4,"mode":"ATTRIBUTES","count":1}}}}}}"#,
                bin.len()
            )
        };
        for (views, refused) in [
            (vec![view(1, 0)], false),
            (vec![view(0, 4)], true),
            (vec![view(1, 0), view(0, bin.len() - 2)], true),
            (vec![view(1, 0), view(0, bin.len())], false),
            (vec![view(1, 0), view(1, 0)], true),
        ] {
            let json = format!(
                r#"{{"asset":{{"version":"2.0"}},
                "extensionsUsed":["EXT_meshopt_compression"],
                "extensionsRequired":["EXT_meshopt_compression"],
                "buffers":[{{"byteLength":{}}},
                           {{"byteLength":4,"extensions":{{"EXT_meshopt_compression":{{"fallback":true}}}}}}],
                "bufferViews":[{}]}}"#,
                bin.len() + 4,
                views.join(",")
            );
            let mut padded = bin.clone();
            padded.resize(bin.len() + 4, 0);
            let glb =
                build_glb_from_json(json.as_bytes(), &padded, GltfContainerFormat::GlbV2).unwrap();
            let result = parse(&glb, ValidationProfile::Gltf20);
            assert_eq!(result.is_err(), refused, "{views:?}");
            if let Err(error) = result {
                assert!(error.to_string().contains("overlap"), "{error}");
            }
        }
    }

    /// The overlap searches answer what a scan of every range answers.
    #[test]
    fn meshopt_source_overlap_agrees_with_a_scan() {
        let ranges: Vec<(usize, usize, usize)> = (0..40)
            .map(|i: usize| (i % 3, (i * 7) % 23, (i * 7) % 23 + i % 5))
            .collect();
        let sources = MeshoptRanges::new(ranges.iter().copied());
        for buffer in 0..4 {
            for start in 0..30 {
                for end in start..32 {
                    let scan = start < end
                        && ranges
                            .iter()
                            .any(|&(b, s, e)| b == buffer && s < e && s < end && start < e);
                    assert_eq!(sources.overlap(buffer, start, end), scan);
                }
            }
        }
        for count in 0..ranges.len() {
            let ranges = &ranges[..count];
            let scan = ranges.iter().enumerate().any(|(at, &(b, s, e))| {
                ranges[..at]
                    .iter()
                    .any(|&(ob, os, oe)| ob == b && s < e && os < oe && s < oe && os < e)
            });
            assert_eq!(
                MeshoptRanges::new(ranges.iter().copied()).any_overlap(),
                scan
            );
        }
    }

    /// gltfpack wrote `KHR_meshopt_compression` before the extension was
    /// ratified under the `EXT_` prefix, and assets carrying that spelling are
    /// still in circulation. The extension object, the bitstream and the
    /// fallback convention are identical, so refusing them refuses a file over
    /// its name: the fallback buffer has no URI, and a reader that does not
    /// recognise the extension sees a buffer it has no reason to accept.
    #[test]
    fn the_pre_ratification_extension_name_decodes_the_same_way() {
        let bin = meshopt_vertex_stream();
        let json = format!(
            r#"{{"asset":{{"version":"2.0"}},
            "extensionsUsed":["KHR_meshopt_compression"],
            "extensionsRequired":["KHR_meshopt_compression"],
            "buffers":[{{"byteLength":{}}},
                       {{"byteLength":4,"extensions":{{"KHR_meshopt_compression":{{"fallback":true}}}}}}],
            "bufferViews":[{{"buffer":1,"byteOffset":0,"byteLength":4,"byteStride":4,
                "extensions":{{"KHR_meshopt_compression":{{"buffer":0,"byteOffset":0,"byteLength":{},
                "byteStride":4,"mode":"ATTRIBUTES","count":1}}}}}}]}}"#,
            bin.len(),
            bin.len()
        );
        let glb = build_glb_from_json(json.as_bytes(), &bin, GltfContainerFormat::GlbV2).unwrap();

        let import = parse(&glb, ValidationProfile::Gltf20).unwrap();

        assert_eq!(import.resources.buffers[1], vec![1, 2, 3, 4]);
    }

    /// GLB output merges the stored buffers into one binary chunk, so a
    /// compressed range that does not start the chunk only survives when the
    /// extension's own offsets are rebased along with the buffer view's; the
    /// fallback buffer it decodes into stays a buffer of its own.
    #[test]
    fn glb_output_rebases_a_meshopt_source_buffer_that_is_not_first() {
        let stream = meshopt_vertex_stream();
        let uri: String = stream
            .iter()
            .map(|byte| format!("%{byte:02X}"))
            .collect::<Vec<_>>()
            .concat();
        let json = format!(
            r#"{{"asset":{{"version":"2.0"}},
            "extensionsUsed":["EXT_meshopt_compression"],
            "extensionsRequired":["EXT_meshopt_compression"],
            "buffers":[{{"byteLength":4,"extensions":{{"EXT_meshopt_compression":{{"fallback":true}}}}}},
                       {{"byteLength":{},"uri":"data:application/octet-stream,{uri}"}}],
            "bufferViews":[{{"buffer":0,"byteOffset":0,"byteLength":4,"byteStride":4,
                "extensions":{{"EXT_meshopt_compression":{{"buffer":1,"byteOffset":0,"byteLength":{},
                "byteStride":4,"mode":"ATTRIBUTES","count":1}}}}}}]}}"#,
            stream.len(),
            stream.len()
        );

        let import = parse(json.as_bytes(), ValidationProfile::Gltf20).unwrap();
        assert_eq!(import.resources.buffers[0], vec![1, 2, 3, 4]);

        let glb = import.to_bytes(crate::OutputFormat::GlbV2).unwrap();
        let reimported = parse(&glb, ValidationProfile::Gltf20).unwrap();

        // The fallback buffer, which the reader decodes into, keeps a buffer
        // of its own and stores nothing; the BIN chunk holds the stream alone.
        assert_eq!(
            reimported.resources.buffers[1],
            [1, 2, 3, 4],
            "the fallback buffer must still decode to the same vertex"
        );
        assert_eq!(reimported.resources.buffers[0], stream);
        let fallback = &reimported.document().as_value()["buffers"][1];
        assert!(fallback.get("uri").is_none());
        assert_eq!(
            fallback["extensions"]["EXT_meshopt_compression"]["fallback"],
            Value::Bool(true)
        );
    }

    /// GLB v3 output of a glTF 2.1 document gives each stored buffer a chunk
    /// and a meshopt fallback buffer none, since the reader decodes it.
    #[test]
    fn glb_v3_stores_no_meshopt_fallback_buffer() {
        let stream = meshopt_vertex_stream();
        let uri: String = stream.iter().map(|byte| format!("%{byte:02X}")).collect();
        let json = format!(
            r#"{{"asset":{{"version":"2.1"}},
            "extensionsUsed":["EXT_meshopt_compression"],
            "extensionsRequired":["EXT_meshopt_compression"],
            "buffers":[{{"byteLength":{},"uri":"data:application/octet-stream,{uri}"}},
                       {{"byteLength":4,"extensions":{{"EXT_meshopt_compression":{{"fallback":true}}}}}}],
            "bufferViews":[{{"buffer":1,"byteOffset":0,"byteLength":4,"byteStride":4,
                "extensions":{{"EXT_meshopt_compression":{{"buffer":0,"byteOffset":0,"byteLength":{},
                "byteStride":4,"mode":"ATTRIBUTES","count":1}}}}}}]}}"#,
            stream.len(),
            stream.len()
        );
        let import = parse(json.as_bytes(), ValidationProfile::Gltf21Draft).unwrap();
        let glb = import.to_bytes(crate::OutputFormat::GlbV3).unwrap();
        assert_eq!(chunks_after_json(&glb), [(BIN, 0, stream.clone())]);
        let reimported = parse(&glb, ValidationProfile::Gltf21Draft).unwrap();
        assert_eq!(reimported.resources.buffers, [stream, vec![1, 2, 3, 4]]);
        assert!(reimported.document().as_value()["buffers"][1]
            .get("chunk")
            .is_none());
        // `.gltf` output writes no file for it either.
        let output = import.to_gltf_output().unwrap();
        assert!(output.resources.is_empty());
        let written = Document::from_json_bytes(&output.json).unwrap();
        assert!(written.as_value()["buffers"][1].get("uri").is_none());
    }

    /// A version 3 rewrite keeps the chunk of another type where it was, and
    /// the buffers in the chunks they named. Companion files replace chunk
    /// references with URIs once that chunk is dropped.
    #[test]
    fn buffers_that_name_glb_chunks_survive_a_rewrite() {
        let json = br#"{"asset":{"version":"2.1"},
            "buffers":[{"byteLength":4,"chunk":2},{"byteLength":4,"chunk":3}]}"#;
        let chunks: [(u32, &[u8]); 4] = [
            (0x4e4f_534a, json),
            (0x1234_5678, &[0xEE; 3]),
            (0x004e_4942, &[1, 2, 3, 4]),
            (0x004e_4942, &[5, 6, 7, 8]),
        ];
        let mut body = Vec::new();
        for (kind, bytes) in chunks {
            body.resize(body.len().next_multiple_of(8), 0);
            body.extend_from_slice(&kind.to_le_bytes());
            body.extend_from_slice(&0u32.to_le_bytes());
            body.extend_from_slice(&(bytes.len() as u64).to_le_bytes());
            body.extend_from_slice(bytes);
        }
        let mut glb = b"glTF".to_vec();
        glb.extend_from_slice(&3u32.to_le_bytes());
        glb.extend_from_slice(&((16 + body.len()) as u64).to_le_bytes());
        glb.extend_from_slice(&body);

        let mut import = parse(&glb, ValidationProfile::Gltf21Draft).unwrap();
        assert_eq!(
            import.resources.buffers,
            [vec![1, 2, 3, 4], vec![5, 6, 7, 8]]
        );

        let rewritten = import.to_bytes(crate::OutputFormat::GlbV3).unwrap();
        let reread = parse(&rewritten, ValidationProfile::Gltf21Draft).unwrap();
        let buffers = &reread.document().as_value()["buffers"];
        assert_eq!(buffers[0]["chunk"].as_u64(), Some(2));
        assert_eq!(buffers[1]["chunk"].as_u64(), Some(3));
        assert_eq!(
            reread.resources.buffers,
            [vec![1, 2, 3, 4], vec![5, 6, 7, 8]]
        );
        let extra = &reread.glb_extra_chunks()[0];
        assert_eq!((extra.index, extra.kind), (1, 0x1234_5678));
        assert_eq!(extra.data, [0xEE; 3]);

        assert!(import.to_gltf_output().is_err());
        import.retain_glb_extra_chunks(|_| false);
        let output = import.to_gltf_output().unwrap();
        let text = String::from_utf8(output.json).unwrap();
        assert!(!text.contains("\"chunk\""), "{text}");
        assert!(text.contains("buffer-0.bin") && text.contains("buffer-1.bin"));
        assert_eq!(output.resources[1].bytes, [5, 6, 7, 8]);
    }

    #[test]
    fn an_optional_extension_keeps_the_stored_fallback_data() {
        // Without `extensionsRequired` the fallback buffer holds real data, so
        // it must still be resolved from its URI rather than zeroed.
        let json = r#"{"asset":{"version":"2.0"},
            "extensionsUsed":["EXT_meshopt_compression"],
            "buffers":[{"byteLength":4,"uri":"data:application/octet-stream;base64,AQIDBA==",
                "extensions":{"EXT_meshopt_compression":{"fallback":true}}}]}"#;

        let import = parse(json.as_bytes(), ValidationProfile::Gltf20).unwrap();

        assert_eq!(import.resources.buffers[0], vec![1, 2, 3, 4]);
    }

    #[cfg(feature = "write")]
    #[test]
    fn materialize_meshopt_in_place_strips_extension_and_orphaned_buffers() {
        for ext_name in [EXT_MESHOPT_COMPRESSION, KHR_MESHOPT_COMPRESSION] {
            let encoded = meshopt_vertex_stream();
            let json = format!(
                r#"{{"asset":{{"version":"2.0"}},
                "extensionsUsed":["{ext_name}"],
                "extensionsRequired":["{ext_name}"],
                "buffers":[{{"byteLength":{}}},
                           {{"byteLength":4,"extensions":{{"{ext_name}":{{"fallback":true}}}}}}],
                "bufferViews":[{{"buffer":1,"byteLength":4,
                    "extensions":{{"{ext_name}":{{"buffer":0,"byteOffset":0,"byteLength":{},
                        "byteStride":4,"count":1,"mode":"ATTRIBUTES"}}}}}}]}}"#,
                encoded.len(),
                encoded.len(),
            );
            let glb = crate::container::build_glb_from_json(
                json.as_bytes(),
                &encoded,
                GltfContainerFormat::GlbV2,
            )
            .unwrap();
            let mut import = parse(&glb, ValidationProfile::Gltf20).unwrap();
            assert!(import.materialize_meshopt_in_place().unwrap());
            // Second call is a no-op.
            assert!(!import.materialize_meshopt_in_place().unwrap());

            let root = import.document().as_value();
            assert!(root.get("extensionsUsed").is_none());
            assert!(root.get("extensionsRequired").is_none());
            assert_eq!(import.resources.buffers.len(), 1);
            assert_eq!(import.resources.buffers[0], vec![1, 2, 3, 4]);
            assert_eq!(root["bufferViews"][0]["buffer"].as_u64(), Some(0));
            assert!(root["bufferViews"][0].get("extensions").is_none());
            assert!(root["buffers"][0].get("extensions").is_none());

            let out_glb = import.to_bytes(crate::OutputFormat::GlbV2).unwrap();
            let reimported = parse(&out_glb, ValidationProfile::Gltf20).unwrap();
            assert_eq!(reimported.resources.buffers[0], vec![1, 2, 3, 4]);
            assert!(reimported
                .document()
                .as_value()
                .get("extensionsRequired")
                .is_none());
        }
    }

    /// Materializing drops the meshopt entries of `extensionsUsed` and
    /// `extensionsRequired`: a unique ID naming a later entry follows it,
    /// and one naming a dropped entry is refused with the import unchanged.
    #[cfg(feature = "write")]
    #[test]
    fn materialize_meshopt_in_place_moves_unique_ids_in_extension_lists() {
        let encoded = meshopt_vertex_stream();
        let import = |unique_ids: &str| {
            let json = format!(
                r#"{{"asset":{{"version":"2.1"}},
                "extensionsUsed":["{EXT_MESHOPT_COMPRESSION}","KHR_mesh_quantization"],
                "extensionsRequired":["{EXT_MESHOPT_COMPRESSION}"],
                "buffers":[{{"byteLength":{}}},
                           {{"byteLength":4,"extensions":{{"{EXT_MESHOPT_COMPRESSION}":{{"fallback":true}}}}}}],
                "bufferViews":[{{"buffer":1,"byteLength":4,
                    "extensions":{{"{EXT_MESHOPT_COMPRESSION}":{{"buffer":0,"byteOffset":0,"byteLength":{},
                        "byteStride":4,"count":1,"mode":"ATTRIBUTES"}}}}}}],
                "uniqueIds":{unique_ids}}}"#,
                encoded.len(),
                encoded.len(),
            );
            let glb = crate::container::build_glb_from_json(
                json.as_bytes(),
                &encoded,
                GltfContainerFormat::GlbV2,
            )
            .unwrap();
            parse(&glb, ValidationProfile::Gltf21Draft).unwrap()
        };
        let mut moved = import(r#"{"quantization":{"pointer":"/extensionsUsed/1"}}"#);
        assert!(moved.materialize_meshopt_in_place().unwrap());
        assert_eq!(
            moved.document().unique_ids().collect::<Vec<_>>(),
            [("quantization", "/extensionsUsed/0")]
        );
        for pointer in ["/extensionsUsed/0", "/extensionsRequired/0"] {
            let mut dropped = import(&format!(r#"{{"meshopt":{{"pointer":"{pointer}"}}}}"#));
            let before = dropped.document().to_json_bytes().unwrap();
            assert!(dropped.materialize_meshopt_in_place().is_err(), "{pointer}");
            assert_eq!(dropped.document().to_json_bytes().unwrap(), before);
        }
    }

    /// Dropping the buffer of the compressed stream renumbers the ones after
    /// it, and a unique ID follows its buffer to the new index; a buffer an ID
    /// names is not dropped at all.
    #[cfg(feature = "write")]
    #[test]
    fn materialize_meshopt_in_place_keeps_what_unique_ids_name() {
        let encoded = meshopt_vertex_stream();
        let materialize = |unique_ids: &str| {
            let json = format!(
                r#"{{"asset":{{"version":"2.1"}},
                "extensionsUsed":["{EXT_MESHOPT_COMPRESSION}"],
                "extensionsRequired":["{EXT_MESHOPT_COMPRESSION}"],
                "buffers":[{{"byteLength":{}}},
                           {{"byteLength":4,"extensions":{{"{EXT_MESHOPT_COMPRESSION}":{{"fallback":true}}}}}}],
                "bufferViews":[{{"buffer":1,"byteLength":4,
                    "extensions":{{"{EXT_MESHOPT_COMPRESSION}":{{"buffer":0,"byteOffset":0,"byteLength":{},
                        "byteStride":4,"count":1,"mode":"ATTRIBUTES"}}}}}}],
                "uniqueIds":{unique_ids}}}"#,
                encoded.len(),
                encoded.len(),
            );
            let glb = crate::container::build_glb_from_json(
                json.as_bytes(),
                &encoded,
                GltfContainerFormat::GlbV2,
            )
            .unwrap();
            let mut import = parse(&glb, ValidationProfile::Gltf21Draft).unwrap();
            assert!(import.materialize_meshopt_in_place().unwrap());
            import
        };

        let import = materialize(r#"{"fallback":{"pointer":"/buffers/1/byteLength"}}"#);
        assert_eq!(import.resources.buffers.len(), 1);
        assert_eq!(import.resources.buffers[0], [1, 2, 3, 4]);
        assert_eq!(
            import.document().unique_ids().collect::<Vec<_>>(),
            [("fallback", "/buffers/0/byteLength")]
        );

        let import = materialize(
            r#"{"stream":{"pointer":"/buffers/0"},"fallback":{"pointer":"/buffers/1"}}"#,
        );
        assert_eq!(import.resources.buffers.len(), 2);
        assert_eq!(import.resources.buffers[1], [1, 2, 3, 4]);
        assert_eq!(
            import.document().unique_ids().collect::<Vec<_>>(),
            [("stream", "/buffers/0"), ("fallback", "/buffers/1")]
        );
    }

    /// Materializing is linear in buffers plus views: a document whose views
    /// each take their stream from a buffer of their own materializes about
    /// as fast as the same views reading one shared buffer.
    #[cfg(feature = "write")]
    #[test]
    fn materialize_meshopt_in_place_is_linear_in_buffers() {
        const N: usize = 2_000;
        let stream = meshopt_vertex_stream();
        let uri: String = stream.iter().map(|byte| format!("%{byte:02X}")).collect();
        let source = format!(
            r#"{{"byteLength":{},"uri":"data:application/octet-stream,{uri}"}}"#,
            stream.len()
        );
        let document = |shared: bool| {
            let views: Vec<String> = (0..N)
                .map(|i| {
                    format!(
                        r#"{{"buffer":{N},"byteOffset":{},"byteLength":4,
                        "extensions":{{"{EXT_MESHOPT_COMPRESSION}":{{"buffer":{},"byteLength":{},
                        "byteStride":4,"count":1,"mode":"ATTRIBUTES"}}}}}}"#,
                        4 * i,
                        if shared { 0 } else { i },
                        stream.len()
                    )
                })
                .collect();
            let json = format!(
                r#"{{"asset":{{"version":"2.0"}},
                "extensionsUsed":["{EXT_MESHOPT_COMPRESSION}"],
                "extensionsRequired":["{EXT_MESHOPT_COMPRESSION}"],
                "buffers":[{},{{"byteLength":{},"extensions":{{"{EXT_MESHOPT_COMPRESSION}":{{"fallback":true}}}}}}],
                "bufferViews":[{}]}}"#,
                vec![source.as_str(); N].join(","),
                4 * N,
                views.join(",")
            );
            parse(json.as_bytes(), ValidationProfile::Gltf20).unwrap()
        };
        let time = |shared: bool| {
            (0..3)
                .map(|_| {
                    let mut import = document(shared);
                    let start = std::time::Instant::now();
                    assert!(import.materialize_meshopt_in_place().unwrap());
                    start.elapsed()
                })
                .min()
                .unwrap()
        };
        let (own, shared) = (time(false), time(true));
        assert!(
            own < shared * 4,
            "{own:?} with a buffer per view, {shared:?} with one"
        );
    }

    /// The compressed range is dead once its view is materialized: a buffer
    /// that also holds live bytes sheds it, and what is left keeps its offset
    /// modulo eight.
    #[cfg(feature = "write")]
    #[test]
    fn materialize_meshopt_in_place_drops_the_compressed_bytes() {
        let mut bin = meshopt_vertex_stream();
        let kept_offset = bin.len().next_multiple_of(8) + 3;
        bin.resize(kept_offset, 0);
        bin.extend_from_slice(b"kept!!");
        let json = format!(
            r#"{{"asset":{{"version":"2.0"}},
            "extensionsUsed":["{EXT_MESHOPT_COMPRESSION}"],
            "extensionsRequired":["{EXT_MESHOPT_COMPRESSION}"],
            "buffers":[{{"byteLength":{}}},
                       {{"byteLength":4,"extensions":{{"{EXT_MESHOPT_COMPRESSION}":{{"fallback":true}}}}}}],
            "bufferViews":[{{"buffer":1,"byteLength":4,
                "extensions":{{"{EXT_MESHOPT_COMPRESSION}":{{"buffer":0,"byteOffset":0,"byteLength":{},
                    "byteStride":4,"count":1,"mode":"ATTRIBUTES"}}}}}},
                {{"buffer":0,"byteOffset":{kept_offset},"byteLength":6}}]}}"#,
            bin.len(),
            meshopt_vertex_stream().len(),
        );
        let glb = crate::container::build_glb_from_json(
            json.as_bytes(),
            &bin,
            GltfContainerFormat::GlbV2,
        )
        .unwrap();
        let mut import = parse(&glb, ValidationProfile::Gltf20).unwrap();
        assert!(import.materialize_meshopt_in_place().unwrap());
        let root = import.document().as_value();
        assert_eq!(root["bufferViews"][1]["byteOffset"].as_u64(), Some(3));
        assert_eq!(root["buffers"][0]["byteLength"].as_u64(), Some(9));
        assert_eq!(import.resources.buffers[0].len(), 9);
        assert_eq!(&import.resources.buffers[0][3..], b"kept!!");
        assert_eq!(import.resources.buffers[1], [1, 2, 3, 4]);

        let reread = parse(
            &import.to_bytes(crate::OutputFormat::GlbV2).unwrap(),
            ValidationProfile::Gltf20,
        )
        .unwrap();
        let view = reread.document().as_value()["bufferViews"][1].clone();
        let buffer = &reread.resources.buffers[view["buffer"].as_u64().unwrap() as usize];
        let start = view["byteOffset"].as_u64().unwrap() as usize;
        assert_eq!(&buffer[start..start + 6], b"kept!!");
    }

    #[cfg(feature = "write")]
    #[test]
    fn materialize_meshopt_in_place_clears_stale_data_uri_for_gltf_export() {
        struct OutputResolver<'a>(&'a [GltfResource]);
        impl ResourceResolver for OutputResolver<'_> {
            fn resolve(&self, uri: &str) -> crate::gltf_error::Result<Vec<u8>> {
                self.0
                    .iter()
                    .find(|resource| resource.uri == uri)
                    .map(|resource| resource.bytes.clone())
                    .ok_or_else(|| crate::GltfError::ExternalResourceDenied(uri.to_owned()))
            }
        }

        let encoded = meshopt_vertex_stream();
        let source_uri: String = encoded
            .iter()
            .map(|byte| format!("%{byte:02X}"))
            .collect::<Vec<_>>()
            .concat();
        let json = format!(
            r#"{{"asset":{{"version":"2.0"}},
            "extensionsUsed":["EXT_meshopt_compression"],
            "extensionsRequired":["EXT_meshopt_compression"],
            "buffers":[{{"byteLength":{},"uri":"data:application/octet-stream,{source_uri}"}},
                       {{"byteLength":4,"uri":"data:application/octet-stream;base64,AAAAAA==",
                         "extensions":{{"EXT_meshopt_compression":{{"fallback":true}}}}}},
                       {{"byteLength":4,"uri":"buffer-0.bin"}}],
            "images":[{{"uri":"buffer-0-1.bin"}}],
            "bufferViews":[{{"buffer":1,"byteLength":4,"byteStride":4,
                "extensions":{{"EXT_meshopt_compression":{{"buffer":0,"byteOffset":0,"byteLength":{},
                    "byteStride":4,"count":1,"mode":"ATTRIBUTES"}}}}}},
                {{"buffer":2,"byteLength":4}}]}}"#,
            encoded.len(),
            encoded.len(),
        );

        let original_resources = [GltfResource {
            uri: "buffer-0.bin".into(),
            bytes: vec![9; 4],
        }];
        let mut import = parse_with_options(
            json.as_bytes(),
            None,
            Some(&OutputResolver(&original_resources)),
            &ResourceLimits::default(),
            &crate::DracoDecodeOptions::default(),
            ValidationProfile::Gltf20,
            &ExtensionRegistry::default(),
        )
        .unwrap();
        assert!(import.materialize_meshopt_in_place().unwrap());
        assert!(import.document().as_value()["buffers"][0]
            .get("uri")
            .is_none());
        assert!(import.to_bytes(crate::OutputFormat::GltfJson).is_err());
        assert!(import.to_bytes(crate::OutputFormat::SameAsInput).is_err());

        let gltf = import.to_gltf_output().unwrap();
        let text = String::from_utf8(gltf.json.clone()).unwrap();
        assert!(!text.contains("AAAAAA=="), "stale data URI leaked: {text}");
        assert_eq!(gltf.resources.len(), 2);
        assert_eq!(gltf.resources[0].uri, "buffer-0-2.bin");
        assert_eq!(gltf.resources[0].bytes, vec![1, 2, 3, 4]);
        assert_eq!(gltf.resources[1].uri, "buffer-0.bin");

        let resolver = OutputResolver(&gltf.resources);
        let reimported = parse_with_options(
            &gltf.json,
            None,
            Some(&resolver),
            &ResourceLimits::default(),
            &crate::DracoDecodeOptions::default(),
            ValidationProfile::Gltf20,
            &ExtensionRegistry::default(),
        )
        .unwrap();
        assert_eq!(
            reimported.resources.buffers,
            vec![vec![1, 2, 3, 4], vec![9; 4]]
        );

        let glb = import.to_bytes(crate::OutputFormat::GlbV2).unwrap();
        let binary = parse(&glb, ValidationProfile::Gltf20).unwrap();
        assert_eq!(
            binary.resources.buffers,
            vec![vec![1, 2, 3, 4, 0, 0, 0, 0, 9, 9, 9, 9]]
        );

        // Equivalent relative paths (`./`, percent-encoding, `sub/../`, and
        // uppercase on case-insensitive filesystems) must also prevent filename
        // collisions while keeping original image URIs verbatim in JSON.
        let equiv_json = format!(
            r#"{{"asset":{{"version":"2.0"}},
            "extensionsUsed":["EXT_meshopt_compression"],
            "extensionsRequired":["EXT_meshopt_compression"],
            "buffers":[{{"byteLength":{},"uri":"data:application/octet-stream,{source_uri}"}},
                       {{"byteLength":4,"uri":"data:application/octet-stream;base64,AAAAAA==",
                         "extensions":{{"EXT_meshopt_compression":{{"fallback":true}}}}}}],
            "images":[
                {{"uri":"./buffer-0.bin"}},
                {{"uri":"%62uffer-0-1.bin"}},
                {{"uri":"sub/../BUFFER-0-2.BIN"}}
            ],
            "bufferViews":[{{"buffer":1,"byteLength":4,"byteStride":4,
                "extensions":{{"EXT_meshopt_compression":{{"buffer":0,"byteOffset":0,"byteLength":{},
                    "byteStride":4,"count":1,"mode":"ATTRIBUTES"}}}}}}]}}"#,
            encoded.len(),
            encoded.len(),
        );
        let mut equiv_import = parse(equiv_json.as_bytes(), ValidationProfile::Gltf20).unwrap();
        assert!(equiv_import.materialize_meshopt_in_place().unwrap());
        let equiv_out = equiv_import.to_gltf_output().unwrap();
        assert_eq!(equiv_out.resources.len(), 1);
        assert_eq!(equiv_out.resources[0].uri, "buffer-0-3.bin");
        let equiv_doc = Document::from_json_bytes(&equiv_out.json).unwrap();
        let out_images = equiv_doc.as_value()["images"].as_array().unwrap();
        assert_eq!(out_images[0]["uri"].as_str(), Some("./buffer-0.bin"));
        assert_eq!(out_images[1]["uri"].as_str(), Some("%62uffer-0-1.bin"));
        assert_eq!(out_images[2]["uri"].as_str(), Some("sub/../BUFFER-0-2.BIN"));
    }

    #[cfg(feature = "write")]
    #[test]
    fn materialize_meshopt_in_place_preserves_buffer_indices_with_unknown_extension() {
        let encoded = meshopt_vertex_stream();
        let source_uri: String = encoded
            .iter()
            .map(|byte| format!("%{byte:02X}"))
            .collect::<Vec<_>>()
            .concat();
        let json = format!(
            r#"{{"asset":{{"version":"2.0"}},
            "extensionsUsed":["EXT_meshopt_compression","VENDOR_blob"],
            "extensionsRequired":["EXT_meshopt_compression"],
            "extensions":{{"VENDOR_blob":{{"buffer":1}}}},
            "buffers":[{{"byteLength":{},"uri":"data:application/octet-stream,{source_uri}"}},
                       {{"byteLength":4,"uri":"data:application/octet-stream;base64,AAAAAA==",
                         "extensions":{{"EXT_meshopt_compression":{{"fallback":true}}}}}}],
            "bufferViews":[{{"buffer":1,"byteLength":4,"byteStride":4,
                "extensions":{{"EXT_meshopt_compression":{{"buffer":0,"byteOffset":0,"byteLength":{},
                    "byteStride":4,"count":1,"mode":"ATTRIBUTES"}}}}}}]}}"#,
            encoded.len(),
            encoded.len(),
        );

        let mut import = parse(json.as_bytes(), ValidationProfile::Gltf20).unwrap();
        assert_eq!(import.resources.buffers[0].len(), encoded.len());
        assert!(import.materialize_meshopt_in_place().unwrap());

        assert_eq!(import.resources.buffers.len(), 2);
        assert_eq!(import.resources.buffers[0].len(), encoded.len());
        assert_eq!(import.resources.buffers[1], vec![1, 2, 3, 4]);

        let root = import.document().as_value();
        assert_eq!(root["bufferViews"][0]["buffer"].as_u64(), Some(1));
        assert!(root["buffers"][1].get("uri").is_none());
        assert_eq!(
            root["extensions"]["VENDOR_blob"]["buffer"].as_u64(),
            Some(1)
        );
        assert_eq!(root["extensionsUsed"].as_array().map(|a| a.len()), Some(1));
        assert_eq!(root["extensionsUsed"][0].as_str(), Some("VENDOR_blob"));
        assert!(root.get("extensionsRequired").is_none());
        for format in [crate::OutputFormat::GlbV2, crate::OutputFormat::GlbV3] {
            assert!(matches!(
                import.to_bytes(format),
                Err(Error::Extension(message)) if message.contains("cannot merge buffers safely")
            ));
        }
        let gltf = import.to_gltf_output().unwrap();
        let output = Document::from_json_bytes(&gltf.json).unwrap();
        assert_eq!(output.buffers().len(), 2);
        assert_eq!(
            output.as_value()["extensions"]["VENDOR_blob"]["buffer"].as_u64(),
            Some(1)
        );

        // Even when an extension has opted into buffer consolidation, an
        // extension attached directly to the compressed meshopt source buffer
        // must not be dropped along with that buffer object.
        let on_source_buffer = format!(
            r#"{{"asset":{{"version":"2.0"}},
            "extensionsUsed":["EXT_meshopt_compression","VENDOR_buffer_tag"],
            "extensionsRequired":["EXT_meshopt_compression"],
            "buffers":[{{"byteLength":{},"uri":"data:application/octet-stream,{source_uri}",
                         "extensions":{{"VENDOR_buffer_tag":{{"flag":true}}}}}},
                       {{"byteLength":4,"uri":"data:application/octet-stream;base64,AAAAAA==",
                         "extensions":{{"EXT_meshopt_compression":{{"fallback":true}}}}}}],
            "bufferViews":[{{"buffer":1,"byteLength":4,"byteStride":4,
                "extensions":{{"EXT_meshopt_compression":{{"buffer":0,"byteOffset":0,"byteLength":{},
                    "byteStride":4,"count":1,"mode":"ATTRIBUTES"}}}}}}]}}"#,
            encoded.len(),
            encoded.len(),
        );
        let mut registry = ExtensionRegistry::default();
        registry
            .register(crate::BinaryFreeExtension("VENDOR_buffer_tag"))
            .unwrap();
        let mut import = parse_with_options(
            on_source_buffer.as_bytes(),
            None,
            None,
            &ResourceLimits::default(),
            &crate::DracoDecodeOptions::default(),
            ValidationProfile::Gltf20,
            &registry,
        )
        .unwrap();
        assert!(import.materialize_meshopt_in_place().unwrap());
        assert_eq!(import.resources.buffers.len(), 2);
        assert_eq!(
            import.document().as_value()["buffers"][0]["extensions"]["VENDOR_buffer_tag"]["flag"],
            Value::Bool(true)
        );
        assert_eq!(import.resources.buffers[1], vec![1, 2, 3, 4]);
    }

    /// A `.bin` file on disk does not hold what was appended to its buffer, so
    /// JSON-only output must not keep pointing at it.
    #[cfg(feature = "write")]
    #[test]
    fn embed_images_in_place_detaches_a_grown_external_buffer() {
        struct FileResolver;
        impl ResourceResolver for FileResolver {
            fn resolve(&self, uri: &str) -> crate::gltf_error::Result<Vec<u8>> {
                match uri {
                    "scene.bin" => Ok(vec![1, 2, 3, 4]),
                    "albedo.png" => Ok(b"\x89PNG\r\n\x1a\nPNGDATA".to_vec()),
                    other => Err(crate::GltfError::ExternalResourceDenied(other.to_owned())),
                }
            }
        }

        let json = br#"{"asset":{"version":"2.0"},
            "buffers":[{"byteLength":4,"uri":"scene.bin"}],
            "bufferViews":[{"buffer":0,"byteLength":4}],
            "images":[{"uri":"albedo.png"}]}"#;
        let mut import = parse_with_options(
            json,
            None,
            Some(&FileResolver),
            &ResourceLimits::default(),
            &crate::DracoDecodeOptions::default(),
            ValidationProfile::Gltf20,
            &ExtensionRegistry::default(),
        )
        .unwrap();
        assert_eq!(
            import
                .embed_images_in_place(Some(&FileResolver), &ResourceLimits::default())
                .unwrap(),
            1
        );
        assert!(import.document().as_value()["buffers"][0]
            .get("uri")
            .is_none());
        assert!(import.to_bytes(crate::OutputFormat::GltfJson).is_err());

        let gltf = import.to_gltf_output().unwrap();
        assert_eq!(gltf.resources.len(), 1);
        assert_eq!(gltf.resources[0].uri, "buffer-0.bin");
        assert_eq!(&gltf.resources[0].bytes[..4], &[1, 2, 3, 4]);
        assert_eq!(&gltf.resources[0].bytes[4..], b"\x89PNG\r\n\x1a\nPNGDATA");
    }

    #[cfg(feature = "write")]
    #[test]
    fn embed_images_in_place_packs_external_and_data_uri_images_into_glb() {
        struct MapResolver;
        impl ResourceResolver for MapResolver {
            fn resolve(&self, uri: &str) -> crate::gltf_error::Result<Vec<u8>> {
                match uri {
                    "albedo.png" => Ok(b"\x89PNG\r\n\x1a\nPNGDATA".to_vec()),
                    other => Err(crate::GltfError::ExternalResourceDenied(other.to_owned())),
                }
            }
        }

        let json = br#"{"asset":{"version":"2.0"},
            "buffers":[{"byteLength":4,"uri":"data:application/octet-stream;base64,AQIDBA=="}],
            "bufferViews":[{"buffer":0,"byteLength":4}],
            "images":[
                {"uri":"albedo.png"},
                {"uri":"data:image/jpeg;base64,/9j/AA=="}
            ]}"#;
        let mut import = parse(json, ValidationProfile::Gltf20).unwrap();
        let embedded = import
            .embed_images_in_place(Some(&MapResolver), &ResourceLimits::default())
            .unwrap();
        assert_eq!(embedded, 2);
        // Second call embeds nothing.
        assert_eq!(
            import
                .embed_images_in_place(Some(&MapResolver), &ResourceLimits::default())
                .unwrap(),
            0
        );

        let root = import.document().as_value();
        assert!(root["images"][0].get("uri").is_none());
        assert_eq!(root["images"][0]["mimeType"].as_str(), Some("image/png"));
        assert_eq!(root["images"][0]["bufferView"].as_u64(), Some(1));
        assert!(root["images"][1].get("uri").is_none());
        assert_eq!(root["images"][1]["mimeType"].as_str(), Some("image/jpeg"));
        assert_eq!(root["images"][1]["bufferView"].as_u64(), Some(2));
        // Appended to the one buffer there was, whose `data:` URI no longer
        // holds it.
        assert_eq!(import.resources.buffers.len(), 1);
        assert_eq!(root["buffers"].as_array().map(<[Value]>::len), Some(1));
        assert!(root["buffers"][0].get("uri").is_none());
        assert_eq!(
            root["buffers"][0]["byteLength"].as_u64(),
            Some(import.resources.buffers[0].len() as u64)
        );
        assert_eq!(root["bufferViews"][1]["byteOffset"].as_u64(), Some(4));

        let glb = import.to_bytes(crate::OutputFormat::GlbV2).unwrap();
        let reread = parse(&glb, ValidationProfile::Gltf20).unwrap();
        let read_view = |idx: usize| {
            let v = &reread.document().as_value()["bufferViews"][idx];
            let buf = v["buffer"].as_u64().unwrap() as usize;
            let off = v.get("byteOffset").and_then(Value::as_u64).unwrap_or(0) as usize;
            let len = v["byteLength"].as_u64().unwrap() as usize;
            &reread.resources.buffers[buf][off..off + len]
        };
        assert_eq!(read_view(0), &[1, 2, 3, 4]);
        assert_eq!(read_view(1), b"\x89PNG\r\n\x1a\nPNGDATA");
        assert_eq!(read_view(2), &[0xFF, 0xD8, 0xFF, 0x00]);

        // Exact quota accounting and pre-read forwarding to `resolve_with_limit`:
        // 1) A single image equal to `max_total_buffer_bytes` with empty initial
        //    buffers has 0 alignment padding and succeeds.
        // 2) For subsequent images, the exact alignment padding (`0..=3`) is
        //    subtracted and `min(max_resource_bytes, remaining_total)` is
        //    forwarded to `resolve_with_limit` before reading.
        struct QuotaProbeResolver {
            seen_limits: std::cell::RefCell<Vec<Option<usize>>>,
        }
        impl ResourceResolver for QuotaProbeResolver {
            fn resolve(&self, _uri: &str) -> crate::gltf_error::Result<Vec<u8>> {
                unreachable!("embed_images_in_place must call resolve_with_limit")
            }
            fn resolve_with_limit(
                &self,
                uri: &str,
                max_bytes: Option<usize>,
            ) -> crate::gltf_error::Result<Vec<u8>> {
                self.seen_limits.borrow_mut().push(max_bytes);
                let data = match uri {
                    "exact15.png" => b"\x89PNG\r\n\x1a\n1234567".to_vec(), // 15 bytes
                    "second8.png" => b"\x89PNG\r\n\x1a\n".to_vec(),        // 8 bytes
                    other => {
                        return Err(crate::GltfError::ExternalResourceDenied(other.to_owned()))
                    }
                };
                if max_bytes.is_some_and(|limit| data.len() > limit) {
                    return Err(crate::GltfError::ResourceLimitExceeded(uri.to_owned()));
                }
                Ok(data)
            }
        }

        let single_exact = br#"{"asset":{"version":"2.0"},"images":[{"uri":"exact15.png"}]}"#;
        let probe = QuotaProbeResolver {
            seen_limits: std::cell::RefCell::new(Vec::new()),
        };
        let mut exact_import = parse(single_exact, ValidationProfile::Gltf20).unwrap();
        assert_eq!(
            exact_import
                .embed_images_in_place(
                    Some(&probe),
                    &ResourceLimits {
                        max_resource_bytes: None,
                        max_total_buffer_bytes: Some(15),
                        ..ResourceLimits::default()
                    },
                )
                .unwrap(),
            1
        );
        assert_eq!(*probe.seen_limits.borrow(), vec![Some(15)]);
        assert_eq!(exact_import.resources.buffers[0].len(), 15);

        // Two images: 15 bytes + 1 byte alignment padding + 8 bytes = 24 bytes.
        let two_images =
            br#"{"asset":{"version":"2.0"},"images":[{"uri":"exact15.png"},{"uri":"second8.png"}]}"#;
        let probe_ok = QuotaProbeResolver {
            seen_limits: std::cell::RefCell::new(Vec::new()),
        };
        let mut two_import = parse(two_images, ValidationProfile::Gltf20).unwrap();
        assert_eq!(
            two_import
                .embed_images_in_place(
                    Some(&probe_ok),
                    &ResourceLimits {
                        max_resource_bytes: Some(20),
                        max_total_buffer_bytes: Some(24),
                        ..ResourceLimits::default()
                    },
                )
                .unwrap(),
            2
        );
        // First image sees min(20, 24) = 20; second sees min(20, 24 - (15 + 1)) = 8.
        assert_eq!(*probe_ok.seen_limits.borrow(), vec![Some(20), Some(8)]);
        assert_eq!(two_import.resources.buffers[0].len(), 24);

        // With total limit 23, the second image receives `Some(7)` and fails inside
        // `resolve_with_limit` before being accepted, leaving `Import` unchanged.
        let probe_fail = QuotaProbeResolver {
            seen_limits: std::cell::RefCell::new(Vec::new()),
        };
        let mut fail_import = parse(two_images, ValidationProfile::Gltf20).unwrap();
        assert!(fail_import
            .embed_images_in_place(
                Some(&probe_fail),
                &ResourceLimits {
                    max_resource_bytes: Some(20),
                    max_total_buffer_bytes: Some(23),
                    ..ResourceLimits::default()
                },
            )
            .is_err());
        assert_eq!(*probe_fail.seen_limits.borrow(), vec![Some(20), Some(7)]);
        assert!(fail_import.resources.buffers.is_empty());
    }

    #[test]
    fn glb_export_requires_opt_in_for_unknown_extensions_when_merging_buffers() {
        let harmless = br#"{"asset":{"version":"2.0"},
            "extensionsUsed":["KHR_materials_unlit","VENDOR_metadata"],
            "extensions":{"VENDOR_metadata":{"tag":7}},
            "materials":[{"extensions":{"KHR_materials_unlit":{}}}],
            "buffers":[
                {"byteLength":4,"uri":"data:application/octet-stream;base64,AQIDBA=="},
                {"byteLength":4,"uri":"data:application/octet-stream;base64,BQYHCA=="}
            ],
            "bufferViews":[
                {"buffer":0,"byteLength":4},
                {"buffer":1,"byteLength":4}
            ]}"#;
        let import = parse(harmless, ValidationProfile::Gltf20).unwrap();
        assert!(matches!(
            import.to_bytes(crate::OutputFormat::GlbV2),
            Err(Error::Extension(message))
                if message.contains("cannot merge buffers safely")
                    && message.contains("VENDOR_metadata")
        ));

        // `allows_binary_transform` alone does NOT imply GLB buffer
        // consolidation safety, because GLB consolidation rebases `bufferViews`
        // without invoking `remap_binary_references`.
        struct TransformOnlyVendor;
        impl crate::ExtensionHandler for TransformOnlyVendor {
            fn name(&self) -> &'static str {
                "VENDOR_metadata"
            }
            fn allows_binary_transform(&self) -> bool {
                true
            }
        }
        let mut transform_only_registry = ExtensionRegistry::default();
        transform_only_registry
            .register(TransformOnlyVendor)
            .unwrap();
        assert!(!transform_only_registry.allows_glb_buffer_consolidation("VENDOR_metadata"));
        let import = parse_with_options(
            harmless,
            None,
            None,
            &ResourceLimits::default(),
            &crate::DracoDecodeOptions::default(),
            ValidationProfile::Gltf20,
            &transform_only_registry,
        )
        .unwrap();
        assert!(import.to_bytes(crate::OutputFormat::GlbV2).is_err());

        let mut registry = ExtensionRegistry::default();
        registry
            .register(crate::BinaryFreeExtension("VENDOR_metadata"))
            .unwrap();
        assert!(registry.allows_glb_buffer_consolidation("VENDOR_metadata"));
        assert!(registry.allows_glb_buffer_consolidation(crate::KHR_DRACO_MESH_COMPRESSION));
        let import = parse_with_options(
            harmless,
            None,
            None,
            &ResourceLimits::default(),
            &crate::DracoDecodeOptions::default(),
            ValidationProfile::Gltf20,
            &registry,
        )
        .unwrap();
        let glb = import.to_bytes(crate::OutputFormat::GlbV2).unwrap();
        let reread = parse(&glb, ValidationProfile::Gltf20).unwrap();
        assert_eq!(
            reread.resources.buffers,
            vec![vec![1, 2, 3, 4, 0, 0, 0, 0, 5, 6, 7, 8]]
        );
        assert_eq!(
            reread.document().as_value()["extensions"]["VENDOR_metadata"]["tag"].as_u64(),
            Some(7)
        );

        // Built-in Gaussian splat Draco extension is also allowed across all
        // feature sets when merging multiple buffers into GLB.
        assert!(extension_supports_buffer_reindexing(
            crate::extensions::SPLAT_DRACO,
            &ExtensionRegistry::default()
        ));
        #[cfg(any(
            not(feature = "strict-validation"),
            feature = "draco-point-cloud-decode"
        ))]
        {
            let splat_multi = br#"{"asset":{"version":"2.0"},
                "extensionsUsed":["KHR_gaussian_splatting","TEST_gaussian_splatting_compression_draco"],
                "extensionsRequired":["KHR_gaussian_splatting","TEST_gaussian_splatting_compression_draco"],
                "buffers":[
                    {"byteLength":4,"uri":"data:application/octet-stream;base64,AQIDBA=="},
                    {"byteLength":4,"uri":"data:application/octet-stream;base64,BQYHCA=="}
                ],
                "bufferViews":[
                    {"buffer":0,"byteLength":4},
                    {"buffer":1,"byteLength":4}
                ],
                "accessors":[
                    {"componentType":5126,"count":1,"type":"VEC3","min":[0,0,0],"max":[0,0,0]},
                    {"componentType":5126,"count":1,"type":"VEC4"},
                    {"componentType":5126,"count":1,"type":"VEC3"},
                    {"componentType":5126,"count":1,"type":"SCALAR"},
                    {"componentType":5126,"count":1,"type":"VEC3"}
                ],
                "meshes":[{"primitives":[{"mode":0,"attributes":{
                    "POSITION":0,
                    "KHR_gaussian_splatting:ROTATION":1,
                    "KHR_gaussian_splatting:SCALE":2,
                    "KHR_gaussian_splatting:OPACITY":3,
                    "KHR_gaussian_splatting:SH_DEGREE_0_COEF_0":4
                },"extensions":{"KHR_gaussian_splatting":{
                    "extensions":{"TEST_gaussian_splatting_compression_draco":{"bufferView":1,"attributes":{
                        "POSITION":0,
                        "KHR_gaussian_splatting:ROTATION":1,
                        "KHR_gaussian_splatting:SCALE":2,
                        "KHR_gaussian_splatting:OPACITY":3,
                        "KHR_gaussian_splatting:SH_DEGREE_0_COEF_0":4
                    }}}
                }}}]}]}"#;
            let import = parse(splat_multi, ValidationProfile::Gltf20).unwrap();
            let glb = import.to_bytes(crate::OutputFormat::GlbV2).unwrap();
            let reread = parse(&glb, ValidationProfile::Gltf20).unwrap();
            assert_eq!(
                reread.resources.buffers,
                vec![vec![1, 2, 3, 4, 0, 0, 0, 0, 5, 6, 7, 8]]
            );
        }

        let buffer_ref = br#"{"asset":{"version":"2.0"},
            "extensionsUsed":["VENDOR_blob"],
            "extensions":{"VENDOR_blob":{"nested":{"bufferIndex":1}}},
            "buffers":[
                {"byteLength":4,"uri":"data:application/octet-stream;base64,AQIDBA=="},
                {"byteLength":4,"uri":"data:application/octet-stream;base64,BQYHCA=="}
            ],
            "bufferViews":[{"buffer":0,"byteLength":4}]}"#;
        let import = parse(buffer_ref, ValidationProfile::Gltf20).unwrap();
        assert!(matches!(
            import.to_bytes(crate::OutputFormat::GlbV2),
            Err(Error::Extension(message))
                if message.contains("cannot merge buffers safely")
                    && message.contains("VENDOR_blob")
        ));

        let on_buffer = br#"{"asset":{"version":"2.0"},
            "extensionsUsed":["VENDOR_buffer_tag"],
            "buffers":[
                {"byteLength":4,"uri":"data:application/octet-stream;base64,AQIDBA==","extensions":{"VENDOR_buffer_tag":{"flag":true}}},
                {"byteLength":4,"uri":"data:application/octet-stream;base64,BQYHCA=="}
            ],
            "bufferViews":[{"buffer":0,"byteLength":4}]}"#;
        let import = parse(on_buffer, ValidationProfile::Gltf20).unwrap();
        assert!(matches!(
            import.to_bytes(crate::OutputFormat::GlbV2),
            Err(Error::Extension(message))
                if message.contains("cannot merge buffers safely")
                    && message.contains("VENDOR_buffer_tag")
        ));
    }

    /// The caller's opt-in covers an extension that only *might* address a
    /// buffer, and names it; it does not cover a loss the merge would
    /// certainly cause.
    #[test]
    fn glb_export_merges_unverified_extensions_on_request_and_names_them() {
        let allow = crate::ExportOptions {
            allow_unverified_extensions: true,
        };
        let two_buffers = |extensions: &str, used: &str, first_buffer_extensions: &str| {
            format!(
                r#"{{"asset":{{"version":"2.0"}},"extensionsUsed":[{used}],{extensions}
                "materials":[{{"extensions":{{"VENDOR_b":{{}},"VENDOR_a":{{}}}}}}],
                "buffers":[
                    {{"byteLength":4,"uri":"data:application/octet-stream;base64,AQIDBA=="{first_buffer_extensions}}},
                    {{"byteLength":4,"uri":"data:application/octet-stream;base64,BQYHCA=="}}
                ],
                "bufferViews":[{{"buffer":0,"byteLength":4}},{{"buffer":1,"byteLength":4}}]}}"#
            )
        };

        let json = two_buffers(
            r#""extensions":{"VENDOR_a":{"buffer":1}},"#,
            r#""VENDOR_a","VENDOR_b""#,
            "",
        );
        let import = parse(json.as_bytes(), ValidationProfile::Gltf20).unwrap();
        assert!(import.to_bytes(crate::OutputFormat::GlbV2).is_err());
        let export = import
            .to_bytes_with_options(crate::OutputFormat::GlbV2, &allow)
            .unwrap();
        // Each name once, in the order the walk meets it.
        assert_eq!(export.unverified_extensions.len(), 2);
        assert!(export
            .unverified_extensions
            .contains(&"VENDOR_a".to_owned()));
        assert!(export
            .unverified_extensions
            .contains(&"VENDOR_b".to_owned()));
        let reread = parse(&export.bytes, ValidationProfile::Gltf20).unwrap();
        assert_eq!(
            reread.resources.buffers,
            [vec![1, 2, 3, 4, 0, 0, 0, 0, 5, 6, 7, 8]]
        );

        // A single buffer merges nothing, so there is nothing to vouch for.
        let single = br#"{"asset":{"version":"2.0"},"extensionsUsed":["VENDOR_a"],
            "extensions":{"VENDOR_a":{}},
            "buffers":[{"byteLength":4,"uri":"data:application/octet-stream;base64,AQIDBA=="}]}"#;
        let import = parse(single, ValidationProfile::Gltf20).unwrap();
        let export = import
            .to_bytes_with_options(crate::OutputFormat::GlbV2, &allow)
            .unwrap();
        assert!(export.unverified_extensions.is_empty());

        // An extension on a buffer object would be dropped with it.
        let json = two_buffers(
            "",
            r#""VENDOR_a","VENDOR_b","VENDOR_buffer_tag""#,
            r#","extensions":{"VENDOR_buffer_tag":{}}"#,
        );
        let import = parse(json.as_bytes(), ValidationProfile::Gltf20).unwrap();
        assert!(matches!(
            import.to_bytes_with_options(crate::OutputFormat::GlbV2, &allow),
            Err(Error::Extension(message)) if message.contains("VENDOR_buffer_tag")
        ));
    }

    /// glTF 2.1 lets each buffer name its own GLB chunk, so a version 3
    /// container needs no merge: indices, offsets and every buffer object's
    /// members stay as they were, whatever extensions the document carries.
    #[test]
    fn glb_v3_keeps_each_buffer_of_a_2_1_document_in_its_own_chunk() {
        let json = br#"{"asset":{"version":"2.1"},
            "extensionsUsed":["VENDOR_a","VENDOR_buffer_tag"],
            "extensions":{"VENDOR_a":{"buffer":1}},
            "buffers":[
                {"byteLength":3,"uri":"data:application/octet-stream;base64,AQID","name":"first"},
                {"byteLength":5,"uri":"data:application/octet-stream;base64,BAUGBwg=",
                    "extensions":{"VENDOR_buffer_tag":{"flag":true}}},
                {"byteLength":2,"uri":"data:application/octet-stream;base64,CQo="}
            ],
            "bufferViews":[
                {"buffer":0,"byteLength":3},
                {"buffer":1,"byteOffset":1,"byteLength":4},
                {"buffer":2,"byteLength":2}
            ]}"#;
        let import = parse(json, ValidationProfile::Gltf21Draft).unwrap();
        assert!(import.to_bytes(crate::OutputFormat::GlbV2).is_err());
        let glb = import.to_bytes(crate::OutputFormat::GlbV3).unwrap();

        let reader = crate::container::GlbRangeReader::open(std::io::Cursor::new(&glb)).unwrap();
        let chunks = &reader.layout().chunks;
        assert_eq!(chunks.len(), 4);
        assert!(chunks.iter().all(|chunk| chunk.offset % 8 == 0));

        let reread = parse(&glb, ValidationProfile::Gltf21Draft).unwrap();
        assert_eq!(
            reread.resources.buffers,
            [vec![1, 2, 3], vec![4, 5, 6, 7, 8], vec![9, 10]]
        );
        let root = reread.document().as_value();
        for index in 0..3 {
            assert_eq!(
                root["buffers"][index]["chunk"].as_u64(),
                Some(index as u64 + 1)
            );
            assert!(root["buffers"][index].get("uri").is_none());
        }
        assert_eq!(root["buffers"][0]["name"].as_str(), Some("first"));
        assert_eq!(
            root["buffers"][1]["extensions"]["VENDOR_buffer_tag"]["flag"],
            Value::Bool(true)
        );
        assert_eq!(root["bufferViews"][1]["buffer"].as_u64(), Some(1));
        assert_eq!(root["bufferViews"][1]["byteOffset"].as_u64(), Some(1));
        assert_eq!(root["extensions"]["VENDOR_a"]["buffer"].as_u64(), Some(1));

        // A 2.0 document has no `buffer.chunk`, so version 3 merges as before.
        let json_2_0 = br#"{"asset":{"version":"2.0"},
            "buffers":[
                {"byteLength":3,"uri":"data:application/octet-stream;base64,AQID"},
                {"byteLength":2,"uri":"data:application/octet-stream;base64,CQo="}
            ]}"#;
        let import = parse(json_2_0, ValidationProfile::Gltf20).unwrap();
        let glb = import.to_bytes(crate::OutputFormat::GlbV3).unwrap();
        let reread = parse(&glb, ValidationProfile::Gltf20).unwrap();
        assert_eq!(
            reread.resources.buffers,
            [vec![1, 2, 3, 0, 0, 0, 0, 0, 9, 10]]
        );
    }

    const XTRA: u32 = u32::from_le_bytes(*b"XTRA");
    const BIN: u32 = 0x004e_4942;

    fn chunk(kind: u32, encoding: u32, data: &[u8]) -> GlbChunkOut<'_> {
        GlbChunkOut {
            kind,
            encoding,
            data,
        }
    }

    /// `(kind, encoding, payload)` of every chunk after the JSON chunk.
    fn chunks_after_json(glb: &[u8]) -> Vec<(u32, u32, Vec<u8>)> {
        let mut reader = crate::container::GlbRangeReader::open(std::io::Cursor::new(glb)).unwrap();
        let layout = reader.layout().chunks.clone();
        layout[1..]
            .iter()
            .map(|descriptor| {
                let data = if descriptor.encoding == 0 {
                    reader.read_chunk(*descriptor, None).unwrap()
                } else {
                    let start = descriptor.offset as usize;
                    glb[start..start + descriptor.length as usize].to_vec()
                };
                (descriptor.kind, descriptor.encoding, data)
            })
            .collect()
    }

    /// Chunks an extension added to a GLB v3 keep their index, type, encoding
    /// and bytes, and the buffers' BIN chunks fit around them.
    #[test]
    fn glb_v3_keeps_extra_chunks_at_their_indices() {
        let json = br#"{"asset":{"version":"2.1"},
            "buffers":[{"byteLength":4,"chunk":1},{"byteLength":2,"chunk":3}],
            "bufferViews":[{"buffer":0,"byteLength":4},{"buffer":1,"byteLength":2}]}"#;
        let source = crate::container::build_glb_chunks(
            json,
            &[
                chunk(BIN, 0, &[1, 2, 3, 4]),
                chunk(XTRA, 0, b"extension data"),
                chunk(BIN, 0, &[5, 6]),
                chunk(BIN, 0, &[7, 7, 7]),
                chunk(XTRA, 9, b"encoded"),
            ],
            GltfContainerFormat::GlbV3,
        )
        .unwrap();
        let mut import = parse(&source, ValidationProfile::Gltf21Draft).unwrap();
        let extras: Vec<usize> = import.glb_extra_chunks().iter().map(|c| c.index).collect();
        assert_eq!(extras, [2, 4, 5], "an unnamed BIN chunk is an extra too");

        let expected = vec![
            (BIN, 0, vec![1, 2, 3, 4]),
            (XTRA, 0, b"extension data".to_vec()),
            (BIN, 0, vec![5, 6]),
            (BIN, 0, vec![7, 7, 7]),
            (XTRA, 9, b"encoded".to_vec()),
        ];
        let glb = import.to_bytes(crate::OutputFormat::GlbV3).unwrap();
        assert_eq!(chunks_after_json(&glb), expected);
        let reread = parse(&glb, ValidationProfile::Gltf21Draft).unwrap();
        assert_eq!(reread.resources.buffers, [vec![1, 2, 3, 4], vec![5, 6]]);
        assert_eq!(reread.glb_extra_chunks(), import.glb_extra_chunks());

        // A third buffer takes the first free index past the extras.
        import.resources.buffers.push(vec![8]);
        let root = import.document_mut().as_value_mut();
        root["buffers"]
            .as_array_mut()
            .unwrap()
            .push(Value::object([("byteLength", Value::from(1usize))]));
        let glb = import.to_bytes(crate::OutputFormat::GlbV3).unwrap();
        let mut expected = expected;
        expected.push((BIN, 0, vec![8]));
        assert_eq!(chunks_after_json(&glb), expected);
        let reread = parse(&glb, ValidationProfile::Gltf21Draft).unwrap();
        assert_eq!(
            reread.document().as_value()["buffers"][2]["chunk"].as_u64(),
            Some(6)
        );

        // `.gltf` has nowhere to put them, and says so until they are dropped.
        assert!(import.to_bytes(crate::OutputFormat::GltfJson).is_err());
        assert!(import.to_gltf_output().is_err());
        // Version 2 has no encodings and one BIN chunk.
        assert!(import.to_bytes(crate::OutputFormat::GlbV2).is_err());
        assert_eq!(import.retain_glb_extra_chunks(|_| false).len(), 3);
        assert!(import.to_gltf_output().is_ok());
    }

    /// Version 2 writes chunks of other types after the BIN chunk, in order,
    /// and version 3 keeps them at those indices around the merged buffer.
    #[test]
    fn glb_v2_extra_chunks_follow_the_bin_chunk() {
        let json = br#"{"asset":{"version":"2.0"},
            "buffers":[{"byteLength":4},
                {"byteLength":2,"uri":"data:application/octet-stream;base64,BQY="}],
            "bufferViews":[{"buffer":0,"byteLength":4},{"buffer":1,"byteLength":2}]}"#;
        let source = crate::container::build_glb_chunks(
            json,
            &[chunk(BIN, 0, &[1, 2, 3, 4]), chunk(XTRA, 0, b"tail")],
            GltfContainerFormat::GlbV2,
        )
        .unwrap();
        let import = parse(&source, ValidationProfile::Gltf20).unwrap();
        assert_eq!(import.glb_extra_chunks().len(), 1);
        let export = import
            .to_bytes_with_options(crate::OutputFormat::GlbV2, &crate::ExportOptions::default())
            .unwrap();
        assert!(export.moved_glb_chunks.is_empty());
        for format in [crate::OutputFormat::GlbV2, crate::OutputFormat::GlbV3] {
            let glb = import.to_bytes(format).unwrap();
            assert_eq!(
                chunks_after_json(&glb),
                [
                    (
                        BIN,
                        0,
                        vec![1, 2, 3, 4, 0, 0, 0, 0, 5, 6, 0, 0][..if format
                            == crate::OutputFormat::GlbV2
                        {
                            12
                        } else {
                            10
                        }]
                            .to_vec()
                    ),
                    (XTRA, 0, b"tail".to_vec()),
                ],
                "{format:?}"
            );
        }

        // A glTF 2.0 document finds its buffer only at chunk 1, so an extra
        // chunk there moves, in version 3 as in version 2.
        let blocked = crate::container::build_glb_chunks(
            br#"{"asset":{"version":"2.0"},
                "buffers":[{"byteLength":1,"uri":"data:application/octet-stream;base64,AQ=="}]}"#,
            &[chunk(XTRA, 0, b"head")],
            GltfContainerFormat::GlbV3,
        )
        .unwrap();
        let import = parse(&blocked, ValidationProfile::Gltf20).unwrap();
        let export = import
            .to_bytes_with_options(crate::OutputFormat::GlbV3, &crate::ExportOptions::default())
            .unwrap();
        assert_eq!(export.moved_glb_chunks, [(1, 2)]);
        // Version 2 takes it, behind the BIN chunk, and says it moved.
        let export = import
            .to_bytes_with_options(crate::OutputFormat::GlbV2, &crate::ExportOptions::default())
            .unwrap();
        assert_eq!(export.moved_glb_chunks, [(1, 2)]);
    }

    #[test]
    fn glb_export_preserves_metadata_on_a_single_buffer() {
        let json = br#"{"asset":{"version":"2.1"},
            "extensionsUsed":["VENDOR_buffer_tag"],
            "buffers":[{"byteLength":4,"name":"geometry",
                "uri":"data:application/octet-stream;base64,AQIDBA==",
                "extensions":{"VENDOR_buffer_tag":{"flag":true}},
                "extras":{"tag":7}}],
            "bufferViews":[{"buffer":0,"byteLength":4}]}"#;
        let import = parse(json, ValidationProfile::Gltf21Draft).unwrap();
        for format in [crate::OutputFormat::GlbV2, crate::OutputFormat::GlbV3] {
            let glb = import.to_bytes(format).unwrap();
            let reread = parse(&glb, ValidationProfile::Gltf21Draft).unwrap();
            assert_eq!(reread.resources.buffers, [vec![1, 2, 3, 4]]);
            let buffer = &reread.document().as_value()["buffers"][0];
            assert_eq!(buffer["name"].as_str(), Some("geometry"));
            assert_eq!(buffer["extras"]["tag"].as_u64(), Some(7));
            assert_eq!(
                buffer["extensions"]["VENDOR_buffer_tag"]["flag"],
                Value::Bool(true)
            );
            assert!(buffer.get("uri").is_none());
            assert_eq!(buffer["chunk"].as_u64(), Some(1));
        }
    }

    #[cfg(feature = "write")]
    #[test]
    fn embed_images_in_place_exports_glb_with_unregistered_extension() {
        // Embedding into the existing buffer leaves nothing to merge, so an
        // extension GLB export cannot vouch for does not block it.
        let json = br#"{"asset":{"version":"2.0"},
            "extensionsUsed":["VENDOR_metadata"],
            "extensions":{"VENDOR_metadata":{"author":"test"}},
            "buffers":[{"byteLength":4,"uri":"data:application/octet-stream;base64,AQIDBA=="}],
            "bufferViews":[{"buffer":0,"byteLength":4}],
            "images":[{"uri":"data:image/jpeg;base64,/9j/AA=="}]}"#;
        let mut import = parse(json, ValidationProfile::Gltf20).unwrap();
        assert_eq!(
            import
                .embed_images_in_place(None, &ResourceLimits::default())
                .unwrap(),
            1
        );
        let glb = import.to_bytes(crate::OutputFormat::GlbV2).unwrap();
        let reread = parse(&glb, ValidationProfile::Gltf20).unwrap();
        assert_eq!(
            reread.document().as_value()["extensions"]["VENDOR_metadata"]["author"].as_str(),
            Some("test")
        );
    }

    #[cfg(feature = "write")]
    #[test]
    fn embed_images_in_place_adds_a_buffer_when_the_first_one_has_an_extension() {
        let json = br#"{"asset":{"version":"2.0"},
            "extensionsUsed":["VENDOR_buffer_tag"],
            "buffers":[{"byteLength":4,"uri":"data:application/octet-stream;base64,AQIDBA==",
                "extensions":{"VENDOR_buffer_tag":{"flag":true}}}],
            "bufferViews":[{"buffer":0,"byteLength":4}],
            "images":[{"uri":"data:image/jpeg;base64,/9j/AA=="}]}"#;
        let mut import = parse(json, ValidationProfile::Gltf20).unwrap();
        import
            .embed_images_in_place(None, &ResourceLimits::default())
            .unwrap();
        let root = import.document().as_value();
        assert_eq!(
            import.resources.buffers,
            [vec![1, 2, 3, 4], vec![0xFF, 0xD8, 0xFF, 0]]
        );
        assert!(root["buffers"][0]["uri"].as_str().is_some());
        assert_eq!(root["bufferViews"][1]["buffer"].as_u64(), Some(1));
        assert_eq!(root["bufferViews"][1]["byteOffset"].as_u64(), Some(0));
    }

    /// Images that share a URI share one embedded copy of its bytes, and
    /// each keeps the type it declares.
    #[cfg(feature = "write")]
    #[test]
    fn embed_images_in_place_embeds_a_shared_uri_once() {
        let json = br#"{"asset":{"version":"2.0"},
            "images":[
                {"uri":"data:image/jpeg;base64,/9j/AA=="},
                {"uri":"data:image/png;base64,iVBORw0KGgo="},
                {"uri":"data:image/jpeg;base64,/9j/AA==","mimeType":"image/jpeg"}
            ]}"#;
        let mut import = parse(json, ValidationProfile::Gltf20).unwrap();
        assert_eq!(
            import
                .embed_images_in_place(None, &ResourceLimits::default())
                .unwrap(),
            3
        );
        let root = import.document().as_value();
        assert_eq!(root["bufferViews"].as_array().map(<[Value]>::len), Some(2));
        assert_eq!(root["images"][0]["bufferView"].as_u64(), Some(0));
        assert_eq!(root["images"][1]["bufferView"].as_u64(), Some(1));
        assert_eq!(root["images"][2]["bufferView"].as_u64(), Some(0));
        assert_eq!(root["images"][0]["mimeType"].as_str(), Some("image/jpeg"));
        assert_eq!(root["images"][2]["mimeType"].as_str(), Some("image/jpeg"));
        // Four bytes of JPEG and eight of PNG, nothing twice.
        assert_eq!(
            import.resources.buffers,
            [{
                let mut bytes = vec![0xff, 0xd8, 0xff, 0x00];
                bytes.extend_from_slice(b"\x89PNG\r\n\x1a\n");
                bytes
            }]
        );
    }

    /// An image that cannot be embedded leaves the import as it was, the
    /// buffer an earlier image grew included.
    #[cfg(feature = "write")]
    #[test]
    fn embed_images_in_place_rolls_back_on_failure() {
        // The final check fails after every image is embedded: a unique ID
        // names the `uri` embedding removes. Buffer 0 either grows or, with
        // an extension on it, is joined by a new buffer; both are undone.
        for extension in ["", r#","extensions":{"VENDOR_tag":{}}"#] {
            let json = format!(
                r#"{{"asset":{{"version":"2.1"}},
                "buffers":[{{"byteLength":4,"uri":"data:application/octet-stream;base64,AQIDBA=="{extension}}}],
                "images":[{{"uri":"data:image/jpeg;base64,/9j/AA=="}},{{"uri":"data:image/png;base64,iVBORw=="}}],
                "uniqueIds":{{"image":{{"pointer":"/images/1/uri"}}}}}}"#
            );
            let mut import = parse(json.as_bytes(), ValidationProfile::Gltf21Draft).unwrap();
            let before = import.document().as_value().clone();
            assert!(import
                .embed_images_in_place(None, &ResourceLimits::default())
                .is_err());
            assert_eq!(import.document().as_value(), &before);
            assert_eq!(import.resources.buffers, [vec![1, 2, 3, 4]]);
        }
    }

    /// Materializing fails at the final check when a unique ID names the
    /// `uri` the materialized buffer loses; the document comes back whole and
    /// no buffer changed.
    #[cfg(feature = "write")]
    #[test]
    fn materialize_meshopt_in_place_rolls_back_on_failure() {
        let encoded = meshopt_vertex_stream();
        let json = format!(
            r#"{{"asset":{{"version":"2.1"}},
            "extensionsUsed":["{EXT_MESHOPT_COMPRESSION}"],
            "extensionsRequired":["{EXT_MESHOPT_COMPRESSION}"],
            "buffers":[{{"byteLength":{}}},
                       {{"byteLength":4,"uri":"data:application/octet-stream;base64,AAAAAA==",
                         "extensions":{{"{EXT_MESHOPT_COMPRESSION}":{{"fallback":true}}}}}}],
            "bufferViews":[{{"buffer":1,"byteLength":4,
                "extensions":{{"{EXT_MESHOPT_COMPRESSION}":{{"buffer":0,"byteOffset":0,"byteLength":{},
                    "byteStride":4,"count":1,"mode":"ATTRIBUTES"}}}}}}],
            "uniqueIds":{{"source":{{"pointer":"/buffers/1/uri"}}}}}}"#,
            encoded.len(),
            encoded.len(),
        );
        let glb = crate::container::build_glb_from_json(
            json.as_bytes(),
            &encoded,
            GltfContainerFormat::GlbV2,
        )
        .unwrap();
        let mut import = parse(&glb, ValidationProfile::Gltf21Draft).unwrap();
        let document = import.document().as_value().clone();
        let buffers = import.resources.buffers.clone();
        assert!(import.materialize_meshopt_in_place().is_err());
        assert_eq!(import.document().as_value(), &document);
        assert_eq!(import.resources.buffers, buffers);
    }

    #[cfg(feature = "write")]
    #[test]
    fn embed_images_in_place_takes_mime_type_from_the_signature() {
        // A `data:` URI labelled `application/octet-stream` holding a PNG: the
        // label is no image media type, the bytes say what the image is.
        let json = br#"{"asset":{"version":"2.0"},
            "images":[
                {"uri":"data:application/octet-stream;base64,iVBORw0KGgo="},
                {"uri":"data:image/webp;base64,AAAA"},
                {"uri":"data:application/octet-stream;base64,AAAA"}
            ]}"#;
        let mut import = parse(json, ValidationProfile::Gltf20).unwrap();
        // The third is neither signed nor labelled as an image.
        assert!(matches!(
            import.embed_images_in_place(None, &ResourceLimits::default()),
            Err(Error::Extension(message)) if message.contains("images[2]")
        ));
        let json = br#"{"asset":{"version":"2.0"},
            "images":[
                {"uri":"data:application/octet-stream;base64,iVBORw0KGgo="},
                {"uri":"data:image/webp;base64,AAAA"}
            ]}"#;
        let mut import = parse(json, ValidationProfile::Gltf20).unwrap();
        import
            .embed_images_in_place(None, &ResourceLimits::default())
            .unwrap();
        let images = &import.document().as_value()["images"];
        assert_eq!(images[0]["mimeType"].as_str(), Some("image/png"));
        assert_eq!(images[1]["mimeType"].as_str(), Some("image/webp"));

        // A label counts only as a type `images[].mimeType` may hold, in any
        // case, and is written in its canonical form.
        let json = br#"{"asset":{"version":"2.0"},
            "images":[{"uri":"data:image/gif;base64,AAAA"}]}"#;
        let mut import = parse(json, ValidationProfile::Gltf20).unwrap();
        assert!(import
            .embed_images_in_place(None, &ResourceLimits::default())
            .is_err());
        let json = br#"{"asset":{"version":"2.0"},
            "images":[{"uri":"data:IMAGE/PNG;base64,AAAA"}]}"#;
        let mut import = parse(json, ValidationProfile::Gltf20).unwrap();
        import
            .embed_images_in_place(None, &ResourceLimits::default())
            .unwrap();
        assert_eq!(
            import.document().as_value()["images"][0]["mimeType"].as_str(),
            Some("image/png")
        );
    }

    /// glTF 2.1 lets a buffer name a chunk of any type, such as a second JSON
    /// chunk holding an embedded asset: the buffer is written back in a chunk
    /// of that type, and a JSON chunk no buffer names is kept like any other.
    #[test]
    fn glb_v3_buffers_keep_the_type_of_their_chunk() {
        const JSON: u32 = 0x4e4f_534a;
        let json = br#"{"asset":{"version":"2.1"},
            "buffers":[{"byteLength":4,"chunk":1},{"byteLength":7,"chunk":2},
                {"byteLength":3,"chunk":4}],
            "bufferViews":[{"buffer":0,"byteLength":4},{"buffer":1,"byteLength":7},
                {"buffer":2,"byteLength":3}]}"#;
        let source = crate::container::build_glb_chunks(
            json,
            &[
                chunk(BIN, 0, &[1, 2, 3, 4]),
                chunk(JSON, 0, br#"{"a":1}"#),
                chunk(JSON, 0, br#"{"loose":true}"#),
                chunk(XTRA, 0, &[9, 9, 9]),
            ],
            GltfContainerFormat::GlbV3,
        )
        .unwrap();
        let mut import = parse(&source, ValidationProfile::Gltf21Draft).unwrap();
        assert_eq!(
            import
                .glb_extra_chunks()
                .iter()
                .map(|c| c.index)
                .collect::<Vec<_>>(),
            [3]
        );
        let expected = vec![
            (BIN, 0, vec![1, 2, 3, 4]),
            (JSON, 0, br#"{"a":1}"#.to_vec()),
            (JSON, 0, br#"{"loose":true}"#.to_vec()),
            (XTRA, 0, vec![9, 9, 9]),
        ];
        let glb = import.to_bytes(crate::OutputFormat::GlbV3).unwrap();
        assert_eq!(chunks_after_json(&glb), expected);
        let reread = parse(&glb, ValidationProfile::Gltf21Draft).unwrap();
        assert_eq!(reread.resources.buffers, import.resources.buffers);
        assert_eq!(reread.glb_extra_chunks(), import.glb_extra_chunks());

        // A buffer that holds only a prefix of a JSON chunk gets BIN: the
        // prefix is no JSON document.
        let mut prefix = import.clone();
        prefix.document_mut().as_value_mut()["buffers"][1]["byteLength"] = Value::from(5usize);
        prefix.resources.buffers[1].truncate(5);
        let glb = prefix.to_bytes(crate::OutputFormat::GlbV3).unwrap();
        assert_eq!(chunks_after_json(&glb)[1], (BIN, 0, br#"{"a":"#.to_vec()));

        // GLB v2 has one JSON chunk, so the loose one does not fit it.
        assert!(!import.glb_extra_chunks()[0].fits_glb_v2());
        assert!(import.to_bytes(crate::OutputFormat::GlbV2).is_err());
        import.retain_glb_extra_chunks(|_| false);
        // Nor has it room for buffer chunks of three types side by side.
        assert!(import.to_bytes(crate::OutputFormat::GlbV2).is_err());
    }

    /// Bytes appended to a buffer are no longer its chunk's, so the buffer
    /// leaves it and gets a BIN chunk of its own.
    #[cfg(feature = "write")]
    #[test]
    fn embed_images_in_place_moves_a_grown_buffer_out_of_its_chunk() {
        let json = br#"{"asset":{"version":"2.1"},
            "buffers":[{"byteLength":3,"chunk":1}],
            "bufferViews":[{"buffer":0,"byteLength":3}],
            "images":[{"uri":"data:image/png;base64,iVBORw0KGgo="}]}"#;
        let source = crate::container::build_glb_chunks(
            json,
            &[chunk(XTRA, 0, &[5, 6, 7])],
            GltfContainerFormat::GlbV3,
        )
        .unwrap();
        let mut import = parse(&source, ValidationProfile::Gltf21Draft).unwrap();
        import
            .embed_images_in_place(None, &ResourceLimits::default())
            .unwrap();
        assert!(import.document().as_value()["buffers"][0]
            .get("chunk")
            .is_none());
        let glb = import.to_bytes(crate::OutputFormat::GlbV3).unwrap();
        assert_eq!(chunks_after_json(&glb)[0].0, BIN);
    }

    /// GLB v3 lets chunks precede the document's JSON chunk. A rewrite keeps
    /// the JSON chunk where it was, so the chunks before it keep their
    /// indices, and puts a buffer it has to place after it.
    #[test]
    fn glb_v3_keeps_the_json_chunk_where_it_was() {
        const JSON: u32 = 0x4e4f_534a;
        let json = br#"{"asset":{"version":"2.1"},
            "buffers":[{"byteLength":4,"chunk":3}],
            "bufferViews":[{"buffer":0,"byteLength":4}]}"#;
        let source = crate::container::build_glb(
            &[
                chunk(XTRA, 0, b"lead"),
                chunk(XTRA, 0, b"next"),
                chunk(JSON, 0, json),
                chunk(BIN, 0, &[1, 2, 3, 4]),
            ],
            GltfContainerFormat::GlbV3,
        )
        .unwrap();
        let kinds = |glb: &[u8]| -> Vec<u32> {
            crate::container::GlbRangeReader::open(std::io::Cursor::new(glb))
                .unwrap()
                .layout()
                .chunks
                .iter()
                .map(|chunk| chunk.kind)
                .collect()
        };
        let mut import = parse(&source, ValidationProfile::Gltf21Draft).unwrap();
        assert_eq!(import.glb_extra_chunks().len(), 2);
        let glb = import.to_bytes(crate::OutputFormat::GlbV3).unwrap();
        assert_eq!(kinds(&glb), [XTRA, XTRA, JSON, BIN]);
        let reread = parse(&glb, ValidationProfile::Gltf21Draft).unwrap();
        assert_eq!(reread.resources.buffers, [vec![1, 2, 3, 4]]);
        assert_eq!(reread.glb_extra_chunks(), import.glb_extra_chunks());

        // Binary chunks are recommended after the JSON chunk: with the chunk
        // before it dropped, the JSON chunk moves up behind the one kept
        // rather than leave a filler in front of it, and a second buffer
        // goes after it.
        import.retain_glb_extra_chunks(|chunk| chunk.index == 0);
        let mut alone = import.clone();
        import.resources.buffers.push(vec![5]);
        import.document_mut().as_value_mut()["buffers"]
            .as_array_mut()
            .unwrap()
            .push(Value::object([("byteLength", Value::from(1usize))]));
        let glb = import.to_bytes(crate::OutputFormat::GlbV3).unwrap();
        assert_eq!(kinds(&glb), [XTRA, JSON, BIN, BIN]);
        let reread = parse(&glb, ValidationProfile::Gltf21Draft).unwrap();
        assert_eq!(reread.resources.buffers, [vec![1, 2, 3, 4], vec![5]]);
        assert_eq!(
            reread.document().as_value()["buffers"][1]["chunk"].as_u64(),
            Some(2)
        );
        // With nothing kept before it, the JSON chunk is first again.
        alone.retain_glb_extra_chunks(|_| false);
        let glb = alone.to_bytes(crate::OutputFormat::GlbV3).unwrap();
        assert_eq!(kinds(&glb), [JSON, BIN]);
        let reread = parse(&glb, ValidationProfile::Gltf21Draft).unwrap();
        assert_eq!(reread.resources.buffers, [vec![1, 2, 3, 4]]);

        // A glTF 2.0 document finds its buffer only behind a JSON chunk 0, so
        // a chunk that led its JSON moves behind the buffer, as version 2
        // output would move it, and the output says so.
        let json_2_0 = br#"{"asset":{"version":"2.0"},
            "buffers":[{"byteLength":1,"uri":"data:application/octet-stream;base64,AQ=="}]}"#;
        let source = crate::container::build_glb(
            &[chunk(XTRA, 0, b"lead"), chunk(JSON, 0, json_2_0)],
            GltfContainerFormat::GlbV3,
        )
        .unwrap();
        let import = parse(&source, ValidationProfile::Gltf20).unwrap();
        let output = import
            .to_bytes_with_options(crate::OutputFormat::GlbV3, &crate::ExportOptions::default())
            .unwrap();
        assert_eq!(kinds(&output.bytes), [JSON, BIN, XTRA]);
        assert_eq!(output.moved_glb_chunks, [(0, 2)]);
        let reread = parse(&output.bytes, ValidationProfile::Gltf20).unwrap();
        assert_eq!(reread.resources.buffers, [vec![1]]);
        assert_eq!(reread.glb_extra_chunks()[0].data, b"lead");
    }

    /// glTF 2.1 buffers should name their chunk, so GLB v2 output of a 2.1
    /// document names chunk 1; a 2.0 document has no `chunk` to write.
    #[test]
    fn glb_v2_output_names_the_chunk_of_a_2_1_buffer() {
        let chunk_of = |version: &str, profile| {
            let json = format!(
                r#"{{"asset":{{"version":"{version}"}},"buffers":[{{"byteLength":1,"uri":"data:application/octet-stream;base64,AQ=="}}]}}"#
            );
            let import = parse(json.as_bytes(), profile).unwrap();
            let glb = import.to_bytes(crate::OutputFormat::GlbV2).unwrap();
            let reread = parse(&glb, profile).unwrap();
            assert_eq!(reread.resources.buffers, [vec![1]]);
            reread.document().as_value()["buffers"][0]["chunk"].as_u64()
        };
        assert_eq!(chunk_of("2.1", ValidationProfile::Gltf21Draft), Some(1));
        // A later minor version keeps 2.1's properties.
        assert_eq!(chunk_of("2.2", ValidationProfile::Gltf21Draft), Some(1));
        assert_eq!(chunk_of("2.0", ValidationProfile::Gltf20), None);
    }

    /// glTF 2.1 aligns an accessor to its component size, so merging buffers
    /// starts each on eight: with 8-byte components, and with any other, since
    /// a view only an extension reads may hold some the document does not name.
    #[test]
    fn glb_buffer_merge_starts_each_buffer_on_eight() {
        let offset_of_second = |component: u32| {
            let json = format!(
                r#"{{"asset":{{"version":"2.1"}},"buffers":[{{"byteLength":4,"uri":"data:application/octet-stream;base64,AAAAAA=="}},{{"byteLength":8,"uri":"data:application/octet-stream;base64,AAAAAAAA8D8="}}],"bufferViews":[{{"buffer":1,"byteLength":8}}],"accessors":[{{"bufferView":0,"componentType":{component},"count":1,"type":"SCALAR"}}]}}"#
            );
            let import = parse(json.as_bytes(), ValidationProfile::Gltf21Draft).unwrap();
            let glb = import.to_bytes(crate::OutputFormat::GlbV2).unwrap();
            let reread = parse(&glb, ValidationProfile::Gltf21Draft).unwrap();
            reread.document().as_value()["bufferViews"][0]["byteOffset"]
                .as_u64()
                .unwrap_or(0)
        };
        assert_eq!(offset_of_second(5130), 8);
        assert_eq!(offset_of_second(5126), 8);
    }

    /// GLB output folds every buffer into the first and moves the bytes of a
    /// `uri` into a chunk; a unique ID naming either would name nothing in
    /// the file, so the write refuses instead of producing one that does not
    /// load.
    #[test]
    fn glb_output_refuses_to_drop_what_a_unique_id_names() {
        let write = |pointer: &str, format| {
            let json = format!(
                r#"{{"asset":{{"version":"2.1"}},"buffers":[{{"byteLength":4,"uri":"data:application/octet-stream;base64,AAAAAA=="}},{{"byteLength":4,"uri":"data:application/octet-stream;base64,AQEBAQ=="}}],"uniqueIds":{{"id":{{"pointer":"{pointer}"}}}}}}"#
            );
            let import = parse(json.as_bytes(), ValidationProfile::Gltf21Draft).unwrap();
            import.to_bytes(format)
        };
        assert!(write("/buffers/1", crate::OutputFormat::GlbV2).is_err());
        assert!(write("/buffers/0/uri", crate::OutputFormat::GlbV3).is_err());
        assert!(write("/buffers/1/uri", crate::OutputFormat::GlbV2).is_err());
        for format in [crate::OutputFormat::GlbV2, crate::OutputFormat::GlbV3] {
            let glb = write("/buffers/0", format).unwrap();
            let reread = parse(&glb, ValidationProfile::Gltf21Draft).unwrap();
            assert!(reread.document().unique_id("id").is_some());
        }
    }

    /// GLB v2 holds the merged buffers in one chunk, which keeps the type of
    /// the chunks a glTF 2.1 document's buffers named where they agree; two
    /// types it cannot keep apart, so it refuses rather than lose one.
    #[test]
    fn glb_v2_keeps_the_type_of_a_buffer_chunk() {
        let json = br#"{"asset":{"version":"2.1"},
            "buffers":[{"byteLength":4,"chunk":1}],
            "bufferViews":[{"buffer":0,"byteLength":4}]}"#;
        let source = crate::container::build_glb_chunks(
            json,
            &[chunk(XTRA, 0, b"xtra")],
            GltfContainerFormat::GlbV3,
        )
        .unwrap();
        let import = parse(&source, ValidationProfile::Gltf21Draft).unwrap();
        let glb = import.to_bytes(crate::OutputFormat::GlbV2).unwrap();
        assert_eq!(chunks_after_json(&glb), [(XTRA, 0, b"xtra".to_vec())]);
        let reread = parse(&glb, ValidationProfile::Gltf21Draft).unwrap();
        assert_eq!(reread.resources.buffers, [b"xtra".to_vec()]);

        let json = br#"{"asset":{"version":"2.1"},
            "buffers":[{"byteLength":4,"chunk":1},{"byteLength":4,"chunk":2}],
            "bufferViews":[{"buffer":0,"byteLength":4},{"buffer":1,"byteLength":4}]}"#;
        let source = crate::container::build_glb_chunks(
            json,
            &[chunk(XTRA, 0, b"xtra"), chunk(BIN, 0, b"bin!")],
            GltfContainerFormat::GlbV3,
        )
        .unwrap();
        let import = parse(&source, ValidationProfile::Gltf21Draft).unwrap();
        assert!(import.to_bytes(crate::OutputFormat::GlbV2).is_err());
        import.to_bytes(crate::OutputFormat::GlbV3).unwrap();
    }

    /// GLB v2 pads a chunk to four bytes, so a version 3 extra chunk of
    /// another length would change on the way: it does not fit.
    #[test]
    fn glb_v2_does_not_take_an_extra_chunk_it_would_pad() {
        const JSON: u32 = 0x4e4f_534a;
        let json = br#"{"asset":{"version":"2.1"}}"#;
        let source = |data: &'static [u8]| {
            crate::container::build_glb(
                &[chunk(JSON, 0, json), chunk(XTRA, 0, data)],
                GltfContainerFormat::GlbV3,
            )
            .unwrap()
        };
        let odd = parse(&source(b"odd"), ValidationProfile::Gltf21Draft).unwrap();
        assert!(!odd.glb_extra_chunks()[0].fits_glb_v2());
        assert!(odd.to_bytes(crate::OutputFormat::GlbV2).is_err());
        let even = parse(&source(b"four"), ValidationProfile::Gltf21Draft).unwrap();
        assert!(even.glb_extra_chunks()[0].fits_glb_v2());
        assert!(even.to_bytes(crate::OutputFormat::GlbV2).is_ok());
    }

    /// `buffer.chunk` is glTF 2.1: a 2.0 document's buffer 0 reads chunk 1
    /// whatever its unknown `chunk` property says.
    #[test]
    fn glb_chunk_property_is_read_only_in_a_2_1_document() {
        const JSON: u32 = 0x4e4f_534a;
        let source = |version: &str| {
            let json = format!(
                r#"{{"asset":{{"version":"{version}"}},"buffers":[{{"byteLength":4,"chunk":2}}]}}"#
            );
            crate::container::build_glb(
                &[
                    chunk(JSON, 0, json.as_bytes()),
                    chunk(BIN, 0, b"one!"),
                    chunk(BIN, 0, b"two!"),
                ],
                GltfContainerFormat::GlbV3,
            )
            .unwrap()
        };
        let v20 = parse(&source("2.0"), ValidationProfile::Gltf20).unwrap();
        assert_eq!(v20.resources.buffers, [b"one!".to_vec()]);
        let v21 = parse(&source("2.1"), ValidationProfile::Gltf21Draft).unwrap();
        assert_eq!(v21.resources.buffers, [b"two!".to_vec()]);
    }

    /// Each chunk no buffer holds costs a record in memory however empty it
    /// is, and that counts against the total quota with the payloads.
    #[test]
    fn empty_glb_chunks_count_against_the_total_quota() {
        const JSON: u32 = 0x4e4f_534a;
        let glb = |count: usize| {
            let mut chunks = vec![chunk(JSON, 0, br#"{"asset":{"version":"2.0"}}"#)];
            chunks.extend((0..count).map(|_| chunk(XTRA, 0, b"")));
            crate::container::build_glb(&chunks, GltfContainerFormat::GlbV2).unwrap()
        };
        let parse_limited = |bytes: &[u8]| {
            parse_with_options(
                bytes,
                None,
                None,
                &ResourceLimits {
                    max_total_buffer_bytes: Some(1000),
                    ..ResourceLimits::default()
                },
                &crate::DracoDecodeOptions::default(),
                ValidationProfile::Gltf20,
                &ExtensionRegistry::default(),
            )
        };
        assert_eq!(parse_limited(&glb(3)).unwrap().glb_extra_chunks().len(), 3);
        assert!(parse_limited(&glb(100)).is_err());
    }

    /// Buffer 0 without `uri` or `chunk` reads chunk 1 only behind a JSON
    /// chunk 0; elsewhere that chunk is nobody's, so it is kept as an extra
    /// rather than dropped.
    #[test]
    fn glb_v3_keeps_chunk_1_that_buffer_0_does_not_read() {
        const JSON: u32 = 0x4e4f_534a;
        let json = format!(
            r#"{{"asset":{{"version":"2.1"}},"extensionsUsed":["{EXT_MESHOPT_COMPRESSION}"],"buffers":[{{"byteLength":4,"extensions":{{"{EXT_MESHOPT_COMPRESSION}":{{"fallback":true}}}}}}]}}"#
        );
        let glb = crate::container::build_glb(
            &[
                chunk(XTRA, 0, b"xtra"),
                chunk(BIN, 0, b"data"),
                chunk(JSON, 0, json.as_bytes()),
            ],
            GltfContainerFormat::GlbV3,
        )
        .unwrap();
        let import = parse(&glb, ValidationProfile::Gltf21Draft).unwrap();
        assert_eq!(
            import
                .glb_extra_chunks()
                .iter()
                .map(|extra| (extra.index, extra.data.as_slice()))
                .collect::<Vec<_>>(),
            [(0, &b"xtra"[..]), (1, &b"data"[..])]
        );
    }

    /// A GLB v2 file whose BIN chunk no buffer reads loads, and writes back
    /// as GLB v2 with that chunk where it was.
    /// A byte order mark, which a reader may ignore, and NUL padding of the
    /// JSON chunk are read past and left out of the output.
    #[test]
    fn json_after_a_byte_order_mark_and_before_nul_padding_is_read() {
        const JSON: u32 = 0x4e4f_534a;
        let text = b"\xEF\xBB\xBF{\"asset\":{\"version\":\"2.0\"}}\0\0\0";
        let glb = crate::container::build_glb(
            &[chunk(JSON, 0, &text[..]), chunk(BIN, 0, b"data")],
            GltfContainerFormat::GlbV2,
        )
        .unwrap();
        let import = parse(&glb, ValidationProfile::Gltf20).unwrap();
        let output = import.to_bytes(crate::OutputFormat::GlbV2).unwrap();
        let (json, _) = crate::container::parse_glb_json_and_bin(&output).unwrap();
        assert!(
            json.starts_with(b"{"),
            "{:?}",
            String::from_utf8_lossy(json)
        );
        assert!(!json.contains(&0));
    }

    #[test]
    fn glb_v2_without_buffers_keeps_its_bin_chunk() {
        const JSON: u32 = 0x4e4f_534a;
        let glb = crate::container::build_glb(
            &[
                chunk(JSON, 0, br#"{"asset":{"version":"2.0"}}"#),
                chunk(BIN, 0, b"data"),
                chunk(XTRA, 0, b"xtra"),
            ],
            GltfContainerFormat::GlbV2,
        )
        .unwrap();
        let import = parse(&glb, ValidationProfile::Gltf20).unwrap();
        let output = import
            .to_bytes_with_options(crate::OutputFormat::GlbV2, &crate::ExportOptions::default())
            .unwrap();
        assert!(output.moved_glb_chunks.is_empty());
        let reread = parse(&output.bytes, ValidationProfile::Gltf20).unwrap();
        assert_eq!(
            reread
                .glb_extra_chunks()
                .iter()
                .map(|extra| (extra.index, extra.data.as_slice()))
                .collect::<Vec<_>>(),
            [(1, &b"data"[..]), (2, &b"xtra"[..])]
        );
    }

    /// The chunk a 2.1 buffer names may be of any type, in GLB v2 as in v3,
    /// and the chunk it holds is not kept a second time as an extra.
    #[test]
    fn glb_v2_buffer_reads_a_chunk_of_any_type() {
        const JSON: u32 = 0x4e4f_534a;
        let json = br#"{"asset":{"version":"2.1"},"buffers":[{"byteLength":4,"chunk":2}]}"#;
        let glb = crate::container::build_glb(
            &[
                chunk(JSON, 0, json),
                chunk(BIN, 0, b"bin!"),
                chunk(XTRA, 0, b"xtra"),
            ],
            GltfContainerFormat::GlbV2,
        )
        .unwrap();
        let import = parse(&glb, ValidationProfile::Gltf21Draft).unwrap();
        assert_eq!(import.resources.buffers, [b"xtra".to_vec()]);
        assert_eq!(
            import
                .glb_extra_chunks()
                .iter()
                .map(|extra| extra.index)
                .collect::<Vec<_>>(),
            [1]
        );
    }

    /// Merging buffers into one BIN chunk keeps `uint64` sparse indices on
    /// eight bytes, as glTF 2.1 aligns them.
    #[test]
    fn glb_merge_keeps_uint64_sparse_indices_aligned() {
        let json = br#"{"asset":{"version":"2.1"},
            "buffers":[{"byteLength":4,"uri":"data:application/octet-stream;base64,AAAAQA=="},
                       {"byteLength":8,"uri":"data:application/octet-stream;base64,AQAAAAAAAAA="}],
            "bufferViews":[{"buffer":0,"byteLength":4},{"buffer":1,"byteLength":8}],
            "accessors":[{"componentType":5126,"type":"SCALAR","count":2,
                "sparse":{"count":1,"indices":{"bufferView":1,"componentType":5135},"values":{"bufferView":0}}}]}"#;
        let import = parse(json, ValidationProfile::Gltf21Draft).unwrap();
        let glb = import.to_bytes(crate::OutputFormat::GlbV2).unwrap();
        parse(&glb, ValidationProfile::Gltf21Draft).unwrap();
    }

    /// Buffer 0 without `uri` or `chunk` reads chunk 1 only when it is BIN,
    /// in GLB v2 as in v3, and a 2.1 buffer may name chunk 0 in either.
    #[test]
    fn glb_buffers_read_chunks_alike_in_both_versions() {
        const JSON: u32 = 0x4e4f_534a;
        for format in [GltfContainerFormat::GlbV2, GltfContainerFormat::GlbV3] {
            let json = br#"{"asset":{"version":"2.1"},"buffers":[{"byteLength":4},{"byteLength":4,"chunk":2}]}"#;
            let glb = crate::container::build_glb(
                &[
                    chunk(JSON, 0, json),
                    chunk(XTRA, 0, b"xtra"),
                    chunk(XTRA, 0, b"two!"),
                ],
                format,
            )
            .unwrap();
            assert!(
                parse(&glb, ValidationProfile::Gltf21Draft).is_err(),
                "{format:?}"
            );
            let json = br#"{"asset":{"version":"2.1"},"buffers":[{"byteLength":4,"chunk":0}]}"#;
            let glb = crate::container::build_glb(&[chunk(JSON, 0, json)], format).unwrap();
            let import = parse(&glb, ValidationProfile::Gltf21Draft).unwrap();
            assert_eq!(
                import.resources.buffers,
                [br#"{"as"#.to_vec()],
                "{format:?}"
            );
        }
    }

    /// `.gltf` output moves a GLB buffer to a companion file and drops its
    /// `chunk`, so it refuses while a unique ID names that `chunk`.
    #[test]
    fn gltf_output_refuses_to_drop_what_a_unique_id_names() {
        const JSON: u32 = 0x4e4f_534a;
        let json = |pointer: &str| {
            format!(
                r#"{{"asset":{{"version":"2.1"}},"buffers":[{{"byteLength":4,"chunk":1}}],
                "uniqueIds":{{"c":{{"pointer":"{pointer}"}}}}}}"#
            )
        };
        let output = |pointer: &str| {
            let glb = crate::container::build_glb(
                &[
                    chunk(JSON, 0, json(pointer).as_bytes()),
                    chunk(BIN, 0, b"data"),
                ],
                GltfContainerFormat::GlbV3,
            )
            .unwrap();
            parse(&glb, ValidationProfile::Gltf21Draft)
                .unwrap()
                .to_gltf_output()
        };
        assert!(output("/buffers/0/chunk").is_err());
        output("/buffers/0/byteLength").unwrap();
    }

    /// A packaged file may live in a JSON chunk, but not in the one that
    /// holds the document.
    #[test]
    fn glb_files_do_not_read_the_main_json_chunk() {
        const JSON: u32 = 0x4e4f_534a;
        let json = |chunk_index: usize, file: &str| {
            format!(
                r#"{{"asset":{{"version":"2.1"}},"buffers":[{{"byteLength":2,"chunk":{chunk_index}}}],"bufferViews":[{{"buffer":0,"byteLength":2}}]{file}}}"#
            )
        };
        let glb = |chunk_index: usize, file: &str| {
            crate::container::build_glb(
                &[
                    chunk(JSON, 0, json(chunk_index, file).as_bytes()),
                    chunk(JSON, 0, b"{}"),
                ],
                GltfContainerFormat::GlbV3,
            )
            .unwrap()
        };
        let file = r#","files":[{"bufferView":0,"mimeType":"model/gltf+json"}]"#;
        // GLB v2 holds one JSON chunk, which a buffer may name as in v3.
        let v2 = |file: &str| {
            let glb = crate::container::build_glb(
                &[chunk(JSON, 0, json(0, file).as_bytes())],
                GltfContainerFormat::GlbV2,
            )
            .unwrap();
            parse(&glb, ValidationProfile::Gltf21Draft)
        };
        assert!(v2(file).is_err());
        assert!(v2("").is_ok());
        assert!(parse(&glb(0, file), ValidationProfile::Gltf21Draft).is_err());
        assert!(parse(&glb(1, file), ValidationProfile::Gltf21Draft).is_ok());
        // A buffer alone may name the main chunk.
        assert!(parse(&glb(0, ""), ValidationProfile::Gltf21Draft).is_ok());
    }

    /// A GLB v2 BIN chunk buffer 0 does not read, because it has a URI, is
    /// kept as an extra chunk rather than refused or lost.
    #[test]
    fn glb_v2_unread_bin_chunk_is_kept() {
        const JSON: u32 = 0x4e4f_534a;
        let json = br#"{"asset":{"version":"2.0"},"buffers":[{"byteLength":2,"uri":"data:,ab"}]}"#;
        let source = crate::container::build_glb(
            &[chunk(JSON, 0, json), chunk(BIN, 0, b"left")],
            GltfContainerFormat::GlbV2,
        )
        .unwrap();
        let import = parse(&source, ValidationProfile::Gltf20).unwrap();
        assert_eq!(import.resources.buffers, [b"ab".to_vec()]);
        let extras = import.glb_extra_chunks();
        assert_eq!(extras.len(), 1);
        assert_eq!((extras[0].index, extras[0].kind), (1, BIN));
    }

    /// The empty BIN chunk GLB v3 output fills a gap with is not read back as
    /// an extra chunk, so the output exports again as the source did.
    #[test]
    fn glb_v3_gap_fillers_do_not_come_back() {
        let json = br#"{"asset":{"version":"2.1"},
            "buffers":[{"byteLength":4,"chunk":1}],
            "bufferViews":[{"buffer":0,"byteLength":4}]}"#;
        let source = crate::container::build_glb_chunks(
            json,
            &[
                chunk(BIN, 0, &[1, 2, 3, 4]),
                chunk(XTRA, 0, b"gone"),
                chunk(XTRA, 0, b"kept"),
            ],
            GltfContainerFormat::GlbV3,
        )
        .unwrap();
        let mut import = parse(&source, ValidationProfile::Gltf21Draft).unwrap();
        import.retain_glb_extra_chunks(|chunk| chunk.index == 3);
        let glb = import.to_bytes(crate::OutputFormat::GlbV3).unwrap();
        assert_eq!(
            chunks_after_json(&glb),
            [
                (BIN, 0, vec![1, 2, 3, 4]),
                (BIN, 0, Vec::new()),
                (XTRA, 0, b"kept".to_vec()),
            ]
        );
        let reread = parse(&glb, ValidationProfile::Gltf21Draft).unwrap();
        assert_eq!(reread.glb_extra_chunks(), import.glb_extra_chunks());
        assert!(reread.to_bytes(crate::OutputFormat::GlbV2).is_ok());
    }

    /// A GLB with no buffer declares none, and an empty buffer still gets the
    /// chunk it is read from, so both load again.
    #[test]
    fn glb_output_without_buffer_bytes_loads_again() {
        let none = br#"{"asset":{"version":"2.0"}}"#;
        let empty = br#"{"asset":{"version":"2.0"},
            "buffers":[{"byteLength":0,"uri":"data:application/octet-stream;base64,"}]}"#;
        for (json, buffers) in [(&none[..], 0), (&empty[..], 1)] {
            let import = parse(json, ValidationProfile::Gltf20).unwrap();
            for format in [crate::OutputFormat::GlbV2, crate::OutputFormat::GlbV3] {
                let glb = import.to_bytes(format).unwrap();
                let reread = parse(&glb, ValidationProfile::Gltf20)
                    .unwrap_or_else(|error| panic!("{format:?} {buffers}: {error}"));
                assert_eq!(reread.resources.buffers.len(), buffers, "{format:?}");
            }
        }
    }
}
