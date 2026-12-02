#!/usr/bin/env node
// Golden traces for the tyre model: game/js/units/wheeled/tyre.js (peakB / mf / mfSlope, tyreStep).
// Rust side: native/crates/ngc-ground/src/wheeled/tyre.rs, test native/crates/ngc-ground/tests/tyre_golden.rs.
//
//   node tools/golden/ground/tyre.mjs
//
// tyreStep is a pure function of (tyre type, state, surface, load, contact velocities, wheel speed, camber, dt): each
// row is one call from a random state. The rows cover every tyre type on every surface (and on surfaces as
// vehiclefm.js hands them over: wet copies and friction-scaled copies), loads from none to 6x the rated load, slides,
// spins, locked wheels, standstill (the low-speed damping), flats, deep ruts (bulldozing), camber both ways, and the
// transient states saturated at their clamps. Then short chains of steps (the state carried) at the sim's substep.
import { game, writeGolden, report, sampler } from '../lib.mjs';

const T = await game('units/wheeled/tyre.js');
const { SURFACES, TYRES, tyreState, tyreStep, mf, mfSlope } = T;
const R = sampler(0x7e5e);
const KEYS = ['ux', 'uy', 'sink', 'plow', 'bull', 'kappa', 'alpha', 'Fx', 'Fy', 'slide', 'mu', 'crr', 'slipV', 'pressure', 'flat'];
const snap = st => Object.fromEntries(KEYS.map(k => [k, st[k]]));
const wet = s => ({ ...s, mu: Math.min(s.mu, s.name === 'tarmac' || s.name === 'deck' ? 0.6 : s.mu * 0.8) });   // vehiclefm.js WET_OF
const scaled = (s, k) => ({ ...s, mu: s.mu * k });                                                             // vehiclefm.js SCALED
const surfRow = s => ({ name: s.name, mu: s.mu, Cx: s.Cx, Ex: s.Ex, Cy: s.Cy, Ey: s.Ey, crr: s.crr, sink: s.sink, kc: s.kc, rough: s.rough, tread: s.tread, dust: s.dust });

// ------------------------------------------------------------------------------------------------ the magic formula
const curve = { name: 'mf', input: { x: [], C: [], E: [] }, output: { mf: [], slope: [] } };
for (const s of SURFACES) for (const [C, E] of [[s.Cx, s.Ex], [s.Cy, s.Ey]]) {
  for (const x of [0, 1e-6, 0.01, 0.1, 0.25, 0.5, 0.75, 0.9, 1, 1.1, 1.5, 2, 3, 5, 10, 40, -0.3, -1, -4]) {
    curve.input.x.push(x); curve.input.C.push(C); curve.input.E.push(E); curve.output.mf.push(mf(x, C, E)); curve.output.slope.push(mfSlope(C, E));
  }
}

// ------------------------------------------------------------------------------------------------ single steps
const tyres = Object.keys(TYRES);
const rows = [];
function row(name, tyre, surf, st0, Fz, vx, vy, wr, gamma, dt) {
  const st = Object.assign(tyreState(), st0), before = snap(st);
  tyreStep(TYRES[tyre], st, surf, Fz, vx, vy, wr, gamma, dt);
  rows.push({ name, input: { tyre, surf: surfRow(surf), before, Fz, vx, vy, wr, gamma, dt }, output: snap(st) });
}
const randState = (T) => ({
  ux: R.range(-0.3, 0.3) * (R() < 0.3 ? 0.05 : 1), uy: R.range(-0.3, 0.3) * (R() < 0.3 ? 0.05 : 1),
  sink: R() < 0.5 ? 0 : R.range(0, 0.35), plow: R() < 0.5 ? 0 : R.range(0, 0.3), flat: R() < 0.7 ? 0 : R() < 0.3 ? 1 : R(),
  bull: R(), kappa: R.range(-1, 1), alpha: R.range(-1, 1), Fx: R.range(-5000, 5000), Fy: R.range(-5000, 5000), slide: R(), mu: R(), crr: R(), slipV: R(), pressure: R(),
});
let k = 0;
for (const tyre of tyres) for (let si = 0; si < SURFACES.length; si++) {
  const S0 = SURFACES[si];
  for (const [vn, surf] of [['dry', S0], ['wet', wet(S0)], ['x2', scaled(S0, 2)], ['x0.5', scaled(S0, 0.5)]]) {
    const n = vn === 'dry' ? 14 : 3;
    for (let i = 0; i < n; i++) {
      const T0 = TYRES[tyre], kind = R.int(0, 7);
      const Fz = kind === 0 ? R.pick([0, -10, -0.0]) : T0.Fz0 * (R() < 0.15 ? R.range(2, 6) : R.range(0.02, 1.6));
      let vx = R.range(-35, 35), vy = R.range(-6, 6), wr = vx + R.range(-3, 3);
      if (kind === 1) { vx = R.range(-0.5, 0.5); vy = R.range(-0.4, 0.4); wr = R.range(-0.5, 0.5); }   // standstill
      if (kind === 2) wr = 0;                                                                     // locked wheel
      if (kind === 3) wr = vx + R.range(-20, 20);                                                 // spin / skid
      if (kind === 4) { vy = R.range(-12, 12); vx = R.range(-3, 3); }                            // sliding sideways
      if (kind === 5) { vx = 0; vy = 0; wr = 0; }                                                 // dead still
      const gamma = R() < 0.4 ? 0 : R.range(-0.25, 0.25), dt = R.pick([1 / 600, 1 / 480, 1 / 240, 1 / 60, 0.1]);
      row(`${tyre}/${S0.name}/${vn}/${k++}`, tyre, surf, randState(T0), Fz, vx, vy, wr, gamma, dt);
    }
  }
}
// deep ruts and the bulldozing force: soft soils, sliding sideways, plough grown
for (const tyre of tyres) for (const si of [2, 3, 4, 5, 8]) for (let i = 0; i < 4; i++) {
  const T0 = TYRES[tyre];
  row(`rut/${tyre}/${SURFACES[si].name}/${i}`, tyre, SURFACES[si], { plow: R.range(0.002, 0.3), sink: R.range(0, 0.3), ux: 0, uy: R.range(-0.2, 0.2) }, T0.Fz0 * R.range(0.5, 1.5), R.range(-5, 5), R.pick([R.range(-8, 8), 0, -0.0, 0.3]), R.range(-5, 5), 0, 1 / 600);
}
// saturated deflections (the clamps), NaN-free corner: zero slip exactly
for (const tyre of tyres) {
  const T0 = TYRES[tyre];
  row(`clamp/${tyre}`, tyre, SURFACES[0], { ux: 10, uy: -10 }, T0.Fz0, 20, 3, 25, 0.1, 1 / 600);
  row(`zero/${tyre}`, tyre, SURFACES[0], {}, T0.Fz0, 10, 0, 10, 0, 1 / 600);
}

// ------------------------------------------------------------------------------------------------ chains (state carried)
const chains = [];
for (const tyre of tyres) for (const si of [0, 2, 4, 5]) {
  const T0 = TYRES[tyre], st = tyreState(), steps = [];
  st.flat = si === 5 ? 0.5 : 0;
  let vx = 0, wr = 0;
  for (let i = 0; i < 400; i++) {
    const t = i / 600, vy = 0.8 * Math.sin(t * 9), gamma = 0.05 * Math.sin(t * 3);
    vx += 0.02; wr = vx * (1 + 0.3 * Math.sin(t * 5)) + (i > 200 ? 2 : 0);
    const before = snap(st), Fz = T0.Fz0 * (1 + 0.3 * Math.sin(t * 7));
    tyreStep(T0, st, SURFACES[si], Fz, vx, vy, wr, gamma, 1 / 600);
    if (i % 7 === 0) steps.push({ before, Fz, vx, vy, wr, gamma, dt: 1 / 600, after: snap(st) });
  }
  chains.push({ name: `chain/${tyre}/${SURFACES[si].name}`, input: { tyre, surf: surfRow(SURFACES[si]) }, steps });
}

report(writeGolden('ground/tyre.json', { module: 'game/js/units/wheeled/tyre.js', seed: 0x7e5e, cases: [curve, ...rows, ...chains] }));
