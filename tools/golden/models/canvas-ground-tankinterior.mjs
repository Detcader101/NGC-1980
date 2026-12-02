#!/usr/bin/env node
// Golden for the armour interiors' canvases (game/js/units/armor/tankinterior.js buildTankInterior /
// buildM113Interior: the gauge faces, the labels, the M60A3's M21 computer panel), on recording canvases. The build's
// canvases (labels drawn, gauges and the panel still blank), then a script of update(V, IN, dt): which canvases each
// update redrew (two gauges a frame round-robin, the M21 panel every third frame while the gunner's station shows;
// the M113's gauges while its driver's station shows) and the calls each redraw added (drawn over the last), with
// the context state the last drawing left (`leak`). Rust: native/crates/ngc-models-ground/tests/canvas_ground.rs.
//   node tools/golden/models/canvas-ground-tankinterior.mjs
import { useThree, game, writeGolden, report } from '../lib.mjs';
import { tapeOf } from '../canvas/_support/tape.mjs';
import { setupCanvases } from './_support/groundcanvas.mjs';

useThree();
const C = setupCanvases();
const TI = await game('units/armor/tankinterior.js');
const DEFAULTS = { fillStyle: '#000000', strokeStyle: '#000000', lineWidth: 1, lineCap: 'butt', lineJoin: 'miter', miterLimit: 10, lineDashOffset: 0, font: '10px sans-serif', textAlign: 'start', textBaseline: 'alphabetic', globalAlpha: 1, globalCompositeOperation: 'source-over' };
const leak = x => Object.fromEntries(Object.entries(DEFAULTS).filter(([k, v]) => x[k] !== v).map(([k]) => [k, x[k]]));
const cases = [];
function script(model, cvs, steps, run) {
  const seen = cvs.map(c => tapeOf(c).ops.length), out = [];
  for (const s of steps) {
    const before = cvs.map(c => leak(c.getContext('2d')));
    run(s);
    const redrawn = [];
    cvs.forEach((c, i) => { const ops = tapeOf(c).ops; if (ops.length > seen[i]) redrawn.push({ i, ops: ops.slice(seen[i]), leak: before[i] }); seen[i] = ops.length; });
    out.push({ redrawn });
  }
  cases.push({ name: `${model} steps`, input: { steps }, output: { steps: out } });
}
{ // ---- the M60A3
  let I;
  const { canvases } = C.record(cases, 'm60 interior', 0, () => { I = TI.buildTankInterior(); });
  const steps = [
    { w: 0, running: false, temp: 20, fuel: 1457, fwd: 0, master: false, gen: false, volts: 24, oilP: 0, laser: {}, fc: {}, gun: { state: 'loading' }, next: 'M735' },
    { w: 120, running: true, temp: 60, fuel: 1300, fwd: 3.5, master: true, gen: true, volts: 27.5, oilP: 1, laser: { range: 1240, ready: true }, fc: { solved: true }, gun: { state: 'ready', round: 'M456' }, next: 'M735', stab: true, hydP: 0.8, ttsCool: 0.97 },
    { w: 250, running: true, temp: 95, fuel: 700.5, fwd: -6.25, master: true, gen: false, volts: 22, oilP: 0.2, laser: { range: 85 }, fc: { battlesight: true }, gun: { state: 'ready' }, next: 'M393', stab: false, hydP: 0.9, ttsCool: 0.5 },
    { w: 290, running: true, temp: 130, fuel: 20, fwd: 14, master: false, gen: true, volts: 31, oilP: 0.9, laser: {}, fc: { battlesight: true, solved: false }, gun: { state: 'fired' }, next: 'M456', stab: true, hydP: 0.2, ttsCool: 0 },
    { w: 10, running: false, temp: 25, fuel: 1457, fwd: 0.4, master: true, gen: true, volts: 26.2, oilP: 0, laser: { range: 4000.5, ready: false }, fc: {}, gun: { state: 'ready', round: 'M735' }, next: 'M393', stab: true, hydP: 0.51, ttsCool: 0.951 },
    { w: 200, running: true, temp: 88, fuel: 1000, fwd: 9, master: true, gen: true, volts: 27, oilP: 1, laser: {}, fc: {}, gun: { state: 'ready' }, next: 'M735', dt: 0.5 },
    { w: 200, running: true, temp: 88, fuel: 1000, fwd: 9, master: true, gen: true, volts: 27, oilP: 1, laser: { range: 2200 }, fc: {}, gun: { state: 'ready' }, next: 'M735' },
    { w: 210, running: true, temp: 89, fuel: 990, fwd: 9.5, master: true, gen: true, volts: 27, oilP: 1, laser: {}, fc: {}, gun: { state: 'ready' }, next: 'M735', gunnerHidden: true },
    { w: 220, running: true, temp: 90, fuel: 980, fwd: 10, master: true, gen: true, volts: 27, oilP: 1, laser: {}, fc: {}, gun: { state: 'ready' }, next: 'M456', gunnerHidden: true },
  ];
  script('m60 interior', canvases, steps, s => {
    I.gunner.visible = !s.gunnerHidden;
    const V = { fm: { eng: { w: s.w, running: s.running, temp: s.temp, fuel: s.fuel, oilP: s.oilP }, out: { fwd: s.fwd }, ctl: { steer: 0.1, throttle: 0.2, brake: 0 }, range: 'H', P: { FUEL_L: 1457 } },
      elec: { master: s.master, gen: s.gen, volts: s.volts }, gun: { recoil: 0, ...s.gun }, laser: s.laser, fc: s.fc, next: s.next, stab: s.stab, hydP: s.hydP, ttsCool: s.ttsCool };
    I.update(V, { park: false, trav: 0, elev: 0 }, s.dt ?? 0.05);
  });
}
{ // ---- the M113A2
  let I;
  const { canvases } = C.record(cases, 'm113 interior', 0, () => { I = TI.buildM113Interior(); });
  const steps = [
    { w: 0, running: false, temp: 20, fuel: 360, fwd: 0, volts: 24 },
    { w: 150, running: true, temp: 70, fuel: 300.25, fwd: 4.4, volts: 27.5 },
    { w: 280, running: true, temp: 115, fuel: 12, fwd: -2, volts: 31 },
    { w: 300, running: true, temp: 116, fuel: 11, fwd: -2.5, volts: 30, driverHidden: true },
    { w: 90, running: false, temp: 40, fuel: 200, fwd: 18, volts: 22.7, dt: 2 },
  ];
  script('m113 interior', canvases, steps, s => {
    I.driver.visible = !s.driverHidden;
    const V = { fm: { eng: { w: s.w, running: s.running, temp: s.temp, fuel: s.fuel, oilP: 1 }, out: { fwd: s.fwd }, ctl: { steer: 0, brake: 0, throttle: 0, range: '1' }, water: { pumps: false }, P: { FUEL_L: 360 } },
      elec: { gen: true, volts: s.volts }, seats: [] };
    I.update(V, {}, s.dt ?? 0.05);
  });
}
report(writeGolden('models/canvas-ground-tankinterior.json', { module: 'units/armor/tankinterior.js (canvas)', cases }));
