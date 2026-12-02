#!/usr/bin/env node
// Golden traces for game/js/units/wheeled/interior.js (buildInterior) and cabin.js (createCabin + attach): for the
// M151A2 and the M35A2 on their models, and the four cars on a bare group (their bodies are civmodel.js), the build
// (every object the two add, with the model's own; the handles: panel, wheel, hands, arms, pedals, levers, park
// brake, every hit box with its id and size, wipers, extinguisher, glow sprites, legs), then a script of
// interior.update / cabin.click / cabin.update / setDriver / setBody (one state with the vehicle placed in the world:
// the arms and legs are aimed through world space), with the labels after each state.
// Rust: native/crates/ngc-models-ground/tests/cabin.rs.
import { useThree, game, writeGolden, report } from '../lib.mjs';
import { installCanvasStub } from './_support/canvas-stub.mjs';
import { recorder } from './_support/groundwalk.mjs';

useThree();
installCanvasStub();
const THREE = await import('three');
const IN = await game('units/wheeled/interior.js');
const CB = await game('units/wheeled/cabin.js');
const { WHEELED } = await game('units/wheeled/index.js');
const M151 = await game('units/wheeled/m151model.js');
const M35 = await game('units/wheeled/m35model.js');

const cases = [];
const looks = [
  { steer: 0.2, throttle: 0.3, brake: 0, clutch: 0, handbrake: 0, gear: 1, range: 'H', fwd: false, horn: false, wheels: [] },
  { steer: -0.6, throttle: 0, brake: 0.6, clutch: 0.5, handbrake: 1, gear: -1, range: 'L', fwd: true, horn: true, wheels: [] },
  { steer: 0.05, throttle: 0.7, brake: 0.02, clutch: 0.1, handbrake: 0, gear: 2, range: 'N', fwd: false, horn: false, wheels: [] },
  { steer: 1, throttle: 0, brake: 0, clutch: 1, handbrake: 0, gear: 7, range: 'H', fwd: true, horn: false, wheels: [] },
];
const steps = [
  { driver: [true], body: true, look: 0, dt: 0.016, sim: { battery: 1, running: false, speed: 0 }, clicks: [] },
  { body: true, look: 1, dt: 0.1, sim: { battery: 1, running: true, speed: 2 }, clicks: ['lights', 'lights', 'wiper', 'horn', 'panel'] },
  { body: true, look: 2, dt: 0.25, sim: { battery: 0.04, running: false, speed: 0 }, clicks: ['lights', 'park', 'wiper'] },
  { driver: [false, { glove: 0x6a4a30, sleeve: 0x223344 }], body: false, look: 3, dt: 0.3, sim: { battery: 1, running: true, speed: 0 }, clicks: ['lights'] },
  { driver: [true], body: true, place: [55, 3.2, -12, 1.1], look: 2, dt: 0.05, sim: { battery: 1, running: true, speed: 5 }, clicks: ['ign', 'start', 'fwd', 'range', 'ext'] },
];
for (const type of ['m151', 'm35', 'landrover', 'hilux', 'beetle', 'lada']) {
  const spec = WHEELED[type].spec, mil = type === 'm151' || type === 'm35';
  const model = type === 'm151' ? M151.buildM151Mesh() : type === 'm35' ? M35.buildM35Mesh() : { group: new THREE.Group() };
  const sim = { battery: 1, eng: { running: false }, speed: 0, lights: false };
  const V = { T: { mil }, spec, type, seats: spec.seats, sim, inp: { ignition: true, fwd: false, range: 'H' }, dmg: { state: { fire: 0, tyres: [] }, extinguish: () => true }, key: () => {} };
  const ctx = { say: () => {}, sfx: {}, fx: {} };
  const I = IN.buildInterior(spec, model);
  const C = CB.createCabin(V, ctx);
  C.attach(model, I);
  const R = recorder(), g = model.group;
  const index = new Map(); { let i = 0; g.traverse(o => index.set(o, i++)); }
  const ix = o => (o ? index.get(o) : null);
  const K = I.controls;
  const b = R.walk(g, true);
  cases.push({ name: `${type}-build`, input: { type }, output: {
    objects: b.rows, geometries: b.geoList,
    interior: { group: ix(I.group), panel: ix(K.panel), wheelPivot: ix(K.wheelG.parent), wheelG: ix(K.wheelG), horn: ix(K.hornBtn), hands: K.hands.map(ix), arms: K.arms.map(a => [ix(a.up), ix(a.fore)]),
      pedals: K.pedals.map(ix), shifter: ix(K.shifter), levers: K.levers.map(l => ix(l.piv)), park: ix(K.parkG), panelDef: { w: I.panelDef.w, h: I.panelDef.h, px: I.panelDef.px, at: I.panelDef.at, tilt: I.panelDef.tilt } },
    cabin: { hits: C.hitBoxes.map(h => ({ id: h.userData.sw, mesh: ix(h), size: h.geometry.parameters.width })), wipers: (C.wipers || []).map(w => ({ piv: ix(w.piv), rest: w.rest, s: w.s })),
      ext: ix(C.extMesh), glows: (C.glows || []).map(gl => ({ sp: ix(gl.sp), kind: gl.kind })), legs: C.legs ? { legs: C.legs.legs.map(l => [ix(l.thigh), ix(l.shin), ix(l.boot)]), torso: ix(C.legs.torso) } : null },
  } });
  for (const [k, s] of steps.entries()) {
    if (s.driver) I.setDriver(...s.driver);
    if (s.place) { g.position.set(s.place[0], s.place[1], s.place[2]); g.rotation.y = s.place[3]; }
    Object.assign(sim, { battery: s.sim.battery, speed: s.sim.speed }); sim.eng.running = s.sim.running;
    for (const id of s.clicks) C.click(id);
    const look = looks[s.look];
    I.update(look, s.dt, false);
    C.update(s.dt, look, { body: s.body, interior: I });
    const labels = Object.fromEntries(['ign', 'start', 'lights', 'panel', 'wiper', 'horn', 'park', 'fwd', 'range', 'ext', 'other'].map(id => [id, C.labelOf(id)]));
    cases.push({ name: `${type}-step-${k}`, input: { ...s, look }, output: { objects: R.walk(g, false).rows, materials: R.colours(), lights: sim.lights, state: { lights: C.lights, panel: C.panel, wiper: C.wiper, wipeT: C.wipeT, park: C.park, ext: C.ext, hornT: C.hornT ?? 0 }, labels } });
  }
  cases.push({ name: `${type}-materials`, input: {}, output: R.materials() });
}
report(writeGolden('models/ground-cabin.json', { module: 'interior.js + cabin.js', cases }));
