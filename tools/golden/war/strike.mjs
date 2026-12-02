#!/usr/bin/env node
// Golden traces for SIM MODE's AI Hornet strike wing: game/js/sim/strike.js (createStrikeWing: launch with its
// refusals and the fleet's reserve, DECK OPS' callbacks, update: ingress to the IP, the dive with the CCIP steering,
// release, the second stick, retarget, home, recovery, losses, bingo, the kills counted; reset). Rust side:
// native/crates/ngc-war/src/strike.rs.
//
//   node tools/golden/war/strike.mjs
//
// A stub war (not war.js: W records every call strike.js makes into it): islands on the RUNAWAY sandbox island's ground
// with guns and buildings, ships under way, the ALBATROSS steaming. The Hornets are the JS's: jetfm.js under
// units/air/pilot.js with the WINGMAN numbers, flown between the strike wing's calls by P.update as airwar.js flies
// them (its env: the ground, no deck to land on). The stub's deck ops put a jet in the air after a few seconds; its
// bombs fall as war.js's do (gravity 9, no drag) and knock out what they land by. Every call into the strike wing
// (launch, update, the deck's onAirborne / onCancel, reset) is recorded from the state before it: the wing, each
// jet's unit, the pilot's fields the wing reads and writes, the airframe's, the fleet's reserve, the world it reads.
// update() ticks are kept every 4th, every tick that made a call or changed a phase, and every tick in a dive.
import { writeGolden, report, useThree, mulberry32 } from '../lib.mjs';
useThree();
await import('../../sim/headless.mjs');   // (three's resolve, the UUIDs' own stream)
globalThis.__uuidRandom = mulberry32(19800051);
const THREE = await import('../../../game/vendor/three.module.min.js');
const { createStrikeWing, STRIKE } = await import('../../../game/js/sim/strike.js');
const { createFleet } = await import('../../../game/js/units/commander/fleet.js');
const { CARRIER } = await import('../../../game/js/ships.js');
const { sandboxIsland } = await import('../../../game/js/units/runaway/rwworld.js');
Math.random = () => { throw new Error('strike.js drew a die'); };   // (it draws none; nor does the Hornet or its pilot)

const sand = sandboxIsland(1980).heightExact;
// three islands of the sandbox's ground: ENEMY (theirs), WEST (theirs), HOME (ours)
const CENTRES = [[1500, -1200], [-600, -2600], [-2600, 1800]];
const terrainH = (x, z) => Math.max(sand(x - 1500, z + 1200), sand(x + 600, z + 2600), sand(x + 2600, z - 1800));
const ground = (x, z) => Math.max(terrainH(x, z), 0);
const v3 = p => [p.x, p.y, p.z];
const nul = v => v === undefined ? null : v;
const pt = p => p ? { x: p.x, y: nul(p.y), z: p.z } : null;

const DT = 1 / 30;
const cases = [];
function scenario(name, cfg) {
  const calls = [];
  const rec = (f, a) => calls.push({ f, a });
  const st = (kind, I, x, z, h) => ({ kind, I, side: 2, x, y: terrainH(x, z), z, h, hp: kind === 'aa' ? 7 : 20, dead: false });
  const islands = CENTRES.map(([x, z], i) => ({ name: ['ENEMY', 'WEST', 'HOME'][i], structs: [] }));
  const E = islands[0], Wt = islands[1];
  E.structs.push(st('aa', E, 1530, -1150, 2), st('factory', E, 1440, -1230, 5.5), st('aa', E, 1460, -1300, 2), st('radar', E, 1600, -1180, 0));
  Wt.structs.push(st('aa', Wt, -580, -2560, 2));
  islands[2].structs.push({ ...st('hq', islands[2], -2600, 1800, 6), side: 1 });
  const ship = (x, z, vx, vz, hp) => ({ p: new THREE.Vector3(x, 0, z), v: new THREE.Vector3(vx, 0, vz), dims: { L: 100 }, hp, dead: false, gone: false, sinking: undefined });
  const ships = [ship(2600, 900, -2.5, -3.5, 30), ship(-1500, -3400, 6, 0, 18)];
  const carrier = { p: new THREE.Vector3(-3200, 0, 2600), v: new THREE.Vector3(4, 0, -3), yaw: -0.9, speed: 5, w: 0.002, sinking: undefined };
  const deckOps = [];
  const W = {
    carrier, P: { mat: cfg.mat ?? 200 }, units: [], deck: cfg.deck === false ? null : {},
    air: cfg.deck === false ? null : { deckLaunch: (u, opts) => { rec('deckLaunch', [u.name, opts.what]); deckOps.push({ u, opts, t: 0 }); } },
    deckY: () => -1e9, surfVel: () => null,
    dropBomb: (p, v) => { rec('dropBomb', [v3(p), v3(v)]); bombs.push({ p: new THREE.Vector3(p.x, p.y, p.z), v: v.clone() }); },
  };
  W.units.push = u => rec('addUnit', [u.name]);
  const bombs = [];
  const fleet = cfg.fleet === false ? null : createFleet();
  if (fleet && cfg.jets !== undefined) fleet.n.jet = cfg.jets;
  const SW = createStrikeWing({ W, terrainH, scene: { add() {} }, feed: (t, k) => rec('feed', [t, nul(k)]), fleet, THREE });
  const env = {
    terrain: ground, groundY: ground, water: (x, z) => terrainH(x, z) <= 0, surfVel: () => null,
    carrier: () => carrier.sinking === undefined ? { x: carrier.p.x, z: carrier.p.z, yaw: carrier.yaw, deck: CARRIER.DECK, vx: carrier.v.x, vz: carrier.v.z, speed: carrier.speed, w: carrier.w } : null,
    foes: function* () {}, missiles: function* () {}, inFlight: () => 0, fire: () => {},
  };
  const tok = t => !t ? null : t.dims ? { u: ships.indexOf(t) } : { s: [islands.indexOf(t.I), t.I.structs.indexOf(t)] };
  const world = () => ({
    carrier: { p: v3(carrier.p), v: v3(carrier.v), yaw: carrier.yaw, speed: carrier.speed, w: carrier.w, sinking: nul(carrier.sinking) },
    islands: islands.map(I => I.structs.map(s => ({ kind: s.kind, side: s.side, x: s.x, y: s.y, z: s.z, h: s.h, dead: s.dead }))),
    ships: ships.map(s => ({ p: v3(s.p), v: v3(s.v), dead: s.dead, gone: s.gone, sinking: nul(s.sinking) })),
    mat: W.P.mat, deck: !!(W.air && W.deck),
  });
  const jet = u => {
    const A = u.sim, P = u.ai, last = P.log[P.log.length - 1];
    return {
      name: u.name, phase: u.phase, tgt: tok(u.tgt), why: u.why, bombs: u.bombs, aim: v3(u.aim), t: u.t, released: u.released, hp: u.hp,
      ip: u.ip ? { x: u.ip.x, z: u.ip.z, in: u.ip.in } : null, diveT: nul(u.diveT), off: nul(u.off), along: nul(u.along), lastTgt: tok(u.lastTgt),
      relT: nul(u.relT), counted: !!u.counted, dead: !!u.dead, dying: !!u.dying, recovered: nul(u.recovered),
      ai: { state: P.state, stateT: P.stateT, wp: P.wp, needsLane: !!P.needsLane, recovered: P.recovered, t: P.t, anchor: pt(P.anchor), strike: pt(P.strike), radar: P.T.radar,
        log: P.log.length, msg: last ? last.msg : null, logT: last ? last.t : null },
      sim: { pos: v3(A.pos), vel: v3(A.vel), q: [A.q.x, A.q.y, A.q.z, A.q.w], fuel: A.fuel, dead: nul(A.dead || undefined), brakeCmd: A.brakeCmd },
    };
  };
  const full = u => { const A = u.sim, P = u.ai; return { eng: A.eng.map(e => e.n), onGround: A.onGround, gear: A.gear, flapSel: A.flapSel, landX: A.landX, catX: A.catX, thr: P.FD.thr, ti: P.FD.ti, name: P.name, side: P.side }; };
  const fl = () => fleet ? { n: fleet.n.jet, lost: fleet.lost.jet, bought: fleet.bought.jet, log: fleet.log.length, last: fleet.log.length ? { e: fleet.log[fleet.log.length - 1].e, id: fleet.log[fleet.log.length - 1].id } : null } : null;
  const wing = () => ({ stats: JSON.parse(JSON.stringify(SW.stats)), turnT: SW.turnT, modex: SW.modex, jets: SW.jets.map(jet) });
  let n = 0;
  const op = (kind, args, fn, keep = true) => {
    const before = { world: world(), wing: wing(), fleet: fl() };
    const sig = () => JSON.stringify([SW.stats, SW.jets.map(u => [u.name, u.phase, u.dead, u.recovered, tok(u.tgt), u.ip && u.ip.in, u.counted, u.ai.state])]), sig0 = sig();
    calls.length = 0;
    const ret = fn();
    const after = { wing: wing(), fleet: fl(), mat: W.P.mat };
    if (kind === 'launch' && !ret) after.full = full(SW.jets[SW.jets.length - 1]);
    const dive = SW.jets.some(u => u.phase === 'dive') || before.wing.jets.some(j => j.phase === 'dive' || (j.ip && Math.hypot(j.sim.pos[0] - j.ip.x, j.sim.pos[2] - j.ip.z) < 300) || (j.sim.fuel < 260 && j.phase !== 'home'));
    if (keep || calls.length || dive || sig0 !== sig())
      cases.push({ name: `${name}.${n++}.${kind}`, input: { ...before, op: kind, args }, output: { ret: nul(ret), calls: calls.slice(), ...after } });
  };
  let t = 0;
  const steps = Math.round(cfg.tmax / DT);
  for (let i = 0; i < steps; i++) {
    t += DT;
    // the world moves (W.update): ships, the deck's queue, the bombs, the jets flown by their pilots (airwar.js)
    for (const s of [carrier, ...ships]) if (s.sinking === undefined) s.p.addScaledVector(s.v, DT);
    for (const d of deckOps.slice()) {
      d.t += DT;
      if (d.t > 3 && !d.done) {
        d.done = true; const A = d.u.sim, c = carrier;
        A.reset(c.p.x, CARRIER.DECK + c.p.y, c.p.z, c.yaw, { running: true, airborne: true, alt: 40, speed: 92 }); for (const e of A.eng) e.n = 1; d.u.ai.spawnAir(d.cap ? 'cap' : 'climb');
        op('airborne', [d.u.name], () => d.opts.onAirborne(d.u));
      }
    }
    for (let k = bombs.length - 1; k >= 0; k--) {
      const b = bombs[k]; b.v.y -= 9 * DT; b.p.addScaledVector(b.v, DT);
      if (b.p.y <= ground(b.p.x, b.p.z)) {
        bombs.splice(k, 1);
        for (const I of islands) for (const s of I.structs) if (!s.dead && Math.hypot(s.x - b.p.x, s.z - b.p.z) < 16) { s.hp -= 12; if (s.hp <= 0) s.dead = true; }
        for (const s of ships) if (s.sinking === undefined && Math.hypot(s.p.x - b.p.x, s.p.z - b.p.z) < 50) { s.hp -= 9; if (s.hp <= 0) s.sinking = 0; }
      }
    }
    for (const u of SW.jets) {
      if (u.phase === 'deck' || u.dead || u.dying) continue;
      u.ai.update(DT, env);
      if (u.sim.dead) { u.dying = true; u.hp = 0; }
    }
    cfg.script(i, t, { SW, W, op, ships, islands, carrier, deckOps, fleet, t });
    op('update', [DT], () => SW.update(DT), i % 4 === 0);
  }
  console.error(name, JSON.stringify(SW.stats), "cases", n, "jets", SW.jets.map(u => u.name + ":" + u.phase + ":" + u.ai.state).join(" "));
  return SW;
}

// 1. ENEMY's guns and factory: two Hornets off the deck, a stick of two on each gun, retarget, the third refused and
// the deck turning; home and recovered; the factory last.
scenario('guns', {
  tmax: 330, jets: 2,
  script(i, t, { SW, op, islands, deckOps }) {
    const E = islands[0];
    if (i === 1) op('out', [], () => SW.out());
    if (i === 2) op('launch', [{ s: [0, 0] }, 'ON THE GUNS AT ENEMY'], () => SW.launch(E.structs[0], 'ON THE GUNS AT ENEMY'));
    if (i === 3) op('launch', [{ s: [0, 2] }, 'ON ENEMY'], () => SW.launch(E.structs[2], 'ON ENEMY'));
    if (i === 900) op('launch', [{ s: [0, 1] }, 'ON ENEMY'], () => SW.launch(E.structs[1], 'ON ENEMY'));
    if (i === 901) deckOps.forEach(d => { d.cap = true; });
    if (t > 31 && t < 31 + DT * 1.5) op('launch', [{ s: [0, 1] }, 'ON THE FACTORY'], () => SW.launch(E.structs[1], 'ON THE FACTORY'));
  },
});
// 2. A ship under way (all four bombs, the CCIP led by her motion): no deck ops (spawned in the air), the reserve empty
// (bought with materiel); the second Hornet's ship turns up inside the dive circle once it is at the IP (out and in
// again); then no materiel left.
scenario('ship', {
  tmax: 220, jets: 0, deck: false, mat: 170,
  script(i, t, { SW, W, op, ships }) {
    if (i === 2) op('launch', [{ u: 0 }, 'ON A CONTAINER SHIP'], () => SW.launch(ships[0], 'ON A CONTAINER SHIP'));
    if (i === 800) { SW.turnT = 0; op('launch', [{ u: 1 }, 'ON THE KRAKEN'], () => SW.launch(ships[1], 'ON THE KRAKEN')); }
    const u = SW.jets.find(u => u.tgt === ships[1]);
    if (u && u.ip && !u.ip.in && !u.moved && Math.hypot(u.sim.pos.x - u.ip.x, u.sim.pos.z - u.ip.z) < 400) { u.moved = true; const A = u.sim; ships[1].p.set(A.pos.x + A.vel.x * 7, 0, A.pos.z + A.vel.z * 7); }
    if (i === 1500) { SW.turnT = 0; op('launch', [{ u: 1 }, 'ON THE KRAKEN'], () => SW.launch(ships[1], 'ON THE KRAKEN')); }
  },
});
// 3. Losses and the edges: the target gone on the way with nothing else of theirs on the island (home), the target
// gone in the dive (retarget to the island's next gun) and again while round for another run, bingo, a Hornet shot
// down on the way home, a deck launch cancelled, one that flies into the sea, the ALBATROSS sinking with a jet on the
// way home (written off after 60 s) and NO DECK, the pilot's own trap (stowed by the air war), reset.
scenario('losses', {
  tmax: 520, fleet: true, jets: 9,
  script(i, t, { SW, op, islands, ships, carrier, deckOps }) {
    const Wt = islands[1], E = islands[0], S = this.S || (this.S = {});
    const by = n => SW.jets.find(u => u.name === n), go = (tg, why) => { SW.turnT = 0; op('launch', [tg.dims ? { u: ships.indexOf(tg) } : { s: [islands.indexOf(tg.I), tg.I.structs.indexOf(tg)] }, why], () => SW.launch(tg, why)); };
    if (i === 2) go(Wt.structs[0], 'ON WEST');                 // RAIDER 301
    if (i === 3) go(E.structs[3], 'ON THE RADAR');             // RAIDER 302
    const a = by('RAIDER 301'), b = by('RAIDER 302');
    if (a && a.ip && a.ip.in && !S.a) { S.a = 1; Wt.structs[0].dead = true; }                         // gone: home
    if (a && a.phase === 'home' && a.t > (S.ah ??= a.t + 20) && !a.dying) { a.dying = true; a.hp = 0; }   // shot down
    if (b && b.phase === 'dive' && !S.b) { S.b = 1; E.structs[3].dead = true; }                      // gone in the dive: the next gun
    if (b && b.phase === 'reattack' && !S.b2) { S.b2 = 1; E.structs[0].dead = true; }                // and again round the circuit
    if (b && b.phase === 'ingress' && S.b2 && b.t > (S.bf ??= b.t + 6) && !S.b3) { S.b3 = 1; b.sim.fuel = 250.6; }   // bingo (burnt through 250 in a few ticks)
    if (S.b3 === 1 && !b) { S.b3 = 2; go(ships[1], 'ON THE KRAKEN'); go(E.structs[1], 'ON THE FACTORY'); }   // RAIDER 303, 304
    if (S.b3 === 2 && !S.c) { const d = deckOps.find(d => !d.done && d.u.name === 'RAIDER 303'); if (d && d.t > 1) { S.c = 1; d.done = true; op('cancel', [d.u.name], () => d.opts.onCancel(d.u)); } }
    const d4 = by('RAIDER 304');
    if (d4 && d4.phase === 'ingress' && d4.t > 40 && !S.d) { S.d = 1; d4.sim.dead = 'water'; }      // flew into the sea
    if (S.d === 1 && !d4) { S.d = 2; go(E.structs[1], 'ON THE FACTORY'); }                           // RAIDER 305
    const e = by('RAIDER 305');
    if (e && e.phase === 'home' && !S.e) { S.e = 1; carrier.sinking = 0; }                            // no deck to come home to
    if (S.e === 1 && e && e.t > (S.et ??= e.t + 30) && !S.e2) { S.e2 = 1; go(E.structs[1], 'ON THE FACTORY'); }   // NO DECK
    if (S.e === 1 && !e) { S.e = 2; carrier.sinking = undefined; go(E.structs[2], 'ON ENEMY'); }      // RAIDER 306
    const f = by('RAIDER 306');
    if (f && f.phase === 'reattack' && !S.f) { S.f = 1; f.ai.recovered = true; f.dead = true; }      // trapped by its own pattern
    if (S.f === 1 && !f) { S.f = 2; go(ships[0], 'ON A CONTAINER SHIP'); }                             // RAIDER 307
    if (S.f === 2 && by('RAIDER 307')?.phase === 'ingress' && !S.r) { S.r = 1; op('reset', [], () => SW.reset()); }
  },
});
// 4. No fleet ledger (the strike wing without fleet.js): a Hornet out on a building, the second stick round again.
scenario('nofleet', {
  tmax: 200, fleet: false,
  script(i, t, { SW, op, islands }) {
    if (i === 2) op('launch', [{ s: [0, 1] }, 'ON ENEMY'], () => SW.launch(islands[0].structs[1], 'ON ENEMY'));
  },
});
// 5. The thresholds: the stub nudges the jet so the wing's own numbers land just either side of its limits: the
// height at the IP (ipY - 70: just above on the first run in, just below on the second) and the pipper's cross-track
// error as the stick would go (RELEASE_MISS * 1.4 = 15.4 m: 15.45 refused, 15.35 released, then the same to the left).
scenario('ccip', {
  tmax: 330, jets: 3,
  script(i, t, { SW, op, islands }) {
    const S = this.S || (this.S = { runs: 0, pass: 0 }), F = islands[0].structs[1];
    if (i === 2) op('launch', [{ s: [0, 1] }, 'ON THE FACTORY'], () => SW.launch(F, 'ON THE FACTORY'));
    const u = SW.jets[0]; if (!u) return;
    const A = u.sim, tp = { x: F.x, y: F.y + Math.min(2, F.h || 1), z: F.z };
    if (u.phase === 'ingress' && u.ip && !u.ip.in && Math.hypot(A.pos.x - u.ip.x, A.pos.z - u.ip.z) < 270) {
      if (!S.seen) { S.seen = true; S.runs++; }
      A.pos.y = Math.max(ground(tp.x, tp.z), tp.y) + STRIKE.IP_ALT - 70 + (S.runs === 1 ? 0.5 : -0.5);
    }
    // the second run in: held just under the height while everything else would start the dive (four ticks)
    if (S.runs === 2 && u.phase === 'ingress' && u.ip && u.ip.in && (S.hold || 0) < 4) {
      const dx = A.pos.x - tp.x, dz = A.pos.z - tp.z, d = Math.hypot(dx, dz) || 1, a = Math.atan2(-dx, -dz) - Math.atan2(A.vel.x, A.vel.z);
      if (d > STRIKE.DIVE_R * 0.5 && u.ai.state === 'strike' && Math.abs(Math.atan2(Math.sin(a), Math.cos(a))) < 1.2) { S.hold = (S.hold || 0) + 1; A.pos.y = Math.max(ground(tp.x, tp.z), tp.y) + STRIKE.IP_ALT - 70.5; }
    }
    if (u.phase !== 'ingress') S.seen = false;
    if (u.phase === 'dive' && u.along !== undefined && u.along < 0) {   // this tick's along, as the wing will see it
      const y0 = A.pos.y - tp.y, vy = A.vel.y, ft = (vy + Math.sqrt(Math.max(0, vy * vy + 18 * y0))) / 9;
      const vh = Math.hypot(A.vel.x, A.vel.z) || 1, ux = A.vel.x / vh, uz = A.vel.z / vh, ex = A.pos.x + A.vel.x * ft - tp.x, ez = A.pos.z + A.vel.z * ft - tp.z;
      const along = ex * ux + ez * uz, cross = -ex * uz + ez * ux;
      if (along >= 0) {   // crossing now: put the pipper's cross-track error where this pass wants it
        const want = [15.45, 15.35, -15.45, -15.35][S.pass++ % 4], s = want - cross;
        A.pos.x += -uz * s; A.pos.z += ux * s;
      }
    }
  },
});
void STRIKE;
report(writeGolden('war/strike.json', { module: 'sim/strike', dt: DT, cases }));
