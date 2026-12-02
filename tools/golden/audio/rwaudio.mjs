#!/usr/bin/env node
// Golden for game/js/units/runaway/rwaudio.js (RwAudio: the RUNAWAY ground forces, the striders' servos and feet,
// the hover tanks' fans and coilgun, the MBTs' engines and tracks, the machine speech, the gunfire) on a fresh Sfx and
// the recording AudioContext. Made as groundwar.js makes it (new RwAudio(sfx.ctx, sfx.master), out.gain 0.7), then a
// scripted war: the listener every frame (a non-finite ear kept out), loops() every 0.1 s from a changing set of units
// (near, far, out of range, non-finite fields, missing fields, both MBT types), every event kind with its variants
// (every ammo, pen false, stumbles, big blasts, every chirp kind, an unknown kind, an event without x, out of range,
// non-finite), and loops([]) at the end.
// JSON cannot carry NaN or Infinity: a step's number written as the string 'NaN' / 'Infinity' is that number
// (converted before the call; the Rust test does the same); a field left out is undefined.
// The Rust test (native/crates/ngc-audio/tests/modules.rs) replays the steps on ngc_audio::rwaudio.
//   node tools/golden/audio/rwaudio.mjs
import { writeGolden, report, game } from '../lib.mjs';
import { runScript } from './_support/script.mjs';

const { RwAudio } = await game('units/runaway/rwaudio.js');
const SEED = 19800411, STEP = 768;
const nn = v => (v === 'NaN' ? NaN : v === 'Infinity' ? Infinity : v);
const fix = o => Object.fromEntries(Object.entries(o).map(([k, v]) => [k, nn(v)]));
const make = sfx => {
  let R = null;
  return {
    make: () => { R = new RwAudio(sfx.ctx, sfx.master); R.out.gain.value = 0.7; },
    listener: (x, y, z) => R.listener(nn(x), nn(y), nn(z)),
    loops: us => R.loops(us.map(fix)),
    event: e => R.event(fix(e)),
  };
};

const steps = [{ frame: 0, fn: 'sfx.init' }, { frame: 0, fn: 'make' }];
const ammo = ['xm7', 'needle', 'rifle', 'mg', 'law', 'tankgun', 'mbt120', 'mbt125', 'coil120', 'grenade'];
const chirps = ['ack', 'contact', 'bound', 'lost', 'up', 'down', 'babble'];
for (let k = 0; k < 220; k++) {
  const f = (k + 1) * STEP, t = k * 0.016;
  // the ear walks along x; once a non-finite ear (kept out)
  steps.push({ frame: f, fn: 'listener', args: k === 40 ? ['NaN', 1.7, 0] : [-20 + k * 0.5, 1.7, 3 * Math.sin(t)] });
  if (k % 6 === 0) {
    const us = [];
    const ph = Math.floor(k / 36);
    us.push({ kind: 'strider', x: 10, y: 2, z: 5, servo: 0.4 + 0.5 * Math.abs(Math.sin(t * 2)), fan: 0, speed: 2, engine: 0, charge: 1, type: undefined });
    if (ph >= 1) us.push({ kind: 'strider', x: 30 - k * 0.1, y: 2, z: -8, servo: 1.2, fan: 0, speed: 4, engine: 0, charge: 1 });
    if (ph >= 1 && ph < 4) us.push({ kind: 'strider', x: 200, y: 2, z: 0, servo: 1.5 });             // out of range
    us.push({ kind: 'hovertank', x: 60, y: 1, z: 40 - k * 0.2, servo: 0, fan: 0.3 + 0.1 * ph, speed: 8, engine: 0, charge: ph === 2 ? Math.min(1, (k - 72) / 30) : ph === 3 ? 1 : 0.2 });
    if (ph >= 2) us.push({ kind: 'hovertank', x: -100, y: 1, z: 80, servo: 0, fan: 0.9, charge: 0.6 });
    us.push({ kind: 'mbt', type: 'm1a2', x: 120, y: 1, z: -30, servo: 0, fan: 0, speed: ph * 2.5, engine: 0.2 + 0.15 * ph, charge: 1 });
    if (ph >= 3) us.push({ kind: 'mbt', type: 't90m', x: -40, y: 1, z: -10, servo: 0, fan: 0, speed: -5, engine: 0.9, charge: 1 });
    if (ph === 4) us.push({ kind: 'strider', x: 'NaN', y: 2, z: 0, servo: 1 }, { kind: 'mbt', type: 't90m', x: 5, y: 1, z: 5, speed: 'NaN', engine: 'Infinity' }, { kind: 'hovertank', x: 8, y: 1, z: 2, fan: 'NaN', charge: 'NaN' });
    if (ph === 5) us.push({ kind: 'mbt', x: 15, y: 1, z: 0 });                                          // no type, no fields
    steps.push({ frame: f, fn: 'loops', args: [us] });
  }
  const ex = -20 + k * 0.5;   // events near the ear
  if (k === 3) steps.push({ frame: f, fn: 'event', args: [{ e: 'step', x: ex + 4, y: 0, z: 2 }] });
  if (k === 5) steps.push({ frame: f, fn: 'event', args: [{ e: 'step', x: ex + 2, y: 0, z: 1, v: 1.8, stumble: 0.8 }] });
  if (k === 7) steps.push({ frame: f, fn: 'event', args: [{ e: 'step', x: ex + 3, z: 1, v: 5 }] });                      // no y: the ear's
  if (k === 9) steps.push({ frame: f, fn: 'event', args: [{ e: 'step', x: ex + 60, y: 0, z: 0 }] });                     // out of range
  for (let i = 0; i < ammo.length; i++) if (k === 12 + i * 4) steps.push({ frame: f, fn: 'event', args: [{ e: 'shot', ammo: ammo[i], x: ex + 30 + i * 20, y: 1, z: -20 }] });
  if (k === 54) steps.push({ frame: f, fn: 'event', args: [{ e: 'blast', x: ex + 80, y: 0, z: 10, big: 1.6 }] });
  if (k === 58) steps.push({ frame: f, fn: 'event', args: [{ e: 'blast', x: ex + 40, y: 0, z: 10 }] });
  if (k === 60) steps.push({ frame: f, fn: 'event', args: [{ e: 'impact', x: ex + 10, y: 0, z: 10, unit: true }] });
  if (k === 61) steps.push({ frame: f, fn: 'event', args: [{ e: 'impact', x: ex + 10, y: 0, z: 10 }] });
  if (k === 64) steps.push({ frame: f, fn: 'event', args: [{ e: 'hit', x: ex + 20, y: 1, z: 0, pen: false }] });
  if (k === 66) steps.push({ frame: f, fn: 'event', args: [{ e: 'hit', x: ex + 20, y: 1, z: 0, pen: true }] });
  if (k === 68) steps.push({ frame: f, fn: 'event', args: [{ e: 'fall', x: ex + 15, y: 1, z: 0 }] });
  if (k === 74) steps.push({ frame: f, fn: 'event', args: [{ e: 'thud', x: ex + 12, y: 1, z: 3 }] });
  if (k === 78) steps.push({ frame: f, fn: 'event', args: [{ e: 'getup', x: ex + 10, y: 1, z: 3 }] });
  if (k === 84) steps.push({ frame: f, fn: 'event', args: [{ e: 'stumble', x: ex + 8, y: 1, z: 3 }] });
  for (let i = 0; i < chirps.length; i++) if (k === 90 + i * 6) steps.push({ frame: f, fn: 'event', args: [{ e: 'chirp', kind: chirps[i], x: ex + 5 + i * 5, y: 1, z: 0 }] });
  if (k === 134) steps.push({ frame: f, fn: 'event', args: [{ e: 'chirp', x: ex + 5, y: 1, z: 0 }] });                    // no kind: 'ack'
  if (k === 138) steps.push({ frame: f, fn: 'event', args: [{ e: 'pd', x: ex + 100, y: 5, z: 0 }] });
  if (k === 142) steps.push({ frame: f, fn: 'event', args: [{ e: 'mainGun', x: ex + 100, y: 5, z: 0 }] });               // a range, no voice
  if (k === 144) steps.push({ frame: f, fn: 'event', args: [{ e: 'backblast', x: ex + 10, y: 1, z: 0 }] });              // no range, no voice
  if (k === 146) steps.push({ frame: f, fn: 'event', args: [{ e: 'chirp', kind: 'contact' }] });                          // no x: full level
  if (k === 150) steps.push({ frame: f, fn: 'event', args: [{ e: 'shot', ammo: 'rifle', x: 'NaN', y: 1, z: 0 }] });      // non-finite: silent
  if (k === 152) steps.push({ frame: f, fn: 'event', args: [{ e: 'step', x: ex + 1, y: 'NaN', z: 0 }] });                // y NaN (not undefined)
  if (k === 154) steps.push({ frame: f, fn: 'event', args: [{ e: 'step', x: ex + 1, y: 0, z: 0, v: 'NaN', stumble: 'NaN' }] });
  if (k === 156) steps.push({ frame: f, fn: 'event', args: [{ e: 'blast', x: ex + 30, y: 0, z: 0, big: 'Infinity' }] });  // burst refuses
  if (k === 158) steps.push({ frame: f, fn: 'event', args: [{ e: 'step', x: ex + 1, y: 0, z: 0, v: -1 }] });
  if (k === 160) steps.push({ frame: f, fn: 'event', args: [{ e: 'shot', ammo: 'coil120', x: ex + 400, y: 1, z: 0 }] });
  if (k === 170) steps.push({ frame: f, fn: 'event', args: [{ e: 'impact', x: ex + 119, y: 0, z: 0 }] });                // k <= 0.01
}
steps.push({ frame: 221 * STEP, fn: 'loops', args: [[]] });
const cases = [{ name: 'war', input: { seed: SEED, steps }, output: runScript(make, steps, SEED) }];
report(writeGolden('audio/rwaudio.json', { module: 'audio/rwaudio', seed: SEED, cases }));
