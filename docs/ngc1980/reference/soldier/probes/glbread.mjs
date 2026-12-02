// read a .glb: meshes (vertex / triangle counts, attributes), skins (joint names, count), animations (names, durations, channels), node scale, bbox, rest pose of named joints
import { readFileSync } from 'node:fs';
const b = readFileSync(process.argv[2]);
const jl = b.readUInt32LE(12); const J = JSON.parse(b.subarray(20, 20 + jl).toString('utf8'));
const binOff = 20 + jl + 8; const bin = b.subarray(binOff);
const acc = i => J.accessors[i];
const read = i => { const a = acc(i), v = J.bufferViews[a.bufferView], n = { SCALAR: 1, VEC2: 2, VEC3: 3, VEC4: 4, MAT4: 16 }[a.type];
  const off = (v.byteOffset || 0) + (a.byteOffset || 0), st = v.byteStride || n * 4, out = [];
  for (let k = 0; k < a.count; k++) { const r = []; for (let c = 0; c < n; c++) r.push(a.componentType === 5126 ? bin.readFloatLE(off + k * st + c * 4) : NaN); out.push(r); } return out; };
console.log('asset', JSON.stringify(J.asset), 'scenes', J.scenes?.length, 'nodes', J.nodes.length, 'materials', J.materials?.length, 'textures', J.textures?.length || 0, 'images', J.images?.length || 0);
for (const m of J.meshes || []) for (const p of m.primitives) {
  const v = acc(p.attributes.POSITION).count, t = p.indices != null ? acc(p.indices).count / 3 : v / 3;
  console.log('mesh', m.name, 'verts', v, 'tris', t, 'attrs', Object.keys(p.attributes).join(','), 'targets', p.targets?.length || 0, 'bbox', JSON.stringify([acc(p.attributes.POSITION).min, acc(p.attributes.POSITION).max]));
}
for (const s of J.skins || []) console.log('skin joints', s.joints.length, s.joints.map(i => J.nodes[i].name).join(' '));
const scaled = J.nodes.filter(n => n.scale).map(n => n.name + ':' + n.scale.map(x => +x.toFixed(4)).join('/'));
console.log('nodes with scale', scaled.slice(0, 8).join(' '));
for (const a of J.animations || []) {
  let dur = 0; const paths = {}; for (const c of a.channels) { paths[c.target.path] = (paths[c.target.path] || 0) + 1; const s = a.samplers[c.sampler]; dur = Math.max(dur, acc(s.input).max[0]); }
  const keys = acc(a.samplers[0].input).count;
  console.log('clip', JSON.stringify(a.name), 'dur', dur.toFixed(3), 'channels', JSON.stringify(paths), 'keys(first)', keys, 'fps≈', (keys - 1) / (dur || 1) | 0);
}
if (process.argv[3]) { const names = process.argv[3].split(','); for (const n of J.nodes) if (names.includes(n.name)) console.log('rest', n.name, 'T', JSON.stringify(n.translation), 'R', JSON.stringify(n.rotation)); }
