//! Shared glTF/GLB container and resource handling.

use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use crate::gltf_error::{GltfError, Result};

const GLB_MAGIC: u32 = 0x4654_6c67;
const GLB_VERSION_V2: u32 = 2;
const GLB_VERSION_V3: u32 = 3;
pub(crate) const GLB_CHUNK_JSON: u32 = 0x4e4f_534a;
pub(crate) const GLB_CHUNK_BIN: u32 = 0x004e_4942;
/// Version 3 starts every chunk on this boundary, counted from the file start.
const V3_CHUNK_ALIGNMENT: u64 = 8;

/// Container used by an input glTF document.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GltfContainerFormat {
    /// JSON glTF document.
    Gltf,
    /// Binary GLB 2.0 document.
    GlbV2,
    /// Draft glTF 2.1 binary container (GLB version 3).
    GlbV3,
}

/// Builds a GLB v2 or draft v3 container from serialized JSON and binary data.
///
/// ```
/// # use draco_gltf::{parse_gltf_container, GltfContainerFormat};
/// # use draco_gltf::container::build_glb_from_json;
/// let json = br#"{"asset":{"version":"2.0"}}"#;
/// let glb = build_glb_from_json(json, &[1, 2, 3], GltfContainerFormat::GlbV2)?;
/// let container = parse_gltf_container(&glb)?;
/// assert_eq!(container.format, GltfContainerFormat::GlbV2);
/// assert_eq!(&container.bin.unwrap()[..3], &[1, 2, 3]);
/// # Ok::<(), draco_gltf::GltfError>(())
/// ```
pub fn build_glb_from_json(
    json: &[u8],
    bin: &[u8],
    format: GltfContainerFormat,
) -> Result<Vec<u8>> {
    let bins: &[GlbChunkOut<'_>] = if bin.is_empty() {
        &[]
    } else {
        &[GlbChunkOut::bin(bin)]
    };
    build_glb_chunks(json, bins, format)
}

/// A chunk of a GLB container that no buffer stores its bytes in, kept so
/// that GLB output can write it back.
///
/// That is a chunk of a type this crate does not know, which the GLB
/// specification sets aside for extensions, and in version 3 also a BIN chunk
/// no `buffer.chunk` names or a JSON chunk after the document's own. Its bytes are carried unread; an extension that
/// uses it addresses it by `index`, which GLB output keeps where it can.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GlbExtraChunk {
    /// Index of the chunk in the file it was read from, counting from zero.
    pub index: usize,
    /// Four-byte chunk type.
    pub kind: u32,
    /// GLB v3 chunk encoding; zero is plain data, and version 2 has only that.
    pub encoding: u32,
    /// Chunk payload as the file declared it, including any version 2 padding.
    pub data: Vec<u8>,
}

impl GlbExtraChunk {
    /// Whether GLB v2 can hold this chunk as it is: it is not a second BIN
    /// or JSON chunk, has no version 3 encoding, and its length is a multiple
    /// of four, which version 2 would otherwise pad and so change.
    pub fn fits_glb_v2(&self) -> bool {
        self.kind != GLB_CHUNK_BIN
            && self.kind != GLB_CHUNK_JSON
            && self.encoding == 0
            && self.data.len().is_multiple_of(4)
    }
}

/// One chunk of a GLB container being written.
#[derive(Clone, Copy, Debug)]
pub(crate) struct GlbChunkOut<'a> {
    pub(crate) kind: u32,
    pub(crate) encoding: u32,
    pub(crate) data: &'a [u8],
}

impl<'a> GlbChunkOut<'a> {
    pub(crate) fn bin(data: &'a [u8]) -> Self {
        Self {
            kind: GLB_CHUNK_BIN,
            encoding: 0,
            data,
        }
    }

    pub(crate) fn json(data: &'a [u8]) -> Self {
        Self {
            kind: GLB_CHUNK_JSON,
            encoding: 0,
            data,
        }
    }

    /// A plain chunk of `kind` holding a buffer's bytes.
    pub(crate) fn buffer(kind: u32, data: &'a [u8]) -> Self {
        Self {
            kind,
            encoding: 0,
            data,
        }
    }

    pub(crate) fn extra(chunk: &'a GlbExtraChunk) -> Self {
        Self {
            kind: chunk.kind,
            encoding: chunk.encoding,
            data: &chunk.data,
        }
    }

    pub(crate) fn is_bin(self) -> bool {
        self.kind == GLB_CHUNK_BIN
    }
}

/// Builds a GLB container whose chunk `i + 1` is `chunks[i]`, the JSON chunk
/// being chunk 0.
pub(crate) fn build_glb_chunks(
    json: &[u8],
    chunks: &[GlbChunkOut<'_>],
    format: GltfContainerFormat,
) -> Result<Vec<u8>> {
    let all: Vec<GlbChunkOut<'_>> = std::iter::once(GlbChunkOut {
        kind: GLB_CHUNK_JSON,
        encoding: 0,
        data: json,
    })
    .chain(chunks.iter().copied())
    .collect();
    build_glb(&all, format)
}

/// Builds a GLB container of `chunks` in order, the JSON chunk among them.
pub(crate) fn build_glb(
    chunks: &[GlbChunkOut<'_>],
    format: GltfContainerFormat,
) -> Result<Vec<u8>> {
    if !matches!(
        format,
        GltfContainerFormat::GlbV2 | GltfContainerFormat::GlbV3
    ) {
        return Err(GltfError::InvalidGlb(
            "GLB output requires a GLB format".into(),
        ));
    }
    let v3 = format == GltfContainerFormat::GlbV3;
    if !v3 {
        if chunks.iter().filter(|chunk| chunk.is_bin()).count() > 1 {
            return Err(GltfError::InvalidGlb(
                "GLB v2 holds at most one BIN chunk".into(),
            ));
        }
        if chunks.iter().any(|chunk| chunk.encoding != 0) {
            return Err(GltfError::InvalidGlb(
                "GLB v2 cannot hold a chunk with a version 3 encoding".into(),
            ));
        }
    }
    // Version 2 pads every chunk to four bytes inside its declared length,
    // JSON with spaces and BIN with zeros. Version 3 declares the payload's
    // own length: the first payload starts aligned, and only the gap before a
    // following chunk is padded, outside the declared length, so that chunk
    // starts on the next eight-byte boundary too.
    //
    // A version 2 JSON chunk that leads another is padded on to four bytes
    // past a multiple of eight, so the payload after it, at 28 bytes plus
    // that length, starts on eight as version 3 starts every payload: a
    // reader that maps the BIN chunk in place gets 8-byte components
    // aligned. The JSON chunk takes the padding because only spaces are free
    // to add; a BIN chunk of glTF 2.0 may outgrow its buffer by three bytes.
    let layout = |index: usize, bytes: &[u8]| -> (usize, usize) {
        if !v3 {
            let length = bytes.len().next_multiple_of(4);
            let leads = index == 0 && chunks[0].kind == GLB_CHUNK_JSON && chunks.len() > 1;
            if leads && length.is_multiple_of(8) {
                (length + 4, 0)
            } else {
                (length, 0)
            }
        } else if index + 1 < chunks.len() {
            (bytes.len(), (8 - bytes.len() % 8) % 8)
        } else {
            (bytes.len(), 0)
        }
    };
    let header: usize = if v3 { 16 } else { 12 };
    let chunk_header: usize = if v3 { 16 } else { 8 };
    let total = chunks
        .iter()
        .enumerate()
        .try_fold(header, |total, (index, chunk)| {
            let (length, gap) = layout(index, chunk.data);
            total
                .checked_add(chunk_header)?
                .checked_add(length)?
                .checked_add(gap)
        })
        .ok_or_else(|| GltfError::ResourceLimitExceeded("GLB length overflow".into()))?;
    if v3 && (total as u64) >> 63 != 0 {
        return Err(GltfError::ResourceLimitExceeded(
            "GLB v3 length exceeds 63 bits".into(),
        ));
    }
    let mut out = Vec::new();
    out.try_reserve_exact(total)
        .map_err(|_| GltfError::ResourceLimitExceeded("GLB allocation failed".into()))?;
    out.extend_from_slice(&GLB_MAGIC.to_le_bytes());
    out.extend_from_slice(&(if v3 { 3u32 } else { 2u32 }).to_le_bytes());
    if v3 {
        out.extend_from_slice(&(total as u64).to_le_bytes());
    } else {
        out.extend_from_slice(
            &u32::try_from(total)
                .map_err(|_| GltfError::ResourceLimitExceeded("GLB v2 exceeds u32".into()))?
                .to_le_bytes(),
        );
    }
    for (index, chunk) in chunks.iter().enumerate() {
        let (kind, bytes) = (chunk.kind, chunk.data);
        let (length, gap) = layout(index, bytes);
        if v3 {
            out.extend_from_slice(&kind.to_le_bytes());
            out.extend_from_slice(&chunk.encoding.to_le_bytes());
            out.extend_from_slice(&(length as u64).to_le_bytes());
        } else {
            out.extend_from_slice(
                &u32::try_from(length)
                    .map_err(|_| {
                        GltfError::ResourceLimitExceeded("GLB v2 chunk exceeds u32".into())
                    })?
                    .to_le_bytes(),
            );
            out.extend_from_slice(&kind.to_le_bytes());
        }
        out.extend_from_slice(bytes);
        let fill = if kind == GLB_CHUNK_JSON && !v3 {
            b' '
        } else {
            0
        };
        out.resize(out.len() + (length - bytes.len()) + gap, fill);
    }
    debug_assert_eq!(out.len(), total);
    Ok(out)
}

#[cfg(test)]
mod glb_tests {
    use super::*;

    #[test]
    fn glb_v3_builder_roundtrips_container_layout() {
        let bytes = build_glb_from_json(
            br#"{"asset":{"version":"2.1"}}"#,
            &[1, 2, 3],
            GltfContainerFormat::GlbV3,
        )
        .unwrap();
        let parsed = parse_gltf_container(&bytes).unwrap();
        assert_eq!(parsed.format, GltfContainerFormat::GlbV3);
        assert_eq!(parsed.bin.unwrap()[..3], [1, 2, 3]);
    }

    #[test]
    fn range_reader_materializes_only_selected_v3_chunk() {
        let bytes = build_glb_from_json(
            br#"{"asset":{"version":"2.1"}}"#,
            &[1, 2, 3, 4],
            GltfContainerFormat::GlbV3,
        )
        .unwrap();
        let mut reader = GlbRangeReader::open(std::io::Cursor::new(bytes)).unwrap();
        assert_eq!(reader.layout().chunks.len(), 2);
        let bin = reader.layout().chunks[1];
        assert_eq!(reader.read_chunk(bin, Some(4)).unwrap(), [1, 2, 3, 4]);
        assert!(reader.read_chunk(bin, Some(3)).is_err());
    }

    fn u32_at(bytes: &[u8], offset: usize) -> u32 {
        u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap())
    }

    fn u64_at(bytes: &[u8], offset: usize) -> u64 {
        u64::from_le_bytes(bytes[offset..offset + 8].try_into().unwrap())
    }

    /// The draft's version 3 chunk header is `chunkType`, `chunkEncoding`,
    /// `chunkLength`, in that order, and every chunk starts 8-byte aligned.
    #[test]
    fn glb_v3_chunks_carry_the_header_the_draft_defines() {
        let json = br#"{"asset":{"version":"2.1"}}"#;
        let bytes = build_glb_from_json(json, &[1, 2, 3], GltfContainerFormat::GlbV3).unwrap();
        assert_eq!(u32_at(&bytes, 4), 3);
        assert_eq!(u64_at(&bytes, 8), bytes.len() as u64);

        assert_eq!(u32_at(&bytes, 16), GLB_CHUNK_JSON);
        assert_eq!(u32_at(&bytes, 20), 0, "chunkEncoding");
        let json_length = u64_at(&bytes, 24) as usize;
        assert_eq!(json_length, json.len());
        let json_end = 32 + json_length;
        let bin_header = json_end.next_multiple_of(8);
        assert!(bytes[json_end..bin_header].iter().all(|&byte| byte == 0));

        assert_eq!(u32_at(&bytes, bin_header), GLB_CHUNK_BIN);
        assert_eq!(u32_at(&bytes, bin_header + 4), 0, "chunkEncoding");
        assert_eq!(u64_at(&bytes, bin_header + 8), 3);
        assert_eq!(&bytes[bin_header + 16..], [1, 2, 3]);
    }

    /// A v3 chunk's length is not padded to anything: the next chunk starts at
    /// the next 8-byte boundary after its end, with the gap outside both.
    #[test]
    fn glb_v3_reads_chunks_that_end_before_the_next_aligned_start() {
        let json = br#"{"asset":{"version":"2.1"}}"#;
        assert_eq!(json.len() % 8, 3);
        let bin = [9u8, 8, 7];
        let json_end = 32 + json.len();
        let bin_start = json_end.next_multiple_of(8);
        let total = bin_start + 16 + bin.len();

        let mut file = Vec::new();
        file.extend_from_slice(&GLB_MAGIC.to_le_bytes());
        file.extend_from_slice(&GLB_VERSION_V3.to_le_bytes());
        file.extend_from_slice(&(total as u64).to_le_bytes());
        file.extend_from_slice(&GLB_CHUNK_JSON.to_le_bytes());
        file.extend_from_slice(&0u32.to_le_bytes());
        file.extend_from_slice(&(json.len() as u64).to_le_bytes());
        file.extend_from_slice(json);
        file.resize(bin_start, 0);
        file.extend_from_slice(&GLB_CHUNK_BIN.to_le_bytes());
        file.extend_from_slice(&0u32.to_le_bytes());
        file.extend_from_slice(&(bin.len() as u64).to_le_bytes());
        file.extend_from_slice(&bin);
        assert_eq!(file.len(), total);

        let parsed = parse_gltf_container(&file).unwrap();
        assert_eq!(parsed.json, json);
        assert_eq!(parsed.bin.unwrap(), bin);

        let mut reader = GlbRangeReader::open(std::io::Cursor::new(file)).unwrap();
        let chunks = reader.layout().chunks.clone();
        assert_eq!(chunks.len(), 2);
        assert_eq!(chunks[1].offset, bin_start as u64 + 16);
        assert_eq!(reader.read_chunk(chunks[1], None).unwrap(), bin);
    }

    #[test]
    fn glb_v3_refuses_a_chunk_encoding_it_does_not_know() {
        let mut bytes = build_glb_from_json(
            br#"{"asset":{"version":"2.1"}}"#,
            &[1, 2, 3, 4],
            GltfContainerFormat::GlbV3,
        )
        .unwrap();
        bytes[20] = 1;
        assert!(parse_gltf_container(&bytes).is_err());
        let mut reader = GlbRangeReader::open(std::io::Cursor::new(bytes)).unwrap();
        let main_json = reader.layout().chunks[0];
        assert_eq!(main_json.encoding, 1);
        assert!(reader.read_chunk(main_json, None).is_err());
    }
}

impl GltfContainerFormat {
    /// Whether this is either binary GLB container version.
    pub const fn is_glb(self) -> bool {
        matches!(self, Self::GlbV2 | Self::GlbV3)
    }
}

/// A BIN chunk of a GLB container and its position among the chunks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GlbBinChunk<'a> {
    /// Index of the chunk in the file, counting every chunk from zero.
    ///
    /// This is the number a glTF `buffer.chunk` property names.
    pub index: usize,
    /// Chunk payload, including any trailing padding.
    pub data: &'a [u8],
}

/// Borrowed, strictly parsed glTF container.
#[derive(Clone, Debug)]
pub struct GltfContainer<'a> {
    /// Input container kind.
    pub format: GltfContainerFormat,
    /// JSON document bytes (including legal GLB JSON padding).
    pub json: &'a [u8],
    /// The BIN chunk at chunk index 1, which buffer 0 uses when it names
    /// neither a `chunk` nor a `uri`. Also listed in [`Self::bin_chunks`].
    pub bin: Option<&'a [u8]>,
    /// Every BIN chunk, in file order. Version 2 has at most one.
    pub bin_chunks: Vec<GlbBinChunk<'a>>,
}

/// A chunk address in a seekable GLB input. No chunk bytes are materialized.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GlbChunkDescriptor {
    /// Absolute byte offset of chunk payload.
    pub offset: u64,
    /// Payload length in bytes.
    pub length: u64,
    /// Four-byte chunk kind.
    pub kind: u32,
    /// GLB v3 chunk encoding. Zero denotes plain payload bytes.
    pub encoding: u32,
}

/// Metadata for a seekable GLB input, suitable for range-based resource loading.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GlbLayout {
    /// Container version represented by this layout.
    pub format: GltfContainerFormat,
    /// Declared total container length.
    pub length: u64,
    /// Ordered chunk descriptors.
    pub chunks: Vec<GlbChunkDescriptor>,
}

/// Seekable, range-backed GLB source.
///
/// Opening the source reads only headers and chunk descriptors. Callers choose
/// which chunk to materialize and can enforce an independent quota for each
/// range; this is the non-slice path for GLB v3 files larger than addressable
/// memory.
pub struct GlbRangeReader<R> {
    input: R,
    layout: GlbLayout,
}

impl<R: Read + Seek> GlbRangeReader<R> {
    /// Inspects a seekable source without materializing chunk payloads.
    pub fn open(mut input: R) -> Result<Self> {
        let layout = inspect_glb(&mut input)?;
        Ok(Self { input, layout })
    }

    /// Returns the inspected container layout.
    pub fn layout(&self) -> &GlbLayout {
        &self.layout
    }

    /// Materializes one described chunk after checking the caller's limit.
    pub fn read_chunk(
        &mut self,
        descriptor: GlbChunkDescriptor,
        max_bytes: Option<usize>,
    ) -> Result<Vec<u8>> {
        if !self.layout.chunks.contains(&descriptor) {
            return Err(GltfError::InvalidGlb(
                "GLB chunk does not belong to this source".into(),
            ));
        }
        if descriptor.encoding != 0 {
            return Err(unsupported_chunk_encoding());
        }
        let length = usize::try_from(descriptor.length).map_err(|_| {
            GltfError::ResourceLimitExceeded("GLB chunk exceeds this platform".into())
        })?;
        check_limit(length, max_bytes, "GLB chunk")?;
        let mut bytes = Vec::new();
        bytes
            .try_reserve_exact(length)
            .map_err(|_| GltfError::ResourceLimitExceeded("GLB chunk allocation failed".into()))?;
        bytes.resize(length, 0);
        self.input.seek(SeekFrom::Start(descriptor.offset))?;
        self.input.read_exact(&mut bytes)?;
        Ok(bytes)
    }

    /// Returns the underlying seekable source.
    pub fn into_inner(self) -> R {
        self.input
    }
}

/// Inspects GLB v2/v3 headers from a seekable source without allocating chunks.
pub fn inspect_glb<R: Read + Seek>(input: &mut R) -> Result<GlbLayout> {
    input.seek(SeekFrom::Start(0))?;
    let magic = read_u32_stream(input)?;
    if magic != GLB_MAGIC {
        return Err(GltfError::InvalidGlb("input is not a GLB container".into()));
    }
    let version = read_u32_stream(input)?;
    let (format, length, header, chunk_header) = match version {
        GLB_VERSION_V2 => (
            GltfContainerFormat::GlbV2,
            u64::from(read_u32_stream(input)?),
            12u64,
            8u64,
        ),
        GLB_VERSION_V3 => (
            GltfContainerFormat::GlbV3,
            read_u64_stream(input)?,
            16u64,
            16u64,
        ),
        _ => {
            return Err(GltfError::InvalidGlb(format!(
                "unsupported GLB version {version}"
            )))
        }
    };
    let actual = input.seek(SeekFrom::End(0))?;
    if format == GltfContainerFormat::GlbV3 && length >> 63 != 0 {
        return Err(GltfError::InvalidGlb(
            "GLB v3 length exceeds 63 bits".into(),
        ));
    }
    if actual != length {
        return Err(GltfError::InvalidGlb(
            "GLB header length does not match stream length".into(),
        ));
    }
    input.seek(SeekFrom::Start(header))?;
    let mut chunks = Vec::new();
    let mut offset = header;
    while offset < length {
        if length - offset < chunk_header {
            return Err(GltfError::InvalidGlb("partial GLB chunk header".into()));
        }
        let (chunk_length, kind, encoding) = if format == GltfContainerFormat::GlbV3 {
            let kind = read_u32_stream(input)?;
            let encoding = read_u32_stream(input)?;
            (read_u64_stream(input)?, kind, encoding)
        } else {
            let chunk_length = u64::from(read_u32_stream(input)?);
            (chunk_length, read_u32_stream(input)?, 0)
        };
        if format == GltfContainerFormat::GlbV3 && chunk_length >> 63 != 0 {
            return Err(GltfError::InvalidGlb(
                "GLB v3 chunk length exceeds 63 bits".into(),
            ));
        }
        let aligned_length = format == GltfContainerFormat::GlbV3 || chunk_length % 4 == 0;
        if !aligned_length || chunk_length > length - offset - chunk_header {
            return Err(GltfError::InvalidGlb("invalid GLB chunk length".into()));
        }
        chunks.push(GlbChunkDescriptor {
            offset: offset + chunk_header,
            length: chunk_length,
            kind,
            encoding,
        });
        offset = offset
            .checked_add(chunk_header)
            .and_then(|value| value.checked_add(chunk_length))
            .ok_or_else(|| GltfError::InvalidGlb("GLB chunk offset overflow".into()))?;
        if format == GltfContainerFormat::GlbV3 {
            // The gap up to the next 8-byte boundary belongs to no chunk.
            offset = offset.next_multiple_of(V3_CHUNK_ALIGNMENT);
        }
        input.seek(SeekFrom::Start(offset))?;
    }
    Ok(GlbLayout {
        format,
        length,
        chunks,
    })
}

/// Optional resource quotas. `None` means unlimited.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ResourceLimits {
    /// Maximum decoded size of any one resource.
    pub max_resource_bytes: Option<usize>,
    /// Maximum decoded size of all glTF buffers combined.
    ///
    /// Every buffer holds bytes of its own, so buffers sharing one GLB chunk
    /// each count what they read of it: a short document can declare many
    /// buffers over one large chunk, and this is the bound on what it can
    /// make a reader allocate.
    pub max_total_buffer_bytes: Option<usize>,
    /// Maximum decoded image pixel count. Image decoders enforce this limit.
    pub max_image_pixels: Option<u64>,
    /// Maximum number of explicit nested glTF assets on one `files` chain.
    ///
    /// The document layer owns graph traversal; this quota bounds each
    /// caller-directed chain without triggering implicit recursion.
    pub max_external_asset_depth: Option<usize>,
}

/// One glTF `buffers[]` declaration, independent of a JSON front end.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GltfBufferReference<'a> {
    /// Optional data or companion-resource URI.
    pub uri: Option<&'a str>,
    /// Optional index of the GLB chunk holding the buffer (`buffer.chunk`).
    pub chunk: Option<usize>,
    /// Declared `byteLength` of the logical buffer, excluding GLB padding.
    pub byte_length: usize,
    /// `EXT_meshopt_compression` fallback buffer: it carries no stored bytes
    /// and starts out zeroed, waiting for its buffer views to be decoded.
    pub meshopt_fallback: bool,
    /// The document is glTF 2.1, whose GLB v2 alignment padding after
    /// `byte_length` may hold any bytes. glTF 2.0 requires zeros there.
    pub any_glb_v2_padding: bool,
}

/// Synchronous resolver for non-data resource URIs.
pub trait ResourceResolver {
    /// Resolve `uri` to its exact bytes.
    fn resolve(&self, uri: &str) -> Result<Vec<u8>>;

    /// Resolve with a decoded-byte limit when the implementation can preflight
    /// it. The default preserves compatibility for custom resolvers and checks
    /// their returned bytes; filesystem resolvers override this to check file
    /// metadata before allocating.
    fn resolve_with_limit(&self, uri: &str, max_bytes: Option<usize>) -> Result<Vec<u8>> {
        let data = self.resolve(uri)?;
        check_limit(data.len(), max_bytes, uri)?;
        Ok(data)
    }
}

/// Resolve a data or companion-resource URI with an optional byte quota.
pub fn resolve_resource_uri(
    uri: &str,
    resolver: Option<&dyn ResourceResolver>,
    max_bytes: Option<usize>,
) -> Result<Vec<u8>> {
    if uri.starts_with("data:") {
        return decode_data_uri(uri, max_bytes);
    }
    let resolver = resolver.ok_or_else(|| GltfError::ExternalResourceDenied(uri.to_owned()))?;
    resolver.resolve_with_limit(uri, max_bytes)
}

impl<F> ResourceResolver for F
where
    F: Fn(&str) -> Result<Vec<u8>>,
{
    fn resolve(&self, uri: &str) -> Result<Vec<u8>> {
        self(uri)
    }
}

/// Policy used by [`FileResourceResolver`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ExternalFilePolicy {
    /// Reject every external file URI.
    #[default]
    Deny,
    /// Allow paths outside the base directory.
    Allow,
    /// Require resolved paths to remain below the base directory.
    ConfineToBase,
}

/// Filesystem resolver used by convenience file-loading APIs.
#[derive(Clone, Debug)]
pub struct FileResourceResolver {
    base: PathBuf,
    policy: ExternalFilePolicy,
}

impl FileResourceResolver {
    /// Create a resolver rooted at `base`.
    pub fn new(base: impl Into<PathBuf>, policy: ExternalFilePolicy) -> Self {
        Self {
            base: base.into(),
            policy,
        }
    }
}

impl ResourceResolver for FileResourceResolver {
    fn resolve(&self, uri: &str) -> Result<Vec<u8>> {
        self.resolve_with_limit(uri, None)
    }

    fn resolve_with_limit(&self, uri: &str, max_bytes: Option<usize>) -> Result<Vec<u8>> {
        if self.policy == ExternalFilePolicy::Deny {
            return Err(GltfError::ExternalResourceDenied(uri.to_owned()));
        }
        if uri.contains("://") || uri.starts_with("data:") {
            return Err(GltfError::Unsupported(format!(
                "unsupported external resource URI: {uri}"
            )));
        }

        let decoded = percent_decode(uri)?;
        let decoded = std::str::from_utf8(&decoded).map_err(|_| {
            GltfError::InvalidGltf("external resource path is not valid UTF-8".into())
        })?;
        let candidate = self.base.join(Path::new(decoded));
        if self.policy == ExternalFilePolicy::ConfineToBase {
            let base = self.base.canonicalize()?;
            let path = candidate.canonicalize()?;
            if !path.starts_with(&base) {
                return Err(GltfError::ExternalResourceDenied(uri.to_owned()));
            }
            return read_file_fallibly(&path, max_bytes);
        }
        read_file_fallibly(&candidate, max_bytes)
    }
}

fn read_file_fallibly(path: &Path, max_bytes: Option<usize>) -> Result<Vec<u8>> {
    let length_u64 = fs::metadata(path)?.len();
    let length = usize::try_from(length_u64).map_err(|_| {
        GltfError::ResourceLimitExceeded(format!(
            "{} is too large for this platform",
            path.display()
        ))
    })?;
    check_limit(length, max_bytes, &path.display().to_string())?;

    let mut data = Vec::new();
    data.try_reserve_exact(length).map_err(|_| {
        GltfError::ResourceLimitExceeded(format!("{} allocation failed", path.display()))
    })?;
    data.resize(length, 0);
    let mut file = File::open(path)?;
    file.read_exact(&mut data)?;
    let mut extra = [0u8; 1];
    if file.read(&mut extra)? != 0 {
        return Err(GltfError::InvalidGltf(format!(
            "resource {} grew while it was read",
            path.display()
        )));
    }
    Ok(data)
}

/// Strictly parse JSON glTF, GLB 2.0, or the draft GLB 3 container.
pub fn parse_gltf_container(data: &[u8]) -> Result<GltfContainer<'_>> {
    if data.len() < 4 || read_u32(data, 0)? != GLB_MAGIC {
        return Ok(GltfContainer {
            format: GltfContainerFormat::Gltf,
            json: data,
            bin: None,
            bin_chunks: Vec::new(),
        });
    }
    if data.len() < 12 {
        return Err(GltfError::InvalidGlb(
            "file is too small for a GLB header".into(),
        ));
    }
    let version = read_u32(data, 4)?;
    if version == GLB_VERSION_V3 {
        return parse_glb_v3(data).map(|(container, _)| container);
    }
    if version != GLB_VERSION_V2 {
        return Err(GltfError::InvalidGlb(format!(
            "unsupported GLB version {version}"
        )));
    }
    let declared = usize::try_from(read_u32(data, 8)?)
        .map_err(|_| GltfError::InvalidGlb("GLB length cannot fit usize".into()))?;
    if declared != data.len() {
        return Err(GltfError::InvalidGlb(
            "GLB header length does not match file length".into(),
        ));
    }

    let mut offset = 12usize;
    let mut chunk_index = 0usize;
    let mut json = None;
    let mut bin = None;
    let mut bin_chunks = Vec::new();
    while offset < declared {
        let header_end = offset
            .checked_add(8)
            .filter(|end| *end <= declared)
            .ok_or_else(|| GltfError::InvalidGlb("partial GLB chunk header".into()))?;
        let length = usize::try_from(read_u32(data, offset)?)
            .map_err(|_| GltfError::InvalidGlb("chunk length cannot fit usize".into()))?;
        let kind = read_u32(data, offset + 4)?;
        if !length.is_multiple_of(4) {
            return Err(GltfError::InvalidGlb(
                "GLB chunk length is not 4-byte aligned".into(),
            ));
        }
        let end = header_end
            .checked_add(length)
            .filter(|end| *end <= declared)
            .ok_or_else(|| GltfError::InvalidGlb("GLB chunk extends past file end".into()))?;
        let bytes = &data[header_end..end];
        match kind {
            GLB_CHUNK_JSON => {
                if chunk_index != 0 || json.replace(bytes).is_some() {
                    return Err(GltfError::InvalidGlb(
                        "JSON must be the first and only JSON chunk".into(),
                    ));
                }
                // JSON permits trailing whitespace, which is indistinguishable
                // from the space bytes used to pad a GLB JSON chunk. Keep the
                // full chunk for the JSON parser and reject only an empty chunk
                // here; malformed trailing bytes are rejected during parsing.
                if !bytes
                    .iter()
                    .any(|byte| !matches!(byte, b' ' | b'\t' | b'\r' | b'\n'))
                {
                    return Err(GltfError::InvalidGlb("JSON chunk is empty".into()));
                }
            }
            GLB_CHUNK_BIN => {
                if chunk_index != 1 || bin.replace(bytes).is_some() {
                    return Err(GltfError::InvalidGlb(
                        "BIN must be the second and only BIN chunk".into(),
                    ));
                }
                bin_chunks.push(GlbBinChunk {
                    index: chunk_index,
                    data: bytes,
                });
            }
            _ => {
                if chunk_index == 0 {
                    return Err(GltfError::InvalidGlb("JSON chunk must be first".into()));
                }
            }
        }
        offset = end;
        chunk_index += 1;
    }

    Ok(GltfContainer {
        format: GltfContainerFormat::GlbV2,
        json: json.ok_or_else(|| GltfError::InvalidGlb("GLB has no JSON chunk".into()))?,
        bin,
        bin_chunks,
    })
}

/// Parses the draft GLB v3 wire format. Its header is
/// `magic:u32, version:u32, length:u64`; each chunk header is
/// `type:u32, encoding:u32, length:u64`, and every chunk starts on an 8-byte
/// boundary, so a chunk's length is not padded and the gap after it belongs to
/// no chunk. `encoding` zero means plain data; any other value needs a decoder
/// this crate does not have.
fn parse_glb_v3(data: &[u8]) -> Result<(GltfContainer<'_>, GlbLayout)> {
    let layout = inspect_glb(&mut std::io::Cursor::new(data))?;
    let json_index = layout
        .chunks
        .iter()
        .position(|chunk| chunk.kind == GLB_CHUNK_JSON)
        .ok_or_else(|| GltfError::InvalidGlb("GLB v3 has no JSON chunk".into()))?;
    let json = read_chunk_slice(data, layout.chunks[json_index])?;
    if json
        .iter()
        .all(|byte| matches!(byte, b' ' | b'\t' | b'\r' | b'\n'))
    {
        return Err(GltfError::InvalidGlb("GLB v3 JSON chunk is empty".into()));
    }
    let mut bin = None;
    let mut bin_chunks = Vec::new();
    for (index, &chunk) in layout.chunks.iter().enumerate() {
        if chunk.kind == GLB_CHUNK_BIN && chunk.encoding == 0 {
            let data = read_chunk_slice(data, chunk)?;
            if index == 1 && json_index == 0 {
                bin = Some(data);
            }
            bin_chunks.push(GlbBinChunk { index, data });
        }
    }
    Ok((
        GltfContainer {
            format: GltfContainerFormat::GlbV3,
            json,
            bin,
            bin_chunks,
        },
        layout,
    ))
}

fn unsupported_chunk_encoding() -> GltfError {
    GltfError::InvalidGlb(
        "GLB v3 chunk encoding is not plain and this crate cannot decode it".into(),
    )
}

/// Copies every chunk of `layout` that is neither the document's JSON chunk
/// nor the storage of one of `references`, whatever its type or encoding, each under
/// `max_bytes` and all of them under `max_total`.
///
/// A buffer stores its bytes in the chunk its `chunk` names, and buffer 0
/// with neither `chunk` nor `uri` in a BIN chunk at index 1, as
/// [`buffer_chunk`] reads them. An empty plain BIN chunk carries nothing, and
/// is what GLB v3 output fills an unused index with, so it is not kept.
pub(crate) fn read_extra_glb_chunks(
    data: &[u8],
    layout: &GlbLayout,
    references: &[GltfBufferReference<'_>],
    max_bytes: Option<usize>,
    max_total: Option<usize>,
) -> Result<Vec<GlbExtraChunk>> {
    // One flag per chunk: the chunk count is bounded by the input's length,
    // while a lookup per chunk in a per-buffer list would multiply two counts
    // the input chooses.
    let mut owned = vec![false; layout.chunks.len()];
    for chunk in references.iter().filter_map(|buffer| buffer.chunk) {
        if let Some(flag) = owned.get_mut(chunk) {
            *flag = true;
        }
    }
    // Buffer 0 without `uri` or `chunk` reads chunk 1 only behind a JSON
    // chunk 0, as the readers do; otherwise chunk 1 is nobody's and kept.
    if references
        .first()
        .is_some_and(|buffer| buffer.uri.is_none() && buffer.chunk.is_none())
        && layout
            .chunks
            .first()
            .is_some_and(|chunk| chunk.kind == GLB_CHUNK_JSON)
        && layout
            .chunks
            .get(1)
            .is_some_and(|chunk| chunk.kind == GLB_CHUNK_BIN)
    {
        owned[1] = true;
    }
    // The first JSON chunk is the document; a later one is content a buffer
    // may name, and kept like any other chunk when none does.
    let main_json = layout
        .chunks
        .iter()
        .position(|chunk| chunk.kind == GLB_CHUNK_JSON);
    let mut extras = Vec::new();
    // What the import keeps per chunk no buffer holds counts against the
    // total along with the payloads: the type and length it records for every
    // chunk, and the record of each extra one. An empty chunk costs a header
    // in the file and more than that in memory, so without this a file of
    // empty chunks would allocate several times its size outside every quota.
    let mut total = 0usize;
    let mut charge = |bytes: usize| {
        total = total
            .checked_add(bytes)
            .ok_or_else(|| GltfError::ResourceLimitExceeded("GLB extra chunks overflow".into()))?;
        check_limit(total, max_total, "glTF buffers and GLB extra chunks total")
    };
    for (index, chunk) in layout.chunks.iter().enumerate() {
        if Some(index) == main_json || owned[index] {
            continue;
        }
        charge(std::mem::size_of::<(u32, u64)>())?;
        if chunk.kind == GLB_CHUNK_BIN && chunk.encoding == 0 && chunk.length == 0 {
            continue;
        }
        // inspect_glb established that both ends lie inside this byte slice.
        let bytes = &data[chunk.offset as usize..(chunk.offset + chunk.length) as usize];
        check_limit(bytes.len(), max_bytes, "GLB extra chunk")?;
        charge(
            bytes
                .len()
                .saturating_add(std::mem::size_of::<GlbExtraChunk>()),
        )?;
        let mut copy = Vec::new();
        copy.try_reserve_exact(bytes.len()).map_err(|_| {
            GltfError::ResourceLimitExceeded("GLB extra chunk allocation failed".into())
        })?;
        copy.extend_from_slice(bytes);
        extras.push(GlbExtraChunk {
            index,
            kind: chunk.kind,
            encoding: chunk.encoding,
            data: copy,
        });
    }
    Ok(extras)
}

fn read_chunk_slice(data: &[u8], chunk: GlbChunkDescriptor) -> Result<&[u8]> {
    if chunk.encoding != 0 {
        return Err(unsupported_chunk_encoding());
    }
    // inspect_glb established that both ends lie inside this byte slice.
    Ok(&data[chunk.offset as usize..(chunk.offset + chunk.length) as usize])
}

pub(crate) fn parse_gltf_container_with_layout(
    data: &[u8],
) -> Result<(GltfContainer<'_>, Option<GlbLayout>)> {
    if read_u32(data, 0).ok() == Some(GLB_MAGIC) && read_u32(data, 4).ok() == Some(GLB_VERSION_V3) {
        return parse_glb_v3(data).map(|(container, layout)| (container, Some(layout)));
    }
    parse_gltf_container(data).map(|container| (container, None))
}

/// Parses only the JSON and optional BIN slices from a GLB container.
///
/// This keeps strict GLB container checks available to callers that do not need
/// to construct a document model.
pub fn parse_glb_json_and_bin(data: &[u8]) -> Result<(&[u8], Option<&[u8]>)> {
    if data.len() < 4
        || u32::from_le_bytes(
            data[0..4]
                .try_into()
                .map_err(|_| GltfError::InvalidGlb("short GLB magic".into()))?,
        ) != GLB_MAGIC
    {
        return Err(GltfError::InvalidGlb("input is not a GLB container".into()));
    }
    if data.len() < 12 {
        return Err(GltfError::InvalidGlb("GLB header is truncated".into()));
    }
    let version = u32::from_le_bytes(data[4..8].try_into().unwrap());
    if version != GLB_VERSION_V2 {
        return Err(GltfError::InvalidGlb("unsupported GLB version".into()));
    }
    let declared = usize::try_from(u32::from_le_bytes(data[8..12].try_into().unwrap()))
        .map_err(|_| GltfError::InvalidGlb("GLB length is too large".into()))?;
    if declared != data.len() {
        return Err(GltfError::InvalidGlb(
            "GLB length does not match input".into(),
        ));
    }
    let mut offset = 12usize;
    let mut chunks = 0usize;
    let mut json = None;
    let mut bin = None;
    while offset < declared {
        let header_end = offset
            .checked_add(8)
            .filter(|end| *end <= declared)
            .ok_or_else(|| GltfError::InvalidGlb("GLB chunk header is truncated".into()))?;
        let length = usize::try_from(u32::from_le_bytes(
            data[offset..offset + 4].try_into().unwrap(),
        ))
        .map_err(|_| GltfError::InvalidGlb("GLB chunk is too large".into()))?;
        if !length.is_multiple_of(4) {
            return Err(GltfError::InvalidGlb(
                "GLB chunk is not 4-byte aligned".into(),
            ));
        }
        let kind = u32::from_le_bytes(data[offset + 4..offset + 8].try_into().unwrap());
        let end = header_end
            .checked_add(length)
            .filter(|end| *end <= declared)
            .ok_or_else(|| GltfError::InvalidGlb("GLB chunk exceeds input".into()))?;
        match kind {
            GLB_CHUNK_JSON if chunks == 0 && json.is_none() => {
                let bytes = &data[header_end..end];
                if bytes
                    .iter()
                    .all(|byte| matches!(byte, b' ' | b'\t' | b'\r' | b'\n'))
                {
                    return Err(GltfError::InvalidGlb("GLB JSON chunk is empty".into()));
                }
                json = Some(bytes);
            }
            GLB_CHUNK_JSON => {
                return Err(GltfError::InvalidGlb(
                    "GLB JSON must be first and unique".into(),
                ))
            }
            GLB_CHUNK_BIN if chunks == 1 => bin = Some(&data[header_end..end]),
            GLB_CHUNK_BIN => {
                return Err(GltfError::InvalidGlb(
                    "BIN must be the second and only BIN chunk".into(),
                ))
            }
            _ => {}
        }
        offset = end;
        chunks = chunks
            .checked_add(1)
            .ok_or_else(|| GltfError::InvalidGlb("too many GLB chunks".into()))?;
    }
    json.map(|json| (json, bin))
        .ok_or_else(|| GltfError::InvalidGlb("GLB JSON chunk is missing".into()))
}

/// Resolves all declared buffer references under the configured quotas.
pub fn resolve_gltf_buffers(
    references: &[GltfBufferReference<'_>],
    format: GltfContainerFormat,
    glb_chunks: &[GlbBinChunk<'_>],
    resolver: Option<&dyn ResourceResolver>,
    limits: &ResourceLimits,
) -> Result<Vec<Vec<u8>>> {
    if format == GltfContainerFormat::Gltf && !glb_chunks.is_empty() {
        return Err(GltfError::InvalidGltf(
            "JSON glTF input cannot have a GLB BIN chunk".into(),
        ));
    }
    // A BIN chunk no buffer stores its bytes in is legal in either version:
    // the specifications only recommend leaving it out.
    resolve_gltf_buffers_with(references, format, resolver, limits, |index, reference| {
        buffer_chunk(index, reference, format, glb_chunks)
    })
}

/// Resolves the buffers of a GLB from its chunk `layout`. A buffer's `chunk`
/// may name any chunk, of any type, as glTF 2.1 allows in either container
/// version; buffer 0 without `uri` or `chunk` reads a BIN chunk 1 behind a
/// JSON chunk 0, as glTF 2.0 says.
pub(crate) fn resolve_glb_layout_buffers(
    references: &[GltfBufferReference<'_>],
    format: GltfContainerFormat,
    data: &[u8],
    layout: &GlbLayout,
    resolver: Option<&dyn ResourceResolver>,
    limits: &ResourceLimits,
) -> Result<Vec<Vec<u8>>> {
    resolve_gltf_buffers_with(references, format, resolver, limits, |index, reference| {
        if let Some(chunk_index) = reference.chunk {
            if reference.uri.is_some() {
                return Err(GltfError::InvalidGlb(format!(
                    "Buffer {index} names both a chunk and a URI"
                )));
            }
            let chunk = layout.chunks.get(chunk_index).ok_or_else(|| {
                GltfError::InvalidGlb(format!(
                    "Buffer {index} names missing GLB chunk {chunk_index}"
                ))
            })?;
            return read_chunk_slice(data, *chunk).map(Some);
        }
        if index == 0 && reference.uri.is_none() {
            if let [json, bin, ..] = layout.chunks.as_slice() {
                if json.kind == GLB_CHUNK_JSON && bin.kind == GLB_CHUNK_BIN {
                    return read_chunk_slice(data, *bin).map(Some);
                }
            }
        }
        Ok(None)
    })
}

fn resolve_gltf_buffers_with<'a>(
    references: &[GltfBufferReference<'_>],
    format: GltfContainerFormat,
    resolver: Option<&dyn ResourceResolver>,
    limits: &ResourceLimits,
    chunk_for: impl Fn(usize, GltfBufferReference<'_>) -> Result<Option<&'a [u8]>>,
) -> Result<Vec<Vec<u8>>> {
    let mut buffers = Vec::new();
    buffers
        .try_reserve_exact(references.len())
        .map_err(|_| GltfError::ResourceLimitExceeded("buffer table allocation failed".into()))?;
    let mut total = 0usize;
    for (index, reference) in references.iter().enumerate() {
        let remaining_total = limits
            .max_total_buffer_bytes
            .map(|limit| {
                limit.checked_sub(total).ok_or_else(|| {
                    GltfError::ResourceLimitExceeded(
                        "glTF buffers exceed the configured total".into(),
                    )
                })
            })
            .transpose()?;
        if remaining_total.is_some_and(|remaining| reference.byte_length > remaining) {
            return Err(GltfError::ResourceLimitExceeded(format!(
                "buffer {index} byteLength {} exceeds the remaining total quota",
                reference.byte_length
            )));
        }
        let effective_limit = match (limits.max_resource_bytes, remaining_total) {
            (Some(resource), Some(total)) => Some(resource.min(total)),
            (Some(resource), None) => Some(resource),
            (None, Some(total)) => Some(total),
            (None, None) => None,
        };
        let effective_limits = ResourceLimits {
            max_resource_bytes: effective_limit,
            ..*limits
        };
        let data = resolve_gltf_buffer(
            index,
            *reference,
            format,
            chunk_for(index, *reference)?,
            resolver,
            &effective_limits,
        )?;
        total = total
            .checked_add(data.len())
            .ok_or_else(|| GltfError::ResourceLimitExceeded("total buffer size overflow".into()))?;
        check_limit(total, limits.max_total_buffer_bytes, "glTF buffers total")?;
        buffers.push(data);
    }
    Ok(buffers)
}

fn resolve_gltf_buffer(
    index: usize,
    reference: GltfBufferReference<'_>,
    format: GltfContainerFormat,
    chunk: Option<&[u8]>,
    resolver: Option<&dyn ResourceResolver>,
    limits: &ResourceLimits,
) -> Result<Vec<u8>> {
    // A fallback buffer only carries stored bytes when the extension is
    // optional; when it is required the buffer starts out zeroed and its views
    // are filled in by the meshopt decoder.
    if reference.meshopt_fallback && reference.uri.is_none() && chunk.is_none() {
        check_limit(
            reference.byte_length,
            limits.max_resource_bytes,
            "meshopt fallback buffer",
        )?;
        let mut data = Vec::new();
        data.try_reserve_exact(reference.byte_length).map_err(|_| {
            GltfError::ResourceLimitExceeded("meshopt fallback buffer allocation failed".into())
        })?;
        data.resize(reference.byte_length, 0);
        return Ok(data);
    }

    if let Some(uri) = reference.uri {
        let mut data = resolve_resource_uri(uri, resolver, limits.max_resource_bytes)?;
        validate_declared_buffer_length(index, reference.byte_length, data.len())?;
        data.truncate(reference.byte_length);
        return Ok(data);
    }

    if !format.is_glb() {
        return Err(GltfError::InvalidGltf(format!(
            "Buffer {index} has no URI in JSON glTF"
        )));
    }
    let Some(bin) = chunk else {
        return Err(GltfError::InvalidGlb(if index == 0 {
            "Buffer 0 has no URI or chunk but GLB has no BIN chunk at index 1".into()
        } else {
            format!("Buffer {index} names neither a URI nor a chunk")
        }));
    };
    check_limit(bin.len(), limits.max_resource_bytes, "GLB buffer chunk")?;
    validate_declared_buffer_length(index, reference.byte_length, bin.len())?;
    // glTF 2.0 pads the BIN chunk to four bytes with zeros. Bytes past that
    // alignment are not padding, and the chunk may be longer than the buffer.
    if format == GltfContainerFormat::GlbV2 && !reference.any_glb_v2_padding {
        let aligned = reference
            .byte_length
            .checked_next_multiple_of(4)
            .unwrap_or(usize::MAX)
            .min(bin.len());
        if bin[reference.byte_length..aligned]
            .iter()
            .any(|&padding| padding != 0)
        {
            return Err(GltfError::InvalidGlb(
                "GLB BIN padding must contain only zero bytes".into(),
            ));
        }
    }
    copy_prefix(bin, reference.byte_length, "GLB buffer chunk")
}

/// The BIN chunk `reference` stores its bytes in, when it names one.
///
/// A buffer names its chunk with `chunk`. Buffer 0 with neither `chunk` nor
/// `uri` uses the chunk at index 1, as in glTF 2.0; a missing chunk is left to
/// the caller to report. Every other buffer without either is not GLB-stored.
fn buffer_chunk<'a>(
    index: usize,
    reference: GltfBufferReference<'_>,
    format: GltfContainerFormat,
    chunks: &[GlbBinChunk<'a>],
) -> Result<Option<&'a [u8]>> {
    let find = |chunk: usize| {
        chunks
            .iter()
            .find(|candidate| candidate.index == chunk)
            .map(|candidate| candidate.data)
    };
    match reference.chunk {
        Some(chunk) => {
            if reference.uri.is_some() {
                return Err(GltfError::InvalidGlb(format!(
                    "Buffer {index} names both a chunk and a URI"
                )));
            }
            if !format.is_glb() {
                return Err(GltfError::InvalidGltf(format!(
                    "Buffer {index} names chunk {chunk} but the input is not a GLB"
                )));
            }
            find(chunk).map(Some).ok_or_else(|| {
                GltfError::InvalidGlb(format!(
                    "Buffer {index} names chunk {chunk}, which is not a BIN chunk of this GLB"
                ))
            })
        }
        None if index == 0 && reference.uri.is_none() && format.is_glb() => Ok(find(1)),
        None => Ok(None),
    }
}

/// Both specifications require only that the resource is not shorter than
/// the buffer: a longer one is legal, and its tail is not referenced.
fn validate_declared_buffer_length(index: usize, declared: usize, actual: usize) -> Result<()> {
    if actual < declared {
        return Err(GltfError::InvalidGltf(format!(
            "Buffer {index} byteLength {declared} exceeds resource length {actual}"
        )));
    }
    Ok(())
}

fn copy_prefix(data: &[u8], length: usize, label: &str) -> Result<Vec<u8>> {
    let prefix = data
        .get(..length)
        .ok_or_else(|| GltfError::InvalidGltf(format!("{label} is truncated")))?;
    let mut output = Vec::new();
    output
        .try_reserve_exact(length)
        .map_err(|_| GltfError::ResourceLimitExceeded(format!("{label} allocation failed")))?;
    output.extend_from_slice(prefix);
    Ok(output)
}

/// Decode a `data:` URI with an optional decoded-byte quota.
///
/// ```
/// # use draco_gltf::decode_data_uri;
/// assert_eq!(decode_data_uri("data:text/plain;base64,aGk=", None)?, b"hi");
/// # Ok::<(), draco_gltf::GltfError>(())
/// ```
pub fn decode_data_uri(uri: &str, max_bytes: Option<usize>) -> Result<Vec<u8>> {
    let body = uri
        .strip_prefix("data:")
        .ok_or_else(|| GltfError::InvalidGltf("URI is not a data URI".into()))?;
    let comma = body
        .find(',')
        .ok_or_else(|| GltfError::InvalidGltf("data URI has no comma".into()))?;
    let metadata = &body[..comma];
    let payload = &body[comma + 1..];
    let is_base64 = metadata
        .split(';')
        .skip(1)
        .any(|part| part.eq_ignore_ascii_case("base64"));
    let decoded = if is_base64 {
        decode_base64(payload, max_bytes)?
    } else {
        percent_decode_with_limit(payload, max_bytes, "data URI")?
    };
    Ok(decoded)
}

fn read_u32(data: &[u8], offset: usize) -> Result<u32> {
    let end = offset
        .checked_add(4)
        .filter(|end| *end <= data.len())
        .ok_or_else(|| GltfError::InvalidGlb("truncated u32".into()))?;
    let mut bytes = [0u8; 4];
    bytes.copy_from_slice(&data[offset..end]);
    Ok(u32::from_le_bytes(bytes))
}

fn read_u32_stream<R: Read>(input: &mut R) -> Result<u32> {
    let mut bytes = [0; 4];
    input.read_exact(&mut bytes)?;
    Ok(u32::from_le_bytes(bytes))
}
fn read_u64_stream<R: Read>(input: &mut R) -> Result<u64> {
    let mut bytes = [0; 8];
    input.read_exact(&mut bytes)?;
    Ok(u64::from_le_bytes(bytes))
}

pub(crate) fn check_limit(length: usize, limit: Option<usize>, resource: &str) -> Result<()> {
    if limit.is_some_and(|limit| length > limit) {
        return Err(GltfError::ResourceLimitExceeded(format!(
            "{resource} is {length} bytes"
        )));
    }
    Ok(())
}

fn decode_base64(input: &str, limit: Option<usize>) -> Result<Vec<u8>> {
    if input.bytes().any(|byte| byte.is_ascii_whitespace()) {
        return Err(GltfError::InvalidGltf(
            "base64 data must not contain whitespace".into(),
        ));
    }
    if !input.len().is_multiple_of(4) {
        return Err(GltfError::InvalidGltf(
            "base64 length must be divisible by four".into(),
        ));
    }
    let padding = input
        .as_bytes()
        .iter()
        .rev()
        .take_while(|b| **b == b'=')
        .count();
    if padding > 2 || input.as_bytes()[..input.len().saturating_sub(padding)].contains(&b'=') {
        return Err(GltfError::InvalidGltf("invalid base64 padding".into()));
    }
    let decoded_len = input
        .len()
        .checked_div(4)
        .and_then(|length| length.checked_mul(3))
        .and_then(|length| length.checked_sub(padding))
        .ok_or_else(|| GltfError::ResourceLimitExceeded("base64 size overflow".into()))?;
    check_limit(decoded_len, limit, "data URI")?;
    let mut output = Vec::new();
    output
        .try_reserve_exact(decoded_len)
        .map_err(|_| GltfError::ResourceLimitExceeded("base64 allocation failed".into()))?;
    for chunk in input.as_bytes().as_chunks::<4>().0 {
        let a = base64_value(chunk[0])? as u32;
        let b = base64_value(chunk[1])? as u32;
        let c = if chunk[2] == b'=' {
            0
        } else {
            base64_value(chunk[2])? as u32
        };
        let d = if chunk[3] == b'=' {
            0
        } else {
            base64_value(chunk[3])? as u32
        };
        if (chunk[2] == b'=' && b & 0x0f != 0) || (chunk[3] == b'=' && c & 0x03 != 0) {
            return Err(GltfError::InvalidGltf(
                "base64 has non-zero padding bits".into(),
            ));
        }
        let value = (a << 18) | (b << 12) | (c << 6) | d;
        output.push((value >> 16) as u8);
        if chunk[2] != b'=' {
            output.push((value >> 8) as u8);
        }
        if chunk[3] != b'=' {
            output.push(value as u8);
        }
    }
    debug_assert_eq!(output.len(), decoded_len);
    Ok(output)
}

fn base64_value(byte: u8) -> Result<u8> {
    match byte {
        b'A'..=b'Z' => Ok(byte - b'A'),
        b'a'..=b'z' => Ok(byte - b'a' + 26),
        b'0'..=b'9' => Ok(byte - b'0' + 52),
        b'+' => Ok(62),
        b'/' => Ok(63),
        _ => Err(GltfError::InvalidGltf("invalid base64 character".into())),
    }
}

pub(crate) fn percent_decode(input: &str) -> Result<Vec<u8>> {
    percent_decode_with_limit(input, None, "percent-encoded URI")
}

fn percent_decode_with_limit(input: &str, limit: Option<usize>, label: &str) -> Result<Vec<u8>> {
    let bytes = input.as_bytes();
    let mut decoded_len = 0usize;
    let mut index = 0usize;
    while index < bytes.len() {
        if bytes[index] == b'%' {
            let end = index
                .checked_add(3)
                .filter(|end| *end <= bytes.len())
                .ok_or_else(|| GltfError::InvalidGltf("truncated percent escape".into()))?;
            let _ = hex(bytes[index + 1])?;
            let _ = hex(bytes[index + 2])?;
            index = end;
        } else {
            index += 1;
        }
        decoded_len = decoded_len.checked_add(1).ok_or_else(|| {
            GltfError::ResourceLimitExceeded("percent-decoded size overflow".into())
        })?;
    }
    check_limit(decoded_len, limit, label)?;

    let mut output = Vec::new();
    output
        .try_reserve_exact(decoded_len)
        .map_err(|_| GltfError::ResourceLimitExceeded("percent decode allocation failed".into()))?;
    let mut index = 0usize;
    while index < bytes.len() {
        if bytes[index] == b'%' {
            let end = index
                .checked_add(3)
                .filter(|end| *end <= bytes.len())
                .ok_or_else(|| GltfError::InvalidGltf("truncated percent escape".into()))?;
            let high = hex(bytes[index + 1])?;
            let low = hex(bytes[index + 2])?;
            output.push((high << 4) | low);
            index = end;
        } else {
            output.push(bytes[index]);
            index += 1;
        }
    }
    Ok(output)
}

fn hex(byte: u8) -> Result<u8> {
    match byte {
        b'0'..=b'9' => Ok(byte - b'0'),
        b'a'..=b'f' => Ok(byte - b'a' + 10),
        b'A'..=b'F' => Ok(byte - b'A' + 10),
        _ => Err(GltfError::InvalidGltf("invalid percent escape".into())),
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    fn raw_glb(chunks: &[(u32, &[u8])]) -> Vec<u8> {
        let total = 12
            + chunks
                .iter()
                .map(|(_, bytes)| 8 + bytes.len())
                .sum::<usize>();
        let mut output = Vec::with_capacity(total);
        output.extend_from_slice(&GLB_MAGIC.to_le_bytes());
        output.extend_from_slice(&GLB_VERSION_V2.to_le_bytes());
        output.extend_from_slice(&(total as u32).to_le_bytes());
        for (kind, bytes) in chunks {
            output.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
            output.extend_from_slice(&kind.to_le_bytes());
            output.extend_from_slice(bytes);
        }
        output
    }

    /// A version 3 file from parts, each chunk starting on an 8-byte boundary.
    fn v3_file(chunks: &[(u32, &[u8])]) -> Vec<u8> {
        let mut body = Vec::new();
        for (kind, bytes) in chunks {
            body.resize(body.len().next_multiple_of(8), 0);
            body.extend_from_slice(&kind.to_le_bytes());
            body.extend_from_slice(&0u32.to_le_bytes());
            body.extend_from_slice(&(bytes.len() as u64).to_le_bytes());
            body.extend_from_slice(bytes);
        }
        let mut file = Vec::new();
        file.extend_from_slice(&GLB_MAGIC.to_le_bytes());
        file.extend_from_slice(&GLB_VERSION_V3.to_le_bytes());
        file.extend_from_slice(&((16 + body.len()) as u64).to_le_bytes());
        file.extend_from_slice(&body);
        file
    }

    /// A version 3 chunk's padding lies outside its length, so a file may
    /// end with the gap after its last chunk, whole or in part; bytes past
    /// that boundary would start a chunk and are refused.
    #[test]
    fn glb_v3_may_end_with_the_gap_after_its_last_chunk() {
        let glb = build_glb_from_json(
            br#"{"asset":{"version":"2.1"}}"#,
            &[1, 2, 3],
            GltfContainerFormat::GlbV3,
        )
        .unwrap();
        // The BIN payload of three bytes leaves a gap of five to eight.
        assert_eq!(glb.len() % 8, 3);
        let padded = |extra: usize| {
            let mut bytes = glb.clone();
            bytes.resize(glb.len() + extra, 0);
            let length = bytes.len() as u64;
            bytes[8..16].copy_from_slice(&length.to_le_bytes());
            bytes
        };
        for extra in 0..=5 {
            let bytes = padded(extra);
            let container = parse_gltf_container(&bytes).unwrap();
            assert_eq!(container.bin, Some(&[1, 2, 3][..]), "{extra}");
        }
        for extra in 6..=12 {
            assert!(parse_gltf_container(&padded(extra)).is_err(), "{extra}");
        }
    }

    /// Version 2 pads the JSON chunk so the chunk after it starts its
    /// payload on eight, whatever the JSON's length, and the JSON still reads.
    #[test]
    fn glb_v2_starts_the_bin_payload_on_eight() {
        for extra in 0..12 {
            let json = format!(r#"{{"asset":{{"version":"2.0"}}{}}}"#, " ".repeat(extra));
            let glb = build_glb_from_json(json.as_bytes(), &[1, 2, 3], GltfContainerFormat::GlbV2)
                .unwrap();
            let layout = inspect_glb(&mut std::io::Cursor::new(&glb)).unwrap();
            assert_eq!(layout.chunks[1].offset % 8, 0, "{extra}");
            let (read, bin) = parse_glb_json_and_bin(&glb).unwrap();
            assert_eq!(read.trim_ascii_end(), json.as_bytes());
            assert_eq!(&bin.unwrap()[..3], [1, 2, 3]);
        }
    }

    #[test]
    fn glb_v3_import_resolves_plain_chunks_of_any_kind() {
        let json = br#"{"asset":{"version":"2.1"},"buffers":[{"byteLength":3,"chunk":1}]}"#;
        let payload = [1, 2, 3, 99, 98, 97, 96, 95, 94, 93, 92, 91];
        let bytes = v3_file(&[(GLB_CHUNK_JSON, json), (UNKNOWN_CHUNK, &payload)]);
        let scene = crate::parse(&bytes, crate::ValidationProfile::Gltf21Draft).unwrap();
        assert_eq!(scene.resources.buffers[0], [1, 2, 3]);

        let mut encoded = bytes.clone();
        let layout = inspect_glb(&mut std::io::Cursor::new(&encoded)).unwrap();
        let encoding = layout.chunks[1].offset as usize - 12;
        encoded[encoding] = 1;
        assert!(parse_gltf_container(&encoded).is_ok());
        assert!(
            crate::parse(&encoded, crate::ValidationProfile::Gltf21Draft)
                .is_err_and(|error| error.to_string().contains("encoding"))
        );

        let unused = br#"{"asset":{"version":"2.1"}}"#;
        let mut bytes = v3_file(&[(GLB_CHUNK_JSON, unused), (UNKNOWN_CHUNK, &payload)]);
        let layout = inspect_glb(&mut std::io::Cursor::new(&bytes)).unwrap();
        bytes[layout.chunks[1].offset as usize - 12] = 1;
        crate::parse(&bytes, crate::ValidationProfile::Gltf21Draft).unwrap();
        let mut reader = GlbRangeReader::open(std::io::Cursor::new(bytes)).unwrap();
        let encoded_chunk = reader.layout().chunks[1];
        assert!(reader.read_chunk(encoded_chunk, None).is_err());
    }

    #[test]
    fn glb_v3_implicit_buffer_requires_json_at_zero_and_bin_at_one() {
        let implicit = br#"{"asset":{"version":"2.1"},"buffers":[{"byteLength":3}]}"#;
        let explicit = br#"{"asset":{"version":"2.1"},"buffers":[{"byteLength":3,"chunk":1}]}"#;
        for (json, valid) in [(implicit.as_slice(), false), (explicit.as_slice(), true)] {
            let bytes = v3_file(&[
                (UNKNOWN_CHUNK, b"abc"),
                (GLB_CHUNK_BIN, b"xyz"),
                (GLB_CHUNK_JSON, json),
            ]);
            assert!(parse_gltf_container(&bytes).unwrap().bin.is_none());
            assert_eq!(
                crate::parse(&bytes, crate::ValidationProfile::Gltf21Draft).is_ok(),
                valid
            );
        }
    }

    #[test]
    fn glb_v3_rejects_sizes_with_the_high_bit_set() {
        let bytes = v3_file(&[(GLB_CHUNK_JSON, JSON)]);
        for position in [15, 31] {
            let mut malformed = bytes.clone();
            malformed[position] |= 0x80;
            assert!(parse_gltf_container(&malformed).is_err());
            assert!(inspect_glb(&mut std::io::Cursor::new(malformed)).is_err());
        }
    }

    const UNKNOWN_CHUNK: u32 = 0x1234_5678;
    const JSON: &[u8] = br#"{"asset":{"version":"2.1"}}"#;

    fn chunk_buffer(chunk: Option<usize>, byte_length: usize) -> GltfBufferReference<'static> {
        GltfBufferReference {
            uri: None,
            chunk,
            byte_length,
            meshopt_fallback: false,
            any_glb_v2_padding: false,
        }
    }

    fn resolve(
        references: &[GltfBufferReference<'_>],
        container: &GltfContainer<'_>,
    ) -> Result<Vec<Vec<u8>>> {
        resolve_gltf_buffers(
            references,
            container.format,
            &container.bin_chunks,
            None,
            &ResourceLimits::default(),
        )
    }

    /// A version 3 buffer names its chunk, and the chunk index counts every
    /// chunk in the file, whatever its type.
    #[test]
    fn glb_v3_buffers_read_the_chunk_they_name() {
        let first = [1u8, 2, 3, 4];
        let second = [5u8, 6, 7, 8, 9, 10, 11, 12];
        let file = v3_file(&[
            (GLB_CHUNK_JSON, JSON),
            (UNKNOWN_CHUNK, &[0xEE; 5]),
            (GLB_CHUNK_BIN, &first),
            (GLB_CHUNK_BIN, &second),
        ]);
        let container = parse_gltf_container(&file).unwrap();
        assert_eq!(container.json, JSON);
        assert!(container.bin.is_none(), "chunk 1 is not a BIN chunk");
        let indices: Vec<_> = container
            .bin_chunks
            .iter()
            .map(|chunk| chunk.index)
            .collect();
        assert_eq!(indices, [2, 3]);

        let buffers = resolve(
            &[chunk_buffer(Some(3), 8), chunk_buffer(Some(2), 4)],
            &container,
        )
        .unwrap();
        assert_eq!(buffers, [second.to_vec(), first.to_vec()]);
    }

    /// Buffer 0 with neither `chunk` nor `uri` still means chunk 1, next to
    /// buffers that name theirs.
    #[test]
    fn glb_v3_buffer_zero_keeps_the_implicit_chunk() {
        let file = v3_file(&[
            (GLB_CHUNK_JSON, JSON),
            (GLB_CHUNK_BIN, &[1, 2, 3, 4]),
            (GLB_CHUNK_BIN, &[5, 6, 7, 8]),
        ]);
        let container = parse_gltf_container(&file).unwrap();
        assert_eq!(container.bin, Some([1u8, 2, 3, 4].as_slice()));
        let buffers = resolve(
            &[chunk_buffer(None, 4), chunk_buffer(Some(2), 4)],
            &container,
        )
        .unwrap();
        assert_eq!(buffers, [vec![1, 2, 3, 4], vec![5, 6, 7, 8]]);
    }

    /// The glTF JSON is the first JSON chunk wherever it is, and later JSON
    /// chunks and unknown chunks are not the reader's concern.
    #[test]
    fn glb_v3_finds_the_json_chunk_among_others() {
        let file = v3_file(&[
            (UNKNOWN_CHUNK, &[1, 2, 3]),
            (GLB_CHUNK_JSON, JSON),
            (GLB_CHUNK_JSON, b"not the gltf json"),
            (GLB_CHUNK_BIN, &[1, 2, 3, 4]),
        ]);
        let container = parse_gltf_container(&file).unwrap();
        assert_eq!(container.json, JSON);
        assert_eq!(container.bin_chunks.len(), 1);
        assert_eq!(container.bin_chunks[0].index, 3);
    }

    #[test]
    fn glb_v3_refuses_buffers_that_name_no_usable_chunk() {
        let file = v3_file(&[
            (GLB_CHUNK_JSON, JSON),
            (GLB_CHUNK_BIN, &[1, 2, 3, 4]),
            (UNKNOWN_CHUNK, &[0; 4]),
        ]);
        let container = parse_gltf_container(&file).unwrap();
        // Chunk 2 exists but is not a BIN chunk; chunk 9 does not exist.
        for chunk in [2, 9] {
            assert!(resolve(&[chunk_buffer(Some(chunk), 4)], &container).is_err());
        }
        // Only buffer 0 stores bytes implicitly.
        assert!(resolve(&[chunk_buffer(None, 4), chunk_buffer(None, 4)], &container).is_err());
        // A chunk and a URI are two answers to one question.
        let both = GltfBufferReference {
            uri: Some("data:,abcd"),
            ..chunk_buffer(Some(1), 4)
        };
        assert!(resolve(&[both], &container).is_err());
        // Plain JSON glTF has no chunks to name.
        assert!(resolve_gltf_buffers(
            &[chunk_buffer(Some(1), 4)],
            GltfContainerFormat::Gltf,
            &[],
            None,
            &ResourceLimits::default(),
        )
        .is_err());
    }

    /// Both versions expose the declared buffer prefix of a chunk that may be
    /// longer than the buffer: the specifications require only that it is
    /// not shorter.
    #[test]
    fn glb_bin_chunk_may_be_longer_than_its_buffer() {
        let bin = [1u8, 2, 3, 4, 5, 6, 7, 8, 0, 0, 0, 0, 0, 0, 0, 0];
        let v3_bytes = v3_file(&[(GLB_CHUNK_JSON, JSON), (GLB_CHUNK_BIN, &bin)]);
        let v3 = parse_gltf_container(&v3_bytes).unwrap();
        assert!(resolve(&[chunk_buffer(None, 9)], &v3).is_ok());
        assert_eq!(
            resolve(&[chunk_buffer(None, 8)], &v3).unwrap(),
            [bin[..8].to_vec()]
        );

        let v2_file = raw_glb(&[(GLB_CHUNK_JSON, b"{}  "), (GLB_CHUNK_BIN, &bin)]);
        let v2 = parse_gltf_container(&v2_file).unwrap();
        assert_eq!(
            resolve(&[chunk_buffer(None, 4)], &v2).unwrap(),
            [bin[..4].to_vec()]
        );
        assert!(resolve(&[chunk_buffer(None, 17)], &v2).is_err());
    }

    /// glTF 2.0 pads a GLB v2 BIN chunk with zeros; glTF 2.1 lets the padding
    /// hold any bytes, so two of its buffers may share one chunk.
    #[test]
    fn glb_v2_padding_bytes_follow_the_document_version() {
        let bin = [1u8, 2, 3, 4, 5, 6, 7, 8];
        let file = raw_glb(&[(GLB_CHUNK_JSON, b"{}  "), (GLB_CHUNK_BIN, &bin)]);
        let v2 = parse_gltf_container(&file).unwrap();
        assert!(resolve(&[chunk_buffer(None, 5)], &v2).is_err());
        // Bytes past the alignment are not padding.
        assert!(resolve(&[chunk_buffer(None, 4)], &v2).is_ok());
        let shared = [5, 8].map(|byte_length| GltfBufferReference {
            any_glb_v2_padding: true,
            ..chunk_buffer(Some(1), byte_length)
        });
        assert_eq!(
            resolve(&shared, &v2).unwrap(),
            [bin[..5].to_vec(), bin.to_vec()]
        );
    }

    /// A BIN chunk no buffer stores its bytes in is legal GLB v2: buffer 0
    /// may have a URI, and a document may declare no buffer at all.
    #[test]
    fn glb_v2_bin_chunk_may_go_unreferenced() {
        let file = raw_glb(&[(GLB_CHUNK_JSON, b"{}  "), (GLB_CHUNK_BIN, &[1, 2, 3, 4])]);
        let v2 = parse_gltf_container(&file).unwrap();
        assert!(resolve(&[], &v2).unwrap().is_empty());
        let external = GltfBufferReference {
            uri: Some("data:,ab"),
            ..chunk_buffer(None, 2)
        };
        assert_eq!(resolve(&[external], &v2).unwrap(), [b"ab".to_vec()]);
    }

    #[test]
    fn strict_data_uri_rejects_malformed_input() {
        assert_eq!(decode_data_uri("data:,a%20b", None).unwrap(), b"a b");
        assert_eq!(decode_data_uri("data:;base64,YQ==", None).unwrap(), b"a");
        assert!(decode_data_uri("data:;base64,YQ", None).is_err());
        assert!(decode_data_uri("data:;base64,YR==", None).is_err());
        assert!(decode_data_uri("data:;base64,YWF=", None).is_err());
        assert!(decode_data_uri("data:,a%2", None).is_err());
        assert!(decode_data_uri("data:;base64,YQ==", Some(0)).is_err());
        assert!(decode_data_uri("data:,abcd", Some(2)).is_err());
    }

    #[test]
    fn compact_glb_slice_parser_keeps_strict_container_checks() {
        let json = b"{}  ";
        let bin = [1u8, 2, 3, 4];
        let bytes = raw_glb(&[(GLB_CHUNK_JSON, json), (GLB_CHUNK_BIN, &bin)]);
        let (parsed_json, parsed_bin) = parse_glb_json_and_bin(&bytes).unwrap();
        assert_eq!(parsed_json, json);
        assert_eq!(parsed_bin, Some(bin.as_slice()));

        let mut malformed = bytes.clone();
        malformed[8..12].copy_from_slice(&(bytes.len() as u32 - 4).to_le_bytes());
        assert!(parse_glb_json_and_bin(&malformed).is_err());

        // GLB v2 keeps its one BIN chunk second.
        let late = raw_glb(&[
            (GLB_CHUNK_JSON, json),
            (0x5854_5258, &bin),
            (GLB_CHUNK_BIN, &bin),
        ]);
        assert!(parse_glb_json_and_bin(&late).is_err());
    }

    #[test]
    fn buffer_total_quota_is_forwarded_before_resolution() {
        struct LimitAwareResolver(Cell<Option<usize>>);

        impl ResourceResolver for LimitAwareResolver {
            fn resolve(&self, _: &str) -> Result<Vec<u8>> {
                panic!("resolve_with_limit must be used")
            }

            fn resolve_with_limit(&self, _: &str, max_bytes: Option<usize>) -> Result<Vec<u8>> {
                self.0.set(max_bytes);
                Ok(vec![1, 2])
            }
        }

        let resolver = LimitAwareResolver(Cell::new(None));
        let buffers = resolve_gltf_buffers(
            &[GltfBufferReference {
                uri: Some("mesh.bin"),
                chunk: None,
                byte_length: 2,
                meshopt_fallback: false,
                any_glb_v2_padding: false,
            }],
            GltfContainerFormat::Gltf,
            &[],
            Some(&resolver),
            &ResourceLimits {
                max_total_buffer_bytes: Some(3),
                ..ResourceLimits::default()
            },
        )
        .unwrap();
        assert_eq!(buffers, [vec![1, 2]]);
        assert_eq!(resolver.0.get(), Some(3));

        assert!(resolve_gltf_buffers(
            &[GltfBufferReference {
                uri: Some("data:,abcd"),
                chunk: None,
                byte_length: 4,
                meshopt_fallback: false,
                any_glb_v2_padding: false,
            }],
            GltfContainerFormat::Gltf,
            &[],
            None,
            &ResourceLimits {
                max_total_buffer_bytes: Some(2),
                ..ResourceLimits::default()
            },
        )
        .is_err());
    }
}
