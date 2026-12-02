#!/usr/bin/env node
// Golden traces for the C-130 heavy drop (game/js/units/air/airlift/heavydrop.js). Rust side:
// native/crates/ngc-air/src/airlift/heavydrop.rs, test native/crates/ngc-air/tests/heavydrop_golden.rs.
//
//   node tools/golden/air/heavydrop.mjs
//
// Load flights (every rigged vehicle, winds, streamers, a load over a hill) recorded one step at a time from their
// state; whole drops (simulateDrop); openFrac / dragArea on a time grid; rigging, c130Check, landingOutcome on a grid.
import { writeGolden, report, game } from '../lib.mjs';

const HD = await game('units/air/airlift/heavydrop.js');
const cases = [];
const snap = L => ({ p: [...L.p], v: [...L.v], t: L.t, g: L.g, gMax: L.gMax, phase: L.phase, landed: L.landed, vzLand: L.vzLand, swing: L.swing, swingV: L.swingV });
const hill = (x, z) => 30 * Math.exp(-((x - 40) * (x - 40) + (z + 300) * (z + 300)) / 20000);
for (const [type, wind, streamers, v0, ground] of [['m151', [4, 0], 0, [0, 0, -60], 'flat'], ['m35', [0, -3], 1, [5, 0, -55], 'flat'], ['m113', [2, 2], 2, [0, -2, -62], 'hill'], ['m113', [0, 0], 6, [0, 0, -60], 'flat']]) {
  const R = HD.rigging(type), L = HD.createLoadFlight(R, [0, 335, 0], v0, wind, { streamers }), c = { name: `flight-${type}-${streamers}`, input: { type, wind, streamers, ground }, steps: [] }; cases.push(c);
  const g = ground === 'hill' ? hill : () => 0; let f = 0;
  while (!L.landed && L.t < 300) { const before = snap(L), h = 1 / 120; L.step(h, g); if (f % 97 === 0 || f < 3 || L.landed) c.steps.push({ h, before, after: snap(L) }); f++; }
}
const pure = { name: 'pure', output: {
  rigging: Object.keys(HD.RIGGING).map(t => { const r = HD.rigging(t); return [t, r.rigged, r.extCdS, r.mainCdS]; }),
  c130Check: [...Object.keys(HD.RIGGING), 'hilux'].map(t => [t, HD.c130Check(t)]),
  openFrac: Array.from({ length: 70 }, (_, i) => [i * 0.1, HD.openFrac(i * 0.1)]),
  dragArea: ['m151', 'm35', 'm113'].flatMap(t => [0, 1, 2].flatMap(s => [0.3, 1.0, 1.9, 2.5, 4.4, 6.2].map(x => [t, s, x, HD.dragArea(HD.rigging(t), x, s)]))),
  drops: [['m151', [4, 0], 0], ['m35', [4, 0], 0], ['m113', [4, 0], 0], ['m35', [0, 6], 1], ['m113', [-3, 1], 3]].map(([t, wind, streamers]) => { const d = HD.simulateDrop(HD.rigging(t), { v0: [0, 0, -60], alt: 335, wind, streamers }); return [t, wind, streamers, d.vz, d.vzLand, d.gMax, d.t, d.land[0], d.land[1], d.drift, d.throw]; }),
  outcome: [0, 0.4, 0.7].flatMap(slope => [0, 0.5, 2].flatMap(water => [true, false].flatMap(clear => [8, 12, 17].map(vz => [slope, water, clear, vz, HD.landingOutcome({ slope, water, clear, vz })])))),
} };
cases.push(pure);
console.error(`heavydrop: ${cases.reduce((n, c) => n + (c.steps || []).length, 0)} flight steps`);
report(writeGolden('air/heavydrop.json', { module: 'heavydrop', seed: 0, cases }));
