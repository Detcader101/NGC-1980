#!/usr/bin/env node
// Golden traces for the sea life's tables and pure helpers: game/js/units/naval/fishsim.js (SPECIES, QUALITY, FISH,
// SUB, SUB_BASE, subOffset, tailBeatHz). Rust side: native/crates/ngc-naval/src/fishsim.rs, test tests/fishsim.rs.
// (The simulation, createFishSim, is not ported yet.)
//
//   node tools/golden/naval/fishsim.mjs
import { writeGolden, report, game, sampler } from '../lib.mjs';
const F = await game('units/naval/fishsim.js');
const r = sampler(19800109);
const sub = [], tail = [];
for (let i = 0; i < 500; i++) { const seed = r() < 0.9 ? r() : r.range(-50, 50), k = r.int(0, 3); sub.push([seed, k, F.subOffset(seed, k)]); }
for (let i = 0; i < 300; i++) { const U = r.range(0, 20), L = r.range(0.05, 2.5); tail.push([U, L, F.tailBeatHz(U, L)]); }
const cases = [{ name: 'tables', input: {}, output: { SPECIES: F.SPECIES.map(s => ({ ...s, huntsI: undefined })), QUALITY: F.QUALITY, SUB: F.SUB, SUB_BASE: F.SUB_BASE } }, { name: 'helpers', input: {}, output: { sub, tail } }];
report(writeGolden('naval/fishsim.json', { module: 'units/naval/fishsim.js (tables and helpers)', seed: 19800109, cases }));
