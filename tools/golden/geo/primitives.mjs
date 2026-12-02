#!/usr/bin/env node
// Golden traces for three.js r170's primitive geometries (the vendored build): one case per primitive and parameter
// set: the defaults, parameter sets the game's model code really uses (from the call sites), and the corners
// (open-ended, partial theta / phi, one segment, a zero radius at one end, fractional and too-small segment counts).
// A few cases then run the BufferGeometry methods model code applies to primitives (ops). Output: digest() of the
// geometry (index and attribute hashes, heads, all bytes). `exact: true` = no transcendental inside: hashes must be
// equal. Rust side: native/crates/ngc-geo/src/primitives.rs, test tests/primitives.rs.
//   node tools/golden/geo/primitives.mjs
import { useThree, writeGolden, report } from '../lib.mjs';
import { digest } from './_support/digest.mjs';

useThree();
const T = await import('three');
if (T.REVISION !== '170') throw new Error(`the port follows three r170; the vendored build is r${T.REVISION}`);

const PI = Math.PI;
const CLASSES = {
  box: T.BoxGeometry, cylinder: T.CylinderGeometry, cone: T.ConeGeometry, sphere: T.SphereGeometry, plane: T.PlaneGeometry,
  torus: T.TorusGeometry, circle: T.CircleGeometry, ring: T.RingGeometry,
  tetrahedron: T.TetrahedronGeometry, octahedron: T.OctahedronGeometry, icosahedron: T.IcosahedronGeometry,
  dodecahedron: T.DodecahedronGeometry,
  // a lathe profile travels as [[x, y], ...]
  lathe: function (pts, ...rest) { return new T.LatheGeometry(pts === undefined ? undefined : pts.map(p => new T.Vector2(p[0], p[1])), ...rest); },
  // edges of another primitive: [kind, params, thresholdAngle?, nonIndexed?]
  edges: function (kind, params, angle, nonIndexed) { let g = new CLASSES[kind](...params); if (nonIndexed) g = g.toNonIndexed(); return new T.EdgesGeometry(g, angle); },
};
const EXACT = new Set(['box', 'plane']);
const TRIG_OPS = new Set(['rotateX', 'rotateY', 'rotateZ']);

const cases = [];
function add(kind, params, ops = []) {
  const C = CLASSES[kind];
  let g = new C(...params);   // (lathe and edges are plain functions returning the geometry: new gives it back)
  for (const [name, ...a] of ops) {
    if (name === 'toNonIndexed') g = g.toNonIndexed();
    else if (name === 'applyMatrix4') g.applyMatrix4(new T.Matrix4().fromArray(a));
    else g[name](...a);
  }
  const exact = (EXACT.has(kind) || (kind === 'edges' && EXACT.has(params[0]))) && !ops.some(o => TRIG_OPS.has(o[0]));
  const show = p => typeof p === 'number' ? +p.toPrecision(6) : Array.isArray(p) ? '[' + p.map(show).join(',') + ']' : p;
  const name = `${kind}(${params.map(show).join(',')})${ops.length ? ' ' + ops.map(o => o[0]).join('+') : ''}`;
  cases.push({ name, input: { kind, params, ops, exact }, output: digest(g) });
}

// ---- BoxGeometry (157 call sites)
add('box', []);
add('box', [1, 1, 1]);
add('box', [0.5, 1.2, 0.35]);
add('box', [0.01, 0.06, 0.01]);
add('box', [1.7, 0.32, 0.08]);
add('box', [32.4, 6, 61.5]);
add('box', [2, 3, 4, 2, 3, 4]);
add('box', [0.3, 0.25, 7.3, 3, 1, 2]);
add('box', [1, 1, 1, 2.7, 1.2, 3.9]);       // segments floored
add('box', [-1, 2, 3]);                      // a negative side (normals flip sign through depth > 0 ? 1 : -1)
add('box', [0, 1, 1]);                       // a flat box
add('box', [0.123456789, 9.87654321, 0.5]);

// ---- CylinderGeometry (183) and ConeGeometry
add('cylinder', []);
add('cylinder', [0.02, 0.02, 5.6, 3]);
add('cylinder', [0.0132, 0.0132, 0.44, 10]);
add('cylinder', [0.009, 0.011, 0.024, 8]);
add('cylinder', [0.5, 0.5, 90, 8, 1, true]);
add('cylinder', [0, 1, 1, 12, 1, true]);
add('cylinder', [0.18, 0.18 * 0.9, 1.37, 7]);
add('cylinder', [1, 0, 2, 16]);              // zero radius at the bottom: no bottom cap, no last-row triangles
add('cylinder', [0, 0, 1, 8]);               // both zero
add('cylinder', [0.3, 0.5, 1.2, 12, 4]);     // several height segments
add('cylinder', [1, 1, 1, 8, 1, false, 0.3, PI]);   // partial theta
add('cylinder', [0.4, 0.6, 2, 1]);           // one radial segment
add('cylinder', [0.2, 0.2, 0.6, 7.9, 2.5]);  // floored
add('cylinder', [0.25, 0.25, 3, 24, 1, false, -PI / 2, 1.5 * PI]);
add('cone', []);
add('cone', [1.3, 5, 6]);
add('cone', [2.2, 5.8, 20, 1, true]);
add('cone', [0.05, 0.12, 6]);
add('cone', [1, 1, 9, 1, true]);
add('cone', [0.38, 0.9, 12, 3]);
add('cone', [0.5, 1, 10, 1, false, 0.5, PI]);

// ---- SphereGeometry (123)
add('sphere', []);
add('sphere', [0.05, 6, 4]);
add('sphere', [1, 8, 4]);
add('sphere', [1, 10, 6]);
add('sphere', [0.14, 8, 5, 0, PI * 2, 0, 1.9]);
add('sphere', [0.62, 12, 6]);
add('sphere', [1, 2, 1]);                    // raised to 3 x 2
add('sphere', [1, 16, 8, 0.5, PI]);          // partial phi
add('sphere', [1, 12, 8, 0, PI * 2, 0.5, 1.0]);   // a band
add('sphere', [1, 8, 6, 0, PI * 2, 1, 3]);   // thetaStart + thetaLength beyond pi
add('sphere', [2.5, 7.6, 5.2]);              // floored
add('sphere', [1, 24, 16, 0, PI * 2, 0, PI / 2]); // a dome

// ---- PlaneGeometry (90)
add('plane', []);
add('plane', [2, 2]);
add('plane', [0.22, 0.5]);
add('plane', [10, 10, 4, 4]);
add('plane', [3, 1, 7, 2]);
add('plane', [1, 1, 1.5, 2.2]);
add('plane', [0.37, 1.91, 3, 5]);

// ---- TorusGeometry (65)
add('torus', []);
add('torus', [0.05, 0.022, 6, 12]);
add('torus', [8.7, 0.18, 6, 48]);
add('torus', [1, 0.4, 4, 6]);
add('torus', [1, 0.2, 8, 16, PI]);
add('torus', [0.475, 0.05, 4, 6]);

// ---- CircleGeometry (63)
add('circle', []);
add('circle', [0.24, 12]);
add('circle', [1, 20, 0, PI]);
add('circle', [0.012, 10]);
add('circle', [1, 2]);                       // raised to 3
add('circle', [1, 7.5]);                     // not floored: the loop runs to 7
add('circle', [0.5, 36, 0.25, 1.5]);

// ---- RingGeometry
add('ring', []);
add('ring', [0.85, 1, 28]);
add('ring', [0.05, 0.057, 32]);
add('ring', [0.15, 2.0, 24]);
add('ring', [0.5, 1, 16, 3]);
add('ring', [0.5, 1, 12, 2, 0.3, PI]);
add('ring', [0.5, 1, 7.5, 1.5]);             // not floored

// ---- PolyhedronGeometry: Octahedron (14 call sites), Icosahedron, and the other two for completeness; detail 0 to 3
for (const k of ['octahedron', 'icosahedron', 'tetrahedron', 'dodecahedron']) {
  add(k, []);
  for (const [r, d] of [[0.38, 0], [1, 1], [0.62, 2], [2.5, 3]]) add(k, [r, d]);
}

// ---- LatheGeometry (game profiles: hueygeo lathe(), storesgeo, sr71geo, weaponmodels, waspmodel)
add('lathe', []);
add('lathe', [[[0.03, 0], [0.03 * 0.72, 0.03 * 0.42], [0.0001, 0.03 * 0.55]], 12]);
add('lathe', [[[0.1, -0.5], [0.22, -0.3], [0.25, 0], [0.2, 0.4], [0.0001, 0.62]], 16]);
add('lathe', [[[0.159, -0.016], [0.159, 0.002], [0.161, 0.005], [0.165, 0.004], [0.166, -0.01]], 48]);
add('lathe', [[[0, 0], [1, 1], [1, 2], [0, 3]], 8, 0.5, Math.PI]);
add('lathe', [[[0.5, 0], [0.5, 1]], 3.7, 0, 9]);      // floored segments, phiLength clamped to 2 pi
add('lathe', [[[0.2, 1], [0.3, 0.5], [0.3, -0.5], [0.2, -1]], 24], [['rotateX', Math.PI / 2]]);

// ---- EdgesGeometry (cockpit hover boxes: edges of a unit box), and of other shapes at several thresholds
add('edges', ['box', [1, 1, 1]]);
add('edges', ['box', [1, 2, 3, 2, 2, 2]]);
add('edges', ['cylinder', [0.5, 0.5, 2, 12], 30]);
add('edges', ['cylinder', [0, 1, 1, 8, 2]]);
add('edges', ['sphere', [1, 8, 6], 1]);
add('edges', ['sphere', [1, 8, 6], 20]);
add('edges', ['plane', [2, 2, 2, 2]]);
add('edges', ['torus', [1, 0.3, 6, 12], 15]);
add('edges', ['box', [1, 1, 1], 1, true]);
add('edges', ['icosahedron', [1, 1], 5]);
add('edges', ['ring', [0.5, 1, 16, 2], 1]);

// ---- primitives through the BufferGeometry methods model code applies to them
add('box', [0.3, 0.2, 1.4], [['translate', 0, 0.1, -0.7]]);
add('box', [1, 2, 3], [['toNonIndexed'], ['computeVertexNormals']]);
add('box', [2, 1, 1], [['scale', 1, -1, 1], ['computeBoundingSphere'], ['computeBoundingBox']]);
add('plane', [4, 4, 2, 2], [['rotateX', -PI / 2]]);
add('cylinder', [0.05, 0.05, 1.2, 8], [['rotateX', PI / 2], ['translate', 0, 0.3, 0.6]]);
add('cylinder', [0.3, 0.3, 0.2, 12], [['rotateZ', PI / 2], ['computeVertexNormals']]);
add('sphere', [1, 12, 8], [['scale', 1, 0.6, 2.2], ['computeVertexNormals']]);
add('sphere', [0.5, 10, 6], [['center'], ['computeBoundingSphere']]);
add('torus', [1, 0.1, 6, 24], [['rotateX', PI / 2], ['toNonIndexed']]);
add('cone', [0.2, 0.7, 8], [['rotateX', -PI / 2], ['applyMatrix4', 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0.5, -1, 2, 1]]);

report(writeGolden('geo/primitives.json', { module: 'three r170 primitive geometries', seed: 0, cases }));
