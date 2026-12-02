#!/usr/bin/env node
// Golden traces for the ships' component damage: game/js/units/naval/navaldamage.js (SHIP_SPECS, createShipDamage:
// hit by place or at random, update: flooding, list / trim / settle, sinking, fires and damage control, speed and helm;
// damaged, repair). Rust side: native/crates/ngc-naval/src/navaldamage.rs, test tests/navaldamage.rs.
//
//   node tools/golden/naval/navaldamage.mjs
//
// naval/navaldamage.json: the specs; per spec 6 random scripts of 220 operations (hits at random places, aimed at
// the plants / the steering gear / below the waterline, at no place; updates of 0.01-2 s; repairs; queries) with the
// generator's cursor and the whole state after each (the dice: damagecore's seeded mulberry32, counted).
import { writeGolden, report, game, sampler } from '../lib.mjs';
const { createShipDamage, SHIP_SPECS } = await game('units/naval/navaldamage.js');
const { seeded } = await game('sim/damagecore.js');

const r = sampler(19800102);
const dump = N => { const s = N.state; return { plants: s.plants.slice(), steering: s.steering, jamDir: s.jamDir, comp: s.comp.map(c => ({ ...c })), fires: s.fires.map(f => ({ ...f })), sunk: s.sunk, speedK: s.speedK, steerK: s.steerK, jam: s.jam, list: s.list, trim: s.trim, settle: s.settle, events: s.events.map(e => ({ ...e })) }; };
const cases = [{ name: 'specs', input: {}, output: SHIP_SPECS }];
for (const [name, S] of Object.entries(SHIP_SPECS)) {
  for (let k = 0; k < 6; k++) {
    let cursor = 0; const g = seeded(7000 + k * 13 + name.length), rng = () => { cursor++; return g(); };
    const N = createShipDamage(S, rng), steps = [];
    const heavy = k >= 3;   // the later scripts hit hard enough to sink her
    for (let i = 0; i < 220; i++) {
      const p = r(); let op;
      const amount = heavy ? r.range(0.05, 0.9) : r.range(0, 0.4);
      if (p < 0.12) op = { op: 'hit', amount, at: null, out: N.hit(amount) };
      else if (p < 0.22) { const [x, z] = r.pick(S.plants), at = [x + r.range(-2, 2), r.range(-1, 3), z + r.range(-2, 2)]; op = { op: 'hit', amount, at, out: N.hit(amount, at) }; }
      else if (p < 0.28) { const at = [r.range(-2, 2), r.range(-1, 3), S.steerZ + r.range(-3, 3)]; op = { op: 'hit', amount, at, out: N.hit(amount, at) }; }
      else if (p < 0.40) { const at = [r() < 0.1 ? 0 : r.range(-S.B / 2, S.B / 2), r.range(-2, 2), r.range(-S.L / 2, S.L / 2)]; op = { op: 'hit', amount, at, out: N.hit(amount, at) }; }
      else if (p < 0.42) { const at = [r.range(-S.B, S.B), r.range(-2, 2), r() < 0.5 ? r.range(-S.L, -S.L / 2) : r.range(S.L / 2, S.L)]; op = { op: 'hit', amount, at, out: N.hit(amount, at) }; }
      else if (p < 0.92) { const dt = r() < 0.1 ? r.range(1, 6) : r.range(0.01, 0.5); op = { op: 'update', dt, out: N.update(dt).map(e => ({ ...e })) }; }
      else if (p < 0.94) { N.repair(); op = { op: 'repair', out: null }; }
      else op = { op: 'damaged', out: N.damaged() };
      op.cursor = cursor; op.state = dump(N); steps.push(op);
    }
    cases.push({ name: `${name}-${k}`, input: { spec: name, seed: 7000 + k * 13 + name.length }, steps });
  }
}
report(writeGolden('naval/navaldamage.json', { module: 'units/naval/navaldamage.js', seed: 19800102, cases }));
