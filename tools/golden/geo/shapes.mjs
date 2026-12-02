#!/usr/bin/env node
// Golden traces for three.js r170's triangulation and shape geometries (the vendored build): Earcut through
// ShapeUtils.triangulateShape (convex, concave, holes, more than 80 points so the z-order hash is used, collinear and
// repeated points, a closing point, self-intersecting outlines that need the cure and split passes), ShapeUtils.area,
// ShapeGeometry, ExtrudeGeometry (bevel on and off, steps, offsets, holes, several shapes, extrudePath), TubeGeometry
// and CapsuleGeometry. Geometry outputs are digest()s; `exact: true` = no transcendental inside (hashes must be
// equal). Rust side: src/earcut.rs, src/path.rs, src/extrude.rs; test tests/shapes.rs.
//   node tools/golden/geo/shapes.mjs
import { useThree, sampler, writeGolden, report } from '../lib.mjs';
import { digest } from './_support/digest.mjs';
import { makeCurve, makeShape, polyOps } from './_support/shapes.mjs';

useThree();
const T = await import('three');
if (T.REVISION !== '170') throw new Error(`the port follows three r170; the vendored build is r${T.REVISION}`);

const SEED = 19800173, r = sampler(SEED);
const PI = Math.PI;
const cases = [];

// ------------------------------------------------------------------------------------------------ Earcut
const pts = a => a.map(p => new T.Vector2(p[0], p[1]));
function tri(name, contour, holes = []) {
  const c = pts(contour), h = holes.map(pts);
  const faces = T.ShapeUtils.triangulateShape(c, h);
  cases.push({
    name: `earcut/${name}`, input: { kind: 'earcut', contour, holes },
    output: { faces: faces.flat(), contourLen: c.length, holeLens: h.map(x => x.length), area: T.ShapeUtils.area(pts(contour)), cw: T.ShapeUtils.isClockWise(pts(contour)) },
  });
}
const ring = (cx, cy, rad, n, { jitter = 0, cw = false, start = 0 } = {}) => Array.from({ length: n }, (_, i) => {
  const a = start + (cw ? -1 : 1) * i * 2 * PI / n, rr = rad * (1 + (jitter ? r.range(-jitter, jitter) : 0));
  return [cx + rr * Math.cos(a), cy + rr * Math.sin(a)];
});
tri('square', [[0, 0], [1, 0], [1, 1], [0, 1]]);
tri('square-cw', [[0, 0], [0, 1], [1, 1], [1, 0]]);
tri('convex12', ring(0, 0, 1, 12));
tri('star', Array.from({ length: 10 }, (_, i) => { const a = i * PI / 5, rr = i % 2 ? 0.4 : 1; return [rr * Math.cos(a), rr * Math.sin(a)]; }));
tri('hole', [[0, 0], [4, 0], [4, 4], [0, 4]], [[[1, 1], [1, 3], [3, 3], [3, 1]]]);
tri('three-holes', ring(0, 0, 5, 16), [ring(-2, 0, 1, 6, { cw: true }), ring(2, 0, 1, 7, { cw: true }), ring(0, 2.5, 0.8, 5, { cw: true })]);
tri('many-points', ring(0, 0, 10, 150, { jitter: 0.3 }));
tri('many-points-holes', ring(0, 0, 10, 120, { jitter: 0.15 }), [ring(-4, 0, 2, 30, { jitter: 0.1, cw: true }), ring(4, 1, 2.5, 40, { jitter: 0.1, cw: true })]);
tri('collinear', [[0, 0], [1, 0], [2, 0], [3, 0], [3, 1], [3, 2], [1.5, 2], [0, 2], [0, 1]]);
tri('repeated', [[0, 0], [1, 0], [1, 0], [2, 0], [2, 2], [2, 2], [0, 2]]);
tri('closing-point', [[0, 0], [2, 0], [2, 1], [0, 1], [0, 0]], [[[0.5, 0.25], [0.5, 0.75], [1.5, 0.75], [1.5, 0.25], [0.5, 0.25]]]);
tri('figure-eight', [[0, 0], [2, 2], [2, 0], [0, 2]]);
tri('comb', [[0, 0], [10, 0], [10, 1], [9, 1], [9, 5], [8, 5], [8, 1], [7, 1], [7, 5], [6, 5], [6, 1], [5, 1], [5, 5], [4, 5], [4, 1], [3, 1], [3, 5], [2, 5], [2, 1], [1, 1], [1, 5], [0, 5]]);
tri('hole-touching', [[0, 0], [4, 0], [4, 4], [0, 4]], [[[0, 1], [1, 2], [2, 1]]]);
for (let k = 0; k < 8; k++) tri(`random-walk-${k}`, Array.from({ length: 12 + 10 * k }, () => [r.range(-5, 5), r.range(-5, 5)]));
tri('random-walk-big', Array.from({ length: 200 }, () => [r.range(-5, 5), r.range(-5, 5)]));
tri('two-points', [[0, 0], [1, 1]]);
tri('degenerate-line', [[0, 0], [1, 1], [2, 2], [3, 3]]);

// ------------------------------------------------------------------------------------------------ geometries
const TRIG_OPS = new Set(['rotateX', 'rotateY', 'rotateZ']);
function geo(name, input, build, exact) {
  let g = build();
  for (const [op, ...a] of input.ops || []) { if (TRIG_OPS.has(op)) exact = false; g[op](...a); }
  cases.push({ name, input: { ...input, exact }, output: digest(g) });
}
const sq = (s = 1, x = 0, y = 0) => ({ ops: [['moveTo', x, y], ['lineTo', x + s, y], ['lineTo', x + s, y + s], ['lineTo', x, y + s]] });
const roundRect = (w, h, rad) => ({ ops: [['moveTo', -w / 2 + rad, -h / 2], ['lineTo', w / 2 - rad, -h / 2], ['absarc', w / 2 - rad, -h / 2 + rad, rad, -PI / 2, 0, false],
  ['lineTo', w / 2, h / 2 - rad], ['absarc', w / 2 - rad, h / 2 - rad, rad, 0, PI / 2, false], ['lineTo', -w / 2 + rad, h / 2],
  ['absarc', -w / 2 + rad, h / 2 - rad, rad, PI / 2, PI, false], ['lineTo', -w / 2, -h / 2 + rad], ['absarc', -w / 2 + rad, -h / 2 + rad, rad, PI, 1.5 * PI, false]] });
const withHole = { ...sq(4), holes: [{ ops: polyOps(2, 2, 1, 6, { cw: true }) }] };
const withCcwHole = { ...sq(4), holes: [{ ops: polyOps(2, 2, 1, 5) }] };
const cwOutline = { ops: [['moveTo', 0, 0], ['lineTo', 0, 3], ['lineTo', 3, 3], ['lineTo', 3, 0]], holes: [{ ops: polyOps(1.5, 1.5, 0.7, 4) }] };
const lip = { ops: [['moveTo', -0.3, 0], ['lineTo', 0.3, 0], ['quadraticCurveTo', 0.32, 0.06, 0.25, 0.08], ['bezierCurveTo', 0.1, 0.12, -0.1, 0.12, -0.25, 0.08], ['lineTo', -0.3, 0]] };
const circle = (rad, cx = 0, cy = 0) => ({ ops: [['absarc', cx, cy, rad, 0, 2 * PI, false]] });
const ring2 = { ...circle(1), holes: [circle(0.6)] };
const star = { ops: polyOps(0, 0, 1, 7, { inner: 0.45 }) };
const big = { ops: polyOps(0, 0, 3, 100) };   // > 80 points: Earcut's z-order hash

// ---- ShapeGeometry (21 call sites)
const shapeGeo = (name, shapes, segs, exact) => geo(`shape/${name}`, { kind: 'shape', shapes, array: Array.isArray(shapes), segs },
  () => new T.ShapeGeometry(Array.isArray(shapes) ? shapes.map(s => makeShape(T, s)) : makeShape(T, shapes), segs), exact);
shapeGeo('square', sq(), 12, true);
shapeGeo('hole', withHole, 12, true);
shapeGeo('ccw-hole', withCcwHole, 12, true);
shapeGeo('cw-outline', cwOutline, 12, true);
shapeGeo('lip', lip, 12, true);
shapeGeo('lip-5', lip, 5, true);
shapeGeo('circle', circle(0.5), 12, false);
shapeGeo('ring', ring2, 24, false);
shapeGeo('round-rect', roundRect(2, 1, 0.2), 4, false);
shapeGeo('star', star, 12, true);
shapeGeo('big', big, 12, true);
shapeGeo('array', [sq(1), withHole, star], 12, true);

// ---- ExtrudeGeometry (33 call sites)
const ext = (name, shapes, opts, exact, ops) => geo(`extrude/${name}`, { kind: 'extrude', shapes, array: Array.isArray(shapes), opts, ops },
  () => {
    const o = { ...opts };
    if (o.extrudePath) o.extrudePath = makeCurve(T, o.extrudePath);
    return new T.ExtrudeGeometry(Array.isArray(shapes) ? shapes.map(s => makeShape(T, s)) : makeShape(T, shapes), o);
  }, exact);
ext('defaults', sq(), {}, false);
ext('no-bevel', sq(), { depth: 0.12, bevelEnabled: false }, true);
ext('no-bevel-steps', sq(), { depth: 2, steps: 3, bevelEnabled: false }, true);
ext('lip', lip, { depth: 0.36, bevelEnabled: true, bevelThickness: 0.01, bevelSize: 0.01, bevelSegments: 2 }, false, [['translate', 0, 0, -0.33]]);
ext('panel', roundRect(0.3, 0.2, 0.03), { depth: 0.03, bevelEnabled: true, bevelThickness: 0.004, bevelSize: 0.004, bevelSegments: 1, curveSegments: 10 }, false);
ext('rounded-box', roundRect(0.6, 0.4, 0.05), { depth: 0.2, bevelEnabled: true, bevelThickness: 0.05, bevelSize: 0.05, bevelSegments: 3, curveSegments: 2 }, false);
ext('one-segment-bevel', sq(2), { depth: 0.5, bevelSegments: 1 }, true);
ext('offset', sq(2), { depth: 0.5, bevelOffset: 0.05, bevelSize: 0.1, bevelThickness: 0.1, bevelSegments: 4 }, false);
ext('steps-bevel', star, { depth: 1, steps: 3 }, false);
ext('hole', withHole, { depth: 0.4, bevelEnabled: false }, true);
ext('hole-bevel', withHole, { depth: 0.4, bevelThickness: 0.1, bevelSize: 0.05, bevelSegments: 2 }, false);
ext('ccw-hole', withCcwHole, { depth: 0.4, bevelEnabled: false }, true);
ext('cw-outline', cwOutline, { depth: 0.25, bevelEnabled: false }, true);
ext('array', [sq(1), withHole], { depth: 0.3, bevelEnabled: false }, true);
ext('single-in-array', [lip], { depth: 0.012, bevelEnabled: false }, true);
ext('circle', circle(0.5), { depth: 0.1, bevelEnabled: false, curveSegments: 20 }, false, [['translate', 0, 0, -0.018]]);
ext('big', big, { depth: 0.5, bevelEnabled: false }, true);
ext('big-bevel', big, { depth: 0.5, bevelSegments: 2 }, false);
ext('rotated', sq(0.4), { depth: 0.12, bevelEnabled: false }, false, [['rotateX', PI / 2]]);
ext('path-catmull', { ops: polyOps(0, 0, 0.1, 6) }, { steps: 20, extrudePath: { t: 'catmull', v: [[0, 0, 0], [0.3, 0.5, 0.1], [1, 0.8, -0.2], [1.5, 0.4, 0.3]], closed: false, type: 'centripetal', tension: 0.5 } }, false);
ext('path-line', sq(0.2, -0.1, -0.1), { steps: 4, extrudePath: { t: 'line', d: 3, v: [[0, 0, 0], [0, 2, 1]] } }, false);
ext('path-hole', withHole, { steps: 6, extrudePath: { t: 'quad', d: 3, v: [[0, 0, 0], [3, 0, 3], [6, 0, 0]] } }, false);

// ---- TubeGeometry (13)
const tube = (name, curve, args, exact = false) => geo(`tube/${name}`, { kind: 'tube', curve, args }, () => new T.TubeGeometry(makeCurve(T, curve), ...args), exact);
const cr = (v, closed = false, type = 'centripetal', tension = 0.5) => ({ t: 'catmull', v, closed, type, tension });
const wire = [[0, 0, 0], [0.2, 0.1, 0], [0.4, 0.1, 0.2], [0.5, 0.3, 0.4], [0.4, 0.6, 0.5]];
tube('catmull', cr(wire), [24, 0.05, 5]);
tube('catmull-4', cr(wire), [Math.max(4, wire.length * 4), 0.02, 6]);
tube('catmull-closed', cr(wire.slice(0, 4), true), [32, 0.03, 6, true]);
tube('catmull-tension-closed', cr(wire, true, 'catmullrom', 0.2), [40, 0.01, 4, true]);
tube('chordal', cr(wire, false, 'chordal'), [16, 0.1, 8]);
tube('line', { t: 'line', d: 3, v: [[0, 0, 0], [1, 2, 3]] }, [3, 0.2, 6]);
tube('quad', { t: 'quad', d: 3, v: [[-1, -1, 0], [-1, 1, 0], [1, 1, 0]] }, [64, 1, 8]);
tube('cubic', { t: 'cubic', d: 3, v: [[0, 0, 0], [1, 0, 0], [1, 1, 1], [2, 1, 2]] }, [20, 0.1, 7]);
tube('straight', cr([[0, 0, 0], [0, 0, 1], [0, 0, 2], [0, 0, 3]]), [8, 0.014, 4]);
tube('curvepath', { t: 'curvepath', d: 3, curves: [{ t: 'line', d: 3, v: [[0, 0, 0], [0, 1, 0]] }, { t: 'quad', d: 3, v: [[0, 1, 0], [0, 2, 0], [1, 2, 0]] }] }, [12, 0.05, 6]);

// ---- CapsuleGeometry (3)
const cap = (args) => geo(`capsule(${args.join(',')})`, { kind: 'capsule', args }, () => new T.CapsuleGeometry(...args), false);
cap([]);
cap([0.22, 0.7, 3, 6]);
cap([0.2, 0.36, 3, 8]);
cap([0.16, 1.2, 3, 10]);
cap([0.5, 0, 2, 5]);

report(writeGolden('geo/shapes.json', { module: 'three r170 Earcut, ShapeUtils, Shape / Extrude / Tube / Capsule geometry', seed: SEED, cases }));
