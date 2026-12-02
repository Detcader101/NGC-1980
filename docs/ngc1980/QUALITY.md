# NGC-1980: the whole game to the new soldier's standard (the bar, the state, the forty, the jobs)

Jay Jay, 2026-11-23, about 17:50 UTC, after the new infantry model's first pictures: "I want the rest of the game to
be high quality like you just did with the infantry model. Check all the documentation and such to make it so. Make
sure every part is as smart as you Fable 5.2 in terms of quality." The same hour: "Can we make more edge case tests
like you did for the soldiers? it resulted in a very good upgrade." The goal behind both is the one of 2026-11-14
(`SWEEP.md`, "The goal, taken apart"): smooth, realistic, authentic; MW2019's looks and feel, Arma Reforger's
sandbox, DCS's depth. Since 2026-11-23 the simulation is also an arena (`ARENA.md`).

This document is the audit (job `quality0`, 2026-11-23). **It was made from the project's documents only**: no
build, no game window, no picture taken. Where a line rests on one document's word, the document is named; where a
fact was checked in the code it says so. The tables behind it (what each document says is below the bar) are in
`findings/native-quality.md`. `SWEEP.md` stays the list of everything; this is the order to do it in and the bar to
hold it to.

## 0. His additions after this audit was written (2026-11-23, 18:00 UTC), and where they go

"the new controller feels fine. maybe we can implement a new gun such as an m14 with a scope picture in picture with
gpu shaders. and lets also take a look at the building scale and such. I want everything to feel grounded, think a
combo of Arma reforger and r6 with mw2019 graphics. try your best like you did with the soldier remodel." And of the
arena: "would we be able to have a test where we can have rendering on one screen and yaml on another with it being
linked so that we can see how it changes live with human inputs ... like a csgo demo".

| His words | What it becomes | Where |
|---|---|---|
| "the new controller feels fine" | **The new controller is approved**: `NGC_SOLDIER=new` becomes the default (the old path one switch away) in the next build, with the gate's on-foot runs covering both paths. | orchestrator; SOLDIER.md "What stays switchable" |
| "a new gun such as an m14 with a scope picture in picture with gpu shaders" | **`arms1`**: an M14 with a telescope (the sniper's rifle of the period built on it), made as the soldier was (Blender scripts from the rifle's and the telescope's own public manuals, fitted to their drawings, sockets for hands, cheek and eye, levels of detail, a fault-finding sheet), its data in `ngc-soldier` beside the round's ballistics that exist; and **the telescope's picture as a second view of the world drawn into the lens** (a narrow field of view rendered to a texture only while aimed, a lens shader with the reticle, the eye box, the shadow at the edge and the blur outside it), with its frame cost measured against the 6.67 ms budget. | briefed next; needs SOLDIER.md job 3 (the weapon in the hands) to be used in play; a test scene shows it before that |
| "take a look at the building scale and such" | **`world-sheet1`** (this document's Q3) with the buildings first: the new soldier as the ruler in every doorway, room, stair and window (door 0.9 x 2.03 m, ceilings, stair rise, sill heights, counter and furniture heights, against the table in `findings/native-models-audit.md`), the first-person eye in each, then the fault list. | wave 1 |
| "everything to feel grounded ... Arma reforger and r6 with mw2019 graphics" | The bar for the man on foot and what he touches: nothing floats, slides or clips (feet, hands on the weapon, the body against walls and vehicles), sizes are right against him, every action has weight and a sound, the camera is his head. It adds to every job's acceptance: "seen from his eye height, next to him". | this document's part 1 |
| the two screens and the demo | **`arena-view1`** (running): a person flies an arena session in the rendered game with the agent's YAML live beside it; recorded matches play back in the renderer with their YAML and actions. | ARENA.md |

## 1. The bar (what "to the new soldier's standard" means, as something that can be checked)

What made the infantry's redo work, and is the method for every part from now on:

| Step | What the soldier had | What any area must have before it is called done |
|---|---|---|
| 1. A survey before building | `SOLDIER.md`: what exists row by row (keep as data, keep as a rule, replace), the lessons of the earlier attempt, **targets as numbers with their sources**, what it may be built from, what the engine gives | a survey section with a target table: each target a number or a picture, each with its source (a manual, a dated photograph, a published chart, a recording), and the current value beside it |
| 2. A first build judged on fault sheets | nine contact sheets chosen to show faults (turnaround, close parts, stress poses, levels of detail at their distances, old beside new, a dated photograph beside the render), **under each picture what is wrong in it** (`findings/native-soldier-body.md` part 6) | sheets taken *in the program* (the soldier's were Blender renders: he is still not in the game), each picture captioned with its faults; a table of the new against the old with numbers (`findings/native-soldier1.md` part 5: 90 % speed in 0.139 s against 0.339) |
| 3. A second pass briefed from that list | `native-briefs/soldier-body2.md` lists the faults from the sheets and nothing else | the next job's brief quotes the sheet's faults, ranked |
| 4. Plain words about what was not reached | "What I did not verify" in every findings file | the same; and **nothing is closed on a claim**: a row closes with a commit and its proof (`SWEEP.md`, "How the sweep runs" 4) |

Two additions this audit makes, because the documents show they are the gaps between a good job and a game that
is good:
- **Seen in the program, by someone, at the player's own eye point.** At least eleven finished jobs end with
  pictures "written, not run" (the user was playing: `/tmp/PICTURE-HOLD.txt`): the program's newest work is the
  least looked at (part 3).
- **Felt and heard by the user** where only a person can judge: the controller's feel, the Huey's damping, every
  sound. These are asked of him and have been open since 2026-11-14 (part 7).

## 2. The game by area

**Marks:** **seen** = someone looked at it in the program and wrote what is wrong; **measured** = numbers against a
target exist (a bench, a table, a frame time); **never** = nobody has looked at it as a subject, or it does not
exist natively. "Never" is a finding in itself and is ranked high in part 4. Evidence paths are under
`docs/ngc1980/` unless they start with `native/`.

| Area | Where it stands today (one line, its evidence) | Mark | "To the soldier's standard" means (the sheet or table that would prove it) | Its three worst faults, as the documents record them |
|---|---|---|---|---|
| **The infantry** (the player on foot, the war's men) | New controller merged behind `NGC_SOLDIER=new`, measured headless against the old (soldier1 part 5: start 0.139 s vs 0.339, stop 0.161 m vs 0.563); new body exists as Blender renders (soldier-body part 6); **the program still draws the old figure on the old controller by default** | measured (controller, headless); seen (body, renders only) | `SOLDIER.md` "Acceptance" A1 to A9 at 60 / 144 / 360 fps, A9's pictures *in the program* beside the old figure and the 1980 photograph | 1. the old figure ("tacky roblox knockoff", `evidence/native-app-people/people-01-marine-3m.png`) is what a player sees; 2. the new body's boots, vest and webbing are smooth shells and boxes, the coat comes through the vest with arms overhead (soldier-body 01, 04); 3. the new controller has never run in the program (`native/tools/soldier1-owed.sh` not run). In hand: soldier2, soldier-body2, SOLDIER.md jobs 3-12 |
| **UH-1H, outside** | Hi-fi model refitted to TM 55-1520-210-10 (doorway, cabin, skids: models-audit); textured, crewed | seen (2026-11-13/14), measured (the scale table) | edge1's sheet (turnaround, every state, levels at their distances, three-view overlay) | 1. levels switch with no fade (`app/model.rs`, K4); 2. the mid and far doorway sub-pixel past their switch (models-audit); 3. skid contact 0.05 m outboard of the refit (models-audit request). edge1 is taking the sheet now |
| **UH-1H, cockpit** | The best in the game: 28 gauges with bezel, 12 mm recess and glass (sr71-cockpit audit, "UH-1H") | seen; audited in code | a seat sheet (each station at the pilot's eye, into the sun, at dusk) and the audit's (a)-(d) counts | 1. the radio stack: 18 panels drawn flat, 10 knobs placed by a formula, none on the left half (audit); 2. no needle is geometry (drawn on the face's canvas); 3. clear glass with no reflection and the shadow of the glare shield from an 80 m cascade (SWEEP K3, K6) |
| **UH-1H, flight model** | Native tune flown in the program; `validate uh1h` native 66 / 76, port 49 / 76 (fm-audit); hueybench 41 / 41 | measured; **not flown by him** on the native tune | the validation table plus the behaviour table of part 6, and his flight before and after each option | 1. the assist's slip terms appear to turn the nose *away* from a sideslip (SWEEP 2026-11-23; track right 32-50°, nose left 34-6° in 12 s, pedals at zero): suspected, not benched; 2. hover damping (roll, pitch, yaw) about twice Heffley's (fm-audit: "needs the user flying it"); 3. autorotation glide 3.70:1 against the published 4.5 (fm-audit), and the retreating-blade stall's sign questioned (dyn) |
| **UH-1H, systems and weapons** | Cold start by the switches, clickable cockpit, damage by system, real fuel; real rounds, reflex sight, drum and rocket selector behind `NGC_ROUNDS=real` | seen (systems); **the reticle never drawn** (app-rounds) | a scripted run per system (start, failure, fire) with its report lines; the sight sheet from the seat at three ranges | 1. the rocket sight has no airspeed term: 325 m short at 1,500 m at 40 kt, 1,288 m at 3 km and 80 kt (app-rounds); 2. radios and navigation painted on: one function works (SWEEP A6); 3. sling, winch, troops and door not in the program (A9); bombs on a Huey (A5). In hand: approunds2 |
| **F-14A** (outside, both seats, systems) | Launch, trap, both seats, every display live at 6.5-7.1 ms; `validate f14` 12 / 12 but no flown performance row; the TOMCAT's fire reaches the war (app-war3) | seen (2026-11-14) | edge1 sheet; the cockpit audit's counts brought to the Huey's (bezel, recess, glass); a flown validation table | 1. the RIO's side consoles are 23 labelled boxes with painted knobs and 5 still read-outs; 4 painted controls on the pilot's consoles (audit); 2. every instrument a flush disc with a flat ring, no glass (audit); 3. the AWG-9 and RWR see no unit of the war (`app/tomcatworld.rs` header, which may lag app-war3) and the radar tracks everything in its volume (A3) |
| **F/A-18A** | Launch, trap, displays live; `validate f18` **2 / 7** port and native (fm-audit) | measured; seen | the same, and the NFM's Section XI charts as rows | 1. the flight model fails five of seven published rows: take-off weight -20 % (internal fuel), holding fuel flow +59 %, approach AoA +6.4°, take-off roll -16 % (fm-audit); 2. console panels absent, display bezels painted on (audit); its panel layout traced from a limited NATOPS (to be re-sourced); 3. canopy 4.9 % high, gear points sink 0.05-0.12 m parked (models-audit) |
| **The aircraft's sound** | Rotor chop measured against a recording (0.59 / 0.44 / 0.26 against 0.62 / 0.31 / 0.26); weight and space on every engine and gun (app-sound) | measured; **never heard by him** | the listening script answered (app-sound part 10), then spectra against references per scenario | 1. nobody but agents' instruments has heard it; 2. the canopy, doors and hatches change nothing in the inside path (S7); 3. the distance to a parked jet is the JS's fade, not measured |
| **Aircraft he does not fly yet** | SR-71A: a native cockpit built from open photographs, **never seen** (14 pictures owed); KC-130, CH-46E: ported crates, not in the program; AH-1T: model and flight model (validate 37 / 40), to be flown by appunits1; CH-53D: model only | SR-71 cockpit never; others seen on the showcase pad only | edge1's second-wave sheets; a validation table per type; a flown run each | 1. the AH-1T's and CH-53D's cockpits are slabs and blank bezels; "every instrument of the pilot's panel" absent (audit); 2. the AH-1T rests on a distribution-limited manual (SWEEP: his decision, asked 2026-11-17); 3. SR-71, KC-130, CH-46 cannot be flown in the program (A8) |
| **Vehicles and boats** | M151, M35, M60A3, M113 driven (wheeledbench 65 / 65, tankbench 73 / 73), steering with weight; LVTP-7 and PBR dynamics (9 / 10, 5 / 5) not in the program; BTR-60PB, LVTP-7's second pass and interior, LCM-8: **never seen** (19 pictures owed) | seen (2026-11-13/14); measured (benches) | edge1 sheets (first wave: M151, M60A3); a station sheet per seat; the behaviour table of part 6 | 1. buttoned up in a tank you look out through the hull's walls; the thermal sight shows the day picture (G2, G3); 2. a tank's crew of four with one who acts (G5); the wheeled vehicles' guns fly no rounds (app-war3); 3. vehicles' levels of detail not honoured in the program (`Model::lods` for people only: roster-ground, app-people) |
| **Ships** (the carrier and her deck, the others) | The ALBATROSS at 0.44 with her deck crew and catapults; the war's ships heave, pitch and roll | seen | a deck sheet from the deck at a man's eye; a hull at sea state 5 against the drawn sea | 1. hulls ride a sea that is drawn as a flat sheet (T3; checked: `sea.wgsl` "The sea is one flat sheet"); 2. the carrier at 0.44 scale (X0, his decision); 3. the ALBATROSS's fires burn at her waterline, inside the hull (app-fx a16); the war's deck crew does not work the strike wing (app-war3) |
| **World: terrain, rock, sand** | Native terrain the default (eroded massifs, drained valleys: native-terrain); scanned rocks, photographed ground (look steps 8-9) | measured (`terrain_survey`); seen in look steps; **no fault sheet** | a world sheet (part 5, job Q3) at the player's eye points: on foot, the Huey at 30 m and 300 m, the jet at 1,500 m | 1. V-shaped valley floors, no lakes, the rivers only mud (terrain); 2. beyond the zone the land is bare; beyond 12.8 km the source's ground (T8); 3. the zone's 4.7 M-vertex mesh drawn whole, no levels (T5) |
| **World: water and shore** | One flat sheet with four scales of wave normals (`sea.wgsl`), Cox-Munk glitter | seen once (look step 3; fx5-water) | a water sheet: open sea from the air and the deck, the shore from foot, a hull's waterline | 1. no swell (T3); 2. no foam at the shore, no lakes or rivers; 3. the shore never looked at as a subject |
| **World: sky, clouds, weather** | Physical sky, cumulus that shade themselves, cloud shadows (steps 13-16) | seen | four hours from the same cameras; the camera in and above the clouds | 1. one fair-weather cover, no overcast, rain or fog (T2); 2. a camera in or above the clouds not handled (T4); 3. no wind anywhere (A7) |
| **World: vegetation** | Card trees from photographed foliage, scrub with mass, the in-flight cost fixed (app-flora3) | seen; measured (pop meter) | a world sheet with the levels at their distances and a slow approach as frames | 1. the levels' dither reads as a chequer inside a band; 2. grass cards off by default (contact shadows), the clutter's bushes still the first pass's scans; 3. no wind field and no rotor wash on grass or crowns; village trees end at 630 m (app-flora "Improvements") |
| **World: buildings, rooms, roads, air base, cave bases** | Texture sets by class on boxes (step 7); the air base drawn (apron view 5.05 ms); rooms, ruins, cave bases not in the program | **never** as a subject (no sheet); air base measured as a frame only | a village sheet at eye level, a doorway, the air base from the ground | 1. buildings are painted boxes (MW2019-LOOK gap table: "large"); 2. no room can be entered, houses do not fall (T6, T9); 3. four islands cannot be taken without the 2D cave (W4) |
| **Light and atmosphere** | Seventeen look steps: GTAO, TAA, auto exposure, bloom, bounce, baked occlusion; ray-traced sun shadows and reflections exist behind `--rt` (off) | seen (per step) | MW2019-LOOK's comparison cameras at dawn, noon, dusk, night; seat views into the sun | 1. always the same summer noon (checked: no time-of-day option in `main.rs`); 2. no haze or shafts (K2; MW2019-LOOK: "large"); 3. no local light but the effects' flashes (fxdraw.rs's point lights): no landing light, head lamps or panel lighting (K1) |
| **Effects** | Three passes: smoke lit and billowing, one streak for every round, the war's debris, decals and fire slots (app-fx) | seen (a3-a16) | an effects sheet by kind and range (and at dusk), with its cost pairs | 1. fire at a wreck is a soft orange mass (app-fx "Not at the bar"); 2. burning fragments' trails are beads, splashes are popcorn, the fireball a cut dome; 3. **not looked at**: the 105 mm muzzle, a Mk 82, flak close, casings, smoke swallowing the camera, anything at night |
| **Sound** (engines, weapons, world, voices, radio) | Synthesis rendered as Chrome does; the war, the man on foot and every craft heard; one clock; a device that comes back | measured; **never heard by him** | his listening script, then a sheet of spectra and loudness per scenario | 1. no voice is heard (S3): the crew chief, air boss, LSO and squad are ported and silent; 2. no recorded transients (S1); 3. machines' loops and ships silent; footsteps dry with no left and right; a round into a trunk heard two or three times (footsound) |
| **The war** (the AI as seen, the commander, the modes) | On its own thread; a failed war stands still; three modes balanced by ten-seed matches (advance 6 / 4, hold 3 / 7); 80-war soak clean after F6 | measured (headless); seen (`war3-fight`) | the soak's table; a war watched from the player's places at three moments | 1. the jets' cannon kill nothing in 160 wars (sim5); 2. every seed gives the same match for its first minutes; skirmish of two AIs one-sided 10 / 0 (modes2); 3. a third to a half of the losses have no killer (sim5); the rules an arcade strategy game's (W1) |
| **The interface** (HUD, map, menus, bindings, test menu) | Pause with saved settings, F9 bindings and axes, test menu, key help behind F12 (app-controls) | seen (c7 runs) | a sheet of every craft's screen before and after, at two resolutions | 1. in the seat the pilot still reads a numbers line (checked: `huey.rs:207` `huey_line` feeds `hud`), messages are hyphenated capitals, the font has no degree sign (U1, U8, U9); the vehicles' key list is on the picture always (app-controls); 2. no map, compass or kneeboard (U3, U4); 3. no crash file (checked: no panic hook in `main.rs`), no title, start-up unmeasured (U10, U11, M11) |
| **Performance and smoothness** | Baseline of 22 views on 2026-11-17: 17 hold 6.67 ms by their median, **none has a clean 99th percentile**, nine have a frame over 10 ms (native.md "The benchmark baseline") | measured once, on a loaded PC | the 22 views × 3 on a quiet PC; a hitch log in every run; start-up to first frame | 1. the Hornet's flight 7.24 ms median, 11.9 ms p99; the Huey's lift-off, the jeep, the deck views over; 2. the stalls a player feels are outside the measurement (M2): a war started from the menu stalls 1.3 s (app-modes); a Tomcat model per modex is 365 ms (app-war3); 3. never measured on a quiet PC, never on another GPU, never for memory over an evening |
| **The arena** | E0: a Huey seat at 360 Hz, the YAML feed, the responsiveness curve (delay, not rate, ends flying: nothing lands at 800 ms); the first opponent's harness built, **no model called** (no key on the PC) | measured (headless); never with a model or a person | ARENA.md's phases' proofs | 1. no flight by a model yet; 2. the Huey's suspected assist fault is felt by every entrant; 3. the perception filter's thresholds are uncalibrated against a person (no scene for it) |

## 3. What nobody has ever looked at

Each line is either something built and never seen in the program, or a part of the game that has never been
looked at as a subject. The first group is cheap to close (the runs are written); the second needs a sheet or a
survey.

**Built, written up, and never seen running** (all "written, not run" because the picture hold was on while he
played; from the State blocks named):
| What | Owed by | Its runs |
|---|---|---|
| The SR-71's native cockpit | sr71-cockpit | 14 pictures (`scratchpad/sr71cockpit1/shots.sh`, text in the findings); **edge1 takes them** |
| BTR-60PB, the LVTP-7's second pass and interior, the LCM-8 | roster-ground2 | 19 pictures; **edge1 takes them** |
| The new soldier's controller in the program | soldier1 | `native/tools/soldier1-owed.sh` (12 runs) |
| The new soldier's body in the program | soldier-body1 | not loaded by the program at all: soldier2 |
| The reflex sight's reticle, the drum, the selector, rockets and every jet tracer on real rounds; the war on real rounds | app-rounds | batches 1-3 (SIGSTOPped or not started); **approunds2 is briefed for it** |
| The man on foot in the war; seed 2's warp; the close and deck war cameras; the war's cost pairs | app-war3 | `w3-seed2`, `w3-foot`, `w3-real`, `w3-close`, `w3-deck`, pairs |
| The last fire change; the far-tracer colour; the effects' test-menu page; the second battle cost pairs | app-fx | a17, c3-c8 (`scratchpad/appfx/after.sh`) |
| Ground relief and depth of field while aiming | app-gfx | `--relief-ground`, `--dof` |
| The AH-1T's darker canopy glass | roster-air | one picture |
| A whole match to its banner; a death by the war's fire; two restarts | app-modes | not scripted |
| Foot help hidden | app-controls | one run |

**Never looked at as a subject** (no sheet, no survey, or nothing exists natively):
- **The world at the player's eye**: rock, roads, the shore, the village at eye level, the air base from the
  ground. The look steps' pictures were taken to show a step working, not to find faults.
- **Dusk, dawn, night, weather**: they do not exist (T1, T2); nor rooms, ruins, cave bases, civilian life, traffic
  (T6, T7, T9, W4, G10).
- **Sound by the user's ears**: every sound in the program; the listening script has been with him since
  2026-11-14.
- **The native flight models flown by a person**: the Huey's native tune and options, the jets (fm-audit, "not
  flown by a person").
- **The seat into the sun** (glass, glare, the near shadow), **8 g in a jet** (no vignette is drawn), a **tank's
  stations from inside**.
- **Smoothness as a player feels it**: hand-overs, first uses, an evening's memory growth (the war's `rich` list is
  never pruned: sim5), a quiet PC, any other GPU, start-up time.
- **The arena with a model or a person in it.**

## 4. The forty, ranked by how often and how closely a player meets them

**How ranked.** First by how often: **E** every frame of every session; **M** every minute in the place or craft
where he spends most time (the Huey, the pad, the ground at low level, on foot); **S** once or several times a
session (a sortie, a fight, a hand-over); **R** rarely, or only in one mode or craft. Within a class, what is close to
the eye and what decides whether the game reads as real ranks above what is far or a matter of depth. A fault that
nobody has looked at ranks as if it were as bad as the documents suspect: an unknown on screen every minute outranks
a known fault seen once. "First step": **survey** (targets as numbers before building, as the infantry had),
**sheet** (fault-finding pictures first, as the units are getting from edge1), **bench** (a headless table first),
**brief** (can be briefed directly), **decision** (his). "In hand" names a running or briefed job (not planned again
in part 5).

| # | Fault | Area | Met | Evidence (document) | Where it lives (as the documents say) | First step |
|---|---|---|---|---|---|---|
| 1 | **Frame pacing has never met the budget as a player feels it**: no view has a clean 99th percentile, five of 22 miss 6.67 ms by their median (the Hornet's flight 7.24 / 11.9 p99), nine have a frame over 10 ms; the stalls a player feels (first uses, a war started from the menu: 1.3 s; a Tomcat per modex: 365 ms) are outside the measurement, which starts after a 240-frame warm-up; never measured on a quiet PC | performance | E | native.md "The benchmark baseline"; SWEEP M2, M3; app-modes; app-war3 | `app/main.rs` (the measurement), `native/tools/bench/`; the stalls in `warland.rs`, `modes.rs`, `warair.rs` (one Tomcat model) | bench (measure, then fix) |
| 2 | **The screen is a debug overlay**: in the seat the pilot reads a numbers line over live gauges, a capitals hint, messages as hyphenated capitals ("FLAME-OUT - AUTOROTATE"), a font without a degree sign (a heading reads " C"); the vehicles' key list on the picture always; zone labels under the HUD | interface | E | SWEEP U1, U8, U9, small things 7, 11; app-controls "Improvements"; app-modes | `huey.rs` `hud` (line 207 `huey_line`, checked), `jet.rs`, `tomcat.rs`, `drive.rs`, `tanks.rs` text; ngc-ground's hint | brief |
| 3 | **The old infantry figure and controller are what the program shows** (the figure he called a "tacky roblox knockoff") | infantry | E (on foot, and every Marine near the camera) | SWEEP 2026-11-23; SOLDIER.md | `people.rs`, `foot.rs`; new: `ngc-soldier`, `native/assets/soldier/` | **in hand**: soldier2, soldier-body2, SOLDIER.md jobs 3-12 |
| 4 | **Always the same summer noon**: one sun, a fixed base exposure, no haze or sun shafts; MW2019's look lives at dusk and in air with body | light | E | SWEEP T1, K2; MW2019-LOOK gap table ("large"); checked: no time option in `main.rs` | `app/main.rs` (sun, exposure), `look.rs`, `clouds.rs` | survey |
| 5 | **No sound has been heard by the person it is for**, and every transient (a report, a blast, an impact) is synthesis: Modern Warfare's guns are layered recordings | sound | E | SWEEP "Nobody has listened"; app-sound part 10, "Improvements" (S1) | `app/sound.rs`, `ngc-audio`; a sample player would be new | decision (his ears), then brief |
| 6 | **The Huey's assist turns her nose away from a sideslip** (suspected: in a trace the track turned right 32-50° while the nose went left 34-6° in 12 s, pedals at zero); every flight at speed with the assist fights it, and so does every arena entrant | UH-1H flight | M | SWEEP 2026-11-23; native-arena "Requests" 1 | `ngc-air` `heli.rs` `assist` (`- beta * fast * 0.8`, `- beta * 0.2 * fast`); same in `heli.js` | bench |
| 7 | **The Huey's hover is about twice as damped as Heffley's** in roll, pitch and yaw: the hover, which is where she lives, does not feel like hers | UH-1H flight | M | fm-audit "Improvements"; SWEEP (asked) | `ngc-air` `huey.rs` (the rate-flapping gain 0.62, the `-600 wb.x` damper) | bench, then his flight (decision) |
| 8 | **The ground at low level has never had a fault sheet**: the trees' level dither reads as a chequer, grass cards are off by default, the clutter's bushes are the first pass's scans, no wind field or rotor wash moves anything, village trees end at 630 m with no canopy behind | world (vegetation, ground) | M | app-flora "Improvements"; SWEEP flora row | `flora.rs`, `nature.rs`, `clutter.rs`, `trees.rs`, the nature shaders | sheet |
| 9 | **Aircraft fly through trees, buildings and wires**, and wires are not drawn: low flying is what the Huey is for | world / aircraft | M | SWEEP A2, T10 (carried) | `hueyworld.rs`, `jetworld.rs`; `naturehost::zone_trees`, `ngc_world::solid`; `world.rs` (no power lines) | brief |
| 10 | **The seat views: glass is a clear pane and the first shadow cascade is 80 m long**, so the canopy never glares or dirties and the shadows of the glare shield and the hands are drawn at a field's resolution | light / cockpits | M (every seat view) | SWEEP K3, K6; app-gfx (glass by rays needs a custom pipeline) | `look.rs`, `app/main.rs:674` (cascades), `model.rs` (glass not mapped) | brief (with a seat sheet) |
| 11 | **Levels of detail**: aircraft and vehicles keep their full model at every range (only a person's `Model::lods` are chosen), parts switch at a band's edge with no fade | look / performance | M | roster-ground "Improvements"; app-people "Next" 2; SWEEP K4 | `model.rs` (`lod_range`, `apply_lod_ranges`) | brief |
| 12 | **The jets' and the Huey's instruments are flat**: the F-14A's faces are flush discs with a flat ring, the RIO's side consoles 23 labelled boxes with painted knobs, the Hornet's consoles absent and its bezels painted, the Huey's 18 radio panels drawn flat | cockpits | M (in the jets) | native-sr71-cockpit "Audit of every cockpit" | `ngc-models-air` `tomcatcockpit.rs`, `tomcatdraw.rs`, `jetcockpit.rs`, `jetdraw.rs`, `uh1panels.rs` | sheet (edge1, seats), then brief |
| 13 | **The sea is a flat sheet under ships that heave, pitch and roll**; no swell, foam or shore | world (water) / ships | M at sea and on the deck | SWEEP T3; checked: `sea.wgsl` header | `look.rs` step 3, `sea.wgsl`; `Sim::sea_y` is the ships' surface | brief (with a water sheet) |
| 14 | **Real rounds are off by default**: the door gun reaches 135 m beside a rifle on real ballistics; on Real the reticle has never been drawn and the rocket sight lacks its airspeed term | weapons | M in a fight | SWEEP X1, "Real rounds on screen"; app-rounds | `scale.rs`, `reticle.rs`, `ngc-air` `hueysight.rs:41` | **in hand**: approunds2 |
| 15 | **The F/A-18A's flight model fails five of seven published rows**: internal fuel (take-off weight -20 %), holding fuel flow +59 %, approach AoA +6.4° (flap and slat lift), take-off roll | F/A-18A flight | M in the Hornet | fm-audit "Current tables", "Improvements" | `ngc-air` `jet.rs` (`FUEL_MAX`), the airframe's flap / LEF terms; native options only | bench |
| 16 | **No voice is heard**: the crew chief, the air boss, the LSO, tower, wingman, RIO and the squad are written, ported and silent | sound | S (every launch, landing, fight) | SWEEP S3; footsound ("Sol's voice engine is not in the program") | `ngc-radio` (ported), `app/sound.rs`; Sol owns the rules | survey |
| 17 | **No map, compass or kneeboard**: the war cannot be read (a feed of three fading lines), the spawn choice is a list of distances, the checklist is a capitals hint | interface | S | SWEEP U3, U4, W6; app-modes "Improvements" | the program (new); the zone grid for the sheet | survey |
| 18 | **The jets' radar and RWR see nothing of the war, and the Hornet's weapons hit nothing** (the Tomcat's fire now reaches it) | F-14A, F/A-18A | S | SWEEP A1; `jetworld.rs:22`, `tomcatworld.rs:19` headers (checked; they may lag app-war3) | `jetworld.rs`, `tomcatworld.rs` from `ngc_sim::Sim` (`aircraft()`, `units()`, `threats()`) | brief |
| 19 | **A tank from inside**: buttoned up you look out through the hull's walls, the thermal sight shows the day picture, one of four crew acts | vehicles | S | SWEEP G2, G3, G5 | `tanks.rs`; `ngc-ground` (a crew module beside the port) | sheet (edge1 M60A3), then brief |
| 20 | **The war, watched, repeats and is lopsided**: the jets' cannon kill nothing in 160 wars; every seed gives the same first minutes; skirmish between AIs is won 10 / 0; a third to a half of the losses have no killer | the war | S | native-sim "Improvements (sim5)"; native-modes "The balance", "Improvements (second pass)" | `ngc-air` `pilot.rs` (gun modes, `Gun::range`); `ngc-modes` (the mode's own dice); ngc-sim's kill table | bench |
| 21 | **Getting in and out is a key that teleports, and every camera change is a cut** (the chase camera has no lag, the hand-over a cut across the map) | sandbox / feel | S (every hand-over) | SWEEP F1, M9 | `drive.rs` (the hand-over table), `huey.rs:720-727` (chase) | brief (cameras); SOLDIER.md job 6 (seats) |
| 22 | **The world stops where the player is not**: a Huey left turning is frozen and burns nothing; a source he leaves goes silent instead of fading | sandbox | S | SWEEP M8, S4 | `app/main.rs:777` (`huey::fly.run_if(in_huey)`, checked), `sound.rs` | brief |
| 23 | **Fire and explosions short of the bar**: fire at a wreck is a soft orange mass, the carrier burns at her waterline, burning fragments leave beads, splashes are popcorn, the fireball a cut dome; smoke at 300 m thin | effects | S | app-fx "Not at the bar" | `fxdraw.rs`, `warfire.rs` (the waterline offset), `ngc-fx` | brief |
| 24 | **The scale the game is built at**: the carrier at 0.44, the jets in air four times as dense (half true speed), radar to 4 km, a 5 km theatre | aircraft / ships | S (every jet sortie) | SWEEP section 0, X0-X4; fm-audit "What real speeds mean" | `ngc-air` `AfTune::native` exists; the deck plan's scale | decision |
| 25 | **The first minute and the worst minute**: no title, start-up never measured, 31 MB of textures decoded at each start, and a panic leaves no file | interface / performance | S (every start) | SWEEP U10, U11, M11, K8; checked: no panic hook in `main.rs` | `app/main.rs`, `matlib.rs`, `native/tools/materials` | brief |
| 26 | **The jets cannot be clicked, black out without a vignette, and start on a ten-second key** | F-14A, F/A-18A | S | SWEEP A10, A11; `jet.rs:18`, `tomcat.rs:23` (checked) | `jet.rs`, `tomcat.rs` (the Huey's `pickSwitch` path) | brief |
| 27 | **The jets' models**: gear points sink 0.05-0.12 m parked (tail-down), the F/A-18A's canopy 4.9 % high, its panel traced from a limited NATOPS | F-14A, F/A-18A | S (close, on the deck) | models-audit "Requests"; sr71-cockpit audit (sources) | `ngc-air` gear points (native option), `ngc-models-air` `jetmodel`, `jetcockpit` | sheet (edge1), then brief |
| 28 | **Under fire on foot nothing happens until a hit**: no near-miss crack, flinch or dust, no hit flash; rounds into walls are silent (the raycast knows no walls) | infantry in the war | M on foot in a fight | SWEEP F4; footsound "Improvements"; app-war3 | `warfoot.rs`, `footworld.rs`, `footsound.rs`; the war's snapshot (live rounds) | brief (after soldier jobs 3-4) |
| 29 | **The terrain's next pass**: V-shaped valleys, no lakes, rivers only mud, bare land beyond the zone, no ground levels | world (terrain) | M from the air | native-terrain "Improvements"; SWEEP T5, T8 | `ngc-world` `erode.rs`, `hydro.rs`; `app/ground.rs` | sheet (Q3), then brief |
| 30 | **Buildings are painted boxes; no room can be entered; houses do not fall**; the rooms do not follow the refitted shells | world (buildings) | M on foot in a village | MW2019-LOOK gap table; SWEEP T6, T9, K9; models-audit | `ngc-models-world`, `ngc-world` `rooms.rs`, `app/world.rs` | survey |
| 31 | **No local light** of a craft: landing light, head lamps, panel and dome lights (only the effects' flashes light anything) | light | S (meaningless until #4) | SWEEP K1, G12; roster-ground2 (no interior lighting) | `fxdraw.rs` has point lights; the crafts' lamps are switches only | brief (after #4) |
| 32 | **No wind and no weather**: nothing that flies feels wind, one cloud cover, no rain, fog or wet ground | world / aircraft | M (every flight) | SWEEP A7, T2 (carried) | `ngc-air` flight models (a new optional input), `clouds.rs` | survey |
| 33 | **The sound world's gaps**: machines' loops and ships silent, footsteps dry and centred, no hollow deck, no ground reflection, a round into a trunk sounds two or three times | sound | M | app-sound and footsound "Improvements" | `sound.rs`, `footsound.rs`, `footworld.rs` (the trunk: Sol rules) | brief (after #5) |
| 34 | **The Huey's autorotation** glides at 3.70:1 against 4.5, and the retreating-blade stall's sign is questioned | UH-1H flight | S (every autorotation) | fm-audit; dyn "Improvements" | `ngc-air` `huey.rs` (the windmill state's induced factor, the H-force) | bench |
| 35 | **The Huey's work is missing**: radios and navigation painted on, no sling, winch, troops or door; bombs on a Huey | UH-1H systems | S | SWEEP A5, A6, A9 | `hueyworld.rs` (the world answers "none"), `ngc-air` sling (ported) | brief |
| 36 | **A mode on screen**: the zone ring hidden behind houses, the neutral colour read as haze, the Huey's passengers not counted, a jet or vehicle lost not leading to the spawn choice | the war (modes) | S in a mode | app-modes "Improvements" | `modes.rs` | brief |
| 37 | **The AH-1T's and CH-53D's cockpits are slabs and blank bezels**, and the AH-1T rests on a distribution-limited manual | aircraft not flown yet | R now, S once appunits1 makes her flyable | sr71-cockpit audit; roster-air2; SWEEP (asked) | `ngc-models-air` `ah1tmodel.rs`, `ch53dmodel.rs` | decision, then survey |
| 38 | **Small faults of the war on screen**: every escort modex 201 and the AI Tomcat's wings fixed; the wheeled vehicles' guns fly no rounds; pause does not stop the war's thread | the war | S | app-war3 "Improvements (third pass)"; SWEEP K10 | `warair.rs`, `drive.rs` (`GunRounds::update` never called), `war.rs` (`WarThread::pause`) | brief |
| 39 | **A war cannot be saved and ends without a word** (no debrief) | the war / sandbox | R (once an evening) | SWEEP W7, W14; sim5 | `ngc-sim` (serialisation: "large"); the program (debrief from `Sim::log`) | brief (debrief); survey (save) |
| 40 | **The SR-71, KC-130 and CH-46 cannot be flown**, and the SR-71's new cockpit has never been seen | aircraft not flown yet | R | SWEEP A8; sr71-cockpit "Pictures owed" | `ngc-air` (ported), the program (new hosts) | sheet (edge1 has the SR-71), then brief |

**Just outside the forty:** a floating origin for the air base 8 km out (T11); civilian life and traffic (T7, G10);
the commander's radio menu (W5); other players; the game-master view (W8, which is also the best test tool there
could be); the arena's perception calibration (an afternoon with him).

**What the ranking says, read across it.** Nine of the first fifteen are met every minute or every frame, and five
of those nine have never been looked at as a subject or never heard (1, 4, 5, 8, 10). The documents are full of
careful work on what a player meets once a session (the war's rules, the scale, the roster) and thin on what he
meets every second (the screen, the light, the ground at low level, the seat view, the frame time as felt). The
first wave in part 5 is built on that.

## 5. The jobs, in waves

Each job is one agent's. "Owns" are the files it may edit (others' files: read only; a request goes in its
report). **Every job keeps the exact ports exact**: an improvement is a named native departure beside the port,
switchable back (`NATIVE.md`, "Better than the reference"); no golden is touched; `game/js/**` is never edited.
Every job ends with the method's four steps: a target table with sources, a sheet or a new-against-old table, a
ranked list for the next pass, "What I did not verify". At most four run side by side (the account's limit).

**Running or briefed, not planned again (wave 0).** Running: `soldier2`, `soldier-body2`, `edge1`, the arena's
first opponent (its flights wait for the key: part 7). Briefed and waiting: `approunds2` (#14), `appunits1` (the
AH-1T, LVTP-7 and PBR as crafts), `appfoot2` (classes, his keys, the pad); SOLDIER.md jobs 3-12. `appunits1` and
`appfoot2` both edit `binds.rs` and `testui.rs`: one after the other. **The written runs** of part 3 that no job
owns (`soldier1-owed.sh`; app-war3's `w3-*` and pairs; app-fx's a17 and c3-c8; app-gfx's two; app-controls' one)
are the orchestrator's to start at the next free window: they cost no agent, an hour to read, and three of them
decide whether finished work is right.

### Wave 1 (the argument)

| Job | What | Delivers (its proof) | Numbers it must meet or report | Depends on | Owns | Must not touch |
|---|---|---|---|---|---|---|
| **Q1 `perf1`** (#1, #25 in part) | Smoothness measured as a player feels it: a hitch log in every run (each frame over 13.3 ms with its time, the craft, what was built or spawned in it), start-up to first frame, the GPU's time per pass (`--gputime` exists) for the five views over budget, the 22 views × 3 on a quiet PC beside the baseline, an evening's memory (a 30-minute `--war` run), the worst frame across each hand-over | a findings table: view, median, p99, worst, the hitch log's top ten with their causes, start-up, memory at 0 / 15 / 30 min; a ranked list of costs to cut (the brief of Q7) | report against: every view's median ≤ 6.67 ms; p99 ≤ 8.0 ms; no frame over 16.7 ms after the warm-up or across a hand-over | a quiet PC (his gaming close-out; part 7) | new `app/perf.rs`; marked lines in `app/main.rs`; `native/tools/bench/` | the crates; `look.rs` defaults (it measures, it does not cut) |
| **Q2 `heli-edge1`** (#6, #7, #34; part 6's harness) | The behaviour harness (part 6) and the Huey's table in it; the assist's slip term benched against the JS and, if a defect, `AssistTune` beside it; the autorotation's rotor excess fitted to TM 55-1520-210-10 Fig 9-2; hover damping candidates for his flight | the Huey's behaviour table, exact port against each native option, every row with its source; traces of the slip trace's case before and after | zero-pedal turns at 60 / 80 / 100 kt with the assist: steady sideslip ≤ 2°, heading and track within 3° after 12 s; glide 4.5:1 ± 0.2 at best-glide speed; rate of descent within ± 10 % of Fig 9-2 at five speeds; Lp, Mq, Nr within ± 30 % of Heffley as an option (the default unchanged until he flies it) | nothing | `ngc-air`: `heli.rs` (a tune beside `assist`), `huey.rs` (`Tune` fields), new `examples/edge.rs`, `tests/edge_huey.rs`; the harness's crate if the orchestrator adds it (part 6) | the exact port's path (bit-identical with the options off), goldens, the program |
| **Q3 `world-sheet1`** (#8, #13, #29, #30 seen; part 3's unseen world) | The method's step 2 for the world, with edge1's tool: ground and rock at eye level, vegetation at 5 / 15 / 60 / 320 m and a slow approach as frames, grass on and off, the village and a doorway, roads, the air base from the ground and 300 m, the shore from foot and 30 m, the sea from the deck and 300 m, a hull's waterline at sea state 5, the sky from the ground and from 1,700 and 3,000 m, the deck at a man's eye, the Huey's view at 30 and 300 m over each surface; MW2019-LOOK section 4's comparison cameras; under each picture what is wrong | contact sheets in `evidence/native-world/`, the fifteen worst faults of the world ranked, each with its file; a new-against-old pair wherever an option exists (`--terrain source`, `NGC_GRASS`) | none to meet: this is the survey that sets Q5, Q9, Q16's numbers | edge1's `native/tools/stress/` merged | `native/tools/stress/world/*.views` (new), its evidence and findings | the program (a camera it cannot set goes on the list) |
| **Q4 `screen1`** (#2, #36's screen parts) | The clean screen: nothing in a seat but messages and the sight's own lines; outside one compact strip; messages in sentence case as subtitles with a speaker; a font shipped with the program (open licence, in CREDITS.md) with every sign the game writes; the vehicles' key list behind F12 with the situational lines kept; mode labels below the HUD's box, the zone ring visible through houses beyond 150 m, a neutral colour that does not read as haze | a sheet of twelve views (every craft's seat and chase, on foot, a mode) at 1080p and 1440p, before and after | in a seat no text but messages (≤ 2 lines, faded in ≤ 6 s) and the drum's line; outside, a strip ≤ 4 % of the screen's height; "EGT 540 °C" and "HDG 045°" drawn as written; nothing in capitals but the panels' own placards | `approunds2`, `appunits1`, `appfoot2` merged (they edit the same HUD functions) | new `app/hudtext.rs`; marked blocks in the `hud` functions of `huey.rs`, `jet.rs`, `tomcat.rs`, `drive.rs`, `tanks.rs`, `foot.rs` and the new crafts' files; `modes.rs` labels and ring; `native/assets/fonts/`; CREDITS.md | the crates' strings (the program maps them; the ports stay) |

**Why these four first.** The ranking's lesson is that the game has been made deep where a player looks once a
session and left unexamined where he looks every second. Wave 1 takes the four things met most often that need
nobody's decision. **Q1** because "smooth" is the first word of his goal and the only measurement there is was taken
on a loaded PC with the felt stalls designed out of it: every later job argues its cost against Q1's numbers, so it
goes first. **Q2** because the Huey is where the program opens and where the arena seats every entrant, and her
three known flight faults are already located to a term or a constant: a cheap, certain gain in every session, and it
builds the behaviour harness that turns his "more edge case tests" into one command for every craft (part 6).
**Q3** because the ground, the trees, the sea and the village are in every picture and have never been judged as
the soldier was judged: it is the survey that the light, sea, vegetation and terrain jobs will be briefed from, and
it edits no file. **Q4** because the screen's text is in every frame and the fix is small and sure; it waits only
for the three briefed program branches that edit the same functions, and then retrofits the new crafts' HUDs at the
same time. **Not in wave 1, and why:** the light (#4) is the largest single change to the look but needs a survey
and owns `look.rs`, which Q5 should hold alone once Q3 has shown what noon gets wrong and Q1 what the budget leaves;
voices (#16) and the map (#17) need surveys and the infantry owner's rules; the scale (#24) needs his word.
None of the four touches a running job's file (Q1: `main.rs` marked lines only; soldier2 adds its own file).

### Wave 2 and after

| Wave | Job | What (ranks) | Delivers | Numbers | Depends | Owns |
|---|---|---|---|---|---|---|
| 2 | **Q5 `light1`** | Time of day (dawn, dusk; night later), a near shadow cascade in the seats and on foot, glass with reflection, grime and glare (#4, #10, #31's crafts' lamps as the first local lights) | survey (sun path, exposure range, the comparison cameras); a four-hour sheet from Q3's cameras; seat views into the sun before and after | each view within Q1's budget at every hour; exposure's trace with no jump | Q1, Q3 | `look.rs`, `clouds.rs`, the sun's lines in `main.rs`, the crafts' lamp lights (new `lights.rs`) |
| 2 | **Q6 `collide1`** | Aircraft against trees, buildings and wires; power lines drawn (#9) | a scripted flight into a tree line and a wire: strike events and damage in the report; a picture of the lines | no false strike in the 22 views' flights | appunits1 merged (shared hosts) | marked blocks in `hueyworld.rs`, `jetworld.rs`, the AH-1T's host; new `collide.rs`; `world.rs` (line meshes) |
| 2 | **Q7 `perf2`** | What Q1's log names: first-use stalls (war start, a Tomcat per modex built once with its canvases per modex), vehicles' and aircraft's levels honoured with a fade, instanced track links (#1, #11, #38's modex) | the 22 views × 3 before and after; Q1's hitch log empty of first uses | Q1's numbers | Q1 | `model.rs`, `warair.rs`, `warland.rs`, `warmodel.rs`, the stalls' files Q1 names |
| 2 | **Q8 `cockpit2`** | The jets' instruments to the Huey's standard: bezels, recessed faces, glass; the RIO's consoles built; the Hornet's consoles; the Huey's radio stack as panels (#12) | edge1's seat sheets before and after; the audit's (a)-(d) counts | (c-drawn) panels 0; every live face behind a bezel and glass | edge1's sheets; part 7 (the Hornet's limited layout) | `ngc-models-air` cockpit modules (native builds beside the ports) |
| 3 | **Q9 `sea1`** | The sea displaced by the ships' own surface near the camera, swell and foam, the shore (#13); the PBR's and LVTP-7's seaway | a water sheet (Q3's cameras) before and after; a hull's waterline at sea state 5 | the waterline within 0.2 m of the drawn surface; frame within budget | Q5 (look.rs), Q3 | `sea.wgsl`, new `sea.rs` |
| 3 | **Q10 `voices0`** | Survey: which calls the player meets first (the crew chief, air boss, LSO, tower, the squad), the speech bank and the radio models, what the program needs from the infantry owner's rules (#16; U8's speech side) | a survey with the calls as a table (when, who, over what) and a tape of a launch | each call at its moment on the tape | Q4 (subtitles); Sol's rules | findings only; a brief for `voices1` |
| 3 | **Q11 `map0`** | Survey and first build of the analog map and kneeboard: the zone as a printed sheet, reports with their age, the spawn choice on it, the checklist for the phase (#17) | pictures at three zooms; the marks after a warped war | the map drawn once (no per-frame cost) | Q4 | new `map.rs`, `kneeboard.rs`; `modes.rs`' spawn list |
| 3 | **Q12 `jetfm1`** | The Hornet's fuel, flap and slat lift, fuel flow; the jets' gear points; the jets' behaviour tables in Q2's harness (#15, #27's gear) | `validate f18` and the jets' edge table, port against native | f18 ≥ 6 / 7 rows; parked within 0.02 m of the drawing's ground line | Q2 | `ngc-air` `jet.rs`, `airframe.rs` tunes, gear points (options) |
| 4 | **Q13 `jetwar1`** | The radar and RWR fed from the war, the Hornet's fire into it; the wheeled guns' rounds; the war's pause; the AI Tomcat's sweep (#18, #38) | `--war --autojet`: contacts, a lock, a hit in the report; the TID's picture | none missed inside the radar's volume | Q7 (warair.rs) | `jetworld.rs`, `tomcatworld.rs`, `drive.rs` guns, `war.rs` pause |
| 4 | **Q14 `tank2`** | A tank from inside: interiors at each station, the gunner's eyepiece, the thermal picture, a crew that answers (#19) | edge1's M60A3 station sheet before and after; a scripted engagement | frame within budget with the thermal sight up | edge1 | `tanks.rs`; a crew module in `ngc-ground` beside the port |
| 4 | **Q15 `fx4`** | Fire as a flipbook, the carrier's fire on her deck, one line for a fragment's trail, splashes, the fireball's structure; the effects never looked at (#23) | an effects sheet by kind and range, at noon and dusk | cost pairs within budget | Q5 | `fxdraw.rs`, `warfire.rs`' offsets, `ngc-fx` options |
| 4 | **Q16 `world2`** | From Q3's list: wind and rotor wash on vegetation, grass on by default, the clutter's bushes, the level dither; terrain's lakes and visible rivers (#8, #29) | Q3's sheet retaken | per Q3 | Q3, Q5 | `flora.rs`, `nature.rs`, `clutter.rs`, nature shaders; `ngc-world` terrain options |
| 5 | **Q17 `sandbox1`** | Every craft stepped wherever the player is, cameras with lag and a hand-over that moves, a crash file, a title and the first minute (#21's cameras, #22, #25) | a scripted hand-over: the Huey's fuel falls while he drives; the camera's trace; a forced panic writes the file | no frame over 16.7 ms across a hand-over | Q1 | `main.rs` schedule, `drive.rs` hand-over, the cameras |
| 5 | **Q18 `war-ai1`** | The jets' guns in the dogfight, the mode's own variety per seed, the kill table's missing killers (#20) | the soak and the ten-seed matches before and after | some gun kills in 40 wars; first minutes differing by seed | Q2's harness for the pilot's cases | `ngc-air` `pilot.rs` options, `ngc-modes`, ngc-sim's kill table |
| 5 | **Q19 `sound2`** | After his ears: a sample layer for transients, the ground's reflection, footsteps with gait and place, ships and machines' loops (#5, #33) | spectra against references; his second listening | his answers | part 7 (his ears) | `sound.rs`, `footsound.rs`, `ngc-audio` options |
| 5 | **Q20 `huey-work1`** | The Huey's radios and needles alive (beacons, ADF / FM homing), sling, winch, troops and the door; no bombs (#35) | pictures of the RMI from two places; a scripted lift | bearing against geometry within 2° | Q6 (shared host) | `hueyworld.rs`, `huey.rs` |
| later | surveys | Weather and wind (#32); buildings and rooms (#30); the AH-1T's and CH-53D's cockpits (#37, after his decision); the SR-71, KC-130 and CH-46 as crafts (#40); a saved war and a debrief (#39); the scale's steps (#24, on his word) | | | | |

## 6. Benchmarks and edge cases for behaviour (his "more edge case tests", for what moves)

**What exists.** The native benches are the JS's node benches ported with their own assertions, plus the native
validation tables: `hueybench` 41 / 41, `validate uh1h` 76 rows (native 66 pass), `jetbench` 24 / 24, `tomcatbench`,
`validate f18` 7 rows (2 pass), `validate f14` 12 (none flown), `airbench`, `rotarybench`, `ch46bench`,
`c130bench`, `sr71bench`, `slingbench`, `wheeledbench` 65 / 65, `wheelinputbench` 14 / 14, `tankbench` 73 / 73,
`armordmgbench`, `navalbench`, `catdeckbench`, `deckopsbench`, `validate ah1t` 37 / 40, `lvtp7` 9 / 10, `pbr` 5 / 5;
the soldier's `trace` example (new against old at three rates). **`UNIT-BENCHMARKS.md` and `VALIDATION.md` are
the JS build's** (rendered fixtures of 2026-10-26: each unit's role and identity, engine independence, shutdown,
loading): they check that a unit does its job on screen, not where its envelope ends, and none of them runs on the
native build. So the envelope's edges are covered where the JS's benches went (the Huey's and the wheeled vehicles'
well, the tanks' gunnery well) and thinly elsewhere (the jets' limits, the boats, every craft's frame-rate
independence, every craft's response as the controller's table measured it).

Marks: **C** covered by the named bench; **P** partly (a trim, not a limit; or the JS's tolerance only); **-** not
covered. Sources are what the row would be measured against.

| Craft | Edge case a scripted run should measure | Target, source | Covered |
|---|---|---|---|
| UH-1H | hover OGE / IGE torque, attitudes, pedal | TM Fig 7-*, Heffley CR-3144 | C (hueybench, validate) |
| | coordinated turns with the assist, pedals at zero, 60 / 80 / 100 kt: sideslip and heading against track | ball centred (the suspected slip fault) | **-** (Q2) |
| | hover damping Lp, Mq, Nr; response to a 10 % cyclic step (rate, overshoot, settle) | Heffley; ADS-33 bandwidth as a reference | P (validate derivatives fail) |
| | vortex ring: entry rate, recovery by speed | hueybench's ring rows | C |
| | autorotation: glide ratio and rate of descent across speed; flare to a landing | TM Fig 9-2 (4.5:1) | P (one speed; glide fails) |
| | retreating-blade stall onset near VNE; mast bumping at low g | hueybench; TM limits | P (onset only; sign questioned) |
| | engine failure at 90 kt; hung start; governor droop; overspeed on roll-on | hueybench | C |
| | tail rotor lost in the hover, at 30 kt, at 100 kt | hueybench | C |
| | landing at the limit: sink rate the skids take, slope landing at 6° / 10°, on the moving deck | TM limits | P (deck ride, cushioned landing) |
| | power available with height and heat (36 psi at 10,000 ft) | fm-audit native rows | C (native) |
| | frame-rate independence: the same script at 60 / 144 / 360 | the soldier's A3 | P (arena: within 0.5 m after 40 s) |
| F/A-18A | stall speed and departure at the AoA limit, gear and flaps | NFM Fig 11-6 | - |
| | approach on-speed across weights | NFM Fig 11-27 | P (one weight, fails native) |
| | take-off roll and speed across weights | NFM Fig 11-14 | P (fails) |
| | g limiter at 400 KEAS; max roll rate; sustained turn | jetbench | C |
| | cat shot end speed and fly-away; trap and bolter; touchdown sink | jetbench | C (half-speed air) |
| | engine failure on the cat and in the pattern; fuel to empty and flame-out | NFM | - |
| | fuel flow in the hold; range on internal fuel | NFM Sec VI | P (fails) |
| F-14A | sweep schedule by Mach; oversweep; emergency sweep | 14A Sec I | C |
| | compressor stalls at high AoA with sideslip; airstart | tomcatbench | C |
| | approach at 15 units across weights; spin entry and recovery | NASA TM-81972; NASA spin reports | P (one weight); - (spin) |
| | g without limiter; a pilot at 6.5 g without overshoot | tomcatbench | C |
| | single-engine on the cat and in the pattern (asymmetric thrust) | 14A | - |
| M151A2, M35A2 | 0-60 km/h; steepest grade; tilt table; rollover threshold; trips on soft ground; lift-off oversteer | wheeledbench | C |
| | fording depth and hydrolock; 4WD on mud; split-mu; walking bogie; the 18 in step | wheeledbench | C |
| | braking distance from 50 km/h on road and dirt; steering lock-to-lock against the input table | TM; `steer.rs` | - (braking); P (steering by reasoning, not a TM figure: app-controls) |
| | frame-rate independence (the 60 Hz step drawn between) | G1 | P (drawn, not traced) |
| M60A3, M113A2 | slope limits (60 % grade, 30 % side slope), trench and vertical step, flooding and swimming (M113) | TM; tankbench's friction-limit and flooding rows | P (friction, flooding; no TM grade or step rows found) |
| | gun: traverse and elevation rates and limits, stabiliser on and off, start-up | tankbench | C |
| | track thrown on a hard turn at speed; a road wheel or final drive lost | armordmgbench | P |
| AH-1T | the Huey's rows plus single-engine, SCAS off, stores' drag | validate ah1t | P (37 / 40; autorotation above 90 KCAS fails) |
| LVTP-7 | water entry and exit, swamping speed, turning circle afloat, the bank it climbs | ADA111447; lvtp7 | P (9 / 10; swamping ~ 6 mph wanted) |
| PBR | top speed, crash stop, pivot, a seaway | pbr | P (5 / 5; no seaway) |
| On foot | SOLDIER.md A1-A9 (start, stop, stance times, lean, sights, recoil recovery, frame-rate independence, slope and step limits, vault heights 0.6 / 1.0 / 1.1 m) | SOLDIER.md "Acceptance" | C for A2, A3, A7 headless (soldier1 part 5); A1, A4-A6, A8-A9 owed |

**The proposal: one harness, one table** (built by Q2 for the Huey, then each craft's job adds its rows).
- **A case is data**: the craft, a named start (trimmed by the validation bench's autopilot, `tests/hueypilot`, or a
  stored state), a scripted input as a time series (the soldier's `NGC_SOLDIER_SCRIPT` grammar extended to axes:
  `t:axis=value`, ramps and steps), a stop condition, the quantities measured, the target with its source and
  tolerance.
- **It runs headless** at the model's own step, twice: the exact port and each named native option; and once per
  frame split (60 / 144 / 360) for frame-rate independence, as the soldier's A3 does.
- **It prints one table** (case, target, source, port, native, pass) as the soldier's `trace` and fm-audit's
  `validate` do, and writes a trace per case for plotting; a failed row names the term it is most sensitive to (a
  finite-difference sweep of the tune's parameters, as fm-audit traced its failures).
- **Where**: a small dev crate `native/tools/edge` (a workspace member: the orchestrator's `Cargo.toml`, a request)
  depending on `ngc-air`, `ngc-ground`, `ngc-naval`, `ngc-soldier`; until it exists, one `examples/edge.rs` per
  crate with the same row format and a Node script joining their tables. `cargo run --release -p ngc-edge -- [craft]
  [--md]`; the whole set in under a minute in release, so it runs at every gate.
- **What it does not replace**: the goldens (the port's proof) and the benches (the JS's own assertions); it is the
  native build's proof that it is better, row by row.

## 7. What only he can decide or do

Collected from `SWEEP.md`, `SOLDIER.md`, `ARENA.md` and the findings; nothing new is asked without need. In order of
how much each one unblocks.

| # | Decision or act | Open since | What it blocks | Recommendation |
|---|---|---|---|---|
| 1 | **A daily window for pictures and benchmarks** (the picture hold is why eleven jobs end "written, not run", and why the only baseline is from a loaded PC) | 2026-11-17 | part 3's evidence debt; Q1; every sheet | a fixed hour a day when he is away from the PC (or "while I sleep"), in which the queue runs with `--priority high` on a quiet machine |
| 2 | **Ten minutes of listening** with the script in `findings/native-app-sound.md` part 10 | 2026-11-14 | #5, #33, Q19 | do it before any further sound work: every sound job after it is guesswork |
| 3 | **Fifteen minutes flying the Huey** on the native tune, then on Q2's damping and assist options | 2026-11-14 (damping) | #6, #7 | after Q2 delivers the options behind a switch |
| 4 | **The scale** (X0): keep the miniature or go to real scale in steps | 2026-11-14 18:02 | #24, the deck (X3), the jets' air (X2), the theatre (X4) | real scale in steps: real rounds now (approunds2), the full-size carrier next (it is what a DCS player sees first), the jets' real air with it, the theatre last; say so once and the agents stop polishing what would be rebuilt |
| 5 | **The AH-1T's limited source**: re-source the unit from open documents, or change it to the Army's AH-1S if its TM's cover is clean | 2026-11-17 | #37, the AH-1T's cockpit and panel | change to an AH-1S if its operator's manual is released without limit; otherwise keep the exterior from the open photograph and drop what was traced from the limited manual (the gunner's panel, the dimension table) |
| 6 | **The F/A-18A's panel layout** is traced from a distribution-limited NATOPS (the same rule as the AH-1T) | 2026-11-23 (the cockpit audit) | Q8 for the Hornet | re-source from open photographs, as the SR-71's was |
| 7 | **The arena's key** for the first opponent (`~/.config/ngc-arena/env` is absent: no model has flown) | 2026-11-23 | ARENA phase 1 | place it when he wants the first billed flights; the caps and ledger are built |
| 8 | **The new soldier as the default** (look, then the controller after his verdict on its feel) | 2026-11-23 | #3 | yes, when SOLDIER.md's A1-A9 pass and he has seen the pictures in the program |
| 9 | **The motion source for rifle handling** (SOLDIER.md decision 1) | 2026-11-23 | SOLDIER jobs 3-4 | keyed clips now; his own recording later |
| 10 | **The ALBATROSS's flying refit** (W9) | 2026-11-14 | nothing urgent | keep it in the crate; never offered natively |

## 8. What this audit rests on

Documents, not the game. Every "seen" in part 2 is someone else's seeing, at the date of its findings file; nothing
was built, run, heard or photographed for this audit. The few facts checked in the code are marked "checked" (the
sea's flat sheet, the Huey's numbers line, no time option, no panic hook, the Huey stepped only while flown, the jets'
click and vignette lines); the file headers quoted for the jets' radar may lag the war's third pass. Ranks that rest
on one document's word alone: #6 (one trace), #7 (a bench's derivatives, not a flight), #8 and #13 (their faults are
from their own agents' lists, not a sheet), #20 (wars run headless). The faults of the units themselves will come
from edge1's sheets. **edge1 at the end of this audit** (its head 83764511, `findings/native-quality.md` part 2): the tool and the views of both waves are committed, with world cameras (so Q3 needs no program change) and the M60A3's interior mounted for its seat views (Q14 is smaller than G2 was sized); no sheet yet (its first batch was held, the keyboard busy). Re-rank rows 12, 19, 27, 37 and 40 from its fifteen when they exist.
