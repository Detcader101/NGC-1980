#!/usr/bin/env node
// Golden traces for game/js/world/visibility.js (LOD, smooth, drawDistance, lodWeights). Rust: src/visibility.rs.
//   node tools/golden/world/visibility.mjs
import { game, sampler, writeGolden, report } from '../lib.mjs';

const V = await game('world/visibility.js');
const SEED = 19800114, r = sampler(SEED), cases = [];
const d = []; for (let i = 0; i < 500; i++) d.push(r.range(-100, 3000)); d.push(410, 520, 630, 170, 240, 310, 0);
cases.push({ name: 'LOD', input: {}, output: { ...V.LOD } });
cases.push({ name: 'lodWeights', input: { d }, output: { near: d.map(x => V.lodWeights(x).near), far: d.map(x => V.lodWeights(x).far), detail: d.map(x => V.lodWeights(x).detail) } });
const h = d.map(x => x - 500);
cases.push({ name: 'drawDistance', input: { h }, output: { prop: h.map(x => V.drawDistance(x)), jet: h.map(x => V.drawDistance(x, true)) } });
const abx = d.map(x => [r.range(-10, 10), r.range(-10, 10), x / 100]);
cases.push({ name: 'smooth', input: { abx }, output: { v: abx.map(([a, b, x]) => V.smooth(a, b, x)) } });
report(writeGolden('world/visibility.json', { module: 'world/visibility', seed: SEED, cases }));
