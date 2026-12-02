// Shared by the ground-war exporters (not an exporter itself): groundsim.js's tape of calls into the Marines' domain
// (marine.js, marineai.js, richmarine.js, fieldcare.js, infantry medical / inventory / carepose) and the ground war's
// state as JSON. Rust side: native/crates/ngc-war/tests/common/groundsim.rs reads the same shapes.
//
// Importing this module registers the loader patches (rwstate.mjs's, and groundsim.js's: its imports from the Marines'
// domain go through the tape, its generator is exposed) and makes performance.now a counter (one tick per read).
// The importer replaces Math.random and counts its draws in T.draws.
import { register } from 'node:module';
import { loaderPatch, striderSt, hoverSt, mbtSt, aiSt, snap, nul } from './rwstate.mjs';
register('data:text/javascript,' + encodeURIComponent(loaderPatch));
// (trackfm instrumented, its whole state as tools/golden/ground/_support/armor.mjs writes it: a seized MBT on tracks)
const { inputs } = await import('../../ground/_support/armor.mjs');
const trackSt = D => D.sim ? { full: D.full, rpm: D.rpm, gear: D.gear, lite: { p: D.lite.p, yaw: D.lite.yaw, pitch: D.lite.pitch, roll: D.lite.roll, speed: D.lite.speed, yawRate: D.lite.yawRate,
  wheelSpin: D.lite.wheelSpin, engine: D.lite.engine, slip: D.lite.slip }, sim: inputs(D.sim) } : null;
export { snap, nul };

// the clock: one tick per read (gwmap.js bakes floor(bakeMs) + 1 rows a step; richCost.ms is not state)
let clock = 0;
Object.defineProperty(globalThis, 'performance', { value: { now: () => clock++ }, configurable: true, writable: true });

// ------------------------------------------------------------------------------------------------- the tape
export const T = { rec: null, depth: 0, toks: new WeakMap(), tokN: 0, GS: null, R: null };
globalThis.__gsTap = T;
export const tok = o => { if (!o) return null; if (!T.toks.has(o)) T.toks.set(o, ++T.tokN); return T.toks.get(o); };
const HP = ['head', 'thorax', 'stomach', 'armL', 'armR', 'legL', 'legR'];
const bodySt = M => ({ x: M.x, y: M.y, z: M.z, yaw: M.yaw, vx: M.vx, vz: M.vz, speed: M.speed, alive: M.alive, able: M.able, why: M.why, laws: M.laws, gl: M.gl,
  frags: M.frags, hp: HP.map(p => M.hp[p]), stance: M.stance, stanceFrom: M.stanceFrom, stanceTo: M.stanceTo, stanceT: M.stanceT, gait: M.gait, wounded: M.wounded, mags: M.mags });
// the rest of the body's own state (marine.js M): what groundsim never touches but the body's own rules read (the hit
// rolls' counters, the stance clock, the trunk roll); the native adapter over ngc_infantry's Marine is loaded with it
const bodyFull = M => ({ id: M.id, side: M.side, kind: M.kind, role: M.role, seed: M.seed, deadT: M.deadT, rounds: M.rounds, firedT: M.firedT, fireKind: nul(M.fireKind),
  stanceDur: nul(M.stanceDur), headN: nul(M.headN), hits: nul(M.hits), trunkRolled: nul(M.trunkRolled), trunkKia: nul(M.trunkKia) });
const marAiSt = a => a ? { move: nul(a.move), pace: a.pace, paceV: nul(a.paceV), stance: a.stance, face: nul(a.face), aim: nul(a.aim), aimId: nul(a.aimId), fire: nul(a.fire),
  law: !!a.law, frag: !!a.frag, supp: a.supp, state: a.state } : null;
const casSt = c => c ? { held: !!c.held, carry: nul(c.carry), toHuey: Array.isArray(c.toHuey) ? c.toHuey : null, walkCCP: !!c.walkCCP } : null;
const crawlSt = c => c ? { vx: c.vx, vz: c.vz, walk: !!c.walk } : null;
const richSt = RM => { const S = RM.S, M = RM.M; return { pos: [S.pos.x, S.pos.y, S.pos.z], vel: [S.vel.x, S.vel.z], yaw: S.yaw, aimYaw: S.aimYaw, wYaw: S.wYaw, camYaw: S.camYaw,
  speed: S.speed, stance: S.stance, stanceFrom: S.stanceFrom, stanceTo: S.stanceTo, stanceT: S.stanceT, gaitPhase: S.gaitPhase, dead: !!M.dead, cause: nul(M.cause), ko: M.ko,
  medAcc: RM.medAcc, inv: tok(RM.inv) }; };
export const orderSt = o => o ? { type: o.type, x: nul(o.x), z: nul(o.z), r: nul(o.r) } : null;
const hitIn = h => ({ point: h.point ? (Array.isArray(h.point) ? [...h.point] : [h.point.x, h.point.y, h.point.z]) : null, hp: nul(h.hp), kind: nul(h.kind), why: nul(h.why), part: nul(h.part) });
const RS = () => T.R ? T.R.st() : null;
// the marine squad AI of a battle (its seed is 1980 + the island's id) and the members it has
const aiIsle = new WeakMap();
const views = AI => { const out = []; for (const S of AI.squads) for (const m of S.members) out.push([m.id, marAiSt(m.ai)]); return out; };
const supps = AI => { const out = []; for (const S of AI.squads) for (const m of S.members) out.push([m.id, m.ai.supp]); return out; };
const mapOf = I => T.GS ? T.GS.maps.maps.get(I) : null;
export function takenOf(M) {
  const out = []; if (!M || !M.inner) return out;
  M.inner.obstacles.forEach((o, i) => o.cover.forEach((c, k) => { if (c.taken != null) out.push([i, k, c.taken, nul(c.takenT)]); }));
  return out;
}
// one call into the Marines' domain: recorded at the top level only (their own calls between themselves are theirs)
function call(e, f, after, rOk = false) {
  if (!T.rec && T.depth === 0 && T.count) T.count[e().f] = 1;
  if (!T.rec || T.depth > 0) { T.depth++; try { return f(); } finally { T.depth--; } }
  const ent = e(); T.rec.push(ent);
  const r0 = RS(), d0 = T.draws;
  T.depth++;
  let r; try { r = f(); } finally { T.depth--; }
  if (T.draws !== d0) throw new Error(`exporter: ${ent.f} drew Math.random (${T.draws - d0})`);
  if (!rOk && RS() !== r0) throw new Error(`exporter: ${ent.f} drew from groundsim's generator`);
  after(ent, r);
  return r;
}
// a call from the Marines' domain back into groundsim (field care): recorded, then run as groundsim (depth 0)
function back(name, args, f, withR = false) {
  if (!T.rec && T.count) T.count['cb.' + name] = 1;
  if (!T.rec) return f();
  const ent = { f: 'cb.' + name, a: args() }; T.rec.push(ent);
  const saved = T.depth, r0 = RS(); T.depth = 0;
  let r; try { r = f(); } finally { T.depth = saved; }
  if (RS() !== r0) throw new Error(`exporter: callback ${name} drew from groundsim's generator`);
  if (withR) ent.r = r;
  return r;
}
T.body = (M0, o) => {
  const M = M0, h0 = M.height, s0 = M.step, sh0 = M.segHit, hi0 = M.hit;
  M.height = () => call(() => ({ f: 'body.height', a: [M.id] }), () => h0(), (e, r) => { e.r = r; });
  M.step = (dt, c, env) => call(() => ({ f: 'body.step', a: [M.id, dt, { vx: nul(c.vx), vz: nul(c.vz), stance: nul(c.stance), face: nul(c.face), crawl: nul(c.crawl) }] }), () => s0(dt, c, env), e => { e.s = bodySt(M); });
  M.segHit = (ax, ay, az, bx, by, bz, pad) => call(() => ({ f: 'body.segHit', a: [M.id, ax, ay, az, bx, by, bz, pad ?? 0] }), () => sh0(ax, ay, az, bx, by, bz, pad), (e, r) => { e.r = r; });
  M.hit = h => call(() => ({ f: 'body.hit', a: [M.id, hitIn(h)] }), () => hi0(h), (e, r) => { e.r = { part: r.part, kia: r.kia, wia: r.wia }; e.s = bodySt(M); });
  if (T.rec && T.depth === 0) T.rec.push({ f: 'body.new', a: [o.id, nul(o.role), o.x, o.z, o.yaw, nul(o.seed)], s: bodySt(M) });
  return M;
};
T.ai = (AI, opt) => {
  const I = (opt.seed ?? 1980) - 1980; aiIsle.set(AI, I);
  if (T.rec && T.depth === 0) T.rec.push({ f: 'ai.new', a: [I, opt.seed ?? 1980] });
  const w = (name, args, after) => { const f0 = AI[name]; AI[name] = (...a) => call(() => ({ f: 'ai.' + name, a: [I, ...args(...a)] }), () => f0(...a), after || (() => {})); };
  w('addSquad', sq => [sq.id, sq.side, sq.members.map(m => m.id), orderSt(sq.order)], e => { e.s = views(AI); });
  w('addMember', (id, m) => [id, m.id], e => { e.s = views(AI); });
  w('order', (id, o) => [id, orderSt(o)], e => { e.s = views(AI); });
  w('hear', ev => [{ x: ev.x, y: ev.y, z: ev.z, loud: ev.loud, side: ev.side, kind: ev.kind, src: nul(ev.src) }]);
  w('nearMiss', (id, k) => [id, k], e => { e.s = supps(AI); });
  w('casualty', (id, kind) => [id, kind], e => { e.s = supps(AI); });
  w('update', (dt, tg) => [dt, tg.map(t => ({ id: t.id, side: t.side, kind: t.kind, x: t.x, y: t.y, z: t.z, vx: nul(t.vx), vz: nul(t.vz), h: t.h, alive: t.alive, firing: nul(t.firing), cover: nul(t.cover) }))],
    e => { e.s = { views: views(AI), taken: takenOf(T.GS && T.GS.battles.find(B => B.mar === AI)?.M) }; });
  w('steerVel', (m, sp) => [m.id, sp], (e, r) => { e.r = [r[0], r[1]]; });
  return AI;
};
T.rich = (RM, u) => {
  if (T.rec && T.depth === 0) T.rec.push({ f: 'rich.new', a: [u.id, tok(RM.inv)], s: richSt(RM) });
  const w = (name, args, after) => { const f0 = RM[name]; RM[name] = (...a) => call(() => ({ f: 'rich.' + name, a: [u.id, ...args(...a)] }), () => f0(...a), after); };
  w('place', (x, z, yaw) => [x, z, yaw], e => { e.s = richSt(RM); });
  w('step', (dt, a, env, steer, want) => [dt, [steer[0], steer[1]], { fire: nul(want.fire), aim: nul(want.aim), supp: want.supp, gap: want.gap, burstS: want.burstS, pause: want.pause, crawl: crawlSt(want.crawl) }],
    (e, r) => { e.r = r.map(s => ({ x: s.x, y: s.y, z: s.z, dir: [s.dir[0], s.dir[1], s.dir[2]], v: s.v, weapon: nul(s.weapon) })); e.s = richSt(RM); });
  w('hit', h => [snap({ ...h })], e => { e.s = richSt(RM); });
  w('medStep', dt => [dt], e => { e.s = richSt(RM); });
  w('state', () => [], (e, r) => { e.r = r; });
  w('roundsLeft', () => [], (e, r) => { e.r = r; });
  const mh = RM.M.hit; RM.M.hit = (h, arm) => call(() => ({ f: 'rich.medHit', a: [u.id, snap({ ...h })] }), () => mh(h, arm), e => { e.s = richSt(RM); });
  // (casevac reads the medical sim: how fast he bleeds, how much it hurts)
  for (const [k, n] of [['bleedRate', 'rich.bleedRate'], ['pain', 'rich.pain']]) { const f0 = RM.M[k]; RM.M[k] = () => call(() => ({ f: n, a: [u.id] }), () => f0(), (e, r) => { e.r = r; }); }
  return RM;
};
T.fc = (mk, o) => {
  const o2 = { ...o,
    kill: (u, why) => back('kill', () => [u.id, why], () => o.kill(u, why)),
    rtd: (u, k) => back('rtd', () => [u.id, k], () => o.rtd(u, k), true),
    drag: (u, x, z, yaw) => back('drag', () => [u.id, x, z, yaw], () => o.drag(u, x, z, yaw)),
    carry: (u, m, from) => back('carry', () => [u.id, m ? m.id : null, from ? from.id : null], () => o.carry(u, m, from)),
    ev: (e, x) => back('ev', () => [e, evProps(x)], () => o.ev(e, x)),
    kitOf: u => back('kitOf', () => [u.id], () => o.kitOf(u)),
    patients: B => back('patients', () => [B.I.id], () => o.patients(B)),
  };
  const FC = mk(o2), s0 = FC.step;
  FC.step = (B, dt) => {
    if (!T.rec) return s0(B, dt);
    T.rec.push({ f: 'fc.step', a: [B.I.id, dt] });
    const d0 = T.draws; T.depth++;
    try { s0(B, dt); } finally { T.depth--; }
    if (T.draws !== d0) throw new Error('exporter: field care drew Math.random');
    const units = B.units.filter(u => u.kind === 'marine').map(u => [u.id, { ai: marAiSt(u.ai), cas: casSt(u.cas), crawl: crawlSt(u.crawl), rich: u.rich ? richSt(u.rich) : null, kit: tok(u.kit) }]);
    T.rec.push({ f: 'fc.end', s: { r: RS(), units } });
  };
  return FC;
};
T.partAt = (f, M, p) => call(() => ({ f: 'partAt', a: [M.id, [p.x ?? p[0], p.y ?? p[1], p.z ?? p[2]]] }), () => f(M, p), (e, r) => { e.r = r; });
T.frags = (f, preset, dist, R, opt) => call(() => ({ f: 'fragmentHits', a: [preset, dist, !!(opt && opt.prone)] }), () => f(preset, dist, R, opt),
  (e, r) => { e.r = snap(r); e.s = { r: RS() }; }, true);
T.loadout = (f, kit) => call(() => ({ f: 'loadout', a: [kit] }), () => f(kit), (e, r) => { e.r = tok(r); });
T.drill = (f, t, out) => call(() => ({ f: 'drill', a: [t] }), () => f(t, out), (e, r) => { e.r = !!r; e.s = r ? { phase: out.phase, p: out.p } : null; });

// the loader patch for groundsim.js: its imports from the Marines' domain go through the tape; R is exposed
const gsPatch = `
const patch = (src, a, b) => { if (!src.includes(a)) throw new Error('exporter: patch point not found in groundsim.js: ' + a); return src.replace(a, b); };
export async function load(u, c, n) {
  const r = await n(u, c);
  if (!u.endsWith('/units/groundwar/groundsim.js')) return r;
  let s = typeof r.source === 'string' ? r.source : new TextDecoder().decode(r.source);
  const T = 'globalThis.__gsTap';
  s = patch(s, "import { createMarineAI, MAR_T } from './marineai.js';", "import { createMarineAI as __cMAI, MAR_T } from './marineai.js'; const createMarineAI = (w, o) => " + T + ".ai(__cMAI(w, o), o);");
  s = patch(s, "import { createMarine, MARINE, segCyl } from './marine.js';", "import { createMarine as __cM, MARINE, segCyl } from './marine.js'; const createMarine = o => " + T + ".body(__cM(o), o);");
  s = patch(s, "import { createRichMarine, ROLE_KIT } from './richmarine.js';", "import { createRichMarine as __cRM, ROLE_KIT } from './richmarine.js'; const createRichMarine = (u, o) => " + T + ".rich(__cRM(u, o), u);");
  s = patch(s, "import { drillAt, AI_RELEASE_T, AI_DRILL } from '../infantry/carepose.js';", "import { drillAt as __dA, AI_RELEASE_T, AI_DRILL } from '../infantry/carepose.js'; const drillAt = (t, out) => " + T + ".drill(__dA, t, out);");
  s = patch(s, "import { createFieldCare } from './fieldcare.js';", "import { createFieldCare as __cFC } from './fieldcare.js'; const createFieldCare = o => " + T + ".fc(__cFC, o);");
  s = patch(s, "import { partAt } from './marine.js';", "import { partAt as __pA } from './marine.js'; const partAt = (M, p) => " + T + ".partAt(__pA, M, p);");
  s = patch(s, "import { fragmentHits } from '../infantry/medical.js';", "import { fragmentHits as __fH } from '../infantry/medical.js'; const fragmentHits = (a, b, c, d) => " + T + ".frags(__fH, a, b, c, d);");
  s = patch(s, "import * as INV from '../infantry/inventory.js';", "import * as __INV from '../infantry/inventory.js'; const INV = { ...__INV, loadout: k => " + T + ".loadout(__INV.loadout, k) };");
  s = patch(s, '  GS.richOpt = o.rich || null;', '  GS.__R = R; ' + T + '.R = R;\\n  GS.richOpt = o.rich || null;');
  return { ...r, source: s, shortCircuit: true };
}`;
register('data:text/javascript,' + encodeURIComponent(gsPatch));
// (marineai.js: its generator and its member index exposed, so a battle's Marine AI is recorded whole)
const maiPatch = `
export async function load(u, c, n) {
  const r = await n(u, c);
  if (!u.endsWith('/units/groundwar/marineai.js')) return r;
  let s = typeof r.source === 'string' ? r.source : new TextDecoder().decode(r.source);
  if (s.split('  return AI;').length !== 2) throw new Error('exporter: patch point not found in marineai.js');
  s = s.replace('  return AI;', '  AI.__R = R; AI.__byMember = byMember;\\n  return AI;');
  return { ...r, source: s, shortCircuit: true };
}`;
register('data:text/javascript,' + encodeURIComponent(maiPatch));

// ------------------------------------------------------------------------------------------------- state
export function evProps(x) { const o = {}; for (const k of Object.keys(x || {})) { const v = x[k]; if (v === undefined) continue; o[k] = k === 'I' ? (v ? v.id : null) : k === 'u' ? (v ? v.id : null) : v; } return o; }
const evSt = e => evProps(e);
function unitSt(u) {
  const o = { id: u.id, side: u.side, kind: u.kind, alive: u.alive, up: u.up, cd: u.cd, rl: u.rl, firedT: u.firedT, deadT: u.deadT, vx: u.vx, vz: u.vz, lite: !!u.lite,
    x: u.x, y: u.y, z: u.z, yaw: u.yaw, h: u.h, hp: nul(u.hp), tag: nul(u.tag), B: u.B ? u.B.I.id : null, squad: u.squad ? u.squad.id : null, dead: !!u.dead,
    transit: u.transit ? { route: u.transit.route, i: u.transit.i, B: u.transit.B.I.id, order: orderSt(u.transit.order) } : null };
  if (u.kind === 'marine') Object.assign(o, { role: u.role, able: u.able, laws: u.laws, gl: u.gl, frags: u.frags, burst: u.burst, lawT: u.lawT, lawAim: nul(u.lawAim), seed: u.seed,
    name: nul(u.name), wantLaw: !!u.wantLaw, lastFire: nul(u.lastFire), thrT: nul(u.thrT), thr: u.thr ? { phase: u.thr.phase, p: u.thr.p, gone: u.thr.gone } : null,
    thrAim: nul(u.thrAim), kit: tok(u.kit), richOn: !!u.richOn, richPrev: nul(u.richPrev), lastPart: nul(u.lastPart), evac: !!u.evac,
    body: bodySt(u.body), bodyFull: bodyFull(u.body), ai: marAiSt(u.ai), cas: casSt(u.cas), crawl: crawlSt(u.crawl), rich: u.rich ? richSt(u.rich) : null });
  else Object.assign(o, { mbtType: nul(u.mbtType), eye: u.eye, gun: nul(u.gun), vehicle: u.vehicle, weaponName: nul(u.weaponName), weapon: u.weapon, mag: u.mag, coax: nul(u.coax),
    headYaw: nul(u.headYaw), blind: !!u.blind, prone: !!u.prone, stum: !!u._stum, shutT: nul(u.shutT), shutdown: !!u.shutdown,
    sim: u.kind === 'strider' ? striderSt(u.sim) : u.kind === 'hovertank' ? hoverSt(u.sim) : mbtSt(u.sim), track: u.kind === 'mbt' ? trackSt(u.sim.drive) : null, pending: u.sim.events });
  return o;
}
const projSt = p => ({ side: p.side, src: p.src, ammo: p.ammo, x: p.x, y: p.y, z: p.z, vx: p.vx, vy: p.vy, vz: p.vz, life: p.life, heat: p.heat, gl: p.gl, big: p.big,
  B: p.B ? p.B.I.id : null, near: p.near ? [...p.near] : null, fuse: p.fuse, frag: p.frag, rest: !!p.rest });
// a member of a RUNAWAY squad that has left GS.units (removed dead): the squad AI still reads its last state
const ghostSt = m => ({ id: m.id, kind: m.kind, x: m.x, y: m.y, z: m.z, yaw: m.yaw, headYaw: nul(m.headYaw), eye: m.eye, gun: nul(m.gun), alive: m.alive, up: m.up, prone: !!m.prone,
  blind: !!m.blind, hp: m.hp, weapon: m.weapon, vehicle: m.vehicle });
// A battle's Marine squad AI whole (marineai.js; the encoding of tools/golden/infantry/marineai.mjs's read(): Maps as
// [key, value] lists, keys sorted, a cover spot of the battle's current world query as { $cover: k } (k: its index in
// the query's allCover), one the query has since dropped as the plain object it still is). The members are the
// ground war's units (by id, in the order the squads list them, then those only the member index holds) with what the AI reads of them; `ai.fire` false (the
// host's peace) is written as null (the AI never tells them apart). The log grows for ever: its length and its tail.
export const LOG_TAIL = 6;
// (what the host keeps on the AI's squads: groundsim's battle and mark, field care's jobs and clocks: not the AI's)
const SQ_NOT_AI = new Set(['members', 'B', 'marines', 'cares', 'care', 'quietT', 'lastThreat']);
export function marSt(AI, M) {
  const covers = M && M.inner ? M.inner.allCover : [];
  const ix = new Map(covers.map((c, i) => [c, i]));
  const enc = v => {
    if (v && typeof v === 'object' && ix.has(v)) return { $cover: ix.get(v) };
    if (v instanceof Map) return [...v].map(([k, x]) => [k, enc(x)]);
    if (Array.isArray(v)) return v.map(enc);
    if (v && typeof v === 'object') { const o = {}; for (const k of Object.keys(v).sort()) { const x = v[k]; if (x === undefined || typeof x === 'function' || k === 'ob') continue; o[k] = enc(x); } return o; }
    return v;
  };
  const members = []; for (const S of AI.squads) for (const m of S.members) if (!members.includes(m)) members.push(m);
  for (const { m } of AI.__byMember.values()) if (!members.includes(m)) members.push(m);   // (a man the host took out of his squad)
  const mem = m => { const a = m.ai ? enc(m.ai) : null; if (a && a.fire === false) a.fire = null;
    return { id: m.id, role: m.role, x: m.x, y: m.y, z: m.z, yaw: m.yaw, alive: m.alive, able: m.able, laws: m.laws, frags: m.frags, gl: m.gl, ai: a }; };
  const squads = AI.squads.map(S => { const o = {}; for (const k of Object.keys(S).sort()) { if (SQ_NOT_AI.has(k) || S[k] === undefined) continue; o[k] = enc(S[k]); }
    o.members = S.members.map(m => members.indexOf(m)); return o; });
  return { squads, members: members.map(mem), time: AI.time, sounds: enc(AI.sounds), logN: AI.log.length, log: enc(AI.log.slice(-LOG_TAIL)),
    byMember: [...AI.__byMember].map(([id, { m, S }]) => [id, { m: members.indexOf(m), S: AI.squads.indexOf(S) }]), rng: AI.__R.st() };
}
// Field care's own state (fieldcare.js; the encoding of tools/golden/infantry/_support/fieldcare-state.mjs): the module's
// fields, each battle's CCP cache and its squads' clocks and jobs (a job's medic and patient by unit id), and each
// Marine's whole casualty record (the ground war's view of it is narrower).
export function careSt(GS) {
  const FC = GS.FC; if (!FC) return null;
  const fc = {}; for (const k of Object.keys(FC).sort()) { const v = FC[k]; if (typeof v !== 'function' && v !== undefined) fc[k] = v; }
  const job = j => j ? { medic: j.medic.id, patient: j.p.id, ext: !!j.p.ext, state: Object.fromEntries(Object.entries(j).filter(([k, v]) => k !== 'medic' && k !== 'p' && v !== undefined)) } : null;
  const battles = GS.battles.map(B => ({ I: B.I.id, ccp: nul(B.ccp), ccpFor: nul(B.ccpFor), squads: B.mar.squads.map(S => ({ quietT: nul(S.quietT), lastThreat: nul(S.lastThreat),
    jobs: (S.cares || []).map(job), care: job(S.care), jobsSet: Object.hasOwn(S, 'cares'), careSet: Object.hasOwn(S, 'care') })) }));
  const cas = GS.units.filter(u => u.kind === 'marine' && u.cas).map(u => [u.id, u.cas]);
  return { fc, battles, cas };
}
export function state(GS) {
  const st = GS.stats;
  const maps = [...GS.maps.maps.values()].map(M => ({ I: M.I.id, rows: M.rows, ready: M.ready, taken: takenOf(M) }));
  const battles = GS.battles.map(B => {
    const obs = { obstacles: B.M.inner ? B.M.inner.obstacles : B.M.obstacles };
    const ghosts = []; for (const S of B.rw.squads) for (const m of S.members) if (!GS.units.includes(m)) ghosts.push(ghostSt(m));
    return { I: B.I.id, near: !!B.near, acc: B.acc, lodN: nul(B.lodN), sq: B.sq, units: B.units.map(u => u.id), rw: aiSt(B.rw, obs), ghosts, mar: marSt(B.mar, B.M) };
  });
  return snap({ time: GS.time, nextId: GS.nextId, r: GS.__R.st(), peace: GS.peace, peaceMar: !!GS.peaceMar, cam: [GS.cam.x, GS.cam.y, GS.cam.z],
    stats: { shots: [st.shots[1], st.shots[2]], hits: [st.hits[1], st.hits[2]], richShots: st.richShots, warHits: [st.warHits[1], st.warHits[2]], kills: [st.kills[1], st.kills[2]],
      kia: st.kia, wia: st.wia, rtd: st.rtd, dow: st.dow, evac: st.evac, frags: nul(st.frags), fragsDropped: nul(st.fragsDropped) },
    richSteps: GS.richCost.steps, care: careSt(GS), maps, battles, units: GS.units.map(unitSt), proj: GS.proj.map(projSt), events: GS.events.map(evSt) });
}

export const tapHook = (name, args, f, res = r => r) => {
  if (!T.rec) return f();
  const e = { f: 'hook.' + name, a: args }; T.rec.push(e);
  const r = f(); e.r = res(r) ?? null; return r;
};
