# Performance

What this port currently measures against C++ Draco, and the harnesses that
produce those numbers. Use `--release` for timing runs; add `-- --nocapture` to
see the printed comparison output. Correctness and parity tests live in
[`TESTING.md`](TESTING.md).

Two companion documents carry what this one deliberately does not. The
reusable optimization patterns -- what to reach for and what measured to
nothing -- are in [`TRICKS.md`](TRICKS.md). The round-by-round record of how
each number was arrived at, including everything that was tried and did not
work, is in [`PERFORMANCE-LOG.md`](PERFORMANCE-LOG.md); consult it before
re-running an experiment, and append to it rather than to this file.

## Pin the reference build

**Not every C++ Draco checkout on a machine is stock Draco, and an unpinned
comparison silently picks one.** The bridge links whichever build the last
`cargo` invocation resolved, so this is the first thing to get right and the
easiest to get wrong.

One checkout here carries a local debug patch: `std::getenv("DRACO_VERBOSE")`
inside `mesh_edgebreaker_decoder_impl.cc`'s per-face loop and inside
`mesh_attribute_indices_encoding_observer.h`. The second file is not a decoder
file -- it is the traversal observer the *encoder's* `MeshTraversalSequencer`
drives once per vertex -- so the patch sits on both paths, which earlier
readings of this warning missed. `getenv` scans the environment block, so that
side's time scales with the environment: padding it with a dummy variable takes
the C++ decode from `1,690` to `12,355 us/1k faces` while the Rust side stays
at `51.6` to `52.7`.

Measured directly -- one Rust binary, one payload, one timed region, the linked
C++ library the only variable -- the Bunny at speed 5 encodes in `60,950 us`
against the patched checkout and `12,621 us` against pristine 1.5.7, a factor
of `4.8`. Both builds carry identical Release flags (`/MD /O2 /Ob2 /DNDEBUG`)
and libraries within `3%` of each other in size, so nothing about the build
configuration reveals which one is linked.

So: set `DRACO_CPP_BUILD_DIR`/`DRACO_CPP_SOURCE_DIR` explicitly for every
comparison, and say in the write-up which build a figure is against. The older
Draco bridge figures below are historical measurements against the locally
patched build described above. On 2026-11-24, the full suite was re-run against
stock Draco 1.5.7 and 1.5.9 at the same Rust commit. The fixed 1.5.9 baseline is
shown in the Speed Snapshot; both reports and the side-by-side comparison are
in [`PERFORMANCE-LOG.md`](PERFORMANCE-LOG.md#draco-157-vs-159-on-the-same-rust-commit).

## Re-Taking Every Figure

File: `tools/perf-suite`, its own workspace

Every comparison this document quotes, in one run: the seeded sweep (three
runs, their median), `model_matrix` at speeds 4 and 10, the large sequential
meshes, the point clouds, the
real models, the grid encode and decode, the encode/decode matrix, KTX2
transcoding and Zstd.
Before a release that claims a speed change, and whenever a table here is
re-taken, take it from this rather than from one harness by hand.

```sh
DRACO_CPP_BUILD_DIR=... DRACO_CPP_SOURCE_DIR=... ZSTD_SOURCE_DIR=... \
  cargo run --release --manifest-path tools/perf-suite/Cargo.toml
```

It refuses to start when the reference is unpinned, a Debug build, or carries
the `DRACO_VERBOSE` patch (looked for in the linked library and in the
headers the bridge compiles), and when the tree has uncommitted changes unless
`--allow-dirty` is passed. It records the dirty change count in that case. It
builds every harness before timing any, with `DRACO_REQUIRE_CPP_BRIDGE=1`, so a
missing bridge fails the build instead of skipping the comparisons. The
harnesses then run one at a time, pinned to one logical CPU -- 0 unless
`--cpu` names another, or none with `--no-pin`, which the report then says.
Every harness is single-threaded; unpinned on this laptop, a step has slowed
about 1.5 times a few seconds in, both sides together, on a quiet machine, so
the cell ratios held while the absolute figures and the summaries built from
them did not. Pinned to one CPU the core holds its top clock throughout. Each appends its rows to the
file `PERF_JSONL` names, and a step that writes no rows counts as failed,
whatever its exit status.

Everything lands in `.scratch/perf-suite/<date>-<commit>/`: each step's output
and rows, the machine and the reference, and `report.md` with this document's
tables and a list of every cell whose two sides wrote different output.
`--dry-run` checks the preconditions and prints the plan, `--only` runs a
subset, and `--report <dir>` rewrites a report from an earlier run's rows.
Without `ZSTD_SOURCE_DIR` the Zstd step is skipped and the report says so.

## Speed Snapshot

Seeded synthetic sweep, position-only, 12 meshes over 4 families: `us` per
1,000 faces, the median over the meshes of a run, then the median over three
runs. Measured 2026-12-17 at `c5559b12` with `tools/perf-suite`, every step
pinned to one core, against stock C++ Draco 1.5.9:

| Speed | Encode C++ / Rust | Encode | Decode C++ / Rust | Decode |
| ---: | ---: | ---: | ---: | ---: |
| 0 | `416.9` / `230.0` | `1.81x` | `65.7` / `48.5` | `1.35x` |
| 1 | `419.5` / `221.2` | `1.90x` | `61.3` / `44.7` | `1.37x` |
| 2 | `169.5` / `75.4` | `2.25x` | `52.1` / `31.0` | `1.68x` |
| 3 | `167.3` / `74.3` | `2.25x` | `45.3` / `29.9` | `1.51x` |
| 4 | `161.8` / `69.3` | `2.33x` | `45.5` / `30.3` | `1.50x` |
| 5 | `143.5` / `58.6` | `2.45x` | `37.0` / `24.9` | `1.49x` |
| 6 | `147.8` / `58.9` | `2.51x` | `36.8` / `24.8` | `1.48x` |
| 7 | `151.0` / `57.0` | `2.65x` | `36.4` / `24.6` | `1.48x` |
| 8 | `135.0` / `52.4` | `2.58x` | `32.5` / `20.5` | `1.59x` |
| 9 | `138.5` / `51.8` | `2.67x` | `32.2` / `20.2` | `1.59x` |
| 10 | `38.0` / `10.9` | `3.50x` | `14.0` / `7.0` | `2.00x` |

On this baseline, the port is ahead at every speed: `1.81x`-`3.50x` on encode
and `1.35x`-`2.00x` on decode, with the widest margins at speed 10. The
per-family ranges are `1.66x`-`22.97x` on encode and `1.34x`-`2.01x` on decode;
the report breaks these out by family. All 88 family/operation/speed cells
favor Rust against 1.5.9. Every table below that compares against C++ carries
its measurement date and commit.

Point clouds, from [`point_cloud_matrix`](#point-clouds-both-operations-one-process):
eight generated clouds, 14-bit positions, `us` per 1,000 points, the median
over the clouds. Measured 2026-12-17 after 64-bit leaf encoding/decoding on top
of `b8659c56`, pinned, against stock C++ Draco 1.5.9:

| Coder | Encode C++ / Rust | Encode | Decode C++ / Rust | Decode |
| --- | ---: | ---: | ---: | ---: |
| sequential, speed 5 | `122.1` / `38.4` | `3.18x` | `54.6` / `17.5` | `3.12x` |
| kd-tree, speed 0 | `194.1` / `68.6` | `2.83x` | `59.4` / `24.0` | `2.48x` |
| kd-tree, speed 5 | `157.2` / `61.2` | `2.57x` | `66.1` / `24.7` | `2.68x` |
| kd-tree, speed 8 | `154.3` / `61.4` | `2.51x` | `60.3` / `25.4` | `2.37x` |

Every one of the 32 cells favors Rust and wrote the same bytes on both sides:
`2.32x`-`3.24x` on kd-tree encode, `1.93x`-`3.26x` on kd-tree decode.

## Benchmarks

Every harness in the workspace that produces a performance number, what it is
for, how to run it, and its most recent reading. Point the C++ side at a
reference build with `DRACO_CPP_BUILD_DIR`/`DRACO_CPP_SOURCE_DIR` and pin it
explicitly -- see [Pin the reference build](#pin-the-reference-build) for what
an unpinned one costs.

Results carry the date and commit they were taken at. A table without one
predates this convention and should be re-taken before it is quoted.

### Encode Matrix, One Process

File: `crates/draco-cpp-test-bridge/examples/encode_matrix.rs`

Package: `draco-cpp-test-bridge`

Purpose: every payload against every speed, both sides interleaved in one
process, reported as medians with their spread and with the two output sizes
compared per cell. The harness to reach for when a table is wanted rather than
a single number -- it costs one build and one run instead of a process per
cell, and the spread column says which cells resolved anything.

```sh
ITERS=80 cargo run --release --manifest-path crates/Cargo.toml   -p draco-cpp-test-bridge --example encode_matrix -- 5 0,3,5,8,10 <mesh.obj>...
```

### Named Models, Both Operations, One Process

File: `crates/draco-cpp-test-bridge/examples/model_matrix.rs`

Package: `draco-cpp-test-bridge`

Purpose: compress and decompress named models on both sides in one process,
for a comparison meant to be quoted rather than acted on. The sibling matrices
sweep speeds over generated payloads; this one answers "how do the two compare
on this actual model, at these settings", and prints the two output sizes so a
cell that is not comparing like with like says so.

The timed regions are matched to the C++ shim on purpose, because that is where
a cross-implementation comparison usually goes wrong. `EncodeMeshToBuffer` and
`DecodeMeshFromBuffer` alone are inside the clock; the encoder, the buffer and
the `Mesh` clone that `set_mesh` needs are outside it, because C++ hands its
encoder a `const Mesh&` and never copies -- timing that copy would charge one
side for work the other does not do.

Quantization targets the *position* attribute by name. Attribute 0 is not
always position -- in `car.drc` it is the normal -- and quantizing the wrong one
is a difference between the two sides rather than a setting. The output sizes
are what catch it: they came out 42,688 against 41,718 until this was fixed,
and byte-identical after.

```sh
DRACO_CPP_BUILD_DIR=... DRACO_CPP_SOURCE_DIR=.../src cargo run --release   --manifest-path crates/Cargo.toml -p draco-cpp-test-bridge --example model_matrix   -- 9 20 4 10 bunny=testdata/bunny_cpp_standard.drc lamp=testdata/lamp_cpp_std.drc   car=testdata/car.drc
```

A model that exists only as a `.drc` reaches the sibling matrices, which take
`.obj`, through `examples/drc_to_obj.rs`.

Ryzen AI 7 350, one thread, C++ Draco 1.5.9 release, 10-bit positions,
medians of nine rounds of twenty, at speed 4 (EdgeBreaker) and speed 10
(sequential). Every cell wrote byte-identical output on both sides.

Measured 2026-12-17 at `c5559b12`, pinned to one core, speed 4:

| model | faces | C++ encode | Rust encode |  | C++ decode | Rust decode |  |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| bunny | 69,451 | `19,721.2 [19,299.4..20,473.8]` | `9,447.4 [9,230.5..10,371.4]` | `2.09x` | `6,493.0 [6,381.9..6,586.3]` | `4,255.9 [4,210.0..4,385.7]` | `1.52x` |
| lamp | 12,082 | `2,951.8 [2,884.9..3,067.5]` | `1,576.9 [1,553.8..1,605.7]` | `1.89x` | `1,370.2 [1,353.1..1,507.2]` | `966.0 [901.0..990.0]` | `1.43x` |
| car | 1,744 | `697.4 [676.8..721.3]` | `330.8 [301.5..364.7]` | `2.11x` | `289.3 [268.0..315.5]` | `150.8 [140.3..162.1]` | `1.91x` |

Speed 10:

| model | faces | C++ encode | Rust encode |  | C++ decode | Rust decode |  |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| bunny | 69,451 | `4,020.7 [3,959.0..4,055.2]` | `1,349.5 [1,319.8..1,470.5]` | `2.98x` | `1,446.5 [1,416.5..1,635.4]` | `432.2 [406.3..485.7]` | `3.45x` |
| lamp | 12,082 | `561.4 [551.7..597.6]` | `185.7 [177.7..205.5]` | `3.05x` | `249.6 [246.0..253.2]` | `99.5 [98.9..100.6]` | `2.51x` |
| car | 1,744 | `151.6 [150.2..155.9]` | `50.6 [50.0..52.5]` | `3.02x` | `67.8 [66.9..69.3]` | `29.8 [29.6..30.4]` | `2.25x` |

Microseconds. The ratios are stable across runs to within about 0.02x; the
absolute figures are not, and are comparable only inside their own run, which
is why ratios are quoted from a run rather than carried between them.

The run of 2026-10-04 at `99969d2d` timed the draco-core 2.2.1 release beside
that tree, the two binaries alternated (2.2.1, this, this, 2.2.1) with the C++ side as the control
that should not move. At speed 4 the Rust encode is 3-5% faster than 2.2.1's
and the decode 0-4%: the point-cloud rounds since reached the attribute coding
a mesh shares -- the rANS write and read, the symbol plan, the tagged packing,
the wrap transform's loop -- and not the connectivity, which is most of an
EdgeBreaker mesh's time. At speed 10, where attribute coding is most of the
work, the encode is 15-26% faster and the decode 7-17%.

Gains that small on the clock can be a code-layout artifact, so the same three
meshes were counted under callgrind (`encode_drc`/`decode_drc`, one iteration
minus none, both trees built in WSL). At speed 4 the encode does 1.5-2.2% fewer
instructions than 2.2.1's and the decode 1.7-3.2%; at speed 10 the encode does
8-14% fewer, the control that had to move. On the 69K-face mesh the whole
speed-4 difference is in the attribute symbols -- the plan from bit-length
counts, the symbols formed in place, the rANS write; on the decode side the
rANS run and the zero-fill it no longer does -- and the connectivity is the
same instruction for instruction. The clock's extra percent on encode is
work callgrind does not count, fewer allocations and page faults, or layout.

### Point Clouds, Both Operations, One Process

File: `crates/draco-cpp-test-bridge/examples/point_cloud_matrix.rs`

Package: `draco-cpp-test-bridge`

Purpose: the point-cloud counterpart of `model_matrix`, and the only harness
that times both point-cloud coders against C++ on the clock. There is no
point-cloud corpus here, so the clouds are generated, deterministically from
their shape and size: points scattered over a height field (`surface`, the
shape a scan has) and through a box (`volume`), each with POSITION alone and
with an 8-bit RGB color, at 20,000 and 200,000 points. Each is coded
sequentially at speed 5 and through the kd-tree at speeds 0, 5 and 8, POSITION
quantized to 14 bits.

`EncodePointCloudToBuffer` and `DecodePointCloudFromBuffer` alone are inside the
clock, through `draco_profile_point_cloud_encode`/`_decode` in the bridge; the
encoder, its options, the buffers and the cloud copy `set_point_cloud` takes
are outside it. Both sides decode the same lossless stream of the generated
cloud as setup, so each encodes the same cloud, and both decode what the Rust
side wrote. The two outputs are compared whole, not by size.

```sh
DRACO_CPP_BUILD_DIR=... DRACO_CPP_SOURCE_DIR=.../src cargo run --release \
  --manifest-path crates/Cargo.toml -p draco-cpp-test-bridge \
  --example point_cloud_matrix -- 9 3
```

To reproduce the single-core figures below when running outside
`tools/perf-suite`, pin the compiled binary to logical CPU 0 (`taskset -c 0` on
Linux, or `cmd /c start /b /wait /affinity 1 crates\target\release\examples\point_cloud_matrix.exe 9 3`
on Windows).

The arguments are rounds and iterations at 200,000 points; the smaller clouds
take ten times the iterations. Measured 2026-12-17 after 64-bit leaf
encoding/decoding on top of `b8659c56`, Ryzen AI 7 350, pinned to one core,
C++ Draco 1.5.9, medians across rounds; C++ time over Rust time, encode /
decode, every cell byte-identical:

| cloud | points | sequential @5 | kd-tree @0 | kd-tree @5 | kd-tree @8 |
| --- | ---: | ---: | ---: | ---: | ---: |
| surface, position | 20,000 | `2.76x` / `4.24x` | `2.41x` / `2.62x` | `2.42x` / `3.07x` | `2.32x` / `2.59x` |
| surface, position | 200,000 | `3.33x` / `3.36x` | `2.44x` / `2.16x` | `2.48x` / `2.43x` | `2.38x` / `2.11x` |
| surface, pos+rgb | 20,000 | `3.35x` / `2.84x` | `3.05x` / `2.57x` | `2.42x` / `2.83x` | `2.46x` / `2.41x` |
| surface, pos+rgb | 200,000 | `3.40x` / `2.51x` | `3.03x` / `2.11x` | `2.51x` / `2.20x` | `2.51x` / `1.97x` |
| volume, position | 20,000 | `3.65x` / `4.55x` | `2.50x` / `3.01x` | `2.58x` / `3.26x` | `2.55x` / `2.78x` |
| volume, position | 200,000 | `3.72x` / `3.48x` | `2.60x` / `2.19x` | `2.63x` / `2.32x` | `2.54x` / `2.07x` |
| volume, pos+rgb | 20,000 | `3.65x` / `3.07x` | `3.24x` / `2.86x` | `2.67x` / `2.89x` | `2.66x` / `2.66x` |
| volume, pos+rgb | 200,000 | `3.58x` / `2.65x` | `3.24x` / `2.18x` | `2.67x` / `2.19x` | `2.68x` / `1.93x` |

At 200,000 points the kd-tree encodes POSITION alone in 10.2-14.2 ms on the Rust
side and 26.1-34.6 ms on the C++ side; the sequential coder in 5.3-5.8 ms
against 19.4-19.7 ms. The suite's report carries every cell in microseconds
with its range.

### Large Sequential Meshes, Varint Indices

File: `crates/draco-cpp-test-bridge/examples/model_matrix.rs`, as the suite's
`large_sequential` step

Purpose: the sequential coder on meshes past 65,536 points. From there to
2^21 points, sequential connectivity writes one varint per face index, which
none of the models above reach -- the bunny has 34,834 points. This is the
layout a sequential encode (speed 10, or `encoding_method` 0) writes for a
large mesh, and the one `draco-gltf` writes for a large primitive with morph
targets. The meshes are generated height fields, position only, so the table
needs no file: `grid:N` is `N` x `N` points.

```sh
DRACO_CPP_BUILD_DIR=... DRACO_CPP_SOURCE_DIR=.../src cargo run --release \
  --manifest-path crates/Cargo.toml -p draco-cpp-test-bridge --example model_matrix \
  -- --table=large_sequential 9 5 10 10 grid257=grid:257 grid600=grid:600 grid1200=grid:1200
```

Ryzen AI 7 350, one thread, C++ Draco 1.5.9 release, 10-bit positions, speed
10, medians of nine rounds of five. Measured 2026-12-17 at `c5559b12`, pinned
to one core. An untimed C++ encode matched the Rust bytes on all three grids.

| mesh | points | faces | C++ encode | Rust encode |  | C++ decode | Rust decode |  |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| grid257 | 66,049 | 131,072 | `9,494.3 [9,278.7..9,655.3]` | `1,948.3 [1,891.3..2,359.9]` | `4.81x` | `3,285.6 [3,267.1..3,411.8]` | `1,489.2 [1,474.7..1,531.3]` | `2.20x` |
| grid600 | 360,000 | 717,602 | `55,896.7 [54,561.8..56,413.7]` | `11,563.9 [11,350.7..11,965.1]` | `4.81x` | `20,062.4 [19,758.4..20,258.3]` | `8,890.1 [8,746.4..9,393.6]` | `2.26x` |
| grid1200 | 1,440,000 | 2,875,202 | `224,527.4 [222,563.9..233,880.0]` | `45,482.4 [44,909.3..47,496.3]` | `4.93x` | `79,562.8 [78,581.1..80,264.4]` | `36,761.1 [36,064.6..37,012.5]` | `2.18x` |

Microseconds. The ratios hold from just past the varint boundary to 1.44
million points. C++ took `4.81x`-`4.93x` the Rust time on encode and
`2.18x`-`2.26x` on decode. The encoder reserves up to nine bytes per face
and writes each validated index in one to three bytes. The decoder reads
the indices in place, one inlined varint read each; through a call per index
the same loop ran at about twice the time and moved by 7% with code layout
(`PERFORMANCE-LOG.md`, "Varint Face Indices: A Layout Edge Two Calls Deep").

The table above compares Rust with C++ Draco. The following comparisons
measure the effect of individual changes between Rust versions. Percentages
describe reductions in elapsed time.

| Change | Rust baseline | Measured operation | Time reduction |
| --- | --- | --- | ---: |
| Specialized index writer (`64dd3fb2`) | Generic writer (`bb24af99`) | Full encode of the three position-only grids | `11-18%`, confirmed as `8-16%` in an independent build |
| Fixed-shift index reader (`bb24af99`) | In-place 64-bit reader before strict width checking (`56740569`) | Connectivity decode, excluding attributes | `4-12%` across two builds |
| Fixed-shift index reader (`bb24af99`) | Strict variable-shift reader that introduced a regression (`c958c7b5`) | Connectivity decode, excluding attributes | `27-37%` across two builds |

The decoder experiments used meshes with 400,000 faces and 70,000, 200,000
or 1,000,000 points. See the
[writer experiment](PERFORMANCE-LOG.md#writing-sequential-face-indices) and
[reader experiment](PERFORMANCE-LOG.md#fixed-shifts-for-varint-face-indices)
for controls and spreads.

### Real Models, Compress Then Decompress, Every Speed

File: `crates/draco-cpp-test-bridge/tests/bench_real_models.rs`

Package: `draco-cpp-test-bridge`

Purpose: unlike `model_matrix` (one fixed speed, `.drc` fixtures written by
whichever encoder version produced them), this compresses each real asset with
the Rust encoder at every speed `0..=10` first, then decodes that
freshly-written stream on both sides -- so the stream both decoders read is
pinned to the settings being swept rather than inherited from the fixture. Not
previously catalogued in this document.

```sh
cargo test --manifest-path crates/Cargo.toml -p draco-cpp-test-bridge --test bench_real_models --release -- --nocapture
```

Ryzen AI 7 350, one thread, C++ Draco 1.5.9 release, 10-bit positions, median
of 21 runs (5 for the two bunny meshes, over 30k faces). Measured 2026-12-17 at
`c5559b12`, pinned to one core; C++/Rust ratio, `>1x` favors Rust.

Encode:

| model | faces | @0 | @1 | @2 | @3 | @4 | @5 | @6 | @7 | @8 | @9 | @10 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Stanford bunny | 69,451 | `1.45x` | `1.47x` | `1.33x` | `1.33x` | `1.32x` | `1.34x` | `1.40x` | `1.40x` | `1.40x` | `1.51x` | `3.47x` |
| bunny (drc) | 69,451 | `1.56x` | `1.63x` | `1.58x` | `1.63x` | `1.55x` | `1.66x` | `1.45x` | `1.47x` | `1.55x` | `1.53x` | `3.12x` |
| car | 1,744 | `3.50x` | `3.44x` | `2.04x` | `1.72x` | `1.81x` | `2.16x` | `1.74x` | `1.59x` | `1.77x` | `1.64x` | `2.66x` |
| lamp | 12,082 | `1.81x` | `1.85x` | `2.01x` | `1.99x` | `1.91x` | `2.05x` | `2.09x` | `2.07x` | `2.43x` | `2.14x` | `3.12x` |

Decode:

| model | faces | @0 | @1 | @2 | @3 | @4 | @5 | @6 | @7 | @8 | @9 | @10 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Stanford bunny | 69,451 | `1.23x` | `1.32x` | `1.32x` | `1.27x` | `1.36x` | `1.45x` | `1.43x` | `1.43x` | `1.45x` | `1.51x` | `3.11x` |
| bunny (drc) | 69,451 | `1.35x` | `1.45x` | `1.60x` | `1.59x` | `1.53x` | `1.55x` | `1.61x` | `1.54x` | `1.69x` | `1.77x` | `3.57x` |
| car | 1,744 | `1.86x` | `2.15x` | `2.21x` | `2.03x` | `2.14x` | `2.23x` | `2.59x` | `2.36x` | `2.49x` | `2.57x` | `3.18x` |
| lamp | 12,082 | `1.33x` | `1.47x` | `1.25x` | `1.50x` | `1.52x` | `1.46x` | `1.84x` | `1.75x` | `1.96x` | `1.85x` | `2.52x` |

Every cell favors Rust. Speed 10, the sequential coder, is the widest margin on
three of the four models, `2.5x`-`3.8x` both ways; at the EdgeBreaker speeds
the Stanford bunny decodes `1.1x`-`1.4x` faster and the smaller models mostly
more. Speeds
6-9 write larger files than speed 5 on three of the four models (lamp `143,412` to
`151,701` bytes), which is the compression side of this sweep rather than its
subject. The harness's `--nocapture` output carries every model's per-speed
times and sizes.

### Decode Through The C++ Bridge

File: `crates/draco-cpp-test-bridge/tests/bench_decode_cpp_vs_rust.rs`

Package: `draco-cpp-test-bridge`

Purpose: in-process decode benchmark, C++ bridge vs Rust. The timed region is
matched between C++ and Rust, and the reported result uses median batches. The
mesh is a synthetic position-only grid (a regular triangulated plane), swept
over three sizes and every C++-encoded speed -- distinct from the seeded
mesh sweep further up, which mixes grid, fan, ribbon and torus topologies, and
from `encode_matrix`/`decode_matrix`'s interleaved-in-one-process design.

```sh
cargo test --manifest-path crates/Cargo.toml -p draco-cpp-test-bridge --test bench_decode_cpp_vs_rust --release -- --nocapture
```

Ryzen AI 7 350, pristine C++ Draco 1.5.9, median per-iteration over 9 batches.
Measured 2026-12-17 at `c5559b12`, pinned to one core, C++/Rust speedup (`>1x` favors Rust):

| grid | faces | @0 | @1 | @5 | @10 | overall |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 20x20 | 722 | `1.12x` | `1.23x` | `1.37x` | `1.73x` | `1.24x` |
| 50x50 | 4,802 | `1.38x` | `1.32x` | `1.47x` | `1.98x` | `1.41x` |
| 100x100 | 19,602 | `1.35x` | `1.35x` | `1.53x` | `2.01x` | `1.42x` |

Every cell favors Rust, and speed 10 (sequential, no EdgeBreaker) is the
largest margin on all three sizes -- the same shape the real-model and seeded
sweeps above show.

### Encode Through The C++ Bridge

File: `crates/draco-cpp-test-bridge/tests/bench_encode_cpp_vs_rust.rs`

Package: `draco-cpp-test-bridge`

Purpose: in-process encode benchmark, C++ bridge vs Rust, without external
process startup cost. Same synthetic grid family as the decode test above, at
two sizes.

```sh
cargo test --manifest-path crates/Cargo.toml -p draco-cpp-test-bridge --test bench_encode_cpp_vs_rust --release -- --nocapture
```

Same machine and reference build, averaged over 5 iterations. Measured
2026-12-17 at `c5559b12`, pinned to one core, byte-identical output on every
cell:

| grid | faces | @0 | @1 | @5 | @10 |
| --- | ---: | ---: | ---: | ---: | ---: |
| 50x50 | 4,802 | `1.71x` | `1.78x` | `2.00x` | `3.31x` |
| 100x100 | 19,602 | `1.75x` | `1.76x` | `2.17x` | `3.55x` |

### Decode Matrix, One Process

File: `crates/draco-cpp-test-bridge/examples/decode_matrix.rs`

Package: `draco-cpp-test-bridge`

Purpose: the decode side of `encode_matrix` -- every payload against every
speed, both sides interleaved in one process. Each cell encodes once with the
Rust encoder at that speed, then decodes the same bytes on both sides; point
and face counts are compared per cell. `ALLOC=1` adds allocations and bytes
per decode, `SAMPLE_ALLOC=1` adds backtraces for the first payload's decode.
`--features mimalloc` swaps the global allocator to ask how much of a gap is
the allocator rather than the decode.

```sh
ITERS=40 cargo run --release --manifest-path crates/Cargo.toml   -p draco-cpp-test-bridge --example decode_matrix -- 5 0,5,10 <mesh.obj>...
```

### Corner-Table Construction, One Stage, Either Side

File: `crates/draco-cpp-test-bridge/examples/corner_table_loop.rs`

Package: `draco-cpp-test-bridge`

Purpose: `CornerTable::init`/`Create` alone, C++ against Rust, on an identical
face array built once outside the timed loop -- for isolating one stage a
whole-encode benchmark would otherwise fold into "a few percent of the
total". Vertex and degenerated-face counts are printed so a run that built two
different tables is visible.

```sh
cargo run --release --manifest-path crates/Cargo.toml   -p draco-cpp-test-bridge --example corner_table_loop -- <mesh.obj> [iters]
```

### One Decoder, One Payload, One Loop

File: `crates/draco-cpp-test-bridge/examples/decode_loop.rs`

Package: `draco-cpp-test-bridge`

Purpose: exactly one side per process, one payload, one speed -- for a
profiler or counting allocator that cannot separate C++ from Rust when both
run in the same process, unlike `bench_decode_cpp_vs_rust`. Reports
allocations and bytes per decode on the Rust side. `SAMPLE_ALLOC=1` backtraces
allocations of 64 KB or more; `REUSE_DECODE=1` decodes into one `Mesh` through
one `MeshDecoder` for the whole loop instead of rebuilding both per iteration.

```sh
cargo run --release --manifest-path crates/Cargo.toml   -p draco-cpp-test-bridge --example decode_loop -- <mesh.obj> cpp|rust <speed> <iters>
```

### One Encoder, One Payload, One Loop

File: `crates/draco-cpp-test-bridge/examples/encode_loop.rs`

Package: `draco-cpp-test-bridge`

Purpose: the encode-side sibling of `decode_loop`, same one-side-per-process
shape. The C++ side goes through `profile_cpp_encode`, which is
position-only, so pass a position-only mesh when comparing sides.
`REUSE_ENCODER=1` keeps one `MeshEncoder` across the loop instead of building
one per iteration -- a converter walking many primitives against a caller
encoding one mesh.

```sh
cargo run --release --manifest-path crates/Cargo.toml   -p draco-cpp-test-bridge --example encode_loop -- <mesh.obj> cpp|rust <speed> <iters>
```

### Encode/Decode Matrix

File: `crates/draco-cpp-test-bridge/tests/bench_encode_decode_matrix.rs`

Package: `draco-cpp-test-bridge`

Purpose: encode/decode performance and correctness across multiple speeds and
mesh sizes. Two tests: `bench_generated_encode_decode_matrix` covers a UV
sphere and a subdivided cube; `bench_encode_decode_matrix` is a 100x100 grid,
full encode-then-decode, every speed. Run them with `--test-threads=1`, or the
two time side by side.

```sh
cargo test --manifest-path crates/Cargo.toml -p draco-cpp-test-bridge --test bench_encode_decode_matrix --release -- --nocapture --test-threads=1
```

Same machine and reference build. Measured 2026-12-17 at `c5559b12`, pinned
to one core, byte size and decoded point and face counts matched on every cell.
C++/Rust speedup:

| mesh | operation | @0 | @1 | @2 | @3 | @4 | @5 | @6 | @7 | @8 | @9 | @10 |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| grid 100x100 | encode | `1.71x` | `1.71x` | `1.84x` | `2.07x` | `2.12x` | `2.20x` | `2.36x` | `2.19x` | `2.41x` | `2.38x` | `3.55x` |
| grid 100x100 | decode | `1.31x` | `1.30x` | `1.37x` | `1.38x` | `1.52x` | `1.40x` | `1.45x` | `1.40x` | `1.56x` | `1.47x` | `2.01x` |
| sphere 24x48 | encode | `1.89x` | `1.77x` | `2.00x` | `2.25x` | `2.26x` | `2.30x` | `2.40x` | `2.33x` | `2.36x` | `2.49x` | `2.79x` |
| sphere 24x48 | decode | `1.25x` | `1.21x` | `1.46x` | `1.40x` | `1.43x` | `1.45x` | `1.42x` | `1.32x` | `1.50x` | `1.45x` | `1.86x` |
| cube subdiv20 | encode | `1.74x` | `1.74x` | `2.25x` | `2.23x` | `2.29x` | `2.31x` | `2.29x` | `2.27x` | `2.35x` | `2.39x` | `3.57x` |
| cube subdiv20 | decode | `1.37x` | `1.39x` | `1.46x` | `1.52x` | `1.44x` | `1.47x` | `1.45x` | `1.49x` | `1.57x` | `1.56x` | `1.98x` |

Encode leads by `1.7x`-`3.6x` and decode by `1.2x`-`2.0x`, widest at speed
10 on every mesh.

### Decode Real Files

File: `crates/draco-cpp-test-bridge/tests/bench_decode_real_files.rs`

Package: `draco-cpp-test-bridge`

Purpose: decode timing on real `.drc` files from testdata, C++ bridge vs Rust.

```sh
cargo test --manifest-path crates/Cargo.toml -p draco-cpp-test-bridge --test bench_decode_real_files --release -- --nocapture
```

### Rust vs External C++ Tools

File: `crates/draco-core/tests/bench_external_cpp_encode.rs`

Package: `draco-core`

Purpose: Rust encode/decode compared with external C++ encoder/decoder tools.
Note that C++ runs here include process startup overhead.

```sh
cargo test --manifest-path crates/Cargo.toml -p draco-core --test bench_external_cpp_encode --release -- --nocapture
```

### Point Cloud Smoke Benchmark

File: `crates/draco-core/tests/bench_point_cloud.rs`

Package: `draco-core`

Purpose: point cloud encode/decode performance smoke test. It times the Rust
side alone, on one fixed cloud, and has no reading worth quoting; the
comparison against C++ is
[`point_cloud_matrix`](#point-clouds-both-operations-one-process).

```sh
cargo test --manifest-path crates/Cargo.toml -p draco-core --test bench_point_cloud --release -- --nocapture
```

### One Point-Cloud Operation, Either Side

Files: `crates/draco-cpp-test-bridge/examples/pointcloud_drc.rs` and
`crates/draco-cpp-test-bridge/cpp/pointcloud_drc.cpp`

Purpose: the point-cloud shape of `encode_drc`/`decode_drc` -- one operation,
an iteration count to subtract against under callgrind. It counts instructions
rather than reading a clock, so it has no timing of its own; the clock
comparison is [`point_cloud_matrix`](#point-clouds-both-operations-one-process).
The cloud is generated rather than read (there is no point-cloud corpus here),
deterministically from the point count, by the same generator on both sides;
generation happens outside the loop, so the subtraction cancels it. Check the
printed byte count matches across the two before reading any figure.

```sh
./pointcloud_drc <encode|decode> <sequential|kdtree> <points> [iters]
```

### What A Decode Actually Produced

File: `crates/draco-cpp-test-bridge/examples/dump_decoded.rs`

Package: `draco-cpp-test-bridge`

Purpose: decode a `.drc` and write every face and every attribute value, in
decode order, as bytes -- so "the output did not change" is one `cmp` between
two builds rather than an argument about which tests would have caught it. The
counterpart of `decode_drc.rs`, which reports only a point and face count, and a
count is not the output: a prediction round that got the arithmetic wrong on
one component of one entry still decodes the same number of points. Every
optimization round should run it over the seeded payloads and `testdata/*.drc`
against its parent commit.

```sh
cargo run --release --manifest-path crates/Cargo.toml   -p draco-cpp-test-bridge --example dump_decoded -- grid_s5.drc out.bin
```

### In The Browser, Against three.js's DRACOLoader

File: `web/scripts/bench-three-draco-loader.mjs`

`@draco-rust/decoder/mesh/three` against three 0.186's `DRACOLoader`, which
runs upstream's Draco 1.5.7 decoder, both on four workers in headless
Chromium. Medians, two runs; the same-source control is within 3%:

| scenario | draco-rust | three's `DRACOLoader` | |
| --- | ---: | ---: | ---: |
| `bun_zipper.glb` through `GLTFLoader`, warm | `19.7-20.8 ms` | `32.3 ms` | `1.55-1.64x` |
| 16 `bunny_gltf.drc` (edgebreaker) at once | `76.1-77.1 ms` | `100.9-103.8 ms` | `1.33-1.35x` |
| 16 `bunny_cpp_standard.drc` (sequential) at once | `14.0-14.7 ms` | `28.1-28.3 ms` | `1.93-2.01x` |
| a new loader to the first `bun_zipper.glb` | `63.0-71.2 ms` | `69.3-73.6 ms` | `1.03-1.10x` |

What a page downloads for it, gzip: `88.4 kB` for the `mesh` entry with its
pool, worker and loader, against `99.9 kB` for `DRACOLoader`'s default decoder
and `74.8 kB` for its glTF-only one. The round is in `PERFORMANCE-LOG.md`, as
*`createDracoLoader` Against DRACOLoader, In The Browser*.

### KTX2 Transcode Against The Reference

File: `tools/basis-cpp-oracle/examples/speed.rs`

Package: `basis-cpp-oracle`, which builds Binomial's transcoder from the
vendored source at revision `9bebe16`

Purpose: `draco-texture` against the reference it was ported from, per codec
and per target. Transcoding only -- `draco-texture` has no Basis encoder --
and without Zstd supercompression, which the reference is built without and
which is undone for both sides before timing; a Zstd file's `ruzstd` pass comes
on top of these figures and is compared with nothing. Every fixture, every
level, every target both sides reach;
each side makes a whole call per image -- parse, codebooks, decode -- because
that is what the reference does on every call, and one-time tables are warmed
on both first. Best of seven rounds. ETC1S and UASTC are reported apart: a
target is two different paths from the two codecs, and one total hid which
was slow.

```sh
cargo run --release --manifest-path tools/basis-cpp-oracle/Cargo.toml --example speed
```

Where it stands, measured 2026-12-17 at `c5559b12` on Windows, pinned to one
core, built with rustc 1.100.0, as time against the reference's, the median of
four runs:

| codec | all targets | slowest target |
| --- | ---: | ---: |
| ETC1S | `0.69x` | ASTC, `0.82x` |
| UASTC | `0.80x` | BC7, `0.94x` |
| both | `0.71x` | |

UASTC to EAC R11 and RG11 are the widest UASTC margins, `0.55x` and `0.58x`.
Their packer searches each texel's nearest step with 16-bit keys, eight to a
register; with 32-bit keys, as before `fd7aac86`, it read `0.92x` and `0.89x`
under rustc 1.100.0, which spilled that loop worse than 1.99 did and cost it
17%.

Every target is faster than the reference. The fixtures' UASTC blocks are 88%
solid-colour, which weights the UASTC figure toward that path; how a busy
UASTC texture stands has not been measured. The rounds behind these figures
are in `PERFORMANCE-LOG.md`, from *KTX2: Constant Tables, Built Per Decode*.

### Zstd Decompression Against C zstd

File: `tools/zstd-bench/src/main.rs`

Package: `zstd-bench`, its own workspace

Purpose: the part the transcode harness above leaves out. Every
Zstd-supercompressed KTX2 fixture, every level, through `Ktx2::level_bytes`
exactly as the transcoder calls it, against C zstd's `ZSTD_decompress` into a
buffer of the level's size; outputs are compared byte for byte first. C zstd
is compiled from the checkout `ZSTD_SOURCE_DIR` names, without its assembly
Huffman loops, as Windows builds are. Without the variable it times this
crate alone.

```sh
ZSTD_SOURCE_DIR=<a facebook/zstd checkout> cargo run --release --manifest-path tools/zstd-bench/Cargo.toml
```

Where it stands, measured 2026-12-17 at `c5559b12` on Windows, pinned to one
core, against zstd 1.5.6: `3.26x` C's time over the four fixtures (3.2 MB
out), `2.56x`-`3.88x` per fixture. The decoder is `ruzstd`; the
candidates measured against it, and why none was taken, are in
`PERFORMANCE-LOG.md` under *KTX2: Zstd, And Which Decoder*.

## Profiling And Micro-Benchmarks

### Sequential Pipeline Profile

File: `crates/draco-cpp-test-bridge/tests/profile_sequential_pipeline.rs`

Package: `draco-cpp-test-bridge`

Purpose: detailed sequential encoder/decoder stage profiling, rANS loop
micro-profile, clean and seeded topology cases, clone/setup overhead, and Rust
vs C++ breakdowns.

```sh
cargo test --manifest-path crates/Cargo.toml -p draco-cpp-test-bridge --test profile_sequential_pipeline --release -- --nocapture
```

Useful test functions in this file:

- `profile_sequential_pipeline`
- `profile_detailed_breakdown`
- `profile_encoding_stages`
- `profile_symbol_encoding_details`
- `profile_rans_loop_micro`
- `profile_full_encode_breakdown`
- `profile_clean_topologies`
- `profile_seeded_mesh_sweep`
- `profile_real_corpus_gaussian_sweep`
- `profile_mesh_clone_overhead`
- `profile_point_ids_creation`
- `profile_rust_vs_cpp_breakdown`
- `profile_decode_rust_vs_cpp`
- `profile_decode_sequential_breakdown`

To turn profile data into a faster binary (a separate, build-time step rather
than a test), see [`PGO.md`](PGO.md).

