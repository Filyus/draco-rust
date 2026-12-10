/**
 * Hand-written surface of the wasm-pack modules.
 *
 * wasm-pack generates its own .d.ts next to each module, but `www/pkg` is
 * build output and is not tracked, so a clone that has not built the WASM yet
 * would fail to typecheck against it. These declarations therefore cover only
 * what the front-end actually calls, and are widened as more of it converts.
 */

/** Any of the component encodings an accessor can materialize into. */
export type NumericArray =
  | Float32Array | Int8Array | Int16Array | Uint8Array | Uint16Array | Uint32Array;

/** One accessor materialized into tightly packed little-endian bytes. */
export interface PackedAccessor {
  free(): void;
  bytes(): Uint8Array;
  componentType(): number;
  components(): number;
  count(): number;
  normalized(): boolean;
}

/** One primitive read back with Draco compression already resolved. */
export interface PackedGeometry {
  free(): void;
  mode(): number;
  attributeCount(): number;
  attributeSemantic(index: number): string;
  attributeBytes(index: number): Uint8Array;
  attributeComponentType(index: number): number;
  attributeComponents(index: number): number;
  attributeElementCount(index: number): number;
  attributeNormalized(index: number): boolean;
  /** Source accessor of this attribute, or -1 when the reader cannot name one. */
  attributeSourceAccessor(index: number): number;
  hasIndices(): boolean;
  indexBytes(): Uint8Array;
  indexComponentType(): number;
  indexCount(): number;
  /** Source accessor of the index stream, or -1. */
  indexSourceAccessor(): number;
}

export interface GlbExport {
  free(): void;
  bytes(): Uint8Array;
  /** Extensions merged without knowing whether they address a buffer. */
  unverifiedExtensions(): string[];
  /** Extra chunks of the source GLB written at another index: `[from, to, ...]`. */
  movedGlbChunks(): Uint32Array;
}

export interface GltfAsset {
  free(): void;
  validate(validationProfile: string): void;
  /** Serializes the document as a GLB container of the given version. */
  glb(version: number): Uint8Array;
  /**
   * Like `glb`, and with `allowUnverifiedExtensions` merges several buffers
   * into one BIN chunk past extensions the build does not know, naming them
   * in the result instead of refusing.
   */
  glbExport(version: number, allowUnverifiedExtensions: boolean): GlbExport;
  /**
   * Drops chunks of the source GLB that hold no buffer (all of them, or only
   * those GLB v2 cannot hold) and returns their chunk indices.
   */
  dropGlbExtraChunks(all: boolean): Uint32Array;
  json(): Uint8Array;
  minifiedJson(): Uint8Array;
  meshCount(): number;
  primitiveCount(mesh: number): number;
  /**
   * Raw view bytes, for embedded images. Built only under the
   * `raw-resources` feature; see `assertConverterProfile`.
   */
  bufferViewBytes(index: number): Uint8Array;
  /**
   * Non-primitive accessors: animation, skins, morph targets. Built only
   * under the `accessors` feature; see `assertConverterProfile`.
   */
  readAccessor(index: number): PackedAccessor;
  readPrimitive(mesh: number, primitive: number): PackedGeometry;
  /**
   * Several primitives in one call, `pairs` holding a mesh index and a
   * primitive index for each. The document is validated once a call rather
   * than once a primitive; see `PrimitiveReader`.
   */
  readPrimitives(pairs: Uint32Array): PackedGeometry[];
}

/**
 * Reject a glTF module built without the converter profile.
 *
 * `accessors` and `raw-resources` are cargo features, so a release-profile
 * module satisfies this interface at compile time and then lacks half of it at
 * run time. Without this check the first skinned, animated or morphed asset
 * fails deep inside the loader as `asset.readAccessor is not a function`,
 * which names neither the cause nor the cure.
 */
export function assertConverterProfile(asset: GltfAsset) {
  const missing = (['readAccessor', 'bufferViewBytes'] as const)
    .filter((method) => typeof asset[method] !== 'function');
  if (missing.length === 0) return;
  throw new Error(
    `The glTF WASM module was built without the converter profile and is missing ${missing.join(' and ')}. `
    + 'Rebuild it with `--app` (./build.ps1, or ./build.sh --serve).',
  );
}

export interface GltfModule {
  GltfAsset: {
    /** Opens a document with an explicit URI-to-bytes resource map. */
    withResources(
      json: Uint8Array,
      // The caller's resource map is handed over as-is; entries it could
      // not resolve are already absent by the time it gets here.
      resources: Record<string, Uint8Array | ArrayBuffer | null | undefined>,
      validationProfile: string,
    ): GltfAsset;
  };
}
