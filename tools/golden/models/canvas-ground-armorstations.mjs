#!/usr/bin/env node
// Golden for the crew stations' plates (game/js/units/armor/armorstations.js buildStations on the M60A3 and the
// M113A2 interiors: every plate's canvas), on recording canvases. Rust: native/crates/ngc-models-ground/tests/canvas_ground.rs.
//   node tools/golden/models/canvas-ground-armorstations.mjs
import { useThree, game, writeGolden, report } from '../lib.mjs';
import { setupCanvases } from './_support/groundcanvas.mjs';

useThree();
const C = setupCanvases();
const TI = await game('units/armor/tankinterior.js');
const AS = await game('units/armor/armorstations.js');
const TM = await game('units/armor/tankmodel.js');
const M113 = await game('units/armor/m113model.js');
const cases = [];
for (const type of ['m60', 'm113']) {
  const model = type === 'm60' ? TM.buildM60A3Mesh() : M113.buildM113Mesh();
  const I = type === 'm60' ? TI.buildTankInterior() : TI.buildM113Interior();
  C.record(cases, `${type} stations`, 0, () => { AS.buildStations(I, model, type); }, { type });
}
report(writeGolden('models/canvas-ground-armorstations.json', { module: 'units/armor/armorstations.js (canvas)', cases }));
