#!/usr/bin/env node
// Golden for what a streamed chunk hands the forest (world/life.js's worker message: chunkgen.js buildChunk(ci, cj,
// islandH, { nature: true }), as world/worldworker.js builds it): `forest` (forest.add(key)), `kinds`, `scrub`
// (forest.add(key + 's')), and the village / hedgerow trees `vtrees` / `vkinds` (forest.add(key + 'v')).
// Rust: native/crates/ngc-world/src/naturehost.rs chunk_nature (forest, kinds, scrub: no geometry); vtrees / vkinds come
// from the geometry pass, ngc_models_world::chunkgen::build_geo (golden models/world-chunks.json). Test
// native/crates/ngc-world/tests/naturehost.rs.
//
//   node tools/golden/world/naturehost-chunks.mjs
//
// One fresh generator, the chunks IN THIS ORDER (the lived-in world is generated lazily); the test replays the order.
import { game, writeGolden, report, sha256, leBytes } from '../lib.mjs';

const W = await game('world.js');
const C = await game('world/chunkgen.js');
const hf = (x, z) => W.islandH(x, z);
const CHUNKS = [[0, 0], [-3, 2], [4, -3], [6, -6], [3, -15], [15, -2], [-3, 12], [12, 8], [-18, -15], [6, -18], [-24, -9], [15, -12], [21, -6], [-12, -12], [27, -30], [12, -27], [-21, 0]];
const cases = [];
for (const [ci, cj] of CHUNKS) {
  const c = C.buildChunk(ci, cj, hf, { nature: true });
  const h = a => a ? { n: a.length, sha256: sha256(leBytes(a)) } : null;
  cases.push({ name: `chunk/${ci}/${cj}`, input: { ci, cj }, output: {
    forestTrees: c.forestTrees, forest: h(c.forest), kinds: Array.from(c.kinds), scrub: h(c.scrub), vtrees: h(c.vtrees), vkinds: h(c.vkinds),
  } });
}
report(writeGolden('world/naturehost-chunks.json', { module: 'chunkgen.js buildChunk nature sources', seed: 0, cases }));
