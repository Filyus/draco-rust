# Web converter changelog

The converter and its WASM wrappers are not published to crates.io. The
converter deploys to GitHub Pages from `main`; the wrappers shipped as zipped
assets on crate releases until 2026-10-10 and now ship as `@draco-rust/*` npm
packages, all at the one version in `web/npm/VERSION`. This file records what
has changed in them; each package version has a section of its own.

## Unreleased

## [0.7.1] - 2027-01-01

- **npm wasm loading:**
  - A server that sends `application/wasm; charset=utf-8` works again. 0.7.0
    failed to load from it.
  - A `Response` given as `wasm` can serve several pools. A three.js loader
    created with one can be used again after `dispose()`.
- **npm worker pools:**
  - A worker takes several tasks at once, up to 2 MiB of input, so it keeps
    working while the page is busy. If it crashes, only the task it was
    running rejects.
  - Ignoring the promise from `preload()` no longer causes an unhandled
    rejection.
  - A page that blocks for more than 10 seconds during startup no longer loses
    healthy workers.
  - webpack and Rspack bundles no longer contain paths from the build machine.
- **npm three.js loader:**
  - Disposing the loader while `GLTFLoader` downloads a file no longer leaves
    workers running. `preload()` now does nothing on a disposed loader.
  - `setPriority()` and `setCache()` from three r187 apply to `.drc` files.
- **npm types:** `/pool` exports `ExactRequests` and `ExactOptions` for generic
  wrappers around `decode`. The decoder README shows one.
- **npm `version()`:** returns the package version instead of 0.1.0.

## [0.7.0] - 2027-01-01

- **npm worker pools:**
  - Bundling: worker URLs work in production bundles. Every package exports its
    worker scripts for the new `createWorker` option.
  - Startup: workers take tasks only once they are initialized. If they cannot
    start, tasks run on the calling thread. Set `fallback: false` to reject
    them instead. A failed wasm fetch can be retried.
  - Inputs: without `transfer`, they are copied when a task is submitted, so
    later changes do not affect queued work. Transferring a partial view copies
    just that view. Queued tasks can be cancelled before transfer.
  - Wasm location: relative strings resolve against the document. Use a file
    URL for local wasm in Node.
- **Breaking pool behavior:**
  - Invalid worker limits throw `RangeError`.
  - `preload()` starts all configured workers. Use `preload(1)` for the
    previous worker count.
  - The `preload()` promise rejects if startup fails or a lower limit stops a
    starting worker. Later tasks can still run on the calling thread by default.
- **Node versions:** every package now declares the Node versions it supports
  in `engines`: 20.16+ on 20.x, 22.3+ on 22.x or 23+.
- **Decoder three.js loader:** standalone loads preserve buffers shared by
  three's cache. glTF primitives that share a compressed buffer but request
  different attributes both decode. The creator of a shared pool controls its
  worker limit and disposal. Calling `setWorkerLimit()` to change a borrowed
  pool's limit throws. A loader that owns its pool can be reused after disposal
  and releases workers opened by late file responses.
- **Decoder API:** added `loadDecoder`, `decodeDraco` and the wasm-free
  `/header` entry. Decode results expose point counts and error codes.
  Added metadata-name selection and camelCase decode ceilings. TypeScript 5
  and later infer the requested array types and narrow results after a check
  of `success` or `geometry`. Repeated GENERIC requests warn when more than
  one GENERIC attribute is present.
- **Breaking TypeScript changes:** the decoder's declarations require
  TypeScript 5 or later. `DracoDecodeResult` is a discriminated union. Replace
  interfaces extending it with intersections. Mocks must provide `pointCount`
  on success and `code` on failure. Build each request with a complete selector
  instead of assigning it later or making both selectors optional. Unknown
  request and option keys are rejected.
- **Codec:** the packages that use `draco-core` are updated to [draco-core
  2.8.1](https://github.com/Filyus/draco-rust/releases/tag/draco-core-v2.8.1).
  `@draco-rust/encoder` and `@draco-rust/gltf/writer` write EdgeBreaker
  attributes in C++ Draco's order at speeds 0 to 5. At speeds 0 to 3 they code
  texture coordinates beside 21-bit positions as C++ Draco does. Some encoded
  streams therefore differ in bytes from 0.6.0. Small meshes at fine
  quantization encode faster. The decoders refuse crafted streams that used to
  trap on wasm32 or reserve memory out of proportion to their size.

## [0.6.0] - 2026-12-26

- **Breaking behavior change (`@draco-rust/gltf/validate`):** updated to
  [draco-gltf 0.13.0](https://github.com/Filyus/draco-rust/releases/tag/draco-gltf-v0.13.0),
  tightening `strict-validation` checks: duplicate animation targets within a
  clip are rejected (including a node property addressed both directly and
  through `KHR_animation_pointer`, whose `pointer` must now be a string), nodes
  combining `matrix` with translation, rotation or scale are rejected,
  `node.children` and `scene.nodes` must be arrays when present, and mesh
  primitives require a nonempty `attributes` object. Strict checks ignore
  `asset.thumbnail` in glTF 2.0.
- **`@draco-rust/gltf` (`draco-gltf 0.13.0`):** `DracoOnly` reserves the final
  buffer once and releases the cached JSON tree after validation, reducing peak
  memory.
- **`@draco-rust/decoder`, `@draco-rust/encoder`, `@draco-rust/fbx`,
  `@draco-rust/ply`, and `@draco-rust/stl` (`draco-core 2.7.1`):**
  updated to [draco-core 2.7.1](https://github.com/Filyus/draco-rust/releases/tag/draco-core-v2.7.1)
  (and [draco-io 0.6.2](https://github.com/Filyus/draco-rust/releases/tag/draco-io-v0.6.2)).
  `read_f32s` returns an empty vector on length overflow or unreservable
  storage (including on wasm32), and short reads in headers, metadata,
  EdgeBreaker counts, and sequential attributes preserve their underlying
  `ErrorKind::Buffer` error kind.
- **License (`@draco-rust/*`):** dropped unused upstream Draco docs/assets
  notices from the bundled Apache-2.0 `LICENSE` files so every package ships
  the same clean Apache-2.0 text.

## [0.5.1] - 2026-12-23

- **Updated to [draco-core 2.7.0](https://github.com/Filyus/draco-rust/releases/tag/draco-core-v2.7.0).**
  The WASM builds benefit from faster KD-tree point-cloud encoding and
  decoding, improvements to mesh and entropy coding, and additional protection
  against malformed input. The JavaScript API is unchanged.

## [0.5.0] - 2026-12-13

- **Breaking behavior change (`@draco-rust/gltf`):** `GltfAsset.glb(version)`
  now refuses merging multiple buffers into one GLB BIN chunk when the document
  carries unregistered extensions, and `.gltf` output refuses while extra source
  GLB chunks remain.
  - `GltfAsset.glbExport(version, allowUnverifiedExtensions)` returns a
    `GlbExport` whose `bytes()` is the container, `unverifiedExtensions()` names
    extensions a multi-buffer merge carried on trust, and `movedGlbChunks()`
    lists chunks GLB v2 wrote at another index (`[from, to, ...]`). The
    converter's glTF document route uses it to export multi-buffer `.gltf` files
    with vendor extensions as GLB with a warning naming each extension.
  - `GltfAsset.glb(version)` and `glbExport` preserve extra source GLB chunks;
    `GltfAsset.dropGlbExtraChunks(all)` drops all of them (or only those GLB v2
    cannot hold: a second BIN or JSON chunk, a version 3 encoding, or a length
    not divisible by four) and returns their indices. The converter keeps them
    in GLB output and warns when dropping or moving chunks.
- **glTF 2.1 draft (`draft-2.1` / `8f63bfc6`) and hardening (`@draco-rust/gltf`):**
  updated from `draco-gltf 0.12.0`, enforcing component-size alignment on
  offsets/strides, always-on rejection of negative/non-integer/out-of-range
  offsets, strides, and truncated buffer views, `uint64` sparse indices and
  8-byte alignment in 2.1 documents, and linear-time `decompress()` / JSON
  validation on padded roots.
- JSON glTF export of a GLB (`glbToEmbeddedGltf`) refuses JSON that names
  a key twice in the root or in `buffers[0]`, where it patched the first and
  checked the last; leaves a buffer with any `uri`, an empty one or `null`
  too, as it is rather than giving it a second; trims only JSON whitespace
  and NUL padding after the document; and encodes base64 in pieces, saying a
  buffer is too large for a JSON glTF string in the browser instead of
  throwing a bare `RangeError`.
- Folder intake finds the companions of a GLB v3, reading its first plain
  JSON chunk where it read the version 2 offsets, and the URIs a glTF 2.1
  document's `files` name, alongside its buffers and images. A `buffers`,
  `images` or `files` that is not an array, or a URI that does not decode,
  names nothing, and a GLB header cut short of its chunk length reads as no
  document, so the reader refuses such a file with its own reason instead
  of a `TypeError`, `URIError` or `RangeError`.
- `GltfAsset` opens a document, its resources and the nested assets
  `loadAsset` reads under resource quotas -- 1 GiB a buffer, 2 GiB in all --
  so an input declaring a larger buffer is refused with an error rather than
  aborting the module when WASM memory runs out.
- `@draco-rust/gltf/writer` `compressPrimitive` accepts `compress_splats`, which
  compresses a `POINTS` primitive declaring `KHR_gaussian_splatting` under the
  experimental nested `TEST_gaussian_splatting_compression_draco` extension
  instead of `KHR_draco_mesh_compression`. It requires `fallback: false`. The
  writer build and converter decode the extension, and the converter opens and
  previews such files. `allow_points` remains for existing callers.
- The converter's Gaussian splat preview applies each placement's linear
  transform to local covariance and its inverse rotation to view-dependent
  spherical harmonics, draws every `EXT_mesh_gpu_instancing` splat placement,
  and accepts static glTF node matrices without warning.
- `ktx2-wasm` ignores the KTX2 supercompression global-data range outside
  Basis LZ, refusing malformed ETC1S files that pair another supercompression
  scheme with an out-of-bounds global-data range instead of panicking.
- **`@draco-rust/decoder` and `@draco-rust/encoder` (`draco-core 2.6.0`):**
  capped metadata nesting depth at 64 levels on both decode and encode (bounding
  WASM stack usage against hostile inputs), rejected over-width `varUI32`
  counts, enforced `max_points`/`max_faces` ceilings across sequential meshes,
  and fixed v2.2 non-canonical octahedral transform layout and sequential mesh
  normal transform fallback.

## [0.4.3] - 2026-11-26

- `@draco-rust/gltf/writer` and `GeometryWriteOptions.useDraco` accept
  `gaussian_splat_quantization` for per-group precision controls over Gaussian
  splat Float32 rotation (`rotation_bits`), scale, opacity, and spherical
  harmonics (SH). SH rules can be set by degree or coefficient and support
  explicit grids, including a centered grid that preserves exact zero. Integer
  splat attributes always retain their input precision; Float32 rotation retains
  its precision by default and is quantized only when `rotation_bits` is set.
  `KHR_gaussian_splatting` point clouds default to sequential encoding in auto
  mode, and forcing KD-tree with unquantized Float32 rotation is rejected unless
  `rotation_bits` is set.
- `@draco-rust/encoder` automatic point-cloud method selection now caps KD-tree
  at 12 total components across all attributes, falling back to sequential
  encoding for wider clouds such as Gaussian splats while still honoring
  explicit KD-tree requests.
- Quantized Float32 opacity uses the observed range when decoded values stay
  within `[0, 1]`, preserving distinctions in narrow ranges. If source values
  fall outside that interval or rounding would decode opacity above 1, the
  writer uses a fixed `[0, 1]` grid.
- SH coefficient names require one ASCII digit per placeholder in
  `SH_DEGREE_<l>_COEF_<n>`, with degree 0–3 and index 0–2×degree. A malformed
  name such as `SH_DEGREE_01_COEF_00` is rejected instead of aliasing
  `SH_DEGREE_1_COEF_0`.

## [0.4.2] - 2026-11-25

- `@draco-rust/gltf/writer` accepts the remaining Draco compression options,
  including shared POSITION grids, output limits, point-cloud opt-in and point
  ordering/prediction controls. Existing positional calls remain valid.
- `@draco-rust/decoder` exposes geometry and per-attribute Draco metadata,
  including nested blocks. `@draco-rust/encoder` accepts the same shape so a
  `.drc` decode/re-encode can preserve metadata entries and their raw bytes.
- `@draco-rust/gltf` and `@draco-rust/decoder` accept per-stream Draco decode
  ceilings. Worker and three.js paths forward the same settings; the `threads`
  field is accepted for API parity, while WebAssembly currently stays
  single-threaded.
- `@draco-rust/encoder` accepts `color_bits` for its named color attribute and
  explicit position and extra-attribute quantization grids. Explicit color
  quantization uses a normalized float attribute; the default byte path is
  unchanged. Partial grids, wrong component counts and non-float attributes
  are rejected.
- The docs clarify that the standard `@draco-rust/gltf` reader does not decode
  Draco-compressed `POINTS` primitives: `KHR_draco_mesh_compression` defines
  triangle meshes.
  The `/writer` build and converter include point-cloud decoding; writing
  `POINTS` stays opt-in.

## [0.4.1] - 2026-11-18

- `@draco-rust/gltf` rejects malformed `EXT_meshopt_compression` streams with
  reserved channel modes or bits, malformed codeaux tables, unterminated index
  varints, or triangle streams that read unwritten FIFO entries.

## [0.4.0] - 2026-11-12

- **Breaking: glTF validation now follows the pinned 2.1 draft more closely.**
  Draft validation rejects accessor component types and indexed attribute
  semantics that are not in the snapshot, and checks asset version fields,
  mesh structure, and external asset MIME types. The lossless document model
  still preserves unknown component codes in the original JSON.
- `@draco-rust/gltf` now reads and writes quantized mesh attributes when
  `KHR_mesh_quantization` is declared. This includes normalized byte and short
  normals in ordinary and Draco-compressed primitives.
- Raw glTF geometry writes align each attribute element and keep integer
  `POSITION` bounds. `Import::from_geometry` declares
  `KHR_mesh_quantization` when its geometry needs it.
- GLB v3 buffer references can select any plain chunk type. Imports accept a
  buffer that uses a prefix of its chunk, skip unused encoded chunks, and
  enforce the chunk encoding when reading payloads. GLB v3 writers place
  alignment padding outside chunk lengths.

## [0.3.1] - 2026-11-01

- **PLY position warnings identify each affected component.** When the
  declared type cannot always be represented by the position attribute, the
  warning names the source and destination types and says precision may be
  lost. Dropped-property warnings are still reported. Mixed coordinate types
  are read consistently regardless of their order in the header.
- **The JavaScript glue every module ships is minified.** wasm-bindgen's glue
  is what a page downloads beside the wasm, and it went out as the generator
  wrote it: the glTF module's 6.7 kB of glue is 3.9 minified, with the module
  untouched and every export name kept. The build tool runs the esbuild the
  Node dependencies carry over it on the way out; a module build without
  those dependencies logs and skips, the `--npm` build refuses, and
  `--no-optimize` skips it with the wasm-opt step. Whether the glue was
  minified is part of a module's build stamp, so installing the Node
  dependencies after a build without them rebuilds the modules rather than
  leaving unminified glue standing; `--record-sizes` needs esbuild and
  records the glue in its own row for each module feature profile.
- **A point cloud exported to `.drc` is written through the point-cloud coder.**
  The mesh coder writes faces, and a faceless mesh writes none of the points
  with them: the file came out a header with no geometry in it, and a cloud
  round-tripped through the converter came back empty. The export now takes the
  point-cloud route the splat branch already took. By default it uses
  sequential encoding with the order search; an explicit KD-tree choice is
  preserved. In the captures measured, the default made smaller files and
  decoded faster than KD-tree, at roughly twice its encode time. The warning
  says point order may change.
- `@draco-rust/encoder` takes a `point_order_search` option: the Hilbert curve
  refined against the other attributes, kept only when the coder prices it
  under the order the points came in, so a scan-ordered capture keeps its
  order. Like the other two point-cloud options it needs `point_cloud` on.

## [0.3.0] - 2026-10-16

- **One naming scheme across the packages, and one result shape for writing.**
  This breaks every caller of a format package or the encoder:
  - `@draco-rust/obj`: `parse_obj_bytes` is `read_obj`; `create_obj` and
    `create_obj_multi` are one `write_obj`, which takes a mesh or an array.
  - `@draco-rust/ply`: `parse_ply_bytes` is `read_ply`, `create_ply` is
    `write_ply`. `@draco-rust/stl`: `parse_stl_bytes` is `read_stl`,
    `create_stl` is `write_stl`. Both writers take a mesh or an array of one.
  - `@draco-rust/fbx`: `parse_fbx` is `read_fbx`, `create_fbx` is `write_fbx`,
    which now also takes a single mesh, and `create_fbx_scene` is
    `write_fbx_scene`.
  - `@draco-rust/encoder`: `create_drc` is `encode_draco`, the pair of the
    decoder's `decode_draco`.
  - Every writer returns `{ success, error, bytes }`: the file as a
    `Uint8Array` in `bytes`, where OBJ used `data` and the rest
    `binary_data`. A text format -- OBJ, ASCII PLY and STL -- also has it as
    `text`.
- **Every package runs on workers.** `@draco-rust/obj`, `ply`, `stl`, `fbx`,
  `encoder` and `gltf` each gain a `./pool` entry (and `gltf` a `pool` for
  `./validate` and `./writer`), the decoder's pool made common: the wasm is
  compiled once and handed to every worker, tasks go to the least loaded one,
  results come back by transfer, and a task takes an `AbortSignal`. The format
  pools `read` and `write` as their functions do (FBX also `writeScene`), the
  encoder's pool `encode`s, and glTF's `read` takes a whole file on a worker
  and returns its JSON and every primitive's geometry as plain arrays, since a
  `GltfAsset` cannot cross threads.
- **`@draco-rust/decoder` can send a smaller index, and a pool decode can be
  abandoned.** `decode_draco(data, attributes, { index: "auto" })` returns a
  `Uint16Array` index wherever the points number at most 65536, half the bytes
  a worker sends back; the default stays `Uint32Array`, and `DRACOLoader`
  keeps it, as three's own loader does. `pool.decode` passes `index` through
  and takes an `AbortSignal` as `signal`: the promise rejects at once, a
  decode not yet sent is never sent, and one a worker has started runs out
  with its result dropped. `decode_draco`'s `attributes` and `options` are
  now optional in its TypeScript declaration.

## [0.2.0] - 2026-10-11

- **`@draco-rust/decoder/three` exports three.js's `DRACOLoader` itself**,
  decoding on the package's workers: `gltfLoader.setDRACOLoader(new
  DRACOLoader())`. It replaces `createDracoLoader(THREE)`, which took three's
  whole namespace, kept every export of three in a bundle, and was not the
  type `setDRACOLoader` asks for. Being three's class, it builds geometry as
  the installed three does, and it matches three's own loader byte for byte
  from r150 to r186. `three` is now an optional peer dependency, `>=0.150.0`.

## [0.1.2] - 2026-10-11

- **`@draco-rust/decoder` loads glTF's Draco meshes for three.js, on workers.**
  - `decode_draco` returns attributes by unique id or by type, in the typed
    array a loader asks for. Its conversions match upstream Draco 1.5.7's byte
    for byte, over every fixture and every array type.
  - `createDecoderPool` from `./pool` decodes on Web Workers or Node worker
    threads, from a bundle or from a CDN.
  - `createDracoLoader(THREE)` from `./three` stands in for three.js's
    `DRACOLoader` in `GLTFLoader` and for `.drc` files, without importing
    three. Against three 0.186's own, over the Draco glTF and `.drc`
    fixtures, it builds the same geometry byte for byte, padding included; an
    attribute that does not convert to the requested type is an error rather
    than whatever DRACOLoader's failed conversion left in memory.
  - Each entry has its own pool and loader, and the entries grow by about
    5 KiB of gzip each.
- **`@draco-rust/gltf` reads a value by JSON Pointer** with
  `asset.jsonAt("/nodes/0/translation")`.
- **`@draco-rust/decoder/legacy` decodes older streams as Draco 1.5.7 does**,
  from draco-core 2.3.2: EdgeBreaker streams older than 2.2 that carry
  attributes number their points as 1.5.7 does, and octahedral normals of
  streams older than 2.0 come out bit for bit as from 1.5.7 and the `draco3d`
  package three.js uses.
- **KTX2 textures decode faster in the converter.** The transcoder in
  `ktx2-wasm` is now built for speed rather than size, as the Draco codec and
  the format readers already were: UASTC textures decode up to 2.4 times as
  fast and the fixtures 13% faster overall, for 9 kB of the module's gzip.

## [0.1.1] - 2026-10-10

- **Published from CI, with provenance.** The packages are built and published
  by `npm.yml` through npm trusted publishing, so each version on npmjs.com
  links to the commit and the workflow run that produced it.
- `@draco-rust/fbx` no longer lets a repeated connection multiply the scene:
  repeats of one edge tagged with stray strings each counted as a new edge,
  and a 3.8 kB file could decode to fourteen thousand morph targets. The other
  packages are unchanged from 0.1.0.

## [0.1.0] - 2026-10-10

- **The modules are packaged for npm as `@draco-rust/*`.**
  - `@draco-rust/decoder` decodes Draco: `.` reads meshes and point clouds
    (87 KiB gzip), `./mesh` meshes only (72 KiB, all glTF allows),
    `./point-cloud` point clouds only (58 KiB), and `./legacy` adds bitstreams
    older than 2.2 (97 KiB).
  - `@draco-rust/encoder` writes Draco (133 KiB).
  - `@draco-rust/gltf` reads glTF with any accessor (123 KiB), `./validate`
    adds strict validation (152 KiB), and `./writer` adds writing and Draco
    compression (261 KiB).
  - `@draco-rust/fbx` reads and writes FBX (234 KiB).
  - `@draco-rust/obj` (42 KiB), `@draco-rust/ply` (89 KiB) and
    `@draco-rust/stl` (48 KiB) read and write their formats. PLY keeps every
    property, so a Gaussian splat arrives whole.

  Every entry works from a bundler, from a CDN such as jsDelivr, and in Node.
  `drc-wasm` gained the `point-cloud-only` feature for the point-cloud entry.
  `create_ply` writes binary little-endian unless `format` says otherwise, as
  a `Uint8Array` in `binary_data`; `format: "ascii"` still returns text in
  `data`. The converter names its format and is unchanged.

- **The modules no longer ship as zips on crate releases.** The 148 zipped
  modules attached to 21 crate releases were removed, and releases attach none
  from now on; the modules are to be published as `@draco-rust/*` npm packages,
  split by task rather than by file format.

- **glTF scenes open faster.** gltf-wasm parses a scene's JSON into one flat
  table instead of a tree of separately allocated values: VirtualCity, whose
  JSON is 490 kB, opens in 1.1 ms instead of 1.86 (`JSON.parse` takes ~0.9 on
  the same text), and BrainStem in 0.67 instead of 0.95. Against upstream's
  glTF Draco decoder driven the way three.js drives it, VirtualCity now reads
  1.07x as long instead of 1.21x. The reader module is 0.8 kB of gzip smaller
  than before, and the converter's 3.0 kB larger.

- **The glTF reader module is 12% smaller: 142.4 -> 125.2 kB gzip.** It no
  longer decodes Draco point clouds, which `KHR_draco_mesh_compression` does
  not allow and upstream's glTF decoder leaves out too; the converter still
  reads them. The Draco decoder also stopped hashing one rare table. With its
  JavaScript glue the reader is 132.6 kB, against 92.1 kB for upstream's glTF
  decoder, its glue and three.js's two loaders, with every model read as fast
  as before.

- Every module is optimized with wasm-opt from Binaryen 133, pinned in the
  workflows, instead of whatever Ubuntu packages (108): 0.5% smaller on each
  module with code in it, 3.8 kB across all seven, with the same speed.

- The modules no longer embed the paths of the machine that built them: every
  panic location used to name its source file by absolute path, the builder's
  user directory included. Each module is a little smaller for it.

- **glTF scenes of many primitives load faster.** `GltfAsset.readPrimitives`
  reads several primitives in one call, and the converter reads a scene's
  primitives through it, 32 at a time. The document is validated once a call
  instead of once a primitive, which was most of the time on scenes of many
  small primitives: on one of 167, reading its geometry takes 6.4 ms instead
  of 58 ms in the browser. A scene of a few large primitives reads as before,
  since its time is the Draco decode itself. The geometry is the same, and a
  primitive that fails still fails the load with its own error.

- `create_drc` takes a `point_cloud` option, which writes the input through
  Draco's point-cloud coder instead of the mesh one. Off by default, since a
  caller passing no indices today gets a mesh with no faces and switching that
  silently would change the geometry type its decoder reports. It is what a
  file whose payload is per-point attributes actually is -- a scan, or a
  Gaussian splat read with the PLY reader's generic attributes turned on.

- `create_drc` takes the two point-cloud encoder options as well:
  `prediction_search` lets the encoder choose each attribute's prediction
  scheme by the estimated cost of the candidates instead of by upstream's
  fixed rule, and `spatial_point_order` emits the points along a Hilbert
  curve so the difference predictor has a spatial neighbour to predict from.
  Both act on the point-cloud coder only, so they need `point_cloud` on, and
  both are off by default because the module's output is otherwise
  byte-identical to C++ Draco's for the same input. Together they take a Gaussian splat scene
  from 53.02 to 45.43 bytes per point and a photogrammetry capture of eight
  million coloured points from 6.26 to 4.23. The order one reorders the
  decoded points, which matters to anything outside the file that indexes into
  it by point number, and it can make a file bigger when an attribute varies
  along the order it came in rather than through space.

- A `.drc` point cloud written by Draco 1.0 to 1.2 with the KD-tree opens.
  Those releases encoded any cloud of positions alone that way, in a layout
  bitstreams before 2.3 use, and the converter refused every one of them.

- `create_drc` given no indices writes a file C++ Draco can read. The mesh of
  points and no faces it makes lacked the byte that names how the faces are
  coded, which C++ Draco expects even when there are none, so C++ Draco --
  the decoder most viewers and engines use -- refused it, while this module
  read its own files back and hid that.

- `parse_ply_bytes` reports the vertex properties, face properties and whole
  elements the reader could not carry, through the `warnings` array it already
  returned. A Gaussian-splat PLY keeps everything but the position in
  properties this reader has no attribute for, so it parsed into a bare point
  cloud and said only that it had succeeded. Until now the array was filled
  only by the fallback path for a malformed file, which meant a broken file
  was explained and an intact one that lost most of its payload was not.
- The FBX preview draws every node's own geometry again. A geometry FBX
  carries without polygons — a curve, a lattice — was dropped from the mesh
  list but still counted by the walk that numbers them, so every node past the
  first such geometry drew its neighbour's mesh, with its material and morph
  targets shifted to match. One file of 501 geometries showed as a fragment of
  the model with the rest scattered.
- A file the selection did not hold is reported with the gesture that supplies
  it, not only by name: the folder for a single-file selection, and for FBX the
  reason a file that *was* supplied may still not have matched — its texture
  paths belong to the machine that authored the file, so only the name is
  compared. The glTF parse error no longer repeats that advice.
- `ktx2-wasm` names the single- and two-channel transcode targets the crate
  gained — `bc4`, `bc5`, `eac_r11`, `eac_rg11` — so a viewer can take a
  normal map or a channel mask in the format drawn for it.
- The viewer's format choice ranks a texture every material samples through
  `normalTexture` as a normal map and takes BC5 on the desktop family and
  EAC RG11 on the mobile one, with the color ranking as the fallback.
- `parse_ply_bytes` reads a large point cloud in a little over half the
  memory: the file goes to the reader without a second copy, and a property
  that is not `float` is held in its own width until it crosses, rather than
  every one widened to `f64` at once. A 29-million-point airborne scan peaks at
  2.2 GiB instead of 3.9, so a file of that size with a `double` timestamp now
  fits the 4 GiB a WebAssembly module can hold. What JavaScript receives is
  unchanged.
- A module that traps -- out of memory, or any panic in a release build -- is
  made again with an empty memory, so the next file is not refused for what the
  last one left behind, and running out of memory is reported as that instead
  of as `unreachable`.
- A "Z up" toggle on the viewport toolbar stands a lidar or survey file up in
  the Y-up preview, splats included. It turns the view only.
- Exporting a PLY, OBJ, STL or DRC to glTF or FBX offers "Source is Z-up:
  write it Y-up", which turns the geometry exactly, `(x, y, z)` to
  `(x, z, -y)`. It starts from the preview's toggle and is the export's own
  after that; the formats with no axes of their own are written as read.
- A point cloud exported to glTF or GLB -- a PLY, OBJ, STL or DRC with no
  faces -- is written as `POINTS`. It was written in glTF's default mode,
  triangles of consecutive vertices, which a vertex count not divisible by
  three made a file the converter itself refused to open. Its export no
  longer reports the document's warnings twice, nor that points need
  triangulating. Draco does not compress it: the extension's encoder here
  takes triangles only, and the export says so.

## 2026-09-05

- Added source-neutral SceneDocument capability reporting and FBX/glTF
  hierarchy UI; verified Mixamo, Samba Dancing, and Fox conversion controls.
- Preserved extra UV sets and up to eight skin influences through the
  SceneDocument GLB/typed-FBX paths, with explicit diagnostics for viewer and
  typed-FBX writer limitations. See [`web/README.md`](web/README.md).
- Added STL and standalone Draco (`.drc`) as import **and** export formats,
  through the new `stl-wasm` and `drc-wasm` modules. `stl-wasm` wraps
  `draco-io`'s reader and writer; `drc-wasm` wraps `draco-core` directly, the
  first web module to depend on neither `draco-io` nor `draco-gltf`.
- Carried a `.drc`'s attributes through a round trip instead of dropping the ones
  the flat mesh has no slot for. A second texture-coordinate or colour set is
  handed over with its type, component count, component type and unique id, and
  put back unchanged; a consumer's ids survive. Nothing in between reads their
  meaning, and the converter reports each one as carried but uninterpreted.
  Where another format has a name for one it gets it — `TEXCOORD_1`, `COLOR_1`
  into glTF — and a generic is reported as left behind rather than invented into
  an `_NAME`.
- Gave the flat formats (OBJ, PLY, STL, `.drc`) a route to glTF and GLB through
  the portable SceneDocument, and JSON glTF a route from every source. Both were
  previously unreachable.
- Baked node placement into flattened exports, so a multi-node scene exported to
  a flat format no longer collapses every object onto the origin. Vertex colours
  and PLY texture coordinates survive those exports too, and the reported Draco
  `Method` is the encoder's own rather than a guess.
- Read FBX `UnitScaleFactor` and the six axis fields instead of assuming
  centimetres and Y-up, made the export space a choice (`meters-y-up` by
  default, `meters-z-up` available), and turned V at every crossing rather than
  one. Both directions and both declarations now come from a single space, and
  Blender is the external oracle for it. See [`web/README.md`](web/README.md).
- Cleared compression statistics and scene fields on import, so a panel never
  describes the previous model.
