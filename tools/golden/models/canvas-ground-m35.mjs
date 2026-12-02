#!/usr/bin/env node
// Golden for the M35A2's canvases (game/js/units/wheeled/m35model.js buildM35Mesh, default options: its decals
// through modelkit.js starTex / stencilTex), on recording canvases, Math.random seeded around the build.
// Rust: native/crates/ngc-models-ground/tests/canvas_ground.rs.
//   node tools/golden/models/canvas-ground-m35.mjs
import { useThree, game, writeGolden, report } from '../lib.mjs';
import { setupCanvases, starKey, stKey } from './_support/groundcanvas.mjs';

useThree();
const C = setupCanvases();
const M = await game('units/wheeled/m35model.js');
const cases = [];
C.record(cases, 'm35', [starKey(false), stKey('USA 4C6620'), stKey('2-504 FA'), stKey('HQ-12'), stKey('2-504 FA   HQ-12'), stKey('U.S. ARMY')], () => { M.buildM35Mesh(); });
report(writeGolden('models/canvas-ground-m35.json', { module: 'units/wheeled/m35model.js (canvas)', cases }));
