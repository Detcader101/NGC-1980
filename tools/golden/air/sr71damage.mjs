#!/usr/bin/env node
// Golden traces for the SR-71A component damage model: game/js/units/air/sr71damage.js (on sim/damagecore.js, its hit
// zones from sr71geo.js). Rust side: native/crates/ngc-air/src/sr71damage.rs, test
// native/crates/ngc-air/tests/sr71damage_golden.rs.
//
//   node tools/golden/air/sr71damage.mjs
//
// tools/sr71dmgbench.mjs's flights on the real sr71fm.js, plus hits by weight, by id and at points, SA-2 bursts from
// every side, tank fires with the nitrogen gone, the master lights pushed. Every call of the model is wrapped (as
// c130damage.mjs): sampled updates and every other call, with the model's state, the sim's fields it reads or writes,
// the result and the generator's state. The parts' zones are exported too (the Rust side builds them from sr71geo's
// numbers and must match).
import { writeGolden, report, useThree, game } from '../lib.mjs';
import { trackedRng } from './_support/airframe.mjs';

useThree();
const THREE = await import('three');
const { createSR71Sim, worldHOfFt, K_EQ, LB } = await game('units/air/sr71fm.js');
const { createSR71Damage, SR71_PARTS, SR71_ANNUNC } = await game('units/air/sr71damage.js');
const { seeded } = await game('sim/damagecore.js');
const DT = 1 / 50;
const sky = { groundY: () => -1e5, water: () => false };
const ctl = (o = {}) => ({ pitch: 0, roll: 0, yaw: 0, throttle: [0.85, 0.85], brakeL: 0, brakeR: 0, ...o });
const cases = [];
const js = o => JSON.parse(JSON.stringify(o, (k, v) => (v === undefined ? null : v)));
const H4 = o => [o.A, o.B, o.L, o.R];

const dState = (D, R) => ({
  hp: SR71_PARTS.map(p => D.hp[p.id]), fire: [...D.fire], fireT: [...D.fireT], shutoff: [...D.shutoff], hydQ: H4(D.hydQ), hydP: H4(D.hydP),
  ln2: D.ln2, tankP: D.tankP, gen: [...D.gen], batt: D.batt, cabinAlt: D.cabinAlt, oil: [...D.oil], derich: [...D.derich], events: js(D.events),
  mods: D.mods ? { ...js(D.mods), hydP: H4(D.mods.hydP) } : null, caution: D.caution, warning: D.warning, cautionAck: D.cautionAck, warningAck: D.warningAck,
  lit: [...D.lit], leak: D.leak ?? null, key: D._key ?? null, warn: D._warn ?? null, last: D.C.last ?? null, rng: R.state(),
});
const sState = A => ({
  damage: A.damage ?? null, mach: A.mach, eng: A.eng.map(e => ({ run: e.run, start: e.start, n: e.n, egt: e.egt })), fuel: A.fuel,
  sas: [A.sas.pitch, A.sas.roll, A.sas.yaw], ap: { on: A.ap.on, roll: A.ap.roll, bank: A.ap.bank }, altFt: A.altFt, onGround: A.onGround, canopy: A.canopy,
  gearCmd: A.gearCmd, gear: A.gear, dm: A.dm ? { ...js(A.dm), hydP: A.dm.hydP ? H4(A.dm.hydP) : null } : null,
});
/** a Mach 3.1 / 75,000 ft cruise (the bench's), the model on a tracked generator, every call recorded */
function rig(name, seed = 7, { every = 25, cap = 150 } = {}) {
  const A = createSR71Sim(); A.rand = seeded(seed); const h = worldHOfFt(75000), aS = Math.sqrt(1.4 * 287.05 * 216.65 + 0.001 * 0);
  A.reset(new THREE.Vector3(0, h, 0), 0, 3.1 * aS / K_EQ, { fuel: 50000 / LB, gear: 0, thr: 0.85, pitch: 0.05, skinT: 300 });
  A.ap.on = true; A.ap.pitch = 'mach'; A.ap.mach = 3.1; A.ap.roll = 'hdg'; A.ap.hdg = 0;
  const R = trackedRng(seed + 1), D = createSR71Damage(R);
  const c = { name, input: { seed }, calls: [] }; cases.push(c);
  let n = 0, depth = 0;
  for (const fn of ['hit', 'burst', 'ignite', 'shutoffToggle', 'damaged', 'repair', 'update', 'ack', 'lamp', 'cautions', 'reset']) {
    const f = D[fn];
    D[fn] = (...args) => {
      if (depth > 0) return f(...args);
      const before = { D: dState(D, R), S: sState(A) };
      depth++; let ret; try { ret = f(...args); } finally { depth--; }
      const take = fn !== 'update' || n++ % every === 0 || ret.length > 0;
      if (take && c.calls.length < cap) c.calls.push({ fn, args: js(args.map(x => (x === A ? 'A' : x === undefined ? null : x))), before, after: { D: dState(D, R), S: sState(A) }, ret: js(ret === undefined ? null : ret) });
      return ret;
    };
  }
  return { A, D };
}
function run(A, D, secs, c = ctl()) { for (let t = 0; t < secs; t += DT) { A.step(DT, c, sky); D.update(DT, A); } }

// ---- the bench's flights
{ const { A, D } = rig('clean'); run(A, D, 30); D.cautions(); }
{ const b = rig('engL-30'); b.D.hp.engL = 0.3; run(b.A, b.D, 5); b.D.lamp('L OIL PRESS'); b.D.lamp('FLT CONT HYD'); b.D.lamp('NOTHING'); }
{ const { A, D } = rig('fire-shutoff'); D.hp.engL = 0.3; D.ignite(0); run(A, D, 1); D.cautions(); D.shutoffToggle(0); run(A, D, 15); D.ack(); run(A, D, 1); D.shutoffToggle(0); run(A, D, 1); }
{ const c = rig('fire-90s', 7, { every: 100 }); c.D.hp.engL = 0.3; c.D.ignite(0); run(c.A, c.D, 90); }
{ const b = rig('inletR-30', 3); b.D.hp.inletR = 0.3; run(b.A, b.D, 5); }
{ const c = rig('inletL-10'); c.D.hp.inletL = 0.1; c.A.forceUnstart = 0; run(c.A, c.D, 12); }
{ const b = rig('fuel-30', 7, { every: 100 }); b.D.hp.fuel = 0.3; run(b.A, b.D, 60); b.D.ln2 = 0.1; run(b.A, b.D, 1); }
{ const one = rig('hydA-gone'); one.D.hp.hydA = 0; one.D.hydQ.A = 0; run(one.A, one.D, 1); }
{ const both = rig('hydAB-gone'); for (const s of ['A', 'B']) { both.D.hp['hyd' + s] = 0; both.D.hydQ[s] = 0; } run(both.A, both.D, 1); both.D.ack(); run(both.A, both.D, 0.2); }
{ const leak = rig('hydB-holed', 7, { every: 100 }); leak.D.hp.hydB = 0.3; run(leak.A, leak.D, 40); }
{ const g = rig('gear-alternate', 7, { every: 60 }); g.A.reset(new THREE.Vector3(0, 3000, 0), 0, 120, { gear: 0, thr: 0.5 }); g.D.hp.hydL = 0; g.D.hydQ.L = 0; g.A.gearCmd = 1; run(g.A, g.D, 30, ctl({ throttle: [0.5, 0.5] })); }
{ const j = rig('gear-jammed', 7, { every: 50 }); j.A.reset(new THREE.Vector3(0, 3000, 0), 0, 120, { gear: 0, thr: 0.5 }); j.D.hp.gear = 0.1; j.A.gearCmd = 1; run(j.A, j.D, 20, ctl({ throttle: [0.5, 0.5] })); }
{ const e1 = rig('elec-40'); e1.D.hp.elec = 0.4; run(e1.A, e1.D, 1); }
{ const e2 = rig('elec-10', 7, { every: 5 }); e2.D.hp.elec = 0.1; run(e2.A, e2.D, 40); }
{ const s = rig('sas-25'); s.D.hp.sas = 0.25; run(s.A, s.D, 1); }
{ const n = rig('ans-10'); n.D.hp.ans = 0.1; run(n.A, n.D, 1); }
{ const r = rig('recon'); r.D.hp.recon = 0.5; run(r.A, r.D, 1); r.D.hp.recon = 0.1; run(r.A, r.D, 1); }
{ const c = rig('canopy', 7, { every: 50 }); c.D.hp.canopy = 0.3; run(c.A, c.D, 20); c.D.hp.canopy = 0.1; run(c.A, c.D, 1); }
{ const ch = rig('chute-ground', 7, { every: 1 }); ch.A.reset(new THREE.Vector3(0, 0, 0), 0, 0, {}); ch.D.hp.chute = 0.2; ch.D.update(DT, ch.A); ch.A.canopy = 0.5; ch.D.update(DT, ch.A); }
{ const { A, D } = rig('repair'); for (const p of SR71_PARTS) D.hp[p.id] = 0.1; D.ignite(1); run(A, D, 0.5); D.damaged(); D.repair(1); A.damage = 0; run(A, D, 0.5); D.damaged(); D.repair(0.2); D.reset(); }
// ---- bursts, hits, tank fires with no nitrogen
for (let i = 0; i < 6; i++) {
  const dirs = [[-1, 0, 0], [1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0.6, -0.8], [0.6, 0, 0.8]];
  const { A, D } = rig('burst-' + i, 200 + i, { every: 10 });
  D.burst(dirs[i], 1, A); D.burst(dirs[i], 0.5); D.burst(dirs[(i + 1) % 6], 1.4, A); run(A, D, 2);
}
{
  const { A, D } = rig('hits', 31, { every: 10, cap: 300 });
  for (let i = 0; i < 40; i++) D.hit(0.15 + 0.05 * (i % 5), undefined, i % 3 ? A : undefined);
  for (const id of ['engL', 'engR', 'fuel', 'airframe', 'inletL', 'gear', 'nonsense']) for (let j = 0; j < 3; j++) D.hit(0.3, id, A);
  run(A, D, 3);
}
{
  const { A, D } = rig('tank-fires', 41, { every: 10 });
  D.ln2 = 0; for (let i = 0; i < 25; i++) D.hit(0.3, 'fuel', A); run(A, D, 3);
}

let n = 0, byFn = {}; for (const c of cases) for (const k of c.calls) { n++; byFn[k.fn] = (byFn[k.fn] || 0) + 1; }
console.error(`sr71damage: ${cases.length} cases, ${n} recorded calls ${JSON.stringify(byFn)}`);
report(writeGolden('air/sr71damage.json', { module: 'sr71damage', seed: 7, parts: SR71_PARTS.map(p => ({ id: p.id, w: p.w, zones: p.zones })), annunc: SR71_ANNUNC, cases }));
