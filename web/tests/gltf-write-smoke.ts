import { readFile } from 'node:fs/promises';
import { dirname, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

import { validateBytes } from 'gltf-validator';

import { decodeFirstDracoPrimitive } from './draco-interop.ts';

const here = dirname(fileURLToPath(import.meta.url));
const pkg = resolve(here, '..', 'www', 'pkg');
const api = await import(pathToFileURL(resolve(pkg, 'gltf.js')).href) as any;
const wasm = await readFile(resolve(pkg, 'gltf_bg.wasm'));
await api.default({ module_or_path: wasm });

const values = new Float32Array([
  0, 0, 0,
  1, 0, 0,
  0, 1, 0,
]);
const positions = new Uint8Array(values.buffer.slice(0));
const indices = new Uint8Array(new Uint16Array([0, 1, 2]).buffer);
const geometry = new api.PackedGeometry(4);
geometry.addAttribute('POSITION', 3, 3, 5126, false, positions);
geometry.setIndices(3, 5123, indices);
geometry.validate('2.0');

const options = new api.GeometryWriteOptions();
const draco = process.argv.includes('--draco');
if (draco) {
  if (typeof options.useDraco !== 'function') {
    throw new Error('Draco writer method is missing');
  }
  options.useDraco(5, 5, false);
}
const document = api.GltfAsset.fromGeometry(geometry, '2.0', options);
const glb = document.glb(2);
const validation = await validateBytes(glb, { uri: 'packed-geometry.glb' });
if (validation.issues.numErrors !== 0) {
  throw new Error(`generated GLB is invalid: ${JSON.stringify(validation.issues.messages)}`);
}
const reloaded = new api.GltfAsset(glb, '2.0');
const packed = reloaded.readPrimitive(0, 0);
if (
  packed.attributeSemantic(0) !== 'POSITION'
  || packed.attributeElementCount(0) !== 3
  || packed.attributeBytes(0).length !== 36
  || packed.indexCount() !== 3
) {
  throw new Error('glTF write roundtrip failed');
}
if (draco) {
  const decoded = await decodeFirstDracoPrimitive(glb);
  if (
    decoded.points !== 3
    || decoded.faces !== 1
    || decoded.declaredPoints !== decoded.points
    || decoded.declaredIndices !== decoded.faces * 3
  ) {
    throw new Error(`official draco3d metadata mismatch: ${JSON.stringify(decoded)}`);
  }
}

if (draco) {
  const advanced = new api.GeometryWriteOptions();
  advanced.useDraco(5, 5, false, {
    position_bits: 14,
    position_quantization_grid: { origin: [0, 0, 0], range: 1 },
    max_output_bytes: 1024,
  });
  const advancedAsset = api.GltfAsset.fromGeometry(geometry, '2.0', advanced);
  const advancedGeometry = advancedAsset.readPrimitive(0, 0);
  if (advancedGeometry.attributeElementCount(0) !== 3) {
    throw new Error('advanced GeometryWriteOptions Draco roundtrip failed');
  }

  const capped = new api.GeometryWriteOptions();
  capped.useDraco(5, 5, false, { max_output_bytes: 1 });
  let capRefused = false;
  try {
    api.GltfAsset.fromGeometry(geometry, '2.0', capped);
  } catch (error) {
    capRefused = /limit/i.test(String(error));
  }
  if (!capRefused) throw new Error('max_output_bytes did not reject an oversized glTF result');

  const raw = api.GltfAsset.fromGeometry(geometry, '2.0', new api.GeometryWriteOptions());
  raw.compressPrimitive(0, 0, 5, 5, 14, 0, 0, 0, 0, 0, {
    position_quantization_grid: { origin: [0, 0, 0], range: 1 },
    max_output_bytes: 1024,
  });
  const direct = raw.readPrimitive(0, 0);
  if (direct.attributeElementCount(0) !== 3) {
    throw new Error('advanced compressPrimitive Draco roundtrip failed');
  }

  const points = new api.PackedGeometry(0);
  points.addAttribute('POSITION', 3, 3, 5126, false, positions);
  points.validate('2.0');
  const pointAsset = api.GltfAsset.fromGeometry(
    points,
    '2.0',
    new api.GeometryWriteOptions(),
  );
  let pointsRefused = false;
  try {
    pointAsset.compressPrimitive(0, 0, 5, 5, 14, 0, 0, 0, 0, 0);
  } catch (error) {
    pointsRefused = /allow_points/i.test(String(error));
  }
  if (!pointsRefused) throw new Error('POINTS compression was not opt-in');
  const pointReport = pointAsset.compressPrimitive(0, 0, 5, 5, 14, 0, 0, 0, 0, 0, {
    allow_points: true,
    prediction_search: true,
    point_order_search: true,
  });
  if (pointReport.method !== 'kd-tree') {
    throw new Error(`Expected KD-tree compression report, got ${pointReport.method}`);
  }
  const pointGeometry = pointAsset.readPrimitive(0, 0);
  if (pointGeometry.mode() !== 0 || pointGeometry.attributeElementCount(0) !== 3) {
    throw new Error('opt-in Draco point-cloud roundtrip failed');
  }

  const fixture = resolve(here, '../../testdata/GaussianSplats');
  const source = await readFile(resolve(fixture, 'tiny-splat.gltf'));
  const payload = await readFile(resolve(fixture, 'tiny-splat.bin'));
  const experimental = api.GltfAsset.withResources(source, { 'tiny-splat.bin': payload }, '2.0');
  try {
    experimental.compressPrimitive(0, 0, 5, 5, 0, 0, 0, 0, 0, 0, {
      compress_splats: true,
    });
    const manifest = JSON.parse(new TextDecoder().decode(experimental.json()));
    const extensions = manifest.meshes[0].primitives[0].extensions;
    const child = 'TEST_gaussian_splatting_compression_draco';
    if (!extensions.KHR_gaussian_splatting.extensions[child]
      || extensions.KHR_draco_mesh_compression
      || !manifest.extensionsRequired.includes(child)) {
      throw new Error('experimental splats must use the nested Draco extension');
    }
    const reopened = new api.GltfAsset(experimental.glb(2), '2.0');
    const packed = reopened.readPrimitive(0, 0);
    try {
      if (packed.mode() !== 0 || packed.attributeElementCount(0) !== 64) {
        throw new Error('experimental splat GLB roundtrip failed');
      }
    } finally {
      packed.free();
      reopened.free();
    }
  } finally {
    experimental.free();
  }

  const splat = new api.PackedGeometry(0);
  const prefix = 'KHR_gaussian_splatting:';
  const rotation = `${prefix}ROTATION`;
  const opacity = `${prefix}OPACITY`;
  const sh = `${prefix}SH_DEGREE_0_COEF_0`;
  const rotations = new Float32Array([Math.SQRT1_2, 0, 0, Math.SQRT1_2, 0, 0, 0, 1, 1, 0, 0, 0]);
  const shValues = new Float32Array([-0.22, -0.22, -0.22, 0, 0, 0, 0.25, 0.25, 0.25]);
  splat.addAttribute('POSITION', 3, 3, 5126, false, positions);
  splat.addAttribute(rotation, 3, 4, 5126, false, new Uint8Array(rotations.buffer));
  splat.addAttribute(`${prefix}SCALE`, 3, 3, 5121, false, new Uint8Array(9).fill(1));
  splat.addAttribute(opacity, 3, 1, 5126, false, new Uint8Array(new Float32Array([0.0013, 0.5, 1]).buffer));
  splat.addAttribute(sh, 3, 3, 5126, false, new Uint8Array(shValues.buffer));
  const splatOptions = {
    allow_points: true,
    generic_bits: 8,
    gaussian_splat_quantization: {
      scale_bits: 8,
      sh_degrees: [{ bits: 3, max_abs: 0.25 }],
    },
  };
  const splatWriter = new api.GeometryWriteOptions();
  splatWriter.useDraco(5, 5, false, splatOptions);
  const writtenSplat = api.GltfAsset.fromGeometry(splat, '2.0', splatWriter);
  const compressedSplat = api.GltfAsset.fromGeometry(splat, '2.0', new api.GeometryWriteOptions());
  compressedSplat.compressPrimitive(0, 0, 5, 5, 14, 0, 0, 0, 0, 0, {
    ...splatOptions,
    gaussian_splat_quantization: {
      ...splatOptions.gaussian_splat_quantization,
      sh_coefficients: { [sh]: 'preserve' },
    },
  });
  for (const asset of [writtenSplat, compressedSplat]) {
    const decoded = new api.GltfAsset(asset.glb(2), '2.0').readPrimitive(0, 0);
    const readFloats = (semantic: string) => {
      for (let i = 0; i < decoded.attributeCount(); i++) {
        if (decoded.attributeSemantic(i) === semantic) {
          return new Float32Array(Uint8Array.from(decoded.attributeBytes(i)).buffer);
        }
      }
      throw new Error(`Missing splat attribute ${semantic}`);
    };
    const coefficients = readFloats(sh);
    if (asset === writtenSplat && (coefficients[0] === shValues[0] || coefficients[3] !== 0)) {
      throw new Error('SH grid did not quantize while preserving zero');
    }
    if (asset === compressedSplat && coefficients.some((value, i) => value !== shValues[i])) {
      throw new Error('SH coefficient override did not preserve the original data');
    }
    if (readFloats(rotation).some((value, i) => value !== rotations[i])) {
      throw new Error('Splat rotation did not retain Float32 precision');
    }
    if (Math.max(...readFloats(opacity)) !== 1) {
      throw new Error('Quantized splat opacity did not preserve the upper endpoint');
    }
  }

  const quantizedRotationSplat = api.GltfAsset.fromGeometry(splat, '2.0', new api.GeometryWriteOptions());
  const quantizedRotationReport = quantizedRotationSplat.compressPrimitive(0, 0, 5, 5, 14, 0, 0, 0, 0, 0, {
    ...splatOptions,
    gaussian_splat_quantization: {
      ...splatOptions.gaussian_splat_quantization,
      rotation_bits: 8,
    },
  });
  if (quantizedRotationReport.method !== 'sequential') {
    throw new Error(`Expected sequential report for splat, got ${quantizedRotationReport.method}`);
  }
  const decodedQuantized = new api.GltfAsset(quantizedRotationSplat.glb(2), '2.0').readPrimitive(0, 0);
  let quantizedRotationBytes: Float32Array | null = null;
  for (let i = 0; i < decodedQuantized.attributeCount(); i++) {
    if (decodedQuantized.attributeSemantic(i) === rotation) {
      quantizedRotationBytes = new Float32Array(Uint8Array.from(decodedQuantized.attributeBytes(i)).buffer);
      break;
    }
  }
  if (!quantizedRotationBytes || quantizedRotationBytes.every((value, i) => value === rotations[i])) {
    throw new Error('rotation_bits did not quantize Float32 splat rotation');
  }
}
const bundle = document.gltfBundle();
if (bundle.resourceCount() !== 1 || bundle.resourceBytes(0).length === 0) {
  throw new Error('glTF JSON bundle is incomplete');
}

// Two buffers and an extension the library does not know: `glb` refuses the
// merge, `glbExport` with the opt-in merges and names what it took on trust.
const twoBuffers = new TextEncoder().encode(JSON.stringify({
  asset: { version: '2.0' },
  extensionsUsed: ['VENDOR_tag'],
  extensions: { VENDOR_tag: {} },
  buffers: [
    { byteLength: 4, uri: 'data:application/octet-stream;base64,AQIDBA==' },
    { byteLength: 4, uri: 'data:application/octet-stream;base64,BQYHCA==' },
  ],
  bufferViews: [{ buffer: 0, byteLength: 4 }, { buffer: 1, byteLength: 4 }],
}));
const vendorAsset = new api.GltfAsset(twoBuffers, '2.0');
let refused = false;
try {
  vendorAsset.glb(2);
} catch (error) {
  refused = String(error).includes('VENDOR_tag');
}
if (!refused) throw new Error('glb(2) must refuse an unverified merge by name');
const merged = vendorAsset.glbExport(2, true);
const unverified = merged.unverifiedExtensions();
if (unverified.length !== 1 || unverified[0] !== 'VENDOR_tag') {
  throw new Error(`glbExport must name VENDOR_tag, got ${JSON.stringify(unverified)}`);
}
const mergedValidation = await validateBytes(merged.bytes(), { uri: 'merged.glb' });
if (mergedValidation.issues.numErrors !== 0) {
  throw new Error(`merged GLB is invalid: ${JSON.stringify(mergedValidation.issues.messages)}`);
}
merged.free();
vendorAsset.free();

// A chunk of a type the library does not know rides through GLB v2 after the
// BIN chunk, until the caller drops it.
function glbV2(chunks: [number, Uint8Array][]): Uint8Array {
  const padded = chunks.map(([kind, data]) => {
    const body = new Uint8Array(Math.ceil(data.length / 4) * 4).fill(kind === 0x4e4f534a ? 0x20 : 0);
    body.set(data);
    return [kind, body] as const;
  });
  const total = 12 + padded.reduce((sum, [, body]) => sum + 8 + body.length, 0);
  const out = new Uint8Array(total);
  const view = new DataView(out.buffer);
  view.setUint32(0, 0x46546c67, true);
  view.setUint32(4, 2, true);
  view.setUint32(8, total, true);
  let offset = 12;
  for (const [kind, body] of padded) {
    view.setUint32(offset, body.length, true);
    view.setUint32(offset + 4, kind, true);
    out.set(body, offset + 8);
    offset += 8 + body.length;
  }
  return out;
}
function chunkKinds(glb: Uint8Array): number[] {
  const view = new DataView(glb.buffer, glb.byteOffset, glb.byteLength);
  const kinds = [];
  for (let offset = 12; offset < glb.length; offset += 8 + view.getUint32(offset, true)) {
    kinds.push(view.getUint32(offset + 4, true));
  }
  return kinds;
}
const XTRA = 0x41525458;
const withExtra = glbV2([
  [0x4e4f534a, new TextEncoder().encode(JSON.stringify({
    asset: { version: '2.0' },
    buffers: [{ byteLength: 4 }],
    bufferViews: [{ buffer: 0, byteLength: 4 }],
  }))],
  [0x004e4942, new Uint8Array([1, 2, 3, 4])],
  [XTRA, new TextEncoder().encode('tail')],
]);
const extraAsset = new api.GltfAsset(withExtra, '2.0');
const kept = extraAsset.glb(2);
if (JSON.stringify(chunkKinds(kept)) !== JSON.stringify([0x4e4f534a, 0x004e4942, XTRA])) {
  throw new Error(`glb(2) must keep the extra chunk, got ${chunkKinds(kept)}`);
}
const keptValidation = await validateBytes(kept, { uri: 'extra-chunk.glb' });
if (keptValidation.issues.numErrors !== 0) {
  throw new Error(`GLB with an extra chunk is invalid: ${JSON.stringify(keptValidation.issues.messages)}`);
}
const keptExport = extraAsset.glbExport(2, false);
if (keptExport.movedGlbChunks().length !== 0) {
  throw new Error(`an extra chunk behind the BIN chunk stays put, got ${keptExport.movedGlbChunks()}`);
}
keptExport.free();
if (extraAsset.dropGlbExtraChunks(false).length !== 0) {
  throw new Error('GLB v2 holds an unknown chunk type, so nothing is dropped for it');
}
const droppedChunks = Array.from(extraAsset.dropGlbExtraChunks(true));
if (JSON.stringify(droppedChunks) !== '[2]') {
  throw new Error(`dropGlbExtraChunks(true) must drop chunk 2, got ${droppedChunks}`);
}
if (chunkKinds(extraAsset.glb(2)).length !== 2) throw new Error('the dropped chunk came back');
extraAsset.free();
console.log(`glTF ${draco ? 'Draco' : 'raw'} writer smoke passed`);
