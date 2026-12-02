#!/usr/bin/env node
// Golden traces for the game's seeded generators. Rust side: native/crates/ngc-core/src/rng.rs.
//   node tools/golden/core/rng.mjs
import { game, sampler, writeGolden, report, mulberry32 as libMulberry } from '../lib.mjs';

const { mulberry32 } = await game('units/infantry/medical.js');
const { rng, hash2, seedOf } = await game('world/rng.js');
const { sfc32, stream } = await game('sim/rng.js');
const SEED = 19800102, r = sampler(SEED);
const draw = (g, n) => Array.from({ length: n }, () => g());
const cases = [];

for (const seed of [0, 1, 1980, 0xffffffff, 123456789]) {
  const a = draw(mulberry32(seed), 200), b = draw(libMulberry(seed), 200);
  if (a.some((v, i) => v !== b[i])) throw new Error('tools/golden/lib.mjs mulberry32 no longer equals medical.js mulberry32');
  cases.push({ name: `mulberry32/${seed}`, input: { seed }, output: { v: a } });
}
for (const seed of [0, 1, -5, 2147483647, 99, 3000000000]) {   // (3e9: coerced by | 0 inside rng)
  const g = rng(seed), v = draw(g, 100), range = [], int = [], pick = [], chance = [];
  for (let i = 0; i < 50; i++) { range.push(g.range(-3, 11)); int.push(g.int(2, 9)); pick.push(g.pick([0, 1, 2, 3, 4, 5, 6])); chance.push(g.chance(0.3) ? 1 : 0); }
  cases.push({ name: `world.rng/${seed}`, input: { seed, range: [-3, 11], int: [2, 9], pick_len: 7, chance: 0.3 }, output: { v, range, int, pick, chance } });
}
{
  const ijs = [];
  for (let i = 0; i < 400; i++) ijs.push([r.int(-5000, 5000), r.int(-5000, 5000), r.int(0, 40)]);
  for (let i = 0; i < 100; i++) ijs.push([r.range(-1e6, 1e6), r.range(-1e6, 1e6), r.range(-9, 9)]);   // non-integers are coerced with | 0
  ijs.push([0, 0, 0], [2147483647, -2147483648, 7], [4294967296 + 3, -4294967296 - 3, 1]);
  cases.push({ name: 'hash2', input: { ijs }, output: { v: ijs.map(([i, j, s]) => hash2(i, j, s)) } });
  const xzs = [];
  for (let i = 0; i < 400; i++) xzs.push([r.range(-3000, 3000), r.range(-3000, 3000), r.int(0, 20)]);
  xzs.push([0.5, -0.5, 0], [2.5, -2.5, 3], [1e12, -1e12, 5]);
  cases.push({ name: 'seedOf', input: { xzs }, output: { v: xzs.map(([x, z, s]) => seedOf(x, z, s)) } });
}
for (const seed of [0, 1, 42, 1980, 0xffffffff]) cases.push({ name: `sfc32/${seed}`, input: { seed }, output: { v: draw(sfc32(seed), 200) } });
for (const [seed, salt] of [[42, 1], [1980, 7], [123456, 99], [4000000000, 31]]) cases.push({ name: `stream/${seed}/${salt}`, input: { seed, salt }, output: { v: draw(stream(seed, salt), 100) } });

report(writeGolden('core/rng.json', { module: 'core/rng', seed: SEED, cases }));
