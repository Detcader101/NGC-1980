#!/usr/bin/env node
// Golden for game/js/units/wheeled/wheeledworld.js (createWorldObstacles: the WORLD's buildings, trees and posts a
// vehicle runs into, the kerbside and garden cars) on the lived-in world's generator (world/net.js, layout.js), the
// ground = world.js islandH, no zone items. A script on one fresh generator: near() along a drive through the village
// s3_0, the hamlet s3_1 and the farms round them (net.js ensure() first, as the chunk streamer has done in the game),
// parkedCars() on the way, the grid's size at the end.
// Rust side: native/crates/ngc-ground/src/wheeled/wheeledworld.rs, test tests/wheeledworld_golden.rs.
//   node tools/golden/ground/wheeledworld.mjs
import { game, writeGolden, report, sampler } from '../lib.mjs';

const W = await game('world.js');
const N = await game('world/net.js');
const { createWorldObstacles } = await game('units/wheeled/wheeledworld.js');
const hf = (x, z) => W.islandH(x, z);
const R = sampler(1980);
const WO = createWorldObstacles({ terrainH: hf });
const ops = [];
let x = 5605, z = 268;   // the village s3_0, then (step 100) the hamlet s3_1
for (let k = 0; k < 160; k++) {
  if (k % 40 === 39) { const r = R.pick([60, 150, 400]); ops.push({ op: 'parkedCars', args: [x, z, r], out: WO.parkedCars(x, z, r).map(c => [c.key, c.x, c.z, c.y, c.yaw, c.kind, c.paint]) }); }
  N.ensure(x, z);   // the chunk streamer has built the net round the vehicle (the game's main loop does it)
  const r = R.pick([4, 8, 14]);
  const n = WO.near(x, z, r);
  ops.push({ op: 'near', args: [x, z, r], out: { boxes: n.boxes.map(b => [b.x, b.z, b.yaw, b.hw, b.hl, b.y0, b.y1, b.id]), circles: n.circles.map(c => [c.x, c.z, c.r, c.y0, c.y1, c.id]) } });
  x += R.range(-22, 25); z += R.range(-22, 25);
  if (k === 99) { x = 5799; z = 2797; }
}
ops.push({ op: 'count', args: null, out: WO.count });
report(writeGolden('ground/wheeledworld.json', { module: 'game/js/units/wheeled/wheeledworld.js', cases: [{ name: 'drive', input: { seed: 1980 }, ops }] }));
