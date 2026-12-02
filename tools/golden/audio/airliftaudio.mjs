#!/usr/bin/env node
// Golden for game/js/units/air/airlift/airliftaudio.js (the airlift: the hook's keeper, the release, the pendant's
// creak, chutes cracking open, the platform's thud, the rollers) on a fresh Sfx and the recording AudioContext: calls
// before the context exists (no-ops), a sling lift with its strain, an extraction drop, and silence().
// The Rust test (native/crates/ngc-audio/tests/modules.rs) replays the steps on ngc_audio::airliftaudio.
//   node tools/golden/audio/airliftaudio.mjs
import { writeGolden, report, game } from '../lib.mjs';
import { runScript } from './_support/script.mjs';

const { createAirliftAudio } = await game('units/air/airlift/airliftaudio.js');
const SEED = 19800411, STEP = 768;
const steps = [{ frame: 0, fn: 'hook' }, { frame: 0, fn: 'strain', args: [0.5] }, { frame: 0, fn: 'sfx.init' }];
for (let k = 0; k < 140; k++) {
  const f = (k + 1) * STEP, t = k * 0.016;
  if (k === 2) steps.push({ frame: f, fn: 'hook' });
  if (k > 4 && k < 70) steps.push({ frame: f, fn: 'strain', args: k % 9 === 0 ? [1.1 + 0.6 * Math.sin(t * 3)] : [k < 20 ? 0.1 : 1.1 + 0.6 * Math.sin(t * 3), k % 11 !== 5] });
  if (k === 70) steps.push({ frame: f, fn: 'strain', args: [0] });
  if (k === 72) steps.push({ frame: f, fn: 'release' });
  if (k === 80) steps.push({ frame: f, fn: 'crack', args: [120] });
  if (k === 82) steps.push({ frame: f, fn: 'crack' });
  if (k === 84) steps.push({ frame: f, fn: 'crack', args: [950] });            // out of earshot: nothing
  if (k > 85 && k < 115) steps.push({ frame: f, fn: 'rollers', args: k % 5 === 0 ? [Math.min(1, (k - 85) / 12)] : [Math.min(1, (k - 85) / 12), 30 + k] });
  if (k === 115) steps.push({ frame: f, fn: 'rollers', args: [0] });
  if (k === 120) steps.push({ frame: f, fn: 'thud', args: [80, 0.9] });
  if (k === 124) steps.push({ frame: f, fn: 'thud', args: [10, 3] });
  if (k === 126) steps.push({ frame: f, fn: 'thud' });
  if (k === 128) steps.push({ frame: f, fn: 'thud', args: [800, 1] });       // too far
}
steps.push({ frame: 141 * STEP, fn: 'silence' });
const cases = [{ name: 'lift-and-drop', input: { seed: SEED, steps }, output: runScript(createAirliftAudio, steps, SEED) }];
report(writeGolden('audio/airliftaudio.json', { module: 'audio/airliftaudio', seed: SEED, cases }));
