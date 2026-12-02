#!/usr/bin/env node
// Golden traces for the parametric airframe (game/js/units/air/airframe.js) flying the F/A-18A HORNET (game/js/jetfm.js).
// Rust side: native/crates/ngc-air/src/airframe.rs + jet.rs, test native/crates/ngc-air/tests/jet_golden.rs.
//
//   node tools/golden/air/jetfm.mjs
//
// Each record is ONE frame step (A.step(dt, ctl, env), 4 substeps at 1/60 s) from a recorded JS state (complete,
// including the closure's SAS flyaway timer, see _support/airframe.mjs). The flights: the twelve scenarios of
// tools/jetfingerprint.mjs (its recorded trajectory is the Hornet's reference), the node bench's (tools/jetbench.mjs),
// and the corners: Mach and altitude, failed gear / hook, a towed jet on a heeling deck, a deck that pitches and rolls
// under the catapult, a fouled deck, hull scrapes, ditching, gear collapse, overstress and break-up, the wire letting go.
// Pure functions: aeroCoeffs, rhoAt, sasGearing, landFrame, landToShip over grids of their arguments.
import { writeGolden, report } from '../lib.mjs';
import { snap, sea, land, carrierWorld, recorder, game } from './_support/airframe.mjs';

const THREE = await import('three');
const J = await game('jetfm.js');
const AF = await game('units/air/airframe.js');
const { createJetSim, DECKOPS, HORNET } = J;
const G = 9.0, DT = 1 / 60;
const cases = [];
const rec = recorder(cases, G);
const ctl = (o = {}) => ({ pitch: 0, roll: 0, yaw: 0, brakeL: 0, brakeR: 0, ...o, throttle: o.throttle ?? [o.thr ?? 0.6, o.thr ?? 0.6] });
function air(name, eas, alt = 300, r = {}) {
  const A = rec(createJetSim(G), name, r); A.reset(0, 0, 0, 0, { running: true, airborne: true, alt, speed: 0 });
  const rho = 4.9 * Math.exp(-A.pos.y / 6000); A.vel.set(0, 0, -eas * Math.sqrt(1.225 / rho)); for (const e of A.eng) e.n = 0.9; A.fuel = 1800; return A;
}
function fly(A, secs, c, env = sea, each) { for (let t = 0; t < secs; t += DT) { const ev = A.step(DT, typeof c === 'function' ? c(A, t) : c, env); env.tick && env.tick(DT); if (each) each(A, t, ev); if (A.dead) return A.dead; } return null; }
const NOM = { eng: [1, 1], hyd: 1, fcsOk: true, gearOk: true, hookOk: true };

// ------------------------------------------------------------------------------------------------ jetfingerprint's scenarios
fly(air('fp-cas', 155, 300, { every: 45 }), 30, (A, t) => ctl({ roll: Math.sin(t * 0.7), pitch: Math.sin(t * 0.37) * 0.9, yaw: t > 20 ? Math.sin(t * 2) : 0, thr: 0.5 + 0.5 * Math.sin(t * 0.2) }));
fly(air('fp-limiter', 110, 600, { every: 30 }), 20, (A, t) => ctl({ pitch: 1, thr: t < 10 ? 0 : 1, roll: t > 12 ? 0.6 : 0 }));
{ const A = air('fp-ab', 250, 200, { every: 60 }); A.stores.bomb = [false, false, false, false]; fly(A, 40, ctl({ thr: 1, pitch: 0.02 })); }
{ const A = air('fp-config', 120, 400, { every: 25 }); A.gearCmd = 1; A.flapSel = 2; A.brakeCmd = 1; A.hookCmd = 1; fly(A, 15, (A, t) => ctl({ pitch: 0.3 * Math.sin(t), thr: 0.7 })); }
{ const A = air('fp-direct', 130, 800, { every: 20 }); A.cas = false; fly(A, 15, (A, t) => ctl({ pitch: t < 4 ? 1 : 0, roll: t > 2 && t < 6 ? 1 : 0, yaw: t > 3 ? -1 : 0, thr: 0.9 })); }
{ const A = air('fp-mods', 150, 500, { every: 15 }); const env = { ...sea, mods: { eng: [0.4, 1], hyd: 0.2, fcsOk: true, gearOk: true, hookOk: true, fire: [true, false] } }; fly(A, 10, ctl({ roll: 0.5, thr: 1 }), env); }
{ const A = air('fp-restart', 150, 500, { every: 30, cap: 60 }); A.eng[0].run = false; fly(A, 4, ctl({ thr: 0.6 })); A.eng[0].start = 0.01; fly(A, 20, ctl({ thr: 0.6 })); A.fuel = 5; fly(A, 10, ctl({ thr: 1 })); }
{ const A = rec(createJetSim(G), 'fp-ground', { every: 25, cap: 50 }); A.reset(0, 0, 0, 0.3, { running: true }); fly(A, 3, ctl({ thr: 0, brakeL: 1, brakeR: 1 }), land); fly(A, 10, (A) => ctl({ thr: A.vel.length() < 5 ? 0.2 : 0, yaw: 0.7 }), land); fly(A, 5, ctl({ thr: 0, brakeL: 1, brakeR: 0.3 }), land); }
{ const A = rec(createJetSim(G), 'fp-cold', { every: 40 }); A.reset(5, 0, 5, 0, { running: false }); A.eng[0].start = 0.01; A.eng[1].start = 0.01; fly(A, 25, ctl({ thr: 0 }), land); }
{ const W = carrierWorld({ x: 0, z: 0, yaw: 0.2, speed: 6, w: 0.01 }); const C = rec(createJetSim(G), 'fp-cat', { every: 15, cap: 50 }); C.reset(0, 8, 0, 0, { running: true }); C.attachCat(W); fly(C, 12, (C, t) => ctl({ thr: t < 0.5 ? 0.3 : 0.8 }), W); }
function trapRun(name, W, r) {
  const L = rec(createJetSim(G), name, r); L.reset(0, 0, 0, 0, { running: true, airborne: true, alt: 0 });
  L.gear = L.gearCmd = 1; L.flapSel = 2; L.surf.flap = 1; L.hook = L.hookCmd = 1; L.fuel = 1000; L.stores.bomb = [false, false, false, false];
  const aimZ = 41 - HORNET.HOOK_TIP[2], gs = 3.5 * Math.PI / 180, dist = 450;
  L.pos.set(DECKOPS.LAND_X, 8 + 2.3 + Math.tan(gs) * dist, aimZ + dist); L.vel.set(0, -Math.tan(gs) * 27.5, -33.5); for (const e of L.eng) e.n = 0.86;
  let trap = false, thrI = 0.62;
  const casStick = (A, n) => { const c = Math.cos(A.attitude().pitch); return Math.max(-1, Math.min(1, n >= c ? (n - c) / (3.5 - c) : (n - c) / (c + 1))); };
  fly(L, 40, (L) => {
    if (L.wire) trap = true;
    if (trap) return ctl({ thr: L.wire && L.wire.held === 0 ? 0.8 : 0, brakeL: L.wire ? 0 : 1, brakeR: L.wire ? 0 : 1 });
    if (L.onGround) return ctl({ thr: 0.8 });
    const [lx, lz] = W.loc(L.pos.x, L.pos.z), R = lz - aimZ, yDes = 8 + 2.3 + Math.tan(gs) * Math.max(0, R);
    const vyDes = -Math.tan(gs) * 27.5 + 0.25 * (yDes - L.pos.y), aerr = L.alpha - 0.1414;
    thrI = Math.max(0, Math.min(0.79, thrI + aerr * 0.8 * DT));
    return ctl({ thr: Math.max(0, Math.min(1, thrI + aerr * 3)), pitch: casStick(L, 1 + 0.12 * (vyDes - L.vel.y)), roll: Math.max(-1, Math.min(1, (-(lx - DECKOPS.LAND_X) * 0.01 - L.vel.x * 0.04 - L.attitude().roll) * 1.5)) });
  }, W);
  return L;
}
trapRun('fp-trap', carrierWorld({ x: 0, z: 0, yaw: 0, speed: 6 }), { every: 40, cap: 60 });
trapRun('trap-straight-deck', carrierWorld({ x: 0, z: 0, yaw: 0, speed: 6, landAng: 0 }), { every: 40, cap: 60, evCap: 20 });
fly(air('fp-crash', 100, 30, { every: 10 }), 10, ctl({ pitch: -0.6, thr: 0.3 }));

// ------------------------------------------------------------------------------------------------ jetbench's flights
{ // control signs and the envelope
  fly(air('roll-right', 155, 300, { every: 4 }), 0.8, ctl({ roll: 1 }));
  fly(air('pitch-up', 155, 300, { every: 5 }), 1.0, ctl({ pitch: 0.5 }));
  fly(air('pitch-down', 155, 300, { every: 5 }), 1.0, ctl({ pitch: -0.5 }));
  fly(air('pedal-right', 155, 300, { every: 8 }), 2.0, ctl({ yaw: 1 }));
  { const B = air('disturbed', 155, 300, { every: 10 }); B.w.set(0.5, 0.3, 0.2); fly(B, 4, ctl()); }
  fly(air('min-speed', 110, 600, { every: 60 }), 25, (A) => ctl({ pitch: Math.max(-1, Math.min(1, (600 - A.pos.y) * 0.02 - A.vel.y * 0.08)), thr: 0 }));
  fly(air('pull-400kt', 205, 300, { every: 5 }), 2.5, ctl({ pitch: 1, thr: 1 }));
  for (const [thr, label] of [[0.79, 'MIL'], [1, 'AB']]) { const T = air(`top-speed-${label}`, 250, 200, { every: 300 }); T.stores.bomb = [false, false, false, false]; T.stores.aam = [false, false]; fly(T, 120, (T) => ctl({ thr, pitch: Math.max(-1, Math.min(1, (200 - T.pos.y) * 0.02 - T.vel.y * 0.05)) })); }
  const S = air('sustained-turn', 180, 450, { every: 60 });
  fly(S, 30, (S, t) => { const n = 1 + Math.min(1, t / 3) * 5.5; const c = ctl({ thr: 1, roll: Math.max(-1, Math.min(1, (Math.acos(Math.min(1, 1 / n)) - S.attitude().roll) * 2)), pitch: 0 }); c.pitch = Math.max(-1, Math.min(1, (n - S.nz) * 0.3 + 0.5 * (n - 1) / 6.5 - S.vel.y * 0.03)); return c; });
}
// ------------------------------------------------------------------------------------------------ corners
{
  fly(air('high-altitude', 120, 6000, { every: 30 }), 8, (A, t) => ctl({ thr: 1, pitch: 0.4 * Math.sin(t), roll: 0.3 }));
  { const A = air('supersonic', 330, 300, { every: 20 }); A.stores.bomb = [false, false, false, false]; A.stores.aam = [false, false]; fly(A, 6, (A, t) => ctl({ thr: 1, pitch: 0.2 * Math.sin(t * 2), roll: t > 3 ? -1 : 0 })); }
  { const A = air('direct-overstress', 260, 800, { every: 3 }); A.cas = false; fly(A, 1.5, ctl({ pitch: 1, thr: 1 })); }
  { const A = air('fcs-failed', 150, 500, { every: 15 }); fly(A, 6, (A, t) => ctl({ pitch: 0.3 * Math.sin(t * 1.5), roll: 0.4, thr: 0.8 }), { ...sea, mods: { ...NOM, fcsOk: false } }); }
  { const A = air('gear-hook-failed', 120, 400, { every: 15 }); A.gear = 0.03; A.gearCmd = 1; A.hookCmd = 1; A.flapSel = 1; fly(A, 5, ctl({ thr: 0.7 }), { ...sea, mods: { ...NOM, gearOk: false, hookOk: false } }); }
  { const A = air('gear-cycle-fast', 200, 400, { every: 20 }); A.gearCmd = 1; A.flapSel = 2; A.brakeCmd = 1; A.canopyCmd = 1; fly(A, 8, ctl({ thr: 0.9, pitch: 0.1 })); }   // above the gear speed: the flaps stay in
  { const A = air('inverted-spin', 90, 900, { every: 20 }); A.cas = false; A.q.setFromEuler(new THREE.Euler(0.3, 0, 2.9, 'YXZ')); A.w.set(1.2, 0.4, 0.9); fly(A, 6, ctl({ pitch: 1, roll: -1, yaw: 1, thr: 0 })); }
}
{ // the ground: belly landing (gear up) on land and in the sea, a gear collapse, a scrape
  const belly = (name, vy, env, gear) => { const A = rec(createJetSim(G), name, { every: 2 }); A.reset(0, 0, 0, 0.4, { running: true, airborne: true, alt: 1.2, speed: 60 }); A.gear = A.gearCmd = gear; A.vel.y = vy; fly(A, 2, ctl({ thr: 0.3, pitch: 0.1 }), env); };
  belly('belly-land', -1.5, land, 0); belly('belly-sea', -1.5, sea, 0); belly('gear-collapse', -9, land, 1); belly('hard-landing', -5.5, land, 1); belly('firm-landing', -2.5, land, 1);
  { const A = rec(createJetSim(G), 'tail-scrape', { every: 2 }); A.reset(0, 0, 0, 0, { running: true, airborne: true, alt: 0.6, speed: 45 }); A.gear = A.gearCmd = 1; A.q.setFromEuler(new THREE.Euler(0.3, 0, 0, 'YXZ')); A.vel.y = -1; fly(A, 1.5, ctl({ thr: 0.5, pitch: 1 }), land); }
}
{ // the deck: towed on a heeling ship, a cat shot from a pitching / rolling deck, a fouled deck (catClear false), the wire letting go
  const W = carrierWorld({ x: 30, z: -20, yaw: -0.4, speed: 7, w: -0.008, att: { pitch: 0.01, roll: 0.025 } });
  const T = rec(createJetSim(G), 'towed', { every: 10 }); T.reset(0, 8, 0, 0, { running: true }); T.tow = { lx: -3, lz: 20, hdg: 0.3, v: 2 };
  fly(T, 3, ctl({ thr: 0.3 }), W); T.tow.v = 0; T.tow.hdg = undefined; fly(T, 1, ctl({ thr: 0.3 }), W); T.tow = null; fly(T, 2, ctl({ thr: 0.2, brakeL: 1, brakeR: 1 }), W);
  const C = rec(createJetSim(G), 'cat-heeling', { every: 12, cap: 50 }); C.reset(0, 8, 0, 0, { running: true }); C.attachCat(W); fly(C, 10, (C, t) => ctl({ thr: t < 0.5 ? 0.3 : 0.8 }), W);
  const F = rec(createJetSim(G), 'cat-fouled', { every: 20 }); const W2 = carrierWorld({ x: 0, z: 0, yaw: 0, speed: 0 }); F.reset(0, 8, 0, 0, { running: true }); F.attachCat(W2); F.catClear = false; fly(F, 4, ctl({ thr: 0.8 }), W2);
  F.catClear = true; fly(F, 4, ctl({ thr: 0.8 }), W2);
}

// ------------------------------------------------------------------------------------------------ pure functions
{
  const pts = [];
  for (const a of [-0.7, -0.35, -0.1, 0, 0.05, 0.14, 0.3, 0.47, 0.6, 0.9, 1.4]) for (const b of [-0.3, 0, 0.12]) for (const M of [0.2, 0.85, 1.0, 1.3])
    for (const cfg of [{ flap: 0, lef: 0, gear: 0, brake: 0, stab: 0, rud: 0, stores: 6 }, { flap: 1, lef: 0.85, gear: 1, brake: 1, stab: -0.2, rud: 0.3, stores: 0 }, { flap: 0.5, lef: 0.4, gear: 0.3, brake: 0, stab: 0.42, rud: -0.52, stores: 2 }])
      pts.push({ a, b, M, cfg });
  const out = pts.map(p => J.aeroCoeffs(p.a, p.b, p.M, p.cfg, {}));
  cases.unshift({ name: 'aeroCoeffs', input: { pts }, output: { CL: out.map(o => o.CL), CD: out.map(o => o.CD), CY: out.map(o => o.CY), sep: out.map(o => o.sep) } });
  const hs = [-100, 0, 1, 50, 300, 1000, 6000, 12000];
  const qbs = [0, 0.5, 1, 100, 5000, 8500, 9000, 30000, 80000];
  const FC = { q0: 8500, gexp: 0.75, gmin: 0.12 }, FC1 = { q0: 8500, gmin: 0.12 };
  const cs = [{ x: 0, z: 0, yaw: 0, deck: 8 }, { x: 120, z: -40, yaw: 0.7, deck: 8 }, { x: -3, z: 5, yaw: -2.5, deck: 8, landAng: 0 }, { x: 1, z: 2, yaw: 1, deck: 8, landAng: 0.1 }];
  const lfs = cs.map(c => { const o = AF.landFrame(c, {}); return [o.x, o.z, o.yaw]; });
  const uv = [[0, 0], [-2.5, 35], [10, -20], [-14, 60]];
  cases.unshift({ name: 'pure', input: { h: hs, qb: qbs, carriers: cs, uv }, output: { rho: hs.map(AF.rhoAt), gearing: qbs.map(q => AF.sasGearing(FC, q)), gearing1: qbs.map(q => AF.sasGearing(FC1, q)), landFrame: lfs, landToShip: uv.map(([u, v]) => AF.landToShip(u, v)) } });
}
let n = 0; for (const c of cases) n += c.steps ? c.steps.length : 0;
console.error(`jetfm: ${cases.length} cases, ${n} recorded steps`);
report(writeGolden('air/jetfm.json', { module: 'jetfm+airframe', seed: 0, cases }));
