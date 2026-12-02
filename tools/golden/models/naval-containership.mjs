#!/usr/bin/env node
// Golden traces for game/js/units/naval/containership.js buildContainerShip() (the RUNAWAY supply ship, RenderKit
// surface on). Rust: native/crates/ngc-models-naval/src/containership.rs; test tests/containership.rs.
//
//   node tools/golden/models/naval-containership.mjs
//
//   build   every object in traverse order (navalgeo.mjs walk), the containers' instance matrices and colours (the
//           Float32 arrays in full), the handles, the material table
//   deck    deckHalf, localDeck, waterHalf on a grid
//   anim    fireBeam and tick: the pose of the tree
import { game, writeGolden, report } from '../lib.mjs';
import { setup, walker, pose } from './_support/navalgeo.mjs';
setup();
const C = await game('units/naval/containership.js');

const W = walker();
const P = C.buildContainerShip();
const g = P.group;
const objects = W.walk(g);
const list = []; g.traverse(o => list.push(o));
const at = o => (o ? list.indexOf(o) : -1);
const bm = g.getObjectByName('containers');
const cases = [];
cases.push({ name: 'build', input: {}, output: { objects,
  containers: { at: at(bm), count: bm.count, m: Array.from(bm.instanceMatrix.array), c: Array.from(bm.instanceColor.array) },
  handles: { hull: at(P.hull), guns: P.guns.map(at), beams: P.guns.map(x => at(x.userData.beam)) },
  mounts: P.mounts.map(m => ({ kind: m.kind, pos: [m.pos.x, m.pos.y, m.pos.z], dir: [m.dir.x, m.dir.y, m.dir.z] })) } });
const zs = []; for (let z = -42; z <= 42; z += 0.25) zs.push(z);
const grid = []; for (let x = -8; x <= 8; x += 0.4) for (let z = -42; z <= 42; z += 0.7) grid.push([+x.toFixed(4) + 0, +z.toFixed(4) + 0]);
cases.push({ name: 'deck', input: { zs, grid }, output: { half: zs.map(C.deckHalf), water: zs.map(P.waterHalf), localDeck: grid.map(([x, z]) => C.localDeck(x, z)) } });
const STEPS = [['tick', 0.016], ['beam', 0, 80], ['tick', 0.05], ['tick', 0.05]];
const steps = [];
for (const [fn, a, b] of STEPS) { if (fn === 'tick') P.tick(a); else P.guns[a].userData.fireBeam(b); steps.push({ ...pose(g), beamT: P.guns.map(x => x.userData.beamT) }); }
cases.push({ name: 'anim', input: { steps: STEPS }, output: { steps } });
cases.push({ name: 'materials', input: {}, output: { materials: W.matList } });
report(writeGolden('models/naval-containership.json', { module: 'units/naval/containership.js buildContainerShip', cases }));
