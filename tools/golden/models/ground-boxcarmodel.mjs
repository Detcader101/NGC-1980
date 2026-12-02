#!/usr/bin/env node
// Golden traces for game/js/units/placeholder/boxcarmodel.js buildBoxCarMesh: the build (every object, geometry,
// material; BOXCAR), then animate in sequence (rolling, steering, the driver, sinking), materials.
// Rust: native/crates/ngc-models-ground/tests/boxcarmodel.rs.
import { useThree, game, writeGolden, report } from '../lib.mjs';
import { recorder } from './_support/groundwalk.mjs';

useThree();
const BM = await game('units/placeholder/boxcarmodel.js');
const { BOXCAR } = await game('units/placeholder/boxcar.js');
const cases = [];
const R = recorder();
const V = BM.buildBoxCarMesh();
const b = R.walk(V.group, true);
cases.push({ name: 'build', input: {}, output: { objects: b.rows, geometries: b.geoList, BOXCAR } });
const steps = [
  { s: { v: 5, steer: 0.2, sunk: false, water: 0 }, dt: 0.05, opts: { driverIn: true } },
  { s: { v: -2.5, steer: -0.38, sunk: true, water: 1.0 }, dt: 0.1, opts: { driverIn: true, firstPerson: true } },
  { s: { v: 11, steer: 0, sunk: true, water: 2.6 }, dt: 0.016, opts: {} },
];
for (const [k, st] of steps.entries()) {
  V.animate(st.s, st.dt, st.opts);
  cases.push({ name: `anim-${k}`, input: st, output: { objects: R.walk(V.group, false).rows, materials: R.colours() } });
}
cases.push({ name: 'materials', input: {}, output: R.materials() });
report(writeGolden('models/ground-boxcarmodel.json', { module: 'boxcarmodel.js', cases }));
