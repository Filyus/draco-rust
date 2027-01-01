//! WebAssembly glTF scene and geometry API with optional writing.

use std::collections::BTreeMap;

#[cfg(feature = "accessors")]
use draco_gltf::AccessorData;
use draco_gltf::{
    parse_with_options, Document, DracoDecodeOptions, ExtensionRegistry, Import, OutputFormat,
    ResourceLimits, ResourceResolver, ValidationProfile,
};
#[cfg(feature = "read")]
use draco_gltf::{ComponentType, PackedAttribute, PackedIndices, PrimitiveIndex, PrimitiveMode};
#[cfg(feature = "draco-encode")]
use draco_gltf::{
    CompressionMode, CompressionOptions, GaussianSplatQuantization, GeometryEncoding, MeshIndex,
    PositionQuantizationGrid, QuantizationBits, ShCoefficientQuantization, ShQuantization,
};
use js_sys::{Object, Reflect, Uint8Array};
use wasm_bindgen::prelude::*;

/// Stateful glTF asset backed by one lossless document and resource store.
#[wasm_bindgen]
pub struct GltfAsset {
    import: Import,
    resolver: BrowserResourceResolver,
}

/// Materialized primitive geometry with contiguous byte buffers.
#[cfg(feature = "read")]
#[wasm_bindgen]
pub struct PackedGeometry {
    mode: PrimitiveMode,
    attributes: Vec<PackedAttribute>,
    indices: Option<PackedIndices>,
}

/// One materialized glTF accessor with tightly packed owned bytes.
#[cfg(feature = "accessors")]
#[wasm_bindgen]
pub struct PackedAccessor {
    inner: AccessorData,
}

/// Options for writing packed geometry.
#[cfg(feature = "write")]
#[wasm_bindgen]
pub struct GeometryWriteOptions {
    inner: draco_gltf::GeometryWriteOptions,
}

/// JSON glTF output plus its companion resources.
#[cfg(feature = "write")]
#[wasm_bindgen]
pub struct GltfBundle {
    inner: draco_gltf::GltfOutput,
}

/// A serialized container and the extensions it carried on trust.
#[wasm_bindgen]
pub struct GlbExport {
    inner: draco_gltf::ExportOutput,
}

#[wasm_bindgen]
impl GlbExport {
    /// The GLB container.
    pub fn bytes(&self) -> Vec<u8> {
        self.inner.bytes.clone()
    }

    /// Extensions merged into one BIN chunk without knowing whether they
    /// address a buffer directly, in first-seen order.
    #[wasm_bindgen(js_name = unverifiedExtensions)]
    pub fn unverified_extensions(&self) -> Vec<String> {
        self.inner.unverified_extensions.clone()
    }

    /// Extra chunks of the source GLB written at another index, flattened
    /// as `[from, to, from, to, ...]`.
    #[wasm_bindgen(js_name = movedGlbChunks)]
    pub fn moved_glb_chunks(&self) -> Vec<u32> {
        let index = |value: usize| u32::try_from(value).unwrap_or(u32::MAX);
        self.inner
            .moved_glb_chunks
            .iter()
            .flat_map(|&(from, to)| [index(from), index(to)])
            .collect()
    }
}

#[derive(Clone, Default)]
struct BrowserResourceResolver(BTreeMap<String, Vec<u8>>);

impl ResourceResolver for BrowserResourceResolver {
    fn resolve(&self, uri: &str) -> Result<Vec<u8>, draco_gltf::GltfError> {
        self.0
            .get(uri)
            .cloned()
            .ok_or_else(|| draco_gltf::GltfError::ExternalResourceDenied(uri.into()))
    }
}

fn wasm_error(error: impl std::fmt::Display) -> JsValue {
    JsValue::from_str(&error.to_string())
}

fn option_property(object: &Object, name: &str) -> Result<Option<JsValue>, JsValue> {
    let value = Reflect::get(object, &JsValue::from_str(name))?;
    Ok((!value.is_undefined()).then_some(value))
}

fn option_u64(object: &Object, name: &str) -> Result<Option<u64>, JsValue> {
    let Some(value) = option_property(object, name)? else {
        return Ok(None);
    };
    let Some(number) = value.as_f64() else {
        return Err(JsValue::from_str(&format!(
            "{name} must be a safe non-negative integer"
        )));
    };
    if !number.is_finite()
        || number.fract() != 0.0
        || !(0.0..=9_007_199_254_740_991.0).contains(&number)
    {
        return Err(JsValue::from_str(&format!(
            "{name} must be a safe non-negative integer"
        )));
    }
    Ok(Some(number as u64))
}

fn decode_options_from_js(value: Option<Object>) -> Result<DracoDecodeOptions, JsValue> {
    let Some(object) = value else {
        return Ok(DracoDecodeOptions::default());
    };
    let mut options = DracoDecodeOptions::default();
    let mut limits = options.limits;
    if let Some(value) = option_u64(&object, "max_points")? {
        limits.max_points = value;
    }
    if let Some(value) = option_u64(&object, "max_faces")? {
        limits.max_faces = value;
    }
    if let Some(value) = option_u64(&object, "max_decoded_bytes")? {
        limits.max_decoded_bytes = value;
    }
    options.limits = limits;
    if let Some(value) = option_u64(&object, "threads")? {
        options.threads = i32::try_from(value)
            .map_err(|_| JsValue::from_str("threads must fit in a non-negative 32-bit integer"))?;
    }
    Ok(options)
}

#[cfg(feature = "draco-encode")]
fn option_bool(object: &Object, name: &str) -> Result<Option<bool>, JsValue> {
    let Some(value) = option_property(object, name)? else {
        return Ok(None);
    };
    value
        .as_bool()
        .map(Some)
        .ok_or_else(|| JsValue::from_str(&format!("{name} must be a boolean")))
}

#[cfg(feature = "draco-encode")]
fn option_u8(object: &Object, name: &str) -> Result<Option<u8>, JsValue> {
    option_u64(object, name)?
        .map(|value| {
            u8::try_from(value)
                .map_err(|_| JsValue::from_str(&format!("{name} must fit in an unsigned byte")))
        })
        .transpose()
}

#[cfg(feature = "draco-encode")]
fn option_i32(object: &Object, name: &str) -> Result<Option<i32>, JsValue> {
    option_u64(object, name)?
        .map(|value| {
            i32::try_from(value).map_err(|_| {
                JsValue::from_str(&format!("{name} must fit in a non-negative 32-bit integer"))
            })
        })
        .transpose()
}

#[cfg(feature = "draco-encode")]
fn position_grid_from_js(value: JsValue) -> Result<Option<PositionQuantizationGrid>, JsValue> {
    if value.is_null() {
        return Ok(None);
    }
    let (origin, range) = grid_from_js(value, "position_quantization_grid")?;
    Ok(Some(PositionQuantizationGrid { origin, range }))
}

#[cfg(feature = "draco-encode")]
fn grid_from_js(value: JsValue, name: &str) -> Result<([f32; 3], f32), JsValue> {
    if !value.is_object() {
        return Err(wasm_error(format_args!("{name} must be a grid object")));
    }
    let object = Object::from(value);
    let origin = Reflect::get(&object, &JsValue::from_str("origin"))?;
    if !origin.is_object() {
        return Err(wasm_error(format_args!(
            "{name}.origin must be a three-item array"
        )));
    }
    let origin = js_sys::Array::from(&origin);
    if origin.length() != 3 {
        return Err(wasm_error(format_args!(
            "{name}.origin must contain three numbers"
        )));
    }
    let mut components = [0.0; 3];
    for (index, value) in origin.iter().enumerate() {
        let Some(number) = value.as_f64() else {
            return Err(wasm_error(format_args!(
                "{name}.origin must contain three numbers"
            )));
        };
        components[index] = number as f32;
    }
    let range = Reflect::get(&object, &JsValue::from_str("range"))?
        .as_f64()
        .map(|value| value as f32)
        .ok_or_else(|| wasm_error(format_args!("{name}.range must be a number")))?;
    Ok((components, range))
}

#[cfg(feature = "draco-encode")]
fn sh_coefficient_from_js(value: JsValue) -> Result<Option<ShCoefficientQuantization>, JsValue> {
    if value.is_null() || value.is_undefined() {
        return Ok(None);
    }
    if value.as_string().as_deref() == Some("preserve") {
        return Ok(Some(ShCoefficientQuantization::Preserve));
    }
    if let Some(bits) = value.as_f64() {
        if bits.fract() == 0.0 && (1.0..=30.0).contains(&bits) {
            return Ok(Some(ShCoefficientQuantization::Bits(bits as u8)));
        }
        return Err(JsValue::from_str(
            "SH quantization bits must be an integer in 1..=30",
        ));
    }
    Err(JsValue::from_str("expected an SH bit count or 'preserve'"))
}

#[cfg(feature = "draco-encode")]
fn sh_quantization_from_js(value: JsValue) -> Result<Option<ShQuantization>, JsValue> {
    if !value.is_object() || value.is_null() || js_sys::Array::is_array(&value) {
        return sh_coefficient_from_js(value).map(|rule| rule.map(ShQuantization::from));
    }
    let grid = Object::from(value);
    let bits = option_u8(&grid, "bits")?
        .filter(|bits| (1..=30).contains(bits))
        .ok_or_else(|| JsValue::from_str("SH grid requires bits in 1..=30"))?;
    if let Some(value) = option_property(&grid, "max_abs")? {
        if option_property(&grid, "origin")?.is_some() || option_property(&grid, "range")?.is_some()
        {
            return Err(JsValue::from_str(
                "SH grid max_abs cannot be combined with origin or range",
            ));
        }
        let max_abs = value
            .as_f64()
            .map(|value| value as f32)
            .filter(|&value| value.is_finite() && value > 0.0)
            .ok_or_else(|| {
                JsValue::from_str("SH grid max_abs must be finite and positive in Float32")
            })?;
        if bits < 2 {
            return Err(JsValue::from_str(
                "SH grid centered on zero requires at least 2 bits",
            ));
        }
        return Ok(Some(ShQuantization::CenteredOnZero { bits, max_abs }));
    }
    let (origin, range) = grid_from_js(grid.into(), "SH grid")?;
    Ok(Some(ShQuantization::Grid {
        bits,
        origin,
        range,
    }))
}

#[cfg(feature = "draco-encode")]
fn splat_quantization_from_js(value: JsValue) -> Result<GaussianSplatQuantization, JsValue> {
    if !value.is_object() || js_sys::Array::is_array(&value) {
        return Err(JsValue::from_str(
            "gaussian_splat_quantization must be an object",
        ));
    }
    let object = Object::from(value);
    let mut options = GaussianSplatQuantization::default();
    for name in Object::keys(&object).iter() {
        let name = name.as_string().unwrap_or_default();
        match name.as_str() {
            "rotation_bits" | "scale_bits" | "opacity_bits" => {
                let bits = option_u8(&object, &name)?;
                if bits.is_some_and(|bits| !(1..=30).contains(&bits)) {
                    return Err(wasm_error(format_args!("{name} must be in 1..=30")));
                }
                match name.as_str() {
                    "rotation_bits" => options.rotation_bits = bits,
                    "scale_bits" => options.scale_bits = bits,
                    _ => options.opacity_bits = bits,
                }
            }
            "sh_degrees" => {
                let value = Reflect::get(&object, &name.into())?;
                if !js_sys::Array::is_array(&value) {
                    return Err(JsValue::from_str("sh_degrees must be an array"));
                }
                let degrees = js_sys::Array::from(&value);
                if degrees.length() > 4 {
                    return Err(JsValue::from_str(
                        "sh_degrees accepts only degrees 0 through 3",
                    ));
                }
                for (slot, rule) in options.sh_degrees.iter_mut().zip(degrees.iter()) {
                    *slot = sh_quantization_from_js(rule)?;
                }
            }
            "sh_coefficients" => {
                let value = Reflect::get(&object, &name.into())?;
                if !value.is_object() || js_sys::Array::is_array(&value) {
                    return Err(JsValue::from_str(
                        "sh_coefficients must be an object keyed by glTF semantic",
                    ));
                }
                for entry in Object::entries(&Object::from(value)).iter() {
                    let pair = js_sys::Array::from(&entry);
                    let semantic = pair.get(0).as_string().unwrap_or_default();
                    options
                        .set_sh_coefficient(&semantic, sh_coefficient_from_js(pair.get(1))?)
                        .map_err(wasm_error)?;
                }
            }
            _ => {
                return Err(wasm_error(format_args!(
                    "unknown Gaussian splat quantization option {name}"
                )))
            }
        }
    }
    Ok(options)
}

#[cfg(feature = "draco-encode")]
fn apply_compression_options(
    options: &mut CompressionOptions,
    value: Option<Object>,
    allow_mode: bool,
) -> Result<(), JsValue> {
    let Some(object) = value else {
        return Ok(());
    };
    if let Some(value) = option_u8(&object, "encoding_speed")? {
        options.encoding_speed = value;
    }
    if let Some(value) = option_u8(&object, "decoding_speed")? {
        options.decoding_speed = value;
    }
    for (name, option) in [
        ("position_bits", &mut options.quantization.position),
        ("normal_bits", &mut options.quantization.normal),
        ("texcoord_bits", &mut options.quantization.tex_coord),
        ("color_bits", &mut options.quantization.color),
        ("generic_bits", &mut options.quantization.generic),
    ] {
        if let Some(value) = option_u8(&object, name)? {
            *option = (value > 0).then_some(value);
        }
    }
    if let Some(value) = option_i32(&object, "encoding_method")? {
        options.encoding_method = value;
    }
    if let Some(value) = option_property(&object, "fallback")? {
        if !allow_mode {
            return Err(JsValue::from_str(
                "fallback is set by the useDraco fallback argument",
            ));
        }
        options.mode = if value
            .as_bool()
            .ok_or_else(|| JsValue::from_str("fallback must be a boolean"))?
        {
            CompressionMode::Fallback
        } else {
            CompressionMode::DracoOnly
        };
    }
    if let Some(value) = option_property(&object, "max_output_bytes")? {
        options.max_output_bytes = if value.is_null() {
            None
        } else {
            let Some(value) = value.as_f64() else {
                return Err(JsValue::from_str(
                    "max_output_bytes must be a safe non-negative integer or null",
                ));
            };
            if !value.is_finite()
                || value.fract() != 0.0
                || !(0.0..=9_007_199_254_740_991.0).contains(&value)
            {
                return Err(JsValue::from_str(
                    "max_output_bytes must be a safe non-negative integer or null",
                ));
            }
            Some(usize::try_from(value as u64).map_err(|_| {
                JsValue::from_str("max_output_bytes exceeds this platform's address space")
            })?)
        };
    }
    if let Some(value) = option_property(&object, "position_quantization_grid")? {
        options.position_quantization_grid = position_grid_from_js(value)?;
    }
    if let Some(value) = option_property(&object, "gaussian_splat_quantization")? {
        options.gaussian_splat_quantization = splat_quantization_from_js(value)?;
    }
    for (name, option) in [
        ("allow_points", &mut options.allow_points),
        ("compress_splats", &mut options.compress_splats),
        ("spatial_point_order", &mut options.spatial_point_order),
        ("point_order_search", &mut options.point_order_search),
        ("prediction_search", &mut options.prediction_search),
    ] {
        if let Some(value) = option_bool(&object, name)? {
            *option = value;
        }
    }
    Ok(())
}

fn profile(name: &str) -> Result<ValidationProfile, JsValue> {
    match name {
        "2.0" => Ok(ValidationProfile::Gltf20),
        "2.1" => Ok(ValidationProfile::Gltf21Draft),
        _ => Err(JsValue::from_str("profile must be \"2.0\" or \"2.1\"")),
    }
}

#[cfg(feature = "read")]
fn component_type(value: u32) -> Result<ComponentType, JsValue> {
    ComponentType::from_gltf(value as u64)
        .ok_or_else(|| JsValue::from_str("unsupported glTF component type"))
}

#[cfg(feature = "read")]
fn primitive_mode(value: u32) -> Result<PrimitiveMode, JsValue> {
    PrimitiveMode::from_gltf(value)
        .ok_or_else(|| JsValue::from_str("primitive mode must be in 0..=6"))
}

fn browser_resources(value: JsValue) -> Result<BrowserResourceResolver, JsValue> {
    if value.is_null() || value.is_undefined() {
        return Ok(BrowserResourceResolver::default());
    }
    let object = Object::from(value);
    let mut resources = BTreeMap::new();
    for key in Object::keys(&object).iter() {
        let name = key
            .as_string()
            .ok_or_else(|| JsValue::from_str("resource key is not a string"))?;
        let value = Reflect::get(&object, &key)
            .map_err(|_| JsValue::from_str("could not read resource value"))?;
        if !value.is_instance_of::<Uint8Array>() {
            return Err(JsValue::from_str(
                "resource values must be Uint8Array instances",
            ));
        }
        resources.insert(name, Uint8Array::new(&value).to_vec());
    }
    Ok(BrowserResourceResolver(resources))
}

#[derive(Default)]
struct AssetSummary {
    success: bool,
    mesh_count: usize,
    primitive_count: usize,
    scene_count: usize,
    uses_draco: bool,
    error: Option<String>,
}

fn asset_summary(document: Document) -> AssetSummary {
    let primitive_count = document
        .meshes()
        .into_iter()
        .map(|mesh| {
            mesh.value()
                .get("primitives")
                .and_then(|value| value.as_array())
                .map_or(0, |values| values.len())
        })
        .sum();
    let uses_draco = document.meshes().into_iter().any(|mesh| {
        mesh.value()
            .get("primitives")
            .and_then(|value| value.as_array())
            .is_some_and(|primitives| {
                primitives.iter().any(|primitive| {
                    primitive
                        .get("extensions")
                        .and_then(|value| value.get("KHR_draco_mesh_compression"))
                        .is_some()
                })
            })
    });
    AssetSummary {
        success: true,
        mesh_count: document.meshes().len(),
        primitive_count,
        scene_count: document.scenes().len(),
        uses_draco,
        error: None,
    }
}

fn summary_to_js(summary: AssetSummary) -> JsValue {
    let object = Object::new();
    let fields = [
        ("success", JsValue::from_bool(summary.success)),
        ("meshCount", JsValue::from_f64(summary.mesh_count as f64)),
        (
            "primitiveCount",
            JsValue::from_f64(summary.primitive_count as f64),
        ),
        ("sceneCount", JsValue::from_f64(summary.scene_count as f64)),
        ("usesDraco", JsValue::from_bool(summary.uses_draco)),
        (
            "error",
            summary
                .error
                .map_or(JsValue::NULL, |error| JsValue::from_str(&error)),
        ),
    ];
    for (key, value) in fields {
        Reflect::set(&object, &JsValue::from_str(key), &value)
            .expect("writing a fresh JavaScript summary object cannot fail");
    }
    object.into()
}

#[cfg(feature = "draco-encode")]
fn compression_report_to_js(report: draco_gltf::CompressionReport, points: bool) -> JsValue {
    let method = match report.encoding_method {
        0 => "sequential".to_string(),
        1 if points => "kd-tree".to_string(),
        1 => "edgebreaker".to_string(),
        other => format!("method {other}"),
    };
    let object = Object::new();
    let fields = [
        (
            "encoded_bytes",
            JsValue::from_f64(report.encoded_bytes as f64),
        ),
        (
            "source_bytes",
            JsValue::from_f64(report.source_bytes as f64),
        ),
        (
            "output_bytes",
            JsValue::from_f64(report.output_bytes as f64),
        ),
        ("method", JsValue::from_str(&method)),
        ("speed", JsValue::from_f64(report.encoding_speed as f64)),
        (
            "prediction_scheme",
            report
                .prediction_scheme
                .map_or(JsValue::NULL, |value| JsValue::from_str(&value)),
        ),
    ];
    for (key, value) in fields {
        Reflect::set(&object, &JsValue::from_str(key), &value)
            .expect("writing a fresh JavaScript compression report cannot fail");
    }
    object.into()
}

#[wasm_bindgen(start)]
pub fn init() {
    #[cfg(feature = "console_error_panic_hook")]
    console_error_panic_hook::set_once();
}

#[wasm_bindgen]
pub fn version() -> String {
    include_str!("../../npm/VERSION").trim_ascii().to_owned()
}

/// Returns the file extensions accepted by this module.
#[wasm_bindgen]
pub fn supported_extensions() -> Vec<String> {
    vec!["gltf".into(), "glb".into()]
}

/// The resource quotas every asset this module opens is read under.
///
/// WASM32 has at most 4 GiB of linear memory, and an allocation that cannot
/// grow it aborts the module where an infallible one is made. Refusing a
/// buffer larger than a quarter of that, or buffers above half of it in all,
/// turns such an input into an error before anything is copied, while
/// leaving room for the input, its decoded geometry and the output.
fn asset_limits() -> ResourceLimits {
    ResourceLimits {
        max_resource_bytes: Some(1 << 30),
        max_total_buffer_bytes: Some(1 << 31),
        ..ResourceLimits::default()
    }
}

/// Inspects JSON glTF or GLB without resolving external resources.
#[wasm_bindgen]
pub fn inspect_gltf(data: &[u8]) -> JsValue {
    let json = if data.len() >= 4 && &data[..4] == b"glTF" {
        match draco_gltf::parse_gltf_container(data) {
            Ok(container) => container.json,
            Err(error) => {
                return summary_to_js(AssetSummary {
                    error: Some(error.to_string()),
                    ..AssetSummary::default()
                })
            }
        }
    } else {
        data
    };
    match Document::from_json_bytes(json).and_then(|document| {
        document.validate(ValidationProfile::Gltf21Draft)?;
        Ok(document)
    }) {
        Ok(document) => summary_to_js(asset_summary(document)),
        Err(error) => summary_to_js(AssetSummary {
            error: Some(error.to_string()),
            ..AssetSummary::default()
        }),
    }
}

#[wasm_bindgen]
impl GltfAsset {
    /// Opens JSON glTF or GLB v2/v3 with embedded or data-URI resources.
    #[wasm_bindgen(constructor)]
    pub fn new(
        data: &[u8],
        validation_profile: &str,
        decode_options: Option<Object>,
    ) -> Result<GltfAsset, JsValue> {
        let decode_options = decode_options_from_js(decode_options)?;
        parse_with_options(
            data,
            None,
            None,
            &asset_limits(),
            &decode_options,
            profile(validation_profile)?,
            &ExtensionRegistry::default(),
        )
        .map(|import| Self {
            import,
            resolver: BrowserResourceResolver::default(),
        })
        .map_err(wasm_error)
    }

    /// Opens a document with an explicit URI-to-`Uint8Array` resource map.
    #[wasm_bindgen(js_name = withResources)]
    pub fn with_resources(
        data: &[u8],
        resources: JsValue,
        validation_profile: &str,
        decode_options: Option<Object>,
    ) -> Result<GltfAsset, JsValue> {
        let resolver = browser_resources(resources)?;
        let decode_options = decode_options_from_js(decode_options)?;
        parse_with_options(
            data,
            None,
            Some(&resolver),
            &asset_limits(),
            &decode_options,
            profile(validation_profile)?,
            &ExtensionRegistry::default(),
        )
        .map(|import| Self { import, resolver })
        .map_err(wasm_error)
    }

    /// Reads an ordinary or Draco-compressed primitive into packed buffers.
    #[cfg(feature = "read")]
    #[wasm_bindgen(js_name = readPrimitive)]
    pub fn read_primitive(&self, mesh: usize, primitive: usize) -> Result<PackedGeometry, JsValue> {
        self.import
            .read_primitive(PrimitiveIndex::new(draco_gltf::MeshIndex(mesh), primitive))
            .map(PackedGeometry::from_inner)
            .map_err(wasm_error)
    }

    /// Reads several primitives at once, in the order given. `pairs` holds a
    /// mesh index and a primitive index for each, one after the other.
    ///
    /// The document is validated once for the call, where `readPrimitive`
    /// validates it on every call, so a scene of many primitives reads much
    /// faster in batches. On a failure this throws the error of the first
    /// primitive that fails, as a `readPrimitive` loop would. Every primitive
    /// returned is held in WASM memory until freed, which is the reason to read
    /// a large scene in batches rather than in one call.
    #[cfg(feature = "read")]
    #[wasm_bindgen(js_name = readPrimitives)]
    pub fn read_primitives(&self, pairs: &[u32]) -> Result<Vec<PackedGeometry>, JsValue> {
        let (pairs, rest) = pairs.as_chunks::<2>();
        if !rest.is_empty() {
            return Err(JsValue::from_str(
                "readPrimitives takes a mesh index and a primitive index for each primitive",
            ));
        }
        let primitives: Vec<_> = pairs
            .iter()
            .map(|&[mesh, primitive]| {
                PrimitiveIndex::new(draco_gltf::MeshIndex(mesh as usize), primitive as usize)
            })
            .collect();
        self.import
            .read_primitives(&primitives)
            .map(|all| all.into_iter().map(PackedGeometry::from_inner).collect())
            .map_err(wasm_error)
    }

    /// Materializes any accessor into tightly packed little-endian bytes.
    ///
    /// Sparse values are applied and interleaved input is deinterleaved. The
    /// returned [`PackedAccessor`] owns its payload, so later document changes
    /// cannot invalidate JavaScript views created from it.
    #[cfg(feature = "accessors")]
    #[wasm_bindgen(js_name = readAccessor)]
    pub fn read_accessor(&self, index: usize) -> Result<PackedAccessor, JsValue> {
        self.import
            .accessor_source()
            .read_accessor(index)
            .map(|inner| PackedAccessor { inner })
            .map_err(wasm_error)
    }

    /// Copies one resolved buffer view while retaining its original layout.
    ///
    /// This is intended for embedded images and extension payloads.
    #[cfg(feature = "raw-resources")]
    #[wasm_bindgen(js_name = bufferViewBytes)]
    pub fn buffer_view_bytes(&self, index: usize) -> Result<Vec<u8>, JsValue> {
        self.import
            .accessor_source()
            .read_buffer_view(index)
            .map_err(wasm_error)
    }

    /// Returns the number of resolved glTF buffers.
    #[cfg(feature = "raw-resources")]
    #[wasm_bindgen(js_name = bufferCount)]
    pub fn buffer_count(&self) -> usize {
        self.import.resources.buffers.len()
    }

    /// Copies one complete resolved glTF buffer into JavaScript.
    ///
    /// This operation can duplicate a large allocation. Prefer a primitive,
    /// accessor, or buffer-view read when a narrower range is sufficient.
    #[cfg(feature = "raw-resources")]
    #[wasm_bindgen(js_name = bufferBytes)]
    pub fn buffer_bytes(&self, index: usize) -> Result<Vec<u8>, JsValue> {
        self.import
            .resources
            .buffers
            .get(index)
            .cloned()
            .ok_or_else(|| JsValue::from_str("buffer index is out of range"))
    }

    /// Returns the number of meshes in the document.
    #[cfg(feature = "read")]
    #[wasm_bindgen(js_name = meshCount)]
    pub fn mesh_count(&self) -> usize {
        self.import.document().meshes().len()
    }

    /// Returns the number of primitives in one mesh.
    #[cfg(feature = "read")]
    #[wasm_bindgen(js_name = primitiveCount)]
    pub fn primitive_count(&self, mesh: usize) -> Result<usize, JsValue> {
        self.import
            .document()
            .mesh(draco_gltf::MeshIndex(mesh))
            .map(|mesh| {
                mesh.value()
                    .get("primitives")
                    .and_then(|value| value.as_array())
                    .map_or(0, |values| values.len())
            })
            .ok_or_else(|| JsValue::from_str("mesh index is out of range"))
    }

    /// Replaces one primitive with packed geometry.
    #[cfg(feature = "write")]
    #[wasm_bindgen(js_name = writePrimitive)]
    pub fn write_primitive(
        &mut self,
        mesh: usize,
        primitive: usize,
        geometry: &PackedGeometry,
        options: &GeometryWriteOptions,
    ) -> Result<(), JsValue> {
        let geometry = geometry.to_inner()?;
        self.import
            .write_primitive(
                PrimitiveIndex::new(draco_gltf::MeshIndex(mesh), primitive),
                &geometry,
                options.inner,
            )
            .map(|_| ())
            .map_err(wasm_error)
    }

    /// Appends packed geometry to one mesh and returns its primitive index.
    #[cfg(feature = "write")]
    #[wasm_bindgen(js_name = pushPrimitive)]
    pub fn push_primitive(
        &mut self,
        mesh: usize,
        geometry: &PackedGeometry,
        options: &GeometryWriteOptions,
    ) -> Result<usize, JsValue> {
        let geometry = geometry.to_inner()?;
        self.import
            .push_primitive(draco_gltf::MeshIndex(mesh), &geometry, options.inner)
            .map(|index| index.primitive)
            .map_err(wasm_error)
    }

    /// Creates a minimal scene from one packed primitive.
    #[cfg(feature = "write")]
    #[wasm_bindgen(js_name = fromGeometry)]
    pub fn from_geometry(
        geometry: &PackedGeometry,
        validation_profile: &str,
        options: &GeometryWriteOptions,
    ) -> Result<GltfAsset, JsValue> {
        let profile = profile(validation_profile)?;
        let geometry = geometry.to_inner()?;
        Import::from_geometry(&geometry, profile, options.inner)
            .map(|import| Self {
                import,
                resolver: BrowserResourceResolver::default(),
            })
            .map_err(wasm_error)
    }

    /// Serializes a JSON glTF bundle with companion resources.
    #[cfg(feature = "write")]
    #[wasm_bindgen(js_name = gltfBundle)]
    pub fn gltf_bundle(&self) -> Result<GltfBundle, JsValue> {
        self.import
            .to_gltf_output()
            .map(|inner| GltfBundle { inner })
            .map_err(wasm_error)
    }

    /// Returns the lossless JSON document. Untouched JSON keeps its source bytes.
    pub fn json(&self) -> Result<Vec<u8>, JsValue> {
        self.import.document().to_json_bytes().map_err(wasm_error)
    }

    /// Returns minified JSON while preserving object order and number lexemes.
    #[wasm_bindgen(js_name = minifiedJson)]
    pub fn minified_json(&self) -> Vec<u8> {
        self.import.document().to_minified_json_bytes()
    }

    /// Serializes a GLB version 2 or 3 container.
    pub fn glb(&self, version: u32) -> Result<Vec<u8>, JsValue> {
        let output = match version {
            2 => OutputFormat::GlbV2,
            3 => OutputFormat::GlbV3,
            _ => return Err(JsValue::from_str("GLB version must be 2 or 3")),
        };
        self.import.to_bytes(output).map_err(wasm_error)
    }

    /// Serializes a GLB version 2 or 3 container like `glb`, and with
    /// `allowUnverifiedExtensions` merges several buffers into one BIN chunk
    /// even past extensions this build does not know, naming them in the
    /// result instead of refusing.
    #[wasm_bindgen(js_name = glbExport)]
    pub fn glb_export(
        &self,
        version: u32,
        allow_unverified_extensions: bool,
    ) -> Result<GlbExport, JsValue> {
        let output = match version {
            2 => OutputFormat::GlbV2,
            3 => OutputFormat::GlbV3,
            _ => return Err(JsValue::from_str("GLB version must be 2 or 3")),
        };
        let mut options = draco_gltf::ExportOptions::default();
        options.allow_unverified_extensions = allow_unverified_extensions;
        self.import
            .to_bytes_with_options(output, &options)
            .map(|inner| GlbExport { inner })
            .map_err(wasm_error)
    }

    /// Drops chunks of the source GLB that hold no buffer -- every one with
    /// `all`, otherwise only those GLB v2 cannot hold -- and returns their
    /// chunk indices. `glb` writes the others back; `.gltf` output refuses
    /// while any remain.
    #[wasm_bindgen(js_name = dropGlbExtraChunks)]
    pub fn drop_glb_extra_chunks(&mut self, all: bool) -> Vec<u32> {
        self.import
            .retain_glb_extra_chunks(|chunk| !all && chunk.fits_glb_v2())
            .iter()
            .map(|chunk| u32::try_from(chunk.index).unwrap_or(u32::MAX))
            .collect()
    }

    /// Strictly validates the asset with the selected glTF profile.
    #[cfg(feature = "strict-validation")]
    pub fn validate(&self, validation_profile: &str) -> Result<(), JsValue> {
        self.import
            .document()
            .validate(profile(validation_profile)?)
            .map_err(wasm_error)
    }

    /// Returns one root-array object as JSON bytes.
    #[wasm_bindgen(js_name = objectJson)]
    pub fn object_json(&self, kind: &str, index: usize) -> Result<Vec<u8>, JsValue> {
        const ROOT_ARRAYS: &[&str] = &[
            "accessors",
            "animations",
            "buffers",
            "bufferViews",
            "cameras",
            "files",
            "images",
            "materials",
            "meshes",
            "nodes",
            "samplers",
            "scenes",
            "shapes",
            "skins",
            "textures",
        ];
        if !ROOT_ARRAYS.contains(&kind) {
            return Err(JsValue::from_str("unsupported glTF root array"));
        }
        self.import
            .document()
            .as_json()
            .get(kind)
            .and_then(|value| value.as_array())
            .and_then(|values| values.get(index))
            .map(|value| value.to_vec())
            .ok_or_else(|| JsValue::from_str("glTF object index is out of range"))
    }

    /// Returns the JSON value a JSON Pointer (RFC 6901) names as bytes, such
    /// as `/nodes/0/translation`, the form `KHR_animation_pointer` names a
    /// property in, or `undefined` when nothing is there. The empty pointer is
    /// the whole document.
    #[wasm_bindgen(js_name = jsonAt)]
    pub fn json_at(&self, pointer: &str) -> Option<Vec<u8>> {
        self.import
            .document()
            .as_json()
            .pointer(pointer)
            .map(|value| value.to_vec())
    }

    /// Explicitly loads one glTF 2.1 `files` entry using the supplied resource map.
    #[wasm_bindgen(js_name = loadAsset)]
    pub fn load_asset(
        &self,
        file: usize,
        validation_profile: &str,
        max_depth: usize,
    ) -> Result<GltfAsset, JsValue> {
        self.import
            .load_asset_with_depth(
                draco_gltf::FileIndex(file),
                &self.resolver,
                &asset_limits(),
                profile(validation_profile)?,
                &ExtensionRegistry::default(),
                max_depth,
            )
            .map(|import| Self {
                import,
                resolver: self.resolver.clone(),
            })
            .map_err(wasm_error)
    }

    /// Returns mesh, scene, primitive, and Draco usage counts.
    pub fn summary(&self) -> JsValue {
        summary_to_js(asset_summary(self.import.document().clone()))
    }

    /// Materializes every Draco primitive atomically into ordinary accessors.
    #[cfg(all(feature = "write", feature = "draco-decode"))]
    pub fn decompress(&mut self) -> Result<(), JsValue> {
        self.import.decompress_in_place().map_err(wasm_error)
    }

    /// Stores one primitive with document-preserving Draco compression.
    ///
    /// A quantization argument of 0 leaves that attribute type in floating
    /// point, which is what this method did for every type before they were
    /// exposed. That is rarely what a caller wants: an unquantized attribute
    /// never reaches Draco's integer coder, so no prediction scheme runs on it
    /// and the encoding speed stops changing its size at all.
    ///
    /// `encoding_method` is appended last, after every argument an existing
    /// caller already passes, so a call written before this parameter existed
    /// keeps compiling: a JavaScript call short of trailing arguments sends
    /// `undefined` for each, which coerces to `0` crossing into this `u8` --
    /// and `0` is "auto", the exact behavior those callers already got.
    #[cfg(feature = "draco-encode")]
    #[wasm_bindgen(js_name = compressPrimitive)]
    #[allow(clippy::too_many_arguments)]
    pub fn compress_primitive(
        &mut self,
        mesh: usize,
        primitive: usize,
        encoding_speed: u8,
        decoding_speed: u8,
        position_bits: u8,
        normal_bits: u8,
        texcoord_bits: u8,
        color_bits: u8,
        generic_bits: u8,
        encoding_method: u8,
        options_js: Option<Object>,
    ) -> Result<JsValue, JsValue> {
        let bits = |value: u8| (value > 0).then_some(value);
        let mut options = CompressionOptions::default();
        options.encoding_speed = encoding_speed;
        options.decoding_speed = decoding_speed;
        options.quantization = QuantizationBits {
            position: bits(position_bits),
            normal: bits(normal_bits),
            tex_coord: bits(texcoord_bits),
            color: bits(color_bits),
            generic: bits(generic_bits),
        };
        options.encoding_method = i32::from(encoding_method);
        apply_compression_options(&mut options, options_js, true)?;
        let mesh = MeshIndex(mesh);
        let points = self
            .import
            .document()
            .primitive(mesh, primitive)
            .is_some_and(|source| source.mode() == PrimitiveMode::Points.to_gltf());
        self.import
            .compress_primitive(mesh, primitive, options)
            .map(|report| compression_report_to_js(report, points))
            .map_err(wasm_error)
    }
}

#[cfg(feature = "accessors")]
#[wasm_bindgen]
impl PackedAccessor {
    /// Returns the number of accessor elements.
    pub fn count(&self) -> usize {
        self.inner.count
    }

    /// Returns the original glTF shape (`SCALAR`, `VEC*`, or `MAT*`).
    #[wasm_bindgen(js_name = accessorType)]
    pub fn accessor_type(&self) -> String {
        self.inner.accessor_type.clone()
    }

    /// Returns the number of scalar components in one element.
    pub fn components(&self) -> u8 {
        self.inner.components
    }

    /// Returns the original glTF component type code.
    #[wasm_bindgen(js_name = componentType)]
    pub fn component_type(&self) -> u32 {
        self.inner.component_type
    }

    /// Returns whether integer components use normalized interpretation.
    pub fn normalized(&self) -> bool {
        self.inner.normalized
    }

    /// Copies the tightly packed little-endian payload into JavaScript.
    /// Matrix values retain glTF's column-major component order.
    pub fn bytes(&self) -> Vec<u8> {
        self.inner.bytes.clone()
    }
}

#[cfg(feature = "read")]
#[wasm_bindgen]
impl PackedGeometry {
    /// Creates an initially empty packed primitive with the selected topology.
    #[wasm_bindgen(constructor)]
    pub fn new(mode: u32) -> Result<PackedGeometry, JsValue> {
        Ok(Self {
            mode: primitive_mode(mode)?,
            attributes: Vec::new(),
            indices: None,
        })
    }

    /// Adds one tightly packed vertex attribute.
    #[wasm_bindgen(js_name = addAttribute)]
    pub fn add_attribute(
        &mut self,
        semantic: &str,
        count: usize,
        components: u8,
        component_type_code: u32,
        normalized: bool,
        bytes: &[u8],
    ) -> Result<(), JsValue> {
        if self
            .attributes
            .iter()
            .any(|attribute| attribute.semantic() == semantic)
        {
            return Err(JsValue::from_str("attribute semantic already exists"));
        }
        let attribute = PackedAttribute::new(
            semantic,
            count,
            components,
            component_type(component_type_code)?,
            normalized,
            bytes.to_vec(),
        )
        .map_err(wasm_error)?;
        self.attributes.push(attribute);
        Ok(())
    }

    /// Replaces the tightly packed scalar index stream.
    #[wasm_bindgen(js_name = setIndices)]
    pub fn set_indices(
        &mut self,
        count: usize,
        component_type_code: u32,
        bytes: &[u8],
    ) -> Result<(), JsValue> {
        self.indices = Some(
            PackedIndices::new(count, component_type(component_type_code)?, bytes.to_vec())
                .map_err(wasm_error)?,
        );
        Ok(())
    }

    /// Validates this value for glTF 2.0 or the pinned 2.1 profile.
    pub fn validate(&self, validation_profile: &str) -> Result<(), JsValue> {
        let profile = profile(validation_profile)?;
        self.to_inner()?.validate(profile).map_err(wasm_error)
    }

    /// Returns the glTF primitive mode code.
    pub fn mode(&self) -> u32 {
        self.mode.to_gltf()
    }

    #[wasm_bindgen(js_name = attributeCount)]
    pub fn attribute_count(&self) -> usize {
        self.attributes.len()
    }

    #[wasm_bindgen(js_name = attributeSemantic)]
    pub fn attribute_semantic(&self, index: usize) -> Result<String, JsValue> {
        self.attribute(index)
            .map(|attribute| attribute.semantic().to_owned())
    }

    #[wasm_bindgen(js_name = attributeElementCount)]
    pub fn attribute_element_count(&self, index: usize) -> Result<usize, JsValue> {
        self.attribute(index).map(PackedAttribute::count)
    }

    #[wasm_bindgen(js_name = attributeComponents)]
    pub fn attribute_components(&self, index: usize) -> Result<u8, JsValue> {
        self.attribute(index).map(PackedAttribute::components)
    }

    #[wasm_bindgen(js_name = attributeComponentType)]
    pub fn attribute_component_type(&self, index: usize) -> Result<u32, JsValue> {
        self.attribute(index)
            .map(|attribute| attribute.component_type().to_gltf())
    }

    #[wasm_bindgen(js_name = attributeNormalized)]
    pub fn attribute_normalized(&self, index: usize) -> Result<bool, JsValue> {
        self.attribute(index).map(PackedAttribute::normalized)
    }

    /// The attribute's bytes, copied once, straight out of module memory.
    ///
    /// A `Uint8Array` rather than a `Vec<u8>`: returning a vector meant a copy
    /// into a new Rust allocation, then the glue's copy of that into
    /// JavaScript and its free -- two copies and an allocation where the view
    /// needs one copy.
    #[wasm_bindgen(js_name = attributeBytes)]
    pub fn attribute_bytes(&self, index: usize) -> Result<Uint8Array, JsValue> {
        self.attribute(index)
            .map(|attribute| Uint8Array::from(attribute.bytes()))
    }

    /// Which document accessor this attribute was materialized from, or -1.
    ///
    /// Primitives share accessors routinely — a mesh split by material is the
    /// usual case — and the materialized bytes alone cannot say so. Negative
    /// where the source is unknown, which is every attribute of a compressed
    /// primitive: its bytes come from the codec stream, not from the accessor
    /// it names. A plain integer rather than an `Option` or a batch getter
    /// because both cost more glue than the module's size budget can spare.
    #[wasm_bindgen(js_name = attributeSourceAccessor)]
    pub fn attribute_source_accessor(&self, index: usize) -> Result<i32, JsValue> {
        self.attribute(index)
            .map(|attribute| source_accessor_index(attribute.source_accessor()))
    }

    #[wasm_bindgen(js_name = hasIndices)]
    pub fn has_indices(&self) -> bool {
        self.indices.is_some()
    }

    #[wasm_bindgen(js_name = indexCount)]
    pub fn index_count(&self) -> Result<usize, JsValue> {
        self.indices().map(PackedIndices::count)
    }

    #[wasm_bindgen(js_name = indexComponentType)]
    pub fn index_component_type(&self) -> Result<u32, JsValue> {
        self.indices()
            .map(|indices| indices.component_type().to_gltf())
    }

    /// The index bytes, copied once, as [`Self::attribute_bytes`] is.
    #[wasm_bindgen(js_name = indexBytes)]
    pub fn index_bytes(&self) -> Result<Uint8Array, JsValue> {
        self.indices()
            .map(|indices| Uint8Array::from(indices.bytes()))
    }

    /// Which document accessor the index stream came from, or -1.
    #[wasm_bindgen(js_name = indexSourceAccessor)]
    pub fn index_source_accessor(&self) -> Result<i32, JsValue> {
        self.indices()
            .map(|indices| source_accessor_index(indices.source_accessor()))
    }
}

/// Narrow a source accessor index for the JS boundary, or -1 when unknown.
#[cfg(feature = "read")]
fn source_accessor_index(accessor: Option<usize>) -> i32 {
    accessor
        .and_then(|index| i32::try_from(index).ok())
        .unwrap_or(-1)
}

#[cfg(feature = "read")]
impl PackedGeometry {
    fn from_inner(inner: draco_gltf::PackedGeometry) -> Self {
        Self {
            mode: inner.mode(),
            attributes: inner.attributes().to_vec(),
            indices: inner.indices().cloned(),
        }
    }

    fn to_inner(&self) -> Result<draco_gltf::PackedGeometry, JsValue> {
        draco_gltf::PackedGeometry::new(self.mode, self.attributes.clone(), self.indices.clone())
            .map_err(wasm_error)
    }

    fn attribute(&self, index: usize) -> Result<&PackedAttribute, JsValue> {
        self.attributes
            .get(index)
            .ok_or_else(|| JsValue::from_str("attribute index is out of range"))
    }

    fn indices(&self) -> Result<&PackedIndices, JsValue> {
        self.indices
            .as_ref()
            .ok_or_else(|| JsValue::from_str("primitive has no indices"))
    }
}

#[cfg(feature = "write")]
#[wasm_bindgen]
impl GeometryWriteOptions {
    /// Creates raw-accessor write options.
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self {
            inner: draco_gltf::GeometryWriteOptions::default(),
        }
    }

    /// Selects Draco-only or Draco-with-fallback storage.
    #[cfg(feature = "draco-encode")]
    #[wasm_bindgen(js_name = useDraco)]
    pub fn use_draco(
        &mut self,
        encoding_speed: u8,
        decoding_speed: u8,
        fallback: bool,
        options_js: Option<Object>,
    ) -> Result<(), JsValue> {
        let mut options = draco_gltf::CompressionOptions::default();
        options.encoding_speed = encoding_speed;
        options.decoding_speed = decoding_speed;
        options.mode = if fallback {
            draco_gltf::CompressionMode::Fallback
        } else {
            draco_gltf::CompressionMode::DracoOnly
        };
        apply_compression_options(&mut options, options_js, false)?;
        self.inner.encoding = GeometryEncoding::Draco(options);
        Ok(())
    }
}

#[cfg(feature = "write")]
impl Default for GeometryWriteOptions {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(feature = "write")]
#[wasm_bindgen]
impl GltfBundle {
    /// Returns the JSON `.gltf` bytes.
    pub fn json(&self) -> Vec<u8> {
        self.inner.json.clone()
    }

    /// Returns the number of companion resources.
    #[wasm_bindgen(js_name = resourceCount)]
    pub fn resource_count(&self) -> usize {
        self.inner.resources.len()
    }

    /// Returns one companion resource URI.
    #[wasm_bindgen(js_name = resourceUri)]
    pub fn resource_uri(&self, index: usize) -> Result<String, JsValue> {
        self.inner
            .resources
            .get(index)
            .map(|resource| resource.uri.clone())
            .ok_or_else(|| JsValue::from_str("resource index is out of range"))
    }

    /// Returns one companion resource payload.
    #[wasm_bindgen(js_name = resourceBytes)]
    pub fn resource_bytes(&self, index: usize) -> Result<Vec<u8>, JsValue> {
        self.inner
            .resources
            .get(index)
            .map(|resource| resource.bytes.clone())
            .ok_or_else(|| JsValue::from_str("resource index is out of range"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A buffer past the quota is refused before it is allocated: here a
    /// meshopt fallback buffer, which a reader allocates zeroed from its
    /// declared `byteLength` alone.
    #[test]
    fn asset_limits_refuse_a_buffer_past_the_quota() {
        let json = format!(
            r#"{{"asset":{{"version":"2.0"}},"extensionsUsed":["EXT_meshopt_compression"],"extensionsRequired":["EXT_meshopt_compression"],"buffers":[{{"byteLength":{},"extensions":{{"EXT_meshopt_compression":{{"fallback":true}}}}}}]}}"#,
            (1usize << 30) + 1
        );
        let error = parse_with_options(
            json.as_bytes(),
            None,
            None,
            &asset_limits(),
            &draco_gltf::DracoDecodeOptions::default(),
            ValidationProfile::Gltf20,
            &ExtensionRegistry::default(),
        )
        .err()
        .expect("a buffer past the quota is refused");
        assert!(
            error.to_string().contains("meshopt fallback buffer"),
            "{error}"
        );
    }
}
