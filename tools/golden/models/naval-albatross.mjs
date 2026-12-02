#!/usr/bin/env node
// Golden traces for game/js/units/naval/albatross.js buildAlbatross(1, { buildTomcat }) (the carrier as ships.js
// builds it, RenderKit surface on), with cv41plan.js and the deck geometry contract. Rust:
// native/crates/ngc-models-naval/src/albatross.rs; test tests/albatross.rs.
//
//   node tools/golden/models/naval-albatross.mjs
//
//   build    every object in traverse order (navalgeo.mjs walk: name, type, parent, visible, render order, matrixWorld,
//            geometry digest, material index, instances) and the material table. The deck crew (deckcrew.js: figures,
//            another agent's port) is stubbed: its group is empty and the placements the carrier hands it are recorded.
//            The parked Hornet's geometry is jetmodel.js baked (the jets port): recorded, not compared.
//   places   the named places: island boxes, ladders, elevators and their consoles, the mounts, the crew placements,
//            the tug, the parked aircraft's footprints (heightField), the points war.js reads (funnel, bow, stern)
//   deck     the deck's outline and edges as the model has them (deckOutline, deckEdge, deckHalf, waterHalf,
//            islandFloor, localDeck, landAt, landCentreX, cv41Edge on a grid) and hullRings
//   anim     a script of tick / setJBD / lift calls: after each the pose of the tree, the lift lamps' colours, the lifts,
//            the tug, the JBD
import { game, writeGolden, report, sha256, leBytes } from '../lib.mjs';
import { setup, walker, pose } from './_support/navalgeo.mjs';
import { geoDigest } from './_support/digest.mjs';
setup();
const S = await game('ships.js');
const A = await game('units/naval/albatross.js');
const PLAN = await game('units/naval/cv41plan.js');

const W = walker();
const P = A.buildAlbatross(1, { buildTomcat: S.buildTomcat });
const g = P.group;
const objects = W.walk(g, { skipGeo: o => /hornet/.test(o.name) });
const list = []; g.traverse(o => list.push(o));
const at = o => (o ? list.indexOf(o) : -1);
const cases = [];
const handles = {
  hull: at(P.hull), deck: at(P.deck), tower: at(P.tower), band: at(P.band), dish: at(P.dish), sps48: at(P.sps48), lamp: at(P.lamp), jbd: at(P.jbd),
  crew: at(P.crew.group), guns: P.guns.map(at), gunYaw: P.guns.map(x => at(x.userData.yaw)), gunPitch: P.guns.map(x => at(x.userData.pitch)),
  lifts: P.lifts.map(L => ({ grp: at(L.grp), lamp: at(L.lamp) })),
  named: Object.fromEntries(list.filter(o => o.name).map(o => [o.name, at(o)])),
};
cases.push({ name: 'build', input: { side: 1, buildTomcat: true }, output: { objects, handles } });

const crew = globalThis.__crewCalls.at(-1);
const v3 = v => [v.x, v.y, v.z];
const fp = f => ({ x0: f.x0, z0: f.z0, nx: f.nx, nz: f.nz, cell: f.cell, r: f.r, sha: sha256(leBytes(f.h)), h: Array.from(f.h) });
cases.push({ name: 'places', input: {}, output: {
  ALB: A.ALB, ANGLED: A.ANGLED, ELEVATORS: A.ELEVATORS, LIFT_UP: A.LIFT_UP, LIFT_DOWN: A.LIFT_DOWN, ISLAND_BOXES: A.ISLAND_BOXES,
  ladders: P.ladders.map(L => ({ ...L })),
  mounts: P.mounts.map(m => ({ kind: m.kind, pos: v3(m.pos), dir: v3(m.dir), gun: m.gun, arc: m.arc })),
  crew: { seed: crew.seed, members: crew.members },
  lifts: P.lifts.map(L => ({ i: L.i, sd: L.sd, cx: L.cx, cz: L.cz, con: L.con, y: L.y, target: L.target, v: L.v })),
  parked: P.parked.map(p => ({ x: p.x, z: p.z, c: p.c, s: p.s, base: p.base(), fp: /hornet/.test('') ? null : fp(p.fp) })),
  funnel: v3(P.funnel), bow: v3(P.bow), stern: v3(P.stern), waterline: P.waterline, halfW: P.halfW,
} });

// the deck as the model has it
const zs = []; for (let z = -70; z <= 64; z += 0.25) zs.push(z);
const xs = []; for (let x = -30; x <= 30; x += 0.5) xs.push(x);
const grid = []; for (const x of xs) for (let z = -70; z <= 64; z += 1.5) grid.push([x, z]);
const tgrid = []; for (let tx = -4; tx <= 3.2; tx += 0.1) for (let tz = -9.5; tz <= 10.5; tz += 0.25) tgrid.push([+tx.toFixed(4) + 0, +tz.toFixed(4) + 0]);
const uv = []; for (let u = -8; u <= 8; u += 2) for (let v = -60; v <= 70; v += 7.5) uv.push([u, v]);
cases.push({ name: 'deck', input: { zs, grid, tgrid, uv }, output: {
  outline: A.deckOutline(), outlineInset: A.deckOutline(0.35),
  half: zs.map(A.deckHalf), edge: zs.map(z => A.deckEdge(z)), water: zs.map(A.waterHalf), cv41: zs.map(PLAN.cv41Edge), centre: zs.map(A.landCentreX),
  islandFloor: tgrid.map(([x, z]) => A.islandFloor(x, z)), localDeck: grid.map(([x, z]) => A.localDeck(x, z)), landAt: uv.map(([u, v]) => A.landAt(u, v)),
  rings: A.hullRings(),
} });

// the animation
const STEPS = [
  ['tick', 0.016, 0.1, 100], ['lift', 0, 'down'], ['tick', 0.5, 0.6, 100], ['tick', 0.5, 1.1, 100], ['setJBD', 1, 0.1], ['setJBD', 1, 0.1],
  ['tick', 0.25, 1.35, 300], ['lift', 1, 'toggle'], ['lift', 2, 'up'], ['tick', 2, 3.35, 500], ['setJBD', 0.5], ['tick', 5, 8.35, 100],
  ['tick', 3, 11.35, 449], ['lift', 0, 'up'], ['setJBD', -1, 0.5], ['tick', 0.033, 11.383, 20], ['tick', 0.6, 11.983, 20], ['lift', 1, 'toggle'],
  ['tick', 0.016, 12.0, 0], ['tick', 1.0, 13.0, 0], ['setJBD', 0.3, 0.016], ['tick', 0.1, 13.1, 451], ['tick', 0, 13.1, 0],
];
const steps = [];
for (const [fn, a, b, c] of STEPS) {
  let ret = null;
  if (fn === 'tick') P.tick(a, b, c); else if (fn === 'setJBD') P.setJBD(a, b); else ret = P.lift(a, b);
  const ps = pose(g);
  steps.push({ ret, vis: ps.vis, world: ps.world, lamps: P.lifts.map(L => [L.lamp.material.color.r, L.lamp.material.color.g, L.lamp.material.color.b]),
    lifts: P.lifts.map(L => [L.y, L.target, L.moving]), jbdK: P.jbdK, crewUpdates: crew.updates });
}
cases.push({ name: 'anim', input: { steps: STEPS }, output: { steps } });
cases.push({ name: 'materials', input: {}, output: { materials: W.matList } });

report(writeGolden('models/naval-albatross.json', { module: 'units/naval/albatross.js buildAlbatross', cases }));
