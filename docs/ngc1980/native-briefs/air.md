
## Your domain: the flight models (new crate `ngc-air`)

Worktree `/home/jayjay/thrust-zarch/.claude/worktrees/native-air`, branch `ngc/native-air` (created from the current `ngc/native`). Crate `native/crates/ngc-air` (manifest like `ngc-world`'s: `version.workspace = true`, `edition.workspace = true`, `publish.workspace = true`, `[lints] workspace = true`, `ngc-core.workspace = true`, dev-dependency `ngc-golden.workspace = true`). Findings file: `docs/ngc1980/findings/native-air.md`. Exporters: `tools/golden/air/<module>.mjs`; goldens: `native/golden/air/`.

**Why this is first.** The first flyable native build (milestone M2) is the UH-1H and the F-14 over the island with the player's HOTAS. Their flight models are the heart of the game and the most sensitive code to port: they were tuned against published flight-test data.

**Goal, in order:**
1. `game/js/hueyfm.js` (the UH-1H model, `createHueySim`, the `UH1H` table, units `KT FT LB FPM`): state, controls in, one `step(dt)`. It imports three only for maths. Bench: `tools/hueybench.mjs`.
2. `game/js/units/air/airframe.js` (`createAirframe`, `aeroCoeffs`, `ATM`, `rhoAt`, `DECKOPS`) and `game/js/jetfm.js` on top of it. Bench: `tools/jetbench.mjs`, and `tools/jetfingerprint.mjs` with its reference `tools/jetfingerprint.ref` (a recorded trajectory: a ready-made golden).
3. `game/js/units/air/tomcatfm.js` and `tomcatsys.js` (wing sweep, engines, fuel, systems). Benches: `tomcatbench.mjs`, `tomcatsysbench.mjs`.
4. Then, as far as time allows, in this order: `units/air/rwfm.js`, `rotary/rb.js`, `rotary/rotor.js`, `rotary/ch46fm.js`, `rotary/mv22fm.js`, `rotary/waspfm.js` (benches `ch46bench`, `mv22bench`, `waspbench`, `rotarycontactbench`), `units/air/c130fm.js` (`c130bench`), `units/air/sr71fm.js` (`sr71bench`), `units/air/fd.js`.

**Ground under the aircraft.** A flight model takes a ground-height function. The zone terrain is ported (`ngc_world::zone().height(x, z)`); the full `islandH` (with roads and pads) is being ported by another agent in parallel. Write the models against a `&dyn Fn(f64, f64) -> f64` (or a small trait) exactly where the JS takes its height callback, and drive your exporters with a ground function you can reproduce in Rust (flat ground at a stated height, or `zoneH` via `game('world/terrain.js')`).

**Watch for.** These models keep scratch `THREE.Vector3` / `Quaternion` objects at module level and mutate in place; aliasing matters (`a.copy(b)` then `b` changes). Read each chain carefully when turning it into values. Integration order inside `step` is the model: keep it. Controls smoothing, limiters and `Math.random` turbulence (replace `Math.random` in the exporter with `seedRandom(seed)` from `tools/golden/lib.mjs`; the Rust side draws from `ngc_core::rng::Mulberry32::new` in the same order). Export states at varied conditions: hover, transition, cruise, autorotation, ground contact, extreme attitudes, each control at its stops; for the jets across Mach and altitude, gear and flaps, on the catapult and the wire.
