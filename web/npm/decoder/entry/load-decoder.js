import init from './index.js';
import { compileWasm } from './load-wasm.js';
export { decode_draco as decodeDraco } from './index.js';

let loading;

export function loadDecoder({ wasm } = {}) {
  return (loading ??= compileWasm(wasm)
    .then((module) => init({ module_or_path: module }))
    .catch((error) => {
      loading = undefined;
      throw error;
    }));
}
