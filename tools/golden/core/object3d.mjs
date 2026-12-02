#!/usr/bin/env node
// Golden traces for THREE.Object3D as a transform tree (the vendored r170): parents and children, the rotation /
// quaternion pair that keep each other in step, the cached matrices and when they go stale, world queries, lookAt,
// attach, clone. Rust side: native/crates/ngc-core/src/three/object3d.rs, test tests/object3d.rs.
// A case is a script: a list of operations applied in order to a set of objects (ids = creation order). Every
// query operation adds one row to the output. `exact: true` scripts use no operation with a sine or cosine in it
// and must give three's bits; the others are compared at the port's tolerance.
//   node tools/golden/core/object3d.mjs
import { useThree, sampler, writeGolden, report } from '../lib.mjs';

useThree();
const T = await import('three');
if (T.REVISION !== '170') throw new Error(`the port follows three r170; the vendored build is r${T.REVISION}`);

const SEED = 19800171, r = sampler(SEED);
const ORDERS = ['XYZ', 'YXZ', 'ZXY', 'ZYX', 'YZX', 'XZY'];
const XYZ = ['x', 'y', 'z'];
const small = () => r.range(-4, 4);
const v3 = () => [small(), small(), small()];
const unit3 = () => new T.Vector3(small(), small(), small()).normalize().toArray();
const quat = () => new T.Quaternion(small(), small(), small(), small()).normalize().toArray();
const ang = () => r.range(-Math.PI, Math.PI);
const scale3 = () => { if (r() < 0.7) { const s = r.range(0.4, 2.5); return [s, s, s]; } return [r.range(0.4, 2.5), r.range(0.4, 2.5), r.range(0.4, 2.5)]; };
const trs = () => new T.Matrix4().compose(new T.Vector3(...v3()), new T.Quaternion(...quat()), new T.Vector3(...scale3())).toArray();
const rot = () => new T.Matrix4().makeRotationFromQuaternion(new T.Quaternion(...quat())).toArray();

function script(name, exact, nOps) {
  const objs = [], ops = [], out = [];
  const n0 = r.int(5, 9);
  for (let i = 0; i < n0; i++) objs.push(new T.Object3D());
  const O = i => objs[i], idOf = o => objs.indexOf(o);
  const id = () => r.int(0, objs.length - 1);
  const isAnc = (a, o) => { for (let p = o.parent; p; p = p.parent) if (p === a) return true; return false; };
  const pair = () => { for (let k = 0; k < 20; k++) { const p = id(), c = id(); if (p !== c && !isAnc(O(c), O(p))) return [p, c]; } return null; };
  const V = (a, i) => new T.Vector3(a[i], a[i + 1], a[i + 2]), Qn = (a, i) => new T.Quaternion(a[i], a[i + 1], a[i + 2], a[i + 3]);
  // kind: [weight, uses a sine or cosine, make the arguments (null = not possible now), apply (a value = a query row)]
  const K = {
    pos: [6, 0, () => [id(), ...v3()], a => { O(a[0]).position.set(a[1], a[2], a[3]); }],
    scl: [2, 0, () => [id(), ...scale3()], a => { O(a[0]).scale.set(a[1], a[2], a[3]); }],
    quat: [5, 0, () => [id(), ...quat()], a => { O(a[0]).quaternion.set(a[1], a[2], a[3], a[4]); }],
    rot: [5, 1, () => [id(), ang(), ang(), ang(), r.int(0, 5)], a => { O(a[0]).rotation.set(a[1], a[2], a[3], ORDERS[a[4]]); }],
    rotc: [4, 1, () => [id(), r.int(0, 2), ang()], a => { O(a[0]).rotation[XYZ[a[1]]] = a[2]; }],
    order: [1, 1, () => [id(), r.int(0, 5)], a => { O(a[0]).rotation.order = ORDERS[a[1]]; }],
    rx: [2, 1, () => [id(), ang()], a => { O(a[0]).rotateX(a[1]); }],
    ry: [2, 1, () => [id(), ang()], a => { O(a[0]).rotateY(a[1]); }],
    rz: [2, 1, () => [id(), ang()], a => { O(a[0]).rotateZ(a[1]); }],
    raxis: [2, 1, () => [id(), ...unit3(), ang()], a => { O(a[0]).rotateOnAxis(V(a, 1), a[4]); }],
    rwaxis: [1, 1, () => [id(), ...unit3(), ang()], a => { O(a[0]).rotateOnWorldAxis(V(a, 1), a[4]); }],
    tx: [1, 0, () => [id(), small()], a => { O(a[0]).translateX(a[1]); }],
    ty: [1, 0, () => [id(), small()], a => { O(a[0]).translateY(a[1]); }],
    tz: [1, 0, () => [id(), small()], a => { O(a[0]).translateZ(a[1]); }],
    taxis: [1, 0, () => [id(), ...unit3(), small()], a => { O(a[0]).translateOnAxis(V(a, 1), a[4]); }],
    applyq: [1, 0, () => [id(), ...quat()], a => { O(a[0]).applyQuaternion(Qn(a, 1)); }],
    srfe: [1, 1, () => [id(), ang(), ang(), ang(), r.int(0, 5)], a => { O(a[0]).setRotationFromEuler(new T.Euler(a[1], a[2], a[3], ORDERS[a[4]])); }],
    srfaa: [1, 1, () => [id(), ...unit3(), ang()], a => { O(a[0]).setRotationFromAxisAngle(V(a, 1), a[4]); }],
    srfq: [1, 0, () => [id(), ...quat()], a => { O(a[0]).setRotationFromQuaternion(Qn(a, 1)); }],
    srfm: [1, 0, () => [id(), ...rot()], a => { O(a[0]).setRotationFromMatrix(new T.Matrix4().fromArray(a, 1)); }],
    applym: [1, 0, () => [id(), ...trs()], a => { O(a[0]).applyMatrix4(new T.Matrix4().fromArray(a, 1)); }],
    up: [0.5, 0, () => [id(), ...unit3()], a => { O(a[0]).up.set(a[1], a[2], a[3]); }],
    cam: [0.5, 0, () => [id(), r.int(0, 1)], a => { O(a[0]).isCamera = a[1] === 1; }],
    flag: [0.7, 0, () => [id(), r() < 0.5 ? 2 : r.int(0, 1), r.int(0, 1)], a => { O(a[0])[['matrixAutoUpdate', 'matrixWorldAutoUpdate', 'visible'][a[1]]] = a[2] === 1; }],
    add: [3, 0, pair, a => { O(a[0]).add(O(a[1])); }],
    attach: [1.5, 0, pair, a => { O(a[0]).attach(O(a[1])); }],
    remove: [1, 0, () => { const p = id(), ch = O(p).children; return [p, ch.length && r() < 0.7 ? idOf(r.pick(ch)) : id()]; }, a => { O(a[0]).remove(O(a[1])); }],
    rfp: [0.7, 0, () => [id()], a => { O(a[0]).removeFromParent(); }],
    clear: [0.2, 0, () => [id()], a => { O(a[0]).clear(); }],
    um: [2, 0, () => [id()], a => { O(a[0]).updateMatrix(); }],
    umw: [5, 0, () => [id(), r.int(0, 1)], a => { O(a[0]).updateMatrixWorld(a[1] === 1); }],
    uwm: [2, 0, () => [id(), r.int(0, 1), r.int(0, 1)], a => { O(a[0]).updateWorldMatrix(a[1] === 1, a[2] === 1); }],
    lookat: [2, 0, () => [id(), ...v3()], a => { O(a[0]).lookAt(a[1], a[2], a[3]); }],
    clone: [0.6, 0, () => objs.length < 40 ? [id(), r.int(0, 1)] : null, a => { const first = objs.length, c = a[1] === 1 ? O(a[0]).clone() : O(a[0]).clone(false); c.traverse(o => objs.push(o)); return [first, objs.length - first]; }],
    // ---- queries
    gwp: [5, 0, () => [id()], a => O(a[0]).getWorldPosition(new T.Vector3()).toArray()],
    gwq: [3, 0, () => [id()], a => O(a[0]).getWorldQuaternion(new T.Quaternion()).toArray()],
    gws: [2, 0, () => [id()], a => O(a[0]).getWorldScale(new T.Vector3()).toArray()],
    gwd: [2, 0, () => [id()], a => O(a[0]).getWorldDirection(new T.Vector3()).toArray()],
    l2w: [3, 0, () => [id(), ...v3()], a => O(a[0]).localToWorld(V(a, 1)).toArray()],
    w2l: [3, 0, () => [id(), ...v3()], a => O(a[0]).worldToLocal(V(a, 1)).toArray()],
    m: [2, 0, () => [id()], a => O(a[0]).matrix.toArray()],
    mw: [4, 0, () => [id()], a => O(a[0]).matrixWorld.toArray()],
    q: [3, 0, () => [id()], a => O(a[0]).quaternion.toArray()],
    e: [4, 1, () => [id()], a => { const e = O(a[0]).rotation; return [e.x, e.y, e.z, ORDERS.indexOf(e.order)]; }],
    p: [1, 0, () => [id()], a => O(a[0]).position.toArray()],
    s: [1, 0, () => [id()], a => O(a[0]).scale.toArray()],
    kids: [1, 0, () => [id()], a => O(a[0]).children.map(idOf)],
    par: [1, 0, () => [id()], a => [O(a[0]).parent ? idOf(O(a[0]).parent) : -1]],
    trav: [1, 0, () => [id()], a => { const o = []; O(a[0]).traverse(x => o.push(idOf(x))); return o; }],
    travv: [0.6, 0, () => [id()], a => { const o = []; O(a[0]).traverseVisible(x => o.push(idOf(x))); return o; }],
    anc: [0.6, 0, () => [id()], a => { const o = []; O(a[0]).traverseAncestors(x => o.push(idOf(x))); return o; }],
  };
  const names = Object.keys(K).filter(k => !(exact && K[k][1]));
  const total = names.reduce((s, k) => s + K[k][0], 0);
  const doOp = (k, a) => { ops.push([k, ...a]); const res = K[k][3](a); if (res !== undefined) out.push(res); };
  // a starting pose and a tree
  for (let i = 0; i < n0; i++) { doOp('pos', [i, ...v3()]); doOp('quat', [i, ...quat()]); if (r() < 0.5) doOp('scl', [i, ...scale3()]); }
  for (let i = 1; i < n0; i++) if (r() < 0.85) doOp('add', [r.int(0, i - 1), i]);
  doOp('umw', [0, 1]);
  while (ops.length < nOps) {
    let x = r() * total, k = names[names.length - 1];
    for (const n of names) { x -= K[n][0]; if (x < 0) { k = n; break; } }
    const a = K[k][2]();
    if (a) doOp(k, a);
  }
  // end with every object's world position, so nothing mutated late goes unchecked
  for (let i = 0; i < objs.length; i++) doOp('gwp', [i]);
  cases.push({ name, input: { exact, objects: n0, ops }, output: { rows: out } });
}

const cases = [];
for (let i = 0; i < 14; i++) script(`exact/${i}`, true, 170);
for (let i = 0; i < 14; i++) script(`full/${i}`, false, 170);
report(writeGolden('core/object3d.json', { module: 'core/object3d', seed: SEED, three: T.REVISION, orders: ORDERS, node: process.version, cases }));
