#!/usr/bin/env node
// Golden traces for the seized MBTs on trackfm: game/js/units/groundwar/mbttrack.js (TRACK_PARAMS: the M60A3's spec
// re-dimensioned for the M1A2 SEPv3 and the T-90M, hullShape, levelPreload; roadRoute / routeTarget on road graphs).
// Rust side: native/crates/ngc-war/src/groundwar/mbttrack.rs. (The drive adapter is checked by groundwarbench's
// section 2 in closed loop: tests/groundwarbench.rs.)
//
//   node tools/golden/war/mbttrack.mjs
//
// Every field of the two parameter sets that mbttrack.js sets or derives (the rest is the M60A3's, already at parity
// in ngc-ground); road routes on the bench's T junction and on random graphs (straight and bent roads, junctions at
// road ends and along roads, nodes, options), with routeTarget walked along each route.
import { writeGolden, report, sampler } from '../lib.mjs';
const { TRACK_PARAMS, roadRoute, routeTarget } = await import('../../../game/js/units/groundwar/mbttrack.js');
const r = sampler(19800020);

const spec = P => ({
  MASS: P.MASS, CG: P.CG, I: P.I, FUEL_L: P.FUEL_L, AERO_CDA: P.AERO_CDA,
  TRACK: { GAUGE: P.TRACK.GAUGE, WIDTH: P.TRACK.WIDTH, PITCH: P.TRACK.PITCH, SHOES: P.TRACK.SHOES, THICK: P.TRACK.THICK, WHEEL_R: P.TRACK.WHEEL_R, CONTACT: P.TRACK.CONTACT,
    WHEELS: P.TRACK.WHEELS, FRONT: [P.TRACK.FRONT.z, P.TRACK.FRONT.y, P.TRACK.FRONT.r], REAR: [P.TRACK.REAR.z, P.TRACK.REAR.y, P.TRACK.REAR.r], SPROCKET_R: P.TRACK.SPROCKET_R, J_SPROCKET: P.TRACK.J_SPROCKET },
  SUSP: { K: [].concat(P.SUSP.K), C: P.SUSP.C, LOADF: P.SUSP.LOADF, REBOUND: P.SUSP.REBOUND, BUMP: P.SUSP.BUMP },
  ENGINE: P.ENGINE, CONV: P.CONV,
  TRANS: { ranges: Object.entries(P.TRANS.ranges).map(([k, v]) => [k, v.ratio ?? null, v.auto ?? null]), AUTO: P.TRANS.AUTO, UP_RPM: P.TRANS.UP_RPM, DOWN_RPM: P.TRANS.DOWN_RPM, FINAL: P.TRANS.FINAL,
    LOCKUP: P.TRANS.LOCKUP, J_TURBINE: P.TRANS.J_TURBINE, TURB_DRAG: P.TRANS.TURB_DRAG, CLUTCH_CAP: P.TRANS.CLUTCH_CAP, SHIFT_T: P.TRANS.SHIFT_T, BRAKE: P.TRANS.BRAKE,
    STEER: [P.TRANS.STEER.REF === 'input', P.TRANS.STEER.K, P.TRANS.STEER.PIVOT, P.TRANS.STEER.CAP] },
  HULL: { CLEAR: P.HULL.CLEAR, K: P.HULL.K, C: P.HULL.C, INTAKE_Y: P.HULL.INTAKE_Y, INTAKE_Z: P.HULL.INTAKE_Z, DECK_Y: P.HULL.DECK_Y, DECK_Z: P.HULL.DECK_Z,
    PROBES: P.HULL.PROBES.map(p => [p.name, ...p.p, ...p.n, p.mu ?? null, p.k ?? null, p.c ?? null]), COLS: P.HULL.COLS.map(c => [c.x, c.z, c.ax, c.az, c.y0, c.y1]) },
  SWIMS: P.WATER.SWIMS,
});
const cases = [{ name: 'specs', input: {}, output: { m1a2: spec(TRACK_PARAMS.m1a2), t90m: spec(TRACK_PARAMS.t90m) } }];

const mk = (id, pts) => { const xs = pts.map(p => p[0]), zs = pts.map(p => p[1]), s = [0]; for (let i = 1; i < pts.length; i++) s.push(s[i - 1] + Math.hypot(xs[i] - xs[i - 1], zs[i] - zs[i - 1])); return { id, xs, zs, s, len: s[s.length - 1], junctions: [] }; };
const gser = g => ({ roads: g.roads.map(R => ({ id: R.id, xs: R.xs, zs: R.zs, s: R.s, len: R.len, junctions: R.junctions.map(j => [j.s, j.road, !!j.end]) })), nodes: (g.nodes || []).map(n => n.roads.map(q => [q.road, !!q.end])) });
function routes(name, g, n) {
  const out = [];
  for (let k = 0; k < n; k++) {
    const near = () => { if (r() < 0.2) return [r.range(-300, 300), r.range(-300, 300)]; const R = r.pick(g.roads), i = r.int(0, R.xs.length - 1); return [R.xs[i] + r.range(-50, 50), R.zs[i] + r.range(-50, 50)]; };
    const [x0, z0] = near(), [x1, z1] = near();
    const o = r() < 0.5 ? {} : { maxOff: r.pick([40, 70, 120]), step: r.pick([5, 8, 13]), onlyIfShorter: r() < 0.5, detour: r.pick([1.2, 1.6, 2.5]) };
    const route = roadRoute(g, x0, z0, x1, z1, o);
    const walk = [];
    if (route) { const st = { i: 0 }; for (let j = 0; j < 12; j++) { const qx = x0 + (x1 - x0) * j / 11 + r.range(-5, 5), qz = z0 + (z1 - z0) * j / 11 + r.range(-5, 5), look = r.pick([8, 12, 20]), t = routeTarget(route, st, qx, qz, look); walk.push([qx, qz, look, st.i, ...t]); } }
    out.push({ a: [x0, z0, x1, z1], o, route, walk });
  }
  cases.push({ name, input: gser(g), output: { routes: out } });
}
// the bench's T junction
{
  const r1 = mk(1, Array.from({ length: 21 }, (_, i) => [-200 + i * 20, 0])), r2 = mk(2, Array.from({ length: 11 }, (_, i) => [0, -i * 20]));
  r1.junctions.push({ s: 200, road: 2, end: 0 });
  const g = { roads: [r1, r2], nodes: [] };
  const bench = [roadRoute(g, -190, 15, 10, -195), roadRoute(g, -190, 300, 10, -195)];
  cases.push({ name: 'bench', input: gser(g), output: { routes: bench } });
  routes('tjunction', g, 60);
}
// random graphs: bent roads, junctions along roads and at ends, nodes joining road ends
for (let gi = 0; gi < 4; gi++) {
  const roads = [];
  const nR = 3 + gi * 2;
  for (let k = 0; k < nR; k++) {
    let x = r.range(-250, 250), z = r.range(-250, 250), a = r.range(0, 6.28); const pts = [[x, z]];
    for (let i = 0; i < r.int(3, 14); i++) { a += r.range(-0.5, 0.5); const L = r.range(8, 40); x += Math.cos(a) * L; z += Math.sin(a) * L; pts.push([x, z]); }
    roads.push(mk(10 + k, pts));
  }
  for (let k = 0; k < nR; k++) for (let j = 0; j < r.int(0, 2); j++) { const R = roads[k], O = r.pick(roads); if (O === R) continue; R.junctions.push({ s: r.range(0, R.len), road: O.id, end: r() < 0.5 ? 1 : 0 }); }
  if (r() < 0.3) roads[0].junctions.push({ s: 5, road: 999, end: 0 });   // a junction to a road the graph lacks
  const nodes = []; for (let k = 0; k < gi + 1; k++) nodes.push({ roads: Array.from({ length: r.int(2, 3) }, () => ({ road: r.pick(roads).id, end: r() < 0.5 })) });
  routes(`graph${gi}`, { roads, nodes }, 50);
}
report(writeGolden('war/mbttrack.json', { module: 'units/groundwar/mbttrack', cases }));
