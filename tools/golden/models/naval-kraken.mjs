#!/usr/bin/env node
// Golden traces for game/js/units/naval/kraken.js buildKraken() (the RUNAWAY carrier, RenderKit surface on). Rust:
// native/crates/ngc-models-naval/src/kraken.rs; test tests/ships.rs.
//
//   node tools/golden/models/naval-kraken.mjs
//
//   build   every object in traverse order (navalgeo.mjs walk) with the instanced drones' matrices, the handles, the
//           material table
//   deck    localDeck on a grid, hullHalf
//   anim    tick(dt, t) steps (the beacon) and fireBeam on the lasers: the pose of the tree after each
import { game, writeGolden, report, sha256, leBytes } from '../lib.mjs';
import { setup, walker, pose } from './_support/navalgeo.mjs';
setup();
const K = await game('units/naval/kraken.js');

const W = walker();
const P = K.buildKraken();
const g = P.group;
const objects = W.walk(g);
const list = []; g.traverse(o => list.push(o));
const at = o => (o ? list.indexOf(o) : -1);
const inst = list.filter(o => o.isInstancedMesh).map(o => ({ at: at(o), count: o.count, m: Array.from(o.instanceMatrix.array) }));
const cases = [];
cases.push({ name: 'build', input: {}, output: { objects, instances: inst,
  handles: { hull: at(P.hull), deck: at(P.deck), tower: at(P.tower), band: at(P.band), dish: at(P.dish), lamp: at(P.lamp), guns: P.guns.map(at), gunYaw: P.guns.map(x => at(x.userData.yaw)), gunPitch: P.guns.map(x => at(x.userData.pitch)), beams: P.guns.map(x => at(x.userData.beam)) },
  mounts: P.mounts.map(m => ({ kind: m.kind, pos: [m.pos.x, m.pos.y, m.pos.z], dir: [m.dir.x, m.dir.y, m.dir.z], gun: m.gun })) } });
const grid = []; for (let x = -24; x <= 18; x += 0.5) for (let z = -67; z <= 61; z += 1) grid.push([x, z]);
cases.push({ name: 'deck', input: { grid }, output: { localDeck: grid.map(([x, z]) => K.localDeck(x, z)) } });
const STEPS = [['tick', 0.016, 0.3], ['fire', 2, 140], ['tick', 0.05, 0.6], ['fire', 3, 0.4], ['tick', 0.05, 0.65], ['tick', 0.016, 1.2], ['tick', 0.5, 2.3]];
const steps = [];
for (const [fn, a, b] of STEPS) {
  if (fn === 'tick') P.tick(a, b); else P.guns[a].userData.fireBeam(b);
  steps.push({ ...pose(g), beamT: P.guns.map(x => x.userData.beamT ?? null) });
}
cases.push({ name: 'anim', input: { steps: STEPS }, output: { steps } });
cases.push({ name: 'materials', input: {}, output: { materials: W.matList } });
report(writeGolden('models/naval-kraken.json', { module: 'units/naval/kraken.js buildKraken', cases }));
