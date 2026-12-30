// Compare two revisions of the pool on the same built /mesh entry.
// Run after build-tool --npm. Arguments are base, candidate, rounds and
// milliseconds of synchronous work between preload and mesh arrival.
import { chromium } from '@playwright/test';
import { execFileSync } from 'node:child_process';
import { readFile } from 'node:fs/promises';
import { createServer } from 'node:http';
import { fileURLToPath } from 'node:url';

const [base = 'a30b407a', candidate = 'HEAD', rounds = '10', busy = '50'] = process.argv.slice(2);
const root = new URL('../../', import.meta.url);
const entry = new URL('web/npm/dist/decoder/mesh/', root);
const pool = ref => execFileSync('git', ['show', ref + ':web/npm/shared/pool-core.js'], {
  cwd: fileURLToPath(root),
});
const sources = { base: pool(base), candidate: pool(candidate), control: pool(base) };
const assets = new Map();
for (const name of ['pool.js', 'index.js', 'tasks.js', 'worker-input.js', 'worker-client.js',
  'worker.js', 'load-wasm.js', 'load-decoder.js', 'index_bg.wasm']) {
  assets.set(name, await readFile(new URL(name, entry)));
}
assets.set('mesh.drc', await readFile(new URL('testdata/quad_test_cpp.drc', root)));
assets.set('', '<!doctype html><title>Preload</title>');

const server = createServer(({ url }, res) => {
  const [, arm, file] = url.split('/');
  const body = file === 'pool-core.js' ? sources[arm] : assets.get(file);
  if (!body) return res.writeHead(404).end();
  const type = file.endsWith('.js') ? 'text/javascript' : file.endsWith('.wasm')
    ? 'application/wasm' : file ? 'application/octet-stream' : 'text/html';
  res.writeHead(200, { 'Content-Type': type, 'Cache-Control': 'no-store' }).end(body);
});

async function sample(browser, arm) {
  const page = await browser.newPage();
  try {
    await page.goto('http://127.0.0.1:' + server.address().port + '/' + arm + '/');
    return await page.evaluate(async delay => {
      const { createPool } = await import('./pool.js');
      const bytes = await (await fetch('./mesh.drc')).arrayBuffer();
      const pool = createPool({ workers: 4, fallback: false });
      try {
        const ready = pool.preload(4);
        const until = performance.now() + delay;
        while (performance.now() < until) { /* simulate synchronous rendering work */ }
        const start = performance.now();
        const tasks = Array.from({ length: 4 }, () => pool.decode(bytes));
        const results = await Promise.all(tasks);
        const elapsed = performance.now() - start;
        await ready;
        if (results.some(result => !result.success || !result.index.length)) throw new Error('decode failed');
        return elapsed;
      } finally {
        pool.dispose();
      }
    }, Number(busy));
  } finally {
    await page.close();
  }
}

const browser = await chromium.launch();
try {
  await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
  console.log({ chromium: browser.version(), base, candidate, rounds, busy });
  const samples = [];
  const order = Object.keys(sources);
  for (let i = 0; i <= Number(rounds); i++) {
    const round = {};
    for (const arm of order) round[arm] = await sample(browser, arm);
    if (i) samples.push(round);
    order.push(order.shift());
  }
  const summary = values => {
    const sorted = values.sort((a, b) => a - b);
    const n = sorted.length;
    const median = (sorted[Math.floor((n - 1) / 2)] + sorted[Math.floor(n / 2)]) / 2;
    return [sorted[0], median, sorted[n - 1]].map(x => x.toFixed(1)).join(' / ');
  };
  for (const arm of order) {
    console.log(arm, 'min / median / max (ms)', summary(samples.map(r => r[arm])));
    if (arm !== 'base') {
      console.log('paired delta (ms)', summary(samples.map(r => r[arm] - r.base)),
        'faster in', samples.filter(r => r[arm] < r.base).length);
    }
  }
} finally {
  server.close();
  await browser.close();
}
