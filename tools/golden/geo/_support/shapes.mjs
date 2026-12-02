// Shared by the geo exporters: curves, paths and shapes described as JSON, built with three. The Rust tests build the
// same descriptions with ngc-geo (native/crates/ngc-geo/tests/common/shapes.rs).
//
// curve: { t: 'line' | 'quad' | 'cubic', d: 2 | 3, v: [[x, y(, z)], ...] }
//        { t: 'ellipse', a: [aX, aY, xRadius, yRadius, aStartAngle, aEndAngle, aClockwise, aRotation] }
//        { t: 'arc', a: [aX, aY, aRadius, aStartAngle, aEndAngle, aClockwise] }
//        { t: 'spline', v: [[x, y], ...] }
//        { t: 'catmull', v: [[x, y, z], ...], closed, type, tension }
//        { t: 'path', ops: [...], close?, autoClose? }          (2D)
//        { t: 'curvepath', d, curves: [curve, ...], close?, autoClose? }
// path ops: ['moveTo', x, y], ['lineTo', x, y], ['quadraticCurveTo', cx, cy, x, y], ['bezierCurveTo', ...6],
//   ['splineThru', [[x, y], ...]], ['arc' | 'absarc', x, y, r, a0, a1, cw], ['ellipse' | 'absellipse', ...8],
//   ['closePath'], ['setFromPoints', [[x, y], ...]]
// shape: { ops: [...], holes: [{ ops: [...] }, ...] }

export function makeCurve(T, c) {
  const V = c.d === 3 ? p => new T.Vector3(p[0], p[1], p[2]) : p => new T.Vector2(p[0], p[1]);
  switch (c.t) {
    case 'line': return c.d === 3 ? new T.LineCurve3(V(c.v[0]), V(c.v[1])) : new T.LineCurve(V(c.v[0]), V(c.v[1]));
    case 'quad': return c.d === 3 ? new T.QuadraticBezierCurve3(...c.v.map(V)) : new T.QuadraticBezierCurve(...c.v.map(V));
    case 'cubic': return c.d === 3 ? new T.CubicBezierCurve3(...c.v.map(V)) : new T.CubicBezierCurve(...c.v.map(V));
    case 'ellipse': return new T.EllipseCurve(...c.a);
    case 'arc': return new T.ArcCurve(...c.a);
    case 'spline': return new T.SplineCurve(c.v.map(p => new T.Vector2(p[0], p[1])));
    case 'catmull': return new T.CatmullRomCurve3(c.v.map(p => new T.Vector3(p[0], p[1], p[2])), c.closed, c.type, c.tension);
    case 'path': { const p = runOps(T, new T.Path(), c.ops); if (c.close) p.closePath(); if (c.autoClose) p.autoClose = true; return p; }
    case 'curvepath': { const p = new T.CurvePath(); for (const k of c.curves) p.add(makeCurve(T, k)); if (c.close) p.closePath(); if (c.autoClose) p.autoClose = true; return p; }
    default: throw new Error(`unknown curve ${c.t}`);
  }
}

export function runOps(T, p, ops) {
  for (const [name, ...a] of ops) {
    if (name === 'splineThru' || name === 'setFromPoints') p[name](a[0].map(q => new T.Vector2(q[0], q[1])));
    else p[name](...a);
  }
  return p;
}

export function makeShape(T, s) {
  const sh = runOps(T, new T.Shape(), s.ops);
  for (const h of s.holes || []) sh.holes.push(runOps(T, new T.Path(), h.ops));
  return sh;
}

/** A regular polygon (or star when inner is given) as path ops, centred at (cx, cy). */
export function polyOps(cx, cy, r, n, { inner = 0, start = 0, cw = false } = {}) {
  const ops = [];
  const k = inner ? 2 * n : n;
  for (let i = 0; i < k; i++) {
    const a = start + (cw ? -1 : 1) * i * 2 * Math.PI / k, rr = inner && i % 2 ? inner : r;
    ops.push([i ? 'lineTo' : 'moveTo', cx + rr * Math.cos(a), cy + rr * Math.sin(a)]);
  }
  return ops;
}
