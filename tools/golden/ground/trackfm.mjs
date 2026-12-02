#!/usr/bin/env node
// Golden traces for the tracked-vehicle dynamics: game/js/units/armor/trackfm.js. Rust side:
// native/crates/ngc-ground/src/armor/trackfm.rs, test tests/trackfm_golden.rs.
//
//   node tools/golden/ground/trackfm.mjs
//
// The model is stepped, so each record is ONE frame (sim.step(dt, env), 4 substeps at 1/240 s) from a recorded JS
// state: `before` is what a step reads (including the closure's event clock, knocked-down obstacles and last obstacle
// list, through _support/armor.mjs), `after` everything it writes, and the events. The runs are tools/tankbench.mjs's,
// shortened, driven through the M60A3 and M113A2 vehicles (m60a3.js / m113.js set the sim's controls and the gun
// muzzle probe each frame): static ride, road runs in every range, reverse, the 60 % and 85 % ramps, the 30 % side
// slope parked and driven, steps and trenches either side of the ratings, the pivot turn, the controlled
// differential's turning circle, part steer at speed, grass / sand / mud / bog, the 1.2 / 1.6 m fords, the M113
// swimming with and without its vane and pumps, the test ground's bumps with the turret driven, recoil, drops onto
// the ground, a reset after flooding, a reset at speed in an automatic range, troops dismounting, and a tree knocked
// down by a host that returns copies. Plus corners: a thrown track, damaged engine / transmission / brakes / steering,
// dead road wheels, other frame times and substeps, dt <= 0.
import { writeGolden, report } from '../lib.mjs';
import { TF, M60, M113, envOf, inputs, full, negz } from './_support/armor.mjs';

const DT = 1 / 60, KMH = 3.6;
const cases = [];

function rec(V, name, veh, { every = 30, first = 2, cap = 24 } = {}) {
  const S = V.fm, c = { name, input: { veh, substep: S.h }, steps: [] }; cases.push(c);
  const step = S.step.bind(S); let f = 0;
  V.__phase = (e, more = 0) => { every = e; f = 0; cap += more; };
  S.step = (dt, env) => {
    const want = (f < first || f % every === 0) && c.steps.length < cap;
    const before = inputs(S);
    const ret = step(dt, env);
    if ((want || ret.length) && c.steps.length < cap + 8) {
      const r = { dt, env: JSON.parse(JSON.stringify(env.desc)), before, after: full(S), events: ret.map(e => ({ ...e })) };
      r.negz = negz({ before: r.before }); c.steps.push(r);
    }
    f++; return ret;
  };
  return V;
}
const make = (veh, name, r, opt) => rec(veh === 'm113' ? M113.createM113(opt) : M60.createM60A3(opt), name, veh, r);
function run(T, env, secs, ctl, each) {
  for (let t = 0; t < secs; t += DT) { const c = typeof ctl === 'function' ? ctl(T, t) : ctl; const ev = T.step(c.dt ?? DT, env, c); if (each && each(T, t, ev) === false) return t; }
  return secs;
}
const LOW = { m60: 'L', m113: '1' };
function speedHold(target, veh, steer = 0) {
  let range = LOW[veh];
  return T => {
    const v = T.fm.out.fwd, e = target - v;
    if (veh === 'm60' && range === 'L' && v * KMH > 11 && target * KMH > 13) range = 'H';
    if (veh === 'm113') range = target * KMH > 20 ? '1-3' : '1-2';
    return { throttle: Math.max(0, Math.min(1, 0.35 + e * 0.8)), brake: e < -1.5 ? 0.4 : 0, range, steer, park: false };
  };
}
const flat = (surface = 'paved') => envOf({ kind: 'flat', surface });

for (const veh of ['m60', 'm113']) {
  { const T = make(veh, `${veh}/static`, { every: 40, cap: 6 }), env = flat('paved'); T.reset(0, 0, 0, env); run(T, env, 3, { park: true }); }
  { // road: full throttle through the ranges, then the 30 km/h hold on dirt, reverse
    const T = make(veh, `${veh}/road`, { every: 200, cap: 26 }), env = flat('paved'); T.reset(0, 0, 0, env); run(T, env, 2, { park: true });
    let range = LOW[veh];
    run(T, env, 60, (T, t) => { const v = T.fm.out.fwd * KMH; if (veh === 'm60' && v > 11) range = 'H'; if (veh === 'm113') range = '1-3'; return { throttle: 1, range, park: false }; });
    const T2 = make(veh, `${veh}/hold30`, { every: 300, cap: 14 }), env2 = flat('dirt'); T2.reset(0, 0, 0, env2); run(T2, env2, 2, { park: true }); run(T2, env2, 60, speedHold(30 / KMH, veh));
    const T3 = make(veh, `${veh}/reverse`, { every: 100, cap: 14 }), env3 = flat('paved'); T3.reset(0, 0, 0, env3); run(T3, env3, 2, { park: true }); run(T3, env3, 20, { throttle: 1, range: 'R', park: false });
  }
  { // ramps, side slope, steps, trenches
    for (const g of [60, 85]) { const env = envOf({ kind: 'ramp', grade: g / 100, z0: -6, surface: 'paved' }), T = make(veh, `${veh}/ramp${g}`, { every: 150, cap: 16 }); T.reset(0, 0, 0, env); run(T, env, 2, { park: true }); run(T, env, 25, { throttle: 1, range: LOW[veh], park: false }); }
    const envS = envOf({ kind: 'sideslope', grade: 0.3, surface: 'dirt' }), T = make(veh, `${veh}/sideslope`, { every: 150, cap: 20 }); T.reset(0, 0, 0, envS); run(T, envS, 2, { park: true }); run(T, envS, 10, { park: true }); run(T, envS, 15, speedHold(10 / KMH, veh));
    for (const h of veh === 'm60' ? [0.91, 1.2] : [0.61, 0.85]) { const env = envOf({ kind: 'step', h, z0: -8, surface: 'dirt' }), T = make(veh, `${veh}/step${h}`, { every: 60, cap: 30 }); T.reset(0, 0, 0, env); run(T, env, 2, { park: true }); run(T, env, 30, speedHold(0.9, veh)); }
    for (const w of veh === 'm60' ? [2.59, 4.2] : [1.68, 3.0]) { const env = envOf({ kind: 'trench', w, z0: -8, d: 2.5, surface: 'dirt' }), T = make(veh, `${veh}/trench${w}`, { every: 60, cap: 30 }); T.reset(0, 0, 0, env); run(T, env, 2, { park: true }); run(T, env, 30, speedHold(1.0, veh)); }
  }
  { // steering
    const env = flat('dirt'), T = make(veh, `${veh}/steer-neutral`, { every: 60, cap: 14 }); T.reset(0, 0, 0, env); run(T, env, 2, { park: true }); run(T, env, 10, { throttle: 1, steer: 1, range: 'N', park: false });
    if (veh === 'm113') { const T2 = make(veh, `${veh}/turn-circle`, { every: 80, cap: 12 }); T2.reset(0, 0, 0, env); run(T2, env, 2, { park: true }); run(T2, env, 15, { throttle: 0.7, steer: 1, range: '1', park: false }); }
    const vs = veh === 'm60' ? 40 : 50, st = veh === 'm60' ? 0.5 : 0.25;
    const T3 = make(veh, `${veh}/part-steer`, { every: 200, cap: 20 }); T3.reset(0, 0, 0, env); run(T3, env, 2, { park: true }); run(T3, env, 40, speedHold(vs / KMH, veh));
    T3.__phase(40); run(T3, env, 6, T => ({ ...speedHold(vs / KMH, veh)(T), range: veh === 'm60' ? 'H' : '1-3', steer: st }));
    const T4 = make(veh, `${veh}/hard-turn-fast`, { every: 30, cap: 26 }); T4.reset(0, 0, 0, flat('paved'), { speed: 15, range: veh === 'm60' ? 'H' : '1-3' }); run(T4, flat('paved'), 8, { throttle: 1, steer: -1, range: veh === 'm60' ? 'H' : '1-3', park: false });
  }
  for (const s of ['grass', 'sand', 'mud', 'bog']) {   // soft ground
    const T = make(veh, `${veh}/soft-${s}`, { every: 400, cap: 10 }), env = flat(s); T.reset(0, 0, 0, env); run(T, env, 2, { park: true });
    run(T, env, 40, (T, t) => ({ throttle: 1, range: veh === 'm60' ? (T.fm.out.fwd * KMH > 11 ? 'H' : 'L') : '1-3', park: false }));
  }
}
{ // water: the M60's fords, the M113 swimming (prepared and not)
  for (const d of [1.2, 1.6]) { const env = envOf({ kind: 'ford', d, surface: 'sand', water: 0 }), T = make('m60', `m60/ford${d}`, { every: 300, cap: 26 }); T.reset(0, 0, 0, env); run(T, env, 2, { park: true }); run(T, env, 70, speedHold(1.5, 'm60')); }
  const lake = envOf({ kind: 'lake', surface: 'sand', water: 0 });
  const T = make('m113', 'm113/swim', { every: 300, cap: 30 }); T.reset(0, 0, 0, lake, { vane: true, pumps: true }); T.step(DT, lake, { vane: true, pumps: true });
  run(T, lake, 90, (T, t) => ({ throttle: T.fm.water.afloat ? 1 : 0.35, range: T.fm.water.afloat ? '1-2' : '1', park: false, vane: true, pumps: true }));
  const T2 = make('m113', 'm113/swamp', { every: 300, cap: 30 }); T2.reset(0, 0, 0, lake); run(T2, lake, 90, { throttle: 0.35, range: '1', park: false });
}
{ // the test ground: the bump course with the turret and stabiliser, the gun firing (recoil), a tree, the ford
  const env = envOf({ kind: 'testground' });
  const T = make('m60', 'm60/bumps-stab', { every: 120, cap: 20 }); T.reset(150, 100, 0, env); run(T, env, 2, { park: true, stab: true });
  run(T, env, 25, (T, t) => ({ ...speedHold(25 / KMH, 'm60')(T), stab: true, trav: Math.sin(t), elev: Math.cos(t * 0.7) }));
  const G = make('m60', 'm60/firing', { every: 60, cap: 20 }); G.reset(0, 40, 0, env); run(G, env, 30, { fire: true, park: true, trav: 0.3 });
  const W = make('m60', 'm60/trees', { every: 60, cap: 24 }); W.reset(-175, 100, 0, env); run(W, env, 25, speedHold(3, 'm60'));
  const F = make('m113', 'm113/testground-ford', { every: 200, cap: 20 }); F.reset(-60, 0, Math.PI / 2, env); run(F, env, 40, speedHold(2, 'm113'));
}
{ // hygiene: flood, reset, a puddle; drops; a reset at speed in 1-3 and troops dismounting; a tree from a host returning copies; dry water
  const deep = envOf({ kind: 'deep', d: -2, surface: 'dirt', water: 0 }), puddle = envOf({ kind: 'deep', d: -0.3, surface: 'dirt', water: 0 });
  const T = make('m60', 'm60/flood-reset', { every: 120, cap: 26 }); T.reset(0, 0, 0, deep); run(T, deep, 25, speedHold(1.5, 'm60')); T.reset(0, 0, 0, puddle); run(T, puddle, 15, speedHold(1.5, 'm60'));
  const env = flat('dirt'), D = make('m60', 'm60/drops', { every: 15, cap: 30 }); for (let k = 0; k < 2; k++) { D.reset(0, 0, 0, env, { drop: 1.5 }); run(D, env, 2, { park: true }); }
  const V = make('m113', 'm113/speed-reset-troops', { every: 60, cap: 30 }); V.reset(0, 0, 0, flat('paved'), { speed: 10, range: '1-3' }); run(V, flat('paved'), 1, { throttle: 0.5, range: '1-3', park: false });
  run(V, flat('paved'), 12, { ramp: true, park: true, throttle: 0 }); run(V, flat('paved'), 0.2, { dismount: 'all', park: true }); run(V, flat('paved'), 0.2, { park: true });
  const tree = { kind: 'cyl', x: 0, z: -12, r: 0.25, top: 9, id: 'oak', breakN: 2e5 }, tenv = envOf({ kind: 'flat', surface: 'dirt', tree });
  const K = make('m60', 'm60/knockdown', { every: 30, cap: 30 }); K.reset(0, 0, 0, tenv); run(K, tenv, 15, speedHold(2.5, 'm60'));
  for (const w of ['null', 'undef']) { const e = envOf({ kind: 'flat', surface: null, water: w }), M = make('m113', `m113/water-${w}`, { every: 20, cap: 4 }); M.reset(0, 0, 0, e); run(M, e, 1, { park: true }); }
}
{ // corners: a thrown track, damage, other frame times and substeps, dt <= 0
  const env = flat('dirt'), T = make('m60', 'm60/damaged', { every: 30, cap: 30 }); T.reset(0, 0, 0, env); run(T, env, 1, { park: true });
  T.fm.dmg.thrown[0] = true; T.fm.dmg.steer = 0.4; T.fm.dmg.brakes = 0.5; T.fm.wheels[1][2].hp = 0; T.fm.wheels[1][3].hp = 0.5;
  T.armor.COMPS.find(c => c.id === 'transmission').hp = 0.3; T.armor.COMPS.find(c => c.id === 'engine').hp = 0.6;
  run(T, env, 10, (T, t) => ({ throttle: 1, range: t < 5 ? 'L' : 'H', steer: Math.sin(t), brake: t > 8 ? 1 : 0, park: false }));
  const U = make('m113', 'm113/frames', { every: 7, cap: 30 }, { substep: 1 / 180 }); U.reset(0, 0, 0, flat('rock')); run(U, flat('rock'), 6, (T, t) => ({ throttle: 0.8, range: '1-3', park: false, steer: t > 3 ? -0.5 : 0, dt: [1 / 60, 1 / 30, 1 / 144, 0.25, 0, -1][Math.floor(t * 10) % 6] }));
  const P = make('m60', 'm60/engine-off', { every: 20, cap: 20 }); P.reset(0, 0, 0, flat('snow'), { running: false }); run(P, flat('snow'), 5, (T, t) => ({ starter: t < 4, park: true, fuelOn: true }));
  run(P, flat('snow'), 3, { fuelOn: false, park: false, throttle: 1, range: 'L' });
}

let n = 0; for (const c of cases) n += c.steps.length;
console.error(`trackfm: ${cases.length} runs, ${n} records`);
report(writeGolden('ground/trackfm.json', { module: 'game/js/units/armor/trackfm.js', cases }));
