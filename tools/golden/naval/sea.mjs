#!/usr/bin/env node
// Golden traces for the sea: game/js/units/naval/seamotion.js (the sea-state table, the Bretschneider spectrum, makeSea /
// seaRow / retuneSea, the live sea's clock and surface, the ship motion model, shipPointY / shipPointVY),
// seaweather.js (the drifting sea state), seavisibility.js (underwater sight) and seasurface.js's simulation side
// (updateSeaUniforms: the wave components the GPU draws, the whitecap threshold, the nearest ships). Rust side:
// native/crates/ngc-naval/src/{seamotion,seaweather,seavisibility,seasurface}.rs, test tests/sea.rs.
//
//   node tools/golden/naval/sea.mjs
//
// naval/sea.json:
//   tables      SEA_STATES, SHIPS, SEA_GAME_SCALE; seaRow at 60 fractional states (and outside 0..7); spectrum at 400 points
//   make-*      makeSea for 40 argument sets (states 0..7 and fractional, both spreads, n 1..20): every component
//   sea-*       a script on one sea: advanceSea / retuneSea / seaElevation (with and without the slope) in order, the
//               whole sea after each operation (the clock is exact arithmetic; retune recomputes from the draws)
//   ship-*      createShipMotion on a live sea (every ship type, seeds), stepped at its position or by the encounter
//               frequency, setSea again; each step recorded with the motion's state BEFORE it and the sea's phases,
//               so the test steps ONCE from the JS's state
//   point       shipPointY / shipPointVY at 600 random arguments
//   weather-*   createSeaWeather scripts (set, step) with the whole weather state after each operation
//   visibility  underwaterVisibility over a grid plus the invalid inputs (NaN, Infinity, undefined)
//   uniforms-*  updateSeaUniforms on seas and synthetic ship lists (sinking, gone, sky carriers, no waterline)
import { writeGolden, report, useThree, game, sampler } from '../lib.mjs';
useThree();
const THREE = await import('three');
const SM = await game('units/naval/seamotion.js');
const { createSeaWeather, WEATHER } = await game('units/naval/seaweather.js');
const { underwaterVisibility } = await game('units/naval/seavisibility.js');
const SS = await game('units/naval/seasurface.js');

const r = sampler(19800101);
const cases = [];
const comp = c => ({ i: c.i, u: c.u, th: c.th, ph0: c.ph0, ph: c.ph, w: c.w, k: c.k, kg: c.kg, a: c.a, dir: c.dir, dx: c.dx, dz: c.dz });
const seaDump = s => ({ ss: s.ss, hs: s.hs, tp: s.tp, name: s.name, dir: s.dir, n: s.n, t: s.t, live: s.comps.length, all: (s._all || s.comps).map(comp) });

// ---- tables
{
  const rows = [], specs = [];
  for (let i = 0; i < 60; i++) { const ss = i < 50 ? r.range(0, 7) : r.range(-2, 10); rows.push({ ss, out: SM.seaRow(ss) }); }
  for (const ss of [0, 1, 2, 3, 4, 5, 6, 7, 3.5, 6.999, 7.0001, -0.0001]) rows.push({ ss, out: SM.seaRow(ss) });
  for (let i = 0; i < 400; i++) { const w = r.range(0.05, 4), hs = r.range(0.01, 9), tp = r.range(3, 16); specs.push([w, hs, tp, SM.spectrum(w, hs, tp)]); }
  cases.push({ name: 'tables', input: {}, output: { SEA_STATES: SM.SEA_STATES, SHIPS: SM.SHIPS, SEA_GAME_SCALE: SM.SEA_GAME_SCALE, rows, specs } });
}
// ---- makeSea
{
  const args = [];
  for (let ss = 0; ss <= 7; ss++) args.push([ss, r.range(-3, 3), r.int(1, 1e6), 14, true]);
  for (let i = 0; i < 24; i++) args.push([r.range(0, 7.4), r.range(-4, 4), r.int(0, 2 ** 32 - 1), r.int(1, 20), r() < 0.8]);
  args.push([3, 0, 0, 14, true], [4, 1, -5, 14, true], [0.02, 0, 1, 14, true], [-1, 0, 1, 14, true], [9, 0, 1, 14, true], [5, 0.3, 7.7, 14, false], [2.5, 0, 123, 0, true], [4, 0, 3, 1, false]);
  args.forEach((a, k) => cases.push({ name: `make-${k}`, input: { args: a }, output: seaDump(SM.makeSea(...a)) }));
}
// ---- live-sea scripts
for (let k = 0; k < 10; k++) {
  const a = k === 0 ? [0, 0.5, 9] : k === 1 ? [3, -1.2, 11] : [r.range(0, 7), r.range(-3, 3), r.int(1, 99999)];
  const sea = SM.makeSea(a[0], a[1], a[2]), ops = [];
  for (let i = 0; i < 160; i++) {
    const p = r(); let op;
    if (p < 0.45) { const dt = r() < 0.05 ? r.range(1000, 9000) : r.range(0.001, 0.2); SM.advanceSea(sea, dt); op = { op: 'advance', dt }; }
    else if (p < 0.55) { const ss = r.range(-0.5, 7.5), dir = r() < 0.5 ? undefined : r.range(-4, 4); SM.retuneSea(sea, ss, dir); op = { op: 'retune', ss, dir: dir ?? null }; }
    else { const x = r.range(-2000, 2000), z = r.range(-2000, 2000), slope = r() < 0.6, o = {}; const e = SM.seaElevation(sea, x, z, slope ? o : undefined); op = { op: 'elev', x, z, slope, e, out: slope ? o : null }; }
    // after the clock: every phase and the time; after a retune: the whole sea (an elevation changes nothing)
    if (op.op === 'advance') { op.ph = (sea._all || sea.comps).map(c => c.ph); op.t = sea.t; } else if (op.op === 'retune') op.sea = seaDump(sea);
    ops.push(op);
  }
  cases.push({ name: `sea-${k}`, input: { args: a }, steps: ops });
}
// ---- ship motion: one step from each recorded state
const moState = mo => ({ heave: mo.heave, pitch: mo.pitch, roll: mo.roll, vHeave: mo.vHeave, vPitch: mo.vPitch, vRoll: mo.vRoll, heel: mo.heel, trim: mo.trim, t: mo.t, ph: mo.ph.slice() });
const types = Object.keys(SM.SHIPS);
for (let k = 0; k < 12; k++) {
  const type = types[k % types.length], ss = k < 4 ? [5, 3, 7, 0][k] : r.range(1, 7), seaSeed = r.int(1, 9999), seed = k === 5 ? 0 : r.int(1, 400);
  const sea = SM.makeSea(ss, r.range(-3, 3), seaSeed), mo = SM.createShipMotion(SM.SHIPS[type], sea, seed);
  const c = { name: `ship-${k}`, input: { type, ss, sea: seaDump(sea), seed, ph0: mo.ph.slice() }, steps: [] }; cases.push(c);
  let x = r.range(-500, 500), z = r.range(-500, 500), yaw = r.range(-3, 3), U = r.range(0, 8), yr = 0;
  const atPos = k % 3 !== 2;
  for (let i = 0; i < 300; i++) {
    const dt = i % 50 === 7 ? r.range(0.1, 0.5) : r.range(1 / 144, 1 / 20);
    SM.advanceSea(sea, dt);
    if (r() < 0.05) { U = r.range(-3, 12); }
    if (r() < 0.05) { yr = r() < 0.3 ? 0 : r.range(-0.12, 0.12); }
    yaw += yr * dt; x += -Math.sin(yaw) * U * dt; z += -Math.cos(yaw) * U * dt;
    if (i === 150 && k % 4 === 1) { const before = moState(mo); SM.retuneSea(sea, r.range(0, 7), r.range(-3, 3)); mo.setSea(sea); c.steps.push({ op: 'setSea', sea: seaDump(sea), before, after: moState(mo) }); continue; }
    const take = i < 40 || i % 3 === 0;
    const before = take ? moState(mo) : null, seaPh = take ? (sea._all || sea.comps).map(c => c.ph) : null;
    const args = atPos || (i > 200 && k % 2) ? [dt, U, yaw, yr, x, z] : [dt, U, yaw, yr];
    mo.step(...args);
    if (take) c.steps.push({ op: 'step', args, seaPh, before, after: moState(mo) });
  }
}
// default arguments: step(dt) alone, createShipMotion(P, sea) with the default seed
{
  const sea = SM.makeSea(4, 0.7, 5), mo = SM.createShipMotion(SM.SHIPS.kraken, sea), c = { name: 'ship-defaults', input: { type: 'kraken', sea: seaDump(sea), seed: null, ph0: mo.ph.slice() }, steps: [] };
  for (let i = 0; i < 20; i++) { SM.advanceSea(sea, 0.05); const before = moState(mo), seaPh = sea.comps.map(c => c.ph); mo.step(0.05); c.steps.push({ op: 'step', args: [0.05], seaPh, before, after: moState(mo) }); }
  cases.push(c);
}
// ---- shipPointY / VY
{
  const rows = [];
  for (let i = 0; i < 600; i++) {
    const a = [r.range(-5, 5), r.range(-3, 3), r.range(-0.2, 0.2), r.range(-0.3, 0.3), r.range(-30, 30), r.range(-2, 20), r.range(-70, 70)];
    const v = [r.range(-2, 2), a[2], a[3], r.range(-0.1, 0.1), r.range(-0.1, 0.1), a[4], a[5], a[6]];
    rows.push({ y: a, vy: v, Y: SM.shipPointY(...a), VY: SM.shipPointVY(...v) });
  }
  cases.push({ name: 'point', input: {}, output: { rows } });
}
// ---- weather
const wDump = W => ({ base: W.base, cur: W.cur, target: W.target, dir0: W.dir0, dir: W.dir, dirTarget: W.dirTarget, t: W.t, nextT: W.nextT, drift: W.drift, lastShown: W.lastShown });
for (let k = 0; k < 8; k++) {
  const a = k === 0 ? [] : k === 1 ? [4, 0, 9] : [r.range(-1, 8), r.range(-3, 3), r.int(0, 99999)];
  const W = createSeaWeather(...a), ops = [{ op: 'create', state: wDump(W) }];
  if (k !== 7) { const ss = a.length ? a[0] : 4; W.set(ss, true); ops.push({ op: 'set', ss, drift: true, state: wDump(W) }); }
  for (let i = 0; i < 400; i++) {
    const p = r();
    if (p < 0.012) { const ss = r.range(-1, 8), drift = r() < 0.5 ? null : r() < 0.7; drift === null ? W.set(ss) : W.set(ss, drift); ops.push({ op: 'set', ss, drift, state: wDump(W) }); }
    else { const dt = r() < 0.1 ? r.range(5, 200) : r.range(0.01, 25); const out = W.step(dt); ops.push({ op: 'step', dt, out, state: wDump(W) }); }
  }
  cases.push({ name: `weather-${k}`, input: { args: a, WEATHER }, steps: ops });
}
// ---- visibility
{
  const rows = [], enc = v => v === undefined ? 'undef' : Number.isNaN(v) ? 'nan' : v === Infinity ? 'inf' : v === -Infinity ? '-inf' : v;
  const ss = [undefined, NaN, Infinity, -Infinity, -2, 0, 0.5, 3, 4, 6.9, 7, 12], ds = [undefined, NaN, Infinity, -Infinity, -5, 0, 0.3, 4, 30, 80, 200, 1e6];
  for (const s of ss) for (const d of ds) { const o = underwaterVisibility(s, d); rows.push({ s: enc(s), d: enc(d), out: o }); }
  for (let i = 0; i < 100; i++) { const s = r.range(-1, 8), d = r.range(-10, 150), o = underwaterVisibility(s, d, { near: 9, junk: 1 }); rows.push({ s, d, out: { near: o.near, far: o.far, bodyRange: o.bodyRange } }); }
  cases.push({ name: 'visibility', input: {}, output: { rows } });
}
// ---- seasurface.js updateSeaUniforms
{
  const vec = v => v.toArray();
  for (let k = 0; k < 14; k++) {
    const sea = k === 0 ? SM.makeSea(0, 0, 1) : k === 1 ? SM.makeSea(3, 0.2, 4, 5) : SM.makeSea(r.range(0, 7.5), r.range(-3, 3), r.int(1, 999), k === 2 ? 20 : 14);
    if (k > 2) SM.advanceSea(sea, r.range(0, 5000));
    const U = SS.createSeaUniforms(), steps = [];
    for (let f = 0; f < 6; f++) {
      const units = [];
      const n = r.int(0, 10);
      for (let i = 0; i < n; i++) {
        const u = { p: { x: r.range(-800, 800), y: r() < 0.15 ? r.range(-5, 10) : 0, z: r.range(-800, 800) }, yaw: r.range(-4, 4), parts: {} };
        if (r() < 0.85) u.dims = { L: r.range(60, 130), W: r.range(14, 30) };
        if (r() < 0.1) u.gone = true;
        if (r() < 0.2) u.sinking = r.range(0, 12);
        if (r() < 0.1) u.sky = { up: true };
        if (r() < 0.6) u.parts.waterline = { hl: r.range(30, 62), hw: r.range(6, 11) };
        if (r() < 0.8) u.speed = r.range(-3, 9);
        units.push(u);
      }
      const cam = { x: r.range(-600, 600), y: r.range(1, 300), z: r.range(-600, 600) };
      if (f === 3) { SM.retuneSea(sea, r.range(0, 7), r.range(-3, 3)); }
      SS.updateSeaUniforms(U, sea, units, cam);
      steps.push({
        sea: seaDump(sea), units: units.map(u => ({ ...u, gone: !!u.gone, sinking: u.sinking ?? null, sky: !!u.sky, speed: u.speed ?? null, dims: u.dims ?? null, waterline: u.parts.waterline ?? null, parts: undefined })), cam,
        out: { uWave: U.uWave.value.map(vec), uSeaP: vec(U.uSeaP.value), uSeaD: vec(U.uSeaD.value), uShipP: U.uShipP.value.map(vec), uShipD: U.uShipD.value.map(vec) },
      });
    }
    cases.push({ name: `uniforms-${k}`, input: {}, steps });
  }
  const U = SS.createSeaUniforms();
  cases.push({ name: 'uniforms-initial', input: { SEA_N: SS.SEA_N, SEA_NV: SS.SEA_NV, SEA_SHIPS: SS.SEA_SHIPS }, output: { uSeaP: vec(U.uSeaP.value), uSeaD: vec(U.uSeaD.value), uSeaK: vec(U.uSeaK.value), uUWCol: [U.uUWCol.value.r, U.uUWCol.value.g, U.uUWCol.value.b] } });
}
void THREE;
report(writeGolden('naval/sea.json', { module: 'units/naval/seamotion.js + seaweather.js + seavisibility.js + seasurface.js', seed: 19800101, cases }));
