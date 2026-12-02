#!/usr/bin/env node
// Golden traces for the F-14A TOMCAT on the parametric airframe: game/js/units/air/tomcatfm.js (TOMCAT_AF, cadcSweep,
// wingTip, loadout, the tf30 compressor-stall hook, the sweep config, the aero cache).
// Rust side: native/crates/ngc-air/src/tomcat.rs (+ airframe.rs), test native/crates/ngc-air/tests/tomcat_golden.rs.
//
//   node tools/golden/air/tomcatfm.mjs
//
// One frame step from each recorded JS state, as for the Hornet (see jetfm.mjs). The compressor-stall dice: the sim's
// generator is replaced, right after createTomcatSim, by the same mulberry32 with the same seed whose state can be read
// (_support/airframe.mjs trackedRng); the Rust side restores it with Mulberry32::new(state). Flights: tools/tomcatbench.mjs's
// (flown by the AI's flight director, units/air/fd.js, as the bench flies them) and the corners: every sweep mode
// (auto, manual, emergency, oversweep on deck, a frozen command), half-rate sweep on one hydraulic system, the glove
// vanes past M 1.4, deep-AoA compressor stalls with several seeds, a stall held into a flame-out and one cleared,
// stallRisk, the AI fuel factor (FUEL_X), every loadout, a trim, cat shot, trap, tow, belly landing.
import { writeGolden, report } from '../lib.mjs';
import { sea, land, carrierWorld, recorder, trackedRng, game } from './_support/airframe.mjs';

const T = await game('units/air/tomcatfm.js');
const AF = await game('units/air/airframe.js');
const { createFD } = await game('units/air/fd.js');
const THREE = await import('three');
const { createTomcatSim, TOMCAT, cadcSweep, loadout } = T;
const { LB } = AF;
const G = 9.0, DT = 1 / 60;
const cases = [];
const rec0 = recorder(cases, G);
const ctl = (o = {}) => ({ pitch: 0, roll: 0, yaw: 0, brakeL: 0, brakeR: 0, ...o, throttle: o.throttle ?? [o.thr ?? 0.6, o.thr ?? 0.6] });
const clamp = (v, a, b) => Math.min(b, Math.max(a, v));
/** createTomcatSim with a readable generator (same algorithm, same seed). */
function sim(name, r = {}, o = {}) { const A = createTomcatSim(G, o); A.rng = trackedRng(o.seed ?? 1980); return rec0(A, name, r); }
function air(name, eas, alt = 300, o = {}, r = {}) {
  const A = sim(name, r, { seed: o.seed, fuelX: o.fuelX }); A.reset(0, 0, 0, 0, { running: true, airborne: true, alt, speed: 0 });
  const rho = 4.9 * Math.exp(-A.pos.y / 6000), tas = eas * Math.sqrt(1.225 / rho);
  A.vel.set(0, 0, -tas); for (const e of A.eng) e.n = 0.9; A.fuel = o.fuel ?? 4500;
  A.stores = loadout(o.load || 'cap'); A.sweep = cadcSweep(tas / 170); A.trim = o.trim ?? 0;
  return A;
}
function fly(A, secs, c, env = sea, each) { for (let t = 0; t < secs; t += DT) { const ev = A.step(DT, typeof c === 'function' ? c(A, t) : c, env); env.tick && env.tick(DT); if (each) each(A, t, ev); if (A.dead) return A.dead; } return null; }
function pilot() {
  let fd = null; const get = A => fd && fd.A === A ? fd : (fd = createFD(A, { gmax: 9 }));
  return { g: (A, n) => get(A).pitchFor(n, DT), bank: (A, phi) => get(A).rollFor(phi), speed: (A, eas) => get(A).throttleFor(eas, DT) };
}
const levelG = (A) => { const att = A.attitude(); return Math.cos(att.pitch) / Math.max(0.2, Math.cos(att.roll)) - A.vel.y * 0.08; };
const NOM = { eng: [1, 1], hyd: 1, fcsOk: true, gearOk: true, hookOk: true };

// ------------------------------------------------------------------------------------------------ tomcatbench's flights
fly(air('roll-right', 155, 300, {}, { every: 4 }), 0.8, ctl({ roll: 1 }));
fly(air('pitch-up', 155, 300, {}, { every: 5 }), 1.0, ctl({ pitch: 0.4 }));
fly(air('pitch-down', 155, 300, {}, { every: 5 }), 1.0, ctl({ pitch: -0.4 }));
fly(air('pedal-right', 155, 300, {}, { every: 8 }), 2.0, ctl({ yaw: 1 }));
{ const A = air('trim-and-let-go', 155, 300, {}, { every: 60 }), pl = pilot(); fly(A, 15, (A) => ctl({ pitch: pl.g(A, levelG(A)), roll: pl.bank(A, 0), thr: pl.speed(A, 155) })); A.trim = A.surf.stab; const th = pl.speed(A, 155); fly(A, 15, ctl({ thr: th })); }
{ const A = air('disturbed', 155, 300, { trim: -0.02 }, { every: 10 }); A.w.set(0.5, 0.3, 0.2); fly(A, 4, ctl({ thr: 0.7 })); }
{ const A = air('sweep-manual-68', 240, 300, {}, { every: 15 }); A.sweep = 20; A.sweepMode = 'manual'; A.sweepCmd = 68; fly(A, 5, ctl({ thr: 0.8, pitch: 0.02 })); }
{ const F = air('flaps-lock-wings', 105, 300, {}, { every: 15 }); F.flapSel = 2; F.sweepMode = 'manual'; F.sweepCmd = 50; fly(F, 6, ctl({ thr: 0.6 })); }
{ const H = air('manual-fwd-of-program', 240, 300, {}, { every: 15 }); H.sweepMode = 'manual'; H.sweepCmd = 20; fly(H, 4, ctl({ thr: 0.8 })); }
{ const A = air('min-speed', 76, 600, { fuel: 3500 }, { every: 60 }), pl = pilot(); fly(A, 30, (A) => ctl({ pitch: pl.g(A, Math.cos(A.attitude().pitch) + clamp((600 - A.pos.y) * 0.02 - A.vel.y * 0.12, -0.6, 0.8)), roll: pl.bank(A, 0), thr: 0 })); }
fly(air('roll-350', 180, 300, {}, { every: 6 }), 2, ctl({ roll: 1, thr: 0.8 }));
fly(air('roll-500-swept', 260, 300, {}, { every: 6 }), 2, ctl({ roll: 1, thr: 1 }));
fly(air('pull-400', 205, 300, {}, { every: 6 }), 2.5, ctl({ pitch: 1, thr: 1 }));
{ const A = air('hold-6.5g', 205, 300, {}, { every: 8 }), pl = pilot(); fly(A, 4, (A) => ctl({ pitch: pl.g(A, 6.5), thr: 1 })); }
for (const [thr, label] of [[0.79, 'MIL'], [1, 'AB']]) { const A = air(`top-speed-${label}`, 250, 200, { load: 'clean' }, { every: 300 }), pl = pilot(); fly(A, 150, (A) => ctl({ thr, pitch: pl.g(A, 1 + clamp((200 - A.pos.y) * 0.02 - A.vel.y * 0.05, -0.5, 0.5)), roll: pl.bank(A, 0) })); }
{ const S = air('sustained-turn', 180, 450, {}, { every: 240 }), ps = pilot(); let gs = 4.5, gI = 4.5;
  fly(S, 80, (S) => { gI = clamp(gI + (S.eas - 180) * 0.006 * DT, 1.5, 8); gs = clamp(gI + (S.eas - 180) * 0.05, 1.5, 8); const ph = Math.acos(Math.min(1, Math.cos(S.attitude().pitch) / gs)) + clamp(S.vel.y * 0.04 + (S.pos.y - 450) * 0.003, -0.2, 0.2); return ctl({ thr: 1, roll: ps.bank(S, ph), pitch: ps.g(S, gs) }); }); }
{ const A = air('spool-ab', 150, 300, {}, { every: 20 }); for (const e of A.eng) e.n = 0.68; fly(A, 12, ctl({ thr: 1 })); }
{ const A = air('fuel-flow', 150, 300, {}, { every: 60 }); A.fuel = 4000; fly(A, 10, ctl({ thr: 0.79 })); fly(A, 6, ctl({ thr: 1 })); }
{ const N = air('normal-flight-60s', 170, 300, { seed: 7 }, { every: 120 }), pn = pilot(); fly(N, 60, (A, t) => ctl({ thr: 0.7 + 0.25 * Math.sin(t * 0.3), roll: pn.bank(A, Math.sin(t * 0.2) * 1.0), pitch: pn.g(A, 1 / Math.max(0.3, Math.cos(A.attitude().roll))) })); }
for (let seed = 1; seed <= 4; seed++) { const H = air(`deep-aoa-stalls-${seed}`, 140, 900, { seed }, { every: 90, cap: 40, evCap: 14 }); fly(H, 30, (A, t) => ctl({ thr: 1, pitch: 1, yaw: t > 3 ? 0.6 : 0 })); }
{ const C = air('stall-clears', 150, 600, { seed: 3 }, { every: 12 }); C.eng[0].stalled = true; C.eng[0].stallT = 0; C.eng[0].clearT = 0; fly(C, 6, ctl({ thr: 0, pitch: -0.1 })); }
{ const A = air('stall-flameout', 120, 900, { seed: 3 }, { every: 30 }); A.eng[0].stalled = true; A.eng[0].stallT = 0; A.eng[0].clearT = 0; fly(A, 10, ctl({ thr: 1, pitch: 0.6 })); }
{ const W = carrierWorld({ x: 0, z: 0, yaw: 0, speed: 6 }); const C = sim('cat', { every: 20, cap: 50 }); C.reset(0, 8, 0, 0, { running: true }); C.catX = -7; C.attachCat(W); let end = null;
  fly(C, 16, (C, t) => ctl({ thr: t < 0.5 ? 0.3 : 1, pitch: end ? clamp((0.2 - C.attitude().pitch) * 2, -0.5, 0.5) : 0 }), W, (C, t, ev) => { for (const e of ev) if (e.e === 'catend') end = e; }); }
{ const C = sim('cat-hands-off-flyaway', { every: 15, cap: 50 }); const W = carrierWorld({ x: 0, z: 0, yaw: 0.3, speed: 8, w: 0.01 }); C.reset(0, 8, 0, 0, { running: true }); C.attachCat(W); fly(C, 14, (C, t) => ctl({ thr: t < 0.5 ? 0.3 : 1, pitch: t > 9 ? 0.4 : 0 }), W); }
{
  const W2 = carrierWorld({ x: 0, z: 0, yaw: 0, speed: 6 });
  const L = sim('trap', { every: 40, cap: 60 }); L.reset(0, 0, 0, 0, { running: true, airborne: true, alt: 0 }); L.landX = -5;
  L.gear = L.gearCmd = 1; L.flapSel = 2; L.surf.flap = 1; L.hook = L.hookCmd = 1; L.fuel = 2500; L.stores = loadout('cap').slice(0, 2); L.sweep = 20;
  const aimZ = 41 - TOMCAT.HOOK_TIP[2], gs = 3.5 * Math.PI / 180, dist = 450, aoa = 10.5 * Math.PI / 180;
  L.pos.set(-5, 8 + 2.4 + Math.tan(gs) * dist, aimZ + dist); L.vel.set(0, -Math.tan(gs) * 28, -34); for (const e of L.eng) e.n = 0.85;
  let trap = null, thrI = 0.55; const pl = pilot();
  fly(L, 40, (L) => {
    if (trap) return ctl({ thr: L.wire && L.wire.held === 0 ? 0.8 : 0, brakeL: L.wire ? 0 : 1, brakeR: L.wire ? 0 : 1 });
    if (L.onGround) return ctl({ thr: 0.8 });
    const [lx, lz] = W2.loc(L.pos.x, L.pos.z), R = lz - aimZ, yDes = 8 + 2.4 + Math.tan(gs) * Math.max(0, R);
    const vyDes = -Math.tan(gs) * 28 + 0.25 * (yDes - L.pos.y), aerr = L.alpha - aoa;
    thrI = clamp(thrI + aerr * 0.8 * DT, 0, 0.79);
    return ctl({ thr: clamp(thrI + aerr * 3, 0, 1), pitch: pl.g(L, Math.cos(L.attitude().pitch) + 0.12 * (vyDes - L.vel.y)), roll: clamp((-(lx + 5) * 0.01 - L.vel.x * 0.04 - L.attitude().roll) * 1.5 - L.w.x * 0.2, -1, 1) });
  }, W2, (L, t, ev) => { for (const e of ev) if (e.e === 'trap') trap = e; });
}
// ------------------------------------------------------------------------------------------------ corners
{
  { const O = sim('oversweep-on-deck', { every: 30 }); O.reset(0, 0, 0, 0, { running: true }); O.sweepMode = 'over'; O.sweepCmd = 75; fly(O, 6, ctl({ thr: 0, brakeL: 1, brakeR: 1 }), land); O.sweepMode = 'auto'; fly(O, 6, ctl({ thr: 0, brakeL: 1, brakeR: 1 }), land); }
  { const E = air('emergency-sweep', 250, 300, {}, { every: 20 }); E.sweepMode = 'emer'; E.sweepCmd = 25; fly(E, 4, ctl({ thr: 0.8 })); E.sweepCmd = 99; fly(E, 4, ctl({ thr: 0.8 })); }
  { const R = sim('sweep-one-hydraulic', { every: 20 }); R.reset(0, 0, 0, 0, { running: true }); R.sweepMode = 'emer'; R.sweepCmd = 68; fly(R, 8, ctl({ thr: 0, brakeL: 1, brakeR: 1 }), { ...land, mods: { ...NOM, hyd: 0.2 } }); }
  { const V = air('glove-vanes-mach', 250, 9000, { load: 'clean' }, { every: 30 }); fly(V, 10, (A, t) => ctl({ thr: 1, pitch: 0.05 * Math.sin(t) })); }
  { const A = air('stall-risk', 130, 900, { seed: 11 }, { every: 30, evCap: 14 }); A.stallRisk = 4; fly(A, 12, (A, t) => ctl({ thr: t < 6 ? 1 : 0.2, pitch: 0.9, yaw: 0.4 })); }
  { const A = air('throttle-slam-slow', 95, 600, { seed: 5 }, { every: 10, evCap: 14 }); fly(A, 8, (A, t) => ctl({ thr: Math.floor(t * 2) % 2 ? 1 : 0, pitch: 0.3 })); }
  { const A = air('fuel-factor', 160, 400, { fuelX: 3 }, { every: 30 }); fly(A, 6, ctl({ thr: 1 })); }
  for (const load of ['phoenix', 'sparrow', 'clean']) { const A = air(`loadout-${load}`, 170, 400, { load }, { every: 30 }); fly(A, 3, (A, t) => ctl({ thr: 0.85, pitch: 0.3 * Math.sin(t * 2), roll: 0.3 })); }
  { const A = air('sas-trim-offset', 160, 500, { trim: 0.05 }, { every: 20 }); fly(A, 4, ctl({ thr: 0.7 })); }
  { const A = air('sas-failed-direct', 160, 500, {}, { every: 20 }); fly(A, 4, (A, t) => ctl({ thr: 0.7, pitch: 0.2 * Math.sin(t * 3), roll: 0.5 }), { ...sea, mods: { ...NOM, fcsOk: false } }); }
  { const A = air('engine-out-asym', 120, 900, { seed: 9 }, { every: 15 }); A.eng[1].run = false; A.eng[1].n = 0.3; fly(A, 6, (A, t) => ctl({ thr: 1, pitch: 0.7 })); }
  { const A = air('inverted-departure', 100, 1200, { seed: 2 }, { every: 20 }); A.q.setFromEuler(new THREE.Euler(0.4, 0, 2.6, 'YXZ')); A.w.set(1.0, 0.6, 0.8); fly(A, 6, ctl({ pitch: 1, roll: -1, yaw: 1, thr: 1 })); }
  { const W = carrierWorld({ x: 10, z: -5, yaw: 0.5, speed: 5, w: 0.005, att: { pitch: -0.01, roll: 0.02 } }); const Tw = sim('towed', { every: 10 }); Tw.reset(0, 8, 0, 0, { running: true }); Tw.tow = { lx: 2, lz: 15, hdg: -0.4, v: 1.5 }; fly(Tw, 3, ctl({ thr: 0.2 }), W); }
  { const B = sim('belly-landing', { every: 3 }); B.reset(0, 0, 0, 0.2, { running: true, airborne: true, alt: 1.5, speed: 60 }); B.vel.y = -1.5; fly(B, 2, ctl({ thr: 0.3, pitch: 0.1 }), land); }
  { const B = sim('hard-landing', { every: 3 }); B.reset(0, 0, 0, 0.2, { running: true, airborne: true, alt: 1.0, speed: 60 }); B.gear = B.gearCmd = 1; B.vel.y = -5.5; fly(B, 2, ctl({ thr: 0.3, pitch: 0.1 }), land); }
  { const A = sim('reset-airborne-no-mach', { every: 10 }); A.reset(0, 0, 0, 0, { running: true, airborne: true, alt: 400, speed: 120 }); fly(A, 2, ctl({ thr: 0.9 })); }
}

// ------------------------------------------------------------------------------------------------ pure functions
{
  const ms = [0, 0.2, 0.4, 0.41, 0.55, 0.7, 0.75, 0.8, 0.85, 0.9, 0.95, 0.999, 1, 1.3];
  const sws = [-5, 0, 20, 27.5, 35, 41, 50, 57, 57.5, 62, 68, 75, 90];
  const A0 = createTomcatSim(G);
  const Ks = sws.flatMap(sw => [0, 0.4].map(vane => { const Ax = { sweep: sw, vane }; const K = A0.P.aeroAt(Ax); return { sw, vane, K: { ...K, LIM: undefined, RATE: undefined } }; }));
  cases.unshift({ name: 'pure', input: { mach: ms, sweeps: sws },
    output: { cadc: ms.map(cadcSweep), tipL: sws.map(s => T.wingTip(s, -1)), tipR: sws.map(s => T.wingTip(s, 1)), aeroAt: Ks,
      loadouts: Object.fromEntries(['cap', 'phoenix', 'sparrow', 'clean', 'nonsense'].map(n => [n, loadout(n)])) } });
}
let n = 0; for (const c of cases) n += c.steps ? c.steps.length : 0;
console.error(`tomcatfm: ${cases.length} cases, ${n} recorded steps`);
report(writeGolden('air/tomcatfm.json', { module: 'tomcatfm+airframe', seed: 1980, cases }));
