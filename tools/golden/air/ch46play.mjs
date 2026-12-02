#!/usr/bin/env node
// Golden traces for the PLAYER's CH-46E: game/js/units/air/rotary/ch46play.js createCH46Play (the keyboard and HOTAS
// input, the AFCS, the systems and the start sequencer, the caution panel, fuel, the ramp, the rotor strike, the
// game-level damage on ch46damage.js). Rust side: native/crates/ngc-air/src/rotary/ch46play.rs, test
// native/crates/ngc-air/tests/ch46play_golden.rs.
//
//   node tools/golden/air/ch46play.mjs
//
// The real layer on the real ch46fm.js under Node (pure JS: no document), flown as tools/ch46playbench.mjs and
// tools/ch46dmgbench.mjs fly it (their worlds, keys, HOTAS hands) plus the corners they do not reach. Every call of the
// layer's API from outside (read, step, toggle, hurt, repair, reset, quickStart, shutdown, setCollective, sync, panel,
// damaged, dmg.extinguish) is wrapped; a call is kept when it is sampled (every 20th frame), draws a die, raises an
// event or changes `alive`; it holds the layer's whole state before and after (the sim with rb.js's closure through
// _support/rotary.mjs), its inputs (the keys held, the HOTAS state, the world's description), the dice it drew and
// what it returned. The moving, pitching deck is described by numbers (its heave and the sines of its pitch and roll
// this frame), so the Rust side rebuilds the very ground the JS stepped over.
import { writeGolden, report, game } from '../lib.mjs';
import { rotorSnap, bodySnap } from './_support/rotary.mjs';   // (registers the rb.js instrumentation first)
import { trackedRng } from './_support/airframe.mjs';
import { instrument } from './_support/instrument.mjs';
// a read of the rotor-strike check (no effect on it): the lowest tip's clearance over the 0.05 m margin, for the probes
instrument({ 'units/air/rotary/ch46play.js': [['if (_p[1] < env.groundY(_p[0], _p[2]) + 0.05) {', 'globalThis.__tip?.(_p[1] - env.groundY(_p[0], _p[2]) - 0.05); if (_p[1] < env.groundY(_p[0], _p[2]) + 0.05) {']] });

const { createCH46Play } = await game('units/air/rotary/ch46play.js');
const { CH46_DMG_PARTS } = await game('units/air/rotary/ch46damage.js');
const DT = 1 / 60;
const clamp = (v, a, b) => Math.min(b, Math.max(a, v));

// ------------------------------------------------------------------------------------------------ dice
const rng = trackedRng(0xc46);
const draws = [];
Math.random = () => { const r = rng(); draws.push(r); return r; };

// ------------------------------------------------------------------------------------------------ snapshots
const opt = v => (v === undefined ? null : v);
const js = o => JSON.parse(JSON.stringify(o, (k, v) => (v === undefined ? null : v)));
function simSnap(S) {
  const s = { payload: S.payload, fuelKg: S.fuelKg, omega: S.omega, eng: S.eng.map(e => ({ ...e })), c: { ...S.c }, sas: S.sas, lct: S.lct, ias: S.ias, vz: S.vz, agl: S.agl, landed: S.landed,
    torque: S.torque, power: S.power, dead: S.dead || '', rho: S.rho, vib: S.vib, rf: rotorSnap(S.rf), ra: rotorSnap(S.ra), body: bodySnap(S.body), events: [...S.events] };
  for (const k of ['govI', 'live', 'pAvail']) if (S[k] !== undefined) s[k] = S[k];
  if (S.mods) s.mods = { ...S.mods };
  return s;
}
/** negative zeros by path (JSON drops the sign; atan2 and the AFCS's sign tests read it) */
function negz(P) {
  const out = [], b = P.S.body;
  for (const [k, a] of [['pos', b.pos], ['vel', b.vel], ['q', b.q], ['w', b.w]]) a.forEach((v, i) => { if (Object.is(v, -0)) out.push(`${k}.${i}`); });
  for (const [k, o] of [['c', P.S.c], ['I', P.I], ['kb', P.kb], ['raw', P.raw]]) for (const f of Object.keys(o)) if (Object.is(o[f], -0)) out.push(`${k}.${f}`);
  return out;
}
function pstate(P) {
  const s = P.sys, D = P.dmg;
  return {
    fuel: P.fuel, ramp: P.ramp, rampCmd: P.rampCmd, marines: P.marines, light: P.light, alive: P.alive, dead: P.dead, events: [...P.events], stickUsed: P.stickUsed,
    sys: { bat: s.bat, apu: s.apu, apuT: s.apuT, gen: [...s.gen], ecl: [...s.ecl], start: [...s.start], rbrake: s.rbrake, pbrake: s.pbrake, sas: s.sas, afcs: s.afcs, volts: s.volts, utilPsi: s.utilPsi,
      cautions: [...s.cautions], mcSeen: [...s.mcSeen], master: s.master, auto: s.auto, autoT: s.autoT, g1: opt(s.g1), g2: opt(s.g2), rpmWarn: opt(s.rpmWarn) },
    hp: CH46_DMG_PARTS.map(p => P.hp[p.id]), ctl: js(P.ctl), raw: { ...P.raw }, source: P.source, trimX: P.trimX, trimY: P.trimY, I: { ...P.I }, kb: { ...P.kb },
    coll: P.coll, collSrc: P.collSrc, lastHw: opt(P.lastHw), strike: P.strike, maxSink: P.maxSink, deckRel: P.deckRel, afcsPref: opt(P.afcsPref), marineHits: opt(P.marineHits),
    press: P.press === undefined ? 'undefined' : js(P.press),
    dmg: { fire: [...D.fire], fireT: [...D.fireT], bottles: D.bottles, events: js(D.events), syncGone: D.syncGone, rng: D.rng.state ? D.rng.state() : null },
    dmgEvents: js(P.dmgEvents), S: simSnap(P.S), negz: negz(P),
  };
}

// ------------------------------------------------------------------------------------------------ worlds
const flat = (y = 0, water = false) => ({ groundY: () => y, water: () => water, rho: 1.225, desc: () => ({ kind: 'flat', g: y, water, rho: 1.225 }) });
const wall = () => ({ groundY: (x, z) => (z < -6 ? 30 : 0), water: () => false, rho: 1.225, desc: () => ({ kind: 'step', g0: 0, g1: 30, zEdge: -6, rho: 1.225 }) });
// ch46playbench's carrier: 8 m up, 6 m/s on heading 1.0, pitching 1.5 deg / rolling 2 deg / heaving 0.6 m
function shipWorld() {
  const D = { x: 0, z: 0, yaw: 1.0, sp: 6, t: 0, L: 120, W: 40 };
  const pitch = () => 1.5 * Math.PI / 180 * Math.sin(D.t * 2 * Math.PI / 8.2), roll = () => 2 * Math.PI / 180 * Math.sin(D.t * 2 * Math.PI / 10.7 + 1), heave = () => 0.6 * Math.sin(D.t * 2 * Math.PI / 9.1 + 2);
  const loc = (x, z) => { const dx = x - D.x, dz = z - D.z, c = Math.cos(D.yaw), s = Math.sin(D.yaw); return [dx * c - dz * s, dx * s + dz * c]; };
  const on = (x, z) => { const [lx, lz] = loc(x, z); return Math.abs(lx) < D.W / 2 && Math.abs(lz) < D.L / 2; };
  const deckY = (x, z) => { const [lx, lz] = loc(x, z); return 8 + heave() - Math.sin(pitch()) * lz + Math.sin(roll()) * lx; };
  const vel = { vx: -Math.sin(D.yaw) * D.sp, vz: -Math.cos(D.yaw) * D.sp };
  const env = {
    rho: 1.225,
    groundY: (x, z) => on(x, z) ? deckY(x, z) : 0,
    water: (x, z) => !on(x, z),
    surfVel: (x, z) => on(x, z) ? { vx: vel.vx, vz: vel.vz, w: 0, cx: D.x, cz: D.z } : null,
    desc: () => ({ kind: 'ship', x: D.x, z: D.z, c: Math.cos(D.yaw), s: Math.sin(D.yaw), W: D.W, L: D.L, heave: heave(), sp: Math.sin(pitch()), sr: Math.sin(roll()), vx: vel.vx, vz: vel.vz, rho: 1.225 }),
  };
  const spot = (lx, lz) => { const c = Math.cos(D.yaw), s = Math.sin(D.yaw); return { x: D.x + lx * c + lz * s, z: D.z - lx * s + lz * c }; };
  return { D, env, on, loc, spot, deckY, vel, move(dt) { D.t += dt; D.x += vel.vx * dt; D.z += vel.vz * dt; } };
}
const descOf = env => (env ? env.desc() : null);

// ------------------------------------------------------------------------------------------------ the hands and the recorder
const keys = new Set(), kd = (...c) => c.some(k => keys.has(k));
let hw = null;
const freshHw = () => ({ stick: { x: 0, y: 0 }, rudder: 0, throttle: null, actions: {}, pressed: {}, hasPedals: true, source: 'BENCH' });
const hwOut = () => (hw.throttle === null && !hw.stick.x && !hw.stick.y && !hw.rudder && !Object.keys(hw.pressed).length ? null : hw);   // the bench's inp(): keyboard only when the hands are off
const hwSnap = h => (h ? { throttle: h.throttle, stick: h.stick ? { x: h.stick.x ?? null, y: h.stick.y ?? null } : null, rudder: h.rudder ?? null, hasPedals: !!h.hasPedals, source: h.source ?? null,
  actions: { ...h.actions }, pressed: { ...h.pressed }, brakeL: h.brakeL ?? null, brakeR: h.brakeR ?? null } : null);
const cases = [];
let cur = null, curEnv = null, curInp = null;
const BORING_EV = e => !e;
function wrap(P) {
  const R = { depth: 0, frame: 0 };
  const rec = (obj, name, label = name) => {
    const f = obj[name];
    obj[name] = (...args) => {
      if (R.depth > 0) return f(...args);
      R.depth++;
      draws.length = 0;
      const before = pstate(P), inp = { keys: [...keys].sort(), hw: hwSnap(curInp), env: descOf(curEnv) };
      let ret;
      try { ret = f(...args); } finally { R.depth--; }
      const after = pstate(P);
      const ev = draws.length > 0 || before.alive !== after.alive || (name === 'step' && (P.events.length > 0 || P.dmgEvents.length > 0)) || (name === 'read' && P.press && Object.values(P.press).some(Boolean));
      const frameFn = name === 'read' || name === 'step', sampled = R.frame % cur.every === 0 || R.frame < 2;
      if (!frameFn || (ev && cur.nEv++ < 150) || (sampled && cur.nS++ < cur.cap)) {
        cur.calls.push({ fn: label, args: js(args.map(a => (typeof a === 'object' && a && (a.groundY || a.kd) ? null : a))), in: inp, before, after, draws: [...draws], ret: ret === undefined ? null : js(ret) });
      }
      return ret;
    };
  };
  for (const n of ['read', 'step', 'toggle', 'hurt', 'repair', 'quickStart', 'shutdown', 'setCollective', 'sync', 'panel', 'damaged']) rec(P, n);
  rec(P.dmg, 'extinguish', 'extinguish');
  P.__R = R;
  return P;
}
/** a new case: a fresh layer, wrapped */
function mk(name, o = {}) {
  cur = { name, input: { dt: DT }, calls: [], every: o.every ?? 20, cap: o.cap ?? 120, nEv: 0, nS: 0 };
  cases.push(cur);
  hw = freshHw(); keys.clear();
  return wrap(createCH46Play());
}
/** P.reset(r) recorded with its world */
function reset(P, r, env) { curEnv = env; curInp = null; P.reset({ ...r, env: env }); }
function fly(P, env, secs, each, world) {
  for (let t = 0; t < secs; t += DT) {
    if (each && each(t) === false) return t;
    curEnv = env; curInp = hwOut();
    const c = P.read(DT, { kd, hw: curInp, env }); P.step(DT, env, c); if (world) world.move(DT);
    P.__R.frame++;
    hw.pressed = {};
    if (!P.alive) return t;
  }
  return secs;
}
function collHand(P, vyWant, k = 0.06) { const vy = P.S.body.vel[1]; hw.throttle = clamp((hw.throttle ?? P.S.c.coll) + (vyWant - vy) * k * DT * 6 + (vyWant - vy) * 0.004, 0, 1); }
const st = P => { const s = {}; P.S.attitude(s); const b = P.S.body; return { ...s, x: b.pos[0], y: b.pos[1], z: b.pos[2], vx: b.vel[0], vy: b.vel[1], vz: b.vel[2], r: b.w[2] }; };

// ------------------------------------------------------------------------------------------------ ch46playbench's flights
// 1. the start: cold and dark, I, running, I again (shutdown)
{
  const P = mk('start', { every: 30 }); reset(P, { pos: [0, 0, 0], yaw: 0, cold: true }, flat());
  P.toggle('start'); fly(P, flat(), 90); P.panel(); P.toggle('start'); fly(P, flat(), 60); P.panel();
}
// 2-4. lift-off on the keyboard, the AFCS hover hold, attitude command, a pedal turn, forward flight to 130 kt and back
{
  const P = mk('hover', { every: 30, cap: 200 }); reset(P, { pos: [0, 0, 0], yaw: 0, marines: 13 }, flat());
  keys.add('ShiftLeft'); fly(P, flat(), 12, () => { if (P.S.agl > 4) return false; }); keys.clear();
  hw.throttle = P.coll;
  fly(P, flat(), 15, () => { collHand(P, clamp((10 - P.S.agl) * 0.4, -1.5, 1.5)); });
  fly(P, flat(), 20, () => { collHand(P, clamp((10 - P.S.agl) * 0.4, -1.5, 1.5)); });
  hw.stick.x = 0.6; fly(P, flat(), 1.0, () => collHand(P, 0)); hw.stick.x = 0;
  fly(P, flat(), 4, () => collHand(P, 0));
  fly(P, flat(), 6, () => collHand(P, clamp((10 - P.S.agl) * 0.4, -1.5, 1.5)));
  keys.add('KeyE'); fly(P, flat(), 3, () => collHand(P, clamp((10 - P.S.agl) * 0.4, -1.5, 1.5))); keys.clear();
  fly(P, flat(), 12, () => collHand(P, clamp((10 - P.S.agl) * 0.4, -1.5, 1.5)));
  hw.stick.y = -1;
  fly(P, flat(), 90, () => { collHand(P, clamp((60 - P.S.agl) * 0.15, -3, 3), 0.05); if (P.S.torque > 0.98) hw.throttle -= 0.15 * DT; });
  P.panel();
  hw.stick.y = 0.8; fly(P, flat(), 60, () => { collHand(P, clamp((40 - P.S.agl) * 0.15, -3, 3), 0.05); if (Math.hypot(P.S.body.vel[0], P.S.body.vel[2]) < 8) return false; }); hw.stick.y = 0;
  fly(P, flat(), 25, () => collHand(P, clamp((30 - P.S.agl) * 0.2, -2, 2)));
}
// 5. the moving, pitching deck: close, settle over the spot, down, brake set, collective down
{
  const W = shipWorld(), P = mk('deck', { every: 30, cap: 200 }), sp0 = W.spot(0, 120);
  reset(P, { pos: [sp0.x, 25, sp0.z], yaw: W.D.yaw, landed: false, marines: 13 }, W.env); P.S.body.vel[0] = W.vel.vx; P.S.body.vel[2] = W.vel.vz;
  hw.throttle = 0.58;
  let phase = 'close', tSteady = 0, land = null, landedAt = null, iF = 0, iR = 0;
  const tgt = () => W.spot(-2, -5);
  fly(P, W.env, 200, t => {
    const s = st(P), g = tgt(), fx = -Math.sin(s.yaw), fz = -Math.cos(s.yaw);
    const ex = g.x - s.x, ez = g.z - s.z, d = Math.hypot(ex, ez);
    const vwx = W.vel.vx + clamp(ex * 0.25, -8, 8), vwz = W.vel.vz + clamp(ez * 0.25, -8, 8);
    const evx = vwx - s.vx, evz = vwz - s.vz, ef = evx * fx + evz * fz, er = evx * -fz + evz * fx;
    iF = clamp(iF + ef * 0.04 * DT, -0.3, 0.3); iR = clamp(iR + er * 0.04 * DT, -0.3, 0.3);
    hw.stick.y = clamp(-ef * 0.12 - iF, -0.6, 0.6); hw.stick.x = clamp(er * 0.12 + iR, -0.6, 0.6);
    hw.rudder = clamp(-(((W.D.yaw - s.yaw + Math.PI) % (2 * Math.PI)) - Math.PI) * 1.5, -0.3, 0.3);
    if (Math.abs(hw.rudder) < 0.05) hw.rudder = 0;
    const deckH = W.deckY(g.x, g.z);
    if (phase === 'close') { collHand(P, clamp((deckH + 12 - P.S.body.pos[1]) * 0.3, -2, 2)); if (d < 3 && Math.hypot(s.vx - W.vel.vx, s.vz - W.vel.vz) < 1) { tSteady += DT; if (tSteady > 3) phase = 'down'; } else tSteady = 0; }
    else if (phase === 'down') { collHand(P, -clamp(0.4 + P.S.agl * 0.15, 0.4, 1.5)); if (P.S.body.contacts >= 3) { phase = 'on'; land = { t }; } }
    else { hw.throttle = Math.max(0, hw.throttle - 0.5 * DT); hw.stick.x = hw.stick.y = 0; hw.rudder = 0; if (landedAt === null && hw.throttle <= 0) { landedAt = t; P.sys.pbrake = true; } if (t - land.t > 25) return false; }
  }, W);
}
// 6. damage: a hard landing, a rotor strike on a cliff, an engine shot out in a hover
{
  const P = mk('hardland', { every: 4 }); reset(P, { pos: [0, 5, 0], yaw: 0, landed: false }, flat()); P.setCollective(0.3);
  P.S.body.vel[1] = -6.0; fly(P, flat(), 12, () => { if (P.S.landed) return false; });
  const Q = mk('rotorstrike', { every: 4 }); reset(Q, { pos: [0, 12, 0], yaw: 0, landed: false }, wall()); hw.throttle = 0.55;
  hw.stick.y = -0.6; fly(Q, wall(), 10);
  const R = mk('engineout', { every: 15 }); reset(R, { pos: [0, 200, 0], yaw: 0, landed: false }, flat()); hw.throttle = 0.6;
  fly(R, flat(), 5, () => collHand(R, 0)); R.hurt(10, 'eng1');
  fly(R, flat(), 25, () => collHand(R, 0)); R.panel();
}

// ------------------------------------------------------------------------------------------------ ch46dmgbench's hover and its damage
function hoverer(name, seed, o = {}) {
  const P = mk(name, { every: o.every ?? 40, cap: o.cap ?? 80 }); reset(P, { pos: [0, 0, 0], yaw: 0 }, flat());
  if (seed !== undefined) P.dmg.rng = trackedRng(seed);   // the bench's seeded(n): the same mulberry32
  hw.throttle = 0.62; hold(P, 20); return P;
}
function hold(P, secs, each) {
  return fly(P, flat(), secs, t => {
    if (each) each(t);
    const want = clamp((10 - P.S.agl) * 0.4, -1.5, 1.5);
    hw.throttle = clamp(hw.throttle + want * 0 + ((want - P.S.body.vel[1]) * 0.06 * DT * 6 + (want - P.S.body.vel[1]) * 0.004), 0, 1);
  });
}
{
  const P = mk('hits', { every: 30 }); reset(P, { pos: [0, 0, 0] }, flat());
  P.hurt(0.2, [0.8, 1.2, 4.0]); P.hurt(0.2, [0, 1.65, 0]); P.hurt(0.3, [-1.45, -0.85, 0.6]); P.hurt(0.15); P.hurt(0.25); P.hurt(0.1); P.damaged();
  P.marines = 13; for (let i = 0; i < 6; i++) P.hurt(0.2, 'cabin'); P.hurt(0.9, 'fuel'); P.hurt(0.7, 'eng2'); P.hurt(0.3, 'eng1');
  for (let i = 0; i < 3; i++) P.repair(0.5); P.damaged(); for (let i = 0; i < 6; i++) P.repair(0.5); P.damaged();
}
{ const a = hoverer('dmg-eng', 3); a.hp.eng1 = 0.3; hold(a, 5); a.panel(); }
{ const f = hoverer('dmg-fire', 7); f.hp.eng2 = 0.3; f.dmg.ignite(1); hold(f, 3); f.dmg.extinguish(); hold(f, 1); if (f.dmg.fire[1]) f.dmg.extinguish(); f.dmg.extinguish(); hold(f, 1); }
{ const g = hoverer('dmg-burn', 8, { every: 120 }); g.dmg.ignite(0); hold(g, 75); }
{ const P = hoverer('dmg-sync0', 3); P.hp.sync = 0; hold(P, 1); }
{ const Q = hoverer('dmg-sync5', 21, { every: 120 }); Q.hp.sync = 0.05; hold(Q, 60); }
{ const P = hoverer('dmg-xmsn', 3, { every: 150 }); P.hp.axmsn = 0.3; hold(P, 105); }
{ const L = hoverer('dmg-fuel', 3, { every: 60 }); L.hp.fuel = 0.3; L.fuel = 30; hold(L, 30); L.panel(); }
{ const a = hoverer('dmg-hyd', 3); a.hp.hyd = 0; a.hp.hyd2 = 0; hold(a, 2); a.hp.util = 0.1; hold(a, 1); }
{ const d = hoverer('dmg-afcs', 3); d.hp.afcs = 0.3; hold(d, 1); d.sys.afcs = true; hold(d, 0.2); d.hp.afcs = 0.1; hold(d, 0.5); }
{ const P = hoverer('dmg-repair', 3); for (const p of CH46_DMG_PARTS) P.hp[p.id] = 0.4; P.dmg.ignite(0); P.dmg.extinguish(); for (let t = 0; t < 4; t += 0.1) P.repair(0.1); P.damaged(); }

// ------------------------------------------------------------------------------------------------ corners
// the start by hand: every switch, the ECLs cycled, the APU without the battery, the starters, the rotor brake, mc
{
  const P = mk('handstart', { every: 30 }); reset(P, { pos: [0, 0, 0], yaw: 0.7, cold: true }, flat());
  const at = (t, a) => Math.abs(t - a) < DT / 2;
  fly(P, flat(), 80, t => {
    for (const [tt, id] of [[0.5, 'apu'], [1, 'bat'], [1.5, 'apu'], [8, 'ecl1'], [8.2, 'start1'], [20, 'ecl2'], [20.2, 'start2'], [30, 'mc'], [32, 'rbrake'], [33, 'ecl1'], [33.2, 'ecl2'],
      [40, 'gen1'], [41, 'gen1'], [42, 'light'], [43, 'ramp'], [48, 'ramp'], [50, 'sas'], [51, 'sas'], [52, 'afcs'], [53, 'afcs'], [54, 'pbrake'], [55, 'pbrake'], [60, 'apu'], [61, 'nothing'], [62, 'ecl1'], [62.2, 'ecl1'], [62.4, 'ecl1']])
      if (at(t, tt)) P.toggle(id);
    if (at(t, 70)) P.shutdown();
    if (at(t, 75)) P.quickStart();
  });
}
// the HOTAS: the throttle lever taking the collective from the keys, the stick with force trim, rudder, toe brakes,
// every bound button; the AFCS off (keyboard stick stays where it is left); the hydraulics gone (half authority)
{
  const P = mk('hotas', { every: 10, cap: 200 }); reset(P, { pos: [0, 0, 0], yaw: -0.4 }, flat());
  const at = (t, a) => Math.abs(t - a) < DT / 2;
  fly(P, flat(), 50, t => {
    keys.clear();
    if (t < 2.2) keys.add('Space'); else if (t < 2.5) keys.add('KeyZ');
    hw.throttle = t < 4 ? null : t < 5 ? 0.5 : clamp(0.6 + (8 - P.S.agl) * 0.01 - P.S.body.vel[1] * 0.05, 0.45, 0.75);
    hw.stick = t > 6 && t < 12 ? { x: 0.2 * Math.sin(t), y: -0.15 } : t > 12 && t < 13 ? { x: 0.0005, y: undefined } : { x: 0, y: 0 };
    hw.rudder = t > 13 && t < 15 ? 0.3 : 0; hw.brakeL = t > 15 && t < 16 ? 0.7 : 0; hw.brakeR = t > 15.5 && t < 16.5 ? 0.4 : 0;
    hw.actions = { wheelbrake: t > 16 && t < 17 };
    hw.source = t < 20 ? 'T.FLIGHT HOTAS 4' : ''; hw.hasPedals = t < 25;
    hw.pressed = {};
    for (const [tt, b] of [[8, 'flaps'], [9, 'gear'], [10, 'gear'], [11, 'hook'], [12.5, 'pickle'], [14, 'view'], [18, 'pickle']]) if (at(t, tt)) hw.pressed[b] = true;
    if (t > 20 && t < 30) hw.stick = { x: 0, y: 0 };
    if (t > 21.2 && t < 21.6) keys.add('KeyD'); if (t > 22 && t < 24) keys.add('KeyD'); if (t > 24 && t < 25) keys.add('ArrowDown'); if (t > 25 && t < 26) keys.add('KeyQ');
    if (at(t, 21)) P.toggle('afcs');
    if (at(t, 21.8)) P.toggle('afcs');
    if (at(t, 30)) { P.hp.hyd = 0.2; P.hp.hyd2 = 0.25; }
    if (at(t, 32)) { P.hp.hyd = 1; }
    if (at(t, 35)) P.sync();
    if (at(t, 40)) P.setCollective(0.2);
  });
}
// ditching, a crash, landing and taxiing on the wheels; the fuel running out; frame times
{
  const P = mk('ditch', { every: 3 }); reset(P, { pos: [0, 3, 0], landed: false }, flat(0, true)); P.setCollective(0.2); fly(P, flat(0, true), 6);
  const Q = mk('crash', { every: 3 }); reset(Q, { pos: [0, 30, 0], landed: false }, flat()); Q.setCollective(0); Q.S.body.vel[1] = -14; fly(Q, flat(), 6);
  const T = mk('taxi', { every: 6 }); reset(T, { pos: [3, 2, -4], yaw: 2.5 }, flat(2)); T.toggle('pbrake');
  fly(T, flat(2), 8, t => { keys.clear(); if (t < 4) { keys.add('ArrowUp'); keys.add('KeyE'); } else keys.add('KeyA'); });
  const F = mk('fuel', { every: 30 }); reset(F, { pos: [0, 150, 0], landed: false, fuel: 1.2 }, flat()); hw.throttle = 0.6; fly(F, flat(), 40, () => collHand(F, 0)); F.panel();
  const H = mk('frames', { every: 1, cap: 40 }); reset(H, { pos: [0, 80, 0], landed: false, marines: 4 }, flat()); hw.throttle = 0.6;
  for (const dt of [1 / 30, 1 / 144, 0.1]) for (let i = 0; i < 4; i++) { curEnv = flat(); curInp = hwOut(); const c = H.read(dt, { kd, hw: curInp, env: curEnv }); H.step(dt, curEnv, c); H.__R.frame++; }
}

// probes: a blade tip just clear of the ground and just in it (the rotor strike's cone, -0.05 + 0.11 * ...): the
// helicopter rolled 0.65 rad over flat ground at the height where the lowest tip, after one frame, sits on the strike
// margin (found by bisection on fresh, unrecorded layers), then recorded 4 mm above and below it
{
  const { qmul } = await game('units/air/rotary/rb.js');
  let tipMin = Infinity; globalThis.__tip = m => { if (m < tipMin) tipMin = m; };
  const PHI = 0.65;
  const trial = (h, name) => {
    const env = flat(), P = name ? mk(name, { every: 1, cap: 2 }) : createCH46Play();
    if (name) reset(P, { pos: [0, h, 0], yaw: 0, landed: false }, env); else P.reset({ pos: [0, h, 0], yaw: 0, landed: false, env });
    const B = P.S.body; qmul(B.q, [Math.sin(PHI / 2), 0, 0, Math.cos(PHI / 2)], B.q);
    tipMin = Infinity; curEnv = env; curInp = null;
    const c = P.read(DT, { kd, hw: null, env }); P.step(DT, env, c);
    return tipMin;
  };
  let lo = 0.5, hi = 12;
  for (let i = 0; i < 50; i++) { const mid = (lo + hi) / 2; if (trial(mid) < 0) lo = mid; else hi = mid; }
  const above = trial(hi + 0.004, 'rotor-near-miss'), below = trial(lo - 0.004, 'rotor-strike-just');
  if (!(above > 0 && below < 0)) throw new Error(`rotor probes: ${above} / ${below}`);
  console.error(`  rotor probes at ${hi.toFixed(4)} m: clearance ${above.toExponential(2)} / ${below.toExponential(2)}`);
  globalThis.__tip = null;
}
let n = 0; const byFn = {};
for (const c of cases) for (const k of c.calls) { n++; byFn[k.fn] = (byFn[k.fn] || 0) + 1; }
console.error(`ch46play: ${cases.length} flights, ${n} recorded calls (${Object.entries(byFn).map(([k, v]) => `${k} ${v}`).join(', ')})`);
report(writeGolden('air/ch46play.json', { module: 'ch46play', seed: 0xc46, cases: cases.map(c => ({ name: c.name, input: c.input, calls: c.calls })) }));
void BORING_EV;
