#!/usr/bin/env node
// Golden traces for the fleet ledger: game/js/units/commander/fleet.js. Rust side: native/crates/ngc-war/src/fleet.rs.
//   node tools/golden/war/fleet.mjs
import { game, sampler, writeGolden, report } from '../lib.mjs';
const FL = await game('units/commander/fleet.js');
const SEED = 19800008, r = sampler(SEED), cases = [];
cases.push({ name: 'types', input: {}, output: { types: FL.FLEET_TYPES.map(t => ({ ...t, support: !!t.support })) } });
const IDS = [...FL.FLEET_TYPES.map(t => t.id), 'nope'];
for (let k = 0; k < 5; k++) {
  const F = FL.createFleet(), steps = [];
  for (let i = 0; i < 100; i++) {
    const p = r(), id = r.pick(IDS); let op;
    if (p < 0.3) op = { op: 'take', id, out: F.take(id) };
    else if (p < 0.45) { const n = r.int(1, 3); op = { op: 'give', id: id === 'nope' ? 'heli' : id, k: n }; F.give(op.id, n); }
    else if (p < 0.6) { op = { op: 'lose', id, why: 'SHOT DOWN' }; F.lose(id, 'SHOT DOWN'); }
    else if (p < 0.8) { const S = { mat: +r.range(0, 200).toFixed(2) }; op = { op: 'buy', id, mat: S.mat, out: F.buy(id, S), after: S.mat }; }
    else if (p < 0.97) { const alive = IDS.filter(() => r() < 0.3), cnt = Object.fromEntries(alive.map(a => [a, r.int(0, 3)])); op = { op: 'query', alive, cnt, spent: F.spent(x => alive.includes(x)), strip: F.strip(x => cnt[x] ?? false), total: F.total(), losses: F.losses() }; }
    else { op = { op: 'reset' }; F.reset(); }
    steps.push({ ...op, n: { ...F.n }, lost: { ...F.lost }, bought: { ...F.bought }, logLen: F.log.length, last: F.log[F.log.length - 1] || null });
  }
  cases.push({ name: `script.${k}`, input: {}, output: { steps } });
}
report(writeGolden('war/fleet.json', { module: 'units/commander/fleet', seed: SEED, cases }));
