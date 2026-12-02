#!/usr/bin/env node
// Golden traces for the damage models that stand alone: game/js/jetdamage.js (createJetDamage, the Hornet) and
// game/js/units/air/rotary/ch46damage.js (createCH46Damage). Rust side: native/crates/ngc-air/src/jetdamage.rs,
// rotary/ch46damage.rs; test native/crates/ngc-air/tests/damage_golden.rs.
//
//   node tools/golden/air/damage.mjs
//
// Scripted sequences of calls (random and aimed hits, fires, bottles, frames of update, repairs; for the CH-46 the
// player layer's health table and systems, the sim's rpm / torque / mods, as the update reads and writes them), each
// recorded with the state before, the arguments, the dice drawn, the result and the state after. The SR-71's and the
// C-130's damage models are built on sim/damagecore.js (the war domain's) and are not here.
import { writeGolden, report, sampler, game, mulberry32 } from '../lib.mjs';

const { createJetDamage, JPARTS } = await game('jetdamage.js');
const { createCH46Damage, CH46_DMG_PARTS } = await game('units/air/rotary/ch46damage.js');
const cases = [];
const g = mulberry32(5); let dice = null; const native = Math.random;
Math.random = () => { const x = g(); if (dice) dice.push(x); return x; };

// ---- the Hornet
{
  const S = sampler(11), D = createJetDamage(), c = { name: 'jet', calls: [] }; cases.push(c);
  const snap = () => ({ hp: JPARTS.map(p => D.hp[p.id]), fire: [...D.fire], bottles: [...D.bottles] });
  const call = (m, args, f) => { const before = snap(); dice = []; const r = f(); const d = dice; dice = null; c.calls.push({ m, args, before, dice: d, out: r === undefined ? null : r, after: snap(), mods: D.mods(), cautions: D.cautions(), damaged: D.damaged() }); };
  for (let i = 0; i < 400; i++) {
    const r = S();
    if (r < 0.35) { const amt = S.range(0.05, 0.6); call('hit', [amt, null], () => D.hit(amt)); }
    else if (r < 0.5) { const p = S.pick(JPARTS).id, amt = S.range(0.05, 0.9); call('hit', [amt, p], () => D.hit(amt, p)); }
    else if (r < 0.58) { const k = S.int(0, 1); call('extinguish', [k], () => D.extinguish(k)); }
    else if (r < 0.95) { const dt = S.pick([1 / 60, 1 / 30, 0.5, 5]); call('update', [dt], () => D.update(dt)); }
    else if (r < 0.98) { const k = S.range(0, 0.6); call('repair', [k], () => D.repair(k)); }
    else call('reset', [], () => D.reset());
  }
}
// ---- the CH-46
{
  const S = sampler(12), P = { hp: Object.fromEntries(CH46_DMG_PARTS.map(p => [p.id, 1])), sys: { ecl: [1, 1], afcs: true, sas: true } };
  const r = mulberry32(99), rng = () => { const x = r(); if (dice) dice.push(x); return x; };
  const D = createCH46Damage(P, rng), sim = { rpm: 1, torque: 0.7, mods: undefined }, c = { name: 'ch46', calls: [] }; cases.push(c);
  const snap = () => ({ hp: CH46_DMG_PARTS.map(p => P.hp[p.id]), sys: { ecl: [...P.sys.ecl], afcs: P.sys.afcs, sas: P.sys.sas }, fire: [...D.fire], fireT: [...D.fireT], bottles: D.bottles, syncGone: D.syncGone,
    events: D.events.map(e => ({ ...e })), mods: sim.mods ? { ...sim.mods } : null, rpm: sim.rpm, torque: sim.torque });
  const call = (m, args, f) => { const before = snap(); dice = []; const o = f(); const d = dice; dice = null; c.calls.push({ m, args, before, dice: d, out: o === undefined ? null : o, after: snap(), boost: D.boost(), damaged: !!D.damaged() }); };
  for (let i = 0; i < 600; i++) {
    const x = S();
    if (i % 97 === 50) { sim.rpm = S.pick([0, 0.2, 1, 1.05]); sim.torque = S.pick([0, 0.4, 0.9, undefined]); }
    if (x < 0.25) { const p = S.pick(CH46_DMG_PARTS).id; P.hp[p] = Math.max(0, P.hp[p] - S.range(0.05, 0.7)); call('after', [p], () => D.after(p)); }
    else if (x < 0.3) { const k = S.int(0, 1); call('ignite', [k], () => D.ignite(k)); }
    else if (x < 0.36) call('extinguish', [], () => D.extinguish());
    else if (x < 0.95) { const dt = S.pick([1 / 60, 1 / 30, 0.5, 3, 20]); call('update', [dt], () => D.update(dt, sim)); }
    else if (x < 0.98) { call('repair', [], () => D.repair()); if (S() < 0.5) { for (const p of CH46_DMG_PARTS) P.hp[p.id] = 1; P.sys.ecl = [1, 1]; P.sys.afcs = true; P.sys.sas = true; } }
    else call('reset', [], () => D.reset());
  }
}
Math.random = native;
let n = 0; for (const c of cases) n += c.calls.length;
console.error(`damage: ${cases.length} cases, ${n} calls`);
report(writeGolden('air/damage.json', { module: 'jetdamage+ch46damage', seed: 5, cases }));
