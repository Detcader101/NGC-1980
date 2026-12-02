#!/usr/bin/env node
// Golden for game/js/units/defence/sound.js (the air defence units: bursts of automatic fire per gun type, heavy
// rounds, whine, launches, the LANCE's charge / beam / vent, the cockpit lock / launch warning) on a fresh Sfx and the
// recording AudioContext: calls before the context exists (no-ops), then a scripted engagement and silence().
// The Rust test (native/crates/ngc-audio/tests/modules.rs) replays the steps on ngc_audio::defencesound.
//   node tools/golden/audio/defencesound.mjs
import { writeGolden, report, game } from '../lib.mjs';
import { runScript } from './_support/script.mjs';

const { createDefenceSound } = await game('units/defence/sound.js');
const SEED = 19800411, STEP = 768;
const steps = [{ frame: 0, fn: 'warn', args: [1, 0.5] }, { frame: 0, fn: 'burst', args: [75, 0.4, 1] }, { frame: 0, fn: 'sfx.init' }];
for (let k = 0; k < 160; k++) {
  const f = (k + 1) * STEP, t = k * 0.016;
  // the brain's end-of-update pair, every frame
  const mode = k < 20 ? 0 : k < 50 ? 1 : k < 80 ? 2 : k < 100 ? 3 : k < 120 ? 1 : 0;
  steps.push({ frame: f, fn: 'warn', args: k % 7 === 3 ? [mode] : [mode, Math.min(1, t)] });
  const st = k < 30 ? 0 : k < 70 ? 1 : k < 110 ? 2 : 0;
  steps.push({ frame: f, fn: 'laser', args: [st, st === 1 ? (k - 30) / 40 : 1, k > 95 && k < 100 ? 0.01 : 0.2 + 0.6 * Math.abs(Math.sin(t))] });
  if (k === 5) steps.push({ frame: f, fn: 'burst', args: [75, 0.6, 0.8, { band: 1800, tone: 75 }] });
  if (k === 12) steps.push({ frame: f, fn: 'burst', args: [75, 0.3, 0.5, { band: 2400, tone: 75, q: 0.7 }] });
  if (k === 20) steps.push({ frame: f, fn: 'burst', args: [56, 0.5, 0.6, { band: 1100, tone: 56 }] });
  if (k === 28) steps.push({ frame: f, fn: 'burst', args: [10, 0.8, 0.9, { band: 700, tone: 40, q: 1.2 }] });
  if (k === 33) steps.push({ frame: f, fn: 'burst', args: [75, 0.4, 0.01] });                       // too far: nothing
  if (k === 36) steps.push({ frame: f, fn: 'burst', args: [30, 0.2, 0.7] });                        // the default options
  if (k === 40) steps.push({ frame: f, fn: 'thud', args: [0.7] });
  if (k === 45) steps.push({ frame: f, fn: 'whine', args: [0.6] });
  if (k === 47) steps.push({ frame: f, fn: 'whine', args: [0.9, 300, 1200, 0.8] });
  if (k === 60) steps.push({ frame: f, fn: 'launch', args: [0.8] });
  if (k === 62) steps.push({ frame: f, fn: 'launch', args: [0.01] });
  if (k === 115) steps.push({ frame: f, fn: 'vent', args: [0.5] });
}
steps.push({ frame: 161 * STEP, fn: 'silence' });
const cases = [{ name: 'engagement', input: { seed: SEED, steps }, output: runScript(createDefenceSound, steps, SEED) }];
report(writeGolden('audio/defencesound.json', { module: 'audio/defencesound', seed: SEED, cases }));
