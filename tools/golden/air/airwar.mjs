#!/usr/bin/env node
// Golden traces for the air war: game/js/units/air/airwar.js createAirWar (all but the models, the scene, pose's
// exhaust and vapour particles and the sound). Rust side: native/crates/ngc-air/src/airwar.rs, test
// native/crates/ngc-air/tests/airwar_golden.rs.
//
//   node tools/golden/air/airwar.mjs
//
// The real airwar.js on the real flight models and AI pilots, in a stub war (as tools/golden/war/strike.mjs does it):
// W is a plain object whose every call the air war makes is recorded in order with its answer (hooks: shoot, damage,
// blast, hear, boomAt, feed, the particles and sounds, orderCarrier, addScore, W.units' push / splice as 'activate' /
// 'deactivate', allow, gateMsg, spendable, shipAt, deckHooks.recovery, and the deck crew: request, an entry's state,
// place, cancel, deckClear, wantT). The terrain (hills over a sea at -30), the ships' decks (deckY, surfVel) and the
// islands are rebuilt by the Rust test from the record. The deck crew (naval deckops.js) is a stub that spots two jets,
// tows nothing (a spotted jet holds its spot: A.tow), hooks the first one up after 3 s and calls onAirborne when the
// shot is over. The models are stubbed by an instrument patch of airwar.js's imports (a group with no nozzles, no
// wingtips: pose draws no particle that needs them); the escort's TOMCAT gets the same mulberry32(modex) with a
// readable state (trackedRng). Each record: one call of AW.update / frame / think / sendEscort / deckLaunch or one of
// the deck's callbacks, with the air war's state, the unit's (the pilot, its FD and airframe, or the drone), the war's
// air units, W's views, the hooks and the dice; and the states after.
import { writeGolden, report, game } from '../lib.mjs';
import { instrument } from './_support/instrument.mjs';
import { trackedRng } from './_support/airframe.mjs';
import { plSnapOf, fdState, snapA } from './_support/pilotsnap.mjs';
import { seedRandom } from '../lib.mjs';

const THREE = await import('three');
instrument({ 'units/air/airwar.js': [
  ["import { buildTomcatModel } from './tomcatmodel.js';", 'const buildTomcatModel = (...a) => globalThis.__model(...a);'],
  ["import { mergeUnit } from '../../renderkit/merge.js';", 'const mergeUnit = () => {};'],
  ["import { buildShrikeModel, buildReaperModel, buildShahedModel } from './rwmodel.js';", 'const buildShrikeModel = () => globalThis.__model(), buildReaperModel = () => globalThis.__model(), buildShahedModel = () => globalThis.__model();'],
  ["import { createAirSound } from './airsound.js';", 'const createAirSound = () => ({ update() {}, silence() {} });'],
  ["mergeUnit(model.group, [model], { name: 'tomcat' });", "A.rng = globalThis.__rng(modex); mergeUnit(model.group, [model], { name: 'tomcat' });"],
] });
// (a plain object: a THREE.Group's uuid would draw four dice)
globalThis.__model = () => ({ group: { position: { copy() {} }, quaternion: { copy() {} }, rotation: { set() {} }, updateMatrixWorld() {} }, animate() {} });
globalThis.__rng = s => trackedRng(s);
const { createAirWar } = await game('units/air/airwar.js');
const { cv41Edge, CV41_PLAN } = await game('units/naval/cv41plan.js');

const DT = 1 / 60, DECK = 8;
seedRandom(0xa1);   // Math.random (mulberry32), each draw recorded below
const draws = [];
const seeded = Math.random; Math.random = () => { const r = seeded(); draws.push(r); return r; };
const hooks = [];
let recOn = 0;
const rec = (...a) => { if (recOn) hooks.push(a); };
const v3 = v => [v.x, v.y, v.z];
const ids = new WeakMap(); let nextId = 1;
const idOf = o => { if (!o) return null; if (!ids.has(o)) ids.set(o, nextId++); return ids.get(o); };

// ------------------------------------------------------------------------------------------------ the world
// islands: gaussian hills over a sea floor at -30 (the Rust test rebuilds terrainH from `hills`)
const HILLS = [[3000, -6000, 90, 160000, 'IRONHOLD', 2, 'base'], [-2500, -4000, 70, 120000, 'RED-2', 2, 'town'],
  [1500, -1500, 60, 90000, 'BLUE-1', 1, 'town'], [-1500, 1500, 55, 90000, 'HQ', 1, 'hq'], [40, -320, 45, 4000, 'ROCK', 0, 'rock']];
const terrainH = (x, z) => { let h = -30; for (const [x0, z0, hh, s] of HILLS) h += hh * Math.exp(-((x - x0) * (x - x0) + (z - z0) * (z - z0)) / s); return h; };
const isWater = (x, z) => terrainH(x, z) < 0;
function makeShip(name, side, x, z, yaw, speed) {
  return { name, side, type: 'carrier', p: new THREE.Vector3(x, 0, z), yaw, speed, v: new THREE.Vector3(-Math.sin(yaw) * speed, 0, -Math.cos(yaw) * speed), w: 0, dims: { L: 200 }, hp: 100, hpMax: 100 };
}
// a deck: the carrierWorld box (120 x 28, the bow tapering), 8 m up; `pad` widens it (W.deckY(x, z, pad))
function deckOf(c, x, z, pad = 0) {   // pilot.mjs's carrierWorld deck (the angled deck's sponson, the island), the box widened by pad
  const dx = x - c.p.x, dz = z - c.p.z, co = Math.cos(c.yaw), si = Math.sin(c.yaw), lx = dx * co - dz * si, lz = dx * si + dz * co;
  let hw = 14 * 0.97 + pad, h = -1e9; if (lz < -44) hw *= Math.max(0, (lz + 66) / 22);
  if (Math.abs(lx) < hw && lz > -66 - pad && lz < 60 + pad) h = DECK;
  if (lz >= -25 && lz <= 22 && lx < 0 && lx > Math.min(-hw, cv41Edge(lz)[0] * 0.985)) h = DECK;
  if (Math.abs(lx - 10.5) < 2.9 && Math.abs(lz - 6) < 9) h = DECK + 17;
  return h === -1e9 ? h : h + c.p.y;
}
function makeWorld() {
  const W = {};
  class Units extends Array {
    static get [Symbol.species]() { return Array; }
    push(...a) { for (const u of a) rec('activate', idOf(u)); return super.push(...a); }
    splice(i, n, ...a) { const r = super.splice(i, n, ...a); for (const u of r) rec('deactivate', idOf(u)); return r; }
  }
  W.units = new Units(); W.proj = []; W.time = 0;
  W.carrier = makeShip('ALBATROSS', 1, 0, 0, 0, 6); W.enemyCarrier = makeShip('KRAKEN', 2, 400, -9000, Math.PI, 4);
  Array.prototype.push.call(W.units, W.carrier, W.enemyCarrier);
  W.islands = HILLS.filter(h => h[5] > 0).map(([x, z, hh, s, name, owner, kind]) => ({ name, owner, kind, x, z, pad: { x: x + 60, h: terrainH(x + 60, z + 40), z: z + 40 },
    structs: kind === 'hq' ? [] : [{ x: x - 40, y: terrainH(x - 40, z), z, dead: false, kind: 'aa' }, { x: x + 30, y: terrainH(x + 30, z + 30), z: z + 30, dead: false, kind: 'depot' }] }));
  W.P = { mat: 400 }; W.E = { mat: 500 };
  W.deckY = (x, z, pad) => Math.max(...[W.carrier, W.enemyCarrier].filter(Boolean).map(c => deckOf(c, x, z, pad || 0)));
  W.surfVel = (x, z) => { for (const c of [W.carrier, W.enemyCarrier]) if (c && deckOf(c, x, z) > 0) return { vx: c.v.x, vz: c.v.z, w: c.w || 0, cx: c.p.x, cz: c.p.z }; return null; };
  W.shipAt = (x, z) => { const s = [W.carrier, W.enemyCarrier].find(c => c && deckOf(c, x, z, 2) > 0) || null; rec('shipAt', x, z, s ? idOf(s) : null); return s; };
  W.orderCarrier = (x, z) => { rec('orderCarrier', x, z); W.carrier.goal = { x, z }; };
  W.allowed = true; W.allow = (side, k) => { rec('allow', side, k, W.allowed); return W.allowed; };
  W.gateMsg = (side, k) => { const m = `${k.toUpperCase()} NOT RESEARCHED`; rec('gateMsg', side, k, m); return m; };
  W.spendable = side => { const v = side === 2 ? W.E.mat : W.P.mat; rec('spendable', side, v); return v; };
  W.recovery = false; W.deckHooks = { recovery: () => { rec('recovery', W.recovery); return W.recovery; } };
  // the deck crew
  const D = W.deck = { entries: [], seq: 0, wantT: -1, foul: '' };
  Object.defineProperty(D, 'wantT', { get() { return this._wantT; }, set(v) { this._wantT = v; } });   // (state: compared after the call)
  D._wantT = -1;
  D.deckClear = () => D.foul;   // (a read of the deck's state: in the record's input)
  const order = () => D.entries.filter(e => e._state !== 'gone').sort((a, b) => a.seq - b.seq);
  D.place = e => { const n = order().indexOf(e) + 1; rec('place', e ? e.id : null, n); return n; };
  const spotted = () => D.entries.filter(e => e._state === 'spot').length;
  function entry(r) {
    const e = { ...r, id: 100 + ++D.seq, seq: D.seq, t: 0, _state: 'hangar' };
    Object.defineProperty(e, 'state', { get() { if (recOn) rec('deckState', e.id, e._state); return e._state; }, set(v) { e._state = v; } });
    return e;
  }
  D.request = r => {
    const e = entry(r); D.entries.push(e);
    const n = spotted(), spot = n < 2 && W.carrier && W.carrier.sinking === undefined;
    const tow = spot ? { lx: -6 + 12 * n, lz: 30, hdg: 0, v: 0 } : null;
    rec('request', r.name, r.kind, e.id, spot, tow);
    if (spot) { e._state = 'spot'; e.A.tow = { ...tow }; e.A.cat = null; e.onSpot && e.onSpot(e); }
    return e;
  };
  D.cancel = (e, why = '') => { const i = D.entries.indexOf(e); if (i < 0) return; rec('cancel', e.id, why); D.entries.splice(i, 1); if (e.A.tow) e.A.tow = null; e.onCancel && e.onCancel(e, why); };
  D.update = dt => {
    if (!W.carrier || W.carrier.sinking !== undefined) { for (const e of D.entries.slice()) D.cancel(e, 'NO DECK'); return; }
    for (const e of D.entries.slice()) {
      e.t += dt;
      if (e._state === 'hangar' && spotted() < 2) { e._state = 'spot'; e.t = 0; e.A.tow = { lx: -6, lz: 30, hdg: 0, v: 0 }; e.A.cat = null; e.onSpot && e.onSpot(e); }
      else if (e._state === 'spot' && e.t > 3 && order()[0] === e && !D.entries.some(o => o._state === 'oncat')) {
        e.A.tow = null; if (e.attach(e)) { e._state = 'oncat'; e.t = 0; } else { e._state = 'hangar'; e.onUnspot && e.onUnspot(e); }
      } else if (e._state === 'oncat' && e.t > 0.5 && !e.A.cat) { e._state = 'gone'; D.entries.splice(D.entries.indexOf(e), 1); e.onAirborne && e.onAirborne(e); }
    }
  };
  return W;
}
function makeH(W) {
  const ear = () => W.carrier ? W.carrier.p : { x: 0, y: 0, z: 0 };
  return {
    CARRIER: { DECK }, COST_ESCORT: 40,
    shoot: (kind, side, x, y, z, vx, vy, vz, life, extra) => {
      rec('shoot', kind, side, [x, y, z], [vx, vy, vz], life, extra ? [idOf(extra.tgt), extra.spd] : null);
      if (kind === 'aam') W.proj.push({ kind, side, p: new THREE.Vector3(x, y, z), v: new THREE.Vector3(vx, vy, vz), life, ...extra });
    },
    damage: (s, amt, k) => { rec('damage', idOf(s), amt, k); s.hp -= amt; },
    blast: (x, y, z, r, d, s) => rec('blast', x, y, z, r, d, s),
    hear: (x, y, z, r) => { const e = ear(), d = Math.hypot(x - e.x, y - (e.y || 0), z - e.z), g = Math.max(0, 1 - d / r); rec('hear', x, y, z, r, g); return g; },
    boomAt: (x, y, z, s) => rec('boomAt', x, y, z, s),
    feed: (m, k) => rec('feed', m, k ?? ''),
  };
}
function makeCtx() {
  const pool = name => ({ spawn: (...a) => rec('fx', name, a) });
  const fx = { add: pool('add'), mix: pool('mix'), flash: (...a) => rec('fx', 'flash', a), trail: (...a) => rec('fx', 'trail', a),
    explode: (x, y, z, s, q) => rec('fx', 'explode', [x, y, z, s, q.debris, q.crater, q.fire]) };
  const sfx = new Proxy({}, { get: (t, k) => (k === 'ctx' ? null : (...a) => rec('sfx', k, a)) });
  return { scene: { add() {}, remove() {} }, fx, sfx, terrainH, isWater, addScore: n => rec('addScore', n) };
}

// ------------------------------------------------------------------------------------------------ snapshots
const opt = v => (v === undefined ? null : v);
const shipSnap = c => ({ id: idOf(c), side: c.side, p: v3(c.p), yaw: c.yaw, v: v3(c.v), speed: c.speed, w: c.w || 0, sinking: c.sinking !== undefined, skyUp: !!(c.sky && c.sky.up), recoveryTurn: opt(c.recoveryTurn) });
const droneSnap = D => ({ pos: v3(D.pos), V: D.V, gam: D.gam, hdg: D.hdg, bank: D.bank, n: D.n, eas: D.eas, t: D.t, dead: D.dead, thrust: D.thrust, vel: v3(D.vel), ctl: { ...D.ctl }, diving: opt(D.diving) });
let Wcur = null;
function anchorOf(P) {
  if (!P.anchor) return null;
  for (const c of [Wcur.carrier, Wcur.enemyCarrier]) if (c && P.anchor === c.p) return { ship: idOf(c) };
  return { x: P.anchor.x, y: opt(P.anchor.y), z: P.anchor.z };
}
function unitSnap(u) {
  const o = { id: idOf(u), type: u.type, side: u.side, yaw: u.yaw, hp: u.hp, hpMax: u.hpMax, r: u.r, cd: opt(u.cd), ph: opt(u.ph), name: u.name,
    cap: u.cap ? { name: u.cap.name, pad: { ...u.cap.pad } } : null, decoys: opt(u.decoys),
    home: u.home ? { x: u.home.x, y: u.home.y, z: u.home.z, yaw: u.home.yaw, ship: u.home.ship ? idOf(u.home.ship) : null } : null,
    tgt: u.tgt ? { ship: u.tgt.ship ? idOf(u.tgt.ship) : null, x: u.tgt.x, y: u.tgt.y, z: u.tgt.z, island: u.tgt.I ? u.tgt.I.name : null } : null,
    delay: opt(u.delay), deckE: u.deckE ? u.deckE.id : null, deckWhat: opt(u.__what), catT: opt(u.catT), turnT: opt(u.turnT), recT: opt(u.recT),
    goingHome: !!u.goingHome, ejected: !!u.ejected, dying: !!u.dying, dead: !!u.dead, gone: !!u.gone, stowed: !!u.stowed, toldDown: !!u.toldDown };
  if (u.ai) o.ai = { pl: plSnapOf(u.ai, idOf), fd: fdState(u.ai.FD), A: snapA(u.sim), anchor: anchorOf(u.ai), radar: u.ai.T.radar, log: u.ai.log.slice(-4).map(l => l.msg) };
  if (u.drone) o.drone = droneSnap(u.drone);
  return o;
}
const viewOf = u => ({ id: idOf(u), side: u.side, type: u.type, p: v3(u.p), v: u.v ? v3(u.v) : [0, 0, 0], dims: !!u.dims, dead: !!u.dead, dying: !!u.dying, gone: !!u.gone, air: !!u.air, needsLane: !!(u.ai && u.ai.needsLane) });
const aamSnap = b => ({ id: idOf(b), side: b.side, p: v3(b.p), v: v3(b.v), tgt: b.tgt ? idOf(b.tgt) : null });
function awSnap(AW) {
  return { pending: AW.pending.map(unitSnap), queue: AW.queue, lastCat: AW.lastCat, modex: AW.modex, spot: AW.spot ? { t: AW.spot.t, ship: idOf(AW.spot.ship) } : null,
    shrikeT: AW.shrikeT, reaperT: AW.reaperT, shahedT: AW.shahedT, laneCheck: opt(AW.laneCheck), pl: AW.pl ? plView(AW.pl) : null };
}
const plView = pl => ({ alive: pl.alive, inCave: pl.inCave, pos: v3(pl.pos), vel: v3(pl.vel) });
function worldIn(W) {
  return { time: W.time, units: W.units.map(viewOf), aams: W.proj.filter(b => b.kind === 'aam').map(aamSnap), carrier: W.carrier ? shipSnap(W.carrier) : null,
    enemy: W.enemyCarrier ? shipSnap(W.enemyCarrier) : null, islands: W.islands.map(I => ({ name: I.name, owner: I.owner, kind: I.kind, x: I.x, z: I.z, pad: { ...I.pad }, structs: I.structs.map(s => ({ ...s })) })),
    mat: [W.P.mat, W.E.mat], deck: !!W.deck, wantT: W.deck._wantT, deckFoul: W.deck.foul, nextId };
}
const warUnits = W => W.units.filter(u => u.air && (u.sim || u.drone)).map(unitSnap);

// ------------------------------------------------------------------------------------------------ the recorder
const argOf = v => (v === undefined ? null : v && (v.sim || v.drone) ? idOf(v) : v && v.pad && v.structs ? v.name : v && v.A && v.seq !== undefined ? v.id : v && v.pos && v.vel ? plView(v) : v);
const cases = [];
function run(name, { secs, setup, script, every = 90, cap = 900 }) {
  const W = makeWorld(); Wcur = W;
  const H = makeH(W), ctx = makeCtx();
  const AW = createAirWar(W, ctx, H);
  const c = { name, input: { hills: HILLS.map(h => h.slice(0, 4)), deck: DECK, costEscort: H.COST_ESCORT }, calls: [] }; cases.push(c);
  const n = {}, kept = { news: {}, shot: {}, s: {} };
  let depth = 0;
  const call = (label, fn, args, unit, keepAll) => {
    if (depth > 0) return fn(...args);
    hooks.length = 0; draws.length = 0; recOn = 1;
    const before = { aw: awSnap(AW), unit: unit ? unitSnap(unit) : null, war: unit ? null : warUnits(W), in: worldIn(W) };
    depth++; let ret; try { ret = fn(...args); } finally { depth--; recOn = 0; }
    const after = { aw: awSnap(AW), unit: unit ? unitSnap(unit) : null, war: unit ? null : warUnits(W), mat: [W.P.mat, W.E.mat], carrier: W.carrier ? shipSnap(W.carrier) : null, wantT: W.deck._wantT };
    const key = label + (unit ? unit.type : ''), k = n[key] = (n[key] || 0) + 1;
    const news = hooks.some(h => !['hear', 'fx', 'sfx', 'deckClear', 'spendable', 'allow', 'shoot', 'wantDeck', 'recovery', 'place', 'deckState'].includes(h[0])) || (unit && before.unit.ai && before.unit.ai.pl.state !== after.unit.ai.pl.state) || (unit && ['dead', 'dying', 'goingHome', 'stowed', 'ejected'].some(f => before.unit[f] !== after.unit[f]));
    const shot = hooks.some(h => h[0] === 'shoot');
    const take = keepAll || W.__keep > 0 || (news && (kept.news[key] = (kept.news[key] || 0) + 1) <= 40) || (shot && (kept.shot[key] = (kept.shot[key] || 0) + 1) <= 12) || (k % every === 1 && (kept.s[key] = (kept.s[key] || 0) + 1) <= 30);
    if (take && c.calls.length < cap) {
      c.calls.push({ fn: label, args: JSON.parse(JSON.stringify(args.map(argOf))), before, after, hooks: JSON.parse(JSON.stringify(hooks)), draws: [...draws],
        ret: ret === undefined ? null : typeof ret === 'object' ? (ret && ret.id !== undefined ? ret.id : Array.isArray(ret) ? ret.map(idOf) : null) : ret });
    }
    return ret;
  };
  // the deck's callbacks and the API, recorded
  const dl = AW.deckLaunch;
  AW.deckLaunch = (u, opts = {}) => {
    u.__what = opts.what;
    return call('deckLaunch', dl, [u, opts], null, true);
  };
  const req = W.deck.request;
  W.deck.request = r => {
    const u = W.units.find(x => x.sim === r.A) || AW.pending.find(x => x.sim === r.A);
    for (const cb of ['attach', 'onSpot', 'onUnspot', 'onAirborne', 'onCancel']) {
      const f = r[cb]; if (!f) continue;
      r[cb] = (...a) => call('deck.' + cb, (...b) => f(...b), cb === 'onCancel' ? [a[0], a[1]] : [a[0]], u, true);
    }
    return req(r);
  };
  for (const fn of ['sendEscort', 'think', 'frame', 'update', 'salvo', 'spawnShrike', 'spawnReaper']) {
    const f = AW[fn];
    AW[fn] = (...a) => call(fn, f, a, fn === 'update' ? a[0] : null, fn !== 'update' && fn !== 'frame');
  }
  const pl = { alive: true, inCave: false, pos: new THREE.Vector3(600, 900, -7000), vel: new THREE.Vector3(0, 0, 120) };
  setup && setup(W, AW, pl);
  let thinkT = 0;
  for (let t = 0; t < secs; t += DT) {
    script && script(t, W, AW, pl);
    for (const u of W.units.slice()) {   // war.js updateAir: a dying aircraft falls (the war's), the others are the air war's
      if (!(u.sim || u.drone) || u.dead || !W.units.includes(u)) continue;
      if (u.ph !== undefined) u.ph += DT;
      if (u.dying) { u.v.y -= 15 * DT; u.p.addScaledVector(u.v, DT); if (u.p.y < Math.max(terrainH(u.p.x, u.p.z), 0, W.deckY(u.p.x, u.p.z)) + 0.5) u.dead = true; continue; }
      AW.update(u, DT, pl);
    }
    for (const u of W.units.slice()) if (u.dead) Array.prototype.splice.call(W.units, W.units.indexOf(u), 1);
    if ((thinkT += DT) >= 2) { thinkT -= 2; AW.think(pl); }
    AW.frame(DT, pl);
    W.deck.update(DT);
    for (const s of [W.carrier, W.enemyCarrier]) if (s) {
      if (s.goal) { const want = Math.atan2(-(s.goal.x - s.p.x), -(s.goal.z - s.p.z)); let d = want - s.yaw; d = Math.atan2(Math.sin(d), Math.cos(d)); const dy = Math.max(-0.05 * DT, Math.min(0.05 * DT, d)); s.yaw += dy; s.w = dy / DT; if (Math.abs(d) < 1e-3) s.goal = null; } else s.w = 0;
      s.v.set(-Math.sin(s.yaw) * s.speed, 0, -Math.cos(s.yaw) * s.speed); s.p.addScaledVector(s.v, DT);
    }
    for (const b of W.proj.slice()) { b.p.addScaledVector(b.v, DT); b.age = (b.age || 0) + DT; if (b.age > b.life) W.proj.splice(W.proj.indexOf(b), 1); }
    pl.pos.addScaledVector(pl.vel, DT);
    W.time += DT;
    if (W.__keep > 0) W.__keep--;
  }
  console.error(`  ${name}: ${c.calls.length} calls`, Object.entries(n).map(([k, v]) => `${k} ${v}`).join(', '));
}

// ------------------------------------------------------------------------------------------------ the war
run('escorts, the enemy air arm, salvos', {
  secs: 200, every: 240, cap: 2400,
  setup: (W, AW) => {
    AW.shrikeT = 30; AW.reaperT = 44; AW.shahedT = 60;
    W.allowed = false; AW.sendEscort(null); W.allowed = true;
    AW.sendEscort(null); AW.sendEscort(W.islands.find(I => I.name === 'BLUE-1'));
    const m = W.P.mat; W.P.mat = 10; AW.sendEscort(null); W.P.mat = m;
    AW.sendEscort(null); AW.sendEscort(null);
  },
  script: (t, W, AW, pl) => {
    const at = a => Math.abs(t - a) < DT / 2;
    const esc = W.units.filter(u => u.type === 'escort' && !u.dying && !u.dead);
    if (at(25)) W.recovery = true; if (at(31)) W.recovery = false;
    if (at(40) && esc[0]) esc[0].sim.fuel = 900;   // bingo
    if (at(70)) { const s = W.units.find(u => u.type === 'shrike' && !u.dying); if (s) { s.hp = 0; s.dying = true; } }
    if (at(90)) { const s = W.units.find(u => u.type === 'shrike' && !u.dying); if (s) s.sim.fuel = 210; }
    if (at(120) && esc[1]) { esc[1].sim.fuel = 0; for (const e of esc[1].sim.eng) e.run = false; }
    if (at(140)) { const r = W.units.find(u => u.type === 'reaper' && !u.dying); if (r) { r.hp = 0; r.dying = true; } }
    if (at(150)) { const e = W.units.find(u => u.type === 'escort' && !u.dying && !u.sim.onGround); if (e) { e.hp = 1; } }
    if (at(160)) { const e = W.units.find(u => u.type === 'escort' && !u.dying && !u.sim.onGround && u.hp === 1); if (e) { e.hp = 0; e.dying = true; } }
    if (at(165)) W.deck.foul = 'FOUL'; if (at(175)) W.deck.foul = '';
    if (at(100)) pl.alive = false; if (at(110)) pl.alive = true;
    void AW;
  },
});
run('the deck: lost on a spot, no deck', {
  secs: 12, every: 30,
  setup: (W, AW) => { AW.shrikeT = 1e9; AW.reaperT = 1e9; AW.shahedT = 1e9; AW.sendEscort(null); AW.sendEscort(null); AW.sendEscort(null); },
  script: (t, W) => {
    const at = a => Math.abs(t - a) < DT / 2;
    if (at(1)) { const u = W.units.find(x => x.type === 'escort' && x.deckE && x.sim.tow); if (u) u.sim.dead = 'crash'; }
    if (at(8)) W.carrier.sinking = 0;
  },
});
run('a spotted ship, a salvo, a shrike home', {
  secs: 95, every: 120,
  setup: (W, AW) => {
    W.carrier.p.set(-2500, 0, -2800); W.enemyCarrier.p.set(-600, 0, -1800);
    AW.shrikeT = 2; AW.reaperT = 2; AW.shahedT = 8;
  },
  script: (t, W) => {
    const at = a => Math.abs(t - a) < DT / 2;
    if (at(2.1)) { const s = W.units.find(u => u.type === 'shrike'); if (s) s.sim.fuel = 100; }
    if (at(3)) { const r = W.units.find(u => u.type === 'reaper'); if (r) { r.sim.pos.set(W.carrier.p.x + 300, 230, W.carrier.p.z + 100); } }
  },
});
run('a recovery: the lane, the trap', {
  secs: 160, every: 120,
  setup: (W, AW) => {
    W.carrier.p.set(-1500, 0, 1100); W.carrier.speed = 5;   // (HQ's hill 400 m astern: the approach is blocked) AW.shrikeT = 1e9; AW.reaperT = 1e9; AW.shahedT = 1e9;
    AW.sendEscort(null); W.recovery = true;
  },
  script: (t, W) => {
    const at = a => Math.abs(t - a) < DT / 2;
    if (at(3)) W.recovery = false;
    if (at(45)) {
      const u = W.units.find(x => x.type === 'escort'); const c = W.carrier;
      if (u && !u.sim.onGround) {
        const A = u.sim, y = c.yaw, bx = Math.sin(y), bz = Math.cos(y);
        A.reset(c.p.x + bx * 2400 - bz * 20, 0, c.p.z + bz * 2400 + bx * 20, y, { running: true, airborne: true, alt: 120, speed: 70 });
        for (const e of A.eng) e.n = 0.85; A.fuel = 3000; u.ai.spawnAir('rtb');
      }
    }
  },
});
run('probes: low fuel, the REAPER\'s 600 m, the recovery turn\'s 30 s', {
  secs: 12, every: 60,
  setup: (W, AW) => { W.carrier.p.set(-1500, 0, 1100); W.carrier.speed = 5; W.enemyCarrier.p.set(-600, 0, -1800); AW.shrikeT = 1; AW.reaperT = 1; AW.shahedT = 1e9; W.recovery = true; },
  script: (t, W, AW) => {
    const at = a => Math.abs(t - a) < DT / 2;
    const s = W.units.find(u => u.type === 'shrike'), r = W.units.find(u => u.type === 'reaper'), c = W.carrier;
    if (at(2.5) && s) { s.sim.fuel = 220.0001; W.__keep = 3; }   // just above the SHRIKE's 220 kg: home on a later frame's burn (these frames kept)
    if (r && (at(3) || at(5))) { const d = at(3) ? 600.02 : 599.98; r.sim.pos.set(c.p.x + d, 230, c.p.z); r.sim.vel.set(0, 0, 0); W.__keep = 1; }
    // the recovery turn waits 30 s: a lane check just inside, then just past it
    if (AW.laneCheck !== undefined && AW.laneCheck - DT <= 0 && t > 1) { c.recoveryTurn = W.time - (t < 5 ? 29.99 : 30.01); W.__keep = 1; }
  },
});
run('a merge: the escort against two SHRIKEs', {
  secs: 70, every: 60,
  setup: (W, AW) => { W.enemyCarrier.p.set(0, 0, -7000); AW.shrikeT = 1e9; AW.reaperT = 1e9; AW.shahedT = 1e9; AW.sendEscort(null); },
  script: (t, W, AW) => {
    const at = a => Math.abs(t - a) < DT / 2;
    if (at(8)) AW.shrikeT = 0.5;
    if (at(10)) {
      const e = W.units.find(u => u.type === 'escort');
      if (e) { e.sim.reset(200, 0, -5600, 0, { running: true, airborne: true, alt: 300, speed: 180 }); for (const g of e.sim.eng) g.n = 0.95; e.ai.spawnAir('cap'); }
    }
  },
});
let total = 0; for (const c of cases) total += c.calls.length;
console.error(`airwar: ${cases.length} cases, ${total} recorded calls`);
report(writeGolden('air/airwar.json', { module: 'airwar.js createAirWar', cv41: { z0: CV41_PLAN.z0, dz: CV41_PLAN.dz, port: CV41_PLAN.port }, cases }));
