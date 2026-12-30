import type { LoadingManager } from 'three';
import { DRACOLoader as ThreeDRACOLoader } from 'three/examples/jsm/loaders/DRACOLoader.js';
import type { DecoderPool, DecoderPoolOptions } from './pool.js';
import type { DracoDecodeOptions } from './index.js';

export interface DRACOLoaderOptions extends DecoderPoolOptions {
  /** A shared pool. Its creator controls its limit and disposal. */
  pool?: DecoderPool;
  /** Per-stream output ceilings; WebAssembly currently decodes on one thread. */
  decodeOptions?: DracoDecodeOptions;
  /** Alias for decodeOptions. */
  decode_options?: DracoDecodeOptions;
}

/**
 * three.js's `DRACOLoader`, decoding on this entry's worker pool instead of
 * the Draco decoder three fetches from `setDecoderPath`. It is three's class,
 * so it goes wherever one is expected:
 * `gltfLoader.setDRACOLoader(new DRACOLoader())`.
 */
export class DRACOLoader extends ThreeDRACOLoader {
  constructor(manager?: LoadingManager, options?: DRACOLoaderOptions);
  readonly pool: DecoderPool;
  decodeOptions: DracoDecodeOptions;
}
