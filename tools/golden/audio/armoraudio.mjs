#!/usr/bin/env node
// Golden for game/js/units/armor/armoraudio.js (ArmorAudio: the tracked vehicles' diesels, fans and blowers, starter,
// tracks, squeal, rumble, water, wind, the M60's turret hydraulics and gyros, the guns, clicks, hatches, impacts) on a
// fresh Sfx and the recording AudioContext. Two instances made as armorcraft.js makes them (new ArmorAudio(sfx.ctx,
// sfx.master); init()): calls before init (no-ops), init twice; the M60A3 started (cranking, catching), driven
// through range shifts, turning, braking, swimming, with turret power, traverse and the gyros running up, heard
// inside and from a camera at changing distances, firing the main gun inside and outside, the coax and the .50, a
// load, clicks, hatches; the M113 (no turret hydraulics) started and driven, heard from outside with and without a
// camera; impacts big and small, near and far.
// The update reads only these fields of the vehicle: V { hydP, azRate, elRate, gyro } and V.fm { eng { w, running,
// load }, ctl { starter, brake }, range, spr [2], P.TRACK { SPROCKET_R, PITCH }, load [2], mass, out { yawRate, fwd,
// speed }, water { depth }, pos [3] }. The steps carry a flat description (the tracks' SPROCKET_R and PITCH copied from
// the game's own M60A3 / M113A2 parameters); a field left out is undefined (JSON: absent).
// The Rust test (native/crates/ngc-audio/tests/modules.rs) replays the steps on ngc_audio::armoraudio.
//   node tools/golden/audio/armoraudio.mjs
import { writeGolden, report, game } from '../lib.mjs';
import { runScript } from './_support/script.mjs';

const { ArmorAudio } = await game('units/armor/armoraudio.js');
const { M60A3 } = await game('units/armor/m60a3.js');
const { M113A2 } = await game('units/armor/m113.js');
const SEED = 19800411, STEP = 768;
const vOf = d => ({
  hydP: d.hydP, azRate: d.azRate, elRate: d.elRate, gyro: d.gyro,
  fm: {
    eng: { w: d.w, running: d.running, load: d.load }, ctl: { starter: d.starter, brake: d.brake }, range: d.range, spr: d.spr,
    P: { TRACK: { SPROCKET_R: d.sprocketR, PITCH: d.pitch } }, load: d.loadT, mass: d.mass,
    out: { yawRate: d.yawRate, fwd: d.fwd, speed: d.speed }, water: { depth: d.depth }, pos: d.pos,
  },
});
const make = sfx => {
  const A = {};
  return {
    make: which => { A[which] = new ArmorAudio(sfx.ctx, sfx.master); },
    init: which => A[which].init(),
    update: (which, d, veh, o) => A[which].update(vOf(d), veh, o),
    mainGun: which => A[which].mainGun(),
    mg: (which, w) => A[which].mg(w),
    click: (which, ...a) => A[which].click(...a),
    hatch: (which, ...a) => A[which].hatch(...a),
    loaded: which => A[which].loaded(),
    impact: (which, ...a) => A[which].impact(...a),
  };
};
const T60 = M60A3.TRACK, T113 = M113A2.TRACK;
const base = (m60, o) => ({ w: 0, running: false, load: 0, starter: false, brake: 0, range: 'N', spr: [0, 0], sprocketR: m60 ? T60.SPROCKET_R : T113.SPROCKET_R, pitch: m60 ? T60.PITCH : T113.PITCH, loadT: m60 ? [2.6e5, 2.6e5] : [5.5e4, 5.5e4], mass: m60 ? 52600 : 11250, yawRate: 0, fwd: 0, speed: 0, depth: 0, pos: [100, 2, 50], ...o });

const steps = [{ frame: 0, fn: 'sfx.init' }, { frame: 0, fn: 'make', args: ['m60'] }, { frame: 0, fn: 'make', args: ['m113'] }];
// before init: nothing (loaded() reads inside, undefined)
steps.push({ frame: 0, fn: 'update', args: ['m60', base(true, {}), 'm60', {}] }, { frame: 0, fn: 'mainGun', args: ['m60'] }, { frame: 0, fn: 'click', args: ['m60', true] }, { frame: 0, fn: 'loaded', args: ['m60'] }, { frame: 0, fn: 'impact', args: ['m60', true, 50] });
steps.push({ frame: STEP, fn: 'init', args: ['m60'] }, { frame: STEP, fn: 'init', args: ['m60'] });
let k = 2;
// --- the M60A3
for (let i = 0; i < 330; i++, k++) {
  const f = k * STEP;
  const crank = i >= 10 && i < 40, running = i >= 36;
  const w = crank ? 15 + (i - 10) * 2.5 : running ? 80 + 120 * Math.abs(Math.sin(i * 0.03)) : 0;
  const range = i < 60 ? 'N' : i < 150 ? 'L' : i < 160 ? 'N' : i < 250 ? 'H' : 'R';
  const vs = i < 60 ? 0 : i < 250 ? (i - 60) * 0.06 : -2;
  const spr = [vs / T60.SPROCKET_R, vs / T60.SPROCKET_R * (i >= 180 && i < 200 ? 0.6 : 1)];
  const inside = i >= 100 && i < 200;
  const cam = i % 50 < 40 ? { x: 100 + (i % 50) * 3, y: 4, z: 50 } : undefined;
  const d = base(true, {
    w, running, load: running ? 0.2 + 0.6 * Math.abs(Math.sin(i * 0.05)) : 0, starter: crank || (i >= 300 && i < 305), brake: i >= 240 && i < 250 ? 0.8 : i === 251 ? undefined : 0,
    range, spr, yawRate: i >= 180 && i < 200 ? 0.4 : 0.01, fwd: vs, speed: Math.abs(vs), depth: i >= 260 && i < 290 ? 0.8 : 0,
    loadT: i >= 270 && i < 280 ? [1e4, 1e4] : [2.6e5, 2.6e5],
    hydP: i < 70 ? 0 : Math.min(1, (i - 70) / 40), azRate: i >= 120 && i < 140 ? 0.3 : i === 141 ? undefined : 0, elRate: i >= 130 && i < 145 ? -0.05 : 0,
    gyro: i < 110 ? undefined : Math.min(1, (i - 110) / 80),
  });
  if (i === 300) d.running = false;   // a stall: the next start catches again
  steps.push({ frame: f, fn: 'update', args: ['m60', d, 'm60', { inside, cam }] });
  if (i === 45) steps.push({ frame: f, fn: 'click', args: ['m60'] });
  if (i === 50) steps.push({ frame: f, fn: 'click', args: ['m60', true] });
  if (i === 80) steps.push({ frame: f, fn: 'hatch', args: ['m60', false] });
  if (i === 90) steps.push({ frame: f, fn: 'hatch', args: ['m60', true, false] });
  if (i === 95) steps.push({ frame: f, fn: 'mainGun', args: ['m60'] });                       // outside
  if (i === 110) steps.push({ frame: f, fn: 'mainGun', args: ['m60'] });                      // inside: the clangs
  if (i === 125) steps.push({ frame: f, fn: 'loaded', args: ['m60'] });
  if (i === 140) steps.push({ frame: f, fn: 'mg', args: ['m60', 'coax'] });
  if (i === 145) steps.push({ frame: f, fn: 'mg', args: ['m60', 'mg50'] });
  if (i === 210) steps.push({ frame: f, fn: 'mg', args: ['m60', 'coax'] });                   // outside
  if (i === 212) steps.push({ frame: f, fn: 'loaded', args: ['m60'] });                       // outside: nothing
  if (i === 215) steps.push({ frame: f, fn: 'impact', args: ['m60', true, 40] });
  if (i === 220) steps.push({ frame: f, fn: 'impact', args: ['m60', false, 600] });
  if (i === 225) steps.push({ frame: f, fn: 'impact', args: ['m60', 1] });                    // default distance
  if (i === 228) steps.push({ frame: f, fn: 'impact', args: ['m60', true, 5000] });           // the delay capped at 6 s
}
// --- the M113 (interleaved by time below)
const m113 = [{ frame: 60 * STEP, fn: 'init', args: ['m113'] }];
for (let i = 0; i < 200; i++) {
  const crank = i >= 5 && i < 25, running = i >= 22;
  const vs = i < 40 ? 0 : (i - 40) * 0.08;
  const d = base(false, { w: crank ? 20 + i : running ? 100 + i * 0.5 : 0, running, load: 0.5, starter: crank, range: i < 40 ? 'N' : i < 120 ? '1' : '2', spr: [vs / T113.SPROCKET_R, vs / T113.SPROCKET_R], fwd: vs, speed: vs, yawRate: 0.05, pos: [0, 1, 0] });
  m113.push({ frame: (61 + i) * STEP, fn: 'update', args: ['m113', d, 'm113', i < 100 ? { cam: { x: 30 + i, y: 2, z: 0 } } : {}] });
}
steps.push(...m113);
steps.sort((a, b) => a.frame - b.frame);
const cases = [{ name: 'crews', input: { seed: SEED, steps }, output: runScript(make, steps, SEED) }];
report(writeGolden('audio/armoraudio.json', { module: 'audio/armoraudio', seed: SEED, cases }));
