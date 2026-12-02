#!/usr/bin/env node
// Golden traces for game/js/renderkit/outcrops.js: rock outcrops and boulders.
// - geometry: the 4 rock shapes x 2 levels (createOutcrops' meshes in their order: shape 0 near, shape 0 far, shape 1
//   near...): the welded index and the position / normal buffers (tools/golden/models/_support/digest.mjs geoDigest),
//   triangles per instance, the mesh flags and shadow role, the material (class, colour, program cache key) and the
//   depth material, with and without the fog of war; OUTCROP_TIERS.
// - placement: a SCRIPT on one ring (the eye moved across 16 m cells, climbed, the tier changed, the cells reset),
//   createOutcrops' update(camPos, groundY). The host's sample(x, z) is main.js's rule for the wild lands (OUTCROPS:
//   world.js islandH, the slope and its normal over 2 m, the rockiness by height and slope, terrainmat.js rkN2js for
//   the layer and the tint; the zone's and the clearings' tests left out) and is TAPED: every call with its answer, so
//   the Rust test answers from the tape. After each update: the cells cached, the rocks, the near ones, the triangles
//   and, per set, the instance count, the visibility, aP and aR in full (base64 Float32: a rock's position, size, yaw,
//   tilt and seed come from Math.sin of large arguments, which the native libm matches to the last bit only most of the
//   time) and the hash of aC (tint and layer: the host's).
// performance.now is stopped (always 0): every cell in reach is generated in the update that reaches it.
// Rust: native/crates/ngc-models-world/src/outcrops.rs; test tests/outcrops.rs.
//
//   node tools/golden/models/nature-outcrops.mjs
import { game, useThree, writeGolden, report, sha256, leBytes } from '../lib.mjs';
import { geoDigest } from './_support/digest.mjs';
useThree();
globalThis.performance = { now: () => 0 };
const THREE = await import('three');
const O = await game('renderkit/outcrops.js');
const W = await game('world.js');
const TM = await game('renderkit/terrainmat.js');

const SIDES = ['front', 'back', 'double'];
const hashF = a => sha256(leBytes(a));
const b64 = a => Buffer.from(leBytes(a)).toString('base64');
const ter = { uniforms: { uTA: { value: null }, uTN: { value: null }, uTerK: { value: [] } } };
const fogStub = { uniforms: { uFogT: { value: null }, uFogB: { value: 0 } } }, uTime = { value: 0 };

const cases = [];
cases.push({ name: 'tiers', input: {}, output: { tiers: O.OUTCROP_TIERS, order: Object.keys(O.OUTCROP_TIERS) } });
for (const fog of [true, false]) {
  const oc = O.createOutcrops({ scene: new THREE.Scene(), ter, fog: fog ? fogStub : null, uTime, sample: () => null });
  const meshes = oc.root.children.map(m => {
    const g = m.geometry, b = new THREE.BufferGeometry();
    b.setIndex(g.index);
    for (const k of Object.keys(g.attributes)) if (k === 'position' || k === 'normal') b.setAttribute(k, g.attributes[k]);
    if (Object.keys(g.attributes).join() !== 'position,normal,aP,aR,aC') throw new Error('attributes ' + Object.keys(g.attributes));
    const mt = m.material, d = m.customDepthMaterial;
    return { geo: geoDigest(b), tris: g.index.count / 3, instanceCount: g.instanceCount, visible: m.visible, frustumCulled: m.frustumCulled, matrixAutoUpdate: m.matrixAutoUpdate,
      castShadow: m.castShadow, receiveShadow: m.receiveShadow, rkShadow: m.userData.rkShadow,
      material: { type: mt.type, color: [mt.color.r, mt.color.g, mt.color.b], side: SIDES[mt.side], vertexColors: mt.vertexColors, key: mt.customProgramCacheKey() },
      depth: { type: d.type, side: SIDES[d.side], depthPacking: d.depthPacking, key: d.customProgramCacheKey() } };
  });
  cases.push({ name: `meshes/${fog ? 'fog' : 'plain'}`, input: { fog }, output: { root: oc.root.name, meshes, sameNearMat: oc.root.children[0].material === oc.root.children[2].material } });
}

// ---------------------------------------------------------------------------------------------- placement
const tape = [];
function hostSample(x, z) {   // (main.js OUTCROPS.sample outside the zone)
  const y = W.islandH(x, z); if (y < 0.4) return null;
  const e = 2, hx = W.islandH(x + e, z) - W.islandH(x - e, z), hz = W.islandH(x, z + e) - W.islandH(x, z - e), l = Math.hypot(hx, 2 * e, hz) || 1;
  const nx = -hx / l, nz = -hz / l, sl = 1 - 2 * e / l;
  if (y < 3) return null;
  const m2 = TM.rkN2js(x * 0.047 + 3.1, z * 0.047 + 3.1);
  const rock = Math.max(TM.sstep(170, 300, y), TM.sstep(0.2, 0.4, sl)) * (1 - TM.sstep(470, 540, y) * 0.6);
  const wt = [0, 1, 2].map(c => [0.84, 0.78, 0.7][c] + ([1.1, 1.08, 1.07][c] - [0.84, 0.78, 0.7][c]) * m2);
  return { y, sl, nx, nz, rock, layer: TM.rkN2js(x * 0.0011 + 2, z * 0.0011 + 2) > 0.5 ? 6 : 7, tint: wt };
}
const sample = (x, z) => { const q = hostSample(x, z); tape.push(q ? [x, z, q.y, q.sl, q.nx, q.nz, q.rock, q.layer, ...q.tint] : [x, z]); return q; };
const steps = [];
{
  const oc = O.createOutcrops({ scene: new THREE.Scene(), ter, fog: fogStub, uTime, sample, tierName: 'med' });
  const sets = () => oc.root.children.map(m => {
    const g = m.geometry, n = g.instanceCount;
    return { n, visible: m.visible, P: b64(g.attributes.aP.array.subarray(0, n * 4)), R: b64(g.attributes.aR.array.subarray(0, n * 4)), C: hashF(g.attributes.aC.array.subarray(0, n * 4)) };
  });
  const upd = (p, gy) => {
    const t0 = tape.length;
    oc.update(new THREE.Vector3(...p), gy);
    const s = oc.stats;
    steps.push({ op: 'update', p, groundY: gy, out: { tape: [t0, tape.length], cells: s.cells, rocks: s.rocks, near: s.near, tris: s.tris, sets: sets() } });
  };
  upd([150, 40, -120], 20);      // first fill
  upd([155, 41, -118], 20);      // the same cell: nothing
  upd([170, 40, -118], 20);      // the next cell east
  upd([170, 40, -60], 20);       // a few cells south
  upd([170, 47, -60], 20);       // the same 8 m height step
  upd([170, 75, -60], 20);       // climbed past it
  upd([170, 600, -60], 20);      // nothing in reach: the cells forgotten
  oc.setTier('low'); steps.push({ op: 'tier', name: 'low' });
  upd([-200, 30, 300], 25);
  oc.setTier('high'); steps.push({ op: 'tier', name: 'high' });
  upd([-200, 30, 300], 25);
  oc.reset(); steps.push({ op: 'reset' });
  upd([-180, 30, 330], 25);
  upd([-120, 30, 400], 25);
}
cases.push({ name: 'place', input: { tier: 'med' }, steps, output: { tape } });

report(writeGolden('models/nature-outcrops.json', { module: 'renderkit/outcrops.js', cases }));
