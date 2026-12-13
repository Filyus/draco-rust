# Compatibility with upstream Draco

This port targets byte-exact parity with C++ Draco 1.5.9 as a fixed compatibility
baseline, and mostly reaches it. The same mesh and options give the same bytes,
and each implementation reads what the other writes.

The repository's [C++ parity job](.github/workflows/ci.yml#L620) checks out the
`google/draco` release `1.5.9` (commit `554628821c3448319d7d4ae48db170b8c63e1aaf`);
unless a row says otherwise, "C++" means that
release. Three differences from 1.5.7 were fixed by upstream PRs included in
1.5.9. Their historical behavior remains below, separated from current results.

The deliberate differences fall into two layers, kept apart below:

1. **[The codec, `draco-core`](#the-codec-draco-core)** — what a given `Mesh` or
   `PointCloud` encodes to, and what a stream decodes to. This is what parity
   means, and it comes first.
2. **[File readers, `draco-io` and `draco-gltf`](#file-readers-draco-io-and-draco-gltf)**
   — how a file becomes a `Mesh`. A difference here changes the mesh that
   reaches the encoder, not the codec.

For which algorithms exist at all, see
[`crates/draco-core/SUPPORT_MATRIX.md`](crates/draco-core/SUPPORT_MATRIX.md).

## Feature and API coverage

This is a feature-level comparison, not a promise that Rust method names or
signatures mirror C++. The C++ column refers to the 1.5.9 library and its
documented tools; the Rust column names the crate that owns the feature.

| Feature area | C++ Draco 1.5.9 | draco-rust | Compatibility notes |
|---|---|---|---|
| Raw `.drc` geometry | Meshes and point clouds; encode and decode | `draco-core`: `MeshEncoder`, `PointCloudEncoder`, `MeshDecoder`, `PointCloudDecoder` | Same feature family; exact method, version and byte-parity coverage is in the [support matrix](crates/draco-core/SUPPORT_MATRIX.md). The behavioral exceptions are listed below. |
| Point-cloud coding | Sequential and KD-tree | `draco-core`: sequential and KD-tree | The default paths match C++ bytes. Rust also has opt-in prediction search and point reordering; those produce valid streams C++ can decode, but not the bytes C++'s encoder would choose. |
| Triangle-mesh coding | Sequential and EdgeBreaker; experimental AOMedia PMC in the glTF transcoder | `draco-core`: sequential (raw and compressed via `compress_connectivity`), standard and valence EdgeBreaker (auto or explicit via `edgebreaker_method`) | Rust does not implement the separate experimental PMC path. Historical predictive traversal and legacy encode paths require explicit selection/features; exact encode targets are in the [support matrix](crates/draco-core/SUPPORT_MATRIX.md#legacy--compatibility). |
| Attributes, prediction and transforms | Integer, generic, quantization and normal coding; semantic attributes and prediction schemes | `draco-core` implements the same codec families and schemes | 64-bit values round-trip through generic raw-byte coding; they are not prediction-compressed. See the [attribute matrix](crates/draco-core/SUPPORT_MATRIX.md#attribute-encoders--semantics). |
| Skip an attribute transform while decoding | `Decoder::SetSkipAttributeTransform` | `MeshDecoder::set_skip_attribute_transform`, `PointCloudDecoder::set_skip_attribute_transform` | Same capability: retain transformed values and the transform parameters for caller-side processing. |
| Geometry and attribute metadata | Yes | `draco-core` | Binary and typed metadata, including nested sub-metadata (capped at 64 levels on decode; C++ allows 1000), round-trips with the same bitstream representation. |
| Keyframe animation bitstream | Library type and codec; no standard CLI or JavaScript workflow | `draco-core`: keyframe animation container, encoder and decoder | The Rust port covers this legacy bitstream path; it is separate from glTF node animation. |
| OBJ, PLY and STL | The upstream command-line tools import these for encoding and export them after decoding; 1.5.8 added big-endian binary PLY reading | `draco-io` reads and writes them as independent formats, including big-endian binary PLY | These adapters convert to/from geometry; they do not contain a Draco bitstream. Matching codec output does not imply identical file-reader behavior. |
| FBX | Not in the documented upstream CLI format set | `draco-io` reads and writes FBX 7.x scenes | Rust adds this format path; see [`crates/draco-io/FBX.md`](crates/draco-io/FBX.md) for its format-specific support and limits. |
| glTF / GLB and `KHR_draco_mesh_compression` | `draco_transcoder` adds Draco compression; `draco3dgltf` exposes codec routines but does not read or write glTF documents | `draco-gltf` owns containers, resources, accessors, scene documents and standard Draco compression | Overlapping purpose, different API boundary: Rust provides the document and container layer. C++ 1.5.8+ also has experimental PMC compression; Rust does not. Unknown binary references are rejected instead of guessed. |
| Newer glTF accessors and extensions | 1.5.8 added signed integer and normalized accessors, more `TEXCOORD_n` sets, and support for `KHR_materials_emissive_strength`, `KHR_materials_iridescence`, `KHR_materials_anisotropy`, `KHR_materials_diffuse_transmission`, `KHR_animation_pointer` and `KHR_interactivity` | `draco-gltf` supports signed/normalized accessor storage and preserves extension JSON; the web scene path interprets a selected set | Preservation is not semantic support for every extension. For example, `KHR_interactivity` survives document serialization but is not registered for Draco transforms, so current transforms refuse a document carrying it. |
| Browser / npm | `draco3d` and `draco3dgltf` expose JavaScript codec bindings; 1.5.9 fixed Emscripten `HEAP*` exports and `wasmBinary` support | `@draco-rust/*` packages expose codec, glTF and OBJ/PLY/STL/FBX modules | The packages use a different JavaScript/WASM API and are not drop-in replacements for Google's bindings. See [`web/README.md`](web/README.md#npm-packages) for package entries. |
| Rust-specific helpers | No direct counterpart documented in the C++ API | Shared position quantization grid and encoded-section size reports in `draco-core` | Convenience and diagnostics only; they do not change the Draco bitstream format. |

The upstream tool and package boundaries above are documented in the
[google/draco 1.5.9 README](https://github.com/google/draco/blob/1.5.9/README.md)
and the [`draco3dgltf` 1.5.9 package documentation](https://github.com/google/draco/blob/1.5.9/javascript/npm/draco3dgltf/README.md).
The table describes feature coverage, not identical accepted inputs or results
for every edge case; see the differences that follow.

## The codec, `draco-core`

| difference from C++ 1.5.9 | same bytes as C++? | C++ 1.5.9 decodes ours? | we decode C++ 1.5.9's? |
|---|---|---|---|
| [`uint32` > `i32::MAX`][uint32] | C++ refuses | yes | yes |
| [Integer details][minor] | yes | yes | old `uint32` parents differ |
| [Point-cloud options][options] | only when off | yes | yes |
| [`Mesh::finalize`][finalize] | yes; the mesh differs | yes | yes |
| [64-bit dedup][dedup] | n/a | yes | yes |
| [Metadata nesting depth][metadata-depth] | yes | yes | up to 64 levels (C++ allows 1000) |
| [Over-width `varUI32` counts][varui32-count] | encoding unchanged | yes for valid streams | yes for valid streams. C++ can wrap an overflowing count to 32 bits. Rust rejects it. |

[uint32]: #uint32-attribute-values-above-i32max
[wrap]: #prediction-corrections-that-overflow-int32-fixed-in-1-5-9
[minor]: #minor-differences-in-integer-attribute-handling
[options]: #point-cloud-encoder-options-not-in-upstream
[finalize]: #meshfinalize-drops-unused-points-and-values
[dedup]: #deduplication-of-64-bit-attribute-values
[metadata-depth]: #metadata-nesting-depth
[varui32-count]: #over-width-varui32-counts
[range]: #quantizing-a-range-wider-than-f32-fixed-in-1-5-9
[intnormals]: #unquantized-integer-normals-below-speed-4-fixed-in-1-5-9

"C++ refuses": C++ Draco 1.5.9 will not encode that input. "n/a": nothing
upstream builds reaches that code.

### Over-width `varUI32` counts

Mesh point and face counts, EdgeBreaker connectivity and event counts,
sequential and KD-tree attribute counts, Valence split and context-symbol
counts, rANS symbol-table counts, crease-flag counts, and texture-coordinate
orientation counts are decoded as `varUI32`. Rust rejects values above
`u32::MAX` and encodings longer than five bytes before applying limits or
sizing collections. This keeps count handling the same on 32-bit and 64-bit
targets. The same width checks apply to metadata counts and entry sizes,
attribute IDs, EdgeBreaker event deltas, sequential varint face indices,
signed 32-bit varint symbols and the rABS byte length. Padding within
five bytes is accepted. The rANS encoded-payload
length is a fixed-width `u64` before bitstream 2.0 and `varUI64` from 2.0
onward. Values outside the 64-bit range are rejected, and the
decoder checks whether a valid value fits the host `usize` before advancing
the input.

C++ Draco 1.5.9 decodes `varUI32` fields into `uint32_t`. Its varint reader permits
up to five bytes but does not check high bits in the fifth byte, so a malformed
value such as `2^32 + 1` wraps to `1`. That behavior is outside the declared
`varUI32` range. This crate rejects it intentionally. Valid bitstreams retain
the same decoded counts. See the [pinned C++ varint decoder](https://github.com/google/draco/blob/1.5.9/src/draco/core/varint_decoding.h).

### Versioned layout of octahedral transform data

The non-canonical octahedral transform (id 2) carries `max_quantized_value`
and `center_value` before bitstream 2.2. From bitstream 2.2 onward, it carries
only `max_quantized_value`. The canonicalized transform (id 3) carries both
values in every version. Google Draco 1.5.9 implements this split in its
[id 2 decoder](https://github.com/google/draco/blob/1.5.9/src/draco/compression/attributes/prediction_schemes/prediction_scheme_normal_octahedron_decoding_transform.h)
and [id 3 decoder](https://github.com/google/draco/blob/1.5.9/src/draco/compression/attributes/prediction_schemes/prediction_scheme_normal_octahedron_canonicalized_decoding_transform.h).
The center is derived from the maximum; reading the serialized value preserves
the transform-data layout. This crate's encoder writes the same versioned
layout, so id 2 carries a center only in the pre-2.2 streams
`legacy_bitstream_encode` emits.

The Draco 1.5.9 encoder does not select id 2; releases before 0.10.0 did, in
pre-2.2 streams that carry the center, and 0.10.0 onward select id 3. The
1.5.9 decoder still accepts id 2 when built with its default
backwards-compatibility support.
The fixtures in
[`testdata/octahedral_transform_2`](testdata/octahedral_transform_2/README.md)
are streams the 1.5.9 encoder wrote with id 3, rewritten to id 2 by a script
there: one with difference prediction on sequential connectivity, one with
geometric normal prediction on Edgebreaker.
`version_22_transform_2_normals_match_draco_1_5_9` holds every decoded normal
to what the unmodified 1.5.9 decoder produces. Focused transform tests pin the
read position and the encoded bytes of id 2 before and from 2.2, and of id 3.

### Behaviors fixed upstream in 1.5.9

These were real differences from 1.5.7 and remain useful compatibility history.
Each fix was merged before the 1.5.9 release; they are no longer differences
from the current baseline.

| Behavior | C++ Draco 1.5.7 | C++ Draco 1.5.9 | draco-rust |
|---|---|---|---|
| [Prediction corrections overflowing `int32`][wrap] | Could fail to decode its own stream | Uses exact-width reconstruction; PR [#1238](https://github.com/google/draco/pull/1238) | Exact-width reconstruction |
| [Quantization range wider than `f32`][range] | Could write a stream that decodes to NaN | Refuses the range; PR [#1234](https://github.com/google/draco/pull/1234) | Refuses the range |
| [Unquantized integer normals below speed 4][intnormals] | Could write a stream that decodes to different normals | Uses delta prediction; PR [#1239](https://github.com/google/draco/pull/1239) | Uses delta prediction |

### `uint32` attribute values above `i32::MAX`

#### Effect on streams

This encoder accepts `uint32` attribute values above `i32::MAX`. C++ Draco
refuses the same mesh with `Failed to encode point attributes.` and writes
nothing.

Both decoders read the resulting `.drc` correctly, so no interoperability is
lost. Only this encoder can write such a file, though, so a pipeline that
relies on it cannot switch to the C++ encoder.

#### How each implementation handles it

Upstream copies every value into a portable `int32` attribute with
`ConvertValue<int32_t>`. For a `uint32` source, `ConvertComponentValue` rejects
anything above `INT32_MAX` (`attributes/geometry_attribute.h`), and
`PrepareValues` turns that into a failed encode.

This port keeps the bits instead. `read_value_as_i32`
([`sequential_integer_attribute_encoder.rs`](crates/draco-core/src/sequential_integer_attribute_encoder.rs))
reinterprets the `uint32` as an `i32`, so the portable attribute holds a negative
number. On decode, `write_value_from_i32`
([`sequential_integer_attribute_decoder.rs`](crates/draco-core/src/sequential_integer_attribute_decoder.rs))
writes it back under the declared type, bits unchanged.

Upstream's decoder gets the same value, because its `StoreTypedValues`
(`compression/attributes/sequential_integer_attribute_decoder.cc`) is a plain
`static_cast<AttributeTypeT>` of the portable `int32`, with no range check.

`Int64`, `Uint64` and `Float64` never reach this path: `select_sequential_encoder`
([`sequential_attribute_encoder.rs`](crates/draco-core/src/sequential_attribute_encoder.rs))
sends them to the generic encoder, which stores raw bytes.

#### Predicting from a `uint32` attribute

A prediction scheme reads its parent attribute as a number, and the encoder and
decoder must read it the same way. Twice they did not:

- The encoder read the portable `int32` and got `-256`; the decoder read the
  same bytes as the declared `uint32` and got `4294967040`. The two predictions,
  `2^32` apart, overflowed the texture-coordinate scheme's guard, and the decoder
  refused a stream this encoder had just written. The `encode_drc` fuzz oracle
  found it.
- A `Uint64` position was read in its declared type. It never reaches the
  encoder path above, but it does reach a predictor, where values at the ends of
  the `i64` range overflowed the arithmetic that follows.

Both are fixed in one place. A prediction scheme now holds a `PredictionParent`
([`portable_attribute.rs`](crates/draco-core/src/portable_attribute.rs)) instead
of a `PointAttribute`. It exposes only the point-to-entry lookup and a single
read: that read widens a `Uint32` as the portable `int32`, and building the
parent refuses a float or 64-bit attribute, where upstream's decoder refuses it
too.

#### Size cost

Measured with
[`examples/wide_uint32_ratio.rs`](crates/draco-core/examples/wide_uint32_ratio.rs)
on a 16×16 grid, against a control with the same geometry and values below the
boundary. Sizes are deterministic, so one run per case is enough.

| prediction scheme | control (low values) | all values wide | values straddling the boundary |
| --- | --- | --- | --- |
| portable texture coordinates (5) | 1259 B | 1260 B (+0.1%) | 1652 B (+31.2%) |
| default | 424 B | 425 B (+0.2%) | 792 B (+86.8%) |

Values that all sit above `i32::MAX` cost nothing extra: prediction codes
differences, and a uniform offset does not change them. The cost comes from data
that crosses the boundary, where neighbouring values are `2^32` apart as
integers. That is a property of the data, but a producer packing unrelated
ranges into one `uint32` attribute pays for it.

#### Tests

| test | where | what it would catch |
| --- | --- | --- |
| `a_uint32_attribute_keeps_values_above_i32_max_through_a_round_trip` | [`draco-core/tests/attribute_integration_test.rs`](crates/draco-core/tests/attribute_integration_test.rs) | The encode starting to refuse these values, and the two halves disagreeing on a parent that straddles the boundary. |
| `a_texcoord_predicts_from_a_uint32_position_as_the_encoder_read_it` | [`draco-core/tests/encoder_hardening_test.rs`](crates/draco-core/tests/encoder_hardening_test.rs) | The original fuzz reproducer, replayed from `fuzz/seeds/encode_drc/texcoord_predicts_from_a_uint32_position.bin`. |
| `test_read_component_as_i64_reads_a_uint32_position_as_the_portable_int32` | [`draco-core/src/portable_attribute.rs`](crates/draco-core/src/portable_attribute.rs) | The parent reader's `Uint32` arm alone, without going through a full encode. |
| `cpp_decodes_a_uint32_attribute_above_i32_max_the_same_way` | [`draco-cpp-test-bridge/tests/parity_wide_uint32_attributes.rs`](crates/draco-cpp-test-bridge/tests/parity_wide_uint32_attributes.rs) | Upstream C++ Draco disagreeing with this decoder on the decoded bytes. |

All four run on CI. The first three need nothing outside this repository. The
fourth links the C++ library through `draco-cpp-test-bridge`, so it runs in the
`draco C++ parity` job, which builds Draco at the 1.5.9 tag and compares against
it both by spawning its command-line tools and by linking its library.

That job sets `DRACO_REQUIRE_CPP_TOOLS` and `DRACO_REQUIRE_CPP_BRIDGE`. Keep this
in mind before trusting any parity result: every comparison stands down
silently when it cannot find a C++ Draco. The tool-spawning tests return early,
and the bridge's build script compiles its tests out, and both report success.
The two variables turn that into a failure, so the job cannot pass without
having compared.

For local parity, build `google/draco` at the same commit. Set
`DRACO_CPP_SOURCE_DIR` to that checkout and `DRACO_CPP_BUILD_DIR` to its build
directory. Set `DRACO_REQUIRE_CPP_BRIDGE=1` and run
`cargo test --manifest-path crates/Cargo.toml -p draco-cpp-test-bridge --release --test decode_fingerprint`.
The fingerprint suite compares both v2.2 transform-2 fixtures against the C++
decoder.
It also compares the historical cube and sphere streams in
[`testdata/reference_cpp`](testdata/reference_cpp/README.md). For the Rust-only
checks, decoding the existing inputs with 1.5.9 reproduced all four saved
normal outputs and the face and vertex hashes for all five non-manifold
EdgeBreaker fixtures originally checked against 1.5.7.

**The randomized sweep runs on CI only over the region it asserts.** The sweep
in `draco-cpp-test-bridge/tests/parity_random_meshes.rs` also explores 30-bit
quantization, where prediction residuals leave `int32` and both encoders
overflow; there it measures rather than asserts. In that region upstream built
with gcc asks for memory without bound on one case, reaching 11.5 GB before
`std::bad_alloc` ends the process. An MSVC build of the same sources survives
it, so the compiler decides this, not the version: released 1.5.9 has the same
entropy source and both compiler builds do it.

`SWEEP_ASSERTED_ONLY` limits the sweep to the asserted region, and the parity
job sets it. Nothing asserted is lost: 349 comparisons across grid, soup and
degenerate meshes, in 37 seconds. Exploring the 30-bit region stays a local run.

One case past that sample runs on its own, because it holds parity in place by
reproducing an upstream defect. Upstream estimates an rANS table's size from
`max_symbol + 1` as an `int32_t`, so once a residual's symbol passes
`i32::MAX` the estimate turns negative and the constrained multi-parallelogram
search keeps the configuration it scored that way. The choice is written to the
stream, so an estimate computed correctly writes different bytes: 4546 against
C++ Draco's 4524 on case #3506 of the sweep. The estimate is a cost heuristic,
never a value a decoder reads, so `ShannonEntropyTracker` computes it in
upstream's widths, and
`the_case_where_upstreams_table_estimate_goes_negative_matches` in the same
file holds the bytes to C++ Draco's.

#### Alternative: refuse these values, as upstream does

This has been built and measured once. The steps and the cost:

1. In
   [`sequential_integer_attribute_encoder.rs`](crates/draco-core/src/sequential_integer_attribute_encoder.rs),
   give `read_value_as_i32` a fallible sibling returning `None` for a `Uint32`
   above `i32::MAX`. Every other arm widens totally and cannot start failing.
2. Route both call sites through it and turn `None` into an encode error:
   `encode_values` in that file, and `integral_portable_attribute` in
   [`mesh_encoder.rs`](crates/draco-core/src/mesh_encoder.rs). Both already
   return a `Result`.
3. Change the `Uint32` arm of `read_component_as_i64` in
   [`portable_attribute.rs`](crates/draco-core/src/portable_attribute.rs) to read
   unsigned. It is one arm in one file.
4. Delete the four tests above, or rewrite the first two to assert the refusal.

What it costs:

- `a_color_attribute_without_a_position_attribute_round_trips_at_speed_zero`
  ([`encoder_hardening_test.rs`](crates/draco-core/tests/encoder_hardening_test.rs))
  **fails**. Its fixture pins a per-attribute connectivity bug and happens to
  carry a `uint32` value above `i32::MAX`, so the encode it tests would stop
  happening. It needs a replacement fixture with the same connectivity and
  in-range values first.
- Fuzz coverage narrows. `encode_drc`'s `build_attribute` fills attribute bytes
  straight from the fuzz payload, so about half of all `Uint32` entries carry a
  component at or above `2^31`. Those inputs would stop at the encode call
  instead of exercising the integer encode path.
- Files this port has already written can no longer be re-encoded by it. They
  still decode.

The refusal buys no interoperability, since C++ Draco already reads what this
encoder writes. It only narrows the accepted input to upstream's.

### Prediction corrections that overflow `int32` (fixed in 1.5.9)

#### Effect on streams

Two behaviours around prediction corrections differed from C++ Draco 1.5.7.
This port reconstructs exactly what the encoder coded, and C++ Draco 1.5.9 now
does as well:

- When a prediction plus its correction overflows `int32`, this decoder
  recovers the coded value. C++ Draco 1.5.7 did that addition in `uint32` to avoid
  signed overflow, and where the `uint32` sum wraps, its single wrap step cannot
  undo it: the value lands a whole span away, and every later prediction reads
  the wrong number. Upstream then either decodes different geometry or, when the
  drifted values trip its own overflow guards, refuses a stream it wrote itself.
- The portable tex-coord predictor wraps wherever C++ Draco 1.5.7 wraps and
  refuses only where it refuses (the three guards in its `ComputePredictedValue`).
  An earlier version of this port checked every step on decode, and refused
  streams whose scaled arithmetic left `i64` — streams C++ Draco decodes —
  while its encoder wrapped, so the two halves of this codec could not read each
  other's output. They now share one predictor with upstream's rules.

Only decoding differed in C++ Draco 1.5.7, and its behaviour here is measured.
Built through C++ Draco 1.5.7's `ExpertEncoder` with the same six points and
forty-five faces, the same `uint16` position and `int32` tex coords, and
EdgeBreaker at speeds 0/4 with the same two prediction schemes, the reproducer
mesh encodes to 911 bytes, **byte-identical to what this encoder writes**. C++
Draco then fails to decode its own stream with "Failed to decode point
attributes", because its overflow guards fire on the wrong reconstruction. So
no encoder choice helps: upstream cannot round-trip this mesh, and only this
decoder reads the stream both encoders produce.

Files that decode identically in both implementations still do. Every
correction that stays inside the wrap range reconstructs exactly as before; the
results differ only where C++'s own arithmetic wraps.

C++ Draco 1.5.9 decodes these streams too: PR
[#1238](https://github.com/google/draco/pull/1238) moved the reconstruction
addition to `int64_t`. Its test
`TestTexCoordPredictionThatWrapsRoundTrips` round-trips the same 911-byte
stream. The change touched only the decoder, so its encoder still writes the
bytes this encoder writes.

#### How each implementation handles it

The encoder wraps each correction into `min_correction..=max_correction`, half
the value span, exactly as upstream does. When the `int32` sum of prediction
and correction would overflow, the decoder adds them in `i64` instead
(`checked_add` with an `i64` fallback in `compute_original_value`,
[`prediction_scheme_wrap.rs`](crates/draco-core/src/prediction_scheme_wrap.rs)).
The exact sum is at most half a span outside `[min, max]`, so the single wrap
step provably lands on the original value for every correction the encoder can
produce. C++ Draco 1.5.7's `ComputeOriginalValue`
(`prediction_scheme_wrap_decoding_transform.h`) does the addition in `uint32`,
where the wrap loses information that the `i64` sum keeps; 1.5.9 uses the
`int64_t` addition from PR #1238.

Both tex-coord schemes run one predictor
(`MeshPredictionSchemeTexCoordsPortablePredictor`,
[`prediction_scheme_tex_coords_portable.rs`](crates/draco-core/src/prediction_scheme_tex_coords_portable.rs)),
with an `is_encoder` flag that selects only the orientation handling, as
upstream's shared predictor header does. Past the three guards its arithmetic
wraps in two's complement, which gives the same bits as upstream's mix of
signed and unsigned 64-bit C++ math.

#### Tests

| test | where | what it would catch |
| --- | --- | --- |
| `a_texcoord_prediction_that_wraps_round_trips_through_the_shared_predictor` | [`draco-core/tests/encoder_hardening_test.rs`](crates/draco-core/tests/encoder_hardening_test.rs) | The round trip of `fuzz/seeds/encode_drc/texcoord_portable_encoder_wraps_where_decoder_refuses.bin`, the input that needs both fixes: a prediction past the guards would refuse at encode, and a wrong reconstruction would refuse at decode. |
| `encoder_and_decoder_produce_the_same_prediction_when_the_arithmetic_wraps` | [`draco-core/src/prediction_scheme_tex_coords_portable.rs`](crates/draco-core/src/prediction_scheme_tex_coords_portable.rs) | The two sides disagreeing about a prediction whose intermediate arithmetic wraps. |

### Minor differences in integer attribute handling

- **A pre-2.0 `uint32` parent is read signed.** Below bitstream 2.0 upstream
  binds the attribute itself and reads it in its declared type, so it reads a
  `DT_UINT32` parent unsigned. This port reads it as the portable `int32` at
  every version, because one read serves both bindings.
- **The decode-side portable attribute is declared `Uint32`.** Upstream declares
  `DT_INT32` for quantized and normal attributes
  ([`sequential_quantization_attribute_decoder.rs`](crates/draco-core/src/sequential_quantization_attribute_decoder.rs)).
  Harmless today: quantization is capped at 30 bits, so the signed and unsigned
  readings coincide.
- **Narrower integer positions are narrowed again on the way out.** `Uint8`,
  `Int16` and the rest pass through `write_value_from_i32` into the destination
  attribute. Streams this encoder writes cannot hit it, since their portable
  values came from that same attribute and therefore fit; a hand-built or
  corrupted stream can.

All three come from the same place. Upstream gives every integer-decoded
attribute an `int32` portable copy and lets predictors read nothing else, failing
outright when the copy is missing; this port grew the portable copy along the
dequantization path only. `PredictionParent` now enforces that rule here too,
which is why this list is three items and not a work plan.

### Point-cloud encoder options not in upstream

`EncoderOptions::set_prediction_search`, `set_spatial_point_order` and
`set_point_order_search` exist only in this port. All are off by default, and
with them off a point cloud encodes to the same bytes as in C++ Draco.

When turned on, each option makes files smaller than upstream's for the same
input. The bytes differ, but every decoder, C++ Draco's included, reads the
file:

| option | what the encoder does differently | why upstream's decoder reads it |
| --- | --- | --- |
| `set_prediction_search` | May code an attribute with no prediction (`PREDICTION_NONE`) where upstream always uses `Difference`. | Upstream's decoder has read `PREDICTION_NONE` since bitstream 1.1; its encoder just never picks it for a point cloud. |
| `set_spatial_point_order` | Writes the points in a spatial order over their positions instead of input order; a Hilbert curve today, open to change. | The format is unchanged; only the point order differs. |
| `set_point_order_search` | Writes the points in whichever order the search finds smallest: the input order, the curve, or the curve repaired where the other attributes disagree with the positions. | The format is unchanged; only the point order differs. |

Both order options also change the order of the decoded points. That matters
only to data outside the file that refers to points by index.

#### Tests

`parity_point_cloud_options.rs` in `draco-cpp-test-bridge` decodes streams
written with each option using upstream's decoder and compares every value of
every attribute, or for a reordered stream the set of positions; that every
attribute of a point moves with it is checked on this crate's own decoder.
Each case first checks that the option changed the bytes, so an option that
silently did nothing would fail rather than pass.

### `Mesh::finalize` drops unused points and values

`Mesh::finalize` does what upstream's `TriangleSoupMeshBuilder::Finalize`
does — merges bit-identical attribute values, then the points those values made
identical — and one step more: it drops points no face names and values no
point names. Upstream has that last step as `PointAttribute::RemoveUnusedValues`,
but compiles it only into its transcoder.

The encoder is unaffected: the same `Mesh` encodes to the same bytes. What
differs is the mesh `finalize` hands it, and that matters for precision, because
the quantization range covers every value an attribute holds, not only those the
faces reach. One stray value far from the mesh therefore widens the range. On
a unit triangle with a fourth vertex at `1000, 1000, 1000`, quantized to 16
bits, the encoded size does not change, and a coordinate that should decode as
`1.0` decodes as `1.007095`.

Dropping the value loses nothing: upstream's encoder writes only the geometry
the faces reach, so it never arrives at any decoder either way.

A *duplicated* vertex, as opposed to an unused one, encodes to the same bytes on
both sides. That rule is ported unchanged, and the merge is what lets
triangles that share a position share an edge.

### Deduplication of 64-bit attribute values

`Mesh::finalize` merges bit-identical values within each attribute, as
upstream's `TriangleSoupMeshBuilder::Finalize` does. Upstream's `DeduplicateValues` handles types up to 32
bits and fails on `DT_FLOAT64`, `DT_INT64` and `DT_UINT64`; this port merges
those as well.

No stream changes: nothing upstream builds hands its `Finalize` a 64-bit
attribute, and for every type it handles the result is the same. The
difference lets a caller finalize a mesh carrying a 64-bit attribute, which
used to fail here as it does upstream.

### Metadata nesting depth

`Metadata::decode` caps nested sub-metadata at 64 levels
(`MAX_METADATA_NESTING_DEPTH` in
[`metadata.rs`](crates/draco-core/src/metadata.rs)), where C++ Draco 1.5.9
allows 1000 (`kMaxSubmetadataLevel`). Metadata decoding recurses once per
nesting level under stream control, so 64 bounds stack usage on constrained
thread stacks (such as 512 KiB–1 MiB worker stacks or WebAssembly) against
hostile inputs. Streams within 64 levels decode identically.

### Quantizing a range wider than `f32` (fixed in 1.5.9)

Quantization scales by `max - min` of each component. NaN and infinite values
are refused on both sides. When every value is finite but the difference still
overflows `f32`, because the values sit near both ends of the range (about
±1.7·10³⁸), C++ Draco 1.5.7 encoded anyway and wrote a stream whose values
decode to NaN. This encoder returns an invalid-parameter error instead, before
writing anything.

The pinned baseline matches this refusal: C++ Draco 1.5.9 rejects the range too,
through PR [#1234](https://github.com/google/draco/pull/1234); its test
`TestQuantizationRangeWiderThanFloatIsRefused` covers it.
This is a historical difference from 1.5.7, not a current stream difference.

#### Tests

| test | file | what it pins |
|---|---|---|
| `a_range_wider_than_f32_is_refused` | [`draco-core/src/attribute_quantization_transform.rs`](crates/draco-core/src/attribute_quantization_transform.rs) | The encode going back to writing a NaN stream. |

### Unquantized integer normals below speed 4 (fixed in 1.5.9)

A normal attribute whose values are already integers, and that is given no
quantization, keeps the wrap transform. Below speed 4 both encoders select
geometric-normal prediction for it, which predicts in octahedral coordinates
that the wrap transform does not have.

C++ Draco 1.5.7 builds the scheme over the wrap transform anyway. Its encoder
factory, unlike its decoder factory, has no case per transform, and the scheme
then asks the wrap transform for its quantization bits, a stub that returns -1
behind `DRACO_DCHECK(false)`. A debug build asserts. A release build predicts
from an uninitialized octahedron toolbox and writes a stream that decodes to
other normals, with every step reporting success.

This encoder codes a delta instead, the fallback upstream's factory takes for
any mesh scheme it cannot build
([`sequential_integer_attribute_encoder.rs`](crates/draco-core/src/sequential_integer_attribute_encoder.rs)).
The 1.5.9 release does the same, through PR
[#1239](https://github.com/google/draco/pull/1239). For the mesh of its test
`TestIntegerNormalsAtSpeedZeroRoundTrip` the two encoders write the same 216
bytes. Every decoder reads the delta stream. Normals
that are quantized, which is how any normal from a float source arrives, are not
affected and encode as before.

#### Tests

| test | file | what it pins |
|---|---|---|
| Integer normals below speed four | [`draco-core/tests/encoder_hardening_test.rs`](crates/draco-core/tests/encoder_hardening_test.rs) | The bytes captured from C++ Draco 1.5.9 for that mesh ([upstream fixture](testdata/cpp_draco_1_5_9_integer_normals_speed_0.drc)), and that they decode to the input's normals. |

## File readers, `draco-io` and `draco-gltf`

Where these readers and upstream's turn the same file into different meshes:

| difference | readers here | upstream's readers | effect on the stream |
|---|---|---|---|
| [Unused vertices][readers-unused] | dropped | kept | same geometry, more precision here |
| PLY texture coordinates | read | not read | carries UVs upstream's lacks |
| Other PLY vertex properties | carried on request | dropped | only with `with_generic_attributes` |

[readers-unused]: #unused-vertices

Upstream's PLY reader takes positions, normals and colours and nothing else. A
`u`/`v` or `s`/`t` pair is read here as texture coordinates only when both
halves are `float`; anything else is an ordinary property.

### Unused vertices

Every reader here that builds a mesh from scratch ends with
[`Mesh::finalize`](#meshfinalize-drops-unused-points-and-values), so a file
whose vertex list has entries no face uses encodes to different bytes than
through upstream's readers, which keep them. Both decode the same triangles and
points; this side keeps more precision. The step behaves the same in the OBJ,
PLY and glTF readers, which before it disagreed with each other as well as with
upstream.

How often this matters depends on where the file came from. Eight delivered
glTF assets — 1,046 primitives and 8,753,680 vertices — had no unused vertex and
no duplicate. That describes those eight, not glTF: the Khronos `Fox` sample in
this repository ships one vertex per corner, 1,294 of its 1,728 duplicating
another exactly, and merging them leaves 434 points. The eight shared an
exporter that welds vertices; a hand-authored file need not.

Raw geometry is the opposite. The Stanford Bunny PLY in this repository has
35,947 vertices, 1,113 of which no face uses, and until they were dropped they
set its quantization range. Scans commonly carry such vertices, so in the
formats where this applies it is not a corner case.
