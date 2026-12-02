# Findings: ngc/native-apptomcat (the F-14A flyable off the ALBATROSS in the native program; brief native-briefs/app-tomcat.md)

### State (rewritten at every commit)
- Done and committed: `src/tomcatworld.rs` (engine-free: the TOMCAT craft's world over jetworld.rs's standing `Deck`,
  `TomcatHost`, the HUD's lines), `src/tomcatauto.rs` (the `--autotomcat` / `--tomcatland` checks' pilot, flying
  through the game's own flight director), `src/tomcat.rs` (models, keys, HOTAS, both seats, cameras, both cockpits,
  HUD, sound inputs, effects, report), F7 in drive.rs, `sound::tomcat`, `--tomcat` / `--autotomcat` / `--tomcatland` /
  `--rio`; jetworld.rs's `cat_busy`. The brief's steps 1-6 written; clippy (Windows target) and fmt clean.
- Proven headless (scratch test, below) and seen in pictures (table below): the launch, the climbing turn with the
  wings swept to 62 deg, the trap from 1.5 km, both cockpits on the cat.
- Frame time: +0.16 ms with the HORNET flown (alternated pairs, below); 6.25 ms flying her from the chase camera.
- Next: Jay Jay flies her (F7 by the pad, then the stick; [ ] for the RIO's seat); then, if the 0.2 ms matters, spawn
  her models only when she is first taken. Nothing half-edited.

## Pictures (evidence/native-app-tomcat/)
| Picture | Run | What it shows | Report |
|---|---|---|---|
| tomcat-01-autotomcat.png | `--autotomcat --frames 900` | the chase view 3.6 s after the stroke: the F-14A from astern climbing off the bow, gear coming up ("GEAR ~"), wings at 20 deg, the TF30s' burner cans lit; HUD lines (IAS 165 kt, SWEEP 20 deg AUTO, FLAPS DN) | the shot at 6.82 s, the stroke 2.16 s, 40.5 m/s at the bow (157 kt EAS), lowest 10.3 m (no sink below the deck run); the TOMCAT's simulation 0.024 ms a frame |
| tomcat-02-seat.png | `--tomcat --cockpit --frames 600` | the pilot's seat on cat 1: the canopy bow, the HUD on its combiner ("CAT - MIL TO LAUNCH", T.O.), the VDI, HSD, the steam gauges, fuel totaliser 16190 / BINGO 3000, L / R FIRE lights, WHEELS / MASTER CAUTION, the deck and its crew ahead | hint "HOOKED UP ON CAT 1  -  THROTTLES TO MIL (80%+) OR ZONE 5 AFTERBURNER"; 11.3 ms a frame avg (median 9.3: both cockpits' faces redrawn on the main thread) |
| tomcat-03-swept.png | `--autotomcat --frames 7000` | the chase view in the climbing left turn in zone 5: wings swept back (62 deg), both burners lit, 30 deg of bank over the islands | at 41 s: 300 m, 593 kt EAS, M0.92, sweep 20 -> 61.6 deg (past 40 deg at 33.7 s); 5.61 ms a frame avg |
| tomcat-04-land.png | `--tomcatland --frames 7000` | the chase view after the trap: the F-14A stopped on the angled deck, hook down, wings forward, flaps down, the island ("44") and the deck crew; hint "8: BACK TO THE CATAPULT  \|  Y: BACK TO THE UH-1H  \|  REFUELLING / REARMING" | from 1.5 km: touchdown at 41.50 s (125 kt EAS, 19.8 units, sink 2.0 m/s, on the centreline), TRAPPED at 41.74 s, **wire 1** at 31.8 m/s; wire free 43.78 s; serviced ("FUELLED AND ARMED"); 6.86 ms a frame |
| tomcat-05-rio.png | `--tomcat --rio --cockpit --head 25,0 --frames 600` | the RIO's seat looking down: the TID, the DDD, the armament panel (SW lit), the ECM display, the pilot's seat and its yellow handles ahead | HUD line "... RIO [KEYBOARD]", "RIO  -  AWG-9: B / Q / E HOOK, L LOCK, R LAUNCH ..."; 8.45 ms a frame |

Pictures 01, 03 and 04 were taken before two fixes of the seat view (the crew meshes hidden from inside: they hid
both panels; main.js's 70 / 62 deg fields of view, 60 before): the outside views differ by the chase camera's 2 deg.
The headless runs and the program's give the same numbers (the stroke, the wire, the sweep), to the hundredth.

## Scratch test (headless, Linux)
A scratch crate in the session's scratchpad (`apptomcat/scratch/`) includes `src/jetworld.rs`, `src/tomcatworld.rs` and
`src/tomcatauto.rs` as they are (`#[path]`), path dependencies on ngc-air, ngc-core, ngc-war, ngc-world,
ngc-models-air, ngc-models-naval; it builds the ALBATROSS as carrier.rs does (the nav's nearest water to
`fleet_start(1)`: x -1140, z 2220, heading -90 deg; the baked Hornet and the Tomcat on her lifts) on the real
`SimZone::new()`, draws the F-14's model each frame for `wingTipWorld` and steps `TomcatHost` at 1/60 s:
- **F7 (command launch)**: "TOMCAT ON CAT 1  -  THROTTLES TO MIL (OR ZONE 5) FOR THE SHOT"; fleet stores 250 -> 150;
  16,200 lb of fuel; `can_exit` on the cat ''; on cat 1 at x -1134.0, y 10.38 (deck 8 + H0 2.38), z 2217.5.
- **The launch on the keys** (Shift held to 0.82): RPM 68 -> 99 % in 6 s, the shot (`catshot`) at 6.85 s, the stroke
  2.17 s, `catend` at 9.02 s with the shuttle at 40.5 m/s (157 kt EAS on the HUD; the game's EAS reads about twice
  the world speed, as for the HORNET); never below the deck run (lowest 10.30 m); "AIRBORNE  -  GEAR UP (G), FLAPS UP
  (L), THE CADC FLIES THE WINGS"; gear up at 2 s, flaps up at 4 s, from 8 s zone 5 and 30 deg left bank: at 45 s
  340 m, 608 kt, M0.95, the CADC's sweep 20 -> 64 deg (past 40 deg at 34.1 s, M0.77).
- **The approach from 1.5 km astern** (ICLS glide slope, 42 m/s world, the hook as a key press, the throttles on 15
  units, the stick through the game's flight director `fd.pitch_for`): touchdown at 41.5 s (125 kt EAS, 19.8 units,
  sink 2.0 m/s, on the centreline), "TRAPPED  -  1 WIRE" at 31.8 m/s; "CLEAR OF THE WIRE"; the deck crew's "FUELLED
  AND ARMED  -  8: CAT  ·  Y: CLIMB OUT". (A first pilot of the program's own, an attitude loop, porpoised: a 4 wire
  once, a ramp strike once. The FD's g loop flies a steady pass.)
- **Y on deck**: parked (`park.on`, `park.cat` false), after 10 s RPM 0, EGT 283 and cooling, the canopy open; F7
  again: in her (`startSet`, the deck crew cranks her: light-off at 3.4 s); 8: "SPOTTED ON CAT 1  -  MIL POWER FOR THE
  SHOT".
- **Cat 1 is one catapult** (main.js `catBusy`): a HORNET left on the cat refuses the TOMCAT ("CAT 1 IS BUSY  -  THE
  HORNET IS ON IT (SWITCH TO IT AND LAUNCH, OR STAND IT DOWN)"); cat 1 free, she is spotted; the HORNET's world then
  reads the same line for her.
- **Compressor stalls** (3,000 ft, 250 kt, full aft stick, throttles 0.85): both TF30s stall at 28 units ("LEFT ENGINE
  COMPRESSOR STALL  -  THROTTLES IDLE, NOSE DOWN"), the hint "L STALL  -  THROTTLES TO IDLE, NOSE DOWN BELOW 15 UNITS,
  THEN POWER UP SLOWLY"; held there, both flame out after 7 s ("RIGHT ENGINE FLAMED OUT (STALL)  -  AIRSTART ..."),
  the hint the airstart's; held further, ditched.
- **A departure** (10,000 ft, 180 kt, idle, full aft stick and full left rudder): both engines stall, then post-stall
  gyrations (the angle of attack past 90 deg, bank swinging +-100 deg, the nose rising and falling 60 deg) for 30 s
  with 1,200 m lost; no steady flat spin (yaw rate -0.19 rad/s at the end): tomcatfm.js has no spin mode of its own.
- **Ramp strike** (60 m astern, the wheels 0.5 m under the deck's edge): CRASHED at x -1210.6 (the round-down),
  "TOMCAT AND CREW LOST", 3 s later `toHeli` ("HELICOPTER ON THE ALBATROSS").
- **Ejection** (Backspace held at 1,000 ft): "EJECT  EJECT  EJECT" at 0.9 s, both seats down in the water at 65 s
  ("IN THE WATER  -  RESCUE HELICOPTER INBOUND FOR BOTH OF YOU"), 4 s later "CREW RESCUED  -  THE TOMCAT IS LOST",
  0.5 s later `toHeli`.

## What the world answers "none" to (tomcatworld.rs)
The war (no units for the AWG-9 or the ALR-45, no rounds: the gun's bursts, the missiles, the flares and chaff are
counted), deck operations (no `deckSpot`: she attaches to cat 1 herself; no `deckCancel`), the carrier's helm
(`turnIntoClear` asked, nothing turns), the helicopter on her deck (`heliOnDeck` false), the advisor, the commander's
losses (counted), the HOTAS toggle (J), the selected island, the score (counted). `ctx.catFouled` is not passed to the
craft by main.js either (always false there too).

## What the TOMCAT asked of the shared world (jetworld.rs)
- `State::cat_busy` and `JetCraftWorld::cat_busy` for the HORNET (main.js gives both jets `catBusy`): the program
  writes the TOMCAT's line into it. The TOMCAT's world is its own file over the same `Deck` (`Deck` is used, not
  changed).

## Shared files changed (outside tomcat.rs, tomcatworld.rs, tomcatauto.rs)
- `main.rs`: six usage lines; `mod tomcat; mod tomcatauto; mod tomcatworld;`; `Args.tomcat` / `autotomcat` /
  `tomcatland` / `rio` (fields, defaults, four parse arms: the checks and `--rio` set `tomcat`); `--tomcat` implies the
  helicopter's world (`fly`); `tomcat::init` in the Startup chain after `jet::init`; the jets' chain is now
  `(tomcat::fly, tomcat::animate, jet::fly, jet::animate)` (so everything ordered after `jet::fly` is after the
  Tomcat's camera too); the sound entry is `(sound::jet, sound::tomcat).chain()`; `bench`'s jet parameter became a
  tuple `(jet, tomcat)` (the system was at Bevy's 16 parameters) and appends `tomcat::summary`.
- `drive.rs`: `Active::Tomcat` (variant, name "F-14A", `KEYS` F7: the array is 7 long); `drive` takes
  `Option<NonSendMut<TomcatGame>>`; beside each of the HORNET's hand-over lines the TOMCAT's (Y / the end of a loss
  back to the Huey, `can_exit`, the refusal on her HUD, `take`, `leave`); the HOTAS not polled by drive.rs in her
  (`matches!`); "F2 - F7" and "F7 F-14A" in two strings.
- `sound.rs`: the `tomcat` system (added at the end): tomcatsound.js's voice (`ngc_audio::tomcatsound`) in a `Local`.
- `jetworld.rs`: `State::cat_busy` (field and its init) and `JetCraftWorld::cat_busy` for the HORNET.

## Departures and notes
- **Walking is not ported** (as for the HORNET): F7 hands over at once; Y on her deck is "back to the UH-1H" (the
  hint says so; the game's own lines "Y: CLIMB OUT" in `wirefree` / the service call are the layer's, kept). After a
  loss the player is back in the UH-1H where it was left ("BACK IN THE UH-1H  -  F7: A NEW TOMCAT ON CAT 1").
- F7 with a Tomcat parked on deck takes that one (`crafts.control('tomcat', 0, 'command')`); F7 / 8 in her is the
  game's 8 (back to the cat when stopped on deck); [ / ] change seats (main.js `cycleSeat`: two seats, either key).
- **Cat 1 for both jets**: `tomcat::fly` writes main.js `catBusy` for both worlds each frame (the HORNET's line into
  hers, hers into the HORNET's). The JS asks it only for a command launch; a jet that respots herself (5 / 8 when
  stopped on deck) is not asked, in the JS as here. The two jets do not collide on deck (neither world has the other's
  `bounds`; the JS's crafts' bounds go to the war's ground, which the program does not have).
- The checks fly through tomcatplay.js's test hook (`P.autopilot`), with the game's own flight director (fd.js
  `pitchFor` / `rollFor`: the AI pilot's) as their hands; the throttle keys (the launch), G, L, H are key presses.
- The camera: main.js's fields of view (70 deg in the seat, 62 chasing); the shake's and the buffet's dice are a
  seeded generator of the program's. The cockpit clocks show UTC (no time zone read).
- The parked / wingman Tomcat is heard by distance (renderParked); the seeker tone and the gun are sfx's single
  voices shared with the HORNET: `sound::tomcat` runs after `sound::jet` and sets them only while she is flown.
- Sounds not played: the cockpit's clicks (keys only, no switches clicked), the wet start's `bang(0.5)`, the seats'
  `boom(0.4)` as each leaves (the ejection's own `boom(0.6)` is played).
- `--tomcat` with `--jet`: the HORNET is on cat 1 first, so the TOMCAT is refused (catBusy), as the JS would.
- The HORNET's `--jet` start takes her tanks from the fleet's stores in jet.rs's world but not the helicopter's
  (`fly` copies the helicopter's in next frame: her report says 250); tomcat.rs writes them back at its start.

## The weapons (step 6)
Counted in the world's `Tally` (the gun's bursts, the Sidewinders / Sparrows / Phoenixes, flares, chaff); the gun's
bursts are drawn as tracers through fxdraw's additive particles (the HORNET's way). The layer's own effects (the cat's
steam, the touchdown dust, the glove and tip vapour off the model's swept tips, the TF30s' smoke and a stalled
engine's belches, the shock cone, damage smoke, the wreck) go through fxdraw.rs as the HORNET's do (`apply_fx`, a
copy of jet.rs's private one). No war: the AWG-9 and the ALR-45 see nothing.

## Not verified (needs a person at the PC)
- F7 from the landed Huey or a stopped vehicle at the keyboard, Y back, F6 / F1 - F5 from her deck (the pictures start
  in her with `--tomcat`: the same `take`, without drive.rs's hand-over around it); the hand-over ran only headless.
- Flying her with the keyboard, the stick, throttle, pedals and toe brakes; the HOTAS's sweep, view and weapon buttons;
  [ ] at the keys (the RIO's seat is seen only through `--rio`); V; 8 / F7 back to the cat.
- Any sound (picture runs are silent): tomcatsound.js's TF30s, the start cart, the stall's bang, the chime, the cat
  shot, the trap, the seeker tone and the gun; the parked jet heard by distance.
- A trap flown by hand, a bolter, a ramp strike, a compressor stall, the ejection and the loss's way back (headless
  only); the vapour off the tips and the gun's tracers on screen.

## Frame time (from moving cameras; alternated pairs, back to back, the same PC)
`--jet --autojet --frames 2600` (the HORNET's launch and climbing turn: the F-14's models are built and hidden, her
systems run) on this branch against the same on `ngc/native` 6534cbba (this branch's parent, built the same way),
alternated:

| round | base (6534cbba) avg / median ms | this branch avg / median ms |
|---|---|---|
| 1 | 5.393 / 5.358 | 5.590 / 5.491 |
| 2 | 5.950 / 6.003 | 5.984 / 5.720 |
| 3 | 5.729 / 5.713 | 5.964 / 5.946 |
| 4 (after `fly` returns early with none out) | 5.950 / 5.661 | 10.282 / 5.834 (p99 17: something else ran) |
| 5 | 5.423 / 5.369 | 5.685 / 5.669 |

Rounds 1-3: 5.69 ms against 5.85 ms on average (+0.16 ms, +3 %); rounds 4-5 by medians +0.17 and +0.30 ms. The
TOMCAT's simulation is 0.024 ms a frame when flown and nothing when none is out, so the rest is most likely the hidden
model's and both cockpits' entities (several thousand, hidden but still in the engine's transform and visibility
passes). Not chased further: spawning her models only when she is first taken (and despawning on a loss) is the next
step if the 0.2 ms matters.

Flown: `--tomcat --autotomcat --frames 2600` (moving chase camera, launch and climbing turn) 6.25 ms avg (median 6.22,
p99 7.14); the climbing turn at M0.9 with the wings swept (`--frames 7000`) 5.61 ms; the seat on the cat 11.3 ms avg
(median 9.3: both cockpits' canvases redrawn on the main thread at up to 60 Hz, as the HORNET's 8.5 ms seat).
