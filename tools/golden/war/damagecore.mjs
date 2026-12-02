#!/usr/bin/env node
// Golden traces for the component damage core: game/js/sim/damagecore.js (createComponents, seeded). Rust side:
// native/crates/ngc-war/src/damagecore.rs.
//
//   node tools/golden/war/damagecore.mjs
//
// war/damagecore.json: the game's own tables (SR-71, C-130; plain data) and synthetic ones (no zones, capsules
// without b or r, zero weights), each driven through a random script of hit (by id, by a model-frame point, by weight,
// an unknown id) / burst / zoneOf / pick / repair / reset / damaged / worst with the generator's cursor and every
// part's health recorded after each operation. The dice: damagecore's own `seeded` (mulberry32).
import { game, sampler, writeGolden, report, useThree } from '../lib.mjs';
useThree();

const DC = await game('sim/damagecore.js');
const { SR71_PARTS } = await game('units/air/sr71damage.js');
const { C130_PARTS } = await game('units/air/c130damage.js');
const SEED = 19800003;
const r = sampler(SEED);
const plainTable = T => T.map(p => ({ id: p.id, w: p.w, zones: (p.zones || []).map(z => ({ a: z.a, b: z.b ?? null, r: z.r ?? null })) }));

const tables = { sr71: SR71_PARTS, c130: C130_PARTS };
{ // synthetic: capsules with and without b / r, a part with no zones, a zero weight
  const T = [];
  for (let k = 0; k < 7; k++) {
    const zones = [];
    if (k !== 3) for (let j = 0; j < 1 + (k % 3); j++) { const a = [r.range(-6, 6), r.range(-2, 3), r.range(-9, 9)]; const z = { a }; if (r() < 0.7) z.b = [a[0] + r.range(-3, 3), a[1] + r.range(-1, 1), a[2] + r.range(-4, 4)]; if (r() < 0.7) z.r = r.range(0.2, 1.5); zones.push(z); }
    T.push({ id: `p${k}`, name: `PART ${k}`, w: k === 5 ? 0 : +r.range(0.2, 3).toFixed(3), zones });
  }
  tables.synthetic = T;
  tables.nozones = [{ id: 'a', w: 1 }, { id: 'b', w: 2.5 }, { id: 'c', w: 0.5 }];
}

const cases = [];
for (const [name, T] of Object.entries(tables)) {
  for (let s = 0; s < 3; s++) {
    const seed = 1000 + s * 77 + name.length;
    let cursor = 0; const g = DC.seeded(seed), rng = () => { cursor++; return g(); };
    const C = DC.createComponents(T, rng), steps = [];
    for (let i = 0; i < 150; i++) {
      const p = r(); let op;
      if (p < 0.25) { const id = r.pick(T).id, amount = r.range(0, 0.6); op = { op: 'hit.id', amount, part: id, out: C.hit(amount, id) }; }
      else if (p < 0.40) { const pt = [r.range(-8, 8), r.range(-3, 4), r.range(-12, 12)], amount = r.range(0, 0.6); op = { op: 'hit.point', amount, part: pt, out: C.hit(amount, pt) }; }
      else if (p < 0.50) { const amount = r.range(0, 0.6); op = { op: 'hit.weight', amount, out: C.hit(amount) }; }
      else if (p < 0.53) { const amount = r.range(0, 0.6); op = { op: 'hit.unknown', amount, part: 'nope', out: C.hit(amount, 'nope') }; }
      else if (p < 0.68) { let d = [r.range(-1, 1), r.range(-1, 1), r.range(-1, 1)]; const l = Math.hypot(...d) || 1; d = d.map(v => v / l); const power = r.range(0.1, 1.5), n = r.int(1, 7); op = { op: 'burst', dir: d, power, n, out: C.burst(d, power, n) }; }
      else if (p < 0.76) { const pt = [r.range(-8, 8), r.range(-3, 4), r.range(-12, 12)]; op = { op: 'zoneOf', part: pt, out: C.zoneOf(pt) }; }
      else if (p < 0.80) { op = { op: 'pick', out: C.pick() }; }
      else if (p < 0.88) { const k = r.range(-0.2, 0.5), floor = r() < 0.5 ? 0 : r.range(0, 0.8); op = { op: 'repair', k, floor, out: (C.repair(k, floor), null) }; }
      else if (p < 0.91) { op = { op: 'reset', out: (C.reset(), null) }; }
      else { op = { op: 'query', out: [C.damaged(), C.worst()] }; }
      steps.push({ ...op, hp: T.map(q => C.hp[q.id]), last: C.last, cursor });
    }
    cases.push({ name: `${name}.${s}`, input: { table: plainTable(T), seed }, output: { W: T.reduce((a, q) => a + q.w, 0), steps } });
  }
}
{ // seeded() itself (the benches' generator) against mulberry32
  const g = DC.seeded(), h = DC.seeded(424242);
  cases.push({ name: 'seeded', input: {}, output: { def: Array.from({ length: 50 }, () => g()), s424242: Array.from({ length: 50 }, () => h()) } });
}
report(writeGolden('war/damagecore.json', { module: 'sim/damagecore', seed: SEED, cases }));
