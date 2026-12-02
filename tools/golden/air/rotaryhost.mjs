#!/usr/bin/env node
// Golden traces for the war's rotorcraft host: game/js/units/air/rotary/rotary.js (R.make, R.update, R.tick) with the
// unit wrappers it builds (ch46unit.js, mv22unit.js, waspunit.js) and the deck / pad loading (embark.js). Rust side:
// native/crates/ngc-air/src/rotary/host.rs, unit.rs, waspunit.rs, embark.rs; test
// native/crates/ngc-air/tests/rotaryhost_golden.rs.
//
//   node tools/golden/air/rotaryhost.mjs
//
// The calls come from real headless wars (tools/sim/headless.mjs: SIM MODE, both CPU commanders, the ground war on;
// a second war with the ground war's hooks taken off the rotary module, so the Marines and troopers hold the pads as
// rotary.js's own squads; a third at a longer frame, so the unit wrappers take two pilot steps a frame). Each kept call
// records the state the call starts from (the unit: the war's record, rotary.js's fields on it, the flight model, the
// pilot, the mission AI, the loading and the deck crew's members; the war's view: the units, the islands, the carriers,
// the player), every die drawn, and a TAPE of what the call asked of other domains in the JS's order, each with its
// arguments, its answer and the dice drawn inside it: the ground under the aircraft (groundY, water, surfVel, deckAt,
// isWater), the war (shoot, feed, boomAt, blast, hear, addScore, pickExpansion), the ground war (hotLZ, landing, the
// casevac's unload), the people (the squad's every call: squad.js is another agent's), the deck crew (naval), the
// models (their builds draw dice), the countermeasures (smokeBlocks, rwrAdd). Then the state after.
// Probes on top of the wars: hits on Sea Knights, Ospreys and WASPs (one engine out, the component model's parts, the
// fall), a live player for the WASPs to hunt.
import { register } from 'node:module';
import { writeGolden, report } from '../lib.mjs';
import { T, tape, id, qids, num, v3 } from './_support/rottape.mjs';   // (the tape, squad.js's squads on it)
import { rotorSnap, bodySnap } from './_support/rotary.mjs';   // (also instruments rb.js: the gear's closure state)

// ------------------------------------------------------------------------------------------------ the tape points
const PATCHES = {
  'units/air/rotary/rotary.js': [
    ['export function createRotary(ctx) {', 'export function createRotary(ctx) { ctx = (globalThis.__rotCtx || (c => c))(ctx);', 1],
    ['const groundY = (x, z) => Math.max(terrainH(x, z), 0, W.deckY(x, z));', "const groundY = (x, z) => __T('g', [x, z], () => Math.max(terrainH(x, z), 0, W.deckY(x, z)));", 1],
    ['water: (x, z) => isWater(x, z) && W.deckY(x, z) < -1e8, surfVel: (x, z) => W.surfVel(x, z) };',
      "water: (x, z) => __T('w', [x, z], () => isWater(x, z) && W.deckY(x, z) < -1e8), surfVel: (x, z) => __T('sv', [x, z], () => W.surfVel(x, z), globalThis.__svSer) };", 1],
    ['return { x, y: W.deckAt(c, x, z), z,', "return { x, y: __T('da', [c === W.carrier ? 1 : 2, x, z], () => W.deckAt(c, x, z)), z,", 1],
    ['vy: W.surfVel(x, z)?.vy || 0,', "vy: __T('sv', [x, z], () => W.surfVel(x, z), globalThis.__svSer)?.vy || 0,", 1],
    ['const p = I.pad; let best = null;', "const p = I.pad, __S = __T('structs', [globalThis.__isl(I)], () => I.structs, a => a.map(s => [s.x, s.z, s.r])); let best = null;", 1],
    ['for (const s of I.structs) if', 'for (const s of __S) if', 1],
    ['if (isWater(wx, wz)) ok = false;', "if (__T('iw', [wx, wz], () => isWater(wx, wz))) ok = false;", 1],
    ['(R.ground && R.ground.hotLZ(I, side, CH46_FOOT, chooseLZ))', "(R.ground && __T('hotLZ', [globalThis.__isl(I), side, 'ch46'], () => R.ground.hotLZ(I, side, CH46_FOOT, chooseLZ), globalThis.__lzSer))", 1],
    ['(R.ground && R.ground.hotLZ(u.target, side, MV22_FOOT, chooseLZ))', "(R.ground && __T('hotLZ', [globalThis.__isl(u.target), side, 'mv22'], () => R.ground.hotLZ(u.target, side, MV22_FOOT, chooseLZ), globalThis.__lzSer))", 1],
    ['R.ground ? R.ground.landing(u, U, side, u.target) : addSquad(U.squad, side, u.target, 9)',
      "R.ground ? __T('landing', [globalThis.__id(u), side, globalThis.__isl(u.target)], () => R.ground.landing(u, U, side, u.target), globalThis.__landSer(U)) : addSquad(U.squad, side, u.target, 9)", 1],
    ['R.ground ? R.ground.landing(u, U, side, u.target) : addSquad(U.squad, side, u.target, 10)',
      "R.ground ? __T('landing', [globalThis.__id(u), side, globalThis.__isl(u.target)], () => R.ground.landing(u, U, side, u.target), globalThis.__landSer(U)) : addSquad(U.squad, side, u.target, 10)", 1],
    ['const spot = sp ? [sp.lx, sp.lz] : null;', 'const spot = sp ? [sp.lx, sp.lz] : null; u.__spot = spot;', 2],
    ['W.pickExpansion ? W.pickExpansion() : null;', "W.pickExpansion ? __T('pick', [], () => W.pickExpansion(), globalThis.__isl) : null;", 1],
    ['return !smokeBlocks(ax, ay, az, bx, by, bz); }', "return !__T('smoke', [ax, ay, az, bx, by, bz], () => smokeBlocks(ax, ay, az, bx, by, bz)); }", 1],
    ['pl.pos.z)) rwrAdd(', 'pl.pos.z)) __rwr(', 1],
    ['scene.add(s.mesh); W.units.push(s);', "scene.add(s.mesh); __T('addUnit', [side, s.p.x, s.p.y, s.p.z, s.hp, s.cd, capTime, globalThis.__isl(I)], () => W.units.push(s), () => globalThis.__id(s));", 1],
    ["const f = Q.figs.find(F => F.st === 'hold' && Math.random() < 0.5) || Q.figs.find(F => F.st === 'hold');",
      "const f = __T('q.shooter', [globalThis.__qid(Q)], () => Q.figs.find(F => F.st === 'hold' && Math.random() < 0.5) || Q.figs.find(F => F.st === 'hold'), F => [F.x, F.y, F.z]);", 1],
    ['R.chooseLZ = chooseLZ;', 'R.__crews = crews; R.chooseLZ = chooseLZ;', 1],
  ],
  'units/air/rotary/ch46unit.js': [
    ["const model = buildCH46Mesh({ modex: o.modex }); o.parent.add(model.group); mergeUnit(model.group, [model], { name: 'ch46' });",
      "const model = __T('model', ['ch46'], () => { const m = buildCH46Mesh({ modex: o.modex }); o.parent.add(m.group); mergeUnit(m.group, [m], { name: 'ch46' }); return m; }, () => null);", 1],
    ["const squad = createSquad({ parent: o.parent, side: 1, n, kind: 'marine', groundY: (x, z) => o.env.groundY(x, z), ear: o.ear });",
      "const squad = __T('squad', [1, n, 'marine'], () => createSquad({ parent: o.parent, side: 1, n, kind: 'marine', groundY: (x, z) => o.env.groundY(x, z), ear: o.ear }), q => globalThis.__qid(q));", 1],
    ['const U = { S, P, model, squad,', 'const U = { __o: o, S, P, model, squad,', 1],
  ],
  'units/air/rotary/mv22unit.js': [
    ["const model = buildMV22Mesh(); o.parent.add(model.group); mergeUnit(model.group, [model], { name: 'mv22' });",
      "const model = __T('model', ['mv22'], () => { const m = buildMV22Mesh(); o.parent.add(m.group); mergeUnit(m.group, [m], { name: 'mv22' }); return m; }, () => null);", 1],
    ["const squad = createSquad({ parent: o.parent, side: 2, n, kind: 'machine', groundY: (x, z) => o.env.groundY(x, z) });",
      "const squad = __T('squad', [2, n, 'machine'], () => createSquad({ parent: o.parent, side: 2, n, kind: 'machine', groundY: (x, z) => o.env.groundY(x, z) }), q => globalThis.__qid(q));", 1],
    ['const U = { S, P, model, squad,', 'const U = { __o: o, S, P, model, squad,', 1],
  ],
  'units/air/rotary/waspunit.js': [
    ["const model = buildWaspMesh(); o.parent.add(model.group); mergeUnit(model.group, [model], { name: 'wasp' });",
      "const model = __T('model', ['wasp'], () => { const m = buildWaspMesh(); o.parent.add(m.group); mergeUnit(m.group, [m], { name: 'wasp' }); return m; }, () => null);", 1],
    ['const U = { S, P, AI, model,', 'const U = { __o: o, S, P, AI, model,', 1],
  ],
  'units/air/rotary/waspmodel.js': [
    ['  return { group: g, animate, MUZZLE, parts:', '  return { __sacc: () => sacc, group: g, animate, MUZZLE, parts:', 1],
  ],
  'units/air/rotary/embark.js': [
    ['const n = U.squad.figs.length,', "const n = __T('q.len', [globalThis.__qid(U.squad)], () => U.squad.figs.length),", 1],
    ['const B = { step: 0, t: 0, chocked: true };', 'const B = { step: 0, t: 0, chocked: true, __m: () => members, __c: () => crew };', 1],
  ],
  'units/naval/deckcrew.js': [
    ['export function createCrew(members, { seed = 5 } = {}) {',
      'export function createCrew(members, opt) { const mk = () => createCrew0(members, opt); return globalThis.__rotCrew ? globalThis.__rotCrew(mk, members, opt) : mk(); }\nfunction createCrew0(members, { seed = 5 } = {}) {', 1],
  ],
  'units/groundwar/casevac.js': [
    ['    U.AI.hooks.unload = (ai, dt) => {\n      const done = prev(ai, dt);\n',
      "    U.AI.hooks.unload = (ai, dt) => {\n      const done = prev(ai, dt), r0 = U.rampT;\n      return __T('cv', [globalThis.__id(u), u.p.x, u.p.z, done, dt], () => __cvRest(ai, dt, done), r => [r, r0, U.rampT]);\n    };\n    U.AI.hooks.unload.__cv = true;\n    const __cvRest = (ai, dt, done) => {\n", 1],
  ],
};
const HEAD_T = "const __T = (n, a, f, s) => globalThis.__rotT ? globalThis.__rotT(n, a, f, s) : f();\n";
const HEAD_RWR = "const __rwr = (...a) => __T('rwr', a, () => rwrAdd(...a));\n";
register('data:text/javascript,' + encodeURIComponent(`
const P = ${JSON.stringify(PATCHES)}, HEAD_T = ${JSON.stringify(HEAD_T)}, HEAD_RWR = ${JSON.stringify(HEAD_RWR)};
export async function load(url, ctx, next) {
  const r = await next(url, ctx);
  for (const tail of Object.keys(P)) {
    if (!url.endsWith('/game/js/' + tail)) continue;
    let s = typeof r.source === 'string' ? r.source : new TextDecoder().decode(r.source);
    for (const [find, rep, want] of P[tail]) {
      const n = s.split(find).length - 1;
      if (n !== want) throw new Error('rotaryhost.mjs: patch found ' + n + ' times (want ' + want + ') in ' + tail + ': ' + JSON.stringify(find));
      s = s.split(find).join(rep);
    }
    return { ...r, source: (tail.endsWith('deckcrew.js') || tail.endsWith('squad.js') ? '' : HEAD_T) + (tail.endsWith('rotary.js') ? HEAD_RWR : '') + s, shortCircuit: true };
  }
  return r;
}`));

const { runWar } = await import('../../sim/headless.mjs');
const RT = await import('../../../game/js/units/air/rotary/rotary.js');

// ------------------------------------------------------------------------------------------------ the recorder
let W = null;
const cids = new WeakMap(); let nc = 0;
const isl = I => (I && W ? (W.islands.indexOf(I) >= 0 ? W.islands.indexOf(I) : null) : null);
globalThis.__isl = isl;
globalThis.__svSer = o => (o ? [o.vx, o.vz, o.w, o.cx, o.cz, o.vy] : null);
globalThis.__lzSer = z => (z ? lzOf(z) : null);
globalThis.__landSer = U => r => ({ id: id(r), cv: !!(U.AI.hooks.unload && U.AI.hooks.unload.__cv) });
const lzOf = z => ({ x: z.x, y: z.y, z: z.z, hdg: num(z.hdg), vx: num(z.vx), vz: num(z.vz), vy: num(z.vy) });
globalThis.__rotCtx = ctx => ({ ...ctx,
  shoot: (...a) => tape('shoot', a.slice(0, 9), () => ctx.shoot(...a), () => null),
  feed: (t, k) => tape('feed', [t, k ?? 'info'], () => ctx.feed(t, k)),
  boomAt: (...a) => tape('boom', a, () => ctx.boomAt(...a)),
  blast: (...a) => tape('blast', a, () => ctx.blast(...a), () => W.units.map(unitView)),
  addScore: n => tape('score', [n], () => ctx.addScore(n)),
  hear: (...a) => tape('hear', a, () => ctx.hear(...a)),
});
const memberOf = p => ({ x: p.x, z: p.z, y: num(p.y), yaw: p.yaw, mode: p.mode, seg: num(p.seg), s: num(p.s), speed: num(p.speed), final: p.final ?? null,
  x0: num(p.x0), z0: num(p.z0), yaw0: num(p.yaw0), path: p.path ? p.path.map(q => [q[0], q[1]]) : null, jersey: p.jersey, hands: !!p.hands });
globalThis.__rotCrew = (mk, members, opt) => {
  const c = ++nc;
  const crew = tape('crew.new', [opt.seed], mk, () => [c, members.map(memberOf)]);
  cids.set(crew, c);
  const up = crew.update;
  crew.update = (dt, time) => tape('crew.update', [c, dt, time], () => up(dt, time), () => members.map(memberOf));
  globalThis.__lastCrew = crew;
  return crew;
};

// ------------------------------------------------------------------------------------------------ snapshots
function tgtOf(t) {
  if (t === undefined || t === null) return null;
  if (t === 'player') return { player: true };
  const ii = W.islands.indexOf(t); if (ii >= 0) return { isl: ii };
  if (t.I && t.kind) return { isl: W.islands.indexOf(t.I), struct: t.I.structs.indexOf(t) };
  return { unit: id(t) };
}
/** A unit as the rotary module reads it: [id, type, kind, side, p | null, v | null, flags (1 dead, 2 dying, 4 gone, 8 a ship, 16 a flight model, 32 rotary), target]. */
const unitView = o => [id(o), o.type, typeof o.kind === 'string' ? o.kind : null, o.side, o.p ? v3(o.p) : null, o.v ? v3(o.v) : null,
  (o.dead ? 1 : 0) | (o.dying ? 2 : 0) | (o.gone ? 4 : 0) | (o.dims ? 8 : 0) | (o.rot && o.rot.S ? 16 : 0) | (o.rot ? 32 : 0), tgtOf(o.target)];
const carrierView = side => {
  const c = side === 1 ? W.carrier : W.enemyCarrier; if (!c) return null;
  return { p: v3(c.p), v: v3(c.v), yaw: c.yaw, w: c.w, att: c.att ? { ...c.att } : null, sinking: c.sinking === undefined ? null : c.sinking, skyUp: !!(c.sky && c.sky.up) };
};
const plView = pl => ({ alive: !!pl.alive, inCave: !!pl.inCave, pos: v3(pl.pos), vel: v3(pl.vel) });
const worldView = (pl, peace) => ({ time: W.time, peace: !!peace, pl: plView(pl), units: W.units.map(unitView), carriers: [carrierView(1), carrierView(2)],
  islands: W.islands.map(I => [I.owner, I.owner0, I.kind === 'hq', !!I.cave, I.name, I.pad.x, I.pad.z, I.pad.h]),
  ground: !!W.rotary.ground, pick: !!W.pickExpansion });
/** -0 kept as the string '-0' in the states the test loads (JSON drops the sign; atan2 and comparisons read it). */
const nz = o => JSON.parse(JSON.stringify(o, (k, v) => (Object.is(v, -0) ? '-0' : v === undefined ? null : v)));
function ch46Snap(S) {
  const s = { payload: S.payload, fuelKg: S.fuelKg, omega: S.omega, gov: S.gov, xmsn: S.xmsn, eng: S.eng.map(e => ({ ...e })), c: { ...S.c }, sas: S.sas, lct: S.lct, ias: S.ias, vz: S.vz,
    agl: S.agl, landed: S.landed, torque: S.torque, power: S.power, dead: S.dead || '', rho: S.rho, vib: S.vib, rf: rotorSnap(S.rf), ra: rotorSnap(S.ra), body: bodySnap(S.body), events: [...S.events] };
  for (const k of ['govI', 'live', 'pAvail']) if (S[k] !== undefined) s[k] = S[k];
  s.mods = S.mods ? { ...S.mods } : null;
  return s;
}
function mv22Snap(S) {
  const s = { payload: S.payload, fuelKg: S.fuelKg, omega: S.omega, eng: S.eng.map(e => ({ ...e })), nac: S.nac, nacCmd: S.nacCmd, gear: S.gear, gearCmd: S.gearCmd, flap: S.flap,
    c: { ...S.c }, ias: S.ias, alpha: S.alpha, beta: S.beta, agl: S.agl, landed: S.landed, power: S.power, torque: S.torque, dead: S.dead || '', rho: S.rho,
    wingL: S.wingL, download: S.download, rpmCmd: S.rpmCmd, kH: S.kH, thGov: S.thGov, rR: rotorSnap(S.rR), rL: rotorSnap(S.rL), body: bodySnap(S.body), events: [...S.events] };
  for (const k of ['th75', 'osI', 'govI', 'live']) if (S[k] !== undefined) s[k] = S[k];
  s.mods = S.mods ? { ...S.mods } : null;
  return s;
}
function waspSnap(S) {
  const s = { thrust: S.thrust, power: S.power, vf: S.vf, lipM: S.lipM, momDrag: S.momDrag, agl: S.agl, landed: S.landed, dead: S.dead || '', rho: S.rho, ductShare: S.ductShare,
    thrCmd: S.thrCmd, sas: S.sas, c: { ...S.c }, body: bodySnap(S.body), events: [...S.events] };
  if (S.extra !== undefined) s.extra = S.extra;
  s.mods = S.mods ? { ...S.mods } : null;
  return s;
}
const tAiSnap = AI => {
  const s = { phase: AI.phase, t: AI.t, tAll: AI.tAll, cmd: { ...AI.cmd }, ta: { ...AI.ta }, log: AI.log.map(l => [...l]), gateOff: !!AI.gateOff, woLog: (AI.woLog || []).map(l => [...l]) };
  for (const k of ['chk', 'waveoffs', 'woHdg', 'c0']) if (AI[k] !== undefined) s[k] = AI[k];
  if (AI.why !== undefined) s.why = AI.why;
  s.spot = AI.spot ? { ...AI.spot } : null;
  s.landedAt = AI.landedAt ? { ...AI.landedAt } : null;
  return s;
};
const wAiSnap = AI => {
  const s = { mode: AI.mode, t: AI.t, cmd: { ...AI.cmd }, fire: AI.fire, aimOk: AI.aimOk, sweep: AI.sweep, look: AI.look ?? null, pass: AI.pass ? { ...AI.pass } : null, hide: AI.hide ? { ...AI.hide } : null,
    o: { id: AI.o.id ?? null, slot: AI.o.slot ?? null, slots: AI.o.slots ?? null, home: AI.o.home ?? null } };
  return s;
};
const poseOf = g => {
  if (g.scale.x !== 1 || g.scale.y !== 1 || g.scale.z !== 1) throw new Error('a rotary model with a scale');
  return { p: v3(g.position), q: [g.quaternion.x, g.quaternion.y, g.quaternion.z, g.quaternion.w] };
};
function transportU(u, U) {
  const ch = u.kind === 'ch46', B = U.embark;
  const o = { S: ch ? ch46Snap(U.S) : mv22Snap(U.S), AI: tAiSnap(U.AI), ramp: U.ramp, rampT: U.rampT, unloadT: U.unloadT, deployed: U.deployed, time: U.time, dead: U.dead || '', ev: U.ev ?? null,
    parked: !!U.parked, squadExternal: !!U.squadExternal, squad: qids.get(U.squad) ?? null, pad: [U.__o.pad.x, U.__o.pad.z], pose: poseOf(U.model.group), cv: !!(U.AI.hooks.unload && U.AI.hooks.unload.__cv),
    embark: B ? { step: B.step, t: B.t, chocked: B.chocked, members: B.__m() ? B.__m().map(memberOf) : null, crew: B.__c() ? cids.get(B.__c()) ?? null : null } : null };
  if (ch) Object.assign(o, { P: { i: { ...U.P.i }, ctl: { ...U.P.ctl }, thT: U.P.thT, phT: U.P.phT, rT: U.P.rT, cMax: U.P.cMax ?? null }, engines: U.engines, gunAim: U.gunAim ? v3(U.gunAim) : null, gunFiring: !!U.gunFiring });
  else Object.assign(o, { P: { i: { ...U.P.i }, ctl: { ...U.P.ctl }, thT: U.P.thT, phT: U.P.phT, nacT: U.P.nacT, k: U.P.k, cMax: U.P.cMax ?? null }, fold: U.fold, folding: !!U.folding, parkT: U.parkT ?? null });
  return o;
}
function waspU(U) {
  return { S: waspSnap(U.S), P: { i: { ...U.P.i }, ctl: { ...U.P.ctl }, thT: U.P.thT, phT: U.P.phT, rT: U.P.rT }, AI: wAiSnap(U.AI), cd: U.cd, burst: U.burst, firing: U.firing, sacc: U.model.__sacc(),
    target: U.target ? { x: U.target.x, y: U.target.y, z: U.target.z, vx: U.target.vx, vy: U.target.vy, vz: U.target.vz } : null, dead: U.dead || '', ev: U.ev ?? null, pose: poseOf(U.model.group) };
}
function unitSnap(u) {
  const C = u.cdm;
  const o = { id: id(u), type: u.type, kind: u.kind ?? null, side: u.side, p: v3(u.p), v: v3(u.v), yaw: u.yaw, hp: u.hp, hpMax: u.hpMax, r: u.r, cd: u.cd, ph: num(u.ph), state: u.state ?? null,
    landed: !!u.landed, dead: !!u.dead, dying: !!u.dying, gone: !!u.gone, stowed: !!u.stowed, target: tgtOf(u.target), raid: tgtOf(u.raid), home: Array.isArray(u.home) ? [...u.home] : null,
    reinforce: !!u.reinforce, phase: typeof u.id === 'number' ? u.id : null, retarget: num(u.retarget), ambush: !!u.ambush, dieT: num(u.dieT), crashWhy: u.crashWhy ?? null, hadTgt: !!u._hadTgt,
    lz: u.lz ? lzOf(u.lz) : null, lp: u._lp ? v3(u._lp) : null, engHit: !!u.engHit, crashing: !!u.crashing, crashT: num(u.crashT), catastrophic: !!u.catastrophic, crashed: !!u.crashed,
    cdm: C ? { hp: { ...C.hp }, sys: { ecl: [...C.sys.ecl], afcs: C.sys.afcs, sas: C.sys.sas }, lastHp: C.lastHp, fireT: C.fireT, D: { fire: [...C.D.fire], fireT: [...C.D.fireT], bottles: C.D.bottles, events: C.D.events.map(e => ({ ...e })), syncGone: C.D.syncGone } } : null,
    gT: num(u.gT), gB: num(u.gB), gC: num(u.gC), gTgt: u.gTgt ? id(u.gTgt) : null, squadUnit: u.squadUnit ? id(u.squadUnit) : null, capTime: num(u.capTime), spot: u.__spot ?? null,
    squad: u.type === 'squad' ? qids.get(u.squad) ?? null : null };
  const U = u.rot;
  if (U && U.S) o.U = u.kind === 'wasp' ? waspU(U) : transportU(u, U);
  return o;
}
/** What the unit holds that the war's list may no longer show: units taken out of W.units (ghosts), raided structures. */
function heldOf(u) {
  const ghosts = [], structs = [];
  for (const t of [u.target, u.raid, u.gTgt]) {
    if (!t || typeof t !== 'object') continue;
    if (t.I && t.kind) { const S = t; structs.push([W.islands.indexOf(S.I), S.I.structs.indexOf(S), S.x, num(S.y), S.z, num(S.h), !!S.dead, !!S.gone, S.side ?? null]); }
    else if (W.islands.indexOf(t) < 0 && !W.units.includes(t)) ghosts.push(unitView(t));
  }
  return { ghosts, structs };
}
const rotState = () => ({ crews: W.rotary.__crews.map(id), squads: W.rotary.squads.map(s => ({ q: qids.get(s.Q) ?? null, u: id(s.u), I: isl(s.I), side: s.side, t: s.t, gone: !!s.gone })),
  had: W.units.filter(u => u.rot && u.kind === 'wasp').map(u => [id(u), !!u._hadTgt]) });

// ------------------------------------------------------------------------------------------------ the wars
const cases = [];
const stats = { make: 0, update: {}, tick: 0, seen: 0 };
function war(name, cfg, opt = {}) {
  const c = { name, input: { seed: cfg.seed, dt: cfg.dt ?? 1 / 30, waspTune: { ...RT.WASP_TUNE } }, make: [], update: [], tick: [] }; cases.push(c);
  const per = new Map();   // unit id -> { n, phase, kept, shoot }
  let ticks = 0, probeT = 0;
  const hook = ({ W: w }) => {
    W = w; const R = w.rotary;
    if (opt.noGround) R.ground = null;
    // every die drawn during a recorded call, in order
    const rnd0 = Math.random; Math.random = () => { const x = rnd0(); if (T.rec) T.rec.dice.push(x); return x; };
    const mk = R.make, up = R.update, tk = R.tick;
    R.make = (type, side, x, y, z, extra = {}) => {
      const before = nz({ world: worldView({ alive: false, inCave: false, pos: { x: 0, y: -1000, z: 0 }, vel: { x: 0, y: 0, z: 0 } }, w.peace), rot: rotState() });
      T.rec = { tape: [], dice: [] };
      const u = mk(type, side, x, y, z, extra);
      const rec = T.rec; T.rec = null;
      const nid = u ? id(u) : null;
      c.make.push({ args: [type, side, x, y, z, tgtOf(extra.target), !!extra.reinforce], id: nid, before, tape: rec.tape, dice: rec.dice, after: u ? unitSnap(u) : null, rot: rotState() });
      stats.make++;
      return u;
    };
    R.update = (u, dt, pl, peace) => {
      // probes: the war's hits and the player, between frames
      probe(w, u, c, opt);
      const pl2 = opt.player && u.kind === 'wasp' && w.time > opt.player[0] && w.time < opt.player[1] ? livePlayer(w, u) : pl;
      const before = nz({ unit: unitSnap(u), world: worldView(pl2, peace), held: heldOf(u) });
      const k = id(u), s = per.get(k) || { n: 0, ph: 0, shoot: 0, cv: 0, sq: 0, fire: 0 }; per.set(k, s);
      const ph0 = u.rot && u.rot.AI ? (u.rot.AI.phase ?? u.rot.AI.mode) : null, f0 = [!!u.engHit, !!u.dying, !!u.crashing, !!u.dead, u.hp, id(u.gTgt)];
      T.rec = { tape: [], dice: [] };
      const r = up(u, dt, pl2, peace);
      const rec = T.rec; T.rec = null;
      const ph1 = u.rot && u.rot.AI ? (u.rot.AI.phase ?? u.rot.AI.mode) : null, f1 = [!!u.engHit, !!u.dying, !!u.crashing, !!u.dead, u.hp, id(u.gTgt)];
      const names = new Set(rec.tape.map(e => e[0]));
      let keep = s.n < 3 || s.n % (opt.every ?? 240) === 0 || (ph0 !== ph1 && s.ph++ < (u.kind === "wasp" ? 6 : 24)) || String(f0) !== String(f1) || (u.crashing && s.n % 10 === 0);
      for (const nm of ['feed', 'blast', 'landing', 'pick', 'hotLZ', 'boom', 'addUnit', 'q.deploy', 'q.stick', 'q.embark', 'q.boardNow', 'q.hit', 'q.killAll', 'q.garrison', 'crew.new', 'score']) if (names.has(nm)) keep = true;
      if (names.has('shoot') && s.shoot < 4) { keep = true; s.shoot++; }
      if (names.has('q.shooter') && s.fire < 6) { keep = true; s.fire++; }
      if (names.has('cv') && s.cv < 4 && s.n % 8 === 0) { keep = true; s.cv++; }
      if (names.has('rwr') && s.sq < 6) { keep = true; s.sq++; }
      if (u.type === 'squad' && s.n % 90 === 0) keep = true;
      if (u.rot && u.rot.embark && ph0 === 'spool' && s.n % 90 === 0) keep = true;
      s.n++; stats.seen++;
      if (keep) { c.update.push({ id: k, dt, before, tape: rec.tape, dice: rec.dice, ret: r, after: unitSnap(u) }); stats.update[u.kind || u.type] = (stats.update[u.kind || u.type] || 0) + 1; }
      return r;
    };
    R.tick = dt => {
      const before = nz({ rot: rotState(), world: worldView({ alive: false, inCave: false, pos: { x: 0, y: -1000, z: 0 }, vel: { x: 0, y: 0, z: 0 } }, w.peace),
        crewUnits: R.__crews.map(u => ({ id: id(u), embark: !!u.rot.embark, squad: qids.get(u.rot.squad) ?? null })) });
      T.rec = { tape: [], dice: [] };
      tk(dt);
      const rec = T.rec; T.rec = null;
      const after = rotState();
      const tn = new Set(rec.tape.map(e => e[0]));
      const keep = ticks < 3 || ticks % 600 === 0 || ['q.garrison', 'q.killAll', 'q.setState', 'q.dispose'].some(n => tn.has(n)) || JSON.stringify(after.crews) !== JSON.stringify(before.rot.crews) || JSON.stringify(after.squads.map(q => [q.q, q.gone])) !== JSON.stringify(before.rot.squads.map(q => [q.q, q.gone])) || (R.squads.length && ticks % 450 === 0);
      ticks++;
      if (keep) { c.tick.push({ dt, before, tape: rec.tape, dice: rec.dice, after }); stats.tick++; }
    };
  };
  return runWar({ ...cfg, hook });
}
// a player for the WASPs to hunt: 140 m off the first one, closing at 30 m/s
function livePlayer(w, u) {
  const P = livePlayer.P || (livePlayer.P = { alive: true, inCave: false, pos: { x: 0, y: 0, z: 0 }, vel: { x: 0, y: 0, z: 0 }, at: null });
  if (!P.at) P.at = { x: u.p.x + 180, y: u.p.y + 10, z: u.p.z + 60, t: w.time };
  const t = w.time - P.at.t;
  P.pos = { x: P.at.x - 30 * t * 0.9, y: P.at.y, z: P.at.z - 30 * t * 0.3 }; P.vel = { x: -27, y: 0, z: -9 };
  return { ...P, pos: new (globalThis.__V3)(P.pos.x, P.pos.y, P.pos.z), vel: new (globalThis.__V3)(P.vel.x, P.vel.y, P.vel.z) };
}
// hits between frames as the war deals them
function probe(w, u, c, opt) {
  if (!opt.probes || u.dead) return;
  const P = opt.probes, k = id(u);
  P.done ||= new Set();
  const once = (tag, f) => { if (!P.done.has(tag)) { P.done.add(tag); f(); } };
  const ph = u.rot && u.rot.AI ? u.rot.AI.phase : null;
  if (u.kind === 'ch46' && ph === 'transit' && w.time > P.ch46Hits) once('ch46-hits', () => { u.hp -= 3.4; P.hitCh = k; });
  if (u.kind === 'ch46' && P.hitCh === k && ph === 'transit' && w.time > P.ch46Hits + 6) once('ch46-engine', () => { u.hp = u.hpMax * 0.45; });
  if (u.kind === 'ch46' && P.hitCh === k && w.time > P.ch46Hits + 25) once('ch46-down', () => { u.dying = true; });
  if (u.kind === 'mv22' && ph === 'transit' && w.time > P.mv22Hits) once('mv22-engine', () => { u.hp = u.hpMax * 0.4; P.hitMv = k; });
  if (u.kind === 'mv22' && P.hitMv === k && w.time > P.mv22Hits + 20) once('mv22-down', () => { u.dying = true; });
  // a WASP put beside a Sea Knight on its way in, a little below it: the door gunners' target (placed from outside:
  // the WASP's flight model follows)
  if (u.kind === 'wasp' && P.guns && !P.done.has('guns') && w.time > P.guns) {
    const ch = w.units.find(o => o.kind === 'ch46' && !o.dead && !o.dying && o.rot && o.rot.AI && (o.rot.AI.phase === 'descend' || (o.rot.AI.phase === 'transit' && o.rot.AI.cmd.dist < 450)));
    if (ch) { P.done.add('guns'); u.p.set(ch.p.x + 90, ch.p.y - 5, ch.p.z + 20); u.v.set(0, 0, 0); }
  }
  if (u.kind === 'wasp' && w.time > P.waspHit) once('wasp-hurt', () => { u.hp = u.hpMax * 0.5; P.hitW = k; });
  if (u.kind === 'wasp' && P.hitW === k && w.time > P.waspHit + 8) once('wasp-down', () => { u.dying = true; });
}

const THREE = await import('../../../game/vendor/three.module.min.js');
globalThis.__V3 = THREE.Vector3;
const t0 = Date.now();
await war('war-seed1', { seed: 1, tmax: 900 }, { probes: { ch46Hits: 200, mv22Hits: 420, waspHit: 330, guns: 450 }, player: [140, 175] });
await war('no-ground-war', { seed: 3, tmax: 700 }, { noGround: true, every: 400 });
await war('long-frames', { seed: 5, tmax: 300, dt: 0.05 }, { every: 400 });
console.error(`rotaryhost: ${stats.make} make, ${JSON.stringify(stats.update)} update (of ${stats.seen}), ${stats.tick} tick; ${((Date.now() - t0) / 1000).toFixed(0)} s`);
report(writeGolden('air/rotaryhost.json', { module: 'rotary+ch46unit+mv22unit+waspunit+embark', seed: 1, cases }));
