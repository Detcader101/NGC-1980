#!/usr/bin/env node
// Golden traces for the SR-71A as a craft and as a base craft: game/js/craftsr71.js `createSR71Craft` (all but the
// model's merge, the strips' meshes, the cameras, the look, render, the HUD and the map overlay) and
// game/js/units/air/basesr71.js `attachSR71` (the adapter: spawnAt, parkAt, lineUp, the way home as the controls hook,
// exit in the air, the sortie's tracking, the HAWK battery's rule, the buildings, hand-in, the keys). Rust side:
// native/crates/ngc-air/src/base/sr71base.rs, test native/crates/ngc-air/tests/sr71craft_golden.rs.
//
//   node tools/golden/air/sr71craft.mjs
//
// The real craft under Node (the layer's cockpit on _support/dom.mjs's stub document; no sound) on the real air base
// (world.js AIRBASE, terrainH = rawH, waterAt = rawH < 0). main.js's two ctx objects are recorded hooks: say, feed,
// fx.boom, onUnitLost, onSortieEnd, autoNext, shake, onLanded; the war's hooks the layer calls (reconTargets,
// samSites, samLaunch) are wrapped by an instrument patch and recorded with their answers; fog.intel's pushes are
// recorded (performance.now() is fixed); the HAWK battery is a fake (an instrument patch of basesr71.js) whose
// engage calls are recorded and whose kills the script fires ('hawkHit' / 'hawkPos' pseudo-calls). Math.random is a
// recorded mulberry32; the sim's A.rand a tracked one. Every API call from outside is wrapped: kept when it calls a
// hook, draws a die or changes the craft's mode, and every `every`-th otherwise, with the whole state before and after
// (the layer as sr71play.mjs writes it, the craft: parked, downT, wasGround, the base: out, crew, home, sortie, lastDt).
import './_support/dom.mjs';
import { useThree, game, writeGolden, report } from '../lib.mjs';
import { trackedRng } from './_support/airframe.mjs';
import { instrument } from './_support/instrument.mjs';
import { sr71Snaps } from './_support/sr71snap.mjs';

useThree();
globalThis.document.createElementNS ||= () => ({ addEventListener() {}, removeEventListener() {}, src: '' });
globalThis.location ||= { search: '', pathname: '/' };
instrument({
  'units/air/sr71play.js': [['  return P;\n}\n', '  P.__hidden = { get thrLastHw() { return thrLastHw; }, get samCd() { return samCd; } };\n  return P;\n}\n']],
  'craftsr71.js': [
    ['    hooks: {\n      reconTargets, onRecon,', '    hooks: globalThis.__wrapHooks({\n      reconTargets, onRecon,'],
    ['ctx.shake?.(0.6); },\n    },\n  });', 'ctx.shake?.(0.6); },\n    }),\n  });'],
    ['  return D;\n}\nexport { createSR71Craft', '  D.__c = () => ({ wasGround });\n  return D;\n}\nexport { createSR71Craft'],
  ],
  'units/air/basesr71.js': [['addExtra(createHawkBattery({', 'addExtra((globalThis.__mkHawk || createHawkBattery)({']],
});
const W = await game('world.js');
const THREE = await import('three');
const { createSR71Craft } = await game('craftsr71.js');
const { attachSR71 } = await game('units/air/basesr71.js');
const { createCraftHost } = await game('craft.js');
const { SR71_PARTS } = await game('units/air/sr71damage.js');
const AB = W.AIRBASE;
const DT = 1 / 60;
const js = o => JSON.parse(JSON.stringify(o, (k, v) => (v === undefined ? null : v)));
const v3 = v => [v.x, v.y, v.z];
const { idOf, tSnap, siteSnap, pstate } = sr71Snaps(SR71_PARTS);

// ------------------------------------------------------------------------------------------------ dice, hooks
const rng = trackedRng(0x5272);
const draws = [], hooks = [];
Math.random = () => { const r = rng(); draws.push(r); return r; };
const rec = (...a) => hooks.push(a);
const NOW_S = 1000;
globalThis.performance.now = () => NOW_S * 1000;
globalThis.__wrapHooks = H => ({
  ...H,
  reconTargets: () => { const a = H.reconTargets(); rec('reconTargets', a.map(tSnap)); return a; },
  onRecon: (found, pass) => { rec('onRecon', found.map(tSnap), { from: pass.from, to: pass.to, swath: pass.swath, t: pass.t }); return H.onRecon(found, pass); },
  samSites: () => { const a = H.samSites(); rec('samSites', a.map(siteSnap)); return a; },
  samLaunch: (s, pos, o) => { const L = H.samLaunch(s, pos, o); rec('samLaunch', idOf(s), v3(pos), o.boost, o.sustain, L ? { p: v3(L.p), dir: v3(L.dir) } : null); return L; },
});
// the HAWK battery: `rails` rounds; engage records the round it is given (its index in P.sams) and keeps the kill
const hawkCfg = { rails: 0, jobs: [] };
let curP = null;
globalThis.__mkHawk = () => ({ engage(getPos, onKill) { const p = getPos(); rec('hawkEngage', curP.sams.findIndex(m => m.p === p), hawkCfg.rails > 0); if (hawkCfg.rails <= 0) return false; hawkCfg.rails--; hawkCfg.jobs.push({ getPos, onKill }); return true; } });

const keys = new Set();
let CTL = { state: {} };
const G = { state: 'play', bench: false };
const Z = { pos: new THREE.Vector3(), vel: new THREE.Vector3(), facing: new THREE.Vector2(), landed: false };
const fog = { intel: [] };
fog.intel.push = (...e) => { for (const x of e) rec('intel', x.x, x.z, x.r, x.until); return Array.prototype.push.apply(fog.intel, e); };

// ------------------------------------------------------------------------------------------------ the war's fakes
const war = { islands: [], units: [], ground: null, defence: null };
const site = (x, z, name) => ({ sam: true, dead: false, side: 2, x, y: 4, z, kind: 'sam', mesh: null, name });
let launch = 'none';
const remoteLaunch = (s, x, y, z) => (launch === 'fire' ? { p: new THREE.Vector3(s.x, s.y + 8, s.z), dir: new THREE.Vector3(x - s.x, y - s.y, z - s.z).normalize() } : null);

// ------------------------------------------------------------------------------------------------ state, recorder
const homeOf = H => (H ? { end: H.end ? AB.ends.indexOf(H.end) : null, thr: H.thr ?? null, dumping: !!H.dumping, final: !!H.final, flare: !!H.flare, rollout: !!H.rollout, phase: H.phase ?? null } : null);
function state(D) {
  const P = D.P, s = pstate(P);
  s.samsX = P.sams.map(m => ({ hawk: !!m.hawk, hawkT: m.hawkT ?? null }));
  s.craft = { parked: D.parked, downT: D.downT, wasGround: D.__c().wasGround };
  if ('out' in D) s.base = { out: D.out, crew: D.crew, home: homeOf(D.home), sortie: { ...D.sortie }, lastDt: D.lastDt ?? null };
  return s;
}
const modeOf = s => JSON.stringify([s.exists, s.alive, s.craft.parked, s.base && [s.base.out, s.base.crew, s.base.home && s.base.home.phase, s.base.sortie.airborne, s.base.sortie.onBase, s.base.sortie.stopped, s.base.sortie.done], s.A.onGround, s.sams.length]);
const hotasSnap = s => ({ throttle: s.throttle ?? null, stick: s.stick ? { x: s.stick.x ?? null, y: s.stick.y ?? null } : null, rudder: s.rudder ?? null, brakeL: s.brakeL ?? null, brakeR: s.brakeR ?? null,
  actions: s.actions ? { ...s.actions } : null, pressed: s.pressed ? { ...s.pressed } : null });
const FNS = ['update', 'idle', 'key', 'hurt', 'placeOnGround', 'placeInAir', 'stow', 'towTo', 'status', 'frame', 'bounds', 'enter', 'setSeat', 'canExit', 'exitSpots', 'exit',
  'spawnAt', 'parkAt', 'lineUp', 'handIn', 'flying', 'present', 'menuNote', 'defaultMode'];
const cases = [];
function rig(name, { base = true, hawk = 0, every = 60, cap = 300, quick = false, defence = true } = {}) {
  keys.clear(); CTL.state = {}; launch = 'none'; war.islands = []; war.units = []; hawkCfg.rails = hawk; hawkCfg.jobs = []; fog.intel.length = 0;
  war.defence = defence ? { addExtra: x => x, remoteLaunch } : null;
  const crafts = createCraftHost({ G, Z });
  const heli = crafts.register({ id: 'heli', present: () => true });
  const ctx = { scene: new THREE.Scene(), war, G, Z, CTL, keyDown: (...c) => c.some(k => keys.has(k)), hwOn: () => true, say: (t, s) => rec('say', t, s), feed: (t, k) => rec('feed', t, k ?? ''),
    crafts, head: { yaw: 0, pitch: 0 }, terrainH: W.rawH, waterAt: (x, z) => W.rawH(x, z) < 0, fog, bound: 3000, camZ: () => null, view: { locked: () => false },
    onUnitLost: (id, why, mine) => rec('onUnitLost', id, why, !!mine), autoNext: () => rec('autoNext'), shake: k => rec('shake', k), fx: { boom: (x, y, z, s) => rec('boom', x, y, z, s) } };
  let D = createSR71Craft(ctx);
  D.onLanded = d => rec('onLanded', d.id);
  const strips = [];
  if (base) {
    const bctx = { ...ctx, AIRBASE: AB, onSortieEnd: (d, mine) => rec('onSortieEnd', d.id, !!mine), params: new URLSearchParams(quick ? 'quick=1' : '') };
    const add = D.addStrip; D.addStrip = o => { strips.push({ x: o.x, z: o.z, yaw: o.yaw, len: o.len, wid: o.wid, y: o.y }); return add(o); };
    D = attachSR71(bctx, D);
  }
  crafts.register(D); curP = D.P;
  D.P.A.rand = trackedRng(77);
  D.P.model.animate = () => {}; D.P.dmgView.update = () => {};
  const c = { name, input: { base, hawk: base && defence, quick, strips, now: NOW_S }, calls: [] }; cases.push(c);
  let depth = 0, n = 0;
  const wrap = (obj, fn, label) => {
    const f = obj[fn];
    obj[fn] = (...args) => {
      if (depth > 0) return f(...args);
      hooks.length = 0; draws.length = 0;
      const before = state(D), mine = crafts.active === D, seat = crafts.seat;
      const inp = { keys: [...keys].sort(), ctl: hotasSnap(CTL.state), z: { pos: v3(Z.pos), vel: v3(Z.vel), facing: [Z.facing.x, Z.facing.y], landed: !!Z.landed } };
      depth++; let ret; try { ret = f(...args); } catch (e) { ret = { throw: String(e.message) }; } finally { depth--; }
      const after = state(D);
      const keep = !['update', 'idle'].includes(fn) || hooks.some(h => h[0] !== 'reconTargets' && h[0] !== 'samSites') || draws.length || modeOf(before) !== modeOf(after) || n++ % every === 0;
      if (keep && c.calls.length < cap) {
        const a = args.map(x => (x === undefined ? null : x && x.id === 'heli' ? 'heli' : x === D ? 'self' : x && typeof x === 'object' && 'shiftKey' in x ? { shiftKey: x.shiftKey } : x && x.isVector3 ? v3(x) : x));
        c.calls.push({ fn: label, args: js(a), mine, seat, in: inp, before, after, hooks: js(hooks), draws: [...draws], z: { pos: v3(Z.pos), vel: v3(Z.vel), facing: [Z.facing.x, Z.facing.y], landed: !!Z.landed },
          ret: js(ret === undefined ? null : ret === D ? 'self' : ret && ret.def === D ? { ...ret, def: undefined } : ret) });
      }
      return ret;
    };
  };
  for (const fn of FNS) if (D[fn]) wrap(D, fn, fn);
  for (const fn of ['alive', 'landed', 'sight', 'sources', 'detect']) wrap(D.pl, fn, 'pl.' + fn);
  // (k: the k-th engage; i: where its round is in P.sams now, -1 gone: the Rust side names rounds by that)
  const hawkPseudo = { hawkHit: (k, i) => hawkCfg.jobs[k].onKill(), hawkPos: (k, i) => { const p = hawkCfg.jobs[k].getPos(); return p ? v3(p) : null; } };
  const jobIdx = k => { const p = hawkCfg.jobs[k].getPos(); return p ? curP.sams.findIndex(m => m.p === p) : -1; };
  for (const fn of Object.keys(hawkPseudo)) wrap(hawkPseudo, fn, fn);
  const fly = (secs, each = null, dt = DT) => { for (let t = 0; t < secs; t += dt) { if (each && each(t) === false) break; D.update(dt, null); } };
  const idle = (secs, each = null, dt = DT) => { for (let t = 0; t < secs; t += dt) { if (each && each(t) === false) break; D.idle(dt); } };
  const up = () => D.P.exists && D.P.alive && D.out !== false;   // D.present() without a recorded call
  return { D, P: D.P, A: D.P.A, crafts, heli, fly, idle, hawkPseudo, up, jobIdx };
}
const press = (D, code, shift = false) => D.key(code, { shiftKey: shift });
const hold = (ks, f) => { for (const k of ks) keys.add(k); f(); for (const k of ks) keys.delete(k); };
const gs = A => Math.hypot(A.vel.x, A.vel.z);
// full power, the stick back from 190 KIAS until she climbs through `agl`
const takeoff = (A, fly, agl) => { CTL.state = { throttle: 0.5, stick: { x: 0, y: 0 }, rudder: 0, actions: {}, pressed: {} }; fly(0.5); CTL.state.throttle = 1; fly(120, () => { CTL.state.stick.y = A.kias > 188 ? Math.max(-1, Math.min(1, (0.165 - A.attitude().pitch) * 8 - A.w.y * 2)) : 0; if (!A.onGround && A.pos.y - AB.E > agl) return false; }); CTL.state.stick.y = 0; };

// ------------------------------------------------------------------------------------------------ the flights
{ // A: out of the shelter cold, the cart, towed to the runway, a take-off, N home to a stop, engines off: handed in
  const { D, A, crafts, fly, up } = rig('a sortie: shelter to shelter', { every: 200, cap: 700 });
  D.defaultMode(); D.spawnAt(AB.spot('sr71', 'park'), 'cold'); crafts.setActive('sr71'); D.enter(0, 'command'); D.flying(); D.present();
  press(D, 'KeyN'); press(D, 'KeyI'); fly(3); press(D, 'KeyI'); fly(40);
  press(D, 'KeyL', true);
  takeoff(A, fly, 60); press(D, 'KeyG'); press(D, 'KeyN'); D.flying(); D.status();
  fly(1200, () => (D.home ? undefined : false)); fly(2);
  press(D, 'KeyO'); fly(60, () => (up() ? undefined : false)); D.present(); D.status(); D.menuNote(); press(D, 'KeyO', true);
}
{ // B: hot in front of the shelter, left there on the pavement: the sortie is done at the next frame
  const { D, crafts, heli, idle, fly } = rig('hot, left on the pavement', { quick: true });
  D.defaultMode(); D.spawnAt(AB.spot('sr71', 'ramp'), 'hot'); crafts.setActive('sr71'); D.enter(1, 'foot'); D.setSeat(0); fly(1); press(D, 'KeyO', true); D.spawnAt(AB.spot('sr71', 'ramp'), 'hot'); fly(1);
  D.canExit(); D.exitSpots(); D.bounds(); D.exit(heli); crafts.setActive('heli'); idle(1); D.present(); D.handIn(); D.parkAt(null);
}
{ // C: left in the air: the crew flies her home and hands her in
  const { D, A, crafts, heli, idle, up } = rig('left in the air, the crew flies home', { every: 300, cap: 500 });
  D.spawnAt(AB.spot('sr71', 'park'), 'hot'); const [x, z] = AB.toW(-9000, 2500);
  D.placeInAir(x, 0, z, AB.yawOf(1, 0), { ft: 4000, keas: 300, fuelLb: 30000 }); crafts.setActive('sr71'); D.enter(0, 'command');
  D.canExit(); D.exit(heli); crafts.setActive('heli'); D.exit(heli);
  idle(1500, () => (up() ? undefined : false)); D.present(); D.handIn();
}
{ // D: SAMs inside the HAWK bubble: one round engaged (and killed by the script), one with no rail left, one left past 14 s
  const { D, P, A, crafts, fly, hawkPseudo, jobIdx } = rig('SAMs and the HAWK battery', { hawk: 2, every: 30 });
  D.spawnAt(AB.spot('sr71', 'park'), 'hot'); const [x, z] = AB.toW(3000, -6000);
  D.placeInAir(x, 0, z, AB.yawOf(-1, 0), { ft: 15000, keas: 300, fuelLb: 40000 }); crafts.setActive('sr71'); D.enter(0, 'command');
  const [sx, sz] = AB.toW(-11000, 0), [sx2, sz2] = AB.toW(-11500, -900);
  war.islands = [{ name: 'RUNAWAY', owner: 2, x: sx, z: sz, structs: [site(sx, sz, 'A'), site(sx2, sz2, 'B')] }]; launch = 'fire';
  fly(60, t => { if (hawkCfg.jobs.length && Math.abs(t - 12) < DT / 2) { hawkPseudo.hawkPos(0, jobIdx(0)); hawkPseudo.hawkHit(0, jobIdx(0)); hawkPseudo.hawkPos(0, jobIdx(0)); hawkPseudo.hawkHit(0, jobIdx(0)); } });
  war.islands = []; fly(20); press(D, 'KeyT');
}
{ // E: no HAWK battery (no war.defence): the old instant rule; then a round outside the bubble
  const { D, crafts, fly } = rig('SAMs with no HAWK left, and outside the bubble', { every: 30 });
  D.spawnAt(AB.spot('sr71', 'park'), 'hot'); const [x, z] = AB.toW(3000, -6000);
  D.placeInAir(x, 0, z, AB.yawOf(-1, 0), { ft: 12000, keas: 300 }); crafts.setActive('sr71'); D.enter(0, 'command');
  const [sx, sz] = AB.toW(-11000, 0); war.islands = [{ name: 'RUNAWAY', owner: 2, x: sx, z: sz, structs: [site(sx, sz, 'A')] }]; launch = 'fire';
  fly(25);
  const [x2, z2] = AB.toW(-30000, 0), [sx3, sz3] = AB.toW(-41000, 0); war.islands[0].structs = [site(sx3, sz3, 'C')];
  D.placeInAir(x2, 0, z2, AB.yawOf(-1, 0), { ft: 12000, keas: 350 }); fly(40);
}
{ // F: the keys: N on the ground and in the air, the stick takes over, SHIFT+N, SHIFT+L off the pavement and rolling, SHIFT+O
  const { D, A, crafts, fly } = rig('the base keys', { every: 40 });
  D.spawnAt(AB.spot('sr71', 'ramp'), 'hot'); crafts.setActive('sr71'); D.enter(0, 'command');
  press(D, 'KeyN'); press(D, 'KeyN', true); hold(['ShiftLeft'], () => fly(3)); press(D, 'KeyL', true); hold(['KeyB'], () => fly(10)); press(D, 'KeyO', true);
  const [x, z] = AB.toW(0, 2000); D.placeOnGround(x, undefined, z, 0, { hot: true }); press(D, 'KeyL', true); press(D, 'KeyO', true);
  D.placeInAir(x, 0, z, 0, { ft: 8000, keas: 320 }); press(D, 'KeyO', true); press(D, 'KeyL', true); press(D, 'KeyN'); fly(5); hold(['KeyW'], () => fly(2)); fly(2);
  press(D, 'KeyN'); fly(3); press(D, 'KeyV'); press(D, 'KeyK'); D.status();
}
{ // G: a building in the way (stopped, then hit while taxiing)
  const { D, A, crafts, fly } = rig('a building in the way', { every: 30 });
  const [x, z] = AB.toW(-500, 470); D.spawnAt({ x, y: AB.E, z, yaw: AB.yawOf(0, 1) }, 'hot'); crafts.setActive('sr71'); D.enter(0, 'command');
  hold(['ShiftLeft'], () => fly(4)); fly(20, () => (gs(A) < 0.01 && A.onGround ? false : undefined)); fly(1);
}
{ // H: the craft without the base: strips (none), the API, a recon pass with intel, hits, lost while flown and while not
  const { D, A, P, crafts, heli, fly, idle, up } = rig('the craft alone', { base: false, every: 40, cap: 400 });
  D.present(); D.status(); D.bounds(); D.menuNote(); D.pl.alive();
  D.placeOnGround(0, undefined, -30000, 0.5, { hot: false }); D.status(); D.bounds(); D.frame({}); D.towTo(10, -30010, 0.7); D.towTo(10, -30010, 0.7);
  crafts.setActive('sr71'); D.enter(1, 'spawn'); D.enter(0, 'swap'); D.setSeat(1); D.setSeat(0); D.canExit(); D.exitSpots(); D.pl.landed(); D.pl.sight(); D.pl.detect(); D.pl.sources();
  D.exit(); D.enter(0, 'foot'); press(D, 'KeyI'); fly(2);
  war.units = [{ side: 2, p: { x: 300, z: -50000 }, type: 'tank' }, { side: 1, p: { x: 0, z: -50000 } }, { side: 2, dead: true, p: { x: 0, z: -51000 } }];
  war.islands = [{ name: 'ALPHA', owner: 2, x: -200, z: -54000, structs: [] }, { name: 'BETA', owner: 1, x: 0, z: -55000, structs: [] }];
  D.placeInAir(0, 0, -40000, 0, { ft: 70000, mach: 3.0 }); fly(30, t => { if (Math.abs(t - 1) < DT / 2 || Math.abs(t - 28) < DT / 2) press(D, 'KeyK'); });
  D.status(); D.pl.sight(); D.pl.detect(); D.pl.sources(); D.pl.alive();
  D.hurt(0.5, 'FLAK', { x: A.pos.x - 2, y: A.pos.y, z: A.pos.z + 3 }); D.hurt(0.3, 'GUNS', { x: A.pos.x, y: A.pos.y + 40, z: A.pos.z }); D.hurt(0.2, 'GUNS', { x: NaN, y: 0, z: 0 }); D.hurt(0.2, 'GUNS', null);
  for (let i = 0; i < 12 && P.alive; i++) D.hurt(1, 'SAM', null);
  D.pl.alive(); fly(4); D.present();
  D.placeInAir(0, 0, -40000, 0, { y: 400, keas: 300 }); crafts.setActive('heli'); hold(['KeyW'], () => idle(30, () => (up() ? undefined : false)));
  D.placeInAir(0, 0, -40000, 0, { ft: 30000, mach: 1.2 }); crafts.setActive('sr71'); D.stow(); D.present();
}
for (const c of cases) console.error(`  ${c.name}: ${c.calls.length} calls`);
report([writeGolden('air/sr71craft.json', { module: 'craftsr71.js createSR71Craft + units/air/basesr71.js attachSR71', seed: 0x5272, cases })]);
