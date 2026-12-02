#!/usr/bin/env node
// Golden traces for the CH-46E Sea Knight: game/js/units/air/rotary/ch46fm.js on the rotary kit (rb.js rigid body and
// gear, rotor.js blade-element rotors), flown by rotary/pilot.js. Rust side: native/crates/ngc-air/src/rotary/,
// test native/crates/ngc-air/tests/ch46_golden.rs.
//
//   node tools/golden/air/ch46fm.mjs
//
// One frame step (S.step(dt, ctl, env), 2 substeps at 1/60 s) from each recorded state: the sim, both rotors and the
// body complete, including rb.js's closure (gear slip anchors, wasDown, the previous load sum, and the gear friction
// the wheel brakes set), read through _support/instrument.mjs. Flights: tools/ch46bench.mjs's and the corners: the
// player's cold start (condition levers, starters, rotor brake), wheel brakes released, damage (a rotor, an engine's
// share, no fuel, SAS out), the N2 beep, a hard landing, a crash, a roll-over, ditching (and floating), an obstruction,
// thin air, other frame times. Also the pilot's own step and the rotor's pure functions.
import { writeGolden, report, game } from '../lib.mjs';
import { instrument } from './_support/instrument.mjs';

instrument({ 'units/air/rotary/rb.js': [['  return B;\n}\n', '  B.__hidden = { slip, get wasDown() { return wasDown; }, get nsumPrev() { return nsumPrev; }, P };\n  return B;\n}\n']] });
const { createCH46Sim, CH46 } = await game('units/air/rotary/ch46fm.js');
const { createPilot, stateOf } = await game('units/air/rotary/pilot.js');
const RO = await game('units/air/rotary/rotor.js');
const RB = await game('units/air/rotary/rb.js');
const DT = 1 / 60, KT = 1.94384, FT = 3.28084;
const clamp = (v, a, b) => Math.min(b, Math.max(a, v));
const isaRho = h => 1.225 * (1 - 2.25577e-5 * h) ** 4.2559;
const sea = (rho = 1.225) => ({ groundY: () => -800, water: () => false, rho, desc: { kind: 'flat', g: -800, water: false, rho } });
const land = (rho = 1.225, y = 0) => ({ groundY: () => y, water: () => false, rho, desc: { kind: 'flat', g: y, water: false, rho } });

// ------------------------------------------------------------------------------------------------ snapshots
const ROT = ['li', 'tx', 'ty', 'T', 'Q', 'ct', 'cq', 'mu', 'lam', 'lc', 'stall', 'vrs', 'ge', 'aRet', 'power', 'vi'];
const rotor = R => { const o = { F: [...R.F], M: [...R.M] }; for (const k of ROT) o[k] = R[k]; if (R._t !== undefined) o._t = R._t; return o; };
const body = B => ({ pos: [...B.pos], vel: [...B.vel], q: [...B.q], w: [...B.w], F: [...B.F], M: [...B.M], contacts: B.contacts, load: B.load, landed: B.landed, agl: B.agl,
  wet: B.wet, gearDown: B.gearDown, maxSink: B.maxSink, obstructed: B.obstructed, touch: B.touch ? { ...B.touch } : null,
  slip: B.__hidden.slip.map(s => [...s]), wasDown: B.__hidden.wasDown, nsumPrev: B.__hidden.nsumPrev, gear: B.__hidden.P.gear.map(g => ({ mu: g.mu, ...(g.muS !== undefined ? { muS: g.muS } : {}) })) });
function snap(S) {
  const s = { payload: S.payload, fuelKg: S.fuelKg, omega: S.omega, eng: S.eng.map(e => ({ ...e })), c: { ...S.c }, sas: S.sas, lct: S.lct, ias: S.ias, vz: S.vz, agl: S.agl, landed: S.landed,
    torque: S.torque, power: S.power, dead: S.dead || '', rho: S.rho, vib: S.vib, rf: rotor(S.rf), ra: rotor(S.ra), body: body(S.body) };
  for (const k of ['govI', 'live', 'pAvail']) if (S[k] !== undefined) s[k] = S[k];
  if (S.mods) s.mods = { ...S.mods };
  return s;
}
const descOf = env => { const d = typeof env.desc === 'function' ? env.desc() : env.desc; const o = { ...d }; if (env.mods) o.mods = { ...env.mods }; if (env.floats) o.floats = true; return o; };
const cases = [];
function rec(S, name, { every = 20, first = 2, cap = 30 } = {}) {
  const c = { name, input: { G: S.__G ?? 9.81 }, steps: [] }; cases.push(c);
  const step = S.step.bind(S); let f = 0;
  S.__phase = (e, more = 0) => { every = e; f = 0; cap += more; };
  S.step = (dt, ctl, env) => {
    const before = snap(S), k = JSON.parse(JSON.stringify(ctl)), d = descOf(env);
    const r = step(dt, ctl, env);
    if ((f < first || f % every === 0 || S.events.length) && c.steps.length < cap) c.steps.push({ dt, ctl: k, env: d, before, after: snap(S), ret: r || '', events: [...S.events] });
    f++; return r;
  };
  return S;
}
function run(S, secs, step, env, each) { for (let t = 0; t < secs; t += DT) { const c = step(t); const e = S.step(DT, c, env); if (each) each(t, e); if (S.dead) return; } }
function mk(name, o = {}, r = {}) {
  const S = rec(createCH46Sim(), name, r); S.reset([0, o.alt ?? 300, 0], 0, false); S.body.vel[2] = -(o.speed ?? 0);
  if (o.gw) S.payload = o.gw - (CH46.EMPTY + CH46.CREW + S.fuelKg);
  const P = createPilot(CH46.PILOT); P.reset(o.coll ?? 0.5); return { S, P, st: {} };
}
const trim = (A, Vf, env = sea(), secs = 40, cmd = {}, agl) => run(A.S, secs, () => { stateOf(A.S.body, A.st); return A.P.step(A.st, DT, { vx: 0, vz: -Vf, vy: agl === undefined ? 0 : clamp((agl - A.S.agl) * 0.8, -1, 1), hdg: 0, ...cmd }); }, env);
const pilotCalls = [];
function climb(A, Vf, limit, env = sea(), secs = 45) { let c = A.S.c.coll || 0.5; run(A.S, secs, () => { stateOf(A.S.body, A.st); const k = A.P.step(A.st, DT, { vx: 0, vz: -Vf, vy: 0, hdg: 0, collFix: c }); c = clamp(c + (limit - A.S.rf.power - A.S.ra.power) / limit * 0.6 * DT, 0, 1); return k; }, env); }

// ------------------------------------------------------------------------------------------------ the bench's flights
for (const [nm, mod] of [['lon', c => c.lon += 0.3], ['lat', c => c.lat += 0.3], ['ped', c => c.ped += 0.3], ['coll', c => c.coll += 0.08]]) {
  const A = mk(`sas-off-step-${nm}`, {}, { every: Infinity, first: 1 }); trim(A, 0, sea(), 25); const c = { ...A.P.ctl, sas: false }; mod(c); A.S.__phase(6, 10); run(A.S, 0.8, () => c, sea());
}
for (const kt of [0, 40, 80, 120, 140]) { const A = mk(`trim-${kt}kt`, { speed: kt / KT }, { every: 300 }); trim(A, kt / KT); }
{ const A = mk('mtow-152kt', { speed: 152 / KT, gw: CH46.MTOW }, { every: 300 }); trim(A, 152 / KT, sea(), 35); }
{ const A = mk('climb-mtow', { speed: 75 / KT, gw: CH46.MTOW }, { every: 300 }); climb(A, 75 / KT, CH46.XMSN); }
for (const ft of [3000, 7000, 11000]) { const rho = isaRho(ft / FT); const A = mk(`hover-${ft}ft`, { gw: CH46.MTOW }, { every: 250 }); trim(A, 0, sea(rho), 25);
  const B = mk(`hover-ige-${ft}ft`, { gw: CH46.MTOW, alt: CH46.CG_H + 3.05 }, { every: 250 }); trim(B, 0, land(rho), 25, {}, 3.05); }
{ const A = mk('single-engine', { speed: 36 }, { every: Infinity, first: 1 }); trim(A, 36, sea(), 20); A.S.eng[1].ok = false; A.S.__phase(150, 16); climb(A, 36, CH46.P_ENG, sea(), 40); }
{ const B = mk('autorotation', { speed: 41 }, { every: Infinity, first: 1 }); trim(B, 41, sea(), 20); B.S.eng[0].ok = B.S.eng[1].ok = false; B.S.__phase(150, 16); let c = 0.25;
  run(B.S, 40, () => { stateOf(B.S.body, B.st); const k = B.P.step(B.st, DT, { vx: 0, vz: -41, hdg: 0, collFix: c }); c = clamp(c + (B.S.rpm - 1.0) * 1.2 * DT, 0, 1); return k; }, sea()); }
for (const sas of [false, true]) { const A = mk(`kick-sas-${sas}`, { speed: 51 }, { every: Infinity, first: 1 }); trim(A, 51, sea(), 25); const c = { ...A.P.ctl, sas }; A.S.body.w[1] = 0.03; A.S.__phase(20, 18); run(A.S, 6, () => c, sea()); }
{ const env = land(); const S = rec(createCH46Sim(), 'parked-lift-land', { every: 40, cap: 60 }); S.reset([3, 0, 4], 0.4, true, env); S.step(DT, { coll: 0 }, env); run(S, 12, () => ({ coll: 0 }), env);
  const P = createPilot(CH46.PILOT); P.reset(0.2); const st = {};
  run(S, 30, (t) => { stateOf(S.body, st); const vy = t < 12 ? clamp(3 - S.agl, -1, 1.5) : -0.6; return P.step(st, DT, { vx: 0, vz: 0, vy, hdg: 0.4 }); }, env); }
{ const deck = { x: 0, z: 0, yaw: 0, sp: 6, w: 0.01 };
  const denv = { groundY: (x, z) => Math.hypot(x - deck.x, z - deck.z) < 50 ? 8 : -500, water: () => false, surfVel: () => ({ vx: -Math.sin(deck.yaw) * deck.sp, vz: -Math.cos(deck.yaw) * deck.sp, w: deck.w, cx: deck.x, cz: deck.z }),
    desc: () => ({ kind: 'deck', x: deck.x, z: deck.z, r: 50, h: 8, vx: -Math.sin(deck.yaw) * deck.sp, vz: -Math.cos(deck.yaw) * deck.sp, w: deck.w }) };
  const D = rec(createCH46Sim(), 'moving-deck', { every: 40 }); D.reset([4, 9, 5], 0, true, denv);
  for (let t = 0; t < 20; t += DT) { D.step(DT, { coll: 0 }, denv); deck.x += -Math.sin(deck.yaw) * deck.sp * DT; deck.z += -Math.cos(deck.yaw) * deck.sp * DT; deck.yaw += deck.w * DT; } }
// ------------------------------------------------------------------------------------------------ corners
{ // the player's start: cold, condition levers to GROUND IDLE, starters, light-off, FLY, rotor brake, wheel brakes off
  const env = land(); const S = rec(createCH46Sim(), 'cold-start', { every: 60, cap: 60 }); S.reset([0, 0, 0], 0, true, env); S.coldStart();
  let t = 0; for (; t < 70; t += DT) { const k = { coll: 0, ecl0: t < 2 ? 0 : t < 40 ? 0.5 : 1, ecl1: t < 2 ? 0 : t < 40 ? 0.5 : 1, start0: t > 3 && t < 18, start1: t > 8 && t < 23, rbrake: t < 6, brake: t < 50 ? 1 : 0.2 }; S.step(DT, k, env); }
  for (let i = 0; i < 300; i++) S.step(DT, { coll: 0.05, ecl0: 0, ecl1: 0, rbrake: i > 120, brake: 0, beep: 0 }, env);
}
{ const A = mk('damage', { speed: 30 }, { every: 30 }); trim(A, 30, sea(), 3);
  run(A.S, 6, (t) => { stateOf(A.S.body, A.st); return A.P.step(A.st, DT, { vx: 0, vz: -30, vy: 0, hdg: 0 }); }, { ...sea(), mods: { liftF: 0.7, engK0: 0.4, sasOk: false, vib: 0.2, eng1: false } });
  run(A.S, 4, (t) => { stateOf(A.S.body, A.st); return A.P.step(A.st, DT, { vx: 0, vz: -30, vy: 0, hdg: 0 }); }, { ...sea(), mods: { fuel: 0, liftA: 0.8 } }); }
{ const A = mk('beep-and-eng-switch', { speed: 20 }, { every: 15 }); trim(A, 20, sea(), 3); run(A.S, 4, (t) => { stateOf(A.S.body, A.st); return { ...A.P.step(A.st, DT, { vx: 0, vz: -20, vy: 1, hdg: 0.3 }), beep: 0.03, eng0: t < 2 }; }, sea()); }
for (const [nm, vy, hs, roll] of [['hard-landing', -5.5, 0, 0], ['crash-landing', -10, 0, 0], ['roll-over', -1, 0, 0.75], ['run-on', -1, 9, 0]]) {
  const env = land(); const S = rec(createCH46Sim(), nm, { every: 3 }); S.reset([0, CH46.CG_H + 1.2, 0], 0, false); S.body.vel[1] = vy; S.body.vel[2] = -hs; S.body.q = RB.qFromYPR(0, 0, roll); run(S, 2, () => ({ coll: 0.3 }), env);
}
{ const wet = { groundY: () => 0, water: () => true, rho: 1.225, desc: { kind: 'flat', g: 0, water: true, rho: 1.225 } };
  const S = rec(createCH46Sim(), 'ditch', { every: 3 }); S.reset([0, CH46.CG_H + 0.5, 0], 0, false); S.body.vel[1] = -1; run(S, 1, () => ({ coll: 0.3 }), wet);
  const F = rec(createCH46Sim(), 'float', { every: 6 }); F.reset([0, CH46.CG_H + 0.5, 0], 0, false); F.body.vel[1] = -1; run(F, 2, () => ({ coll: 0.3 }), { ...wet, floats: true }); }
{ const step = { groundY: (x, z) => z < -6 ? 6 : 0, water: () => false, rho: 1.225, desc: { kind: 'step', g0: 0, g1: 6, zEdge: -6 } };
  const S = rec(createCH46Sim(), 'obstruction', { every: 2 }); S.reset([0, CH46.CG_H + 0.2, 0], 0, false); S.body.vel[2] = -12; run(S, 2, () => ({ coll: 0.45 }), step); }
{ const A = mk('frame-times', { speed: 25 }, { every: 1 }); trim(A, 25, sea(), 2); for (const dt of [1 / 30, 1 / 144, 0, 0.1, 1 / 120]) for (let i = 0; i < 3; i++) { stateOf(A.S.body, A.st); A.S.step(dt, A.P.step(A.st, Math.max(dt, 1e-3), { vx: 0, vz: -25, hdg: 0 }), sea()); } }

// ------------------------------------------------------------------------------------------------ the pilot and the rotor's pure functions
{
  const S = createCH46Sim(); S.reset([0, 300, 0], 0.3, false); S.body.vel = [3, -1, -20]; S.body.w = [0.05, -0.02, 0.1]; S.body.q = RB.qFromYPR(0.3, 0.1, -0.2);
  const P = createPilot(CH46.PILOT); P.reset(0.45); const calls = [];
  const cmds = [{ vx: 0, vz: -20, vy: 0, hdg: 0 }, { vx: 5, vz: 3, vy: 2, hdg: null }, { vx: -10, vz: 0, vy: -1, hdg: 2.5, ax: 0.5, az: -0.3, tilt: 0.1 }, { collFix: 0.6, pitch: 0.05, roll: -0.1, kv: 1.2, aMax: 3 }, {}];
  for (let i = 0; i < 60; i++) { const st = stateOf(S.body, {}); const before = { i: { ...P.i }, ctl: { ...P.ctl }, thT: P.thT, phT: P.phT }; const cmd = cmds[i % cmds.length];
    const r = P.step(st, DT * (1 + i % 3), cmd); calls.push({ st, cmd: JSON.parse(JSON.stringify(cmd)), dt: DT * (1 + i % 3), before, after: { i: { ...P.i }, ctl: { ...r }, thT: P.thT, phT: P.phT, rT: P.rT } });
    S.step(DT, r, sea()); }
  const bodyStates = [[0, 0, 0, 1], RB.qFromYPR(1, 0.2, -0.4), RB.qFromYPR(-2, -1.2, 2.9), RB.qFromYPR(3, 1.5707, 0)].map(q => ({ q, att: RB.attitude(q, {}), norm: RB.qnorm([...q].map(x => x * 1.3)) }));
  const pts = []; for (const ct of [-0.004, 0, 0.002, 0.006, 0.01]) for (const lc of [-0.1, -0.03, 0, 0.02, 0.2]) for (const mu of [0, 0.05, 0.2, 0.4]) pts.push([ct, lc, mu]);
  cases.unshift({ name: 'pure', input: { ctlcmu: pts, yprs: [[0.3, 0.1, -0.2], [-1, 0.5, 2], [3, -1.4, 0.1]], hyp: [[1, 2, 3, 4], [0, 0, 0, 0], [1e-300, 3e-300, 0, 2e-300], [5, -12, 0.5, 1e10]] },
    output: { inflow: pts.map(p => RO.inflowTarget(...p)), vrs: pts.map(p => RO.vrsLevel(...p)), ypr: [[0.3, 0.1, -0.2], [-1, 0.5, 2], [3, -1.4, 0.1]].map(a => RB.qFromYPR(...a)), quats: bodyStates,
      hypot4: [[1, 2, 3, 4], [0, 0, 0, 0], [1e-300, 3e-300, 0, 2e-300], [5, -12, 0.5, 1e10]].map(a => Math.hypot(...a)), pilot: calls } });
}
let n = 0; for (const c of cases) n += c.steps ? c.steps.length : 0;
console.error(`ch46fm: ${cases.length} cases, ${n} recorded steps`);
report(writeGolden('air/ch46fm.json', { module: 'ch46fm+rb+rotor+pilot', seed: 0, cases }));
