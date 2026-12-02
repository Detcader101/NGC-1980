#!/usr/bin/env node
// Golden traces for the RW-3 WASP's mind (game/js/units/air/rotary/waspai.js: createWaspAI, waspTiltLimit).
// Rust side: native/crates/ngc-air/src/rotary/waspai.rs, test native/crates/ngc-air/tests/waspai_golden.rs.
//
//   node tools/golden/air/waspai.mjs
//
// tools/waspmission.mjs's scenarios flown physically in the dev world (a swarm of four round a circling helicopter, an
// ambush from behind the hills), plus a guard / lost-target corner and a lone striker, with Math.random seeded. AI.step
// is wrapped: a sampled call (and every mode change) is recorded with the AI's state, me, the target, the context
// (the swarm's other members as they were: null until they have a position), the dev world's decks and the dice it
// drew; after it the AI's state and the command. waspTiltLimit is recorded with what it reads.
import { writeGolden, report, seedRandom, game, mulberry32 } from '../lib.mjs';
import './_support/rotary.mjs';

const { createDevWorld } = await game('units/air/rotary/devworld.js');
const { createWaspSim, WASP } = await game('units/air/rotary/waspfm.js');
const { createPilot, stateOf } = await game('units/air/rotary/pilot.js');
const { createWaspAI, WASP_PILOT, waspTiltLimit } = await game('units/air/rotary/waspai.js');
const DT = 1 / 60, cases = [];
const seed = seedRandom(77); seed.restore();
// Math.random with the draws recorded
const g = mulberry32(77); let dice = null; Math.random = () => { const x = g(); if (dice) dice.push(x); return x; };
const aiSnap = AI => { const s = { mode: AI.mode, t: AI.t, cmd: { ...AI.cmd }, fire: AI.fire, aimOk: AI.aimOk, sweep: AI.sweep };
  if (AI.look !== undefined) s.look = AI.look; if (AI.pass) s.pass = { ...AI.pass }; if (AI.hide) s.hide = { ...AI.hide }; return s; };
const meOf = q => q && q.x !== undefined ? { x: q.x, y: q.y, z: q.z, vx: q.vx, vy: q.vy, vz: q.vz, yaw: q.yaw } : null;

function scenario(name, { every = 15, cap = 40, secs, n, mk, tgtOf, ctxOf }) {
  const W = createDevWorld(), P0 = W.PAD;
  const ws = Array.from({ length: n }, (_, k) => { const [x, y, z, o] = mk(k, P0); const S = createWaspSim(); S.reset([x, y, z], 0, false); S.power = 0.6 * WASP.P_MAX; const P = createPilot(WASP_PILOT); P.reset(0.6); return { S, P, AI: createWaspAI(o), st: {}, me: {}, k }; });
  const c = { name, input: { o: ws.map(w => w.AI.o) }, steps: [], tilt: [] }; cases.push(c);
  const per = {};
  for (let t = 0; t < secs; t += DT) {
    const tgt = tgtOf(t, P0), others = ws.map(w => w.me);
    for (const w of ws) {
      if (w.S.dead) continue;
      stateOf(w.S.body, w.st); const s = w.st; Object.assign(w.me, { x: s.x, y: s.y, z: s.z, vx: s.vx, vy: s.vy, vz: s.vz, yaw: s.yaw });
      const los = tgt ? W.world.los(s.x, s.y, s.z, tgt.x, tgt.y, tgt.z) : true;
      const ctx = { ...ctxOf(others), time: t, los };
      const before = aiSnap(w.AI), decks = W.decks.map(d => ({ x: d.x, z: d.z, yaw: d.yaw, sp: d.sp, w: d.w })), m0 = w.AI.mode;
      const rec = { others: ctx.others ? ctx.others.map(meOf) : null, meIndex: ctx.others ? ctx.others.indexOf(w.me) : null };
      dice = [];
      const cmd = w.AI.step(w.me, tgt, DT, W.world, ctx);
      const dd = dice; dice = null;
      const key = w.k + m0, pf = (per[key] = (per[key] || 0) + 1) - 1;
      if ((pf % every === 0 && pf / every < cap) || w.AI.mode !== m0 || dd.length) c.steps.push({ dt: DT, k: w.k, me: meOf(w.me), tgt: tgt ? { ...tgt } : null, decks, ctx: { reach: ctx.reach, ambush: ctx.ambush, time: ctx.time, los: ctx.los, ...rec }, before, dice: dd, after: aiSnap(w.AI), cmd: { ...cmd } });
      const vy0 = cmd.vy; cmd.tilt = waspTiltLimit(w.S, s, cmd);
      if (pf % 40 === 7 && c.tilt.length < 60) c.tilt.push({ rho: w.S.rho, extra: w.S.extra, stVy: s.vy, cmdVy: vy0, out: cmd.tilt });
      const k2 = w.P.step(s, DT, cmd);
      w.S.step(DT, { thr: k2.coll, pitch: k2.lon, roll: k2.lat, yaw: k2.ped }, W.env);
    }
    W.move(DT);
  }
  console.error(`  ${name}: ${c.steps.length} steps, modes ${[...new Set(c.steps.map(s => s.after.mode))].join(' ')}, lost ${ws.filter(w => w.S.dead).length}`);
}
const circling = (t, P0) => { const a = t * 20 / 90, x = P0.x + Math.cos(a) * 90, z = P0.z + Math.sin(a) * 90; return { x, y: 46, z, vx: -Math.sin(a) * 20, vy: 0, vz: Math.cos(a) * 20 }; };
scenario('swarm', { secs: 120, n: 4, mk: (k, P0) => [P0.x - 200 + k * 12, 60, P0.z + 150, { id: k / 4, slot: k, slots: 4, home: [P0.x - 200, P0.z + 150] }], tgtOf: circling, ctxOf: others => ({ reach: 110, others }) });
scenario('ambush', { secs: 70, n: 1, every: 8, mk: (k, P0) => [P0.x + 60, 30, P0.z + 30, { id: 0.3, slot: 0, slots: 1, home: [P0.x + 60, P0.z + 30] }],
  tgtOf: (t, P0) => { const tg = circling(t, P0); return { ...tg, x: tg.x - 250 + t * 4, z: tg.z - 120 }; }, ctxOf: () => ({ reach: 110, ambush: true }) });
// guard with no target (sweeps), a target that comes and goes (back to guard), a lone striker with no options
scenario('guard-lost', { secs: 60, n: 2, every: 10, mk: (k, P0) => [P0.x - 100 + k * 30, 40, P0.z - 80, k ? {} : { id: 0.7, home: [P0.x - 100, P0.z - 80] }],
  tgtOf: (t, P0) => t > 15 && t < 40 ? { x: P0.x + 40 * Math.sin(t * 0.2), y: 30, z: P0.z - 40 } : null, ctxOf: () => ({}) });
seed.restore();
console.error(`waspai: ${cases.length} cases, ${cases.reduce((n, c) => n + c.steps.length, 0)} steps`);
report(writeGolden('air/waspai.json', { module: 'waspai', seed: 77, cases }));
