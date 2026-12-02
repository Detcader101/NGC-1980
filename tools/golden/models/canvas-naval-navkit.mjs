#!/usr/bin/env node
// Golden for the drawing half of game/js/units/naval/navkit.js: canvasTex, DecalSheet (the sheet's canvas after a run
// of draws, and the rectangles they return), drawStreak, drawText, drawGlyphs, each on a recording canvas
// (tools/golden/canvas/_support/tape.mjs). Rust: native/crates/ngc-models-naval/src/navkit.rs; test
// tests/canvas_navkit.rs. The worked example of the form: tools/golden/models/gaugekit.mjs.
//
//   node tools/golden/models/canvas-naval-navkit.mjs
import { game, sampler, writeGolden, report } from '../lib.mjs';
import { installCanvasTape, newCanvas, tapeOf } from '../canvas/_support/tape.mjs';
import { setup } from './_support/navalgeo.mjs';
installCanvasTape();
setup();
const N = await game('units/naval/navkit.js');
const SEED = 19800412, r = sampler(SEED);
const cases = [];
const draw = (w, h, f) => { const cv = newCanvas(w, h); f(cv.getContext('2d')); return tapeOf(cv); };
const COLS = ['#e8e8e0', '#151515', 'rgba(230,230,225,0.45)', 'rgba(120,235,255,0.9)', '#e4e4dc'];
const add = (fn, args, w, h, call) => cases.push({ name: `${fn}#${cases.length}`, input: { fn, args, w, h }, output: draw(w, h, call) });

// drawStreak(x, w, h, r, opts): the defaults, then each option (the generator is navkit's rng(seed))
for (const seed of [11, 5, 0, 77]) { const a = [seed, r.range(64, 256), r.range(64, 384)]; add('streak', a, 256, 384, c => N.drawStreak(c, a[1], a[2], N.rng(seed))); }
for (const [col, al, n] of [[[92, 70, 52], 0.55, 4], [[120, 62, 30], 0.6, 4], [[10, 5, 3], 0.85, 7], [[200, 180, 160], 1, 0]]) {
  const a = [r.int(1, 99), r.range(64, 256), r.range(64, 384), col, al, n];
  add('streakFull', a, 256, 384, c => N.drawStreak(c, a[1], a[2], N.rng(a[0]), { col, a: al, n }));
}
// drawText(x, w, h, txt, opts)
for (const t of ['44', 'ALBATROSS', '36', '']) { const a = [t, r.range(64, 1024), r.range(32, 256)]; add('text', a, 1024, 256, c => N.drawText(c, a[1], a[2], t)); }
for (const [font, color, shadow, size, align, family, stretch] of [
  ['bold', '#e4e4dc', '#1a1a1a', 0.62, 'center', 'Liberation Sans, Arial, sans-serif', 1],
  ['bold', '#e8e8e0', '#151515', 0.95, 'center', 'Liberation Sans, Arial, sans-serif', 0.9],
  ['italic', 'rgba(225,225,215,0.5)', null, 0.55, 'left', 'monospace', 1.3],
  ['bold', '#fff', '', 0.333, 'right', 'Arial', 0.75],
]) {
  const a = ['DORIS MILLER', r.range(64, 1024), r.range(32, 256), { font, color, shadow, size, align, family, stretch }];
  add('textFull', a, 1024, 256, c => N.drawText(c, a[1], a[2], a[0], a[3]));
}
// drawGlyphs(x, w, h, r, opts)
for (const seed of [19, 29, 3, 4]) { const a = [seed, r.range(64, 1024), r.range(32, 256)]; add('glyphs', a, 1024, 256, c => N.drawGlyphs(c, a[1], a[2], N.rng(seed))); }
for (const [rows, color] of [[1, 'rgba(30,34,40,0.9)'], [3, 'rgba(120,235,255,0.9)'], [2, '#123'], [4, 'rgba(130,240,255,0.95)']]) {
  const a = [r.int(1, 99), r.range(16, 1024), r.range(16, 256), rows, color];
  add('glyphsFull', a, 1024, 256, c => N.drawGlyphs(c, a[1], a[2], N.rng(a[0]), { rows, color }));
}
// canvasTex(w, h, draw): the canvas the texture is made from (the draw callback gets its size)
for (const [w, h] of [[256, 96], [33, 7]]) {
  const t = N.canvasTex(w, h, (c, cw, ch) => { c.fillStyle = '#3d4044'; c.fillRect(0, 0, cw, ch); c.fillStyle = '#fff'; c.fillRect(cw / 3, ch / 3, cw / 7, ch / 9); });
  cases.push({ name: `canvasTex#${cases.length}`, input: { fn: 'canvasTex', w, h }, output: tapeOf(t.image) });
}
// DecalSheet: a run of draws (cells, spans past the row's end, sheets of other grids) and what each returns
for (const [size, cols, rows, draws] of [
  [1024, 8, 8, [[0, 2, 1, 'text', '44'], [3, 1, 2, 'streak', 11], [16, 8, 1, 'text', 'ALBATROSS'], [24, 1, 3, 'streak', 5], [26, 1, 3, 'glyphs', 9]]],
  [512, 4, 4, [[0, 4, 1, 'glyphs', 19], [4, 4, 1, 'glyphs', 29], [13, 2, 2, 'streak', 3]]],
  [300, 3, 5, [[7, 1, 1, 'text', 'X'], [2, 3, 1, 'streak', 2]]],
]) {
  const sheet = new N.DecalSheet(size, cols, rows), rects = [];
  for (const [i0, sx, sy, what, arg] of draws) {
    rects.push(sheet.draw(i0, sx, sy, (x, w, h) => {
      if (what === 'text') N.drawText(x, w, h, arg); else if (what === 'streak') N.drawStreak(x, w, h, N.rng(arg)); else N.drawGlyphs(x, w, h, N.rng(arg));
    }));
  }
  cases.push({ name: `sheet#${cases.length}`, input: { fn: 'sheet', size, cols, rows, draws }, output: { rects, tape: tapeOf(sheet.cv) } });
}
report(writeGolden('models/canvas-naval-navkit.json', { module: 'units/naval/navkit.js (canvas)', seed: SEED, cases }));
