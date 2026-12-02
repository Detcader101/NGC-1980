#!/usr/bin/env node
// Golden traces for the MV-22B Osprey: game/js/units/air/rotary/mv22fm.js (createMV22Sim, vStall, corridor) flown by
// rotary/tiltpilot.js (createTiltPilot, nacFor). Rust side: native/crates/ngc-air/src/rotary/mv22.rs, tiltpilot.rs;
// test native/crates/ngc-air/tests/mv22_golden.rs.
//
//   node tools/golden/air/mv22fm.mjs
//
// One frame step from each recorded state (sim, both proprotors, the body with rb.js's closure). Flights:
// tools/mv22bench.mjs's (helicopter and airplane control signs, the 47,500 lb hover, level flight across the
// conversion corridor, top speed, the airplane-mode climb, the conversion, one engine out at 200 kt, parked, the
// proprotor strike), tools/rotarycontactbench.mjs's deep contacts, and the corners: the rotor brake, an engine switched
// off, damage, flaps, the gear left up by hand (belly landing on land and in the water), floating, other frame times.
// The tilt-rotor pilot: sampled calls with the sim's state, the command and the pilot's state before and after.
import { writeGolden, report } from '../lib.mjs';
import { rotorSnap, bodySnap, sea, land, recorder, game } from './_support/rotary.mjs';

const { createMV22Sim, MV22 } = await game('units/air/rotary/mv22fm.js');
const { createTiltPilot, nacFor } = await game('units/air/rotary/tiltpilot.js');
const { stateOf } = await game('units/air/rotary/pilot.js');
const DT = 1 / 60, KT = 1.94384, LB = 2.20462;
const clamp = (v, a, b) => Math.min(b, Math.max(a, v));

function snap(S) {
  const s = { payload: S.payload, fuelKg: S.fuelKg, omega: S.omega, eng: S.eng.map(e => ({ ...e })), nac: S.nac, nacCmd: S.nacCmd, gear: S.gear, gearCmd: S.gearCmd, flap: S.flap,
    c: { ...S.c }, ias: S.ias, alpha: S.alpha, beta: S.beta, agl: S.agl, landed: S.landed, power: S.power, torque: S.torque, dead: S.dead || '', rho: S.rho,
    wingL: S.wingL, download: S.download, rpmCmd: S.rpmCmd, kH: S.kH, thGov: S.thGov, rR: rotorSnap(S.rR), rL: rotorSnap(S.rL), body: bodySnap(S.body) };
  for (const k of ['th75', 'osI', 'govI', 'live']) if (S[k] !== undefined) s[k] = S[k];
  if (S.mods) s.mods = { ...S.mods };
  return s;
}
const cases = [], pilotCalls = [];
const rec = recorder(cases, snap);
function run(S, secs, step, env, each) { for (let t = 0; t < secs; t += DT) { const c = step(t); const e = S.step(DT, c, env); if (each) each(t, e); if (S.dead) return; } }
let pc = 0;
/** the tilt pilot with its step wrapped: every 37th call recorded */
function tilt(S) {
  const P = createTiltPilot(MV22.PILOT, S), step = P.step.bind(P);
  P.step = (s, dt, cmd) => {
    if (pc++ % 37 !== 0 || pilotCalls.length >= 160) return step(s, dt, cmd);
    const before = { i: { ...P.i }, ctl: { ...P.ctl }, thT: P.thT, phT: P.phT, nacT: P.nacT, k: P.k }, sim = snap(S);
    const r = step(s, dt, cmd);
    pilotCalls.push({ st: { ...s }, dt, cmd: JSON.parse(JSON.stringify(cmd)), sim, before, after: { i: { ...P.i }, ctl: { ...r }, thT: P.thT, phT: P.phT, nacT: P.nacT, k: P.k } });
    return r;
  };
  return P;
}
function mk(name, o = {}, r = {}) {
  const S = rec(createMV22Sim(), name, r); const kt = o.kt ?? 0, nac = o.nac ?? nacFor(kt, 151);
  if (o.gw) S.payload = o.gw - (MV22.EMPTY + MV22.CREW + S.fuelKg);
  S.reset([0, o.alt ?? 600, 0], 0, false, null, nac); S.body.vel[2] = -kt / KT; S.gear = S.gearCmd = kt > 80 ? 0 : 1;
  const P = tilt(S); P.reset(0.5); return { S, P, st: {} };
}
const trim = (A, kt, secs = 50, cmd = {}, env = sea()) => run(A.S, secs, () => { stateOf(A.S.body, A.st); return A.P.step(A.st, DT, { vx: 0, vz: -kt / KT, vy: 0, hdg: 0, agl: 600, ...cmd }); }, env);

// ------------------------------------------------------------------------------------------------ the bench's flights
for (const kt of [0, 240]) for (const [nm, mod] of [['lon', c => c.lon += 0.3], ['lat', c => c.lat += 0.3], ['ped', c => c.ped += 0.3]]) {
  const A = mk(`sign-${kt}kt-${nm}`, { kt }, { every: Infinity, first: 1 }); trim(A, kt, 30); const c = { ...A.P.ctl }; mod(c); A.S.__phase(8, 8); run(A.S, 0.8, () => c, sea());
}
{ const A = mk('sign-tcl', {}, { every: Infinity, first: 1 }); trim(A, 0, 30); const c = { ...A.P.ctl }; c.tcl += 0.08; A.S.__phase(8, 8); run(A.S, 0.8, () => c, sea()); }
{ const A = mk('hover-47500lb', { gw: 47500 / LB }, { every: 200 }); trim(A, 0, 40); }
for (const kt of [40, 110, 170, 230, 260]) { const A = mk(`corridor-${kt}kt`, { kt }, { every: 300 }); trim(A, kt, 55); }
{ const A = mk('vmax-280kt', { kt: 280, nac: 0 }, { every: 300 }); run(A.S, 45, () => { stateOf(A.S.body, A.st); return A.P.step(A.st, DT, { vx: 0, vz: -280 / KT, vy: 0, hdg: 0, agl: 600, nac: 0 }); }, sea()); }
{ const A = mk('climb-154kcas', { kt: 154, nac: 0, gw: MV22.MTOW_V }, { every: 250 }); let pI = 0.1;
  run(A.S, 40, () => { stateOf(A.S.body, A.st); const e = A.st.vf * KT - 154; pI = clamp(pI + e * 0.0015 * DT, -0.1, 0.4); const k = A.P.step(A.st, DT, { vx: 0, vz: -154 / KT, vy: 0, hdg: 0, agl: 600, nac: 0, pitch: clamp(pI + e * 0.01, -0.1, 0.45) }); k.tcl = 0.72; return k; }, sea()); }
{ const A = mk('conversion', { kt: 0 }, { every: 60 }); A.S.nacCmd = 0; run(A.S, 20, () => ({ tcl: 0.69, nac: 0 }), sea()); }
{ const E = mk('one-engine-200kt', { kt: 200, nac: 0 }, { every: Infinity, first: 1 }); trim(E, 200, 25, { nac: 0 }); E.S.eng[0].ok = false; E.S.__phase(200, 12); trim(E, 200, 35, { nac: 0 }); }
{ const env = land(); const S = rec(createMV22Sim(), 'parked-then-strike', { every: 40, cap: 40 }); S.reset([2, 0, 3], 0.3, true, env); S.step(DT, { tcl: 0 }, env);
  run(S, 10, () => ({ tcl: 0, nac: 90, gear: 1 }), env); run(S, 6, () => ({ tcl: 0, nac: 0, gear: 1 }), env); }
// rotarycontactbench: deep contact under a raised "deck"
for (const dt of [1 / 60, 0.1]) for (const depth of [3, 70]) { const S = rec(createMV22Sim(), `deep-contact-${depth}m-${Math.round(1 / dt)}hz`, { every: 1, cap: 6 }); S.reset([0, 60, 0], 0, false);
  const env = { groundY: () => 60 + depth, water: () => false, desc: { kind: 'flat', g: 60 + depth, water: false } }; for (let i = 0; i < 30 && !S.dead; i++) S.step(dt, { tcl: 0.5, nac: 90 }, env); }
// ------------------------------------------------------------------------------------------------ corners
{ const env = land(); const S = rec(createMV22Sim(), 'rotor-brake-engine-off', { every: 20 }); S.reset([0, 0, 0], 0, true, env); run(S, 6, (t) => ({ tcl: 0, nac: 90, eng0: false, eng1: t < 3, rotorBrake: t > 2, flap: 0.3 }), env); }
{ const A = mk('damage', { kt: 60 }, { every: 30 }); trim(A, 60, 3); run(A.S, 6, () => { stateOf(A.S.body, A.st); return { ...A.P.step(A.st, DT, { vx: 0, vz: -60 / KT, vy: 0, hdg: 0.5, agl: 600 }), flap: 0.6 }; }, { ...sea(), mods: { sasOk: false, liftR: 0.8, eng1: false } }); }
for (const [nm, wet] of [['belly-land', false], ['belly-water', true]]) { const S = rec(createMV22Sim(), nm, { every: 3 }); S.reset([0, 3.5, 0], 0, false, null, 60); S.body.gearDown = false; S.body.vel[2] = -40; S.body.vel[1] = -1;
  run(S, 2, () => ({ tcl: 0.4, nac: 60 }), { groundY: () => 0, water: () => wet, rho: 1.225, desc: { kind: 'flat', g: 0, water: wet, rho: 1.225 } }); }
{ const S = rec(createMV22Sim(), 'float', { every: 6 }); S.reset([0, MV22.CG_H + 0.5, 0], 0, false); S.body.vel[1] = -1;
  run(S, 2, () => ({ tcl: 0.4 }), { groundY: () => 0, water: () => true, rho: 1.225, floats: true, desc: { kind: 'flat', g: 0, water: true, rho: 1.225 } }); }
{ const S = rec(createMV22Sim(), 'hard-landing', { every: 3 }); S.reset([0, MV22.CG_H + 1.2, 0], 0, false); S.body.vel[1] = -6; run(S, 2, () => ({ tcl: 0.3 }), land()); }
{ const A = mk('frame-times', { kt: 50 }, { every: 1 }); trim(A, 50, 2); for (const dt of [1 / 30, 1 / 144, 0, 0.1]) for (let i = 0; i < 3; i++) { stateOf(A.S.body, A.st); A.S.step(dt, A.P.step(A.st, Math.max(dt, 1e-3), { vx: 0, vz: -50 / KT, hdg: 0, agl: 600 }), sea()); } }
{ const A = mk('pilot-gear-cmds', { kt: 100 }, { every: 60 }); run(A.S, 8, (t) => { stateOf(A.S.body, A.st); return A.P.step(A.st, DT, { vx: 20, vz: -40, vy: t < 4 ? 3 : -2, hdg: null, agl: t < 4 ? 10 : 99, gear: t > 6 ? 1 : undefined, ax: 0.5, az: -0.2 }); }, sea()); }

// ------------------------------------------------------------------------------------------------ pure
{ const S = createMV22Sim(); const vs = []; for (const pl of [0, 1800, 5000]) for (const rho of [1.225, 0.9]) { S.payload = pl; S.rho = rho; vs.push({ pl, rho, vStall: S.vStall, cor: [0, 30, 60, 75, 80, 95, 100].map(n => S.corridor(n)) }); }
  cases.unshift({ name: 'pure', input: {}, output: { vstall: vs, nacFor: [0, 50, 100, 150, 170, 185, 195, 205, 250].map(kt => [nacFor(kt), nacFor(kt, 120)]), pilot: pilotCalls } }); }
let n = 0; for (const c of cases) n += c.steps ? c.steps.length : 0;
console.error(`mv22fm: ${cases.length} cases, ${n} recorded steps, ${pilotCalls.length} pilot calls`);
report(writeGolden('air/mv22fm.json', { module: 'mv22fm+tiltpilot', seed: 0, cases }));
