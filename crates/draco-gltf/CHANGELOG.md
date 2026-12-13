# Changelog — draco-gltf

Notable changes to the `draco-gltf` crate. This crate is versioned and released
independently; its release tags are `draco-gltf-vX.Y.Z`. It depends on published
`draco-core`.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.0.0/) and
the crate follows [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### API

- **GLB buffer metadata preservation and fail-closed multi-buffer consolidation.**
  GLB V2/V3 export now preserves `name`, `extras`, and `extensions` on a single
  buffer. **Behavior change:** when merging multiple buffers (`buffers.len() > 1`)
  into one GLB binary chunk, unregistered extensions now refuse export by name
  instead of merging blindly; custom handlers opt in explicitly via
  `ExtensionHandler::allows_glb_buffer_consolidation` (defaulting to `false`
  because GLB consolidation rebases `bufferViews` without invoking
  `remap_binary_references`) and can be queried through
  `ExtensionRegistry::allows_glb_buffer_consolidation`, or callers can register
  `BinaryFreeExtension` / export `.gltf` via `Import::to_gltf_output`.
  `Import::to_bytes_with_options` with `ExportOptions::allow_unverified_extensions`
  merges past such extensions instead and names them in
  `ExportOutput::unverified_extensions`; an extension on a buffer object, or an
  animation pointer into `/buffers`, still refuses, since the merge would
  certainly lose it.
- **GLB v3 keeps a glTF 2.1 document's buffers apart.** Written as `GlbV3`, a
  2.1 document with several buffers gets one BIN chunk per buffer, each buffer
  naming its own through `chunk`, so no buffer index or offset moves and no
  extension is checked. A 2.0 document has no `buffer.chunk` and still merges.
- **GLB output keeps the chunks an extension added.** A chunk of a type this
  crate does not know, and in version 3 a BIN chunk no buffer names or a JSON
  chunk after the document's own, used to be dropped on import; `Import::glb_extra_chunks` now carries each as a
  `GlbExtraChunk` with its index, type, encoding and bytes; an empty plain
  BIN chunk carries nothing and is not kept. GLB v3 output keeps each at its
  index and places the BIN chunks around them, so a buffer keeps the chunk it
  named while that is free, and fills an index left over with an empty BIN
  chunk. The document's JSON chunk stays behind the extra chunks kept from
  before it, since version 3 lets other chunks precede it, and is first when
  none is, since binary chunks are recommended after it; a buffer placed anew
  goes after it. A
  glTF 2.0 document reads its buffer only from chunk 1 behind a JSON chunk
  0, so for one an extra at index 0 or 1 refuses. GLB v2
  output writes them after the BIN chunk in their old order, which moves them
  when the BIN chunk appears or goes, and names each one it moves in
  `ExportOutput::moved_glb_chunks`; it refuses one that is a second BIN or
  JSON chunk or has a version 3 encoding (`GlbExtraChunk::fits_glb_v2`). `.gltf` output
  refuses while any remain; `Import::retain_glb_extra_chunks` drops them.
  Extra chunks count toward `ResourceLimits::max_total_buffer_bytes`.
- **A GLB v3 buffer keeps the type of the chunk it names.** glTF 2.1 lets
  `buffer.chunk` name a chunk of any type, such as a second JSON chunk holding
  an embedded asset. GLB v3 output wrote every buffer as BIN; a buffer that
  still names its source chunk and holds all of it is now written back in a
  chunk of that type, while one holding only a prefix gets BIN.
  `embed_images_in_place` drops the `chunk` of the buffer it grows, which
  then gets a BIN chunk.
- **GLB output of a document without buffer bytes loads again.** A document
  with no buffers no longer gains an empty buffer it cannot read back, and an
  empty buffer keeps the empty BIN chunk it is read from.
- **`EXT_lights_image_based`, `KHR_xmp_json_ld`, `MSFT_lod` and
  `MSFT_texture_dds` join `BINARY_FREE_EXTENSIONS`**, each checked against its
  published specification; `CESIUM_primitive_outline`, which names an accessor,
  is accepted by buffer merging and compaction only.
- **`Import::materialize_meshopt_in_place` and `Import::embed_images_in_place`.**
  `materialize_meshopt_in_place` strips `EXT_meshopt_compression` and
  `KHR_meshopt_compression` metadata and drops orphaned compressed source
  buffers once import has decoded the fallback buffers, enabling plain GLB
  export or Draco recompression without manual JSON post-processing.
  `embed_images_in_place` resolves URI-backed `images[]` entries (both external
  files via `ResourceResolver` and `data:` URIs) into a binary buffer view with
  `mimeType` for self-contained GLB export. The bytes are appended to
  `buffers[0]` unless that buffer carries an extension, so a one-buffer
  document stays one buffer; that buffer then loses its URI, which no longer
  names its bytes, so `.gltf` output goes through `to_gltf_output`. A missing
  `mimeType` is taken from the image's
  signature before a `data:` media type, which counts only when it is one an
  image may declare (PNG, JPEG, WebP, KTX2 or AVIF, in any case).
- **3D Tiles Next `EXT_instance_features` and feature-ID quantization guard.**
  `EXT_instance_features` is now registered in `BINARY_FREE_EXTENSIONS` (its
  instance attribute accessors are already tracked and remapped by
  `EXT_mesh_gpu_instancing`), and `_FEATURE_ID_N` / `_BATCHID` semantics are
  always left unquantized even when `QuantizationBits::generic` is set, so
  `Float32` feature and batch IDs do not drift onto wrong metadata rows.
- **Experimental Draco compression for Gaussian splats.**
  `CompressionOptions::compress_splats` compresses a `POINTS` primitive that
  declares `KHR_gaussian_splatting` as a Draco point cloud under the nested
  `TEST_gaussian_splatting_compression_draco` extension, rather than under
  `KHR_draco_mesh_compression`, whose specification covers triangles only. It
  requires `CompressionMode::DracoOnly` and expands indexed input into one
  splat per index. With `draco-point-cloud-decode`, reading decodes the
  extension and checks it against the base extension: attribute names, shapes
  and component types, and the declared POSITION bounds. The extension is a
  draft and its name is provisional. `allow_points` remains for existing
  callers.
- **GLB import accepts every container layout the specifications allow.**
  A GLB v2 BIN chunk may be longer than its buffer by more than the three
  bytes of alignment, may go unread because buffer 0 has a URI, and may sit
  in a file that declares no buffer; each used to refuse, and an unread BIN
  chunk is now kept as an extra chunk. Zero padding is required only of a
  glTF 2.0 document and only within the alignment; glTF 2.1 lets it hold any
  bytes, so two buffers may share one chunk. `GltfBufferReference` gains
  `any_glb_v2_padding` for that (**breaking** for struct literals). A 2.0
  document's `chunk` property is ignored as the unknown property it is there.
  A `files` entry that takes its bytes from the document's own JSON chunk
  refuses, as glTF 2.1 requires, in GLB v2 as in v3, and `parse_glb_json_and_bin` refuses a BIN
  chunk that is not the second.
- **GLB output follows the glTF 2.1 recommendations.** A 2.1 document
  written as GLB v2 names its BIN chunk with `"chunk": 1`, since 2.1 buffers
  should reference their chunk. `GlbExtraChunk::fits_glb_v2` no longer
  accepts a chunk whose length is not a multiple of four, which GLB v2 would
  pad.
- **In-place transforms copy only what they change.**
  `materialize_meshopt_in_place` and `embed_images_in_place` used to clone the
  whole import to roll back to, doubling the peak memory of a large scene;
  they now keep the document and the length of the buffers they grow, and
  change the buffers only after the last check that can fail.
  `materialize_meshopt_in_place` also drops the compressed bytes of a buffer
  that keeps other live data, moving what is left to the front with each
  view's offset modulo eight kept, so no accessor loses alignment; it does so
  only where buffer indices may change too, in one pass over the views
  however many buffers it compacts. `embed_images_in_place` embeds the
  bytes of a URI that several images share once, in one buffer view.
- **`to_bytes(OutputFormat::SameAsInput)` of a `.gltf` import refuses like
  `GltfJson`** when a buffer holds bytes no URI names, as after
  `materialize_meshopt_in_place` or `embed_images_in_place`, instead of
  writing JSON whose buffers have no data; `to_gltf_output` writes them as
  companion files.

### glTF

- **The glTF 2.1 snapshot moves to `draft-2.1` at `8f63bfc6`.** See
  `GLTF_2_1_SNAPSHOT.md` for the full list.
  - Strict validation of a 2.1 document accepts the `sint32`, `float16`,
    `float64`, `sint64` and `uint64` accessor component types, never
    normalized. Merging buffers into one GLB BIN chunk starts each on eight
    bytes when a 64-bit accessor needs it, and so does the buffer compaction
    after Draco compression, which kept only four.
  - Strict validation requires an accessor's `byteOffset`, its buffer view's
    `byteOffset` and the view's `byteStride` to be multiples of the
    component size, under either profile, as glTF 2.0 and 2.1 both require;
    a sparse accessor's index and value offsets likewise, the indices to
    their own component size. Sparse indices must be of an unsigned integer
    type, `uint64` included in a 2.1 document, and `uint64` ones are read
    and kept on eight bytes wherever buffers are merged or compacted.
  - UIDs are the keys of the root `uniqueIds` object, whose pointers are
    checked. **Breaking:** the per-object `uid()` accessors are removed in
    favour of `Document::unique_ids` and `Document::unique_id`, and the
    per-object `uid` property is no longer checked. The `Gltf20` profile
    refuses `uniqueIds`, as it does the other 2.1 root fields. Checking the
    pointers indexes each large object once, so it takes time linear in the
    document rather than quadratic.
    `materialize_meshopt_in_place` keeps a buffer a unique ID names and
    moves the ID's pointer with the buffers it renumbers; GLB output refuses
    when it would remove what an ID names, a buffer folded into the first or
    a `uri` whose bytes move into a chunk, instead of writing a file that
    does not load. `.gltf` output refuses likewise when an ID names the
    `chunk` a buffer leaves for a companion file. Draco-only compression
    moves an ID's pointer with the accessor or buffer view it renumbers, and
    from a compressed primitive's accessor to the copy that replaces it; it
    refuses one naming another element it drops, a member the copy lacks,
    or a buffer, which it rebuilds. An ID used to name whatever took the old
    index. Writing a primitive's geometry -- `write_primitive`, the fallback
    of a compressed primitive, `decompress_in_place` -- moves an ID from an
    accessor nothing uses any more to the one that replaced it.
  - With `asset.minVersion` `"2.1"`, the `KHR_mesh_quantization` formats
    need no extension declaration and `TEXCOORD_n` and `COLOR_n` may skip
    indices. `PackedGeometry::validate` under the draft profile allows those
    gaps whatever the document's `minVersion`, which geometry does not know;
    document validation holds the rest.
  - Where `asset.minVersion` is 2.1, `node.visible` must be a boolean and a
    channel animating it, by the `visible` path or a `KHR_animation_pointer`
    to `/nodes/<n>/visible`, must use `STEP` and a `uint8` output. Elsewhere
    `visible` is an unknown property, which the specification lets a reader
    ignore, and accepted under either profile.
  - An animation channel's `path` may be any string, as the schema allows:
    an unknown one was refused, losing the asset over an animation a reader
    may skip. `pointer` still needs `KHR_animation_pointer` on the target.
    A sampler's `interpolation` may likewise be a custom mode by any name.
  - A glTF 2.1 buffer in GLB v2 may name a chunk of any type, the JSON
    chunk included, as in GLB v3, and buffer 0 without `uri` or `chunk`
    reads chunk 1 only when it is BIN, in either version.
  - The nine-digit limit on attribute indices applies under both profiles.
  - Scene nodes, node children, skin joints and the extension lists may not
    repeat an element, under either profile, as glTF 2.0.2 also requires.
- **Parsing is linear in a padded JSON object.** A lookup by name scanned
  every member of the object, and readers look names up in the root once per
  element they check, so a root padded with unknown members before its arrays
  took time quadratic in the file: about three minutes for 16 MB. An object
  of 32 members or more is now searched through a key-sorted index built on
  its first lookup, and validation counts only the root arrays a reference
  can name.
- **`decompress_in_place` is linear in the Draco primitives.** Each rewritten
  primitive rebuilt the document's parsed form, and each batch decoded after
  one validated the whole document again, so 4,000 primitives took 18 s and
  the web converter's `decompress` stalled on such a scene. The primitives
  are now read from the unchanged import, validated once, and the extension
  lists, unique IDs and validation are settled once at the end.
- **`to_gltf_output` writes a document with no `buffers`.** It refused one
  with "buffers is not an array", though GLB output wrote it.
- **A meshopt placeholder buffer needs no `fallback` tag.** The extension
  makes the tag optional, and older gltfpack output leaves it out: a buffer
  with no URI that only compressed views target, in a document requiring
  meshopt, was refused as naming neither a URI nor a chunk. It is filled by
  the decoder as a tagged one is.
- **`to_gltf_output` writes a URI that several buffers share once.** Each
  buffer became a resource of its own under the shared URI, so writing them
  to disk put the second over the first. Buffers whose bytes begin one
  another share the file, which holds the longer, and are written under one
  spelling of its URI, however the document spelled it (`A.bin`, `./a.bin`,
  `a%2Ebin`); a buffer whose bytes differ gets a file of its own.
- **An offset or stride that is not a non-negative integer is refused.** A
  `byteOffset` of a buffer view, an accessor or its sparse indices or values,
  or a `byteStride`, written as `-12`, `"12"`, `12.5`, `null` or past `u64`,
  was read as absent, so the view gave out bytes from offset 0 and a GLB
  written back changed the data; validation now refuses it under every
  profile, with or without `strict-validation`. So it does an accessor's or
  sparse part's `bufferView`, a primitive's `indices`, and an attribute or
  morph target index of that kind, and a morph target that is not an object:
  without `strict-validation` they read as zeros, an unindexed draw or a
  missing attribute.
- **A buffer view that ends past its buffer is refused on load.** The range
  was checked only when the view was read, so such a file loaded, and a GLB
  written from it, its buffers end to end, gave the view the next buffer's
  bytes. Every build checks it now, with a `byteLength` of view or buffer
  that is not a non-negative integer, and a view with no `buffer` or
  `byteLength`, which the check could not reach and a writer carried out
  as it came in.
- **`AccessorData::data_type` says what a `float16` accessor reads as.**
  Draco has no half-precision type, so it is `Uint16` holding the raw bits,
  told apart by `component_type` 5131.
- **`Document` states its 4 GiB bound.** Its tape addresses JSON text with
  32-bit offsets: parsing refuses a larger input, and a tree edited past that
  size panics when next read, which its documentation now says.
- **`ResourceLimits::max_total_buffer_bytes` states what it bounds for
  buffers sharing a chunk.** Each buffer naming one GLB chunk gets a copy of
  the bytes it reads, so a short document can declare many buffers over one
  large chunk; every copy counts against the limit, which its documentation
  now says.
- **`.gltf` output names a generated buffer file away from every URI.** It
  looked only at the `uri` of buffers, images, files and external assets, so
  an extension naming `buffer-0.bin` could have that file written over; any
  `uri` member at any depth now counts. Two spellings Windows opens as one
  file -- `a.bin.` or `a.bin ` beside `a.bin` -- count as one when files are
  named and when buffers naming one file share it.
- **A nested asset reads its URIs in its own scope.** Relative URIs in a
  file loaded with `load_asset` resolve from that file's directory rather
  than the root's (`sub/child.gltf` naming `mesh.bin` asks for
  `sub/mesh.bin`), dot segments removed, so a cycle through `..` is caught as
  one. Its `aliases` stay with the import and redirect its images and its own
  `files` too, not only the buffers read while it was parsed. A nested file
  embedded in a buffer view is held to `max_resource_bytes`, checked before
  it is copied.
- **`decompress_in_place` finds the root arrays once per pass.** Each
  rewritten primitive looked `meshes`, `accessors`, `bufferViews` and
  `buffers` up by scanning the root's members, about twenty times, so unknown
  members ahead of them made decompression quadratic: 300 primitives behind
  100,000 such members took 2.6 s against 0.2 s now.
- **Strict validation reads a shared POSITION accessor's bounds once.**
  They were parsed again for every primitive and morph target using the
  accessor, so a padded `min` cost the document its length once per
  primitive: 2000 primitives sharing a 200 kB lexeme took 225 ms to
  validate against 2 ms to parse.
- **`compress_primitive` no longer copies the buffers to roll back to.**
  It cloned the whole import on every call, buffers included; it now keeps
  the document alone, since the buffers are only appended to or replaced
  whole by compaction, which hands the old vector back. Each call on an
  8 MB scene sheds about 1.3 ms; the document clone and validation it still
  pays are recorded in `PERFORMANCE-LOG.md`.
- **A compressed point cloud's POSITION bounds are read in one pass.** The
  bounds its accessor declares come from the decoded stream, read a component
  at a time through the point map; packed `Float32` VEC3 values, the shape a
  decoded POSITION has, are now read straight off the bytes, 4.8x faster. An
  unquantized cloud of 200,000 points compresses in 2.4 ms instead of 3.0;
  a quantized one gains 0.5-7%, as its encode dominates.
- **A unique ID stays on a replaced accessor an unknown extension may
  hold.** Rewriting a primitive moved an ID to the replacement accessor
  whenever no core reference or registered extension still used the old
  one, so an extension with no handler holding it left the ID naming the
  replacement while the element it had named lived on. While the document
  uses such an extension, IDs now stay where they were.
- **`materialize_meshopt_in_place` moves unique IDs in the extension
  lists.** It drops the meshopt entries of `extensionsUsed` and
  `extensionsRequired`, which shifted the entries after them under any ID
  naming one, so the ID silently named a neighbour. An ID now follows its
  entry, and one naming a dropped meshopt entry is refused with the import
  unchanged.
- **A rewritten primitive's accessors keep their `name`, `extras` and
  bounds.** `write_primitive`, Fallback compression and
  `decompress_in_place` built each replacement accessor from the geometry
  alone, dropping what described the attribute and writing `min`/`max` for
  `POSITION` only, so a unique ID naming one of those was refused. The
  replacement now takes the old accessor's `name` and `extras`, and bounds
  recomputed from the new values where the old one had them; its
  `extensions`, which may describe the old bytes, still go.
- **Output stores no meshopt fallback buffer a reader decodes into.** With
  the meshopt extension required, a fallback buffer holds what its
  compressed views decode to, and GLB and `.gltf` output wrote those decoded
  bytes beside the compressed ones -- a merged GLB v2 BIN chunk, a GLB v3
  chunk or a `buffer-N.bin` file. Such a buffer now keeps its own object,
  `fallback` tag included, with no bytes, as in the source: three.js's
  `coffeemat.glb` writes back at its own 4.8 MB rather than 12.1 MB. A
  buffer stored for readers without the extension is written as before.
- **GLB v2 output starts the BIN payload on eight bytes.** The JSON chunk is
  padded with up to four more spaces, so a reader that maps the BIN chunk in
  place finds 8-byte components aligned, as in GLB v3.
- **A glTF 2.0 document in GLB v3 whose JSON was not chunk 0 is written
  back.** Its JSON and buffer must be chunks 0 and 1, and an extra chunk of
  the source in either place made the write refuse. That chunk now moves
  behind them, as GLB v2 output moves its extra chunks, and
  `ExportOutput::moved_glb_chunks` says where it went.
- **GLB v2 output keeps the type of a glTF 2.1 buffer's chunk.** The merged
  chunk was always written as BIN, so a buffer that named a chunk of
  another type lost it. The chunk now keeps the type the buffers named
  where they agree; buffers naming chunks of two types, which version 2 has
  no room to keep apart, are refused with a pointer to GLB v3.
- **JSON after a byte order mark or before NUL padding is read.** glTF lets
  a reader ignore a byte order mark, which RFC 8259 also allows, and some
  writers pad a GLB JSON chunk with NULs rather than spaces; both were
  refused as malformed JSON. Neither reaches output.
- **glTF 2.1's objects are its own only in a 2.1 document.** In a 2.0
  document `files`, `externalAssets`, `shapes`, `uniqueIds` and a node's
  `externalAsset` and `boundingVolume` are unknown properties: the 2.0
  profile refused the root ones and the draft profile validated them all.
  Both now accept them as they accept any unknown name, and
  `Document::files`, `external_assets`, `shapes` and `unique_ids` list none.
- **`buffer.chunk` is read in every version from 2.1 on.** Import and GLB
  output compared `asset.version` with the literal `"2.1"` while validation
  took 2.1 and later, so a `"2.2"` document's chunk buffers were refused.
- **A `uri`, a meshopt `fallback` tag and sparse index types are checked in
  every build.** A `uri` of a buffer, image or file that is not a string,
  and a `fallback` that is not a boolean, read as absent; `uint64` sparse
  indices in a glTF 2.0 document were read. Each is refused. Under
  `strict-validation`, `aliases` belong to a file of a glTF media type unless
  the document declares an extension, which may allow others.
- **Merged and compacted buffers keep every offset modulo eight.** GLB
  output started each merged buffer on four bytes, and Draco compaction kept
  offsets modulo four, unless an accessor had 8-byte components; a view only
  an extension reads names none, so its 8-byte data could lose alignment.
  Both now use eight, at a cost of at most four more bytes per buffer.
- **`strict-validation` holds the formats core data is read in.** Primitive
  indices are a `SCALAR` of unsigned bytes, shorts or ints; inverse bind
  matrices a `MAT4` of floats; an animation input a `SCALAR` of floats with
  `min` and `max`, and the output of a `translation`, `rotation`, `scale`,
  `weights` or `visible` channel the type and component types the
  specification lists for it. A node's `rotation`, `scale`, `translation` and
  `matrix` are arrays of their length of finite numbers, and a rotation, a
  node's or a bounding volume's, a unit quaternion within 1e-3 of its squared
  norm. An accessor and a sparse part have a `count` of at least one, sparse
  indices an unsigned integer `componentType` whatever the accessor's own, a
  morph target `POSITION` its `min` and `max`, and a bounding volume a box or
  sphere shape. A custom component type stays the extension's to define, as
  does another shape. `visible` is checked only where the asset's minimum
  version is 2.1, the one place the specification recognizes it, and a
  `KHR_animation_pointer` channel to `KHR_node_visibility`'s `visible` is held
  to STEP, as the pointer extension holds every boolean.
- **`strict-validation` follows the references it had skipped.** A
  material's texture `index`, a sparse part's `bufferView` and an
  `extensionsRequired` name missing from `extensionsUsed` were accepted;
  they are refused, and the docs say which indices the check covers.
- **Three more lookups are linear in what a document lists.** The accessors
  a Draco extension exempts from needing a buffer view, the unverified
  extension names a GLB merge reports, and a nested asset's aliases were
  each kept in a list searched once per element, so 80,000 of them took
  seconds; each is now a set or a map.
- **The `meshopt` decoders refuse a destination of the wrong size.**
  `decode_vertex_buffer`, `decode_index_buffer`, `decode_index_sequence` and
  `apply_filter` panicked when called directly with a destination shorter
  than `count` elements, or a `count` whose size overflows; they now return
  an error, as `decode_buffer_view` already did.
- **A meshopt view that decodes over a compressed range is refused.** Import
  decodes each view in place, and a target over its own compressed range or
  another view's overwrote the stream the document still names, so the file
  it wrote back did not load. Two views decoding into overlapping ranges are
  refused too: only the later one's bytes survived, and many over one region
  multiplied the decoding a small file asked for. A meshopt `byteOffset` or
  `filter` present but not of its type -- `"101"`, `-1`, `null`, `1` -- is
  refused: read as absent, it decoded other bytes, or unfiltered ones, and a
  GLB written back kept them.
- **Draco extension validation is linear in a primitive's attributes.** Each
  attribute the extension maps was looked up by a scan of the primitive's
  attributes, so 40,000 of them took seconds; the lookup now goes through the
  same index as any large object.
- **Nested external assets load as the specification draws them.** A file
  embedded in a buffer view that itself embeds one was refused as a cycle,
  since each level named its file by the same view index. A URI an alias
  redirects now reaches the resolver with the resource quota, so an oversized
  aliased file is refused before it is read, as an unaliased one is.
- **A primitive `mode` outside the seven topology types is refused.** Strict
  validation accepted one, and the reader took a value too large for `u32`,
  a string or a negative as TRIANGLES -- or, in another path, truncated it to a
  different mode. A document that declares an extension may use another
  integer, the custom topology type the schema admits, as it may an
  extension's component or accessor type.
- **Extension accessor types are accepted.** Strict validation refused an
  accessor `componentType` or `type` outside the specification's tables,
  which glTF 2.0 and 2.1 let extensions add. A document that declares an
  extension may now use one; reading such an accessor still refuses.
- **Integers may be written as decimals.** An index, count, length or other
  integer property written with a zero fraction or in exponent notation, as
  `5126.0` or `3e0`, reads as the integer it is, as glTF 2.0 and 2.1 allow;
  it was refused as missing. A spelling longer than 64 bytes is decided once
  per document rather than on every read, so a padded offset many accessors
  share does not make reading quadratic.
- **GLB chunks no buffer holds are bounded and kept.** Each counts the record
  the import keeps for it against `ResourceLimits::max_total_buffer_bytes`
  with its payload, so the records an import keeps for a file of empty
  chunks stay within the quota; the chunk table read before any quota
  applies remains linear in the file. A GLB v3 chunk 1 that buffer 0 does not
  read, because the JSON is not chunk 0, is kept as an extra chunk instead of
  being dropped. A GLB v2 file with no buffer and an unread BIN chunk writes
  back as GLB v2 with that chunk in place.

## [0.11.1](https://github.com/Filyus/draco-rust/compare/draco-gltf-v0.11.0...draco-gltf-v0.11.1) - 2026-11-26

### API

- **Opt-in Float32 rotation quantization for Gaussian splats.**
  `GaussianSplatQuantization` adds `rotation_bits: Option<u8>` (1..=30).
  `None` (the default) continues to store Float32 `KHR_gaussian_splatting:ROTATION`
  without quantization; setting `rotation_bits` quantizes it and allows explicit
  KD-tree encoding on that cloud.

### glTF

- **Default Gaussian splat `POINTS` to sequential encoding.** In auto mode
  (`encoding_method == 0`), `POINTS` primitives carrying
  `KHR_gaussian_splatting:*` attributes now choose the sequential point-cloud
  coder instead of letting KD-tree inflate multi-attribute splat payloads when
  all attributes are integer or quantized. Explicit KD-tree (`encoding_method == 2`)
  remains available when all attributes are compatible.

## [0.11.0](https://github.com/Filyus/draco-rust/compare/draco-gltf-v0.10.0...draco-gltf-v0.11.0) - 2026-11-25

### API

- Gaussian splat quantization now has independent controls for Float32 scale,
  opacity, and spherical harmonics (SH), with SH rules configurable by degree
  or coefficient. Explicit grids are supported, including a centered grid that
  preserves exact zero. Rotation quaternions and integer splat attributes
  retain their input precision. With Float32 rotation, automatic encoding uses
  the sequential method and an explicit KD-tree request is rejected.
  Point-cloud compression remains opt-in via `allow_points`.

### Fixes

- Quantized Float32 opacity uses the observed range for values within `[0, 1]`
  when rounding keeps the decoded maximum in range, preserving distinctions in
  narrow ranges. If values fall outside `[0, 1]` or rounding would decode
  opacity above 1, encoding uses a fixed `[0, 1]` grid.
- SH coefficient names must use a single ASCII digit for each placeholder in
  `SH_DEGREE_<l>_COEF_<n>`, with degree 0–3 and coefficient index 0–2×degree. A
  malformed name such as `SH_DEGREE_01_COEF_00` is rejected instead of aliasing
  `SH_DEGREE_1_COEF_0`.

## [0.10.0](https://github.com/Filyus/draco-rust/compare/draco-gltf-v0.9.0...draco-gltf-v0.10.0) - 2026-11-25

### API

- **Breaking: Construct `CompressionOptions` from its default.** The struct
  is now `#[non_exhaustive]` and adds `position_quantization_grid`, so callers
  outside the crate can no longer use struct literals, including those with
  `..Default::default()`. Set fields after `CompressionOptions::default()`.
  Use `PositionQuantizationGrid` with `QuantizationBits::position` when
  separately encoded primitives need a shared POSITION grid.
- **Preserve `KHR_animation_pointer` during Draco-only compression.** Targets
  to stable document properties are retained; pointers into `/accessors`,
  `/bufferViews`, or `/buffers` are rejected because compression compacts
  those collections. `AnimationPointerExtension` and `KHR_ANIMATION_POINTER`
  are publicly re-exported for extension registries.

## [0.9.0](https://github.com/Filyus/draco-rust/compare/draco-gltf-v0.8.1...draco-gltf-v0.9.0) - 2026-11-22

### API

- **Breaking:** `CompressionOptions` adds the public `allow_points` field;
  callers constructing it with a struct literal must initialize the new field.
  Enabling it compresses glTF `POINTS` primitives through Draco's point-cloud
  encoder. Point ordering and prediction options are available; point-cloud
  compression remains opt-in, and primitives with morph targets are not
  supported on this path.
- Read the `KHR_gaussian_splatting` attributes as generic Draco geometry
  attributes, with the extension's component types and shapes validated.

## [0.8.1](https://github.com/Filyus/draco-rust/compare/draco-gltf-v0.8.0...draco-gltf-v0.8.1) - 2026-11-18

### Safety and Hardening

- Reject meshopt triangle streams that read unwritten FIFO entries, malformed
  codeaux tables, or unterminated index varints. Reject reserved vertex channel
  modes and reserved channel bits in attribute streams.

## [0.8.0](https://github.com/Filyus/draco-rust/compare/draco-gltf-v0.7.0...draco-gltf-v0.8.0) - 2026-11-11

### API

- **Breaking:** `Gltf21Draft` now follows the pinned specification's accessor
  and attribute tables. Strict document validation and primitive reads and
  writes reject proposed `i32`, `f16`, `f64`, `i64`, and `u64` storage
  and non-consecutive core attribute indices. The data model still represents
  these component codes and preserves their original JSON.
- `PackedGeometry::new` checks structure and attribute dimensions.
  `validate(profile)` additionally checks core formats, while `Import`
  operations account for extensions declared by their document.
- Add `DracoPrimitiveContract::with_mesh_quantization` for hosts supplying
  their own document model, and `GeometryError::InvalidAttributeSemantic`
  for malformed or non-consecutive attribute indices.

### glTF

- Fix rejection of normalized signed byte and short normals when
  `KHR_mesh_quantization` is required. Ordinary and Draco primitive reads
  and raw writes accept the extension's attribute formats. Fixes
  [#3](https://github.com/Filyus/draco-rust/issues/3).
- Raw writes align individual attribute elements and retain stored-value
  `POSITION` bounds. `Import::from_geometry` declares
  `KHR_mesh_quantization` when its geometry requires it.
- Resolve GLB v3 buffer references to any plain chunk type, read buffer
  prefixes shorter than their chunks, and skip unused encoded chunks.
  Inspection exposes encoding metadata and payload loading checks it.
  Write GLB v3 alignment padding outside chunk lengths.

### Compatibility

- Update the glTF 2.1 draft snapshot to `fab13e27`. Validation checks
  indexed semantic syntax, asset versions and minimum versions, mesh shape
  structure, and external-asset MIME types against this snapshot.

## [0.7.0](https://github.com/Filyus/draco-rust/compare/draco-gltf-v0.6.0...draco-gltf-v0.7.0) - 2026-10-10

### Added

- **`Import::read_primitives` reads several primitives at once, side by side
  on threads.** It returns what calling `read_primitive` for each would, in
  the order asked, and on a failure the error of the first primitive that
  fails.
  - Every Draco primitive is a stream of its own, so they decode without
    waiting on one another. `ImportOptions::draco_decode_threads` sets how
    many decode at once, and each takes one thread. One by default.
  - The document is validated once for the whole call instead of once a
    primitive, which makes it faster than a loop of `read_primitive` even on
    one thread.
  - Measured, best of five on a laptop with 16 hardware threads:

    | scene | primitives | loop of `read_primitive` | 1 thread | 8 threads |
    |---|---:|---:|---:|---:|
    | city scene, Draco by this crate | 61 | 194 ms | 191 ms | 56 ms |
    | car model, Draco by this crate | 81 | 159 ms | 161 ms | 56 ms |
    | VirtualCity, Draco by glTF-Transform | 167 | 54.5 ms | 3.8 ms | 1.9 ms |
    | BrainStem, Draco by glTF-Transform | 59 | 17.6 ms | 13.1 ms | 3.7 ms |

  - Up to that many decodes are in flight at once, each held to the Draco
    ceilings on its own. WebAssembly reads on the calling thread.
- **`Document::as_json` reads the document without building a tree.** It
  returns a `JsonRef`, a copyable position in the parsed document.
  - It reads the way `JsonValue` does, with `get`, `as_str`, `as_u64`,
    `as_f64`, `as_array`, `as_object` and `is_object`, and `at` in place of
    indexing: a key or a position, reading as null where there is nothing,
    as `[]` on the tree does.
  - Beyond `JsonValue` it has `as_bool`, `as_number` (the lexeme as written),
    `is_null`, `is_array`, and `pointer`, which resolves a JSON Pointer
    (RFC 6901), the way `KHR_animation_pointer` names the property an
    animation drives: `root.pointer("/nodes/0/translation")`.
  - `to_value` copies a subtree out as a tree and `to_vec` serializes one.
    Arrays (`JsonArray`) reach an item by position in one step, and objects
    (`JsonObject`) iterate their members in document order. Both iterate
    from either end and print with `{:?}`.

### Changed

- **Breaking: the typed views return `JsonRef` where they returned
  `&JsonValue`.** This covers `value()` on every view, `extras()`,
  `Shape::definition` and `PrimitiveRef::extension`. `extensions()` and
  `PrimitiveRef::attributes` return `Option<JsonObject>`, `morph_targets`
  iterates `JsonObject`s, and `meshopt_extension` takes and returns `JsonRef`.
  Indexing is `at`, which carries on as null where there is nothing, as `[]`
  on the tree does: `value["meshes"][0]["name"]` becomes
  `value.at("meshes").at(0).at("name")`. `get` is the form that returns an
  `Option`. `Document::as_value` still
  returns the whole tree, which it now builds on first use and keeps.
  - Why: the document is parsed into one flat table of values with strings
    and numbers left in the source text, rather than into a tree with a heap
    block for every key, string, number and container. A tree is built only
    when the document is edited (`as_value_mut`) or asked for (`as_value`).
  - Opening VirtualCity, a scene with 490 kB of JSON, takes 1.1 ms in
    WebAssembly instead of 1.86, and the JSON parse takes 0.44 ms natively
    instead of 2.3. Strict validation is about 1.4x slower natively than on
    the tree, which leaves parse plus validation 3.5x faster.
  - Output is unchanged: an untouched document still writes its source bytes,
    and an edited one writes the same minified JSON as before, twice as fast:
    VirtualCity's edited JSON writes in 0.17 ms instead of 0.34, because runs
    of a string with nothing to escape are copied rather than written a
    character at a time.
- **Breaking: Draco point clouds need the new `draco-point-cloud-decode`
  feature.** `KHR_draco_mesh_compression` allows only `TRIANGLES` and
  `TRIANGLE_STRIP` primitives, decoded as meshes, and upstream's glTF decoder
  is built without point clouds. `draco-decode` no longer reads a point-cloud
  stream; with `draco-point-cloud-decode`, which `full` and so the default
  features include, it does as before, on several threads if asked. Without
  it such a primitive fails with the decoder's error saying point-cloud
  support is disabled. Leaving it out takes 11% off a WebAssembly reader.
- **`DracoExtension` opts into binary transforms only with the `write`
  feature.** Without it, the builds that cannot run a binary transform, its
  `allows_binary_transform` is false and it keeps and remaps no references,
  like any handler that does not opt in. A reader therefore carries no code
  for editing a document as a tree.
- **Breaking: `Import::document` is no longer a public field.** Read the
  document with `Import::document()`, change it with `Import::document_mut()`,
  and take it out with `Import::into_document()`.
  - Why: the import now remembers that its document passed validation, and
    `read_primitive`, `read_primitives` and the Draco decodes skip validating it
    again until it changes. A public field let it change without the import
    knowing; `document_mut` is the one way to change it, and the next such read
    validates the document as it is then.
  - An import is marked validated when it is parsed, so reading primitives one
    call at a time no longer validates the whole document on every call --
    which, with `strict-validation`, was most of the cost of reading a scene of
    many small primitives that way.
  - `Import::validate` itself still validates on every call, against whatever
    registry it is given.
- **Draft-profile validation no longer formats a location for every object.**
  The `uid` checks of `strict-validation` collect UIDs first and stop when a
  document has none; refusals name the same objects as before.
- **`Import::decompress_in_place` decodes primitives side by side** on the
  threads `ImportOptions::draco_decode_threads` allows, a batch of that many
  at a time, so no more decoded geometry is held at once than there are
  threads. The file it writes is the same on any count.

### Fixed

- **A `\u` escape takes four hex digits and nothing else.** The parser read
  `"\u+041"` as `"A"`, accepting the sign `u16::from_str_radix` allows; JSON
  does not, and the escape is now refused.

## [0.6.0](https://github.com/Filyus/draco-rust/compare/draco-gltf-v0.5.0...draco-gltf-v0.6.0) - 2026-10-04

### Added

- **Draco point-cloud primitives can decode on several threads. Off by
  default.** `ImportOptions::draco_decode_threads` takes the thread count for
  one Draco decode:
  - `1` (default): the calling thread only, as before.
  - `0`: as many threads as the machine has, up to 16.
  - Any other count: that many threads, up to 16.

  A large cloud of many attributes decodes three to four times faster on 16
  threads. Mesh primitives decode on the calling thread whatever the count,
  and the decoded geometry is the same on any count.
  `DracoPrimitiveContract::with_threads` does the same for a primitive decoded
  on its own.
- **`DracoDecodeOptions` holds the ceilings and the threads of a Draco decode
  in one value**, built from `Default` with `with_limits` and `with_threads`.
- **Accessor sources can be held to the import's resource limits.**
  `Import::accessor_source` returns an accessor source held to the
  `ResourceLimits` the import was read with, and
  `DocumentAccessorSource::with_limits` does the same for one built by hand.
  `read_primitive` and the geometry readers use the former.

### Changed

- **Breaking: decoding a Draco primitive takes `&DracoDecodeOptions` instead of
  `&DecodeLimits`.** This affects `ExtensionHandler::decode_primitive`,
  `ExtensionRegistry::decode_primitive` and `parse_with_options`. For the old
  behaviour pass `&DracoDecodeOptions::default().with_limits(limits)`. It is
  one value so that what a decode is told can grow again without these
  changing shape.
- **Breaking: `ImportOptions` has a new field**, so a struct literal of it
  needs `..ImportOptions::default()`.
- **Requires draco-core 2.3.0**, which adds the threaded decode.

### Fixed

- **An accessor reads its own buffer view and nothing past it.** Only the end
  of the buffer was checked, so an accessor whose `count` ran past its view's
  `byteLength` returned the next view's bytes as its data. It is refused now,
  and so is a sparse accessor's index or value that runs past its view.
- **A sparse accessor with no buffer view no longer aborts the process.** Its
  zeros are backed by nothing in the file, and a `count` asking for more memory
  than there is aborted the process. It now reports a failed allocation. An
  accessor with a view has its last element checked against the view before
  anything is reserved for it.
  - On Linux that alone is not enough. The system grants a reservation up to
    its RAM and swap, and kills the process when the zeros are written if a
    container allows less: 14 GiB reserved under a 13.4 GiB cgroup, then
    SIGKILL. So those zeros are also held to
    `ResourceLimits::max_resource_bytes` when the import sets it, and refused
    past it before anything is reserved.
- **A Draco extension's buffer view with a `byteOffset` past 4 GiB is refused
  on a 32-bit target**, WebAssembly included, instead of being truncated to an
  offset that happened to fit.

## [0.5.0](https://github.com/Filyus/draco-rust/compare/draco-gltf-v0.4.2...draco-gltf-v0.5.0) - 2026-09-29

Follows the glTF 2.1 draft as it stands on Khronos's `draft-2.1` branch. GLB
version 3 files written by earlier versions no longer read, and the buffer
resolution API changed. Both are under Changed.

### Added

- A GLB version 3 buffer can name the chunk that holds it with `chunk`, so a
  file can carry several BIN chunks. The index counts every chunk in the file
  from zero. Buffer 0 with neither `chunk` nor `uri` still uses the chunk at
  index 1, as in glTF 2.0. Naming a chunk that is not a BIN chunk, naming both
  a chunk and a URI, and naming a chunk in a file that is not a GLB are
  errors. Writing still puts every buffer in one chunk.
- `GlbBinChunk` and `GltfContainer::bin_chunks` list the BIN chunks of a
  container with their indices. `GltfBufferReference::chunk` carries a
  buffer's `chunk`.
- A `files` entry can list `aliases`. A nested glTF loaded from it reads a URI
  that matches an alias exactly from the file the alias names, a buffer view or
  a URI, before asking the caller's resolver. `File::aliases` lists them and
  validation checks their shape. Aliases are not inherited by files nested
  deeper.
- With `strict-validation`, shape parameters are checked against the draft's
  schema and degenerate shapes are refused. A core shape must not carry another
  core shape's parameters. A bounding volume's `rotation`, `scale` and
  `translation` must be arrays of the right length, with `rotation` a
  quaternion in range.
- `KHR_materials_diffuse_transmission`, `KHR_materials_retroreflection`,
  `KHR_node_visibility`, `KHR_node_hoverability` and `KHR_node_selectability`
  no longer block Draco compression of a document that uses them. They hold no
  accessor or buffer view, so compression has nothing to remap. Before, one of
  them anywhere in a file refused the whole file.

### Changed

- Breaking: GLB version 3 files use the chunk layout the draft defines. A chunk
  header is the type, the encoding and then the 64-bit length, and every chunk
  starts on an 8-byte boundary. This crate had the length first and padded
  chunks to 4, so a file written by an earlier version has the old layout and
  no longer reads, and a file from another writer of the draft now does.
  Version 2 is unchanged.
- Breaking: `resolve_gltf_buffers` takes the BIN chunks as a `&[GlbBinChunk]`
  instead of an `Option<&[u8]>`. `GltfContainer` is no longer `Copy`, and
  `GltfBufferReference` has the new `chunk` field.
- A version 3 file may have chunks of unknown type anywhere, more than one JSON
  chunk (the first is the glTF JSON, wherever it sits) and BIN chunks in any
  position. Its BIN chunk may be up to 7 bytes longer than the buffer it holds,
  the padding to 8. Version 2 keeps its limit of 3.
- A nested glTF embedded in a buffer view no longer finds sibling files by
  their `name`. The draft redirects URIs with `aliases` on the file that
  contains them and gives `name` no such meaning. Files that relied on names
  need an `aliases` entry for each URI.
- A core shape's own parameter object is optional, as in the draft, and its
  parameters take their defaults. A `{"type": "box"}` with no `box` object was
  refused before.

### Fixed

- With `strict-validation`, a `uid` equal to a name is a conflict with every
  other object of that name. When two objects shared a name only the last was
  compared, so a `uid` equal to the earlier one passed.

## [0.4.2](https://github.com/Filyus/draco-rust/compare/draco-gltf-v0.4.1...draco-gltf-v0.4.2) - 2026-09-29

Requires `draco-core` 2.2.1. Earlier versions can report wrong point and face
counts, and `DracoOnly` writes its accessor counts from that report.

### Added

- `DracoPrimitiveExtension` and `DracoPrimitiveContract`: decode a
  `KHR_draco_mesh_compression` primitive for a host that parsed the file with
  another glTF reader and loaded the buffers through its own asset system,
  without re-parsing the document here. `Import::read_primitive` and
  `Import::decode_draco_primitive` go through the same path, so all of them
  give identical output.
- `DracoPrimitiveEncoding` and `DracoAccessor`: the encoding counterpart. It
  takes a `PackedGeometry` and returns the bitstream, the extension object for
  the buffer view the host stores it in, and what each accessor has to declare
  (count, type, component type, `normalized`, POSITION bounds) plus the index
  count. The declarations come from the encoder's report, since the encoder
  may merge duplicate points. `decoded()` gives the data for the host's own
  fallback and `keeps_vertex_order` tells a host with morph targets whether
  its vertices survive. `DracoPrimitiveExtension::to_json` writes the
  extension object. `HOST_INTEGRATION.md` walks through both directions,
  including what a host must write from the stream and not from its input.

### Fixed

- `Fallback` compression writes the uncompressed accessors from the stream
  decoded back, as the extension requires, instead of leaving the source
  accessors in place. Where the encoder merged vertices, the source accessors
  no longer matched the stream, and a reader with Draco and one without saw
  different geometry. The cost is the decode and the copy: `Fallback` is about
  1.2 to 1.4 times slower, `DracoOnly` is unchanged.
- A primitive with morph targets is encoded sequentially and refused if its
  vertices do not decode at their own indices, or if EdgeBreaker was forced.
  EdgeBreaker renumbers vertices, which left every Draco reader animating the
  wrong ones.
- `Import::read_primitive` also returns the attributes a Draco primitive
  keeps outside the extension, which the extension says a loader must read as
  usual. Before, `decompress_in_place` silently dropped them. A count that
  disagrees with the stream is an error.
- Compressing a primitive whose POSITION holds an infinity is refused. The
  document it wrote carried non-finite bounds, which glTF forbids and this
  crate's own import rejected.

## [0.4.1](https://github.com/Filyus/draco-rust/compare/draco-gltf-v0.4.0...draco-gltf-v0.4.1) - 2026-09-25

### Added

- `KHR_gaussian_splatting` is in `BINARY_FREE_EXTENSIONS`, so a file that
  mixes Gaussian splats with ordinary meshes can now be Draco-compressed.
  Before, one splat primitive refused compression for the whole file. The
  splat primitives themselves are left uncompressed (they are `POINTS`).
  Compression extensions layered on top, such as SPZ, still refuse.

## [0.4.0](https://github.com/Filyus/draco-rust/compare/draco-gltf-v0.3.0...draco-gltf-v0.4.0) - 2026-09-15

A breaking release that takes ownership of glTF whole. The container parser,
resource resolution, accessor materialization and the `EXT_meshopt_compression`
decoders lived in `draco-io` and this crate wrapped them; they are here now, and
the dependency on `draco-io` is gone.

glTF is the one format in the workspace that embeds a Draco bitstream, which is
what made this the right side of the line: everything from the GLB header up to
the scene document is one format's concern, and `draco-io` covers the formats
that never meet the codec. The two crates no longer constrain each other's
versions, so an FBX change cannot force a release here.

### Added

- `container`, `geometry` and `meshopt` modules, and the `GltfError` they
  share, moved from `draco-io` unchanged. Every name is re-exported from the
  crate root under the spelling it had there, so a caller changes the crate in
  the path and nothing else: `draco_io::parse_gltf_container` becomes
  `draco_gltf::parse_gltf_container`, `draco_io::decode_geometry` becomes
  `draco_gltf::decode_geometry`, and so on. `GlbRangeReader`, `ResourceLimits`,
  `ResourceResolver`, `ExternalFilePolicy`, `FileResourceResolver`,
  `GltfContainerFormat` and `GltfError` were already re-exported here and keep
  their paths exactly.
- `legacy-bitstream-decode`, which was reached through `draco-io` before.

### Changed

- **Breaking.** `Error::DracoIo` is `Error::Container`, and its message reads
  `container error:` rather than `draco-io error:`. The crate it named is no
  longer a dependency.
- Mesh construction ends through `draco_core::mesh::Mesh::finalize`, which is
  what raises the `draco-core` requirement to 2.1.0. Same steps in the same
  order; decoded geometry is unchanged.
- The manifest declares `rust-version = "1.88.0"`, which is the toolchain this
  crate already required. Cargo now says so before the build does, and a CI job
  holds the floor so it cannot drift upward unnoticed.
- `document` no longer enables anything. It named `draco-io/gltf-container`,
  which was never optional in practice -- the document, JSON, extension and
  import modules are unconditional and all name types from it. The feature
  stays so the graph reads correctly for a caller enabling features one at a
  time, but turning it off compiles no less than leaving it on.

## [0.3.0](https://github.com/Filyus/draco-rust/compare/draco-gltf-v0.2.0...draco-gltf-v0.3.0) - 2026-09-05

### Added

- `CompressionOptions::quantization` and `QuantizationBits`, which set Draco's
  per-attribute-type quantization for a compressed primitive. `QuantizationBits`
  carries `position`, `normal`, `tex_coord`, `color` and `generic`, each
  `Option<u8>`; `QuantizationBits::GLTF` is Blender's 14/10/12/10/12 and
  `QuantizationBits::NONE` is the default, so existing callers keep the bytes
  they already produce.

  Nothing here quantized before, which cost more than size. An unquantized
  attribute never reaches Draco's integer coder, so no prediction scheme runs on
  it and the entropy stage has nothing to work with: on a 3042-face grid the
  payload was 20,017 bytes with no quantization and 2,334 with these defaults,
  and the encoding speed made no difference to the output at all across 0–9.

- `Import::compress_primitive` accepts `TRIANGLE_STRIP` and `TRIANGLE_FAN`
  source primitives, not only `TRIANGLES`. Draco's connectivity has no
  notion of a strip or a fan, so either is unwound into an ordinary triangle
  list before encoding (`draco_io::decode_geometry`), and the output
  primitive's `mode` is rewritten to `TRIANGLES` to describe the Draco
  stream truthfully -- left untouched when the source was already
  `TRIANGLES`. Previously any mode other than `TRIANGLES` was refused.

### Changed

- The JSON parser no longer recurses, and no longer caps how deeply a document
  may nest. Parsing, serializing, cloning, comparing and dropping a value each
  carry the nesting on an explicit heap stack, so depth is bounded by what the
  document pays for -- a level cannot be opened without spending an input byte
  on its bracket -- rather than by the call stack a ceiling had to protect. The
  Draco-only safety walk over the document is iterative for the same reason.
  Documents an authoring tool nests past the old 128-level limit are accepted;
  everything the parser accepted before parses identically, with the same error
  text where it does not.

  `JsonValue` now implements `Drop`, so a payload can no longer be moved out of
  it by pattern matching (E0509) -- a breaking change for code that destructured
  a value by value. Use the new `into_array`, `into_object` and `into_string`
  instead.

- `ImportOptions` carries `draco_decode_limits`
  (`#[cfg(feature = "draco-decode")]`): the caller's
  `draco_core::DecodeLimits` -- ceilings on the points, faces and decoded
  attribute bytes one Draco decode may reconstruct, applied to every primitive
  the import decodes, including `decompress_in_place` and nested assets. The
  defaults match `draco_core::DecodeLimits::default`; a decode past a ceiling
  fails with `ErrorKind::LimitExceeded`, which reaches the caller as
  `Error::Decode` with its kind intact -- the caller's policy refusing a large
  file, distinguishable from the decoder refusing a malformed one. This is
  deliberately a separate knob from `ImportOptions::limits`: those quota
  container resources, these bound reconstructed geometry. The
  `ExtensionHandler::decode_primitive` trait method gained the ceilings as a
  parameter, which is a breaking change for out-of-tree handlers.
- This crate permits `unsafe` in narrow, audited paths, on the same terms as
  `draco-io`, where `SECURITY.md` previously ruled it out for the whole
  workspace at once. Every block must carry a `// SAFETY:` comment naming its
  invariant **and where that invariant was established**;
  `undocumented_unsafe_blocks` is on and CI runs clippy with `-D warnings`, so
  an unjustified block does not build. **No path in the library uses `unsafe`
  today** and nothing that ships changes; what changes is that a measured
  optimisation no longer has to relitigate the policy to land. The split is by
  what the code does rather than by how much its input is trusted — an accessor
  walk reads offsets and strides straight out of a file a hostile caller wrote,
  and it is on this side because each bound is established a line or two from
  the read rather than carried through a decoder's state. `draco-core` keeps the
  rule absolute, with the compiler holding it.

- `draco-encode` now enables `draco-core/edgebreaker_valence_encode`, matching
  the `edgebreaker_valence_decode` the decode side already had. Without the
  encoder half `select_edgebreaker_traversal` can only answer "standard", so
  every encoding speed below 5 — the whole range where Draco asks for the
  valence traversal — wrote the same stream as speed 5. On the grid above it is
  worth 23% at the default speed, against 1.1 KiB of gzipped WASM.

### Fixed

- `PackedGeometry::from_draco_mesh` no longer trusts the source primitive's
  declared `mode`; it always tags the result `TRIANGLES`. Decoding a Draco
  mesh is always an explicit triangle list by construction, but
  `KHR_draco_mesh_compression`'s own spec text permits a compressed
  primitive to declare `TRIANGLE_STRIP`, and this crate previously carried
  that declared mode straight into the decoded `PackedGeometry` unchanged --
  mislabeling an ordinary triangle list as a strip for any caller that
  trusts `mode`, though not for reference decoders such as three.js's
  `DRACOLoader`, which already ignore the declared mode for a Draco
  primitive for exactly this reason. No known real-world file was found
  triggering this: no mainstream exporter is known to emit
  `TRIANGLE_STRIP` alongside `KHR_draco_mesh_compression`.

## [0.2.0](https://github.com/Filyus/draco-rust/compare/draco-gltf-v0.1.0...draco-gltf-v0.2.0) - 2026-07-29

### Added

- Lossless `Document` typed views and index types for full glTF scenes; unknown
  fields, `extras`, and unregistered extension JSON survive edits and writes.
- Pinned glTF 2.1-draft validation surface, GLB v3 containers, explicit
  `files` asset loading, extension contracts, and packed geometry views.
- Document-preserving Draco compression with measured output reporting.
- `Import::to_gltf_output` for portable JSON plus companion buffers, alongside
  GLB v2/v3 serialization through `Import::to_bytes`.
- Bidirectional `PackedGeometry` primitive reads and writes, including minimal
  standalone scenes, raw accessors, explicit Draco storage, and GLB v2/v3.
- `Document::to_minified_json_bytes` for forced whitespace-free output.
- `EXT_meshopt_compression` is decoded on import. An asset processed by
  `gltfpack` points its buffer views at a zero-length fallback buffer and keeps
  the bytes in a compressed range, which the loader used to refuse outright;
  the vertex, index and index-sequence streams and the octahedral, quaternion
  and exponential filters are now decoded into that fallback buffer, leaving
  every accessor read downstream unchanged. GLB output rebases the extension's
  compressed range along with the buffer views it merges, so an export no
  longer depends on the compressed source happening to be written first.
- Draco compression accepts a document carrying extensions that name no binary
  data. The guard is whole-document -- an unregistered extension refuses the
  file rather than risk rewriting accessor indices inside JSON nobody
  interpreted -- and only the Draco handler was registered, so a material
  saying how a surface is lit blocked compression of 31 of the 70 corpus
  assets. Those specifications are now declared, each entry an assertion that
  the extension owns no binary references. Unknown names still refuse.
- `EXT_mesh_gpu_instancing` and `EXT_structural_metadata` binary references are
  collected and renumbered by the Draco-only compactor, which drops and
  renumbers whatever nothing points at. Previously both were refused, and each
  would have failed differently: instancing accessors no primitive names would
  have looked unreferenced and vanished, while a metadata property-table column
  is a buffer view no accessor can describe, one fixture pointing at a
  zero-length view a compactor treats as empty.
- `EXT_mesh_features` feature IDs survive Draco compression. The extension
  names no accessor or buffer view -- its `featureIds[].attribute` selects
  `_FEATURE_ID_N` by name -- so what it needs is the encoder leaving those
  attributes alone: a quantized feature ID is not an approximate one, it is a
  different one, and nothing downstream could tell. Verified per vertex record
  rather than per attribute, since Draco reorders vertices.
- `PackedAttribute::source_accessor` and `PackedIndices::source_accessor`, with
  matching `with_source_accessor` builders, so a consumer can tell that two
  primitives were materialized from one document accessor — the usual case for
  a mesh split by material. Set on uncompressed reads only; compressed geometry
  leaves it unset, because its bytes come from the codec stream rather than
  from the accessor the attribute names. Equality of packed geometry ignores
  the field: the same bytes read from a different document are the same
  geometry.
- `AccessorData::accessor_type` and
  `DocumentAccessorSource::read_buffer_view` for generic accessor and embedded
  payload consumers, including WebAssembly bindings.
- Domain feature `accessors` for generic matrix-capable accessor
  materialization; primitive geometry reading remains in `read`.
- `strict-validation` feature for complete glTF graph and POSITION-bounds
  validation. The compact `read` profile keeps basic structural checks and
  bounds-safe accessor materialization without paying for the global pass.

### Changed

- **Breaking.** Replaced the previous external document API. Use `Document`,
  typed views, and index types described in `MIGRATING_0_2.md`.
- **Breaking.** Full-scene operations now live in `draco-gltf`; `draco-io`
  provides only container, resource, accessor, and bitstream contracts.
- **Breaking.** `CompressionMode::DracoOnly` is the default and requires Draco;
  use `CompressionMode::Fallback` to retain ordinary geometry for non-Draco
  readers.
- `Import` is the single geometry read/write entry point; feature `read`
  enables ordinary accessors, while Draco decode and encode remain explicit.
- Packed geometry belongs to `draco-gltf`; `draco-io` remains the low-level
  container, resource, accessor and Draco contract layer.
- Extension transform handlers are registered only when the `write` feature
  asks whether a binary transform may touch a document. A reader build used
  the registry only to decode Draco geometry and paid for twenty handlers it
  never consulted: 115.0 KiB of WASM back down to 113.2.

### Fixed

- Building this crate with `--no-default-features` compiles. It never did:
  `document`, `json`, `extensions` and `import` are unconditional here, and
  `Error`, `ImportOptions` and the `draco_io` re-exports all name types from
  `draco-io`'s `gltf-container`, so a featureless build produced a page of
  unresolved imports rather than a smaller crate. That feature is now enabled
  on the dependency itself. The `document` feature still names it, so a caller
  reading the feature graph sees what it always saw.

- A Draco primitive whose accessors declare fewer points than the stream
  decodes is read rather than rejected. Draco stores connectivity per position
  vertex and re-splits it at attribute seams, so a mesh with a normal or UV
  seam decodes to more points than the accessor written before compression
  says -- glTF-Pipeline, Blender and the Draco encoder all emit such files, and
  20 of the 61 Draco primitives in Three.js's `ferrari.glb` disagree this way.
  The upstream C++ decoder returns the same counts, so the geometry is right
  and only the metadata is stale.
- Normalization is read from the glTF accessor, which
  `KHR_draco_mesh_compression` makes authoritative, rather than from the
  decoded Draco attribute. Third-party encoders leave the Draco flag unset, so
  a `COLOR_0` stored as normalized unsigned short arrived as raw `0..65535`
  values, saturated into the base colour and rendered a fully textured model
  flat white. A round trip through this crate's own encoder cannot show the
  disagreement, because it writes the flag into the payload.
- Primitives sharing a document accessor no longer each get their own copy on
  import. Splitting one mesh by material is how most authored assets are built,
  and the importer reads geometry per primitive already materialized, so the
  bytes alone could not reveal the sharing: `DuplicateMeshes` turned 35
  references to 5 accessors into 35 copies, in the document, in every GLB
  written from it, and in every FBX built from it.
- Draco compression now derives accessor counts, component layouts, and
  `POSITION` bounds from the encoded topology, including when the encoder drops
  unused points. Decode rejects accessor counts that disagree with the stream.
- Strict validation requires finite, ordered three-component bounds on
  `POSITION` accessors.
- Draco compression and decompression are atomic; shared accessors, unknown
  JSON, registered extension references, and retained scene resources are
  preserved safely.
- Strict KHR Draco validation checks extension lists, primitive modes,
  attribute mappings, unique IDs, and Draco-only accessor layouts.
- Binary range arithmetic, resource quotas, output limits, and compaction use
  checked operations; overlapping retained ranges are coalesced.
- Raw primitive writes emit exact `POSITION` bounds, validate topology and
  well-known attribute layouts, and reject incompatible morph targets before
  mutating the document.

## [0.1.0] - 2026-06-24

### Added

- Load and save full glTF scenes with Draco-compressed geometry.
- glTF/GLB import, explicit Draco decoding, and materialization into ordinary
  geometry.
- `compress` to Draco-compress a full scene while preserving materials,
  textures, nodes, animations, skins, and unknown extensions.
- Draco-aware, panic-safe validation on import.
- WebAssembly support, and an optional `image` feature to shrink the build when
  texture pixels are not needed.
