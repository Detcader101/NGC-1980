#!/usr/bin/env node
// Golden traces for the UH-1H's aircraft systems (game/js/heli.js createHeliSystems: reset, quickStart, cut, toggle,
// controls, update; fuelBurnPct). Rust side: native/crates/ngc-air/src/helisys.rs, test
// native/crates/ngc-air/tests/helisys_golden.rs.
//
//   node tools/golden/air/helisys.mjs
//
// Flights of the real UH-1H flight model (hueyfm.js at 9.81, flat dry ground) with the real damage model (damage.js)
// and the real input layer (createHeliInput), each frame in main.js updateHeli's order: the switch actions of the
// frame, HI.read, SY.starterKey = Home || the HOTAS starter, SY.controls(dt, H, PgUp - PgDn) merged into ctl, H.step,
// SY.update(dt, H, H.landed), then the fuel (D.update's leak and fuelBurnPct). Flights: a cold start by the switches
// (battery, main fuel, the grip to idle, the starter held to 40 % N1, generator and inverter, the master caution
// reset, the grip open); the starter latch (released at 42 % N1, and by the battery off); the one-key quick start
// (crank, rollon, PgDn stopping the roll-on); a hot start from the pad, a governor failure to EMER flown on the grip
// and back to AUTO; the generator and the inverter off in a hover with the landing light; damage lighting the
// captions (engine, fuel tank, transmission, tail, hydraulics, the fire, low fuel); a shut-down on the pad; an engine
// cut in the air with the low-rotor horn and its switch; odd frame times.
//
// A record is one frame: the systems' state before the frame's actions, the actions with what they answered, the
// state before controls(), the flight model's fields controls() reads, the damage model, keyGrip, controls()'s
// answer, the state before update(), the fields update() reads after the step, landed, G, the state after, and
// fuelBurnPct(H). The test runs each call from the recorded state before it.
import { writeGolden, report, useThree, game, seedRandom } from '../lib.mjs';

useThree();
seedRandom(1980);
const R0 = Math.random; let tap = null;
Math.random = () => { const v = R0(); if (tap) tap.push(v); return v; };   // the dice each action draws (D.hit with no part)
const { createHeliSystems, createHeliInput, fuelBurnPct, HELI } = await game('heli.js');
const { createHueySim } = await game('hueyfm.js');
const { createDamage, PARTS } = await game('damage.js');

const cases = [];
const env0 = { groundY: () => 0, water: () => false };

const snapS = S => ({
  bat: S.bat, gen: S.gen, inv: S.inv, gov: S.gov, trim: S.trim, lowRpmAudio: S.lowRpmAudio, starterKey: S.starterKey, starterLatch: S.starterLatch,
  grip: S.grip, beep: S.beep, auto: S.auto, quick: S.quick, volts: S.volts, amps: S.amps, ac: S.ac, cautions: [...S.cautions], mcSeen: [...S.mcSeen],
  masterCaution: S.masterCaution, rpmWarn: S.rpmWarn, horn: S.horn, engOilP: S.engOilP, engOilT: S.engOilT, xmsnOilP: S.xmsnOilP, xmsnOilT: S.xmsnOilT,
  n2Prev: S.n2Prev, fuelSw: S.fuelSw, hyd: S.hyd,
});
const snapD = D => ({ hp: PARTS.map(p => D.hp[p.id]), fire: D.fire, fireT: D.fireT, bottles: D.bottles, engineSwitch: D.engineSwitch, hydBoost: D.hydBoost });
const snapH = H => ({ n1: H.n1, n2: H.n2, omega: H.omega, run: H.run, gasP: H.gasP, torque: H.torque, starter: H.starter, coll: H.c.coll, fuelFlow: H.fuelFlow });

/** A flight. start: 'cold' | 'hot-pad' | 'air'. script(t, H, at) -> { keys, grip: -1|0|1, home, coll, act: [[name, arg]] } */
function flight(name, { dt = 1 / 60, secs, start, every = 6, script }) {
  const H = createHueySim(9.81), D = createDamage(), G = { fuel: 100, light: false };
  const SY = createHeliSystems({ D, G, say: () => { throw new Error('the systems never speak'); } });
  let keys = new Set();
  const HI = createHeliInput({ keyDown: (...c) => c.some(k => keys.has(k)), CTL: { state: null }, hwOn: () => false, say: () => {} });
  // main.js resetZarch
  const fromPad = start !== 'air', cold = start === 'cold';
  H.reset({ x: 0, y: -HELI.SKID_Y, z: 0 }, 0.3, fromPad, cold ? -1 : fromPad ? 0 : 1);
  if (!fromPad) H.pos.y = 300;
  HI.setCollective(fromPad ? 0 : 0.55); SY.reset(cold);
  if (!fromPad) { SY.grip = 1; SY.auto = null; }
  const c = { name, input: { dt, start }, calls: [] }; cases.push(c);
  let f = 0;
  for (let t = 0; t < secs; t += dt, f++) {
    const at = a => t >= a - 1e-9 && t - dt < a - 1e-9;
    const s = script(t, H, at) || {};
    keys = new Set(s.keys || []);
    const pre = snapS(SY), preD = snapD(D), preG = { ...G }, preH = snapH(H);
    const acts = [];
    for (const [m, a] of s.act || []) {
      tap = [];
      let ret;
      if (m === 'toggle') ret = SY.toggle(a);
      else if (m === 'reset') ret = SY.reset(a);
      else if (m === 'quickStart') ret = SY.quickStart();
      else if (m === 'cut') ret = SY.cut();
      else if (m === 'fuelSw') D.engineSwitch = a;   // the cockpit's MAIN FUEL as damage.js holds it
      else if (m === 'hydBoost') D.hydBoost = a;
      else if (m === 'hit') ret = D.hit(a[0], a[1]);
      else if (m === 'fire') D.fire = a;
      else if (m === 'repair') D.repair(a);
      else if (m === 'fuel') G.fuel = a;
      else if (m === 'light') G.light = a;
      else if (m === 'beep') SY.beep = a;   // (nothing in the game writes it: the flight model's beep input)
      else throw new Error(m);
      acts.push([m, a ?? null, ret === undefined ? null : ret, tap]); tap = null;
    }
    if (s.coll !== undefined) HI.setCollective(s.coll);
    const M = D.mods();
    const ctl = HI.read(dt, H, { trim: SY.trim, mods: M });
    SY.starterKey = !!s.home || !!ctl.starter;
    const s0 = snapS(SY), d0 = snapD(D), h0 = snapH(H), keyGrip = s.grip || 0;
    const eng = SY.controls(dt, H, keyGrip);
    Object.assign(ctl, eng);
    const s1 = snapS(SY);
    H.step(dt, ctl, { ...env0, fuel: G.fuel, mods: M });
    const h1 = snapH(H), landed = H.landed, g1 = { ...G }, d1 = snapD(D);
    SY.update(dt, H, H.landed);
    const s2 = snapS(SY);
    const burn = fuelBurnPct(H);
    if (f % every === 0 || acts.length || s.rec) {
      c.calls.push({ t: +t.toFixed(4), pre, preD, preG, preH, acts, s0, d0, h0, keyGrip, eng: { ...eng }, s1, h1, landed, g1, d1, s2, burn });
    }
    G.fuel = Math.max(0, G.fuel - D.update(dt));
    G.fuel = Math.max(0, G.fuel - burn * dt);
    if (H.dead) break;
  }
}
const on = (t, a, b) => t >= a && t < b;


// cold and dark on the pad, started by the switches as the hint says (BAT, MAIN FUEL, THROTTLE TO IDLE, HOLD STARTER
// TO 40% N1), then the generator, inverter, master caution, the grip open, a lift-off, the low rpm audio switch
flight('cold-start-by-hand', { secs: 75, start: 'cold', script: (t, H, at) => {
  const act = [];
  if (at(1)) act.push(['toggle', 'bat']);
  if (at(2)) act.push(['fuelSw', true]);
  if (at(2.5)) act.push(['toggle', 'mc']);
  if (at(30)) act.push(['toggle', 'gen']);
  if (at(31)) act.push(['toggle', 'inv']);
  if (at(32)) act.push(['toggle', 'mc']);
  if (at(60)) act.push(['toggle', 'lowrpm']);
  if (at(61)) act.push(['toggle', 'trim']);
  if (at(62)) act.push(['toggle', 'nonsense']);
  return { act, grip: on(t, 3, 3.4) ? 1 : on(t, 33, 36) ? 1 : 0, home: t > 4 && t < 30 && H.n1 < 0.41, coll: on(t, 50, 70) ? Math.min(0.62, (t - 50) * 0.1) : undefined, rec: on(t, 4, 4.1) };
} });
// the starter latch: let go at 42 % N1; a second start with the battery switched off under the latch
flight('starter-latch', { secs: 40, start: 'cold', dt: 1 / 30, script: (t, H, at) => {
  const act = [];
  if (at(0.5)) act.push(['toggle', 'bat']);
  if (at(1)) act.push(['fuelSw', true]);
  if (at(2)) act.push(['toggle', 'starter']);
  if (at(3)) act.push(['toggle', 'starter'], ['toggle', 'starter']);
  if (at(20)) act.push(['fuelSw', false], ['cut']);
  if (at(30)) act.push(['fuelSw', true], ['toggle', 'starter']);
  if (at(31)) act.push(['toggle', 'bat']);
  return { act, grip: on(t, 1.5, 1.9) ? 1 : 0 };
} });
// the one-key quick start (toggleEngine with the engine stopped): crank, rollon, PgDn stopping the roll-on, PgUp open
flight('quick-start', { secs: 40, start: 'cold', script: (t, H, at) => {
  const act = [];
  if (at(1)) act.push(['quickStart']);
  if (at(25)) act.push(['toggle', 'mc']);
  return { act, grip: on(t, 13.5, 14) ? -1 : on(t, 20, 23) ? 1 : 0, rec: on(t, 13.5, 13.6) };
} });
// hot on the pad (flight idle, the throttle rolling on), lift off, the governor to EMER: the rpm on the grip, back to AUTO
flight('governor-emer', { secs: 60, start: 'hot-pad', script: (t, H, at) => {
  const act = [];
  if (at(20)) act.push(['toggle', 'gov']);
  if (at(22)) act.push(['toggle', 'mc']);
  if (at(25)) act.push(['beep', 0.5]);
  if (at(30)) act.push(['beep', 0]);
  if (at(45)) act.push(['toggle', 'gov']);
  const grip = on(t, 20, 45) ? (H.rpm < 0.97 ? 1 : H.rpm > 1.02 ? -1 : 0) : 0;
  return { act, grip, coll: on(t, 12, 55) ? Math.min(0.6, (t - 12) * 0.12) : on(t, 55, 60) ? 0.3 : undefined };
} });
// in the air: the generator off (the battery carries the bus, DC GENERATOR, the master caution), the landing light,
// the inverter off, the battery off, all back on
flight('generator-off', { secs: 40, start: 'air', script: (t, H, at) => {
  const act = [];
  if (at(2)) act.push(['light', true]);
  if (at(5)) act.push(['toggle', 'gen']);
  if (at(8)) act.push(['toggle', 'mc']);
  if (at(12)) act.push(['toggle', 'inv']);
  if (at(16)) act.push(['toggle', 'bat']);
  if (at(22)) act.push(['toggle', 'bat'], ['toggle', 'gen']);
  if (at(26)) act.push(['toggle', 'inv'], ['light', false]);
  if (at(28)) act.push(['toggle', 'mc']);
  return { act, coll: 0.55, keys: on(t, 30, 34) ? ['KeyW'] : [] };
} });
// damage lighting the captions: the engine (chip, fuel pump, the oil pressure), the fuel tank (the leak), the
// transmission (oil hot, chip detector), the tail, the hydraulics and the boost switch, the fire, low fuel, a repair
flight('damage', { secs: 50, start: 'air', every: 5, script: (t, H, at) => {
  const act = [];
  if (at(2)) act.push(['hit', [0.3, 'engine']]);
  if (at(4)) act.push(['hit', [0.3, 'fuel']]);
  if (at(6)) act.push(['hit', [0.4, 'xmsn']]);
  if (at(8)) act.push(['hit', [0.4, 'tail']]);
  if (at(10)) act.push(['hydBoost', false]);
  if (at(12)) act.push(['hydBoost', true], ['hit', [0.9, 'hyd']]);
  if (at(14)) act.push(['hit', [0.35, 'engine']], ['fire', true]);
  if (at(16)) act.push(['hit', [0.95, 'avionics']], ['toggle', 'mc']);
  if (at(18)) act.push(['fuel', 19.5]);
  if (at(20)) act.push(['hit', [0.3, null]], ['hit', [0.2, null]]);
  if (at(30)) act.push(['repair', 0.5]);
  if (at(32)) act.push(['toggle', 'mc']);
  if (at(34)) act.push(['hit', [0.6, 'xmsn']], ['hit', [0.6, 'xmsn']]);
  return { act, coll: 0.55 };
} });
// a shut-down on the pad: idle, the main fuel off and the throttle cut, the rotor running down, the battery off
flight('shutdown', { secs: 60, start: 'hot-pad', dt: 1 / 30, script: (t, H, at) => {
  const act = [];
  if (at(15)) act.push(['fuelSw', false], ['cut']);
  if (at(17)) act.push(['toggle', 'mc']);
  if (at(40)) act.push(['toggle', 'gen'], ['toggle', 'inv']);
  if (at(50)) act.push(['toggle', 'bat']);
  return { act, grip: on(t, 15, 20) ? -1 : 0 };
} });
// an engine cut in the air: the rotor decays under the collective, the RPM light and the horn, the low rpm audio off
flight('engine-cut-horn', { secs: 16, start: 'air', every: 3, script: (t, H, at) => {
  const act = [];
  if (at(1)) act.push(['fuelSw', false], ['cut']);
  if (at(6)) act.push(['toggle', 'lowrpm']);
  if (at(7)) act.push(['toggle', 'lowrpm']);
  return { act, coll: on(t, 1, 9) ? 0.6 : 0.1 };
} });
// odd frame times through a quick start
for (const dt of [1 / 144, 0.1]) flight(`quick-dt-${dt.toFixed(4)}`, { dt, secs: 20, start: 'cold', every: dt > 0.05 ? 1 : 12, script: (t, H, at) => ({ act: at(0.5) ? [['quickStart']] : [], grip: on(t, 15, 16) ? 1 : 0 }) });

let n = 0; for (const c of cases) n += c.calls.length;
console.error(`helisys: ${cases.length} flights, ${n} recorded frames`);
report(writeGolden('air/helisys.json', { module: 'helisys', seed: 1980, cases }));
