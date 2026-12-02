#!/usr/bin/env node
// Golden for the village cars' canvases (game/js/units/wheeled/civmodel.js buildCivMesh: number plates, badges and
// tailgate lettering through modelkit.js decalTex), on recording canvases, the four built in one process.
// Rust: native/crates/ngc-models-ground/tests/canvas_ground.rs.
//   node tools/golden/models/canvas-ground-civmodel.mjs
import { useThree, game, writeGolden, report } from '../lib.mjs';
import { setupCanvases } from './_support/groundcanvas.mjs';

useThree();
const C = setupCanvases();
const CM = await game('units/wheeled/civmodel.js');
const { WHEELED } = await game('units/wheeled/index.js');
const cases = [];
const KEYS = {
  landrover: ['plate:KXA 409F#f2f0e6', 'plate:KXA 409F#e8c838', 'let:LAND-ROVER#e8e6dc'],
  hilux: ['let:TOYOTA#d8dade', 'let:TOYOTA#e8e6dc', 'plate:JL-62-41#f2f0e6'],
  beetle: ['plate:VW 1200#f2f0e6', 'plate:DK 54-17#f2f0e6'],
  lada: ['let:ЖИГУЛИ#d8dade', 'plate:Ж 41-27 ГР#f2f0e6'],
};
for (const [id, keys] of Object.entries(KEYS)) C.record(cases, id, keys, () => { CM.buildCivMesh({ spec: WHEELED[id].spec }); });
report(writeGolden('models/canvas-ground-civmodel.json', { module: 'units/wheeled/civmodel.js (canvas)', cases }));
