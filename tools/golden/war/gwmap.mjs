#!/usr/bin/env node
// Golden traces for the ground war's battle maps: game/js/units/groundwar/gwmap.js (createIslandMaps: the per-island
// height grid baked a few rows per tick, the 40 m island index `at`, the bilinear height, the obstacles and the
// world-query facade over rwworld.js). Rust side: native/crates/ngc-war/src/groundwar/gwmap.rs.
//
//   node tools/golden/war/gwmap.mjs
//
// THE BAKE BUDGET IS AN INPUT. The JS bakes rows until 2 ms of wall-clock time have passed (a JS defect: SIM MODE's
// ground war is not reproducible across machines). Here `performance.now` is a counter that advances by one per read,
// so `tick(ms)` bakes exactly floor(ms) + 1 rows; every tick in the script names the number of rows it was given and
// the port's `tick(rows)` is driven with the same number.
//
// An archipelago of five islands on a synthetic ground (the RUNAWAY sandbox island's exact ground round the origin,
// polynomial islands elsewhere, two whose reaches overlap), three option sets (default res 2 / pad 50, res 3 / pad 30,
// res 1.5 / pad 20). One script per set of random operations in order: get (maps made in the order asked), tick
// (1 to 60 rows, sometimes 4,000, sometimes bakeAll), at, has, height / inside / water on every map (ready or not, inside
// and outside the box), setObstacles (sometimes the same list again: unchanged once the query is built) and the
// facade's queries (which build the query lazily over the map's height as it is then). After every operation the
// maps' bake progress; at the end each grid's SHA-256.
import { writeGolden, report, sampler, sha256, leBytes } from '../lib.mjs';

let clock = 0;
Object.defineProperty(globalThis, 'performance', { value: { now: () => clock++ }, configurable: true, writable: true });

const { createIslandMaps } = await import('../../../game/js/units/groundwar/gwmap.js');
const RW = await import('../../../game/js/units/runaway/rwworld.js');
const r = sampler(19800014);
const sand = RW.sandboxIsland(1980).heightExact;

// the ground: the sandbox island at the origin; polynomial cones elsewhere (only + - * / sqrt: the grid is exact)
const cone = (x, z, cx, cz, R, top) => { const dx = x - cx, dz = z - cz, d = Math.sqrt(dx * dx + dz * dz); return top * (1 - d / R) + 0.002 * dx * dz / R - 0.0001 * dx * dx; };
function terrainH(x, z) {
  if (Math.abs(x) < 300 && Math.abs(z) < 300) return sand(x, z);
  let h = -12;
  for (const [cx, cz, R, top] of [[700, -300, 140, 22], [820, -250, 100, 15], [-1500, 900, 320, 40], [300, 1100, 60, 6]]) h = Math.max(h, cone(x, z, cx, cz, R, top));
  return h;
}
const ISL = [
  { id: 0, x: 0, z: 0, r: 215 },
  { id: 1, x: 700, z: -300, r: 120 },
  { id: 2, x: 820, z: -250, r: 90 },
  { id: 3, x: -1500, z: 900, r: 300 },
  { id: 4, x: 300, z: 1100, r: 45 },
];
const cases = [];
const obSer = o => ({ kind: o.kind, x: o.x, z: o.z, hx: o.hx ?? null, hz: o.hz ?? null, r: o.r ?? null, yaw: o.yaw ?? null, h: o.h, y: o.y ?? null, mat: o.mat ?? null });
function obsFor(I) {
  const n = r.int(0, 9), out = [];
  for (let k = 0; k < n; k++) {
    const x = I.x + r.range(-I.r, I.r), z = I.z + r.range(-I.r, I.r);
    if (r() < 0.5) out.push({ kind: 'box', x, z, hx: r.range(0.3, 6), hz: r.range(0.3, 6), yaw: r.range(-3, 3), h: r.pick([1.05, 2.6, r.range(0.5, 5)]), mat: 'wall' });
    else out.push({ kind: 'cyl', x, z, r: r.range(0.4, 4), h: r.range(0.5, 5), mat: 'rock' });
    if (r() < 0.2) out[out.length - 1].y = r.range(0, 10);
  }
  return out;
}

function script(name, opts, nOps) {
  const maps = createIslandMaps({ terrainH, islands: ISL, ...opts });
  const ops = [], last = new Map();
  const state = () => [...maps.maps.values()].map(M => [M.I.id, M.rows, M.ready, M.inner ? 1 : 0, M.n]);
  const P = (I, out) => { const s = out ? I.r + 80 : I.r * 0.9; return [I.x + r.range(-s, s), I.z + r.range(-s, s)]; };
  for (let k = 0; k < nOps; k++) {
    const op = r.pick(['get', 'tick', 'tick', 'tick', 'tick', 'at', 'height', 'height', 'set', 'q', 'q', 'q', 'has']);
    const I = r.pick(ISL);
    let rec;
    if (op === 'get') { const M = maps.get(I); rec = { op, a: [I.id], r: [M.x0, M.z0, M.n, M.half] }; }
    else if (op === 'has') rec = { op, a: [I.id], r: maps.has(I) };
    else if (op === 'tick') {
      const u = r();
      const rows = u < 0.02 ? 0 : u < 0.05 ? 4000 : u < 0.5 ? r.int(1, 6) : r.int(7, 60);   // 0: bakeAll
      const ok = rows === 0 ? (maps.bakeAll(), true) : maps.tick(rows - 1);
      rec = { op, a: [rows], r: ok };
    }
    else if (op === 'at') {
      const pts = []; for (let j = 0; j < 40; j++) { const J = r.pick(ISL), s = J.r + 120, x = J.x + r.range(-s, s), z = J.z + r.range(-s, s); const A = maps.at(x, z); pts.push([x, z, A ? A.id : -1]); }
      for (let j = 0; j < 5; j++) { const x = r.range(-4000, 4000), z = r.range(-4000, 4000), A = maps.at(x, z); pts.push([x, z, A ? A.id : -1]); }
      rec = { op, a: [], r: pts };
    }
    else if (op === 'height') {
      if (!maps.has(I)) continue;
      const M = maps.get(I), pts = [];
      for (let j = 0; j < 30; j++) { const [x, z] = P(I, j % 3 === 0); pts.push([x, z, M.height(x, z), M.inside(x, z), M.water(x, z), M.world.height(x, z), M.world.isWater(x, z)]); }
      // the grid's own nodes and the box's last row / column
      for (let j = 0; j < 6; j++) { const i = r.int(0, M.n - 1), jj = r.int(0, M.n - 1), x = M.x0 + i * (opts.res ?? 2), z = M.z0 + jj * (opts.res ?? 2); pts.push([x, z, M.height(x, z), M.inside(x, z), M.water(x, z), M.world.height(x, z), M.world.isWater(x, z)]); }
      rec = { op, a: [I.id], r: pts };
    }
    else if (op === 'set') {
      const again = last.has(I.id) && r() < 0.35, list = again ? last.get(I.id).map(o => ({ ...o })) : obsFor(I);
      last.set(I.id, list.map(o => ({ ...o })));
      const changed = maps.setObstacles(I, list);
      rec = { op, a: [I.id], obs: list.map(obSer), r: changed };
    }
    else if (op === 'q') {
      if (!maps.has(I)) continue;
      const W = maps.get(I).world, obs = W.obstacles, out = [];
      for (let j = 0; j < 12; j++) {
        const qo = r.pick(['los', 'ray', 'cover', 'steer', 'normal', 'score', 'hull']);
        const [ax, az] = P(I), near = obs.length && r() < 0.6, o = near ? r.pick(obs) : null;
        const [bx, bz] = near ? [o.x + r.range(-12, 12), o.z + r.range(-12, 12)] : P(I);
        const a = [ax, W.height(ax, az) + r.range(0.3, 20), az, bx, W.height(bx, bz) + r.range(0.3, 4), bz];
        if (qo === 'los') out.push([qo, a, W.los(...a)]);
        else if (qo === 'ray') { const h = W.raycast(...a); out.push([qo, a, h ? [h.t, h.kind === 'terrain' ? -1 : obs.indexOf(h.ob)] : null]); }
        else if (qo === 'cover') { const rr = r.range(3, 25); out.push([qo, [bx, bz, rr], W.coverPoints(bx, bz, rr).map(c => [obs.indexOf(c.ob), c.ob.cover.indexOf(c)])]); }
        else if (qo === 'steer') { const s = [ax, az, bx - ax, bz - az, r.pick([0.6, 2.5]), r.pick([6, 12]), r.pick([0, 0.32])]; out.push([qo, s, W.steer(...s)]); }
        else if (qo === 'normal') out.push([qo, [ax, az, 0.5], W.normal(ax, az, 0.5)]);
        else if (qo === 'score') { const all = W.allCover; if (!all.length) continue; const cp = r.pick(all), s = W.coverScore(cp, a[3], a[4], a[5]); out.push([qo, [obs.indexOf(cp.ob), cp.ob.cover.indexOf(cp), a[3], a[4], a[5]], [s.hidden, s.canFire, s.low, s.facing]]); }
        else if (qo === 'hull') out.push([qo, [ax, az, bx, a[4], bz], W.hullDown(ax, az, bx, a[4], bz)]);
      }
      // the query's obstacles as built (their bases read from the map's height as it was then) and their cover
      rec = { op, a: [I.id], r: out, obs: obs.map(o => [o.y, o.R, o.cover.length, ...o.cover.flatMap(c => [c.x, c.z, c.y, c.h, c.nx, c.nz])]), allCover: W.allCover.length };
    }
    rec.st = state();
    ops.push(rec);
  }
  // finish the bake and hash every grid
  maps.bakeAll();
  const grids = [...maps.maps.values()].map(M => [M.I.id, sha256(leBytes(M.grid)), Array.from(M.grid.filter((_, i) => i % 997 === 0))]);
  cases.push({ name, input: { opts, islands: ISL.map(I => [I.id, I.x, I.z, I.r]) }, output: { ops, grids, st: state() } });
}
script('default', {}, 400);
script('res3pad30', { res: 3, pad: 30 }, 300);
script('res1.5pad20', { res: 1.5, pad: 20 }, 200);
report(writeGolden('war/gwmap.json', { module: 'units/groundwar/gwmap', cases }));
