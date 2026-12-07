# Octahedral transform 2 fixtures

Bitstream 2.2 meshes whose normals use the non-canonical octahedral transform
(id 2). From bitstream 2.2 its transform data carries only
`max_quantized_value`; the canonicalized transform (id 3) also carries
`center_value`. `COMPATIBILITY.md` describes the layout.

The Draco 1.5.9 encoder does not select transform 2, though its decoder still
accepts it. Releases before 0.10.0 did select it, but only in pre-2.2 streams,
which still carry the center (`../legacy_draco/sphere.mesh_eb_norm.0.9.1.drc`
is one). So each stream starts as one the unmodified Draco 1.5.9 encoder
writes with transform 3, and `generate.py` rewrites two things: the normal
attribute's transform byte becomes 2, and the four `center_value` bytes that
follow `max_quantized_value` are removed. The corrections stay as encoded; a
decoder now applies them without the canonical-octant rotation, which is the
arithmetic these fixtures pin. Most normals come out different from the
transform 3 decode of the same stream, so a decoder that rotates anyway fails.

| Fixture | Encoder options | Normal prediction |
| --- | --- | --- |
| `icosphere.sequential.transform_2.drc` | `-cl 0 -qn 10` | difference, sequential connectivity |
| `icosphere.edgebreaker.transform_2.drc` | `-cl 7 -qn 10` | geometric normal, Edgebreaker connectivity |

The mesh is a twice-subdivided icosahedron, 162 points, with normals turned off
the radius by a per-vertex twist so they reach every octant.
`<stem>.normals_golden.bin` holds every point's normal as the unmodified Draco
1.5.9 decoder writes it from the rewritten stream: little-endian `f32` bit
patterns, one triplet per point, in point order.

`generate.py` rebuilds all four files and is deterministic:

```sh
python -I generate.py <1.5.9 draco_encoder> <1.5.9 draco_decoder> <scratch dir>
```

It refuses to write a fixture unless the transform selector and the transform
data each occur exactly once in the source stream.

The Rust test is `version_22_transform_2_normals_match_draco_1_5_9` in
`crates/draco-core/tests/drc_existing_files_test.rs`; the C++ bridge's
`decode_fingerprint` test also compares both streams with the C++ decoder.
