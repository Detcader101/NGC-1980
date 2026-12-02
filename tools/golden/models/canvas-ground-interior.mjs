#!/usr/bin/env node
// Golden for the wheeled vehicles' instrument panels (game/js/units/wheeled/interior.js buildInterior: the panel
// canvas and its background canvas, PANELS.m151 / .m35 / .civ drawn) and the cab's lamp glow (cabin.js glowTex), on
// recording canvases. Per vehicle: the build (Math.random seeded around it: the background's paint wear), then a
// script of update(look, dt, inside): whether the panel was redrawn and the calls the redraw added to its canvas
// (each redraw draws the background over the last one), with the context state left by the last drawing where it is
// not a new canvas's (`leak`). Rust: native/crates/ngc-models-ground/tests/canvas_ground.rs.
//   node tools/golden/models/canvas-ground-interior.mjs
import { useThree, game, writeGolden, report } from '../lib.mjs';
import { tapeOf } from '../canvas/_support/tape.mjs';
import { setupCanvases } from './_support/groundcanvas.mjs';

useThree();
const C = setupCanvases();
const THREE = await import('three');
const IN = await game('units/wheeled/interior.js');
const CB = await game('units/wheeled/cabin.js');
const { WHEELED } = await game('units/wheeled/index.js');
const M151 = await game('units/wheeled/m151model.js');
const M35 = await game('units/wheeled/m35model.js');

const DEFAULTS = { fillStyle: '#000000', strokeStyle: '#000000', lineWidth: 1, lineCap: 'butt', lineJoin: 'miter', miterLimit: 10, lineDashOffset: 0, font: '10px sans-serif', textAlign: 'start', textBaseline: 'alphabetic', globalAlpha: 1, globalCompositeOperation: 'source-over' };
const leak = x => Object.fromEntries(Object.entries(DEFAULTS).filter(([k, v]) => x[k] !== v).map(([k]) => [k, x[k]]));
const base = { steer: 0, throttle: 0, brake: 0, clutch: 0, handbrake: 0, gear: 0, range: 'H', fwd: false, horn: false, wheels: [] };
const LOOKS = [
  { kmh: 0, odo: 0, fuel: 0.9, temp: 18, oil: 0, rpm: 0, air: 0, battery: 1, running: false, gen: false, lights: false, starter: false, ignition: true, dmg: { fire: 0 } },
  { kmh: 37.5, odo: 12345.6, fuel: 0.55, temp: 82.4, oil: 42, rpm: 1850, air: 95, battery: 0.98, running: true, gen: true, lights: true, starter: false, ignition: true, dmg: { fire: 0 }, fwd: true, gear: 2 },
  { kmh: -8.2, odo: 987654321.4, fuel: 0.04, temp: 112.5, oil: 5, rpm: 3300, air: 41, battery: 0.3, running: true, gen: false, lights: false, starter: true, ignition: true, dmg: { fire: 0.4 }, gear: -1, range: 'L' },
  { kmh: 140, odo: 1609.34 * 99999.9, fuel: 1.2, temp: -5, oil: 95, rpm: 4100, air: 160, battery: 0.6, running: false, gen: true, lights: true, starter: false, ignition: false, dmg: null },
  { kmh: 64.2, odo: 3.3, fuel: 0.5, temp: 101, oil: 7.9, rpm: 2600, air: 59.9, battery: 0.51, running: false, gen: false, lights: false, starter: false, ignition: true, dmg: { fire: 0 } },
];
// [look, dt, inside]
const STEPS = [[0, 0.016, false], [1, 0.016, true], [2, 0.05, true], [2, 0.05, true], [3, 0.2, true], [4, 0.3, false], [4, 0.01, true], [0, 1, true]];
const cases = [];
let glow = false;
for (const type of ['m151', 'm35', 'landrover', 'hilux', 'beetle', 'lada']) {
  const spec = WHEELED[type].spec, mil = type === 'm151' || type === 'm35';
  const model = type === 'm151' ? M151.buildM151Mesh() : type === 'm35' ? M35.buildM35Mesh() : { group: new THREE.Group() };
  let I;
  const { canvases: [cv] } = C.record(cases, `interior ${type}`, [`interior.${type}`, `interior.${type}.bg`], () => { I = IN.buildInterior(spec, model); }, { type });
  if (!glow) {   // the glow canvas: made once per process, by the first cab with lamps
    const V = { T: { mil }, spec, type, seats: spec.seats, sim: { battery: 1, eng: { running: false }, speed: 0, lights: false }, inp: { ignition: true, fwd: false, range: 'H' }, dmg: { state: { fire: 0, tyres: [] }, extinguish: () => true }, key: () => {} };
    C.record(cases, 'cabin', ['cabin.glow'], () => { const cab = CB.createCabin(V, { say: () => {}, sfx: {}, fx: {} }); cab.attach(model, I); }, { type });
    glow = true;
  }
  const x = cv.getContext('2d');
  let seen = tapeOf(cv).ops.length;
  const steps = [];
  for (const [li, dt, inside] of STEPS) {
    const before = leak(x);
    I.update({ ...base, ...LOOKS[li] }, dt, inside);
    const ops = tapeOf(cv).ops, added = ops.slice(seen);
    seen = ops.length;
    steps.push({ redrawn: added.length > 0, ops: added, leak: added.length ? before : {} });
  }
  cases.push({ name: `interior ${type} steps`, input: { looks: LOOKS, steps: STEPS }, output: { steps } });
}
report(writeGolden('models/canvas-ground-interior.json', { module: 'units/wheeled/interior.js + cabin.js (canvas)', cases }));
