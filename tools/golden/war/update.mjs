#!/usr/bin/env node
// Golden traces for a whole step of the war: game/js/war.js W.update (the tech trees' clocks, the ships' phase, the
// aircraft (updateAir's war side: the dying fall, flyTo, updateLander, updateGunship), the removal of the dead,
// updateProj, updateGuns with the air defence (units/defence: the port's own, its shoot / damage / hitTest made by
// the port), the ground war's step, capture, the economy, the LEVIATHAN and the freighters, the commanders' dispatch
// (research, the RUNAWAY's plans), the air war's frame, deckFrame, the structures' own clocks). Rust side:
// native/crates/ngc-war/src/update.rs.
//
//   node tools/golden/war/update.mjs
//
// States come from real headless wars (tools/sim/headless.mjs: SIM MODE, both CPU commanders). At the steps kept the
// war's whole state is recorded (the war's records of every unit, the islands with the structures' own looks, the
// rounds, the stores, the tech trees, the air defence's whole state), W.update runs once, and the state after is
// recorded. What other domains do inside the step is on a TAPE in the JS's order: each call into them (the ships'
// phase, ROT.update / AW.update per aircraft, ROT.tick, GW.update / GW.think / AW.think / AW.frame, W.deck.update,
// makeAir / makeShip, the ground war's segHit and blast, the ships' damage model, the decks' heights, the sea lanes,
// GW.presence, the telemetry's onOwner) with its arguments, the dice it drew and, for a call that changes the war, the
// war's view before and after it of what it changed (units, stores, islands, rounds, the countermeasures, the defence's
// units: a unit a call adds comes with its whole state). Marks inside W.update give the dice cursor and the tape's
// length at each phase boundary.
// (eighth pass) the rotary module inside the step: squad.js's squads on a tape (rottape.mjs, first: it patches squad.js
// as Node loads it), the rotary module's tape points and its state (gen/rotstate.mjs)
import '../air/_support/rottape.mjs';
import { R as RS, begin as rotBegin, end as rotEnd, onDie as rotDie, rotOf } from './gen/rotstate.mjs';
// (ninth pass) the people's squads (squad.js) whole, so the port's squad.rs runs them: every squad made, by its tape
// handle (rottape.mjs numbers them)
import { qids as SQ_IDS } from '../air/_support/rottape.mjs';
const SQUADS = [];
{ const prev = globalThis.__rotSquad; globalThis.__rotSquad = Q => { const P = prev(Q); SQUADS.push(Q); return P; }; }
const pt3 = p => [p.x, p.y, p.z];
const figSt = F => ({ st: F.st, x: F.x, y: F.y, z: F.z, yaw: F.yaw, wp: F.wp, path: F.path ? F.path.map(pt3) : null, slot: F.slot ? [F.slot.x, F.slot.z, F.slot.yaw] : null,
  t: F.t, ph: F.ph, delay: F.delay, fall: F.fall, l: F.l ? pt3(F.l) : null, lyaw: F.lyaw ?? null, lpath: F.lpath ? F.lpath.map(p => [p.x, p.y, p.z, p.yaw ?? null, !!p.g]) : null,
  visible: !!F.f.group.visible, scale: F.f.group.scale.x, gw: !!F.gw });
let PEOPLE_FROM = 0;   // (the squads of the war being recorded: a squad lives on after dispose(), which only takes it off the scene)
const peopleOf = () => SQUADS.slice(PEOPLE_FROM).map(Q => ({ q: SQ_IDS.get(Q), side: Q.side, kind: Q.kind, state: Q.state, deadT: Q.deadT, figs: Q.figs.map(figSt) }));
// (eighth pass) the air war inside the step: its state and tape (gen/airstate.mjs: airwar.js instrumented as Node loads it)
import { T as AT, R as AS, airOf, wrapDeck, tape as airTape } from './gen/airstate.mjs';
import { register } from 'node:module';
import { writeGolden, report } from '../lib.mjs';
// (seventh pass) the ground war's state and the tape of the Marines' domain (gsstate.mjs: its loader patches; the clock
// one tick per read, so the battle maps bake floor(2) + 1 rows a step, not on the wall clock)
import { T as GT, state as gsState, snap, nul } from './gen/gsstate.mjs';

register('data:text/javascript,' + encodeURIComponent(`
const patch = (src, a, b, who) => { if (!src.includes(a)) throw new Error('update.mjs exporter: patch point not found in ' + who + ': ' + a); return src.split(a).join(b); };
export async function load(u, c, n) {
  const r = await n(u, c);
  const war = u.endsWith('/game/js/war.js'), brain = u.endsWith('/units/defence/brain.js'), samfx = u.endsWith('/units/defence/samfx.js'), cm = u.endsWith('/units/defence/cm.js');
  const gw = u.endsWith('/units/groundwar/groundwar.js');
  if (!war && !brain && !samfx && !cm && !gw) return r;
  let s = typeof r.source === 'string' ? r.source : new TextDecoder().decode(r.source);
  if (war) {
    s = patch(s, '_skyAim = new THREE.Vector3();', '_skyAim = new THREE.Vector3(); W.__skyAim = _skyAim;', 'war.js');
    s = patch(s, 'function makeAir(type, side, x, y, z, extra = {}) {', 'function makeAir(...a) { return globalThis.__wtCall ? globalThis.__wtCall("makeAir", a, () => makeAir0(...a)) : makeAir0(...a); }\\n  function makeAir0(type, side, x, y, z, extra = {}) {', 'war.js');
    s = patch(s, 'function makeShip(type, side, x, z, yaw) {', 'function makeShip(...a) { return globalThis.__wtCall ? globalThis.__wtCall("makeShip", a, () => makeShip0(...a)) : makeShip0(...a); }\\n  function makeShip0(type, side, x, z, yaw) {', 'war.js');
    s = patch(s, '    W.tech[1].update(dt); W.tech[2].update(dt);   // TECH TREE: research runs on game time\\n', '    W.tech[1].update(dt); W.tech[2].update(dt);   // TECH TREE: research runs on game time\\n    globalThis.__wtMark?.("tech"); globalThis.__wtOpen?.("ships");\\n', 'war.js');
    s = patch(s, "    lap?.('war.ships');", "    globalThis.__wtClose?.('ships'); globalThis.__wtMark?.('war.ships'); lap?.('war.ships');", 'war.js');
    for (const m of ['war.air', 'war.guns+aa', 'war.ground', 'war.ai+deck', 'war.structs']) s = patch(s, "    lap?.('" + m + "');", "    globalThis.__wtMark?.('" + m + "'); lap?.('" + m + "');", 'war.js');
    s = patch(s, '    updateProj(dt, pl);\\n', '    updateProj(dt, pl); globalThis.__wtMark?.("proj");\\n', 'war.js');
    s = patch(s, 'shipDmg(t).hit(Math.min(0.6, 3 * dmg / (t.hpMax || 100)), null);', 'if (globalThis.__wtShipHit) globalThis.__wtShipHit(t, () => shipDmg(t).hit(Math.min(0.6, 3 * dmg / (t.hpMax || 100)), null), Math.min(0.6, 3 * dmg / (t.hpMax || 100))); else shipDmg(t).hit(Math.min(0.6, 3 * dmg / (t.hpMax || 100)), null);', 'war.js');
  }
  if (gw) {
    s = patch(s, "const sid = new WeakMap(); let sidN = 1; const idOf = o => { if (!sid.has(o)) sid.set(o, 'w' + sidN++); return sid.get(o); };", "const sid = new WeakMap(); let sidN = 1; const idOf = o => { if (!sid.has(o)) { sid.set(o, 'w' + sidN++); globalThis.__gwSid.push([o, sid.get(o)]); } return sid.get(o); };", 'groundwar.js');
    s = patch(s, 'const careT = new Map();', 'const careT = globalThis.__gwCareT = new Map();', 'groundwar.js');
    s = patch(s, 'const noteT = new Map();', 'const noteT = globalThis.__gwNoteT = new Map();', 'groundwar.js');
  }
  if (brain) s = patch(s, '  return { pick, model, attach,', '  return { __st: () => ({ launchFeedT, decoyFeedT, fading }), pick, model, attach,', 'brain.js');
  if (samfx) s = patch(s, '  return V;\\n}', '  V.__st = () => ({ staged, smokeAcc, lastP: [lastP.x, lastP.y, lastP.z], drop: drop ? { p: [drop.b.position.x, drop.b.position.y, drop.b.position.z], v: [drop.v.x, drop.v.y, drop.v.z], t: drop.t } : null });\\n  return V;\\n}', 'samfx.js');
  if (cm) s += '\\nexport function __cm() { return { seq, np: _np, pool: _pool.map(o => ({ ...o })) }; }\\n';
  return { ...r, source: s, shortCircuit: true };
}`));

const { runWar } = await import('../../sim/headless.mjs');
const THREE = await import('../../../game/vendor/three.module.min.js');
const CMM = await import('../../../game/js/units/defence/cm.js');
const { MAR_T } = await import('../../../game/js/units/groundwar/marineai.js');
const { ROLE_KIT } = await import('../../../game/js/units/groundwar/richmarine.js');
const { AI_RELEASE_T, AI_DRILL } = await import('../../../game/js/units/infantry/carepose.js');

let ids = new WeakMap(), nextId = 1, W0z = null;
const id = o => { if (!o || typeof o !== 'object') return null; if (!ids.has(o)) ids.set(o, nextId++); return ids.get(o); };
const pOwner = new WeakMap();   // a unit's position vector -> its id (what a missile homes on is the foe's own vector)
const v3 = p => [p.x, p.y, p.z];
const q4 = q => [q.x, q.y, q.z, q.w];
const rot = e => [e.x, e.y, e.z];
const num = v => (typeof v === 'number' && Number.isFinite(v)) ? v : null;
const _g = new THREE.Vector3(), _q = new THREE.Quaternion();
function tgtOf(W, t) {
  if (t === undefined || t === null) return null;
  if (t === 'player' || t.player) return { player: true };
  const ii = W.islands.indexOf(t); if (ii >= 0) return { isl: ii };
  if (t.I && t.kind) return { isl: W.islands.indexOf(t.I), struct: t.I.structs.indexOf(t) };
  return { unit: id(t) };
}
const projOf = (W, b) => ({ kind: b.kind, side: b.side, p: v3(b.p), v: v3(b.v), life: b.life, tgt: b.kind === 'aam' ? tgtOf(W, b.tgt) : null, age: num(b.age), spd: num(b.spd), dc: num(b.dc),
  boom: !!b.boom, gwHit: !!b.gwHit, gw: !!b._gw });
const skyOf = S => S ? { refit: S.refit, up: !!S.up, deploy: S.deploy, spin: S.spin, tel: S.tel, helmIn: S.helmIn, lift: S.lift, telV: S.telV, helmV: S.helmV, liftV: S.liftV, yawRate: S.yawRate, vy: S.vy,
  pitch: S.pitch, roll: S.roll, manual: !!S.manual, hold: S.hold, scrapeT: S.scrapeT, lastV: num(S.lastV), washT: num(S.washT), falling: !!S.falling, fallen: !!S.fallen } : null;
function unitOf(W, u) {
  const k = id(u); if (u.p) pOwner.set(u.p, k);
  const D = u.dims;
  return { id: k, type: u.type, side: u.side, p: v3(u.p), v: u.v ? v3(u.v) : null, r: num(u.r), hp: num(u.hp), hpMax: num(u.hpMax), dead: !!u.dead, dying: !!u.dying,
    gone: !!u.gone, landed: !!u.landed, target: tgtOf(W, u.target), capTime: num(u.capTime), dims: !!D, sinking: u.sinking ?? null, lastHit: num(u.lastHit), noHit: !!u.noHit,
    ext: !!u.ext, ground: !!u.ground, yaw: num(u.yaw), decoys: num(u.decoys), flares: num(u.flares), cargo: num(u.cargo), path: u.path ? u.path.map(q => [q[0], q[1]]) : null,
    from: u.from ? W.islands.indexOf(u.from) : null, home: Array.isArray(u.home) && typeof u.home[0] === "number" ? [u.home[0], u.home[1]] : null, raid: tgtOf(W, u.raid), phase: typeof u.id === 'number' ? u.id : null,
    plan: num(u.plan), repath: num(u.repath), goal: u.goal ? [u.goal[0], u.goal[1]] : null, reinforce: !!u.reinforce,
    rot: !!u.rot, flown: !!(u.sim || u.drone), stowed: !!u.stowed, kind: typeof u.kind === 'string' ? u.kind : null, ph: num(u.ph), cd: num(u.cd), state: typeof u.state === 'string' ? u.state : null,
    retarget: num(u.retarget),
    dimsL: D ? D.L : null, dimsW: D ? D.W : null, dimsDeck: D ? D.DECK : null, tower: D && D.TOWER_X !== undefined ? [D.TOWER_X, D.TOWER_Z, D.TOWER_H] : null,
    sky: skyOf(u.sky), pose: D ? { p: v3(u.mesh.position), q: q4(u.mesh.quaternion) } : null,
    turrets: u.turrets ? u.turrets.map(t => ({ cd: t.cd, z: t.mesh.position.z, ry: t.mesh.rotation.y })) : null,
    guns: D ? u.guns.map(g => ({ pos: v3(g.mesh.getWorldPosition(_g)), lp: v3(g.mesh.position), onHull: g.mesh.parent === u.mesh, hp: g.hp, max: g.max, dead: !!g.dead, rebuild: num(g.rebuild), def: g.def ? id(g) : null, cd: num(g.cd), range: num(g.range) })) : null };
}
const lookOf = s => { const st = s.mesh.userData.state; return st && typeof st.grow === 'number' ? { style: st.style, cond: st.cond, grow: st.grow, hadRW: !!st.hadRW, side: st.side } : null; };
const islandOf = I => ({ name: I.name, kind: I.kind, owner: I.owner, owner0: I.owner0, cave: !!I.cave, x: I.x, z: I.z, r: I.r,
  pad: { x: I.pad.x, z: I.pad.z, h: I.pad.h, r: I.pad.r }, cap: I.cap ? { side: I.cap.side, t: I.cap.t } : null, capBlocked: num(I.capBlocked), seen: I.seen, lastHit: num(I.lastHit), lostT: num(I.lostT),
  lostSK: num(I.lostSK), stock: I.stock ?? 0, yard: I.yard ? I.structs.indexOf(I.yard) : null,
  structs: I.structs.map(s => ({ kind: s.kind, side: s.side, x: s.x, y: s.y, z: s.z, hp: s.hp, max: s.max, dead: !!s.dead, r: s.r, h: s.h, rebuild: s.rebuild ?? 0,
    building: s.building ?? 0, sam: s.sam ?? null, setState: !!s.mesh.userData.setState, rubble: !!s.rubble, def: s.def ? id(s) : null, cd: num(s.cd), look: lookOf(s) })) });
const glob = W => ({ time: W.time, econT: W.econT, thinkT: W.thinkT, raidT: W.raidT, transT: W.transT ?? null, freightT: W.freightT ?? null, over: W.over ? { result: W.over.result, why: W.over.why } : null,
  researchHold: [...W.researchHold], carrier: id(W.carrier), enemyCarrier: id(W.enemyCarrier), battleship: id(W.battleship), deckWantT: num(W.deck.wantT) });
const techOf = W => [1, 2].map(s => { const T = W.tech[s]; return T ? { mode: T.mode, done: [...T.done], current: T.current ? { ...T.current } : null, clock: T.clock } : null; });
const policyOf = W => [1, 2].map(s => { const p = W.researchPolicy[s]; return !p ? null : p.plan && !p.name ? 'doctrine' : 'default'; });

// ---- the air defence (as tools/golden/war/defence.mjs records it; the war's objects named by id)
function visSer(v) { if (!v) return null; const s = v.__st(); return { kind: v.kind, age: v.age, lastSet: v.lastSet, done: !!v.done, dead: !!v.dead, ...s }; }
function trackOf(W, m, PL) {
  if (m.decoy) return { k: 'bloomed' in m.decoy ? 'chaff' : 'flare', id: m.decoy.id };
  if (m.tp === PL.pos) return { k: 'P' };
  if (m.tp === W.__skyAim) return { k: 'S' };
  if (pOwner.has(m.tp)) return { k: 'U', id: pOwner.get(m.tp) };
  throw new Error('a missile tracks something unknown');
}
const keyOf = k => k === null || k === undefined ? null : k === 'P' || k === 'S' ? k : k.player ? 'P' : id(k);
function defUnitOf(o) {
  if (!o.def) throw new Error("a defence unit without def: " + Object.keys(o).join(",") + " type " + o.type + " kind " + o.kind);
  const D = o.def, ud = o.mesh.userData, B = D.beam;
  o.mesh.updateMatrixWorld(true);
  const pw = o.mesh.parent; const pp = new THREE.Vector3(), pq = new THREE.Quaternion(); if (pw) { pw.getWorldPosition(pp); pw.getWorldQuaternion(pq); }
  const site = ud.launchers ? {
    launchers: ud.launchers.map(L => ({ state: L.state, azA: L.azA, elA: L.elA, want: L.want ? [L.want.az, L.want.el] : null, t: L.t, slide: L.slide, ok: L.ok, err: num(L.err), lamp: L.lamp.visible,
      msl: L.msl ? v3(L.msl.group.position) : null, rootY: L.root.position.y, azRot: rot(L.az.rotation), elRot: rot(L.el.rotation) })),
    loader: { state: ud.loader.state, t: ud.loader.t, tgt: ud.loader.tgt ? ud.launchers.indexOf(ud.loader.tgt) : null, pos: v3(ud.loader.pos), yawA: ud.loader.yawA, loaded: ud.loader.loaded,
      path: ud.loader.path ? ud.loader.path.map(v3) : null, rootP: v3(ud.loader.root.position), rootRy: ud.loader.root.rotation.y },
    fanY: ud.fan.root.position.y, dead: !!ud.dead } : null;
  return {
    id: id(o), type: D.type, side: D.side, dead: !!o.dead, ship: !!o.ship, sinking: o.ship ? o.ship.sinking !== undefined : false, attached: !!pw,
    parent: { p: v3(pp), q: q4(pq) }, root: { p: v3(o.mesh.position), q: q4(o.mesh.quaternion) }, yawRot: rot(ud.yaw.rotation), pitchRot: rot(ud.pitch.rotation),
    D: { mode: D.mode, tgt: !!D.tgt, key: keyOf(D.key), lockT: D.lockT, scanT: D.scanT, losT: D.losT, los: D.los, lostT: D.lostT, d: D.d,
      yaw: D.yaw, pitch: D.pitch, burstT: D.burstT, pauseT: D.pauseT, roundT: D.roundT, flakT: D.flakT, mslCd: D.mslCd, salvo: D.salvo, salvoT: D.salvoT, cell: D.cell, spin: D.spin, spinWas: D.spinWas,
      radarA: D.radarA, blink: D.blink, flashT: D.flashT, heat: D.heat, lastUpd: num(D.lastUpd), losWas: D.losWas ?? null, jamT: num(D.jamT), dwell: num(D.dwell), aim: D.aim ? v3(D.aim) : null,
      wy: num(D.wy), wp: num(D.wp), err: num(D.err), cellsSpent: num(D.cellsSpent), salvoWait: num(D.salvoWait), srT: num(D.srT), srSee: D.srSee ?? null },
    beam: B ? { st: B.st, t: B.t, dwell: B.dwell, dmgAcc: B.dmgAcc, end: v3(B.end), len: B.len, blocked: B.blocked, smoke: num(B.smoke), line: B.line.visible, g: B.g.visible, spot: B.spot.visible } : null,
    tells: { radarRy: ud.radar ? ud.radar.rotation.y : null, dishRx: ud.dish ? ud.dish.rotation.x : null, dishRz: ud.dish ? ud.dish.rotation.z : null, spinRz: (ud.spin || []).map(s => s.rotation.z),
      flashes: (ud.flashes || []).map(f => [f.visible, f.rotation.z, f.scale.x]), lamp: ud.lamp ? ud.lamp.visible : null, covers: (ud.cells || []).map(c => c.cover.visible),
      glow: ud.glow ? [ud.glow.color.r, ud.glow.color.g, ud.glow.color.b] : null, fin: ud.finM ? [ud.finM.color.r, ud.finM.color.g, ud.finM.color.b] : null },
    site,
  };
}
const cmOf = () => { const { CM, RWR } = CMM, cs = CMM.__cm(); return { flares: CM.flares.map(f => ({ ...f })), chaff: CM.chaff.map(c => ({ ...c })), smoke: CM.smoke.map(s => ({ ...s, col: [...s.col] })), stats: { ...CM.stats },
  seq: cs.seq, np: cs.np, pool: cs.pool, rwr: { n: RWR.n, mode: RWR.mode, p: RWR.p, launch: RWR.launch, locked: !!RWR.locked, laser: RWR.laser, t: RWR.t } }; };
function defOf(W, PL) {
  const def = W.defence, ext = def.__st();
  return {
    launchFeedT: ext.launchFeedT, decoyFeedT: ext.decoyFeedT,
    units: [...def.units].map(defUnitOf),
    missiles: def.missiles.map(m => ({ p: v3(m.p), dir: v3(m.dir), spd: m.spd, age: m.age, type: m.launcher.def.type, side: m.side, launcher: id(m.launcher), key: keyOf(m.key),
      tgt: m.tgt ? id(m.tgt) : null, player: m.player, track: trackOf(W, m, PL), tp: [m.tp.x, m.tp.y, m.tp.z], tv: [m.tv.x, m.tv.y, m.tv.z], guided: m.guided, losT: m.losT, smokeT: m.smokeT, decoy: !!m.decoy,
      tried: m.cmTried ? [...m.cmTried] : [], vis: visSer(m.vis), flame: m.vis ? null : m.mesh.getObjectByName('flame').visible })),
    fading: ext.fading.map(visSer),
    cm: cmOf(),
  };
}
// units gone from W.units that a unit still names as its target or raid (the JS holds the objects), by id
function ghostsOf(W) {
  const inW = new Set(W.units), out = new Map();
  for (const u of W.units) for (const t of [u.target, u.raid]) if (t && typeof t === 'object' && t.p && t.hp !== undefined && !t.player && !t.I && !inW.has(t) && W.islands.indexOf(t) < 0 && !out.has(id(t))) out.set(id(t), unitOf(W, t));
  return [...out.values()].sort((a, b) => a.id - b.id);
}
function state(W, pl) {
  return {
    ...glob(W), doctrine: W.doctrine, tech: techOf(W), policy: policyOf(W),
    P: { mat: W.P.mat, fuel: W.P.fuel, fuelMax: W.P.fuelMax ?? null }, E: { mat: W.E.mat, fuel: W.E.fuel, bship: W.E.bship },
    islands: W.islands.map(islandOf), units: W.units.map(u => unitOf(W, u)), ghosts: ghostsOf(W), proj: W.proj.map(b => projOf(W, b)),
    pl: { alive: !!pl.alive, inCave: !!pl.inCave, landed: !!pl.landed, kind: pl.kind, pos: v3(pl.pos), vel: v3(pl.vel), hitR: num(pl.hitR), detect: num(pl.detect) },
    def: defOf(W, pl),
    navy: navyOf(W),
    ground: groundOf(W),
    rot: rotOf(W),
    people: peopleOf(),
    air: airOf(W),
  };
}
// ---- the ships' naval half (as tools/golden/naval/navy.mjs records it: the live sea, each ship's motion, damage model,
// lifts, turrets), for the ships' phase and the decks computed by ngc-naval
const comp = c => ({ i: c.i, u: c.u, th: c.th, ph0: c.ph0, ph: c.ph, w: c.w, k: c.k, kg: c.kg, a: c.a, dir: c.dir, dx: c.dx, dz: c.dz });
const seaDump = s => ({ ss: s.ss, hs: s.hs, tp: s.tp, name: s.name, dir: s.dir, n: s.n, t: s.t, live: s.comps.length, all: (s._all || s.comps).map(comp) });
const dmgDump = N => { const s = N.state; return { plants: s.plants.slice(), steering: s.steering, jamDir: s.jamDir, comp: s.comp.map(c => ({ ...c })), fires: s.fires.map(f => ({ ...f })), sunk: s.sunk, speedK: s.speedK, steerK: s.steerK, jam: s.jam, list: s.list, trim: s.trim, settle: s.settle, events: s.events.map(e => ({ ...e })) }; };
const shipSer = u => {
  const mo = u.mo, P = u.parts;
  return {
    id: id(u), type: u.type, side: u.side, p: v3(u.p), v: v3(u.v), yaw: u.yaw, w: u.w, speed: u.speed, max: u.max, hp: u.hp, hpMax: u.hpMax, sinking: u.sinking ?? null, gone: !!u.gone, ext: !!u.ext,
    lastHit: num(u.lastHit), path: u.path.map(p => [p[0], p[1]]), wakeT: u.wakeT, launchT: u.launchT, sky: skyOf(u.sky), att: { ...u.att }, frameP: u._frameP ? v3(u._frameP) : null,
    mo: { heave: mo.heave, pitch: mo.pitch, roll: mo.roll, vHeave: mo.vHeave, vPitch: mo.vPitch, vRoll: mo.vRoll, heel: mo.heel, trim: mo.trim, t: mo.t, ph: mo.ph.slice() },
    dmg: u.dmgN ? dmgDump(u.dmgN) : null,
    lifts: P.lifts ? P.lifts.map(l => ({ y: l.y, target: l.target, moving: l.moving })) : null, jbd: P.jbdK ?? null,
    turrets: P.turrets ? P.turrets.map(t => ({ heat: t.userData.heat, cz: t.userData.barrels.position.z })) : null,
  };
};
let deckLog = null;
const deckSer = D => ({ entries: D.entries.map(e => ({ id: id(e), name: e.name, player: !!e.player, kind: e.kind, seq: e.seq, prio: e.prio, state: e.state, t: e.t, s: e.s, spotI: e.spotI,
    path: e.path.map(p => [p[0], p[1]]), k: e.k, hdgEnd: e.hdgEnd ?? null, asked: e.asked, why: e.why ?? '', skip: !!e.skip,
    A: { tow: e.A.tow ? { ...e.A.tow } : null, cat: e.A.cat ? e.A.cat.state : null, sweepMode: e.A.sweepMode ?? null } })),
  log: D.log.map(l => ({ ...l })), jbd: D.jbd, catGap: D.catGap, why: D.why, stats: { ...D.stats }, landing: D.landing, seq: D.seq,
  directors: D.directors.map(P => ({ lx: P.lx, lz: P.lz, yaw: P.yaw, mode: P.mode, on: P.on, walking: P.walking ?? null })) });
const navyOf = W => ({ sea: seaDump(W.sea), ships: W.units.filter(u => u.dims).map(shipSer) });
// ---- (seventh pass) the ground war (groundwar.js, groundsim.js, casevac.js) as gen/gsstate.mjs and groundwar.mjs record
// it, the war's objects by id (a structure: 2^48 + island * 65536 + its index, the port's token for it); the rotary
// module's transports as the ground war reads them (their AI's phase, LZ, hot check)
const structTok = (W, s) => 2 ** 48 + W.islands.indexOf(s.I) * 65536 + s.I.structs.indexOf(s);
const objTok = (W, o) => (o && o.I && o.kind && W.islands.includes(o.I)) ? structTok(W, o) : id(o);
const figsOf = Q => Q.figs.map(F => ({ st: F.st, x: F.x, z: F.z, yaw: F.yaw, gw: !!F.gw }));
const footOf = (W, foot) => Object.keys(W.rotary.FOOT).find(k => W.rotary.FOOT[k] === foot) ?? null;
const lzOf = r => r ? { x: r.x, y: r.y, z: r.z, hdg: r.hdg } : null;
function groundOf(W) {
  const GW = W.ground, GS = GW.sim, CV = GW.CV;
  return {
    gs: gsState(GS),
    gw: {
      proxies: GW.proxies.map(P => ({ id: id(P), side: P.side, p: v3(P.p), hp: P.hp, hpMax: P.hpMax, r: P.r, target: W.islands.indexOf(P.target), landed: !!P.landed, capTime: P.capTime,
        members: P.members.map(u => u.id), squads: P.squads.map(S => [S.id, !!S.marines]), wiped: P.wiped, captured: P.captured, home: W.islands.indexOf(P.home), formed: !!P.formed, holding: nul(P.holding) })),
      landings: GW.landings.map(L => ({ transport: id(L.u), q: SQ_IDS.get(L.Q) ?? null, side: L.side, I: L.I.id, n: L.n, trimmed: !!L.trimmed, formed: !!L.formed, curS: L.curS ? L.curS.id : null, units: L.units.map(u => u.id),
        proxy: id(L.P), figs: figsOf(L.Q) })),
      lcacs: GW.lcacs.map(L => ({ x: L.x, z: L.z, yaw: L.yaw, v: L.v, route: L.route, beach: { sc: L.beach.sc, a: L.beach.a, land: L.beach.land, edge: L.beach.edge, sea: L.beach.sea }, I: L.I.id,
        type: L.type, phase: L.phase, t: L.t, ramp: L.ramp, lift: L.lift, prop: L.prop, i: L.i, mbt: L.mbt ? L.mbt.id : null })),
      hoverT: GW.hoverT, mbtT: GW.mbtT, playerFiredT: GW.playerFiredT, bank: GW.bank, kills: [...GW.kills].map(([I, k]) => [I.id, { ...k }]), godPlayer: GW.godPlayer, lzT: nul(GW.lzT),
      idle: GS.units.filter(u => u.idleT !== undefined).map(u => [u.id, u.idleT]), sid: globalThis.__gwSid.map(([o, n]) => [objTok(W, o), n]),
      careT: [...globalThis.__gwCareT], noteT: [...globalThis.__gwNoteT],
      cv: { huey: { aboard: [...CV.huey.aboard], loadT: CV.huey.loadT, wasLanded: CV.huey.wasLanded },
        flights: CV.flights.map(F => ({ u: id(F.u), I: F.I.id, aboard: F.aboard, loadT: F.loadT, done: F.done, home: F.home, tick: nul(F.tick) })),
        sickbay: CV.sickbay.map(s => s.t), ready: CV.ready, stats: { ...CV.stats } },
    },
    trans: W.units.filter(u => u.rot && u.rot.AI && (u.kind === 'ch46' || u.kind === 'mv22')).map(u => ({ id: id(u), kind: u.kind, transit: u.rot.AI.phase === 'transit' && !u.rot.deployed,
      lz: u.lz ? [u.lz.x, u.lz.z] : null, hotChecked: nul(u.hotChecked) })),
  };
}
// The war's view, keyed, for a call's before / after (what it changed).
function view(W) {
  const m = new Map();
  m.set('order', JSON.stringify(W.units.map(u => id(u))));
  for (const u of W.units) m.set('u' + id(u), JSON.stringify(unitOf(W, u)));
  m.set('P', JSON.stringify({ mat: W.P.mat, fuel: W.P.fuel })); m.set('E', JSON.stringify({ mat: W.E.mat, fuel: W.E.fuel, bship: W.E.bship }));
  m.set('glob', JSON.stringify(glob(W)));
  W.islands.forEach((I, k) => m.set('i' + k, JSON.stringify(islandOf(I))));
  m.set('projN', JSON.stringify(W.proj.length));
  W.proj.forEach((b, k) => m.set('b' + k, JSON.stringify(projOf(W, b))));
  m.set('defs', JSON.stringify([...W.defence.units].map(o => id(o))));
  m.set('cm', JSON.stringify(cmOf()));
  m.set('tech', JSON.stringify(techOf(W)));
  return m;
}
function diff(W, a, b) {
  const pre = {}, post = {};
  for (const [k, v] of b) if (a.get(k) !== v) { post[k] = JSON.parse(v); pre[k] = a.has(k) ? JSON.parse(a.get(k)) : null; }
  for (const [k, v] of a) if (!b.has(k)) { pre[k] = JSON.parse(v); post[k] = null; }
  const out = { pre, post };
  if (post.defs) { const was = new Set(pre.defs || []); out.newDefs = [...W.defence.units].filter(o => !was.has(id(o))).map(defUnitOf); }
  return out;
}
const ser = v => v === undefined ? null : v === null ? null : typeof v === 'object' ? (v.isVector3 ? v3(v) : Array.isArray(v) ? v.map(ser) : id(v)) : v;

// ---- which steps are kept: something of the step's own happens in it (a budget and a spacing per reason)
// (sixth pass: the budgets of what other goldens prove too (the rounds: proj.json; the missiles: defence.json) cut to
// keep the file small; the edges are kept whatever the budgets)
const BUDGET = { proj: [6, 300], msl: [5, 300], fall: [4, 30], legacy: [4, 600], built: [3, 300], gunfix: [4, 60], cap: [4, 30], rebuild: [3, 60],
  grow: [3, 300], tech: [4, 1], think: [4, 1200], every: [1, 1],
  gfire: [5, 20], strafe: [3, 300], flak: [6, 20], stow: [3, 1], crash: [3, 1], home: [3, 300], floor: [3, 1], hunt: [4, 1], tracer: [4, 1],
  edge: [30, 1], ghost: [4, 1], deck: [8, 45],
  pstrafe: [14, 2] };   // (eighth pass: a gunship of the war's own strafing a squad proxy: the WASPs the probes make hunt them)
const legacy = u => !u.rot && !u.sim && !u.drone && !u.dims && !u.ext && !u.dead;
function interesting(W, dt, step, thinking, thinks) {
  const out = [];
  if (W.units.some(u => u.dying && !u.rot && !u.dead)) out.push('fall');
  if (W.islands.some(I => I.cap && I.cap.t > 0.85)) out.push('cap');
  if (W.islands.some(I => I.structs.some(s => s.kind === 'aa' && !s.dead && s.building > 0 && s.building - dt <= 0))) out.push('built');
  if (W.units.some(u => u.dims && u.sinking === undefined && u.guns.some(g => g.dead && g.rebuild - dt <= 0))) out.push('gunfix');
  if (W.econT + dt >= 1 && W.islands.some(I => I.owner && I.structs.some(s => s.dead && s.kind !== 'aa' && s.side === I.owner && s.rebuild <= 1.5))) out.push('rebuild');
  for (const sd of [1, 2]) { const T = W.tech[sd], c = T && T.current; if (c && c.t + dt >= c.time) out.push('tech'); }
  if (W.defence.missiles.length) out.push('msl');
  if (W.units.some(u => !u.rot && !u.sim && !u.drone && !u.dims && !u.ext && !u.dead)) out.push('legacy');
  if (W.proj.length) out.push('proj');
  if (W.islands.some(I => I.structs.some(s => !s.dead && s.mesh.userData.state && s.mesh.userData.state.grow < 1))) out.push('grow');
  if (thinking) out.push('think');
  if (step % 450 === 225) out.push('every');
  if (W.deck.entries.length) out.push('deck');   // (seventh pass: the deck's queue on ngc-naval's DeckOps)
  if (W.units.some(u => legacy(u) && u.type === 'gunship' && u.target && u.target.ground)) out.push('pstrafe');
  // (sixth pass) the war's own aircraft and the bare guns, near what they do
  const TH = W0z.terrainH, gyAt = (x, zz) => Math.max(TH(x, zz), 0, W.deckY(x, zz));
  for (const u of W.units) {
    if (!legacy(u)) continue;
    if (u.dying) { if (u.p.y + (u.v.y - 15 * dt) * dt < gyAt(u.p.x, u.p.z) + 1.5) out.push('crash'); continue; }
    if (u.type === 'gunship' && !u.target && (u.retarget || 0) - dt <= 0) out.push('hunt');
    if (u.type === 'gunship' && u.target && u.target.p && u.target.hp !== undefined && !W.units.includes(u.target)) out.push('ghost');
    if (u.type === 'gunship' && u.target) {
      out.push('strafe');
      if ((u.retarget || 0) - dt <= 0) out.push('hunt');
      const t = u.target === 'player' ? null : u.target.p || (u.target.I ? { x: u.target.x, y: u.target.y + u.target.h, z: u.target.z } : null);
      if (t && u.cd - dt <= 0 && Math.hypot(t.x - u.p.x, t.y - u.p.y, t.z - u.p.z) < 125) out.push('gfire');
    }
    if (u.type !== 'gunship') {
      const I = u.target;
      if (!I || I.owner === u.side) { out.push('home'); const [x, , zz] = W.sim.launchPoint(u.side); if (Math.hypot(x - u.p.x, zz - u.p.z) < 12.5 + Math.hypot(u.v.x, u.v.z) * dt) out.push('stow'); }
      if (u.p.y + u.v.y * dt < gyAt(u.p.x, u.p.z) + 3.5) out.push('floor');
    }
  }
  for (const I of W.islands) for (const s of I.structs) if (s.kind === 'aa' && !s.def && !s.dead && !s.building && (s.cd ?? 0) - dt <= 0 &&
    W.units.some(u => u.side !== s.side && !u.dead && !u.dying && !u.dims && !u.ground && Math.hypot(u.p.x - s.x, u.p.y - s.y - 2.4, u.p.z - s.z) < 160)) {
    out.push('flak');
    if (W.units.some(u => u.side !== s.side && !u.dead && !u.dying && !u.dims && !u.ground && Math.hypot(u.p.x - s.x, u.p.y - s.y - 2.4, u.p.z - s.z) < 50)) out.push('tracer');
  }

  return out;
}
// ---- probes (at steps of their own, before anything is recorded): the war's own aircraft, which SIM MODE never makes
// (its rotary module flies every type): a guard gunship, a transport and a drone after an island (makeAir with the
// rotary module answering null, as war.js's fallback); a gun of each side and a ship's mount without their defence
// units (gunFire, the generic mount). The war goes on from them.
function probe(W, k) {
  const R = W.rotary, mk = R.make;
  R.make = () => null;
  try {
    if (k % 3 === 0) W.spawnGunship(2, null, null);
    if (k % 3 === 1) { const I = W.pickExpansion(); if (I) { const [x, y, z] = W.sim.launchPoint(2); W.sim.makeAir('transport', 2, x, y, z, { target: I }); } }
    if (k % 3 === 2) { const I = W.islands.find(J => J.owner !== 1 && !J.cave && W.aliveAA(J) === 0); if (I) { const [x, y, z] = W.sim.launchPoint(1); W.sim.makeAir('drone', 1, x, y, z, { target: I }); } }
  } finally { R.make = mk; }
  const bare = o => { if (W.defence.missiles.some(m => m.launcher === o)) return; W.defence.units.delete(o); delete o.def; };   // (the defence forgets it)
  if (k === 2 || k === 7) for (const sd of [1, 2]) { const s = W.islands.flatMap(I => I.structs).find(q => q.kind === 'aa' && q.def && !q.sam && !q.dead && q.side === sd && !q.building); if (s) bare(s); }
  if (k === 3) for (const u of [W.carrier, W.enemyCarrier]) if (u && u.sinking === undefined && u.guns.length && u.guns[0].def) bare(u.guns[0]);
}
// (sixth pass) thresholds, each just either side (at steps of their own, kept): a bare gun's reach to a RUNAWAY transport
// held over its pad (the tracer stream under 45 m, the gun's range 150 m: the gun is moved so the distance is the limit
// +- 1 mm); a transport 6 m +- 1 mm from its pad (settle or fly on); a drone of ours 12 m +- 5 mm from its deck (stowed or
// not); a war aircraft shot down whose fall ends 0.5 m +- 1 um over the sea this step (or does not).
function edge(W, k, dt) {
  const R = W.rotary, mk = R.make, e = [-1e-3, 1e-3][k % 2], kind = (k >> 1) % 9;
  R.make = () => null;
  try {
    const ours = W.islands.filter(I => I.owner === 1 && !I.cave);
    if (kind === 0 || kind === 1 || kind === 5) {
      // (kind 5: a RUNAWAY gun and a drone of ours over its pad)
      const D = (kind === 1 ? 150 : 45) + e, gs = kind === 5 ? 2 : 1, ft = kind === 5 ? 'drone' : 'transport', fh = kind === 5 ? 1.2 : 1.9;
      const s = W.islands.filter(I => I.owner === gs && !I.cave).flatMap(I => I.structs).find(q => q.kind === 'aa' && q.side === gs && !q.dead && !q.sam && !q.building && !W.defence.missiles.some(m => m.launcher === q));
      if (!s) return false;
      if (s.def) { W.defence.units.delete(s); delete s.def; }
      const I = s.I, u = W.sim.makeAir(ft, 3 - gs, I.pad.x, I.pad.h + fh, I.pad.z, { target: I });
      u.p.set(I.pad.x, I.pad.h + fh, I.pad.z); u.v.set(0, 0, 0);
      const dy = u.p.y - (s.y + 2.4), hd = Math.sqrt(D * D - dy * dy);
      s.x = I.pad.x - hd; s.z = I.pad.z; s.cd = 0;
      return true;
    }
    if (kind === 6) {
      // a WASP with nothing to do, 160 m +- 1 mm from a drone of ours held over a RUNAWAY pad (the hunt's reach); a gun of
      // ours whose building ends at exactly 0 this step
      const I = W.islands.find(J => J.owner === 2 && !J.cave);
      if (!I) return false;
      const o = W.sim.makeAir('drone', 1, I.pad.x, I.pad.h + 1.2, I.pad.z, { target: I });
      o.p.set(I.pad.x, I.pad.h + 1.2, I.pad.z); o.v.set(0, 0, 0);
      const u = W.spawnGunship(2, [I.pad.x, I.pad.h + 40, I.pad.z], null);
      u.p.set(I.pad.x + 160 + e, I.pad.h + 1.2, I.pad.z); u.retarget = 0; u.target = null;
      const g = W.islands.flatMap(J => J.structs).find(q => q.kind === 'aa' && q.side === 1 && !q.dead && !q.sam);
      if (g) g.building = dt;
      return true;
    }
    if (kind === 8) {
      // a WASP strafing a drone of ours that is stowed (dead) this step: the war takes the drone out, the WASP reads the
      // removed one's last place until its retarget (the next step is kept too: 'ghost')
      const I = W.islands.find(J => J.owner === 2 && !J.cave);
      if (!I) return false;
      const o = W.sim.makeAir('drone', 1, I.pad.x, I.pad.h + 1.2, I.pad.z, { target: I });
      o.p.set(I.pad.x, I.pad.h + 30, I.pad.z); o.v.set(0, 0, 0); o.dead = true;
      const u = W.spawnGunship(2, [I.pad.x + 60, I.pad.h + 30, I.pad.z], null);
      u.target = o; u.retarget = 0.5 + e;
      return true;
    }
    if (kind === 7) {
      // a transport over its pad that settles to 0.5 m +- 1 mm off its landed height (landed or not)
      const I = W.islands.find(J => J.owner === 1 && !J.cave);
      if (!I) return false;
      const gy = I.pad.h + 1.9, u = W.sim.makeAir('transport', 2, I.pad.x, gy, I.pad.z, { target: I });
      u.p.set(I.pad.x, gy + (0.5 + e) / (1 - 2 * dt), I.pad.z); u.v.set(0, 0, 0);
      return true;
    }
    if (kind === 2) {
      const I = W.islands.find(J => J.owner === 1 && !J.cave);
      if (!I) return false;
      const u = W.sim.makeAir('transport', 2, I.pad.x, I.pad.h + 8, I.pad.z, { target: I });
      u.p.set(I.pad.x + 6 + e, I.pad.h + 8, I.pad.z); u.v.set(0, 0, 0);
      return true;
    }
    if (kind === 3) {
      // (the deck sails this step before the drone flies: its place one frame on, from her velocity; +- 5 mm)
      const c = W.carrier, I = ours[0];
      if (!I || !c || c.sinking !== undefined) return false;
      const [, y] = W.sim.launchPoint(1), x = c.p.x + c.v.x * dt, z = c.p.z + c.v.z * dt;
      const u = W.sim.makeAir('drone', 1, x, y, z, { target: I });
      u.p.set(x + 12 + e * 5, y + 30, z); u.v.set(0, 0, 0);
      return true;
    }
    let x = NaN, z = NaN;   // open sea, off the first island that has some round it
    for (const I of W.islands) { for (let a = 0; a < 6.28 && isNaN(x); a += 0.4) { const px = I.x + Math.cos(a) * (I.r + 300), pz = I.z + Math.sin(a) * (I.r + 300); if (W0z.terrainH(px, pz) < -3 && W.deckY(px, pz) < -1) { x = px; z = pz; } } if (!isNaN(x)) break; }
    if (isNaN(x)) return false;
    const u = W.sim.makeAir('gunship', 2, x, 10, z);
    u.dying = true; u.hp = 0; u.v.set(0, 0, 0); u.p.set(x, 0.5 + 15 * dt * dt + e * 1e-3, z);
    return true;
  } finally { R.make = mk; }
}
// (sixth pass) more of the war's own aircraft, each where its branches are: a WASP on a raid onto one of our buildings (the
// strafe, the fire, the raid gone); a WASP by one of our aircraft (the hunt); a drone of ours sent to an island that is
// already ours, from below the ground (flyTo's floor, home, stowed aboard); one of our guns made bare and a RUNAWAY
// transport sent at its island (flak, the tracer stream); a war aircraft shot down (the fall onto the ground); a ship's
// gun knocked out with its rebuild due now and the stores at the price (10) and just under it.
function probe2(W, k, dt) {
  const R = W.rotary, mk = R.make;
  R.make = () => null;
  const ours = () => W.islands.filter(I => I.owner === 1 && !I.cave);
  try {
    if (k % 4 === 0) {
      const s = ours().flatMap(I => I.structs).find(q => !q.dead && q.kind !== 'aa');
      if (s) W.spawnGunship(2, [s.x + 40, s.y + 25, s.z], s);
      for (const [u, S, m] of [[W.carrier, W.P, 10], [W.enemyCarrier, W.E, 9.999]]) {
        const g = u && u.sinking === undefined && u.guns.find(q => !q.dead);
        if (g) { g.dead = true; g.hp = 0; g.rebuild = dt; S.mat = m; }   // (due at exactly 0 this step)
      }
    }
    if (k % 4 === 1) {
      const o = W.units.find(u => u.side === 1 && !u.dead && !u.dying && (u.type === 'drone' || u.type === 'escort' || u.type === 'squad'));
      if (o) W.spawnGunship(2, [o.p.x + 90, Math.max(o.p.y, 20), o.p.z], null);
    }
    if (k % 4 === 2) {
      const I = ours()[k % Math.max(1, ours().length)];
      if (I) W.sim.makeAir('drone', 1, I.pad.x + 30, I.pad.h - 3, I.pad.z, { target: I });
    }
    if (k % 4 === 3) {
      const s = W.islands.flatMap(I => I.structs).find(q => q.kind === 'aa' && q.def && !q.sam && !q.dead && q.side === 1 && !q.building && !W.defence.missiles.some(m => m.launcher === q));
      if (s) {
        W.defence.units.delete(s); delete s.def;
        const [x, y, z] = [s.x + 420, 60, s.z + 120];
        W.sim.makeAir('transport', 2, x, y, z, { target: s.I });
      }
      const u = W.units.find(u => legacy(u) && !u.dying && u.p.y < 80);
      if (u) { u.dying = true; u.hp = 0; }
    }
  } finally { R.make = mk; }
}

const cases = [];
const CFGS = process.env.UPD_QUICK ? [{ seed: 4, tech: 'all', tmax: +process.env.UPD_QUICK }]
  : [{ seed: 4, tech: 'all', tmax: 900 }, { seed: 11, tech: 'default', tmax: 900 }, { seed: 23, tech: 'all', tmax: 900 }];
// (seventh pass) each war runs twice: a scan, which notes the steps where the ground war does something of its own (a
// landing, the rotary module's hot-LZ choice, a launch, a landing craft's phase, a proxy wiped or landed, a casualty
// loaded, a round on a ground unit, its events), then the run that records, keeping those steps too (the war is the same:
// recording draws no dice; checked by the dice count every 900 steps)
const GW_BUDGET = [4, 30], GW_EV_BUDGET = [3, 120];
// (the scan runs in a process of its own: lazily built tables draw dice the first time a war uses them, so each pass
// must start from a fresh process and run the wars in the same order)
const SCAN_OUT = process.env.UPD_SCAN_OUT;
if (!SCAN_OUT) {
  const os = await import('node:os'), fs = await import('node:fs'), path = await import('node:path'), cp = await import('node:child_process');
  const tmp = path.join(os.tmpdir(), `ngc-update-scan-${process.pid}.json`);
  const r = cp.spawnSync(process.execPath, [new URL(import.meta.url).pathname], { env: { ...process.env, UPD_SCAN_OUT: tmp }, stdio: ['ignore', 'inherit', 'inherit'] });
  if (r.status !== 0) throw new Error('update.mjs exporter: the scan failed');
  const sc = JSON.parse(fs.readFileSync(tmp, 'utf8')); fs.rmSync(tmp);
  CFGS.forEach((c, i) => { c.sk = new Map(sc[i].sk); c.sig = sc[i].sig; });
}
for (const cfg of CFGS) for (const scanning of [!!SCAN_OUT]) {
  if (scanning) cfg.sk = new Map(), cfg.sig = [];
  ids = new WeakMap(); nextId = 1;
  let step = 0, dice = 0, depth = 0, rec = null, base = 0, W0 = null, thinks = 0;
  const kept = {};
  globalThis.__wtCall = null; globalThis.__wtMark = null; globalThis.__wtOpen = null; globalThis.__wtClose = null;
  globalThis.__gwSid = [];
  PEOPLE_FROM = SQUADS.length;
  await runWar({ ...cfg, blue: 'BALANCED', red: 'DEFAULT', pilot: 'ai', feed: (t, k) => { if (deckLog) deckLog.push(['feed', t]); if (rec && depth === 0) rec.tape.push({ f: 'feed', a: [t, k ?? 'info'] }); }, hook({ W, T, z }) {
    W0 = W; W0z = z;
    RS.W = W; RS.id = id; globalThis.__id = id;   // (eighth pass: the rotary tape names units by this exporter's ids)
    AS.W = W; AS.id = id; AT.dice = () => dice; wrapDeck(W);   // (eighth pass: the air war's tape)
    GT.GS = W.ground.sim; GT.draws = 0; GT.rec = null;
    const g0 = Math.random; Math.random = () => { const v = g0(); dice++; GT.draws++; rotDie(); if (rec) rec.draws.push(v); return v; };
    // a call into another domain: its arguments, its dice, what it changed of the war
    const taped = (f, a, run, extra, rotTape) => {
      if (!rec || depth > 0) return run();
      const d0 = dice, pre = view(W);
      nest = [];
      if (rotTape === true) rotBegin();   // (eighth pass: what the rotary module asks of other domains inside the call)
      if (rotTape === 'air') AT.rec = { tape: [] };   // (... and the air war)
      depth++; let r; try { r = run(); } finally { depth--; }
      const rt = rotTape === true ? rotEnd() : null;
      const at = rotTape === 'air' ? AT.rec.tape : null; AT.rec = null;
      const e = { f, a, dice: [d0 - base, dice - base], ...diff(W, pre, view(W)) };
      if (rt) e.rt = rt;
      if (at) e.at = at;
      if (r !== undefined) e.r = ser(r);
      if (extra) Object.assign(e, extra(r));
      if (nest.length) e.gin = nest;
      nest = null;
      rec.tape.push(e); return r;
    };
    // (seventh pass) a call into the ground war: run by the port in the test. Recorded with the Marines' tape inside it
    // (mt), its dice and what it changed of the war; what it calls of the war (the feed, the sea lanes, the rotary
    // module's LZ choice, the ships' damage...) is on the tape after it, at the top level, in its order (`inner` entries)
    let inGW = 0, nest = null, nesting = 0;
    const gtaped = (f, a, run, extra) => {
      if (!rec || inGW) return run();
      // (inside another domain's call: a crash's W.blast from the rotary module reaches the ground war too)
      if (depth > 0) return nested(f, a, () => run(), extra ? r => ({ r: ser(r), ...extra(r) }) : r => ser(r));
      const e = { f, a }; rec.tape.push(e);
      const k0 = rec.tape.length, d0 = dice, pre = view(W);
      GT.rec = []; inGW++;
      let r; try { r = run(); } finally { inGW--; }
      e.mt = snap(GT.rec); GT.rec = null;
      e.dice = [d0 - base, dice - base]; e.inner = rec.tape.length - k0;
      Object.assign(e, diff(W, pre, view(W)));
      if (r !== undefined) e.r = ser(r);
      if (extra) Object.assign(e, extra(r));
      return r;
    };
    // a call into the ground war from inside another domain's taped call (the rotary module's landing, its hot-LZ
    // choice, the Sea Knight's unload hook): kept on that call's entry (gin), in order, with its own Marines' tape
    const nested = (f, a, run, out) => {
      if (!rec || inGW || nesting || depth === 0) return run({});
      if (!nest) throw new Error('update.mjs exporter: ' + f + ' inside an untaped call');
      const prev = GT.rec; GT.rec = [];
      const d0 = dice, e = { f, a }; nesting++;
      let r; try { r = run(e); } finally { nesting--; }
      e.dice = [d0 - base, dice - base]; e.mt = snap(GT.rec); GT.rec = prev;
      if (out) e.r = out(r);
      nest.push(e); return r;
    };
    // a query: arguments and answer (and the dice, which must be none)
    const query = (f, a, run, out = x => x) => {
      if (!rec || depth > 0) return run();
      const d0 = dice; depth++; let r; try { r = run(); } finally { depth--; }
      rec.tape.push({ f, a, r: out(r), dice: [d0 - base, dice - base] }); return r;
    };
    const wrap = (obj, k, f) => { const o = obj[k].bind(obj); obj[k] = (...a) => f(o, ...a); };
    globalThis.__wtCall = (f, a, run) => taped(f, f === 'makeAir' ? [a[0], a[1], a[2], a[3], a[4], a[5] ? { target: tgtOf(W, a[5].target), reinforce: !!a[5].reinforce } : null] : a.map(ser), run,
      f === 'makeShip' ? r => ({ naval: shipSer(r) }) : undefined, f === 'makeAir');
    let open = null;
    globalThis.__wtOpen = f => { if (!rec || depth > 0) return; open = { f, d0: dice, pre: view(W) }; depth++; };
    globalThis.__wtClose = f => { if (!open) return; depth--; rec.tape.push({ f, a: [], dice: [open.d0 - base, dice - base], ...diff(W, open.pre, view(W)) }); open = null; };
    globalThis.__wtMark = m => { if (rec && depth === 0) rec.marks.push([m, dice - base, rec.tape.length]); };
    wrap(W.rotary, 'update', (o, u, dt, pl, peace) => taped('rot.update', [id(u), dt, !!peace], () => o(u, dt, pl, peace), undefined, true));
    wrap(W.rotary, 'tick', (o, dt) => taped('rot.tick', [dt], () => o(dt), undefined, true));
    wrap(W.air, 'update', (o, u, dt, pl) => taped('air.update', [id(u), dt], () => o(u, dt, pl), undefined, 'air'));
    wrap(W.air, 'frame', (o, dt, pl) => taped('air.frame', [dt], () => o(dt, pl), undefined, 'air'));
    wrap(W.air, 'think', (o, pl) => taped('air.think', [], () => o(pl), undefined, 'air'));
    wrap(W.ground, 'update', (o, dt, pl, peace) => gtaped('gw.update', [dt, !!peace], () => o(dt, pl, peace)));
    wrap(W.ground, 'think', (o, pl) => gtaped('gw.think', [], () => o(pl)));
    wrap(W.ground, 'segHit', (o, b, from) => gtaped('segHit', [W.proj.indexOf(b), v3(from)], () => o(b, from), () => ({ left: projOf(W, b) })));
    wrap(W.ground, 'blast', (o, x, y, z, r, dmg, side) => gtaped('gwBlast', [x, y, z, r, dmg, side], () => o(x, y, z, r, dmg, side)));
    wrap(W.ground, 'presence', (o, I, side) => inGW ? o(I, side) : query('presence', [W.islands.indexOf(I), side], () => o(I, side)));   // (the ground war's own: the port's)
    // (seventh pass) the ground war's entry points the rotary module calls; a landing's stick (the rotary module's
    // squad.js figures, stepped by the ground war: its own dice) on the Marines' tape
    const wrapStick = (Q, u) => {
      const q0 = Q.update.bind(Q);
      Q.update = (dt, t) => { const d0 = dice; depth++; try { q0(dt, t); } finally { depth--; } if (GT.rec) GT.rec.push({ f: 'stick.update', a: [id(u), dt, t], s: figsOf(Q), d: [d0 - base, dice - base] }); };
    };
    wrap(W.ground, 'landing', (o, u, U, side, I) => nested('landing', [id(u), side, I.id, u.kind ?? null, !!U.AI], () => { const P = o(u, U, side, I); wrapStick(U.squad, u); return P; },
      P => ({ proxy: id(P), figs: figsOf(U.squad) })));
    wrap(W.ground, 'hotLZ', (o, I, side, foot, choose) => nested('hotLZ', [W.islands.indexOf(I), side, footOf(W, foot)],
      e => o(I, side, foot, (J, ft, offs) => { const r = choose(J, ft, offs); (e.lz ||= []).push({ a: [[J.pad.x, J.pad.h, J.pad.z], W.islands.findIndex(K => K.structs === J.structs), footOf(W, ft), offs ?? null], r: lzOf(r) }); return r; }),
      lzOf));
    wrap(W.rotary, 'chooseLZ', (o, J, ft, offs) => query('chooseLZ', [[J.pad.x, J.pad.h, J.pad.z], W.islands.findIndex(K => K.structs === J.structs), footOf(W, ft), offs ?? null], () => o(J, ft, offs), lzOf));
    wrap(W.ground.CV, 'landing', (o, u, U, I) => {
      const p0 = U.AI.hooks.unload; let pd = null;
      U.AI.hooks.unload = (ai, dt) => (pd = p0(ai, dt));
      const F = o(u, U, I), h = U.AI.hooks.unload;
      U.AI.hooks.unload = (ai, dt) => nested('cv.unload', [id(u), W.ground.CV.flights.indexOf(F), dt, v3(u.p)], e => { const r = h(ai, dt); e.prev = pd; return r; }, r => r);
      U.AI.hooks.unload.__cv = h.__cv;   // (eighth pass: still casevac.js's hook to the rotary snapshot)
      return F;
    });
    // (seventh pass) the deck as the JS had it just before its update and after, with its callbacks to the callers (the
    // air war's: attach answered, the rest in order) and its feed: ngc-naval's DeckOps runs it in the test
    const CBS = ['attach', 'onAirborne', 'onCancel', 'onSpot', 'onUnspot'];
    let deckRec = null;
    wrap(W.deck, 'update', (o, dt, s) => taped('deck.update', [dt, !!s.ship, s.obstacles.map(b => [b.lx, b.lz, b.r, b.why]), !!s.landing], () => {
      if (!rec || depth !== 1) return o(dt, s);
      for (const e of W.deck.entries) for (const k of CBS) if (e[k] && !e[k].__dl) {
        // (logged in the order the deck calls them; what the callback itself says is the air war's, not logged)
        const f0 = e[k], g = (...a) => { const ent = [k, id(e), ...(k === 'onCancel' ? [a[1]] : [])], was = deckLog; if (was) was.push(ent); deckLog = null;
          let r; try { r = f0(...a); } finally { deckLog = was; } if (k === 'attach') ent.push(!!r, e.A.cat ? e.A.cat.state : null); return r; };   // (attach: what the caller put on the catapult)
        g.__dl = 1; e[k] = g;
      }
      const pre = deckSer(W.deck); deckLog = [];
      let r; try { r = o(dt, s); } finally { deckRec = { pre, log: deckLog, post: deckSer(W.deck), now: W.time }; deckLog = null; }
      return r;
    }, () => { const d = deckRec; deckRec = null; return d ? { deck: d } : {}; }, 'air'));   // (eighth pass: its callbacks are the air war's: on its tape)
    wrap(W, 'deckY', (o, x, zz, sk = 0) => query('deckY', [x, zz, sk], () => o(x, zz, sk)));
    wrap(W, 'shipAt', (o, x, zz) => query('shipAt', [x, zz], () => o(x, zz), r => r ? id(r) : null));
    wrap(z.nav, 'wet', (o, x, zz) => query('wet', [x, zz], () => o(x, zz)));
    wrap(z.nav, 'nearestWater', (o, x, zz) => query('nearestWater', [x, zz], () => o(x, zz), r => [r[0], r[1]]));
    wrap(z.nav, 'path', (o, ...a) => query('path', a, () => o(...a), r => r.map(q => [q[0], q[1]])));
    // (eighth pass) the sea lanes asked inside the air war's calls: on its tape
    for (const k of ['wet', 'nearestWater', 'path']) { const f = z.nav[k]; z.nav[k] = (...a) => airTape(k, a, () => f(...a), r => (k === 'path' ? r.map(q => [q[0], q[1]]) : k === 'nearestWater' ? [r[0], r[1]] : r)); }
    wrap(T, 'onOwner', (o, I, was) => query('onOwner', [W.islands.indexOf(I), was], () => o(I, was), () => null));
    globalThis.__wtShipHit = (t, f, k) => query('shipHit', [id(t), k], f, () => null);
    // (the scan: what the ground war did in a step, from its state before and after and the calls it made)
    let gwIn = 0, nLand = 0, nHot = 0, nHit = 0;
    const gwSig = W => { const GW = W.ground, GS = GW.sim; return { land: nLand, hot: nHot, hit: nHit, lcacs: GW.lcacs.map(L => L.phase).join(), hover: GW.hoverT, mbt: GW.mbtT,
      prox: JSON.stringify(GW.proxies.map(P => [P.wiped, P.captured, P.landed, P.holding ?? null])), aboard: GW.CV.flights.reduce((s, F) => s + F.aboard, 0) + ':' + GW.CV.flights.length,
      lz: JSON.stringify(W.units.filter(u => u.rot && (u.kind === 'ch46' || u.kind === 'mv22')).map(u => u.lz ? [u.lz.x, u.lz.z] : null)), units: GS.units.length,
      deck: JSON.stringify([W.deck.entries.map(e => [e.state, e.spotI]), W.deck.stats]) }; };
    const gwKinds = (W, a) => { const b = gwSig(W), out = [];
      if (b.land > a.land) out.push('gw.landing'); if (b.hot > a.hot) out.push('gw.hotLZ'); if (b.hit > a.hit) out.push('gw.hit');
      if (b.lcacs !== a.lcacs) out.push('gw.lcac'); if (b.hover > a.hover || b.mbt > a.mbt) out.push('gw.launch'); if (b.prox !== a.prox) out.push('gw.proxy');
      if (b.aboard !== a.aboard) out.push('gw.casevac'); if (b.lz !== a.lz) out.push('gw.lz'); if (b.deck !== a.deck) out.push('deck.move');
      for (const e of new Set(W.ground.sim.events.map(e => e.e))) out.push('gw.ev.' + e);
      return out; };
    { const gl = W.ground.landing, gh = W.ground.hotLZ, gu = W.ground.update, gt = W.ground.think, gs = W.ground.segHit;
      W.ground.landing = (...a) => { nLand++; return gl(...a); }; W.ground.hotLZ = (...a) => { if (!gwIn) nHot++; return gh(...a); };
      W.ground.update = (...a) => { gwIn++; try { return gu(...a); } finally { gwIn--; } }; W.ground.think = (...a) => { gwIn++; try { return gt(...a); } finally { gwIn--; } };
      W.ground.segHit = (...a) => { const r = gs(...a); if (r) nHit++; return r; }; }
    const u0 = W.update;
    const last = {};
    W.update = (dt, pl, peace) => {
      step++;
      if (step % 1800 === 900) probe(W, step / 1800 | 0);
      if (step % 1200 === 600) probe2(W, step / 1200 | 0, dt);
      const edged = step % 1200 === 300 && edge(W, step / 1200 | 0, dt);
      const thinking = !peace && W.thinkT - dt <= 0;
      if (thinking) thinks++;
      const bud = k => BUDGET[k] || (k.startsWith('gw.ev.') ? GW_EV_BUDGET : k === 'deck.move' ? [12, 20] : GW_BUDGET);
      if (step % 900 === 0) { if (scanning) cfg.sig.push(dice); else if (cfg.sig[step / 900 - 1] !== dice) throw new Error('update.mjs exporter: the recording run left the scan\'s war at step ' + step); }
      const why = scanning ? null : edged ? 'edge' : [...interesting(W, dt, step, thinking, thinks), ...(cfg.sk.get(step) || [])].find(k => (kept[k] || 0) < bud(k)[0] && step - (last[k] ?? -1e9) >= bud(k)[1]);
      if (!why) { const g0 = scanning ? gwSig(W) : null; u0(dt, pl, peace); if (scanning) { const k = gwKinds(W, g0); if (k.length) cfg.sk.set(step, k); } return; }
      kept[why] = (kept[why] || 0) + 1; last[why] = step;
      const before = state(W, pl);
      base = dice; rec = { tape: [], draws: [], marks: [] };
      u0(dt, pl, peace);
      const r = rec; rec = null;
      const after = state(W, pl); delete after.navy.sea;   // (W.tickSea runs outside W.update: the sea is the one before)
      cases.push({ name: `seed${cfg.seed}.${step}`, input: { dt, peace: !!peace, state: before }, output: { tape: r.tape, draws: r.draws, marks: r.marks, state: after } });
    };
  } });
  globalThis.__wtCall = null; globalThis.__wtMark = null; globalThis.__wtOpen = null; globalThis.__wtClose = null; globalThis.__wtShipHit = null;
  if (scanning) console.error(`seed ${cfg.seed} (scan): ${cfg.sk.size} steps where the ground war acts: ${JSON.stringify([...cfg.sk.values()].flat().reduce((o, k) => (o[k] = (o[k] || 0) + 1, o), {}))}`);
  else console.error(`seed ${cfg.seed}: over ${JSON.stringify(W0?.over)}: ${step} steps, kept ${JSON.stringify(kept)}`);
}
// (the Marines' tables the ground war reads: as groundwar.mjs writes them)
if (SCAN_OUT) { (await import('node:fs')).writeFileSync(SCAN_OUT, JSON.stringify(CFGS.map(c => ({ sk: [...c.sk], sig: c.sig })))); process.exit(0); }
const consts = { speed: MAR_T.SPEED, roleKit: ROLE_KIT, releaseT: AI_RELEASE_T, cookS: AI_DRILL.find(d => d[0] === 'cook')[1] };
report(writeGolden('war/update.json', { module: 'war (W.update)', consts, cases }));
