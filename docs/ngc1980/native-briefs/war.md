
## Your domain: the war (new crate `ngc-war`)

Worktree `/home/jayjay/thrust-zarch/.claude/worktrees/native-war`, branch `ngc/native-war` (created from the current `ngc/native`). Crate `native/crates/ngc-war` (manifest like `ngc-world`'s; it may depend on `ngc-world`). Findings file: `docs/ngc1980/findings/native-war.md`. Exporters: `tools/golden/war/<module>.mjs`; goldens: `native/golden/war/`.

**Why.** The campaign is a simulated war: two commanders, an economy and tech tree, squads and vehicles fighting over the islands, air defence, strikes. SIM MODE runs it CPU against CPU from a seed; those runs must replay.

**Goal, in order:**
1. `game/js/sim/**`: `rng.js` is ported (`ngc_core::rng::Sfc32`, `stream`); then `zone.js` (the landing hards: with `ngc_world::Net::island_h` this gives main.js's `terrainH`, which the world port is waiting for), `damagecore.js`, `doctrine.js`, `policy.js`, `telemetry.js`, `strike.js`, `redai.js`, `commanderai.js`, the pure parts of `damagefx.js` and `spectator.js`.
2. `game/js/techtree.js` and the economy; `game/js/war.js` (1,195 lines: the war's state and tick).
3. `units/commander/**` (`board.js`, `fleet.js`, `heliai.js`, `wingman.js`).
4. `units/groundwar/**`: `groundsim.js`, `groundwar.js`, `mbttrack.js`, `gwmap.js`, `casevac.js` (leave `marineai.js`, `marine.js`, `richmarine.js`, `marinefigure.js`, `fieldcare.js`: another agent's infantry domain; say so if they block you).
5. `units/runaway/**`: `strider.js`, `squadai.js`, `hovertank.js`, `mbt.js`, `hit.js`, `sandbox.js`, `rwworld.js` (not the `*model.js`, `rwkit.js`, `rwaudio.js`).
6. `units/defence/**`: `brain.js`, `sam_sa2.js`, `sam_hawk.js`, `sam_talon.js`, `cm.js`, `tune.js` (not `models.js`, `samfx.js`, `sound.js`, `kit.js` where it is mesh building).
Benches: `simbench.mjs`, `simreportbench.mjs`, `warsimbench.mjs`, `economybench.mjs`, `techbench.mjs`, `commanderbench.mjs`, `groundwarbench.mjs`, `runawaybench.mjs`, `defenceunitsbench.mjs`, `telemetrybench.mjs`.

**Watch for.** This domain draws dice constantly: every exporter replaces `Math.random` with `seedRandom(seed)` (or uses the game's own `sfc32` in SIM MODE) and the Rust draws from the same generator in the same order; one draw out of order derails everything after it, so record the generator's cursor in each stepped state (`Mulberry32::state()`, `Sfc32::state()`). Arrays are sorted with comparators that are not consistent (`ngc_core::jsutil::v8_sort`) and iterated in insertion order (JS `Map` / `Set` / object keys: keep insertion order, do not use a hash map's order). The war ticks many subsystems in a fixed order: keep it.
