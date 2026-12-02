#!/usr/bin/env node
// Golden for game/js/units/wheeled/wheeledcraft.js (createWheeledCraft: the wheeled vehicle as the player's craft) and
// cabin.js's switches: the real craft over key scripts on the ground host's stub world 'interior'
// (_support/groundworld.mjs) with the stub WORLD of wheeledenv.mjs (_support/wworld.mjs): an M151A2 on the road
// (start, drive, steer, brake, reverse, the gearbox modes, the switches, the views and the mouse, the gunner's M60,
// getting out, sleeping, bullets and blasts, a flat and the spare, a fire and the extinguisher, a wreck), an M35A2 on
// the ALBATROSS sailing and turning (asleep and carried, started cold, driven on the deck, the ring mount's M2, the
// benches), an M151A2 driven into a parked jeep (impacts, the push), a Land Rover driven into the sea (4x4, low range,
// wading, drowned), a Beetle on a gamepad, a HOTAS and a racing wheel.
//
// Every call from outside (frame = V.update + the cabin's per-frame part of V.render + V.camera + V.hud; idle; enter,
// exit, setSeat, key, click, look, spawnAt, canExit, exitSpots, aimAt, hurt, damage, afterWar) is one record with the
// craft's whole state before (omitted when it is the previous record's `after`) and after, what the host answered
// (held keys, CTL.state, the racing wheel's reading, the ship's pose, crafts.active, the hovered switch), every host
// call in order (`hooks`), every Math.random draw (`draws`) and the return value. The Rust test loads each `before`
// and replays ONE call. Rust side: native/crates/ngc-ground/src/play/wheeledplay.rs, test tests/wheeledplay_golden.rs.
//   node tools/golden/ground/wheeledplay.mjs
import '../air/_support/dom.mjs';
import { game, writeGolden, report, sampler, useThree } from '../lib.mjs';
import { inputs, negz, recordDice } from './_support/wheeled.mjs';
import { instrument } from '../air/_support/instrument.mjs';
import { HOLES, terrainH, makeWorld } from './_support/groundworld.mjs';
import { worldOf, OTHERS } from './_support/wworld.mjs';

useThree();
// the craft's closure state the Rust side has to start from: the seat it occupies, the HOTAS throttle's last value, the
// pad's last buttons; and the module's racing-wheel reading of this frame (nothing in the arithmetic changes)
instrument({ 'units/wheeled/wheeledcraft.js': [['  V.menuNote = () =>', '  V.__hidden = { get occ() { return occ; }, get thrLast() { return thrLast; }, padPrev, get wheelR() { return wheelR; } };\n  V.menuNote = () =>']] });
const { createWheeledCraft } = await game('units/wheeled/wheeledcraft.js');
const { createWorldEnv } = await game('units/wheeled/wheeledenv.js');
const THREE = await import('three');

const dice = recordDice(0x5eed7);
// the extinguisher's smoke puffs (cabin.js C.extinguish: 14 particles, five dice each) are drawing, not simulation (not
// ported): they draw from a generator of their own so that the recorded dice are the simulation's
{ const sim = Math.random, puff = sampler(77); Math.random = () => (/cabin\.js:145:/.test(new Error().stack) ? puff() : sim()); }
const clock = { ms: 1000 };
performance.now = () => clock.ms;
let PADS = [];
Object.defineProperty(globalThis, 'navigator', { value: { getGamepads: () => PADS }, configurable: true, writable: true });
globalThis.localStorage = { getItem: () => null };

const hooks = [];
const rec = (...a) => hooks.push(a);
// the other vehicles of the stub WORLD as wheeledcraft.js's bump() sees them (a sim with a mass and an impulse)
const OTHER_MASS = { 21: 1150, 22: 5900 };
for (const b of OTHERS) { b.def.sim = { massNow: OTHER_MASS[b.def.id], impulse: (at, J) => rec('impulse', b.def.id, [...at], [...J]) }; b.def.wake = () => rec('wake', b.def.id); }

const v3 = v => [v.x, v.y, v.z];
const KB = { keyboardOnly: true };
const FIRE = { keyboardOnly: true, fire: true };

function makeCase(name, type) {
  const R = sampler(4242); R.crafts = []; R.extra = [];
  const W = makeWorld('interior', R), { GR, war, units } = W, ALB = units[0];
  const WENV = createWorldEnv({ GR, terrainH, holes: HOLES, world: worldOf(war) });
  const host = { keys: new Set(), hover: null, active: null, ctl: null };
  const _f = { x: 0, y: 0, z: 0, yaw: 0 };
  const crafts = {
    get active() { return host.active; },
    toWorld: (def, p, out = { x: 0, y: 0, z: 0 }) => {   // craft.js host.toWorld
      const f = def.frame ? def.frame(_f) : null; if (!f) return null;
      const c = Math.cos(f.yaw), s = Math.sin(f.yaw);
      out.x = f.x + p[0] * c + p[2] * s; out.y = f.y + p[1]; out.z = f.z - p[0] * s + p[2] * c; out.yaw = f.yaw;
      return out;
    },
    cycleSeat: d => rec('cycleSeat', d),
  };
  const fx = { explode: (x, y, z, s, q) => rec('explode', [x, y, z], s, q.color === 0x3d4430), burn: () => ({}), add: { spawn() {} }, mix: { spawn() {} }, wake() {} };
  const sfx = { thump: v => rec('thump', v), boom: v => rec('boom', v), blip() {} };
  const ctx = {
    scene: { add() {}, remove() {} }, GR, crafts, war, fx, sfx, WENV,
    say: (t, s) => rec('say', t, s), feed: (t, k) => rec('feed', t, k ?? ''),
    keyDown: (...c) => c.some(k => host.keys.has(k)),
    get CTL() { return host.ctl ? { state: host.ctl } : null; }, hwOn: () => true,
    guns: { fire: (p, vx, vy, vz, spec, tracer) => rec('fire', [p[0], p[1], p[2]], vx, vy, vz, spec.name, tracer), report: spec => rec('report', spec.name) },
    crewHit: (V, e) => rec('crewHit', e.seat), onEvent: (V, e) => rec('onEvent', e.e), unitLost: (V, cause, me) => rec('unitLost', cause, me),
    onFire: (V, n) => rec('onFire', n), getInOut: () => rec('getInOut'), key: (V, code) => { rec('key', code); return false; },
    onEnter: () => rec('onEnter'), onExit: () => rec('onExit'), rideTick: dt => rec('rideTick', dt),
    hover: () => host.hover,
  };
  const V = createWheeledCraft(ctx, type, { id: type + '-g' });
  const H = V.__hidden;
  const cam = { position: new THREE.Vector3(), quaternion: new THREE.Quaternion(), _look: null, lookAt(x, y, z) { cam._look = [x, y, z]; } };
  const C = { name, type, V, W, GR, ALB, host, recs: [], prevAfter: null, take: true };

  // ---- the craft's whole state
  const snap = () => {
    const S = V.sim, D = V.driver, P = V.P, Cb = V.cabin, g = V.gun, L = P.loc, K = P.carried;
    return {
      sim: { ...inputs(S), x: { kmh: S.kmh, depth: S.depth, inWater: S.inWater, onGround: S.onGround, heading: S.heading, pitch: S.pitch, roll: S.roll, yawRate: S.yawRate,
        upsideDown: S.upsideDown, fwd: S.fwd, lock: S.lock, kit: S.kit, oilP: S.eng.oilP, surf: S.wheels.map(w => w.surf), omega: S.wheels.map(w => w.omega) } },
      d: { ctl: { ...D.ctl }, steer: D.steer, shift: D.shift, shiftTo: D.shiftTo, lastShift: D.lastShift, reverse: D.reverse, revHold: D.revHold, t: D.t, rm: D.rm, acc: D.acc,
        v0: D.v0, le: D.le, upT: D.upT ?? null, lastDown: D.lastDown ?? null, mode: D.mode },
      seat: V.seat, exists: V.exists, view: V.view, head: [V.head.yaw, V.head.pitch], orbit: [V.orbit.yaw, V.orbit.pitch], acc: V.acc, asleep: V.asleep, sleepT: V.sleepT,
      rest: V._rest ? [V._rest.x, V._rest.y, V._rest.z, V._rest.t] : null, wrecked: V.wrecked, aim: [V.aim.yaw, V.aim.pitch], crank: V.crank, deckV: [...V.deckV],
      P: { x: P.x, y: P.y, z: P.z, yaw: P.yaw, plat: P.plat ? P.plat.id : null, loc: L ? [L.x, L.y, L.z, L.wx, L.wy, L.wz, L.syaw, L.ly ?? null] : null, carried: K ? [K.dx, K.dy, K.dz, K.dyaw] : null },
      steer: V.steer, thr: V.thr, brk: V.brk, clu: V.clu ?? null, mode: V.mode, trigger: !!V.trigger, shake: V.shake ?? null, hwThr: !!V._hwThr, hotasFire: !!V._hotasFire,
      wheelClutch: V.wheelClutch ?? null, wheelDev: V.wheelDev ?? null, chase: V._chase ? v3(V._chase) : null, dt: V._dt ?? null, burning: !!V.burnFx, troops: V.troops,
      slung: !!V.slung, deckLevel: V.deckLevel ?? null, deck: V._deck ?? null, onBridge: V.onBridge ?? null,
      inp: { ...V.inp },
      cab: { lights: Cb.lights, panel: Cb.panel, wiper: Cb.wiper, park: Cb.park, ext: Cb.ext, spare: Cb.spare, hornT: Cb.hornT ?? null, wheelJob: Cb.wheelJob ? [Cb.wheelJob.t, Cb.wheelJob.i] : null },
      gun: g ? [g.belt, g.boxes, g.cd, g.reloadT, g.fired, g.heat, g.n, g.flash] : null,
      occ: H.occ, thrLast: H.thrLast, padPrev: [...H.padPrev],
    };
  };
  const ctlOut = s => ({ source: s.source, stick: s.stick ? [s.stick.x, s.stick.y] : null, hasPedals: !!s.hasPedals, rudder: s.rudder ?? 0, throttle: s.throttle ?? null,
    brakeL: s.brakeL ?? 0, brakeR: s.brakeR ?? 0, pressed: { ...(s.pressed || {}) }, fire: !!(s.actions && s.actions.fire) });
  const inputOut = i => i ? { keyboardOnly: !!i.keyboardOnly, fire: !!i.fire, pad: i.pad ? { id: i.pad.id, axes: [...i.pad.axes], buttons: i.pad.buttons.map(b => [!!b.pressed, b.value]), xr: !!i.pad.xr } : null } : null;
  /** one call from outside, recorded */
  C.call = (fn, args, f, input = null) => {
    hooks.length = 0; dice.take();
    const inn = { keys: [...host.keys].sort(), active: host.active === V, hover: host.hover, ctl: host.ctl ? ctlOut(host.ctl) : null, ship: [ALB.p.x, ALB.p.y, ALB.p.z, ALB.yaw] };
    const before = snap(), bs = JSON.stringify(before);
    const ret = f();
    const after = snap(), as = JSON.stringify(after);
    if (input && !input.keyboardOnly) inn.wheel = H.wheelR ? { ...H.wheelR } : null;
    // every call from outside but the sampled frames; a frame in which something happened (an event, a message, a shot)
    const take = C.take || fn !== 'frame' && fn !== 'idle' || hooks.some(h => h[0] !== 'rideTick');
    if (!take) { C.prevAfter = null; return ret; }
    const r = { fn, args, in: inn };
    if (bs !== C.prevAfter) { r.before = before; r.negzB = negz(before); }
    r.after = after; r.negz = negz(after);
    r.hooks = JSON.parse(JSON.stringify(hooks)); r.draws = dice.take(); r.ret = ret === undefined ? null : JSON.parse(JSON.stringify(ret));
    C.recs.push(r); C.prevAfter = as;
    return ret;
  };
  C.frame = (dt, input = KB, view = null) => {
    clock.ms += dt * 1000;
    return C.call('frame', { dt, input: inputOut(input), locked: !!(view && view.locked) }, () => {
      V.update(dt, input);
      V.cabin.update(dt, null, {});   // what V.render does for a near vehicle that is not drawing
      cam._look = null; cam.quaternion.set(0, 0, 0, 1);
      V.camera(cam, dt, view);
      return { cam: { pos: v3(cam.position), q: cam._look ? null : [cam.quaternion.x, cam.quaternion.y, cam.quaternion.z, cam.quaternion.w], look: cam._look }, hud: V.hud() };
    }, input);
  };
  C.idle = dt => { clock.ms += dt * 1000; return C.call('idle', { dt }, () => { V.idle(dt); V.cabin.update(dt, null, {}); }); };
  /** n frames with `keys` held; recorded: the first 4, then two in every `every` (a pair: the second starts where the first ended) */
  C.run = (n, keys = [], o = {}) => {
    host.keys = new Set(keys);
    for (let i = 0; i < n; i++) {
      C.take = i < 4 || i % (o.every ?? 12) < 2;
      if (o.sail) sail(o.sail);
      if (o.before) o.before(i);
      C.frame(o.dt ? (typeof o.dt === 'function' ? o.dt(i) : o.dt) : 1 / 60, typeof o.input === 'function' ? o.input(i) : o.input || KB, o.view || null);
    }
    C.take = true;
  };
  C.idleRun = (n, o = {}) => { for (let i = 0; i < n; i++) { C.take = i < 4 || i % (o.every ?? 12) < 2; if (o.sail) sail(o.sail); C.idle(1 / 60); } C.take = true; };
  C.key = code => C.call('key', { code }, () => V.key(code));
  C.click = id => C.call('click', { id }, () => { V.click(id); });
  C.look = (dx, dy) => C.call('look', { dx, dy }, () => { V.look(dx, dy); });
  C.enter = (seat = 0) => C.call('enter', { seat }, () => { const ok = V.enter(seat); if (ok) host.active = V; return ok; });
  C.exit = () => C.call('exit', {}, () => { V.exit(); host.active = null; });
  C.setSeat = i => C.call('setSeat', { i }, () => V.setSeat(i));
  C.canExit = () => C.call('canExit', {}, () => V.canExit());
  C.exitSpots = () => C.call('exitSpots', {}, () => V.exitSpots());
  C.aimAt = (x, y, z) => C.call('aimAt', { x, y, z }, () => V.aimAt(x, y, z));
  C.hurt = (amount, why, at, dir, kind) => C.call('hurt', { amount, why, at: at ? [at.x, at.y, at.z] : null, dir: dir ? [dir.x, dir.y, dir.z] : null, kind }, () => { V.hurt(amount, why, at, dir, kind); });
  C.damage = power => C.call('damage', { power }, () => { V.damage(power, 'BLAST'); });
  C.afterWar = () => C.call('afterWar', {}, () => { V.afterWar(); });
  C.spawnAt = (sp, opt = {}) => C.call('spawnAt', { x: sp.x, y: sp.y ?? null, z: sp.z, yaw: sp.yaw ?? 0, plat: sp.plat ? sp.plat.id : null, running: !!opt.running, fuel: opt.fuel ?? null, launch: opt.launch ? [opt.launch.v, opt.launch.gear] : null }, () => { V.spawnAt(sp, opt); });
  C.seatOf = id => V.seats.findIndex(s => s.id === id);
  // the ALBATROSS sails at `kn` m/s and turns at w rad/s (the ship frame moves between calls)
  const sail = ([v, w]) => { const dt = 1 / 60; ALB.yaw += w * dt; ALB.p.x += -Math.sin(ALB.yaw) * v * dt; ALB.p.z += -Math.cos(ALB.yaw) * v * dt; };
  C.sail = sail;
  return C;
}
const out = C => ({ name: C.name, input: { type: C.type, seats: C.V.seats.map(s => ({ id: s.id, label: s.label, role: s.role, eye: s.eye, at: s.at, face: s.face, door: s.door, exit: s.exit, reach: s.reach })) }, steps: C.recs });
const cases = [];
const hit = (C, lx, ly, lz) => { const S = C.V.sim, q = new THREE.Quaternion(S.q[0], S.q[1], S.q[2], S.q[3]), p = new THREE.Vector3(lx, ly, lz).applyQuaternion(q); return { x: S.pos[0] + p.x, y: S.pos[1] + p.y, z: S.pos[2] + p.z }; };

// ------------------------------------------------------------------------------------------------ an M151A2 on the road
{
  const C = makeCase('m151-road', 'm151'), V = C.V;
  C.spawnAt({ x: -60, z: 50, yaw: -Math.PI / 2 });
  C.canExit(); C.enter(0);
  C.run(20);
  C.key('KeyI'); C.run(150);                                     // the starter
  C.run(240, ['KeyW'], { every: 16 });                             // away
  C.run(30, ['KeyW', 'KeyA']); C.run(30, ['KeyW']); C.run(25, ['KeyW', 'KeyD']); C.run(40, ['KeyW', 'KeyH']);
  C.run(60, ['KeyW', 'Space']);
  C.canExit();
  C.run(150, ['KeyS'], { every: 16 });                             // brake, stop, hold: reverse
  C.run(90, []); C.run(60, ['KeyW']); C.run(60, ['KeyS']);
  C.key('KeyN'); C.run(60, ['KeyW'], { every: 16 }); C.key('KeyE'); C.run(60, ['KeyW'], { every: 16 }); C.key('KeyE'); C.run(40, ['KeyW']); C.key('KeyQ'); C.run(30, ['KeyW']);
  C.key('KeyN'); C.run(20, ['KeyW', 'KeyC']); C.key('KeyE'); C.run(30, ['KeyW']); C.run(30, ['KeyW', 'KeyC']); C.key('KeyQ'); C.run(30, ['KeyC']); C.run(30, []);
  C.key('KeyN');
  C.run(30, ['KeyW'], { dt: i => [1 / 60, 1 / 30, 0.05, 0.3, 1 / 120, 0][i % 6] });   // slow and odd frames (0.3 s: more than 15 steps)
  C.run(120, ['KeyS'], { every: 16 }); C.run(60, []);
  for (const k of ['KeyU', 'KeyL', 'KeyG', 'KeyO', 'KeyT', 'KeyX', 'KeyB', 'KeyZ', 'KeyM']) C.key(k);
  for (const s of ['lights', 'lights', 'park', 'horn', 'wiper', 'panel', 'fwd', 'range', 'ext', 'start']) C.click(s);
  C.run(40, []);
  C.host.hover = 'ign'; C.run(2, []); C.host.hover = 'lights'; C.run(1, []); C.host.hover = 'park'; C.run(1, []); C.host.hover = null;
  C.click('park'); C.click('ign'); C.run(30, []); C.click('ign'); C.run(20, []); C.click('ign'); C.run(90, []); C.click('ign'); C.run(20, []);
  C.key('KeyI'); C.run(60, []); C.key('KeyI'); C.run(120, [], { every: 16 });
  // views and the mouse
  C.look(40, -25); C.run(20, []); C.run(15, [], { view: { locked: true } });
  C.key('KeyV'); C.look(-120, 30); C.run(60, ['KeyW'], { every: 8 }); C.look(300, -400); C.run(30, ['KeyA', 'KeyW']); C.run(10, [], { view: { locked: true } });
  C.run(20, ['KeyS']); C.key('KeyV');
  C.run(60, ['KeyS']); C.run(60, []);
  // the gunner's M60
  C.setSeat(C.seatOf('gunner')); C.run(10, []);
  C.aimAt(V.sim.pos[0] + 60, V.sim.pos[1] + 2, V.sim.pos[2] - 40);
  C.run(30, ['ArrowLeft', 'ArrowUp']); C.look(-80, 50); C.run(5, []);
  C.run(100, [], { input: FIRE, every: 8 });                     // a box and a half: dry, the belt reloads itself
  C.key('KeyR'); C.run(60, [], { input: FIRE }); C.key('KeyR'); C.run(300, [], { every: 24 }); C.key('KeyR');
  C.run(20, [], { input: FIRE }); C.key('KeyV'); C.run(10, [], { input: FIRE }); C.look(30, 30); C.key('KeyV');
  C.key('KeyI'); C.key('KeyX');
  C.setSeat(C.seatOf('front')); C.run(20, ['KeyW']); C.key('KeyV'); C.run(10, []); C.key('KeyV');
  C.setSeat(99); C.setSeat(0);
  // out: parked, engine off, asleep
  C.canExit(); C.exit(); C.exitSpots();
  C.idleRun(240);
  // bullets and a blast while it stands there (not the player's), then back in: the spare, the extinguisher
  C.hurt(0.5, 'GUNFIRE', hit(C, 0.7, 0.4, -1.1), new THREE.Vector3(-1, -0.1, 0.1).normalize(), 'b');
  C.hurt(0.5, 'GUNFIRE', hit(C, 0.75, 0.4, 1.1), new THREE.Vector3(-1, 0, 0), 'ciws');
  C.hurt(0.3, 'ROCKET', null, null, 'r');
  C.idleRun(30);
  C.enter(0); C.run(30, []);
  C.key('KeyT'); C.run(60, []);
  C.hurt(0.4, 'GUNFIRE', hit(C, 0, 0.6, -1.4), new THREE.Vector3(0, -0.3, 1).normalize(), 'b');
  C.run(1500, [], { every: 100 });                                  // the 25 s wheel change
  C.key('KeyT'); C.key('KeyT');
  for (let k = 0; k < 6 && !(V.dmg.state.fire > 0); k++) { C.hurt(0.8, 'MORTAR', hit(C, 0, 0.6, -1.2), null, 'm'); C.run(5, []); }
  C.run(60, [], { every: 8 }); C.key('KeyX'); C.run(30, []); C.key('KeyX'); C.key('KeyX'); C.run(30, []);
  for (let k = 0; k < 12 && !V.wrecked; k++) { C.damage(1.6); C.run(20, [], { every: 8 }); }
  C.run(200, ['KeyW'], { every: 20 });
  C.canExit(); C.exit(); C.enter(0); C.idleRun(60);
  cases.push(out(C));
}

// ------------------------------------------------------------------------------------------------ an M35A2 on the moving deck
{
  const C = makeCase('m35-deck', 'm35'), V = C.V;
  const spot = C.GR.deckSpot(1);
  C.spawnAt(spot);
  C.idleRun(200, { sail: [8, 0.01] });                            // asleep, carried
  C.afterWar();
  C.enter(0); C.run(30, [], { sail: [8, 0.01] });
  C.key('KeyI'); C.run(240, [], { sail: [8, 0.01], every: 16 });  // a cold multifuel
  C.key('KeyL'); C.key('KeyG'); C.key('KeyU'); C.key('KeyO');
  C.run(150, ['KeyW'], { sail: [8, 0.01], every: 12 });
  C.key('KeyL'); C.key('KeyG');
  C.run(120, ['KeyS'], { sail: [8, 0.01], every: 12 }); C.run(60, [], { sail: [8, 0.01] });
  C.key('KeyL'); C.key('KeyG'); C.key('KeyG');
  C.key('KeyV'); C.run(30, [], { sail: [8, 0.01] }); C.key('KeyV');
  C.setSeat(C.seatOf('ring')); C.run(10, [], { sail: [8, 0.01] });
  C.aimAt(V.sim.pos[0] - 80, V.sim.pos[1] + 10, V.sim.pos[2] + 50);
  C.run(60, ['ArrowRight', 'ArrowDown'], { sail: [8, 0.01], every: 8 }); C.look(60, -40);
  C.run(80, [], { input: FIRE, sail: [8, 0.01], every: 8 });
  C.key('KeyR'); C.run(30, [], { sail: [8, 0.01] });
  const tr = V.seats.findIndex(s => s.role === 'passenger' && s.id.startsWith('troop'));
  C.setSeat(tr); C.run(30, [], { sail: [8, 0.01] }); C.key('KeyV'); C.look(50, 10); C.run(20, [], { sail: [8, 0.01] }); C.key('KeyV');
  C.key('KeyI'); C.key('KeyX');
  C.setSeat(0); C.key('KeyI'); C.run(30, [], { sail: [8, 0.01] });
  C.exit(); C.exitSpots(); C.idleRun(300, { sail: [8, 0.01] }); C.afterWar();
  cases.push(out(C));
}

// ------------------------------------------------------------------------------------------------ an M151A2 into a parked jeep
{
  const C = makeCase('m151-crash', 'm151');
  C.spawnAt({ x: 10.6, z: 41, yaw: 0 }, { running: true });
  C.enter(0); C.run(10, []);
  C.run(240, ['KeyW'], { every: 4 });                             // into the parked jeep (21) at 20 km/h
  C.run(60, ['KeyW', 'KeyD'], { every: 8 }); C.run(60, ['KeyS']);
  C.key('KeyV'); C.run(60, ['KeyW'], { every: 8 }); C.key('KeyV');
  cases.push(out(C));
}

// ------------------------------------------------------------------------------------------------ a Land Rover into the sea
{
  const C = makeCase('landrover-sea', 'landrover');
  C.spawnAt({ x: 455, z: 4, yaw: -Math.PI / 2 }, { running: true, fuel: 30 });
  C.enter(0); C.key('KeyU'); C.key('KeyL'); C.run(20, []);
  C.key('KeyL'); C.run(20, ['KeyW']); C.key('KeyL');
  C.run(900, ['KeyW'], { every: 20 });
  C.run(60, [], { every: 12 }); C.key('KeyI'); C.run(150, [], { every: 20 }); C.canExit(); C.exitSpots(); C.exit(); C.enter(0);
  cases.push(out(C));
}

// ------------------------------------------------------------------------------------------------ a Beetle on a pad, a HOTAS and a racing wheel
{
  const C = makeCase('beetle-controls', 'beetle'), V = C.V;
  C.spawnAt({ x: -30, z: 49, yaw: -Math.PI / 2 });
  C.enter(0); C.host.hover = 'ign'; C.run(1, []); C.click('ign'); C.run(1, []); C.click('ign'); C.host.hover = null; C.run(120, [], { every: 12 });
  const B = (on = []) => Array.from({ length: 17 }, (_, i) => ({ pressed: on.includes(i), value: on.includes(i) ? 1 : 0 }));
  const pad = (axes, on, rt = 0, lt = 0) => { const b = B(on); b[7] = { pressed: rt > 0.5, value: rt }; b[6] = { pressed: lt > 0.5, value: lt }; return { pad: { id: 'Xbox 360 Controller (XInput STANDARD GAMEPAD)', axes, buttons: b } }; };
  C.run(90, [], { input: i => pad([Math.sin(i / 15) * 0.8, 0, 0, 0], [], 0.7), every: 8 });
  C.run(30, [], { input: i => pad([0.05, 0, 0, 0], i % 10 < 5 ? [1] : [], 0, 0.6) });
  C.run(20, [], { input: i => pad([0, 0, 0, 0], [0]) });
  C.run(8, [], { input: i => pad([0, 0, 0, 0], i === 2 || i === 3 ? [2] : i === 5 ? [3] : []) });
  C.run(8, [], { input: i => pad([0, 0, 0, 0], i === 1 ? [4] : i === 3 ? [5] : i === 5 ? [8] : i === 6 ? [3] : []) });
  C.run(30, [], { input: i => ({ pad: { id: 'Oculus Touch (Right)', axes: [0.3, -0.8, 0, 0], buttons: B(), xr: true } }) });
  C.run(30, [], { input: i => ({ pad: { id: 'Oculus Touch (Right)', axes: [-0.2, 0.7, 0, 0], buttons: B(), xr: true } }) });
  C.run(10, [], { input: () => pad([0, 0, 0, 0], [2]) });          // X: the engine off
  C.run(10, [], { input: () => pad([0, 0, 0, 0], []) });
  C.run(10, [], { input: () => pad([0, 0, 0, 0], [2]) });          // and on again
  C.run(90, [], { input: () => pad([0, 0, 0, 0], []), every: 12 });
  // the HOTAS: stick, pedals, throttle lever, toe brakes; the buttons
  const st = { source: 'USB', stick: { x: 0, y: 0 }, hasPedals: true, rudder: 0, throttle: 0.2, brakeL: 0, brakeR: 0, pressed: {}, actions: {} };
  C.host.ctl = st;
  C.run(20, []);
  C.run(90, [], { before: i => { st.throttle = 0.2 + Math.min(0.6, i / 60); st.stick.x = i > 40 ? 0.4 : 0; st.rudder = i > 70 ? -0.3 : 0; }, every: 8 });
  C.run(40, [], { before: i => { st.throttle = 0.2; st.stick.x = 0; st.rudder = 0; st.stick.y = i < 20 ? 0.9 : 0; st.brakeR = i >= 20 ? 0.7 : 0; } });
  st.brakeR = 0; st.stick.y = 0;
  for (const p of ['flaps', 'wheelbrake', 'view', 'view', 'gear', 'eject', 'pickle']) { st.pressed = { [p]: true }; C.run(1, []); st.pressed = {}; C.run(4, []); }
  st.actions = { fire: true }; C.run(10, []); st.actions = {}; st.pressed = { pickle: true }; C.run(1, []); st.pressed = {}; C.run(60, [], { every: 8 });
  st.source = 'NONE'; C.run(10, ['KeyW']); C.host.ctl = null;
  // a racing wheel (wheelinput.js reads it from navigator.getGamepads(); keyboard input is not keyboard-only here)
  const wb = (on = []) => Array.from({ length: 25 }, (_, i) => ({ pressed: on.includes(i), value: on.includes(i) ? 1 : 0 }));
  const wheel = { id: 'Logitech G29 Driving Force Racing Wheel USB (Vendor: 046d Product: c24f)', connected: true, axes: [0, 1, 1, 1, 0, 0], buttons: wb() };
  PADS = [wheel];
  const WI = { fire: false };
  C.run(20, [], { input: WI, before: () => { wheel.axes = [0, 1, 1, 1, 0, 0]; } });
  C.run(90, [], { input: WI, before: i => { wheel.axes = [Math.sin(i / 20) * 0.5, 1, -0.4, 1, 0, 0]; }, every: 8 });
  C.run(30, [], { input: WI, before: i => { wheel.axes = [0.1, 1, 1, -0.2, 0, 0]; } });
  for (const b of [4, 5, 0, 1, 2, 3, 6, 7, 8]) { C.run(2, [], { input: WI, before: i => { wheel.buttons = wb(i === 0 ? [b] : []); wheel.axes = [0, 1, 1, 1, 0, 0]; } }); }
  C.key('KeyN'); C.run(2, [], { input: WI, before: i => { wheel.buttons = wb(i === 0 ? [4] : []); } }); C.run(30, [], { input: WI, before: () => { wheel.axes = [0, 1, 0.3, 1, -0.5, 0]; } });
  PADS = [];
  C.run(30, [], { input: KB });
  C.exit(); C.idleRun(200);
  cases.push(out(C));
}

report(writeGolden('ground/wheeledplay.json', { module: 'game/js/units/wheeled/wheeledcraft.js', seed: 0x5eed7, cases }));
