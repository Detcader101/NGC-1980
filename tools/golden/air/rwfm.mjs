#!/usr/bin/env node
// Golden traces for the RUNAWAY aircraft: game/js/units/air/rwfm.js. The RW-4 SHRIKE and the MQ-9 REAPER (turboprop
// engineFn) on the parametric airframe, one frame step from each recorded state (as jetfm.mjs); the SHAHED drone's
// point-mass step and its autopilot (shahedGuide), one call from each recorded state.
// Rust side: native/crates/ngc-air/src/rwfm.rs, test native/crates/ngc-air/tests/rwfm_golden.rs.
//
//   node tools/golden/air/rwfm.mjs
//
// Flights: tools/airbench.mjs's RUNAWAY section (levelled by the AI's flight director, as the bench does) and the corners:
// a SHRIKE overstress and the cat, ground handling and a landing, stores gone, the fuel factor; a REAPER at idle, out of
// fuel (flame-out and the EGT cooling), with a damaged engine, on the ground; SHAHEDs off the rail over a hill, a dive,
// a hard turn, a stall at the speed floor.
import { writeGolden, report } from '../lib.mjs';
import { sea, land, carrierWorld, recorder, game } from './_support/airframe.mjs';

const rw = await game('units/air/rwfm.js');
const { createFD } = await game('units/air/fd.js');
const G = 9.0, DT = 1 / 60;
const cases = [];
const rec = recorder(cases, G);
const clamp = (v, a, b) => Math.min(b, Math.max(a, v));
const ctl1 = (o = {}) => ({ pitch: 0, roll: 0, yaw: 0, brakeL: 0, brakeR: 0, ...o, throttle: [o.thr ?? 0.6] });
function fly(A, secs, c, env = sea) { for (let t = 0; t < secs; t += DT) { A.step(DT, typeof c === 'function' ? c(A, t) : c, env); env.tick && env.tick(DT); if (A.dead) return A.dead; } return null; }
const leveller = (A, gmax) => { const FD = createFD(A, { gmax }); return (alt) => { const n = Math.cos(A.attitude().pitch) + clamp((alt - A.pos.y) * 0.02 - A.vel.y * 0.1, -0.6, 0.6); FD.ctl.pitch = FD.pitchFor(n, DT); FD.ctl.roll = FD.rollFor(0); return FD.ctl; }; };
const NOM1 = { eng: [1], hyd: 1, fcsOk: true, gearOk: true, hookOk: true };

// ------------------------------------------------------------------------------------------------ SHRIKE
{ const S = rec(rw.createShrikeSim(G), 'shrike-top-speed', { every: 300 }); S.reset(0, 0, 0, 0, { running: true, airborne: true, alt: 300, speed: 80 }); for (const e of S.eng) e.n = 0.9; const lv = leveller(S, 9);
  fly(S, 120, () => { const c = lv(300); c.throttle[0] = 1; return c; }); }
{ const P = rec(rw.createShrikeSim(G), 'shrike-pull-roll', { every: 8 }); P.reset(0, 0, 0, 0, { running: true, airborne: true, alt: 300, speed: 85 }); for (const e of P.eng) e.n = 0.9;
  fly(P, 4, (P, t) => ({ pitch: t < 2.5 ? 1 : 0, roll: t > 2.5 ? 1 : 0, yaw: 0, throttle: [1], brakeL: 0, brakeR: 0 })); }
{ const P = rec(rw.createShrikeSim(G), 'shrike-direct-overstress', { every: 3 }); P.reset(0, 0, 0, 0, { running: true, airborne: true, alt: 600, speed: 120 }); P.cas = false; for (const e of P.eng) e.n = 0.95; fly(P, 1.5, ctl1({ pitch: 1, thr: 1 })); }
{ const W = carrierWorld({ x: 0, z: 0, yaw: 0.2, speed: 6 }); const C = rec(rw.createShrikeSim(G), 'shrike-cat', { every: 15 }); C.reset(0, 8, 0, 0, { running: true }); C.attachCat(W); fly(C, 10, (C, t) => ctl1({ thr: t < 0.5 ? 0.3 : 1 }), W); }
{ const A = rec(rw.createShrikeSim(G), 'shrike-taxi', { every: 20 }); A.reset(0, 0, 0, 0.4, { running: true }); fly(A, 6, (A, t) => ctl1({ thr: A.vel.length() < 4 ? 0.3 : 0, yaw: 0.6, brakeL: t > 4 ? 1 : 0, brakeR: t > 4 ? 1 : 0 }), land); }
{ const A = rec(rw.createShrikeSim(G), 'shrike-landing', { every: 5 }); A.reset(0, 0, 0, 0, { running: true, airborne: true, alt: 4, speed: 45 }); A.gear = A.gearCmd = 1; A.flapSel = 2; A.vel.y = -1.5; fly(A, 4, ctl1({ thr: 0.2, pitch: 0.1 }), land); }
{ const A = rec(rw.createShrikeSim(G, { fuelX: 2 }), 'shrike-fuelx-stores-gone', { every: 20 }); A.reset(0, 0, 0, 0, { running: true, airborne: true, alt: 500, speed: 100 }); A.stores[0].on = false; fly(A, 4, ctl1({ thr: 0.9, roll: 0.3 })); }
// ------------------------------------------------------------------------------------------------ REAPER
{ const R = rec(rw.createReaperSim(G), 'reaper-cruise-then-idle', { every: 300 }); R.reset(0, 0, 0, 0, { running: true, airborne: true, alt: 300, speed: 30 }); R.eng[0].n = 0.7; const lv = leveller(R, 2.5);
  fly(R, 120, () => { const c = lv(300); c.throttle[0] = 0.7; return c; }); R.__phase(120, 10); fly(R, 60, () => { const c = lv(300); c.throttle[0] = 0; return c; }); }
{ const R = rec(rw.createReaperSim(G), 'reaper-out-of-fuel', { every: 30 }); R.reset(0, 0, 0, 0, { running: true, airborne: true, alt: 500, speed: 30 }); R.eng[0].n = 0.6; R.fuel = 0.05; fly(R, 12, ctl1({ thr: 0.8, pitch: 0.05 })); }
{ const R = rec(rw.createReaperSim(G), 'reaper-damaged-engine', { every: 20 }); R.reset(0, 0, 0, 0, { running: true, airborne: true, alt: 400, speed: 30 }); R.eng[0].n = 0.6; fly(R, 6, ctl1({ thr: 1, roll: 0.4 }), { ...sea, mods: { ...NOM1, eng: [0.3] } }); fly(R, 2, ctl1({ thr: 1 }), { ...sea, mods: { ...NOM1, eng: [0.01] } }); }
{ const R = rec(rw.createReaperSim(G, { fuelX: 4 }), 'reaper-ground-run', { every: 20 }); R.reset(0, 0, 0, 0, { running: true }); fly(R, 8, (R, t) => ctl1({ thr: t < 6 ? 1 : 0, pitch: t > 5 ? 0.6 : 0 }), land); }
{ const R = rec(rw.createReaperSim(G), 'reaper-cold-on-ground', { every: 20 }); R.reset(0, 0, 0, 0, { running: false }); fly(R, 3, ctl1({ thr: 1 }), land); }

// ------------------------------------------------------------------------------------------------ SHAHED
const shahedState = D => ({ pos: [D.pos.x, D.pos.y, D.pos.z], V: D.V, gam: D.gam, hdg: D.hdg, bank: D.bank, n: D.n, eas: D.eas, t: D.t, dead: D.dead, thrust: D.thrust, vel: [D.vel.x, D.vel.y, D.vel.z], ctl: { ...D.ctl }, ...(D.diving !== undefined ? { diving: D.diving } : {}) });
const hill = (x, z) => 40 * Math.exp(-((x) ** 2 + (z + 600) ** 2) / 30000);
for (const [name, launch, tgt, opts, mod] of [
  ['shahed-hill-dive', [0, 2, 0, 0.1], { x: 120, y: 0, z: -1200 }, undefined, null],
  ['shahed-hard-turn', [50, 5, 50, 2.5, 0.2], { x: -800, y: 30, z: 900 }, { alt: 120, dive: 250 }, null],
  ['shahed-throttle-cut', [0, 2, 0, -0.4], { x: -600, y: 0, z: -2500 }, { alt: 40 }, D => { D.ctl.thr = 0; }],
]) {
  const D = rw.createShahedSim(G); D.launch(...launch); const steps = [], guides = []; let k = 0;
  for (let t = 0; t < 120; t += DT, k++) {
    const g0 = shahedState(D);
    const d = rw.shahedGuide(D, tgt, hill, opts);
    if ((k % 25 === 0 || (D.diving && k % 5 === 0)) && guides.length < 120) guides.push({ before: g0, tgt, opts: opts ?? null, result: d, after: shahedState(D) });
    if (mod) mod(D);
    const s0 = shahedState(D);
    D.step(DT);
    if ((k % 20 === 0 || k < 3 || D.t < 2.6 && D.t > 2.4) && steps.length < 150) steps.push({ dt: DT, before: s0, after: shahedState(D) });
    if (D.pos.y <= hill(D.pos.x, D.pos.z)) { D.dead = true; const s1 = shahedState(D); D.step(DT); steps.push({ dt: DT, before: s1, after: shahedState(D) }); break; }
  }
  cases.push({ name, input: { G, terrain: 'hill' }, steps, guides });
}
{ // slow and high-drag corners: the speed floor, a stall, the wing's g limit, a dead drone
  const D = rw.createShahedSim(G); D.launch(0, 600, 0, 1, -0.2); D.V = 6; D.t = 10; D.ctl = { bank: 1.2, gam: 0.8, thr: 0 }; const steps = [];
  for (let i = 0; i < 80; i++) { const s0 = shahedState(D); D.step(i % 2 ? 0.05 : DT); steps.push({ dt: i % 2 ? 0.05 : DT, before: s0, after: shahedState(D) }); }
  cases.push({ name: 'shahed-corners', input: { G, terrain: 'hill' }, steps, guides: [] });
}
let n = 0; for (const c of cases) n += c.steps.length + (c.guides ? c.guides.length : 0);
console.error(`rwfm: ${cases.length} cases, ${n} records`);
report(writeGolden('air/rwfm.json', { module: 'rwfm', seed: 0, cases }));
