#!/usr/bin/env node
// Golden traces for the wheeled vehicle dynamics: game/js/units/wheeled/vehiclefm.js (+ the vehicledamage.js hooks it
// calls). Rust side: native/crates/ngc-ground/src/wheeled/vehiclefm.rs, test tests/vehiclefm_golden.rs.
//
//   node tools/golden/ground/vehiclefm.mjs
//
// The model is stepped, so each record is ONE frame step (S.step(dt, ctl, env)) from a recorded JS state: `before` is
// what a step reads (including the closure's clutch impulse, substep and probe count and the ground-query objects'
// leftover mu, through _support/wheeled.mjs), `after` everything it writes, with the events and the dice drawn in it.
// The runs are tools/wheeledbench.mjs's, shortened, for all six vehicles (static ride, full-throttle runs, braking,
// J-turns and fishhooks, the sideways trip, grades, the tilt table, fords with hydrolock and drowned ignitions,
// starting and stalling, mud and the sprag, split mu, the bogie on a ledge, an 18 in step, damage, the lumpy terrain
// at every level of detail, the dev ground's bump course) plus corners the bench does not reach: walls (impacts,
// crashes into the damage model), a moving deck, wind, a rollover onto the hull points, gear grinds, reverse, the
// handbrake, an empty tank, other frame times. The sim's API calls (reset, placeOnGround, setLoad, launch, impulse,
// transport, setLod) are recorded as ops on the same state.
import { writeGolden, report } from '../lib.mjs';
import { FM, TY, DR, DM, IX, SPECS, M151, M35, CIV, recordDice, envOf, flat, inputs, full, negz, ctlOf } from './_support/wheeled.mjs';

const { SURF } = TY;
const dice = recordDice(0x5eed);
const G = 9.81, DT = 1 / 60, D2R = Math.PI / 180;
const cases = [];
const ID = s => Object.keys(SPECS).find(k => SPECS[k] === s);

// ------------------------------------------------------------------------------------------------ recorder
function rec(S, name, { every = 30, first = 2, cap = 30 } = {}) {
  const c = { name, input: { spec: S.spec.id }, steps: [] }; cases.push(c);
  const step = S.step.bind(S); let f = 0;
  S.__phase = (e, more = 0) => { every = e; f = 0; cap += more; };
  S.step = (dt, ctl, env) => {
    const before = inputs(S); before.heading = S.heading; const k = ctlOf(ctl), d = JSON.parse(JSON.stringify(env.desc)); dice.take();
    const ret = step(dt, ctl, env); const draws = dice.take();
    if ((f < first || f % every === 0 || ret.length || draws.length) && c.steps.length < cap) {
      const r = { dt, ctl: k, env: d, before, after: full(S), events: ret.map(e => JSON.parse(JSON.stringify(e))), draws };
      r.negz = negz({ ctl: r.ctl, before: r.before }); c.steps.push(r);
    }
    f++; return ret;
  };
  S.__op = (op, args, fn) => {   // an API call on the current state
    const before = full(S); dice.take(); fn(); dice.take();
    const r = { op, args, before, after: full(S) }; r.negz = negz({ before: r.before }); c.steps.push(r);
  };
  return S;
}
function make(spec, name, o = {}, r = {}) {
  const S = rec(FM.createVehicleSim(spec, o.sim || {}), name, r), D = DR.createDriver(spec, o.mode || 'auto');
  S.reset(o.pos || [0, 0, 0], o.yaw || 0, { running: o.running !== false, fwd: o.fwd, gear: o.gear });
  if (o.load) S.setLoad(o.load);
  if (o.dmg) S.dmg = DM.createDamage(spec, S);
  if (o.lod) S.setLod(o.lod);
  D.reset(S);
  return { S, D, env: o.env || flat() };
}
function run(V, t, input, probe) {
  const { S, D, env } = V;
  for (let k = 0, n = Math.round(t / DT); k < n; k++) {
    const inp = typeof input === 'function' ? input(S, k * DT) : input;
    const c = inp.raw ? inp.raw : D.update(S, inp, DT);
    if (inp.range) c.range = inp.range; if (inp.fwd !== undefined) c.fwd = inp.fwd; if (inp.lock !== undefined) c.lock = inp.lock;
    S.step(inp.dt ?? DT, c, env);
    if (probe && probe(S, (k + 1) * DT) === false) break;
  }
  return S;
}
const ALL = [M151, M35, CIV.LANDROVER, CIV.HILUX, CIV.BEETLE, CIV.LADA];

// ------------------------------------------------------------------------------------------------ the bench's runs
for (const spec of ALL) {   // static ride, then full throttle with automatic shifts
  const id = ID(spec);
  const v = make(spec, `${id}/settle`, {}, { every: 45, first: 3, cap: 6 }); run(v, 3, {});
  const a = make(spec, `${id}/full-throttle`, {}, { every: 240, first: 2, cap: 26 }); run(a, 1, { brake: 0 }); run(a, 60, { throttle: 1 });
}
function preSpin(S, v0, gear) {   // the bench's stopDist / manoeuvre set-up: body and shafts at speed
  S.vel[2] = -v0 / 3.6; for (const W of S.wheels) S.solver.w[4 + W.i] = v0 / 3.6 / W.r;
  const ar = S.spec.axles.find(a => a.driven === 'R'); S.solver.w[2] = ar.final * v0 / 3.6 / S.wheels[ar.wheels[0]].r; S.solver.w[1] = S.solver.w[2] * S.spec.transfer.high;
  const af = S.spec.axles.find(a => a.driven === 'F'); if (af) S.solver.w[3] = af.final * v0 / 3.6 / S.wheels[af.wheels[0]].r;
  if (gear) { S.solver.w[0] = S.solver.w[1] * S.spec.gearbox.ratios[gear - 1]; S.gear = gear; }
}
for (const [spec, v0] of [[M151, 80], [M35, 32], [CIV.LADA, 80], [CIV.BEETLE, 60]]) {   // braking
  const v = make(spec, `${ID(spec)}/brake-${v0}`, {}, { every: 25, cap: 18 }); run(v, 0.5, { brake: 0 }); preSpin(v.S, v0, 0);
  run(v, 8, { raw: { throttle: 0, brake: 1, clutch: 1, gear: 0, steer: 0, ignition: true } }, S => Math.abs(S.speed) > 0.05);
}
const jturn = lock => t => Math.min(1, t / 0.3) * lock;
const fish = lock => t => t < 0.35 ? t / 0.35 * lock : t < 0.85 ? lock - (t - 0.35) / 0.25 * lock : -lock;
for (const [spec, v0, fn, surf, nm] of [[M151, 60, jturn(1), SURF.tarmac, 'jturn'], [M151, 90, fish(1), SURF.tarmac, 'fishhook'], [M151, 40, jturn(1), SURF.grass, 'jturn-grass'],
  [CIV.BEETLE, 70, fish(1), SURF.tarmac, 'fishhook'], [M35, 50, jturn(-1), SURF.dirt, 'jturn'], [CIV.LANDROVER, 45, jturn(1), SURF.grass, 'jturn-grass']]) {
  const v = make(spec, `${ID(spec)}/${nm}-${v0}`, { env: flat(surf) }, { every: 12, cap: 24 }); run(v, 0.5, { brake: 0 });
  const gear = Math.min(spec.gearbox.ratios.length, v0 > 60 ? 4 : 3); preSpin(v.S, v0, gear);
  run(v, 4, (S, tt) => ({ raw: { throttle: tt < 0.2 ? 0.3 : 0, brake: 0, clutch: 0, gear, steer: fn(tt), ignition: true } }));
}
for (const [spec, surf, v0] of [[M151, SURF.grass, 35], [CIV.LANDROVER, SURF.sand, 20], [CIV.LADA, SURF.dirt, 40], [M35, SURF.mud, 15]]) {   // sliding sideways off the tarmac: tripped
  const v = make(spec, `${ID(spec)}/side-trip-${v0}`, { env: envOf({ kind: 'split', axis: 'x', at: 0.5, a: SURF.tarmac, b: surf, g: G }), pos: [-3, 0, 0] }, { every: 8, cap: 34 });
  run(v, 0.5, { raw: { gear: 0, clutch: 0 } }); v.S.vel[0] = v0 / 3.6;
  run(v, 4, { raw: { gear: 0, clutch: 1, brake: 0.3 } });
}
for (const [spec, g, load] of [[M151, 0.6, null], [M35, 0.6, [{ kg: M35.payload.xc, at: M35.cargoAt, size: [2, 0.6, 3.5] }]], [CIV.LANDROVER, 0.45, null], [M151, 1.0, null]]) {   // grades
  const zF = Math.min(...spec.wheels.map(w => w.z));
  const v = make(spec, `${ID(spec)}/grade-${g}`, { env: envOf({ kind: 'grade', grade: g, surf: SURF.tarmac, z0: -1.5, g: G }), load, fwd: true, pos: [0, 0, -1.5 - zF + 0.45] }, { every: 60, cap: 22 });
  run(v, 0.5, { brake: 0 }); run(v, 20, { throttle: 1, range: spec.transfer.low ? 'L' : 'H', fwd: true });
}
{ // tilt table (mu 2 on the deck surface), the M35 loaded
  for (const [spec, load] of [[M151, null], [M35, [{ kg: M35.payload.xc, at: [0, 2.0, 1.75], size: [2, 1.2, 3.5] }]]]) {
    const d = { kind: 'tilt', th: 0, surf: SURF.deck, mu: 2, g: G }, env = envOf(d);
    const v = make(spec, `${ID(spec)}/tilt-table`, { env, running: false, load }, { every: 60, cap: 30 });
    const raw = { raw: { handbrake: 1, brake: 1, gear: 1, clutch: 0 } }; run(v, 1, raw);
    for (let th = 0; th <= 50; th += 2) { d.th = th * D2R; run(v, 0.2, raw); }
  }
}
for (const [spec, depth, kit] of [[M151, 0.53, false], [M151, 1.1, false], [M35, 1.77, false], [M35, 1.74, true], [CIV.BEETLE, 0.6, false], [CIV.HILUX, 0.5, false]]) {   // fords
  const env = envOf({ kind: 'pond', depth, z0: -12, surf: SURF.dirt, g: G });
  const v = make(spec, `${ID(spec)}/ford-${depth}${kit ? '-kit' : ''}`, { env, dmg: true }, { every: 50, cap: 40 }); run(v, 0.5, { brake: 0 });
  run(v, 30, S => ({ throttle: S.kmh < 6 ? 0.45 : 0.1, kit, range: spec.transfer.low ? 'L' : 'H', fwd: true }), S => S.pos[2] > -30);
}
for (const spec of [M151, M35, CIV.LADA]) {   // start, idle, stall
  const v = make(spec, `${ID(spec)}/start`, { running: false }, { every: 15, cap: 30 });
  run(v, 4, { raw: { starter: true, ignition: true, gear: 0, clutch: 0, throttle: 0 } }, S => !S.eng.running);
  run(v, 3, { raw: { starter: false, ignition: true, gear: 0, clutch: 0, throttle: 0 } });
  const s = make(spec, `${ID(spec)}/stall`, { mode: 'manual' }, { every: 10, cap: 24 }); run(s, 0.3, { brake: 0 });
  run(s, 3, (S, t) => ({ throttle: 0.2, clutch: t < 0.5 ? 1 : 0, gear: spec.gearbox.ratios.length }));
}
{ // soft ground and the drivetrain: 2WD vs 4WD in mud, the sprag, split mu, the bogie on a ledge, the 18 in step
  for (const fwd of [false, true]) { const v = make(M151, `m151/mud-${fwd ? '4wd' : '2wd'}`, { env: envOf({ kind: 'grade', grade: 0.12, surf: SURF.mud, z0: -1.5, g: G }) }, { every: 90, cap: 18 }); run(v, 0.5, { brake: 0 }); run(v, 20, { throttle: 0.8, fwd }); }
  const sp = make(M35, 'm35/sprag', { env: envOf({ kind: 'split', axis: 'z', at: 0.3, a: SURF.tarmac, b: SURF.mud, g: G }) }, { every: 15, cap: 20 }); run(sp, 0.5, { brake: 0 }); run(sp, 3, { throttle: 1 });
  const sp2 = make(M35, 'm35/sprag-overrun', {}, { every: 150, cap: 16 }); run(sp2, 0.5, { brake: 0 }); run(sp2, 30, S => ({ throttle: S.kmh < 40 ? 0.5 : 0.25 })); run(sp2, 3, S => ({ throttle: S.kmh < 40 ? 0.35 : 0.2 }));
  const sm = make(CIV.LADA, 'lada/split-mu', { env: envOf({ kind: 'split', axis: 'x', at: 0, a: SURF.tarmac, b: SURF.mud, g: G }) }, { every: 15, cap: 16 }); run(sm, 0.5, { brake: 0 }); run(sm, 3, { throttle: 1 });
  const lg = make(M35, 'm35/ledge', { env: envOf({ kind: 'ledge', g: G }) }, { every: 60, cap: 28 }); run(lg, 0.5, { brake: 0 }); run(lg, 18, S => ({ throttle: S.kmh < 4 ? 1 : 0.3, range: 'L' }), S => S.pos[2] > -9);
  const st = make(M35, 'm35/step', { env: envOf({ kind: 'step', g: G }), pos: [0, 0, -3.0 + 1.955 + 0.6] }, { every: 60, cap: 28 }); run(st, 0.5, { brake: 0 }); run(st, 25, { throttle: 1, range: 'L' }, S => S.pos[2] > -9);
  const lk = make(CIV.HILUX, 'hilux/4wd-low-lock', { env: envOf({ kind: 'grade', grade: 0.3, surf: SURF.sand, z0: -1.5, g: G }) }, { every: 60, cap: 14 }); run(lk, 0.5, { brake: 0 }); run(lk, 10, { throttle: 1, range: 'L', fwd: true, lock: true });
}
{ // damage: a flat that pulls, a drained radiator, a fuel-tank burst and fire, crashes into a wall
  const v = make(M151, 'm151/flat-pull', { dmg: true }, { every: 30, cap: 22 }); run(v, 0.5, { brake: 0 }); run(v, 8, S => ({ throttle: S.kmh < 50 ? 0.7 : 0.25 }));
  v.S.dmg.puncture(1, 1); v.S.__phase(15); run(v, 3, { throttle: 0.25 });
  const d = make(M151, 'm151/radiator-drained', { dmg: true }, { every: 600, cap: 40 }); run(d, 0.3, { brake: 0 }); d.S.dmg.state.coolant = 0.1;
  run(d, 300, S => ({ throttle: S.kmh < 70 ? 0.8 : 0.4 }));
  const f = make(M151, 'm151/tank-fire', { dmg: true }, { every: 300, cap: 40 }); run(f, 0.3, { brake: 0 }); f.S.dmg.setOccupant('front', true);
  for (let i = 0; i < 6; i++) f.S.dmg.hit([-1.2, 0.5, 0.25 + i * 0.04], [1, 0, 0], 'hmg');
  f.S.eng.temp = 105; run(f, 90, { throttle: 0.2 }, S => !S.dmg.state.wrecked);
  const m = make(M35, 'm35/hits', { dmg: true }, { every: 120, cap: 30 }); run(m, 0.3, { brake: 0 });
  m.S.dmg.hit([-3, 1.0, -2.0], [1, 0, 0], 'cannon'); m.S.dmg.blast([2, 0.3, 1], 5, 1.2); m.S.dmg.state.gearbox = 0.2; m.S.dmg.state.steering = 0.3; m.S.dmg.state.pull = 0.12;
  run(m, 20, S => ({ throttle: S.kmh < 30 ? 0.7 : 0.2, steer: 0 }));
  for (const [spec, v0] of [[M151, 30], [CIV.LADA, 60], [M35, 25]]) {
    const w = make(spec, `${ID(spec)}/wall-${v0}`, { env: envOf({ kind: 'wall', at: 18, surf: SURF.tarmac, g: G, ...(spec === M35 ? { cmu: 0.6 } : {}) }), dmg: true, yaw: -Math.PI / 2 }, { every: 10, cap: 34 });
    w.S.dmg.setOccupant('front', true); run(w, 0.4, { brake: 0 }); w.S.launch(v0 / 3.6, 3);
    run(w, 3, { raw: { throttle: 0.4, brake: 0, clutch: 0, gear: 3, steer: 0.05, ignition: true } });
  }
}
{ // the host interfaces: the lumpy terrain with a road follower at each level of detail
  const env = envOf({ kind: 'lumpy', g: G });
  const loop = []; for (let k = 0; k < 48; k++) { const a = k / 48 * Math.PI * 2; loop.push({ x: 60 * Math.cos(a), z: 40 * Math.sin(a) }); }
  for (const [id, lod] of [['lada', 'near'], ['m35', 'far'], ['m151', 'far'], ['beetle', 'mid']]) {
    const W = IX.createWheeledSim(id, { lod }); rec(W.sim, `${id}/loop-${lod}`, { every: 300, cap: 20 });
    W.sim.reset([60, 0, 0], Math.PI, { running: true }); W.sim.placeOnGround(env); W.driver.reset(W.sim);
    const F = IX.createFollower(loop, { speed: 14, loop: true, latG: 0.3 });
    for (let k = 0; k < 60 * 40; k++) W.sim.step(DT, W.driver.update(W.sim, F.update(W.sim), DT), env);
  }
}
{ // the dev ground's bump course under the AI (M35, two starts)
  const env = envOf({ kind: 'devground', g: G });
  const dev = await import('../../../game/dev/vehicle-ground.js');
  for (const [yaw, dx] of [[0, 0], [0.03, -0.2]]) {
    const W = IX.createWheeledSim('m35'); const S = rec(W.sim, `m35/bumps-${yaw}`, { every: 120, cap: 40 }), U = DR.createUnstick(), z = dev.ZONES.bumps;
    S.reset([z.x + dx, dev.heightAt(z.x + dx, z.z), z.z], yaw, { running: true }); S.placeOnGround(env); W.driver.reset(S);
    for (let t = 0; t < 90 && S.pos[2] > -160; t += DT) S.step(DT, W.driver.update(S, { ...U.update(S, DR.aiInput(S, { x: -12.5, z: -400 }, 2.8)), range: 'L' }, DT), env);
  }
}

// ------------------------------------------------------------------------------------------------ corners
{ // a moving deck, wind and a hot day; another frame time each step
  const v = make(CIV.HILUX, 'hilux/deck-wind', { env: flat(SURF.deck, { vx: 3, vz: -1.5, wind: [8, 0, -3], ambient: 38, g: 9.0 }) }, { every: 10, cap: 24 });
  run(v, 4, (S, t) => ({ throttle: 0.4, steer: Math.sin(t), dt: [1 / 60, 1 / 144, 1 / 30, 0.15][Math.floor(t * 4) % 4] }));
}
{ // rollover onto the hull points (scrapes, the rollover event to the damage model), upside down
  const v = make(M151, 'm151/rollover', { dmg: true }, { every: 6, cap: 40 }); v.S.dmg.setOccupant('front', true); run(v, 0.3, { brake: 0 });
  v.S.w[2] = 3.5; v.S.vel[0] = 4; v.S.vel[1] = 2; v.S._LFromW(); run(v, 4, { brake: 0 });
}
{ // gear grinds (the M35's non-synchro first while rolling), reverse while rolling forward, the handbrake, an empty tank
  const v = make(M35, 'm35/grind', { mode: 'manual' }, { every: 10, cap: 30 }); run(v, 0.3, { brake: 0 });
  run(v, 6, (S, t) => ({ throttle: 0.6, clutch: t < 0.6 ? 1 : 0, gear: 2 }));
  run(v, 1, (S, t) => ({ throttle: 0, clutch: 1, gear: t < 0.5 ? 1 : -1 }));
  const h = make(M151, 'm151/handbrake-empty', { mode: 'manual' }, { every: 20, cap: 30 }); run(h, 0.3, { brake: 0 });
  run(h, 4, (S, t) => ({ throttle: 0.5, clutch: t < 0.4 ? 1 : 0, gear: 1 })); run(h, 2, { throttle: 0, handbrake: 1, clutch: 1, gear: 1 });
  h.S.fuelL = 0.06; run(h, 4, (S, t) => ({ throttle: 0.5, clutch: 0, gear: 1 }));
  const rv = make(CIV.LANDROVER, 'landrover/reverse', {}, { every: 15, cap: 24 }); run(rv, 0.5, { brake: 0 }); run(rv, 2, { brake: 1 }); run(rv, 5, { brake: 1 });
}
{ // the API on recorded states
  const S = rec(FM.createVehicleSim(M35), 'm35/api', {});
  S.__op('reset', { pos: [3, 1, -4], yaw: 0.7, o: { running: false, gear: 2, fuel: 50, temp: 40, fwd: true } }, () => S.reset([3, 1, -4], 0.7, { running: false, gear: 2, fuel: 50, temp: 40, fwd: true }));
  const lumpy = envOf({ kind: 'lumpy', g: G });
  S.__op('placeOnGround', { env: lumpy.desc }, () => S.placeOnGround(lumpy));
  S.__op('setLoad', { items: [{ kg: 1500, at: [0, 1.6, 1.75], size: [2, 0.6, 3.5] }, { kg: 90, at: [0.5, 1.4, -0.7] }] }, () => S.setLoad([{ kg: 1500, at: [0, 1.6, 1.75], size: [2, 0.6, 3.5] }, { kg: 90, at: [0.5, 1.4, -0.7] }]));
  S.__op('launch', { v: 9, gear: 3 }, () => S.launch(9, 3));
  for (let i = 0; i < 20; i++) S.step(DT, { throttle: 0.5, gear: 3, ignition: true }, lumpy);
  S.__op('impulse', { at: [S.cgw[0] + 1, S.cgw[1] + 0.5, S.cgw[2] - 2], J: [3000, 1500, -800] }, () => S.impulse([S.cgw[0] + 1, S.cgw[1] + 0.5, S.cgw[2] - 2], [3000, 1500, -800]));
  S.__op('transport', { d: [0.1, 0.02, -0.3], dyaw: 0.01 }, () => S.transport(0.1, 0.02, -0.3, 0.01));
  S.__op('setLod', { l: 'mid' }, () => S.setLod('mid'));
  for (let i = 0; i < 20; i++) S.step(DT, { throttle: 0.5, gear: 3, ignition: true }, lumpy);
  S.__op('launch', { v: 4, gear: 0 }, () => S.launch(4, 0));
  S.__op('setLod', { l: 'far' }, () => S.setLod('far'));
  for (let i = 0; i < 10; i++) S.step(DT, { throttle: 0.5, gear: 3, ignition: true }, lumpy);
  const W = rec(FM.createVehicleSim(CIV.BEETLE, { sub: 1 / 300, probes: 5 }), 'beetle/opts', { every: 20, cap: 10 });
  W.reset([0, 0, 0], -2.1, { running: true }); W.__op('placeOnGround', { env: lumpy.desc }, () => W.placeOnGround(lumpy));
  for (let i = 0; i < 120; i++) W.step(DT, { throttle: 0.3, gear: 1, steer: -0.4, ignition: true }, lumpy);
}

let n = 0; for (const c of cases) n += c.steps.length;
console.error(`vehiclefm: ${cases.length} runs, ${n} records`);
report(writeGolden('ground/vehiclefm.json', { module: 'game/js/units/wheeled/vehiclefm.js', seed: 0x5eed, cases }));
