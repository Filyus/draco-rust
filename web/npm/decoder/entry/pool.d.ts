import type { DracoAttributeRequest, DracoDecodeOptions, DracoDecodeResult, ExactOptions, ExactRequests } from './index.js';
import type { Pool, PoolOptions, TaskOptions } from './pool-core.js';
export type { Pool, PoolOptions, TaskOptions } from './pool-core.js';
export type {
  DracoAttributeRequest, DracoDecodeOptions, DracoDecodeResult, ExactOptions, ExactRequests,
} from './index.js';

export type DecoderPoolOptions = PoolOptions;

export interface DecodeOptions extends DracoDecodeOptions, TaskOptions {}

export interface DecoderPool extends Pool {
  /**
   * `decode_draco` on a worker. A stream that does not decode resolves with
   * `success: false`, as `decode_draco` returns it; a worker that fails rejects
   * the task it was running.
   */
  decode<
    const R extends (readonly DracoAttributeRequest[] & ExactRequests<R>) | null | undefined = undefined,
    const O extends ExactOptions<O, DecodeOptions> = {},
  >(
    data: ArrayBuffer | ArrayBufferView,
    attributes?: R,
    options?: O,
  ): Promise<DracoDecodeResult<R, O>>;
}

export function createDecoderPool(options?: DecoderPoolOptions): DecoderPool;
export { createDecoderPool as createPool };
