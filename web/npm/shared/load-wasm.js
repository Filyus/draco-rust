// Keep the default URL static for asset bundlers. A caller's string follows
// fetch's URL resolution, so a browser resolves it against the document.
export const wasmUrl = () => new URL('./index_bg.wasm', import.meta.url);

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
    if (!source.ok) throw new Error(`failed to fetch ${source.url}: ${source.status}`);
    if (source.headers.get('content-type')?.split(';')[0].trim() === 'application/wasm') {
      return WebAssembly.compileStreaming(source);
    }
    source = await source.arrayBuffer();
  }
  return WebAssembly.compile(source);
}
