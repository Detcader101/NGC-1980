#!/usr/bin/env node
// Golden for game/js/units/wheeled/vehicleguns.js (createMountedGun, createGunRounds) on the ground host's stub world
// 'interior' (_support/groundworld.mjs: its terrain, the ALBATROSS's deck, the tree grid for GR.treeHit) and a stub war
// (three targets as spheres: hitTest / damage), Math.random = mulberry32(seed). A script of frames: an M60 and an M2
// fire bursts from points round the targets, the trees, the deck and over the sea, reload, run dry, are resupplied;
// each frame records the guns, the rounds' count and every 10th frame all of them, the impact log, the hits, the
// damage calls and the effects. Rust side: native/crates/ngc-ground/src/wheeled/vehicleguns.rs, test
// tests/vehicleguns_golden.rs.   node tools/golden/ground/vehicleguns.mjs
import { game, writeGolden, report, sampler, seedRandom, useThree } from '../lib.mjs';
import { terrainH, makeWorld } from './_support/groundworld.mjs';

useThree();
const { createMountedGun, createGunRounds, GUN } = await game('units/wheeled/vehicleguns.js');

const SEED = 31337, R = sampler(SEED);
const RW = sampler(4242); RW.crafts = []; RW.extra = [];
const W = makeWorld('interior', RW);   // the same world as ground.json's 'interior' case
const TARGETS = [{ kind: 'wasp', x: 40, y: terrainH(40, 20) + 1.5, z: 20, r: 1.8 }, { type: 'strider', x: -30, y: terrainH(-30, -40) + 3, z: -40, r: 2.5 }, { x: 10, y: 25, z: 60, r: 3 }];
const calls = [];
const war = {
  deckY: (x, z, side) => W.war.deckY(x, z),
  hitTest: (x, y, z, side, rad) => { for (const t of TARGETS) if ((x - t.x) * (x - t.x) + (y - t.y) * (y - t.y) + (z - t.z) * (z - t.z) < (t.r + rad) * (t.r + rad)) return t; return null; },
  damage: (t, d, side) => calls.push(['damage', TARGETS.indexOf(t), d, side]),
};
const fx = { impact: (x, y, z, where) => calls.push(['impact', x, y, z, where]) };
const scene = { add() {} };
const ROUNDS = createGunRounds({ scene, war, fx, terrainH, GR: W.GR });
const dice = seedRandom(SEED);
const guns = [createMountedGun(GUN.M60), createMountedGun(GUN.M2)];
const gunOut = g => [g.belt, g.boxes, g.cd, g.reloadT, g.heat, g.n, g.flash];
const ops = [];
const shooters = [[0, 0], [20, 10], [-60, 300], [-700, 280], [-10, -20]];
for (let f = 0; f < 600; f++) {
  const dt = R.pick([1 / 60, 1 / 60, 1 / 30, 0.05]), shots = [], d0 = dice.calls, c0 = calls.length;
  for (let gi = 0; gi < 2; gi++) {
    const g = guns[gi], s = shooters[Math.floor(f / 120)], muz = [s[0] + R.range(-2, 2), (s[0] < -500 ? 12 : Math.max(terrainH(s[0], s[1]), 0)) + 2.2, s[1] + R.range(-2, 2)];
    const tg = R.pick([...TARGETS, { x: muz[0] + R.range(-50, 50), y: muz[1] - R.range(0, 4), z: muz[2] + R.range(-50, 50) }]);
    const dx = tg.x - muz[0], dy = tg.y - muz[1] + R.range(-0.5, 1), dz = tg.z - muz[2], l = Math.hypot(dx, dy, dz), dir = [dx / l, dy / l, dz / l];
    const carrier = [R.range(-3, 3), 0, R.range(-3, 3)], trigger = ((f + gi * 40) % 90) < 60 && R() < 0.95;
    const pre = { reload: false, resupply: false };
    if (f % 97 === 50) pre.reload = g.reload();
    if (f === 400) { g.resupply(); pre.resupply = true; }
    const n = g.update(dt, trigger, muz, dir, carrier, ROUNDS);
    shots.push({ args: { trigger, muz, dir, carrier, pre }, n, gun: gunOut(g) });
  }
  ROUNDS.update(dt);
  ops.push({ args: { dt, f, guns: shots.map(s => s.args) },
    out: { n: shots.map(s => s.n), guns: shots.map(s => s.gun), dice: dice.calls - d0, count: ROUNDS.rounds.length, rounds: f % 10 === 0 ? ROUNDS.rounds.map(b => [b.x, b.y, b.z, b.vx, b.vy, b.vz, b.t, b.tracer]) : null,
      hits: ROUNDS.hits, fired: ROUNDS.fired, calls: calls.slice(c0), log: ROUNDS.log.length ? ROUNDS.log[ROUNDS.log.length - 1] : null } });
}
dice.restore();
report(writeGolden('ground/vehicleguns.json', { module: 'game/js/units/wheeled/vehicleguns.js', seed: SEED, cases: [{ name: 'bursts', input: { targets: TARGETS.map(t => [t.x, t.y, t.z, t.r, t.kind || t.type || null]) }, ops }] }));
