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
<!-- readme-figures: draco-core 2.8.0 vs C++ Draco 1.5.9, MSVC -->

The two tables below compare `2a4bf2ae` with stock C++ Draco 1.5.9 on
2026-12-27, Windows x64, Ryzen AI 7 350, logical CPU 0. Ratios above 1x favor
Rust. With the reference paths set as above, run the following to reproduce the
sweep, named models and point-cloud matrix.

```sh
cargo run --release --manifest-path tools/perf-suite/Cargo.toml -- \
  --only seeded_sweep,model_matrix,point_cloud_matrix
```

These two, Large Sequential Meshes, Real Models and Small Meshes were taken that
day in three rounds each; every other table names its own date. The laptop had
background programs running, and both sides took longer than on 2026-12-22, so
read the ratios and not the times.

### Synthetic meshes

The sweep covers 12 position-only meshes across four families. Times
are microseconds per 1,000 faces. Each column takes the median over
meshes in each run, then the median of three runs, the ratios too.

| Speed | Encode C++ / Rust | Encode | Decode C++ / Rust | Decode |
| ---: | ---: | ---: | ---: | ---: |
| 0 | `608.9` / `338.2` | `1.80x` | `131.8` / `94.6` | `1.39x` |
| 1 | `861.0` / `450.2` | `1.91x` | `124.5` / `85.8` | `1.44x` |
| 2 | `325.2` / `153.6` | `2.16x` | `101.7` / `57.2` | `1.78x` |
| 3 | `326.4` / `148.8` | `2.19x` | `90.9` / `56.8` | `1.61x` |
| 4 | `324.5` / `146.2` | `2.23x` | `90.9` / `57.2` | `1.57x` |
| 5 | `288.6` / `121.9` | `2.35x` | `73.6` / `47.0` | `1.57x` |
| 6 | `282.7` / `117.1` | `2.40x` | `74.3` / `46.4` | `1.60x` |
| 7 | `289.3` / `120.9` | `2.42x` | `73.6` / `47.0` | `1.66x` |
| 8 | `271.4` / `109.6` | `2.48x` | `63.8` / `40.4` | `1.58x` |
| 9 | `270.5` / `106.5` | `2.52x` | `65.2` / `41.2` | `1.56x` |
| 10 | `77.9` / `26.4` | `2.90x` | `28.3` / `13.9` | `2.02x` |

Across speeds, Rust encoded 1.80-2.90x and decoded 1.39-2.02x as fast
as C++; speed 10 had the largest median advantage on both paths.

The speed 10 row holds for C++ built with MSVC. Against gcc the encode advantage
is about half of it: see [What The C++ Compiler Changes](#what-the-c-compiler-changes).

### What The C++ Compiler Changes

The native C++ Draco ratios here are against a build made with MSVC in Draco's
ordinary CMake Release configuration (`/O2 /Ob2 /DNDEBUG`, cl 19.44). At speed
10 the ratio depends strongly on that choice. The same sources, C++/Rust, measured 2026-12-27:

| speed 10 | laptop, MSVC | laptop, gcc 15.2 (WSL) | cloud Xeon, gcc 13.3 | cloud Xeon, clang 18 |
| --- | ---: | ---: | ---: | ---: |
| synthetic meshes, encode | `2.90x` | `1.67x` | `1.69x` | `2.35x` |
| synthetic meshes, decode | `2.02x` | `1.95x` | `3.07x` | `1.74x` |
| large sequential, encode | `4.52-4.85x` | `3.21-3.53x` | `1.78-2.57x` | `2.24-3.18x` |

At speeds 0-9 the sweep reads `1.80-2.52x` encode and `1.39-1.78x` decode with
MSVC on the laptop, `1.46-1.89x` and `1.06-1.26x` with gcc there. The MSVC
column is from the 2.8.0 code (`2a4bf2ae`); the other columns are from slightly
earlier builds of the same cycle, so compare across columns with that in mind.
The causes are in the
[log](PERFORMANCE-LOG.md#what-the-c-compiler-does-to-speed-10).

### Point clouds

The [point-cloud matrix](#point-clouds-both-operations-one-process)
uses eight generated clouds with 14-bit positions. Times are median
microseconds per 1,000 points across the clouds. Speedups divide the
C++ median by the Rust median.

| Coder | Encode C++ / Rust | Encode | Decode C++ / Rust | Decode |
| --- | ---: | ---: | ---: | ---: |
| sequential @5 | `234.6` / `67.7` | `3.47x` | `108.4` / `33.5` | `3.24x` |
| kd-tree @0 | `386.5` / `133.9` | `2.89x` | `116.2` / `48.5` | `2.40x` |
| kd-tree @5 | `308.3` / `120.5` | `2.56x` | `124.2` / `48.3` | `2.57x` |
| kd-tree @8 | `304.2` / `120.3` | `2.53x` | `116.3` / `51.9` | `2.24x` |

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

Measured 2026-12-27 at `2a4bf2ae` on one logical CPU of a Ryzen AI 7 350 against stock C++ Draco 1.5.9 Release.
All 32 outputs matched byte for byte.

Every cell, microseconds: the median of three runs of the harness, with the lowest and highest run beside it.

| shape | attributes | coder | points | bytes | C++ encode | Rust encode |  | C++ decode | Rust decode |  |
| --- | --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| surface | position | sequential @5 | 20,000 | 105,304 | `2,940.2 [2,922.1..3,054.4]` | `1,125.0 [1,105.1..1,197.6]` | `2.62x [2.58..2.67]` | `1,149.9 [1,143.4..1,174.2]` | `266.0 [262.9..271.6]` | `4.30x [4.30..4.45]` |
| surface | position | kd-tree @0 | 20,000 | 64,991 | `5,203.0 [4,458.8..5,248.7]` | `2,133.4 [1,830.1..2,146.8]` | `2.42x [2.41..2.46]` | `2,125.0 [1,504.3..2,237.1]` | `805.3 [586.9..859.3]` | `2.57x [2.53..2.66]` |
| surface | position | kd-tree @5 | 20,000 | 64,117 | `5,124.0 [3,827.8..5,150.4]` | `2,232.0 [1,572.6..2,259.1]` | `2.33x [2.32..2.44]` | `2,154.6 [1,622.1..2,242.8]` | `757.6 [562.2..841.2]` | `2.82x [2.78..2.89]` |
| surface | position | kd-tree @8 | 20,000 | 64,023 | `5,008.8 [3,709.4..5,210.9]` | `2,150.5 [1,591.0..2,283.5]` | `2.32x [2.28..2.34]` | `1,982.7 [1,447.2..2,021.1]` | `777.3 [567.3..784.4]` | `2.51x [2.49..2.56]` |
| surface | position | sequential @5 | 200,000 | 1,052,566 | `39,383.6 [27,560.4..39,860.4]` | `10,930.9 [8,337.7..11,146.6]` | `3.53x [3.30..3.64]` | `17,517.3 [12,415.0..17,903.1]` | `4,708.4 [3,547.3..4,808.6]` | `3.54x [3.50..3.75]` |
| surface | position | kd-tree @0 | 200,000 | 531,732 | `66,772.4 [49,498.0..69,042.2]` | `26,392.7 [19,716.0..26,556.0]` | `2.49x [2.48..2.50]` | `22,928.6 [16,307.4..22,992.6]` | `10,826.8 [7,549.2..11,149.7]` | `2.15x [2.14..2.17]` |
| surface | position | kd-tree @5 | 200,000 | 516,892 | `55,173.0 [41,608.9..58,810.7]` | `22,354.9 [16,622.4..24,300.8]` | `2.48x [2.47..2.51]` | `22,156.2 [16,715.7..24,127.9]` | `9,223.5 [7,040.2..10,160.9]` | `2.37x [2.35..2.40]` |
| surface | position | kd-tree @8 | 200,000 | 516,905 | `57,096.2 [40,534.7..58,111.5]` | `23,733.6 [17,008.1..23,852.5]` | `2.38x [2.38..2.41]` | `21,205.2 [15,080.4..21,304.3]` | `10,074.4 [7,131.4..10,590.2]` | `2.10x [2.09..2.11]` |
| surface | pos+rgb | sequential @5 | 20,000 | 165,156 | `5,447.6 [4,012.3..5,509.1]` | `1,688.6 [1,223.6..1,743.5]` | `3.22x [3.21..3.29]` | `2,583.6 [1,840.3..2,691.6]` | `868.8 [655.6..963.2]` | `2.81x [2.77..2.98]` |
| surface | pos+rgb | kd-tree @0 | 20,000 | 109,814 | `9,511.1 [6,931.4..9,929.0]` | `3,081.3 [2,245.2..3,086.4]` | `3.13x [3.10..3.15]` | `2,833.9 [2,087.6..3,077.1]` | `1,109.8 [779.8..1,174.6]` | `2.67x [2.60..2.67]` |
| surface | pos+rgb | kd-tree @5 | 20,000 | 129,850 | `7,464.6 [5,671.0..7,876.5]` | `3,091.5 [2,298.6..3,162.6]` | `2.45x [2.42..2.46]` | `3,291.0 [2,542.8..3,604.1]` | `1,247.1 [950.2..1,285.7]` | `2.68x [2.66..2.75]` |
| surface | pos+rgb | kd-tree @8 | 20,000 | 130,724 | `7,652.9 [5,483.0..7,851.1]` | `3,191.8 [2,253.5..3,233.1]` | `2.43x [2.41..2.45]` | `3,096.9 [2,314.5..3,236.1]` | `1,301.0 [961.4..1,419.1]` | `2.37x [2.29..2.40]` |
| surface | pos+rgb | sequential @5 | 200,000 | 1,648,801 | `56,501.4 [41,350.9..58,705.9]` | `17,767.5 [13,093.6..18,423.4]` | `3.14x [3.12..3.16]` | `26,531.6 [19,820.8..27,162.5]` | `10,288.5 [7,918.6..10,297.1]` | `2.54x [2.50..2.55]` |
| surface | pos+rgb | kd-tree @0 | 200,000 | 942,830 | `112,602.4 [78,157.6..113,941.7]` | `35,827.7 [25,762.6..36,662.7]` | `3.04x [3.01..3.13]` | `31,045.8 [22,540.8..31,859.5]` | `14,257.7 [10,502.7..14,274.7]` | `2.18x [2.15..2.23]` |
| surface | pos+rgb | kd-tree @5 | 200,000 | 1,057,912 | `81,128.8 [59,775.3..85,258.8]` | `32,731.2 [23,582.2..33,060.7]` | `2.52x [2.46..2.54]` | `36,622.7 [25,503.7..37,011.6]` | `16,255.3 [11,458.7..16,552.3]` | `2.22x [2.14..2.30]` |
| surface | pos+rgb | kd-tree @8 | 200,000 | 1,065,914 | `81,181.5 [59,043.6..83,724.8]` | `32,106.7 [23,863.3..33,941.4]` | `2.48x [2.40..2.51]` | `34,304.3 [24,005.7..35,076.8]` | `16,560.6 [11,957.5..17,117.4]` | `2.04x [2.01..2.06]` |
| volume | position | sequential @5 | 20,000 | 105,548 | `3,839.6 [2,919.0..3,917.8]` | `1,066.9 [821.7..1,079.1]` | `3.58x [3.54..3.60]` | `1,599.9 [1,225.5..1,662.5]` | `344.5 [262.2..346.2]` | `4.70x [4.67..4.70]` |
| volume | position | kd-tree @0 | 20,000 | 74,624 | `5,105.8 [3,793.5..5,326.9]` | `2,002.1 [1,459.0..2,059.4]` | `2.61x [2.58..2.64]` | `1,586.2 [1,142.0..1,622.0]` | `544.2 [398.4..576.4]` | `2.82x [2.80..2.90]` |
| volume | position | kd-tree @5 | 20,000 | 74,412 | `4,949.8 [3,390.8..5,011.6]` | `1,838.0 [1,294.0..1,925.2]` | `2.61x [2.54..2.63]` | `1,657.8 [1,264.8..1,769.9]` | `543.1 [413.1..550.9]` | `3.08x [3.06..3.09]` |
| volume | position | kd-tree @8 | 20,000 | 74,477 | `4,397.6 [3,334.1..4,937.5]` | `1,756.8 [1,338.2..1,890.2]` | `2.50x [2.49..2.64]` | `1,563.8 [1,148.3..1,632.2]` | `574.2 [422.9..601.3]` | `2.68x [2.62..2.75]` |
| volume | position | sequential @5 | 200,000 | 1,054,902 | `37,782.4 [29,025.4..40,340.7]` | `10,258.9 [8,122.5..11,437.3]` | `3.65x [3.52..3.67]` | `17,106.6 [12,636.7..18,046.7]` | `4,647.9 [3,397.7..4,750.8]` | `3.70x [3.63..3.74]` |
| volume | position | kd-tree @0 | 200,000 | 661,221 | `59,719.0 [42,758.0..60,229.0]` | `22,968.5 [16,125.4..23,858.2]` | `2.65x [2.52..2.69]` | `16,607.8 [12,202.2..16,671.8]` | `7,783.0 [5,703.2..7,814.9]` | `2.14x [2.08..2.15]` |
| volume | position | kd-tree @5 | 200,000 | 659,092 | `51,828.6 [37,837.8..53,488.3]` | `20,469.5 [14,372.0..20,549.3]` | `2.61x [2.58..2.63]` | `17,696.9 [13,397.5..18,847.0]` | `7,234.6 [5,703.4..7,909.6]` | `2.36x [2.34..2.46]` |
| volume | position | kd-tree @8 | 200,000 | 660,939 | `49,390.1 [37,372.6..53,114.9]` | `19,783.6 [14,766.2..20,118.3]` | `2.53x [2.48..2.54]` | `16,157.9 [12,236.5..16,642.0]` | `7,502.7 [5,738.1..7,559.8]` | `2.14x [2.12..2.20]` |
| volume | pos+rgb | sequential @5 | 20,000 | 165,781 | `5,633.2 [4,225.3..5,811.5]` | `1,602.9 [1,241.0..1,631.4]` | `3.53x [3.41..3.57]` | `2,646.2 [1,934.8..2,665.4]` | `870.1 [631.9..875.3]` | `3.06x [3.02..3.08]` |
| volume | pos+rgb | kd-tree @0 | 20,000 | 121,977 | `8,784.3 [6,164.8..8,852.5]` | `2,717.9 [1,887.5..2,800.8]` | `3.28x [3.15..3.30]` | `2,354.9 [1,747.7..2,436.4]` | `824.0 [612.3..861.7]` | `2.86x [2.80..2.87]` |
| volume | pos+rgb | kd-tree @5 | 20,000 | 152,864 | `6,816.2 [4,849.1..6,938.5]` | `2,390.0 [1,813.1..2,626.2]` | `2.71x [2.67..2.92]` | `2,752.2 [1,938.7..2,773.7]` | `939.2 [686.7..1,008.1]` | `2.82x [2.78..2.83]` |
| volume | pos+rgb | kd-tree @8 | 20,000 | 152,998 | `6,456.8 [4,713.7..6,656.8]` | `2,440.6 [1,794.8..2,592.1]` | `2.65x [2.63..2.65]` | `2,520.1 [1,931.6..2,793.4]` | `1,020.0 [740.0..1,068.6]` | `2.48x [2.45..2.59]` |
| volume | pos+rgb | sequential @5 | 200,000 | 1,654,823 | `57,299.5 [43,960.0..61,255.2]` | `16,420.7 [12,917.0..17,921.1]` | `3.42x [3.30..3.49]` | `28,444.3 [20,488.3..29,688.2]` | `10,124.4 [7,704.5..11,295.8]` | `2.68x [2.65..2.79]` |
| volume | pos+rgb | kd-tree @0 | 200,000 | 1,094,476 | `99,693.8 [69,134.1..101,823.3]` | `28,777.1 [21,190.9..30,851.2]` | `3.33x [3.26..3.39]` | `24,971.3 [18,088.7..26,785.7]` | `11,097.5 [8,406.0..12,405.1]` | `2.16x [2.15..2.20]` |
| volume | pos+rgb | kd-tree @5 | 200,000 | 1,360,983 | `70,154.9 [53,279.5..75,531.2]` | `26,443.5 [19,922.8..26,755.7]` | `2.67x [2.65..2.87]` | `28,153.6 [20,258.9..28,929.8]` | `13,464.2 [9,442.2..13,865.5]` | `2.13x [2.11..2.16]` |
| volume | pos+rgb | kd-tree @8 | 200,000 | 1,363,086 | `70,240.5 [52,266.5..71,696.8]` | `26,807.6 [19,718.9..27,226.4]` | `2.65x [2.58..2.68]` | `27,700.0 [19,392.3..28,095.9]` | `14,114.8 [9,638.3..14,334.1]` | `2.00x [1.95..2.05]` |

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

Measured 2026-12-27 at `2a4bf2ae` on one logical CPU of a Ryzen AI 7 350 against stock C++ Draco 1.5.9 Release.
The output sizes matched C++ on all grids.

**These ratios are for C++ built with MSVC.** Against gcc 15 on the same laptop
the encode reads `3.21-3.53x` and the decode `1.61-1.93x`: see
[What The C++ Compiler Changes](#what-the-c-compiler-changes).

`model_matrix --table=large_sequential`, generated grids at speed 10, microseconds: the median of three runs with the lowest and highest beside it, 10-bit positions.

| mesh | points | faces | C++ encode | Rust encode |  | C++ decode | Rust decode |  |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| grid257 | 66,049 | 131,072 | `13,253.8 [13,234.0..13,336.0]` | `2,909.4 [2,866.2..2,926.8]` | `4.54x [4.51..4.68]` | `4,802.0 [4,743.9..4,805.3]` | `2,068.0 [2,043.3..2,074.4]` | `2.33x [2.31..2.33]` |
| grid600 | 360,000 | 717,602 | `110,420.9 [106,615.1..112,437.0]` | `23,989.1 [23,855.7..24,462.2]` | `4.52x [4.41..4.59]` | `38,488.8 [38,350.0..40,386.8]` | `16,837.5 [16,511.3..16,958.4]` | `2.30x [2.29..2.33]` |
| grid1200 | 1,440,000 | 2,875,202 | `435,337.2 [430,715.8..457,194.1]` | `90,954.9 [90,472.3..93,853.7]` | `4.85x [4.79..4.89]` | `147,896.6 [143,554.0..150,882.0]` | `67,503.5 [65,817.1..67,679.2]` | `2.20x [2.14..2.22]` |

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

Measured 2026-12-27 at `2a4bf2ae` on one logical CPU of a Ryzen AI 7 350 against stock C++
Draco 1.5.9 Release.

The median of three runs, with the lowest and highest run beside it. Each run
is itself the median of alternating rounds.

Encode, C++/Rust:

| model | faces | @0 | @1 | @2 | @3 | @4 | @5 | @6 | @7 | @8 | @9 | @10 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Stanford bunny | 69,451 | `1.56x [1.55..1.58]` | `1.59x [1.59..1.67]` | `1.55x [1.52..1.64]` | `1.55x [1.52..1.59]` | `1.49x [1.36..1.66]` | `1.80x [1.70..1.83]` | `1.82x [1.73..1.85]` | `1.77x [1.72..1.81]` | `1.79x [1.66..1.94]` | `1.96x [1.67..1.98]` | `3.28x [3.23..3.35]` |
| bunny (drc) | 69,451 | `1.75x [1.71..1.76]` | `1.82x [1.78..1.92]` | `2.03x [2.02..2.09]` | `2.06x [2.03..2.16]` | `2.02x [1.98..2.10]` | `2.11x [2.01..2.16]` | `1.76x [1.76..1.85]` | `1.75x [1.69..1.92]` | `1.83x [1.66..1.88]` | `1.91x [1.90..2.06]` | `3.21x [2.94..3.51]` |
| car | 1,744 | `1.79x [1.79..1.84]` | `1.77x [1.73..1.89]` | `1.99x [1.78..2.16]` | `2.10x [1.78..2.16]` | `2.00x [1.93..2.11]` | `2.21x [1.98..2.22]` | `1.77x [1.74..1.78]` | `1.74x [1.61..1.93]` | `1.80x [1.77..1.81]` | `1.75x [1.64..2.12]` | `2.73x [2.51..2.93]` |
| lamp | 12,082 | `1.76x [1.76..1.81]` | `1.77x [1.75..1.80]` | `1.86x [1.82..1.89]` | `1.72x [1.70..1.82]` | `1.91x [1.83..2.01]` | `1.94x [1.89..2.04]` | `2.08x [2.05..2.18]` | `2.14x [2.03..2.20]` | `2.26x [2.18..2.26]` | `2.13x [2.08..2.35]` | `2.87x [2.83..3.09]` |

Decode, C++/Rust:

| model | faces | @0 | @1 | @2 | @3 | @4 | @5 | @6 | @7 | @8 | @9 | @10 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Stanford bunny | 69,451 | `1.30x [1.29..1.39]` | `1.33x [1.32..1.36]` | `1.36x [1.32..1.58]` | `1.90x [1.49..2.46]` | `1.60x [1.53..2.05]` | `1.59x [1.57..1.72]` | `1.52x [1.44..1.54]` | `1.67x [1.51..1.80]` | `1.49x [1.29..1.62]` | `1.49x [1.45..1.64]` | `3.09x [2.83..3.21]` |
| bunny (drc) | 69,451 | `1.33x [1.29..1.42]` | `1.43x [1.32..1.50]` | `1.62x [1.57..1.65]` | `1.68x [1.59..1.70]` | `1.60x [1.52..1.61]` | `1.60x [1.60..1.72]` | `1.75x [1.70..1.89]` | `1.71x [1.67..1.72]` | `1.70x [1.66..1.76]` | `1.69x [1.69..1.75]` | `3.57x [3.21..3.68]` |
| car | 1,744 | `1.66x [1.61..2.06]` | `1.74x [1.38..2.03]` | `1.90x [1.68..2.24]` | `1.93x [1.54..2.20]` | `2.21x [2.05..2.27]` | `2.27x [2.04..2.30]` | `2.52x [2.46..2.53]` | `2.49x [2.39..2.59]` | `2.10x [2.08..2.15]` | `2.17x [2.15..2.21]` | `2.27x [2.20..2.55]` |
| lamp | 12,082 | `1.28x [1.22..1.30]` | `1.44x [1.43..1.47]` | `1.50x [1.41..1.65]` | `1.56x [1.48..1.58]` | `1.46x [1.44..1.52]` | `1.49x [1.48..1.57]` | `1.98x [1.96..2.09]` | `1.97x [1.89..2.43]` | `1.91x [1.82..2.01]` | `2.01x [1.98..2.03]` | `2.58x [2.54..2.60]` |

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

Measured 2026-12-27 at `2a4bf2ae` on one logical CPU of a Ryzen AI 7 350, Windows,
against stock C++ Draco 1.5.9 Release built with MSVC. Each cell is the median ratio
of three runs; the tables give the lowest and highest cell over speeds 0, 1, 5, 7 and 10. Position only:

| faces | encode, 8 bits | encode, 11 bits | encode, 14 bits | encode, 16 bits | decode, all bits |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 8 | `1.63-2.16x` | `1.85-2.64x` | `3.01-5.35x` | `7.36-15.98x` | `1.68-2.26x` |
| 32 | `1.80-2.16x` | `1.92-2.46x` | `2.72-5.58x` | `6.58-13.17x` | `1.78-2.60x` |
| 98 | `1.69-2.42x` | `1.60-2.46x` | `2.59-3.59x` | `6.15-8.56x` | `1.54-2.85x` |
| 242 | `1.75-2.62x` | `1.78-3.01x` | `1.93-11.67x` | `3.01-4.38x` | `1.40-3.13x` |
| 392 | `1.74-2.81x` | `1.83-2.83x` | `1.64-5.81x` | `2.52-22.90x` | `1.32-4.12x` |
| 722 | `1.83-2.78x` | `1.86-2.97x` | `2.13-4.00x` | `2.20-11.47x` | `1.32-3.07x` |

Past the medians, the lowest ratio any cell read in any of the three runs was
`1.16x` on encode (242 faces, 8 bits, speed 0, median `1.75x`) and `1.22x` on
decode (722 faces, 8 bits, speed 0, median `1.32x`).

With normals and texture coordinates, by position/normal/texture bits:

| faces | encode, 11/8/10 | encode, 14/10/12 | encode, 16/12/14 | decode, all bits |
| ---: | ---: | ---: | ---: | ---: |
| 8 | `1.59-2.12x` | `2.34-3.71x` | `5.36-9.62x` | `2.12-2.42x` |
| 32 | `1.81-2.39x` | `2.19-3.07x` | `3.61-6.73x` | `2.03-2.54x` |
| 98 | `1.76-2.04x` | `2.03-2.85x` | `3.96-6.21x` | `1.89-3.24x` |
| 242 | `1.84-2.35x` | `1.75-4.96x` | `2.61-3.85x` | `1.80-2.72x` |
| 392 | `1.76-2.42x` | `1.93-3.56x` | `2.30-11.15x` | `1.64-3.24x` |
| 722 | `1.92-2.44x` | `2.15-3.02x` | `2.14-6.29x` | `1.74-2.45x` |

The lowest single reading there was `1.50x` on encode and `1.47x` on decode.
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

