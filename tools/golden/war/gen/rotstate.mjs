// Shared by the war's exporters (not an exporter itself), eighth pass: the rotary module (units/air/rotary/rotary.js
// and the unit wrappers) inside a whole W.update. Its state as tools/golden/air/rotaryhost.mjs records it (the same
// snapshot shapes: native/crates/ngc-air/tests/rothost/mod.rs loads them), and the TAPE of what a ROT.make / ROT.update /
// ROT.tick asks of the domains the war port does not answer itself (the people's squads, the naval deck crew, the
// models' builds) and of the war (shoot, feed, blast, the ground war's hooks: checked, the port makes them itself).
// The ground under the aircraft, the decks and the smoke are not on the tape: the port answers them (the zone, the
// naval port, the defence's countermeasures).
//
// Import before any game module (after tools/golden/air/_support/rottape.mjs, which wraps squad.js's squads).
// Rust side: native/crates/ngc-war/src/rotwar.rs, tests/update.rs.
import { register } from 'node:module';
import { T, tape, qids } from '../../air/_support/rottape.mjs';
import { rotorSnap, bodySnap } from '../../air/_support/rotary.mjs';   // (also instruments rb.js: the gear's closure state)

// ------------------------------------------------------------------------------------------------ the tape points
// (rotaryhost.mjs's, but the ground queries: groundY, water, surfVel, deckAt, isWater, the structures, smokeBlocks)
const PATCHES = {
  'units/air/rotary/rotary.js': [
    ['export function createRotary(ctx) {', 'export function createRotary(ctx) { ctx = (globalThis.__rotCtx || (c => c))(ctx);', 1],
    ['(R.ground && R.ground.hotLZ(I, side, CH46_FOOT, chooseLZ))', "(R.ground && __T('hotLZ', [globalThis.__isl(I), side, 'ch46'], () => R.ground.hotLZ(I, side, CH46_FOOT, chooseLZ), globalThis.__lzSer))", 1],
    ['(R.ground && R.ground.hotLZ(u.target, side, MV22_FOOT, chooseLZ))', "(R.ground && __T('hotLZ', [globalThis.__isl(u.target), side, 'mv22'], () => R.ground.hotLZ(u.target, side, MV22_FOOT, chooseLZ), globalThis.__lzSer))", 1],
    ['R.ground ? R.ground.landing(u, U, side, u.target) : addSquad(U.squad, side, u.target, 9)',
      "R.ground ? __T('landing', [globalThis.__id(u), side, globalThis.__isl(u.target)], () => R.ground.landing(u, U, side, u.target), globalThis.__landSer(U)) : addSquad(U.squad, side, u.target, 9)", 1],
    ['R.ground ? R.ground.landing(u, U, side, u.target) : addSquad(U.squad, side, u.target, 10)',
      "R.ground ? __T('landing', [globalThis.__id(u), side, globalThis.__isl(u.target)], () => R.ground.landing(u, U, side, u.target), globalThis.__landSer(U)) : addSquad(U.squad, side, u.target, 10)", 1],
    ['const spot = sp ? [sp.lx, sp.lz] : null;', 'const spot = sp ? [sp.lx, sp.lz] : null; u.__spot = spot;', 2],
    ['W.pickExpansion ? W.pickExpansion() : null;', "W.pickExpansion ? __T('pick', [], () => W.pickExpansion(), globalThis.__isl) : null;", 1],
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
      if (n !== want) throw new Error('rotstate.mjs: patch found ' + n + ' times (want ' + want + ') in ' + tail + ': ' + JSON.stringify(find));
      s = s.split(find).join(rep);
    }
    return { ...r, source: (tail.endsWith('deckcrew.js') ? '' : HEAD_T) + (tail.endsWith('rotary.js') ? HEAD_RWR : '') + s, shortCircuit: true };
  }
  return r;
}`));

// ------------------------------------------------------------------------------------------------ the recorder
/** The exporter's own: the war (for islands), its id of an object. */
export const R = { W: null, id: null };
const cids = new WeakMap(); let nc = 0;
const num = v => (typeof v === 'number' ? v : null);
const v3 = p => [p.x, p.y, p.z];
const isl = I => (I && R.W ? (R.W.islands.indexOf(I) >= 0 ? R.W.islands.indexOf(I) : null) : null);
globalThis.__isl = isl;
globalThis.__lzSer = z => (z ? lzOf(z) : null);
globalThis.__landSer = U => r => ({ id: R.id(r), cv: !!(U.AI.hooks.unload && U.AI.hooks.unload.__cv) });
const lzOf = z => ({ x: z.x, y: z.y, z: z.z, hdg: num(z.hdg), vx: num(z.vx), vz: num(z.vz), vy: num(z.vy) });
globalThis.__rotCtx = ctx => ({ ...ctx,
  shoot: (...a) => tape('shoot', a.slice(0, 9), () => ctx.shoot(...a), () => null),
  feed: (t, k) => tape('feed', [t, k ?? 'info'], () => ctx.feed(t, k)),
  boomAt: (...a) => tape('boom', a, () => ctx.boomAt(...a)),
  blast: (...a) => tape('blast', a, () => ctx.blast(...a), () => null),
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
  return crew;
};
/** Start / end recording a call's tape (`dice`: only the count matters: `__rotT` counts the draws inside each call). */
export const begin = () => { T.rec = { tape: [], dice: [] }; };
export const end = () => { const r = T.rec; T.rec = null; return r ? r.tape : null; };
export const onDie = () => { if (T.rec) T.rec.dice.push(0); };

// ------------------------------------------------------------------------------------------------ snapshots
// (rotaryhost.mjs's, the units named by the exporter's id)
function tgtOf(t) {
  const W = R.W;
  if (t === undefined || t === null) return null;
  if (t === 'player') return { player: true };
  const ii = W.islands.indexOf(t); if (ii >= 0) return { isl: ii };
  if (t.I && t.kind) return { isl: W.islands.indexOf(t.I), struct: t.I.structs.indexOf(t) };
  return { unit: R.id(t) };
}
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
const wAiSnap = AI => ({ mode: AI.mode, t: AI.t, cmd: { ...AI.cmd }, fire: AI.fire, aimOk: AI.aimOk, sweep: AI.sweep, look: AI.look ?? null, pass: AI.pass ? { ...AI.pass } : null, hide: AI.hide ? { ...AI.hide } : null,
  o: { id: AI.o.id ?? null, slot: AI.o.slot ?? null, slots: AI.o.slots ?? null, home: AI.o.home ?? null } });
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
const waspU = U => ({ S: waspSnap(U.S), P: { i: { ...U.P.i }, ctl: { ...U.P.ctl }, thT: U.P.thT, phT: U.P.phT, rT: U.P.rT }, AI: wAiSnap(U.AI), cd: U.cd, burst: U.burst, firing: U.firing, sacc: U.model.__sacc(),
  target: U.target ? { x: U.target.x, y: U.target.y, z: U.target.z, vx: U.target.vx, vy: U.target.vy, vz: U.target.vz } : null, dead: U.dead || '', ev: U.ev ?? null, pose: poseOf(U.model.group) });
export function unitSnap(u) {
  const C = u.cdm;
  const o = { id: R.id(u), type: u.type, kind: u.kind ?? null, side: u.side, p: v3(u.p), v: v3(u.v), yaw: u.yaw, hp: u.hp, hpMax: u.hpMax, r: u.r, cd: u.cd, ph: num(u.ph), state: u.state ?? null,
    landed: !!u.landed, dead: !!u.dead, dying: !!u.dying, gone: !!u.gone, stowed: !!u.stowed, target: tgtOf(u.target), raid: tgtOf(u.raid), home: Array.isArray(u.home) ? [...u.home] : null,
    reinforce: !!u.reinforce, phase: typeof u.id === 'number' ? u.id : null, retarget: num(u.retarget), ambush: !!u.ambush, dieT: num(u.dieT), crashWhy: u.crashWhy ?? null, hadTgt: !!u._hadTgt,
    lz: u.lz ? lzOf(u.lz) : null, lp: u._lp ? v3(u._lp) : null, engHit: !!u.engHit, crashing: !!u.crashing, crashT: num(u.crashT), catastrophic: !!u.catastrophic, crashed: !!u.crashed,
    cdm: C ? { hp: { ...C.hp }, sys: { ecl: [...C.sys.ecl], afcs: C.sys.afcs, sas: C.sys.sas }, lastHp: C.lastHp, fireT: C.fireT, D: { fire: [...C.D.fire], fireT: [...C.D.fireT], bottles: C.D.bottles, events: C.D.events.map(e => ({ ...e })), syncGone: C.D.syncGone } } : null,
    gT: num(u.gT), gB: num(u.gB), gC: num(u.gC), gTgt: u.gTgt ? R.id(u.gTgt) : null, squadUnit: u.squadUnit ? R.id(u.squadUnit) : null, capTime: num(u.capTime), spot: u.__spot ?? null,
    squad: u.type === 'squad' ? qids.get(u.squad) ?? null : null };
  const U = u.rot;
  if (U && U.S) o.U = u.kind === 'wasp' ? waspU(U) : transportU(u, U);
  return o;
}
/** -0 kept as the string '-0' (JSON drops the sign; atan2 and comparisons read it). */
const nz = o => JSON.parse(JSON.stringify(o, (k, v) => (Object.is(v, -0) ? '-0' : v === undefined ? null : v)));
/** The rotary module's whole state: every unit it flies (in W.units, and those out of it its crews still hold), the crews
 *  (a transport with its squad and deck crew), the squads it made itself, its clock. */
export function rotOf(W) {
  const Rr = W.rotary, seen = new Set(), units = [];
  for (const u of [...W.units, ...Rr.__crews]) if (u.rot && !seen.has(u)) { seen.add(u); units.push(unitSnap(u)); }
  return nz({ time: Rr.time ?? null, units,
    crews: Rr.__crews.map(u => [R.id(u), qids.get(u.rot.squad) ?? null, u.rot.embark && u.rot.embark.__c() ? cids.get(u.rot.embark.__c()) ?? null : null]),
    squads: Rr.squads.map(s => ({ q: qids.get(s.Q) ?? null, u: R.id(s.u), I: isl(s.I), side: s.side, t: s.t, gone: !!s.gone })) });
}
