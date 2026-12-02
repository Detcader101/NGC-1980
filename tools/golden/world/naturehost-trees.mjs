#!/usr/bin/env node
// Golden for main.js's zone trees (TREES, ~lines 926-958): the zone's trees as the game places them (x, y, z, k and the
// collider radius r = 0.9 k, in order), the species the RENDERKIT nature block gives each (treeKind with
// natureHash(round(x * 10), round(z * 10)) and the island's geology) and the forest source it hands forest.add('zone').
// Rust: native/crates/ngc-world/src/naturehost.rs (zone_trees, zone_tree_kinds, zone_tree_source); test
// native/crates/ngc-war/tests/naturehost.rs (the ground is main.js's terrainH: ngc_war::zone::SimZone).
//
//   node tools/golden/world/naturehost-trees.mjs
//
// main.js is not loaded (a browser entry point): its own lines are lifted and evaluated (tools/golden/world/gen/mainhost.mjs).
// Every terrainH call the trees make is also checked against sim/zone.js's exact ground (the ground the Rust test uses).
import { game, useThree, writeGolden, report, sha256, leBytes } from '../lib.mjs';
import { range, lift, GROUND_RANGES, GROUND_NAMES } from './gen/mainhost.mjs';

useThree();
const THREE = await import('three');
const W = await game('world.js');
const N = await game('world/net.js');
const LH = await game('units/armor/landinghard.js');
const { hypot2 } = await game('hypot.js');
const F = await game('world/forest.js');
const T = await game('world/terrain.js');
const ZM = await game('sim/zone.js');

// ---- main.js's ground (BASES, PADS, HARDS, terrainH), as main.js builds it at load
const G = lift(GROUND_RANGES(), { ISLANDS: W.ISLANDS, islandH: W.islandH, hypot2, planHards: LH.planHards, hardsH: LH.hardsH, clearedAt: N.clearedAt }, GROUND_NAMES);
const Z = ZM.createZone({ pure: true });   // sim/zone.js on copies of the islands: the cross-check
let checked = 0;
const terrainH = (x, z) => { const h = G.terrainH(x, z), e = Z.exact(x, z); if (!Object.is(h, e)) throw new Error(`main.js terrainH ${h} != sim/zone.js ${e} at ${x}, ${z}`); checked++; return h; };

// ---- the trees, then the nature block's species and source
const stub = { adds: [], add(id, d, kinds, o) { this.adds.push({ id, d, kinds, o }); } };
const H = lift([
  range('const siteIdx = (x, z)'),
  range('const TREES = [], ZONE_TREES', l => l === '}'),
  range('const geoAt = (x, z)'),
  range('{ const d = new Float32Array(TREES.length * 4)', "forest.add('zone'"),
], {
  RKN: true, THREE, BOUND: W.BOUND, ISLANDS: W.ISLANDS, fbm: W.fbm, noise: W.noise, hypot2, terrainH, clearedAt: N.clearedAt, onHard: LH.onHard,
  HARDS: G.HARDS, PADS: G.PADS, BASES: G.BASES, stripW: G.stripW, geologyOf: T.geologyOf, treeKind: F.treeKind, natureHash: F.natureHash, forest: stub,
}, ['TREES', 'ZONE_TREES']);

const trees = H.TREES, add = stub.adds[0];
if (stub.adds.length !== 1 || add.id !== 'zone' || !add.o.far) throw new Error('forest.add(zone) not as expected');
const cases = [];
cases.push({ name: 'ground', input: {}, output: {
  bases: G.BASES.map(b => [b.x, b.z, b.h, W.ISLANDS.indexOf(b.isl)]),
  pads: G.PADS.map(p => [p.x, p.z, p.h, p.r0, p.r1, p.r, p.isl.cave ? 1 : 0, W.ISLANDS.indexOf(p.isl)]),
  hards: G.HARDS.map(h => [W.ISLANDS.indexOf(h.I), h.x, h.z, h.fx, h.fz, h.u0, h.u1, h.w, h.bx0, h.bx1, h.bz0, h.bz1]),
} });
cases.push({ name: 'trees', input: { ZONE_TREES: H.ZONE_TREES }, output: {
  n: trees.length, terrainH_checked: checked,
  x: trees.map(t => t.x), y: trees.map(t => t.y), z: trees.map(t => t.z), k: trees.map(t => t.k), r: trees.map(t => t.r),
} });
cases.push({ name: 'source', input: {}, output: { kinds: add.kinds, d_sha256: sha256(leBytes(add.d)), kinds_sha256: sha256(leBytes(add.kinds)),
  count: [0, 1, 2, 3].map(k => add.kinds.filter(v => v === k).length) } });

report(writeGolden('world/naturehost-trees.json', { module: 'main.js zone trees', seed: 12345, lifted: [...G.lifted, ...H.lifted], cases }));
