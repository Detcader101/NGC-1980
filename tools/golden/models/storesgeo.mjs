#!/usr/bin/env node
// Golden traces for game/js/units/air/storesgeo.js: aim9lParts() and mk82Parts() (every part's geometry digest and
// paint key, in order) and the AIM9L / MK82 constants. Rust: native/crates/ngc-models-air/tests/storesgeo.rs.
import { useThree, game, writeGolden, report } from '../lib.mjs';
import { geoDigest } from './_support/digest.mjs';

useThree();
const S = await game('units/air/storesgeo.js');
const parts = list => list.map(([g, key]) => ({ key, geo: geoDigest(g, true) }));
report(writeGolden('models/storesgeo.json', { module: 'storesgeo.js', cases: [
  { name: 'aim9l', input: {}, output: { consts: S.AIM9L, parts: parts(S.aim9lParts()) } },
  { name: 'mk82', input: {}, output: { consts: S.MK82, parts: parts(S.mk82Parts()) } },
] }));
