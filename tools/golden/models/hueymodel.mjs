#!/usr/bin/env node
// Golden traces for game/js/hueymodel.js: buildHueyClassic() (the low-poly fallback model) and buildHueyMesh's choice.
//   build      every object in traverse order (name, type, parent, visible, renderOrder, matrixWorld; per mesh its
//              geometry, every buffer, and its material(s)), the handles
//   anim-<k>   a sequence of animate(S, dt, time, inside) calls: per object visible + matrixWorld, per mesh its
//              material, per material colour / opacity
//   materials  the material table (matDigest; decal textures by id)
// The two canvas decals need a document: tools/golden/models/_support/canvas-stub.mjs. Crew figures (crewfig.js:
// another agent's) by name and transform only. Rust: native/crates/ngc-models-air/tests/hueymodel.rs.
import { useThree, game, writeGolden, report } from '../lib.mjs';
import { geoDigest, matDigest } from './_support/digest.mjs';
import { installCanvasStub } from './_support/canvas-stub.mjs';

installCanvasStub();
useThree();
const THREE = await import('three');
const HM = await game('hueymodel.js');

const CREW = new Set(['pilot', 'gunnerBody', 'crewChiefBody']);
const built = HM.buildHueyClassic();
const g = built.group;
const texIds = new Map();
const texName = t => { if (!t) return null; if (!texIds.has(t)) texIds.set(t, 'tex' + texIds.size); return texIds.get(t); };
const mats = new Map(), matList = [];
const matIndex = m => { if (!mats.has(m)) { mats.set(m, matList.length); matList.push(matDigest(m, texName)); } return mats.get(m); };
const geos = new Map(), geoList = [];
const geoIndex = o => { if (!geos.has(o.geometry)) { geos.set(o.geometry, geoList.length); geoList.push(geoDigest(o.geometry, true)); } return geos.get(o.geometry); };
function walk(root, full) {
  const objs = [], idx = new Map();
  root.updateMatrixWorld(true);
  root.traverse(o => { idx.set(o, objs.length); objs.push(o); });
  return objs.map(o => {
    const r = { name: o.name, visible: o.visible, m: o.matrixWorld.elements.slice() };
    if (full) Object.assign(r, { type: o.type, parent: o.parent && idx.has(o.parent) ? idx.get(o.parent) : -1, renderOrder: o.renderOrder });
    if (o.isMesh) {
      r.mat = Array.isArray(o.material) ? o.material.map(matIndex) : matIndex(o.material);
      if (full) { if (CREW.has(o.name)) r.crew = true; else r.geo = geoIndex(o); }
    }
    return r;
  });
}
const cases = [];
const P = built.parts;
const handles = {
  mast: P.mast.name, spin: P.spin.name, teeter: P.teeter.name, stab: P.stab.name, disc: P.disc.name, swash: P.swash.name, tailRotor: P.tailRotor.name,
  elevator: P.elevator.name, gun: P.gun.name, gunner: P.gunner.name, beam: P.beam.name,
  blades: P.blades.map(b => [b.flap.name, b.pitch.name, b.body.name, b.tip.name]), pods: P.pods.map(p => p.length), shell: built.shell.map(o => o.name),
};
cases.push({ name: 'build', input: {}, output: { objects: walk(g, true), geometries: geoList, handles } });
// buildHueyMesh: the hi-fi model unless { classic: true } (RenderKit surface is on)
cases.push({ name: 'choice', input: {}, output: { default: HM.buildHueyMesh().stats ? 'hifi' : 'classic', classic: HM.buildHueyMesh({ classic: true }).stats ? 'hifi' : 'classic' } });

const V = (x, y, z) => new THREE.Vector3(x, y, z);
const seq = [
  { S: { nr: 1, tx: 0.1, ty: -0.05, coll: 0.5, run: true, n1: 0.9 }, dt: 0.016, time: 0.37, inside: false },
  { S: { nr: 1, tx: -0.08, ty: 0.12, coll: 0.7, run: true, n1: 1.0, firing: true, aim: [-1, -0.3, -0.2] }, dt: 0.05, time: 1.02, inside: false },
  { S: { nr: 0.6, ped: 0.5, cone: 0.08, rockets: 9, light: true, aim: [-0.6, 0.5, 0.6] }, dt: 0.1, time: 1.55, inside: true },
  { S: { nr: 0.9, rotorHp: 0, tailLost: true, n1: 0.5, rockets: 3 }, dt: 0.033, time: 2.04, inside: false },
  { S: { nr: 0.3, firing: true, tx: 0.2, ty: 0.2, coll: 1, rockets: 0, aim: [1, 0, 0] }, dt: 0.5, time: 2.5123, inside: false },
  { S: {}, dt: 0.016, time: 8.0, inside: false },
];
for (const [k, s] of seq.entries()) {
  const S = { ...s.S }; if (S.aim) S.aim = V(...S.aim);
  built.animate(S, s.dt, s.time, s.inside);
  const objs = walk(g, false);
  const byIdx = [...mats.entries()].sort((a, b) => a[1] - b[1]).map(e => e[0]);
  cases.push({ name: `anim-${k}`, input: s, output: { objects: objs, materials: byIdx.map(m => ({ color: [m.color.r, m.color.g, m.color.b], opacity: m.opacity })) } });
}
cases.push({ name: 'materials', input: {}, output: { materials: matList } });
report(writeGolden('models/hueymodel.json', { module: 'hueymodel.js buildHueyClassic, buildHueyMesh', cases }));
