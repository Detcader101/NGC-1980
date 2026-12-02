#!/usr/bin/env node
// Golden for the container ship's 2D drawings (game/js/units/naval/containership.js): its decal sheet (containership.decals). Built as
// naval-containership.mjs builds it, on recording canvases. Rust: native/crates/ngc-models-naval/src/containership.rs; test
// tests/canvas_ships.rs.
//
//   node tools/golden/models/canvas-naval-containership.mjs
import { game, report } from '../lib.mjs';
import { setupTape, mappedCanvases, writeCanvases } from './_support/navalcanvas.mjs';
setupTape();
const M = await game('units/naval/containership.js');
const P = M.buildContainerShip();
const all = mappedCanvases(P.group);
if (all.length !== 1) throw new Error(`containership: ${all.length} canvases`);
report(writeCanvases('models/canvas-naval-containership.json', 'units/naval/containership.js (canvas)', { 'containership.decals': all[0] }));
