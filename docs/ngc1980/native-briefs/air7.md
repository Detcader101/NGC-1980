
## Your domain: the helicopters' host (crate `ngc-air`, module `rotary`)

Worktree `/home/jayjay/thrust-zarch/.claude/worktrees/native-air7`, branch `ngc/native-air7` (created from the current `ngc/native`). Findings file: continue `docs/ngc1980/findings/native-air.md` under a new heading "Seventh pass: the rotary host" (read first: the fourth pass's "Goal 4" note on rotary.js and the unit wrappers, the fifth pass's State block, and how `tests/play/mod.rs` and the craft hosts' tests replay a host against a recorded world). Exporters: `tools/golden/air/<module>.mjs`; goldens: `native/golden/air/`.

**Another agent is in this crate at the same time** (`ngc/native-air6`: crafttomcat.js, airwar.js, the HORNET's wingman path, in `src/` outside `rotary/`). Keep to `src/rotary/**`, your own test and exporter files, and the one-line module declarations you need; do not reformat or move anything else, so the two branches merge cleanly.

**Why.** The war's step (`ngc_war::update`, the sixth war pass) still replays 1,392 calls a golden from the JS's tape because the rotary module's host is not ported: `ROT.update` (1,084), `ROT.tick` (308), and `makeAir` for helicopters. Until it is, no war runs natively.

**State.** Ported in `src/rotary/`: the flight models (CH-46, MV-22, WASP), their AIs (`ch46ai`, `mv22ai`, `waspai`, `transportai`, `tiltpilot`, `pilot`), `rotor`, `rb`, the CH-46's damage and player layer. Not ported: what owns them.

**Goal, in order:**
1. `units/air/rotary/rotary.js` (365 lines): the module the war calls: the registry of rotary aircraft, `update` and `tick`, spawning and removal, what it hands the war and takes back. Golden: whole `ROT.update` / `ROT.tick` calls from recorded states, the way the war's update golden holds them (ask nothing of `ngc-war`: the world it needs comes in as a trait, tests feed it from the tape).
2. The unit wrappers `ch46unit.js`, `mv22unit.js` (77), `waspunit.js`: what a war unit of each kind is made of and does each step.
3. `ch46troops.js` (86) and `embark.js` (102): troops aboard, embarking and disembarking, as far as they are rules. (`squad.js` and `figures.js` are people: another agent's, leave them; take what you need from them as a trait.)
4. `ch46craft.js` (356): the CH-46's craft host, on the pattern of the fifth pass's `craftjet.rs` (its player layer `Ch46Play` is ported).
5. The record the fourth pass could not reach, if the sixth pass has not taken it: a CH-46 rotor near-miss (the cone constant 0.11).

`ngc-air` must not depend on `ngc-war`, `ngc-naval` or the model crates.

**Report additionally:** exactly what the war's `UpdateHooks::rot_update`, `rot_tick` and `make_air` must call in your module and with which arguments (name the fields of `ngc_war`'s unit records you expect, from reading `native/crates/ngc-war/src/update.rs`: do not edit that crate), so the next war pass can take those 1,392 calls off the tape.

Not yours: models, cockpits, sounds, figures; `native/app/**`.
