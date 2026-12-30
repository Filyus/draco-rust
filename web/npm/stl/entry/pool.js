// This package's work off the calling thread, on the shared pool.
import { createPool as createTaskPool } from './pool-core.js';

const bytesOf = (data) =>
  ArrayBuffer.isView(data) ? new Uint8Array(data.buffer, data.byteOffset, data.byteLength) : new Uint8Array(data);

export function createPool(options = {}) {
  const pool = createTaskPool(options);
  return {
    read: (data, { transfer = false, signal } = {}) => pool.run('read_stl', [bytesOf(data)], { transfer, signal }),
    write: (value, writeOptions = {}, { transfer = false, signal } = {}) =>
      pool.run('write_stl', [value, writeOptions], { transfer, signal }),
    preload: (workers) => pool.preload(workers),
    setWorkerLimit: (workers) => pool.setWorkerLimit(workers),
    get workerLimit() {
      return pool.workerLimit;
    },
    dispose: () => pool.dispose(),
  };
}
