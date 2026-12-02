#!/usr/bin/env node
// Golden traces for the rest of game/js/world/terrain.js's queries: geologyOf, islandInfo, shoreAt, beaches, zoneSurf.
// Rust side: native/crates/ngc-world/src/coast.rs; test tests/coast.rs (with visibilitybench's terrain checks).
//   node tools/golden/world/coast.mjs
import { game, sampler, writeGolden, report } from '../lib.mjs';

const W = await game('world.js');
const T = await game('world/terrain.js');
const SEED = 19800117, r = sampler(SEED), cases = [];
cases.push({ name: 'islandInfo', input: {}, output: { v: W.ISLANDS.map(I => { const i = T.islandInfo(I); return [i.name, i.geology, i.plateau, i.coast ? i.coast.kind : '', i.coast ? i.coast.s : 0]; }) } });
const pts = []; for (let i = 0; i < 2000; i++) pts.push([r.range(-2800, 2800), r.range(-2800, 2800), r.pick([50, 200, 600])]);
cases.push({ name: 'shoreAt', input: { xzr: pts }, output: { v: pts.map(([x, z, rr]) => { const s = T.shoreAt(x, z, rr); return s ? [s.island.id, s.s, s.beach, s.kind] : null; }) } });
cases.push({ name: 'zoneSurf', input: { xz: pts.map(p => p.slice(0, 2)) }, output: { v: pts.map(([x, z]) => T.zoneSurf(x, z)) } });
cases.push({ name: 'beaches', input: {}, output: { v: T.beaches().map(B => ({ i: B.I.id, name: B.name, main: B.main, x: B.x, z: B.z, fx: B.fx, fz: B.fz, grade: B.grade, u0: B.u0, w: B.w, u1: B.u1, runIn: B.runIn, yaw: B.yaw, bx0: B.bx0, bx1: B.bx1, bz0: B.bz0, bz1: B.bz1, y10: B.y(10), at: B.at(5, 2) })) } });
report(writeGolden('world/coast.json', { module: 'world/terrain (coasts)', seed: SEED, cases }));
