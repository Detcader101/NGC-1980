#!/usr/bin/env node
// Golden traces for the hi-fi UH-1H's kits: game/js/hueygeo.js (the geometry half) and game/js/stationtable.js, on
// synthetic inputs shaped like the Huey's (9-column cabin keys with lean / crown, 6-column cover keys), so the model's
// own golden (hueyhifi.mjs) is not the first place a kit difference shows.
// Rust: native/crates/ngc-models-air/tests/hueygeo.rs.
import { useThree, game, writeGolden, report, sampler as dice } from '../lib.mjs';
import { digest } from '../geo/_support/digest.mjs';

useThree();
const THREE = await import('three');
const H = await game('hueygeo.js');
const ST = await game('stationtable.js');
const { UH1_TRACE } = await game('uh1trace.js');
const SEED = 1969;
const r = dice(SEED);
const q = (lo, hi) => +(lo + r() * (hi - lo)).toFixed(6) + 0;   // inputs: short decimals, never -0
const cases = [];
const add = (name, input, output) => cases.push({ name, input, output });
const P = o => [o.x, o.y, o.z];

// ---- stationtable: the trace samplers the hi-fi model builds, stationList (4 decimals), pl, smooth01, stationKeys
{
  const zs = Array.from({ length: 300 }, () => q(-4.2, 9.4)).concat([-3.693, 8.9312, -1.0, 0, 2.6, 7.95]);
  const sTop = ST.sampler(UH1_TRACE.side, 'top', { median: 0.12 }), sBot = ST.sampler(UH1_TRACE.side, 'bottom', { median: 0.2 }), sHw = ST.sampler(UH1_TRACE.top, 'hw', { median: 0.12 });
  const fr = ST.frontSampler(UH1_TRACE.front, { median: 0.1 });
  const ys = Array.from({ length: 80 }, () => q(-1.7, 1.0));
  add('samplers', { zs, ys }, { top: zs.map(sTop), bottom: zs.map(sBot), hw: zs.map(sHw), front: ys.map(fr) });
  const lists = [
    [[[-3.735, -3.72, 0.015], [-3.72, -3.6, 0.02], [-3.6, -2.9, 0.035], [-2.9, -1.9, 0.1], [-1.9, 0.8, 0.27], [0.8, 1.0, 0.05], [1.0, 2.7, 0.1], [2.7, 7.7, 0.5], [7.7, 8.02, 0.04]], [-1.85, -1.62, -1.16, 0.8]],
    [[[-0.95, -0.5, 0.05], [-0.5, 2.0, 0.25], [2.0, 2.5, 0.05]], []],
    [[[0, 1, 0.3], [0.5, 2, 0.123456]], [0.33333, -0.00001, 1.00004]],
  ];
  add('stationList', { lists }, { out: lists.map(([a, e]) => ST.stationList(a, e)) });
  const pts = [[-3.72, -0.80], [-3.66, -0.82], [-3.6, -0.9], [-3.5, -0.99], [-3.35, -1.08], [-3.2, -1.145], [-3.05, -1.195], [-2.94, -1.235]];
  const pzs = Array.from({ length: 40 }, () => q(-3.9, -2.8));
  add('pl-smooth01', { pts, zs: pzs }, { pl: pzs.map(ST.pl(pts)), smooth01: pzs.map(z => ST.smooth01(-3.72, -2.95, z)) });
}

// ---- secPt
{
  const rows = [];
  for (let i = 0; i < 300; i++) {
    const T = q(0.2, 0.8), B = q(-1.3, -0.5), W = q(0, 1.3), ym = q(B, T), nT = q(2, 9), nB = q(2, 9), phi = q(-0.5, 7), lean = i % 3 ? q(0, 0.1) : 0, crown = i % 4 ? q(0, 0.08) : 0;
    rows.push([T, B, W, ym, nT, nB, phi, lean, crown]);
  }
  rows.push([0.5, -1, 0, -0.6, 2.4, 2.4, 0, 0, 0], [0.5, -1, 1, -0.6, 8, 4, Math.PI / 2, 0.06, 0.07], [0.5, -1, 1, -0.6, 8, 4, Math.PI, 0.06, 0.07]);
  add('secPt', { rows }, { out: rows.map(a => { const o = {}; H.secPt(a[0], a[1], a[2], a[3], a[4], a[5], a[6], o, a[7], a[8]); return [o.x, o.y]; }) });
}

// ---- bodySurface on Huey-shaped keys: 9 columns (lean, crown) and 6 (no lean column)
const K9 = [], K6 = [];
for (let i = 0; i < 24; i++) {
  const z = +(-3.7 + i * 0.5 + (i % 3) * 0.013).toFixed(4) + 0;
  K9.push([z, q(0.3, 0.6), q(-1.2, -0.9), i === 0 ? 0 : q(0.4, 1.26), -0.65 + q(-0.05, 0.05), q(2.4, 8), q(2.4, 4), i % 2 ? q(0, 0.06) : 0, i % 5 ? q(0, 0.07) : 0]);
  K6.push([z, q(0.55, 0.7), q(0.4, 0.5), q(0, 0.105), q(0.45, 0.55), 2.6, 10]);
}
for (const [kn, K] of [['k9', K9], ['k6', K6]]) {
  const S = H.bodySurface(K);
  const pts = Array.from({ length: 160 }, () => [q(S.z0 - 0.2, S.z1 + 0.2), q(-0.3, 6.6)]).concat([[S.z0, 0], [S.z1, Math.PI], [S.z0, 1], [S.z1, 5]]);
  add(`surface-${kn}`, { keys: K, pts }, {
    z0: S.z0, z1: S.z1,
    at: pts.map(([z, p]) => P(S.at(z, p, {}))), normal: pts.map(([z, p]) => P(S.normal(z, p, {}))),
    params: pts.slice(0, 40).map(([z]) => S.params(z)),
  });
  // yToPhi on 40 points (alternating sides), xToPhi on 40 (upper / lower halves, both sides); targets recorded
  const c = cases[cases.length - 1], yq = pts.slice(0, 40).map(() => q(-1.1, 0.5)), xq = pts.slice(40, 80).map(() => q(-1, 1));
  c.input.ys = yq; c.input.xs = xq;
  c.output.yToPhi = pts.slice(0, 40).map(([z], i) => S.yToPhi(z, yq[i], i % 2 ? 1 : -1));
  c.output.xToPhi = pts.slice(40, 80).map(([z], i) => S.xToPhi(z, xq[i], i % 3 !== 0, i % 2 ? 1 : -1));
}

// ---- arcSpace on the k9 surface: Pmax, uv, column + phiAt
{
  const S = H.bodySurface(K9), A = H.arcSpace(S);
  const uvq = Array.from({ length: 200 }, () => [q(S.z0, S.z1), q(-0.5, 7)]).concat([[S.z0, Math.PI], [S.z1, Math.PI + 2 * Math.PI], [0.3, Math.PI * 3 - 1e-10]]);
  const cols = Array.from({ length: 30 }, () => q(S.z0, S.z1)), vs = Array.from({ length: 30 }, () => q(0, 1));
  const phiAt = []; for (let i = 0; i < cols.length; i++) { const cp = A.column(cols[i]); phiAt.push([cp, ...vs.map(v => A.phiAt(v))]); }
  add('arcSpace', { keys: K9, uv: uvq, cols, vs }, { pmax: A.Pmax, uv: uvq.map(([z, p]) => A.uv(z, p)), phiAt: phiAt.map(a => a.map(v => (v === null ? -1 : v))) });
}

// ---- steps / stations
{
  const st = [[0, 6.283185307179586, 72, []], [-3.7, 1.0, 235, []], [-0.97, 2.5, 40, [0.1, -0.5, 3.0, -0.97]], [Math.PI, Math.PI * 3, 72, []], [0.123, 0.987, 7, [0.5, 0.55555555]]];
  const sn = [
    [[[-3.69, -3.4, 0.015], [-3.4, -2.2, 0.04], [-2.2, 0.7, 0.16], [0.7, 2.9, 0.08], [2.9, 7.7, 0.25], [7.7, 8.0, 0.04]], [-1.62, -1.18, -1.16, 0.8, 0.82, 7.98, 7.995]],
    [[[-3.6, -1.15, 0.045]], []], [[[2.52, 2.67, 0.03], [2.67, 6.8, 0.25], [6.8, 6.94, 0.03]], []],
  ];
  add('steps', { st, sn }, { steps: st.map(([a, b, n, e]) => H.steps(a, b, n, e)), stations: sn.map(([a, e]) => H.stations(a, e)) });
}

// ---- gridGeo: default uv, a uv function (arcSpace), off + keep, flip
{
  const S = H.bodySurface(K9), A = H.arcSpace(S);
  const zs = H.stations([[-3.7, -2.0, 0.07], [-2.0, 7.8, 0.4]]), phK = H.steps(Math.PI, Math.PI + 2 * Math.PI, 36), ph = H.steps(0, 2 * Math.PI, 24, [1.0, 2.0]);
  add('grid-default', { keys: K9, zs, phis: ph }, { geo: digest(H.gridGeo(S, zs, ph)) });
  add('grid-arc', { keys: K9, zs, phis: phK }, { geo: digest(H.gridGeo(S, zs, phK, { uv: (z, p) => A.uv(z, p) })) });
  add('grid-off-keep', { keys: K9, zs, phis: ph, off: -0.04 }, { geo: digest(H.gridGeo(S, zs, ph, { off: -0.04, keep: (i, j) => (i * 7 + j * 3) % 5 !== 0 })) });
  add('grid-flip', { keys: K6, zs: H.stations([[K6[0][0], K6[23][0], 0.3]]), phis: ph }, { geo: digest(H.gridGeo(H.bodySurface(K6), H.stations([[K6[0][0], K6[23][0], 0.3]]), ph, { flip: true, off: 0.016 })) });
}

// ---- contours, surfStrip, sweep, resample, stripProfile on the k9 surface with a box + polygon field
const POLY = [[-2.74, -0.44], [-1.97, -0.44], [-1.97, 0.27], [-2.36, 0.27], [-2.74, -0.38]];
const field = S => (z, ph) => { const p = S.at(z, ph, {}), c = Math.cos(ph); let d = Math.min(1, H.sdBox(Math.abs(p.x) - 0.6, z + 2.06, 0.33, 0.30, 0.07)); if (Math.abs(c) < 0.92) d = Math.min(d, H.sdPoly(z, p.y, POLY)); return d; };
{
  const S = H.bodySurface(K9), f = field(S);
  const lines = H.contours(f, -3.7, 1.0, 0, 2 * Math.PI, 120, 360);
  const prof = H.stripProfile(0.05, 0.016, 0.03, 6), profB = H.stripProfile(0.07, 0.02);
  add('contours', { keys: K9, poly: POLY, box: [0.6, -2.06, 0.33, 0.30, 0.07], grid: [-3.7, 1.0, 0, 2 * Math.PI, 120, 360] }, {
    lines: lines.map(L => ({ closed: L.closed, pts: L.pts.flat() })),
    prof, profB,
    strips: lines.map((L, i) => digest(H.surfStrip(S, L, i % 2 ? profB : prof, 0.04, i % 3 ? 0 : 0.002))),
  });
  // resample on its own, open and closed
  const pts = lines[0].pts.map(([z, ph]) => S.at(z, ph, new THREE.Vector3()));
  add('resample', { keys: K9, line: 0 }, {
    open: H.resample(pts, false, 0.05).map(P), closed: H.resample(pts, true, 0.05).map(P), one: H.resample([pts[0]], false, 0.05).map(P),
  });
}
{
  const path = Array.from({ length: 30 }, (_, i) => new THREE.Vector3(Math.cos(i * 0.2) * 0.5, i * 0.03, Math.sin(i * 0.2) * 0.5));
  const nrm = path.map(p => new THREE.Vector3(p.x, 0.2, p.z).normalize());
  const prof = H.stripProfile(0.03, 0.012, 0.01, 4);
  add('sweep', { path: path.map(P), nrm: nrm.map(P), prof }, { open: digest(H.sweep(path, nrm, prof, false)), closed: digest(H.sweep(path, nrm, prof, true)) });
}

// ---- airfoil lofts as the hi-fi model calls them, and the corners
{
  const CH = 0.53, R = 7.32, LE0 = -0.25 * CH, D2R = Math.PI / 180;
  const bS = (r0, r1, n) => H.steps(r0, r1, n).map(s => ({ s, chord: CH, le: LE0, pivot: 0.25, t: 0.12, twist: -10 * D2R * (s / R - 0.75) }));
  const sets = [
    [[{ s: 0.86, chord: CH * 0.8, le: LE0 * 0.8, pivot: 0.25, t: 0.2, twist: 0.05 }, { s: 1.15, chord: CH, le: LE0, pivot: 0.25, t: 0.15, twist: 0.05 }, ...bS(1.5, R - 0.32, 14)], { span: 'x', chord: 'z', thick: 'y', n: 28, capA: true, capB: false }],
    [[...bS(R - 0.32, R - 0.01, 3), { s: R, chord: CH * 0.9, le: LE0 * 0.9, pivot: 0.25, t: 0.06, twist: -10 * D2R * 0.25 }], { span: 'x', chord: 'z', thick: 'y', n: 28, capA: false, capB: true }],
    [[{ s: 1.61, le: 8.61, chord: 0.35, t: 0.09 }, { s: 1.67, le: 8.66, chord: 0.27, t: 0.07 }], { span: 'y', chord: 'z', thick: 'x', n: 20, capA: false, capB: true }],
    [[{ s: -1.425, chord: 0.3875, le: -0.0872, t: 0.13 }, { s: 0, chord: 0.775, le: -0.19375, t: 0.13 }, { s: 1.425, chord: 0.3875, le: -0.0872, t: 0.13 }], { span: 'x', chord: 'z', thick: 'y', n: 8, camber: -0.02, capA: true, capB: true }],
    [[{ s: 0.1, chord: 0.12, le: 0, pivot: 0.25, t: 0.25, twist: 0 }, { s: 0.3, chord: 0.214, le: -0.0235, pivot: 0.25, t: 0.12, off: 0.01 }], { span: 'y', chord: 'z', thick: 'x', n: 16, capA: true, capB: false, flip: true }],
    [[{ s: 0, chord: 1, t: 0.12 }, { s: 1, chord: 0.5, t: 0.1, twist: 0.3, pivot: 0.5 }], {}],
  ];
  add('airfoil', { sets }, { geos: sets.map(([st, o]) => digest(H.airfoilLoft(st, o))), naca: Array.from({ length: 50 }, (_, i) => H.naca(i / 49, 0.12)) });
}

// ---- solids: rbox, smoothGeo, lathe, rod, tube, merge, mirrorX
{
  const rb = [[0.5, 0.2, 0.46, 0.07, 2], [2.0, 0.5, 0.12, 0.03, 2], [0.012, 0.05, 0.14, 0.006, 2], [0.86, 0.1, 0.24, 0.035, 2], [0.3, 0.004, 0.05, 0.002, 2], [0.2, 0.2, 0.2, 0.5, 3], [0.06, 0.025, 0.02, 0.006, 1]];
  add('rbox', { rb }, { geos: rb.map(a => digest(H.rbox(...a))) });
  const box = new THREE.BoxGeometry(0.3, 0.2, 0.1, 2, 1, 1);
  add('smoothGeo', {}, { box: digest(H.smoothGeo(box)), cyl: digest(H.smoothGeo(new THREE.CylinderGeometry(0.1, 0.2, 0.3, 7))) });
  const lp = [[[0.078, -1.26], [0.078, 0.12], [0.07, 0.14], [0.07, 0.2]], 20], lp2 = [[[0, 0.2], [0.085, 0.2], [0.09, 0.22], [0.09, 0.27], [0.06, 0.3], [0, 0.31]], 20], lp3 = [[[-0.01, 0], [0.05, 0.1]], 6];
  add('lathe', { lathes: [lp, lp2, lp3] }, { geos: [lp, lp2, lp3].map(([p, s]) => digest(H.lathe(p, s))) });
  const rods = [[[0, -1.04, -2.08], [0, -0.42, -2.1], 0.016, 10], [[0.2, -1.2, 0], [0.21, -0.8, 0], 0.012, 8], [[0, 0, -1.3], [0, 0, 1.3], 0.02, 10], [[0, 0, 0], [0, -0.1, 0], 0.04, 10], [[1, 2, 3], [1, 2, 3.5], 0.05, 6, 0.03]];
  add('rod', { rods }, { geos: rods.map(([a, b, rr, s, r2]) => digest(H.rod(a, b, rr, s, r2 ?? rr))) });
  const tubes = [[[[0, -0.12, 7.6], [0, -0.22, 7.95], [0, -0.28, 8.4], [0, -0.29, 8.86]], 0.035, 20, 10], [[[0, 0.16, 6.98], [0, 0.55, 7.43], [0, 1.05, 7.98], [0, 2.03, 8.42]], 0.062, 24, 14], [[[0.1, 0, 0], [0.2, 0.3, 0.1]], 0.01, 4, 6]];
  add('tube', { tubes }, { geos: tubes.map(([p, rr, s, rad]) => digest(H.tube(p, rr, s, rad))) });
  const mg = () => [H.rbox(0.2, 0.1, 0.1, 0.02), H.lathe([[0.1, 0], [0.12, 0.1]], 8), H.rod([0, 0, 0], [0, 1, 0], 0.02, 6)];
  const withUv = () => [new THREE.BoxGeometry(0.1, 0.2, 0.3), new THREE.PlaneGeometry(0.5, 0.5), H.lathe([[0.1, 0], [0.12, 0.1]], 8)];
  const noNormal = () => { const g = new THREE.BufferGeometry(); g.setAttribute('position', new THREE.Float32BufferAttribute([0, 0, 0, 1, 0, 0, 0, 1, 0, 1, 1, 0.5, 0, 1, 0, 1, 0, 0], 3)); return g; };
  add('merge', {}, { a: digest(H.merge(mg())), uv: digest(H.merge(withUv())), nonIndexed: digest(H.merge([noNormal(), H.rbox(0.1, 0.1, 0.1, 0.01)])) });
  add('mirrorX', {}, { indexed: digest(H.mirrorX(H.merge(mg()))), lathe: digest(H.mirrorX(H.lathe([[0.1, 0], [0.12, 0.1], [0.05, 0.2]], 9))), soup: digest(H.mirrorX(noNormal())) });
  add('triCount', {}, { a: H.triCount(H.rbox(0.2, 0.1, 0.1, 0.02)), b: H.triCount(noNormal()) });
}

// ---- signed distances
{
  const pts = Array.from({ length: 200 }, () => [q(-3, 1), q(-1.2, 0.6)]);
  const boxes = pts.map(([x, y]) => H.sdBox(x + 2, y + 0.4, 0.33, 0.3, 0.07)), boxes0 = pts.map(([x, y]) => H.sdBox(x, y, 0.98, 0.73));
  add('sdf', { pts, poly: POLY }, { boxes, boxes0, poly: pts.map(([x, y]) => H.sdPoly(x, y, POLY)), polyR: pts.map(([x, y]) => H.sdPoly(x, y, POLY, 0.02)) });
}

report(writeGolden('models/hueygeo.json', { module: 'hueygeo.js (geometry), stationtable.js', seed: SEED, cases }));
