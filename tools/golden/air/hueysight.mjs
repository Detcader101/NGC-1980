#!/usr/bin/env node
// Golden traces for the numbers of game/js/hueysight.js the helicopter layer works (the mesh is the cockpit model's,
// tools/golden/models/hueysight.mjs): MIL, SIGHT_HARMONY, sightLine at several eyes and harmonies, the sight line's
// frame (uBore / uRight / uUp) and the mount's placement for several design eyes, and long sequences of toggle /
// lampToggle / brighter / update(dt, frame) with the state, the arm's and the lamp switch's angles, uLamp and uToLocal
// after each call. The canvas textures need a document: models/_support/canvas-stub.mjs.
// Rust: native/crates/ngc-air/src/hueysight.rs, test native/crates/ngc-air/tests/hueysight_golden.rs.
import { useThree, game, writeGolden, report, mulberry32 } from '../lib.mjs';
import { installCanvasStub } from '../models/_support/canvas-stub.mjs';

installCanvasStub();
useThree();
const THREE = await import('three');
const SG = await game('hueysight.js');
const EYE = [0.55, 0.16, -1.95];   // hueycockpit.js HUEY_EYE

const cases = [];
const eyes = [EYE, [0.55, 0.2, -1.9], [-0.55, 0.16, -1.95], [0, 0, 0], [0.3, -0.1, -2.4], [1.2, 0.7, -3.3]];
const harmonies = [SG.SIGHT_HARMONY, { range: 500, v: 105, g: 1.2, launch: [0, -0.4, -0.6] }, { range: 120, v: 80, g: 9.81, launch: [1.7, -0.4, -0.6] }];
cases.push({ name: 'sightLine', input: { eyes, harmonies }, output: { mil: SG.MIL, harmony: SG.SIGHT_HARMONY, lines: harmonies.map(h => eyes.map(e => SG.sightLine(new THREE.Vector3(...e), h).toArray())) } });

const M = () => new THREE.MeshBasicMaterial();
const hit = (id, w, h, d, x, y, z, p) => { const o = new THREE.Object3D(); p.add(o); return o; };
const build = eye => {
  const s = SG.buildHueySight({ eye: new THREE.Vector3(...eye), M, hit });
  const arm = s.group.getObjectByName('sightArm'), body = s.group.getObjectByName('sightBody'), lampSw = body.children.find(o => o.type === 'Group');
  return { s, arm, lampSw, U: s.glass.material.uniforms };
};
const frames = eyes.map(eye => {
  const { s, arm, lampSw, U } = build(eye);
  return { eye, bore: U.uBore.value.toArray(), right: U.uRight.value.toArray(), up: U.uUp.value.toArray(), root: s.group.position.toArray(), sBore: s.bore.toArray(), armZ: arm.rotation.z, lampSwX: lampSw.rotation.x, state: { ...s.state } };
});
cases.push({ name: 'frames', input: {}, output: { frames } });

// sequences of the switches and the animation: scripted, then seeded
const frameOf = f => new THREE.Matrix4().compose(new THREE.Vector3(f[3], f[4], f[5]), new THREE.Quaternion().setFromEuler(new THREE.Euler(f[0], f[1], f[2])), new THREE.Vector3(1, 1, 1));
function sequence(name, seq) {
  const { s, arm, lampSw, U } = build(EYE);
  const steps = [];
  for (const st of seq) {
    let ret = null;
    const before = { ...s.state };
    if (st.op === 'update') s.update(st.dt, frameOf(st.f));
    else if (st.op === 'toggle') ret = st.v === undefined ? s.toggle() : s.toggle(st.v);
    else if (st.op === 'lampToggle') ret = s.lampToggle();
    else ret = s.brighter();
    steps.push({ st, before, ret, state: { ...s.state }, armZ: arm.rotation.z, lampSwX: lampSw.rotation.x, lamp: U.uLamp.value, toLocal: U.uToLocal.value.elements.slice() });
  }
  cases.push({ name, input: {}, steps });
}
const F0 = [0, 0, 0, 0, 0, 0], F1 = [0.1, 0.5, -0.2, 10, 20, 30];
sequence('scripted', [
  { op: 'update', dt: 0.016, f: F0 }, { op: 'toggle', v: true }, ...Array.from({ length: 40 }, () => ({ op: 'update', dt: 1 / 60, f: F1 })),
  { op: 'update', dt: 0, f: F1 }, { op: 'brighter' }, { op: 'brighter' }, { op: 'brighter' }, { op: 'brighter' }, { op: 'brighter' },
  { op: 'lampToggle' }, { op: 'update', dt: 0.02, f: F0 }, { op: 'lampToggle' }, { op: 'update', dt: 0.02, f: F0 }, { op: 'toggle' },
  ...Array.from({ length: 20 }, (_, i) => ({ op: 'update', dt: 0.05, f: [0.2, i * 0.3, 0.1, 1, 1, 1] })), { op: 'toggle', v: false }, { op: 'update', dt: 0, f: F0 },
  { op: 'toggle', v: true }, { op: 'update', dt: 0.3, f: [-1.2, 3, 0.4, -5, 2, 7] }, { op: 'update', dt: 0.3, f: [-1.2, 3, 0.4, -5, 2, 7] },
]);
const R = mulberry32(1126);
const ops = ['update', 'update', 'update', 'toggle', 'lampToggle', 'brighter'];
sequence('random', Array.from({ length: 200 }, () => {
  const op = ops[Math.floor(R() * ops.length)];
  if (op === 'update') return { op, dt: R() < 0.1 ? 0 : R() * 0.2, f: [R() * 6 - 3, R() * 6 - 3, R() * 6 - 3, R() * 100, R() * 100, R() * 100] };
  if (op === 'toggle') return R() < 0.5 ? { op } : { op, v: R() < 0.5 };
  return { op };
}));
report(writeGolden('air/hueysight.json', { module: 'hueysight', seed: 1126, cases }));
