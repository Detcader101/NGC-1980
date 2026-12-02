#!/usr/bin/env node
// Golden for the M60A3's canvases (game/js/units/armor/tankmodel.js buildM60A3Mesh(): the stencils with their worn
// dots, the MLC 60 disc), on recording canvases, Math.random seeded around the build.
// Rust: native/crates/ngc-models-ground/tests/canvas_ground.rs.
//   node tools/golden/models/canvas-ground-tankmodel.mjs
import { useThree, game, writeGolden, report } from '../lib.mjs';
import { setupCanvases } from './_support/groundcanvas.mjs';

useThree();
const C = setupCanvases();
const TM = await game('units/armor/tankmodel.js');
const cases = [];
C.record(cases, 'm60a3', ['tank.stencil1:3-64AR', 'tank.stencil2:B-21', 'tank.stencil3:U.S.ARMY  9A1274', 'tank.mlc60', 'tank.stencil4:3-64AR  B-21', 'tank.stencil.B21.-1', 'tank.stencil.B21.1'], () => { TM.buildM60A3Mesh(); });
report(writeGolden('models/canvas-ground-tankmodel.json', { module: 'units/armor/tankmodel.js (canvas)', cases }));
