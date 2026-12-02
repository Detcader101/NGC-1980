#!/usr/bin/env node
// Golden for game/js/jetcockpit.js update(J, ctl, dt, S) and press(id): the moving parts of the F/A-18A cockpit over
// the update script of _support/jetcockpit-script.mjs (shared with models/canvas-jetcockpit.mjs). The cockpit is built
// as models/jetcockpit.mjs builds it (the canvases from the stub; their drawings are the other golden's). Per step:
// every object in traverse order (visible + the 16 matrixWorld elements), each lamp (a colour lamp's material colour
// as linear r, g, b; a caption lamp's face, on / off), the gear handle's and the APU READY light's colours, the hover
// frame (visible, matrixAutoUpdate, matrix), and the values the cockpit drew from Math.random (the HUD's and the DDIs'
// flicker) in order. performance.now() runs on the step's clock. Rust: tests/jetupdate.rs.
import { useThree, game, writeGolden, report, seedRandom } from '../lib.mjs';
import { installCanvasStub } from './_support/canvas-stub.mjs';
import { steps, live, plainJ } from './_support/jetcockpit-script.mjs';

useThree();
installCanvasStub();
let clock = 0;
performance.now = () => clock;
seedRandom(1981);
const base = Math.random;
let drawn = null;   // the values the cockpit's own code drew (not three's UUIDs)
Math.random = () => { const v = base(); if (drawn && (new Error().stack.split('\n')[2] || '').includes('/jetcockpit.js')) drawn.push(v); return v; };

const THREE = await import('three');
const JC = await game('jetcockpit.js');
const C = JC.buildJetCockpit();
const g = C.group;
const circle = r => { let o = null; g.traverse(x => { if (x.isMesh && x.geometry.type === 'CircleGeometry' && x.geometry.parameters.radius === r && x.material.isMeshBasicMaterial && !x.material.map) o = x; }); return o; };
const gearRed = circle(0.012), apuReady = circle(0.009);
let hov = null; g.traverse(o => { if (o.isLineSegments) hov = o; });
const rgb = c => [c.r, c.g, c.b];

function walk() {
  g.updateMatrixWorld(true);
  const objects = [], lamps = [];
  g.traverse(o => {
    const i = objects.length;
    objects.push({ visible: o.visible, m: o.matrixWorld.elements.slice() });
    if (o.userData.cap) lamps.push([i, o.material.map === o.userData.tOn]);
    else if (o.userData.on && o.userData.on.isColor) lamps.push([i, rgb(o.material.color)]);
  });
  return { objects, lamps, gearRed: rgb(gearRed.material.color), apuReady: rgb(apuReady.material.color), hover: { visible: hov.visible, auto: hov.matrixAutoUpdate, matrix: hov.matrix.elements.slice() } };
}

const cases = [];
const b = walk();
cases.push({ name: 'build', input: {}, output: { objects: b.objects.length, lamps: b.lamps, gearRed: b.gearRed, apuReady: b.apuReady } });
for (const [k, st] of steps.entries()) {
  for (const id of st.press || []) C.press(id);
  clock = st.now;
  const { J, ctl, S } = live(THREE, st);
  drawn = [];
  C.update(J, ctl, st.dt, S);
  const random = drawn; drawn = null;
  cases.push({ name: `step-${k}`, input: { dt: st.dt, now: st.now, press: st.press || [], J: plainJ(THREE, st), ctl: st.ctl, S: st.S }, output: { ...walk(), random } });
}
report(writeGolden('models/jetcockpit-update.json', { module: 'game/js/jetcockpit.js buildJetCockpit update / press: the moving parts, lamps, hover frame', cases }));
