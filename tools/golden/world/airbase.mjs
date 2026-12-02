#!/usr/bin/env node
// Golden traces for the friendly air base outside the zone (game/js/world/airbase.js planAirbase / makeLayout) and the
// natural ground with it flattened in (game/js/world.js rawH). Rust side: native/crates/ngc-world/src/airbase.rs.
//
//   node tools/golden/world/airbase.mjs
//
// world/airbase.json: the chosen site (AIRBASE), the layout's tables, its queries (H, keep, toW / toL, yawOf, spot,
// onPavement, onRunway, hitBuilding) at seeded points round the field, a second plan for the other side of the zone
// (home in the +x / -z corner) and a layout for a fixed site, and rawH across the zone edge, the sea band and the field.
import { game, sampler, writeGolden, report } from '../lib.mjs';

const W = await game('world.js');
const AB = await game('world/airbase.js');
const SEED = 19800110;
const r = sampler(SEED);
const A = W.AIRBASE;

const siteOf = L => ({ x: L.x, z: L.z, ax: L.ax, az: L.az, nx: L.nx, nz: L.nz, E: L.E, yaw: L.yaw, name: L.name, label: L.label,
  score: L.site.score ?? 0, edge: L.site.edge ?? '', perp: L.site.perp ?? false, d: L.site.d ?? 0, t: L.site.t ?? 0,
  endObst: L.site.endObst ?? [0, 0], paved: L.paved.map(p => p.slice(1)), pavedKind: L.paved.map(p => p[0]),
  connectors: L.connectors, ends: L.ends.map(e => [e.dir, e.u, e.num, e.obst]) });

function queries(L, tag) {
  const F = AB.AB.FLAT, pts = [];
  for (let i = 0; i < 1500; i++) pts.push(L.toW(r.range(-F.u - F.blend - 300, F.u + F.blend + 300), r.range(F.v0 - F.blend - 300, F.v1 + F.blend + 300)));
  for (const [, u0, u1, v0, v1] of L.paved) { pts.push(L.toW(u0, v0)); pts.push(L.toW(u1, v1)); pts.push(L.toW((u0 + u1) / 2, (v0 + v1) / 2)); }
  for (const b of AB.AB_BUILDINGS) for (let k = 0; k < 8; k++) pts.push(L.toW(b.u + r.range(-b.w * 0.7, b.w * 0.7), b.v + r.range(-b.d * 0.7, b.d * 0.7)));
  for (const [tu, tv, tr] of AB.AB_TANKS) for (let k = 0; k < 4; k++) pts.push(L.toW(tu + r.range(-tr * 1.3, tr * 1.3), tv + r.range(-tr * 1.3, tr * 1.3)));
  const hs = pts.map(() => r.range(-20, 200)), ms = pts.map(() => r.pick([0, 0, 25, 40, 150, 200, 320])), rs = pts.map(() => r.pick([0, 0, 1, 3]));
  const loc = pts.map(([x, z]) => L.toL(x, z));
  const back = loc.map(([u, v]) => L.toW(u, v));
  const dirs = pts.map(() => [r.range(-1, 1), r.range(-1, 1)]);
  const slots = Object.keys(AB.AB_SLOTS).flatMap(k => ['park', 'ramp'].map(w => { const s = L.spot(k, w); return [k, w, s.x, s.z, s.y, s.yaw]; }));
  return {
    name: `queries/${tag}`, input: { xz: pts, h: hs, m: ms, r: rs, dir: dirs },
    output: {
      H: pts.map(([x, z], i) => L.H(x, z, hs[i])), keep: pts.map(([x, z], i) => L.keep(x, z, ms[i]) ? 1 : 0),
      toL: loc, toW: back, yawOf: dirs.map(([du, dv]) => L.yawOf(du, dv)),
      onPavement: pts.map(([x, z], i) => L.onPavement(x, z, rs[i]) ?? ''), onRunway: pts.map(([x, z], i) => L.onRunway(x, z, rs[i]) ? 1 : 0),
      hitBuilding: pts.map(([x, z], i) => { const b = L.hitBuilding(x, z, rs[i]); return b ? b.id : ''; }),
      spot: slots.map(s => s.slice(2)), spotKey: slots.map(s => s[0] + '/' + s[1]),
    },
  };
}

const cases = [];
cases.push({ name: 'AIRBASE', input: { BOUND: W.BOUND, home: [-1500, 1500], name: 'WESTGATE AFB' }, output: siteOf(A) });
cases.push(queries(A, 'AIRBASE'));
{ // the same search for an HQ in the other corner (both edges, the other signs)
  const L = AB.planAirbase({ natH: W.wildH, BOUND: W.BOUND, home: { x: 1690, z: -1450 }, name: 'EASTGATE' });
  cases.push({ name: 'plan/east', input: { BOUND: W.BOUND, home: [1690, -1450], name: 'EASTGATE' }, output: siteOf(L) });
  cases.push(queries(L, 'east'));
}
{ // a fixed site without a search (makeLayout as the tests use it): rotated 30 degrees, no endObst
  const a = 0.5235987755982988, s = { x: 4321.5, z: -7654.25, ax: Math.cos(a), az: Math.sin(a), nx: -Math.sin(a), nz: Math.cos(a), E: 17, name: 'FIXED' };
  const L = AB.makeLayout(s);
  cases.push({ name: 'layout/fixed', input: s, output: siteOf(L) });
  cases.push(queries(L, 'fixed'));
}
{ // rawH: the zone grid inside ZONE_E - 5, the wild land with the field flattened in outside
  const pts = [];
  for (let i = 0; i < 1500; i++) pts.push([r.range(-12000, 12000), r.range(-12000, 12000)]);
  for (let i = 0; i < 1000; i++) pts.push(A.toW(r.range(-3500, 3500), r.range(-800, 1300)));
  for (let i = 0; i < 300; i++) { const e = 2720 - 5 + r.range(-3, 3); pts.push(r() < 0.5 ? [e * (r() < 0.5 ? 1 : -1), r.range(-e, e)] : [r.range(-e, e), e * (r() < 0.5 ? 1 : -1)]); }
  pts.push([2715, 0], [2714.999999, 0], [-2715, 2715], [0, -2715.000001]);
  cases.push({ name: 'rawH', input: { xz: pts }, output: { v: pts.map(([x, z]) => W.rawH(x, z)) } });
}
cases.push({ name: 'AB', input: {}, output: { ...Object.fromEntries(Object.entries(AB.AB).filter(([, v]) => typeof v === 'number')), FENCE: AB.AB.FENCE, FLAT: AB.AB.FLAT } });

report(writeGolden('world/airbase.json', { module: 'world/airbase', seed: SEED, cases }));
