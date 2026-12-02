#!/usr/bin/env node
// Golden traces for JavaScript's Math and number coercions as V8 (this Node) computes them.
// Rust side: native/crates/ngc-core/src/jsmath.rs. The exact group must match bit for bit; the transcendental group
// is compared at the port's tolerance and the share of bit-identical results is reported (it tells how far a free
// run can be trusted to stay on the JS trajectory).
//   node tools/golden/core/jsmath.mjs
import { game, sampler, writeGolden, report, nanAsNull } from '../lib.mjs';

const { hypot2, hypot3 } = await game('hypot.js');
const SEED = 19800103, r = sampler(SEED);
const mag = () => r.range(-1, 1) * Math.pow(10, r.int(-6, 9));   // both signs, 15 decades
const cases = [];

{ // ---- exact group
  const p2 = [], p3 = [];
  for (let i = 0; i < 1000; i++) p2.push([mag(), mag()]);
  for (let i = 0; i < 1000; i++) p3.push([mag(), mag(), mag()]);
  p2.push([0, 0], [3, 4], [1e300, 1e300], [1e-300, 1e-300], [5, 0]);
  p3.push([0, 0, 0], [2, 3, 6], [1e200, 1e200, 1e200]);
  const h2 = p2.map(([x, y]) => Math.hypot(x, y)), h3 = p3.map(([x, y, z]) => Math.hypot(x, y, z));
  if (p2.some(([x, y], i) => hypot2(x, y) !== h2[i]) || p3.some(([x, y, z], i) => hypot3(x, y, z) !== h3[i])) throw new Error('game/js/hypot.js no longer equals Math.hypot on this engine');
  cases.push({ name: 'hypot2', input: { xy: p2 }, output: { v: h2 } });
  cases.push({ name: 'hypot3', input: { xyz: p3 }, output: { v: h3 } });
  // any number of arguments (the general builtin; the game calls it with four in the rotorcraft's rigid body)
  for (const n of [1, 2, 3, 4, 5, 7]) {
    const rows = [];
    for (let i = 0; i < 300; i++) rows.push(Array.from({ length: n }, mag));
    rows.push(new Array(n).fill(0), new Array(n).fill(1e200), new Array(n).fill(1e-200), Array.from({ length: n }, (_, k) => k + 1));
    cases.push({ name: `hypot/${n}`, input: { rows }, output: { v: rows.map(a => Math.hypot(...a)) } });
  }
  const xs = [];
  for (let i = 0; i < 1500; i++) xs.push(mag());
  for (let i = -40; i <= 40; i++) xs.push(i / 4, i + 0.5);
  xs.push(0.49999999999999994, -0.49999999999999994, 2 ** 31, 2 ** 31 - 0.5, -(2 ** 31), 2 ** 32, 2 ** 32 + 5.7, -(2 ** 32) - 5.7, 2 ** 53, 1e19 + 4096, -1e21, 4503599627370497.5);
  cases.push({ name: 'round', input: { x: xs }, output: { v: xs.map(Math.round) } });
  cases.push({ name: 'toInt32', input: { x: xs }, output: { v: xs.map(x => x | 0) } });
  cases.push({ name: 'toUint32', input: { x: xs }, output: { v: xs.map(x => x >>> 0) } });
  cases.push({ name: 'fround', input: { x: xs.filter(x => Math.abs(x) < 1e30) }, output: { v: xs.filter(x => Math.abs(x) < 1e30).map(Math.fround) } });
  const ab = []; for (let i = 0; i < 500; i++) ab.push([r.int(-(2 ** 31), 2 ** 31 - 1), r.int(-(2 ** 31), 2 ** 31 - 1)]);
  cases.push({ name: 'imul', input: { ab }, output: { v: ab.map(([a, b]) => Math.imul(a, b)) } });
}
{ // ---- transcendental group (tolerance; bit-identical share reported)
  const N = 1500, ang = [], small = [], pos = [], unit = [];
  for (let i = 0; i < N; i++) { ang.push(i % 4 === 0 ? r.range(-1e5, 1e5) : r.range(-20, 20)); small.push(r.range(-30, 30)); pos.push(Math.pow(10, r.range(-8, 8))); unit.push(r.range(-1, 1)); }
  const one = (name, f, x) => cases.push({ name, input: { x }, output: { v: nanAsNull(x.map(f)) } });
  one('sin', Math.sin, ang); one('cos', Math.cos, ang); one('tan', Math.tan, ang);
  one('atan', Math.atan, small); one('asin', Math.asin, unit); one('acos', Math.acos, unit);
  one('exp', Math.exp, small); one('tanh', Math.tanh, small); one('cbrt', Math.cbrt, small);
  one('log', Math.log, pos); one('log2', Math.log2, pos); one('log10', Math.log10, pos);
  const yx = []; for (let i = 0; i < N; i++) yx.push([mag(), mag()]);
  yx.push([0, 1], [0, -1], [1, 0], [-1, 0]);
  cases.push({ name: 'atan2', input: { yx }, output: { v: yx.map(([y, x]) => Math.atan2(y, x)) } });
  const xy = []; for (let i = 0; i < N; i++) xy.push([Math.pow(10, r.range(-4, 4)), r.range(-6, 6)]);
  for (let i = 0; i < 400; i++) xy.push([r.range(0, 3), 0.8], [r.range(0, 50), 2], [r.range(0, 50), 0.5], [r.range(0, 4), 3], [r.range(-9, 9), r.int(-5, 5)]);
  cases.push({ name: 'pow', input: { xy }, output: { v: nanAsNull(xy.map(([x, y]) => Math.pow(x, y))) } });
  // ---- expm1 (the voice samples' PCM table, samples.js: (n & 128 ? -1 : 1) * Math.expm1((n & 127) / 127 * Math.log(256)) / 255):
  // the table's own 128 arguments, then a spread made without the generator, so that the cases above keep their draws
  const em = []; for (let n = 0; n < 128; n++) em.push(n / 127 * Math.log(256));
  for (let i = 0; i < 600; i++) em.push((i - 300) / 37 * (i % 5 === 0 ? 1e-7 : i % 5 === 1 ? 1e-3 : 1));
  em.push(0, 1e-300, -1e-300, 709, -745, 50, -50);
  cases.push({ name: 'expm1', input: { x: em }, output: { v: nanAsNull(em.map(Math.expm1)) } });
}
report(writeGolden('core/jsmath.json', { module: 'core/jsmath', seed: SEED, node: process.version, v8: process.versions.v8, cases }));
