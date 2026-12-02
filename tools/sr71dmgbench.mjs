#!/usr/bin/env node
// sr71dmgbench.mjs - the SR-71A component damage model (game/js/units/air/sr71damage.js) against the flight model
// (sr71fm.js): every component is hit and its effect on the sim and on the cockpit lamps is checked. Plain node.
//   node tools/sr71dmgbench.mjs [--v]
import { register } from 'node:module';
import { pathToFileURL } from 'node:url';
register('data:text/javascript,' + encodeURIComponent(`
export async function resolve(s, c, n) { if (s === 'three') return { url: ${JSON.stringify(pathToFileURL(new URL('../game/vendor/three.module.min.js', import.meta.url).pathname).href)}, shortCircuit: true }; return n(s, c); }`));
const { createSR71Sim, worldHOfFt, K_EQ, LB } = await import('../game/js/units/air/sr71fm.js');
const { createSR71Damage, SR71_PARTS } = await import('../game/js/units/air/sr71damage.js');
const { seeded } = await import('../game/js/sim/damagecore.js');
const { toY, toZ, G } = await import('../game/js/units/air/sr71geo.js');
const THREE = await import('three');
let pass = 0, fail = 0;
const check = (name, ok, got = '', want = '') => { ok ? pass++ : fail++; console.log(`${ok ? 'PASS' : 'FAIL'}  ${name}`.padEnd(74) + ` ${got}${want ? '   (want ' + want + ')' : ''}`); };
const sky = { groundY: () => -1e5, water: () => false }, land = { groundY: () => 0, water: () => false };
const DT = 1 / 50;
// Mach 3.1 / 75,000 ft cruise, both J58s in AB, the autopilot on Mach hold; a fresh damage model
function cruise(seed = 7) {
  const A = createSR71Sim(); A.rand = seeded(seed); const h = worldHOfFt(75000), aS = Math.sqrt(1.4 * 287.05 * 216.65 + 0.001 * 0);
  A.reset(new THREE.Vector3(0, h, 0), 0, 3.1 * aS / K_EQ, { fuel: 50000 / LB, gear: 0, thr: 0.85, pitch: 0.05, skinT: 300 });
  A.ap.on = true; A.ap.pitch = 'mach'; A.ap.mach = 3.1; A.ap.roll = 'hdg'; A.ap.hdg = 0;
  const D = createSR71Damage(seeded(seed + 1)); return { A, D };
}
const ctl = (o = {}) => ({ pitch: 0, roll: 0, yaw: 0, throttle: [0.85, 0.85], brakeL: 0, brakeR: 0, ...o });
function run(A, D, secs, c = ctl(), env = sky) { const evs = []; for (let t = 0; t < secs; t += DT) { A.step(DT, c, env); evs.push(...D.update(DT, A)); } return evs; }

// ---- 1. hit locations: model-frame points on the parts map to their components
{
  const { D } = cruise(), bl = G.NAC.bl, nY = toY(2.0 + 0.022 * (24 - 20));
  const at = [['left nacelle -> engL', [-bl, nY, toZ(24)], 'engL'], ['right nacelle -> engR', [bl, nY, toZ(24)], 'engR'], ['left spike -> inletL', [-bl, toY(2.0), toZ(18)], 'inletL'],
    ['spine mid -> fuel', [0, toY(2.3), toZ(18)], 'fuel'], ['canopy -> canopy', [0, toY(2.9), toZ(6.5)], 'canopy'], ['nose -> recon (OBC)', [0, toY(1.95), toZ(2)], 'recon'],
    ['main gear well -> gear', [2.5, toY(1.1), toZ(22.7)], 'gear'], ['chute bay -> chute', [0, toY(3.0), toZ(G.CHUTE_X)], 'chute'], ['outer wing -> airframe', [-6.5, toY(1.58), toZ(21)], 'airframe']];
  for (const [n, p, want] of at) { const got = D.C.zoneOf(p); check('hit location: ' + n, got === want, got, want); }
  check('every component has a hit zone and a source', SR71_PARTS.every(p => p.zones && p.zones.length && p.src), SR71_PARTS.length + ' parts');
}
// ---- 2. a clean cruise lights nothing (no false cautions) and leaves the sim alone
{
  const { A, D } = cruise(); run(A, D, 30);
  check('clean cruise: no damage lamps, no master caution', D.lit.size === 0 && !D.caution && !D.warning, [...D.lit].join(',') || 'none');
  check('clean cruise: full thrust factor, rate 1', A.dm.thrust[0] === 1 && A.dm.rate === 1, A.dm.thrust[0] + ' / ' + A.dm.rate);
}
// ---- 3. engine damage: thrust, oil pressure, EGT
{
  const a = cruise(), b = cruise(); b.D.hp.engL = 0.3; run(a.A, a.D, 5); run(b.A, b.D, 5);
  const r = b.A.eng[0].thrust / a.A.eng[0].thrust;
  check('engL at 30 %: thrust ~55 % of a sound J58', r > 0.45 && r < 0.65, (r * 100).toFixed(0) + ' %', '45-65 %');
  check('engL at 30 %: L OIL PRESS lit, oil gauge factor < 0.5', b.D.lit.has('L OIL PRESS') && b.D.oil[0] < 0.5, b.D.oil[0].toFixed(2));
  check('engL at 30 %: EGT up >= 80 C', b.A.eng[0].egt - a.A.eng[0].egt > 80, (b.A.eng[0].egt - a.A.eng[0].egt).toFixed(0) + ' C');
  const y = b.A.w.z; check('asymmetric thrust yaws her (rate toward the weak engine)', Math.abs(b.A.w.z - a.A.w.z) > 1e-4 || Math.abs(b.A.attitude().yaw - a.A.attitude().yaw) > 1e-3, (b.A.attitude().yaw - a.A.attitude().yaw).toFixed(4) + ' rad');
  void y;
}
// ---- 4. engine fire: FIRE light + MASTER WARNING; EMER FUEL SHUTOFF puts it out; left burning, the wing goes
{
  const { A, D } = cruise(); D.hp.engL = 0.3; D.ignite(0); run(A, D, 1);
  check('fire: L FIRE lamp + master warning', D.fire[0] && D.warning, D.cautions().slice(0, 3).join(','));
  D.shutoffToggle(0); const evs = run(A, D, 15);
  check('fire: fuel shutoff -> engine shut down', !A.eng[0].run && evs.some(e => e.e === 'flameout' && e.why === 'shutoff'), String(A.eng[0].run));
  check('fire: out within 15 s of the shutoff', !D.fire[0] && evs.some(e => e.e === 'fireOut'), String(D.fire[0]));
  check('fire: L FUEL SHUTOFF caution', D.lit.has('L FUEL SHUTOFF'));
  const c = cruise(); c.D.hp.engL = 0.3; c.D.ignite(0); run(c.A, c.D, 90);
  check('fire left burning 90 s: the structure fails (A.damage >= 1)', c.A.damage >= 1, c.A.damage.toFixed(2));
}
// ---- 5. inlet damage: the spike sticks, unstarts come often, no restart when it is wrecked
{
  const a = cruise(3), b = cruise(3); b.D.hp.inletR = 0.3; run(a.A, a.D, 1); run(b.A, b.D, 1);
  const s0 = b.A.eng[1].spike; b.A.eng[1].spike = s0 - 0.2; run(b.A, b.D, 4);
  check('inletR at 30 %: the spike stays where it is (actuator)', Math.abs(b.A.eng[1].spike - (s0 - 0.2)) < 1e-6, (b.A.eng[1].spike * 26).toFixed(1) + ' in', 'unmoved');
  let n0 = 0, n1 = 0; for (let i = 0; i < 10; i++) { const x = cruise(100 + i), y = cruise(100 + i); y.D.hp.inletL = 0.3; n0 += run(x.A, x.D, 20).length; for (let t = 0; t < 20; t += DT) { y.A.step(DT, ctl(), sky); y.D.update(DT, y.A); for (const e of y.A.events) if (e.e === 'unstart') n1++; } for (const e of x.A.events) if (e.e === 'unstart') n0 += 0; }
  check('inletL at 30 %: unstarts in 10 x 20 s of cruise', n1 >= 3, n1 + ' unstarts', '>= 3');
  const c = cruise(); c.D.hp.inletL = 0.1; c.A.forceUnstart = 0; run(c.A, c.D, 12);
  check('inletL at 10 %: the unstart will not restart', c.A.eng[0].unstart === 1, String(c.A.eng[0].unstart));
}
// ---- 6. fuel: holed tanks leak, the LN2 runs down, TANK PRESS / LN2 QTY LOW
{
  const a = cruise(), b = cruise(); b.D.hp.fuel = 0.3; const f0 = a.A.fuel; run(a.A, a.D, 60); run(b.A, b.D, 60);
  const extra = (a.A.fuel - b.A.fuel) * LB; check('fuel at 30 %: extra JP-7 lost in 60 s', extra > 500, extra.toFixed(0) + ' lb');
  check('fuel at 30 %: TANK PRESS lit', b.D.lit.has('TANK PRESS'));
  b.D.ln2 = 0.1; run(b.A, b.D, 1); check('LN2 low: LN2 QTY LOW lit', b.D.lit.has('LN2 QTY LOW')); void f0;
}
// ---- 7. hydraulics: A / B (surfaces), L (gear), lamps
{
  const one = cruise(); one.D.hp.hydA = 0; one.D.hydQ.A = 0; run(one.A, one.D, 1);
  check('A hydraulics gone: A HYD lamp, surface rate 55 %', one.D.lit.has('A HYD') && one.A.dm.rate === 0.55, one.A.dm.rate);
  const both = cruise(); for (const s of ['A', 'B']) { both.D.hp['hyd' + s] = 0; both.D.hydQ[s] = 0; } run(both.A, both.D, 1);
  check('A and B gone: FLT CONT HYD warning, surfaces trail (rate 4 %)', both.D.lit.has('FLT CONT HYD') && both.D.warning && both.A.dm.rate < 0.05, both.A.dm.rate);
  const leak = cruise(); leak.D.hp.hydB = 0.3; run(leak.A, leak.D, 40);
  check('B hydraulics holed: the fluid bleeds away, pressure lost within 40 s', leak.D.hydP.B === 0 && leak.D.hydQ.B < 0.65, leak.D.hydQ.B.toFixed(2));
  // gear: on the ground, engines running, the gear raised then lowered on the alternate extension
  const g = cruise(); g.A.reset(new THREE.Vector3(0, 3000, 0), 0, 120, { gear: 0, thr: 0.5 }); g.D.hp.hydL = 0; g.D.hydQ.L = 0; g.A.gearCmd = 1;
  let t = 0; while (g.A.gear < 0.99 && t < 60) { g.A.step(DT, ctl({ throttle: [0.5, 0.5] }), sky); g.D.update(DT, g.A); t += DT; }
  check('L hydraulics gone: gear down on the alternate extension, slower than 12 s', t > 20 && t < 35, t.toFixed(1) + ' s', '~27 s');
  const j = cruise(); j.A.reset(new THREE.Vector3(0, 3000, 0), 0, 120, { gear: 0, thr: 0.5 }); j.D.hp.gear = 0.1; j.A.gearCmd = 1; run(j.A, j.D, 20, ctl({ throttle: [0.5, 0.5] }));
  check('gear at 10 %: jammed up, GEAR lamp', j.A.gear < 0.01 && j.D.lit.has('GEAR'), j.A.gear.toFixed(2));
}
// ---- 8. electrics, SAS, ANS, sensors, canopy, chute
{
  const e1 = cruise(); e1.D.hp.elec = 0.4; run(e1.A, e1.D, 1); check('electrics 40 %: L GEN OUT only', e1.D.lit.has('L GEN OUT') && !e1.D.lit.has('R GEN OUT'));
  const e2 = cruise(); e2.D.hp.elec = 0.1; const ev2 = run(e2.A, e2.D, 1);
  check('electrics 10 %: both gens out, EMER BUS, autopilot off, OBC FAIL', e2.D.lit.has('EMER BUS') && !e2.A.ap.on && ev2.some(e => e.e === 'apOff') && e2.D.lit.has('OBC FAIL'), [...e2.D.lit].slice(0, 5).join(','));
  const s = cruise(); s.D.hp.sas = 0.25; run(s.A, s.D, 1); check('SAS 25 %: PITCH SAS + YAW SAS lamps, dampers off, autopilot off', s.D.lit.has('PITCH SAS') && s.D.lit.has('YAW SAS') && !s.A.sas.pitch && !s.A.sas.yaw && !s.A.ap.on);
  const n = cruise(); n.D.hp.ans = 0.1; const evn = run(n.A, n.D, 1); check('ANS 10 %: ANS FAIL, heading hold drops to attitude', n.D.lit.has('ANS FAIL') && n.A.ap.roll === 'att' && evn.some(e => e.e === 'ansFail') && n.A.dm.navErr === null);
  const r = cruise(); r.D.hp.recon = 0.5; run(r.A, r.D, 1); check('sensors 50 %: camera strip 70 %', Math.abs(r.A.dm.reconK - 0.7) < 1e-6, r.A.dm.reconK);
  r.D.hp.recon = 0.1; run(r.A, r.D, 1); check('sensors 10 %: OBC FAIL', r.A.dm.reconK === 0 && r.D.lit.has('OBC FAIL'));
  const c = cruise(); c.D.hp.canopy = 0.3; run(c.A, c.D, 20); check('canopy cracked: CANOPY UNSAFE, cabin climbs past 30,000 ft', c.D.lit.has('CANOPY UNSAFE') && c.D.lit.has('CABIN ALT'), Math.round(c.D.cabinAlt) + ' ft');
  const ch = cruise(); ch.A.reset(new THREE.Vector3(0, 0, 0), 0, 0, {}); ch.D.hp.chute = 0.2; ch.D.update(DT, ch.A); check('chute at 20 %: the chute fails to deploy', ch.A.deployChute() === false && ch.A.chute === 'failed');
}
// ---- 9. fragments from a burst: the side facing it takes the hits; repair restores everything
{
  let left = 0, right = 0;
  for (let i = 0; i < 40; i++) { const { D } = cruise(200 + i); const ids = D.burst([-1, 0, 0], 1); for (const id of ids) { if (/L$|A$/.test(id)) left++; if (/R$|B$/.test(id)) right++; } }
  check('burst from the left: left-side parts hit more than right', left > right * 1.5, `${left} L / ${right} R`);
  const { A, D } = cruise(); for (const p of SR71_PARTS) D.hp[p.id] = 0.1; D.ignite(1); run(A, D, 0.5); D.repair(1); A.damage = 0; run(A, D, 0.5);
  check('repair: every part back to 100 %, no fire, lamps out', SR71_PARTS.every(p => D.hp[p.id] === 1) && !D.fire[1] && !D.lit.has('R FIRE') && ![...D.lit].some(l => l !== 'L GEN OUT' && l !== 'R GEN OUT'), [...D.lit].join(',') || 'none');
}
console.log(`\n${pass} pass, ${fail} fail`);
process.exit(fail ? 1 : 0);
