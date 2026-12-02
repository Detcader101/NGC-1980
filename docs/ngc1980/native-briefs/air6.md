
## Your domain: the air domain, sixth pass (crate `ngc-air`, which exists)

Worktree `/home/jayjay/thrust-zarch/.claude/worktrees/native-air6`, branch `ngc/native-air6` (created from the current `ngc/native`, which holds the fifth pass). Findings file: continue `docs/ngc1980/findings/native-air.md` (read first: the "Fifth pass" section with its State block, "what the program runs each frame, per host", and "what the next agent should do first"; then how `tests/jetlayer` and `tests/sr71layer` share a player layer's loaders with a host's test). Exporters: `tools/golden/air/<module>.mjs`; goldens: `native/golden/air/`.

**State.** Merged: every flight model, the AI pilots, the four player layers, and since the fifth pass the craft registry (`craft.js` with `BaseOps`, basedeploybench's 23 checks), the C-130 sortie, the SR-71's host (`base/sr71base.rs`: craftsr71.js + basesr71.js, whole sorties shelter to shelter) and the F/A-18A's host (`craftjet.rs`: craftjet.js, deck to deck). The F-14's host, the air war and three gaps are left.

**Goal, in order:**
1. `game/js/crafttomcat.js` (183 lines) on craftjet's pattern: share `tomcatplay_golden.rs`'s loaders the way `tests/jetlayer` shares jetplay's; import tomcatplay.mjs under its tap.
2. `units/air/airwar.js` (303): the air war's rules, with the pilot's `'deck'` state that `AW.deckLaunch` sets (the war domain asks for `pilot::State` to gain it: add it with its golden).
3. **The HORNET wingman path**, which no golden covers (exit while flying, `idle` flying her, recovered and parked, `enter` from him, the CAP status lines, `recall`). Its pilot is ngc-war's `create_wingman`, and `ngc-air` must not depend on `ngc-war`. Take the pilot in as the trait or argument the JS's callback is, and feed the test from a recorded tape; say in your report what the program (which can see both crates) must pass.
4. The two records the fourth pass could not reach: a CH-46 rotor near-miss (the cone constant 0.11 is caught by no golden), SR-71 ECM rolls on both sides of 0.35. And the mutation the fifth pass could not catch: the HORNET avatar's facing threshold 0.15 (a flight with her nose near vertical).
5. If time remains: `airlift.js`, `airdrop.js`, `jumper.js` as far as they are rules (the fourth pass's "Goal 3" note says what is glue).

`ngc-air` must not depend on `ngc-war`, `ngc-naval` or the model crates: what a host needs from them comes in as an argument or a small trait where the JS takes its callback, and tests feed it from recorded tapes or dev-dependencies.

**Report additionally:** for the F-14, the per-frame sequence in the form the fifth pass gave for the HORNET and the SR-71 (what the program builds, calls and reads back for the cockpit, the camera and the sound, the wing sweep and the RIO's seat included); for the air war, what the program or the war's tick must call and when.

Not yours: models, cockpits, sounds, figures; `native/app/**`.
