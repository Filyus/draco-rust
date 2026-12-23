//! Full, lossless glTF 2.0 / pinned 2.1-draft model with Draco geometry.
//!
//! [`Document`] is the public scene model, and all unknown JSON remains part
//! of that model.
//!
//! # Loading a scene
//!
//! | Input | Entry point | External buffers |
//! | --- | --- | --- |
//! | Native file | `open(path, profile)` | Confined to the parent directory |
//! | Bytes | [`parse`] | Denied |
//! | Bytes with limits | [`import_slice_with_options`] | Denied by default |
//! | Bytes with companion files | [`import_slice_with_options`] and [`ImportOptions::confined_to`] | Confined to the given directory |
//! | Private storage | [`import_slice_with_options`] and [`ImportOptions::resolver`] | Controlled by the resolver |
//!
//! Embedded data URIs work without file access. [`import_slice`] with
//! `Some(base)` allows access outside the base directory.
//!
//! # Hosts with their own document model
//!
//! An engine with its own glTF reader can decode and encode a
//! `KHR_draco_mesh_compression` primitive without [`Import`] through
//! [`DracoPrimitiveExtension`], [`DracoPrimitiveContract`] and
//! [`DracoPrimitiveEncoding`]. What to declare, and what to write from the
//! stream instead of the input, is in
//! [`HOST_INTEGRATION.md`](https://github.com/Filyus/draco-rust/blob/main/crates/draco-gltf/HOST_INTEGRATION.md).

#![deny(missing_docs)]

use std::path::Path;

use thiserror::Error;

#[cfg(feature = "geometry")]
mod accessor;
#[cfg(all(
    feature = "document",
    any(feature = "geometry", feature = "strict-validation")
))]
mod attribute_rules;
#[cfg(any(feature = "write", feature = "draco-point-cloud-decode"))]
mod byte_reader;
#[cfg(feature = "draco-encode")]
mod compression;
/// Lossless document model and typed views for glTF scenes.
pub mod document;
#[cfg(feature = "geometry")]
pub use accessor::{AccessorData, DocumentAccessorSource};
#[cfg(feature = "draco-encode")]
pub use compression::{
    CompressionMode, CompressionOptions, CompressionReport, GaussianSplatQuantization,
    PositionQuantizationGrid, QuantizationBits, ShCoefficientQuantization, ShQuantization,
};
mod json;
pub use document::{
    Accessor, AccessorIndex, Animation, AnimationIndex, BoundingVolume, Buffer, BufferIndex,
    BufferView, BufferViewIndex, Camera, CameraIndex, ComponentType, Document, ExternalAsset,
    ExternalAssetIndex, File, FileIndex, Image, ImageIndex, Material, MaterialIndex, Mesh,
    MeshIndex, Node, NodeIndex, PrimitiveIndex, PrimitiveRef, Sampler, SamplerIndex, Scene,
    SceneIndex, Shape, ShapeIndex, Skin, SkinIndex, Texture, TextureIndex, ValidationProfile,
};
#[cfg(feature = "draco-decode")]
mod draco_primitive;
#[cfg(feature = "draco-decode")]
mod parallel;
#[cfg(feature = "draco-encode")]
pub use draco_primitive::{DracoAccessor, DracoPrimitiveEncoding};
#[cfg(feature = "draco-decode")]
pub use draco_primitive::{DracoPrimitiveContract, DracoPrimitiveExtension};
#[cfg(feature = "geometry")]
mod packed;
#[cfg(feature = "geometry")]
pub use packed::{GeometryError, PackedAttribute, PackedGeometry, PackedIndices, PrimitiveMode};
#[cfg(feature = "write")]
mod writer;
/// Lossless JSON value used by the document model.
pub use json::Value as JsonValue;
pub use json::{JsonArray, JsonIndex, JsonItems, JsonMembers, JsonObject, JsonRef};
#[cfg(feature = "write")]
pub use writer::{GeometryEncoding, GeometryWriteOptions, GeometryWriteReport, PreserveReason};
/// Extension contracts and resource storage used by document transforms.
pub mod extensions;
#[cfg(feature = "draco-point-cloud-decode")]
mod splat_draco;
pub use extensions::{
    AnimationPointerExtension, BinaryFreeExtension, DracoExtension, ExtensionHandler,
    ExtensionRegistry, ExtensionValidationContext, MeshGpuInstancingExtension, ResourceStore,
    StructuralMetadataExtension, BINARY_FREE_EXTENSIONS, EXT_MESHOPT_COMPRESSION,
    EXT_MESH_GPU_INSTANCING, EXT_STRUCTURAL_METADATA, KHR_ANIMATION_POINTER,
    KHR_DRACO_MESH_COMPRESSION, KHR_MESHOPT_COMPRESSION,
};
mod import;
#[cfg(not(target_arch = "wasm32"))]
pub use import::open;
pub use import::{
    parse, parse_with_options, GltfOutput, GltfResource, Import, DEFAULT_EXTERNAL_ASSET_DEPTH,
};

/// glTF/GLB containers and resource resolution.
pub mod container;
#[cfg(feature = "geometry")]
/// Reader-agnostic accessor and Draco geometry contracts.
pub mod geometry;
mod gltf_error;
/// `EXT_meshopt_compression` bitstream decoders.
pub mod meshopt;

pub use container::{
    decode_data_uri, inspect_glb, parse_glb_json_and_bin, parse_gltf_container,
    resolve_gltf_buffers, resolve_resource_uri, ExternalFilePolicy, FileResourceResolver,
    GlbBinChunk, GlbChunkDescriptor, GlbExtraChunk, GlbLayout, GlbRangeReader, GltfBufferReference,
    GltfContainer, GltfContainerFormat, ResourceLimits, ResourceResolver,
};
#[cfg(feature = "geometry")]
pub use geometry::{decode_geometry, AccessorSource, DecodedAccessor};
pub use gltf_error::GltfError;
pub use meshopt::{MeshoptFilter, MeshoptMode};

/// Container representation selected when serializing an import.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutputFormat {
    /// Preserve the input container kind.
    SameAsInput,
    /// Emit a JSON glTF document and no materialized companion buffers.
    GltfJson,
    /// Emit a GLB version 2 container.
    GlbV2,
    /// Emit a draft GLB version 3 container.
    GlbV3,
}

/// Choices for [`Import::to_bytes_with_options`].
///
/// Built from [`Default`] and then assigned field by field, so a field added
/// later does not break the caller.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ExportOptions {
    /// Merge several buffers into one GLB BIN chunk even when the document
    /// carries an extension this crate does not know, which could hold a raw
    /// buffer index or offset the merge invalidates. Each such extension is
    /// named in [`ExportOutput::unverified_extensions`]. Off by default: the
    /// merge then refuses by name.
    pub allow_unverified_extensions: bool,
}

/// What [`Import::to_bytes_with_options`] wrote.
#[non_exhaustive]
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ExportOutput {
    /// The serialized container.
    pub bytes: Vec<u8>,
    /// Extensions a GLB buffer merge carried without knowing whether they
    /// address buffers directly, in first-seen order. Empty unless
    /// [`ExportOptions::allow_unverified_extensions`] was set and a merge
    /// happened.
    pub unverified_extensions: Vec<String>,
    /// Extra chunks of the source GLB (see [`Import::glb_extra_chunks`])
    /// written at another index than they had, as `(from, to)` pairs in
    /// chunk order. GLB v2 moves them, since it writes them right after the
    /// BIN chunk, and so does GLB v3 output of a glTF 2.0 document, whose JSON
    /// and buffer must be chunks 0 and 1, for one that held either place; an
    /// extension that addresses its chunk by index then points elsewhere.
    pub moved_glb_chunks: Vec<(usize, usize)>,
}

/// Errors returned by glTF parsing and Draco operations.
#[derive(Debug, Error)]
pub enum Error {
    /// An operating-system or stream error.
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    /// The JSON chunk could not be parsed.
    #[error("JSON error: {0}")]
    Json(String),
    /// Draco bitstream decoding failed.
    #[error("Draco decode error: {0}")]
    Decode(#[from] draco_core::DracoError),
    /// A low-level container, resource, or accessor operation failed.
    #[error("container error: {0}")]
    Container(#[from] GltfError),
    /// Materialized primitive geometry is invalid or unsupported.
    #[cfg(feature = "geometry")]
    #[error("geometry error: {0}")]
    Geometry(#[from] GeometryError),
    /// An extension contract rejected the document or transform.
    #[error("extension error: {0}")]
    Extension(String),
    /// Document validation failed.
    #[error("glTF validation failed: {0:?}")]
    Validation(Vec<String>),
    /// A configured resource or graph quota was exceeded.
    #[error("resource quota exceeded: {0}")]
    ResourceLimit(String),
}

impl Error {
    /// Whether this is the caller's own decode ceiling refusing a large file,
    /// rather than the decoder refusing a malformed one.
    ///
    /// The distinction is the whole point of
    /// [`ErrorKind::LimitExceeded`](draco_core::ErrorKind::LimitExceeded), and
    /// asking for it directly cost a two-level match plus an import of
    /// `draco_core::ErrorKind` -- enough friction that a caller would sooner
    /// treat every decode failure alike, which is what the kind exists to
    /// prevent.
    ///
    /// ```
    /// # use draco_gltf::Error;
    /// # fn check(error: &Error) -> bool {
    /// error.is_decode_limit_exceeded()
    /// # }
    /// ```
    pub fn is_decode_limit_exceeded(&self) -> bool {
        matches!(self, Error::Decode(error) if error.kind() == draco_core::ErrorKind::LimitExceeded)
    }
}

/// Result type returned by this crate.
pub type Result<T> = std::result::Result<T, Error>;

/// The decode ceilings [`ImportOptions::draco_decode_limits`] carries.
///
/// Re-exported because a caller has to name the type to set the field, and
/// making that caller depend on `draco-core` for a type this crate's own API
/// demands is a dependency it did not choose.
pub use draco_core::DecodeLimits;

/// How a Draco stream is decoded: the ceilings on what one decode may
/// reconstruct, and the threads it may take.
///
/// One value rather than one parameter each, so what a decode is told can grow
/// without every function and [`extensions::ExtensionHandler`] that passes it
/// on changing shape again. Build it from [`Default`] and the `with_` methods;
/// the fields read as they are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct DracoDecodeOptions {
    /// Ceilings on what one decode may reconstruct; see
    /// [`ImportOptions::draco_decode_limits`].
    pub limits: DecodeLimits,
    /// Threads a point-cloud stream may decode on: `1`, the default, the
    /// calling thread, `0` as many as the machine has up to sixteen. A mesh
    /// stream decodes on the calling thread whatever this is, and the decoded
    /// geometry is the same on any count.
    pub threads: i32,
}

impl Default for DracoDecodeOptions {
    fn default() -> Self {
        Self {
            limits: DecodeLimits::default(),
            threads: 1,
        }
    }
}

impl DracoDecodeOptions {
    /// These options with `limits` as the decode ceilings.
    #[must_use]
    pub const fn with_limits(mut self, limits: DecodeLimits) -> Self {
        self.limits = limits;
        self
    }

    /// These options with `threads` as the threads a point-cloud stream may
    /// take.
    #[must_use]
    pub const fn with_threads(mut self, threads: i32) -> Self {
        self.threads = threads;
        self
    }
}

/// Options controlling document loading, resource resolution and validation.
pub struct ImportOptions<'a> {
    /// Base directory used for relative external resources.
    pub base_path: Option<&'a Path>,
    /// Policy applied by the default filesystem resolver.
    pub external_file_policy: ExternalFilePolicy,
    /// A custom resolver replaces the filesystem resolver for external URIs.
    /// It enforces its own access policy. Errors never fall back to disk.
    pub resolver: Option<&'a dyn ResourceResolver>,
    /// Resource and graph quotas applied during loading.
    pub limits: ResourceLimits,
    /// Ceilings on what one Draco decode may reconstruct: decoded points,
    /// faces and attribute bytes. A decode past one fails with
    /// `ErrorKind::LimitExceeded` -- the caller's policy refusing a large
    /// file, distinguishable from the decoder refusing a malformed one.
    ///
    /// This is deliberately separate from [`Self::limits`]: those are
    /// container resources -- bytes of buffers, pixels of images, depth of
    /// `files` chains -- while these bound geometry a Draco stream
    /// reconstructs. The defaults match `draco_core::DecodeLimits::default`,
    /// calibrated so legitimate assets pass and an absurd header does not.
    ///
    /// Not gated on `draco-decode`: an options struct a caller fills in should
    /// not change shape with a feature, or `ImportOptions { .. }` stops
    /// compiling downstream the moment the decoder is left out.
    pub draco_decode_limits: draco_core::DecodeLimits,
    /// Threads Draco decoding may take: `1`, the default, keeps it on the
    /// calling thread, `0` takes as many as the machine has up to sixteen.
    /// [`Import::read_primitives`] and `Import::decompress_in_place` decode
    /// that many primitives side by side, each on one thread. A point-cloud
    /// primitive read on its own splits its attributes across them (with the
    /// `draco-point-cloud-decode` feature, without which such a primitive does
    /// not decode), and a mesh primitive read on its own decodes on the
    /// calling thread. The decoded geometry is the same on any count.
    ///
    /// One by default for the reason `draco_core::PointCloudDecoder` gives: a
    /// caller importing files side by side, or serving many at once, would
    /// otherwise multiply its own threads by up to sixteen. Not gated on
    /// `draco-decode`, for the reason [`Self::draco_decode_limits`] gives.
    pub draco_decode_threads: i32,
    /// Profile used for basic checks and strict validation when enabled.
    pub profile: ValidationProfile,
    /// Extension handlers available to validation and transforms.
    pub extensions: ExtensionRegistry,
}
impl Default for ImportOptions<'_> {
    fn default() -> Self {
        Self {
            base_path: None,
            external_file_policy: ExternalFilePolicy::Deny,
            resolver: None,
            limits: ResourceLimits::default(),
            draco_decode_limits: draco_core::DecodeLimits::default(),
            draco_decode_threads: 1,
            profile: ValidationProfile::Gltf21Draft,
            extensions: ExtensionRegistry::default(),
        }
    }
}

impl<'a> ImportOptions<'a> {
    /// Start with default options and confine external files to a directory.
    ///
    /// The filesystem resolver checks canonical paths before reading. Use a
    /// stable directory tree. A custom resolver replaces this policy entirely.
    /// The profile selects the glTF version. Enable the `strict-validation`
    /// feature for cross-reference and scene graph checks.
    ///
    /// ```no_run
    /// use draco_gltf::{import_slice_with_options, ImportOptions, ValidationProfile};
    /// use std::path::Path;
    ///
    /// # fn load(bytes: &[u8]) -> draco_gltf::Result<()> {
    /// let mut options = ImportOptions::confined_to(Path::new("assets"));
    /// options.profile = ValidationProfile::Gltf20;
    /// options.limits.max_total_buffer_bytes = Some(16 << 20);
    /// let scene = import_slice_with_options(bytes, &options)?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn confined_to(base: &'a Path) -> Self {
        Self {
            base_path: Some(base),
            external_file_policy: ExternalFilePolicy::ConfineToBase,
            ..Self::default()
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
/// Opens a glTF or GLB file using the draft validation profile.
pub fn import(path: impl AsRef<Path>) -> Result<Import> {
    open(path, ValidationProfile::Gltf21Draft)
}

/// Parses glTF or GLB bytes using the draft validation profile.
///
/// `None` denies external files. `Some(base)` allows paths outside that
/// directory. To restrict access, use [`ImportOptions::confined_to`] with
/// [`import_slice_with_options`].
///
/// ```
/// # use draco_gltf::import_slice;
/// let input = br#"{"asset":{"version":"2.0"},"meshes":[]}"#;
/// let scene = import_slice(input, None)?;
/// assert_eq!(scene.document().meshes().len(), 0);
/// # Ok::<(), draco_gltf::Error>(())
/// ```
pub fn import_slice(bytes: &[u8], base: Option<&Path>) -> Result<Import> {
    let options = ImportOptions {
        base_path: base,
        external_file_policy: if base.is_some() {
            ExternalFilePolicy::Allow
        } else {
            ExternalFilePolicy::Deny
        },
        ..ImportOptions::default()
    };
    import_slice_with_options(bytes, &options)
}

/// Parses glTF or GLB bytes with explicit loading options.
pub fn import_slice_with_options(bytes: &[u8], options: &ImportOptions<'_>) -> Result<Import> {
    let file_resolver = options
        .base_path
        .map(|base| FileResourceResolver::new(base, options.external_file_policy));
    let resolver = options.resolver.or_else(|| {
        file_resolver
            .as_ref()
            .map(|value| value as &dyn ResourceResolver)
    });
    parse_with_options(
        bytes,
        options.base_path,
        resolver,
        &options.limits,
        &DracoDecodeOptions {
            limits: options.draco_decode_limits,
            threads: options.draco_decode_threads,
        },
        options.profile,
        &options.extensions,
    )
}

/// Applies the available checks for the pinned draft profile.
///
/// Enable `strict-validation` for complete reference and scene-graph checks.
pub fn validate(document: &Document) -> Result<()> {
    document.validate(ValidationProfile::Gltf21Draft)
}

#[cfg(test)]
mod document_tests;

/// The example in `HOST_INTEGRATION.md`, compiled so it cannot go stale.
#[cfg(all(doctest, feature = "draco-encode"))]
#[doc = include_str!("../HOST_INTEGRATION.md")]
struct HostIntegrationDoctests;
