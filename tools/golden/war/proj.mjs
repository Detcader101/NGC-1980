#!/usr/bin/env node
// Golden traces for the war's rounds: game/js/war.js updateProj (gravity, the missiles' decoys and homing, the
// proximity fuse, the jet cannon's swept test, flak bursts, the ground and decks, the player) with what it calls of
// war.js's own: targets, hitTest (ships' guns, hulls, the tower; aircraft; structures), damage (a ship's gun, a hull,
// an aircraft, a structure and killStruct), checkShip (sinking, the LEVIATHAN, a freighter's salvage, the end), blast,
// segD2. Rust side: native/crates/ngc-war/src/tick.rs.
//
//   node tools/golden/war/proj.mjs
//
// States come from real headless wars (tools/sim/headless.mjs: SIM MODE, both CPU commanders, every subsystem). A
// loader patch wraps the updateProj call inside W.update: at the steps kept, the war's state is recorded, the call is
// made in place with the other domains on a TAPE (the ground war's GW.segHit / GW.blast with what they left on the
// round and the dice they drew, the decks' heights W.deckY and W.shipAt (the ships' deck models), a ship's component
// damage model's hit), and the state after is recorded. The ground is the zone's (the Rust test bakes it). A step is
// kept every 40th, and whenever something is hit, a round ends on a deck or a blast reaches the ground war.
import { register } from 'node:module';
import { writeGolden, report, sampler } from '../lib.mjs';

register('data:text/javascript,' + encodeURIComponent(`
const patch = (src, a, b) => { if (!src.includes(a)) throw new Error('proj.mjs exporter: war.js patch point not found: ' + a); return src.split(a).join(b); };
export async function load(u, c, n) {
  const r = await n(u, c); if (!u.endsWith('/game/js/war.js')) return r;
  let s = typeof r.source === 'string' ? r.source : new TextDecoder().decode(r.source);
  s = patch(s, 'function placeAt(x, z) {', 'W.__tH = (x, z) => terrainH(x, z); function placeAt(x, z) {');
  s = patch(s, '    updateProj(dt, pl);\\n', '    if (globalThis.__wtProj) globalThis.__wtProj(W, () => updateProj(dt, pl), dt, pl); else updateProj(dt, pl);\\n');
  s = patch(s, 'shipDmg(t).hit(Math.min(0.6, 3 * dmg / (t.hpMax || 100)), null);', 'if (globalThis.__wtShipHit) globalThis.__wtShipHit(t, () => shipDmg(t).hit(Math.min(0.6, 3 * dmg / (t.hpMax || 100)), null), Math.min(0.6, 3 * dmg / (t.hpMax || 100))); else shipDmg(t).hit(Math.min(0.6, 3 * dmg / (t.hpMax || 100)), null);');
  return { ...r, source: s, shortCircuit: true };
}`));

const { runWar } = await import('../../sim/headless.mjs');
const THREE = await import('../../../game/vendor/three.module.min.js');

let ids = new WeakMap(), nextId = 1;
const id = o => { if (!o || typeof o !== 'object') return null; if (!ids.has(o)) ids.set(o, nextId++); return ids.get(o); };
const v3 = p => [p.x, p.y, p.z];
const num = v => (typeof v === 'number' && Number.isFinite(v)) ? v : null;
const _g = new THREE.Vector3();
function tgtOf(W, t) {
  if (t === undefined || t === null) return null;
  if (t === 'player' || t.player) return { player: true };
  const ii = W.islands.indexOf(t); if (ii >= 0) return { isl: ii };
  if (t.I && t.kind) return { isl: W.islands.indexOf(t.I), struct: t.I.structs.indexOf(t) };
  return { unit: id(t) };
}
const projOf = (W, b) => ({ kind: b.kind, side: b.side, p: v3(b.p), v: v3(b.v), life: b.life, tgt: b.kind === 'aam' ? tgtOf(W, b.tgt) : null, age: num(b.age), spd: num(b.spd), dc: num(b.dc),
  boom: !!b.boom, gwHit: !!b.gwHit, gw: !!b._gw });
function state(W, pl) {
  return {
    time: W.time, econT: W.econT, thinkT: W.thinkT, raidT: W.raidT, transT: W.transT ?? null, freightT: W.freightT ?? null, over: W.over ? { result: W.over.result, why: W.over.why } : null,
    researchHold: [...W.researchHold], doctrine: W.doctrine, tech: [null, null], policy: [null, null],
    P: { mat: W.P.mat, fuel: W.P.fuel, fuelMax: W.P.fuelMax ?? null }, E: { mat: W.E.mat, fuel: W.E.fuel, bship: W.E.bship },
    islands: W.islands.map(I => ({ name: I.name, kind: I.kind, owner: I.owner, owner0: I.owner0, cave: !!I.cave, x: I.x, z: I.z, r: I.r,
      pad: { x: I.pad.x, z: I.pad.z, h: I.pad.h, r: I.pad.r }, cap: null, capBlocked: null, seen: I.seen, lastHit: num(I.lastHit), lostT: num(I.lostT), stock: I.stock ?? 0,
      yard: I.yard ? I.structs.indexOf(I.yard) : null,
      structs: I.structs.map(s => ({ kind: s.kind, side: s.side, x: s.x, y: s.y, z: s.z, hp: s.hp, max: s.max, dead: !!s.dead, r: s.r, h: s.h, rebuild: s.rebuild ?? 0,
        building: s.building ?? 0, sam: s.sam ?? null, setState: !!s.mesh.userData.setState, rubble: !!s.rubble })) })),
    units: W.units.map(u => ({ id: id(u), type: u.type, side: u.side, p: v3(u.p), v: v3(u.v), r: num(u.r), hp: num(u.hp), hpMax: num(u.hpMax), dead: !!u.dead, dying: !!u.dying,
      gone: !!u.gone, landed: !!u.landed, target: tgtOf(W, u.target), capTime: null, dims: !!u.dims, sinking: u.sinking ?? null, lastHit: num(u.lastHit), noHit: !!u.noHit,
      ext: !!u.ext, yaw: num(u.yaw), decoys: num(u.decoys), flares: num(u.flares), cargo: num(u.cargo), path: u.path ? u.path.map(q => [q[0], q[1]]) : null,
      dimsL: u.dims ? u.dims.L : null, dimsW: u.dims ? u.dims.W : null, dimsDeck: u.dims ? u.dims.DECK : null,
      tower: u.dims && u.dims.TOWER_X !== undefined ? [u.dims.TOWER_X, u.dims.TOWER_Z, u.dims.TOWER_H] : null,
      sky: u.sky ? { up: !!u.sky.up } : null,
      guns: u.dims ? u.guns.map(g => ({ pos: v3(g.mesh.getWorldPosition(_g)), hp: g.hp, max: g.max, dead: !!g.dead, rebuild: num(g.rebuild) })) : null })),
    proj: W.proj.map(b => projOf(W, b)),
    carrier: id(W.carrier), enemyCarrier: id(W.enemyCarrier), battleship: id(W.battleship),
    pl: { alive: !!pl.alive, inCave: !!pl.inCave, pos: v3(pl.pos), hitR: num(pl.hitR) },
  };
}

// ---- the perturbations: at some steps, rounds are put into the live war (W.shoot) round its thresholds (a
// structure's radius and height, a ship's guns, hull and island, an aircraft's radius, the missile's fuse, the blasts'
// reach, a gun knocked out, a deck hit, ships sunk) so a constant changed in the port flips at least one of them. The
// war goes on from the perturbed state (deterministic: the sampler, never Math.random).
const S = sampler(19800061);
function perturb(W, last) {
  const DT = 1 / 30, other = s => (s === 1 ? 2 : 1), at = (kind, side, x, y, z, vx, vy, vz, life, extra) => W.shoot(kind, side, x - vx * DT, y - vy * DT, z - vz * DT, vx, vy, vz, life, extra);
  const structs = W.islands.flatMap(I => I.structs.filter(s => !s.dead && s.side));
  for (let k = 0; k < 8 && structs.length; k++) {
    const s = S.pick(structs), a = S.range(0, 6.283), rr = s.r * S.range(0.9, 1.1), side = other(s.side);
    at('b', side, s.x + Math.cos(a) * rr * 0.98, s.y + S.range(0.3, 1.2), s.z + Math.sin(a) * rr * 0.98, 0, 0, 0.02, 1);   // the radius
    at('b', side, s.x + Math.cos(a) * s.r * 0.5, s.y + s.h * 2 * S.range(0.93, 1.07), s.z + Math.sin(a) * s.r * 0.5, 0, 0, 0.02, 1);   // the height
    const rb = s.r * 0.7 + 12 * S.range(0.85, 1.15);   // a bomb's blast reaching it (not the guns: the war needs its air defence)
    if (k < 2) W.shoot('jb', side, s.x + 6, Math.max(W.__tH(s.x + 6, s.z), 0) + 3, s.z, 0, -500, 0.5, 1.3);   // the cannon into the ground
    if (s.kind !== 'aa') at('bomb', side, s.x + Math.cos(a) * rb, Math.max(W.__tH(s.x + Math.cos(a) * rb, s.z + Math.sin(a) * rb), 0) + 0.05, s.z + Math.sin(a) * rb, 0, -1, 0, 5);
  }
  for (const u of W.units) {
    if (u.dead || u.dying || u.gone) continue;
    const side = other(u.side);
    if (u.dims && u.sinking === undefined) {
      const c = Math.cos(u.yaw), sn = Math.sin(u.yaw), D = u.dims, w = (lx, lz) => [u.p.x + lx * c + lz * sn, u.p.z - lx * sn + lz * c];
      for (const g of u.guns.slice(0, 3)) {   // round the guns
        const p = g.mesh.getWorldPosition(new THREE.Vector3()), a = S.range(0, 6.283), r = S.range(2.2, 2.6);
        at('b', side, p.x + Math.cos(a) * r, p.y + 0.4, p.z + Math.sin(a) * r, 0, 0, 0.02, 1);
      }
      for (let k = 0; k < 4; k++) {   // the hull's sides and ends, the height over the deck
        const e = S.pick([0, 1, 2]), lx = e === 0 ? D.W / 2 * S.range(0.95, 1.05) * S.pick([-1, 1]) : S.range(-D.W / 3, D.W / 3), lz = e === 1 ? D.L / 2 * S.range(0.97, 1.03) * S.pick([-1, 1]) : S.range(-D.L / 3, D.L / 3);
        const [x, z] = w(lx, lz), y = e === 2 ? D.DECK + 3 + u.p.y + S.range(-0.3, 0.3) : D.DECK + u.p.y + S.range(1.4, 2.6);
        at('b', side, x, y, z, 0, 0, 0.02, 1);
      }
      if (D.TOWER_X !== undefined) { const [x, z] = w(D.TOWER_X + S.range(2.6, 3.4) * S.pick([-1, 1]), D.TOWER_Z + S.range(-4, 4)); at('b', side, x, D.DECK + u.p.y + S.range(6, 14), z, 0, 0, 0.02, 1); }
      const [x, z] = w(S.range(-D.W / 4, D.W / 4), S.range(-D.L / 4, D.L / 4));   // a shell onto her deck
      if (u.type !== 'carrier' || last) at('shell', side, x, D.DECK + u.p.y + 0.4, z, 0, -30, 0, 5);   // (not on the carriers: their flooding would end the war)
      if (u.guns.length && S() < 0.5) { const g = S.pick(u.guns); if (!g.dead) { g.hp = Math.min(g.hp, 0.7); const p = g.mesh.getWorldPosition(new THREE.Vector3()); at('b', side, p.x, p.y + 0.3, p.z, 0, 0, 0.02, 1); } }   // knocked out
      if (u.type === 'freighter' || u.type === 'battleship' || (last && u.type === 'carrier' && u.side === 2)) { u.hp = Math.min(u.hp, 2); at('shell', side, x, D.DECK + u.p.y + 0.4, z, 0, -30, 0, 5); }   // sunk
    } else if (u.p && !u.noHit && u.r) {   // aircraft: the radius (every one); a rocket, a missile at the fuse's reach and decoys for one in four
      const a = S.range(0, 6.283), rr = u.r * S.range(0.9, 1.1);
      at('b', side, u.p.x + Math.cos(a) * rr * 0.99, u.p.y + 0.05, u.p.z + Math.sin(a) * rr * 0.99, 0, 0, 0.02, 1);
      if (S() < 0.75) continue;
      at('ciws', side, u.p.x - Math.cos(a) * rr * 0.99, u.p.y - 0.05, u.p.z - Math.sin(a) * rr * 0.99, 0, 0, 0.02, 0.6);
      { const dl = (u.r + 0.4) * S.range(0.9, 1.1), dx = Math.cos(a + 1.3), dz = Math.sin(a + 1.3);   // the jet cannon's swept test past it
        W.shoot('jb', side, u.p.x - dz * dl - dx * 8, u.p.y, u.p.z + dx * dl - dz * 8, dx * 500, 0, dz * 500, 1.3); }
      { const fd = S.range(7, 9); W.shoot('flak', side, u.p.x + fd, u.p.y, u.p.z, 0, 0, 0, DT * 0.5); }   // a burst at its reach
      at('rocket', side, u.p.x + Math.cos(a) * (u.r + 0.5) * S.range(0.9, 1.1), u.p.y, u.p.z + Math.sin(a) * (u.r + 0.5) * S.range(0.9, 1.1), 0, 0, 0.02, 2);
      if (S() < 0.5) u.decoys = S.pick([0, 1, 3]);
      const dlt = S.range(6.3, 7.7), sp = 300;
      W.shoot('aam', side, u.p.x + dlt + u.v.x * DT, u.p.y + u.v.y * DT, u.p.z - sp * DT * 0.5 + u.v.z * DT, 0, 0, sp, 5, { tgt: u, age: 3, spd: sp, dc: S.pick([undefined, 1]) });
    }
  }
}

const cases = [];
let total = 0;
for (const cfg of [{ seed: 4, tech: 'all', tmax: 900 }, { seed: 23, tech: 'all', tmax: 900, blue: 'AIRPOWER' }, { seed: 11, tech: 'default', tmax: 900, last: true }]) {
  ids = new WeakMap(); nextId = 1;
  let step = 0, dice = 0, depth = 0, tape = null, draws = null, base = 0;
  const feeds = [];
  const kept = { every: 0, hit: 0 };
  await runWar({ ...cfg, blue: cfg.blue || 'BALANCED', red: 'DEFAULT', pilot: 'ai', feed: (t, k) => { if (tape && depth === 0) tape.push({ f: 'feed', a: [t, k ?? 'info'] }); }, hook({ W }) {
    const g0 = Math.random; Math.random = () => { const v = g0(); dice++; if (draws) draws.push(v); return v; };
    const GW = W.ground; globalThis.__lastW = W;
    const wrap = (obj, k, f) => { const o = obj[k]; obj[k] = (...a) => { if (!tape || depth > 0) return o(...a); return f(o, ...a); }; };
    wrap(W, 'deckY', (o, x, z, s = 0) => { depth++; const r = o(x, z, s); depth--; tape.push({ f: 'deckY', a: [x, z, s], r }); return r; });
    wrap(W, 'shipAt', (o, x, z) => { depth++; const r = o(x, z); depth--; tape.push({ f: 'shipAt', a: [x, z], r: r ? id(r) : null }); return r; });
    wrap(GW, 'segHit', (o, b, from) => { const i = W.proj.indexOf(b), d0 = dice; depth++; const r = o(b, from); depth--; tape.push({ f: 'segHit', a: [i, v3(from)], r, left: projOf(W, b), dice: [d0 - base, dice - base] }); return r; });
    wrap(GW, 'blast', (o, x, y, z, r, dmg, side) => { const d0 = dice; depth++; o(x, y, z, r, dmg, side); depth--; tape.push({ f: 'gwBlast', a: [x, y, z, r, dmg, side], dice: [d0 - base, dice - base] }); });
    globalThis.__wtShipHit = (t, f, k) => { if (!tape || depth > 0) return f(); const d0 = dice; depth++; f(); depth--; tape.push({ f: 'shipHit', a: [id(t), k], dice: [d0 - base, dice - base] }); };
    globalThis.__wtProj = (W2, call, dt, pl) => {
      step++;
      const pert = step % 900 === 450 || (cfg.last && step === 26400);
      const keepHp = pert && !(cfg.last && step === 26400) ? [...W.units.filter(u => u.type === 'carrier' && u.sinking === undefined), ...W.islands.flatMap(I => I.structs.filter(q => !q.dead)),
        ...W.units.flatMap(u => u.dims ? u.guns.filter(g => !g.dead) : []), ...W.units.filter(u => !u.dims && !u.dying && !u.dead && u.r)].map(u => [u, u.hp]) : [];
      if (pert) perturb(W, cfg.last && step === 26400);
      if (!W.proj.length) { call(); return; }
      const before = state(W, pl), d0 = dice, sig = s => JSON.stringify([s.units.map(u => [u.hp, u.dying, u.dead, u.sinking, u.guns && u.guns.map(g => g.hp)]), s.islands.map(I => I.structs.map(q => q.hp)), s.over]);
      tape = []; draws = []; base = dice; call(); const t = tape, dr = draws; tape = null; draws = null;
      const after = state(W, pl);
      for (const [u, hp] of keepHp) if (u.sinking === undefined && !u.dead && !u.dying) u.hp = Math.max(u.hp, hp);   // (what the probes hurt and did not knock out is patched up: the war goes on)
      const hit = sig(before) !== sig(after) || t.some(e => e.f === 'gwBlast' || e.f === 'shipHit' || (e.f === 'segHit' && e.r)) || t.some(e => e.f === 'shipAt' && e.r !== null);
      total++;
      if (hit) kept.hit++;
      if (step % 40 === 0 || hit || pert) {
        if (step % 40 === 0) kept.every++;
        cases.push({ name: `seed${cfg.seed}.${step}`, input: { dt, state: before }, output: { tape: t, draws: dr, state: after } });
      }
    };
  } });
  globalThis.__wtProj = null; globalThis.__wtShipHit = null;
  console.error(`seed ${cfg.seed}: over ${JSON.stringify(globalThis.__lastW?.over)}: ${step} steps, kept ${kept.every} + ${kept.hit} with hits`);
}
report(writeGolden('war/proj.json', { module: 'war (updateProj)', cases }));
