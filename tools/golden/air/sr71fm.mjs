#!/usr/bin/env node
// Golden traces for the SR-71A: game/js/units/air/sr71fm.js (createSR71Sim and its autopilot, aero, j58, spikeSched,
// isaFromSigma, sigmaOfFt, worldHOfFt). Rust side: native/crates/ngc-air/src/sr71.rs, test
// native/crates/ngc-air/tests/sr71_golden.rs.
//
//   node tools/golden/air/sr71fm.mjs
//
// One frame step from each recorded state. A.rand (Math.random unless the host sets it) is a mulberry32 with a readable
// state (_support/airframe.mjs trackedRng); the Rust side restores it with Mulberry32::new(state). Flights:
// tools/sr71bench.mjs's (take-off, level at 20,000 / 30,000 ft on the altitude hold, the climb to Mach 3 on the Mach / KEAS
// holds, Mach 3.2 cruise, full AB past the CIT limit, a forced unstart and the restart, the landing with the chute, roll
// and pitch) and the corners: sr71damage.js effects (A.dm), manual spikes off schedule, the restart switch off, a cart
// start, fuel out, the chute torn off, gear overspeed, overstress, overspeed, the heading hold, SAS off and the limiter
// off, hard landing, gear collapse, belly scrape, ditching, refuelling, the canopy open, trim.
import { useThree, game, writeGolden, report } from '../lib.mjs';
import { trackedRng } from './_support/airframe.mjs';

useThree();
const S = await game('units/air/sr71fm.js');
const THREE = await import('three');
const { createSR71Sim, SR71, aero, j58, spikeSched, isaFromSigma, sigmaOfFt, worldHOfFt, KT, FT, LB, K_EQ } = S;
const G = 9.80665, DT = 1 / 50;
const sky = { groundY: () => -1e5, water: () => false, desc: { g: -1e5, water: false } };
const land = { groundY: () => 0, water: () => false, desc: { g: 0, water: false } };
const wet = { groundY: () => 0, water: () => true, desc: { g: 0, water: true } };
const ctl = (o = {}) => ({ pitch: 0, roll: 0, yaw: 0, throttle: [0.5, 0.5], brakeL: 0, brakeR: 0, ...o });

// ------------------------------------------------------------------------------------------------ snapshots, recorder
const ENG = ['n', 'ab', 'run', 'start', 'thrust', 'ff', 'egt', 'nozzle', 'spike', 'bypass', 'unstart', 'restart', 'cit', 'overT', 'damaged', 'thr'];
const NUMS = ['fuel', 'trim', 'gear', 'gearCmd', 'canopy', 'canopyCmd', 'steer', 'alpha', 'beta', 'tas', 'eas', 'kias', 'keas', 'mach', 'qbar', 'nz', 'ny', 'rho', 'sigma',
  'altFt', 'isaT', 'cit', 'skinT', 'burst', 'leak', 'refuel', 'tSim', 'wheelRot', 'nzMax', 'nzMin', 'overspeedT', 'damage'];
const OPT = ['gearT', 'hardT', 'chuteInfl'];
const OPTB = ['overG', 'osEv', 'tyreEv'];
function snap(A) {
  const v3 = v => [v.x, v.y, v.z];
  const s = { pos: v3(A.pos), vel: v3(A.vel), q: [A.q.x, A.q.y, A.q.z, A.q.w], w: v3(A.w), surf: { ...A.surf }, wow: [...A.wow], slip: [...A.slip], strut: [...A.strut],
    chute: A.chute, onGround: A.onGround, dead: A.dead || '', spikeMode: A.spikeMode, spikeManual: [...A.spikeManual], restartArm: A.restartArm, sas: { ...A.sas }, limiter: A.limiter,
    rng: A.rand.state(), ap: { ...A.ap } };
  for (const k of NUMS) { if (typeof A[k] !== 'number') throw new Error(`A.${k} is ${A[k]}`); s[k] = A[k]; }
  for (const k of OPT) if (A[k] !== undefined) s[k] = +A[k];
  for (const k of OPTB) if (A[k] !== undefined) s[k] = !!A[k];
  if (A.forceUnstart !== undefined && A.forceUnstart !== null) s.forceUnstart = A.forceUnstart;
  if (A.dm) s.dm = JSON.parse(JSON.stringify(A.dm));
  s.eng = A.eng.map(e => { const o = {}; for (const k of ENG) o[k] = e[k]; for (const k of ['abFill', 'calm']) if (e[k] !== undefined) o[k] = e[k]; if (e.lit !== undefined) o.lit = !!e.lit; return o; });
  return s;
}
const cases = [];
function rec(A, name, { every = 30, first = 2, cap = 30, evCap = 10 } = {}) {
  const c = { name, input: { G }, steps: [] }; cases.push(c);
  const step = A.step.bind(A); let f = 0, nev = 0;
  A.__phase = (e, more = 0) => { every = e; f = 0; cap += more; };
  A.step = (dt, k, env) => {
    const before = snap(A), kk = JSON.parse(JSON.stringify(k));
    const evs = step(dt, k, env); const hasEv = evs.length > 0 && nev < evCap;
    if ((f < first || f % every === 0 || hasEv) && c.steps.length < cap) { if (hasEv) nev++; c.steps.push({ dt, ctl: kk, env: { ...env.desc }, before, after: snap(A), events: evs.map(e => ({ ...e })) }); }
    f++; return evs;
  };
  return A;
}
let seed = 71;
const mk = (name, r) => { const A = createSR71Sim(G); A.rand = trackedRng(seed++); return rec(A, name, r); };
const tasFor = (keas, h) => { const rho = 4.9 * Math.exp(-h / 6000); return keas / KT * Math.sqrt(1.225 / rho); };
const air = (name, r, ft, keas, fuelLb, o = {}) => {
  const A = mk(name, r); const h = worldHOfFt(ft), sigR = Math.exp(-h / 6000);
  const T = 288.15 - 0.0065 * Math.min(ft / FT, 11000) + (ft / FT > 20000 ? 0.001 * (ft / FT - 20000) : 0), aS = Math.sqrt(1.4 * 287.05 * T);
  const V = o.mach ? o.mach * aS / K_EQ : tasFor(keas, h), M = V * K_EQ / aS, q = 0.5 * 4.9 * sigR * V * V, W = (60000 + fuelLb) / LB * 9.80665;
  let al = 0.02; for (let i = 0; i < 40; i++) { const c = aero(al, 0, M, { gear: 0, rud: 0, extra: 0, flapE: 0 }); al += (W / (q * SR71.S) - c.CL) * 0.2; al = Math.max(-0.1, Math.min(0.4, al)); }
  A.reset(new THREE.Vector3(0, h, 0), 0, V, { fuel: fuelLb / LB, gear: 0, thr: o.thr ?? 0.8, pitch: al });
  A.vel.set(0, 0, -V); A.ap.att = al; return A; };
const fly = (A, secs, c, env = sky, each) => { for (let t = 0; t < secs; t += DT) { const ev = A.step(DT, typeof c === 'function' ? c(A, t) : c, env); if (each && each(A, t, ev)) return null; if (A.dead) return A.dead; } return null; };
const clamp = THREE.MathUtils.clamp;

// ------------------------------------------------------------------------------------------------ the bench's flights
{ const A = mk('take-off', { every: 100, cap: 40 }); A.resetGround(0, 0, 0, 0); A.fuel = (125000 - 60000) / LB; let lift = null;
  fly(A, 40, (A, t) => { const rot = A.kias > 188, att = A.attitude().pitch; return ctl({ throttle: [1, 1], pitch: rot ? clamp((0.165 - att) * 8 - A.w.y * 2, -1, 1) : 0 }); }, land,
    (A, t, evs) => { if (!lift && evs.some(e => e.e === 'airborne')) lift = t; return lift && t > lift + 6; }); }
for (const [ft, keas, fuel] of [[20000, 400, 70000], [30000, 324, 70000]]) {
  const A = air(`level-${ft}`, { every: 500 }, ft, keas, fuel); A.ap.on = true; A.ap.pitch = 'alt'; A.ap.alt = A.pos.y; A.ap.roll = 'att'; A.ap.bank = 0; let thr = 0.6;
  fly(A, 120, A => { thr = clamp(thr + (keas - A.keas) * 0.0004, 0, 1); return ctl({ throttle: [thr, thr] }); }); }
{ const A = air('climb-mach3', { every: 2500, cap: 60 }, 25000, 300, 80000); A.ap.on = true; A.ap.roll = 'att'; A.ap.bank = 0; let phase = 'mach09';
  fly(A, 3600, A => {
    if (phase === 'mach09') { A.ap.pitch = 'mach'; A.ap.mach = 0.9; if (A.altFt > 33000) phase = 'dive'; }
    else if (phase === 'dive') { A.ap.pitch = 'keas'; A.ap.keas = 470; if (A.mach > 1.25) phase = 'climb'; }
    else { A.ap.pitch = 'keas'; A.ap.keas = A.mach < 2.6 ? 450 : 450 - (A.mach - 2.6) * 100; }
    return ctl({ throttle: [1, 1] }); }, sky, A => A.mach >= 3.0 && A.altFt > 66000); }
{ const A = air('cruise-m32', { every: 1000 }, 80000, 0, 45000, { mach: 3.2, thr: 0.85 }); A.ap.on = true; A.ap.pitch = 'alt'; A.ap.alt = A.pos.y; A.ap.roll = 'att'; let thr = 0.85;
  fly(A, 240, A => { thr = clamp(thr + (3.2 - A.mach) * 0.02, 0.661, 1); return ctl({ throttle: [thr, thr] }); }); }
{ const A = air('full-ab-cit', { every: 600, evCap: 10 }, 80000, 0, 40000, { mach: 3.2, thr: 1 }); A.ap.on = true; A.ap.pitch = 'alt'; A.ap.alt = A.pos.y; fly(A, 300, ctl({ throttle: [1, 1] })); }
{ const A = air('unstart-restart', { every: 50, cap: 40 }, 75000, 0, 45000, { mach: 3.0, thr: 0.9 }); A.ap.on = true; A.ap.pitch = 'alt'; A.ap.alt = A.pos.y; A.ap.roll = 'att';
  fly(A, 10, ctl({ throttle: [0.9, 0.9] })); for (const e of A.eng) e.spike = 1 * (3.0 - 1.6) / 1.6; A.forceUnstart = 0; A.__phase(25, 10); fly(A, 15, ctl({ throttle: [0.9, 0.9] })); }
{ const A = mk('landing-chute', { every: 300, cap: 50, evCap: 12 }), h = 120; A.reset(new THREE.Vector3(0, h, 0), 0, tasFor(175, h), { fuel: 12000 / LB, gear: 1, thr: 0.55 }); A.gear = A.gearCmd = 1;
  let td = false, thr = 0.55, chuteT = false;
  fly(A, 200, A => {
    const att = A.attitude().pitch; let pitch;
    if (!td) { const gamma = Math.atan2(A.vel.y, Math.hypot(A.vel.x, A.vel.z)), want = A.pos.y > 14 ? -0.026 : -0.012, kt = A.pos.y < 14 ? 155 : 175;
      thr = clamp(thr + (kt - A.kias) * 0.001, 0.2, 0.66); pitch = clamp((want - gamma) * 5 - A.w.y * 2 + 0.05, -1, 1); }
    else { thr = 0; pitch = clamp((0 - att) * 1.5, -0.3, 0.3); if (!chuteT && A.kias < 205) { A.deployChute(); chuteT = true; } }
    const brk = td && A.kias < 80 ? 1 : 0; return ctl({ throttle: [thr, thr], pitch, brakeL: brk, brakeR: brk }); }, land,
    (A, t, evs) => { if (evs.some(e => e.e === 'touchdown')) td = true; return td && Math.hypot(A.vel.x, A.vel.z) < 0.5; }); }
{ const A = air('roll-300', { every: 10 }, 25000, 300, 50000); fly(A, 1, ctl({ throttle: [0.6, 0.6] })); fly(A, 3, ctl({ throttle: [0.6, 0.6], roll: 1 }));
  const B = air('pitch-300', { every: 10 }, 25000, 300, 50000); fly(B, 1, ctl({ throttle: [0.6, 0.6] })); fly(B, 3, ctl({ throttle: [0.6, 0.6], pitch: 0.5 })); }
// ------------------------------------------------------------------------------------------------ corners
{ const A = air('damage-dm', { every: 20, cap: 40 }, 70000, 0, 40000, { mach: 2.8, thr: 0.9 });
  A.dm = { thrust: [0.6, 1], egt: [80, 0], unstartHz: [0.5, 0], spikeStuck: [true, false], noRestart: [false, true], rate: 0.55, gearRate: 0.45, gearTol: 0.7, chuteBad: true, brakes: 0, steer: false, drag: 0.003 };
  A.ap.on = true; A.ap.pitch = 'mach'; A.ap.mach = 2.8; A.ap.roll = 'hdg'; A.ap.hdg = 0.4; A.gearCmd = 1; fly(A, 12, ctl({ throttle: [0.9, 0.9] })); A.deployChute(); }
{ const A = air('spike-manual-random', { every: 25, cap: 40, evCap: 15 }, 75000, 0, 45000, { mach: 3.0, thr: 0.9 }); A.spikeMode = 'manual'; A.spikeManual = [0.2, 0.9]; A.restartArm = false;
  fly(A, 6, (A, t) => ctl({ throttle: [0.9, 0.9], pitch: 0.4 * Math.sin(t), yaw: 0.6 * Math.sin(2 * t) })); A.restartArm = true; A.spikeMode = 'auto'; fly(A, 8, ctl({ throttle: [0.9, 0.9] })); }
{ const A = mk('cart-start-taxi', { every: 200, cap: 50, evCap: 20 }); A.resetGround(0, 0, 0, 0.3, { running: false }); A.startEngine(0); A.startEngine(0); A.startEngine(1);
  fly(A, 50, ctl({ throttle: [0, 0], brakeL: 1, brakeR: 1 }), land); A.stopEngine(1); A.__phase(60, 15); fly(A, 20, (A, t) => ctl({ throttle: [0.5, 0], yaw: Math.sin(t), brakeL: t > 15 ? 1 : 0, brakeR: 0.3 }), land); }
{ const A = air('fuel-out-flameout', { every: 40, evCap: 10 }, 30000, 350, 2); A.leak = 0; fly(A, 6, ctl({ throttle: [1, 1] })); }
{ const A = air('overspeed-gear-chute', { every: 15, cap: 40, evCap: 12 }, 15000, 480, 40000, { thr: 1 }); A.gearCmd = 1; A.canopyCmd = 1; A.deployChute();
  fly(A, 3, ctl({ throttle: [1, 1], pitch: 0.9, trimRate: 1 })); A.chute = 'deployed'; A.limiter = false; A.sas = { pitch: false, roll: false, yaw: false }; fly(A, 3, ctl({ throttle: [1, 1], pitch: -0.5, roll: 0.5, yaw: 1, trimRate: -1 })); }
{ const A = air('refuel-hdg-hold', { every: 40 }, 25000, 300, 30000); A.refuel = 20; A.ap.on = true; A.ap.pitch = 'keas'; A.ap.keas = 310; A.ap.roll = 'hdg'; A.ap.hdg = -2.5;
  fly(A, 10, ctl({ throttle: [0.6, 0.6] })); A.__phase(10, 6); fly(A, 1, ctl({ throttle: [0.6, 0.6], roll: 0.3 })); A.ap.pitch = 'att'; A.ap.att = 0.1; fly(A, 4, ctl({ throttle: [0.6, 0.6] })); }
{ const A = mk('hard-landing', { every: 10, cap: 40 }); A.reset(new THREE.Vector3(0, 3.5, 0), 0, tasFor(160, 3.5), { fuel: 12000 / LB, gear: 1, thr: 0.4, pitch: 0.05 }); A.vel.y = -4; fly(A, 4, ctl({ throttle: [0.3, 0.3] }), land); }
{ const A = mk('gear-collapse', { every: 10, cap: 40 }); A.reset(new THREE.Vector3(0, 3.5, 0), 0, tasFor(160, 3.5), { fuel: 12000 / LB, gear: 1, thr: 0.4, pitch: 0.05 }); A.vel.y = -9; fly(A, 2, ctl(), land); }
{ const A = mk('belly-scrape', { every: 5, cap: 40, evCap: 20 }); A.reset(new THREE.Vector3(0, 1.0, 0), 0, 3, { fuel: 12000 / LB, gear: 0, thr: 0 }); fly(A, 2, ctl({ throttle: [0, 0] }), land); }
{ const A = mk('belly-crash', { every: 5, cap: 40 }); A.reset(new THREE.Vector3(0, 2.0, 0), 0, 60, { fuel: 12000 / LB, gear: 0, thr: 0.5, pitch: -0.1 }); A.vel.y = -3; fly(A, 2, ctl(), land); }
{ const A = mk('ditch', { every: 5, cap: 40 }); A.reset(new THREE.Vector3(0, 3.5, 0), 0, tasFor(160, 3.5), { fuel: 12000 / LB, gear: 1, thr: 0.4, pitch: 0.05 }); A.vel.y = -4; fly(A, 2, ctl(), wet); }
{ const A = mk('high-alpha-unstart', { every: 15, cap: 40, evCap: 15 }); const h = worldHOfFt(72000);
  A.reset(new THREE.Vector3(0, h, 0), 0, 2.9 * Math.sqrt(1.4 * 287.05 * 216.65) / K_EQ, { fuel: 30000 / LB, thr: 0.95, pitch: 0.25, trim: 0.3 }); A.vel.y = -40; fly(A, 6, ctl({ throttle: [0.95, 0.95], pitch: 1, yaw: 0.8 })); }

// ------------------------------------------------------------------------------------------------ pure
{ const pts = []; for (const a of [-0.5, -0.1, 0, 0.05, 0.2, 0.4, 0.6]) for (const b of [0, 0.1]) for (const M of [0.3, 0.97, 1.1, 1.6, 2.5, 3.3, 3.7]) for (const cfg of [{ gear: 0, rud: 0, extra: 0, flapE: 0 }, { gear: 1, rud: 0.2, extra: 0.01, flapE: -0.05 }]) pts.push({ a, b, M, cfg });
  const jets = []; for (const thr of [-0.1, 0, 0.3, 0.66, 0.6601, 0.8, 1]) for (const M of [0, 0.3, 0.8, 1.5, 3.2, 3.5, 3.8]) for (const sig of [1, 0.4, 0.03]) for (const kias of [0, 200, 300]) jets.push({ thr, M, sig, kias, T: j58(thr, M, sig, kias) });
  const sigs = [1, 0.5, 0.29707, 0.1, 0.01, 1e-5].map(s => { const r = isaFromSigma(s); return { s, d: r.d, T: r.T }; });
  const fts = [0, 20000, 36089, 60000, 80000, 100000].map(ft => ({ ft, sig: sigmaOfFt(ft), h: worldHOfFt(ft) }));
  const spikes = [0, 1.5, 1.6, 2.4, 3.2, 3.5].map(M => ({ M, s: spikeSched(M) }));
  cases.unshift({ name: 'pure', input: { pts }, output: { aero: pts.map(p => aero(p.a, p.b, p.M, p.cfg)), jets, sigs, fts, spikes } }); }
let n = 0; for (const c of cases) n += c.steps ? c.steps.length : 0;
console.error(`sr71fm: ${cases.length} cases, ${n} recorded steps`);
report(writeGolden('air/sr71fm.json', { module: 'sr71fm', seed: 71, cases }));
