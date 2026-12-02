#!/usr/bin/env node
// Golden for the LEVIATHAN's 2D drawings (game/js/units/naval/leviathan.js): its decal sheet (leviathan.decals). Built as
// naval-leviathan.mjs builds it, on recording canvases. Rust: native/crates/ngc-models-naval/src/leviathan.rs; test
// tests/canvas_ships.rs.
//
//   node tools/golden/models/canvas-naval-leviathan.mjs
import { game, report } from '../lib.mjs';
import { setupTape, mappedCanvases, writeCanvases } from './_support/navalcanvas.mjs';
setupTape();
const M = await game('units/naval/leviathan.js');
const P = M.buildLeviathan();
const all = mappedCanvases(P.group);
if (all.length !== 1) throw new Error(`leviathan: ${all.length} canvases`);
report(writeCanvases('models/canvas-naval-leviathan.json', 'units/naval/leviathan.js (canvas)', { 'leviathan.decals': all[0] }));
