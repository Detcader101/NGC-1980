#!/usr/bin/env node
// Golden traces for the countermeasures: game/js/units/defence/cm.js (flares, chaff, smoke, the smoke queries, the
// radar warning picture). Rust side: native/crates/ngc-war/src/defence/cm.rs.
//
//   node tools/golden/war/cm.mjs
//
// cm.js keeps module state (one war at a time): each case is one script from resetCM(), replayed in order; the whole
// state and the dice cursor after every operation. stepCM runs with no effects (the bench), with SIM MODE's effects
// (a proxy whose wind reads 0, 0: its dice are drawn) and with effects that have a wind.
import { writeGolden, report, sampler, mulberry32 } from '../lib.mjs';

const CMM = await import('../../../game/js/units/defence/cm.js');
const { CM, RWR, CM_RULES } = CMM;
const SEED = 19800009;
const r = sampler(SEED);
const R = mulberry32(SEED + 1);   // the dice (Rust: Mulberry32::new(SEED + 1))
let calls = 0; const g0 = Math.random; Math.random = () => { calls++; return R(); };

const noop = () => {};
const deep = () => { const f = function () { return P; }; const P = new Proxy(f, { get: (t, k) => k === Symbol.iterator ? function* () {} : k === Symbol.toPrimitive ? () => 0 : k === 'length' ? 0 : P, set: () => true, apply: () => P }); return P; };
const FX = { none: undefined, proxy: deep(), wind: { wind: { x: 1.7, y: -0.6 }, add: { spawn: noop }, mix: { spawn: noop } } };
const ground = (x, z) => Math.max(0, 5 - Math.abs(x - 10) * 0.1) + z * 0.001;
const st = () => ({
  flares: CM.flares.map(f => ({ ...f })), chaff: CM.chaff.map(c => ({ ...c })), smoke: CM.smoke.map(s => ({ ...s, col: [...s.col] })), stats: { ...CM.stats },
  rwr: { threats: RWR.threats.map(o => ({ ...o })), n: RWR.n, mode: RWR.mode, p: RWR.p, launch: RWR.launch, locked: !!RWR.locked, laser: RWR.laser, t: RWR.t }, dice: calls,
});
const pt = () => [r.range(-60, 60), r.range(-5, 80), r.range(-60, 60)];
const cases = [];
for (let n = 0; n < 24; n++) {
  CMM.resetCM();
  const ops = [], fxk = ['none', 'proxy', 'wind'][n % 3];
  const out = [];
  for (let k = 0; k < 160; k++) {
    const q = r();
    let op;
    if (q < 0.07) { const [x, y, z] = pt(); op = { op: 'flare', a: [x, y, z, r.range(-30, 30), r.range(-10, 20), r.range(-30, 30)] }; CMM.dropFlare(...op.a); }
    else if (q < 0.13) { const [x, y, z] = pt(); op = { op: 'chaff', a: [x, y, z, r.range(-20, 20), r.range(-5, 10), r.range(-20, 20)] }; CMM.dropChaff(...op.a); }
    else if (q < 0.16) { const [x, , z] = pt(); op = { op: 'smoke', a: [x, r.range(0, 4), z, r.pick([6, 20, 60]), [r(), r(), r()]] }; CMM.addSmoke(op.a[0], op.a[1], op.a[2], { burn: op.a[3], col: op.a[4] }); }
    else if (q < 0.6) { op = { op: 'step', dt: r.pick([1 / 30, 1 / 60, 0.1, 0.5, 0]), fx: fxk, ground: r() < 0.8 }; CMM.stepCM(op.dt, FX[fxk], op.ground ? ground : undefined); }
    else if (q < 0.7) { const a = pt(), b = pt(); op = { op: 'opacity', a: [...a, ...b] }; op.r = [CMM.smokeOpacity(...op.a), CMM.smokeBlocks(...op.a)]; }
    else if (q < 0.76) { const a = pt(), d = [r.range(-1, 1), r.range(-1, 1), r.range(-1, 1)], l = Math.hypot(...d) || 1; op = { op: 'stop', a: [...a, d[0] / l, d[1] / l, d[2] / l, r.range(5, 140)] }; op.r = CMM.smokeStop(...op.a); }
    else if (q < 0.82) { const a = pt(), age = r() < 0.5 ? undefined : r.range(0.2, 5); op = { op: 'chaffAt', a, age: age ?? null }; const c = CMM.chaffAt(...a, age); op.r = c ? CM.chaff.indexOf(c) : null; }
    else if (q < 0.9) { op = { op: 'rwrAdd', a: [r.pick(['T', 'L', 'A', 'M', 'S', '2']), r.range(-3, 3), r.range(10, 900), r(), r() < 0.4, r() < 0.3] }; CMM.rwrAdd(...op.a); }
    else if (q < 0.95) { op = { op: 'rwrPublish', a: [r.pick([0, 1, 2, 3]), r(), r.range(0, 100)] }; CMM.rwrPublish(...op.a); }
    else { op = { op: 'rwrBegin' }; CMM.rwrBegin(); }
    ops.push(op); out.push(st());
  }
  cases.push({ name: `script${n}.${fxk}`, input: { ops }, output: { states: out } });
}
Math.random = g0;
report(writeGolden('war/cm.json', { module: 'units/defence/cm', seed: SEED, rules: CM_RULES, cases }));
