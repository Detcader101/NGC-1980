#!/usr/bin/env node
// Golden for main.js's two sample callbacks: the clutter's `sample(x, z)` (the NAT block, ~lines 986-1005: renderH on the
// near grid's triangles over latH, the 4 m lattice cache lat4 and its clearing at 60,000 entries, the zone surface and
// the wild lands' rule, openGround, the rock colour per island) and the outcrops' `sample(x, z)` (the OUTCROPS block,
// ~lines 1043-1062, on NAT.open). Also renderkit/terrainmat.js rkN2js and sstep (world/naturehost-terrainmat.json).
// Rust: native/crates/ngc-world/src/naturehost.rs (NatureHost::clutter_sample, outcrop_sample, rk_n2js, sstep); tests
// native/crates/ngc-war/tests/naturehost.rs (the samples, on main.js's ground) and native/crates/ngc-world/tests/
// naturehost.rs (rkN2js, sstep).
//
//   node tools/golden/world/naturehost-sample.mjs
//
// The host is main.js's own lines (tools/golden/world/gen/mainhost.mjs) built in the game's order with a SIM MODE war at
// t = 0 for the structures. The point sets run IN THIS ORDER on one process (the lived-in world generates as it is
// asked, and lat4 fills and clears as the clutter asks); the Rust test replays them in the same order, and compares
// lat4's size after every set.
import { sampler, writeGolden, report, nanAsNull } from '../lib.mjs';
import { hostSetup } from './gen/mainhost.mjs';

const H = await hostSetup({ war: true });
const { W, G, NAT, OC, TM } = H;
const SEED = 19800118, r = sampler(SEED);

// ---- renderkit/terrainmat.js: rkN2js and sstep
let tm;
{
  const xy = [];
  for (let i = 0; i < 3000; i++) xy.push([r.range(-400, 400), r.range(-400, 400)]);
  for (let i = 0; i < 1000; i++) xy.push([r.range(-2e4, 2e4) * 0.047 + 3.1, r.range(-2e4, 2e4) * 0.047 + 3.1]);
  for (let i = 0; i < 500; i++) xy.push([r.int(-50, 50), r.int(-50, 50)]);   // on the lattice
  for (let i = 0; i < 500; i++) xy.push([r.int(-50, 50) + r.pick([1e-12, -1e-12, 0.5, 0.999999]), r.range(-3, 3)]);
  const abx = [];
  for (let i = 0; i < 2000; i++) { const a = r.range(-500, 500), b = a + r.range(-300, 300); abx.push([a, b, r.range(a - 400, b + 400)]); }
  for (const [a, b, x] of [[0.3, 0.5, 0.3], [0.3, 0.5, 0.5], [170, 300, 170], [470, 540, 600], [0.2, 0.4, -1], [1, 1, 2], [1, 1, 0], [1, 1, 1]]) abx.push([a, b, x]);
  tm = writeGolden('world/naturehost-terrainmat.json', { module: 'renderkit/terrainmat.js rkN2js, sstep', seed: SEED, cases: [
    { name: 'rkN2js', input: { xy }, output: { v: xy.map(([x, y]) => TM.rkN2js(x, y)) } },
    { name: 'sstep', input: { abx }, output: { v: nanAsNull(abx.map(([a, b, x]) => TM.sstep(a, b, x))) } },
  ] });
}

// ---- the point sets (each run through the clutter's sample, then the outcrops')
const sets = [];
{ const xz = []; for (let j = 0; j <= 120; j++) for (let i = 0; i <= 120; i++) xz.push([-2900 + i * 48.33, -2900 + j * 48.33]); sets.push(['grid', xz]); }
{ const xz = []; for (let k = 0; k < 400; k++) { const x0 = r.range(-2700, 2700), z0 = r.range(-2700, 2700); for (let m = 0; m < 12; m++) xz.push([x0 + r.range(0, 5), z0 + r.range(0, 5)]); } sets.push(['near', xz]); }   // the triangles of a few lattice cells
{ const xz = []; for (const I of W.ISLANDS) for (let k = 0; k < 200; k++) { const a = r() * Math.PI * 2, d = Math.sqrt(r()) * (I.r + 200); xz.push([I.x + Math.cos(a) * d, I.z + Math.sin(a) * d]); } sets.push(['sites', xz]); }
{ const xz = []; for (const b of G.BASES) for (let k = 0; k < 40; k++) { const a = r() * Math.PI * 2, d = r.range(6, 12); xz.push([b.x + Math.cos(a) * d, b.z + Math.sin(a) * d]); } sets.push(['holes', xz]); }
{ const A = W.AIRBASE, xz = []; for (let k = 0; k < 1500; k++) xz.push([A.x + r.range(-1500, 1500), A.z + r.range(-1500, 1500)]); sets.push(['airbase', xz]); }
{ const xz = []; for (let k = 0; k < 4000; k++) { const s = r.pick([[1, 0], [-1, 0], [0, 1], [0, -1]]), t = r.range(-2700, 2700), o = 2560 + r.range(-40, 40); xz.push(s[0] ? [s[0] * o, t] : [t, s[1] * o]); } sets.push(['edge', xz]); }   // the zone's edge: terrainH / the 4 m map
{ const xz = []; for (let k = 0; k < 24000; k++) { const a = r() * Math.PI * 2, d = r.range(2700, 16000); xz.push([Math.cos(a) * d, Math.sin(a) * d]); } sets.push(['wild', xz]); }   // fills lat4 past 60,000: it clears
{ const xz = []; for (let k = 0; k < 600; k++) { const x0 = r.range(-12000, 12000), z0 = r.range(-12000, 12000); if (Math.max(Math.abs(x0), Math.abs(z0)) < 2700) continue; for (let m = 0; m < 10; m++) xz.push([x0 + r.range(0, 8), z0 + r.range(0, 8)]); } sets.push(['wildnear', xz]); }

const cases = [];
for (const [name, xz] of sets) {
  const hit = [], y = [], s = [], rock = [];
  for (const [x, z] of xz) { const q = NAT.sample(x, z); hit.push(q ? 1 : 0); if (q) { y.push(q.y); s.push(q.s); rock.push(q.rock ? q.rock : [-1, -1, -1]); } }
  cases.push({ name: `clutter/${name}`, input: { xz }, output: { hit, y, s, rock, lat4: NAT.lat4.size } });
  const oh = [], o = [];
  for (const [x, z] of xz) { const q = OC.sample(x, z); oh.push(q ? 1 : 0); if (q) o.push([q.y, q.sl, q.nx, q.nz, q.rock, q.layer, ...q.tint]); }
  cases.push({ name: `outcrops/${name}`, input: {}, output: { hit: oh, v: o } });
}
const data = { rockC: NAT.rockC, ocRockC: OC.rockC, strata: OC.strata.map(b => b ? 1 : 0), padKit: NAT.padKit() };
report([tm, writeGolden('world/naturehost-sample.json', { module: 'main.js clutter / outcrops sample', seed: SEED, lifted: H.lifted, structs: H.structs, data, cases })]);
