// Internal C++ test bridge for Rust parity and performance tests.
// This is not a public C API surface.

#include <cstdio>
#include <cstring>
#include <cstdint>
#include <chrono>
#include <algorithm>
#include <vector>

#include "draco/compression/encode.h"
#include "draco/compression/decode.h"
#include "draco/mesh/mesh.h"
#include "draco/mesh/triangle_soup_mesh_builder.h"
#include "draco/point_cloud/point_cloud.h"
#include "draco/core/encoder_buffer.h"
#include "draco/core/decoder_buffer.h"
#include "draco/core/draco_version.h"
#include "draco/mesh/corner_table.h"

// Opt-in global allocation counting for the C++ side (BRIDGE_COUNT_ALLOCS,
// set through the build script's DRACO_BRIDGE_COUNT_ALLOCS env var). The
// override costs an atomic per new/delete, so a binary built with it is for
// counting only, never timing.
#ifdef BRIDGE_COUNT_ALLOCS
#include <atomic>
#include <cstdlib>
#include <new>

static std::atomic<uint64_t> g_bridge_alloc_count{0};
static std::atomic<uint64_t> g_bridge_alloc_bytes{0};

static void* bridge_counted_alloc(std::size_t size) {
    g_bridge_alloc_count.fetch_add(1, std::memory_order_relaxed);
    g_bridge_alloc_bytes.fetch_add(size, std::memory_order_relaxed);
    if (void* p = std::malloc(size)) {
        return p;
    }
    throw std::bad_alloc{};
}

void* operator new(std::size_t size) { return bridge_counted_alloc(size); }
void* operator new[](std::size_t size) { return bridge_counted_alloc(size); }
void operator delete(void* p) noexcept { std::free(p); }
void operator delete[](void* p) noexcept { std::free(p); }
void operator delete(void* p, std::size_t) noexcept { std::free(p); }
void operator delete[](void* p, std::size_t) noexcept { std::free(p); }
#endif

extern "C" {

// Allocation counters for the C++ side. Zeros unless the binary was built
// with BRIDGE_COUNT_ALLOCS.
void draco_alloc_counters(uint64_t* count, uint64_t* bytes) {
#ifdef BRIDGE_COUNT_ALLOCS
    *count = g_bridge_alloc_count.load(std::memory_order_relaxed);
    *bytes = g_bridge_alloc_bytes.load(std::memory_order_relaxed);
#else
    *count = 0;
    *bytes = 0;
#endif
}

static int64_t rounded_ns_to_us(int64_t ns) {
    return (ns + 500) / 1000;
}

// Bytes produced on the C++ side for Rust to take: the caller asks the size,
// copies the data out and frees the handle. Nothing is sized in advance, so a
// large result cannot be mistaken for a failure; a null handle is the only
// failure there is.
struct DracoBytes {
    std::vector<uint8_t> data;
};

static DracoBytes* bytes_from_buffer(const draco::EncoderBuffer& buffer) {
    const auto* begin = reinterpret_cast<const uint8_t*>(buffer.data());
    auto* bytes = new DracoBytes;
    bytes->data.assign(begin, begin + buffer.size());
    return bytes;
}

size_t draco_bytes_size(const DracoBytes* bytes) {
    return bytes->data.size();
}

const uint8_t* draco_bytes_data(const DracoBytes* bytes) {
    return bytes->data.data();
}

void draco_bytes_free(DracoBytes* bytes) {
    delete bytes;
}

// A mesh assembled one call at a time, for tests that build it the way an
// application would rather than from flat arrays.
draco::Mesh* draco_mesh_new() {
    return new draco::Mesh();
}

void draco_mesh_free(draco::Mesh* mesh) {
    delete mesh;
}

void draco_mesh_set_num_faces(draco::Mesh* mesh, uint32_t num_faces) {
    mesh->SetNumFaces(num_faces);
}

void draco_mesh_set_face(draco::Mesh* mesh, uint32_t face_idx, uint32_t v0, uint32_t v1, uint32_t v2) {
    draco::Mesh::Face face;
    face[0] = draco::PointIndex(v0);
    face[1] = draco::PointIndex(v1);
    face[2] = draco::PointIndex(v2);
    mesh->SetFace(draco::FaceIndex(face_idx), face);
}

// Set number of points and add position attribute
int draco_mesh_add_position_attribute(draco::Mesh* mesh, uint32_t num_points, const float* positions) {
    // Create a GeometryAttribute with explicit stride/offset to match single-shot construction
    draco::GeometryAttribute ga;
    ga.Init(draco::GeometryAttribute::POSITION, nullptr, 3, draco::DT_FLOAT32, false, sizeof(float) * 3, 0);

    int pos_att_id = mesh->AddAttribute(ga, true, num_points);
    if (pos_att_id < 0) return -1;
    draco::PointAttribute* pos_att = mesh->attribute(pos_att_id);

    for (uint32_t i = 0; i < num_points; ++i) {
        pos_att->SetAttributeValue(draco::AttributeValueIndex(i), &positions[i * 3]);
    }

    mesh->set_num_points(num_points);
    return pos_att_id;
}

// Encode a mesh built through the calls above. The encoding method is left to
// Draco: sequential at speed 10, edgebreaker otherwise.
DracoBytes* draco_mesh_encode(
    const draco::Mesh* mesh,
    int encoding_speed,
    int decoding_speed,
    int quantization_bits
) {
    draco::Encoder encoder;
    encoder.SetSpeedOptions(encoding_speed, decoding_speed);
    encoder.SetAttributeQuantization(draco::GeometryAttribute::POSITION, quantization_bits);

    draco::EncoderBuffer buffer;
    if (!encoder.EncodeMeshToBuffer(*mesh, &buffer).ok()) {
        return nullptr;
    }
    return bytes_from_buffer(buffer);
}

// Benchmark encoding: runs encoding multiple times and returns the mean nanoseconds of one encode
// Uses direct mesh construction to match Rust's mesh structure exactly
int64_t draco_benchmark_encode_mesh(
    uint32_t num_points,
    const float* positions,
    uint32_t num_faces,
    const uint32_t* faces,  // Each face is 3 consecutive indices
    int encoding_speed,
    int decoding_speed,
    int quantization_bits,
    uint32_t iterations,
    size_t* output_size  // Output: encoded size in bytes
) {
    if (iterations == 0) {
        return -1;
    }

    int64_t total_time_ns = 0;
    *output_size = 0;
    
    for (uint32_t iter = 0; iter < iterations; ++iter) {
        // Create mesh directly (matching Rust's approach)
        draco::Mesh mesh;
        mesh.set_num_points(num_points);
        mesh.SetNumFaces(num_faces);
        
        // Create position attribute with explicit identity mapping
        draco::GeometryAttribute ga;
        ga.Init(draco::GeometryAttribute::POSITION, nullptr, 3, draco::DT_FLOAT32, 
                false, sizeof(float) * 3, 0);
        
        // AddAttribute with identity_mapping = true creates proper identity mapped attribute
        int pos_att_id = mesh.AddAttribute(ga, true, num_points);
        draco::PointAttribute* pos_att = mesh.attribute(pos_att_id);
        
        // Set attribute values
        for (uint32_t i = 0; i < num_points; ++i) {
            pos_att->SetAttributeValue(draco::AttributeValueIndex(i), &positions[i * 3]);
        }
        
        // Set faces
        for (uint32_t i = 0; i < num_faces; ++i) {
            draco::Mesh::Face face;
            face[0] = draco::PointIndex(faces[i * 3]);
            face[1] = draco::PointIndex(faces[i * 3 + 1]);
            face[2] = draco::PointIndex(faces[i * 3 + 2]);
            mesh.SetFace(draco::FaceIndex(i), face);
        }
        
        // Setup encoder
        draco::Encoder encoder;
        encoder.SetSpeedOptions(encoding_speed, decoding_speed);
        encoder.SetAttributeQuantization(draco::GeometryAttribute::POSITION, quantization_bits);
        
        draco::EncoderBuffer buffer;
        
        // Time just the encoding
        auto start = std::chrono::steady_clock::now();
        draco::Status status = encoder.EncodeMeshToBuffer(mesh, &buffer);
        auto end = std::chrono::steady_clock::now();
        
        if (!status.ok()) {
            return -1;
        }
        
        auto duration = std::chrono::duration_cast<std::chrono::nanoseconds>(end - start);
        total_time_ns += duration.count();
        *output_size = buffer.size();
    }
    
    return total_time_ns / iterations;
}

// The Draco version, parsed from `kDracoVersion`: the one constant every
// release carries (`Version()` went away after 1.3). It comes from the headers
// the bridge was compiled against, since the library exports no version of its
// own. Zeros if the string does not parse.
void draco_get_version(int* major, int* minor, int* revision) {
    *major = 0;
    *minor = 0;
    *revision = 0;
    if (std::sscanf(draco::kDracoVersion, "%d.%d.%d", major, minor, revision) != 3) {
        *major = 0;
        *minor = 0;
        *revision = 0;
    }
}

// Profiling result structure
struct DracoProfileResult {
    int64_t mesh_setup_us;      // Time to create mesh and set attributes
    int64_t encoder_setup_us;   // Time to create and configure encoder
    int64_t encode_time_us;     // Time for actual encoding
    int64_t total_time_us;      // Total time including mesh setup
    size_t output_size;
    int64_t encode_time_ns;     // encode_time_us before rounding
};

struct DracoReencodeProfileResult {
    int64_t decode_setup_us;    // One-time decode of the input .drc bytes
    int64_t encoder_setup_us;   // Time to create and configure encoder
    int64_t encode_time_us;     // Time for actual encoding
    int64_t total_encode_us;    // Encoder setup + encoding, excluding decode_setup_us
    size_t output_size;
    uint32_t num_points;
    uint32_t num_faces;
    uint32_t num_attributes;
    int64_t encode_time_ns;     // encode_time_us before rounding
};

// Detailed profiling of encoding stages
// Returns 0 on success, -1 on error
int draco_profile_encode(
    uint32_t num_points,
    const float* positions,
    uint32_t num_faces,
    const uint32_t* faces,
    int encoding_speed,
    int decoding_speed,
    int quantization_bits,
    uint32_t iterations,
    DracoProfileResult* result
) {
    if (iterations == 0) {
        return -1;
    }

    int64_t total_mesh_setup_ns = 0;
    int64_t total_encoder_setup_ns = 0;
    int64_t total_encode_ns = 0;
    int64_t total_all_ns = 0;
    
    for (uint32_t iter = 0; iter < iterations; ++iter) {
        auto all_start = std::chrono::steady_clock::now();
        
        // === MESH SETUP ===
        auto mesh_start = std::chrono::steady_clock::now();
        
        draco::Mesh mesh;
        mesh.set_num_points(num_points);
        mesh.SetNumFaces(num_faces);
        
        draco::GeometryAttribute ga;
        ga.Init(draco::GeometryAttribute::POSITION, nullptr, 3, draco::DT_FLOAT32, 
                false, sizeof(float) * 3, 0);
        
        int pos_att_id = mesh.AddAttribute(ga, true, num_points);
        draco::PointAttribute* pos_att = mesh.attribute(pos_att_id);
        
        for (uint32_t i = 0; i < num_points; ++i) {
            pos_att->SetAttributeValue(draco::AttributeValueIndex(i), &positions[i * 3]);
        }
        
        for (uint32_t i = 0; i < num_faces; ++i) {
            draco::Mesh::Face face;
            face[0] = draco::PointIndex(faces[i * 3]);
            face[1] = draco::PointIndex(faces[i * 3 + 1]);
            face[2] = draco::PointIndex(faces[i * 3 + 2]);
            mesh.SetFace(draco::FaceIndex(i), face);
        }
        
        auto mesh_end = std::chrono::steady_clock::now();
        
        // === ENCODER SETUP ===
        auto encoder_start = std::chrono::steady_clock::now();
        
        draco::Encoder encoder;
        encoder.SetSpeedOptions(encoding_speed, decoding_speed);
        encoder.SetAttributeQuantization(draco::GeometryAttribute::POSITION, quantization_bits);
        draco::EncoderBuffer buffer;
        
        auto encoder_end = std::chrono::steady_clock::now();
        
        // === ENCODING ===
        auto encode_start = std::chrono::steady_clock::now();
        draco::Status status = encoder.EncodeMeshToBuffer(mesh, &buffer);
        auto encode_end = std::chrono::steady_clock::now();
        
        if (!status.ok()) {
            return -1;
        }
        
        auto all_end = std::chrono::steady_clock::now();
        
        total_mesh_setup_ns += std::chrono::duration_cast<std::chrono::nanoseconds>(mesh_end - mesh_start).count();
        total_encoder_setup_ns += std::chrono::duration_cast<std::chrono::nanoseconds>(encoder_end - encoder_start).count();
        total_encode_ns += std::chrono::duration_cast<std::chrono::nanoseconds>(encode_end - encode_start).count();
        total_all_ns += std::chrono::duration_cast<std::chrono::nanoseconds>(all_end - all_start).count();
        
        result->output_size = buffer.size();
    }
    
    result->mesh_setup_us = rounded_ns_to_us(total_mesh_setup_ns / iterations);
    result->encoder_setup_us = rounded_ns_to_us(total_encoder_setup_ns / iterations);
    result->encode_time_us = rounded_ns_to_us(total_encode_ns / iterations);
    result->encode_time_ns = total_encode_ns / iterations;
    result->total_time_us = rounded_ns_to_us(total_all_ns / iterations);
    
    return 0;
}

// Profile re-encoding of a real C++-decoded mesh.
// The input bytes are decoded once before timing. Each iteration then encodes
// the decoded mesh directly, preserving the decoded C++ mesh attributes instead
// of flattening the case down to positions + faces.
int draco_profile_reencode_mesh(
    const uint8_t* encoded_data,
    size_t encoded_size,
    int encoding_speed,
    int decoding_speed,
    int quantization_bits,
    uint32_t iterations,
    DracoReencodeProfileResult* result
) {
    if (iterations == 0 || encoded_data == nullptr || result == nullptr) {
        return -1;
    }

    auto decode_start = std::chrono::steady_clock::now();

    draco::DecoderBuffer input_buffer;
    input_buffer.Init(reinterpret_cast<const char*>(encoded_data), encoded_size);

    draco::Decoder decoder;
    auto decode_result = decoder.DecodeMeshFromBuffer(&input_buffer);

    auto decode_end = std::chrono::steady_clock::now();

    if (!decode_result.ok()) {
        return -1;
    }

    auto mesh = std::move(decode_result).value();
    result->decode_setup_us = rounded_ns_to_us(
        std::chrono::duration_cast<std::chrono::nanoseconds>(decode_end - decode_start).count());
    result->num_points = mesh->num_points();
    result->num_faces = mesh->num_faces();
    result->num_attributes = mesh->num_attributes();

    int64_t total_encoder_setup_ns = 0;
    int64_t total_encode_ns = 0;
    int64_t total_all_ns = 0;

    for (uint32_t iter = 0; iter < iterations; ++iter) {
        auto all_start = std::chrono::steady_clock::now();

        auto encoder_start = std::chrono::steady_clock::now();
        draco::Encoder encoder;
        encoder.SetSpeedOptions(encoding_speed, decoding_speed);
        encoder.SetAttributeQuantization(draco::GeometryAttribute::POSITION, quantization_bits);
        draco::EncoderBuffer buffer;
        auto encoder_end = std::chrono::steady_clock::now();

        auto encode_start = std::chrono::steady_clock::now();
        draco::Status status = encoder.EncodeMeshToBuffer(*mesh, &buffer);
        auto encode_end = std::chrono::steady_clock::now();

        if (!status.ok()) {
            return -1;
        }

        auto all_end = std::chrono::steady_clock::now();

        total_encoder_setup_ns +=
            std::chrono::duration_cast<std::chrono::nanoseconds>(encoder_end - encoder_start)
                .count();
        total_encode_ns +=
            std::chrono::duration_cast<std::chrono::nanoseconds>(encode_end - encode_start)
                .count();
        total_all_ns +=
            std::chrono::duration_cast<std::chrono::nanoseconds>(all_end - all_start).count();

        result->output_size = buffer.size();
    }

    result->encoder_setup_us = rounded_ns_to_us(total_encoder_setup_ns / iterations);
    result->encode_time_us = rounded_ns_to_us(total_encode_ns / iterations);
    result->encode_time_ns = total_encode_ns / iterations;
    result->total_encode_us = rounded_ns_to_us(total_all_ns / iterations);

    return 0;
}

// Encode a mesh of positions and faces, for byte comparison. The mesh is built
// directly, the way the Rust side builds it. Null on error.
DracoBytes* draco_encode_mesh_positions(
    uint32_t num_points,
    const float* positions,
    uint32_t num_faces,
    const uint32_t* faces,
    int encoding_speed,
    int decoding_speed,
    int quantization_bits
) {
    // Create mesh directly (matching Rust's approach)
    draco::Mesh mesh;
    mesh.set_num_points(num_points);
    mesh.SetNumFaces(num_faces);
    
    // Create position attribute with explicit identity mapping
    draco::GeometryAttribute ga;
    ga.Init(draco::GeometryAttribute::POSITION, nullptr, 3, draco::DT_FLOAT32, 
            false, sizeof(float) * 3, 0);
    
    // AddAttribute with identity_mapping = true creates proper identity mapped attribute
    int pos_att_id = mesh.AddAttribute(ga, true, num_points);
    draco::PointAttribute* pos_att = mesh.attribute(pos_att_id);
    
    // Set attribute values
    for (uint32_t i = 0; i < num_points; ++i) {
        pos_att->SetAttributeValue(draco::AttributeValueIndex(i), &positions[i * 3]);
    }
    
    // Set faces
    for (uint32_t i = 0; i < num_faces; ++i) {
        draco::Mesh::Face face;
        face[0] = draco::PointIndex(faces[i * 3]);
        face[1] = draco::PointIndex(faces[i * 3 + 1]);
        face[2] = draco::PointIndex(faces[i * 3 + 2]);
        mesh.SetFace(draco::FaceIndex(i), face);
    }
    
    // Setup encoder
    draco::Encoder encoder;
    encoder.SetSpeedOptions(encoding_speed, decoding_speed);
    encoder.SetAttributeQuantization(draco::GeometryAttribute::POSITION, quantization_bits);
    
    draco::EncoderBuffer buffer;
    draco::Status status = encoder.EncodeMeshToBuffer(mesh, &buffer);
    if (!status.ok()) {
        return nullptr;
    }
    return bytes_from_buffer(buffer);
}

// Single-shot encoding with the attributes a real mesh carries, not positions
// alone. Byte parity on positions says little about the encoder: the prediction
// schemes that could diverge are the ones for normals (octahedral transform)
// and texture coordinates, and neither is reachable while the bridge takes only
// positions and faces.
//
// A null pointer means the mesh does not carry that attribute. Attributes are
// added in the order normal, texture coordinate, colour, and the Rust side must
// add them in the same order: Draco numbers attributes by insertion and encodes
// them in that order.
DracoBytes* draco_encode_mesh_attributed(
    uint32_t num_points,
    const float* positions,
    uint32_t num_faces,
    const uint32_t* faces,
    const float* normals,
    const float* uvs,
    const uint8_t* colors,
    int encoding_speed,
    int decoding_speed,
    int position_bits,
    int normal_bits,
    int uv_bits,
    int color_bits,
    int encoding_method
) {
    draco::Mesh mesh;
    mesh.set_num_points(num_points);
    mesh.SetNumFaces(num_faces);

    draco::GeometryAttribute pos_ga;
    pos_ga.Init(draco::GeometryAttribute::POSITION, nullptr, 3, draco::DT_FLOAT32,
                false, sizeof(float) * 3, 0);
    int pos_att_id = mesh.AddAttribute(pos_ga, true, num_points);
    draco::PointAttribute* pos_att = mesh.attribute(pos_att_id);
    for (uint32_t i = 0; i < num_points; ++i) {
        pos_att->SetAttributeValue(draco::AttributeValueIndex(i), &positions[i * 3]);
    }

    if (normals != nullptr) {
        draco::GeometryAttribute ga;
        ga.Init(draco::GeometryAttribute::NORMAL, nullptr, 3, draco::DT_FLOAT32,
                false, sizeof(float) * 3, 0);
        int id = mesh.AddAttribute(ga, true, num_points);
        draco::PointAttribute* att = mesh.attribute(id);
        for (uint32_t i = 0; i < num_points; ++i) {
            att->SetAttributeValue(draco::AttributeValueIndex(i), &normals[i * 3]);
        }
    }

    if (uvs != nullptr) {
        draco::GeometryAttribute ga;
        ga.Init(draco::GeometryAttribute::TEX_COORD, nullptr, 2, draco::DT_FLOAT32,
                false, sizeof(float) * 2, 0);
        int id = mesh.AddAttribute(ga, true, num_points);
        draco::PointAttribute* att = mesh.attribute(id);
        for (uint32_t i = 0; i < num_points; ++i) {
            att->SetAttributeValue(draco::AttributeValueIndex(i), &uvs[i * 2]);
        }
    }

    if (colors != nullptr) {
        draco::GeometryAttribute ga;
        ga.Init(draco::GeometryAttribute::COLOR, nullptr, 4, draco::DT_UINT8,
                true, sizeof(uint8_t) * 4, 0);
        int id = mesh.AddAttribute(ga, true, num_points);
        draco::PointAttribute* att = mesh.attribute(id);
        for (uint32_t i = 0; i < num_points; ++i) {
            att->SetAttributeValue(draco::AttributeValueIndex(i), &colors[i * 4]);
        }
    }

    for (uint32_t i = 0; i < num_faces; ++i) {
        draco::Mesh::Face face;
        face[0] = draco::PointIndex(faces[i * 3]);
        face[1] = draco::PointIndex(faces[i * 3 + 1]);
        face[2] = draco::PointIndex(faces[i * 3 + 2]);
        mesh.SetFace(draco::FaceIndex(i), face);
    }

    draco::Encoder encoder;
    encoder.SetSpeedOptions(encoding_speed, decoding_speed);
    if (encoding_method >= 0) {
        encoder.SetEncodingMethod(encoding_method);
    }
    encoder.SetAttributeQuantization(draco::GeometryAttribute::POSITION, position_bits);
    if (normals != nullptr) {
        encoder.SetAttributeQuantization(draco::GeometryAttribute::NORMAL, normal_bits);
    }
    if (uvs != nullptr) {
        encoder.SetAttributeQuantization(draco::GeometryAttribute::TEX_COORD, uv_bits);
    }
    if (colors != nullptr) {
        encoder.SetAttributeQuantization(draco::GeometryAttribute::COLOR, color_bits);
    }

    draco::EncoderBuffer buffer;
    draco::Status status = encoder.EncodeMeshToBuffer(mesh, &buffer);
    if (!status.ok()) {
        return nullptr;
    }
    return bytes_from_buffer(buffer);
}


// Encoding of a mesh whose attributes do not share one connectivity: a vertex
// may carry several UVs, so the position attribute has fewer unique values than
// the mesh has points and both attributes come with an explicit point map.
// This is what produces attribute seams, and it is unreachable through
// draco_encode_mesh_attributed, which identity-maps every attribute.
DracoBytes* draco_encode_mesh_seamed(
    uint32_t num_points,
    uint32_t num_position_values,
    const float* positions,
    const uint32_t* position_map,
    uint32_t num_uv_values,
    const float* uvs,
    const uint32_t* uv_map,
    uint32_t num_faces,
    const uint32_t* faces,
    int encoding_speed,
    int decoding_speed,
    int position_bits,
    int uv_bits
) {
    draco::Mesh mesh;
    mesh.set_num_points(num_points);
    mesh.SetNumFaces(num_faces);

    draco::GeometryAttribute pos_ga;
    pos_ga.Init(draco::GeometryAttribute::POSITION, nullptr, 3, draco::DT_FLOAT32,
                false, sizeof(float) * 3, 0);
    int pos_att_id = mesh.AddAttribute(pos_ga, position_map == nullptr, num_position_values);
    draco::PointAttribute* pos_att = mesh.attribute(pos_att_id);
    for (uint32_t i = 0; i < num_position_values; ++i) {
        pos_att->SetAttributeValue(draco::AttributeValueIndex(i), &positions[i * 3]);
    }
    if (position_map != nullptr) {
        for (uint32_t p = 0; p < num_points; ++p) {
            pos_att->SetPointMapEntry(draco::PointIndex(p),
                                      draco::AttributeValueIndex(position_map[p]));
        }
    }

    if (uvs != nullptr) {
        draco::GeometryAttribute uv_ga;
        uv_ga.Init(draco::GeometryAttribute::TEX_COORD, nullptr, 2, draco::DT_FLOAT32,
                   false, sizeof(float) * 2, 0);
        int uv_att_id = mesh.AddAttribute(uv_ga, uv_map == nullptr, num_uv_values);
        draco::PointAttribute* uv_att = mesh.attribute(uv_att_id);
        for (uint32_t i = 0; i < num_uv_values; ++i) {
            uv_att->SetAttributeValue(draco::AttributeValueIndex(i), &uvs[i * 2]);
        }
        if (uv_map != nullptr) {
            for (uint32_t p = 0; p < num_points; ++p) {
                uv_att->SetPointMapEntry(draco::PointIndex(p),
                                         draco::AttributeValueIndex(uv_map[p]));
            }
        }
    }

    for (uint32_t i = 0; i < num_faces; ++i) {
        draco::Mesh::Face face;
        face[0] = draco::PointIndex(faces[i * 3]);
        face[1] = draco::PointIndex(faces[i * 3 + 1]);
        face[2] = draco::PointIndex(faces[i * 3 + 2]);
        mesh.SetFace(draco::FaceIndex(i), face);
    }

    draco::Encoder encoder;
    encoder.SetSpeedOptions(encoding_speed, decoding_speed);
    encoder.SetAttributeQuantization(draco::GeometryAttribute::POSITION, position_bits);
    if (uvs != nullptr) {
        encoder.SetAttributeQuantization(draco::GeometryAttribute::TEX_COORD, uv_bits);
    }

    draco::EncoderBuffer buffer;
    draco::Status status = encoder.EncodeMeshToBuffer(mesh, &buffer);
    if (!status.ok()) {
        return nullptr;
    }
    return bytes_from_buffer(buffer);
}

// Single-shot encoding with explicit sequential mesh connectivity mode.
// When compress_connectivity is non-zero, this writes connectivity_method = 0,
// whose payload stores delta-coded symbols.
DracoBytes* draco_encode_mesh_sequential(
    uint32_t num_points,
    const float* positions,
    uint32_t num_faces,
    const uint32_t* faces,
    int encoding_speed,
    int decoding_speed,
    int quantization_bits,
    int compress_connectivity
) {
    draco::Mesh mesh;
    mesh.set_num_points(num_points);
    mesh.SetNumFaces(num_faces);

    draco::GeometryAttribute ga;
    ga.Init(draco::GeometryAttribute::POSITION, nullptr, 3, draco::DT_FLOAT32,
            false, sizeof(float) * 3, 0);

    int pos_att_id = mesh.AddAttribute(ga, true, num_points);
    draco::PointAttribute* pos_att = mesh.attribute(pos_att_id);

    for (uint32_t i = 0; i < num_points; ++i) {
        pos_att->SetAttributeValue(draco::AttributeValueIndex(i), &positions[i * 3]);
    }

    for (uint32_t i = 0; i < num_faces; ++i) {
        draco::Mesh::Face face;
        face[0] = draco::PointIndex(faces[i * 3]);
        face[1] = draco::PointIndex(faces[i * 3 + 1]);
        face[2] = draco::PointIndex(faces[i * 3 + 2]);
        mesh.SetFace(draco::FaceIndex(i), face);
    }

    draco::Encoder encoder;
    encoder.SetEncodingMethod(draco::MESH_SEQUENTIAL_ENCODING);
    encoder.SetSpeedOptions(encoding_speed, decoding_speed);
    encoder.SetAttributeQuantization(draco::GeometryAttribute::POSITION, quantization_bits);
    encoder.options().SetGlobalBool("compress_connectivity", compress_connectivity != 0);

    draco::EncoderBuffer buffer;
    draco::Status status = encoder.EncodeMeshToBuffer(mesh, &buffer);

    if (!status.ok()) {
        return nullptr;
    }
    return bytes_from_buffer(buffer);
}

// Decode profiling result structure
struct DracoDecodeProfileResult {
    int64_t decode_time_us;
    uint32_t num_points;
    uint32_t num_faces;
    int64_t decode_time_ns;     // decode_time_us before rounding
};

struct DracoDecodeFingerprint {
    uint32_t num_points;
    uint32_t num_faces;
    uint32_t num_attributes;
    uint64_t face_hash;
    uint64_t attribute_hash;
    uint64_t canonical_corner_hash;
};

static void fnv1a_u8(uint64_t* hash, uint8_t value) {
    *hash ^= static_cast<uint64_t>(value);
    *hash *= 1099511628211ULL;
}

static void fnv1a_bytes(uint64_t* hash, const uint8_t* data, size_t size) {
    for (size_t i = 0; i < size; ++i) {
        fnv1a_u8(hash, data[i]);
    }
}

static void fnv1a_u32(uint64_t* hash, uint32_t value) {
    const uint8_t bytes[4] = {
        static_cast<uint8_t>(value & 0xff),
        static_cast<uint8_t>((value >> 8) & 0xff),
        static_cast<uint8_t>((value >> 16) & 0xff),
        static_cast<uint8_t>((value >> 24) & 0xff),
    };
    fnv1a_bytes(hash, bytes, sizeof(bytes));
}

static void fnv1a_u64(uint64_t* hash, uint64_t value) {
    const uint8_t bytes[8] = {
        static_cast<uint8_t>(value & 0xff),
        static_cast<uint8_t>((value >> 8) & 0xff),
        static_cast<uint8_t>((value >> 16) & 0xff),
        static_cast<uint8_t>((value >> 24) & 0xff),
        static_cast<uint8_t>((value >> 32) & 0xff),
        static_cast<uint8_t>((value >> 40) & 0xff),
        static_cast<uint8_t>((value >> 48) & 0xff),
        static_cast<uint8_t>((value >> 56) & 0xff),
    };
    fnv1a_bytes(hash, bytes, sizeof(bytes));
}

static uint64_t hash_mesh_faces(const draco::Mesh& mesh) {
    uint64_t hash = 1469598103934665603ULL;
    fnv1a_u32(&hash, mesh.num_faces());
    for (uint32_t face_id = 0; face_id < mesh.num_faces(); ++face_id) {
        const draco::Mesh::Face& face = mesh.face(draco::FaceIndex(face_id));
        fnv1a_u32(&hash, face[0].value());
        fnv1a_u32(&hash, face[1].value());
        fnv1a_u32(&hash, face[2].value());
    }
    return hash;
}

static uint64_t hash_mesh_attributes(const draco::Mesh& mesh) {
    uint64_t hash = 1469598103934665603ULL;
    fnv1a_u32(&hash, mesh.num_attributes());
    fnv1a_u32(&hash, mesh.num_points());

    for (int att_id = 0; att_id < mesh.num_attributes(); ++att_id) {
        const draco::PointAttribute* att = mesh.attribute(att_id);
        const uint32_t stride = static_cast<uint32_t>(att->byte_stride());
        fnv1a_u32(&hash, static_cast<uint32_t>(att->attribute_type()));
        fnv1a_u32(&hash, static_cast<uint32_t>(att->data_type()));
        fnv1a_u32(&hash, static_cast<uint32_t>(att->num_components()));
        fnv1a_u32(&hash, att->normalized() ? 1u : 0u);
        fnv1a_u32(&hash, stride);
        fnv1a_u64(&hash, static_cast<uint64_t>(att->size()));

        for (uint32_t point_id = 0; point_id < mesh.num_points(); ++point_id) {
            const draco::AttributeValueIndex value_index =
                att->mapped_index(draco::PointIndex(point_id));
            fnv1a_u32(&hash, value_index.value());
            const uint8_t* value = att->GetAddress(value_index);
            fnv1a_bytes(&hash, value, stride);
        }
    }

    return hash;
}

static uint64_t hash_point_cloud_attributes(const draco::PointCloud& point_cloud) {
    uint64_t hash = 1469598103934665603ULL;
    fnv1a_u32(&hash, point_cloud.num_attributes());
    fnv1a_u32(&hash, point_cloud.num_points());

    for (int att_id = 0; att_id < point_cloud.num_attributes(); ++att_id) {
        const draco::PointAttribute* att = point_cloud.attribute(att_id);
        const uint32_t stride = static_cast<uint32_t>(att->byte_stride());
        fnv1a_u32(&hash, static_cast<uint32_t>(att->attribute_type()));
        fnv1a_u32(&hash, static_cast<uint32_t>(att->data_type()));
        fnv1a_u32(&hash, static_cast<uint32_t>(att->num_components()));
        fnv1a_u32(&hash, att->normalized() ? 1u : 0u);
        fnv1a_u32(&hash, stride);
        fnv1a_u64(&hash, static_cast<uint64_t>(att->size()));

        for (uint32_t point_id = 0; point_id < point_cloud.num_points(); ++point_id) {
            const draco::AttributeValueIndex value_index =
                att->mapped_index(draco::PointIndex(point_id));
            fnv1a_u32(&hash, value_index.value());
            const uint8_t* value = att->GetAddress(value_index);
            fnv1a_bytes(&hash, value, stride);
        }
    }

    return hash;
}

static uint64_t hash_mesh_canonical_corners(const draco::Mesh& mesh) {
    uint64_t metadata_hash = 1469598103934665603ULL;
    fnv1a_u32(&metadata_hash, mesh.num_attributes());
    for (int att_id = 0; att_id < mesh.num_attributes(); ++att_id) {
        const draco::PointAttribute* att = mesh.attribute(att_id);
        fnv1a_u32(&metadata_hash, static_cast<uint32_t>(att->attribute_type()));
        fnv1a_u32(&metadata_hash, static_cast<uint32_t>(att->data_type()));
        fnv1a_u32(&metadata_hash, static_cast<uint32_t>(att->num_components()));
        fnv1a_u32(&metadata_hash, att->normalized() ? 1u : 0u);
        fnv1a_u32(&metadata_hash, static_cast<uint32_t>(att->byte_stride()));
    }

    std::vector<uint64_t> face_hashes;
    face_hashes.reserve(mesh.num_faces());

    for (uint32_t face_id = 0; face_id < mesh.num_faces(); ++face_id) {
        uint64_t face_hash = metadata_hash;
        const draco::Mesh::Face& face = mesh.face(draco::FaceIndex(face_id));
        for (int corner = 0; corner < 3; ++corner) {
            for (int att_id = 0; att_id < mesh.num_attributes(); ++att_id) {
                const draco::PointAttribute* att = mesh.attribute(att_id);
                const uint32_t stride = static_cast<uint32_t>(att->byte_stride());
                const draco::AttributeValueIndex value_index = att->mapped_index(face[corner]);
                const uint8_t* value = att->GetAddress(value_index);
                fnv1a_bytes(&face_hash, value, stride);
            }
        }
        face_hashes.push_back(face_hash);
    }

    std::sort(face_hashes.begin(), face_hashes.end());

    uint64_t hash = 1469598103934665603ULL;
    fnv1a_u32(&hash, mesh.num_faces());
    fnv1a_u32(&hash, mesh.num_attributes());
    for (uint64_t face_hash : face_hashes) {
        fnv1a_u64(&hash, face_hash);
    }
    return hash;
}

// Benchmark decoding: runs decoding multiple times and returns the median
// per-iteration decode time in nanoseconds. The setup mirrors the Rust harness:
// DecoderBuffer and Decoder construction are outside the timed region.
int64_t draco_benchmark_decode_mesh(
    const uint8_t* encoded_data,
    size_t encoded_size,
    uint32_t iterations,
    uint32_t* out_num_points,
    uint32_t* out_num_faces
) {
    if (iterations == 0) {
        return -1;
    }

    const uint32_t warmup_iterations = std::min(std::max(iterations, 10u), 50u);
    for (uint32_t iter = 0; iter < warmup_iterations; ++iter) {
        draco::DecoderBuffer buffer;
        buffer.Init(reinterpret_cast<const char*>(encoded_data), encoded_size);

        draco::Decoder decoder;
        auto result = decoder.DecodeMeshFromBuffer(&buffer);
        if (!result.ok()) {
            return -1;
        }

        auto mesh = std::move(result).value();
        *out_num_points = mesh->num_points();
        *out_num_faces = mesh->num_faces();
    }

    constexpr int kBatches = 9;
    std::vector<int64_t> batch_ns;
    batch_ns.reserve(kBatches);

    for (int batch = 0; batch < kBatches; ++batch) {
        int64_t total_ns = 0;

        for (uint32_t iter = 0; iter < iterations; ++iter) {
            draco::DecoderBuffer buffer;
            buffer.Init(reinterpret_cast<const char*>(encoded_data), encoded_size);

            draco::Decoder decoder;

            auto start = std::chrono::steady_clock::now();
            auto result = decoder.DecodeMeshFromBuffer(&buffer);
            auto end = std::chrono::steady_clock::now();

            if (!result.ok()) {
                return -1;
            }

            total_ns += std::chrono::duration_cast<std::chrono::nanoseconds>(end - start).count();

            auto mesh = std::move(result).value();
            *out_num_points = mesh->num_points();
            *out_num_faces = mesh->num_faces();
        }

        batch_ns.push_back(total_ns / iterations);
    }

    std::sort(batch_ns.begin(), batch_ns.end());
    return batch_ns[kBatches / 2];
}

// Profile decoding with detailed timing
int draco_profile_decode(
    const uint8_t* encoded_data,
    size_t encoded_size,
    uint32_t iterations,
    DracoDecodeProfileResult* result
) {
    if (iterations == 0) {
        return -1;
    }

    int64_t total_decode_ns = 0;
    
    for (uint32_t iter = 0; iter < iterations; ++iter) {
        draco::DecoderBuffer buffer;
        buffer.Init(reinterpret_cast<const char*>(encoded_data), encoded_size);
        
        draco::Decoder decoder;
        
        auto start = std::chrono::steady_clock::now();
        auto decode_result = decoder.DecodeMeshFromBuffer(&buffer);
        auto end = std::chrono::steady_clock::now();
        
        if (!decode_result.ok()) {
            return -1;
        }
        
        total_decode_ns += std::chrono::duration_cast<std::chrono::nanoseconds>(end - start).count();
        
        auto mesh = std::move(decode_result).value();
        result->num_points = mesh->num_points();
        result->num_faces = mesh->num_faces();
    }
    
    const int64_t avg_decode_ns = total_decode_ns / iterations;
    result->decode_time_us = (avg_decode_ns + 500) / 1000;
    result->decode_time_ns = avg_decode_ns;
    return 0;
}

// One attribute's values as floats, per point, packed as native-endian bytes.
// Null when the geometry has no attribute of that type.
//
// ConvertValue dequantizes through the attribute transform, which is what the
// Rust side reports too, so the two are comparable.
static DracoBytes* attribute_values(const draco::PointCloud& geometry, int attribute_type) {
    const draco::PointAttribute* att = geometry.GetNamedAttribute(
        static_cast<draco::GeometryAttribute::Type>(attribute_type));
    if (att == nullptr) {
        return nullptr;
    }

    const int components = att->num_components();
    std::vector<float> values(static_cast<size_t>(geometry.num_points()) * components);
    for (draco::PointIndex i(0); i < geometry.num_points(); ++i) {
        float* value = &values[static_cast<size_t>(i.value()) * components];
        if (!att->ConvertValue<float>(att->mapped_index(i), components, value)) {
            return nullptr;
        }
    }

    const auto* begin = reinterpret_cast<const uint8_t*>(values.data());
    auto* bytes = new DracoBytes;
    bytes->data.assign(begin, begin + values.size() * sizeof(float));
    return bytes;
}

// Decode a mesh and hand back one attribute's values.
//
// A hash can say "different" and nothing else. Telling an encoder defect from a
// decoder one needs the values themselves: read the same payload with both
// implementations and see which pair agrees.
//
// `attribute_type` uses Draco's own numbering (0 POSITION, 1 NORMAL,
// 2 COLOR, 3 TEX_COORD, 4 GENERIC). Null on a decode failure or a missing
// attribute.
DracoBytes* draco_decode_mesh_attribute(
    const uint8_t* encoded_data,
    size_t encoded_size,
    int attribute_type
) {
    draco::DecoderBuffer buffer;
    buffer.Init(reinterpret_cast<const char*>(encoded_data), encoded_size);

    draco::Decoder decoder;
    auto decode_result = decoder.DecodeMeshFromBuffer(&buffer);
    if (!decode_result.ok()) {
        return nullptr;
    }
    return attribute_values(*decode_result.value(), attribute_type);
}

// As above, for a payload holding a point cloud rather than a mesh. The two
// differ only in which Decode*FromBuffer runs; a point cloud decoded as a mesh
// fails outright, so the caller picks.
DracoBytes* draco_decode_point_cloud_attribute(
    const uint8_t* encoded_data,
    size_t encoded_size,
    int attribute_type
) {
    draco::DecoderBuffer buffer;
    buffer.Init(reinterpret_cast<const char*>(encoded_data), encoded_size);

    draco::Decoder decoder;
    auto decode_result = decoder.DecodePointCloudFromBuffer(&buffer);
    if (!decode_result.ok()) {
        return nullptr;
    }
    return attribute_values(*decode_result.value(), attribute_type);
}

// Decode a mesh once and return stable structural/data fingerprints.
int draco_decode_mesh_fingerprint(
    const uint8_t* encoded_data,
    size_t encoded_size,
    DracoDecodeFingerprint* result
) {
    draco::DecoderBuffer buffer;
    buffer.Init(reinterpret_cast<const char*>(encoded_data), encoded_size);

    draco::Decoder decoder;
    auto decode_result = decoder.DecodeMeshFromBuffer(&buffer);
    if (!decode_result.ok()) {
        return -1;
    }

    auto mesh = std::move(decode_result).value();
    result->num_points = mesh->num_points();
    result->num_faces = mesh->num_faces();
    result->num_attributes = mesh->num_attributes();
    result->face_hash = hash_mesh_faces(*mesh);
    result->attribute_hash = hash_mesh_attributes(*mesh);
    result->canonical_corner_hash = hash_mesh_canonical_corners(*mesh);
    return 0;
}

// Decode a point cloud once and return stable structural/data fingerprints.
int draco_decode_point_cloud_fingerprint(
    const uint8_t* encoded_data,
    size_t encoded_size,
    DracoDecodeFingerprint* result
) {
    draco::DecoderBuffer buffer;
    buffer.Init(reinterpret_cast<const char*>(encoded_data), encoded_size);

    draco::Decoder decoder;
    auto decode_result = decoder.DecodePointCloudFromBuffer(&buffer);
    if (!decode_result.ok()) {
        return -1;
    }

    auto point_cloud = std::move(decode_result).value();
    result->num_points = point_cloud->num_points();
    result->num_faces = 0;
    result->num_attributes = point_cloud->num_attributes();
    result->face_hash = 0;
    result->attribute_hash = hash_point_cloud_attributes(*point_cloud);
    result->canonical_corner_hash = 0;
    return 0;
}


// Point cloud encoding. `encoding_method` is -1 to leave the choice to Draco's
// own selection rule, 0 to force sequential, 1 to force kd-tree.
DracoBytes* draco_encode_point_cloud(
    uint32_t num_points,
    const float* positions,
    const float* normals,
    const uint8_t* colors,
    int encoding_method,
    int encoding_speed,
    int decoding_speed,
    int position_bits,
    int normal_bits,
    int color_bits
) {
    draco::PointCloud pc;
    pc.set_num_points(num_points);

    draco::GeometryAttribute pos_ga;
    pos_ga.Init(draco::GeometryAttribute::POSITION, nullptr, 3, draco::DT_FLOAT32,
                false, sizeof(float) * 3, 0);
    int pos_att_id = pc.AddAttribute(pos_ga, true, num_points);
    draco::PointAttribute* pos_att = pc.attribute(pos_att_id);
    for (uint32_t i = 0; i < num_points; ++i) {
        pos_att->SetAttributeValue(draco::AttributeValueIndex(i), &positions[i * 3]);
    }

    if (normals != nullptr) {
        draco::GeometryAttribute ga;
        ga.Init(draco::GeometryAttribute::NORMAL, nullptr, 3, draco::DT_FLOAT32,
                false, sizeof(float) * 3, 0);
        int id = pc.AddAttribute(ga, true, num_points);
        draco::PointAttribute* att = pc.attribute(id);
        for (uint32_t i = 0; i < num_points; ++i) {
            att->SetAttributeValue(draco::AttributeValueIndex(i), &normals[i * 3]);
        }
    }

    if (colors != nullptr) {
        draco::GeometryAttribute ga;
        ga.Init(draco::GeometryAttribute::COLOR, nullptr, 3, draco::DT_UINT8,
                true, sizeof(uint8_t) * 3, 0);
        int id = pc.AddAttribute(ga, true, num_points);
        draco::PointAttribute* att = pc.attribute(id);
        for (uint32_t i = 0; i < num_points; ++i) {
            att->SetAttributeValue(draco::AttributeValueIndex(i), &colors[i * 3]);
        }
    }

    draco::Encoder encoder;
    encoder.SetSpeedOptions(encoding_speed, decoding_speed);
    if (encoding_method == 0) {
        encoder.SetEncodingMethod(draco::POINT_CLOUD_SEQUENTIAL_ENCODING);
    } else if (encoding_method == 1) {
        encoder.SetEncodingMethod(draco::POINT_CLOUD_KD_TREE_ENCODING);
    }
    if (position_bits > 0) {
        encoder.SetAttributeQuantization(draco::GeometryAttribute::POSITION, position_bits);
    }
    if (normals != nullptr && normal_bits > 0) {
        encoder.SetAttributeQuantization(draco::GeometryAttribute::NORMAL, normal_bits);
    }
    if (colors != nullptr && color_bits > 0) {
        encoder.SetAttributeQuantization(draco::GeometryAttribute::COLOR, color_bits);
    }

    draco::EncoderBuffer buffer;
    draco::Status status = encoder.EncodePointCloudToBuffer(pc, &buffer);
    if (!status.ok()) {
        return nullptr;
    }
    return bytes_from_buffer(buffer);
}

// A mesh or point cloud carrying one POSITION attribute plus one GENERIC
// attribute of an arbitrary data type -- covers attribute types and scalar
// widths the other bridge functions don't reach (application-defined
// attributes, and DT_INT64/DT_UINT64/DT_FLOAT64/DT_BOOL). `generic_data_type`
// is a draco::DataType value; `generic_data` is already packed at
// DataTypeLength(generic_data_type) * generic_num_components bytes per point.
DracoBytes* draco_encode_generic(
    int is_mesh,
    uint32_t num_points,
    const float* positions,
    uint32_t num_faces,
    const uint32_t* faces,
    int generic_data_type,
    int generic_num_components,
    const uint8_t* generic_data,
    int generic_quantization_bits,
    int encoding_method,
    int encoding_speed,
    int decoding_speed,
    int position_bits
) {
    const draco::DataType dt = static_cast<draco::DataType>(generic_data_type);
    const int component_size = draco::DataTypeLength(dt);
    const int stride = component_size * generic_num_components;

    draco::Mesh mesh_storage;
    draco::PointCloud pc_storage;
    draco::PointCloud* geometry = is_mesh
        ? static_cast<draco::PointCloud*>(&mesh_storage)
        : &pc_storage;
    geometry->set_num_points(num_points);
    if (is_mesh) {
        mesh_storage.SetNumFaces(num_faces);
    }

    draco::GeometryAttribute pos_ga;
    pos_ga.Init(draco::GeometryAttribute::POSITION, nullptr, 3, draco::DT_FLOAT32,
                false, sizeof(float) * 3, 0);
    int pos_att_id = geometry->AddAttribute(pos_ga, true, num_points);
    draco::PointAttribute* pos_att = geometry->attribute(pos_att_id);
    for (uint32_t i = 0; i < num_points; ++i) {
        pos_att->SetAttributeValue(draco::AttributeValueIndex(i), &positions[i * 3]);
    }

    draco::GeometryAttribute gen_ga;
    gen_ga.Init(draco::GeometryAttribute::GENERIC, nullptr, generic_num_components, dt,
                false, stride, 0);
    int gen_att_id = geometry->AddAttribute(gen_ga, true, num_points);
    draco::PointAttribute* gen_att = geometry->attribute(gen_att_id);
    for (uint32_t i = 0; i < num_points; ++i) {
        gen_att->SetAttributeValue(draco::AttributeValueIndex(i), generic_data + i * stride);
    }

    if (is_mesh) {
        for (uint32_t i = 0; i < num_faces; ++i) {
            draco::Mesh::Face face;
            face[0] = draco::PointIndex(faces[i * 3]);
            face[1] = draco::PointIndex(faces[i * 3 + 1]);
            face[2] = draco::PointIndex(faces[i * 3 + 2]);
            mesh_storage.SetFace(draco::FaceIndex(i), face);
        }
    }

    draco::Encoder encoder;
    encoder.SetSpeedOptions(encoding_speed, decoding_speed);
    if (!is_mesh) {
        if (encoding_method == 0) {
            encoder.SetEncodingMethod(draco::POINT_CLOUD_SEQUENTIAL_ENCODING);
        } else if (encoding_method == 1) {
            encoder.SetEncodingMethod(draco::POINT_CLOUD_KD_TREE_ENCODING);
        }
    }
    if (position_bits > 0) {
        encoder.SetAttributeQuantization(draco::GeometryAttribute::POSITION, position_bits);
    }
    if (generic_quantization_bits > 0) {
        encoder.SetAttributeQuantization(draco::GeometryAttribute::GENERIC, generic_quantization_bits);
    }

    draco::EncoderBuffer buffer;
    draco::Status status = is_mesh
        ? encoder.EncodeMeshToBuffer(mesh_storage, &buffer)
        : encoder.EncodePointCloudToBuffer(pc_storage, &buffer);
    if (!status.ok()) {
        return nullptr;
    }
    return bytes_from_buffer(buffer);
}

// Times `EncodePointCloudToBuffer` alone on the cloud `source` decodes to,
// `iterations` times, and returns the last encode's bytes. The decode of
// `source`, the encoder, its options and the output buffer are all outside
// the clock, as in `draco_profile_reencode_mesh`. `encoding_method` is 0 for
// the sequential coder and 1 for the kd-tree one; only POSITION is quantized.
// `*total_ns` is the sum over the iterations.
DracoBytes* draco_profile_point_cloud_encode(
    const uint8_t* source,
    size_t source_size,
    int encoding_method,
    int encoding_speed,
    int decoding_speed,
    int position_bits,
    uint32_t iterations,
    int64_t* total_ns
) {
    if (iterations == 0 || source == nullptr || total_ns == nullptr) {
        return nullptr;
    }
    draco::DecoderBuffer input;
    input.Init(reinterpret_cast<const char*>(source), source_size);
    draco::Decoder decoder;
    auto decoded = decoder.DecodePointCloudFromBuffer(&input);
    if (!decoded.ok()) {
        return nullptr;
    }
    const auto cloud = std::move(decoded).value();

    *total_ns = 0;
    DracoBytes* last = nullptr;
    for (uint32_t iter = 0; iter < iterations; ++iter) {
        draco::Encoder encoder;
        encoder.SetSpeedOptions(encoding_speed, decoding_speed);
        encoder.SetEncodingMethod(encoding_method == 1
                                      ? draco::POINT_CLOUD_KD_TREE_ENCODING
                                      : draco::POINT_CLOUD_SEQUENTIAL_ENCODING);
        encoder.SetAttributeQuantization(draco::GeometryAttribute::POSITION, position_bits);
        draco::EncoderBuffer buffer;

        const auto start = std::chrono::steady_clock::now();
        const draco::Status status = encoder.EncodePointCloudToBuffer(*cloud, &buffer);
        const auto end = std::chrono::steady_clock::now();
        if (!status.ok()) {
            delete last;
            return nullptr;
        }
        *total_ns += std::chrono::duration_cast<std::chrono::nanoseconds>(end - start).count();
        delete last;
        last = bytes_from_buffer(buffer);
    }
    return last;
}

// Times `DecodePointCloudFromBuffer` alone on `stream`, `iterations` times;
// the buffer and decoder are built outside the clock, as in
// `draco_profile_decode`. `*total_ns` is the sum over the iterations.
int draco_profile_point_cloud_decode(
    const uint8_t* stream,
    size_t stream_size,
    uint32_t iterations,
    int64_t* total_ns,
    uint32_t* num_points
) {
    if (iterations == 0 || stream == nullptr || total_ns == nullptr || num_points == nullptr) {
        return -1;
    }
    *total_ns = 0;
    for (uint32_t iter = 0; iter < iterations; ++iter) {
        draco::DecoderBuffer buffer;
        buffer.Init(reinterpret_cast<const char*>(stream), stream_size);
        draco::Decoder decoder;

        const auto start = std::chrono::steady_clock::now();
        auto result = decoder.DecodePointCloudFromBuffer(&buffer);
        const auto end = std::chrono::steady_clock::now();
        if (!result.ok()) {
            return -1;
        }
        *total_ns += std::chrono::duration_cast<std::chrono::nanoseconds>(end - start).count();
        *num_points = result.value()->num_points();
    }
    return 0;
}
} // extern "C"

// Time CornerTable::Create alone, the C++ side of the Rust-only construction
// benchmark.
//
// Corner-table construction is about 45% of a position-only Rust encode, and
// nothing had ever compared it against the C++ it was ported from -- a whole
// encode compares the stage together with everything around it. The face array
// is built once, outside the timed loop, matching what the Rust side does and
// what both encoders do before they reach the table.
extern "C" int draco_profile_corner_table(
    uint32_t num_faces,
    const uint32_t* faces,
    uint32_t iterations,
    int64_t* out_us,
    uint32_t* out_num_vertices,
    uint32_t* out_num_degenerated
) {
    if (iterations == 0 || num_faces == 0 || faces == nullptr) {
        return -1;
    }

    draco::IndexTypeVector<draco::FaceIndex, draco::CornerTable::FaceType> face_vec(num_faces);
    for (uint32_t f = 0; f < num_faces; ++f) {
        for (int i = 0; i < 3; ++i) {
            face_vec[draco::FaceIndex(f)][i] = draco::VertexIndex(faces[3 * f + i]);
        }
    }

    // Warm up: the first build faults in the pages every later one reuses.
    for (int i = 0; i < 3; ++i) {
        if (draco::CornerTable::Create(face_vec) == nullptr) {
            return -1;
        }
    }

    int64_t total_ns = 0;
    for (uint32_t iter = 0; iter < iterations; ++iter) {
        auto start = std::chrono::steady_clock::now();
        auto ct = draco::CornerTable::Create(face_vec);
        auto end = std::chrono::steady_clock::now();
        if (ct == nullptr) {
            return -1;
        }
        total_ns += std::chrono::duration_cast<std::chrono::nanoseconds>(end - start).count();
        *out_num_vertices = static_cast<uint32_t>(ct->num_vertices());
        *out_num_degenerated = static_cast<uint32_t>(ct->NumDegeneratedFaces());
    }
    *out_us = (total_ns / iterations + 500) / 1000;
    return 0;
}
