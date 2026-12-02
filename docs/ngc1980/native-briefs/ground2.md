
## Ground vehicles, second pass (crate `ngc-ground`, which exists)

Worktree `/home/jayjay/thrust-zarch/.claude/worktrees/native-ground2`, branch `ngc/native-ground2` (created from the current `ngc/native`). Findings file: continue `docs/ngc1980/findings/native-ground.md` (read it first, whole: "Not ported, and why" and "Notes for the next agent on this domain" are your starting list). Exporters: `tools/golden/ground/<module>.mjs`; goldens: `native/golden/ground/`.

**Why.** The native program parks an M151, an M35, an M60A3 and an M113 by HOME ISLAND's pad. Nobody can get in and drive them: the cores are ported (`wheeled::vehiclefm`, `armor::trackfm`, tyres, drivers, damage) but the hosts that stand them on the world are not. This pass ports what lies between the cores and the program.

**What exists now that the first pass lacked:** `ngc_war::SimZone` (`exact(x, z)` = main.js's `terrainH`: island, pads, cave aprons, landing hards) and `ngc_war::zone::exact_on`; the war's hit interface (`ngc_war::tick`: `hit_test`, `blast`, damage); `ngc_naval::seamotion` and the landing craft's sea side; `ngc_world::solid::Solid` (colliders, floors), `ngc_world::naturehost` (trees as colliders: `zone_trees`); the sounds' input structs, which name the fields they read from your sims (`ngc_audio::wheeledaudio::WheeledIn`, `ngc_audio::armoraudio::ArmorIn`: read their file headers). Check what `ngc-world` has of the WORLD layout items (`townItems`, `farmItems`, `roadGraph`, `roadPoint`, `world/parked.js`) before deciding what `wheeledworld.js` still waits for.

**Goal, in order:**
1. `game/js/ground.js` (438 lines: the on-foot / vehicle ground host: `GR.floor`, `GR.sample`, `GR.collide`, `GR.pushBox`, `GR.deckH`, `GR.clearView`, `treeHit`; imports platform.js and seamotion.js) with an exporter.
2. On it: `units/wheeled/wheeledenv.js` (163), then `wheeledworld.js` (102) as far as the world's items allow.
3. `units/armor/armorworld.js` (279) with `armorgamebench.mjs`'s assertions as tests.
4. **Driving, as the program needs it.** The simulation inside `units/wheeled/wheeledcraft.js` (608), `units/armor/armorcraft.js` (905), `game/js/vehicle.js` and `units/wheeled/motorpool.js` (394): getting in and out, the seats and stations, what the keys and axes become (`wheelinput` is ported), gears and ranges, the camera's anchor for each seat as numbers, the events the sounds and the HUD read. Shape it as ngc-air shaped flying: an engine-free play struct with a world trait and a `hud_state` (read `native/crates/ngc-air/src/jetplay.rs`, `playkit.rs` and findings/native-air.md's fourth pass for the pattern). Rendering, meshes, DOM and canvas stay out; list them.
5. Guns: `units/wheeled/vehicleguns.js` (`createMountedGun`, and `createGunRounds` against the war's hit interface), `units/armor/armorgunnery.js` (the shells fly on the ported `armor::ballistics`; hits go to `ngc_war`).
6. If time remains: the pure parts of `delivery.js`, `armordelivery.js`, `lcm8.js` (spec and deck function).

**Report additionally:** for an M151 and for an M60A3, the list of what the program must fill and read each frame to drive one from the motor pool (struct and field names, in the form of the ngc-audio module headers), and which of that is tested by a golden and which only by a bench assertion.

`ngc-audio`, `ngc-war` and `ngc-naval` are other agents' crates in this session: call them, do not edit them (ask in your report). Your tree is cut from the current `ngc/native`; the war's sixth pass (the rest of `W.update`) is not merged yet.
