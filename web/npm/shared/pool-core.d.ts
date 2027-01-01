export interface PoolOptions {
  /**
   * How many workers to run at most; they start as work arrives. Defaults to
   * one less than the cores, between one and four. `0` runs on the calling
   * thread, as does an environment without workers.
   */
  workers?: number;
  /**
   * Set false to reject tasks if workers are unavailable or fail to start.
   * An explicit worker limit of zero always runs on the calling thread.
   */
  fallback?: boolean;
  /**
   * The entry's wasm, when it is not next to this module where the pool looks
   * for it: a URL, a `Response`, the bytes, or a compiled module. Relative
   * strings resolve against the document. In Node use a file URL for local
   * files. To retry a failed load, use a reusable source such as a URL. The
   * module compiled from a `Response` serves every pool given that response.
   */
  wasm?: string | URL | Response | BufferSource | WebAssembly.Module;
  /** Browser worker factory. Each call must return a fresh package worker. */
  createWorker?: () => Worker;
}

export interface TaskOptions {
  /**
   * Hand whole input buffers to a ready worker, leaving them detached here.
   * Partial views are copied. Do not modify transferred inputs while queued.
   */
  transfer?: boolean;
  /**
   * Abandons the task: the promise rejects with the signal's reason at once.
   * A task a worker has already started still runs to its end, and its result
   * is dropped; one not yet sent is never sent.
   */
  signal?: AbortSignal;
}

export interface Pool {
  /**
   * Starts workers alongside wasm compilation. Defaults to the current worker
   * limit. Rejects if startup fails; a caller may ignore the promise.
   */
  preload(workers?: number): Promise<void>;
  /** Changes the worker limit; idle workers past it stop now, busy ones when done. */
  setWorkerLimit(workers: number): void;
  readonly workerLimit: number;
  /** Stops every worker and rejects outstanding tasks. */
  dispose(): void;
}

export interface TaskPool extends Pool {
  /** Runs the task `tasks.js` exports under `name` on a worker. */
  run(name: string, args?: unknown[], options?: TaskOptions): Promise<any>;
}

export function createPool(options?: PoolOptions): TaskPool;
