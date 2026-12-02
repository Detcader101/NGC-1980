#!/usr/bin/env node
// Golden traces for the C-130H as a base craft: game/js/units/air/basecraft.js `createC130Sortie` (all but the camera,
// the model's pose, the flight deck's drawing, the sound, the damage view and the HUD strings). Rust side:
// native/crates/ngc-air/src/base/c130sortie.rs, test native/crates/ngc-air/tests/c130sortie_golden.rs.
//
//   node tools/golden/air/c130sortie.mjs
//
// The real craft under Node (its model and flight deck build on _support/dom.mjs's stub document) on the real air base
// (world.js AIRBASE, terrainH = rawH). main.js's ctx is recorded hooks (say, feed, fx.explode, the sounds the rules
// trigger, onUnitLost, onSortieEnd, autoNext); Math.random is a recorded mulberry32 (the damage model's dice); the
// keys and the HOTAS state are inputs. Every call of the craft's API from outside (update, idle, key, click, hurt,
// spawnAt, parkAt, lineUp, enter, exit, handIn, canExit, exitSpots, bounds) is wrapped: kept when it calls a hook,
// draws a die or changes the craft's mode, and every 60th otherwise; the record holds the craft's whole state before
// and after (the sim, the damage model, the closure: controls, keyboard smoothing, brakes, the engineer, the sortie).
// Flights: the engineer's cold start, the line-up, a keyboard take-off, the hands-off hold, HOLD on and off by the
// stick, HOME to a landing and the hand-in after shutdown; hot on the ramp and left there (towed in); a quick start on
// the runway and left in the air (the crew flies her home); a HOTAS flight (lever, stick, rudder, toe and wheel
// brakes, reverse); hits by point and by weight, the fire handles and every switch, shot down and the next unit; the
// base's buildings (stopped, and hit at speed); a ditching and a crash; a field landing left to the crew (the crew's
// take-off); every key on the ground and in the air.
import './_support/dom.mjs';
import { useThree, game, writeGolden, report } from '../lib.mjs';
import { trackedRng } from './_support/airframe.mjs';
import { instrument } from './_support/instrument.mjs';
import { snapC130 } from './_support/snaps.mjs';

useThree();
instrument({ 'units/air/basecraft.js': [['  return D;\n}\n\n// which runway end', '  D.__c = () => ({ ctl, kb, parkBrake, crewStart, crewT, mcReset, t, lastC, deadT, dmg });\n  return D;\n}\n\n// which runway end']] });
globalThis.location ||= { search: '' };
const W = await game('world.js');
const THREE = await import('three');
const { createC130Sortie } = await game('units/air/basecraft.js');
const { createCraftHost } = await game('craft.js');
const { C130_PARTS } = await game('units/air/c130damage.js');
const AB = W.AIRBASE;
const js = o => JSON.parse(JSON.stringify(o, (k, v) => (v === undefined ? null : v)));

// ------------------------------------------------------------------------------------------------ dice, hooks
const rng = trackedRng(0xc130);
const draws = [];
Math.random = () => { const r = rng(); draws.push(r); return r; };
const hooks = [];
const rec = (...a) => hooks.push(a);
const noop = () => {};
const SFX = ['alarm', 'boom', 'hit', 'blip'];
const sfx = new Proxy({}, { get: (t, k) => (k === 'ctx' ? null : SFX.includes(k) ? (...a) => rec('sfx', k, a.filter(x => typeof x === 'number')) : noop) });
const fx = { explode: (x, y, z, s, q) => rec('fx', 'explode', [x, y, z, s, q.fire, q.oil ? 1 : 0, q.debris, q.color, q.crater]) };
const keys = new Set(), CTL = { state: { actions: {}, pressed: {} } };
let hw = false;
const G = { state: 'play', bench: false };
const Z = { pos: new THREE.Vector3(), vel: new THREE.Vector3(), facing: new THREE.Vector2() };

// ------------------------------------------------------------------------------------------------ state, recorder
const v3 = v => [v.x, v.y, v.z];
function negz(A) {
  const out = [];
  for (const [k, v] of [['pos', A.pos], ['vel', A.vel], ['w', A.w]]) for (const c of ['x', 'y', 'z']) if (Object.is(v[c], -0)) out.push(`${k}.${c}`);
  for (const c of ['x', 'y', 'z', 'w']) if (Object.is(A.q[c], -0)) out.push(`q.${c}`);
  return out;
}
const dState = D => ({
  hp: C130_PARTS.map(p => D.hp[p.id]), fire: [...D.fire], fireT: [...D.fireT], bottles: D.bottles, oilQ: [...D.oilQ], oilLeak: [...D.oilLeak],
  hydP: [D.hydP.util, D.hydP.boost, D.hydP.aux], hydQ: [D.hydQ.util, D.hydQ.boost, D.hydQ.aux], gen: [...D.gen], leak: D.leak, leakL: D.leakL ?? null, leakR: D.leakR ?? null,
  crew: [...D.crew], events: js(D.events), lit: [...D.lit], mods: js(D.mods), apOk: D.apOk, last: D.C.last ?? null,
});
const ctlOf = c => ({ pitch: c.pitch, roll: c.roll, yaw: c.yaw, lever: c.lever ? [...c.lever] : null, throttle: c.throttle ? [...c.throttle] : null, brakeL: c.brakeL ?? null, brakeR: c.brakeR ?? null,
  tiller: c.tiller ?? null, trimRate: c.trimRate ?? null });
function state(D) {
  const c = D.__c(), S = D.S;
  return {
    S: { ...snapC130(S), negz: negz(S) },
    gauges: S.eng.map(e => ({ firePulled: e.firePulled ?? null, oilK: e.oilK ?? null, oilHot: e.oilHot ?? null, oilQf: e.oilQf ?? null })), hydGauge: js(S.hydGauge ?? null),
    dmg: dState(c.dmg),
    out: D.out, parked: D.parked, crew: D.crew, hp: D.hp, lastHw: D.lastHw ?? null, view: D.view, sortie: { ...D.sortie },
    ap: D.ap ? (D.ap.mode === 'home' ? { mode: 'home', end: D.ap.end ? AB.ends.indexOf(D.ap.end) : -1, final: !!D.ap.final, flare: !!D.ap.flare, rollout: !!D.ap.rollout } : { mode: 'hold', track: D.ap.track, alt: D.ap.alt, kias: D.ap.kias }) : null,
    ctl: ctlOf(c.ctl), kb: js(c.kb), parkBrake: c.parkBrake, crewStart: c.crewStart, crewT: c.crewT, mcReset: c.mcReset, t: c.t, lastC: ctlOf(c.lastC), deadT: c.deadT,
  };
}
const hotasSnap = s => { const o = {}; for (const k of ['throttle', 'rudder', 'brakeL', 'brakeR']) if (s[k] !== undefined) o[k] = s[k]; if (s.stick !== undefined) o.stick = s.stick === null ? null : { x: s.stick.x ?? null, y: s.stick.y ?? null }; o.wheelbrake = !!(s.actions && s.actions.wheelbrake); return o; };
const modeOf = s => JSON.stringify([s.out, s.crew, s.ap && s.ap.mode, s.ap && s.ap.final, s.ap && s.ap.flare, s.ap && s.ap.rollout, s.crewStart, s.parkBrake, s.sortie.airborne, s.sortie.done, s.S.onGround, s.S.dead]);
const FNS = ['update', 'idle', 'key', 'click', 'hurt', 'spawnAt', 'parkAt', 'lineUp', 'enter', 'exit', 'handIn', 'canExit', 'exitSpots', 'bounds'];
const cases = [];
function rig(name, { every = 60, cap = 420 } = {}) {
  keys.clear(); hw = false; CTL.state = { actions: {}, pressed: {} }; G.bench = false;
  const crafts = createCraftHost({ G, Z });
  const heli = crafts.register({ id: 'heli', present: () => true });
  const ctx = { scene: { add: noop }, war: {}, G, Z, CTL, keyDown: (...c) => c.some(k => keys.has(k)), hwOn: () => hw, say: (t, s) => rec('say', t, s), feed: (t, k) => rec('feed', t, k ?? ''),
    sfx, fx, crafts, head: { yaw: 0, pitch: 0 }, AIRBASE: AB, terrainH: W.rawH, camZ: () => null, hover: () => null, view: { locked: () => false },
    onUnitLost: (id, why, mine) => rec('onUnitLost', id, why, !!mine), onSortieEnd: (d, mine) => rec('onSortieEnd', d.id, !!mine), autoNext: () => rec('autoNext') };
  const D = createC130Sortie(ctx); crafts.register(D);
  const c = { name, input: {}, calls: [] }; cases.push(c);
  let depth = 0, n = 0;
  for (const fn of FNS) {
    const f = D[fn];
    D[fn] = (...args) => {
      if (depth > 0) return f(...args);
      hooks.length = 0; draws.length = 0;
      const before = state(D), mine = crafts.active === D;
      const inp = { keys: [...keys], hotas: hw ? hotasSnap(CTL.state) : null, bench: !!G.bench };
      depth++; let ret; try { ret = f(...args); } finally { depth--; }
      const after = state(D);
      const keep = !['update', 'idle'].includes(fn) || hooks.some(h => !(h[0] === 'sfx' && h[1] === 'alarm')) || draws.length || modeOf(before) !== modeOf(after) || n++ % every === 0;
      if (keep && c.calls.length < cap) {
        const a = args.map(x => (x === undefined ? null : x && x.id === 'heli' ? 'heli' : x === D ? 'self' : x && x.isVector3 ? v3(x) : x));
        c.calls.push({ fn, args: js(a), mine, in: inp, before, after, hooks: js(hooks), draws: [...draws], ret: js(ret === undefined ? null : ret && ret.def ? { ...ret, def: undefined } : ret) });
      }
      return ret;
    };
  }
  const fly = (secs, dt = 1 / 60, each = null) => { for (let t = 0; t < secs; t += dt) { if (each && each(t) === false) break; D.update(dt, null); } };
  const idle = (secs, dt = 1 / 60, each = null) => { for (let t = 0; t < secs; t += dt) { if (each && each(t) === false) break; D.idle(dt); } };
  return { D, S: D.S, crafts, heli, fly, idle };
}
const press = (D, code, shift = false) => D.key(code, { shiftKey: shift });
const hold = (ks, f) => { for (const k of ks) keys.add(k); f(); for (const k of ks) keys.delete(k); };
const gs = S => Math.hypot(S.vel.x, S.vel.z);
// a keyboard take-off: full power, the yoke back at 105 KIAS until she flies, then hands off (the hold climbs on)
const takeoff = (S, fly, agl) => { hold(['ShiftLeft'], () => fly(3)); fly(90, 1 / 60, () => { if (S.onGround && S.kias > 105) keys.add('KeyS'); if (!S.onGround) keys.delete('KeyS'); if (!S.onGround && S.pos.y - AB.E > agl) return false; }); keys.delete('KeyS'); };

// ------------------------------------------------------------------------------------------------ the flights
{ // A: the engineer's cold start, the line-up, a keyboard take-off and climb, HOLD, HOME, shutdown, the hand-in
  const { D, S, crafts, fly } = rig('cold start to the hand-in', { every: 120, cap: 600 });
  D.spawnAt(AB.spot('c130', 'ramp'), 'cold'); crafts.setActive('c130'); D.enter(0, 'command');
  press(D, 'KeyK'); fly(45);
  press(D, 'KeyB'); hold(['ShiftLeft'], () => fly(0.6)); hold(['Period'], () => fly(1.5)); fly(1);
  hold(['ControlLeft'], () => fly(1)); hold(['Space'], () => fly(3));
  press(D, 'KeyL', true);
  takeoff(S, fly, 30); fly(25); press(D, 'KeyG'); fly(15); press(D, 'KeyZ'); fly(10);
  press(D, 'KeyH'); fly(15); hold(['KeyD'], () => fly(1)); fly(5); hold(['KeyE', 'BracketRight'], () => fly(1)); hold(['BracketLeft'], () => fly(0.5));
  press(D, 'KeyH'); fly(5); press(D, 'KeyH'); fly(3);
  press(D, 'KeyN'); fly(700, 1 / 60, () => (D.ap && D.ap.rollout && gs(S) < 0.3 ? false : undefined));
  fly(3); press(D, 'KeyB'); press(D, 'KeyK'); fly(25);
  press(D, 'KeyO'); D.handIn();
}
{ // B: hot on the ramp, the player leaves on the pavement: towed in
  const { D, crafts, heli, fly, idle } = rig('hot on the ramp, left there');
  D.spawnAt(AB.spot('c130', 'ramp'), 'hot'); crafts.setActive('c130'); D.enter(0, 'command'); fly(2);
  D.canExit(); D.exitSpots(); D.bounds(); D.exit(D); D.exit(heli); crafts.setActive('heli'); idle(1); idle(1); D.handIn(); D.exit(heli);
}
{ // C: on the runway, quick start, left in the air: the crew flies her home
  const { D, S, crafts, heli, fly, idle } = rig('quick start, left in the air', { every: 90 });
  D.spawnAt(AB.spot('c130', 'ramp'), 'runway'); D.lineUp(); crafts.setActive('c130'); D.enter(0, 'command');
  press(D, 'KeyK', true); takeoff(S, fly, 120); D.canExit(); D.exit(heli); crafts.setActive('heli');
  idle(800, 1 / 60, () => (D.present() ? undefined : false));
}
{ // D: a HOTAS flight
  const { D, S, crafts, fly } = rig('the HOTAS', { every: 90 });
  D.spawnAt(AB.spot('c130', 'ramp'), 'hot'); D.lineUp(); crafts.setActive('c130'); D.enter(0, 'command');
  hw = true; CTL.state = { throttle: 0.1, stick: { x: 0, y: 0 }, rudder: 0, brakeL: 0.6, actions: { wheelbrake: true }, pressed: {} }; fly(1);
  CTL.state.actions.wheelbrake = false; CTL.state.brakeL = 0; CTL.state.throttle = 1; fly(2); CTL.state.rudder = 0.3; fly(1); CTL.state.rudder = 0.01;
  fly(60, 1 / 60, () => { CTL.state.stick.y = S.onGround ? (S.kias > 105 ? 0.3 : 0) : 0.08; if (!S.onGround && S.pos.y - AB.E > 60) return false; });
  CTL.state.stick = { x: 0.3, y: 0.01 }; fly(4); CTL.state.stick = { x: 0, y: 0 }; CTL.state.throttle = 0.5; fly(20); CTL.state.stick = { x: undefined, y: 0.05 }; fly(1);
  CTL.state.stick = null; fly(1); CTL.state.throttle = 0.505; fly(1);
  press(D, 'KeyN'); fly(600, 1 / 60, () => (D.ap && D.ap.rollout && gs(S) < 2 ? false : undefined));
  press(D, 'KeyH', true); D.ap = null; hold(['KeyR'], () => fly(2)); fly(2);
}
{ // E: hits, the fire handles and every switch, shot down
  const { D, S, crafts, fly } = rig('hits and switches');
  D.spawnAt(AB.spot('c130', 'ramp'), 'runway'); D.lineUp(); crafts.setActive('c130'); D.enter(0, 'command'); press(D, 'KeyK', true);
  takeoff(S, fly, 150); press(D, 'KeyH');
  const at = l => S.pos.clone().add(new THREE.Vector3(...l).applyQuaternion(S.q));
  D.hurt(2, 'FLAK', at([-9.7, 1.3, -1])); fly(2); D.hurt(1.5, '', at([4.84, 1.3, 0])); fly(2); D.hurt(1, 'GUNS', null); D.hurt(1, 'GUNS', at([0, 0, 60]));
  D.hurt(1, 'GUNS', { x: NaN, y: 0, z: 0 }); fly(10);
  for (let k = 0; k < 4; k++) D.click('fire' + k); fly(1); D.click('fire0'); D.click('fire0');
  D.click('cond1'); D.click('cond1'); D.click('cond1'); D.click('cond1'); D.click('cond2', true); D.click('start2'); fly(2);
  for (const id of ['gear', 'gear', 'flap', 'flap', 'flap', 'ap', 'apAlt', 'af', 'bat', 'bat', 'gtc', 'bleed', 'doorL', 'doorR', 'ramp', 'ramp', 'mc', 'nothing']) D.click(id, false);
  fly(5); G.bench = true; D.hurt(5, 'BENCH'); G.bench = false;
  for (let i = 0; i < 12 && D.present(); i++) { D.hurt(2.5, 'SAM', null); fly(0.5); }
  fly(4); crafts.setActive('heli'); fly(1); D.hurt(1, 'LATE'); D.handIn();
}
{ // F: the base's buildings: stopped by one, then hit at speed
  for (const [label, v0, lever] of [['stopped by a building', 524, 0.4], ['hit a building at speed', 330, 1]]) {
    const { D, S, crafts, fly } = rig(label);
    const [x, z] = AB.toW(-150, v0); D.spawnAt({ x, y: AB.E, z, yaw: AB.yawOf(0, 1) }, 'hot'); crafts.setActive('c130'); D.enter(0, 'foot');
    press(D, 'KeyB'); hw = true; CTL.state = { throttle: 0, stick: { x: 0, y: 0 }, actions: {}, pressed: {} }; fly(0.1); CTL.state.throttle = lever;
    fly(60, 1 / 60, () => (D.present() ? undefined : false)); fly(1);
  }
}
{ // G: a ditching and a crash
  let sea = null;
  for (let r = 3000; r < 40000 && !sea; r += 500) for (let a = 0; a < 6.283 && !sea; a += 0.2) { const x = AB.x + Math.cos(a) * r, z = AB.z + Math.sin(a) * r; if (W.rawH(x, z) < -20) sea = [x, z]; }
  for (const [label, wet] of [['ditched', true], ['crashed', false]]) {
    const { D, S, crafts, fly } = rig(label);
    D.spawnAt(AB.spot('c130', 'ramp'), 'hot'); crafts.setActive('c130');
    const [x, z] = wet ? sea : AB.toW(1200, 900), gy = Math.max(W.rawH(x, z), 0);
    S.reset(new THREE.Vector3(x, gy + 80, z), 0.4, 80, { flap: 0, gear: 0, lever: 60 }); press(D, 'KeyB');
    fly(60, 1 / 60, () => { keys.add('KeyW'); return D.present() ? undefined : false; }); keys.clear(); fly(4);
  }
}
{ // H: the keys
  const { D, S, crafts, heli, fly } = rig('the keys');
  D.spawnAt(AB.spot('c130', 'ramp'), 'hot'); crafts.setActive('c130'); D.enter(0, 'command'); fly(1);
  for (const [k, sh] of [['KeyG', false], ['KeyG', false], ['KeyG', false], ['KeyH', false], ['KeyO', false], ['KeyV', false], ['KeyV', false], ['KeyF', false], ['KeyI', false], ['KeyU', false],
    ['KeyT', false], ['KeyC', false], ['Digit1', false], ['Digit1', true], ['KeyQ', false], ['KeyZ', false], ['KeyZ', false], ['KeyX', false], ['KeyX', false], ['KeyX', false], ['KeyX', false],
    ['KeyB', false], ['KeyB', false], ['KeyN', false], ['KeyH', true], ['KeyK', false]]) press(D, k, sh);
  fly(3); press(D, 'KeyK'); fly(3); press(D, 'KeyK', true); D.ap = null;
  S.vel.set(3, 0, 0); press(D, 'KeyL', true); D.canExit(); S.vel.set(0, 0, 0);
  const [x, z] = AB.toW(0, 300); D.spawnAt({ x, y: AB.E, z, yaw: 0 }, 'hot'); press(D, 'KeyL', true); press(D, 'KeyO');
  D.enter(1, 'foot'); D.exitSpots(); D.bounds(); D.parkAt(AB.spot('c130', 'park')); D.enter(0, 'swap'); D.handIn(); D.bounds(); press(D, 'KeyO');
  D.spawnAt(AB.spot('c130', 'ramp'), 'hot'); D.lineUp(); press(D, 'KeyK', true);
  takeoff(S, fly, 80); press(D, 'KeyK'); press(D, 'KeyG'); press(D, 'KeyG'); press(D, 'KeyH'); press(D, 'KeyH'); press(D, 'KeyL', true); press(D, 'KeyO'); press(D, 'KeyK', true);
  D.canExit(); D.bounds(); D.exitSpots(); fly(2); hold(['KeyA', 'KeyQ'], () => fly(1)); fly(2);
}
{ // I: a field landing left to the crew: the crew's take-off, then home
  const { D, crafts, heli, idle } = rig('a field landing left to the crew', { every: 120 });
  const [x, z] = AB.toW(-1500, -150); D.spawnAt({ x, y: Math.max(W.rawH(x, z), 0), z, yaw: AB.yawOf(1, 0) }, 'hot'); crafts.setActive('c130'); D.enter(0, 'command');
  D.exit(heli); crafts.setActive('heli');
  idle(900, 1 / 60, () => (D.present() ? undefined : false));
}
for (const c of cases) console.error(`  ${c.name}: ${c.calls.length} calls`);
report([writeGolden('air/c130sortie.json', { module: 'units/air/basecraft.js createC130Sortie', seed: 0xc130, cases })]);
