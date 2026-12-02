#!/usr/bin/env node
// Golden traces for the TECH TREE: game/js/techtree.js (pure, no dice). Rust side: native/crates/ngc-war/src/techtree.rs.
//
//   node tools/golden/war/techtree.mjs
//
// war/techtree.json:
//   tables   TECH, GATES, MODS, DOCTRINES as the JS has them (the Rust tables are generated from the JS: this checks it)
//   script.* random operation scripts on trees of both sides and every kind of start: research / cancel / update /
//            canResearch / available / allows / gateMsg / needFor / mod / unlocked / aiResearchPlan / aiPickResearch /
//            snapshot / restore / reset, the tree's whole state after every operation
//   query    techStartFromQuery on URL strings
import { game, sampler, writeGolden, report } from '../lib.mjs';

const TT = await game('techtree.js');
const SEED = 19800002;
const r = sampler(SEED);
const cases = [];

cases.push({ name: 'tables', input: {}, output: {
  tech: TT.TECH.map(n => ({ id: n.id, side: n.side, tier: n.tier, name: n.name, mat: n.cost.mat, fuel: n.cost.fuel ?? null, time: n.time, requires: n.requires,
    units: n.unlocks.units || [], abilities: n.unlocks.abilities || [], mods: Object.entries(n.unlocks.mods || {}), desc: n.desc })),
  gates: Object.entries(TT.GATES).map(([k, g]) => [k, g.side, g.where]), mods: Object.entries(TT.MODS),
  doctrines: [1, 2].flatMap(s => Object.entries(TT.DOCTRINES[s]).map(([k, L]) => [s, k, L])),
} });

const KEYS = [...Object.keys(TT.GATES), 'no-such-thing'];
const MODK = [...Object.keys(TT.MODS), 'nope'];
const IDS = [...TT.TECH.map(n => n.id), 'bogus'];
const DOCS = ['balanced', 'air', 'ground', 'naval', 'econ', 'nope'];
const state = T => ({ done: [...T.done], current: T.current ? { ...T.current } : null, mode: T.mode, clock: T.clock, progress: T.progress, remaining: T.remaining, log: T.log.length, last: T.log.length ? T.log[T.log.length - 1] : null });
const econ = () => r() < 0.15 ? null : { mat: Math.round(r.range(0, 260)), fuel: r() < 0.5 ? 0 : Math.round(r.range(0, 80)) };
const sit = () => { const s = {}; if (r() < 0.5) s.reserve = Math.round(r.range(0, 60)); if (r() < 0.5) s.foeAir = r.int(0, 3); if (r() < 0.4) s.foeArmour = r.int(0, 2); if (r() < 0.4) s.foeShips = r.int(0, 1); s.time = Math.round(r.range(0, 3600)); return s; };
const res = v => v === true ? true : v;
const starts = ['default', 'all', 'max', 'none', 'list'];
for (let k = 0; k < 40; k++) {
  const side = k % 2 ? 2 : 1, sk = starts[Math.floor(k / 2) % starts.length];
  const start = sk === 'list' ? IDS.filter(() => r() < 0.3) : sk;
  const T = TT.createTech(side, { start });
  const steps = [];
  const snaps = [];
  for (let i = 0; i < 120; i++) {
    const p = r(); let op, out;
    if (p < 0.18) { const id = r() < 0.7 ? r.pick(T.nodes).id : r.pick(IDS), e = econ(); op = { op: 'research', id, econ: e && { ...e } }; out = { r: res(T.research(id, e || undefined)), econ: e }; }
    else if (p < 0.24) { const e = econ(); op = { op: 'cancel', econ: e && { ...e } }; out = { r: res(T.cancel(e || undefined)), econ: e }; }
    else if (p < 0.44) { const dt = r() < 0.2 ? r.range(20, 200) : r.range(0, 12); op = { op: 'update', dt }; out = { r: T.update(dt) }; }
    else if (p < 0.52) { const id = r.pick(IDS), e = econ(); op = { op: 'can', id, econ: e }; out = { r: res(T.canResearch(id, e || undefined)) }; }
    else if (p < 0.56) { const e = econ(); op = { op: 'available', econ: e }; out = { r: T.available(e || undefined) }; }
    else if (p < 0.62) { const key = r.pick(KEYS); op = { op: 'gate', key }; const n = T.needFor(key); out = { allows: T.allows(key), unit: TT.unitAllowed(T, key), msg: TT.gateMsg(T, key), need: n ? n.id : null }; }
    else if (p < 0.68) { const key = r.pick(MODK); op = { op: 'mod', key }; out = { r: T.mod(key) }; }
    else if (p < 0.71) { op = { op: 'unlocked' }; out = { units: [...T.unlocked('units')], abilities: [...T.unlocked('abilities')] }; }
    else if (p < 0.83) { const e = { mat: Math.round(r.range(0, 260)), fuel: Math.round(r.range(0, 80)) }, s = sit(), d = r.pick(DOCS); op = { op: 'plan', econ: e, sit: s, doctrine: d }; out = { plan: TT.aiResearchPlan(T, s, d), pick: TT.aiPickResearch(T, e, s, d) }; }
    else if (p < 0.90) { op = { op: 'snapshot' }; const sn = JSON.parse(JSON.stringify(T.snapshot())); snaps.push(sn); out = { r: sn }; }
    else if (p < 0.95 && snaps.length) { const j = r.int(0, snaps.length - 1); op = { op: 'restore', snap: j }; T.restore(snaps[j]); out = {}; }
    else if (p < 0.97) { const st = r() < 0.5 ? undefined : r.pick(['default', 'all', 'max', 'none']); op = { op: 'reset', start: st ?? null }; T.reset(st); out = {}; }
    else { const k2 = r.int(0, 6); op = { op: 'state' }; out = { k2 }; }
    steps.push({ ...op, out, state: state(T) });
  }
  cases.push({ name: `script.${k}`, input: { side, start }, output: { steps } });
}
{
  const qs = ['', '?debug&kb', '?debug', '?tech=all', '?debug&tech=max', '?tech=none', '?tech=default', '?tech=all&etech=default', '?etech=max', '?tech=p.cap,p.mbt,xx', '?tech=e.reaper, e.mbt ,,p.cap', '?etech=e.shrike&tech=all', '?tech=', '?debug&etech='];
  const out = [];
  for (const q of qs) for (const side of [1, 2]) { const p = new URLSearchParams(q); out.push({ q, side, params: [...p.entries()], r: TT.techStartFromQuery(p, side) }); }
  out.push({ q: null, side: 1, params: null, r: TT.techStartFromQuery(null, 1) });
  cases.push({ name: 'query', input: {}, output: { rows: out } });
}
report(writeGolden('war/techtree.json', { module: 'techtree', seed: SEED, cases }));
