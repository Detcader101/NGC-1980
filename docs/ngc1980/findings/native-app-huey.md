# Findings: ngc/native-apphuey (the UH-1H flown by the game's own layer in the native program; brief native-briefs/app-huey.md)

### State (rewritten at every commit)
- Done and committed: `src/hueyworld.rs` (new: the program's `HueyWorld` and `HueyHost`, engine-free) and `src/huey.rs`
  (`fly` / `animate` / `hud` / `summary` on `HueyGame`; `spawn_body` untouched): the brief's steps 1-4 and 5 (door gun
  counted, not drawn). `--cold`, `--autostart`. Shared-file lines listed below. Clippy (Windows target) and fmt clean.
- Proven headless (scratch test, below): hot start, cold quick start, lift-off, hover, weapons, landing on the pad
  with servicing, hard landing, crash and the new crew; the game's climb against the old hand loop.
- Step 6 written and committed (clicking a cockpit switch: `pickSwitch` / `operateSwitch` from the cursor; the hover
  marker and "<label>  -  CLICK"); not in any picture (the cursor is wherever the user leaves it).
- Seen in pictures: huey-03-autostart.png, huey-01-autofly.png (below). huey-02-cold-dark (`--cold --cockpit
  --autofly`; `--shot` without `--autofly` is the terrain measurement) was refused (exit 3: ngc1980.exe running, the
  user in the game): not taken. The HUD's key line was shortened after 01 (it wrapped); not rebuilt since.
- Next: the cold-and-dark cockpit picture when the PC is free; Jay Jay flies it with the stick (see "Not verified").
- Nothing half-edited. The scratch test lives outside the repository (described under "Scratch test").

## Pictures (evidence/native-app-huey/)
| Picture | Run | What it shows | Report |
|---|---|---|---|
| huey-01-autofly.png | `--autofly --frames 1000` (built from b81f677e) | the chase view, 29 m over HOME ISLAND's pad, climbing: the rotor disc, the HUD's game lines (NR 95 %, TQ 71, N1 101 %, AGL 29 m, ASSIST [KEYBOARD], OVERTORQUE) | ready on the pad at 3.4 s (the hot roll-on); 9.5 s: AGL 28.8 m, VS +2,109 fpm; fuel 98 %; **7.54 ms a frame** avg, p99 9.1 (the old loop's picture was 7.5 ms: no cost) |
| huey-03-autostart.png | `--cold --autostart --cockpit --frames 4200` (built from 5cd23a87) | from the pilot's seat 190 m over HOME ISLAND after a cold start: the HUD's `hueyLine` (NR 96 %, TQ 71 PSI, N1 101 %, EGT 685 C, VS 2400 fpm, ASSIST [KEYBOARD], OVERTORQUE) and `hueyHint` ("OVERTORQUE  -  50 PSI IS THE LIMIT": the `--autofly` collective of 0.72 is past the limit, as it always was); the panel with MASTER CAUTION lit (the start's cautions, not reset), the gauges live | I at 0.5 s, ready at 19.4 s: **the start took 18.9 s** (the scratch test's figure); at 38.9 s N1 101.5 %, rotor 95.9 %, fuel 91.3 %; **8.73 ms a frame** avg, p99 11.1 (cockpit view, 4,200 frames) |

## What the program does now
- **Start** (`huey::init`, Startup, right after `setup`): `HueyHost::new` builds `HueyGame::new(HeliDamage::new(rnd),
  sight = true)` on a seeded mulberry32 shared by the damage model and the world's `random()`, then main.js `toHeli`'s
  reset (`G.fuel = 100`, `D.reset()`, rockets, bombs, `cmH.reset()`, `resetZarch(true)`): on HOME ISLAND's pad, hot at
  flight idle with the throttle rolling on (`--cold`: cold and dark, main.js `?cold`). The host is a non-send resource
  (the damage model's dice are an `Rc`); `Flight` stays the resource the rest of the program reads, now a copy of the
  game's state made after each frame.
- **Each frame** (`huey::fly`, while the player is in the Huey): the keys between frames as main.js's keydown handler
  (H `doSwitch('sas')`, backtick `'sight'`, I `'engine'`, O `'fire'`, U `'hyd'`, L `'radio'`, N `'light'`,
  Insert / Semicolon and Delete / Quote the M130's flares and chaff), V and Backspace the program's own (view; a new
  Huey on the pad); then `HueyInput` (heli.js's keys as before, Home, PgUp, PgDn, G, B, F / X fire, the helm's keys,
  `hotas.poll()` with `hw = !--autofly` as before) and `update_heli(dt, piloted = true)`; then what the game asked:
  messages to the HUD, sounds to sound.rs, the switches' presses to the cockpit, the wreck's explosion and the rockets'
  flash into fxdraw.rs's `Fx`; then the copy (`sim`, `heliLook`, `heliPanel`, `hueyLine`, `hueyHint() || padHint()`).
- **Views:** the exterior model animates from `heli_look()` (rockets left, landing light, door gun's aim and firing,
  tail lost, rotor health now as well); the cockpit is fed `heli_panel()` by the mapping in findings/native-air.md
  (gauges, the caution panel, the switches, the sticks after the servos, the M130's counters, the sight's state copied
  into the model's); the HUD shows `hueyLine` and the hint in place of the hand-made lines.
- **Sound** (`sound::huey`): the game's cues (switch click, refuel, hit, boom, the door gun's shot, blips, the engine
  tone at a loss) and `sfx.huey(..)` with the game's `hueySound(true)` inputs; the low-rpm horn is now heli.js's
  (`S.horn`: power and the LOW RPM AUDIO switch).

## Clicking a switch (step 6)
- `huey::animate`, from the seat: the cursor's ray (the engine's `viewport_to_world` from the camera as `follow` left it)
  turned into the helicopter's frame (the cockpit model's world), `ngc_models_air::raycast::intersect_objects` against
  the cockpit's hit boxes, then main.js's rule (`hueygame::pick_switch`: the Huey's cockpit shown, the nearest hit
  within 2.5 m). The id goes to `heliPanel(hover)` (the cockpit model draws its yellow hover frame) and the HUD's hint
  line shows `labelOf(id)  -  CLICK` as main.js does; a left click is carried out by the next `fly` as
  `operateSwitch(id)` routed to the Huey (`doSwitch`). The panel's MAIN FUEL is `toggleEngine` in the game (the quick
  start when the engine is stopped), so a start by hand is BAT (and GEN, INV) by click, then I or MAIN FUEL.

## Scratch test (headless, Linux)
A scratch crate in the session's scratchpad includes `src/hueyworld.rs` as it is (`#[path]`) with path dependencies on
ngc-air, ngc-core, ngc-ground, ngc-war, ngc-world, and drives `HueyHost` at 1/60 s on the real `SimZone::new()`:
- **Hot start** (the default): ready to lift (running, throttle open, roll-on done, NR >= 95 %) at 3.4 s; NR 100 %,
  N1 79 %, TQ 11 psi on the pad at 20 s.
- **Cold and dark, I at 0.5 s** (`--cold --autostart`): bat / gen / inv / engine off, 0 V, N1 0 at the start;
  "ENGINE START  -  STARTER ENGAGED"; light-off at 6.3 s; ready at 19.45 s (the start takes 18.9 s): NR 95 %,
  N1 93 %, EGT 617 C, 28 V, 35 A, AC on, engine oil 89 psi, transmission oil 55 psi, no caution lit, MASTER CAUTION on.
- **Lift-off, hover at 15 m, landing on the pad, servicing**: the `--autofly` ramp, then a vertical-speed hold of the
  test's own on the collective; the hover hold kept her within 4.0 m of the pad's centre; the door gun 1 s (7 rounds,
  0.14 s apart), two rocket presses (2), a flare press; touchdown 2.8 m from the centre ("land"); serviced at once
  (HOME ISLAND): fuel 89.2 % -> 100 %, rockets rearmed, the M130 refilled, "REPAIRS COMPLETE" (the hover's mast bump
  had hit the rotor); with the engine running servicing never ends (main.js: a running engine burns while serviced),
  and the cut (I) brings "HOME ISLAND  -  FUELLED AND ARMED". The test's collective hold was rough enough to give a
  "MAST BUMPING" (low g) and the low-rpm horn in the climb: the game's rules at work, not a program fault.
- **The game against the old hand loop** (the same keys and collective, from the same state when ready, 30 s of climb
  with stick and pedal inputs): 0.03 m apart at 5 s, 5.5 m at 30 s; the whole difference is the fuel the game burns
  (3,697 -> 3,620 kg; the old loop never burned any: 3,706 kg). The input layer and the flight model are the same.
- **Hard landing** (dropped in at 6 m/s): "HARD LANDING  -  SKIDS AND GEARBOX DAMAGED", skids 0.64, transmission 0.86.
  **Crash** (engine cut at 58 m, collective held down, no flare): "CRASHED", the explosion asked for, after the crew's
  2.4 s "NEW CREW  -  A NEW HUEY ON THE HOME PAD", hot on the pad again, the fleet's stores kept.

## Shared files changed (outside huey.rs and hueyworld.rs)
- `main.rs`: two usage lines (`--cold`, `--autostart`); `mod hueyworld;`; `Args.cold` / `autostart` (fields, their
  defaults, two parse arms: `--autostart` sets `autofly` too); `huey::init` in the Startup chain after `setup` (the
  chain is now written one system per line).
- `sound.rs`: the `huey` system rewritten (the game's cues and inputs); one import line at the top
  (`ngc_air::hueygame::Sfx as HSfx`).
- `fxdraw.rs`: `Effects::fx` made `pub` (the wreck's explosion and the rockets' flash go into the same `Fx`).

## What the world answers "none" to (hueyworld.rs)
The war (no islands for the advisor, no battleship; nothing shoots at her; the door gun's rounds, the rockets and the
bombs are counted, not drawn: fxdraw.rs draws no streaks yet), ships and decks (`carrier_at` false, no surface velocity:
the carrier on screen cannot be landed on), the 2D cave (no holes), the dropship, the helm, the crew's AI (`heliAI`,
`heliHome`), the airlift (sling, winch, troops: mass 0), the rescue, logistics (L says it is not in the program),
`onUnitLost` (counted), the score (counted), the crew's voices, the brass (`has_casing` false: not drawn), the
pointer lock, the big map, the head look. `spawnSpot` is the home pad at the program's heading 0.6 rad (main.js: 0).

## Departures and notes
- **The IAS the program showed was wrong by a factor 1.94**: the old HUD and cockpit divided `HueySim::ias` by
  0.514444, but hueyfm.js's `ias` is already in knots. The game's `heliPanel` passes it as it is; the HUD's line is
  main.js's (the ground speed in knots).
- The flight now burns fuel (the game's tank, FUEL_ACCEL 25: about 6 min in the hover, 10 in the cruise) and gets
  lighter; land on HOME ISLAND's or PELICAN's pad to refuel from the fleet's stores (250 at the start).
- `--autofly` now raises the collective when she is ready on the pad (it used to start at once, before the roll-on
  existed).
- The rotor wash: fxdraw.rs's `step` stays its one caller; when the game did not ask for it (the Huey lost), the copy's
  thrust reads 0.
- While the jeep is driven the Huey is not stepped (as before: drive.rs gates `fly`); main.js would run her `idle`.

## Not verified (needs a person at the PC)
- Flying it with the stick, throttle and pedals: hotas.rs is untouched and the same `HotasState` goes into the same
  `HeliInput::read`; the scratch test shows the game's flight equal to the old loop's but for the fuel the game burns.
  New with the game: HOTAS button 7 FORCE TRIM (off: the stick centres at 3/s with the assist off), 8 LANDING LIGHT,
  11 the starter, the trigger fires the door gun (a shot sound), 3 rockets, 5 bombs.
- Clicking a switch, the hover frame and the "<label>  -  CLICK" line; the sight (backtick) from the seat.
- The sounds (picture runs are silent): the switch clicks, the low-rpm horn from the systems, the door gun.
- A crash, a hard landing and the new crew in the program (seen only in the scratch test), the wreck's explosion on
  screen.
