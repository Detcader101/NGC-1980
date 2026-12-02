#!/usr/bin/env node
// Golden traces for game/js/units/air/rotary/ch46model.js buildCH46Mesh (the CH-46E Sea Knight; RenderKit surface on,
// canvases from the stub, the game code's Math.random seeded just before the build: the two rotors' start phase):
//   build      every object (name, type, parent, visible, renderOrder, matrixWorld; per mesh its geometry digest and
//              material(s)), CH46M, RAMP_END, GUNS, the rotors' phase, the LOD registry
//   anim-<k>   animate(S, dt, time) in sequence: objects (with the meshes' materials), every material's colour /
//              opacity, the rotors' phase
//   materials  the material table after the sequence
// Rust: native/crates/ngc-models-air/tests/ch46model.rs.
import { useThree, game, writeGolden, report, mulberry32 } from '../lib.mjs';
import { installCanvasStub } from './_support/canvas-stub.mjs';
import { recorder, gameRandom } from './_support/warwalk.mjs';

useThree();
installCanvasStub();
const THREE = await import('three');
const C = await game('units/air/rotary/ch46model.js');
const LOD = await game('renderkit/lod.js');

const cases = [], R = recorder(), V3 = v => [v.x, v.y, v.z];
const rnd = gameRandom(4601, mulberry32);
const built = C.buildCH46Mesh();
rnd.restore();
const b = R.walk(built.group, true);
const P = built.parts;
const psi = () => P.rotors.map(r => r.psi);
cases.push({ name: 'build', input: { seed: 4601 }, output: { objects: b.rows, geometries: b.geoList, lods: R.lods(LOD.lodEntries()), CH46M: C.CH46M,
  RAMP_END: V3(built.RAMP_END), GUNS: built.GUNS.map(V3), psi: psi(), random: rnd.values.length } });
const V = (x, y, z) => new THREE.Vector3(x, y, z);
const seq = [
  { S: {}, dt: 0, time: 0 },
  { S: { nr: 1, F: { tx: 0.02, ty: -0.03 }, A: { tx: -0.01, ty: 0.015 }, coll: 0.5, cone: 0.08, ramp: 0, run: true, light: true, n1: 0.9 }, dt: 0.016, time: 2.25 },
  { S: { nr: 0.6, F: { tx: 0.0, ty: 0.01 }, ramp: 0.7, gunAim: [5, -2, -1], gunFiring: true, n1: 0.6 }, dt: 0.05, time: 3.31 },
  { S: { nr: 0.2, ramp: 1, gunAim: [-3, -1, 2], gunFiring: true, cone: -0.02 }, dt: 0.1, time: 7.25 },
  { S: { nr: 1, ramp: 0.3, gunAim: [0.1, 0, -1], coll: 0.1, run: false }, dt: 0.033, time: 9.9 },
  { S: { nr: 0.9, ramp: -0.5, gunAim: [0.2, 0.1, 0.1], n1: 1.2, light: false }, dt: 0.2, time: 13.02 },
];
for (const [k, st] of seq.entries()) {
  const S = { ...st.S }; if (S.gunAim) S.gunAim = V(...S.gunAim);
  built.animate(S, st.dt, st.time);
  cases.push({ name: `anim-${k}`, input: st, output: { objects: R.walk(built.group, false).rows, materials: R.colours(), psi: psi() } });
}
cases.push({ name: 'materials', input: {}, output: R.materials() });
report(writeGolden('models/air-ch46model.json', { module: 'ch46model.js', cases }));
