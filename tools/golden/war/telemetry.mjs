#!/usr/bin/env node
// Golden traces for SIM MODE's telemetry: game/js/sim/telemetry.js (strength, createTelemetry, leads, judge, fun).
// Rust side: native/crates/ngc-war/src/telemetry.rs.
//
//   node tools/golden/war/telemetry.mjs
//
// war/telemetry.json:
//   war.*  a synthetic war (W: units, islands with structures, the ground war's units, rounds in flight, stores,
//          carriers) changed at random step by step, T.sample() / onOwner / decision called as the runner does; per
//          step the war as the telemetry reads it (and the units that left W.units since the last step), the two
//          strengths, and the telemetry's whole state; at the end T.finish()
//   fun.*  leads / judge / fun on random sample series and minute tables
import { game, sampler, writeGolden, report } from '../lib.mjs';

const TM = await game('sim/telemetry.js');
const SEED = 19800005;
const r = sampler(SEED);
const cases = [];
const TYPES = ['transport', 'gunship', 'drone', 'escort', 'squad', 'freighter', 'strike', 'shrike', 'reaper', 'shahed'];
const KINDS = ['hq', 'fortress', 'factory', 'fuel', 'radar', 'shipyard'];
const SKINDS = ['hq', 'factory', 'fuel', 'radar', 'aa', 'aa', 'shipyard'];
const GKINDS = ['strider', 'hovertank', 'mbt', 'marine', 'marine'];

const unitView = u => ({ uid: u.uid, ty: u.type, side: u.side, dead: !!u.dead, dying: !!u.dying, gone: !!u.gone, recovered: !!u.recovered, stowed: !!u.stowed, hp: u.hp, p: !!u.p, dims: !!u.dims, sinking: u.sinking ?? null, ground: !!u.ground });
const ship = c => c ? { hp: c.hp, hpMax: c.hpMax, sinking: c.sinking ?? null } : null;
const view = W => ({ time: W.time, units: W.units.map(unitView), ground: W.ground ? W.ground.sim.units.map(u => ({ id: u.id, alive: u.alive, side: u.side, kind: u.kind, able: !!u.able, vehicle: !!u.vehicle })) : null,
  islands: W.islands.map(I => ({ name: I.name, kind: I.kind, owner: I.owner, structs: I.structs.map(s => ({ uid: s.uid, kind: s.kind, dead: !!s.dead, side: s.side, building: s.building ?? 0 })) })),
  proj: W.proj.map(b => b.uid), pMat: W.P.mat, pFuel: W.P.fuel, eMat: W.E.mat, eBship: W.E.bship, carrier: ship(W.carrier), enemyCarrier: ship(W.enemyCarrier), battleship: ship(W.battleship), over: W.over });
const tstate = T => JSON.parse(JSON.stringify({ samples: T.samples.length, sample: T.samples[T.samples.length - 1] || null, events: T.events, built: T.built, lost: T.lost, minute: T.minute, first: T.first, nextT: T.nextT, decisions: T.decisions.length, known: T.known.size }));

for (let w = 0; w < 6; w++) {
  let uid = 1;
  const mkUnit = () => { const type = r.pick(TYPES), side = r() < 0.5 ? 1 : 2; return { uid: uid++, type, side, hp: +r.range(-1, 12).toFixed(2), p: r() < 0.95 ? {} : undefined, dims: type === 'freighter' ? {} : undefined, ground: type === 'squad' || r() < 0.05 }; };
  const W = { time: 0, units: [], islands: [], proj: [], P: { mat: 90, fuel: 100 }, E: { mat: 50, fuel: 200, bship: 0 }, over: null,
    carrier: { hp: 600, hpMax: 600 }, enemyCarrier: { hp: 600, hpMax: 600 }, battleship: null, ground: w % 3 === 2 ? null : { sim: { units: [] } } };
  for (let i = 0; i < 9; i++) { const I = { name: `I${i}`, kind: r.pick(KINDS), owner: r.int(0, 2), structs: [] }; for (let k = 0; k < r.int(0, 4); k++) I.structs.push({ uid: uid++, kind: r.pick(SKINDS), dead: false, side: I.owner, building: r() < 0.2 ? r.range(1, 10) : 0 }); W.islands.push(I); }
  const T = TM.createTelemetry(W, w % 2 ? { every: 3 } : {});
  const steps = [];
  let gid = 1;
  for (let i = 0; i < 160; i++) {
    const gone = [], calls = [];
    W.time += i === 0 ? 0 : r() < 0.1 ? r.range(20, 70) : r.range(0.1, 4);
    const ops = r.int(0, 5);
    for (let k = 0; k < ops; k++) {
      const p = r();
      if (p < 0.2) W.units.push(mkUnit());
      else if (p < 0.32 && W.units.length) { const u = r.pick(W.units), q = r(); if (q < 0.3) u.dead = true; else if (q < 0.5) u.dying = true; else if (q < 0.7) u.hp = 0; else if (q < 0.8) { u.dead = true; u.recovered = true; } else if (q < 0.9) { u.dead = true; u.stowed = true; } else if (u.dims) u.sinking = 0; }
      else if (p < 0.42 && W.units.length) { const j = r.int(0, W.units.length - 1), u = W.units[j]; if (r() < 0.5) u.dead = true; W.units.splice(j, 1); gone.push(u); }
      else if (p < 0.55) { for (let n = r.int(1, 6); n > 0; n--) W.proj.push({ uid: uid++ }); }
      else if (p < 0.6) W.proj.splice(0, r.int(0, W.proj.length));
      else if (p < 0.66 && W.ground) W.ground.sim.units.push({ id: gid++, alive: true, side: r() < 0.5 ? 1 : 2, kind: r.pick(GKINDS), able: r() < 0.7, vehicle: r() < 0.3 });
      else if (p < 0.7 && W.ground && W.ground.sim.units.length) r.pick(W.ground.sim.units).alive = false;
      else if (p < 0.76) { const I = r.pick(W.islands); if (I.structs.length) { const s = r.pick(I.structs); s.dead = !s.dead; } }
      else if (p < 0.81) { const I = r.pick(W.islands), was = I.owner; I.owner = (I.owner + r.int(1, 2)) % 3; for (const s of I.structs) s.side = I.owner; calls.push({ c: "owner", name: I.name, kind: I.kind, was, owner: I.owner, time: W.time }); T.onOwner(I, was); }
      else if (p < 0.86) { const side = r() < 0.5 ? 1 : 2, what = r.pick(["SEA KNIGHT TO X", "AA GUN ON Y", "RAID"]), extra = r() < 0.5 ? { order: "drone", I: "X" } : {}; calls.push({ c: "decision", side, what, extra, time: W.time }); T.decision(side, what, extra); }
      else if (p < 0.92) { W.P.mat = +r.range(0, 500).toFixed(3); W.E.mat = +r.range(0, 500).toFixed(3); W.P.fuel = +r.range(0, 300).toFixed(3); W.E.bship = +r.range(0, 110).toFixed(3); }
      else if (p < 0.95) { const c = r() < 0.5 ? W.carrier : W.enemyCarrier; c.hp = +r.range(-10, 600).toFixed(2); if (c.hp <= 0) c.sinking = 0; }
      else if (p < 0.97) W.battleship = W.battleship ? (r() < 0.5 ? { ...W.battleship, sinking: 1 } : null) : { hp: 420, hpMax: 420 };
      else if (p < 0.98 && !W.over) W.over = { result: r() < 0.5 ? 'win' : 'lose', why: 'TEST END' };
    }
    const v = JSON.parse(JSON.stringify(view(W)));
    T.sample();
    steps.push({ view: v, calls, gone: gone.map(unitView), s1: TM.strength(W, 1), s2: TM.strength(W, 2), T: tstate(T) });
  }
  const rec = T.finish('tmax');
  cases.push({ name: `war.${w}`, input: { every: w % 2 ? 3 : null }, output: { steps, finish: { ...rec, decisions: rec.decisions.length } } });
}
for (let k = 0; k < 30; k++) {
  const n = k === 0 ? 0 : k === 1 ? 1 : r.int(2, 160), S = [], M = [];
  let t = r.range(0, 10), s1 = r.range(0, 100), s2 = r.range(0, 100);
  const dt = r.pick([1, 3, 5, 10, 30, 0]);
  for (let i = 0; i < n; i++) { S.push({ t: Math.round(t), s1: +s1.toFixed(1), s2: +s2.toFixed(1) }); t += dt; s1 += r.range(-9, 9); s2 += r.range(-9, 9); }
  for (let i = 0; i < r.int(0, 40); i++) M.push(r() < 0.5 ? [r.int(0, 30), r() < 0.7 ? 0 : 1, r() < 0.8 ? 0 : 1, r() < 0.8 ? 0 : 1] : [r.int(0, 25), 0, 0, 0]);
  const over = r() < 0.2 ? { result: r() < 0.5 ? 'win' : 'lose' } : null;
  const winner = TM.judge(S, over);
  cases.push({ name: `fun.${k}`, input: { samples: S, minutes: M, over }, output: { leads: TM.leads(S), winner, fun: TM.fun(S, M, winner) } });
}
report(writeGolden('war/telemetry.json', { module: 'sim/telemetry', seed: SEED, cases }));
