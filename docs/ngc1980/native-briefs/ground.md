
## Your domain: ground vehicles (new crate `ngc-ground`)

Worktree `/home/jayjay/thrust-zarch/.claude/worktrees/native-ground`, branch `ngc/native-ground` (created from the current `ngc/native`). Crate `native/crates/ngc-ground` (manifest like `ngc-world`'s; it may depend on `ngc-world`: `ngc-world.workspace = true`). Findings file: `docs/ngc1980/findings/native-ground.md`. Exporters: `tools/golden/ground/<module>.mjs`; goldens: `native/golden/ground/`.

**Why.** Trucks, jeeps, civilian cars, tanks and APCs are driven by the player and by the war. Their physics (tyres on surfaces, suspension, tracks on soil, gunnery ballistics, damage) is tuned code the native build must reproduce.

**The ground is ported**: `ngc_world::Net::island_h(x, z)` (the JS `islandH`), the surface table (`ngc_world::zone().surface(x, z)`: `mu`, `crr`, `sink`, and the names the tyre and track models use), roads (`road_at`, `nearest_road`), colliders and floors (`Solid`). Read `docs/ngc1980/findings/native-world.md` first: `Net` holds the JS module state and query order matters.

**Goal, in order:**
1. Wheeled: `units/wheeled/tyre.js` (the tyre model), `vehiclefm.js` (the vehicle dynamics, 847 lines: the core), `wheelinput.js`, `driver.js` (the AI driver), `vehicledamage.js`, `vehicleguns.js`, the vehicle tables in `m151.js`, `m35.js`, `civilian.js` and the `*trace.js` data, `delivery.js`, `motorpool.js`, `wheeledworld.js` / `wheeledenv.js` as far as they are simulation. Benches: `wheeledbench.mjs`, `wheeleddmgbench.mjs`, `wheelinputbench.mjs`.
2. Tracked: `units/armor/trackfm.js` (807 lines: the core), `armorballistics.js`, `armorgunnery.js`, `armorsight.js` (the pure ranging / lead rules), `armordamage.js`, `armordriver.js`, `armorstations.js`, the vehicle tables in `m60a3.js`, `m113.js`, `lcm8.js`, `landinghard.js`, `armordelivery.js`, `testground.js`, `armorworld.js` / `armorenv.js` as far as they are simulation. Benches: `tankbench.mjs`, `armordmgbench.mjs`, `armorgamebench.mjs`, `unit-groundbench.mjs`.
3. The root files the vehicles hang on: `game/js/vehicle.js`, `game/js/ground.js` (the on-foot / vehicle ground host: `GR.floor`, `GR.clearView`), `game/js/damage.js`.

Left for the renderer and model milestones (list them in your findings file, do not port): `*model.js`, `modelkit.js`, `interior.js`, `cabin.js`, `tankinterior.js`, `tankmodel.js`, `mggeo.js`, `armorloft.js`, `*audio.js`, `wheeledbake.js`, the `*craft.js` glue where it is rendering or input wiring (port the simulation state machines inside them if a bench exercises them).

A JS closeout (`ngc/qa-sweep`) is still running and will change `game/js/ground.js` slightly (camera floor and clear-view helpers): port `ground.js` last, and if the file changes under you after a merge of `ngc/native`, re-run its exporter and fix what the golden shows.

The war's first pass is merged: `ngc_war::zone` (the landing hards; with `Net::island_h` it gives main.js's `terrainH`), `ngc_war::landinghard`, `ngc_war::damagecore`. Use them where the vehicles need them (`ngc-war.workspace = true`); do not copy them.
