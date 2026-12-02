
## Your domain: the air domain, second pass (crate `ngc-air`, which exists)

Worktree `/home/jayjay/thrust-zarch/.claude/worktrees/native-air2`, branch `ngc/native-air2` (created from the current `ngc/native`). Findings file: continue `docs/ngc1980/findings/native-air.md` (read it first: status table, testing pattern, defects carried, what was left out). Exporters: `tools/golden/air/<module>.mjs`; goldens: `native/golden/air/`.

**State.** The flight models are ported and merged: UH-1H, jet airframe + jetfm, F-14 (fm, flight director, systems, damage), RUNAWAY fixed wing, rigid body / rotor / pilot, CH-46, MV-22 + tilt pilot, Wasp, C-130, SR-71, with ten benches ported. The UH-1H already flies in the native program on these ports.

**Goal, in order (what the first pass left out, then the rest of the air simulation):**
1. `units/air/pilot.js` (517 lines: the AI pilots that fly the jets): it unlocks the rest of `tools/airbench.mjs` (carrier, combat, Reaper orbit). Then `rotary/transportai.js`, `waspai.js`, `ch46ai.js`, `mv22ai.js` and what remains of `ch46bench` / `mv22bench` / `waspbench` / `rotarymission` / `transportbench`.
2. Damage: `sr71damage.js` (`sr71dmgbench.mjs`), `c130damage.js` (`c130dmgbench.mjs`), `rotary/ch46damage.js` (`ch46dmgbench.mjs`), root `game/js/jetdamage.js`.
3. Airlift: `airlift/sling.js` (the sling load: `Env::ext` in the Huey model is its hook; `slingbench.mjs`), `airlift/airlift.js`, `airdrop.js`, `heavydrop.js`, `units/air/jumper.js`.
4. The air war and the craft state machines, as far as they are simulation: `airwar.js`, `basecraft.js`, `basesr71.js`, `rotary/rotary.js`, `rotary/squad.js`, `rotary/embark.js` (`embarkbench.mjs`), `rotary/ch46troops.js`, `rotary/ch46unit.js`, `mv22unit.js`, `waspunit.js`, `gameproj.js`; the root files `game/js/craft.js`, `craftjet.js`, `crafttomcat.js`, `craftsr71.js`, `fixedwing.js`, `jetplay.js`, `units/air/tomcatplay.js`, `sr71play.js`, `rotary/ch46play.js`: port the state machines and rules a bench exercises (`basedeploybench`, `ch46playbench`, `catdeckbench` and `deckopsbench` where they are about the aircraft), and list the rendering / input wiring you leave.
5. The player's helicopter control layer in `game/js/heli.js`: `read` (the keyboard's virtual stick, the HOTAS merge) and `assist` (the stability assist). They are currently transcribed by hand, untested, in `native/app/ngc-app/src/huey.rs`: port them properly into `ngc-air` (engine-free: the keys and axes come in as a plain struct) with goldens, and say in your report what differs from that transcription. Do not edit `native/app/**` (the orchestrator's).

The ground is ported (`ngc_world::Net::island_h`, `airbase()`: runway, ramps, spots); the carrier's deck and the war belong to other agents (naval, war): where a module needs them, take them as functions or small traits exactly where the JS takes its callbacks, and drive your exporters with stand-ins you can reproduce in Rust.

Left for the renderer and model milestones (list, do not port): `*model.js`, `*geo.js`, `*cockpit.js`, `*sound.js`, `*audio.js`, `*dmgview.js`, `meshkit.js`, `loftkit.js`, `gaugekit.js`, `rotary/modelkit.js`, `rotary/figures.js` (another agent's), `sr71sky.js`, `devworld.js`.

A request from the first pass is done for you to use: if `ngc_core::jsmath::hypot4` is missing in your base, keep the local V8-faithful `hypot4` in `rotary/rb.rs` and say so.
