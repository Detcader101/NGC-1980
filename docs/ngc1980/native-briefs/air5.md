
## Your domain: the air domain, fifth pass (crate `ngc-air`, which exists)

Worktree `/home/jayjay/thrust-zarch/.claude/worktrees/native-air5`, branch `ngc/native-air5` (created from the current `ngc/native`). Findings file: continue `docs/ngc1980/findings/native-air.md` (read first: "Fourth pass", with its field map and "what the next agent should do first", and how `tests/play/mod.rs` with `tools/golden/air/_support/play.mjs` records a player layer). Exporters: `tools/golden/air/<module>.mjs`; goldens: `native/golden/air/`.

**State.** Merged: every flight model, the AI pilots, the helicopter's control layer, transport / Wasp AI, sling and heavy drop, the damage models, and all four player layers: `JetPlay` and `TomcatPlay` with `hud_state`, `Ch46Play`, `Sr71Play` with `extra` (one host trait, `playkit::PlayWorld`). What decides which aircraft the player is in, how one is boarded, launched, recovered, based and deployed is still only in the JS: the craft hosts. The native program can fly one helicopter and nothing else until they exist.

**Goal, in order:**
1. `units/air/basecraft.js` (436 lines) and `basesr71.js` (175) with `basedeploybench.mjs`: the deploy state machines.
2. The rule parts of `game/js/craft.js` (260), `craftjet.js` (171), `crafttomcat.js` (183), `craftsr71.js` (224): the registry of crafts, the active craft, seats, boarding and leaving, launch and recovery, what each host hands its player layer every frame and takes back. Rendering, cameras, sound, HUD and DOM wiring are not yours: list each such call with the data it is given, so the program can make it.
3. `units/air/airwar.js` (303): the air war's rules (the war agent asks for `pilot::State` to gain the `'deck'` state `AW.deckLaunch` sets: add it with its golden).
4. What the fourth pass could not reach: a CH-46 rotor near-miss record (the cone constant 0.11 is caught by no golden), SR-71 ECM rolls on both sides of 0.35.

`ngc-air` must not depend on `ngc-war`, `ngc-naval` or the model crates: what a host needs from them comes in as an argument or a small trait where the JS takes its callback, and tests feed it from recorded tapes or dev-dependencies.

**Report additionally:** for each host, the exact sequence the program must run each frame to fly that aircraft (which struct it builds, what it calls, what it reads back for the cockpit, the camera and the sound), and what a program needs to switch from the helicopter to a jet and back.

Not yours: models, cockpits, sounds, figures; `native/app/**`.
