#!/usr/bin/env node
// Golden for game/js/units/armor/armorgunnery.js (createGunnery) on a stub world (tests/armorgunnery_golden.rs builds
// the same): armorgamebench's island (ground = max(islandH, 0), the sea), a house as `solid`, a stub war of targets
// (spheres with hp: damage kills them, one is a ship that sinks), its blasts, every effect and the crew's calls
// recorded, Math.random = mulberry32(seed). A script of frames: the main gun (M735 / M456 / M393), the coax and the .50
// fire at the targets, the house, the ground, the sea and over the hills; each frame records the rounds in flight,
// the calls and the stats.   node tools/golden/ground/armorgunnery.mjs
import { game, writeGolden, report, sampler, seedRandom } from '../lib.mjs';

const { createGunnery } = await game('units/armor/armorgunnery.js');
const islandH = (x, z) => { const r = Math.hypot(x, z); return 26 * Math.max(-0.6, 1 - (r / 300) * (r / 300)) + 2 * Math.sin(x * 0.02) * Math.cos(z * 0.017); };
const SEED = 4711, R = sampler(SEED);
const TARGETS = [
  { kind: 'wasp', x: 120, y: islandH(120, 40) + 1.5, z: 40, r: 2, hp: 12 },
  { type: 'strider', x: -80, y: islandH(-80, -60) + 3, z: -60, r: 2.5, hp: 30 },
  { ship: true, x: 0, y: 4, z: 420, r: 6, hp: 25 },
  { x: 60, y: islandH(60, -120) + 2, z: -120, r: 1.5, hp: 2 },
];
const calls = [], tr = { n: 0, big: 0, sum: 0 };
const war = {
  hitTest: (x, y, z, side, rad) => { for (const t of TARGETS) if (!t.dead && (x - t.x) * (x - t.x) + (y - t.y) * (y - t.y) + (z - t.z) * (z - t.z) < (t.r + rad) * (t.r + rad)) return t; return null; },
  damage: (t, d, side) => { calls.push(['damage', TARGETS.indexOf(t), d, side]); t.hp -= d; if (t.hp <= 0) { if (t.ship) t.sinking = 0; else t.dead = true; } },
  blast: (x, y, z, r, d, side) => calls.push(['blast', x, y, z, r, d, side]),
};
const fx = {
  add: { spawn: (x, y, z, vx, vy, vz, s) => { tr.n++; tr.big += s > 0.04 ? 1 : 0; tr.sum += x + y + z; } },   // tracers: counted and summed (thousands)
  impact: (x, y, z, w) => calls.push(['impact', x, y, z, w]),
  splash: (x, z, s) => calls.push(['splash', x, z]),
  mix: { spawn: (x, y, z, vx, vy, vz, life) => calls.push(['spark', x, y, z, vx, vy, vz, life]) },
  explode: (x, y, z, s) => calls.push(['explode', x, y, z, s]),
};
const house = { x: -40, z: 120, yaw: 0.3, hx: 4, hz: 3, top: islandH(-40, 120) + 6 };
const solid = (x, y, z) => { const c = Math.cos(house.yaw), s = Math.sin(house.yaw), dx = x - house.x, dz = z - house.z; return y < house.top && Math.abs(dx * c - dz * s) < house.hx && Math.abs(dx * s + dz * c) < house.hz; };
const ear = { x: 0, y: 30, z: 0 };
const GN = createGunnery({ war, fx, ground: (x, z) => Math.max(islandH(x, z), 0), isWater: (x, z) => islandH(x, z) < 0, solid,
  audio: () => ({ impact: (big, d) => calls.push(['audio', big, d]) }), ear: () => ear,
  onHit: (t, r) => calls.push(['onHit', TARGETS.indexOf(t), r.id]), onMiss: (r, o) => calls.push(['onMiss', r.id, o.over]) });
const dice = seedRandom(SEED);
const ops = [];
const WEAP = [['main', 'M735'], ['main', 'M456'], ['main', 'M393'], ['coax', 'M80'], ['mg50', 'M2AP']];
const aims = [...TARGETS, { x: house.x, y: house.top - 2, z: house.z }, { x: 30, y: 0, z: 30 }, { x: 0, y: -2, z: 330 }, { x: 400, y: 40, z: -400 }];
for (let f = 0; f < 500; f++) {
  const dt = R.pick([1 / 60, 1 / 60, 1 / 30]), d0 = dice.calls, c0 = calls.length, fired = []; tr.n = 0; tr.big = 0; tr.sum = 0;
  if (f % 6 === 0 && f < 420) {
    const [weapon, round] = R.pick(WEAP), at = R.pick(aims), p = [R.range(-30, 30), 0, R.range(-30, 30)]; p[1] = Math.max(islandH(p[0], p[2]), 0) + 2.4;
    const dx = at.x - p[0], dy = at.y - p[1] + R.range(-0.5, 1.5), dz = at.z - p[2], l = Math.hypot(dx, dy, dz);
    const e = { weapon, round, p, dir: [dx / l, dy / l, dz / l], tracer: R() < 0.3 };
    if (R() < 0.6) e.vel = [R.range(-3, 3), 0, R.range(-3, 3)];
    if (weapon === 'main' && R() < 0.7) e.aimR = R.range(200, 2000);
    const side = R() < 0.9 ? 1 : 2;
    GN.fire(e, side); fired.push({ e, side });
  }
  GN.update(dt);
  ops.push({ args: { dt, fired }, out: { dice: dice.calls - d0, shots: GN.shots.map(s => [s.p[0], s.p[1], s.p[2], s.v[0], s.v[1], s.v[2], s.t, s.tracer, s.big, s.aimR]), calls: calls.slice(c0), tracers: [tr.n, tr.big, tr.sum], stats: { ...GN.stats } } });
}
dice.restore();
report(writeGolden('ground/armorgunnery.json', { module: 'game/js/units/armor/armorgunnery.js', seed: SEED, cases: [{ name: 'range', input: {}, ops }] }));
