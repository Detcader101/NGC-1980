
## Your domain: the air domain, fourth pass (crate `ngc-air`, which exists)

Worktree `/home/jayjay/thrust-zarch/.claude/worktrees/native-air4`, branch `ngc/native-air4` (created from the current `ngc/native`). Findings file: continue `docs/ngc1980/findings/native-air.md` (read first: the "Third pass" sections with "What the next agent should do first", and how `tests/play/mod.rs` with `tools/golden/air/_support/play.mjs` records a player layer: hooks, dice, the clock, a stub document). Exporters: `tools/golden/air/<module>.mjs`; goldens: `native/golden/air/`.

**State.** Merged: every flight model, the AI pilots (also on the player's jets, with the WINGMAN table), the helicopter's control layer, transport / Wasp AI, sling and heavy drop, jet / CH-46 / C-130 / SR-71 damage, and the player's layers for the F/A-18A and the F-14A (`jetplay.rs`, `tomcatplay.rs`, one host trait `playkit::PlayWorld`). Beside you, merged in `ngc-models-air`: those jets' cockpits with their `update()` and canvas faces, fed by plain structs. Three inputs of those cockpits cannot be filled yet because the helpers that compute them are still only in the JS: the target pipper, the carrier (TACAN / ICLS) and the CCIP.

**Goal, in order:**
1. **The HUD helpers of both jets**: `hudState`, `carrierInfo`, `gunPipper`, `ccip` (in `game/js/jetplay.js` and `units/air/tomcatplay.js`; find every place the cockpits' `update()` in the JS reads them): pure functions of the player layer's state and the world. Goldens over the flights the third pass already records, plus situations it lacks (a carrier in range and out, a target inside and outside the gun's envelope, a bomb run). Say exactly which cockpit input struct field (`ngc_models_air` `TomcatPanel`, `JetPanel`: read `docs/ngc1980/findings/native-models-air.md`, section "ngc/native-canvas-air2") each result fills.
2. `units/air/rotary/ch46play.js` (348 lines) on `rotary/ch46.rs` and `rotary/ch46damage.rs`, with `ch46playbench.mjs` and `ch46dmgbench.mjs`.
3. `units/air/sr71play.js` (344) on `sr71.rs` and `sr71damage.rs`.
4. The craft hosts as far as they are rules and state machines: `game/js/craft.js` (260), `craftjet.js` (171), `crafttomcat.js` (183), `craftsr71.js` (224), `units/air/basecraft.js` (436), `basesr71.js` (175), `airwar.js` (303), with `basedeploybench.mjs`; list the rendering, camera, sound and HUD wiring you leave.

`ngc-air` must not depend on `ngc-war`, `ngc-naval` or the model crates: what a module needs from them comes in as an argument or a small trait where the JS takes its callback, and tests feed it from recorded tapes or dev-dependencies.

Not yours: models, cockpits, sounds, figures; `native/app/**`.
