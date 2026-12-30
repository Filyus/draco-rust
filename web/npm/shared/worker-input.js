const isPlain = (value) => {
  if (value === null || typeof value !== 'object') return false;
  const proto = Object.getPrototypeOf(value);
  return proto === Object.prototype || proto === null;
};

// Snapshot views at submission. Transfer only buffers occupied in full by a
// view, so a slice of a GLB or of a Node Buffer never detaches its neighbours.
export function outgoing(args, transfer) {
  const buffers = new Set();
  const visit = (value) => {
    if (ArrayBuffer.isView(value)) {
      const whole = value.byteOffset === 0 && value.byteLength === value.buffer.byteLength;
      if (transfer && whole && value.buffer instanceof ArrayBuffer) {
        buffers.add(value.buffer);
        return value;
      }
      const bytes = new Uint8Array(value.buffer, value.byteOffset, value.byteLength).slice();
      buffers.add(bytes.buffer);
      if (value instanceof DataView) return new DataView(bytes.buffer);
      // Avoid Node's Buffer constructor and pooled allocation.
      if (value instanceof Uint8Array) return bytes;
      return new value.constructor(bytes.buffer);
    }
    if (value instanceof ArrayBuffer) {
      const buffer = transfer ? value : value.slice(0);
      buffers.add(buffer);
      return buffer;
    }
    if (Array.isArray(value)) return value.map(visit);
    if (isPlain(value)) return Object.fromEntries(Object.entries(value).map(([key, item]) => [key, visit(item)]));
    return value;
  };
  return { sent: args.map(visit), buffers: [...buffers] };
}
