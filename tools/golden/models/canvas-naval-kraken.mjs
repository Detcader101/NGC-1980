#!/usr/bin/env node
// Golden for the KRAKEN's 2D drawings (game/js/units/naval/kraken.js): the flight deck's paint (deckTexture(),
// 640 x 2016: non-skid and grit from rng(81), the angled deck's lines and wires, the EMALS tracks, the elevator
// outlines, the painted-out "82" with glyphs rng(5), the conduits, oil) and the decal sheet (kraken.decals). Built as
// naval-kraken.mjs builds it, on recording canvases. Rust: native/crates/ngc-models-naval/src/kraken.rs; test
// tests/canvas_ships.rs.
//
//   node tools/golden/models/canvas-naval-kraken.mjs
import { game, report } from '../lib.mjs';
import { setupTape, mappedCanvases, writeCanvases } from './_support/navalcanvas.mjs';
setupTape();
const K = await game('units/naval/kraken.js');
const P = K.buildKraken();
const deck = P.deck.material.map.image, rest = mappedCanvases(P.group).filter(c => c !== deck);
if (rest.length !== 1) throw new Error(`kraken: ${rest.length} other canvases`);
report(writeCanvases('models/canvas-naval-kraken.json', 'units/naval/kraken.js (canvas)', { 'kraken.deck': deck, 'kraken.decals': rest[0] }));
