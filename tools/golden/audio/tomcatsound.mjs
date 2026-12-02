#!/usr/bin/env node
// Golden for game/js/units/air/tomcatsound.js (the player's F-14A: two TF30s, afterburner zones, the huffer, the stall,
// wind, the warning tones) on a fresh Sfx and the recording AudioContext: a scripted start, take-off and fight, with
// the one-shots (bang, light-off, every click, the chime). The Rust test (native/crates/ngc-audio/tests/aircraft.rs)
// replays the steps on ngc_audio::tomcatsound.
//   node tools/golden/audio/tomcatsound.mjs
import { writeGolden, report, game } from '../lib.mjs';
import { runScript } from './_support/script.mjs';

const { createTomcatSound } = await game('units/air/tomcatsound.js');
const SEED = 19800411, STEP = 768;
const steps = [{ frame: 0, fn: 'sfx.init' }];
for (let k = 0; k < 200; k++) {
  const t = k * 0.016, ramp = Math.min(1, t / 1.5);
  const o = {
    n: [ramp * 0.95, Math.max(0, ramp - 0.2) * 0.95], ab: [k > 100 && k < 160 ? Math.min(1, (k - 100) / 30) : 0, k > 110 && k < 160 ? Math.min(1, (k - 110) / 30) : 0],
    tas: k > 90 ? (k - 90) * 2 : 0, inside: k > 40, canopy: k < 70 ? 1 : 0, on: k < 190 ? 1 : 0.5, start: [k < 20, k >= 20 && k < 40],
    stalled: [k > 165 && k < 175, false], shaker: k > 140 && k < 150 ? 0.7 : 0, lowAlt: k > 120 && k < 130, fire: k > 176 && k < 182,
    rwr: k > 150 && k < 160 ? 2 : k > 130 && k < 140 ? 1 : 0, cart: k < 60,
  };
  steps.push({ frame: (k + 1) * STEP, fn: 'update', args: [o] });
  if (k === 166) steps.push({ frame: (k + 1) * STEP, fn: 'bang', args: [] });
  if (k === 22) steps.push({ frame: (k + 1) * STEP, fn: 'lightoff' });
  if (k === 5) ['toggle', 'button', 'handle', 'lever', 'guard', 'crank', 'thumb'].forEach((kind, i) => steps.push({ frame: (k + 1 + i) * STEP, fn: 'click', args: [kind] }));
  if (k === 50) steps.push({ frame: (k + 1) * STEP, fn: 'chime' });
  if (k === 51) steps.push({ frame: (k + 1) * STEP, fn: 'click', args: [] });
}
steps.sort((a, b) => a.frame - b.frame);
steps.push({ frame: 201 * STEP, fn: 'bang', args: [0.5] });
steps.push({ frame: 202 * STEP, fn: 'silence' });
const cases = [{ name: 'sortie', input: { seed: SEED, steps }, output: runScript(createTomcatSound, steps, SEED) }];
report(writeGolden('audio/tomcatsound.json', { module: 'audio/tomcatsound', seed: SEED, cases }));
