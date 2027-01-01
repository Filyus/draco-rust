// Runs against the installed tarball. Control the wasm response and worker
// messages separately so the assertions do not depend on network timing.
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { mock } from 'node:test';
import { setImmediate as flush } from 'node:timers/promises';
import { createPool } from '@draco-rust/decoder/mesh/pool';

const wasm = await readFile(new URL(import.meta.resolve('@draco-rust/decoder/mesh/index_bg.wasm')));
const module = await WebAssembly.compile(wasm);

class WorkerStub extends EventTarget {
  closed = false;
  initialized = Promise.withResolvers();
  posted = Promise.withResolvers();

  postMessage(message) {
    assert.ok(!this.closed);
    if (message.type === 'init') this.initialized.resolve(message.module);
    else this.posted.resolve(message.id);
  }

  reply(data) {
    this.dispatchEvent(new MessageEvent('message', { data }));
  }

  terminate() {
    this.closed = true;
  }
}

function setup(options = {}) {
  const workers = [];
  const pool = createPool({
    wasm: module, workers: 4, fallback: false, ...options,
    createWorker() {
      const worker = new WorkerStub();
      workers.push(worker);
      return worker;
    },
  });
  return { workers, pool };
}

{
  const response = Promise.withResolvers();
  const fetch = mock.method(globalThis, 'fetch', () => response.promise);
  mock.timers.enable({ apis: ['Date', 'setTimeout'] });
  const { pool, workers } = setup({ wasm: '/delayed.wasm' });
  try {
    const first = pool.preload(2);
    assert.equal(workers.length, 2, 'start workers before returning control to the caller');
    const all = pool.preload();
    assert.equal(workers.length, 4);
    await flush();
    mock.timers.tick(15_000);
    assert.ok(workers.every(worker => !worker.closed), 'slow wasm is not a worker timeout');
    assert.equal(fetch.mock.callCount(), 1);
    response.resolve(new Response(wasm));
    const modules = await Promise.all(workers.map(worker => worker.initialized.promise));
    assert.ok(modules[0] instanceof WebAssembly.Module);
    assert.ok(modules.every(value => value === modules[0]));
    workers.slice(0, 2).forEach(worker => worker.reply({ type: 'ready' }));
    await first;
    pool.setWorkerLimit(2);
    await assert.rejects(all, /limit was reduced/);
    pool.setWorkerLimit(1);
    assert.deepEqual(workers.map(worker => worker.closed), [false, true, true, true]);
  } finally {
    pool.dispose();
    fetch.mock.restore();
    mock.timers.reset();
  }
}

{
  const fetch = mock.method(globalThis, 'fetch', async () => new Response(null, { status: 503 }));
  const { pool, workers } = setup({ wasm: '/retry.wasm', workers: 2 });
  try {
    await assert.rejects(pool.preload(), /503/);
    assert.equal(workers.length, 2);
    assert.ok(workers.every(worker => worker.closed));
    fetch.mock.mockImplementation(async () => new Response(wasm));
    const retry = pool.preload(1);
    await workers[2].initialized.promise;
    workers[2].reply({ type: 'ready' });
    await retry;
    assert.equal(fetch.mock.callCount(), 2);
  } finally {
    pool.dispose();
    fetch.mock.restore();
  }
}

{
  const { pool, workers } = setup();
  await pool.preload(0);
  assert.equal(workers.length, 0);
  const pending = pool.preload(1);
  pool.dispose();
  await assert.rejects(pending, /disposed/);
  await flush();
  assert.ok(workers[0].closed);
}

{
  const { pool, workers } = setup({ workers: 1 });
  mock.timers.enable({ apis: ['Date', 'setTimeout'] });
  try {
    const bytes = new Uint8Array();
    for (const delay of [5_000, 20_000, 80_000, 300_000, 300_000]) {
      const before = workers.length;
      const task = pool.decode(bytes);
      await flush();
      assert.equal(workers.length, before + 1, 'retry once the pause expires');
      const worker = workers.at(-1);
      await worker.initialized.promise;
      mock.timers.tick(9_999);
      assert.ok(!worker.closed);
      mock.timers.tick(1);
      assert.ok(worker.closed, 'terminate a silent worker');
      await assert.rejects(task, /ready in time/);
      mock.timers.tick(delay - 1);
      await assert.rejects(pool.decode(bytes), /ready in time/);
      assert.equal(workers.length, before + 1);
      mock.timers.tick(1);
    }
  } finally {
    mock.timers.reset();
    pool.dispose();
  }
}

{
  const { pool, workers } = setup({ workers: 1 });
  const bytes = new Uint8Array();
  try {
    const start = pool.preload();
    const first = workers[0];
    await first.initialized.promise;
    first.reply({ type: 'ready' });
    await start;
    const trapped = pool.decode(bytes);
    const queued = pool.decode(bytes);
    first.reply({ id: await first.posted.promise, error: { name: 'RuntimeError', message: 'trap' } });
    await assert.rejects(trapped, WebAssembly.RuntimeError);
    assert.ok(first.closed);
    const replacement = workers[1];
    await replacement.initialized.promise;
    replacement.reply({ type: 'ready' });
    await replacement.posted.promise;
    replacement.dispatchEvent(new Event('error'));
    await assert.rejects(queued, /worker failed/);
    assert.ok(replacement.closed);
  } finally {
    pool.dispose();
  }
}

{
  const typed = (type) => new Response(wasm, { headers: { 'content-type': type } });
  for (const type of ['application/wasm', 'application/wasm; charset=utf-8', 'text/plain']) {
    const response = typed(type);
    for (let use = 0; use < 2; use++) {
      const { pool, workers } = setup({ wasm: response, workers: 1 });
      const start = pool.preload();
      start.catch(() => workers[0].initialized.reject(new Error(type + ' did not load')));
      assert.ok(await workers[0].initialized.promise instanceof WebAssembly.Module);
      pool.dispose();
      await assert.rejects(start, /disposed/);
    }
  }
}
