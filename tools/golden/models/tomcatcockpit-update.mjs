#!/usr/bin/env node
// Golden for game/js/units/air/tomcatcockpit.js update(A, ctl, dt, S) and press(id): the moving parts of both F-14A
// cockpits over the update script of _support/tomcatcockpit-script.mjs (shared with models/canvas-tomcatcockpit.mjs).
// The cockpit is built as models/tomcatcockpit.mjs builds it (the canvases from the stub; their drawings are the
// other golden's). Per step: every object in traverse order (visible + the 16 matrixWorld elements; the RIO's baked
// head poses, crewfig.js figures built on the first update in the front seat, are left out of the walk and recorded
// as the index of the one shown), each caption lamp's face (on / off), the gear handle's light colour (linear r, g,
// b), the hover frame's matrix, and the values the cockpit drew from Math.random (the rudder pedals' shaker; the CRT
// flicker and the DDD's clutter draw too, so the draw golden records the same) in order.
// performance.now() runs on the step's clock; new Date() reads CLOCK (10:08:30). Rust: tests/tomcatupdate.rs.
import { useThree, game, writeGolden, report, seedRandom } from '../lib.mjs';
import { installCanvasStub } from './_support/canvas-stub.mjs';
import { CLOCK, steps, live, plainA } from './_support/tomcatcockpit-script.mjs';

useThree();
installCanvasStub();
let clock = 0;
performance.now = () => clock;
const RealDate = Date;
globalThis.Date = class extends RealDate { constructor(...a) { super(...(a.length ? a : [2026, 10, 10, ...CLOCK])); } };
seedRandom(1980);
const base = Math.random;
let drawn = null;   // the values the cockpit's own code drew (not three's UUIDs, not crewfig.js)
Math.random = () => { const v = base(); if (drawn && (new Error().stack.split('\n')[2] || '').includes('/tomcatcockpit.js')) drawn.push(v); return v; };

const THREE = await import('three');
const TC = await game('units/air/tomcatcockpit.js');
const C = TC.buildTomcatCockpit();
const g = C.group;
const isPose = o => o.name === 'rioPerson';
const gearRed = (() => { let r = null; g.traverse(o => { if (o.isMesh && o.geometry.type === 'CircleGeometry' && o.geometry.parameters.radius === 0.012 && o.material.isMeshBasicMaterial && !o.material.map) r = o; }); return r; })();
let hov = null; g.traverse(o => { if (o.isLineSegments) hov = o; });
let rioFig = null; g.traverse(o => { if (o.name === 'rioFig') rioFig = o; });

function walk() {
  g.updateMatrixWorld(true);
  const objects = [], lamps = [];
  const visit = o => {
    if (isPose(o)) return;
    const i = objects.length;
    objects.push({ visible: o.visible, m: o.matrixWorld.elements.slice() });
    if (o.userData.tOn) lamps.push([i, o.material.map === o.userData.tOn]);
    for (const ch of o.children) visit(ch);
  };
  visit(g);
  const poses = rioFig.children.filter(isPose);
  return { objects, lamps, gearRed: [gearRed.material.color.r, gearRed.material.color.g, gearRed.material.color.b], hover: { visible: hov.visible, matrix: hov.matrix.elements.slice() }, rioPose: poses.length ? poses.findIndex(p => p.visible) : null, poses: poses.length };
}

const cases = [];
const b = walk();
cases.push({ name: 'build', input: { clock: CLOCK }, output: { objects: b.objects.length, lamps: b.lamps, gearRed: b.gearRed } });
for (const [k, st] of steps.entries()) {
  if (st.press) C.press(st.press);
  clock = st.now;
  const { A, ctl, S } = live(THREE, st);
  drawn = [];
  C.update(A, ctl, st.dt, S);
  const random = drawn; drawn = null;
  cases.push({ name: `step-${k}`, input: { dt: st.dt, now: st.now, press: st.press || null, clock: CLOCK, A: plainA(THREE, st), ctl: st.ctl, S: st.S }, output: { ...walk(), random, tidRange: C.tidRange } });
}
report(writeGolden('models/tomcatcockpit-update.json', { module: 'game/js/units/air/tomcatcockpit.js buildTomcatCockpit update / press: the moving parts, lamps, hover frame', cases }));
