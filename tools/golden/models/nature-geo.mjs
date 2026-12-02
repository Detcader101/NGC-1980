#!/usr/bin/env node
// Golden traces for game/js/renderkit/nature.js, part 1: what is built once (the geometry and the descriptions).
// - data: NATURE_TIERS, CL, LEAF_TILES, CONE_MARGIN, CONE_TURN, the shared uniforms after createNatureShared(tier).apply()
//   for each tier (uNatLod, uClutR, the default sun and its colour);
// - the forest's 16 instanced sets (createForest: detail / mid / lite / far x fir / pine / broad / scrub): the base
//   geometry's attributes (position, normal, color, aSway, aLeaf, aLUv, aCard: tools/golden/models/_support/digest.mjs
//   geoDigest, hashes of every buffer), triangles per instance, the initial capacity, the mesh flags and the shadow
//   role, the material and its depth material (class, side, vertex colours, alpha to coverage, gain, program cache
//   key) with and without the fog of war;
// - the clutter's 4 sets (createClutter: tuft / bush / rock / stone) likewise.
// Rust: native/crates/ngc-models-world/src/nature.rs; test tests/nature.rs.
//
//   node tools/golden/models/nature-geo.mjs
//
// The geometry is reached through the sets the JS keeps (createForest().sets, createClutter().sets): the base
// attributes are the BufferGeometry treeGeo / tuftGeo / rockGeo built (the instanced geometry shares them).
import { game, useThree, writeGolden, report } from '../lib.mjs';
import { geoDigest } from './_support/digest.mjs';
useThree();
const THREE = await import('three');
const N = await game('renderkit/nature.js');
const V = await game('world/visibility.js');
const TM = await game('renderkit/terrainmat.js');

const SIDES = ['front', 'back', 'double'];
const BASE = ['position', 'normal', 'color', 'aSway', 'aLeaf', 'aLUv', 'aCard'];
const fogStub = { uniforms: { uFogT: { value: null }, uFogB: { value: 0 } } }, uTime = { value: 0 };

// the base geometry of an instanced set (the attributes the builder made, in their order)
function baseGeo(g) {
  const b = new THREE.BufferGeometry();
  for (const k of Object.keys(g.attributes)) if (BASE.includes(k)) b.setAttribute(k, g.attributes[k]);
  if (Object.keys(g.attributes).filter(k => !BASE.includes(k)).join() !== 'aP,aR,aC') throw new Error('instance attributes');
  return geoDigest(b);
}
const matOut = m => ({
  type: m.type, side: SIDES[m.side], vertexColors: m.vertexColors, alphaToCoverage: m.alphaToCoverage, transparent: m.transparent,
  key: m.customProgramCacheKey(), gain: m.userData.gain ? m.userData.gain.value : null,
});
const depthOut = m => ({ type: m.type, side: SIDES[m.side], depthPacking: m.depthPacking, key: m.customProgramCacheKey() });
const setOut = s => ({
  geo: baseGeo(s.mesh.geometry), tris: s.tris, cap: s.cap, instanceCount: s.mesh.geometry.instanceCount, visible: s.mesh.visible,
  frustumCulled: s.mesh.frustumCulled, matrixAutoUpdate: s.mesh.matrixAutoUpdate, castShadow: s.mesh.castShadow, receiveShadow: s.mesh.receiveShadow,
  rkShadow: s.mesh.userData.rkShadow, material: matOut(s.mesh.material), depth: depthOut(s.mesh.customDepthMaterial),
});

const cases = [];
// ---- data
{
  const tiers = {};
  for (const t of Object.keys(N.NATURE_TIERS)) {
    const S = N.createNatureShared(t), u = S.uniforms;
    tiers[t] = { tier: { ...N.NATURE_TIERS[t] }, uNatLod: u.uNatLod.value.toArray(), uClutR: u.uClutR.value, uWind: u.uWind.value,
      uNatSun: u.uNatSun.value.toArray(), uNatSunCol: [u.uNatSunCol.value.r, u.uNatSunCol.value.g, u.uNatSunCol.value.b] };
  }
  cases.push({ name: 'data', input: {}, output: {
    tiers, order: Object.keys(N.NATURE_TIERS), CL: { ...N.CL }, LEAF_TILES: N.LEAF_TILES, CONE_MARGIN: N.CONE_MARGIN, CONE_TURN: N.CONE_TURN,
    LOD: { near: V.LOD.near, blend: V.LOD.blend }, TERRAIN_ON: TM.TERRAIN_ON,
  } });
}
// ---- the forest's and the clutter's sets, with the fog of war (the game's zone) and without
for (const fog of [true, false]) {
  const scene = new THREE.Scene(), shared = N.createNatureShared('high');
  const F = N.createForest({ scene, fog: fog ? fogStub : null, uTime, shared });
  const sets = {};
  for (const lvl of ['detail', 'mid', 'lite', 'far']) sets[lvl] = [0, 1, 2, 3].map(k => setOut(F.sets[lvl][k]));
  cases.push({ name: `forest/${fog ? 'fog' : 'plain'}`, input: { fog }, output: { root: F.root.name, children: F.root.children.length, sets } });
  const C = N.createClutter({ scene, fog: fog ? fogStub : null, uTime, shared, sample: () => null });
  const cs = {};
  for (const t of ['tuft', 'bush', 'rock', 'stone']) cs[t] = setOut(C.sets[t]);
  cases.push({ name: `clutter/${fog ? 'fog' : 'plain'}`, input: { fog }, output: { root: C.root.name, children: C.root.children.length, sets: cs,
    sharedRockStone: C.sets.rock.mesh.material === C.sets.stone.mesh.material } });
}

report(writeGolden('models/nature-geo.json', { module: 'renderkit/nature.js', cases }));
