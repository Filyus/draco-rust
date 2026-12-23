# glTF 2.1 draft support status

Status as of 2026-12-10 for `draco-gltf`.

glTF 2.1 is still a draft. This implementation targets the Khronos glTF
repository's `draft-2.1` branch at commit
[`8f63bfc62dd12d242f7c77944191725e4086785f`](https://github.com/KhronosGroup/glTF/commit/8f63bfc62dd12d242f7c77944191725e4086785f).
It does not claim conformance with a future final glTF 2.1 specification.
Updating the snapshot is an explicit compatibility change, not an automatic
dependency update.

## Status summary

| Area | Status | Notes |
| --- | --- | --- |
| glTF 2.0 core | Supported | Lossless JSON document, typed root views, resources, accessors, scenes, animations, skins and materials. `strict-validation` checks every index the core schema defines against the array it points into; `buffer.chunk` is checked at import, against the GLB's chunks, and indices inside extension objects are left to the extension's handler. |
| Unknown JSON and extensions | Supported | Unknown properties, `extras`, number lexemes and unregistered extension payloads survive parse/edit/write. Untouched JSON is returned byte-for-byte. |
| GLB v2 | Supported | Read, write and validation. The BIN chunk may be longer than its buffer; its alignment padding must be zero for a glTF 2.0 document and may hold any bytes for 2.1, where buffers may share it through `chunk`. A 2.1 buffer may name any chunk, of any type and the JSON chunk included, as in v3; buffer 0 without `uri` or `chunk` reads chunk 1 only when it is BIN. Output of a 2.1 document names the BIN chunk with `"chunk": 1`, as 2.1 recommends, and gives it the type of the chunks the buffers named; buffers naming chunks of two types are refused, since version 2 has one buffer chunk. The JSON chunk is padded so the BIN payload starts on eight bytes. |
| GLB v3 draft | Supported | Chunk headers carry `type`, `encoding`, and a 63-bit length in a `u64` field. Chunk starts are aligned to eight bytes; inter-chunk padding is outside the payload length. Import resolves `buffer.chunk` to any plain chunk type and reads the declared buffer prefix. Inspection exposes encoded chunks, while loading their payload requires a known encoding. Writing a glTF 2.1 document gives each buffer a BIN chunk of its own, named by its `chunk`, so no buffer index moves; a 2.0 document has no `buffer.chunk`, and its buffers are consolidated into one BIN chunk. A buffer that names a chunk of another type, such as a later JSON chunk, and holds all of it is written back in a chunk of that type; one holding only a prefix gets BIN. Chunks no buffer stores its bytes in -- other types, BIN chunks no buffer names, and JSON chunks after the document's own -- are imported as `Import::glb_extra_chunks` and written back at their indices, the BIN chunks placed around them; the document's JSON chunk follows the last extra chunk kept from before it, so binary chunks stay after it where they can, as the draft recommends. A 2.0 document needs its JSON at chunk 0 and its buffer at chunk 1; an extra chunk at either moves behind them, as GLB v2 output moves extra chunks, and `ExportOutput::moved_glb_chunks` reports it. A buffer that names both `chunk` and `uri` is refused: the draft does not forbid it, but says neither which one holds the bytes nor that they must agree, and a reader picking one could load other data than the writer meant. |
| Unified `files` references | Supported | URI and buffer-view payloads, `aliases` that redirect every URI of a nested file (its buffers, images and own `files`, for as long as the import lives), relative URIs read from the nested file's directory, explicit loading, quotas (embedded files included), provenance, chain-depth limits and cycle rejection. |
| External assets | Supported | Typed references and explicit loading, with glTF MIME types checked under `strict-validation`. The caller composes scenes. |
| Shapes | Partial validation | Typed views and root references. Strict checks cover primitive shape parameters and the mesh index, single triangle primitive, and POSITION requirements of `mesh` and `convexMesh`. Geometric convexity, non-zero volume, outward winding, and morphed shape evaluation are caller responsibilities. |
| Bounding volumes / BVH links | Supported | `node.boundingVolume.shape` is typed and range-checked, and `rotation`, `scale` and `translation` are checked for length and finite numbers, under strict validation as a node's are. `rotation` has to be a unit quaternion: 2.1 asks for unit length within the margin of floating-point precision, read here as a squared norm within 1e-3 of one, which a quaternion written at four significant digits meets. Whether a volume encloses its geometry is not checked. |
| UIDs | Supported | The root `uniqueIds` object: keys are non-empty and free of the reserved characters, and each `pointer` is a JSON pointer naming an existing element outside `uniqueIds`. `Document::unique_ids` lists the entries and `Document::unique_id` resolves one. Draco-only compression moves a pointer with the accessor or buffer view it renumbers and refuses one into what it drops or rebuilds: every buffer, since compaction builds one new buffer from pieces of all of them and none survives as itself, and the indices of a point cloud, which Draco does not keep and nothing replaces. Rewriting a primitive -- Fallback compression, `decompress_in_place`, `write_primitive`, or the Draco copy of an accessor -- moves an ID from an accessor nothing uses any more to its replacement, the accessor of the same attribute, and refuses the rewrite when the replacement lacks the member the ID names. An ID names a place, so a moved one may read another value there: the `count` of the new accessor, after Draco merged duplicate vertices. An accessor with no replacement -- an attribute or indices the new geometry lacks -- keeps its IDs and its data, unused but unchanged; so does every replaced accessor while the document uses an extension no handler describes, which may still hold it. GLB and `.gltf` output and meshopt materialization refuse to remove what an ID names, and materialization moves IDs into `extensionsUsed` and `extensionsRequired` with their entries. In a 2.0 document `uniqueIds` is an unknown property under either profile, as are the other 2.1 root fields. |
| Asset thumbnail | Supported | `asset.thumbnail` is exposed and validated as an image index. Image pixel decoding is outside this crate. |
| Single preferred scene | Supported | New assets use one preferred scene; readers retain glTF 2.0 multiple-scene compatibility. |
| Indexed attributes | Supported | Indices have no leading zeroes and at most nine digits. They start at zero and are consecutive, except that `TEXCOORD_n` and `COLOR_n` may skip when `asset.minVersion` is `"2.1"`. Arrays whose elements the specification requires to be unique -- scene nodes, children, joints, extension lists -- are checked under both profiles. |
| Component types of 2.1 | Validation and JSON preservation | Strict validation of a 2.1 document accepts `i32`, `f16`, `f64`, `i64` and `u64` accessors, never normalized, and refuses them in 2.0. No built-in attribute takes them, so primitive reads, raw writes and Draco refuse them. Consolidated GLB buffers start on eight bytes when a 64-bit accessor needs it. |
| Mesh quantization | Supported | Ordinary and Draco primitive reads and raw writes accept the extension's formats when `KHR_mesh_quantization` is listed in both root extension arrays, or when `asset.minVersion` is `"2.1"`, which promotes it. New scenes declare it automatically when their geometry requires it. |
| Promoted 2.0 extension functionality | Supported where checked | With `asset.minVersion` set to `"2.1"`, the reader accepts quantized formats without the declaration and `TEXCOORD_n`/`COLOR_n` index gaps. The same minimum version enables `node.visible` as a boolean and requires `STEP` interpolation for the `visible` path or a `KHR_animation_pointer` to `/nodes/<n>/visible`. `material.emissiveStrength` and `image/webp` are preserved and need no check here. |
| Full final 2.1 schema validation | Not available | Khronos still changes the `draft-2.1` schema. Validation follows it where this table says so; the 2.0.2 buffer view stride and target rules, the skin rules and camera projection properties are not checked. |

## Draco behavior

`KHR_draco_mesh_compression` remains governed by its glTF 2.0 extension
contract. Ordinary and Draco primitives both read into `PackedGeometry`.

- Draco decode validates the extension mapping and bitstream before exposing
  geometry.
- Raw writes preserve supported component storage and normalization, add
  per-element padding where required, and calculate bounds in the stored
  component domain.
- Draco encode accepts `TRIANGLES`, `TRIANGLE_STRIP` and `TRIANGLE_FAN` source
  primitives -- a strip or fan is unwound into an ordinary triangle list first,
  since Draco's connectivity has no notion of either, and the output
  primitive's `mode` is rewritten to `TRIANGLES` to say so -- plus the
  component layouts supported by the KHR contract. `f16`, `f64`, `i64` and
  `u64` are rejected with a typed error; they are never cast or normalized
  silently. Draco has no compressed
  representation for the 64-bit ones: its compressed path is `int32` throughout,
  so they would be stored raw. See
  [Attribute encoders & semantics](../draco-core/SUPPORT_MATRIX.md#attribute-encoders--semantics)
  for what `draco-core` does with them and what to do instead.
- Compression and decompression are atomic and preserve unrelated scene data.
  A transform fails when an unknown extension may own binary references that
  cannot be remapped safely.

### Which extensions a transform tolerates

The refusal above is whole-document: one unregistered extension anywhere stops
the file being compressed. That is deliberate — rewriting accessor indices
inside JSON nobody has read produces a broken file rather than an honest error
— but it only holds up if the extensions someone *has* read are declared.
`ExtensionRegistry::default()` therefore registers three kinds of handler.

- **Binary-free** (`BINARY_FREE_EXTENSIONS`): the layered `KHR_materials_*`
  set, `KHR_texture_transform`, `KHR_lights_punctual`,
  `KHR_materials_variants`, `KHR_mesh_quantization`, `EXT_texture_webp`,
  `KHR_texture_basisu`, `EXT_lights_image_based`, `KHR_xmp_json_ld`,
  `MSFT_lod`, `MSFT_texture_dds`, `CESIUM_RTC`, `EXT_mesh_features` and
  `EXT_instance_features`. Each names no
  accessor and no buffer view, so there is nothing to keep alive and nothing
  to rewrite. `EXT_mesh_features` and `EXT_instance_features` belong here
  despite appearances: their `featureIds[].attribute: N` selects the attribute
  *named* `_FEATURE_ID_N` (on the primitive or inside
  `EXT_mesh_gpu_instancing.attributes`, whose accessors
  `MeshGpuInstancingExtension` tracks and remaps), and the encoder leaves
  `_FEATURE_ID_N` / `_BATCHID` unquantized.
- **Reference-owning**: `EXT_mesh_gpu_instancing` marks and rewrites the
  accessors its instance transforms name — no primitive names them, so
  compaction would otherwise drop them — and `EXT_structural_metadata` does
  the same for the buffer views holding property-table columns.
- **Geometry-owning**: `KHR_draco_mesh_compression` itself.

Declaring an image codec binary-free says only that compression may move the
geometry around it. Whether its pixels can be *seen* is a separate crate:
`draco-texture` reads KTX2 and transcodes both Basis codecs, which is what
lets the web converter show a `KHR_texture_basisu` texture rather than carry
it blind. Nothing in this crate decodes an image.

`EXT_meshopt_compression` is registered for none of these and still refuses
during direct transforms. Its compressed ranges are live rather than stale —
import decodes them into the fallback buffers, while the document keeps them
and the writer rebases them, so a re-export comes out compressed again — and
what they address is a range inside a *buffer*, while the maps a handler
receives cover accessors and buffer views. Call
`Import::materialize_meshopt_in_place` to drop the meshopt metadata and
orphaned compressed buffers in place, after which the scene exports as plain
uncompressed glTF/GLB or can be recompressed with Draco.

Import refuses meshopt buffer views whose decoded ranges overlap. The
extension does not forbid them, but only the later view's bytes would remain,
and many views over one region multiply the decoding a short file can ask for
by their number; gltfpack writes none.

## API profiles

The default `full` feature includes all document, read, write and Draco
capabilities. Smaller builds can select the same model without a second parser:

```toml
# Ordinary accessor reader
draco-gltf = { version = "0.6", default-features = false, features = ["read"] }

# Ordinary + Draco reader
draco-gltf = { version = "0.6", default-features = false, features = ["read", "draco-decode"] }
```

The browser release uses `gltf-wasm` with `read` and `draco-decode` enabled by
default. Raw writing and Draco encoding remain opt-in features.

## What 2.1 does and does not change for textures

Read off the announcement of 2026-06-11 rather than inferred, because the
inference is easy and wrong.

`EXT_texture_webp` is promoted to guaranteed support. That removes the
expectation of a JPEG or PNG fallback beside a WebP source — which the web
converter never emitted anyway, on the grounds that a reader skipping the
extension finds a texture with no source at all.

Nothing else about textures moves, and **HDR is not mentioned at all**. The
`HALF_FLOAT` and `DOUBLE` this revision adds are accessor component types,
motivated by scientific and geospatial data: they describe what a buffer holds,
not what a texel is. A texture's pixel format comes from its image, so those
additions say nothing about high dynamic range.

That matters because `KHR_texture_basisu` is ratified with `colorModel` pinned
to `KHR_DF_MODEL_UASTC` and the transfer function to sRGB or linear, and the
only issue in the Khronos tracker titled for HDR textures was closed in 2019.
Three independent readings, one conclusion: HDR reaches an application beside
the model rather than inside it — as an environment map, which glTF core has
never carried. `crates/draco-texture/STATUS.md` records what that would cost if
it ever changed.

## References

- [Khronos: Introducing glTF 2.1 with Complex Scenes](https://www.khronos.org/blog/introducing-gltf-2.1-with-complex-scenes)
- [Khronos glTF repository](https://github.com/KhronosGroup/glTF)
- [Pinned upstream commit](https://github.com/KhronosGroup/glTF/commit/8f63bfc62dd12d242f7c77944191725e4086785f)
- [glTF 2.0 specification](https://registry.khronos.org/glTF/specs/2.0/glTF-2.0.html)
- [`KHR_draco_mesh_compression` specification](https://github.com/KhronosGroup/glTF/tree/main/extensions/2.0/Khronos/KHR_draco_mesh_compression)
- [Snapshot and update policy](GLTF_2_1_SNAPSHOT.md)
- [Short draft overview](GLTF_2_1.md)
- [Crate API and feature guide](README.md)
