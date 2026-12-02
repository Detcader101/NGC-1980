# Findings: ngc/native-apphornet (the F/A-18A flyable off the ALBATROSS in the native program; brief native-briefs/app-hornet.md)

### State (rewritten at every commit)
- Done and committed: `src/jetworld.rs` (new, engine-free: the standing carrier `Deck`, the craft's world, `JetHost`),
  `src/jetauto.rs` (new: the `--autojet` / `--autoland` checks' pilot), `src/jet.rs` (new: models, keys, HOTAS,
  cameras, HUD, effects, sound inputs, report), F6 in drive.rs, `sound::jet`, `--jet` / `--autojet` / `--autoland`.
  The brief's steps 1-5 written; clippy (Windows target) and fmt clean.
- Proven headless (scratch test, below): the launch, a climbing left turn, a 3-wire trap from 1.5 km, a bolter, a
  ramp strike, a ditching, an ejection and rescue, Y on deck (park), F6 into the parked jet, 5 back to the cat.
- Seen in pictures (evidence/native-app-hornet/, table below): 01 off the bow, 02 the seat on cat 1, 03 trapped on
  the angled deck after `--autoland`, 04 the climbing left turn. Frame 5.3 - 8.5 ms avg.
- Step 6: the gun's bursts are drawn as tracers (fxdraw's additive particles), the rest counted. Wingman: built by
  ngc-war if she is left flying, which the program never does.
- Next: Jay Jay flies her (F6 by the pad, then the stick); nothing half-edited.

## Pictures (evidence/native-app-hornet/)
| Picture | Run | What it shows | Report |
|---|---|---|---|
| hornet-01-autojet.png | `--autojet --frames 900` | the chase view 1 s after the stroke: the Hornet just off the bow at 10 m, gear down, flaps HALF, burners off at MIL; the HUD's game lines (IAS 185 kt, THR 82 %, RPM 100/100, "AIRBORNE  -  GEAR UP (G), FLAPS AUTO (L)") | the shot at 3.52 s, the stroke 2.08 s, 42.4 m/s at the bow (165 kt EAS), no sink (lowest 9.9 m); **5.50 ms a frame** avg, p99 6.7; the jet's simulation 0.014 ms a frame |
| hornet-02-seat.png | `--jet --cockpit --frames 600` | the seat on cat 1, hooked up: the canopy bow, the HUD (pitch ladder, "CAT --- MIL POWER TO LAUNCH", NAV, ARM GUN 600), the UFC "CAT 1  HOLD", both DDIs (RDR, FCS), the FIRE / MASTER CAUTION / APU FIRE lights, master arm, the deck and its crew ahead | on the cat, engines at idle 68 %, hint "HOOKED UP ON CAT 1  -  THROTTLE TO MIL (80%+) OR AFTERBURNER"; **8.54 ms a frame** avg (median 6.6, p99 13.3: the cockpit's faces redrawn on the main thread) |
| hornet-03-autoland.png | `--autoland --frames 7000` | the chase view after the trap: the Hornet stopped on the angled deck, hook down, flaps FULL, the island ("44"), the deck crew; hint "5: BACK TO THE CATAPULT  \|  Y: BACK TO THE UH-1H  \|  REFUELLING / REARMING" | from 1.5 km: TRAPPED at 38.92 s, **wire 2**, 37.9 m/s at the wire (148 kt EAS, AoA 6.0 deg, sink 2.5 m/s, on the centreline, 1.3 m past the aim point); wire free at 40.64 s; serviced ("FUELLED AND ARMED"); 5.90 ms a frame |
| hornet-04-turn.png | `--autojet --frames 2600` | the chase view in the climbing left turn: 30 deg of bank over the sea west of the ship, gear up, flaps AUTO, the islands | at 15.4 s: 105 m, 305 kt EAS (79 m/s world), +13 m/s, pitch 13 deg, bank -29.8 deg; **5.26 ms a frame** |

The approach in the program caught wire 2 (the headless run wire 3): the frame times differ, so the last metres do.
The HUD's "[touchdown]" after the launch is the flight model's: at the end of the stroke the gear is still on the
deck for a substep (jetplay.js then plays `thump(0.6)`, as here).

## Scratch test (headless, Linux)
A scratch crate in the session's scratchpad (`hornet/`) includes `src/jetworld.rs` and `src/jetauto.rs` as they are
(`#[path]`), path dependencies on ngc-air, ngc-core, ngc-war, ngc-world, ngc-models-air, ngc-models-naval; it builds
the ALBATROSS exactly as carrier.rs does (the nav's nearest water to `fleet_start(1)`, the baked Hornet on her lift,
her parked footprints) on the real `SimZone::new()` and steps `JetHost` at 1/60 s:
- **Her deck**: at x -1140, z 2220, heading -90 deg; lifts at 8 m; 2 aircraft parked; cat 1 at x -1134.0, z 2217.5,
  deckY 8.00 (terrain there -14: open sea); the island block reads 25 m; her lane ahead of the bow is clear past
  700 m (`laneClear` > 320: the cat is never held for her turn).
- **F6 (command launch)**: "HORNET ON CAT 1  -  THROTTLE TO MIL (OR AB) TO LAUNCH"; fleet stores 250 -> 150 (a full
  jet is 100 units); 2,720 kg fuel; `can_exit` on the cat '' (held: she may be left).
- **The launch on the keys** (Shift held to 0.82): MIL reached at 2.0 s, the shot (`catshot`) at 3.55 s after the
  1.6 s at MIL, the stroke 2.07 s, `catend` at 5.62 s with the shuttle at 42.4 m/s; the HUD's IAS then 164.5 kt
  (the game's EAS, `sqrt(2 qbar / RHO_SL)`: the game's air is four times as dense as its world speeds want, so its
  EAS reads twice the world speed: by design, findings/native-air.md's C-130 note); she never sank below the deck
  (lowest 9.92 m, the deck run's height); "AIRBORNE  -  GEAR UP (G), FLAPS AUTO (L)"; gear up from 2 s, flaps AUTO
  (L twice from HALF), 30 deg left bank from 8 s: at 40 s 578 m, 534 kt, M0.85, still climbing.
- **The approach from 1.5 km astern** (on the ICLS glide slope, 38 m/s world, gear / two L / H as key presses, the
  throttles on AoA, the stick on the glide slope and the angled deck's centreline): 3 WIRE, "TRAPPED  -  3 WIRE  -
  OK PASS" at 38.98 s, 38.1 m/s at the wire; stopped; "CLEAR OF THE WIRE" at 40.9 s; with the wheel brakes held,
  the deck crew's service: "FUELLED AND ARMED  -  5: CAT  ·  Y: HELICOPTER". At the first try (70 m/s, a 0.3
  throttle floor) she came in at twice on-speed: trapped on wire 2 with a HARD LANDING.
- **Y on deck** (`can_exit` '' when stopped): parked (plat 1, her spot in the ship frame), engines spooled to 0 and
  the canopy open after 10 s, status PARKED ON DECK; F6 again: in her (the commander's `control`, engines
  starting); 5 in her: "SPOTTED ON CAT 1  -  MIL POWER TO LAUNCH".
- **Left rolling** (not stopped): the JS's way, the wingman takes her ("HORNET: THE DECK CREW HAS HER") and parks her
  ("HORNET RECOVERED ABOARD THE ALBATROSS"): ngc-war's wingman runs in this world. The program never leaves her
  rolling (drive.rs asks `can_exit` first).
- **Bolter** (the hook raised again after the start): touchdown at 39.08 s, no wire, full power: flying away at
  168 m by 55 s. (No "BOLTER" call: jetplay.js arms it only with the hook down.)
- **Ramp strike** (60 m astern, the wheels 0.5 m under the deck's edge): CRASHED at the round-down (x -1210,
  y 8.0: 10 m aft of her stern, the nose into the deck edge), "HORNET AND PILOT LOST", 3 s later `toHeli`
  ("HELICOPTER ON THE ALBATROSS"). Ditching short of the ship: "DITCHED IN THE SEA", the same.
- **Ejection** (Backspace held 1.5 s at 300 m): "EJECT  EJECT  EJECT", the chute down in 61.6 s, "PILOT IN THE WATER
  - RESCUE HELICOPTER INBOUND", 4 s later "PILOT RESCUED  -  THE HORNET IS LOST", 0.5 s later `toHeli`.

## What the world answers "none" to (jetworld.rs)
The war (no units for the radar or the RWR, no projectiles: the gun's bursts, the AIM-9s, the bombs, the flares and
chaff are counted), deck operations (no `deckSpot`: she attaches to cat 1 herself, as the JS does without them; no
`catBusy`, no `deckCancel`, no queue), the carrier's helm (`turnIntoClear` asked, nothing turns; her lane is clear
anyway), the helicopter on her deck (`heliOnDeck` false: the program's Huey cannot land on her), the advisor, the
commander's losses (counted), the HOTAS toggle (J), the Betty's voice (`sfx.betty`: no voice in ngc-audio's Sfx;
the calls are dropped), the selected island (no waypoint), the score (counted), the HI's moving map.

## What a stopped ship changes
- No wind is modelled in the JS at all: the airspeed is the speed through still air. Off a moving ALBATROSS the
  jet leaves the bow at the shuttle's speed plus the ship's (the deck's `surfVel` is added to the stroke); here the
  ship is still, so she leaves at the shuttle's 42.4 m/s alone (164.5 kt EAS on the HUD). It was enough: no sink.
- On the approach the closure is the whole approach speed (38 m/s world here); a ship steaming at v closes v slower.
  The wires and the deck do not move, so the trap is the easier case.
- `GR.carry` carries a parked jet by nothing: she stays exactly where she stopped.

## Shared files changed (outside jet.rs, jetworld.rs, jetauto.rs)
- `main.rs`: four usage lines; `mod jet; mod jetauto; mod jetworld;`; `Args.jet` / `autojet` / `autoland` (fields,
  defaults, three parse arms: the two checks set `jet`); `--jet` implies the helicopter's world (`fly`);
  `jet::init` in the Startup chain after `drive::init`; `(jet::fly, jet::animate)` after `drive::drive`;
  `sound::jet` registered; fxdraw's `step` / `draw` and `clouds::follow` also `.after(jet::fly)`; `bench` reads
  `jet::JetGame` and appends `jet::summary`.
- `drive.rs`: `Active::Jet` (variant, name "F/A-18A", `KEYS` F6); `drive` takes `Option<NonSendMut<JetGame>>`; the
  hand-over: Y in the jet or the end of a loss want the Huey, the jet's `can_exit`, its refusal on its HUD, into her
  with `take`, out of her with `leave`; the HOTAS is not polled by drive.rs while in the jet; two strings name F6.
- `sound.rs`: the `jet` system (added at the end).
- `carrier.rs`: `Carrier::ship()` (a getter of her model: the lifts and parked aircraft the deck reads).

## Departures and notes
- **Walking is not ported**: F6 hands over at once (main.js: land the Huey on the deck, 5); Y on her deck is "back to
  the UH-1H" (the game's Y walks the deck; its own hint words are kept but say "Y: BACK TO THE UH-1H"). After a loss
  main.js's `toHeli` puts a helicopter on the ALBATROSS; here the player is back in the UH-1H where it was left
  ("BACK IN THE UH-1H  -  F6: A NEW HORNET ON CAT 1"), because the program's Huey cannot stand on the deck.
- F6 with a Hornet parked on deck takes that one (main.js's commander: `crafts.control('jet', 0, 'command')`), not a
  new one; F6 / 5 in her is the game's 5 (back to the cat when stopped on deck).
- The checks fly through jetplay.js's own test hook (`P.autopilot`): the stick and throttles they return are what the
  flight model flies; the throttle keys (the launch), G, L and H are the game's key presses.
- Not drawn: the parachute, the blob shadow, the g vignette, the HI's moving map, the cockpit switches by click
  (keys only), the RWR picture (no war). The cockpit's flicker dice are a seeded generator of the program's.
- The jet's flight-model events are read only on frames the layer stepped (a lost jet keeps its last list).
- The Betty (`sfx.betty`) has no voice in ngc-audio's Sfx: the calls are dropped (the JS rate-limits them per call).

## Not verified (needs a person at the PC)
- F6 from the landed Huey or a stopped vehicle at the keyboard, Y back, F1 - F5 from her deck (the pictures start in
  her with `--jet`: the same `take`, without drive.rs's hand-over around it); the hand-over itself ran only headless
  (`take` / `can_exit` / `leave`).
- Flying her with the keyboard, the stick, throttle (HOTAS lever), pedals and toe brakes: hotas.rs's `HotasState`
  goes into `JetInput` unchanged; the HOTAS buttons (gear, flaps, hook, view, eject, fire) are the layer's.
- Any sound (picture runs are silent): the engines, the cat shot, the trap's thump, the gun, the seeker tone.
- A trap flown by hand, a bolter, a ramp strike, the ejection, the loss's way back, the gun's tracers on screen
  (all but the trap seen only headless).
