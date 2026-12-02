#!/usr/bin/env node
// Golden traces for JS runtime behaviours the game's results depend on: the order V8's Array.prototype.sort leaves
// elements in for comparators that are not consistent (`a < b ? -1 : 1`, `a > b`), and how numbers print.
// Rust side: native/crates/ngc-core/src/jsutil.rs.
//   node tools/golden/core/jsutil.mjs
import { sampler, writeGolden, report } from '../lib.mjs';

const SEED = 19800172, r = sampler(SEED);
const cases = [];
// comparators as the game writes them; `kind` tells the Rust test which one to apply
const CMP = {
  sub: (a, b) => a - b,
  lt: (a, b) => a < b ? -1 : 1,
  gt: (a, b) => a > b ? 1 : -1,
  bool: (a, b) => a > b,                 // a boolean: true -> 1, false -> 0
  rev: (a, b) => b - a,
  le: (a, b) => a <= b ? -1 : 1,
};
for (const [kind, cmp] of Object.entries(CMP)) {
  const keys = [], perm = [];
  for (let n = 0; n < 64; n++) for (let rep = 0; rep < (n < 12 ? 6 : 3); rep++) {
    const spread = r.pick([2, 4, 9, 40]);              // few distinct keys = many ties
    let k = Array.from({ length: n }, () => r.int(0, spread));
    if (rep === 1) k.sort((a, b) => a - b);            // already ascending
    if (rep === 2) k.sort((a, b) => b - a);            // strictly or weakly descending
    const idx = k.map((_, i) => i);
    idx.sort((i, j) => cmp(k[i], k[j]));               // sorting indices shows where equal keys end up
    keys.push(k); perm.push(idx);
  }
  cases.push({ name: `sort/${kind}`, input: { kind, keys }, output: { perm } });
}
{ // numbers as strings
  const xs = [0, -0, 1, -1, 5, 0.1, Math.fround(0.1), -1234.5, 1e21, 1e20, 123456789012345680000, 1.5e-7, 1e-7, 0.000001, 0.0000012345, 1e-6, 9.999e-7, 2 ** 53, -(2 ** 53), 1 / 3, 100, 1e300, 5e-324, 0.5, 255, 3.14159];
  for (let i = 0; i < 300; i++) xs.push(r.range(-1, 1) * Math.pow(10, r.int(-9, 23)));
  for (let i = 0; i < 100; i++) xs.push(Math.fround(r.range(-5000, 5000)), Math.round(r.range(-5000, 5000) * 10) / 10);
  cases.push({ name: 'numstr', input: { x: xs }, output: { s: xs.map(String) } });
}
report(writeGolden('core/jsutil.json', { module: 'core/jsutil', seed: SEED, node: process.version, v8: process.versions.v8, cases }));
