import type { InitOutput } from './index.js';
import type { PoolOptions } from './pool-core.js';
export { decode_draco as decodeDraco } from './index.js';

/**
 * Loads this decoder entry in browsers and Node. Concurrent calls share the
 * first load. After success, further calls return that instance.
 */
export function loadDecoder(options?: Pick<PoolOptions, 'wasm'>): Promise<InitOutput>;
