#!/usr/bin/env node
// Golden for the ALBATROSS bridge's instrument faces (game/js/interiors/bridgegear.js createBridgeLive: sill, helm,
// eot, scope0, scope1, prifly, board), on recording canvases. The interior is made as naval-interior.mjs makes it.
// Rust: native/crates/ngc-models-naval/src/bridgegear.rs, shipgeo.rs (BridgeLive::update_live / draw_canvas); test
// tests/canvas_ships.rs.
//
//   node tools/golden/models/canvas-naval-bridgegear.mjs
//
//   names        the faces' canvases in creation order
//   bridgegear.* each face as createBridgeLive leaves it (the board drawn once, the live faces by draw(null, null, 0))
//   steps        a script of L.update(u, dt, t, S, near) calls: after each, whether the faces were redrawn, the sweep,
//                and per face the calls that redraw added to its canvas (each redraw draws over the last one), with
//                the context state the redraw started from where it is not a new canvas's (state left by the last)
//                (eotIndex is not exported: it is checked through the eot face's pointer, telV across its steps)
import { game, writeGolden, report } from '../lib.mjs';
import { tapeOf } from '../canvas/_support/tape.mjs';
import { setupTape, canvasCases } from './_support/navalcanvas.mjs';
setupTape();
const S = await game('ships.js');
const A = await game('units/naval/albatross.js');
const SI = await game('interiors/shipint.js');
const BG = await game('interiors/bridgegear.js');

const parts = A.buildAlbatross(1, { buildTomcat: S.buildTomcat });
const INT = SI.createAlbInterior({ yaw: 0, p: { x: 0, y: 0, z: 0 }, parts });
const L = BG.createBridgeLive(INT), F = L.faces;
const faces = { sill: F.sill, helm: F.helmF, eot: F.eotF, scope0: F.scopes[0], scope1: F.scopes[1], prifly: F.pf, board: F.board };
const canvases = Object.fromEntries(Object.entries(faces).map(([k, f]) => [`bridgegear.${k}`, f.cv]));
const cases = canvasCases(canvases);

const DEFAULTS = { fillStyle: '#000000', strokeStyle: '#000000', lineWidth: 1, lineCap: 'butt', lineJoin: 'miter', miterLimit: 10, lineDashOffset: 0, font: '10px sans-serif', textAlign: 'start', textBaseline: 'alphabetic', globalAlpha: 1, globalCompositeOperation: 'source-over' };
const leak = f => Object.fromEntries(Object.entries(DEFAULTS).filter(([k, v]) => f.x[k] !== v).map(([k]) => [k, f.x[k]]));
const U = [
  { yaw: 0.3, speed: 5, deckStatus: 'AMBER' }, { yaw: -2.5, speed: 12, deckStatus: 'RED' }, { yaw: 7, speed: 0 }, { yaw: 1, speed: 0.3 },
  { yaw: -0.01, speed: 0.8, deckStatus: 'GREEN' }, { yaw: 3.14159, speed: -7.5, deckStatus: '' },
];
// [u (index into U or null), dt, t, S, near]
const STEPS = [
  [null, 0.1, 1.0, null, false], [0, 0.1, 2.0, { telV: 0.5, helmV: 0.2 }, true], [0, 0.1, 2.1, { telV: 0.5, helmV: 0.2 }, true],
  [1, 0.2, 2.3, { telV: -0.2, helmV: -0.95 }, true], [2, 0.3, 3725.5, { telV: 1.2, helmV: 1.5 }, true], [3, 0.5, 50000, null, true],
  [4, 0.25, 7200.9, null, true], [null, 0.3, 9999, { telV: -1, helmV: 0 }, true], [null, 1.0, 10, null, false],
  [5, 0.3, 43201.7, { telV: 0.06, helmV: -0.3 }, true], [5, 0.24, 43202, { telV: 0.95, helmV: 0.91 }, true], [1, 0.02, 0.5, { telV: 0.7, helmV: 0 }, true],
  [4, 0.3, -4000.25, { telV: -0.5, helmV: 0.95 }, true],   // a negative time: the clock's Date borrows from the day, t % 2 is negative
];
const seen = Object.fromEntries(Object.entries(faces).map(([k, f]) => [k, tapeOf(f.cv).ops.length]));
const steps = [];
for (const [ui, dt, t, s, near] of STEPS) {
  const before = Object.fromEntries(Object.entries(faces).map(([k, f]) => [k, leak(f)]));
  L.update(ui === null ? null : U[ui], dt, t, s, near);
  const out = {}; let redrawn = false;
  for (const [k, f] of Object.entries(faces)) {
    const ops = tapeOf(f.cv).ops, added = ops.slice(seen[k]);
    seen[k] = ops.length;
    if (added.length) { redrawn = true; out[k] = { width: f.W, height: f.H, ops: added, leak: before[k] }; }
  }
  steps.push({ redrawn, faces: out });
}
cases.push({ name: 'steps', input: { U, steps: STEPS }, output: { steps } });
report(writeGolden('models/canvas-naval-bridgegear.json', { module: 'interiors/bridgegear.js (canvas)', cases }));
