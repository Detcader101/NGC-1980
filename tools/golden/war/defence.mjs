#!/usr/bin/env node
// Golden traces for the air-defence brain: game/js/units/defence/brain.js (with sam_sa2.js's battery logic, samfx.js's
// dice, cm.js). Rust side: native/crates/ngc-war/src/defence/brain.rs, sa2.rs, samfx.rs.
//
//   node tools/golden/war/defence.mjs
//
// Scenarios, one per unit type and setting: the bench's (no effects, no player, a practice drone, the ridge that cuts
// the line of sight) and the war's (SIM MODE's effects proxy, the player flying a circuit as a foe and dropping flares
// and chaff, an M18 smoke plume, drones, the flying ALBATROSS's aim point; a hilly island and seated units; the ship
// mounts on a moving, rolling hull; the SA-2 battery seated on its island). Each frame the host calls update for every
// unit and then tick. Every 4th frame is recorded: the whole defence state before, the frame's inputs (foes, player),
// its tape (every die drawn, every call into the host: shoot, damage, hurtPlayer, hitTest and its answer, feed) and
// the state after: the Rust test steps once from each recorded state.
// three.js's UUIDs draw from a stream of their own, as in SIM MODE's runner.
// Loader patches (the oracle files are not changed): brain.js exposes its feed timers, samfx.js a visual's closure
// state, cm.js its id sequence and the RWR pool.
import { register } from 'node:module';
import { writeGolden, report, sampler, mulberry32, useThree } from '../lib.mjs';
useThree();
register('data:text/javascript,' + encodeURIComponent(`
const patch = (src, a, b, who) => { if (!src.includes(a)) throw new Error('defence.mjs exporter: patch point not found in ' + who + ': ' + a); return src.replace(a, b); };
export async function load(u, c, n) {
  const r = await n(u, c);
  const brain = u.endsWith('/units/defence/brain.js'), samfx = u.endsWith('/units/defence/samfx.js'), cm = u.endsWith('/units/defence/cm.js'), three = u.endsWith('/game/vendor/three.module.min.js');
  if (!brain && !samfx && !cm && !three) return r;
  let src = typeof r.source === 'string' ? r.source : new TextDecoder().decode(r.source);
  // three.js's UUIDs draw from their own stream, as SIM MODE's runner has them (tools/sim/headless.mjs): a mesh more or
  // less does not move the war's dice
  if (three) src = patch(src, '4294967295*Math.random()', '4294967295*(globalThis.__uuidRandom||Math.random)()', 'three.js').split('4294967295*Math.random()').join('4294967295*(globalThis.__uuidRandom||Math.random)()');
  if (brain) src = patch(src, '  return { pick, model, attach,', '  return { __st: () => ({ launchFeedT, decoyFeedT, fading }), pick, model, attach,', 'brain.js');
  if (samfx) src = patch(src, '  return V;\\n}', '  V.__st = () => ({ staged, smokeAcc, lastP: [lastP.x, lastP.y, lastP.z], drop: drop ? { p: [drop.b.position.x, drop.b.position.y, drop.b.position.z], v: [drop.v.x, drop.v.y, drop.v.z], t: drop.t } : null });\\n  return V;\\n}', 'samfx.js');
  if (cm) src += '\\nexport function __cm() { return { seq, np: _np, pool: _pool.map(o => ({ ...o })) }; }\\n';
  return { ...r, source: src, shortCircuit: true };
}`));

const THREE = await import('three');
const { createDefence } = await import('../../../game/js/units/defence/brain.js');
const { buildDefence } = await import('../../../game/js/units/defence/models.js');
const { DEF } = await import('../../../game/js/units/defence/tune.js');
const CMM = await import('../../../game/js/units/defence/cm.js');
const { CM, RWR } = CMM;
const SEED = 19800010;
const r = sampler(SEED);
const R = mulberry32(SEED + 1);
globalThis.__uuidRandom = mulberry32(SEED + 2);
let draws = null;
const g0 = Math.random; Math.random = () => { const v = R(); if (draws) draws.push(v); return v; };

const noop = () => {};
const deep = () => { const f = function () { return P; }; const P = new Proxy(f, { get: (t, k) => k === Symbol.iterator ? function* () {} : k === Symbol.toPrimitive ? () => 0 : k === 'length' ? 0 : P, set: () => true, apply: () => P }); return P; };
const FXP = deep();
const TER = {
  flat: () => 0,
  bench: ridge => (x, z) => ridge.on && z < -20 && z > -30 ? 100 : 0,
  hills: (x, z) => Math.max(-5, 30 - Math.abs(x - 200) * 0.3 - Math.abs(z + 100) * 0.2) + (x > -40 && x < -20 && z > 60 && z < 120 ? 25 : 0),
};
const v3 = v => [v.x, v.y, v.z];
const q4 = q => [q.x, q.y, q.z, q.w];
const rot = e => [e.x, e.y, e.z];
const num = v => v === undefined ? null : v;

function runScenario(sc) {
  CMM.resetCM();
  const scene = new THREE.Scene();
  let t = 0;
  const ridge = { on: false };
  const terrainH = sc.terrain === 'bench' ? TER.bench(ridge) : TER[sc.terrain];
  const PL = { pos: new THREE.Vector3(0, 60, -120), vel: new THREE.Vector3(), alive: true, inCave: false, hitR: 2.6, detect: 1 };
  let tape = null;
  const call = (k, a) => { if (tape) tape.calls.push({ k, a }); };
  const foes = [];
  let nextId = 1;
  const hitTest = (x, y, z, side, rad) => { let h = null; for (const f of foes) if (!f.player && f.hp !== undefined && f.p.distanceTo(new THREE.Vector3(x, y, z)) < rad + (f.r || 3)) { h = f; break; } if (tape) tape.calls.push({ k: 'hitTest', a: [x, y, z, side, rad], r: h ? h.id : null }); return h; };
  const env = { scene, time: () => t, terrainH, shoot: (...a) => call('shoot', a), damage: (tg, dmg, side) => call('damage', [tg.player ? 'P' : tg.id ?? null, dmg, side]),
    player: sc.player ? () => PL : () => null, feed: (text, kind) => call('feed', [text, kind]) };
  if (sc.player) env.hurtPlayer = (a, why) => call('hurtPlayer', [a, why]);
  if (sc.fx) { env.fx = FXP; env.hitTest = hitTest; }
  const def = createDefence(env);
  // the units (island ones seated on a pad's ring, ship mounts under a hull)
  const hull = new THREE.Group(); scene.add(hull);
  const isl = new THREE.Group(); scene.add(isl);
  const units = [];
  draws = []; const attachDraws = draws;
  for (const [k, u0] of sc.units.entries()) {
    const mesh = buildDefence(u0.type, DEF[u0.type].side);
    const o = { id: 1000 + k, mesh, side: DEF[u0.type].side, x: u0.x, y: 0, z: u0.z };
    if (u0.ship) { o.ship = { side: o.side, sinking: undefined }; mesh.position.set(u0.x, u0.y, u0.z); mesh.rotation.y = u0.ry; hull.add(mesh); }
    else {
      isl.add(mesh); o.y = Math.max(terrainH(u0.x, u0.z), 0); mesh.position.set(u0.x, o.y, u0.z); mesh.rotation.y = u0.type === 'sa2' ? u0.ry : 0;
      if (sc.pad) o.I = { pad: { x: sc.pad[0], z: sc.pad[1] } };
    }
    def.attach(o, { terrain: !!sc.seat });
    if (u0.type === 'sa2' && !sc.seat) { mesh.updateMatrixWorld(true); mesh.userData.seatSite(terrainH); }
    units.push(o);
  }
  draws = null;
  // the foes
  const drone = (p, v, extra = {}) => { const f = { id: nextId++, p: new THREE.Vector3(...p), v: new THREE.Vector3(...v), hp: 1e9, r: 5, ...extra }; foes.push(f); return f; };
  for (const f of sc.foes) drone(f.p, f.v, f.extra || {});
  const sky = sc.sky ? { p: new THREE.Vector3(), v: new THREE.Vector3(), sky: true } : null;
  const plFoe = { p: PL.pos, v: PL.vel, player: true, vis: PL.detect };
  const frames = [];
  const dt = 1 / 30, n = Math.round(sc.secs / dt);
  for (let i = 0; i < n; i++) {
    t += dt;
    // the world moves
    for (const f of foes) { f.p.addScaledVector(f.v, dt); if (Math.abs(f.p.x) > 400) f.v.x = -f.v.x; if (Math.abs(f.p.z) > 400) f.v.z = -f.v.z; }
    if (sc.player) {
      const w = sc.player.w, a = t * w, R0 = sc.player.R + 60 * Math.sin(t * 0.07);
      PL.pos.set(sc.player.cx + Math.cos(a) * R0, sc.player.h + 15 * Math.sin(t * 0.3), sc.player.cz + Math.sin(a) * R0);
      PL.vel.set(-Math.sin(a) * R0 * w, 4.5 * Math.cos(t * 0.3), Math.cos(a) * R0 * w);
      PL.alive = !(t > 21 && t < 23); PL.inCave = t > 25 && t < 25.5;
      if (i % 75 === 30) CMM.dropFlare(PL.pos.x, PL.pos.y, PL.pos.z, PL.vel.x * 0.5, PL.vel.y - 6, PL.vel.z * 0.5);
      if (i % 120 === 60 && t > (sc.chaffFrom ?? 0)) CMM.dropChaff(PL.pos.x, PL.pos.y, PL.pos.z, PL.vel.x * 0.4, PL.vel.y, PL.vel.z * 0.4);
    }
    if (sc.smokeAt && i === Math.round(sc.smokeAt / dt)) CMM.addSmoke(sc.smoke[0], terrainH(sc.smoke[0], sc.smoke[1]) + 0.2, sc.smoke[1], { burn: 12 });
    if (sky) { sky.p.set(80 * Math.cos(t * 0.05), 60, -90 + 30 * Math.sin(t * 0.05)); sky.v.set(-4 * Math.sin(t * 0.05), 0, 1.5 * Math.cos(t * 0.05)); }
    if (sc.terrain === 'bench' && i === Math.round(sc.secs * 0.6 / dt)) ridge.on = true;
    if (sc.kill && i === Math.round(sc.kill / dt) && foes.length) foes[0].dead = true;
    if (sc.hull) { const a = t * 0.04; hull.position.set(30 * Math.sin(a), 0.4 * Math.sin(t * 0.9), -20 + 10 * Math.cos(a)); hull.rotation.set(0.02 * Math.sin(t * 0.7), a, 0.03 * Math.sin(t * 0.5), 'YXZ'); }
    const list = [...foes.filter(f => !f.gone)];
    if (sc.player && PL.alive && !PL.inCave) list.push(plFoe);
    if (sky) list.push(sky);
    const rec = i % sc.every === sc.every - 1 && t > 0.5;
    const before = rec ? state(def, units, foes, sky, PL) : null;
    if (rec) tape = { draws: [], calls: [] }; draws = rec ? tape.draws : null;
    for (const o of units) if (!o.dead) def.update(o, dt, list);
    def.tick(dt);
    draws = null;
    if (rec) {
      frames.push({ t, dt, before, foes: list.map(f => foeSer(f)), pl: sc.player ? { pos: v3(PL.pos), vel: v3(PL.vel), alive: PL.alive, inCave: PL.inCave, hitR: PL.hitR } : null,
        hull: sc.hull ? { p: v3(hull.position), q: q4(hull.quaternion) } : null, ridge: ridge.on, draws: tape.draws, calls: tape.calls, after: state(def, units, foes, sky, PL) });
      tape = null;
    }
    // a gun knocked out and repaired, a ship sinking, a unit taken off the scene
    if (sc.knock && i === Math.round(sc.knock / dt)) { units[0].dead = true; if (units[0].mesh.userData.setState) units[0].mesh.userData.setState('destroyed'); }
    if (sc.knock && i === Math.round((sc.knock + 3) / dt)) { units[0].dead = false; if (units[0].mesh.userData.setState) units[0].mesh.userData.setState('intact'); }
  }
  def.reset();
  return { attach: attachDraws, frames, units: sc.units };
}
function foeSer(f) {
  return { key: f.player ? 'P' : f.sky ? 'S' : f.id, p: v3(f.p), v: v3(f.v), hp: num(f.hp), r: num(f.r), vis: num(f.vis), dead: !!f.dead, dying: !!f.dying, gone: !!f.gone };
}
function trackOf(m, foes, sky, PL) {
  if (m.decoy) return { k: 'bloomed' in m.decoy ? 'chaff' : 'flare', id: m.decoy.id };
  if (m.tp === PL.pos) return { k: 'P' };
  if (sky && m.tp === sky.p) return { k: 'S' };
  const f = foes.find(f => f.p === m.tp); if (f) return { k: 'U', id: f.id };
  throw new Error('a missile tracks something unknown');
}
function visSer(v) { if (!v) return null; const s = v.__st(); return { kind: v.kind, age: v.age, lastSet: v.lastSet, done: !!v.done, dead: !!v.dead, ...s }; }
function state(def, units, foes, sky, PL) {
  const ext = def.__st(), cs = CMM.__cm();
  return {
    launchFeedT: ext.launchFeedT, decoyFeedT: ext.decoyFeedT,
    units: units.filter(o => def.units.has(o)).map(o => {
      const D = o.def, ud = o.mesh.userData, B = D.beam;
      o.mesh.updateMatrixWorld(true);
      const pw = o.mesh.parent; const pp = new THREE.Vector3(), pq = new THREE.Quaternion(); pw.getWorldPosition(pp); pw.getWorldQuaternion(pq);
      const site = ud.launchers ? {
        launchers: ud.launchers.map(L => ({ state: L.state, azA: L.azA, elA: L.elA, want: L.want ? [L.want.az, L.want.el] : null, t: L.t, slide: L.slide, ok: L.ok, err: num(L.err), lamp: L.lamp.visible,
          msl: L.msl ? v3(L.msl.group.position) : null, rootY: L.root.position.y, azRot: rot(L.az.rotation), elRot: rot(L.el.rotation) })),
        loader: { state: ud.loader.state, t: ud.loader.t, tgt: ud.loader.tgt ? ud.launchers.indexOf(ud.loader.tgt) : null, pos: v3(ud.loader.pos), yawA: ud.loader.yawA, loaded: ud.loader.loaded,
          path: ud.loader.path ? ud.loader.path.map(v3) : null, rootP: v3(ud.loader.root.position), rootRy: ud.loader.root.rotation.y },
        fanY: ud.fan.root.position.y, dead: !!ud.dead } : null;
      return {
        id: o.id, type: D.type, side: D.side, dead: !!o.dead, ship: o.ship ? true : false, sinking: o.ship ? o.ship.sinking !== undefined : false,
        parent: { p: v3(pp), q: q4(pq) }, root: { p: v3(o.mesh.position), q: q4(o.mesh.quaternion) }, yawRot: rot(ud.yaw.rotation), pitchRot: rot(ud.pitch.rotation),
        D: { mode: D.mode, tgt: !!D.tgt, key: D.key === null ? null : D.key === 'P' || D.key === 'S' ? D.key : D.key.player ? 'P' : D.key.id, lockT: D.lockT, scanT: D.scanT, losT: D.losT, los: D.los, lostT: D.lostT, d: D.d,
          yaw: D.yaw, pitch: D.pitch, burstT: D.burstT, pauseT: D.pauseT, roundT: D.roundT, flakT: D.flakT, mslCd: D.mslCd, salvo: D.salvo, salvoT: D.salvoT, cell: D.cell, spin: D.spin, spinWas: D.spinWas,
          radarA: D.radarA, blink: D.blink, flashT: D.flashT, heat: D.heat, lastUpd: num(D.lastUpd), losWas: num(D.losWas), jamT: num(D.jamT), dwell: num(D.dwell), aim: D.aim ? v3(D.aim) : null,
          wy: num(D.wy), wp: num(D.wp), err: num(D.err), cellsSpent: num(D.cellsSpent), salvoWait: num(D.salvoWait), srT: num(D.srT), srSee: num(D.srSee) },
        beam: B ? { st: B.st, t: B.t, dwell: B.dwell, dmgAcc: B.dmgAcc, end: v3(B.end), len: B.len, blocked: B.blocked, smoke: num(B.smoke), line: B.line.visible, g: B.g.visible, spot: B.spot.visible } : null,
        tells: { radarRy: ud.radar ? ud.radar.rotation.y : null, dishRx: ud.dish ? ud.dish.rotation.x : null, dishRz: ud.dish ? ud.dish.rotation.z : null, spinRz: (ud.spin || []).map(s => s.rotation.z),
          flashes: (ud.flashes || []).map(f => [f.visible, f.rotation.z, f.scale.x]), lamp: ud.lamp ? ud.lamp.visible : null, covers: (ud.cells || []).map(c => c.cover.visible),
          glow: ud.glow ? [ud.glow.color.r, ud.glow.color.g, ud.glow.color.b] : null, fin: ud.finM ? [ud.finM.color.r, ud.finM.color.g, ud.finM.color.b] : null },
        site,
      };
    }),
    missiles: def.missiles.map(m => ({ p: v3(m.p), dir: v3(m.dir), spd: m.spd, age: m.age, type: m.launcher.def.type, side: m.side, launcher: m.launcher.id, key: m.key === null ? null : m.key === 'P' || m.key === 'S' ? m.key : m.key.id,
      tgt: m.tgt ? m.tgt.id : null, player: m.player, track: trackOf(m, foes, sky, PL), tp: [m.tp.x, m.tp.y, m.tp.z], tv: [m.tv.x, m.tv.y, m.tv.z], guided: m.guided, losT: m.losT, smokeT: m.smokeT, decoy: !!m.decoy,
      tried: m.cmTried ? [...m.cmTried] : [], vis: visSer(m.vis), flame: m.vis ? null : m.mesh.getObjectByName('flame').visible })),
    fading: ext.fading.map(visSer),
    cm: { flares: CM.flares.map(f => ({ ...f })), chaff: CM.chaff.map(c => ({ ...c })), smoke: CM.smoke.map(s => ({ ...s, col: [...s.col] })), stats: { ...CM.stats }, seq: cs.seq, np: cs.np, pool: cs.pool,
      rwr: { n: RWR.n, mode: RWR.mode, p: RWR.p, launch: RWR.launch, locked: !!RWR.locked, laser: RWR.laser, t: RWR.t } },
  };
}

// the scenarios
const scenarios = [];
const msl = ty => !!DEF[ty].msl;
for (const ty of ['vads', 'shilka', 'ciws', 'sparrow', 'talon', 'lance', 'talonm', 'lancem']) {
  scenarios.push({ name: `${ty}.bench`, terrain: 'bench', secs: 24, units: [{ type: ty, x: 0, z: 0 }], foes: [{ p: [0, 20, msl(ty) ? -100 : -35], v: [0, 0, 0] }, { p: [60, 35, -60], v: [-3, 0.2, 2] }] });
  const ship = ty === 'ciws' || ty === 'sparrow' || ty === 'talonm' || ty === 'lancem';
  scenarios.push({ name: `${ty}.war`, terrain: 'hills', secs: 30, fx: true, seat: !ship, hull: ship, pad: [10, -15], sky: DEF[ty].side === 2, smokeAt: 14, smoke: [-30, -70], kill: 18, knock: ty === 'talon' || ty === 'shilka' ? 9 : 0,
    player: { cx: 0, cz: -20, R: msl(ty) ? 140 : 70, h: msl(ty) ? 70 : 45, w: 0.09 },
    units: ship ? [{ type: ty, ship: true, x: 6, y: 9, z: -20, ry: 0.4 }, { type: ty, ship: true, x: -6, y: 9, z: 25, ry: -2.6 }] : [{ type: ty, x: 10 + 15, z: -15 }, { type: ty, x: 10 - 22, z: -15 + 3 }],
    foes: [{ p: [-90, 40, -50], v: [6, 0, 2] }, { p: [120, 30, 40], v: [-5, 0.5, -3], extra: { r: 4 } }] });
}
scenarios.push({ name: 'sa2.bench', terrain: 'flat', secs: 60, units: [{ type: 'sa2', x: 0, z: 0, ry: 0 }], foes: [{ p: [0, 450, -1500], v: [120, 0, 0] }, { p: [0, 30, -1200], v: [0, 0, 0] }] });
scenarios.push({ name: 'sa2.war', terrain: 'hills', secs: 70, fx: true, seat: true, pad: [10, -15], sky: false, units: [{ type: 'sa2', x: 160, z: -80, ry: 0.7 }],
  player: { cx: 300, cz: -900, R: 700, h: 420, w: 0.012 }, chaffFrom: 45, foes: [{ p: [0, 600, -1800], v: [60, 0, 20] }] });

const cases = [];
for (const sc of scenarios) {
  sc.every = sc.units[0].type === 'sa2' ? 8 : sc.fx ? 6 : 4;
  const out = runScenario(sc);
  cases.push({ name: sc.name, input: { fx: !!sc.fx, player: !!sc.player, hitTest: !!sc.fx, terrain: sc.terrain, units: out.units, seat: !!sc.seat }, output: { attach: out.attach, frames: out.frames } });
}
Math.random = g0;
report(writeGolden('war/defence.json', { module: 'units/defence/brain', seed: SEED, DEF, cases }));
