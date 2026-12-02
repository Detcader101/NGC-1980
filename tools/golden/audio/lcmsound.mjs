#!/usr/bin/env node
// Golden for the sound in game/js/units/armor/lcm8.js (lcmSound: the LCM-8's twin 12V71 diesels) on a fresh Sfx and
// the recording AudioContext: made before the context exists (null), then made and driven through a run's phases
// (idle, motoring in, held on the beach, backing off) at changing distances, and stopped.
// The Rust test (native/crates/ngc-audio/tests/modules.rs) replays the steps on ngc_audio::lcmsound.
//   node tools/golden/audio/lcmsound.mjs
import { writeGolden, report, game, useThree } from '../lib.mjs';
import { runScript } from './_support/script.mjs';

useThree();
const { lcmSound } = await game('units/armor/lcm8.js');
const SEED = 19800411, STEP = 768;
const make = sfx => { let S = null; return { make: () => { S = lcmSound(sfx); }, update: (...a) => S.update(...a), stop: () => S.stop() }; };
const steps = [{ frame: 0, fn: 'make' }, { frame: 0, fn: 'sfx.init' }, { frame: 0, fn: 'make' }];
for (let k = 0; k < 150; k++) {
  const ph = k < 20 ? [900, 0.15] : k < 70 ? [1300 + 900 * Math.min(1, k / 60), 0.7] : k < 100 ? [1000, 0.3] : [1600, 0.6];
  steps.push({ frame: (k + 1) * STEP, fn: 'update', args: [ph[0], ph[1], 400 - k * 2.6] });
}
steps.push({ frame: 151 * STEP, fn: 'stop' });
const cases = [{ name: 'run', input: { seed: SEED, steps }, output: runScript(make, steps, SEED) }];
report(writeGolden('audio/lcmsound.json', { module: 'audio/lcmsound', seed: SEED, cases }));
