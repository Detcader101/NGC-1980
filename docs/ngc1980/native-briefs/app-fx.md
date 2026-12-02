
## The program: the effects on screen, second pass (`native/app/ngc-app`)

Worktree `/home/jayjay/thrust-zarch/.claude/worktrees/native-appfx`, branch `ngc/native-appfx` (created from the current `ngc/native`). Findings file: `docs/ngc1980/findings/native-app-fx.md` (new, with a `### State` block at its top; read first `docs/ngc1980/findings/native.md`, "The effects on screen: the rotor's dust", and `docs/ngc1980/findings/native-fx.md`: what `ngc-fx` ported and what a program must draw). Evidence: `docs/ngc1980/evidence/native-app-fx/` (at most eight PNGs). Keep every script and temporary file of yours under `scratchpad/appfx/`.

**This is program work** on the terms of the other program jobs (`docs/ngc1980/native-briefs/app-hornet.md` shows the form; common.md the rules).

**Why.** `ngc-fx` is the game's whole effects simulation (fx.js, renderkit/gamefx.js, effects.js): pools of smoke, dust, spray, flame and sparks, debris, decals, emitters, streaks. The program draws the least of it: `src/fxdraw.rs` + `puff.wgsl` draw the particle pools as camera-facing puffs and the rotor wash's ring. Now the war runs in the program (`--war`) and spawns everything else into those pools: explosions with fire, burning wrecks, debris, scorch marks, wakes and foam, tracers. The war's agent counted 48 flashes and 40 impacts in one run and could not show one in a picture.

**What to build, in order** (each a commit with a picture):
1. **A way to see effects without a war:** `--fxtest <name>` fires one of each kind 30 m in front of a free camera on a loop (an explosion as `fx.explode` makes it, a ground impact, a water impact, a muzzle flash, a burning wreck, a missile's trail, flak), so that every later step has a picture and a frame-time number that do not depend on a battle happening.
2. **Fire and flash:** the flame and spark pools drawn as what they are (additive, bright enough to bloom, the JS's colours through the engine's exposure as `puff.wgsl` does for smoke: read its header on how display colours are carried), flashes lighting the smoke around them. The RenderKit fire slots (`gamefx.js`) if `ngc-fx` hands them out.
3. **Debris** (`ngc-fx`'s debris pool: tumbling pieces with their own geometry or cards) and **decals** (`Decals::draw()`: instance matrices and atlas tiles: scorch on the ground, the wash's rings and foam on water, oil): the atlas computed as the JS computes its `decalAtlas`, drawn flat on the ground without z-fighting and without being lit twice.
4. **Streaks:** tracers and rockets' and missiles' trails as `ngc-fx` describes them (the war's own rounds are drawn by `warfire.rs` today as entities from a pool: say whether one path should serve both and which).
5. **Make the host public and single:** `warfire.rs` repeats `fxdraw.rs`'s host over the ground; give `fxdraw.rs` one public way for other modules to spawn into `Effects` and say what they should call.

**The cost is part of the job:** the frame time with nothing spawned must not move; with an explosion and a burning wreck in view, say what a frame costs (alternated pairs, a moving camera too: `--autofly` through smoke).

**Whose files are whose.** Yours: `src/fxdraw.rs`, `src/puff.wgsl`, any new file beside them (`fxdecal.rs`, `flame.wgsl`). One place each in `src/main.rs` (the flag, registration) and `src/warfire.rs` (calling your public host instead of its copy). Not yours: every other file of `src/`, every crate (if `ngc-fx` lacks an accessor, a request in your report with the exact signature).

**Building and looking:** as the other program briefs, with `NGC_DEST=NGC-1980-native-fx`. The user is at the PC today: pictures wait for an idle keyboard and never open over a running game. Never set `NGC_FORCE`. Look at every picture; crop (`node native/tools/pic/crop.mjs`) before judging a flash 40 pixels wide.
