#!/usr/bin/env node
// ch46dmgbench.mjs - the CH-46E component damage (ch46play.js + ch46damage.js) on the flight model, in node: hit points
// map to parts, each component's effect on the sim and the caution panel, fires and the bottles, the sync shaft, the
// transmissions running dry, the two boost systems and utility, the AFCS, the ground crew's repair.
//   node tools/ch46dmgbench.mjs
import { register } from 'node:module';
import { pathToFileURL } from 'node:url';
const THREE_URL = pathToFileURL(new URL('../game/vendor/three.module.min.js', import.meta.url).pathname).href;
register('data:text/javascript,' + encodeURIComponent(`export async function resolve(s, c, n) { return s === 'three' ? { url: ${JSON.stringify(THREE_URL)}, shortCircuit: true } : n(s, c); }`));
const ROT = '../game/js/units/air/rotary/';
const { createCH46Play } = await import(ROT + 'ch46play.js');
const { CH46_DMG_PARTS } = await import(ROT + 'ch46damage.js');
const { createComponents, seeded } = await import('../game/js/sim/damagecore.js');
const DT = 1 / 60;
let pass = 0, fail = 0;
const check = (name, ok, got = '', want = '') => { ok ? pass++ : fail++; console.log(`${ok ? 'PASS' : 'FAIL'}  ${name}`.padEnd(78) + ` ${got}${want ? '   (want ' + want + ')' : ''}`); };
const flat = { groundY: () => 0, water: () => false, rho: 1.225 };
const clamp = (v, a, b) => Math.min(b, Math.max(a, v));
// a hovering CH-46 at ~10 m (the bench's hands: collective PI on height; the AFCS holds the rest)
const hw = { stick: { x: 0, y: 0 }, rudder: 0, throttle: 0.6, actions: {}, pressed: {}, hasPedals: true, source: 'BENCH' };
const inp = () => ({ kd: () => false, hw, env: flat });
function hoverer(seed = 3) {
  const P = createCH46Play(); P.reset({ pos: [0, 0, 0], yaw: 0, env: flat }); P.dmg.rng = seeded(seed);
  hw.throttle = 0.62; run(P, 20); return P;
}
function run(P, secs, each) {
  const ev = [];
  for (let t = 0; t < secs; t += DT) {
    if (each) each(t);
    hw.throttle = clamp(hw.throttle + clamp((10 - P.S.agl) * 0.4, -1.5, 1.5) * 0 + ((clamp((10 - P.S.agl) * 0.4, -1.5, 1.5) - P.S.body.vel[1]) * 0.06 * DT * 6 + (clamp((10 - P.S.agl) * 0.4, -1.5, 1.5) - P.S.body.vel[1]) * 0.004), 0, 1);
    const c = P.read(DT, inp()); P.step(DT, flat, c); ev.push(...P.dmgEvents);
    if (!P.alive) break;
  }
  return ev;
}

// ---- 1. hit locations
{
  const Z = createComponents(CH46_DMG_PARTS), at = [['left nacelle', [-0.8, 1.2, 4.0], 'eng1'], ['right nacelle', [0.8, 1.2, 4.0], 'eng2'], ['under the forward hub', [0, 1.5, -5.1], 'fxmsn'],
    ['cabin roof mid', [0, 1.65, 0], 'sync'], ['left sponson', [-1.45, -0.85, 0.6], 'fuel'], ['cabin', [0, 0.1, 1.5], 'cabin'], ['aft hub', [0, 3.1, 5.08], 'rotorA']];
  for (const [n, p, want] of at) { const got = Z.zoneOf(p); check(`hit location: ${n} -> ${want}`, got === want, got); }
  const P = createCH46Play(); P.reset({ pos: [0, 0, 0], env: flat }); const id = P.hurt(0.2, [0.8, 1.2, 4.0]);
  check('P.hurt with a hit point damages that part', id === 'eng2' && P.hp.eng2 < 1, id + ' ' + P.hp.eng2.toFixed(2));
  check('every component has zones and a source', CH46_DMG_PARTS.every(p => p.zones.length && p.src), CH46_DMG_PARTS.length + ' parts');
}
// ---- 2. a clean hover: no damage captions
{
  const P = hoverer(); const bad = P.sys.cautions.filter(c => /CHIP|HYD|SAS OFF|AFCS OFF|XMSN OIL|FUEL PRESS/.test(c));
  check('clean hover: airborne, no damage captions', !P.S.landed && P.S.agl > 5 && bad.length === 0, `agl ${P.S.agl.toFixed(1)} m  ${bad.join(',') || 'none'}`);
}
// ---- 3. engines: power, fire, bottles
{
  const a = hoverer(), b = hoverer(); b.hp.eng1 = 0.3; run(a, 5); run(b, 5);
  const r = b.S.eng[0].p / Math.max(1, a.S.eng[0].p); check('no 1 at 30 %: its power share down, NO 1 ENG CHIP', r < 0.75 && b.sys.cautions.includes('NO 1 ENG CHIP'), (r * 100).toFixed(0) + ' %');
  const f = hoverer(7); f.hp.eng2 = 0.3; f.dmg.ignite(1); const ev = run(f, 3);
  check('fire: no 2 burning, the engine eaten', f.dmg.fire[1] === 1 && f.hp.eng2 < 0.3, f.hp.eng2.toFixed(2));
  const msg = f.dmg.extinguish(); run(f, 1);
  check('O: a bottle, the engine shut down (ECL off)', f.dmg.bottles === 1 && f.sys.ecl[1] === 0, msg);
  if (f.dmg.fire[1]) f.dmg.extinguish();
  check('fire out with one or two bottles (seeded)', !f.dmg.fire[1], `bottles left ${f.dmg.bottles}`); void ev;
  const g = hoverer(8); g.dmg.ignite(0); run(g, 75); check('fire left 75 s: the airframe (cabin) burning', g.hp.cabin < 1 && g.hp.eng1 === 0, `cabin ${g.hp.cabin.toFixed(2)}`);
}
// ---- 4. the sync shaft
{
  const P = hoverer(); P.hp.sync = 0; run(P, 1);
  check('sync shaft failed with the rotors turning: the aircraft is lost', !P.alive && /SYNC SHAFT/.test(P.dead), P.dead);
  let lost = 0; for (let i = 0; i < 8; i++) { const Q = hoverer(20 + i); Q.hp.sync = 0.05; run(Q, 60); if (!Q.alive && /SYNC/.test(Q.dead)) lost++; }
  check('sync shaft at 5 %: lets go under torque within a minute (most runs)', lost >= 4, `${lost}/8`);
  const R = hoverer(); R.hp.sync = 0.5; run(R, 30); check('sync shaft at 50 %: holds (vibration only)', R.alive && R.hp.sync === 0.5);
}
// ---- 5. transmissions running dry
{
  const P = hoverer(); P.hp.axmsn = 0.3; run(P, 5); check('aft xmsn at 30 %: XMSN OIL HOT + AFT XMSN CHIP', P.sys.cautions.includes('XMSN OIL HOT') && P.sys.cautions.includes('AFT XMSN CHIP'));
  const ev = run(P, 100); check('aft xmsn at 30 %: seizes within ~100 s if she is not landed', ev.some(e => e.e === 'seized') || P.hp.axmsn === 0, P.hp.axmsn.toFixed(3));
}
// ---- 6. hydraulics and AFCS
{
  const a = hoverer(); a.hp.hyd = 0; run(a, 1);
  check('No 1 boost gone: NO 1 HYD PRESS only, AFCS and SAS still on', a.sys.cautions.includes('NO 1 HYD PRESS') && !a.sys.cautions.includes('NO 2 HYD PRESS') && !a.sys.cautions.includes('SAS OFF'));
  const b = hoverer(); b.hp.hyd = 0; b.hp.hyd2 = 0; run(b, 1);
  check('both boost systems gone: NO 1 + NO 2 HYD PRESS, SAS OFF', b.sys.cautions.includes('NO 2 HYD PRESS') && b.sys.cautions.includes('SAS OFF'));
  const c = hoverer(); c.hp.util = 0.1; run(c, 1); check('utility at 10 %: UTIL HYD PRESS', c.sys.cautions.includes('UTIL HYD PRESS'), c.sys.utilPsi);
  const d = hoverer(); d.hp.afcs = 0.3; const ev = run(d, 1); check('AFCS at 30 %: AFCS off, AFCS OFF caption, will not re-engage', !d.sys.afcs && d.sys.cautions.includes('AFCS OFF') && ev.some(e => e.e === 'afcsFail'));
  d.sys.afcs = true; run(d, 0.1); check('AFCS at 30 %: re-engaging drops it again', !d.sys.afcs);
}
// ---- 7. repair
{
  const P = hoverer(); for (const p of CH46_DMG_PARTS) P.hp[p.id] = 0.4; P.dmg.ignite(0); P.dmg.extinguish();
  for (let t = 0; t < 4; t += 0.1) P.repair(0.1);
  check('ground crew: every part back, fires out, bottles refilled', !P.damaged() && !P.dmg.damaged(), `bottles ${P.dmg.bottles}`);
}
console.log(`\n${pass} pass, ${fail} fail`);
process.exit(fail ? 1 : 0);
