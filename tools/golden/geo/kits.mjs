#!/usr/bin/env node
// Golden traces for the geometry halves of the model kits: game/js/units/air/meshkit.js (soup, slab, loft, merge,
// cylZ, boxG, arch, tube, wheel, rod, hinged) and game/js/units/wheeled/modelkit.js (box, cylX / Y / Z, sphere, rod,
// tube, extrudeX / Y / Z, the winding fix, loft, mirrorX, merge, wear, plainColor, builder, wheelGeo). Each case is a
// digest() of the geometry the kit returns (plus the pose / frame where the kit returns one). `exact: true` = no
// transcendental inside. Rust side: src/airkit.rs, src/wheelkit.rs; test tests/kits.rs.
//   node tools/golden/geo/kits.mjs
import { useThree, game, sampler, writeGolden, report } from '../lib.mjs';
import { digest } from './_support/digest.mjs';

useThree();
const T = await import('three');
const A = await game('units/air/meshkit.js');
const W = await game('units/wheeled/modelkit.js');
const SEED = 19800176, r = sampler(SEED);
const PI = Math.PI;
const cases = [];
const add = (name, input, g, exact, extra = {}) => cases.push({ name, input: { ...input, exact }, output: { geo: digest(g), ...extra } });
const P3 = (s = 2) => [r.range(-s, s), r.range(-s, s), r.range(-s, s)];

// ================================================================================================ air meshkit
// soup: a closed tetrahedron both ways round, and random triangles with groups
{
  const tet = [0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 1, 1, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 1, 1, 0, 0, 0, 0, 1, 0, 1, 0];
  add('air/soup-tet', { kind: 'air.soup', pos: tet }, A.soup(tet.slice()), true);
  const inv = [];
  for (let i = 0; i < tet.length; i += 9) inv.push(...tet.slice(i, i + 3), ...tet.slice(i + 6, i + 9), ...tet.slice(i + 3, i + 6));
  add('air/soup-tet-inverted', { kind: 'air.soup', pos: inv }, A.soup(inv.slice()), true);
  const rnd = Array.from({ length: 27 * 9 }, () => r.range(-3, 3));
  add('air/soup-groups', { kind: 'air.soup', pos: rnd, groups: [[0, 30, 0], [30, 51, 2]] }, A.soup(rnd.slice(), [[0, 30, 0], [30, 51, 2]]), true);
}
// slab: a fin outline (thickness per point, some 'below' given), counter-clockwise, clockwise, closing duplicate
{
  const fin = [[0, 0, 0.04], [1.6, 0.2, 0.03, 0.3], [1.9, 1.4, 0.01], [1.2, 1.5, 0.012, 0.7], [0.3, 0.6, 0.02]];
  const map = (a, b, w) => [w, b, -a];
  add('air/slab-fin', { kind: 'air.slab', poly: fin }, A.slab(fin, map), true);
  add('air/slab-fin-cw', { kind: 'air.slab', poly: fin.slice().reverse() }, A.slab(fin.slice().reverse(), map), true);
  const closed = [...fin, [0, 0, 0.04]];
  add('air/slab-closed', { kind: 'air.slab', poly: closed }, A.slab(closed, map), true);
  const wavy = Array.from({ length: 30 }, (_, i) => { const t = i / 30 * 2 * PI; return [Math.cos(t) * (1 + 0.2 * Math.sin(3 * t)), Math.sin(t) * 0.5, 0.01 + 0.005 * Math.cos(t)]; });
  add('air/slab-wavy', { kind: 'air.slab', poly: wavy }, A.slab(wavy, map), true);
}
// loft: canopy-like rings from arch(), a sparse material map, with and without the end cap
{
  const rings = [];
  for (let z = -2; z <= 1; z += 0.5) rings.push(A.arch(z, 1.1 - 0.05 * z * z, 0.45 - 0.03 * z * z, 0.6, 9));
  const matFn = (ri, k) => (k < 3 ? 0 : k < 6 ? 2 : 3);
  add('air/loft', { kind: 'air.loft', rings, cap: -1 }, A.loft(rings, matFn), true);
  add('air/loft-cap', { kind: 'air.loft', rings, cap: 1 }, A.loft(rings, matFn, 1), true);
  cases.push({ name: 'air/arch', input: { kind: 'air.arch', exact: false }, output: { v: [A.arch(0.5, 1.2, 0.5, 0.7, 9), A.arch(-1, 2, 1, 0, 5), A.arch(3, 0.4, 0.2, 0.1, 13)].flat(2) } });
}
// merge, cylZ, boxG, tube, wheel, rod, hinged
{
  const s = A.soup([0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 1, 1, 0, 0]);
  add('air/merge', { kind: 'air.merge' }, A.merge([A.boxG(1, 2, 3, 0.5, 0, 0), A.cylZ(0.2, 0.3, 1.5, 10), s, A.boxG(0.2, 0.2, 0.2)]), false);
  add('air/cylZ', { kind: 'air.cylZ', args: [0.3, 0.1, 2, 10, false] }, A.cylZ(0.3, 0.1, 2, 10, false), false);
  add('air/cylZ-open', { kind: 'air.cylZ', args: [0.2, 0.2, 1, 7, true] }, A.cylZ(0.2, 0.2, 1, 7, true), false);
  add('air/boxG', { kind: 'air.boxG', args: [1.2, 0.3, 0.4, 1, -2, 0.5] }, A.boxG(1.2, 0.3, 0.4, 1, -2, 0.5), true);
  const pts = [[0, 0, 0], [0.2, 0.3, 0.1], [0.5, 0.4, 0.4], [0.9, 0.2, 0.6]];
  add('air/tube', { kind: 'air.tube', pts, r: 0.02, seg: 12 }, A.tube(pts, 0.02, null, null, 'x').geometry, false);
  const grp = new T.Group(), wg = A.wheel(0.3, 0.12, grp, 1, -1, 2, null, null);
  add('air/wheel-tyre', { kind: 'air.wheel', r: 0.3, w: 0.12, part: 0 }, wg.children[0].geometry, false);
  add('air/wheel-hub', { kind: 'air.wheel', r: 0.3, w: 0.12, part: 1 }, wg.children[1].geometry, false);
  for (let k = 0; k < 3; k++) {
    const a = P3(), b = P3(), rm = A.rod(new T.Vector3(...a), new T.Vector3(...b), 0.05, null, null, 'r');
    add(`air/rod-${k}`, { kind: 'air.rod', a, b, w: 0.05 }, rm.geometry, true, { pos: rm.position.toArray(), quat: rm.quaternion.toArray() });
  }
  for (let k = 0; k < 2; k++) {
    const p0 = P3(), p1 = P3(), off = P3(1), geo = A.boxG(1, 0.05, 0.4, ...off), pv = A.hinged(new T.Group(), geo, null, new T.Vector3(...p0), new T.Vector3(...p1), 'flap');
    add(`air/hinged-${k}`, { kind: 'air.hinged', p0, p1, off }, pv.children[0].geometry, true, { frame: pv.parent.matrix.toArray() });
  }
}

// ================================================================================================ wheeled modelkit
{
  add('wheel/box', { kind: 'w.box', args: [1, 0.5, 2, 0.3, 0.2, -1] }, W.box(1, 0.5, 2, 0.3, 0.2, -1), true);
  add('wheel/box-rot', { kind: 'w.box', args: [1, 0.5, 2, 0.3, 0.2, -1, 0.2, -0.4, 0.1] }, W.box(1, 0.5, 2, 0.3, 0.2, -1, 0.2, -0.4, 0.1), false);
  add('wheel/cylX', { kind: 'w.cylX', args: [0.2, 1, 0.5, 0, 0, 12, 0.15] }, W.cylX(0.2, 1, 0.5, 0, 0, 12, 0.15), false);
  add('wheel/cylY', { kind: 'w.cylY', args: [0.2, 1, 0.5, 0, 0, 8, 0.2] }, W.cylY(0.2, 1, 0.5, 0, 0, 8), false);
  add('wheel/cylZ', { kind: 'w.cylZ', args: [0.1, 0.4, 0, 1, 0, 6, 0.05] }, W.cylZ(0.1, 0.4, 0, 1, 0, 6, 0.05), false);
  add('wheel/sphere', { kind: 'w.sphere', args: [0.3, 1, 2, 3, 10, 7] }, W.sphere(0.3, 1, 2, 3), false);
  for (const seg of [0, 6]) {
    const a = P3(), b = P3();
    add(`wheel/rod-${seg}`, { kind: 'w.rod', a, b, w: 0.04, seg }, W.rod(a, b, 0.04, seg), seg === 0);
  }
  const bow = [[-0.8, 0, 0], [-0.75, 0.6, 0], [0, 0.85, 0], [0.75, 0.6, 0], [0.8, 0, 0]];
  add('wheel/tube', { kind: 'w.tube', pts: bow, r: 0.02, seg: 16, rad: 6, closed: false }, W.tube(bow, 0.02, 16), false);
  add('wheel/tube-closed', { kind: 'w.tube', pts: bow.slice(0, 4), r: 0.03, seg: 20, rad: 5, closed: true }, W.tube(bow.slice(0, 4), 0.03, 20, 5, true), false);
  const fender = [[-0.6, 0.4], [-0.5, 0.75], [0.0, 0.9], [0.5, 0.75], [0.6, 0.4], [0.45, 0.4], [0.35, 0.65], [-0.35, 0.65], [-0.45, 0.4]];
  add('wheel/extrudeX', { kind: 'w.extrudeX', prof: fender, a: 0.8, b: 1.0 }, W.extrudeX(fender, 0.8, 1.0), true);
  add('wheel/extrudeX-cw', { kind: 'w.extrudeX', prof: fender.slice().reverse(), a: -1.0, b: -0.8 }, W.extrudeX(fender.slice().reverse(), -1.0, -0.8), true);
  const deck = [[-1, -2], [1, -2], [1, 2], [-1, 2]];
  add('wheel/extrudeY', { kind: 'w.extrudeY', prof: deck, a: 0.5, b: 0.55 }, W.extrudeY(deck, 0.5, 0.55), true);
  add('wheel/extrudeZ', { kind: 'w.extrudeZ', prof: deck.map(([x, z]) => [x, z * 0.3]), a: 1.5, b: 1.6 }, W.extrudeZ(deck.map(([x, z]) => [x, z * 0.3]), 1.5, 1.6), true);
  add('wheel/mirrorX', { kind: 'w.mirrorX', prof: fender, a: 0.8, b: 1.0 }, W.mirrorX(W.extrudeX(fender, 0.8, 1.0)), true);
  const rings = [];
  // (+ 0: JSON cannot carry a negative zero, so the inputs must not hold one)
  for (let k = 0; k < 6; k++) rings.push(Array.from({ length: 7 }, (_, i) => { const t = i / 6 * PI; return [Math.cos(t) * (0.8 - 0.05 * k * k) + 0, Math.sin(t) * 0.6 + 0.3, -1 + k * 0.4]; }));
  add('wheel/loft', { kind: 'w.loft', rings, capA: false, capB: false }, W.loft(rings), true);
  add('wheel/loft-caps', { kind: 'w.loft', rings, capA: true, capB: true }, W.loft(rings, true, true), true);
  const ge = () => [W.box(1, 1, 1), W.cylX(0.2, 1, 0, 0, 0, 8), W.extrudeY(deck, 0, 0.1), new T.PlaneGeometry(1, 1).toNonIndexed()];
  add('wheel/merge', { kind: 'w.merge' }, W.merge(ge()), false);
  const mg = W.merge(ge());
  add('wheel/wear', { kind: 'w.wear', base: 0x4b5233, w: {} }, W.wear(mg, 0x4b5233, {}), false);
  const mg2 = W.merge(ge());
  const wo = { dust: 0.22, mud: 0, yDust: 99, grime: 0.4, dustColor: 0xaa9070 };
  add('wheel/wear-opts', { kind: 'w.wear', base: 0x1c1c1b, w: wo }, W.wear(mg2, 0x1c1c1b, wo), false);
  // builder: two vertex-coloured materials (one noWear) and one without vertex colours, parts added interleaved
  const mats = [{ hex: 0x4b5233, vc: true, noWear: false }, { hex: 0x55595a, vc: true, noWear: true }, { hex: 0x9fb8c0, vc: false, noWear: false }]
    .map(o => ({ ...o, m: { vertexColors: o.vc, userData: o.noWear ? { noWear: true } : {}, color: new T.Color(o.hex) } }));
  for (const mt of mats) if (mt.m.color.getHex() !== mt.hex) throw new Error('Color round trip');
  const B = W.builder({ dust: 0.3 });
  const plan = [[0, 'box'], [1, 'cyl'], [0, 'cyl'], [2, 'box'], [1, 'box']];
  for (const [mi, what] of plan) B.add(what === 'box' ? W.box(0.5, 0.2, 0.3, mi, 0, 0) : W.cylX(0.1, 0.5, 0, mi, 0, 8), mats[mi].m);
  const out = B.build(new T.Group());
  out.forEach((mesh, i) => add(`wheel/builder-${i}`, { kind: 'w.builder', mats: mats.map(({ hex, vc, noWear }) => ({ hex, vc, noWear })), plan, wear: { dust: 0.3 }, i }, mesh.geometry, false));
  // wheelGeo: every rim and tread
  for (const o of [{ r: 0.45, w: 0.3 }, { r: 0.55, w: 0.35, rim: 'truck', tread: 'xc', seg: 24 }, { r: 0.33, w: 0.16, rim: 'car', tread: 'road', seg: 18 },
    { r: 0.32, w: 0.14, rim: 'beetle', tread: 'road', seg: 16, rimR: 0.2 }, { r: 0.4, w: 0.2, rim: 'lr', tread: 'ndt', studs: 5, seg: 20 }]) {
    const g = W.wheelGeo(o);
    add(`wheel/wheelGeo-${o.rim || 'mil'}-${o.tread || 'ndt'}-tyre`, { kind: 'w.wheelGeo', o, part: 'tyre' }, g.tyre, false);
    add(`wheel/wheelGeo-${o.rim || 'mil'}-${o.tread || 'ndt'}-rim`, { kind: 'w.wheelGeo', o, part: 'rim' }, g.rim, false);
  }
}

report(writeGolden('geo/kits.json', { module: 'units/air/meshkit.js, units/wheeled/modelkit.js (geometry)', seed: SEED, cases }));
