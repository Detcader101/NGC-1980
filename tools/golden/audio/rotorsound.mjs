#!/usr/bin/env node
// Golden for game/js/units/air/rotary/rotorsound.js (the AI rotorcraft's voices: CH-46, MV-22, WASP) on a fresh Sfx and
// the recording AudioContext: a scripted fly-by of several aircraft of each kind around a moving ear, with chirps.
// The Rust test (native/crates/ngc-audio/tests/aircraft.rs) replays the steps on ngc_audio::rotorsound.
//   node tools/golden/audio/rotorsound.mjs
import { writeGolden, report, game } from '../lib.mjs';
import { runScript } from './_support/script.mjs';

const { createRotorSound } = await game('units/air/rotary/rotorsound.js');
const SEED = 19800411, STEP = 768;
const steps = [{ frame: 0, fn: 'sfx.init' }];
for (let k = 0; k < 150; k++) {
  const t = k * 0.016, ear = { x: 10 * Math.sin(t), y: 2, z: 0 };
  const list = [
    { kind: 'ch46', x: -300 + 220 * t, y: 60, z: 40, vx: 220 / 2.4, vy: -1.5, vz: 0, nr: 1, load: 1.1 },
    { kind: 'ch46', x: 120, y: 30 - 5 * t, z: -80, vx: 0, vy: -2.5, vz: 18, load: 0.9 },
    { kind: 'ch46', x: 900, y: 80, z: 0 },                                      // out of range
    { kind: 'mv22', x: 50, y: 40, z: 200 - 100 * t, vx: 0, vy: -0.5, vz: -40, nr: 0.95, load: 1.2, nac: 1.57 - 0.3 * t },
    { kind: 'mv22', x: -400, y: 100, z: 300, nac: 0.2 },
    { kind: 'wasp', x: 30, y: 10, z: 30, vx: 5, vz: -5, nr: 0.7, chirp: k % 40 === 10 },
    { kind: 'wasp', x: -60, y: 15, z: 10 - 20 * t, vz: -20, chirp: k === 12 },
  ];
  if (k > 120) list.length = 2;                                                  // most of them gone
  steps.push({ frame: (k + 1) * STEP, fn: 'update', args: [list, ear, 0.016] });
}
steps.push({ frame: 151 * STEP, fn: 'update', args: [[], { x: 0, y: 0, z: 0 }, 0.016, 400] });
const cases = [{ name: 'flyby', input: { seed: SEED, steps }, output: runScript(createRotorSound, steps, SEED) }];
report(writeGolden('audio/rotorsound.json', { module: 'audio/rotorsound', seed: SEED, cases }));
