#!/usr/bin/env node
// Golden traces for game/js/world/solid.js (colliders, floors, surfaces of the lived-in world), the pure parts of
// chunkgen.js it reads (chunkContent, bldKey, BUILDINGS) and townkit.js bldDims, game/js/interiors/rooms.js (planOf:
// the rooms of every enterable building), roomsolid.js and doors.js. Rust: src/solid.rs, chunkgen.rs, rooms.rs,
// doors.rs; test tests/solid.rs.
//
//   node tools/golden/world/solid.mjs
//
// A SCRIPT on one fresh generator (net, plan cache, door registry, damage registry), the steps in this order, as
// tools/worldsolidbench.mjs walks them: the town near (3600, 1800), its plans, its colliders, a field, a bridge, point
// queries, a door sequence on a fresh door world, then a house destroyed and its chunk rebuilt.
import { game, sampler, writeGolden, report } from '../lib.mjs';

const W = await game('world.js');
const N = await game('world/net.js');
const L = await game('world/layout.js');
const { createWorldSolid } = await game('world/solid.js');
const { planOf } = await game('interiors/rooms.js');
const { createDoorWorld } = await game('interiors/doors.js');
const { DAMAGE } = await game('world/damage.js');
const { bldDims } = await game('world/townkit.js');
const { bldKey, chunkContent, CHUNK } = await game('world/chunkgen.js');
const SEED = 19800116, r = sampler(SEED), cases = [];
const hf = (x, z) => W.islandH(x, z);
const [cx, cz] = [3600, 1800];

const part = p => [p.x, p.z, p.yaw ?? 0, p.hw ?? 0, p.hl ?? 0, p.r ?? -1, p.y0, p.y1, p.t, p.soft ? 1 : 0, p.room ? 1 : 0, p.furn ? 1 : 0, p.door ? 1 : 0];
const plan = P => ({ key: P.key, t: P.t, H: P.H,
  walls: P.walls.map(w => [w.u0, w.u1, w.v0, w.v1, w.y0, w.y1, w.c, w.skip, w.inside ?? 0, w.rail ? 1 : 0, w.hide ? 1 : 0, w.win ? [w.win.a, w.win.b, w.win.lo, w.win.hi] : null]),
  floors: P.floors.map(f => [f.u0, f.u1, f.v0, f.v1, f.y, f.c, f.kind, f.ry ? f.ry : null, f.ax ?? '', f.up ?? 0]),
  ceils: P.ceils.map(c => [c.u0, c.u1, c.v0, c.v1, c.y, c.c]),
  doors: P.doors.map(d => [d.id, d.u, d.v, d.y, d.w, d.h, d.ax, d.hinge, d.swing, d.kind, d.c, d.out ?? 0]),
  furn: P.furn.map(f => ({ k: f.k, u: f.u, v: f.v, y: f.y, yaw: f.yaw, o: f.o })),
  solid: P.solid.map(b => [b.u0, b.u1, b.v0, b.v1, b.y0, b.y1]), lights: P.lights });

// ---- 1 the town (worldsolidbench's choice) and its plans
N.ensure(cx, cz);
const S = createWorldSolid({ hf });
const towns = []; for (let j = -3; j <= 3; j++) for (let i = -3; i <= 3; i++) { const s = N.settlementOf(Math.floor(cx / N.CELL) + i, Math.floor(cz / N.CELL) + j); if (s && !towns.includes(s)) towns.push(s); }
const town = towns.sort((a, b) => ({ town: 0, village: 1, hamlet: 2 }[a.size] - { town: 0, village: 1, hamlet: 2 }[b.size]))[0];
const items = L.townItems(town, hf);
const plans = items.filter(it => planOf(it, hf)).map(it => ({ item: [it.t, it.x, it.z], bldKey: bldKey(it), dims: bldDims(it), plan: plan(planOf(it, hf)) }));
cases.push({ name: 'town', input: { towns: towns.map(s => s.id) }, output: { town: town.id, items: items.length, plans } });

// ---- 2 its colliders: the town chunk, then round every house (as the walk test asks)
const nears = [];
const q = (x, z, rr) => nears.push({ x, z, r: rr, parts: S.near(x, z, rr).map(part) });
q(town.x, town.z, 3);
for (const h of items.filter(it => it.t === 'house' || it.t === 'terrace' || it.t === 'cottage' || it.t === 'church').slice(0, 24)) q(h.x, h.z, 2);
cases.push({ name: 'near/town', input: {}, output: { nears } });

// ---- 3 a field with its walls and gate
{
  let farm = null; for (let j = -12; j <= 12 && !farm; j++) for (let i = -12; i <= 12 && !farm; i++) { const f = N.farmOf(Math.floor(cx / N.FARM_CELL) + i, Math.floor(cz / N.FARM_CELL) + j); if (f && f.fields.length) farm = f; }
  const F = farm.fields[0], nf = S.near(F.x, F.z, Math.max(F.w, F.d)).map(part);
  const gates = S.gatesNear(F.x, F.z, 200).map(D => [D.key, D.cx, D.cz, D.cy, ...part(D.part)]);
  cases.push({ name: 'field', input: { farm: farm.id }, output: { near: nf, gates } });
}
// ---- 4 a bridge: deck, under it, parapets, surface
{
  const wild = (x, z) => Math.max(Math.abs(x), Math.abs(z)) > W.BOUND + 300 + 400;
  let br = null; for (const R of N.netState.roads) { for (let i = 0; i + 1 < R.xs.length && !br; i++) if (R.br[i] && R.br[i + 1] && wild((R.xs[i] + R.xs[i + 1]) / 2, (R.zs[i] + R.zs[i + 1]) / 2) && (R.ys[i] + R.ys[i + 1]) / 2 - Math.max(0, W.islandH((R.xs[i] + R.xs[i + 1]) / 2, (R.zs[i] + R.zs[i + 1]) / 2)) > 3) br = { R, i }; if (br) break; }
  const { R, i } = br, x = (R.xs[i] + R.xs[i + 1]) / 2, z = (R.zs[i] + R.zs[i + 1]) / 2, deck = (R.ys[i] + R.ys[i + 1]) / 2, g = W.islandH(x, z);
  cases.push({ name: 'bridge', input: { road: R.id, i }, output: { x, z, deck, g, floor: S.floor(x, z, deck + 0.5, 0.45), under: S.floor(x, z, Math.max(g, 0) + 0.1, 0.45), near: S.near(x, z, 8).map(part), surface: S.surface(x, z) } });
}
// ---- 5 point queries round the town: floor, stairAt, surface, roomsNear
{
  const pts = []; for (let k = 0; k < 400; k++) pts.push([town.x + r.range(-town.R, town.R), town.z + r.range(-town.R, town.R), r.range(-2, 12)]);
  for (const it of items.filter(it => it.t === 'house' || it.t === 'terrace').slice(0, 12)) for (let k = 0; k < 12; k++) pts.push([it.x + r.range(-4, 4), it.z + r.range(-4, 4), it.y + r.pick([0, 0.3, 1.5, 2.8, 3.1])]);
  const floor = [], stair = [], surface = [];
  for (const [x, z, y] of pts) { floor.push(S.floor(x, z, y)); stair.push(S.stairAt(x, z, y) ? 1 : 0); surface.push(S.surface(x, z) ?? ''); }
  const rooms = S.roomsNear(town.x, town.z, 120).map(R => [R.it.t, R.it.x, R.it.z, R.P.key]);
  cases.push({ name: 'points', input: { xzy: pts }, output: { floor, stair, surface, rooms } });
}
// ---- 6 a door sequence on a fresh door world: the first plan's doors, opened, stepped, toggled
{
  const DW = createDoorWorld(), it = items.find(it => it.t === 'house'), P = planOf(it, hf);
  const c = Math.cos(it.yaw || 0), s = Math.sin(it.yaw || 0), host = { toWorld: (u, v, o) => { o[0] = it.x + c * u + s * v; o[1] = it.z - s * u + c * v; return o; }, yaw: () => it.yaw || 0, y0: () => it.y };
  const Ds = P.doors.map(d => DW.register(P.key + '#' + d.id, d, host));
  const frames = [];
  const snap = tag => frames.push({ tag, doors: Ds.map(D => [D.a, D.want, D.dogs, D.cx, D.cz, D.cy, ...part(D.part).slice(0, 8)]), events: DW.events.splice(0).map(e => [Ds.indexOf(e.D), e.open ? 1 : 0, e.locked ? 1 : 0, e.shut ? 1 : 0]) });
  snap('registered');
  DW.open(Ds[0]); if (Ds[1]) DW.toggle(Ds[1]); snap('opened');
  for (let k = 0; k < 14; k++) { DW.step(0.1); snap('step' + k); }
  DW.close(Ds[0]); DW.set(Ds[Ds.length - 1], true); snap('close');
  for (let k = 0; k < 12; k++) { DW.step(0.13); snap('step2_' + k); }
  const nearest = []; for (let k = 0; k < 60; k++) { const a = r.range(0, 6.283), x = it.x + r.range(-6, 6), z = it.z + r.range(-6, 6), y = it.y + r.pick([0, 0, 2.8]); const D = DW.nearest(x, y, z, Math.cos(a), Math.sin(a)); nearest.push([x, y, z, a, D ? Ds.indexOf(D) : -1]); }
  cases.push({ name: 'doors', input: { item: [it.t, it.x, it.z], key: P.key }, output: { frames, nearest } });
}
// ---- 7 a house destroyed: its chunk is rebuilt from the rubble
{
  const it = items.find(it => it.t === 'house'), k = bldKey(it), D = bldDims(it);
  const b = { k, t: it.t, x: it.x, y: it.y, z: it.z, yaw: it.yaw || 0, w: D.w, d: D.d, H: D.H + D.rh, dz: D.dz || 0 };
  const before = S.near(it.x, it.z, 2).map(part);
  DAMAGE.set(b, 'destroyed');
  const after = S.near(it.x, it.z, 2).map(part);
  cases.push({ name: 'destroyed', input: { item: [it.t, it.x, it.z], b }, output: { before, after, chunks: S.stats.chunks } });
}
// ---- 8 the other building types' plans: up to 4 of each among the items of the towns near the probe (sorted by
// id) and the farms round it (farmsIn, in its order), then a quonset barracks (interiors.js places them by the pads)
{
  const want = new Set(['church', 'petrol', 'barn', 'boatshed', 'garage']), seen = {}, plans = [];
  const pool = [...towns].sort((a, b) => a.id < b.id ? -1 : 1).flatMap(s => L.townItems(s, hf)).concat(N.farmsIn(cx - 3000, cz - 3000, cx + 3000, cz + 3000).flatMap(f => L.farmItems(f)));
  for (const it of pool) { if (!want.has(it.t) || (seen[it.t] = (seen[it.t] || 0) + 1) > 4) continue; plans.push({ item: [it.t, it.x, it.z], plan: plan(planOf(it, hf)) }); }
  const bar = { t: 'barracks', x: -1480.5, z: 1530.25, y: 9.4, yaw: 0.7, seed: 12345 };
  plans.push({ item: ['barracks', bar.x, bar.z], plan: plan(planOf(bar, hf)) });
  for (const [t, seed] of [['petrol', 777], ['garage', 1], ['garage', 2], ['garage', 3], ['garage', 4]]) { const it = { t, x: 5000.5 + seed * 40, z: 3000.25, y: 30.1, yaw: -0.4 * seed, seed, w: 3.2, d: 5.5 }; plans.push({ item: [t, it.x, it.z], plan: plan(planOf(it, hf)) }); }   // (synthetic: none stands near the probe)
  cases.push({ name: 'plans/types', input: { types: [...want] }, output: { plans } });
}
report(writeGolden('world/solid.json', { module: 'world/solid', seed: SEED, cases }));
