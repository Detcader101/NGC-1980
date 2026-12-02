#!/usr/bin/env node
// Golden traces for the ALBATROSS interior: game/js/interiors/shipint.js createAlbInterior(ship) (the plan: bulkheads,
// decks, inclined ladders, fittings, doors, ladders, punches, the people's places) with its queries, and
// interiors/shipgeo.js buildShipGeo / helmWheelGeo with bridgegear.js bridgeStatic (the plan as world-kit geometry), and
// bridgegear.js createBridgeLive (the live parts: canvas faces by name and size, the telegraph handles) with update().
// Rust: native/crates/ngc-models-naval/src/shipint.rs, shipgeo.rs; test tests/interior.rs.
//
//   node tools/golden/models/naval-interior.mjs
//
// The ship is a carrier at rest at the origin with the model's parts (buildAlbatross: its lifts and island boxes).
// The doors go to doors.js's registry (their state: D.a); the plan records each door's spec.
import { game, writeGolden, report } from '../lib.mjs';
import { setup, walker, pose } from './_support/navalgeo.mjs';
import { geoOut } from './_support/worldgeo.mjs';
setup();
const S = await game('ships.js');
const A = await game('units/naval/albatross.js');
const SI = await game('interiors/shipint.js');
const SG = await game('interiors/shipgeo.js');
const BG = await game('interiors/bridgegear.js');

const parts = A.buildAlbatross(1, { buildTomcat: S.buildTomcat });
const ship = { yaw: 0, p: { x: 0, y: 0, z: 0 }, parts };
const INT = SI.createAlbInterior(ship);
const keyOf = D => [...INT.doors].indexOf(D);
const clean = o => { const r = {}; for (const [k, v] of Object.entries(o)) if (typeof v !== 'function' && k !== 'L' && k !== 'door') r[k] = v; return r; };
const cases = [];
cases.push({ name: 'plan', input: {}, output: {
  walls: INT.walls.map(clean), floors: INT.floors.map(clean), furn: INT.furn.map(f => ({ ...f, o: f.o ? clean(f.o) : null })), crew: INT.crew.map(clean),
  doors: INT.doors.map(D => clean(D.d)), ladders: INT.ladders.map(clean), punches: INT.punches.map(p => ({ ...clean(p), door: p.door ? keyOf(p.door) : -1 })),
  zones: INT.zones, wheelAt: INT.wheelAt,
} });
const g = SG.buildShipGeo(INT).build(), w = SG.helmWheelGeo().build();
cases.push({ name: 'geometry', input: {}, output: { ship: geoOut(g), wheel: geoOut(w) } });
// the queries on a grid through the island and the hangar
const pts = [];
for (let x = 6; x <= 15; x += 0.37) for (let z = -4; z <= 16; z += 0.41) for (const y of [8.0, 8.5, 11.3, 14.5, 17.2, 21.5, 23.5]) pts.push([+x.toFixed(4) + 0, y, +z.toFixed(4) + 0]);
for (let x = -14.5; x <= 14.5; x += 1.3) for (let z = -36; z <= 51; z += 2.3) for (const y of [4.25, 5.5, 7.6]) pts.push([+x.toFixed(4) + 0, y, +z.toFixed(4) + 0]);
const hatch = INT.hatch;
const q = () => pts.map(([x, y, z]) => { const f = INT.floorAt(x, y, z); return [INT.zoneOf(x, y, z), f === undefined ? null : f === -Infinity ? 'ninf' : f, INT.stairAt(x, y, z)]; });
const q0 = q(); hatch.a = 1; const q1 = q(); hatch.a = 0;
const b0 = INT.boxes().map(b => b.slice());
parts.lifts[2].y = 4.25; for (const D of INT.doors) D.a = 1;
const b1 = INT.boxes().map(b => b.slice());
cases.push({ name: 'queries', input: { pts }, output: { shut: q0, hatchOpen: q1, boxesShut: b0, boxesOpen: b1 } });
// bridgegear.js createBridgeLive: the live parts (canvas faces, the lee helm's handles, the diffusers) and update()
{
  const W = walker(), L = BG.createBridgeLive(INT), list = []; L.group.traverse(o => list.push(o));
  const objects = W.walk(L.group), steps = [];
  const STEPS = [[0.1, 0.5], [0.25, -0.3], [0.016, 2], [0.5, null]];
  for (const [dt, tel] of STEPS) { L.update(null, dt, 1.0, tel === null ? null : { telV: tel, helmV: 0 }, false); steps.push(pose(L.group)); }
  cases.push({ name: 'bridgeLive', input: { steps: STEPS }, output: { objects, materials: W.matList, eot: L.eot.map(p => list.indexOf(p)) , faces: Object.entries(L.faces).flatMap(([k, f]) => (Array.isArray(f) ? f : [f]).map(ff => [k, list.indexOf(ff.mesh), ff.W, ff.H])), steps } });
}
report(writeGolden('models/naval-interior.json', { module: 'interiors/shipint.js, shipgeo.js, bridgegear.js', cases }));
