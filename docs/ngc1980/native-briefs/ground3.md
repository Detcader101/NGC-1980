
## Ground vehicles, third pass (crate `ngc-ground`, which exists)

Worktree `/home/jayjay/thrust-zarch/.claude/worktrees/native-ground3`, branch `ngc/native-ground3` (created from the current `ngc/native`, which holds the second pass). Findings file: continue `docs/ngc1980/findings/native-ground.md` (read first: the `### State` block, the second pass's module table, "what the program fills and reads each frame" for the M151 and the M60A3, and "what the next agent should do first"). Exporters: `tools/golden/ground/<module>.mjs`; goldens: `native/golden/ground/`.

**State.** Merged: both cores, the ground host (ground.js + platform.js), the vehicles' worlds (wheeledenv, wheeledworld, armorworld with armorgamebench 20 / 20), the guns (vehicleguns, armorgunnery), and a play struct for the wheeled vehicles (`play::wheeledplay::WheeledPlay`, from wheeledcraft.js + cabin.js) that **no golden covers**: it was ported by reading and has two behaviour tests. The tracked vehicles have no play struct: the program would have to assemble an M60A3 from parts and map its own keys.

**Goal, in order:**
1. **A golden for `WheeledPlay`.** Record the JS's wheeledcraft over key scripts (start, drive, brake, gears and ranges, horn, the seats, getting in and out, the gunner's M60, a ride on the moving deck, a crash) with the JS sim's state restored each frame, the way ngc-air records a player layer (`tools/golden/air/_support/play.mjs`, `native/crates/ngc-air/tests/play/mod.rs`): `readDriver`, `buttons`, `key`, `click`, the camera's pose per seat, the HUD's lines, the events. Fix what the golden shows; list every difference you found between the port-by-reading and the JS.
2. **`play::armorplay`** from `units/armor/armorcraft.js` (905 lines) for the M60A3 and the M113: `readDriving`, `readTurret`, `step`, `crewProc`, `onEvent`, the stations (driver, gunner, commander, loader; the M113's driver and track commander), the sights' state as numbers, getting in and out, the camera per station, the HUD's lines; with a golden recorded the same way.
3. `units/armor/armorstations.js` and `armorsight.js` as far as they are rules (which station sees what, the reticle's numbers, ranging and lead already live in `m60a3::solve`).
4. Goal 6 of the second pass: the pure parts of `delivery.js`, `armordelivery.js`, `lcm8.js`, and `motorpool.js`'s choice and placing of vehicles.
5. If time remains: `wheeledplay`'s `V.traffic` (the WORLD traffic) and `V.auto`.

`ngc-war` and `ngc-naval` depend on `ngc-ground`: keep every host a trait the program implements, as the second pass did.

**Report additionally:** the M60A3's and the M113's per-frame list in the form the second pass gave for the M151 (what the program fills, calls and reads; the sound's `ArmorIn` fields; the camera per station), now through `armorplay`; and which of it a golden covers.

Not yours: the model crates (`modelkit.lookFrom` and the instrument panels' `Look` fields are a models pass), `ngc-audio`, `ngc-war`, `ngc-naval`, `ngc-world`; `native/app/**`.
