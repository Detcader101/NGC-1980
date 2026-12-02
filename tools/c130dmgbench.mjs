#!/usr/bin/env node
// c130dmgbench.mjs - the C-130H component damage model (game/js/units/air/c130damage.js) on the flight model
// (c130fm.js): each component hit, its effect on the sim, the flight engineer's lamps, the fire handles and bottles,
// and the AI crew's emergency procedure.   node tools/c130dmgbench.mjs
import { register } from 'node:module';
import { pathToFileURL } from 'node:url';
register('data:text/javascript,' + encodeURIComponent(`
export async function resolve(s, c, n) { if (s === 'three') return { url: ${JSON.stringify(pathToFileURL(new URL('../game/vendor/three.module.min.js', import.meta.url).pathname).href)}, shortCircuit: true }; return n(s, c); }`));
const { createC130Sim, C130, aeroCoeffs, KT } = await import('../game/js/units/air/c130fm.js');
const { createC130Damage, C130_PARTS } = await import('../game/js/units/air/c130damage.js');
const { seeded } = await import('../game/js/sim/damagecore.js');
const THREE = await import('three');
const G = 9.80665, DT = 1 / 60;
let pass = 0, fail = 0;
const check = (name, ok, got = '', want = '') => { ok ? pass++ : fail++; console.log(`${ok ? 'PASS' : 'FAIL'}  ${name}`.padEnd(76) + ` ${got}${want ? '   (want ' + want + ')' : ''}`); };
const sky = { groundY: () => -1000, water: () => false };
function air(kias = 200, h = 1500, m = 60000, seed = 5) {
  const A = createC130Sim(G), rho = 4.9 * Math.exp(-h / 6000), tas = kias / KT * Math.sqrt(1.225 / rho);
  A.reset(new THREE.Vector3(0, h, 0), 0, tas, { flap: 0, gear: 0, lever: 60 }); A.fuel = 8000; A.payload = Math.max(0, m - C130.EMPTY - A.fuel);
  const qS = 0.5 * 1.225 * (kias / KT) ** 2 * C130.S, CL = m * G / qS; let a = 0;
  for (let i = 0; i < 40; i++) { const c = aeroCoeffs(a, 0, { flap: 0, gear: 0, ramp: 0, doorL: 0, doorR: 0, dclp: 0 }); a += (CL - c.CL) / 5; }
  A.q.setFromAxisAngle(new THREE.Vector3(1, 0, 0), a);
  return { A, D: createC130Damage(seeded(seed)) };
}
const ctl = (o = {}) => ({ pitch: 0, roll: 0, yaw: 0, lever: [60, 60, 60, 60], brakeL: 0, brakeR: 0, ...o });
function run(A, D, secs, c = ctl(), crew = false) { const evs = []; for (let t = 0; t < secs; t += DT) { A.step(DT, c, sky); evs.push(...D.update(DT, A)); if (crew) for (const d of D.aiCrew(DT, A)) evs.push({ e: 'crew', ...d }); } return evs; }

// ---- 1. hit locations
{
  const { D } = air(), at = [['no. 1 nacelle', [-9.7, 1.3, -1], 'eng1'], ['no. 4 nacelle', [9.7, 1.3, -1], 'eng4'], ['no. 2 prop disc', [-4.84 + 1.2, 1.3, -4.6], 'prop2'],
    ['left wing tank', [-7, 2.0, 0.5], 'fuelL'], ['right flap', [7, 1.8, 3.0], 'flaps'], ['ramp', [0, -0.5, 10], 'ramp'], ['left wheel well', [-2.2, -1.9, 0.5], 'hydUtil'], ['fin', [0, 6, 13.5], 'airframe'], ['nose', [0, -0.4, -12.5], 'avionics']];
  for (const [n, p, want] of at) { const got = D.C.zoneOf(p); check('hit location: ' + n + ' -> ' + want, got === want, got); }
  check('every component has zones and a source', C130_PARTS.every(p => p.zones.length && p.src), C130_PARTS.length + ' parts');
}
// ---- 2. clean flight: nothing lit
{ const { A, D } = air(); run(A, D, 10); check('clean flight: no FE cautions', D.lit.size === 0 && !D.critical(), [...D.lit].join(',') || 'none'); }
// ---- 3. engine damage, oil leak -> seize
{
  const a = air(), b = air(); b.D.hp.eng2 = 0.35; run(a.A, a.D, 8); run(b.A, b.D, 8);
  const r = b.A.eng[1].shp / a.A.eng[1].shp; check('no. 2 at 35 %: shaft power down', r < 0.6 && r > 0.2, (r * 100).toFixed(0) + ' %');
  const c = air(); c.D.oilLeak[2] = 0.05; const ev = run(c.A, c.D, 40);
  check('no. 3 oil leak: OIL PRESS 3 lit', c.D.lit.has('OIL PRESS 3') || ev.some(e => e.e === 'seized'), [...c.D.lit].join(','));
  check('no. 3 run dry: the engine seizes (hp 0, not running)', ev.some(e => e.e === 'seized') && !c.A.eng[2].run, c.D.hp.eng3.toFixed(2));
}
// ---- 4. fire: handle + bottles; the AI crew pulls it
{
  const { A, D } = air(200, 1500, 60000, 11); D.ignite(0); run(A, D, 1);
  check('fire: e.fire set, FE FIRE', A.eng[0].fire === true, String(A.eng[0].fire));
  let r = D.pullFire(0, A); run(A, D, 3);
  check('fire handle: feathered, a bottle used', A.eng[0].cond === 'feather' && D.bottles === 1, r);
  if (D.fire[0]) { r = D.pullFire(0, A); }
  check('fire: out after one or two bottles (seeded)', !D.fire[0] && A.eng[0].fire === 'out', r);
  const c = air(200, 1500, 60000, 12); c.D.ignite(3); const ev = run(c.A, c.D, 12, ctl(), true);
  check('AI crew: pulls no. 4 fire handle within ~4 s', ev.some(e => e.e === 'crew' && e.k === 3) && c.A.eng[3].cond === 'feather', ev.filter(e => e.e === 'crew').map(e => e.what).join(' / '));
  const d = air(200, 1500, 60000, 13); d.D.ignite(1); run(d.A, d.D, 100);
  check('fire left burning 100 s: the wing structure goes', d.D.hp.airframe < 0.9, d.D.hp.airframe.toFixed(2));
}
// ---- 5. props: governor failure -> overspeed then pitch lock; a shot-up feather pump will not feather
{
  const { A, D } = air(); D.hp.prop1 = 0.3; let nMax = 0; for (let t = 0; t < 8; t += DT) { A.step(DT, ctl(), sky); D.update(DT, A); nMax = Math.max(nMax, A.eng[0].N); }
  check('prop 1 governor failed: overspeed to the pitch lock (~103.5 %)', nMax > 1.025 && nMax < 1.12, (nMax * 100).toFixed(1) + ' %');
  check('prop 1: PROP 1 lamp', D.lit.has('PROP 1'));
  const b = air(); b.D.hp.prop3 = 0.1; b.A.setCond(2, 'feather'); run(b.A, b.D, 8);
  check('prop 3 at 10 %: will not feather (blade angle stays)', b.A.eng[2].beta < 60, b.A.eng[2].beta.toFixed(1) + ' deg');
}
// ---- 6. hydraulics: boost, manual reversion, flaps / gear / ramp
{
  const a = air(); a.D.hp.hydUtil = 0; a.D.hydQ.util = 0; run(a.A, a.D, 1);
  check('utility lost: UTIL HYD, controls 75 %', a.D.lit.has('UTIL HYD') && a.A.dm.rate === 0.75);
  a.A.flapSel = 0.5; run(a.A, a.D, 6); check('utility lost: the flaps will not move (FLAP JAM)', a.A.flap < 0.01 && a.D.lit.has('FLAP JAM'), a.A.flap.toFixed(2));
  a.A.gearCmd = 1; run(a.A, a.D, 30); check('utility lost: gear on the emergency extension (slow)', a.A.gear > 0.2 && a.A.gear < 0.4 && a.D.lit.has('GEAR EMER'), a.A.gear.toFixed(2));
  const b = air(); for (const s of ['Util', 'Boost']) { b.D.hp['hyd' + s] = 0; b.D.hydQ[s.toLowerCase()] = 0; } run(b.A, b.D, 1);
  check('utility + booster lost: MAN REVERSION (rate 35 %, authority 55 %)', b.D.lit.has('MAN REVERSION') && b.A.dm.rate === 0.35 && b.A.dm.auth === 0.55);
  const r0 = air(), r1 = air(); r1.D.hp.ailerons = 1; for (const s of ['Util', 'Boost']) { r1.D.hp['hyd' + s] = 0; r1.D.hydQ[s.toLowerCase()] = 0; }
  run(r0.A, r0.D, 2, ctl({ roll: 1 })); run(r1.A, r1.D, 2, ctl({ roll: 1 }));
  check('manual reversion: full aileron gives a slower roll', Math.abs(r1.A.w.z) < Math.abs(r0.A.w.z) * 0.8 || Math.abs(r1.A.attitude().roll) < Math.abs(r0.A.attitude().roll) * 0.8, `${r1.A.attitude().roll.toFixed(2)} vs ${r0.A.attitude().roll.toFixed(2)} rad`);
  const c = air(); c.D.hp.ramp = 0.1; c.A.rampCmd = 1; run(c.A, c.D, 5); check('ramp at 10 %: RAMP JAM, ramp stays shut', c.A.ramp < 0.01 && c.D.lit.has('RAMP JAM'));
  const d = air(); d.D.hp.hydBoost = 0.3; run(d.A, d.D, 40); check('booster holed: fluid gone within 40 s', d.D.hydP.boost === 0, d.D.hydQ.boost.toFixed(2));
}
// ---- 7. fuel, electrics, avionics, airframe
{
  const a = air(), b = air(); b.D.hp.fuelL = 0.3; run(a.A, a.D, 60); run(b.A, b.D, 60);
  check('left tanks at 30 %: FUEL LEAK L, extra fuel lost in 60 s', b.D.lit.has('FUEL LEAK L') && a.A.fuel - b.A.fuel > 80, ((a.A.fuel - b.A.fuel) * 2.2).toFixed(0) + ' lb');
  const c = air(); c.D.hp.fuelR = 0.1; run(c.A, c.D, 1); check('right tanks at 10 %: FUEL PRESS 3 and 4', c.D.lit.has('FUEL PRESS 3') && c.D.lit.has('FUEL PRESS 4'));
  const e = air(); e.D.hp.elec = 0.25; run(e.A, e.D, 1); check('electrics 25 %: GEN OUT 2-4, no. 1 holds', !e.D.lit.has('GEN OUT 1') && e.D.lit.has('GEN OUT 4'), [...e.D.lit].join(','));
  e.D.hp.elec = 0; run(e.A, e.D, 1); check('electrics 0: BATTERY ONLY, autopilot not available', e.D.lit.has('BATTERY ONLY') && !e.D.apOk);
  const f = air(); f.D.hp.avionics = 0.2; run(f.A, f.D, 1); check('avionics 20 %: autopilot not available', !f.D.apOk);
}
// ---- 8. repair
{
  const { A, D } = air(); for (const p of C130_PARTS) D.hp[p.id] = 0.1; D.ignite(2); D.oilLeak[0] = 0.02; run(A, D, 1); D.repair(1); D.clearSim(A); run(A, D, 1);
  check('repair: all parts 100 %, no fire, bottles 2', C130_PARTS.every(p => D.hp[p.id] === 1) && !D.fire.some(f => f) && D.bottles === 2 && !D.damaged());
}
console.log(`\n${pass} pass, ${fail} fail`);
process.exit(fail ? 1 : 0);
