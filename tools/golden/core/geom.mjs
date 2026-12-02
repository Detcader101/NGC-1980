#!/usr/bin/env node
// Golden traces for the three.js (r170) Box3, Triangle and Ray methods ported code measures with: Box3.setFromPoints
// and distanceToPoint, Triangle.closestPointToPoint, Ray.intersectBox / intersectsBox / intersectTriangle.
// Rust side: native/crates/ngc-core/src/three/geom.rs, test tests/geom.rs.
// Every case is one method: `rows` are its arguments flattened, the output rows the result flattened. A miss (null)
// is [0, 0, 0, 0]; a hit is [1, x, y, z]. No transcendental function is inside any of them (a square root is rounded
// exactly): the port must give the same bits.
//   node tools/golden/core/geom.mjs
import { useThree, sampler, writeGolden, report } from '../lib.mjs';

useThree();
const T = await import('three');
if (T.REVISION !== '170') throw new Error(`the port follows three r170; the vendored build is r${T.REVISION}: re-read the maths sources first`);

const SEED = 19800171, r = sampler(SEED);
const N = 80;
const V3 = (a, i = 0) => new T.Vector3(a[i], a[i + 1], a[i + 2]);
const p3 = (s = 5) => [r.range(-s, s), r.range(-s, s), r.range(-s, s)];
const box = () => { const a = p3(), b = p3(); return [Math.min(a[0], b[0]), Math.min(a[1], b[1]), Math.min(a[2], b[2]), Math.max(a[0], b[0]), Math.max(a[1], b[1]), Math.max(a[2], b[2])]; };
const B = (a, i) => new T.Box3(V3(a, i), V3(a, i + 3));
// a direction: mostly aimed at `at` (so that rays hit), sometimes along an axis (a zero component: 1 / 0), sometimes anywhere
const dir = (from, at) => {
  const u = r();
  if (u < 0.15) { const d = [0, 0, 0]; d[r.int(0, 2)] = r() < 0.5 ? 1 : -1; return d; }
  if (u < 0.3) return new T.Vector3(...p3(1)).normalize().toArray();
  return new T.Vector3(at[0] + r.range(-0.6, 0.6) - from[0], at[1] + r.range(-0.6, 0.6) - from[1], at[2] + r.range(-0.6, 0.6) - from[2]).normalize().toArray();
};
const mid = (a, b, c) => [(a[0] + b[0] + c[0]) / 3, (a[1] + b[1] + c[1]) / 3, (a[2] + b[2] + c[2]) / 3];
const hit = v => v ? [1, v.x, v.y, v.z] : [0, 0, 0, 0];

const cases = [];
const kase = (name, rows, f) => cases.push({ name, input: { exact: true, rows }, output: { rows: rows.map(a => { const o = f(a); return Array.isArray(o) ? o : [o]; }) } });
const many = make => Array.from({ length: N }, make);

kase('box3.setFromPoints', many(() => [...p3(), ...p3(), ...p3(), ...p3(), ...p3()]), a => {
  const b = new T.Box3().setFromPoints([0, 3, 6, 9, 12].map(i => V3(a, i)));
  return [...b.min.toArray(), ...b.max.toArray()];
});
kase('box3.distanceToPoint', many(() => [...box(), ...p3(8)]), a => B(a, 0).distanceToPoint(V3(a, 6)));
kase('triangle.closestPointToPoint', many(() => {
  const a = p3(), b = p3(), c = p3();
  // a point over the face, off an edge, off a corner, or anywhere
  const u = r(), m = mid(a, b, c);
  const p = u < 0.4 ? [m[0] + r.range(-1, 1), m[1] + r.range(-1, 1), m[2] + r.range(-1, 1)] : u < 0.7 ? p3(9) : [a[0] + r.range(-2, 2), a[1] + r.range(-2, 2), a[2] + r.range(-2, 2)];
  return [...a, ...b, ...c, ...p];
}), a => new T.Triangle(V3(a, 0), V3(a, 3), V3(a, 6)).closestPointToPoint(V3(a, 9), new T.Vector3()).toArray());
const rayBox = many(() => { const o = p3(8), b = box(); return [...o, ...dir(o, [(b[0] + b[3]) / 2, (b[1] + b[4]) / 2, (b[2] + b[5]) / 2]), ...b]; });
kase('ray.intersectBox', rayBox, a => hit(new T.Ray(V3(a, 0), V3(a, 3)).intersectBox(B(a, 6), new T.Vector3())));
kase('ray.intersectsBox', rayBox, a => new T.Ray(V3(a, 0), V3(a, 3)).intersectsBox(B(a, 6)) ? 1 : 0);
kase('ray.intersectTriangle', many(() => {
  const a = p3(), b = p3(), c = p3(), o = p3(8);
  return [...o, ...dir(o, mid(a, b, c)), ...a, ...b, ...c, r() < 0.5 ? 1 : 0];
}), a => hit(new T.Ray(V3(a, 0), V3(a, 3)).intersectTriangle(V3(a, 6), V3(a, 9), V3(a, 12), a[15] === 1, new T.Vector3())));

report(writeGolden('core/geom.json', { module: 'core/geom', seed: SEED, three: T.REVISION, node: process.version, cases }));
