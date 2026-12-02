#!/usr/bin/env node
// Golden traces for the AI pilot of the airframe sims (game/js/units/air/pilot.js: createPilot, recoveryCourse).
// Rust side: native/crates/ngc-air/src/pilot.rs, test native/crates/ngc-air/tests/pilot_golden.rs.
//
//   node tools/golden/air/pilot.mjs
//
// The pilot is flown through tools/airbench.mjs's own scenarios (the Tomcat sortie off the carrier, the wave-off and
// the bolter, the ridge, the REAPER orbit, the BVR and merge fights against the SHRIKE with the bench's game-level
// weapons, the SHAHED salvo) plus corners the bench does not reach (a foul deck, wantDeck, a held cat, a straight-in,
// high ground on the final, a terrain wave-off, a strike, no carrier, death). PL.update is wrapped: a sampled call is
// recorded with the pilot's complete state (every field it adds to PL on first use, the terrain look-ahead cache), the
// FD's and the airframe's state, and a description of the world the Rust test rebuilds (the carrier as numbers, the
// terrain by kind, the foes and missiles as snapshots identified by ids, inFlight, the deck callbacks) before it; and
// after it, the same states, the events, every env.fire call and every message said.
import { writeGolden, report, seedRandom } from '../lib.mjs';
import { snap, trackedRng, game } from './_support/airframe.mjs';
import { plSnapOf, fdState } from './_support/pilotsnap.mjs';

const THREE = await import('three');
const { createTomcatSim, STATIONS } = await game('units/air/tomcatfm.js');
const { createPilot, recoveryCourse } = await game('units/air/pilot.js');
const { cv41Edge, CV41_PLAN } = await game('units/naval/cv41plan.js');
const { homeAAM, AAM, decoyCheck } = await game('units/air/gameproj.js');
const rw = await game('units/air/rwfm.js');
const G = 9.0, DT = 1 / 60;
const cases = [];

// ------------------------------------------------------------------------------------------------ identities
const ids = new WeakMap(); let nextId = 1;
const idOf = o => { if (!o) return null; if (!ids.has(o)) ids.set(o, nextId++); return ids.get(o); };
const v3 = v => [v.x, v.y, v.z];
// JSON cannot carry the sign of a zero, and atan2 reads it (a jet flying due north has vel.x = -0: the look-ahead
// cache keys it -63, not 63): the negative zeros of the airframe's vectors and the contacts' are listed by name
const negz = (o, keys) => { const z = []; for (const k of keys) { const v = o[k]; for (const c of ['x', 'y', 'z', 'w']) if (Object.is(v[c], -0)) z.push(k + '.' + c); } return z; };
const snapA = A => { const s = snap(A), z = negz(A, ['pos', 'vel', 'w', 'q']); if (z.length) s.negz = z; return s; };
const contact = c => { const o = { id: idOf(c), p: v3(c.p), v: v3(c.v), air: !!c.air, dead: !!c.dead, dying: !!c.dying, gone: !!c.gone, aam: c.kind === 'aam' };
  const z = negz(c, ['p', 'v']); if (z.length) o.negz = z;
  if (c.tgt !== undefined) o.tgt = idOf(c.tgt); if (c.type !== undefined) o.type = c.type; return o; };

// ------------------------------------------------------------------------------------------------ terrains
const ridge = (x, z) => 700 * Math.exp(-((z + 2200) ** 2) / (2 * 300 ** 2)) * (1 - Math.min(1, Math.abs(x) / 4000)) + 50 * Math.exp(-((x - 300) ** 2 + (z + 900) ** 2) / 20000);
/** hills: a sea floor at -30 with gaussian islands [x, z, h, s] (the Rust test sums them in the same order) */
const hills = H => (x, z) => { let h = -30; for (const [x0, z0, hh, s] of H) h += hh * Math.exp(-((x - x0) * (x - x0) + (z - z0) * (z - z0)) / s); return h; };

// ------------------------------------------------------------------------------------------------ worlds (airbench)
function carrierWorld(c, terrain = () => 0, tdesc = { kind: 'flat' }) {
  const loc = (x, z) => { const dx = x - c.x, dz = z - c.z, co = Math.cos(c.yaw), si = Math.sin(c.yaw); return [dx * co - dz * si, dx * si + dz * co]; };
  const deckAt = (x, z) => {
    const [lx, lz] = loc(x, z); let hw = 14 * 0.97, h = -1e9; if (lz < -44) hw *= Math.max(0, (lz + 66) / 22);
    if (Math.abs(lx) < hw && lz > -66 && lz < 60) h = 8;
    if (lz >= -25 && lz <= 22 && lx < 0 && lx > Math.min(-hw, cv41Edge(lz)[0] * 0.985)) h = 8;
    if (Math.abs(lx - 10.5) < 2.9 && Math.abs(lz - 6) < 9) h = 8 + 17;
    return h;
  };
  const W = {
    c, loc, terrain: (x, z) => Math.max(0, terrain(x, z)),
    groundY: (x, z) => Math.max(terrain(x, z), 0, deckAt(x, z)), water: (x, z) => terrain(x, z) <= 0 && deckAt(x, z) < 0,
    surfVel: (x, z) => deckAt(x, z) > 0 ? { vx: -Math.sin(c.yaw) * c.speed, vz: -Math.cos(c.yaw) * c.speed, w: c.w || 0, cx: c.x, cz: c.z } : null,
    carrier: () => ({ x: c.x, z: c.z, yaw: c.yaw, deck: 8, vx: -Math.sin(c.yaw) * c.speed, vz: -Math.cos(c.yaw) * c.speed, speed: c.speed, w: c.w || 0 }),
    anchor: () => ({ x: c.x, y: 8, z: c.z }),
    tick(dt) { c.x += -Math.sin(c.yaw) * c.speed * dt; c.z += -Math.cos(c.yaw) * c.speed * dt; c.yaw += (c.w || 0) * dt; },
    desc: () => ({ kind: 'carrier', x: c.x, z: c.z, yaw: c.yaw, co: Math.cos(c.yaw), si: Math.sin(c.yaw), speed: c.speed, w: c.w || 0,
      vx: -Math.sin(c.yaw) * c.speed, vz: -Math.cos(c.yaw) * c.speed, terrain: tdesc }),
  };
  return W;
}
const seaEnv = () => ({ groundY: () => 0, water: () => true, terrain: () => 0, desc: () => ({ kind: 'sea' }) });

function arena(env, units, seed = 1) {
  let rs = seed * 9301 + 49297; const rnd = () => (rs = (rs * 9301 + 49297) % 233280) / 233280;
  const proj = [];
  env.foes = function* (side) { for (const u of units) if (u.side !== side && !u.dead && !u.dying) yield u; };
  env.missiles = function* (side) { for (const b of proj) if (b.kind === 'aam' && b.side !== side) yield b; };
  env.inFlight = t => proj.filter(b => b.kind === 'aam' && b.tgt === t).length;
  env.fire = (kind, A, st, tgt, W) => {
    const u = units.find(u => u.A === A);
    if (kind === 'gun') {
      A.forward(_f); const s = W.speed;
      proj.push({ kind: 'gun', side: u.side, p: A.pos.clone().addScaledVector(_f, 9), v: _f.clone().multiplyScalar(s).add(A.vel).add(new THREE.Vector3((Math.random() - .5) * 8, (Math.random() - .5) * 8, (Math.random() - .5) * 8)), life: 1.3 });
      u.shots = (u.shots || 0) + 1; return;
    }
    const sp = (A.P.STATIONS || STATIONS)[st.st] || [0, -1, 0], p = A.worldPoint(sp);
    A.forward(_f); proj.push({ kind: 'aam', side: u.side, p, v: _f.clone().multiplyScalar(W.v0).add(A.vel), tgt, age: 0, spd: A.vel.length() + W.v0, life: W.life, w: kind });
    u.missiles = (u.missiles || 0) + 1;
  };
  const _f = new THREE.Vector3(), _p = new THREE.Vector3();
  const hit = (t, dmg, by) => { t.hp -= dmg; if (t.hp <= 0 && !t.dying) { t.dying = true; t.killedBy = by; } };
  return {
    proj,
    step(dt) {
      for (let i = proj.length - 1; i >= 0; i--) {
        const b = proj[i]; b.life -= dt; _p.copy(b.p);
        if (b.kind === 'aam') { const t = b.tgt, tu = t && units.find(u => u === t); decoyCheck(b, tu, rnd); homeAAM(b, dt); } else b.v.y -= 9 * dt;
        b.p.addScaledVector(b.v, dt);
        let done = b.life <= 0 || b.p.y < env.terrain(b.p.x, b.p.z);
        for (const u of units) {
          if (u.side === b.side || u.dying || done) continue;
          const sx = b.p.x - _p.x, sy = b.p.y - _p.y, sz = b.p.z - _p.z, L2 = sx * sx + sy * sy + sz * sz || 1;
          const k = Math.max(0, Math.min(1, ((u.p.x - _p.x) * sx + (u.p.y - _p.y) * sy + (u.p.z - _p.z) * sz) / L2));
          const d = Math.hypot(_p.x + sx * k - u.p.x, _p.y + sy * k - u.p.y, _p.z + sz * k - u.p.z);
          if (b.kind === 'aam' && b.tgt === u && d < AAM.FUSE) { hit(u, 9, b.w); done = true; } else if (b.kind === 'gun' && d < u.r) { hit(u, 1.4, 'gun'); done = true; }
        }
        if (done) proj.splice(i, 1);
      }
    },
  };
}

// ------------------------------------------------------------------------------------------------ the recorder
const plSnap = PL => plSnapOf(PL, idOf);
function envDesc(W, PL) {
  const d = { world: W.desc() };
  if (W.mods) d.mods = JSON.parse(JSON.stringify(W.mods));
  d.anchor = !!W.anchor;
  if (W.deckClear) d.deckClear = W.deckClear();
  if (W.wantDeck) d.wantDeck = true;
  if (W.foes) {
    const seen = new Map(), add = c => { if (c) seen.set(idOf(c), contact(c)); };
    d.foes = [...W.foes(PL.side)].map(contact);
    d.missiles = W.missiles ? [...W.missiles(PL.side)].map(contact) : null;
    add(PL.tgt); add(PL.threat); for (const f of W.foes(PL.side)) add(f); if (W.missiles) for (const b of W.missiles(PL.side)) add(b);
    d.contacts = [...seen.values()];
    d.inFlight = W.inFlight ? d.contacts.map(c => [c.id, W.inFlight(ids_rev.get(c.id))]) : null;
    d.fire = !!W.fire;
  }
  return d;
}
const ids_rev = new Map();   // id -> object, for inFlight
const remember = o => { if (o) ids_rev.set(idOf(o), o); };
/** Wrap PL.update: record the call when it is sampled (`every`), among the first `first`, or when anything happens
 * (a state change, a message, a shot, an event), up to `cap` records for this pilot (`evCap` of them eventful). */
function record(PL, W, name, { every = 30, first = 2, cap = 60, evCap = 30 } = {}) {
  const c = { name, input: { G, type: PL.A.P.name, side: PL.side, T: { hookLead: PL.T.hookLead, hardDeck: PL.T.hardDeck } }, calls: [] }; cases.push(c);
  const upd = PL.update; let f = 0, nev = 0;
  PL.update = (dt, env) => {
    if (env.foes) { for (const u of env.foes(PL.side)) remember(u); if (env.missiles) for (const b of env.missiles(PL.side)) remember(b); }
    remember(PL.tgt); remember(PL.threat);
    const before = { pl: plSnap(PL), fd: fdState(PL.FD), A: snapA(PL.A), env: envDesc(W, PL) };
    const said = [], fires = []; let wants = 0;
    PL.__said = said;
    const fire = env.fire, wd = env.wantDeck;
    if (fire) env.fire = (kind, A, st, tgt, Wp) => { fires.push({ kind, store: st ? A.stores.indexOf(st) : -1, tgt: idOf(tgt), w: Wp.w || 'gun' }); return fire(kind, A, st, tgt, Wp); };
    if (wd) env.wantDeck = () => { wants++; return wd(); };
    const st0 = PL.state, ev = upd(dt, env);
    if (fire) env.fire = fire; if (wd) env.wantDeck = wd; PL.__said = null;
    const eventful = ev.length > 0 || said.length > 0 || fires.length > 0 || PL.state !== st0;
    const take = (f < first || f % every === 0 || (eventful && nev < evCap)) && c.calls.length < cap;
    if (take) { if (eventful) nev++; c.calls.push({ dt, before, after: { pl: plSnap(PL), fd: fdState(PL.FD), A: snapA(PL.A) }, events: ev.map(e => ({ ...e })), said, fires, wants }); }
    f++; return ev;
  };
  return PL;
}
const onSay = (msg, PL) => { if (PL.__said) PL.__said.push({ t: PL.log[PL.log.length - 1].t, msg }); };
const pilot = (A, o = {}) => createPilot(A, { ...o, onSay });
const tomcat = (o = {}) => { const A = createTomcatSim(G, o); A.rng = trackedRng(o.seed ?? 1980); return A; };
function run(secs, each) { for (let t = 0; t < secs; t += DT) if (each(t) === false) return t; return secs; }

const R = seedRandom(1980);   // the bench's gun dispersion (Math.random)

// ------------------------------------------------------------------------------------------------ 1. the sortie
for (const [label, speed, turn] of [['sortie-straight', 6, 0], ['sortie-turning', 4, 0.012]]) {
  const W = carrierWorld({ x: 0, z: 0, yaw: 0.4, speed, w: 0 });
  const A = tomcat({ fuelX: 10 }); A.reset(0, 8, 0, 0, { running: true }); A.fuel = 5200;
  const P = record(pilot(A, { side: 1, name: 'VICTORY 201' }), W, label, { every: 300, cap: 200, evCap: 120 });
  P.launch(W);
  run(900, t => { if (turn && P.state === 'cap' && t > 60 && t < 120) W.c.w = turn; else W.c.w = 0; P.update(DT, W); W.tick(DT); if (A.dead || P.recovered) return false; });
}
// ------------------------------------------------------------------------------------------------ 1b. wave-off, bolter
for (const kind of ['waveoff', 'bolter']) {
  const W = carrierWorld({ x: 0, z: 0, yaw: -0.7, speed: 5 });
  const A = tomcat({ fuelX: 10 }); A.reset(0, 0, 0, 0, { running: true, airborne: true, alt: 200, speed: 70 });
  const [x, z] = [W.c.x + Math.sin(0.7) * -900 + 0, W.c.z + Math.cos(0.7) * 900];
  A.pos.set(x - 600, 130, z); for (const e of A.eng) e.n = 0.85; A.fuel = 4500;
  const P = record(pilot(A, { side: 1 }), W, `recovery-${kind}`, { every: 60, cap: 160, evCap: 90 }); P.spawnAir('rtb');
  let shoved = false; const hookBad = kind === 'bolter';
  const mods = { eng: [1, 1], hyd: 1, fcsOk: true, gearOk: true, hookOk: true }; W.mods = mods;
  run(600, () => {
    mods.hookOk = !(hookBad && P.bolters === 0);
    if (kind === 'waveoff' && !shoved && P.lso && P.lso.R < 250 && P.state === 'final') { shoved = true; A.pos.x += Math.cos(W.c.yaw) * 14; A.pos.z -= Math.sin(W.c.yaw) * 14; }
    P.update(DT, W); W.tick(DT); if (A.dead || P.recovered) return false;
  });
}
// ------------------------------------------------------------------------------------------------ 2. terrain
{
  const W = carrierWorld({ x: 0, z: 3000, yaw: 0, speed: 0 }, ridge, { kind: 'ridge' });
  const A = tomcat(); A.reset(0, 0, 0, 0, { running: true, airborne: true, alt: 150, speed: 75 }); for (const e of A.eng) e.n = 0.9;
  const P = record(pilot(A, { side: 1 }), W, 'ridge-cap', { every: 20, cap: 140, evCap: 30 }); P.anchor = { x: 0, y: 0, z: -4000 }; P.spawnAir('cap');
  run(90, () => { P.update(DT, W); if (A.dead) return false; });
  const B = tomcat(); B.reset(0, 0, 0, 0, { running: true, airborne: true, alt: 120, speed: 80 }); for (const e of B.eng) e.n = 0.9;
  const Q = record(pilot(B, { side: 1 }), W, 'ridge-dive', { every: 15, cap: 100, evCap: 30 }); Q.anchor = { x: 0, y: 0, z: -2200 }; Q.spawnAir('cap'); B.vel.set(0, -15, -80);
  run(60, () => { Q.update(DT, W); if (B.dead) return false; });
}
// ------------------------------------------------------------------------------------------------ REAPER orbit
{
  const sea = seaEnv();
  const Q = rw.createReaperSim(G); Q.reset(0, 0, 0, 0, { running: true, airborne: true, alt: 260, speed: 28 }); Q.eng[0].n = 0.6;
  const PQ = record(pilot(Q, { side: 2 }), sea, 'reaper-patrol', { every: 120, cap: 40 }); PQ.anchor = { x: 300, y: 0, z: -300 }; PQ.spawnAir('patrol');
  run(240, () => { PQ.update(DT, sea); });
}
// ------------------------------------------------------------------------------------------------ 3. air combat
function fight(seed, mode) {
  const W = carrierWorld({ x: 0, z: 0, yaw: 0, speed: 0 });
  const A = tomcat({ seed }); A.reset(0, 0, 0, 0, { running: true, airborne: true, alt: 250, speed: 75 }); for (const e of A.eng) e.n = 0.9; A.fuel = 5000;
  const S = rw.createShrikeSim(G, { seed }); const ang = seed * 1.1;
  if (mode === 'bvr') S.reset(Math.sin(ang) * 2200, 0, -1500 + Math.cos(ang) * 1200, ang + Math.PI * (seed % 2 ? 1 : 0.6), { running: true, airborne: true, alt: 200 + seed * 20, speed: 80 });
  else { S.reset((seed - 3.5) * 40, 0, -900, Math.PI + (seed - 3.5) * 0.1, { running: true, airborne: true, alt: 230 + seed * 10, speed: 80 }); A.stores = A.stores.filter(s => s.w === 'aim9'); }
  for (const e of S.eng) e.n = 0.9;
  const units = [{ A, side: 1, hp: 4, r: 4.5, name: 'TOMCAT', decoys: 6 }, { A: S, side: 2, hp: 2, r: 3.5, name: 'SHRIKE', decoys: 2 }];
  for (const u of units) { u.p = u.A.pos; u.v = u.A.vel; u.air = true; u.type = u.name; }
  const PT = record(pilot(A, { side: 1 }), W, `${mode}-${seed}-tomcat`, { every: 20, cap: 50, evCap: 30 });
  const PS = record(pilot(S, { side: 2 }), W, `${mode}-${seed}-shrike`, { every: 20, cap: 50, evCap: 30 });
  PT.anchor = { x: 0, y: 0, z: -500 }; PS.anchor = { x: 0, y: 0, z: -500 }; PT.spawnAir('cap'); PS.spawnAir('cap');
  units[0].pilot = PT; units[1].pilot = PS; PT.unit = units[0]; PS.unit = units[1];
  const AR = arena(W, units, seed);
  run(150, () => {
    for (const u of units) if (!u.dying) { u.pilot.update(DT, W); if (u.A.dead) u.dying = true, u.killedBy = u.killedBy || 'ground'; }
    AR.step(DT);
    if (units[1].dying || units[0].dying) return false;
  });
}
for (const mode of ['bvr', 'merge']) for (let s = 1; s <= 6; s++) fight(s, mode);
// ------------------------------------------------------------------------------------------------ 4. low, slow drones
for (let seed = 1; seed <= 3; seed++) {
  const W = carrierWorld({ x: 0, z: 0, yaw: 0, speed: 0 });
  const A = tomcat({ seed }); A.reset(0, 0, 400, 0, { running: true, airborne: true, alt: 240, speed: 75 }); for (const e of A.eng) e.n = 0.9; A.fuel = 5000;
  const T = { A, side: 1, hp: 4, r: 4.5, name: 'TOMCAT', decoys: 6 }; T.p = A.pos; T.v = A.vel; T.air = true; T.type = 'TOMCAT';
  const PT = record(pilot(A, { side: 1 }), W, `drones-${seed}`, { every: 40, cap: 60, evCap: 40 }); PT.anchor = { x: 0, y: 0, z: 0 }; PT.spawnAir('cap'); T.pilot = PT; PT.unit = T;
  const units = [T], tgt = { x: 0, y: 8, z: 0 };
  for (let k = 0; k < 4; k++) { const D = rw.createShahedSim(G); D.launch(1400 + k * 20, 5, -1200 + k * 15, Math.atan2(-1400, 1200) + (k - 1.5) * 0.08); units.push({ D, side: 2, hp: 1, r: 2, name: 'SHAHED', type: 'SHAHED', air: true, p: D.pos, v: D.vel, delay: seed * 0.5 + k * 1.3 }); }
  const AR = arena(W, units, seed);
  run(120, t => {
    if (!T.dying) { PT.update(DT, W); if (A.dead) T.dying = true; }
    for (const u of units) if (u.D && !u.dying && !u.dead) { if (t < u.delay) continue; rw.shahedGuide(u.D, tgt, W.terrain); u.D.step(DT); if (u.D.pos.y <= 0.3) u.dead = true; }
    AR.step(DT);
    if (units.every(u => !u.D || u.dying || u.dead)) return false;
  });
}

// ------------------------------------------------------------------------------------------------ corners
{ // a held cat (catClear false), a foul deck in the pattern, wantDeck
  const W = carrierWorld({ x: 0, z: 0, yaw: 1.2, speed: 6, w: 0 });
  let foul = '', wanted = 0; W.deckClear = () => foul; W.wantDeck = () => { wanted++; };
  const A = tomcat({ fuelX: 10 }); A.reset(0, 8, 0, 0, { running: true }); A.fuel = 2300;
  const P = record(pilot(A, { side: 1, hookLead: 18 }), W, 'corner-held-cat-foul-deck', { every: 120, cap: 160, evCap: 100 });
  P.launch(W);
  run(600, t => { A.catClear = t < 2 ? false : undefined; foul = P.state === 'rtb' && P.wp >= 3 && P.waveoffs === 0 && t < 400 ? 'FOUL' : ''; P.update(DT, W); W.tick(DT); if (A.dead || P.recovered) return false; });
  void wanted;
}
{ // straight in: behind the ship, lined up
  const W = carrierWorld({ x: 0, z: 0, yaw: 0, speed: 5 });
  const A = tomcat({ fuelX: 10 }); A.reset(0, 0, 0, 0, { running: true, airborne: true, alt: 150, speed: 70 });
  A.pos.set(-20, 120, 2400); for (const e of A.eng) e.n = 0.85; A.fuel = 3000;
  const P = record(pilot(A, { side: 1 }), W, 'corner-straight-in', { every: 45, cap: 120, evCap: 60 }); P.spawnAir('rtb');
  run(300, () => { P.update(DT, W); W.tick(DT); if (A.dead || P.recovered) return false; });
}
{ // islands in the pattern: high ground on the final (needsLane), a terrain wave-off and the pattern flipped
  const H = [[300, 1500, 260, 90000], [-700, 400, 200, 60000], [900, -600, 150, 50000]];
  const W = carrierWorld({ x: 0, z: 0, yaw: 0, speed: 3 }, hills(H), { kind: 'hills', hills: H });
  const A = tomcat({ fuelX: 10 }); A.reset(0, 0, 0, 0, { running: true, airborne: true, alt: 250, speed: 75 });
  A.pos.set(-1500, 260, -1500); for (const e of A.eng) e.n = 0.85; A.fuel = 3000;
  const P = record(pilot(A, { side: 1 }), W, 'corner-islands', { every: 60, cap: 160, evCap: 100 }); P.spawnAir('rtb');
  run(400, () => { P.update(DT, W); W.tick(DT); if (A.dead || P.recovered) return false; });
}
{ // high ground under the final: no straight-in, the base turn finds the glideslope blocked (needsLane, HOLDING)
  const H = [[93, 390, 95, 60000]];
  const W = carrierWorld({ x: 0, z: 0, yaw: 0, speed: 2 }, hills(H), { kind: 'hills', hills: H });
  const A = tomcat({ fuelX: 10 }); A.reset(0, 0, 0, 0, { running: true, airborne: true, alt: 200, speed: 75 });
  A.pos.set(-900, 160, -400); for (const e of A.eng) e.n = 0.85; A.fuel = 3000;
  const P = record(pilot(A, { side: 1 }), W, 'corner-lane', { every: 60, cap: 120, evCap: 60 }); P.spawnAir('rtb');
  run(240, () => { P.update(DT, W); W.tick(DT); if (A.dead || P.recovered) return false; });
}
{ // a strike on a point (guard off inside 400 m), then no strike point: patrol; no carrier: orbit the anchor
  const sea = seaEnv();
  const A = tomcat(); A.reset(0, 0, 0, 0, { running: true, airborne: true, alt: 300, speed: 80 }); for (const e of A.eng) e.n = 0.9;
  const P = record(pilot(A, { side: 1, state: 'strike' }), sea, 'corner-strike', { every: 20, cap: 90, evCap: 20 });
  P.strike = { x: 600, y: 200, z: -1500 }; P.FD.thr = 0.8;
  run(14, () => { P.update(DT, sea); if (A.dead) return false; });
  if (!A.dead) { P.strike = null; run(4, () => { P.update(DT, sea); }); P.set('rtb'); run(10, () => { P.update(DT, sea); }); }
}
{ // death: into the sea, then the dead state
  const sea = seaEnv();
  const A = tomcat(); A.reset(0, 0, 0, 0, { running: true, airborne: true, alt: 60, speed: 80 }); for (const e of A.eng) e.n = 0.9;
  const noT = { groundY: () => 0, water: () => true, desc: () => ({ kind: 'sea', noTerrain: true }) };
  const P = record(pilot(A, { side: 1, hardDeck: 20 }), noT, 'corner-dead', { every: 10, cap: 60, evCap: 20 });
  P.spawnAir('cap'); A.vel.set(0, -60, -60); A.q.setFromEuler(new THREE.Euler(-0.8, 0, 2.6, 'YXZ'));
  run(8, () => { P.update(DT, noT); });
}
{ // the deck crew's queue (airwar.js AW.deckLaunch: P.set('deck')): no case of its own, the airframe steps with the last
  // stick on the moving deck; then the cat (launch) and the shot
  const W = carrierWorld({ x: 0, z: 0, yaw: 0, speed: 4, w: 0 });
  const A = tomcat({ fuelX: 10 }); A.reset(-6, 8, 25, 0, { running: true }); A.vel.set(0, 0, -4); A.fuel = 3000;   // (clear of the island: the wing over it is a crash)
  const P = record(pilot(A, { side: 1, name: 'VICTORY 205' }), W, 'corner-deck', { every: 12, cap: 70, evCap: 20 });
  P.set('deck'); P.FD.ctl.brakeL = P.FD.ctl.brakeR = 1;
  run(3, () => { P.update(DT, W); W.tick(DT); });
  P.launch(W); run(9, () => { P.update(DT, W); W.tick(DT); if (A.dead) return false; });
}
R.restore();

// ------------------------------------------------------------------------------------------------ recoveryCourse
const rc = { name: 'recoveryCourse', calls: [] }; cases.push(rc);
{
  const H = [[300, 1500, 260, 90000], [-700, 400, 200, 60000], [900, -600, 150, 50000], [0, 900, 120, 20000]];
  const T = hills(H);
  for (let i = 0; i < 48; i++) {
    const c = { x: (i % 6 - 2.5) * 300, z: (Math.floor(i / 6) - 3.5) * 250, yaw: i * 0.37, deck: 8 };
    const nav = i % 3 === 0 ? undefined : i % 3 === 1 ? (x, z) => x > -800 : (x, z) => z < 600;
    const r = recoveryCourse(c, T, nav);
    rc.calls.push({ c, hills: H, nav: i % 3, out: r });
  }
}
let n = 0; for (const c of cases) n += c.calls.length;
console.error(`pilot: ${cases.length} cases, ${n} recorded calls`);
report(writeGolden('air/pilot.json', { module: 'pilot', seed: 1980, cv41: { z0: CV41_PLAN.z0, dz: CV41_PLAN.dz, port: CV41_PLAN.port }, cases }));

// ------------------------------------------------------------------------------------------------ wingman flights
// The pilot on the player's jets with the WINGMAN parameter table (units/commander/wingman.js: the AI who flies the
// HORNET or the TOMCAT the commander left; sim/strike.js flies HORNETs the same way): the HORNET's jetfm.js sim and the
// player's TOMCAT sim (fuelX 2, seed 1981), in createWingman's starting states (on the cat, trapped on deck, climbing
// out, on CAP and recalled, coming home with hook and gear down), in wingmanEnv's world (no foes, no missiles, no fire).
// createPilot is called as createWingman calls it, with the recorder's onSay added. A separate golden (air/wingman.json):
// air/pilot.json above is unchanged by them.
cases.length = 0;
const { WINGMAN } = await game('units/commander/wingman.js');
const { createJetSim } = await game('jetfm.js');
function wingWorld(c) {
  const W = carrierWorld(c); const none = function* () {};
  W.foes = none; W.missiles = none; W.inFlight = () => 0; W.fire = () => {};
  return W;
}
/** createWingman(A, kind, name) with the recorder: the state picked from what the jet is doing */
function wingman(A, kind, name, W, label, rec) {
  const T = WINGMAN[kind] || WINGMAN.TOMCAT;
  const PL = record(pilot(A, { ...T, side: 1, name }), W, label, rec);
  cases[cases.length - 1].input.wingman = kind;
  const agl = A.pos.y - (A.groundH ?? 0);
  if (A.cat) { PL.set('cat'); PL.FD.reset(); }
  else if (A.onGround) { PL.set('trapped'); PL.FD.reset(); PL.FD.thr = 0; }
  else if (A.hookCmd && A.gearCmd) { PL.spawnAir('rtb'); }
  else if (A.gearCmd || agl < 120) { PL.spawnAir('climb'); }
  else PL.spawnAir('cap');
  PL.recall = () => { if (['climb', 'cap', 'patrol', 'fight'].includes(PL.state)) PL.set('rtb', 'RECALLED'); };
  return PL;
}
const playerTomcat = () => { const A = createTomcatSim(G, { fuelX: 2, seed: 1981 }); A.rng = trackedRng(1981); return A; };
{ // the HORNET on the cat: the shot, the climb-out, CAP, bingo, the pattern and the trap
  const W = wingWorld({ x: 0, z: 0, yaw: 0.3, speed: 6, w: 0 });
  const A = createJetSim(G); A.reset(0, 8, 0, 0, { running: true }); A.fuel = 1150; A.attachCat(W);
  const P = wingman(A, 'HORNET', 'HORNET 1', W, 'wingman-hornet-cat', { every: 120, cap: 200, evCap: 120 });
  run(700, () => { P.update(DT, W); W.tick(DT); if (A.dead || P.recovered) return false; });
}
{ // the player's TOMCAT in the air with nothing to do: CAP, then recalled, the pattern and the trap
  const W = wingWorld({ x: 0, z: 0, yaw: -0.5, speed: 5, w: 0 });
  const A = playerTomcat(); A.reset(-400, 0, 900, 0.8, { running: true, airborne: true, alt: 320, speed: 80 }); for (const e of A.eng) e.n = 0.85; A.fuel = 4200;
  A.gearCmd = A.gear = 0;
  const P = wingman(A, 'TOMCAT', 'TOMCAT 2', W, 'wingman-tomcat-cap-recall', { every: 120, cap: 200, evCap: 120 });
  run(700, t => { if (t > 60 && P.state === 'cap') P.recall(); P.update(DT, W); W.tick(DT); if (A.dead || P.recovered) return false; });
}
{ // the HORNET handed over low with the gear down: climb-out; then the TOMCAT handed over with hook and gear down: rtb
  const W = wingWorld({ x: 0, z: 0, yaw: 1.1, speed: 6, w: 0 });
  const A = createJetSim(G); A.reset(300, 0, 600, 2.0, { running: true, airborne: true, alt: 70, speed: 70 }); for (const e of A.eng) e.n = 0.8; A.fuel = 1400;
  A.gearCmd = A.gear = 1;
  const P = wingman(A, 'HORNET', 'HORNET 3', W, 'wingman-hornet-climb', { every: 60, cap: 100, evCap: 50 });
  run(120, () => { P.update(DT, W); W.tick(DT); if (A.dead) return false; });
  const W2 = wingWorld({ x: 0, z: 0, yaw: 0, speed: 5, w: 0 });
  const B = playerTomcat(); B.reset(-30, 0, 2600, 0, { running: true, airborne: true, alt: 150, speed: 70 }); for (const e of B.eng) e.n = 0.85; B.fuel = 3000;
  B.gearCmd = B.gear = 1; B.hookCmd = B.hook = 1; B.flapSel = 2;
  const Q = wingman(B, 'TOMCAT', 'TOMCAT 4', W2, 'wingman-tomcat-rtb', { every: 60, cap: 160, evCap: 100 });
  run(300, () => { Q.update(DT, W2); W2.tick(DT); if (B.dead || Q.recovered) return false; });
}
{ // the HORNET stopped on the deck: trapped (the wire released, idle), then launched again
  const W = wingWorld({ x: 0, z: 0, yaw: 0, speed: 4, w: 0 });
  const A = createJetSim(G); A.reset(0, 8, 0, 0, { running: true }); A.fuel = 2000; A.attachCat(W); A.cat = null; A.launchBar = false;
  const P = wingman(A, 'HORNET', 'HORNET 5', W, 'wingman-hornet-deck', { every: 30, cap: 80, evCap: 40 });
  run(20, () => { P.update(DT, W); W.tick(DT); if (A.dead) return false; });
}
{ // unknown kind: the TOMCAT's table
  const W = wingWorld({ x: 0, z: 0, yaw: 0, speed: 5, w: 0 });
  const A = playerTomcat(); A.reset(0, 0, -1500, 0, { running: true, airborne: true, alt: 400, speed: 85 }); for (const e of A.eng) e.n = 0.85; A.fuel = 3000; A.gearCmd = A.gear = 0;
  const P = wingman(A, 'SHRIKE?', 'X', W, 'wingman-unknown-kind', { every: 60, cap: 40, evCap: 20 });
  run(40, () => { P.update(DT, W); W.tick(DT); if (A.dead) return false; });
}
{ let m = 0; for (const c of cases) m += c.calls.length; console.error(`wingman: ${cases.length} cases, ${m} recorded calls`); }
report(writeGolden('air/wingman.json', { module: 'pilot (wingman)', seed: 1980, cv41: { z0: CV41_PLAN.z0, dz: CV41_PLAN.dz, port: CV41_PLAN.port }, cases }));
