#!/usr/bin/env node
// Golden traces for THREE.BufferGeometry itself (r170, the vendored build): the methods the game's model code calls.
// Rust side: native/crates/ngc-geo/src/geometry.rs, test tests/buffergeometry.rs.
//
// Each case is a test geometry (random attributes of several array types, an index or none) and a script of
// operations. Every step records the operation and the geometry after it (digest: hashes, heads, all bytes in base64).
// The Rust test replays each step from the JS state before it (rebuilt from the previous digest), never as a free
// run, so a last-bit difference in one sine cannot leak into the next step. `exact: false` marks the steps with a
// sine or cosine inside (rotateX / Y / Z); everything else must give three's bytes.
//   node tools/golden/geo/buffergeometry.mjs
import { useThree, sampler, writeGolden, report } from '../lib.mjs';
import { digest, build } from './_support/digest.mjs';

useThree();
const T = await import('three');
if (T.REVISION !== '170') throw new Error(`the port follows three r170; the vendored build is r${T.REVISION}`);

const SEED = 19800171, r = sampler(SEED);
const f32 = x => Math.fround(x);
const randArr = (n, lo, hi) => Array.from({ length: n }, () => f32(r.range(lo, hi)));
const unitArr = n => { const a = []; for (let i = 0; i < n; i++) { const v = new T.Vector3(r.range(-1, 1), r.range(-1, 1), r.range(-1, 1)).normalize(); a.push(f32(v.x), f32(v.y), f32(v.z)); } return a; };
const quat = () => new T.Quaternion(r.range(-1, 1), r.range(-1, 1), r.range(-1, 1), r.range(-1, 1)).normalize().toArray();
const trs = () => new T.Matrix4().compose(new T.Vector3(r.range(-9, 9), r.range(-9, 9), r.range(-9, 9)), new T.Quaternion().fromArray(quat()),
  new T.Vector3(r.range(0.3, 3), r.range(-3, -0.3), r.range(0.3, 3))).toArray();
const ang = () => r.range(-Math.PI, Math.PI);

/** Run a script on a geometry: ops are [name, ...args]; returns the steps. */
function run(g, ops) {
  const steps = [];
  for (const op of ops) {
    const [name, ...a] = op;
    let exact = true;
    switch (name) {
      case 'applyMatrix4': g.applyMatrix4(new T.Matrix4().fromArray(a)); break;
      case 'applyQuaternion': g.applyQuaternion(new T.Quaternion().fromArray(a)); break;
      case 'rotateX': g.rotateX(a[0]); exact = false; break;
      case 'rotateY': g.rotateY(a[0]); exact = false; break;
      case 'rotateZ': g.rotateZ(a[0]); exact = false; break;
      case 'translate': g.translate(a[0], a[1], a[2]); break;
      case 'scale': g.scale(a[0], a[1], a[2]); break;
      case 'lookAt': g.lookAt(new T.Vector3(a[0], a[1], a[2])); break;
      case 'center': g.center(); break;
      case 'computeVertexNormals': g.computeVertexNormals(); break;
      case 'normalizeNormals': g.normalizeNormals(); break;
      case 'computeBoundingBox': g.computeBoundingBox(); break;
      case 'computeBoundingSphere': g.computeBoundingSphere(); break;
      case 'toNonIndexed': g = g.toNonIndexed(); break;
      case 'clone': g = g.clone(); break;
      case 'setIndex': g.setIndex(a[0]); break;
      case 'deleteAttribute': g.deleteAttribute(a[0]); break;
      case 'addGroup': g.addGroup(a[0], a[1], a[2]); break;
      case 'clearGroups': g.clearGroups(); break;
      case 'setFromPoints': g.setFromPoints(a[0].map(p => new T.Vector3(p[0], p[1], p[2]))); break;
      default: throw new Error(`unknown op ${name}`);
    }
    steps.push({ op, exact, out: digest(g) });
  }
  return steps;
}

const cases = [];
function add(name, desc, ops) {
  const g = build(T, desc);
  cases.push({ name, input: { geometry: desc, start: digest(g) }, output: { steps: run(g, ops) } });
}

// a full indexed geometry: every attribute kind the game uses, a few degenerate triangles (a repeated corner)
{
  const nv = 80, tris = [];
  for (let k = 0; k < 150; k++) { const a = r.int(0, nv - 1), b = r.int(0, nv - 1), c = r() < 0.05 ? a : r.int(0, nv - 1); tris.push(a, b, c); }
  const desc = {
    attributes: [
      { name: 'position', type: 'Float32Array', itemSize: 3, normalized: false, values: randArr(nv * 3, -5, 5) },
      { name: 'normal', type: 'Float32Array', itemSize: 3, normalized: false, values: unitArr(nv) },
      { name: 'uv', type: 'Float32Array', itemSize: 2, normalized: false, values: randArr(nv * 2, 0, 1) },
      { name: 'tangent', type: 'Float32Array', itemSize: 4, normalized: false, values: randArr(nv * 4, -1, 1) },
      { name: 'color', type: 'Uint8Array', itemSize: 3, normalized: true, values: Array.from({ length: nv * 3 }, () => r.int(0, 255)) },
    ],
    index: { type: 'Uint16Array', values: tris },
    groups: [[0, 300, 0], [300, 150, 1]],
  };
  add('indexed-full', desc, [
    ['computeBoundingBox'], ['computeBoundingSphere'],
    ['applyMatrix4', ...trs()], ['translate', 1.25, -3.5, 0.1], ['scale', 2, -0.5, 1.5], ['applyQuaternion', ...quat()],
    ['rotateX', ang()], ['rotateY', ang()], ['rotateZ', ang()], ['lookAt', 3, -2, 5], ['lookAt', 0, 1, 0], ['center'],
    ['computeVertexNormals'], ['normalizeNormals'], ['clone'], ['addGroup', 450, 0, 2], ['toNonIndexed'],
    ['computeVertexNormals'], ['computeBoundingSphere'], ['deleteAttribute', 'tangent'], ['applyMatrix4', ...trs()],
  ]);
}

// a non-indexed triangle soup without normals (computeVertexNormals creates them), then the usual model-building moves
{
  const nt = 60;
  const desc = {
    attributes: [
      { name: 'position', type: 'Float32Array', itemSize: 3, normalized: false, values: randArr(nt * 9, -2, 2) },
      { name: 'uv', type: 'Float32Array', itemSize: 2, normalized: false, values: randArr(nt * 6, 0, 1) },
    ],
    index: null, groups: [],
  };
  add('soup', desc, [
    ['computeVertexNormals'], ['center'], ['scale', 0.5, 0.5, 0.5], ['translate', 0, 2, 0], ['rotateY', 0.7], ['computeBoundingSphere'],
    ['computeBoundingBox'], ['applyMatrix4', ...trs()], ['setFromPoints', Array.from({ length: nt * 3 }, () => [r.range(-1, 1), r.range(-1, 1), r.range(-1, 1)])],
    ['computeVertexNormals'], ['normalizeNormals'],
  ]);
}

// normals stored as normalized Int8 and colours as normalized Uint8 (world/ambient.js, world/gfx.js): every write
// rounds to the integer type
{
  const nv = 50, tris = [];
  for (let k = 0; k < 70; k++) tris.push(r.int(0, nv - 1), r.int(0, nv - 1), r.int(0, nv - 1));
  const desc = {
    attributes: [
      { name: 'position', type: 'Float32Array', itemSize: 3, normalized: false, values: randArr(nv * 3, -30, 30) },
      { name: 'normal', type: 'Int8Array', itemSize: 3, normalized: true, values: Array.from({ length: nv * 3 }, () => r.int(-127, 127)) },
      { name: 'color', type: 'Uint8Array', itemSize: 3, normalized: true, values: Array.from({ length: nv * 3 }, () => r.int(0, 255)) },
    ],
    index: { type: 'Uint32Array', values: tris }, groups: [],
  };
  add('int8-normals', desc, [
    ['computeVertexNormals'], ['applyMatrix4', ...trs()], ['rotateZ', 1.1], ['toNonIndexed'], ['computeVertexNormals'], ['center'],
  ]);
}

// setIndex from a plain array: Uint16 below 65535, Uint32 from 65535 up (scanned from the end)
{
  const desc = {
    attributes: [{ name: 'position', type: 'Float32Array', itemSize: 3, normalized: false, values: randArr(12, -1, 1) }],
    index: null, groups: [],
  };
  add('setIndex', desc, [
    ['setIndex', [0, 1, 2, 2, 3, 0]], ['setIndex', [0, 1, 65534]], ['setIndex', [65535, 1, 2]], ['setIndex', [0, 1, 70000]],
    ['setIndex', [0, 1, 2, 3, 2, 1]], ['computeVertexNormals'], ['toNonIndexed'], ['clearGroups'],
  ]);
}

// a geometry made by setFromPoints with no position attribute (Vector3 points)
{
  const desc = { attributes: [], index: null, groups: [] };
  add('fromPoints', desc, [
    ['setFromPoints', Array.from({ length: 30 }, () => [r.range(-4, 4), r.range(-4, 4), r.range(-4, 4)])], ['computeVertexNormals'],
    ['computeBoundingSphere'], ['center'],
  ]);
}

report(writeGolden('geo/buffergeometry.json', { module: 'three r170 BufferGeometry', seed: SEED, cases }));
