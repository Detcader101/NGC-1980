#!/usr/bin/env node
// Golden for the M113A2's and the M741A1's canvases (game/js/units/armor/m113model.js buildM113Mesh: the stencils),
// on recording canvases. Rust: native/crates/ngc-models-ground/tests/canvas_ground.rs.
//   node tools/golden/models/canvas-ground-m113model.mjs
import { useThree, game, writeGolden, report } from '../lib.mjs';
import { setupCanvases } from './_support/groundcanvas.mjs';

useThree();
const C = setupCanvases();
const M = await game('units/armor/m113model.js');
const cases = [];
const keys = (u, v) => [`m113.stencil1:${u}  ${v}`, `m113.stencil2:${u}`, `m113.stencil3:${v}`, `m113.stencil4:${v.replace('-', '')}`, `m113.stencil5:${v.replace('-', '')}`];
C.record(cases, 'm113a2', keys('2-41IN', 'C-12'), () => { M.buildM113Mesh(); });
C.record(cases, 'm741a1', keys('5-52ADA', 'A-23'), () => { M.buildM113Mesh({ variant: 'm741', codes: ['5-52ADA', 'A-23'], seed: 4.1, dirt: 0.8 }); });
report(writeGolden('models/canvas-ground-m113model.json', { module: 'units/armor/m113model.js (canvas)', cases }));
