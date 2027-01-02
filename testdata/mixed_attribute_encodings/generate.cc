// Writes the fixtures in this directory with the C++ Draco encoder and decoder.
// README.md says what they hold and how to build this.
#include <cstdint>
#include <cstdio>
#include <fstream>
#include <string>
#include <vector>

#include "draco/compression/decode.h"
#include "draco/compression/expert_encode.h"
#include "draco/mesh/mesh.h"

namespace {

constexpr int kSide = 5;
constexpr int kPoints = kSide * kSide;

template <typename T>
int Add(draco::Mesh *mesh, draco::GeometryAttribute::Type type,
        draco::DataType data_type, int components,
        const std::vector<T> &values) {
  draco::GeometryAttribute attribute;
  attribute.Init(type, nullptr, components, data_type, false,
                 sizeof(T) * components, 0);
  const int id = mesh->AddAttribute(attribute, true, kPoints);
  for (int i = 0; i < kPoints; ++i) {
    mesh->attribute(id)->SetAttributeValue(draco::AttributeValueIndex(i),
                                           &values[i * components]);
  }
  return id;
}

template <typename T>
void Append(std::vector<char> *out, const T *values, size_t count) {
  const char *bytes = reinterpret_cast<const char *>(values);
  out->insert(out->end(), bytes, bytes + sizeof(T) * count);
}

bool Write(const std::string &path, const char *data, size_t size) {
  std::ofstream file(path, std::ios::binary);
  file.write(data, size);
  return file.good();
}

}  // namespace

int main(int argc, char **argv) {
  if (argc != 2) {
    std::fprintf(stderr, "usage: generate <output dir>\n");
    return 2;
  }

  // Every component differs from its neighbours, so that reading an attribute
  // from the wrong offset changes its values.
  std::vector<float> positions, normals, uvs;
  std::vector<uint8_t> tangents, colors;
  for (int i = 0; i < kPoints; ++i) {
    const int x = i % kSide, y = i / kSide;
    positions.insert(positions.end(), {x + 0.1f, y * 0.7f, (i * 7 % 11) / 3.f});
    normals.insert(normals.end(), {(i * 5 % 13) / 13.f, (i * 3 % 17) / -17.f,
                                   (i * 11 % 19) / 19.f});
    uvs.insert(uvs.end(), {x / 4.f, 1.f - y / 4.f});
    for (int c = 0; c < 4; ++c) {
      tangents.push_back(static_cast<uint8_t>(i * 37 + c * 61));
      colors.push_back(static_cast<uint8_t>(255 - i * 9 - c * 23));
    }
  }

  draco::Mesh mesh;
  mesh.set_num_points(kPoints);
  for (int y = 0; y + 1 < kSide; ++y) {
    for (int x = 0; x + 1 < kSide; ++x) {
      const draco::PointIndex a(y * kSide + x), b(a + 1), c(a + kSide),
          d(c + 1);
      mesh.AddFace({a, b, c});
      mesh.AddFace({b, d, c});
    }
  }
  using Attribute = draco::GeometryAttribute;
  Add(&mesh, Attribute::POSITION, draco::DT_FLOAT32, 3, positions);
  const int normal =
      Add(&mesh, Attribute::GENERIC, draco::DT_FLOAT32, 3, normals);
  Add(&mesh, Attribute::TEX_COORD, draco::DT_FLOAT32, 2, uvs);
  Add(&mesh, Attribute::GENERIC, draco::DT_UINT8, 4, tangents);
  Add(&mesh, Attribute::COLOR, draco::DT_UINT8, 4, colors);

  draco::ExpertEncoder encoder(mesh);
  encoder.SetEncodingMethod(draco::MESH_SEQUENTIAL_ENCODING);
  encoder.SetAttributeQuantization(normal, 10);
  draco::EncoderBuffer encoded;
  if (!encoder.EncodeToBuffer(&encoded).ok()) return 1;

  draco::DecoderBuffer input;
  input.Init(encoded.data(), encoded.size());
  auto result = draco::Decoder().DecodeMeshFromBuffer(&input);
  if (!result.ok()) return 1;
  const draco::Mesh &decoded = *result.value();

  std::vector<char> golden;
  for (int id = 0; id < decoded.num_attributes(); ++id) {
    const draco::PointAttribute *attribute = decoded.attribute(id);
    std::vector<char> value(attribute->byte_stride());
    for (draco::PointIndex p(0); p < decoded.num_points(); ++p) {
      attribute->GetMappedValue(p, value.data());
      Append(&golden, value.data(), value.size());
    }
  }
  for (draco::FaceIndex f(0); f < decoded.num_faces(); ++f) {
    for (int c = 0; c < 3; ++c) {
      const uint32_t index = decoded.face(f)[c].value();
      Append(&golden, &index, 1);
    }
  }

  const std::string stem = std::string(argv[1]) + "/grid.sequential";
  return Write(stem + ".drc", encoded.data(), encoded.size()) &&
                 Write(stem + ".golden.bin", golden.data(), golden.size())
             ? 0
             : 1;
}
