import type { DracoAttributeRequest, DracoDecodeOptions, DracoDecodeResult, ExactOptions, ExactRequests } from './index.js';
import type { Pool, PoolOptions, TaskOptions } from './pool-core.js';
export type { Pool, PoolOptions, TaskOptions } from './pool-core.js';
export type { DracoAttributeRequest, DracoDecodeOptions, DracoDecodeResult } from './index.js';

export type DecoderPoolOptions = PoolOptions;

export interface DecodeOptions extends DracoDecodeOptions, TaskOptions {}

export interface DecoderPool extends Pool {
  /**
   * `decode_draco` on a worker. A stream that does not decode resolves with
   * `success: false`, as `decode_draco` returns it; a worker that fails rejects
   * the tasks it held.
   */
  decode<
    const R extends readonly DracoAttributeRequest[] | null | undefined = undefined,
    const O extends DecodeOptions = {},
  >(
    data: ArrayBuffer | ArrayBufferView,
    attributes?: R & ExactRequests<R>,
    options?: O & ExactOptions<O, DecodeOptions>,
  ): Promise<DracoDecodeResult<R, O>>;
}

export function createDecoderPool(options?: DecoderPoolOptions): DecoderPool;
export { createDecoderPool as createPool };
