#!/usr/bin/env node
// Golden traces for the fish roster's pigment: game/js/units/naval/fishlooks.js (FISH_LOOK, fishPigment,
// makeFishPatternAtlas). Rust side: native/crates/ngc-naval/src/fishlooks.rs, test tests/fishlooks.rs.
//
//   node tools/golden/naval/fishlooks.mjs
//
// naval/fishlooks.json: the table; the atlas for SPECIES' keys (its SHA-256 and every 9th byte); fishPigment at 300
// random (s, tone) per species (and outside 0..1).
import { writeGolden, report, game, sampler, sha256 } from '../lib.mjs';
const { FISH_LOOK, makeFishPatternAtlas, fishPigment, PATTERN_WIDTH, PATTERN_ROWS } = await game('units/naval/fishlooks.js');
const { SPECIES } = await game('units/naval/fishsim.js');
const r = sampler(19800108);
const keys = SPECIES.map(s => s.key);
const atlas = makeFishPatternAtlas(keys);
const cases = [{ name: 'table', input: { keys }, output: { FISH_LOOK, PATTERN_WIDTH, PATTERN_ROWS } }];
cases.push({ name: 'atlas', input: { keys }, output: { width: atlas.width, height: atlas.height, sha: sha256(atlas.data), every9: Array.from(atlas.data).filter((_, i) => i % 9 === 0) } });
const rows = [];
for (const key of keys) for (let i = 0; i < 300; i++) { const s = i < 280 ? r() : r.range(-0.5, 1.5), tone = i < 280 ? r() : r.range(-0.5, 1.5); rows.push([key, s, tone, fishPigment(key, s, tone)]); }
cases.push({ name: 'pigment', input: {}, output: { rows } });
report(writeGolden('naval/fishlooks.json', { module: 'units/naval/fishlooks.js', seed: 19800108, cases }));
