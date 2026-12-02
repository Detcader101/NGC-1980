#!/usr/bin/env node
// Golden traces for game/js/world.js's sea navigation (createNav: the deep-water grid, wet, nearestWater, lineClear,
// path), islandAt and fleetStart. Rust side: native/crates/ngc-world/src/nav.rs; test tests/nav.rs.
//
//   node tools/golden/world/nav.mjs
//
// The game builds the grid from main.js's terrainH (islandH plus the landing hards); here it is built from islandH
// (one fresh net generator, the zone only: the grid never leaves BOUND, so no wild cell is generated), and from a
// synthetic height function (a few round islands) that exercises the corners: blocked diagonals, unreachable goals.
import { game, sampler, writeGolden, report, sha256 } from '../lib.mjs';

const W = await game('world.js');
const SEED = 19800112;
const r = sampler(SEED);
const cases = [];

function navCases(tag, nav, pts, pairs, segs) {
  cases.push({ name: `${tag}/grid`, input: { N: nav.N, cell: nav.cell }, output: { ok_sha256: sha256(Buffer.from(nav.ok)), ok: Array.from(nav.ok), wet: nav.ok.reduce((a, b) => a + b, 0) } });
  cases.push({ name: `${tag}/points`, input: { xz: pts }, output: { wet: pts.map(([x, z]) => nav.wet(x, z) ? 1 : 0), nearestWater: pts.map(([x, z]) => nav.nearestWater(x, z)) } });
  cases.push({ name: `${tag}/lineClear`, input: { segs }, output: { v: segs.map(s => nav.lineClear(...s) ? 1 : 0) } });
  cases.push({ name: `${tag}/path`, input: { pairs }, output: { paths: pairs.map(p => nav.path(...p)) } });
}
const B = W.BOUND;
{
  const nav = W.createNav((x, z) => W.islandH(x, z));
  const pts = [], pairs = [], segs = [];
  for (let i = 0; i < 600; i++) pts.push([r.range(-B - 200, B + 200), r.range(-B - 200, B + 200)]);
  const wetPts = []; for (let k = 0; k < nav.ok.length; k++) if (nav.ok[k]) wetPts.push([-B + ((k % nav.N) + 0.5) * nav.cell, -B + (Math.floor(k / nav.N) + 0.5) * nav.cell]);
  pairs.push([...W.fleetStart(1).slice(0, 2), ...W.fleetStart(2).slice(0, 2)]);
  for (let i = 0; i < 14; i++) { const a = r.pick(wetPts), b = r.pick(wetPts); pairs.push([a[0] + r.range(-15, 15), a[1] + r.range(-15, 15), b[0] + r.range(-15, 15), b[1] + r.range(-15, 15)]); }
  for (let i = 0; i < 4; i++) pairs.push([r.range(-B, B), r.range(-B, B), r.range(-B, B), r.range(-B, B)]);   // from or to land
  for (let i = 0; i < 400; i++) { const a = r.pick(wetPts), b = r.pick(wetPts); segs.push([a[0] + r.range(-19, 19), a[1] + r.range(-19, 19), r() < 0.5 ? b[0] : a[0] + r.range(-300, 300), r() < 0.5 ? b[1] : a[1] + r.range(-300, 300)]); }
  for (let i = 0; i < 40; i++) { const a = r.pick(wetPts); segs.push([a[0], a[1], a[0] + 40 * r.int(-5, 5), a[1] + 40 * r.int(-5, 5)]); }   // exact diagonals and axis lines through cell corners
  navCases('islandH', nav, pts, pairs, segs);
}
{ // synthetic: round islands in deep water, a coarse grid
  const isl = [[0, 0, 700], [-1500, 900, 400], [1300, -1200, 500], [900, 1500, 260]];
  const h = (x, z) => { let v = -30; for (const [cx, cz, R] of isl) v = Math.max(v, 40 - 70 * Math.hypot(x - cx, z - cz) / R); return v; };
  const nav = W.createNav(h, { cell: 80, draft: -5, margin: 20 });
  const pts = [], pairs = [], segs = [];
  for (let i = 0; i < 300; i++) pts.push([r.range(-B - 100, B + 100), r.range(-B - 100, B + 100)]);
  for (let i = 0; i < 16; i++) pairs.push([r.range(-B, B), r.range(-B, B), r.range(-B, B), r.range(-B, B)]);
  pairs.push([-2400, -2400, 2400, 2400], [0, 0, 2000, 0], [-2000, 0, 0, 0]);
  for (let i = 0; i < 300; i++) segs.push([r.range(-B, B), r.range(-B, B), r.range(-B, B), r.range(-B, B)]);
  navCases('synthetic', nav, pts, pairs, segs);
}
{
  const pts = []; for (let i = 0; i < 2000; i++) pts.push([r.range(-B, B), r.range(-B, B), r.pick([0, 0, 10, 50, 200])]);
  for (const I of W.ISLANDS) pts.push([I.x + I.r - 0.001, I.z, 0], [I.x + I.r, I.z, 0]);
  cases.push({ name: 'islandAt', input: { xzp: pts }, output: { v: pts.map(([x, z, p]) => { const I = W.islandAt(x, z, p); return I ? I.id : -1; }) } });
  cases.push({ name: 'fleetStart', input: { sides: [1, 2] }, output: { v: [W.fleetStart(1), W.fleetStart(2)] } });
}
report(writeGolden('world/nav.json', { module: 'world/nav', seed: SEED, cases }));
