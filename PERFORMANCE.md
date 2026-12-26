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

The suite runs the seeded sweep three times and reports the median.
It also covers `model_matrix` at speeds 4 and 10, large sequential meshes,
point clouds, real models, grid encode and decode, the encode/decode
matrix, KTX2 transcoding and Zstd. Use the suite to refresh those tables
and before a release that claims a speed change. The separate
[2.6.0 comparison](#changes-since-draco-core-260) uses the `opt-probe`
generators and two Rust revisions.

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

### On Other Systems

Each run also writes `<date>-<time>-<commit>-<label>.result.jsonl`: the rows
with the processor, system, C++ compiler and flags they were taken with, and no
local path, so it can be committed. `--label` names the machine.

The `perf` workflow (`.github/workflows/perf.yml`, started by hand from the
Actions tab) runs the suite on GitHub's Linux, Windows and macOS machines, x64
and Arm, and adds the result files to `results/` on the `perf-results` branch,
whose README is the table `--compare` prints over them. A result from a machine
of one's own goes there the same way: run the suite with a `--label` and commit
the result file to that branch. A run with uncommitted changes stays out of the
table.

C++ Draco is built there as here, in its ordinary Release configuration and so
without link-time optimization, which this repository's release profile has.
GitHub's machines are shared and change between runs, so only the ratios mean
anything there, and a small difference between two runs means nothing. The
figures in this document stay those of one quiet machine.

## Speed Snapshot

<!-- The README pictures and speed text are built from this file. After a new
measurement or a release, set the versions below and run
python3 tools/readme_figures.py -->
<!-- readme-figures: draco-core main vs C++ Draco 1.5.9, MSVC -->

The tables below compare `ab401149` with stock C++ Draco 1.5.9 on
2026-12-22 (local date), Windows x64, Ryzen AI 7 350, logical CPU 0.
Ratios above 1x favor Rust. With the reference paths set as above, run
the following to reproduce the sweep, named models and point-cloud matrix.

```sh
cargo run --release --manifest-path tools/perf-suite/Cargo.toml -- \
  --only seeded_sweep,model_matrix,point_cloud_matrix
```

The whole suite ran again on 2026-12-26, with the symbol tables over the symbols
that occur. The ratios of the two tables below came out within 11%, in both
directions, so they stand. The laptop ran both sides about 1.45 times slower
that day, so the times here are still those of 2026-12-22.

### Synthetic meshes

The sweep covers 12 position-only meshes across four families. Times
are microseconds per 1,000 faces. Each column takes the median over
meshes in each run, then the median of three runs.

| Speed | Encode C++ / Rust | Encode | Decode C++ / Rust | Decode |
| ---: | ---: | ---: | ---: | ---: |
| 0 | `413.7` / `232.6` | `1.78x` | `66.6` / `51.9` | `1.29x` |
| 1 | `435.3` / `222.4` | `1.96x` | `62.0` / `46.1` | `1.34x` |
| 2 | `170.7` / `77.4` | `2.20x` | `52.1` / `31.0` | `1.68x` |
| 3 | `169.0` / `77.7` | `2.18x` | `45.5` / `31.7` | `1.44x` |
| 4 | `168.4` / `78.2` | `2.15x` | `46.4` / `31.7` | `1.46x` |
| 5 | `146.6` / `64.3` | `2.28x` | `37.7` / `25.7` | `1.47x` |
| 6 | `146.2` / `60.5` | `2.41x` | `37.4` / `25.6` | `1.46x` |
| 7 | `149.3` / `61.4` | `2.43x` | `36.5` / `25.9` | `1.41x` |
| 8 | `140.2` / `57.1` | `2.46x` | `32.3` / `21.4` | `1.51x` |
| 9 | `135.5` / `57.6` | `2.35x` | `33.1` / `21.1` | `1.56x` |
| 10 | `38.0` / `11.3` | `3.36x` | `14.4` / `7.2` | `2.00x` |

Across speeds, Rust encoded 1.78-3.36x and decoded 1.29-2.00x as fast
as C++; speed 10 had the largest median advantage on both paths.

The speed 10 row holds for C++ built with MSVC. Against gcc the encode advantage
is about half of it: see [What The C++ Compiler Changes](#what-the-c-compiler-changes).

### What The C++ Compiler Changes

The native C++ Draco ratios here are against a build made with MSVC in Draco's
ordinary CMake Release configuration (`/O2 /Ob2 /DNDEBUG`, cl 19.44). At speed
10 the ratio depends strongly on that choice. The same sources, C++/Rust, measured 2026-12-27:

| speed 10 | laptop, MSVC | laptop, gcc 15.2 (WSL) | cloud Xeon, gcc 13.3 | cloud Xeon, clang 18 |
| --- | ---: | ---: | ---: | ---: |
| synthetic meshes, encode | `3.10x` | `1.67x` | `1.69x` | `2.35x` |
| synthetic meshes, decode | `2.02x` | `1.95x` | `3.07x` | `1.74x` |
| large sequential, encode | `4.52-4.90x` | `3.21-3.53x` | `1.78-2.57x` | `2.24-3.18x` |

At speeds 0-9 the sweep reads `1.80-2.58x` encode and `1.33-1.60x` decode with
MSVC on the laptop, `1.46-1.89x` and `1.06-1.26x` with gcc there. The MSVC
column was measured on a slightly earlier build than the others, which differs
only in symbol tables on small meshes. The causes are in the
[log](PERFORMANCE-LOG.md#what-the-c-compiler-does-to-speed-10).

### Point clouds

The [point-cloud matrix](#point-clouds-both-operations-one-process)
uses eight generated clouds with 14-bit positions. Times are median
microseconds per 1,000 points across the clouds. Speedups divide the
C++ median by the Rust median.

| Coder | Encode C++ / Rust | Encode | Decode C++ / Rust | Decode |
| --- | ---: | ---: | ---: | ---: |
| sequential @5 | `123.3` / `37.9` | `3.25x` | `54.7` / `18.1` | `3.02x` |
| kd-tree @0 | `198.5` / `68.9` | `2.88x` | `60.3` / `24.6` | `2.45x` |
| kd-tree @5 | `158.0` / `62.1` | `2.54x` | `67.5` / `25.1` | `2.69x` |
| kd-tree @8 | `155.0` / `61.6` | `2.52x` | `61.0` / `26.0` | `2.35x` |

All 32 cases produced byte-identical output. See the detailed matrix below.

### Changes since draco-core 2.6.0

In a separate comparison at the earlier candidate `403266ff` (not the
final release-candidate suite above), 18 KD-tree cases encoded **1.68x** and decoded **1.55x**
as fast as `draco-core-v2.6.0` (`d5c2cf05`). Against stock C++ Draco 1.5.9
the same Rust build reached **2.23x** on encode and **2.01x** on decode.
Each ratio divides the reference time by the current Rust time. Higher
is faster for Rust.

| Speed | Encode vs 2.6.0 | Decode vs 2.6.0 | Encode vs C++ | Decode vs C++ |
| ---: | ---: | ---: | ---: | ---: |
| 0 | 2.05x | 1.59x | 2.50x | 1.98x |
| 5 | 1.65x | 1.62x | 2.21x | 2.19x |
| 8 | 1.59x | 1.47x | 2.12x | 1.93x |

This separate comparison used the six 200,000-point generators in
[`opt-probe`](tools/opt-probe/src/main.rs) with **12-bit** positions.
They cover XYZ, two LiDAR layouts, two packed RGBD layouts and XYZ with
RGB. The [suite matrix](#point-clouds-both-operations-one-process) uses
14-bit positions and a different mix of clouds.

On `bunny_cpp_standard.drc` (69,451 faces) the same comparison quantized
**all** attributes to 10 bits. The [named model benchmark](#named-models-both-operations-one-process)
quantizes positions only.

| Speed | Encode vs 2.6.0 | Decode vs 2.6.0 | Encode vs C++ | Decode vs C++ |
| ---: | ---: | ---: | ---: | ---: |
| 0 | 1.03x | 1.02x | 1.60x | 1.32x |
| 5 | 1.19x | 1.03x | 1.86x | 1.21x |
| 7 | 1.11x | 1.07x | 1.61x | 1.18x |
| 10 | 1.00x | 1.02x | 1.99x | 1.79x |

The clearest Bunny gains over 2.6.0 were on encode at speeds 5 and 7.
At speed 0 the paired encode changes ranged from 8.9% slower to 5.6%
faster. Speed 10 encode also varied in both directions.

Measured 2026-12-22 on Windows x64, Ryzen AI 7 350, logical CPU 0,
Rust 1.100 release with fat LTO and MSVC Release `/O2`. Each comparison
ran four pairs in AB/BA/BA/AB order. Each process warmed up three times
and timed seven calls per cloud or fifteen per mesh. Timings include
codec and buffer setup and exclude input cloning. Each encode used a
fresh encoder. Tables give the median of paired ratios of process
medians, then the median across the six clouds at each speed. The
headline uses all 18 cases. Both Rust revisions produced matching sizes
and hashes. C++ matched the current Rust output byte for byte in all
22 cases, and both decoders read the same streams.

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

Both encoders quantize the position attribute by name. In `car.drc`
attribute 0 holds normals, so selecting it by index previously produced
different output sizes (42,688 and 41,718 bytes). The harness compares
encoded sizes for the three named models and decodes the Rust stream
on both sides.

```sh
cargo run --release --manifest-path crates/Cargo.toml \
  -p draco-cpp-test-bridge --example model_matrix -- 10 20 4 10 \
  bunny=testdata/bunny_cpp_standard.drc lamp=testdata/lamp_cpp_std.drc \
  car=testdata/car.drc
```

Measured 2026-12-22 at `ab401149` on one logical CPU of a Ryzen AI 7 350 against stock C++ Draco 1.5.9 Release.
Both encoders produced the same byte count in all six cases.

`model_matrix`, microseconds: the median of its rounds with the range across them, 10-bit positions. A ratio's range is the middle half of the rounds' own ratios.

Speed 4:

| model | faces | C++ encode | Rust encode |  | C++ decode | Rust decode |  |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| bunny | 69,451 | `20,950.6 [20,322.9..21,944.4]` | `10,357.2 [9,935.6..10,969.4]` | `2.05x [2.02..2.07]` | `6,879.9 [6,771.0..7,060.7]` | `4,546.9 [4,479.0..4,688.2]` | `1.51x [1.48..1.53]` |
| lamp | 12,082 | `3,118.5 [3,056.9..3,271.8]` | `1,680.1 [1,606.6..1,799.9]` | `1.86x [1.78..1.88]` | `1,420.9 [1,403.0..1,497.5]` | `1,023.7 [1,001.6..1,091.0]` | `1.39x [1.37..1.42]` |
| car | 1,744 | `719.0 [682.6..786.1]` | `338.5 [303.6..360.3]` | `2.17x [2.06..2.30]` | `294.5 [269.6..341.5]` | `161.9 [146.2..186.1]` | `1.87x [1.60..1.98]` |

Speed 10:

| model | faces | C++ encode | Rust encode |  | C++ decode | Rust decode |  |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| bunny | 69,451 | `4,141.0 [4,025.7..4,324.9]` | `1,389.9 [1,344.9..1,457.4]` | `2.99x [2.91..3.05]` | `1,519.2 [1,470.7..1,570.4]` | `473.5 [464.5..570.6]` | `3.16x [3.01..3.23]` |
| lamp | 12,082 | `596.7 [560.9..716.2]` | `212.5 [203.1..244.4]` | `2.76x [2.69..2.83]` | `261.6 [253.5..280.0]` | `107.7 [102.7..109.8]` | `2.44x [2.38..2.56]` |
| car | 1,744 | `153.3 [149.0..158.0]` | `58.4 [53.8..61.1]` | `2.66x [2.56..2.79]` | `68.4 [66.9..70.5]` | `30.6 [29.6..32.9]` | `2.25x [2.18..2.28]` |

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
  --example point_cloud_matrix -- 10 3
```

To reproduce the single-core figures below when running outside
`tools/perf-suite`, pin the compiled binary to logical CPU 0 (`taskset -c 0` on
Linux, or `cmd /c start /b /wait /affinity 1 crates\target\release\examples\point_cloud_matrix.exe 10 3`
on Windows).

Measured 2026-12-22 at `ab401149` on one logical CPU of a Ryzen AI 7 350 against stock C++ Draco 1.5.9 Release.
All 32 outputs matched byte for byte.

Every cell, microseconds: the median of its rounds with the range across them; a ratio's range is the middle half of the rounds' own ratios.

| shape | attributes | coder | points | bytes | C++ encode | Rust encode |  | C++ decode | Rust decode |  |
| --- | --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| surface | position | sequential @5 | 20,000 | 105,304 | `2,037.0 [2,010.3..2,067.4]` | `724.2 [712.0..814.9]` | `2.81x [2.76..2.85]` | `786.5 [779.9..799.9]` | `197.2 [184.5..209.7]` | `4.01x [3.86..4.12]` |
| surface | position | kd-tree @0 | 20,000 | 64,991 | `3,100.9 [3,082.0..3,148.1]` | `1,252.4 [1,245.9..1,264.9]` | `2.48x [2.46..2.51]` | `1,061.0 [1,044.0..1,106.6]` | `439.6 [422.9..473.8]` | `2.44x [2.37..2.47]` |
| surface | position | kd-tree @5 | 20,000 | 64,117 | `2,740.6 [2,709.4..2,826.6]` | `1,135.0 [1,116.4..1,228.6]` | `2.42x [2.37..2.44]` | `1,158.1 [1,155.5..1,251.8]` | `397.6 [379.0..429.1]` | `2.94x [2.78..3.05]` |
| surface | position | kd-tree @8 | 20,000 | 64,023 | `2,613.4 [2,583.6..2,727.1]` | `1,127.9 [1,115.2..1,205.2]` | `2.33x [2.29..2.38]` | `1,029.2 [1,004.1..1,106.6]` | `411.4 [397.4..431.2]` | `2.52x [2.42..2.59]` |
| surface | position | sequential @5 | 200,000 | 1,052,566 | `20,263.1 [19,492.3..21,251.2]` | `6,129.4 [5,889.6..6,305.2]` | `3.31x [3.24..3.41]` | `8,865.3 [8,698.3..9,492.1]` | `2,716.4 [2,525.2..3,020.0]` | `3.34x [3.13..3.48]` |
| surface | position | kd-tree @0 | 200,000 | 531,732 | `34,883.4 [34,644.2..35,877.3]` | `14,110.0 [13,944.6..14,804.8]` | `2.48x [2.41..2.50]` | `11,576.6 [11,370.4..12,898.9]` | `5,438.6 [5,379.2..5,559.8]` | `2.13x [2.09..2.14]` |
| surface | position | kd-tree @5 | 200,000 | 516,892 | `29,407.5 [28,992.8..30,613.3]` | `11,831.4 [11,772.7..12,389.7]` | `2.48x [2.47..2.51]` | `12,003.8 [11,848.0..12,945.1]` | `5,070.2 [5,018.9..5,649.0]` | `2.36x [2.35..2.38]` |
| surface | position | kd-tree @8 | 200,000 | 516,905 | `28,692.0 [28,311.4..29,383.5]` | `11,984.1 [11,895.8..12,621.2]` | `2.38x [2.36..2.39]` | `10,777.5 [10,650.2..10,910.6]` | `5,244.0 [5,174.6..5,456.0]` | `2.04x [2.03..2.06]` |
| surface | pos+rgb | sequential @5 | 20,000 | 165,156 | `2,869.7 [2,813.0..3,004.6]` | `843.0 [817.0..897.2]` | `3.40x [3.36..3.42]` | `1,290.2 [1,278.0..1,411.4]` | `464.5 [442.7..476.2]` | `2.80x [2.78..2.95]` |
| surface | pos+rgb | kd-tree @0 | 20,000 | 109,814 | `5,059.4 [4,966.2..5,278.3]` | `1,622.6 [1,588.9..1,731.3]` | `3.12x [3.08..3.13]` | `1,602.6 [1,584.4..1,633.2]` | `559.9 [547.8..589.2]` | `2.84x [2.82..2.91]` |
| surface | pos+rgb | kd-tree @5 | 20,000 | 129,850 | `3,941.7 [3,913.1..4,041.8]` | `1,628.2 [1,605.9..1,713.8]` | `2.42x [2.39..2.45]` | `1,882.7 [1,861.1..1,965.2]` | `658.6 [634.4..761.7]` | `2.89x [2.83..2.95]` |
| surface | pos+rgb | kd-tree @8 | 20,000 | 130,724 | `3,821.2 [3,800.6..4,009.0]` | `1,611.3 [1,590.2..1,658.3]` | `2.37x [2.36..2.39]` | `1,773.2 [1,754.9..1,847.6]` | `697.5 [683.1..828.9]` | `2.53x [2.44..2.55]` |
| surface | pos+rgb | sequential @5 | 200,000 | 1,648,801 | `29,938.3 [29,492.3..32,466.1]` | `8,937.8 [8,720.0..9,662.0]` | `3.40x [3.29..3.44]` | `14,136.1 [13,514.0..14,891.1]` | `5,702.4 [5,596.7..6,994.1]` | `2.42x [2.39..2.49]` |
| surface | pos+rgb | kd-tree @0 | 200,000 | 942,830 | `57,237.2 [56,272.4..57,730.7]` | `18,590.8 [18,423.6..20,420.9]` | `3.06x [3.02..3.10]` | `16,947.7 [16,385.5..18,038.1]` | `7,896.0 [7,798.8..7,997.1]` | `2.15x [2.13..2.18]` |
| surface | pos+rgb | kd-tree @5 | 200,000 | 1,057,912 | `42,653.2 [41,949.1..43,335.1]` | `17,013.3 [16,811.5..17,285.8]` | `2.49x [2.49..2.53]` | `18,750.5 [18,255.6..19,386.9]` | `8,397.2 [8,240.4..8,809.1]` | `2.21x [2.18..2.25]` |
| surface | pos+rgb | kd-tree @8 | 200,000 | 1,065,914 | `41,661.2 [41,206.9..43,305.1]` | `17,113.3 [16,866.3..18,981.3]` | `2.45x [2.37..2.46]` | `17,777.2 [17,351.4..18,981.1]` | `8,807.2 [8,659.4..9,462.1]` | `2.02x [1.98..2.05]` |
| volume | position | sequential @5 | 20,000 | 105,548 | `2,016.9 [1,988.8..2,130.0]` | `532.7 [517.9..545.8]` | `3.80x [3.72..3.86]` | `822.9 [811.0..909.3]` | `179.9 [168.9..189.9]` | `4.78x [4.44..4.83]` |
| volume | position | kd-tree @0 | 20,000 | 74,624 | `2,686.0 [2,662.8..2,772.3]` | `1,033.7 [1,020.6..1,129.4]` | `2.61x [2.56..2.62]` | `817.6 [802.7..852.7]` | `292.3 [265.1..305.9]` | `2.83x [2.72..3.00]` |
| volume | position | kd-tree @5 | 20,000 | 74,412 | `2,381.1 [2,354.6..2,483.8]` | `923.9 [900.4..1,021.6]` | `2.59x [2.56..2.61]` | `882.1 [872.2..942.6]` | `285.3 [261.6..299.1]` | `3.11x [3.08..3.16]` |
| volume | position | kd-tree @8 | 20,000 | 74,477 | `2,328.4 [2,305.6..2,428.3]` | `928.8 [909.7..955.4]` | `2.50x [2.47..2.55]` | `809.9 [796.2..903.4]` | `307.4 [286.1..349.4]` | `2.64x [2.59..2.77]` |
| volume | position | sequential @5 | 200,000 | 1,054,902 | `20,619.8 [20,100.1..21,540.3]` | `5,448.1 [5,343.3..5,752.0]` | `3.73x [3.61..3.88]` | `8,991.1 [8,702.1..9,101.6]` | `2,565.5 [2,441.0..3,534.6]` | `3.42x [3.26..3.65]` |
| volume | position | kd-tree @0 | 200,000 | 661,221 | `30,540.6 [29,641.5..32,792.0]` | `11,446.2 [11,287.1..11,871.5]` | `2.67x [2.62..2.73]` | `8,834.3 [8,565.8..9,385.1]` | `4,236.3 [4,091.0..4,549.9]` | `2.07x [2.04..2.10]` |
| volume | position | kd-tree @5 | 200,000 | 659,092 | `26,524.1 [26,231.2..27,319.6]` | `10,216.1 [10,013.3..10,492.6]` | `2.59x [2.58..2.61]` | `9,471.8 [9,361.3..10,315.1]` | `4,056.8 [3,962.1..4,351.5]` | `2.33x [2.30..2.36]` |
| volume | position | kd-tree @8 | 200,000 | 660,939 | `26,059.0 [25,772.8..26,592.3]` | `10,545.2 [10,268.3..11,258.8]` | `2.47x [2.46..2.52]` | `8,691.7 [8,534.8..9,586.3]` | `4,350.3 [4,180.3..5,366.1]` | `2.00x [1.95..2.07]` |
| volume | pos+rgb | sequential @5 | 20,000 | 165,781 | `3,023.2 [2,962.5..3,508.4]` | `791.5 [768.4..866.4]` | `3.84x [3.76..3.87]` | `1,371.5 [1,353.1..1,463.3]` | `452.8 [437.7..474.7]` | `3.07x [2.99..3.13]` |
| volume | pos+rgb | kd-tree @0 | 20,000 | 121,977 | `4,452.2 [4,399.7..4,540.0]` | `1,344.8 [1,329.2..1,443.3]` | `3.31x [3.29..3.34]` | `1,253.8 [1,241.0..1,280.7]` | `436.4 [422.1..479.1]` | `2.88x [2.79..2.94]` |
| volume | pos+rgb | kd-tree @5 | 20,000 | 152,864 | `3,380.7 [3,356.6..3,476.8]` | `1,302.7 [1,247.0..1,413.5]` | `2.58x [2.55..2.70]` | `1,529.3 [1,501.6..1,614.1]` | `497.1 [466.3..560.5]` | `3.13x [3.07..3.15]` |
| volume | pos+rgb | kd-tree @8 | 20,000 | 152,998 | `3,332.8 [3,295.0..3,366.5]` | `1,267.3 [1,258.0..1,326.1]` | `2.62x [2.61..2.64]` | `1,361.8 [1,333.6..1,431.9]` | `515.4 [489.3..539.7]` | `2.65x [2.60..2.72]` |
| volume | pos+rgb | sequential @5 | 200,000 | 1,654,823 | `30,896.6 [30,561.4..31,981.7]` | `8,946.2 [8,746.3..10,390.9]` | `3.43x [3.39..3.51]` | `14,561.0 [13,999.3..15,143.3]` | `5,744.9 [5,564.2..7,422.6]` | `2.53x [2.47..2.57]` |
| volume | pos+rgb | kd-tree @0 | 200,000 | 1,094,476 | `49,961.9 [49,296.9..50,808.9]` | `15,119.5 [14,940.3..15,602.8]` | `3.29x [3.26..3.35]` | `13,681.1 [12,689.4..14,566.1]` | `6,212.2 [6,124.5..6,928.0]` | `2.18x [2.13..2.25]` |
| volume | pos+rgb | kd-tree @5 | 200,000 | 1,360,983 | `37,633.9 [37,361.3..39,206.8]` | `14,043.5 [13,892.9..14,404.8]` | `2.69x [2.64..2.70]` | `14,980.1 [14,655.7..15,715.1]` | `7,190.5 [6,998.3..7,880.5]` | `2.07x [2.04..2.10]` |
| volume | pos+rgb | kd-tree @8 | 200,000 | 1,363,086 | `36,757.6 [36,479.4..38,605.5]` | `14,132.5 [13,936.1..14,305.4]` | `2.62x [2.58..2.66]` | `14,964.2 [14,325.6..15,842.6]` | `7,337.1 [7,150.7..7,553.5]` | `2.04x [1.99..2.08]` |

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

Measured 2026-12-22 at `ab401149` on one logical CPU of a Ryzen AI 7 350 against stock C++ Draco 1.5.9 Release.
Untimed output matched C++ bytes on all grids.

**These ratios are for C++ built with MSVC.** Against gcc 15 on the same laptop
the encode reads `3.21-3.53x` and the decode `1.61-1.93x`: see
[What The C++ Compiler Changes](#what-the-c-compiler-changes).

`model_matrix --table=large_sequential`, generated grids at speed 10, microseconds: the median of its rounds with the range across them, 10-bit positions.

| mesh | points | faces | C++ encode | Rust encode |  | C++ decode | Rust decode |  |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| grid257 | 66,049 | 131,072 | `9,190.2 [9,038.3..9,544.6]` | `1,959.0 [1,922.3..2,484.4]` | `4.68x [4.64..4.75]` | `3,316.8 [3,285.4..3,435.2]` | `1,451.4 [1,419.7..1,482.4]` | `2.31x [2.25..2.32]` |
| grid600 | 360,000 | 717,602 | `54,182.9 [52,321.3..57,460.8]` | `11,531.0 [11,066.7..12,205.8]` | `4.76x [4.71..4.79]` | `20,601.5 [20,213.6..21,770.7]` | `8,994.9 [8,714.1..9,918.6]` | `2.27x [2.18..2.35]` |
| grid1200 | 1,440,000 | 2,875,202 | `223,129.6 [219,886.5..229,799.2]` | `46,120.7 [45,513.5..48,182.7]` | `4.82x [4.77..4.89]` | `80,048.1 [78,892.0..82,088.8]` | `36,696.6 [36,347.9..37,678.2]` | `2.19x [2.16..2.19]` |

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

Purpose: unlike `model_matrix`, which runs one speed, this compresses each
real asset at every speed `0..=10` and then decodes the stream that wrote on
both sides, so what the decoders read is pinned to the settings swept rather
than inherited from the fixture. Both encoders start from the same mesh in the
same order, quantize POSITION by name to 10 bits, and must write the same
number of bytes or the harness fails.

```sh
cargo test --manifest-path crates/Cargo.toml -p draco-cpp-test-bridge --test bench_real_models --release -- --nocapture
```

Measured 2026-12-26 (after draco-core 2.7.1, before the limits of the symbol
tables were settled) on one logical CPU of a Ryzen AI 7 350 against stock C++ Draco 1.5.9 Release. This
replaces the table of 2026-12-22, whose two encoders were
[not given the same work](PERFORMANCE-LOG.md#real-models-from-one-source-stream).

The median of three runs, with the lowest and highest run beside it. Each run
is itself the median of alternating rounds.

Encode, C++/Rust:

| model | faces | @0 | @1 | @2 | @3 | @4 | @5 | @6 | @7 | @8 | @9 | @10 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Stanford bunny | 69,451 | `1.61x [1.59..1.63]` | `1.66x [1.63..1.68]` | `1.63x [1.63..1.64]` | `1.64x [1.63..1.67]` | `1.61x [1.55..1.64]` | `1.74x [1.71..1.75]` | `1.83x [1.72..1.87]` | `1.84x [1.64..1.85]` | `1.87x [1.82..1.87]` | `1.86x [1.85..1.89]` | `3.50x [3.49..3.52]` |
| bunny (drc) | 69,451 | `1.76x [1.73..1.78]` | `1.88x [1.87..1.93]` | `2.03x [2.03..2.07]` | `2.10x [2.07..2.11]` | `2.09x [2.03..2.12]` | `2.18x [2.16..2.19]` | `1.86x [1.85..1.89]` | `1.85x [1.84..1.89]` | `1.97x [1.92..2.03]` | `1.96x [1.88..1.98]` | `3.33x [3.20..3.40]` |
| car | 1,744 | `1.84x [1.74..1.84]` | `1.90x [1.80..1.98]` | `1.99x [1.93..2.09]` | `2.02x [1.92..2.12]` | `2.22x [2.06..2.24]` | `2.36x [2.29..2.72]` | `1.98x [1.98..1.99]` | `1.92x [1.71..1.96]` | `1.86x [1.81..2.00]` | `1.96x [1.95..1.96]` | `2.80x [2.77..2.82]` |
| lamp | 12,082 | `1.82x [1.75..1.84]` | `1.84x [1.81..2.01]` | `1.89x [1.88..1.91]` | `1.84x [1.76..1.91]` | `1.89x [1.66..1.90]` | `1.92x [1.78..1.96]` | `2.13x [2.01..2.14]` | `2.20x [2.14..2.22]` | `2.22x [2.22..2.25]` | `2.23x [2.21..2.35]` | `2.86x [2.84..2.87]` |

Decode, C++/Rust:

| model | faces | @0 | @1 | @2 | @3 | @4 | @5 | @6 | @7 | @8 | @9 | @10 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Stanford bunny | 69,451 | `1.25x [1.24..1.25]` | `1.28x [1.28..1.30]` | `1.33x [1.32..1.39]` | `1.33x [1.32..1.41]` | `1.32x [1.23..1.44]` | `1.42x [1.41..1.43]` | `1.42x [1.32..1.42]` | `1.43x [1.42..1.44]` | `1.51x [1.50..1.52]` | `1.50x [1.49..1.50]` | `2.94x [2.88..2.97]` |
| bunny (drc) | 69,451 | `1.30x [1.30..1.31]` | `1.42x [1.28..1.54]` | `1.54x [1.48..1.57]` | `1.52x [1.50..1.52]` | `1.57x [1.54..1.62]` | `1.60x [1.58..1.60]` | `1.60x [1.55..1.61]` | `1.59x [1.58..1.62]` | `1.70x [1.69..1.71]` | `1.67x [1.67..1.68]` | `3.44x [3.42..3.46]` |
| car | 1,744 | `1.64x [1.45..1.71]` | `1.86x [1.79..1.97]` | `1.98x [1.83..2.04]` | `1.97x [1.85..2.09]` | `2.03x [1.91..2.08]` | `2.08x [1.92..2.14]` | `2.11x [2.06..2.16]` | `2.14x [2.10..2.15]` | `2.19x [2.17..2.20]` | `2.15x [2.14..2.23]` | `2.29x [2.27..2.30]` |
| lamp | 12,082 | `1.31x [1.30..1.35]` | `1.43x [1.41..1.45]` | `1.40x [1.35..1.48]` | `1.47x [1.36..1.50]` | `1.32x [1.27..1.36]` | `1.50x [1.46..1.51]` | `1.87x [1.84..1.88]` | `1.89x [1.85..1.91]` | `1.97x [1.95..2.10]` | `1.97x [1.95..2.08]` | `2.56x [2.54..2.56]` |

### Small Meshes, Quantization And Speed

File: `crates/draco-cpp-test-bridge/examples/small_mesh_matrix.rs`

Package: `draco-cpp-test-bridge`

Purpose: meshes of 8 to 722 faces, which a glTF scene is full of and no other
harness here covers. What dominates there is the fixed price of the symbol
tables, which grows with the quantization and not with the mesh. Wavy
grids, position-only and then with normals and texture coordinates, the same
mesh and the same stream on both sides, output bytes compared.

```sh
cargo run --release --manifest-path crates/Cargo.toml -p draco-cpp-test-bridge --example small_mesh_matrix
```

Measured 2026-12-27 (after draco-core 2.7.1, before the limits of the symbol
tables were settled) on one logical CPU of a Ryzen AI 7 350, Windows, against stock C++ Draco 1.5.9 Release
built with MSVC. Each cell is the median ratio of eight runs; the tables give
the lowest and highest cell over speeds 0, 1, 5, 7 and 10. Position only:

| faces | encode, 8 bits | encode, 11 bits | encode, 14 bits | encode, 16 bits | decode, all bits |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 8 | `1.53-2.02x` | `1.84-2.47x` | `4.67-7.60x` | `10.66-20.74x` | `1.69-2.30x` |
| 32 | `1.66-1.96x` | `1.89-2.48x` | `3.13-5.99x` | `6.63-14.22x` | `1.71-2.70x` |
| 98 | `1.72-2.34x` | `1.72-2.42x` | `2.68-3.67x` | `6.08-9.36x` | `1.51-2.94x` |
| 242 | `1.78-2.50x` | `1.77-2.94x` | `1.87-8.96x` | `3.11-4.39x` | `1.35-3.17x` |
| 392 | `1.79-2.69x` | `1.87-2.90x` | `1.80-4.11x` | `2.58-17.23x` | `1.32-3.95x` |
| 722 | `1.78-2.76x` | `1.83-2.83x` | `2.13-3.83x` | `2.10-7.14x` | `1.27-2.87x` |

Past the medians, the lowest ratio any cell read in any of the eight runs was
`1.51x` on encode (8 faces, 8 bits, speed 0, median `1.53x`) and `1.26x` on
decode (722 faces, 8 bits, speed 0). Eight runs an hour earlier, of a build
that differs only in the width of a counter, had single readings of `1.26x` on
encode (98 faces, 11 bits, speed 0) and `1.16x` on decode (392 faces, 8 bits,
speed 1), where their medians were `1.70x` and `1.35x`.

With normals and texture coordinates, by position/normal/texture bits:

| faces | encode, 11/8/10 | encode, 14/10/12 | encode, 16/12/14 | decode, all bits |
| ---: | ---: | ---: | ---: | ---: |
| 8 | `1.78-2.10x` | `2.56-3.80x` | `5.70-9.98x` | `2.00-2.42x` |
| 32 | `1.81-2.42x` | `2.20-3.05x` | `3.62-6.76x` | `1.96-2.67x` |
| 98 | `1.85-2.08x` | `2.01-2.72x` | `3.84-5.59x` | `1.83-3.24x` |
| 242 | `1.94-2.47x` | `2.05-4.27x` | `2.57-3.96x` | `1.80-2.76x` |
| 392 | `1.96-2.41x` | `1.98-3.12x` | `2.37-8.25x` | `1.74-3.14x` |
| 722 | `2.01-2.46x` | `2.17-2.96x` | `1.98-4.77x` | `1.71-2.39x` |

The lowest single reading there was `1.58x` on encode and `1.55x` on decode.
The harness also runs positions at 18 and 22 bits, the latter also beside
normals and texture coordinates. Encode ratios reach the
hundreds there, because C++ counts the symbols in a table over the whole
alphabet, so they say little about the coder.

### Decode Through The C++ Bridge

File: `crates/draco-cpp-test-bridge/tests/bench_decode_cpp_vs_rust.rs`

Package: `draco-cpp-test-bridge`

Purpose: in-process decode benchmark, C++ bridge vs Rust. The timed region is
matched between C++ and Rust, and the reported result is the median of
alternating rounds. The mesh is a synthetic position-only grid (a regular triangulated plane), swept
over three sizes and every C++-encoded speed -- distinct from the seeded
mesh sweep further up, which mixes grid, fan, ribbon and torus topologies, and
from `encode_matrix`/`decode_matrix`'s interleaved-in-one-process design.

```sh
cargo test --manifest-path crates/Cargo.toml -p draco-cpp-test-bridge --test bench_decode_cpp_vs_rust --release -- --nocapture
```

Measured 2026-12-26 at `af0a9bb8` (draco-core 2.7.1) on one logical CPU of a Ryzen AI 7 350 against stock C++ Draco 1.5.9 Release.

Synthetic grids, C++/Rust: the median over six runs of the harness, with the lowest and highest run beside it. Each run is itself the median of alternating rounds:

| grid | faces | @0 | @1 | @5 | @10 | overall |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 20x20 | 722 | `1.29x [1.21..1.30]` | `1.25x [1.11..1.28]` | `1.35x [1.34..1.36]` | `1.78x [1.77..1.83]` | `1.31x [1.22..1.32]` |
| 50x50 | 4,802 | `1.31x [1.24..1.35]` | `1.31x [1.25..1.34]` | `1.40x [1.36..1.44]` | `1.97x [1.95..2.02]` | `1.37x [1.34..1.38]` |
| 100x100 | 19,602 | `1.34x [1.26..1.42]` | `1.31x [1.23..1.37]` | `1.51x [1.32..1.54]` | `2.05x [2.02..2.11]` | `1.41x [1.33..1.43]` |

### Encode Through The C++ Bridge

File: `crates/draco-cpp-test-bridge/tests/bench_encode_cpp_vs_rust.rs`

Package: `draco-cpp-test-bridge`

Purpose: in-process encode benchmark, C++ bridge vs Rust, without external
process startup cost. Same synthetic grid family as the decode test above, at
two sizes.

```sh
cargo test --manifest-path crates/Cargo.toml -p draco-cpp-test-bridge --test bench_encode_cpp_vs_rust --release -- --nocapture
```

Measured 2026-12-22 at `ab401149` on one logical CPU of a Ryzen AI 7 350 against stock C++ Draco 1.5.9 Release.

Synthetic grids, median of alternating rounds, C++/Rust; a ratio's range is the middle half of the rounds' own ratios:

| grid | faces | @0 | @1 | @5 | @10 |
| --- | ---: | ---: | ---: | ---: | ---: |
| 50x50 | 4,802 | `1.66x [1.62..1.72]` | `1.70x [1.64..1.83]` | `1.99x [1.90..2.09]` | `3.31x [3.26..3.38]` |
| 100x100 | 19,602 | `1.73x [1.68..1.77]` | `1.75x [1.70..1.81]` | `2.24x [2.17..2.37]` | `3.40x [3.33..3.41]` |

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

Measured 2026-12-22 at `ab401149` on one logical CPU of a Ryzen AI 7 350 against stock C++ Draco 1.5.9 Release.

Both tests of the harness, median of alternating rounds, C++/Rust; a ratio's range is the middle half of the rounds' own ratios:

| mesh | operation | @0 | @1 | @2 | @3 | @4 | @5 | @6 | @7 | @8 | @9 | @10 |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| grid 100x100 | encode | `1.69x [1.68..1.70]` | `1.70x [1.68..1.73]` | `1.88x [1.81..1.94]` | `1.95x [1.76..2.01]` | `1.99x [1.89..2.03]` | `2.20x [2.16..2.34]` | `2.28x [2.23..2.33]` | `2.27x [2.19..2.45]` | `2.37x [2.30..2.51]` | `2.31x [2.17..2.47]` | `3.48x [3.37..3.59]` |
| grid 100x100 | decode | `1.26x [1.24..1.29]` | `1.24x [1.20..1.27]` | `1.39x [1.32..1.44]` | `1.41x [1.35..1.45]` | `1.46x [1.37..1.57]` | `1.44x [1.35..1.53]` | `1.34x [1.32..1.47]` | `1.49x [1.36..1.55]` | `1.48x [1.42..1.65]` | `1.51x [1.43..1.59]` | `2.05x [2.00..2.17]` |
| sphere 24x48 | encode | `1.90x [1.86..1.95]` | `1.92x [1.79..1.96]` | `2.13x [2.04..2.20]` | `2.11x [2.06..2.22]` | `2.11x [2.06..2.18]` | `2.33x [2.28..2.37]` | `2.31x [2.29..2.37]` | `2.33x [2.29..2.38]` | `2.41x [2.33..2.45]` | `2.39x [2.34..2.44]` | `2.83x [2.80..2.90]` |
| sphere 24x48 | decode | `1.29x [1.25..1.32]` | `1.31x [1.30..1.33]` | `1.42x [1.38..1.45]` | `1.41x [1.40..1.42]` | `1.40x [1.37..1.42]` | `1.44x [1.44..1.45]` | `1.45x [1.44..1.46]` | `1.46x [1.42..1.46]` | `1.53x [1.49..1.54]` | `1.54x [1.54..1.55]` | `1.88x [1.88..1.88]` |
| cube subdiv20 | encode | `1.78x [1.73..1.83]` | `1.75x [1.71..1.82]` | `2.07x [2.01..2.14]` | `2.20x [2.02..2.26]` | `1.96x [1.79..2.22]` | `2.23x [2.18..2.82]` | `2.26x [2.09..2.35]` | `2.16x [1.67..2.41]` | `2.38x [2.30..2.61]` | `2.38x [2.34..2.65]` | `3.63x [3.59..3.67]` |
| cube subdiv20 | decode | `1.32x [1.30..1.35]` | `1.42x [1.35..1.50]` | `1.56x [1.51..1.58]` | `1.57x [1.53..1.68]` | `1.52x [1.46..2.06]` | `1.51x [1.45..1.60]` | `1.51x [1.45..1.67]` | `1.47x [1.30..1.51]` | `1.65x [1.57..1.86]` | `1.62x [1.58..1.78]` | `2.03x [1.97..2.17]` |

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
Chromium. Measured 2026-10-10 at `c443d97f`, not repeated since. Medians, two
runs; the same-source control is within 3%:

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

Measured 2026-12-22 at `ab401149` on one logical CPU, rustc 1.100.0.

Best of seven rounds, microseconds per round, our time over the reference's: below `1x` is faster than the reference.

| ETC1S | ours | reference | ratio |
| --- | ---: | ---: | ---: |
| Rgba8 | `12,372.0` | `16,805.7` | `0.74x` |
| Bc1 | `8,569.0` | `12,647.6` | `0.68x` |
| Bc3 | `10,481.8` | `13,883.6` | `0.75x` |
| Bc4 | `8,246.8` | `12,953.7` | `0.64x` |
| Bc5 | `10,289.7` | `14,383.7` | `0.72x` |
| Etc1 | `6,488.0` | `11,979.7` | `0.54x` |
| Etc2 | `8,481.0` | `13,301.1` | `0.64x` |
| EacR11 | `7,664.5` | `12,524.8` | `0.61x` |
| EacRg11 | `9,397.6` | `13,787.8` | `0.68x` |
| Astc | `12,897.6` | `15,699.7` | `0.82x` |
| all targets | `94,888.0` | `137,967.4` | `0.69x` |

| UASTC | ours | reference | ratio |
| --- | ---: | ---: | ---: |
| Rgba8 | `2,986.3` | `3,736.2` | `0.80x` |
| Bc4 | `1,852.4` | `2,093.6` | `0.88x` |
| Bc5 | `2,393.2` | `2,666.5` | `0.90x` |
| Bc7 | `7,135.2` | `7,484.7` | `0.95x` |
| Etc1 | `2,758.3` | `3,117.5` | `0.88x` |
| Etc2 | `3,421.6` | `4,026.1` | `0.85x` |
| EacR11 | `2,539.6` | `4,605.7` | `0.55x` |
| EacRg11 | `3,296.8` | `5,673.9` | `0.58x` |
| Astc | `2,071.6` | `2,496.4` | `0.83x` |
| all targets | `28,455.0` | `35,900.6` | `0.79x` |

Both codecs: `123,343.0` against `173,868.0`, `0.71x`.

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

Measured 2026-12-22 at `ab401149` on one logical CPU.

Best of seven rounds, microseconds, our time over C zstd's.

| fixture | bytes out | ours | C zstd | ratio |
| --- | ---: | ---: | ---: | ---: |
| 2d_rgba8.ktx2 | 1,398,100 | `1,286.0` | `342.4` | `3.76x` |
| 2d_uastc.ktx2 | 349,552 | `292.3` | `102.3` | `2.86x` |
| sample_uastc_zstd.ktx2 | 1,392,000 | `799.4` | `325.8` | `2.45x` |
| uastc_alpha_v250.ktx2 | 87,408 | `47.2` | `29.3` | `1.61x` |
| all | 3,227,060 | `2,425.0` | `799.8` | `3.03x` |

The decoder is `ruzstd`; optimization history remains in `PERFORMANCE-LOG.md`.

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

