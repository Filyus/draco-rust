//! PLY reader and writer WASM module.
//!
//! Provides PLY parsing (ASCII and binary) and generation for web applications.
//! The reader and writer are independent: build with `--features read` or
//! `--features write` (both are on by default) to control which half of the API
//! is exported.

use wasm_bindgen::prelude::*;

#[cfg(any(feature = "read", feature = "write"))]
use js_sys::Array;
use js_sys::Object;

// The conversion layer is `wasm-bridge`, shared with the other four modules:
// geometry crosses as typed arrays, and everything read back from JavaScript is
// validated there rather than trusted. See that crate for why it is one copy.
#[cfg(feature = "read")]
use wasm_bridge::{f32_array_to_js, f64_array_to_js, set_string_array, u32_array_to_js};
#[cfg(feature = "write")]
use wasm_bridge::{
    f64_array_from_js, get_field, opt_bool_from_js, opt_string_from_js, opt_u32_from_js,
    optional_f32_array, optional_u8_array, required_f32_array, required_u32_array,
};
use wasm_bridge::{set_bool, set_js, set_opt_string, u8_array_to_js};

/// Initialize panic hook for better error messages in browser console.
#[wasm_bindgen(start)]
pub fn init() {
    #[cfg(feature = "console_error_panic_hook")]
    console_error_panic_hook::set_once();
}

/// The version of the npm packages this module belongs to.
#[wasm_bindgen]
pub fn version() -> String {
    include_str!("../../npm/VERSION").trim_ascii().to_owned()
}

/// Get supported file extensions.
#[wasm_bindgen]
pub fn supported_extensions() -> Vec<String> {
    vec!["ply".to_string()]
}

// ===========================================================================
// Reader
// ===========================================================================

#[cfg(any(feature = "read", feature = "write"))]
use draco_core::draco_types::DataType;
// `GeometryAttributeType` and `Mesh` are shared by both halves.
#[cfg(any(feature = "read", feature = "write"))]
use draco_core::geometry_attribute::GeometryAttributeType;
#[cfg(any(feature = "read", feature = "write"))]
use draco_core::geometry_indices::FaceIndex;
#[cfg(any(feature = "read", feature = "write"))]
use draco_core::mesh::Mesh;
#[cfg(feature = "read")]
use draco_io::ply_reader::PlyReader;

/// Mesh data produced by the PLY reader, for JavaScript interop.
#[cfg(feature = "read")]
pub struct MeshData {
    /// Vertex positions as flat array [x0, y0, z0, x1, y1, z1, ...]
    pub positions: Vec<f32>,
    /// Face indices as flat array (triangles)
    pub indices: Vec<u32>,
    /// Vertex normals (if present)
    pub normals: Vec<f32>,
    /// Vertex colors as flat array [r0, g0, b0, a0, ...] (0-255)
    pub colors: Vec<u8>,
    /// Every vertex property the mesh has no slot for, carried whole.
    pub extras: Vec<PlyExtra>,
}

/// A vertex property with no attribute of its own, carried by name.
///
/// In the shape the rest of the pipeline already moves uninterpreted
/// attributes in -- the one `drc-wasm` reads extras back from -- so a property
/// read here reaches a `.drc` under its own name instead of being reported as
/// lost. A Gaussian splat is the case that matters: everything but its
/// position is one of these, and a PLY route that dropped them turned a splat
/// scene into bare points on the way to any other format.
#[cfg(feature = "read")]
pub struct PlyExtra {
    /// The property's name in the file.
    pub name: String,
    /// The id the reader assigned the attribute.
    pub unique_id: u32,
    /// The component type the file declared.
    pub data_type: DataType,
    /// One value per point.
    pub values: PlyExtraValues,
}

/// A property's values, in the narrowest type that holds them exactly.
///
/// `f32` for a `float` property, which is every property a splat has: its
/// payload is sixty floats a point over millions of points, and widening it to
/// `f64` for the crossing would double the largest thing this module hands
/// over. Everything else crosses as `f64`, which holds every other PLY scalar
/// type exactly -- but is held here in the file's own width, one little-endian
/// value a point, and widened only on its way out, one property at a time. A
/// lidar file carries half a dozen such properties, mostly a byte or two wide,
/// and widening them all at once held eight bytes a point for each, beside the
/// mesh they came from, in a memory that stops at 4 GiB.
#[cfg(feature = "read")]
pub enum PlyExtraValues {
    F32(Vec<f32>),
    Native(Vec<u8>),
}

#[cfg(feature = "read")]
impl PlyExtraValues {
    /// A `Native` property's values widened to `f64`, as they cross.
    fn widened(bytes: &[u8], data_type: DataType) -> Vec<f64> {
        bytes
            .chunks_exact(data_type.byte_length().max(1))
            .map(|value| scalar_as_f64(data_type, value))
            .collect()
    }
}

/// Parse result containing meshes and any warnings/errors.
#[cfg(feature = "read")]
pub struct ParseResult {
    pub success: bool,
    pub meshes: Vec<MeshData>,
    pub error: Option<String>,
    pub warnings: Vec<String>,
    /// PLY header information
    pub header: Option<PlyHeader>,
}

/// PLY header information.
#[cfg(feature = "read")]
#[derive(Clone)]
pub struct PlyHeader {
    pub format: String,
    pub vertex_count: usize,
    pub face_count: usize,
    pub properties: Vec<String>,
}

/// Helper to convert a ParseResult to JsValue.
#[cfg(feature = "read")]
fn parse_result_to_js(result: &ParseResult) -> JsValue {
    let obj = Object::new();
    set_bool(&obj, "success", result.success);
    let meshes = Array::new();
    for mesh in &result.meshes {
        let mesh_obj = Object::new();
        set_js(&mesh_obj, "positions", &f32_array_to_js(&mesh.positions));
        set_js(&mesh_obj, "indices", &u32_array_to_js(&mesh.indices));
        set_js(&mesh_obj, "normals", &f32_array_to_js(&mesh.normals));
        set_js(&mesh_obj, "colors", &u8_array_to_js(&mesh.colors));
        let extras = Array::new();
        for extra in &mesh.extras {
            extras.push(&extra_to_js(extra));
        }
        set_js(&mesh_obj, "extras", &extras.into());
        meshes.push(&mesh_obj.into());
    }
    set_js(&obj, "meshes", &meshes.into());
    set_opt_string(&obj, "error", &result.error);
    set_string_array(&obj, "warnings", &result.warnings);
    match &result.header {
        Some(header) => {
            let header_obj = Object::new();
            set_js(&header_obj, "format", &JsValue::from_str(&header.format));
            set_js(
                &header_obj,
                "vertex_count",
                &JsValue::from_f64(header.vertex_count as f64),
            );
            set_js(
                &header_obj,
                "face_count",
                &JsValue::from_f64(header.face_count as f64),
            );
            set_string_array(&header_obj, "properties", &header.properties);
            set_js(&obj, "header", &header_obj.into());
        }
        None => set_js(&obj, "header", &JsValue::UNDEFINED),
    }
    obj.into()
}

#[cfg(feature = "read")]
fn extra_to_js(extra: &PlyExtra) -> JsValue {
    let obj = Object::new();
    set_js(&obj, "type", &JsValue::from_str("GENERIC"));
    set_js(&obj, "components", &JsValue::from(1u32));
    set_js(
        &obj,
        "dataType",
        &JsValue::from_str(data_type_name(extra.data_type)),
    );
    set_js(&obj, "uniqueId", &JsValue::from(extra.unique_id));
    set_bool(&obj, "normalized", false);
    set_js(&obj, "name", &JsValue::from_str(&extra.name));
    let values = match &extra.values {
        PlyExtraValues::F32(values) => f32_array_to_js(values),
        PlyExtraValues::Native(bytes) => {
            f64_array_to_js(&PlyExtraValues::widened(bytes, extra.data_type))
        }
    };
    set_js(&obj, "values", &values);
    obj.into()
}

/// The component type as the rest of the pipeline spells it.
#[cfg(feature = "read")]
fn data_type_name(data_type: DataType) -> &'static str {
    match data_type {
        DataType::Int8 => "int8",
        DataType::Uint8 => "uint8",
        DataType::Int16 => "int16",
        DataType::Uint16 => "uint16",
        DataType::Int32 => "int32",
        DataType::Uint32 => "uint32",
        DataType::Int64 => "int64",
        DataType::Uint64 => "uint64",
        DataType::Float32 => "float32",
        DataType::Float64 => "float64",
        DataType::Bool => "bool",
        DataType::Invalid => "invalid",
    }
}

/// Parse PLY file content from bytes.
///
/// Bytes rather than a string: PLY is a binary container as often as a text
/// one, and the string entry point that used to sit beside this could only
/// reach the ASCII half. It had no callers left, so it is gone rather than
/// kept as a second way in.
#[cfg(feature = "read")]
#[wasm_bindgen]
pub fn read_ply(data: Vec<u8>) -> JsValue {
    // Catch any panics
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        // Owned, so the core reader takes the file without a copy of it. The
        // text reader is the fallback for an ASCII file the core reader
        // refuses, and the only reason left to keep a second one.
        let header = parse_header_info(&data);
        let text = is_ascii_ply(&data).then(|| data.clone());
        parse_ply_with_core(data).unwrap_or_else(|error| {
            match text.as_deref().map(std::str::from_utf8) {
                Some(Ok(content)) => parse_ply_internal(content),
                _ => ParseResult {
                    success: false,
                    meshes: vec![],
                    error: Some(error),
                    warnings: vec![],
                    header,
                },
            }
        })
    }));

    let result = match result {
        Ok(r) => r,
        Err(e) => {
            let msg = if let Some(s) = e.downcast_ref::<&str>() {
                s.to_string()
            } else if let Some(s) = e.downcast_ref::<String>() {
                s.clone()
            } else {
                "Unknown panic during PLY parsing".to_string()
            };
            ParseResult {
                success: false,
                meshes: vec![],
                error: Some(format!("Internal error: {}", msg)),
                warnings: vec![],
                header: None,
            }
        }
    };

    parse_result_to_js(&result)
}

#[cfg(feature = "read")]
fn parse_ply_with_core(data: Vec<u8>) -> Result<ParseResult, String> {
    let header = parse_header_info(&data);
    // Reported from the same parse as the mesh, so the warnings describe the
    // buffer that produced these meshes. A PLY carrying its payload in
    // properties this reader has no attribute for -- a Gaussian splat is the
    // live example -- parses successfully into bare positions, and without
    // this the caller is told only that it succeeded.
    //
    // Unnamed properties are carried rather than dropped, and the loss report
    // stops naming what is carried. The warnings also describe position
    // conversions whose destination type may not represent every value.
    let (mesh, loss) = PlyReader::from_bytes(data)
        .with_generic_attributes(true)
        .read_mesh_reporting_loss()
        .map_err(|error| error.to_string())?;
    let mesh_data = mesh_to_js_data(&mesh);
    Ok(ParseResult {
        success: true,
        meshes: vec![mesh_data],
        error: None,
        warnings: loss
            .dropped()
            .iter()
            .map(ToString::to_string)
            .chain(loss.position_conversions().iter().map(ToString::to_string))
            .collect(),
        header,
    })
}

#[cfg(feature = "read")]
fn parse_header_info(data: &[u8]) -> Option<PlyHeader> {
    let header_end = data
        .windows(b"end_header".len())
        .position(|window| window == b"end_header")?;
    let text = std::str::from_utf8(&data[..header_end]).ok()?;
    let mut format = String::new();
    let mut vertex_count = 0usize;
    let mut face_count = 0usize;
    let mut properties = Vec::new();
    for line in text.split(['\n', '\r']) {
        let parts: Vec<&str> = line.split_whitespace().collect();
        match parts.as_slice() {
            ["format", value, ..] => format = (*value).to_string(),
            ["element", "vertex", count, ..] => vertex_count = count.parse().unwrap_or(0),
            ["element", "face", count, ..] => face_count = count.parse().unwrap_or(0),
            ["property", "list", _, _, name, ..] => properties.push((*name).to_string()),
            ["property", _, name, ..] => properties.push((*name).to_string()),
            _ => {}
        }
    }
    Some(PlyHeader {
        format,
        vertex_count,
        face_count,
        properties,
    })
}

#[cfg(feature = "read")]
fn is_ascii_ply(data: &[u8]) -> bool {
    data.starts_with(b"ply")
        && parse_header_info(data)
            .map(|header| header.format == "ascii")
            .unwrap_or(false)
}

#[cfg(feature = "read")]
fn mesh_to_js_data(mesh: &Mesh) -> MeshData {
    let positions = read_attribute_as_f32(mesh, GeometryAttributeType::Position, 3);
    let normals = read_attribute_as_f32(mesh, GeometryAttributeType::Normal, 3);
    let colors = read_color_attribute(mesh);
    let mut indices = Vec::with_capacity(mesh.num_faces() * 3);
    for i in 0..mesh.num_faces() {
        let face = mesh.face(FaceIndex(i as u32));
        indices.extend([face[0].0, face[1].0, face[2].0]);
    }
    MeshData {
        positions,
        indices,
        normals,
        colors,
        extras: read_extras(mesh),
    }
}

/// The generic attributes the reader carried, one per property, by name.
#[cfg(feature = "read")]
fn read_extras(mesh: &Mesh) -> Vec<PlyExtra> {
    let points = mesh.num_points();
    let mut extras = Vec::new();
    for id in 0..mesh.num_attributes() {
        let attribute = mesh.attribute(id);
        if attribute.attribute_type() != GeometryAttributeType::Generic {
            continue;
        }
        let Some(name) = mesh
            .attribute_metadata_by_unique_id(attribute.unique_id())
            .and_then(|metadata| metadata.metadata().get_string("name"))
            .map(str::to_string)
        else {
            continue;
        };
        let data_type = attribute.data_type();
        let values = if data_type == DataType::Float32 {
            PlyExtraValues::F32(attribute.read_f32s(points, 1))
        } else {
            let width = data_type.byte_length();
            let stride = attribute.byte_stride() as usize;
            let data = attribute.buffer().data();
            let mut bytes = Vec::with_capacity(points * width);
            for point in 0..points {
                let at = attribute.mapped_index(PointIndex(point as u32)).0 as usize * stride;
                match data.get(at..at + width) {
                    Some(value) => bytes.extend_from_slice(value),
                    None => bytes.resize(bytes.len() + width, 0),
                }
            }
            PlyExtraValues::Native(bytes)
        };
        extras.push(PlyExtra {
            name,
            unique_id: attribute.unique_id(),
            data_type,
            values,
        });
    }
    extras
}

/// One little-endian scalar of the given type, widened to `f64`.
#[cfg(feature = "read")]
fn scalar_as_f64(data_type: DataType, bytes: &[u8]) -> f64 {
    let array = |bytes: &[u8]| -> [u8; 8] {
        let mut out = [0u8; 8];
        out[..bytes.len()].copy_from_slice(bytes);
        out
    };
    let wide = array(bytes);
    match data_type {
        DataType::Float32 => f32::from_le_bytes(wide[..4].try_into().unwrap()) as f64,
        DataType::Float64 => f64::from_le_bytes(wide),
        DataType::Int8 => wide[0] as i8 as f64,
        DataType::Uint8 | DataType::Bool => wide[0] as f64,
        DataType::Int16 => i16::from_le_bytes(wide[..2].try_into().unwrap()) as f64,
        DataType::Uint16 => u16::from_le_bytes(wide[..2].try_into().unwrap()) as f64,
        DataType::Int32 => i32::from_le_bytes(wide[..4].try_into().unwrap()) as f64,
        DataType::Uint32 => u32::from_le_bytes(wide[..4].try_into().unwrap()) as f64,
        DataType::Int64 => i64::from_le_bytes(wide) as f64,
        DataType::Uint64 => u64::from_le_bytes(wide) as f64,
        DataType::Invalid => 0.0,
    }
}

#[cfg(feature = "read")]
fn read_attribute_as_f32(
    mesh: &Mesh,
    attribute_type: GeometryAttributeType,
    components: usize,
) -> Vec<f32> {
    let att_id = mesh.named_attribute_id(attribute_type);
    if att_id < 0 {
        return Vec::new();
    }
    mesh.attribute(att_id)
        .read_f32s(mesh.num_points(), components)
}

#[cfg(feature = "read")]
fn read_color_attribute(mesh: &Mesh) -> Vec<u8> {
    let att_id = mesh.named_attribute_id(GeometryAttributeType::Color);
    if att_id < 0 {
        return Vec::new();
    }
    let att = mesh.attribute(att_id);
    if att.data_type() == DataType::Uint8 {
        return att.buffer().data().to_vec();
    }
    Vec::new()
}

#[cfg(feature = "read")]
#[derive(Debug, Clone)]
#[allow(dead_code)]
struct PlyProperty {
    name: String,
    data_type: String,
    is_list: bool,
    list_count_type: Option<String>,
    list_elem_type: Option<String>,
}

#[cfg(feature = "read")]
fn parse_ply_internal(content: &str) -> ParseResult {
    let mut lines = content.lines().peekable();
    let mut warnings: Vec<String> = Vec::new();

    // Parse header
    let first_line = lines.next().unwrap_or("").trim();
    if first_line != "ply" {
        return ParseResult {
            success: false,
            meshes: vec![],
            error: Some("Invalid PLY file: missing 'ply' header".to_string()),
            warnings: vec![],
            header: None,
        };
    }

    let mut format = String::new();
    let mut vertex_count = 0usize;
    let mut face_count = 0usize;
    let mut vertex_properties: Vec<PlyProperty> = Vec::new();
    let mut face_properties: Vec<PlyProperty> = Vec::new();
    let mut current_element = String::new();
    let mut property_names: Vec<String> = Vec::new();

    // Parse header lines
    for line in lines.by_ref() {
        let line = line.trim();

        if line == "end_header" {
            break;
        }

        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.is_empty() {
            continue;
        }

        match parts[0] {
            "format" if parts.len() >= 2 => {
                format = parts[1].to_string();
            }
            "element" if parts.len() >= 3 => {
                current_element = parts[1].to_string();
                let count: usize = parts[2].parse().unwrap_or(0);
                if current_element == "vertex" {
                    vertex_count = count;
                } else if current_element == "face" {
                    face_count = count;
                }
            }
            "property" if parts.len() >= 3 => {
                let prop = if parts[1] == "list" && parts.len() >= 5 {
                    PlyProperty {
                        name: parts[4].to_string(),
                        data_type: parts[3].to_string(),
                        is_list: true,
                        list_count_type: Some(parts[2].to_string()),
                        list_elem_type: Some(parts[3].to_string()),
                    }
                } else {
                    PlyProperty {
                        name: parts[2].to_string(),
                        data_type: parts[1].to_string(),
                        is_list: false,
                        list_count_type: None,
                        list_elem_type: None,
                    }
                };

                property_names.push(prop.name.clone());

                if current_element == "vertex" {
                    vertex_properties.push(prop);
                } else if current_element == "face" {
                    face_properties.push(prop);
                }
            }
            _ => {}
        }
    }

    if format != "ascii" {
        return ParseResult {
            success: false,
            meshes: vec![],
            error: Some(format!("Binary PLY format '{}' not supported via string parsing. Use parse_ply_bytes for binary files.", format)),
            warnings: vec![],
            header: Some(PlyHeader {
                format,
                vertex_count,
                face_count,
                properties: property_names,
            }),
        };
    }

    // Find property indices
    let x_idx = vertex_properties.iter().position(|p| p.name == "x");
    let y_idx = vertex_properties.iter().position(|p| p.name == "y");
    let z_idx = vertex_properties.iter().position(|p| p.name == "z");
    let nx_idx = vertex_properties.iter().position(|p| p.name == "nx");
    let ny_idx = vertex_properties.iter().position(|p| p.name == "ny");
    let nz_idx = vertex_properties.iter().position(|p| p.name == "nz");
    let r_idx = vertex_properties
        .iter()
        .position(|p| p.name == "red" || p.name == "r");
    let g_idx = vertex_properties
        .iter()
        .position(|p| p.name == "green" || p.name == "g");
    let b_idx = vertex_properties
        .iter()
        .position(|p| p.name == "blue" || p.name == "b");
    let a_idx = vertex_properties
        .iter()
        .position(|p| p.name == "alpha" || p.name == "a");

    let has_positions = x_idx.is_some() && y_idx.is_some() && z_idx.is_some();
    let has_normals = nx_idx.is_some() && ny_idx.is_some() && nz_idx.is_some();
    let has_colors = r_idx.is_some() && g_idx.is_some() && b_idx.is_some();

    if !has_positions {
        return ParseResult {
            success: false,
            meshes: vec![],
            error: Some("PLY file missing position properties (x, y, z)".to_string()),
            warnings: vec![],
            header: Some(PlyHeader {
                format,
                vertex_count,
                face_count,
                properties: property_names,
            }),
        };
    }

    let _ = face_properties; // retained for header fidelity, not used by ASCII path

    let mut positions: Vec<f32> = Vec::with_capacity(vertex_count * 3);
    let mut normals: Vec<f32> = Vec::new();
    let mut colors: Vec<u8> = Vec::new();

    if has_normals {
        normals.reserve(vertex_count * 3);
    }
    if has_colors {
        colors.reserve(vertex_count * 4);
    }

    // Parse vertices
    for i in 0..vertex_count {
        let line = match lines.next() {
            Some(l) => l.trim(),
            None => {
                warnings.push(format!("Unexpected end of file at vertex {}", i));
                break;
            }
        };

        let values: Vec<f32> = line
            .split_whitespace()
            .filter_map(|s| s.parse().ok())
            .collect();

        if let (Some(xi), Some(yi), Some(zi)) = (x_idx, y_idx, z_idx) {
            positions.push(*values.get(xi).unwrap_or(&0.0));
            positions.push(*values.get(yi).unwrap_or(&0.0));
            positions.push(*values.get(zi).unwrap_or(&0.0));
        }

        if has_normals {
            if let (Some(nxi), Some(nyi), Some(nzi)) = (nx_idx, ny_idx, nz_idx) {
                normals.push(*values.get(nxi).unwrap_or(&0.0));
                normals.push(*values.get(nyi).unwrap_or(&0.0));
                normals.push(*values.get(nzi).unwrap_or(&0.0));
            }
        }

        if has_colors {
            if let (Some(ri), Some(gi), Some(bi)) = (r_idx, g_idx, b_idx) {
                colors.push((*values.get(ri).unwrap_or(&255.0)) as u8);
                colors.push((*values.get(gi).unwrap_or(&255.0)) as u8);
                colors.push((*values.get(bi).unwrap_or(&255.0)) as u8);
                if let Some(ai) = a_idx {
                    colors.push((*values.get(ai).unwrap_or(&255.0)) as u8);
                } else {
                    colors.push(255);
                }
            }
        }
    }

    // Parse faces
    let mut indices: Vec<u32> = Vec::with_capacity(face_count * 3);

    for i in 0..face_count {
        let line = match lines.next() {
            Some(l) => l.trim(),
            None => {
                warnings.push(format!("Unexpected end of file at face {}", i));
                break;
            }
        };

        let values: Vec<u32> = line
            .split_whitespace()
            .filter_map(|s| s.parse().ok())
            .collect();

        if values.is_empty() {
            continue;
        }

        let count = values[0] as usize;
        if values.len() < count + 1 {
            warnings.push(format!("Face {} has incomplete indices", i));
            continue;
        }

        // Triangulate (fan triangulation for polygons)
        for j in 1..count - 1 {
            indices.push(values[1]);
            indices.push(values[j + 1]);
            indices.push(values[j + 2]);
        }
    }

    let mesh = MeshData {
        positions,
        indices,
        normals,
        colors,
        // The fallback for ASCII the core reader refused, and it reads the
        // named properties only. Anything else in such a file is not carried.
        extras: Vec::new(),
    };

    ParseResult {
        success: true,
        meshes: vec![mesh],
        error: None,
        warnings,
        header: Some(PlyHeader {
            format,
            vertex_count,
            face_count,
            properties: property_names,
        }),
    }
}

// ===========================================================================
// Writer
// ===========================================================================

#[cfg(feature = "write")]
use draco_core::geometry_attribute::PointAttribute;
#[cfg(any(feature = "read", feature = "write"))]
use draco_core::geometry_indices::PointIndex;
#[cfg(feature = "write")]
use draco_core::metadata::Metadata;
#[cfg(feature = "write")]
use draco_io::{PlyFormat, PlyWriter, Writer};

/// Input mesh data consumed by the PLY writer, from JavaScript.
#[cfg(feature = "write")]
pub struct MeshInput {
    /// Vertex positions as flat array [x0, y0, z0, x1, y1, z1, ...]
    pub positions: Vec<f32>,
    /// Face indices as flat array (triangles)
    pub indices: Vec<u32>,
    /// Vertex normals (optional)
    pub normals: Option<Vec<f32>>,
    /// Vertex colors as [r, g, b, a, ...] 0-255 (optional)
    pub colors: Option<Vec<u8>>,
    /// Per-vertex texture coordinates as [u0, v0, u1, v1, ...] (optional)
    pub uvs: Option<Vec<f32>>,
    /// Attributes to write as vertex properties of their own, by name.
    pub extras: Vec<NamedExtra>,
}

/// An attribute the source carried by name, written back under that name.
///
/// The writing half of `PlyExtra`: what a PLY read carried here, or a Draco
/// payload carried in its attribute metadata, goes out as a property of the
/// same name and type. An attribute that arrived without a name is not one of
/// these -- there is nothing to call it in a header -- and is dropped before
/// it reaches the module.
#[cfg(feature = "write")]
pub struct NamedExtra {
    pub name: String,
    pub data_type: DataType,
    pub components: u8,
    /// One tuple per vertex, `components` long.
    pub values: Vec<f64>,
}

/// The component type the rest of the pipeline names this way.
#[cfg(feature = "write")]
fn data_type_from_name(name: &str) -> Option<DataType> {
    Some(match name {
        "int8" => DataType::Int8,
        "uint8" => DataType::Uint8,
        "int16" => DataType::Int16,
        "uint16" => DataType::Uint16,
        "int32" => DataType::Int32,
        "uint32" => DataType::Uint32,
        "int64" => DataType::Int64,
        "uint64" => DataType::Uint64,
        "float32" => DataType::Float32,
        "float64" => DataType::Float64,
        "bool" => DataType::Bool,
        _ => return None,
    })
}

/// A value in the given component type, little-endian, appended to `out`.
#[cfg(feature = "write")]
fn write_scalar_le(data_type: DataType, value: f64, out: &mut Vec<u8>) {
    match data_type {
        DataType::Float32 => out.extend_from_slice(&(value as f32).to_le_bytes()),
        DataType::Float64 => out.extend_from_slice(&value.to_le_bytes()),
        DataType::Int8 => out.push(value as i8 as u8),
        DataType::Uint8 | DataType::Bool => out.push(value as u8),
        DataType::Int16 => out.extend_from_slice(&(value as i16).to_le_bytes()),
        DataType::Uint16 => out.extend_from_slice(&(value as u16).to_le_bytes()),
        DataType::Int32 => out.extend_from_slice(&(value as i32).to_le_bytes()),
        DataType::Uint32 => out.extend_from_slice(&(value as u32).to_le_bytes()),
        DataType::Int64 => out.extend_from_slice(&(value as i64).to_le_bytes()),
        DataType::Uint64 => out.extend_from_slice(&(value as u64).to_le_bytes()),
        DataType::Invalid => {}
    }
}

/// Export options.
#[cfg(feature = "write")]
#[derive(Default)]
pub struct ExportOptions {
    /// Include normals in output
    pub include_normals: Option<bool>,
    /// Include colors in output
    pub include_colors: Option<bool>,
    /// Include texture coordinates in output
    pub include_uvs: Option<bool>,
    /// Decimal precision for coordinates
    pub precision: Option<u32>,
    /// Output format: "binary_little_endian" (the default),
    /// "binary_big_endian" or "ascii"
    pub format: Option<String>,
}

/// Export result.
#[cfg(feature = "write")]
pub struct ExportResult {
    pub success: bool,
    pub data: Option<String>,
    pub binary_data: Option<Vec<u8>>,
    pub error: Option<String>,
}

/// Writes a mesh, or an array holding one, as PLY.
///
/// The result is `{ success, error, bytes }`, plus `text` for ASCII output:
/// every format's writer returns the file as `bytes`.
#[cfg(feature = "write")]
#[wasm_bindgen]
pub fn write_ply(mesh_js: JsValue, options_js: JsValue) -> JsValue {
    let mesh = match one_mesh(&mesh_js).and_then(|mesh| mesh_input_from_js(&mesh)) {
        Ok(mesh) => mesh,
        Err(error) => {
            return export_result_to_js(&ExportResult {
                success: false,
                data: None,
                binary_data: None,
                error: Some(error),
            });
        }
    };
    let options = export_options_from_js(&options_js);
    export_result_to_js(&create_ply_internal(&mesh, &options))
}

/// The one mesh a single-mesh format takes, given alone or as an array of one.
#[cfg(feature = "write")]
fn one_mesh(value: &JsValue) -> Result<JsValue, String> {
    match value.dyn_ref::<js_sys::Array>() {
        Some(array) if array.length() == 1 => Ok(array.get(0)),
        Some(array) => Err(format!(
            "PLY holds one mesh, and {} were given",
            array.length()
        )),
        None => Ok(value.clone()),
    }
}

#[cfg(feature = "write")]
fn export_result_to_js(result: &ExportResult) -> JsValue {
    let obj = Object::new();
    set_bool(&obj, "success", result.success);
    set_opt_string(&obj, "text", &result.data);
    let bytes = match (&result.binary_data, &result.data) {
        (Some(bytes), _) => u8_array_to_js(bytes),
        (None, Some(text)) => u8_array_to_js(text.as_bytes()),
        (None, None) => JsValue::UNDEFINED,
    };
    set_js(&obj, "bytes", &bytes);
    set_opt_string(&obj, "error", &result.error);
    obj.into()
}

#[cfg(feature = "write")]
fn mesh_input_from_js(value: &JsValue) -> Result<MeshInput, String> {
    Ok(MeshInput {
        positions: required_f32_array(value, "positions")?,
        indices: required_u32_array(value, "indices")?,
        normals: optional_f32_array(value, "normals")?,
        colors: optional_u8_array(value, "colors")?,
        uvs: optional_f32_array(value, "uvs")?,
        extras: named_extras_from_js(value)?,
    })
}

/// The named attributes in `extras`; unnamed ones are left behind.
#[cfg(feature = "write")]
fn named_extras_from_js(value: &JsValue) -> Result<Vec<NamedExtra>, String> {
    let Some(list) =
        get_field(value, "extras").filter(|list| !list.is_undefined() && !list.is_null())
    else {
        return Ok(Vec::new());
    };
    let array = list
        .dyn_ref::<Array>()
        .ok_or_else(|| "extras must be an array".to_string())?;
    let mut out = Vec::new();
    for index in 0..array.length() {
        let item = array.get(index);
        let Some(name) = opt_string_from_js(&item, "name").filter(|name| !name.is_empty()) else {
            continue;
        };
        let type_name = opt_string_from_js(&item, "dataType")
            .ok_or_else(|| format!("extra \"{name}\" must have a dataType"))?;
        let data_type = data_type_from_name(&type_name)
            .ok_or_else(|| format!("extra \"{name}\" has an unknown dataType {type_name}"))?;
        let components = opt_u32_from_js(&item, "components")
            .unwrap_or(1)
            .clamp(1, 255) as u8;
        let values = get_field(&item, "values")
            .ok_or_else(|| format!("extra \"{name}\" must have values"))?;
        out.push(NamedExtra {
            name,
            data_type,
            components,
            values: f64_array_from_js(&values, "values")?,
        });
    }
    Ok(out)
}

#[cfg(feature = "write")]
fn export_options_from_js(value: &JsValue) -> ExportOptions {
    ExportOptions {
        include_normals: opt_bool_from_js(value, "include_normals"),
        include_colors: opt_bool_from_js(value, "include_colors"),
        include_uvs: opt_bool_from_js(value, "include_uvs"),
        precision: opt_u32_from_js(value, "precision"),
        format: opt_string_from_js(value, "format"),
    }
}

#[cfg(feature = "write")]
fn create_ply_internal(mesh: &MeshInput, options: &ExportOptions) -> ExportResult {
    let format = options.format.as_deref().unwrap_or("binary_little_endian");
    let ply_format = match format {
        "ascii" => PlyFormat::Ascii,
        "binary_little_endian" => PlyFormat::BinaryLittleEndian,
        "binary_big_endian" => PlyFormat::BinaryBigEndian,
        other => {
            return ExportResult {
                success: false,
                data: None,
                binary_data: None,
                error: Some(format!("Unsupported PLY format: {}", other)),
            };
        }
    };

    match create_ply_with_core(mesh, options, ply_format) {
        Ok(bytes) => {
            if ply_format == PlyFormat::Ascii {
                match String::from_utf8(bytes) {
                    Ok(data) => ExportResult {
                        success: true,
                        data: Some(data),
                        binary_data: None,
                        error: None,
                    },
                    Err(error) => ExportResult {
                        success: false,
                        data: None,
                        binary_data: None,
                        error: Some(error.to_string()),
                    },
                }
            } else {
                ExportResult {
                    success: true,
                    data: None,
                    binary_data: Some(bytes),
                    error: None,
                }
            }
        }
        Err(error) => ExportResult {
            success: false,
            data: None,
            binary_data: None,
            error: Some(error),
        },
    }
}

#[cfg(feature = "write")]
fn create_ply_with_core(
    input: &MeshInput,
    options: &ExportOptions,
    format: PlyFormat,
) -> Result<Vec<u8>, String> {
    let mesh = mesh_input_to_core_mesh(input, options)?;
    let mut writer = PlyWriter::new()
        .with_format(format)
        .with_generic_attributes(true);
    Writer::add_mesh(&mut writer, &mesh, None).map_err(|error| error.to_string())?;
    writer.write_to_vec().map_err(|error| error.to_string())
}

#[cfg(feature = "write")]
fn mesh_input_to_core_mesh(input: &MeshInput, options: &ExportOptions) -> Result<Mesh, String> {
    if !input.positions.len().is_multiple_of(3) {
        return Err("positions length must be divisible by 3".to_string());
    }
    if !input.indices.len().is_multiple_of(3) {
        return Err("indices length must be divisible by 3".to_string());
    }

    let vertex_count = input.positions.len() / 3;
    let mut mesh = Mesh::new();
    mesh.set_num_points(vertex_count);

    let mut pos_att = PointAttribute::new();
    pos_att.init(
        GeometryAttributeType::Position,
        3,
        DataType::Float32,
        false,
        vertex_count,
    );
    pos_att.buffer_mut().update_f32s_le(0, &input.positions);
    mesh.add_attribute(pos_att);

    if options.include_normals.unwrap_or(true) {
        if let Some(normals) = &input.normals {
            if normals.len() >= vertex_count * 3 {
                let mut normal_att = PointAttribute::new();
                normal_att.init(
                    GeometryAttributeType::Normal,
                    3,
                    DataType::Float32,
                    false,
                    vertex_count,
                );
                normal_att
                    .buffer_mut()
                    .update_f32s_le(0, &normals[..vertex_count * 3]);
                mesh.add_attribute(normal_att);
            }
        }
    }

    if options.include_colors.unwrap_or(true) {
        if let Some(colors) = &input.colors {
            if colors.len() >= vertex_count * 4 {
                let mut color_att = PointAttribute::new();
                color_att.init(
                    GeometryAttributeType::Color,
                    4,
                    DataType::Uint8,
                    true,
                    vertex_count,
                );
                color_att.buffer_mut().write(0, &colors[..vertex_count * 4]);
                mesh.add_attribute(color_att);
            }
        }
    }

    // PLY carries per-vertex `s`/`t`, which is what the writer emits and the
    // reader reads back; the per-corner list some encoders write on the face
    // element is a different thing and is not this.
    if options.include_uvs.unwrap_or(true) {
        if let Some(uvs) = &input.uvs {
            if uvs.len() >= vertex_count * 2 {
                let mut uv_att = PointAttribute::new();
                uv_att.init(
                    GeometryAttributeType::TexCoord,
                    2,
                    DataType::Float32,
                    false,
                    vertex_count,
                );
                uv_att
                    .buffer_mut()
                    .update_f32s_le(0, &uvs[..vertex_count * 2]);
                mesh.add_attribute(uv_att);
            }
        }
    }

    for extra in &input.extras {
        let components = extra.components as usize;
        if extra.values.len() < vertex_count * components {
            return Err(format!(
                "extra \"{}\" has {} values for {vertex_count} vertices of {components}",
                extra.name,
                extra.values.len(),
            ));
        }
        let mut attribute = PointAttribute::new();
        attribute.init(
            GeometryAttributeType::Generic,
            extra.components,
            extra.data_type,
            false,
            vertex_count,
        );
        let mut bytes =
            Vec::with_capacity(vertex_count * components * extra.data_type.byte_length());
        for value in &extra.values[..vertex_count * components] {
            write_scalar_le(extra.data_type, *value, &mut bytes);
        }
        attribute.buffer_mut().write(0, &bytes);
        let id = mesh.add_attribute(attribute);
        let unique_id = mesh.attribute(id).unique_id();
        let mut metadata = Metadata::new();
        metadata
            .set_string("name", extra.name.clone())
            .map_err(|error| format!("attribute name {}: {error}", extra.name))?;
        mesh.metadata_or_insert()
            .set_attribute_metadata(unique_id, metadata);
    }

    mesh.set_num_faces(input.indices.len() / 3);
    for (i, chunk) in input.indices.as_chunks::<3>().0.iter().enumerate() {
        mesh.set_face(
            FaceIndex(i as u32),
            [
                PointIndex(chunk[0]),
                PointIndex(chunk[1]),
                PointIndex(chunk[2]),
            ],
        );
    }
    Ok(mesh)
}

// ===========================================================================
// Tests
// ===========================================================================

#[cfg(all(test, feature = "read"))]
mod reader_tests {
    use super::*;

    fn binary_ply_quad(format: &str) -> Vec<u8> {
        let mut ply = format!(
            "ply\nformat {format} 1.0\nelement vertex 4\nproperty float x\nproperty float y\nproperty float z\nelement face 1\nproperty list uchar int vertex_indices\nend_header\n"
        )
        .into_bytes();

        for vertex in [
            [0.0f32, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [1.0, 1.0, 0.0],
            [0.0, 1.0, 0.0],
        ] {
            for component in vertex {
                if format == "binary_big_endian" {
                    ply.extend_from_slice(&component.to_be_bytes());
                } else {
                    ply.extend_from_slice(&component.to_le_bytes());
                }
            }
        }

        ply.push(4);
        for index in [0i32, 1, 2, 3] {
            if format == "binary_big_endian" {
                ply.extend_from_slice(&index.to_be_bytes());
            } else {
                ply.extend_from_slice(&index.to_le_bytes());
            }
        }

        ply
    }

    fn assert_binary_quad_result(result: ParseResult, format: &str) {
        assert!(
            result.success,
            "binary PLY parse should succeed: {:?}",
            result.error
        );
        assert_eq!(result.meshes.len(), 1);

        let mesh = &result.meshes[0];
        assert_eq!(
            mesh.positions,
            vec![0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 1.0, 0.0]
        );
        assert_eq!(mesh.indices, vec![0, 1, 2, 0, 2, 3]);

        let header = result.header.expect("header should be parsed");
        assert_eq!(header.format, format);
        assert_eq!(header.vertex_count, 4);
        assert_eq!(header.face_count, 1);
    }

    #[test]
    fn test_parse_carries_scalar_properties_and_reports_lists() {
        // A Gaussian-splat PLY trimmed to one coefficient per group, plus a
        // per-vertex list. The scalars are carried under their own names; the
        // list has no fixed width, so no attribute can hold it, and it is the
        // one thing the report still names.
        let ply = r#"ply
format ascii 1.0
element vertex 1
property float x
property float y
property float z
property float f_dc_0
property float opacity
property float scale_0
property float rot_0
property list uchar float feature
end_header
0 0 0 1.2 -3.0 -2.5 1.0 2 0.5 0.25
"#;

        let result =
            parse_ply_with_core(ply.as_bytes().to_vec()).expect("a splat PLY still parses");
        assert!(result.success);
        assert_eq!(result.meshes[0].positions.len(), 3);
        let names: Vec<&str> = result.meshes[0]
            .extras
            .iter()
            .map(|extra| extra.name.as_str())
            .collect();
        assert_eq!(names, ["f_dc_0", "opacity", "scale_0", "rot_0"]);
        assert_eq!(result.warnings.len(), 1, "{:?}", result.warnings);
        assert!(
            result.warnings[0].contains("feature"),
            "{:?}",
            result.warnings
        );
    }

    #[test]
    fn test_parse_warns_about_nothing_when_the_file_is_carried_whole() {
        let ply = r#"ply
format ascii 1.0
element vertex 3
property float x
property float y
property float z
element face 1
property list uchar int vertex_indices
end_header
0 0 0
1 0 0
0.5 1 0
3 0 1 2
"#;

        let result = parse_ply_with_core(ply.as_bytes().to_vec()).expect("parses");
        assert!(result.warnings.is_empty(), "{:?}", result.warnings);
    }

    #[test]
    fn test_parse_warns_about_dropped_data_and_position_conversion() {
        let ply = b"ply\nformat ascii 1.0\nelement vertex 1\nproperty double x\nproperty float y\nproperty float z\nproperty list uchar float extra\nend_header\n1 2 3 0\n";
        let result = parse_ply_with_core(ply.to_vec()).expect("parses");
        assert_eq!(result.warnings.len(), 2);
        assert!(result
            .warnings
            .iter()
            .any(|warning| warning.contains("extra")));
        assert!(result.warnings.iter().any(
            |warning| warning.contains("position x") && warning.contains("may lose precision")
        ));
    }

    #[test]
    fn test_parse_simple_ply() {
        let ply = r#"ply
format ascii 1.0
element vertex 3
property float x
property float y
property float z
element face 1
property list uchar int vertex_indices
end_header
0 0 0
1 0 0
0.5 1 0
3 0 1 2
"#;

        let result = parse_ply_internal(ply);
        assert!(result.success);
        assert_eq!(result.meshes.len(), 1);
        assert_eq!(result.meshes[0].positions.len(), 9); // 3 vertices * 3 components
        assert_eq!(result.meshes[0].indices.len(), 3); // 1 triangle
    }

    #[test]
    fn test_parse_bunny_ply() {
        let path =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/bun_zipper.ply");
        let content = std::fs::read_to_string(&path).expect("Failed to read bunny PLY");
        println!("Content length: {} bytes", content.len());

        let result = parse_ply_internal(&content);
        println!("Result success: {}", result.success);
        if let Some(ref err) = result.error {
            println!("Error: {}", err);
        }
        for w in &result.warnings {
            println!("Warning: {}", w);
        }
        if let Some(ref header) = result.header {
            println!(
                "Header: {} vertices, {} faces",
                header.vertex_count, header.face_count
            );
        }
        if !result.meshes.is_empty() {
            let mesh = &result.meshes[0];
            println!(
                "Mesh: {} positions, {} indices",
                mesh.positions.len(),
                mesh.indices.len()
            );
        }

        assert!(result.success, "Parsing should succeed");
        assert_eq!(result.meshes.len(), 1, "Should have 1 mesh");
        assert_eq!(
            result.meshes[0].positions.len(),
            35947 * 3,
            "Should have 35947 vertices"
        );
        assert_eq!(
            result.meshes[0].indices.len(),
            69451 * 3,
            "Should have 69451 faces (triangulated)"
        );
    }

    #[test]
    fn test_parse_binary_little_endian_ply_bytes() {
        let data = binary_ply_quad("binary_little_endian");
        let result =
            parse_ply_with_core(data.to_vec()).expect("little-endian binary PLY should parse");
        assert_binary_quad_result(result, "binary_little_endian");
    }

    #[test]
    fn test_parse_binary_big_endian_ply_bytes() {
        let data = binary_ply_quad("binary_big_endian");
        let result =
            parse_ply_with_core(data.to_vec()).expect("big-endian binary PLY should parse");
        assert_binary_quad_result(result, "binary_big_endian");
    }

    /// A splat PLY in miniature: the properties 3DGS writes, in the order it
    /// writes them, with values that are distinguishable per point and per
    /// property so a mix-up cannot pass.
    #[cfg(feature = "read")]
    fn tiny_splat_ply(points: usize) -> Vec<u8> {
        let mut names: Vec<String> = vec!["x", "y", "z", "nx", "ny", "nz"]
            .into_iter()
            .map(str::to_string)
            .collect();
        names.extend((0..3).map(|i| format!("f_dc_{i}")));
        names.extend((0..45).map(|i| format!("f_rest_{i}")));
        names.push("opacity".to_string());
        names.extend((0..3).map(|i| format!("scale_{i}")));
        names.extend((0..4).map(|i| format!("rot_{i}")));

        let mut header = String::from("ply\nformat binary_little_endian 1.0\n");
        header.push_str(&format!("element vertex {points}\n"));
        for name in &names {
            header.push_str(&format!("property float {name}\n"));
        }
        header.push_str("end_header\n");

        let mut bytes = header.into_bytes();
        for point in 0..points {
            for (index, _) in names.iter().enumerate() {
                let value = point as f32 + index as f32 / 100.0;
                bytes.extend_from_slice(&value.to_le_bytes());
            }
        }
        bytes
    }

    /// A splat's payload is carried by name rather than dropped: every
    /// property the mesh has no slot for comes back as an extra, holding its
    /// own values, and the loss report stops naming any of them.
    #[test]
    #[cfg(feature = "read")]
    fn splat_properties_are_carried_by_name() {
        let points = 8usize;
        let bytes = tiny_splat_ply(points);

        let result = parse_ply_with_core(bytes.to_vec()).expect("the PLY reads");
        assert!(result.success);
        // Everything a splat has is carried, so nothing is reported lost.
        assert!(result.warnings.is_empty(), "{:?}", result.warnings);

        let mesh = &result.meshes[0];
        assert_eq!(mesh.positions.len(), points * 3);
        let names: Vec<&str> = mesh
            .extras
            .iter()
            .map(|extra| extra.name.as_str())
            .collect();
        // The 62 properties less the six the mesh has slots for: position and
        // normal.
        assert_eq!(names.len(), 56, "{names:?}");
        for name in ["f_dc_0", "f_rest_44", "opacity", "scale_2", "rot_3"] {
            assert!(names.contains(&name), "{name} missing from {names:?}");
        }

        // Each holds its own property's values and not a neighbour's: the
        // fixture writes `point + index / 100`, and `opacity` is the 55th
        // property, index 54.
        let opacity = mesh
            .extras
            .iter()
            .find(|extra| extra.name == "opacity")
            .expect("opacity");
        assert_eq!(opacity.data_type, DataType::Float32);
        let PlyExtraValues::F32(values) = &opacity.values else {
            panic!("a float property travels as f32");
        };
        assert_eq!(values.len(), points);
        for (point, value) in values.iter().enumerate() {
            assert!(
                (value - (point as f32 + 0.54)).abs() < 1e-4,
                "opacity[{point}] is {value}"
            );
        }
    }

    /// A property that is not a float keeps its declared type and its exact
    /// value, rather than being narrowed to `f32` on the way through.
    #[test]
    #[cfg(feature = "read")]
    fn integer_properties_keep_their_type_and_value() {
        let big = 16_777_217u32; // 2^24 + 1: the first integer f32 cannot hold.
        let mut bytes = b"ply\nformat binary_little_endian 1.0\nelement vertex 1\n\
            property float x\nproperty float y\nproperty float z\n\
            property uint segment\nend_header\n"
            .to_vec();
        for value in [0f32, 0.0, 0.0] {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        bytes.extend_from_slice(&big.to_le_bytes());

        let result = parse_ply_with_core(bytes.to_vec()).expect("the PLY reads");
        let extra = &result.meshes[0].extras[0];
        assert_eq!(extra.name, "segment");
        assert_eq!(extra.data_type, DataType::Uint32);
        let PlyExtraValues::Native(bytes) = &extra.values else {
            panic!("an integer property is held in its own width");
        };
        assert_eq!(bytes, &big.to_le_bytes());
        assert_eq!(
            PlyExtraValues::widened(bytes, extra.data_type),
            [f64::from(big)]
        );
    }
}

#[cfg(all(test, feature = "write"))]
mod writer_tests {
    use super::*;

    #[test]
    fn test_create_simple_ply() {
        let mesh = MeshInput {
            positions: vec![0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.5, 1.0, 0.0],
            indices: vec![0, 1, 2],
            normals: None,
            colors: None,
            uvs: None,
            extras: Vec::new(),
        };

        // Binary little-endian unless asked otherwise, as bytes rather than text.
        let result = create_ply_internal(&mesh, &ExportOptions::default());
        assert!(result.success);
        assert!(result.data.is_none());
        let bytes = result.binary_data.unwrap();
        let header = String::from_utf8_lossy(&bytes);
        assert!(header.starts_with("ply\nformat binary_little_endian 1.0\n"));
        assert!(header.contains("element vertex 3"));
        assert!(header.contains("element face 1"));
    }

    /// PLY holds per-vertex colours and texture coordinates, and both used to
    /// be dropped on the way out: the binding had no field for the coordinates
    /// at all, and the shell never passed the colours it had read.
    #[test]
    fn test_create_ply_writes_colours_and_texture_coordinates() {
        let mesh = MeshInput {
            positions: vec![0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.5, 1.0, 0.0],
            indices: vec![0, 1, 2],
            normals: None,
            colors: Some(vec![255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255]),
            uvs: Some(vec![0.0, 0.0, 1.0, 0.0, 0.5, 1.0]),
            extras: Vec::new(),
        };

        let options = ExportOptions {
            format: Some("ascii".to_string()),
            ..ExportOptions::default()
        };
        let result = create_ply_internal(&mesh, &options);
        assert!(result.success, "{:?}", result.error);
        let data = result.data.unwrap();
        assert!(data.contains("property uchar red"), "{data}");
        assert!(data.contains("property float texture_u"), "{data}");
        // The first vertex is opaque red at the texture origin.
        let first = data
            .lines()
            .nth(data.lines().position(|line| line == "end_header").unwrap() + 1)
            .unwrap();
        assert!(first.contains("255 0 0"), "{first}");
    }

    /// What a read carried by name, a write puts back by name: the property
    /// comes back out under its own name and type, and reads in again as the
    /// same extra.
    #[test]
    #[cfg(feature = "read")]
    fn named_extras_are_written_back_by_name() {
        let mesh = MeshInput {
            positions: vec![0.0, 0.0, 0.0, 1.0, 0.0, 0.0],
            indices: vec![],
            normals: None,
            colors: None,
            uvs: None,
            extras: vec![
                NamedExtra {
                    name: "opacity".to_string(),
                    data_type: DataType::Float32,
                    components: 1,
                    values: vec![-3.25, 0.000123456],
                },
                NamedExtra {
                    name: "segment".to_string(),
                    data_type: DataType::Uint8,
                    components: 1,
                    values: vec![7.0, 200.0],
                },
            ],
        };
        let options = ExportOptions {
            format: Some("binary_little_endian".to_string()),
            ..Default::default()
        };
        let result = create_ply_internal(&mesh, &options);
        assert!(result.success, "{:?}", result.error);

        let read =
            parse_ply_with_core(result.binary_data.unwrap().to_vec()).expect("it reads back");
        let extras = &read.meshes[0].extras;
        let find = |name: &str| {
            extras
                .iter()
                .find(|extra| extra.name == name)
                .unwrap_or_else(|| panic!("{name} did not come back"))
        };
        let PlyExtraValues::F32(opacity) = &find("opacity").values else {
            panic!("a float property reads back as f32");
        };
        assert_eq!(opacity, &[-3.25, 0.000123456]);
        assert_eq!(find("segment").data_type, DataType::Uint8);
        let PlyExtraValues::Native(segment) = &find("segment").values else {
            panic!("an integer property reads back in its own width");
        };
        assert_eq!(
            PlyExtraValues::widened(segment, DataType::Uint8),
            [7.0, 200.0]
        );
    }

    /// A property PLY has no type for is refused rather than narrowed.
    #[test]
    fn an_extra_ply_cannot_hold_is_refused() {
        let mesh = MeshInput {
            positions: vec![0.0, 0.0, 0.0],
            indices: vec![],
            normals: None,
            colors: None,
            uvs: None,
            extras: vec![NamedExtra {
                name: "id".to_string(),
                data_type: DataType::Int64,
                components: 1,
                values: vec![1.0],
            }],
        };
        let result = create_ply_internal(&mesh, &ExportOptions::default());
        assert!(!result.success);
        assert!(
            result.error.as_deref().unwrap_or("").contains("no type"),
            "{:?}",
            result.error
        );
    }
}
