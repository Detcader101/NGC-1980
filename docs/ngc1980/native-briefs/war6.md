
## Your domain: the war, sixth pass (crate `ngc-war`, which exists)

Worktree `/home/jayjay/thrust-zarch/.claude/worktrees/native-war6`, branch `ngc/native-war6` (created from the current `ngc/native`). Findings file: continue `docs/ngc1980/findings/native-war.md`. Read it first, above all "Fifth pass notes" and what it says the next agent should do; then `tools/golden/war/proj.mjs` with `tests/proj.rs`: that is the harness you continue with (a war.js function called in place by a loader patch inside a real headless war, the other domains on a tape with their dice, probes just either side of every threshold). Also `war.md` beside this file and NATIVE.md rule 5.

**State.** Five passes are merged. Of war.js's tick (`W.update`), the rounds are ported and proven (`tick.rs`: updateProj, targets, hitTest, damage, checkShip, blast); the rest of the step is not, and none of the benches that drive a whole war run natively. That is what stands between the port and a war in the native program.

**Goal, in order (war.js's own order inside `W.update`):**
1. The ships' separation and `sailShip`'s war side.
2. `updateAir`'s war side.
3. `updateGuns`, with the defence (already ported: `units/defence`) and its callbacks made by the port, not taped.
4. The dispatch, `AW.frame` and `deckFrame` as far as they are the war's (their air and naval sides are traits with recorded answers).
5. **A whole `W.update` from recorded states**, with the ground side through `GroundWar`. Shrink the tapes as you go and say what is still taped.
6. Then the benches that drive it, as Rust tests with Node's numbers: `warsimbench.mjs`, `simbench.mjs`, `simreportbench.mjs`, the rest of `economybench.mjs`, `telemetrybench.mjs` part 2, `commanderbench`'s wingman checks. A bench that needs a domain running natively that this crate cannot depend on (`ngc-naval` builds on this crate) goes in a test with that crate as a dev-dependency, or is listed with exactly what it needs.

The infantry agent has been asked for typed `f64` fields on `marine::Marine` (the NaN stance clock): if they are there when you start, let the adapter answer those bodies too; if not, leave them on the tape as now.

**Report additionally:** how much of a `W.update` step the port now computes itself and how much is replayed, in values and in calls; and what the program would have to provide to run a war (the traits still open, by name).

Not yours: mesh building, `board.js` and `spectator.js` (DOM UI), the infantry modules themselves, `native/app/**`.
