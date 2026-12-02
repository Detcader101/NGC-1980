#!/usr/bin/env node
// Golden for game/js/units/defence/models.js (with kit.js): every builder through buildDefence in one process, in a
// fixed order (each bake's seed is models.js's module counter SEED++: the order matters, as in the game), on
// recording canvases (the VADS's carrier draws its stencils). Per unit: the build (objects, geometries, the userData
// contract, the bake's stats), a posed state (traverse, elevation, barrels, radar, dish, lamp, flashes, cell covers),
// and at the end every material. Rust: native/crates/ngc-models-ground/tests/defence.rs.
//   node tools/golden/models/ground-defence-models.mjs
import { useThree, game, writeGolden, report } from '../lib.mjs';
import { installCanvasTape } from '../canvas/_support/tape.mjs';
import { R, buildCase, poseCase } from './_support/defencewalk.mjs';

useThree();
installCanvasTape();
const DM = await game('units/defence/models.js');
export const ORDER = [['vads', 1], ['shilka', 1], ['ciws', 1], ['sparrow', 2], ['talon', 2], ['lance', 2], ['talonm', 2], ['lancem', 0], ['sparrow', 1], ['ciws', 0]];
const cases = [];
for (const [i, [type, side]] of ORDER.entries()) {
  const g = DM.buildDefence(type, side);
  cases.push(buildCase(`${i} ${type} build`, g, { type, side }));
  cases.push(poseCase(`${i} ${type} pose`, g, { yaw: 0.7 - i * 0.3, pitch: 0.2 + i * 0.05, spin: 1.3 * i, radar: -0.4 * i, dish: 0.1 * i }));
}
cases.push({ name: 'materials', input: { order: ORDER }, output: R.materials() });
report(writeGolden('models/ground-defence-models.json', { module: 'units/defence/models.js + kit.js', cases }));
