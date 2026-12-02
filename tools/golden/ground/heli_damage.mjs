#!/usr/bin/env node
// Golden for game/js/damage.js (the helicopter's component damage): scripts of random calls (hits on named and random
// parts, fires, updates, the extinguisher, switches, repairs) with the dice recorded per call; the state, the returns,
// mods(), cautions(), damaged() and critical() after each. Rust side: native/crates/ngc-ground/src/root/damage.rs,
// test tests/heli_damage_golden.rs.   node tools/golden/ground/heli_damage.mjs
import { game, writeGolden, report, sampler } from '../lib.mjs';
import { recordDice } from './_support/wheeled.mjs';

const DM = await game('damage.js');
const dice = recordDice(0xd4a1), R = sampler(0xd4a1);
const ids = DM.PARTS.map(p => p.id), cases = [];
for (let run = 0; run < 6; run++) {
  const D = DM.createDamage(), steps = [];
  for (let i = 0; i < 120; i++) {
    const k = R(); let call, args, ret;
    dice.take();
    if (k < 0.45) { args = { amount: R.range(0, 0.6), part: R() < 0.4 ? R.pick(ids) : null }; call = 'hit'; ret = D.hit(args.amount, args.part ?? undefined); }
    else if (k < 0.7) { args = { dt: R.pick([1 / 60, 0.5, 5, 20]) }; call = 'update'; ret = D.update(args.dt); }
    else if (k < 0.78) { call = 'extinguish'; args = {}; ret = D.extinguish(); }
    else if (k < 0.84) { call = 'switch'; args = { e: R() < 0.7, h: R() < 0.7 }; D.engineSwitch = args.e; D.hydBoost = args.h; ret = null; }
    else if (k < 0.9) { call = 'repair'; args = { k: R.pick([0, 0.1, 0.5, 1]) }; D.repair(args.k); ret = null; }
    else if (k < 0.94) { call = 'fieldRepair'; args = {}; D.fieldRepair(); ret = null; }
    else { call = 'reset'; args = {}; D.reset(); ret = null; }
    const draws = dice.take(), fuel = R.range(0, 40), rpm = R.range(0.8, 1.05), landed = R() < 0.3;
    steps.push({ call, args, draws, ret, hp: ids.map(id => D.hp[id]), fire: D.fire, fireT: D.fireT, bottles: D.bottles, mods: D.mods(), damaged: D.damaged(), critical: D.critical(),
      q: { fuel, rpm, landed }, cautions: D.cautions(fuel, rpm, landed) });
  }
  cases.push({ name: `script${run}`, input: {}, steps });
}
report(writeGolden('ground/heli_damage.json', { module: 'game/js/damage.js', seed: 0xd4a1, cases }));
