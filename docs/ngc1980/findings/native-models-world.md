# Findings: ngc/native-models-world (the built world as data; crate ngc-models-world)

Branch `ngc/native-models-world` off `ngc/native` a5002587. Brief: `docs/ngc1980/native-briefs/common.md` + `models.md`
+ `models-world.md`. Crate `native/crates/ngc-models-world` (engine-free: ngc-core, ngc-geo, ngc-world). Exporters
`tools/golden/models/world-*.mjs` (shared digest `tools/golden/models/_support/worldgeo.mjs`), goldens
`native/golden/models/world-*.json`, tests `native/crates/ngc-models-world/tests/`. Run:
`node tools/golden/all.mjs models/world-`, then `cd native && cargo test -j 6 -p ngc-models-world -- --nocapture`.

## Status

| Goal | JS file (lines) | Rust | Golden cases | Bit-identical | Status |
|---|---|---|---|---|---|
| 1 | world/gfx.js (55): worldMaterial, groundMaterial, geoFrom | src/gfx.rs | world-gfx.json: the 12 materials life.js makes (zone and streamed chunk: sN sF gN gF sD ruins), 5 option variants, geoFrom on a weathered kit build | materials: class, vertex colours, side, polygon offset, program cache key equal; geoFrom: every attribute hash-equal, bounding sphere exact | done |
| 1 | world/models.js (372): every recipe, PAL, C, roofHex | src/models.rs | world-models.json: 372 cases | **646 / 646 Geo builds hash-equal** (see below) | done |
| 1 | world/arch.js (346): trim, faceL, boxA, wallZ, reveal, bar, windowA, doorA, doorHood, roofGable, roofHip, stackA, rowPos, facade, styleOf, quoins, AC, h01 | src/arch.rs | through every building case + 7 direct cases (all window styles, door kinds, hoods, roof options, stacks, quoins, a wall with an edge hole), styleOf on 20 seeds x kinds, rowPos | in the 646 above; styleOf choices identical, its colours within Tol::DEFAULT (col()'s pow) | done |
| 2 | world/chunkgen.js (275): buildGeo, buildChunk, roadRibbons, disc, visHeight, field, tree (NAT_TREES), itemGeo (every item type), pole, natTreesOut, DETAIL; life.js's zone pieces (the content at start), applyRuins / collapse, the stream / evict / LOD band rules | src/chunkgen.rs | world-chunks.json: a script on one fresh generator: the whole control zone at start (37 pieces: 17 sites and 20 link roads) then 11 streamed chunks (a town with harbour and bridges, a big town, a village with its farm, a farm, a harbour hamlet, a bridge in a wood, a radio mast, a chunk inside the zone, the village with the architecture off and with nature off, a wood with cone trees) and the town's ruins twice | **242 / 242 Geo builds hash-equal**, wires / forest / kinds / scrub / village-tree arrays hash-equal, collapsed buffers hash-equal; dyn and building records 9,753 values 99.99 % bit-identical (1 at 1 ulp: a cos / sin of a yaw), the road count after every step equal | done |
| 3 | world/airbasemesh.js (521) buildAirbase, RenderKit surface on: pavement, markings (joints, rubber, stripes, designators, aiming point, touchdown bars, chevrons, taxiway lines, hold-short, lead-ins), buildings (the hangar, the SR-71 barn, offices, fire station, shops, tower with real openings; tanks; bin revetments; the gate's sandbags; the bund), fixtures (edge / threshold / ALSF-1 / VASI / taxiway lamps' cans, windsocks, distance signs, floodlight towers, ground equipment, fence posts and barbed wire), the chain-link fence, the lamps; + structures.js bagWall / bag / triO / bagCols | src/airbasemesh.rs, src/structures.rs (part) | world-airbase.json: the six scene objects of WESTGATE AFB (geometry digest of every attribute, bounding sphere, material, the lamps' instances) and the light count | **every attribute of the 6 objects hash-equal** (pavement, markings, buildings, fixtures, fence, the lamp sphere), instance matrices and colours (Float32) hash-equal, 790 lamps, spheres within Tol::DEFAULT | done (the classic ?rk=0 building boxes not ported) |
| 4 | world/structures.js (1,139), all of it: the shared kit (bag, bagWall, bagCols, triO / quadO, sandbags, floodlight fine / classic, pipe, seam, windowF, doorF, cabinF, smoothData, lodMesh, coarse / FINE), the materials (solid = worldSurface concrete, glow, glowDead, flagW), and the site dressing life.js builds: buildPadDressing, buildShaftCollar (with its far level of detail), buildRWPylon; **buildFactionStructure** (the scaffold: the 1980 site with its classic far LOD, the RUNAWAY style, ruins, damage, shards, the team / flag / glow materials, `setSide` / `onHp` / `setState` / `tick`, the `siteSeed` counter) with the **HQ** (buildHQ classic and fine, rwHQ) the **fuel farm** (buildFuel classic and fine, tankF, valveF, flange, ring, rwFuel) the **depot** (`factory`: buildDepot classic and fine, quonsetF, the classic quonset, rwFab with its gantry arm) and the **radar site** (buildRadar classic and fine: the TPS-43 trailer, radome, shelters, cables, the turning reflector with its chain-link mesh `Net` and the baked alpha texture `chainMat`, rwSpire with its ring); **buildAASite** (the dug-in revetments and the machine plates round each pad, its ground an argument), **buildFence** (`FactionStructure::add_fence`: the perimeter fence and gate, chain-link, stepping round the pad, AA slots and neighbours; its ground and island as arguments) and the 1980 kit they use (jeep, M35, Land Rover fine and classic, drums, crates, camo net, generator, berm, bermFine, wedgeWall, sphere, slab, hexPlinth, shard, sentryBox, latticeMast) | src/structures.rs | world-structures.json: pad dressing r0 8.5 and 12, shaft collar holeR 9 and 6.5, the pylon; the HQ, the fuel farm, the depot, the radar on sides 0, 1, 2 (siteSeed 1 to 12 of a fresh counter) with a 16-step script each (tick, onHp, setState, setSide: visibility, world matrices, team and glow colours, state); the AA sites round three pads (HOME ISLAND, a cave island, the sixth) on islandH, shown for each side; the fences of an HQ and a radar site on HOME ISLAND (siteSeed 13, 14) | **279 / 279 meshes hash-equal** (smoothed normals and the chain mesh's computed normals included; the chain texture's bytes hash-equal), world matrices 7,200 values 100 % bit-identical, LOD levels, materials equal; scripts 87,552 values 100 % bit-identical | done |
| 1 | world/townkit.js (326): every recipe, damageOverlay, ruin (bldDims is ngc_world::chunkgen::bld_dims) | src/townkit.rs | in world-models.json | in the 646 above | done |

### The recipes against the JS (goal 1)

- **Items are the game's own:** the towns and farms the lived-in world lays out round five points of the wild lands
  (layout.js on net.js, islandH as the ground), the control zone's sites (zoneItems) and the radio masts: 5,995 items
  of 47 types. Up to 12 of each building type with an architecture branch (house, cottage, terrace, hall, lighthouse)
  and 4 of every other type, each built twice where the recipe branches on `ARCH.on` (the RenderKit-surface
  architecture, the game's default, with the trim drawn into a second Geo as chunkgen sets it; and the classic
  `?rk=0` recipe). Every building type also as `damageOverlay` and `ruin` (life.js applyRuins).
- Synthetic cases for what no item reaches: the first car kit (`car`), `bales`, `phoneBox`, `lamp`, `postBox`, piers
  and quay walls with other sizes, `paneWin` with a frame colour, every `postSign` kind, every `car2` kind (estate
  roof rails both ways), the Land Rover with a paint, the boat with defaults and a paint, the lighthouse / mast /
  barn without item fields; and arch.js on its own (every window style with and without sill / head / surround, every
  door kind with fanlight / architrave / no step / hinge side, both hoods, roofGable without pipes / verge / gutter
  with a bargeboard colour, roofHip with and without gutters, stacks of 1-3 pots, quoins both hands, a wall with a hole
  on a 4-decimal edge).
- Each case records both Geos' `build()` (vertex and triangle counts, SHA-256 of positions, normals, colours and the
  surface / occlusion bytes, positions also per block of 1,024 vertices), the recipe's return value (chimney tops,
  the lighthouse lamp, the mast top and guy heights) and the generator's next two values (the recipe drew exactly as
  many dice). **All 646 builds hash-equal, every returned point exact, every generator in step**, although positions
  go through `cos` / `sin` (Geo.push yaw, cylinders, struts) and colours through `pow`: no f32 rounding edge was hit.
- Runtime: the whole golden replays in 0.03 s (test profile).

### One chunk's geometry against the JS (goal 2)

- **The script** (`tools/golden/models/world-chunks.mjs`, replayed by `tests/chunks.rs` on one fresh `Net`): first
  the control zone as life.js builds it at start (`zoneItems(islandH)`; per piece every segment of its roads, the discs
  within its radius + 30 m scanned in the bucket map's insertion order, `lat` 2.5, village trees as instances, the
  architecture on), then streamed chunks as the world worker builds them (`buildChunk(ci, cj, islandH, { nature,
  arch })`), each after the ones before it (the lived-in world is generated lazily: query order is part of the
  result; the road count after each step is checked).
- Recorded per step: the five Geo builds (near, far, ground near, ground far, detail), the wires, the dyn lists in
  full (doors, chimneys, moorings, pastures, lights, masts, every building's key, place, box and vertex ranges), the
  tree arrays (forest, species, scrub, village trees and species). **Everything hash-equal**; the dyn numbers are 99.99
  % bit-identical (the one other value 1 ulp off, from `cos(yaw)`), within Tol::DEFAULT.
- The town's ruins (life.js `applyRuins` and `collapse`, which live inside `createWorldLife`: copied line for line
  into the exporter): a third of the buildings destroyed, a third damaged, applied twice (the second pass collapses
  nothing again): the ruins buffers and the collapsed near / far / detail positions hash-equal.
- Runtime: the replay (the whole zone, 11 chunks and the network they generate) takes 1.0 s in the test profile; the
  JS exporter 2.6 s.

**Sizes** (triangles per band; vertices = 3 x triangles, all bands):

| What | near | far | ground near | ground far | detail | vertices | buildings |
|---|---|---|---|---|---|---|---|
| zone site HOME ISLAND (52 items) | 15,654 | 726 | 284 | 38 | 17,864 | 103,698 | 25 |
| town chunk (-13, 5): 152 items, 8 roads | 77,278 | 4,246 | 1,464 | 144 | 96,638 | 539,310 | 75 |
| town + harbour + bridges (9, -11): 139 items | 54,378 | 2,860 | 1,188 | 172 | 68,765 | 382,089 | 56 |
| village + farm (-7, 13): 127 items | 37,419 | 1,890 | 2,902 | 176 | 47,768 | 270,465 | 53 |
| the same, classic recipes (?rk=0) | 11,774 | 1,890 | 2,902 | 176 | 3,972 | 62,142 | 53 |
| farm (-10, -13): 29 items, 3 fields | 6,368 | 2,080 | 1,978 | 110 | 5,653 | 48,567 | 13 |
| harbour hamlet (10, -6) | 4,013 | 1,750 | 440 | 56 | 3,600 | 29,577 | 5 |
| a wood with a bridge (10, -11), 531 trees | 772 | 4,420 | 354 | 66 | 0 | 16,836 | 0 |

- **Materials:** one per band (`band_materials`): sN, sF, sD and the ruins are world materials (Lambert, vertex
  colours) for the near / far / detail / all bands, gN and gF ground materials (polygon offset -1 / -4, the distance
  lift); the zone's carry the fog of war. The wires are a LineBasicMaterial (0x202020, opacity 0.75). So a chunk is
  at most 6 draws plus its ruins.
- **As data:** buildGeo returns merged buffers, not a tree of objects, so a chunk is a `ChunkGeo` (the five
  `GeoBuild`s, wires, dyn, trees); `ChunkGeo::to_model(zone)` makes the `ngc_geo::Model` life.js puts in the scene (one
  mesh per non-empty band named sN sF gN gF sD, the wires as a Line mesh, identity transforms: the geometry is in world
  coordinates).

### The air base (goal 3)

- `build_airbase(ngc_world::airbase::airbase())` (WESTGATE AFB, planned by the world port) returns the five Geo builds
  and the 790 lamps; `AirbaseGeo::to_model()` the scene objects the JS adds to its root `airbase`, in its order:

| Object | Triangles | Material |
|---|---|---|
| airbase-pavement | 154 | ground material (polygon offset -1 / -4, distance lift), receives shadows |
| airbase-markings | 3,154 | ground material with polygon offset -2 / -8 |
| airbase-buildings | 45,132 | world material |
| airbase-fixtures | 82,332 | world material, drawn to 1,100 m (`rklod:0:1100`, renderkit/lod.js detail) |
| airbase-fence | 4,088 | Lambert 0x8c9294, 32 % opacity, no depth write, double sided, no vertex colours (the attribute deleted), to 450 m |
| airbase-lights | 790 instances of a 48-triangle sphere (r 0.16 m) | MeshBasic white, not tone mapped, colour per instance (`Model::instance_colors`, new), sized up with distance in the vertex shader (`ablamps`), to 2,600 m |

- 134,860 triangles in the five merged meshes, 6 materials, 6 draws. Built in 66 ms (test profile).
- Every piece the JS draws is ported for the default look; with `?rk=0` (RenderKit surface off) the JS draws classic
  boxes for the offices, fire station, shops and tower and leaves the revetments and sandbags out: not ported (the
  JS evaluates RKS once at import, so a classic golden needs a second process; the native program has no classic
  look).

### What the program calls to get the visible world round a point

1. **At start, the control zone** (life.js): `let pieces = net.zone_items(&terrain_h)`; for each piece
   `zone_content(&net, &piece)` then `build_geo(&mut net, &mut content, &mut terrain_h, &Opts { lat: 2.5, nat_trees:
   true, arch: true, nature: false })` in piece order; keep each `ChunkGeo` (and its piece's x, z, r) for the whole
   game. ~37 pieces, the HOME ISLAND site ~35,000 triangles in its near + detail bands.
2. **Each frame, the wild lands** (the world worker): `wanted(cam_x, cam_z, view_draw, |i, j| held(i, j))` lists the
   missing chunks nearest first (`want_r(view_draw)` + 0.71 chunk); build at most two at a time (the JS has two worker
   requests in flight) with `build_chunk(&mut net, i, j, &mut island_h, &Opts { nature: true, arch: true, .. })`
   (key `chunk_key(i, j)`). Chunks inside the zone come back with their woods only. Drop a chunk when
   `evict(cam_x, cam_z, i, j, view_draw)`. Cached: the chunk geometry while held; the `Net` itself (roads, towns,
   farms, the item lists) for the whole session (it is the same generator the colliders and traffic use: one `Net`).
3. **Each frame, per chunk / zone piece:** `bands(distance to its centre, chunk_radius(None or Some(site r)),
   view_draw)` says which of near / far / detail / wires / ruins to draw (the shaders cross-fade the bands with the
   `lod:<band>` patch).
4. **Damage:** when a building's condition changes, `apply_ruins(&geo.dyn_.bld, cond, &mut gone)` gives the ruins
   mesh (material `ruins`) and the vertex ranges to `collapse` in near / far / detail.
5. **Trees:** with nature, `forest` / `kinds` / `scrub` / `vtrees` / `vkinds` are instances for the renderer's
   species models (renderkit/nature.js: not ported); without it, the cones are in the near / far buffers.

## Design notes

- `ngc_geo::model::Model` gained `lods` (THREE.LOD: the levels' objects and distances; the structures' fine model near, the
  classic one past 220 m).
- `ngc_geo::model::Model` gained `instance_colors` (InstancedMesh.instanceColor, linear, per instance) for the air
  base's lamps; additive (only `Model::new` builds a Model).

- **Module state kept.** `ARCH.on` (arch.js `setArch`, set by buildGeo per build and read by the recipes) is a
  per-thread flag (`arch::set_arch` / `arch_on`): the JS is single-threaded per worker, and the tests run in parallel.
  kit.js `col()`'s cache is ngc-geo's.
- **trim(g, fn)** swaps the near Geo's arrays with the trim Geo's for the duration (the JS reassigns the same array
  objects), so the near Geo's transform and weathering apply to the trim, `aok` is 0 inside, and the triangle count
  goes to the trim, as in the JS.
- `Geo._ao` is private in ngc_geo::worldkit; arch.js calls it (wallZ), so `arch::ao` is the same code on the public
  fields (`TODO(ngc-geo)`: a public `ao_side` would let it go).
- Items are `ngc_world::layout::Item`; `||`, `??` and truthiness are spelled out (`crate::or`, `num_or`, `truthy`).
  The classic `windowsZ` tests `skip &&`: a door at u = 0 (the classic hall) does not skip the window over it, as in
  the JS; arch.js's rowPos tests `!== null` and does skip it. Both kept.

## JS defects carried

1. **chunkgen.js itemGeo: the building weathering is overwritten.** `gN.weather(it.y, 1.0, bld ? 0.34 : 0.22, 0.07);
   gD.weather(it.y, 0.6, 0.18, 0.05)`: for every item that is not a detail item `gD` is the near Geo itself, so the
   second call replaces the first and buildings get the detail layer's grime band (0.6 m, 0.18, vary 0.05) instead of
   their own (1.0 m, 0.34). Ported as it is (the colours depend on it).
2. **chunkgen.js door(): a church's front door spot is NaN.** It reads `it.d`, which church items do not have, so
   `dyn.doors` gets [NaN, y, NaN, yaw] for every church (the ambient people's destinations). Ported as it is; the
   golden carries the NaN as null on purpose.

## Left for the renderer

- life.js's streaming machinery itself (the worker, its message queue, the reveal fade `c.reveal` over 1.4 s, the
  ambient life `addChunk`) and renderkit/nature.js (the tree species models the instances are drawn with).

- The world material's shader patches (`Material::patches`): `world<key>` (the program cache key), `colorSqrt`
  (vertex colours squared back), `fogOfWar` (fog.js FOG_GLSL with the zone's fog texture, the zone's materials only),
  `groundLift:near|far` (the overlays lifted with distance), `lod:<band>` (world/visibility.js lodShader: the
  near / far / detail cross-fade and the reveal uniform), `rkworldDetail:<class>` (renderkit/detail.js
  worldDetailShader on the rkSurf attribute).
- The air base: `ablamps` (the lamps sized up with distance, unlit), `rklod:<near>:<far>` (renderkit/lod.js detail:
  the fixtures to 1,100 m, the fence to 450 m, the lamps to 2,600 m; also on `Material::extra` as `lodFar`), the
  shadow roles (`rkShadow` in `Material::extra`: the pavement and markings receive, the fence and lamps none).
  `airbaseFarGLSL` (world/airbase.js: the far land's shader showing the field from a distance) is a GLSL string: the
  renderer's.
- The structures: `rkworldD` (worldSurface concrete with the detail shader); the glow colour pulse and growth are
  set on the material by `FactionStructure::tick`; the chain-link texture is baked (`Model::textures`); the smoke,
  scorch and sparks a structure asks the effects system for (`attach({ fx, s })`) are the effects port's.

## Not ported (yet), and why

- `ships.js buildStructure('shipyard')` is the naval domain's. **The game's build order matters** for the
  faction structures: `siteSeed` is a process-wide counter (each structure's seed is `(siteSeed++) * 7919`), kept as
  per-thread module state (`reset_site_seed` for a fresh start): the program must build them in the game's order
  (ships.js `buildStructure` per island at start, then as war.js rebuilds them).
- **airbasemesh.js with RenderKit surface off** (`?rk=0`): the classic boxes for the offices, fire station, shops and
  tower, no revetments or sandbags. The native program has no classic look; the JS reads RKS once at import, so a
  golden of that branch needs a second process.
- **Goal 5 (if time remained):** world/forest.js's trees as geometry are not needed for the default look: with
  RenderKit nature the forest, scrub and village trees are instances (`ChunkGeo::forest` / `kinds` / `scrub` /
  `vtrees` / `vkinds`, at parity) for renderkit/nature.js's species models (renderer), and without it the cones are in
  the chunk buffers (at parity). world/ambient.js (traffic and people as merged Geo meshes, the parked-car and
  boat recipes it shares with models.js) and world/life.js (the zone's pad dressing placement, the AA sites, the
  pylon line) are the next model files. The interiors (`interiors/interiors.js`, `furniture.js`, `seats.js`,
  `shipgeo.js`, `shipint.js`, `bridgegear.js`) are a later job.
- `drawAirbaseMap` (a 2D canvas map symbol): UI, not geometry.

## Requests (orchestrator)

- `ngc-models-world = { path = "crates/ngc-models-world" }` in `[workspace.dependencies]` when the program takes
  the world's meshes (the crate is a member through `crates/*` already; `Cargo.lock` has its entry).
- `ngc_geo::model::Model` gained `instance_colors` and `lods` (additive; only `Model::new` builds a Model). The program's
  adapter (`native/app/ngc-app/src/model.rs`) should learn both: per-instance colours multiply the material colour;
  a LOD object shows the last level whose distance the camera has passed.
- ngc-geo: `Geo::ao_side` public (arch.js calls kit.js's `_ao`; a copy lives in `arch::ao`, marked TODO(ngc-geo)).
- No ngc-core method was missing; no lint had to be switched off (one `#[allow(clippy::unit_arg)]` in a test helper).

## For the next agent on this domain

1. **The program can draw the world now:** at start `net.zone_items(&terrain_h)` -> `zone_content` -> `build_geo` per
   piece (lat 2.5, nat_trees, arch); every frame `wanted` / `build_chunk` (two at a time) / `evict` / `bands` for the
   wild lands; `ChunkGeo::to_model` gives the meshes with their materials; `build_airbase(airbase()).to_model()` once;
   the pad dressing, shaft collars and pylons per island (life.js places them: `structAngle`, the pad, the cave base).
   The vertex colours are sqrt(linear) bytes: square them in the shader (`colorSqrt`).
2. The faction structures are ported (`build_faction_structure(kind, side)` with `set_side` / `on_hp` / `set_state` /
   `tick`): wire them where ships.js builds them, in the game's order. `build_aa_site(terrain_h, slots)` per pad
   (life.js's slot rule); `add_fence(place, island, terrain_h)` once a structure knows its island.
3. world/ambient.js and life.js's own meshes; then the interiors.
