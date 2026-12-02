#!/usr/bin/env node
// Golden traces for the C-130H Hercules: game/js/units/air/c130fm.js (createC130Sim and its autopilot, aeroCoeffs,
// clmaxOf, slipDcl, aStallOf, propForces). Rust side: native/crates/ngc-air/src/c130.rs, test
// native/crates/ngc-air/tests/c130_golden.rs.
//
//   node tools/golden/air/c130fm.mjs
//
// One frame step from each recorded state, and one autopilot call from each recorded state. Flights:
// tools/c130bench.mjs's (control signs, the autopilot's trims and kicks, the stall with full aft yoke, max speed and
// cruise at 20,000 ft, the FLC climb, the drop run with doors and ramp, a 90 degree turn, the governor slam, an engine
// cut with NTS and feathering, Vmca, an air start, ground idle in beta, brakes against power, static thrust, reverse,
// take-off, landing, taxi on the tiller, the cold start on GTC and cross-bleed) and the corners: c130damage.js effects
// (A.dm), a wind, engine fires (burning and 'out'), ditching, a crash, a prop strike, a hung start, trim wheel.
import { useThree, game, writeGolden, report } from '../lib.mjs';

useThree();
const C = await game('units/air/c130fm.js');
const THREE = await import('three');
const { createC130Sim, C130, aeroCoeffs, KT } = C;
const G = 9.80665, DT = 1 / 60, LB = 2.20462;
const lb = x => x / LB;
const sea = { groundY: () => -1000, water: () => false, desc: { kind: 'flat', g: -1000, water: false } };
const land = { groundY: () => 0, water: () => false, desc: { kind: 'flat', g: 0, water: false } };
const wet = { groundY: () => 0, water: () => true, desc: { kind: 'flat', g: 0, water: true } };
const ctl = (o = {}) => ({ pitch: 0, roll: 0, yaw: 0, throttle: [0.5, 0.5, 0.5, 0.5], brakeL: 0, brakeR: 0, ...o });
const worldAlt = ft => -6000 * Math.log(Math.pow(1 - 6.8756e-6 * ft, 4.2559));

// ------------------------------------------------------------------------------------------------ snapshots, recorder
const ENG_OPT = ['peakTit', 'shpGov', 'Ndot', 'shpCmd', 'wasRun'];
function snap(A) {
  const v3 = v => [v.x, v.y, v.z];
  const s = { pos: v3(A.pos), vel: v3(A.vel), q: [A.q.x, A.q.y, A.q.z, A.q.w], w: v3(A.w), fuel: A.fuel, payload: A.payload, surf: { ...A.surf }, trim: A.trim, flap: A.flap, flapSel: A.flapSel,
    gear: A.gear, gearCmd: A.gearCmd, ramp: A.ramp, rampCmd: A.rampCmd, door: [...A.door], doorCmd: [...A.doorCmd], autoFeatherArm: A.autoFeatherArm, steer: A.steer, wow: [...A.wow], slip: [...A.slip],
    onGround: A.onGround, dead: A.dead || '', alpha: A.alpha, beta: A.beta, tas: A.tas, eas: A.eas, kias: A.kias, mach: A.mach, qbar: A.qbar, nz: A.nz, ny: A.ny, sep: A.sep, buffet: A.buffet,
    rho: A.rho, sigma: A.sigma, Tc: A.Tc, tSim: A.tSim, ap: { ...A.apState }, battery: A.battery, gtc: { ...A.gtc }, bleedValve: A.bleedValve };
  for (const k of ['nzMax', 'nzMin', 'hardT']) if (A[k] !== undefined) s[k] = A[k];
  if (A.overT !== undefined) s.overT = !!A.overT;
  if (A.dm) s.dm = JSON.parse(JSON.stringify(A.dm));
  if (A.wind) s.wind = { ...A.wind };
  s.eng = A.eng.map(e => { const o = { cond: e.cond, run: e.run, N: e.N, beta: e.beta, shp: e.shp, tit: e.tit, ff: e.ff, torque: e.torque, thrust: e.thrust, Qa: e.Qa, vi: [...e.vi], start: e.start,
    fire: e.fire === 'out' ? 'out' : e.fire ? 'burning' : '', hp: e.hp, nts: e.nts, autoFeathered: e.autoFeathered, lever: e.lever, light: e.light, starter: e.starter };
    for (const k of ENG_OPT) if (e[k] !== undefined) o[k] = k === 'wasRun' ? !!e[k] : e[k]; return o; });
  return s;
}
const descOf = env => { const o = { ...env.desc }; if (env.wind) o.wind = { ...env.wind }; return o; };
const cases = [], apCalls = [];
let apn = 0;
function rec(A, name, { every = 30, first = 2, cap = 30, evCap = 10 } = {}) {
  const c = { name, input: { G }, steps: [] }; cases.push(c);
  const step = A.step.bind(A), ap = A.autopilot; let f = 0, nev = 0;
  A.__phase = (e, more = 0) => { every = e; f = 0; cap += more; };
  A.step = (dt, k, env) => {
    const before = snap(A), kk = JSON.parse(JSON.stringify(k)), d = descOf(env);
    const evs = step(dt, k, env); const hasEv = evs.length > 0 && nev < evCap;
    if ((f < first || f % every === 0 || hasEv) && c.steps.length < cap) { if (hasEv) nev++; c.steps.push({ dt, ctl: kk, env: d, before, after: snap(A), events: evs.map(e => ({ ...e })) }); }
    f++; return evs;
  };
  A.autopilot = (dt, cmd) => {
    if (apn++ % 97 !== 0 || apCalls.length >= 120) return ap(dt, cmd);
    const before = snap(A); const r = ap(dt, cmd);
    apCalls.push({ dt, cmd: { ...cmd }, before, result: JSON.parse(JSON.stringify(r)), ap: { ...A.apState } }); return r;
  };
  return A;
}
function air(name, kias, h, m, o = {}, r = {}) {
  const A = rec(createC130Sim(G), name, r);
  const rho = 4.9 * Math.exp(-h / 6000), tas = kias / KT * Math.sqrt(1.225 / rho);
  A.reset(new THREE.Vector3(0, h, 0), 0, tas, { flap: o.flap ?? 0, gear: o.gear ?? 0, lever: 60 }); A.pos.set(0, h, 0);
  A.fuel = 8000; A.payload = Math.max(0, m - C130.EMPTY - A.fuel); if (A.payload === 0) A.fuel = m - C130.EMPTY;
  const qS = 0.5 * 1.225 * (kias / KT) ** 2 * C130.S, CL = m * G / qS; let a = 0;
  for (let i = 0; i < 40; i++) { const c = aeroCoeffs(a, 0, { flap: A.flap, gear: A.gear, ramp: 0, doorL: 0, doorR: 0, dclp: 0 }); a += (CL - c.CL) / 5; }
  A.q.setFromAxisAngle(new THREE.Vector3(1, 0, 0), a); return A;
}
function fly(A, secs, c, env = sea, each) { for (let t = 0; t < secs; t += DT) { const ev = A.step(DT, typeof c === 'function' ? c(A, t) : c, env); if (each) each(A, t, ev); if (A.dead) return A.dead; } return null; }
const ap = (cmd, over) => (A, t) => { const c = A.autopilot(DT, typeof cmd === 'function' ? cmd(A, t) : cmd); return over ? over(c, A, t) : c; };
const tq = A => Math.max(...A.eng.map(e => e.torque));

// ------------------------------------------------------------------------------------------------ the bench's flights
{ const m = lb(120000);
  fly(air('roll', 130, 300, m, { flap: 0.5 }, { every: 10 }), 1.5, ctl({ roll: 1 }));
  fly(air('pitch-up', 130, 300, m, { flap: 0.5 }, { every: 10 }), 1.5, ctl({ pitch: 0.6 }));
  fly(air('pedal', 130, 300, m, { flap: 0.5 }, { every: 15 }), 3, ctl({ yaw: 1 })); }
{ const A = air('ap-trim-180-kicks', 180, 400, lb(130000), {}, { every: 200 }); fly(A, 40, ap({ track: 0, alt: 400, kias: 180 }));
  const tc = A.autopilot(DT, { track: 0, alt: 400, kias: 180 }); tc.roll = 0; tc.yaw = 0; tc.trimRate = 0; A.w.y += 0.08; A.__phase(20, 10); fly(A, 4, tc); A.w.x += 0.15; A.w.z += 0.05; fly(A, 8, tc); }
{ const A = air('stall-full-aft', 120, 800, lb(120000), { flap: 0.5 }, { every: 60, cap: 40 }); fly(A, 25, (A, t) => ctl({ pitch: t < 15 ? 1 : -0.3, throttle: [0, 0, 0, 0] })); fly(A, 20, ap({ track: 0, alt: A.pos.y, kias: 140 })); }
{ const A = air('stall-dynamic-50', 150, 600, lb(130000), { flap: 0.5 }, { every: 200 }); fly(A, 70, (A, t) => ctl({ pitch: Math.max(-1, Math.min(1, (600 - A.pos.y) * 0.03 - A.vel.y * 0.12 + Math.min(0.9, t / 70))), throttle: [0, 0, 0, 0] })); }
{ const h = worldAlt(20000); const A = air('max-speed-20000ft', 220, h, lb(120000), {}, { every: 900 }); fly(A, 260, ap({ track: 0, alt: h, kias: 400 }, c => { c.throttle = [1, 1, 1, 1]; return c; })); }
{ const C = air('climb-flc', 160, 150, lb(155000), {}, { every: 300 }); let lv = 0.8; fly(C, 60, ap(() => ({ track: 0, alt: 3000, kias: 160, vsMax: 30, flc: true }), (c, C) => { lv += (1010 - C.eng[0].tit) * 0.00003; lv = Math.max(0.3, Math.min(1, lv)); c.throttle = [lv, lv, lv, lv]; return c; })); }
{ const A = air('drop-run-doors-ramp', 130, 300, lb(120000), { flap: 0.5 }, { every: 300 }); fly(A, 60, ap({ track: 0, alt: 300, kias: 130 })); A.doorCmd = [1, 1]; A.rampCmd = 1; A.__phase(100, 8); fly(A, 30, ap({ track: 0, alt: 300, kias: 130 })); }
{ const Q = air('turn-90', 130, 300, lb(120000), { flap: 0.5 }, { every: 300 }); fly(Q, 120, ap((Q, t) => ({ track: t > 30 ? -Math.PI / 2 : 0, alt: 300, kias: 130 }))); }
{ const A = air('governor-slam', 160, 300, lb(120000), {}, { every: Infinity, first: 1 }); fly(A, 15, ap({ track: 0, alt: 300, kias: 160 }, c => { c.throttle = [0, 0, 0, 0]; return c; })); A.__phase(15, 22); fly(A, 6, ap({ track: 0, alt: 300, kias: 160 }, c => { c.throttle = [1, 1, 1, 1]; return c; })); }
{ const B = air('engine-cut-nts-feather', 140, 400, lb(120000), { flap: 0.5 }, { every: Infinity, first: 1 }); fly(B, 20, ap({ track: 0, alt: 400, kias: 140 })); B.setCond(0, 'stop'); B.__phase(20, 12);
  fly(B, 4, ap({ track: 0, alt: 400, kias: 140 })); B.setCond(0, 'feather'); B.__phase(40, 10); fly(B, 12, ap({ track: 0, alt: 400, kias: 140 })); fly(B, 20, ap({ track: 0, alt: 400, kias: 140 })); }
{ const C2 = air('vmca-96', 96, 400, lb(120000), { flap: 0.5 }, { every: 150 }); C2.setCond(0, 'feather'); C2.eng[0].beta = 92.5; C2.eng[0].N = 0; C2.eng[0].run = false;
  fly(C2, 25, ap({ track: 0, alt: 400, kias: 96, vsMax: 30, bankMax: 0.09 }, c => { c.throttle = [1, 1, 1, 1]; return c; })); }
{ const D = air('air-start', 160, 400, lb(120000), {}, { every: 60, cap: 40 }); D.setCond(0, 'feather'); D.eng[0].beta = 92.5; D.eng[0].N = 0; D.eng[0].run = false; fly(D, 5, ap({ track: 0, alt: 400, kias: 160 }));
  D.setCond(0, 'airstart'); fly(D, 30, ap({ track: 0, alt: 400, kias: 160 })); D.setCond(0, 'run'); fly(D, 10, ap({ track: 0, alt: 400, kias: 160 })); }
{ const E = rec(createC130Sim(G), 'ground-beta-brakes-reverse', { every: 60, cap: 40 }); E.resetGround(0, 0, 0, 0); E.fuel = 8000; E.payload = lb(120000) - C130.EMPTY - E.fuel;
  fly(E, 4, ctl({ lever: [18, 18, 18, 18], brakeL: 1, brakeR: 1 }), land); let lv = 0.5;
  fly(E, 8, (E) => { lv += (10000 - tq(E)) * 2e-6; lv = Math.max(0, Math.min(1, lv)); return ctl({ throttle: [lv, lv, lv, lv], brakeL: 1, brakeR: 1 }); }, land);
  fly(E, 8, (E) => { lv += (19600 - tq(E)) * 2e-6; lv = Math.max(0, Math.min(1, lv)); E.pos.z = 0; E.vel.z = 0; return ctl({ throttle: [lv, lv, lv, lv], brakeL: 1, brakeR: 1 }); }, land);
  fly(E, 3, ctl({ lever: [0, 0, 0, 0], brakeL: 1, brakeR: 1 }), land); }
{ const A = rec(createC130Sim(G), 'take-off', { every: 120, cap: 40 }); A.resetGround(0, 0, 0, 0); A.fuel = 12000; A.payload = lb(155000) - C130.EMPTY - A.fuel; A.flapSel = A.flap = 0.5; let lv = 0.5;
  fly(A, 60, (A) => { lv += (19600 - tq(A)) * 3e-6; lv = Math.max(0, Math.min(1, lv)); const rot = A.kias > 115; return ctl({ throttle: [lv, lv, lv, lv], pitch: rot ? Math.max(-0.5, Math.min(1, (0.13 - A.pitch) * 9 - A.w.y * 1.5)) : -0.05 }); }, land); }
{ const L = air('landing', 110, 30, lb(122000), { flap: 1, gear: 1 }, { every: 120, cap: 50 }); L.pos.y = 12; let td = null;
  fly(L, 70, (L) => { if (td) { const slow = Math.hypot(L.vel.x, L.vel.z) < 4; return ctl({ lever: Array(4).fill(slow ? 18 : 0), brakeL: 1, brakeR: 1, pitch: -0.2 }); }
    const c = L.autopilot(DT, { track: 0, alt: 2.62, kias: 105, vsMax: 1.0 }); c.throttle = c.throttle.map(v => Math.min(v, 0.5)); return c; }, land, (L, t, ev) => { for (const e of ev) if (e.e === 'touchdown' && !td) td = e; }); }
{ const T = rec(createC130Sim(G), 'taxi-tiller', { every: 90 }); T.resetGround(0, 0, 0, 0); T.fuel = 8000; fly(T, 2, ctl({ lever: [18, 18, 18, 18] }), land);
  fly(T, 20, (T) => ctl({ lever: Array(4).fill(Math.hypot(T.vel.x, T.vel.z) < 3 ? 30 : 18), tiller: 0.5 }), land); fly(T, 10, ctl({ lever: [18, 18, 18, 18], brakeL: 1, brakeR: 1 }), land); }
{ const A = rec(createC130Sim(G), 'cold-start', { every: 300, cap: 60, evCap: 30 }); A.resetGround(0, 0, 0, 0, { running: false }); A.fuel = 8000; A.payload = 2000;
  const c0 = ctl({ lever: [18, 18, 18, 18], brakeL: 1, brakeR: 1 }); A.startEngine(2); A.battery = true; A.startEngine(2); A.gtc.cmd = true; fly(A, 40, c0, land);
  A.setCond(2, 'run'); A.startEngine(2); fly(A, 70, c0, land); A.gtc.cmd = false; fly(A, 15, c0, land); for (const k of [3, 1, 0]) { A.setCond(k, 'run'); A.startEngine(k); fly(A, 45, c0, land); } }
// ------------------------------------------------------------------------------------------------ corners
{ const A = air('damage-dm', 150, 500, lb(120000), {}, { every: 30 }); A.dm = { prop: [1, 0.3, 0.1, 1], flapRate: 0.5, gearRate: 0, rampRate: 0.3, rate: 0.6, auth: 0.7, drag: 0.004, steer: false, brakes: 0.5 };
  A.flapSel = 0.5; A.gearCmd = 1; fly(A, 8, ap({ track: 0.3, alt: 500, kias: 150 }, c => { c.throttle = [1, 1, 1, 1]; return c; })); A.setCond(2, 'feather'); fly(A, 6, ap({ track: 0.3, alt: 500, kias: 150 })); }
{ const A = air('wind-trim', 140, 400, lb(110000), {}, { every: 40 }); fly(A, 8, (A, t) => ({ ...A.autopilot(DT, { track: 1, alt: 450, kias: 140 }), trimRate: Math.sin(t) }), { ...sea, wind: { x: 12, z: -5 } }); }
{ const A = air('fires', 150, 500, lb(120000), {}, { every: 20 }); A.eng[1].fire = true; fly(A, 3, ap({ track: 0, alt: 500, kias: 150 })); A.eng[1].fire = 'out'; fly(A, 3, ap({ track: 0, alt: 500, kias: 150 })); }
{ const A = air('ditch', 90, 8, lb(100000), { flap: 1 }, { every: 12, cap: 50 }); A.vel.y = -2; fly(A, 6, ctl({ pitch: -0.4, throttle: [0, 0, 0, 0] }), wet); }
{ const A = air('crash-dive', 200, 60, lb(120000), {}, { every: 12, cap: 50 }); fly(A, 6, ctl({ pitch: -1, throttle: [1, 1, 1, 1] }), land); }
{ const A = air('prop-strike-roll', 120, 9, lb(100000), { gear: 1, flap: 1 }, { every: 8, cap: 50 }); A.pos.y = 4.5; A.q.setFromEuler(new THREE.Euler(0.05, 0, -0.5, 'YXZ')); A.vel.y = -2; fly(A, 3, ctl({ roll: -1, throttle: [0.5, 0.5, 0.5, 0.5] }), land); }
{ const A = rec(createC130Sim(G), 'hung-start', { every: 120, evCap: 12, cap: 45 }); A.resetGround(0, 0, 0, 0, { running: false }); A.battery = true; A.gtc.cmd = true; A.gtc.N = 1; A.fuel = 3000;
  A.setCond(0, 'run'); A.startEngine(0); A.battery = false; fly(A, 65, ctl({ lever: [18, 18, 18, 18], brakeL: 1, brakeR: 1 }), land); A.autoFeatherArm = false; }
{ const A = air('autofeather', 140, 500, lb(120000), {}, { every: 20 }); fly(A, 2, ap({ track: 0, alt: 500, kias: 140 }, c => { c.throttle = [1, 1, 1, 1]; return c; })); A.eng[3].hp = 0.01; fly(A, 6, ap({ track: 0, alt: 500, kias: 140 }, c => { c.throttle = [1, 1, 1, 1]; return c; })); }

// ------------------------------------------------------------------------------------------------ pure
{ const pts = []; for (const a of [-0.6, -0.2, 0, 0.1, 0.2, 0.3, 0.45, 0.8]) for (const b of [0, 0.15]) for (const cfg of [{ flap: 0, gear: 0, ramp: 0, doorL: 0, doorR: 0, dclp: 0 }, { flap: 0.5, gear: 1, ramp: 1, doorL: 1, doorR: 0, dclp: 0.3, dmg: 0.01 }, { flap: 1, gear: 1, ramp: 0, doorL: 0, doorR: 1, dclp: -0.05 }]) pts.push({ a, b, cfg });
  const props = []; for (const beta of [-6.5, 7, 23, 35, 60, 92.5]) for (const Va of [0, 40, 120]) for (const om of [0, 50, 106.9]) for (const rho of [1.225, 0.6]) { const vi = [10, 10, 10]; const o = C.propForces(beta, Va, om, rho, vi, {}); props.push({ beta, Va, om, rho, T: o.T, Q: o.Q, vi }); }
  cases.unshift({ name: 'pure', input: { pts }, output: { aero: pts.map(p => aeroCoeffs(p.a, p.b, p.cfg, {})), clmax: [0, 0.3, 0.5, 0.7, 1].map(C.clmaxOf), slip: [[-0.5, 0], [0.4, 0.5], [1.2, 1]].map(([t, f]) => C.slipDcl(t, f)),
    astall: [[0, 0], [0.5, 0.2], [1, -0.05]].map(([f, d]) => C.aStallOf(f, d)), props, ap: apCalls } }); }
let n = 0; for (const c of cases) n += c.steps ? c.steps.length : 0;
console.error(`c130fm: ${cases.length} cases, ${n} recorded steps, ${apCalls.length} autopilot calls`);
report(writeGolden('air/c130fm.json', { module: 'c130fm', seed: 0, cases }));
