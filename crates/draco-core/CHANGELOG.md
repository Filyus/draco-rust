# Changelog — draco-core

Notable changes to the `draco-core` crate. This crate is versioned and released
independently; its release tags are `draco-core-vX.Y.Z`.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.0.0/) and
the crate follows [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [2.8.1](https://github.com/Filyus/draco-rust/compare/draco-core-v2.8.0...draco-core-v2.8.1) - 2027-01-01

### Changed

- **Faster sequential encoding of point clouds.** Clouds with quantized
  `Float32` attributes take 9 to 18% less time to encode. The gain is similar
  for one attribute and for dozens. The encoded bytes are unchanged.

## [2.8.0](https://github.com/Filyus/draco-rust/compare/draco-core-v2.7.1...draco-core-v2.8.0) - 2026-12-27

### Added

- `PointAttribute::take_packed_bytes(num_points)` moves an attribute's values
  out in point order like `read_packed_bytes`. When they already lie packed
  (identity mapping with zero offset and no stride padding), it hands over the
  decoded buffer without copying. It clears any explicit mapping and leaves the
  attribute empty on success. Zero-length, zero-width or invalid requests leave
  it untouched.

### Changed

- **Small meshes at a fine quantization code much faster.** The symbol coder
  counts, prices, writes and reads its tables by the symbols that occur, not by
  the whole alphabet, which at 14 to 18 bits is far wider than a mesh of a few
  hundred faces has values. Speed-10 encodes of up to 12,000 faces at 16 to 18
  bits take less time too. The encoded bytes are unchanged.
- **EdgeBreaker meshes decode faster at speeds 0 to 9**, most at speeds 2 to 7:
  about 10% less time on Linux ARM and 5 to 10% on x64. The output is unchanged.

### Deprecated

- `shannon_entropy::compute_shannon_entropy`, to be removed in 3.0. Nothing in
  the crate calls it, and it panics on a symbol above the `max_value` it is
  given. `ShannonEntropyTracker` keeps the entropy of a stream.

### Fixed

- EdgeBreaker streams at speeds 0 to 5 carry the attributes in the order C++
  Draco writes them, which is that of the mesh. The position used to go first
  whatever its place, so a mesh with another attribute before it gave a valid
  stream of the same size but not the same bytes, and decoded with its
  attributes reordered. One before the position that predicts from it goes
  last, as upstream has it.
- Texture coordinates beside positions quantized to 21 bits, at speeds 0 to 3,
  are coded as C++ Draco 1.5.9 codes them. The portable predictor was still
  used at 21 bits, where upstream stops at 20, so the bytes differed. Streams
  written before decode as they did.
- On 32-bit targets, wasm32 among them, a crafted stream of 64 MiB or more that
  declares nearly 2^32 symbols is refused. It used to panic.
- A malformed symbol table no longer takes memory in proportion to the input or
  to the alphabet it declares. 32 MiB of it could take 16 GiB before it was
  refused.

## [2.7.1](https://github.com/Filyus/draco-rust/compare/draco-core-v2.7.0...draco-core-v2.7.1) - 2026-12-26

### Fixed

- `PointAttribute::read_f32s` returns an empty vector when the requested output
  length overflows or its storage cannot be reserved, including on wasm32.
- Preserve the underlying error kind when adding context to short reads in
  headers, metadata, EdgeBreaker counts and sequential attributes. Callers
  can now match `ErrorKind::Buffer` at these sites.
- Include the Apache-2.0 `LICENSE` file in the published crate tarball so
  downstream notice collectors (such as `cargo-about`) can read it directly
  from the package.

## [2.7.0](https://github.com/Filyus/draco-rust/compare/draco-core-v2.6.0...draco-core-v2.7.0) - 2026-12-23

### API

- **Encode and decode bytes directly.** Instead of creating an encoder,
  assigning geometry, creating an `EncoderBuffer`, and copying its data,
  use `MeshEncoder::encode_to_vec(mesh, &options)?` or
  `PointCloudEncoder::encode_to_vec(cloud, &options)?`. For existing buffer-based
  code, replace `buffer.data().to_vec()` with `buffer.into_vec()` when the buffer
  is no longer needed: this transfers the allocation rather than copying it.
  For decoding, replace manual `DecoderBuffer` and output geometry setup with
  `MeshDecoder::new().decode_bytes(&bytes, limits)?` or
  `PointCloudDecoder::new().decode_bytes(&bytes, limits)?`; explicit
  `DecodeLimits` are preserved.
- **Packed attributes with strict reads.** Replace manual
  `PointAttribute::init` plus copying tightly packed little-endian bytes
  into its buffer with `PointAttribute::from_packed_bytes(semantic, components,
  data_type, normalized, count, bytes)?`. It validates the size and takes
  ownership of the input vector. Use `attribute.read_values_strict::<T>(num_points)?`
  when missing or invalid values must be errors rather than zero-filled.
  Existing permissive readers are unchanged.
- **Reuse KD-tree scratch storage across point clouds.** Instead of creating
  a new encoder for every cloud, reuse a `PointCloudEncoder` and enable
  retention with `set_scratch_capacity_limit(bytes)` (bitstream 2.3).
  The default is zero (no retention). The limit controls retained buffer
  capacity between calls, not peak memory or input size. Larger clouds
  still encode normally, but oversized buffers are released afterwards.
  Lowering the limit frees an oversized buffer immediately; `usize::MAX`
  enables retention without a cap. Use `release_spare_storage()` to free
  the buffer without changing the limit.

  Estimate the scratch length in bytes as `4 * point_count * scalar_components`.
  At 200,000 points, XYZ requires about 2.4 MB (three components), while
  XYZ plus intensity and ring requires about 4 MB (five components).
  Choose a limit that accommodates allocated capacity and fits the memory
  budget. For repeated KD-tree encodes of up to 200,000 XYZ points, 4 MiB
  is a reasonable starting point:

  ```rust
  const SCRATCH_LIMIT_BYTES: usize = 4 * 1024 * 1024; // 4 MiB
  let mut encoder = PointCloudEncoder::new();
  encoder.set_scratch_capacity_limit(SCRATCH_LIMIT_BYTES);
  for cloud in clouds {
      encoder.set_point_cloud(cloud);
      let mut out = EncoderBuffer::new();
      encoder.encode(&options, &mut out)?;
      consume(out.into_vec());
  }
  encoder.release_spare_storage();
  ```

### Safety and Hardening

- Reinitializing a low-level `CornerTable` now clears stale opposite-edge
  links, including those left by degenerate faces. Building EdgeBreaker
  attribute seams with a mismatched mesh and corner table limits traversal
  to their common corners in release builds (debug builds assert on mismatch).
- The low-level KD-tree encoder fallback returns an error rather than
  panicking on truncated integer attribute buffers.
- Legacy multi-parallelogram decoding handles an empty corner map without
  accessing the first output value. A nonzero request requires a corner.

- EdgeBreaker bounds vertex walks during merge, compaction, boundary
  search and seam counting. Corner table reconstruction rejects repeated
  visits. `CornerTable::valence` returns -1 on a failed walk and the mesh
  encoder reports an error.

- Geometric normal and legacy multi-parallelogram prediction now return
  an error if a vertex walk exceeds the corner count during encoding or decoding.

- EdgeBreaker checks both ends of each opposite edge before linking them.
  An invalid pair leaves both corners unchanged. Left and right symbols
  use this check directly and report the two corner indices on failure.

- An EdgeBreaker interior start face whose corners are not all different, or
  one of which already has an opposite, is now refused, as C++ Draco does. A
  damaged stream of about 200 bytes could make one corner the opposite of
  two, and the attribute prediction's walk around a vertex then never
  returned, so decode hung.
- A KD-tree run that repeats one point without reading the stream now
  reserves the rest of the declared output once, exactly and fallibly: a
  stream declaring a large constant run no longer grows the working buffer
  to twice its declared size, and a refused allocation is a decode error
  instead of an abort.

### Performance

- **Faster KD-tree point-cloud encoding.** Compared with stock C++ Draco 1.5.9,
  encoding is 2.52-2.88x as fast (median over eight generated point clouds
  at each of speed 0/5/8). Added constant-bit partition
  short-circuits and an 8-point `O(1)` probe before splitting-axis scans,
  fixed-dimension (`dim = 3..=8`; `3..=6` on WebAssembly) tree traversal with
  inlined folded internal-node number coding, bitmask adaptive block
  partitioning of nodes from 12 points up (single-`u32` mask for 12–31,
  16/32-point blocks from 32 up), direct `Float32` quantization and dense
  integer packing without intermediate portable buffers, and batched 64-bit
  leaf bit coding (up to 64 bits per point), preserving byte-identical bitstreams.
  Empty pairs of folded bit planes skip entropy setup on 2.2 and later.
  Unsigned attributes spanning an entire point use a single contiguous
  pass for both packing and unpacking.
- **Faster KD-tree point-cloud decoding.** Compared with stock C++ Draco 1.5.9,
  decoding is 2.35-2.69x as fast in the same benchmark. The decoder specializes tree
  traversal and leaf unpacking for `dim = 3..=8` (`3..=6` on wasm32), inlines
  folded internal-node number decoding, bulk-loads bit streams from 64-bit
  windows (and batches `DirectBitDecoder` state in locals across wider
  leaves), reads each leaf's points up to 64 bits wide through shift and mask
  tables computed once per leaf, unpacks single-component
  integer attributes without a copy call per value, and dequantizes `Float32`
  attributes directly from decoded integer columns into deferred output buffers.
  Looking up layouts for many float attributes now takes linear time.
  Runs of identical points expand by copying blocks of decoded values.
- **Faster and leaner binary rANS and bit-stream coding.** Replaced per-bit
  division in binary rANS encoding with precomputed reciprocal multiplication,
  reduced per-bit branches in both rANS and direct bit coders, encoded the
  bit planes of folded 32-bit values two at a time, sized rANS scratch
  buffers from stream entropy with buffer reuse, released
  `DirectBitDecoder` scratch storage on stream end, refilled both binary
  rANS and multi-symbol rANS run states without a branch on whether a byte is
  needed, and outlined the multi-byte rANS refill fallback while keeping
  `RAnsBitDecoder::decode_least_significant_bits32` state in registers.
- **Faster mesh `CornerTable` and EdgeBreaker coding.** Populated
  `vertex_corners` in a single pass during non-manifold edge checks on clean
  manifold meshes, halved the scratch those checks index per vertex, walked
  faces directly during EdgeBreaker attribute seam detection and encoding
  (hoisting corner-order construction out of the attribute loop), read
  standard EdgeBreaker traversal symbols from a local 64-bit bit window
  without a branch per symbol, and checked corner-to-vertex bounds in L1-sized
  chunks interleaved with the EdgeBreaker face copy so both passes stay
  vectorized and L1-resident.
- **Faster tagged symbol decoding.** Entropy-coded values stored with the
  tagged scheme are read from a local 64-bit bit window.

### Changed

- `KdTreeAttributesEncoder::encode_attributes` (doc-hidden) no longer takes
  the point cloud: it encodes the `PointDVector` that
  `transform_attributes_to_portable_format` builds, which must run first.

### Deprecated

- `EdgebreakerAttributeConnectivity::is_corner_opposite_to_seam_edge`
  (doc-hidden) has no caller left in the crate and is to be removed in 3.0.

## [2.6.0](https://github.com/Filyus/draco-rust/compare/draco-core-v2.5.1...draco-core-v2.6.0) - 2026-12-13

### Added

- Support `compress_connectivity` (`EncoderOptions::set_compress_connectivity` /
  `compress_connectivity`) for `MeshEncoder` sequential connectivity, writing
  delta-zigzag entropy-coded indices (method `0`) matching Google Draco's
  `MeshSequentialEncoder::CompressAndEncodeIndices`.
- Support `edgebreaker_method` (`EncoderOptions::set_edgebreaker_method` /
  `get_edgebreaker_method`) for `MeshEncoder` to force Standard (`0`) or
  Valence (`2`) EdgeBreaker traversal instead of automatic speed/face-count
  selection (`-1`), reflected in `EncodedMeshInfo::traversal` and validated
  before writing the header.
- Add safe non-`f32` and packed-byte readers on `PointAttribute`:
  `read_values<T: AttributeScalar>`, `read_packed_bytes`, `value_bytes`, and
  `byte_offset` (all honouring `mapped_index`, `byte_offset`, and
  `byte_stride`, without panicking on short buffers; `read_f32s` now honours
  `byte_offset` and `num_unique_entries` as well).

### Safety and Hardening

- **Cap decoded metadata nesting at 64 levels.** `Metadata::decode` now
  rejects sub-metadata nested deeper than 64 levels (down from 1000), keeping
  recursive decode and drop stack depth bounded on small worker stacks and
  WebAssembly against hostile streams.
- **Refuse to encode metadata this crate cannot decode.** `Metadata::encode`
  and `GeometryMetadata::encode` return an invalid-parameter error for
  sub-metadata nested more than 64 levels below the root, as the decoder
  does. The depth of the geometry block and of every attribute block is
  checked before the first byte is written, so a refused encode leaves the
  `EncoderBuffer` untouched.
- **No process-environment reads in default builds.** The `DECODE_PHASES`
  wall-clock phase probe is now gated behind the opt-in `decode_phases`
  feature (matching `count_table_loads`), so default library builds
  constant-fold `decode_phase_probe::enabled()` to `false` without reading the
  environment or clock.

### Performance

- Speed up KD-tree point-cloud encoding with a `dimension == 3` specialization
  in `PointDVector::partition`/`swap_points` and a fused single-pass axis scan
  in `DynamicIntegerPointsKdTreeEncoder::get_and_encode_axis` (`-7.6%` to
  `-13.3%` on 200k-point 3D clouds), keeping encoded bitstreams byte-identical.
- Reduce the time to decode sequential mesh connectivity with varint indices.
  Reading indices directly from the input reduced connectivity decode time
  from `4.98` to `2.13 ms` for 400,000 faces in the original experiment.
  The subsequent fixed-shift reader enforces the five-byte `varUI32` limit
  while taking `4-12%` less time than the in-place 64-bit reader used before
  that limit was introduced. Both measurements exclude attribute decoding.
- Reduce full sequential mesh encoding time by `8-18%` across two builds
  on the measured position-only grids, compared with the previous generic
  varint writer. The encoder reserves the output buffer up front and writes
  each face index in one to three bytes. Encoded bytes are unchanged.
  These changes apply to raw varint connectivity, used for meshes with
  65,536 to 2^21 - 1 points.

### Fixed

- Reject over-width `varUI32` values -- more than five bytes or above
  `u32::MAX` -- across mesh, point-cloud, Valence, rANS, and prediction
  decoders before limits or collection sizing. This covers counts, attribute
  unique ids, metadata counts, entry sizes and attribute ids, EdgeBreaker
  split and hole event deltas, signed 32-bit varint symbols and sequential
  varint face indices. Check rANS payload lengths in both legacy and current
  streams when converting them to the host `usize`. This prevents 32-bit and
  64-bit targets from interpreting the same malformed values differently,
  where C++ Draco 1.5.9 wraps them to 32 bits. `DecoderBuffer::decode_varint`
  also refuses a value past 64 bits.
- Decode non-canonical octahedral transform id 2 using the bitstream-versioned
  transform-data layout: v2.2 and later omit `center_value`, while older id 2
  streams and canonicalized transform id 3 still carry it.
- The octahedral encoding transform writes the same versioned layout, through a
  new `set_bitstream_version`; id 2 is still selected only for the pre-1.2
  bitstreams of `legacy_bitstream_encode`, which keep the center.
- Preserve the octahedral normal prediction transform when sequential mesh
  encoding (`MESH_SEQUENTIAL_ENCODING`) downgrades mesh-only prediction schemes
  to `Difference` below speed 4, matching Google Draco instead of falling back
  to `Wrap`.
- Enforce `DecodeLimits::max_points` in `MeshDecoder` (for both sequential and
  EdgeBreaker meshes, including post-seam point expansion, where each point
  is counted before the split topology is committed, so a refused mesh keeps
  only the points below the limit) and check `DecodeLimits::max_faces` in
  compressed sequential connectivity before decoding and allocating index
  buffers.

## [2.5.1](https://github.com/Filyus/draco-rust/compare/draco-core-v2.5.0...draco-core-v2.5.1) - 2026-11-26

### Core codec

- **Avoid KD-tree bloat on high-dimensional point clouds.** Automatic
  point-cloud method selection in `PointCloudEncoder` now caps KD-tree
  selection at 12 total components across all attributes, falling back to
  sequential encoding for wider clouds such as Gaussian splats where KD-tree's
  shared bit depth inflates stream size. Standard clouds up to 12 components
  keep the existing C++ parity default, and explicit
  `EncoderOptions::set_encoding_method(1)` still forces KD-tree.

## [2.5.0](https://github.com/Filyus/draco-rust/compare/draco-core-v2.4.0...draco-core-v2.5.0) - 2026-11-24

### Added

- **Keep quantized data for custom rendering.**
  `MeshDecoder::set_skip_attribute_transform` and
  `PointCloudDecoder::set_skip_attribute_transform` leave selected positions
  or normals in integer form; `PointAttribute::attribute_transform_data()`
  exposes the parameters. A custom renderer can apply the inverse transform in
  a shader instead of converting the values to floats during decoding.
- **Keep separately encoded chunks on one position grid.**
  `EncoderOptions::set_attribute_grid_quantization` takes a world-space
  spacing; use the same spacing for each tile so its quantization levels share
  a coordinate lattice and reduce seams caused by per-chunk grids.
- **Find which sections consume the compressed bytes.**
  `MeshEncoder::encode_with_info` and
  `PointCloudEncoder::encoded_point_cloud_info` report header and metadata,
  mesh connectivity, per-attribute or joint point-cloud payload, and transform
  sizes. Use this to see where bytes go when tuning a storage or network
  budget.

## [2.4.0](https://github.com/Filyus/draco-rust/compare/draco-core-v2.3.3...draco-core-v2.4.0) - 2026-11-22

### Added

- **Explicit quantization grids.** `EncoderOptions` can set an attribute's
  quantization bits, origin and range, allowing separate encodes to share a
  grid. Values outside the grid are clamped to its edges. Invalid grids and
  non-finite source values are rejected.

## [2.3.3](https://github.com/Filyus/draco-rust/compare/draco-core-v2.3.2...draco-core-v2.3.3) - 2026-11-01

### Changed

- **Explicit thread requests no longer oversubscribe the machine.** Requests
  above the available parallelism are capped to that count, while smaller
  requests are still honored. This avoids slower encoding and decoding from
  running more workers than the machine can use; encoded bytes are unchanged.

## [2.3.2](https://github.com/Filyus/draco-rust/compare/draco-core-v2.3.1...draco-core-v2.3.2) - 2026-10-11

### Fixed

- **Older EdgeBreaker streams number their points as Draco 1.5.7 does.** When
  a split symbol merges two vertices, the slot it empties is now filled from
  the end of the table only if the stream has no attribute data, as Draco
  1.5.7 does for every bitstream version. Streams older than 2.2 that carry
  normals, texture coordinates or other attributes used to have every emptied
  slot filled, which gave the same triangles and the same values at every
  corner, but through a reordered index. Their index and point order now match
  Draco 1.5.7's byte for byte, both for the legacy fixtures and for the old
  bitstreams this crate writes with `legacy_bitstream_encode`. Streams of 2.2
  and later are unchanged.
- **Octahedral normals of streams older than 2.0 decode bit for bit as in
  Draco 1.5.7.** They were turned into vectors with the arithmetic of Draco
  0.9.1 to 1.3.x, a few ulps away from what 1.5.7 and the `draco3d` npm
  package, which three.js uses, produce for the same file. Every bitstream
  version now uses the 1.5.7 arithmetic, as every C++ release applies one
  conversion to all versions. The output no longer matches the decoders of
  0.9.1 to 1.3.x bit for bit.
- **Bitstream 2.0 written with `legacy_bitstream_encode` now decodes in Draco
  1.0.0 when normals use geometric prediction**, as they do at encoding speed
  0. The encoder predicted normals by triangle area and wrote that mode at
  every bitstream below 2.2, but triangle area came with Draco 1.1.0 and
  bitstream 2.1. Draco 1.0.0, the release that wrote 2.0, predicts from one
  triangle and refuses any other mode. At 2.0 the encoder now predicts and
  writes as 1.0.0 did. Draco 1.5.7 and this crate read the stream either way.

## [2.3.1](https://github.com/Filyus/draco-rust/compare/draco-core-v2.3.0...draco-core-v2.3.1) - 2026-10-10

### Added

- **The codec is on npm for JavaScript.** `@draco-rust/decoder` and
  `@draco-rust/encoder` are this crate's decoder and encoder built to
  WebAssembly, for the browser, bundlers and Node, and jsDelivr serves them
  too. The decoder comes whole or cut to meshes, point clouds or the older
  bitstreams. They carry a version of their own, starting at 0.1, and are built
  and published from CI with npm provenance. glTF, FBX, OBJ, PLY and STL are
  there as well, as `@draco-rust/gltf`, `fbx`, `obj`, `ply` and `stl`.

### Changed

- **Meshes with predicted normals or texture coordinates decode faster, with
  the same output.** Each predictor resolves the positions it reads once per
  pass instead of on every read, a float attribute of an EdgeBreaker mesh is
  read a value at a time instead of a component at a time, and the rANS slot
  table is filled a symbol's run at a time. The same position tables speed up
  the encoder's normal and texture-coordinate prediction, with the same bytes
  out. Against 2.3.0:
  - Natively, a grid of 66 thousand points with normals and texture
    coordinates decodes 6% to 7% faster and encodes 3% to 5% faster.
  - On wasm32, meshes with predicted normals decode 27% to 35% faster, with
    or without texture coordinates. Most of that is the normal predictor no
    longer using 128-bit arithmetic (see the fix below), which wasm32 has no
    instructions for. Under Node, the Stanford bunny with normals decodes in
    11.9 ms instead of 17.1 ms, where upstream's `draco_decoder_gltf.wasm`
    takes 13.9 ms.

### Fixed

- **Normals decode correctly on meshes whose positions span the `i32`
  range.** The decoder summed the cross products around a vertex in 128 bits,
  while the encoder, like C++ Draco, wraps them in 64. Once a cross product
  left `i64` the decoder predicted a different normal from the one the encoder
  had subtracted, and decoded the wrong normals. Both now wrap as C++ does.
- **Geometric normal prediction matches Draco 1.5.7 when the summed normal
  is very large.** Three differences, each reached only by large sums: the
  sum's magnitude now saturates at `i64::MAX` instead of wrapping, and for
  streams from Draco 1.0.0, which predict from one triangle, the magnitude is
  truncated to 32 bits and the triangle is added once per face around the
  vertex, as 1.5.7 decodes them.
- **The KD-tree encoder's memory grows linearly with the number of
  components, not with its square, as the decoder's has since 2.3.0.** It
  kept a row of `dimension` values for every level of the tree, allocated up
  front: 1 MB for a cloud of 62 components, 17 MB at 255 and 1.1 GB at 2048.
  - The encoder now keeps one row and undoes each split on the way back, the
    decoder's walk.
  - The encoded bytes are unchanged, and encoding is faster too: 4% to 6% for
    clouds of three to six components and 10% for 64.
- **`PointAttribute::read_f32s` cannot compute a wrapped byte offset.** An
  attribute whose value count was set without sizing its buffer could make
  the offset wrap on 32-bit targets, wasm32 among them, and read the wrong
  bytes instead of leaving the missing values at zero.

## [2.3.0](https://github.com/Filyus/draco-rust/compare/draco-core-v2.2.1...draco-core-v2.3.0) - 2026-10-04

### Added

- **Point clouds encode and decode on several threads. Off by default.**
  `EncoderOptions::set_threads` and `PointCloudDecoder::set_threads` take a
  thread count:
  - `1` (default): the calling thread only, as before.
  - `0`: as many threads as the machine has, up to 16.
  - Any other count: that many threads, up to 16.

  Time by thread count, and the speed-up over one thread, on a laptop with 16
  hardware threads, speed 5, spatial point order, prediction search on:

  | cloud | | 1 thread | 2 threads | 4 threads | 8 threads | 16 threads |
  |---|---|---:|---:|---:|---:|---:|
  | Gaussian splat, 742K points | encode | 0.579 s | 0.357 s (1.6×) | 0.252 s (2.3×) | 0.208 s (2.8×) | 0.196 s (3.0×) |
  | | decode | 0.209 s | 0.096 s (2.2×) | 0.069 s (3.0×) | 0.055 s (3.8×) | 0.052 s (4.0×) |
  | Gaussian splat, 3.2M points | encode | 3.412 s | 2.359 s (1.4×) | 1.713 s (2.0×) | 1.245 s (2.7×) | 0.999 s (3.4×) |
  | | decode | 0.887 s | 0.448 s (2.0×) | 0.346 s (2.6×) | 0.279 s (3.2×) | 0.269 s (3.3×) |
  | Airborne lidar, 10.7M points | encode | 1.660 s | 1.026 s (1.6×) | 0.707 s (2.3×) | 0.674 s (2.5×) | 0.605 s (2.7×) |
  | | decode | 0.685 s | 0.384 s (1.8×) | 0.348 s (2.0×) | 0.333 s (2.1×) | 0.329 s (2.1×) |

  How it behaves:
  - The stream and the decoded cloud are the same on any thread count.
  - Threads apply to sequential point clouds. The encoder works on the
    attributes side by side and splits a large attribute's passes, the order
    search and the spatial curve into pieces. The decoder takes two
    attributes at a time on each thread and dequantizes side by side.
  - A cloud of fewer than 2^17 values (points times attributes) encodes
    without starting a thread. A cloud of two attributes decodes barely faster.
  - A thread the system refuses to start is one fewer, not an error. The
    allocation budget and the decode limits bound a decode on threads as they
    bound one in order. WebAssembly has no threads and ignores the option.
  - `MeshDecoder::set_threads` passes the count to a point-cloud stream read
    through a mesh decoder. `KeyframeAnimationDecoder` decodes on the calling
    thread. For threads, decode through `PointCloudDecoder` and
    `KeyframeAnimation::from_point_cloud`, which is all it does.
  - One thread is the default because a library cannot see what its caller
    already runs. A server or a converter working side by side would have
    every encode and decode multiply its threads by up to 16, and a
    hostile stream would get every core.
- **The encoder can search for the point order that makes the stream
  smallest. Off by default.** `EncoderOptions::set_point_order_search`, for
  sequential point clouds. It starts from the spatial curve, repairs it where
  the other attributes disagree with the positions, and keeps the original
  order or the curve wherever either is already cheaper.
  - Against `set_spatial_point_order`, with the prediction search on: 11.9%
    fewer bytes on a Gaussian splat of 742 thousand points at the default
    speed (6.8% at speed 8, 19.8% at speed 0), 4.2% to 4.5% on two larger
    splats, 8.4% to 8.9% on three photogrammetry scans and an airborne lidar
    capture.
  - A scan or a rotating-lidar capture in its scan order comes out byte for
    byte as without the option.
  - Encoding takes longer: on 1 thread 2.8 to 6 times the encode in file
    order at the default speed, on 16 threads 1.7 to 2.4 times the spatial
    encode.
  - Decoding can be slower too, up to 6% on a large splat, because the
    schemes the encoder then finds smallest take more to undo.
  - Any Draco decoder reads the stream. The decoded points come back in
    another order.
- **KD-tree point clouds can be written in the layout of Draco 1.0 to 1.2.**
  With `legacy_bitstream_encode`, `set_version` takes 2.0, 2.1 and 2.2 for a
  KD-tree point cloud.
  - As in those encoders, the point cloud is one three-component position,
    `Float32` quantized or `Uint32`.
  - The output is byte for byte what Draco 1.0.0, 1.1.0 and 1.2.5 wrote, and
    C++ Draco 1.5.7 reads every combination of version, method and speed.

### Changed

- **Encoding and decoding are faster, with the same bytes out.** Attribute
  symbols are coded with less work and fewer copies:
  - Tagged values are packed through an accumulator.
  - A delta run is corrected in one flat loop under the wrap transform.
  - The symbol plan keeps 33 counts instead of a list the size of the
    attribute.
  - A long rANS decode run takes one dependent table read per symbol instead
    of two, from a slot table half the size.
  - Buffers that were filled with zeros only to be overwritten are written
    once.
  - An attribute's symbols are formed in its corrections' buffer instead of a
    second one.
  - A rANS write multiplies by a reciprocal instead of dividing.

  What it gives:
  - Point clouds: a splat of 742 thousand points and 58 attributes encodes in
    0.53 s instead of 0.81 s and decodes in 0.23 s instead of 0.30 s. A scan
    of eight million points encodes in 0.45 s instead of 0.65 s and decodes
    in 0.34 s instead of 0.36 s.
  - Meshes, against 2.2.1 on three meshes of 1.7 to 69 thousand faces: the
    sequential coder (speed 10) encodes 15% to 26% faster and decodes 7% to
    17% faster. EdgeBreaker (speed 4) gains little, since most of its time is
    connectivity, which is unchanged: about 2% fewer instructions to encode
    and 2% to 3% fewer to decode, all in the attribute symbols.
  - Encoding on one thread takes about a third less memory at its peak on
    scans and lidar captures: 440 MB instead of 695 MB on that scan, 2.1 GB
    instead of 3.0 GB on one of 29 million points. On threads, each attribute
    encoded side by side holds its own buffers. Decoding peaks where it did.
- **Lidar positions decode faster.** For a stream coded at 18 to 20 bits of
  rANS precision, which covers the positions of most lidar captures, a symbol
  whose slot range covers a whole 1/4096 of the table is found in a 32 KB
  summary that stays in the L1 cache, instead of a slot table of half a
  megabyte or more.
  - A rotating-lidar capture of 13 million points decodes in 0.37 s instead
    of 0.58 s, an airborne one of 10.7 million in 0.72 s instead of 0.85 s.
  - The summary is used where it pays on the processors measured and the
    slot table elsewhere. The symbols are the same either way.
- **Point clouds with many attributes decode faster.** The symbol runs of two
  consecutive attributes are decoded in one loop, where the processor works
  on both at once.
  - A splat of 742 thousand points and 58 attributes decodes in 0.19 s
    instead of 0.23 s, one of 3.2 million in 1.00 s instead of 1.19 s, and a
    scan with normals 7% faster. Clouds whose time goes to one wide position
    stream decode as before.
  - The values, and the errors on a damaged stream, are the same. The second
    attribute's symbols are held while the first is decoded, four bytes a
    value more at the peak. A run its payload does not back is left to the
    decode in order, which refuses it as early.
- **Differenced attributes decode faster.** Over a quantized attribute, whose
  range is a power of two, with corrections an encoder writes, undoing the
  differences is a sum modulo that range instead of a clamp, an add and a
  wrap per value.
  - A splat of 742 thousand points decodes 16% faster, one of 1.9 million 6%
    faster (16% in the order `set_point_order_search` writes), and scans and
    lidar captures 3% to 6% faster.
  - A stream not written that way is undone step by step as before. The
    values are the same either way.
- **`set_spatial_point_order` uses a Hilbert curve instead of a Morton
  curve.** 0.35% to 4% fewer bytes on every cloud measured (three splats,
  four scans, two lidar captures), with the same encode time. The option's
  output changes, and it is still a spatial order.

### Fixed

- **A large point cloud with a constant attribute decodes.** Values that are
  all equal entropy-code to a run with no payload, and a point cloud whose
  constant attributes summed past 67,108,864 values was refused with
  `AllocationExceedsInput`. Real scans carry such attributes, an unfilled RGB
  channel on 22.4 million points for one, and the refused streams included
  ones this crate's own encoder wrote and C++ Draco decodes.
  - Such a run is now counted against the attribute's declared size, which
    `DecodeLimits` has already admitted, rather than against the internal
    allocation backstop.
  - A stream claiming more values than the limits allow is still refused at
    its header, before anything is decoded. `DecodeLimits::permissive()`
    puts no bound on that count, as the name says.
- **A mesh with no faces, or no points, carries the connectivity method
  byte**, as C++ Draco writes and reads it in every version.
  - Without it C++ Draco could not decode such a stream, which the web
    converter writes for input without indices. This decoder read C++
    Draco's stream one byte early: without compressed connectivity it
    refused the stream, and with it returned the mesh without its attributes.
  - The stream is one byte longer and now identical to C++ Draco's. A
    faceless stream written by an earlier version no longer decodes
    correctly here, just as it never did in C++ Draco.
- **A face index past the point count is refused** on every sequential
  connectivity path, as C++ Draco's main branch now does (1.5.7 does not).
  - Such a stream decoded to faces past the end of the points, and a caller
    following them, writing an index buffer or looking up an attribute per
    corner, read out of bounds.
  - A varint index is checked before it is narrowed to 32 bits, so one past
    `u32` cannot pass as a small index. No encoder writes such a stream.
- **KD-tree point clouds from Draco 1.0 to 1.2 decode.** Those releases wrote
  bitstreams 2.0 to 2.2 with a header of their own in front of the tree: a
  method byte, the point count again, and for float positions a quantization
  header with one range for all three axes. The decoder read it as the 2.3
  layout and refused it, so no point cloud of positions alone written by
  those releases could be read.
  - Behind `legacy_bitstream_decode`, which is on by default.
  - Checked against C++ Draco 1.5.7 on files written by Draco 1.0.0, 1.1.0
    and 1.2.5. The repeated point count must equal the geometry header's.
- **The encoder writes C++ Draco's bytes when a residual symbol passes
  `i32::MAX`** under the constrained multi-parallelogram scheme. Upstream
  computes its rANS table-size estimate there in `int32_t`, where it turns
  negative and decides which configuration is kept. This encoder computed it
  correctly and kept another, 22 bytes larger on the one mesh in six thousand
  sampled that reaches it. The estimate is never written to the stream, so it
  is now computed in upstream's widths.
- **KD-tree decoder memory grows linearly with the number of components, not
  with its square.** The decoder kept a row of `dimension` values for every
  level of the tree, which goes `32 * dimension` levels deep. Three equal
  points of 2048 components, in about 8 KB of stream, needed about 1 GB.
  - The decoder now keeps one row and undoes each split on the way back. The
    same stream needs about 1 MB.
  - The decoded values are unchanged. A cloud of three components decodes as
    fast as before, within 1%, and one of 64 components 9.6% faster.

## [2.2.1](https://github.com/Filyus/draco-rust/compare/draco-core-v2.2.0...draco-core-v2.2.1) - 2026-09-29

### Fixed

- `EncodedMeshInfo::num_encoded_points` now counts the points the decoder
  reconstructs. An EdgeBreaker encode splits a point wherever an attribute has
  a seam, so a mesh with UV or normal seams decodes to more points than the
  mesh held, and the report said the old number. Per-attribute
  `num_encoded_values` and the position bounds follow the same rule.
  `encode_with_info` does this from what the encoder kept, without walking the
  mesh again.
- `EncodedMeshInfo::num_encoded_faces` no longer counts degenerate faces the
  encoder drops. `draco-gltf` declares accessor counts from this report
  without decoding, so a wrong count described a file that did not hold that
  data.
- Quantizing an attribute whose range is wider than `f32` (for example
  positions near ±1.7·10³⁸) is refused with an invalid-parameter error. The
  range overflowed to infinity, so the encoder wrote a stream that decoded to
  NaN. C++ Draco writes the same broken stream; `COMPATIBILITY.md` records
  the difference.

## [2.2.0](https://github.com/Filyus/draco-rust/compare/draco-core-v2.1.0...draco-core-v2.2.0) - 2026-09-25

### Added

- `Mesh::into_point_cloud` returns the mesh's point cloud without its faces,
  so geometry with no faces can go to `PointCloudEncoder` without copying
  every attribute.
- `EncoderOptions::set_prediction_search` picks each point-cloud attribute's
  prediction scheme by estimated size instead of always using `Difference`.
  On a Gaussian splat scene: 53.02 to 48.82 bytes per point, at about a third
  more encode time. Off by default, so output stays byte-identical to C++
  Draco. Every stream it writes is readable by any Draco decoder.
- `EncoderOptions::set_spatial_point_order` writes a point cloud's points in
  spatial order, so the difference predictor sees near neighbours. On the
  splat scene: 53.02 to 45.47 bytes per point; on an eight-million-point
  photogrammetry capture: 6.26 to 4.23 (−32%). Off by default. Decoded points
  come back in the new order. The curve (Morton for now) is not part of the
  contract and may change.

### Changed

- The symbol coder builds histograms in four interleaved tables and reuses
  the prediction search's estimate for the final encode. A splat encode with
  `set_prediction_search` is about a quarter faster; streams are unchanged.

### Fixed

- `Mesh::finalize` and `PointCloud::deduplicate_attribute_values` now handle
  64-bit attributes (`Float64`, `Int64`, `Uint64`) instead of failing. A PLY
  with a `double` vertex property could not be read into a mesh.
- The encode report no longer names a transform for an attribute coded with
  `PREDICTION_NONE`; `EncodedAttributeInfo::prediction` reads `(None, None)`,
  matching the bitstream.

## [2.1.0](https://github.com/Filyus/draco-rust/compare/draco-core-v2.0.0...draco-core-v2.1.0) - 2026-09-15

### Added

- `Mesh::finalize` and `Mesh::finalize_returning_corner_map`: the pass a reader
  runs once it has built a mesh from scratch, merging bit-identical attribute
  values, then the points those values made identical, then dropping what no
  face names. The first two steps are upstream's
  `TriangleSoupMeshBuilder::Finalize` and their order is load-bearing, which is
  the reason to have the composition rather than three call sites.

  Every reader in the workspace already ended this way, each spelling it out
  itself; the spelling lived in `draco-io` and could not be reached from
  `draco-gltf` once the two crates stopped depending on each other. It composes
  only methods this crate already exposed, so nothing new is possible that was
  not before.

### Changed

- The manifest declares `rust-version = "1.88.0"`, which is the toolchain this
  crate already required. Cargo now says so before the build does, and a CI job
  holds the floor so it cannot drift upward unnoticed.

### Fixed

- The deprecated texture-coordinate prediction scheme (`prediction_scheme`
  3) over a `uint32` position now decodes what the encoder wrote. The encoder
  predicts from its `int32` portable copy of the position; the decoder, which
  registers no such copy for an integral attribute, predicted from the
  attribute itself and read it unsigned, so every coordinate above
  `i32::MAX` was a different number on the two sides. The predictions
  diverged from the first predicted entry, silently for a small mesh and as
  `Texture-coordinate prediction failed` once the orientation bits ran out.
  Found by the `encode_drc` fuzz campaign.

## [2.0.0](https://github.com/Filyus/draco-rust/compare/draco-core-v1.2.0...draco-core-v2.0.0) - 2026-09-05

A breaking release. Its through-line is that a refusal should say what it
refused. Ninety-odd functions across the decode and encode paths returned a
`bool` whose `false` covered a truncated buffer, an uninitialised transform and
an unsupported feature alike, and the reason — where one existed at all — went
to a `debug_log!` the release build drops. `DracoError` itself became an opaque
struct with an `ErrorKind`, which is the change every caller sees. Alongside
that, the bitstream versions an encode accepts are now an enumeration of
combinations that have a round-trip test, the header count guard is replaced by one whose
premise holds, and the encoder reports the choices it makes for itself.

### Added

- `PointCloud::release_spare_storage` frees the attribute storage `clear`
  now retains (see *Changed*), for a caller that decoded one large geometry
  into a mesh it will go on reusing for small ones and wants the memory back.

- `Mesh::remove_points_unused_by_faces` drops the points no face names and the
  attribute values no point names. Neither reaches a decoder in any case --
  both this encoder and upstream's write the geometry the connectivity reaches
  -- but they do reach the quantization range, which is computed over the
  values an attribute holds. A unit triangle carrying a fourth vertex at
  `1000, 1000, 1000` encodes to the same size and returns `1.007095` where it
  should return `1.0`. Upstream keeps them; `COMPATIBILITY.md` records the
  departure.
- `PointCloud::deduplicate_attribute_values` merges bit-identical values in
  every attribute, and `PointCloud::deduplicate_point_ids` merges points whose
  values all coincide -- `Mesh` overrides the second to rewrite the faces that
  named the merged points. Ports of the pair upstream's OBJ and PLY readers and
  its `TriangleSoupMeshBuilder` all run before an encode. Without them two
  vertices carrying the same position stayed two points, so triangles that
  should share an edge shared only a corner and the encoder saw two connected
  components where upstream saw one.
- `DecodeLimits`, installed with `DecoderBuffer::with_limits`, caps what one
  decode may reconstruct: points, faces, and the total size of decoded
  attribute values. Exceeding one fails with the new
  `ErrorKind::LimitExceeded`, which a caller can tell from
  `ErrorKind::AllocationExceedsInput` -- its own ceiling refusing a large file,
  rather than the decoder refusing a malformed one. `permissive()` restores the
  previous behaviour of no ceiling at all; `fuzzing()` is what the `decode_drc`
  target now runs under.

  This is a behaviour change for every caller, and deliberately so. The format
  puts no bound on reconstructed geometry and no bound derived from the stream
  can supply one: a legitimate file decodes to four or five orders of magnitude
  its own size, which is why `decode_budget` is a backstop against unbacked
  reservations rather than a cap. Only an absolute ceiling works, and until now
  only a caller who read `SECURITY.md` had one. The defaults were calibrated
  against real assets and sit an order of magnitude above the largest measured
  stream -- 25 million points, 6.6 million faces, 700 MB -- so they refuse an
  absurd header without policing legitimate files.
- `Mesh::faces` hands back every face at once, where `Mesh::face` answers for
  one. For a caller that walks all of them, `as_flattened()` on the result is
  the mesh's corners in the corner table's own order, so a walk over both can
  zip two slices instead of deriving a corner index from a face index and
  re-proving the bound at each of them.
- `PointCloudEncoder::encoded_point_cloud_info` and `EncodedPointCloudInfo`
  report what a point-cloud encode decided, so the KD-tree-versus-sequential
  choice — which the encoder makes on its own whenever every attribute is
  eligible — is visible. `EncodedMeshInfo`, which a mesh encode now returns
  through `MeshEncoder::encode_with_info` rather than an accessor (see
  **Changed**), gains the resolved bitstream version,
  EdgeBreaker traversal, speed and split-connectivity flag; `EncodedAttributeInfo`
  gains the prediction scheme, prediction transform and the quantization bits a
  transform actually applied. The values are the resolved ones, not the requested
  ones: several encoder arms fall back to `Difference` when the attribute or the
  mesh cannot support what was asked for, and a `quantization_bits` set on an
  integer attribute is not repeated back as though it had been used. Both structs
  are `#[non_exhaustive]`.
- `ErrorKind::AllocationExceedsInput` tells apart a decode refused for asking to
  allocate more than its input could describe.
- `EncoderOptions::set_compression_level`/`get_compression_level` and
  `set_attribute_quantization`/`get_attribute_quantization` cover what the
  `draco_encoder` CLI's `-cl` and `-qp`/`-qt`/`-qn`/`-qg` resolve to at this
  layer, for callers porting CLI settings. `EncoderOptions` already mirrors
  the C++ *library's* `encoding_speed`/`decoding_speed`/`quantization_bits`
  keys byte-for-byte; the CLI's `-cl` is a different, inverted number
  (`speed = 10 - compression_level`) that exists one layer up, in the CLI
  binary alone, and the two were easy to conflate — passing a CLI compression
  level straight into `encoding_speed` silently asks for the opposite of what
  was intended. The new methods are the CLI's own conversion and nothing more;
  see `API.md` for the full comparison.
- `PointAttribute::read_f32s` and `DataBuffer::update_f32s_le` move a float
  channel out of and into an attribute buffer in one pass, without a per-value
  intermediate. They are inverses and are meant to be used as a pair.
  `read_f32s` widens whatever component type the attribute stores, follows the
  value index mapping — so an attribute with fewer unique values than points
  still lands on the right one — and always returns `num_points * components`
  values, zero-filling what the attribute has nothing to give. The length is
  the point of it: the result is a channel addressed by vertex index, so a
  short row for an attribute with fewer components than asked for shifts every
  later vertex onto the wrong values, which is worse than a zero. The four
  copies of this reader that preceded it had drifted into three different
  answers, and two of them indexed the buffer by point directly, which is only
  correct while the mapping is the identity. `update_f32s_le` is named for
  `update` rather than for `write` because it grows the buffer past its end,
  which `write` panics on and `try_write` refuses, and it counts as an update
  so a buffer whose count did not move genuinely was not touched.
- `Mesh::clear` and `PointCloud::clear` drop every face, point, attribute and
  the metadata while keeping the face and attribute lists' allocated capacity.
  They are what the decoders now do to the geometry they are handed, and they
  are what a caller wanting to decode a sequence into one mesh needs in order
  to do it deliberately rather than by luck.

### Changed

- `Mesh::deduplicate_point_ids` is now upstream's operation, and what used to
  carry that name is `Mesh::renumber_points_in_face_order`. The old name was
  wrong in a way that hid a divergence: it renumbers points into face order and
  drops the unreferenced, merging nothing, which reproduces the *numbering*
  upstream's OBJ reader arrives at and none of its deduplication.
- `DracoError::context` adds context to an error while keeping its kind, and
  the twelve decode and encode sites that rebuilt an error as
  `DracoError::general` to add a prefix now use it. Those sites flattened every
  refusal underneath them into one kind, which made a caller's own
  `LimitExceeded` ceiling indistinguishable from a corrupt file.
- `PredictionSchemeDecodingTransform::init` returns a `Status`. It is the point
  where a transform learns the component count it will be handed, and the
  octahedral transforms have no meaning at any width but two: they read and
  write a coordinate pair. Refusing there covers every pairing of scheme and
  transform a stream can name, where guarding a scheme at a time left the next
  pairing open -- the same one-component transform was reached first through
  geometric-normal prediction and then through delta.

- `PointCloud::clear`, and so `Mesh::clear` and every decode into a geometry
  that has decoded before, keeps the dropped attributes' value storage and
  explicit point maps and hands them, emptied, to the attributes the next
  decode adds. A caller decoding many files into one mesh -- a viewer, a
  server -- no longer pays a fresh allocation per attribute per file: the
  next decode grows into the last one's allocations. Measured against the
  same reuse without the retention, in one binary over seven interleaved
  rounds, it is 4-5% off a small mesh's decode and off an 18k-face one, and
  2% off a round-robin of four small meshes. What a reused attribute reads is
  what a fresh one reads -- the storage arrives empty and every resize
  zero-fills -- so no decode sees another's values. The cost is that a cleared
  cloud holds the storage of the largest geometry it has decoded until it is
  dropped or `release_spare_storage` is called.

- Cloning `EncoderOptions` no longer copies its maps. `MeshEncoder::encode`
  and `PointCloudEncoder::encode` clone the bag they are given and keep the
  copy for the call, and that clone used to cost one allocation per map and
  per key -- six on a typical bag, seven percent of everything an eight-face
  encode allocates, and pure bookkeeping. The maps now sit behind an `Arc`,
  so the clone is a reference count; a setter on a bag that is shared at that
  moment copies the maps once for itself and a bag nobody else holds is
  written in place. Reads and writes behave as before, and the type keeps
  `Send` and `Sync`.

- The crate's freedom from `unsafe` is now enforced by the compiler rather than
  asserted in a document. `SECURITY.md` has long promised it and nothing
  checked it; the manifest carries `[lints.rust] unsafe_code = "forbid"`, so an
  `unsafe` block is a build failure, and `forbid` rather than `deny` so no
  module can lift it locally. Nothing in the crate changes — there was none to
  remove. The rule is now stated per crate, and it is deliberately not the same
  one `draco-io` follows: the algorithms here run on bitstream-controlled
  indices throughout, which is the wrong place to be unable to reason about a
  crash.
- **Breaking.** `DracoError` is an opaque struct one pointer wide, in the shape
  of `std::io::Error`, and the variants are now the `#[non_exhaustive]`
  `ErrorKind` enum reached through `kind()`. Construct with
  `DracoError::general(msg)`, `DracoError::buffer(msg)` and their siblings, or
  `DracoError::new(kind, msg)`; read the text back with `message()`, or `Display`
  for the kind and the message together. `DracoError::DracoError` disappears in
  the process — the variant mirrored upstream's `Status::DRACO_ERROR`, which
  upstream qualifies as `Status::`, so the stutter was an artifact of this port
  naming the enum `DracoError`; it is `ErrorKind::General`, and the `Display`
  text has always read "General error".

  The shape is not a style preference. Almost every decode and encode function
  in this crate returns `Status`, so the size of the failure case is paid by the
  success case at every call site: with the message stored inline,
  `Result<(), DracoError>` was 32 bytes and needed dropping, so those functions
  returned through a hidden out-pointer and every `?` expanded to `String` drop
  glue. Boxed, `Ok(())` is a null pointer in a register and the drop glue is one
  shared function.
- The `thiserror` dependency is gone; `Display` and `Error` for `DracoError` are
  written out, and it was the only thing the crate used the derive for.
- **Breaking.** The fallible methods of `AttributeTransform`, of the
  `PredictionScheme` family, and of the sequential attribute coders return
  `Status` instead of `bool`, and their failures propagate to `MeshDecoder`,
  `PointCloudDecoder`, `MeshEncoder` and `PointCloudEncoder` rather than being
  replaced by a fixed sentence one hop below the API. A truncated stream now
  reports which structure ran out, three layers up. `is_initialized`,
  `is_valid_quantization_bits` and `are_corrections_positive` stay `bool` — they
  are predicates, not outcomes.
- **Breaking.** `DirectBitDecoder::decode_next_bit` returns `Option<bool>`: its
  bits are a `Vec<u32>` filled by `start_decoding`, so a read past the end is
  exactly knowable and no longer indistinguishable from an encoded zero. Its rANS
  siblings keep `bool` and document why they cannot answer the same question —
  the state legitimately falls below `l_base` on 26% of reads in streams this
  crate encodes and decodes back byte-exactly, so there is no local signal, and
  the guard belongs at the call sites where the read count is bounded
  structurally.
- **Breaking.** The bitstream versions an encode accepts are an enumeration per
  geometry/coder combination — `version::EncodeTarget::claimed_versions` — each
  entry carrying an encode/decode round-trip test, rather than the interval
  from 1.0 to the newest: 259 values for a mesh, including minors that never
  existed, most of which produced a stream this crate's own decoder rejects.
  `EncoderOptions::set_version` still takes `(major, minor)` and still accepts
  any pair; what changed is where an unsupported one is refused. The check is
  `version::validate_encodable_version`, run by `MeshEncoder::encode` and
  `PointCloudEncoder::encode` once the target is known — it cannot run in the
  setter, which does not yet know whether it is configuring a mesh or a point
  cloud, EdgeBreaker or sequential. So a version that used to encode into an
  unreadable stream now fails at `encode()`, with an `UnsupportedVersion` error
  naming what the target does claim, and `(0, 0)` still means "use the
  default". The list is shorter than what the setter accepted and longer than
  what it wrote correctly: the pre-2.2 layout fixes below are what a legacy
  version can now carry, and an EdgeBreaker mesh is claimed at 2.2, 2.1, 2.0,
  1.2 and 1.1. Narrowing cannot diverge from upstream: C++ Draco has no version
  setter at all.
- **Breaking.** `DracoError::is_count_exceeds_bitstream` and the message-prefix
  constructor behind it are gone with the guard they described.
- **Breaking.** `version::OLDEST_ENCODABLE_VERSION` is gone. It named 1.0 as the
  floor of an interval that no longer exists, nothing had read it since
  `claimed_versions` replaced that interval, and no released Draco ever wrote
  bitstream 1.0 — the oldest that turns up is 1.1, from Draco 0.9.1.
- **A declared count no longer allocates.** The header's point, face and value
  counts are what the decode works *towards*; the memory follows the data, and
  arrives as the data does.

  What this replaces is a guard that refused a count above the remaining
  bitstream in bits. That premise was false — geometry whose values are all
  equal entropy-codes to a size independent of the count, so this crate wrote
  100,000 points into 171 bytes and then refused to read the file back — and
  the ratio that replaced it, 2^20 bytes allocated per input byte, was the
  wrong instrument rather than the wrong constant. A ratio scales with the
  input, and the input is the attacker's: the `decode_drc` fuzz target found a
  26 KB stream naming 1,095,910,464 faces that reserved 13 GB and cleared the
  ratio with room to spare, then a 9 KB one naming 33,686,016 points of 255
  components that reserved 8 GB. Halving the constant halves nothing — twice
  the input buys twice the allocation.

  So the decode paths grow instead. `decode_symbols` appends into a caller's
  `Vec` rather than filling a slice sized up front, starting at eight symbols
  per remaining input byte and growing on what it actually decodes. A
  sequential attribute's buffer is left unreserved by `init_deferred` and sized
  by whichever decoder writes it, once the values exist. Dequantization sizes
  its target against the source it is reading. Raw values size theirs from the
  stream, which has to carry them literally. `EntryToPointIdMap::Identity`
  ends the four-bytes-per-point array that spelled out `0, 1, 2, …` for a
  sequential decode. A symbol *count* keeps a floor of one bit each, which is
  a real bound for a count even though the all-equal argument makes it false
  for values; the ratio stays behind all of it as a backstop.

  Measured on the two artifacts that started this: the largest single
  allocation is now 26,386 and 9,034 bytes — the size of the input in both
  cases, which is the property being aimed at. Across the 2,367-file
  `decode_drc` corpus the largest is 8.4 MB, and `EdgebreakerConnectivityDecoder`
  already worked this way, so this extends a line rather than opening one.

  Upstream's own `faces > remaining/3` is still not adopted: at three bytes per
  face it is 24 times stricter than one bit per symbol, so a file this crate
  accepts and upstream refuses still decodes here, which is the direction the
  difference is meant to run.
- A tex-coord prediction scheme forced onto an attribute that is not a texture
  coordinate is refused. Both tex-coord predictors work on two components, and a
  normal presents two once the octahedron transform has folded it from three, so
  the scheme was accepted for normals and wrote values the normal decoder cannot
  read back. Three-component attributes were already refused, which is why only
  normals slipped through.
- The EdgeBreaker traversal reports `DracoError` rather than `String`, removing
  the last error type in the crate that was not `DracoError`. Behaviour-neutral.
- The texture-coordinate orientation count is bounded by the entry count rather
  than by the remaining stream in bits. `compute_original_values` pops exactly one
  orientation per predicted entry, so a count above that can never be consumed
  whatever the stream holds; the previous bound assumed one rANS bit per
  orientation, which a run of identical ones beats.
- A prediction scheme is no longer named in a bitstream that predates it. The
  encoder now carries the version each scheme was introduced at and substitutes
  the one its era used: `MeshPredictionConstrainedMultiParallelogram` arrived in
  Draco 0.10.0, which writes bitstream 1.2, and
  `MeshPredictionTexCoordsPortable` and `MeshPredictionGeometricNormal` in Draco
  1.0.0, which writes 2.0 — neither of the latter two identifiers occurs
  anywhere in the 0.9.1 or 0.10.0 sources. Naming one anyway is not a graceful
  degradation: Draco 0.9.1 hands any id it does not recognise to
  `PredictionSchemeDifference`, so the correction values are read as plain
  deltas and the file opens, reports the right vertex count and reconstructs
  different geometry with no error anywhere. The two schemes that predict from
  position are worse still, because a modern decoder accepts them and answers
  wrongly: below 2.0 upstream's `InitPredictionScheme` gives the predictor the
  final position attribute rather than the portable one, and at that version the
  final attribute already holds dequantized floats, which
  `GetPositionForDataId` then truncates into `VectorD<int64_t, 3>` — on a
  unit-scale mesh every coordinate collapses to 0 or ±1 and every cross product
  is degenerate, whatever the encoder predicted against. That branch is not an
  oversight; it exists for `MESH_PREDICTION_TEX_COORDS_DEPRECATED`, the one
  pre-2.0 scheme with a parent attribute, whose predictor really is
  float-domain. So there is no encoder-side domain that makes a pre-2.0
  geometric normal readable — the combination is outside the format, and the
  encoder declines to write it rather than trying to agree with it. Before the
  rule existed, roughly 40% of a 289-point mesh's normals landed on the wrong
  point at 1.1 and 1.2, with the point and face counts still right; it was found
  only by checking a real decoder, since this crate's own encoder and decoder
  read the same wrong location and agreed with each other. The decoder still
  reads a genuine old file that used either scheme below 2.0, which needed the
  mirror of upstream's two branches: below 2.0 the parent is the attribute
  itself, dequantized in place as soon as its own turn ends, and from 2.0 it is
  the portable copy.
- **Breaking.** `MeshEncoder::encoded_mesh_info` is gone; `encode_with_info`
  takes its place, encoding and returning the `EncodedMeshInfo` by value in one
  call. `encode` itself now produces the bitstream and nothing else.

  The description was never a byproduct of encoding — deriving it costs a sweep
  of every position for its bounds and a copy of the encoded point order per
  attribute, work no part of the bitstream depends on — and every caller paid
  for it whether or not it ever asked. Making the accessor lazy was tried first
  and rejected: it puts three costs on what reads as a query, needing
  `&mut self` (so it cannot be reached through a shared reference or from two
  threads), keeping every piece of derived state alive until someone asks, and
  surfacing a failure away from the call that caused it, or never. Asking for
  the description where it is wanted has none of those, and hands back an owned
  value rather than a borrow.

  `PointCloudEncoder::encoded_point_cloud_info` deliberately stays an accessor.
  A point cloud's report really is a byproduct — it is assembled from what the
  encode already produced, without a second pass over anything — so there is
  nothing there for a caller to opt out of.
- The encode paths do less work for the same output. Attribute quantization
  computed its parameters twice per encode, once for the encode and once to
  describe it; `f32::floor` in `quantize_float` was a call into libm on a
  baseline x86-64 target, run once per component of every value; and the path a
  mesh encode actually takes re-derived both byte offsets and re-proved both
  bounds for every component of every point, after a check that already covered
  the whole entry. Measured as instruction counts under callgrind against
  upstream 1.5.7 on the same meshes, one encode at speed 5 fell `10-14%`,
  putting two of the four seeded payloads at parity with the reference.

  The decoder lost `10.8%` of its instructions over the same rounds. The raw
  symbol run now decodes against hoisted tables instead of re-proving the
  probability table's invariants once per symbol; the corner table appends a
  face rather than rederiving, every face, which face it is being asked to grow
  to; and the vertex-hole table reaches its end by pushing rather than by a
  resize that fills an entry the next line overwrites. On the seeded matrix the
  decode is now at or above the reference on all twelve payload-and-speed
  cells, which has not been true before.

  Nothing about the encoded bytes changes; every one of these is the same
  output computed with less work, and the byte-for-byte parity tests against
  C++ Draco are what says so.
- Five more rounds of the same, over the mesh encoder, the mesh decoder and the
  KD-tree point-cloud encoder. A face's degeneracy is read as one chunk of the
  vertex map instead of through three accessors, and asked once per face rather
  than once per corner; the pass that sizes the half-edge counters drops the
  branch that kept it from vectorizing; four walks that asked the corner table
  for the same neighbour twice in a row now ask once; the decoder's
  point-to-value mapping walks the corner table and the face list as two slices
  instead of deriving a corner index it already had; and the KD-tree encoder's
  `partition` reaches the axis column directly and swaps two points at once
  rather than one component at a time. One operation at speed 5, instructions:
  mesh encode `-5.8%` to `-8.3%` across the seeded grid, ribbon and torus, mesh
  decode `-2.4%` to `-3.4%` across those and the fan, and a KD-tree point-cloud
  encode `-22.8%`. On a same-platform interleaved clock the encode's `-6.9%` in
  instructions was `-7.0%` in time. The mesh encode is now ahead of a
  same-platform build of upstream 1.5.7 on every seeded payload, which was not
  true of the ribbon before.

  Byte-for-byte output again, and on the KD-tree path that is load-bearing
  rather than reassuring: the permutation `partition` leaves decides the order
  a leaf writes its remaining bits in, so two partitions agreeing on the split
  index and not on the order would produce different files carrying the same
  points.
- The mesh decoder's turn, and six rounds of it. Four are the same finding:
  a small function an inliner declined because of prose it would never run.
  Rust builds an error message at the call site -- `format!` is an argument
  struct and a formatting call -- so a function whose live body is three stores
  was priced as though it were forty and emitted as a real call. Both attribute
  traversals' per-vertex observers, `mark_vert_not_hole` at `8,836` calls a
  decode, and the three active-corner-stack accessors now build their messages
  through `#[cold] #[inline(never)]` constructors and inline into the walks
  that use them; the depth-first observer also writes its two output arrays by
  index instead of pushing, since a `push` carries a reallocation path an
  inliner prices whether or not the capacity is there. The fifth round is the
  constrained multi-parallelogram predictor, `40%` of a speed-0 decode, where
  the qualifying test's six data-dependent branches collapse into two unsigned
  maxima and one comparison, three range tests into one, and two fills that a
  copy overwrote into `copy_from_slice`. The sixth is the same predictor again:
  its accumulator was zeroed before the parallelogram terms were summed into
  it, and a zero-fill over a runtime-length slice is a `memset` **call** --
  `9,213` of them per speed-0 decode, twelve bytes each -- so the first term
  used now sets the accumulator and the zeroing is gone.

  One decode, instructions under callgrind against a same-platform `gcc -O3`
  build of upstream 1.5.7: `-14.3%` to `-15.9%` at speed 0 and `-3.6%` to
  `-4.6%` at speed 5, across the seeded grid, ribbon, torus and fan. **This
  one converts** -- base and head interleaved, four rounds of `150` decodes,
  minima: `-11.0%` to `-12.6%` at speed 0 and `-2.0%` to `-3.6%` at speed 5,
  with every per-round difference negative. Removing a call takes
  argument marshalling and stack traffic off the critical path, where removing
  index arithmetic from a chain of dependent loads takes nothing off it; the
  decode had only ever measured the second kind before. Against the same
  reference on the clock the decode is now `1.15x` to `1.37x` ahead on all
  twelve payload-and-speed cells, with the speed-0 column -- three of four
  payloads within `5%` of the reference before these rounds -- the one that
  moved.

  Decoded output is byte-identical, checked per round rather than inferred from
  the test suite: every seeded payload at speeds 0, 5 and 8 and all 33 `.drc`
  files in `testdata`, dumped face-by-face and value-by-value and compared
  against the same dump from the parent commit.
- The workspace builds release with `codegen-units = 1` and full LTO. This
  affects the binaries and benchmarks built *from this repository* and nothing
  a consumer gets: a dependency is built under the consuming workspace's own
  profile. It is recorded because every performance figure in `PERFORMANCE.md`
  is now taken under it.

### Removed

- `GeometryDecoder`, the trait a decoder was to present to attribute decoders,
  and its one implementation. Nothing in the workspace ever called it through
  the trait, and it could not usefully answer: a decoder never owns the
  geometry, so `point_cloud`, `mesh` and `corner_table` all returned `None`
  while attribute decoders took the geometry as an argument. `PointCloudDecoder`
  keeps its inherent `get_geometry_type`, which is the one method that had an
  answer.
- `PredictionSchemeNormalOctahedronCanonicalizedTransformBase::rotate_point_reverse`,
  which nothing called. Upstream has no counterpart: it rotates by the
  complement at the call site, and `rotate_point` does that here too.

### Fixed

- `MeshDecoder::decode` and `PointCloudDecoder::decode` replace what the mesh
  or cloud they are given already held, instead of adding to it. Both take it
  by `&mut`, and every stage below them appends -- attributes are pushed, faces
  are written from index zero -- so decoding a second stream into a mesh that
  had decoded a first left it carrying both: a position/normal/texcoord stream
  decoded twice came out with six attributes, twenty times with sixty, the
  first of each set stale. The point and face counts stayed right throughout,
  which is why nothing noticed; the mesh is now cleared on entry, so those
  counts and the attribute list agree again. A caller who has always passed a
  fresh mesh -- which is every caller in this repository, and the only usage the
  suite covered -- sees no change.

- The `traversal_method` byte named an order the position values were not
  written in. At speed 0 the position walks the mesh by max prediction degree,
  except where one connectivity is shared by several attributes, where upstream
  takes the prediction degree back and the walk falls back to depth first. The
  byte was written from the speed alone, so those streams announced a walk the
  decoder then performed while the values had been ordered by the other one,
  and every value was read onto the wrong vertex. The two now come from one
  predicate. The constrained multi-parallelogram scheme is where it surfaced,
  its crease-edge flags being counted per vertex fan and the two walks
  disagreeing on the fans, but nothing about the defect was particular to that
  scheme: the schemes that do not read a side stream took the same wrong values
  in silence.
- An encoding speed outside the documented 0..=10 produced different bytes from
  C++ Draco. The entropy coder's compression level is `10 - speed`, and upstream
  sets it through `SetSymbolEncodingCompressionLevel`, which refuses anything
  outside 0..=10 and leaves the option unset, so `EncodeSymbols` falls back to
  its own default of 7; this crate passed the raw value through, so a speed of
  11 became level -1 and shortened the symbol bit length by 2 where upstream
  adjusted nothing. Byte parity now holds across -20..=20, pinned by
  `parity_encode_bytes_speeds_outside_the_documented_range` — which also gave
  the neighbouring `parity_encode_bytes_all_speeds` the assertions it had been
  missing, having only ever printed its verdict.
- Quantizing an attribute with parameters computed for a narrower one panicked
  with "the len is 2 but the index is 2", reachable through the public
  `AttributeTransform::transform_attribute`. The inverse direction had checked
  that length since it was written.
- `AttributeQuantizationTransform::encode_parameters` wrote `-1` truncated to
  `0xFF` as the quantization-bits byte and reported success, emitting a value no
  decoder accepts. The sibling octahedron transform had always gated the same
  method.
- The normal encoder accepted a quantization bit count of 1 or above 30 — the
  octahedron transform carries 2..=30 — leaving the transform uninitialised while
  reporting success; the encode failed later, at the folding step, naming nothing.
- Two `unwrap()` calls on the portable texture-coordinate encode path panicked on
  a scheme that had mesh data but no corner map, after a check covering only the
  first.
- `CornerTable::opposite` and `vertex` return the invalid sentinel for a corner
  past the table instead of indexing out of bounds. Roughly twenty-five index
  expressions in that file funnel through the two.
- A KD-tree stream claiming more splits than its half bits cover read zeros past
  the end and kept building; it is refused.
- Encoding below 2.2 wrote 2.2 layouts inside older streams in five places, all
  one root cause: a sub-buffer built with `EncoderBuffer::new()` reports version
  0, which every version branch reads as "newest". The EdgeBreaker traversal
  block, the deprecated tex-coords, geometric-normal and portable tex-coords
  schemes, and the pre-2.0 quantization parameters are written in the layout the
  target version specifies.
- A stream written at compression level 0 by Draco 0.9.1 or 0.10.0 decodes to
  its geometry rather than to the origin. Those streams carry no prediction
  scheme, and upstream's sentinel for that is `PREDICTION_NONE` = -2 = `0xFE`;
  the pre-2.0 shims that walk the prediction header to reach the quantization
  parameters behind it tested `0xFF` alone, stepped one byte in, and read the
  parameters shifted. The range came out zero, so every position dequantized to
  the origin — with the point and face counts right and the decode reporting
  success, which is why the fixture suite never saw it.
- **Breaking, on the bitstream.** A point cloud below 2.0 carries its
  quantization parameters inline, before the integer values, as a mesh already
  did. Upstream decides the placement on the version alone —
  `DecodeQuantizedDataInfo` is called from `DecodeIntegerValues` below 2.0 and
  from `DecodeDataNeededByPortableTransform` above it, in an attribute decoder
  shared by both geometry types — and this crate split the rule by geometry
  type on both sides at once, so its own round trip agreed with itself while no
  C++ decoder could read a 1.3 point cloud. A 1.3 point cloud written by 1.x is
  not readable by 2.0 and the reverse, which is the point: only one of them was
  ever Draco.
- A pre-1.2 stream no longer carries the rANS zero-run token. Token 3 in a
  probability byte means "a run of zero-probability symbols follows" only from
  Draco 0.10.0, whose bitstream is 1.2; before that it meant "three extra
  probability bytes". An old decoder reads the run byte as a length prefix and
  loses the rest of the table. The asymmetry is why this survived: an old stream
  never contains token 3, so every later decoder reads one, and only writing the
  old version breaks.
- The prediction scheme is chosen from what the target bitstream can name.
  Constrained multi-parallelogram, portable tex-coords and geometric normal all
  postdate 1.1, and speed 0 selects the first of them, so a 1.1 stream written at
  speed 0 was readable by no released decoder — Draco 0.9.1's factory returns
  null for an unknown scheme and drops the prediction silently, and modern Draco
  refuses the stream outright.
- The position values are ordered by prediction degree only when the target can
  say so. That order is declared by an attribute traversal byte that arrived in
  1.2; below it a decoder assumes depth first, so a speed-0 encode wrote values
  in an order nothing reconstructs and produced a mesh with every vertex in the
  wrong place.
- Topology split events below 1.2 are written in that version's layout — two
  absolute `u32` ids and a byte for the edge, with no bit-coded section after
  them — rather than the delta/varint pair and packed edge bits that arrived in
  1.2. The decoder had always read both. This is why 1.1 is back on the claimed
  list: it worked for a mesh with no split events, which is every grid, and
  silently produced wrong faces for anything that splits.
- Sequential meshes switch counts *and* face indices to varints at 2.2, not at
  the major. The face-index branch had no version gate at all, so a 1.3 mesh with
  65,536 or more points decoded without error, with the right face count, and
  with different faces.
- The four decode-path allocations sized from `num_points * num_components` are
  fallible, and the product is computed with `checked_mul` — `usize` is 32 bits
  on the wasm32 target this ships to, where a large point count times 255
  components wraps rather than saturating.
- `DecoderBuffer::decode_least_significant_bits32` rejected `nbits > 32` but
  not `nbits == 32` itself, and computed `1u32 << nbits` to build the mask —
  the exact width the tagged symbol scheme uses for a prediction residual
  whose top bit is set, which its own decode loop already treated as valid
  (`len == 0 || len > 32` rejects only the two neighbors of 32). A debug build
  panics with "attempt to shift left with overflow"; a release build does not
  panic and instead returns 0 for the read while reporting success, so the
  decoded attribute is silently wrong rather than absent. `DirectBitDecoder`,
  `RAnsBitDecoder` and `FoldedBit32Decoder` already handled width 32 correctly
  in the same crate; only this one bit reader had not. Found while checking
  `quantization_bits` at its upper bound — reachable with no quantization
  involved at all, from `symbol_encoding::encode_symbols`/`decode_symbols`
  directly on a single `u32::MAX` value.
- `AttributeQuantizationTransform` accepted `quantization_bits` up to 31.
  Upstream's own `IsQuantizationValid` caps it at 30, same ceiling as the
  octahedron transform's `2..=30`; a prior comment on the Rust constant read
  the two ranges as deliberately different sizes, which is not why they
  differ — 30 is the shared ceiling, and 31 quantized and encoded without
  complaint into a stream that a real mesh's prediction residuals could drive
  straight into the bit-reader bug above, on decode by this crate or any
  other. This narrows the range to match upstream rather than relying on the
  bit-reader fix alone to make 31 safe.
- `decoder` without `point_cloud_decode` failed to compile. The pre-1.2 shim
  `carries_transform_byte` sat behind `point_cloud_decode` while the mesh
  decoder's own legacy path calls it too; it is now gated on both of its
  callers — `point_cloud_decode` and `legacy_bitstream_decode` — which also
  keeps it from reading as dead code in a `decoder` build that compiles
  neither. Every combination of the crate's seven encode/decode features — 46
  distinct sets once the ones an implied feature makes identical are folded
  together — builds with no warnings, as do `debug_logs` and
  `force_sequential_seeds` on top of the defaults. CI checks the powerset now
  rather than a picked list, because a picked list is what let this through.

## [1.2.0](https://github.com/Filyus/draco-rust/compare/draco-core-v1.1.0...draco-core-v1.2.0) - 2026-08-01

A hardening release for the encoding side. Geometry handed to an encoder
normally came out of a file some other library parsed, so its point count, index
buffer, attribute mappings and quantization settings are as untrusted as the
file was, and nothing between the two re-checked them. Found by a new
encoder-side libFuzzer target and by an audit of that target's own first fixes;
every case below is pinned as a regression test.

### Added

- `DracoError::is_count_exceeds_bitstream` tells apart the decoder's
  count-versus-size header refusal. It is the one decode refusal that can be a
  false positive: the bound assumes at least one bit per point or face, which
  highly repetitive geometry beats.
- `PointAttribute::is_mapping_identity` reports whether point ids are used
  directly as attribute value ids, so a caller validating a mapping answers in
  one comparison instead of a `mapped_index` call per point.
- `version::validate_encodable_version` and `version::OLDEST_ENCODABLE_VERSION`
  state which bitstream versions this crate writes: 1.0 up to the newest for the
  geometry type.

### Changed

- The encoders validate the geometry they are given before encoding it, and
  refuse what they cannot encode instead of panicking. An attribute must have
  components, a valid data type, a point map that lands inside its own value
  array, a stride at least as wide as its element, and a buffer long enough for
  the values it reports; a mesh face must reference points the mesh has; the
  target bitstream version must be one this crate writes; and
  `force_predictive_traversal` requires a target below 2.0, which its own
  comment already said and nothing checked. Callers passing geometry assembled
  from a file now get a `DracoError` where the encoder previously indexed off
  those numbers.
- A mesh needing more attribute groups than the bitstream's one-byte count field
  holds is refused rather than truncated. At 256 groups the count wrapped to
  zero and the decoder read the following bytes as attribute data; 255 groups
  still round-trip.
- `KeyframeAnimation::add_keyframes` returns `-1` instead of writing past the
  attribute buffer when the component count does not fit the `u8` that stores
  it, or when the declared scalar type is not the element type of the slice.

### Fixed

- Encoding a mesh at a high quantization setting no longer allocates a frequency
  table the size of the largest prediction residual. A 100-point mesh at
  `-qp 30 -cl 10`, both legitimate settings, asked for roughly 17 GB and took 13
  seconds; symbols above 2^18 now live in a map, so the same frequencies - and
  therefore byte-identical output - cost the number of distinct symbols instead
  of their magnitude.
- Reusing a `MeshEncoder` for a second mesh no longer inherits the first one's
  connectivity. Each encode caches a corner table and its maps for the attribute
  stage and the sequential path does not rebuild all of it, so encoding an
  attributed mesh with EdgeBreaker and then a plain mesh sequentially produced a
  stream this crate's own decoder rejects.
- A point cloud encoded at a bitstream version below 1.3 omitted the header
  flags field, leaving the stream two bytes short of what its own decoder reads,
  so an explicit `set_version(1, 0)` produced a `.drc` nothing could decode.
  Upstream writes that field for every version, and the mesh encoder already
  did.
- The quantization transform and its parameter scan report a failure instead of
  indexing when a source offset falls outside the attribute buffer, matching the
  octahedron transform's counterpart.
- Three arithmetic operations this port performed in a signed type where
  upstream uses an unsigned one no longer panic in a debug build: the portable
  tex-coord predictor's squared-norm product, the rANS table-size estimate, and
  the constrained multi-parallelogram scorer's zig-zag of a full-range residual.
  Release output is unchanged; the random-mesh parity sweep against the
  reference encoder now passes on all 388 meshes.

## [1.1.0](https://github.com/Filyus/draco-rust/compare/draco-core-v1.0.5...draco-core-v1.1.0) - 2026-07-31

### Changed

- A point cloud encoded without an explicit `encoding_method` now uses the
  KD-tree encoder, as Draco does, instead of the sequential one. Upstream picks
  KD-tree for any cloud whose attributes it can handle at any speed below 10,
  and the default speed is 5, so this was the common case: the same input
  produced a different method byte and an entirely different payload from the
  reference encoder. Callers that want the previous output should ask for it
  with `set_encoding_method(0)`; those that already did are unaffected. The
  KD-tree encoder reorders points, so anything comparing decoded points by index
  needs to compare them as a set instead.
- Normals and texture coordinates are predicted the way Draco predicts them at
  encoder speeds 0 to 3: geometric-normal prediction for normals, and portable
  tex-coord prediction reading quantized positions. The encoder now agrees with
  C++ Draco byte for byte on every attributed mesh in the parity suite, at every
  speed. On meshes whose normals are already smooth, those schemes can cost more
  than a plain delta -- that is upstream's tradeoff, and the output is now
  identical to what C++ Draco produces for the same input.

### Fixed

- Encoding a mesh with vertices no face references no longer panics. Point
  deduplication rewrote each attribute's buffer to hold only the surviving
  points but left the attribute reporting its old `size()`, so anything walking
  it by that count read past the buffer's end -- which the quantization
  transform does while computing min/max. Clean meshes hid this, because there
  the surviving count equals the original; raw scanned geometry does not. The
  Stanford bunny in `testdata` carries 35,947 vertices of which 1,113 are in no
  triangle, and loading and encoding it failed outright.
- The mesh encoder no longer panics on a mesh whose faces are degenerate. Three
  distinct faults, all reachable through `encode()` on geometry a caller can
  legitimately hand it: the tex-coord predictor indexed a corner table entry
  that a zero-area face leaves unset; a mesh whose faces are *all* degenerate
  reached code assuming at least one encoded point, where C++ Draco rejects the
  input outright and now so does this; and a vertex reachable only through a
  degenerate face was written an attribute value the connectivity header's
  vertex count never accounted for, which corrupted every byte after it while
  `encode()` still returned `Ok`. The last is the serious one -- it produced a
  silently wrong stream rather than an error.
- The constrained multi-parallelogram predictor picks the same configuration
  C++ Draco picks when two configurations cost the same. Its per-vertex search
  enumerated candidates in bitmask order; Draco enumerates them by increasing
  number of parallelograms used and, within each count, in `std::next_permutation`
  order. Both searches cover the same set and both find a genuinely optimal
  configuration, so no decoded value was ever wrong -- but on a tie the winner
  is whichever was visited first, and which configuration won is itself written
  to the stream as crease flags. This was the dominant source of byte
  differences on meshes dense enough to offer a vertex several parallelograms.
- Decoding a malformed mesh no longer allocates for geometry the stream only
  claims to contain. The edgebreaker decoder sized the mesh, the corner table
  and the per-vertex hole table from the face and vertex counts in the header,
  before the checks that would reject the stream had run; a 374-byte fuzz input
  claiming 724 million faces cost 8.7 GB and a second, and was then rejected on
  a payload size that could never have fit the buffer. The corner table now
  grows a face at a time as faces are decoded, and the mesh is sized from it,
  so memory follows the geometry actually present. No accepted stream changes,
  and the counts still bound the traversal. Notably without a
  faces-per-byte cap: edgebreaker connectivity is rANS-coded and can go below a
  bit per face, so any such limit would be a guess about compression that a
  valid stream could fall foul of.
- Encoding a mesh at high quantization no longer allocates gigabytes for
  predictions it discards. The entropy tracker's frequency table is indexed by
  symbol value, so it costs memory proportional to the largest symbol rather
  than to the number of distinct ones, and `peek` -- which scores a candidate
  the predictor may well reject -- grew it just as `push` does and never gave
  the growth back. One rejected candidate whose averaged prediction overflowed
  held a couple of billion entries for the rest of the encode. Measured across
  400 randomly generated meshes at 1 to 30 quantization bits, peak memory fell
  from 21.9 GB to 7.0 GB and wall clock from 65 s to 41 s, with byte-identical
  output.
- The portable tex-coord predictor applies Draco's three overflow checks when
  encoding, not only when decoding. Upstream shares one predictor between its
  encoder and decoder so both sides check; the two halves here are separate and
  the encoding one did not, so it wrapped silently and produced a stream for
  non-manifold meshes C++ Draco declines to encode at all.
- Point clouds now encode byte for byte as C++ Draco does, on both the
  sequential and the KD-tree path, at every speed. Four faults stood between:
  an integer attribute with quantization requested for it was announced as
  quantized and then written raw, desyncing every attribute after it in the
  stream; a normal attribute nobody asked to quantize selected the octahedral
  encoder, which cannot encode one, and the encode failed; the KD-tree method on
  a cloud with no attributes indexed attribute zero and panicked; and the
  KD-tree traversal left points in a different order than upstream's within each
  split, which the bitstream records wherever a node holds one or two points.
  Which encoder writes an attribute is now decided once, from the data type
  first, and the identifier byte in the stream is that same decision rather than
  a second guess at it.
- The point-cloud bitstream version is 2.3 for both methods, as upstream writes
  it. The sequential path claimed 1.3, which also wrote the attribute count as a
  fixed `u32` where every reader expects a varint.
- An attribute with interior seams -- a vertex carrying more than one texture
  coordinate -- was encoded with its values in the wrong order, so a decoder
  returned them attached to the wrong points. The attribute's own corner table
  is now walked depth first, seeded by the edgebreaker corner order, as Draco
  does; it was previously enumerated by vertex index, which is the identity
  permutation rather than an encoding order. Affected encoder speeds 0 to 5,
  where each attribute keeps its own connectivity; from speed 6 up the mesh is
  split on seams into a single connectivity and was already correct. Reachable
  from this crate's API, not from the glTF, OBJ or FBX readers, which hand the
  encoder one attribute value per point.
- Texture coordinates were predicted from the original float positions while the
  decoder predicts from the quantized ones, so the two disagreed and the decoded
  UVs were wrong at speeds 0 to 3. The portable position attribute now also
  carries the point map its predictors index it by, without which the lookup
  returned whichever vertex happened to sit at that entry.
- Corrections from a mesh prediction scheme are no longer zig-zagged when the
  transform already makes them positive. The decoder decides this from the
  transform written to the stream, and the encoder now decides it the same way
  instead of consulting a scheme object that mesh predictors never populate.
- A normal attribute with integral values no longer fails the encode outright.
  It selects geometric-normal prediction, which has no octahedral quantization
  to work from, and now falls back to a delta as Draco's own scheme factory does
  when a mesh scheme cannot be built.
- At speed 0 the position attribute alone is walked in max-prediction-degree
  order; every other attribute is walked depth first. The encoder declared and
  used the position's order for all of them, producing streams that named an
  order they were not written in.
- Octahedral normal quantization is computed in `f64`, as upstream does, rather
  than in `f32`. The rounding rule was already the same; only the width of the
  intermediate differed, and that decides the result whenever the value being
  floored lands exactly on `.5`. Ordinary normals do that regularly -- for
  `(0, 0.7071, 0.7071)` the octahedral coordinate is exactly `511.5` at 10 bits
  -- so the encoder picked the neighbouring coordinate and wrote a normal
  roughly one quantization step away from the one C++ Draco writes for the same
  input. Byte parity with the C++ encoder on attributed meshes went from 24 of
  55 cases to 38, with every remaining difference confined to speeds 0 to 3.

## [1.0.5](https://github.com/Filyus/draco-rust/compare/draco-core-v1.0.4...draco-core-v1.0.5) - 2026-07-30

### Changed

- `SUPPORT_MATRIX.md` records what happens to a glTF extension carried across a
  Draco transform: extensions with no binary references are declared, the two
  that own references remap them, and an unregistered one refuses rather than
  being guessed at. `EXT_structural_metadata` / `EXT_mesh_features` says what is
  actually preserved — property-table buffer views kept alive across compaction,
  feature IDs riding on attributes the encoder returns unchanged — instead of
  "known slots participate in safe remapping".
- STL is named where the crate boundary is described: the module docs, the
  workspace-crate list, and the matrix row for the formats `draco-io` owns. It
  has been read and written there since `draco-io` 0.3.1.
- The C++ reference is described as a local checkout located through the
  environment, rather than by one machine's path.

### Fixed

- Feature-disabled builds no longer compile unused codec internals or encoder
  helpers, so supported minimal feature combinations pass with `-D warnings`.

## [1.0.3](https://github.com/Filyus/draco-rust/compare/draco-core-v1.0.2...draco-core-v1.0.3) - 2026-06-27

### Performance

- Reduced allocation and setup overhead in selected mesh codec hot paths.

## [1.0.2] - 2026-06-24

### Fixed

- Malformed legacy EdgeBreaker streams now validate symbol-count invariants
  before allocating mesh face storage, avoiding a fuzz-discovered OOM path.
- `PointCloudDecoder` now rejects mesh bitstream headers directly.

## [1.0.1] - 2026-06-24

### Fixed

- EdgeBreaker mesh encoding now reports a clear error when a pre-2.2 bitstream
  or forced predictive traversal is requested without `legacy_bitstream_encode`,
  instead of producing an invalid legacy-shaped stream.
- Legacy prediction-scheme encode requests now report a clear error when
  `legacy_bitstream_encode` is disabled.

## [1.0.0] - 2026-06-24

First stable release. The public API is now covered by SemVer (breaking changes
mean a new major version). The `.drc` bitstream it reads and writes is Google
Draco's stable format.

### Added

- Pure-Rust encoder and decoder for Draco `.drc` meshes and point clouds.
- Sequential, KD-tree, and EdgeBreaker connectivity paths; attribute
  quantization, prediction schemes, and normal octahedron transforms.
- Metadata and legacy-bitstream compatibility paths for older Draco streams.
- Feature flags to build decoder-only, encoder-only, or point-cloud-only
  configurations for smaller binaries.
