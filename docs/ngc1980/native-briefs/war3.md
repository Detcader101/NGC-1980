
## Your domain: the war, third pass (crate `ngc-war`, which exists)

Worktree `/home/jayjay/thrust-zarch/.claude/worktrees/native-war3`, branch `ngc/native-war3` (created from the current `ngc/native`). Findings file: continue `docs/ngc1980/findings/native-war.md`. Read it first, above all "Second pass notes", "Left out" and "What the next agent should do first"; then `tests/defence.rs` with `tools/golden/war/defence.mjs` (the stepped-tape pattern with closure state exposed by a loader patch), `tests/islands.rs`, `tests/think.rs`. Also read `war.md` beside this file: the domain's map and its "watch for" list still apply.

**State.** Merged: the zone, tech tree, rules, think / redai / commanderai (first pass); war.js orders, all of `units/defence`, `W.reset` / `buildIslands` / `setOwner`, `commander/heliai.js`, `runaway/hit.js` + `rwworld.js` (second pass). Since then the base gained what the second pass was blocked on: **`ngc-ground`** (wheeled and tracked vehicles: `trackfm`, `m60a3`, `m113`, armour ballistics, drivers; `docs/ngc1980/findings/native-ground.md`) and, in `ngc-air`, the jets' AI pilots (`pilot.rs`), `heli::HeliInput`, transport AI. `ngc-war` already depends on `ngc-air`; it may also depend on `ngc-ground` (`ngc-ground.workspace = true` in the crate's own manifest; if the workspace entry is missing, say so in your report and use a path dependency meanwhile).

**Goal, in order:**
1. `units/groundwar/gwmap.js` per the design note in the findings (owned, prepared obstacles plus a view that borrows the height function; **the bake budget as an input**: the JS bakes on a 2 ms wall-clock budget per step, which is the defect the second pass flagged; port it with the number of rows baked per step as an argument and record that number in the goldens).
2. The RUNAWAY machines: `units/runaway/strider.js`, `hovertank.js`, `mbt.js`, `squadai.js`, `sandbox.js`, with `runawaybench.mjs` A to D (`sandbox_island`, `Baked`, `World` are ready).
3. `units/groundwar/groundsim.js`, `groundwar.js`, `mbttrack.js`, `casevac.js` with `groundwarbench.mjs`. The infantry modules they call (`marineai.js`, `marine.js`, `richmarine.js`, `fieldcare.js`, infantry/inventory) are another agent's: take them as traits and tape them.
4. `units/commander/wingman.js` (the jets' pilot is in `ngc-air` now), `sim/strike.js`.
5. `sim/damagefx.js` with war.js's tick, shrinking the tapes as the findings describe (`build_aa` and `set_owner` have real ports now), towards a whole `W.update` step compared from a recorded state with the rotary, air, naval and ground sides as traits; `warsimbench.mjs`, `simbench.mjs`, `simreportbench.mjs`, the rest of `economybench.mjs`, `telemetrybench.mjs` part 2.

Not yours: the sea and ships (`makeShip`, `sailShip`, `deckY`, `refitCarrier`: a naval agent is porting them now in `ngc-naval`; keep them as hooks), mesh building, `board.js` (DOM UI).
