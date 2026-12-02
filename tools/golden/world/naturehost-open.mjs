#!/usr/bin/env node
// Golden for main.js's rule for open ground (the NAT block, ~lines 960-985): open(x, z, pad) (where trees, scrub and
// outcrops may grow), openGround(x, z) (where clutter may grow: finer, also off the pad dressing and every world/solid.js
// footprint) and buildShrubs() (the zone's scrub, its own generator, seed 777, up to 360,000 tries).
// Rust: native/crates/ngc-world/src/naturehost.rs (NatureHost::open, open_ground, build_shrubs); test
// native/crates/ngc-war/tests/naturehost.rs.
//
//   node tools/golden/world/naturehost-open.mjs
//
// The host is main.js's own lines (tools/golden/world/gen/mainhost.mjs), built in the game's order with a SIM MODE war at
// t = 0 for the structures (I.structs: the input `structs`). The queries run IN THIS ORDER on one process (the lived-in
// world is generated as it is asked); the Rust test replays them in the same order. For each point: open(x, z, 0),
// open(x, z, 2), openGround(x, z).
import { sampler, writeGolden, report, sha256, leBytes } from '../lib.mjs';
import { hostSetup } from './gen/mainhost.mjs';

const H = await hostSetup({ war: true });
const { W, N, G, NAT, worldSolid } = H;
const SEED = 19800117, r = sampler(SEED), E = 0.01;
const cases = [];
const ring = (x, z, rad, k = 4) => { const out = []; for (let i = 0; i < k; i++) { const a = r() * Math.PI * 2; for (const d of [rad - E, rad + E]) out.push([x + Math.cos(a) * d, z + Math.sin(a) * d]); } return out; };

// ---- the points: a lattice over the zone, then either side of every kind of keep-out
const sets = [];
{ const xz = []; for (let j = 0; j <= 160; j++) for (let i = 0; i <= 160; i++) xz.push([-2560 + i * 32, -2560 + j * 32]); sets.push(['grid', xz]); }
{ const xz = []; for (const h of G.HARDS) for (const m of [3, 4, 6]) for (let k = 0; k < 4; k++) {
    const u = r.range(h.u0, h.u1), lat = r.range(-h.w, h.w);
    for (const s of [-1, 1]) for (const d of [-E, E]) xz.push(h.at(u, s * (h.w + m + d)));
    for (const d of [-E, E]) { xz.push(h.at(h.u0 - m + d, lat)); xz.push(h.at(h.u1 + 3 + m + d, lat)); }
  } sets.push(['hards', xz]); }
{ const xz = []; for (const p of G.PADS) for (const rad of [16, 34, 22, 40, 24, 42, G.PAD_R + 4.5, 27]) xz.push(...ring(p.x, p.z, rad)); sets.push(['pads', xz]); }
{ const xz = []; for (const [px, pz, rad] of NAT.padKit()) xz.push(...ring(px, pz, rad, 8)); sets.push(['padKit', xz]); }
{ const xz = []; for (const b of G.BASES) {
    for (const rad of [30, G.BASE_R + 8, G.BASE_R + 10, G.BASE_R + 1.5, G.BASE_R + 3.5, 9]) xz.push(...ring(b.x, b.z, rad));
    for (let k = 0; k < 12; k++) { const sx = r() < 0.5 ? -1 : 1, sz = r() < 0.5 ? -1 : 1, off = 14;   // stripW = 1 at 14 m off the strip's rectangle
      for (const d of [-E, E]) { xz.push([b.x + sx * (G.STRIP_X + off + d), b.z + r.range(-G.STRIP_Z, G.STRIP_Z)]); xz.push([b.x + r.range(-G.STRIP_X, G.STRIP_X), b.z + sz * (G.STRIP_Z + off + d)]); } }
  } sets.push(['bases', xz]); }
{ const xz = []; for (const I of W.ISLANDS) for (const s of I.structs || []) for (const add of [2, 3, 5]) xz.push(...ring(s.x, s.z, (s.r || 4) + add, 2)); sets.push(['structs', xz]); }
{ const xz = []; for (const I of W.ISLANDS) for (let k = 0; k < 240; k++) { const a = r() * Math.PI * 2, d = Math.sqrt(r()) * (I.r + 150); xz.push([I.x + Math.cos(a) * d, I.z + Math.sin(a) * d]); }
  // round the zone's roads: points off the centreline (clearedAt / clearingAt: the road beds, verges and lots)
  const zr = N.netState.roads.filter(R => Math.max(Math.abs(R.xs[0]), Math.abs(R.zs[0])) < W.BOUND);
  for (let k = 0; k < 1500; k++) { const R = r.pick(zr), i = r.int(0, R.xs.length - 2), dx = R.xs[i + 1] - R.xs[i], dz = R.zs[i + 1] - R.zs[i], l = Math.hypot(dx, dz) || 1, t = r(), o = r.range(-14, 14);
    xz.push([R.xs[i] + dx * t - dz / l * o, R.zs[i] + dz * t + dx / l * o]); }
  sets.push(['roads', xz]); }
{ const xz = []; const inPart = NAT.inPart;
  for (const I of W.ISLANDS) {
    const parts = worldSolid.near(I.x, I.z, I.r + 40);
    for (let k = 0; k < Math.min(60, parts.length); k++) { const p = parts[Math.floor(r() * parts.length)];
      if (p.r) { for (const d of [-E, E]) { const a = r() * Math.PI * 2; xz.push([p.x + Math.cos(a) * (p.r + 0.5 + d), p.z + Math.sin(a) * (p.r + 0.5 + d)]); } continue; }
      const c = Math.cos(p.yaw || 0), s = Math.sin(p.yaw || 0);
      for (const d of [-E, E]) { const u = (r() < 0.5 ? -1 : 1) * (p.hw + 0.5 + d), v = r.range(-p.hl, p.hl), u2 = r.range(-p.hw, p.hw), v2 = (r() < 0.5 ? -1 : 1) * (p.hl + 0.5 + d);
        // local (u, v) -> world: inverse of inPart's (c dx - s dz, s dx + c dz)
        xz.push([p.x + c * u + s * v, p.z - s * u + c * v]); xz.push([p.x + c * u2 + s * v2, p.z - s * u2 + c * v2]); }
    }
    void inPart;
  }
  sets.push(['solid', xz]); }

for (const [name, xz] of sets) {
  const open0 = [], open2 = [], ground = [];
  for (const [x, z] of xz) { open0.push(NAT.open(x, z) ? 1 : 0); open2.push(NAT.open(x, z, 2) ? 1 : 0); ground.push(NAT.openGround(x, z) ? 1 : 0); }
  cases.push({ name: `open/${name}`, input: { xz }, output: { open0, open2, ground } });
}

// ---- the scrub
NAT.buildShrubs();
const add = H.stub.adds.find(a => a.id === 'zone-scrub');
cases.push({ name: 'shrubs', input: {}, output: { n: add.d.length / 4, d: add.d, d_sha256: sha256(leBytes(add.d)), kinds: [...new Set(add.kinds)] } });

report(writeGolden('world/naturehost-open.json', { module: 'main.js open / openGround / buildShrubs', seed: SEED, lifted: H.lifted,
  structs: H.structs, trees: NAT.TREES.length, cases }));
