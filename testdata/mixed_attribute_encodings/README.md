# Mixed attribute encodings

A mesh whose attributes do not share one encoding. In a sequential stream the
values of every attribute come first and the quantization parameters follow
them, so a decoder that loses its place in one attribute returns wrong values
for the next ones. Such files occur in practice: normals stored as `GENERIC`
and quantized, next to positions and texture coordinates left as raw floats.

`grid.sequential.drc` is a 5x5 grid, 25 points and 32 faces, written by the
Draco 1.5.9 encoder with sequential connectivity:

| Unique id | Attribute | Type | Encoding |
| --- | --- | --- | --- |
| 0 | `POSITION` | `f32` x 3 | raw |
| 1 | `GENERIC` | `f32` x 3 | quantized to 10 bits |
| 2 | `TEX_COORD` | `f32` x 2 | raw |
| 3 | `GENERIC` | `u8` x 4 | integer |
| 4 | `COLOR` | `u8` x 4 | integer |

`grid.sequential.golden.bin` is what the Draco 1.5.9 decoder returns for it:
each attribute in the order above, packed and in point order, then the faces as
`u32` triplets. Everything is little-endian.

`generate.cc` writes both files and is deterministic. Compile it as C++17 with
the `src` directory and the build directory of Draco 1.5.9 on the include path,
link it with the static `draco` library of that build and pass it this
directory.

The Rust test is `mixed_attribute_encodings_match_draco_1_5_9` in
`crates/draco-core/tests/drc_existing_files_test.rs`. The C++ bridge's
`decode_fingerprint` test also compares the stream with the C++ decoder.
