#!/usr/bin/env node
// Golden traces for game/js/hueysight.js: MIL, SIGHT_HARMONY, sightLine at several design eyes, and buildHueySight
// built as the cockpit builds it (its Lambert factory M with half emissive, its invisible hit boxes) at the design eye
// HUEY_EYE: every object (name, type, parent, matrixWorld; per mesh its geometry, every buffer, and material), the
// material table, the reticle uniforms, the hit boxes; then a sequence of toggle / lampToggle / brighter / update(dt,
// frame) calls. The two canvas textures need a document: _support/canvas-stub.mjs.
// Rust: native/crates/ngc-models-air/tests/hueysight.rs.
import { useThree, game, writeGolden, report } from '../lib.mjs';
import { geoDigest, matDigest } from './_support/digest.mjs';
import { installCanvasStub } from './_support/canvas-stub.mjs';

installCanvasStub();
useThree();
const THREE = await import('three');
const SG = await game('hueysight.js');
const EYE = [0.55, 0.16, -1.95];   // hueycockpit.js HUEY_EYE

const cases = [];
const eyes = [EYE, [0.55, 0.2, -1.9], [-0.55, 0.16, -1.95], [0, 0, 0], [0.3, -0.1, -2.4]];
cases.push({ name: 'sightLine', input: { eyes }, output: { mil: SG.MIL, harmony: SG.SIGHT_HARMONY, lines: eyes.map(e => SG.sightLine(new THREE.Vector3(...e)).toArray()) } });

// the cockpit's factory and hit boxes (hueycockpit.js M and hit)
const M = (c, o = {}) => new THREE.MeshLambertMaterial({ color: c, emissive: new THREE.Color(c).multiplyScalar(0.5), ...o });
const hitM = new THREE.MeshBasicMaterial({ visible: false }), hits = [];
const hit = (id, w, h, d, x, y, z, p, label) => { const o = new THREE.Mesh(new THREE.BoxGeometry(w, h, d), hitM); o.position.set(x, y, z); o.userData.sw = id; o.userData.label = label; p.add(o); hits.push(o); return o; };
const s = SG.buildHueySight({ eye: new THREE.Vector3(...EYE), M, hit });
const g = s.group;
const texIds = new Map();
const texName = t => { if (!t) return null; if (!texIds.has(t)) texIds.set(t, 'tex' + texIds.size); return texIds.get(t); };
const mats = new Map(), matList = [];
const matIndex = m => { if (!mats.has(m)) { mats.set(m, matList.length); matList.push(matDigest(m, texName)); } return mats.get(m); };
function walk(full) {
  const objs = [], idx = new Map();
  g.updateMatrixWorld(true);
  g.traverse(o => { idx.set(o, objs.length); objs.push(o); });
  return objs.map(o => {
    const r = { name: o.name, visible: o.visible, m: o.matrixWorld.elements.slice() };
    if (full) Object.assign(r, { type: o.type, parent: o.parent && idx.has(o.parent) ? idx.get(o.parent) : -1, renderOrder: o.renderOrder });
    if (o.isMesh) { r.mat = matIndex(o.material); if (full) r.geo = geoDigest(o.geometry, true); }
    return r;
  });
}
const U = s.glass.material.uniforms;
const uni = () => ({ toLocal: U.uToLocal.value.elements.slice(), bore: U.uBore.value.toArray(), right: U.uRight.value.toArray(), up: U.uUp.value.toArray(), lamp: U.uLamp.value, glass: U.uGlass.value, color: [U.uColor.value.r, U.uColor.value.g, U.uColor.value.b] });
cases.push({ name: 'build', input: { eye: EYE }, output: { objects: walk(true), uniforms: uni(), bore: s.bore.toArray(), state: { ...s.state }, hits: hits.map(o => [o.userData.sw, o.userData.label]) } });

const frame = (rx, ry, rz, x, y, z) => new THREE.Matrix4().compose(new THREE.Vector3(x, y, z), new THREE.Quaternion().setFromEuler(new THREE.Euler(rx, ry, rz)), new THREE.Vector3(1, 1, 1));
const seq = [
  { op: 'update', dt: 0.016, f: [0, 0, 0, 0, 0, 0] }, { op: 'toggle', v: true }, { op: 'update', dt: 0.05, f: [0.1, 0.5, -0.2, 10, 20, 30] },
  { op: 'update', dt: 0.1, f: [0.1, 0.5, -0.2, 10, 20, 30] }, { op: 'update', dt: 0, f: [-0.3, 2.1, 0.05, 0, 5, 0] }, { op: 'brighter' }, { op: 'brighter' },
  { op: 'update', dt: 0.02, f: [0, 1, 0, 0, 0, 0] }, { op: 'lampToggle' }, { op: 'update', dt: 0.02, f: [0, 1, 0, 0, 0, 0] }, { op: 'toggle' },
  { op: 'update', dt: 0.3, f: [0.2, 0, 0.1, 1, 1, 1] }, { op: 'lampToggle' }, { op: 'brighter' }, { op: 'update', dt: 0.3, f: [0.2, 0, 0.1, 1, 1, 1] },
];
for (const [k, st] of seq.entries()) {
  let ret = null;
  if (st.op === 'update') s.update(st.dt, frame(...st.f));
  else if (st.op === 'toggle') ret = st.v === undefined ? s.toggle() : s.toggle(st.v);
  else if (st.op === 'lampToggle') ret = s.lampToggle();
  else ret = s.brighter();
  cases.push({ name: `step-${k}`, input: st, output: { ret, state: { ...s.state }, uniforms: uni(), objects: walk(false) } });
}
cases.push({ name: 'materials', input: {}, output: { materials: matList } });
report(writeGolden('models/hueysight.json', { module: 'hueysight.js', cases }));
