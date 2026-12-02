#!/usr/bin/env node
// Golden for the M151A2's canvases (game/js/units/wheeled/m151model.js buildM151Mesh, default options: its decals
// through modelkit.js starTex / stencilTex), on recording canvases, Math.random seeded around the build.
// Rust: native/crates/ngc-models-ground/tests/canvas_ground.rs.
//   node tools/golden/models/canvas-ground-m151.mjs
import { useThree, game, writeGolden, report } from '../lib.mjs';
import { setupCanvases, starKey, stKey } from './_support/groundcanvas.mjs';

useThree();
const C = setupCanvases();
const M = await game('units/wheeled/m151model.js');
const cases = [];
C.record(cases, 'm151', [starKey(false), stKey('1-7 CAV'), stKey('HQ-4'), stKey('U.S. ARMY'), stKey('USA 4D2961'), stKey('1-7 CAV   HQ-4')], () => { M.buildM151Mesh(); });
report(writeGolden('models/canvas-ground-m151.json', { module: 'units/wheeled/m151model.js (canvas)', cases }));
