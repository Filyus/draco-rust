// Build consumers of the packed artifact. A decode on the calling thread
// also succeeds, so each page checks that both results came from a worker.
import { expect, test } from '@playwright/test';
import { execFileSync, spawn } from 'node:child_process';
import { copyFile, mkdir, mkdtemp, readdir, readFile, rm, writeFile } from 'node:fs/promises';
import { createServer } from 'node:http';
import type { AddressInfo } from 'node:net';
import { tmpdir } from 'node:os';
import { extname, join, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const dist = fileURLToPath(new URL('../npm/dist/decoder/', import.meta.url));
const fixture = fileURLToPath(new URL('../../testdata/quad_test_cpp.drc', import.meta.url));
const entry = `
import { decodeDraco, loadDecoder } from '@draco-rust/decoder/mesh';
import { createDecoderPool } from '@draco-rust/decoder/mesh/pool';
import { DRACOLoader } from '@draco-rust/decoder/mesh/three';

export async function decode() {
  const buffer = await (await fetch('/mesh.drc')).arrayBuffer();
  const warm = window.location.search === '?preload';
  const pool = createDecoderPool({ workers: warm ? 2 : 1 });
  const loader = new DRACOLoader(undefined, { pool });
  try {
    if (warm) await pool.preload();
    await loadDecoder();
    const direct = decodeDraco(new Uint8Array(buffer), []);
    if (!direct.success) throw new Error(direct.error);
    const result = await pool.decode(buffer);
    if (!result.success || !result.index?.length) throw new Error(result.error ?? 'empty mesh');
    if (result.pointCount !== direct.pointCount) throw new Error('point count mismatch');
    const geometry = await new Promise((resolve, reject) => loader.parse(buffer, resolve, reject));
    if (geometry.index.count !== result.index.length) throw new Error('index count mismatch');
    window.testResult = 'decoded';
  } finally {
    loader.dispose();
    pool.dispose();
  }
}
`;
const run = "decode().catch(error => { window.testResult = String(error); });";
const types: Record<string, string> = {
  '.html': 'text/html',
  '.js': 'text/javascript',
  '.wasm': 'application/wasm',
};
let project: string;

function npm(args: string[]) {
  if (!process.env.npm_execpath) throw new Error('run with npm run test:npm-bundlers');
  return execFileSync(process.execPath, [process.env.npm_execpath, ...args], {
    cwd: project, encoding: 'utf8', timeout: 120_000,
  }).trim();
}

function cli(module: string, args: string[], cwd = project) {
  return execFileSync(process.execPath, [join(project, 'node_modules', module), ...args], {
    cwd, timeout: 120_000, env: { ...process.env, NEXT_TELEMETRY_DISABLED: '1' },
  });
}

async function serve(root: string, csp?: string) {
  const server = createServer(async (req, res) => {
    try {
      const path = new URL(req.url ?? '/', 'http://localhost').pathname;
      const file = path === '/mesh.drc' ? fixture : resolve(root, path === '/' ? 'index.html' : `.${path}`);
      if (file !== fixture && relative(root, file).startsWith('..')) throw new Error('invalid path');
      const bytes = await readFile(file);
      if (csp) res.setHeader('content-security-policy', csp);
      res.writeHead(200, {
        'content-type': types[extname(file)] ?? 'application/octet-stream',
        'access-control-allow-origin': '*',
      });
      res.end(bytes);
    } catch {
      res.writeHead(404).end();
    }
  });
  await new Promise<void>((ready) => server.listen(0, '127.0.0.1', ready));
  const port = (server.address() as AddressInfo).port;
  return { origin: `http://127.0.0.1:${port}`, port, close: () => server.close() };
}

test.beforeAll(async () => {
  project = await mkdtemp(join(tmpdir(), 'draco-npm-bundlers-'));
  await writeFile(join(project, 'package.json'), '{"private":true,"type":"module"}');
  const tarball = npm(['pack', '--silent', dist]);
  const versions = [
    'vite@8.4.6', 'vite-six@npm:vite@6.4.2', 'vite-seven@npm:vite@7.3.8',
    'webpack@5.114.5', 'webpack-cli@6.0.1', '@rspack/cli@2.4.0', '@rspack/core@2.4.0',
    'next@16.5.3', 'react@19.3.1', 'react-dom@19.3.1', 'three@0.186.1',
  ];
  npm(['install', '--no-audit', '--no-fund', '--prefer-offline', `./${tarball}`, ...versions]);
  await writeFile(join(project, 'decode.js'), entry);
  await writeFile(join(project, 'main.js'), `import { decode } from './decode.js'; ${run}`);
  await writeFile(join(project, 'index.html'), '<script type="module" src="/main.js"></script>');
});

test.afterAll(async () => {
  if (project) await rm(project, { recursive: true, force: true });
});

test.beforeEach(async ({ page }) => {
  await page.addInitScript(() => {
    let replies = 0;
    let starts = 0;
    Object.defineProperty(window, 'workerStarts', { get: () => starts });
    Object.defineProperty(window, 'workerReplies', { get: () => replies });
    window.Worker = class extends Worker {
      constructor(url: string | URL, options?: WorkerOptions) {
        super(url, options);
        starts++;
        this.addEventListener('message', ({ data }) => {
          if (data.result?.success) replies++;
        });
      }
    };
  });
});

for (const name of ['vite', 'vite-six', 'vite-seven', 'vite-cdn', 'webpack', 'webpack-cdn', 'rspack']) {
  test(`${name} production worker`, async ({ page }) => {
    const output = join(project, name);
    const assets = await serve(output);
    const cdn = name.endsWith('-cdn');
    const origin = cdn ? await serve(output) : assets;
    try {
      if (name.startsWith('webpack') || name === 'rspack') {
        const command = name === 'rspack' ? '@rspack/cli/bin/rspack.js' : 'webpack-cli/bin/cli.js';
        const publicPath = cdn ? [ '--output-public-path', `${assets.origin}/` ] : [];
        cli(command, ['--mode', 'production', '--entry', './main.js', '--output-path', output, ...publicPath]);
        for (const file of await readdir(output)) {
          if (file.endsWith('.js')) {
            const script = await readFile(join(output, file), 'utf8');
            expect(script.includes('file:///'), `${file} names the build machine`).toBe(false);
          }
        }
        await writeFile(join(output, 'index.html'), `<script defer src="${cdn ? assets.origin : ''}/main.js"></script>`);
      } else {
        cli(`${name === 'vite-cdn' ? 'vite' : name}/bin/vite.js`, [
          'build', '--outDir', output, '--base', cdn ? `${assets.origin}/` : '/',
        ]);
      }
      await page.goto(origin.origin);
      await expect.poll(() => page.evaluate(() => Reflect.get(window, 'testResult'))).toBe('decoded');
      await expect.poll(() => page.evaluate(() => Reflect.get(window, 'workerReplies'))).toBe(2);
    } finally {
      assets.close();
      if (origin !== assets) origin.close();
    }
  });
}

test('preload starts the full pool while the wasm response is pending', async ({ page }) => {
  const output = join(project, 'vite-preload');
  cli('vite/bin/vite.js', ['build', '--outDir', output]);
  const { origin, close } = await serve(output);
  let release!: () => void;
  const gate = new Promise<void>(resolve => { release = resolve; });
  try {
    await page.route('**/*.wasm', async route => {
      await gate;
      await route.continue();
    });
    const request = page.waitForRequest('**/*.wasm');
    await page.goto(origin + '/?preload', { waitUntil: 'domcontentloaded' });
    await request;
    await expect.poll(() => page.evaluate(() => Reflect.get(window, 'workerStarts'))).toBe(2);
    release();
    await expect.poll(() => page.evaluate(() => Reflect.get(window, 'testResult'))).toBe('decoded');
    expect(await page.evaluate(() => Reflect.get(window, 'workerReplies'))).toBe(2);
  } finally {
    release();
    close();
  }
});

test('a CSP-blocked worker keeps decoding on the calling thread', async ({ page }) => {
  const output = join(project, 'vite-csp');
  cli('vite/bin/vite.js', ['build', '--outDir', output]);
  const { origin, close } = await serve(output, "script-src 'self' 'wasm-unsafe-eval'; worker-src 'none'");
  const messages: string[] = [];
  page.on('console', message => {
    if (message.type() === 'warning') messages.push(message.text());
  });
  try {
    await page.goto(origin);
    await expect.poll(() => page.evaluate(() => Reflect.get(window, 'testResult'))).toBe('decoded');
    expect(await page.evaluate(() => Reflect.get(window, 'workerReplies'))).toBe(0);
    expect(messages.filter(message => message.includes('Draco worker startup failed'))).toHaveLength(1);
  } finally {
    close();
  }
});

for (const bundler of ['turbopack', 'webpack']) {
  test(`Next.js ${bundler} production worker`, async ({ page, request }) => {
    const app = join(project, `next-${bundler}`);
    await mkdir(join(app, 'app'), { recursive: true });
    await mkdir(join(app, 'public'));
    await copyFile(fixture, join(app, 'public', 'mesh.drc'));
    await copyFile(join(project, 'decode.js'), join(app, 'app', 'decode.js'));
    await writeFile(join(app, 'app', 'layout.jsx'),
      'export default function Layout({ children }) { return <html><body>{children}</body></html>; }');
    await writeFile(join(app, 'app', 'page.jsx'), `
      'use client';
      import { useEffect } from 'react';
      export default function Page() {
        useEffect(() => { import('./decode.js').then(({ decode }) => { ${run} }); }, []);
        return null;
      }
    `);
    const next = 'next/dist/bin/next';
    cli(next, ['build', `--${bundler}`], app);
    const { port, close, origin } = await serve(app);
    close();
    const server = spawn(process.execPath, [join(project, 'node_modules', next), 'start', '-p', String(port)], {
      cwd: app, env: { ...process.env, NEXT_TELEMETRY_DISABLED: '1' }, stdio: 'ignore',
    });
    try {
      await expect.poll(async () => {
        try {
          return (await request.get(origin)).status();
        } catch {
          return 0;
        }
      }, { timeout: 15_000 }).toBe(200);
      await page.goto(origin);
      await expect.poll(() => page.evaluate(() => Reflect.get(window, 'testResult'))).toBe('decoded');
      await expect.poll(() => page.evaluate(() => Reflect.get(window, 'workerReplies'))).toBe(2);
    } finally {
      server.kill();
    }
  });
}
