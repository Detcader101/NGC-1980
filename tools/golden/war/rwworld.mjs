#!/usr/bin/env node
// Golden traces for the RUNAWAY ground forces' leaves: game/js/units/runaway/rwworld.js (the world query, the
// sandbox island, bakeHeight) and hit.js (the hit contract, armour). Rust side: native/crates/ngc-war/src/runaway/.
//
//   node tools/golden/war/rwworld.mjs
//
// The sandbox island (seed 1980 and another): its obstacles, trees, cover spots and baked ground; then on it and on a
// synthetic world (flat ground, boxes and cylinders with their own heights, a bin-sharing pair) a script of queries:
// normal, isWater, los, raycast, coverPoints, coverScore, hullDown, steer. hit.js on random hits.
import { writeGolden, report, sampler } from '../lib.mjs';

const RW = await import('../../../game/js/units/runaway/rwworld.js');
const HIT = await import('../../../game/js/units/runaway/hit.js');
const r = sampler(19800012);
const cases = [];

const obSer = (o, obs) => ({ kind: o.kind, x: o.x, z: o.z, hx: o.hx ?? null, hz: o.hz ?? null, r: o.r ?? null, yaw: o.yaw ?? null, h: o.h, y: o.y, R: o.R, mat: o.mat ?? null, seed: o.seed ?? null,
  cover: o.cover.map(c => [c.x, c.z, c.y, c.h, c.nx, c.nz, obs.indexOf(c.ob)]) });
function script(W, name, span, n) {
  const obs = W.obstacles, q = [];
  for (let k = 0; k < n; k++) {
    const op = r.pick(['normal', 'water', 'los', 'los', 'raycast', 'raycast', 'cover', 'score', 'hull', 'steer', 'steer']);
    const P = () => [r.range(-span, span), r.range(-span, span)];
    if (op === 'normal') { const [x, z] = P(), e = r.pick([0.5, 1, 0.25]); q.push({ op, a: [x, z, e], r: W.normal(x, z, e) }); }
    else if (op === 'water') { const [x, z] = P(); q.push({ op, a: [x, z], r: W.isWater(x, z) }); }
    else if (op === 'los' || op === 'raycast') {
      const [ax, az] = P(), near = r() < 0.6 && obs.length, o = near ? r.pick(obs) : null;
      const [bx, bz] = near ? [o.x + r.range(-15, 15), o.z + r.range(-15, 15)] : P();
      const a = [ax, W.height(ax, az) + r.range(0.3, 30), az, bx, W.height(bx, bz) + r.range(0.3, 6), bz];
      if (op === 'los') q.push({ op, a, r: W.los(...a) });
      else { const h = W.raycast(...a); q.push({ op, a, r: h ? [h.t, h.kind === 'terrain' ? -1 : obs.indexOf(h.ob)] : null }); }
    }
    else if (op === 'cover') { const o = obs.length ? r.pick(obs) : { x: 0, z: 0 }, x = o.x + r.range(-20, 20), z = o.z + r.range(-20, 20), rr = r.range(3, 30); q.push({ op, a: [x, z, rr], r: W.coverPoints(x, z, rr).map(c => [obs.indexOf(c.ob), c.ob.cover.indexOf(c)]) }); }
    else if (op === 'score') {
      const all = W.allCover; if (!all.length) continue;
      const cp = r.pick(all), [tx, tz] = [cp.x + r.range(-80, 80), cp.z + r.range(-80, 80)], ty = W.height(tx, tz) + r.range(1, 20);
      const ch = r() < 0.5 ? undefined : r.range(0.6, 1.2), sh = r() < 0.5 ? undefined : r.range(1.5, 2.2);
      const s = W.coverScore(cp, tx, ty, tz, ch, sh);
      q.push({ op, a: [obs.indexOf(cp.ob), cp.ob.cover.indexOf(cp), tx, ty, tz, ch ?? 0.9, sh ?? 1.85], r: [s.hidden, s.canFire, s.low, s.facing] });
    }
    else if (op === 'hull') { const [x, z] = P(), [tx, tz] = P(), ty = W.height(tx, tz) + r.range(1, 10); q.push({ op, a: [x, z, tx, ty, tz, 1.2, 2.4], r: W.hullDown(x, z, tx, ty, tz) }); }
    else if (op === 'steer') {
      const o = obs.length && r() < 0.7 ? r.pick(obs) : null, x = o ? o.x + r.range(-10, 10) : r.range(-span, span), z = o ? o.z + r.range(-10, 10) : r.range(-span, span);
      const a = [x, z, r.range(-1, 1), r.range(-1, 1), r.pick([0.6, 1.5, 3]), r.pick([6, 10, 18]), r.pick([0, 0, 0.3, 0.6])];
      q.push({ op, a, r: W.steer(...a) });
    }
  }
  cases.push({ name, input: {}, output: { obstacles: obs.map(o => obSer(o, obs)), queries: q } });
}
// 1. the sandbox island
for (const seed of [1980, 7]) {
  const I = RW.sandboxIsland(seed), W = RW.makeWorldQuery(I);
  const pts = []; for (let k = 0; k < 600; k++) { const x = r.range(-300, 300), z = r.range(-300, 300); pts.push([x, z, I.heightExact(x, z), I.height(x, z), I.water(x, z)]); }
  cases.push({ name: `island${seed}.ground`, input: { seed }, output: { trees: I.trees.map(t => [t.x, t.z, t.h, t.r]), pts, R: I.R, spawn: I.spawn } });
  script(W, `island${seed}.query`, 230, 700);
}
// 2. a synthetic world: flat ground at 2 m, boxes and cylinders with their own heights, a pair in one bin, water past x 150
{
  const H = (x, z) => x > 150 ? -1 : 2 + (x > 60 ? (x - 60) * 0.05 : 0);
  const obs = [{ kind: 'box', x: 0, z: 0, hx: 4, hz: 1, yaw: 0.4, h: 3 }, { kind: 'box', x: 20, z: 5, hx: 0.3, hz: 6, yaw: -1.1, h: 1.2, y: 1.5 },
    { kind: 'cyl', x: -15, z: 10, r: 2, h: 2.5 }, { kind: 'cyl', x: -14, z: 11, r: 0.8, h: 4, y: 0 }, { kind: 'box', x: 40, z: -30, hx: 8, hz: 8, yaw: 0, h: 6 },
    { kind: 'cyl', x: 70, z: 20, r: 3, h: 1 }, { kind: 'box', x: 140, z: 0, hx: 3, hz: 2, yaw: 2, h: 2 }];
  for (let k = 0; k < 30; k++) obs.push(r() < 0.5 ? { kind: 'box', x: r.range(-120, 120), z: r.range(-120, 120), hx: r.range(0.3, 6), hz: r.range(0.3, 6), yaw: r.range(-3, 3), h: r.range(0.5, 4) } : { kind: 'cyl', x: r.range(-120, 120), z: r.range(-120, 120), r: r.range(0.4, 4), h: r.range(0.5, 5) });
  const W = RW.makeWorldQuery({ height: H, obstacles: obs });
  script(W, 'synthetic.query', 160, 900);
  const W2 = RW.makeWorldQuery({ height: H, water: (x, z) => z > 50, obstacles: [] });
  script(W2, 'empty.query', 160, 200);
}
// 3. hit.js
{
  const types = ['ball', 'ap', 'heat', 'frag', 'blast', 'coil', undefined];
  const rows = [];
  for (let k = 0; k < 400; k++) {
    const o = {};
    if (r() < 0.8) o.calibre = r.pick([0, 4, 5.56, 7.62, 12.7, 30, 66, 120]);
    if (r() < 0.8) o.mass = r.range(0, 5);
    if (r() < 0.5) o.velocity = r.pick([0, r.range(100, 2000)]);
    if (r() < 0.2) o.energy = r.range(0, 1e5);
    if (r() < 0.4) o.direction = [r.range(-1, 1), r.range(-1, 1), r.range(-1, 1)];
    if (r() < 0.4) o.vel = [r.range(-900, 900), r.range(-200, 200), r.range(-900, 900)];
    if (r() < 0.3) o.pen = r.range(0, 700);
    if (r() < 0.2) o.impulse = r.range(0, 100);
    if (r() < 0.3) o.part = r.pick(HIT.PARTS);
    if (r() < 0.3) o.point = [r.range(-5, 5), r.range(0, 3), r.range(-5, 5)];
    const t = r.pick(types); if (t) o.type = t;
    if (r() < 0.3) o.side = r.pick([1, 2]);
    const h = HIT.normalizeHit(o), armour = r.pick([0, 3, 10, 40, 120, 400, -1]), normal = r() < 0.5 ? null : (() => { const v = [r.range(-1, 1), r.range(-1, 1), r.range(-1, 1)], l = Math.hypot(...v) || 1; return { x: v[0] / l, y: v[1] / l, z: v[2] / l }; })();
    const md = HIT.machineDamage(h, armour, normal), hpj = r() < 0.5 ? undefined : r.range(0.001, 0.05), md2 = hpj ? HIT.machineDamage(h, armour, normal, hpj) : null;
    rows.push({ o, h: { ...h, direction: [h.direction.x, h.direction.y, h.direction.z], point: h.point ? [h.point.x, h.point.y, h.point.z] : null }, armour, normal: normal ? [normal.x, normal.y, normal.z] : null,
      at: HIT.armourTest(h, armour, normal), md, hpj: hpj ?? null, md2 });
  }
  const parts = []; for (let k = 0; k < 300; k++) { const hg = r.range(-0.2, 2.4), lat = r.range(-0.6, 0.6), H = r() < 0.5 ? undefined : r.range(1.2, 3); parts.push([hg, lat, H ?? 2, HIT.resolvePart(hg, lat, H)]); }
  const ammo = Object.keys(HIT.AMMO).map(id => { const h = HIT.hitFromAmmo(id, r() < 0.5 ? {} : { vel: [r.range(-900, 900), 0, r.range(-900, 900)], side: 2 }); return { id, h: { ...h, direction: [h.direction.x, h.direction.y, h.direction.z] } }; });
  cases.push({ name: 'hit', input: {}, output: { rows, parts, ammo } });
}
report(writeGolden('war/rwworld.json', { module: 'units/runaway/rwworld+hit', cases }));
