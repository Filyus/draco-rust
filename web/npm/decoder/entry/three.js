// Use three's file loader, task configuration and geometry construction
// with this entry's decoder pool.
import { FileLoader, REVISION } from 'three';
import { DRACOLoader as ThreeDRACOLoader } from 'three/addons/loaders/DRACOLoader.js';
import { createDecoderPool } from './pool.js';

// From r181 DRACOLoader pads an attribute whose items are not a multiple of
// four bytes and builds it interleaved, from the stride its worker reports.
const PADS = Number.parseInt(REVISION, 10) >= 181;

function padded(array, itemSize) {
  const bytes = array.BYTES_PER_ELEMENT;
  const stride = (Math.ceil((itemSize * bytes) / 4) * 4) / bytes;
  if (!PADS || stride === itemSize) return { array, stride: itemSize };
  const count = array.length / itemSize;
  const out = new array.constructor(count * stride);
  for (let i = 0; i < count; i += 1) {
    out.set(array.subarray(i * itemSize, (i + 1) * itemSize), i * stride);
  }
  return { array: out, stride };
}

export class DRACOLoader extends ThreeDRACOLoader {
  #tasks = new WeakMap();
  #pool;
  #poolOptions;
  #disposed = false;
  #active = 0;

  constructor(manager, options = {}) {
    super(manager);
    const { pool, decode_options, decodeOptions = decode_options ?? {}, ...poolOptions } = options;
    this.decodeOptions = decodeOptions;
    this.#poolOptions = pool ? undefined : poolOptions;
    this.#pool = pool ?? createDecoderPool(poolOptions);
    Object.defineProperty(this, 'workerLimit', {
      get: () => this.#pool?.workerLimit ?? this.#poolOptions.workers,
      set: (limit) => {
        if (!this.#poolOptions) {
          if (limit === this.#pool.workerLimit) return;
          throw new Error('set the worker limit on the shared pool');
        }
        this.pool.setWorkerLimit(limit);
      },
    });
  }

  get pool() {
    return (this.#pool ??= createDecoderPool(this.#poolOptions));
  }

  load(url, onLoad, onProgress, onError) {
    this.#disposed = false;
    // A file response belongs to the load that started it. Calling our public
    // parse() here would reactivate a loader disposed while the file was in flight.
    const file = new FileLoader(this.manager);
    // three has these from r187.
    file.setPriority?.(this.priority);
    file.setCache?.(this.cache);
    file.setPath(this.path);
    file.setResponseType('arraybuffer');
    file.setRequestHeader(this.requestHeader);
    file.setWithCredentials(this.withCredentials);
    file.load(url, buffer => super.parse(buffer, onLoad, onError), onProgress, onError);
  }

  parse(buffer, onLoad, onError) {
    this.#disposed = false;
    return super.parse(buffer, onLoad, onError);
  }

  // GLTFLoader hands us an owned bufferView. Standalone loads can share the
  // buffer through FileLoader and Cache and have to leave it intact.
  decodeGeometry(buffer, taskConfig) {
    const key = JSON.stringify([taskConfig, this.decodeOptions]);
    const cached = this.#tasks.get(buffer);
    if (cached?.key === key) return cached.promise;
    if (cached && buffer.byteLength === 0) {
      return Promise.reject(new Error('THREE.DRACOLoader: Unable to re-decode a buffer with different settings. Buffer has already been transferred.'));
    }
    // Two primitives can request different attributes before the worker takes
    // ownership of the first buffer. Give the second request its own copy.
    if (cached?.transferring) buffer = buffer.slice(0);
    const { attributeIDs, attributeTypes, useUniqueIDs, vertexColorSpace } = taskConfig;
    const requests = Object.keys(attributeIDs).map((name) => ({
      name,
      ...(useUniqueIDs ? { id: attributeIDs[name] } : { semantic: attributeIDs[name] }),
      type: attributeTypes[name],
    }));
    const transfer = useUniqueIDs && buffer instanceof ArrayBuffer;
    const pool = this.pool;
    const promise = pool.decode(buffer, requests, {
      ...this.decodeOptions,
      transfer,
    }).then((result) => {
      if (!result.success) throw new Error(`THREE.DRACOLoader: Decoding failed: ${result.error}`);
      return this._createGeometry({
        index: result.index ? { array: result.index, itemSize: 1 } : null,
        attributes: result.attributes.map(({ name, array, itemSize }) => ({
          name,
          itemSize,
          ...padded(array, itemSize),
          ...(name === 'color' ? { vertexColorSpace } : {}),
        })),
      });
    });
    if (this.#disposed && this.#poolOptions) {
      this.#active++;
      const done = () => {
        if (pool === this.#pool && --this.#active === 0 && this.#disposed) this.#release();
      };
      promise.then(done, done);
    }
    if (buffer instanceof ArrayBuffer) {
      const task = { key, promise, transferring: transfer };
      this.#tasks.set(buffer, task);
      promise.then(() => {
        task.transferring = false;
      }, () => {
        if (this.#tasks.get(buffer)?.promise === promise) this.#tasks.delete(buffer);
      });
    }
    return promise;
  }

  preload() {
    // GLTFLoader calls this for a file that arrives after dispose(), when
    // nobody is left to close the workers.
    if (this.#disposed) return this;
    // Keep three's chainable API. The pool reports startup failure and a
    // later decode can retry the wasm load.
    this.pool.preload().catch(() => {});
    return this;
  }

  // three's loads cannot be cancelled, so one can reach decodeGeometry after
  // dispose(). It reopens the pool, which closes again once nothing is running.
  #release() {
    if (this.#poolOptions && this.#pool) {
      this.#poolOptions.workers = this.#pool.workerLimit;
      this.#pool.dispose();
      this.#pool = undefined;
      this.#active = 0;
    }
  }

  dispose() {
    super.dispose();
    this.#disposed = true;
    this.#tasks = new WeakMap();
    this.#release();
    return this;
  }
}
