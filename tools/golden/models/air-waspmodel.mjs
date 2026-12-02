#!/usr/bin/env node
// Golden traces for game/js/units/air/rotary/waspmodel.js buildWaspMesh (the RUNAWAY's RW-3 WASP; RenderKit surface
// on; the game code's Math.random seeded just before the build: the sensor cluster's saccades draw it, in the build's
// own animate({}) and after):
//   build      every object (name, type, parent, visible, renderOrder, matrixWorld; per mesh its geometry digest and
//              material), WASPM, MUZZLE, the draws so far
//   anim-<k>   animate(S, dt, time) in sequence: objects, every material's colour / opacity, the draws so far
//   materials  the material table after the sequence
// Rust: native/crates/ngc-models-air/tests/waspmodel.rs.
import { useThree, game, writeGolden, report, mulberry32 } from '../lib.mjs';
import { recorder, gameRandom } from './_support/warwalk.mjs';

useThree();
const THREE = await import('three');
const W = await game('units/air/rotary/waspmodel.js');

const cases = [], R = recorder(), V3 = v => [v.x, v.y, v.z];
const rnd = gameRandom(3303, mulberry32);
const built = W.buildWaspMesh();
const b = R.walk(built.group, true);
cases.push({ name: 'build', input: { seed: 3303 }, output: { objects: b.rows, geometries: b.geoList, WASPM: W.WASPM, MUZZLE: V3(built.MUZZLE), random: rnd.values.length } });
const seq = [
  { S: {}, dt: 0, time: 0 },
  { S: { fan: 0.8, pitch: 0.3, roll: -0.2, gear: 1, alert: 0 }, dt: 0.016, time: 1.3 },
  { S: { fan: 1, aim: [10, -3, -20], firing: true, alert: 0.5, gear: 0.2 }, dt: 0.05, time: 2.71 },
  { S: { fan: 0.5, aim: [-5, 1, 2], firing: true, alert: 1, pitch: -2, roll: 3 }, dt: 0.1, time: 4.4 },
  { S: { fan: 0.2, gear: 0.6 }, dt: 0.5, time: 6.0 },
  { S: { aim: [0, 0, 0.05], firing: false }, dt: 0.033, time: 8.1 },
  { S: { fan: 0.9, aim: [3, 4, -1], firing: true }, dt: 1.7, time: 9.37 },
  { S: { fan: 0.6 }, dt: 1.1, time: 11.0 },
];
for (const [k, st] of seq.entries()) {
  const S = { ...st.S }; if (S.aim) S.aim = new THREE.Vector3(...S.aim);
  built.animate(S, st.dt, st.time);
  cases.push({ name: `anim-${k}`, input: st, output: { objects: R.walk(built.group, false).rows, materials: R.colours(), random: rnd.values.length } });
}
rnd.restore();
cases.push({ name: 'materials', input: {}, output: R.materials() });
report(writeGolden('models/air-waspmodel.json', { module: 'waspmodel.js', cases }));
