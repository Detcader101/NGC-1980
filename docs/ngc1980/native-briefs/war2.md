
## Your domain: the war, second pass (crate `ngc-war`, which exists)

Worktree `/home/jayjay/thrust-zarch/.claude/worktrees/native-war2`, branch `ngc/native-war2` (created from the current `ngc/native`). Findings file: continue `docs/ngc1980/findings/native-war.md` (read it first, then `native/crates/ngc-war/tests/think.rs` and `tools/golden/war/think.mjs`: the tape technique, where every die drawn, every builder call into another domain and every nav query of one call is recorded and replayed in order). Also read `war.md` beside this file: the domain's map and its "watch for" list still apply.

**State.** Done and merged: `sim/zone.js` + `landinghard.js` (the baked table hashes equal to the JS), `techtree.js`, `sim/damagecore.js`, `doctrine.js`, `policy.js`, `telemetry.js`, war.js's own rules (economy, capture, research, vision, launch points), war.js `think` + `spawnGunship`, `redai.js` `think`, `sim/commanderai.js`, `units/commander/fleet.js`. Everything bit-identical. Since that pass the base also gained the flight models and AI pilots work in `ngc-air` (jets' `pilot.js` among them) and the geometry kit; `ngc_core::jsutil::to_fixed` exists (the crate's `jsfmt` re-exports it).

**Goal, in order (the first pass's own recommendation, then the rest of the domain):**
1. war.js's orders: `sendDrone`, `orderAA`, `orderCarrier`, `upgradeCarrier`; then `updateFreighters`, `updateBattleship`. Keep taping `makeAir` / `buildAA` / `makeShip` where they belong to other domains.
2. `units/defence/**`: `brain.js` (626 lines: the air-defence brain; its dice are what `W.reset` / `buildIslands` / `setOwner` wait for), `sam_sa2.js`, `sam_hawk.js`, `sam_talon.js`, `cm.js` (countermeasures), `tune.js`. Bench: `defenceunitsbench.mjs`. Then war.js `reset` / `buildIslands` / `setOwner`.
3. `units/commander/board.js`, `heliai.js`, `wingman.js` (`commanderbench.mjs`).
4. `units/groundwar/**`: `groundsim.js`, `groundwar.js`, `mbttrack.js`, `gwmap.js`, `casevac.js` (`groundwarbench.mjs`). Leave `marineai.js`, `marine.js`, `richmarine.js`, `marinefigure.js`, `fieldcare.js` (another agent's infantry domain); take what you need from them as traits.
5. `units/runaway/**`: `strider.js`, `squadai.js`, `hovertank.js`, `mbt.js`, `hit.js`, `sandbox.js`, `rwworld.js` (`runawaybench.mjs`).
6. `sim/damagefx.js` together with war.js's tick (its `emit` draws dice), `sim/strike.js` (it needs the jets: `ngc-air` may be a dependency, `ngc-air.workspace = true`), then as much of a whole `W.update` step compared from a recorded state as the ported domains allow; `warsimbench.mjs`, `simbench.mjs`, `simreportbench.mjs`, the rest of `economybench.mjs` and `telemetrybench.mjs` part 2.

Not yours: the sea and ships (`makeShip`, `sailShip`, `deckY`: a naval agent), mesh building (`*model.js`, `models.js`, `samfx.js`, `sound.js`, `rwkit.js`, `rwaudio.js`).
