#!/usr/bin/env node
// Golden for the drawing half of game/js/units/wheeled/modelkit.js: starTex (both rings) and stencilTex (the defaults
// and every argument), each on a recording canvas made by decalTex, Math.random = mulberry32(seed) per case.
// Rust: native/crates/ngc-models-ground/src/canvas.rs (star, stencil); test tests/canvas_ground.rs.
//   node tools/golden/models/canvas-ground-modelkit.mjs
import { useThree, game, seedRandom, writeGolden, report } from '../lib.mjs';
import { tapeOf } from '../canvas/_support/tape.mjs';
import { setupCanvases } from './_support/groundcanvas.mjs';

useThree();
setupCanvases();
const MK = await game('units/wheeled/modelkit.js');
const cases = [];
const add = (fn, args, seed, make) => {
  const R = seedRandom(seed);
  let t; try { t = make(); } finally { R.restore(); }
  cases.push({ name: `${fn}#${cases.length}`, input: { fn, args, seed }, output: { calls: R.calls, tape: tapeOf(t.image) } });
};
add('star', [false], 11, () => MK.starTex(false));
add('star', [true], 12, () => MK.starTex(true));
for (const [i, a] of [['USA 4D2961'], ['1-7 CAV'], [''], ['U.S. ARMY', 512, 96], ['HQ-4', 300, 64], ['A-23', 256, 48, '#1c1c18'],
  ['ИКС 7', 128, 128, '#fff', 'bold 30px Arial'], ['1-7 CAV   HQ-4', 777, 33, 'rgba(230,220,200,0.8)', 'italic 12px monospace']].entries()) {
  add('stencil', a, 20 + i, () => MK.stencilTex(...a));
}
report(writeGolden('models/canvas-ground-modelkit.json', { module: 'units/wheeled/modelkit.js (canvas)', cases }));
