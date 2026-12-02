#!/usr/bin/env node
// Golden for game/js/units/wheeled/wheeledenv.js (createWorldEnv: the world as vehiclefm.js sees it) on the ground
// host's stub world 'interior' (_support/groundworld.mjs) with a stub WORLD: a straight road along z = 50 (tarmac, a
// lane stretch, a dirt stretch, a stretch with no surface, a bridge 30 m up), a town square disc, buildings and posts
// near, another vehicle near, shipNear. Vehicles stand on land, roads, the bridge and under it, the cliff, the
// ALBATROSS's deck by her island, by a shaft, in the shallows, by buildings and crafts; each frame(V) is followed by
// env queries (ground, water, collide) round the vehicle, the vehicle's height changing between them (yNow).
// Rust side: native/crates/ngc-ground/src/wheeled/wheeledenv.rs, test tests/wheeledenv_golden.rs.
//   node tools/golden/ground/wheeledenv.mjs
import { game, writeGolden, report, sampler } from '../lib.mjs';
import { HOLES, terrainH, makeWorld, CARRIER, fin } from './_support/groundworld.mjs';
import { BRIDGE_Y, worldOf } from './_support/wworld.mjs';

const { createWorldEnv } = await game('units/wheeled/wheeledenv.js');

const T = terrainH;

function run(seed) {
  const R = sampler(seed); R.crafts = []; R.extra = [];
  const W = makeWorld('interior', R), { GR, war, units } = W, ALB = units[0];
  const WE = createWorldEnv({ GR, terrainH, holes: HOLES, world: worldOf(war) });
  const fs = (u, lx, ly, lz) => GR.fromShip(u, lx, ly, lz, { x: 0, y: 0, z: 0 });
  const deckAt = (lx, lz) => { const w = fs(ALB, lx, 0, lz); return [w.x, GR.deckH(w.x, w.z), w.z]; };
  const spots = [
    [10, T(10, 10), 10], [0, T(0, 50) + 0.14, 50], [-200, T(-200, 50), 51], [400, T(400, 50), 49], [-400, T(-400, 50), 50],
    [230, BRIDGE_Y + 0.2, 50], [232, T(232, 50), 52], [299, T(299, -250), -250], [301, T(301, -250), -250],
    deckAt(0, -20), deckAt(CARRIER.TOWER_X - 5, CARRIER.TOWER_Z), deckAt(-12, 50), [120, T(120, -77), -77], [497, T(497, 0), 0],
    [80, T(80, 12), 12], [12, T(12, 30), 30], [0, T(0, -100), -100], [-15, T(-15, -22), -22], [30, T(30, 57), 57],
    [20.5, T(20.5, -20.6), -20.6], [-40, T(-40, -57), -57], [30, T(30, 120), 120], [-482, T(-482, -100), -100], [-470, T(-470, -100), -100],
  ];
  const ops = [];
  for (let vi = 0; vi < spots.length; vi++) {
    const [x, y, z] = spots[vi];
    const V = { sim: { pos: [x, y, z], vel: [R.range(-12, 12), 0, R.range(-12, 12)], spec: { dims: { L: R.pick([3.4, 6.7]) } } }, self: R.pick([null, 11, 21]) };
    const env = WE.forVehicle(V);
    for (let f = 0; f < 3; f++) {
      V.sim.pos[0] += R.range(-1, 1); V.sim.pos[2] += R.range(-1, 1);
      WE.frame(V);
      ops.push({ op: 'frame', args: { pos: [...V.sim.pos], vel: V.sim.vel, L: V.sim.spec.dims.L, self: V.self },
        out: { near: V.near, boxes: V.boxes.length, circles: V.circles.length, others: V.others ? V.others.map(b => b.def.id) : null, onBridge: V.onBridge, bridgeRoad: V.bridgeRoad ? [V.bridgeRoad.y, V.bridgeRoad.s, V.bridgeRoad.hw] : null, shipNear: V.shipNear, deckLevel: V.deckLevel ?? null } });
      const y0 = V.sim.pos[1];
      for (let k = 0; k < 40; k++) {
        V.sim.pos[1] = y0 + R.pick([0, 0, 0, R.range(-4, 4)]);
        const px = V.sim.pos[0] + R.range(-5, 5), pz = V.sim.pos[2] + R.range(-5, 5);
        const g = env.ground(px, pz, {});
        const water = env.water(px, pz);
        const cy = V.sim.pos[1] + R.range(-0.5, 1.5), r = R.pick([0.3, 0.45, 0.6]);
        const c = env.collide(px, cy, pz, r, {});
        ops.push({ op: 'query', args: { y: V.sim.pos[1], x: px, z: pz, cy, r },
          out: { g: [g.h, g.nx, g.ny, g.nz, g.surf, g.vx, g.vy, g.vz, g.mu], deck: V._deck, water: fin(water),
            c: c ? { depth: c.depth, n: [c.nx, c.ny, c.nz, c.vx, c.vy, c.vz], mu: c.mu, id: typeof c.id === 'object' ? 'def:' + c.id.id : c.id } : null } });
      }
      V.sim.pos[1] = y0;
    }
  }
  const st = WE.stats();
  ops.push({ op: 'stats', args: null, out: [st.cells, st.hitRate] });
  return { name: 'interior', input: { seed }, ops };
}

report(writeGolden('ground/wheeledenv.json', { module: 'game/js/units/wheeled/wheeledenv.js', cases: [run(4242)] }));
