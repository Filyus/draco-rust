export interface DracoHeader {
  version: { major: number; minor: number };
  geometry: 'mesh' | 'point-cloud';
  encoding: 'sequential' | 'edgebreaker' | 'kd-tree';
  hasMetadata: boolean;
}

/** Reads the header without loading wasm. Attribute data is further into the stream. */
export function readDracoHeader(data: ArrayBuffer | ArrayBufferView): DracoHeader;
