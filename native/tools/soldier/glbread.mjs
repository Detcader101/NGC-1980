// glbread.mjs: read a GLB back without Blender and report what is really in it.
//   node native/tools/soldier/glbread.mjs native/assets/soldier/soldier.glb [--json out.json]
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
function imageSize(img) {
  const bv = json.bufferViews[img.bufferView];
  const b = bin.subarray(bv.byteOffset || 0, (bv.byteOffset || 0) + bv.byteLength);
  if (img.mimeType === 'image/png') return { w: b.readUInt32BE(16), h: b.readUInt32BE(20), bytes: b.length };
  let i = 2;
  while (i < b.length) {             // JPEG: find a SOF marker
    if (b[i] !== 0xff) { i++; continue; }
    const m = b[i + 1], l = b.readUInt16BE(i + 2);
    if (m >= 0xc0 && m <= 0xc3) return { w: b.readUInt16BE(i + 7), h: b.readUInt16BE(i + 5), bytes: b.length };
    i += 2 + l;
  }
  return { bytes: b.length };
}
const meshes = json.meshes.map((m) => {
  let tris = 0, verts = 0; const mats = [];
  const min = [Infinity, Infinity, Infinity], max = [-Infinity, -Infinity, -Infinity];
  for (const p of m.primitives) {
    const pos = acc[p.attributes.POSITION];
    verts += pos.count;
    tris += (p.indices !== undefined ? acc[p.indices].count : pos.count) / 3;
    for (let k = 0; k < 3; k++) { min[k] = Math.min(min[k], pos.min[k]); max[k] = Math.max(max[k], pos.max[k]); }
    mats.push(json.materials?.[p.material]?.name);
    if (!p.attributes.JOINTS_0 || !p.attributes.WEIGHTS_0) mats.push('(NOT SKINNED)');
  }
  return { name: m.name, triangles: tris, vertices: verts, materials: mats, min, max };
});
const skins = (json.skins || []).map((s) => ({ name: s.name, joints: s.joints.length }));
const nodesWithScale = json.nodes.filter((n) => n.scale && n.scale.some((x) => Math.abs(x - 1) > 1e-6)).map((n) => n.name);
const images = (json.images || []).map((im) => ({ name: im.name, mime: im.mimeType, ...imageSize(im) }));
const anims = (json.animations || []).map((a) => ({ name: a.name, channels: a.channels.length,
  frames: acc[a.samplers[0].input].count }));
const sum = (pre) => meshes.filter((m) => m.name.startsWith(pre)).reduce((a, m) => a + m.triangles, 0);
const all = meshes.reduce((a, m) => ({ min: a.min.map((x, k) => Math.min(x, m.min[k])), max: a.max.map((x, k) => Math.max(x, m.max[k])) }),
  { min: [Infinity, Infinity, Infinity], max: [-Infinity, -Infinity, -Infinity] });
// per material: which maps it carries (glTF's own slots), each by image name, and the constant factors
const texName = (t) => (t === undefined ? undefined : json.images?.[json.textures[t.index].source]?.name);
const materialMaps = (json.materials || []).map((m) => {
  const pbr = m.pbrMetallicRoughness || {};
  const o = { name: m.name, base: texName(pbr.baseColorTexture), normal: texName(m.normalTexture),
    metal_rough: texName(pbr.metallicRoughnessTexture), occlusion: texName(m.occlusionTexture),
    roughness: pbr.roughnessFactor ?? 1, metallic: pbr.metallicFactor ?? 1, alpha: m.alphaMode || 'OPAQUE' };
  for (const k of Object.keys(o)) if (o[k] === undefined) delete o[k];
  return o;
});
const report = {
  file: path, bytes: buf.length, generator: json.asset.generator, meshes: meshes.length,
  triangles: { lod0: sum('lod0_'), lod1: sum('soldier_lod1'), lod2: sum('soldier_lod2') },
  skins, materials: (json.materials || []).length, material_maps: materialMaps, images, animations: anims,
  bounds_m: all, height_m: +(all.max[1] - all.min[1]).toFixed(4), nodes_with_scale: nodesWithScale,
  per_mesh: meshes.map((m) => ({ name: m.name, triangles: m.triangles, materials: m.materials.join(',') })),
};
console.log(JSON.stringify(report, null, 1));
const j = process.argv.indexOf('--json');
if (j > 0) writeFileSync(process.argv[j + 1], JSON.stringify(report, null, 1));
