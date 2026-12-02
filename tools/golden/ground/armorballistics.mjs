#!/usr/bin/env node
// Golden traces for the tracked vehicles' game ballistics and armour: game/js/units/armor/armorballistics.js (fireTable,
// penAt, stepShot, plate, tracePlates, resolveHit, killState) on the M60A3 and M113A2 armour (m60a3.js / m113.js
// definitions + armordamage.js extendArmor). Rust side: native/crates/ngc-ground/src/armor/ballistics.rs, test
// tests/armorballistics_golden.rs.
//
//   node tools/golden/ground/armorballistics.mjs
//
// Fire tables: every row of every round. Flights: shots with wind, stepped. Plates and components of both armours.
// Traces: random rays from outside at random turret angles. Hits: scripts of random hits (every round, ranges, rays at
// every zone, glancing ones) on a fresh armour each, replayed whole (the armour's own seeded dice and the components'
// health carry from hit to hit): the result, every event, the health of every component and the kill state after each.
import { writeGolden, report, sampler } from '../lib.mjs';
import { AB, M60, M113 } from './_support/armor.mjs';
import { game } from '../lib.mjs';

const AD = await game('units/armor/armordamage.js');
const R = sampler(0xab11);
const cases = [];
const ids = Object.keys(AB.ROUNDS);
cases.push({ name: 'fireTable', input: { ids: AB.GUN_ROUNDS.concat(['M80', 'M2AP']) }, output: Object.fromEntries(AB.GUN_ROUNDS.concat(['M80', 'M2AP']).map(id => [id, AB.fireTable(id).rows])) });
{
  const at = [];
  for (const id of AB.GUN_ROUNDS) for (const r of [-5, 0, 1, 49.9, 50, 777, 1500, 2345.6, 4999, 5000, 7000]) at.push({ id, r, out: AB.fireTable(id).at(r) });
  cases.push({ name: 'fireTable.at', input: {}, output: { at } });
}
{
  const pen = []; for (const id of ids) for (const r of [0, 100, 750, 1500, 3000, 6000]) pen.push({ id, r, pen: AB.penAt(id, r) });
  cases.push({ name: 'penAt', input: {}, output: { pen } });
}
{
  const flights = [];
  for (let i = 0; i < 30; i++) {
    const id = R.pick(ids), el = R.range(-0.1, 0.4), az = R.range(-3, 3), dir = [Math.sin(az) * Math.cos(el), Math.sin(el), -Math.cos(az) * Math.cos(el)];
    const wind = R() < 0.5 ? null : [R.range(-10, 10), R.range(-1, 1), R.range(-10, 10)];
    const s = AB.newShot(id, [R.range(-5, 5), R.range(0, 3), R.range(-5, 5)], dir, [R.range(-5, 5), 0, R.range(-5, 5)], R.range(-0.02, 0.02));
    const init = JSON.parse(JSON.stringify({ p: s.p, v: s.v }));
    const pts = []; for (let k = 0; k < 200; k++) { AB.stepShot(s, 1 / 120, wind); if (k % 20 === 19) pts.push({ p: [...s.p], v: [...s.v], t: s.t, dist: s.dist }); }
    flights.push({ id, wind, init, pts });
  }
  cases.push({ name: 'flights', input: {}, output: { flights } });
}
const armours = { m60: () => AB.makeArmor(AD.extendArmor(M60.M60A3_ARMOR, 'm60'), 7), m113: () => AB.makeArmor(AD.extendArmor(M113.M113_ARMOR, 'm113'), 11) };
const plateRow = P => ({ zone: P.zone, frame: P.frame, c: P.c, n: P.n, u: P.u, v: P.v, hu: P.hu, hv: P.hv, t: P.t, soft: !!P.soft, outer: !!P.outer, ext: P.ext ?? null });
const compRow = C => ({ id: C.id, kind: C.kind, frame: C.frame, c: C.c, h: C.h, ext: !!C.ext, hp: C.hp });
for (const [k, mk] of Object.entries(armours)) {
  const A = mk();
  cases.push({ name: `def/${k}`, input: {}, output: { ring: A.RING, plates: A.PLATES.map(plateRow), comps: A.COMPS.map(compRow) } });
  const traces = [];
  for (let i = 0; i < 300; i++) {
    const a = R.range(-Math.PI, Math.PI), e = R.range(-0.6, 0.9), d = [-Math.sin(a) * Math.cos(e), -Math.sin(e), -Math.cos(a) * Math.cos(e)];
    const tgt = [R.range(-1.8, 1.8), R.range(0.3, 3), R.range(-3.5, 3.5)], o = [tgt[0] - d[0] * 10, tgt[1] - d[1] * 10, tgt[2] - d[2] * 10], az = R() < 0.3 ? 0 : R.range(-3, 3);
    const t = AB.tracePlates(A, o, d, { az });
    traces.push({ o, d, az, out: t ? { zone: t.plate.zone, t: t.t, cos: t.cos, p: t.p } : null });
  }
  cases.push({ name: `trace/${k}`, input: {}, output: { traces } });
  for (let run = 0; run < 4; run++) {
    const B = mk(), hits = [];
    for (let i = 0; i < 40; i++) {
      const a = R.range(-Math.PI, Math.PI), e = R.range(-0.5, 0.8), d = [-Math.sin(a) * Math.cos(e), -Math.sin(e), -Math.cos(a) * Math.cos(e)];
      const tgt = [R.range(-1.6, 1.6), R.range(0.4, 2.6), R.range(-3, 3)], o = [tgt[0] - d[0] * 8, tgt[1] - d[1] * 8, tgt[2] - d[2] * 8];
      const round = R.pick(ids), range = R.pick([0, 100, 500, 1500, 3000]), az = run % 2 ? R.range(-3, 3) : 0;
      const r = AB.resolveHit(B, { round, range, o, d }, { az });
      hits.push({ round, range, o, d, az, out: { result: r.result, zone: r.zone ?? null, p: r.p ?? null, angle: r.angle ?? null, eff: r.eff ?? null, pen: r.pen ?? null, events: r.events }, hp: B.COMPS.map(c => c.hp), cookoff: B.cookoff, kill: AB.killState(B) });
    }
    cases.push({ name: `hits/${k}/${run}`, input: { armour: k }, output: { hits } });
  }
}
report(writeGolden('ground/armorballistics.json', { module: 'game/js/units/armor/armorballistics.js', seed: 0xab11, cases }));
