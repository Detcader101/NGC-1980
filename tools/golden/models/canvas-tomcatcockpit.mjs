#!/usr/bin/env node
// Golden for the F-14A cockpits' drawings (game/js/units/air/tomcatcockpit.js, both seats): every canvas on a
// recording canvas (tools/golden/canvas/_support/tape.mjs).
//   canvases        every canvas the build made, in creation order, by the name the port gives it (a gauge's face,
//                   pre-rendered into its own canvas, is `<gauge>.face`: not a texture, the drawImage source)
//   build <name>    each canvas's tape after buildTomcatCockpit() (the panel art, consoles, lamps, the AoA indexer and
//                   the faces are drawn; the HUD, the CRTs, the gauges, the tapes and the caution panel are still blank)
//   step-<k>        the update script of _support/tomcatcockpit-script.mjs (shared with models/tomcatcockpit-update.mjs);
//                   per step the canvases the update drew on and what it drew (the calls since the step began: every
//                   redraw starts by clearing or filling the whole canvas and sets every state it uses, so it is the
//                   canvas now; the one exception, the RIO's right console, gets its CHAFF / FLARE window drawn over
//                   the static art), and the values the cockpit drew from Math.random in order (the pedal shaker, the
//                   CRTs' flicker, the DDD's clutter)
// performance.now() (the lamps' blink, the RWR's launch blink, the HUD's SHOOT and stall cues, the VDI's furrows, the
// DDD's sweep, the failing-avionics flicker) runs on the step's clock; new Date() (both clocks) reads CLOCK (10:08:30).
// Rust: native/crates/ngc-models-air/tests/canvas_tomcatcockpit.rs.
import { useThree, game, writeGolden, report, seedRandom } from '../lib.mjs';
import { installCanvasTape, tapeOf } from '../canvas/_support/tape.mjs';
import { CLOCK, steps, live, plainA } from './_support/tomcatcockpit-script.mjs';

const made = installCanvasTape();
let clock = 0;
performance.now = () => clock;
const RealDate = Date;
globalThis.Date = class extends RealDate { constructor(...a) { super(...(a.length ? a : [2026, 10, 10, ...CLOCK])); } };
seedRandom(1980);
const base = Math.random;
let drawn = null;
Math.random = () => { const v = base(); if (drawn && (new Error().stack.split('\n')[2] || '').includes('/tomcatcockpit.js')) drawn.push(v); return v; };

useThree();
const THREE = await import('three');
const TC = await game('units/air/tomcatcockpit.js');
const first = made.length;
const C = TC.buildTomcatCockpit();
const cvs = made.slice(first);

// ---- names, in creation order
const lamp = k => [`lamp.${k}.off`, `lamp.${k}.on`];
const idx = k => [`idx.${k}.on`, `idx.${k}.off`];
const gauge = (k, face = true) => face ? [`gauge.${k}`, `gauge.${k}.face`] : [`gauge.${k}`];
const names = [
  'hud', 'panelArt', 'crt.vdi', 'crt.hsd',
  ...['mc', 'wheels', 'altlo', 'launch', 'acm', 'sweep', 'hook', 'fireL', 'fireR'].flatMap(lamp), ...['hi', 'on', 'lo'].flatMap(idx),
  'caut', 'consoleL', 'consoleR', 'rioArt', 'tid', 'rect.navRead', 'dddArt', 'crt.ddd',
  ...['stt', 'tws', 'rws', 'pd', 'pulse', 'acm'].map(k => 'rio.' + k).flatMap(lamp), 'rect.uhfRemote', 'rect.fuelTot',
  ...['LAUNCH', 'SAM', 'AAA', 'AI', 'CW', 'MSL'].map(k => 'threat.' + k).flatMap(lamp), 'kneeL', ...lamp('rio.mc'), 'armament', 'ecm',
  ...['ph', 'sp', 'sw'].map(k => 'rio.' + k).flatMap(lamp), 'rioConsoleL', 'rioConsoleR',
  ...gauge('asi'), ...gauge('sweep'), ...gauge('gmeter'), ...gauge('flap'), ...gauge('alt'), ...gauge('vsi'), ...gauge('adi', false), ...gauge('clock'),
  ...gauge('nozL'), ...gauge('nozR'), 'rect.tapeRPM', 'rect.tapeTIT', 'rect.tapeFUEL FLOW', ...gauge('hyd'), ...gauge('lox'), ...gauge('cabin'),
  ...gauge('ralt'), ...gauge('bdhi'), ...gauge('oil'), ...gauge('rwr', false), 'rect.aoa', 'rect.gearInd', 'rect.fuel',
  ...gauge('rasi'), ...gauge('ralt2'), ...gauge('radi', false), ...gauge('rclk'), ...gauge('rbdhi'), ...gauge('rrwr', false),
].map(n => 'tomcatcockpit.' + n);
if (names.length !== cvs.length) throw new Error(`${cvs.length} canvases made, ${names.length} named`);
const byName = new Map(names.map((n, i) => [n, cvs[i]]));

const cases = [];
cases.push({ name: 'canvases', input: {}, output: { names, sizes: cvs.map(c => [c.width, c.height]) } });
for (const [n, c] of byName) cases.push({ name: `build ${n}`, input: { clock: CLOCK }, output: tapeOf(c) });

const watched = new Set(cvs);
for (const [k, st] of steps.entries()) {
  if (st.press) C.press(st.press);
  clock = st.now;
  const { A, ctl, S } = live(THREE, st);
  const before = new Map(cvs.map(c => [c, tapeOf(c).ops.length]));
  const extra = made.length;
  drawn = [];
  C.update(A, ctl, st.dt, S);
  const random = drawn; drawn = null;
  for (const c of made.slice(extra)) if (!watched.has(c) && tapeOf(c).ops.length) throw new Error(`step ${k}: a canvas made during the update was drawn on`);
  const draws = [];
  for (const [n, c] of byName) { const t = tapeOf(c); if (t.ops.length > before.get(c)) draws.push([n, { width: t.width, height: t.height, ops: t.ops.slice(before.get(c)) }]); }
  cases.push({ name: `step-${k}`, input: { dt: st.dt, now: st.now, press: st.press || null, clock: CLOCK, A: plainA(THREE, st), ctl: st.ctl, S: st.S }, output: { draws, random } });
}
report(writeGolden('models/canvas-tomcatcockpit.json', { module: 'game/js/units/air/tomcatcockpit.js buildTomcatCockpit (both seats): every canvas drawn, after the build and after each update', cases }));
