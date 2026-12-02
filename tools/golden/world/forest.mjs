#!/usr/bin/env node
// Golden traces for game/js/world/forest.js (zoneWood, forestTile, scrubTile, treeKind) and world.js forestAt.
// Rust side: native/crates/ngc-world/src/forest.rs (forest_at in noise.rs); test tests/forest.rs.
//
//   node tools/golden/world/forest.mjs
//
// forestTile / scrubTile read islandH and clearedAt, which generate the lived-in world lazily: the tiles below run on
// one fresh net generator IN THIS ORDER, and the Rust test replays the same order.
import { game, sampler, writeGolden, report } from '../lib.mjs';

const W = await game('world.js');
const F = await game('world/forest.js');
const SEED = 19800113;
const r = sampler(SEED);
const cases = [];
{
  const xz = []; for (let i = 0; i < 3000; i++) xz.push([r.range(-6000, 6000), r.range(-6000, 6000)]);
  cases.push({ name: 'zoneWood', input: { xz }, output: { v: xz.map(([x, z]) => F.zoneWood(x, z) ? 1 : 0) } });
  const q = xz.map(([x, z]) => [x, z, r.range(-20, 420), r.range(0.6, 1)]);
  cases.push({ name: 'forestAt', input: { xzhs: q }, output: { v: q.map(([x, z, h, s]) => W.forestAt(x, z, h, s) ? 1 : 0) } });
  const geos = ['granite', 'volcanic', 'limestone', 'sandstone', 'basalt', null];
  const t = xz.map(([x, z], i) => [x, z, r.range(-5, 400), r(), i % 6]);
  cases.push({ name: 'treeKind', input: { xzyug: t, geos: geos.map(g => g ?? '') }, output: { v: t.map(([x, z, y, u, g]) => F.treeKind(x, z, y, u, geos[g])) } });
}
const tiles = [[-1600, 1300, 384], [800, 0, 384], [-1600, 0, 384], [-1200, -1200, 256], [3300, 1500, 512], [4100, 2100, 384], [2900, 3400, 256], [-7000, -2000, 384], [6000, -5200, 512]];
for (const [x0, z0, size] of tiles) {
  cases.push({ name: `forestTile/${x0}/${z0}`, input: { x0, z0, size }, output: { v: F.forestTile(x0, z0, size) } });
  cases.push({ name: `scrubTile/${x0}/${z0}`, input: { x0, z0, size }, output: { v: F.scrubTile(x0, z0, size) } });
}
report(writeGolden('world/forest.json', { module: 'world/forest', seed: SEED, tiles, cases }));
