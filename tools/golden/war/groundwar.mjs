#!/usr/bin/env node
// Golden traces for the ground war's glue into the war: game/js/units/groundwar/groundwar.js's simulation side
// (createGroundWar: the hooks that show the outside world to the squads, the war's rounds and blasts, landings, the
// squads' proxies, the enemy commander's ground plans: RW-7s over the sea and seized MBTs by landing craft, a hot LZ,
// casevac, the feed, the effects' dice). Rust side: native/crates/ngc-war/src/groundwar/groundwar.rs.
//
//   node tools/golden/war/groundwar.mjs
//
// A synthetic war (not war.js: its W is a stub that records every call groundwar.js makes into it): three islands on
// the RUNAWAY sandbox island's ground (TEST, ours; IRONHOLD, theirs; an HQ), AA sites, an aircraft low over TEST, the
// player's helicopter, the KRAKEN as the launch point, straight sea lanes. A Marine squad and an MV-22's stick of
// STRIDERs coming off the ramp, a CH-46 putting a stick down, the war's door gun and rockets, the commander's think every
// 2 s from 230 s (hover tanks, landing craft with seized MBTs, the reserve crossing), a transport re-routed off a hot LZ,
// the listener near the island for a while (the effects' dice, casualty care's news). The Marines' domain is on the
// tape (tools/golden/war/gen/gsstate.mjs), with the stub's calls in order.
//
// Loader patches on groundwar.js: the views and the grenades' drawing are left out (renderUnits, drawGrenades: the
// renderer's, and they build meshes when the listener is near). The seized MBTs are on trackfm (mbttrack.js's drive).
import { register } from 'node:module';
import { writeGolden, report, mulberry32 } from '../lib.mjs';
import { T, state, snap, nul, tok } from './gen/gsstate.mjs';
register('data:text/javascript,' + encodeURIComponent(`
const patch = (src, a, b, who) => { if (!src.includes(a)) throw new Error('exporter: patch point not found in ' + who + ': ' + a); return src.split(a).join(b); };
export async function load(u, c, n) {
  const r = await n(u, c);
  const gw = u.endsWith('/units/groundwar/groundwar.js');
  if (!gw) return r;
  let s = typeof r.source === 'string' ? r.source : new TextDecoder().decode(r.source);
  if (gw) { s = patch(s, '    renderUnits(dt);\\n', '', 'groundwar.js'); s = patch(s, '    drawGrenades();', '', 'groundwar.js'); s = patch(s, "const sid = new WeakMap(); let sidN = 1; const idOf = o => { if (!sid.has(o)) sid.set(o, 'w' + sidN++); return sid.get(o); };", "const sid = new WeakMap(); let sidN = 1; const idOf = o => { if (!sid.has(o)) { sid.set(o, 'w' + sidN++); globalThis.__gwSid.push([o, sid.get(o)]); } return sid.get(o); };", 'groundwar.js'); s = patch(s, 'const careT = new Map();', 'const careT = globalThis.__gwCareT = new Map();', 'groundwar.js'); s = patch(s, 'const noteT = new Map();', 'const noteT = globalThis.__gwNoteT = new Map();', 'groundwar.js'); }
  return { ...r, source: s, shortCircuit: true };
}`));
await import('../../sim/headless.mjs');   // (three's resolve, the UUIDs' own stream, a canvas and fx that take any call)
globalThis.__uuidRandom = mulberry32(19800043);
const THREE = await import('../../../game/vendor/three.module.min.js');
const { createGroundWar, GW_T } = await import('../../../game/js/units/groundwar/groundwar.js');
const { MAR_T } = await import('../../../game/js/units/groundwar/marineai.js');
const { ROLE_KIT } = await import('../../../game/js/units/groundwar/richmarine.js');
const { AI_RELEASE_T, AI_DRILL } = await import('../../../game/js/units/infantry/carepose.js');
const { sandboxIsland } = await import('../../../game/js/units/runaway/rwworld.js');

let MR, BR;
let draws = null;
T.draws = 0;
Math.random = () => { const v = MR(); T.draws++; if (draws) draws.push(v); return v; };
const rec = (f, a, r) => { if (T.rec && T.depth === 0) T.rec.push(r === undefined ? { f, a } : { f, a, r }); return r; };

const sand = sandboxIsland(1980).heightExact;
const CENTRES = [[0, 0], [900, -600], [-900, 700]];
const terrainH = (x, z) => Math.max(sand(x, z), sand(x - 900, z + 600), sand(x + 900, z - 700));
const v3 = p => [p.x, p.y, p.z];

function run(recOf, scanning) {
  MR = mulberry32(19800041); BR = mulberry32(19800042);
  const pad = (x, z) => ({ x, z: z + 30, r: 8.5, h: terrainH(x, z + 30) });
  const aa = (side, x, z) => ({ kind: 'aa', side, x, y: terrainH(x, z), z, hp: 3, max: 3, dead: false, building: false });
  const islands = [
    { id: 0, name: 'TEST', kind: 'island', owner: 1, cave: false, x: 0, z: 0, r: 215, pad: pad(0, 0), structs: [aa(1, 30, 60), aa(1, -50, 10), { kind: 'hut', side: 1, x: 20, y: 0, z: -40 }] },
    { id: 1, name: 'IRONHOLD', kind: 'island', owner: 2, cave: false, x: 900, z: -600, r: 215, pad: pad(900, -600), structs: [aa(2, 930, -560), aa(2, 860, -610)] },
    { id: 2, name: 'HQ', kind: 'hq', owner: 1, cave: false, x: -900, z: 700, r: 215, pad: pad(-900, 700), structs: [] },
  ];
  const air = { type: 'huey', side: 1, p: new THREE.Vector3(60, 40, 80), v: new THREE.Vector3(), r: 4, dead: false, dying: false };
  const mv22 = { type: 'mv22', kind: 'mv22', side: 2, p: new THREE.Vector3(800, 120, -500), v: new THREE.Vector3(), dead: false, dying: false, target: islands[0], lz: { x: 0, z: 40 },
    rot: { AI: { phase: 'transit' }, deployed: false } };
  const ch46 = { type: 'ch46', kind: 'ch46', side: 1, p: new THREE.Vector3(-30, terrainH(-30, 70) + 1, 70), v: new THREE.Vector3(), dead: false, dying: false, stowed: false };
  const W = {
    islands, units: [air, mv22, ch46], time: 0, E: { mat: 260 },
    spendable: s => rec('w.spendable', [s], W.E.mat - 10), allow: (s, k) => rec('w.allow', [s, k], true),
    aliveAA: I => rec('w.aliveAA', [I.id], I.structs.filter(s => s.kind === 'aa' && !s.dead).length),
    enemyCarrier: { p: new THREE.Vector3(1300, 0, -900), yaw: 0.7, sinking: undefined, sky: { up: false } },
    damage: (t, dmg, k) => { const s = islands.findIndex(I => I.structs.includes(t)); if (s >= 0) rec('w.damageStruct', [s, islands[s].structs.indexOf(t), dmg]); else rec('w.damageUnit', [tok(t), dmg]); t.hp -= dmg; if (t.hp <= 0) t.dead = true; },
    blast: (x, y, z, r, dmg, side, ng) => rec('w.blast', [x, y, z, r, dmg, side, !!ng]),
    techMod: () => 1,
    carrier: { p: new THREE.Vector3(600, 0, -400), sinking: undefined },
    rotary: { FOOT: { ch46: 'ch46', mv22: 'mv22' }, chooseLZ: (I, foot, offs) => rec('w.chooseLZ', [[I.pad.x, I.pad.h, I.pad.z], 0, foot, offs], { x: I.pad.x + 3, y: I.pad.h, z: I.pad.z - 2, hdg: 0.5 }) },
  };
  const PL = { alive: true, inCave: false, pos: new THREE.Vector3(-80, 55, 20), vel: new THREE.Vector3(), landed: false, kind: 'heli', craft: 'heli', detect: 1, hitR: 2.6 };
  const ear = new THREE.Vector3(5e4, 5e4, 5e4);
  const nav = { path: (x0, z0, x1, z1) => rec('w.path', [x0, z0, x1, z1], [[x0, z0], [(x0 + x1) / 2, (z0 + z1) / 2], [x1, z1]]), nearestWater: (x, z) => rec('w.nearestWater', [x, z], [x + 5, z + 5]) };
  const fxp = new Proxy(function () {}, { get: (t, k) => fxp, apply: () => fxp });
  const ctx = { W, scene: new THREE.Scene(), fx: fxp, sfx: {}, terrainH, nav, feed: (t, k) => { rec('w.feed', [t, k]); if (T.scanList) T.scanList.push(t.split(' ').slice(0, 2).join(' ')); }, hear: () => {}, boomAt: () => {}, ear,
    addScore: n => rec('w.addScore', [n]), player: () => PL, hurtPlayer: (a, why, at, dir, kind) => rec('w.hurtPlayer', [a, why, v3(at), v3(dir), kind]) };
  globalThis.__gwSid = [];
  const GW = createGroundWar(ctx);
  const GS = GW.sim; T.GS = GS;
  // the Marines dug in on TEST; the MV-22's stick filing off its ramp at 20-30 s; a CH-46's stick at 60 s
  GW.addSquad(1, islands[0], 13, 0, 40);
  const stick = (n, x, z, t0) => { const figs = []; for (let k = 0; k < n; k++) figs.push({ st: 'aboard', x: x + (k % 4) * 2, z: z + Math.floor(k / 4) * 2, yaw: 3, f: { group: new THREE.Object3D() } });
    return { figs, t0, update: (dt, t) => { for (let k = 0; k < figs.length; k++) { const F = figs[k]; if (F.st === 'aboard' && t > t0 + k * 0.9) F.st = 'queue'; else if (F.st === 'queue' && t > t0 + k * 0.9 + 1) F.st = 'run'; } }, killAll: () => { for (const F of figs) if (F.st !== 'gone') F.st = 'dead'; }, dispose: () => {} }; };
  const out = [], kinds = {}, dt = 1 / 30, n = Math.round(700 / dt);
  let heliT = 0, rocketT = 5;
  const bullets = [];
  for (let i = 0; i < n; i++) {
    W.time = i * dt;
    const t = W.time, rc = recOf(i), calls = [];
    // the player's helicopter orbits TEST, puts down on its pad 300-330 s; the listener near TEST 280-340 s
    const a = t * 0.05; PL.pos.set(Math.cos(a) * 160, t > 300 && t < 330 ? terrainH(0, 30) + 1 : 50, 30 + Math.sin(a) * 160); PL.landed = t > 300 && t < 330;
    const nearEar = (t > 150 && t < 460) || t > 640; ear.set(nearEar ? 0 : 5e4, nearEar ? 40 : 5e4, nearEar ? 30 : 5e4);
    air.p.set(Math.cos(-a) * 120, 25, Math.sin(-a) * 120); air.v.set(-Math.sin(-a) * 6, 0, Math.cos(-a) * 6);
    if (t > 400) mv22.p.set(100, 60, 50);
    if (t > 600) ch46.stowed = true;
    W.E.mat += 0.25 * dt;   // (the economy's income)
    // (fifth pass) a landing craft made to turn hard both ways: every 40 s one under way is swung 0.9 rad off its course,
    // to one side and then the other, so it turns back at its full rate (0.35 rad/s) to the left and to the right
    if (i % 1200 === 600) for (const L of GW.lcacs) if (L.v > 2) { L.yaw += i % 2400 === 600 ? -0.9 : 0.9; break; }
    const pre = rc ? wState() : null;
    const op = (name, args, f, res = r => r) => {
      if (!rc) return f();
      const c = { op: name, args }; draws = []; T.rec = [];
      const r = f();
      c.r = res(r); c.draws = draws; c.tape = snap(T.rec); calls.push(c); draws = null; T.rec = null;
      return r;
    };
    if (i === 600) op('landing', [2, 0, 'mv22', 12, -40, -120, 20], () => GW.landing(mv22, { squad: stick(12, -40, -120, 20) }, 2, islands[0]) && null, () => null);
    if (i === 1800) op('landing', [1, 0, 'ch46', 9, -34, 74, 60], () => GW.landing(ch46, { squad: stick(9, -34, 74, 60), AI: { hooks: { unload: () => true } } }, 1, islands[0]) && null, () => null);
    const y0 = GW.lcacs.map(L => [L, L.yaw]);
    op('update', { dt, peace: false, bakeMs: 2 }, () => GW.update(dt, PL, false), () => null);
    if (scanning) for (const [L, y] of y0) for (const sg of [1, -1]) if (Math.abs(L.yaw - y - sg * 0.35 * dt) < 1e-12) (kinds['lcac.turn' + (sg > 0 ? '+' : '-')] ||= []).push(i);
    if (i % 60 === 0) op('think', [], () => GW.think(PL), () => null);
    // the war's rounds: a door gun's bursts and a pair of rockets now and then at the nearest machine
    if (t > 40) {
      heliT -= dt;
      if (heliT <= 0) {
        heliT = (i % 40 < 26) ? 0.2 : 0.6;
        let best = null, bd = 320;
        for (const u of GS.units) if (u.alive && u.side === 2) { const d = Math.hypot(u.x - PL.pos.x, u.y - PL.pos.y, u.z - PL.pos.z); if (d < bd) { bd = d; best = u; } }
        if (best) {
          const kind = (rocketT -= 0.2) <= 0 ? 'rocket' : 'b'; if (kind === 'rocket') rocketT = 8;
          const sp = kind === 'rocket' ? 105 : 75, e = 0.02 * bd, dx = best.x - PL.pos.x + (BR() - 0.5) * e, dy = best.y + 1.2 - PL.pos.y + (BR() - 0.5) * e, dz = best.z - PL.pos.z + (BR() - 0.5) * e, L = Math.hypot(dx, dy, dz);
          bullets.push({ side: 1, kind, life: 4, p: PL.pos.clone(), v: new THREE.Vector3(dx / L * sp, dy / L * sp, dz / L * sp) });
        }
      }
    }
    for (let k = bullets.length - 1; k >= 0; k--) {
      const b = bullets[k], from = b.p.clone(); b.v.y -= 2.2 * dt; b.p.addScaledVector(b.v, dt); b.life -= dt;
      const hit = op('segHit', { side: b.side, kind: b.kind, life: b.life, gw: !!b._gw, from: v3(from), to: v3(b.p) }, () => GW.segHit(b, from), r => ({ hit: !!r, to: v3(b.p), boom: !!b.boom, gwHit: !!b.gwHit, gw: !!b._gw }));
      if (hit || b.p.y < terrainH(b.p.x, b.p.z) || b.life <= 0) {
        if (b.kind === 'rocket' && !b.boom) { const q = b.p; op('blast', [q.x, q.y, q.z, 6, 4, 1], () => GW.blast(q.x, q.y, q.z, 6, 4, 1), () => null); }
        bullets.splice(k, 1);
      }
    }
    if (rc) out.push({ i, pre, calls, post: wState() });
    if (scanning) { const ks = new Set(); for (const c of [['update']]) ks.add(c[0]); for (const e of GS.events) ks.add('ev.' + e.e + (nearEar && Math.hypot(e.x - ear.x, e.z - ear.z) < 500 ? '.near' : '')); for (const L of GW.lcacs) ks.add('lcac.' + L.phase); if (GW.landings.length) ks.add('landing'); for (const k of ks) (kinds[k] ||= []).push(i); }
    if (scanning) { for (const f of T.scanList || []) (kinds['feed.' + f] ||= []).push(i); T.scanList = []; }
  }
  T.GS = null;
  return { out, kinds, n, GW };

  function wState() {
    const pid = P => tok(P);
    return {
      gs: state(GS),
      gw: { proxies: GW.proxies.map(P => ({ side: P.side, p: v3(P.p), hp: P.hp, hpMax: P.hpMax, r: P.r, target: P.target.id, landed: !!P.landed, capTime: P.capTime,
          members: P.members.map(u => u.id), squads: P.squads.map(S => [S.id, !!S.marines]), wiped: P.wiped, captured: P.captured, home: P.home.id, formed: !!P.formed, holding: nul(P.holding) })),
        landings: GW.landings.map(L => ({ transport: tok(L.u), side: L.side, I: L.I.id, n: L.n, trimmed: !!L.trimmed, formed: !!L.formed, curS: L.curS ? L.curS.id : null, units: L.units.map(u => u.id), proxy: GW.proxies.indexOf(L.P), t0: L.Q.t0,
          figs: L.Q.figs.map(F => ({ st: F.st, x: F.x, z: F.z, yaw: F.yaw, gw: !!F.gw })) })),
        lcacs: GW.lcacs.map(L => ({ x: L.x, z: L.z, yaw: L.yaw, v: L.v, route: L.route, beach: { sc: L.beach.sc, a: L.beach.a, land: L.beach.land, edge: L.beach.edge, sea: L.beach.sea }, I: L.I.id,
          type: L.type, phase: L.phase, t: L.t, ramp: L.ramp, lift: L.lift, prop: L.prop, i: L.i, mbt: L.mbt ? L.mbt.id : null })),
        hoverT: GW.hoverT, mbtT: GW.mbtT, playerFiredT: GW.playerFiredT, bank: GW.bank, kills: [...GW.kills].map(([I, k]) => [I.id, { ...k }]), godPlayer: GW.godPlayer, lzT: nul(GW.lzT),
        idle: GS.units.filter(u => u.idleT !== undefined).map(u => [u.id, u.idleT]), sid: globalThis.__gwSid.map(([o, n]) => [tok(o), n]),
        careT: [...globalThis.__gwCareT], noteT: [...globalThis.__gwNoteT],
        cv: { huey: { aboard: [...GW.CV.huey.aboard], loadT: GW.CV.huey.loadT, wasLanded: GW.CV.huey.wasLanded },
          flights: GW.CV.flights.map(F => ({ I: F.I.id, aboard: F.aboard, loadT: F.loadT, done: F.done, home: F.home, tick: nul(F.tick) })),
          sickbay: GW.CV.sickbay.map(s => s.t), ready: GW.CV.ready, stats: { ...GW.CV.stats } } },
      w: { time: W.time, emat: W.E.mat, player: { alive: PL.alive, inCave: PL.inCave, pos: v3(PL.pos), vel: v3(PL.vel), landed: PL.landed, kind: PL.kind, detect: PL.detect, hitR: PL.hitR },
        islands: islands.map(I => ({ id: I.id, name: I.name, kind: I.kind, owner: I.owner, cave: I.cave, x: I.x, z: I.z, r: I.r, pad: { ...I.pad },
          structs: I.structs.map(s => ({ token: tok(s), kind: s.kind, side: s.side, x: s.x, y: s.y, z: s.z, dead: !!s.dead, building: !!s.building })) })),
        units: W.units.filter(u => u.type !== 'squad').map(u => ({ token: tok(u), side: u.side, ground: !!u.ground, dims: !!u.dims, p: v3(u.p), v: v3(u.v), dead: !!u.dead, dying: !!u.dying, r: nul(u.r), stowed: !!u.stowed,
          kind: nul(u.kind), target: u.target ? u.target.id : null, lz: u.lz ? [u.lz.x, u.lz.z] : null, transit: !!(u.rot && u.rot.AI && u.rot.AI.phase === 'transit' && !u.rot.deployed), hotChecked: nul(u.hotChecked) })),
        ear: v3(ear) },
    };
  }
}
const scan = run(() => false, true), pick = new Set([600, 1800]);
for (const its of Object.values(scan.kinds)) { if (its.length > scan.n / 4) continue; for (let q = 0; q < 2 && q < its.length; q++) pick.add(its[Math.floor(q * its.length / Math.min(2, its.length))]); }
const res = run(i => i % 2100 === 0 || pick.has(i), false);
const s = res.GW.sim.stats;
console.error(`groundwar: ${res.out.length} frames; units ${res.GW.sim.units.length} proxies ${res.GW.proxies.length} lcacs ${res.GW.lcacs.length} kills ${s.kills[1]}/${s.kills[2]} kia ${s.kia} wia ${s.wia}; ${Object.entries(scan.kinds).map(([k, v]) => `${k} ${v.length}`).join(', ')}`);
const consts = { speed: MAR_T.SPEED, roleKit: ROLE_KIT, releaseT: AI_RELEASE_T, cookS: AI_DRILL.find(d => d[0] === 'cook')[1] };
report(writeGolden('war/groundwar.json', { module: 'units/groundwar/groundwar', consts, cases: [{ name: 'three islands', input: { centres: CENTRES }, output: { frames: res.out } }] }));
