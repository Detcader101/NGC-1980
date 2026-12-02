# Findings: the program's drivable vehicles (ngc/native-appdrive: the M151A2; ngc/native-apparmor: the M35A2, M60A3, M113A2)

## Second pass: the M35A2 and the tanks (ngc/native-apparmor, brief native-briefs/app-armor.md)

### State (rewritten at every commit)
- Done and committed (the brief's steps 1-4): drive.rs holds several vehicles (the M151 and the M35A2 as `WheeledPlay`,
  F2 / F3), tanks.rs is the `ArmorPlay` host (the M60A3 F4, the M113A2 F5: world, input, cameras for every station,
  HUD, models' moving parts, interiors, the sight overlay as lines and text, the main gun's effects), sound.rs
  `armor`; motorpool.rs spawns nothing now; main.rs `--drive m35|m60|m113`. Clippy (Windows target), fmt clean.
- Seen in pictures (evidence/native-app-drive/): armor-01-m60, armor-02-m35, armor-03-m113-driver, armor-04-m60-sight.
- Not verified: F1 - F5 at the keyboard, the mouse, the HOTAS, any sound (picture runs are silent), the commander's
  and loader's stations, the binoculars, the TTS, the M113's ramp / vane / swimming in the program.
- Next: Jay Jay drives them (F3 / F4 / F5 by the pad); then nature.rs felling (`on_fell`), clearView, the crew figures.
- Nothing half-edited.

### Second pass: pictures
| Picture | Run | What it shows | Report |
|---|---|---|---|
| armor-01-m60.png | `--drive m60 --autodrive --frames 1800` | the M60A3 from the chase camera, pivoted east out of the row and driving on through the grass toward the village, on its tracks, its shadow; the HUD's lines (GUNNER, 12 km/h H, 2063 RPM, DIRT, TURRET 359 deg, STAB RUN-UP; SABOT LOADING 25 %, racks 11 / 26 / 24, COAX 5950, .50 180/900); the chase view's ring where the gun is laid with "SABOT LOADING 21 m" | 11.4 s with the engine running, top 12.2 km/h, 9.8 m from its spot; one round at 12.2 s from 11.08 m at -4.12 deg came down on the ground 17 m ahead after 0.01 s; frame 6.7 ms avg, 8.2 p99 (148 fps); simulation 0.119 ms a frame for all four vehicles; start-up 171 ms (the models 128) |
| armor-02-m35.png | `--drive m35 --autodrive --frames 1200` | the M35A2 from the chase camera, turned east out of the row, on its six wheels: the bed with the bows and no cover, the troop seats down, the spare, the bumper stencil "2-504 FA HQ-12", the M2 on its ring over the cab; the HUD's lines (DRIVER, 19 km/h, 3, 1241 RPM, 6x6, GRASS; M2 .50 100 / 100, FUEL 189 L) | 10.5 s with the engine running, top 20.5 km/h, now 19.0 in 3rd, 29.6 m from its spot; frame 8.1 ms avg, 10.0 p99; simulation 0.148 ms a frame |
| armor-03-m113-driver.png | `--drive m113 --autodrive --cockpit --frames 1200` | the M113A2 driver's eye buttoned up (armorplay's camera): the interior's driver's panel with the tachometer drawn live (about 20 x 100 rpm), the OIL and GEN lamps, the controls, and above them the inside of the hull's roof and glacis with a strip of ground under it (the vision blocks' glass hidden from inside, as the JS does); the HUD's lines (11 km/h 1, 2066 RPM, TROOPS 11, RAMP UP, VANE STOWED, PUMPS OFF) | backed 3 s out of the row, then forward east: top 14.4 km/h, now 11.1, 4.2 m from its spot; frame 7.3 ms avg, 9.0 p99 |
| armor-04-m60-sight.png | `--drive m60 --autodrive --cockpit --frames 1800` | the M60A3 gunner's M35E1 day sight (the player took the gunner's seat after 8 s of driving): the eyepiece's black field, the aiming cross with its gap, the 2-mil ticks, the stadia, the read-outs "DAY 8X STAB RUN-UP 47% BS 1200" / "---- SABOT LOAD", the tank hidden; through it the village house the round hit; the HUD over it with the commander's call "MISSED - SHORT, RE-LASE" | one round at 12.2 s at +0.26 deg hit the house (`solid`: "metal") 40 m off after 0.02 s; frame 6.5 ms avg, 8.2 p99 |

The first armor-03 (before the fix) showed the M113 driven into the M60A3's tail (it has no neutral steer and stood
3 m behind it): its `--autodrive` now backs out first. The first armor-04 showed the sight's black field over the
HUD's text: the overlay's nodes now have `GlobalZIndex(-1)`.
- A picture run started right after another one's exit was refused once with exit 3 (win-run.sh saw the previous
  `ngc1980.exe` still shutting down); a 20 s pause between runs avoids it.

### Second pass: what the program does now
- **Start** (`drive::init`): the M151 (slot 0) and the M35 (slot 1, wheeledcraft.js's variant: ring mount, bows, seats
  down) as `WheeledPlay` with their models, markings, driver's places and panels; the M60A3 (slot 2) and the
  M113A2 (slot 3) as `ArmorPlay` on one `ArmorWorld` (tanks.rs `Tanks::new`: main.js's pads r 26 / caves r 20, the
  cave shafts, the zone's trees) parked cold, their models with stencils and decals and their interiors
  (tankinterior.rs, hidden until looked out of). `--drive [m35|m60|m113]` puts the player in that one's driver's
  seat (chase view unless `--cockpit`).
- **Each frame** (`drive::drive`): the crafts' footprints (every vehicle's `bounds()`, the Huey's cabin and boom),
  F1 - F5 (the helicopter landed or the vehicle stopped: `can_exit`; into the new one, then out of the old), the
  controls of the player's vehicle (held keys, key edges, HOTAS, the right-button mouse), every wheeled vehicle
  `update` or `idle` + `after_war` + `render_tick`, every tank `update` or `idle` + `after_war` + `render_tick`
  (the sight picture), the tank's one-shot sounds drained into a list sound.rs plays, the player's camera / FOV /
  HUD, then the tanks' effects into fxdraw.rs's `Fx` (muzzle flash, tracers, impacts, explosions, splashes).
  `drive::animate` and `tanks::animate` pose the models (`tanks::animate`: running gear and tracks, turret, gun,
  recoil, cupola, .50s, hatches, TTS doors, ramp, vane; the interior station the player looks out of with its
  controls, lamps and two gauges a frame); `tanks::overlay` draws the sight picture.
- **Sound** (`sound::armor`): one `ArmorAudio` per tank, built when it is driven, runs or cranks within 350 m, or
  has a one-shot; fed `ArmorIn` as armoraudio.rs's header says; faded out past 350 m; the one-shots played; the
  parked Huey heard while in a tank. `sound::wheeled` now plays whichever wheeled vehicle the player drives.

### Second pass: shared files changed (outside drive.rs and tanks.rs)
- `main.rs`: the usage lines for `--drive [m35|m60|m113]` / `--autodrive`; `mod tanks;`; `Args.vehicle` and its
  default; the argument iterator `.peekable()` and the `--drive` arm taking an optional vehicle name; the
  `motorpool::spawn_motorpool(...)` call removed from `setup`; `tanks::spawn_overlay` in the Startup chain;
  `tanks::animate` and `tanks::overlay` chained after `drive::animate`; `sound::armor` registered.
- `motorpool.rs`: spawns nothing now (all four vehicles are drive.rs's / tanks.rs's): the function, its imports and
  the vehicle list removed; `ROW` / `STEP` and the doc kept.
- `sound.rs`: `wheeled`'s `driving` is any wheeled vehicle (`a.car().is_some()`, was `== Active::M151`); the
  `armoraudio` import; the new `armor` system (added at the end).
- `fxdraw.rs`: `Effects::fx` made `pub` (the tanks' effects are spawned into it; nothing else changed).

### Second pass: departures, faked or missing
- No walking (as for the M151): F1 - F5 hand over at once; Y says so.
- No war, no ships: the tanks' rounds hit only the ground or the sea (`hitTest` finds nothing); nothing hurts the
  vehicles but their own crashes; no LCM-8 / delivery.
- A tree a tank pushes over falls in the armour world only (counted in the report): nature.rs cannot fell yet, so it
  is drawn standing. `GR.clearView` for the tanks' chase camera is not asked (the camera may sit in a wall).
- The footprints are a snapshot at the start of the frame (the JS asks them live). A wheeled vehicle does not
  collide with the tanks (motorpool.js `vehiclesNear` lists only the wheeled ones: as the JS).
- The mouse looks / lays only while the right button is held (the JS captures the pointer).
- Not drawn: the stations' clickable controls and hover frame (armorstations.js; keys only), the crew figures in
  the hatches and in the seats, the tanks' damage effects, exhaust, dust and wake, the scorched colours, the TTS's
  thermal picture (the TTS shows the day picture with its read-outs), the screen shake.
- The sight picture is lines and text (`tanks::overlay`): the eyepiece (a black field round a circle), the aiming
  cross with its gap, the 2-mil ticks, the stadia, the top and bottom read-outs (armorsight.rs `status`, `cooling`,
  `readout`); the binoculars' two eyepieces and a mil scale; in the chase view a ring where the gun is laid and
  its label. Not the JS's canvas drawing (its colours and fonts).
- The interiors' redrawn faces are given to all three spawned pieces of a tank's interior (each makes its own
  copy of the picture: a little more work than needed while the player is inside).
- The M113A2 driver's buttoned-up view (armor-03) shows mostly the inside of the roof and glacis: it is where
  armorplay's camera puts the eye, but it was not compared with the JS's picture. The `--autodrive` steering (a
  pivot or a turn east, the M113 backing out first, the M60A3's gunner firing after 8 s) is this program's check,
  not the JS's (the JS's AI driver, `order`, is not used).


## First pass: the M151A2 (ngc/native-appdrive, brief native-briefs/app-drive.md)

### State at the end of the first pass
- Done and committed (the brief's steps 1-7): `native/app/ngc-app/src/drive.rs` (new): the M151 as a `WheeledPlay`
  on the program's world (host, F2 / F1, keys / HOTAS / mouse, camera, HUD, model with wheels, the cab interior
  and markings, `--drive`, `--autodrive`, the report's line); sound.rs `wheeled`; the shared-file lines below.
  Clippy (Windows target) and fmt clean.
- Seen in pictures (evidence/native-app-drive/): drive-01-chase, drive-02-seat, drive-03-huey (see "Pictures").
- Not verified: F2 / F1 at the keyboard, the mouse look, the HOTAS driving, the sound (picture runs are silent).
- Next: Jay Jay drives it (F2 by the pad); then the M35 (a second `WheeledPlay`), the tanks through `ArmorPlay`.
- Nothing half-edited. `tools/win-run.sh` / `win-idle.sh` are 100644 in git: chmod +x locally to run them.

## Pictures
| Picture | Run | What it shows | Report |
|---|---|---|---|
| drive-01-chase.png | `--drive --autodrive --frames 900` | the jeep from the chase camera driving off north through the grass, on its wheels, its shadow, the M60, the spare; the HUD's lines | 26.6 km/h, gear 2, 24.7 m in 7.8 s (7.4 s at full throttle); frame 6.6 ms avg, 7.5 p99; simulation 0.076 ms a frame; start-up 52 ms |
| drive-02-seat.png | the same with `--cockpit` | the driver's eye: gloved hands on the wheel, the star on the hood, the panel's gauges, the windscreen frame | 25.4 km/h, gear 2, 23.0 m; frame 8.0 ms avg, 13.8 p99 (the panel's redraw on the main thread is the likely cause, not measured) |
| drive-03-huey.png | `--autofly` | no regression: the Huey lifts off as before with the jeep parked (idle, 0.015 ms a frame) | huey 33.6 m AGL after 6.5 s; frame 7.5 ms |

The HUD's font has no `·` or `°`: they are shown as `|` and ` C` (seen as boxes in the first picture, fixed).
Headless (a scratch program on the same host code, Linux): the jeep held at full throttle goes off HOME's north
cliff after ~20 s into the sea and rolls over ("ROLLED OVER", "TOO DEEP"), as the JS would.

## What the program does now
- **Start:** `drive::init` (Startup, after `setup`, before `clutter::init`): builds the M151's model
  (`build_m151_mesh`), its world (the zone's pieces again for `ngc_world::solid` and `WorldObstacles`; the zone's
  trees for the ground host), the play struct, and parks it at the motor pool's slot 0 (motorpool.rs no longer
  spawns the M151). With `--drive` / `--autodrive` the player starts in it (`Active::M151`).
- **Each frame:** `drive::drive` (F1 / F2; keys, HOTAS, mouse; `update` or `idle`, `after_war`, `render_tick`;
  camera; HUD), `drive::animate` (model pose and wheels), `sound::wheeled` (the jeep's voice and the parked Huey).
- The helicopter's `fly`, `follow`, `hud` and its sound run only while `Active::Huey` (main.rs run conditions);
  `huey::animate` always runs (the parked Huey is drawn), and entering the jeep sets the Huey's view to chase so
  its outer shell shows (restored on F1).

## Shared files changed (outside drive.rs)
- `native/app/ngc-app/Cargo.toml`: `ngc-ground.workspace = true` (the app had no direct dependency on the crate;
  the workspace already declares it). `native/Cargo.lock` gains that one line.
- `main.rs`: two usage lines; `mod drive;`; `Args.drive` / `autodrive` and their parsing; `--drive` implies the
  helicopter's world (`fly`); `drive::init` in the Startup chain; the Huey's systems gated on `drive::in_huey`;
  `drive::drive` / `animate` and `sound::wheeled` added; `bench` appends `drive::summary`.
- `motorpool.rs`: the M151 left out (slot 0 is drive.rs's), `ROW` / `STEP` made `pub`, the doc line.
- `sound.rs`: the `wheeled` system and its imports (added; `huey` untouched).

## Departures and what is faked or missing
- No walking: F2 / F1 hand over at once (main.js walks the Marine); Y says so.
- No war, no ships: `units` empty, no carrier, `deckY` -1e9, `shipNear` false. The gun's rounds are counted, hit
  only the ground, and are not drawn. No damage from anything but the vehicle's own crashes.
- The other three parked vehicles and the Huey are footprints (`crafts.bounds`); the tanks' boxes are from their
  published hull sizes, not from their specs.
- The model's pose is on the engine's root entity, so the suspension arms' JS defect (lookAt of a model-frame
  point, findings/native-models-ground.md) does not show.
- Not drawn: the driver's figure and legs (cabin.js), dust, exhaust, the lamps' sprites, the wipers, the far LOD.
