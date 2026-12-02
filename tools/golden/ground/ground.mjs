#!/usr/bin/env node
// Golden for game/js/ground.js (createGround: the ground host) and game/js/platform.js (createPlatforms), on two stub
// worlds the Rust test builds the same way (native/crates/ngc-ground/tests/ground_golden.rs):
//   'interior': the ALBATROSS with an interior (interiors/shipint.js stand-in: hangar and island zones, floors, a stair,
//               wall boxes, an open ladder), the KRAKEN, a battleship, a freighter, a helicopter (no dims), crafts,
//               a surface provider, a floor (pier), a collider source, stairs, extra colliders, streamed woods, roads.
//   'parts':    the ALBATROSS with a ship model's parts instead (islandFloor, islandBoxes, liftY, localDeck, ladders,
//               rail boxes), no zoneGround, no crafts.
// Each case is a script of calls (sample, floor, deckH, collide, pushBox, pushCircle, treeHit, ladderAt, clearView,
// stairAt, carry / settle with the ships moving between, clearAt, deckSpot, deckSpots, motorPool, beach, spawns,
// addTrees / removeTrees, removeCollider, sinking), each with what it returned; the world's state changes are ops too.
//   node tools/golden/ground/ground.mjs
import { writeGolden, report, sampler } from '../lib.mjs';
import { CARRIER, fin, HOLES, PADS, terrainH, makeWorld, shipOut } from './_support/groundworld.mjs';
const sampleOut = s => ({ h: s.h, nx: s.nx, ny: s.ny, nz: s.nz, surface: s.surface, water: s.water, plat: s.plat ? s.plat.id : null, mu: s.mu, crr: s.crr, sink: s.sink });
const spotOut = s => s ? { name: s.name, x: s.x, z: s.z, y: s.y, yaw: s.yaw, plat: s.plat ? s.plat.id : null } : null;
const ladOut = w => w ? { x: w.x, z: w.z, y0: w.y0, yaw: w.yaw, fx: w.fx, fz: w.fz, y1: w.y1, w: w.w, name: w.name, ship: w.ship.id, tx: w.tx, tz: w.tz } : null;
const riderOut = o => ({ x: o.x, y: o.y, z: o.z, yaw: o.yaw, plat: o.plat ? o.plat.id : null, loc: o.loc ? { x: o.loc.x, y: o.loc.y, z: o.loc.z, wx: o.loc.wx, wy: o.loc.wy, wz: o.loc.wz, syaw: o.loc.syaw, ly: o.loc.ly ?? null } : null, carried: o.carried ? [o.carried.dx, o.carried.dy, o.carried.dz, o.carried.dyaw] : null });

function script(kind, seed) {
  const R = sampler(seed); R.crafts = []; R.extra = [];
  const W = makeWorld(kind, R), { GR, war, units } = W, ALB = units[0];
  const ops = [];
  const fromShip = (u, lx, ly, lz) => GR.fromShip(u, lx, ly, lz, { x: 0, y: 0, z: 0 });
  // points worth asking about: land, beach, sea, the pads, the shafts, the decks, the islands, the crafts, trees
  const pt = () => {
    const k = R.int(0, 9);
    if (k === 0) return [R.range(-600, 600), R.range(-600, 600)];
    if (k === 1) { const a = R.range(0, 6.283), r = R.range(470, 530); return [Math.cos(a) * r, Math.sin(a) * r]; }
    if (k === 2) { const p = R.pick(PADS); return [p.x + R.range(-30, 30), p.z + R.range(-30, 30)]; }
    if (k === 3) { const h = R.pick(HOLES); return [h.x + R.range(-4, 4), h.z + R.range(-4, 4)]; }
    if (k <= 5) { const u = R.pick(units.slice(0, 4)); const w = fromShip(u, R.range(-16, 16), 0, R.range(-u.dims.L / 2 - 5, u.dims.L / 2 + 5)); return [w.x, w.z]; }
    if (k === 6) { const w = fromShip(ALB, CARRIER.TOWER_X + R.range(-4, 4), 0, CARRIER.TOWER_Z + R.range(-10, 10)); return [w.x, w.z]; }
    if (k === 7) { const t = R.pick(W.trees); return [t.x + R.range(-1.5, 1.5), t.z + R.range(-1.5, 1.5)]; }
    if (k === 8) return [R.range(40, 120), R.range(40, 110)];
    return [R.range(1250, 1550), R.range(-150, 150)];
  };
  const op = (name, args, out) => ops.push({ op: name, args, out });

  // sample, floor, deckH, stairAt, platVel
  for (let k = 0; k < 500; k++) { const [x, z] = pt(); op('sample', [x, z], sampleOut(GR.sample(x, z, {}))); }
  for (let k = 0; k < 500; k++) {
    const [x, z] = pt(), g = Math.max(GR.deckH(x, z), terrainH(x, z)), y = g + R.pick([-20, -3, -0.3, 0, 0.2, 0.4, 1, 1.5, 3, 6, 12, 20]) + R.range(-0.1, 0.1);
    const step = R.pick([0.45, 0.45, 0.2, 1.6, 50, 1e5]), tall = R.pick([1.8, 1.8, 0.5]);
    op('floor', [x, z, y, step, tall], fin(GR.floor(x, z, y, step, tall)));
  }
  for (let k = 0; k < 300; k++) {
    const [x, z] = pt(), y = R.pick([undefined, R.range(-2, 40)]);
    op('deckH', [x, z, y ?? null], GR.deckH(x, z, y));
    op('stairAt', [x, z, y ?? 2], GR.stairAt(x, z, y ?? 2));
    const v = GR.platVel(x, z); op('platVel', [x, z], v ? [v.vx, v.vy, v.vz, v.w, v.cx, v.cz] : null);
  }
  // interior points of the ALBATROSS (hangar, island levels, the lift well) for floor / deckH / stairAt
  for (let k = 0; k < 200; k++) {
    const lx = R.range(-12, 15), lz = R.range(-35, 35), ly = R.range(0, 32), w = fromShip(ALB, lx, ly, lz);
    op('deckH', [w.x, w.z, w.y], GR.deckH(w.x, w.z, w.y));
    const step = R.pick([0.45, 50, 1e5]);
    op('floor', [w.x, w.z, w.y, step, 1.8], fin(GR.floor(w.x, w.z, w.y, step, 1.8)));
    op('stairAt', [w.x, w.z, w.y], GR.stairAt(w.x, w.z, w.y));
  }
  for (let k = 0; k < 40; k++) {
    const w = fromShip(ALB, R.range(7, 14), R.range(6, 20), R.range(10, 16)), x = R.range(29, 33), z = R.range(-1, 5), y = R.range(0, 7);
    op('stairAt', [w.x, w.z, w.y], GR.stairAt(w.x, w.z, w.y));
    op('stairAt', [x, z, y], GR.stairAt(x, z, y));
  }
  // colliders
  const collide = () => {
    const [x, z] = pt(), y0 = R.pick([undefined, terrainH(x, z) - 1, GR.deckH(x, z) + R.range(-1, 3), R.range(-5, 30)]);
    const o = { x, z, r: R.pick([0.3, 0.5, 1.2, 2.4, 4]) };
    if (y0 !== undefined) { o.y0 = y0; o.y1 = y0 + R.pick([0.5, 1.8, 4, 9]); }
    if (R() < 0.2) o.crush = true;
    const skip = R() < 0.3 ? R.pick([11, 12, 13, 99]) : null;
    const args = { x: o.x, z: o.z, r: o.r, y0: o.y0 ?? null, y1: o.y1 ?? null, crush: !!o.crush, skip };
    const n = GR.collide(o, skip);
    op('collide', args, { n, x: o.x, z: o.z, nx: o.nx ?? null, nz: o.nz ?? null });
  };
  for (let k = 0; k < 700; k++) collide();
  // ship superstructures from every side, at several heights
  for (let k = 0; k < 300; k++) {
    const u = R.pick(units.slice(0, 4)), d = u.dims, lx = u.type === 'carrier' ? d.TOWER_X + R.range(-6, 6) : R.range(-8, 8), lz = (u.type === 'carrier' ? d.TOWER_Z : u.type === 'battleship' ? 4 : d.L / 2 - 6) + R.range(-14, 14);
    const ly = d.DECK + R.range(-1, 20), w = fromShip(u, lx, ly, lz), o = { x: w.x, z: w.z, r: R.pick([0.3, 0.5, 1.2]), y0: w.y, y1: w.y + 1.8 };
    const args = { x: o.x, z: o.z, r: o.r, y0: o.y0, y1: o.y1, crush: false, skip: null };
    const n = GR.collide(o, null);
    op('collide', args, { n, x: o.x, z: o.z, nx: o.nx ?? null, nz: o.nz ?? null });
  }
  for (let k = 0; k < 200; k++) {
    const b = { x: R.range(-10, 10), z: R.range(-10, 10), yaw: R.range(-3.2, 3.2), hl: R.range(0.5, 4), hw: R.range(0.5, 3), y0: R.range(-2, 1), y1: R.range(1, 4) };
    const o = { x: b.x + R.range(-6, 6), z: b.z + R.range(-6, 6), r: R.range(0.2, 2), y0: R.range(-3, 3), y1: R.range(0, 6) };
    if (k % 7 === 0) { o.x = b.x; o.z = b.z; }
    const args = { b, o: { ...o } }, hit = GR.pushBox(o, b);
    op('pushBox', args, { hit, x: o.x, z: o.z, nx: o.nx ?? null, nz: o.nz ?? null });
    const c = { x: R.range(-3, 3), z: R.range(-3, 3), r: R.range(0.2, 2) }, o2 = { x: R.range(-3, 3), z: R.range(-3, 3), r: R.range(0.2, 2) };
    if (k % 9 === 0) { o2.x = c.x; o2.z = c.z; }
    const args2 = { c, o: { ...o2 } }, hit2 = GR.pushCircle(o2, c.x, c.z, c.r);
    op('pushCircle', args2, { hit: hit2, x: o2.x, z: o2.z, nx: o2.nx ?? null, nz: o2.nz ?? null });
  }
  // rounds against the trees
  for (let k = 0; k < 400; k++) {
    const t = R.pick(W.trees), a = R.range(0, 6.283), L = R.pick([2, 8, 30, 120]), x0 = t.x + Math.cos(a) * R.range(-L, 0) + R.range(-1, 1), z0 = t.z + Math.sin(a) * R.range(-L, 0) + R.range(-1, 1);
    const y0 = t.y + R.range(-1, 6), x1 = x0 + Math.cos(a) * L, z1 = z0 + Math.sin(a) * L, y1 = y0 + R.range(-2, 2);
    const h = k % 50 === 0 ? GR.treeHit(x0, y0, z0, x0, y0, z0) : GR.treeHit(x0, y0, z0, x1, y1, z1);
    op('treeHit', k % 50 === 0 ? [x0, y0, z0, x0, y0, z0] : [x0, y0, z0, x1, y1, z1], h ? { t: h.t, x: h.tree.x, z: h.tree.z } : null);
  }
  // ladders: round each ladder of each ship
  for (const u of units.slice(0, 4)) for (const L of GR.laddersOf(u)) {
    const w = GR.ladderWorld(L, u, {});
    op('ladderWorld', { ship: u.id, name: L.name }, ladOut(w));
    for (let k = 0; k < 40; k++) {
      const x = w.x + R.range(-1.5, 1.5), z = w.z + R.range(-1.5, 1.5), y = R.range(w.y0 - 1, w.y1 + 1), r = R.pick([0.5, 0.3, 1]);
      op('ladderAt', [x, z, y, r], ladOut(GR.ladderAt(x, z, y, r)));
    }
  }
  // the camera's clear view
  for (let k = 0; k < 400; k++) {
    let ex, ey, ez;
    if (k % 3 === 0) { const w = fromShip(ALB, R.range(-12, 14), R.range(2, 30), R.range(-30, 30)); ex = w.x; ey = w.y; ez = w.z; }
    else { const [x, z] = pt(); ex = x; ez = z; ey = Math.max(terrainH(x, z), GR.deckH(x, z), 0) + R.range(0.5, 4); }
    const a = R.range(0, 6.283), d = R.range(2, 14), p = { x: ex + Math.cos(a) * d, y: ey + R.range(-3, 5), z: ez + Math.sin(a) * d };
    const args = [ex, ey, ez, p.x, p.y, p.z, R() < 0.3 ? R.pick([11, 12, 13]) : null];
    const hit = GR.clearView(ex, ey, ez, p, args[6]);
    op('clearView', args, { hit, p: [p.x, p.y, p.z] });
  }
  // platform-relative motion: riders on the decks, the ships moving between steps
  const riders = [];
  for (let k = 0; k < 6; k++) {
    const u = units[k % 4], w = fromShip(u, R.range(-8, 8), u.dims.DECK, R.range(-20, 20));
    riders.push({ x: w.x, y: GR.deckH(w.x, w.z), z: w.z, yaw: R.range(-3, 3), plat: null, loc: null });
  }
  if (kind === 'parts') { const w = fromShip(ALB, 13, 8, -5); riders.push({ x: w.x, y: W.lift.y + ALB.att.heave, z: w.z, yaw: 0, plat: null, loc: null }); }
  for (let i = 0; i < riders.length; i++) { const o = riders[i]; op('rider', { i, x: o.x, y: o.y, z: o.z, yaw: o.yaw }, null); }
  for (let s = 0; s < 60; s++) {
    for (let i = 0; i < riders.length; i++) {
      const o = riders[i];
      GR.carry(o); op('carry', { i }, riderOut(o));
      if (R() < 0.5) { const m = { i, dx: R.range(-0.3, 0.3), dy: R.pick([0, 0, R.range(-0.2, 1.2)]), dz: R.range(-0.3, 0.3) }; o.x += m.dx; o.y += m.dy; o.z += m.dz; op('riderMove', m, null); }
      if (s === 20 && i === 1) { o.ladder = { ship: units[1] }; op('riderLadder', { i, ship: 2 }, null); }
      if (s === 30 && i === 1) { delete o.ladder; op('riderLadder', { i, ship: null }, null); }
      const onGround = R() < 0.8;
      GR.settle(o, onGround); op('settle', { i, onGround }, riderOut(o));
    }
    for (const u of units.slice(0, 4)) {
      const m = { id: u.id, p: [u.p.x + R.range(-1, 1), u.p.y + (u.id === 1 && s > 40 ? 0.5 : 0), u.p.z + R.range(-1, 1)], yaw: u.yaw + R.range(-0.01, 0.01), att: u.att ? [R.range(-0.5, 0.5), R.range(-0.03, 0.03), R.range(-0.05, 0.05)] : null };
      u.p.x = m.p[0]; u.p.y = m.p[1]; u.p.z = m.p[2]; u.yaw = m.yaw; if (u.att) { u.att.heave = m.att[0]; u.att.pitch = m.att[1]; u.att.roll = m.att[2]; }
      op('move', m, null);
    }
    if (kind === 'parts' && s % 10 === 5) { W.lift.y = 8 - (s % 20 === 5 ? 3 : 0); op('lift', { y: W.lift.y }, null); }
    if (s === 45) { units[2].sinking = 5; op('sinking', { id: 3, v: 5 }, null); }
  }
  delete units[2].sinking; op('sinking', { id: 3, v: null }, null);
  // the streamed woods come and go
  const d = []; for (let k = 0; k < 40; k++) { const x = R.range(-100, 100), z = R.range(-100, 100); d.push(x, terrainH(x, z), z, R.range(0.3, 4)); }
  const d32 = new Float32Array(d); op('addTrees', { src: 7, d: Array.from(d32) }, null); GR.addTrees(7, d32);
  for (let k = 0; k < 150; k++) collide();
  const d2 = new Float32Array(d.slice(0, 40)); op('addTrees', { src: 7, d: Array.from(d2) }, null); GR.addTrees(7, d2);   // re-adding replaces
  op('addTrees', { src: 8, d: Array.from(d32.slice(40)) }, null); GR.addTrees(8, d32.slice(40));
  for (let k = 0; k < 100; k++) collide();
  op('removeTrees', { src: 7 }, null); GR.removeTrees(7);
  for (let k = 0; k < 100; k++) collide();
  if (R.extra.length) { op('removeCollider', { k: 1 }, null); GR.removeCollider(R.extra[1]); for (let k = 0; k < 100; k++) collide(); }
  // spawn points
  for (let k = 0; k < 120; k++) { const [x, z] = pt(), r = R.pick([2.4, 3.2, 1]); const skip = R() < 0.3 ? R.pick([11, 12, 13]) : null; op('clearAt', [x, z, r, skip], GR.clearAt(x, z, r, skip)); }
  for (let k = 0; k < 8; k++) op('deckSpot', [k, null, 3.2], spotOut(GR.deckSpot(k)));
  op('deckSpot', [0, null, 0], spotOut(GR.deckSpot(0, null, 0)));
  op('deckSpots', [], GR.deckSpots().map(spotOut));
  for (let i = 0; i < W.ISLANDS.length; i++) { const I = W.ISLANDS[i]; op('motorPool', [i, 2.4], spotOut(GR.motorPool(I))); op('motorPool', [i, 6], spotOut(GR.motorPool(I, 6))); op('beach', [i, null], spotOut(GR.beach(I))); op('beach', [i, [0, -900]], spotOut(GR.beach(I, [0, -900]))); }
  op('spawns', [], GR.spawns().map(spotOut));
  // the carrier sinks: no deck spot, no ladder, no interior
  ALB.sinking = 1; op('sinking', { id: 1, v: 1 }, null);
  op('deckSpot', [0, null, 3.2], spotOut(GR.deckSpot(0)));
  for (let k = 0; k < 60; k++) { const [x, z] = pt(); op('sample', [x, z], sampleOut(GR.sample(x, z, {}))); }
  ALB.sinking = 6; op('sinking', { id: 1, v: 6 }, null);
  for (let k = 0; k < 60; k++) { const [x, z] = pt(); op('deckH', [x, z, 10], GR.deckH(x, z, 10)); }
  return {
    name: kind,
    input: { kind, seed, carrier: CARRIER, trees: W.trees.map(t => [t.x, t.y, t.z, t.r]), crafts: R.crafts.map(c => [c.x, c.z, c.yaw, c.hl, c.hw, c.y0, c.y1, c.def.id]), units: units.map(u => ({ ...shipOut(u) })), islands: W.ISLANDS, start: null },
    ops,
  };
}

// the units' starting state is recorded before the script runs (the script moves them)
function run(kind, seed) {
  const c0 = script(kind, seed);
  // rerun to capture the units as they were at the start (the script is deterministic)
  const R = sampler(seed); R.crafts = []; R.extra = []; const W = makeWorld(kind, R);
  c0.input.units = W.units.map(shipOut);
  return c0;
}
const cases = [run('interior', 4242), run('parts', 9191)];
report(writeGolden('ground/ground.json', { module: 'game/js/ground.js + game/js/platform.js', cases }));
