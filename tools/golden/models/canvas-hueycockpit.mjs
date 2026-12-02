#!/usr/bin/env node
// Golden for the UH-1H cockpit's drawings (game/js/hueycockpit.js, the hi-fi cockpit, with hueysight.js's two and
// units/defence/cm.js drawRwr): every canvas on a recording canvas (tools/golden/canvas/_support/tape.mjs).
//   canvases        every canvas the build made, in creation order, by the name the port gives it (the gauge faces
//                   pre-rendered into their own canvas are `<gauge>.face`: not textures, drawImage sources)
//   build <name>    each canvas's tape after buildHueyCockpit() (the gauges, the caution panel and the compass are
//                   still blank: the first update draws them)
//   step-<k>        the update script of models/hueycockpit.mjs (shared: _support/hueycockpit-script.mjs), then more
//                   steps for the radar warning scope's strobes and the M130 counters; per step the canvases the
//                   update drew on and what it drew (the calls since the step began: every redraw starts by
//                   clearing or filling the whole canvas and sets every state it uses, so it is the canvas now)
// performance.now() (the failing-avionics flicker, the scope's blink) runs on the step's clock; new Date() (the panel
// clock) reads CLOCK (10:08:30). Rust: native/crates/ngc-models-air/tests/canvas_hueycockpit.rs.
import { useThree, game, writeGolden, report } from '../lib.mjs';
import { installCanvasTape, tapeOf } from '../canvas/_support/tape.mjs';
import { CLOCK, st, steps as scriptSteps } from './_support/hueycockpit-script.mjs';

const made = installCanvasTape();
let clock = 0;
performance.now = () => clock;
const RealDate = Date;
globalThis.Date = class extends RealDate { constructor(...a) { super(...(a.length ? a : [2026, 10, 10, ...CLOCK])); } };

useThree();
await game('heli.js');   // hueycockpit.js and heli.js import each other; heli.js first
const CP = await game('hueycockpit.js');
const { CAPTIONS } = await game('heli.js');

const first = made.length;
const ck = CP.buildHueyCockpit();
const cvs = made.slice(first);

// ---- names, in creation order (the port's canvas_names, plus the gauge faces)
const GAUGES = ['asi', 'adi', 'alt', 'rmi', 'ts', 'vsi', 'cdi', 'clk', 'asi2', 'adi2', 'alt2', 'rmi2', 'vsi2', 'ralt', 'tach', 'n1',
  'tq', 'egt', 'xop', 'xot', 'eop', 'eot', 'fp', 'dcv', 'load', 'sload', 'acv', 'fuel'];
const NOFACE = new Set(['adi', 'adi2', 'rmi', 'rmi2']);
const lamp = k => [`lamp.${k}.off`, `lamp.${k}.on`];
const names = [
  'compass', 'panelArt', ...lamp('fire'), ...lamp('rpm'), ...lamp('mc'), ...lamp('rpm2'), 'rwr', ...lamp('lock'), ...lamp('msl'), ...lamp('las'),
  'm130', 'apr39Legend', 'pedestalA', 'pedestalB', 'caution', 'overhead', 'breakers', 'collectivePlacard',
  ...GAUGES.flatMap(k => NOFACE.has(k) ? [`gauge.${k}`] : [`gauge.${k}`, `gauge.${k}.face`]),
].map(n => 'hueycockpit.' + n).concat(['hueysight.decal', 'hueysight.drum']);
if (names.length !== cvs.length) throw new Error(`${cvs.length} canvases made, ${names.length} named`);
const byName = new Map(names.map((n, i) => [n, cvs[i]]));
// the gauges' canvases as the cockpit lists them (canvases(): gauges, caution, pedestals, overhead)
const listed = ck.canvases();
GAUGES.forEach((k, i) => { if (listed[i] !== byName.get(`hueycockpit.gauge.${k}`)) throw new Error(`gauge ${k}: not the cockpit's canvas ${i}`); });
for (const [i, n] of ['caution', 'pedestalA', 'pedestalB', 'overhead'].entries()) if (listed[GAUGES.length + i] !== byName.get('hueycockpit.' + n)) throw new Error(n);

const cases = [];
cases.push({ name: 'canvases', input: {}, output: { names, sizes: cvs.map(c => [c.width, c.height]) } });
for (const [n, c] of byName) cases.push({ name: `build ${n}`, input: { clock: CLOCK }, output: tapeOf(c) });

// ---- the updates: the shared script, then the scope's threats and the dispenser's counters (the scope and the M130
// panel redraw on the update that finds the round-robin slot at 3: steps 15, 19, 23, 27 here)
const T = (kind, brg, lock, locked, firing) => ({ kind, brg, lock, locked, firing });
const scope = (threats, o = {}) => ({ locked: threats.some(t => t.locked && t.kind !== 'M'), launch: threats.some(t => t.kind === 'M'), laser: threats.some(t => t.kind === 'L' && t.firing), threats, ...o });
const THREATS = [T('T', 0.5, 0.4, false, false), T('M', -1.2, 1, false, true), T('S', 2.5, 0.1, false, false), T('L', -2.9, 0.8, true, true), T('A', 1.4, 0.95, true, false), T('W', -0.3, 0, false, false)];
const cm = (flare, chaff, queue) => ({ flare, chaff, queue: Array(queue).fill(1) });
const extra = [];
for (let i = 0; i < 4; i++) extra.push({ dt: 0.016, now: 4000 + i * 16, S: st({ hdg: 0.8, rwr: scope(THREATS.slice(0, 2)), cm: cm(30, 30, 0) }) });
for (let i = 0; i < 4; i++) extra.push({ dt: 0.016, now: 5000 + i * 16, S: st({ hdg: 0.8 - i * 0.1, rwr: scope(THREATS), cm: cm(7, 12, i ? 1 : 0) }) });   // update 20: t 5.048 s, blink on
for (let i = 0; i < 4; i++) extra.push({ dt: 0.016, now: 5200 + i * 50, S: st({ hdg: -2.2, rwr: scope(THREATS.slice(1)), cm: cm(0, 3, 0) }) });       // update 24: t 5.35 s, blink off
for (let i = 0; i < 4; i++) extra.push({ dt: 0.05, now: 6000 + i * 50, S: st({ volts: 15, ac: false, rwr: scope(THREATS), cm: cm(0, 3, 0) }) });       // update 28: unpowered
const all = [...scriptSteps(CAPTIONS), ...extra];
for (const [k, s] of all.entries()) {
  if (s.press) ck.press(s.press);
  if (s.frame) { ck.group.position.set(...s.frame.slice(0, 3)); ck.group.rotation.set(...s.frame.slice(3, 6)); } else { ck.group.position.set(0, 0, 0); ck.group.rotation.set(0, 0, 0); }
  clock = s.now;
  const before = new Map(cvs.map(c => [c, tapeOf(c).ops.length]));
  ck.update(null, s.dt, s.S);
  const draws = [];
  for (const [n, c] of byName) { const t = tapeOf(c); if (t.ops.length > before.get(c)) draws.push([n, { width: t.width, height: t.height, ops: t.ops.slice(before.get(c)) }]); }
  cases.push({ name: `step-${k}`, input: { dt: s.dt, now: s.now, press: s.press || null, frame: s.frame || null, clock: CLOCK, S: s.S }, output: { draws } });
}
report(writeGolden('models/canvas-hueycockpit.json', { module: 'game/js/hueycockpit.js buildHueyCockpit (hi-fi): every canvas drawn, after the build and after each update', cases }));
