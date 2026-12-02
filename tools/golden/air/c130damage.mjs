#!/usr/bin/env node
// Golden traces for the C-130H component damage model: game/js/units/air/c130damage.js (on sim/damagecore.js).
// Rust side: native/crates/ngc-air/src/c130damage.rs, test native/crates/ngc-air/tests/c130damage_golden.rs.
//
//   node tools/golden/air/c130damage.mjs
//
// tools/c130dmgbench.mjs's flights on the real c130fm.js, plus hits by weight, by id and at model-frame points, fuel
// tank fires, the second bottle, the AI crew feathering a dead engine and a runaway prop, a fire burnt out after the
// handle. Every call of the model (hit, ignite, pullFire, update, aiCrew, repair, clearSim, damaged, critical) is
// wrapped: a sampled update and every other call are recorded with the model's whole state and the sim's fields it
// reads or writes, before and after, its arguments and result, and the generator's state (the model's dice are the
// generator it was created with: a mulberry32 with a readable state here).
import { writeGolden, report, useThree, game } from '../lib.mjs';
import { trackedRng } from './_support/airframe.mjs';

useThree();
const THREE = await import('three');
const { createC130Sim, C130, aeroCoeffs, KT } = await game('units/air/c130fm.js');
const { createC130Damage, C130_PARTS } = await game('units/air/c130damage.js');
const G = 9.80665, DT = 1 / 60;
const sky = { groundY: () => -1000, water: () => false };
const ctl = (o = {}) => ({ pitch: 0, roll: 0, yaw: 0, lever: [60, 60, 60, 60], brakeL: 0, brakeR: 0, ...o });
const cases = [];
const js = o => JSON.parse(JSON.stringify(o, (k, v) => (v === undefined ? null : v)));

const dState = (D, R) => ({
  hp: C130_PARTS.map(p => D.hp[p.id]), fire: [...D.fire], fireT: [...D.fireT], bottles: D.bottles, oilQ: [...D.oilQ], oilLeak: [...D.oilLeak],
  hydP: [D.hydP.util, D.hydP.boost, D.hydP.aux], hydQ: [D.hydQ.util, D.hydQ.boost, D.hydQ.aux], gen: [...D.gen], leak: D.leak, leakL: D.leakL ?? null, leakR: D.leakR ?? null,
  crew: [...D.crew], events: js(D.events), lit: [...D.lit], mods: js(D.mods), apOk: D.apOk, last: D.C.last ?? null, rng: R.state(),
});
const sState = S => ({
  eng: S.eng.map(e => ({ cond: e.cond, run: e.run, N: e.N, fire: e.fire, hp: e.hp, firePulled: e.firePulled ?? null, oilK: e.oilK ?? null, oilHot: e.oilHot ?? null, oilQf: e.oilQf ?? null })),
  fuel: S.fuel, onGround: S.onGround, flap: S.flap, flapSel: S.flapSel, gear: S.gear, gearCmd: S.gearCmd, ramp: S.ramp, rampCmd: S.rampCmd, dm: js(S.dm ?? null), hydGauge: js(S.hydGauge ?? null),
});
/** the model and its sim, every call recorded into case `name` */
function rig(name, kias = 200, h = 1500, m = 60000, seed = 5, { every = 20, cap = 150 } = {}) {
  const A = createC130Sim(G), rho = 4.9 * Math.exp(-h / 6000), tas = kias / KT * Math.sqrt(1.225 / rho);
  A.reset(new THREE.Vector3(0, h, 0), 0, tas, { flap: 0, gear: 0, lever: 60 }); A.fuel = 8000; A.payload = Math.max(0, m - C130.EMPTY - A.fuel);
  const qS = 0.5 * 1.225 * (kias / KT) ** 2 * C130.S, CL = m * G / qS; let a = 0;
  for (let i = 0; i < 40; i++) { const c = aeroCoeffs(a, 0, { flap: 0, gear: 0, ramp: 0, doorL: 0, doorR: 0, dclp: 0 }); a += (CL - c.CL) / 5; }
  A.q.setFromAxisAngle(new THREE.Vector3(1, 0, 0), a);
  const R = trackedRng(seed), D = createC130Damage(R);
  const c = { name, input: { seed }, calls: [] }; cases.push(c);
  let n = 0, depth = 0;
  for (const fn of ['hit', 'ignite', 'pullFire', 'update', 'aiCrew', 'repair', 'clearSim', 'damaged', 'critical', 'reset']) {
    const f = D[fn];
    D[fn] = (...args) => {
      if (depth > 0) return f(...args);
      const before = { D: dState(D, R), S: sState(A) };
      depth++; let ret; try { ret = f(...args); } finally { depth--; }
      const take = (fn !== 'update' && fn !== 'aiCrew') || (fn === 'update' && n++ % every === 0) || ret.length > 0;
      if (take && c.calls.length < cap) {
        const a = args.map(x => (x === A ? 'S' : x === undefined ? null : x));
        c.calls.push({ fn, args: js(a), before, after: { D: dState(D, R), S: sState(A) }, ret: js(ret === undefined ? null : ret) });
      }
      return ret;
    };
  }
  return { A, D };
}
function run(A, D, secs, c = ctl(), crew = false) { for (let t = 0; t < secs; t += DT) { A.step(DT, c, sky); D.update(DT, A); if (crew) D.aiCrew(DT, A); } }

// ---- the bench's flights
{ const { A, D } = rig('clean'); run(A, D, 10); D.critical(); D.damaged(); }
{ const b = rig('eng2-35'); b.D.hp.eng2 = 0.35; run(b.A, b.D, 8); }
{ const c = rig('oil-leak-seize', 200, 1500, 60000, 5, { every: 40 }); c.D.oilLeak[2] = 0.05; run(c.A, c.D, 40); }
{ const { A, D } = rig('fire-handle', 200, 1500, 60000, 11); D.ignite(0); run(A, D, 1); D.pullFire(0, A); run(A, D, 3); if (D.fire[0]) D.pullFire(0, A); D.pullFire(0, A); run(A, D, 2); }
{ const c = rig('ai-crew-fire', 200, 1500, 60000, 12); c.D.ignite(3); run(c.A, c.D, 12, ctl(), true); }
{ const d = rig('fire-100s', 200, 1500, 60000, 13, { every: 60 }); d.D.ignite(1); run(d.A, d.D, 100); }
{ const { A, D } = rig('prop1-governor'); D.hp.prop1 = 0.3; run(A, D, 8); }
{ const b = rig('prop3-no-feather'); b.D.hp.prop3 = 0.1; b.A.setCond(2, 'feather'); run(b.A, b.D, 8); }
{ const a = rig('util-lost', 200, 1500, 60000, 5, { every: 30 }); a.D.hp.hydUtil = 0; a.D.hydQ.util = 0; run(a.A, a.D, 1); a.A.flapSel = 0.5; run(a.A, a.D, 6); a.A.gearCmd = 1; run(a.A, a.D, 30); }
{ const b = rig('man-reversion'); for (const s of ['Util', 'Boost']) { b.D.hp['hyd' + s] = 0; b.D.hydQ[s.toLowerCase()] = 0; } run(b.A, b.D, 2, ctl({ roll: 1 })); b.D.critical(); }
{ const c = rig('ramp-jam'); c.D.hp.ramp = 0.1; c.A.rampCmd = 1; run(c.A, c.D, 5); }
{ const d = rig('boost-holed', 200, 1500, 60000, 5, { every: 60 }); d.D.hp.hydBoost = 0.3; run(d.A, d.D, 40); }
{ const b = rig('fuel-leak-left', 200, 1500, 60000, 5, { every: 60 }); b.D.hp.fuelL = 0.3; run(b.A, b.D, 60); }
{ const c = rig('fuel-right-10'); c.D.hp.fuelR = 0.1; run(c.A, c.D, 1); }
{ const e = rig('elec'); e.D.hp.elec = 0.25; run(e.A, e.D, 1); e.D.hp.elec = 0; run(e.A, e.D, 1); }
{ const f = rig('avionics'); f.D.hp.avionics = 0.2; run(f.A, f.D, 1); }
{ const { A, D } = rig('repair'); for (const p of C130_PARTS) D.hp[p.id] = 0.1; D.ignite(2); D.oilLeak[0] = 0.02; run(A, D, 1); D.damaged(); D.repair(1); D.clearSim(A); run(A, D, 1); D.damaged(); D.repair(0.3); D.reset(); }
// ---- hits: by weight, by id, at points, fuel tank fires; the crew feathering a dead engine and a runaway prop
{
  const { A, D } = rig('hits', 200, 1500, 60000, 21, { every: 10, cap: 400 });
  for (let i = 0; i < 40; i++) { D.hit(0.15 + 0.05 * (i % 5)); if (i % 4 === 0) run(A, D, 0.2, ctl(), true); }
  for (const id of ['eng1', 'eng2', 'eng3', 'eng4', 'fuelL', 'fuelR', 'prop2', 'airframe', 'ailerons']) for (let j = 0; j < 3; j++) D.hit(0.3, id);
  for (const p of [[-9.7, 1.3, -1], [9.7, 1.3, -1], [-7, 2.0, 0.5], [7, 2.0, 0.5], [0, 6, 13.5], [0, -0.4, -12.5], [0, -0.5, 10]]) D.hit(0.25, p);
  run(A, D, 20, ctl(), true); D.critical(); D.damaged();
}
{ // fuel tank fires: tanks shot below 30 % until one ignites, both sides
  const { A, D } = rig('tank-fires', 200, 1500, 60000, 31, { every: 15 });
  for (let i = 0; i < 30; i++) { D.hit(0.35, i % 2 ? 'fuelR' : 'fuelL'); }
  run(A, D, 6, ctl(), true);
}
{ // the crew: a dead engine feathered, a runaway prop feathered, a dry engine; the second bottle; a burnt-out fire
  const { A, D } = rig('crew', 200, 1500, 60000, 41, { every: 15 });
  D.hp.eng1 = 0.05; D.hp.prop2 = 0.3; D.oilQ[3] = 0.05;
  run(A, D, 10, ctl({ lever: [60, 100, 60, 60] }), true);
  D.ignite(2); D.bottles = 1; run(A, D, 10, ctl(), true); D.pullFire(2, A); D.pullFire(1, A);
  const B = rig('burn-out', 200, 1500, 60000, 43, { every: 120 }); B.D.ignite(0); B.D.hp.eng1 = 0.02; B.D.bottles = 0; B.D.pullFire(0, B.A); run(B.A, B.D, 120);
}
{ // on the ground: no MAN REVERSION, the gear emergency lamp, an engine not turning
  const { A, D } = rig('ground', 200, 1500, 60000, 5, { every: 1 }); A.onGround = true; A.eng[1].N = 0.02; A.eng[1].run = false; D.hp.hydUtil = 0; D.hydQ.util = 0; D.hp.hydBoost = 0; D.hydQ.boost = 0; D.hp.gear = 0.1;
  for (let i = 0; i < 6; i++) D.update(DT, A); A.gearCmd = 0; D.update(DT, A);
}

let n = 0, byFn = {}; for (const c of cases) for (const k of c.calls) { n++; byFn[k.fn] = (byFn[k.fn] || 0) + 1; }
console.error(`c130damage: ${cases.length} cases, ${n} recorded calls ${JSON.stringify(byFn)}`);
report(writeGolden('air/c130damage.json', { module: 'c130damage', seed: 5, parts: C130_PARTS.map(p => p.id), cases }));
