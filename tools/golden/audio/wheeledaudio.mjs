#!/usr/bin/env node
// Golden for game/js/units/wheeled/wheeledaudio.js (WheeledAudio: the wheeled vehicles' engines, driveline, tyres,
// surfaces, wind, starter, horn and one-shots) on a fresh Sfx and the recording AudioContext. Two instances, as
// motorpool.js makes them (`own` and `nearA`, both on sfx.master): updates before setEnabled (no-ops) and with no look;
// the own vehicle driven through the M151 (crank, idle, the gears, horn, a slide on tarmac, gravel, mud, sand, wading,
// impact / grind / blowout / stall events, inside), the M35 (diesel, boost, low range, reverse, a gear past the box),
// the Beetle (air-cooled) and the Hilux (civilian, inside: muffled; no battery: no horn); the near one heard at a
// distance (beyond 400 m too); setEnabled(false) and dispose().
// The update reads only these fields of the look and the sim: look { rpm, running, kmh, horn }; sim { spec { id,
// engine { diesel, aircooled }, gearbox { ratios, reverse }, wheels }, eng { thr, boost, starter }, solver { w[1] },
// gear, range, wheels [{ contact, ts { slide, slipV }, surf, depthW, r }], battery, events [{ e, speed }] }. The steps
// carry a flat description of those (the spec's fields copied from the game's own spec, WHEELED[id].spec); the JS gets
// the real spec object, the Rust test the copied fields.
// The Rust test (native/crates/ngc-audio/tests/modules.rs) replays the steps on ngc_audio::wheeledaudio.
//   node tools/golden/audio/wheeledaudio.mjs
import { writeGolden, report, game } from '../lib.mjs';
import { runScript } from './_support/script.mjs';

const { WheeledAudio } = await game('units/wheeled/wheeledaudio.js');
const { WHEELED } = await game('units/wheeled/index.js');
const SEED = 19800411, STEP = 768;
const simOf = d => {
  const spec = WHEELED[d.spec.id].spec;
  return {
    spec, eng: { thr: d.thr, boost: d.boost, starter: d.starter }, solver: { w: [0, d.w1] }, gear: d.gear, range: d.range,
    wheels: d.wheels.map(w => ({ contact: w.contact, ts: { slide: w.slide, slipV: w.slipV }, surf: w.surf, depthW: w.depthW, r: w.r })),
    battery: d.battery, events: d.events,
  };
};
const make = sfx => {
  const A = {};
  return {
    make: which => { A[which] = new WheeledAudio(sfx.ctx, sfx.master); },
    enable: (which, on) => A[which].setEnabled(on),
    update: (which, L, d, dt, inside, distance) => A[which].update(L, simOf(d), dt, inside, distance),
    dispose: which => A[which].dispose(),
  };
};
const specOf = id => { const s = WHEELED[id].spec; return { id, diesel: !!s.engine.diesel, aircooled: !!s.engine.aircooled, ratios: s.gearbox.ratios, reverse: s.gearbox.reverse, wheels: s.wheels.length }; };
const wheels = (n, o) => Array.from({ length: n }, (_, i) => ({ contact: true, slide: 0, slipV: 0, surf: 0, depthW: 0, r: 0.37, ...o, ...(o.per ? o.per(i) : {}) })).map(w => { delete w.per; return w; });

const steps = [{ frame: 0, fn: 'sfx.init' }, { frame: 0, fn: 'make', args: ['own'] }, { frame: 0, fn: 'make', args: ['near'] }];
const D = (id, o) => ({ spec: specOf(id), thr: 0, boost: 0, starter: false, w1: 0, gear: 0, range: 'H', wheels: wheels(specOf(id).wheels, {}), battery: 1, events: [], ...o });
const L0 = { rpm: 0, running: false, kmh: 0, horn: false };
// not enabled yet: nothing
steps.push({ frame: STEP, fn: 'update', args: ['own', L0, D('m151', {}), 0.016, false, 0] });
steps.push({ frame: STEP, fn: 'enable', args: ['own', true] });
steps.push({ frame: STEP, fn: 'update', args: ['own', null, D('m151', {}), 0.016, false, 0] });   // no look: nothing
let k = 2;
const push = (which, L, d, inside = false, distance = 0) => steps.push({ frame: k * STEP, fn: 'update', args: [which, L, d, 0.016, inside, distance] });
// --- the M151
for (let i = 0; i < 260; i++, k++) {
  const ph = i < 30 ? 'crank' : i < 50 ? 'idle' : i < 160 ? 'drive' : i < 200 ? 'off' : 'wade';
  const rpm = ph === 'crank' ? 150 + i * 5 : ph === 'idle' ? 800 : ph === 'drive' ? 1200 + ((i - 50) % 28) * 90 : ph === 'off' ? 2400 : 1800;
  const gear = ph === 'drive' ? 1 + Math.floor((i - 50) / 28) : ph === 'off' ? 3 : ph === 'wade' ? 1 : 0;
  const kmh = ph === 'drive' ? (i - 50) * 0.8 : ph === 'off' ? 70 - (i - 160) * 0.6 : ph === 'wade' ? 8 : 0;
  const surf = ph === 'off' ? (i < 170 ? 2 : i < 180 ? 7 : i < 190 ? 5 : 4) : ph === 'wade' ? 5 : 0;
  const slide = i >= 140 && i < 150 ? 0.8 : ph === 'off' && i % 13 < 3 ? 0.4 : 0;
  const events = i === 120 ? [{ e: 'impact', speed: 3 }] : i === 125 ? [{ e: 'grind', gear: 2 }] : i === 130 ? [{ e: 'blowout' }] : i === 135 ? [{ e: 'impact', speed: 40 }, { e: 'scrape', speed: 4 }] : i === 255 ? [{ e: 'drowned' }] : [];
  push('own', { rpm, running: ph !== 'crank', kmh: i === 100 ? -kmh : kmh, horn: i >= 60 && i < 75 },
    D('m151', { thr: ph === 'drive' ? 0.3 + 0.7 * Math.abs(Math.sin(i * 0.05)) : ph === 'off' ? 0.6 : 0.1, starter: ph === 'crank', w1: rpm / 60 * 2 * Math.PI / Math.max(1, [0, 6.42, 3.55, 1.84, 1][gear] || 1) / 5,
      gear, range: 'H', battery: 1, events,
      wheels: wheels(4, { surf, slide, slipV: slide ? 3 + i % 4 : 0, depthW: ph === 'wade' ? 0.1 + (i - 200) * 0.01 : 0, per: w => ({ contact: !(ph === 'off' && i % 17 === 0 && w < 2) && !(i === 158) }) }) }),
    i >= 230 && i < 245, 0);
}
// --- the M35: diesel, boost, low range, reverse, a gear past the box
for (let i = 0; i < 140; i++, k++) {
  const gear = i < 20 ? 0 : i < 40 ? -1 : i < 100 ? 1 + Math.floor((i - 40) / 12) : i < 120 ? 6 : 2;
  const rpm = i < 20 ? 650 : 900 + (i % 12) * 150;
  push('own', { rpm, running: true, kmh: gear < 0 ? -6 : i * 0.5, horn: i > 125 },
    D('m35', { thr: i < 20 ? 0 : 0.8, boost: i < 20 ? undefined : Math.min(1, (i - 20) / 60), w1: -rpm / 300, gear, range: i >= 40 && i < 70 ? 'L' : 'H', battery: 1, wheels: wheels(6, { r: 0.55, surf: i < 70 ? 1 : 6 }) }),
    i >= 100, 0);
}
// --- the Beetle, then the Hilux (inside: muffled; a flat battery: no horn), then the engine off
for (let i = 0; i < 60; i++, k++) push('own', { rpm: 900 + i * 40, running: true, kmh: i, horn: i > 40 }, D('beetle', { thr: 0.5, w1: 20 + i, gear: 2, battery: 1, wheels: wheels(4, { r: 0.33, surf: i < 30 ? 3 : 8 }) }), i > 30, 0);
for (let i = 0; i < 60; i++, k++) push('own', { rpm: 1800, running: i < 50, kmh: 50, horn: true }, D('hilux', { thr: 0.4, w1: 40, gear: 4, battery: i < 30 ? 1 : 0.01, wheels: wheels(4, { r: 0.35, surf: 0, contact: i % 20 > 2 }) }), true, 0);
steps.push({ frame: k * STEP, fn: 'enable', args: ['own', false] });
// --- the near one (another vehicle, at a distance; never inside)
k = 50;
steps.push({ frame: k * STEP, fn: 'enable', args: ['near', true] });
for (let i = 0; i < 200; i++, k++) {
  const d = i < 150 ? 105 - i * 0.6 : 420;
  steps.push({ frame: k * STEP, fn: 'update', args: ['near', { rpm: 1400, running: true, kmh: 40, horn: i === 30 }, D('landrover', { thr: 0.5, w1: 35, gear: 3, battery: 1, wheels: wheels(4, { r: 0.4, surf: 0 }) }), 0.016, false, d] });
}
steps.push({ frame: k * STEP, fn: 'enable', args: ['near', false] });
steps.push({ frame: (k + 1) * STEP, fn: 'dispose', args: ['near'] });
steps.sort((a, b) => a.frame - b.frame);   // the two instances' steps interleaved by time (a stable sort)
const cases = [{ name: 'motorpool', input: { seed: SEED, steps }, output: runScript(make, steps, SEED) }];
report(writeGolden('audio/wheeledaudio.json', { module: 'audio/wheeledaudio', seed: SEED, cases }));
