# Findings: ngc/native-appwar (the war on screen: `native/app/ngc-app`, `--war`)

Brief: `docs/ngc1980/native-briefs/app-war.md` (after `common.md`). Program work, not a port: proven without a GPU
where it can be (a scratch crate stepping `ngc_sim::Sim` with a player in it), then in pictures.

### State (rewritten at every commit)
- **Third pass** (`ngc/native-appwar3` from `ngc/native` 836d3486; brief `native-briefs/app-war3.md`). Head: `git log`.
- Written and committed (5686ea1c, c76ef61f, a33fc4d4, 3a70d5fe; the load panic fixed 74a9fc30; `ngc/native`
  f4cb4b8d merged 29e4d81f; clippy for Windows clean): goals 1 to 7 and 8 in part (see "Third pass").
- **Run and proven** (2026-11-17, build 74a9fc30): `w3-fight` (the war on `WarThread` at a fight, the battle camera
  turned to the shooting, PoseSource in use) and `w3-fail` (goal 1's failed war: the war stood still, the red line,
  the report's line, 900 frames flown on). Numbers under "Third pass: what the runs showed".
- **Written, NOT yet run** (the picture queue was frozen while Jay Jay played; the queued `w3-seed2` was lost with
  its batch): in this order, each `--priority high --frames N` through `win-run.sh`, `NGC_DEST=NGC-1980-native-war`:
  `w3-seed2` (900: `--war 2 --warp 780 --autofly --chase 17,35,11`), `w3-foot` (1500: FIGHT `--foot --autoaim war`),
  `w3-real` (900: `NGC_ROUNDS=real` FIGHT), `w3-close` (900: FIGHT with `--war-cam close`), `w3-deck` (900: `--war 4
  --warp 900 --deck --autofly --chase 15,40,5`); then the pairs: pad / deck / grass without and with `--war 4 --warp
  900`, the fight `NGC_WAR_DRAW=0` against drawn (FIGHT = `--war 7 --warp 960 --cam 640,40,960,545,10,882 --war-cam
  battle`). Goals 3, 4 (the tanks), 5 and 6's deck cut are unproven until then.
- Next: those runs; `ngc/native-sim5`'s `ThreadOptions::fail_at_step` (d402a6dd) replaces `NGC_WAR_FAIL_AT` once merged.
- Do not trip over: the drawing reads `WarHost::snap()` (an `Arc<Snapshot>`) through the `war::Views` trait (Sim's
  iterator names on the snapshot); positions come from `WarHost::{place, man, hull}` (interpolated), never the
  snapshot's raw `pos` for anything that moves. Scratch under the scratchpad's `appwar3/` (`shot.sh`, `pairs.sh`).

### First pass (ngc/native-appwar, merged 038f84c3)
- Branch `ngc/native-appwar` off `ngc/native` ad92b623 (ngc-sim milestone 1). Head: see `git log`.
- Done: **step 1** (349ccdab: the war held and stepped: `src/war.rs`, `--war [seed]`, `--warp s`); **step 2**
  (eb9a44ad: ships, `warmodel.rs` one model many units, `warships.rs`, the moving deck in `jetworld.rs`, the
  ALBATROSS at the war's pose in `carrier.rs`); **step 3** (a4062eee: `warair.rs`, aircraft; the helicopters are
  stand-ins); **step 4** (03613e47: `warland.rs`); **step 5** (9067acf9: `warfire.rs`; fire made, not yet seen in a
  frame); **step 6** (this commit: `warground.rs`, Marines and squad figures as the lite figure; machines not drawn).
  Step 7 in part: the Huey takes the war's hits (`HueyHost::hurt`), the feed's three lines on screen; no sounds.
- In progress: nothing uncommitted. The cost pairs are in "The cost" (one rep; the 320 m view not valid yet).
- Next, in order: a picture with fire on screen; the vehicles' and jet's hurt; the war's sounds (sound.rs); the
  full soldier near the camera; the launch and trap on the moving deck flown (`--autojet --war`, `--autoland --war`).
- ngc-sim: **merged `ngc/native` d21b993b** (ngc-sim milestones 2 to 4) into this branch at the orchestrator's word,
  after step 6 (no conflict). The war is now built as a program's: `headless: false`, `telemetry: false`,
  `strike_wing: true` (the AI Hornets fly from the ALBATROSS; the player's Hornet is not handed to the war:
  `Player::fired` is not filled yet). The pictures and costs of steps 1-6 are of the milestone-1 war.
- Do not trip over: scratch files are under the scratchpad's `appwar/` (the probe crate `appwar/probe`).

## Step 1: the war held and stepped

`--war [seed]` (seed 4 when none is named; without it the program is as it was): `war::init` (Startup, after the
craft) builds `ngc_sim::Sim` and inserts it as a non-send resource (`WarHost`); `war::step` (Update, after the craft
and the camera moved, before carrier.rs and the effects) steps it once a frame:
- **dt**: main.js's own clamp, `Math.min(Math.max(rdt, 1e-3), 0.1)` (main.js line 3090). ngc-sim's doc comment says
  "main.js clamps a frame to 1/20 s": the JS says 0.1.
- **The player** (craft.js `PL`): the Huey: `kind 'air'`, `craft 'heli'`, `HueyHost::z` (place, velocity, landed),
  alive from `Flight::alive`; the F/A-18A: `'air'`, `'jet'`, `JetHost::z`; a vehicle: `'ground'`, its play's id, the
  vehicle's `sim.pos / vel` (wheeled) or `v.fm().pos / vel` (tracked), landed. The free camera: `Player::none()`.
- **The listener** (`Sim::set_ear`): the camera, every frame.
- **The ground**: the program's own zone (`huey::Ground`) is never baked (it answers `exact` everywhere), so the war's
  table (`SimZone::bake`, 5.0 s on one core) is a second copy of the same ground. It is baked on a thread of its own
  from the first line of `main`, while the window, the ground's meshes and the models are built: in the first picture
  the thread had finished before `war::init` asked for it (waited 0 ms). The war's build: 138 ms.
- **`--warp s`**: the war stepped `s` seconds at start at dt 1/60 with the player where he starts (900 s: 54,000
  steps in 18.4 s on the Windows desktop).
- **The report** (`war::summary`): seed, war time, steps, the end if over; the bake / build / warp; the step's cost
  (mean, p99, worst over the run's frames); the player as the war saw him; `check::census`; rounds, missiles,
  Marines, machines; the feed's last six lines.

Picture: `war1-liftoff` (not kept as evidence: nothing of the war is drawn yet; the Huey lifting off the pad, the
report beside it): 905.6 s of war, step mean 0.838 ms, p99 4.02 ms, worst 10.8 ms over 840 frames; frame mean 6.26 ms
(159.7 fps) in the lift-off view. Census at 905 s: the ALBATROSS (holed aft and amidships), 3 Sea Knights, 2 escorts,
5 squads; the RUNAWAY's carrier, battleship, 5 freighters, 11 gunships, a REAPER, a SHAHED, 2 SHRIKEs, 2 transports;
62 Marines and 26 machines on the ground.

### What the probe found (seed 4, a Huey landed on the home pad, 1200 s, Linux release)
- The fighting starts late with milestone 1: the TASK FORCE's escorts at ~720 s, SHRIKEs at 780 s, SHAHEDs at 900 s.
  `--warp 900` is the picture's default. The ALBATROSS sinks at 1083 s and the war is over.
- Step cost over 1200 s: mean 0.362 ms, worst 102.9 ms (one step; milestone 4 of ngc-sim is the step's cost).
- **After `over()`, `Sim::step` does nothing and `Sim::events()` keeps returning the last step's events**: 7,048
  "carrier lost" and 7,065 `Destroyed` in the probe after the end. war.rs reads events only after a step that ran
  (`WarHost::fresh`: `steps()` moved). Request to ngc-sim below.

## Step 2: ships

- **One model, many units** (`src/warmodel.rs`, `Proto`): a kind's model turned into engine meshes and materials once
  (model.rs's own mapping: `mesh_of` with the baked occlusion, `model_material_of`, the multi-material groups, the
  instanced meshes, a THREE.LOD's far levels hidden; people and deck-crew parts left to people.rs / crew.rs), and one
  unit's entities spawned on those handles. A unit is posed by running the kind's animation on the one model with
  that unit's values and copying what changed (local transform, visibility) onto its entities. What a shared model
  cannot do: a material value the animation changes changes for every unit of the kind (not written at all here).
- **The ALBATROSS** is carrier.rs's model: `warships::draw` writes the war's side-1 carrier as
  `jetworld::SHIP_MOTION` (place, heading, heave, pitch, roll and their rates from ngc-naval's `Att`, velocity, turn
  rate, sinking) and `carrier::tick` puts her hull there ('YXZ': pitch, heading, roll; y = `u.p.y` + heave). Her
  deck crew (crew.rs) stands in her model and goes with her.
- **The decks** (`jetworld::Deck`, the Huey's and the jets'): `Deck::refresh` (which huey.rs and jet.rs already call
  every frame) takes her place, heading and motion from `SHIP_MOTION`; `deck_y` is ngc-naval's `ship_point_y` (the
  deck under a point with heave, pitch and roll), `surf_vel` is `Navy::surf_vel` (her velocity, turn rate, and the
  deck's vertical speed there; none 4 s into a sinking for `deck_y`, none from the first frame for `surf_vel`, as
  the JS). Without `--war` the motion is zero and every answer is what it was. **What it changes for the launch and
  the trap**: the jet's park on deck is carried by `PF.carry` from her place and heading (already in jetworld.rs:
  it moves with her now); a launch and a trap are flown relative to a deck moving at her speed (up to ~10 m/s) that
  heaves and pitches with the sea (sea state 4: heave about +-0.3 m, pitch +-0.02 rad); `carrier()`'s `deck_at` is
  still the flat `DECK` (a fn pointer: it cannot see her motion), so the jet's approach aims at a deck 8 m above her
  waterline without the heave. Not yet flown in a picture (`--autojet --war`, `--autoland --war` are the next check).
- **The other hulls** (`src/warships.rs`), each built once: carrier side 2 = KRAKEN, battleship = LEVIATHAN,
  freighter = the container ship (ships.js `buildCarrier(2)`, `buildBattleship`, `buildFreighter`), with their decal
  sheets drawn as the JS draws them. Each frame: the hull at `pose_pos` with 'YXZ' pitch, heading, roll; each gun
  mount laid where its defence unit has it (`GunAim`: brain.js `ud.yaw.rotation.y = D.yaw; ud.pitch.rotation.x =
  D.pitch`) and hidden while dead; the LEVIATHAN's rail turrets turned (`Turret::ry`). In the wars seen the ships'
  `guns` are empty (the mounts' defence units are the ships' own; nothing to lay yet). A hull the war removes is
  despawned. Built at load: KRAKEN 26 parts 8,095 triangles (49 + 39 ms), LEVIATHAN 35 parts 3,952 (3 + 21 ms),
  freighter 9 parts 2,955 (7 + 14 ms); 7 hulls drawn = 773 entities.
- Not drawn: the KRAKEN's beacon, the guns' own timers (`parts.tick`: material changes), the ALBATROSS's sky refit,
  landing craft (none in the war).

Picture `war2-carrier` (evidence; `--war 4 --warp 900 --free --cam -30,45,580,-160,25,400`): the ALBATROSS where
the war has sailed her (-167, 440; she started 1 km south-east), her stern to the camera, a RUNAWAY container ship
beside her in the channel, two SHRIKEs over her (step 3). Frame mean 6.65 ms (150 fps) with every step up to 4
drawn; war step mean 1.80 ms.

## Step 3: aircraft and helicopters

`src/warair.rs`: `Sim::aircraft()` and `Sim::rotary()`, each kind built once (`Proto`) at load:

| view | model | built (model + meshes) |
|---|---|---|
| `escort` | `build_tomcat_model(201)` (airwar.js `buildTomcatModel(1, { modex })`) | 257 parts, 69,478 tris (367 + 76 ms) |
| `strike` | `build_jet_mesh(1, None)` (spectator.js `buildJetMesh(1)`) | 246 parts, 44,898 tris (13 + 71 ms) |
| `shrike` / `reaper` / `shahed` | rwmodel.rs | 40 / 44 / 12 parts (2 / 8 / 0 ms) |
| `ch46` / `mv22` / `wasp` (rotary) | **stand-ins**: the classic UH-1H repainted (haze grey; dark grey and red; black and red) | 87 parts, 10,340 tris each (21 ms) |

**The CH-46, MV-22 and WASP models are not ported** (game/js/units/air/rotary/ch46model.js 258 lines,
mv22model.js 206, waspmodel.js 106: no crate has them; the brief's "rwmodel: the CH-46, the WASP gunship, the
MV-22" is not so: rwmodel.rs is the SHRIKE, REAPER and SHAHED). Until they are, the war's helicopters (the
RUNAWAY's eleven WASPs and two MV-22s, the TASK FORCE's Sea Knights at 900 s) fly as repainted Hueys, so that what
flies and shoots is seen. Request below.

Each frame every unit is placed (`pos`, `att`) and hidden while stowed or dead; **within 1,200 m of the camera** a
unit is posed: its kind's animation run with its own values (the six surfaces, gear, hook, canopy, launch bar on the
catapult, the engines' spool and burner; a stand-in's rotor at `rotor / 34 rad/s` of the UH-1H's, its door with the
ramp) and the moved objects copied onto its entities. Beyond 1,200 m a unit keeps its last pose. 22 aircraft and
helicopters at 900 s: 4,660 entities; posing 0.044-0.050 ms a frame mean, 0.33 ms worst (13 posed).

Departures: every escort carries modex 201 (one shared model); the F-14's wing sweep is 20 deg (`AirView` has no
sweep: request); the RUNAWAY's stencils are not painted (meshkit.rs `draw_runaway_mark` is not wired to the canvas
layer: they show as model.rs's dark placeholder plates); a stand-in's rotor turns once per frame per unit posed (the
classic Huey's rotor keeps its own phase: N stand-ins in view turn it N times as fast).

Pictures: `war2-carrier` (two SHRIKEs over the ALBATROSS), `war3-kraken` (evidence; `--cam 1780,60,-1600,
1929,15,-1776`): the KRAKEN off IRONHOLD with her drones on deck, two WASP stand-ins beyond her. Frame mean 6.16 ms.

## Step 4: the islands' structures and guns

`src/warland.rs`: `Sim::islands()`. Faction structures (hq, factory, fuel, radar) are ngc-models-world's
`build_faction_structure(kind, side)`, guns with a defence unit ngc-models-ground's `build_defence(gun.ty, side)`
(VADS, SHILKA, the SA-2 site with its launchers and radars, ...). One `Proto` per (kind, side): the team paint is a
material, so a side's sites share it; a structure that changes hands is put up again as its new side's. A site's
look (`Look`: 1980 or RUNAWAY style, intact / damaged / destroyed, a RUNAWAY site's growth, the shards of one taken
back) is applied to the kind's model (`apply()`, the growth as the RUNAWAY part's height) and copied onto that
site's entities when it changes; within 1,200 m its moving parts run too (`tick`: flag, antenna, the RUNAWAY core).
A gun is laid where its defence unit has it (yaw, pitch, the radar's turn), grows out of the ground while it is
built (war.js `scale = clamp(1 - building / 12, 0.05, 1)`), and is hidden once dead. The kinds are built when the
islands first need them (the first frame: 16 kinds, 261,999 triangles, 371 ms) and after that when a new kind
appears (a hitch of up to ~60 ms then). 59 structures and guns at 900 s: 6,847 entities.

Not drawn: the shipyard (ships.js builds it; not ported), a gun without a defence unit (ships.js `buildGun`, not
ported; none in the wars seen), the rubble of a flattened structure (`buildRubble`, not ported). Every site of a kind
and side has the same build (the JS varies each by a site counter); the RUNAWAY glow does not pulse (a shared
material). The faction structures' far levels of detail are hidden (the nearest level everywhere).

Picture `war4-ironhold` (evidence; `--cam 1560,90,-1330,1690,15,-1450`): IRONHOLD, the RUNAWAY's: its HQ on the pad,
the SA-2 site (launchers in their revetments, the radar vans), the AA guns round the pad; the KRAKEN and WASP
stand-ins offshore. Frame mean 5.92 ms.

## Step 5: fire

`src/warfire.rs`. **In flight**: every round of `rounds()`, `sams()`, `ground_rounds()` is a streak along its
velocity (what the eye keeps of 1/30 s of its flight, 1 to 14 m; a missile's or grenade's body 3 m), from one shared
mesh and three shared self-lit materials (tracer orange, missile white, the ground war's smaller tracer), in a pool of
entities reused frame to frame. A missile's motor leaves fx.js's smoke trail (`fx.trail`) every 50 ms within 4 km.
**The step's events** (read only after a step that ran) go through fxdraw.rs's `Effects` as war.js calls them:
`WarFx::Impact` by the round's kind (war.js `updateProj`: bullets `fx.impact` metal / water / ground; `aam`
`explode(1.3)`, rocket `explode(1.1)`, bomb `explode(2.8, crater, fire on land)`, shell `explode(2.4)`, flak
`fx.flak`); `WarFx::Shot` a muzzle flash within 2.5 km; `WarFx::Destroyed`: an aircraft `explode(0.9)` and a fire
(`fx.burn`) moved with it every frame until it is gone, a ship's gun `explode(1.4)`, an island structure `explode(3,
fire 90 / 25)`, a ship going down six explosions along her deck and four fires that sail with her; a unit falling
(`Dying`) trails smoke; the ground war's 'shot' (a small flash within 400 m), 'impact', 'blast', 'destroyed'. fxdraw.rs
is called, not changed (its host is private there: warfire.rs has its own, the same ground).
- The ear is now at the camera through the warp too: **the ground war fights in detail only near the listener**
  (the probe: with the ear at FAR_EAR, ten seconds at 900 s have no ground round in flight anywhere; with it at KILN,
  hundreds), so a picture's camera decides where the fire is.
- In milestone 1 the war itself shoots little (20 war rounds in 20 minutes of seed 4: the strike wing is milestone 2);
  most of the fire is the ground war's.

Not drawn: war.js's `boomAt` (the camera's shake), the debris and scorch decals and the RenderKit's fire slots (fxdraw.rs
draws neither ngc-fx's decals / debris nor `fx.rk`: a fire shows its smoke only), the sounds.

**Seen in pictures, honestly:** `war5-kiln` (evidence; `--cam 1700,60,560,1880,10,440`, the battle at KILN ~250 m
off) shows **the feed's three lines** bottom left (step 7's HUD: "SEA KNIGHT DOWN", "... MARINES ABOARD", "ALBATROSS:
HOLED FORWARD - TAKING WATER") but **no fire on screen in its frame**: its report counts what the run made (48 ground
flashes, 40 ground impacts, 5 aircraft lost with their fires; at most 7 streaks in flight at once), none in the
captured frame or too small at 250 m. No picture yet shows a streak or an explosion: the next picture to take is a
camera within ~60 m of the KILN fight's line (the STRIDERs at (1835-1904, 476-524), the Marines at (1924-1954,
402-434) at 900 s with the ear there), or the ALBATROSS's last minute (seed 4: she sinks at 1083 s).

## Step 6: the ground war

`src/warground.rs`: every Marine of the ground war (`marines()`, the evacuated left out) and every visible figure of
the people's pool (`squads()`: the troops on a ramp, walking off, holding; a figure that has become a ground war
Marine is drawn as him) as the rotary module's figure (ngc-infantry `figures.rs`, figures.js `buildMarine`: the
six-mesh "lite" man the JS's marinefigure.js draws a Marine with until he is near; `buildMachine` for the RUNAWAY's
crews), one shared model per kind wearing people.rs's person material (`Proto` now takes person parts: people.rs's
`mesh_of` and `material`). Every man is placed at his body each frame; **within 250 m of the camera** he is posed
(figures.js `pose(state, phase)` with marinefigure.js `poseFull`'s mapping: dead, prone, kneel / aim when crouched
(aim while his AI fires), run above 2 m/s, walk above 0.3, stand; the squads' figures by their state); farther out he
keeps his last pose. 75 men at 900 s: 1,425 entities, 0.017 ms a frame mean (13 posed), the figures built in 9 ms.

**Not drawn**: the full soldier near the camera (marinefigure.js `setDetail('full')`: soldiermodel.js's skinned
Marine, 0.2 ms a pose: the JS swaps to him near the camera; here the lite figure is drawn at every range: the line
for the swap would be the JS's, and a pool of a few posed full Marines nearest the camera is the next step); the
Marines' weapons; **the machines** (`machines()`: STRIDER, hover tank, MBT: stridermodel.js 233 lines,
hovertankmodel.js 138, mbtmodel.js 226 are not ported to any crate; the brief's "ngc-models-ground" has none of
them): 34 machines fight unseen at 900 s. Request below.

Picture `war6-kilnfight` (evidence; `--cam 1985,22,380,1900,8,470`): KILN, the TASK FORCE's: its HQ (1980 style,
flag) and factory on the pad, Marines standing round the pad as lite figures, the feed's lines bottom left. **The
cost**: with the camera (the ear) at a battle the war's step costs **5.63 ms mean, 12.1 ms p99, 17.5 ms worst**
(against 0.85 ms at the KRAKEN and 1.8 ms at the ALBATROSS): the frame is 10.05 ms mean (99.5 fps). That is the ground
war fought in detail near the listener inside `Sim::step`, not the drawing (every draw system together is under
0.5 ms): it breaks the 6.5 ms budget by itself. Request below.

## Requests

For **ngc-sim** (its agent; exact signatures):
- `Sim::step` after `over()`: clear the frame's records (`events()` today returns the last step's events forever: a
  program that does not compare `steps()` replays the last losses every frame). war.rs compares `steps()`.
- `AirView::sweep: f64` (the F-14A's wing sweep, deg: tomcatsim's `A.sweep`, which airwar.js hands `animate`).
- **The step's cost near the listener** (milestone 4): with the ear at a ground battle (KILN at 900 s, seed 4) a step
  is 5.6 ms mean, 12 ms p99, 17.5 ms worst on the Windows desktop (0.85-1.8 ms elsewhere): the program cannot hold
  150 fps there. A budget for the detailed ground war near the ear (or a far ear for pictures) is needed.
- `Player` built with `Player::flying(..)` and fields set after (war.rs never writes a struct literal), so milestone 3's
  `fired` / `deck` fields arrive without a change here; the player's shots are not passed yet (milestone 3 needed).

For the **model crates** (the orchestrator): ports of game/js/units/air/rotary/ch46model.js, mv22model.js,
waspmodel.js (570 lines: the war's helicopters, drawn as Huey stand-ins until then) and of
game/js/units/runaway/stridermodel.js, hovertankmodel.js, mbtmodel.js (597 lines: the machines, not drawn); ships.js
`buildGun`, the shipyard and `buildRubble` (not drawn).

For **fxdraw.rs** (its owner): draw ngc-fx's decals, debris and the RenderKit fire slots (`fx.rk`): the war's
craters, scorch, wreckage and flames are made in the simulation but only their smoke shows; a public host (warfire.rs
repeats fxdraw.rs's private `FxHost`).

## Every line changed in shared files
- `main.rs`: `mod war, warair, warfire, warground, warland, warmodel, warships`; `Args::war`, `Args::warp`, their
  parsing and usage lines; `war::prebake` at the top of `main` and its resource; the Startup chain gains `war::init`,
  `warships::init`, `warair::init`, `warland::init`, `warfire::init`, `warground::init`; one `add_systems(Update,
  (war::step, warships::draw, warair::draw, warland::draw, warground::draw, warfire::draw, war::feed).chain()
  .after(huey::follow).after(drive::drive).after(jet::fly).after(fly_camera).before(carrier::tick)
  .before(fxdraw::step))`; `bench` takes `(people, war)` as a pair (a system takes at most 16 parameters) and adds
  `war::summary` to the report.
- `carrier.rs`: the doc comment; in `tick`, the hull placed from `jetworld::ship_motion()` when the war sails her.
- `jetworld.rs`: `ShipMotion`, `SHIP_MOTION`, `ship_motion()`, `ship_point_y` / `ship_point_vy` (ngc-naval's);
  `Deck::motion`; `refresh` takes her place and motion; `deck_y` and `surf_vel` on the moving sea.
- `hueyworld.rs`: `HueyHost::hurt(zone, amount, why)` (main.js `hurtHeli`).
- `Cargo.toml`: `ngc-sim.workspace = true`. Not touched: huey.rs, drive.rs, jet.rs, sound.rs, model.rs, people.rs,
  fxdraw.rs, crew.*, look.rs, bake.rs, every crate.

## The cost (step-6 build 753e5f04, milestone-1 war; one pair a view, back to back, `appwar/pairs.sh`)

| view | without `--war`: mean / median / p99 / max ms | with `--war 4 --warp 900` | the war's step (mean / p99 / worst) |
|---|---|---|---|
| pad (`--autofly --chase 17,35,11`, 1300 frames) | 9.15 / **6.12** / 30.4 / 40.0 (noisy) | 7.95 / **7.51** / 12.8 / 16.7 | 0.94 / 5.67 / 8.40 |
| deck (`--deck --autofly --chase 15,40,5`) | 7.05 / **6.94** / 9.17 / 15.3 | 7.63 / **7.52** / 9.21 / 14.3 | 1.84 / 4.74 / 9.15 |
| 320 m (`--free --cam -300,320,1000,-16,0,629`) | 20.5 / 17.2 / 36.9 / 41.9 (**not valid**: another build ran) | 6.83 / 6.78 / 8.31 / 11.8 (**the war was over**) | 0 |
| at a battle (KILN, `war6-kilnfight`, single run) | - | 10.05 / 9.50 / 16.4 / 16.9 | **5.63 / 12.1 / 17.5** |

- **The pad does not hold 150 fps with the war**: median 6.12 -> 7.51 ms (+1.4 ms): the war's step ~0.9 ms, the
  drawing ~0.5 ms (every draw system together under 0.5 ms; posing 0.02-0.05 ms each). The deck: +0.6 ms median.
- **Entities the war adds**: ~13,900 at 900 s (aircraft 4,634, islands 6,847, people 1,672, ships 773).
- The 320 m view is not measured yet: its "without" run collided with another build (median 17 ms), and in its "with"
  run the camera (the ear) at 320 m over the south changed the war: the ALBATROSS was sunk at 880 s, inside the warp,
  and nothing was stepped. A 320 m view needs a seed and time where the war is still on with the ear there.
- The `--deck` view proves the deck fix: after the warp the Huey stood on the war's ALBATROSS at (-155, 460) and lifted
  off her (12 s: 58 m AGL over her).
- What to cut first when it must be cut (not done): the islands' structures beyond ~2.5 km (half the entities), the
  stand-in helicopters' posing, then the war's step itself near the ear (ngc-sim's, above).

# Second pass (ngc/native-appwar2: brief `native-briefs/app-war2.md`)

## Step 1: hold the frame

**Where it went.** The first pass's +1.4 ms on the pad was the war's step on the main thread (0.9 ms) and ~13,900
entities (every unit's full hierarchy, near or 5 km away: transforms propagated, culled, extracted every frame; the
aircraft rewritten every frame, so their ~200 children each were re-propagated).

**What was cut:**
- **Far levels** (`warmodel.rs`, `Proto::far`): beyond a range a unit is its root and one mesh a material: the kind's
  model as it stands, every visible part moved into the root's frame and merged by (material, vertex layout); a
  THREE.LOD at the level its distances give for that range; parts smaller than 0.04 % of the range (half diagonal)
  left out (0.5 m at 1.2 km: the cockpits, bolts and stencils); no shadow for an aircraft, a hull or a man (`far_shadows`).
  Made once per (kind, key) and shared (a site's key is its look: style, condition, side, growth in tenths; an
  aircraft's gear up in the air and down on the ground; a man's figure state). Switched with a margin (near inside the
  range, far beyond 1.15 times it). A unit that has never come near never has its hierarchy spawned.

  | what | near within | far |
  |---|---|---|
  | island structure (`warland.rs`) | 400 m (the flag, the antenna, the core moving) | the THREE.LOD's classic level (the JS's own switch is 220 m) |
  | island gun | 700 m (laid on its target) | at rest |
  | hull (`warships.rs`) | 1.5 km (guns laid, turrets turned) | at rest, no shadow |
  | aircraft, helicopter (`warair.rs`) | 1.2 km (posed, as before) | gear by `on_ground`, no shadow |
  | man (`warground.rs`) | 250 m (posed, as before) | the state's first frame, no shadow; a ground war Marine beyond 520 m is not drawn (groundwar.js `GW_T.DRAW.marine`) |

  From the pad at 900 s: 835 entities (air 310, islands 430, people 52, ships 43) against 13,900; the far meshes cost
  5-7 ms to make (made once), 73,120 of 80,684 aircraft triangles and 116,528 of 131,356 site triangles kept.
- **The step beside the frame** (`war.rs`): the war is built, warped and stepped on a thread of its own. `war::launch`
  (the last of the war's systems) hands it the frame's dt, the player (with what he fired) and the ear; the next
  frame's `war::step` takes it back (the frame waited for it 0.000-0.001 ms mean in every run: the step is done long
  before). What is drawn is the war one step behind the craft (one frame); its hits reach the player a frame later.
  The `Sim` holds `Rc`s and its crates keep `thread_local!` caches that hand out `Rc` clones, so it is not `Send`:
  it is wrapped (`Away`, an `unsafe impl Send` with the argument written beside it: built, warped and stepped on that
  one thread only; on the main thread only read between steps; the channel orders every access). `NGC_WAR_INLINE=1`
  steps it on the main thread as before; `NGC_WAR_DRAW=0` steps it and draws nothing (the A/B switches).
- **The war's systems are not exclusive** (c565d72b): `war::step` and `war::launch` read the crafts through one
  system parameter (`war::Crafts`: the active craft, the Huey's flight, the Huey's, the jets' and the vehicles'
  hosts) instead of `&mut World`, so the frame's other systems run beside them (an exclusive system stops the
  parallel executor and flushes every queued command).

## Step 4: the player in the war, both ways (code; not yet seen in a picture)

- **What he fires goes in** (`Player::fired`, war.rs `Crafts::take_shots`): the Huey's door gun (`Bullet`), rockets,
  bombs, flares and chaff are recorded where hueyworld.rs's host already counted them (`State::shots`, at most 512
  kept when no war takes them); the HORNET's gun (`JetGun`), AIM-9s (`Missile` with its target), bombs, flares and
  chaff where jetworld.rs counted them. Each frame the active craft's list goes into the next step, every list is
  emptied. **Not wired:** the TOMCAT's shots (tomcatworld.rs's hooks: not this job's file; the same three lines as
  jetworld.rs's would do it), and the vehicles' guns: armorcraft.js / wheeledcraft.js hit the war through
  `W.hitTest`, `W.damage`, `W.blast` from inside their own gunnery, synchronously (tanks.rs `GunneryWorld`): with the
  war stepped beside the frame on its thread, those calls need the war home mid-frame; the program would have to
  queue the gunnery's tests or take the war back early. Left.
- **What the war does to him comes out** (`events().hurt`, war::step): the Huey's damage model (`HueyHost::hurt`, as
  before), the HORNET's and the TOMCAT's (`P.hurt`, jetplay.js / tomcatplay.js, through `with_play`), a wheeled
  vehicle's `V.hurt` and a tracked one's `D.hurt` with the hit's place, direction and kind (drive.rs `hurt_active`).
- **What warns him** (`Sim::threats()` after each step, war.rs `publish_rwr`): the radar warning picture (cm.js `RWR`:
  its threats, LOCK, MISSILE LAUNCH, LASER) goes to the Huey's cockpit (`PanelState::rwr`: the APR-39's lamps, huey.rs
  one line), the HORNET's (`JetPanel::rwr`: the scope and lamps, jet.rs one line), and to the chase view's cue (cm.js
  `createRwrCue`'s words, war.rs `RwrCue`, left 200 px down: MISSILE LAUNCH flashing, LASER, LOCK, SEARCH, held 1.5 s).
  The report counts the most missiles at him, sites tracking him and units hunting him at once. The TOMCAT's displays
  read tomcatplay's own `rwr` (not this picture: tomcat.rs's).
- **Landing on a pad** is the war's: `Player::landed` is passed every step (the Huey's `z.landed`, a vehicle always);
  the capture's feed line shows in the feed's three lines. Not pictured.
- The TOMCAT is now the player when he is in her (`Active::Tomcat`: craft 'tomcat'); before, the war saw nobody.

## Step 5: sound

`sound::war` (sound.rs, one system, in the war's chain while the war is home) plays war.rs `heard()`: war.js's
`boomAt(x, y, z, big)` (`sfx.boom(big * (0.12 + 0.88 k^2))`, k = `hear()` over 650 m) for the impacts by kind (aam 0.6,
rocket 0.45, bomb 1.3, shell 1), the destructions (aircraft and ships' guns 0.5, structures 1.2, a ship six times
1.2) and the ground war's blasts and losses; `sfx.enemyShot()` for a RUNAWAY bullet fired within 260 m (one a step);
`sfx.flak()` within 300 m; at most a dozen a frame, the loudest. ngc-audio's `Sfx` has the voices (`boom`,
`enemy_shot`, `flak`, `rocket`, `bomb_drop`, `missile`, `jet_gun`, `hit`, `alarm`). Not played: the ground war's own
sounds (groundwar.js's rifle reports, thuds, steps: `rwaudio.rs` `RwAudio` has the RUNAWAY's loops and events and
`defencesound.rs` the guns' bursts; wiring them needs their per-unit state each frame), the air war's engines
(`airsound.rs` `AirSound::update` takes the units: a next step), the war's sounds in the free camera (the program
opens the sound device only with the Huey).

## Step 6: the full soldier

warground.rs `full`: the nearest TASK FORCE Marines within 40 m of the camera (the brief's line; the JS's
`GW_T.DRAW.marineFull` is 140 m), at most twelve, are soldiermodel.js's skinned Marine at its 'low' detail with his
M16A1 (marinefigure.js `setDetail('full')`), built as first needed (one a frame) and reused man to man, placed in
the rig's root bone and posed each frame by `pose_skeleton` from his body as groundwar.js `renderUnits` poses him
(stance, its blend, speed, gait phase, down when not able, ADS while his AI fires, the aim's pitch); the dead lie
still (posed once). Their lite figures are hidden while they are full. Not pictured yet.

## Where the war shoots (the probe, `appwar2/probe`: the program's options, `Player::none()`, the ear at a place)

The merged war (strike wing, world ahead) shoots little where a camera usually is: seed 4 with the ear at HOME
ISLAND, 1,200 s: no war round in flight at any 10 s sample; four bombs at 390 s (79, 173, 894); ground fire at 360 s
and 660 s only; the strike Hornets airborne at 350-390, 480, 570-660 s; the war over at 984 s. With the ear at the
late fight (272, 1984) the Marines and the hover tank stand 100 m apart from 900 s without a shot. Seeds 1 and 7
shoot more: seed 1 the ALBATROSS's CIWS (16 shots) and flak at 370 s at (-543, 8, 1651); seed 7 the ground war at
KILN (1930, 425) 860-890 s and at (545, 882) 950-1020 s (100-160 ground shots in each 10 s), AIM-9s at 590-620 and
920 s, bombs at 390 and 500 s. Those are the times and places of step 2's pictures.

**A panic in ngc-air** (seed 2, the program's options, `Player::none()`, the ear at (-1500, 20, 1530), between 750
and 760 s of war): `ngc-air/src/airwar.rs:613: contact 1099511627778: not in W.units nor W.proj`. For the war host.

## Step 2: fire, seen

`--war-cam battle|close|carrier|strike` (war.rs `WarCam`, kept every frame by `war::cam` while the war is home):
`battle` warps all but the last 20 s, finds the TASK FORCE Marine nearest the start camera with an enemy (a machine
or a RUNAWAY soldier) within 250 m (else the closest such pair within 1.5 km), moves the ear there for the last
20 s (the ground war fights in detail only near the listener) and puts the camera 60 m behind him (`close`: 14 m,
2.5 m up); `carrier` 150 m off the ALBATROSS's starboard bow, moving with her; `strike` 40 m behind a strike Hornet
in the air (one with a target first), following it; with none, the carrier. The report says what the battle camera
found (`war cam battle:`).

- **`war2-fire-pad`** (evidence; seed 7, warp 960 s, `--cam 640,40,960,545,10,882 --war-cam battle`): the fire at
  last. A TASK FORCE pad (radar site, fuel farm) with Marines firing prone and standing: muzzle flashes, impact
  sparks and dust on the pad (made in the run: 29 ground flashes, 26 impacts, 2 blasts; 9 streaks in flight at most),
  the feed's lines bottom left. The camera's "fight" pair was 547 m apart; the fire is where the ear was.
- **`war2-full-marines`** (evidence; the same with `close`): two Marines prone on the pad's edge as the full skinned
  soldier with his M16A1 in ERDL (step 6), twelve built and shown.
- **`war2-deck-wing`** (evidence; seed 4, warp 900 s, `--war-cam battle` that found no fight within 1.5 km and fell
  back to the carrier): the merged war's ALBATROSS with her strike wing on deck (Hornets, Tomcats, a Sea Knight), a
  freighter, two jets overhead. No streak in flight there in 540 frames.
- **`war2-strike`** (evidence; seed 7, warp 494 s, `--war-cam strike`): the camera 40 m behind a strike Hornet on
  its run (stores on the pylons, a REAPER off its left wing), following it; four bombs went off in the run (`explode 4`,
  four streaks in flight at most), out of the frame by the time of the picture. The AI Hornet flies with its gear
  down (`AirView::gear` is 1 on the run: the war host should say whether the JS does the same).
- **`war2-kiln-mv22`** (evidence; seed 7, warp 865 s, `--cam 1985,22,380,1930,8,425 --war-cam battle`): KILN, its
  pad and radar site with Marines, an MV-22B (the real model: nacelles tilted from the view) overhead, the feed's
  casualty line; the fight (STRIDERs 99 m off, 29 flashes and 29 impacts in the run) is behind the camera's left: the
  battle camera looks at the pair's middle, not at the shooting. The war's step there: 5.0 ms mean on its thread, the
  frame waited 0.23 ms mean (frame 6.56 ms median).
- `w2-ciws1` (seed 1, warp 367 s, carrier): no fire in its frames (the probe's CIWS burst at 370 s came with the ear
  at HOME ISLAND; with the ear at the carrier the war went otherwise). Not kept.
- What the war spawns and fxdraw.rs does not draw: the debris and the scorch / crater decals of every `explode`, the
  RenderKit flame slots of every fire (a lost unit's `fx.burn` shows its smoke only), flak's black puff's flash. The
  sparks, smoke, dust and flashes are drawn.

## Step 3: the merged war, measured (`--priority high`, the lock-fixed run script)

**Which numbers count.** Every frame time taken before 15:08 UTC today is void (three agents' windows were up at
once: the run script's lock came then); the pairs before 16:30 were taken without `--priority high`. The table is
the pairs taken after both, on the build of `d046d059` (far levels, the step on its thread, the regular systems,
world ahead, the real helicopters and the machines), each view alternated without and with `--war 4 --warp 900`,
back to back:

| pad (`--autofly --chase 17,35,11`, 1300 frames) | without: median / p99 ms | with: median / p99 ms | war step mean | entities | load |
|---|---|---|---|---|---|
| pair 1 | 6.72 / 9.54 | 6.32 / 8.02 | 0.73 ms | 711 | 3.8 / 2.2 |
| pair 2 | 6.30 / 7.98 | 6.67 / 9.26 | 0.77 ms | 711 | 1.7 / 1.8 |
| pair 3 | 6.34 / 8.39 | (16.64: the run sat at 60 Hz, a presentation lock outside the program: void) | 1.04 ms | 715 | 3.4 / 3.1 |
| pair 4 (final build 850dedc1, `pairs-s6`) | 6.08 / 7.28 | 6.63 / 8.49 | 0.73 ms | 711 | 4.3 / 3.5 |
| deck (`--deck --autofly --chase 15,40,5`) | 6.19 / 7.18 | 7.26 / 8.37 | 1.37 ms | 5,432 (islands 2,784: six sites within 400 m of her) | 1.1 / 2.4 |
| grass (`--free --cam -1543,11.2,1478,...`, 600 frames) | 5.89 / 7.07 | 6.19 / 7.46 | 0.77 ms | 978 | 3.3 / 2.7 |

The deck pair (+1.07 ms) found the near structures: on the ALBATROSS where the war had sailed her, six sites of the
nearest island were within 400 m, ~460 entities each. The sites' near range is now the JS's own LOD switch, 220 m
(850dedc1). **The final deck pair on that build** (`pairs-s6`): 6.61 / 7.55 without, 7.47 / 9.66 with (+0.86 ms; load
3.5 / 5.0), the war's step 1.41 ms on its thread, still 5,432 entities: the six near ones are **island guns** within
`GUN_NEAR` (700 m) of the deck (the SA-2 site and the AA mounts: ~460 entities each with their launchers and vans),
not the structures. The next cut: `GUN_NEAR` to ~250 m (a mount's traverse is not seen farther), or the guns' static
parts merged and only the yaw / pitch nodes kept (see "Improvements"). Not done: no pair left to see it in.

The three valid pad pairs: -0.40, +0.38 and +0.55 ms; their mean **+0.18 ms** (6.37 without, 6.54 with): within the
brief's 0.3 ms on the mean, not in every pair (a pair's own spread on this PC is +-0.4 ms) (first pass: +1.4 ms).
Earlier diagnosis (before the priority flag, one triple each, pad): without 6.49, the war stepped and not drawn
(`NGC_WAR_DRAW=0`) 6.76, the war drawn 6.69 ms: the drawing costs nothing measurable; what was left (+0.2 ms) went
with the exclusive systems (made regular after that triple).

**At a fight the step is the cost.** `war2-fire-pad`: the war's step 6.8 ms mean, 19.3 ms p99, 38.3 ms worst on its
thread; the frame waited for it 1.16 ms mean (11 ms p99): frame 8.0 ms mean, 7.8 median. With twelve full soldiers
(`war2-full-marines`) their posing is 1.14 ms a frame on the main thread, and building one is a 60-90 ms hitch the
first time the pool grows. The war host's third job (the war on its own thread with snapshots) takes the step; the
full soldiers' pose is the next thing to cut on this side (pose the nearest four every frame and the rest every other
frame, or pose them on the war's snapshot thread).

**Entities the war adds** at 900 s from the pad: ~710 (aircraft 310, islands 430 → 0 near, people 52, ships 43;
first pass 13,900). At the fight on the pad: aircraft 2,287 (nine posed near), machines 516, people 266 + twelve full.

## Native departures (the JS's behaviour, the native one, why, and how to see the JS's)

- **Far levels**: the JS draws every unit's full model at every range (structures switch to their classic LOD at
  220 m); here beyond 0.25-1.5 km a unit is one mesh a material at rest, parts under 0.04 % of the range left out, no
  shadow for aircraft, hulls and men. Why: 13,900 entities cost 1.4 ms at the pad. Back: set the near ranges
  (`SITE_NEAR`, `GUN_NEAR`, `SHIP_NEAR`, `warair::NEAR`, `POSE_NEAR`, `MACHINE_NEAR`) to 1e9.
- **The war one step behind the craft**, stepped on its own thread. Why: 0.9 ms (pad) to 7 ms (a fight) off the main
  thread. Back: `NGC_WAR_INLINE=1`.
- **The feed's lines** (seen in `appwar2/p-s6-pad-1-1`: two 'bad' lines red over their shadow) in their kind's colour (bad red, good green, warn amber) over a 1.5 px black shadow; the RWR
  cue shadowed. The JS's ticker colours by class over the scene without a shadow, unreadable over snow or cloud. Back:
  remove the `TextShadow`s in war.rs `init`.
- **The war's helicopters** are the CH-46E, MV-22B and WASP models with the view's rotor speed, ramp, nacelles,
  fold, guns; their tip-path tilts, collective, the WASP's vanes and legs are the models' defaults (the view lacks
  them: the war host's third job adds them).
- **The full soldier** within 40 m, twelve at most (the JS: 140 m, every man).
- **The battle camera** (`--war-cam`) is new: the JS has no way to find a fight.

## Requests (second pass)

For **ngc-sim**: the seed-2 panic above (`airwar.rs:613`); `MachineView` lacks the MBT's type (M1A2 or T-90M) and the
STRIDER's weapon (XM7 or coil): every MBT is drawn as the M1A2 and every STRIDER with the XM7; `StructView` lacks the
shipyard's build progress (`bship`): the slipway's hull is drawn at its first frame; the vehicles' gunnery needs the
war mid-frame (`hit_test`, `damage`, `blast`): with the war on its own thread, a queued form (tests answered at the
next step) would let the M60's and the M113's rounds reach the war.

For **tomcatworld.rs**'s owner: the TOMCAT's `fire_missile`, `fire_jet_gun`, `drop_bomb`, `drop_cm` should push
`ngc_sim::PlayerShot`s into a `shots` list as jetworld.rs's do (war.rs takes `JetGame`'s; a `TomcatGame` arm is one
line in `Crafts::take_shots`).

For **the sound agent** (the war's events a program should sound, with their fields): `WarFx::Shot { kind, side, p,
v }` (a RUNAWAY 'b' within 260 m: `sfx.enemyShot`), `WarFx::Impact { kind, p, wet, hit }` (`boomAt`: aam 0.6, rocket
0.45, bomb 1.3, shell 1; 'flak' within 300 m: `sfx.flak`), `WarFx::Destroyed { target }` (an aircraft or a ship's gun
0.5, a structure 1.2, a ship six times 1.2 at 450 ms), the ground war's `SbEvent`s ('shot' with `ammo`, 'impact',
'blast' with `r`, 'destroyed', 'thud', 'step'), `PlayerHurt { amount, why, at, dir, kind }` (`sfx.hit`), the feed's
lines with `kind` (`sfx.alarm` on 'bad', `sfx.dock` on a capture). war.rs `heard()` computes the first three at a
listener (counted in the report: "war sounds at the camera").

## Every line changed in shared files (second pass)
- `main.rs`: `mod warmachines`; `Args::war_cam` and `--war-cam` (it implies the free camera) with its usage lines;
  the Startup chain gains `warground::init_full`, `warmachines::init`; the war's Update chain is `(war::step, war::cam,
  warships::draw, warair::draw, warland::draw, warground::draw, warground::full, warmachines::draw, warfire::draw,
  war::feed, war::rwr_cue, war::launch)`; `bench` takes the war as `NonSendMut` (`war::summary` takes the war back
  from its thread first). The merge of 2da5679e's `--press` / `--hotas` fields beside `war_cam` (a conflict resolved
  by keeping both).
- `huey.rs`: `PanelState::rwr` is `crate::war::rwr_lamps()` (was `None`). `jet.rs`: `JetPanel::rwr` is
  `crate::war::jet_rwr()` (was `None`). Both answer `None` without `--war`.
- `hueyworld.rs`: `State::shots` (at most 512) and `World::shot`; `fire_bullet`, `fire_rocket`, `drop_bomb`, `drop_cm`
  record a `PlayerShot` beside their counters. `jetworld.rs`: the same on `State` for `fire_missile`, `fire_jet_gun`,
  `drop_bomb`, `drop_cm`.
- `drive.rs`: `pub fn hurt_active(..)` (the war's hit on the vehicle the player is in), appended.
- `sound.rs`: nothing (a war system was added and taken out again at the orchestrator's word).
- Not touched: `fxdraw.rs`, `model.rs`, `people.rs`, `tomcat.rs`, `tomcatworld.rs`, `carrier.rs`, `tanks.rs`, every
  `.wgsl`, every crate.

## Improvements (better than the reference)

Done here: far levels (the war at any range for ~700 entities instead of 13,900), the war's step off the frame's
thread, the feed's lines coloured by kind and shadowed, the RWR cue shadowed, a camera that finds a fight
(`--war-cam`), the war's helicopters and machines drawn as their own models, the TOMCAT given to the war as the player.

Seen and not done (a sentence each on what it takes):
- **Every escort wears modex 201** (SWEEP 30): one Tomcat model per modex in use (a `Proto` keyed by the number, its
  canvases drawn per modex), or a per-unit decal texture swap on the shared model.
- **A structure kind is built in the frame it is first seen** (SWEEP 19): build every (kind, side) the islands can
  hold at `warland::init` (16 kinds, ~370 ms at load) instead of a 20-60 ms hitch in play.
- **Poses freeze beyond 1,200 m (aircraft) and 250 m (men)** (SWEEP 21): divide the distance by the view's
  magnification (the binoculars, the TOMCAT's TCS, the gunner's sight) before the near / far test.
- **The full soldiers cost 1.1 ms with twelve posed**: pose the nearest four each frame and the rest on alternate
  frames, and build the pool of twelve at load (a 60-90 ms hitch each the first time today).
- **A near structure is ~460 entities**: merge its static parts into the far-style meshes and keep only the animated
  nodes (flag, antenna, core, guns) as their own entities; the near range could then stay at 400 m.
- **The battle camera looks at the pair's middle**, not at the shooting: aim it at the centroid of the ground war's
  shots of the last seconds (`events().ground` 'shot').
- **The ALBATROSS's deck crew and parts are the program's own**, not the war's (`ShipView::albatross`: crew poses,
  lifts, JBD, SPS-48): copy the war's poses into carrier.rs's crew instances so the crew works the strike wing the war
  launches.
- **Fire far away is lost**: fxdraw.rs draws no debris, decals or flames (the war's craters, wrecks and burning
  structures are smoke only); the fire slots are fxdraw.rs's owner's.
- **The deck queue for the player's jet** (`Sim::deck_spot` and kin) is not used: the player's Hornet and Tomcat still
  launch from cat 1 outside the war's queue.
- **The vehicles' guns do not reach the war** and the TOMCAT's shots are not recorded (Requests above).

# Third pass (ngc/native-appwar3: brief `native-briefs/app-war3.md`)

## Goal 1: the war on its own threaded host

war.rs holds `ngc_sim::thread::WarThread` and follows findings/native-sim.md's seven steps:
1. `WarHost` holds the `WarThread` (still a non-send resource: every drawing system that reads it is a non-send one
   anyway, its models hold `Rc`s; nothing would run in parallel by making it `Send`). `init` starts it with the
   prebaked table (`WarThread::spawn(&options, Some(grid), ThreadOptions { warp, hold_at, .. })`). **Without `--warp`,
   `--deck` or `--war-cam` nothing waits**: the bake is polled each frame and the war's thread is started the frame it
   is there; the war is drawn from its first snapshot. With them (the picture tools) `init` waits for the warp's
   snapshot so that a picture's frames count from a war in progress.
2. `step` (each frame): `frame()`; `launch` (the last of the war's systems, after the man on foot's frame: main.rs
   orders `foot::frame` before it) hands `set_player` (what he fired since the last frame), `set_ear` (the camera)
   and the calls. The frame clamp, `fresh`, `last_steps`, `keep_feed` and `heard()` are gone (the batch is exactly
   the new events; the sound agent's system plays them). **The first frame's batch is the whole warp's** (thousands
   of events): only its feed is kept (`strip_warp`).
3. Drawing: `WarHost::snap()` (an `Arc<Snapshot>`) read through `war::Views`, a trait that gives the snapshot
   `Sim`'s own iterator names (`units() ships() rotary() aircraft() islands() rounds() sams() ground_rounds()
   marines() machines()`, each record's `.view()`), so the drawing code written for `Sim`'s views runs unchanged.
   What moves is placed at `alpha` between the two snapshots, computed once a frame in `step`:
   `WarHost::place(&unit)` (every unit: `Frame::unit_poses`, lerp + slerp), `man(id)` (every Marine's body: lerp and
   `lerp_angle`), `hull(id)` (every ship's `pose_pos`, heading, pitch, roll); rounds go back along their velocity by
   `tau` = shown time - newest snapshot's time (≤ 0), so fire is drawn at the same moment as the units. Not
   interpolated (they step at 60 Hz): the machines' parts, the squads' figures, the rotors' and models' own
   animation (run with the shown war time).
4. The ALBATROSS: `DeckMotion::at(present war time)` published each frame as `jetworld::SHIP_MOTION`
   (`warships::publish_pose`): carrier.rs draws her there and the decks (Huey, jets, the walker) read her there.
5. The report: `WarThread::stats()` (steps, the step's mean and worst on its thread, the snapshot's, slow-downs), the
   main thread's read (`war read`), the census from the snapshot's units by side and type (alive).
6. Calls: the man on foot's hits (`hit_ground_unit`, `foot_round_hit`; their answers taken with `try_take` a frame or
   two later), the tanks' rounds (`damage`, `blast`).
7. Pause: not wired (the program's pause menu is the controls agent's today: `war.pause(true / false)` is the line).

**A war that fails.** `WarHost::check_failed` (each frame and in the report) reads `WarThread::failed()`: the first
time, an `error!` in the log, one red feed line "THE WAR HAS STOPPED AT <t> S - <message>" (it stays: the war's time
stands, so it never ages), and from then on nothing is sent to the war (its inbox would only grow: `set_player`
appends the shots of every frame) and the man on foot's rounds no longer test its snapshot; the last snapshot stays
drawn, standing still, and the game flies on. The report's first line: "war FAILED at <t> s of war (...): <message>".
`NGC_WAR_FAIL_AT=<s>` (through `WSLENV`) makes the war's thread panic once its war time passes `s` (a call on the
war's thread that panics there: ngc-sim's `catch_unwind` takes it). When `ngc/native-sim5` is merged its
`ThreadOptions::fail_at_step` does the same by step number.

**The A/B for the war's cost now**: the war's step is never on the main thread (no inline switch is left); the A/B is
the same view with and without `--war` (the pairs below), and `NGC_WAR_DRAW=0` (the war stepped and read, not
drawn) for what the drawing costs.

## Third pass: what the runs showed (build 74a9fc30, 2026-11-17)

- **The draft's first run panicked at load** (`w3-fight` on a33fc4d4..3f50241c): warground.rs `init_full` spawned
  each pooled soldier with `(Transform, Visibility::Hidden, Name)` and `spawn_model` adds its own `Visibility`:
  bevy's "Bundle ... has duplicate components". Fixed (74a9fc30: hidden by an `insert` after the spawn, as people.rs
  does). Nothing else of the draft had run before: the other goals' pictures below are still owed.
- **`war3-fight`** (evidence; seed 7, FIGHT = `--war 7 --warp 960 --cam 640,40,960,545,10,882 --war-cam battle`, 900
  frames): the threaded war at the TASK FORCE pad, the battle camera turned to the STRIDERs walking in on it (two in
  the foreground, Marines prone on the pad, the feed's casualty lines). Frame **6.54 ms median, 8.04 p99**, 10.9 worst
  (the second pass at this fight: 7.8 median, the step on the main thread's critical path 1.16 ms mean). The war's
  read on the main thread 0.033 ms mean, 0.109 p99, 0.227 worst; its step on its own thread 0.78 ms mean over all
  57,064 steps (the warp's included), 11.1 ms worst; a snapshot 0.17 ms mean; 666 snapshots in 1140 frames; slow-downs
  0. Fire made in the run: 67 ground flashes, 59 impacts, 3 blasts, 3 aircraft lost. Full soldiers: 12 built at load
  in 454 ms, 4 shown, posing 0.146 ms a frame mean (0.353 worst); poses from the war's rich model (`PoseSource`) 1102,
  from the body 2752. Islands: 24 kinds built once in 714 ms, all with the first snapshot (no hitch in play). The
  log: no `wgsl`, `naga`, `ERROR`, `Validation` or `panicked`.
- **`war3-fail`** (evidence; the same with `NGC_WAR_FAIL_AT=963`): the war's thread panicked at step 57,781 (963.02 s);
  the log's `ERROR ... the war's thread failed at 963.0 s of war: ...; the war stands still, the game goes on`; the
  feed's red line "THE WAR HAS STOPPED AT 963 S - NGC_WAR_FAIL_AT: ..."; the report's first war line "war FAILED at
  963.0 s of war (the war stood still from then, the game went on): ..."; the run flew its 900 frames to the end
  (exit 0), the last snapshot drawn standing still (Marines, STRIDERs, the pad). Frame 5.79 ms median, 6.90 p99 (the
  war no longer steps). **Goal 1's proof that a failed war does not end the game: done** with the program's own hook.
  `ngc/native-sim5` has the sim's hook (`ThreadOptions::fail_at_step`, d402a6dd) and the cure of the seed-2 panic
  (8309d042), neither merged into `ngc/native` yet; the seed-2 run (`--war 2 --warp 780`, a panic during the warp:
  `wait_for` returns the last snapshot when the thread has failed) is written into the queue and was not run.
- **The start**: with `--warp 960` the start waited 61.7 s (the ground table 5.2 s on its thread, the warp 41.2 s on
  the war's thread, the rest the battle camera's hold and the last 20 s): the picture tools only; without `--warp`,
  `--deck` or `--war-cam` nothing waits.

## Goal 2: the sound's war system on the frame

sound.rs `war` (the sound agent's) read `WarHost::sim()` between `war::step` and `war::launch`. Now (4 lines, marked
"war3"): `if w.fresh { let ev = w.sim().events();` became `if let Some(ev) = w.events() {` (the frame's batch lent
as `ngc_sim::view::Events`, the same type `Sim::events` returned: its loops are unchanged), and `w.sim().aircraft()`
/ `w.sim().rotary()` became `w.aircraft().into_iter()` / `w.rotary().into_iter()` (`WarHost::{aircraft, rotary}`:
the newest snapshot's views). The ground events, the war's blasts, the air war's jets and the rotorcraft are heard
as before; `w.events()` is None in a frame with no new step and on the first frame after a warp (the warp's events
are not played).

## Goal 3: the man on foot in the war

- **He is the war's player** while on foot: `Crafts::player` for `Active::Foot` is `Player::on_foot(&FootGame::
  war_foot())` (foot.rs, marked block: his feet, his velocity with `F.platVel`, the stance he is in or going to, his
  height, sprint, `fired_t`, alive and in the world). The war sees him, targets him and hits him.
- **The war's hits on him** (`PlayerHurt` with `kind 'foot'`) go to `FootGame::war_hurt` -> `FootCraft::hurt` ->
  footplayer.rs `hurt` (it did nothing) -> warfoot.rs `hurt_marine`: marine.js `Mr.hurt` ported line for line:
  `INCOMING[kind]` (the WASP's bolts, CIWS, the jets' 20 mm, the ground war's xm7 / needle / mg / pd / coil120 /
  mbt120 / mbt125) at the body part `hitZone` finds where the round passed him, through his own medical model
  (`MarineSim::hit`: armour, penetration, bleeding, fractures, death); the RW-5 lance a burn; flak, blasts, shells
  and missiles `fragmentHits` by `amount` (`RWB`, `M72`, `ART`, `M406`); the HUD's line ("HIT - CHEST - HEAVY
  BLEEDING", "FLAK - 3 FRAGMENTS - LEFT LEG"), `sfx.hit`. Not ported: the screen's hit flash (`Mr.hitFlash`) and the
  view's shake.
- **His rounds**: footworld.rs's `raycast` (marked block) asks warfoot.rs `ray(a, b)` for each round's path of the
  frame: the ground war's men and machines by `Snapshot::ground_hits` (groundsim's `unitT`, each Marine's
  `HitVolume`: the war's own answer at the snapshot's step; friendly fire is real), the islands' buildings and AA guns
  (marine.js's cylinders), the ships' gun mounts (1.6 m spheres) and the war's aircraft and helicopters (3.6 m
  spheres: `min(u.r, 4.5) x 0.8`, the snapshot carries no `u.r`); the nearest of those and the ground / trees wins.
  An impact with a war target (foot.rs, one line in the events loop: `warfoot::impact`) is queued and `war::launch`
  hands it over: a ground war unit `WarThread::hit_ground_unit(id, round, at, dir)` (`GS.hitUnit` with his round's
  ammunition and hp), the war's things `WarThread::foot_round_hit(HitT, round)` (`WAR_DMG`). A ricochet does nothing.
- **The feed's line** when the answer arrives (a step later): "YOU HIT A RUNAWAY SOLDIER - CHEST - DOWN" (green; a
  native line: marine.js says nothing on a hit of an enemy), "CEASE FIRE! - YOU HIT A MARINE - LEFT LEG" (red: marine.js
  `say`s it for every Marine, here only for ours), "STRIDER: NO PENETRATION" (amber). The report: "war and the man on
  foot: N of his rounds hit (men: ours, theirs; machines; the war's things), K killed by his hits; the war hit him M
  times".
- **Placed at the fight**: `--foot` with `--war-cam battle|close` starts him where the battle camera would stand,
  facing the fight (`FootLink::enter`, set in `war::init`; no camera is kept then). `--autoaim war` (footauto.rs,
  marked block; `Seen` gained his eye and aim): he settles a second, turns on the nearest RUNAWAY soldier or machine
  within 300 m on the snapshot as the rich Marine's AI turns (at most 4.5 rad/s), down the sights, and fires a shot
  each 0.3 s once he is on him; reloads when the magazine is out.
- During the warp the war is fought without him (he is placed at his first frame).

## Goal 4: every craft's fire reaches the war

- **The TOMCAT** (tomcatworld.rs, marked lines): `State::shots` and `fire_missile`, `fire_jet_gun`, `drop_bomb`,
  `drop_cm` record `PlayerShot`s as jetworld.rs does; `Crafts::take_shots` hands the TOMCAT's when he is in her.
- **The tanks** (tanks.rs `AHost`'s `GunneryWorld`, marked block): `type Hit = HitT`; `hit_test` is war.js `hitTest`
  on the frame's snapshot (warfoot.rs: tick.rs `War::hit_test`'s order and shapes: the other side's ships, guns first
  and the hull as a box; aircraft as spheres; then the structures as cylinders), so the gunnery's round stops where
  the war has something; `damage` and `blast` are queued and handed to the war's thread by `war::launch`
  (`WarThread::damage`, `WarThread::blast`), applied before its next step. `hit_dead` and `hit_name` read the
  snapshot. **What is answered late**: the gunnery's kill count (`stats.kills`, read right after `damage`) never sees
  the kill (the damage is applied a step later); the report counts the hits and blasts handed over. Departures: a
  unit's radius by class (6 m aircraft, 7 m helicopters: the snapshot carries no `u.r`), a carrier's island not
  tested.
- **The wheeled vehicles' guns** (the M113's M2, the jeep's M60): their rounds are never flown in the program
  (drive.rs never calls `GunRounds::update`): nothing to wire until they fly. Listed below.

## Goal 5: the rounds' scale (the war's side)

warfire.rs: with `NGC_ROUNDS=real` a round of `rounds()` with a `ball` that is a tracer (not a bomb or a shell) is a
streak `scale::streak(speed)` long (min(speed / 30, 30) m: 28 m at 850 m/s), along its velocity, ending at the
round; once its age passes `ngc_air::rounds::tracer_time(ball)` (2 s for a ball with no figure read) it is not
drawn (it flies on to its impact unseen). On the source scale nothing changed (1 to 14 m, the eye's 1/30 s).

## Goal 6: the costs the second pass identified

- **The island guns near the deck**: `GUN_NEAR` 700 -> 250 m (a mount's traverse is not told at 250 m; a near SA-2
  site is ~460 entities). The merge of a gun's static parts (keeping its yaw and pitch nodes) was not built: the
  near range alone takes the six near sites off the deck view (measured below).
- **Every structure kind built with the first snapshot** (warland.rs `prebuilt`): every (kind, side) present, each
  gun type for both sides, the four faction sites, the plain gun and the shipyard for both sides; a structure that
  changes hands or a new site of a known kind costs nothing in play. Rubble is still built when first needed (one
  per radius, a few ms). The report's line: "... kinds built once in N ms (M ms of it with the first snapshot)".
- **The full soldiers' pool built at load** (warground.rs `init_full`: all twelve, hidden, before the first frame)
  instead of one a frame in play (60 to 90 ms each).
- **Their posing spread**: the nearest four (`FULL_EVERY`) posed every frame, the others on alternate frames (their
  place and heading still every frame: a man walks on, his limbs hold their pose for one frame in two; at 150 fps
  that is a 75 Hz pose for men 10 to 40 m off).
- **Distance divided by the zoom** (SWEEP 21): `WarHost::zoom` = tan(30 deg) / tan(fov / 2) (the program's 60 deg
  over the camera's: binoculars, a sight, the TOMCAT's TCS), at least 1; warair, warland, warground, warmachines and
  warships divide a distance by it before their near / far tests and the Marines' 520 m draw line.

## Goal 7: the full soldiers as the war has them

warground.rs `full`: a man on the war's rich branch (`snap::Marine::soldier` is Some: within 150 m of the listener,
`richOn`) is posed from ngc-infantry's `PoseSource` (CDX-032 item 3): its pose cloned, `down` false, the LAW's draw
key when his AI fires a LAW and he has one (`ai.fire == "law" && laws > 0`, `cls` "law"), else the source's weapon;
the skeleton's weapon changed only when the key changes. The others (and the dead) as before from the body, with
`fired_t < 1.5` added to the ADS test (CDX-032 item 3's cheap branch) and a NaN stance clock read as 1. Every full
soldier is posed with the program's standing grip (`people::grip_profile()`, `pose_skeleton_with_profile`). Not
done: the care looks (`thr`, carrying / dragging / treating), the carried man (`cas.carry`), the per-man camo from
`seed` (the pool's twelve keep their own builds).

## Goal 8: seen and still missing

- **The battle camera aims at the shooting**: `WarCam::Battle` keeps its place and turns (smoothly, 1.5 / s) to the
  centroid of the ground war's 'shot' events of the last 4 s within 400 m of it (the fight found at the start when
  there are none).
- Not done: one Tomcat model per modex in use; the war's deck crew working the strike wing in carrier.rs; the
  player's jets in the war's deck queue (`deck_spot` and the rest).
- What the war spawns that fxdraw.rs does not draw (the effects agent's): every `fx.explode` with `debris` (the debris
  pieces) and `crater` (the scorch / crater decal) options: `WarFx::Impact` 'aam' (debris 3), 'rocket' (2), 'bomb'
  (debris 8, crater 3.6, fire 20 on land), 'shell' (debris 5, crater 3); `WarFx::Destroyed` of an aircraft (debris 3,
  then `fx.burn(30, 1.2)` following it), of a ship (six explosions debris 10 with oil, four `fx.burn(60, 2.5)` sailing
  with her), of a ship's gun (debris 5), of a structure (debris 15, crater 2.4, fire 90 / 25); the ground war's
  'blast' (debris 3) and 'destroyed' (debris 8, fire 40). Of these fxdraw.rs draws the flash, the smoke, the sparks
  and the dust; the debris, the decals and the RenderKit flame slots (`fx.rk`) are made in ngc-fx and not drawn.

## Requests (third pass)

For **ngc-sim** (the sim agent; exact signatures):
- `snap::Unit::r: f64` (war.js `u.r`, the unit's hit radius) and, for ships, `snap::Ship::tower: Option<[f64; 3]>`
  (the carrier's island box): the tanks' `hitTest` and the man on foot's rounds on the snapshot guess a radius by
  class today (warfoot.rs `unit_r`: 6 m aircraft, 7 m helicopters; 3.6 m for his rounds).
- `WarThread::pause(bool)` exists; the program has no pause yet (the controls agent's): nothing asked.
- The seed-2 panic (`airwar.rs:613`, 750-760 s) is the sim agent's (sim5 has a soak for it); the program's side of a
  failed war is proven below with `NGC_WAR_FAIL_AT` and, if it still panics, with seed 2 itself.

For **the controls agent**: the pause menu should call `war.pause(true / false)` through a `WarHost` method (one line
in war.rs: `pub fn pause(&self, on: bool) { if let Some(w) = &self.war { w.pause(on) } }`, not added until a caller
exists).

For **the wheeled vehicles' owner** (drive.rs): `GunRounds::update` is never called, so the M113's M2 and the jeep's
M60 fire rounds that never fly; once they do, their `GunWorld` is the tanks' (warfoot.rs `hit_test`, `damage`).

For **fxdraw.rs** (the effects agent): the list under "Goal 8".

## Every line changed in shared files (third pass)
- `main.rs`: `mod warfoot;`; `foot::frame` gains `.before(war::launch)` (his hits reach the war the same frame).
- `sound.rs`: 4 lines in `war` (goal 2).
- `foot.rs`: one line in the events loop (`crate::warfoot::impact(e)`), two fields in `seen()` (`eye`, `aim`), and a
  marked `impl FootGame` block at the end (`war_foot`, `war_hurt`).
- `footplayer.rs`: `hurt` calls `warfoot::hurt_marine` (marked), the module doc's line on war hits.
- `footworld.rs`: a marked block in `raycast` (`warfoot::ray`).
- `footauto.rs`: `Seen::{eye, aim}`, `Auto::war` and `--autoaim war` (marked blocks).
- `tomcatworld.rs`: `State::shots`, `State::shot`, one line in each of `fire_missile`, `fire_jet_gun`, `drop_bomb`,
  `drop_cm` (marked "war3").
- `tanks.rs`: `AHost`'s `GunneryWorld` war methods (marked block).
- Not touched: `fxdraw.rs`, `model.rs`, `look.rs`, `scale.rs`, `carrier.rs`, `jetworld.rs`, `hueyworld.rs`,
  `drive.rs`, `people.rs` (only called), every crate, every `.wgsl`.

## Native departures (third pass)
- **The war steps at 60 a second on its own clock** whatever the frame rate (ngc-sim's fixed steps; main.js steps it
  once a frame with the frame's dt) and is **drawn one step late, interpolated**. Not switchable in the program (the
  JS's frame-stepped war would need the war home on the main thread again).
- **The man on foot's hits on enemy soldiers get a feed line** ("YOU HIT A RUNAWAY SOLDIER - CHEST - DOWN"); marine.js
  says "CEASE FIRE!" for any Marine hit and nothing for an enemy: here "CEASE FIRE!" only for our own.
- **The tanks' rounds see the war a step ago** (the snapshot) and their damage lands a step later; the JS tests and
  damages at once. A unit's radius by class (no `u.r` in the snapshot).
- **Near tests divided by the zoom** (the JS tests the plain distance). Back: none (cheap to add an env switch if
  wanted).
- **Full soldiers**: the nearest four posed every frame, the others every other frame; built at load.
- **The island guns near 250 m** (was 700 m; the JS draws all at every range): back: `GUN_NEAR` in warland.rs.
- **The battle camera turns to the shooting** (no JS counterpart).

## Improvements (third pass)

Made: the war can no longer take the game down (a failed war stands still, says so once in red and in the report,
and the game flies on: proven, `war3-fail`); no `unsafe` left in the war's host; the frame never waits for the war's
step (the fight's frame 6.54 ms median against 7.8 in the second pass); the war is drawn interpolated between its
60 Hz steps; the man on foot is the war's player both ways (written, not yet pictured); the TOMCAT's fire reaches
the war; the war's tracers on real rounds are streaks (not yet pictured); no structure, gun or full soldier is built
in play (all at load: `war3-fight`'s report); poses no longer freeze through a magnified sight; the battle camera
looks at the shooting.

Seen and not done (what each would take):
- **One TOMCAT per modex**: the war names each escort "VICTORY 2xx" (`AirView::name`); the model is one shared
  `build_tomcat_model(201)` (365 ms + 80 ms of meshes each). The cheap way: one model, its painted canvases drawn
  once per modex in use (a `Proto` per modex sharing the meshes, only the textures redrawn), built at load for 201 to
  212 or on first sight.
- **The island guns' static parts merged** (the other half of goal 6's first cut, to measure against the 250 m near
  range): a site's launchers and vans into one mesh a material, the yaw and pitch nodes kept (warmodel.rs's far-mesh
  merge already does the merging; it needs a "keep these nodes" list per gun kind).
- **The war's deck crew working the strike wing** (carrier.rs's crew posed from the war's deck events) and **the
  player's jets in the war's deck queue** (`deck_spot` and the rest): both need the deck owner's files.
- **Pause**: `WarThread::pause` waits for the controls agent's pause menu (one line in war.rs once it calls it).
- **The wheeled vehicles' guns** fly no rounds (drive.rs never calls `GunRounds::update`); then their `GunWorld` is
  the tanks' (warfoot.rs).
- **The screen's hit flash and the view's shake** when the war hits the man on foot (marine.js `Mr.hitFlash`): the
  on-foot view's owner.
