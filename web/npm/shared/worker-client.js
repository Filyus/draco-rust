import { wasmUrl } from './load-wasm.js';

const threads = () => globalThis.process?.getBuiltinModule?.('node:worker_threads');

export const workersAvailable = (createWorker) =>
  createWorker !== undefined || typeof Worker === 'function' || threads() !== undefined;

async function browserWorker(createWorker) {
  if (createWorker) return createWorker();
  // A bundler can replace a bare import.meta.url with the source file's path on
  // the build machine. The wasm URL is an asset it resolves for the page.
  const here = wasmUrl().href;
  const origin = globalThis.origin ?? globalThis.location?.origin;
  if (!origin || !/^https?:/.test(here) || new URL(here).origin === origin) {
    try {
      // Bundlers recognise this literal and emit the worker as a chunk.
      return new Worker(new URL('./worker.js', import.meta.url), { type: 'module' });
    } catch (error) {
      if (error.name !== 'SecurityError') throw error;
    }
  }
  // The blob has no imports. This works when a bundler has moved or
  // renamed the worker and when a CDN serves the package's original files.
  const { default: source } = await import('./worker-source.js');
  const url = URL.createObjectURL(new Blob([source], { type: 'text/javascript' }));
  try {
    return new Worker(url, { type: 'module' });
  } finally {
    URL.revokeObjectURL(url);
  }
}

export async function spawn(createWorker) {
  if (createWorker || typeof Worker === 'function') {
    const worker = await browserWorker(createWorker);
    return {
      post: (message, transfer) => worker.postMessage(message, transfer),
      listen: (onMessage, onError) => {
        worker.addEventListener('message', (event) => onMessage(event.data));
        worker.addEventListener('error', (event) => {
          event.preventDefault();
          const error = new Error(event.message || 'the worker failed');
          if (event.filename) error.workerScript = event.filename;
          onError(error);
        });
        worker.addEventListener('messageerror', () => onError(new Error('a result could not be read')));
      },
      busy: () => {},
      terminate: () => worker.terminate(),
    };
  }
  const { Worker: NodeWorker } = threads();
  const worker = new NodeWorker(new URL('worker.js', wasmUrl()));
  return {
    post: (message, transfer) => worker.postMessage(message, transfer),
    listen: (onMessage, onError) => {
      worker.on('message', onMessage);
      worker.on('error', onError);
      worker.on('exit', (code) => onError(new Error(`the worker exited with code ${code}`)));
      worker.on('messageerror', onError);
    },
    busy: (busy) => (busy ? worker.ref() : worker.unref()),
    terminate: () => worker.terminate(),
  };
}
