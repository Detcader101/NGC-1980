#!/usr/bin/env node
// Golden traces for the RW-3 WASP ducted-fan drone: game/js/units/air/rotary/waspfm.js (createWaspSim, flowFor),
// flown by rotary/pilot.js with WASP_PILOT. Rust side: native/crates/ngc-air/src/rotary/wasp.rs, test
// native/crates/ngc-air/tests/wasp_golden.rs.
//
//   node tools/golden/air/waspfm.mjs
//
// One frame step from each recorded state. Flights: tools/waspbench.mjs's (hover, edgewise 0-40 m/s, stabiliser off,
// vane and fan-split responses, top speed, the landing), tools/rotarycontactbench.mjs's deep contacts, and: reduced
// power, the stabiliser failed, a payload (S.extra), ditching, a hard landing, a roll-over, other frame times.
// Also flowFor over a grid of power, density and climb speed.
import { writeGolden, report } from '../lib.mjs';
import { bodySnap, sea, land, recorder, game } from './_support/rotary.mjs';

const { createWaspSim, WASP } = await game('units/air/rotary/waspfm.js');
const { WASP_PILOT } = await game('units/air/rotary/waspai.js');
const { createPilot, stateOf } = await game('units/air/rotary/pilot.js');
const RB = await game('units/air/rotary/rb.js');
const DT = 1 / 60;
const clamp = (v, a, b) => Math.min(b, Math.max(a, v));
function snap(S) {
  const s = { thrust: S.thrust, power: S.power, vf: S.vf, lipM: S.lipM, momDrag: S.momDrag, agl: S.agl, landed: S.landed, dead: S.dead || '', rho: S.rho, ductShare: S.ductShare,
    thrCmd: S.thrCmd, sas: S.sas, body: bodySnap(S.body) };
  if (S.extra !== undefined) s.extra = S.extra;
  if (S.mods) s.mods = { ...S.mods };
  return s;
}
const cases = [];
const rec = recorder(cases, snap);
function run(S, secs, step, env) { for (let t = 0; t < secs; t += DT) { S.step(DT, step(t), env); if (S.dead) return; } }
const mk = (name, o = {}, r = {}) => { const S = rec(createWaspSim(), name, r); S.reset([0, o.alt ?? 200, 0], 0, false); S.body.vel[2] = -(o.speed ?? 0); S.power = 0.55 * WASP.P_MAX; const P = createPilot(WASP_PILOT); P.reset(0.55); return { S, P, st: {} }; };
const fly = (A, c) => { stateOf(A.S.body, A.st); const k = A.P.step(A.st, DT, c); return { thr: k.coll, pitch: k.lon, roll: k.lat, yaw: k.ped }; };
const trim = (A, Vf, secs = 25, env = sea()) => run(A.S, secs, () => fly(A, { vx: 0, vz: -Vf, vy: 0, hdg: 0 }), env);

for (const v of [0, 10, 20, 30, 40]) { const A = mk(`edgewise-${v}`, { speed: v }, { every: 150 }); trim(A, v); }
{ const A = mk('stabiliser-off', { speed: 10 }, { every: Infinity, first: 1 }); trim(A, 10, 10); A.S.sas = false; const c = { thr: A.S.thrCmd, pitch: 0, roll: 0, yaw: 0 }; A.S.__phase(10, 18); run(A.S, 3, () => c, sea()); }
for (const [nm, mod] of [['pitch', k => k.pitch = 0.4], ['roll', k => k.roll = 0.4], ['yaw', k => k.yaw = 0.5]]) {
  const B = mk(`vane-${nm}`, {}, { every: Infinity, first: 1 }); trim(B, 0, 15); const k = { thr: B.S.thrCmd, pitch: 0, roll: 0, yaw: 0 }; mod(k); B.S.__phase(6, 6); run(B.S, 0.6, () => k, sea()); }
{ const B = mk('top-speed', { speed: 40 }, { every: 120 }); run(B.S, 30, () => fly(B, { vx: 0, vz: -80, vy: 0, hdg: 0 }), sea()); }
{ const A = mk('landing', { alt: 15 }, { every: 60, cap: 40 }); const env = land(); run(A.S, 25, () => fly(A, { vx: 0, vz: 0, vy: -clamp(0.3 + A.S.agl * 0.3, 0.3, 2), hdg: 0 }), env); }
for (const dt of [1 / 60, 0.1]) for (const depth of [3, 70]) { const S = rec(createWaspSim(), `deep-contact-${depth}m-${Math.round(1 / dt)}hz`, { every: 1, cap: 6 }); S.reset([0, 60, 0], 0, false);
  const env = { groundY: () => 60 + depth, water: () => false, desc: { kind: 'flat', g: 60 + depth, water: false } }; for (let i = 0; i < 30 && !S.dead; i++) S.step(dt, { thr: 0.5 }, env); }
{ const A = mk('damage-payload', { speed: 15 }, { every: 30 }); A.S.extra = 80; trim(A, 15, 3); run(A.S, 6, () => fly(A, { vx: 5, vz: -15, vy: 1, hdg: 1 }), { ...sea(), mods: { power: 0.6, sasOk: false } }); }
{ const S = rec(createWaspSim(), 'ditch', { every: 3 }); S.reset([0, 1.5, 0], 0, false); S.body.vel[1] = -2; run(S, 1.5, () => ({ thr: 0.2 }), { groundY: () => 0, water: () => true, rho: 1.225, desc: { kind: 'flat', g: 0, water: true, rho: 1.225 } }); }
{ const S = rec(createWaspSim(), 'hard-landing', { every: 2 }); S.reset([0, 2, 0], 0, false); S.body.vel[1] = -7; run(S, 1, () => ({ thr: 0.1 }), land()); }
{ const S = rec(createWaspSim(), 'roll-over', { every: 2 }); S.reset([0, 1.4, 0], 0, false); S.body.q = RB.qFromYPR(0, 0, 1.0); S.body.vel[1] = -1; run(S, 1.5, () => ({ thr: 0.2, roll: 1 }), land()); }
{ const S = rec(createWaspSim(), 'parked', { every: 30 }); S.reset([0, 0, 0], 0.5, true, land()); run(S, 4, (t) => ({ thr: t < 2 ? 0 : 0.55, yaw: 0.3 }), land()); }
{ const A = mk('frame-times', { speed: 8 }, { every: 1 }); trim(A, 8, 2); for (const dt of [1 / 30, 1 / 144, 0, 0.1]) for (let i = 0; i < 3; i++) A.S.step(dt, fly(A, { vx: 0, vz: -8, hdg: 0 }), sea()); }
{ const B = createWaspSim(); const pts = []; for (const P of [1, 5e4, 1.4e5, 2.6e5]) for (const rho of [1.225, 0.8]) for (const vax of [0, 3, 12]) { const r = B.flowFor(P, rho, vax); pts.push({ P, rho, vax, T: r.T, u: r.u }); }
  cases.unshift({ name: 'pure', output: { flow: pts } }); }
let n = 0; for (const c of cases) n += c.steps ? c.steps.length : 0;
console.error(`waspfm: ${cases.length} cases, ${n} recorded steps`);
report(writeGolden('air/waspfm.json', { module: 'waspfm', seed: 0, cases }));
