#!/usr/bin/env node
// Golden traces for the natural ground: game/js/world.js (noise, fbm, ridged, wildH) and game/js/world/terrain.js
// (the zone bake, zoneH, zoneSurfId, planAt). Rust side: native/crates/ngc-world.
//
//   node tools/golden/world/terrain.mjs
//
// Three files:
//   world/noise.json         point samples of the noise family and wildH
//   world/terrain.zone.json  point samples of zoneH / zoneSurfId / planAt, and the whole baked grid as hashes
//   world/terrain.grid.json  every 8th row and column of the baked grid, to locate a difference when the hash moves
import { game, sampler, writeGolden, report, sha256, leBytes, nanAsNull } from '../lib.mjs';

const W = await game('world.js');
const T = await game('world/terrain.js');
const SEED = 19800101;
const r = sampler(SEED);
const E = T.ZONE_E;

// ---- noise family: lattice-scale inputs (what the terrain feeds it), both signs, plus exact integers and halves
const noiseCases = [];
const pts = [];
for (let i = 0; i < 400; i++) pts.push([r.range(-40, 40), r.range(-40, 40)]);
for (let i = 0; i < 100; i++) pts.push([r.range(-3000, 3000), r.range(-3000, 3000)]);
for (const p of [[0, 0], [1, 1], [-1, -1], [0.5, 0.5], [-0.5, 2.5], [255, 255], [256, 256], [-256, 511.25], [1e6 + 0.125, -1e6 - 0.375]]) pts.push(p);
noiseCases.push({ name: 'noise', input: { xz: pts }, output: { v: pts.map(([x, z]) => W.noise(x, z)) } });
for (const oct of [2, 3, 4, 5]) {
  noiseCases.push({ name: `fbm${oct}`, input: { xz: pts, oct }, output: { v: pts.map(([x, z]) => W.fbm(x, z, oct)) } });
  noiseCases.push({ name: `ridged${oct}`, input: { xz: pts, oct }, output: { v: pts.map(([x, z]) => W.ridged(x, z, oct)) } });
}
{ // the land outside the zone: sea band, coasts, plains, mountain belts (out to 60 km)
  const wp = [];
  for (let i = 0; i < 600; i++) { const a = r.range(0, Math.PI * 2), d = r.range(0, 60000); wp.push([Math.cos(a) * d, Math.sin(a) * d]); }
  for (let i = 0; i < 200; i++) wp.push([r.range(-6000, 6000), r.range(-6000, 6000)]);
  noiseCases.push({ name: 'wildH', input: { xz: wp }, output: { v: wp.map(([x, z]) => W.wildH(x, z)) } });
}

// ---- the zone: point queries (bilinear zoneH, nearest zoneSurfId, the plan fields)
const zoneCases = [];
{
  const zp = [];
  for (let i = 0; i < 4000; i++) zp.push([r.range(-E, E), r.range(-E, E)]);
  for (const I of W.ISLANDS) { zp.push([I.x, I.z]); for (let k = 0; k < 6; k++) zp.push([I.x + r.range(-I.r, I.r), I.z + r.range(-I.r, I.r)]); }   // every site and its ground
  for (const p of [[0, 0], [-E, -E], [E, E], [E - 2.5, E - 2.5], [E + 1, 0], [0, -E - 1], [1e5, 1e5], [1.25, -3.75], [2.5, 2.5]]) zp.push(p);        // corners, outside, lattice points
  zoneCases.push({ name: 'zoneH', input: { xz: zp }, output: { v: zp.map(([x, z]) => T.zoneH(x, z)) } });
  zoneCases.push({ name: 'zoneSurfId', input: { xz: zp }, output: { v: zp.map(([x, z]) => T.zoneSurfId(x, z)) } });
  const pp = zp.slice(0, 1000);
  const plan = pp.map(([x, z]) => T.planAt(x, z));
  zoneCases.push({ name: 'planAt', input: { xz: pp }, output: { s: plan.map(p => p.s), R: plan.map(p => p.R), wb: plan.map(p => p.wb), wc: plan.map(p => p.wc), riv: nanAsNull(plan.map(p => p.riv)) } });   // riv is NaN where no river has been met yet in the bake's scan (JS defect carried: riverAt leaves out.d / out.w stale, 0 / 0 at the start)
}
const G = T.zoneGrid();
{ // the whole grid: its hashes (bit-exact check) and its statistics (a tolerant check when the bits differ)
  let min = Infinity, max = -Infinity, sum = 0, land = 0; const surf = new Array(T.SURF_NAMES.length).fill(0);
  for (let k = 0; k < G.h.length; k++) { const h = G.h[k]; if (h < min) min = h; if (h > max) max = h; sum += h; if (h > 0) land++; surf[G.s[k]]++; }
  zoneCases.push({ name: 'grid', input: { N: G.N, C: G.C, E: G.E },
    output: { h_sha256: sha256(leBytes(G.h)), s_sha256: sha256(leBytes(G.s)), min, max, mean: sum / G.h.length, land_cells: land, surf_cells: surf } });
}
// ---- a coarse copy of the grid (every 8th row and column: 273 x 273)
const STEP = 8, M = Math.floor((G.N - 1) / STEP) + 1;
const hs = new Float32Array(M * M), ss = new Uint8Array(M * M);
for (let j = 0; j < M; j++) for (let i = 0; i < M; i++) { const k = (j * STEP) * G.N + i * STEP; hs[j * M + i] = G.h[k]; ss[j * M + i] = G.s[k]; }

report([
  writeGolden('world/noise.json', { module: 'world/noise', seed: SEED, cases: noiseCases }),
  writeGolden('world/terrain.zone.json', { module: 'world/terrain', seed: SEED, surf_names: T.SURF_NAMES, cases: zoneCases }),
  writeGolden('world/terrain.grid.json', { module: 'world/terrain', seed: SEED, cases: [{ name: 'coarse', input: { N: G.N, step: STEP, M }, output: { h: hs, s: ss } }] }),
]);
