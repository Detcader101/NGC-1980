#!/usr/bin/env node
// Golden traces for war.js's ship side: makeShip (the builders, the defence refit and its guns' dice, the motion's
// seed), sailShip (sinking, navalTick and the damage model on the war's dice, the course, the shore guard, the seaway
// at the ship's position; the SKY CARRIER: flySky, skyVisuals' dice, skyFall, skyRefit, hullFloor), the ships' phase of
// W.update (the shove between hulls, the deck velocity), W.deckY / shipAt / surfVel / deckAt. Rust side:
// native/crates/ngc-naval/src/navy.rs, test tests/navy.rs.
//
//   node tools/golden/naval/navy.mjs
//
// Real headless wars (tools/sim/headless.mjs) with war.js tapped by a loader patch (the oracle file is not changed;
// the exporter fails if a patch point moves): every die drawn inside a tapped call, every terrainH query with its
// answer, checkShip's calls (the war's: their dice span and what they did to the ship), the feed. Each sailShip is
// recorded with the ship's whole state before and after and the sea it rides (one step from the JS's state). Forced
// scenarios on the way: the sky refit and flight (autopilot over the islands, manual levers, scraping), hits into the
// ships' damage models, a freighter sunk, the sky carrier shot down.
import { register } from 'node:module';
import { writeGolden, report, sampler } from '../lib.mjs';

register('data:text/javascript,' + encodeURIComponent(`
const patch = (src, a, b) => { if (!src.includes(a)) throw new Error('navy.mjs exporter: patch point not found: ' + a); return src.split(a).join(b); };
export async function load(u, c, n) {
  const r = await n(u, c);
  if (!u.endsWith('/game/js/war.js')) return r;
  let src = typeof r.source === 'string' ? r.source : new TextDecoder().decode(r.source);
  src = patch(src, 'const { scene, fx, sfx, terrainH, isWater, nav } = ctx;', 'const { scene, fx, sfx, isWater, nav } = ctx; const terrainH = (x, z) => { const h = ctx.terrainH(x, z); if (globalThis.__th) globalThis.__th(x, z, h); return h; };');
  src = patch(src, 'function makeShip(type, side, x, z, yaw) {', 'function makeShip(type, side, x, z, yaw) { return globalThis.__tapMake ? globalThis.__tapMake([type, side, x, z, yaw], W, () => makeShip__(type, side, x, z, yaw)) : makeShip__(type, side, x, z, yaw); }\\n  function makeShip__(type, side, x, z, yaw) {');
  src = patch(src, 'function sailShip(u, dt) {', 'function sailShip(u, dt) { return globalThis.__tapSail ? globalThis.__tapSail(u, dt, W, () => sailShip__(u, dt)) : sailShip__(u, dt); }\\n  function sailShip__(u, dt) {');
  src = patch(src, 'function checkShip(u) {', 'function checkShip(u) { return globalThis.__tapCheck ? globalThis.__tapCheck(u, () => checkShip__(u)) : checkShip__(u); }\\n  function checkShip__(u) {');
  src = patch(src, "    lap?.('war.ships');", "    lap?.('war.ships'); if (globalThis.__shipsDone) globalThis.__shipsDone(W, dt);");
  src = patch(src, '    // Finish the deck motion before aircraft use it', '    if (globalThis.__shipsStart) globalThis.__shipsStart(W, dt);\\n    // Finish the deck motion before aircraft use it');
  src = patch(src, 'W.sim = { makeAir, buildAA, makeShip, launchPoint, nearestLaunch, end, COST };', 'W.sim = { makeAir, buildAA, makeShip, launchPoint, nearestLaunch, end, COST }; W.__nav = { shipDmg, checkShip, makeShip, toLocal };');
  return { ...r, source: src, shortCircuit: true };
}`));

const { runWar } = await import('../../sim/headless.mjs');
const SEED = 19800104;
const r = sampler(SEED);

let ids = new WeakMap(), nextId = 1;
const id = o => { if (!o || typeof o !== 'object') return null; if (!ids.has(o)) ids.set(o, nextId++); return ids.get(o); };
const v3 = p => [p.x, p.y, p.z];
const num = v => (typeof v === 'number' && Number.isFinite(v)) ? v : null;
const comp = c => ({ i: c.i, u: c.u, th: c.th, ph0: c.ph0, ph: c.ph, w: c.w, k: c.k, kg: c.kg, a: c.a, dir: c.dir, dx: c.dx, dz: c.dz });
const seaDump = s => ({ ss: s.ss, hs: s.hs, tp: s.tp, name: s.name, dir: s.dir, n: s.n, t: s.t, live: s.comps.length, all: (s._all || s.comps).map(comp) });
const dmgDump = N => { const s = N.state; return { plants: s.plants.slice(), steering: s.steering, jamDir: s.jamDir, comp: s.comp.map(c => ({ ...c })), fires: s.fires.map(f => ({ ...f })), sunk: s.sunk, speedK: s.speedK, steerK: s.steerK, jam: s.jam, list: s.list, trim: s.trim, settle: s.settle, events: s.events.map(e => ({ ...e })) }; };
const skyDump = S => S ? { refit: S.refit, up: S.up, deploy: S.deploy, spin: S.spin, tel: S.tel, helmIn: S.helmIn, lift: S.lift, telV: S.telV, helmV: S.helmV, liftV: S.liftV, yawRate: S.yawRate, vy: S.vy, pitch: S.pitch, roll: S.roll,
  manual: !!S.manual, hold: S.hold, scrapeT: S.scrapeT, lastV: S.lastV ?? null, washT: S.washT ?? null, falling: !!S.falling, fallen: !!S.fallen } : null;
const shipSer = (u, full = false) => {
  const mo = u.mo, P = u.parts;
  return {
    id: id(u), type: u.type, side: u.side, p: v3(u.p), v: v3(u.v), yaw: u.yaw, w: u.w, speed: u.speed, max: u.max, hp: u.hp, hpMax: u.hpMax, sinking: u.sinking ?? null, gone: !!u.gone, ext: !!u.ext,
    lastHit: num(u.lastHit), path: u.path.map(p => [p[0], p[1]]), wakeT: u.wakeT, launchT: u.launchT, sky: skyDump(u.sky), att: { ...u.att }, frameP: u._frameP ? v3(u._frameP) : null,
    mo: { heave: mo.heave, pitch: mo.pitch, roll: mo.roll, vHeave: mo.vHeave, vPitch: mo.vPitch, vRoll: mo.vRoll, heel: mo.heel, trim: mo.trim, t: mo.t, ph: mo.ph.slice() },
    dmg: u.dmgN ? dmgDump(u.dmgN) : null,
    lifts: P.lifts ? P.lifts.map(l => ({ y: l.y, target: l.target, moving: l.moving })) : null, jbd: P.jbdK ?? null,
    turrets: P.turrets ? P.turrets.map(t => ({ heat: t.userData.heat, cz: t.userData.barrels.position.z })) : null,
    guns: !full ? undefined : u.guns.map(g => ({ hp: g.hp, max: g.max, dead: !!g.dead, cd: g.cd, range: g.range, def: g.def ? { type: g.def.type, scanT: g.def.scanT, flakT: g.def.flakT, mslCd: g.def.mslCd, radarA: g.def.radarA } : null, pos: v3(g.mesh.position), yaw: g.mesh.rotation.y })),
    wturrets: !full ? undefined : u.turrets ? u.turrets.map(t => ({ cd: t.cd, z: t.mesh.position.z, ry: t.mesh.rotation.y })) : [],
  };
};
// ---- the taps
let R = null;    // the recording of the call in progress: { draws, th, checks, feed }
let PH = null;   // the probe in progress: its sails, the terrain queries outside them (the shove's)
let probe = false;
const recOn = () => (R = { draws: [], th: [], checks: [], feed: [] });
globalThis.__th = (x, z, h) => { if (R) R.th.push([x, z, h]); else if (PH) PH.th.push([x, z, h]); };
globalThis.__tapCheck = (u, run) => {
  if (!R) return run();
  const d0 = R.draws.length, before = { hp: u.hp, sinking: u.sinking ?? null };
  const res = run();
  R.checks.push({ id: id(u), d0, d1: R.draws.length, before, after: { hp: u.hp, sinking: u.sinking ?? null, path: u.path.map(p => [p[0], p[1]]), gone: !!u.gone } });
  return res;
};
const cases = [], makes = [];
let nProbe = 0, nSail = 0, nShove = 0;
let recording = false;   // (W.reset's two carriers are made before the dice are watched: not recorded)
globalThis.__tapMake = (args, W, run) => {
  if (!recording) return run();
  const outer = R, rec = recOn(), n0 = W.units.length, sea = seaDump(W.sea);
  let u; try { u = run(); } finally { R = outer; }
  if (outer) outer.draws.push(...rec.draws);
  makes.push({ name: `make.${makes.length}`, input: { args, nUnits: n0, sea, id: id(u) }, output: { ship: shipSer(u, true), draws: rec.draws } });
  return u;
};
globalThis.__tapSail = (u, dt, W, run) => {
  if (!PH || (PH.only && !PH.only(u))) return run();
  const before = shipSer(u);
  recOn(); let res; try { res = run(); } finally { const rec = R; R = null; PH.sails.push({ before, after: shipSer(u), draws: rec.draws, th: rec.th, checks: rec.checks, feed: rec.feed }); PH.th = []; nSail++; }
  return res;
};
globalThis.__shipsStart = (W, dt) => { if (probe) PH = { dt, time: W.time, carrier: id(W.carrier), sea: seaDump(W.sea), sails: [], th: [], only: probe === true ? null : probe }; };
globalThis.__shipsDone = (W, dt) => {
  if (!PH) return;
  const ships = W.units.filter(u => u.dims);
  // the deck queries, on the frame's final state: round each ship, and a few anywhere
  const q = [];
  for (const u of ships) for (let k = 0; k < 24; k++) {
    const a = r.range(0, 6.283), d = r.range(0, 75), x = u.p.x + Math.cos(a) * d, z = u.p.z + Math.sin(a) * d, skip = r() < 0.2 ? r.int(1, 2) : 0;
    const sv = W.surfVel(x, z), sa = W.shipAt(x, z);
    q.push({ x, z, skip, deckY: W.deckY(x, z, skip), shipAt: sa ? id(sa) : null, surfVel: sv ? { ...sv } : null, deckAt: W.deckAt(u, x, z), u: id(u) });
  }
  cases.push({ name: `probe.${nProbe++}`, input: { dt: PH.dt, time: PH.time, carrier: PH.carrier, sea: PH.sea }, steps: PH.sails,
    output: PH.only ? null : { shoveTh: PH.th, ships: ships.map(u => shipSer(u)), queries: q } });
  if (PH.th.length) nShove++;
  PH = null; probe = false;
};

for (const cfg of [{ seed: 7, tech: 'all', tmax: 330, sky: true }, { seed: 21, tech: 'default', tmax: 330, sky: false }]) {
  ids = new WeakMap(); nextId = 1;
  let step = 0;
  const feedHook = (t, k) => { if (R) R.feed.push([t, k ?? 'info']); };
  await runWar({ ...cfg, blue: 'BALANCED', red: 'DEFAULT', pilot: 'ai', feed: feedHook, hook({ W }) {
    const g = Math.random; Math.random = () => { const v = g(); if (R) R.draws.push(v); return v; };
    recording = true;
    // makeShip for every builder, recorded, then taken out of the war again
    for (const [t, s] of [['carrier', 1], ['carrier', 2], ['freighter', 2], ['battleship', 2]]) {
      const u = W.__nav.makeShip(t, s, r.range(-3000, 3000), r.range(-3000, 3000), r.range(-3, 3));
      W.units.splice(W.units.indexOf(u), 1); if (u.mesh.parent) u.mesh.parent.remove(u.mesh);
    }
  }, onStep(W) {
    step++;
    const C = W.carrier, K = W.enemyCarrier;
    // forced scenarios: the sky refit and flight, damage, a freighter sunk, the sky carrier shot down
    if (cfg.sky && step === 150 && C) W.upgradeCarrier({ free: true, instant: true });
    if (cfg.sky && step === 600 && C && C.sky) { const I = W.islands[3]; C.path = [[I.x, I.z]]; C.goal = null; }
    if (cfg.sky && step >= 1500 && step < 2400 && C && C.sky && C.sky.up) { C.sky.manual = true; C.sky.tel = 0.6; C.sky.helmIn = step < 2000 ? 0.5 : -0.4; C.sky.lift = step < 1900 ? -1 : 0.3; }
    if (cfg.sky && step === 2400 && C && C.sky) { C.sky.manual = false; const I = W.islands[0]; C.path = [[I.x, I.z]]; C.sky.hold = 5; }
    if (step === 100 && K) for (let k = 0; k < 3; k++) W.__nav.shipDmg(K).hit(0.15 + 0.05 * k, null);
    if (!cfg.sky && step === 700 && C) for (let k = 0; k < 2; k++) W.__nav.shipDmg(C).hit(0.3, [-10, -1, -100]);
    if (W.over && !cfg.ended) { cfg.ended = true; console.error(`war seed ${cfg.seed} over at step ${step}: ${W.over.result} ${W.over.why}`); }
    // a freighter (or the LEVIATHAN) sunk; a freighter shoved off the KRAKEN; the sky carrier put low over an island
    // (it scrapes); the sky carrier shot down (sinking set as checkShip sets it: the war's end would stop the run)
    let force = 0;
    const other = () => W.units.find(u => u.dims && !u.gone && !u.dead && u !== C && u !== K && u.sinking === undefined);
    if (step === 3000 || step === 6000) { const f = other(); if (f) { f.hp = 0; W.__nav.checkShip(f); } }
    if (!cfg.sky && (step === 2000 || step === 5000) && C) { const K = C; const f = other(); if (f) { f.p.set(K.p.x + 30, f.p.y, K.p.z + 10); f.path = []; force = 40; } }
    if (cfg.sky && step === 2600 && C && C.sky && C.sky.up) { const I = W.islands[2]; C.p.set(I.pad.x, I.pad.h + 14, I.pad.z); C.sky.manual = true; C.sky.lift = -1; C.sky.tel = 0.3; }
    if (cfg.sky && step === 3400 && C && C.sky) { C.sky.manual = false; C.path = []; C.sky.hold = 40; }
    if (cfg.sky && step === 8000 && C && C.sky && C.sky.up) { C.hp = 0; C.sinking = 0; C.path = []; }
    // the next step is a probe: every 60th, and every 10th while the sky carrier flies or a ship sinks
    // every 150th step all ships (the phase and the deck queries too); every 15th the busy ones alone (the sky carrier
    // flying, a ship sinking, two hulls overlapping)
    const near = u => W.units.some(o => o !== u && o.dims && o.sinking === undefined && Math.hypot(o.p.x - u.p.x, o.p.z - u.p.z) < (o.dims.L + u.dims.L) * 0.42);
    const busy = u => !!u.sky || u.sinking !== undefined || (u.dims && near(u));
    probe = step % 150 === 0 ? true : step % 15 === 0 && W.units.some(u => u.dims && busy(u)) ? busy : false;
    if (step % 15 === 0 && W.units.some(u => u.dims && u.sinking === undefined && near(u))) probe = true;
    if (force > 0 || cfg.force > 0) { cfg.force = (force || cfg.force) - 1; if (cfg.force % 4 === 0) probe = true; }
  } });
  recording = false;
}
cases.unshift(...makes);
console.error(`navy: ${makes.length} makeShip, ${nProbe} probes, ${nSail} sails, ${nShove} shoves`);
report(writeGolden('naval/navy.json', { module: 'war.js ship side (makeShip, sailShip, the ships phase, deckY / shipAt / surfVel / deckAt)', seed: SEED, cases }));
