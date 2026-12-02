#!/usr/bin/env node
// Golden traces for the three.js maths the game computes with (the vendored r170): Vector2 / 3 / 4, Quaternion,
// Euler, Matrix3 / 4, MathUtils. Rust side: native/crates/ngc-core/src/three/, test tests/three.rs.
// Every case is one method: `rows` are its arguments flattened (`this` first, then the arguments in order), the
// output rows are the result flattened. `exact: true` = no transcendental function inside: the port must give the
// same bits. An Euler order travels as an index into ORDERS.
//   node tools/golden/core/three.mjs
import { useThree, sampler, writeGolden, report } from '../lib.mjs';

useThree();
const T = await import('three');
if (T.REVISION !== '170') throw new Error(`the port follows three r170; the vendored build is r${T.REVISION}: re-read the maths sources first`);

const SEED = 19800170, r = sampler(SEED);
const ORDERS = ['XYZ', 'YXZ', 'ZXY', 'ZYX', 'YZX', 'XZY'];
const N = 40;

// ---- samplers (each returns a flat array of numbers)
const num = () => r.range(-1, 1) * Math.pow(10, r.int(-3, 3));
const small = () => r.range(-3, 3);
const v2 = () => [num(), num()];
const v3 = () => [num(), num(), num()];
const v4 = () => [num(), num(), num(), num()];
const unit3 = () => new T.Vector3(small(), small(), small()).normalize().toArray();
const quat = () => new T.Quaternion(small(), small(), small(), small()).normalize().toArray();   // unit
const quatRaw = () => [small(), small(), small(), small()];
const ang = () => r() < 0.2 ? r.range(-50, 50) : r.range(-Math.PI, Math.PI);
const euler = () => [ang(), ang(), ang(), r.int(0, 5)];
const t01 = () => r() < 0.15 ? r.range(-0.5, 1.5) : r();
const scale3 = () => [r.range(0.2, 4), r.range(0.2, 4), r.range(0.2, 4)];
const trs = () => new T.Matrix4().compose(V3(v3()), Q(quat()), V3(scale3())).toArray();       // a transform matrix
const rot = () => new T.Matrix4().makeRotationFromQuaternion(Q(quat())).toArray();              // a pure rotation
const m4any = () => Array.from({ length: 16 }, small);
const m3any = () => Array.from({ length: 9 }, small);

// ---- builders from a row
const V2 = (a, i = 0) => new T.Vector2(a[i], a[i + 1]);
const V3 = (a, i = 0) => new T.Vector3(a[i], a[i + 1], a[i + 2]);
const V4 = (a, i = 0) => new T.Vector4(a[i], a[i + 1], a[i + 2], a[i + 3]);
const Q = (a, i = 0) => new T.Quaternion(a[i], a[i + 1], a[i + 2], a[i + 3]);
const E = (a, i = 0) => new T.Euler(a[i], a[i + 1], a[i + 2], ORDERS[a[i + 3]]);
const M4 = (a, i = 0) => new T.Matrix4().fromArray(a, i);
const M3 = (a, i = 0) => new T.Matrix3().fromArray(a, i);
const eul = e => [e.x, e.y, e.z];
const cat = (...parts) => () => parts.flatMap(p => p());
const one = x => [x];

const cases = [];
/** One method: `gen` makes a row of arguments, `f` maps a row to the flat result, `extra` are hand-picked rows. */
function op(name, exact, gen, f, extra = []) {
  const rows = [];
  for (let i = 0; i < N; i++) { const row = gen(); rows.push(Array.isArray(row) ? row : [row]); }
  rows.push(...extra);
  cases.push({ name, input: { exact, rows }, output: { rows: rows.map(a => { const o = f(a); return Array.isArray(o) ? o : [o]; }) } });
}
const s = () => [num()];

// ---------------------------------------------------------------------------------------------- Vector3
const Z3 = [0, 0, 0];
op('v3.add', true, cat(v3, v3), a => V3(a).add(V3(a, 3)).toArray());
op('v3.addScalar', true, cat(v3, s), a => V3(a).addScalar(a[3]).toArray());
op('v3.addScaledVector', true, cat(v3, v3, s), a => V3(a).addScaledVector(V3(a, 3), a[6]).toArray());
op('v3.sub', true, cat(v3, v3), a => V3(a).sub(V3(a, 3)).toArray());
op('v3.subScalar', true, cat(v3, s), a => V3(a).subScalar(a[3]).toArray());
op('v3.multiply', true, cat(v3, v3), a => V3(a).multiply(V3(a, 3)).toArray());
op('v3.multiplyScalar', true, cat(v3, s), a => V3(a).multiplyScalar(a[3]).toArray());
op('v3.divide', true, cat(v3, v3), a => V3(a).divide(V3(a, 3)).toArray());
op('v3.divideScalar', true, cat(v3, s), a => V3(a).divideScalar(a[3]).toArray());
op('v3.min', true, cat(v3, v3), a => V3(a).min(V3(a, 3)).toArray());
op('v3.max', true, cat(v3, v3), a => V3(a).max(V3(a, 3)).toArray());
op('v3.clamp', true, cat(v3, v3, v3), a => V3(a).clamp(V3(a, 3), V3(a, 6)).toArray());
op('v3.clampScalar', true, cat(v3, s, s), a => V3(a).clampScalar(a[3], a[4]).toArray());
op('v3.clampLength', true, cat(v3, () => [r.range(0, 2), r.range(2, 50)]), a => V3(a).clampLength(a[3], a[4]).toArray(), [[...Z3, 1, 2]]);
op('v3.floor', true, () => [small(), small(), small()], a => V3(a).floor().toArray(), [[-0.5, 2, -3]]);
op('v3.ceil', true, () => [small(), small(), small()], a => V3(a).ceil().toArray(), [[0.5, 2, -3.5]]);
op('v3.round', true, () => [small(), small(), small()], a => V3(a).round().toArray(), [[0.5, -0.5, 2.5], [-1.5, 1.5, -2.5]]);
op('v3.roundToZero', true, () => [small(), small(), small()], a => V3(a).roundToZero().toArray());
op('v3.negate', true, v3, a => V3(a).negate().toArray());
op('v3.dot', true, cat(v3, v3), a => V3(a).dot(V3(a, 3)));
op('v3.lengthSq', true, v3, a => V3(a).lengthSq());
op('v3.length', true, v3, a => V3(a).length());
op('v3.manhattanLength', true, v3, a => V3(a).manhattanLength());
op('v3.normalize', true, v3, a => V3(a).normalize().toArray(), [Z3, [1e-200, 0, 0], [3, 4, 0]]);
op('v3.setLength', true, cat(v3, s), a => V3(a).setLength(a[3]).toArray(), [[...Z3, 5]]);
op('v3.lerp', true, cat(v3, v3, t01), a => V3(a).lerp(V3(a, 3), a[6]).toArray());
op('v3.lerpVectors', true, cat(v3, v3, t01), a => new T.Vector3().lerpVectors(V3(a), V3(a, 3), a[6]).toArray());
op('v3.cross', true, cat(v3, v3), a => V3(a).cross(V3(a, 3)).toArray());
op('v3.crossVectors', true, cat(v3, v3), a => new T.Vector3().crossVectors(V3(a), V3(a, 3)).toArray());
op('v3.projectOnVector', true, cat(v3, v3), a => V3(a).projectOnVector(V3(a, 3)).toArray(), [[1, 2, 3, ...Z3]]);
op('v3.projectOnPlane', true, cat(v3, unit3), a => V3(a).projectOnPlane(V3(a, 3)).toArray());
op('v3.reflect', true, cat(v3, unit3), a => V3(a).reflect(V3(a, 3)).toArray());
op('v3.angleTo', false, cat(v3, v3), a => V3(a).angleTo(V3(a, 3)), [[1, 2, 3, ...Z3], [1, 0, 0, 1, 0, 0], [1, 0, 0, -1, 0, 0], [0, 2, 0, 0, 0, 3]]);
op('v3.distanceTo', true, cat(v3, v3), a => V3(a).distanceTo(V3(a, 3)));
op('v3.distanceToSquared', true, cat(v3, v3), a => V3(a).distanceToSquared(V3(a, 3)));
op('v3.manhattanDistanceTo', true, cat(v3, v3), a => V3(a).manhattanDistanceTo(V3(a, 3)));
op('v3.applyEuler', false, cat(v3, euler), a => V3(a).applyEuler(E(a, 3)).toArray());
op('v3.applyAxisAngle', false, cat(v3, unit3, ang), a => V3(a).applyAxisAngle(V3(a, 3), a[6]).toArray());
op('v3.applyMatrix3', true, cat(v3, m3any), a => V3(a).applyMatrix3(M3(a, 3)).toArray());
op('v3.applyNormalMatrix', true, cat(v3, m3any), a => V3(a).applyNormalMatrix(M3(a, 3)).toArray());
op('v3.applyMatrix4', true, cat(v3, () => r() < 0.5 ? trs() : m4any()), a => V3(a).applyMatrix4(M4(a, 3)).toArray());
op('v3.applyQuaternion', true, cat(v3, () => r() < 0.7 ? quat() : quatRaw()), a => V3(a).applyQuaternion(Q(a, 3)).toArray());
op('v3.transformDirection', true, cat(v3, trs), a => V3(a).transformDirection(M4(a, 3)).toArray());
op('v3.setFromSphericalCoords', false, () => [r.range(0, 50), r.range(0, Math.PI), ang()], a => new T.Vector3().setFromSphericalCoords(a[0], a[1], a[2]).toArray());
op('v3.setFromCylindricalCoords', false, () => [r.range(0, 50), ang(), num()], a => new T.Vector3().setFromCylindricalCoords(a[0], a[1], a[2]).toArray());
op('v3.setFromMatrixPosition', true, trs, a => new T.Vector3().setFromMatrixPosition(M4(a)).toArray());
op('v3.setFromMatrixScale', true, trs, a => new T.Vector3().setFromMatrixScale(M4(a)).toArray());
op('v3.setFromMatrixColumn', true, cat(m4any, () => [r.int(0, 3)]), a => new T.Vector3().setFromMatrixColumn(M4(a), a[16]).toArray());

// ---------------------------------------------------------------------------------------------- Vector2
op('v2.add', true, cat(v2, v2), a => V2(a).add(V2(a, 2)).toArray());
op('v2.addScaledVector', true, cat(v2, v2, s), a => V2(a).addScaledVector(V2(a, 2), a[4]).toArray());
op('v2.sub', true, cat(v2, v2), a => V2(a).sub(V2(a, 2)).toArray());
op('v2.multiply', true, cat(v2, v2), a => V2(a).multiply(V2(a, 2)).toArray());
op('v2.multiplyScalar', true, cat(v2, s), a => V2(a).multiplyScalar(a[2]).toArray());
op('v2.divideScalar', true, cat(v2, s), a => V2(a).divideScalar(a[2]).toArray());
op('v2.min', true, cat(v2, v2), a => V2(a).min(V2(a, 2)).toArray());
op('v2.max', true, cat(v2, v2), a => V2(a).max(V2(a, 2)).toArray());
op('v2.clampLength', true, cat(v2, () => [r.range(0, 2), r.range(2, 50)]), a => V2(a).clampLength(a[2], a[3]).toArray(), [[0, 0, 1, 2]]);
op('v2.round', true, () => [small(), small()], a => V2(a).round().toArray(), [[0.5, -0.5], [-1.5, 2.5]]);
op('v2.dot', true, cat(v2, v2), a => V2(a).dot(V2(a, 2)));
op('v2.cross', true, cat(v2, v2), a => V2(a).cross(V2(a, 2)));
op('v2.length', true, v2, a => V2(a).length());
op('v2.normalize', true, v2, a => V2(a).normalize().toArray(), [[0, 0]]);
op('v2.setLength', true, cat(v2, s), a => V2(a).setLength(a[2]).toArray());
op('v2.lerp', true, cat(v2, v2, t01), a => V2(a).lerp(V2(a, 2), a[4]).toArray());
op('v2.distanceTo', true, cat(v2, v2), a => V2(a).distanceTo(V2(a, 2)));
op('v2.applyMatrix3', true, cat(v2, m3any), a => V2(a).applyMatrix3(M3(a, 2)).toArray());
op('v2.angle', false, v2, a => V2(a).angle(), [[1, 0], [0, 1], [-1, 0], [0, -1]]);
op('v2.angleTo', false, cat(v2, v2), a => V2(a).angleTo(V2(a, 2)), [[1, 2, 0, 0]]);
op('v2.rotateAround', false, cat(v2, v2, ang), a => V2(a).rotateAround(V2(a, 2), a[4]).toArray());

// ---------------------------------------------------------------------------------------------- Vector4
op('v4.add', true, cat(v4, v4), a => V4(a).add(V4(a, 4)).toArray());
op('v4.multiplyScalar', true, cat(v4, s), a => V4(a).multiplyScalar(a[4]).toArray());
op('v4.applyMatrix4', true, cat(v4, m4any), a => V4(a).applyMatrix4(M4(a, 4)).toArray());
op('v4.dot', true, cat(v4, v4), a => V4(a).dot(V4(a, 4)));
op('v4.length', true, v4, a => V4(a).length());
op('v4.normalize', true, v4, a => V4(a).normalize().toArray(), [[0, 0, 0, 0]]);
op('v4.lerp', true, cat(v4, v4, t01), a => V4(a).lerp(V4(a, 4), a[8]).toArray());

// ---------------------------------------------------------------------------------------------- Quaternion
const HALF = Math.PI / 2;
op('q.setFromEuler', false, euler, a => new T.Quaternion().setFromEuler(E(a)).toArray(), ORDERS.map((_, i) => [0.3, HALF, -0.2, i]));
op('q.setFromAxisAngle', false, cat(unit3, ang), a => new T.Quaternion().setFromAxisAngle(V3(a), a[3]).toArray());
op('q.setFromRotationMatrix', true, () => r() < 0.8 ? rot() : new T.Matrix4().makeRotationFromEuler(new T.Euler(r.pick([Math.PI, 0, HALF]), r.pick([Math.PI, 0, -HALF]), ang())).toArray(),
  a => new T.Quaternion().setFromRotationMatrix(M4(a)).toArray(),
  [new T.Matrix4().toArray(), new T.Matrix4().makeScale(1, -1, -1).toArray(), new T.Matrix4().makeScale(-1, 1, -1).toArray(), new T.Matrix4().makeScale(-1, -1, 1).toArray()]);
op('q.setFromUnitVectors', true, cat(unit3, unit3), a => new T.Quaternion().setFromUnitVectors(V3(a), V3(a, 3)).toArray(),
  [[1, 0, 0, -1, 0, 0], [0, 0, 1, 0, 0, -1], [0, 1, 0, 0, -1, 0], [0, 1, 0, 0, 1, 0], [0.6, 0, 0.8, -0.6, 0, -0.8]]);
op('q.angleTo', false, cat(quat, quat), a => Q(a).angleTo(Q(a, 4)), [[0, 0, 0, 1, 0, 0, 0, 1], [0, 0, 0, 1, 0, 0, 0, -1]]);
op('q.rotateTowards', false, cat(quat, quat, () => [r.range(0, 2)]), a => Q(a).rotateTowards(Q(a, 4), a[8]).toArray(), [[0, 0, 0, 1, 0, 0, 0, 1, 0.5]]);
op('q.conjugate', true, quatRaw, a => Q(a).conjugate().toArray());
op('q.invert', true, quat, a => Q(a).invert().toArray());
op('q.dot', true, cat(quatRaw, quatRaw), a => Q(a).dot(Q(a, 4)));
op('q.lengthSq', true, quatRaw, a => Q(a).lengthSq());
op('q.length', true, quatRaw, a => Q(a).length());
op('q.normalize', true, quatRaw, a => Q(a).normalize().toArray(), [[0, 0, 0, 0]]);
op('q.multiply', true, cat(quat, quat), a => Q(a).multiply(Q(a, 4)).toArray());
op('q.premultiply', true, cat(quat, quat), a => Q(a).premultiply(Q(a, 4)).toArray());
op('q.multiplyQuaternions', true, cat(quatRaw, quatRaw), a => new T.Quaternion().multiplyQuaternions(Q(a), Q(a, 4)).toArray());
{
  const q0 = quat(), near = Q(q0).multiply(new T.Quaternion().setFromAxisAngle(new T.Vector3(0, 1, 0), 1e-9)).toArray();
  op('q.slerp', false, cat(quat, quat, t01), a => Q(a).slerp(Q(a, 4), a[8]).toArray(), [
    [...q0, ...quat(), 0], [...q0, ...quat(), 1], [...q0, ...q0, 0.3], [...q0, ...q0.map(v => -v), 0.3],
    [...q0, ...near, 0.4], [0, 0, 0, 1, 1, 0, 0, 0, 0.5], [0, 0, 0, 1, 0, 0, 0, 1, 0.5]]);
  op('q.slerpQuaternions', false, cat(quat, quat, t01), a => new T.Quaternion().slerpQuaternions(Q(a), Q(a, 4), a[8]).toArray());
}

// ---------------------------------------------------------------------------------------------- Euler
const gimbal = ORDERS.flatMap((_, i) => [[0.4, HALF, -0.3, i], [HALF, 0.2, 0.1, i], [0.1, -0.2, HALF, i], [-HALF, 0.5, 0.2, i], [0.3, -HALF, 0.6, i], [0.2, 0.7, -HALF, i]]);
// the rotation as matrix elements, then the order to read it in
const rotOrd = () => [...rot(), r.int(0, 5)];
op('e.setFromRotationMatrix', false, rotOrd, a => eul(new T.Euler().setFromRotationMatrix(M4(a), ORDERS[a[16]])),
  gimbal.flatMap(g => ORDERS.map((_, j) => [...new T.Matrix4().makeRotationFromEuler(E(g)).toArray(), j])));
op('e.setFromQuaternion', false, cat(quat, () => [r.int(0, 5)]), a => eul(new T.Euler().setFromQuaternion(Q(a), ORDERS[a[4]])),
  gimbal.map(g => [...new T.Quaternion().setFromEuler(E(g)).toArray(), g[3]]));
op('e.reorder', false, cat(euler, () => [r.int(0, 5)]), a => eul(E(a).reorder(ORDERS[a[4]])));

// ---------------------------------------------------------------------------------------------- Matrix4
const I4 = new T.Matrix4().toArray();
op('m4.set', true, m4any, a => new T.Matrix4().set(...a).toArray());
op('m4.multiply', true, cat(trs, trs), a => M4(a).multiply(M4(a, 16)).toArray());
op('m4.premultiply', true, cat(m4any, m4any), a => M4(a).premultiply(M4(a, 16)).toArray());
op('m4.multiplyMatrices', true, cat(m4any, m4any), a => new T.Matrix4().multiplyMatrices(M4(a), M4(a, 16)).toArray());
op('m4.multiplyScalar', true, cat(m4any, s), a => M4(a).multiplyScalar(a[16]).toArray());
op('m4.determinant', true, () => r() < 0.5 ? trs() : m4any(), a => M4(a).determinant(), [I4]);
op('m4.transpose', true, m4any, a => M4(a).transpose().toArray());
op('m4.invert', true, () => r() < 0.5 ? trs() : m4any(), a => M4(a).invert().toArray(), [I4, new T.Matrix4().makeScale(1, 0, 1).toArray(), new Array(16).fill(0)]);
op('m4.scale', true, cat(m4any, v3), a => M4(a).scale(V3(a, 16)).toArray());
op('m4.getMaxScaleOnAxis', true, () => r() < 0.5 ? trs() : m4any(), a => M4(a).getMaxScaleOnAxis());
op('m4.compose', true, cat(v3, () => r() < 0.8 ? quat() : quatRaw(), scale3), a => new T.Matrix4().compose(V3(a), Q(a, 3), V3(a, 7)).toArray());
op('m4.decompose', true, () => r() < 0.8 ? trs() : new T.Matrix4().compose(V3(v3()), Q(quat()), new T.Vector3(-r.range(0.2, 4), r.range(0.2, 4), r.range(0.2, 4))).toArray(),
  a => { const p = new T.Vector3(), q = new T.Quaternion(), sc = new T.Vector3(); M4(a).decompose(p, q, sc); return [...p.toArray(), ...q.toArray(), ...sc.toArray()]; }, [I4]);
op('m4.extractRotation', true, trs, a => new T.Matrix4().extractRotation(M4(a)).toArray());
op('m4.makeBasis', true, cat(v3, v3, v3), a => new T.Matrix4().makeBasis(V3(a), V3(a, 3), V3(a, 6)).toArray());
op('m4.extractBasis', true, m4any, a => { const x = new T.Vector3(), y = new T.Vector3(), z = new T.Vector3(); M4(a).extractBasis(x, y, z); return [...x.toArray(), ...y.toArray(), ...z.toArray()]; });
// lookAt keeps the elements it does not write: start from a matrix that is not the identity
op('m4.lookAt', true, cat(m4any, v3, v3, () => r() < 0.7 ? [0, 1, 0] : unit3()), a => M4(a).lookAt(V3(a, 16), V3(a, 19), V3(a, 22)).toArray(), [
  [...I4, 1, 2, 3, 1, 2, 3, 0, 1, 0],        // eye = target
  [...I4, 0, 5, 0, 0, 0, 0, 0, 1, 0],        // looking straight down with up = Y
  [...I4, 0, 0, 5, 0, 0, 0, 0, 0, 1],        // looking along Z with up = Z
  [...I4, 0, 0, -5, 0, 0, 0, 0, 0, -1]]);
op('m4.setPosition', true, cat(m4any, v3), a => M4(a).setPosition(V3(a, 16)).toArray());
op('m4.copyPosition', true, cat(m4any, m4any), a => M4(a).copyPosition(M4(a, 16)).toArray());
op('m4.makeTranslation', true, v3, a => new T.Matrix4().makeTranslation(a[0], a[1], a[2]).toArray());
op('m4.makeScale', true, v3, a => new T.Matrix4().makeScale(a[0], a[1], a[2]).toArray());
op('m4.makeShear', true, () => [...v3(), ...v3()], a => new T.Matrix4().makeShear(...a).toArray());
op('m4.setFromMatrix3', true, m3any, a => new T.Matrix4().setFromMatrix3(M3(a)).toArray());
op('m4.makeRotationFromQuaternion', true, () => r() < 0.8 ? quat() : quatRaw(), a => new T.Matrix4().makeRotationFromQuaternion(Q(a)).toArray());
op('m4.makeRotationFromEuler', false, euler, a => new T.Matrix4().makeRotationFromEuler(E(a)).toArray());
op('m4.makeRotationX', false, ang, a => new T.Matrix4().makeRotationX(a[0]).toArray());
op('m4.makeRotationY', false, ang, a => new T.Matrix4().makeRotationY(a[0]).toArray());
op('m4.makeRotationZ', false, ang, a => new T.Matrix4().makeRotationZ(a[0]).toArray());
op('m4.makeRotationAxis', false, cat(unit3, ang), a => new T.Matrix4().makeRotationAxis(V3(a), a[3]).toArray());
op('m4.makePerspective', true, () => { const w = r.range(0.01, 2), h = r.range(0.01, 2), n = r.range(0.01, 2); return [-w, w, h, -h, n, n + r.range(1, 20000)]; }, a => new T.Matrix4().makePerspective(...a).toArray());
op('m4.makeOrthographic', true, () => { const w = r.range(1, 500), h = r.range(1, 500), n = r.range(0.01, 2); return [-w, w, h, -h, n, n + r.range(1, 20000)]; }, a => new T.Matrix4().makeOrthographic(...a).toArray());

// ---------------------------------------------------------------------------------------------- Matrix3
op('m3.set', true, m3any, a => new T.Matrix3().set(...a).toArray());
op('m3.setFromMatrix4', true, m4any, a => new T.Matrix3().setFromMatrix4(M4(a)).toArray());
op('m3.multiply', true, cat(m3any, m3any), a => M3(a).multiply(M3(a, 9)).toArray());
op('m3.premultiply', true, cat(m3any, m3any), a => M3(a).premultiply(M3(a, 9)).toArray());
op('m3.multiplyScalar', true, cat(m3any, s), a => M3(a).multiplyScalar(a[9]).toArray());
op('m3.determinant', true, m3any, a => M3(a).determinant());
op('m3.invert', true, m3any, a => M3(a).invert().toArray(), [new Array(9).fill(0), [1, 0, 0, 0, 0, 0, 0, 0, 1]]);
op('m3.transpose', true, m3any, a => M3(a).transpose().toArray());
op('m3.getNormalMatrix', true, trs, a => new T.Matrix3().getNormalMatrix(M4(a)).toArray());

// ---------------------------------------------------------------------------------------------- Color
// (colour management on, working space linear sRGB: a hex is sRGB and is stored linear)
const C = (a, i = 0) => new T.Color(a[i], a[i + 1], a[i + 2]);
const col = () => [r(), r(), r()];
const hex = () => [r.int(0, 0xffffff)];
op('c.setHex', false, hex, a => new T.Color(a[0]).toArray(), [[0], [0xffffff], [0x4a5a3a], [0x0a0a0a], [0x808080]]);
op('c.getHex', false, col, a => C(a).getHex(), [[0, 0, 0], [1, 1, 1], [0.5, 0.25, 0.75], [1.5, -0.2, 0.003]]);
op('c.hexRoundTrip', false, hex, a => new T.Color(a[0]).getHex());
op('c.setHSL', true, () => [r.range(-1, 2), r.range(-0.2, 1.2), r.range(-0.2, 1.2)], a => new T.Color().setHSL(a[0], a[1], a[2]).toArray(), [[0, 0, 0.5], [1 / 3, 1, 0.5], [0.5, 0.5, 0.25]]);
op('c.getHSL', true, col, a => { const h = C(a).getHSL({}); return [h.h, h.s, h.l]; }, [[0.3, 0.3, 0.3], [1, 0, 0], [0, 1, 0], [0, 0, 1], [0.2, 0.2, 0.7], [0.7, 0.2, 0.2]]);
op('c.offsetHSL', true, cat(col, () => [r.range(-0.3, 0.3), r.range(-0.3, 0.3), r.range(-0.3, 0.3)]), a => C(a).offsetHSL(a[3], a[4], a[5]).toArray());
op('c.convertSRGBToLinear', false, col, a => C(a).convertSRGBToLinear().toArray(), [[0.04, 0.04045, 0.05]]);
op('c.convertLinearToSRGB', false, col, a => C(a).convertLinearToSRGB().toArray(), [[0.003, 0.0031308, 0.004]]);
op('c.add', true, cat(col, col), a => C(a).add(C(a, 3)).toArray());
op('c.addScalar', true, cat(col, s), a => C(a).addScalar(a[3]).toArray());
op('c.sub', true, cat(col, col), a => C(a).sub(C(a, 3)).toArray());
op('c.multiply', true, cat(col, col), a => C(a).multiply(C(a, 3)).toArray());
op('c.multiplyScalar', true, cat(col, s), a => C(a).multiplyScalar(a[3]).toArray());
op('c.lerp', true, cat(col, col, t01), a => C(a).lerp(C(a, 3), a[6]).toArray());
op('c.lerpColors', true, cat(col, col, t01), a => new T.Color().lerpColors(C(a), C(a, 3), a[6]).toArray());
op('c.lerpHSL', true, cat(col, col, t01), a => C(a).lerpHSL(C(a, 3), a[6]).toArray());
op('c.applyMatrix3', true, cat(col, m3any), a => C(a).applyMatrix3(M3(a, 3)).toArray());

// ---------------------------------------------------------------------------------------------- MathUtils
const MU = T.MathUtils;
op('mu.clamp', true, () => [num(), -r.range(0, 5), r.range(0, 5)], a => MU.clamp(a[0], a[1], a[2]));
op('mu.euclideanModulo', true, () => [num(), r.range(0.1, 10)], a => MU.euclideanModulo(a[0], a[1]), [[-1, 360], [725, 360], [-0.5, 1]]);
op('mu.mapLinear', true, () => [num(), num(), num(), num(), num()], a => MU.mapLinear(...a));
op('mu.inverseLerp', true, () => [num(), num(), num()], a => MU.inverseLerp(...a), [[2, 2, 5]]);
op('mu.lerp', true, () => [num(), num(), t01()], a => MU.lerp(...a));
op('mu.damp', false, () => [num(), num(), r.range(0, 20), r.range(0, 0.1)], a => MU.damp(...a));
op('mu.pingpong', true, () => [num(), r.range(0.1, 10)], a => MU.pingpong(...a));
op('mu.smoothstep', true, () => [r.range(-1, 2), 0, 1], a => MU.smoothstep(...a), [[5, 2, 9], [1, 2, 9], [10, 2, 9]]);
op('mu.smootherstep', true, () => [r.range(-1, 2), 0, 1], a => MU.smootherstep(...a), [[5, 2, 9]]);
op('mu.degToRad', true, () => [r.range(-720, 720)], a => MU.degToRad(a[0]), [[180], [90]]);
op('mu.radToDeg', true, ang, a => MU.radToDeg(a[0]), [[Math.PI]]);

report(writeGolden('core/three.json', { module: 'core/three', seed: SEED, three: T.REVISION, orders: ORDERS, node: process.version, cases }));
