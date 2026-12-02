#!/usr/bin/env node
// Golden traces for game/js/units/air/tomcatmodel.js buildTomcatModel(1, { modex: 201 }) (the F-14A the game shows,
// RenderKit surface on, the figure kit on; canvases from the stub so the decals exist as in the browser):
//   build      every object in traverse order (name, type, parent, visible, noMerge, the 16 matrixWorld elements; for a
//              mesh its geometry (hashes, counts, groups) and its material(s)), the handles the JS returns, TCAT,
//              the LOD registry (renderkit/lod.js entries: levels, ranges, radii), the canvas textures' sizes
//   geo        tomcatgeo.js on its own: the profiles at stations, the canopy surface, zLip, naca, the wing edges, glove
//   anim-<k>   a sequence of animate(A, dt, time, inside) calls: per object visible + matrixWorld, the moving petal
//              ring's vertices (hash), every material's colour and opacity, hookTip(), wingTipLocal(+-1)
//   materials  the material table (matDigest; a RenderKit range view as its base's patches + 'rklod:<near>:<far>')
// Geometries whose hash the port cannot match (sin / cos upstream: see the findings) carry every buffer in base64.
// The crew figures (crewfig.js: another agent's) are recorded by name and transform only.
// Rust: native/crates/ngc-models-air/tests/tomcatmodel.rs.
import { useThree, game, writeGolden, report, sha256, leBytes } from '../lib.mjs';
import { geoDigest, matDigest, patchTokens } from './_support/digest.mjs';
import { installCanvasStub } from './_support/canvas-stub.mjs';

useThree();
installCanvasStub();
const THREE = await import('three');
const TM = await game('units/air/tomcatmodel.js');
const TG = await game('units/air/tomcatgeo.js');
const LOD = await game('renderkit/lod.js');

// meshes whose buffers are written out in full (named; see the findings for why each differs)
const FULL = new Set(['wing', 'windscreenBow', 'windscreenBase', 'canopyBow', 'canopyAftBow']);

const built = TM.buildTomcatModel(1, { modex: 201 });
const g = built.group;

// ---- registries (first-seen order)
const texIds = new Map(), texInfo = [];
const texName = t => { if (!t) return null; if (!texIds.has(t)) { texIds.set(t, 'tex' + texIds.size); texInfo.push({ id: texIds.get(t), w: t.image.width, h: t.image.height, srgb: t.colorSpace === THREE.SRGBColorSpace, anisotropy: t.anisotropy }); } return texIds.get(t); };
const mats = new Map(), matList = [], matObjs = [];
function matIndex(m) {
  if (mats.has(m)) return mats.get(m);
  const base = m.userData && m.userData.rkRangeOf;
  const d = matDigest(m, texName);
  if (base) {   // a range view: its base's patches, then the range (read off the program key's tail)
    const mm = m.customProgramCacheKey().match(/\|rklod:([^|]*)$/);
    d.patches = [...patchTokens(base), 'rklod:' + mm[1]];
  }
  mats.set(m, matList.length); matList.push(d); matObjs.push(m); return mats.get(m);
}
const geos = new Map(), geoList = [];
const geoIndex = o => { if (!geos.has(o.geometry)) { geos.set(o.geometry, geoList.length); geoList.push(geoDigest(o.geometry, FULL.has(o.name))); } return geos.get(o.geometry); };
const isCrew = o => o.name === 'torso' && o.isMesh;

function walk(root, full) {
  const objs = [], idx = new Map();
  root.updateMatrixWorld(true);
  root.traverse(o => { idx.set(o, objs.length); objs.push(o); });
  return objs.map(o => {
    const r = { name: o.name, visible: o.visible, m: o.matrixWorld.elements.slice() };
    if (full) Object.assign(r, { type: o.type, parent: o.parent && idx.has(o.parent) ? idx.get(o.parent) : -1, noMerge: !!o.userData.noMerge });
    if (o.isMesh && !isCrew(o)) {
      r.mat = Array.isArray(o.material) ? o.material.map(matIndex) : matIndex(o.material);
      if (full) r.geo = geoIndex(o);
    }
    if (isCrew(o) && full) r.crew = true;
    return r;
  });
}
const V3 = v => [v.x, v.y, v.z];

const cases = [];
const objects = walk(g, true);
const P = built.parts;
const names = a => a.map(o => o.name);
const handles = {
  wings: P.wings.map(w => ({ pv: w.pv.name, slat: w.slat.name, flap: w.flap.name, spoilers: names(w.spoilers), s: w.s })),
  surf: { rudL: P.surf.rudL.name, rudR: P.surf.rudR.name, stabL: P.surf.stabL.name, stabR: P.surf.stabR.name, finTipL: V3(P.surf.finTipL), finTipR: V3(P.surf.finTipR) },
  nose: P.nose.name, mains: P.mains.map(m => ({ mg: m.mg.name, sl: m.sl.name, u: V3(m.u), k: m.k, qUp: [m.qUp.x, m.qUp.y, m.qUp.z, m.qUp.w], door: m.door.name })),
  hook: P.hook.name, eng: P.eng.map(e => ({ petals: e.petals.name, fl: e.fl.name, outer: e.outer.name, core: e.core.name, diamonds: names(e.diamonds), base: e.base.length / 4, ph: e.ph })),
  stores: Object.keys(P.stores), canopy: P.canopy.name, vanes: P.vanes.map(v => [v.g.name, v.s]), lights: P.lights.name, shell: names(built.shell),
  lodLevels: [...names(built.lodLevels.lod), built.lodLevels.far.name], nozzles: built.nozzles.map(V3),
};
const objIdx = new Map(); { let i = 0; g.traverse(o => objIdx.set(o, i++)); }
const lods = [...LOD.lodEntries()].map(e => ({ root: objIdx.get(e.root), kind: e.kind, r: e.r, c: e.c ? V3(e.c) : null, levels: e.levels.map(l => ({ object: objIdx.get(l.object), near: l.near, far: Number.isFinite(l.far) ? l.far : -1 })) }));
const T = TM.TCAT;
const tcat = { L: T.L, EYE: T.EYE, EYE_RIO: T.EYE_RIO, PIVOT: T.PIVOT, HOOK_PIVOT: T.HOOK_PIVOT, HOOK_LEN: T.HOOK_LEN, HOOK_UP: T.HOOK_UP, HOOK_DOWN: T.HOOK_DOWN, CANOPY_HINGE: T.CANOPY_HINGE, CANOPY_OPEN: T.CANOPY_OPEN, COCKPIT_OFFSET: T.COCKPIT_OFFSET };
cases.push({ name: 'build', input: { modex: 201 }, output: { objects, geometries: geoList, handles, lods, tcat } });

// ---- tomcatgeo.js on its own (the profiles and helpers other modules use)
{
  const zs = []; for (let i = 0; i <= 200; i++) zs.push(+(-11.15 + 18.77 * i / 200).toFixed(5) + 0);
  const C = TG.canopySurface(), cz = []; for (let i = 0; i <= 40; i++) cz.push(+(C.S.z0 + (C.S.z1 - C.S.z0) * i / 40).toFixed(5) + 0);
  const ph = [0, 0.4, 1.2, 2.0, 3.1, 4.4, 5.9];
  const ys = []; for (let i = 0; i <= 40; i++) ys.push(+(-1.6 + 1.6 * i / 40).toFixed(4) + 0);
  const xs = []; for (let i = 0; i <= 50; i++) xs.push(+(0.5 + 8.4 * i / 50).toFixed(4) + 0);
  const us = []; for (let i = 0; i <= 20; i++) us.push(i / 20);
  cases.push({ name: 'geo', input: { zs, cz, ph, ys, xs, us }, output: {
    G: TG.G, fuse: zs.map(z => [TG.fuseT(z), TG.fuseB(z), TG.fuseW(z), TG.sill(z), TG.canopyW(z)]),
    nac: zs.map(z => { const n = TG.nacelleAt(z); return [n.cx, n.a, n.top, n.bot]; }),
    canopy: { zs: C.zs, at: cz.flatMap(z => ph.map(p => { const o = C.S.at(z, p, {}); return [o.x, o.y, o.z]; })), normal: cz.flatMap(z => ph.map(p => { const o = C.S.normal(z, p, {}); return [o.x, o.y, o.z]; })) },
    zLip: ys.map(TG.zLip), wing: xs.map(x => [TG.wingLE(x), TG.wingTEout(x), TG.GLOVE.LE(x), TG.GLOVE.TE(x), TG.GLOVE.t(x)]),
    hoop: TG.canopyHoop(-6.0, 0.02, 16).map(V3),
  } });
}

// ---- animation: a fixed sequence of calls
const L = { cap: [['aim9', '1A'], ['aim9', '8A'], ['aim54', '1B'], ['aim54', '8B'], ['aim7', 3], ['aim7', 6]], phoenix: [['aim9', '1A'], ['aim9', '8A'], ['aim54', '1B'], ['aim54', '8B'], ['aim54', 3], ['aim54', 6], ['aim54', 4], ['aim54', 5]] };
const st = (l, off = []) => l.map(([w, s]) => ({ w, st: s, on: !off.includes(w + '@' + s) }));
const seq = [
  { A: { sweep: 20, gear: 1, stores: [] }, dt: 0, time: 0, inside: false },
  { A: { surf: { stab: 0.1, ail: 0.3, rud: -0.2, flap: 1, lef: 1, brake: 0.5 }, sweep: 20, gear: 1, canopy: 1, steer: 0.4, launchBar: true, hook: 1, onGround: true, wow: [0.1, 0.2, 0.25], eas: 50,
    eng: [{ n: 0.9, nozzle: 0.3, ab: 0 }, { n: 1.0, nozzle: 1, ab: 0.5 }], stores: st(L.cap) }, dt: 0.016, time: 1.37, inside: false },
  { A: { sweep: 45, gear: 0.4, vane: 0.6, n: [1.05, 0.8], ab: [1, 0.02], nozzle: [0.8, 0.1], lights: true, stores: st(L.phoenix, ['aim54@4']), stab: -0.2, ail: -0.4 }, dt: 0.05, time: 0.03, inside: true },
  { A: { sweep: 68, gear: 0, ail: -0.5, rud: 0.3, hook: 0.5, lights: false, n: [0.7, 0.75], ab: [0, 0], stores: st(L.cap, ['aim9@1A']) }, dt: 0.1, time: 2.2, inside: false },
  { A: { sweep: 56, ail: 0.8, gear: 0.97, wow: [0.5, 0.5, 0.5], onGround: true, eas: 69, launchBar: true, brake: 0.01, lef: 0.5, flap: 0.4, ab: [0.3, 0.7], n: [1, 1], nozzle: [1.2, -0.2] }, dt: 0.016, time: 5.55, inside: false },
  { A: { sweep: 20, gear: 1, canopy: 0.5, steer: -1, wow: [0.05, 0.4, 0.0], vane: 0.01, hook: 1.4, ab: [1, 1], n: [1.1, 1.1], stores: [{ w: 'aim7', st: '1B', on: true }, { w: 'aim9', st: 'gun', on: true }] }, dt: 0.016, time: 10.123, inside: false },
  { A: {}, dt: 0.016, time: 11.0, inside: true },
];
for (const [k, s] of seq.entries()) {
  built.animate(s.A, s.dt, s.time, s.inside);
  const objs = walk(g, false);
  const petals = P.eng.map(e => { const a = e.pp.array; return { sha: sha256(leBytes(a)), head: Array.from(a.subarray(0, 12)) }; });
  cases.push({ name: `anim-${k}`, input: s, output: {
    objects: objs, petals,
    materials: matObjs.map(m => ({ color: m.color ? [m.color.r, m.color.g, m.color.b] : null, opacity: m.opacity })),
    hookTip: V3(built.hookTip()), wingTip: [-1, 1].map(sd => V3(built.wingTipLocal(sd))),
  } });
}
cases.push({ name: 'materials', input: {}, output: { materials: matList, textures: texInfo } });

report(writeGolden('models/tomcatmodel.json', { module: 'tomcatmodel.js buildTomcatModel', cases }));
