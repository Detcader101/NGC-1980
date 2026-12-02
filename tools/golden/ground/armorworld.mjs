#!/usr/bin/env node
// Golden for game/js/units/armor/armorworld.js (createArmorWorld: the trackfm env on the island world) on a stub world
// (tests/armorworld_golden.rs builds the same): armorgamebench's round island with a road, a bridge, a dirt road, a pad,
// a paved hard, a shaft, trees, village items, island structures, two crafts, a war target for the laser, a carrier
// that moves and turns, and a landing craft (a host platform). A script: the 2 m bicubic terrain and its cache, road
// cells, per-vehicle env prep / height / surface / water / obstacles, raycasts (with and without terrainOnly), trees
// felled, streamed and removed, a flush, and carry / settle of an M60A3's hull (its state set, not stepped) on the
// moving deck and the landing craft.
// Rust side: native/crates/ngc-ground/src/armor/armorworld.rs, test tests/armorworld_golden.rs.
//   node tools/golden/ground/armorworld.mjs
import { game, writeGolden, report, sampler } from '../lib.mjs';

const { createArmorWorld, refreshR } = await game('units/armor/armorworld.js');
const { createM60A3 } = await game('units/armor/m60a3.js');
const fin = v => v === Infinity ? 'Infinity' : v === -Infinity ? '-Infinity' : v;

const islandH = (x, z) => { const r = Math.hypot(x, z); return 26 * Math.max(-0.6, 1 - (r / 300) * (r / 300)) + 2 * Math.sin(x * 0.02) * Math.cos(z * 0.017); };
const ship = { id: 1, dims: { L: 120 }, p: { x: 0, y: 0, z: 900 }, yaw: 0, att: { heave: 0.2, pitch: 0.01, roll: -0.02 } };
const deckY = (x, z) => { const dx = x - ship.p.x, dz = z - ship.p.z, c = Math.cos(ship.yaw), s = Math.sin(ship.yaw), lx = dx * c - dz * s, lz = dx * s + dz * c; return Math.abs(lx) < 15 && Math.abs(lz) < 60 ? ship.p.y + 12 : -1e9; };
const LCM = { p: { x: 0, y: 0.5, z: 400 }, yaw: 0.3, deck: (lx, lz) => Math.abs(lx) < 2 && Math.abs(lz) < 8 ? 0.4 : -1e9, dry: (lx, lz) => Math.abs(lx) < 2.2 && Math.abs(lz) < 9 };
const roadAt = (x, z) => {
  if (Math.abs(z - 100) < 3 && x > 0 && x < 200) return { surface: 'tarmac', bridge: false, y: islandH(x, z) };
  if (Math.abs(x + 100) < 3 && z > -250 && z < 0) return { surface: 'dirt', bridge: false, y: islandH(x, z) };
  if (Math.abs(z + 60) < 3.5 && x > 200 && x < 330) return { surface: 'tarmac', bridge: true, y: 18 };
  return null;
};
const SEED = 777, R = sampler(SEED);
const trees = [{ x: 40, z: -60, y: islandH(40, -60), r: 0.9 * 0.8 }, { x: 60, z: -60, y: islandH(60, -60), r: 0.9 * 2.6 }];
for (let k = 0; k < 60; k++) { const x = R.range(-120, 120), z = R.range(-120, 120); trees.push({ x, z, y: islandH(x, z), r: R.range(0.3, 2.5) }); }
const items = [
  { t: 'house', x: -40, z: 120, yaw: 0.3, w: 8, d: 6, h: 6 }, { t: 'cottage', x: -25, z: 130, yaw: -0.2, w: 6, d: 5 }, { t: 'barn', x: -60, z: 140, w: 12, d: 9, h: 8, y: 20 },
  { t: 'field', x: -50, z: 160, w: 40, d: 30 }, { t: 'lamp', x: -30, z: 118 }, { t: 'shed', x: -35, z: 110, w: 1.5, d: 3 }, { t: 'quay', x: 0, z: 290, w: 20, d: 6 },
  { t: 'house', x: 10, z: 150, yaw: 1.1, w: 7, d: 7, ground: true }, { t: 'terrace', x: 30, z: 160, yaw: 0, w: 14, d: 6 },
];
const structs = [{ kind: 'hq', x: 70, y: islandH(70, 30), z: 30, r: 5, h: 4 }, { kind: 'aa', x: -70, y: islandH(-70, 20), z: 20, r: 3, h: 2 }, { kind: 'bunker', x: 80, y: islandH(80, -20), z: -20, dead: true }, { kind: 'pit', x: 75, y: islandH(75, 45), z: 45 }];
const CRAFTS = [{ x: 15, z: 40, yaw: 0.5, hl: 2.2, hw: 1, y0: islandH(15, 40), y1: islandH(15, 40) + 2, def: { id: 11 } }, { x: -20, z: -30, yaw: 0, hl: 6, hw: 1.5, y0: islandH(-20, -30), y1: islandH(-20, -30) + 4 }];
const felled = [];
const AW = createArmorWorld({
  terrainH: islandH, ships: () => [ship, { id: 2, p: { x: 5000, y: 0, z: 0 }, yaw: 0 }], deckY, shipAt: (x, z) => deckY(x, z) > -1e8 ? ship : null, shipAlive: u => u === ship,
  roadAt, paved: (x, z) => Math.abs(x - 50) < 5 && Math.abs(z + 150) < 5,
  pads: [{ x: 0, z: 0, r: 20 }], holes: [{ x: -150, z: 0, r: 9 }], trees,
  items: () => items, structs: () => structs, bounds: skip => CRAFTS.filter(b => !b.def || b.def.id !== skip),
  hitTest: (x, y, z) => (x - 100) * (x - 100) + (y - islandH(100, -100) - 2) * (y - islandH(100, -100) - 2) + (z + 100) * (z + 100) < 9,
  onFell: (t, dx, dz, i) => felled.push(['tree', i, dx, dz]), onFellStream: (src, i, dx, dz) => felled.push(['stream', src, i, dx, dz]),
});
AW.addPlatform(LCM);
const ops = [], op = (name, args, out) => ops.push({ op: name, args, out });
const obsOut = a => a.map(o => [o.kind, o.x, o.z, o.r ?? null, o.hx ?? null, o.hz ?? null, o.yaw ?? null, o.top, o.id, o.breakN ?? null]);
const pt = () => {
  const k = R.int(0, 7);
  if (k === 0) return [R.range(-400, 400), R.range(-400, 400)];
  if (k === 1) return [R.range(0, 200), 100 + R.range(-5, 5)];
  if (k === 2) return [R.range(200, 330), -60 + R.range(-6, 6)];
  if (k === 3) return [R.range(-20, 20), 900 + R.range(-70, 70)];
  if (k === 4) return [R.range(-12, 12), 400 + R.range(-12, 12)];
  if (k === 5) { const a = R.range(0, 6.283), r = R.range(280, 320); return [Math.cos(a) * r, Math.sin(a) * r]; }
  if (k === 6) return [R.range(-80, 80), R.range(-80, 160)];
  return [-100 + R.range(-5, 5), R.range(-250, 0)];
};
for (let k = 0; k < 400; k++) { const [x, z] = pt(); op('terrain', [x, z], AW.terrain(x, z)); }
for (let k = 0; k < 200; k++) { const [x, z] = pt(); const r = AW.roadCell(x, z); op('roadCell', [x, z], r ? [r.surface, r.bridge, r.y] : null); }
op('stats', null, [AW.stats.nodes, AW.stats.roadQ]);
const envs = [AW.env(null), AW.env(11)];
for (let k = 0; k < 600; k++) {
  const e = k % 2, env = envs[e], [x, z] = pt();
  if (k % 10 === 0) { env.prep(x, z); op('prep', { e, x, z }, [env.nearShip, env.nearPlat, env.nearBridge]); }
  const [qx, qz] = R() < 0.5 ? [x + R.range(-6, 6), z + R.range(-6, 6)] : pt();
  op('height', { e, x: qx, z: qz }, env.height(qx, qz));
  op('surface', { e, x: qx, z: qz }, env.surface(qx, qz));
  op('water', { e, x: qx, z: qz }, fin(env.water(qx, qz)));
  if (k % 3 === 0) { const r = R.pick([2, 4, 8]); op('obstacles', { e, x: qx, z: qz, r }, obsOut(env.obstacles(qx, qz, r))); }
}
for (let k = 0; k < 120; k++) {
  const e = k % 2, env = envs[e], [x, z] = pt(); env.prep(x, z);
  const p = [x, Math.max(islandH(x, z), deckY(x, z), 0) + R.range(1.5, 4), z], a = R.range(0, 6.283), el = R.range(-0.2, 0.05), d = [Math.cos(a) * Math.cos(el), Math.sin(el), Math.sin(a) * Math.cos(el)];
  const max = R.pick([300, 2000, 5000]), only = R() < 0.3;
  op('raycast', { e, p, d, max, only, prep: [x, z] }, env.raycast(p, d, max, only));
}
{ const env = envs[0]; env.prep(0, 0); const p = [0, islandH(0, 0) + 3, 0]; op('raycast', { e: 0, p, d: [0.995, -0.0998, 0], max: 2000, only: false, prep: [0, 0] }, env.raycast(p, [0.995, -0.0998, 0], 2000)); }
// trees fall, stream in and out
for (const id of ['tree0', 'tree5', 'tree0', 'nope']) { const T = AW.fell(id, 0.3, -1); op('fell', { id, dx: 0.3, dz: -1 }, T ? T.id : null); }
const d = []; for (let k = 0; k < 20; k++) { const x = R.range(-60, 60), z = R.range(-60, 60); d.push(x, islandH(x, z), z, R.range(0.3, 4)); }
const f32 = new Float32Array(d); op('addTrees', { src: 4, d: Array.from(f32) }, null); AW.addTrees(4, f32);
for (let k = 0; k < 40; k++) { const [x, z] = [R.range(-60, 60), R.range(-60, 60)]; op('obstacles', { e: 0, x, z, r: 6 }, obsOut(envs[0].obstacles(x, z, 6))); }
for (const id of ['st4:3', 'st4:3']) { const T = AW.fell(id, -1, 0); op('fell', { id, dx: -1, dz: 0 }, T ? T.id : null); }
op('felled', null, felled);
op('removeTrees', { src: 4 }, null); AW.removeTrees(4);
for (let k = 0; k < 20; k++) { const [x, z] = [R.range(-60, 60), R.range(-60, 60)]; op('obstacles', { e: 1, x, z, r: 6 }, obsOut(envs[1].obstacles(x, z, 6))); }
op('flush', null, null); AW.flush();
for (let k = 0; k < 50; k++) { const [x, z] = pt(); op('terrain', [x, z], AW.terrain(x, z)); }
op('stats', null, [AW.stats.nodes, AW.stats.roadQ]);
// carry / settle: an M60A3 hull set on the deck, the landing craft, the ground; the ship and the craft move between
const V = createM60A3(), fm = V.fm, st = {};
const fmOut = () => ({ pos: [...fm.pos], vel: [...fm.vel], q: [fm.q.x, fm.q.y, fm.q.z, fm.q.w], R: Array.from(fm.R) });
const stOut = () => ({ x: st.x, y: st.y, z: st.z, yaw: Number.isNaN(st.yaw) ? null : st.yaw ?? null,   // st = {}: its yaw is undefined, NaN after the first carry (unused)
    plat: st.plat ? (st.plat === ship ? 1 : st.plat === LCM ? 'lcm' : 'other') : null, loc: st.loc ? [st.loc.x, st.loc.y, st.loc.z, st.loc.wx, st.loc.wy, st.loc.wz, st.loc.syaw] : null, carried: st.carried ? [st.carried.dx, st.carried.dy, st.carried.dz, st.carried.dyaw] : null });
for (const where of ['deck', 'lcm', 'ground']) {
  // where the ship and the landing craft are now
  const [x, z] = where === 'deck' ? [ship.p.x + 5, ship.p.z - 10] : where === 'lcm' ? [LCM.p.x + 0.3, LCM.p.z + 0.5] : [30, 30];
  op('place', { where }, null);
  for (let s = 0; s < 40; s++) {
    const y = where === 'deck' ? 12 : where === 'lcm' ? LCM.p.y + 0.4 : islandH(x, z);
    if (s === 0) {
      const set = { pos: [x + R.range(-0.5, 0.5), y + 1.2, z + R.range(-0.5, 0.5)], vel: [R.range(-0.2, 0.2), 0, R.range(-0.2, 0.2)], yaw: R.range(-3, 3) };
      fm.pos[0] = set.pos[0]; fm.pos[1] = set.pos[1]; fm.pos[2] = set.pos[2]; fm.vel[0] = set.vel[0]; fm.vel[1] = set.vel[1]; fm.vel[2] = set.vel[2];
      fm.q.x = 0; fm.q.y = Math.sin(set.yaw / 2); fm.q.z = 0; fm.q.w = Math.cos(set.yaw / 2); refreshR(fm);
      const o0 = fm.origin(); fm.pos[1] += y + 0.1 - o0[1];   // the hull frame 10 cm over the deck
      op('setFm', set, fmOut());
    }
    const c = AW.carry(fm, st); op('carry', null, { c: c ? [c.dx, c.dy, c.dz, c.dyaw] : null, fm: fmOut(), st: stOut() });
    const load = R.pick([0, 0.5, 1]) * fm.mass * 9.81; fm.load[0] = load * 0.5; fm.load[1] = load * 0.5;
    const nudge = [R.range(-0.05, 0.05), R.range(-0.02, 0.02)]; fm.pos[0] += nudge[0]; fm.pos[2] += nudge[1];
    op('stepFake', { load, nudge }, null);
    const pl = AW.settle(fm, st); op('settle', null, { plat: pl ? (pl === ship ? 1 : pl === LCM ? 'lcm' : 'other') : null, st: stOut() });
    const m = { ship: [ship.p.x - Math.sin(ship.yaw) * 0.1, ship.p.z - Math.cos(ship.yaw) * 0.1, ship.yaw + 0.0005, R.range(-0.05, 0.05), R.range(-0.004, 0.004), R.range(-0.006, 0.006)], lcm: [LCM.p.x + 0.05, LCM.p.y + R.range(-0.02, 0.02), LCM.p.z - 0.08, LCM.yaw - 0.001] };
    ship.p.x = m.ship[0]; ship.p.z = m.ship[1]; ship.yaw = m.ship[2]; ship.att.heave = m.ship[3]; ship.att.pitch = m.ship[4]; ship.att.roll = m.ship[5];
    LCM.p.x = m.lcm[0]; LCM.p.y = m.lcm[1]; LCM.p.z = m.lcm[2]; LCM.yaw = m.lcm[3];
    op('move', m, null);
    if (where === 'lcm' && s === 30) { LCM.gone = true; op('gone', null, null); }
  }
  delete LCM.gone;
}
report(writeGolden('ground/armorworld.json', { module: 'game/js/units/armor/armorworld.js', cases: [{ name: 'island', input: { seed: SEED, trees: trees.map(t => [t.x, t.y, t.z, t.r]) }, ops }] }));
