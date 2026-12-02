#!/usr/bin/env node
// Golden for game/js/units/armor/armorcraft.js (createArmorCraft: the M60A3 TTS and the M113A2 as the player's crafts)
// on armorgamebench's stub island (armorworld.js: a round island, a road, trees, a house, the carrier's deck; the
// carrier sails and turns where a case says), a stub war without targets (the shells' blasts recorded), the crew's
// calls recorded. The real craft over key scripts: get in cold, the crew's start-up, I, driving (keys, pad, HOTAS),
// pivots, reverse, low range, hatches and binoculars, the chase view and the mouse, the gunner (turret power, the
// stabiliser's run-up, laying, lasing, firing every round, the coax, the sights), the commander (head out, buttoned
// up, the .50, the override), the loader (his own loading), the clickable controls, hits and blasts and a missile
// (the crew's wounds, a knocked-out tank), exits, sleeping; the M113 swimming (vane, pumps, ramp), its benches, an
// order to the crew's AI driver; an M60A3 parked on the sailing deck.
//
// One record per call from outside (frame = D.update + D.camera + D.hud, as main.js; idle; afterWar; enter, exit,
// setSeat, key, click, look, spawnAt, canExit, exitSpots, hurt, order), with the craft's whole state before (omitted
// when it is the previous record's after) and after: the track sim (_support/armor.mjs inputs()), the vehicle
// (armorvehicles.mjs's vstate + how many dice the armour model has drawn), the AI driver, the rounds in flight, the
// platform rider, `D`, `IN`. Host calls in order, Math.random draws (the shot smoke, the MG flash and a cook-off's
// turret draw from a generator of their own: drawing), the return value.
// Rust side: native/crates/ngc-ground/src/play/armorplay.rs, test tests/armorplay_golden.rs.
//   node tools/golden/ground/armorplay.mjs
import '../air/_support/dom.mjs';
import { game, writeGolden, report, sampler, useThree } from '../lib.mjs';
import { inputs, negz } from './_support/armor.mjs';
import { recordDice } from './_support/wheeled.mjs';
import { instrument } from '../air/_support/instrument.mjs';

useThree();
// the craft's closure state the Rust side starts from: the platform rider, the env's near flags, the HOTAS throttle's
// last value, the pad's last buttons, whether the last camera was inside (nothing in the arithmetic changes)
instrument({ 'units/armor/armorcraft.js': [['  D.menuNote = () =>', '  D.__st = st; D.__env = env; D.__h = { get thrLast() { return thrLast; }, get hwThr() { return hwThr; }, get padPrev() { return padPrev; }, get insideCam() { return insideCam; } };\n  D.menuNote = () =>']] });
const { createArmorCraft } = await game('units/armor/armorcraft.js');
const { createArmorWorld } = await game('units/armor/armorworld.js');
const THREE = await import('three');

const dice = recordDice(0xa7c4);
{ const sim = Math.random, puff = sampler(91); Math.random = () => (/armorcraft\.js:(420|422|425|550):/.test(new Error().stack) ? puff() : sim()); }
const clock = { ms: 1000 };
performance.now = () => clock.ms;
const hooks = [];
const rec = (...a) => hooks.push(a);
const later = [];
globalThis.setTimeout = (f, ms) => { rec('setTimeout', ms); later.push(f); return 0; };

const islandH = (x, z) => { const r = Math.hypot(x, z); return 26 * Math.max(-0.6, 1 - (r / 300) ** 2) + 2 * Math.sin(x * 0.02) * Math.cos(z * 0.017); };
const v3 = v => [v.x, v.y, v.z];
const KB = { keyboardOnly: true };

function makeCase(name, type) {
  const ship = { id: 1, type: 'carrier', dims: { L: 120, W: 30, DECK: 12 }, p: { x: 0, y: 0, z: 900 }, yaw: 0, v: { x: 0, z: 0 }, w: 0 };
  const deckY = (x, z) => { const dx = x - ship.p.x, dz = z - ship.p.z, c = Math.cos(ship.yaw), s = Math.sin(ship.yaw), lx = dx * c - dz * s, lz = dx * s + dz * c; return Math.abs(lx) < 15 && Math.abs(lz) < 60 ? ship.p.y + 12 : -1e9; };
  const trees = [{ x: 40, z: -60, y: islandH(40, -60), r: 0.9 * 0.8 }, { x: 60, z: -60, y: islandH(60, -60), r: 0.9 * 2.6 }];
  const AW = createArmorWorld({
    terrainH: islandH, ships: () => [ship], deckY, shipAt: (x, z) => deckY(x, z) > -1e8 ? ship : null, shipAlive: () => true,
    roadAt: (x, z) => Math.abs(z - 100) < 3 && x > 0 && x < 200 ? { surface: 'tarmac', bridge: false, y: islandH(x, z) } : null,
    pads: [{ x: 0, z: 0, r: 20 }], holes: [{ x: -150, z: 0, r: 9 }], trees,
    items: () => [{ t: 'house', x: -40, z: 120, yaw: 0.3, w: 8, d: 6, h: 6 }], structs: () => [], bounds: () => [],
    onFell: (t, dx, dz) => rec('fell', dx, dz),
  });
  const host = { keys: new Set(), hover: null, active: null, ctl: null };
  const cam = new THREE.PerspectiveCamera(70, 1.6, 0.1, 5000);
  const _f = { x: 0, y: 0, z: 0, yaw: 0 };
  const crafts = {
    get active() { return host.active; },
    toWorld: (def, p, out = { x: 0, y: 0, z: 0 }) => {   // craft.js host.toWorld
      const f = def.frame ? def.frame(_f) : null; if (!f) return null;
      const c = Math.cos(f.yaw), s = Math.sin(f.yaw);
      out.x = f.x + p[0] * c + p[2] * s; out.y = f.y + p[1]; out.z = f.z - p[0] * s + p[2] * c; out.yaw = f.yaw;
      return out;
    },
  };
  const war = { units: [], islands: [], surfVel: () => null, hitTest: () => null, damage: () => {}, blast: (x, y, z, r, d, side) => rec('blast', [x, y, z], r, d, side) };
  const fx = {
    get shake() { return 0; }, set shake(v) { rec('shake', v); },
    flash: (x, y, z) => rec('flash', [x, y, z]), impact: (x, y, z, w) => rec('impact', [x, y, z], w),
    explode: (x, y, z, s, q) => { if (q && q.fire === 90) rec('wreck', [x, y, z], s === 2.2); },
    burn: () => ({}), add: { spawn() {} }, mix: { spawn() {} }, splash() {}, wake() {}, trail() {}, scorch: { add() {} },
  };
  const sfx = { ctx: null, thump: v => rec('thump', v), boom() {} };
  const ctx = {
    scene: { add() {}, remove() {} }, GR: null, crafts, war, fx, sfx, AW, SG: { draw() {}, thermal() {} },
    say: (t, s) => rec('say', t, s), feed: (t, k) => rec('feed', t, k ?? ''),
    keyDown: (...c) => c.some(k => host.keys.has(k)),
    get CTL() { return host.ctl ? { state: host.ctl } : null; }, hwOn: () => true, camZ: () => cam,
    crewHit: (a, why, at) => rec('crewHit', a, why, at ? v3(at) : null), crewKilled: why => rec('crewKilled', why),
    bail: () => rec('bail'), unitLost: (D, why, me) => rec('unitLost', why, me),
    ground: (x, z) => islandH(x, z), isWater: (x, z) => islandH(x, z) < 0, hover: () => host.hover,
  };
  const D = createArmorCraft(ctx, type);
  const C = { name, type, D, AW, ship, host, cam, recs: [], prevAfter: null, take: true };
  const armorRand = V => { if (!V.armor.rand.wrapped) { const r0 = V.armor.rand, f = () => { f.n++; return r0(); }; f.n = 0; f.wrapped = true; V.armor.rand = f; } return V.armor.rand.n; };
  const vstate = V => {
    const T = V, base = { time: T.time, driveK: T.driveK ?? null, dmgX: { oil: T.dmgX.oil, leak: T.dmgX.leak }, hp: T.armor.COMPS.map(c => c.hp), cookoff: T.armor.cookoff, randN: armorRand(T) };
    if (type === 'm113') return { ...base, mg: { ...T.mg, reload: T.mg.reload || 0 }, ramp: T.ramp, rampWant: T.rampWant, vane: T.vane, vaneWant: T.vaneWant, pumpSwitch: !!T.pumpSwitch, seats: [...T.seats],
      crew: { ...T.crew }, elec: { ...T.elec }, fire: { where: T.fire.where } };
    return { ...base, az: T.az, el: T.el, azRate: T.azRate, elRate: T.elRate, losAz: T.losAz, losEl: T.losEl, stab: T.stab, power: T.power, hydP: T.hydP, sight: T.sight, ttsMag: T.ttsMag,
      ttsPolarity: T.ttsPolarity, ttsCool: T.ttsCool, laser: { ...T.laser }, fc: { ...T.fc, tof: T.fc.tof ?? null }, gun: { ...T.gun, rack: T.gun.rack ?? null }, next: T.next,
      racks: JSON.parse(JSON.stringify(T.racks)), coax: { ...T.coax }, mg50: { ...T.mg50, reload: T.mg50.reload || 0 }, crew: { ...T.crew }, elec: { ...T.elec }, gyro: T.gyro,
      fire: { where: T.fire.where, t: T.fire.t, halon: T.fire.halon, halonDue: T.fire.halonDue ?? null }, bailed: T.bailed, cmdAz: T.cmdAz || 0, cmdEl: T.cmdEl || 0, stabMode: T.stabMode ?? '' };
  };
  const dstate = R => {
    const o = {};
    for (const k of ['state', 'i', 'speed', 'arrive', 'loop', 'dist', 'err', 've', 'stuckT', 'backT', 'tries', 'rev', 'off', 'jams', 'halt', 'progT', 'best', 'low', 'jamTogo', 'backD', 'backSteer', 'avoiding', 'avoidT']) o[k] = R[k] === undefined ? null : R[k] === Infinity ? 'inf' : R[k];
    o.route = R.route; o.jam = R.jam ? { ...R.jam, id: String(R.jam.id) } : null; o.backFrom = R.backFrom ?? null; o.revFrom = R.revFrom ? [...R.revFrom] : null; o.inp = { ...R.inp };
    return o;
  };
  const shots = G => G.shots.map(s => ({ round: s.round.id, p: [...s.p], v: [...s.v], t: s.t, dist: s.dist, prev: [...s.prev], weapon: s.weapon, side: s.side, origin: [...s.origin], aimR: s.aimR, tracer: s.tracer, big: s.big, hitAt: s.hitAt ? [...s.hitAt] : null }));
  const snap = () => {
    const V = D.V, fm = D.fm, st = D.__st;
    return {
      fm: { ...inputs(fm), h: fm.h }, v: vstate(V), drv: dstate(D.driver), gn: { shots: shots(D.gunnery), stats: { ...D.gunnery.stats, last: D.gunnery.stats.last ?? null } },
      seat: D.seat, exists: D.exists, dead: D.dead, view: D.view, station: D.station, head: [D.head.yaw, D.head.pitch], orbit: [D.orbit.yaw, D.orbit.pitch],
      aim: [D.aim.yaw, D.aim.pitch], aimSet: !!D.aim.set, aimRange: D.aimRange ?? null, hatch: { ...D.hatch }, hatchWant: { ...D.hatchWant }, contactT: D.contactT, binos: D.binos,
      wantRun: D.wantRun, proc: { t: D.proc.t, pw: D.proc.pw ?? 0, off: D.proc.off ?? 0, calls: Object.keys(D.proc.calls).sort() }, asleep: D.asleep, still: D.still, unattended: D.unattended,
      lowRange: D.lowRange, crank: D.crank, wreckT: D.wreckT, sunkT: D.sunkT, why: D.why, fireTap: !!D.fireTap, trigWas: !!D.trigWas, loadReq: !!D.loadReq, slewAz: D.slewAz ?? null,
      travelLock: !!D.travelLock, restT: D.restT ?? 0, restOff: D.restOff ?? 0, chase: D._chase ? v3(D._chase) : null, burning: !!D.burn, repSaid: !!D.repSaid,
      IN: { ...D.IN, autoload: D.IN.autoload ?? null },
      st: { plat: st.plat ? st.plat.id : null, loc: st.loc ? [st.loc.x, st.loc.y, st.loc.z, st.loc.wx, st.loc.wy, st.loc.wz, st.loc.syaw, st.loc.ly ?? null] : null, carried: st.carried ? [st.carried.dx, st.carried.dy, st.carried.dz, st.carried.dyaw] : null },
      env: { nearShip: D.__env.nearShip, nearPlat: D.__env.nearPlat, nearBridge: D.__env.nearBridge },
      thrLast: D.__h.thrLast, hwThr: D.__h.hwThr, padPrev: [...D.__h.padPrev], insideCam: D.__h.insideCam,
    };
  };
  const ctlOut = s => ({ source: s.source, stick: s.stick ? [s.stick.x, s.stick.y] : null, hasPedals: !!s.hasPedals, rudder: s.rudder ?? 0, throttle: s.throttle ?? null,
    brakeL: s.brakeL ?? 0, brakeR: s.brakeR ?? 0, fire: !!(s.actions && s.actions.fire), pickle: !!(s.actions && s.actions.pickle), missile: !!(s.pressed && s.pressed.missile) });
  const inputOut = i => ({ keyboardOnly: !!i.keyboardOnly, fire: !!i.fire, pad: i.pad && !i.keyboardOnly ? { axes: [...i.pad.axes], buttons: i.pad.buttons.map(b => [!!b.pressed, b.value]), xr: !!i.pad.xr } : null });
  C.call = (fn, args, f) => {
    hooks.length = 0; dice.take();
    const inn = { keys: [...host.keys].sort(), active: host.active === D, hover: host.hover, ctl: host.ctl ? ctlOut(host.ctl) : null, ship: [ship.p.x, ship.p.y, ship.p.z, ship.yaw],
      cam: v3(cam.position) };
    const before = snap(), bs = JSON.stringify(before);
    const ret = f();
    const after = snap(), as = JSON.stringify(after);
    const take = C.take || fn !== 'frame' && fn !== 'idle' || hooks.length > 0;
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
      D.update(dt, input);
      D.camera(cam, dt, view);
      return { cam: { pos: v3(cam.position), q: [cam.quaternion.x, cam.quaternion.y, cam.quaternion.z, cam.quaternion.w] }, hud: D.hud(), fov: D.fov(70) };
    });
  };
  C.idle = dt => { clock.ms += dt * 1000; return C.call('idle', { dt }, () => { D.idle(dt); D.afterWar(); }); };
  const sail = ([v, w]) => { const dt = 1 / 60; ship.yaw += w * dt; ship.p.x += -Math.sin(ship.yaw) * v * dt; ship.p.z += -Math.cos(ship.yaw) * v * dt; };
  /** n frames with `keys` held; recorded: the first 3, then two in every `every`, and every frame in which something happened */
  C.run = (n, keys = [], o = {}) => {
    host.keys = new Set(keys);
    for (let i = 0; i < n; i++) {
      C.take = i < 2 || i % (o.every ?? 40) < 2;
      if (o.sail) sail(o.sail);
      if (o.before) o.before(i);
      C.frame(o.dt ?? 1 / 60, typeof o.input === 'function' ? o.input(i) : o.input || KB, o.view || null);
    }
    C.take = true; host.keys = new Set();
  };
  C.idleRun = (n, o = {}) => { for (let i = 0; i < n; i++) { C.take = i < 2 || i % (o.every ?? 60) < 2; if (o.sail) sail(o.sail); C.idle(1 / 60); } C.take = true; };
  C.key = code => C.call('key', { code }, () => D.key(code));
  C.click = id => C.call('click', { id }, () => { D.click(id); });
  C.look = (dx, dy) => C.call('look', { dx, dy }, () => { D.look(dx, dy); });
  C.enter = (seat = 0) => C.call('enter', { seat }, () => { const ok = D.enter(seat); if (ok) host.active = D; return ok; });
  C.exit = () => C.call('exit', {}, () => { D.exit(); host.active = null; });
  C.setSeat = i => C.call('setSeat', { i }, () => D.setSeat(i));
  C.canExit = () => C.call('canExit', {}, () => D.canExit());
  C.exitSpots = () => C.call('exitSpots', {}, () => D.exitSpots());
  C.hurt = (amount, why, at, dir) => C.call('hurt', { amount, why, at: at ? v3(at) : null, dir: dir ? v3(dir) : null }, () => { D.hurt(amount, why, at, dir); });
  C.order = (pts, speed) => C.call('order', { pts, speed }, () => { D.order(pts, { speed }); });
  C.spawnAt = (x, z, yaw, hot) => C.call('spawnAt', { x, z, yaw, hot }, () => { D.spawnAt({ x, z, yaw, state: hot ? 'hot' : 'cold' }); });
  C.seatOf = role => D.seats.findIndex(s => s.role === role);
  return C;
}
const out = C => ({ name: C.name, input: { type: C.type, seats: C.D.seats.map(s => ({ id: s.id, label: s.label, role: s.role, crew: s.crew, door: s.door, exit: s.exit, hatch: s.hatch ?? null, troop: s.troop ?? null })) }, steps: C.recs });
const cases = [];

// ------------------------------------------------------------------------------------------------ an M60A3, every station
{
  const C = makeCase('m60', 'm60'), D = C.D;
  C.spawnAt(60, 40, 0.4, false);
  C.idleRun(150);
  C.canExit(); C.enter(0); C.run(30);
  C.key('KeyI'); C.run(240);                                       // MASTER on, the starter
  C.run(300, ['KeyW'], { every: 20 }); C.run(60, ['KeyW', 'KeyA']); C.run(60, ['KeyW', 'KeyD', 'ShiftRight']);
  C.canExit(); C.run(90, ['KeyS']); C.run(120, ['KeyS']); C.run(30, ['Space']); C.run(60, []);
  C.run(90, ['KeyA']);                                             // pivot
  C.key('KeyZ'); C.run(90, ['KeyW']); C.key('KeyZ'); C.run(60, ['KeyS']); C.run(60, []);
  C.key('KeyH'); C.run(40, []); C.key('KeyC'); C.look(40, -20); C.run(10, []); C.key('KeyC'); C.key('KeyH'); C.run(40, []); C.key('KeyC');
  C.host.hover = 'master'; C.run(2, []); C.host.hover = 'nosuch'; C.run(1, []); C.host.hover = null;
  C.key('KeyV'); C.look(-150, 40); C.run(40, ['KeyW']); C.run(20, [], { view: { locked: true } }); C.key('KeyV');
  for (const s of ['master', 'master', 'start', 'halon', 'park', 'park', 'range', 'dhatch', 'dhatch', 'radio']) C.click(s);
  C.run(120, [], { every: 20 });
  // the gunner: turret power, the stabiliser running up, laying, lasing, firing
  C.setSeat(C.seatOf('gunner')); C.run(20, []); C.run(1500, [], { every: 100 }); C.key('KeyI'); C.run(20, []); C.key('KeyI'); C.run(20, []);
  C.look(-200, -30); C.run(60, []); C.run(40, ['ArrowLeft', 'ArrowUp']); C.run(10, ['ArrowRight', 'ShiftLeft']);
  C.key('KeyT'); C.run(30, []);
  C.run(4, [], { input: { keyboardOnly: true, fire: true } }); C.run(200, [], { every: 10 });   // SABOT on the way, the loader reloads
  C.key('KeyQ'); C.run(300, [], { every: 25 }); C.run(3, [], { input: { keyboardOnly: true, fire: true } }); C.run(240, [], { every: 10 });
  C.key('KeyQ'); C.run(300, [], { every: 25 }); C.run(3, [], { input: { keyboardOnly: true, fire: true } }); C.run(240, [], { every: 10 });
  C.run(60, ['KeyG'], { every: 6 }); C.run(30, []);                // the coax
  for (const k of ['KeyO', 'KeyN', 'KeyU', 'KeyO', 'KeyB', 'KeyB', 'KeyR', 'KeyE', 'KeyE', 'KeyX', 'KeyF']) { C.key(k); C.run(3, []); }
  C.key('KeyE'); C.host.hover = 'ammo:M456'; C.run(2, []); C.host.hover = 'rack:M393'; C.run(1, []); C.host.hover = null; C.key('KeyE');
  C.key('KeyV'); C.look(120, 20); C.run(40, [], { every: 4 }); C.run(3, [], { input: { keyboardOnly: true, fire: true } }); C.key('KeyV');
  for (const s of ['tpower', 'tpower', 'stab', 'tts', 'ttsmag', 'ttspol', 'lase', 'dump', 'ammo:M456', 'ammo:M735']) C.click(s);
  C.run(60, ['KeyW'], { every: 6 });                               // W from the gunner's seat: an order to the driver
  C.run(60, ['KeyS']); C.run(30, []);
  // the commander: head out, buttoned up, the .50, looking about, the override
  C.setSeat(C.seatOf('commander')); C.run(20, []); C.look(-100, 10); C.run(20, []); C.key('KeyC'); C.look(30, 0); C.run(5, []); C.key('KeyC');
  C.run(3, [], { input: { keyboardOnly: true, fire: true } }); C.key('KeyE'); C.look(60, 0); C.run(10, []); C.key('KeyE');
  C.key('KeyH'); C.run(60, []); C.look(-80, -10); C.run(30, [], { every: 4 }); C.run(40, ['ArrowLeft'], { every: 4 }); C.run(60, [], { input: { keyboardOnly: true, fire: true }, every: 3 });
  C.key('KeyE'); C.host.hover = 'override'; C.run(5, []); C.host.hover = null; for (const s of ['override', 'can50', 'can50', 'chatch', 'radio']) C.click(s); C.key('KeyE'); C.run(200, [], { every: 10 });
  C.key('KeyQ'); C.key('KeyV'); C.run(20, [], { every: 4 }); C.run(3, [], { input: { keyboardOnly: true, fire: true } }); C.key('KeyV');
  // the loader: his own loading
  C.setSeat(C.seatOf('loader')); C.run(20, []);
  C.key('KeyQ'); C.click('rack:M393'); C.click('breech'); C.key('KeyF'); C.run(240, [], { every: 10 }); C.click('breech'); C.click('lhatch'); C.run(30, []);
  C.setSeat(C.seatOf('gunner')); C.run(3, [], { input: { keyboardOnly: true, fire: true } }); C.run(200, [], { every: 10 });
  C.setSeat(C.seatOf('loader')); C.run(3, [], { input: { keyboardOnly: true, fire: true } }); C.run(240, [], { every: 10 });
  // hits: cannon fire, a shell's blast, flak, a missile; head out
  C.setSeat(C.seatOf('commander')); C.key('KeyH'); C.run(60, []);
  const o = D.fm.origin(); const at = new THREE.Vector3(o[0] + 3, o[1] + 1.5, o[2]);
  C.hurt(0.2, 'CANNON', at, new THREE.Vector3(-30, -2, 1)); C.run(5, []);
  C.hurt(0.3, 'SHELL BLAST', at, null); C.run(5, []); C.hurt(0.1, 'FLAK', null, null); C.run(5, []);
  C.hurt(0.2, 'CANNON', at, new THREE.Vector3(0.2, -0.1, 0.3)); C.run(30, [], { every: 4 });
  C.hurt(0.6, 'MISSILE', new THREE.Vector3(o[0] - 2, o[1] + 1.6, o[2] + 1), new THREE.Vector3(30, -3, -10)); C.run(30, [], { every: 4 });
  for (let k = 0; k < 10 && !D.dead; k++) { const p = D.fm.origin(); C.hurt(0.9, 'MISSILE', new THREE.Vector3(p[0], p[1] + 1.8, p[2]), new THREE.Vector3(Math.cos(k), -0.2, Math.sin(k)).multiplyScalar(40)); C.run(20, [], { every: 4 }); }
  C.run(600, [], { every: 40 }); C.canExit(); C.exitSpots(); C.exit(); C.enter(0); C.idleRun(300);
  cases.push(out(C));
}

// ------------------------------------------------------------------------------------------------ an M113A2: swimming, the benches, an order
{
  const C = makeCase('m113', 'm113'), D = C.D;
  C.spawnAt(0, -260, 0, true);
  C.enter(0); C.run(20, []);
  for (const k of ['KeyN', 'KeyB', 'KeyR', 'KeyR', 'KeyZ', 'KeyZ']) { C.key(k); C.run(30, []); }
  for (const s of ['pumps', 'vane', 'vane', 'ramp', 'ramp', 'master', 'master', 'start']) { C.click(s); C.run(4, []); }
  C.key('KeyB'); C.run(60, []);
  C.run(1200, ['KeyW'], { every: 30 });                           // down the slope into the sea, swimming
  C.run(300, ['KeyW', 'KeyA'], { every: 30 }); C.canExit(); C.exitSpots();
  C.setSeat(C.seatOf('commander')); C.run(20, []); C.look(-60, 20); C.run(40, [], { every: 4 }); C.run(40, [], { input: { keyboardOnly: true, fire: true }, every: 2 });
  C.click('can50'); C.run(300, [], { every: 20 }); C.key('KeyE'); C.run(5, []); C.key('KeyE'); C.key('KeyC'); C.key('KeyH'); C.run(30, []);
  C.setSeat(3); C.run(20, []); C.key('KeyH'); C.run(60, []); C.key('KeyV'); C.look(20, 20); C.run(10, []); C.key('KeyV'); C.key('KeyR'); C.key('KeyN');
  C.setSeat(7); C.run(10, []); C.setSeat(0);
  C.order([[0, -400], [40, -420]], 4); C.run(600, [], { every: 30 }); C.run(30, ['KeyS']);
  C.exit(); C.exitSpots(); C.order([[0, -300]], 3); C.idleRun(600, { every: 30 });
  cases.push(out(C));
}

// ------------------------------------------------------------------------------------------------ an M60A3 on the sailing deck
{
  const C = makeCase('m60-deck', 'm60');
  C.spawnAt(5, 890, 0, false);
  C.idleRun(400, { sail: [6, 0.026], every: 20 });
  C.enter(0); C.key('KeyI'); C.run(300, [], { sail: [6, 0.026], every: 20 });
  C.run(240, ['KeyW'], { sail: [6, 0.026], every: 20 }); C.run(120, ['KeyS'], { sail: [6, 0.026], every: 20 });
  C.key('KeyV'); C.run(60, [], { sail: [6, 0.026], every: 10 }); C.key('KeyV');
  C.exit(); C.idleRun(400, { sail: [6, 0.026], every: 20 });
  cases.push(out(C));
}

report(writeGolden('ground/armorplay.json', { module: 'game/js/units/armor/armorcraft.js', seed: 0xa7c4, cases }));
