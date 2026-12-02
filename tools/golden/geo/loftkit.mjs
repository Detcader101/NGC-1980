#!/usr/bin/env node
// Golden traces for game/js/units/air/loftkit.js (lofted bodies from traced three-views; no three.js inside).
// A synthetic three-view (side top / bottom with masked columns and noise, a top-view half-width, a front view) goes
// through the whole pipeline the aircraft models use: samplers (median, none, override), frontSampler, pl, smooth01,
// stationList (toFixed(5) inside), stationKeys, track (flat runs and the s > 9 limiter), secPt, bodySurface (at,
// normal, params, yToPhi, xToPhi) and gridArrays (default / arc / function UVs, mirrorLeft, keep, flip, off).
// Plus Number.prototype.toFixed(5) on 600 numbers. Rust side: src/loftkit.rs, src/jsfmt.rs; test tests/loftkit.rs.
//   node tools/golden/geo/loftkit.mjs
import { game, sampler as S0, writeGolden, report, sha256, leBytes } from '../lib.mjs';

const L = await game('units/air/loftkit.js');
const SEED = 19800175, r = S0(SEED);
const PI = Math.PI;
const enc = t => ({ sha: sha256(leBytes(t)), b64: Buffer.from(leBytes(t)).toString('base64'), n: t.length });

// ---- a synthetic three-view
const side = [], top = [], front = [];
for (let z = -3.7; z <= 8.9; z += 0.05) {
  const zz = +z.toFixed(4);
  const masked = r() < 0.06;
  const noise = r() < 0.04 ? r.range(-0.3, 0.3) : 0;
  side.push({ z: zz, top: masked ? null : 1.8 - 0.4 * Math.exp(-((zz - 0.5) ** 2)) * 0 + (zz < -2 ? (zz + 3.7) * 0.5 : 0.85) + noise, bottom: r() < 0.03 ? undefined : (zz < -2 ? -0.2 + (zz + 3.7) * 0.1 : 0) });
  top.push({ z: zz, hw: zz > 6 ? null : (zz < -2 ? 0.3 + (zz + 3.7) * 0.4 : 0.98) + (r() < 0.03 ? 0.2 : 0) });
}
for (let y = -0.3; y <= 1.9; y += 0.04) front.push({ y: +y.toFixed(3), left: r() < 0.05 ? null : 0.9 + 0.1 * Math.sin(y * 3), right: 0.92 + 0.08 * Math.sin(y * 3) });
front.reverse();   // unsorted on purpose: frontSampler sorts

const cases = [];
const ZQ = Array.from({ length: 120 }, () => r.range(-4.2, 9.4)).concat([-3.7, 8.9, 0, -2, 6]);

// samplers
const T = L.sampler(side, 'top'), B = L.sampler(side, 'bottom'), W = L.sampler(top, 'hw', { median: 0.2 });
const T0 = L.sampler(side, 'top', { median: 0 }), OV = L.sampler(top, 'hw', { override: z => (z < 0 ? -1 : null) }), EMPTY = L.sampler(side, 'nothing');
const F = L.frontSampler(front, { median: 0.15 });
cases.push({
  name: 'samplers', input: { side, top, front, zq: ZQ },
  output: { T: ZQ.map(T), B: ZQ.map(B), W: ZQ.map(W), T0: ZQ.map(T0), OV: ZQ.map(OV), EMPTY: ZQ.map(z => EMPTY(z) === null ? 1 : 0), F: ZQ.map(z => F(z / 5)) },
});

// pl, smooth01
const PL = [[-3, 2], [0, 4], [2, 4], [6, 9]];
cases.push({ name: 'pl-smooth01', input: { pl: PL, zq: ZQ }, output: { pl: ZQ.map(L.pl(PL)), sm: ZQ.map(z => L.smooth01(-1, 3, z)) } });

// stationList
const RANGES = [[-3.7, -2.0, 0.025], [-2.0, 2.6, 0.1], [2.6, 8.9, 0.15]], EXTRA = [-1.85, 0.8, 2.6, -2.0000001, 5.123456789];
const zs = L.stationList(RANGES, EXTRA);
cases.push({ name: 'stationList', input: { ranges: RANGES, extra: EXTRA }, output: { zs } });

// track on hand-made keys: flat runs (d = 0), a spike (s > 9), a sign change
const TK = [[0, 1, 0, 5], [1, 1, 2, 5], [2, 1, 2.1, 9], [2.1, 3, 8, 9], [3, 3, 8.2, 2], [5, 0, 8.4, 2], [7, 0.5, 20, 2]];
const tk = L.track(TK), TZ = Array.from({ length: 80 }, () => r.range(-1, 8));
cases.push({ name: 'track', input: { keys: TK, zq: TZ }, output: { v: TZ.flatMap(z => tk(z)) } });

// secPt over a spread of parameters
const SP = Array.from({ length: 200 }, () => [r.range(0.5, 2), r.range(-1, 0.2), r.range(0, 1.2), r.range(0.2, 0.6), r.range(2, 10), r.range(2, 12), r.range(0, 2 * PI), r() < 0.5 ? 0 : r.range(0, 0.1), r() < 0.5 ? 0 : r.range(0, 0.06)]);
cases.push({ name: 'secPt', input: { rows: SP }, output: { v: SP.flatMap(a => { const o = L.secPt(...a.slice(0, 7), {}, a[7], a[8]); return [o.x, o.y]; }) } });

// stationKeys + bodySurface
const NT = L.pl([[-3.7, 2.5], [-2, 4], [3, 6], [8.9, 3]]), NB = L.pl([[-3.7, 2.2], [0, 9], [8.9, 3]]);
const keys = L.stationKeys(zs, z => { const t = T(z), b = B(z); return { T: t, B: b, W: W(z) ?? 0.2, ym: b + 0.55 * (t - b), nT: NT(z), nB: NB(z), lean: z > -2 && z < 3 ? 0.06 : 0, crown: z > 0 ? 0.04 : undefined }; });
const S = L.bodySurface(keys);
const PQ = Array.from({ length: 150 }, () => [r.range(S.z0, S.z1), r.range(0, 2 * PI)]).concat([[S.z0, 0], [S.z1, PI], [S.z0, PI / 2]]);
cases.push({
  name: 'bodySurface', input: { zq: PQ },
  output: {
    keys: keys.flat(), z0: S.z0, z1: S.z1,
    at: PQ.flatMap(([z, p]) => { const o = S.at(z, p); return [o.x, o.y, o.z]; }),
    normal: PQ.flatMap(([z, p]) => { const o = S.normal(z, p); return [o.x, o.y, o.z]; }),
    params: PQ.slice(0, 40).flatMap(([z]) => S.params(z)),
    yToPhi: PQ.slice(0, 40).flatMap(([z]) => [S.yToPhi(z, 0.5), S.yToPhi(z, 1.2, -1)]),
    xToPhi: PQ.slice(0, 40).flatMap(([z]) => [S.xToPhi(z, 0.4), S.xToPhi(z, -0.3, false, -1), S.xToPhi(z, 0.6, true, -1)]),
  },
});

// gridArrays
const gz = L.stationList([[-3.7, 8.9, 0.4]]), phis = Array.from({ length: 25 }, (_, i) => i / 24 * L.TAU);
const grid = (name, opts) => {
  const g = L.gridArrays(S, gz, phis, opts);
  cases.push({ name: `grid/${name}`, input: { opt: name }, output: { position: enc(g.position), normal: enc(g.normal), uv: enc(g.uv), index: g.index } });
};
grid('default', {});
grid('arc', { uv: 'arc' });
grid('arc-nomirror', { uv: 'arc', mirrorLeft: false });
grid('fn-uv', { uv: (z, p) => [z * 0.5, Math.cos(p)] });
grid('keep-flip-off', { keep: (i, j) => !(i > 10 && i < 15 && j > 3 && j < 7), flip: true, off: 0.004 });

// toFixed(5)
const TF = Array.from({ length: 600 }, () => { const k = r(); return k < 0.3 ? r.range(-10, 10) : k < 0.5 ? Math.round(r.range(-1e6, 1e6)) / 1e6 + 5e-6 : k < 0.7 ? r.int(-5000, 5000) / 64 : k < 0.85 ? r.range(-1e-5, 1e-5) : r.range(-1e9, 1e9); });
cases.push({ name: 'toFixed5', input: { x: TF }, output: { v: TF.map(x => +x.toFixed(5)), neg: TF.map(x => Object.is(+x.toFixed(5), -0) ? 1 : 0) } });

report(writeGolden('geo/loftkit.json', { module: 'game/js/units/air/loftkit.js', seed: SEED, cases }));
