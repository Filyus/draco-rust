# @draco-rust/decoder

Decodes [Draco](https://google.github.io/draco/) geometry (`.drc`) in WebAssembly.
It is part of [draco-rust](https://github.com/Filyus/draco-rust), a safe Rust port of
Google's Draco, and is byte-for-byte compatible with its bitstream. It is not
affiliated with Google.

## Entries

Each entry is a separate module. A bundler includes only the one you import.
Sizes cover the wasm and its JavaScript module after gzip.

| import | decodes | gzip |
|---|---|---|
| `@draco-rust/decoder` | meshes and point clouds | ~106 KiB |
| `@draco-rust/decoder/mesh` | meshes only, which is all glTF's `KHR_draco_mesh_compression` allows | ~84 KiB |
| `@draco-rust/decoder/point-cloud` | point clouds only (scans, splats) | ~78 KiB |
| `@draco-rust/decoder/legacy` | meshes and point clouds, plus bitstreams older than 2.2 | ~116 KiB |

Each entry also has a worker pool and a three.js loader of its own, which use
that entry's module: `@draco-rust/decoder/pool` and `@draco-rust/decoder/three`,
or `@draco-rust/decoder/mesh/pool`, `@draco-rust/decoder/mesh/three` and so on.

## Usage

`loadDecoder` loads the selected entry in a browser or Node. Call it once
before using the synchronous decoder. It shares concurrent calls and keeps
the first successful instance. Supply a URL, bytes or a compiled module in
`{ wasm }` on the first call. Later calls ignore `wasm` unless loading failed.

```js
import { loadDecoder, decodeDraco } from "@draco-rust/decoder/mesh";

await loadDecoder();
const bytes = new Uint8Array(await (await fetch("mesh.drc")).arrayBuffer());
const result = decodeDraco(bytes, [
  { name: "position", semantic: "POSITION", type: "Float32Array" },
  { name: "color", id: 1, type: "Uint16Array" },
]);
if (!result.success) throw new Error(result.error);
const { index, attributes, pointCount } = result;
```

`decode_draco` is an alias. `parse_drc_bytes` provides the converter's
mesh-shaped result for existing callers. The decoder's types infer the array
type from each request and require TypeScript 5 or later.

A generic wrapper keeps that inference with `ExactRequests`, which also
rejects misspelt request keys. Every entry and its `/pool` export it:

```ts
import { createDecoderPool, type DracoAttributeRequest, type ExactRequests } from "@draco-rust/decoder/mesh/pool";

const pool = createDecoderPool();
function decodeMesh<const R extends readonly DracoAttributeRequest[] & ExactRequests<R>>(
  data: ArrayBuffer,
  requests: R,
) {
  return pool.decode(data, requests);
}
```

`ExactOptions` does the same for the options object.

### Metadata

A `.drc` can carry metadata: unnamed byte entries by key, nested blocks, a
block for the whole geometry and one per attribute. Both `parse_drc_bytes` and
`decode_draco` hand it back unchanged.

```js
result.metadata?.entries.sh_degree;                  // the raw bytes, as written
result.metadata?.strings.producer;                   // text when the bytes are valid UTF-8
result.metadata?.subMetadata?.node;                  // a nested block
result.attributes[0]?.metadata;                      // an attribute's own block
result.attributes[0]?.name;                          // request label or name from the stream
```

An entry is whatever bytes the producer wrote -- the bitstream carries no type
tag -- so `entries` holds them raw and `strings` holds the ones that are valid
UTF-8 as text. The bytes of an integer are often valid UTF-8 too, so read
`strings` only for keys you know to be text. Reading a typed entry back is a `DataView` over the raw array:
`new DataView(entry.buffer, entry.byteOffset).getInt32(0, true)` for an `i32`,
for instance.

### Attribute selection and limits

Without the second argument every attribute comes back in its own type. The
request can select by unique `id`, `semantic` or `metadataName`. Missing
semantics are skipped, so check for the attribute even after a successful
decode. TypeScript's `noUncheckedIndexedAccess` helps catch unchecked reads.
Missing IDs, missing metadata names and values outside the requested type's
range give `ATTRIBUTE_ERROR`. Malformed requests give `INVALID_REQUEST`.

Meshes use a `Uint32Array` for indices by default. Pass `{ index: "auto" }`
to use a `Uint16Array` for meshes with up to 65,536 points. Point clouds
have `index: null`. In TypeScript, preserve the `index` property in the type
of any options object you pass through a wrapper. If its type hides an
actual `"auto"` setting, TypeScript will infer the default index width.

The same options object accepts output ceilings:

```js
const result = decodeDraco(bytes, requests, {
  index: "auto",
  maxPoints: 4_000_000, // meshes and point clouds
  maxFaces: 8_000_000,
  maxDecodedBytes: 256 * 1024 * 1024,
});
```

Defaults are 256,000,000 points, 512,000,000 faces and 2 GiB of decoded
attribute bytes. The snake_case options remain aliases.
Each WebAssembly instance decodes on one thread. These ceilings also work with
`parse_drc_bytes`, `pool.decode` and the three.js loader's `decodeOptions`.
When `success` is false, `code` identifies the failure, for example
`LIMIT_EXCEEDED` or `UNSUPPORTED_VERSION`.

To select an entry before loading wasm, import `readDracoHeader` from
`@draco-rust/decoder/header`. It reads the geometry kind, version, encoding and
metadata flag. Its `geometry` matches the decoded result (`mesh` or
`point_cloud`). Reading the attributes requires a full decode.

### On workers

Decoding runs on the calling thread. `createDecoderPool` runs it on workers
instead, so a page stays responsive while several streams decode at once:

```js
import { createDecoderPool } from "@draco-rust/decoder/mesh/pool";

const pool = createDecoderPool({ workers: 4 }); // default: cores - 1, at most 4
const result = await pool.decode(bytes, requests); // what decode_draco returns
pool.dispose();
```

Workers start as work arrives and share the compiled wasm. By default the
pool copies the stream at submission. With `transfer: true`, a whole
buffer moves to a ready worker and detaches. Partial views are always copied.
Keep an input unchanged until the promise settles if you opt in to transfer.

Call `pool.preload()` before starting expensive rendering work. It launches
all configured workers while wasm loads. Await the returned promise when
you need the workers ready. Otherwise you can ignore it. Use `preload(1)` to warm one worker or
`preload(0)` to load wasm without starting workers. The promise rejects if
startup fails or a lower limit stops a worker during startup.

The pool supports Web Workers and Node worker threads. A startup failure
logs a warning once per pool and allows tasks to run on the calling thread.
Set `fallback: false` to reject tasks when workers are unavailable or fail
to start. An explicit `workers: 0` always selects the calling thread.
To release idle workers and their wasm heaps, call `setWorkerLimit(0)`
and restore the limit when needed.

Once wasm is available, workers have 10 seconds to start. Time the page
spends blocked does not count. After consecutive
startup failures, the pool pauses automatic start attempts for 5, 20, 80
and then 300 seconds. During each pause, tasks use available workers
or follow the fallback policy. Explicit `preload()` calls can retry sooner.

`pool.decode` accepts the decode options above and an `AbortSignal` as
`signal`. Aborting rejects the promise immediately. The pool drops queued
work and discards results from tasks already sent to a worker.

A worker holds one large task or several smaller ones, up to 2 MiB of input
in total. Meshes therefore keep decoding while the calling thread is
busy rendering. A larger task waits until that thread handles the reply. If a
worker crashes, the task it was running rejects and the ones behind it run
again on another worker.

### Bundlers

For Vite 6 and 7 development servers, add
`optimizeDeps: { exclude: ['@draco-rust/decoder'] }` to the Vite config.
Otherwise prebundling can make the wasm URL return HTML. In Vite library
mode, mark the package and its subpaths as external so the application emits
the wasm.

For Next.js server routes running in Node, add
`serverExternalPackages: ['@draco-rust/decoder']` to the Next.js config.
This keeps worker and wasm paths relative to the installed package with
both Turbopack and webpack.

With a custom bundler config, provide the wasm with `{ wasm }` and a worker
factory with `{ createWorker }`. The package exports `/worker.js` and
`/mesh/worker.js` (and equivalents for the other entries). Use the worker from
the same decoder entry. Relative wasm strings resolve against the document.

### With three.js

`@draco-rust/decoder/three` exports `DRACOLoader`: three.js's own
`DRACOLoader`, decoding on this package's workers instead of the Draco decoder
three fetches with `setDecoderPath`. Everything else is three's class, so it
goes wherever one is expected, TypeScript included:

```js
import { GLTFLoader } from "three/addons/loaders/GLTFLoader.js";
import { DRACOLoader } from "@draco-rust/decoder/mesh/three";

const gltfLoader = new GLTFLoader().setDRACOLoader(new DRACOLoader());
const gltf = await gltfLoader.loadAsync("model.glb");
```

`load`, `parse`, `setWorkerLimit`, `preload` and `dispose` work as three's do,
and so does the geometry: three builds it, so vertex colours, normalization and
the padding r181 added follow the three you have. Byte for byte it is the
geometry three's own loader builds, with one difference: an attribute that
does not convert to the type asked for -- a negative value into a
`Uint16Array`, say -- is an error here, where three's loader fills the
attribute with whatever its failed conversion left in memory.

The constructor takes three's `LoadingManager` and then the pool's options,
`new DRACOLoader(manager, { workers: 2 })`, or `{ pool }` to share one pool
between loaders. The pool's creator controls its worker limit and disposal.
Disposing a loader releases its own workers. `load` and `parse` put it back to
use. A model that `GLTFLoader` finishes downloading after `dispose()` still
decodes, and the workers it needs close afterwards. `preload()` does nothing
on a disposed loader because `GLTFLoader` calls it for such late files.
`three` is a peer dependency from r150 (`0.150.0`). From r185, bundlers may
emit the Google decoder assets referenced by three's base loader.

### From a CDN, without a bundler

```js
import init from "https://cdn.jsdelivr.net/npm/@draco-rust/decoder@0.7/mesh/index.js";
await init(); // finds index_bg.wasm next to the script
```

For Content Security Policy, allow wasm with `'wasm-unsafe-eval'` in
`script-src` and allow `'self'` in `worker-src` for same-origin workers.
For workers created from CDN assets, allow `blob:` in `worker-src` and the CDN
in the applicable script and fetch policies.

## Notes

- Node 20.16+ on the 20.x line, Node 22.3+ on the 22.x line and Node 23+.
- In Node, give `{ wasm }` a `file:` URL for local files.
- Licensed under Apache-2.0, like Draco.
