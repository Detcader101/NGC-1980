#!/usr/bin/env node
// Golden traces for game/js/units/wheeled/modelkit.js, scene half (RenderKit surface on; its geometry half is
// ngc_geo::wheelkit, tools/golden/geo/kits.mjs): the materials `mat` builds over the option sets the vehicle models
// use (every palette colour, vc false, emissive lamps and the headliner glow, chrome, double side, glass), glassMat /
// lampMat, `wheelMesh` for every wheel key the models use (both sides; the process cache proven: a second material
// with the same key gets the first's geometry and wear), `decal` with the star / stencil canvases.
// Rust: native/crates/ngc-models-ground/tests/modelkit.rs.
import { useThree, game, writeGolden, report } from '../lib.mjs';
import { geoDigest, matDigest } from './_support/digest.mjs';
import { installCanvasStub } from './_support/canvas-stub.mjs';

useThree();
installCanvasStub();
const THREE = await import('three');
const MK = await game('units/wheeled/modelkit.js');
const P = MK.PAL;
const SIDE = { front: THREE.FrontSide, back: THREE.BackSide, double: THREE.DoubleSide };
const jsO = o => { const r = { ...o }; if (r.side) r.side = SIDE[r.side]; return r; };

const cases = [];
// ---- mat(color, o): every palette colour plain; the option sets the call sites pass
const mats = [];
for (const [k, c] of Object.entries(P)) mats.push([k, c, {}]);
for (const c of [0x3c4129, 0x1e201e, 0x2a2b28, 0x5a4c34, 0x3a3f29, 0x8a1a12, 0x6a6460, 0x9a8f6a, 0x232322]) mats.push(['hex', c, {}]);
for (const c of [P.black, P.steelDark, 0x151514, 0x2a2826, P.od, 0x7a5a40, 0x3a3626, 0x3a4a6a, 0x4a5232, 0x8a2a1a, 0x2a2a28]) mats.push(['vc', c, { vc: false }]);
mats.push(['chrome', P.chrome, { emissive: 0x2a2c30 }]);
mats.push(['side', 0x2a2c22, { side: 'double' }], ['side', 0x2e2b28, { side: 'double' }]);
mats.push(['headliner', 0xb4ae9e, { side: 'double', emissive: 0x4a463e }]);
for (const [c, g] of [[P.lampW, 0.15], [P.lampA, 0.25], [P.lampR, 0.3], [P.lampW, 0.35], [0x2a2620, 0.2]]) mats.push(['lamp', c, { vc: false, emissive: c, emissiveIntensity: g }]);
for (const [c, op] of [[P.glass, 0.28], [0x8899a0, 0.35]]) mats.push(['glass', c, { vc: false, transparent: true, opacity: op, depthWrite: false, side: 'double' }]);
for (const [kind, c, o] of mats) cases.push({ name: `mat/${kind}/${c.toString(16)}`, input: { color: c, o }, output: matDigest(MK.mat(c, jsO(o))) });
// the cache: the same call returns the same object
cases.push({ name: 'mat/cache', input: {}, output: { same: MK.mat(P.od) === MK.mat(P.od), glass: MK.glassMat() === MK.mat(P.glass, { vc: false, transparent: true, opacity: 0.28, depthWrite: false, side: THREE.DoubleSide }), lamp: MK.lampMat(P.lampW, 0.15) === MK.mat(P.lampW, { vc: false, emissive: P.lampW, emissiveIntensity: 0.15 }) } });

// ---- wheelMesh(o, side, tyreM, rimM): the keys the models use, both sides; the group's names
const tyreM = MK.mat(P.tyreWall), rimM = MK.mat(P.odDark), rimCiv = MK.mat(0x9a9c96), rimCar = MK.mat(0xb8bab6);
const keys = [
  [{ r: 0.381, w: 0.18, rim: 'mil', tread: 'ndt', studs: 5 }, rimM],
  [{ r: 0.508, w: 0.229, rim: 'truck', tread: 'ndt' }, rimM],
  [{ r: 0.36, w: 0.2, rim: 'car', tread: 'road', studs: 5 }, rimCar],
  [{ r: 0.33, w: 0.165, rim: 'beetle', tread: 'road', rimR: 0.2, studs: 5 }, rimCar],
  [{ r: 0.39, w: 0.205, rim: 'lr', tread: 'xc', rimR: 0.205, studs: 5 }, rimCiv],
];
for (const [o, rm] of keys) for (const side of [1, -1]) {
  const w = MK.wheelMesh(o, side, tyreM, rm);
  cases.push({ name: `wheel/${JSON.stringify(o)}${side}`, input: { o, side, tyre: P.tyreWall, rim: rm.color.getHex() }, output: { names: [w.name, ...w.children.map(c => c.name)], tyre: geoDigest(w.children[0].geometry), rim: geoDigest(w.children[1].geometry) } });
}
{ // the cache keys on o and side only: other materials get the first call's wear
  const w = MK.wheelMesh(keys[0][0], 1, MK.mat(P.rubber), MK.mat(P.steel));
  cases.push({ name: 'wheel/cache', input: { o: keys[0][0], side: 1, tyre: P.rubber, rim: P.steel }, output: { tyre: geoDigest(w.children[0].geometry), rim: geoDigest(w.children[1].geometry) } });
}

// ---- decal(tex, w, h, opacity): the plane and its material; the canvas keys and sizes
for (const [name, tex, w, h, op] of [['star', MK.starTex(false), 0.56, 0.56, undefined], ['starRing', MK.starTex(true), 0.3, 0.3, 0.8], ['stencil', MK.stencilTex('U.S. ARMY'), 0.4, 0.075, undefined], ['stencil512', MK.stencilTex('HQ-4', 256, 64, '#1c1c18'), 0.42, 0.08, 0.92]]) {
  const d = MK.decal(tex, w, h, op);
  cases.push({ name: `decal/${name}`, input: { w, h, opacity: op ?? 0.92 }, output: { geo: geoDigest(d.geometry), material: matDigest(d.material, t => (t ? 'canvas' : null)), canvas: [tex.image.width, tex.image.height] } });
}
report(writeGolden('models/ground-modelkit.json', { module: 'modelkit.js', cases }));
