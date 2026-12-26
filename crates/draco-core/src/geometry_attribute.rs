use crate::attribute_transform_data::AttributeTransformData;
use crate::data_buffer::DataBuffer;
use crate::draco_types::DataType;
use crate::geometry_indices::{AttributeValueIndex, PointIndex, INVALID_ATTRIBUTE_VALUE_INDEX};
use crate::status::DracoError;
use std::convert::TryFrom;

mod sealed {
    pub trait Sealed {}
}

/// Scalar element type supported by [`PointAttribute::read_values`].
///
/// Sealed so implementations stay aligned with Draco's numeric [`DataType`]
/// variants: `i8`, `u8`, `i16`, `u16`, `i32`, `u32`, `i64`, `u64`, `f32`, and
/// `f64`.
pub trait AttributeScalar: Copy + Default + sealed::Sealed {
    /// Matching Draco scalar [`DataType`].
    const DATA_TYPE: DataType;
    /// Width of one scalar in bytes.
    const BYTE_WIDTH: usize = std::mem::size_of::<Self>();

    /// Decodes one little-endian scalar from a slice of length `BYTE_WIDTH`.
    fn from_le_slice(bytes: &[u8]) -> Self;
}

macro_rules! impl_attribute_scalar {
    ($ty:ty, $variant:ident) => {
        impl sealed::Sealed for $ty {}
        impl AttributeScalar for $ty {
            const DATA_TYPE: DataType = DataType::$variant;

            #[inline]
            fn from_le_slice(bytes: &[u8]) -> Self {
                Self::from_le_bytes(bytes.try_into().unwrap())
            }
        }
    };
}

impl_attribute_scalar!(i8, Int8);
impl_attribute_scalar!(u8, Uint8);
impl_attribute_scalar!(i16, Int16);
impl_attribute_scalar!(u16, Uint16);
impl_attribute_scalar!(i32, Int32);
impl_attribute_scalar!(u32, Uint32);
impl_attribute_scalar!(i64, Int64);
impl_attribute_scalar!(u64, Uint64);
impl_attribute_scalar!(f32, Float32);
impl_attribute_scalar!(f64, Float64);

/// Widen one stored scalar to `f32`, whatever Draco declared its type to be.
///
/// `bytes` must be exactly the declared type's width; callers slice it from the
/// attribute buffer. A type with no numeric reading -- `Bool` and the 64-bit
/// integers, which do not survive an `f32` anyway -- reads as zero.
fn scalar_as_f32(data_type: DataType, bytes: &[u8]) -> f32 {
    match data_type {
        DataType::Float32 => f32::from_le_bytes(bytes.try_into().unwrap()),
        DataType::Float64 => f64::from_le_bytes(bytes.try_into().unwrap()) as f32,
        DataType::Int8 => bytes[0] as i8 as f32,
        DataType::Uint8 => bytes[0] as f32,
        DataType::Int16 => i16::from_le_bytes(bytes.try_into().unwrap()) as f32,
        DataType::Uint16 => u16::from_le_bytes(bytes.try_into().unwrap()) as f32,
        DataType::Int32 => i32::from_le_bytes(bytes.try_into().unwrap()) as f32,
        DataType::Uint32 => u32::from_le_bytes(bytes.try_into().unwrap()) as f32,
        _ => 0.0,
    }
}

/// Semantic role of a geometry attribute.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GeometryAttributeType {
    /// Invalid or unset attribute type.
    Invalid = -1,
    /// Vertex or point positions.
    Position = 0,
    /// Vertex or point normals.
    Normal,
    /// Vertex or point colors.
    Color,
    /// Texture coordinates.
    TexCoord,
    /// Application-defined attribute data.
    Generic,
}

impl TryFrom<u8> for GeometryAttributeType {
    type Error = DracoError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::Position),
            1 => Ok(Self::Normal),
            2 => Ok(Self::Color),
            3 => Ok(Self::TexCoord),
            4 => Ok(Self::Generic),
            _ => Err(DracoError::general(format!(
                "Invalid geometry attribute type: {value}"
            ))),
        }
    }
}

/// Format descriptor shared by point and mesh attributes.
#[derive(Debug, Clone)]
pub struct GeometryAttribute {
    attribute_type: GeometryAttributeType,
    data_type: DataType,
    num_components: u8,
    normalized: bool,
    byte_stride: i64,
    byte_offset: i64,
    unique_id: u32,
}

impl Default for GeometryAttribute {
    fn default() -> Self {
        Self {
            attribute_type: GeometryAttributeType::Invalid,
            data_type: DataType::Invalid,
            num_components: 0,
            normalized: false,
            byte_stride: 0,
            byte_offset: 0,
            unique_id: 0,
        }
    }
}

impl GeometryAttribute {
    // Attribute initialization requires 7 parameters to fully specify metadata:
    // type, components, data_type, normalized flag, num_values, byte_stride, byte_offset.
    // This matches the C++ PointAttribute::Init() signature and cannot be simplified
    // without breaking API compatibility or making attribute setup less explicit.
    /// Initializes the attribute format descriptor.
    #[allow(clippy::too_many_arguments)]
    pub fn init(
        &mut self,
        attribute_type: GeometryAttributeType,
        _buffer: Option<&DataBuffer>,
        num_components: u8,
        data_type: DataType,
        normalized: bool,
        byte_stride: i64,
        byte_offset: i64,
    ) {
        self.attribute_type = attribute_type;
        self.num_components = num_components;
        self.data_type = data_type;
        self.normalized = normalized;
        self.byte_stride = byte_stride;
        self.byte_offset = byte_offset;
    }

    /// Returns the semantic attribute type.
    pub fn attribute_type(&self) -> GeometryAttributeType {
        self.attribute_type
    }

    /// Returns the scalar data type used by each component.
    pub fn data_type(&self) -> DataType {
        self.data_type
    }

    /// Returns the number of scalar components per attribute value.
    pub fn num_components(&self) -> u8 {
        self.num_components
    }

    /// Returns whether integer data should be interpreted as normalized.
    pub fn normalized(&self) -> bool {
        self.normalized
    }

    /// Returns the byte stride between consecutive values.
    pub fn byte_stride(&self) -> i64 {
        self.byte_stride
    }

    /// Returns the byte offset of the first value.
    pub fn byte_offset(&self) -> i64 {
        self.byte_offset
    }

    /// Returns the stable Draco unique id for this attribute.
    pub fn unique_id(&self) -> u32 {
        self.unique_id
    }

    /// Sets the stable Draco unique id for this attribute.
    pub fn set_unique_id(&mut self, id: u32) {
        self.unique_id = id;
    }

    /// Sets the semantic attribute type.
    pub fn set_attribute_type(&mut self, attribute_type: GeometryAttributeType) {
        self.attribute_type = attribute_type;
    }

    /// Sets the scalar data type.
    pub fn set_data_type(&mut self, data_type: DataType) {
        self.data_type = data_type;
    }

    /// Sets the number of scalar components per value.
    pub fn set_num_components(&mut self, num_components: u8) {
        self.num_components = num_components;
    }
}

/// Typed attribute values attached to points in a point cloud or mesh.
///
/// Attribute data is stored in a contiguous byte buffer. Point ids either map
/// directly to attribute value ids, or through an explicit point-to-value map
/// when multiple points share or reorder attribute entries.
#[derive(Debug, Clone)]
pub struct PointAttribute {
    base: GeometryAttribute,
    buffer: DataBuffer,
    indices_map: Vec<AttributeValueIndex>,
    identity_mapping: bool,
    num_unique_entries: usize,
    attribute_transform_data: Option<Box<AttributeTransformData>>,
}

impl Default for PointAttribute {
    fn default() -> Self {
        Self {
            base: GeometryAttribute::default(),
            buffer: DataBuffer::new(),
            indices_map: Vec::new(),
            identity_mapping: true,
            num_unique_entries: 0,
            attribute_transform_data: None,
        }
    }
}

impl PointAttribute {
    /// Creates an empty attribute with an invalid semantic type.
    pub fn new() -> Self {
        Self::default()
    }

    /// Takes ownership of tightly packed little-endian attribute values.
    ///
    /// Each point initially maps to the value at the same index. The stride is
    /// the size of one complete value and the byte offset is zero.
    ///
    /// # Errors
    ///
    /// Returns an error for an invalid semantic or scalar type, zero components,
    /// a value count outside the index range, or a byte length that does not
    /// match the specified layout and value count.
    ///
    /// ```
    /// use draco_core::{DataType, GeometryAttributeType, PointAttribute};
    ///
    /// let attribute = PointAttribute::from_packed_bytes(
    ///     GeometryAttributeType::Generic, 1, DataType::Uint16, false, 2,
    ///     vec![10, 0, 20, 0],
    /// )?;
    /// assert_eq!(attribute.read_values_strict::<u16>(2)?, vec![10, 20]);
    /// # Ok::<(), draco_core::DracoError>(())
    /// ```
    pub fn from_packed_bytes(
        attribute_type: GeometryAttributeType,
        num_components: u8,
        data_type: DataType,
        normalized: bool,
        num_attribute_values: usize,
        bytes: Vec<u8>,
    ) -> Result<Self, DracoError> {
        let stride = usize::from(num_components) * data_type.byte_length();
        if attribute_type == GeometryAttributeType::Invalid || stride == 0 {
            return Err(DracoError::invalid_parameter(
                "A packed attribute needs a valid semantic, scalar type, and component count",
            ));
        }
        if u32::try_from(num_attribute_values).is_err() {
            return Err(DracoError::invalid_parameter(
                "Packed attribute value count exceeds the index range",
            ));
        }
        let expected = num_attribute_values.checked_mul(stride).ok_or_else(|| {
            DracoError::invalid_parameter("Packed attribute byte length overflow")
        })?;
        if bytes.len() != expected {
            return Err(DracoError::invalid_parameter(format!(
                "Packed attribute needs {expected} bytes, got {}",
                bytes.len()
            )));
        }

        let mut base = GeometryAttribute::default();
        base.init(
            attribute_type,
            None,
            num_components,
            data_type,
            normalized,
            stride as i64,
            0,
        );
        Ok(Self {
            base,
            buffer: DataBuffer::from_bytes(bytes),
            num_unique_entries: num_attribute_values,
            ..Self::default()
        })
    }

    /// Initializes the attribute and allocates storage for its values.
    pub fn init(
        &mut self,
        attribute_type: GeometryAttributeType,
        num_components: u8,
        data_type: DataType,
        normalized: bool,
        num_attribute_values: usize,
    ) {
        let byte_stride = (num_components as usize * data_type.byte_length()) as i64;
        self.base.init(
            attribute_type,
            None,
            num_components,
            data_type,
            normalized,
            byte_stride,
            0,
        );
        self.buffer
            .resize(num_attribute_values * byte_stride as usize);
        self.num_unique_entries = num_attribute_values;
        self.identity_mapping = true;
    }

    /// Fallibly initializes the attribute and allocates storage for its values.
    pub fn try_init(
        &mut self,
        attribute_type: GeometryAttributeType,
        num_components: u8,
        data_type: DataType,
        normalized: bool,
        num_attribute_values: usize,
    ) -> Result<(), DracoError> {
        let byte_stride = num_components as usize * data_type.byte_length();
        let buffer_size = num_attribute_values
            .checked_mul(byte_stride)
            .ok_or_else(|| {
                DracoError::general("Point attribute buffer size overflow".to_string())
            })?;
        self.base.init(
            attribute_type,
            None,
            num_components,
            data_type,
            normalized,
            byte_stride as i64,
            0,
        );
        self.buffer.try_resize(buffer_size).map_err(|_| {
            DracoError::general("Failed to allocate point attribute buffer".to_string())
        })?;
        self.num_unique_entries = num_attribute_values;
        self.identity_mapping = true;
        Ok(())
    }

    /// The same shape, without reserving for the values.
    ///
    /// For decode paths where the count comes from the header: it is what the
    /// stream *claims*, and reserving for a claim is how a nine-byte header
    /// names gigabytes. The decoders that fill this buffer size it themselves
    /// as the values arrive -- the integer path resizes before it writes, the
    /// generic path resizes only once the bytes are in the stream to be read --
    /// so nothing here needs the room before there is anything to put in it.
    ///
    /// `num_unique_entries` still reports the declared count, because that is
    /// the ceiling the decode works towards; what is deferred is the memory.
    /// The KD-tree decoder also uses `init_deferred` and sizes each attribute
    /// buffer once the point count has been decoded and bounded.
    ///
    /// Used by decoder paths where the count comes from the bitstream and the
    /// value payload has not been validated yet.
    #[cfg(feature = "decoder")]
    pub(crate) fn init_deferred(
        &mut self,
        attribute_type: GeometryAttributeType,
        num_components: u8,
        data_type: DataType,
        normalized: bool,
        num_attribute_values: usize,
    ) -> Result<(), DracoError> {
        let byte_stride = num_components as usize * data_type.byte_length();
        // Still checked, so an overflowing shape is refused here rather than
        // wrapping into a small buffer somewhere later.
        num_attribute_values
            .checked_mul(byte_stride)
            .ok_or_else(|| {
                DracoError::general("Point attribute buffer size overflow".to_string())
            })?;
        self.base.init(
            attribute_type,
            None,
            num_components,
            data_type,
            normalized,
            byte_stride as i64,
            0,
        );
        self.num_unique_entries = num_attribute_values;
        self.identity_mapping = true;
        Ok(())
    }

    /// Maps a point id to the corresponding attribute value id.
    pub fn mapped_index(&self, point_index: PointIndex) -> AttributeValueIndex {
        if self.identity_mapping {
            AttributeValueIndex(point_index.0)
        } else if (point_index.0 as usize) < self.indices_map.len() {
            self.indices_map[point_index.0 as usize]
        } else {
            INVALID_ATTRIBUTE_VALUE_INDEX
        }
    }

    /// Returns the number of unique attribute values.
    pub fn size(&self) -> usize {
        self.num_unique_entries
    }

    /// Read `components` scalars per point as `f32`, in point order.
    ///
    /// The inverse of [`DataBuffer::update_f32s_le`](crate::data_buffer::DataBuffer::update_f32s_le):
    /// whatever component type the attribute stores widens to `f32`, and the
    /// value index mapping is followed, so an attribute with fewer unique
    /// values than points still lands on the right one.
    ///
    /// On success the output is `num_points * components` long, zero-filled where
    /// the attribute has nothing to give. That matters because the result is a
    /// channel addressed by vertex index: returning a short row for an
    /// attribute with fewer components than asked for would shift every vertex
    /// after it onto the wrong values, which is worse than a zero.
    ///
    /// The ordinary case -- float32, tightly packed, identity mapping, asking
    /// for exactly what the attribute has -- is converted in one pass rather
    /// than one bounds-checked read per point.
    ///
    /// Returns an empty vector if the output size overflows or reservation fails.
    pub fn read_f32s(&self, num_points: usize, components: usize) -> Vec<f32> {
        self.try_read_f32s(num_points, components)
            .unwrap_or_default()
    }

    fn try_read_f32s(
        &self,
        num_points: usize,
        components: usize,
    ) -> Result<Vec<f32>, crate::ErrorKind> {
        let len = num_points
            .checked_mul(components)
            .filter(|&count| count <= isize::MAX as usize / size_of::<f32>())
            .ok_or(crate::ErrorKind::InvalidParameter)?;
        let output_bytes = len * size_of::<f32>();
        // Reporting a failed reservation must not allocate another buffer.
        let mut values = Vec::new();
        values
            .try_reserve_exact(len)
            .map_err(|_| crate::ErrorKind::General)?;
        values.resize(len, 0.0f32);
        if components == 0 || num_points == 0 {
            return Ok(values);
        }
        let Ok(stride) = usize::try_from(self.byte_stride()) else {
            return Ok(values);
        };
        let Ok(base_offset) = usize::try_from(self.byte_offset()) else {
            return Ok(values);
        };
        let Some(data) = self.buffer.data().get(base_offset..) else {
            return Ok(values);
        };
        let width = self.data_type().byte_length();
        if width == 0 {
            return Ok(values);
        }

        if self.identity_mapping
            && self.data_type() == DataType::Float32
            && components == self.num_components() as usize
            && stride == components * 4
            && num_points <= self.num_unique_entries
            && data.len() >= output_bytes
        {
            let packed = &data[..output_bytes];
            for (out, bytes) in values.iter_mut().zip(packed.as_chunks::<4>().0) {
                *out = f32::from_le_bytes(*bytes);
            }
            return Ok(values);
        }

        let available = (self.num_components() as usize).min(components);
        // Value indices below this bound have a byte offset, `index * stride`,
        // that fits a `usize`; everything past the offset is read through a
        // slice of what remains, so no sum can wrap either. Taken once here,
        // it costs a point the one comparison it already paid for the
        // unique-entry count. It also catches INVALID_ATTRIBUTE_VALUE_INDEX.
        let readable = match stride {
            0 => self.num_unique_entries,
            stride => self.num_unique_entries.min(usize::MAX / stride),
        };
        if self.data_type() == DataType::Float32 {
            // The general loop below, with the type's match and the per-component
            // bounds test taken once per point: a value whose components all
            // fit reads them as one run, which is every value of a well-formed
            // attribute, and one that does not falls back to that loop's
            // component-at-a-time reading.
            for (point, out) in values.chunks_exact_mut(components).enumerate() {
                let Ok(point_u32) = u32::try_from(point) else {
                    break;
                };
                let value_index = self.mapped_index(PointIndex(point_u32)).0 as usize;
                if value_index >= readable {
                    continue;
                }
                let Some(rest) = data.get(value_index * stride..) else {
                    continue;
                };
                match rest.get(..available * 4) {
                    Some(run) => {
                        for (slot, bytes) in out.iter_mut().zip(run.as_chunks::<4>().0) {
                            *slot = f32::from_le_bytes(*bytes);
                        }
                    }
                    None => {
                        for (component, slot) in out[..available].iter_mut().enumerate() {
                            let offset = component * 4;
                            if let Some(bytes) = rest.get(offset..offset + 4) {
                                *slot = scalar_as_f32(DataType::Float32, bytes);
                            }
                        }
                    }
                }
            }
            return Ok(values);
        }
        for point in 0..num_points {
            let Ok(point_u32) = u32::try_from(point) else {
                break;
            };
            let value_index = self.mapped_index(PointIndex(point_u32)).0 as usize;
            if value_index >= readable {
                continue;
            }
            let Some(rest) = data.get(value_index * stride..) else {
                continue;
            };
            for component in 0..available {
                let offset = component * width;
                if let Some(bytes) = rest.get(offset..offset + width) {
                    values[point * components + component] = scalar_as_f32(self.data_type(), bytes);
                }
            }
        }
        Ok(values)
    }

    /// Returns the raw little-endian bytes for one point's attribute value,
    /// following [`mapped_index`](Self::mapped_index),
    /// [`byte_offset`](Self::byte_offset), and [`byte_stride`](Self::byte_stride).
    ///
    /// Returns `None` if the attribute has zero byte width, a negative stride
    /// or offset, an invalid or out-of-range mapped value index, or a backing
    /// buffer too short to hold the full value.
    pub fn value_bytes(&self, point_index: PointIndex) -> Option<&[u8]> {
        let value_size =
            (self.num_components() as usize).checked_mul(self.data_type().byte_length())?;
        if value_size == 0 {
            return None;
        }
        let stride = usize::try_from(self.byte_stride()).ok()?;
        let base_offset = usize::try_from(self.byte_offset()).ok()?;
        let value_index = self.mapped_index(point_index);
        if value_index == INVALID_ATTRIBUTE_VALUE_INDEX {
            return None;
        }
        let value_index = value_index.0 as usize;
        if value_index >= self.num_unique_entries {
            return None;
        }
        let offset = value_index.checked_mul(stride)?.checked_add(base_offset)?;
        self.buffer.data().get(offset..)?.get(..value_size)
    }

    /// Reads `num_points` values in point order as tightly packed raw bytes,
    /// stripping any custom [`byte_stride`](Self::byte_stride) padding or
    /// leading [`byte_offset`](Self::byte_offset) and following
    /// [`mapped_index`](Self::mapped_index).
    ///
    /// The returned buffer is `num_points * num_components * data_type.byte_length()`
    /// bytes long (empty when `num_points == 0` or the attribute's value width
    /// is zero). Missing, out-of-range, or truncated components are zero-filled
    /// without panicking.
    ///
    /// # Errors
    ///
    /// Returns [`ErrorKind::InvalidParameter`](crate::ErrorKind::InvalidParameter)
    /// if the output byte length exceeds `isize::MAX`, or an error if the
    /// backing allocation fails.
    pub fn read_packed_bytes(&self, num_points: usize) -> Result<Vec<u8>, DracoError> {
        let width = self.data_type().byte_length();
        let components = self.num_components() as usize;
        let value_size = components * width;
        if num_points == 0 || value_size == 0 {
            return Ok(Vec::new());
        }
        let total_bytes = num_points
            .checked_mul(value_size)
            .filter(|&bytes| bytes <= isize::MAX as usize)
            .ok_or_else(|| {
                DracoError::invalid_parameter(
                    "PointAttribute read_packed_bytes length overflow".to_string(),
                )
            })?;
        let alloc_zeroed = || -> Result<Vec<u8>, DracoError> {
            let mut out = Vec::new();
            out.try_reserve_exact(total_bytes).map_err(|_| {
                DracoError::general(
                    "Failed to allocate PointAttribute read_packed_bytes buffer".to_string(),
                )
            })?;
            out.resize(total_bytes, 0);
            Ok(out)
        };
        let Ok(stride) = usize::try_from(self.byte_stride()) else {
            return alloc_zeroed();
        };
        let Ok(base_offset) = usize::try_from(self.byte_offset()) else {
            return alloc_zeroed();
        };
        let Some(data) = self.buffer.data().get(base_offset..) else {
            return alloc_zeroed();
        };

        if self.identity_mapping
            && stride == value_size
            && num_points <= self.num_unique_entries
            && data.len() >= total_bytes
        {
            let mut out = Vec::new();
            out.try_reserve_exact(total_bytes).map_err(|_| {
                DracoError::general(
                    "Failed to allocate PointAttribute read_packed_bytes buffer".to_string(),
                )
            })?;
            out.extend_from_slice(&data[..total_bytes]);
            return Ok(out);
        }

        let mut out = alloc_zeroed()?;
        let readable = match stride {
            0 => self.num_unique_entries,
            stride => self.num_unique_entries.min(usize::MAX / stride),
        };
        for (point, slot) in out.chunks_exact_mut(value_size).enumerate() {
            let Ok(point_u32) = u32::try_from(point) else {
                break;
            };
            let value_index = self.mapped_index(PointIndex(point_u32)).0 as usize;
            if value_index >= readable {
                continue;
            }
            let Some(rest) = data.get(value_index * stride..) else {
                continue;
            };
            if let Some(src) = rest.get(..value_size) {
                slot.copy_from_slice(src);
            } else {
                let complete_bytes = (rest.len() / width) * width;
                slot[..complete_bytes].copy_from_slice(&rest[..complete_bytes]);
            }
        }
        Ok(out)
    }

    /// Takes `num_points` values out in point order as tightly packed
    /// little-endian bytes, as [`read_packed_bytes`](Self::read_packed_bytes)
    /// returns them, and leaves the attribute empty.
    ///
    /// When the values already lie that way -- identity mapping, no offset, no
    /// stride padding, at least `num_points` of them, which is what a decode
    /// produces for most attributes -- the decoded storage itself is handed
    /// over, truncated to the values asked for: no allocation and no copy. The
    /// returned vector keeps whatever capacity the backing buffer already held
    /// (for example when truncated or recycled across decodes); call
    /// `shrink_to_fit()` on it if exact capacity matters. Any other layout is
    /// read as [`read_packed_bytes`](Self::read_packed_bytes) reads it, and
    /// both the value buffer and any explicit mapping are released afterwards.
    ///
    /// When `num_points == 0` or the attribute's value width is zero, returns
    /// an empty vector without modifying the attribute or releasing its
    /// storage.
    ///
    /// # Errors
    ///
    /// Returns [`ErrorKind::InvalidParameter`](crate::ErrorKind::InvalidParameter)
    /// if the output byte length overflows or exceeds `isize::MAX`, or an error
    /// if the fallback allocation fails. On error, the attribute is left
    /// unchanged.
    pub fn take_packed_bytes(&mut self, num_points: usize) -> Result<Vec<u8>, DracoError> {
        let width = self.data_type().byte_length();
        let components = self.num_components() as usize;
        let value_size = components.checked_mul(width).ok_or_else(|| {
            DracoError::invalid_parameter(
                "PointAttribute take_packed_bytes value size overflow".to_string(),
            )
        })?;
        if num_points == 0 || value_size == 0 {
            return Ok(Vec::new());
        }
        let total_bytes = num_points
            .checked_mul(value_size)
            .filter(|&bytes| bytes <= isize::MAX as usize)
            .ok_or_else(|| {
                DracoError::invalid_parameter(
                    "PointAttribute take_packed_bytes length overflow".to_string(),
                )
            })?;
        let in_place = self.identity_mapping
            && self.byte_offset() == 0
            && usize::try_from(self.byte_stride()).ok() == Some(value_size)
            && num_points <= self.num_unique_entries
            && self.buffer.data().len() >= total_bytes;
        let out = if in_place {
            let (mut bytes, _) = self.take_storage();
            bytes.truncate(total_bytes);
            bytes
        } else {
            let bytes = self.read_packed_bytes(num_points)?;
            drop(self.take_storage());
            bytes
        };
        self.num_unique_entries = 0;
        self.identity_mapping = true;
        Ok(out)
    }

    /// Reads `num_points` attribute values in point order as exact little-endian
    /// scalars of type `T`, following [`mapped_index`](Self::mapped_index),
    /// [`byte_offset`](Self::byte_offset), and [`byte_stride`](Self::byte_stride).
    ///
    /// Unlike [`read_f32s`](Self::read_f32s), this preserves the attribute's
    /// native scalar type without widening or loss of precision — useful for
    /// integer colors, bone indices, feature IDs, `f64` coordinates, and
    /// quantized integer streams decoded with `set_skip_attribute_transform`.
    ///
    /// The returned vector has length `num_points * num_components`, zero-filled
    /// where the attribute has an unmapped, out-of-range, or truncated entry.
    ///
    /// # Errors
    ///
    /// Returns [`ErrorKind::InvalidParameter`](crate::ErrorKind::InvalidParameter)
    /// if `self.data_type()` does not match `T::DATA_TYPE` or if the output
    /// byte length exceeds `isize::MAX`, or an error if the backing allocation
    /// fails.
    ///
    /// # Examples
    ///
    /// ```
    /// use draco_core::{DataType, GeometryAttributeType, PointAttribute};
    ///
    /// let mut attr = PointAttribute::new();
    /// attr.init(GeometryAttributeType::Generic, 2, DataType::Uint16, false, 2);
    /// let raw: Vec<u8> = [10u16, 20, 30, 40]
    ///     .into_iter()
    ///     .flat_map(u16::to_le_bytes)
    ///     .collect();
    /// attr.buffer_mut().write(0, &raw);
    ///
    /// let values = attr.read_values::<u16>(2)?;
    /// assert_eq!(values, vec![10, 20, 30, 40]);
    /// # Ok::<(), draco_core::DracoError>(())
    /// ```
    pub fn read_values<T: AttributeScalar>(&self, num_points: usize) -> Result<Vec<T>, DracoError> {
        let total_scalars = self.read_scalar_count::<T>(num_points)?;
        let components = self.num_components() as usize;
        let width = T::BYTE_WIDTH;
        let total_bytes = total_scalars * width;
        if total_scalars == 0 {
            return Ok(Vec::new());
        }
        let mut values = Vec::new();
        values.try_reserve_exact(total_scalars).map_err(|_| {
            DracoError::general("Failed to allocate PointAttribute read_values buffer".to_string())
        })?;
        values.resize(total_scalars, T::default());

        let Ok(stride) = usize::try_from(self.byte_stride()) else {
            return Ok(values);
        };
        let Ok(base_offset) = usize::try_from(self.byte_offset()) else {
            return Ok(values);
        };
        let Some(data) = self.buffer.data().get(base_offset..) else {
            return Ok(values);
        };

        let value_size = components * width;
        if self.identity_mapping
            && stride == value_size
            && num_points <= self.num_unique_entries
            && data.len() >= total_bytes
        {
            let packed = &data[..total_bytes];
            for (out, chunk) in values.iter_mut().zip(packed.chunks_exact(width)) {
                *out = T::from_le_slice(chunk);
            }
            return Ok(values);
        }

        let readable = match stride {
            0 => self.num_unique_entries,
            stride => self.num_unique_entries.min(usize::MAX / stride),
        };
        for (point, out) in values.chunks_exact_mut(components).enumerate() {
            let Ok(point_u32) = u32::try_from(point) else {
                break;
            };
            let value_index = self.mapped_index(PointIndex(point_u32)).0 as usize;
            if value_index >= readable {
                continue;
            }
            let Some(rest) = data.get(value_index * stride..) else {
                continue;
            };
            if let Some(run) = rest.get(..value_size) {
                for (slot, chunk) in out.iter_mut().zip(run.chunks_exact(width)) {
                    *slot = T::from_le_slice(chunk);
                }
            } else {
                for (slot, chunk) in out.iter_mut().zip(rest.chunks_exact(width)) {
                    *slot = T::from_le_slice(chunk);
                }
            }
        }
        Ok(values)
    }

    /// Reads the stored numeric values in point order, following the attribute map.
    ///
    /// A missing, out-of-range, or truncated value returns an error identifying
    /// the point. Use [`Self::read_values`] to fill missing components with zero.
    ///
    /// # Errors
    ///
    /// Also returns an error for a type mismatch, an invalid layout, an
    /// unrepresentable output length, or an allocation failure.
    pub fn read_values_strict<T: AttributeScalar>(
        &self,
        num_points: usize,
    ) -> Result<Vec<T>, DracoError> {
        let total_scalars = self.read_scalar_count::<T>(num_points)?;
        let value_size = i64::from(self.num_components()) * T::BYTE_WIDTH as i64;
        if value_size == 0 || self.byte_stride() < value_size || self.byte_offset() < 0 {
            return Err(DracoError::invalid_parameter(
                "Invalid attribute value layout",
            ));
        }
        let point_count = u32::try_from(num_points).map_err(|_| {
            DracoError::invalid_parameter("Attribute point count exceeds the index range")
        })?;
        let mut values = Vec::new();
        values.try_reserve_exact(total_scalars).map_err(|_| {
            DracoError::general("Failed to allocate PointAttribute read_values buffer")
        })?;
        for point in 0..point_count {
            let bytes = self.value_bytes(PointIndex(point)).ok_or_else(|| {
                DracoError::invalid_parameter(format!(
                    "Attribute value for point {point} is missing, out of range, or truncated"
                ))
            })?;
            values.extend(bytes.chunks_exact(T::BYTE_WIDTH).map(T::from_le_slice));
        }
        Ok(values)
    }

    fn read_scalar_count<T: AttributeScalar>(
        &self,
        num_points: usize,
    ) -> Result<usize, DracoError> {
        if self.data_type() != T::DATA_TYPE {
            return Err(DracoError::invalid_parameter(format!(
                "PointAttribute has data type {:?}, cannot read as {:?}",
                self.data_type(),
                T::DATA_TYPE
            )));
        }
        let total_scalars = num_points
            .checked_mul(usize::from(self.num_components()))
            .ok_or_else(|| {
                DracoError::invalid_parameter("PointAttribute read_values length overflow")
            })?;
        if total_scalars > isize::MAX as usize / T::BYTE_WIDTH {
            return Err(DracoError::invalid_parameter(
                "PointAttribute read_values byte size overflow",
            ));
        }
        Ok(total_scalars)
    }

    /// Resizes the unique attribute value storage.
    pub fn resize_unique_entries(&mut self, num_attribute_values: usize) -> Result<(), DracoError> {
        let byte_stride = self.byte_stride() as usize;
        let buffer_size = num_attribute_values
            .checked_mul(byte_stride)
            .ok_or_else(|| {
                DracoError::general("Point attribute buffer size overflow".to_string())
            })?;
        self.buffer.try_resize(buffer_size).map_err(|_| {
            DracoError::general("Failed to allocate point attribute buffer".to_string())
        })?;
        self.num_unique_entries = num_attribute_values;
        if self.identity_mapping {
            self.indices_map.clear();
        }
        Ok(())
    }

    /// Merges values that are bit-identical, and remaps the point map onto
    /// what survives. Returns how many values are left.
    ///
    /// Port of upstream's `PointAttribute::DeduplicateValues`, which every one
    /// of its readers runs before handing a mesh to the encoder. Two vertices
    /// carrying the same position arrive as two values here and as one there,
    /// and the difference is not cosmetic: with the values merged, triangles
    /// that shared only a vertex come to share an edge, so the encoder sees
    /// one connected component where it otherwise sees two.
    ///
    /// Comparison is over the raw bytes, which is upstream's rule and not an
    /// approximation of it: it bit-copies each value into an integer of the
    /// same width before hashing, so `-0.0` and `0.0` are distinct values on
    /// both sides and two `NaN`s merge exactly when their payloads match.
    ///
    /// Upstream's switch stops at 32 bits and refuses anything wider; this one
    /// also takes the 64-bit types. Nothing upstream accepts comes out
    /// differently, and the wider types are ones Draco encodes, so a reader
    /// carrying a PLY `double` property onto a mesh would otherwise fail on a
    /// value it can store. Component counts outside `1..=4` are refused.
    pub(crate) fn deduplicate_values(&mut self) -> Result<usize, DracoError> {
        let stride = match self.data_type() {
            DataType::Int8 | DataType::Uint8 | DataType::Bool => 1,
            DataType::Int16 | DataType::Uint16 => 2,
            DataType::Int32 | DataType::Uint32 | DataType::Float32 => 4,
            DataType::Int64 | DataType::Uint64 | DataType::Float64 => 8,
            other => {
                return Err(DracoError::unsupported_feature(format!(
                    "deduplicating {other:?} attribute values"
                )))
            }
        } * usize::from(self.num_components());
        if !(1..=4).contains(&self.num_components()) {
            return Err(DracoError::unsupported_feature(format!(
                "deduplicating a {}-component attribute",
                self.num_components()
            )));
        }

        let count = self.num_unique_entries;
        let data = self.buffer.data_mut();
        // Everything 32 bits wide fits the narrow key, and hashing it costs
        // half what the wide one does.
        let (value_map, unique) = if stride <= 16 {
            pack_unique_values::<16>(data, count, stride)
        } else {
            pack_unique_values::<32>(data, count, stride)
        };
        if unique == count {
            return Ok(unique);
        }

        if self.identity_mapping {
            // The map was point == value, so the old value count is the point
            // count this attribute has to keep answering for.
            self.set_explicit_mapping(count);
            for (point, value) in value_map.iter().enumerate() {
                self.indices_map[point] = AttributeValueIndex(*value);
            }
        } else {
            for entry in self.indices_map.iter_mut() {
                *entry = value_map
                    .get(entry.0 as usize)
                    .map(|value| AttributeValueIndex(*value))
                    .unwrap_or(INVALID_ATTRIBUTE_VALUE_INDEX);
            }
        }
        // The survivors were packed forward, so the tail is stale bytes. This
        // crate's convention is that the buffer length follows the value count
        // -- `renumbering_shrinks_attribute_size_with_its_buffer` states it --
        // and a consumer reading `buffer().data().len()` gets the wrong answer
        // until the tail is gone. Upstream leaves it, because its accessors go
        // through the count instead.
        self.buffer.resize(unique * stride);
        self.num_unique_entries = unique;
        Ok(unique)
    }

    /// Drops values no point maps to, and remaps the point map onto what is
    /// left. Returns how many values survive.
    ///
    /// Port of upstream's `PointAttribute::RemoveUnusedValues`, which upstream
    /// compiles only into its transcoder and never runs from a reader. Under
    /// identity mapping every value is used by definition, so there is nothing
    /// to do.
    ///
    /// A value nothing points at still costs: the encoder quantizes over the
    /// range of the values it is given, so one stray entry spends bits on
    /// empty space. Measured on a unit triangle carrying an unreferenced
    /// vertex at `1000, 1000, 1000`: same encoded size, and the surviving
    /// coordinates came back as `1.007095` instead of `1.0`.
    pub(crate) fn remove_unused_values(&mut self) -> usize {
        if self.identity_mapping {
            return self.num_unique_entries;
        }
        let mut used = vec![false; self.num_unique_entries];
        let mut num_used = 0usize;
        for value in &self.indices_map {
            let index = value.0 as usize;
            if index < used.len() && !used[index] {
                used[index] = true;
                num_used += 1;
            }
        }
        if num_used == self.num_unique_entries {
            return num_used;
        }

        let stride = usize::from(self.num_components()) * self.data_type().byte_length();
        let mut old_to_new = vec![INVALID_ATTRIBUTE_VALUE_INDEX; self.num_unique_entries];
        let mut next = 0usize;
        {
            let data = self.buffer.data_mut();
            for old in 0..used.len() {
                if !used[old] {
                    continue;
                }
                if old != next && stride > 0 {
                    data.copy_within(old * stride..old * stride + stride, next * stride);
                }
                old_to_new[old] = AttributeValueIndex(next as u32);
                next += 1;
            }
        }
        for entry in self.indices_map.iter_mut() {
            // An entry past the value count is the invalid index, which an
            // attribute with no values maps every point to. It stays what it
            // is: there is no value for it to point at, and the encoder is
            // where that gets reported.
            *entry = old_to_new
                .get(entry.0 as usize)
                .copied()
                .unwrap_or(INVALID_ATTRIBUTE_VALUE_INDEX);
        }
        self.buffer.resize(num_used * stride);
        self.num_unique_entries = num_used;
        num_used
    }

    /// Returns the raw attribute value buffer.
    pub fn buffer(&self) -> &DataBuffer {
        &self.buffer
    }

    /// Returns the mutable raw attribute value buffer.
    pub fn buffer_mut(&mut self) -> &mut DataBuffer {
        &mut self.buffer
    }

    /// Returns the semantic attribute type.
    pub fn attribute_type(&self) -> GeometryAttributeType {
        self.base.attribute_type()
    }

    /// Returns the stable Draco unique id.
    pub fn unique_id(&self) -> u32 {
        self.base.unique_id()
    }

    /// Sets the stable Draco unique id.
    pub fn set_unique_id(&mut self, id: u32) {
        self.base.set_unique_id(id);
    }

    /// Sets the semantic attribute type.
    pub fn set_attribute_type(&mut self, attribute_type: GeometryAttributeType) {
        self.base.set_attribute_type(attribute_type);
    }

    /// Sets the scalar data type.
    pub fn set_data_type(&mut self, data_type: DataType) {
        self.base.set_data_type(data_type);
    }

    /// Sets the number of scalar components per value.
    pub fn set_num_components(&mut self, num_components: u8) {
        self.base.set_num_components(num_components);
    }

    /// Returns whether point ids are used directly as attribute value ids.
    ///
    /// The counterpart of [`set_identity_mapping`](Self::set_identity_mapping)
    /// and [`set_explicit_mapping`](Self::set_explicit_mapping): with identity
    /// mapping, point `i` reads value `i`, so a caller validating the mapping
    /// answers in one comparison rather than a call to
    /// [`mapped_index`](Self::mapped_index) per point.
    pub fn is_mapping_identity(&self) -> bool {
        self.identity_mapping
    }

    /// Takes the value storage and the explicit map out, leaving both empty.
    pub(crate) fn take_storage(&mut self) -> (Vec<u8>, Vec<AttributeValueIndex>) {
        (
            self.buffer.take_storage(),
            std::mem::take(&mut self.indices_map),
        )
    }

    /// Adopts storage taken from another attribute, emptied, when this one
    /// holds none of its own yet.
    ///
    /// The map is emptied rather than kept, so whether the attribute maps
    /// points by identity or explicitly is decided exactly as it was before:
    /// `set_explicit_mapping` grows the map to its size, filled with the
    /// invalid index, as it does on a fresh attribute.
    pub(crate) fn adopt_storage(&mut self, storage: (Vec<u8>, Vec<AttributeValueIndex>)) {
        let (bytes, mut map) = storage;
        if !self.buffer.has_storage() {
            self.buffer.adopt_storage(bytes);
        }
        if self.indices_map.capacity() == 0 {
            map.clear();
            self.indices_map = map;
        }
    }

    /// Uses point ids directly as attribute value ids.
    pub fn set_identity_mapping(&mut self) {
        self.identity_mapping = true;
        self.indices_map.clear();
    }

    /// Allocates an explicit point-to-attribute-value map.
    pub fn set_explicit_mapping(&mut self, num_points: usize) {
        self.identity_mapping = false;
        self.indices_map
            .resize(num_points, INVALID_ATTRIBUTE_VALUE_INDEX);
    }

    /// The explicit point-to-attribute-value map, if one is set.
    ///
    /// `None` under identity mapping. The bulk counterpart of calling
    /// [`mapped_index`](Self::mapped_index) per point, for callers that copy
    /// the map somewhere whole.
    pub fn explicit_mapping(&self) -> Option<&[AttributeValueIndex]> {
        if self.identity_mapping {
            None
        } else {
            Some(&self.indices_map)
        }
    }

    /// Replaces the whole point-to-attribute-value map in one copy.
    ///
    /// The bulk form of [`set_explicit_mapping`](Self::set_explicit_mapping)
    /// followed by one [`try_set_point_map_entry`](Self::try_set_point_map_entry)
    /// per point: a caller that has already assembled the full map hands it
    /// over as a slice copy instead of a fallible call per entry.
    pub fn set_explicit_mapping_from(&mut self, entries: &[AttributeValueIndex]) {
        self.identity_mapping = false;
        self.indices_map.clear();
        self.indices_map.extend_from_slice(entries);
    }

    /// Sets one point-to-attribute-value map entry.
    pub fn set_point_map_entry(
        &mut self,
        point_index: PointIndex,
        entry_index: AttributeValueIndex,
    ) {
        self.try_set_point_map_entry(point_index, entry_index)
            .expect("point map entry must be in range");
    }

    /// Fallibly sets one point-to-attribute-value map entry.
    pub fn try_set_point_map_entry(
        &mut self,
        point_index: PointIndex,
        entry_index: AttributeValueIndex,
    ) -> Result<(), DracoError> {
        if self.identity_mapping {
            return Ok(());
        }
        let Some(slot) = self.indices_map.get_mut(point_index.0 as usize) else {
            return Err(DracoError::general(
                "Point map entry index out of range".to_string(),
            ));
        };
        *slot = entry_index;
        Ok(())
    }

    /// Stores transform metadata associated with this attribute.
    pub fn set_attribute_transform_data(&mut self, data: AttributeTransformData) {
        self.attribute_transform_data = Some(Box::new(data));
    }

    /// Replaces the values with their portable transformed representation,
    /// retaining the semantic type, unique id, and point mapping of this
    /// attribute. The transform parameters travel with the new values so a
    /// caller can apply the inverse transform later.
    #[cfg(feature = "decoder")]
    pub(crate) fn set_transformed_values(
        &mut self,
        mut transformed: PointAttribute,
        transform_data: AttributeTransformData,
    ) {
        let attribute_type = self.attribute_type();
        let unique_id = self.unique_id();
        let num_components = transformed.num_components();
        let data_type = transformed.data_type();
        let byte_stride = i64::from(num_components) * data_type.byte_length() as i64;

        self.base.init(
            attribute_type,
            None,
            num_components,
            data_type,
            false,
            byte_stride,
            0,
        );
        self.base.set_unique_id(unique_id);
        self.buffer = std::mem::take(&mut transformed.buffer);
        self.num_unique_entries = transformed.num_unique_entries;
        if !transformed.identity_mapping {
            self.identity_mapping = false;
            self.indices_map = std::mem::take(&mut transformed.indices_map);
        }
        self.attribute_transform_data = Some(Box::new(transform_data));
    }

    /// Returns transform metadata associated with this attribute, if present.
    pub fn attribute_transform_data(&self) -> Option<&AttributeTransformData> {
        self.attribute_transform_data.as_deref()
    }

    /// Returns the scalar data type.
    pub fn data_type(&self) -> DataType {
        self.base.data_type()
    }

    /// Returns whether integer data should be interpreted as normalized.
    pub fn normalized(&self) -> bool {
        self.base.normalized()
    }

    /// Returns the number of scalar components per value.
    pub fn num_components(&self) -> u8 {
        self.base.num_components()
    }

    /// Returns the byte stride between consecutive values.
    pub fn byte_stride(&self) -> i64 {
        self.base.byte_stride()
    }

    /// Returns the byte offset of the first value in the backing buffer.
    pub fn byte_offset(&self) -> i64 {
        self.base.byte_offset()
    }
}

/// Merges bit-identical values of `stride` bytes among the first `count` in
/// `data`, packing the survivors to the front in arrival order. Returns each
/// old value's new index and how many survive.
///
/// `N` is the hash key's width and must be at least `stride`; the key is
/// inline, so the map allocates nothing per entry.
fn pack_unique_values<const N: usize>(
    data: &mut [u8],
    count: usize,
    stride: usize,
) -> (Vec<u32>, usize) {
    let mut seen: std::collections::HashMap<[u8; N], u32> =
        std::collections::HashMap::with_capacity(count);
    let mut value_map: Vec<u32> = Vec::with_capacity(count);
    let mut unique = 0usize;
    for i in 0..count {
        let at = i * stride;
        let mut key = [0u8; N];
        key[..stride].copy_from_slice(&data[at..at + stride]);
        match seen.entry(key) {
            std::collections::hash_map::Entry::Occupied(entry) => {
                value_map.push(*entry.get());
            }
            std::collections::hash_map::Entry::Vacant(entry) => {
                entry.insert(unique as u32);
                // Survivors are packed forward as they are found, so the
                // buffer needs no second pass and no second allocation.
                data.copy_within(at..at + stride, unique * stride);
                value_map.push(unique as u32);
                unique += 1;
            }
        }
    }
    (value_map, unique)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn float_attribute(components: u8, values: &[f32]) -> PointAttribute {
        let mut attribute = PointAttribute::new();
        attribute.init(
            GeometryAttributeType::Position,
            components,
            DataType::Float32,
            false,
            values.len() / components as usize,
        );
        attribute.buffer_mut().update_f32s_le(0, values);
        attribute
    }

    #[test]
    fn read_f32s_rejects_scalar_count_overflow() {
        let attribute = float_attribute(3, &[1.0, 2.0, 3.0]);
        assert!(attribute.read_f32s(usize::MAX / 2 + 1, 2).is_empty());
    }

    #[test]
    fn read_f32s_rejects_unrepresentable_byte_size() {
        let attribute = float_attribute(1, &[1.0]);
        let too_many = isize::MAX as usize / size_of::<f32>() + 1;
        assert!(attribute.read_f32s(too_many, 1).is_empty());
        for (points, components) in [(too_many, 1), (1, too_many), (usize::MAX, 2)] {
            assert_eq!(
                attribute.try_read_f32s(points, components).unwrap_err(),
                crate::ErrorKind::InvalidParameter
            );
        }
        assert!(attribute.try_read_f32s(0, usize::MAX).unwrap().is_empty());
        assert!(attribute.try_read_f32s(usize::MAX, 0).unwrap().is_empty());
        assert_eq!(attribute.read_f32s(1, 2), [1.0, 0.0]);
    }

    #[test]
    fn take_packed_bytes_hands_over_the_storage() {
        let values = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0];
        let mut attribute = float_attribute(3, &values);
        let expected = attribute.read_packed_bytes(2).expect("read");
        let held = attribute.buffer().data().as_ptr();
        let taken = attribute.take_packed_bytes(2).expect("take");
        assert_eq!(taken, expected);
        assert_eq!(taken.as_ptr(), held, "handed over, not copied");
        assert_eq!(attribute.size(), 0);
        assert!(attribute.buffer().data().is_empty());
        assert!(attribute.is_mapping_identity());
        assert!(attribute.explicit_mapping().is_none());
    }

    #[test]
    fn take_packed_bytes_truncates_to_the_points_asked() {
        let mut attribute = float_attribute(3, &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0]);
        let held = attribute.buffer().data().as_ptr();
        let taken = attribute.take_packed_bytes(1).expect("take");
        assert_eq!(taken.as_ptr(), held, "handed over, not copied");
        let floats: Vec<f32> = taken
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| f32::from_le_bytes(*b))
            .collect();
        assert_eq!(floats, vec![1.0, 2.0, 3.0]);
        assert_eq!(attribute.size(), 0);
    }

    #[test]
    fn take_packed_bytes_clears_explicit_mapping() {
        let mut attribute = float_attribute(1, &[10.0, 20.0]);
        attribute.set_explicit_mapping(3);
        attribute.set_point_map_entry(PointIndex(0), AttributeValueIndex(1));
        attribute.set_point_map_entry(PointIndex(1), AttributeValueIndex(0));
        attribute.set_point_map_entry(PointIndex(2), AttributeValueIndex(1));
        let expected = attribute.read_packed_bytes(3).expect("read");
        assert_eq!(attribute.take_packed_bytes(3).expect("take"), expected);
        assert_eq!(attribute.size(), 0);
        assert!(attribute.buffer().data().is_empty());
        assert!(attribute.is_mapping_identity());
        assert!(attribute.explicit_mapping().is_none());
        assert_eq!(
            attribute.mapped_index(PointIndex(0)),
            AttributeValueIndex(0)
        );
    }

    #[test]
    fn take_packed_bytes_preserves_attribute_on_empty_or_invalid_requests() {
        let mut attribute = float_attribute(3, &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0]);
        attribute.set_explicit_mapping(2);
        attribute.set_point_map_entry(PointIndex(0), AttributeValueIndex(1));
        attribute.set_point_map_entry(PointIndex(1), AttributeValueIndex(0));
        let expected = attribute.read_packed_bytes(2).expect("read");

        let empty = attribute.take_packed_bytes(0).expect("zero points");
        assert!(empty.is_empty());
        assert_eq!(empty.capacity(), 0);
        assert_eq!(attribute.size(), 2);
        assert!(!attribute.is_mapping_identity());
        assert_eq!(attribute.read_packed_bytes(2).expect("read"), expected);

        let too_many = isize::MAX as usize / (3 * size_of::<f32>()) + 1;
        for points in [too_many, usize::MAX] {
            let err = attribute.take_packed_bytes(points).unwrap_err();
            assert_eq!(err.kind(), crate::ErrorKind::InvalidParameter);
        }
        assert_eq!(attribute.size(), 2);
        assert!(!attribute.is_mapping_identity());
        assert_eq!(attribute.read_packed_bytes(2).expect("read"), expected);

        let mut invalid = PointAttribute::new();
        invalid.init(
            GeometryAttributeType::Generic,
            0,
            DataType::Invalid,
            false,
            2,
        );
        invalid.buffer_mut().update(&[1, 2, 3, 4], Some(0));
        let empty = invalid.take_packed_bytes(usize::MAX).expect("zero-width");
        assert!(empty.is_empty());
        assert_eq!(invalid.size(), 2);
        assert_eq!(invalid.buffer().data(), &[1, 2, 3, 4]);
    }

    #[test]
    fn take_packed_bytes_copies_for_offset_or_strided_layout() {
        let mut attribute = PointAttribute::new();
        attribute.base.init(
            GeometryAttributeType::Position,
            None,
            1,
            DataType::Float32,
            false,
            8,
            4,
        );
        attribute.num_unique_entries = 2;
        let mut raw = vec![0u8; 20];
        raw[4..8].copy_from_slice(&1.5f32.to_le_bytes());
        raw[12..16].copy_from_slice(&2.5f32.to_le_bytes());
        attribute.buffer_mut().update(&raw, Some(0));
        let expected = attribute.read_packed_bytes(2).expect("read");
        assert_eq!(attribute.take_packed_bytes(2).expect("take"), expected);
        assert_eq!(attribute.size(), 0);
        assert!(attribute.buffer().data().is_empty());

        // Packed stride with non-zero byte_offset must copy, not take in place.
        let mut offset_packed = PointAttribute::new();
        offset_packed.base.init(
            GeometryAttributeType::Position,
            None,
            1,
            DataType::Float32,
            false,
            4,
            4,
        );
        offset_packed.num_unique_entries = 2;
        let mut raw = vec![0u8; 12];
        raw[4..8].copy_from_slice(&1.5f32.to_le_bytes());
        raw[8..12].copy_from_slice(&2.5f32.to_le_bytes());
        offset_packed.buffer_mut().update(&raw, Some(0));
        let held = offset_packed.buffer().data().as_ptr();
        let expected = offset_packed.read_packed_bytes(2).expect("read");
        let taken = offset_packed.take_packed_bytes(2).expect("take");
        assert_eq!(taken, expected);
        assert_ne!(taken.as_ptr(), held, "offset buffer must be copied");
        assert_eq!(offset_packed.size(), 0);
        assert!(offset_packed.buffer().data().is_empty());
    }

    #[test]
    fn take_packed_bytes_zero_fills_short_buffer_and_empties_storage() {
        let mut attribute = float_attribute(3, &[1.0, 2.0, 3.0]);
        let expected = attribute.read_packed_bytes(2).expect("read");
        assert_eq!(attribute.take_packed_bytes(2).expect("take"), expected);
        assert_eq!(attribute.size(), 0);
        assert!(attribute.buffer().data().is_empty());
        // A second take on the emptied attribute zero-fills cleanly.
        assert_eq!(
            attribute.take_packed_bytes(1).expect("second take"),
            [0; 12]
        );
    }

    /// The packed float path, which is what every WASM reader hits.
    #[test]
    fn read_f32s_reads_packed_floats() {
        let attribute = float_attribute(3, &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0]);
        assert_eq!(
            attribute.read_f32s(2, 3),
            vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0]
        );
    }

    /// Asking for more components than the attribute has pads rather than
    /// shortening the row. A short row would shift every later vertex onto the
    /// wrong values, because the result is addressed by vertex index.
    #[test]
    fn read_f32s_pads_missing_components() {
        let attribute = float_attribute(2, &[1.0, 2.0, 3.0, 4.0]);
        assert_eq!(
            attribute.read_f32s(2, 3),
            vec![1.0, 2.0, 0.0, 3.0, 4.0, 0.0]
        );
    }

    /// Asking for fewer takes the leading components and drops the rest.
    #[test]
    fn read_f32s_truncates_extra_components() {
        let attribute = float_attribute(3, &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0]);
        assert_eq!(attribute.read_f32s(2, 2), vec![1.0, 2.0, 4.0, 5.0]);
    }

    /// A widening type takes the slow path and still comes back as f32.
    #[test]
    fn read_f32s_widens_integer_components() {
        let mut attribute = PointAttribute::new();
        attribute.init(GeometryAttributeType::Color, 2, DataType::Uint8, true, 2);
        attribute.buffer_mut().update(&[1, 2, 250, 255], None);
        assert_eq!(attribute.read_f32s(2, 2), vec![1.0, 2.0, 250.0, 255.0]);
    }

    /// Points beyond what the attribute stores read as zero rather than
    /// panicking or running off the buffer.
    #[test]
    fn read_f32s_zero_fills_points_past_the_end() {
        let attribute = float_attribute(3, &[1.0, 2.0, 3.0]);
        assert_eq!(
            attribute.read_f32s(2, 3),
            vec![1.0, 2.0, 3.0, 0.0, 0.0, 0.0]
        );
    }

    /// A buffer that ends inside a value still yields the components before the
    /// end and zeros after it, which is the component-at-a-time reading the
    /// one-run float path falls back to.
    #[test]
    fn read_f32s_reads_a_cut_value_component_by_component() {
        let mut attribute = float_attribute(3, &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0]);
        attribute.buffer_mut().resize(5 * 4);
        assert_eq!(
            attribute.read_f32s(2, 3),
            vec![1.0, 2.0, 3.0, 4.0, 5.0, 0.0]
        );
    }

    /// A non-identity mapping is followed, so two points sharing one value both
    /// read it. The fast path must not swallow this case.
    #[test]
    fn read_f32s_follows_the_value_mapping() {
        let mut attribute = float_attribute(3, &[7.0, 8.0, 9.0]);
        attribute.set_explicit_mapping(2);
        attribute
            .try_set_point_map_entry(PointIndex(0), AttributeValueIndex(0))
            .unwrap();
        attribute
            .try_set_point_map_entry(PointIndex(1), AttributeValueIndex(0))
            .unwrap();
        assert_eq!(
            attribute.read_f32s(2, 3),
            vec![7.0, 8.0, 9.0, 7.0, 8.0, 9.0]
        );
    }

    #[test]
    fn try_set_point_map_entry_rejects_out_of_range_point() {
        let mut attribute = PointAttribute::new();
        attribute.set_explicit_mapping(1);

        assert!(attribute
            .try_set_point_map_entry(PointIndex(1), AttributeValueIndex(0))
            .is_err());
    }

    #[test]
    fn read_values_supports_all_numeric_types_with_identity_mapping() {
        macro_rules! check_type {
            ($ty:ty, $variant:ident, $vals:expr) => {{
                let expected: Vec<$ty> = $vals.to_vec();
                let mut attr = PointAttribute::new();
                attr.init(
                    GeometryAttributeType::Generic,
                    2,
                    DataType::$variant,
                    false,
                    expected.len() / 2,
                );
                let raw: Vec<u8> = expected.iter().flat_map(|v| v.to_le_bytes()).collect();
                attr.buffer_mut().update(&raw, Some(0));
                assert_eq!(
                    attr.read_values::<$ty>(expected.len() / 2).unwrap(),
                    expected
                );
                assert_eq!(attr.read_packed_bytes(expected.len() / 2).unwrap(), raw);
            }};
        }

        check_type!(i8, Int8, [-128i8, -1, 0, 127]);
        check_type!(u8, Uint8, [0u8, 1, 128, 255]);
        check_type!(i16, Int16, [i16::MIN, -42, 42, i16::MAX]);
        check_type!(u16, Uint16, [0u16, 257, 1024, u16::MAX]);
        check_type!(i32, Int32, [i32::MIN, -100_000, 100_000, i32::MAX]);
        check_type!(u32, Uint32, [0u32, 1_000_000, 0xDEAD_BEEF, u32::MAX]);
        check_type!(i64, Int64, [i64::MIN, -1, 1, i64::MAX]);
        check_type!(u64, Uint64, [0u64, 42, 1 << 50, u64::MAX]);
        check_type!(f32, Float32, [-1.5f32, 0.0, 3.25, 1e12]);
        check_type!(f64, Float64, [-1.5f64, 0.0, 1234.567890123456, 1e100]);
    }

    #[test]
    fn read_values_rejects_mismatched_data_type() {
        let mut attr = PointAttribute::new();
        attr.init(GeometryAttributeType::Color, 3, DataType::Uint8, true, 2);
        let err = attr.read_values::<u16>(2).unwrap_err();
        assert_eq!(err.kind(), crate::ErrorKind::InvalidParameter);
    }

    #[test]
    fn packed_attribute_takes_ownership_and_validates_layout() {
        let bytes = vec![1, 0, 2, 0, 3, 0, 4, 0];
        let storage = bytes.as_ptr();
        let attr = PointAttribute::from_packed_bytes(
            GeometryAttributeType::Generic,
            2,
            DataType::Uint16,
            true,
            2,
            bytes,
        )
        .unwrap();
        assert_eq!(attr.buffer().data().as_ptr(), storage);
        assert_eq!(attr.size(), 2);
        assert!(attr.normalized());
        assert_eq!(attr.byte_stride(), 4);
        assert_eq!(attr.byte_offset(), 0);
        assert_eq!(attr.read_values_strict::<u16>(2).unwrap(), [1, 2, 3, 4]);
        assert!(attr.read_values_strict::<i16>(2).is_err());

        for (semantic, components, data_type, count, byte_count) in [
            (GeometryAttributeType::Invalid, 2, DataType::Uint16, 1, 4),
            (GeometryAttributeType::Generic, 0, DataType::Uint16, 0, 0),
            (GeometryAttributeType::Generic, 2, DataType::Invalid, 0, 0),
            (GeometryAttributeType::Generic, 2, DataType::Uint16, 2, 7),
            (GeometryAttributeType::Generic, 2, DataType::Uint16, 2, 9),
            (
                GeometryAttributeType::Generic,
                2,
                DataType::Uint16,
                usize::MAX,
                0,
            ),
        ] {
            let err = PointAttribute::from_packed_bytes(
                semantic,
                components,
                data_type,
                false,
                count,
                vec![0; byte_count],
            )
            .unwrap_err();
            assert_eq!(err.kind(), crate::ErrorKind::InvalidParameter);
        }

        let empty = PointAttribute::from_packed_bytes(
            GeometryAttributeType::Generic,
            1,
            DataType::Uint8,
            false,
            0,
            Vec::new(),
        )
        .unwrap();
        assert!(empty.read_values_strict::<u8>(0).unwrap().is_empty());
        assert!(empty.read_values_strict::<u8>(1).is_err());
    }

    #[test]
    fn value_bytes_and_readers_follow_explicit_mapping_stride_and_offset() {
        // Interleaved buffer: 4 leading pad bytes, then two entries with stride 8:
        // entry 0: [10u16, 20u16] + 4 pad bytes
        // entry 1: [30u16, 40u16] + 4 pad bytes
        let mut attr = PointAttribute::new();
        attr.base.init(
            GeometryAttributeType::Generic,
            None,
            2,
            DataType::Uint16,
            false,
            8,
            4,
        );
        attr.num_unique_entries = 2;
        let mut buf = vec![0xAAu8; 4 + 2 * 8];
        buf[4..6].copy_from_slice(&10u16.to_le_bytes());
        buf[6..8].copy_from_slice(&20u16.to_le_bytes());
        buf[12..14].copy_from_slice(&30u16.to_le_bytes());
        buf[14..16].copy_from_slice(&40u16.to_le_bytes());
        attr.buffer_mut().update(&buf, Some(0));

        // Explicit mapping: point 0 -> entry 1, point 1 -> entry 0, point 2 -> invalid.
        attr.set_explicit_mapping_from(&[
            AttributeValueIndex(1),
            AttributeValueIndex(0),
            INVALID_ATTRIBUTE_VALUE_INDEX,
        ]);

        assert_eq!(attr.byte_offset(), 4);
        assert_eq!(attr.value_bytes(PointIndex(0)), Some(&[30, 0, 40, 0][..]));
        assert_eq!(attr.value_bytes(PointIndex(1)), Some(&[10, 0, 20, 0][..]));
        assert_eq!(attr.value_bytes(PointIndex(2)), None);
        assert_eq!(attr.value_bytes(PointIndex(99)), None);

        assert_eq!(attr.read_values_strict::<u16>(2).unwrap(), [30, 40, 10, 20]);
        let err = attr.read_values_strict::<u16>(3).unwrap_err();
        assert!(err.message().contains("point 2"));

        assert_eq!(
            attr.read_values::<u16>(3).unwrap(),
            vec![30, 40, 10, 20, 0, 0]
        );
        assert_eq!(
            attr.read_packed_bytes(3).unwrap(),
            vec![30, 0, 40, 0, 10, 0, 20, 0, 0, 0, 0, 0]
        );
        assert_eq!(attr.read_f32s(3, 2), vec![30.0, 40.0, 10.0, 20.0, 0.0, 0.0]);
    }

    #[test]
    fn readers_handle_short_and_cut_buffers_without_panicking() {
        let mut attr = PointAttribute::new();
        attr.init(GeometryAttributeType::Generic, 3, DataType::Int16, false, 2);
        let vals: [i16; 6] = [1, -2, 3, 4, -5, 6];
        let raw: Vec<u8> = vals.iter().flat_map(|v| v.to_le_bytes()).collect();
        attr.buffer_mut().update(&raw, Some(0));
        // Cut inside entry 1: keep component 0 (2 bytes) + 1 half-byte of component 1.
        attr.buffer_mut().resize(3 * 2 + 3);

        assert_eq!(attr.value_bytes(PointIndex(0)), Some(&raw[0..6]));
        assert_eq!(attr.value_bytes(PointIndex(1)), None);
        let err = attr.read_values_strict::<i16>(2).unwrap_err();
        assert!(err.message().contains("point 1"));
        assert_eq!(attr.read_values::<i16>(2).unwrap(), vec![1, -2, 3, 4, 0, 0]);
        let mut expected_packed = vec![0u8; 12];
        expected_packed[0..8].copy_from_slice(&raw[0..8]);
        assert_eq!(attr.read_packed_bytes(2).unwrap(), expected_packed);
    }

    #[test]
    fn readers_do_not_read_past_num_unique_entries_on_oversized_buffer() {
        let mut attr = PointAttribute::new();
        attr.init(
            GeometryAttributeType::Generic,
            2,
            DataType::Uint16,
            false,
            1,
        );
        attr.buffer_mut().update(&[1, 0, 2, 0, 9, 0, 9, 0], Some(0));
        assert!(attr.read_values_strict::<u16>(2).is_err());
        assert_eq!(attr.read_values::<u16>(2).unwrap(), vec![1, 2, 0, 0]);
        assert_eq!(
            attr.read_packed_bytes(2).unwrap(),
            vec![1, 0, 2, 0, 0, 0, 0, 0]
        );
        assert_eq!(attr.read_f32s(2, 2), vec![1.0, 2.0, 0.0, 0.0]);
    }

    #[test]
    fn readers_reject_overflowing_allocation_sizes_without_panicking() {
        let mut attr = PointAttribute::new();
        attr.init(
            GeometryAttributeType::Generic,
            1,
            DataType::Uint16,
            false,
            1,
        );
        let huge = isize::MAX as usize / 2 + 1;
        assert_eq!(
            attr.read_values::<u16>(huge).unwrap_err().kind(),
            crate::ErrorKind::InvalidParameter
        );
        assert_eq!(
            attr.read_packed_bytes(huge).unwrap_err().kind(),
            crate::ErrorKind::InvalidParameter
        );
        assert_eq!(
            attr.read_values::<u16>(usize::MAX).unwrap_err().kind(),
            crate::ErrorKind::InvalidParameter
        );
        assert_eq!(
            attr.read_packed_bytes(usize::MAX).unwrap_err().kind(),
            crate::ErrorKind::InvalidParameter
        );
    }
}
