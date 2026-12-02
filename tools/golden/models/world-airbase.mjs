#!/usr/bin/env node
// Golden traces for game/js/world/airbasemesh.js buildAirbase (the air base outside the zone: pavement, markings,
// buildings, fixtures, the chain-link fence, the lamps), with RenderKit surface on (the game's default: the base
// buildings with real openings, the revetments and the gate's sandbags). Rust:
// native/crates/ngc-models-world/src/airbasemesh.rs; test tests/airbase.rs.
//
//   node tools/golden/models/world-airbase.mjs
//
// Recorded per object of the returned root, in order: name, class, the geometry (digest.mjs geoDigest: every attribute
// hashed), its bounding sphere, the material (class, colour, flags, polygon offset, the program cache key that names
// its shader patches: rklod:<near>:<far> for the meshes renderkit/lod.js detail() limits to a range), and for the lamps
// the instance matrices and colours (Float32 bytes hashed) and the light count.
import { game, useThree, writeGolden, report, sha256, leBytes } from '../lib.mjs';
import { geoDigest } from './_support/digest.mjs';
useThree();
const W = await game('world.js');
const { buildAirbase } = await game('world/airbasemesh.js');

const A = buildAirbase(W.AIRBASE);
const SIDES = ['front', 'back', 'double'];
const cases = [];
A.root.children.forEach((o, k) => {
  const m = o.material, g = o.geometry, s = g.boundingSphere;
  const out = {
    name: o.name, type: o.type, visible: o.visible, matrixAutoUpdate: o.matrixAutoUpdate, shadow: o.userData.rkShadow ?? null,
    geo: geoDigest(g), sphere: s ? [s.center.x, s.center.y, s.center.z, s.radius] : null,
    material: { type: m.type, color: [m.color.r, m.color.g, m.color.b], vertexColors: m.vertexColors, side: SIDES[m.side], transparent: m.transparent, opacity: m.opacity,
      depthWrite: m.depthWrite, toneMapped: m.toneMapped, polygonOffset: m.polygonOffset ? [m.polygonOffsetFactor, m.polygonOffsetUnits] : null, key: m.customProgramCacheKey() },
  };
  if (o.isInstancedMesh) {
    out.count = o.count;
    out.instanceMatrix = { sha: sha256(leBytes(o.instanceMatrix.array)), head: Array.from(o.instanceMatrix.array.subarray(0, 32)) };
    out.instanceColor = { sha: sha256(leBytes(o.instanceColor.array)), head: Array.from(o.instanceColor.array.subarray(0, 24)) };
  }
  cases.push({ name: `object/${k}/${o.name}`, input: { index: k }, output: out });
});
cases.push({ name: 'summary', input: {}, output: { objects: A.root.children.length, lightCount: A.lightCount, root: A.root.name } });

report(writeGolden('models/world-airbase.json', { module: 'world/airbasemesh.js', airbase: W.AIRBASE.name, cases }));
