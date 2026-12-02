#!/usr/bin/env node
// Golden traces for game/js/units/naval/leviathan.js buildLeviathan() (the RUNAWAY railgun monitor, RenderKit surface
// on). Rust: native/crates/ngc-models-naval/src/leviathan.rs; test tests/leviathan.rs.
//
//   node tools/golden/models/naval-leviathan.mjs
//
//   build   every object in traverse order (navalgeo.mjs walk), the handles, the mounts, the material table
//   deck    deckHalf, localDeck, waterHalf on a grid
//   anim    tick / turret fire / laser fireBeam steps: the pose of the tree, the bores' opacity and colour, the heat
import { game, writeGolden, report } from '../lib.mjs';
import { setup, walker, pose } from './_support/navalgeo.mjs';
setup();
const L = await game('units/naval/leviathan.js');

const W = walker();
const P = L.buildLeviathan();
const g = P.group;
const objects = W.walk(g);
const list = []; g.traverse(o => list.push(o));
const at = o => (o ? list.indexOf(o) : -1);
const cases = [];
cases.push({ name: 'build', input: {}, output: { objects,
  handles: { hull: at(P.hull), turrets: P.turrets.map(at), barrels: P.turrets.map(t => at(t.userData.barrels)), bores: P.turrets.map(t => at(t.userData.bore)), guns: P.guns.map(at), beams: P.guns.map(x => at(x.userData.beam)) },
  mounts: P.mounts.map(m => ({ kind: m.kind, pos: [m.pos.x, m.pos.y, m.pos.z], dir: [m.dir.x, m.dir.y, m.dir.z], gun: m.gun ?? null, node: at(m.node) })) } });
const zs = []; for (let z = -52; z <= 50; z += 0.25) zs.push(z);
const grid = []; for (let x = -9; x <= 9; x += 0.5) for (let z = -52; z <= 50; z += 1) grid.push([x, z]);
cases.push({ name: 'deck', input: { zs, grid }, output: { half: zs.map(L.deckHalf), water: zs.map(P.waterHalf), localDeck: grid.map(([x, z]) => L.localDeck(x, z)) } });
const STEPS = [['tick', 0.016], ['fire', 0], ['tick', 0.1], ['fire', 2], ['beam', 1, 60], ['tick', 0.05], ['tick', 0.5], ['fire', 1], ['tick', 0.016], ['tick', 2]];
const steps = [];
for (const [fn, a, b] of STEPS) {
  if (fn === 'tick') P.tick(a); else if (fn === 'fire') P.turrets[a].userData.fire(); else P.guns[a].userData.fireBeam(b);
  steps.push({ ...pose(g), heat: P.turrets.map(t => t.userData.heat), bore: P.turrets.map(t => { const m = t.userData.bore.material; return [m.opacity, m.color.r, m.color.g, m.color.b]; }), beamT: P.guns.map(x => x.userData.beamT) });
}
cases.push({ name: 'anim', input: { steps: STEPS }, output: { steps } });
cases.push({ name: 'materials', input: {}, output: { materials: W.matList } });
report(writeGolden('models/naval-leviathan.json', { module: 'units/naval/leviathan.js buildLeviathan', cases }));
