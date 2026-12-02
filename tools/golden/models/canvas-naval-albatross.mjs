#!/usr/bin/env node
// Golden for the ALBATROSS's 2D drawings (game/js/units/naval/albatross.js): the flight deck's paint (deckTexture(),
// 720 x 2304: the non-skid and its 26,000 grit specks from rng(42), the padeyes, the angled deck's lines, the wires,
// the catapults, the JBD, the lift hazard strips, the taxi lines, the bow's "44", the deck-edge line, the scuffs) and
// the decal sheet (albatross.decals, 1024 x 1024: the island's "44", the rust streaks, the stern name, the draft marks).
// The carrier is built as naval-albatross.mjs builds it (ships.js's buildTomcat, the deck-crew stub), on recording
// canvases (tools/golden/canvas/_support/tape.mjs) instead of the canvas stub. Rust:
// native/crates/ngc-models-naval/src/albatross.rs (draw_deck, Albatross::draw_canvas); test tests/canvas_ships.rs.
//
//   node tools/golden/models/canvas-naval-albatross.mjs
import { game, writeGolden, report } from '../lib.mjs';
import { installCanvasTape, tapeOf } from '../canvas/_support/tape.mjs';
import { setup } from './_support/navalgeo.mjs';
const made = installCanvasTape();
setup();
const S = await game('ships.js');
const A = await game('units/naval/albatross.js');

const P = A.buildAlbatross(1, { buildTomcat: S.buildTomcat });
const decals = P.group.getObjectByName('albatross-decals');
const canvases = { 'albatross.decals': decals.material.map.image, 'albatross.deck': P.deck.material.map.image };
const order = Object.entries(canvases).sort((a, b) => made.indexOf(a[1]) - made.indexOf(b[1])).map(([k]) => k);
const cases = [{ name: 'names', input: {}, output: { order } }];
for (const [name, cv] of Object.entries(canvases)) cases.push({ name, input: {}, output: tapeOf(cv) });
report(writeGolden('models/canvas-naval-albatross.json', { module: 'units/naval/albatross.js (canvas)', cases }));
