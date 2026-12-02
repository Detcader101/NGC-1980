#!/usr/bin/env node
// Golden traces for the war's own rules: game/js/war.js (updateEconomy, updateCapture, pickExpansion, research,
// visionSources, aliveAA, spendable, launchPoint, nearestLaunch). Rust side: native/crates/ngc-war/src/war.rs.
//
//   node tools/golden/war/war.mjs
//
// States come from real headless wars (tools/sim/headless.mjs: SIM MODE, both CPU commanders, every subsystem); at
// probe steps the exporter records the war's state, calls one of war.js's own functions on it, and records what it
// returned and the state after: the Rust test feeds the state in and compares one call (never a free run).
// war.js keeps these functions inside createWar; a loader patch here exposes them as W.__int (the oracle file is not
// changed). The ground war's GW.presence and the dice cursor are recorded with each state.
import { register } from 'node:module';
import { writeGolden, report, sampler } from '../lib.mjs';

register('data:text/javascript,' + encodeURIComponent(`
export async function load(u, c, n) {
  const r = await n(u, c); if (!u.endsWith('/game/js/war.js')) return r;
  const src = typeof r.source === 'string' ? r.source : new TextDecoder().decode(r.source);
  const key = 'W.sim = { makeAir, buildAA, makeShip, launchPoint, nearestLaunch, end, COST };';
  if (!src.includes(key)) throw new Error('war.mjs exporter: war.js patch point not found');
  const out = src.replace(key, key + ' W.__int = { updateEconomy, updateCapture, pickExpansion, research, launchPoint, nearestLaunch };');
  return { ...r, source: out, shortCircuit: true };
}`));

const { runWar } = await import('../../sim/headless.mjs');
const SEED = 19800006;
const r = sampler(SEED);

// ---- the state, as plain JSON (object identity -> ids)
let ids = new WeakMap(), nextId = 1;
const id = o => { if (!o || typeof o !== 'object') return null; if (!ids.has(o)) ids.set(o, nextId++); return ids.get(o); };
const v3 = p => p ? [p.x, p.y, p.z] : null;
const num = v => (typeof v === 'number' && Number.isFinite(v)) ? v : null;
function tgt(W, t) {
  if (t === undefined || t === null) return null;
  if (t === 'player') return { player: true };
  const ii = W.islands.indexOf(t); if (ii >= 0) return { isl: ii };
  if (t.I && t.kind) return { isl: W.islands.indexOf(t.I), struct: t.I.structs.indexOf(t) };
  return { unit: id(t) };
}
function state(W, GW) {
  return {
    time: W.time, econT: W.econT, thinkT: W.thinkT, raidT: W.raidT, transT: W.transT ?? null, freightT: W.freightT ?? null, over: W.over,
    P: { mat: W.P.mat, fuel: W.P.fuel, fuelMax: W.P.fuelMax ?? null }, E: { mat: W.E.mat, fuel: W.E.fuel, bship: W.E.bship },
    researchHold: [...W.researchHold], doctrine: W.doctrine,
    tech: [1, 2].map(s => { const T = W.tech[s]; return T ? { mode: T.mode, done: [...T.done], current: T.current ? { ...T.current } : null, clock: T.clock } : null; }),
    policy: [1, 2].map(s => { const p = W.researchPolicy[s]; return !p ? null : p.plan && !p.name ? 'doctrine' : 'default'; }),
    islands: W.islands.map(I => ({ name: I.name, kind: I.kind, owner: I.owner, owner0: I.owner0, cave: !!I.cave, x: I.x, z: I.z, r: I.r,
      pad: { x: I.pad.x, z: I.pad.z, h: I.pad.h, r: I.pad.r }, cap: I.cap ? { ...I.cap } : null, capBlocked: I.capBlocked ?? null, seen: I.seen,
      lastHit: num(I.lastHit), lostT: num(I.lostT), stock: I.stock ?? 0, yard: I.yard ? I.structs.indexOf(I.yard) : null,
      presence: [GW.presence(I, 1), GW.presence(I, 2)],
      structs: I.structs.map(s => ({ kind: s.kind, side: s.side, x: s.x, y: s.y, z: s.z, hp: s.hp, max: s.max, dead: !!s.dead, r: s.r, h: s.h, rebuild: s.rebuild ?? 0, building: s.building ?? 0, sam: s.sam ?? null })) })),
    units: W.units.map(u => ({ id: id(u), type: u.type, side: u.side, p: v3(u.p), v: v3(u.v), hp: u.hp, hpMax: u.hpMax, dead: !!u.dead, dying: !!u.dying, gone: !!u.gone,
      landed: !!u.landed, target: tgt(W, u.target), capTime: u.capTime ?? null, dims: !!u.dims, sinking: u.sinking ?? null, lastHit: num(u.lastHit), noHit: !!u.noHit, ext: !!u.ext,
      from: u.from ? W.islands.indexOf(u.from) : null })),
    carrier: id(W.carrier), enemyCarrier: id(W.enemyCarrier), battleship: id(W.battleship), dice: R.calls(),
  };
}
const R = { calls: () => 0 };

const cases = [];
const PLS = W => [
  { alive: false, inCave: false, landed: false, pos: { x: 0, y: -1000, z: 0 }, kind: 'none' },
  ...[0, 1, 2].map(() => { const I = r.pick(W.islands), on = r() < 0.6; return { alive: true, inCave: r() < 0.1, landed: on, kind: r.pick(['heli', 'foot', 'jet']), capTime: r() < 0.3 ? r.range(3, 8) : undefined,
    pos: { x: I.pad.x + (on ? r.range(-6, 6) : r.range(-300, 300)), y: I.pad.h + 2, z: I.pad.z + (on ? r.range(-6, 6) : r.range(-300, 300)) }, sight: r() < 0.3 ? r.range(100, 300) : undefined,
    sources: r() < 0.3 ? [{ x: r.range(-2000, 2000), z: r.range(-2000, 2000), r: r.range(50, 400) }] : undefined, detect: 1 }; }),
];
const plOut = pl => ({ ...pl, pos: [pl.pos.x, pl.pos.y, pl.pos.z] });

for (const cfg of [{ seed: 4, tech: 'all', tmax: 900 }, { seed: 11, tech: 'default', tmax: 900 }]) {
  ids = new WeakMap(); nextId = 1;
  let step = 0;
  const probes = [];
  await runWar({ ...cfg, blue: 'BALANCED', red: 'DEFAULT', pilot: 'ai', hook({ W }) {
    const calls0 = (() => { let n = 0; const g = Math.random; Math.random = () => { n++; return g(); }; return () => n; })();
    R.calls = calls0;
    const I = W.__int;
    cfg.onStepFn = W2 => {
      step++;
      if (step % 450 !== 0) return;
      const GW = W.ground;
      // 1. the economy, one tick (dt 1: always a tick)
      { const before = state(W, GW); I.updateEconomy(1); probes.push({ fn: 'economy', dt: 1, before, after: state(W, GW) }); }
      // 2. where the enemy expands next (no change to the war)
      { const before = state(W, GW), from = [null, ...[0, 1].map(() => [r.range(-2500, 2500), r.range(-2500, 2500)])];
        probes.push({ fn: 'pickExpansion', before, rows: from.map(f => { const b = f ? I.pickExpansion(f[0], f[1]) : I.pickExpansion(); return { from: f, isl: b ? W.islands.indexOf(b) : null }; }) }); }
      // 3. what we can see (no change)
      { const before = state(W, GW), pls = PLS(W);
        probes.push({ fn: 'vision', before, rows: pls.map(pl => ({ pl: plOut(pl), out: W.visionSources(pl) })) }); }
      // 4. launch points (no change)
      { const before = state(W, GW), q = [0, 1, 2].map(() => [r.range(-2500, 2500), r.range(-2500, 2500)]);
        probes.push({ fn: 'launch', before, lp: [I.launchPoint(1), I.launchPoint(2)], near: q.map(([x, z]) => ({ x, z, out: I.nearestLaunch(x, z) })),
          aliveAA: W.islands.map(J => [W.aliveAA(J), W.aliveAA(J, 1), W.aliveAA(J, 2)]), spendable: [W.spendable(1), W.spendable(2)] }); }
      // 5. research, both sides (pays, starts a programme, holds a budget)
      for (const side of [2, 1]) { const pl = r.pick(PLS(W)), before = state(W, GW); I.research(side, pl); probes.push({ fn: 'research', side, pl: plOut(pl), before, after: state(W, GW) }); }
      // 6. capture (a pad held by our helicopter now and then); setOwner is recorded, not followed
      { const pl = r.pick(PLS(W)), before = state(W, GW), dt = r.pick([1 / 30, 0.5, 2]), so = [];
        const orig = W.setOwner; W.setOwner = (J, side, how) => { so.push({ isl: W.islands.indexOf(J), side, how: how ?? null, dice: R.calls() }); return orig(J, side, how); };
        try { I.updateCapture(dt, pl); } finally { W.setOwner = orig; }
        probes.push({ fn: 'capture', dt, pl: plOut(pl), before, setOwner: so, after: state(W, GW) }); }
      // 7. perturbed: a richer store before research; a flattened building before the economy; a pad nearly
      //    taken before capture (the war goes on from the perturbed state: still deterministic)
      for (const side of [2, 1]) { (side === 1 ? W.P : W.E).mat = Math.round(r.range(0, 320)); const pl = r.pick(PLS(W)), before = state(W, GW); I.research(side, pl); probes.push({ fn: 'research', side, pl: plOut(pl), before, after: state(W, GW) }); }
      { const J = r.pick(W.islands), s = J.structs.find(q => q.kind !== 'aa');
        if (s) { s.dead = true; s.hp = 0; s.rebuild = r.range(-3, 3); J.lastHit = W.time - r.range(0, 60); (J.owner === 1 ? W.P : W.E).mat = r.range(0, 60); }
        const c = r() < 0.5 ? W.carrier : W.enemyCarrier; if (c && c.sinking === undefined) { c.hp = c.hpMax * r.range(0.3, 1); c.lastHit = W.time - r.range(0, 30); }
        const before = state(W, GW), edt = r.range(1, 3); I.updateEconomy(edt); probes.push({ fn: 'economy', dt: edt, before, after: state(W, GW) }); }
      { const cands = W.islands.filter(J => J.owner !== 1 && !J.cave), J = cands.length ? r.pick(cands) : null;
        if (J) { J.cap = { side: 1, t: r.range(0.85, 1) };
          const pl = { alive: true, inCave: false, landed: true, kind: r.pick(['heli', 'foot']), pos: { x: J.pad.x + 1, y: J.pad.h + 1, z: J.pad.z - 1 }, detect: 1 };
          const before = state(W, GW), dt = 2, so = [];
          const orig = W.setOwner; W.setOwner = (K, side, how) => { so.push({ isl: W.islands.indexOf(K), side, how: how ?? null, dice: R.calls() }); return orig(K, side, how); };
          try { I.updateCapture(dt, pl); } finally { W.setOwner = orig; }
          probes.push({ fn: 'capture', dt, pl: plOut(pl), before, setOwner: so, after: state(W, GW) }); } }
    };
  }, onStep: W => cfg.onStepFn(W) });
  // one case per probe (a line each)
  probes.forEach((p, k) => cases.push({ name: `seed${cfg.seed}.${k}.${p.fn}`, input: { seed: cfg.seed, tech: cfg.tech }, output: p }));
}
report(writeGolden('war/war.json', { module: 'war', seed: SEED, cases }));
