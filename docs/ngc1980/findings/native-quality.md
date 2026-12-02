# Findings: the whole game to the new soldier's standard (ngc/native-quality0, brief native-briefs/quality0.md)

### State (rewritten at every commit)
- Branch `ngc/native-quality0` from `ngc/native` 2553669c. Documents only: no crate, program file or asset is changed.
- Done and committed: `QUALITY.md` parts 1-8 (f51c0fbe, 2dd52ca3, 901f6fc8, 00ea4214, edge1 note in part 8); SWEEP.md (dd2af715);
  this file (the tables behind QUALITY.md, edge1 folded in, Improvements, not verified).
- In progress: nothing. Nothing uncommitted.
- Next (for the orchestrator): brief wave 1 (QUALITY.md part 5: perf1, heli-edge1, world-sheet1, screen1); start
  the written runs of part 3 at the next free window; put part 7's decisions to him; when edge1's sheets exist,
  re-rank QUALITY.md part 4's unit rows (12, 19, 27, 37, 40) from its fifteen.
- Successor: QUALITY.md's ranks rest on documents; each is marked where it rests on one document alone (part 8).

## 1. What each document says is below the bar (the reading behind QUALITY.md)

Read: the headings first, then the sections that list faults; in the findings, the State block and the sections
"Improvements", "Seen, not done", "Not at the bar", "Not verified", "Left out", "Pictures owed". The JS-era
documents (October) were read for what still applies natively. "Ranks" are QUALITY.md part 4's.

| Document (date of last change) | What it says is below the bar, in short | Ranks fed |
|---|---|---|
| SWEEP.md (2026-11-23) | 104 survey items (X, A, G, F, W, T, U, S, K, M), the 20-item order, 30 small things; the arena; the soldier redo; the Huey's suspected assist fault | all |
| BIBLE.md section 3 (2026-11-14) | the Hornet-and-Huey bar: pure core, bench against published data, model from drawings, interior, systems, sound and voices, tests with screenshots | the bar (part 1) |
| NATIVE.md (2026-11-23) | the parity standard; improvements as named departures; milestones M4 (voices, UI) and M5 (OpenXR) not reached | 16, 17 |
| MW2019-LOOK.md (2026-11-06) | gap table: light with body "large", surfaces "large", buildings "large", soldiers "large", fire lighting its surroundings "medium", film "small" | 4, 10, 23, 30, 31 |
| LOOK-PLAN.md (2026-11-06) | JS-era workstreams; "look-time (optional, ask the user first)" | 4 |
| BLUEPRINT-AUDIT.md (2026-11-03) | JS-era rebuild order; superseded by the roster's and models-audit's fits | 27 |
| PERF-BUDGETS.md (2026-10-28) | JS-era budgets and the LOD kit (cross-fade "without popping") the native `model.rs` does not do | 11 |
| UNIT-BENCHMARKS.md, VALIDATION.md, SIMREPORT.md (2026-10-26) | JS-era: rendered role checks, not envelopes; none runs natively | part 6 |
| ARENA.md (2026-11-23) | no model has flown; perception thresholds uncalibrated; scripted reflexes risk; the program not a client | arena row, 6 |
| SOLDIER.md (2026-11-23) | A1-A9 acceptance; jobs 1-12; decisions on motion and web gear | 3 |
| findings/native.md | the baseline: 17 of 22 views hold the median, none a clean p99; the evening's "nobody but Jay Jay can say whether any of it feels or sounds right" | 1, 5 |
| native-sr71-cockpit (11-23) | the audit of every cockpit: SR-71 picture panels; F-14A RIO consoles as boxes; F-14A / F-18A flat faces; Huey radio stack flat; AH-1T and CH-53D slabs; limited sources for the F-18 and AH-1T panels; 14 pictures owed | 12, 37, 40 |
| native-roster-ground2 (11-23) | 19 pictures owed; crew seats against the report's figures; no interior lighting for vehicles | 19, part 3 |
| native-modes (11-23) | skirmish one-sided; the same first minutes on every seed; the `war` win ends a match early; losses without killers | 20 |
| native-arena, native-arena-bot (11-23) | the assist's slip term; no key, no model flight; airframe occlusion and dial lag not modelled | 6, arena row |
| native-soldier, soldier1, soldier-body (11-23) | the controller not run in the program; the body not loaded; boots, collar, vest, webbing, faces, determinism of the GLB | 3 |
| native-app-war (11-17) | most third-pass runs written, not run; one Tomcat per modex; island guns' parts unmerged; deck crew idle; pause; wheeled guns; no hit flash | 22, 28, 38, part 3 |
| native-app-fx (11-17) | fire a soft mass; waterline fire; bead trails; popcorn splashes; dome fireball; thin smoke; TAA smears tracers; never looked at: muzzle, Mk 82, flak, casings, night | 23 |
| native-app-gfx (11-17) | people and trees not in the rays' scene; glass by rays needs a custom pipeline; two options written, not run | 10 |
| native-app-rounds (11-17) | the reticle never drawn; the rocket sight's airspeed term; the drum unreadable; impacts invisible at 600 m; batches not run | 14 |
| native-app-modes (11-17) | 1.3 s stall starting a war from the menu; ring hidden behind houses; neutral colour as haze; labels under the HUD; passengers not counted | 1, 36 |
| native-app-controls (11-17) | jets' trim keys and nose-wheel steering need crate inputs; tank seat roles; the vehicles' key list on the picture; steering figures reasoned, not from TMs | 2, part 6 |
| native-app-sound, footsound (11-14) | the listening script unanswered; no sample layer; no ground reflection; ships and machines' loops silent; canopy and doors; footsteps dry, centred; a trunk heard twice; no incoming cracks | 5, 16, 28, 33 |
| native-app-flora (11-14) | grass cards off (contact shadows); no wind field or rotor wash; bushes old scans; bark flat; the dither's chequer | 8 |
| native-app-people (11-14) | only a person's `Model::lods` chosen; nothing boards | 11 |
| native-terrain (11-14) | sediment, strata, summits, lakes, visible rivers, a coarser far mesh, the coast | 29 |
| native-fm-audit (11-14) | Huey autorotation and hover damping; Hornet 2 / 7; F-14 no flown row; CH-46, C-130, SR-71 no rows | 7, 15, 34 |
| native-models-audit (11-14) | F-18 canopy 4.9 % high; rooms behind the refit; full-size carrier; `--stand` picture test; every model measured at every change | 27, 30 |
| native-dyn (11-17) | retreating-blade stall's sign; AH-1T autorotation above 90 KCAS; LVTP-7 bow-down trim; PBR seaway; no host for the PBR | 34, part 6 |
| native-roster-air, roster-air2, roster-ground (11-17) | the AH-1T's pilot panel and faces; its source limited; the CH-53D's cockpit, fold, hook, flight model; vehicles' LODs | 11, 37 |
| native-scale (11-14) | missiles on one model; radars' reach unread; FFAR burnout; tracer mixes; squads against aircraft | 14, 24 |
| native-sim (sim5, 11-17) | the jets' cannon kill nothing in 160 wars; R2 at any danger; the kill table's "none"; no save; the `rich` list never pruned | 20, 39, 1 (memory) |
| native-war, native-ground, native-air "left out" (11-13/14) | the delivery runs, motorpool and traffic not ported; the renderer's parts | 19, 35 |
| native-app-huey, hornet, tomcat, drive, foot (11-13/14) | "Not verified (needs a person at the PC)" | 3, 6, 7 |

**Facts checked in the code** (read only): `sea.wgsl` says "The sea is one flat sheet"; `huey.rs:207` builds the
numbers line for the HUD; no time-of-day option and no panic hook in `main.rs`; `huey::fly.run_if(drive::in_huey)`
(`main.rs:777`); `fxdraw.rs` has point lights (the effects' flashes); `jet.rs:18` and `tomcat.rs:23` list the
vignette and click as not done; `jetworld.rs:22` and `tomcatworld.rs:19` say the war gives no units to the radar (a
header that may lag app-war3); `model.rs` chooses levels only for a person. No `ngc_radio` use in the program.

## 2. edge1, folded in (read from `/home/jayjay/thrust-zarch/.claude/worktrees/native-edge1` at the end of this run)

Committed there (head 83764511): the tool (`native/tools/stress/`: `views.mjs`, `sheet.sh`, `batch.sh`,
`sheet.mjs`; the showcase's `--show-pose` and `--show-seq`; the player's five machines and the second wave as
showcase units, with lights for the wheeled units and the Tomcat's glove vanes as states); the views of both waves
with the SR-71's and the roster's owed pictures and reference sets; **world cameras** in `views.mjs` (frame `w`,
world metres), and the M60A3's interior mounted for the seat views. **No sheet exists yet**: batch 1 (UH-1H, F-14A,
F/A-18A, M151, M60A3) was held at 17:58 (keyboard busy), batch 2 is chained after it; no picture had arrived when
this was written. What it changes here:
- **QUALITY.md's Q3 (`world-sheet1`) needs no program change**: edge1's world cameras do what Q3 needs; Q3 depends
  only on edge1's tool being merged.
- **The unit rows of the forty (12, 19, 27, 37, 40) are the documents' faults until edge1's fifteen exist**: re-rank
  them from its sheets when they do (its brief asks for the fifteen worst across the five hero machines).
- **Q14 (`tank2`)**: the M60A3's interior is built in the models crate (edge1 mounted it for the showcase); the
  program's `tanks.rs` does not draw it, which makes the first half of Q14 a smaller job than SWEEP G2 sized it.
- Its uncommitted notes (how to take a sheet, how to add a unit) were seen in the worktree and not relied on.

## Native departures
None: this job changes no code.

## Improvements

**Made by this job:** the game judged by area in one table with a mark for whether anyone has looked; a ledger of
finished work never seen running (part 3), which no document had collected; the forty ranked by how often a player
meets them, with the first step each needs; the jobs in waves with their owned files, so that four can run side by
side; one behaviour harness proposed with its rows per craft and what the existing benches cover; ten decisions
collected with a recommendation each; SWEEP.md's statuses brought up to the day (fourteen rows).

**Seen and not done** (a sentence each on what it would take):
- **The evidence debt is a process fault, not an agent's**: every job that ends while he plays ends unseen. A fixed
  window for pictures (QUALITY.md part 7, decision 1) and a gate step that runs each merged branch's written runs
  before the build is deployed (`native/tools/gate.sh` exists: a list of owed runs beside `gate.list`) would close it.
- **SWEEP.md's survey (2026-11-14) is aging**: about a third of its rows have moved since; a re-survey of the program
  (now 79 files, 34,827 lines against 37 and 17,617 then) by the same method would refresh the thirty small things,
  many of which are fixed (for example the key help and vertical sync) and some of which are not (the font).
- **A unit's sheet and its behaviour table should be one page**: edge1's sheets and part 6's harness rows for the same
  craft, side by side, are the "every part as smart" the user asked for; the harness's output format should let
  `sheet.mjs` print the table under the pictures.
- **The world is never measured as a whole for memory and start-up**: Q1 is briefed to do it; nobody has ever
  written down how long the program takes to start or how much it holds after an evening.
- **The JS-era bibles** (LOOK-PLAN, PERF-BUDGETS, BLUEPRINT-AUDIT, UNIT-BENCHMARKS, VALIDATION, SIMREPORT) describe
  a build that is now the reference; a line at each one's top pointing to the native equivalent (QUALITY.md,
  native.md's baseline, the fit tests, part 6's harness) would stop an agent reading them as current.

## What I did not verify

- **Nothing in the game.** No build, run, picture or sound; every "seen" is another agent's, at its findings' date.
  The ranks of part 4 that rest on one document alone are named in QUALITY.md part 8.
- **Whether the documents' faults are still there**: a fault fixed after its findings file was last written would
  still be listed (the findings named are of 2026-11-13 to 2026-11-23; the jets' radar line in particular rests on
  file headers that may lag app-war3).
- **The benches' exact rows**: part 6's coverage marks are from the benches' check names and the findings' tables,
  not from running them.
- **The time and file estimates of part 5**: each job's owned files are from the documents and file names; a
  `git merge-tree` against the waiting branches (approunds2, appunits1, appfoot2) was not run.
- **edge1's pictures**: none existed when this was written.
