#!/usr/bin/env node
// Golden traces for the war's islands: game/js/war.js W.reset (buildIslands: addStruct, buildAA, addSam, coastPoint;
// the stores, timers, carriers) and W.setOwner (the burst, the guns killed, the new owner's gun or SA-2 battery, the
// end). Rust side: native/crates/ngc-war/src/islands.rs.
//
//   node tools/golden/war/islands.mjs
//
// From real headless wars (as war.mjs): a W.reset of the running war, and W.setOwner on islands at probe steps (the
// war goes on from there), each with its TAPE: the dice drawn during the call, the builder calls into other domains
// (buildStructure: the world's models, sized by a module-level counter; makeShip: the naval domain) with their dice
// cursors and what they made, the other domains' resets and the hooks (onOwner, feed, score, the end).
// Loader patch (the oracle file is not changed): war.js taps buildStructure, makeShip and the domain resets.
import { register } from 'node:module';
import { writeGolden, report, sampler } from '../lib.mjs';

register('data:text/javascript,' + encodeURIComponent(`
const patch = (src, a, b) => { if (!src.includes(a)) throw new Error('islands.mjs exporter: patch point not found: ' + a); return src.split(a).join(b); };
export async function load(u, c, n) {
  const r = await n(u, c);
  if (!u.endsWith('/game/js/war.js')) return r;
  let src = typeof r.source === 'string' ? r.source : new TextDecoder().decode(r.source);
  src = patch(src, ': buildStructure(kind, side);', ': globalThis.__tap("buildStructure", [kind, side], () => buildStructure(kind, side));');
  src = patch(src, 'function makeShip(type, side, x, z, yaw) {', 'function makeShip(type, side, x, z, yaw) { return globalThis.__tap("makeShip", [type, side, x, z, yaw], () => makeShip__(type, side, x, z, yaw)); }\\n  function makeShip__(type, side, x, z, yaw) {');
  for (const k of ['nfx.sweep(W.units)', 'ROT.reset()', 'defence.reset()', 'GW.reset()', 'W.tech[1].reset()', 'W.tech[2].reset()', 'W.air.reset()', 'W.deck.reset()'])
    src = patch(src, k + ';', 'globalThis.__tap(' + JSON.stringify(k) + ', [], () => ' + k + ');');
  src = patch(src, 'W.sim = { makeAir, buildAA, makeShip, launchPoint, nearestLaunch, end, COST };', 'W.sim = { makeAir, buildAA, makeShip, launchPoint, nearestLaunch, end, COST }; W.__int = { addSam, buildAA };');
  return { ...r, source: src, shortCircuit: true };
}`));

const { runWar } = await import('../../sim/headless.mjs');
const SEED = 19800011;
const r = sampler(SEED);

let ids = new WeakMap(), nextId = 1;
const id = o => { if (!o || typeof o !== 'object') return null; if (!ids.has(o)) ids.set(o, nextId++); return ids.get(o); };
const v3 = p => p ? [p.x, p.y, p.z] : null;
const q4 = q => [q.x, q.y, q.z, q.w];
const num = v => (typeof v === 'number' && Number.isFinite(v)) ? v : null;
let WW = null;
const defSer = s => {
  if (!s.def) return null;
  const D = s.def, ud = s.mesh.userData;
  return { type: D.type, scanT: D.scanT, flakT: D.flakT, mslCd: D.mslCd, radarA: D.radarA, root: { p: v3(s.mesh.position), q: q4(s.mesh.quaternion) },
    site: ud.launchers ? { launchers: ud.launchers.map(L => ({ ok: L.ok, state: L.state, rootY: L.root.position.y, azRot: [L.az.rotation.x, L.az.rotation.y, L.az.rotation.z], elRot: [L.el.rotation.x, L.el.rotation.y, L.el.rotation.z], lamp: L.lamp.visible, msl: !!L.msl })),
      fanY: ud.fan.root.position.y, loader: v3(ud.loader.pos), dead: !!ud.dead, yawRotZ: ud.yaw.rotation.z, pitchRotX: ud.pitch.rotation.x } : null };
};
const sSer = s => ({ kind: s.kind, side: s.side, x: s.x, y: s.y, z: s.z, hp: s.hp, max: s.max, dead: !!s.dead, r: s.r, h: s.h, rebuild: s.rebuild ?? 0, building: s.building ?? 0, sam: s.sam ?? null,
  cd: s.cd, yaw: s.kind === 'aa' && !s.sam ? null : s.mesh.rotation.y, rubble: !!s.rubble, def: defSer(s) });
const uSer = u => ({ id: id(u), type: u.type, side: u.side, p: v3(u.p), v: v3(u.v), hp: num(u.hp), hpMax: num(u.hpMax), dead: !!u.dead, dying: !!u.dying, gone: !!u.gone,
  landed: !!u.landed, target: null, capTime: null, dims: !!u.dims, sinking: u.sinking ?? null, lastHit: num(u.lastHit), noHit: !!u.noHit, ext: !!u.ext, from: null, home: null, raid: null, phase: null,
  plan: num(u.plan), path: u.path ? u.path.map(p => [p[0], p[1]]) : [], cargo: null, repath: null, air: !!u.air, goal: null, sky: null, yaw: num(u.yaw), dimsL: u.dims ? u.dims.L : null });
function state(W) {
  return {
    time: W.time, econT: W.econT, thinkT: W.thinkT, raidT: W.raidT, transT: W.transT ?? null, freightT: W.freightT ?? null, over: W.over,
    P: { mat: W.P.mat, fuel: W.P.fuel, fuelMax: W.P.fuelMax ?? null }, E: { mat: W.E.mat, fuel: W.E.fuel, bship: W.E.bship },
    researchHold: [...W.researchHold], doctrine: W.doctrine,
    tech: [1, 2].map(s => { const T = W.tech[s]; return T ? { mode: T.mode, done: [...T.done], current: T.current ? { ...T.current } : null, clock: T.clock } : null; }),
    policy: [null, null],
    islands: W.islands.map(I => ({ name: I.name, kind: I.kind, owner: I.owner, owner0: I.owner0, cave: !!I.cave, x: I.x, z: I.z, r: I.r,
      pad: { x: I.pad.x, z: I.pad.z, h: I.pad.h, r: I.pad.r }, cap: I.cap ? { ...I.cap } : null, capBlocked: I.capBlocked ?? null, seen: I.seen,
      lastHit: num(I.lastHit), lostT: num(I.lostT), lostSK: num(I.lostSK), stock: I.stock ?? 0, yard: I.yard ? I.structs.indexOf(I.yard) : null, structs: I.structs.map(sSer) })),
    units: W.units.map(uSer), carrier: id(W.carrier), enemyCarrier: id(W.enemyCarrier), battleship: id(W.battleship), proj: [], defUnits: W.defence.units.size,
  };
}
// the tape
globalThis.__rec = null;
globalThis.__tap = (name, args, run) => {
  const R = globalThis.__rec; if (!R || R.inTap) return run();
  const d0 = R.draws.length; R.inTap = true;
  let res; try { res = run(); } finally { R.inTap = false; }
  R.calls.push({ fn: name, args, d0, d1: R.draws.length,
    res: name === 'buildStructure' ? { r: res.userData.r, h: res.userData.h, setState: !!res.userData.setState } : name === 'makeShip' ? uSer(res) : null });
  return res;
};
const cases = [];
const hooks = [];
for (const cfg of [{ seed: 6, tech: 'all', tmax: 600 }, { seed: 13, tech: 'default', tmax: 600 }]) {
  ids = new WeakMap(); nextId = 1;
  let step = 0;
  await runWar({ ...cfg, blue: 'BALANCED', red: 'DEFAULT', pilot: 'ai', feed: (t, k) => { if (globalThis.__rec) globalThis.__rec.hooks.push({ k: 'feed', a: [t, k ?? 'info'] }); }, hook({ W, z, T }) {
    WW = W;
    const g = Math.random; Math.random = () => { const v = g(); if (globalThis.__rec) globalThis.__rec.draws.push(v); return v; };
    const onO = T.onOwner; T.onOwner = (I, was) => { if (globalThis.__rec) globalThis.__rec.hooks.push({ k: 'onOwner', a: [W.islands.indexOf(I), was] }); return onO(I, was); };
    const record = (name, input, run) => {
      const before = state(W), rec = globalThis.__rec = { draws: [], calls: [], hooks: [] };
      try { run(); } finally { globalThis.__rec = null; }
      cases.push({ name: `${name}.${cases.length}`, input: { ...input, seed: cfg.seed, tech: cfg.tech, carrierStart: z.carrierStart, enemyStart: z.enemyStart }, output: { before, draws: rec.draws, calls: rec.calls, hooks: rec.hooks, after: state(W) } });
    };
    // 1. a reset of the war as it stands
    record('reset', { fn: 'reset' }, () => W.reset());
    cfg.onStepFn = () => {
      step++;
      if (step % 300 !== 150) return;
      // 2. an island changes hands (the war goes on from there)
      const I = r.pick(W.islands), side = r.pick([0, 1, 2].filter(s => s !== I.owner)), how = r.pick(['', 'BY HELICOPTER']);
      if (r() < 0.3) W.E.bship = r.range(0, 100);
      record('setOwner', { fn: 'setOwner', isl: W.islands.indexOf(I), side, how }, () => W.setOwner(I, side, how));
      // 3. a gun on an island (as the commanders order them), an SA-2 battery
      const J = r.pick(W.islands);
      if (r() < 0.5) record('buildAA', { fn: 'buildAA', isl: W.islands.indexOf(J), side: J.owner || 1 }, () => W.__int.buildAA(J, J.owner || 1));
      else { if (r() < 0.5) { const s = J.structs.find(q => q.sam && !q.dead); if (s) { s.dead = true; s.hp = 0; } } record('addSam', { fn: 'addSam', isl: W.islands.indexOf(J) }, () => W.__int.addSam(J)); }
    };
  }, onStep: () => cfg.onStepFn() });
}
report(writeGolden('war/islands.json', { module: 'war:islands', seed: SEED, cases }));
