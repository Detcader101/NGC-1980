// glbread.mjs: read the rifle's GLB back without Blender and report what is really in it.
//   node native/tools/arms/glbread.mjs native/assets/arms/m21.glb [--json out.json]
import { readFileSync, writeFileSync } from 'node:fs';

const path = process.argv[2];
const buf = readFileSync(path);
if (buf.readUInt32LE(0) !== 0x46546c67) throw new Error('not a GLB');
let off = 12, json = null, bin = null;
while (off < buf.length) {
  const len = buf.readUInt32LE(off), type = buf.readUInt32LE(off + 4);
  const chunk = buf.subarray(off + 8, off + 8 + len);
  if (type === 0x4e4f534a) json = JSON.parse(chunk.toString('utf8'));
  else if (type === 0x004e4942) bin = chunk;
  off += 8 + len;
}
const acc = json.accessors;
const meshTris = (m) => m.primitives.reduce((a, p) => a + (p.indices !== undefined ? acc[p.indices].count : acc[p.attributes.POSITION].count) / 3, 0);
const meshes = json.meshes.map((m) => ({ name: m.name, triangles: meshTris(m), primitives: m.primitives.length,
  materials: m.primitives.map((p) => json.materials?.[p.material]?.name), morphs: (m.primitives[0].targets || []).length,
  attributes: Object.keys(m.primitives[0].attributes) }));
const nodes = json.nodes.map((n, i) => ({ i, name: n.name, mesh: n.mesh !== undefined ? json.meshes[n.mesh].name : null,
  t: n.translation, r: n.rotation, s: n.scale, children: (n.children || []).map((c) => json.nodes[c].name) }));
const tris = (pre) => nodes.filter((n) => n.mesh && n.name.startsWith(pre)).reduce((a, n) => a + meshTris(json.meshes.find((m) => m.name === n.mesh)), 0);
const images = (json.images || []).map((im) => {
  const bv = json.bufferViews[im.bufferView]; const b = bin.subarray(bv.byteOffset || 0, (bv.byteOffset || 0) + bv.byteLength);
  let w, h;
  if (im.mimeType === 'image/png') { w = b.readUInt32BE(16); h = b.readUInt32BE(20); }
  else { let i = 2; while (i < b.length) { if (b[i] !== 0xff) { i++; continue; } const m = b[i + 1], l = b.readUInt16BE(i + 2);
    if (m >= 0xc0 && m <= 0xc3) { h = b.readUInt16BE(i + 5); w = b.readUInt16BE(i + 7); break; } i += 2 + l; } }
  return { name: im.name, mime: im.mimeType, w, h, bytes: b.length };
});
let min = [Infinity, Infinity, Infinity], max = [-Infinity, -Infinity, -Infinity];
for (const m of json.meshes) for (const p of m.primitives) { const a = acc[p.attributes.POSITION]; for (let k = 0; k < 3; k++) { min[k] = Math.min(min[k], a.min[k]); max[k] = Math.max(max[k], a.max[k]); } }
const report = { file: path, bytes: buf.length, generator: json.asset.generator,
  triangles: { near: tris('lod0_'), lod1: tris('m21_lod1'), lod2: tris('m21_lod2') },
  materials: (json.materials || []).map((m) => m.name), images, bounds_local: { min, max },
  scenes: json.scenes.map((s) => s.nodes.map((i) => json.nodes[i].name)),
  nodes: nodes.map(({ name, mesh, t, r, children }) => ({ name, mesh, t, r, children })), meshes };
console.log(JSON.stringify({ bytes: report.bytes, triangles: report.triangles, materials: report.materials,
  images: report.images.map((i) => `${i.name} ${i.w}x${i.h} ${i.mime} ${i.bytes}`), scenes: report.scenes,
  morph_meshes: meshes.filter((m) => m.morphs).map((m) => m.name) }, null, 1));
const j = process.argv.indexOf('--json');
if (j > 0) writeFileSync(process.argv[j + 1], JSON.stringify(report, null, 1));
