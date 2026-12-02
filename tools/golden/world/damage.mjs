#!/usr/bin/env node
// Golden traces for game/js/world/damage.js: dist, hit, set, cond, dead, and the onChange events, over a seeded
// sequence of blasts on synthetic buildings (chunkgen.js's dyn.bld shape). Rust: src/damage.rs; test tests/damage.rs.
//   node tools/golden/world/damage.mjs
import { game, sampler, writeGolden, report } from '../lib.mjs';

const { DAMAGE, HP } = await game('world/damage.js');
const SEED = 19800115, r = sampler(SEED), cases = [];
const types = [...Object.keys(HP), 'shed', 'lighthouse'];
const blds = [];
for (let i = 0; i < 60; i++) blds.push({ k: `b${i}`, t: r.pick(types), x: r.range(-500, 500), y: r.range(0, 40), z: r.range(-500, 500), yaw: r.range(-4, 4), w: r.range(4, 30), d: r.range(4, 18), H: r.range(3, 20), dz: r() < 0.5 ? 0 : r.range(-2, 2) });
const events = []; DAMAGE.onChange((b, now, was) => events.push([b.k, now, was]));
const steps = [];
for (let i = 0; i < 1500; i++) {
  const bi = r.int(0, blds.length - 1), b = blds[bi];
  if (r() < 0.03) { const c = r.pick(['intact', 'damaged', 'destroyed']); DAMAGE.set(b, c); steps.push({ op: 'set', b: bi, c, cond: DAMAGE.cond(b.k), n: events.length }); continue; }
  const x = b.x + r.range(-30, 30), z = b.z + r.range(-30, 30), y = b.y + r.range(-10, b.H + 10), s = r.pick([0.6, 0.9, 1.3, 2.2, 2.4, 2.8, 3, 4.5, 6]);
  const dist = DAMAGE.dist(b, x, z), res = DAMAGE.hit(b, x, y, z, s);
  steps.push({ op: 'hit', b: bi, x, y, z, s, dist, res: res ?? '', cond: DAMAGE.cond(b.k), dead: DAMAGE.dead(b.k) ? 1 : 0, dmg: DAMAGE.state.get(b.k)?.dmg ?? 0, n: events.length });
}
cases.push({ name: 'sequence', input: { blds, types }, output: { steps, events } });
cases.push({ name: 'HP', input: {}, output: { ...HP } });
report(writeGolden('world/damage.json', { module: 'world/damage', seed: SEED, cases }));
