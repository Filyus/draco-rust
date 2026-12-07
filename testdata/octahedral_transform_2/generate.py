"""Builds the octahedral transform 2 fixtures and their C++ goldens.

Run from anywhere with the Draco 1.5.9 CLIs given as arguments:

    python -I generate.py <draco-1.5.9 encoder> <draco-1.5.9 decoder> <work dir>

The Draco 1.5.9 encoder does not select the non-canonical octahedral transform
(id 2); releases before 0.10.0 did, in pre-2.2 streams. So each fixture starts
as a stream the unmodified 1.5.9 encoder writes with the canonicalized
transform (id 3) and is then rewritten in two places: the attribute's
transform byte becomes 2, and the four `center_value` bytes after
`max_quantized_value` are removed, because transform 2 omits them from
bitstream 2.2. The corrections are left as they are; the decoder now applies
them without the canonical-octant rotation, which is the arithmetic under test.

Each rewritten stream is decoded by the unmodified 1.5.9 CLI to binary PLY; the
golden is its normals, one little-endian f32 triplet per point, in point order.
"""

import math
import os
import struct
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))

PREDICTION_DIFFERENCE = 0
MESH_PREDICTION_GEOMETRIC_NORMAL = 6
TRANSFORM_NORMAL_OCTAHEDRON = 2
TRANSFORM_NORMAL_OCTAHEDRON_CANONICALIZED = 3
NORMAL_BITS = 10


def icosphere(levels):
    t = (1 + 5**0.5) / 2
    verts = [
        [-1, t, 0], [1, t, 0], [-1, -t, 0], [1, -t, 0],
        [0, -1, t], [0, 1, t], [0, -1, -t], [0, 1, -t],
        [t, 0, -1], [t, 0, 1], [-t, 0, -1], [-t, 0, 1],
    ]
    faces = [
        (0, 11, 5), (0, 5, 1), (0, 1, 7), (0, 7, 10), (0, 10, 11),
        (1, 5, 9), (5, 11, 4), (11, 10, 2), (10, 7, 6), (7, 1, 8),
        (3, 9, 4), (3, 4, 2), (3, 2, 6), (3, 6, 8), (3, 8, 9),
        (4, 9, 5), (2, 4, 11), (6, 2, 10), (8, 6, 7), (9, 8, 1),
    ]
    for _ in range(levels):
        mid = {}

        def midpoint(a, b):
            key = (min(a, b), max(a, b))
            if key not in mid:
                verts.append([(verts[a][i] + verts[b][i]) / 2 for i in range(3)])
                mid[key] = len(verts) - 1
            return mid[key]

        sub_faces = []
        for a, b, c in faces:
            ab, bc, ca = midpoint(a, b), midpoint(b, c), midpoint(c, a)
            sub_faces += [(a, ab, ca), (b, bc, ab), (c, ca, bc), (ab, bc, ca)]
        faces = sub_faces
    out = []
    for v in verts:
        r = math.sqrt(sum(x * x for x in v))
        out.append([x / r for x in v])
    return out, faces


def write_obj(path, verts, faces):
    """Normals lean off the radius by a fixed per-vertex twist, so neighbouring
    normals differ and every octant and both diamond halves are reached."""
    with open(path, "w", newline="\n") as f:
        for v in verts:
            f.write("v %.6f %.6f %.6f\n" % tuple(v))
        for i, v in enumerate(verts):
            a = 0.9 * i
            n = [v[0] + 0.3 * math.cos(a), v[1] + 0.3 * math.sin(a), v[2] - 0.2 * math.cos(2 * a)]
            r = math.sqrt(sum(x * x for x in n))
            f.write("vn %.6f %.6f %.6f\n" % tuple(x / r for x in n))
        for a, b, c in faces:
            f.write("f %d//%d %d//%d %d//%d\n" % (a + 1, a + 1, b + 1, b + 1, c + 1, c + 1))
        f.flush()
        os.fsync(f.fileno())


def find_once(data, needle, what):
    first = data.find(needle)
    if first < 0 or data.find(needle, first + 1) >= 0:
        raise SystemExit("%s: expected exactly one match of %s" % (what, needle.hex()))
    return first


def to_transform_2(data, method, name):
    """Rewrites the normal attribute's transform 3 as transform 2 (v2.2 layout)."""
    assert data[:5] == b"DRACO" and data[5:7] == b"\x02\x02", name
    selector = bytes([method, TRANSFORM_NORMAL_OCTAHEDRON_CANONICALIZED])
    at = find_once(data, selector, name + " transform selector")
    max_value = (1 << NORMAL_BITS) - 1
    params = struct.pack("<ii", max_value, max_value // 2)
    params_at = find_once(data, params, name + " transform data")
    assert at < params_at, name
    out = bytearray(data)
    del out[params_at + 4 : params_at + 8]
    out[at + 1] = TRANSFORM_NORMAL_OCTAHEDRON
    return bytes(out)


def ply_normals(path):
    with open(path, "rb") as f:
        data = f.read()
    end = data.index(b"end_header\n") + len(b"end_header\n")
    header = data[:end].decode("ascii").splitlines()
    assert "format binary_little_endian 1.0" in header, header
    props, count, in_vertex = [], 0, False
    sizes = {"float": 4, "float32": 4, "int": 4, "int32": 4, "uchar": 1, "uint8": 1}
    for line in header:
        p = line.split()
        if p[0] == "element":
            in_vertex = p[1] == "vertex"
            if in_vertex:
                count = int(p[2])
        elif p[0] == "property" and in_vertex:
            props.append((p[-1], sizes[p[1]]))
    stride = sum(s for _, s in props)
    offs, o = {}, 0
    for name, s in props:
        offs[name] = o
        o += s
    return [
        tuple(
            struct.unpack_from("<I", data, end + i * stride + offs[k])[0]
            for k in ("nx", "ny", "nz")
        )
        for i in range(count)
    ]


def run(*args):
    subprocess.run(args, check=True, stdout=subprocess.DEVNULL)


def main():
    encoder, decoder, work = sys.argv[1:4]
    os.makedirs(work, exist_ok=True)
    verts, faces = icosphere(2)
    obj = os.path.join(work, "icosphere.obj")
    write_obj(obj, verts, faces)

    jobs = [
        # Speed 10: sequential connectivity, normals by difference.
        ("-cl", "0", PREDICTION_DIFFERENCE, "icosphere.sequential.transform_2.drc"),
        # Speed 3: Edgebreaker, normals by geometric normal prediction.
        ("-cl", "7", MESH_PREDICTION_GEOMETRIC_NORMAL, "icosphere.edgebreaker.transform_2.drc"),
    ]
    for flag, level, method, name in jobs:
        source = os.path.join(work, name[: -len(".drc")] + ".transform_3.drc")
        run(encoder, "-i", obj, flag, level, "-qn", str(NORMAL_BITS), "-o", source)
        with open(source, "rb") as f:
            data = to_transform_2(f.read(), method, name)
        drc = os.path.join(HERE, name)
        with open(drc, "wb") as f:
            f.write(data)
            f.flush()
            os.fsync(f.fileno())
        out = os.path.join(work, name + ".ply")
        run(decoder, "-i", drc, "-o", out)
        normals = ply_normals(out)
        golden = os.path.join(HERE, name[: -len(".drc")] + ".normals_golden.bin")
        with open(golden, "wb") as f:
            for n in normals:
                f.write(struct.pack("<3I", *n))
            f.flush()
            os.fsync(f.fileno())
        print(name, len(data), "bytes,", len(normals), "normals")


if __name__ == "__main__":
    main()
