const fs = require('node:fs');
const path = require('node:path');
const { pathToFileURL } = require('node:url');
const assert = require('node:assert/strict');
const repo = process.cwd();
const draco = require(path.join(repo, 'web/node_modules/draco3d'));
const BASE = 'KHR_gaussian_splatting';
const CHILD = 'TEST_gaussian_splatting_compression_draco';
const MESH = 'KHR_draco_mesh_compression';
const INSTANCING = 'EXT_mesh_gpu_instancing';
function read(file) {
    const b = fs.readFileSync(file);
    const end = 20 + b.readUInt32LE(12);
    return [JSON.parse(b.subarray(20, end)), b.subarray(end + 8)];
}
function chunk(bytes, type, pad) {
    const out = Buffer.alloc(8 + Math.ceil(bytes.length / 4) * 4, pad);
    out.writeUInt32LE(out.length - 8);
    out.write(type, 4);
    bytes.copy(out, 8);
    return out;
}
const [doc, box] = read('testdata/Box/glTF_Binary/Box_Draco.glb');
const kd = process.argv[2] === 'kd';
const [cloud, bytes] = read(path.join(__dirname, 'target', kd ? 'cloud-kd.glb' : 'cloud.glb'));
const p = cloud.meshes[0].primitives[0];
if (kd && p.extensions[MESH]) {
    // Forge negative vectors that the experimental writer rejects.
    p.extensions[BASE].extensions = { [CHILD]: p.extensions[MESH] };
    delete p.extensions[MESH];
}
const compressed = p.extensions[BASE].extensions[CHILD];
compressed.bufferView = doc.bufferViews.length;
doc.bufferViews.push({
    buffer: 0,
    byteOffset: box.length,
    byteLength: cloud.bufferViews[0].byteLength,
});
for (const key of Object.keys(p.attributes)) p.attributes[key] += doc.accessors.length;
doc.accessors.push(...cloud.accessors);
doc.meshes.push(cloud.meshes[0]);
doc.nodes.push({ mesh: 1 }, { mesh: 1, rotation: [0, 0, 1, 0], translation: [10, 0, 0] });
doc.scenes[0].nodes.push(2, 3);
doc.extensionsRequired = [MESH, BASE, CHILD];
doc.extensionsUsed = [...doc.extensionsRequired];
const bin = Buffer.concat([box, bytes]);
doc.buffers = [{ byteLength: bin.length }];
const json = chunk(Buffer.from(JSON.stringify(doc)), 'JSON', 32);
const data = chunk(bin, 'BIN\0', 0);
const header = Buffer.alloc(12);
header.write('glTF');
header.writeUInt32LE(2, 4);
header.writeUInt32LE(12 + json.length + data.length, 8);
const file = path.join(__dirname, kd ? 'target/mixed-kd.glb' : 'mixed.glb');
fs.writeFileSync(file, Buffer.concat([header, json, data]));

function unitQuaternion(Quaternion, values) {
    assert.equal(values.length, 4);
    assert.ok(values.every(Number.isFinite) && Math.hypot(...values) > 0, 'nonzero finite rotation');
    const q = new Quaternion(...values).normalize();
    assert.ok(Math.abs(q.length() - 1) <= 2 * Number.EPSILON, 'unit rotation');
    return q;
}

function localMatrix({ Matrix4, Quaternion, Vector3 }, node) {
    const { translation = [0, 0, 0], rotation = [0, 0, 0, 1], scale = [1, 1, 1], matrix } = node;
    if (matrix) return new Matrix4().fromArray(matrix);
    return new Matrix4().compose(new Vector3(...translation), unitQuaternion(Quaternion, rotation), new Vector3(...scale));
}

function splatPlacements(three, scene, binary, meshIndex) {
    const supported = new Set([BASE, CHILD, MESH, INSTANCING]);
    for (const extension of scene.extensionsRequired) {
        assert.ok(supported.has(extension), `unsupported required extension ${extension}`);
    }
    for (const extension of [BASE, CHILD]) {
        assert.ok(scene.extensionsUsed.includes(extension) && scene.extensionsRequired.includes(extension));
    }

    const placements = [];
    const walk = (index, parent) => {
        const node = scene.nodes[index];
        const world = parent.clone().multiply(localMatrix(three, node));
        if (node.mesh === meshIndex) {
            const attributes = node.extensions?.[INSTANCING]?.attributes;
            if (!attributes) placements.push(world);
            else {
                const read = {};
                let count;
                for (const [semantic, accessorIndex] of Object.entries(attributes)) {
                    const accessor = scene.accessors[accessorIndex];
                    const view = scene.bufferViews[accessor.bufferView];
                    const width = semantic === 'ROTATION' ? 4 : 3;
                    assert.equal(accessor.type, `VEC${width}`);
                    // The interoperability fixture uses Float32 instance TRS.
                    assert.equal(accessor.componentType, 5126);
                    const start = (view.byteOffset ?? 0) + (accessor.byteOffset ?? 0);
                    const stride = view.byteStride ?? width * 4;
                    count ??= accessor.count;
                    assert.equal(accessor.count, count);
                    read[semantic.toLowerCase()] = (i) => Array.from({ length: width }, (_, c) =>
                        binary.readFloatLE(start + i * stride + c * 4));
                }
                for (let i = 0; i < count; i++) {
                    const trs = Object.fromEntries(Object.entries(read).map(([key, at]) => [key, at(i)]));
                    placements.push(world.clone().multiply(localMatrix(three, trs)));
                }
            }
        }
        for (const child of node.children ?? []) walk(child, world);
    };
    for (const root of scene.scenes[scene.scene ?? 0].nodes) walk(root, new three.Matrix4());
    return placements;
}

function verifyPlacements(three, scene, binary, meshIndex, positions, sh) {
    const { Matrix4, Vector3 } = three;
    const plain = splatPlacements(three, scene, binary, meshIndex);
    assert.equal(plain.length, 2, 'two node placements');
    const instanced = structuredClone(scene);
    const roots = instanced.scenes[instanced.scene].nodes;
    const splatNodes = roots.filter((index) => instanced.nodes[index].mesh === meshIndex);
    assert.equal(splatNodes.length, 2);
    const attributes = {};
    const chunks = [binary];
    let offset = binary.length;
    for (const [semantic, width, fallback] of [
        ['TRANSLATION', 3, [0, 0, 0]], ['ROTATION', 4, [0, 0, 0, 1]],
    ]) {
        const values = splatNodes.flatMap((index) => scene.nodes[index][semantic.toLowerCase()] ?? fallback);
        const bytes = Buffer.alloc(values.length * 4);
        values.forEach((value, i) => bytes.writeFloatLE(value, i * 4));
        attributes[semantic] = instanced.accessors.length;
        instanced.accessors.push({ bufferView: instanced.bufferViews.length, componentType: 5126, count: 2, type: `VEC${width}` });
        instanced.bufferViews.push({ buffer: 0, byteOffset: offset, byteLength: bytes.length });
        chunks.push(bytes);
        offset += bytes.length;
    }
    instanced.buffers[0].byteLength = offset;
    instanced.extensionsUsed.push(INSTANCING);
    instanced.extensionsRequired.push(INSTANCING);
    instanced.nodes[splatNodes[0]] = { mesh: meshIndex, extensions: { [INSTANCING]: { attributes } } };
    roots.splice(roots.indexOf(splatNodes[1]), 1);
    const instances = splatPlacements(three, instanced, Buffer.concat(chunks), meshIndex);
    assert.deepEqual(instances.map((m) => m.elements), plain.map((m) => m.elements));

    // The sample has identity and a half turn about Z with +10 translation.
    // Check every center and the sign of the degree-one m=+1 response at +X.
    const responseFactor = -Math.sqrt(3 / (4 * Math.PI));
    positions.forEach(([x, y, z], index) => {
        plain.forEach((matrix, i) => {
            const center = new Vector3(x, y, z).applyMatrix4(matrix).toArray();
            const expected = i === 0 ? [x, y, z] : [10 - x, -y, z];
            center.forEach((value, axis) => assert.ok(value === expected[axis], 'world center'));
            const basis = new Matrix4().extractRotation(matrix).transpose();
            const direction = new Vector3(1, 0, 0).transformDirection(basis);
            const response = responseFactor * direction.x * sh[index][0];
            assert.ok(response === responseFactor * (i === 0 ? 1 : -1) * sh[index][0], 'directional SH');
        });
    });
    assert.ok(sh.some(([red]) => red !== 0), 'directional test must exercise nonzero SH');
    instanced.extensionsRequired.push('TEST_unknown_splat_extension');
    assert.throws(() => splatPlacements(three, instanced, binary, meshIndex), /unsupported required extension/);
}

async function verify() {
    const three = await import(pathToFileURL(path.join(repo, 'web/node_modules/three/build/three.module.js')).href);
    const [scene, binary] = read(file);
    const mod = await draco.createDecoderModule({});
    const source = JSON.parse(fs.readFileSync('testdata/GaussianSplats/tiny-splat.gltf'));
    const raw = fs.readFileSync('testdata/GaussianSplats/tiny-splat.bin');
    for (const [meshIndex, mesh] of scene.meshes.entries()) {
        const prim = mesh.primitives[0];
        const splat = prim.mode === 0;
        const ext = splat ? prim.extensions[BASE].extensions[CHILD] : prim.extensions[MESH];
        if (splat) {
            assert.equal(prim.indices, undefined);
            assert.deepEqual(Object.keys(ext.attributes).sort(), Object.keys(prim.attributes).sort());
        }
        const view = scene.bufferViews[ext.bufferView];
        const buf = new mod.DecoderBuffer();
        buf.Init(
            binary.subarray(view.byteOffset, view.byteOffset + view.byteLength),
            view.byteLength,
        );
        const dec = new mod.Decoder();
        const geo = splat ? new mod.PointCloud() : new mod.Mesh();
        assert.equal(
            dec.GetEncodedGeometryType(buf),
            splat ? mod.POINT_CLOUD : mod.TRIANGULAR_MESH,
        );
        assert.ok(
            (splat
                ? dec.DecodeBufferToPointCloud(buf, geo)
                : dec.DecodeBufferToMesh(buf, geo)
            ).ok(),
        );
        if (!splat) assert.equal(geo.num_faces() * 3, scene.accessors[prim.indices].count);
        const decoded = {};
        for (const [semantic, id] of Object.entries(ext.attributes)) {
            const a = scene.accessors[prim.attributes[semantic]];
            const attr = dec.GetAttributeByUniqueId(geo, id);
            assert.ok(attr.ptr);
            assert.equal(a.count, geo.num_points());
            if (!splat) continue;
            assert.equal(a.bufferView, undefined);
            assert.equal(a.componentType, 5126);
            assert.equal(attr.data_type(), mod.DT_FLOAT32);
            const components = { SCALAR: 1, VEC3: 3, VEC4: 4 }[a.type];
            assert.equal(attr.num_components(), components);
            const values = new mod.DracoFloat32Array();
            assert.ok(dec.GetAttributeFloatForAllPoints(geo, attr, values));
            const original = source.accessors[source.meshes[0].primitives[0].attributes[semantic]];
            const stride = source.bufferViews[original.bufferView].byteStride;
            decoded[semantic] = Array.from({ length: a.count }, (_, i) =>
                Array.from({ length: components }, (_, c) => {
                    const value = values.GetValue(i * components + c);
                    assert.equal(value, raw.readFloatLE(i * stride + original.byteOffset + c * 4));
                    return value;
                }));
            mod.destroy(values);
        }
        mod.destroy(geo);
        mod.destroy(dec);
        mod.destroy(buf);
        if (splat) {
            decoded[BASE + ':ROTATION'].forEach((values) => unitQuaternion(three.Quaternion, values));
            verifyPlacements(three, scene, binary, meshIndex, decoded.POSITION, decoded[BASE + ':SH_DEGREE_1_COEF_2']);
        }
    }
    console.log(
        'Mixed GLB independently decoded. All splat values match source; node and GPU-instance centers and SH agree.',
    );
}
if (!kd)
    verify().catch((error) => {
        console.error(error);
        process.exitCode = 1;
    });
