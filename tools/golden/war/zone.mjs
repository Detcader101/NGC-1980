#!/usr/bin/env node
// Golden traces for SIM MODE's ground: game/js/sim/zone.js (main.js's terrainH without the renderer: the cave bases'
// aprons, the flat pads, the ground over the caves, the armour landing hards of units/armor/landinghard.js).
// Rust side: native/crates/ngc-war (landinghard.rs, zone.rs).
//
//   node tools/golden/war/zone.mjs
//
// One script on one fresh world (the lived-in world's network is generated lazily, so the order of the ground queries
// is part of the golden; the Rust test replays it in this order):
//   1. createZone(): BASES, PADS, HARDS (what planHards chose, with its score and cost)
//   2. terrainH0 / exact at sample points (the zone, its margin, the hards, far off the map: -14 and Z.bad)
//   3. navReady on the exact ground: the carriers' starting spots
//   4. bake(): the whole 5641 x 5641 table as a SHA-256 of its f32 bytes, its statistics and every 40th row and column
//   5. useGrid(table): terrainH (bilinear inside, exact outside), isWater; navReady again on the baked ground
//   6. hardsH / onHard on synthetic hards
// Writes war/zone.json.
import { game, sampler, writeGolden, report, sha256, leBytes } from '../lib.mjs';

const ZM = await game('sim/zone.js');
const LH = await game('units/armor/landinghard.js');
const SEED = 19800064;
const r = sampler(SEED);
const cases = [];

// ---- 1. the zone
const Z = ZM.createZone();
const G = ZM.GRID;
cases.push({ name: 'grid', input: {}, output: { RES: G.RES, EXT: G.EXT, N: G.N } });
cases.push({ name: 'bases', input: {}, output: { bases: Z.BASES.map(b => ({ kind: b.kind, name: b.name, tier: b.tier, x: b.x, z: b.z, h: b.h, isl: Z.ISLANDS.indexOf(b.isl) })) } });
cases.push({ name: 'pads', input: {}, output: { pads: Z.PADS.map(p => ({ x: p.x, z: p.z, h: p.h, r0: p.r0, r1: p.r1, r: p.r, isl: Z.ISLANDS.indexOf(p.isl) })) } });
const hardOut = H => ({ isl: Z.ISLANDS.indexOf(H.I), name: H.name, x: H.x, z: H.z, fx: H.fx, fz: H.fz, g: H.g, u0: H.u0, u1: H.u1, y0: H.y0, w: H.w, score: H.score, cost: H.cost, bx0: H.bx0, bx1: H.bx1, bz0: H.bz0, bz1: H.bz1, yaw: H.yaw });
cases.push({ name: 'hards', input: {}, output: { hards: Z.HARDS.map(hardOut) } });

// ---- 2. the exact ground
{
  const E = G.EXT, pts = [];
  for (let i = 0; i < 3000; i++) pts.push([r.range(-E, E), r.range(-E, E)]);
  for (const H of Z.HARDS) for (let k = 0; k < 40; k++) { const u = r.range(H.u0 - 20, H.u1 + 20), lat = r.range(-H.w - 25, H.w + 25); pts.push(H.at(u, lat)); }   // on and round the hards
  for (const b of Z.BASES) for (let k = 0; k < 20; k++) pts.push([b.x + r.range(-120, 120), b.z + r.range(-60, 60)]);   // the aprons and strips
  for (const p of Z.PADS) for (let k = 0; k < 10; k++) pts.push([p.x + r.range(-55, 55), p.z + r.range(-55, 55)]);
  for (const p of [[0, 0], [E, E], [-E, -E], [29999, 0], [0, -29999.5]]) pts.push(p);
  cases.push({ name: 'terrainH0', input: { xz: pts }, output: { v: pts.map(([x, z]) => Z.terrainH0(x, z)) } });
  cases.push({ name: 'exact', input: { xz: pts }, output: { v: pts.map(([x, z]) => Z.exact(x, z)) } });
  const far = [[30000, 0], [0, -30000], [1e6, 5], [-4e4, -4e4]];
  const before = Z.bad || '';
  cases.push({ name: 'exact.far', input: { xz: far }, output: { v: far.map(([x, z]) => Z.exact(x, z)), bad_before: before, bad: Z.bad } });
}

// ---- 3. the carriers' spots on the exact ground
{
  const N = Z.navReady;
  cases.push({ name: 'nav.exact', input: {}, output: { carrierStart: N.carrierStart, enemyStart: N.enemyStart, wet: N.nav.ok ? Array.from(N.nav.ok) : null } });
}

// ---- 4. the bake
const t = Z.bake();
{
  let min = Infinity, max = -Infinity, sum = 0, wet = 0;
  for (let k = 0; k < t.length; k++) { const h = t[k]; if (h < min) min = h; if (h > max) max = h; sum += h; if (h <= 0) wet++; }
  const STEP = 40, M = Math.floor((G.N - 1) / STEP) + 1, sub = new Float32Array(M * M);
  for (let j = 0; j < M; j++) for (let i = 0; i < M; i++) sub[j * M + i] = t[(j * STEP) * G.N + i * STEP];
  cases.push({ name: 'bake', input: { step: STEP, M }, output: { sha256: sha256(leBytes(t)), min, max, mean: sum / t.length, wet, sub } });
}

// ---- 5. the baked ground in use
Z.useGrid(t);
{
  const E = G.EXT, pts = [];
  for (let i = 0; i < 3000; i++) pts.push([r.range(-E - 40, E + 40), r.range(-E - 40, E + 40)]);   // also past the table's edge: exact there
  for (const p of [[-E, -E], [E - 1, E - 1], [E - 1.0000001, 0], [E, 0], [0.5, 0.5], [-E + 0.25, 7.75]]) pts.push(p);
  cases.push({ name: 'terrainH.grid', input: { xz: pts }, output: { v: pts.map(([x, z]) => Z.terrainH(x, z)), water: pts.map(([x, z]) => Z.isWater(x, z)) } });
  const N = Z.navReady;
  cases.push({ name: 'nav.grid', input: {}, output: { carrierStart: N.carrierStart, enemyStart: N.enemyStart, wet: Array.from(N.nav.ok) } });
}

// ---- 6. hardsH / onHard on synthetic hards (no ground: a plane at height h0 + a slope)
{
  const isl = [], H0 = (x, z) => -6 + Math.hypot(x, z) * 0.05;
  for (let k = 0; k < 3; k++) isl.push({ name: `T${k}`, x: r.range(-400, 400), z: r.range(-400, 400), r: r.range(60, 120) });
  // a ground that is an island: a cone round each site, sea elsewhere
  const H = (x, z) => { let h = -8; for (const I of isl) h = Math.max(h, 30 - Math.hypot(x - I.x, z - I.z) * (30 / I.r) * 1.3 + Math.sin(x * 0.05) * 0.4); return h; };
  const hards = LH.planHards(isl, H, { pads: [{ x: isl[0].x + 20, z: isl[0].z }], holes: [] });
  const pts = [];
  for (const h of hards) for (let k = 0; k < 60; k++) pts.push(h.at(r.range(h.u0 - 30, h.u1 + 30), r.range(-h.w - 30, h.w + 30)));
  for (let k = 0; k < 200; k++) pts.push([r.range(-600, 600), r.range(-600, 600)]);
  const hs = pts.map(([x, z]) => H0(x, z) + r.range(-10, 10));
  cases.push({ name: 'synthetic', input: { islands: isl, xz: pts, h: hs }, output: {
    hards: hards.map(h => ({ ...hardOut(h), isl: isl.indexOf(h.I) })),
    hardsH: pts.map(([x, z], i) => LH.hardsH(hards, x, z, hs[i])),
    onHard0: pts.map(([x, z]) => { const h = LH.onHard(hards, x, z); return h ? hards.indexOf(h) : -1; }),
    onHard5: pts.map(([x, z]) => { const h = LH.onHard(hards, x, z, 5); return h ? hards.indexOf(h) : -1; }),
  } });
}

report(writeGolden('war/zone.json', { module: 'sim/zone', seed: SEED, cases }));
