#!/usr/bin/env node
// Golden traces for the F-14A systems: game/js/units/air/tomcatsys.js (wing sweep controls, AFCS, start air, the start
// on the switches) and game/js/units/air/tomcatdamage.js. Rust side: native/crates/ngc-air/src/tomcatsys.rs,
// tomcatdamage.rs; test native/crates/ngc-air/tests/tomcatsys_golden.rs.
//
//   node tools/golden/air/tomcatsys.mjs
//
// The flights are tools/tomcatsysbench.mjs's, with every tomcatsys function wrapped: a sampled call is recorded with
// the complete state of everything it reads or writes (the control's state, the airframe, the flight director, the
// pilot's stick) before and after, its arguments and its result. The damage model: scripted sequences of its calls on
// the bench's generator (mulberry32(7)) and on a constant one, with the state after every call.
import { writeGolden, report } from '../lib.mjs';
import { snap, sea, land, trackedRng, game } from './_support/airframe.mjs';

const S = await game('units/air/tomcatsys.js');
const { createTomcatSim, cadcSweep, loadout, mulberry32 } = await game('units/air/tomcatfm.js');
const { createFD } = await game('units/air/fd.js');
const { createTomcatDamage, TPARTS } = await game('units/air/tomcatdamage.js');
const THREE = await import('three');
const G = 9.0, DT = 1 / 60;
const clamp = (v, a, b) => Math.min(b, Math.max(a, v));
const ctl = (o = {}) => ({ pitch: 0, roll: 0, yaw: 0, brakeL: 0, brakeR: 0, ...o, throttle: o.throttle ?? [o.thr ?? 0.6, o.thr ?? 0.6] });

// ------------------------------------------------------------------------------------------------ recording
const calls = [];
const fdState = F => F && { gi: F.gi, ti: F.ti, thr: F.thr, bankCmd: F.bankCmd, nzCmd: F.nzCmd, abOk: F.abOk, gmax: F.gmax, gmin: F.gmin, amax: F.amax, thrRate: F.thrRate, ctl: JSON.parse(JSON.stringify(F.ctl)) };
const js = o => JSON.parse(JSON.stringify(o, (k, v) => v === undefined ? null : v));
const count = {}, taken = {};
const EVERY = { sweepStep: 23, afcsStep: 17, startStep: 19, startPost: 19 }, CAP = { sweepStep: 70, afcsStep: 70, startStep: 90, startPost: 50 };
/** W: tomcatsys with each function wrapped. Call shapes: (ctl-state, A, ...) except startAir(A, ks). */
const W = {};
for (const name of ['sweepPress', 'sweepStep', 'afcsEngage', 'afcsStep', 'startAir', 'startPress', 'startAuto', 'startStep', 'startPost', 'createSweepControl', 'createAfcs', 'createStart']) {
  const f = S[name];
  if (name.startsWith('create')) { W[name] = f; continue; }
  W[name] = (...args) => {
    count[name] = (count[name] || 0) + 1;
    const take = (count[name] % (EVERY[name] || 1)) === (EVERY[name] ? 1 : 0) && (taken[name] || 0) < (CAP[name] || 60);
    if (!take) return f(...args);
    taken[name] = (taken[name] || 0) + 1;
    const A = name === 'startAir' ? args[0] : args[1], st = name === 'startAir' ? null : args[0];
    const FD = name === 'afcsStep' ? args[2] : null, c = name === 'afcsStep' ? args[3] : null;
    const rest = name === 'startAir' ? args.slice(1) : name === 'afcsStep' ? args.slice(4) : args.slice(2);
    const before = { st: js(st), A: snap(A), fd: fdState(FD), c: js(c) };
    const r = f(...args);
    calls.push({ fn: name, args: js(rest), before, result: js(r === undefined ? null : r), after: { st: js(st), A: snap(A), fd: fdState(FD), c: js(c) } });
    return r;
  };
}

function air(eas, alt = 500, o = {}) {
  const seed = o.seed ?? 5, A = createTomcatSim(G, { seed }); A.rng = trackedRng(seed); A.reset(0, 0, 0, 0, { running: true, airborne: true, alt, speed: 0 });
  const rho = 4.9 * Math.exp(-A.pos.y / 6000), tas = eas * Math.sqrt(1.225 / rho);
  A.vel.set(0, 0, -tas); for (const e of A.eng) e.n = 0.9; A.fuel = 4500; A.stores = loadout('cap'); A.sweep = cadcSweep(tas / 170);
  return A;
}
const cold = (seed = 1980) => { const A = createTomcatSim(G, { seed }); A.rng = trackedRng(seed); return A; };
function holder(A, alt, eas, bank = 0) { const fd = createFD(A, { gmax: 6 }); return () => { const att = A.attitude(); return ctl({ pitch: fd.pitchFor(Math.cos(att.pitch) / Math.max(0.3, Math.cos(att.roll)) + clamp((alt - A.pos.y) * 0.02 - A.vel.y * 0.1, -0.6, 0.8), DT), roll: fd.rollFor(bank), thr: fd.throttleFor(eas, DT) }); }; }
function fly(A, secs, c, env = sea, each) { for (let t = 0; t < secs; t += DT) { const ev = A.step(DT, typeof c === 'function' ? c(A, t) : c, env); if (each) each(A, t, ev); if (A.dead) return A.dead; } return null; }

// ------------------------------------------------------------------------------------------------ tomcatsysbench's flights (S -> W)
{ // wing sweep controls
  const A = air(250, 300), SW = W.createSweepControl(), hold = holder(A, 300, 0);
  fly(A, 25, () => { W.sweepStep(SW, A, false, false, DT); const c = hold(); c.throttle = [1, 1]; return c; });
  const B = air(150, 300), SB = W.createSweepControl(), hb = holder(B, 300, 150);
  fly(B, 5, () => { W.sweepStep(SB, B, false, true, DT); return hb(); }); fly(B, 4, () => { W.sweepStep(SB, B, false, false, DT); return hb(); });
  const C = air(250, 300), SC = W.createSweepControl(), hc = holder(C, 300, 250);
  W.sweepPress(SC, C, 'fwd'); for (let i = 0; i < 12; i++) W.sweepPress(SC, C, 'fwd');
  fly(C, 8, () => { W.sweepStep(SC, C, false, false, DT); return hc(); });
  W.sweepPress(SB, B, 'auto'); fly(B, 5, () => { W.sweepStep(SB, B, false, false, DT); return hb(); });
  const E = air(250, 300), SE = W.createSweepControl(), he = holder(E, 300, 250);
  fly(E, 4, () => { W.sweepStep(SE, E, false, false, DT); return he(); });
  W.sweepPress(SE, E, 'emer'); W.sweepPress(SE, E, 'auto'); fly(E, 4, () => { W.sweepStep(SE, E, true, false, DT); return he(); }); fly(E, 3, () => { W.sweepStep(SE, E, false, false, DT); return he(); });
  W.sweepPress(SE, E, 'aft'); W.sweepPress(SE, E, 'fwd'); W.sweepPress(SE, E, 'nonsense');
  fly(E, 7, () => { W.sweepStep(SE, E, false, true, DT); return he(); });
  const O = cold(); O.reset(0, 0, 0, 0, { running: true }); const SO = W.createSweepControl();
  W.sweepPress(SO, O, 'emer'); for (let i = 0; i < 4; i++) W.sweepPress(SO, O, 'aft'); fly(O, 12, () => { W.sweepStep(SO, O, false, true, DT); return ctl({ thr: 0, brakeL: 1, brakeR: 1 }); }, land);
  W.sweepPress(SO, O, 'emer'); fly(O, 8, () => { W.sweepStep(SO, O, false, false, DT); return ctl({ thr: 0, brakeL: 1, brakeR: 1 }); }, land);
  const F = air(170, 300), SF = W.createSweepControl(), hf = holder(F, 300, 0);
  fly(F, 3, () => { W.sweepStep(SF, F, false, false, DT); return hf(); });
  fly(F, 20, () => { W.sweepStep(SF, F, false, false, DT, false); const c = hf(); c.throttle = [1, 1]; return c; });
  W.sweepPress(SF, F, 'emer'); fly(F, 5, () => { W.sweepStep(SF, F, false, true, DT, false); const c = hf(); c.throttle = [1, 1]; return c; });
  const L = air(120, 300), SL = W.createSweepControl(), hl = holder(L, 300, 120); L.sweep = 40; L.flapSel = 2;
  fly(L, 4, () => { W.sweepStep(SL, L, false, false, DT); return hl(); });
  const M = air(150, 300), SM = W.createSweepControl(), hm = holder(M, 300, 150); W.sweepPress(SM, M, 'aft');
  fly(M, 3, (M, t) => { W.sweepStep(SM, M, t < 1, t > 2, DT, t < 2.5); M.flapSel = t > 1.5 ? 1 : 0; return hm(); });
}
{ // AFCS
  const A = air(160, 600), FD = createFD(A), AP = W.createAfcs(), h = holder(A, 600, 160);
  fly(A, 8, h); W.afcsEngage(AP, A, 'ATT', true); const fdT = createFD(A);
  fly(A, 30, () => { const c = ctl({ thr: fdT.throttleFor(160, DT) }); W.afcsStep(AP, A, FD, c, DT, true); return c; });
  fly(A, 1.0, () => { const c = ctl({ pitch: 0.12, thr: fdT.throttleFor(160, DT) }); W.afcsStep(AP, A, FD, c, DT, true); return c; });
  fly(A, 0.4, () => { const c = ctl({ thr: 1 }); W.afcsStep(AP, A, FD, c, DT, true); return c; });
  fly(A, 10, () => { const c = ctl({ thr: 1 }); W.afcsStep(AP, A, FD, c, DT, true); return c; });
  const B = air(170, 500), FB = createFD(B), APB = W.createAfcs(), hb = holder(B, 500, 170); fly(B, 6, hb);
  W.afcsEngage(APB, B, 'ALT', true); const fdB = createFD(B), fdR = createFD(B);
  fly(B, 3, () => { const c = ctl({ roll: fdR.rollFor(0.55), thr: fdB.throttleFor(170, DT) }); W.afcsStep(APB, B, FB, c, DT, true); return c; });
  fly(B, 30, () => { const c = ctl({ thr: fdB.throttleFor(170, DT) }); W.afcsStep(APB, B, FB, c, DT, true); return c; });
  B.vel.y = 5; fly(B, 2, (B, t) => { const c = ctl({ roll: t < 0.5 ? 0.3 : 0, thr: fdB.throttleFor(170, DT) }); W.afcsStep(APB, B, FB, c, DT, true); return c; });
  W.afcsEngage(APB, B, 'ATT', true); W.afcsEngage(APB, B, 'OFF', true); W.afcsStep(APB, B, FB, ctl(), DT, true);
  const C = air(160, 600), FC = createFD(C), APC = W.createAfcs(); W.afcsEngage(APC, C, 'ATT', true); C.gearCmd = 1; W.afcsStep(APC, C, FC, ctl(), DT, true);
  const D2 = air(160, 600), APD = W.createAfcs(); W.afcsEngage(APD, D2, 'ATT', false); W.afcsStep(W.createAfcs(), D2, createFD(D2), ctl(), DT, false);
  const E = air(160, 600); E.q.setFromAxisAngle(new THREE.Vector3(0, 0, 1), -1.4); W.afcsEngage(W.createAfcs(), E, 'ATT', true);
  const Eg = cold(); Eg.reset(0, 0, 0, 0, { running: true }); W.afcsEngage(W.createAfcs(), Eg, 'ALT', true);
  const Ed = air(160, 600), APE = W.createAfcs(); W.afcsEngage(APE, Ed, 'ATT', true); Ed.q.setFromAxisAngle(new THREE.Vector3(0, 0, 1), -1.3); W.afcsStep(APE, Ed, createFD(Ed), ctl(), DT, true);
}
{ // start air and airstarts
  const A = cold(); A.reset(0, 0, 0, 0, { running: false }); W.startAir(A, [0, 1]);
  const B = air(150, 600); B.eng[0].run = false; B.eng[0].n = 0.1; W.startAir(B, [0]); W.startAir(B, [1]); W.startAir(B, [0, 1]);
  const C = air(100, 600); for (const e of C.eng) { e.run = false; e.n = 0.1; } W.startAir(C, [0, 1]);
  const D = air(140, 1500); for (const e of D.eng) { e.run = false; e.n = 0.1; } fly(D, 0.1, ctl({ thr: 0 })); W.startAir(D, [0, 1]);
}
{ // the start on the switches
  const deck = () => { const A = cold(2); A.reset(0, 0, 0, 0, { running: false }); A.fuel = 4000; for (const e of A.eng) { e.n = 0; e.run = false; } return A; };
  const run = (A, SS, secs, each, o = { ext: true }) => { for (let t = 0; t < secs; t += DT) { const ev = W.startStep(SS, A, DT, o); const e2 = A.step(DT, ctl({ thr: 0 }), land); W.startPost(SS, A); if (each) each(t, ev, e2); } };
  const A = deck(), SS = W.createStart(false); let thrMoved = false;
  W.startPress(SS, A, 'crankR');
  run(A, SS, 60, () => { if (!thrMoved && A.eng[1].n >= 0.2) { thrMoved = true; W.startPress(SS, A, 'thrR'); } });
  W.startPress(SS, A, 'crankL'); let moved = false;
  run(A, SS, 40, () => { if (!moved && SS.cn[0] >= 0.2) { moved = true; W.startPress(SS, A, 'thrL'); } });
  W.startPress(SS, A, 'genL'); W.startStep(SS, A, DT, { ext: false });
  W.startPress(SS, A, 'genL'); W.startPress(SS, A, 'thrL'); run(A, SS, 1);
  W.startPress(SS, A, 'crankR'); W.startPress(SS, A, 'crankL'); W.startPress(SS, A, 'crankL'); W.startPress(SS, A, 'other');
  const B = deck(), SB = W.createStart(false); W.startPress(SB, B, 'thrR'); W.startPress(SB, B, 'crankR'); W.startStep(SB, B, DT, { ext: true }); W.startPress(SB, B, 'thrR'); W.startPress(SB, B, 'thrR');
  const Cn = deck(), SC = W.createStart(false); Cn.onGround = false; Cn.eas = 50; W.startPress(SC, Cn, 'crankR'); W.startStep(SC, Cn, DT, {});
  const Dd = deck(), SD = W.createStart(false); W.startAuto(SD, Dd); run(Dd, SD, 90); W.startAuto(SD, Dd);
  const Dn = deck(), SN = W.createStart(false); Dn.onGround = false; W.startAuto(SN, Dn); W.startStep(SN, Dn, DT, {});
  const E = air(250, 800), SE = W.createStart(true); SE.gen = [false, false]; fly(E, 0.1, ctl()); W.startStep(SE, E, DT, {});
  const Wd = air(140, 1500); Wd.eng[0].run = false; Wd.eng[0].n = 0.1; const SW2 = W.createStart(true); fly(Wd, 0.1, ctl());
  W.startPress(SW2, Wd, 'crankL'); const hw = holder(Wd, 1500, 140);
  for (let t = 0; t < 20; t += DT) { W.startStep(SW2, Wd, DT, { eng: [t < 10 ? 0.5 : 1, 1] }); Wd.step(DT, hw(), sea); W.startPost(SW2, Wd); }
  const Dmg = deck(), SDm = W.createStart(false); W.startPress(SDm, Dmg, 'crankR'); W.startPress(SDm, Dmg, 'thrR'); run(Dmg, SDm, 20, null, { ext: true, eng: [1, 0.03] });
}
// ------------------------------------------------------------------------------------------------ damage model
const dmg = [];
function damageRun(name, rngName) {
  const R = rngName === 'half' ? (() => 0.5) : trackedRng(7), D = createTomcatDamage(R), ops = [];
  const st = () => ({ hp: TPARTS.map(p => D.hp[p.id]), fire: [...D.fire], bottles: [...D.bottles] });
  const op = (o, f) => { const r = f(); ops.push({ ...o, result: js(r === undefined ? null : r), after: st() }); };
  for (let i = 0; i < 60; i++) { if (i % 15 === 0) op({ op: 'reset' }, () => D.reset()); op({ op: 'hit', amount: 0.2 + 0.05 * (i % 7) }, () => D.hit(0.2 + 0.05 * (i % 7))); }
  op({ op: 'hit', amount: 0.5, part: 'engL' }, () => D.hit(0.5, 'engL')); op({ op: 'hit', amount: 0.6, part: 'engR' }, () => D.hit(0.6, 'engR'));
  op({ op: 'hit', amount: 0.9, part: 'fuel' }, () => D.hit(0.9, 'fuel'));
  for (let k = 0; k < 2; k++) { op({ op: 'extinguish', k }, () => D.extinguish(k)); op({ op: 'extinguish', k }, () => D.extinguish(k)); }
  D.fire[0] = true; op({ op: 'setFire', k: 0 }, () => null); op({ op: 'extinguish', k: 0 }, () => D.extinguish(0)); D.fire[1] = true; op({ op: 'setFire', k: 1 }, () => null);
  for (let i = 0; i < 40; i++) op({ op: 'update', dt: 0.5 }, () => D.update(0.5));
  op({ op: 'damaged' }, () => D.damaged()); op({ op: 'mods' }, () => D.mods()); op({ op: 'stallRisk', k: 0 }, () => D.stallRisk(0)); op({ op: 'stallRisk', k: 1 }, () => D.stallRisk(1)); op({ op: 'cautions' }, () => D.cautions());
  op({ op: 'repair', k: 0.3 }, () => D.repair(0.3)); op({ op: 'cautions' }, () => D.cautions()); op({ op: 'repair', k: 1 }, () => D.repair(1)); op({ op: 'damaged' }, () => D.damaged());
  dmg.push({ name, input: { rng: rngName }, steps: ops });
}
damageRun('damage-mulberry7', 'mulberry7'); damageRun('damage-half', 'half');

const byFn = {}; for (const c of calls) (byFn[c.fn] ||= []).push(c);
console.error(`tomcatsys: ${calls.length} recorded calls (${Object.entries(byFn).map(([k, v]) => `${k} ${v.length}`).join(', ')}), damage ${dmg.map(d => d.steps.length).join(' + ')} ops`);
report(writeGolden('air/tomcatsys.json', { module: 'tomcatsys+tomcatdamage', seed: 7, wsum: TPARTS.reduce((s, p) => s + p.w, 0),
  cases: [...Object.entries(byFn).map(([fn, list]) => ({ name: fn, input: { fn }, calls: list })), ...dmg] }));
