// The pool owns the queue. A worker holds one task, or several small ones, so
// that it keeps working while the calling thread is too busy to read replies.
// The rest waits here, where an idle worker can take it and cancellation can
// remove it.
import init from './index.js';
import * as tasks from './tasks.js';
import { compileWasm } from './load-wasm.js';
import { outgoing } from './worker-input.js';
import { spawn, workersAvailable } from './worker-client.js';

const defaultWorkers = () =>
  Math.max(1, Math.min(4, (globalThis.navigator?.hardwareConcurrency ?? 4) - 1));
// A worker starts in well under a second. On a page that keeps blocking,
// Firefox needs more than five turns to deliver its first reply.
const STARTUP_TICKS = 10;
const STARTUP_TICK = 1_000;
// The most input a worker holds in several tasks. Decoding takes 1 to 10 ms per
// 256 KiB, so this lasts for about one slow frame. Holding more gains little
// and leaves more work that cancellation cannot stop.
const HELD_BYTES = 2 * 1024 * 1024;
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
    const held = [...slot.tasks.values()].filter((task) => unsettled.has(task));
    if (held.length === 0) return;
    const waiting = [...queue];
    queue.clear();
    for (const task of [...held, ...waiting]) queue.add(task);
  }

  // Count turns of the event loop instead of elapsed time. A page that blocks
  // for the whole budget has not yet had a chance to read the worker's reply.
  function limitStartup(slot) {
    let ticks = 0;
    const tick = () => {
      if (++ticks === STARTUP_TICKS) failed(slot, new Error('the worker did not become ready in time'));
      else slot.timer = setTimeout(tick, STARTUP_TICK);
    };
    slot.timer = setTimeout(tick, STARTUP_TICK);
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
    // A worker runs its tasks in order, so only the first can have failed it.
    // The ones behind it have copies here and go back to the queue.
    const [running] = slot.tasks.values();
    if (running) {
      slot.tasks.delete(running.id);
      running.reject(error);
    }
    retire(slot, error);
    dispatch();
  }

  function open() {
    const slot = { ready: false, tasks: new Map(), bytes: 0 };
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
      if (slots.includes(slot)) limitStartup(slot);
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
      const task = slot.tasks.get(message.id);
      if (!task) return;
      slot.tasks.delete(task.id);
      slot.bytes -= task.bytes;
      if ('error' in message) {
        const error = workerError(message.error);
        task.reject(error);
        if (error instanceof WebAssembly.RuntimeError) retire(slot, error);
      } else {
        task.resolve(message.result);
      }
    }
    if (slots.includes(slot) && slot.tasks.size === 0) {
      if (slots.indexOf(slot) >= limit) retire(slot);
      else slot.worker.busy(false);
    }
    dispatch();
  }

  function send(slot, task) {
    queue.delete(task);
    try {
      // A task behind another must survive that one's crash, and posting
      // detaches its input.
      const spare = slot.tasks.size > 0 ? outgoing(task.args, false) : undefined;
      slot.worker.post({ id: task.id, task: task.name, args: task.args }, task.buffers);
      if (spare) {
        task.args = spare.sent;
        task.buffers = spare.buffers;
      }
      slot.tasks.set(task.id, task);
      slot.bytes += task.bytes;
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

  const nextTask = () => queue.values().next().value;

  // Small tasks go to the least loaded worker until the next one does not fit.
  function sendAhead(ready) {
    while (queue.size) {
      const slot = ready.reduce((least, other) => (other.bytes < least.bytes ? other : least));
      const task = nextTask();
      if (slot.bytes + task.bytes > HELD_BYTES) return;
      send(slot, task);
    }
  }

  function dispatch() {
    if (disposed || !module || queue.size === 0) return;
    const available = slots.slice(0, limit);
    for (const slot of available) {
      while (slot.ready && slot.tasks.size === 0 && queue.size) send(slot, nextTask());
    }
    const starting = available.filter((slot) => !slot.ready).length;
    if (workersAvailable(options.createWorker) && Date.now() >= retryAfter) {
      const count = Math.min(limit - slots.length, queue.size - starting);
      for (let i = 0; i < count; i++) open();
    }
    const active = slots.slice(0, limit);
    if (active.length === 0) {
      for (const task of queue) runHere(task);
    } else if (active.every((slot) => slot.ready)) {
      // Workers still starting get a share of the queue once they are ready.
      sendAhead(active);
    }
  }

  async function run(name, args = [], { transfer = false, signal } = {}) {
    if (disposed) throw disposedError();
    if (!Object.hasOwn(tasks, name) || typeof tasks[name] !== 'function') {
      throw new TypeError(`no task named ${name}`);
    }
    signal?.throwIfAborted();
    const { sent, buffers, bytes } = outgoing(args, transfer);
    return new Promise((resolve, reject) => {
      const settle = (done) => (value) => {
        queue.delete(task);
        unsettled.delete(task);
        signal?.removeEventListener('abort', onAbort);
        done(value);
      };
      const onAbort = () => task.reject(signal.reason);
      const task = {
        id: nextId++, name, args: sent, buffers, bytes, signal,
        resolve: settle(resolve), reject: settle(reject),
      };
      unsettled.add(task);
      queue.add(task);
      signal?.addEventListener('abort', onAbort, { once: true });
      load().then(dispatch).catch(task.reject);
    });
  }

  async function start(workers) {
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
  }

  return {
    run,
    preload(workers = limit) {
      const started = start(workers);
      // Warming up is optional, so a caller may ignore the promise.
      started.catch(() => {});
      return started;
    },
    setWorkerLimit(workers) {
      limit = workerLimit(workers);
      for (const slot of slots.slice(limit)) {
        if (slot.tasks.size === 0) retire(slot, new Error('the worker limit was reduced'));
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
