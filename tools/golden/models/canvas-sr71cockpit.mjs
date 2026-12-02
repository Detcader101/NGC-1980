#!/usr/bin/env node
// Golden for the SR-71A cockpits' drawings (game/js/units/air/sr71cockpit.js, gaugekit.js dials): every canvas on a
// recording canvas (tools/golden/canvas/_support/tape.mjs).
//   canvases        every canvas the build made, in creation order, by the name the port gives it
//   build <name>    each canvas's tape after buildSR71Cockpit() (the caption lamps' legends; the atlas, the viewsight,
//                   the RSO display and the OBC panel are still blank)
//   step-<k>        the update script of _support/sr71cockpit-script.mjs; per step the canvases the update drew on and
//                   what it drew (the calls since the step began). The atlas is redrawn whole, every dial clipped to
//                   its cell (the cells cover it: the redraw is the canvas now); the viewsight strokes its drift lines
//                   without setting a line width, so after its first redraw it draws them at the 1.5 the previous
//                   redraw left (the port carries that as one call ahead of the redraw's own)
// No clock, no random: the clock dial reads the mission time (extra.time). Rust: tests/canvas_sr71cockpit.rs.
import { useThree, game, writeGolden, report } from '../lib.mjs';
import { installCanvasTape, tapeOf } from '../canvas/_support/tape.mjs';
import { steps, live, plainA } from './_support/sr71cockpit-script.mjs';

const made = installCanvasTape();
globalThis.document.createElementNS ||= () => ({ addEventListener() {}, removeEventListener() {}, src: '' });
useThree();
const THREE = await import('three');
const SC = await game('units/air/sr71cockpit.js');
const first = made.length;
const C = SC.buildSR71Cockpit();
const cvs = made.slice(first);
const names = ['atlas', 'lamp.lampUnstL', 'lamp.lampUnstR', 'lamp.lampMC', 'lamp.lampKEAS', 'viewsight', 'rsoDisplay', 'obc'].map(n => 'sr71cockpit.' + n);
if (names.length !== cvs.length) throw new Error(`${cvs.length} canvases made, ${names.length} named`);
const byName = new Map(names.map((n, i) => [n, cvs[i]]));
const cases = [];
cases.push({ name: 'canvases', input: {}, output: { names, sizes: cvs.map(c => [c.width, c.height]) } });
for (const [n, c] of byName) cases.push({ name: `build ${n}`, input: {}, output: tapeOf(c) });
for (const [k, st] of steps.entries()) {
  const { A, inp, extra } = live(THREE, st);
  const before = new Map(cvs.map(c => [c, tapeOf(c).ops.length]));
  C.update(A, inp, st.dt, extra);
  const draws = [];
  for (const [n, c] of byName) { const t = tapeOf(c); if (t.ops.length > before.get(c)) draws.push([n, { width: t.width, height: t.height, ops: t.ops.slice(before.get(c)) }]); }
  cases.push({ name: `step-${k}`, input: { dt: st.dt, A: plainA(THREE, st), inp: st.inp, extra: st.extra }, output: { draws } });
}
report(writeGolden('models/canvas-sr71cockpit.json', { module: 'game/js/units/air/sr71cockpit.js buildSR71Cockpit: every canvas drawn, after the build and after each update', cases }));
