#!/usr/bin/env node
// Golden traces for casualty evacuation: game/js/units/groundwar/casevac.js (the player's Huey loading the wounded and
// delivering them, a CH-46 keeping its ramp down for the island's wounded, the sickbay and the pool, the queries the
// player's Marine uses) over the ground war (groundsim.js, as tools/golden/war/groundsim.mjs records it: the Marines'
// domain on the tape). Rust side: native/crates/ngc-war/src/groundwar/casevac.rs.
//
//   node tools/golden/war/casevac.mjs
//
// A squad on the sandbox island with casualty care on and the nearest men on the rich model; the war's rounds wound a
// few; a Huey (the player) hovers, puts down by them and stays, lifts, lands on the ALBATROSS and delivers; a Sea Knight
// on the island keeps its ramp down and carries the rest aboard, then is stowed; the men come back from the sickbay; the
// pool is drawn on. Each recorded iteration: the ground war's and casevac's state before, every call (the ground war's
// step, casevac's update, the Sea Knight's unload hook, the pool, the queries) with its tape, the state after and the
// feed's messages.
import { writeGolden, report, mulberry32 } from '../lib.mjs';
import { T, state, snap, nul } from './gen/gsstate.mjs';

const { createGroundSim } = await import('../../../game/js/units/groundwar/groundsim.js');
const { createCasevac } = await import('../../../game/js/units/groundwar/casevac.js');
const { MARINE } = await import('../../../game/js/units/groundwar/marine.js');
const { MAR_T } = await import('../../../game/js/units/groundwar/marineai.js');
const { ROLE_KIT } = await import('../../../game/js/units/groundwar/richmarine.js');
const { AI_RELEASE_T, AI_DRILL } = await import('../../../game/js/units/infantry/carepose.js');
const { sandboxIsland } = await import('../../../game/js/units/runaway/rwworld.js');

let MR = mulberry32(19800031);
let draws = null;
T.draws = 0;
Math.random = () => { const v = MR(); T.draws++; if (draws) draws.push(v); return v; };

const cvSt = CV => ({ huey: { aboard: [...CV.huey.aboard], loadT: CV.huey.loadT, wasLanded: CV.huey.wasLanded },
  flights: CV.flights.map(F => ({ I: F.I.id, aboard: F.aboard, loadT: F.loadT, done: F.done, home: F.home, tick: nul(F.tick) })),
  sickbay: CV.sickbay.map(s => s.t), ready: CV.ready, stats: { ...CV.stats } });
const isl = sandboxIsland(1980);
const cases = [];
function run(recOf, scanning) {
  MR = mulberry32(19800031);
  const I = { id: 0, name: 'TEST', x: 0, z: 0, r: 215, pad: { x: 0, z: 30, r: 8.5, h: isl.height(0, 30) }, structs: [], owner: 1, kind: 'island' };
  const HQ = { id: 1, name: 'HQ', kind: 'hq', owner: 1, x: -900, z: 700, r: 200, pad: { x: -900, z: 700 } };
  const W = { carrier: { p: { x: 600, y: 0, z: -400 }, sinking: undefined }, islands: [I, HQ], techMod: (side, k) => (k === 'medic' ? 1.25 : 1) };
  const PL = { craft: 'heli', alive: true, landed: false, pos: { x: 30, y: 40, z: 60 } };
  const feedLog = [];
  const GS = createGroundSim({ terrainH: isl.heightExact, islands: [I], seed: 9, hooks: {}, rich: { r: 70, max: 4 }, care: true });
  const CV = createCasevac({ GS, W, PL: () => PL, feed: (t, k) => feedLog.push([t, k]) });
  T.GS = GS;
  GS.maps.bakeAll(); GS.maps.setObstacles(I, isl.obstacles.map(q => ({ ...q })));
  const B = GS.battle(I), roles = [...MARINE.ROLES.slice(0, 12), 'doc'], mar = [];
  for (let k = 0; k < roles.length; k++) mar.push(GS.addMarine(B, roles[k], (k % 5) * 3 - 6, 40 + Math.floor(k / 5) * 3, 0, { seed: k + 70, name: `M${k}` }));
  GS.squadMarines(B, mar, { type: 'defend', x: 0, z: 30, r: 25 });
  // the Sea Knight, its rotary unit's unload hook (the stick is off: done) wrapped by CV.landing
  const ch46 = { p: { x: -14, y: isl.height(-14, 64) + 1, z: 64 }, stowed: false, dying: false, dead: false };
  const U = { AI: { hooks: { unload: () => true } }, rampT: 0 };
  let unloading = false;
  const out = [], kinds = {}, dt = 1 / 30, n = Math.round(420 / dt);
  for (let i = 0; i < n; i++) {
    const t = i * dt, rec = recOf(i), calls = [];
    // the Huey: hovering, down by the casualties (40-100 s), up, down on the ALBATROSS (150-160 s), up; a second
    // lift at 200-260 s; shot down at 330 s
    if (t < 40) { PL.landed = false; PL.pos = { x: 30, y: 40, z: 60 }; }
    else if (t < 100) { PL.landed = true; PL.pos = { x: 4, y: isl.height(4, 52) + 1, z: 52 }; }
    else if (t < 150) { PL.landed = false; PL.pos = { x: 300, y: 80, z: -200 }; }
    else if (t < 160) { PL.landed = true; PL.pos = { x: 610, y: 18, z: -395 }; }
    else if (t < 200) { PL.landed = false; PL.pos = { x: 100, y: 60, z: 0 }; }
    else if (t < 260) { PL.landed = true; PL.pos = { x: -2, y: isl.height(-2, 44) + 1, z: 44 }; }
    else if (t < 290) { PL.landed = false; PL.pos = { x: -500, y: 50, z: 500 }; }
    else if (t < 300) { PL.landed = true; PL.pos = { x: -905, y: 4, z: 702 }; }
    else { PL.landed = false; PL.alive = t < 330; }
    const pre = rec ? { gs: state(GS), cv: cvSt(CV), pl: snap(PL), ch46: snap(ch46) } : null;
    feedLog.length = 0;
    const op = (name, args, f, res = r => r) => {
      if (!rec) return f();
      const c = { op: name, args }; draws = []; T.rec = [];
      const r = f();
      c.r = res(r); c.draws = draws; c.tape = snap(T.rec); calls.push(c); draws = null; T.rec = null;
      return r;
    };
    if (i === 30 || i === 31 || i === 33) for (const k of [1, 3, 5, 7, 9, 11, 4, 6, 8]) {
      const u = mar[k]; if (!u.alive) continue; const a = [u.x + 6, u.y + 0.35, u.z + 0.2], b = [u.x - 1, u.y + 0.35, u.z];
      op('segHit', [2, 'mg', ...a, ...b, 40, 0], () => GS.segHit(2, 'mg', ...a, ...b, 40), r => r ? { t: r.t, unit: r.unit.id, x: r.x, y: r.y, z: r.z } : null);
    }
    if (i === 600) op('landing', [0], () => { CV.landing(ch46, U, I); unloading = true; }, () => null);
    op('step', { dt, cam: { x: 0, y: 30, z: 20 }, peace: false, peaceMar: false, bakeMs: 2 }, () => GS.step(dt, { cam: { x: 0, y: 30, z: 20 }, bakeMs: 2 }), () => null);
    op('update', [dt], () => CV.update(dt), () => null);
    if (unloading) { const done = op('unload', [dt], () => U.AI.hooks.unload(null, dt), r => r); if (done) unloading = false; }
    if (i === 9000) ch46.stowed = true;
    if (i % 600 === 300) {
      op('poolCredit', [55], () => CV.poolCredit(55));
      op('casualtyNear', [0, 44, 9], () => CV.casualtyNear(0, 44, 9), r => r ? r.id : null);
      op('woundedNear', [0, 44, 9], () => CV.woundedNear(0, 44, 9), r => r ? r.id : null);
      op('bodiesNear', [0, 44, 9], () => CV.bodiesNear(0, 44, 9), r => r.map(u => u.id));
    }
    if (i === 12000) op('poolUse', [], () => CV.poolUse());
    if (rec) out.push({ i, pre, calls, post: { gs: state(GS), cv: cvSt(CV), pl: snap(PL), ch46: snap(ch46), rampT: U.rampT }, feed: snap(feedLog) });
    if (scanning) { const ks = new Set(feedLog.map(f => 'feed.' + f[0].split(' ').slice(0, 2).join(' '))); for (const e of GS.events) ks.add('ev.' + e.e); for (const k of ks) (kinds[k] ||= []).push(i); }
  }
  T.GS = null;
  return { out, kinds, n, GS, CV };
}
const scan = run(() => false, true), pick = new Set([30, 31, 33, 600, 9000, 12000]);
for (const its of Object.values(scan.kinds)) { if (its.length > scan.n / 4) continue; for (let q = 0; q < 4 && q < its.length; q++) pick.add(its[Math.floor(q * its.length / Math.min(4, its.length))]); }
const res = run(i => i % 300 === 0 || pick.has(i) || pick.has(i - 1), false);
console.error(`casevac: ${res.out.length} frames; ${JSON.stringify(res.CV.stats)} ready ${res.CV.ready}; ${Object.entries(scan.kinds).map(([k, v]) => `${k} ${v.length}`).join(', ')}`);
cases.push({ name: 'huey+ch46', input: { seed: 9 }, output: { frames: res.out } });
const consts = { speed: MAR_T.SPEED, roleKit: ROLE_KIT, releaseT: AI_RELEASE_T, cookS: AI_DRILL.find(d => d[0] === 'cook')[1] };
report(writeGolden('war/casevac.json', { module: 'units/groundwar/casevac', consts, cases }));
