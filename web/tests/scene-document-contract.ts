import assert from 'node:assert/strict';
import {
    SCENE_DOCUMENT_VERSION,
    assertValidSceneDocument,
    cloneSceneDocument,
    createSceneDocument,
    sceneDocumentTransferables,
    validateSceneDocument,
} from '../src/scene-document.ts';
import { glbToEmbeddedGltf, lowerSceneDocumentToGltf } from '../src/scene-document-gltf.ts';

function bytes(values: Float32Array | Uint16Array): Uint8Array {
    return new Uint8Array(values.buffer.slice(values.byteOffset, values.byteOffset + values.byteLength));
}

const positions = bytes(new Float32Array([
    0, 0, 0,
    1, 0, 0,
    0, 1, 0,
]));
const indices = bytes(new Uint16Array([0, 1, 2]));
const times = bytes(new Float32Array([0, 1]));
const translations = bytes(new Float32Array([0, 0, 0, 1, 0, 0]));
const inverseBind = bytes(new Float32Array([
    1, 0, 0, 0,
    0, 1, 0, 0,
    0, 0, 1, 0,
    0, 0, 0, 1,
]));
const morph = bytes(new Float32Array([
    0, 0, 0,
    0, 0.25, 0,
    0, 0, 0,
]));

const document = createSceneDocument({
    resources: [{ name: 'albedo.png', mimeType: 'image/png', bytes: new Uint8Array([137, 80, 78, 71]) }],
    textures: [{ name: 'albedo', resource: 0, sampler: { wrapS: 10497, wrapT: 10497 } }],
    materials: [{
        name: 'paint',
        baseColorFactor: [1, 0.5, 0.25, 1],
        metallicFactor: 0,
        roughnessFactor: 0.75,
        emissiveFactor: [0, 0, 0],
        baseColorTexture: {
            texture: 0,
            texCoord: 0,
            transform: { offset: [0.25, 0.5], scale: [2, 1], rotation: 0.125, texCoord: 1 },
        },
        normalTexture: { texture: 0, texCoord: 0, scale: 0.75 },
        occlusionTexture: { texture: 0, texCoord: 0, strength: 0.5 },
    }],
    accessors: [
        { bytes: positions, componentType: 5126, components: 3, count: 3 },
        { bytes: indices, componentType: 5123, components: 1, count: 3 },
        { bytes: times, componentType: 5126, components: 1, count: 2 },
        { bytes: translations, componentType: 5126, components: 3, count: 2 },
        { bytes: morph, componentType: 5126, components: 3, count: 3 },
        { bytes: inverseBind, componentType: 5126, components: 16, count: 1 },
    ],
    meshes: [{
        name: 'Triangle',
        weights: [0],
        primitives: [{
            attributes: { POSITION: 0 },
            indices: 1,
            material: 0,
            targets: [{ POSITION: 4 }],
        }],
    }],
    nodes: [{
        name: 'Mesh',
        translation: [0, 0, 0],
        rotation: [0, 0, 0, 1],
        scale: [1, 1, 1],
        mesh: 0,
        skin: 0,
        weights: [0],
        children: [1],
    }, {
        name: 'Joint',
        translation: [0, 0, 0],
        rotation: [0, 0, 0, 1],
        scale: [1, 1, 1],
    }],
    rootNodes: [0],
    skins: [{ name: 'Skin', joints: [1], inverseBindMatrices: 5, skeleton: 1 }],
    animations: [{
        name: 'Move',
        duration: 1,
        samplers: [{ input: 2, output: 3, interpolation: 'LINEAR' }],
        channels: [{ sampler: 0, node: 0, path: 'translation' }],
    }],
});

assert.equal(document.version, SCENE_DOCUMENT_VERSION);
const result = assertValidSceneDocument(document);
assert.deepEqual(result.errors, []);
assert.equal(result.capabilities.resources, true);
assert.equal(result.capabilities.skins, true);
assert.equal(result.capabilities.morphTargets, true);
assert.equal(result.capabilities.animations, true);
assert.equal(result.capabilities.maxSkinJoints, 1);
assert.equal(result.capabilities.maxMorphTargets, 1);

const cloned = cloneSceneDocument(document);
assert.notEqual(cloned.accessors[0].bytes, document.accessors[0].bytes);
assert.deepEqual(cloned.accessors[0].bytes, document.accessors[0].bytes);
assert.equal(sceneDocumentTransferables(document).length, document.accessors.length + document.resources.length);

const matrixDocument = cloneSceneDocument(document);
delete matrixDocument.nodes[1].translation;
delete matrixDocument.nodes[1].rotation;
delete matrixDocument.nodes[1].scale;
matrixDocument.nodes[1].matrix = [
    1, 0, 0, 0,
    0, 0, -1, 0,
    0, 1, 0, 0,
    0, 0, 0, 1,
];
const matrixResult = validateSceneDocument(matrixDocument);
assert.equal(matrixResult.ok, true);
assert.equal(matrixResult.capabilities.matrixNodes, true);
assert.deepEqual(matrixResult.warnings, result.warnings);

const loweredStatic = lowerSceneDocumentToGltf(matrixDocument);
const decode = (json: Uint8Array) => JSON.parse(new TextDecoder().decode(json));
assert.deepEqual(decode(loweredStatic.json).nodes[1].matrix, matrixDocument.nodes[1].matrix);
matrixDocument.animations[0].channels[0].node = 1;
const animatedMatrix = validateSceneDocument(matrixDocument);
assert.equal(animatedMatrix.ok, true);
assert.match(animatedMatrix.warnings.join('\n'), /targets a matrix node/);
const loweredAnimated = lowerSceneDocumentToGltf(matrixDocument);
assert.equal(decode(loweredAnimated.json).nodes[1].matrix, undefined);
assert.ok(decode(loweredAnimated.json).nodes[1].rotation);
assert.match(loweredAnimated.warnings.join('\n'), /baked to local TRS/);

const invalid = cloneSceneDocument(document);
invalid.accessors[0].bytes = new Uint8Array(1);
invalid.nodes[1].children = [0];
const invalidResult = validateSceneDocument(invalid);
assert.equal(invalidResult.ok, false);
assert.match(invalidResult.errors.join('\n'), /bytes length/);
assert.match(invalidResult.errors.join('\n'), /hierarchy cycle/);

// A glTF 2.1 GLB names its BIN chunk; the embedded `.gltf` keeps only the URI,
// and the rest of the JSON as it was written, 64-bit bounds past 2^53 included.
{
  const glbOf = (document: string, padding = ' ') => {
    const json = new TextEncoder().encode(document.padEnd(Math.ceil(document.length / 4) * 4 + 4, padding));
    const bin = new Uint8Array([1, 2, 3, 0]);
    const glb = new Uint8Array(12 + 8 + json.length + 8 + bin.length);
    const view = new DataView(glb.buffer);
    view.setUint32(0, 0x46546c67, true);
    view.setUint32(4, 2, true);
    view.setUint32(8, glb.length, true);
    view.setUint32(12, json.length, true);
    view.setUint32(16, 0x4e4f534a, true);
    glb.set(json, 20);
    view.setUint32(20 + json.length, bin.length, true);
    view.setUint32(24 + json.length, 0x004e4942, true);
    glb.set(bin, 28 + json.length);
    return glb;
  };
  const embedded = glbToEmbeddedGltf(glbOf(
    '{"asset":{"version":"2.1"},"buffers":[{"byteLength":3,"chunk":1,"name":"b\\"}"}],'
    + '"accessors":[{"componentType":5135,"type":"SCALAR","count":1,"min":[9007199254740993],"max":[9007199254740993]}]}',
  ));
  const buffer = JSON.parse(embedded).buffers[0];
  assert.equal(buffer.chunk, undefined, 'a .gltf buffer must not name a GLB chunk');
  assert.equal(buffer.uri, 'data:application/octet-stream;base64,AQID');
  assert.equal(buffer.name, 'b"}');
  assert.match(embedded, /"min":\[9007199254740993\],"max":\[9007199254740993\]/);
  assert.throws(
    () => glbToEmbeddedGltf(glbOf(
      '{"asset":{"version":"2.1"},"buffers":[{"byteLength":3,"chunk":1}],"uniqueIds":{"c":{"pointer":"/buffers/0/chunk"}}}',
    )),
    /unique ID "c"/,
  );

  // NUL padding is padding too.
  const nulPadded = glbToEmbeddedGltf(glbOf('{"asset":{"version":"2.0"},"buffers":[{"byteLength":3}]}', '\0'));
  assert.equal(JSON.parse(nulPadded).buffers[0].uri, 'data:application/octet-stream;base64,AQID');
  // A buffer with any `uri` is not the BIN chunk, and gets no second one.
  for (const uri of ['""', 'null']) {
    const kept = glbToEmbeddedGltf(glbOf(`{"asset":{"version":"2.0"},"buffers":[{"byteLength":3,"uri":${uri}}]}`));
    assert.equal(kept.match(/"uri"/g)?.length, 1, `uri ${uri}`);
  }
  // The scanner and JSON.parse disagree on which of two keys counts.
  for (const document of [
    '{"asset":{"version":"2.0"},"buffers":[{"byteLength":3}],"buffers":[{"byteLength":3,"uri":"a.bin"}]}',
    '{"asset":{"version":"2.0"},"buffers":[{"byteLength":3,"byteLength":2}]}',
  ]) {
    assert.throws(() => glbToEmbeddedGltf(glbOf(document)), /twice/, document);
  }
  // A string too long for the engine is said in words.
  const btoaOf = globalThis.btoa;
  globalThis.btoa = () => {
    throw new RangeError('Invalid string length');
  };
  try {
    assert.throws(
      () => glbToEmbeddedGltf(glbOf('{"asset":{"version":"2.0"},"buffers":[{"byteLength":3}]}')),
      /export as GLB/,
    );
  } finally {
    globalThis.btoa = btoaOf;
  }
}

console.log('SceneDocument contract validation passed');
