#!/usr/bin/env node
// Golden traces for the HORNET as the player's aircraft: game/js/jetplay.js createJetPlay (everything but drawing,
// sound and cameras: the keyboard's virtual stick and throttle, the HOTAS merge, the commands, the start panel, the
// weapons and the radar as state, the pilot's g, the warnings and cautions, the deck crew's service, ejection, the
// effects' dice). Rust side: native/crates/ngc-air/src/jetplay.rs, test native/crates/ngc-air/tests/jetplay_golden.rs.
//
//   node tools/golden/air/jetplay.mjs
//
// The real layer flies the real jetfm.js: built under Node (the cockpit's canvases are a stub document), main.js's ctx
// and war replaced by recorded hooks (_support/play.mjs). Scripted flights: the catapult launch from the moving
// ALBATROSS and every key command on the climb-out; a HOTAS flight (stick, lever taking the throttle from the keys,
// rudder, toe brakes, every button) with the engines shut down and the one-key airstart; the cold start on the
// switches and a taxi; G-LOC and red-out; DIRECT-mode overstress to break-up; the arrested landing (flown by jetbench's
// scripted pilot through the test hook P.autopilot), the deck crew's service and the respot; a bolter; hits, fires and
// the fire bottles; terrain and sink warnings over a ramp; bingo, fuel low and flame-out; a hard landing; crashes on
// land and in the sea; both ejections. Every call of the layer's API from outside is recorded (every 8th update, every
// update that calls the host or raises an event, every command) with the layer's whole state before and after.
import { writeGolden, report, game } from '../lib.mjs';
import { instrument } from './_support/instrument.mjs';
import { hooks, clock, world, makeHost, unit, unitSnap, projSnap, jsnap, ctlSnap, recorder, v3, idOf } from './_support/play.mjs';

// jetplay.js keeps the effects' touchdown latch in its closure: read it through a load hook
instrument({ 'jetplay.js': [['  P.chuteObj = chute;\n', '  P.chuteObj = chute;\n  P.__hidden = { get wasGround() { return wasGround; } };\n  P.__hud = { hudState, gunPipper, ccip, carrierInfo };\n']] });
const { createJetPlay } = await game('jetplay.js');
const { HORNET, DECKOPS } = await game('jetfm.js');
const { JPARTS } = await game('jetdamage.js');

const DT = 1 / 60;
const opt = v => (v === undefined ? null : v);
function pstate(P) {
  const J = P.J, D = P.D, cm = P.cm;
  return {
    active: P.active, alive: P.alive, mode: P.mode, arm: P.arm, lights: P.lights, pbrake: P.pbrake, view: P.view,
    ejected: P.ejected ? { pos: v3(P.ejected.pos), vel: v3(P.ejected.vel), t: P.ejected.t, landed: P.ejected.landed, done: !!P.ejected.done } : null,
    thr: P.thr, thrSrc: P.thrSrc, lastHw: opt(P.lastHw), kb: { ...P.kb }, ctl: { ...P.ctl, throttle: [...P.ctl.throttle] },
    tgt: P.tgt ? { u: idOf(P.tgt.u), range: P.tgt.range, lock: P.tgt.lock, off: P.tgt.off, name: P.tgt.name, shoot: P.tgt.shoot } : null,
    lockT: P.lockT, contacts: P.contacts.map(k => ({ u: idOf(k.u), range: k.range, az: k.az, ship: k.ship, alt: k.alt, locked: k.locked })),
    gunCd: P.gunCd, firing: P.firing, aamSide: P.aamSide, cautions: [...P.cautions], mcSeen: [...P.mcSeen], masterCaution: P.masterCaution,
    blood: P.blood, red: P.red, gloc: P.gloc, shake: P.shake, kick: P.kick, ejectHold: P.ejectHold, deadT: P.deadT,
    batt: P.batt, apu: P.apu, apuT: P.apuT, apuOffT: P.apuOffT, crank: P.crank, autoStart: P.autoStart, cautLights: [...P.cautLights],
    gens: P.gens ? [...P.gens] : null, sbToggle: opt(P.sbToggle), ejectArm: opt(P.ejectArm), warn: opt(P.warn), gcasT: opt(P.gcasT), gcas: opt(P.gcas),
    agl: opt(P.agl), bolterT: opt(P.bolterT), rearmT: opt(P.rearmT), serviced: opt(P.serviced), boomed: opt(P.boomed),
    lastDrop: P.lastDrop ? { pred: P.lastDrop.pred ? v3(P.lastDrop.pred) : null, bomb: P.lastDrop.bomb } : null,
    lastLoss: P.lastLoss ? { why: P.lastLoss.why, dead: P.lastLoss.dead || '', pos: P.lastLoss.pos, ground: P.lastLoss.ground, vel: P.lastLoss.vel, att: [P.lastLoss.att.pitch, P.lastLoss.att.roll, P.lastLoss.att.yaw], t: P.lastLoss.t } : null,
    voices: [...P.voices], wasGround: P.__hidden.wasGround, autopilot: !!P.autopilot,
    J: jsnap(J), D: { hp: JPARTS.map(p => D.hp[p.id]), fire: [...D.fire], bottles: [...D.bottles] },
    cm: { flare: cm.flare, chaff: cm.chaff, queue: [...cm.queue], t: cm.t, port: cm.port, lastT: cm.lastT, last: cm.last, armed: cm.armed, rearmT: cm.rearmT },
  };
}

const cases = [];
/** One scripted flight. setup(P, host) places the jet; script(t, P, host) -> { keys, ctl, fire, cmds: [[fn, ...args]] } per frame. */
const BORING = new Set(['fx', 'takeFuel', 'catClear', 'fireJetGun']);
function flight(name, { dt = DT, secs, every = 8, cap = 150, w, deckOps = false, setup, script, units = () => [], after }) {
  const host = makeHost({ deckOps }); host.W = world(w); curDt = dt;
  const P = createJetPlay(host.ctx);
  const inputs = () => ({ keys: [...host.keys].sort(), ctl: ctlSnap(host.CTL.state), now: clock.ms, world: host.W.desc(), units: host.units.map(unitSnap), proj: host.proj.map(projSnap) });
  const R = recorder(P, ['update', 'key', 'cmd', 'click', 'launch', 'respot', 'stow', 'hurt', 'stoppedOnDeck'], pstate, inputs);
  const c = { name, input: { dt }, calls: R.calls }; cases.push(c);
  let frame = 0, upd = 0, nEv = 0, nSampled = 0;
  R.take = call => {
    if (call.fn !== 'update') return true;
    const ev = call.hooks.some(h => !BORING.has(h[0])) || call.drops.length > 0 || P.J.events.length > 0 || call.before.alive !== call.after.alive;
    if (ev) return nEv++ < 400;
    return (upd++ < 3 || upd % every === 0) && nSampled++ < cap;
  };
  setup(P, host);
  for (let t = 0; t < secs; t += dt, frame++) {
    const s = script(t, P, host) || {};
    host.keys = new Set(s.keys || []);
    host.CTL.state = { actions: {}, pressed: {}, stick: null, throttle: null, rudder: 0, brakeL: 0, brakeR: 0, hatX: 0, hatY: 0, source: 'NONE', hasPedals: false, ...(s.ctl || {}) };
    host.units = units(t, P, host);
    clock.ms += dt * 1000;
    for (const [fn, ...a] of s.cmds || []) P[fn](...a);
    P.update(dt, { fire: !!s.fire });
    globalThis.__hudTap?.(name, t, P, host, pstate);   // jethud.mjs: what the HUD shows after this frame
    host.W.tick(dt);
    if (after) after(t, P, host);
    if (P.active && !P.alive && P.deadT < -1) break;
  }
  return P;
}
const on = (t, a, b) => t >= a && t < b;
let curDt = DT;
const at = (t, a) => Math.abs(t - a) < curDt / 2 - 1e-9;   // the frame nearest a
/** what a host does to put the player in a jet in the air or on the ground (the fields launch() sets) */
function place(P, o) {
  const J = P.J; J.reset(o.x ?? 0, o.gy ?? 0, o.z ?? 0, o.yaw ?? 0, { running: o.running ?? true, airborne: !!o.airborne, speed: o.speed ?? 0, alt: o.alt ?? 0 });
  P.D.reset(); P.cm.reset(); J.stores.aam = [true, true]; J.stores.bomb = [true, true, true, true]; J.gun = HORNET.GUN_MAX; J.dead = false; J.fuel = o.fuel ?? HORNET.FUEL_MAX;
  Object.assign(P, { active: true, alive: true, ejected: null, mode: 'NAV', arm: true, tgt: null, lockT: 0, thr: o.thr ?? 0, thrSrc: 'kb', blood: 0, red: 0, gloc: 0, deadT: 0, ejectHold: 0, batt: true, apu: 'OFF', crank: -1, autoStart: null });
  J.nzMax = J.nzMin = 1; P.mcSeen.clear(); P.serviced = true;
}
/** hostile aircraft ahead of the jet: a drone 700 m along the nose at the jet's height, a gunship off to the side, a ship */
function bandits() {
  let made = null;
  return (t, P) => {
    if (!made) {
      const J = P.J;
      made = [unit({ p: J.pos.clone().add(J.vel.clone().normalize().multiplyScalar(700)), v: J.vel.clone().multiplyScalar(0.7), type: 'drone', name: 'Shahed' }),
        unit({ p: J.pos.clone().add({ x: 300, y: 40, z: 0 }).add(J.vel.clone().normalize().multiplyScalar(900)), v: null, type: 'gunship', lock: true }),
        unit({ p: J.pos.clone().add(J.vel.clone().normalize().multiplyScalar(1400)).setY(2), v: J.vel.clone().multiplyScalar(0).setX(3), type: 'carrier', dims: { L: 200 } })];
      made[3] = unit({ p: J.pos.clone().add({ x: 0, y: 2500, z: 0 }), type: 'drone' });   // out of range
    }
    for (const u of made) if (u.v) u.p.addScaledVector(u.v, DT);
    if (t > 60) made[0].dead = true;
    return made;
  };
}

// ------------------------------------------------------------------------------------------------ the flights
// 1. the catapult launch from the moving deck, then every key command on the climb-out, weapons on bandits ahead
{
  let bd = null;
  flight('cat', { secs: 36, w: { kind: 'carrier', yaw: 0.4, speed: 6 }, setup: (P, host) => { host.fleet = 60; P.J.reset(0, 8, 0, 0, { running: true }); P.launch(); },
    units: (t, P) => (t > 17 ? (bd ||= bandits())(t, P) : []),
    script: (t, P, host) => {
      host.catClear = !on(t, 0.1, 1.2);
      const k = [];
      if (on(t, 0.2, 1.8)) k.push('ShiftLeft'); if (on(t, 1.8, 2.0)) k.push('PageUp');
      if (on(t, 6.5, 7.6)) k.push('KeyS'); if (on(t, 10, 10.6)) k.push('KeyD'); if (on(t, 11, 11.6)) k.push('ArrowLeft');
      if (on(t, 12, 12.5)) k.push('KeyE'); if (on(t, 12.5, 12.8)) k.push('KeyQ'); if (on(t, 13, 13.3)) k.push('ArrowUp');
      if (on(t, 14.5, 15)) k.push('ControlLeft'); if (on(t, 15, 15.2)) k.push('NumpadSubtract'); if (on(t, 15.2, 15.6)) k.push('Space');
      const cmds = [];
      for (const [tt, code] of [[7, 'KeyG'], [8, 'KeyL'], [8.5, 'KeyL'], [9, 'KeyL'], [14, 'KeyO'], [15, 'KeyN'], [15.5, 'KeyU'], [16, 'KeyO'], [17, 'KeyH'], [17.5, 'KeyH'],
        [18, 'KeyR'], [20, 'KeyR'], [20.5, 'Enter'], [21, 'KeyR'], [22, 'Comma'], [22.3, 'KeyR'], [22.6, 'Comma'], [24, 'KeyB'], [25, 'KeyB'], [25.3, 'Enter'], [25.6, 'KeyB'], [26, 'KeyB'], [26.4, 'KeyB'],
        [29, 'Insert'], [29.2, 'Delete'], [29.4, 'Semicolon'], [29.6, 'Quote'], [30, 'KeyX'], [31, 'KeyN']]) if (at(t, tt)) cmds.push(['key', code]);
      if (at(t, 30.5)) cmds.push(['click', 'ddi1'], ['click', 'ampcdL'], ['click', 'mc']);
      return { keys: k, fire: on(t, 27, 28.5), cmds };
    } });
}
// 2. a HOTAS flight: stick, lever, rudder, toe brakes, every button; engines off and the one-key airstart; damage
flight('hotas', { secs: 75, w: { kind: 'flat', g: 0, water: true },
  setup: P => place(P, { airborne: true, alt: 1800, speed: 160, thr: 0.7 }),
  units: (t, P) => (t > 5 && t < 9 ? [unit({ p: P.J.pos.clone().add(P.J.vel.clone().normalize().multiplyScalar(600)), type: 'transport' })] : []),
  script: (t, P) => {
    const k = [], cmds = [];
    if (on(t, 1, 2)) k.push('ShiftRight');
    const thr = t < 3 ? 0.7 : t < 4 ? 0.7 + (t - 3) * 0.3 : t < 30 ? 1 : t < 31 ? 0.5 : 0.85;
    const pr = {}; for (const [tt, b] of [[5, 'gear'], [5.5, 'gear'], [6, 'flaps'], [6.5, 'hook'], [7, 'missile'], [7.5, 'missile'], [8, 'bomb'], [8.5, 'pickle'], [9, 'flare'], [9.5, 'chaff'], [10, 'view']]) if (at(t, tt)) pr[b] = true;
    const ctl = { throttle: on(t, 2.5, 2.7) ? null : thr, stick: on(t, 11, 20) ? { x: 0.3 * Math.sin(t), y: -0.1 + 0.15 * Math.cos(t * 0.7) } : on(t, 20, 21) ? { x: 0.0005, y: undefined } : { x: 0, y: 0 },
      rudder: on(t, 12, 15) ? 0.4 * Math.sin(t * 2) : 0, brakeL: on(t, 15, 16) ? 0.6 : 0, brakeR: on(t, 15.5, 16.5) ? 0.8 : 0, hatY: on(t, 16, 17) ? 1 : 0,
      actions: { airbrake: on(t, 17, 19), wheelbrake: on(t, 19, 19.5), fire: on(t, 21, 22) }, pressed: pr, source: 'T.FLIGHT HOTAS 4', hasPedals: true };
    for (const [tt, id] of [[23, 'engines'], [23.5, 'engR'], [24, 'batt'], [24.2, 'apu'], [24.4, 'batt'], [24.6, 'apu'], [24.8, 'apu'], [24.9, 'engL'], [25, 'engines'],
      [62, 'mc'], [62.5, 'jett'], [62.7, 'jett'], [63, 'cas'], [63.5, 'cas'], [64, 'pbrake'], [64.2, 'pbrake'], [64.5, 'fireL'], [64.7, 'fireR'], [65, 'eject'], [65.2, 'lights'], [65.4, 'canopy']]) if (at(t, tt)) cmds.push(['cmd', id]);
    for (const [tt, amt, why] of [[66, 0.3, 'FLAK'], [66.5, 0.5, 'CANNON'], [67, 0.6, 'MISSILE'], [67.5, 0.9, 'SAM'], [68, 0.7, 'AAA']]) if (at(t, tt)) cmds.push(['hurt', amt, why]);
    if (at(t, 68.4)) { P.D.fire = [true, true]; P.cm.flare = 1; }
    if (at(t, 68.45)) cmds.push(['key', 'Insert'], ['key', 'Insert']);
    if (at(t, 68.5)) cmds.push(['cmd', 'fireL'], ['cmd', 'fireR'], ['cmd', 'fireL'], ['cmd', 'fireR']);
    if (at(t, 69)) cmds.push(['hurt', 3, 'FLAK']);
    return { keys: k, ctl, cmds, fire: false };
  } });
// 3. cold start on the switches, the APU running down after both generators, a taxi with the brakes and steering
flight('ground', { secs: 92, every: 12, w: { kind: 'flat', g: 0, water: false },
  setup: P => { place(P, { running: false }); },
  script: t => {
    const k = [], cmds = [];
    for (const [tt, id] of [[0.5, 'batt'], [0.7, 'apu'], [0.9, 'engR'], [1.1, 'batt'], [1.3, 'engR'], [1.5, 'apu'], [2, 'engR'], [14, 'engL'], [14.2, 'engR'], [30, 'engL'], [31, 'pbrake'], [31.2, 'canopy'], [31.4, 'canopy'], [40, 'pbrake'], [41, 'gear'], [41.2, 'mc']]) if (at(t, tt)) cmds.push(['cmd', id]);
    if (on(t, 80, 80.6)) k.push('ShiftLeft'); if (on(t, 82, 86)) k.push('KeyE'); if (on(t, 86, 90)) k.push('Period');
    if (at(t, 81)) cmds.push(['key', 'KeyR'], ['key', 'KeyB'], ['key', 'KeyB']);
    return { keys: k, cmds, fire: on(t, 81.5, 81.7) };
  } });
// 4. pulled into G-LOC (hands off, the blackout message), pushed into red-out; vapour, the sonic boom
flight('gloc', { secs: 26, w: { kind: 'flat', g: 0, water: true },
  setup: P => place(P, { airborne: true, alt: 2500, speed: 165, thr: 1 }),
  script: t => ({ keys: [...(on(t, 0.5, 9) ? ['KeyS'] : []), ...(on(t, 15, 19) ? ['ArrowUp'] : []), ...(on(t, 0, 25) ? ['Space'] : [])] }) });
// 5. DIRECT mode overstress and break-up
flight('overstress', { secs: 20, w: { kind: 'flat', g: 0, water: false },
  setup: P => { place(P, { airborne: true, alt: 1500, speed: 200, thr: 1 }); },
  script: t => ({ cmds: at(t, 0.5) ? [['cmd', 'cas']] : [], keys: on(t, 1, 20) ? ['KeyS'] : [] }) });
// 6. the arrested landing (jetbench's scripted pilot as P.autopilot), the deck crew's service, the respot
function lso(W, aimOff = 0, bolter = false) {
  const aimZ = 41 - HORNET.HOOK_TIP[2] - aimOff, gs = 3.5 * Math.PI / 180; let thrI = 0.62, trapped = false;
  const casStick = (A, n) => { const c = Math.cos(A.attitude().pitch); return Math.max(-1, Math.min(1, n >= c ? (n - c) / (3.5 - c) : (n - c) / (c + 1))); };
  return (L, dt, c) => {
    const set = o => { c.pitch = o.pitch ?? 0; c.roll = o.roll ?? 0; c.yaw = 0; c.throttle[0] = c.throttle[1] = o.thr ?? 0; c.brakeL = o.brakeL ?? 0; c.brakeR = o.brakeR ?? 0; return c; };
    if (L.wire) trapped = true;
    if (trapped) return set({ thr: L.wire && L.wire.held === 0 ? 0.8 : 0, brakeL: L.wire ? 0 : 1, brakeR: L.wire ? 0 : 1 });
    if (L.onGround) return set(bolter ? { thr: 1, pitch: 0.7 } : { thr: 0.8 });
    const [lx, lz] = W.loc(L.pos.x, L.pos.z), R = lz - aimZ, yDes = 8 + 2.3 + Math.tan(gs) * Math.max(0, R);
    const vyDes = -Math.tan(gs) * 27.5 + 0.25 * (yDes - L.pos.y), aerr = L.alpha - 0.1414;
    thrI = Math.max(0, Math.min(0.79, thrI + aerr * 0.8 * dt));
    return set({ thr: Math.max(0, Math.min(1, thrI + aerr * 3)), pitch: casStick(L, 1 + 0.12 * (vyDes - L.vel.y)), roll: Math.max(-1, Math.min(1, (-(lx - DECKOPS.LAND_X) * 0.01 - L.vel.x * 0.04 - L.attitude().roll) * 1.5)) });
  };
}
function final(P, host, aimOff = 0, bolter = false) {
  const J = P.J; place(P, { airborne: true, alt: 0, fuel: 1000 });
  J.gear = J.gearCmd = 1; J.flapSel = 2; J.surf.flap = 1; J.hook = J.hookCmd = 1; J.stores.bomb = [false, true, false, false]; J.stores.aam = [false, true]; J.gun = 40;
  const aimZ = 41 - HORNET.HOOK_TIP[2] - aimOff, gs = 3.5 * Math.PI / 180, dist = 450;
  J.pos.set(DECKOPS.LAND_X, 8 + 2.3 + Math.tan(gs) * dist, aimZ + dist); J.vel.set(0, -Math.tan(gs) * 27.5, -33.5); for (const e of J.eng) e.n = 0.86;
  P.D.hp.hyd = 0.6; P.cm.flare = 27; P.autopilot = lso(host.W, aimOff, bolter); P.thr = 0.6;
}
flight('trap', { secs: 70, every: 10, w: { kind: 'carrier', yaw: 0, speed: 6 },
  setup: (P, host) => { host.fleet = 40; final(P, host); },
  script: (t, P) => {
    const cmds = [];
    if (at(t, 30)) { cmds.push(['stoppedOnDeck']); }
    if (at(t, 60)) { P.autopilot = null; cmds.push(['respot'], ['stoppedOnDeck']); }
    if (at(t, 61)) cmds.push(['key', 'KeyH']);
    return { cmds, keys: on(t, 62, 63) ? ['KeyZ'] : [] };
  } });
flight('bolter', { secs: 30, w: { kind: 'carrier', yaw: 0, speed: 6 }, setup: (P, host) => { final(P, host, 0, true); P.D.hp.hook = 0; }, script: () => ({}) });
// 7. terrain and sink warnings: low over a ramp of rising ground, gear up, descending; then over the flat sea
flight('terrain', { secs: 22, every: 4, w: { kind: 'ramp', z0: -1500, k: 0.35, top: 900 },
  setup: P => { place(P, { airborne: true, alt: 120, speed: 150, thr: 0.8 }); },
  script: t => ({ keys: on(t, 14, 22) ? ['KeyS'] : on(t, 4, 5) ? ['KeyW'] : [] }) });
// 8. fuel: bingo, fuel low, both engines flame out (out of fuel), the engine-out voices, the glide
flight('fuel', { secs: 30, every: 6, w: { kind: 'flat', g: 0, water: true },
  setup: P => { place(P, { airborne: true, alt: 900, speed: 140, thr: 1, fuel: 160 }); P.J.gearCmd = 0; },
  script: t => ({ keys: on(t, 0, 30) ? ['Space'] : [] }) });
// 9. a hard landing on the runway (gear damaged), then a crash on land, then a ditching
flight('hardland', { secs: 6, every: 2, w: { kind: 'flat', g: 0, water: false },
  setup: P => { place(P, { airborne: true, alt: 4, speed: 70, thr: 0.2 }); P.J.gear = P.J.gearCmd = 1; P.J.vel.y = -9; },
  script: () => ({}) });
flight('crash', { secs: 12, every: 3, w: { kind: 'flat', g: 0, water: false },
  setup: P => { place(P, { airborne: true, alt: 150, speed: 150, thr: 0.8 }); },
  script: t => ({ keys: on(t, 0, 8) ? ['KeyW'] : [] }) });
flight('ditch', { secs: 12, every: 3, w: { kind: 'flat', g: 0, water: true },
  setup: P => { place(P, { airborne: true, alt: 150, speed: 150, thr: 0.8 }); },
  script: t => ({ keys: on(t, 0, 8) ? ['KeyW'] : [] }) });
// 10. ejection: held Backspace over the sea (rescue in the water); the handle clicked twice over land
flight('eject-sea', { secs: 50, every: 15, w: { kind: 'flat', g: 0, water: true },
  setup: P => place(P, { airborne: true, alt: 140, speed: 140, thr: 0.8 }),
  script: t => ({ keys: on(t, 1, 3) ? ['Backspace'] : [] }) });
flight('eject-land', { secs: 50, every: 15, w: { kind: 'flat', g: 30, water: false },
  setup: P => place(P, { gy: 30, airborne: true, alt: 120, speed: 140, thr: 0.8 }),
  script: t => ({ cmds: at(t, 1) || at(t, 1.5) ? [['cmd', 'eject']] : [], ctl: on(t, 0.2, 0.5) ? { actions: { eject: true } } : {} }) });
// 11. deck ops: spotted in the queue, bumped, the cat; stow
flight('deckops', { secs: 6, every: 4, deckOps: true, w: { kind: 'carrier', yaw: -0.2, speed: 5 },
  setup: (P, host) => { P.J.reset(0, 8, 0, 0, { running: false }); host.deckSpot = 'spot'; P.launch(); host.deckSpot = 'bump'; },
  script: (t, P, host) => {
    const cmds = [];
    if (at(t, 1)) { P.J.eng[0].run = false; cmds.push(['respot']); }
    if (at(t, 2)) { host.deckSpot = 'cat'; cmds.push(['respot']); }
    if (at(t, 3)) { host.deckSpot = ''; cmds.push(['respot'], ['launch']); }
    if (at(t, 5)) cmds.push(['stow']);
    return { cmds, keys: on(t, 0, 3) ? ['ShiftLeft'] : [] };
  } });
// 12. frame times
for (const dt of [1 / 30, 1 / 144, 0.1]) {
  flight(`dt-${dt.toFixed(4)}`, { dt, secs: 8, every: 3, w: { kind: 'flat', g: 0, water: true },
    setup: P => place(P, { airborne: true, alt: 800, speed: 150, thr: 0.6 }),
    script: t => ({ keys: [...(on(t, 0.5, 2) ? ['KeyD', 'KeyS'] : []), ...(on(t, 2, 3) ? ['Space'] : [])], fire: on(t, 3, 4) }) });
}

// jethud.mjs imports this file to fly the same flights (with its tap) and adds its own: no golden is written then
export { flight, place, bandits, final, pstate, on, at };
if (!globalThis.__hudTap) {
  let n = 0; const byFn = {};
  for (const c of cases) for (const k of c.calls) { n++; byFn[k.fn] = (byFn[k.fn] || 0) + 1; }
  console.error(`jetplay: ${cases.length} flights, ${n} recorded calls (${Object.entries(byFn).map(([k, v]) => `${k} ${v}`).join(', ')})`);
  report(writeGolden('air/jetplay.json', { module: 'jetplay', seed: 0x5eed, gunMax: HORNET.GUN_MAX, fuelMax: HORNET.FUEL_MAX, cases }));
}
void hooks;
