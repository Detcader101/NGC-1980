#!/usr/bin/env node
// Golden for game/js/units/air/c130audio.js (four T56s turning 54H60 propellers, the GTC, exhaust, wind; inside the
// flight deck and outside with distance and Doppler) on a fresh Sfx and the recording AudioContext: a scripted start,
// a run-up with the props in flat pitch, a take-off and a fly-by, then stop(). The Rust test
// (native/crates/ngc-audio/tests/aircraft.rs) replays the steps on ngc_audio::c130audio.
//   node tools/golden/audio/c130audio.mjs
import { writeGolden, report, game } from '../lib.mjs';
import { runScript } from './_support/script.mjs';

const { createC130Audio } = await game('units/air/c130audio.js');
const SEED = 19800411, STEP = 768;
const steps = [{ frame: 0, fn: 'sfx.init' }];
for (let k = 0; k < 180; k++) {
  const t = k * 0.016;
  const eng = [0, 1, 2, 3].map(i => {
    const N = Math.min(1, Math.max(0, (t - i * 0.2) / 1.0));
    const e = { N, shp: N * 3000 + (k > 80 ? 1500 : 0), torque: N * 12000 + (k > 80 ? 6000 : 0), run: N > 0.6 };
    if (k < 60) e.beta = 10 + i; else if (k < 90) e.beta = 30;
    return e;
  });
  if (k < 10) eng.length = 2;                                     // engines not yet reported: the defaults
  const outside = k > 110;
  const o = { eng, tas: k > 90 ? (k - 90) * 1.5 : 0, inside: !outside, dist: outside ? Math.abs(300 - (k - 110) * 9) + 20 : undefined,
    vr: outside ? (k < 143 ? 120 : -120) : undefined, level: k > 170 ? 0.5 : undefined, gtc: k < 40 ? Math.min(1, t * 2) : 0, bleed: k < 30,
    pans: k > 150 && k < 160 ? [-1, -0.5, 0.5, 1] : undefined };
  for (const key of Object.keys(o)) if (o[key] === undefined) delete o[key];
  steps.push({ frame: (k + 1) * STEP, fn: 'update', args: [o] });
}
steps.push({ frame: 181 * STEP, fn: 'stop' });
const cases = [{ name: 'herc', input: { seed: SEED, steps }, output: runScript(createC130Audio, steps, SEED) }];
report(writeGolden('audio/c130audio.json', { module: 'audio/c130audio', seed: SEED, cases }));
