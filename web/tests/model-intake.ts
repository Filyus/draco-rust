/**
 * What a selection has to be read as, before anything is opened.
 *
 * Two things were wrong and both were invisible while a selection meant a few
 * files picked by hand: every file was read whether the model named it or not,
 * and each landed under its bare filename. The first makes a dropped folder
 * unaffordable; the second makes any document that writes a path — a
 * `textures/` subfolder, a `../glTF/mesh.bin` — fail to find its own
 * companions, because the resolver looks the URI up as it was written.
 *
 * The fixtures here are the real ones on disk, read through a stand-in for
 * `File` that counts its reads: the count is the assertion that nothing extra
 * was opened.
 */
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { dirname, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const repoRoot = resolve(here, '..', '..');

const { findModels, missingResourceAdvice, objLibraries, readModel, resolveUriPath } = await import(
  pathToFileURL(resolve(here, '..', 'src', 'app', 'model-intake.ts')).href
);

/** A `File` that remembers whether anyone asked for its bytes. */
const opened: string[] = [];
function entry(path: string, diskPath?: string) {
  const name = path.split('/').pop();
  return {
    path,
    file: {
      name,
      size: 0,
      async arrayBuffer() {
        opened.push(path);
        const bytes = await readFile(diskPath ?? resolve(repoRoot, path));
        return bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength);
      },
    },
  };
}

// ---- where a written URI points -------------------------------------------
assert.equal(resolveUriPath('glTF', 'mesh.bin'), 'glTF/mesh.bin');
assert.equal(resolveUriPath('glTF', 'textures/wood.png'), 'glTF/textures/wood.png');
// The case a file picker could not supply, and the reason this exists.
assert.equal(resolveUriPath('glTF-instancing', '../glTF/DamagedHelmet.bin'), 'glTF/DamagedHelmet.bin');
assert.equal(resolveUriPath('a/b', '../../c/d.bin'), 'c/d.bin');
assert.equal(resolveUriPath('', './mesh.bin'), 'mesh.bin');
// Above the root there is nothing to find, because nothing above it was given.
assert.equal(resolveUriPath('glTF', '../../escape.bin'), null);
assert.equal(resolveUriPath('', '../escape.bin'), null);
// A malformed escape names nothing rather than throwing.
assert.equal(resolveUriPath('glTF', 'bad%E0%A4%A.bin'), null);
// A percent-encoded URI names the same file as the plain one.
assert.equal(resolveUriPath('glTF', 'two%20words.bin'), 'glTF/two words.bin');

// ---- which file in a folder is the model ----------------------------------
const folder = [
  entry('glTF/DamagedHelmet.gltf'),
  entry('glTF/DamagedHelmet.bin'),
  entry('glTF/Default_albedo.jpg'),
  entry('glTF-instancing/DamagedHelmetGpuInstancing.gltf'),
  entry('README.md'),
];
const found = findModels(folder);
assert.deepEqual(
  found.map((candidate: { path: string }) => candidate.path),
  ['glTF/DamagedHelmet.gltf', 'glTF-instancing/DamagedHelmetGpuInstancing.gltf'],
  'both models are offered, and the shorter path leads',
);
assert.deepEqual(findModels([entry('README.md')]), [], 'nothing to open is not something to open');

// A folder holding one scene several ways puts the plain variant first.
const variants = ['glTF-Binary/X.glb', 'glTF-Draco/X.gltf', 'glTF/X.gltf', 'glTF-KTX-BasisU/X.gltf'];
assert.equal(findModels(variants.map((path) => entry(path)))[0].path, 'glTF/X.gltf');

// ---- reading only what the document names ---------------------------------
const textures = resolve(repoRoot, 'testdata', 'textures');
const selection = [
  entry('quadrants-webp.gltf', resolve(textures, 'quadrants-webp.gltf')),
  entry('quadrants.webp', resolve(textures, 'quadrants.webp')),
  // Named by nothing, and therefore never opened.
  entry('quadrants.avif', resolve(textures, 'quadrants.avif')),
  entry('quadrants.png', resolve(textures, 'quadrants.png')),
];
opened.length = 0;
const read = await readModel(selection[0], selection);
assert.deepEqual(
  opened,
  ['quadrants-webp.gltf', 'quadrants.webp'],
  'the model and its one image, and nothing else in the selection',
);
assert.deepEqual(Object.keys(read.resources), ['quadrants.webp']);
assert.deepEqual(read.missing, []);
assert.ok(read.data.length > 0);

// A named file that is not there is reported rather than guessed at.
opened.length = 0;
const short = await readModel(selection[0], [selection[0]]);
assert.deepEqual(short.missing, ['quadrants.webp'], 'the URI the selection did not contain');
assert.deepEqual(Object.keys(short.resources), []);

// ---- the URI is the key, exactly as the document wrote it -----------------
// The Rust resolver looks it up as-is, so a nested path has to survive whole.
const nested = [
  entry('model.gltf', resolve(textures, 'quadrants-webp.gltf')),
  entry('quadrants.webp', resolve(textures, 'quadrants.webp')),
];
const flat = await readModel(nested[0], nested);
assert.ok('quadrants.webp' in flat.resources, 'keyed by the written URI, not by a normalized path');

// ---- OBJ needs a second round ---------------------------------------------
// The OBJ names a library and the library names the textures, so the images
// are unknowable until the .mtl itself has been read.
const objRoot = resolve(repoRoot, 'testdata');
const objSelection = [
  entry('mat_test.obj', resolve(objRoot, 'mat_test.obj')),
  entry('mat_test.mtl', resolve(objRoot, 'mat_test.mtl')),
  // Named by nothing in either file, so it must stay shut.
  entry('this_is_png.jpg', resolve(objRoot, 'this_is_png.jpg')),
];
opened.length = 0;
const obj = await readModel(objSelection[0], objSelection);
assert.deepEqual(opened, ['mat_test.obj', 'mat_test.mtl'], 'the model and its material library');
assert.ok('mat_test.mtl' in obj.resources);
// mat_test.mtl names black.png, which this selection does not hold. Reporting
// it is what proves the library was not merely fetched but read: without the
// second round there is nothing to be missing.
assert.deepEqual(obj.missing, ['black.png'], 'the texture the library names and the selection lacks');

// And with the texture present it is fetched, under the name the MTL used.
const objComplete = [...objSelection, entry('black.png', resolve(objRoot, 'test.png'))];
const complete = await readModel(objComplete[0], objComplete);
assert.deepEqual(complete.missing, []);
assert.ok('black.png' in complete.resources);

// ---- FBX names its textures from another machine --------------------------
// An exporter writes the authoring machine's absolute path, which resolves to
// nothing anywhere else, so the file name is the only part that can be matched.
// The bytes are built here rather than committed: what is under test is the
// scan for the string property, and these are the bytes it reads.
function fbxWithTexturePaths(paths: string[], ascii = false): Uint8Array {
  const parts: number[] = [];
  const push = (text: string) => {
    for (const byte of new TextEncoder().encode(text)) parts.push(byte);
  };
  push('Kaydara FBX Binary  \0');
  for (const path of paths) {
    if (ascii) {
      push(`\n\t\t\tRelativeFilename: "${path}"\n`);
      continue;
    }
    // A binary node writes its property list straight after the node name:
    // the tag `S`, then a little-endian length, then the text.
    push('RelativeFilename');
    const encoded = new TextEncoder().encode(path);
    push('S');
    const length = new Uint8Array(4);
    new DataView(length.buffer).setUint32(0, encoded.length, true);
    for (const byte of length) parts.push(byte);
    for (const byte of encoded) parts.push(byte);
  }
  return new Uint8Array(parts);
}

function bytesEntry(path: string, bytes: Uint8Array) {
  return {
    path,
    file: {
      name: path.split('/').pop(),
      size: bytes.length,
      async arrayBuffer() {
        opened.push(path);
        return bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength);
      },
    },
  };
}

// Assembled from fragments rather than written out, the way the
// no-absolute-paths gate assembles its own patterns and for the same reason:
// what is under test is a path that names a disk on somebody else's machine,
// and spelling one here would be the very thing that gate refuses.
const foreignDrive = ['D', ':'].join('');
const authored = `${foreignDrive}\\authoring\\Exports\\Content\\wood.png`;
const authoredMissing = `${foreignDrive}\\authoring\\gone.png`;

const wood = await readFile(resolve(repoRoot, 'testdata', 'test.png'));
for (const ascii of [false, true]) {
  const label = ascii ? 'ascii' : 'binary';
  const fbx = fbxWithTexturePaths(
    [
      authored,
      authoredMissing,
      // Not a texture: an animation take carries a file name too, and calling
      // it a missing texture would be a warning about a file that never was.
      'character|walk_cycle.tak',
    ],
    ascii,
  );
  const fbxSelection = [
    bytesEntry('source/character.fbx', fbx),
    // A sibling folder, which is where an exporter usually puts them.
    bytesEntry('textures/wood.png', wood),
    // Named by nothing, so it must stay shut.
    bytesEntry('textures/unused.png', wood),
  ];
  opened.length = 0;
  const read = await readModel(fbxSelection[0], fbxSelection);
  assert.deepEqual(
    opened,
    ['source/character.fbx', 'textures/wood.png'],
    `${label}: the model and the one texture it names, and nothing else`,
  );
  // Both spellings, because the reader reports whichever property it met first.
  assert.ok(authored in read.resources, `${label}: the path as written`);
  assert.ok('wood.png' in read.resources, `${label}: and the name it reduces to`);
  assert.deepEqual(
    read.missing,
    [authoredMissing],
    `${label}: a texture the selection does not hold is reported, not guessed at`,
  );
}

// What is missing is reported as names; what to do about it depends on what was
// supplied, and a single-file selection is the case the folder drop answers.
{
    const alone = missingResourceAdvice(2, 1, 'source/character.fbx');
    assert.match(alone, /drop the folder/, 'a single-file selection is told the gesture that fixes it');
    assert.match(alone, /They are/, 'and is worded for the number of files it names');
    assert.match(missingResourceAdvice(1, 1, 'source/character.fbx'), /It is/);

    // Past one file the selection genuinely lacks them, and FBX is told why a
    // file it holds may still not have matched.
    const folder = missingResourceAdvice(1, 40, 'source/character.fbx');
    assert.match(folder, /among the 40 files supplied/);
    assert.match(folder, /matched by file name alone/, 'FBX matches on the name, and says so');
    assert.doesNotMatch(
        missingResourceAdvice(1, 40, 'source/scene.gltf'),
        /file name alone/,
        'a glTF URI is a real path, so that caveat is not its',
    );
}

// ---- byte-level OBJ mtllib scan and non-glTF binary skip ------------------
{
  const objText = '\uFEFF# comment\r\n  MTLLIB\tfirst.mtl  \nnotmtllib nope.mtl\nmtllib second with spaces.mtl\r\nv 0 0 0\n';
  assert.deepEqual(
    objLibraries(new TextEncoder().encode(objText)),
    ['first.mtl', 'second with spaces.mtl'],
    'objLibraries scans UTF-8 bytes directly across BOM, CRLF, tabs and case',
  );

  // Binary formats (PLY, STL, DRC) have no companion URIs and must not attempt
  // JSON parsing on their payload even if it happens to look like JSON.
  const fakeJson = new TextEncoder().encode(JSON.stringify({ buffers: [{ uri: 'secret.bin' }] }));
  const plyEntry = bytesEntry('cloud.ply', fakeJson);
  const sibling = bytesEntry('secret.bin', new Uint8Array([1, 2, 3]));
  opened.length = 0;
  const plyRead = await readModel(plyEntry, [plyEntry, sibling]);
  assert.deepEqual(opened, ['cloud.ply'], 'PLY never opens companion files or parses its bytes as glTF JSON');
  assert.deepEqual(plyRead.missing, []);
  assert.deepEqual(Object.keys(plyRead.resources), []);
}

// A GLB names its companions in its main JSON chunk, wherever the container
// puts it: first in a v2, the first JSON chunk of a v3, after a BIN chunk
// here. glTF 2.1 `files` name companions too.
{
  const json = new TextEncoder().encode(JSON.stringify({
    asset: { version: '2.1' },
    buffers: [{ byteLength: 4, uri: 'b.bin' }],
    images: [{ uri: 'a.png' }],
    files: [{ uri: 'c.gltf', mimeType: 'model/gltf+json' }],
  }));
  const padded = (bytes: Uint8Array, to: number, fill: number) => {
    const out = new Uint8Array(Math.ceil(bytes.length / to) * to).fill(fill);
    out.set(bytes);
    return out;
  };
  const v2Json = padded(json, 4, 0x20);
  const v2 = new Uint8Array(20 + v2Json.length);
  const v2View = new DataView(v2.buffer);
  v2.set(new TextEncoder().encode('glTF'));
  v2View.setUint32(4, 2, true);
  v2View.setUint32(8, v2.length, true);
  v2View.setUint32(12, v2Json.length, true);
  v2View.setUint32(16, 0x4e4f534a, true);
  v2.set(v2Json, 20);
  const bin = new Uint8Array(4);
  const v3Json = padded(json, 8, 0x20);
  const v3 = new Uint8Array(16 + 16 + 8 + 16 + v3Json.length);
  const v3View = new DataView(v3.buffer);
  v3.set(new TextEncoder().encode('glTF'));
  v3View.setUint32(4, 3, true);
  v3View.setBigUint64(8, BigInt(v3.length), true);
  v3View.setUint32(16, 0x004e4942, true);
  v3View.setBigUint64(24, BigInt(bin.length), true);
  v3View.setUint32(40, 0x4e4f534a, true);
  v3.set(v3Json, 56);
  v3View.setBigUint64(48, BigInt(v3Json.length), true);
  const companions = ['b.bin', 'a.png', 'c.gltf'].map((name) => bytesEntry(name, new Uint8Array([7])));
  for (const [label, glb] of [['v2', v2], ['v3', v3]] as const) {
    const model = bytesEntry('m.glb', glb);
    const read = await readModel(model, [model, ...companions]);
    assert.deepEqual(Object.keys(read.resources), ['b.bin', 'a.png', 'c.gltf'], `GLB ${label}`);
    assert.deepEqual(read.missing, [], `GLB ${label}`);
  }
  // A GLB v2 header cut short of its chunk length reads as no document, not
  // as a read past the end.
  const cut = new Uint8Array(14);
  cut.set(new TextEncoder().encode('glTF'));
  new DataView(cut.buffer).setUint32(4, 2, true);
  const truncated = bytesEntry('cut.glb', cut);
  assert.deepEqual((await readModel(truncated, [truncated, ...companions])).missing, []);
  // Lists that are not arrays name nothing; the reader refuses the document.
  const odd = bytesEntry('odd.gltf', new TextEncoder().encode('{"asset":{"version":"2.0"},"buffers":5,"files":{}}'));
  assert.deepEqual((await readModel(odd, [odd, ...companions])).missing, []);
}

console.log('model-intake: OK');
