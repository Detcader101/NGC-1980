// gltf.mjs: a small reader for the Poly Haven glTFs (fetch.mjs), our own code: the JSON, the .bin, and the triangle
// meshes of the scene with their node transforms applied (positions, normals, UVs, indices per primitive). Only what
// these files use: float positions / normals / UVs, unsigned indices, node matrices or TRS. Run as a script it prints
// what an asset holds (nodes, primitives, materials, bounds):
//   node native/tools/models/gltf.mjs <id>
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

export const HERE = path.dirname(fileURLToPath(import.meta.url));
export const SRC = path.join(HERE, 'src');

const COMP = { 5120: Int8Array, 5121: Uint8Array, 5122: Int16Array, 5123: Uint16Array, 5125: Uint32Array, 5126: Float32Array };
const NCOMP = { SCALAR: 1, VEC2: 2, VEC3: 3, VEC4: 4, MAT4: 16 };

export function loadGltf(id) {
  const dir = path.join(SRC, id);
  const g = JSON.parse(fs.readFileSync(path.join(dir, `${id}.gltf`), 'utf8'));
  const bufs = g.buffers.map(b => {
    const f = path.resolve(dir, b.uri);
    if (!f.startsWith(dir + path.sep)) throw new Error('buffer outside the folder');
    return fs.readFileSync(f);
  });
  const acc = i => {
    const a = g.accessors[i], v = g.bufferViews[a.bufferView], n = NCOMP[a.type], T = COMP[a.componentType];
    const buf = bufs[v.buffer], off = (v.byteOffset || 0) + (a.byteOffset || 0);
    const stride = v.byteStride || n * T.BYTES_PER_ELEMENT;
    const out = new Float64Array(a.count * n);
    const dv = new DataView(buf.buffer, buf.byteOffset, buf.byteLength);
    const get = { 5126: o => dv.getFloat32(o, true), 5125: o => dv.getUint32(o, true), 5123: o => dv.getUint16(o, true), 5121: o => dv.getUint8(o), 5122: o => dv.getInt16(o, true), 5120: o => dv.getInt8(o) }[a.componentType];
    for (let k = 0; k < a.count; k++) for (let c = 0; c < n; c++) {
      let x = get(off + k * stride + c * T.BYTES_PER_ELEMENT);
      if (a.normalized) x = a.componentType === 5121 ? x / 255 : a.componentType === 5123 ? x / 65535 : x;
      out[k * n + c] = x;
    }
    return out;
  };
  return { g, dir, acc };
}

// 4x4 column-major helpers
const mul = (a, b) => { const o = new Array(16).fill(0); for (let c = 0; c < 4; c++) for (let r = 0; r < 4; r++) for (let k = 0; k < 4; k++) o[c * 4 + r] += a[k * 4 + r] * b[c * 4 + k]; return o; };
const trs = n => {
  if (n.matrix) return n.matrix.slice();
  const [tx, ty, tz] = n.translation || [0, 0, 0], [x, y, z, w] = n.rotation || [0, 0, 0, 1], [sx, sy, sz] = n.scale || [1, 1, 1];
  return [
    (1 - 2 * (y * y + z * z)) * sx, (2 * (x * y + z * w)) * sx, (2 * (x * z - y * w)) * sx, 0,
    (2 * (x * y - z * w)) * sy, (1 - 2 * (x * x + z * z)) * sy, (2 * (y * z + x * w)) * sy, 0,
    (2 * (x * z + y * w)) * sz, (2 * (y * z - x * w)) * sz, (1 - 2 * (x * x + y * y)) * sz, 0,
    tx, ty, tz, 1,
  ];
};

// Every primitive of the default scene, in world space: { node, mesh, material, pos, nor, uv, idx }
export function primitives(id) {
  const { g, acc } = loadGltf(id);
  const out = [];
  const visit = (ni, parent) => {
    const n = g.nodes[ni], m = mul(parent, trs(n));
    if (n.mesh !== undefined) {
      const nm = [m[0], m[1], m[2], m[4], m[5], m[6], m[8], m[9], m[10]];   // (uniform scale and rotation: the normal matrix is the same up to length)
      for (const p of g.meshes[n.mesh].primitives) {
        if ((p.mode ?? 4) !== 4) continue;
        const P = acc(p.attributes.POSITION), N = p.attributes.NORMAL !== undefined ? acc(p.attributes.NORMAL) : null;
        const UV = p.attributes.TEXCOORD_0 !== undefined ? acc(p.attributes.TEXCOORD_0) : null;
        const cnt = P.length / 3;
        const I = p.indices !== undefined ? acc(p.indices) : Float64Array.from({ length: cnt }, (_, i) => i);
        const pos = new Float64Array(cnt * 3), nor = new Float64Array(cnt * 3);
        for (let i = 0; i < cnt; i++) {
          const [x, y, z] = [P[i * 3], P[i * 3 + 1], P[i * 3 + 2]];
          pos[i * 3] = m[0] * x + m[4] * y + m[8] * z + m[12];
          pos[i * 3 + 1] = m[1] * x + m[5] * y + m[9] * z + m[13];
          pos[i * 3 + 2] = m[2] * x + m[6] * y + m[10] * z + m[14];
          if (N) {
            const [a, b, c] = [N[i * 3], N[i * 3 + 1], N[i * 3 + 2]];
            const v = [nm[0] * a + nm[3] * b + nm[6] * c, nm[1] * a + nm[4] * b + nm[7] * c, nm[2] * a + nm[5] * b + nm[8] * c];
            const l = Math.hypot(...v) || 1;
            nor.set([v[0] / l, v[1] / l, v[2] / l], i * 3);
          }
        }
        out.push({ node: n.name || String(ni), mesh: g.meshes[n.mesh].name, material: p.material, pos, nor, uv: UV, idx: Uint32Array.from(I) });
      }
    }
    for (const c of n.children || []) visit(c, m);
  };
  const scene = g.scenes[g.scene || 0];
  const I = [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1];
  for (const r of scene.nodes) visit(r, I);
  return { g, prims: out };
}

export function bounds(pos) {
  const lo = [Infinity, Infinity, Infinity], hi = [-Infinity, -Infinity, -Infinity];
  for (let i = 0; i < pos.length; i += 3) for (let c = 0; c < 3; c++) { lo[c] = Math.min(lo[c], pos[i + c]); hi[c] = Math.max(hi[c], pos[i + c]); }
  return { lo, hi };
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const id = process.argv[2];
  const { g, prims } = primitives(id);
  console.log(id, 'materials:', g.materials.map((m, i) => `${i}:${m.name} alpha=${m.alphaMode || 'OPAQUE'} ds=${!!m.doubleSided} tex=${JSON.stringify(Object.fromEntries(Object.entries(m.pbrMetallicRoughness || {}).filter(([k]) => /Texture/.test(k)).map(([k, v]) => [k, g.images[g.textures[v.index].source].uri])))} nor=${m.normalTexture ? g.images[g.textures[m.normalTexture.index].source].uri : '-'}`).join(' | '));
  for (const p of prims) {
    const b = bounds(p.pos);
    console.log(`  node ${p.node} mesh ${p.mesh} mat ${p.material} verts ${p.pos.length / 3} tris ${p.idx.length / 3} lo ${b.lo.map(v => v.toFixed(3))} hi ${b.hi.map(v => v.toFixed(3))}`);
  }
}
