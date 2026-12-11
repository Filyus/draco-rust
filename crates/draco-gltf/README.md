# draco-gltf

Lossless glTF 2.0 and pinned 2.1-draft scene handling with optional
`KHR_draco_mesh_compression` geometry.

```toml
draco-gltf = "0.11"
```

```rust,no_run
use draco_gltf::{MeshIndex, PrimitiveIndex};

let scene = draco_gltf::import("model.glb")?;
let geometry = scene.read_primitive(PrimitiveIndex::new(MeshIndex(0), 0))?;
println!("{} vertices", geometry.vertex_count());
# Ok::<(), draco_gltf::Error>(())
```

`Import` owns a lossless `Document`, resolved resources and container
provenance. Typed views cover complete scenes, while unknown properties,
`extras`, extension JSON and draft fields survive edits and serialization.
`Document::to_json_bytes` retains untouched source bytes;
`to_minified_json_bytes` explicitly emits whitespace-free JSON while retaining
object order and number lexemes.

A name repeated in one JSON object is kept, both members and in their order,
and serialized as it was. Reading takes the first, through `Document` views,
`JsonRef::get` and `Value::get` alike. JSON leaves a repeated name's meaning
to the reader (RFC 8259) and `JSON.parse` keeps the last one, so a file that
repeats a name may mean different things to different tools; neither parsing
nor validation refuses it, since refusing would lose a file other tools open.

A Draco-compressed point-cloud primitive can decode on several threads:
[`ImportOptions::draco_decode_threads`] is `1` by default, and `0` takes as
many as the machine has, up to 16. Mesh primitives decode on the calling
thread, and the decoded geometry is the same on any count.

[`ImportOptions::draco_decode_threads`]: https://docs.rs/draco-gltf/latest/draco_gltf/struct.ImportOptions.html#structfield.draco_decode_threads

`PackedGeometry` is the shared primitive boundary for read and write APIs.
`Import::read_primitive` reads ordinary accessors or decodes Draco. With
feature `write`, `write_primitive`, `push_primitive`, and `from_geometry` write
the same value back as ordinary accessors. Feature `draco-encode` additionally
allows `GeometryEncoding::Draco`; Draco-only is explicit and fallback storage
must also be selected explicitly.

```rust,no_run
use draco_gltf::{
    GeometryWriteOptions, Import, OutputFormat, ValidationProfile,
};
# let geometry = todo!();
let scene = Import::from_geometry(
    &geometry,
    ValidationProfile::Gltf20,
    GeometryWriteOptions::default(),
)?;
let glb = scene.to_bytes(OutputFormat::GlbV2)?;
# Ok::<(), draco_gltf::Error>(())
```

Raw writing preserves the types and normalization allowed by the selected
profile and a required `KHR_mesh_quantization` declaration. `from_geometry`
declares that extension when the supplied geometry requires it. The pinned
draft rejects proposed `f16`, `f64`, `i32`, `i64`, and `u64` storage during
strict validation and primitive reads and writes. Draco encoding reports
unsupported layouts with an error. Primitive writes are atomic, do not
mutate shared accessors in place, and preserve material, extras, morph targets
with compatible counts, and unrelated extensions. Generated `POSITION`
accessors include exact `min`/`max` bounds for every supported scalar type.

For portable `.gltf` output, `Import::to_gltf_output` returns JSON plus named
companion resources. `Import::to_bytes` emits JSON without new companions or a
self-contained GLB v2/v3. Explicit glTF 2.1 `files` loading remains controlled
by the caller and resource limits.

## Features

- `document`: lossless DOM, typed views, containers and serialization.
- `geometry`: accessor materialization and `PackedGeometry`.
- `draco-decode`: `KHR_draco_mesh_compression` decoding.
- `draco-point-cloud-decode`: Draco point-cloud streams in `POINTS`
  primitives, which the extension does not allow but some files carry; depends
  on `draco-decode`.
- `resources`: explicit URI and `files` resolution.
- `strict-validation`: strict scene-reference, node-tree, and POSITION-bounds validation.
- `read`: ordinary primitive reading with resources and validation.
- `accessors`: generic accessor materialization, including matrix accessors.
- `write`: raw geometry construction and document mutation.
- `draco-encode`: Draco writing; depends on `write` and `draco-decode`.
- `full`: the default complete profile.

With `draco-encode`, `POINTS` primitives can be compressed through Draco's
point-cloud coder, in one of two opt-in ways:

- `CompressionOptions::compress_splats`, for a primitive declaring
  `KHR_gaussian_splatting`, writes the experimental nested
  `TEST_gaussian_splatting_compression_draco` extension. It requires
  `CompressionMode::DracoOnly`, the default, and expands indexed input into one
  splat per index. The extension is a draft and its name is provisional.
  Reading it back requires `draco-point-cloud-decode`.
- `CompressionOptions::allow_points` writes any `POINTS` primitive under
  `KHR_draco_mesh_compression`, kept for existing callers. That extension's
  specification covers triangle primitives, and readers enforcing it reject
  the result.

The point-cloud ordering and prediction options apply to both; primitives with
morph targets are not supported. `KHR_gaussian_splatting` attributes are read as
generic geometry attributes with the extension's component types and shapes
checked.

Set `CompressionOptions::position_quantization_grid` together with
`QuantizationBits::position` to encode separate primitives with the same 3D
POSITION origin and range.

For a splat point cloud compressed either way, set
`CompressionOptions::gaussian_splat_quantization` to override the shared
`generic` bit count for Float32 scale, opacity and spherical harmonics (SH).
Set SH rules by degree and override individual coefficients when needed.

```rust
use draco_gltf::{CompressionOptions, ShCoefficientQuantization, ShQuantization};

let mut options = CompressionOptions::default();
options.compress_splats = true; // Experimental; splat compression is opt-in.
options.quantization.position = Some(14);
let splat = &mut options.gaussian_splat_quantization;
splat.rotation_bits = Some(10); // Optional: None preserves Float32 rotation.
splat.scale_bits = Some(10);
splat.opacity_bits = Some(8);
splat.sh_degrees = [10, 8, 7, 6].map(|bits| Some(ShQuantization::Bits(bits)));
splat.sh_degrees[0] = Some(ShQuantization::CenteredOnZero { bits: 10, max_abs: 0.25 });
splat.set_sh_coefficient(
    "KHR_gaussian_splatting:SH_DEGREE_2_COEF_3",
    Some(ShCoefficientQuantization::Preserve),
).expect("valid SH semantic");
```

`CenteredOnZero` guarantees exact decoded zero on a successful encode.
Use a `max_abs` covering all the coefficients the rule applies to. Values
outside the resulting grid are clamped. `ShQuantization::Grid` takes explicit
RGB origins, range and bits. A coefficient can override the degree with its
own bit count or retain its source precision. An unset coefficient inherits
its degree rule, and an unset degree inherits `quantization.generic`.

Integer splat accessors always retain their source precision. Float32 rotation
quaternions also retain their precision by default, and can be quantized
explicitly with `rotation_bits`. `KHR_gaussian_splatting` point clouds default
to the sequential coder in auto mode; forcing KD-tree with an unquantized
Float32 rotation returns an error unless `rotation_bits` is set. Quantized
Float32 opacity uses the source range when possible and falls back to a
`[0, 1]` grid when needed to keep decoded opacity within that interval.

These settings do not enable point-cloud compression by themselves:
`compress_splats` or `allow_points` is still required.

Use `default-features = false, features = ["read", "draco-decode"]` for a
small Draco-capable reader. Add `strict-validation` when opening untrusted
assets requires a full graph pass, `write` for raw output or `draco-encode` for
compressed output, and `accessors` when animation, skin, morph, or other
non-primitive payloads must be materialized. Every profile uses the same
document and packed-geometry types; no second parser or scene model exists.

An engine with its own glTF reader can still use just the Draco codec.
[`HOST_INTEGRATION.md`](HOST_INTEGRATION.md) shows how.

See [`GLTF_2_1_SUPPORT.md`](GLTF_2_1_SUPPORT.md) for the support matrix and
upstream links. `GLTF_2_1_SNAPSHOT.md` records the pinned draft and update
policy.

## License

Apache-2.0.
