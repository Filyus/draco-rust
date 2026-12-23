//! Lossless glTF document model and typed object views.
//!
//! The JSON DOM is authoritative: typed views deliberately never own a second
//! schema copy, so draft fields and unknown extensions survive edits.

use std::fmt;
use std::marker::PhantomData;
use std::sync::OnceLock;

use crate::json::{JsonArray, JsonItems, JsonObject, JsonRef, Tape, Value};

use crate::{Error, Result};

#[cfg(feature = "strict-validation")]
mod validation;

macro_rules! index {
    ($name:ident) => {
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
        #[doc = concat!("Typed index into the glTF `", stringify!($name), "[]` array.")]
        pub struct $name(pub usize);
        impl $name {
            /// Returns the zero-based array position represented by this index.
            pub const fn index(self) -> usize {
                self.0
            }
        }
    };
}

index!(AccessorIndex);
index!(AnimationIndex);
index!(BufferIndex);
index!(BufferViewIndex);
index!(CameraIndex);
index!(ExternalAssetIndex);
index!(FileIndex);
index!(ImageIndex);
index!(MaterialIndex);
index!(MeshIndex);
index!(NodeIndex);
index!(SamplerIndex);
index!(SceneIndex);
index!(ShapeIndex);
index!(SkinIndex);
index!(TextureIndex);

/// Specification profile used for strict validation and transformations.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ValidationProfile {
    /// Stable glTF 2.0 core.
    Gltf20,
    /// Pinned glTF 2.1 draft described in `GLTF_2_1_SNAPSHOT.md`.
    Gltf21Draft,
}

/// Accessor storage types recognized by the data model.
///
/// The selected validation profile determines which types are in scope.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComponentType {
    /// Signed 8-bit integer.
    I8 = 5120,
    /// Unsigned 8-bit integer.
    U8 = 5121,
    /// Signed 16-bit integer.
    I16 = 5122,
    /// Unsigned 16-bit integer.
    U16 = 5123,
    /// Unsigned 32-bit integer.
    U32 = 5125,
    /// 32-bit floating-point value.
    F32 = 5126,
    /// Signed 32-bit integer.
    I32 = 5124,
    /// 16-bit floating-point value.
    F16 = 5131,
    /// 64-bit floating-point value.
    F64 = 5130,
    /// Signed 64-bit integer.
    I64 = 5134,
    /// Unsigned 64-bit integer.
    U64 = 5135,
}

impl ComponentType {
    /// Converts a glTF numeric component type code to its typed representation.
    pub fn from_gltf(value: u64) -> Option<Self> {
        Some(match value {
            5120 => Self::I8,
            5121 => Self::U8,
            5122 => Self::I16,
            5123 => Self::U16,
            5125 => Self::U32,
            5126 => Self::F32,
            5124 => Self::I32,
            5131 => Self::F16,
            5130 => Self::F64,
            5134 => Self::I64,
            5135 => Self::U64,
            _ => return None,
        })
    }

    /// Returns the on-disk width of one scalar component in bytes.
    pub const fn byte_width(self) -> usize {
        match self {
            Self::I8 | Self::U8 => 1,
            Self::I16 | Self::U16 | Self::F16 => 2,
            Self::I32 | Self::U32 | Self::F32 => 4,
            Self::F64 | Self::I64 | Self::U64 => 8,
        }
    }

    /// Returns the numeric glTF component type code.
    pub const fn to_gltf(self) -> u32 {
        self as u32
    }
}

/// Typed location of a primitive nested in one mesh.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PrimitiveIndex {
    /// Mesh containing the primitive.
    pub mesh: MeshIndex,
    /// Zero-based primitive position inside the mesh.
    pub primitive: usize,
}

impl PrimitiveIndex {
    /// Creates a typed nested primitive location.
    pub const fn new(mesh: MeshIndex, primitive: usize) -> Self {
        Self { mesh, primitive }
    }
}

/// Semantically lossless glTF JSON document.
///
/// A document is read from a flat tape of its JSON values and edited as a
/// [`Value`] tree, and holds whichever of the two it was last given: parsing
/// builds only the tape, [`Document::as_value_mut`] turns it into a tree and
/// drops the tape, and the next read lays the edited tree out as a tape again.
/// At least one of them is always present, and when both are they agree.
///
/// # Panics
///
/// The tape addresses its text with 32-bit offsets, so a document holds at
/// most 4 GiB of JSON text. Parsing refuses a larger input with an error, and
/// no glTF container carries one (a GLB's lengths are 32-bit too); a tree
/// edited past that size panics when it is next read.
#[derive(Clone)]
pub struct Document {
    tape: OnceLock<Tape>,
    tree: OnceLock<Value>,
    /// Whether the tape still starts with the source, unchanged.
    pristine: bool,
}

impl fmt::Debug for Document {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Document")
            .field("json", &self.as_json())
            .field("pristine", &self.pristine)
            .finish()
    }
}

impl Document {
    /// Parses a JSON document, retaining the exact source bytes until mutation.
    ///
    /// ```
    /// # use draco_gltf::Document;
    /// let bytes = br#"{"asset":{"version":"2.0"},"meshes":[]}"#;
    /// let document = Document::from_json_bytes(bytes)?;
    /// assert_eq!(document.meshes().len(), 0);
    /// # Ok::<(), draco_gltf::Error>(())
    /// ```
    pub fn from_json_bytes(bytes: &[u8]) -> Result<Self> {
        // glTF forbids a writer a byte order mark and lets a reader ignore
        // one (RFC 8259, 8.1); some writers pad a GLB JSON chunk with NULs
        // where the format asks for spaces. Neither is part of the value, and
        // neither reaches output.
        let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
        let end = bytes
            .iter()
            .rposition(|byte| !matches!(byte, 0 | b' ' | b'\t' | b'\r' | b'\n'))
            .map_or(0, |last| last + 1);
        let tape = Tape::parse(&bytes[..end]).map_err(Error::Json)?;
        if !tape.root().is_object() {
            return Err(Error::Validation(vec!["glTF root is not an object".into()]));
        }
        Ok(Self {
            tape: OnceLock::from(tape),
            tree: OnceLock::new(),
            pristine: true,
        })
    }

    /// Creates a document from a JSON value.
    pub fn from_value(root: Value) -> Result<Self> {
        if !root.is_object() {
            return Err(Error::Validation(vec!["glTF root is not an object".into()]));
        }
        Ok(Self {
            tape: OnceLock::new(),
            tree: OnceLock::from(root),
            pristine: false,
        })
    }

    /// Returns the complete lossless JSON value for reading.
    ///
    /// This is the cheap way to look at the document: it borrows the parsed
    /// form directly, where [`Document::as_value`] has to build a tree.
    pub fn as_json(&self) -> JsonRef<'_> {
        self.tape
            .get_or_init(|| {
                Tape::from_value(self.tree.get().expect("a document holds a tape or a tree"))
            })
            .root()
    }

    /// Returns the complete lossless JSON value as an owned tree.
    ///
    /// The tree is built from the parsed document on the first call and kept.
    /// Reading through [`Document::as_json`] builds nothing.
    pub fn as_value(&self) -> &Value {
        self.tree.get_or_init(|| self.as_json().to_value())
    }

    /// Returns mutable JSON and marks the source representation dirty.
    pub fn as_value_mut(&mut self) -> &mut Value {
        self.pristine = false;
        if self.tree.get().is_none() {
            let tree = self.as_json().to_value();
            self.tree = OnceLock::from(tree);
        }
        // The tree is about to change, so the tape describes a document that
        // is no longer this one.
        self.tape = OnceLock::new();
        self.tree
            .get_mut()
            .expect("the tree was built a line above")
    }

    /// Validation rebuilt the read tape after a batch write. Keep just that
    /// representation, as on import. A subsequent edit can rebuild the tree.
    #[cfg(feature = "draco-encode")]
    pub(crate) fn discard_cached_tree(&mut self) {
        if self.tape.get().is_some() {
            self.tree.take();
        }
    }

    /// Serializes JSON, preserving original bytes when the document is untouched.
    ///
    /// ```
    /// # use draco_gltf::Document;
    /// let source = br#"{ "asset": { "version": "2.0" } }"#;
    /// let document = Document::from_json_bytes(source)?;
    /// assert_eq!(document.to_json_bytes()?, source);
    /// # Ok::<(), draco_gltf::Error>(())
    /// ```
    pub fn to_json_bytes(&self) -> Result<Vec<u8>> {
        match self.tape.get() {
            Some(tape) if self.pristine => Ok(tape.source().to_vec()),
            _ => Ok(self.to_minified_json_bytes()),
        }
    }

    /// Serializes the current DOM without insignificant JSON whitespace.
    ///
    /// Unlike [`Document::to_json_bytes`], this always serializes the parsed
    /// value, even when the document has not been changed. Object order and
    /// number lexemes are retained; keys and numbers are not normalized.
    ///
    /// ```
    /// # use draco_gltf::Document;
    /// let document = Document::from_json_bytes(
    ///     br#"{ "asset": { "version": "2.0" } }"#,
    /// )?;
    /// assert_eq!(
    ///     document.to_minified_json_bytes(),
    ///     br#"{"asset":{"version":"2.0"}}"#,
    /// );
    /// # Ok::<(), draco_gltf::Error>(())
    /// ```
    pub fn to_minified_json_bytes(&self) -> Vec<u8> {
        // An edited document is written from its tree, not laid out as a tape
        // first: that layout costs more than the write, and a document written
        // after an edit is usually not read again.
        match (self.tape.get(), self.tree.get()) {
            (None, Some(tree)) => tree.to_vec(),
            _ => self.as_json().to_vec(),
        }
    }

    /// Performs basic structural checks, plus strict graph checks when enabled.
    ///
    /// Enable the `strict-validation` feature to additionally check core
    /// references, attribute formats, node trees, and finite ordered `POSITION` bounds. Compact
    /// readers retain local bounds checks while materializing individual data.
    pub fn validate(&self, profile: ValidationProfile) -> Result<()> {
        let root = self.as_json();
        let asset = root
            .get("asset")
            .ok_or_else(|| Error::Validation(vec!["asset is missing or not an object".into()]))?;
        let version = asset
            .get("version")
            .and_then(JsonRef::as_str)
            .ok_or_else(|| {
                Error::Validation(vec!["asset.version is missing or not a string".into()])
            })?;
        let parsed = parse_asset_version(version).ok_or_else(|| {
            Error::Validation(vec![format!("asset.version {version:?} is invalid")])
        })?;
        match profile {
            ValidationProfile::Gltf20 if parsed != (2, 0) => {
                return Err(Error::Validation(vec![format!(
                    "asset.version {version:?} is not glTF 2.0"
                )]))
            }
            ValidationProfile::Gltf21Draft if parsed.0 != 2 => {
                return Err(Error::Validation(vec![format!(
                    "asset.version {version:?} is not glTF 2.x"
                )]))
            }
            _ => {}
        }
        if let Some(minimum) = asset.get("minVersion") {
            let minimum = minimum
                .as_str()
                .and_then(parse_asset_version)
                .ok_or_else(|| Error::Validation(vec!["asset.minVersion is invalid".into()]))?;
            let supported = match profile {
                ValidationProfile::Gltf20 => (2, 0),
                ValidationProfile::Gltf21Draft => (2, 1),
            };
            if minimum > parsed || minimum > supported {
                return Err(Error::Validation(vec![
                    "asset.minVersion exceeds the asset version or selected profile".into(),
                ]));
            }
        }
        for name in [
            "accessors",
            "animations",
            "buffers",
            "bufferViews",
            "cameras",
            "images",
            "materials",
            "meshes",
            "nodes",
            "samplers",
            "scenes",
            "skins",
            "textures",
        ] {
            if let Some(value) = root.get(name) {
                let array = value
                    .as_array()
                    .ok_or_else(|| Error::Validation(vec![format!("{name} is not an array")]))?;
                if array.iter().any(|object| !object.is_object()) {
                    return Err(Error::Validation(vec![format!(
                        "{name} contains a non-object entry"
                    )]));
                }
            }
        }
        // A reader takes an absent offset as 0, an absent stride as tight
        // packing, an absent bufferView as zeros and absent indices as an
        // unindexed draw. Present, each is an integer of at least 0: read as
        // absent, `-12`, `"12"` or `12.5` would change what the file holds
        // rather than refuse it, and a file written back would keep the change.
        let integer = |value: Option<JsonRef<'_>>, at: &dyn Fn() -> String| -> Result<()> {
            match value {
                Some(value) if value.as_u64().is_none() => Err(Error::Validation(vec![format!(
                    "{} is not a non-negative integer",
                    at()
                )])),
                _ => Ok(()),
            }
        };
        let list = |name: &str| {
            root.get(name)
                .and_then(JsonRef::as_array)
                .unwrap_or_default()
        };
        for (index, buffer) in list("buffers").iter().enumerate() {
            integer(buffer.get("byteLength"), &|| {
                format!("buffers[{index}].byteLength")
            })?;
        }
        // A `uri` that is not a string would read as absent: buffer 0 of a
        // GLB would take the BIN chunk, an image or file its buffer view.
        for name in ["buffers", "images", "files"] {
            for (index, object) in list(name).iter().enumerate() {
                if object.get("uri").is_some_and(|uri| uri.as_str().is_none()) {
                    return Err(Error::Validation(vec![format!(
                        "{name}[{index}].uri is not a string"
                    )]));
                }
            }
        }
        let version_2_1 = version_at_least_2_1(root);
        for (index, view) in list("bufferViews").iter().enumerate() {
            for field in ["byteOffset", "byteStride", "byteLength"] {
                integer(view.get(field), &|| format!("bufferViews[{index}].{field}"))?;
            }
            // Both are required: without them the range below is not checked,
            // and a writer would carry the view out as it came in.
            for field in ["buffer", "byteLength"] {
                if view.get(field).is_none() {
                    return Err(Error::Validation(vec![format!(
                        "bufferViews[{index}] has no {field}"
                    )]));
                }
            }
            // A view ends inside its buffer. Read lazily, an overrun is an
            // error only when something reads the view; a GLB written back
            // places the buffers end to end, and the view would then read the
            // next buffer's bytes as its own.
            let buffer = view
                .get("buffer")
                .and_then(JsonRef::as_u64)
                .and_then(|buffer| usize::try_from(buffer).ok())
                .and_then(|buffer| list("buffers").get(buffer));
            let buffer_length = buffer
                .and_then(|buffer| buffer.get("byteLength"))
                .and_then(JsonRef::as_u64);
            let end = view
                .get("byteOffset")
                .map_or(Some(0), JsonRef::as_u64)
                .zip(view.get("byteLength").and_then(JsonRef::as_u64))
                .map(|(offset, length)| offset.checked_add(length));
            if let (Some(end), Some(buffer_length)) = (end, buffer_length) {
                if end.is_none_or(|end| end > buffer_length) {
                    return Err(Error::Validation(vec![format!(
                        "bufferViews[{index}] ends past the {buffer_length} bytes of its buffer"
                    )]));
                }
            }
        }
        for (index, accessor) in list("accessors").iter().enumerate() {
            for field in ["bufferView", "byteOffset"] {
                integer(accessor.get(field), &|| {
                    format!("accessors[{index}].{field}")
                })?;
            }
            let sparse = accessor.get("sparse");
            // The reader takes sparse indices of the types the asset's
            // version has: `uint64` only from glTF 2.1.
            let index_type = sparse
                .and_then(|sparse| sparse.get("indices")?.get("componentType"))
                .and_then(JsonRef::as_u64);
            if index_type == Some(5135) && !version_2_1 {
                return Err(Error::Validation(vec![format!(
                    "accessors[{index}].sparse.indices are uint64, which glTF 2.0 does not have"
                )]));
            }
            for part in ["indices", "values"] {
                let owner = sparse.and_then(|sparse| sparse.get(part));
                for field in ["bufferView", "byteOffset"] {
                    integer(owner.and_then(|owner| owner.get(field)), &|| {
                        format!("accessors[{index}].sparse.{part}.{field}")
                    })?;
                }
            }
        }
        for (mesh_index, mesh) in list("meshes").iter().enumerate() {
            let primitives = mesh.get("primitives").and_then(JsonRef::as_array);
            for (index, primitive) in primitives.unwrap_or_default().iter().enumerate() {
                let at = || format!("meshes[{mesh_index}].primitives[{index}]");
                integer(primitive.get("indices"), &|| format!("{}.indices", at()))?;
                let targets = primitive.get("targets").and_then(JsonRef::as_array);
                let sets = primitive
                    .get("attributes")
                    .into_iter()
                    .map(|set| (String::from("attributes"), set))
                    .chain(
                        targets
                            .unwrap_or_default()
                            .iter()
                            .enumerate()
                            .map(|(target, set)| (format!("targets[{target}]"), set)),
                    );
                for (name, set) in sets {
                    let members = set.as_object().ok_or_else(|| {
                        Error::Validation(vec![format!("{}.{name} is not an object", at())])
                    })?;
                    for (semantic, value) in members.iter() {
                        integer(Some(value), &|| format!("{}.{name}.{semantic}", at()))?;
                    }
                }
            }
        }
        // glTF 2.1's root arrays are its properties only in a 2.1 document;
        // in a 2.0 one they are unknown names, which no asset is invalid for.
        if version_2_1 {
            for name in ["externalAssets", "files", "shapes"] {
                if let Some(value) = root.get(name) {
                    let array = value.as_array().ok_or_else(|| {
                        Error::Validation(vec![format!("{name} is not an array")])
                    })?;
                    if array.iter().any(|object| !object.is_object()) {
                        return Err(Error::Validation(vec![format!(
                            "{name} contains a non-object entry"
                        )]));
                    }
                }
            }
        }
        #[cfg(feature = "strict-validation")]
        validation::validate_references(root, profile)?;
        Ok(())
    }

    /// Iterates over the glTF 2.1 `uniqueIds` entries in document order, each
    /// as its UID and the JSON pointer it names. Entries whose `pointer` is
    /// not a string are skipped; `validate` refuses them.
    /// A 2.0 document has no unique IDs: there `uniqueIds` is an unknown
    /// property.
    pub fn unique_ids(&self) -> impl Iterator<Item = (&str, &str)> + '_ {
        let root = self.as_json();
        root.get("uniqueIds")
            .filter(|_| version_at_least_2_1(root))
            .and_then(JsonRef::as_object)
            .into_iter()
            .flat_map(|entries| entries.iter())
            .filter_map(|(uid, entry)| Some((uid, entry.get("pointer")?.as_str()?)))
    }

    /// Refuses a document in which a glTF 2.1 unique ID names nothing, after
    /// `action` removed what it named.
    pub(crate) fn check_unique_ids_resolve(&self, action: &str) -> Result<()> {
        if self.unique_ids().next().is_none() {
            return Ok(());
        }
        let root = self.as_json();
        for (uid, pointer) in self.unique_ids() {
            if root.pointer(pointer).is_none() {
                return Err(Error::Validation(vec![format!(
                    "{action} removes {pointer:?}, which unique ID {uid:?} names"
                )]));
            }
        }
        Ok(())
    }

    /// The element of the document that the glTF 2.1 unique ID `uid` names.
    pub fn unique_id(&self, uid: &str) -> Option<JsonRef<'_>> {
        let (_, pointer) = self.unique_ids().find(|(name, _)| *name == uid)?;
        self.as_json().pointer(pointer)
    }

    /// Iterates over accessor objects in document order.
    pub fn accessors(&self) -> Objects<'_, AccessorIndex> {
        self.objects("accessors")
    }
    /// Returns one accessor view by typed index.
    pub fn accessor(&self, index: AccessorIndex) -> Option<Accessor<'_>> {
        self.accessors().get(index).map(Accessor)
    }
    /// Iterates over animation objects in document order.
    pub fn animations(&self) -> Objects<'_, AnimationIndex> {
        self.objects("animations")
    }
    /// Returns one animation view by typed index.
    pub fn animation(&self, index: AnimationIndex) -> Option<Animation<'_>> {
        self.animations().get(index).map(Animation)
    }
    /// Iterates over buffer objects in document order.
    pub fn buffers(&self) -> Objects<'_, BufferIndex> {
        self.objects("buffers")
    }
    /// Returns one buffer view by typed index.
    pub fn buffer(&self, index: BufferIndex) -> Option<Buffer<'_>> {
        self.buffers().get(index).map(Buffer)
    }
    /// Iterates over buffer-view objects in document order.
    pub fn buffer_views(&self) -> Objects<'_, BufferViewIndex> {
        self.objects("bufferViews")
    }
    /// Returns one buffer-view by typed index.
    pub fn buffer_view(&self, index: BufferViewIndex) -> Option<BufferView<'_>> {
        self.buffer_views().get(index).map(BufferView)
    }
    /// Iterates over camera objects in document order.
    pub fn cameras(&self) -> Objects<'_, CameraIndex> {
        self.objects("cameras")
    }
    /// Iterates over draft external-asset declarations; none in a 2.0
    /// document, where `externalAssets` is an unknown property.
    pub fn external_assets(&self) -> Objects<'_, ExternalAssetIndex> {
        self.objects_2_1("externalAssets")
    }
    /// Returns one external-asset declaration by typed index.
    pub fn external_asset(&self, index: ExternalAssetIndex) -> Option<ExternalAsset<'_>> {
        self.external_assets().get(index).map(ExternalAsset)
    }
    /// Returns one camera view by typed index.
    pub fn camera(&self, index: CameraIndex) -> Option<Camera<'_>> {
        self.cameras().get(index).map(Camera)
    }
    /// Iterates over draft packaged-file declarations; none in a 2.0
    /// document, where `files` is an unknown property.
    pub fn files(&self) -> Objects<'_, FileIndex> {
        self.objects_2_1("files")
    }
    /// Returns one packaged-file view by typed index.
    pub fn file(&self, index: FileIndex) -> Option<File<'_>> {
        self.files().get(index).map(File)
    }
    /// Iterates over image objects in document order.
    pub fn images(&self) -> Objects<'_, ImageIndex> {
        self.objects("images")
    }
    /// Returns one image view by typed index.
    pub fn image(&self, index: ImageIndex) -> Option<Image<'_>> {
        self.images().get(index).map(Image)
    }
    /// Iterates over material objects in document order.
    pub fn materials(&self) -> Objects<'_, MaterialIndex> {
        self.objects("materials")
    }
    /// Returns one material view by typed index.
    pub fn material(&self, index: MaterialIndex) -> Option<Material<'_>> {
        self.materials().get(index).map(Material)
    }
    /// Iterates over mesh objects in document order.
    pub fn meshes(&self) -> Objects<'_, MeshIndex> {
        self.objects("meshes")
    }
    /// Returns one mesh view by typed index.
    pub fn mesh(&self, index: MeshIndex) -> Option<Mesh<'_>> {
        self.meshes().get(index).map(Mesh)
    }
    /// Iterates over node objects in document order.
    pub fn nodes(&self) -> Objects<'_, NodeIndex> {
        self.objects("nodes")
    }
    /// Returns one node view by typed index.
    pub fn node(&self, index: NodeIndex) -> Option<Node<'_>> {
        self.nodes().get(index).map(Node)
    }
    /// Iterates over sampler objects in document order.
    pub fn samplers(&self) -> Objects<'_, SamplerIndex> {
        self.objects("samplers")
    }
    /// Returns one sampler view by typed index.
    pub fn sampler(&self, index: SamplerIndex) -> Option<Sampler<'_>> {
        self.samplers().get(index).map(Sampler)
    }
    /// Iterates over scene objects in document order.
    pub fn scenes(&self) -> Objects<'_, SceneIndex> {
        self.objects("scenes")
    }
    /// Returns one scene view by typed index.
    pub fn scene(&self, index: SceneIndex) -> Option<Scene<'_>> {
        self.scenes().get(index).map(Scene)
    }
    /// Returns the document's preferred scene index, if declared.
    pub fn default_scene(&self) -> Option<SceneIndex> {
        index_value(self.as_json(), "scene").map(SceneIndex)
    }
    /// Returns the optional draft thumbnail image declared by `asset.thumbnail`.
    pub fn thumbnail(&self) -> Option<ImageIndex> {
        self.as_json()
            .get("asset")
            .and_then(|asset| index_value(asset, "thumbnail"))
            .map(ImageIndex)
    }
    /// Iterates over draft shape declarations; none in a 2.0 document, where
    /// `shapes` is an unknown property.
    pub fn shapes(&self) -> Objects<'_, ShapeIndex> {
        self.objects_2_1("shapes")
    }
    /// Returns one shape view by typed index.
    pub fn shape(&self, index: ShapeIndex) -> Option<Shape<'_>> {
        self.shapes().get(index).map(Shape)
    }
    /// Iterates over skin objects in document order.
    pub fn skins(&self) -> Objects<'_, SkinIndex> {
        self.objects("skins")
    }
    /// Returns one skin view by typed index.
    pub fn skin(&self, index: SkinIndex) -> Option<Skin<'_>> {
        self.skins().get(index).map(Skin)
    }
    /// Iterates over texture objects in document order.
    pub fn textures(&self) -> Objects<'_, TextureIndex> {
        self.objects("textures")
    }
    /// Returns one texture view by typed index.
    pub fn texture(&self, index: TextureIndex) -> Option<Texture<'_>> {
        self.textures().get(index).map(Texture)
    }

    /// Returns a primitive addressed by stable mesh and primitive indices.
    pub fn primitive(&self, mesh: MeshIndex, primitive: usize) -> Option<PrimitiveRef<'_>> {
        self.meshes()
            .get(mesh)?
            .value()
            .get("primitives")?
            .as_array()?
            .get(primitive)?;
        Some(PrimitiveRef {
            document: self,
            mesh,
            primitive,
        })
    }

    /// A root array glTF 2.1 adds, read only in a document of that version.
    fn objects_2_1<I>(&self, key: &'static str) -> Objects<'_, I> {
        if version_at_least_2_1(self.as_json()) {
            self.objects(key)
        } else {
            Objects {
                values: Default::default(),
                marker: PhantomData,
            }
        }
    }

    fn objects<I>(&self, key: &'static str) -> Objects<'_, I> {
        Objects {
            values: self
                .as_json()
                .get(key)
                .and_then(JsonRef::as_array)
                .unwrap_or_default(),
            marker: PhantomData,
        }
    }
}

/// Whether `asset.version` is 2.1 or later: the version whose properties --
/// `buffer.chunk`, `uint64` sparse indices, free GLB v2 padding -- the
/// document's own text uses. A later minor version keeps them.
pub(crate) fn version_at_least_2_1(root: JsonRef<'_>) -> bool {
    root.get("asset")
        .and_then(|asset| asset.get("version"))
        .and_then(JsonRef::as_str)
        .and_then(parse_asset_version)
        .is_some_and(|version| version >= (2, 1))
}

pub(crate) fn parse_asset_version(value: &str) -> Option<(u32, u32)> {
    fn part(value: &str) -> Option<u32> {
        if value.is_empty()
            || value.len() > 9
            || value.len() > 1 && value.starts_with('0')
            || !value.bytes().all(|byte| byte.is_ascii_digit())
        {
            return None;
        }
        value.parse().ok()
    }
    let (major, minor) = value.split_once('.')?;
    Some((part(major)?, part(minor)?))
}

/// Typed view of a root-level glTF object.
#[derive(Clone, Copy)]
pub struct ObjectRef<'a, I> {
    index: I,
    value: JsonRef<'a>,
}
impl<'a, I: Copy> ObjectRef<'a, I> {
    /// Returns the typed index of this object.
    pub fn index(self) -> I {
        self.index
    }
    /// Returns the underlying lossless JSON object.
    pub fn value(self) -> JsonRef<'a> {
        self.value
    }
    /// Returns the optional glTF object name.
    pub fn name(self) -> Option<&'a str> {
        self.value.get("name").and_then(JsonRef::as_str)
    }
    /// Returns the object's unknown or extension fields.
    pub fn extensions(self) -> Option<JsonObject<'a>> {
        self.value.get("extensions").and_then(JsonRef::as_object)
    }
    /// Returns the object's application-defined extras value.
    pub fn extras(self) -> Option<JsonRef<'a>> {
        self.value.get("extras")
    }
}

macro_rules! typed_object {
    ($name:ident, $index:ident) => {
        #[derive(Clone, Copy)]
        #[doc = concat!("Typed view of a glTF `", stringify!($name), "` object.")]
        pub struct $name<'a>(ObjectRef<'a, $index>);
        impl<'a> $name<'a> {
            /// Returns the typed index of this object.
            pub fn index(self) -> $index {
                self.0.index()
            }
            /// Returns the underlying lossless JSON object.
            pub fn value(self) -> JsonRef<'a> {
                self.0.value()
            }
            /// Returns the optional glTF object name.
            pub fn name(self) -> Option<&'a str> {
                self.0.name()
            }
            /// Returns the object's application-defined extras value.
            pub fn extras(self) -> Option<JsonRef<'a>> {
                self.0.extras()
            }
            /// Returns the object's unknown or extension fields.
            pub fn extensions(self) -> Option<JsonObject<'a>> {
                self.0.extensions()
            }
        }
    };
}

typed_object!(Accessor, AccessorIndex);
typed_object!(Animation, AnimationIndex);
typed_object!(Buffer, BufferIndex);
typed_object!(BufferView, BufferViewIndex);
typed_object!(Camera, CameraIndex);
typed_object!(ExternalAsset, ExternalAssetIndex);
typed_object!(File, FileIndex);
typed_object!(Image, ImageIndex);
typed_object!(Material, MaterialIndex);
typed_object!(Mesh, MeshIndex);
typed_object!(Node, NodeIndex);
typed_object!(Sampler, SamplerIndex);
typed_object!(Scene, SceneIndex);
typed_object!(Shape, ShapeIndex);
typed_object!(Skin, SkinIndex);
typed_object!(Texture, TextureIndex);

impl<'a> Buffer<'a> {
    /// Returns the declared buffer length.
    pub fn byte_length(self) -> Option<u64> {
        self.value().get("byteLength").and_then(JsonRef::as_u64)
    }
    /// Returns the optional external buffer URI.
    pub fn uri(self) -> Option<&'a str> {
        self.value().get("uri").and_then(JsonRef::as_str)
    }
}

impl<'a> BufferView<'a> {
    /// Returns the referenced buffer index.
    pub fn buffer(self) -> Option<BufferIndex> {
        index_value(self.value(), "buffer").map(BufferIndex)
    }
    /// Returns the byte offset, defaulting to zero when omitted.
    pub fn byte_offset(self) -> u64 {
        self.value()
            .get("byteOffset")
            .and_then(JsonRef::as_u64)
            .unwrap_or(0)
    }
    /// Returns the declared view length.
    pub fn byte_length(self) -> Option<u64> {
        self.value().get("byteLength").and_then(JsonRef::as_u64)
    }
    /// Returns the optional interleaved byte stride.
    pub fn byte_stride(self) -> Option<u64> {
        self.value().get("byteStride").and_then(JsonRef::as_u64)
    }
}

impl<'a> Accessor<'a> {
    /// Returns the optional source buffer-view index.
    pub fn buffer_view(self) -> Option<BufferViewIndex> {
        index_value(self.value(), "bufferView").map(BufferViewIndex)
    }
    /// Returns the number of accessor elements.
    pub fn count(self) -> Option<u64> {
        self.value().get("count").and_then(JsonRef::as_u64)
    }
    /// Returns the typed component format.
    pub fn component_type(self) -> Option<ComponentType> {
        self.value()
            .get("componentType")
            .and_then(JsonRef::as_u64)
            .and_then(ComponentType::from_gltf)
    }
    /// Returns the accessor shape such as `SCALAR` or `VEC3`.
    pub fn accessor_type(self) -> Option<&'a str> {
        self.value().get("type").and_then(JsonRef::as_str)
    }
    /// Returns whether integer values are normalized on read.
    pub fn normalized(self) -> bool {
        self.value().get("normalized").and_then(JsonRef::as_bool) == Some(true)
    }
}

impl<'a> Image<'a> {
    /// Returns the optional image URI.
    pub fn uri(self) -> Option<&'a str> {
        self.value().get("uri").and_then(JsonRef::as_str)
    }
    /// Returns the optional image buffer-view index.
    pub fn buffer_view(self) -> Option<BufferViewIndex> {
        index_value(self.value(), "bufferView").map(BufferViewIndex)
    }
}

impl<'a> Texture<'a> {
    /// Returns the optional source image index.
    pub fn source(self) -> Option<ImageIndex> {
        index_value(self.value(), "source").map(ImageIndex)
    }
    /// Returns the optional sampler index.
    pub fn sampler(self) -> Option<SamplerIndex> {
        index_value(self.value(), "sampler").map(SamplerIndex)
    }
}

impl<'a> Node<'a> {
    /// Returns the optional mesh index.
    pub fn mesh(self) -> Option<MeshIndex> {
        index_value(self.value(), "mesh").map(MeshIndex)
    }
    /// Returns the optional camera index.
    pub fn camera(self) -> Option<CameraIndex> {
        index_value(self.value(), "camera").map(CameraIndex)
    }
    /// Returns the optional skin index.
    pub fn skin(self) -> Option<SkinIndex> {
        index_value(self.value(), "skin").map(SkinIndex)
    }
    /// Returns the optional external-asset index.
    pub fn external_asset(self) -> Option<ExternalAssetIndex> {
        index_value(self.value(), "externalAsset").map(ExternalAssetIndex)
    }
    /// Returns the optional node bounding-volume view.
    pub fn bounding_volume(self) -> Option<BoundingVolume<'a>> {
        self.value()
            .get("boundingVolume")
            .filter(|value| value.is_object())
            .map(BoundingVolume)
    }
    /// Iterates over child node indexes.
    pub fn children(self) -> impl Iterator<Item = NodeIndex> + 'a {
        self.value()
            .get("children")
            .and_then(JsonRef::as_array)
            .unwrap_or_default()
            .iter()
            .filter_map(JsonRef::as_u64)
            .filter_map(|index| usize::try_from(index).ok())
            .map(NodeIndex)
    }
}

impl<'a> Scene<'a> {
    /// Iterates over the scene's root node indexes.
    pub fn nodes(self) -> impl Iterator<Item = NodeIndex> + 'a {
        self.value()
            .get("nodes")
            .and_then(JsonRef::as_array)
            .unwrap_or_default()
            .iter()
            .filter_map(JsonRef::as_u64)
            .filter_map(|index| usize::try_from(index).ok())
            .map(NodeIndex)
    }
}

impl<'a> File<'a> {
    /// Returns the declared file MIME type.
    pub fn mime_type(self) -> Option<&'a str> {
        self.value().get("mimeType").and_then(JsonRef::as_str)
    }
    /// Returns the optional external file URI.
    pub fn uri(self) -> Option<&'a str> {
        self.value().get("uri").and_then(JsonRef::as_str)
    }
    /// Returns the optional embedded buffer-view index.
    pub fn buffer_view(self) -> Option<BufferViewIndex> {
        index_value(self.value(), "bufferView").map(BufferViewIndex)
    }
    /// Lists the aliases this file redirects for the URIs it contains.
    ///
    /// Each pair is a URI as it appears inside this file and the `files` entry
    /// to use instead. Aliases are not inherited by files nested deeper, and
    /// entries that are malformed are left out; validation rejects them.
    pub fn aliases(self) -> impl Iterator<Item = (&'a str, FileIndex)> {
        self.value()
            .get("aliases")
            .and_then(JsonRef::as_array)
            .unwrap_or_default()
            .iter()
            .filter_map(|entry| {
                Some((
                    entry.get("alias")?.as_str()?,
                    FileIndex(index_value(entry, "file")?),
                ))
            })
    }
}

impl<'a> ExternalAsset<'a> {
    /// Returns the packaged file index backing this asset.
    pub fn file(self) -> Option<FileIndex> {
        index_value(self.value(), "file").map(FileIndex)
    }
}

/// Typed view of a node's draft bounding-volume object.
#[derive(Clone, Copy)]
pub struct BoundingVolume<'a>(JsonRef<'a>);
impl<'a> BoundingVolume<'a> {
    /// Returns the underlying bounding-volume JSON object.
    pub fn value(self) -> JsonRef<'a> {
        self.0
    }
    /// Returns the referenced draft shape index.
    pub fn shape(self) -> Option<ShapeIndex> {
        index_value(self.0, "shape").map(ShapeIndex)
    }
}

impl<'a> Shape<'a> {
    /// Returns the shape discriminator.
    pub fn shape_type(self) -> Option<&'a str> {
        self.value().get("type").and_then(JsonRef::as_str)
    }
    /// Returns the shape definition under its discriminator key.
    pub fn definition(self) -> Option<JsonRef<'a>> {
        self.shape_type().and_then(|kind| self.value().get(kind))
    }
}

impl<'a> Mesh<'a> {
    /// Returns the number of primitives in the mesh.
    pub fn primitive_count(self) -> usize {
        self.value()
            .get("primitives")
            .and_then(JsonRef::as_array)
            .map_or(0, JsonArray::len)
    }
}

fn index_value(value: JsonRef<'_>, name: &str) -> Option<usize> {
    value
        .get(name)
        .and_then(JsonRef::as_u64)
        .and_then(|index| usize::try_from(index).ok())
}

/// Typed iterator over a root-level glTF array.
pub struct Objects<'a, I> {
    values: JsonArray<'a>,
    marker: PhantomData<I>,
}
impl<'a, I: From<usize> + Into<usize> + Copy> Objects<'a, I> {
    /// Returns the number of objects in the array.
    pub fn len(&self) -> usize {
        self.values.len()
    }
    /// Returns whether the array contains no objects.
    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }
    /// Returns an untyped object view for a typed array index.
    pub fn get(&self, index: I) -> Option<ObjectRef<'a, I>> {
        let index = index.into();
        self.values.get(index).map(|value| ObjectRef {
            index: I::from(index),
            value,
        })
    }
}
impl<'a, I: From<usize> + Into<usize> + Copy> IntoIterator for Objects<'a, I> {
    type Item = ObjectRef<'a, I>;
    type IntoIter = std::iter::Map<
        std::iter::Enumerate<JsonItems<'a>>,
        fn((usize, JsonRef<'a>)) -> ObjectRef<'a, I>,
    >;
    fn into_iter(self) -> Self::IntoIter {
        fn make<I: From<usize> + Into<usize> + Copy>(
            (index, value): (usize, JsonRef<'_>),
        ) -> ObjectRef<'_, I> {
            ObjectRef {
                index: I::from(index),
                value,
            }
        }
        self.values.iter().enumerate().map(make::<I>)
    }
}

macro_rules! index_conversions { ($($name:ident),+ $(,)?) => { $(impl From<usize> for $name { fn from(value: usize) -> Self { Self(value) } } impl From<$name> for usize { fn from(value: $name) -> Self { value.0 } })+ }; }
index_conversions!(
    AccessorIndex,
    AnimationIndex,
    BufferIndex,
    BufferViewIndex,
    CameraIndex,
    ExternalAssetIndex,
    FileIndex,
    ImageIndex,
    MaterialIndex,
    MeshIndex,
    NodeIndex,
    SamplerIndex,
    SceneIndex,
    ShapeIndex,
    SkinIndex,
    TextureIndex
);

/// Stable reference to a primitive in the lossless document.
#[derive(Clone, Copy)]
pub struct PrimitiveRef<'a> {
    document: &'a Document,
    mesh: MeshIndex,
    primitive: usize,
}
impl<'a> PrimitiveRef<'a> {
    /// Returns the mesh containing this primitive.
    pub fn mesh_index(self) -> MeshIndex {
        self.mesh
    }
    /// Returns the primitive's zero-based position within its mesh.
    pub fn primitive_index(self) -> usize {
        self.primitive
    }
    /// Returns the primitive's lossless JSON object.
    pub fn value(self) -> JsonRef<'a> {
        self.document
            .meshes()
            .get(self.mesh)
            .and_then(|mesh| mesh.value().get("primitives"))
            .and_then(JsonRef::as_array)
            .and_then(|primitives| primitives.get(self.primitive))
            .unwrap_or_default()
    }
    /// Returns the primitive attribute map.
    pub fn attributes(self) -> Option<JsonObject<'a>> {
        self.value().get("attributes").and_then(JsonRef::as_object)
    }
    /// Iterates over named primitive attribute accessor indexes.
    pub fn attribute_indices(self) -> impl Iterator<Item = (&'a str, AccessorIndex)> + 'a {
        self.attributes()
            .unwrap_or_default()
            .iter()
            .filter_map(|(semantic, value)| {
                value
                    .as_u64()
                    .and_then(|index| usize::try_from(index).ok())
                    .map(|index| (semantic, AccessorIndex(index)))
            })
    }
    /// Returns the optional index accessor.
    pub fn indices(self) -> Option<AccessorIndex> {
        index_value(self.value(), "indices").map(AccessorIndex)
    }
    /// Returns the optional material index.
    pub fn material(self) -> Option<MaterialIndex> {
        index_value(self.value(), "material").map(MaterialIndex)
    }
    /// Returns the primitive mode, defaulting to TRIANGLES (4). A `mode` that
    /// is not a `u32` integer reads as `u32::MAX`, which no reader accepts,
    /// rather than as the default it is not.
    pub fn mode(self) -> u32 {
        match self.value().get("mode") {
            None => 4,
            Some(mode) => mode
                .as_u64()
                .and_then(|mode| u32::try_from(mode).ok())
                .unwrap_or(u32::MAX),
        }
    }
    /// Iterates over morph-target attribute maps.
    pub fn morph_targets(self) -> impl Iterator<Item = JsonObject<'a>> + 'a {
        self.value()
            .get("targets")
            .and_then(JsonRef::as_array)
            .unwrap_or_default()
            .iter()
            .filter_map(JsonRef::as_object)
    }
    /// Returns a named primitive extension payload.
    pub fn extension(self, name: &str) -> Option<JsonRef<'a>> {
        self.value().get("extensions")?.get(name)
    }
}

/// The element of the root array `collection` a JSON pointer leads into, and
/// the rest of the pointer past its index: `/buffers/3/name` gives
/// `(3, "/name")` for `buffers`. `None` for a pointer outside the array or an
/// index [`JsonRef::pointer`] would not resolve.
#[cfg(feature = "write")]
pub(crate) fn pointer_into<'p>(collection: &str, pointer: &'p str) -> Option<(usize, &'p str)> {
    let rest = pointer
        .strip_prefix('/')?
        .strip_prefix(collection)?
        .strip_prefix('/')?;
    let (digits, rest) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
    if digits.is_empty()
        || !digits.bytes().all(|byte| byte.is_ascii_digit())
        || (digits.len() > 1 && digits.starts_with('0'))
    {
        return None;
    }
    Some((digits.parse().ok()?, rest))
}
