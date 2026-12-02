#!/usr/bin/env node
// Golden traces for game/js/world/gfx.js: the lived-in world's materials (worldMaterial / groundMaterial with the
// option sets life.js uses: the zone's and a streamed chunk's sN sF gN gF sD and ruins, plus side / detail variants)
// as their parameters and program cache key, and geoFrom (a kit build as a BufferGeometry: attributes, types, the
// bounding sphere). Rust: native/crates/ngc-models-world/src/gfx.rs; test tests/gfx.rs.
//
//   node tools/golden/models/world-gfx.mjs
import { game, useThree, writeGolden, report } from '../lib.mjs';
import { geoDigest } from './_support/digest.mjs';
useThree();
const THREE = await import('three');
const G = await game('world/gfx.js');
const K = await game('world/kit.js');

const SIDES = ['front', 'back', 'double'];
const mat = m => ({ type: m.type, vertexColors: m.vertexColors, side: SIDES[m.side], polygonOffset: m.polygonOffset ? [m.polygonOffsetFactor, m.polygonOffsetUnits] : null, key: m.customProgramCacheKey(), transparent: m.transparent, opacity: m.opacity, color: [m.color.r, m.color.g, m.color.b] });
const fog = { uniforms: { uFogT: { value: null }, uFogB: { value: 0 } } }, uTime = { value: 0 };
const cases = [];
for (const zone of [true, false]) {
  const o = { fog: zone ? fog : null, uTime, reveal: { value: 1 } };
  const set = { sN: G.worldMaterial({ ...o, lod: 'near' }), sF: G.worldMaterial({ ...o, lod: 'far' }), gN: G.groundMaterial({ ...o, lod: 'near' }), gF: G.groundMaterial({ ...o, far: true, lod: 'far' }), sD: G.worldMaterial({ ...o, lod: 'detail' }), ruins: G.worldMaterial({ ...o, lod: 'all' }) };
  for (const [k, m] of Object.entries(set)) cases.push({ name: `material/${zone ? 'zone' : 'chunk'}/${k}`, input: { fog: zone, mat: k }, output: mat(m) });
}
cases.push({ name: 'material/plain', input: {}, output: mat(G.worldMaterial()) });
cases.push({ name: 'material/double', input: {}, output: mat(G.worldMaterial({ side: THREE.DoubleSide })) });
cases.push({ name: 'material/nodetail', input: {}, output: mat(G.worldMaterial({ detail: false })) });
cases.push({ name: 'material/class5', input: {}, output: mat(G.worldMaterial({ detail: 5 })) });
cases.push({ name: 'material/ground', input: {}, output: mat(G.groundMaterial()) });

// geoFrom on a small kit build (a weathered box, a roof, a strut: every attribute kind)
const g = new K.Geo();
g.weather(0, 1, 0.3, 0.07).push(3, 0.5, -2, 0.4).box(0, 0, 0, 4, 3, 5, K.col(0xe9e5da), 1).gable(0, 3, 0, 4, 5, 2, K.col(0x4b515b), K.col(0xe9e5da)).pop().unweather();
g.strut([0, 0, 0], [1, 6, 2], 0.2, K.surf(K.col(0x7c8186), 'METAL'));
const geo = G.geoFrom(g.build());
cases.push({ name: 'geoFrom', input: {}, output: { geo: geoDigest(geo), sphere: [geo.boundingSphere.center.x, geo.boundingSphere.center.y, geo.boundingSphere.center.z, geo.boundingSphere.radius] } });

report(writeGolden('models/world-gfx.json', { module: 'world/gfx.js', cases }));
