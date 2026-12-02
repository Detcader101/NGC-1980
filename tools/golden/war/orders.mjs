#!/usr/bin/env node
// Golden traces for war.js's orders and its supply and battleship ticks: W.sendDrone, W.orderAA, W.orderCarrier,
// W.upgradeCarrier, updateFreighters, updateBattleship. Rust side: native/crates/ngc-war/src/orders.rs.
//
//   node tools/golden/war/orders.mjs
//
// Every call is recorded where the war really makes it (the TASK FORCE commander's orders during C.update, the two
// ticks inside W.update) plus probe orders of our own (random islands and points, a richer or poorer store now and
// then, the refit's every branch), each with its TAPE as in think.mjs: the dice drawn during the call, the builder
// calls (makeAir / buildAA / makeShip: other domains) with their dice cursors, the sea-lane queries, the casevac
// pool's answers. Loader patch (the oracle file is not changed): war.js wraps its builders and the two ticks.
import { register } from 'node:module';
import { writeGolden, report, sampler } from '../lib.mjs';

register('data:text/javascript,' + encodeURIComponent(`
const wrap = (src, head, name, params, tap = '__tap') => {
  if (!src.includes(head)) throw new Error('orders.mjs exporter: patch point not found: ' + head);
  const call = params.replace(' = {}', '');
  return src.replace(head, 'function ' + name + '(' + params + ') { return globalThis.' + tap + '(' + JSON.stringify(name) + ', [' + call + '], () => ' + name + '__(' + call + ')); }\\n  function ' + name + '__(' + params + ') {');
};
export async function load(u, c, n) {
  const r = await n(u, c);
  if (!u.endsWith('/game/js/war.js')) return r;
  let src = typeof r.source === 'string' ? r.source : new TextDecoder().decode(r.source);
  src = wrap(src, 'function makeAir(type, side, x, y, z, extra = {}) {', 'makeAir', 'type, side, x, y, z, extra = {}');
  src = wrap(src, 'function buildAA(I, side) {', 'buildAA', 'I, side');
  src = wrap(src, 'function makeShip(type, side, x, z, yaw) {', 'makeShip', 'type, side, x, z, yaw');
  src = wrap(src, 'function updateFreighters(dt) {', 'updateFreighters', 'dt', '__tick');
  src = wrap(src, 'function updateBattleship(dt) {', 'updateBattleship', 'dt', '__tick');
  const key = 'W.sim = { makeAir, buildAA, makeShip, launchPoint, nearestLaunch, end, COST };';
  if (!src.includes(key)) throw new Error('orders.mjs exporter: W.sim not found');
  src = src.replace(key, key + ' W.__ub = updateBattleship;');
  return { ...r, source: src, shortCircuit: true };
}`));

const { runWar } = await import('../../sim/headless.mjs');
const { LEV } = await import('../../../game/js/units/naval/leviathan.js');
const { CARRIER } = await import('../../../game/js/ships.js');
const SEED = 19800008;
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
const skySer = S => {
  if (!S) return null;
  const o = {}; for (const [k, v] of Object.entries(S)) if (typeof v === 'number' || typeof v === 'boolean') o[k] = v;
  return o;
};
const uSer = u => ({ id: id(u), type: u.type, side: u.side, p: v3(u.p), v: v3(u.v), hp: num(u.hp), hpMax: num(u.hpMax), dead: !!u.dead, dying: !!u.dying, gone: !!u.gone,
  landed: !!u.landed, target: tgt(u.target), capTime: u.capTime ?? null, dims: !!u.dims, sinking: u.sinking ?? null, lastHit: num(u.lastHit), noHit: !!u.noHit, ext: !!u.ext,
  from: u.from ? WW.islands.indexOf(u.from) : null, home: Array.isArray(u.home) ? [u.home[0], u.home[1]] : null, raid: tgt(u.raid), phase: typeof u.id === 'number' ? u.id : null,
  plan: num(u.plan), path: u.path ? u.path.map(p => [p[0], p[1]]) : [], cargo: num(u.cargo), repath: num(u.repath), air: !!u.air, goal: u.goal ? [u.goal[0], u.goal[1]] : null,
  sky: skySer(u.sky), yaw: num(u.yaw), dimsL: u.dims ? u.dims.L : null, reinforce: u.reinforce ?? null,
  turrets: u.turrets ? u.turrets.map(t => ({ cd: t.cd, z: t.mesh.position.z, ry: t.mesh.rotation.y })) : null });
const sSer = s => ({ kind: s.kind, side: s.side, x: s.x, y: s.y, z: s.z, hp: s.hp, max: s.max, dead: !!s.dead, r: s.r, h: s.h, rebuild: s.rebuild ?? 0, building: s.building ?? 0, sam: s.sam ?? null });
const pSer = b => ({ kind: b.kind, side: b.side, p: v3(b.p), v: v3(b.v), life: b.life });
function state(W) {
  return {
    time: W.time, econT: W.econT, thinkT: W.thinkT, raidT: W.raidT, transT: W.transT ?? null, freightT: W.freightT ?? null, over: W.over,
    P: { mat: W.P.mat, fuel: W.P.fuel, fuelMax: W.P.fuelMax ?? null }, E: { mat: W.E.mat, fuel: W.E.fuel, bship: W.E.bship },
    researchHold: [...W.researchHold], doctrine: W.doctrine,
    tech: [1, 2].map(s => { const T = W.tech[s]; return T ? { mode: T.mode, done: [...T.done], current: T.current ? { ...T.current } : null, clock: T.clock } : null; }),
    policy: [null, null],
    islands: W.islands.map(I => ({ name: I.name, kind: I.kind, owner: I.owner, owner0: I.owner0, cave: !!I.cave, x: I.x, z: I.z, r: I.r,
      pad: { x: I.pad.x, z: I.pad.z, h: I.pad.h, r: I.pad.r }, cap: I.cap ? { ...I.cap } : null, capBlocked: I.capBlocked ?? null, seen: I.seen,
      lastHit: num(I.lastHit), lostT: num(I.lostT), lostSK: num(I.lostSK), stock: I.stock ?? 0, yard: I.yard ? I.structs.indexOf(I.yard) : null,
      presence: W.ground ? [W.ground.presence(I, 1), W.ground.presence(I, 2)] : null, structs: I.structs.map(sSer) })),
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
const count = {};
let runCount = {};
function record(name, input, call) {
  const W = WW, before = state(W), n0 = W.proj.length, rec = globalThis.__rec = { draws: [], calls: [], nav: [], pool: [] };
  let res; try { res = call(); } finally { globalThis.__rec = null; }
  cases.push({ name: `${name}.${cases.length}`, input, output: { before, res: res === undefined ? null : res, draws: rec.draws, calls: rec.calls, nav: rec.nav, pool: rec.pool,
    proj: W.proj.slice(n0).map(pSer), after: state(W) } });
  count[input.fn] = (count[input.fn] || 0) + 1; runCount[input.fn] = (runCount[input.fn] || 0) + 1;
  return res;
}
// the ticks inside W.update: recorded now and then (when something happens, and every so often when it does not)
let tickWant = null, forceTick = false;
globalThis.__tick = (name, args, run) => {
  const want = forceTick || (tickWant && tickWant(name));
  if (!want || globalThis.__rec) return run();
  return record(name, { fn: name, dt: args[0] }, run);
};

for (const cfg of [{ seed: 5, tech: 'all', tmax: 1500, blue: 'BALANCED', sky: 900 }, { seed: 17, tech: 'default', tmax: 1200, blue: 'AIRPOWER', sky: 600 }]) {
  ids = new WeakMap(); nextId = 1; runCount = {};
  let step = 0, inC = false;
  await runWar({ ...cfg, red: 'DEFAULT', pilot: 'ai', hook({ W, z, C }) {
    WW = W;
    const g = Math.random; Math.random = () => { const v = g(); if (globalThis.__rec) globalThis.__rec.draws.push(v); return v; };
    const nav = z.nav;
    if (!nav.__wrapped) { nav.__wrapped = true; for (const k of ['wet', 'nearestWater', 'path']) { const f = nav[k]; nav[k] = (...a) => { const res = f(...a); if (globalThis.__rec && !globalThis.__rec.inTap) globalThis.__rec.nav.push({ k, a, r: k === 'path' ? res.map(p => [p[0], p[1]]) : res }); return res; }; } }
    const CV = W.ground && W.ground.CV;
    if (CV) for (const k of ['poolCredit', 'poolUse']) { const f = CV[k]; CV[k] = (...a) => { const res = f(...a); if (globalThis.__rec && !globalThis.__rec.inTap) globalThis.__rec.pool.push({ k, a, r: res }); return res; }; }
    // the orders: every call the TASK FORCE commander makes (and the probes below) on its tape
    const orig = {};
    for (const k of ['sendDrone', 'orderAA', 'orderCarrier', 'upgradeCarrier']) {
      const f = orig[k] = W[k];
      W[k] = (...a) => {
        if (globalThis.__rec || (runCount[k] || 0) >= 60) return f(...a);
        const inp = { fn: k, who: inC ? 'C' : 'probe', args: a.map(v => v && typeof v === 'object' ? (W.islands.indexOf(v) >= 0 ? { isl: W.islands.indexOf(v) } : { ...v }) : v ?? null) };
        return record(k, inp, () => f(...a));
      };
    }
    const cu = C.update; C.update = dt => { inC = true; try { return cu(dt); } finally { inC = false; } };
    tickWant = name => {
      if (name === 'updateFreighters') {
        const fr = W.units.filter(u => u.type === 'freighter' && u.sinking === undefined && !u.gone);
        if (!fr.length || (runCount.updateFreighters || 0) >= 70) return false;
        return step % 97 === 0 || fr.some(u => u.repath - 1 / 30 <= 0) || fr.some(u => hypot(u) < 260);
      }
      const b = W.battleship; if (!b || b.sinking !== undefined || (runCount.updateBattleship || 0) >= 80) return false;
      const c = W.carrier, near = (c && c.sinking === undefined && c.p.distanceTo(b.p) < 330) || W.islands.some(I => I.owner === 1 && I.structs.some(q => !q.dead && Math.hypot(q.x - b.p.x, q.z - b.p.z) < 270));
      return step % 1201 === 0 || (near && b.turrets.some(t => t.cd - 1 / 30 <= 0));
    };
    const hypot = u => { const ec = W.enemyCarrier; return ec && ec.sinking === undefined ? Math.hypot(ec.p.x - u.p.x, ec.p.z - u.p.z) : 1e9; };
    cfg.onStepFn = () => {
      step++;
      if (step === 200) W.E.bship = 100;   // perturbed: the LEVIATHAN early, so its guns are recorded
      // perturbed: the LEVIATHAN put in reach of the ALBATROSS or of a building of ours, turrets ready, for one tick
      // (then put back, its shells taken back: the war goes on as it was)
      const b = W.battleship;
      if (step % 150 === 0 && b && b.sinking === undefined && (runCount.updateBattleship || 0) < 70) {
        const c = W.carrier, ours = W.islands.filter(I => I.owner === 1 && I.structs.some(q => !q.dead));
        const p0 = b.p.clone(), cd0 = b.turrets.map(t => t.cd);
        if (r() < 0.5 && c && c.sinking === undefined) { b.p.x = c.p.x + r.range(-220, 220); b.p.z = c.p.z + r.range(-220, 220); }
        else if (ours.length) { const I = r.pick(ours), q = r.pick(I.structs.filter(q => !q.dead)); b.p.x = q.x + r.range(-180, 180); b.p.z = q.z + r.range(-180, 180); }
        for (const t of b.turrets) t.cd = r() < 0.7 ? r.range(-0.2, 0.03) : r.range(0.04, 5);
        const n0 = W.proj.length;
        forceTick = true; try { W.__ub(1 / 30); } finally { forceTick = false; }
        b.p.copy(p0); b.turrets.forEach((t, i) => { t.cd = Math.max(t.cd, cd0[i]); }); W.proj.length = n0;   // (the probe's shells are taken back)
      }
      if (step % 150 !== 75) return;
      const k = (step - 75) / 150;
      const I = r.pick(W.islands);
      if (r() < 0.3) W.P.mat = r.pick([0, 25, 39.5, 40, 120, 400]);
      switch (k % 4) {
        case 0: W.sendDrone(I); break;
        case 1: W.orderAA(I); break;
        case 2: { const x = r.range(-2600, 2600), zz = r.range(-2600, 2600); W.orderCarrier(x, zz); break; }
        case 3: {
          const o = r.pick([{}, {}, { free: true }, { instant: true }, { free: true, instant: true }]);
          if (W.time < cfg.sky && !o.free) W.P.mat = r.pick([0, 120, 299]);   // refused (or gated) until the refit time
          if (W.time >= cfg.sky || o.free === undefined) W.upgradeCarrier(o);
          break;
        }
      }
    };
  }, onStep: () => cfg.onStepFn() });
}
console.error('cases:', JSON.stringify(count));
report(writeGolden('war/orders.json', { module: 'war:orders', seed: SEED, consts: { LEV, CARRIER }, cases }));
