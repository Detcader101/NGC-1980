#!/usr/bin/env node
// Golden traces for the tracked vehicles as wholes: game/js/units/armor/m60a3.js createM60A3 (turret and gun drives,
// stabiliser, sights, laser and computer, loader, main gun, coax, .50, crew, electrics, fire and Halon) and m113.js
// createM113 (ramp, vane, pumps, troops, the M2HB), with armordamage.js's per-frame update. Rust side:
// native/crates/ngc-ground/src/armor/m60a3.rs, m113.rs, armordamage.rs; test tests/armorvehicles_golden.rs.
//
//   node tools/golden/ground/armorvehicles.mjs
//
// Each record is ONE vehicle frame (T.step(dt, env, input)) from a recorded state: the track sim's (as trackfm.mjs
// records it) plus the vehicle's own and every component's health; after it, both again and the events; the dice
// (Math.random: the Halon) recorded per frame. The runs: the bench's turret checks (traverse, elevation limits,
// manual handwheels, the cold start-up, the stabiliser on the bump course), the loader and the gun on the range with
// the laser, the coax and the .50, a hit that starts a fire (automatic Halon, the extinguisher, bail-out), wheels and
// final drives shot away, a damaged stabiliser, holed fuel tanks; the M113 swimming prepared, its ramp, troops
// dismounting and mounting, its .50.
import { writeGolden, report } from '../lib.mjs';
import { M60, M113, envOf, inputs, negz } from './_support/armor.mjs';
import { recordDice } from './_support/wheeled.mjs';

const dice = recordDice(0xa7e1);
const DT = 1 / 60, KMH = 3.6;
const cases = [];
const comps = T => T.armor.COMPS.map(c => c.hp);
function vstate(T, veh) {
  const base = { time: T.time, driveK: T.driveK ?? null, dmgX: { oil: T.dmgX.oil, leak: T.dmgX.leak }, hp: comps(T), cookoff: T.armor.cookoff };
  if (veh === 'm113') return { ...base, mg: { ...T.mg, reload: T.mg.reload || 0 }, ramp: T.ramp, rampWant: T.rampWant, vane: T.vane, vaneWant: T.vaneWant, pumpSwitch: !!T.pumpSwitch, seats: [...T.seats],
    crew: { ...T.crew }, elec: { ...T.elec }, fire: { where: T.fire.where } };
  return { ...base, az: T.az, el: T.el, azRate: T.azRate, elRate: T.elRate, losAz: T.losAz, losEl: T.losEl, stab: T.stab, power: T.power, hydP: T.hydP, sight: T.sight, ttsMag: T.ttsMag,
    ttsPolarity: T.ttsPolarity, ttsCool: T.ttsCool, laser: { ...T.laser }, fc: { ...T.fc, tof: T.fc.tof ?? null }, gun: { ...T.gun, rack: T.gun.rack ?? null }, next: T.next,
    racks: JSON.parse(JSON.stringify(T.racks)), coax: { ...T.coax }, mg50: { ...T.mg50, reload: T.mg50.reload || 0 }, crew: { ...T.crew }, elec: { ...T.elec }, gyro: T.gyro,
    fire: { where: T.fire.where, t: T.fire.t, halon: T.fire.halon, halonDue: T.fire.halonDue ?? null }, bailed: T.bailed, cmdAz: T.cmdAz || 0, cmdEl: T.cmdEl || 0, stabMode: T.stabMode ?? '' };
}
function rec(T, name, veh, { every = 20, first = 2, cap = 30 } = {}) {
  const c = { name, input: { veh }, steps: [] }; cases.push(c);
  const step = T.step.bind(T); let f = 0;
  T.step = (dt, env, inp = {}) => {
    const before = { fm: inputs(T.fm), v: vstate(T, veh) }, k = JSON.parse(JSON.stringify(inp)); dice.take();
    const ret = step(dt, env, inp); const draws = dice.take();
    if ((f < first || f % every === 0 || draws.length || ret.some(e => e.type !== 'shot')) && c.steps.length < cap) {
      const r = { dt, env: JSON.parse(JSON.stringify(env.desc)), input: k, before, after: { fm: inputs(T.fm), v: vstate(T, veh) }, events: JSON.parse(JSON.stringify(ret)), draws };
      r.negz = negz({ before: r.before, input: r.input }); c.steps.push(r);
    }
    f++; return ret;
  };
  return T;
}
function run(T, env, secs, ctl) { for (let t = 0; t < secs; t += DT) { const c = typeof ctl === 'function' ? ctl(T, t) : ctl; T.step(DT, env, c); } }
const TG = envOf({ kind: 'testground' }), flat = s => envOf({ kind: 'flat', surface: s });
function speedHold(target) { let range = 'L'; return T => { const v = T.fm.out.fwd, e = target - v; if (range === 'L' && v * KMH > 11 && target * KMH > 13) range = 'H'; return { throttle: Math.max(0, Math.min(1, 0.35 + e * 0.8)), brake: e < -1.5 ? 0.4 : 0, range, steer: 0, park: false }; }; }

{ // turret: traverse, elevation to the stops, manual handwheels
  const T = rec(M60.createM60A3(), 'm60/turret', 'm60', { every: 40, cap: 40 }); T.reset(0, 40, 0, TG); run(T, TG, 1, { park: true });
  run(T, TG, 18, { trav: 1, park: true }); run(T, TG, 8, { elev: 1, park: true }); run(T, TG, 12, { elev: -1, trav: -0.4, park: true });
  const M = rec(M60.createM60A3(), 'm60/manual', 'm60', { every: 30, cap: 20 }); M.reset(0, 40, 0, TG); run(M, TG, 2, { park: true, power: false }); run(M, TG, 5, { trav: 1, elev: -0.5, park: true, power: false });
}
{ // the cold start-up: MASTER, START, turret POWER, the gyros
  const C = rec(M60.createM60A3(), 'm60/cold-start', 'm60', { every: 60, cap: 30 }); C.reset(0, 0, 0, flat('paved'), { cold: true });
  run(C, flat('paved'), 3, { starter: true, park: true }); run(C, flat('paved'), 6, (T) => ({ master: true, starter: !T.fm.eng.running, park: true }));
  run(C, flat('paved'), 25, { master: true, power: true, park: true, sight: 'tts', ttsMag: 3, ttsPolarity: 'bh' });
}
for (const stab of [true, false]) {   // the stabiliser on the bump course
  const T = rec(M60.createM60A3(), `m60/bumps-stab-${stab}`, 'm60', { every: 90, cap: 20 }); T.reset(150, 100, 0, TG); run(T, TG, 2, { park: true, stab });
  run(T, TG, 20, (T, t) => ({ ...speedHold(25 / KMH)(T), stab, trav: Math.sin(t) * 0.3, elev: Math.cos(t * 0.6) * 0.2 }));
}
{ // the range: lase, the computer, the loader, the main gun, a dump, ammunition changes, the coax, the .50
  const T = rec(M60.createM60A3(), 'm60/range', 'm60', { every: 30, cap: 60 }); T.reset(0, 40, 0, TG); run(T, TG, 2, { park: true });
  run(T, TG, 30, (T, t) => ({ park: true, lase: Math.floor(t * 60) % 300 === 10, fire: t > 8, trav: t < 3 ? 0.2 : 0, ammo: t > 15 ? 'M456' : t > 22 ? 'M393' : undefined, dump: Math.floor(t * 60) === 1200 }));
  run(T, TG, 4, { park: true, coax: true, fire50: true, cupTrav: 0.5, cupElev: 0.3 });
  run(T, TG, 12, { park: true, fire50: true, autoload: false });
}
{ // a fire: a hit through the engine / fuel, the automatic Halon, the extinguisher, bail-out
  const T = rec(M60.createM60A3(), 'm60/fire', 'm60', { every: 30, cap: 40 }); T.reset(0, 0, 0, flat('dirt')); run(T, flat('dirt'), 1, { park: true });
  T.fire.where = 'engine'; T.fire.t = 0; T.fire.halonDue = null; run(T, flat('dirt'), 5, { park: true }); run(T, flat('dirt'), 1, { park: true, extinguish: true });
  T.fire.where = 'fuelL'; T.fire.t = 0; T.fire.halonDue = 0.3; run(T, flat('dirt'), 30, { park: true });
  T.fire.where = 'ammo'; T.fire.halon = 0; T.fire.t = 0; run(T, flat('dirt'), 27, { park: true });
}
{ // damage completion: wheels shot away (thrown), a final drive, the stabiliser, holed tanks, a starving engine, the gun dug in
  const T = rec(M60.createM60A3(), 'm60/damage', 'm60', { every: 20, cap: 50 }); T.reset(0, 0, 0, flat('dirt')); run(T, flat('dirt'), 1, { park: true });
  const set = (id, hp) => { T.armor.COMPS.find(c => c.id === id).hp = hp; };
  set('rwL0', 0); set('rwL1', 0); set('rwR3', 0.4); set('finalR', 0.3); set('stab', 0.2); set('fuelL', 0.1); set('engine', 0.3); T.dmgX.oil = 0.35;
  run(T, flat('dirt'), 8, (T, t) => ({ throttle: 0.6, range: 'L', park: false, steer: 0.3 }));
  set('rwL2', 0); set('finalR', 0); set('gunner', 0); set('loader', 0); set('driver', 0); run(T, flat('dirt'), 4, { throttle: 1, park: false, trav: 1 });
  const D = rec(M60.createM60A3(), 'm60/gun-dug', 'm60', { every: 10, cap: 30 }), ramp = envOf({ kind: 'step', h: 2.5, z0: -9, surface: 'dirt' }); D.reset(0, 0, 0, ramp); run(D, ramp, 1, { park: true });
  run(D, ramp, 12, (T, t) => ({ ...speedHold(1.5)(T), elev: -1 }));
}
{ // the M113: swimming prepared, the ramp, troops out and in, the .50, a wounded driver
  const lake = envOf({ kind: 'lake', surface: 'sand', water: 0 });
  const V = rec(M113.createM113(), 'm113/swim', 'm113', { every: 120, cap: 30 }); V.reset(0, 0, 0, lake);
  run(V, lake, 10, { vane: true, pumps: true, park: true }); run(V, lake, 40, (T) => ({ throttle: T.fm.water.afloat ? 1 : 0.35, range: T.fm.water.afloat ? '1-2' : '1', park: false, vane: true, pumps: true }));
  const R = rec(M113.createM113(), 'm113/ramp-troops', 'm113', { every: 30, cap: 40 }); R.reset(0, 0, 0, flat('dirt'));
  run(R, flat('dirt'), 10, { ramp: true, park: true }); run(R, flat('dirt'), 0.5, { dismount: 'all', park: true }); run(R, flat('dirt'), 0.5, { mount: 'any', park: true }); run(R, flat('dirt'), 0.5, { mount: 3, park: true });
  run(R, flat('dirt'), 10, { ramp: false, park: true, fire50: true, mgTrav: 1, mgElev: 0.5 }); run(R, flat('dirt'), 12, { fire50: true, park: true });
  R.armor.COMPS.find(c => c.id === 'driver').hp = 0; R.armor.COMPS.find(c => c.id === 'rwR1').hp = 0; run(R, flat('dirt'), 3, { throttle: 1, range: '1-3', park: false });
}
let n = 0; for (const c of cases) n += c.steps.length;
console.error(`armorvehicles: ${cases.length} runs, ${n} records`);
report(writeGolden('ground/armorvehicles.json', { module: 'game/js/units/armor/m60a3.js + m113.js + armordamage.js', seed: 0xa7e1, cases }));
