#!/usr/bin/env node
// Golden for game/js/units/air/sr71cockpit.js update(A, inp, dt, extra): the moving parts of the SR-71A cockpits
// (throttle levers, stick, rudder pedals) and the caption lamps' colours over the script of
// _support/sr71cockpit-script.mjs (shared with models/canvas-sr71cockpit.mjs). The cockpit is built as
// models/sr71cockpit.mjs builds it. Per step: every object in traverse order (visible + the 16 matrixWorld elements)
// and each lamp's material colour (linear r, g, b). Rust: tests/sr71update.rs.
import { useThree, game, writeGolden, report } from '../lib.mjs';
import { installCanvasStub } from './_support/canvas-stub.mjs';
import { steps, live, plainA } from './_support/sr71cockpit-script.mjs';

useThree();
installCanvasStub();
globalThis.document.createElementNS ||= () => ({ addEventListener() {}, removeEventListener() {}, src: '' });
const THREE = await import('three');
const SC = await game('units/air/sr71cockpit.js');
const C = SC.buildSR71Cockpit();
const g = C.group;
function walk() {
  g.updateMatrixWorld(true);
  const objects = [], lamps = [];
  g.traverse(o => { const i = objects.length; objects.push({ visible: o.visible, m: o.matrixWorld.elements.slice() }); if (o.name.startsWith('lamp_')) lamps.push([i, o.name.slice(5), [o.material.color.r, o.material.color.g, o.material.color.b]]); });
  return { objects, lamps };
}
const cases = [];
cases.push({ name: 'build', input: {}, output: { objects: walk().objects.length } });
for (const [k, st] of steps.entries()) {
  const { A, inp, extra } = live(THREE, st);
  C.update(A, inp, st.dt, extra);
  cases.push({ name: `step-${k}`, input: { dt: st.dt, A: plainA(THREE, st), inp: st.inp, extra: st.extra }, output: walk() });
}
report(writeGolden('models/sr71cockpit-update.json', { module: 'game/js/units/air/sr71cockpit.js buildSR71Cockpit update: the moving parts and lamps', cases }));
