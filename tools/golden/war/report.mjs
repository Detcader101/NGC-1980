#!/usr/bin/env node
// Golden traces for SIM MODE's batch report: tools/sim/report.mjs (aggregate, renderReport, deadBranches, wilson).
// Rust side: native/crates/ngc-war/src/report.rs.
//
//   node tools/golden/war/report.mjs
//
// war/report.json:
//   bench     simreportbench.mjs's own records (a thinned timeout war, an error, a failed worker)
//   batch.*   random batches of run records as the warsim worker writes them (doctrines, tech starts, winners, how the
//             wars end, samples, units built and lost, research, first events, anomalies, the strike wing, failures and
//             errors; sweeps with their values; round robins of two and more doctrines; a dominant doctrine): the
//             summary aggregate() makes, the markdown renderReport() writes (with deadBranches' list as the runner sets
//             it), deadBranches itself
//   wilson    the interval on (k, n, z)
// The records' objects of counts (built, lost) are written as [key, value] pairs in their insertion order (the report
// lists them in that order).
import { game, sampler, writeGolden, report } from '../lib.mjs';
import { aggregate, renderReport, deadBranches, wilson } from '../../sim/report.mjs';

const TT = await game('techtree.js');
const SEED = 19800606;
const r = sampler(SEED);
const pick = a => a[r.int(0, a.length - 1)];
const TECH = TT.TECH.map(n => ({ id: n.id, name: n.name, side: n.side, tier: n.tier }));
const pairs = o => Object.entries(o || {});
const recOut = x => x.failed && !x.samples ? { blue: x.blue, red: x.red, failed: true } : {
  ...x, built: { 1: pairs(x.built[1]), 2: pairs(x.built[2]) }, lost: { 1: pairs(x.lost[1]), 2: pairs(x.lost[2]) },
  sweep: x.sweep ? String(x.sweep.value) : null,
};
const cases = [];
// (NaN, e.g. the mean speed of records without one, is written as the string "NaN": JSON has no NaN)
const nan = v => typeof v === 'number' && Number.isNaN(v) ? 'NaN' : Array.isArray(v) ? v.map(nan) : v && typeof v === 'object' ? Object.fromEntries(Object.entries(v).map(([k, x]) => [k, nan(x)])) : v;
function emit(name, recs, meta, techNever) {
  const S = aggregate(recs, meta);
  const never = deadBranches(recs, meta.base, TT.TECH);
  if (techNever) S.techNever = never;
  cases.push({ name, input: { recs: recs.map(recOut), meta, techNever: !!techNever }, output: { summary: nan({ ...S, meta: { n: S.meta.n, failed: S.meta.failed } }), report: renderReport(S), never } });
}

// ---- simreportbench.mjs's records
{
  const rec = {
    blue: 'BALANCED', red: 'DEFAULT', tech: 'default', etech: 'default', time: 95,
    reason: 'tmax', winner: 2, decisive: false, how: 'timeout',
    leadChanges: 3, comeback: true, decisiveMoments: 2, snowball: 0.8,
    deadMinutes: 1, minutesTotal: 2, longestLull: 1,
    samples: [{ t: 0, own: [15, 1, 1], m1: 90, m2: 90, s1: 10, s2: 10 }, { t: 90, own: [14, 2, 1], m1: 50, m2: 70, s1: 40, s2: 10 }],
    built: { 1: {}, 2: {} }, lost: { 1: {}, 2: {} }, research: { 1: [], 2: [['e.reaper', 70]] },
  };
  const meta = { blues: ['BALANCED'], reds: ['DEFAULT'], base: { tech: 'default', pilot: 'ai' }, tmax: 95, wall: 1, workers: 1, simSec: 95 };
  emit('bench', [rec, { ...rec, reason: 'error' }, { blue: 'BALANCED', red: 'DEFAULT', failed: true, error: 'worker died' }], meta, false);
}

// ---- random batches
const BLUES = ['BALANCED', 'AIRPOWER', 'AMPHIBIOUS', 'TURTLE'], REDS = ['DEFAULT', 'SWARM', 'FORTRESS'];
const ANOM = ['a transport fell through the ground', 'NaN in the fuel store', 'a WASP stuck in a hill', 'a freighter aground', 'a Sea Knight below the sea', 'an escort lost its pilot', 'a shell with no target', 'an island owned by side 3'];
const HOW = ['IRONHOLD TAKEN', 'THE KRAKEN SUNK', 'THE ALBATROSS SUNK', 'ALL ISLANDS HELD'];
const TYPES = { 1: ['drone', 'escort', 'aa', 'strike', 'heli', 'sky'], 2: ['transport', 'gunship', 'shrike', 'reaper', 'freighter', 'battleship'] };
function counts(side, k) { const o = {}; const ts = [...TYPES[side]].sort(() => r() - 0.5).slice(0, r.int(0, k)); for (const t of ts) o[t] = r.int(0, 9); return o; }
function record(blue, red, o) {
  if (r() < o.pFail) return { blue, red, failed: true, error: 'worker died' };
  const time = r() < 0.3 ? o.tmax : Math.round(r.range(60, o.tmax) * 30) / 30, winner = r.int(0, 2), decisive = winner !== 0 && r() < 0.5;
  const samples = []; for (let t = 0; t <= time; t += r() < 0.2 ? 60 : 30) samples.push({ t, own: [r.int(0, 15), r.int(0, 8), r.int(0, 8)], m1: r.range(0, 200), m2: r.range(0, 200), s1: r.range(0, 90), s2: r.range(0, 90) });
  if (r() < 0.1) samples.push({ t: time, own: [10, 3, 3], m1: 5, m2: 6, s1: 7, s2: 8 });
  if (r() < 0.06) samples.length = 0;   // (a record with no samples: at() finds none)
  const res = side => TECH.filter(n => n.side === side || n.side === 0).filter(n => r() < (n.tier ? 0.25 : 0.02)).map(n => [n.id, Math.round(r.range(30, time))]);
  const rec = {
    blue, red, tech: o.tech, etech: o.etech, time, reason: r() < o.pErr ? 'error' : decisive ? 'over' : 'tmax', winner, decisive, how: decisive ? pick(HOW) : 'timeout',
    leadChanges: r() < 0.1 ? undefined : r.int(0, 6), comeback: r() < 0.3, decisiveMoments: r.int(0, 4), snowball: r() < 0.1 ? undefined : r.range(0, 1),
    deadMinutes: r.int(0, 10), minutesTotal: r() < 0.1 ? 0 : r.int(1, 60), longestLull: r.range(0, 9),
    samples, built: { 1: counts(1, 5), 2: counts(2, 5) }, lost: { 1: counts(1, 3), 2: counts(2, 3) }, research: { 1: res(1), 2: res(2) },
    first: r() < 0.1 ? undefined : { shot: r() < 0.2 ? null : r.range(10, 600), loss: r() < 0.3 ? null : r.range(10, 900), capture: r() < 0.3 ? null : r.range(30, 1200) },
    anomalies: r() < 0.3 ? Array.from({ length: r.int(1, 3) }, () => `t ${r.int(1, 999)}: ${pick(ANOM)} near ${r.int(-900, 900)}, ${r.int(-900, 900)}`) : [],
    speed: r.range(1, 30), strike: o.strike ? { sorties: r.int(0, 9), bombs: r.int(0, 30), lost: r.int(0, 3), kills: { aa: r.int(0, 4), building: r.int(0, 5), ship: r.int(0, 2) } } : undefined,
  };
  if (o.sweep) rec.sweep = { key: o.sweep, value: o.value };
  return rec;
}
for (let b = 0; b < 24; b++) {
  const tmax = pick([420, 1200, 2700, 3600]), tech = b === 7 ? 'default' : pick(['default', 'all']), etech = r() < 0.5 ? tech : pick(['default', 'all', undefined]);
  const sweep = b % 6 === 5 ? 'COST.drone' : null;
  const blues = BLUES.slice(0, r.int(1, 3)), reds = REDS.slice(0, r.int(1, 3));
  const o = { tmax, tech, etech, pFail: b % 4 === 3 ? 0.15 : 0, pErr: b % 5 === 4 ? 0.15 : 0, strike: r() < 0.5, sweep };
  const recs = [];
  const values = sweep ? [8, 12, 16.5] : [null];
  const dom = b % 8 === 2;   // a doctrine that wins everything
  for (const value of values) for (const bl of blues) for (const rd of reds) for (let k = 0, n = r.int(1, 4); k < n; k++) {
    const x = record(bl, rd, { ...o, value });
    if (dom && !x.failed && bl === blues[0]) { x.winner = 1; x.decisive = true; x.how = HOW[0]; }
    recs.push(x);
  }
  const meta = { blues, reds, base: { ...(b === 7 ? {} : { tech }), ...(etech !== undefined && etech !== tech ? { etech } : {}), pilot: pick(['ai', 'none']), ...(r() < 0.3 ? { patch: ['COST.aa=9'] } : {}) },
    tmax, wall: r.range(5, 600), workers: r.int(1, 6), simSec: r.range(600, 90000), ...(sweep ? { sweep: { key: sweep, values } } : {}) };
  emit(`batch.${b}`, recs, meta, r() < 0.5);
}
// ---- wilson
const W = [];
for (let i = 0; i < 60; i++) { const n = r.int(0, 40), k = r.int(0, n); W.push({ k, n, z: i % 3 ? 1.96 : r.range(1, 3), w: i % 3 ? wilson(k, n) : null }); }
for (const x of W) if (x.w === null) x.w = wilson(x.k, x.n, x.z);
cases.push({ name: 'wilson', input: {}, output: { wilson: W } });
report(writeGolden('war/report.json', { module: 'tools/sim/report.mjs', seed: SEED, cases }));
