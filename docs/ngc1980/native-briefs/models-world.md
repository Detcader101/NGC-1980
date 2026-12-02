
## Your models: the built world (new crate `ngc-models-world`)

Worktree `/home/jayjay/thrust-zarch/.claude/worktrees/native-models-world`, branch `ngc/native-models-world` (created from the current `ngc/native`). Crate `native/crates/ngc-models-world` (manifest like `ngc-world`'s; dependencies `ngc-core`, `ngc-geo`, `ngc-world`, all `.workspace = true`; dev `ngc-golden`). Findings file: `docs/ngc1980/findings/native-models-world.md`. Exporters: `tools/golden/models/world-<module>.mjs`; goldens: `native/golden/models/`.

**Why.** The native program flies over bare, coloured terrain. Roads, towns, farms, the air base and the faction structures exist in the port only as rules (`ngc-world`: where things are, what blocks movement). This job makes them visible: the same meshes the JS builds.

**What exists (read first):** `native/crates/ngc-world/` with `docs/ngc1980/findings/native-world.md` (the road network `Net`, `layout` items for towns and farms, `chunkgen::chunk_content`, `airbase`, `rooms`, `doors`, `solid`); `ngc_geo::worldkit` (world/kit.js + surfclass.js at parity); `ngc_geo::gamemats` (`worldSurface`); `docs/ngc1980/findings/native-models-air.md` (how a model port is done and tested).

**Goal, in order:**
1. `world/gfx.js` (the vertex-colour convention: sqrt(linear) colours) and `world/models.js` (372 lines: the building and prop recipes on `world/kit.js`, `PAL`).
2. `world/townkit.js` and `world/arch.js` (the town houses and their architecture), then `world/chunkgen.js` `buildGeo` (one chunk's geometry: roads as meshes with their surfaces, lots, buildings, poles, props), compared chunk by chunk against the JS for chunks in the zone and outside it.
3. `world/airbasemesh.js` (521 lines: runway, taxiways, ramp, markings as geometry, hangars, tower, tanks). `airbaseFarGLSL` is a shader: name it.
4. `world/structures.js` (1,139 lines: the faction structures on the islands: bunkers, towers, depots, radars, pads; sized from a process-wide counter: keep the build order).
5. If time remains: `world/forest.js`'s tree instances as geometry (the kinds and placement are ported in `ngc_world::forest`), `world/ambient.js` and `world/life.js` where they build meshes; the interiors (`interiors/interiors.js`, `furniture.js`, `seats.js`, `shipgeo.js`, `shipint.js`, `bridgegear.js`) are a later job: list them.

A chunk or a structure is a `Model` (or a list of merged meshes with their materials, if that is what the JS produces: say which and extend `ngc_geo::model` accordingly). Terrain tiles themselves (the ground mesh, its LOD and shader) are the renderer's: not yours.

**Report additionally:** for a typical town chunk, a farm chunk, the air base and each structure type: meshes, vertices, triangles, materials; and what the program must call to get the visible world around a point (the chunk keys, the order, what is cached).
