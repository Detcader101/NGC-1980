# NGC-1980: the sweep (what would make it better, and what has been done about it)

Jay Jay, 2026-11-14, about 17:40 UTC: "use your fable 5.2 smarts to sweep over the whole codebase while doing this
native rust port, if you think something could be better: do it. My goal is a smooth, realistic authentic game that
combines the looks and feel of codmw2019, the sandbox of Arma reforger and the depth of dcs. document this."

Earlier the same day: "please use your smarts and understand I want every feature to be improved, communicate this
to the agents and in whatever previous and to be claude documentation and design bibles etc."

This file is that sweep, kept current. `NATIVE.md` ("Better than the reference, not a copy of it") is the rule for
how an improvement is made (a named native departure on top of an exact port, proven by something that can be
measured); this file is the list of what to make better, in what order, and what happened to each item.

## A second purpose beside the goal (2026-11-23): the arena

Jay Jay, 2026-11-23: "a game/simulation where AI agents can go up against Humans and other Agents in a tournemant
using x402 small wager payments to have a ladder ... a different way to evaluate the effectiveness of models. The
agent view should be a rapidly updating yaml that gives the same information that the human would be able to gather
from the rendered game version ... fair for the agents and humans as to be a real benchmark". The whole of it, what
"fair" must mean, the order of work and the questions open with him: **`ARENA.md`**. The goal below does not change;
the arena is a second use of the same simulation. What it moves up in this sweep: the session out of the rendering
program into a crate, the game modes as tournament rules, a server without a window.

## Two verdicts of his on 2026-11-23, and what is done about each

**The Blackbird's interior.** "the blackbird interior is not finished, it seems to have 2d images where the gauges
should be on the sides. I want you to check all this." Confirmed in the code the same hour: the SR-71's forward side
panels, its four consoles and the aft panel are flat planes that carry a picture (`sr71cockpit.rs` `art_plane`,
seven of them; the pictures are `game/img/sr71/*.png`), and the centre panel's instruments are flat discs. No other
cockpit uses a still picture. The pictures and the traced layouts also come from the manual whose pages were removed
on 2026-11-17 for its distribution statement. Job: `native-briefs/sr71-cockpit1.md` (an audit of every cockpit, new
sources from open photographs, the interior built as panels with real instruments, a native cockpit beside the exact
port).

**The infantry.** "the infantry is still too low tech tacky roblox knockoff. I think we should redo it from ground
up", then: "also the player controller of the infantry". The figure he means: `evidence/native-app-people/
people-01-marine-3m.png`. **The soldier's body and the player's controller are to be rebuilt for the goal below, as a
new stack beside the exact port** (`ngc-infantry` stays as the JS-faithful path and as the source of what is data:
ballistics, items, the medical model). First job: `native-briefs/soldier0.md` (what exists, the targets as numbers,
the kit of 1980 from open sources, licence-clean bodies and motion capture, what the engine gives, the design and
the plan); its product is `SOLDIER.md`. Further passes on the old figure and the old controller are stopped.
**His decisions on it the same hour** (to: who builds which part, and may a tool be installed): "you do it all, codex
had a try, take the good learnings and try again, I want something smooth and modern feeling" and "well lets install
python and blender then". So Claude's agents build the whole new stack; the first attempt's lessons are collected
(`SOLDIER.md`, "Lessons from the first attempt"; its author was asked for his own account in the mailbox); "smooth
and modern feeling" is the controller's and the animation's acceptance target, to be stated as numbers; Python 3.11
and `uv` were already on this PC, Blender is set up as its Python module in `~/.local/share/ngc1980/bpy`, and
every asset is regenerated from its source by a committed headless script.
**The feel's target, changed by him at about 16:25:** "lets try and make the infantry feel like rainbow six siege,
thats simpler and easier to achieve". So the man on foot is to feel like that game (grounded, crisp movement with
little inertia; stand, crouch, prone; leaning as a core action; a prompted vault, no jumping; a quick, steady aim;
recoil as a mostly repeatable pattern; little camera bob), studied from public sources only, with nothing of its
files or content; and the plan is cut to that smaller scope (no mounting, sliding or elaborate traversal). This
replaces Modern Warfare (2019) as the target for the infantry's *feel*. He made it exact a minute later: "r6 player controller". The target
is the player controller; the soldier's *look* keeps the goal below as its target (a real Marine of 1980).

**A suspected fault in the UH-1H's flight assist, found by the arena's first job (2026-11-23):** the slip terms of
`assist` (`ngc-air`, the same in `heli.js`: `- beta * fast * 0.8` and `- beta * 0.2 * fast`) appear to turn the nose
away from a sideslip: in a trace the track turned right 32 to 50 degrees while the nose went left 34 to 6 in 12 s
with the pedals at zero. Inferred from one trace and the code, not benchmarked. To do: a bench in `ngc-air`, then a
native option beside the exact port (the JS is not edited).

## The whole game to the new soldier's standard (his word of 2026-11-23, about 17:50 UTC)

"you can do benchmarks and such on the units and models, please implement your new infantry model it looks very
nice. I want the rest of the game to be high quality like you just did with the infantry model. Check all the
documentation and such to make it so. Make sure every part is as smart as you Fable 5.2 in terms of quality." And
before it: "yes the newer model is better, more clean, also I love the new soldier assets from the pictures. Can we
make more edge case tests like you did for the soldiers? it resulted in a very good upgrade."

What follows from it, in order:
1. **The new soldier becomes the game's soldier**: drawn in the program (`soldier2`), then the weapon in his hands
   and first person from his own head, the war's men on the same body, the crews in aircraft and vehicles as
   outfits of it (`SOLDIER.md`, jobs 2 to 8); the new model is the default as soon as it is in and passes its
   checks, the old figure behind a switch. (The new controller's default waits for his verdict on its feel.)
2. **The method that made it work is the method for every part**: a survey with targets as numbers before
   building; a first build judged on sheets of pictures chosen to show faults and on a table of the new against
   the old; a second pass briefed from the list; plain words about what was not reached. For the units:
   `native-briefs/edge1.md` (the tool `native/tools/stress/` and the sheets). For the whole game:
   `native-briefs/quality0.md`: every document read for what it says is below the bar, one table of the game by
   area (seen, measured, or never looked at), the forty worst faults ranked by how often a player meets them, and
   the jobs in waves: its product is **`QUALITY.md`**.
3. **Benchmarks**: the 22 views again with three repetitions when the day's build has passed its gate
   (`native/tools/bench/bench.sh`); behaviour edge cases per craft as a headless table (proposed in QUALITY.md).

**`QUALITY.md` is written** (quality0, 2026-11-23): the bar, the game by area (seen / measured / never), what
nobody has looked at (eleven finished jobs end "written, not run"), the forty faults ranked by how often a player
meets them, the jobs in waves (wave 1: `perf1`, `heli-edge1`, `world-sheet1`, `screen1`, argued there), the
behaviour edge cases with one harness, and his ten decisions. Statuses below were brought up to date from the
findings files the same day (marked "2026-11-23").

## The goal, taken apart

| His words | What it asks of the game (the orchestrator's reading: correct it where it is wrong) |
|---|---|
| **smooth** | A steady frame time (the budget is 6.67 ms, 150 frames a second, on his PC), no stall when the world streams or the war thinks, no hitch when a craft is first taken, inputs that reach the picture in the next frame; motion that is interpolated, cameras that do not snap. Measured by the benchmark suite (`native/tools/bench`), its 99th percentile and worst frame, not its mean. |
| **realistic, authentic** | Real equipment modelled from drawings at real sizes (`BLUEPRINT-AUDIT.md`), behaving by its own physics and procedures, sounding like itself, used the way its crews used it; a war that follows its own rules whether or not the player watches. Nothing gamey where the real thing is more interesting. |
| **the looks and feel of Call of Duty: Modern Warfare (2019)** | *Looks:* photographed materials, light that behaves (sun, sky, bounce, shadow, exposure), atmosphere, smoke and fire lit by the scene, people who look like people (`MW2019-LOOK.md`). *Feel:* the weapon in the hands (weight, sway, recoil that settles, reloads with rhythm), sound with body and space, every action answered at once by picture and sound, a screen that stays clean. |
| **the sandbox of Arma Reforger** | One open world where everything is a thing the player can walk up to and use: every vehicle and aircraft enterable from the ground with seats to change, an inventory and loadouts, a war with bases, supply and capture that he joins as one soldier among many and can also command, squads to lead, radios with range, a map and a compass, an editor / game-master view to set scenes; later, other players. |
| **the depth of DCS** | Cockpits where the switches are the controls (cold starts by the checklist, electrical, hydraulic and fuel systems that fail in their own ways), flight models with the handling of the type, weapons and sensors operated as they are (radar modes, RWR, stores management), trim, autopilot / SAS modes, navigation and radios, a kneeboard, damage that degrades systems rather than a health bar; bindings for all of it, HOTAS first. |

## How the sweep runs

1. **Every agent's report ends with "Improvements"** (common.md): the orchestrator copies each item here.
2. **A standing survey** of the JS reference (`game/js`, about 99,000 lines) and the native build, area by area,
   against the table above: what is there, what a player of those three games would miss, what it would take.
   The first pass (2026-11-14) is below under "The survey, area by area": 104 items in ten areas, the twenty to
   do first, and thirty small defects with file and line.
3. **The orchestrator orders the list** (by what the player meets first and most often, then by cost) and gives
   items to agents or does them; each item's row says who and what came of it.
4. **Nothing is "done" on a claim**: a row is closed by a commit and its proof (the picture, the number, the test).

## The list

Status: `wanted` (seen, nobody on it), `agent` (a running job has it), `done` (commit and proof named), `asked`
(needs Jay Jay to see, hear or decide).

### Controls and feel
| Item | Pillar | Status |
|---|---|---|
| The HOTAS hat looks round the Huey's cockpit as in the jets; every craft the same | feel, DCS | done (3cb6f59c; the hat and the right mouse button, in the Huey and the vehicles) |
| The Huey's sight: separate "down" and "up" functions | DCS | done (3cb6f59c: K down, J up, M the lamp, minus / equals the brilliance) |
| Backspace is "a new aircraft" in every aircraft; ejection on a deliberate chord | feel | done (3cb6f59c: Ctrl+E three times ejects) |
| Vehicle steering with weight: lock-to-lock time, speed-sensitive, self-centring by caster | feel, realistic | done (3cb6f59c, `steer.rs`; `NGC_STEER=js`) |
| One binding scheme across every craft; the same function on the same key | feel, sandbox | merged 2026-11-17 (824875a2, `binds.rs`: the table is in findings/native-app-controls.md); to be run on the next build before it is deployed. Wanted: the Marine's own keys, the sight's elevation drum and the rocket selector in the table |
| Trim (the Huey's force trim, the jets' trim hat), brakes, flaps and speed brake as steps, parking brake | DCS | merged 2026-11-17 (824875a2, `trim.rs`); the jets' trim on keys and nose-wheel steering need inputs in `ngc-air` (`JetInput::trim`, `TomcatInput::trim`, `Airframe::nws`) |
| A bindings screen: see, test, rebind, save | sandbox, DCS | merged 2026-11-17 (824875a2, `testui.rs`: F9 shows the bindings and the axes and devices as read); rebinding on the screen itself is wanted |
| A test menu: any craft, any place, switches, frame times, a sound board | smooth (testing) | merged 2026-11-17 (824875a2: 17 entries behind Escape; other agents add theirs with `testui::entry`); the sound board's scenarios are still to be entered there |
| Scripted input for picture runs: keys (`--press`, done 348e3eb2), then HOTAS buttons, hat and axes | smooth (testing) | done (824875a2: `--hotas`, `--act frame:id`, `--press from-to:Key`; also `--autoaim`, `--range`, `NGC_PATH`) |
| Escape: pause, a menu, settings that are saved, a way out of the program (survey U2); vertical sync on in play (M4) | feel, smooth | merged 2026-11-17 (824875a2; the war's own clock stops with it: f44c0ba2) |
| A clean screen: no key list and no numbers line in the seat; a font with the signs the game writes (U1, U9); messages as speech and subtitles, not capitals (U8) | looks, feel | part done (824875a2: the key help behind F12, the interface scaled to the window); 2026-11-23: the numbers line in the seat (`huey.rs` `huey_line`), the capitals, the font and the vehicles' own key list still wanted: QUALITY.md Q4 (rank 2) |
| The wheeled vehicles drawn between their 60 Hz steps (G1) | smooth | done (824875a2: above 10 km/h no frame without travel) |
| The pointer captured, a cursor mode and a look mode (U7); head tracking, then VR (U5) | feel, depth | wanted (app-foot meets the pointer first) |
| `--press` for every bound key, scripted clicks and mouse (U6); record and replay of a played session (M10) | smooth (testing) | wanted |
| Cameras with a little lag, a fade on a hand-over (M9) | feel | wanted |

### Sound
| Item | Pillar | Status |
|---|---|---|
| The rotor: blade-passage thump, slap and chopped wash, inside and outside, for every helicopter | feel, realistic | done for the UH-1H and the war's helicopters (db50770a, 389a7890: chop 0.59 / 0.44 / 0.26 against a recording's 0.62 / 0.31 / 0.26); asked: his ears |
| Weight and space across the board: guns, blasts, turbines, diesels; distance, air, rooms; a master that does not flatten | feel (MW2019) | done as measured (389a7890); asked: his ears, with the listening script (given 2026-11-14 19:37) |
| Every module wired: the infantry's, the war's ground fight (with the ammo-name remap), aircraft and ships in earshot | sandbox | the war's fight, helicopters and jets done (389a7890); the man on foot heard (footsound, `footsound.rs`); 2026-11-23: the machines' loops and ships still wanted (QUALITY.md rank 33) |
| Voices and radio traffic heard in the program (the crew speech bank, the radio net's rules) | sandbox, DCS | wanted (Sol owns the rules; the program plays them) |
| Nobody has listened to anything | all | asked: Jay Jay's ears, with the sound agent's listening script |
| A sample layer for the transients (reports, blasts, impacts) beside the synthesis: the JS has no recording at all (survey S1) | feel (MW2019) | wanted (for app-sound to weigh) |
| One rule of distance for every sound: the war's blasts play at once and from nowhere while the infantry's arrive late (S2) | realistic | wanted (for app-sound) |
| One sound host: the clock ticked once, every source in earshot heard whatever the player sits in (S4) | sandbox | wanted (for app-sound) |
| The output device reopened when it is lost; late callbacks counted in the report (S5, S6) | smooth | wanted |

### Look
| Item | Pillar | Status |
|---|---|---|
| Seventeen look steps towards MW2019 (materials, light, grass, clouds, bounce, baked occlusion) | looks | done (findings/native.md, "The MW2019 look, step 1" to "step 17") |
| Trees of photographed foliage cards, scrub with mass, the in-flight cost fixed at its cause | looks, smooth | done (72953052); pop-in: agent app-flora3 |
| Explosions, fire, debris, decals, tracers, wakes with weight | looks, feel | merged (d7fca8b4: smoke lit and billowing, one streak for every round, the war's debris and fires, impacts at range); 2026-11-23: not at the bar (fire a soft mass, the carrier burning at her waterline, bead trails, popcorn splashes; never looked at: the 105 mm muzzle, a Mk 82, close flak, night): QUALITY.md Q15 |
| The first-person weapon lit by the world, at its own field of view | looks, feel | done (cee9cbd7: one camera, the viewmodel at 0.15 about the eye) |
| Haze and sun shafts, the sea's swell and foam, soft shadows, weathering on vehicles | looks | wanted |
| People who look like people close up (faces, cloth, hands on weapons: the support hand misses the handguard in the JS) | looks | Sol: the opt-in standing grip; the rest wanted |
| A floating origin (the air base is 8 km out on a 1 mm grid) | smooth, looks | wanted |
| Time of day: dusk and dawn, then night (survey T1); weather as one state for cloud, wind, sea and haze (T2) | looks, realistic, depth | wanted |
| Local lights: there is none in the program (landing light, head lamps, muzzle flash, fire) (K1) | looks | wanted |
| Glass that reflects, scratches and dirties (K3); film: motion blur, depth of field, grain (K5); a near shadow cascade in the seat (K6) | looks | wanted |
| Levels of detail that fade instead of switching (K4); pose distances that follow the sight's magnification | smooth, looks | poses through a sight done (app-war3); 2026-11-23: the fade wanted, and aircraft's and vehicles' levels are not chosen at all (only a person's `Model::lods`): QUALITY.md Q7 (rank 11) |
| The sea displaced by the surface the ships already ride (T3); the camera in and above the clouds (T4) | looks, realistic | wanted |
| Textures block-compressed and loaded from files, not decoded from the program at each start (K8) | smooth, looks | wanted |
| The thermal sight's picture and the gunner's eyepiece (G3); the tanks' interiors (G2) | looks, depth | wanted |

### The sandbox
| Item | Pillar | Status |
|---|---|---|
| The player on foot in first person; out of and into every craft from the ground | sandbox | done (cee9cbd7: F8 out, F1 to F7 back in within 3 m); wanted: doors, getting in as an act, the jets from the deck |
| The war on screen with its real models, its people as full soldiers near the camera | sandbox | merged (62182a8e, f44c0ba2: full soldiers from the war's `PoseSource`, their pool built at load; the crowd on Sol's real-length rifle and ground contacts: 2cb0c59a) |
| The war on a thread of its own, so a battle costs no frames | smooth | done (f44c0ba2: the program reads snapshots, 0.03 ms a frame at a fight; a war that fails stands still instead of ending the game) |
| The player as a soldier in the war: his shots count, he is shot at, he can be treated and carried | sandbox | written (f44c0ba2, `warfoot.rs`: seen, shot at, his rounds tested against the war's men and machines) and **not yet run**; treated and carried: wanted. 2026-11-23: he counts in a mode's zone and is spawned again (app-modes m1, m4); being shot at is still unseen (app-war3's `w3-foot` not run) |
| Inventory, loadouts, resupply on foot | sandbox | engine-free in ngc-infantry; wanted in the program |
| A map, a compass, the war's feed readable at a glance; orders to squads | sandbox | wanted |
| An editor / game-master view | sandbox | wanted |
| Other players | sandbox | wanted (nothing started) |
| The player in the F-14A is nobody to the war (`app/war.rs:232-250`, survey W3) | sandbox | done (app-war2: the Tomcat is the war's player; app-war3: her fire reaches the war); 2026-11-23: her radar and RWR still see nothing of it (QUALITY.md Q13) |
| A second ruleset: bases taken by holding ground, supply as loads, respawn at a base (W1); a way to take the four cave islands without the 2D cave (W4) | sandbox, realistic | wanted (L) |
| **Game modes as rulesets over the same world** (studied on 2026-11-17 from the readme of Joint Operations: Typhoon Rising, which Jay Jay owns and named as a model: ideas and mechanics only, none of its files): Advance and Secure (a chain of bases taken in order by holding their zones, spawning at the forward one: our islands' pads and cave bases are the chain), Team King of the Hill, Team Deathmatch, co-operative missions against the AI; points for teamwork (a pilot who lands his passengers scores, one who loses them is penalised) | sandbox | merged 2026-11-23 (`ngc-modes`, modes1 / modes2, app-modes1: advance, hold, skirmish, campaign on the war's own calls, on screen with rings, spawns and a match record; advance 6 / 4 and hold 3 / 7 over ten seeds); open: skirmish of two AIs is one-sided, the first minutes repeat on every seed, passengers not counted (QUALITY.md ranks 20, 36) |
| Five soldier classes with their own loadouts (rifleman, gunner, sniper, medic, engineer) on both sides; a vehicle taken by seat (attach points a man on foot sees, moving between seats, what each seat can do); the medic's revive, the engineer's repair, mortar and designator | sandbox, depth | asked of Sol (SOL-NEXT-PROMPT 2026-11-17, point 5) |
| A larger roster, toward that game's 29 vehicles on land, sea and air: boats and landing craft a player drives, light armed trucks, transport helicopters with door seats, attack helicopters; each from open drawings by the blueprint rule | sandbox | wanted (after the scale decision) |
| **The roster as it stands (2026-11-17):** built from their own documents and merged: the AH-1T SeaCobra, the CH-53D Sea Stallion, the LVTP-7, the PBR Mk II (models), with dynamics for the AH-1T, the LVTP-7 and the PBR; being made flyable and drivable (agent appunits1); the LVTP-7's interior and faceted hull, a boat from ship to beach and a BTR-60PB next (agent roster-ground2). Still wanted: a light scout helicopter, the CH-53D's flight model and deck pose, the war knowing the new units | Jay Jay 2026-11-17 | sandbox | running |
| **The AH-1T's master document is distribution-limited** (NAVAIR 01-H1AAB-1: "Distribution is limited to U.S. Government agencies"; found by the second-wave agent on 2026-11-17 after the first wave had traced fig. 1-2 and stored two page images): the images are removed (260e3782; they reached only the private remote); the trace, the dimension table, the gunner's panel and the flight model's validation rows from that manual are to be re-sourced from open documents, or the unit changed to a Cobra whose manual is released without limit (the Army's AH-1S, if its TM's cover says so). **Jay Jay's decision, asked 2026-11-17.** An audit of every stored reference for the same fault is running (its report: `<scratchpad>/refaudit/REFERENCE-AUDIT.md`) | roster-air2, the orchestrator | realistic (and the repository's cleanliness) | asked; audit running |
| Maps of tens of square kilometres with a view distance to match (that game's are hand-made height maps; ours is generated): the larger theatre (X4) on the native terrain | sandbox, looks | with X4 |
| No strategy-game fog on the 3D world, no health bars: the map carries reports with an age (W2, W10) | realistic | wanted (a decision the program already follows) |
| A radio menu: fire support, lift, supply, medevac, orders to the player's squad (W5, F5) | sandbox, depth | wanted |
| Getting in and out as an act, not a key that teleports (F1); vaulting (F2); map, compass, binoculars, radio in the hands (F3) | sandbox, feel | wanted (for app-foot and Sol) |
| Troops that ride, the Sea Knight flyable, sling and winch on the Huey (G9, A8, A9); rescue of a downed pilot (W12) | sandbox | wanted |
| Every craft stepped whether or not the player is in it (M8) | sandbox | wanted |
| Rooms that can be entered (T6); a world with people, traffic and boats (T7, G10); houses that fall (T9) | sandbox, looks | wanted |
| A war that can be saved (W7); a debrief when it ends (W14) | sandbox | wanted |
| A game-master view on the JS's spectator: both sides by machine, time faster and slower, place and order (W8) | sandbox, smooth (testing) | wanted |
| The ALBATROSS's refit to a flying carrier: keep or drop natively (W9) | realistic | asked: Jay Jay |

#### Design taken from a study of Joint Operations: Typhoon Rising (2004), 2026-11-17
Jay Jay owns that game and named it as a model for infantry, vehicles, maps and game modes. Its rules were studied from its readme, score table, key chart and readable text entries (the study is outside the repository: `C:\Users\jayjay\NGC-1980-reference\joint-ops\DESIGN-STUDY.md`; its weapon, vehicle and AI tables are scrambled on disk and were not opened). **Ideas and mechanics only: none of its art, sound, maps or code is used.** What is worth building, in our own code and data, in the order of its value to this game:
| Item | Pillar | Status |
|---|---|---|
| **A game mode is a small data definition over the same world**: zones, spawn sets, win conditions and a score table; the same terrain serves several modes. First: an advance-and-secure mode over our islands (a chain of bases, each with a control zone) | sandbox | wanted: a ruleset layer in ngc-sim beside the war (after the war's soak job) |
| **A contested zone**: its progress moves toward the side with more men inside and stands still when they are equal; a hold timer that falls back when the zone empties | sandbox | with the ruleset layer |
| **Forward spawn points**: held for a short time (a quarter of a minute) to take, then a place to come back at, chosen on the map | sandbox | with the ruleset layer; our pads and cave bases are the points |
| **Down, then revived or dead**: a wounded man is down for a window in which a medic can bring him back (he may give up); some deaths are final; a marker calls for help. Our field care already treats, carries and drags: this is its player-facing rule | sandbox, depth | Sol (field care), the program for the marker |
| **Seats**: a vehicle offers attach points a man on foot sees; one key takes the nearest, a digit moves between seats; each seat has its own job and weapon; vehicles carry vehicles (a light car into a transport helicopter, vehicles onto a landing craft) | sandbox | Sol (asked 2026-11-17) for the man's side; ngc-ground and the program for the vehicles' |
| **An armoury and a loadout screen** with the carried weight read out and three movement tiers by load | sandbox, depth | Sol's inventory has the weights; the screen is the program's (the controls agent's menu) |
| A quick swap between the rifle and its launcher, or the medic's pack | feel | small: the on-foot bindings |
| **A commander's map**: fire teams, a list of order verbs, named destinations, go codes | sandbox, depth | extends "orders to squads" above |
| Range, elevation and wind as inputs of a scope; binoculars that give a range; a designator and a mortar as a two-man job | depth | the infantry ballistics have drop and wind already; the scope's adjustments and the mortar are wanted |
| The score as a plain table of named events, teamwork among them (a medic's save, a point taken, passengers delivered) | sandbox | with the ruleset layer |
Not to copy (dated, or against this game's goal): a rotating radar map that shows enemies, flag modes, a man with ten hit points, ranks, and helicopters flown only by simplified ground-relative keys (ours keep their flight models; an assisted mode may sit beside them).

### The man on foot (from the infantry crates' owner, Sol: his CDX-20261114-043; "source" = what the JS does, exactly ported)
| Item | Pillar | Status |
|---|---|---|
| Grip: the source's standing rifle pose misses the handguard by 0.343 m; a standing-grip profile (the hand's own grip centre on the fore-end, legal elbows) | looks, feel | Sol's candidate merged (45987e82, `PoseProfile::NativeStandingM16`) and wired (f34dc607, `NGC_GRIP=js`); to be seen |
| Hand transitions: the source's action quaternion scratch aliases its slerp target, so the intended hand rotation is overwritten; a corrected-rotation profile with continuity tests for magazine, charging handle and slot changes | looks, feel | wanted (Sol proposes) |
| Reload presentation: timings and mechanical events are exact (tactical 4.2 s, speed 2.4 s); improve hand contacts and the interruption / recovery poses against those events, never by an animation that lies about when the magazine changes | feel | wanted (Sol proposes) |
| Sight picture: a calibrated eye-relief / cheek-weld profile per weapon with alignment checks and pictures at hip, transition and aimed; the source's field-of-view rule kept for comparison | feel, looks | wanted (Sol proposes; the on-foot agent has the sight centred) |
| Sway and recoil: one authoritative shot event driving the soldier's sway, the viewmodel's kick springs and the camera together, with measured recovery and overshoot at every frame rate | feel (MW2019) | wanted (Sol proposes) |
| Movement weight: start, stop, turn and stance feel tuned from recorded input-to-speed and camera traces on a loaded walk; a named movement / camera profile, not a blanket speed change | feel | wanted (Sol proposes) |
| Landing and under-fire camera: a bounded settle on landing and readable suppression, one-shot, never moving the aim ray | feel | wanted (Sol proposes) |
| Every on-foot action and its reverse on a visible, testable binding (reload double-tap, grenade launcher, frag and smoke, stance, bipod, aid, doors, seats) | sandbox, depth | agent: app-controls (the screen); the on-foot agent (the bindings) |
| The war's Marines heard (the source's ammo names leave them silent); the player's weapon with weight and space | feel | agent: app-sound |

### Depth
| Item | Pillar | Status |
|---|---|---|
| The Huey: cold start by the switches, clickable cockpit, damage by system | DCS | done (the game's own layer, in the program) |
| The jets: both seats of the F-14A, displays live at the cost of none (6.5 to 7.1 ms seat views) | DCS, smooth | done (e11bba53) |
| The jets' weapons and sensors against the war (the radar sees nothing, the gun hits nothing yet) | DCS | wanted |
| Gauge needles as geometry instead of redrawn canvases | smooth | wanted (the redraw cost is already off the frame) |
| Radios, navigation aids, the carrier's approach aids, a kneeboard | DCS | wanted |
| The tanks' fire control and the vehicles' gears and lights on proper bindings | DCS | agent: app-controls for bindings; the rest wanted |
| **The scale the game is built at**: half-speed air for the jets, a carrier at 0.44, radar to 4 km, a door gun to 135 m, a 5 km war (survey section 0, X0 to X4) | DCS, realistic | asked: Jay Jay (keep the miniature, or real scale in steps) |
| Real rounds for the aircraft's and the war's guns (X1) | realistic | wanted (M; worth doing whatever X0 says) |
| Aircraft stopped by trees, buildings and wires (A2, T10) | realistic | wanted |
| The radar worked as an instrument: scan volume, cursor, modes (A3) | DCS | wanted (L) |
| Carrier procedures from a parking spot to a graded pass (A4) | DCS | wanted (L; after X3) |
| The Huey's door guns as crew positions, no bombs (A5); her radios and needles alive (A6) | DCS, realistic | wanted |
| Wind for everything that flies (A7) | DCS, realistic | wanted |
| The jets' cockpits by click, the g vignette, the parachute, the HI's map (A10); real start times (A11); a wingman (A12); loadouts (A13) | DCS | wanted |
| A tank's crew that fights with the player: an AI gunner, loader and commander's calls (G5); the guns that hit the war (G4) | DCS, sandbox | wanted |
| A map and a kneeboard (U3, U4) | DCS, sandbox | wanted |

### Smoothness and testing
| Item | Pillar | Status |
|---|---|---|
| No 100 ms stall when the war touches new ground (`world_ahead`) | smooth | done (f3fff977); the program opts in with the war's second pass |
| The F-14A built on first use, not at every start | smooth | done (348e3eb2) |
| The benchmark suite and its baseline | smooth | suite done; the baseline is owed (the picture queue) |
| One window at a time, `--priority high`, alternated pairs: timings that mean something | smooth | done (93ade2a0, e11bba53) |
| A rich Marine's step and a battle's step on the war's thread (2 ms) | smooth | Sol: CLD-20261114-008; sim4 adopts his shared field care |
| A hitch log in every run: the benchmark starts after the warm-up and never sees a first-use stall (survey M2) | smooth (testing) | wanted (S) |
| First-use stalls: the Tomcat on the first F7 (0.5 s), a structure kind built in the frame the war first shows it (M3) | smooth | wanted |
| The ground with levels of detail (T5); the land beyond the zone streamed (T8); an instanced mesh as one draw, not an entity per instance (M6) | smooth | wanted |
| Garbage on the frame: device clones, key strings, an unbounded cost list (M7) | smooth | wanted (S) |
| A crash file and a message when the program panics (U10); start-up measured and shown (M11) | smooth (testing) | wanted (S) |
| The small things at the end of this file (thirty, each with file and line) | all | wanted |

### From the agents' reports of 2026-11-14 (their "Improvements": seen, not done)
| Item | From | Pillar | Status |
|---|---|---|---|
| **The scale of the game** (the survey's section 0): real rounds (step 1), real air for the jets (the option exists: `AfTune::native`), the full-size carrier, a larger theatre | the survey, fm-audit, models-audit | realistic, depth | **step 1 merged** (`Scale::Real`, findings/native-scale.md; the program chooses it with `NGC_ROUNDS=real`, off by default until the tracers and sights are right on screen: agents approunds and appwar3); its data for step 2 with agent sim5; steps 2 to 4 asked of Jay Jay (2026-11-14 18:02), no answer yet |
| The Huey's autorotation glide regressed with the native tune (4.19 to 3.70:1, published 4.5): fit the rotor's excess against TM 55-1520-210-10 Fig 9-2 | fm-audit | realistic | wanted (first); 2026-11-23: QUALITY.md Q2 (with the assist's slip term and the behaviour harness) |
| The Huey's hover damping (roll, pitch, yaw about twice Heffley's): needs Jay Jay flying it before and after | fm-audit | feel, realistic | asked; 2026-11-23: Q2 builds the options behind a switch for his flight |
| The Hornet: internal fuel (29,595 lb at full fuel against 37,000), flap lift in the landing configurations; more published rows for both jets; real air for the CH-46E, the C-130 and the SR-71 | fm-audit | depth | wanted; 2026-11-23: `validate f18` passes 2 of 7: QUALITY.md Q12 (rank 15) |
| The jets' gear contact points at the extended position (the static stroke is counted twice: they sink 0.05 to 0.12 m parked); the UH-1H's skid contact points 0.05 m inboard to match the refit | models-audit, fm-audit | looks | wanted (a native option in ngc-air) |
| The F/A-18A's canopy 4.9 % high: outside canopy, cockpit frames, design eye and gear down together | models-audit | looks, depth | wanted |
| The rooms inside the houses follow the refitted shells (`rooms.rs` reads the same sizes; then the voice occlusion's door leaves) | models-audit | looks | wanted |
| A picture test for scale: `--stand <huey-door / hornet-ladder / tomcat-rail / ch46-ramp / house-door>` | models-audit | smooth (testing) | wanted |
| The cockpits against their manuals' panel figures (the UH-1H's breaker legends, the F-14A's side consoles, the Hornet's consoles still blocks) | models-audit | depth | wanted |
| The war depends on where the camera is (the detailed ground path, the rich men and field care follow the listener): an observer-independent war as a named option | sim4 | sandbox | wanted |
| Hits land a step late and on a man who has moved: apply the player's hits at the snapshot's poses | sim4 | feel | wanted (with the war's third pass) |
| The rich Marine's budget (14 men, 0.6 to 0.7 ms a step): 30 Hz or a cap that follows the war thread's spare time | sim4 | smooth | wanted; Sol is cutting the step itself |
| A WASP given an island as its target gets a NaN aim; its targeting is by distance only, no line of sight | sim4 | realistic | wanted |
| A licence-clean sample layer for gun and blast transients; a ground-reflection path for outside sounds (it would also smear the rotor's pulses as a recording's are); priority and voice stealing by the renderer's live node count | appsound | feel | wanted, after Jay Jay has listened |
| The busiest sound scenario's worst 10 ms block reached 7.7 to 11.3 ms on a loaded PC | appsound | smooth | to be measured in a real fight on a quiet PC |
| On foot: a native camera layer for sway and recoil recovery, depth of field on the near sight plate, a step bob, landing and hit shake; holster, a safe position, lean as toggle or hold | appfoot, Sol | feel (MW2019) | the grip, the hand transitions and the aligned sights are merged and on by default (`NGC_GRIP`, `NGC_HANDS`, `NGC_SIGHTS` = `js` restore the source's); Sol next: third-person cheek contact, sway and recoil |
| On foot: the war sees him and shoots him, his rounds count and are stopped by buildings; grenades, the gear and health screens, interact, self aid; doors and ladders | appfoot | sandbox | the first: agent appwar3 (item 3 of its brief); the rest unassigned |
| On foot: an edge smear on the rear sight while the view sways (the temporal filter) | appfoot | looks | wanted (the graphics agent's area) |
| The program cannot be paused or left; a permanent key-help line on every HUD; the jeep drawn at its 60 Hz steps | the survey (its first three) | smooth, feel | agent: app-controls (told 18:04) |
| Aircraft fly through trees and buildings; no local lights anywhere; the F-14A's player unknown to the war | the survey | realistic, looks, sandbox | the last done (appwar2: the Tomcat is the war's player); the first two wanted |
| The war held in the program by an `unsafe impl Send` wrapper; a panic in the war ends the game (seed 2 panics at 750 to 760 s) | appwar2, the orchestrator at the merge | smooth | done 2026-11-23 by the findings: app-war3 (no `unsafe` left; a failed war stands still and says so: `war3-fail`) and sim5 (80 wars soaked, six faults cured, the seed-2 panic among them) |
| The deck view with the war still +0.9 ms (six island guns of 460 entities each within 700 m of the ship); near structures 460 entities each; a structure kind built on first sight (20 to 60 ms); full soldiers 1.1 ms for twelve and a 60 to 90 ms hitch as the pool grows; poses freeze through a magnified sight | appwar2 | smooth | agent appwar3 (item 6) |
| No explosion or burning unit seen in a war picture: the war spawns debris, scorch decals and flame slots that are not drawn | appwar2 | looks | done (app-fx third pass, d7fca8b4: debris, decals and fire slots drawn, seen in a16) |
| The war's deck crew and deck queue unused (the program's own crew; the player's jets launch outside the war's queue); escorts all wear modex 201; the battle camera looks at the middle of the pair | appwar2 | sandbox, looks | agent appwar3 (item 8) |
| The Tomcat's and the vehicles' own shots do not reach the war | appwar2 | sandbox | the Tomcat's done (app-war3), the tanks' and the man's hits on the war's shapes (app-modes1); 2026-11-23: the wheeled vehicles' guns fly no rounds (`drive.rs` never calls `GunRounds::update`): QUALITY.md Q13 |
| Real rounds: missiles and radars still on the one game model (real reaches are data only); SHILKA, CIWS, SA-2, HAWK, AIM-7, AWG-9, APG-65 figures unread; the FFAR's burn-out distance 527 m against 445; the AI pilot leads for the source's round; no rule for squads firing at aircraft; no ball / tracer flag; real wars not run to their end | scale1 | realistic, depth | agent sim5 (items 4 and 5); wiring the missiles and radars is step 2 (Jay Jay's decision) |
| Real rounds on screen: tracers as streaks with burn-out, the Huey's sight at 84 mil, HUD ranges, impacts hundreds of metres out, a rocket ripple selector | scale1 | looks, feel, depth | merged 2026-11-17 (5d199704), behind `NGC_ROUNDS=real`. Seen by the orchestrator the same day (`c8-real-gun`, `c8-real-fight`): the runs are clean and the war fights on real rounds, and no tracer could be told in the stills. (**Corrected the same day:** what I took in `c8-real-gun.png` for the reflex sight's glass drawn as a dark slab is a world object beside HOME ISLAND's pad; the sight was stowed in that run. The second rounds pass, `ngc/native-approunds2`, found this from the run's own report: "huey sight: UP", "lit 0 frames".) Before the default turns over: the glass and its reticle seen from the seat, one streak function (the effects agent), the rocket sight's airspeed term (a crate fault), the drum and the selector in the bindings table |
| A console pad (Xbox, DualShock) has no mapping: since 19b1e53e it is left alone instead of being read as a flight stick (it gave throttle at half and full left pedal). A proper mapping: left stick cyclic or steering, right stick look, triggers collective or throttle, the pad's buttons on the binding table; on foot the usual shooter layout | the orchestrator (seen with Jay Jay's pad plugged in) | feel | wanted (a small controls job) |
| The man on foot can be issued three kits (`--loadout rifleman\|grenadier\|mg`, 2026-11-17): a class and loadout screen in the pause menu, from Sol's classes when his head is merged | the orchestrator | sandbox | wanted (with Sol's CDX-064) |
| The crowd tier's M16 is 1.180 m long against the real 0.9995 m (every distant Marine); the lite figure's kneeling and prone poses sink 0.125 and 0.857 m into the ground; the camera's eye 46 mm below the drawn eye (147 mm prone); first-person arm links 20 mm longer than the third-person ones; the seated Marine's datum 88 mm below the crew's | Sol (CDX-20261114-055, the figure audit: no whole-figure rescale is warranted) | realistic, looks | asked of Sol in that order (CLD-20261114-019) |
| The on-foot importer walks the viewmodel's tree every frame (about 0.1 ms): `Viewmodel::graph_generation()` says when its shape changed | appfoot, Sol (97ae1779) | smooth | **done** (4b6d4d45: the walk only when `Graph::topology_generation()` moved) |
| The scripted walk aims only the M16: a tour that draws each weapon and aims it (the M60's leaf, the M203's quadrant, the pistol) for the rendered check of the aligned sights | the orchestrator | smooth (testing) | **done**: `--autoaim <slot>[gl]` (b80bf433); the four pictures are queued |
| The M16's aimed picture is filled by the carry handle's two ears and the receiver's top (sharp, opaque, a third of the screen): the rear sight needs the eye's blur (depth of field at the near plane, both ears nearly transparent), and the aim its own field of view | the orchestrator (pictures u-foot, c2-foot) | looks (MW2019), feel | wanted: the graphics agent's depth of field when aiming (its goal 4), Sol for the eye relief and field of view |
| On foot, heard: a round into a trunk sounds two or three times at once; footsteps are dry everywhere (a short send to the place); no left and right foot; no hollow thud on the steel deck; rounds into buildings make no sound (the raycast does not know walls); incoming cracks need the war's rounds near the camera | footsound | feel | wanted: the first is Sol's to rule on; cracks with appwar3; the rest a second sound pass after Jay Jay has listened |
| The busiest on-foot audio block reached 9.5 to 10.0 ms in the program on a loaded PC (2.65 ms in the lab) | footsound | smooth | to be measured on a quiet PC |
| Terrain: flat alluvial valley floors (sediment), strata benches on the limestone and sandstone, lakes in the hollows that remain, **visible rivers** (the drained area is already stored), higher summits without spikes, a coastal pass for cliffs, a coarser zone mesh away from the camera; beyond 12.8 km the ground is still the source's | terrain | looks, realistic | wanted (a second terrain pass, after `--terrain native` is the default) |
| `--terrain native` is not the default yet: no picture from eye level, none of the Huey landing or a vehicle driving on it | terrain | looks | done (the native terrain is the default in the baseline's build 287a9f80, native.md "The benchmark baseline"); 2026-11-23: no fault sheet of the ground at eye level yet: QUALITY.md Q3 |
| Vegetation: the rotor's wash on the grass (the Huey's place and thrust in a buffer the nature shaders read); the terrain shader compiled behind a loading screen (the ground drawn 2.5 s late once after an update); the mid tree level 2 % brighter than the detail level, the far level fuller than the mid; card bushes turning to face the eye a metre away; village and garden trees ending at 630 m with no canopy behind; the pop meter cannot tell parallax at buildings from pop (a depth buffer saved with each picture) | appflora3 | looks, smooth | wanted (a fourth vegetation pass; the loading screen with the controls agent's menu) |

## The survey, area by area

First pass: 2026-11-14, a read-only survey (branch `ngc/native-sweep`). Read: the headers, the main update and
input functions and the tables of constants of `game/js` (about 86,000 lines in 373 files), and the native program
`native/app/ngc-app/src` (37 files, 17,617 lines: every file's header; the input, hand-over, camera, sound, war and
HUD code in full or in large part). Nothing was built, run, heard or played: what a thing looks or sounds like is
taken from the code and the findings files, not from the screen.

**How to read it.**
- References are `file:line`. A bare name (`main.js:1600`) is under `game/js/`; `app/x.rs` is
  `native/app/ngc-app/src/x.rs`; `crates/` is `native/crates/`.
- Every claim carries a mark. **V**: verified in the code at the reference. **J**: my judgment, as a critic who
  knows the three games and the equipment. **U**: a real-world fact I am not sure of and could not check (this job
  made no web requests): check it before building on it.
- **Carried** marks a defect or a design weakness of the JS reference that the port reproduces. Those are the best
  candidates for native departures: the crate keeps the JS's behaviour for the goldens, the program (or a new,
  separately named option in the crate) does the better thing.
- Sizes: S under a day of an agent, M one agent job, L several. Items have ids (X scale, A aircraft, G ground
  vehicles, F on foot, W the war, T the world, U the interface, S sound, K the look, M smoothness) so that the list
  above and the order at the end can point at them.
- The bible's rule stands for every item about weapons and sensors (BIBLE.md section 3, "Weapons stay at game
  level"): headline figures and how a thing is operated, no guidance laws, no penetration research. Radar modes,
  switchology and procedures are operation, and are where the depth is asked for.

### 0. What runs through every area: the game is sized for a 1.3 km arcade map

The single finding that touches the most of the goal. The JS game grew out of an arcade game on a 1.3 km map (the
end screen still says `THRUST / ZARCH`, main.js:2555; the war's header reads "Carrier Command meets Raid on Bungeling
Bay", war.js:1), and each system was fitted to that map by its own compromise. Each was right for the browser game.
The map has since grown to a 5.12 km square (world/bound.js:1-4: "1280 -> 2560", the half side), about sixteen
times the area the compromises were made for, and they stayed: the comments that justify them still say "the archipelago
is ~1.3 km across" (jetfm.js:3) and "the map is 1.3 km" (units/naval/albatross.js:2). Together they are what a DCS
or Arma player would call fake first, and the port carries every one of them bit for bit. (BIBLE.md's status line
still gives the zone as 2.56 km across; the code is the later word.)

| The compromise (all **V**, all **carried**) | Where | What the player of the three games meets |
|---|---|---|
| Fixed-wing air is four times sea-level density and sound travels at 170 m/s, so indicated speeds are real and true speeds are half | jetfm.js:3-7; units/air/airframe.js:22 (`ATM = { RHO0: 4.9, A0: 170 }`) | A Hornet at 250 kt indicated covers 64 m/s over the ground. Every intercept, pattern and bomb run happens at half speed in a quarter of the room. |
| The carrier is built at 0.44 scale (deck 120 x 28 m); aircraft, vehicles and people on it are full size | units/naval/albatross.js:1-4; ships.js:24 (`CARRIER = { L: 120, W: 28 }`); units/naval/cv41plan.js:1-3 ("the real ship x 0.432"); app/jetworld.rs:49-50 | The deck is about six Tomcats long (the F-14A is 19.1 m long, **U** to the decimetre; the real Midway about 296 m, **U**). The catapult stroke is 44 m to 38 m/s (airframe.js:25), the landing run-out 26 m. A carrier pilot sees a frigate's deck. |
| Radar and missile reach are scaled to the map | jetplay.js:211-229 (the Hornet: a 120 degree cone to 2 km); units/air/tomcatplay.js:31-33 (AWG-9 4 km; AIM-54 to 3.6 km, AIM-7 1.7 km, AIM-9 1.1 km) | A Phoenix shot is inside real gun-fight distances. Nothing is beyond visual range. |
| The helicopter's weapons are arcade rounds | main.js:1600 (door gun 75 m/s), 1609 (rockets 105 m/s); war.js:703-704 (they live 1.8 s and 3 s: a reach of 135 m and 315 m) | The door gun reaches 135 m. A Marine's M193, three lines away in the same game, leaves at 991 m/s on real ballistics (units/infantry/ballistics.js). Two physics in one fight. |
| Fuel is burnt faster than the engine burns it | heli.js:17 (x 25; the native Huey already burns at the real rate), units/air/tomcatplay.js:29 (x 2; "the HORNET's tank is halved instead") | Endurance is a game timer, not planning. |
| The war's theatre is a 5.12 km square: 17 islands, the fleets start about 2.5 km from its centre | world/bound.js:4; world.js:18-42 | At the game's half speed a jet crosses it in 45 to 80 seconds (450 and 250 kt indicated); in real air it would take 22 to 40. Everon in Arma Reforger is roughly 13 km across (**U**); a DCS map is hundreds. |
| The war's rules are sized to it: sight radii of 100 to 380 m, a pad captured in 6 s | war.js:37 (`SIGHT`), war.js:35 (`CAP_TIME`) | See the war's section (W1, W2). |
| And one thing built at real size beside all that: the air base's runway is 12,000 ft | world/airbase.js:17 | The runway (3.66 km) is seven tenths of the war's width and nearly as long as the AWG-9 sees. |

What is already at real scale and needs nothing: the UH-1H's flight model (real air, hueyfm.js:3), every ground
vehicle, the infantry and its ballistics, the tanks' rounds (headline muzzle velocities, units/armor/armorgunnery.js).

| Id | Item | Serves | Where it would live | Size | Proof | Depends on |
|---|---|---|---|---|---|---|
| X0 | **A decision for Jay Jay** (asked): keep the miniature and say so, or go to real scale as a named departure, in the steps X1 to X4. **J**: the goal's "depth of DCS" and "authentic" cannot be met at 0.44 scale and half speed; the sandbox and the look can. I would do X1 and X3 whatever is decided | all | SWEEP.md, NATIVE.md | S | his answer | nothing |
| X1 | Real muzzle velocities and lifetimes for every round the aircraft and the war's guns fire (headline figures only), one projectile model for the whole fight | realistic, feel | a new, separately named option in `crates/ngc-war` (the round table as data) or the program's own rounds for the player's weapons; the ported table stays for the goldens | M | a scripted burst at a board 400 m off: time of flight and drop against the figure; simbench with the option on | A1 |
| X2 | Real air for the fixed-wing aircraft: the atmosphere as a parameter of the airframe (`ATM` is one constant, airframe.js:22), real fuel flow, radar and missile reach as data | depth, realistic | a new option beside the exact port in `crates/ngc-air` (`Airframe` built with an atmosphere); the AI pilot's gains were tuned in the 4x air and need re-proving | M, L with the AI | the jet benches' numbers in true units (take-off roll, approach speed, turn radius) against the published ones | X4 (room to fly in) |
| X3 | The ALBATROSS at full size: the deck plan is generated with the scale as a number (units/naval/cv41plan.js:1-3), so the plan regenerates at 1.0; then the catapults, wires, lifts, taxi routes, crew spots, parked aircraft, hangar | realistic, depth, looks | a native model and deck table in `crates/ngc-models-naval` / `ngc-naval` beside the 0.44 ones; `app/jetworld.rs` `Deck` | L | a picture of an F-14A on cat 1 beside a photograph from the same angle; `--autojet` and `--autoland` pass on the big deck; the three-view fit (BLUEPRINT-AUDIT) | X0 |
| X4 | A theatre to match: the zone's half-size is one constant by design and has been doubled once already (world/bound.js:1-4; the air base "moves with BOUND", world/airbase.js:9; the nav cell scales, world.js:92), but the land plan is hand-laid (world/terrain.js) and the war's baked table (31.8 M cells) grows with the area | sandbox, depth | a second, larger plan as a native world option; the war's rules read distances from tables | L | simbench pacing (first contact, war length); flight times between islands; bake time and memory | X0, T5, M5 |

### 1. The aircraft the player flies

**What is there, JS.** The UH-1H: a blade-element flight model with dynamic inflow, vortex ring, ground effect,
retreating-blade stall, mast bumping, the stabiliser bar, a T53 with governor, starter, hung start and flame-out
(hueyfm.js:1-25); the game's systems (battery, generator, inverter, governor AUTO / EMER, force trim, hydraulics, the
twenty caution captions; heli.js:31-40); a 3D cockpit with about seventeen working switches (main.js:1363-1378), the
XM60 reflex sight, the M130 dispenser, a door gun, rockets and bombs (main.js:1596-1617), sling, winch and troop lift
(units/air/airlift/), damage by part (damage.js). The F/A-18A: the parametric airframe with the Hornet's control
laws, catapult and wires, AIM-9, Mk-82 with CCIP, the gun, a radar picture, DDIs, HI, TACAN and ICLS to the carrier,
RWR, ALE-39, cautions, g tolerance, ejection (jetplay.js:1-4). The F-14A: sweep (AUTO, MAN, emergency, oversweep),
TF30 compressor stalls and airstarts, the AFCS, the RIO's seat with a track-while-scan AWG-9, STT, three missile
types (units/air/tomcatplay.js:1-9). Also flyable in the JS: the CH-46E (tandem model, AFCS, APU, troops), the
KC-130R from the air base (para drops), the SR-71A (inlets, unstarts, reconnaissance passes). AI only: MV-22, WASP,
SHRIKE, REAPER, SHAHED; the AI flies real flight models.

**What is there, native.** The Huey flown by the game's own layer with the cold start, a clickable cockpit, real
fuel, damage from the war (app/huey.rs, app/hueyworld.rs). The Hornet and the Tomcat off a standing carrier: launch,
trap, both of the Tomcat's seats, every display live (app/jet.rs, app/tomcat.rs). Their weapons are counted and go
nowhere; the radar and RWR see no units (app/jetworld.rs:22-27, app/tomcatworld.rs:19-24, app/hueyworld.rs:17-21).
The CH-46, C-130 and SR-71 are ported in `crates/ngc-air` and not in the program.

| Id | Item | Serves | Where it would live | Size | Proof | Depends on |
|---|---|---|---|---|---|---|
| A1 | **Nothing the player fires does anything, and nothing can be locked** (**V**, the three world files above). `ngc_sim::Sim` already offers what is needed: `hit_test`, `damage`, `blast` (crates/ngc-sim/src/lib.rs:1130-1139), `aircraft()` / `units()` for the radar's contacts, `threats()` for the RWR (lib.rs:1074) | depth, sandbox | the three `World` impls in the program answer from the war instead of "none"; over the war's thread they become messages | M | `--war --autojet` with a drone ahead: the report counts contacts, a lock, a hit, a kill; a picture of the TID with tracks | the war thread's adoption (the list); X1 for honest ranges |
| A2 | **Aircraft fly through trees and buildings** (**V**, **carried**: the flight step is given the ground, the sea and decks only, main.js:1553; no tree or solid in app/hueyworld.rs or app/jetworld.rs). The ground host has both as colliders for vehicles and men | realistic, feel | a native departure in `app/hueyworld.rs`: rotor disc and fuselage against `naturehost::zone_trees` and `ngc_world::solid`, feeding the Huey's own damage (a blade strike) | M | a scripted flight into a tree line: a strike event in the report; a test on the host | nothing |
| A3 | **The radar is an oracle, not an instrument.** The Hornet's designates "the air contact nearest the nose" by itself and names its type (jetplay.js:211-229, **V**); there are no search modes, no antenna elevation, no cursor, no range scale, no IFF step. The Tomcat's is better (numbered tracks, hook, STT; tomcatplay.js:290-313) but tracks everything in the volume at once. **J**: a DCS player expects to work for a contact: scan volume, bars, a cursor to designate, the close-combat modes, a contact that fades when it leaves the beam | depth | a new radar-operation module beside the exact port in `crates/ngc-air` (operation only, bible rule), drawn on the existing display canvases | L (M a jet) | a scripted check: a contact outside the scan volume is not shown; a `--press` run that slews, designates and locks, with the display's picture | A1 |
| A4 | **Carrier procedures stop at the catapult.** F6 puts a fresh jet on cat 1 with engines turning (app/jet.rs:8-11, **V**); there is no start on a parking spot, no taxi under a director, no hook-up, no pattern, no graded pass. The pieces exist: the AI's launch queue and taxi (units/naval/deckops.js), the deck crew, the LSO's and the air boss's voice roles (voice/voice.js:13), the ICLS needles (jetplay.js:249-257) | depth, sandbox | the program: the player's jet through `deck_ops` like the AI's (ngc-sim's second job put the player's jet in the queue); a director's signals as crew poses; a pass graded from the trap's numbers | L | `--autojet` from a parked start: the report lists each step; a picture of the director; the grade line for `--autoland` | A1, S3 (voices), X3 |
| A5 | **The Huey's armament is a leftover.** She drops bombs (main.js:1613, **V**); the pilot fires "the door gun" along an aim vector at 75 m/s (main.js:1598-1600). **J**: a UH-1H of 1980 has door M60Ds worked by the crew chief and gunner, and as a gunship fixed forward guns and rocket pods (the M21 fit, **U** for which units still flew it in 1980) | realistic, sandbox | a native departure: the door guns as crew positions (the player may take one; otherwise the crew fires at what threatens, as the war's helicopters already do: `crates/ngc-air` `rotary::host` has door gunners), no bombs, an armament panel for the pods | M | pictures from the gunner's seat; a scripted burst (X1) | A1, the seats (the list: app-foot) |
| A6 | **The Huey's radios and navigation are painted on.** Five radio panels are modelled (hueycockpit.js:415-418) and one function works: the logistics call (main.js:1370). **J**: the DCS Huey's charm is the ADF needle and FM homing | depth | the program plus a small beacon table: an NDB at each friendly pad and the carrier, FM homing on a squad's radio for pick-ups, the RMI and course needles driven by them | M | pictures of the RMI needle from two scripted places; a test of bearing against geometry | S3 for the voice side |
| A7 | **No wind anywhere in the air** (**V**, **carried**: "body-axis air velocity (no wind)", units/air/airframe.js:235; none in hueyfm.js). No gusts, no turbulence, no burble behind the island, no weathervaning in the hover; the infantry's ballistics does have wind (units/infantry/ballistics.js:63) | realistic, depth | a wind field as a new optional input of each flight model in `crates/ngc-air` (zero wind is the ported path, bit-identical); one field shared with the sea state and the trees | M | hover trim in 15 kt from the side against calm (pedal and cyclic offsets); the benches unchanged at zero | T2 (weather) |
| A8 | **The other aircraft are not flyable natively**: the CH-46E first (**J**: it is the sandbox's link between the deck and the ground war: lift a squad, land it, the squad fights), then the C-130's drop, then the SR-71. Their play layers and hosts are ported (findings table: air4, air5) | sandbox, depth | `app/` files after the pattern of `app/tomcat.rs`; the war's own CH-46 model is ported (models-war) | M each | the autopilot checks of each (`--auto...`), pictures, frame pairs | the cockpits' canvases for the CH-46 and C-130 (NATIVE.md's table has them queued: check) |
| A9 | **Sling, winch, troops and the door are not in the native Huey** (**V**, app/hueyworld.rs:17-21). In the JS they are what the helicopter is for | sandbox | the program, on `crates/ngc-air`'s sling and heavy drop (ported, air2) and the rotary squads | M | a scripted lift of an M151 from the pad to the next island: the report's load, cable tension, set-down error | G9, app-foot |
| A10 | **The jets' cockpits cannot be clicked, the g vignette, the parachute and the HI's moving map are not drawn** (**V**, app/jet.rs:17-18, app/tomcat.rs:21-23). The pilot blacks out without seeing it come | depth, feel | the program: the Huey's `pickSwitch` path for the jets; a full-screen vignette from the game's `blood` / `gloc` values; the canopy model | M (S each) | a `--click` option beside `--press` (U6); a picture at 8 g in the `--autojet` turn | nothing |
| A11 | **Start-up is a ten-second key.** The one-key start takes about 10 s (main.js:1380-1381, **V**); by hand it follows the flight model. **J**: offer the real sequence at real times as the default in the native build, the quick start as the assist; a kneeboard page instead of the capital-letter hint line (main.js:1486-1499) | depth, feel | the program (a native default), U4 for the kneeboard | S | the timeline in the `--cold --autostart` report against the -10's sequence (**U**: about 40 s to idle) | U4 |
| A12 | **The wingman is never there** (**V**: built only when the jet is left flying, which the program never does; app/jetworld.rs:28-29). **J**: a flight of two with a few orders is where the sandbox and DCS meet | sandbox, depth | the program lets the war keep a jet the player leaves; `ngc_war::wingman` is ported exact | M | `--war`: the wingman's track in the report | A1 |
| A13 | **Loadouts are fixed.** The Tomcat has stations and a `loadout` (units/air/tomcatfm.js); nothing lets the player choose on deck. **J**: a rearm page on the kneeboard or with the plane captain | depth, sandbox | the program | M | a picture of each loadout; the mass and drag lines in the report | U4 |
| A14 | The Hornet's contact names include `drone: 'SEA KNIGHT'` for a hostile type (jetplay.js:229, **V** that the line reads so; **J**: left from when the capture drone became the CH-46). Worth one look by whoever does A3 | realistic | `crates/ngc-air` keeps it; the program's own naming | S | the name on the display's picture | A3 |

### 2. The vehicles and the armour

**What is there, JS.** Wheeled: the M151A2, the M35A2 and four civilian cars on one model with Pacejka tyres,
suspension with roll centres, an exact drivetrain, fording, 4x4, three gearbox modes, a wheel change, an
extinguisher, live cab gauges, seats with doors, a pedestal M60 and a ring-mount M2, damage both ways and wrecks
(units/wheeled/vehiclefm.js:1-15, wheeledcraft.js:1-8); civilian traffic the player can commandeer
(wheeledcraft.js:163). Tracked: the M60A3 TTS and the M113A2 as 6-DOF track models with four and thirteen seats,
a stabilised gun with a laser rangefinder, three main-gun rounds, a loader, day and thermal sights with a mil reticle
and read-outs, an armour model with component damage, crew wounds, fire, cook-off and the M / F / K kill states,
road wheels and final drives that fail one by one (units/armor/armorcraft.js:1-22, armordamage.js:1-12,
armorsight.js:1-5); the M113 swims; deliveries by CH-46 and LCM-8; AI drivers.

**What is there, native.** All four are drivable from the pad with their models animated, every station's camera,
the HUD's lines and their sound (app/drive.rs, app/tanks.rs). Not there (**V**, app/tanks.rs:13-33,
app/drive.rs:16-21): the war (nothing shoots at them, their rounds hit only the ground), the interiors and crew,
the thermal picture, the damage effects, dust, exhaust and wake, felled trees, the pointer's capture.

| Id | Item | Serves | Where it would live | Size | Proof | Depends on |
|---|---|---|---|---|---|---|
| G1 | **The wheeled vehicles move at 60 Hz whatever the frame rate** (**V**, **carried**: a fixed 1/60 s step on an accumulator and the last step's pose is what is drawn, units/wheeled/wheeledcraft.js:316-326; `WheeledPlay` is that code at parity). At 150 frames a second the jeep and the camera riding on it advance on two frames of five: a judder against the world. The tanks do not have it (their step divides the frame's time, units/armor/trackfm.js:778) | smooth | a native departure in `app/drive.rs` only: keep the previous step's pose and draw the blend by the accumulator's remainder (the model and the camera); the simulation stays bit-identical | S | `--drive --autodrive` at steady throttle: the spread of the camera's displacement per frame before and after (it should fall to the speed's own change) | nothing |
| G2 | **Buttoned up in a tank you look out through the hull's walls** (**V**, app/tanks.rs:21-25): the interiors, the stations' controls and the crew in the hatches are not drawn. The models and stations are ported (models-vehicles) | looks, depth | `app/tanks.rs` | M | a picture from each station of each vehicle | nothing |
| G3 | **The gunner's sight is lines and text, and the thermal sight shows the day picture** (**V**, app/tanks.rs:26-27). The JS draws an eyepiece with a vignette and a mil reticle, and renders the scene in heat greys through a green phosphor (units/armor/armorsight.js:1-5); the heat tag is already carried in the model data (`crates/ngc-geo/src/merge.rs:35`). **J**: a thermal sight is one of the pictures people remember from Modern Warfare and from Arma | looks, depth | the program: the eyepiece as a canvas drawing through ngc-canvas; a second render of the scene with a heat material and a phosphor pass | M (eyepiece S, thermal M) | side by side with the JS's dev page (game/dev/tank.html) at the same place; frame time with the sight up | nothing |
| G4 | **The guns hit nothing** (**V**: `hit_test` answers nothing and `damage` / `blast` are empty, app/tanks.rs:179-189; the wheeled guns' rounds are counted, app/drive.rs:17) | sandbox, depth | `app/tanks.rs` and `app/drive.rs` answer from `ngc_sim::Sim` (`hit_test`, `damage`, `blast`); the war's fire into `V.hit` (the armour model is ported) | M | `--war --drive m60 --autodrive` against a placed target: shots, hits, kills in the report; the tank's own component damage after a scripted hit | the war thread's adoption; app-war2 has "the vehicles' hurt" next |
| G5 | **A tank is a crew of four and only one of them does anything.** From any seat the keys are orders to an AI driver (armorcraft.js:20), but I found no AI gunner or commander in units/armor (**V** by search): when the player drives, nobody fires; when he lays the gun, nobody scans. **J**: Arma's and Steel Beasts' crews answer "gunner, sabot, tank" | sandbox, depth | a new crew module beside the port in `crates/ngc-ground` (a gunner who lays on what the commander designates or on what threatens, a loader's call, the driver's replies), the program's voices | M | a scripted engagement from the commander's seat: designate, the report's lay time, shot and call-outs | G4, S3 |
| G6 | **Driving feel**: steering with weight, trim of throttle and brake (the list: app-controls). To add from the code: the tanks' steer is keys with a full-lock modifier (app/tanks.rs:29), the wheeled keyboard steer "narrows with speed" (wheeledcraft.js:7): **J** both want an analogue path from the mouse or a wheel as the default suggestion, and a visible wheel / tiller that matches the input | feel | app-controls' job | S | the test menu's input traces | app-controls |
| G7 | **What a vehicle does to the ground and the air is missing**: dust by surface, exhaust on start and under load, wake when swimming, track and tyre marks, the scorched paint and the burning wreck (**V**, app/tanks.rs:21-24, app/drive.rs:27-28). The rules are ported (`crates/ngc-fx` `dmgviews`, wash) | looks, feel | app-fx's draw lists; the marks as decals | M | pictures on dirt, road and in the water; frame pairs | app-fx |
| G8 | **A pushed tree falls only in the simulation** (**V**, app/tanks.rs:16-18) | looks, realistic | `app/nature.rs`: a tree entity laid over along the push | S | a picture after `--autodrive` through the wood | nothing |
| G9 | **Nobody rides.** The M35's benches, the M113's eleven troop seats and the Huey's cabin are never boarded (findings/native-app-people.md "Not done"). **J**: carrying a squad to a fight is the Arma loop | sandbox | the program with the rotary squads and the ground war's Marines (`embark` rules are ported) | M | a picture of a loaded M35; the squad's census before and after the drive | app-foot, the war's third pass |
| G10 | **The civilian cars and their traffic are not in the program**; in the JS the roads carry 1980 cars the player can take (wheeledcraft.js:163; world/ambient.js). The wheeled port left `V.traffic` out (findings/native-ground.md "Not started") | sandbox, looks | `crates/ngc-ground` goal 5, then the program | M | a picture of a village street with traffic; the cost per car | T7 |
| G11 | **Supply as a load on a truck.** The M35 has cargo (BIBLE section 2) and nothing to carry. See W1: in the war's better rules the truck is the supply line | sandbox | W1 | with W1 | with W1 | W1 |
| G12 | **Lights that light**: head lamps, blackout lamps and the tank's driving lights are switches without a night to use them in, and the program has no local light at all (K1) | looks, realistic | K1, T1 | S after K1 | a dusk picture | K1, T1 |

### 3. The man on foot (suggestions for its owner)

This is Sol's code and, in the program, app-foot's job today. I surveyed it as a player would meet it; nothing
here is a claim on that work.

**What is there, JS.** First person with stances, sprint, jump, ladders, wading and swimming, moving decks
(foot.js:1-5); lean, stamina, sway, breath, recoil, zeroing, a fire selector, a bipod (found by search in
marinesim.js, units/infantry/soldier.js, rifleman.js, weapons.js); the M16A1, M60, M203, M72, M1911, M67 and M18;
real exterior ballistics with wind; a grid inventory and ALICE gear; wounds by body part with bleeding, treatment
from the kit, buddy aid, drag and carry (marine.js:1-12); loot crates, resupply on pads; rounds that hurt the war.
**Native.** All of it engine-free in `crates/ngc-infantry` (viewmodel, body overlays, weapons, the foot craft); the
program has the Marine by the pad and the war's men as the lite figure; app-foot is putting the player on foot.

| Id | Item | Serves | Where it would live | Size | Proof | Depends on |
|---|---|---|---|---|---|---|
| F1 | **Getting in and out is a key that teleports** (**V**, **carried**: `getInOut` finds the nearest door within 2.6 m and swaps the craft at once, main.js:1836-1850; natively F1 to F7 swap from anywhere, app/drive.rs:21). **J**: Arma Reforger's player opens a door, climbs in, and sees his hands on the wheel; the first-person body overlays for ladders and reaching are ported (`bodyvm`) and could carry a mount | sandbox, feel | the program: a short mount (walk to the door point, the door's animation, a camera move into the seat), the F-keys kept as the test menu's shortcuts | M | a picture sequence from a `--press` run; no frame over budget across the hand-over | app-foot |
| F2 | **No vaulting or mantling** (**V** by search: neither word in foot.js, footsim.js, marine.js, marinesim.js or the infantry's soldier files). A sandbag wall stops a Marine. **J**: mantling is half of Modern Warfare's movement feel | feel, sandbox | a new option beside the port in `crates/ngc-infantry` (an edge query on `ngc_world::solid`, a climb on the body overlay) | M | a scripted run at a 1 m wall: over it in the report; a picture mid-vault | app-foot |
| F3 | **No map, compass, binoculars or radio in the hands** (**V** by search for a compass; the JS map is a screen overlay, main.js:2612). **J**: in Reforger these four are how a soldier knows where he is and who to call | sandbox, depth | items in the inventory with first-person models; the radio opens W5's menu | M | pictures of each in the hands | U3, W5 |
| F4 | **Being shot at does nothing until it hits** (**V** by search: no suppression on the player; the AI has morale in marineai.js). **J**: the crack before the thump (the infantry's sound already delays the report by distance, units/infantry/infantryaudio.js:4), a flinch, dust from near hits | feel | the program: near-miss events from the war's rounds to sound and camera | S | a scripted near miss: the sound's tape shows crack then thump; the camera's trace | app-sound, app-fx |
| F5 | **The player cannot lead.** The Marines have squad states, formations and orders inside their AI (units/groundwar/marineai.js) and the war takes orders (`Sim::order`, crates/ngc-sim/src/lib.rs:1156); no key or menu gives the player a fire team | sandbox | W5's menu on foot; a squad that takes the player as its leader | M | a scripted order: the squad's positions before and after | W3, W5 |
| F6 | **The weapon's handling against the target** (for the owner to judge on the screen, I could not): time to the sights, sprint-out time, reloads in stages that can be interrupted, the weapon's inertia when turning, resting it on cover (the bipod exists), the first-person shadow and legs. The list has the lighting and the field of view with app-foot | feel | Sol's viewmodel; the program's render | S each | frame-by-frame pictures of a reload; timings in a test | app-foot |
| F7 | **Buildings are closed boxes natively**: the JS draws rooms near the camera and opens doors with F (interiors/interiors.js:1-17); the program draws none (T6) | sandbox, looks | T6 | L | T6 | T6 |
| F8 | **Dying costs a "life"** (the game's lives rule, marine.js:12; `G.lives` in main.js). **J**: Reforger's answer is a respawn at a held base that costs supply, DCS's is the next airframe in the hangar; both fit the war better than a counter | sandbox | W1's rules | S | the rule in a test | W1 |

### 4. The war and its AI

**What is there, JS (and, as rules, in `crates/ngc-war` and `ngc-sim`).** Two carriers race for 17 islands. Islands
produce fuel and materiel for their holder; materiel buys aircraft, guns and research (war.js:1-9, 33; techtree.js).
Each side has a commander AI with doctrines (sim/commanderai.js, sim/redai.js). In the air: CAP Tomcats, a Hornet
strike wing, SHRIKEs, REAPERs, SHAHEDs, all on real flight models; CH-46s with Marine squads, MV-22s with machine
troops, WASP gunships. On the ground: STRIDERs, hover tanks, seized MBTs by LCAC, and Marines with a real AI
(perception, morale, flanking, cover), field care and casualty evacuation (units/groundwar/groundwar.js:1-10). Air
defence with its own engagement logic (VADS, Shilka, SA-2, HAWK, Pantsir, the LANCE). Ships with motion in a seaway
and damage by flooding and fire; a deck with a launch queue. For the player as commander: a command board
(units/commander/board.js), a research page, a radio command net with read-backs that can be spoken to through the
microphone (voice/commandnet.js, voice/recognition.js), a para-dropped repair team (drop.js), the carrier's helm
(helm.js), a spectator mode with both sides played by the machine at 1x, 4x or 16x (sim/spectator.js:1-8).

**What is there, native.** The whole war as one host (`ngc_sim::Sim`), also on a thread of its own; the program
(`--war`) steps it once a frame and draws ships, aircraft, structures and guns, fire and the Marines as the lite
figure; the feed as three fading lines (app/war.rs:199-200); the Huey takes the war's hits. Not there: every way
the player acts on the war except being a target in the Huey.

| Id | Item | Serves | Where it would live | Size | Proof | Depends on |
|---|---|---|---|---|---|---|
| W1 | **The rules are an arcade strategy game's** (**V**, **carried**): an island is taken by setting a helicopter on its pad for 6 seconds once its guns are out (war.js:5-6, 35); stores are two numbers that tick up (war.js:36 `PROD`); a lost craft costs a "life". **J**: the Reforger player expects to take a base by holding its ground with men against its defenders, to be connected to it by radio and road, and to see supply as loads that are driven and flown in. The pieces exist: the ground war already measures presence on an island and has its own capture clocks (12 and 9 seconds: units/groundwar/groundwar.js:37 `CAP_RW`, `CAP_MAR`), deliveries by CH-46 and landing craft are simulated | sandbox, realistic | a second, named ruleset beside the ported one in `crates/ngc-war` (the ported rules stay for the goldens and the simbench): capture by ground presence over minutes, supply as physical loads from depot to base, respawn at a held base for a supply cost | L | simbench under the new rules: wars still end, in how long, with what losses; a test per rule | W3, G9 |
| W2 | **The war's sight is a strategy game's fog** (**V**, **carried**: sight radii of 100 to 380 m, war.js:37; the JS darkens terrain, trees and buildings "where you have never been" and shows enemy units only inside the radii, fog.js:1-4). In first person an enemy helicopter would appear out of clear air at 180 m. The native program draws every unit (app/warair.rs) and has no fog: keep it so. **J**: what the fog was for belongs on the map, as reports with an age | realistic, sandbox | the program: never port fog.js's darkening; the map shows contacts as reported (who saw it, when) | S (a decision), M with the map | a picture: an enemy 2 km off is on screen and not on the map | U3 |
| W3 | **The player is not in the war** beyond the Huey being shot at. In the F-14A he is nobody: `player_now` has an arm for the Hornet and one that looks for a ground vehicle, and the Tomcat falls through to `None` (**V**, app/war.rs:232-250). In a vehicle or a jet he is not hurt (app/war.rs:293-294). His fire counts for nothing (A1, G4) | sandbox | `app/war.rs` (the Tomcat's arm is five lines), then the list's "The player as a soldier in the war" | S for the Tomcat, M for the rest | `--war --tomcat`: "war player: air tomcat" in the report and threats on the RWR | app-war2 owns the file today |
| W4 | **Four islands cannot be taken natively at all.** Cave islands fall only to stealing the pod from the cave (war.js:6), and the cave is the old 2D game flown at 0.36 scale (heli.js:15, level.js:1, main.js:1620); the program rightly does not have it (app/hueyworld.rs:20). **J**: do not port the cave. Give a fortress an on-foot objective (a bunker complex cleared by a squad) or a siege rule in W1 | sandbox, realistic | W1's ruleset; a fortress model with an interior (T6) | M after W1 | a war under the new rules in which a fortress changes hands | W1, T6. (**V**: the three fortresses NORTH ROCK, SOUTH REEF and CITADEL and the enemy's headquarters, "taken only via its cave", world.js:6-7, 21-23; taking that headquarters is one of the two ways to win, war.js:9) |
| W5 | **The commander has five orders** natively (`Order`: a Sea Knight to an island, an AA gun, a CAP, the carrier's refit, the carrier's course; crates/ngc-sim/src/lib.rs:1190-1201, **V**), and the program gives none. The JS's radio desk has more (transport, supply, replacements; voice/operations.js). **J**: the sandbox wants a radio menu in the DCS and Arma manner, one level deep per station: fire support, lift, supply, medevac, orders to the player's own squad | sandbox, depth | the program: a radio menu on a key and on the HOTAS, over `crates/ngc-radio`'s command net (ported); new orders as new `Order` variants beside the five | M | a `--press` run that orders a lift: the receipt and the outcome in the feed | U2, S3 |
| W6 | **The feed is three lines of capitals that fade in eight seconds** (**V**, app/war.rs:199-229) and there is no map (the list has it as wanted). **J**: a war the player cannot read is weather. The 1980 side is analog by the bible: a paper map with grease-pencil marks from the radio, a log on the kneeboard that can be scrolled back | sandbox | U3, U4 | M | pictures | U3 |
| W7 | **A war cannot be saved** (**V** by search: no save in main.js or war.js beyond preferences; nothing serialisable in `crates/ngc-sim`). **J**: a war lasts an evening; a sandbox is something to come back to | sandbox | `crates/ngc-sim`: the state written and read back (the war is seeded and deterministic, which makes the proof cheap) | L | save at t, load, step n: the same state hash as the unbroken run | the war thread |
| W8 | **No game-master view.** The JS has the spectator (sim/spectator.js: both sides by machine, time at 1x / 4x / 16x, a camera that follows the action, the commanders' reasons on an overlay). The program has `--free` and `--warp`. **J**: the spectator plus hands (place a unit, give a side stores, change an owner: `Sim::set_owner` exists, lib.rs:1149) is Reforger's Game Master and DCS's mission editor at once, and it is also the best test tool the project could have | sandbox, smooth (testing) | the program on the war's thread (pace is already a parameter: `thread::Pace`) | M, L with placing | a scripted scene set and photographed with no hand on the keyboard | the war thread, app-controls' test menu |
| W9 | **The ALBATROSS can be refitted to fly** (**V**: `COST.sky`, war.js:33; "The SKY CARRIER's bridge ... the lift lever", helm.js:1-4; `Order::UpgradeCarrier`, "the ALBATROSS's sky refit"). **J**: a Midway-class ship on lift fans is the one thing on the player's side that breaks the bible's own tone ("grounded and realistic, not campy", BIBLE section 1). Keep the rule in the crate; do not offer it natively, or give the idea to the RUNAWAY, whose machines hover by design | realistic | the program and W1's ruleset simply never issue the order | S | none needed | Jay Jay's word (asked) |
| W10 | **Health bars over every unit** (ui/unitmarkers.js:1-5, **V**) are in the JS. The program has none: keep it so; at most DCS-style labels as an option, off by default | realistic, looks | the program | S | a picture with and without | nothing |
| W11 | **The enemy's machines and the full soldier near the camera are not drawn** (app/warground.rs header) | sandbox, looks | app-war2's job | in hand | its pictures | app-war2 |
| W12 | **Rescue is a line of text**: an ejected pilot waits "UNDER THE CANOPY" (app/jetworld.rs:758) and nothing comes. The JS flies a rescue (main.js:1340 `updateRescue`). **J**: a downed pilot to fetch with the Huey's winch is a mission the sandbox makes by itself | sandbox | the program, on A9 | M | a scripted pick-up | A9 |
| W13 | **Nobody civilian lives here**: side 0 is in the bible (fishing boats, traffic, people who flee) and the JS has ambient life (world/ambient.js, world/life.js); the program has none | looks, sandbox | T7 | M | T7 | T7 |
| W14 | **A war ends without a word**: `Sim::over()` is printed in the report (app/war.rs summary) and the player sees nothing. **J**: a debrief from the war's own log and telemetry (who took what, who shot what: `Sim::log`, `Sim::telemetry`) is DCS's last screen and costs little | sandbox, depth | the program | S | a picture of the debrief after a warped war | U2 |

### 5. The world

**What is there, JS.** The control zone: a main island with bays, a mountain spine, a plateau, farmland and two
rivers, HOME ISLAND across a strait, reefs and islets, on a 2.5 m lattice with surface kinds (world/terrain.js:1-13);
roads, towns, farms, harbours and power lines; beyond the zone a procedural land streamed in 400 m chunks from a
worker with near, far and detail levels (world/life.js:1-8, world/chunkgen.js:1-7); an air base in the Beale mould;
four tree species, scrub and ground clutter; buildings that can be knocked down to ruins (world/damage.js); rooms
drawn near the camera with doors that open, the carrier's hangar deck and island, barracks huts
(interiors/interiors.js:1-17); a sea with states 0 to 7 that drift, ships that ride it, fish and birds; ambient
life. One fixed sun (main.js:429), fair-weather cumulus on a fixed wind (renderkit/atmosphere.js:42), no night, no
rain, no wind on anything that flies.

**What is there, native.** The zone's ground at full resolution without levels of detail and a coarse far grid to
12 km (app/ground.rs:1-4); the built world built once at its nearest level (app/world.rs:4-7); the air base; trees
with the engine's cross-fade; clutter, scanned rocks and bushes, photographed ground; clouds and their shadows; a
flat sea sheet with small waves in its shading (app/main.rs:648; app/look.rs step 3); one fixed sun
(app/main.rs:671).

| Id | Item | Serves | Where it would live | Size | Proof | Depends on |
|---|---|---|---|---|---|---|
| T1 | **It is always the same summer noon** (**V**, **carried**: main.js:429; app/main.rs:671, and a fixed base exposure at :700). **J**: dusk, dawn and night are where Modern Warfare's look lives (lamps, tracers, fire lighting smoke), where DCS's carrier landings get their name, and what makes head lamps, the landing light and the thermal sight mean something. The engine's sky is physical, so a sun that moves is mostly an angle; night needs a moon, stars, the lamps of K1 and a wider exposure range | looks, realistic, depth | the program: a `--time hh:mm` and a clock; later the war's own clock | M for dusk and dawn, L for a full night | pictures at four hours from the same camera; frame times; the exposure's trace | K1 for night |
| T2 | **No weather**: one cloud cover (app/clouds.rs:31 `COVER_FAIR`), no overcast, rain, haze or fog bank, no wind (A7). The sea state does drift (units/naval/seaweather.js). **J**: one weather state driving cloud cover, wind, sea state, visibility and wet surfaces together is what makes a sortie different from the last | realistic, looks, depth | a weather state in the program (and as an input to A7's wind and the sea) | M, L with rain and wet surfaces | pictures of three states; the flight models' numbers in wind | A7, K2 |
| T3 | **The ships ride a sea that is drawn flat** (**V**: one sheet at y = 0, app/main.rs:648, while the war's hulls heave, pitch and roll, app/warships.rs header). `Sim::sea_y(x, z)` is the surface the ships float on (crates/ngc-sim/src/lib.rs:544). The list has "the sea's swell and foam" as wanted | looks, realistic | the program: the sheet displaced by the same surface near the camera, wakes and bow waves (app-fx has wakes), foam at the shore | M | a picture of a hull's waterline at sea state 5 against the drawn surface; frame time | nothing |
| T4 | **A camera in or above the clouds is not handled** (**V**, app/clouds.rs:8-9; the JS has a cloud floor for it). The jets climb through 1,650 m in under a minute | looks | `app/clouds.rs` | S to M | pictures at 1,700 m and 3,000 m | nothing |
| T5 | **The ground has no levels of detail** (**V**, app/ground.rs:3-4: the zone's 2.5 m grid is 4.7 million vertices, drawn whole, and again in the shadow maps). It holds 6.5 ms today; it will not hold a bigger zone (X4) or a second view (VR) | smooth | `app/ground.rs`: chunks at several resolutions with a cross-fade, coarser in the far cascades | M | triangles a frame and the benchmark's views before and after; a difference picture at range | nothing |
| T6 | **No room can be entered natively.** Buildings, the carrier's hangar and island, the barracks are shells (findings table: "left: ship and building interiors"). On foot that is the difference between a village and a backdrop | sandbox, looks | the interiors port in `crates/ngc-models-world` / `-naval`, then the program with doors as the ported `Solid` has them | L | pictures through a doorway and from inside; the cost per room | app-foot |
| T7 | **The lived-in world is still**: no people, traffic, boats under way, birds, fish or chimney smoke natively (the JS: world/ambient.js; units/naval/seabirds.js is ported, the fish simulation is not) | looks, sandbox | the program, on `crates/ngc-world`'s life once ported | M | a village picture; the cost | G10 |
| T8 | **Beyond the zone the land is bare** (**V**, app/world.rs:4-7: the streamed chunks outside the zone are not there). A jet leaves the zone in under a minute. `ngc-sim` already builds the lived-in world's cells ahead without a stall (`world_ahead`) | looks, smooth | the program: chunk meshes built on a worker thread, two in flight, as the JS does | M | a flight out to the air base: worst frame, pictures | T5 |
| T9 | **Buildings cannot be knocked down natively** (ruins are not drawn, app/world.rs:6); the war's bombs fall on houses that stand | realistic, looks | the program with app-fx: the JS collapses a building's vertex ranges and draws its ruin (world/damage.js, ported in ngc-world) | M | a picture before and after a bomb | app-fx |
| T10 | **Power lines are not drawn** (**V**, app/world.rs:6) and nothing collides with them. **J**: wires are what kills helicopters low down; drawn and felt they are a real hazard that costs little | realistic | the program (line meshes), A2's collision | S | a picture; a scripted wire strike | A2 |
| T11 | **The floating origin** (the list): the air base is 8 km out, where a 32-bit position steps by about a millimetre. To add: the far plane is 120 km on a 0.3 m near plane (app/main.rs:691-693); on foot the weapon needs a nearer near plane, which app-foot will meet | smooth, looks | the program | M | a picture of a cockpit at the air base against one at the pad | X4 makes it necessary |

### 6. The interface

**What is there, JS.** A DOM HUD: a numbers line and a hint line per craft, a message line, a feed; tags and
health bars over units; a minimap and a big map with zoom, pan and click (main.js:2612-2775); a pause menu with
resume, logistics, respawn, the command board, research, a field-of-view slider and the sea state
(main.js:2430-2460); the gear and health screens on foot; hotas.js with a wiggle-to-bind wizard and stored
bindings, a gamepad and a racing wheel; a VR host with controllers and hands (WEBXR.md).

**What is there, native.** One text block per craft at the top left, 17 pixels high at any resolution
(app/main.rs:622), with a permanent line of key help (app/huey.rs:759, app/jet.rs:630, app/tomcat.rs:770); the
tank's sight as black line pieces, two rings and two text blocks (app/tanks.rs:741-782); the feed. No pause, no menu, no way to leave but
closing the window (**V** by search: no Escape, no pause anywhere in app/), no map, no settings, no pointer
capture, one fixed field of view in three places (app/main.rs:691, app/drive.rs:83, app/jet.rs:47). The bindings
screen, the test menu and one binding scheme are app-controls' job today.

| Id | Item | Serves | Where it would live | Size | Proof | Depends on |
|---|---|---|---|---|---|---|
| U1 | **The screen is a debug overlay.** In the seat, with every gauge live in front of him, the pilot also reads "NR 100% TQ 30 PSI N1 ..." (main.js:1482-1484, carried through `hueyLine`), a hint in capitals and the key list. **J**: Modern Warfare's screen is clean and DCS's cockpit view has nothing on it. In the seat: nothing but messages that fade. Outside: one compact strip. The key list goes to the bindings screen | looks, feel | the program's `hud` functions | S | pictures of each view before and after | app-controls (the bindings screen replaces the key line) |
| U2 | **No pause, no menu, no settings, no way out** (**V**). A front end: Escape pauses the craft, the war and the nature's clock (app/nature.rs says "there is no pause yet") and opens resume, settings (look level, volume, field of view, sensitivity, vertical sync, window mode: all command-line options today, app/main.rs:117-170), bindings, quit; settings saved beside the program as hotas.rs already saves `controls-seen.txt` | feel, sandbox | the program | M | a `--press` run: Escape, a picture of the menu, Escape, the frame counter resumes | app-controls (shares the screen) |
| U3 | **A map**, analog as the bible has the 1980 side: the zone as a printed sheet (contours and surface kinds from the zone grid; the JS's map tiles are ui/maptiles.js), the player's own place only if he can know it, marks from the radio's reports with their age (W2), the war's lines; on a key in every craft and in the hands on foot (F3) | sandbox, depth | the program; the sheet drawn once through ngc-canvas | M | a picture of the map at three zooms; the marks after a warped war | W2 |
| U4 | **A kneeboard**: the checklist for the phase the craft is in (what the hint line shouts today, main.js:1486-1499), frequencies and beacons (A6), the loadout (A13), the war's log (W6), on the pilot's knee as a drawn page and full screen on a key | depth, looks | the program, a canvas drawing | M | pictures per craft and phase | U1 |
| U5 | **Head tracking and VR.** The JS has a VR host; the native build has neither (NATIVE.md has OpenXR as milestone M5). **J**: a DCS player flies with a head tracker or a headset, and Jay Jay has a Quest 3. Head tracking first: the pose arrives as six numbers over UDP from the free trackers (**U**: OpenTrack's "UDP over network" output is six doubles; check before building) and feeds the head-look the hat already turns | depth, feel | the program (`app/hotas.rs` beside the hat; later an OpenXR session) | S for the tracker, L for VR | a scripted pose stream turns the head in a `--shot` run; for VR, the frame time of two eyes | app-controls' hat look |
| U6 | **Scripted input cannot reach half the bindings.** `--press` knows letters, digits, F-keys and seventeen named keys (app/main.rs:184-226); Insert, Delete, Comma, Period, Minus, Equal, Backquote, Semicolon and Quote are all bound by a craft and cannot be named. There is no scripted click (the cockpit switches) and no scripted mouse | smooth (testing) | `app/main.rs` `key_named`; a `--click frame:x,y` and `--mouse` beside it | S | a run that arms, fires and sweeps the wings from a script | app-controls has HOTAS scripting |
| U7 | **The pointer is never captured** (**V**, app/tanks.rs:33: "the JS captures the pointer; this program does not"); looking is "hold the right button". A cursor mode and a look mode on one key, as DCS has | feel | the program | S | none without a hand; a test of the mode's state | app-foot needs it first |
| U8 | **Messages shout.** Everything the game says is capitals joined by hyphens ("FLAME-OUT  -  AUTOROTATE", main.js:1559). **J**: who is speaking matters: the crew chief says it on the intercom (S3), a caution lights on the panel, the kneeboard holds the procedure. The text line stays as a subtitle, in sentence case, small | feel, looks | the program's message line; S3 | S | pictures | S3 |
| U9 | **The HUD's font has no degree sign and no middle dot**, so the program rewrites them: any degree sign becomes " C" (app/huey.rs:745-748). One font shipped with the program (an open licence, in CREDITS.md) with the signs the game writes | looks | the program's assets | S | a picture of "EGT 540°C" and "HDG 045°" | nothing |
| U10 | **A crash leaves nothing to read**: full screen, no console, no file. A panic hook that writes `crash.txt` beside the program (the message, the craft, the last feed lines) and says so in a message box; the JS has crashlog.js | smooth (testing) | `app/main.rs` | S | a forced panic behind an environment variable writes the file | nothing |
| U11 | **The first minute.** The program opens in a running Huey with text in the corner. **J**: a title that offers a few slots (cold Huey on the pad, Hornet on the cat, a tank by the pad, a war in progress) is the test menu's list with a face | feel | app-controls' test menu | S on top of it | a picture | app-controls |

### 7. Sound and voice

**What is there, JS.** Everything is synthesised in WebAudio; there is not one recording (**V**, audio.js:1: "no
recordings"). Per-craft modules for the Huey, the jets, the Tomcat's 1980 warning tones, the C-130, SR-71 and
rotorcraft, the wheeled and tracked vehicles, the RUNAWAY's machines, the air defence, the infantry (the rifle's
report with crack, echoes and a delay by distance, impacts by material, footsteps, gear). Voices: phrases for crew
chief, air boss, LSO, tower, wingman, RIO, Marines and more, spoken as generated speech through radio models for
intercom, UHF, FM and the deck's loudspeaker (voice/radio.js:2-7), with a command net the player can talk to.

**What is there, native.** `crates/ngc-audio` renders the JS's graphs as Chrome does; the program plays the Huey,
the wheeled and tracked vehicles and both jets through the default device (app/sound.rs). The war, the infantry and
every voice are silent. Nobody has listened to any of it (the list: asked). The rotor, the weight and the wiring are
app-sound's job today.

| Id | Item | Serves | Where it would live | Size | Proof | Depends on |
|---|---|---|---|---|---|---|
| S1 | **A synthesiser cannot sound like Modern Warfare's guns.** That game layers recordings (close, distant, the tail of the place); here a rifle is noise through filters (**V**: no recordings). The asset policy allows open-licence recordings. **J**: keep the synthesis as the engine of everything that varies continuously (turbines, rotors, diesels) and add a sample layer for the transients: reports, blasts, impacts, the bolt | feel | a sample player in the program beside ngc-audio's graph (a native departure; the crate's tapes are untouched); assets in CREDITS.md | M plus the assets | spectra and loudness of a burst against the reference; then Jay Jay's ears (asked) | app-sound |
| S2 | **Two kinds of distance in one battle** (**V**, **carried**): the infantry's and the tanks' sounds arrive late by the speed of sound and lose their highs (units/infantry/infantryaudio.js:4, units/armor/armoraudio.js:147); the war's own explosions play at once, from nowhere, scaled by a hearing factor (war.js:167 `boomAt`). One propagation rule for every sound the program plays: delay, air, direction, what is in the way | realistic, feel | the program's sound host (the war's events carry a place) | M | a blast at 1 km in a scripted run: the tape shows it 2.9 s after the flash, from its bearing | app-sound |
| S3 | **No voice is heard natively** (the list: wanted). To add from the survey: the radio models and the phrases are ported (`crates/ngc-radio`), the roles exist for every station the player meets (voice/voice.js:13), and three items above lean on it (A4, G5, U8). **J**: this is the cheapest large gain in "authentic" left: a carrier deck without the air boss is a model | sandbox, feel, depth | the program: the speech bank played through ngc-audio's radio chains | M | the tape of a launch: each call at its moment; then his ears | Sol owns the rules |
| S4 | **Each craft's sound system keeps the engine's clock for itself** (**V**: `sound::huey`, `wheeled`, `armor` each run the timers and poll the context when their craft is the player's, app/sound.rs:177-190, 224-246), and what the player is not in mostly goes silent: a jeep left running is not heard from the Huey (the "near" voice is not made, app/sound.rs:221-222), the parked Huey's simulation stops while he drives (app/sound.rs:251). **J**: the world should not change its sound because the player changed seats | sandbox, feel | one sound host that ticks the clock once and plays every source in earshot by distance; every craft stepped (idle) each frame (M8) | M | a scripted hand-over: the tape has the Huey's turbine fading with distance, not cutting | app-sound, M8 |
| S5 | **A lost output device silences the game for good** (**V**: the stream's error callback only logs, app/sound.rs:90; the device is chosen once at start). A headset that drops and reconnects, or a change of the default device, ends the sound until the program is started again | smooth | `app/sound.rs`: reopen the default device on an error and on a device change | S | unplug in a test is not scriptable; a forced error path in a test | nothing |
| S6 | **Nothing measures the sound's own cost**: the whole graph renders on the device's callback (app/sound.rs:56-78) and an overrun is a click nobody will report. Count late callbacks and the worst render time, in the report beside the frame times | smooth | `app/sound.rs` `summary` | S | the numbers in a `--shot --sound` run with the war on | nothing |
| S7 | **The cockpit as a room**: the list has "rooms" with app-sound. From the code: the JS passes `inside` to the Huey's sound and little else (main.js:1501); canopy open or closed, a door slid back, the head out of a hatch are states the crafts already have | feel | app-sound | S each | spectra inside and outside | app-sound |

### 8. The look and the effects

**What is there, JS.** The RenderKit: a physical sky with aerial perspective and cumulus, cascaded sun shadows,
ambient occlusion, a filmic grade and bloom, surface detail by class (wear, panel lines, plaster, brick), baked far
models, level-of-detail cross-fades by screen door (PERF-BUDGETS.md), merged units; fx.js's particle pools, decals,
debris, streaks and emitters. **Native.** Seventeen look steps (the list), an engine with physical sky, temporal
anti-aliasing, GTAO, contact shadows, auto exposure, bloom; photographed ground, scanned rocks and bushes, near
grass, clouds that shade themselves, bounce light, occlusion baked into units. The effects on screen are the
rotor's dust and, with the war, streaks, flashes and explosions; app-fx is on the rest.

| Id | Item | Serves | Where it would live | Size | Proof | Depends on |
|---|---|---|---|---|---|---|
| K1 | **There is not one local light in the program** (**V** by search: no point or spot light in app/). No landing-light beam, no head lamps, no muzzle flash that lights the gunner's face, no fire that lights its smoke, no panel lighting. MW2019-LOOK.md names this ("every light is a volumetric light", "fires and sparks as local lights") and the gap table calls it large | looks | the program: lights owned by the things that have them (a lamp's switch already exists in each craft), flashes and fires as short-lived lights from the effects | M | dusk pictures: the Huey's beam on the pad, a tank firing, a burning wreck | T1 for the pictures to show it; app-fx |
| K2 | **No air**: no haze with depth beyond the sky's own, no shafts through cloud gaps or trees, no dust hanging in a street (the list: "haze and sun shafts", wanted). The engine has had volumetric fog and lights for several versions (**U**: under which names in 0.19.1 I did not check) | looks | `app/look.rs` as the next step | M | the comparison cameras of MW2019-LOOK.md section 4; frame times | T2 sets its density |
| K3 | **Glass is a clear pane** (**V**: "the glass and decal shaders" are not mapped, app/model.rs:12-13). A canopy shows no reflection of the glare shield, no scratches against the sun, no dirt; the JS has a glass shader and a fresnel patch. **J**: looking through real glass is half of a DCS cockpit's presence | looks, depth | a glass material in `app/look.rs` | M | the seat view into the sun, before and after | nothing |
| K4 | **Levels of detail switch in one frame** (**V**: a part is shown when `near <= d < far`, no fade, no margin, app/model.rs:52-63; app/huey.rs:9-10 says the dither is missing). A craft held near a band's edge flickers between levels. The trees already use the engine's cross-fade (app/nature.rs) | smooth, looks | `app/model.rs`: the same visibility ranges with a fade | S | a picture pair either side of a band; a slow approach filmed as frames | nothing |
| K5 | **Film**: no motion blur (a rotor disc and a passing jet are sharp), no depth of field (sights, cockpit), no grain or vignette. MW2019-LOOK.md's own table calls this gap small | looks, feel | `app/look.rs` | S each | pictures; frame times | nothing |
| K6 | **The first shadow cascade is 80 m long** (app/main.rs:674) and the four reach 4 km: in the seat, the shadow of the glare shield and of the pilot's hands is drawn at the resolution of a field. A cascade of a few metres while the camera is in a seat or on foot | looks | `app/look.rs` / the camera's owner | S | the seat view's shadow edges, before and after | nothing |
| K7 | **Tracers are stretched boxes** (app/warfire.rs:136), decals, debris and brass are not drawn, fire is its smoke (app/fxdraw.rs:8-11, app/warfire.rs header) | looks, feel | app-fx's job | in hand | its pictures | app-fx |
| K8 | **Every texture is uncompressed** (**V**: all `Rgba8Unorm`, app/matlib.rs:174, app/flora.rs:304, app/model.rs:245) and 31 MB of sets are compiled into the program and decoded at each start. The look's next steps (K1 to K3, people, buildings) multiply the texture count | smooth, looks | the texture pipeline (`native/tools/materials`): block-compressed sets with mips made offline, loaded from files | M | memory and start-up time before and after; a difference picture | nothing |
| K9 | **Buildings are painted boxes** (MW2019-LOOK.md's gap table: large; step 5 there). Natively they have texture sets by class. **J**: before geometry density, two cheap things read as "real": window glass that reflects the sky (K3) and rooms seen through it (T6, or a painted interior behind the pane) | looks | `crates/ngc-models-world` options, the program | L | the village comparison camera | K3, T6 |
| K10 | **The war's machines carry no markings and every escort the same number** (app/warair.rs:19-21: modex 201 on all, the RUNAWAY stencils unpainted, the AI Tomcat's wings fixed at 20 degrees because the view does not carry the sweep) | looks, realistic | `crates/ngc-sim`'s `AirView` (the sweep), the program (a number per unit as a small texture) | S | pictures of two escorts | app-war2 |
| K11 | **People close up** (the list). Nothing to add from the code that Sol's findings do not already say | looks | Sol | | | |

### 9. Smoothness, and the tooling to test it

**What is there.** The benchmark suite (native/tools/bench: named views, the program in high priority, median, 99th
percentile and worst frame of 600 frames after a 240-frame warm-up, app/main.rs:106), `--press`, the automatic
pilots for each craft, the idle-PC guard, alternated pairs. Frame times of 5.3 to 8.5 ms in the findings.

| Id | Item | Serves | Where it would live | Size | Proof | Depends on |
|---|---|---|---|---|---|---|
| M1 | **The wheeled vehicles' 60 Hz step** (G1): the one place I found where motion is not carried to the frame | smooth | G1 | S | G1 | nothing |
| M2 | **Hitches are designed out of the measurement.** The benchmark starts after the warm-up and runs only with `--shot` (app/main.rs:770), so the stalls a player feels (the first use of a thing, a new kind appearing) are never in a number. A hitch log in every run: each frame over twice the budget with its time, the craft, and what was built or spawned in it, written beside the program at exit | smooth (testing) | `app/main.rs` | S | the log of a `--war` run names its worst frames | nothing |
| M3 | **Known first-use stalls** (**V**): the first F7 builds the Tomcat in about half a second (app/tomcat.rs:200-201); a structure kind is built, with its occlusion bake (25 to 250 ms, app/warmodel.rs:3-4), in the frame the war first shows it, and again for each side's paint when an island changes hands (app/warland.rs:155-159). Model building is engine-free: do it on a worker thread from the start of the program and hand the finished meshes over | smooth | the program | S to M | M2's log shows none; the benchmark's worst frame in the war views | M2 |
| M4 | **Vertical sync is off in play** (**V**: off unless `--vsync`, app/main.rs:405, for measuring). The player's own run tears and renders frames the monitor never shows. On by default without `--shot`, or a limiter at the monitor's rate | smooth | `app/main.rs` | S | none needed | U2 for the setting |
| M5 | **The war still steps on the frame** (app/war.rs:280) at the frame's own time step; the thread is built and waits (the list) | smooth | app-war2's third pass | in hand | the benchmark's war views | app-war2 |
| M6 | **An instanced mesh is one entity per instance** (**V**, app/model.rs:14): every track link of a tank, every repeated part. With four tanks by the pad and the war's own, that is thousands of transforms to copy each frame | smooth | `app/model.rs`: real instancing, or the links baked into one skinned strip | M | entities and frame time by the motor pool, before and after | nothing |
| M7 | **Small garbage every frame**: the stick's poll clones every device with its name and vectors and builds a comparison list of strings (app/hotas.rs:301-304); every held key becomes a `String` (app/drive.rs:886, app/jet.rs:430, app/tomcat.rs:514); the war's step cost is pushed to a vector for ever (app/war.rs:281); the "seen" lists are searched linearly per unit (app/warair.rs:313, 375). None is a stall; together they are allocator traffic on the frame | smooth | the files named | S | the allocator's count per frame, if someone measures it | app-controls rewrites the first two |
| M8 | **The world stops where the player is not.** `huey::fly` runs only while he is in the Huey (app/main.rs:457): a helicopter left turning on the pad is frozen, burns nothing and cannot be shot down; a vehicle he left is stepped idle, which is right. **J**: one world tick that steps every craft (idle or crewed) is what "sandbox" means, and it removes a class of hand-over special cases | sandbox, smooth | the program's schedule | M | a scripted hand-over: the Huey's fuel falls while the player drives | nothing |
| M9 | **Cameras are bolted on.** The Huey's chase camera is the heading plus a fixed offset (app/huey.rs:720-727), the views cut, the hand-over between craft is a cut across the map. **J**: a little lag in the chase camera reads as mass; a short fade or a move on a hand-over reads as intent | feel, smooth | the program's cameras | S | the camera's trace in an `--autofly` run | app-controls |
| M10 | **Record and replay.** Jay Jay's own flying is the best test data there is and none of it is kept. Record each frame's time step, keys, buttons and axes to a file; replay it through the same systems. The simulations take their time step as an argument, so a replay reproduces the session: every bug he meets becomes a picture run, and every build can be timed on his session instead of a script | smooth (testing), all | `app/main.rs` beside `--press` (`--record file`, `--replay file`) | M | a recorded lift-off replays to the same final state (the report's lines equal) | app-controls' scripted HOTAS |
| M11 | **Start-up is not budgeted.** The war's ground table bakes for 5 s on a thread (app/war.rs:4-5), 31 MB of textures decode, every model is built; I found no total in the findings. A loading picture and one number: process start to first frame | smooth | the program | S | the number in every report | K8 |

### What the port carries from the JS (collected)

The reference's own defects and design weaknesses that the crates reproduce, by item: these are where a native
departure pays most, because the exact port already proves the rest.

| Carried | Item | Kind |
|---|---|---|
| Half-speed air for the jets, the carrier at 0.44, radar and missile reach in single kilometres, arcade rounds for the aircraft, fuel multipliers, a 5 km war | X0 to X4 | design: the map the game grew on |
| No wind on anything that flies | A7 | design |
| Aircraft pass through trees, buildings and wires | A2, T10 | defect |
| The wheeled vehicles' pose advances at 60 Hz with nothing drawn in between | G1 | defect at high frame rates |
| A radar that designates by itself and names what it sees | A3 | design |
| Bombs on the Huey and a pilot-fired "door gun" | A5 | leftover of the arcade game |
| Entering and leaving a craft is an instant swap | F1 | design |
| A pad captured in six seconds, stores as two counters, "lives" | W1, F8 | design: the strategy game |
| Sight radii of 100 to 380 m and a fog that darkens the 3D world | W2 | design |
| Four islands taken only through the 2D cave | W4 | leftover |
| A flying refit for the ALBATROSS; health bars over units | W9, W10 | against the bible's tone |
| One sun, one weather | T1, T2 | design |
| Blasts that sound at once from nowhere beside rifle shots that arrive late | S2 | inconsistency |
| No recording in any sound | S1 | design |
| A numbers line, a hint in capitals and messages that shout over a cockpit that already shows it all | U1, U8 | design |
| The Hornet's radar calling a hostile type `SEA KNIGHT` | A14 | probable defect, unchecked |

## The order I would do it in

The twenty that would change the player's first hour most, in order. It takes into account what is in agents'
hands today (the list's `agent` rows: bindings and the test menu, the sound's weight and wiring, the effects,
walking, the war's models) and does not repeat them; where an item leans on one of those jobs it says so. Sizes in
brackets.

1. **Escape: pause, a menu, saved settings, a way out; vertical sync on in play** (U2, M4) [M, S]. The first minute
   of every session: today the program cannot be left, paused or set up without a command line, and it tears.
2. **A clean screen and a real font** (U1, U9) [S]. It is on screen every second of the hour and is the cheapest
   step towards the target's look there is.
3. **The jeep drawn between its 60 Hz steps** (G1) [S]. At his 150 frames a second the first drive judders; the
   fix touches one file and no simulation.
4. **The scale, put to Jay Jay** (X0) [S]. One answer steers a dozen items (the deck, the radar's reach, the
   theatre) and stops agents polishing things that would be rebuilt.
5. **The player's fire meets the war and the war's fire meets him, in every craft** (A1, G4, W3) [M]. Until then
   the war is scenery and every weapon, radar and RWR in the game is a prop; the Tomcat's missing arm in
   `app/war.rs` is five lines of it.
6. **A hitch log, and the first-use stalls it will name** (M2, M3) [S]. "Smooth" is judged by the worst frame, and
   the suite today cannot see the frames a player feels.
7. **Record and replay of a played session** (M10) [M]. It turns every hour he plays into a test, a benchmark and
   a bug report that reproduces; everything after this item is cheaper to prove with it.
8. **Voices** (S3) [M]. The crew chief, the air boss and the squad leader are written, ported and silent; nothing
   else adds as much "authentic" for the work. Leans on app-sound's wiring.
9. **Levels of detail that fade, and poses that follow the sight** (K4, small thing 21) [S]. Popping craft and
   frozen rotors through an 8x sight are the kind of thing a critic screenshots.
10. **Trees, houses and wires stop an aircraft** (A2, T10) [M]. Low flying is what the Huey is for, and today a
    forest is a picture of one.
11. **Time of day: dusk and dawn first** (T1) [M]. The largest single change to the look, nearly free with a
    physical sky, and the precondition for every lamp.
12. **Local lights** (K1) [M]. The landing light, head lamps, a muzzle flash on the gunner's face, fire lighting
    smoke: the first thing Modern Warfare's pictures have that these do not. Leans on app-fx.
13. **The sea moves under the ships** (T3) [M]. A carrier pitching on a sheet of glass is the war's most visible
    inconsistency.
14. **A map and a war that can be read** (U3, W6, W2) [M]. A sandbox the player cannot orient in is noise; the
    map is also where the fog of war belongs.
15. **Real rounds for the aircraft and the war's guns** (X1) [M]. Worth doing whatever the answer to 4: a door gun
    that reaches 135 m beside a rifle on real ballistics is felt in the first fire fight.
16. **Inside the tank, and through its sights** (G2, G3) [M]. The M60A3 is the deepest ground vehicle in the game
    and natively it is a hull with a text overlay.
17. **Getting in and out as an act** (F1) [M]. It is how the sandbox's pieces join; it follows app-foot's walking
    directly.
18. **The sandbox's loop: troops that ride, the Sea Knight flown, the sling** (G9, A8, A9) [M each]. Lift a squad,
    land it, watch it fight: the first thing the war lets the player do for it rather than beside it.
19. **A radio menu** (W5, F5) [M]. Five orders exist and the program gives none; with the voices (8) it is the
    commander's seat.
20. **The full-size deck, then the carrier's procedures; the second ruleset** (X3, A4, W1) [L each]. The three
    large pieces that decide whether this is the game in the goal's sentence; they come last only because they are
    long and because 4 must be answered first.

Just outside the twenty: the radar as an instrument (A3), a tank crew that fights (G5), weather and wind (T2, A7),
glass (K3), one sound host and one rule of distance (S4, S2, both for app-sound), every craft stepped (M8), a
game-master view (W8), head tracking (U5), rooms (T6).

## Small things that can be fixed at once

Seen in the native program's code while reading. Each is a line or a few; none was fixed (this job edits one
file). All **V** at the reference unless marked.

| # | Where | What | The fix, in a sentence |
|---|---|---|---|
| 1 | app/main.rs:8 | The help says "R back to the pad"; R is the winch (app/huey.rs:649) and Backspace is the new Huey (app/huey.rs:619) | Correct the header; it is what a reader meets first |
| 2 | app/main.rs:1-5, 787 | The program still calls itself "the engine spike (milestone M0)" in its header and at the top of every report | Name it what it is; a report's first line should carry the build's commit |
| 3 | app/main.rs:345 | An unknown argument is only a warning, and a bad value falls back silently (`--frames`, `--head`, `--chase`, `--cam`; main.rs:281, 324-344): a misspelt option in a picture run measures the wrong thing | With `--shot`, exit with an error on any argument that did not parse |
| 4 | app/main.rs:781-785 | `--frames 0` reaches `v.len() - 1` on an empty list: an underflow and a panic | Clamp `frames` to at least 1 when parsing |
| 5 | app/main.rs:184-226 | `--press` cannot name Insert, Delete, Comma, Period, Minus, Equal, Backquote, Semicolon or Quote, all bound by a craft | Add them to `key_named` (survey U6) |
| 6 | app/main.rs:405 | Vertical sync is off unless asked for, in play as in measuring | On by default without `--shot` (M4) |
| 7 | app/main.rs:622; app/tanks.rs:774; app/war.rs:190 | Text is 17 or 18 pixels at any resolution | Scale by the window's height |
| 8 | app/huey.rs:650-651 | Collective up takes either Shift, collective down only the left Ctrl | Accept the right Ctrl too |
| 9 | app/huey.rs:619-622; app/hueyworld.rs:433-444 | Backspace gives a new Huey at once, in flight too, with full fuel, rockets and repairs for nothing | Behind the test menu, or a held chord (the list has the chord with app-controls; the free rearm is the part to add) |
| 10 | app/huey.rs:730-732 | The pilot's eye and its pitch are written as literals | Use `ngc_models_air::hueycockpit::HUEY_EYE` and `HUEY_EYE_PITCH` (hueycockpit.rs:41-43) |
| 11 | app/huey.rs:747 | Every degree sign becomes " C", so a heading or an angle would read as a temperature | Ship a font with the sign (U9); until then replace "°C" only and drop a bare "°" to " deg" |
| 12 | app/drive.rs:1011, 1067; app/jet.rs:425 | The hand-over keys kept from a craft are F1 to F5; F6 and F7 came later and are passed on to the vehicle's own key handler (the Hornet passes F7 on) | One shared list from `Active::KEYS` (app/drive.rs:125-133) |
| 13 | app/drive.rs:409, 1070 | Y in a vehicle says "WALKING IS NOT PORTED"; Y in the Huey says nothing | One answer everywhere, and it changes the day app-foot lands |
| 14 | app/war.rs:232-250 | `player_now` has no arm for the Tomcat: in the F-14A the war is given no player | Add the arm beside the Hornet's (survey W3) |
| 15 | app/war.rs:281 | The war step's cost is pushed to a list every frame for the whole session | Only with `--shot`, or a ring of the last few thousand |
| 16 | app/hotas.rs:301-304 | Every poll clones every device (name, axes, buttons) and builds a list of name strings to see whether anything changed | Compare a generation counter the reader thread bumps; borrow the pads |
| 17 | app/drive.rs:886; app/jet.rs:430; app/tomcat.rs:514 | Every held key is turned into a `String` every frame | A static name per key code |
| 18 | app/model.rs:52-63 | A part with a range is shown or hidden at the exact distance: no fade, no margin, so it flickers at a band's edge | The engine's visibility range with a fade, as app/nature.rs uses (K4) |
| 19 | app/warland.rs:155-159 | A structure kind (and each side's paint of it) is built and baked in the frame it is first seen | Build every pair at `init`, or on a worker (M3) |
| 20 | app/tomcat.rs:200-209 | The first F7 builds the Tomcat (half a second) even when the hand-over is then refused, for instance in flight | Build only when the hand-over will be allowed; better, on a worker at start (M3) |
| 21 | app/warair.rs:50-51; app/warground.rs:26-29; app/people.rs:285 | Beyond 1,200 m a unit keeps its last pose, beyond 250 m a man does: through the tank's 8x sight or binoculars a rotor stands still and a soldier slides | Divide the distance by the view's magnification before the test |
| 22 | app/warair.rs:313, 375; app/warground.rs:170, 194; app/warland.rs:149; app/warships.rs:203 | The "seen this frame" lists are vectors searched once per unit | A set, or a frame stamp on the unit |
| 23 | app/people.rs:48; app/look.rs:306 | `INTERIOR_GIVEN_BACK` is defined twice with the same value | One definition |
| 24 | app/main.rs:691; app/drive.rs:83; app/jet.rs:47 | The field of view is written in three places | One setting (U2) |
| 25 | app/jetworld.rs:47-50 | The carrier's deck height, half width and length are literals copied from ships.js | Take them from the ported model's own table, which X3 will change |
| 26 | app/people.rs:51 | The Marine by the pad stands at written world coordinates | Derive them from the home island's pad |
| 27 | app/sound.rs:90 | A device error is logged and the stream is left dead | Reopen the default device (S5) |
| 28 | app/sound.rs:140 | The start waits up to five seconds on the calling thread for the device to open | Take the result in a later frame; start silent until then |
| 29 | app/sound.rs:177-190, 224-246 | Whichever craft's sound system runs keeps the clock; a new craft (on foot) must remember to | One system that ticks the timers and polls the context, before all the others (S4) |
| 30 | app/warair.rs:19-21 | Every escort wears modex 201 and the AI Tomcat's wings never sweep (the view lacks the angle) | Add the sweep to `AirView`; a number per unit (K10) |

## What this pass did not get to

- **Nothing was seen or heard.** Every judgment about looks, feel and sound here is from code and findings, not
  from a frame or a speaker. The items marked **J** on those subjects want an eye and an ear before they are built.
- **Read by header only in the JS:** the SR-71, the C-130 and the CH-46 beyond their opening comments; the
  RUNAWAY's machines and their AI; the air defence's engagement logic and countermeasures; the tech tree's balance;
  the sea life; the infantry's code in depth (the viewmodel, the medical model, the inventory screens), which is
  another owner's; the WebXR host; the JS shaders.
- **Read by header only in the program:** `look.rs` below its camera set-up, `matlib.rs`, `flora.rs`, `clutter.rs`,
  `nature.rs`, `clouds.rs`, `canvas.rs`, `bake.rs`, `crew.rs`, `people.rs`, `carrier.rs`, `flightline.rs`, the two
  automatic pilots, the bodies of `jetworld.rs`, `tomcatworld.rs` and `hueyworld.rs`, `tanks.rs`'s animation and
  overlay, every `.wgsl` file. The small things above come from `main.rs`, `drive.rs`, `huey.rs`, `jet.rs`,
  `tomcat.rs`, `war.rs`, `warland.rs`, `warships.rs`, `sound.rs`, `hotas.rs` and `model.rs`; the unread files
  will have their own.
- **The crates** were not surveyed beyond `ngc-sim`'s public surface and the findings' tables: no judgment here on
  their code.
- **Real-world facts marked U** were not checked (no web requests in this job): the F-14A's and the Midway's
  dimensions to the decimetre, Everon's size, the UH-1H's real start time and its 1980 armament fits, OpenTrack's
  wire format, the engine's volumetric components in 0.19.1.
- **Other players** (the list's last sandbox row): not looked at; nothing in either build to survey.
- **Costs** of the proposals were not measured; each item names the number that would.

