#!/usr/bin/env node
// Golden for the F/A-18A cockpit's drawings (game/js/jetcockpit.js, with units/defence/cm.js drawRwr's 'alr' scope):
// every canvas on a recording canvas (tools/golden/canvas/_support/tape.mjs).
//   canvases        every canvas the build made, in creation order, by the name the port gives it
//   build <name>    each canvas's tape after buildJetCockpit() (the panel art and the consoles are drawn, the caption
//                   lamps' faces; the displays and the HUD are still blank)
//   step-<k>        the update script of _support/jetcockpit-script.mjs (shared with models/jetcockpit-update.mjs); per
//                   step the canvases the update drew on and what it drew (the calls since the step began: every
//                   redraw fills or clears the whole canvas first, so it is the canvas now), and the values the cockpit
//                   drew from Math.random in order (the HUD's and the DDIs' flicker)
// performance.now() (the CHK page's and the EFD's blink, the threat lights' launch flash, the HUD's SHOOT / TERRAIN /
// PULL UP cues) runs on the step's clock. No S.drawMap: the HI's moving map (the world drawn under the HSI) is not
// the cockpit's. Rust: native/crates/ngc-models-air/tests/canvas_jetcockpit.rs.
import { useThree, game, writeGolden, report, seedRandom } from '../lib.mjs';
import { installCanvasTape, tapeOf } from '../canvas/_support/tape.mjs';
import { steps, live, plainJ } from './_support/jetcockpit-script.mjs';

const made = installCanvasTape();
let clock = 0;
performance.now = () => clock;
seedRandom(1981);
const base = Math.random;
let drawn = null;
Math.random = () => { const v = base(); if (drawn && (new Error().stack.split('\n')[2] || '').includes('/jetcockpit.js')) drawn.push(v); return v; };

useThree();
const THREE = await import('three');
const JC = await game('jetcockpit.js');
const first = made.length;
const C = JC.buildJetCockpit();
const cvs = made.slice(first);
const lamp = k => [`lamp.${k}.off`, `lamp.${k}.on`];
const names = ['panelArt', ...['ddiL', 'ddiR', 'hi', 'ufc', 'efd', 'stby', 'caut', 'gearLights', 'rwr', 'threat', 'adv'].map(k => 'disp.' + k), 'hud',
  ...['fireL', 'fireR', 'mc', 'apu'].flatMap(lamp), 'consoleL', 'consoleR'].map(n => 'jetcockpit.' + n);
if (names.length !== cvs.length) throw new Error(`${cvs.length} canvases made, ${names.length} named`);
const byName = new Map(names.map((n, i) => [n, cvs[i]]));

const cases = [];
cases.push({ name: 'canvases', input: {}, output: { names, sizes: cvs.map(c => [c.width, c.height]) } });
for (const [n, c] of byName) cases.push({ name: `build ${n}`, input: {}, output: tapeOf(c) });
for (const [k, st] of steps.entries()) {
  for (const id of st.press || []) C.press(id);
  clock = st.now;
  const { J, ctl, S } = live(THREE, st);
  const before = new Map(cvs.map(c => [c, tapeOf(c).ops.length]));
  drawn = [];
  C.update(J, ctl, st.dt, S);
  const random = drawn; drawn = null;
  const draws = [];
  for (const [n, c] of byName) { const t = tapeOf(c); if (t.ops.length > before.get(c)) draws.push([n, { width: t.width, height: t.height, ops: t.ops.slice(before.get(c)) }]); }
  cases.push({ name: `step-${k}`, input: { dt: st.dt, now: st.now, press: st.press || [], J: plainJ(THREE, st), ctl: st.ctl, S: st.S }, output: { draws, random } });
}
report(writeGolden('models/canvas-jetcockpit.json', { module: 'game/js/jetcockpit.js buildJetCockpit: every canvas drawn, after the build and after each update', cases }));
