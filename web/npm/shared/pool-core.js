// The pool owns the queue. Each ready worker takes one task at a time so an
// idle worker can take the next task and cancellation can remove queued work.
import init from './index.js';
import * as tasks from './tasks.js';
import { compileWasm } from './load-wasm.js';
import { outgoing } from './worker-input.js';
import { spawn, workersAvailable } from './worker-client.js';

const defaultWorkers = () =>
  Math.max(1, Math.min(4, (globalThis.navigator?.hardwareConcurrency ?? 4) - 1));
const STARTUP_TIMEOUT = 10_000;
const RETRY_DELAY = 5_000;
const MAX_RETRY_DELAY = 300_000;

function workerLimit(workers) {
  if (!Number.isSafeInteger(workers) || workers < 0) {
    throw new RangeError('the worker limit must be a non-negative safe integer');
  }
  return workers;
}

const errorTypes = { TypeError, RangeError, SyntaxError, RuntimeError: WebAssembly.RuntimeError };

function workerError(details) {
  const { name, message, stack } = details;
  const ErrorType = Object.hasOwn(errorTypes, name) ? errorTypes[name] : Error;
  const error = new ErrorType(message, { cause: details });
  error.name = name;
  if (stack) error.stack = stack;
  return error;
}

export function createPool(options = {}) {
  let limit = workerLimit(options.workers === undefined ? defaultWorkers() : options.workers);
  let compiled;
  let module;
  let local;
  let retryAfter = 0;
  let retryDelay = RETRY_DELAY;
  let startupError;
  let warned = false;
  let disposed = false;
  let nextId = 0;
  const slots = [];
  const queue = new Set();
  const unsettled = new Set();
  const disposedError = () => new Error('the pool was disposed');

  const load = () => (compiled ??= compileWasm(options.wasm).then(
    (result) => (module = result),
    (error) => {
      compiled = undefined;
      throw error;
    },
  ));

  const onThisThread = () => (local ??= load()
    .then((module) => init({ module_or_path: module }))
    .catch((error) => {
      local = undefined;
      throw error;
    }));

  function retire(slot, error) {
    slots.splice(slots.indexOf(slot), 1);
    clearTimeout(slot.timer);
    slot.worker?.terminate();
    slot.rejectReady(error);
    slot.task?.reject(error);
  }

  function failed(slot, error) {
    if (!slots.includes(slot)) return;
    if (!slot.ready) {
      startupError = error;
      // Workers opened together fail together and count as one attempt.
      if (Date.now() >= retryAfter) {
        retryAfter = Date.now() + retryDelay;
        retryDelay = Math.min(retryDelay * 4, MAX_RETRY_DELAY);
      }
      if (options.fallback !== false && !warned) {
        warned = true;
        const script = error?.workerScript
          ?? (options.createWorker ? 'custom worker' : `worker.js from ${import.meta.url}`);
        console.warn(`Draco worker startup failed (${script}). Tasks can continue on the calling thread.`, error);
      }
    }
    retire(slot, error);
    dispatch();
  }

  function open() {
    const slot = { ready: false, task: undefined };
    slot.started = new Promise((resolve, reject) => {
      slot.resolveReady = resolve;
      slot.rejectReady = reject;
    });
    // Work can open a slot without a preload caller waiting for it.
    slot.started.catch(() => {});
    slots.push(slot);
    // Let the worker load its script while wasm is in flight. A slow fetch
    // must not consume the worker's startup budget or trigger fallback.
    const loading = load();
    loading.then(() => {
      if (!slots.includes(slot)) return;
      slot.timer = setTimeout(() => failed(slot, new Error('the worker did not become ready in time')), STARTUP_TIMEOUT);
    }, (error) => {
      if (slots.includes(slot)) retire(slot, error);
    });
    spawn(options.createWorker).then(async (worker) => {
      if (!slots.includes(slot)) {
        worker.terminate();
        return;
      }
      slot.worker = worker;
      worker.listen((message) => receive(slot, message), (error) => failed(slot, error));
      const compiledModule = await loading;
      if (slots.includes(slot)) worker.post({ type: 'init', module: compiledModule });
    }).catch((error) => failed(slot, error));
    return slot;
  }

  function receive(slot, message) {
    if (!slots.includes(slot)) return;
    if (message.type === 'ready') {
      clearTimeout(slot.timer);
      slot.ready = true;
      startupError = undefined;
      retryAfter = 0;
      retryDelay = RETRY_DELAY;
      slot.resolveReady();
    } else if (message.type === 'init-error') {
      failed(slot, workerError(message.error));
      return;
    } else {
      const task = slot.task;
      if (!task || task.id !== message.id) return;
      slot.task = undefined;
      if ('error' in message) {
        const error = workerError(message.error);
        task.reject(error);
        if (error instanceof WebAssembly.RuntimeError) retire(slot, error);
      } else {
        task.resolve(message.result);
      }
    }
    if (slots.includes(slot)) {
      if (slots.indexOf(slot) >= limit) retire(slot);
      else if (!slot.task) slot.worker.busy(false);
    }
    dispatch();
  }

  function send(slot, task) {
    queue.delete(task);
    try {
      slot.worker.post({ id: task.id, task: task.name, args: task.args }, task.buffers);
      slot.task = task;
      slot.worker.busy(true);
    } catch (error) {
      task.reject(error);
    }
  }

  const requiresWorker = () => limit > 0 && options.fallback === false;
  const unavailable = () => startupError ?? new Error('workers are unavailable');

  function runHere(task) {
    queue.delete(task);
    if (requiresWorker()) return task.reject(unavailable());
    onThisThread().then(() => {
      if (disposed) throw disposedError();
      task.signal?.throwIfAborted();
      return tasks[task.name](...task.args);
    }).then(task.resolve, task.reject);
  }

  function dispatch() {
    if (disposed || !module || queue.size === 0) return;
    const available = slots.slice(0, limit);
    for (const slot of available) {
      while (slot.ready && !slot.task && queue.size) send(slot, queue.values().next().value);
    }
    const starting = available.filter((slot) => !slot.ready).length;
    if (workersAvailable(options.createWorker) && Date.now() >= retryAfter) {
      const count = Math.min(limit - slots.length, queue.size - starting);
      for (let i = 0; i < count; i++) open();
    }
    if (slots.slice(0, limit).length === 0) {
      for (const task of queue) runHere(task);
    }
  }

  async function run(name, args = [], { transfer = false, signal } = {}) {
    if (disposed) throw disposedError();
    if (!Object.hasOwn(tasks, name) || typeof tasks[name] !== 'function') {
      throw new TypeError(`no task named ${name}`);
    }
    signal?.throwIfAborted();
    const { sent, buffers } = outgoing(args, transfer);
    return new Promise((resolve, reject) => {
      const settle = (done) => (value) => {
        queue.delete(task);
        unsettled.delete(task);
        signal?.removeEventListener('abort', onAbort);
        done(value);
      };
      const onAbort = () => task.reject(signal.reason);
      const task = {
        id: nextId++, name, args: sent, buffers, signal,
        resolve: settle(resolve), reject: settle(reject),
      };
      unsettled.add(task);
      queue.add(task);
      signal?.addEventListener('abort', onAbort, { once: true });
      load().then(dispatch).catch(task.reject);
    });
  }

  return {
    run,
    async preload(workers = limit) {
      workerLimit(workers);
      if (disposed) throw disposedError();
      if (limit === 0 || !workersAvailable(options.createWorker)) {
        if (requiresWorker()) throw unavailable();
        await onThisThread();
        if (disposed) throw disposedError();
        return;
      }
      const loading = load();
      const count = Math.min(workers, limit);
      while (slots.length < count) open();
      await Promise.all([loading, ...slots.slice(0, count).map((slot) => slot.started)]);
      if (disposed) throw disposedError();
    },
    setWorkerLimit(workers) {
      limit = workerLimit(workers);
      for (const slot of slots.slice(limit)) {
        if (!slot.task) retire(slot, new Error('the worker limit was reduced'));
      }
      dispatch();
    },
    get workerLimit() {
      return limit;
    },
    dispose() {
      disposed = true;
      const error = disposedError();
      for (const slot of [...slots]) retire(slot, error);
      for (const task of unsettled) task.reject(error);
    },
  };
}
