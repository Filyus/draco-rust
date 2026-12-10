import type { LoadedLayerSet, LoadedMesh, OpaqueAttribute } from '../mesh-loader.ts';
import { FBX_METERS_Y_UP } from '../fbx-space.ts';
import { buildSceneDocumentFromMeshes, flattenSceneDocument } from '../mesh-scene-document.ts';
import type { MeshDocumentOptions } from '../mesh-scene-document.ts';
import type { SceneCapabilities, SceneDocument } from '../scene-document.ts';
import { buildFbxSceneFromDocument } from '../fbx-scene-document-writer.ts';
import { buildFbxSceneFromGltf, buildFlatSceneMeshesFromGltf } from '../gltf-loader.ts';
import { glbToEmbeddedGltf, serializeSceneDocumentToGlb } from '../scene-document-gltf.ts';
import type { FbxSceneData, LoadedFile } from './state.ts';
import { modules, state } from './state.ts';
import { SPLAT_BUDGET, isSplatPly, splatBitsFor } from '../splat.ts';
import type { GltfAsset } from '../wasm-modules.ts';

/**
 * Which route a loaded file takes to a downloadable one, and what that route
 * costs.
 *
 * Separate from export.ts because that file reaches for the DOM at module load
 * and can therefore never be exercised outside a browser, while everything
 * here — route selection, mesh preparation, merging — is pure enough to test
 * directly. export.ts keeps the controls, the download and the console.
 *
 * Every route returns the same outcome shape, warnings included. That is the
 * point: five of the six used to compute warnings and drop them on the floor,
 * so a user converting a lit, textured glTF to FBX was told nothing about what
 * did not survive.
 */

/**
 * What a writer handed back.
 *
 * The same shape the packages' writers return: `bytes` is the file, and a
 * text format -- OBJ, ASCII PLY and STL, glTF as JSON -- also has it as `text`,
 * which the downloader prefers.
 */
export interface ExportResult {
  success: boolean;
  error?: string;
  text?: string;
  bytes?: ArrayLike<number>;
  /** What the route did, for the console. */
  message?: string;
  /** Set by any route that writes a Draco-compressed payload. */
  draco_stats?: DracoStats | null;
  /** Set by an FBX route with the actual zlib-compressed array totals. */
  fbx_stats?: FbxStats | null;
}

/** What the FBX writer actually stored with zlib array encoding. */
export interface FbxStats {
  requested: boolean;
  compressed_arrays: number;
  compressed_raw_bytes: number;
  compressed_stored_bytes: number;
}

/** What the Draco encoder reported about the pass, summed over primitives. */
export interface DracoStats {
  speed: number;
  compressed_size: number;
  /** Resolved binary bytes before Draco rewrites the geometry resources. */
  source_bytes: number;
  /** Resolved binary bytes remaining after Draco rewrites the geometry resources. */
  output_bytes: number;
  /** Size of the complete downloaded export, when known to the UI. */
  output_size?: number;
  primitives: number;
  method?: string;
  prediction_scheme?: string;
}

/** What one glTF WASM compression call says the encoder actually selected. */
interface DracoPrimitiveReport {
  encoded_bytes: number;
  source_bytes: number;
  output_bytes: number;
  method: string;
  speed: number;
  prediction_scheme?: string | null;
}

/** What one export route produced, and what it cost to produce it. */
export interface ExportOutcome {
  result: ExportResult;
  warnings: string[];
  capabilities?: Partial<SceneCapabilities> & Record<string, boolean | number>;
}

/** The export controls, read once by the caller so this stays DOM-free. */
export interface ExportSettings {
  format: string;
  includeNormals: boolean;
  includeUvs: boolean;
  useDraco: boolean;
  /**
   * The source keeps Z up and the target is Y-up glTF space, so the geometry
   * is turned on the way: see `turnZUpToYUp`. Read only by the flat-mesh
   * route, the one formats that state no axes of their own take.
   */
  zUpToYUp?: boolean;
  /** Whether binary FBX arrays may use zlib compression. */
  fbxCompression?: boolean;
  /**
   * zlib level for compressed FBX arrays, 1-9. Mesh attribute data barely
   * compresses better past the low end (measured: level 6 costs roughly 3.4x
   * the time of level 2 for about 6% smaller output), so 2 -- not the
   * conventional 6 -- is what an unset value means to the writer.
   */
  fbxCompressionLevel?: number;
  /** Whether to flatten animation curves for Blender's legacy Python importer. */
  fbxLegacyCompatibility?: boolean;
  encodingSpeed: number;
  /**
   * Forces the Draco mesh connectivity coder, or leaves it to the encoder's
   * own default. `0` (or unset) is auto, `1` forces sequential, `2` forces
   * EdgeBreaker -- matching what `compressPrimitive` and `encode_draco` both
   * read, since both routes hit the same encoder underneath.
   */
  encodingMethod?: number;
  /** Quantization, shared by the glTF Draco pass and the `.drc` route. */
  positionBits?: number;
  normalBits?: number;
  texcoordBits?: number;
  colorBits?: number;
  genericBits?: number;
}

/** Route the loaded file to a writer and report what the route cost. */
export async function runExport(settings: ExportSettings): Promise<ExportOutcome> {
  const { format } = settings;
  const legacyFbx = format === 'fbx-legacy'
    || (format === 'fbx' && settings.fbxLegacyCompatibility === true);
  const isFbxTarget = format === 'fbx' || legacyFbx;
  // export.ts checks this before offering the controls; repeated here because
  // every route below reads the parse result and none of them can invent one.
  const loaded = state.currentMeshData;
  if (!loaded) throw new Error('No parsed file to export');

  if ((format === 'glb' || format === 'gltf')
    && state.currentFileType === 'fbx' && state.currentSceneDocument) {
    // JSON as much as GLB: both are the same document, and flattening an FBX
    // into a mesh list to reach one of them would throw away the hierarchy the
    // other keeps.
    return asGltfIfAsked(exportSceneDocumentToGlb(state.currentSceneDocument, settings), format);
  }
  if (loaded.document && (format === 'gltf' || format === 'glb')) {
    return exportGltfDocument(settings);
  }
  if (isFbxTarget && state.currentFileType === 'fbx' && state.currentSceneDocument) {
    const scene = buildFbxSceneFromDocument(state.currentSceneDocument, {
      provenance: state.currentFbxProvenance,
    });
    return {
      result: await exportToFbxScene(scene, legacyFbx, settings.fbxCompression, settings.fbxCompressionLevel),
      warnings: [...(scene.warnings || [])],
    };
  }
  if (isFbxTarget && loaded.scene) {
    const scene = prepareFbxSceneForExport(loaded.scene, settings, legacyFbx);
    return {
      result: await exportToFbxScene(scene, legacyFbx, settings.fbxCompression, settings.fbxCompressionLevel),
      warnings: [...(scene.warnings || [])],
    };
  }
  if (loaded.document && isFbxTarget) {
    const source = buildFbxSceneFromGltf(
      state.currentSourceData!,
      state.currentSourceResources,
      modules.gltf.module,
      { legacyCompatibility: legacyFbx },
    );
    const scene = prepareFbxSceneForExport(source, settings, legacyFbx);
    return {
      result: await exportToFbxScene(scene, legacyFbx, settings.fbxCompression, settings.fbxCompressionLevel),
      warnings: [...(scene.warnings || [])],
    };
  }
  return exportFlattenedMeshes(settings, loaded);
}

/** What the Draco pass reads out of the export controls. */
export type DracoPassSettings = Pick<
  ExportSettings,
  | 'useDraco' | 'encodingSpeed' | 'encodingMethod'
  | 'positionBits' | 'normalBits' | 'texcoordBits' | 'colorBits' | 'genericBits'
>;

/**
 * Quantization defaults, matching the sliders the panel ships with, which in
 * turn match Blender's glTF exporter: 14/10/12/10/12.
 *
 * A caller that omits them still gets a quantized payload, because the
 * alternative is not "slightly larger" — an unquantized attribute never reaches
 * Draco's integer coder, so no prediction scheme runs on it and the encoding
 * speed makes no difference to it whatsoever.
 */
const DRACO_DEFAULT_BITS = {
  position: 14, normal: 10, texcoord: 12, color: 10, generic: 12,
} as const;

function dracoQuantization(settings: DracoPassSettings) {
  return {
    position: settings.positionBits ?? DRACO_DEFAULT_BITS.position,
    normal: settings.normalBits ?? DRACO_DEFAULT_BITS.normal,
    texcoord: settings.texcoordBits ?? DRACO_DEFAULT_BITS.texcoord,
    color: settings.colorBits ?? DRACO_DEFAULT_BITS.color,
    generic: settings.genericBits ?? DRACO_DEFAULT_BITS.generic,
  };
}

/**
 * One `compressPrimitive` call, with both speeds carrying the slider.
 *
 * Draco resolves its two speeds as `max(encoding, decoding)`, so a decoding
 * speed pinned at a constant silently raises every slider position below it and
 * leaves that whole part of the control with no effect.
 */
function compressOnePrimitive(
  asset: { compressPrimitive: (...args: number[]) => DracoPrimitiveReport },
  mesh: number,
  primitive: number,
  encodingSpeed: number,
  quantization: ReturnType<typeof dracoQuantization>,
  encodingMethod?: number,
): DracoPrimitiveReport {
  return asset.compressPrimitive(
    mesh,
    primitive,
    encodingSpeed,
    encodingSpeed,
    quantization.position,
    quantization.normal,
    quantization.texcoord,
    quantization.color,
    quantization.generic,
    encodingMethod ?? 0,
  );
}

function aggregateDracoStats(
  reports: DracoPrimitiveReport[],
  requestedSpeed: number,
): DracoStats {
  const unique = (values: Array<string | null | undefined>) => [...new Set(
    values.filter((value): value is string => Boolean(value)),
  )];
  const methods = unique(reports.map((report) => report.method));
  const predictions = unique(reports.map((report) => report.prediction_scheme));
  return {
    speed: reports[0]?.speed ?? requestedSpeed,
    compressed_size: reports.reduce((total, report) => total + report.encoded_bytes, 0),
    source_bytes: reports.reduce((total, report) => total + report.source_bytes, 0),
    output_bytes: reports.reduce((total, report) => total + report.output_bytes, 0),
    primitives: reports.length,
    ...(methods.length > 0 ? { method: methods.join(', ') } : {}),
    ...(predictions.length > 0 ? { prediction_scheme: predictions.join('; ') } : {}),
  };
}

/**
 * GLB from the portable document — the route every non-glTF source takes.
 *
 * Draco is applied as a second pass over the GLB this route just produced,
 * rather than as something the document itself can express. That is the whole
 * of it: the encoder works on a glTF document, the document lowers to one, and
 * `SceneDocument` needs no idea that compression exists. Before this the
 * checkbox was simply read and dropped here, so an FBX exported as a
 * "compressed" GLB came out uncompressed and said nothing about it.
 */
export function exportSceneDocumentToGlb(
  document: SceneDocument,
  settings?: DracoPassSettings,
): ExportOutcome {
  if (!modules.gltf.loaded) throw new Error('glTF module not loaded');
  const output = serializeSceneDocumentToGlb(document, modules.gltf.module);
  const warnings = [...(output.warnings || [])];
  const compressed = settings?.useDraco
    ? compressGlb(output.binary, settings, warnings)
    : null;
  return {
    result: {
      success: true,
      bytes: compressed?.binary ?? output.binary,
      draco_stats: compressed?.stats ?? null,
      message: compressed
        ? 'SceneDocument compressed with Draco and exported as GLB'
        : 'SceneDocument exported as GLB',
    },
    warnings,
    capabilities: output.capabilities,
  };
}

/**
 * Compress a GLB this application produced, or explain why it could not.
 *
 * A refusal here is our own doing, not a property of the user's file: the only
 * extensions this GLB can carry are the ones the document writer put in it. So
 * the export still succeeds and hands over the uncompressed bytes with the
 * reason attached, rather than failing and leaving the user with nothing.
 */
function compressGlb(glb: Uint8Array, settings: DracoPassSettings, warnings: string[]) {
  const asset = modules.gltf.module.GltfAsset.withResources(glb, Object.create(null), '2.1');
  const { encodingSpeed, encodingMethod } = settings;
  const quantization = dracoQuantization(settings);
  try {
    if (typeof asset.compressPrimitive !== 'function') {
      warnings.push('Draco encoding is not included in this WASM build; the GLB was written uncompressed');
      return null;
    }
    const reports: DracoPrimitiveReport[] = [];
    for (let mesh = 0; mesh < asset.meshCount(); mesh += 1) {
      const primitiveCount = asset.primitiveCount(mesh);
      for (let primitive = 0; primitive < primitiveCount; primitive += 1) {
        reports.push(compressOnePrimitive(asset, mesh, primitive, encodingSpeed, quantization, encodingMethod));
      }
    }
    return {
      binary: asset.glb(2),
      stats: aggregateDracoStats(reports, encodingSpeed),
    };
  } catch (error) {
    warnings.push(
      `Draco compression was refused, so the GLB was written uncompressed: ${error instanceof Error ? error.message : String(error)}`,
    );
    return null;
  } finally {
    asset.free();
  }
}

/**
 * glTF and GLB out of a glTF source, straight from the original bytes.
 *
 * This route deliberately does **not** go through SceneDocument, and the
 * asymmetry with every other route here is the whole reason it exists. The
 * asset is mutated in place and re-serialized, so everything the portable
 * document cannot model survives: asset.copyright and extras at every level,
 * multiple scenes, cameras, KHR_lights_punctual, KHR_materials_variants and
 * any other unmodeled extension, sparse encoding, interleaved buffer views,
 * external image URIs, the original buffer layout and authored accessor
 * bounds. Draco is the sharpest case — `compressPrimitive` rewrites the
 * document in place, while SceneDocument has no way to even say a primitive is
 * compressed, so routing this through it would silently decompress the asset
 * and drop everything above with it.
 *
 * It reports a warning when a GLB merges several buffers past an extension
 * the library cannot vouch for, or drops a chunk of the source GLB that the
 * output cannot hold; see `mergedGlb`.
 */
export function exportGltfDocument(settings: ExportSettings): ExportOutcome {
  const { format, useDraco, encodingSpeed, encodingMethod } = settings;
  if (!modules.gltf.loaded) throw new Error('glTF module not loaded');

  const asset = modules.gltf.module.GltfAsset.withResources(
    state.currentSourceData,
    state.currentSourceResources,
    '2.1',
  );
  try {
    const reports: DracoPrimitiveReport[] = [];
    if (useDraco) {
      if (typeof asset.compressPrimitive !== 'function') {
        throw new Error('Draco encoding is not included in this WASM build');
      }
      const quantization = dracoQuantization(settings);
      for (let mesh = 0; mesh < asset.meshCount(); mesh += 1) {
        const primitiveCount = asset.primitiveCount(mesh);
        for (let primitive = 0; primitive < primitiveCount; primitive += 1) {
          // The encoder reports the payload it wrote; summing it is the only
          // compression figure this path can honestly produce.
          reports.push(compressOnePrimitive(asset, mesh, primitive, encodingSpeed, quantization, encodingMethod));
        }
      }
    }
    const dracoStats = useDraco
      ? aggregateDracoStats(reports, encodingSpeed)
      : null;

    if (format === 'glb') {
      const warnings: string[] = [];
      return {
        result: {
          success: true,
          bytes: mergedGlb(asset, warnings, false),
          draco_stats: dracoStats,
          message: useDraco
            ? 'Document compressed with Draco and exported as GLB'
            : 'Document packaged and exported as GLB',
        },
        warnings,
      };
    }
    if (format === 'gltf' && state.currentFileType === 'gltf' && !useDraco) {
      // The source document itself, byte for byte past minification. Nothing
      // this route could rebuild would be closer to what was opened.
      return {
        result: {
          success: true,
          text: new TextDecoder().decode(asset.minifiedJson()),
          bytes: asset.minifiedJson(),
          message: 'Document exported as minified JSON glTF',
        },
        warnings: [],
      };
    }
    if (format === 'gltf') {
      // A GLB source, or a compressed one: the buffer is a chunk rather than a
      // file beside the JSON, so it is embedded rather than refused.
      const warnings: string[] = [];
      return {
        result: {
          success: true,
          ...gltfText(glbToEmbeddedGltf(mergedGlb(asset, warnings, true))),
          draco_stats: dracoStats,
          message: 'Exported as JSON glTF with its binary embedded',
        },
        warnings,
      };
    }
    throw new Error(`Document export to ${format.toUpperCase()} is not supported`);
  } finally {
    asset.free();
  }
}

/**
 * The asset as a GLB v2, its buffers merged into the one BIN chunk.
 *
 * The library refuses that merge when the document carries an extension it
 * does not know, since one could address a buffer by raw index; none in the
 * Khronos registry besides meshopt does, which the library rebases itself. A
 * converter that refused every vendor extension would refuse files every
 * other tool converts, so this one merges and says which extensions it took
 * on trust. An extension on a buffer object still refuses: the merge would
 * certainly drop it.
 *
 * Chunks an extension added to a source GLB are written back after the BIN
 * chunk, with a warning naming any that land at another index. Those GLB v2
 * cannot hold are dropped with a warning, and with `forGltf` all of them,
 * since the GLB is only a step on the way to JSON.
 */
function mergedGlb(asset: GltfAsset, warnings: string[], forGltf: boolean): Uint8Array {
  const dropped = asset.dropGlbExtraChunks(forGltf);
  if (dropped.length > 0) {
    warnings.push(
      `Dropped GLB chunk${dropped.length === 1 ? '' : 's'} ${Array.from(dropped).join(', ')}: ` +
        (forGltf
          ? 'a .gltf file has nowhere to put chunks an extension added to the GLB'
          : 'GLB v2 cannot hold a second BIN or JSON chunk, a version 3 chunk encoding, or a chunk whose length is not a multiple of four'),
    );
  }
  const exported = asset.glbExport(2, true);
  try {
    const unverified = exported.unverifiedExtensions();
    if (unverified.length > 0) {
      warnings.push(
        `Merged the buffers into one GLB without verifying ${unverified.join(', ')}: ` +
          'an extension this converter does not know could refer to a buffer by index',
      );
    }
    const moved = exported.movedGlbChunks();
    if (moved.length > 0) {
      const pairs = [];
      for (let i = 0; i + 1 < moved.length; i += 2) pairs.push(`${moved[i]} to ${moved[i + 1]}`);
      warnings.push(
        `Moved GLB chunk${pairs.length === 1 ? '' : 's'} ${pairs.join(', ')}: GLB v2 writes chunks ` +
          'an extension added right after the BIN chunk, so one addressed by index now points elsewhere',
      );
    }
    return exported.bytes();
  } finally {
    exported.free();
  }
}

/**
 * The last resort: triangles only, no scene.
 *
 * OBJ and PLY have nowhere to put a hierarchy, so for those sources this is
 * simply the format. Coming from a glTF document or an FBX scene it is a real
 * loss, and the warning says so rather than leaving the user to notice.
 */
async function exportFlattenedMeshes(settings: ExportSettings, loaded: LoadedFile): Promise<ExportOutcome> {
  const { format } = settings;
  const warnings: string[] = [];
  // Placed rather than raw: the target has no hierarchy to put node transforms
  // into, so they are baked into the coordinates here. Without that a scene's
  // objects all come out stacked on the origin, inside one another.
  //
  // The portable document is the source of that placement wherever one was
  // built, which is every scene-bearing format. The glTF-specific flattener
  // remains for the one case that has no document: a glTF whose document could
  // not be built still previews and still exports, and it says so when it is
  // opened.
  const sourceMeshes = state.currentSceneDocument
    ? flattenSceneDocument(state.currentSceneDocument)
    : loaded.document
      ? buildFlatSceneMeshesFromGltf(
        state.currentSourceData!,
        state.currentSourceResources,
        modules.gltf.module,
      )
      : loaded.meshes || [];
  if (loaded.document || loaded.scene) {
    warnings.push(
      `Exporting to ${format.toUpperCase()} flattens the scene: materials, textures, skins, `
      + 'animation and the node hierarchy are not written',
    );
  }
  const prepared = prepareMeshesForExport(sourceMeshes, settings);
  // glTF is Y-up by definition, and this route's FBX declares glTF's space.
  // The formats with no axes of their own keep the file's coordinates as
  // they were, which is the only convention such a file had.
  const meshes = settings.zUpToYUp && Y_UP_TARGETS.has(format)
    ? prepared.map(turnZUpToYUp)
    : prepared;
  if (meshes.length === 0) {
    throw new Error('The document contains no triangle geometry to export');
  }
  // Every single-mesh target says the same thing about the same merge.
  if (['ply', 'stl', 'drc'].includes(format) && meshes.length > 1) {
    warnings.push(
      `${format.toUpperCase()} holds one mesh: ${meshes.length} meshes were merged into one`,
    );
  }
  // Uninterpreted attributes exist because a .drc or a PLY brought them. A
  // .drc takes all of them back, and a PLY the ones with a name to put in its
  // header. Every other target drops them, and that is worth one line rather
  // than a silent difference in the file that comes out. Named where the
  // source named them, and capped: a splat carries fifty-six, and a line
  // listing all of them is a line nobody reads.
  const opaque = meshes.flatMap((mesh) => mesh.extras)
    .filter((extra) => format !== 'ply' || !extra.name);
  if (format !== 'drc' && opaque.length > 0) {
    const shown = 8;
    const named = opaque.slice(0, shown)
      .map((extra) => extra.name || `${extra.type} (id ${extra.uniqueId})`)
      .join(', ');
    const rest = opaque.length > shown ? `, and ${opaque.length - shown} more` : '';
    warnings.push(
      `${format.toUpperCase()} has nowhere for ${opaque.length} attribute(s) the source carried `
      + `without interpreting: ${named}${rest}`,
    );
  }
  if (format === 'stl' && (settings.includeNormals || settings.includeUvs)) {
    warnings.push(
      'STL holds triangle positions only: normals are recomputed per facet from the winding, '
      + 'and texture coordinates are not written',
    );
  }

  switch (format) {
    case 'obj':
      return { result: await exportToObj(meshes, settings), warnings };
    case 'ply':
      return { result: await exportToPly(meshes, settings), warnings };
    case 'stl':
      return { result: await exportToStl(meshes), warnings };
    case 'drc':
      return { result: await exportToDrc(meshes, settings, warnings), warnings };
    case 'gltf':
    case 'glb': {
      // The document route reports its own warnings, and the flattening ones
      // above do not apply: a GLB keeps the hierarchy, the materials and the
      // attributes a mesh list carries.
      const gltf = exportMeshesAsGltf(meshes, settings, {
        materials: loaded.materials,
        resources: state.currentSourceResources,
      });
      return { ...gltf, warnings: gltf.warnings };
    }
    case 'fbx':
    case 'fbx-legacy':
      return { result: await exportToFbx(meshes, settings.fbxCompression, settings.fbxCompressionLevel), warnings };
    default:
      return { result: { success: false, error: `Unknown export format ${format}` }, warnings };
  }
}

/**
 * One mesh in the shape the flat writers accept: the reader's arrays copied
 * into real ones, with excluded channels nulled out. Inferred from the function
 * that produces it so the two cannot disagree.
 */
export type PreparedMesh = ReturnType<typeof prepareMeshesForExport>[number];

/** Flatten source meshes into the shape the OBJ/PLY/FBX writers accept. */
export function prepareMeshesForExport(
  meshes: LoadedMesh[],
  settings: Pick<ExportSettings, 'includeNormals' | 'includeUvs'>,
) {
  const layerSets = (sets: LoadedLayerSet[] | undefined) => (sets || []).map((set) => ({
    name: set.name,
    mapping: set.mapping,
    reference: set.reference,
    values: set.values || [],
    indices: set.indices || [],
  }));
  return meshes.map((mesh, idx) => ({
    name: mesh.name || `mesh_${idx}`,
    // The `usemtl` name, which only the glTF route uses: it is the one target
    // that can hold what an OBJ's material library says.
    material: mesh.material,
    // Reader arrays are already owned typed arrays, so pass them through.
    positions: mesh.positions || [],
    indices: mesh.indices || [],
    normals: settings.includeNormals ? mesh.normals || [] : null,
    uvs: settings.includeUvs ? mesh.uvs || [] : null,
    // No checkbox governs colours: PLY and Draco are the only targets that can
    // hold them, and a file carrying them has nowhere else for them to go.
    //
    // Passed through in whatever the reader produced, which is always the
    // 0..255 byte domain — `colorBytes` and `rgbaBytes` scale float and
    // normalized accessors before a mesh ever reaches here. The writers refuse
    // a float array outright rather than cast one, so a source that skipped
    // that scaling fails loudly instead of exporting an almost black mesh.
    colors: mesh.colors || null,
    // Carried, not read. Only the writer that produced them can put them back,
    // and it does so by the description rather than by any meaning.
    extras: (mesh.extras || []).map((extra) => ({
      ...extra,
      values: extra.values,
    })),
    // Carried for the FBX writer, which rebuilds its polygon list from them.
    controlPoints: mesh.controlPoints || null,
    polygonVertexIndices: mesh.polygonVertexIndices || null,
    uvSets: layerSets(mesh.uvSets),
    normalSets: layerSets(mesh.normalSets),
    colorSets: layerSets(mesh.colorSets),
  }));
}

/** The targets that are written in Y-up glTF space. */
export const Y_UP_TARGETS: ReadonlySet<string> = new Set(['glb', 'gltf', 'fbx', 'fbx-legacy']);

/**
 * A Z-up mesh turned into Y-up space: `(x, y, z)` becomes `(x, z, -y)`, the
 * quarter turn about X that the viewer shows a Z-up file through.
 *
 * Exact -- a swap and a sign, no arithmetic -- and done into new arrays,
 * because a prepared mesh shares the reader's: turning them in place would
 * turn the open file, and a second export would turn it again. Directions
 * turn the same way as points, and FBX's control points and normal sets with
 * them, since its writer rebuilds polygons from those.
 */
export function turnZUpToYUp(mesh: PreparedMesh): PreparedMesh {
  // Into an array of the same kind: a writer may insist on the typed array
  // the reader produced.
  const turn = (values: ArrayLike<number>): ArrayLike<number> => {
    const out: { [index: number]: number; length: number } = ArrayBuffer.isView(values)
      ? new (values.constructor as new (length: number) => Float64Array)(values.length)
      : new Array<number>(values.length);
    for (let i = 0; i < values.length; i++) out[i] = values[i];
    for (let i = 0; i + 2 < values.length; i += 3) {
      out[i + 1] = values[i + 2];
      // Subtracted rather than negated, so a zero stays +0 in the file.
      out[i + 2] = 0 - values[i + 1];
    }
    return out;
  };
  return {
    ...mesh,
    positions: turn(mesh.positions),
    normals: mesh.normals && turn(mesh.normals),
    controlPoints: mesh.controlPoints && turn(mesh.controlPoints),
    normalSets: mesh.normalSets.map((set) => ({ ...set, values: turn(set.values) })),
  };
}

export function prepareFbxSceneForExport(
  scene: FbxSceneData,
  settings: Pick<ExportSettings, 'includeNormals' | 'includeUvs'>,
  legacyCompatibility = false,
) {
  const prepareNode = (node: any) => ({
    ...node,
    meshes: (node.meshes || []).map((sourceMesh: any) => {
      const [mesh] = prepareMeshesForExport([sourceMesh], settings);
      return {
        ...mesh,
      // Keep FBX per-polygon assignments: `fbx-wasm` maps these to
      // LayerElementMaterial when serializing the scene again.
        materialIndices: Array.isArray(sourceMesh.materialIndices)
        ? sourceMesh.materialIndices
        : [],
        skin: sourceMesh.skin || null,
        morphTargets: sourceMesh.morphTargets || [],
      };
    }),
    children: (node.children || []).map(prepareNode),
  });
  // Named field by field rather than spread: this function exists to strip the
  // viewer-only state a scene carries, and `...scene` would put all of it back.
  // Which is also why `warnings` has to be listed — it was being dropped here,
  // silently, on the two routes that compute it.
  return {
    ...(scene.globalSettings ? { globalSettings: scene.globalSettings } : {}),
    rootNodes: (scene.rootNodes || []).map(prepareNode),
    materials: (scene.materials || []).map(prepareFbxMaterialForExport),
    textures: scene.textures || [],
    animations: (scene.animations || []).map((animation: any) => prepareFbxAnimationForExport(
      animation, legacyCompatibility,
    )),
    warnings: [...(scene.warnings || [])],
  };
}

/** Strip state.viewer-only fields and keep what fbx-wasm's MaterialInput accepts. */
export function prepareFbxMaterialForExport(material: any) {
  if (!material) return material;
  return {
    name: material.name,
    shadingModel: material.shadingModel,
    diffuse: material.diffuse,
    specular: material.specular,
    emissive: material.emissive,
    ambient: material.ambient,
    diffuseFactor: material.diffuseFactor,
    specularFactor: material.specularFactor,
    shininess: material.shininess,
    emissiveFactor: material.emissiveFactor,
    reflectionFactor: material.reflectionFactor,
    transparencyFactor: material.transparencyFactor,
    opacity: material.opacity,
    bumpFactor: material.bumpFactor,
    textures: material.textures || [],
  };
}

/** Pass animation clips through; fbx-wasm's AnimationInput mirrors the reader. */
export function prepareFbxAnimationForExport(animation: any, legacyCompatibility = false) {
  if (!animation) return animation;
  return {
    name: animation.name,
    duration: animation.duration,
    channels: (animation.channels || []).map((channel: any) => ({
      nodeName: channel.nodeName,
      nodeId: channel.nodeId,
      path: channel.path,
      ...(channel.morphTargetIndex === undefined ? {} : { morphTargetIndex: channel.morphTargetIndex }),
      sampler: legacyCompatibility ? {
        ...channel.sampler,
        // Legacy's importer has fragile support for cubic tangents.
        // Preserve key values but write robust linear curves.
        interpolation: 'linear',
        inTangents: null,
        outTangents: null,
      } : channel.sampler,
    })),
  };
}

export async function exportToObj(
  meshes: PreparedMesh[],
  settings: Pick<ExportSettings, 'includeNormals' | 'includeUvs'>,
) {
  if (!modules.obj.loaded) {
    return { success: false, error: 'OBJ module not loaded' };
  }
  const options = {
    include_normals: settings.includeNormals,
    include_uvs: settings.includeUvs,
    precision: 6,
  };
  return modules.obj.module.write_obj(meshes.length === 1 ? meshes[0] : meshes, options);
}

export async function exportToPly(
  meshes: PreparedMesh[],
  settings: Pick<ExportSettings, 'includeNormals' | 'includeUvs'>,
) {
  if (!modules.ply.loaded) {
    return { success: false, error: 'PLY module not loaded' };
  }
  // PLY only supports single mesh, merge if multiple
  const merged = mergeMeshes(meshes);
  // A splat goes out binary, as every splat tool writes it. Sixty floats a
  // point in text is several times the size, and for a scene of a few million
  // points a string past what a browser will hold.
  const splat = isSplatPly((merged.extras || []).map((extra) => extra.name || ''));
  const options = {
    include_normals: settings.includeNormals,
    include_uvs: settings.includeUvs,
    include_colors: true,
    precision: 6,
    format: splat ? 'binary_little_endian' : 'ascii',
  };
  return modules.ply.module.write_ply(merged, options);
}

/**
 * STL, always the binary container.
 *
 * The writer can emit ASCII and the module exposes it, but nothing in the panel
 * asks for it: ASCII STL is five times the size for the same triangles, and the
 * cases that want readable output are not the ones that go through a converter.
 */
export async function exportToStl(meshes: PreparedMesh[]) {
  if (!modules.stl.loaded) {
    return { success: false, error: 'STL module not loaded' };
  }
  const merged = mergeMeshes(meshes);
  return modules.stl.module.write_stl(
    {
      positions: new Float32Array(merged.positions),
      indices: new Uint32Array(merged.indices),
    },
    { format: 'binary', name: merged.name },
  );
}

/**
 * A standalone Draco payload — the `.drc` container, not glTF's extension.
 *
 * The quantization controls are the same ones the glTF route uses, because they
 * mean the same thing to the same encoder: this route just addresses the
 * attributes directly instead of through a primitive.
 */
export async function exportToDrc(
  meshes: PreparedMesh[],
  settings: ExportSettings,
  warnings: string[] = [],
) {
  if (!modules.drc.loaded) {
    return { success: false, error: 'DRC module not loaded' };
  }
  const merged = mergeMeshes(meshes);
  const names = (merged.extras || []).map((extra) => extra.name || '');
  if (isSplatPly(names)) {
    warnings.push(
      `A Gaussian splat is written with its own measured budget -- positions at `
      + `${SPLAT_BUDGET.positions} bits, harmonics at ${SPLAT_BUDGET.harmonics}, everything `
      + `else at ${SPLAT_BUDGET.other} -- and the quantization sliders do not apply to it`,
    );
    return modules.drc.module.encode_draco(splatForDrc(merged), {
      encoding_speed: settings.encodingSpeed,
      // Sequential, as measured. The kd-tree coder imposes one bit depth on
      // every dimension, which is exactly what a per-attribute budget is not.
      encoding_method: 1,
      point_cloud: true,
      prediction_search: true,
      spatial_point_order: true,
      position_bits: SPLAT_BUDGET.positions,
      // A splat's normals are zeros every writer emits and no reader reads.
      include_normals: false,
      include_uvs: false,
      include_colors: false,
    });
  }
  if (!merged.indices.length) {
    // A cloud. The mesh coder writes faces, and a faceless mesh writes none
    // of the points with them: the file would come out a header with no
    // geometry in it. The point-cloud coder is what a scan actually is.
    //
    // Sequential, as measured: with the order search it is smaller than the
    // kd-tree coder on every capture tried -- 8% on an airborne-style urban
    // scan, far more where the attributes are rich -- and decodes faster
    // everywhere, for roughly twice the encode time. The search keeps the
    // points in the order they came in whenever that already prices better,
    // so a scan-line capture is not reordered against its will; when it does
    // reorder, the warning below says so.
    warnings.push(
      'A point cloud is written through the point-cloud coder. The order search '
      + 'may reorder the points to shrink the file: nothing outside it indexes '
      + 'them by number, but a round trip no longer returns them in the order '
      + 'they arrived',
    );
    return modules.drc.module.encode_draco(merged, {
      encoding_speed: settings.encodingSpeed,
      // Sequential unless the user picked the other coder by hand; the wasm
      // passes a method of 2 to the point-cloud coder, where the only other
      // coder is the kd-tree one.
      encoding_method: settings.encodingMethod === 2 ? 2 : 1,
      point_cloud: true,
      point_order_search: true,
      position_bits: settings.positionBits,
      normal_bits: settings.normalBits,
      texcoord_bits: settings.texcoordBits,
      color_bits: settings.colorBits,
      include_normals: settings.includeNormals,
      include_uvs: settings.includeUvs,
      include_colors: true,
    });
  }
  return modules.drc.module.encode_draco(merged, {
    encoding_speed: settings.encodingSpeed,
    encoding_method: settings.encodingMethod,
    position_bits: settings.positionBits,
    normal_bits: settings.normalBits,
    texcoord_bits: settings.texcoordBits,
    color_bits: settings.colorBits,
    include_normals: settings.includeNormals,
    include_uvs: settings.includeUvs,
    include_colors: true,
  });
}

/**
 * A splat mesh as the `.drc` writer should take it: no connectivity, and every
 * property carrying the bits the splat budget gives its name.
 *
 * The points go through Draco's point-cloud coder with its spatial order,
 * which reorders them. Nothing outside the file addresses a splat by point
 * number, so that costs nothing here -- it is why the option is on for a splat
 * and off by default everywhere else.
 */
function splatForDrc(mesh: ReturnType<typeof mergeMeshes>) {
  return {
    ...mesh,
    indices: [],
    extras: (mesh.extras || []).map((extra) => ({
      ...extra,
      quantizationBits: extra.name ? splatBitsFor(extra.name) : undefined,
    })),
  };
}

/**
 * glTF out of a mesh list, through the portable document.
 *
 * A flat source has no document to re-serialize, which is why this used to
 * refuse outright: OBJ, PLY, STL and `.drc` could reach every target except the
 * one most people convert to. Building the SceneDocument first puts them on the
 * same writer FBX already uses, Draco pass included.
 *
 * JSON glTF stays out of reach, for the reason it is out of reach for a
 * compressed document too: it needs a companion `.bin` beside it, and the panel
 * downloads one file. GLB is that file.
 */
export function exportMeshesAsGltf(
  meshes: LoadedMesh[],
  settings: ExportSettings,
  options: MeshDocumentOptions = {},
): ExportOutcome {
  const document = buildSceneDocumentFromMeshes(meshes, options);
  if (document.meshes.length === 0) {
    return {
      result: { success: false, error: 'The file contains no triangle geometry to export' },
      warnings: [],
    };
  }
  // The document's own warnings are already in the outcome: serializing it
  // reports them before anything it finds itself.
  return asGltfIfAsked(exportSceneDocumentToGlb(document, settings), settings.format);
}

/**
 * The same export as JSON, when JSON is what was asked for.
 *
 * Every route that can produce glTF produces a GLB first, because that is what
 * the writer emits and what the Draco pass operates on. Turning it into JSON is
 * a container change and belongs in one place rather than in each route.
 */
/** A JSON glTF as an export result carries it: the text, and its bytes. */
function gltfText(text: string): Pick<ExportResult, 'text' | 'bytes'> {
  return { text, bytes: new TextEncoder().encode(text) };
}

function asGltfIfAsked(outcome: ExportOutcome, format: string): ExportOutcome {
  if (format !== 'gltf' || !outcome.result.success || !outcome.result.bytes) return outcome;
  return {
    ...outcome,
    result: {
      ...outcome.result,
      ...gltfText(glbToEmbeddedGltf(new Uint8Array(outcome.result.bytes as ArrayLike<number>))),
      message: 'Exported as JSON glTF with its binary embedded',
    },
  };
}

/**
 * FBX from a bare mesh list.
 *
 * The flat entry point writes each mesh as its own root and has no hierarchy to
 * place them with, so the geometry goes out in glTF's own coordinates. That is
 * only correct if the file says so, which is what the declaration is for: it
 * used to fall back to the writer's defaults, and those described a space this
 * path never wrote.
 */
export async function exportToFbx(
  meshes: PreparedMesh[],
  compression = false,
  compressionLevel?: number,
) {
  if (!modules.fbx.loaded) {
    return { success: false, error: 'FBX module not loaded' };
  }
  return modules.fbx.module.write_fbx(meshes, {
    version: 7500,
    globalSettings: FBX_METERS_Y_UP,
    compression,
    compressionLevel,
  });
}

export async function exportToFbxScene(
  scene: FbxSceneData,
  legacyCompatibility = false,
  compression = false,
  compressionLevel?: number,
) {
  if (!modules.fbx.loaded) {
    return { success: false, error: 'FBX module not loaded' };
  }
  return modules.fbx.module.write_fbx_scene(scene, {
    version: 7500,
    legacyCompatibility,
    compression,
    compressionLevel,
  });
}

/** Merge multiple meshes into one. */
export function mergeMeshes(meshes: PreparedMesh[]) {
  if (meshes.length === 1) return meshes[0];

  const merged = {
    name: 'merged',
    positions: [] as number[],
    indices: [] as number[],
    normals: [] as number[],
    uvs: [] as number[],
    colors: [] as number[],
    extras: [] as OpaqueAttribute[],
  };

  let vertexOffset = 0;
  // Uninterpreted attributes merge by their own description rather than by
  // position: two meshes carrying the same id and layout are one attribute of
  // the merged mesh, and two that differ stay separate. Zero is the only
  // filler available for something nobody here understands.
  const extraValues = new Map<string, number[]>();
  const describeExtra = (extra: OpaqueAttribute) =>
    [extra.type, extra.components, extra.dataType, extra.uniqueId, extra.normalized].join('/');

  // Appended one element at a time on purpose. `push(...values)` passes the
  // whole array as arguments and blows the call stack somewhere past a
  // hundred thousand of them, which a mesh reaches at roughly 40k vertices.
  const append = (into: number[], values: ArrayLike<number>) => {
    for (let index = 0; index < values.length; index += 1) into.push(values[index]);
  };
  /**
   * Append a per-vertex channel, filling in for meshes that lack it.
   *
   * A channel is addressed by vertex index, so one mesh without normals and a
   * later one with them do not concatenate: every value after the gap would
   * belong to the wrong vertex. The filler is what the format means by absent —
   * a zero normal, an origin UV, opaque white.
   */
  const appendChannel = (
    into: number[],
    values: ArrayLike<number> | null | undefined,
    stride: number,
    filler: number[],
  ) => {
    if (!values) return;
    while (into.length < vertexOffset * stride) append(into, filler);
    append(into, values);
  };

  for (const mesh of meshes) {
    const vertices = mesh.positions.length / 3;
    append(merged.positions, mesh.positions);
    if (mesh.indices) {
      for (let index = 0; index < mesh.indices.length; index += 1) {
        merged.indices.push(mesh.indices[index] + vertexOffset);
      }
    }
    appendChannel(merged.normals, mesh.normals, 3, [0, 0, 0]);
    appendChannel(merged.uvs, mesh.uvs, 2, [0, 0]);
    // Opaque white as bytes, which is the domain every reader hands colours
    // over in. A 0..1 source would make this filler 255 times too bright, so
    // the scaling belongs upstream of the merge rather than here.
    appendChannel(merged.colors, mesh.colors, 4, [255, 255, 255, 255]);
    for (const extra of mesh.extras || []) {
      const key = describeExtra(extra);
      let values = extraValues.get(key);
      if (!values) {
        values = [];
        extraValues.set(key, values);
        merged.extras.push({ ...extra, values });
      }
      appendChannel(values, extra.values, extra.components, Array(extra.components).fill(0));
    }
    vertexOffset += vertices;
  }

  // A channel no mesh supplied stays empty; one some meshes supplied is filled
  // out to the end so its length still matches the vertex count.
  for (const [channel, stride, filler] of [
    [merged.normals, 3, [0, 0, 0]],
    [merged.uvs, 2, [0, 0]],
    [merged.colors, 4, [255, 255, 255, 255]],
  ] as [number[], number, number[]][]) {
    if (channel.length === 0) continue;
    while (channel.length < vertexOffset * stride) append(channel, filler);
  }
  for (const extra of merged.extras) {
    const values = extra.values as number[];
    while (values.length < vertexOffset * extra.components) {
      append(values, Array(extra.components).fill(0));
    }
  }

  return merged;
}
