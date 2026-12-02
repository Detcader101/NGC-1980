#!/usr/bin/env node
// Golden for game/js/units/air/airsound.js (the AI aircraft: TF30 jets, the REAPER's turboprop, the SHAHED swarm's
// moped drone) on a fresh Sfx and the recording AudioContext: a scripted air war around a moving ear, then silence().
// The Rust test (native/crates/ngc-audio/tests/aircraft.rs) replays the steps on ngc_audio::airsound.
//   node tools/golden/audio/airsound.mjs
import { writeGolden, report, game } from '../lib.mjs';
import { runScript } from './_support/script.mjs';

const { createAirSound } = await game('units/air/airsound.js');
const SEED = 19800411, STEP = 768;
const eng = (n, ab) => ({ eng: [{ n, ab }, { n: n * 0.98 }] });
const steps = [{ frame: 0, fn: 'sfx.init' }];
for (let k = 0; k < 120; k++) {
  const t = k * 0.016, ear = { x: 0, y: 5, z: 3 * t };
  const units = [
    { type: 'escort', sim: eng(0.8 + 0.2 * Math.sin(t), k > 60 ? 0.7 : 0), p: { x: -500 + 300 * t, y: 200, z: 50 }, v: { x: 300, y: 0, z: 0 } },
    { type: 'escort', sim: eng(0.6, 0), p: { x: 200, y: 150, z: -100 }, v: { x: 0, y: 0, z: 250 } },
    { type: 'shrike', sim: { eng: [{ n: 0.9 }] }, p: { x: 100, y: 80, z: 400 - 200 * t }, v: { x: 0, y: 0, z: -200 } },
    { type: 'escort', sim: eng(1, 1), p: { x: 300, y: 100, z: 0 }, v: { x: 0, y: 0, z: 0 }, dead: true },
    { type: 'escort', p: { x: 30, y: 10, z: 0 }, v: { x: 0, y: 0, z: 0 } },                      // no sim: not a jet voice
    { type: 'reaper', sim: { eng: [{ n: 0.7 }] }, p: { x: -100, y: 300, z: 100 }, v: { x: 40, y: 0, z: 0 } },
    { type: 'reaper', sim: { eng: [{ n: 0.5 }] }, p: { x: 500, y: 300, z: 100 }, v: { x: -40, y: 0, z: 0 } },
    { type: 'shahed', p: { x: 60 - 40 * t, y: 50, z: 60 }, v: { x: -50, y: 0, z: 0 } },
    { type: 'shahed', p: { x: 90, y: 55, z: 80 }, v: { x: -50, y: 0, z: 0 }, dying: k > 80 },
    { type: 'shahed', p: { x: 700, y: 55, z: 80 }, v: { x: -50, y: 0, z: 0 } },
  ];
  steps.push({ frame: (k + 1) * STEP, fn: 'update', args: k % 30 === 29 ? [units, ear, false] : [units, ear] });
}
steps.push({ frame: 121 * STEP, fn: 'silence' });
const cases = [{ name: 'airwar', input: { seed: SEED, steps }, output: runScript(createAirSound, steps, SEED) }];
report(writeGolden('audio/airsound.json', { module: 'audio/airsound', seed: SEED, cases }));
