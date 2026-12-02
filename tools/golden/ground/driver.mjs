#!/usr/bin/env node
// Golden traces for the wheeled vehicles' driver: game/js/units/wheeled/driver.js (createDriver().update, aiInput,
// createUnstick().update, createFollower().update). Rust side: native/crates/ngc-ground/src/wheeled/driver.rs, test
// tests/driver_golden.rs.
//
//   node tools/golden/ground/driver.mjs
//
// Each record is ONE call from a recorded state: the driver's own state (its ctl object, steering wheel, shift
// timers, launch engagement, reverse latch...), what it reads of the sim (speed, revs, the gearbox output shaft, range,
// mass, pitch, gear, the wheels' contact and slip), the input, and what it returned / became. The runs drive all six
// vehicles in the three modes over the bench's grounds: launches, upshifts and downshifts (the M35's non-synchro
// first), reverse by holding the brake, the hill start, wheelspin, the manual gate, the AI follower on a loop and an
// open path with a gap ahead, and the unsticker backing off and rushing a ledge.
import { writeGolden, report, sampler } from '../lib.mjs';
import { FM, DR, SPECS, envOf, flat, TY, recordDice } from './_support/wheeled.mjs';

recordDice(0xd21e);
const { SURF } = TY;
const R = sampler(0xd21e);
const DT = 1 / 60, G = 9.81;
const cases = [];
const simView = S => ({
  speed: S.speed, rpm: S.eng.rpm, running: S.eng.running, w1: S.solver.w[1], range: S.range, massNow: S.massNow, pitch: S.pitch, gear: S.gear, fwd: S.fwd,
  pos: [...S.pos], fwdv: [...S.fwdv], t: S._t, wheels: S.wheels.map(W => ({ contact: W.contact, kappa: W.ts.kappa })),
});
const dState = D => ({ ctl: { ...D.ctl }, steer: D.steer, shift: D.shift, shiftTo: D.shiftTo, lastShift: D.lastShift, reverse: D.reverse, revHold: D.revHold, t: D.t, rm: D.rm, acc: D.acc,
  v0: D.v0, le: D.le, upT: D.upT ?? null, lastDown: D.lastDown ?? null, mode: D.mode });
const uState = U => ({ state: U.state, t0: U.t0, stuck: U.stuck, last: U.last, tries: U.tries });
function drive(id, mode, name, envD, steps, inputFn, { every = 20, cap = 40, sim = {}, pos = [0, 0, 0], yaw = 0 } = {}) {
  const spec = SPECS[id], S = FM.createVehicleSim(spec), D = DR.createDriver(spec, mode), env = envOf(envD);
  S.reset(pos, yaw, { running: sim.running !== false, fwd: sim.fwd }); D.reset(S);
  const c = { name, input: { spec: id }, steps: [] }; cases.push(c);
  for (let k = 0; k < steps; k++) {
    const inp = inputFn(S, k * DT, k);
    const rec = k % every === 0 || k < 3;
    const before = rec ? { d: dState(D), sim: simView(S), input: JSON.parse(JSON.stringify(inp)) } : null;
    const ctl = D.update(S, inp, DT);
    if (rec && c.steps.length < cap) c.steps.push({ ...before, dt: DT, out: { ...ctl }, after: dState(D) });
    S.step(DT, ctl, env);
  }
}
const ALL = Object.keys(SPECS);
for (const id of ALL) {   // launch and full throttle through the gears, then lift and brake to a stop, then reverse
  drive(id, 'auto', `${id}/auto-run`, { kind: 'flat', surf: SURF.tarmac, g: G }, 60 * 50, (S, t) => t < 30 ? { throttle: 1 } : t < 38 ? { brake: 0.6 } : t < 43 ? { brake: 1 } : { brake: 0.8, steer: -1 }, { every: 37 });
}
drive('m35', 'auto', 'm35/hill-start', { kind: 'grade', grade: 0.3, surf: SURF.dirt, z0: -1.5, g: G }, 60 * 20, (S, t) => ({ throttle: t > 2 ? 0.7 : 0, range: 'L', fwd: true, steer: Math.sin(t) }), { every: 15, pos: [0, 0, -4] });
drive('m151', 'auto', 'm151/mud-spin', { kind: 'flat', surf: SURF.mud, g: G }, 60 * 12, (S, t) => ({ throttle: 1, steer: t > 6 ? 0.6 : 0 }), { every: 10 });
drive('lada', 'semi', 'lada/semi', { kind: 'flat', surf: SURF.tarmac, g: G }, 60 * 25, (S, t, k) => ({ throttle: 0.8, shiftUp: k % 240 === 120, shiftDown: k % 600 === 590, steer: t > 15 ? -0.4 : 0, steerAbs: t > 20 }), { every: 11 });
drive('m35', 'manual', 'm35/manual', { kind: 'flat', surf: SURF.dirt, g: G }, 60 * 15, (S, t, k) => ({ throttle: 0.6, clutch: (k % 300) < 40 ? 1 : 0, gear: k < 300 ? 1 : k < 600 ? 2 : -1, shiftUp: k === 700, shiftDown: k === 800, handbrake: t > 14 ? 1 : 0 }), { every: 9 });
drive('beetle', 'auto', 'beetle/stalled-engine', { kind: 'flat', surf: SURF.tarmac, g: G }, 60 * 4, () => ({ throttle: 0.5, ignition: false, horn: true }), { every: 10 });
drive('hilux', 'auto', 'hilux/keyboard-steer', { kind: 'flat', surf: SURF.grass, g: G }, 60 * 12, (S, t) => ({ throttle: 0.5, steer: t < 3 ? 1 : t < 5 ? 0 : t < 7 ? -1 : t < 8 ? 0.005 : 0, range: 'L', fwd: true, lock: t > 6, kit: true }), { every: 7 });

// ------------------------------------------------------------------------------------------------ aiInput, the unsticker, the follower
{
  const ai = [];
  for (let i = 0; i < 300; i++) {
    const S = { pos: [R.range(-50, 50), 0, R.range(-50, 50)], fwdv: (() => { const a = R.range(-Math.PI, Math.PI); return [Math.sin(a), 0, -Math.cos(a)]; })(), speed: R.range(-8, 20), spec: SPECS[R.pick(ALL)] };
    if (i % 25 === 0) { S.pos = [0, 0, 0]; }
    const tgt = i % 25 === 0 ? { x: 0, z: 0 } : { x: R.range(-60, 60), z: R.range(-60, 60) }, vWant = R.pick([R.range(-6, 25), 0, -3, 14]);
    const out = DR.aiInput(S, tgt, vWant);
    ai.push({ spec: S.spec.id, pos: S.pos, fwdv: S.fwdv, speed: S.speed, target: tgt, vWant, out });
  }
  cases.push({ name: 'aiInput', input: {}, steps: ai });
}
{ // the unsticker on a truck stuck at a ledge it takes too slowly, then free
  const spec = SPECS.m35, S = FM.createVehicleSim(spec), D = DR.createDriver(spec, 'auto'), env = envOf({ kind: 'step', g: G }), U = DR.createUnstick({ wait: 1.5 });
  S.reset([0, 0, -3.0 + 1.955 + 0.3], 0, { running: true }); D.reset(S);
  const c = { name: 'unstick', input: { spec: 'm35', opts: { wait: 1.5 } }, steps: [] }; cases.push(c);
  for (let k = 0; k < 60 * 40; k++) {
    const inp = DR.aiInput(S, { x: 0, z: -100 }, k < 60 * 30 ? 0.6 : 3);
    const before = { u: uState(U), sim: simView(S), inp: { ...inp }, idle: spec.engine.idle };
    U.update(S, inp);
    if (k % 13 === 0 || before.u.state !== U.state) c.steps.push({ ...before, out: { ...inp }, after: uState(U) });
    S.step(DT, D.update(S, inp, DT), env);
  }
}
{ // followers: a loop at speed, an open path that ends, a gap ahead, speed limits on waypoints
  const loop = []; for (let k = 0; k < 48; k++) { const a = k / 48 * Math.PI * 2; loop.push({ x: 60 * Math.cos(a), z: 40 * Math.sin(a) }); }
  const open = [{ x: 0, z: 0 }, { x: 0, z: -40 }, { x: 20, z: -70, v: 6 }, { x: 60, z: -80 }, { x: 60, z: -80.5 }, { x: 100, z: -60 }];
  for (const [name, path, opts, id, gapAt] of [['loop', loop, { speed: 14, loop: true, latG: 0.3 }, 'lada', null], ['open', open, { speed: 12 }, 'm151', null], ['gap', open, { speed: 12, unstick: false }, 'hilux', 30]]) {
    const spec = SPECS[id], S = FM.createVehicleSim(spec), D = DR.createDriver(spec, 'auto'), env = envOf({ kind: 'lumpy', g: G });
    S.reset(name === 'loop' ? [60, 0, 0] : [0, 0, 5], name === 'loop' ? Math.PI : 0, { running: true }); S.placeOnGround(env); D.reset(S);
    const gap = gapAt ? (s => Math.max(0, gapAt - Math.hypot(s.pos[0], s.pos[2]))) : null;
    const F = DR.createFollower(path, { ...opts, gap });
    const c = { name: `follower-${name}`, input: { spec: id, path, opts, gapAt }, steps: [] }; cases.push(c);
    for (let k = 0; k < 60 * 40; k++) {
      const before = { i: F.i, done: F.done, input: { ...F.input }, u: F.unstick ? uState(F.unstick) : null, sim: simView(S) };
      const inp = F.update(S);
      if (k % 17 === 0) c.steps.push({ ...before, out: { ...inp }, after: { i: F.i, done: F.done, u: F.unstick ? uState(F.unstick) : null } });
      S.step(DT, D.update(S, inp, DT), env);
    }
  }
}
report(writeGolden('ground/driver.json', { module: 'game/js/units/wheeled/driver.js', seed: 0xd21e, cases }));
