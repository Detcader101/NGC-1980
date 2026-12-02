#!/usr/bin/env node
// navaldmgbench.mjs - the game-level ship / boat damage (game/js/units/naval/navaldamage.js): hits by place into
// propulsion, steering, flooding compartments and fires; speed, helm, list / trim / settle, sinking, damage control.
//   node tools/navaldmgbench.mjs
import { createShipDamage, SHIP_SPECS } from '../game/js/units/naval/navaldamage.js';
import { seeded } from '../game/js/sim/damagecore.js';
let pass = 0, fail = 0;
const check = (name, ok, got = '', want = '') => { ok ? pass++ : fail++; console.log(`${ok ? 'PASS' : 'FAIL'}  ${name}`.padEnd(78) + ` ${got}${want ? '   (want ' + want + ')' : ''}`); };
const run = (N, secs) => { const ev = []; for (let t = 0; t < secs; t += 0.1) ev.push(...N.update(0.1)); return ev; };
const L = SHIP_SPECS.lcm8;
{
  const N = createShipDamage(L, seeded(1)); run(N, 5);
  check('LCM-8 clean: full speed and helm, level', N.state.speedK === 1 && N.state.steerK === 1 && N.state.list === 0 && !N.state.sunk);
  const a = createShipDamage(L, seeded(2)); a.hit(0.6, [-1.2, 1.0, 8.5]); a.hit(0.6, [-1.2, 1.0, 8.5]); run(a, 1);
  check('LCM-8: the port engine room hit out - one shaft, ~60 % speed', a.state.plants[0] <= 0.05 && a.state.speedK > 0.5 && a.state.speedK < 0.75, `speed x${a.state.speedK.toFixed(2)}`);
  const b = createShipDamage(L, seeded(3)); for (let i = 0; i < 3; i++) b.hit(0.5, [0, 1.5, 10.8]); const evb = run(b, 1);
  check('LCM-8: steering gear wrecked - rudder jammed, steering on the engines', b.state.steering === 0 && b.state.jam !== 0 && b.state.steerK === 0.25, `steer x${b.state.steerK}, jam ${b.state.jam}`); void evb;
  const c = createShipDamage(L, seeded(4)); c.hit(0.5, [2.5, -0.5, 0]); run(c, 30);
  check('LCM-8: holed amidships below the waterline to starboard - takes water, lists to starboard, settles', c.state.comp[1].water > 0.1 && c.state.list > 0.02 && c.state.settle > 0.05, `water ${c.state.comp[1].water.toFixed(2)}, list ${(c.state.list * 57.3).toFixed(1)} deg, settle ${c.state.settle.toFixed(2)} m`);
  const d = createShipDamage(L, seeded(5)); for (const z of [-8, 0, 8]) for (let i = 0; i < 2; i++) d.hit(0.6, [1, -0.6, z]); const evd = run(d, 120);
  check('LCM-8: holed fore, amidships and aft - floods past her reserve and sinks', d.state.sunk && evd.some(e => e.e === 'sinking'), `sunk ${d.state.sunk}`);
  const e = createShipDamage(L, seeded(6)); e.hit(0.15, [0.5, -0.4, 0]); run(e, 200);
  check('LCM-8: a small hole - the pumps hold it', !e.state.sunk && e.state.comp[1].water < 0.3, `water ${e.state.comp[1].water.toFixed(2)}`);
  const f = createShipDamage(L, seeded(7)); let fires = 0; for (let i = 0; i < 30 && !f.state.fires.length; i++) { f.hit(0.3, [0, 1.5, 0]); fires++; }
  check('LCM-8: hits start a fire', f.state.fires.length > 0, `after ${fires} hits`);
  const evf = run(f, 120); check('fire: damage control gets it out (within 2 min)', f.state.fires.length === 0 && evf.some(e => e.e === 'fireOut'));
  f.repair(); check('repair: everything back', !f.damaged());
}
{
  const C = SHIP_SPECS.carrier, N = createShipDamage(C, seeded(9)); N.hit(0.6, [-6, 2, 30]); run(N, 1);
  check('carrier: one of four engine rooms out - still most of her speed', N.state.speedK > 0.6 && N.state.speedK < 1, `speed x${N.state.speedK.toFixed(2)}`);
  for (let i = 0; i < 6; i++) N.hit(0.6, [-10, -1, -100]); run(N, 60);
  check('carrier: holed forward to port - trims by the bow, lists to port', N.state.trim < 0 && N.state.list < 0, `trim ${(N.state.trim * 57.3).toFixed(1)} deg, list ${(N.state.list * 57.3).toFixed(1)} deg`);
}
console.log(`\n${pass} pass, ${fail} fail`);
process.exit(fail ? 1 : 0);
