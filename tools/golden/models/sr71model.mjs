#!/usr/bin/env node
// Golden traces for game/js/units/air/sr71model.js buildSR71Model() (the SR-71A 61-7964, RenderKit surface on; canvases
// from the stub):
//   build      every object in traverse order (name, type, parent, visible, the 16 matrixWorld elements; per mesh its
//              geometry digest and material(s)), handles, SR71M, the LOD registry
//   geo        sr71geo.js on its own: sections, hUp / hLo, the planform, wingPt, finPt, nacR / nacY, BODY_X
//   anim-<k>   animate(A, dt, time, inside) in sequence (the chute's inflation, the gear's lastDown and the beacon clock
//              are state): objects, every material's colour / opacity
//   materials  the material table (a RenderKit range view: its base's patches + 'rklod:<near>:<far>')
// Rust: native/crates/ngc-models-air/tests/sr71model.rs.
import { useThree, game, writeGolden, report } from '../lib.mjs';
import { geoDigest, matDigest, patchTokens } from './_support/digest.mjs';
import { installCanvasStub } from './_support/canvas-stub.mjs';

useThree();
installCanvasStub();
const THREE = await import('three');
const SM = await game('units/air/sr71model.js');
const SG = await game('units/air/sr71geo.js');
const LOD = await game('renderkit/lod.js');

const FULL = new Set(JSON.parse(process.env.SR71_FULL || '[]'));
const built = SM.buildSR71Model();
const g = built.group;
const lodEntries = [...LOD.lodEntries()];

const texIds = new Map(), texInfo = [];
const texName = t => { if (!t) return null; if (!texIds.has(t)) { texIds.set(t, 'tex' + texIds.size); texInfo.push({ id: texIds.get(t), w: t.image.width, h: t.image.height }); } return texIds.get(t); };
const mats = new Map(), matList = [], matObjs = [];
function matIndex(m) {
  if (mats.has(m)) return mats.get(m);
  const base = m.userData && m.userData.rkRangeOf;
  const d = matDigest(m, texName);
  if (base) { const mm = m.customProgramCacheKey().match(/\|rklod:([^|]*)$/); d.patches = [...patchTokens(base), 'rklod:' + mm[1]]; }
  mats.set(m, matList.length); matList.push(d); matObjs.push(m); return mats.get(m);
}
function walk(root, full) {
  const objs = [], idx = new Map(), geos = new Map(), geoList = [];
  root.updateMatrixWorld(true);
  root.traverse(o => { idx.set(o, objs.length); objs.push(o); });
  const rows = objs.map(o => {
    const r = { name: o.name, visible: o.visible, m: o.matrixWorld.elements.slice() };
    if (full) Object.assign(r, { type: o.type, parent: o.parent && idx.has(o.parent) ? idx.get(o.parent) : -1 });
    if (o.isMesh) {
      r.mat = Array.isArray(o.material) ? o.material.map(matIndex) : matIndex(o.material);
      if (full) { if (!geos.has(o.geometry)) { geos.set(o.geometry, geoList.length); geoList.push(geoDigest(o.geometry, FULL.has(o.name))); } r.geo = geos.get(o.geometry); }
    }
    return r;
  });
  return { rows, geoList, idx };
}
const V3 = v => [v.x, v.y, v.z];
const names = a => a.map(o => o.name);
const cases = [];
const w1 = walk(g, true);
const P = built.parts;
const handles = { spikes: names(P.spikes), fins: P.fins.map(f => [f.name, V3(f.userData.axis)]), elevonsOut: names(P.elevons.out), elevonsIn: names(P.elevons.in), canopies: names(P.canopies), gear: P.gear.root.name, legs: P.gear.legs.map(l => [l.pv.name, l.len]) };
const lods = lodEntries.map(e => ({ root: w1.idx.get(e.root), kind: e.kind, r: e.r, c: e.c ? V3(e.c) : null, levels: e.levels.map(l => ({ object: w1.idx.get(l.object), near: l.near, far: Number.isFinite(l.far) ? l.far : -1 })) }));
const S = SM.SR71M;
cases.push({ name: 'build', input: { serial: '17964' }, output: { objects: w1.rows, geometries: w1.geoList, handles, lods, SR71M: { L: S.L, GROUND_Y: S.GROUND_Y, EYE: S.EYE, EYE_RSO: S.EYE_RSO, NOSE_GEAR: S.NOSE_GEAR, MAIN_GEAR: S.MAIN_GEAR, NAC: S.NAC, EXIT_Z: S.EXIT_Z, SPIKE_TIP_Z: S.SPIKE_TIP_Z, SPIKE_TRAVEL: S.SPIKE_TRAVEL, CHUTE: S.CHUTE } } });
{
  const Xs = []; for (let i = 0; i <= 160; i++) Xs.push(+(0.9 + 31.8 * i / 160).toFixed(4) + 0);
  const sec = Xs.map(X => { const s = SG.section(X, {}); return [s.W, s.yc, s.yb, s.rb, s.hT, s.hB, s.T, s.B, s.up.p, s.up.H, s.lo.p, s.lo.H, s.can, ...[-1, -0.6, -0.2, 0, 0.3, 0.9].map(f => SG.hUp(s, f * s.W)), ...[-1, -0.5, 0, 0.5].map(f => SG.hLo(s, f * s.W))]; });
  const xs = []; for (let i = 0; i <= 40; i++) xs.push(+(4.2 + 4.3 * i / 40).toFixed(4) + 0);
  cases.push({ name: 'geo', input: { Xs, xs }, output: { sec, bodyX: SG.BODY_X, wingTip: SG.WING_TIP, wing: xs.map(x => [SG.wingLE(x), SG.wingTE(x), SG.wingY(x), ...SG.wingPt(x, 0.3, true), ...SG.wingPt(x, 0.9, false)]),
    fin: [0, 0.25, 0.5, 0.75, 1].map(e => SG.finPt(-1, 0.4, e, 0.02)), FIN: SG.FIN, nac: Xs.map(X => [SG.nacR(Math.min(29.85, Math.max(18.3, X))), SG.nacY(X)]) } });
}
const seq = [
  { A: { surf: {} }, dt: 0.016, time: 0, inside: false },
  { A: { surf: { elevL: 0.2, elevR: -0.1, rud: 0.15 }, spike: [0.3, 1], gear: 1, onGround: true, strut: [0.05, 0.1, 0.12], steer: 0.3, wheelRot: 2.1, canopy: 1, eng: [{ n: 0.9, ab: 0.5 }, { n: 0.5, ab: 0.5 }], sigma: 0.8, lights: true }, dt: 0.016, time: 0.05, inside: false },
  { A: { surf: { elevL: -0.3, elevR: -0.3 }, spike: [1, 1], gear: 0.5, chute: 'deployed', eng: [{ n: 1, ab: 1 }, { n: 1, ab: 0.01 }], sigma: 0.05 }, dt: 0.5, time: 1.3, inside: true },
  { A: { gear: 0.5, chute: 'deployed', eng: [{ n: 1, ab: 0.8 }, { n: 1, ab: 0.8 }], lights: false }, dt: 0.5, time: 1.8, inside: false },
  { A: { gear: 0, chute: 'jettisoned', onGround: false, strut: [1, 1, 1] }, dt: 0.1, time: 2.2, inside: false },
  { A: { gear: 0, chute: 'deployed', surf: { rud: -0.3 } }, dt: 0.25, time: 3.05, inside: false },
];
for (const [k, s] of seq.entries()) {
  built.animate(s.A, s.dt, s.time, s.inside);
  const w = walk(g, false);
  cases.push({ name: `anim-${k}`, input: s, output: { objects: w.rows, materials: matObjs.map(m => ({ color: m.color ? [m.color.r, m.color.g, m.color.b] : null, opacity: m.opacity })) } });
}
cases.push({ name: 'materials', input: {}, output: { materials: matList, textures: texInfo } });
report(writeGolden('models/sr71model.json', { module: 'sr71model.js buildSR71Model', cases }));
