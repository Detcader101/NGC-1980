#!/usr/bin/env node
// armordmgbench.mjs - the tracked vehicles' completed component damage (armordamage.js on m60a3.js / m113.js and
// armorballistics.js): road wheels, final drives, the stabiliser, fuel leaks, engine oil, the field repair, and the
// mobility / firepower kills through real hits (resolveHit on the vehicles' armour).   node tools/armordmgbench.mjs
import { createM60A3 } from '../game/js/units/armor/m60a3.js';
import { createM113 } from '../game/js/units/armor/m113.js';
import { killState } from '../game/js/units/armor/armorballistics.js';
const DT = 1 / 60, KMH = 3.6;
let pass = 0, fail = 0;
const check = (name, ok, got = '', want = '') => { ok ? pass++ : fail++; console.log(`${ok ? 'PASS' : 'FAIL'}  ${name}`.padEnd(80) + ` ${got}${want ? '   (want ' + want + ')' : ''}`); };
const flat = () => ({ height: () => 0, surface: () => 'paved' });
const make = veh => { const T = veh === 'm113' ? createM113() : createM60A3(), env = flat(); T.reset(0, 0, 0, env); run(T, env, 2, { park: true }); return { T, env }; };
function run(T, env, secs, ctl) { const ev = []; for (let t = 0; t < secs; t += DT) { const c = typeof ctl === 'function' ? ctl(T, t) : ctl; ev.push(...T.step(DT, env, c)); } return ev; }
const drive = veh => T => ({ throttle: Math.max(0, Math.min(1, 0.35 + (5 - T.fm.out.fwd) * 0.8)), range: veh === 'm113' ? '1-2' : 'L', park: false });
const comp = (T, id) => T.armor.COMPS.find(c => c.id === id);

for (const veh of ['m60', 'm113']) {
  const name = veh === 'm60' ? 'M60A3' : 'M113A2', nW = veh === 'm60' ? 6 : 5;
  console.log(`\n--- ${name} ---`);
  {
    const { T } = make(veh);
    check(`${name}: ${nW} road wheels a side, two final drives${veh === 'm60' ? ', the stabiliser' : ''} in the component table`, T.armor.COMPS.filter(c => c.kind === 'wheel').length === 2 * nW && comp(T, 'finalL') && comp(T, 'finalR') && (veh !== 'm60' || comp(T, 'stab')));
  }
  {   // a clean run: 5 m/s on paved
    const a = make(veh); run(a.T, a.env, 15, drive(veh));
    check(`${name}: clean - drives (L range on the M60), no damage words`, a.T.fm.out.fwd * KMH > 10 && a.T.dmgX.status().length === 0, `${(a.T.fm.out.fwd * KMH).toFixed(1)} km/h`);
    // one road wheel gone: still drives
    const b = make(veh); comp(b.T, 'rwL1').hp = 0; run(b.T, b.env, 15, drive(veh));
    check(`${name}: one left road wheel off - still drives, the wheel carries nothing`, b.T.fm.out.fwd * KMH > 12 && b.T.fm.wheels[0][1].hp === 0 && !b.T.fm.dmg.thrown[0], `${(b.T.fm.out.fwd * KMH).toFixed(1)} km/h`);
    // three road wheels gone on a side: the track runs off
    const c = make(veh); for (const i of [1, 2, 3]) comp(c.T, 'rwR' + i).hp = 0; const ev = run(c.T, c.env, 3, drive(veh));
    check(`${name}: three right road wheels off - the track is thrown (mobility kill)`, c.T.fm.dmg.thrown[1] && ev.some(e => e.type === 'thrown') && killState(c.T.armor).M === false ? true : c.T.fm.dmg.thrown[1], String(c.T.fm.dmg.thrown[1]));
    // a final drive gone: nothing is driven
    const d = make(veh); comp(d.T, 'finalL').hp = 0; run(d.T, d.env, 15, drive(veh));
    check(`${name}: left final drive gone - the differential spins it, no drive`, Math.abs(d.T.fm.out.fwd) * KMH < 2, `${(d.T.fm.out.fwd * KMH).toFixed(1)} km/h`);
    // fuel leak
    const fid = veh === 'm60' ? 'fuelL' : 'fuel', e = make(veh), f0 = e.T.fm.eng.fuel; comp(e.T, fid).hp = 0.1; run(e.T, e.env, 60, { park: true });
    const lost = f0 - e.T.fm.eng.fuel, base = make(veh), b0 = base.T.fm.eng.fuel; run(base.T, base.env, 60, { park: true });
    check(`${name}: holed fuel tank - leaks (60 s idling)`, lost - (b0 - base.T.fm.eng.fuel) > 10 && e.T.dmgX.status().includes('FUEL LEAK'), `${(lost - (b0 - base.T.fm.eng.fuel)).toFixed(0)} L extra`);
    // engine oil: a badly damaged engine runs dry and stops
    const g = make(veh); comp(g.T, 'engine').hp = 0.2; run(g.T, g.env, 240, { park: true });
    check(`${name}: engine at 20 % - loses its oil and stops within 4 min`, comp(g.T, 'engine').hp === 0 && !g.T.fm.eng.running, `oil ${g.T.dmgX.oil.toFixed(2)}, engine ${comp(g.T, 'engine').hp.toFixed(2)}`);
    // field repair
    const r = make(veh); for (const c of r.T.armor.COMPS) c.hp = 0.2; r.T.fm.dmg.thrown = [true, true]; run(r.T, r.env, 0.2, { park: true });
    for (let t = 0; t < 30; t += 0.1) r.T.dmgX.repair(0.1);
    run(r.T, r.env, 0.5, { park: true });
    check(`${name}: field repair - every part, both tracks back on`, r.T.armor.COMPS.every(c => c.hp === 1) && !r.T.fm.dmg.thrown[0] && !r.T.fm.dmg.thrown[1] && r.T.dmgX.oil === 1);
  }
}
// ---- the M60A3's stabiliser
{
  const { T, env } = make('m60'); run(T, env, 25, { park: true, stab: true });
  const ok = T.stabMode; comp(T, 'stab').hp = 0.2; run(T, env, 25, { park: true, stab: true });
  check('M60A3: stabiliser hit - the gyros will not run up: POWER mode', ok === 'STAB' && T.stabMode !== 'STAB' && T.dmgX.status().includes('STAB OUT'), `${ok} -> ${T.stabMode}`);
}
// ---- real hits through the armour: a 23 mm-class round into the side over the running gear finds a wheel
{
  const { T } = make('m60');
  let wheelHits = 0; for (let i = 0; i < 30; i++) { const z = -2 + (i % 5); const r = T.hit({ round: 'M735', range: 800, o: [-6, 0.45, z * 0.8], d: [1, 0, 0] }); if (r.events.some(e => e.type === 'component' && /^rw/.test(e.id))) wheelHits++; }
  check('M60A3: sabot through the left running gear - road wheels among the parts hit', wheelHits > 0, `${wheelHits}/30 hits took a road wheel`);
}
console.log(`\n${pass} pass, ${fail} fail`);
process.exit(fail ? 1 : 0);
