#!/usr/bin/env node
// Golden for game/js/units/armor/lcm8.js's simulation part: the LCM-8's dimensions (LCM8) and its deck function
// (lcmDeck: the well, the stern deck and pilothouse roof, the wing walls, the bow bulwark and the ramp at every angle).
// 3,000 points over the boat and past it (every boundary within reach), at ramp angles from raised to lowered. Rust side: src/armor/lcm8.rs, test
// tests/lcm8_golden.rs.   node tools/golden/ground/lcm8.mjs
import '../air/_support/dom.mjs';
import { game, writeGolden, report, useThree, sampler } from '../lib.mjs';

useThree();
const { LCM8, lcmDeck } = await game('units/armor/lcm8.js');
const ramps = [LCM8.RAMP.up, 1.37, 1.2, 0.9, 0.5, 0.2, 0, -0.2, LCM8.RAMP.down, Math.acos(0.2), Math.acos(0.2) + 1e-9];
const ops = [];
const R = sampler(808);
for (let k = 0; k < 3000; k++) {
  const lx = R.range(-3.6, 3.6), lz = R.pick([R.range(-15, 13), R.range(-13.5, -9.4), R.range(3, 4.2), R.range(5, 8)]), ramp = R.pick(ramps);
  ops.push([lx, lz, ramp, lcmDeck(lx, lz, ramp)]);
}
report(writeGolden('ground/lcm8.json', { module: 'game/js/units/armor/lcm8.js', cases: [{ name: 'deck', input: { LCM8 }, output: ops }] }));
