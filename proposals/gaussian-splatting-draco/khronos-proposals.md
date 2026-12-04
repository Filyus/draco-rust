# Proposed clarifications to KHR_gaussian_splatting

These are two independent changes to the
[base extension](https://github.com/KhronosGroup/glTF/blob/main/extensions/2.0/Khronos/KHR_gaussian_splatting/README.md).
The [interoperability sample](sample.md) contains the reproduction commands.

## Normalize decoded ROTATION before reconstructing covariance

In **General Attributes**, replace the unit-quaternion note with the following
requirement. Keep the existing `(x, y, z, w)` component order.

> Writers MUST store unit quaternions to the precision of the selected
> representation. After decoding the attribute, including any accessor
> normalization, the renderer MUST normalize each finite, nonzero quaternion
> to unit length before using it to construct the splat covariance. Zero
> quaternions and quaternions with non-finite components are invalid.

Accessor normalization maps integer components into the prescribed numeric
range. Rounding can move the resulting quaternion off the unit sphere. The
covariance formula assumes a unit quaternion, so evaluating it directly can
change the shape of the Gaussian. The checked 8-bit Float32 rotation vector
has a maximum decoded norm deviation of 0.004795 before normalization. The
interoperability checks also exercise normalized signed byte and short storage.

## Apply the rotation of each placement when evaluating directional SH

In **Splat Lighting**, retain the permission to ignore higher-degree
coefficients and replace the rotation recommendation with the following text.

> When using any spherical harmonic coefficients of degree greater than zero,
> the renderer MUST account for the rotation component of the effective global
> transform of the placement of that splat primitive. This applies separately
> to each node referencing the mesh and, when `EXT_mesh_gpu_instancing` defines
> placements on a node, to each instance. For an instance, the effective
> transform is the node's global transform multiplied on the right by the
> instance's local transform.

For a camera-to-splat direction `d` in world coordinates and placement
rotation `R`, evaluating the original coefficients at `transpose(R) * d`
is equivalent to rotating the coefficients and evaluating them at `d`.
The degree-zero term is invariant under rotation. The mixed sample tests two
placements of one primitive, verifies the expected directional response in
each frame, and compares the same placements encoded with GPU instancing.
