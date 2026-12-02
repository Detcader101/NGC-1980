#!/usr/bin/env node
// Golden for game/js/audio.js (class Sfx: the cue buffers, the generic engine, the UH-1H's rotor and turbine, the
// ground-vehicle motor, the one-shots, the Hornet's jet, seeker and gun) on the recording AudioContext of
// _support/ctx.mjs. Each case is a script: a list of steps { frame, fn, args } run on a fresh Sfx (Math.random seeded
// as below, the clock at frame / 48000 s), and the tape the calls left. The Rust test
// (native/crates/ngc-audio/tests/sfx.rs) runs the same steps on ngc_audio::sfx::Sfx and compares the tapes; the cue
// buffers' samples are compared value by value.
//
// setTimeout (alarm's second blip): the exporter keeps the callbacks, due at the context time they were set plus
// their delay, and runs those due before each step's calls (in the order they were set); the Rust port keeps them
// the same way and runs them in Sfx::run_timers.
//   node tools/golden/audio/sfx.mjs
import { writeGolden, report, seedRandom, game } from '../lib.mjs';
import { installAudio, setFrame, tapeOfCtx, bufferData } from './_support/ctx.mjs';

installAudio();
const timers = [];
let now = () => 0;
globalThis.setTimeout = (fn, ms) => { timers.push({ fn, due: now() + ms / 1000 }); };
const { Sfx } = await game('audio.js');
const SEED = 19800411, STEP = 768;   // 16 ms: six render quanta

function run(steps) {
  const R = seedRandom(SEED);
  try {
    const sfx = new Sfx();
    now = () => sfx.ctx.currentTime;
    for (const s of steps) {
      if (sfx.ctx) {
        setFrame(sfx.ctx, s.frame);
        // the timers due by now, in the order they were set
        for (let i = 0; i < timers.length; i++) if (timers[i].due <= sfx.ctx.currentTime) { const [tm] = timers.splice(i--, 1); tm.fn(); }
      }
      const r = sfx[s.fn](...(s.args || []));
      if (s.fn === 'peak' && r !== 0) throw new Error('peak of a recording context is 0');
    }
    timers.length = 0;
    return { sfx, tape: tapeOfCtx(sfx.ctx), randomCalls: R.calls };
  } finally { R.restore(); }
}

const cases = [];
const add = (name, steps) => { const { tape, randomCalls } = run(steps); cases.push({ name, input: { seed: SEED, steps }, output: { tape, randomCalls } }); };

// ---- the UH-1H: a start, the rotor coming up, a hover, a climb out and cruise, a low-rpm horn, the cockpit view,
// a parked Huey fading with distance, engine(0) when it is gone
{
  const steps = [{ frame: 0, fn: 'init' }];
  let f = 0;
  const clamp01 = x => Math.max(0, Math.min(1, x));
  for (let k = 0; k < 420; k++) {
    f = (k + 1) * STEP;
    const t = k * STEP / 48000;
    const n1 = clamp01(t / 3) * 0.95 + (k > 300 ? 0.03 * Math.sin(k * 0.2) : 0);
    const nr = clamp01((t - 1) / 3) * (k > 330 && k < 360 ? 0.88 : 1);
    const load = k < 200 ? 0.2 + 0.8 * clamp01((t - 3) / 1) : 1.05 + 0.25 * Math.sin(k * 0.07);
    const o = {
      nr, n1, load, torque: 10 + 38 * clamp01((t - 3) / 2) + (k > 250 ? 6 * Math.sin(k * 0.05) : 0),
      vib: k > 260 ? 0.3 + 0.3 * Math.sin(k * 0.11) : 0.05, horn: nr < 0.93 && nr > 0.1,
      inside: k >= 120 && k < 240, spd: k > 200 ? Math.min(55, (k - 200) * 0.6) : 0,
      on: k < 380 ? 1 : Math.max(0, 1 - (k - 380) / 30),
    };
    steps.push({ frame: f, fn: 'huey', args: [o] });
  }
  steps.push({ frame: f + STEP, fn: 'engine', args: [0] });
  add('huey', steps);
}
// ---- the generic engine (the old mixer), then the Huey taking over from it
{
  const steps = [{ frame: 0, fn: 'init' }];
  for (let k = 0; k < 40; k++) steps.push({ frame: (k + 1) * STEP, fn: 'engine', args: [Math.min(1, k / 20)] });
  steps.push({ frame: 41 * STEP, fn: 'huey', args: [{ nr: 1, n1: 0.9, load: 1, torque: 40, vib: 0.1, horn: false, inside: false, spd: 10, on: true }] });
  steps.push({ frame: 42 * STEP, fn: 'huey', args: [{ nr: 1, n1: 0.9, load: 1, torque: 40, vib: 0.1, horn: true, inside: true, spd: 10, on: 0.5 }] });
  steps.push({ frame: 43 * STEP, fn: 'engine', args: [0] });
  add('engine', steps);
}
// ---- a ground vehicle's motor
{
  const steps = [{ frame: 0, fn: 'init' }];
  for (let k = 0; k < 90; k++) {
    const o = { rpm: k < 10 ? 0 : 700 + 60 * k, load: (k % 30) / 30, cyl: k < 45 ? 6 : undefined, on: k < 80 ? 1 : 0.4, inside: k > 40 && k < 70 };
    steps.push({ frame: (k + 1) * STEP, fn: 'motor', args: [o] });
  }
  steps.push({ frame: 91 * STEP, fn: 'motor', args: [{}] });
  add('motor', steps);
}
// ---- one-shots: blips, noise bursts, booms, the cues (with their cooldowns), the alarm and its timer
{
  const steps = [{ frame: 0, fn: 'init' }];
  const shots = ['shot', 'enemyShot', 'pickup', 'dock', 'rocket', 'bombDrop', 'flak', 'missile', 'thump', 'catShot', 'ui', 'refuel', 'hit', 'alarm'];
  let f = STEP;
  for (const s of shots) { steps.push({ frame: f, fn: s }); f += 4 * STEP; }
  steps.push({ frame: f, fn: 'ui' }); steps.push({ frame: f, fn: 'ui' });                 // inside the cooldown: nothing
  steps.push({ frame: f + 2 * STEP, fn: 'ui' });                                          // 32 ms later: plays
  steps.push({ frame: f + 3 * STEP, fn: 'hit' }); steps.push({ frame: f + 4 * STEP, fn: 'hit' });
  steps.push({ frame: f + 5 * STEP, fn: 'alarm' });                                       // inside its 3 s: nothing
  steps.push({ frame: f + 6 * STEP, fn: 'thump', args: [0.3] }); steps.push({ frame: f + 6 * STEP, fn: 'boom', args: [] });
  steps.push({ frame: f + 7 * STEP, fn: 'boom', args: [1.6] }); steps.push({ frame: f + 8 * STEP, fn: 'blip', args: [300, 10, 0.05] });
  steps.push({ frame: f + 9 * STEP, fn: 'blip', args: [1000, 2000, 0.3, 'triangle', 0.3] }); steps.push({ frame: f + 10 * STEP, fn: 'noiseBurst', args: [500, 900, 0.1, 0.2] });
  steps.push({ frame: f + 11 * STEP, fn: 'peak' });
  steps.push({ frame: f + 260 * STEP, fn: 'alarm' });                                     // 4 s on: plays, with its timer
  steps.push({ frame: f + 290 * STEP, fn: 'shot' });
  add('oneshots', steps);
}
// ---- the Hornet: jet engines spooling up, afterburner, speed, the cockpit, the seeker's modes, the gun
{
  const steps = [{ frame: 0, fn: 'init' }];
  for (let k = 0; k < 200; k++) {
    const n = Math.min(1.05, k / 120), ab = k > 140 && k < 170 ? 1 : 0, spd = k > 100 ? (k - 100) * 2.4 : 0, inside = k > 60, on = k < 190 ? true : 0.5;
    steps.push({ frame: (k + 1) * STEP, fn: 'jet', args: k % 50 === 49 ? [n, ab, spd, inside] : [n, ab, spd, inside, on] });
    if (k % 25 === 5) steps.push({ frame: (k + 1) * STEP, fn: 'seeker', args: [(k / 25 | 0) % 3] });
    if (k === 30 || k === 31 || k === 60) steps.push({ frame: (k + 1) * STEP, fn: 'jetGun', args: [k !== 60] });
  }
  add('jet', steps);
}
// ---- the cue buffers' samples (pure arithmetic on a seeded LCG)
{
  const { sfx } = run([{ frame: 0, fn: 'init' }, { frame: STEP, fn: 'ui' }, { frame: STEP, fn: 'refuel' }, { frame: STEP, fn: 'hit' }]);
  const ids = tapeOfCtx(sfx.ctx).calls.filter(c => c[1] === 'createBuffer').map(c => c[2]);
  ['ui', 'refuel', 'hit'].forEach((k, i) => cases.push({ name: `cueBuffer#${k}`, input: { kind: k, sampleRate: 48000 }, output: bufferData(sfx.ctx, ids[i + 1]) }));
}
report(writeGolden('audio/sfx.json', { module: 'audio/sfx', seed: SEED, cases }));
