#!/usr/bin/env node
// Golden traces for game/js/world/structures.js, RenderKit surface on (the game's default): so far the site dressing
// world/life.js builds (buildPadDressing: the helipad's lights, windsock and ops shack; buildShaftCollar: the machine
// fortress and our shaft head over a cave shaft, with its far level of detail; buildRWPylon) and the HQ of
// buildFactionStructure (the HQ bunker, the fuel farm, the depot, the radar site with its chain-link reflector: each with its far level of detail, the RUNAWAY style,
// ruins, shards) on all three sides, in that order from a fresh module (siteSeed 1 to 12), each then put through a script of setSide / onHp /
// setState / tick (no effects attached: the smoke, scorch and sparks are the effects system's). Rust:
// native/crates/ngc-models-world/src/structures.rs; test tests/structures.rs.
//
//   node tools/golden/models/world-structures.mjs
//
// Each build walked with traverse after updateMatrixWorld(true): one row per object (type, parent index, visible, the
// 16 matrixWorld elements; a mesh's geometry digest and material; a LOD's level distances).
import { game, useThree, writeGolden, report, sha256, leBytes } from '../lib.mjs';
import { geoDigest } from './_support/digest.mjs';
useThree();
const ST = await game('world/structures.js');

const SIDES = ['front', 'back', 'double'];
function walk(root) {
  root.updateMatrixWorld(true);
  const list = []; root.traverse(o => list.push(o));
  return list.map(o => {
    const row = { type: o.type, parent: o.parent && o !== root ? list.indexOf(o.parent) : -1, visible: o.visible, world: Array.from(o.matrixWorld.elements) };
    if (o.isMesh) {
      const m = o.material;
      row.geo = geoDigest(o.geometry);
      row.material = { type: m.type, name: m.name, color: [m.color.r, m.color.g, m.color.b], side: SIDES[m.side], vertexColors: m.vertexColors, key: m.customProgramCacheKey(), roughness: m.roughness ?? null, metalness: m.metalness ?? null, transparent: m.transparent, depthWrite: m.depthWrite, alphaTest: m.alphaTest };
      if (m.map) row.material.map = { w: m.map.image.width, h: m.map.image.height, sha: sha256(leBytes(m.map.image.data)), wrap: [m.map.wrapS, m.map.wrapT], mips: m.map.generateMipmaps, srgb: m.map.colorSpace === 'srgb' };
    }
    if (o.isLOD) row.levels = o.levels.map(l => [list.indexOf(l.object), l.distance]);
    return row;
  });
}
const cases = [];
for (const r0 of [8.5, 12]) cases.push({ name: `padDressing/${r0}`, input: { r0 }, output: { objects: walk(ST.buildPadDressing(r0)) } });
for (const h of [9, 6.5]) cases.push({ name: `shaftCollar/${h}`, input: { holeR: h }, output: { objects: walk(ST.buildShaftCollar(h)) } });
{ const p = ST.buildRWPylon(); cases.push({ name: 'rwPylon', input: {}, output: { objects: walk(p), tops: p.userData.tops } }); }

// the HQ on each side, then its script: after every step the tree's visibility and world matrices, the team paint
// and the glow colour, the state
const pose = (g, m) => { g.updateMatrixWorld(true); const list = []; g.traverse(o => list.push(o)); return { vis: list.map(o => o.visible), world: list.map(o => Array.from(o.matrixWorld.elements)), team: [g.userData.team.color.r, g.userData.team.color.g, g.userData.team.color.b], glow: (() => { let c = null; g.traverse(o => { if (!c && o.isMesh && o.material.type === 'MeshBasicMaterial' && o.material !== m) c = o.material; }); return c ? [c.color.r, c.color.g, c.color.b, c.color.getHex()] : null; })(), st: { side: g.userData.state.side, style: g.userData.state.style, cond: g.userData.state.cond, grow: g.userData.state.grow, hadRW: g.userData.state.hadRW, hp: g.userData.state.hp } }; };
const STEPS = [['tick', 0.016, 0.5], ['onHp', 0.4], ['tick', 0.016, 1.0], ['setState', 'destroyed'], ['tick', 0.016, 1.5], ['setSide', 2], ['tick', 0.5, 2.0], ['tick', 5, 7], ['onHp', 0.3], ['tick', 0.016, 7.3], ['setState', 'intact'], ['tick', 1, 8.2], ['setSide', 1], ['tick', 0.016, 9.0], ['setSide', 0], ['tick', 0.25, 9.5]];
let seedN = 0;
for (const kind of ['hq', 'fuel', 'factory', 'radar']) for (const side of [0, 1, 2]) {
  const g = ST.buildFactionStructure(kind, side); seedN++;
  const ud = g.userData;
  cases.push({ name: `faction/${kind}/${side}`, input: { kind, side, siteSeed: seedN }, output: { objects: walk(g), h: ud.h, r: ud.r, stackTops: ud.stackTops } });
  g.position.set(120 + side * 40, 4, -35);
  const steps = [];
  for (const [fn, a, b] of STEPS) { if (fn === 'tick') ud.tick(a, b); else ud[fn](a); steps.push(pose(g)); }
  cases.push({ name: `faction/${kind}/${side}/script`, input: { steps: STEPS, position: [120 + side * 40, 4, -35] }, output: { steps } });
}

// the AA emplacements life.js builds round each pad (its slot rule copied: four slots 45 degrees off the axes, 22 m
// out, 15 m on cave islands, the gap facing the pad), on islandH (the game passes main.js's terrainH), for the first
// HOME ISLAND, the first cave island and the sixth (the pad as main.js places it: on a cave island 30 m off the
// shaft); each walked, then shown for side 1, side 2 and the islanders
const W = await game('world.js');
for (const I of [W.ISLANDS[0], W.ISLANDS.find(I => I.cave), W.ISLANDS[5]]) {
  const p = I.cave ? { x: I.x, z: I.z + 30 } : { x: I.x, z: I.z }, rr = I.cave ? 15 : 22, slots = [];
  for (let k = 0; k < 4; k++) { const a = k * Math.PI / 2 + Math.PI / 4, x = p.x + Math.cos(a) * rr, z = p.z + Math.sin(a) * rr; slots.push([x, z, Math.atan2(p.z - z, p.x - x)]); }
  const g = ST.buildAASite((x, z) => W.islandH(x, z), slots);
  const vis = []; for (const side of [1, 2, 0]) { g.userData.setSide(side); const l = []; g.traverse(o => l.push(o.visible)); vis.push(l); }
  cases.push({ name: `aaSite/${I.id}`, input: { island: I.id, slots }, output: { objects: (g.userData.setSide(-1), walk(g)), vis } });
}

// the perimeter fence a structure adds on its first tick once it knows its island (attach + setStructGround): an HQ
// and a radar site of ours (siteSeed 13, 14) on HOME ISLAND beside the pad, a fuel farm as the neighbour, an AA slot
// in the way; islandH as the ground
{
  const I0 = W.ISLANDS[0], hf = (x, z) => W.islandH(x, z);
  ST.setStructGround(hf);
  for (const [kind, dx, dz, yaw] of [['hq', 26, 4, 0.7], ['radar', -18, 24, -1.1]]) {
    const g = ST.buildFactionStructure(kind, 1), x = I0.x + dx, z = I0.z + dz, y = hf(x, z);
    g.position.set(x, y, z); g.rotation.y = yaw;
    const I = { pad: { x: I0.x, z: I0.z, r: 8.5 }, cave: false, structs: [{ kind, x, z, r: 9, mesh: g }, { kind: 'fuel', x: I0.x + 26, z: I0.z - 22, r: 9 }, { kind: 'aa', x: I0.x + 15, z: I0.z + 15, r: 3 }] };
    g.userData.attach({ fx: null, s: { I, x, y, z } });
    g.userData.tick(0.016, 1.0);
    cases.push({ name: `fence/${kind}`, input: { kind, side: 1, at: [x, y, z, yaw], pad: [I0.x, I0.z, 8.5], others: [[I0.x + 26, I0.z - 22, 9]] }, output: { objects: walk(g) } });
  }
}

report(writeGolden('models/world-structures.json', { module: 'world/structures.js', cases }));
