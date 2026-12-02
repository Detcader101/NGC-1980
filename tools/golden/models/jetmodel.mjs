#!/usr/bin/env node
// Golden traces for game/js/jetmodel.js buildJetMesh (the F/A-18A FSD Hornet, RenderKit surface on; canvases from the
// stub so the decals exist as in the browser):
//   build      buildJetMesh(1, 0) (the player's FSD #3): every object in traverse order (name, type, parent, visible,
//              the 16 matrixWorld elements; per mesh its geometry digest and material(s)), handles, JET, the LOD registry
//   build2     buildJetMesh(2) (the red side, the next FSD jet from the module's counter): names, matrices, geometry
//   geo        hornetgeo.js on its own: the profiles, ductAt, the planforms, lexOutline, the canopy surface
//   anim-<k>   animate(s, dt, time, inside) in sequence: per object visible + matrixWorld, the petal rings (hash), every
//              material's colour and opacity, hookTip()
//   materials  the material table (matDigest; a RenderKit range view as its base's patches + 'rklod:<near>:<far>')
// Geometries the port cannot match bit for bit carry every buffer (FULL, by object name; see the findings).
// Rust: native/crates/ngc-models-air/tests/jetmodel.rs.
import { useThree, game, writeGolden, report, sha256, leBytes } from '../lib.mjs';
import { geoDigest, matDigest, patchTokens } from './_support/digest.mjs';
import { installCanvasStub } from './_support/canvas-stub.mjs';

useThree();
installCanvasStub();
const THREE = await import('three');
const JM = await game('jetmodel.js');
const HGm = await game('units/air/hornetgeo.js');
const LOD = await game('renderkit/lod.js');

const FULL = new Set(['windscreenBow', 'windscreenBase', 'canopyBow']);

const built = JM.buildJetMesh(1, 0);
const g = built.group;
const lodEntries = [...LOD.lodEntries()];

const texIds = new Map(), texInfo = [];
const texName = t => { if (!t) return null; if (!texIds.has(t)) { texIds.set(t, 'tex' + texIds.size); texInfo.push({ id: texIds.get(t), w: t.image.width, h: t.image.height, srgb: t.colorSpace === THREE.SRGBColorSpace, anisotropy: t.anisotropy }); } return texIds.get(t); };
const mats = new Map(), matList = [], matObjs = [];
function matIndex(m) {
  if (mats.has(m)) return mats.get(m);
  const base = m.userData && m.userData.rkRangeOf;
  const d = matDigest(m, texName);
  if (base) { const mm = m.customProgramCacheKey().match(/\|rklod:([^|]*)$/); d.patches = [...patchTokens(base), 'rklod:' + mm[1]]; }
  mats.set(m, matList.length); matList.push(d); matObjs.push(m); return mats.get(m);
}
function walk(root, full, withMats = true) {
  const objs = [], idx = new Map(), geos = new Map(), geoList = [];
  root.updateMatrixWorld(true);
  root.traverse(o => { idx.set(o, objs.length); objs.push(o); });
  const rows = objs.map(o => {
    const r = { name: o.name, visible: o.visible, m: o.matrixWorld.elements.slice() };
    if (full) Object.assign(r, { type: o.type, parent: o.parent && idx.has(o.parent) ? idx.get(o.parent) : -1 });
    if (o.isMesh) {
      if (withMats) r.mat = Array.isArray(o.material) ? o.material.map(matIndex) : matIndex(o.material);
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
const P = built.parts, S = P.surf;
const handles = {
  surf: { lef: [S.lefL.name, S.lefR.name], flap: [S.flapL.name, S.flapR.name], ail: [S.ailL.name, S.ailR.name], rud: [S.rudL.name, S.rudR.name], stab: [S.stabL.name, S.stabR.name], finTip: [V3(S.finTipL), V3(S.finTipR)] },
  brake: P.brake.name, canopy: P.canopy.name, windscreen: P.windscreen.name, nose: P.nose.name, hook: P.hook.name, lights: P.lights.name, fuselage: P.fuselage.name,
  mains: P.mains.map(m => ({ mg: m.mg.name, u: V3(m.u), k: m.k, qUp: [m.qUp.x, m.qUp.y, m.qUp.z, m.qUp.w] })),
  eng: P.eng.map(e => ({ petals: e.petals.name, fl: e.fl.name, base: e.base.length / 3, ph: e.ph })), aam: names(P.aam), bombs: names(P.bombs), shell: names(built.shell), lod: names(built.lod),
};
const lods = lodEntries.map(e => ({ root: w1.idx.get(e.root), kind: e.kind, r: e.r, c: e.c ? V3(e.c) : null, levels: e.levels.map(l => ({ object: w1.idx.get(l.object), near: l.near, far: Number.isFinite(l.far) ? l.far : -1 })) }));
const J = JM.JET;
cases.push({ name: 'build', input: { side: 1, fsd: 0 }, output: { objects: w1.rows, geometries: w1.geoList, handles, lods, jet: { L: J.L, SPAN: J.SPAN, EYE: J.EYE, GEAR: J.GEAR, WHEEL_R: J.WHEEL_R, HOOK_PIVOT: J.HOOK_PIVOT, HOOK_LEN: J.HOOK_LEN, HOOK_UP: J.HOOK_UP, HOOK_DOWN: J.HOOK_DOWN, STATIONS: J.STATIONS, COCKPIT: J.COCKPIT, SEAT: J.SEAT, CANOPY_HINGE: J.CANOPY_HINGE, CANOPY_OPEN: J.CANOPY_OPEN, COCKPIT_SHIFT: JM.COCKPIT_SHIFT } } });

{ // a second jet: the red side, fsd from the module's counter (FSD[1])
  const b2 = JM.buildJetMesh(2);
  const w2 = walk(b2.group, true, false);
  cases.push({ name: 'build2', input: { side: 2 }, output: { objects: w2.rows, geometries: w2.geoList.map(d => ({ attributes: d.attributes.map(a => a.sha), index: d.index && d.index.sha })) } });
}

{ // hornetgeo.js on its own
  const zs = []; for (let i = 0; i <= 200; i++) zs.push(+(-10.4 + 15.7 * i / 200).toFixed(5) + 0);
  const xs = []; for (let i = 0; i <= 50; i++) xs.push(+(0.7 + 5.0 * i / 50).toFixed(4) + 0);
  const vs = []; for (let i = 0; i <= 30; i++) vs.push(+(-0.3 + 2.4 * i / 30).toFixed(4) + 0);
  const C = HGm.canopySurface(), ph = [0, 0.4, 1.2, 2.0, 3.1, 4.4, 5.9], cz = []; for (let i = 0; i <= 30; i++) cz.push(+(C.S.z0 + (C.S.z1 - C.S.z0) * i / 30).toFixed(5) + 0);
  cases.push({ name: 'geo', input: { zs, xs, vs, cz, ph }, output: {
    G: HGm.G, fuse: zs.map(z => [HGm.fuseT(z), HGm.fuseB(z), HGm.fuseW(z), HGm.sill(z), HGm.canopyW(z)]), duct: zs.map(z => { const d = HGm.ductAt(z); return [d.xo, d.xi, d.top, d.bot]; }),
    wing: xs.map(x => [HGm.wingLE(x), HGm.wingTE(x), HGm.wingY(x), HGm.wingTC(x), HGm.hingeZ(x, 0.3), HGm.stabLEr(x), HGm.stabTE(x), HGm.stabY(x)]),
    fin: vs.map(v => [HGm.finLE(v), HGm.finTE(v), HGm.finRudder.hinge(v), ...HGm.finPt(-1, v, 2.0, 0.03)]), FIN_H: HGm.FIN_H, rudder: [HGm.finRudder.v0, HGm.finRudder.v1],
    lex: HGm.lexOutline(40), canopy: { zs: C.zs, at: cz.flatMap(z => ph.map(p => { const o = C.S.at(z, p, {}); return [o.x, o.y, o.z]; })) },
  } });
}

const seq = [
  { s: {}, dt: 0, time: 0, inside: false },
  { s: { stab: 0.1, stabDiff: 0.05, ail: 0.3, rud: -0.2, flap: 1, lef: 0.5, brake: 0.7, canopy: 1, gear: 1, wow: [0.1, 0.2, 0.25], steer: 0.4, launchBar: true, hook: 1, n: [0.9, 1.0], nozzle: [0.3, 1], ab: [0, 0.5], lights: true, stores: { aam: [1, 0], bomb: [1, 0, 0, 1] } }, dt: 0.016, time: 1.37, inside: false },
  { s: { gear: 0.4, n: [1.05, 0.8], ab: [1, 0.02], nozzle: [0.8, 0.1], lights: true, stores: { aam: [1, 1] }, stab: -0.2, ail: -0.4 }, dt: 0.05, time: 0.03, inside: true },
  { s: { gear: 0, ail: -0.5, rud: 0.3, hook: 0.5, lights: false, n: [0.7, 0.75], ab: [0, 0], stores: {} }, dt: 0.1, time: 2.2, inside: false },
  { s: { gear: 0.97, wow: [0.5, 0.5, 0.5], launchBar: true, brake: 0.01, lef: 1, flap: 0.4, ab: [0.3, 0.7], n: [1, 1], nozzle: [1.2, -0.2], lights: true }, dt: 0.016, time: 5.55, inside: false },
  { s: { canopy: 0.5, steer: -1, wow: [0.05, 0.4, 0.0], hook: 1.4, ab: [1, 1], n: [1.1, 1.1] }, dt: 0.016, time: 10.123, inside: false },
];
for (const [k, s] of seq.entries()) {
  built.animate(s.s, s.dt, s.time, s.inside);
  const w = walk(g, false);
  cases.push({ name: `anim-${k}`, input: s, output: {
    objects: w.rows, petals: P.eng.map(e => ({ sha: sha256(leBytes(e.pp.array)) })),
    materials: matObjs.map(m => ({ color: m.color ? [m.color.r, m.color.g, m.color.b] : null, opacity: m.opacity })), hookTip: V3(built.hookTip()),
  } });
}
cases.push({ name: 'materials', input: {}, output: { materials: matList, textures: texInfo } });
report(writeGolden('models/jetmodel.json', { module: 'jetmodel.js buildJetMesh', cases }));
