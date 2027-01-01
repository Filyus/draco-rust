# @draco-rust/stl

Reads and writes binary and ASCII STL in WebAssembly. Which kind a
file is follows from its length, not from a leading `solid`, which binary
exporters often write too. It is part of
[draco-rust](https://github.com/Filyus/draco-rust) and drives the
[converter](https://filyus.github.io/draco-rust/).

~49 KiB gzip for the wasm and its JavaScript module.

## Usage

```js
import init, { read_stl, write_stl } from "@draco-rust/stl";

await init();
const result = read_stl(stlBytes);
if (!result.success) throw new Error(result.error);
const { positions, indices, normals } = result.meshes[0];

const written = write_stl({ positions, indices }, {}); // binary by default
const stl = written.bytes; // Uint8Array; with { format: "ascii" }, also written.text
```

Meshes keep STL's own shape: three vertices per triangle, each with the facet
normal, so a cube reads as 36 vertices rather than 24.

## On workers

A large file blocks the calling thread while it is read or written.
`@draco-rust/stl/pool` runs the same functions on workers:

```js
import { createPool } from "@draco-rust/stl/pool";

const pool = createPool({ workers: 2 }); // default: cores - 1, at most 4
const result = await pool.read(bytes); // what read_stl returns
const written = await pool.write(mesh, {}); // what write_stl returns
pool.dispose();
```

The workers start as work arrives, and the wasm is compiled once for all of
them. Inputs are copied to the worker, or handed over with `{ transfer: true }`;
`{ signal }` takes an `AbortSignal`, which rejects the promise at once. A task
a worker has started still runs to its end and its result is dropped. With
`workers: 0`, or where there are no workers, the pool runs on the calling
thread. The pool supports Web Workers and Node worker threads (Node 20.16+
on 20.x, 22.3+ on 22.x or 23+). A custom `createWorker` factory can use
`@draco-rust/stl/worker.js`.

For Vite 6 and 7 development servers, add
`optimizeDeps: { exclude: ['@draco-rust/stl'] }` to the Vite config
so the wasm URL resolves to the package asset.

For loading from a CDN or in Node, see the
[decoder's README](https://www.npmjs.com/package/@draco-rust/decoder); the same
`init` options apply, with `@draco-rust/stl/index_bg.wasm` as the file.

Licensed under Apache-2.0.
