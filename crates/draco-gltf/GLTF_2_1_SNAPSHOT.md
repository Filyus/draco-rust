# glTF 2.1 draft snapshot

`draco-gltf` targets the glTF 2.1 draft on KhronosGroup/glTF's `draft-2.1`
branch at commit
[`8f63bfc62dd12d242f7c77944191725e4086785f`](https://github.com/KhronosGroup/glTF/commit/8f63bfc62dd12d242f7c77944191725e4086785f),
resolved on 2026-12-10. It replaces `fab13e27`, resolved on 2026-11-10, which
replaced `8e4bd403`, resolved on 2026-09-29. The compatibility update was
implemented on 2026-12-10.

The draft is not a moving build dependency. Updating this snapshot requires a
dedicated compatibility change: update this file, add/adjust fixtures and
validation tests, and document every public API or serialization change.

At this SHA the branch carries the draft specification text and JSON schemas
under `specification/2.1`. Strict checks follow them for `files` and their
`aliases`, `externalAssets`, shapes, bounding volumes, `asset.thumbnail`,
`uniqueIds`, the accessor component types, the functionality promoted from
extensions, the GLB version 3 layout and `buffer.chunk`. No speculative schema
is accepted as strict validation. The remaining draft fields are preserved
losslessly.

The branch is a work in progress and has moved since earlier snapshots, for
example the GLB version 3 chunk header and the UIDs. Compare a new snapshot
against `specification/2.1` before adopting it, not against the explainers.

## Targeted draft surface

- GLB version 3: 63-bit lengths in 64-bit fields, chunks starting on 8-byte
  boundaries, and padding outside chunk lengths. Import resolves explicit
  buffer references to any plain chunk type and reads the declared buffer
  prefix. Inspection exposes encoding metadata; payload loading requires a
  known encoding. The writer gives each buffer of a 2.1 document a chunk of
  its own and consolidates the buffers of a 2.0 document into one BIN chunk.
- `files` references (`mimeType` plus exactly one of URI or buffer view),
  `externalAssets` model indirection, and explicit loading of nested assets.
- One preferred scene with read compatibility for legacy multiple scenes.
- Shapes, including `mesh` and `convexMesh` references, node bounding volumes,
  thumbnails, and the root `uniqueIds` object. Mesh shape validation covers
  references and primitive structure; geometric convexity, volume, and
  winding remain caller responsibilities.
- Accessor component types `5120` through `5126` and the `5130`, `5131`,
  `5134` and `5135` this draft adds, with `normalized` limited to 8- and
  16-bit integers. Built-in attributes keep the formats of glTF 2.0.
- Functionality promoted from `KHR_mesh_quantization`, `KHR_node_visibility`,
  `KHR_materials_emissive_strength` and `EXT_texture_webp` when
  `asset.minVersion` is `"2.1"`.
- Indexed attribute semantics without leading zeroes and with at most nine
  digits under the draft profile, consecutive from zero except where a 2.1
  minimum version lets `TEXCOORD_n` and `COLOR_n` skip.

## Compatibility changes in this update

**Component types.** The accessor table now lists `sint32` (`5124`),
`float64` (`5130`), `float16` (`5131`), `sint64` (`5134`) and `uint64`
(`5135`). Strict validation of a document whose `asset.version` is 2.1 accepts
them, refuses `normalized: true` on any of them, and still refuses them in a
2.0 document. No built-in attribute takes one, so primitive reads, raw writes
and Draco keep refusing them. The draft aligns an accessor to its component
size, eight bytes for the 64-bit types. Strict validation checks it, under
either profile and for every component type: an accessor's `byteOffset`, its
buffer view's `byteOffset` and the view's `byteStride` are multiples of the
component size, and so are a sparse accessor's value offsets, its index
offsets being multiples of the index size. Consolidating buffers into one BIN chunk starts each buffer
on eight bytes when the document has such an accessor, and Draco compression
compacts the remaining views keeping each offset modulo four, or eight where the document has 8-byte components.

**Unique IDs.** The per-object `uid` property is gone; UIDs are the keys of a
root `uniqueIds` object whose entries name an element by JSON pointer.
Validation checks that the keys are not empty and avoid the reserved
characters, and that each pointer is a non-empty JSON pointer that names an
existing element outside `uniqueIds`. `Document::unique_ids` and
`Document::unique_id` replace the per-object `uid()` accessors. The
`Gltf20` profile refuses `uniqueIds`, as it refuses the other 2.1 root
fields; the draft profile checks it in any document.

**Promoted extensions.** When `asset.minVersion` is `"2.1"`, the formats of
`KHR_mesh_quantization` count without the extension declaration;
`TEXCOORD_n` and `COLOR_n` may skip indices, while `JOINTS_n` and `WEIGHTS_n`
stay consecutive. `node.visible` and the `visible` animation path are part
of every 2.1 document, `minVersion` or not: the property must be a boolean,
and a channel animating it, by path or by a `KHR_animation_pointer` pointer
`/nodes/<n>/visible`, must use `STEP` interpolation. In a 2.0 document both
are unknown names and accepted. A channel `path` may be any string, as the
schema allows; only `pointer` needs its extension on the target.
`material.emissiveStrength` and `image/webp` need no check of this crate.

**Unique array elements.** Scene root nodes, node children, skin joints and
the extension lists may not repeat an element, under either profile: the
2.0.2 revision of glTF 2.0 states it as well.

**Not checked.** The 2.0.2 rules on buffer view strides and targets, on
skins (a skinned node defines a mesh, joints share a root), and on camera
projection properties are not checked; neither was their predecessor. The
camera schema dropped its `not` constraint, which only relaxes.
