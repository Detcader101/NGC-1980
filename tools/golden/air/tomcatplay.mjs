#!/usr/bin/env node
// Golden traces for the TOMCAT as the player's aircraft: game/js/units/air/tomcatplay.js createTomcatPlay (everything
// but drawing, sound and cameras: the keyboard's virtual stick with the g feel, the throttles merged with the HOTAS
// lever, the wing sweep switches and handle, trim, the AFCS, the start on the switches (tomcatsys.js), the RIO's seat
// (the AWG-9 tracks, hook, STT lock, launches; the pilot AI flying the RIO's heading / altitude / speed), weapons and
// the radar as state, the RWR, the crew's g, the cautions, fuel dump, the deck crew's service, both ejections, the
// effects' dice). Rust side: native/crates/ngc-air/src/tomcatplay.rs, test native/crates/ngc-air/tests/tomcatplay_golden.rs.
//
//   node tools/golden/air/tomcatplay.mjs
//
// As jetplay.mjs: the real layer on the real tomcatfm.js under Node, main.js's ctx and war as recorded hooks. The model
// is the real tomcatmodel.js, posed after every frame as P.render poses it; the one value the layer takes from the
// model's live state (a wingtip in the world for the vapour) is recorded as a hook ('wingTip') through a load-hook
// wrapper that returns the value unchanged.
import { writeGolden, report, game } from '../lib.mjs';
import { instrument } from './_support/instrument.mjs';
import { hooks, clock, world, makeHost, unit, unitSnap, projSnap, jsnap, ctlSnap, recorder, v3, idOf } from './_support/play.mjs';
import { trackedRng } from './_support/airframe.mjs';

instrument({ 'units/air/tomcatplay.js': [
  ['  P.chutes = chutes; P.FD = FD;', '  P.chutes = chutes; P.FD = FD;\n  P.__hidden = { get wasGround() { return wasGround; }, get trk() { return trk; }, get trkN() { return trkN; } };\n  P.__hud = { hudState, gunPipper, carrierInfo };'],
  ['model.wingTipLocal(s, _t).applyMatrix4(model.group.matrixWorld);', 'globalThis.__wingTip(s, model.wingTipLocal(s, _t).applyMatrix4(model.group.matrixWorld));'],
] });
globalThis.__wingTip = (s, t) => { hooks.push(['wingTip', s, v3(t)]); return t; };
const { createTomcatPlay } = await game('units/air/tomcatplay.js');
const { TOMCAT, loadout } = await game('units/air/tomcatfm.js');
const { TPARTS } = await game('units/air/tomcatdamage.js');
const { RWR } = await game('units/defence/cm.js');

const DT = 1 / 60;
const opt = v => (v === undefined ? null : v);
const js = o => JSON.parse(JSON.stringify(o, (k, v) => (v === undefined ? null : v)));
const fdState = F => ({ gi: F.gi, ti: F.ti, thr: F.thr, bankCmd: F.bankCmd, nzCmd: F.nzCmd, abOk: F.abOk, gmax: F.gmax, gmin: F.gmin, amax: F.amax, thrRate: F.thrRate, ctl: js(F.ctl) });
const trackSnap = t => ({ u: idOf(t.u), n: t.n, vrel: { ...t.vrel }, range: opt(t.range), az: opt(t.az), el: opt(t.el), brg: opt(t.brg), ship: opt(t.ship), alt: opt(t.alt), name: opt(t.name), hooked: opt(t.hooked), locked: opt(t.locked), seen: opt(t.seen) });
function pstate(P) {
  const A = P.A, D = P.D, cm = P.cm, H = P.__hidden;
  return {
    active: P.active, alive: P.alive, seat: P.seat, view: P.view,
    ejected: P.ejected ? { t: P.ejected.t, done: !!P.ejected.done, seats: P.ejected.seats.map(s => ({ pos: v3(s.pos), vel: v3(s.vel), t: s.t, landed: s.landed, out: s.out })) } : null,
    thr: P.thr, thrSrc: P.thrSrc, lastHw: opt(P.lastHw), kb: { ...P.kb }, ctl: js(P.ctl),
    sweep: js(P.sweep), ap: js(P.ap), ss: js(P.ss), sasCh: [...P.sasCh], dump: P.dump, sas: P.sas,
    hudMode: P.hudMode, hudAuto: P.hudAuto, hsdMode: P.hsdMode, arm: P.arm, wpn: P.wpn, lights: P.lights, pbrake: P.pbrake,
    tracks: P.tracks.map(t => idOf(t.u)), hook: P.hook ? idOf(P.hook.u) : null, lock: P.lock, lockT: P.lockT,
    tgt: P.tgt ? { u: idOf(P.tgt.u), range: P.tgt.range, lock: P.tgt.lock, shoot: P.tgt.shoot, name: P.tgt.name ?? null } : null,
    seek: P.seek ? { u: idOf(P.seek.u), off: P.seek.off, locked: P.seek.locked } : null, seekT: P.seekT,
    gunCd: P.gunCd, firing: P.firing, rwr: js(P.rwr), rwrLaunch: P.rwrLaunch, cautions: [...P.cautions], mcSeen: [...P.mcSeen], masterCaution: P.masterCaution,
    blood: P.blood, red: P.red, gloc: P.gloc, shake: P.shake, kick: P.kick, ejectHold: P.ejectHold, deadT: P.deadT,
    rio: { ...P.rio }, altLow: P.altLow, altTone: opt(P.altTone), wheels: P.wheels, shaker: P.shaker, stallCue: P.stallCue,
    sweepLag: opt(P.sweepLag), agl: opt(P.agl), sbToggle: opt(P.sbToggle), ejectArm: opt(P.ejectArm), bolterT: opt(P.bolterT), rearmT: opt(P.rearmT),
    serviced: opt(P.serviced), boomed: opt(P.boomed),
    lastLoss: P.lastLoss ? { why: P.lastLoss.why, dead: P.lastLoss.dead || '', pos: P.lastLoss.pos, vel: P.lastLoss.vel, att: [P.lastLoss.att.pitch, P.lastLoss.att.roll, P.lastLoss.att.yaw], t: P.lastLoss.t } : null,
    wasGround: H.wasGround, trk: [...H.trk.values()].map(trackSnap), trkN: H.trkN, tidRange: P.cockpit.tidRange, autopilot: !!P.autopilot,
    FD: fdState(P.FD), J: jsnap(A), D: { hp: TPARTS.map(p => D.hp[p.id]), fire: [...D.fire], bottles: [...D.bottles] },
    cm: { flare: cm.flare, chaff: cm.chaff, queue: [...cm.queue], t: cm.t, port: cm.port, lastT: cm.lastT, last: cm.last, armed: cm.armed, rearmT: cm.rearmT },
  };
}

const cases = [];
const BORING = new Set(['fx', 'takeFuel', 'catClear', 'fireJetGun', 'wingTip']);
let curDt = DT;
function flight(name, { dt = DT, secs, every = 8, cap = 150, w, deckOps = false, setup, script, units = () => [], proj = () => [], rwr = () => null }) {
  const host = makeHost({ deckOps }); host.W = world(w); curDt = dt;
  const P = createTomcatPlay(host.ctx);
  P.A.rng = trackedRng(1981);   // the sim's own mulberry32(1981) with a readable state (the same draws)
  const inputs = () => ({ keys: [...host.keys].sort(), ctl: ctlSnap(host.CTL.state), now: clock.ms, world: host.W.desc(), units: host.units.map(unitSnap), proj: host.proj.map(projSnap),
    rwr: { t: RWR.t, threats: RWR.threats.map(o => ({ brg: o.brg, d: o.d, kind: o.kind, locked: !!o.locked })) } });
  const R = recorder(P, ['update', 'key', 'cmd', 'click', 'launch', 'respot', 'stow', 'hurt', 'stoppedOnDeck', 'setSeat', 'shutdown'], pstate, inputs);
  const c = { name, input: { dt }, calls: R.calls }; cases.push(c);
  let upd = 0, nEv = 0, nSampled = 0;
  R.take = call => {
    if (call.fn !== 'update') return true;
    const ev = call.hooks.some(h => !BORING.has(h[0])) || call.drops.length > 0 || P.A.events.length > 0 || call.before.alive !== call.after.alive;
    if (ev) return nEv++ < 400;
    return (upd++ < 3 || upd % every === 0) && nSampled++ < cap;
  };
  RWR.t = 0; RWR.threats = [];
  setup(P, host);
  let t0 = 0;
  for (let t = 0; t < secs; t += dt) {
    const s = script(t, P, host) || {};
    host.keys = new Set(s.keys || []);
    host.CTL.state = { actions: {}, pressed: {}, stick: null, throttle: null, rudder: 0, brakeL: 0, brakeR: 0, hatX: 0, hatY: 0, source: 'NONE', hasPedals: false, ...(s.ctl || {}) };
    host.units = units(t, P, host); host.proj = proj(t, P, host);
    const r = rwr(t, P); if (r) { RWR.t = r.t; RWR.threats = r.threats; } else { RWR.t = 0; RWR.threats = []; }
    clock.ms += dt * 1000;
    for (const [fn, ...a] of s.cmds || []) P[fn](...a);
    P.update(dt, { fire: !!s.fire });
    globalThis.__hudTap?.(name, t, P, host, pstate);   // tomcathud.mjs: what the HUD shows after this frame
    host.W.tick(dt);
    // what P.render does to the model each frame (the layer's effects read the model's last pose)
    if (P.active && P.alive) { P.A.lights = P.lights; P.model.group.position.copy(P.A.pos); P.model.group.quaternion.copy(P.A.q); P.model.animate(P.A, dt, t, false); }
    t0 = t;
    if (P.active && !P.alive && P.deadT < -1) break;
  }
  void t0;
  return P;
}
const on = (t, a, b) => t >= a && t < b;
const at = (t, a) => Math.abs(t - a) < curDt / 2 - 1e-9;   // the frame nearest a
/** a host putting a crew in the jet on the ground or in the air (the fields launch() sets) */
function place(P, o) {
  const A = P.A; A.reset(o.x ?? 0, o.gy ?? 0, o.z ?? 0, o.yaw ?? 0, { running: o.running ?? true, airborne: !!o.airborne, speed: o.speed ?? 0, alt: o.alt ?? 0 });
  P.D.reset(); P.cm.reset(); A.stores = loadout('cap'); A.gun = TOMCAT.GUN_MAX; A.dead = false; A.fuel = o.fuel ?? TOMCAT.FUEL_MAX;
  if (o.running ?? true) for (const e of A.eng) e.stalled = false;
  Object.assign(P, { active: true, alive: true, ejected: null, seat: 0, thr: o.thr ?? 0, thrSrc: 'kb', blood: 0, red: 0, gloc: 0, deadT: 0, ejectHold: 0, hook: null, lock: false, tgt: null, sas: true, hudMode: 'T.O.', hudAuto: true, arm: true, wpn: 'SW' });
  if (!(o.running ?? true)) P.shutdown();
  A.nzMax = A.nzMin = 1; P.mcSeen.clear(); P.serviced = true;
}
/** hostile aircraft ahead: a drone 700 m along the flight path, a gunship to the side that has the jet locked, a ship */
function bandits() {
  let made = null;
  return (t, P) => {
    if (!made) {
      const A = P.A, f = A.vel.clone().normalize();
      made = [unit({ p: A.pos.clone().addScaledVector(f, 700), v: A.vel.clone().multiplyScalar(0.7), type: 'drone', name: 'Shahed' }),
        unit({ p: A.pos.clone().add({ x: 300, y: 40, z: 0 }).addScaledVector(f, 1500), v: null, type: 'gunship', lock: true }),
        unit({ p: A.pos.clone().addScaledVector(f, 2600).setY(2), v: A.vel.clone().multiplyScalar(0).setX(3), type: 'carrier', dims: { L: 200 }, name: 'KRAKEN' }),
        unit({ p: A.pos.clone().add({ x: 0, y: 4500, z: 0 }), type: 'shrike' })];
    }
    for (const u of made) if (u.v) u.p.addScaledVector(u.v, curDt);
    if (t > 50) made[0].dead = true;
    return made;
  };
}
const threats = (t, P) => (t > 2 ? { t: 1, threats: [{ brg: P.A.heading() + 0.5, d: 1800, kind: 'S', locked: false }, { brg: P.A.heading() - 1, d: 3000, kind: 'T', locked: true }, { brg: 0.3, d: 900, kind: 'M', locked: false }] } : null);
const incoming = (t, P) => (t > 6 && t < 9 ? [{ kind: 'aam', side: 2, p: P.A.pos.clone().add({ x: 600, y: 0, z: 0 }), v: { x: -200, y: 0, z: 0 } }, { kind: 'aam', side: 2, p: P.A.pos.clone().add({ x: 600, y: 0, z: 0 }), v: { x: 200, y: 0, z: 0 } }, { kind: 'bomb', side: 2, p: P.A.pos.clone(), v: { x: 0, y: 0, z: 0 } }] : []);

// ------------------------------------------------------------------------------------------------ the flights
// 1. the catapult launch from the moving deck, then the pilot's keys on the climb-out: sweep, trim, AFCS, weapons
{
  let bd = null;
  flight('cat', { secs: 44, w: { kind: 'carrier', yaw: 0.4, speed: 6 }, setup: (P, host) => { host.fleet = 60; P.A.reset(0, 8, 0, 0, { running: true }); P.launch(); },
    units: (t, P) => (t > 16 ? (bd ||= bandits())(t, P) : []), proj: incoming, rwr: threats,
    script: (t, P, host) => {
      host.catClear = !on(t, 0.1, 1.2);
      const k = [];
      if (on(t, 0.2, 2.4)) k.push('ShiftLeft'); if (on(t, 2.4, 2.6)) k.push('PageUp');
      if (on(t, 9, 10)) k.push('KeyS'); if (on(t, 11, 11.6)) k.push('KeyD'); if (on(t, 12, 12.6)) k.push('ArrowLeft');
      if (on(t, 13, 13.4)) k.push('KeyE'); if (on(t, 13.4, 13.8)) k.push('KeyQ'); if (on(t, 14, 14.3)) k.push('ArrowUp');
      if (on(t, 14.5, 15)) k.push('ControlLeft'); if (on(t, 15, 15.6)) k.push('Space');
      if (on(t, 16, 17)) k.push('Quote'); if (on(t, 17, 17.5)) k.push('Semicolon'); if (on(t, 18, 20)) k.push('Minus'); if (on(t, 20.5, 21.5)) k.push('Equal');
      const cmds = [];
      for (const [tt, code] of [[8, 'KeyG'], [8.5, 'KeyL'], [9.5, 'KeyL'], [10, 'Digit0'], [18, 'Minus'], [22, 'Digit0'], [23, 'Backquote'], [26, 'Backquote'], [29, 'Backquote'], [29.5, 'Backquote'],
        [30, 'KeyC'], [30.3, 'KeyC'], [30.6, 'KeyC'], [30.9, 'KeyC'], [31, 'KeyR'], [32, 'KeyB'], [32.5, 'KeyB'], [33, 'KeyR'], [33.5, 'Enter'], [34, 'KeyC'], [34.2, 'KeyR'], [34.5, 'KeyC'], [34.7, 'KeyR'],
        [35, 'Comma'], [35.2, 'KeyR'], [35.4, 'Comma'], [36, 'KeyO'], [36.5, 'KeyO'], [37, 'KeyN'], [37.2, 'KeyU'], [37.4, 'KeyH'], [37.6, 'KeyH'], [38, 'Insert'], [38.3, 'Delete'], [38.6, 'KeyX'], [38.8, 'Semicolon'], [39, 'Digit9'], [39.5, 'Digit9']]) if (at(t, tt)) cmds.push(['key', code]);
      if (at(t, 40)) cmds.push(['click', 'hud:A/G'], ['click', 'hsdmode'], ['click', 'mc']);
      return { keys: k, fire: on(t, 41, 42.5) || on(t, 34.8, 35), cmds };
    } });
}
// 2. the RIO's seat: the AWG-9 (hook, cycle, STT, launch, weapons, TID range) and steering the pilot AI
{
  let bd = null;
  flight('rio', { secs: 40, every: 6, w: { kind: 'flat', g: 0, water: true },
    setup: P => place(P, { airborne: true, alt: 1500, speed: 160, thr: 0.8 }),
    units: (t, P) => (t > 0.5 ? (bd ||= bandits())(t, P) : []),
    script: (t, P) => {
      const k = [], cmds = [];
      if (at(t, 1)) cmds.push(['setSeat', 1]);
      for (const [tt, code] of [[2, 'KeyB'], [3, 'KeyE'], [3.5, 'KeyQ'], [4, 'KeyL'], [5, 'KeyL'], [5.5, 'KeyL'], [6, 'KeyC'], [6.3, 'KeyC'], [6.6, 'KeyR'], [7, 'Enter'], [7.5, 'KeyR'], [8, 'Equal'], [8.3, 'Equal'], [8.6, 'Minus'], [9, 'Comma'], [9.2, 'KeyR'], [9.4, 'Comma'], [9.6, 'KeyG'], [9.8, 'KeyM'], [10, 'Insert'], [10.2, 'Delete']]) if (at(t, tt)) cmds.push(['key', code]);
      if (on(t, 11, 14)) k.push('KeyD'); if (on(t, 14, 16)) k.push('KeyW'); if (on(t, 16, 18)) k.push('ShiftLeft'); if (on(t, 18, 19)) k.push('KeyA', 'KeyS', 'ControlLeft');
      if (at(t, 30)) cmds.push(['setSeat', 0]);
      if (at(t, 31)) cmds.push(['key', 'KeyB'], ['key', 'KeyR']);
      return { keys: k, cmds, fire: on(t, 12, 12.5) };
    } });
}
// 3. a HOTAS flight and the switches: stick, lever, rudder, brakes, buttons, the sweep switch, the hat trim; SAS
//    channels, AFCS, ALT, the sweep handle, fuel dump, both engines off and the airstart, hits and fires
flight('hotas', { secs: 90, w: { kind: 'flat', g: 0, water: true },
  setup: P => place(P, { airborne: true, alt: 2500, speed: 170, thr: 0.8 }),
  script: (t, P) => {
    const k = [], cmds = [];
    if (on(t, 1, 2)) k.push('ShiftRight');
    const thr = t < 3 ? 0.8 : t < 4 ? 0.8 + (t - 3) * 0.2 : t < 40 ? 1 : 0.85;
    const pr = {}; for (const [tt, b] of [[5, 'gear'], [5.5, 'gear'], [6, 'flaps'], [6.5, 'flaps'], [7, 'hook'], [7.5, 'missile'], [8, 'pickle'], [8.5, 'bomb'], [9, 'flare'], [9.5, 'chaff'], [10, 'view'], [10.5, 'sweepauto']]) if (at(t, tt)) pr[b] = true;
    const ctl = { throttle: on(t, 2.5, 2.7) ? null : thr, stick: on(t, 11, 18) ? { x: 0.3 * Math.sin(t), y: -0.1 + 0.15 * Math.cos(t * 0.7) } : on(t, 18, 19) ? { x: 0.0005, y: undefined } : { x: 0, y: 0 },
      rudder: on(t, 12, 14) ? 0.4 * Math.sin(t * 2) : 0, brakeL: on(t, 14, 15) ? 0.6 : 0, brakeR: on(t, 14.5, 15.5) ? 0.8 : 0, hatY: on(t, 15, 16) ? 1 : on(t, 16, 17) ? -1 : 0,
      actions: { airbrake: on(t, 17, 18), wheelbrake: on(t, 18, 18.5), fire: on(t, 19, 19.5), sweepaft: on(t, 20, 21), sweepfwd: on(t, 21, 22), lookhat: on(t, 15, 16.5) ? false : undefined }, pressed: pr, source: 'T.FLIGHT HOTAS 4', hasPedals: true };
    for (const [tt, id] of [[23, 'sasP'], [23.5, 'afcs'], [24, 'sasP'], [24.5, 'sas'], [25, 'sas'], [25.5, 'sasR'], [25.7, 'sasY'], [26, 'sas'], [26.2, 'sas'], [27, 'afcs'], [29, 'alt'], [31, 'alt'], [32, 'afcs'],
      [33, 'emerFwd'], [33.5, 'emer'], [34, 'emerAft'], [34.5, 'emerAft'], [35, 'emerFwd'], [35.5, 'sweepAuto'], [36, 'dump'], [40, 'dump'], [40.5, 'jett'], [40.7, 'jett'], [41, 'mc'], [41.2, 'pbrake'], [41.4, 'pbrake'],
      [41.6, 'canopy'], [41.8, 'lights'], [42, 'eject'], [42.2, 'fireL'], [42.4, 'hud:CRUISE'], [42.6, 'cas'],
      [43, 'engines'], [44, 'crankR'], [44.2, 'thrR'], [44.4, 'genR'], [44.6, 'genR'], [45, 'engines'], [45.2, 'engines'], [45.4, 'engines']]) if (at(t, tt)) cmds.push(['cmd', id]);
    for (const [tt, amt, why] of [[80, 0.3, 'FLAK'], [80.5, 0.5, 'CANNON'], [81, 0.6, 'MISSILE'], [81.5, 0.9, 'SAM'], [82, 0.7, 'AAA']]) if (at(t, tt)) cmds.push(['hurt', amt, why]);
    if (at(t, 82.4)) { P.D.fire = [true, true]; P.cm.flare = 1; }
    if (at(t, 82.45)) cmds.push(['key', 'Insert'], ['key', 'Insert']);
    if (at(t, 82.5)) cmds.push(['cmd', 'fireL'], ['cmd', 'fireR'], ['cmd', 'fireL'], ['cmd', 'fireR']);
    if (at(t, 83)) cmds.push(['hurt', 3, 'FLAK']);
    return { keys: k, ctl, cmds, fire: false };
  } });
// 4. a cold jet on the deck: the start on the switches with the air cart (by hand, then the one-key start), a wet
//    start, the crew climbing out (shutdown)
flight('deckstart', { secs: 150, every: 12, w: { kind: 'carrier', yaw: 0, speed: 0 },
  setup: P => { place(P, { gy: 8, z: 10, running: false }); },
  script: (t, P) => {
    const cmds = [];
    for (const [tt, id] of [[1, 'thrR'], [1.5, 'crankR'], [2, 'thrR'], [30, 'crankL'], [60, 'engines'], [62, 'engines'], [63, 'engines'], [64, 'engines'], [100, 'pbrake'], [101, 'canopy'], [102, 'canopy']]) if (at(t, tt)) cmds.push(['cmd', id]);
    if (at(t, 140)) cmds.push(['shutdown']);
    if (at(t, 141)) cmds.push(['cmd', 'engines']);
    return { cmds, keys: on(t, 110, 111) ? ['Period'] : [] };
  } });
// 5. G-LOC and red-out; vapour; the sonic boom
flight('gloc', { secs: 26, w: { kind: 'flat', g: 0, water: true },
  setup: P => place(P, { airborne: true, alt: 3000, speed: 165, thr: 1 }),
  script: t => ({ keys: [...(on(t, 0.5, 9) ? ['KeyS'] : []), ...(on(t, 15, 19) ? ['ArrowUp'] : []), ...(on(t, 0, 25) ? ['Space'] : [])] }) });
// 6. stab aug off and an overstress to break-up
flight('overstress', { secs: 20, w: { kind: 'flat', g: 0, water: false },
  setup: P => place(P, { airborne: true, alt: 1500, speed: 220, thr: 1 }),
  script: t => ({ cmds: at(t, 0.5) ? [['cmd', 'sas']] : [], ctl: on(t, 1, 20) ? { stick: { x: 0, y: 1 } } : {} }) });
// 7. the compressor stall: deep AoA at full power, then the recovery (throttles idle, nose down)
flight('compstall', { secs: 40, every: 6, w: { kind: 'flat', g: 0, water: true },
  setup: P => { place(P, { airborne: true, alt: 3000, speed: 90, thr: 1 }); P.A.stallRisk = 4; },
  script: t => ({ ctl: on(t, 0, 14) ? { stick: { x: 0, y: 1 }, throttle: 1 } : { stick: { x: 0, y: -0.3 }, throttle: 0 } }) });
// 8. the arrested landing (tomcatbench's scripted pilot as P.autopilot), service, respot; a bolter
function lso(W, bolter = false) {
  const aimZ = 41 - TOMCAT.HOOK_TIP[2], gs = 3.5 * Math.PI / 180, aoa = 10.5 * Math.PI / 180; let thrI = 0.55, trapped = false, fd = null;
  const clamp = (v, a, b) => Math.min(b, Math.max(a, v));
  return (L, dt, c) => {
    const set = o => { c.pitch = o.pitch ?? 0; c.roll = o.roll ?? 0; c.yaw = 0; c.throttle[0] = c.throttle[1] = o.thr ?? 0; c.brakeL = o.brakeL ?? 0; c.brakeR = o.brakeR ?? 0; return c; };
    fd ||= P_FD(L);
    if (L.wire) trapped = true;
    if (trapped) return set({ thr: L.wire && L.wire.held === 0 ? 0.8 : 0, brakeL: L.wire ? 0 : 1, brakeR: L.wire ? 0 : 1 });
    if (L.onGround) return set(bolter ? { thr: 1, pitch: 0.7 } : { thr: 0.8 });
    const [lx, lz] = W.loc(L.pos.x, L.pos.z), R = lz - aimZ, yDes = 8 + 2.4 + Math.tan(gs) * Math.max(0, R);
    const vyDes = -Math.tan(gs) * 28 + 0.25 * (yDes - L.pos.y), aerr = L.alpha - aoa;
    thrI = clamp(thrI + aerr * 0.8 * dt, 0, 0.79);
    return set({ thr: clamp(thrI + aerr * 3, 0, 1), pitch: fd.pitchFor(Math.cos(L.attitude().pitch) + 0.12 * (vyDes - L.vel.y), dt), roll: clamp((-(lx + 5) * 0.01 - L.vel.x * 0.04 - L.attitude().roll) * 1.5 - L.w.x * 0.2, -1, 1) });
  };
}
const { createFD } = await game('units/air/fd.js');
const P_FD = A => createFD(A, { gmax: 9 });
function final(P, host, bolter = false) {
  const A = P.A; place(P, { airborne: true, alt: 0, fuel: 2500 });
  A.landX = -5; A.gear = A.gearCmd = 1; A.flapSel = 2; A.surf.flap = 1; A.hook = A.hookCmd = 1; A.stores = loadout('cap').slice(0, 2); A.sweep = 20; A.gun = 400;
  const aimZ = 41 - TOMCAT.HOOK_TIP[2], gs = 3.5 * Math.PI / 180, dist = 450;
  A.pos.set(-5, 8 + 2.4 + Math.tan(gs) * dist, aimZ + dist); A.vel.set(0, -Math.tan(gs) * 28, -34); for (const e of A.eng) e.n = 0.85;
  P.D.hp.hyd = 0.6; P.cm.flare = 27; P.autopilot = lso(host.W, bolter); P.thr = 0.6;
}
flight('trap', { secs: 75, every: 10, w: { kind: 'carrier', yaw: 0, speed: 6 },
  setup: (P, host) => { host.fleet = 40; final(P, host); },
  script: (t, P) => {
    const cmds = [];
    if (at(t, 30)) cmds.push(['stoppedOnDeck']);
    if (at(t, 65)) { P.autopilot = null; cmds.push(['respot'], ['stoppedOnDeck']); }
    if (at(t, 66)) cmds.push(['key', 'KeyH']);
    return { cmds, keys: on(t, 67, 68) ? ['KeyZ'] : [] };
  } });
flight('bolter', { secs: 30, w: { kind: 'carrier', yaw: 0, speed: 6 }, setup: (P, host) => { final(P, host, true); P.D.hp.hook = 0; }, script: () => ({}) });
// 9. terrain over a ramp (ALT LOW, WHEELS, the shaker), fuel (bingo, low, flame-out, dump), a hard landing, crashes
flight('terrain', { secs: 22, every: 4, w: { kind: 'ramp', z0: -1500, k: 0.35, top: 900 },
  setup: P => { place(P, { airborne: true, alt: 120, speed: 120, thr: 0.8 }); P.A.gearCmd = 0; },
  script: t => ({ keys: on(t, 14, 22) ? ['KeyS'] : on(t, 4, 5) ? ['KeyW'] : [] }) });
flight('fuel', { secs: 50, every: 6, w: { kind: 'flat', g: 0, water: true },
  setup: P => { place(P, { airborne: true, alt: 900, speed: 140, thr: 1, fuel: 2200 }); },
  script: t => ({ keys: on(t, 0, 50) ? ['Space'] : [], cmds: at(t, 1) ? [['cmd', 'dump']] : [] }) });
flight('hardland', { secs: 6, every: 2, w: { kind: 'flat', g: 0, water: false },
  setup: P => { place(P, { airborne: true, alt: 4, speed: 70, thr: 0.2 }); P.A.gear = P.A.gearCmd = 1; P.A.vel.y = -9; },
  script: () => ({}) });
flight('crash', { secs: 12, every: 3, w: { kind: 'flat', g: 0, water: false },
  setup: P => place(P, { airborne: true, alt: 150, speed: 150, thr: 0.8 }), script: t => ({ keys: on(t, 0, 8) ? ['KeyW'] : [] }) });
flight('ditch', { secs: 12, every: 3, w: { kind: 'flat', g: 0, water: true },
  setup: P => place(P, { airborne: true, alt: 150, speed: 150, thr: 0.8 }), script: t => ({ keys: on(t, 0, 8) ? ['KeyW'] : [] }) });
// 10. ejection: both seats, the RIO first, over the sea (Backspace held) and over land (the handle twice, from the RIO's seat)
flight('eject-sea', { secs: 50, every: 15, w: { kind: 'flat', g: 0, water: true },
  setup: P => place(P, { airborne: true, alt: 140, speed: 140, thr: 0.8 }), script: t => ({ keys: on(t, 1, 3) ? ['Backspace'] : [] }) });
flight('eject-land', { secs: 50, every: 15, w: { kind: 'flat', g: 30, water: false },
  setup: P => place(P, { gy: 30, airborne: true, alt: 120, speed: 140, thr: 0.8 }),
  script: t => ({ cmds: at(t, 0.5) ? [['setSeat', 1]] : at(t, 1) || at(t, 1.5) ? [['cmd', 'eject']] : [], ctl: on(t, 0.2, 0.5) ? { actions: { eject: true } } : {} }) });
// 11. deck ops: spotted, bumped, the cat; stow
flight('deckops', { secs: 6, every: 4, deckOps: true, w: { kind: 'carrier', yaw: -0.2, speed: 5 },
  setup: (P, host) => { P.A.reset(0, 8, 0, 0, { running: false }); host.deckSpot = 'spot'; P.launch(); host.deckSpot = 'bump'; },
  script: (t, P, host) => {
    const cmds = [];
    if (at(t, 1)) { P.A.eng[0].run = false; cmds.push(['respot']); }
    if (at(t, 2)) { host.deckSpot = 'cat'; cmds.push(['respot']); }
    if (at(t, 3)) { host.deckSpot = ''; cmds.push(['respot'], ['launch']); }
    if (at(t, 5)) cmds.push(['stow']);
    return { cmds, keys: on(t, 0, 3) ? ['ShiftLeft'] : [] };
  } });
// 12. frame times
for (const dt of [1 / 30, 1 / 144, 0.1]) {
  flight(`dt-${dt.toFixed(4)}`, { dt, secs: 8, every: 3, w: { kind: 'flat', g: 0, water: true },
    setup: P => place(P, { airborne: true, alt: 800, speed: 150, thr: 0.6 }),
    script: t => ({ keys: [...(on(t, 0.5, 2) ? ['KeyD', 'KeyS', 'Equal'] : []), ...(on(t, 2, 3) ? ['Space', 'Quote'] : [])], fire: on(t, 3, 4) }) });
}

// tomcathud.mjs imports this file to fly the same flights (with its tap) and adds its own: no golden is written then
export { flight, place, bandits, pstate, on, at };
if (!globalThis.__hudTap) {
  let n = 0; const byFn = {};
  for (const c of cases) for (const k of c.calls) { n++; byFn[k.fn] = (byFn[k.fn] || 0) + 1; }
  console.error(`tomcatplay: ${cases.length} flights, ${n} recorded calls (${Object.entries(byFn).map(([k, v]) => `${k} ${v}`).join(', ')})`);
  report(writeGolden('air/tomcatplay.json', { module: 'tomcatplay', seed: 0x5eed, cases }));
}
