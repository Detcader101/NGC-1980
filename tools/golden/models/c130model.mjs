#!/usr/bin/env node
// Golden traces for game/js/units/air/c130model.js buildC130Mesh (the KC-130R, RenderKit surface on; canvases from the
// stub):
//   build      every object in traverse order (name, type, parent, visible, renderOrder, the 16 matrixWorld elements;
//              per mesh / line its geometry digest and material(s)), handles, C130M, the LOD registry
//   heads      the crew figures' head fits headsetGeometry measures (crewfig.js: another agent's), and the headset
//   wear       wearAt at sample points for every kind
//   anim-<k>   animate(S, dt, time, inside) in sequence: objects, the meshes' materials, every material's colour /
//              opacity, the props' phase
//   materials  the material table (a RenderKit range view: its base's patches + 'rklod:<near>:<far>')
// The crew figures are recorded by name and transform only. Rust: native/crates/ngc-models-air/tests/c130model.rs.
import { useThree, game, writeGolden, report } from '../lib.mjs';
import { geoDigest, matDigest, patchTokens } from './_support/digest.mjs';
import { installCanvasStub } from './_support/canvas-stub.mjs';

useThree();
installCanvasStub();
const THREE = await import('three');
const C = await game('units/air/c130model.js');
const CF = await game('interiors/crewfig.js');
const LOD = await game('renderkit/lod.js');

const FULL = new Set(JSON.parse(process.env.C130_FULL || '[]'));
const built = C.buildC130Mesh();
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
const isCrew = o => o.name === 'crewSeen';
function walk(root, full) {
  const objs = [], idx = new Map(), geos = new Map(), geoList = [];
  root.updateMatrixWorld(true);
  root.traverse(o => { idx.set(o, objs.length); objs.push(o); });
  const rows = objs.map(o => {
    const r = { name: o.name, visible: o.visible, m: o.matrixWorld.elements.slice() };
    if (full) Object.assign(r, { type: o.type, parent: o.parent && idx.has(o.parent) ? idx.get(o.parent) : -1, renderOrder: o.renderOrder });
    if ((o.isMesh || o.isLineSegments) && !isCrew(o)) {
      r.mat = Array.isArray(o.material) ? o.material.map(matIndex) : matIndex(o.material);
      if (full) { if (!geos.has(o.geometry)) { geos.set(o.geometry, geoList.length); geoList.push(geoDigest(o.geometry, FULL.has(o.name))); } r.geo = geos.get(o.geometry); }
    }
    if (isCrew(o) && full) r.crew = true;
    return r;
  });
  return { rows, geoList, idx };
}
const V3 = v => [v.x, v.y, v.z];
const names = a => a.map(o => o.name);
const cases = [];
const w1 = walk(g, true);
const P = built.parts;
const handles = {
  props: P.props.map(p => ({ P: p.P.name, spin: p.spin.name, blades: names(p.blades), disc: p.disc.name, psi: p.psi })),
  flaps: P.flaps.map(f => ({ G: f.G.name, axis: V3(f.axis), s: f.s })), ails: P.ails.map(f => ({ G: f.G.name, axis: V3(f.axis), s: f.s })),
  elevs: names(P.elevs), rudder: P.rudder.name, mainG: P.mainG.map(m => [m.G.name, m.strut.name, m.wl.name, m.y0]), noseGear: P.noseGear.name,
  ramp: P.ramp.name, cargoDoor: P.cargoDoor.name, paraDoors: P.paraDoors.map(d => [d.D.name, d.plat.name, d.defl.name, d.s]), beacons: names(P.beacons), shell: names(built.shell),
};
const lods = lodEntries.map(e => ({ root: w1.idx.get(e.root), kind: e.kind, r: e.r, c: e.c ? V3(e.c) : null, levels: e.levels.map(l => ({ object: w1.idx.get(l.object), near: l.near, far: Number.isFinite(l.far) ? l.far : -1 })) }));
cases.push({ name: 'build', input: {}, output: { objects: w1.rows, geometries: w1.geoList, handles, lods, C130M: C.C130M, glazing: C.C130_GLAZING.map(p => ({ name: p.name, x: p.x || null, y: p.y || null, z: p.z || null })) } });

{ // the headset: the head fits of the two figures the build makes (left seed 4, right seed 3) and the geometry
  const fit = gg => { const p = gg.attributes.position; let top = -9; for (let i = 0; i < p.count; i++) top = Math.max(top, p.getY(i));
    let hx = 0; for (let i = 0; i < p.count; i++) { const y = p.getY(i); if (y > top - 0.15 && y < top - 0.09) hx = Math.max(hx, Math.abs(p.getX(i))); }
    let zs = 0, n = 0; for (let i = 0; i < p.count; i++) { const y = p.getY(i); if (y > top - 0.15 && y < top - 0.09 && Math.abs(p.getX(i)) > hx - 0.012) { zs += p.getZ(i); n++; } }
    let mz = -9; for (let i = 0; i < p.count; i++) { const y = p.getY(i); if (y > top - 0.22 && y < top - 0.18 && Math.abs(p.getX(i)) < 0.03) mz = Math.max(mz, p.getZ(i)); }
    return { top, hx, zs, n, mz }; };
  const out = [4, 3].map(seed => { const cg = CF.crewGeometry('pilot', 'seated', { arms: 'controls', seed }); return { seed, fit: fit(cg), headset: geoDigest(C.headsetGeometry(cg), true) }; });
  cases.push({ name: 'heads', input: {}, output: { heads: out } });
}
{ // wearAt and the module's helpers at sample points
  const pts = []; for (let i = 0; i < 300; i++) pts.push([+(-22 + 44 * ((i * 37) % 300) / 300).toFixed(3) + 0, +(-2.6 + 11 * ((i * 61) % 300) / 300).toFixed(3) + 0, +(-13 + 30 * i / 300).toFixed(3) + 0]);
  const kinds = ['skin', 'wing', 'nacelle', 'ramp', 'gear'];
  cases.push({ name: 'wear', input: { pts, kinds }, output: { wear: kinds.map(kd => pts.map(([x, y, z]) => C.wearAt(x, y, z, kd, [0, 0, 0]))) } });
}

const E = (N, beta) => ({ N, beta });
const seq = [
  { S: {}, dt: 0, time: 0, inside: false },
  { S: { eng: [E(0.1, 20), E(0.3, 30), E(0.5, 40), E(1, 60)], flap: 0.5, ail: 0.2, ele: 0.3, rud: -0.4, gear: 1, wow: [0.05, 0.1, 0.1, 0.2, 0.2], steer: 0.3, ramp: 0.6, door: [1, 0.4], jumpLight: 'red' }, dt: 0.016, time: 1.37, inside: false },
  { S: { eng: [E(1, 30), E(1, 30), E(1, 30), E(1, 30)], flap: 1, ail: -0.7, ele: -0.6, rud: 1, gear: 0.4, ramp: 1.25, door: [0, 1], jumpLight: 'green' }, dt: 0.05, time: 2.05, inside: true },
  { S: { eng: [E(0.9, 25), E(0.02, 92.5), E(0.7, null), E(0.36, 10)], gear: 0, ramp: 2, jumpLight: 'green' }, dt: 0.1, time: 2.4, inside: false },
  { S: { flap: 0.2, gear: 0.97, wow: [0.3, 0.1, 0.0, 0.0, 0.1], door: [0.95, 0.95], jumpLight: 'off' }, dt: 0.016, time: 5.55, inside: false },
  { S: { eng: [E(1, 30), E(1, 30), E(1, 30), E(1, 30)] }, dt: 0.033, time: 10.06, inside: false },
];
for (const [k, s] of seq.entries()) {
  built.animate(s.S, s.dt, s.time, s.inside);
  const w = walk(g, false);
  cases.push({ name: `anim-${k}`, input: s, output: { objects: w.rows, materials: matObjs.map(m => ({ color: m.color ? [m.color.r, m.color.g, m.color.b] : null, opacity: m.opacity })), psi: P.props.map(p => p.psi) } });
}
cases.push({ name: 'materials', input: {}, output: { materials: matList, textures: texInfo } });
report(writeGolden('models/c130model.json', { module: 'c130model.js buildC130Mesh', cases }));
