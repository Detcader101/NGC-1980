#!/usr/bin/env node
// Golden traces for game/js/units/armor/tankinterior.js: buildTankInterior (the M60A3's driver's compartment, the
// gunner's station and the commander's cupola drum, each its own root) and buildM113Interior (driver and troop
// compartment; the ramp's inner face and the cargo hatch's underside as their own roots), canvases from the stub:
// every object, geometry, material per root, then a script of update(V, IN, dt) with the controls, the lamps (their
// material colours), the breech and the seated infantrymen. Rust: native/crates/ngc-models-ground/tests/tankinterior.rs.
import { useThree, game, writeGolden, report } from '../lib.mjs';
import { installCanvasStub } from './_support/canvas-stub.mjs';
import { recorder } from './_support/groundwalk.mjs';

useThree();
installCanvasStub();
const TI = await game('units/armor/tankinterior.js');

const cases = [];
{ // ---- the M60A3
  const R = recorder();
  const I = TI.buildTankInterior();
  const roots = { group: I.group, gunner: I.gunner, commander: I.commander };
  const walk = full => Object.fromEntries(Object.entries(roots).map(([k, r]) => [k, R.walk(r, full)]));
  const w = walk(true);
  cases.push({ name: 'm60-build', input: {}, output: Object.fromEntries(Object.entries(w).map(([k, v]) => [k, { objects: v.rows, geometries: v.geoList }])) });
  const steps = [
    { V: { steer: 0.4, throttle: 0.6, brake: 0, range: 'H', oilP: 1.2, master: true, gen: true, temp: 85, fwd: 6, recoil: -0.2, state: 'ready' }, IN: { park: false, trav: 0.5, elev: -0.3 }, dt: 0.05 },
    { V: { steer: -1, throttle: 0, brake: 1, range: 'R', oilP: 0.1, master: true, gen: false, temp: 115, fwd: -2, recoil: 0, state: 'loading' }, IN: { park: true, trav: -1, elev: 1 }, dt: 0.1 },
    { V: { steer: 0, throttle: 0.2, brake: 0.3, range: 'X', oilP: 0.05, master: false, gen: false, temp: 20, fwd: 0, recoil: -0.05, state: 'ready' }, IN: { park: false }, dt: 0.016 },
  ];
  for (const [k, s] of steps.entries()) {
    const v = s.V;
    const V = { fm: { eng: { w: 200, running: true, temp: v.temp, fuel: 900, oilP: v.oilP }, out: { fwd: v.fwd }, ctl: { steer: v.steer, throttle: v.throttle, brake: v.brake }, range: v.range, P: { FUEL_L: 1457 } },
      elec: { master: v.master, gen: v.gen, volts: 26 }, gun: { recoil: v.recoil, state: v.state }, laser: {}, fc: {}, next: 'M735' };
    I.update(V, s.IN, s.dt);
    const ws = walk(false);
    cases.push({ name: `m60-step-${k}`, input: s, output: { ...Object.fromEntries(Object.entries(ws).map(([kk, vv]) => [kk, vv.rows])), materials: R.colours() } });
  }
  cases.push({ name: 'm60-materials', input: {}, output: R.materials() });
}
{ // ---- the M113A2
  const R = recorder();
  const I = TI.buildM113Interior();
  const roots = { group: I.group, rampIn: I.rampIn, cargoIn: I.cargoIn };
  const walk = full => Object.fromEntries(Object.entries(roots).map(([k, r]) => [k, R.walk(r, full)]));
  const w = walk(true);
  cases.push({ name: 'm113-build', input: {}, output: { ...Object.fromEntries(Object.entries(w).map(([k, v]) => [k, { objects: v.rows, geometries: v.geoList }])), eyes: TI.M113_EYES } });
  const steps = [
    { V: { steer: 0.5, brake: 0, throttle: 0.7, range: '1-2', pumps: true, oilP: 1, gen: true, fwd: 4, seats: [1, 1, 0, 1, 0, 1, 1, 1, 0, 0, 1] }, dt: 0.05 },
    { V: { steer: -0.8, brake: 0.3, throttle: 0, range: 'R', pumps: false, oilP: 0.1, gen: false, fwd: -1, seats: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0] }, dt: 0.2 },
    { V: { steer: 0, brake: 1, throttle: 0, range: 'D', pumps: true, oilP: 0.2, gen: true, fwd: 0, seats: [1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1] }, dt: 0.016 },
  ];
  for (const [k, s] of steps.entries()) {
    const v = s.V;
    const V = { fm: { eng: { w: 180, running: true, temp: 80, fuel: 300, oilP: v.oilP }, out: { fwd: v.fwd }, ctl: { steer: v.steer, brake: v.brake, throttle: v.throttle, range: v.range }, water: { pumps: v.pumps }, P: { FUEL_L: 360 } },
      elec: { gen: v.gen, volts: 27 }, seats: v.seats.map(x => (x ? {} : null)) };
    I.update(V, {}, s.dt);
    const ws = walk(false);
    cases.push({ name: `m113-step-${k}`, input: s, output: { ...Object.fromEntries(Object.entries(ws).map(([kk, vv]) => [kk, vv.rows])), materials: R.colours() } });
  }
  cases.push({ name: 'm113-materials', input: {}, output: R.materials() });
}
report(writeGolden('models/ground-tankinterior.json', { module: 'tankinterior.js', cases }));
