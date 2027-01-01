// Keep the default URL static for asset bundlers. A caller's string follows
// fetch's URL resolution, so a browser resolves it against the document.
export const wasmUrl = () => new URL('./index_bg.wasm', import.meta.url);

// A body can be read once. Remember its module so that whoever holds the
// response can open another pool with it.
const compiledResponses = new WeakMap();

async function compileResponse(response) {
  if (!response.ok) throw new Error(`failed to fetch ${response.url}: ${response.status}`);
  // compileStreaming rejects any parameter after the type.
  if (response.headers.get('content-type')?.toLowerCase() === 'application/wasm') {
    return WebAssembly.compileStreaming(response);
  }
  return WebAssembly.compile(await response.arrayBuffer());
}

export async function compileWasm(wasm = wasmUrl()) {
  if (wasm instanceof WebAssembly.Module) return wasm;
  let source = wasm;
  if (typeof source === 'string' || source instanceof URL) {
    const fs = /^file:/i.test(source)
      ? globalThis.process?.getBuiltinModule?.('node:fs/promises')
      : undefined;
    if (fs) return WebAssembly.compile(await fs.readFile(new URL(source)));
    source = await fetch(source);
  }
  if (typeof Response !== 'undefined' && source instanceof Response) {
    if (!compiledResponses.has(source)) compiledResponses.set(source, compileResponse(source));
    return compiledResponses.get(source);
  }
  return WebAssembly.compile(source);
}
