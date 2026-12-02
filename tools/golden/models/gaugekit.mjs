#!/usr/bin/env node
// Golden for game/js/units/air/gaugekit.js, the steam-gauge drawing kit: the worked example of a canvas port.
// Each case calls one kit function on a recording canvas (tools/golden/canvas/_support/tape.mjs) and keeps the tape;
// the Rust test (native/crates/ngc-models-air/tests/gaugekit.rs) makes the same call on ngc_canvas::Ctx2d.
//   node tools/golden/models/gaugekit.mjs
import { useThree, game, sampler, writeGolden, report } from '../lib.mjs';
import { newCanvas, tapeOf } from '../canvas/_support/tape.mjs';

useThree();
const K = await game('units/air/gaugekit.js');
const SEED = 19800411, r = sampler(SEED);
const cases = [];
const draw = (w, h, f) => { const cv = newCanvas(w, h); f(cv.getContext('2d')); return tapeOf(cv); };
const COLS = ['#f2f2ea', '#e8281a', 'rgba(255,200,0,0.6)', '#3c8c3c', '#ecebe2'];
const add = (fn, args, w, h, call) => cases.push({ name: `${fn}#${cases.length}`, input: { fn, args, w, h }, output: draw(w, h, call) });

// pure helpers
{
  const p2 = [], lin = [], clamp = [];
  for (let i = 0; i < 60; i++) {
    const a = [r.range(20, 128), r.range(0, 128), r.range(-400, 400), r.range(0, 256), r.range(0, 256)];
    p2.push({ a, three: K.P2(a[0], a[1], a[2]), five: K.P2(a[0], a[1], a[2], a[3], a[4]) });
    const l = [r.range(-50, 50), r.range(-180, 180), r.range(60, 500), r.range(-180, 400), r.range(-200, 700)];
    lin.push({ a: l, v: K.lin(l[0], l[1], l[2], l[3])(l[4]) });
    const c = [r.range(-2, 2), r.range(-1, 0), r.range(0, 1)];
    clamp.push({ a: c, v: K.clamp(c[0], c[1], c[2]) });
  }
  cases.push({ name: 'pure', input: {}, output: { p2, lin, clamp, TAU: K.TAU, D2R: K.D2R, SANS: K.SANS, MONO: K.MONO } });
}
// txt: the defaults, then every argument
for (const [t, size] of [['ALT', 14], ['KNOTS', 11.5], ['0', 20.49], ['x100', 9.5], ['', 12], ['RPM %', 0.4]]) {
  const a = [t, r.range(0, 128), r.range(0, 128), r.pick(COLS), size];
  add('txt', a, 128, 128, c => K.txt(c, ...a));
}
for (const [align, font, bold] of [['left', 'SANS', true], ['right', 'MONO', false], ['center', 'MONO', true], ['left', 'SANS', false]]) {
  const a = ['FUEL', r.range(0, 128), r.range(0, 128), r.pick(COLS), r.range(6, 30), align, font, bold];
  add('txtFull', a, 128, 128, c => K.txt(c, a[0], a[1], a[2], a[3], a[4], a[5], K[a[6]], a[7]));
}
for (const W of [64, 128, 200]) add('faceBg', [W], W, W, c => K.faceBg(c, W));
add('faceBgCol', [96, '#101820'], 96, 96, c => K.faceBg(c, 96, '#101820'));
for (let i = 0; i < 6; i++) { const a = [64, r.range(-200, 200), r.range(-200, 400), r.pick(COLS), r.range(30, 60), r.range(1, 8)]; add('band', a, 128, 128, c => K.band(c, ...a)); }
for (let i = 0; i < 6; i++) { const a = [64, r.range(-360, 360), r.pick(COLS), r.range(20, 50), r.range(50, 62), r.range(0.5, 5)]; add('radial', a, 128, 128, c => K.radial(c, ...a)); }
for (let i = 0; i < 5; i++) { const a = [r.pick([48, 64, 100]), r.range(-360, 720), r.range(20, 90)]; add('needle', a, 200, 200, c => K.needle(c, ...a)); }
for (let i = 0; i < 5; i++) { const a = [64, r.range(-360, 360), r.range(20, 60), r.pick(COLS), r.range(2, 9), r.range(0, 0.4), r.range(40, 90), r.range(40, 90)]; add('needleFull', a, 128, 128, c => K.needle(c, ...a)); }
add('hub', [64], 128, 128, c => K.hub(c, 64));
add('hubR', [50, 0.14], 100, 100, c => K.hub(c, 50, 0.14));
add('offFlag', [128], 128, 128, c => K.offFlag(c, 128));
add('offFlagFull', [160, 'NAV', 0.62, 0.4, 0.2], 160, 160, c => K.offFlag(c, 160, 'NAV', 0.62, 0.4, 0.2));
for (let i = 0; i < 4; i++) { const a = [r.range(0, 60), r.range(0, 60), r.range(10, 60), r.range(6, 24)]; add('barber', a, 128, 128, c => K.barber(c, ...a)); }
// dialFace: the faces as the cockpits ask for them (a map is lin(v0, a0, v1, a1))
const DIALS = [
  { W: 128, map: [0, -135, 100, 135], v0: 0, v1: 100, minor: 5, major: 20, bands: [[0, 60, '#3c8c3c'], [60, 85, '#d8b020'], [85, 100, '#c8281a']], reds: [92], labels: [[0, '0'], [20, '2'], [40, '4'], [60, '6'], [80, '8'], [100, '10']], title: 'RPM|% x10' },
  { W: 200, map: [0, 0, 8, 320], v0: 0, v1: 8, minor: 0.5, major: 1, labels: [[0, '0'], [2, '2'], [4, '4'], [6, '6'], [8, '8']], lr: 0.6, ls: 0.16, title: 'G', ty: 1.5, ts: 0.2 },
  { W: 96, map: [-10, -150, 30, 150], v0: -10, v1: 30, minor: 2, major: 10, reds: [-6, 26], lr: 0, ls: 0 },        // zero = absent, as `||` reads it
  { W: 128, map: [200, 20, 1000, 340], v0: 200, v1: 1000, minor: 50, major: 200, bands: [[450, 600, '#c8281a']], labels: [[200, '2'], [600, '6'], [1000, '10']], title: '' },
  { W: 64, map: [0, -90, 1, 90], v0: 0, v1: 1, minor: 0.1, major: 0.5, title: 'OIL|PRESS|PSI' },
];
for (const d of DIALS) {
  const { W, map, ...o } = d;
  cases.push({ name: `dialFace#${cases.length}`, input: { fn: 'dialFace', w: W, h: W, map, o }, output: draw(W, W, c => K.dialFace(c, W, { ...o, map: K.lin(...map) })) });
}
for (const [value, digits] of [[1980, 5], [0, 3], [-12.4, 4], [123456.5, 4], [7.5, 1], [99999.6, 5], [42, 0], [8.49, 2]]) {
  const a = [r.range(0, 30), r.range(0, 30), r.range(30, 90), r.range(12, 30), value, digits];
  add('drum', a, 128, 64, c => K.drum(c, ...a));
}
add('drumCol', [4, 4, 60, 18, 3050, 5, '#ffcc00', '#201000'], 128, 64, c => K.drum(c, 4, 4, 60, 18, 3050, 5, '#ffcc00', '#201000'));
report(writeGolden('models/gaugekit.json', { module: 'models/gaugekit', seed: SEED, cases }));
