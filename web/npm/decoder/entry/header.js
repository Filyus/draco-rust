/** Reads the 11-byte Draco header without loading the decoder. */
export function readDracoHeader(data) {
  const bytes = ArrayBuffer.isView(data)
    ? new Uint8Array(data.buffer, data.byteOffset, data.byteLength)
    : new Uint8Array(data);
  if (bytes.length < 11) throw new RangeError('incomplete Draco header');
  if (String.fromCharCode(...bytes.subarray(0, 5)) !== 'DRACO') {
    throw new TypeError('invalid Draco signature');
  }
  const [major, minor, kind, method, , flagsHigh] = bytes.subarray(5, 11);
  if (kind > 1 || method > 1) throw new TypeError('unknown Draco geometry or encoding');
  return {
    version: { major, minor },
    geometry: kind === 1 ? 'mesh' : 'point_cloud',
    encoding: method === 0 ? 'sequential' : kind === 1 ? 'edgebreaker' : 'kd-tree',
    hasMetadata: (major > 1 || (major === 1 && minor >= 3)) && (flagsHigh & 0x80) !== 0,
  };
}
