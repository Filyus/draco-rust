<!-- readme-figures: header -->
<p align="center">
  <img src=".github/assets/readme-header.svg" width="100%" alt="draco-rust: 3D geometry compression in pure Rust. draco-core 2.8.0 encodes and decodes at 1.1 to 4.8 times the speed of C++ Draco 1.5.9 built with MSVC.">
</p>
<!-- /readme-figures -->

<p align="center">
  <a href="https://github.com/Filyus/draco-rust/actions/workflows/ci.yml"><img src="https://github.com/Filyus/draco-rust/actions/workflows/ci.yml/badge.svg" alt="Rust CI"></a>
  <a href="https://github.com/Filyus/draco-rust/actions/workflows/fuzz.yml"><img src="https://github.com/Filyus/draco-rust/actions/workflows/fuzz.yml/badge.svg?event=push" alt="Fuzz"></a>
  <a href="https://crates.io/crates/draco-core"><img src="https://img.shields.io/crates/v/draco-core.svg?label=draco-core" alt="draco-core on crates.io"></a>
  <a href="https://www.npmjs.com/package/@draco-rust/decoder"><img src="https://img.shields.io/npm/v/%40draco-rust%2Fdecoder?label=npm" alt="@draco-rust/decoder on npm"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-Apache--2.0-blue.svg" alt="License: Apache-2.0"></a>
</p>

<p align="center">
  <b>Draco geometry compression in pure Rust</b>, with the file formats and glTF scene handling around it.<br>
  Bitstream-compatible, no C++ linked.
</p>

<p align="center">
  <a href="https://filyus.github.io/draco-rust/">Live demo</a> ·
  <a href="#getting-started">Getting started</a> ·
  <a href="#crates">Crates</a> ·
  <a href="#javascript-and-webassembly">npm</a> ·
  <a href="PERFORMANCE.md">Performance</a>
</p>

Compatibility is a property of the implementation, checked against reference
fixtures and the upstream binaries themselves. This project is independent and
is not an official Google Draco release.

## Performance

<!-- readme-figures: speed -->
<picture>
  <source media="(prefers-color-scheme: dark)" srcset=".github/assets/speed-dark.svg">
  <img src=".github/assets/speed-light.svg" width="100%" alt="Speed of draco-core 2.8.0 relative to C++ Draco 1.5.9 built with MSVC, encode and decode. Single thread, Ryzen AI 7 350, Windows x64. Real models, speeds 0 to 9: 1.4 to 2.2 and 1.2 to 2.5 times. Real models, speed 10: 2.7 to 3.2 and 2.2 to 3.5 times. Small meshes: 1.1 to 3.0 and 1.2 to 4.1 times. Synthetic meshes: 1.8 to 2.9 and 1.3 to 2.0 times. Point clouds: 2.3 to 3.6 and 2.0 to 4.7 times. Large sequential meshes: 4.5 to 4.8 and 2.2 to 2.3 times.">
</picture>

Faster than C++ Draco on real models, point clouds and both small and synthetic
meshes. The gain depends on the mesh and the speed setting: a real model at
speeds 0–9 typically encodes about 1.8x and decodes about 1.7x as fast. Against
a gcc build the lead is smaller: synthetic meshes encode 1.46–1.89x and decode
1.06–1.26x as fast at speeds 0–9; large sequential meshes encode 3.21–3.53x as
fast.
<!-- /readme-figures -->

In the browser, a warm `@draco-rust/decoder` decodes 1.3–2.0x as fast as
three.js's `DRACOLoader`. The first model, loader start included, takes about as
long with either (1.03–1.10x).

- [`PERFORMANCE.md`](PERFORMANCE.md) — full tables, methodology and how to
  benchmark and profile decode and encode.
- [`PGO.md`](PGO.md) — profile-guided optimisation: how it relates to a source
  library, the two-pass build, training-corpus guidance, expected benefit and
  the WASM-target tradeoff.
- [`TRICKS.md`](TRICKS.md) — dated, code-level optimization techniques found in
  this repo, each with a real before/after snippet, including what was measured
  and rejected.

## Why draco-rust

- **Built for untrusted input** — typed errors, caller-set decode limits, fuzzed
  on code changes and every night.
- **Runs everywhere** — native Rust, browser and Node through WebAssembly.
- **Whole scenes** — glTF and FBX with materials, skins, morph targets and
  animation.

## Try it in a browser

**[Draco 3D Studio](https://filyus.github.io/draco-rust/)** — a converter and
viewer for the crates below, running at `filyus.github.io/draco-rust`. No
upload, no server: the WASM modules do the work in the page; the files never
leave the machine.

Open an OBJ, PLY, STL, DRC, FBX or glTF/GLB asset and it reports what the file
actually contains — hierarchy, materials, skins, morph targets, animation clips —
renders it and exports any of them back out, with Draco compression optional
along the way.

Converting between formats loses things. The
[per-format conversion rules](web/README.md#source-neutral-scene-conversion)
say which: what survives an FBX to glTF trip, what has no equivalent to survive
into and where the viewer's limits are narrower than the exporter's.

## Crates

### [`draco-core`](crates/draco-core)

[![crates.io](https://img.shields.io/crates/v/draco-core.svg)](https://crates.io/crates/draco-core)
[![docs.rs](https://docs.rs/draco-core/badge.svg)](https://docs.rs/draco-core)

The codec: Draco bitstream encode and decode for triangle meshes and point
clouds plus the geometry model everything else speaks.

### [`draco-io`](crates/draco-io)

[![crates.io](https://img.shields.io/crates/v/draco-io.svg)](https://crates.io/crates/draco-io)
[![docs.rs](https://docs.rs/draco-io/badge.svg)](https://docs.rs/draco-io)

Formats: OBJ, PLY, STL, binary and ASCII FBX. Each carries geometry in its own
encoding, so nothing here touches the Draco codec.

### [`draco-gltf`](crates/draco-gltf)

[![crates.io](https://img.shields.io/crates/v/draco-gltf.svg)](https://crates.io/crates/draco-gltf)
[![docs.rs](https://docs.rs/draco-gltf/badge.svg)](https://docs.rs/draco-gltf)

Whole glTF 2.0 and pinned 2.1-draft documents, losslessly: typed scene views,
packed-geometry read/write, document-preserving Draco compression, GLB v2/v3,
plus the strict GLB/container parser, resource policy and accessor contracts
underneath them.

Anything glTF depends on this crate alone. glTF is the one format in the
workspace that embeds a Draco bitstream, so it is also the only place where a
file format meets the codec; `draco-io` covers the formats that do not. The
two no longer depend on each other.

`draco-texture` (KTX2 and Basis Universal transcoding) is part of the
repository but not published.

## JavaScript and WebAssembly

The codec and the formats are also on npm, as WebAssembly modules for the
browser, bundlers and Node. Each package and subpath is a module of its own, so
an application downloads only the one it imports:

| package | what it does |
| --- | --- |
| [`@draco-rust/decoder`](https://www.npmjs.com/package/@draco-rust/decoder) | Draco decode; `./mesh`, `./point-cloud` and `./legacy` cut it to what you need |
| [`@draco-rust/encoder`](https://www.npmjs.com/package/@draco-rust/encoder) | Draco encode |
| [`@draco-rust/gltf`](https://www.npmjs.com/package/@draco-rust/gltf) | glTF and GLB, with `./validate` and `./writer` |
| [`@draco-rust/fbx`](https://www.npmjs.com/package/@draco-rust/fbx), [`obj`](https://www.npmjs.com/package/@draco-rust/obj), [`ply`](https://www.npmjs.com/package/@draco-rust/ply), [`stl`](https://www.npmjs.com/package/@draco-rust/stl) | the formats, read and write |

```sh
npm install @draco-rust/decoder
```

Or straight from jsDelivr, without a bundler:

```js
import init, { parse_drc_bytes } from "https://cdn.jsdelivr.net/npm/@draco-rust/decoder@0.6/mesh/index.js";
await init();
```

The packages share one version and are built and published from CI with npm
provenance; [`web/README.md`](web/README.md#npm-packages) says what each entry
holds.

## Getting started

```toml
[dependencies]
draco-gltf = "0.13"
```

Read a primitive, whether or not it arrived Draco-compressed:

```rust,no_run
use draco_gltf::{MeshIndex, PrimitiveIndex};

let scene = draco_gltf::import("model.glb")?;
let geometry = scene.read_primitive(PrimitiveIndex::new(MeshIndex(0), 0))?;
println!("{} vertices", geometry.vertex_count());
# Ok::<(), draco_gltf::Error>(())
```

Or stay at the format layer and convert geometry between files:

```toml
[dependencies]
draco-io = { version = "0.6", default-features = false, features = ["ply-reader", "obj-writer"] }
```

Every crate is feature-gated down to what an application actually calls, which
matters most on `wasm32`: the format readers, the writers, the codec halves and
the strict-validation passes are all separable. Each crate's README lists its
features and what they cost.

## Compatibility and status

`draco-core` is past 1.0 and its public API is covered by SemVer. Point clouds,
sequential meshes and both EdgeBreaker traversals encode and decode. Point
clouds can use several threads on request. The per-algorithm matrix lives in
[`crates/draco-core/SUPPORT_MATRIX.md`](crates/draco-core/SUPPORT_MATRIX.md).

Where this port deliberately behaves differently from C++ Draco — what the
difference is and what it means for a file — is recorded in
[`COMPATIBILITY.md`](COMPATIBILITY.md).

`draco-io` and `draco-gltf` are pre-1.0 and still move: a breaking change bumps
the minor, which is the breaking field for a `0.x` crate. Each crate keeps its
own changelog and its own release tags; the web converter keeps
[`web/CHANGELOG.md`](web/CHANGELOG.md), since its wrappers ship as release
assets rather than as crates.

Beyond `KHR_draco_mesh_compression`, glTF reading covers `EXT_meshopt_compression`.
Draco compression preserves the extensions a document carries rather than
refusing the file — including feature IDs, GPU instancing and structural
metadata.

## Safety

Decoders here are assumed to be pointed at untrusted bytes. Malformed input must
fail as a typed error rather than panic, hang, or allocate without bound. The
decode limits are the caller's to set.

- [`SECURITY.md`](SECURITY.md) — threat model, what is guaranteed and the
  resource limits a caller should enforce.
- [`FUZZING.md`](FUZZING.md) — how the decode paths are fuzzed. Targets cover
  `.drc` decode and encode, glTF import and compression, OBJ/PLY/STL and FBX
  read and round-trip, KTX2 transcode; they run as a smoke gate per push
  and as a soak every night and through ClusterFuzzLite.

## Building the converter locally

```powershell
./build.ps1 -Serve            # from web/, builds the WASM modules and serves the app
```

```sh
cd web && npm ci && bash ./build.sh --app
```

`build.sh` defaults to the lightweight release profile that the size budget is
measured against; `--app` is the converter profile, which the front-end needs.
The [web workspace guide](web/README.md) covers the module features, the
TypeScript build and the Node and Playwright suites.

## Repository layout

| Path | Contents |
|---|---|
| `crates/` | The published crates, plus `draco-texture` and the C++ test bridge. |
| `web/` | WASM wrappers, the converter front-end and its Node and Playwright suites. |
| `fuzz/`, `.clusterfuzzlite/` | Fuzz targets and the continuous fuzzing setup. |
| `testdata/`, `tools/` | Fixtures and development tooling. |

## License

Apache-2.0. See [`LICENSE`](LICENSE).
