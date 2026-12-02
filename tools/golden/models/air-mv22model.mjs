#!/usr/bin/env node
// Golden traces for game/js/units/air/rotary/mv22model.js buildMV22Mesh (the RUNAWAY's MV-22B; RenderKit surface on,
// canvases from the stub, the game code's Math.random seeded just before the build: the proprotors' start phase,
// then the glyph stencils' spray dots, drawn on the stub canvas):
//   build      every object (name, type, parent, visible, renderOrder, matrixWorld; per mesh its geometry digest and
//              material(s)), MV22M, RAMP_END, the proprotors' phase, the draws
//   anim-<k>   animate(S, dt, time) in sequence: objects (with the meshes' materials), every material's colour /
//              opacity, the proprotors' phase
//   materials  the material table after the sequence
// Rust: native/crates/ngc-models-air/tests/mv22model.rs.
import { useThree, game, writeGolden, report, mulberry32 } from '../lib.mjs';
import { installCanvasStub } from './_support/canvas-stub.mjs';
import { recorder, gameRandom } from './_support/warwalk.mjs';

useThree();
installCanvasStub();
const M = await game('units/air/rotary/mv22model.js');

const cases = [], R = recorder(), V3 = v => [v.x, v.y, v.z];
const rnd = gameRandom(2201, mulberry32);
const built = M.buildMV22Mesh();
rnd.restore();
const b = R.walk(built.group, true);
const psi = () => built.parts.nacelles.map(n => n.psi);
cases.push({ name: 'build', input: { seed: 2201 }, output: { objects: b.rows, geometries: b.geoList, MV22M: M.MV22M, RAMP_END: V3(built.RAMP_END), psi: psi(), random: rnd.values.length } });
const seq = [
  { S: {}, dt: 0, time: 0 },
  { S: { nr: 1, nac: Math.PI / 2, tR: { tx: 0.02, ty: -0.01 }, tL: { tx: -0.01, ty: 0.02 }, coll: 0.6, gear: 1, ramp: 0, flap: 1, el: 0.2, rud: -0.3, ail: 0.4, run: true }, dt: 0.016, time: 1.31 },
  { S: { nr: 0.9, nac: 0.3, gear: 0.3, ramp: 0.5, flap: 0, th75: 0.45, run: false }, dt: 0.05, time: 2.0 },
  { S: { nr: 0.2, nac: 0, fold: 0.3, gear: 0 }, dt: 0.1, time: 3.95 },
  { S: { nr: 0, nac: 0, fold: 1, ramp: 1 }, dt: 0.5, time: 5.2 },
  { S: { nr: 0.5, nac: 1.66, fold: 0, gear: 1, ramp: -1, tR: { tx: 0.0, ty: 0.03 } }, dt: 0.033, time: 7.8 },
];
for (const [k, st] of seq.entries()) {
  built.animate({ ...st.S }, st.dt, st.time);
  cases.push({ name: `anim-${k}`, input: st, output: { objects: R.walk(built.group, false).rows, materials: R.colours(), psi: psi() } });
}
cases.push({ name: 'materials', input: {}, output: R.materials() });
report(writeGolden('models/air-mv22model.json', { module: 'mv22model.js', cases }));
