
## Your domain: the sea and the ships (new crate `ngc-naval`)

Worktree `/home/jayjay/thrust-zarch/.claude/worktrees/native-naval`, branch `ngc/native-naval` (created from the current `ngc/native`). Crate `native/crates/ngc-naval` (manifest like `ngc-world`'s; it may depend on `ngc-world`). Findings file: `docs/ngc1980/findings/native-naval.md`. Exporters: `tools/golden/naval/<module>.mjs`; goldens: `native/golden/naval/`.

**Why.** The carrier is the player's base: deck operations (catapult, arresting wires, elevators, deck crew), ship motion in a seaway, the fleet's movement and damage, and the sea life are all simulation the native build must reproduce.

**Goal, in order:**
1. The sea: `units/naval/seasurface.js` (wave height / normal as the simulation samples it), `seamotion.js` (ship motion), `seaweather.js`, `seavisibility.js`.
2. The ships: `game/js/ships.js`, `game/js/helm.js`, `units/naval/navkit.js` (the pure parts), `albatross.js` (the carrier: its deck plan, levels, stations, parking; leave the mesh building), `cv41plan.js`, `containership.js`, `kraken.js`, `leviathan.js`, `mounts.js`, `navaldamage.js`.
3. Deck operations: `deckops.js`, `deckcrew.js`.
4. Sea life: `fishsim.js` (965 lines), `sealife.js`, `seabirds.js`, `fishlooks.js` as far as it is rules.
Benches: `navalbench.mjs`, `navaldmgbench.mjs`, `navalunitsbench.mjs`, `seabench.mjs`, `catdeckbench.mjs`, `deckopsbench.mjs`, `fishbench.mjs`, `fishlooksbench.mjs`, `fishvisibilitybench.mjs`.

The sea routes are ported (`ngc_world::nav`, the JS `createNav`), as are `islandAt`, `fleetStart` and the coast queries. Left for the renderer and model milestones (list, do not port): mesh building inside the ship files, `sealifegfx.js`, `navalfx.js`, shaders.

**State of the neighbours (2026-11-10).** The JS closeout that touched `albatross.js` and `kraken.js` is merged: port the files as they are in your worktree. The war crate has what the ships are ordered by: `ngc_war::orders` (carrier orders, freighters, the battleship's railguns), `ngc_war::islands`, `ngc_war::zone`, `ngc_war::damagecore`; war.js's `makeShip`, `sailShip`, `deckY`, `refitCarrier` / `refitShip` are YOURS (the war port left them as hooks: read `docs/ngc1980/findings/native-war.md`, "Left out"), as is `units/air/rotary`'s deck side where it needs `deckY` and `surfVel`. `ngc-naval` may depend on `ngc-war` and `ngc-air` (`.workspace = true` lines in your own manifest; if a workspace entry is missing, say so in your report and use a path dependency meanwhile).
