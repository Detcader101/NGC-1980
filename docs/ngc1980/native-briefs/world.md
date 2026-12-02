
## Your domain: the rest of the world's ground (crate `ngc-world`, which exists)

Worktree `/home/jayjay/thrust-zarch/.claude/worktrees/native-world`, branch `ngc/native-world` (created from the current `ngc/native`). Findings file: `docs/ngc1980/findings/native-world.md`. Exporters: `tools/golden/world/<module>.mjs`; goldens: `native/golden/world/`.

**Why this is first.** Every simulation in the game stands on `islandH(x, z)` (game/js/world.js): the terrain with the roads, town lots and pads cut into it. The terrain under it (`zoneH`, `wildH`) is ported and byte-identical. Until `islandH` exists in Rust, no vehicle, aircraft or soldier port can be tested on the real ground.

**Goal, in order:**
1. `world/airbase.js` `planAirbase` (the friendly air base outside the zone) -> `AIRBASE`, then `rawH` (world.js).
2. `world/net.js` (roads, settlements, farms, pads: generated lazily per 1600 m cell from seeded hashes) with what it needs from `world/layout.js` (`townItems`, `farmItems`, `footing`, `zoneItems`: the lots whose platforms are part of the ground) and `world/rng.js` (ported: `ngc_core::rng::Mulberry32::world`, `hash2`, `seed_of`) -> `roadBed` -> **`islandH`**. Also the queries other domains call: `roadAt`, `nearestRoad`, `roadGraph`, `roadPoint`, `settlementsNear`, `farmsIn`, `clearedAt`, `clearingAt`, `edgeDist`.
3. world.js `islandAt`, `inZone`, `fleetStart`, `createNav` (the sea-route grid) and `forestAt`; `world/forest.js` (`zoneWood`, `forestTile`, `scrubTile`, `treeKind`); `world/visibility.js`; `world/damage.js`.
4. If time remains: `world/solid.js` (what blocks movement) with the pure parts of `world/chunkgen.js` / `townkit.js` it needs (placement and dimensions, not meshes).

**Watch for.** The net is built lazily (`ensure`, `cellReady`, `prepArea`) and layout.js calls back into it mid-generation (`edgeDist0`, `addPad`): the order in which cells are generated can change results. Record in each golden the exact query order and make the Rust test replay that order; if a result depends on earlier queries, say so in the findings file (as with `riverAt` in terrain.js, "JS defects carried" #1). `layout.js` imports `PAL` from `world/models.js` (a render palette): take only what the ground needs. A strong whole-result check like the terrain's: export `islandH` on a fixed lattice over the zone and the air base and compare value by value plus a SHA-256 of the `f32` bytes.

**Oracle benches to port the assertions of:** `tools/worldbench.mjs`, `worldpolishbench.mjs`, `worldsolidbench.mjs`, `airbasebench.mjs`, `visibilitybench.mjs` (run them first with `node tools/<name>` to see them pass on the JS).
