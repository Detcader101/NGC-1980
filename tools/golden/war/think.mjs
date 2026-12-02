#!/usr/bin/env node
// Golden traces for the RUNAWAY commander: game/js/war.js think(pl) and W.spawnGunship, and game/js/sim/redai.js's
// copy under each RED doctrine. Rust side: native/crates/ngc-war/src/think.rs, redai.rs.
//
//   node tools/golden/war/think.mjs
//
// One call of think from states recorded in real headless wars (as war.mjs). think builds through war.js's
// makeAir / buildAA / makeShip (the rotary, defence and naval modules: other domains, with their own dice) and asks
// the sea lanes: the exporter records a TAPE of the call: every Math.random value drawn during it, every builder call
// with its arguments, the dice it drew (cursor before and after) and what it made, and every nav query with its
// answer. The Rust test replays the tape: think's own dice must be drawn at exactly the recorded cursor positions.
// Loader patches (the oracle files are not changed): war.js exposes think and wraps the three builders; redai.js
// exposes its think.
import { register } from 'node:module';
import { writeGolden, report, sampler } from '../lib.mjs';

register('data:text/javascript,' + encodeURIComponent(`
const wrap = (src, head, name, params) => {
  if (!src.includes(head)) throw new Error('think.mjs exporter: patch point not found: ' + head);
  const call = params.replace(' = {}', '');
  return src.replace(head, 'function ' + name + '(' + params + ') { return globalThis.__tap(' + JSON.stringify(name) + ', [' + call + '], () => ' + name + '__(' + call + ')); }\\n  function ' + name + '__(' + params + ') {');
};
export async function load(u, c, n) {
  const r = await n(u, c);
  const war = u.endsWith('/game/js/war.js'), red = u.endsWith('/game/js/sim/redai.js');
  if (!war && !red) return r;
  let src = typeof r.source === 'string' ? r.source : new TextDecoder().decode(r.source);
  if (war) {
    src = wrap(src, 'function makeAir(type, side, x, y, z, extra = {}) {', 'makeAir', 'type, side, x, y, z, extra = {}');
    src = wrap(src, 'function buildAA(I, side) {', 'buildAA', 'I, side');
    src = wrap(src, 'function makeShip(type, side, x, z, yaw) {', 'makeShip', 'type, side, x, z, yaw');
    const key = 'W.sim = { makeAir, buildAA, makeShip, launchPoint, nearestLaunch, end, COST };';
    if (!src.includes(key)) throw new Error('think.mjs exporter: W.sim not found');
    src = src.replace(key, key + ' W.__int = { think };');
  } else {
    const key = '  R.think = (pl, builtinThink) => {';
    if (!src.includes(key)) throw new Error('think.mjs exporter: R.think not found');
    src = src.replace(key, '  R.__think = think;\\n' + key);
  }
  return { ...r, source: src, shortCircuit: true };
}`));

const { runWar } = await import('../../sim/headless.mjs');
const { createRedAI } = await import('../../../game/js/sim/redai.js');
const { doctrine } = await import('../../../game/js/sim/doctrine.js');
const SEED = 19800007;
const r = sampler(SEED);

let ids = new WeakMap(), nextId = 1;
const id = o => { if (!o || typeof o !== 'object') return null; if (!ids.has(o)) ids.set(o, nextId++); return ids.get(o); };
const v3 = p => p ? [p.x, p.y, p.z] : null;
const num = v => (typeof v === 'number' && Number.isFinite(v)) ? v : null;
let WW = null;
function tgt(t) {
  const W = WW;
  if (t === undefined || t === null) return null;
  if (t === 'player') return { player: true };
  const ii = W.islands.indexOf(t); if (ii >= 0) return { isl: ii };
  if (t.I && t.kind) return { isl: W.islands.indexOf(t.I), struct: t.I.structs.indexOf(t) };
  return { unit: id(t) };
}
const uSer = u => ({ id: id(u), type: u.type, side: u.side, p: v3(u.p), v: v3(u.v), hp: num(u.hp), hpMax: num(u.hpMax), dead: !!u.dead, dying: !!u.dying, gone: !!u.gone,
  landed: !!u.landed, target: tgt(u.target), capTime: u.capTime ?? null, dims: !!u.dims, sinking: u.sinking ?? null, lastHit: num(u.lastHit), noHit: !!u.noHit, ext: !!u.ext,
  from: u.from ? WW.islands.indexOf(u.from) : null, home: Array.isArray(u.home) ? [u.home[0], u.home[1]] : null, raid: tgt(u.raid), phase: typeof u.id === 'number' ? u.id : null,
  plan: num(u.plan), path: u.path ? u.path.map(p => [p[0], p[1]]) : [], cargo: num(u.cargo), repath: num(u.repath), air: !!u.air, goal: u.goal ? [u.goal[0], u.goal[1]] : null, sky: !!u.sky });
const sSer = s => ({ kind: s.kind, side: s.side, x: s.x, y: s.y, z: s.z, hp: s.hp, max: s.max, dead: !!s.dead, r: s.r, h: s.h, rebuild: s.rebuild ?? 0, building: s.building ?? 0, sam: s.sam ?? null });
function state(W) {
  return {
    time: W.time, econT: W.econT, thinkT: W.thinkT, raidT: W.raidT, transT: W.transT ?? null, freightT: W.freightT ?? null, over: W.over,
    P: { mat: W.P.mat, fuel: W.P.fuel, fuelMax: W.P.fuelMax ?? null }, E: { mat: W.E.mat, fuel: W.E.fuel, bship: W.E.bship },
    researchHold: [...W.researchHold], doctrine: W.doctrine,
    tech: [1, 2].map(s => { const T = W.tech[s]; return T ? { mode: T.mode, done: [...T.done], current: T.current ? { ...T.current } : null, clock: T.clock } : null; }),
    policy: [null, null],
    islands: W.islands.map(I => ({ name: I.name, kind: I.kind, owner: I.owner, owner0: I.owner0, cave: !!I.cave, x: I.x, z: I.z, r: I.r,
      pad: { x: I.pad.x, z: I.pad.z, h: I.pad.h, r: I.pad.r }, cap: I.cap ? { ...I.cap } : null, capBlocked: I.capBlocked ?? null, seen: I.seen,
      lastHit: num(I.lastHit), lostT: num(I.lostT), lostSK: num(I.lostSK), stock: I.stock ?? 0, yard: I.yard ? I.structs.indexOf(I.yard) : null, presence: W.ground ? [W.ground.presence(I, 1), W.ground.presence(I, 2)] : null,
      structs: I.structs.map(sSer) })),
    units: W.units.map(uSer), carrier: id(W.carrier), enemyCarrier: id(W.enemyCarrier), battleship: id(W.battleship),
  };
}
// the tape
globalThis.__rec = null;
globalThis.__tap = (name, args, run) => {
  const R = globalThis.__rec; if (!R || R.inTap) return run();
  const W = WW, d0 = R.draws.length; R.inTap = true;
  let res; try { res = run(); } finally { R.inTap = false; }
  const a = name === 'buildAA' ? [W.islands.indexOf(args[0]), args[1]] : name === 'makeAir' ? [...args.slice(0, 5), tgt(args[5] && args[5].target)] : args;
  R.calls.push({ fn: name, args: a, d0, d1: R.draws.length,
    res: name === 'buildAA' ? (res ? { k: res.I.structs.indexOf(res), s: sSer(res) } : null) : uSer(res) });
  return res;
};

const cases = [];
const PLS = W => [
  { alive: false, inCave: false, landed: false, pos: { x: 0, y: -1000, z: 0 }, kind: 'none' },
  ...[0, 1].map(() => { const I = r.pick(W.islands.filter(J => J.owner === 2).concat(W.islands)); return { alive: true, inCave: false, landed: false, kind: 'heli', detect: r() < 0.3 ? r.range(0.4, 1.2) : 1,
    pos: { x: I.x + r.range(-300, 300), y: 40, z: I.z + r.range(-300, 300) } }; }),
];
const plOut = pl => ({ ...pl, pos: [pl.pos.x, pl.pos.y, pl.pos.z], sources: undefined });
const REDS = ['DEFAULT', 'BLITZ', 'FORTRESS', 'SWARM', 'HORDE', 'DREADNOUGHT'];

for (const cfg of [{ seed: 4, tech: 'all', tmax: 1200, blue: 'BALANCED' }, { seed: 23, tech: 'all', tmax: 1200, blue: 'AIRPOWER' }, { seed: 9, tech: 'default', tmax: 900, blue: 'AMPHIBIOUS' }]) {
  ids = new WeakMap(); nextId = 1;
  let step = 0;
  await runWar({ ...cfg, blue: cfg.blue, red: 'DEFAULT', pilot: 'ai', hook({ W, z, C, strike, fleet }) {
    WW = W;
    const g = Math.random; Math.random = () => { const v = g(); if (globalThis.__rec) globalThis.__rec.draws.push(v); return v; };
    const nav = z.nav;
    if (!nav.__wrapped) { nav.__wrapped = true; for (const k of ['wet', 'nearestWater', 'path']) { const f = nav[k]; nav[k] = (...a) => { const res = f(...a); if (globalThis.__rec && !globalThis.__rec.navOff) globalThis.__rec.nav.push({ k, a, r: k === 'path' ? res.map(p => [p[0], p[1]]) : res }); return res; }; } }
    const reds = REDS.map(n => { const d = doctrine(2, n); if (n === 'DEFAULT') { d.builtin = false; d.name = 'DEFAULT-COPY'; } return createRedAI({ W, nav, doctrine: d }); });
    // the TASK FORCE commander's orders, taped at war.js's public level
    for (const k of ['sendDrone', 'orderAA', 'sendEscort', 'upgradeCarrier', 'orderCarrier']) { const f = W[k]; W[k] = (...a) => { const R0 = globalThis.__rec; if (R0) R0.navOff = true; let res; try { res = f(...a); } finally { if (R0) R0.navOff = false; } const R = globalThis.__rec; if (R && R.cmd) R.orders.push({ k, a: a.map(v => v && typeof v === 'object' ? (W.islands.indexOf(v) >= 0 ? { isl: W.islands.indexOf(v) } : null) : v ?? null), r: res }); return res; }; }
    if (strike) { const f = strike.launch; strike.launch = (t, why) => { const R0 = globalThis.__rec; if (R0) R0.navOff = true; let res; try { res = f(t, why); } finally { if (R0) R0.navOff = false; } const R = globalThis.__rec; if (R && R.cmd) R.orders.push({ k: 'strike', a: [tgt(t), why], r: res }); return res; }; }
    const cSer = () => ({ thinkT: C.thinkT, strikeT: C.strikeT, escortT: C.escortT, moveT: C.moveT, aaT: C.aaT, plan: C.plan ? { isl: W.islands.indexOf(C.plan.I), danger: C.plan.danger } : null, spent: { ...C.spent }, last: C.last,
      strikeOut: strike ? strike.out() : null, fleetJet: fleet ? fleet.n.jet : null });
    cfg.onStepFn = () => {
      if (step % 480 === 240) {
        const before = state(W), cb = cSer(), rec = globalThis.__rec = { draws: [], calls: [], nav: [], orders: [], cmd: true };
        try { C.think(); } finally { globalThis.__rec = null; }
        cases.push({ name: `seed${cfg.seed}.${step}.blue`, input: { who: 'blue', doctrine: cfg.blue }, output: { before, C: cb, draws: rec.draws, calls: rec.calls, nav: rec.nav, orders: rec.orders, after: state(W), Cafter: cSer() } });
      }
      step++;
      if (step % 480 !== 0) return;
      const k = (step / 480) % (REDS.length + 1), pl = r.pick(PLS(W));
      if (r() < 0.25) W.E.mat += r.range(0, 120);   // perturbed: a richer RUNAWAY reaches the later branches
      if (r() < 0.1) W.E.bship = 100;
      const before = state(W), rec = globalThis.__rec = { draws: [], calls: [], nav: [] };
      try { if (k === 0) W.__int.think(pl); else reds[k - 1].__think(pl); } finally { globalThis.__rec = null; }
      cases.push({ name: `seed${cfg.seed}.${step}.${k === 0 ? 'war' : REDS[k - 1]}`, input: { who: k === 0 ? 'war' : REDS[k - 1] }, output: { pl: plOut(pl), before, draws: rec.draws, calls: rec.calls, nav: rec.nav, after: state(W) } });
    };
  }, onStep: () => cfg.onStepFn() });
}
report(writeGolden('war/think.json', { module: 'war:think', seed: SEED, cases }));
