#!/usr/bin/env node
// Golden traces for game/js/renderkit/merge.js (RenderKit's static merge), geometry side: a model scene described as
// data (groups and meshes, transforms, mirrored parts, hidden / noMerge / matrixAutoUpdate-off parts, heat, render
// orders, size classes, a draw range, mixed attribute layouts) goes through mergeStatic with MOVER_RX frames, and
// through mergeUnit with handles; recorded: the draw counts, every merged mesh (name, frame, render order, heat,
// parts, class) with a digest() of its geometry, frozen / small counts, the part keys, then rec.check() after moving
// one part. Plus MOVER_RX on 300 names. Rust side: src/merge.rs; test tests/merge.rs.
//   node tools/golden/geo/merge.mjs
import { useThree, game, sampler, writeGolden, report } from '../lib.mjs';
import { digest } from './_support/digest.mjs';

useThree();
const T = await import('three');
const MK = await game('renderkit/merge.js');
const SEED = 19800177, r = sampler(SEED);
const PI = Math.PI;

function makeGeo(s) {
  let g;
  switch (s[0]) {
    case 'box': g = new T.BoxGeometry(s[1], s[2], s[3]); break;
    case 'cyl': g = new T.CylinderGeometry(s[1], s[2], s[3], s[4]); break;
    case 'sphere': g = new T.SphereGeometry(s[1], s[2], s[3]); break;
    case 'plane-ni': g = new T.PlaneGeometry(s[1], s[2], 2, 2).toNonIndexed(); break;
    case 'box-col': { g = new T.BoxGeometry(s[1], s[2], s[3]); const n = g.attributes.position.count, c = new Uint8Array(n * 3); for (let i = 0; i < c.length; i++) c[i] = (i * 37) % 256; g.setAttribute('color', new T.BufferAttribute(c, 3, true)); break; }
    default: throw new Error(s[0]);
  }
  return g;
}

// the scene: [name, parent index, kind, geo spec | null, material, renderOrder, pos, rot, scale, flags]
function scene(seedShift) {
  const N = [];
  const node = (name, parent, geo = null, mat = 0, extra = {}) => { N.push({ name, parent, geo, mat, ro: 0, pos: [0, 0, 0], rot: [0, 0, 0], scale: [1, 1, 1], visible: true, mau: true, ...extra }); return N.length - 1; };
  const rp = (s = 1.5) => [r.range(-s, s), r.range(-s, s), r.range(-s, s)];
  const rr = () => [r.range(-PI, PI), r.range(-PI, PI), r.range(-PI, PI)];
  const root = node('jeep', -1, null);
  for (let i = 0; i < 6; i++) node(i % 2 ? '' : `panel${i}`, root, ['box', r.range(0.2, 1), r.range(0.05, 0.5), r.range(0.2, 1.5)], i % 3, { pos: rp(), rot: rr() });
  node('mirror', root, ['box', 0.4, 0.3, 0.2], 0, { pos: [0.5, 0.2, 0], scale: [-1, 1, 1] });
  node('tank', root, ['cyl', 0.3, 0.3, 1.2, 12], 1, { pos: [0, 0.5, -1], rot: [0, 0, PI / 2] });
  for (let i = 0; i < 5; i++) node(`bolt${i}`, root, ['sphere', 0.03, 6, 4], 2, { pos: rp() });
  const body = node('', root, null, 0, { pos: [0, 0.4, 0], rot: [0.1, 0, 0] });   // an unnamed group: not a frame
  node('', body, ['box', 1, 0.1, 1], 0, { pos: [0, 0.2, 0] });
  node('seatback', body, ['box', 0.4, 0.5, 0.1], 0, { pos: [0.3, 0.5, 0.2] });   // MOVER_RX (seat)
  node('', body, ['box', 0.2, 0.2, 0.2], 0, { visible: false });               // hidden: never merged
  node('glow', body, ['box', 0.2, 0.2, 0.2], 0, { ro: 3 });
  node('', body, ['box', 0.25, 0.2, 0.2], 0, { ro: 3 });
  node('', body, ['box', 0.3, 0.2, 0.2], 0, { ro: 3, pos: [0, 1, 0] });
  node('', body, ['box-col', 0.3, 0.3, 0.3], 0, { pos: [0.1, 0, 0.3] });
  node('', body, ['box-col', 0.2, 0.3, 0.3], 0, { pos: [-0.4, 0, 0.3] });
  node('', body, ['plane-ni', 0.5, 0.5], 1, { pos: [0, 0.6, 0], rot: [-PI / 2, 0, 0] });
  node('', body, ['plane-ni', 0.4, 0.5], 1, { pos: [0, 0.65, 0.5], rot: [-PI / 2, 0, 0], mau: false });
  node('', body, ['box', 1, 1, 1], 1, { pos: [2, 0, 0], dr: [6, 12] });   // a draw range: only part of the index merges
  const hot = node('exhaustPipe', root, null, 0, { pos: [-1, 0.2, 1], heat: 0.8 });   // a frame (MOVER_RX: exhaust) with heat
  node('', hot, ['cyl', 0.05, 0.05, 0.6, 8], 1, { rot: [PI / 2, 0, 0] });
  node('', hot, ['cyl', 0.06, 0.06, 0.1, 8], 1, { pos: [0, 0, 0.3] });
  const tur = node('turret', root, null, 0, { pos: [0, 1.2, 0], rot: [0, 0.4, 0] });
  for (let i = 0; i < 4; i++) node('', tur, ['box', r.range(0.1, 0.6), 0.2, r.range(0.1, 0.6)], i % 2, { pos: rp(0.5), rot: rr() });
  const gun = node('gunMount', tur, null, 0, { pos: [0, 0.2, 0.5] });
  node('', gun, ['cyl', 0.03, 0.03, 1.2, 8], 1, { rot: [PI / 2, 0, 0], pos: [0, 0, 0.6] });
  node('', gun, ['cyl', 0.04, 0.04, 0.2, 8], 1);
  const nm = node('', root, null, 0, { noMerge: true });
  node('', nm, ['box', 1, 1, 1], 0);
  node('', nm, ['box', 1, 1, 1], 0);
  node('wheel_fl', root, ['cyl', 0.4, 0.4, 0.25, 16], 2, { pos: [0.8, 0.4, 1.2], rot: [0, 0, PI / 2] });
  return N;
}

function build(N) {
  const mats = [0, 1, 2].map(() => new T.MeshLambertMaterial());
  const objs = N.map(n => {
    const o = n.geo ? new T.Mesh(makeGeo(n.geo), mats[n.mat]) : new T.Group();
    o.name = n.name; o.position.fromArray(n.pos); o.rotation.set(...n.rot); o.scale.fromArray(n.scale); o.visible = n.visible;
    o.renderOrder = n.ro; o.matrixAutoUpdate = n.mau;
    if (!n.mau) o.updateMatrix();
    if (n.noMerge) o.userData.noMerge = true;
    if (n.heat !== undefined) o.userData.heat = n.heat;
    if (n.dr) o.geometry.setDrawRange(...n.dr);
    return o;
  });
  N.forEach((n, i) => { if (n.parent >= 0) objs[n.parent].add(objs[i]); });
  return { root: objs[0], objs };
}

const cases = [];
const record = (name, N, rec, objs, root, extra) => {
  const idx = o => objs.indexOf(o);
  cases.push({
    name, input: { nodes: N, ...extra },
    output: {
      before: rec.draws.before, after: rec.draws.after, small: rec.small, frozen: rec.frozen,
      merged: rec.merged.map(m => ({ name: m.name, frame: idx(m.parent), ro: m.renderOrder, heat: m.userData.heat ?? null, n: m.userData.mergedFrom, geo: digest(m.geometry) })),
      parts: rec.parts.map(idx), snapFrozen: rec.snap.map(s => (s.frozen ? 1 : 0)),
      keys: objs.map(o => (o === root ? '' : keyOf(o, root))),
    },
  });
};
function keyOf(o, root) { const a = []; for (let p = o; p && p !== root; p = p.parent) a.unshift(p.parent ? p.parent.children.indexOf(p) : 0); return a.join('.'); }

// mergeStatic with MOVER_RX frames, default classes
{
  const N = scene();
  const { root, objs } = build(N);
  const rec = MK.mergeStatic(root, { movers: n => MK.MOVER_RX.test(n.name || ''), name: 'jeep' });
  record('mergeStatic', N, rec, objs, root, { mode: 'static', classes: null, minParts: 2 });
  // move one part and turn one off: check() lists them
  objs[2].position.x += 0.01; objs[9].visible = false;
  cases[cases.length - 1].output.check = rec.check();
}
// classes [] (everything one draw per material), minParts 3
{
  const N = scene();
  const { root, objs } = build(N);
  const rec = MK.mergeStatic(root, { movers: n => MK.MOVER_RX.test(n.name || ''), name: 'jeep2', classes: [], minParts: 3 });
  record('mergeStatic-noclass-min3', N, rec, objs, root, { mode: 'static', classes: [], minParts: 3 });
}
// two classes
{
  const N = scene();
  const { root, objs } = build(N);
  const classes = [{ r: 0.05, far: 60 }, { r: 0.3, far: 200 }];
  const rec = MK.mergeStatic(root, { movers: n => MK.MOVER_RX.test(n.name || ''), name: 'jeep3', classes });
  record('mergeStatic-classes', N, rec, objs, root, { mode: 'static', classes, minParts: 2 });
}
// mergeUnit: handles (an API object holding two meshes and the turret)
{
  const N = scene();
  const { root, objs } = build(N);
  const refs = [3, 23, 27];
  const rec = MK.mergeUnit(root, [{ a: objs[3], b: { c: objs[23] }, turret: objs[27] }], { name: 'unit' });
  record('mergeUnit', N, rec, objs, root, { mode: 'unit', refs, classes: null, minParts: 2 });
}

// MOVER_RX
{
  const W = ['rotor', 'Rim', 'rim2', 'trim', 'rim_l', 'rim-l', 'Top', 'topcoat', 'desktop', 'arm', 'Farm', 'armour', 'arm.l', 'HEAD', 'ahead', 'bolt', 'panel', 'gunMount', 'x', '', 'ÅrmÅ', 'cabinet', 'pivot_', 'tyres'];
  const al = 'abcdefghijklmnopqrstuvwxyz_-. 0123ARMTOPRIM';
  for (let i = 0; i < 276; i++) W.push(Array.from({ length: r.int(1, 9) }, () => al[r.int(0, al.length - 1)]).join(''));
  cases.push({ name: 'MOVER_RX', input: { names: W }, output: { v: W.map(w => (MK.MOVER_RX.test(w) ? 1 : 0)) } });
}

report(writeGolden('geo/merge.json', { module: 'game/js/renderkit/merge.js', seed: SEED, cases }));
