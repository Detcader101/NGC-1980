#!/usr/bin/env node
// Golden traces for SIM MODE's doctrines and research policy: game/js/sim/doctrine.js (BLUE, RED, doctrine, tweak) and
// game/js/sim/policy.js (installResearch). Rust side: native/crates/ngc-war/src/doctrine.rs, policy.rs.
//
//   node tools/golden/war/doctrine.mjs
import { game, sampler, writeGolden, report } from '../lib.mjs';

const D = await game('sim/doctrine.js');
const P = await game('sim/policy.js');
const TT = await game('techtree.js');
const SEED = 19800004;
const r = sampler(SEED);
const cases = [];
const plain = d => JSON.parse(JSON.stringify(d));

cases.push({ name: 'tables', input: {}, output: { blue: Object.entries(D.BLUE).map(([k, d]) => [k, plain(d)]), red: Object.entries(D.RED).map(([k, d]) => [k, plain(d)]) } });
{
  const names = [null, '', 'balanced', 'Rush', 'turtle', 'BOOM', 'air power', 'air_power', 'Air-Power', 'amphibious', 'default', 'blitz', 'fortress', 'Swarm', 'horde', 'dread nought', 'nope', 'DEFAULT-COPY', ' rush '];
  const rows = [];
  for (const side of [1, 2]) for (const n of names) { try { rows.push({ side, name: n, d: plain(D.doctrine(side, n ?? undefined)) }); } catch (e) { rows.push({ side, name: n, err: e.message }); } }
  cases.push({ name: 'doctrine', input: {}, output: { rows } });
}
{
  const rows = [];
  const keys = ['aggression', 'expansion', 'defence', 'reserve', 'risk', 'mix.air', 'mix.ground', 'mix.naval', 'research.spend', 'strikeEvery', 'escorts', 'sky'];
  for (let i = 0; i < 40; i++) {
    const side = 1 + (i % 2), base = D.doctrine(side, r.pick(Object.keys(D.SIDES[side])));
    const o = {}; for (let k = 0; k < r.int(1, 4); k++) o[r.pick(keys)] = +r.range(0, 2.5).toFixed(3);
    if (i % 7 === 0) o.target = r.pick(['near', 'value', 'weak']);
    if (i % 9 === 0) o.carrierForward = true;
    rows.push({ side, base: base.name, o: Object.entries(o), d: plain(D.tweak(base, o)) });
  }
  cases.push({ name: 'tweak', input: {}, output: { rows } });
}
{ // installResearch on trees of every start; then the policy's pick and plan on random stores and situations
  const rows = [];
  for (let i = 0; i < 60; i++) {
    const side = 1 + (i % 2), start = r.pick(['default', 'all', 'max', 'none', 'default']);
    const d = D.tweak(D.doctrine(side, r.pick(Object.keys(D.SIDES[side]))), i % 5 === 0 ? { 'research.spend': r.pick([0, 0.3, 1, 2.2]) } : {});
    const T = TT.createTech(side, { start }), W = { tech: [null, null, null], doctrine: [null, null, null], researchPolicy: [null, null, null] };
    W.tech[side] = T;
    const logs = [];
    P.installResearch(W, side, d, (s, what, extra) => logs.push([s, what, extra]));
    const pol = W.researchPolicy[side], calls = [];
    for (let k = 0; k < 12; k++) {
      if (r() < 0.3 && !T.current) { const a = T.available(); if (a.length) { T.research(r.pick(a)); if (r() < 0.6) T.update(1e6); } }
      const econ = { mat: Math.round(r.range(0, 200)), fuel: Math.round(r.range(0, 60)) }, sit = { time: Math.round(r.range(0, 2000)), foeAir: r.int(0, 3), foeArmour: r.int(0, 1), foeShips: r.int(0, 1) };
      if (r() < 0.3) sit.reserve = Math.round(r.range(0, 50));
      const doc = r() < 0.7 ? W.doctrine[side] : r.pick(['balanced', 'air', 'ground', 'naval', 'econ']);
      calls.push({ econ, sit, doc, done: [...T.done], current: T.current ? T.current.id : null, pick: pol ? pol(T, econ, sit, doc) : null, plan: pol && pol.plan ? pol.plan(T, sit, doc) : null });
    }
    rows.push({ side, start, d: plain(d), order: W.doctrine[side], has: !!pol, calls, logs });
  }
  cases.push({ name: 'policy', input: {}, output: { rows } });
}
report(writeGolden('war/doctrine.json', { module: 'sim/doctrine', seed: SEED, cases }));
