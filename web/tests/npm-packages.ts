/**
 * The `@draco-rust/*` packages as a consumer gets them.
 *
 * Packs what `build-tool --npm` left in `web/npm/dist`, installs the tarballs
 * into a scratch project, and imports every entry through the package's own
 * `exports` map: each decoder entry decodes what it claims and refuses what it
 * leaves out, the encoder's output decodes back, each glTF entry reads a Draco
 * GLB and writes it out again, and FBX round-trips a mesh.
 *
 *   cargo run --manifest-path build-tool/Cargo.toml -- --npm
 *   npm run test:npm-packages
 */
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { copyFileSync, existsSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const dist = fileURLToPath(new URL('../npm/dist/', import.meta.url));
const testdata = fileURLToPath(new URL('../../testdata/', import.meta.url));
const packages = ['decoder', 'encoder', 'gltf', 'fbx', 'obj', 'ply', 'stl'];
const version = readFileSync(fileURLToPath(new URL('../npm/VERSION', import.meta.url)), 'utf8').trim();
for (const name of packages) {
  const manifest = join(dist, name, 'package.json');
  assert.ok(existsSync(manifest), `web/npm/dist/${name} is missing; build it with build-tool --npm`);
  // One version across the packages, and each says what it was built from.
  const { version: built, 'draco-rust': from, engines, sideEffects } = JSON.parse(readFileSync(manifest, 'utf8'));
  assert.equal(engines.node, '^20.16.0 || ^22.3.0 || >=23');
  assert.deepEqual(sideEffects, ['**/worker.js']);
  assert.equal(built, version, `@draco-rust/${name} is ${built}, web/npm/VERSION says ${version}`);
  assert.match(from.commit, /^[0-9a-f]{8}(-dirty)?$/);
  for (const crate of ['draco-core', 'draco-io', 'draco-gltf']) assert.match(from[crate], /^\d+\.\d+\.\d+/);
}

const project = mkdtempSync(join(tmpdir(), 'draco-npm-'));
// Under `npm run`, npm names its own entry point, which runs without a shell.
const npmCli = process.env.npm_execpath;
const run = (args: string[], cwd: string) =>
  (npmCli
    ? execFileSync(process.execPath, [npmCli, ...args], { cwd, stdio: ['ignore', 'pipe', 'inherit'] })
    : execFileSync('npm', args, { cwd, stdio: ['ignore', 'pipe', 'inherit'], shell: process.platform === 'win32' })
  ).toString();
try {
  for (const name of packages) run(['pack', '--silent', '--pack-destination', project], join(dist, name));
  // three, the decoder's optional peer, from this repository's own install.
  run(['pack', '--silent', '--pack-destination', project], fileURLToPath(new URL('../node_modules/three/', import.meta.url)));
  writeFileSync(join(project, 'package.json'), JSON.stringify({ name: 'consumer', private: true, type: 'module' }));
  const tarballs = readdirSync(project).filter((file) => file.endsWith('.tgz'));
  assert.equal(tarballs.length, packages.length + 1);
  run(['install', '--silent', '--no-audit', '--no-fund', '--offline', ...tarballs.map((file) => `./${file}`)], project);

  writeFileSync(join(project, 'types.mts'), `
import { decodeDraco } from '@draco-rust/decoder/mesh';
import { decode_draco as decodeAny } from '@draco-rust/decoder';
import { decode_draco as decodeLegacy } from '@draco-rust/decoder/legacy';
import { createPool as cloudPool } from '@draco-rust/decoder/point-cloud/pool';
import {
  createDecoderPool, type DracoAttributeRequest, type ExactRequests, type PoolOptions,
} from '@draco-rust/decoder/mesh/pool';
import { readDracoHeader } from '@draco-rust/decoder/header';
declare const bytes: Uint8Array;
const header = readDracoHeader(bytes);
const headerKind: 'mesh' | 'point_cloud' = header.geometry;
const result = decodeDraco(bytes, [{ id: 0, name: 'position', type: 'Float32Array' }]);
if (!result.success) {
  const code: string = result.code;
  throw new Error(result.error);
}
const array: Float32Array<ArrayBuffer> = result.attributes[0].array;
const label: 'position' = result.attributes[0].name;
new Blob([array]);
const index: Uint32Array<ArrayBuffer> = result.index;
const options: PoolOptions = { workers: 0, fallback: false };
const pool = createDecoderPool(options);
async function readGeometry(id: number) {
  const r = await pool.decode(bytes, [{ id, type: 'Float32Array' }]);
  if (!r.success) throw new Error(r.error);
  if (r.attributes[0].itemSize !== 3) throw new Error('expected XYZ');
  return { positions: r.attributes[0].array, indices: r.index };
}
function decodeMesh<const R extends readonly DracoAttributeRequest[] & ExactRequests<R>>(data: ArrayBuffer, requests: R) {
  return pool.decode(data, requests);
}
const wrapped = await decodeMesh(new ArrayBuffer(0), [{ id: 0, name: 'position', type: 'Float32Array' }]);
if (wrapped.success) {
  const array: Float32Array<ArrayBuffer> = wrapped.attributes[0].array;
  const label: 'position' = wrapped.attributes[0].name;
}
// @ts-expect-error The wrapper rejects misspelt keys too.
decodeMesh(new ArrayBuffer(0), [{ id: 0, typ: 'Float32Array' }]);
const geometry: { positions: Float32Array; indices: Uint32Array } = await readGeometry(0);
const compact = await pool.decode(bytes, [], { index: 'auto' });
if (compact.success) {
  const indices: Uint16Array | Uint32Array = compact.index;
  // @ts-expect-error Compact indices can also be sixteen bits.
  const wide: Uint32Array = compact.index;
}
declare const flag: boolean;
const selectedOptions = flag ? { index: 'auto' as const } : { maxFaces: 10 };
const selectedRequests = flag ? [{ id: 0, type: 'Float32Array' as const }] : [{ semantic: 'COLOR' as const }];
declare const disjoint: { index: 'auto' } | { maxFaces: number };
const conditional = decodeDraco(bytes, selectedRequests, selectedOptions);
const conditionalPool = await pool.decode(bytes, selectedRequests, selectedOptions);
const explicitUnion = await pool.decode(bytes, [], disjoint);
if (conditional.success && conditionalPool.success && explicitUnion.success) {
  const indices: Uint16Array | Uint32Array = conditional.index;
  // @ts-expect-error One branch permits compact indices.
  const directWide: Uint32Array = conditional.index;
  // @ts-expect-error The pool accepts the same union.
  const pooledWide: Uint32Array = conditionalPool.index;
  // @ts-expect-error The index key need not be common to all members.
  const explicitWide: Uint32Array = explicitUnion.index;
}
declare const badOptions: { index: 'auto' } | { maxFaces: number; maxFace: number };
// @ts-expect-error A typo in just one member must still be rejected.
pool.decode(bytes, [], badOptions);
const cloud = await cloudPool().decode(bytes);
if (cloud.success) {
  const indices: null = cloud.index;
  const kind: 'point_cloud' = cloud.geometry;
}
for (const mixed of [decodeAny(bytes), decodeLegacy(bytes)]) {
  if (!mixed.success) continue;
  // @ts-expect-error Both entries also accept point clouds.
  const wide: Uint32Array = mixed.index;
  if (mixed.geometry === 'mesh') {
    const indices: Uint32Array = mixed.index;
  }
}
const pooled = await createDecoderPool(options).decode(bytes, [{ metadataName: 'label', type: 'Uint8Array' }]);
if (pooled.success) {
  const array: Uint8Array<ArrayBuffer> = pooled.attributes[0].array;
  new Blob([array]);
}
// @ts-expect-error A request needs a selector.
decodeDraco(bytes, [{ type: 'Float32Array' }]);
// @ts-expect-error The decoder cannot convert to Float64Array.
decodeDraco(bytes, [{ id: 0, type: 'Float64Array' }]);
// @ts-expect-error Reject misspelt request keys even after a valid request.
decodeDraco(bytes, [{ id: 0 }, { id: 1, typ: 'Float32Array' }]);
// @ts-expect-error A misspelt ceiling would leave the default limit in effect.
decodeDraco(bytes, [], { index: 'auto', maxFace: 1 });
// @ts-expect-error Pooled requests follow the same rules.
pool.decode(bytes, [{ id: 0, typ: 'Float32Array' }]);
// @ts-expect-error Task options must not mask a misspelt decode option.
pool.decode(bytes, [], { transfer: true, maxFace: 1 });
`);
  const tsc = fileURLToPath(new URL('../node_modules/typescript/bin/tsc', import.meta.url));
  execFileSync(process.execPath, [
    tsc, '--noEmit', '--strict', '--module', 'nodenext', '--lib', 'es2022,dom', 'types.mts',
  ], { cwd: project, stdio: 'inherit' });

  copyFileSync(new URL('./npm-workers.mjs', import.meta.url), join(project, 'npm-workers.mjs'));
  execFileSync(process.execPath, ['npm-workers.mjs'], { cwd: project, stdio: 'inherit', timeout: 30_000 });

  writeFileSync(join(project, 'consumer.mjs'), `
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import threads from 'node:worker_threads';
// Record actual task replies. A startup warning followed by a successful
// local call must not pass for a working package worker.
const replies = new Set();
const expectedWorkers = new Map();
const NodeWorker = threads.Worker;
threads.Worker = class extends NodeWorker {
  constructor(url, options) {
    super(url, options);
    this.on('message', message => {
      if ('result' in message) replies.add(url.href);
    });
  }
};
const testdata = ${JSON.stringify(testdata)};
const fixture = async (name) => new Uint8Array(await readFile(testdata + name));
const load = async (spec) => {
  const module = await import(spec);
  const wasm = spec.replace(/^(@draco-rust\\/[a-z]+)(\\/.*)?$/, (_, pkg, sub) => pkg + (sub ?? '') + '/index_bg.wasm');
  await module.default({ module_or_path: await readFile(new URL(import.meta.resolve(wasm))) });
  return module;
};

const streams = {
  mesh: await fixture('bunny_cpp_standard.drc'),
  cloud: await fixture('pc_color.drc'),
  legacy: await fixture('test_nm.obj.edgebreaker.1.0.0.drc'),
};
const decoders = {
  '@draco-rust/decoder': { mesh: true, cloud: true, legacy: false },
  '@draco-rust/decoder/mesh': { mesh: true, cloud: false, legacy: false },
  '@draco-rust/decoder/point-cloud': { mesh: false, cloud: true, legacy: false },
  '@draco-rust/decoder/legacy': { mesh: true, cloud: true, legacy: true },
};
const { readDracoHeader } = await import('@draco-rust/decoder/header');
for (const name of ${JSON.stringify(packages)}) {
  const pkg = '@draco-rust/' + name;
  const manifest = JSON.parse(await readFile(new URL(import.meta.resolve(pkg + '/package.json'))));
  for (const [entry, target] of Object.entries(manifest.exports)) {
    if (!target.default?.endsWith('/index.js')) continue;
    const spec = pkg + entry.slice(1) + '/worker.js';
    expectedWorkers.set(spec, import.meta.resolve(spec));
    assert.equal((await load(pkg + entry.slice(1))).version(), manifest.version);
  }
}
assert.equal(readDracoHeader(streams.mesh).geometry, 'mesh');
assert.equal(readDracoHeader(streams.cloud).geometry, 'point_cloud');
assert.deepEqual(readDracoHeader(streams.legacy).version, { major: 2, minor: 0 });
assert.throws(() => readDracoHeader(streams.mesh.subarray(0, 5)), /incomplete/);
for (const [spec, decodes] of Object.entries(decoders)) {
  const { parse_drc_bytes, loadDecoder, decodeDraco, decode_draco } = await import(spec);
  assert.equal(decodeDraco, decode_draco);
  await loadDecoder();
  for (const [kind, bytes] of Object.entries(streams)) {
    const result = parse_drc_bytes(bytes);
    assert.equal(result.success, decodes[kind], spec + ' on a ' + kind + ' stream: ' + result.error);
    if (!result.success) {
      assert.ok(result.error, spec + ' refused a ' + kind + ' stream without saying why');
      continue;
    }
    const { positions, indices } = result.meshes[0];
    assert.equal(decodeDraco(bytes, []).geometry, readDracoHeader(bytes).geometry);
    assert.ok(positions instanceof Float32Array && positions.length > 0);
    assert.ok(indices instanceof Uint32Array);
    assert.equal(indices.length > 0, kind !== 'cloud', spec + ' ' + kind + ' faces');
  }
}

{
  const { parse_drc_bytes } = await load('@draco-rust/decoder');
  const overLimit = parse_drc_bytes(streams.cloud, { max_points: 1 });
  assert.equal(overLimit.success, false, 'parse_drc_bytes enforces a caller point ceiling');
  assert.match(overLimit.error, /limit|points/i);
}

const { encode_draco } = await load('@draco-rust/encoder');
const quad = { positions: new Float32Array([0, 0, 0, 1, 0, 0, 0, 1, 0, 1, 1, 0]), indices: new Uint32Array([0, 1, 2, 2, 1, 3]) };
const encoded = encode_draco(quad, { position_bits: 14 });
assert.ok(encoded.success, encoded.error);
const { parse_drc_bytes, decodeDraco } = await import('@draco-rust/decoder/mesh');
const decoded = parse_drc_bytes(encoded.bytes);
assert.ok(decoded.success, decoded.error);
assert.equal(decoded.meshes[0].indices.length, 6);

const named = encode_draco({
  ...quad,
  extras: [
    { type: 'GENERIC', dataType: 'uint8', uniqueId: 1, components: 1, values: [3, 3, 3, 3], name: 'first' },
    { type: 'GENERIC', dataType: 'uint8', uniqueId: 2, components: 1, values: [7, 7, 7, 7], name: 'second' },
  ],
}, {});
assert.ok(named.success, named.error);
assert.equal(decodeDraco(named.bytes, [{ id: 0, type: 'Float64Array' }]).code, 'INVALID_REQUEST');
assert.equal(decodeDraco(named.bytes, [], { index: 'bad' }).code, 'INVALID_REQUEST');
assert.equal(decodeDraco(named.bytes, [], { maxPoints: 1 }).code, 'LIMIT_EXCEEDED');
assert.equal(decodeDraco(named.bytes, [{ id: 999 }]).code, 'ATTRIBUTE_ERROR');
assert.equal(decodeDraco(named.bytes, [{ metadataName: 'missing' }]).code, 'ATTRIBUTE_ERROR');
assert.deepEqual(decodeDraco(named.bytes, [{ semantic: 'NORMAL' }]).attributes, []);
const selected = decodeDraco(named.bytes, [{ metadataName: 'second', name: 'picked' }]);
assert.ok(selected.success, selected.error);
assert.equal(selected.attributes[0].name, 'picked');
assert.deepEqual(selected.attributes[0].array, new Uint8Array(4).fill(7));
const ambiguous = decodeDraco(named.bytes, [{ semantic: 'GENERIC' }, { semantic: 'GENERIC' }]);
assert.ok(ambiguous.success, ambiguous.error);
assert.match(ambiguous.warnings[0], /Repeated GENERIC/);

const colors = new Uint8Array([
  0, 32, 64, 255,
  128, 160, 192, 255,
  255, 224, 192, 255,
  32, 255, 128, 255,
]);
const colorEncoded = encode_draco({ ...quad, colors }, { color_bits: 2 });
assert.ok(colorEncoded.success, colorEncoded.error);
const { decode_draco: decodeDracoForColor } = await load('@draco-rust/decoder');
const colorDecoded = decodeDracoForColor(colorEncoded.bytes, [{ semantic: 'COLOR' }]);
assert.ok(colorDecoded.success, colorDecoded.error);
const decodedColors = colorDecoded.attributes[0].array;
assert.ok(decodedColors instanceof Float32Array, 'color_bits must emit a quantized float attribute');
const colorMinima = [0, 32 / 255, 64 / 255, 1];
for (let i = 0; i < decodedColors.length; i += 1) {
  const steps = (decodedColors[i] - colorMinima[i % 4]) * 3;
  assert.ok(Math.abs(steps - Math.round(steps)) < 1e-4, 'color was not quantized to two bits');
}
const byteColors = encode_draco({ ...quad, colors }, { color_bits: 0 });
assert.ok(byteColors.success, byteColors.error);
assert.equal(decodeDraco(byteColors.bytes, [{ semantic: 'COLOR', type: 'Int8Array' }]).code, 'ATTRIBUTE_ERROR');
const byteColorDecode = decodeDracoForColor(byteColors.bytes, [{ semantic: 'COLOR' }]);
assert.ok(byteColorDecode.success, byteColorDecode.error);
assert.ok(byteColorDecode.attributes[0].array instanceof Uint8Array, 'zero color_bits must keep byte colors');
const invalidColorBits = encode_draco({ ...quad, colors }, { color_bits: -1 });
assert.equal(invalidColorBits.success, false, 'negative color_bits must be rejected');
assert.match(invalidColorBits.error, /color_bits/);

const glb = await fixture('bun_zipper.glb');
{
  const { GltfAsset, PackedGeometry, GeometryWriteOptions } = await load('@draco-rust/gltf/writer');
  const positions = new Uint8Array(new Float32Array([
    0, 0, 0,
    1, 0, 0,
    0, 1, 0,
  ]).buffer);
  const indices = new Uint8Array(new Uint16Array([0, 1, 2]).buffer);
  const geometry = new PackedGeometry(4);
  geometry.addAttribute('POSITION', 3, 3, 5126, false, positions);
  geometry.setIndices(3, 5123, indices);
  const asset = GltfAsset.fromGeometry(geometry, '2.0', new GeometryWriteOptions());
  asset.compressPrimitive(0, 0, 5, 5, 14, 0, 0, 0, 0, 0, {
    position_quantization_grid: { origin: [0, 0, 0], range: 1 },
  });
  const compressed = asset.glb(2);

  for (const spec of ['@draco-rust/gltf', '@draco-rust/gltf/writer']) {
    const { GltfAsset: Reader } = await load(spec);
    const limited = new Reader(compressed, '2.0', { max_faces: 0 });
    assert.throws(() => limited.readPrimitive(0, 0), /limit|points/i, spec + ' decode ceiling');
    const withResources = Reader.withResources(compressed, {}, '2.0', { max_faces: 0 });
    assert.throws(() => withResources.readPrimitive(0, 0), /limit|points/i, spec + ' resource decode ceiling');
  }

  const pool = (await import('@draco-rust/gltf/pool')).createPool({ workers: 1 });
  await assert.rejects(
    pool.read(compressed, { decode_options: { max_faces: 0 } }),
    /limit|points/i,
    'glTF worker forwards decode ceilings',
  );
  pool.dispose();
}
for (const spec of ['@draco-rust/gltf', '@draco-rust/gltf/validate', '@draco-rust/gltf/writer']) {
  const { GltfAsset } = await load(spec);
  const asset = new GltfAsset(glb, '2.0');
  assert.equal(asset.meshCount(), 1);
  const geometry = asset.readPrimitive(0, 0);
  assert.ok(geometry.attributeCount() > 0 && geometry.indexBytes().length > 0, spec);
  assert.ok(asset.glb(2).length > 0, spec);
  // A JSON Pointer finds what the object accessor finds, and nothing past it.
  const text = (bytes) => new TextDecoder().decode(bytes);
  assert.deepEqual(JSON.parse(text(asset.jsonAt('/meshes/0'))), JSON.parse(text(asset.objectJson('meshes', 0))), spec);
  assert.equal(JSON.parse(text(asset.jsonAt('/asset/version'))), '2.0', spec);
  assert.equal(asset.jsonAt('/meshes/1'), undefined, spec);
  assert.equal(asset.jsonAt('meshes'), undefined, spec + ': a pointer starts with /');
}

const fbx = await load('@draco-rust/fbx');
const written = fbx.write_fbx([quad], {});
assert.ok(written.success, written.error);
const read = fbx.read_fbx(written.bytes);
assert.ok(read.success, read.error);
assert.equal(read.meshes.length, 1);

// Each format reads a file of its own, then writes what it read and reads that
// back with the same positions.
const formats = [
  ['obj', 'read_obj', 'write_obj', 'test_cube_shared.obj', true],
  ['ply', 'read_ply', 'write_ply', 'bun_zipper.ply', true],
  ['ply', 'read_ply', 'write_ply', 'point_cloud_pos.ply', false],
  ['stl', 'read_stl', 'write_stl', 'STL/test_sphere_ascii.stl', true],
  ['stl', 'read_stl', 'write_stl', 'STL/bunny.stl', true],
];
for (const [name, parse, create, file, faces] of formats) {
  const module = await load('@draco-rust/' + name);
  const first = module[parse](await fixture(file));
  assert.ok(first.success, name + ' ' + file + ': ' + first.error);
  const mesh = first.meshes[0];
  assert.ok(mesh.positions.length > 0, name + ' ' + file);
  assert.equal(mesh.indices.length > 0, faces, name + ' ' + file + ' faces');
  const written = module[create](mesh, {});
  assert.ok(written.success, name + ' ' + file + ' write: ' + written.error);
  // Every writer returns the file as bytes; OBJ has it as text too.
  const output = written.bytes;
  const again = module[parse](output);
  assert.ok(again.success, name + ' ' + file + ' reread: ' + again.error);
  assert.equal(again.meshes[0].positions.length, mesh.positions.length, name + ' ' + file + ' round trip');

  // The package's pool gives a worker's answer, the same as the call here.
  const { createPool } = await import('@draco-rust/' + name + '/pool');
  const pool = createPool({ workers: 2 });
  const [parsedThere, writtenThere] = await Promise.all([pool.read(await fixture(file)), pool.write(mesh, {})]);
  assert.deepEqual(parsedThere, first, name + ' ' + file + ': pool read');
  assert.deepEqual(writtenThere, written, name + ' ' + file + ': pool write');
  pool.dispose();
}

// The other pools: FBX both ways, the encoder, and glTF read whole on a worker.
{
  const fbxPool = (await import('@draco-rust/fbx/pool')).createPool({ workers: 1 });
  const writtenThere = await fbxPool.write([quad], {});
  assert.deepEqual(writtenThere, written, 'fbx pool write');
  assert.deepEqual(await fbxPool.read(written.bytes), read, 'fbx pool read');
  const controller = new AbortController();
  const abandoned = fbxPool.read(written.bytes, { signal: controller.signal });
  controller.abort();
  await assert.rejects(abandoned, { name: 'AbortError' });
  fbxPool.dispose();

  const encoderPool = (await import('@draco-rust/encoder/pool')).createPool({ workers: 1 });
  const encodedThere = await encoderPool.encode(quad, { position_bits: 14 });
  assert.deepEqual(encodedThere, encoded, 'encoder pool');
  encoderPool.dispose();

  for (const spec of ['@draco-rust/gltf', '@draco-rust/gltf/validate', '@draco-rust/gltf/writer']) {
    const { GltfAsset } = await load(spec);
    const gltfPool = (await import(spec + '/pool')).createPool({ workers: 1 });
    const there = await gltfPool.read(glb);
    const asset = new GltfAsset(glb, '2.0');
    assert.deepEqual(there.json, asset.json(), spec + ' pool json');
    assert.equal(there.meshes.length, asset.meshCount());
    const geometry = asset.readPrimitive(0, 0);
    const [primitive] = there.meshes[0];
    assert.equal(primitive.attributes.length, geometry.attributeCount());
    primitive.attributes.forEach((attribute, i) => {
      assert.equal(attribute.semantic, geometry.attributeSemantic(i));
      assert.deepEqual(attribute.bytes, geometry.attributeBytes(i), spec + ' ' + attribute.semantic);
    });
    assert.deepEqual(primitive.index.bytes, geometry.indexBytes(), spec + ' pool index');
    gltfPool.dispose();
  }
}
// Each decoder entry's pool decodes on worker threads what the entry decodes
// here, byte for byte, with several streams in flight at once.
const same = (a, b, what) => {
  assert.equal(a.success, b.success, what);
  assert.equal(a.error, b.error, what);
  assert.deepEqual(a.index, b.index, what + ' index');
  assert.equal(a.attributes.length, b.attributes.length, what);
  a.attributes.forEach((attribute, i) => {
    assert.equal(attribute.array.constructor, b.attributes[i].array.constructor, what);
    assert.deepEqual(attribute.array, b.attributes[i].array, what + ' ' + attribute.name);
  });
};
const requests = [
  { name: 'position', semantic: 'POSITION', type: 'Float32Array' },
  { name: 'color', semantic: 'COLOR', type: 'Uint8Array' },
];
for (const spec of Object.keys(decoders)) {
  const { decode_draco } = await load(spec);
  const { createDecoderPool } = await import(spec.replace(/^(@draco-rust\\/decoder)(\\/.*)?$/, '$1$2/pool'));
  const pool = createDecoderPool({ workers: 2 });
  const inputs = [streams.mesh, streams.cloud, streams.legacy, streams.mesh, streams.cloud, streams.mesh];
  const results = await Promise.all(inputs.map((bytes) => pool.decode(bytes, requests)));
  inputs.forEach((bytes, i) => same(results[i], decode_draco(bytes, requests), spec + ' pool, stream ' + i));
  assert.equal(results.filter((result) => result.success).length > 0, true, spec);
  // Without workers the pool decodes here, to the same answer.
  const local = createDecoderPool({ workers: 0 });
  same(await local.decode(streams.mesh), decode_draco(streams.mesh, undefined), spec + ' on this thread');
  pool.dispose();
  local.dispose();
}

threads.Worker = NodeWorker;
for (const [spec, url] of expectedWorkers) assert.ok(replies.has(url), 'no task result from ' + spec);

{
  const { decode_draco } = await load('@draco-rust/decoder');
  const overLimit = decode_draco(streams.cloud, undefined, { max_points: 1 });
  assert.equal(overLimit.success, false, 'decode_draco enforces a caller point ceiling');
  assert.match(overLimit.error, /limit|points/i);
  assert.equal(overLimit.code, 'LIMIT_EXCEEDED');
  assert.equal(decode_draco(streams.cloud, [], { maxPoints: 1 }).code, 'LIMIT_EXCEEDED');
  assert.ok(decode_draco(streams.cloud, []).pointCount > 0);
  const legacy = decode_draco(streams.legacy);
  assert.equal(legacy.code, 'UNSUPPORTED_VERSION');
  assert.ok(legacy.error.includes('decoder/legacy'));
  assert.equal((await import('@draco-rust/decoder/mesh')).decodeDraco(streams.cloud).code, 'WRONG_ENTRY');
}
{
  const { createDecoderPool } = await import('@draco-rust/decoder/pool');
  const pool = createDecoderPool({ workers: 1 });
  const copy = streams.mesh.slice();
  assert.ok((await pool.decode(copy)).success);
  assert.equal(copy.byteLength, streams.mesh.byteLength, 'a decode copies the stream unless told otherwise');
  assert.ok((await pool.decode(copy, undefined, { transfer: true })).success);
  assert.equal(copy.byteLength, 0, 'transfer hands the stream to the worker');
  await assert.rejects(pool.decode(copy), TypeError);
  const joined = new Uint8Array(streams.mesh.length * 2);
  joined.set(streams.mesh);
  joined.set(streams.mesh, streams.mesh.length);
  const views = [joined.subarray(0, streams.mesh.length), joined.subarray(streams.mesh.length)];
  const results = await Promise.all(views.map(view => pool.decode(view, undefined, { transfer: true })));
  assert.ok(results.every(result => result.success), 'both views decode from the same buffer');
  assert.equal(joined.byteLength, streams.mesh.length * 2);
  await assert.rejects(pool.decode(streams.mesh, () => {}), { name: 'DataCloneError' });
  assert.ok((await pool.decode(streams.mesh)).success, 'a failed post leaves the worker idle');

  // index: 'auto' reaches the worker: the bunny's points fit sixteen bits.
  const wide = await pool.decode(streams.mesh);
  const narrow = await pool.decode(streams.mesh, undefined, { index: 'auto' });
  assert.ok(wide.index instanceof Uint32Array && narrow.index instanceof Uint16Array);
  assert.deepEqual(Array.from(narrow.index), Array.from(wide.index));
  const limited = await pool.decode(streams.cloud, undefined, { max_points: 1 });
  assert.equal(limited.success, false, 'worker decode forwards caller ceilings');

  // An abort settles the caller at once; the worker's result is dropped and
  // the pool goes on decoding.
  const before = new AbortController();
  before.abort();
  await assert.rejects(pool.decode(streams.mesh, undefined, { signal: before.signal }), { name: 'AbortError' });
  const during = new AbortController();
  const abandoned = pool.decode(streams.mesh, undefined, { signal: during.signal });
  const queued = pool.decode(streams.mesh);
  during.abort();
  await assert.rejects(abandoned, { name: 'AbortError' });
  assert.ok((await queued).success, 'the decode behind an abandoned one completes');
  const reason = new Error('no longer needed');
  const custom = new AbortController();
  const withReason = pool.decode(streams.mesh, undefined, { signal: custom.signal });
  custom.abort(reason);
  await assert.rejects(withReason, (error) => error === reason);

  const pending = pool.decode(streams.mesh);
  pool.dispose();
  await assert.rejects(pending, /disposed/);
  await assert.rejects(pool.decode(streams.mesh), /disposed/);

  const local = createDecoderPool({ workers: 0 });
  const queuedLocally = local.decode(streams.mesh);
  local.dispose();
  await assert.rejects(queuedLocally, /disposed/);
  assert.throws(() => createDecoderPool({ workers: 1.5 }), RangeError);
}
{
  const { createDecoderPool } = await import('@draco-rust/decoder/pool');
  const { createServer } = await import('node:http');
  const wasm = await readFile(new URL(import.meta.resolve('@draco-rust/decoder/index_bg.wasm')));
  let requests = 0;
  const server = createServer((request, response) => {
    if (++requests === 1) response.writeHead(503).end();
    else response.writeHead(200, { 'content-type': 'application/wasm' }).end(wasm);
  });
  await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
  const pool = createDecoderPool({ wasm: 'http://127.0.0.1:' + server.address().port });
  try {
    await assert.rejects(pool.decode(streams.mesh), /503/);
    assert.ok((await pool.decode(streams.mesh)).success);
    assert.equal(requests, 2);
  } finally {
    pool.dispose();
    server.close();
  }
}
{
  const { createDecoderPool } = await import('@draco-rust/decoder/pool');
  let starts = 0;
  const pool = createDecoderPool({ workers: 1, createWorker() {
    starts++;
    throw new Error('test worker denied');
  } });
  const warn = console.warn;
  const warnings = [];
  console.warn = (...args) => warnings.push(args);
  try {
    const bytes = streams.mesh.slice();
    assert.ok((await pool.decode(bytes, undefined, { transfer: true })).success);
    assert.equal(bytes.byteLength, streams.mesh.byteLength, 'startup failure leaves input attached');
    assert.ok((await pool.decode(bytes)).success);
    assert.equal(starts, 1);
    assert.equal(warnings.length, 1);
    const strict = createDecoderPool({ workers: 1, fallback: false, createWorker() {
      throw new Error('test worker denied');
    } });
    try {
      await assert.rejects(strict.decode(bytes), /worker denied/);
      await assert.rejects(strict.decode(bytes), /worker denied/);
      await assert.rejects(strict.preload(), /worker denied/);
      assert.equal(warnings.length, 1, 'no fallback warning when fallback is disabled');
      strict.setWorkerLimit(0);
      assert.ok((await strict.decode(bytes)).success, 'zero explicitly selects local execution');
    } finally {
      strict.dispose();
    }
  } finally {
    console.warn = warn;
    pool.dispose();
  }
}
{
  const { createDecoderPool } = await import('@draco-rust/decoder/pool');
  const ready = Promise.withResolvers();
  const posted = Promise.withResolvers();
  let posts = 0;
  const worker = new EventTarget();
  worker.terminate = () => {};
  worker.postMessage = (message) => {
    if (message.type === 'init') ready.resolve();
    else {
      posts++;
      posted.resolve(message.id);
    }
  };
  const reply = (data) => worker.dispatchEvent(new MessageEvent('message', { data }));
  const pool = createDecoderPool({ workers: 1, createWorker: () => worker });
  try {
    const preload = pool.preload();
    await ready.promise;
    // Large enough that nothing is sent behind it.
    const running = pool.decode(new Uint8Array(2_100_000));
    const controller = new AbortController();
    const dropped = streams.mesh.slice();
    const cancelled = pool.decode(dropped, undefined, { transfer: true, signal: controller.signal });
    assert.equal(posts, 0, 'work waits for the worker to become ready');
    reply({ type: 'ready' });
    await preload;
    const id = await posted.promise;
    assert.equal(posts, 1, 'nothing is sent behind a large task');
    controller.abort();
    await assert.rejects(cancelled, { name: 'AbortError' });
    assert.equal(dropped.byteLength, streams.mesh.byteLength);
    const local = pool.decode(streams.mesh);
    pool.setWorkerLimit(0);
    assert.ok((await local).success, 'lowering the limit dispatches queued work locally');
    reply({ id, result: { success: true } });
    assert.ok((await running).success);
    assert.equal(posts, 1);
  } finally {
    pool.dispose();
  }
}

// The three.js loader is three's own DRACOLoader, decoding on the pool, in Node
// as in a browser: the same class GLTFLoader takes, with three as the
// application's peer dependency.
const { REVISION, BufferGeometry, FileLoader, InterleavedBufferAttribute } = await import('three');
const { DRACOLoader: ThreeDRACOLoader } = await import('three/addons/loaders/DRACOLoader.js');
const { GLTFLoader } = await import('three/addons/loaders/GLTFLoader.js');
const { DRACOLoader } = await import('@draco-rust/decoder/three');
const { createDecoderPool } = await import('@draco-rust/decoder/pool');
const { decode_draco } = await load('@draco-rust/decoder');
const loader = new DRACOLoader(undefined, { workers: 2 }).preload();
assert.ok(loader instanceof ThreeDRACOLoader, "it is three's DRACOLoader");

// A .drc file, read by attribute type.
const cloud = await new Promise((resolve, reject) => loader.parse(streams.cloud.slice().buffer, resolve, reject));
assert.ok(cloud instanceof BufferGeometry);
const reference = decode_draco(streams.cloud, [{ semantic: 'POSITION', type: 'Float32Array' }]);
assert.deepEqual(cloud.attributes.position.array, reference.attributes[0].array);
assert.equal(cloud.index, null, 'a point cloud has no index');

const limitedLoader = new DRACOLoader(undefined, {
  workers: 1,
  decode_options: { max_points: 1 },
});
await assert.rejects(new Promise((resolve, reject) =>
  limitedLoader.parse(streams.cloud.slice().buffer, resolve, reject),
), /limit|points/i);
limitedLoader.dispose();

// GLTFLoader's call: attributes by unique id, in the accessor's types. A
// three-byte colour is padded to four from r181, as three's own does it.
const ids = Object.fromEntries(decode_draco(streams.cloud, undefined).attributes.map((a) => [a.semantic === 'COLOR' ? 'color' : 'position', a.uniqueId]));
const buffer = streams.cloud.slice().buffer;
const types = { position: 'Float32Array', color: 'Uint8Array' };
const decodeIds = (attributes) => new Promise((resolve, reject) =>
  loader.decodeDracoFile(buffer, resolve, attributes, types, 'srgb-linear', reject));
const [viaIds, positionOnly] = await Promise.all([decodeIds(ids), decodeIds({ position: ids.position })]);
assert.deepEqual(positionOnly.attributes.position.array, viaIds.attributes.position.array);
assert.equal(positionOnly.attributes.color, undefined);
assert.ok(viaIds.attributes.color.array instanceof Uint8Array);
assert.equal(viaIds.attributes.color.normalized, true, 'integer colours are normalized');
assert.equal(viaIds.attributes.color instanceof InterleavedBufferAttribute, Number(REVISION) >= 181);
assert.equal(buffer.byteLength, 0, 'the buffer went to the worker');
// A shared primitive asks again with the same buffer and gets the same geometry.
const again = await decodeIds(ids);
assert.equal(again, viaIds);
await assert.rejects(decodeIds({ position: ids.position }), /already been transferred/);

// A whole Draco glTF, through GLTFLoader.
const gltf = await new GLTFLoader().setDRACOLoader(loader).parseAsync((await fixture('bun_zipper.glb')).buffer, '');
let triangles = 0;
gltf.scene.traverse((object) => { if (object.geometry) triangles += object.geometry.index.count / 3; });
assert.equal(triangles, 69451);

const failed = await new Promise((resolve) => loader.decodeDracoFile(new ArrayBuffer(3), () => resolve(null), { position: 0 }, null, undefined, resolve));
assert.ok(failed instanceof Error, 'a stream that does not decode reaches onError');
loader.dispose();
assert.equal(loader.workerLimit, 2);
// Deliver real load() callbacks after disposal, separately from an explicit
// parse() that starts using the loader again.
const files = [];
const loadFile = FileLoader.prototype.load;
let responses;
try {
  FileLoader.prototype.load = (url, deliver) => files.push(deliver);
  responses = [loader.loadAsync('one.drc'), loader.loadAsync('two.drc')];
  loader.dispose();
} finally {
  FileLoader.prototype.load = loadFile;
}
assert.equal(files.length, 2);
for (const deliver of files) deliver(streams.cloud.slice().buffer);
const reopened = loader.pool;
assert.ok((await Promise.all(responses)).every(Boolean));
await assert.rejects(reopened.decode(streams.cloud), /disposed/);

const retryBuffer = streams.cloud.slice().buffer;
const parseAgain = (bytes) => new Promise((resolve, reject) => loader.parse(bytes, resolve, reject));
const interrupted = assert.rejects(parseAgain(retryBuffer), /disposed/);
loader.dispose();
const retry = parseAgain(retryBuffer);
await interrupted;
assert.ok(await retry, 'an immediate retry must not reuse a rejected promise');
const reused = loader.pool;
await parseAgain(streams.cloud.slice().buffer);
assert.equal(loader.pool, reused, 'explicit reuse keeps the workers warm');

const cancelled = assert.rejects(parseAgain(streams.cloud.slice().buffer), /disposed/);
loader.dispose();
const warmed = loader.pool;
await Promise.all([cancelled, warmed.preload()]);
await parseAgain(streams.cloud.slice().buffer);
assert.equal(loader.pool, warmed, 'old callbacks must not close a new pool');
loader.dispose();

// GLTFLoader preloads the loader for each file, also for one that arrives
// after the component that asked for it has gone.
const running = new Set();
let started = 0;
threads.Worker = class extends NodeWorker {
  constructor(url, options) {
    super(url, options);
    started++;
    running.add(this);
    this.on('exit', () => running.delete(this));
  }
};
const late = new DRACOLoader(undefined, { workers: 2 });
late.dispose();
const lateModel = await new GLTFLoader().setDRACOLoader(late).parseAsync((await fixture('bun_zipper.glb')).buffer, '');
assert.ok(lateModel.scene);
for (let wait = 0; running.size && wait < 40; wait++) await new Promise((resolve) => setTimeout(resolve, 50));
assert.ok(started > 0, 'the late model decodes on a worker');
assert.equal(running.size, 0, 'no worker outlives a late model');
threads.Worker = NodeWorker;

// three forwards these to its file loader from r187.
const seen = {};
const hinted = new DRACOLoader(undefined, { workers: 0 });
Object.assign(hinted, { priority: 'high', cache: 'no-store' });
const originals = { load: FileLoader.prototype.load, setPriority: FileLoader.prototype.setPriority, setCache: FileLoader.prototype.setCache };
try {
  FileLoader.prototype.load = () => {};
  FileLoader.prototype.setPriority = (value) => { seen.priority = value; };
  FileLoader.prototype.setCache = (value) => { seen.cache = value; };
  hinted.load('one.drc', () => {});
  assert.deepEqual(seen, { priority: 'high', cache: 'no-store' });
  delete FileLoader.prototype.setPriority;
  delete FileLoader.prototype.setCache;
  hinted.load('two.drc', () => {});
} finally {
  for (const [name, method] of Object.entries(originals)) {
    if (method) FileLoader.prototype[name] = method;
    else delete FileLoader.prototype[name];
  }
  hinted.dispose();
}

const shared = createDecoderPool({ workers: 1 });
const firstLoader = new DRACOLoader(undefined, { pool: shared });
const secondLoader = new DRACOLoader(undefined, { pool: shared });
assert.equal(firstLoader.workerLimit, 1);
assert.throws(() => firstLoader.setWorkerLimit(2), /shared pool/);
const sharedBuffer = streams.cloud.slice().buffer;
const parse = (loader) => new Promise((resolve, reject) => loader.parse(sharedBuffer, resolve, reject));
assert.ok((await Promise.all([parse(firstLoader), parse(secondLoader)])).every(Boolean));
assert.equal(sharedBuffer.byteLength, streams.cloud.byteLength);
firstLoader.dispose();
assert.ok(await parse(secondLoader));
secondLoader.dispose();
assert.ok((await shared.decode(streams.cloud)).success);
shared.dispose();

console.log('npm-packages: OK (4 decoder entries, three.js adapter, encoder, 3 glTF entries, FBX, OBJ, PLY, STL, each with its worker pool)');
`);
  execFileSync(process.execPath, ['consumer.mjs'], { cwd: project, stdio: 'inherit', timeout: 120_000 });
} finally {
  rmSync(project, { recursive: true, force: true });
}
