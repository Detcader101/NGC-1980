#!/usr/bin/env node
// Golden traces for the player's helicopter control layer (game/js/heli.js createHeliInput: read, the keyboard's virtual
// stick and the HOTAS merge, and assist, the stability assist). Rust side: native/crates/ngc-air/src/heli.rs, test
// native/crates/ngc-air/tests/heli_golden.rs.
//
//   node tools/golden/air/heli.mjs
//
// Scripted flights of the real UH-1H flight model (hueyfm.js at 9.81, flat dry ground) flown through read(): keys
// held and released (lift-off, hover, hands-off drift hold, cyclic and pedal inputs at speed, a landing), the
// assist off with force trim on and off, toggleSas, setCollective; a HOTAS that takes over (the stick switches the
// assist off unless the user chose it, the throttle takes the collective when it moves, the keys take it back), the
// rudder and pedals, the buttons; keyboard-only mode (hwOn false); the hydraulics failed (no assist); the 2D cave
// (no H: the S key winches). Each read() is recorded with the input's whole closure state before and after (read
// through a load hook that appends an accessor before `return api;`), the keys, CTL.state, hwOn, the options, the
// flight model's state that the assist reads (q, w, vel, landed), the result and the messages said.
import { writeGolden, report, useThree, game } from '../lib.mjs';
import { instrument } from './_support/instrument.mjs';

useThree();
instrument({ 'heli.js': [['  return api;\n}\n', '  api.__hidden = { get sas() { return sas; }, get sasByUser() { return sasByUser; }, get collKb() { return collKb; }, get collSrc() { return collSrc; }, get lastHw() { return lastHw; }, kb, I };\n  return api;\n}\n']] });
const { createHeliInput } = await game('heli.js');
const { createHueySim } = await game('hueyfm.js');
const cases = [];
const env = { groundY: () => 0, water: () => false };
const KEYS = { right: ['KeyD', 'ArrowRight'], left: ['KeyA', 'ArrowLeft'], back: ['KeyS', 'ArrowDown'], fwd: ['KeyW', 'ArrowUp'], ped_r: ['KeyE'], ped_l: ['KeyQ'], winch: ['KeyR'], coll_up: ['Space', 'ShiftLeft', 'ShiftRight'], coll_dn: ['ControlLeft', 'KeyZ'] };
const hidden = HI => { const h = HI.__hidden; return { sas: h.sas, sasByUser: h.sasByUser, collKb: h.collKb, collSrc: h.collSrc, lastHw: h.lastHw, kb: { ...h.kb }, I: { ...h.I }, stickUsed: !!HI.stickUsed }; };
const hState = H => H ? { q: [H.q.x, H.q.y, H.q.z, H.q.w], w: [H.w.x, H.w.y, H.w.z], vel: [H.vel.x, H.vel.y, H.vel.z], landed: H.landed } : null;

/** A flight: `script(t)` -> { keys: Set of key names, ctl: CTL.state or null, hw, trim, mods, act } per frame. */
function flight(name, { dt = 1 / 60, secs, cave = false, every = 6, script }) {
  const H = cave ? null : createHueySim(9.81);
  if (H) H.reset({ x: 0, y: 2, z: 0 }, 0.3, true, 1);
  let keys = new Set(), CTL = { state: null }, hw = true; const said = [];
  const HI = createHeliInput({ keyDown: (...c) => c.some(k => keys.has(k)), CTL, hwOn: () => hw, say: (t, s) => said.push([t, s]) });
  const c = { name, input: { dt, cave }, calls: [] }; cases.push(c);
  let f = 0;
  for (let t = 0; t < secs; t += dt, f++) {
    const s = script(t, H) || {};
    keys = new Set(s.keys || []); CTL.state = s.ctl === undefined ? null : s.ctl; hw = s.hw ?? true;
    said.length = 0;
    const before = hidden(HI), hs = hState(H);
    if (s.act) for (const [m, a] of s.act) HI[m](a);   // toggleSas / setCollective just before the read
    const actSaid = said.splice(0);
    const opts = {}; if (s.trim !== undefined) opts.trim = s.trim; if (s.mods !== undefined) opts.mods = s.mods;
    const out = HI.read(dt, H, opts);
    const take = f % every === 0 || actSaid.length || said.length || s.act || s.rec;
    if (take) {
      const k = {}; for (const [n, codes] of Object.entries(KEYS)) k[n] = codes.some(x => keys.has(x));
      c.calls.push({ act: s.act || [], actSaid, before, keys: k, ctl: CTL.state, hw, opts, H: hs, out: JSON.parse(JSON.stringify(out)), after: hidden(HI), said: [...said] });
    }
    if (H) { H.step(dt, { coll: out.coll, cx: out.cx, cy: out.cy, pedal: out.pedal }, env); if (H.dead) break; }
  }
}
const on = (t, a, b) => t >= a && t < b;

// keyboard, assist on: spool, lift off, hover hands-off, cyclic and pedals, fast forward flight, back to a hover, land
flight('kb-sas', { secs: 70, script: t => {
  const k = [];
  if (on(t, 1, 2.4) || on(t, 40, 40.5)) k.push('Space');
  if (on(t, 6, 6.3)) k.push('ShiftLeft');
  if (on(t, 14, 16)) k.push('KeyD'); if (on(t, 18, 19.5)) k.push('KeyA');
  if (on(t, 21, 23)) k.push('KeyE'); if (on(t, 24, 25)) k.push('KeyQ');
  if (on(t, 26, 38)) k.push('KeyW'); if (on(t, 30, 33)) k.push('ArrowRight');
  if (on(t, 34, 35)) k.push('KeyE', 'KeyQ');
  if (on(t, 38, 44)) k.push('KeyS');
  if (on(t, 50, 52.5)) k.push('KeyZ'); if (on(t, 52, 53)) k.push('ArrowUp', 'ArrowDown');
  return { keys: k, rec: on(t, 14, 14.2) || on(t, 38, 38.2) };
} });
// the assist off, force trim on (the stick stays put) then off (it centres), keys in both
flight('kb-manual', { secs: 30, dt: 1 / 30, script: t => {
  const k = []; if (on(t, 0.5, 5.5)) k.push('Space');
  if (on(t, 8, 9) || on(t, 15, 16)) k.push('KeyD'); if (on(t, 10, 11) || on(t, 17, 18)) k.push('KeyW');
  if (on(t, 12, 12.5)) k.push('KeyE');
  return { keys: k, trim: t < 14, act: on(t, 2, 2 + 1 / 30) ? [['toggleSas']] : on(t, 25, 25 + 1 / 30) ? [['toggleSas'], ['setCollective', 0.3]] : undefined };
} });
// a HOTAS: the throttle takes the collective when it moves, the stick takes over (assist off: the user never chose),
// the keys still take the collective back, rudder, pedals, buttons, a named source; then keyboard-only mode
flight('hotas', { secs: 40, script: t => {
  const k = []; if (on(t, 20, 21)) k.push('Space'); if (on(t, 22, 23)) k.push('KeyD', 'KeyS');
  const thr = t < 3 ? 0.1 : clamp01(0.1 + (t - 3) * 0.2), sx = on(t, 8, 30) ? 0.3 * Math.sin(t) : on(t, 5, 8) ? 0.0005 : 0, sy = on(t, 8, 30) ? -0.2 + 0.1 * Math.cos(t * 0.7) : 0;
  const ctl = { throttle: on(t, 18, 19) ? null : thr, stick: on(t, 1, 2) ? undefined : { x: sx, y: on(t, 12, 13) ? undefined : sy }, rudder: on(t, 9, 14) ? 0.25 * Math.sin(t * 2) : 0,
    hasPedals: t > 9, source: t > 25 ? 'T.FLIGHT HOTAS 4' : t > 15 ? '' : undefined, actions: on(t, 10, 11) ? { fire: true, pickle: true, missile: true } : on(t, 11, 12) ? { airbrake: true, bomb: true, wheelbrake: true } : t > 26 ? undefined : {},
    hatX: on(t, 13, 14) ? -1 : undefined, hatY: on(t, 13, 14) ? 1 : 0, pressed: on(t, 10.5, 10.6) ? { gear: true, flaps: true } : on(t, 11.5, 11.6) ? { hook: true, view: true } : t > 27 ? undefined : {} };
  return { keys: k, ctl, hw: !on(t, 32, 36), rec: on(t, 5, 5.1) || on(t, 8, 8.05) || on(t, 10.5, 10.6) || on(t, 11.5, 11.6) || on(t, 18, 18.05) };
} });
// the user turned the assist on themselves before the stick moved: it stays on
flight('hotas-user-sas', { secs: 12, script: t => {
  const ctl = { throttle: 0.6, stick: { x: on(t, 4, 9) ? 0.2 : 0, y: 0 } };
  return { ctl, act: on(t, 1, 1 + 1 / 60) || on(t, 1.5, 1.5 + 1 / 60) ? [['toggleSas']] : undefined };
} });
// the hydraulics out: no assist (the stick passes straight through), then back
flight('hyd-out', { secs: 20, script: t => {
  const k = []; if (on(t, 0.5, 6)) k.push('Space'); if (on(t, 8, 10)) k.push('KeyA');
  return { keys: k, mods: { hydOk: !on(t, 7, 14), engineOk: true }, rec: on(t, 7, 7.05) };
} });
// the 2D cave: no flight model; S winches, R winches
flight('cave', { secs: 6, cave: true, every: 4, script: t => ({ keys: on(t, 1, 2) ? ['KeyS'] : on(t, 3, 4) ? ['KeyR', 'KeyD'] : on(t, 4.5, 5) ? ['KeyQ', 'Space'] : [] }) });
// odd frame times
for (const dt of [1 / 30, 1 / 144, 0.1]) flight(`kb-dt-${dt.toFixed(4)}`, { dt, secs: 14, every: 2, script: t => ({ keys: [...(on(t, 0.2, 5) ? ['Space'] : []), ...(on(t, 7, 9) ? ['KeyW', 'KeyD', 'KeyE'] : [])] }) });
function clamp01(v) { return Math.min(1, Math.max(0, v)); }

let n = 0; for (const c of cases) n += c.calls.length;
console.error(`heli: ${cases.length} flights, ${n} recorded reads`);
report(writeGolden('air/heli.json', { module: 'heli', seed: 0, cases }));
