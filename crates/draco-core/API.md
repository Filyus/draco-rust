# draco-core API Reference

Complete API documentation for the draco-core crate.

## Table of Contents

- [Geometry Types](#geometry-types)
  - [Mesh](#mesh)
  - [PointCloud](#pointcloud)
  - [PointAttribute](#pointattribute)
  - [GeometryAttributeType](#geometryattributetype)
  - [DataType](#datatype)
  - [Index Types](#index-types)
- [Feature Flags](#feature-flags)
- [Encoding API](#encoding-api)
  - [MeshEncoder](#meshencoder)
  - [EncodedMeshInfo](#encodedmeshinfo)
  - [EncodedSizeStats](#encodedsizestats)
  - [EncodedAttributeInfo](#encodedattributeinfo)
  - [PointCloudEncoder](#pointcloudencoder)
  - [EncodedPointCloudInfo](#encodedpointcloudinfo)
  - [EncoderBuffer](#encoderbuffer)
  - [EncoderOptions](#encoderoptions)
- [Decoding API](#decoding-api)
  - [MeshDecoder](#meshdecoder)
  - [PointCloudDecoder](#pointclouddecoder)
  - [DecoderBuffer](#decoderbuffer)
- [Error Handling](#error-handling)
  - [Status](#status)
  - [DracoError](#dracoerror)
- [Transforms](#transforms)
  - [AttributeQuantizationTransform](#attributequantizationtransform)
  - [AttributeOctahedronTransform](#attributeoctahedrontransform)
- [Low-Level Components](#low-level-components)

---

## Geometry Types

### Mesh

A triangle mesh containing faces and point attributes.

```rust
use draco_core::{Mesh, FaceIndex, PointIndex};

// Create a new mesh
let mut mesh = Mesh::new();

// Add a face (triangle)
mesh.set_num_faces(1);
mesh.set_face(FaceIndex(0), [PointIndex(0), PointIndex(1), PointIndex(2)]);

// Query mesh properties
let num_faces = mesh.num_faces();
let face = mesh.face(FaceIndex(0));  // Returns [PointIndex; 3]
```

**API Surface:**

Face editing: `new`, `add_face`, `set_face`, `face`, `num_faces`,
`set_num_faces`, `try_set_num_faces`, and `set_face_from_indices`.

Bulk index import: `set_faces_from_flat_indices`, `set_faces_from_u8_indices`,
`set_faces_from_le_u16_indices`, and `set_faces_from_le_u32_indices`.

Point/attribute access comes from `PointCloud` via `Deref`: `num_points`,
`num_attributes`, `add_attribute`, `attribute`, `attribute_mut`,
`named_attribute`, and the checked `try_attribute` variants.

Topology cleanup: `deduplicate_point_ids` rebuilds point and attribute maps
with duplicate point IDs collapsed.

Conversion: `into_point_cloud` takes the underlying `PointCloud` and drops the
faces, so geometry read as a mesh from a file with none can go to
`PointCloudEncoder` without its attributes being rebuilt.

---

### PointCloud

A collection of points with associated attributes.

```rust
use draco_core::{PointCloud, PointAttribute, GeometryAttributeType};

let mut pc = PointCloud::new();
pc.set_num_points(100);

// Add position attribute
let pos_att = PointAttribute::new();
// ... initialize attribute ...
let att_id = pc.add_attribute(pos_att);

// Access attributes
let pos = pc.named_attribute(GeometryAttributeType::Position);
```

**API Surface:**

Point count: `new`, `set_num_points`, and `num_points`.

Attributes: `add_attribute`, `add_attribute_preserve_unique_id`,
`num_attributes`, `attribute`, `attribute_mut`, `named_attribute_id`, and
`named_attribute`. Checked lookups are available as `try_attribute` and
`try_attribute_mut`.

Metadata: `metadata`, `metadata_mut`, `metadata_or_insert`, `set_metadata`,
`attribute_metadata_by_unique_id`, `attribute_metadata_by_string_entry`, and
`set_attribute_metadata`.

---

### PointAttribute

Per-point attribute data (positions, normals, colors, etc.).

```rust
use draco_core::{PointAttribute, GeometryAttributeType, DataType};

let mut attr = PointAttribute::new();

// Initialize: type, components, data type, normalized, num_values
attr.init(GeometryAttributeType::Position, 3, DataType::Float32, false, 100);

// Write data
let position: [f32; 3] = [1.0, 2.0, 3.0];
let bytes: Vec<u8> = position.iter().flat_map(|v| v.to_le_bytes()).collect();
attr.buffer_mut().write(0, &bytes);

// Read data safely as typed scalars (or raw bytes via `attr.buffer().data()`)
let positions = attr.read_values::<f32>(100)?;
let data = attr.buffer().data();
```

**API Surface:**

Initialization and shape: `new`, `init`, `try_init`, `size`,
`resize_unique_entries`, `num_components`, `data_type`, `attribute_type`,
`normalized`, `byte_stride`, and `byte_offset`.

For tightly packed little-endian data, use
`PointAttribute::from_packed_bytes(semantic, components, data_type, normalized,
num_attribute_values, bytes)?` instead of initializing an attribute and copying
the contents into its buffer. The constructor validates the layout and exact
byte length, takes ownership of the supplied `Vec<u8>`, and starts with identity
point-to-value mapping. Strided or interleaved data must be packed first.

Storage: `buffer` and `buffer_mut` expose the raw `DataBuffer`.

Float channels: `read_f32s(num_points, components)` reads the attribute out as
`f32`, and `DataBuffer::update_f32s_le(byte_pos, values)` writes one back in.
They are inverses and are meant to be used as a pair, each moving the whole
slice in one pass instead of a bounds-checked read or write per point.
`read_f32s` widens whatever component type is stored, follows the point-to-
value mapping, `byte_offset`, and `byte_stride`, and on success returns
`num_points * components` values, zero-filling what the attribute has nothing
to give — the result is a channel addressed by vertex index, so a short row
would shift every later vertex onto the wrong values. If the output size overflows
or the reservation fails, the result is an empty vector. `update_f32s_le` is named
for `update` rather than for `write` because it grows the buffer past its end,
which `write` panics on and `try_write` refuses.

Typed and packed reads: `read_values::<T>(num_points)` reads `num_points *
num_components` scalars of any Draco numeric type (`T: AttributeScalar`:
`i8`/`u8`/`i16`/`u16`/`i32`/`u32`/`i64`/`u64`/`f32`/`f64`) without widening or
precision loss, returning `InvalidParameter` if `data_type()` does not match
`T`. `read_packed_bytes(num_points)` returns `Result<Vec<u8>, DracoError>` of
tightly packed little-endian bytes in point order with stride padding and
leading `byte_offset` stripped (rejecting overflowing byte counts without
panicking), `take_packed_bytes(num_points)` returns the same bytes while
handing over the decoded storage without a copy when it already lies packed
(retaining the backing buffer's capacity and leaving the attribute empty with
any explicit mapping cleared), and
`value_bytes(point_index)` returns the raw byte slice for one point (or `None`
if unmapped or out of bounds). All of them follow `mapped_index`,
`byte_offset`, and `byte_stride`, and zero-fill (or return `None`) on short
buffers without panicking. `take_packed_bytes(0)` and zero-width attributes
return an empty vector without modifying the attribute. Use
`read_values_strict::<T>(num_points)` for the same typed point-order read when
missing, out-of-range or truncated values must return an error identifying
the point rather than being zero-filled. Invalid type/layout and allocation
failure also return errors.

Point-to-value mapping: `mapped_index`, `set_identity_mapping`,
`set_explicit_mapping`, `set_point_map_entry`, and `try_set_point_map_entry`.

Metadata and mutators: `unique_id`, `set_unique_id`, `set_attribute_type`,
`set_data_type`, `set_num_components`, `set_attribute_transform_data`, and
`attribute_transform_data`.

---

### GeometryAttributeType

Semantic type of an attribute.

```rust
use draco_core::GeometryAttributeType;

let attr_type = GeometryAttributeType::Position;
```

**Variants:**

| Variant | Value | Description |
|---------|-------|-------------|
| `Invalid` | -1 | Invalid/uninitialized |
| `Position` | 0 | Vertex positions |
| `Normal` | 1 | Vertex normals |
| `Color` | 2 | Vertex colors |
| `TexCoord` | 3 | Texture coordinates |
| `Generic` | 4 | Custom/generic attribute |

---

### DataType

Primitive data types for attribute values.

```rust
use draco_core::DataType;

let dt = DataType::Float32;
```

**Variants:**

| Variant | Description |
|---------|-------------|
| `Invalid` | Invalid/uninitialized |
| `Int8` | Signed 8-bit integer |
| `Uint8` | Unsigned 8-bit integer |
| `Int16` | Signed 16-bit integer |
| `Uint16` | Unsigned 16-bit integer |
| `Int32` | Signed 32-bit integer |
| `Uint32` | Unsigned 32-bit integer |
| `Int64` | Signed 64-bit integer |
| `Uint64` | Unsigned 64-bit integer |
| `Float32` | 32-bit float |
| `Float64` | 64-bit float |
| `Bool` | Boolean |

---

### Index Types

Type-safe index wrappers for geometry elements.

```rust
use draco_core::{AttributeValueIndex, FaceIndex, PointIndex};
use draco_core::geometry_indices::{CornerIndex, VertexIndex};

let point = PointIndex(0);
let face = FaceIndex(0);
let attr_value = AttributeValueIndex(0);
let corner = CornerIndex(0);
let vertex = VertexIndex(0);
```

| Type | Description |
|------|-------------|
| `PointIndex` | Index into point array |
| `FaceIndex` | Index into face array |
| `AttributeValueIndex` | Index into attribute value array |
| `CornerIndex` | Index into corner table |
| `VertexIndex` | Index into vertex array |

---

## Feature Flags

`draco-core` gates codec directions and optional compatibility paths so embedders
can keep builds small.

| Feature | Default | Description |
|---------|---------|-------------|
| `encoder` | yes | Mesh and point-cloud encoding APIs |
| `decoder` | yes | Mesh and point-cloud decoding APIs |
| `point_cloud_decode` | yes | Point-cloud decoder path |
| `edgebreaker_valence_encode` | yes | Modern EdgeBreaker valence traversal for high-compression mesh encoding |
| `edgebreaker_valence_decode` | yes | Decode EdgeBreaker valence traversal streams |
| `legacy_bitstream_encode` | yes | Compatibility support for writing older Draco bitstream layouts and deprecated prediction schemes |
| `legacy_bitstream_decode` | yes | Decode older Draco bitstreams and deprecated prediction schemes |
| `debug_logs` | no | Diagnostic logging |
| `decode_phases` | no | Opt-in `DECODE_PHASES` wall-clock phase probe for profiling |
| `force_sequential_seeds` | no | Test/debug knob for deterministic traversal experiments |

Public encoders write the current Draco bitstream by default. Legacy encode
support is for compatibility and conformance tests, not for normal writer
output.

---

## Encoding API

### MeshEncoder

Encodes meshes to Draco format.

```rust
use draco_core::{MeshEncoder, EncoderOptions, EncoderBuffer, Mesh};

let mesh: Mesh = /* ... */;

let mut encoder = MeshEncoder::new();
encoder.set_mesh(mesh);

let mut options = EncoderOptions::new();
let mut buffer = EncoderBuffer::new();

encoder.encode(&options, &mut buffer)?;

let compressed_data = buffer.data();
```

`encode` produces the bitstream and nothing else. To also get a description of
what the encode did, ask for it in the same call:

```rust
let info = encoder.encode_with_info(&options, &mut buffer)?;
```

**API Surface:**

Construction and input: `new`, `set_mesh`, and `mesh`.

Encoding and results: `encode`, `encode_with_info`, `encode_to_vec`,
`num_encoded_faces`, and `corner_table`.

For a one-shot encode, `MeshEncoder::encode_to_vec(mesh, &options)?` takes
ownership of the mesh and returns the encoded `Vec<u8>` without an extra
output-buffer copy. Keep the explicit encoder and buffer for reuse, or use
`encode_with_info` when you need the encode description.

`EncodedMeshInfo` is derived from an encode rather than produced by it -- the
bitstream does not depend on any of it -- and deriving it costs a sweep of
every position for its bounds plus a copy of the encoded point order per
attribute. So the caller decides: `encode` never does that work and
`encode_with_info` does it exactly once, in the call that asked. There is no
accessor to retrieve it afterwards; a caller who needs the description asks
for it when encoding.

---

### EncodedMeshInfo

Summary `MeshEncoder` derives from a successful encode, returned by
`encode_with_info()`. This describes
the encoded mesh shape and attribute metadata without requiring a decoder pass.
It is primarily useful for container writers such as glTF
`KHR_draco_mesh_compression`.

```rust
#[non_exhaustive]
pub struct EncodedMeshInfo {
    pub encoding_method: i32,
    pub bitstream_version: (u8, u8),
    pub traversal: Option<EdgebreakerTraversal>,
    pub speed: i32,
    pub single_connectivity: bool,
    pub num_encoded_faces: usize,
    pub num_encoded_points: usize,
    pub attributes: Vec<EncodedAttributeInfo>,
    pub encode_stats: EncodedSizeStats,
}
```

`num_encoded_points` is the global encoded point count used by compressed
attribute accessors. Individual attributes also report their own
`num_encoded_values`, which can differ when split attribute connectivity or
seams are involved.

The values are the ones the encoder resolved, not the ones requested:
`bitstream_version` is what was written after a default was substituted for an
unset version, `traversal` is `None` for sequential connectivity, and `speed`
is the single value `encoding_speed` and `decoding_speed` resolved into.
`single_connectivity` is false when attributes with seams were encoded against
their own corner tables rather than the position's.

The struct is `#[non_exhaustive]`: match it with `..` and construct it only
through the encoder.

---

### EncodedSizeStats

`EncodedSizeStats` is included in both `EncodedMeshInfo` and
`EncodedPointCloudInfo`. It accounts for the bytes appended by that encode,
including when the output buffer already contained data. The sections sum to
`total_bytes`.

```rust
#[non_exhaustive]
pub struct EncodedSizeStats {
    pub total_bytes: usize,
    pub header_and_metadata_bytes: usize,
    pub connectivity_bytes: usize,
    pub joint_portable_attributes_bytes: usize,
    pub per_attribute_portable_bytes_exact: bool,
    pub attributes: Vec<EncodedAttributeSizeStats>,
}

#[non_exhaustive]
pub struct EncodedAttributeSizeStats {
    pub source_attribute_id: i32,
    pub attribute_type: GeometryAttributeType,
    pub unique_id: u32,
    pub portable_attribute_bytes: usize,
    pub transform_data_bytes: usize,
}
```

`header_and_metadata_bytes` includes the Draco header, optional metadata,
geometry and attribute metadata, and encoder descriptors. Mesh connectivity is
reported separately. Sequential encoding attributes its portable payloads to
each source attribute. Point-cloud KD-tree encoding reports its shared payload
in `joint_portable_attributes_bytes` and sets
`per_attribute_portable_bytes_exact` to `false`; transform parameters remain
attributed to their source attributes. `total_attribute_bytes()` on an
`EncodedAttributeSizeStats` adds that attribute's portable and transform bytes.

---

### EncodedAttributeInfo

Attribute summary produced by `MeshEncoder`.

```rust
#[non_exhaustive]
pub struct EncodedAttributeInfo {
    pub source_attribute_id: i32,
    pub attribute_type: GeometryAttributeType,
    pub data_type: DataType,
    pub num_components: u8,
    pub normalized: bool,
    pub unique_id: u32,
    pub num_encoded_values: usize,
    pub encoder_type: SequentialAttributeEncoderType,
    pub quantization_bits: Option<i32>,
    pub prediction: Option<(PredictionSchemeMethod, PredictionSchemeTransformType)>,
    pub position_min: Option<Vec<f64>>,
    pub position_max: Option<Vec<f64>>,
}
```

`unique_id` is the Draco attribute id that container formats should reference.
`position_min` and `position_max` are populated only for position attributes.

`encoder_type`, `quantization_bits` and `prediction` report what the encoder
settled on rather than what was asked for. Several encoder arms fall back to
`Difference` when the attribute or the mesh cannot support the requested
scheme, and `quantization_bits` is the count a transform actually applied — so
a value set on an integer attribute is not repeated back as though it had been
used. The struct is `#[non_exhaustive]`.

The three field types are not re-exported at the crate root; reach them at
`sequential_attribute_encoder::SequentialAttributeEncoderType` and
`prediction_scheme::{PredictionSchemeMethod, PredictionSchemeTransformType}`.
`EncodedMeshInfo::traversal` is likewise
`mesh_edgebreaker_encoder::EdgebreakerTraversal`.

---

### PointCloudEncoder

Encodes point clouds to Draco format.

```rust
use draco_core::{PointCloudEncoder, EncoderOptions, EncoderBuffer, PointCloud};

let pc: PointCloud = /* ... */;

let mut encoder = PointCloudEncoder::new();
encoder.set_point_cloud(pc);

let mut options = EncoderOptions::new();
let mut buffer = EncoderBuffer::new();

encoder.encode(&options, &mut buffer)?;
```

**API Surface:** `new`, `set_point_cloud`, `point_cloud`, `encode`,
`encode_to_vec`, `encoded_point_cloud_info`, `set_scratch_capacity_limit`,
and `release_spare_storage`.

Use `PointCloudEncoder::encode_to_vec(pc, &options)?` for one-shot encodes.
For a stream of clouds, reuse an encoder instead. The packed KD-tree working
storage for bitstream 2.3 uses one `u32` per scalar attribute component per
point. Estimate `4 * num_points * total_components` bytes and leave headroom
for allocated capacity within your memory budget. At 200,000 points, XYZ
needs about 2.4 MB, while XYZ + intensity + ring needs about 4 MB.

```rust
// Example: repeated clouds of up to 200,000 XYZ points.
const SCRATCH_LIMIT_BYTES: usize = 4 * 1024 * 1024; // 4 MiB
let mut encoder = PointCloudEncoder::new();
encoder.set_scratch_capacity_limit(SCRATCH_LIMIT_BYTES);
for cloud in clouds {
    encoder.set_point_cloud(cloud);
    let mut out = EncoderBuffer::new();
    encoder.encode(&options, &mut out)?;
    consume(out.into_vec());
}
encoder.release_spare_storage();
```

The default limit of zero releases scratch after each call. If its allocated
capacity exceeds the limit, encoding still succeeds and the scratch is
released afterwards. `usize::MAX` retains the high-water buffer without an
explicit cap; lowering the limit releases an oversized buffer immediately.
This is a retention limit, not a peak-memory or input-size limit.
`release_spare_storage` frees the scratch without changing the configured
limit, assigned cloud or last encode report.

---

### EncodedPointCloudInfo

Summary produced by `PointCloudEncoder` after a successful `encode()`, returned
by `encoded_point_cloud_info` as `Option<&EncodedPointCloudInfo>` — `None`
until an encode has run. The counterpart of `EncodedMeshInfo`, and it exists
for the same reason: the encoder picks the KD-tree coder over the sequential
one on its own whenever every attribute is eligible, and a caller otherwise had
no way to find out which one ran.

```rust
#[non_exhaustive]
pub struct EncodedPointCloudInfo {
    pub encoding_method: i32,
    pub bitstream_version: (u8, u8),
    pub speed: i32,
    pub num_encoded_points: usize,
    pub attributes: Vec<EncodedAttributeInfo>,
    pub encode_stats: EncodedSizeStats,
}
```

`encoding_method` is 0 for sequential and 1 for KD-tree. `attributes` is empty
for the KD-tree method, which encodes every attribute through one coder and so
has no per-attribute choice to report.

---

### EncoderBuffer

Output buffer for compressed data.

```rust
use draco_core::EncoderBuffer;

let mut buffer = EncoderBuffer::new();
// ... encoding ...
let data: &[u8] = buffer.data();
let size = buffer.size();
```

**API Surface:**

Lifecycle and versioning: `new`, `clear`, `resize`, `set_version`,
`version_major`, and `version_minor`.

Inspection: `data` and `size`. Ownership transfer: `into_vec(self)` consumes
the encoder buffer and returns its backing vector without copying. Replace
`buffer.data().to_vec()` when you no longer need the buffer; use the borrowed
slice for reusing the same output buffer.

Byte-aligned writes: `encode`, `encode_data`, `encode_u8`, `encode_u16`,
`encode_u32`, `encode_u64`, `encode_varint`, and `encode_varint_signed_i32`.

Bit-level writes: `start_bit_encoding`, `encode_least_significant_bits32`, and
`end_bit_encoding`.

---

### EncoderOptions

Configuration for encoding. Keys and semantics mirror the C++ library's
`EncoderOptions`/`ExpertEncoder` layer (`encoding_speed`, `decoding_speed`,
`quantization_bits` keyed by attribute id, `prediction_scheme`,
`encoding_method`) — not the `draco_encoder` CLI, whose `-cl` and
`-qp`/`-qt`/`-qn`/`-qg` flags are a thin, CLI-only layer on top that resolves
an attribute *type* to an attribute *id* and renames/inverts a couple of
knobs on the way in. `set_compression_level` and `set_attribute_quantization`
below exist so a caller porting CLI settings does not have to do that
translation by hand.

```rust
use draco_core::EncoderOptions;

let mut options = EncoderOptions::new();

// Global options
options.set_global_int("encoding_speed", 7);
options.set_global_int("decoding_speed", 7);

// Per-attribute options
options.set_attribute_int(0, "quantization_bits", 14);  // Position
options.set_attribute_int(1, "quantization_bits", 10);  // Normal

// Prediction scheme
options.set_prediction_scheme(1);  // Parallelogram
```

**API Surface:**

Generic options: `set_global_int`, `get_global_int`, `set_attribute_int`, and
`get_attribute_int`.

Common knobs: `get_encoding_speed`, `get_decoding_speed`, `get_speed`,
`set_encoding_method`, `get_encoding_method`, `set_compress_connectivity`,
`compress_connectivity`, `set_edgebreaker_method`, `get_edgebreaker_method`,
`set_prediction_scheme`, `get_prediction_scheme`, `set_version`, and
`get_version`.

- `set_compress_connectivity(true)` (key `"compress_connectivity"`) writes
  compressed sequential connectivity (method `0`, delta-zigzag + symbol coding)
  instead of raw indices (method `1`) when `encoding_method == 0`, falling back
  to raw indices if the full stream after `(num_faces, num_points)` would be
  shorter than `3 * num_faces` bytes (which C++ Draco's `MeshSequentialDecoder`
  refuses).
- `set_edgebreaker_method(method)` (key `"edgebreaker_method"`) forces
  EdgeBreaker traversal `0` (Standard) or `2` (Valence) instead of the default
  `-1` (automatic selection by speed and face count). Selecting `2` requires
  the `edgebreaker_valence_encode` feature.

CLI-equivalent convenience: `set_compression_level`, `get_compression_level`,
`set_attribute_quantization`, and `get_attribute_quantization`.

Explicit quantization: `set_attribute_explicit_quantization` accepts an
attribute's bit count, origin, and range directly. For a shared 3D POSITION
grid, `set_attribute_grid_quantization` computes the origin, range, and
supported bit count from a positive grid spacing and the point cloud's bounds.
Both methods write the same option keys; the grid helper refuses non-position,
non-3D, non-`Float32`, empty, non-finite, or too-wide inputs.

Point-cloud options upstream does not have: `set_prediction_search`,
`prediction_search`, `set_spatial_point_order`, `spatial_point_order`,
`set_point_order_search`, and `point_order_search`. All are off by default, and
left off the output is byte-identical to C++ Draco's. Turned on, the stream
differs from what upstream writes for the same input but stays one every Draco
decoder reads, C++ included:

- `set_prediction_search` chooses each point-cloud attribute's prediction
  scheme, `Difference` or none, by the symbol coder's own bit estimate, where
  upstream always differences. It pays where consecutive values do not
  correlate, such as a Gaussian splat's harmonics, and finds nothing on a
  scanned surface. An attribute with an explicit `prediction_scheme` is left
  alone.
- `set_spatial_point_order` writes the points of a sequential point cloud in
  a spatial order over the positions, so the difference predictor predicts from
  a spatial neighbour. Which order is not part of the contract: today it is a
  Hilbert curve, and a later version may choose a better one. It reorders the
  decoded points, and it can make a file bigger when an attribute varies along
  the input order, such as an index or a timestamp. The kd-tree coder chooses
  its own order and is unaffected.
- `set_point_order_search` searches for the order that makes the stream
  smallest: it repairs the spatial order's curve where the other attributes
  disagree with the positions, and keeps the input order, or the curve, where
  that is already better by the coder's own price. How hard it looks follows
  `encoding_speed`: 9 and 10 write the curve, the default 5 counts the 16
  dearest attribute columns, 0 to 2 the 64 dearest. It gains the most over the
  spatial order on Gaussian splats, and more the lower the speed, for several
  times the encode time of the file order. It reorders the decoded points and
  makes no promise that neighbours in the stream are neighbours in space.

The rustdoc of each carries the measurements.

`set_threads` and `get_threads` cap the threads an encode uses: `1`, the
default, keeps the encode on the calling thread, `0` is as many as the machine
has, no count is taken past sixteen, and WebAssembly ignores it. A cloud
of fewer than 2^17 values starts no thread, and a thread the system refuses to
start is one fewer rather than an error. A sequential point cloud's
attributes are encoded side by side, a large attribute's passes run in pieces,
and the order search and the spatial curve use the same threads. The stream is
the same on any count. A large cloud of many attributes, a Gaussian splat for
one, encodes several times faster on many threads.

`PointCloudDecoder::set_threads` does the same for a decode: a sequential point
cloud's attributes are decoded side by side, two at a time on each thread, and
dequantized side by side, once the stream is large enough to repay it. The
decoded cloud is the same on any count. `MeshDecoder::set_threads` passes the
same cap to a point-cloud stream read through a mesh decoder. Such a cloud also
decodes several times faster on many threads, and one of two attributes gains
next to nothing.

`set_version` accepts any `(major, minor)`, but the encode does not: each
geometry/coder combination claims the bitstream versions that have an
encode/decode round-trip test, listed by `version::EncodeTarget::claimed_versions`
and enforced by `MeshEncoder::encode` and `PointCloudEncoder::encode`. An
unclaimed version fails there with `ErrorKind::UnsupportedVersion` naming what
the target does claim. `(0, 0)` means "use the default".

**Common Options:**

| Key | Type | Default | Description |
|-----|------|---------|-------------|
| `encoding_speed` | i32 | 5 | 0=best compression, 10=fastest |
| `decoding_speed` | i32 | 5 | 0=best compression, 10=fastest |
| `quantization_bits` | i32 | unset (no quantization) | Bits per component, 1..=30 for position/generic attributes, 2..=30 for normals |
| `prediction_scheme_search` | i32 | 0 | Non-zero: `set_prediction_search`. Not an upstream key |
| `spatial_point_order` | i32 | 0 | Non-zero: `set_spatial_point_order`. Not an upstream key |
| `point_order_search` | i32 | 0 | Non-zero: `set_point_order_search`. Not an upstream key |
| `threads` | i32 | 1 | `set_threads`: 1 is the calling thread, 0 the machine's up to sixteen. Does not change the bytes. Not an upstream key |

#### Relationship to the `draco_encoder` CLI

The CLI's `-cl <0..10>` is compression level — 0 least, 10 most — the reverse
sense of `encoding_speed`/`decoding_speed`, where 10 is fastest. The CLI
converts once, in its own `main()`, before calling the same `SetSpeedOptions`
this crate's `set_global_int("encoding_speed"/"decoding_speed", _)` writes to:

```text
speed = 10 - compression_level
```

`set_compression_level`/`get_compression_level` apply exactly that conversion
and nothing else; they do not add a `compression_level` key, since none
exists at this layer in the C++ library either. Confirmed byte-identical
against C++ Draco 1.5.7 for every integer speed/level pair in the documented
0..=10 range.

The two tools default to different speeds: `EncoderOptions::new()` is speed 5
(`get_compression_level()` reports 5), while the CLI defaults to `-cl 7`
(speed 3). `EncoderOptions::new()` with no changes is byte-identical to
`draco_encoder -cl 5 -qp 0` (no position quantization) — not to the CLI run
with no flags at all, which is `-cl 7 -qp 11`.

`-qp`/`-qt`/`-qn`/`-qg` all set the same `quantization_bits` key, once the CLI
has resolved POSITION/TEX_COORD/NORMAL/GENERIC to the attribute id this
library's options are keyed by; `set_attribute_quantization(att_id, bits)` is
that same call one layer down, and `-1` on `get_attribute_quantization`
means unset, same as an omitted CLI flag (which quantizes nothing, not zero
bits).

Neither `set_global_int("encoding_speed", _)` nor `set_compression_level`
range-checks its input, matching the CLI, which passes `-cl` through the same
subtraction unchecked. An out-of-range speed is therefore accepted, and the
encoded bytes match upstream for it as well — including the two places where
`10 - speed` leaving `0..=10` changes what upstream does:

- The entropy coder's compression level is set through
  `SetSymbolEncodingCompressionLevel`, which *refuses* a value outside
  `0..=10` and leaves the option unset, so `EncodeSymbols` falls back to its
  own default of 7. This crate mirrors the refusal rather than clamping,
  because the two write different streams: clamping a speed of 11 gives level
  0, which shortens the symbol bit length by 2, where the fallback to 7
  adjusts nothing.
- The KD-tree point-cloud encoder derives its own level as
  `min(10 - speed, 6)` into a `uint8_t`. Above speed 10 that narrows a
  negative value, and upstream writes the resulting byte and then fails the
  encode on its level switch. This crate clamps the low end to 0 instead,
  which is the invariant upstream's own `DRACO_DCHECK_LE` asserts on that
  line; the difference is only reachable where upstream produces no usable
  stream at all.

Speed `-1` is not out of range: it is the sentinel both implementations use
for "unset", so it resolves to the default speed of 5.

Byte parity across `-20..=20` is pinned by
`parity_encode_bytes_speeds_outside_the_documented_range`.

#### What each speed actually changes

The speed is not one dial trading size for time evenly. It switches six things
at six thresholds, and which of them help depends on whether the mesh shares
vertices between faces:

| speed | what changes |
|---|---|
| below 2 | `MeshPredictionConstrainedMultiParallelogram` instead of the plain parallelogram |
| below 4 | `MeshPredictionGeometricNormal` for normals, `MeshPredictionTexCoordsPortable` for tex coords |
| below 5 | valence EdgeBreaker traversal instead of standard, for meshes of 1000 faces or more |
| 6 and up | `split_mesh_on_seams` — one connectivity for every attribute |
| 8 and up | `Difference` instead of the parallelogram for positions |
| exactly 10 | sequential encoding instead of EdgeBreaker |

Plus the entropy coder's own level, `10 - speed`, which shifts the symbol bit
length by a step at 4, 6, 8 and 10.

The two thresholds worth knowing before picking a value are the middle ones.
Below 4, the schemes that predict one attribute from another need shared
vertices to have anything to reuse, so they pay off on OBJ/PLY-shaped
geometry, where files come out noticeably smaller, and do nothing on
glTF-shaped geometry, where every vertex is already unique. At 6 the encoder splits the mesh along
attribute seams, which is free for glTF geometry — same bytes, noticeably faster
decode — and can more than triple a welded mesh with UV or normal seams.

Speed 4 was smallest or near-smallest on every mesh measured in both classes,
which is also the value `draco_encoder -cl 6` produces and what Blender's glTF
exporter defaults to.

Speed affects size and time only. Prediction and entropy coding are lossless
over the quantized integers, so accuracy is set by `quantization_bits` alone.

---

## Decoding API

### MeshDecoder

Decodes Draco data to meshes.

```rust
use draco_core::{MeshDecoder, DecoderBuffer, Mesh};

let data: &[u8] = /* compressed data */;

let mut buffer = DecoderBuffer::new(data);
let mut decoder = MeshDecoder::new();
let mut mesh = Mesh::new();

decoder.decode(&mut buffer, &mut mesh)?;

println!("Faces: {}", mesh.num_faces());
println!("Points: {}", mesh.num_points());
```

Before decoding, call `set_skip_attribute_transform(attribute_type)` to keep
matching attributes in portable integer form. The decoded attribute's
`PointAttribute::attribute_transform_data()` retains the parameters needed for
a later inverse transform. Repeating an attribute type has no effect.

**API Surface:** `new`, `decode`, `decode_bytes`, `set_skip_attribute_transform`, and
`set_threads` (with
`point_cloud_decode`), which caps the threads of a point-cloud stream read
through the mesh decoder as `PointCloudDecoder::set_threads` does.
Use `MeshDecoder::new().decode_bytes(data, DecodeLimits::default())?` to
decode an owned mesh directly from a byte slice with an explicit limit
policy. The decoder's settings still apply. Keep `decode` for a reused
output mesh or access to the input cursor.

---

### PointCloudDecoder

Decodes Draco data to point clouds.

```rust
use draco_core::{PointCloudDecoder, DecoderBuffer, PointCloud};

let data: &[u8] = /* compressed data */;

let mut buffer = DecoderBuffer::new(data);
let mut decoder = PointCloudDecoder::new();
let mut pc = PointCloud::new();

decoder.decode(&mut buffer, &mut pc)?;
```

Before decoding, call `set_skip_attribute_transform(attribute_type)` to keep
matching attributes in portable integer form. The decoded attribute's
`PointAttribute::attribute_transform_data()` retains the parameters needed for
a later inverse transform. Repeating an attribute type has no effect.

**API Surface:** `new`, `decode`, `decode_bytes`, `get_geometry_type`,
`set_skip_attribute_transform`, and `set_threads`,
whose default `1` keeps the decode on the calling thread and whose `0` takes
as many threads as the machine has up to sixteen.
Use `PointCloudDecoder::new().decode_bytes(data, DecodeLimits::default())?`
with the `point_cloud_decode` feature to create a point cloud directly,
retaining explicit decode limits. Use `decode` to reuse output geometry or
inspect the input cursor.

---

### DecoderBuffer

Input buffer for compressed data. Provides sequential byte and bit-level access to compressed data.

```rust
use draco_core::{DecoderBuffer, DracoError};

let data: &[u8] = /* ... */;
let mut buffer = DecoderBuffer::new(data);

// Low-level access - all methods return Result<T, DracoError>
let byte = buffer.decode_u8()?;
let value = buffer.decode_varint()?;
let remaining = buffer.remaining_size();
```

**API Surface:**

Lifecycle, position, and versioning: `new`, `set_version`, `version_major`,
`version_minor`, `position`, `set_position`, `advance`, and `try_advance`.

Inspection: `remaining_size`, `remaining_data`, and `peek_bytes`.

Byte-aligned reads: `decode`, `decode_u8`, `decode_u16`, `decode_u32`,
`decode_u64`, `decode_f32`, `decode_f64`, `decode_varint`,
`decode_varint_signed_i32`, `decode_string`, `decode_bytes`, and
`decode_slice`.

Bit-level reads: `start_bit_decoding`, `decode_least_significant_bits32`, and
`end_bit_decoding`.

---

## Error Handling

### Status

Result type alias for Draco operations.

```rust
pub type Status = Result<(), DracoError>;
```

### DracoError

Error type for all Draco operations. An opaque struct one pointer wide, in the
shape of `std::io::Error`: ask it for its `kind()` rather than matching it.

```rust
use draco_core::{DracoError, ErrorKind};

match result {
    Ok(()) => println!("Success"),
    Err(error) => match error.kind() {
        ErrorKind::General => println!("Error: {}", error.message()),
        ErrorKind::Io => println!("IO Error: {}", error.message()),
        ErrorKind::Buffer => println!("Buffer Error: {}", error.message()),
        _ => println!("Other error: {}", error),
    },
}
```

`Display` prints the kind followed by the message; `message()` returns the
message alone.

**Constructors and kinds:**

| Constructor | `ErrorKind` | Description |
|-------------|-------------|-------------|
| `DracoError::general(msg)` | `General` | General error |
| `DracoError::io(msg)` | `Io` | I/O error |
| `DracoError::invalid_parameter(msg)` | `InvalidParameter` | Invalid parameter |
| `DracoError::unsupported_version(msg)` | `UnsupportedVersion` | Version not supported |
| `DracoError::unknown_version(msg)` | `UnknownVersion` | Unknown version |
| `DracoError::unsupported_feature(msg)` | `UnsupportedFeature` | Feature not supported |
| `DracoError::bitstream_version_unsupported()` | `BitstreamVersionUnsupported` | Bitstream version issue |
| `DracoError::buffer(msg)` | `Buffer` | Buffer read/decode error |
| `DracoError::allocation_exceeds_input(requested, stream)` | `AllocationExceedsInput` | Decode would allocate more than the stream could describe |

`DracoError::new(kind, msg)` builds any of them directly.

`ErrorKind` is `#[non_exhaustive]`: match with a `_` arm so a later release can
tell one refusal from another without a major bump.

Why a struct and not an enum: every fallible function in this crate returns
`Status`, so the size of the failure case is paid by the success case at every
call site. With the message stored inline, `Result<(), DracoError>` was 32 bytes
and needed dropping. Boxed, it is a pointer returned in a register.

---

## Transforms

### AttributeQuantizationTransform

Quantizes floating-point attributes to integers for compression.

```rust
use draco_core::AttributeQuantizationTransform;

let attribute = /* float PointAttribute */;
let mut transform = AttributeQuantizationTransform::new();

// Compute quantization parameters for an attribute.
let ok = transform.compute_parameters(&attribute, 14);
```

**API Surface:**

Own methods: `new`, `set_parameters`, and `compute_parameters`.

The `AttributeTransform` trait provides metadata initialization, forward and
inverse attribute transforms, parameter encode/decode, and transformed
data-shape queries.

---

### AttributeOctahedronTransform

Encodes unit normals using octahedron projection.

```rust
use draco_core::AttributeOctahedronTransform;

let transform = AttributeOctahedronTransform::new(10);
let quantization_bits = transform.quantization_bits();
```

**API Surface:**

Own methods: `new`, `is_valid_quantization_bits`, `set_parameters`,
`is_initialized`, `quantization_bits`, and `generate_portable_attribute`.

The `AttributeTransform` trait provides metadata initialization, forward and
inverse attribute transforms, parameter encode/decode, and transformed
data-shape queries.

---

## Low-Level Components

### CornerTable

Half-edge data structure for mesh connectivity.

```rust
use draco_core::CornerTable;

let corner_table: &CornerTable = /* from encoder/decoder */;

let opposite = corner_table.opposite(corner_index);
let next = corner_table.next(corner_index);
let prev = corner_table.previous(corner_index);
let vertex = corner_table.vertex(corner_index);
let face = corner_table.face(corner_index);
```

### Entropy Coders

Low-level entropy coding for advanced use cases.

| Type | Description |
|------|-------------|
| `AnsCoder` / `AnsDecoder` | Asymmetric Numeral Systems |
| `RAnsBitEncoder` / `RAnsBitDecoder` | rANS bit-level coding |
| `DirectBitEncoder` / `DirectBitDecoder` | Direct bit I/O |
| `FoldedBit32Encoder` / `FoldedBit32Decoder` | Folded 32-bit coding |

### Prediction Schemes

| Type | Description |
|------|-------------|
| `PredictionSchemeMethod` | Enum of prediction methods |
| `PredictionSchemeTransformType` | Enum of transform types |

**Prediction Methods:**

| Method | Value | Description |
|--------|-------|-------------|
| `None` | -2 | No prediction |
| `Undefined` | -1 | Let encoder choose |
| `Difference` | 0 | Delta from previous |
| `MeshPredictionParallelogram` | 1 | Parallelogram prediction |
| `MeshPredictionMultiParallelogram` | 2 | Legacy multi-parallelogram prediction |
| `MeshPredictionTexCoordsDeprecated` | 3 | Deprecated texture coords predictor |
| `MeshPredictionConstrainedMultiParallelogram` | 4 | Constrained multi-parallelogram prediction |
| `MeshPredictionTexCoordsPortable` | 5 | Portable texture coords predictor |
| `MeshPredictionGeometricNormal` | 6 | Geometric normal prediction |

---

## Version Information

```rust
use draco_core::version::{DEFAULT_MESH_VERSION, VERSION_FLAGS_INTRODUCED};

// Current default version for encoding
let (major, minor) = DEFAULT_MESH_VERSION;
```

---

## Complete Example

```rust
use draco_core::{
    Mesh, MeshEncoder, MeshDecoder, DecodeLimits, EncoderOptions,
    PointAttribute, GeometryAttributeType, DataType, PointIndex, FaceIndex, DracoError,
};

fn round_trip_mesh() -> Result<(), DracoError> {
    let mut mesh = Mesh::new();
    let positions: [[f32; 3]; 3] = [
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [0.5, 1.0, 0.0],
    ];
    let bytes = positions.iter().flatten().flat_map(|v| v.to_le_bytes()).collect();
    let pos_att = PointAttribute::from_packed_bytes(
        GeometryAttributeType::Position, 3, DataType::Float32, false, 3, bytes,
    )?;
    mesh.add_attribute(pos_att);
    mesh.set_num_faces(1);
    mesh.set_face(FaceIndex(0), [PointIndex(0), PointIndex(1), PointIndex(2)]);

    let encoded = MeshEncoder::encode_to_vec(mesh, &EncoderOptions::new())?;
    println!("Encoded size: {} bytes", encoded.len());

    let decoded = MeshDecoder::new().decode_bytes(&encoded, DecodeLimits::default())?;
    println!("Decoded mesh: {} faces, {} points", decoded.num_faces(), decoded.num_points());
    Ok(())
}
```
