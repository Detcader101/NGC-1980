#!/usr/bin/env node
// Golden for game/js/units/air/sr71sound.js (the SR-71A: two J58s, the start cart's V8s, the inlet, wind, the tones) on
// a fresh Sfx and the recording AudioContext: a scripted start, climb to Mach 3 with an unstart, and the one-shots.
// The Rust test (native/crates/ngc-audio/tests/aircraft.rs) replays the steps on ngc_audio::sr71sound.
//   node tools/golden/audio/sr71sound.mjs
import { writeGolden, report, game } from '../lib.mjs';
import { runScript } from './_support/script.mjs';

const { createSR71Sound } = await game('units/air/sr71sound.js');
const SEED = 19800411, STEP = 768;
const steps = [{ frame: 0, fn: 'sfx.init' }];
for (let k = 0; k < 200; k++) {
  const t = k * 0.016, ramp = Math.min(1, t / 1.2);
  const o = {
    n: [ramp, Math.max(0, ramp - 0.1)], ab: [k > 80 ? 1 : 0, k > 85 ? 1 : 0], keas: Math.min(450, k * 4), mach: Math.max(0, (k - 60) * 0.025),
    sigma: Math.max(0.05, 1 - k * 0.005), inside: k > 30 && k < 170, canopy: k < 50 ? 1 : 0, on: k < 195 ? 1 : 0.6,
    cart: k < 20 ? 1 : k < 40 ? 0.3 : undefined, unstart: k > 150 && k < 156, warn: k > 150 && k < 160 ? 2 : k > 170 && k < 180 ? 1 : 0, rwr: k > 120 && k < 130 ? 2 : k > 100 && k < 110 ? 1 : 0,
  };
  if (o.cart === undefined) delete o.cart;
  steps.push({ frame: (k + 1) * STEP, fn: 'update', args: [o] });
  if (k === 150) steps.push({ frame: (k + 1) * STEP, fn: 'unstart' });
  if (k === 25) steps.push({ frame: (k + 1) * STEP, fn: 'lightoff' });
  if (k === 180) steps.push({ frame: (k + 1) * STEP, fn: 'chute' });
  if (k === 60) steps.push({ frame: (k + 1) * STEP, fn: 'gear' });
  if (k === 170) steps.push({ frame: (k + 1) * STEP, fn: 'chime' });
}
steps.push({ frame: 201 * STEP, fn: 'silence' });
const cases = [{ name: 'mission', input: { seed: SEED, steps }, output: runScript(createSR71Sound, steps, SEED) }];
report(writeGolden('audio/sr71sound.json', { module: 'audio/sr71sound', seed: SEED, cases }));
