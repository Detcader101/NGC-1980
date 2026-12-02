#!/usr/bin/env node
// Golden traces for three.js r170's curves (the vendored build): Curve's base methods on every curve class, Path and
// CurvePath, and computeFrenetFrames. Per case: getPoints, getSpacedPoints, getLength, getLengths, getPointAt,
// getTangent, getTangentAt, getUtoTmapping, Frenet frames for 3D curves (open and closed). Values are doubles (not
// stored in a typed array). `exact: true` = no transcendental inside (lines, Beziers, splines, uniform Catmull-Rom,
// polylines): the port must give the same bits; otherwise Tol::DEFAULT. Frenet frames (acos, rotations) are always
// compared at Tol::DEFAULT. Rust side: src/curves.rs, src/path.rs,
// test tests/curves.rs.
//   node tools/golden/geo/curves.mjs
import { useThree, sampler, writeGolden, report } from '../lib.mjs';
import { makeCurve, polyOps } from './_support/shapes.mjs';

useThree();
const T = await import('three');
if (T.REVISION !== '170') throw new Error(`the port follows three r170; the vendored build is r${T.REVISION}`);

const SEED = 19800172, r = sampler(SEED);
const PI = Math.PI;
const flat = pts => pts.flatMap(p => p.toArray());
const US = [0, 0.1, 0.25, 0.5, 0.77, 0.999, 1];

const cases = [];
function add(name, c, { exact, n = 12, spaced = 10, frames = 0 } = {}) {
  const k = makeCurve(T, c);
  const out = {};
  out.points = flat(k.getPoints(n));
  out.spaced = flat(k.getSpacedPoints(spaced));
  out.length = k.getLength();
  out.lengths = k.getLengths(16);
  out.length2 = k.getLength();   // after a getLengths at another division count: recomputed at 200
  out.at = flat(US.map(u => k.getPointAt(u)));
  out.point = flat(US.map(u => k.getPoint(u)));
  out.tangent = flat(US.map(u => k.getTangent(u)));
  out.tangentAt = flat(US.map(u => k.getTangentAt(u)));
  out.utot = US.map(u => k.getUtoTmapping(u));
  out.utotDist = [0.3, 0.9].map(f => k.getUtoTmapping(0, f * out.length));
  if (frames) for (const closed of [false, true]) {
    const f = k.computeFrenetFrames(frames, closed);
    out[closed ? 'framesClosed' : 'frames'] = { tangents: flat(f.tangents), normals: flat(f.normals), binormals: flat(f.binormals) };
  }
  cases.push({ name, input: { curve: c, exact, n, spaced, frames }, output: out });
}
const p2 = () => [r.range(-3, 3), r.range(-3, 3)];
const p3 = () => [r.range(-3, 3), r.range(-3, 3), r.range(-3, 3)];

// ---- the 2D and 3D segment curves (exact)
add('line2', { t: 'line', d: 2, v: [p2(), p2()] }, { exact: true });
add('line3', { t: 'line', d: 3, v: [p3(), p3()] }, { exact: true, frames: 6 });
add('quad2', { t: 'quad', d: 2, v: [p2(), p2(), p2()] }, { exact: true });
add('quad3', { t: 'quad', d: 3, v: [p3(), p3(), p3()] }, { exact: true, frames: 12 });
add('cubic2', { t: 'cubic', d: 2, v: [p2(), p2(), p2(), p2()] }, { exact: true });
add('cubic3', { t: 'cubic', d: 3, v: [p3(), p3(), p3(), p3()] }, { exact: true, frames: 16 });
add('cubic3-exact', { t: 'cubic', d: 3, v: [p3(), p3(), p3(), p3()] }, { exact: true, n: 7 });

// ---- ellipses and arcs (sin / cos)
add('ellipse-default', { t: 'ellipse', a: [0, 0, 1, 1, 0, 2 * PI, false, 0] }, { exact: false });
add('ellipse-rot', { t: 'ellipse', a: [0.5, -1, 2, 0.7, 0.3, 2.4, false, 0.6] }, { exact: false });
add('ellipse-cw', { t: 'ellipse', a: [0, 0, 1.5, 1, 0, PI, true, 0] }, { exact: false });
add('ellipse-cw-full', { t: 'ellipse', a: [0, 0, 1, 1, 0, 2 * PI, true, 0] }, { exact: false });
add('ellipse-neg', { t: 'ellipse', a: [1, 1, 1, 2, 2, -5, false, 0] }, { exact: false });
add('ellipse-zero', { t: 'ellipse', a: [0, 0, 1, 1, 1, 1, false, 0] }, { exact: false });
add('ellipse-wrap', { t: 'ellipse', a: [0, 0, 1, 1, 0, 9, false, 0] }, { exact: false });
add('arc', { t: 'arc', a: [0, 0, 0.6, 1.5 * PI, 0, false] }, { exact: false });

// ---- splines
add('spline', { t: 'spline', v: Array.from({ length: 6 }, p2) }, { exact: true, n: 20 });
add('spline2', { t: 'spline', v: Array.from({ length: 2 }, p2) }, { exact: true, n: 5 });
const ctl = Array.from({ length: 7 }, p3);
for (const type of ['centripetal', 'chordal', 'catmullrom']) for (const closed of [false, true]) {
  add(`catmull-${type}${closed ? '-closed' : ''}`, { t: 'catmull', v: ctl, closed, type, tension: 0.5 }, { exact: type === 'catmullrom', n: 30, frames: 24 });
}
add('catmull-tension', { t: 'catmull', v: ctl.slice(0, 4), closed: false, type: 'catmullrom', tension: 0.2 }, { exact: true, n: 16 });
add('catmull-2pts', { t: 'catmull', v: ctl.slice(0, 2), closed: false, type: 'centripetal', tension: 0.5 }, { exact: false, n: 8, frames: 4 });
add('catmull-dup', { t: 'catmull', v: [[0, 0, 0], [0, 0, 0], [1, 0, 0], [1, 1, 0], [1, 1, 1]], closed: false, type: 'centripetal', tension: 0.5 }, { exact: false, n: 12, frames: 8 });
add('catmull-straight', { t: 'catmull', v: [[0, 0, 0], [0, 0, 1], [0, 0, 2], [0, 0, 3]], closed: false, type: 'centripetal', tension: 0.5 }, { exact: false, n: 6, frames: 6 });

// ---- paths (Path / Shape outlines) and curve paths
add('path-poly', { t: 'path', ops: polyOps(0, 0, 1, 6) }, { exact: true });
add('path-lines', { t: 'path', ops: [['moveTo', 0, 0], ['lineTo', 1, 0], ['lineTo', 1, 1], ['lineTo', 0, 1]], close: true }, { exact: true, n: 3, spaced: 8 });
add('path-mixed', {
  t: 'path', ops: [['moveTo', 0, 0], ['lineTo', 2, 0], ['quadraticCurveTo', 2.5, 0.5, 2, 1], ['bezierCurveTo', 1.5, 1.5, 0.5, 1.5, 0, 1],
    ['splineThru', [[-0.3, 0.6], [-0.2, 0.3]]], ['lineTo', 0, 0]],
}, { exact: true, n: 6, spaced: 20 });
add('path-arcs', {
  t: 'path', ops: [['moveTo', 0, 0], ['lineTo', 1, 0], ['absarc', 1, 0.5, 0.5, -PI / 2, PI / 2, false], ['lineTo', 0, 1], ['arc', 0, -0.5, 0.5, PI / 2, 3 * PI / 2, false]],
}, { exact: false, n: 5, spaced: 30 });
add('path-ellipse', { t: 'path', ops: [['absellipse', 0, 0, 2, 1, 0, 2 * PI, false, 0.3]], autoClose: true }, { exact: false, n: 8, spaced: 16 });
add('path-ellipse-rel', { t: 'path', ops: [['moveTo', 1, 1], ['lineTo', 2, 1], ['ellipse', 0.5, 0, 0.5, 0.25, PI, 0, true, 0]], close: true }, { exact: false, n: 4, spaced: 12 });
add('path-capsule', { t: 'path', ops: [['absarc', 0, -0.35, 0.22, 1.5 * PI, 0], ['absarc', 0, 0.35, 0.22, 0, 0.5 * PI]] }, { exact: false, n: 3, spaced: 10 });
add('path-points', { t: 'path', ops: [['setFromPoints', Array.from({ length: 9 }, p2)]], autoClose: true }, { exact: true, n: 2, spaced: 9 });
add('curvepath3', { t: 'curvepath', d: 3, curves: [{ t: 'line', d: 3, v: [[0, 0, 0], [1, 0, 0]] }, { t: 'quad', d: 3, v: [[1, 0, 0], [2, 0, 0], [2, 1, 0]] }, { t: 'line', d: 3, v: [[2, 1, 0], [2, 1, 2]] }] }, { exact: true, n: 5, spaced: 12, frames: 10 });

report(writeGolden('geo/curves.json', { module: 'three r170 curves, Path, CurvePath', seed: SEED, cases }));
