#!/usr/bin/env node
// Golden traces for the RUNAWAY sandbox fights: game/js/units/runaway/sandbox.js (the battle host: sims, dummies,
// projectiles, point defence, hits, blasts, sounds) with squadai.js (perception, the squad brain, the members' acts)
// and the machines. Rust side: native/crates/ngc-war/src/runaway/sandbox.rs, squadai.rs.
//
//   node tools/golden/war/sandbox.mjs
//
// The bench's fights (runawaybench.mjs part D: assault, combined, outnumbered, flank, defend; the controlled setup on
// a flat island with near misses and a killed link node). Every K-th 30 Hz step is recorded: the WHOLE sandbox state
// before (units with their sims, dummies, rounds in flight, the squad AI with its shared contacts, the claimed cover
// spots, both generators' cursors), the Math.random draws of the step (the machines' hits), the state after, the
// events and the AI's new log lines. The Rust test steps once from each recorded state.
import { register } from 'node:module';
import { writeGolden, report, mulberry32 } from '../lib.mjs';
import { loaderPatch, striderSt, hoverSt, mbtSt, aiSt, takenSt, snap, nul } from './gen/rwstate.mjs';
register('data:text/javascript,' + encodeURIComponent(loaderPatch));

const { createSandbox, setupScenario } = await import('../../../game/js/units/runaway/sandbox.js');
const R = mulberry32(19800019);
let draws = null;
Math.random = () => { const v = R(); if (draws) draws.push(v); return v; };
const inf = v => v === Infinity ? null : v;   // (null: Infinity, for the dummies' firing timer and LAW count)

function state(B) {
  const units = B.units.map(m => ({ id: m.id, kind: m.kind, mbtType: nul(m.mbtType), eye: m.eye, gun: nul(m.gun), vehicle: m.vehicle, weaponName: nul(m.weaponName), weapon: m.weapon,
    mag: m.mag, cd: m.cd, rl: m.rl, coax: nul(m.coax), h: m.h, tag: nul(m.tag), x: m.x, y: m.y, z: m.z, yaw: m.yaw, headYaw: nul(m.headYaw), alive: m.alive, up: m.up, blind: !!m.blind, prone: !!m.prone,
    hp: m.hp, vx: m.vx, vz: m.vz, stum: !!m._stum, sim: m.kind === 'strider' ? striderSt(m.sim) : m.kind === 'hovertank' ? hoverSt(m.sim) : mbtSt(m.sim),
    pending: m.sim.events }));   // (events a hit raised between steps: they come out with the next step's)
  const dummies = B.dummies.map(d => ({ id: d.id, kind: d.kind, x: d.x, z: d.z, y: d.y, h: d.h, hp: d.hp, alive: d.alive, wpn: d.wpn, wpnName: d.wpnName, mag: d.mag, cd: d.cd, rl: d.rl,
    firing: inf(d.firing), crouch: d.crouch, supp: d.supp, spot: [...d.spot], target: d.target ? d.target.id : null, yaw: d.yaw, vx: d.vx, vz: d.vz, advance: d.advance, cover: d.cover, laws: inf(d.laws) }));
  const proj = B.proj.map(p => ({ side: p.side, src: p.src, ammo: p.ammo, x: p.x, y: p.y, z: p.z, vx: p.vx, vy: p.vy, vz: p.vz, life: p.life, heat: p.heat, id: p.id, meta: nul(p.meta), err: nul(p.err), near: p.near ? [...p.near] : null, dead: !!p.dead }));
  const st = B.stats;
  return snap({ time: B.time, nextId: B.nextId, r: B.__R.st(), units, dummies, proj, ai: aiSt(B.ai, B.world), taken: takenSt(B.world),
    stats: { shots: [st.shots[1], st.shots[2]], hits: [st.hits[1], st.hits[2]], kills: [st.kills[1], st.kills[2]], falls: st.falls, stumbles: st.stumbles, pd: st.pd, end: [Object.entries(st.end[1]), Object.entries(st.end[2])] } });
}

const cases = [];
// ops(i, B) -> [['nearMiss', id, k] | ['kill', id] | ['dummyMod']] applied before step i
function fight(name, B, secs, every, ops = () => []) {
  const frames = [];
  const n = Math.round(secs * 30);
  for (let i = 0; i < n; i++) {
    const oo = ops(i, B), rec = i % every === 0;
    const pre = rec ? state(B) : null;
    for (const o of oo) { if (o[0] === 'nearMiss') B.ai.nearMiss(o[1], o[2]); else if (o[0] === 'kill') B.units.find(u => u.id === o[1]).sim.kill(); }
    const log0 = B.ai.log.length;
    draws = [];
    const ev = B.step(1 / 30);
    if (rec) frames.push({ i, pre, ops: oo, draws, post: state(B), ev: snap(ev), log: snap(B.ai.log.slice(log0)) });
    draws = null;
  }
  cases.push({ name, input: { seed: B.__seed ?? null, flat: !!B.__flat }, output: { frames } });
}
for (const [sc, seed, secs, every] of [['assault', 1980, 150, 61], ['combined', 7, 150, 59], ['outnumbered', 42, 120, 53], ['outnumbered', 1980, 120, 67], ['flank', 1980, 120, 61], ['defend', 1980, 120, 67], ['patrol', 3, 60, 71]]) {
  const B = setupScenario(createSandbox({ seed }), sc); B.__seed = seed;
  fight(`${sc}.${seed}`, B, secs, every);
}
// the controlled setup: flat ground, silent unkillable dummies, near misses on one machine, then the link node killed
{
  const flat = { height: () => 2, water: () => false, obstacles: [], trees: [], spawn: { rw: [[0, 0]], tf: [[0, -80]], pad: [0, 0] } };
  const B = createSandbox({ seed: 5, island: flat }); B.__seed = 5; B.__flat = true;
  const ms = [0, 1, 2, 3].map(i => B.addStrider(-6 + i * 4, -20, 0));
  B.addSquad(ms, { type: 'hold' });
  const at = B.addDummy('at', 4, -95, { crouch: false }), inf2 = [B.addDummy('inf', -8, -92), B.addDummy('inf', 12, -90)];
  for (const d of [at, ...inf2]) { d.wpn = { ...d.wpn, range: 0 }; d.laws = 0; d.hp = 1e6; }
  fight('controlled.5', B, 16, 11, (i, B) => i === 363 ? [0, 1, 2, 3, 4, 5, 6, 7].map(() => ['nearMiss', ms[2].id, 0.15]) : i === 407 ? [['kill', B.ai.squads[0].leaderNow]] : []);
}
report(writeGolden('war/sandbox.json', { module: 'units/runaway/sandbox+squadai', cases }));
