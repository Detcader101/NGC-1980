#!/usr/bin/env node
// Golden traces for the AI transports' mission brain and hands: game/js/units/air/rotary/transportai.js (approach,
// hold, createTransportAI), ch46ai.js (flyCH46) and mv22ai.js (flyMV22). Rust side: native/crates/ngc-air/src/rotary/
// transportai.rs, ch46ai.rs, mv22ai.rs; test native/crates/ngc-air/tests/transportai_golden.rs.
//
//   node tools/golden/air/transportai.mjs
//
// tools/rotarymission.mjs's missions flown whole (CH-46 deck -> LZ -> deck; the same with the zone fouled on the first
// approach; MV-22 KRAKEN -> conversion -> LZ -> KRAKEN) plus corners: boarding that holds the spool, goHome from the
// LZ approach and from the ground, no home (hover), the home lost on the way back, a long wait on a deck turning hard.
// AI.step is wrapped: a sampled call (and every phase change) is recorded with the AI's whole state, the pilot's view
// (stateOf), what it reads of the sim, the dev world's two decks (the Rust test rebuilds devworld.js from them) and
// every hook call with its answer; after it the AI's state and the command. flyCH46 / flyMV22 are recorded the same
// way with the pilot's state, its ceiling (P.cMax) and the few sim fields they read.
import { writeGolden, report, game } from '../lib.mjs';
import './_support/rotary.mjs';

const { createDevWorld } = await game('units/air/rotary/devworld.js');
const { createPilot, stateOf } = await game('units/air/rotary/pilot.js');
const { createTransportAI } = await game('units/air/rotary/transportai.js');
const { createCH46Sim, CH46 } = await game('units/air/rotary/ch46fm.js');
const { flyCH46, CH46_AI } = await game('units/air/rotary/ch46ai.js');
const { createMV22Sim, MV22 } = await game('units/air/rotary/mv22fm.js');
const { createTiltPilot } = await game('units/air/rotary/tiltpilot.js');
const { flyMV22, MV22_AI } = await game('units/air/rotary/mv22ai.js');
const DT = 1 / 60, cases = [];
const deckState = W => W.decks.map(d => ({ x: d.x, z: d.z, yaw: d.yaw, sp: d.sp, w: d.w }));
const aiSnap = AI => {
  const s = { phase: AI.phase, t: AI.t, tAll: AI.tAll, cmd: { ...AI.cmd }, ta: { ...AI.ta }, log: AI.log.map(l => [...l]), gateOff: !!AI.gateOff, woLog: (AI.woLog || []).map(l => [...l]) };
  for (const k of ['chk', 'waveoffs', 'woHdg', 'c0']) if (AI[k] !== undefined) s[k] = AI[k];
  if (AI.why !== undefined) s.why = AI.why;
  if (AI.spot) s.spot = { ...AI.spot };
  if (AI.landedAt) s.landedAt = { ...AI.landedAt };
  return s;
};
const simView = S => ({ agl: S.agl, landed: S.landed, contacts: S.body.contacts, coll: S.c ? (S.c.coll ?? S.c.tcl) : undefined });

function mission(name, build, { every = 10, cap = 30, secs = 420, extra } = {}) {
  const W = createDevWorld(), m = build(W);
  const { S, AI } = m;
  const c = { name, input: { kind: m.kind, o: AI.o }, steps: [], fly: [] }; cases.push(c);
  let parked = false;
  AI.hooks.parked = () => { parked = true; };
  if (!AI.hooks.unload) { const u = { t: 0 }; AI.hooks.unload = (ai, dt) => (u.t += dt) > 8; }
  // hook recorders
  let calls = null; const hooks = AI.hooks;
  const wrapHooks = () => { for (const k of Object.keys(hooks)) { const f = hooks[k]; if (typeof f !== 'function' || f.__rec) continue; const g = (...a) => { const r = f(...a); if (calls) calls.push([k, r === undefined ? null : r]); return r; }; g.__rec = true; hooks[k] = g; } };
  const st = {}; let f = 0, fc = 0; const per = {}, perF = {};
  for (let t = 0; t < secs && !parked && !S.dead; t += DT) {
    stateOf(S.body, st);
    if (extra) extra(t, m, W);
    const before = aiSnap(AI), decks = deckState(W), sv = simView(S), ph0 = AI.phase;
    wrapHooks(); calls = [];
    const cmd = AI.step(st, S, DT, W.world);
    const hc = calls; calls = null;
    const pf = (per[ph0] = (per[ph0] || 0) + 1) - 1;
    if ((f < 3 || (pf % every === 0 && pf / every < cap) || AI.phase !== ph0)) c.steps.push({ dt: DT, st: { ...st }, sim: sv, decks, before, hooks: hc, after: aiSnap(AI), cmd: { ...cmd } });
    f++;
    // the hands
    const fb = m.handsSnap(), sf = m.simFields(), cmd0 = { ...cmd };
    const ctl = m.fly(st, cmd);
    const hf = (perF[ph0] = (perF[ph0] || 0) + 1) - 1;
    if (hf % every === 3 && hf / every < cap) c.fly.push({ dt: DT, st: { ...st }, cmd: cmd0, sim: sf, before: fb, after: m.handsSnap(), ctl: { ...ctl }, cmdAfter: { nac: cmd.nac, gear: cmd.gear, agl: cmd.agl } });
    fc++;
    S.step(DT, ctl, W.env); W.move(DT);
  }
  console.error(`  ${name}: ${AI.tAll.toFixed(0)} s, phases ${AI.log.map(l => l[1]).join(' ')}, ${parked ? 'parked' : 'not parked'} ${S.dead || ''}`);
}

function ch46(W, hooks = {}, o = CH46_AI) {
  const S = createCH46Sim(), sp = W.spot(-2, -2); S.reset([sp.x, sp.y + CH46.CG_H + 0.05, sp.z], sp.hdg, true, W.env);
  const P = createPilot(CH46.PILOT); P.reset(0); const lz = W.lz(18);
  const AI = createTransportAI(o, { lz: () => lz, home: () => W.spot(-2, -2), ...hooks });
  return { kind: 'ch46', S, AI, P, lz, fly: (st, cmd) => flyCH46(S, P, st, cmd, DT),
    handsSnap: () => ({ i: { ...P.i }, ctl: { ...P.ctl }, thT: P.thT, phT: P.phT, rT: P.rT, cMax: P.cMax }),
    simFields: () => ({ contacts: S.body.contacts, coll: S.c.coll, rf: S.rf.power, ra: S.ra.power, xmsn: S.xmsn }) };
}
function mv22(W, hooks = {}) {
  const S = createMV22Sim(), sp = W.krakenSpot(-1, -36); S.reset([sp.x, sp.y + MV22.CG_H + 0.05, sp.z], sp.hdg, true, W.env, 90);
  const P = createTiltPilot(MV22.PILOT, S); P.reset(0); const lz = { ...W.lz(18), x: W.PAD.x - 18, hdg: Math.PI / 2 };
  const AI = createTransportAI(MV22_AI, { lz: () => lz, home: () => W.krakenSpot(-1, -36), ...hooks });
  return { kind: 'mv22', S, AI, P, lz, fly: (st, cmd) => flyMV22(S, P, st, cmd, DT, S.agl),
    handsSnap: () => ({ i: { ...P.i }, ctl: { ...P.ctl }, thT: P.thT, phT: P.phT, nacT: P.nacT, k: P.k, cMax: P.cMax }),
    simFields: () => ({ contacts: S.body.contacts, tcl: S.c.tcl, rR: S.rR.power, rL: S.rL.power, live: S.live, ias: S.ias, nac: S.nac, beta: S.beta, fuelKg: S.fuelKg, payload: S.payload, rho: S.rho, agl: S.agl }) };
}

mission('ch46', W => ch46(W));
mission('ch46-waveoff', W => { const m = ch46(W); m.AI.hooks.fouled = () => !m.AI.waveoffs; return m; });
mission('mv22', W => mv22(W), { every: 14, secs: 420 });
// corners: boarding holds the spool for 6 s; goHome on short final (the zone was never reached) and again from the
// ground at the LZ; the home lost on the way back (hover, then found again)
mission('ch46-corners', W => {
  let boardT = 0; const m = ch46(W, { board: (ai, dt) => (boardT += dt) > 6 });
  return m;
}, { every: 8, extra: (t, m) => {
  const AI = m.AI;
  if (AI.phase === 'transit' && AI.cmd.dist < 120 && !m.went) { m.went = true; AI.goHome(); }
  if (AI.phase === 'rtb' && m.went === true && AI.t > 20) { m.went = 2; m.home = AI.hooks.home; AI.hooks.home = () => null; }
  if (AI.phase === 'hover' && m.went === 2 && AI.t > 5) { m.went = 3; AI.hooks.home = m.home; }
} });
// a deck turning hard while it waits to land (the quiescent period), a lift-off check with no home hook
mission('ch46-turning-deck', W => { W.deck.w = 0.03; const m = ch46(W); return m; }, { every: 12 });
console.error(`transportai: ${cases.length} cases, ${cases.reduce((n, c) => n + c.steps.length, 0)} AI steps, ${cases.reduce((n, c) => n + c.fly.length, 0)} hands calls`);
report(writeGolden('air/transportai.json', { module: 'transportai+ch46ai+mv22ai', seed: 0, cases }));
