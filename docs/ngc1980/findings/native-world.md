# Findings: ngc/native-world (the world's ground in Rust: air base, roads, towns, farms, islandH)

Branch `ngc/native-world` off `ngc/native` 35246e8 (base merged up to 3435d4a). Crate `native/crates/ngc-world`.
Contract: `docs/ngc1980/NATIVE.md`.

**Status 2026-11-10: goals 1-4 of the brief done.** The air base, `rawH`, the whole lived-in-world network and **`islandH` are at parity** (the f32 bytes of three islandH lattices, 924,376 points over the zone, the bench area and the air base, hash equal to the JS; every road's arrays hash equal); then nav, forest, visibility, damage, the coasts, and world/solid.js with the interiors' plans and doors. 8 new exporters (airbase, net, nav, forest, visibility, damage, solid, coast), all deterministic. Tolerances: EXACT, and DEFAULT / F32 only where a sine or cosine is upstream, as the contract says; no value anywhere is outside them. `cargo test -p ngc-world`: 27 tests, all passing. Exporters `tools/golden/world/<module>.mjs`, goldens `native/golden/world/`.

## Modules

| JS | Lines | Rust | Golden cases | Bit-identical | Bench assertions | Status |
|---|---|---|---|---|---|---|
| world/airbase.js `planAirbase`, `approachObst`, `makeLayout` (no GLSL) + world.js `AIRBASE`, `rawH` | 171 + 3 | src/airbase.rs | 8 (3 sites, 3 x 1,665 query points, rawH 2,804 points) | site, tables, H, keep, toL / toW, onRunway, onPavement, hitBuilding: 100 %; yaw, score, endObst, spot: 100 %; rawH 99.96 % (1 of 2,804 one ulp off: wildH's sines) | airbasebench ground part 5 / 5 (paved flat, blend, outside the zone, approach clear, slots in their hangars); the flight sorties and the mesh budget belong to the flight-model and renderer domains | done |
| world/net.js (all: settlements, routing, profiles, towns, farms, zone villages and links, road beds, platforms, every query) + world.js `islandH` | 603 + 1 | src/net.rs | net.json: a 10-step script (1 fresh generator, query order recorded and replayed): 3 islandH lattices (463,761 + 324,864 + 135,751 points), 19,635 points along roads, 3,300 query points x 5 queries, 3 road graphs, roadPoint, settlementsNear, farmsIn, bedBuckets, the full state (742 roads, 117,707 segments, 3,477 platforms, 424 settlements, 130 farms, 270 nodes) | **islandH f32 lattices: SHA-256 equal to the JS on all three**; every road's xs / zs / ys / s / br arrays SHA-256 equal (742 of 742); queries 100 %; lattice values 99.88-100 % bit-identical (worst 1.4e-15 relative: a sine upstream) | worldbench 6 / 6 (cell cost, grade < 16 %, towns and roads, centrelines on the ground 31 / 4988 as the JS, roadAt, opposite-order determinism) | done |
| world/layout.js (footing, townItems with civic / streetLife / harbour / garden, farmItems with farmyard, polesOf, mastOf, zoneItems) | 363 | src/layout.rs | net.json steps 6-7: zoneItems (17 sites + links), the items of 25 settlements (incl. the 11 zone villages) and 18 farms; poles of the first 400 roads (208 with poles); masts of 289 cells | 100 % of 21,216 item values and 7,226 types / keys | worldpolishbench contents 7 / 7 (towns, pubs, schools, signs, parked cars, harbour gear 13, farmyards 22: the JS counts) | done |
| world.js `createNav` (grid, wet, nearestWater, lineClear, path), `islandAt`, `fleetStart` | 70 | src/nav.rs, src/sites.rs | nav.json: the grid from islandH (128 x 128) and from a synthetic height function (64 x 64, 80 m cells); 900 points, 740 segments, 23 paths; 2,034 islandAt points | 100 % (EXACT: no transcendental inside) | visibilitybench's nav check needs sim/zone.js (another domain): the path check is covered by the golden | done |
| world/forest.js `zoneWood`, `forestTile`, `treeKind`, `scrubTile` + world.js `forestAt` | 61 + 1 | src/forest.rs (forest_at in noise.rs) | forest.json: 3,000 points each for zoneWood / forestAt / treeKind (6 geologies), 11 tiles of forest and scrub replayed in order on one fresh Net (4 zone, 7 wild) | zoneWood, forestAt, treeKind 100 %; tiles 99.95-100 % (worst 3.6e-16: a sine upstream of a height); every tile the same tree count | (forestTile is checked by visibilitybench through chunkgen: goal 4) | done |
| world/visibility.js `LOD`, `smooth`, `drawDistance`, `lodWeights` | 26 | src/visibility.rs | visibility.json: 507 distances / heights, 507 smooth triples | 100 % (EXACT) | - | done |
| world/terrain.js `GEOLOGY`, `geologyOf`, `islandInfo`, `shoreAt`, `beaches`, `beachesOf`, `zoneSurf` (the queries the zone bake port had left) | 45 | src/coast.rs | coast.json: 17 sites, 2,000 shoreAt / zoneSurf points, the 16 beaches | 100 % (tested at Tol::F32: the plan fields have sines upstream) | visibilitybench 6 / 9: the zone and its sites, land masses / reefs / four geologies / the eight beachless sites (KILN 144,400 m2, 7.83-17.76 m as the JS prints), the distance haze, forest tiles repeatable without duplicates, a forest in the wild sample; the landing hards, the fleet route through the zone nav and the chunk geometry need sim/zone.js and buildGeo | done |
| world/damage.js `HP`, `DAMAGE` (dist, hit, set, cond, dead, onChange) | 35 | src/damage.rs | damage.json: 60 synthetic buildings, 1,500 seeded blasts / sets with every result, condition and event | results, conditions, events 100 %; dist and accumulated damage 99.2 % bit-identical (worst 3.0e-16: cos / sin(yaw), pow 1.5) | worldpolishbench damage checks 4 / 6 (the rubble / collider pair needs world/solid.js) | done |
| world/solid.js (all: itemParts, fieldWalls, fieldGate, pierFloors, parapets, the chunk cache and its eviction, near, floor, stairAt, surface, chunkAt, gatesNear, roomsNear, the rebuild after a building is destroyed) + interiors/roomsolid.js + chunkgen.js `chunkContent`, `BUILDINGS`, `bldKey` + townkit.js `bldDims` + parked.js `isDrivableCar` | 249 + 39 + 40 + 20 + 3 | src/solid.rs, src/chunkgen.rs | solid.json: a script on one fresh generator (worldsolidbench's steps): the town's 50 plans, 25 near() queries, a field with its gate, a bridge, 544 floor / stairAt / surface points, roomsNear, a destroyed house and its rebuilt chunk | 100 % of 92,052 values (EXACT where no transcendental: everything matched bit for bit) | worldsolidbench 9 / 9; worldpolishbench rubble pair 2 / 2 | done |
| interiors/rooms.js `planOf` (house, cottage, terrace with shop fits, church, filling station, barn, boat shed, garage, quonset barracks), `hash01`, `doorU`, `shopUnit`, `shopKind`, `floorY`, item frame | 453 | src/rooms.rs | solid.json: 50 town plans + 16 plans of the other types (4 churches, 4 barns, 2 boat sheds, a barracks, a filling station, 4 garages) | 100 % of 5,171 + the town plans' values (walls, floors, ceilings, doors, furniture with options, colliders, lights) | - | done |
| interiors/doors.js `KINDS`, `createDoorWorld` (register, place, leaf, update, open / close / toggle / set, step, near, nearest, events) | 123 | src/doors.rs | solid.json: a house's doors through 28 frames of open / step / close / set, 60 nearest queries; every field gate | 100 % | - | done |

## JS defects carried

1. **net.js zoneNet: the back street's `used` angles read `R.xs[R.xs.length - 3]` (or `[2]`) without the clamp townOf has.** A road of fewer than three points would give `undefined` -> NaN, `Math.min(m, NaN)` = NaN and no back street at that village. Latent: no zone road is that short today. The port reads past-the-end as NaN (`jsutil::at_or_nan`) to keep the behaviour.
2. (Not a defect of the game) **worldbench's determinism check rounds the second process's heights with `toFixed(4)`**, so its "worst 5.0e-5 m" is its own rounding; generated in opposite orders the ground is identical to the bit over its 20,000 probes (measured in the port).

## Left out, and why

- chunkgen.js `buildGeo` / `itemGeo` / `buildChunk` and every model recipe (models.js, townkit.js but `bldDims`, kit.js, arch.js), townkit.js `damageOverlay` / `ruin`: geometry, renderer milestone (M3).
- solid.js takes `ctx.zone()` (life.js world.zone: zoneItems with main.js's terrainH) and listens to DAMAGE; the port takes the zone pieces and a terrainH at construction and the owner calls `Solid::on_destroyed` (no listener registry in the solid). The door registry and the plan cache (module singletons in the JS) are the solid's `doors` / `plans` fields.
- interiors.js (drawing the rooms, punching the doorway), furniture.js (recipes): renderer.

- visibility.js `radialFog`, `lodShader`: shader chunk patches, renderer milestone.

- createNav is given main.js's `terrainH` in the game (islandH + the landing hards of sim/zone.js); the golden builds it from islandH and a synthetic height function. The landing hards are sim/zone.js, not this domain.

- `airbaseFarGLSL` (airbase.js): a GLSL string for the far-land shader: renderer milestone.

## Notes

- **islandH is at parity.** Step order in `tools/golden/world/net.mjs` is part of the golden: the Rust test
  (`tests/net.rs`) replays it on one fresh `Net`. After every step both sides print the counts of roads, segments,
  platforms, clearings, settlements, farms and nodes; they agree at all ten checkpoints.
- **Order dependence is smaller than the JS bench suggests.** worldbench reports "worst 5.0e-5 m" between two processes
  generating in opposite orders; that is its own `toFixed(4)` rounding of the second process's heights. Without the
  rounding the port measures 0.0 m over the same 20,000 probes. The mechanisms that could make a difference (a farm
  track joining whatever roads exist, bucket order deciding ties in `nearestSeg`, the summation order of platforms in
  `bedPads`) are kept as the JS has them; none fired in the bench area.
- The f64 bytes of the lattices differ from the JS's in a few last bits (a platform's `cos(yaw)` / `sin(yaw)`, the
  wild land's hills): 99.88-100 % of the values on the sub-lattices are bit-identical, the worst relative error is
  1.4e-15, and the f32 bytes (what the terrain bake and the renderer store) hash equal.
- `Array.prototype.sort` with a comparator that never answers 0 (`a < b ? -1 : 1`, net.js townOf, layout.js lines)
  is reproduced as V8 runs it (`jsutil::v8_sort`: CountAndMakeRun + BinaryInsertionSort, the single-run case below 64
  elements). layout.js's sort key concatenates a road kind with a Float32 number (`kind + R.xs[1]`): `jsutil::js_num_str`
  prints it as JS does.
- `zoneItems(hf)` takes main.js's `terrainH` in the game (islandH plus the landing hards). The golden uses islandH;
  the port takes any `Fn(&mut Net, x, z)`. It tags the cached village items with `isl` as the JS mutates them.
- layout.js imports `PAL` from world/models.js: only the four palettes the lots draw from are copied (`layout::pal`).
- `polesOf`'s cache is keyed by road key (undefined for every non-link road): the answer is a pure function of the
  road, so the port has no cache.
- Runtime: the whole replay (3 lattices, 924,376 islandH calls, the network round the bench area and the air base)
  runs in 1.7 s in the dev profile; the JS exporter takes 4 s.

- `planAirbase`'s search loops step floats (`t += 0.1` from -0.8, `u += F.u / 5`): the port steps the same way; the
  chosen site's z is -3.55e-13 (t is -1.39e-16 after the accumulation), reproduced to the bit.

## Requests for ngc-core / the workspace (nothing blocking)

- `jsutil::v8_sort` (V8's Array.prototype.sort for < 64 elements, needed wherever the JS sorts with a comparator that
  never answers 0) and `jsutil::js_num_str` (String(number)) are JS semantics, not world code: candidates for
  `ngc_core::jsmath` (or a `jsrt` module). Private to ngc-world for now.
- The tests' running comparison (`tests/common/mod.rs` `Acc`: a tolerance check over heterogeneous records, the
  first mismatches listed) could join ngc-golden next to `compare`.

## For the next agent on this domain

- The `Net` is the JS module state: one per simulation, generated lazily, query order matters (see the net.rs header
  and the net.json script). Other domains call `Net::island_h`, `road_at`, `nearest_road`, `road_graph`,
  `settlements_near`, `farms_in`, `cleared_at`, `clearing_at`, `edge_dist`; `Solid` for colliders and floors.
- Not ported in world/: life.js (traffic and people on the roads: uses the queries above), ambient.js, structures.js
  (the war's buildings), worldworker.js / gfx.js / kit.js / models.js / arch.js / airbasemesh.js and the townkit.js
  recipes (renderer), and main.js's terrainH (islandH + the landing hards of sim/zone.js), which zoneItems, createNav
  and the zone solid are given in the game. sim/zone.js would unlock visibilitybench's last three checks.
- Exporters: `node tools/golden/all.mjs world/`; tests: `cd native && cargo test -j 6 -p ngc-world -- --nocapture`.
