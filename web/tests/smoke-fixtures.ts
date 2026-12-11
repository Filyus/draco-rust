import { deflateSync } from 'node:zlib';

export const TRIANGLE_BASE64 = 'AAAAAAAAAAAAAAAAAACAPwAAAAAAAAAAAAAAAAAAgD8AAAAA';

export function triangleBytes(): Uint8Array {
  const binary = atob(TRIANGLE_BASE64);
  return Uint8Array.from(binary, (character) => character.charCodeAt(0));
}

export function embeddedTriangle(): string {
  return JSON.stringify({
    asset: { version: '2.0' },
    buffers: [{
      byteLength: 36,
      uri: `data:application/octet-stream;base64,${TRIANGLE_BASE64}`,
    }],
    bufferViews: [{ buffer: 0, byteOffset: 0, byteLength: 36 }],
    accessors: [{
      bufferView: 0,
      componentType: 5126,
      count: 3,
      type: 'VEC3',
      min: [0, 0, 0],
      max: [1, 1, 0],
    }],
    meshes: [{
      name: 'Triangle',
      primitives: [{ attributes: { POSITION: 0 } }],
    }],
    nodes: [{ mesh: 0 }],
    scenes: [{ nodes: [0] }],
    scene: 0,
  });
}

export function externalTriangle(): string {
  return JSON.stringify({
    asset: { version: '2.0' },
    buffers: [{ uri: 'missing.bin', byteLength: 36 }],
    bufferViews: [{ buffer: 0, byteOffset: 0, byteLength: 36 }],
    accessors: [{
      bufferView: 0,
      componentType: 5126,
      count: 3,
      type: 'VEC3',
      min: [0, 0, 0],
      max: [1, 1, 0],
    }],
    meshes: [{ primitives: [{ attributes: { POSITION: 0 } }] }],
  });
}

/** CRC-32, the one checksum every PNG chunk carries. */
function crc32(bytes: Buffer): number {
  let crc = 0xffffffff;
  for (const byte of bytes) {
    crc ^= byte;
    for (let bit = 0; bit < 8; bit += 1) {
      crc = (crc >>> 1) ^ (0xedb88320 & -(crc & 1));
    }
  }
  return (crc ^ 0xffffffff) >>> 0;
}

function pngChunk(type: string, data: Buffer): Buffer {
  const header = Buffer.alloc(8);
  header.writeUInt32BE(data.length, 0);
  header.write(type, 4, 'ascii');
  const crc = Buffer.alloc(4);
  crc.writeUInt32BE(crc32(Buffer.concat([header.subarray(4), data])), 0);
  return Buffer.concat([header, data, crc]);
}

/**
 * An 8x1 truecolour PNG of alternating tangent-space normals.
 *
 * Written by hand rather than pulled from a fixture file so the stripe pattern
 * the assertions depend on is visible right here: columns tilt about 75 degrees
 * either way around the V axis. The preview lights surfaces from a smooth
 * environment map, which flattens gentle perturbations, so the fixture leans on
 * a steep tilt to make "the map is applied" separable from "it is not".
 */
export function stripeNormalMapPng(): Buffer {
  const width = 8;
  const tilted = [251, 128, 161];
  const counterTilted = [5, 128, 161];
  const row = Buffer.alloc(1 + width * 3);
  for (let x = 0; x < width; x += 1) {
    const [r, g, b] = x % 2 === 0 ? tilted : counterTilted;
    row[1 + x * 3] = r;
    row[2 + x * 3] = g;
    row[3 + x * 3] = b;
  }
  const header = Buffer.alloc(13);
  header.writeUInt32BE(width, 0);
  header.writeUInt32BE(1, 4);
  header[8] = 8; // bit depth
  header[9] = 2; // truecolour
  return Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    pngChunk('IHDR', header),
    pngChunk('IDAT', deflateSync(row)),
    pngChunk('IEND', Buffer.alloc(0)),
  ]);
}

export interface NormalMappedQuadOptions {
  normalMap?: boolean;
  scale?: number;
}

/**
 * A textured quad, optionally normal-mapped, scaled down to `scale`.
 *
 * The scale is the point of the fixture: a tangent frame derived from
 * screen-space derivatives works in world units per pixel, so a centimetre-
 * sized model produces gradients orders of magnitude smaller than a
 * metre-sized one. Rendering the same quad with and without the normal map
 * shows whether the map reaches the surface at all.
 */
export function normalMappedQuad({ normalMap = true, scale = 0.02 }: NormalMappedQuadOptions = {}): string {
  const positions = new Float32Array([-1, -1, 0, 1, -1, 0, 1, 1, 0, -1, 1, 0]);
  const normals = new Float32Array([0, 0, 1, 0, 0, 1, 0, 0, 1, 0, 0, 1]);
  const uvs = new Float32Array([0, 1, 1, 1, 1, 0, 0, 0]);
  const indices = new Uint16Array([0, 1, 2, 0, 2, 3]);
  const binary = Buffer.concat([
    Buffer.from(positions.buffer),
    Buffer.from(normals.buffer),
    Buffer.from(uvs.buffer),
    Buffer.from(indices.buffer),
  ]);
  const material = {
    pbrMetallicRoughness: { baseColorFactor: [0.8, 0.8, 0.8, 1], metallicFactor: 0, roughnessFactor: 0.3 },
    ...(normalMap ? { normalTexture: { index: 0 } } : {}),
  };
  return JSON.stringify({
    asset: { version: '2.0' },
    buffers: [{ byteLength: binary.length, uri: `data:application/octet-stream;base64,${binary.toString('base64')}` }],
    bufferViews: [
      { buffer: 0, byteOffset: 0, byteLength: 48 },
      { buffer: 0, byteOffset: 48, byteLength: 48 },
      { buffer: 0, byteOffset: 96, byteLength: 32 },
      { buffer: 0, byteOffset: 128, byteLength: 12 },
    ],
    accessors: [
      { bufferView: 0, componentType: 5126, count: 4, type: 'VEC3', min: [-1, -1, 0], max: [1, 1, 0] },
      { bufferView: 1, componentType: 5126, count: 4, type: 'VEC3' },
      { bufferView: 2, componentType: 5126, count: 4, type: 'VEC2' },
      { bufferView: 3, componentType: 5123, count: 6, type: 'SCALAR' },
    ],
    images: [{
      mimeType: 'image/png',
      uri: `data:image/png;base64,${stripeNormalMapPng().toString('base64')}`,
    }],
    textures: [{ source: 0, sampler: 0 }],
    samplers: [{ wrapS: 10497, wrapT: 10497, minFilter: 9729, magFilter: 9729 }],
    materials: [material],
    meshes: [{
      primitives: [{ attributes: { POSITION: 0, NORMAL: 1, TEXCOORD_0: 2 }, indices: 3, material: 0 }],
    }],
    nodes: [{ mesh: 0, scale: [scale, scale, scale] }],
    scenes: [{ nodes: [0] }],
    scene: 0,
  });
}

/**
 * A 1x1 truecolour PNG of one flat colour, default pure green.
 *
 * One texel is enough for what it is used for: telling a decoded image apart
 * from the opaque white texel every texture is uploaded with before its bitmap
 * arrives. Green, because that placeholder is neutral and a channel that only
 * the decoded image can raise is what makes the two separable.
 */
export function solidColorPng([red, green, blue]: [number, number, number] = [0, 255, 0]): Buffer {
  const header = Buffer.alloc(13);
  header.writeUInt32BE(1, 0);
  header.writeUInt32BE(1, 4);
  header[8] = 8; // bit depth
  header[9] = 2; // truecolour
  return Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    pngChunk('IHDR', header),
    pngChunk('IDAT', deflateSync(Buffer.from([0, red, green, blue]))),
    pngChunk('IEND', Buffer.alloc(0)),
  ]);
}

/** A 2x1 truecolour PNG: red on the left half, green on the right. */
function splitColorPng(): Buffer {
  const row = Buffer.from([0, 255, 0, 0, 0, 255, 0]);
  const header = Buffer.alloc(13);
  header.writeUInt32BE(2, 0);
  header.writeUInt32BE(1, 4);
  header[8] = 8; // bit depth
  header[9] = 2; // truecolour
  return Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    pngChunk('IHDR', header),
    pngChunk('IDAT', deflateSync(row)),
    pngChunk('IEND', Buffer.alloc(0)),
  ]);
}

export interface EmissiveTransformQuadOptions {
  offset?: number;
}

/**
 * A quad whose emissive texture is squeezed onto one half of a two-colour map
 * by `KHR_texture_transform`.
 *
 * The emissive slot is chosen because it is additive and independent of the
 * environment: whatever the lighting does, the surface reads as the colour the
 * transform selected. Both variants scale U by 0.5, so each samples exactly one
 * half of the map and the frame is a single flat colour — red at offset 0,
 * green at offset 0.5. A renderer that ignores the transform on this slot
 * produces the same half-red half-green frame for both, which is what makes the
 * pair separable rather than merely different.
 */
export function emissiveTransformQuad({ offset = 0 }: EmissiveTransformQuadOptions = {}): string {
  const positions = new Float32Array([-1, -1, 0, 1, -1, 0, 1, 1, 0, -1, 1, 0]);
  const normals = new Float32Array([0, 0, 1, 0, 0, 1, 0, 0, 1, 0, 0, 1]);
  const uvs = new Float32Array([0, 1, 1, 1, 1, 0, 0, 0]);
  const indices = new Uint16Array([0, 1, 2, 0, 2, 3]);
  const binary = Buffer.concat([
    Buffer.from(positions.buffer),
    Buffer.from(normals.buffer),
    Buffer.from(uvs.buffer),
    Buffer.from(indices.buffer),
  ]);
  return JSON.stringify({
    asset: { version: '2.0' },
    extensionsUsed: ['KHR_texture_transform'],
    buffers: [{ byteLength: binary.length, uri: `data:application/octet-stream;base64,${binary.toString('base64')}` }],
    bufferViews: [
      { buffer: 0, byteOffset: 0, byteLength: 48 },
      { buffer: 0, byteOffset: 48, byteLength: 48 },
      { buffer: 0, byteOffset: 96, byteLength: 32 },
      { buffer: 0, byteOffset: 128, byteLength: 12 },
    ],
    accessors: [
      { bufferView: 0, componentType: 5126, count: 4, type: 'VEC3', min: [-1, -1, 0], max: [1, 1, 0] },
      { bufferView: 1, componentType: 5126, count: 4, type: 'VEC3' },
      { bufferView: 2, componentType: 5126, count: 4, type: 'VEC2' },
      { bufferView: 3, componentType: 5123, count: 6, type: 'SCALAR' },
    ],
    images: [{
      mimeType: 'image/png',
      uri: `data:image/png;base64,${splitColorPng().toString('base64')}`,
    }],
    textures: [{ source: 0, sampler: 0 }],
    // Nearest and clamped: the assertion is about which half is sampled, not
    // about how the seam between them filters.
    samplers: [{ wrapS: 33071, wrapT: 33071, minFilter: 9728, magFilter: 9728 }],
    materials: [{
      pbrMetallicRoughness: { baseColorFactor: [0, 0, 0, 1], metallicFactor: 0, roughnessFactor: 1 },
      emissiveFactor: [1, 1, 1],
      emissiveTexture: {
        index: 0,
        extensions: { KHR_texture_transform: { offset: [offset, 0], scale: [0.5, 1] } },
      },
    }],
    meshes: [{
      primitives: [{ attributes: { POSITION: 0, NORMAL: 1, TEXCOORD_0: 2 }, indices: 3, material: 0 }],
    }],
    nodes: [{ mesh: 0 }],
    scenes: [{ nodes: [0] }],
    scene: 0,
  });
}

/**
 * A triangle whose three corners are red, green and blue.
 *
 * `COLOR_0` is normalized bytes, the form most exporters write, so this also
 * covers the conversion the flat writers need: PLY and Draco both want RGBA
 * bytes, and glTF states colours in 0..1.
 */
export function vertexColoredTriangle(): string {
  const positions = new Float32Array([0, 0, 0, 1, 0, 0, 0.5, 1, 0]);
  const colors = new Uint8Array([255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255]);
  const indices = new Uint16Array([0, 1, 2]);
  const binary = Buffer.concat([
    Buffer.from(positions.buffer),
    Buffer.from(colors.buffer),
    Buffer.from(indices.buffer),
  ]);
  return JSON.stringify({
    asset: { version: '2.0' },
    buffers: [{ byteLength: binary.length, uri: `data:application/octet-stream;base64,${binary.toString('base64')}` }],
    bufferViews: [
      { buffer: 0, byteOffset: 0, byteLength: 36 },
      { buffer: 0, byteOffset: 36, byteLength: 12 },
      { buffer: 0, byteOffset: 48, byteLength: 6 },
    ],
    accessors: [
      { bufferView: 0, componentType: 5126, count: 3, type: 'VEC3', min: [0, 0, 0], max: [1, 1, 0] },
      { bufferView: 1, componentType: 5121, normalized: true, count: 3, type: 'VEC4' },
      { bufferView: 2, componentType: 5123, count: 3, type: 'SCALAR' },
    ],
    meshes: [{ primitives: [{ attributes: { POSITION: 0, COLOR_0: 1 }, indices: 2 }] }],
    nodes: [{ mesh: 0 }],
    scenes: [{ nodes: [0] }],
    scene: 0,
  });
}

/**
 * A triangle carrying every attribute a `.drc` round trip can preserve:
 * positions, normals, texture coordinates and colours.
 *
 * Distinct values on every corner and every channel, so a channel that comes
 * back attached to the wrong vertex — or not at all — is visible rather than
 * coincidentally right.
 */
export function attributedTriangle(): string {
  const positions = new Float32Array([0, 0, 0, 1, 0, 0, 0.5, 1, 0]);
  const normals = new Float32Array([0, 0, 1, 0, 1, 0, 1, 0, 0]);
  const uvs = new Float32Array([0, 0, 1, 0, 0.5, 1]);
  const colors = new Uint8Array([255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255]);
  const indices = new Uint16Array([0, 1, 2]);
  const binary = Buffer.concat([
    Buffer.from(positions.buffer),
    Buffer.from(normals.buffer),
    Buffer.from(uvs.buffer),
    Buffer.from(colors.buffer),
    Buffer.from(indices.buffer),
  ]);
  return JSON.stringify({
    asset: { version: '2.0' },
    buffers: [{ byteLength: binary.length, uri: `data:application/octet-stream;base64,${binary.toString('base64')}` }],
    bufferViews: [
      { buffer: 0, byteOffset: 0, byteLength: 36 },
      { buffer: 0, byteOffset: 36, byteLength: 36 },
      { buffer: 0, byteOffset: 72, byteLength: 24 },
      { buffer: 0, byteOffset: 96, byteLength: 12 },
      { buffer: 0, byteOffset: 108, byteLength: 6 },
    ],
    accessors: [
      { bufferView: 0, componentType: 5126, count: 3, type: 'VEC3', min: [0, 0, 0], max: [1, 1, 0] },
      { bufferView: 1, componentType: 5126, count: 3, type: 'VEC3' },
      { bufferView: 2, componentType: 5126, count: 3, type: 'VEC2' },
      { bufferView: 3, componentType: 5121, normalized: true, count: 3, type: 'VEC4' },
      { bufferView: 4, componentType: 5123, count: 3, type: 'SCALAR' },
    ],
    meshes: [{
      primitives: [{
        attributes: {
          POSITION: 0, NORMAL: 1, TEXCOORD_0: 2, COLOR_0: 3,
        },
        indices: 4,
      }],
    }],
    nodes: [{ mesh: 0 }],
    scenes: [{ nodes: [0] }],
    scene: 0,
  });
}

export interface MultiUvEmissiveQuadOptions {
  /** The textureInfo's own `texCoord` — what a viewer without the extension reads. */
  texCoord?: number;
  /** `KHR_texture_transform.texCoord`, which replaces the slot's when present. */
  transformTexCoord?: number;
}

/**
 * A quad carrying two UV sets that select opposite halves of a two-colour map.
 *
 * `TEXCOORD_0` covers the red half and `TEXCOORD_1` the green one, so the frame
 * is one flat colour and names the set that was sampled. Nothing else differs
 * between the variants: a renderer that only ever reads `TEXCOORD_0` paints
 * every one of them red.
 *
 * `transformTexCoord` is the same choice made through
 * `KHR_texture_transform.texCoord`, the fallback form — the textureInfo names
 * the set an unaware viewer reads, the extension the set an aware one does.
 */
export function multiUvEmissiveQuad(
  { texCoord = 0, transformTexCoord }: MultiUvEmissiveQuadOptions = {},
): string {
  const positions = new Float32Array([-1, -1, 0, 1, -1, 0, 1, 1, 0, -1, 1, 0]);
  const normals = new Float32Array([0, 0, 1, 0, 0, 1, 0, 0, 1, 0, 0, 1]);
  const uv0 = new Float32Array([0, 1, 0.5, 1, 0.5, 0, 0, 0]);
  const uv1 = new Float32Array([0.5, 1, 1, 1, 1, 0, 0.5, 0]);
  const indices = new Uint16Array([0, 1, 2, 0, 2, 3]);
  const binary = Buffer.concat([
    Buffer.from(positions.buffer),
    Buffer.from(normals.buffer),
    Buffer.from(uv0.buffer),
    Buffer.from(uv1.buffer),
    Buffer.from(indices.buffer),
  ]);
  const transform = transformTexCoord === undefined ? undefined : {
    KHR_texture_transform: { texCoord: transformTexCoord },
  };
  return JSON.stringify({
    asset: { version: '2.0' },
    ...(transform ? { extensionsUsed: ['KHR_texture_transform'] } : {}),
    buffers: [{ byteLength: binary.length, uri: `data:application/octet-stream;base64,${binary.toString('base64')}` }],
    bufferViews: [
      { buffer: 0, byteOffset: 0, byteLength: 48 },
      { buffer: 0, byteOffset: 48, byteLength: 48 },
      { buffer: 0, byteOffset: 96, byteLength: 32 },
      { buffer: 0, byteOffset: 128, byteLength: 32 },
      { buffer: 0, byteOffset: 160, byteLength: 12 },
    ],
    accessors: [
      { bufferView: 0, componentType: 5126, count: 4, type: 'VEC3', min: [-1, -1, 0], max: [1, 1, 0] },
      { bufferView: 1, componentType: 5126, count: 4, type: 'VEC3' },
      { bufferView: 2, componentType: 5126, count: 4, type: 'VEC2' },
      { bufferView: 3, componentType: 5126, count: 4, type: 'VEC2' },
      { bufferView: 4, componentType: 5123, count: 6, type: 'SCALAR' },
    ],
    images: [{
      mimeType: 'image/png',
      uri: `data:image/png;base64,${splitColorPng().toString('base64')}`,
    }],
    textures: [{ source: 0, sampler: 0 }],
    samplers: [{ wrapS: 33071, wrapT: 33071, minFilter: 9728, magFilter: 9728 }],
    materials: [{
      pbrMetallicRoughness: { baseColorFactor: [0, 0, 0, 1], metallicFactor: 0, roughnessFactor: 1 },
      emissiveFactor: [1, 1, 1],
      emissiveTexture: { index: 0, texCoord, ...(transform ? { extensions: transform } : {}) },
    }],
    meshes: [{
      primitives: [{
        attributes: {
          POSITION: 0, NORMAL: 1, TEXCOORD_0: 2, TEXCOORD_1: 3,
        },
        indices: 4,
        material: 0,
      }],
    }],
    nodes: [{ mesh: 0 }],
    scenes: [{ nodes: [0] }],
    scene: 0,
  });
}

export function animatedTranslation(): string {
  return JSON.stringify({
    asset: { version: '2.0' },
    buffers: [{
      byteLength: 32,
      uri: 'data:application/octet-stream;base64,AAAAAAAAgD8AAAAAAAAAAAAAAAAAAIA/AAAAQAAAQEA=',
    }],
    bufferViews: [
      { buffer: 0, byteOffset: 0, byteLength: 8 },
      { buffer: 0, byteOffset: 8, byteLength: 24 },
    ],
    accessors: [
      // An animation input must declare its bounds.
      { bufferView: 0, componentType: 5126, count: 2, type: 'SCALAR', min: [0], max: [1] },
      { bufferView: 1, componentType: 5126, count: 2, type: 'VEC3' },
    ],
    nodes: [{}],
    scenes: [{ nodes: [0] }],
    scene: 0,
    animations: [{
      samplers: [{ input: 0, output: 1, interpolation: 'LINEAR' }],
      channels: [{ sampler: 0, target: { node: 0, path: 'translation' } }],
    }],
  });
}

/**
 * A GLB whose one quad is textured through `KHR_texture_basisu`.
 *
 * Built here rather than checked in because the interesting bytes are the
 * KTX2 file's, which `testdata/ktx2` already holds: everything around them is
 * the smallest glTF that can point a material at one.
 *
 * The quad faces the camera and fills the view, so what the viewport shows is
 * the texture rather than a lit surface at an angle.
 */
export function basisTexturedGlb(ktx2Bytes: Uint8Array): Uint8Array {
  const positions = new Float32Array([-1, -1, 0, 1, -1, 0, 1, 1, 0, -1, 1, 0]);
  const uvs = new Float32Array([0, 1, 1, 1, 1, 0, 0, 0]);
  const normals = new Float32Array([0, 0, 1, 0, 0, 1, 0, 0, 1, 0, 0, 1]);
  const indices = new Uint16Array([0, 1, 2, 0, 2, 3]);

  const parts: Array<Float32Array | Uint16Array | Uint8Array> = [positions, uvs, normals, indices, ktx2Bytes];
  const views: Array<{ buffer: number; byteOffset: number; byteLength: number }> = [];
  let offset = 0;
  const chunks: Uint8Array[] = [];
  for (const part of parts) {
    const bytes = new Uint8Array(part.buffer.slice(part.byteOffset, part.byteOffset + part.byteLength));
    views.push({ buffer: 0, byteOffset: offset, byteLength: bytes.length });
    chunks.push(bytes);
    offset += bytes.length;
    // Every view starts on a four-byte boundary, which glTF requires of
    // accessors and which keeps the image view aligned too.
    const padding = (4 - (offset % 4)) % 4;
    if (padding) {
      chunks.push(new Uint8Array(padding));
      offset += padding;
    }
  }

  const json = {
    asset: { version: '2.0' },
    extensionsUsed: ['KHR_texture_basisu'],
    extensionsRequired: ['KHR_texture_basisu'],
    buffers: [{ byteLength: offset }],
    bufferViews: views,
    accessors: [
      { bufferView: 0, componentType: 5126, count: 4, type: 'VEC3', min: [-1, -1, 0], max: [1, 1, 0] },
      { bufferView: 1, componentType: 5126, count: 4, type: 'VEC2' },
      { bufferView: 2, componentType: 5126, count: 4, type: 'VEC3' },
      { bufferView: 3, componentType: 5123, count: 6, type: 'SCALAR' },
    ],
    images: [{ bufferView: 4, mimeType: 'image/ktx2' }],
    textures: [{ extensions: { KHR_texture_basisu: { source: 0 } } }],
    materials: [{
      pbrMetallicRoughness: {
        baseColorTexture: { index: 0 },
        metallicFactor: 0,
        roughnessFactor: 1,
      },
      // Emissive as well as base colour, so what the viewport shows is the
      // texture itself rather than the texture times whatever the light does.
      emissiveFactor: [1, 1, 1],
      emissiveTexture: { index: 0 },
    }],
    meshes: [{ primitives: [{ attributes: { POSITION: 0, TEXCOORD_0: 1, NORMAL: 2 }, indices: 3, material: 0 }] }],
    nodes: [{ mesh: 0 }],
    scenes: [{ nodes: [0] }],
    scene: 0,
  };

  const jsonBytes = new TextEncoder().encode(JSON.stringify(json));
  const jsonPadded = new Uint8Array(jsonBytes.length + ((4 - (jsonBytes.length % 4)) % 4)).fill(0x20);
  jsonPadded.set(jsonBytes);

  const binary = new Uint8Array(offset);
  let at = 0;
  for (const chunk of chunks) {
    binary.set(chunk, at);
    at += chunk.length;
  }

  const total = 12 + 8 + jsonPadded.length + 8 + binary.length;
  const glb = new Uint8Array(total);
  const view = new DataView(glb.buffer);
  view.setUint32(0, 0x46546c67, true);
  view.setUint32(4, 2, true);
  view.setUint32(8, total, true);
  view.setUint32(12, jsonPadded.length, true);
  view.setUint32(16, 0x4e4f534a, true);
  glb.set(jsonPadded, 20);
  view.setUint32(20 + jsonPadded.length, binary.length, true);
  view.setUint32(24 + jsonPadded.length, 0x004e4942, true);
  glb.set(binary, 28 + jsonPadded.length);
  return glb;
}

/**
 * A Gaussian-splat PLY in miniature: the properties 3DGS writes, in the order
 * it writes them, over a small grid of points.
 *
 * The values sit in the ranges a trained scene has -- logit opacity, log
 * scale, a unit quaternion, small harmonics -- and differ from point to point,
 * so a writer that dropped, reordered or flattened a property cannot pass by
 * accident. `values` returns what was written, per property, for comparison.
 */
export function tinySplatPly(points = 64): { bytes: Buffer; values: Record<string, number[]> } {
  const names = [
    'x', 'y', 'z', 'nx', 'ny', 'nz',
    ...[0, 1, 2].map((i) => `f_dc_${i}`),
    ...Array.from({ length: 45 }, (_, i) => `f_rest_${i}`),
    'opacity',
    ...[0, 1, 2].map((i) => `scale_${i}`),
    ...[0, 1, 2, 3].map((i) => `rot_${i}`),
  ];
  const values: Record<string, number[]> = Object.fromEntries(names.map((name) => [name, []]));
  for (let point = 0; point < points; point += 1) {
    const t = point / Math.max(1, points - 1);
    values.x.push(point % 8);
    values.y.push(Math.floor(point / 8));
    values.z.push(Math.sin(point));
    for (const name of ['nx', 'ny', 'nz']) values[name].push(0);
    for (let i = 0; i < 3; i += 1) values[`f_dc_${i}`].push(Math.sin(point + i) * 1.5);
    for (let i = 0; i < 45; i += 1) values[`f_rest_${i}`].push(Math.cos(point * 0.7 + i) * 0.2);
    values.opacity.push(-2 + 7 * t);
    for (let i = 0; i < 3; i += 1) values[`scale_${i}`].push(-4 + 3 * ((point + i) % 5) / 4);
    const half = (point % 12) * 0.1;
    const quaternion = [Math.cos(half), Math.sin(half), 0, 0];
    for (let i = 0; i < 4; i += 1) values[`rot_${i}`].push(quaternion[i]);
  }

  const header = [
    'ply',
    'format binary_little_endian 1.0',
    `element vertex ${points}`,
    ...names.map((name) => `property float ${name}`),
    'end_header',
    '',
  ].join('\n');
  const body = Buffer.alloc(points * names.length * 4);
  for (let point = 0; point < points; point += 1) {
    names.forEach((name, index) => {
      body.writeFloatLE(values[name][point], (point * names.length + index) * 4);
    });
  }
  return { bytes: Buffer.concat([Buffer.from(header, 'ascii'), body]), values };
}

/**
 * The same splats as `tinySplatPly`, as a `KHR_gaussian_splatting` glTF.
 *
 * Stored in the PLY's own frame, as trained data is, and placed by a node
 * whose rotation (`x, y, z, w`) turns it: `[1, 0, 0, 0]` is the half turn about
 * X that the PLY reader applies itself, so with that rotation the two files
 * describe one scene. Every domain is converted the way the reader converts a
 * PLY -- from the same float32 inputs, by the same formulas -- so the two
 * clouds can be compared value for value rather than to a tolerance chosen to
 * make them pass.
 */
export function tinySplatGltf(points = 64, nodeRotation: number[] = [1, 0, 0, 0]): string {
  const { values } = tinySplatPly(points);
  const f32 = (value: number) => Math.fround(value);
  const planes: Record<string, { type: string; data: number[] }> = {
    POSITION: { type: 'VEC3', data: [] },
    'KHR_gaussian_splatting:ROTATION': { type: 'VEC4', data: [] },
    'KHR_gaussian_splatting:SCALE': { type: 'VEC3', data: [] },
    'KHR_gaussian_splatting:OPACITY': { type: 'SCALAR', data: [] },
    'KHR_gaussian_splatting:SH_DEGREE_0_COEF_0': { type: 'VEC3', data: [] },
  };
  const bands = [3, 5, 7];
  bands.forEach((count, band) => {
    for (let coefficient = 0; coefficient < count; coefficient += 1) {
      planes[`KHR_gaussian_splatting:SH_DEGREE_${band + 1}_COEF_${coefficient}`] = { type: 'VEC3', data: [] };
    }
  });
  for (let point = 0; point < points; point += 1) {
    const at = (name: string) => f32(values[name][point]);
    planes.POSITION.data.push(at('x'), at('y'), at('z'));
    const [w, x, y, z] = [at('rot_0'), at('rot_1'), at('rot_2'), at('rot_3')];
    const length = Math.hypot(w, x, y, z);
    planes['KHR_gaussian_splatting:ROTATION'].data.push(x / length, y / length, z / length, w / length);
    for (let axis = 0; axis < 3; axis += 1) {
      planes['KHR_gaussian_splatting:SCALE'].data.push(Math.exp(at(`scale_${axis}`)));
    }
    planes['KHR_gaussian_splatting:OPACITY'].data.push(1 / (1 + Math.exp(-at('opacity'))));
    planes['KHR_gaussian_splatting:SH_DEGREE_0_COEF_0'].data.push(at('f_dc_0'), at('f_dc_1'), at('f_dc_2'));
    // f_rest is channel-major; glTF's coefficient k is (red k, green k, blue k).
    let k = 0;
    bands.forEach((count, band) => {
      for (let coefficient = 0; coefficient < count; coefficient += 1, k += 1) {
        planes[`KHR_gaussian_splatting:SH_DEGREE_${band + 1}_COEF_${coefficient}`].data
          .push(at(`f_rest_${k}`), at(`f_rest_${k + 15}`), at(`f_rest_${k + 30}`));
      }
    });
  }

  const chunks: Buffer[] = [];
  const bufferViews: object[] = [];
  const accessors: object[] = [];
  const attributes: Record<string, number> = {};
  let offset = 0;
  for (const [semantic, plane] of Object.entries(planes)) {
    const bytes = Buffer.from(new Float32Array(plane.data).buffer);
    chunks.push(bytes);
    bufferViews.push({ buffer: 0, byteOffset: offset, byteLength: bytes.length });
    const accessor: Record<string, unknown> = {
      bufferView: bufferViews.length - 1,
      componentType: 5126,
      count: points,
      type: plane.type,
    };
    if (semantic === 'POSITION') {
      accessor.min = [0, 1, 2].map((axis) => Math.min(...plane.data.filter((_, i) => i % 3 === axis)));
      accessor.max = [0, 1, 2].map((axis) => Math.max(...plane.data.filter((_, i) => i % 3 === axis)));
    }
    accessors.push(accessor);
    attributes[semantic] = accessors.length - 1;
    offset += bytes.length;
  }
  const buffer = Buffer.concat(chunks);
  return JSON.stringify({
    asset: { version: '2.0' },
    extensionsUsed: ['KHR_gaussian_splatting'],
    scene: 0,
    scenes: [{ nodes: [0] }],
    nodes: [{ mesh: 0, rotation: nodeRotation }],
    meshes: [{
      primitives: [{
        mode: 0,
        attributes,
        extensions: {
          KHR_gaussian_splatting: { kernel: 'ellipse', colorSpace: 'srgb_rec709_display' },
        },
      }],
    }],
    buffers: [{ byteLength: buffer.length, uri: `data:application/octet-stream;base64,${buffer.toString('base64')}` }],
    bufferViews,
    accessors,
  });
}
