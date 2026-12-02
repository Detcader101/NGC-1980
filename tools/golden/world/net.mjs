#!/usr/bin/env node
// Golden traces for the lived-in world's ground: game/js/world/net.js (settlements, roads, farms, the zone's villages
// and links, road beds, platforms), game/js/world/layout.js (the lots: their platforms are part of the ground) and
// game/js/world.js islandH. Rust side: native/crates/ngc-world/src/net.rs, layout.rs; test tests/net.rs.
//
//   node tools/golden/world/net.mjs
//
// The network is generated lazily and the ORDER of the queries can change results (which roads a farm track can join,
// bucket order, the summation order of platforms). So this file is a SCRIPT: one fresh generator state, the steps
// below in this order, and the Rust test replays exactly the same steps on one fresh Net. Do not reorder the steps.
//
//   1  zone      islandH on the 8 m lattice over the zone grid (-2720..2720): SHA-256 of the f32 and f64 values, every
//                4th row and column value by value; then islandH along every zone road (centre and offsets)
//   2  wild      islandH on a 16 m lattice over x -1000..8200, z -2700..6300 (the worldbench area, scanned row by
//                row: this is what generates the cells), hashes + every 4th; then along every road so far
//   3  airbase   islandH on a 16 m lattice round the air base, hashes + every 4th
//   4  queries   roadAt, nearestRoad, clearedAt, clearingAt, edgeDist at seeded points and along the roads
//   5  graph     roadGraph at the bench's centre and at a new far point (generates there); roadPoint; settlementsNear;
//                farmsIn; polesOf; mastOf; bedBuckets
//   6  zoneItems zoneItems(islandH) (the game passes main.js's terrainH; islandH here, see the findings file)
//   7  items     townItems / farmItems of the settlements and farms of the wild lattice area and the zone villages, id order
//   8  state     every road (SHA-256 of its arrays, every 8th point), settlement, farm, node, pad, disc
// After each step: counts of roads / segments / pads / settlements / farms, to locate a divergence.
import { game, sampler, writeGolden, report, sha256, leBytes } from '../lib.mjs';

const W = await game('world.js');
const N = await game('world/net.js');
const L = await game('world/layout.js');
const S = N.netState;
if (S.roads.length || S.zone) throw new Error('the net was generated at import');
const SEED = 19800111;
const r = sampler(SEED);
const cases = [];

const uniq = m => { const out = [], seen = new Set(); for (const a of m.values()) for (const it of a) if (!seen.has(it)) { seen.add(it); out.push(it); } return out; };
const counts = () => ({ roads: S.roads.length, segs: uniq(S.buckets).length, pads: uniq(S.pads).length, clears: uniq(S.fbk).length,
  setts: [...S.sett.values()].filter(Boolean).length, farms: [...S.farms.values()].filter(Boolean).length, nodes: S.nodes.size });

function lattice(name, x0, x1, z0, z1, step, every) {
  const nx = Math.round((x1 - x0) / step) + 1, nz = Math.round((z1 - z0) / step) + 1;
  const f32 = new Float32Array(nx * nz), f64 = new Float64Array(nx * nz), sub = [];
  for (let j = 0; j < nz; j++) for (let i = 0; i < nx; i++) {
    const v = W.islandH(x0 + i * step, z0 + j * step); f32[j * nx + i] = v; f64[j * nx + i] = v;
    if (i % every === 0 && j % every === 0) sub.push(v);
  }
  let min = Infinity, max = -Infinity, sum = 0; for (const v of f64) { if (v < min) min = v; if (v > max) max = v; sum += v; }
  cases.push({ name, input: { x0, x1, z0, z1, step, every, nx, nz },
    output: { f32_sha256: sha256(leBytes(f32)), f64_sha256: sha256(leBytes(f64)), min, max, mean: sum / f64.length, sub, counts: counts() } });
}
const inArea = (R, b) => { for (let i = 0; i < R.xs.length; i += 4) if (R.xs[i] > b[0] && R.xs[i] < b[1] && R.zs[i] > b[2] && R.zs[i] < b[3]) return true; return false; };
function alongRoads(name, from, box, every) {
  const xz = [];
  for (let k = from; k < S.roads.length; k++) { const R = S.roads[k]; if (!inArea(R, box)) continue; for (let i = 0; i < R.xs.length; i += every) for (const o of [0, R.hw * 0.5, R.hw + 1, R.hw + 6, -(R.hw + 30)]) {
    const j = Math.min(i + 1, R.xs.length - 1), dx = R.xs[j] - R.xs[Math.max(0, j - 1)], dz = R.zs[j] - R.zs[Math.max(0, j - 1)], l = Math.hypot(dx, dz) || 1;
    xz.push([R.xs[i] - dz / l * o, R.zs[i] + dx / l * o]); } }
  cases.push({ name, input: { from, box, every, xz }, output: { v: xz.map(([x, z]) => W.islandH(x, z)), counts: counts() } });
}

// ---- 1 zone
lattice('zone/lattice', -2720, 2720, -2720, 2720, 8, 4);
alongRoads('zone/roads', 0, [-2720, 2720, -2720, 2720], 2);
const zoneRoads = S.roads.length;
// ---- 2 wild
lattice('wild/lattice', -1000, 8200, -2700, 6300, 16, 4);
alongRoads('wild/roads', zoneRoads, [-1000, 8200, -2700, 6300], 6);
// ---- 3 air base
const A = W.AIRBASE;
lattice('airbase/lattice', A.x - 3600, A.x + 1200, A.z - 3600, A.z + 3600, 16, 4);

// ---- 4 point queries
{
  const xz = [];
  for (let i = 0; i < 2000; i++) xz.push([r.range(-1000, 8200), r.range(-2700, 6300)]);
  for (let i = 0; i < 1000; i++) xz.push([r.range(-2720, 2720), r.range(-2720, 2720)]);
  for (let i = 0; i < 300; i++) xz.push([r.range(A.x - 3600, A.x + 1200), r.range(-3600, 3600)]);
  for (let k = 0; k < S.roads.length; k += 3) { const R = S.roads[k]; if (!inArea(R, [-1000, 8200, -2700, 6300])) continue; for (let i = 0; i < R.xs.length; i += 7) { const o = r.range(-R.hw - 8, R.hw + 8); xz.push([R.xs[i] + o * 0.3, R.zs[i] + o]); } }
  const roadAt = [], nearest = [], cleared = [], clearing = [], edge = [];
  for (const [x, z] of xz) {
    const ra = N.roadAt(x, z);
    roadAt.push(ra ? [ra.surface, ra.type, ra.kind ?? '', ra.bridge ? 1 : 0, ra.y, ra.road, ra.s, ra.heading, ra.dist, ra.hw] : null);
    const nr = N.nearestRoad(x, z, 60);
    nearest.push(nr ? [nr.x, nr.z, nr.y, nr.road, nr.s] : null);
    cleared.push(N.clearedAt(x, z) ? 1 : 0);
    clearing.push(N.clearingAt(x, z) ?? '');
    const e = N.edgeDist(x, z); edge.push(e === Infinity ? null : e);
  }
  cases.push({ name: 'queries', input: { xz }, output: { roadAt, nearest, cleared, clearing, edge, counts: counts() } });
}
// ---- 5 graph and the rest of the public queries
{
  const graphs = [];
  for (const [x, z, rad] of [[3600, 1800, 1500], [-6400, 9100, 1500], [200, 300, 900]]) {
    const g = N.roadGraph(x, z, rad);
    graphs.push({ x, z, rad, roads: g.roads.map(R => R.id), nodes: g.nodes.map(n => [n.id, n.x, n.z, n.y, n.roads.map(o => [o.road, o.end])]) });
  }
  const rp = [];
  for (let k = 0; k < S.roads.length; k += 23) { const R = S.roads[k]; for (const s of [0, R.len * 0.37, R.len, R.len + 5, -3, r.range(0, R.len)]) for (const lat of [-2, 0, 3]) { const p = N.roadPoint(R, s, lat); rp.push([k, s, lat, p.x, p.z, p.y, p.dx, p.dz, p.grade, p.bridge ? 1 : 0]); } }
  const near = [];
  for (const [x, z, rad] of [[3600, 1800, 3000], [-6400, 9100, 2000], [0, 0, 1000], [9000, -9000, 4000]]) near.push({ x, z, rad, ids: N.settlementsNear(x, z, rad).map(s => s.id) });
  const farms = [];
  for (const [x0, z0, x1, z1] of [[-1000, -2700, 8200, 6300], [-9000, 7000, -4000, 11000]]) farms.push({ box: [x0, z0, x1, z1], ids: N.farmsIn(x0, z0, x1, z1).map(f => f.id) });
  const poles = []; for (const R of S.roads.slice(0, 400)) { const p = L.polesOf(R); if (p.length) poles.push([R.id, p.map(q => [q.x, q.z, q.yaw])]); }
  const masts = []; for (let cj = -8; cj <= 8; cj++) for (let ci = -8; ci <= 8; ci++) { const m = L.mastOf(ci, cj); masts.push(m ? [ci, cj, m.x, m.z, m.yaw, m.h, m.seed] : [ci, cj]); }
  const bb = N.bedBuckets();
  cases.push({ name: 'graph', input: {}, output: { graphs, roadPoint: rp, settlementsNear: near, farmsIn: farms, poles, masts, bedBuckets: bb.length, bedBuckets_sha256: sha256(Buffer.from(JSON.stringify(bb))), counts: counts() } });
}
// ---- 6 zone items (islandH as the height function)
{
  const pieces = L.zoneItems((x, z) => W.islandH(x, z));
  cases.push({ name: 'zoneItems', input: { hf: 'islandH' }, output: { pieces: pieces.map(p => ({ id: p.I.id, name: p.I.name, x: p.I.x, z: p.I.z, r: p.I.r, roads: p.roads, items: p.items })), counts: counts() } });
}
// ---- 7 items of every settlement and farm, in id order
{
  const ok = o => o.zone || (o.x > -1000 && o.x < 8200 && o.z > -2700 && o.z < 6300);
  const setts = [...S.sett.values()].filter(Boolean).concat(S.zoneSites.filter(z => z.village).map(z => z.village)).filter(ok).sort((a, b) => a.id < b.id ? -1 : a.id > b.id ? 1 : 0);
  const farmList = [...S.farms.values()].filter(Boolean).filter(ok).sort((a, b) => a.id < b.id ? -1 : a.id > b.id ? 1 : 0);
  const towns = setts.map(s => ({ id: s.id, items: L.townItems(s) }));
  const farmItems = farmList.map(f => ({ id: f.id, items: L.farmItems(f) }));
  cases.push({ name: 'items', input: { setts: setts.map(s => s.id), farms: farmList.map(f => f.id) }, output: { towns, farms: farmItems, counts: counts() } });
}
// ---- 8 the state
{
  const roads = S.roads.map(R => ({ id: R.id, kind: R.kind, type: R.type, hw: R.hw, surface: R.surface, a: R.a ?? '', b: R.b ?? '', key: R.key ?? '', town: R.town ?? '', farm: R.farm ?? '',
    n: R.xs.length, sha: ['xs', 'zs', 'ys', 's'].map(k => sha256(leBytes(R[k]))).concat([sha256(leBytes(R.br))]), len: R.len,
    every8: ['xs', 'zs', 'ys', 's', 'br'].map(k => Array.from(R[k]).filter((_, i) => i % 8 === 0 || i === R.xs.length - 1)), junctions: R.junctions.map(j => [j.s, j.road, j.end]) }));
  const setts = [...S.sett.values()].filter(Boolean).concat(S.zoneSites.filter(z => z.village).map(z => z.village)).sort((a, b) => a.id < b.id ? -1 : 1)
    .map(s => ({ id: s.id, x: s.x, z: s.z, y: s.y, size: s.size, R: s.R, coast: s.coast ? [s.coast.a, s.coast.d] : null, seed: s.seed, zone: !!s.zone,
      streets: s.layout ? s.layout.streets : [], quay: s.layout && s.layout.quay ? [s.layout.quay.x, s.layout.quay.z, s.layout.quay.y, s.layout.quay.a, s.layout.quay.road] : null }));
  const farms = [...S.farms.values()].filter(Boolean).sort((a, b) => a.id < b.id ? -1 : 1)
    .map(f => ({ id: f.id, x: f.x, z: f.z, y: f.y, yaw: f.yaw, seed: f.seed, style: f.style, track: f.track, fields: f.fields.map(F => [F.x, F.z, F.w, F.d, F.yaw, F.crop, F.seed]) }));
  const nodes = [...S.nodes.values()].sort((a, b) => a.id < b.id ? -1 : 1).map(n => [n.id, n.x, n.z, n.y, n.roads.map(o => [o.road, o.end])]);
  const pads = uniq(S.pads).map(p => [p.x, p.z, p.y, p.c, p.s, p.hu, p.hv, p.sh]);
  const discs = uniq(S.buckets).filter(s => s.disc).map(s => [s.ax, s.az, s.ay, s.hw, s.kind]);
  const zoneSites = S.zoneSites.map(z => ({ i: z.I.id, village: z.village ? z.village.id : '', roads: z.roads, quay: z.quay ? [z.quay.x, z.quay.z, z.quay.y, z.quay.a, z.quay.road] : null }));
  cases.push({ name: 'state', input: {}, output: { roads, setts, farms, nodes, pads, discs, zoneSites, zoneLinks: S.zoneLinks, counts: counts() } });
}

report(writeGolden('world/net.json', { module: 'world/net', seed: SEED, cases }));
