# Findings: ngc/native-ground (the ground vehicles in Rust, crate `ngc-ground`)

## Third pass (ngc/native-ground3, brief ground3.md; from ngc/native c37f5bf5)

### State (rewritten at every commit)
- Done and committed: goal 1 (golden for `WheeledPlay`, 2,010 calls), goal 2 (`play::armorplay` from armorcraft.js with a
  golden, 1,499 calls; one traced pair of records, see notes), goal 3 (armorstations.rs and armorsight.rs as rules;
  `ArmorPlay::render_tick` decides the sight picture), goal 4 in part (armor/lcm8.rs: LCM8 + lcmDeck, golden 100 %).
- Not started: armordelivery.js (landings / plan / the run-in), delivery.js, motorpool.js, wheeledplay's `V.traffic` /
  `V.auto` (goal 5). See "Third pass: left out".
- Nothing red; nothing half-edited. `cargo test -p ngc-ground` green (30 binaries), fmt / clippy clean, ngc-war and
  ngc-naval build, `node tools/golden/all.mjs ground/` 21 / 21 deterministic; workspace clippy clean.

### Third pass: status

| JS module | lines | Rust | golden cases | values | bit-identical | worst rel err | bench | status |
|---|---|---|---|---|---|---|---|---|
| units/armor/armorcraft.js (simulation) | 905 | src/play/armorplay.rs | 3 scripts, 1,499 calls (M60A3 every station: cold start, driving, pivots, low range, hatches, binoculars, chase view, gunner with turret power, stab run-up, lase, SABOT / HEAT / HEP, coax, sights; commander head out / buttoned up / .50 / override; the loader's own loading; the cab controls; cannon, shell, flak and missile hits to a cook-off; M113A2 swimming with vane / pumps / ramp, the .50, the benches, an order to the AI driver; M60A3 parked and driven on the sailing deck) | 883,255 state + 16,152 returns + 3,576 host calls / dice / armour dice | 99.826 % / 99.802 % / 100 % | 1.0 on a sprocket speed at 1e-14 (inside the 1e-12 floor); returns 1.1e-15 | - | **done** |
| units/armor/armorstations.js (rules) | 180 | src/armor/armorstations.rs | through the armorplay HUD (hover labels: 8 frames) | | | | | **done** (rules only) |
| units/armor/armorsight.js (rules) | 152 | src/armor/armorsight.rs, armorplay.rs `render_tick` | none (canvas drawing; a unit test of the read-outs and reticle) | | | | | **ported, not golden-tested** |
| units/armor/lcm8.js (LCM8, lcmDeck) | 238 (40 simulation) | src/armor/lcm8.rs | 3,000 deck points at 11 ramp angles + the table | 3,021 | 100 % | 0 | - | **done** |
| units/armor/armordelivery.js, units/wheeled/delivery.js, motorpool.js | 176 + 197 + 394 | - | - | - | - | - | - | not started |
| units/wheeled/wheeledcraft.js + cabin.js (simulation) | 608 + 199 | src/play/wheeledplay.rs | 5 scripts, 2,010 calls (M151A2 on the road, M35A2 on the sailing ALBATROSS, M151A2 into a parked jeep, Land Rover into the sea, Beetle on pad / HOTAS / racing wheel) | 765,831 state + 22,152 returns + 6,230 host calls / rounds / dice | 99.904 % / 99.968 % / 100 % | 7.4e-7 on a 1e-13 shaft speed (inside the 1e-12 floor); returns 2.6e-15 | tests/wheeledplay.rs (2 behaviour tests) | **done** |

### Third pass: notes
- **wheeledplay golden.** tools/golden/ground/wheeledplay.mjs drives the real `createWheeledCraft` under Node (THREE
  loads; the models are only built by `V.render`, which is not called: the cab's per-frame part, `C.update`, is called
  directly as render would). The craft's closure state (`occ`, `thrLast`, `padPrev`) and the module's racing-wheel
  reading are read through an instrument hook (`V.__hidden`). One record per call from outside: `frame` = `V.update` +
  `C.update` + `V.camera` + `V.hud`, plus idle, enter, exit, setSeat, key, click, look, spawnAt, canExit, exitSpots,
  aimAt, hurt, damage, afterWar. Before (omitted when it is the previous record's after) and after: the sim's
  `inputs()` + the pose outputs the craft reads, the driver, the damage model, the gun, the cab, `V.P`, every field of
  `V`. Host calls compared in order (say, feed, onEvent, crewHit, thump, boom, explode, unitLost, onFire, the push
  of another vehicle, cycleSeat, getInOut, key, onEnter, onExit, rideTick); the rounds a gun fires go to `GunRounds`
  and are compared as a list. Frames are sampled (the first 4 of a run, then a pair in every 12-100) plus every frame
  in which something happened. The extinguisher's 14 smoke puffs (70 dice, cabin.js line 145) draw from a generator
  of their own: drawing, not simulation.
- **Differences the golden showed between the port by reading and the JS** (all fixed): (1) `to_world` (exit spots)
  turned the seat's exit point by the full body quaternion; craft.js `toWorld` turns by `V.frame`'s yaw only (= -heading)
  and adds the height unturned: up to 0.8 mm, rel 9e-5. (2) The host calls `ctx.rideTick(dt, V)` (end of `update`),
  `ctx.onEnter(V)` and `ctx.onExit(V)` were never made (the trait had no methods for them). Everything else (765,831
  values of state over 2,010 calls) agreed within 1e-9 at the first run.
- **Changed by reading while there** (no value the golden sees): the cab's `C.update` (horn timer, lamps into the sim,
  the wheel change) ran inside `update`; in the JS it is `V.render`'s, so it is now `WheeledPlay::render_tick`, which
  the program calls for every vehicle within 260 m and the player's (an idle vehicle's horn timer and lamps too).
  `ctx.hintExtra(V)` added to the driver's hint (`WheeledHost::hint_extra`). The gunner camera's `_e.set(-0.06, 0, 0)`
  keeps the shared Euler's YXZ order (was XYZ; the same quaternion for an x-only rotation).
- `exit(&mut self)` became `exit(&mut self, w)` (it calls `on_exit`).
- **armorplay** (goal 2): ported by reading, then the golden: every value agreed within 1e-9 at the first full run (the
  first runs only showed loader gaps in the test: `stabMode` and the crew were not loaded by the old armorvehicles
  loader, now in tests/common/tankstate.rs; the AI driver's `revFrom`, undefined in the JS until it first reverses,
  is not compared). The exporter records `createArmorCraft` under Node (the meshes, interiors and stations build
  against the DOM stub; render is not called); closure state through an instrument hook (`D.__st`, `D.__env`,
  `D.__h`); the armour model's mulberry32 (a closure) counted by wrapping `V.armor.rand` and replayed in Rust by
  advancing `Mulberry32::new(7 | 11)`; the rounds in flight (`GN.shots`) and the AI driver loaded per record. The
  main gun's smoke, the MG muzzle flash's coin and a cook-off's turret tilt (armorcraft.js lines 420, 422, 425, 550)
  draw from a generator of their own. `setTimeout(bail, 600)` is a host call (`bail_later`).
- **The armour host** is `ArmorPlayHost: ArmorHost + GunneryWorld` (the gunnery's `ground` is `ctx.ground`; the craft
  wraps it in its own adapter for `Math.max(ground, 0)`, the houses as `solid` (`ArmorWorld::house_solid`, new) and
  the crew's TARGET / MISSED calls). The shared armour world is handed in as `ArmCtx`.
- **Golden sizes**: wheeledplay.json.gz 2.9 MB, armorplay.json.gz 3.5 MB (one full state per record; frames sampled).
- **Traced, outside 1e-9 (a tolerance exception to list):** armorplay_golden `m60#345` and `m60#347` `IN.trav` (rel 1.0e-7,
  1.3e-7). The gunner's power control handle: `IN.trav = -handle(wrap(aim.yaw - cur.yaw), 6, 22.5 deg)` with `cur.yaw`
  = `atan2` of m60a3.js `turretDir` (`Math.sin` / `Math.cos` of the line of sight). Traced: the JS's sight direction
  z component is -0.6170744887110491, the port's -0.6170744887110493 (sin / cos, libm against V8); atan2 of the port's
  vector in Node gives the port's `cur` exactly, so the ulp is the sine's. `cur` differs by one ulp (0.9018586786447008
  against ...007); the aim error is 6.7e-10 rad, so the cancellation makes that 1.6e-7 relative and `|r|^(1/1.6)` keeps
  1.0e-7. The command feeds the turret drive in the same step, where it is 1e-5 of full rate: the turret's state after
  that step and every later record are inside 1e-9. The test reports the six handle commands on their own line and
  fails on any mismatch but these two records. Would vanish with V8's sine.
- **Sound** (goal 2): armorcraft.js's one-shots (`snd()?.mainGun()`, `mg`, `loaded`, `impact`, `click`, `hatch`)
  are queued in `ArmorPlay::sounds` (`ArmSound`) for the program to drain into ngc-audio's armoraudio; not golden
  (the JS has no audio under Node).

### Third pass: the M60A3 / M113A2 per frame through armorplay (what the program does)
- **Builds once:** `ArmorWorld::new(pads, holes, trees, sea, rock)` (the war's island), one `ArmorPlay::new("m60" |
  "m113", id, craft_id, rnd)` per vehicle, `spawn_at(ctx, host, x, z, yaw, hot, rnd)`. The host (`ArmorPlayHost:
  ArmorHost + GunneryWorld`, on the war) answers terrain / ships / decks / roads / items / bounds, the war's hit
  interface for the rounds, `ctx.ground` / `isWater`, and takes the messages, wounds, losses and effects.
- **Fills each frame:** `ArmorInput { keys (held: KeyW/S/A/D, arrows, Space, ShiftRight / ShiftLeft, KeyG), pad, fire
  (mouse button), hotas (CTL.state: source, stick, hasPedals, rudder, throttle, brakeL / R, actions.fire / pickle,
  pressed.missile), hw_on }`; key edges into `key(h, code)`, mouse deltas into `look`, clicks on the station's
  controls into `click(h, id)` (`cockpit_ids(active)` lists them; `Stations::label_of` names them), seats through
  `enter` / `set_seat` / `exit` / `can_exit` / `exit_spots`, orders through `order` / `crank_up`, war damage
  through `hurt(h, amount, why, at, dir, rnd)`.
- **Calls each frame, in order:** the player's vehicle `update(ctx, h, dt, &input, rnd)`, every other one
  `idle(ctx, h, dt, rnd)`; after the war moved the ships `after_war(ctx, h)`; `camera(ctx, h, dt, view.locked, rnd)`
  -> `ArmCam { pos, quat }` (driver's eye or head out; gunner's sight head looking down the line of sight with the
  hull's up, or his station; commander in the M19 cupola head out, looking about inside, or on the M28 sight; the
  M113's TC behind the M2, or facing aft inside; loader; troops on the bench or in the cargo hatch; chase: orbit,
  look at the hull + 0.12 rad over, and the gun laid on the camera's centre by a terrain raycast); `fov(active, ck)`;
  `hud(h, active)` -> line / hint / weap / fuel / fuel_label; `render_tick(ctx, h, active)` -> the sight picture
  (`SightOverlay::Sight { tts, fov, note }` drawn with armorsight.rs's reticle and read-outs on `v.m60()`, `Binos`,
  `Chase { point, ready, label }`); drain `sounds`.
- **Reads for drawing:** `v` (`Veh::M60`: az, el, gun.recoil, mg50.az / el, power, sight, tts_*; `Veh::M113`: mg.az / el,
  ramp, vane), `fm()`: pos, q, origin(), `wheel_travel`, track_pos, dmg.thrown, soil, water; `hatch` (driver, loader,
  cupola, cargo), dead / why / wreck_t / burning, view, station, inside_cam, seat, binos.
- **Sound (ngc-audio armoraudio `ArmorIn`):** w = `fm.eng.w`, running = `fm.eng.running`, load = `fm.eng.load`,
  starter = `fm.ctl.starter`, brake = `fm.ctl.brake`, range = `fm.range`, spr = `fm.spr`, sprocket_r = the spec's
  sprocket radius, pitch = `fm.out.pitch`, load_t = `fm.load`, mass = `fm.mass`, yaw_rate = `fm.out.yaw_rate`, fwd =
  `fm.out.fwd`, speed = `fm.out.speed`, depth = `fm.water.depth`, pos = `fm.pos`, hyd_p / az_rate / el_rate / gyro =
  the M60A3's (None for the M113); the one-shots from `sounds`.
- **What a golden covers:** everything above but `render_tick`, `sounds`, `stow`, `crank_up` alone, `avatar`,
  `bounds`, `landed` / `detect`, `menu_note` and the service-point repair (no service point in the stub world).

### Third pass: left out, and why
- **armordelivery.js** (176): `landings(I, toward)` and `plan` are terrain searches that are pure but need the
  landing hards (landinghard.js, naval) and the ground host's `beach`; the run itself moves the LCM-8's mesh as an
  armorworld platform, its naval damage model (navaldamage.js, ngc-naval, which depends on this crate) and the
  vehicle's `order`. Next agent: port `landings` / `plan` with the hards as a trait, then the run with the boat as an
  `ArmPlatform`. **delivery.js** (197: the CH-46 sling and the LCM run-in of a wheeled vehicle) and **motorpool.js**
  (394: the fleet's spawn / delivery / traffic around THREE meshes): not started (time). **wheeledplay `V.traffic` /
  `V.auto`** (goal 5): not started.
- armorsight.js's canvas drawing and the thermal re-render, armorstations.js's hit boxes, hover frame, plates and crew
  figures, armorcraft.js's model / crew figure posing, damage effects, exhaust / dust / wake: renderer.

## Second pass (ngc/native-ground2, brief ground2.md; from ngc/native 4cef511e)

### State (rewritten at every commit)
- Done and committed (head: see `git log -1`): goals 1, 2, 3, 5 whole; goal 4 for the wheeled vehicles
  (src/play/wheeledplay.rs, behaviour tests only). Every new golden passes; `cargo test -p ngc-ground` all green
  (26 test binaries), fmt and clippy clean, ngc-war / ngc-naval still build against the crate.
- Not started: goal 4 for the tracked vehicles (armorcraft.js -> src/play/armorplay.rs), goal 6 (delivery.js,
  armordelivery.js, lcm8.js), motorpool.js and vehicle.js (see "Second pass: left out").
- Next, in order: armorplay.rs (armorcraft.js `readDriving`, `readTurret`, `step`, `crewProc`, `onEvent`, the
  stations); then a golden for wheeledplay's controls (`readDriver` / `buttons` / `key` over a key script, the sim
  state fed in per frame); then goal 6.
- Nothing red; nothing half-edited.

### Second pass: status

| JS module | lines | Rust | golden cases | values | bit-identical | worst rel err | bench | status |
|---|---|---|---|---|---|---|---|---|
| game/js/ground.js + platform.js | 438 + 73 | src/root/ground.rs, platform.rs | 2 scripts (worlds 'interior' and 'parts'), 13,597 ops: sample, floor, deckH, stairAt, platVel, collide, pushBox, pushCircle, treeHit, ladderWorld / ladderAt, clearView, carry / settle on moving ships, clearAt, deckSpot(s), motorPool, beach, spawns, addTrees / removeTrees, removeCollider, sinking | 64,702 | 99.964 % | 1.0e-13 (sin / cos) | - | **done** |
| units/wheeled/wheeledenv.js | 163 | src/wheeled/wheeledenv.rs | 72 frames + 2,880 env queries (ground, water, collide) on 24 spots | 43,590 | 100 % | 0 | - | **done** |
| units/wheeled/wheeledworld.js | 102 | src/wheeled/wheeledworld.rs | 160 near + 4 parkedCars along a drive (village s3_0, hamlet s3_1) | 3,405 | 100 % | 0 | - | **done** |
| units/armor/armorworld.js | 279 | src/armor/armorworld.rs | 1 script, 3,390 ops: terrain lattice, roadCell, prep / height / surface / water / obstacles, raycast, fell / addTrees / removeTrees, flush, carry / settle of an M60A3 hull on a moving carrier and a landing craft | 10,988 | 100 % | 0 | armorgamebench **20 / 20** (every printed number Node's) | **done** |
| units/wheeled/vehicleguns.js | 90 | src/wheeled/vehicleguns.rs | 600 frames, an M60 and an M2 firing (194 rounds, 58 hits), dice replayed | 22,469 | 100 % | 0 | - | **done** |
| units/armor/armorgunnery.js | 78 | src/armor/armorgunnery.rs | 500 frames, 70 shots of every round (M735, M456, M393, M80, M2AP), dice replayed | 35,608 | 100 % | 0 | - | **done** |
| units/wheeled/wheeledcraft.js + cabin.js (simulation) | 608 + 199 | src/play/wheeledplay.rs | none | - | - | - | tests/wheeledplay.rs (2 tests, behaviour) | **ported, not golden-tested** |
| units/armor/armorcraft.js (simulation) | 905 | - | - | - | - | - | - | not started |

### Second pass: notes
- **Shape.** ngc-war and ngc-naval depend on ngc-ground, so the hosts here are traits the program implements on the
  war, the zone and the naval models: `root::ground::GroundWorld` (ground.js's `ctx` + `war` + the ship models'
  `interior` / `parts`; the `GR.addSurface` / `addFloor` / `addColliderSource` / `addStairs` functions are trait
  methods because they read the world's own state, `ngc_world::solid` and the road net), `platform::PlatHost`,
  `wheeledenv::WheeledWorld: GroundWorld` (o.world), `armorworld::ArmorHost` (+ `ArmPlatform` for the LCM-8),
  `vehicleguns::GunWorld` and `armorgunnery::GunneryWorld` (the war's hit is an associated type: `ngc_war::tick::HitT`
  in the program), `play::wheeledplay::WheeledHost: WheeledWorld`. Ships and platforms are ids; an armorworld
  platform's id has `PLAT_BIT` set.
- `shipPointY` (seamotion.js) is copied into root/ground.rs (`TODO(ngc-naval)`: ngc-naval has it but depends on us).
- **wheeledenv's `yNow()`** reads `V.sim.pos[1]` live; vehiclefm.js moves `pos` only at the end of a step
  (`updatePose`), so `VehicleEnv::y` is taken once before `sim.step` / `placeOnGround`: the same value.
- **wheeledenv `others`**: the JS hands the other vehicle's def object as the collision id; here `"def:<id>"`
  (wheeledplay parses it back for `bump`).
- **wheeledworld golden** calls net.js `ensure(x, z)` before each query (the game's chunk streamer has done it by the
  time a vehicle drives there; without it `settlementsNear` finds nothing). No zone items (main.js's `world.zone`).
  Only kerbside cars occur on that drive (no drivable garden car).
- **armorworld**: the lattice is a `Float32Array` (`HV`); the f32 rounding swallows the last-bit sin differences, so
  everything is bit-identical. The carry/settle records set the hull's state (not stepped), so the platform code is
  compared exactly.
- **The goldens share one stub world** (tools/golden/ground/_support/groundworld.mjs <-> tests/common/groundworld.rs);
  wheeledenv / vehicleguns rebuild ground.json's 'interior' world from that golden's input.
- **wheeledplay** (goal 4, wheeled): ported by reading, not golden-tested; the layers under it are (vehiclefm,
  driver, damage, wheeledenv, ground host, guns). tests/wheeledplay.rs: an M151 from HOME's motor pool (get in, I
  starts it in < 3 s, W to 22 km/h in 4 s, S stops it in 1.1 s, the gunner's M60 fires 10 rounds in 1 s, the exit
  spots), an M35 parked on the ALBATROSS sailing 8 m/s and turning for 10 s (still aboard, 1 mm slip, asleep).

### Second pass: JS defects carried
- armorworld.js `AW.carry` / `settle`: the host's `st = {}` has no `yaw`, so platform.js's `o.yaw += dyaw` makes it
  NaN (unused by armorworld). Kept (the tests start `Rider::yaw` at NaN).
- armorworld.js houses: a house's id is `'house' + hgrid.size`, the number of grid CELLS so far, not of houses (ids
  repeat or skip). Kept.
- platform.js `settle`: a ship found by `shipAt` is taken without the `alive` check (a landing craft marked `gone`
  is boarded again on the next settle). Kept.
- ground.js `extra` colliders: `c.hl ? pushBox : circle` treats a box with `hl` 0 as a circle with `r` undefined.
  Kept (`Collider::hl` is an Option, 0 / NaN = circle).

### Second pass: left out, and why
- **armorcraft.js** (goal 4, tracked): not started (time). What the program can assemble today for an M60A3: see the
  report's list (the vehicle, ArmorWorld + ArmorEnvView, TrackDriver, Gunnery, AW.carry / settle all ported).
- **motorpool.js** (394): the fleet's spawn / delivery / traffic glue around THREE meshes, delivery.js and the
  war's carrier; its pieces are ported (wheeledenv, wheeledworld, vehicleguns, the craft). **vehicle.js** (188):
  `createVehicleCraft`, the THREE craft glue of the old test car. **delivery.js, armordelivery.js, lcm8.js** (goal 6):
  not started.
- Renderer / sound / DOM (the program's): models, interiors, cab hit boxes, the driver's legs, figures, far LOD,
  dust / spray / exhaust / fire particles, wipers and lamp sprites, tracer geometry (`GunRounds::tracers` gives the
  streaks), audio (`GunRounds::shots`, the hosts' `audio_impact` / `thump` / `boom`).
- In wheeledplay: the WORLD traffic (`V.traffic`) and the test autopilot (`V.auto`), the fleet's `ctx.commandeer`,
  `onEnter` / `onExit`, `rideTick`, the cab's extinguisher / wheel-change smoke particles.

### Second pass: requests for ngc-core / the workspace
- None needed. `shipPointY` is copied (see above): if ngc-naval ever stops depending on ngc-ground, call its copy.

## First pass (ngc/native-ground)

Brief: docs/ngc1980/native-briefs/common.md + ground.md. Branch ngc/native-ground from ngc/native 6ad0bfec.
Exporters: tools/golden/ground/*.mjs (`node tools/golden/all.mjs ground/`); goldens native/golden/ground/;
tests `cd native && cargo test -p ngc-ground -- --nocapture`.

## Status

| JS module | lines | Rust | golden records | values | bit-identical | worst rel err | bench checks | status |
|---|---|---|---|---|---|---|---|---|
| units/wheeled/tyre.js | 167 | src/wheeled/tyre.rs | 1,603 single `tyreStep` calls (7 tyres x 9 surfaces, dry / wet / friction-scaled) + 1,624 chained steps (one from each state) + 342 points of mf / mfSlope | 49,089 | 99.9 % | 4.2e-16 | (in wheeledbench) | **done** |
| units/wheeled/m151.js, m35.js, civilian.js (tables) + vehiclefm.js `prepareSpec` | 105 + 107 + 203 | src/wheeled/spec.rs, vehiclefm.rs `prepare_spec` | 6 vehicles | 2,267 + 607 | 100 % (EXACT on the tables) | 0 | - | **done** |
| units/wheeled/vehiclefm.js | 847 | src/wheeled/vehiclefm.rs | 1,464 one-frame steps in 72 runs (all six vehicles) + 10 API calls, 3,169 event / dice values | 592,338 + 1,796 + 3,169 | 99.62 % (API, events, dice 100 %) | 4.8e-1 on a 1e-13 residual (inside the 1e-12 floor); 1.2e-8 on one solver impulse, see below | (wheeledbench next) | **done** (one traced value, see below) |
| units/wheeled/vehicledamage.js | 196 | src/wheeled/damage.rs | 840 scripted calls (302 hits of every kind, 92 blasts, punctures, extinguish, repair, setOccupant, 70 onEvent crashes / rollovers / hydrolocks, 248 updates with leaks, fires, overheating) on 4 vehicles, dice replayed; + the damage state through 300 vehiclefm records | 77,853 + 2,992 events / returns / dice | 99.999 % (events 99.93 %) | 1.1e-15 (pow in the blast falloff) | wheeleddmgbench 18 / 18 | **done** |
| units/wheeled/driver.js | 218 | src/wheeled/driver.rs | 562 driver.update calls (6 vehicles, auto / semi / manual: launches, shifts, the non-synchro first, reverse, hill start, wheelspin, the manual gate) + 300 aiInput + 185 unsticker + 426 follower calls (loop, open path, gap ahead) | 18,640 + 7,894 | 100 % | 0 | (in wheeledbench) | **done** |
| units/wheeled/wheelinput.js | 64 | src/wheeled/wheelinput.rs | WHEEL_ID on 454 ids, parseAxes on 23 strings, 17 read() scripts (177 reads, state carried) | 8,297 | 100 % (EXACT) | 0 | wheelinputbench 14 / 14 | **done** |
| units/wheeled/index.js (pure half: makeTerrainEnv, createWheeledSim, the registry) | 83 | src/wheeled/index.rs | through the vehiclefm records (lumpy ground at every LOD, placeOnGround) | | | | (in wheeledbench) | **done** |
| tools/wheeledbench.mjs | 439 | tests/wheeledbench.rs | - | - | - | - | **65 / 65**, Node's numbers (below) | **done** |
| units/armor/trackfm.js | 807 | src/armor/trackfm.rs | 945 one-frame steps in 54 runs (M60A3 and M113A2: every bench scenario + damage, thrown track, frame times, dt <= 0), 80 event values | 324,242 | 99.73 % (events 100 %) | 1.7 on a near-zero track position (inside the 1e-12 floor) | (tankbench next) | **done** |
| units/armor/m60a3.js, m113.js (the trackfm `P` tables: running gear, suspension, engine, converter, transmission, hull probes, buoyancy columns) | 425 + 201 (tables part) | src/armor/params.rs | through the trackfm records | | | | | **done** |
| units/armor/testground.js | 121 | src/armor/testground.rs | through the trackfm records (the bump course, the trees, the ford) | | | | (in tankbench) | ported; own golden next |
| units/armor/armorballistics.js | 163 | src/armor/ballistics.rs | 5 fire tables (every row), 33 table look-ups, 30 penAt, 30 stepped flights, both armours' plates and components, 600 traces, 8 scripts of 40 hits (dice and health carried) | 8,130 + 15,792 | 99.96 % (hits 100 %) | 4.7e-16 | (in tankbench) | **done** |
| units/armor/armordamage.js | 92 | src/armor/armordamage.rs | through the vehicle records (wheels shot away -> thrown, final drives, stabiliser, leaks, oil) | | | | armordmgbench next | **done** |
| units/armor/m60a3.js createM60A3, m113.js createM113 (the vehicles: turret, stabiliser, fire control, loader, guns, fire, ramp, vane, troops) | ~210 + ~70 | src/armor/m60a3.rs, m113.rs | 367 vehicle frames in 11 runs (turret, cold start, stabiliser on the bumps, the range with laser and computer, coax and .50, fire and Halon, damage, the M113 swimming, ramp, troops) | 158,653 + 503 events / dice | 99.74 % (events 100 %) | trackPos near zero (floor) | (tankbench next) | **done** |
| units/armor/armordriver.js | 173 | src/armor/armordriver.rs | 458 `update` calls in 9 AI runs on the test ground (avoidance round hulks and trees, jams and backing off, pivot, creeping round, a loop, reverse, stop, a dead engine, pushing trees, a hill) | 17,890 | 99.93 % | 3.9e-16 | (armorgamebench needs armorworld.js) | **done** |
| units/armor/armorenv.js | 41 | src/armor/armorenv.rs | 7,154 grid points (surface, water) | 14,308 | 100 % | 0 | - | **done** |
| game/js/damage.js (the helicopter's component damage) | 88 | src/root/damage.rs | 6 scripts of 120 calls (hits, fires, updates, extinguisher, switches, repairs), dice replayed | 20,132 | 100 % | 0 | - | **done** |
| tools/tankbench.mjs | 284 | tests/tankbench.rs | - | - | - | - | **73 / 73**, every printed number Node's | **done** |
| tools/armordmgbench.mjs | 63 | tests/armordmgbench.rs | - | - | - | - | **18 / 18**, every printed number Node's | **done** |

## Notes per module

### tyre.js
- Pure: one call per row. The rows reach every branch: no load (`!(Fz > 0)` incl. a negative load), standstill
  (the low-speed damping and its cap), locked wheels, spin, sideways slides, flats, deep ruts (the bulldozing force),
  camber, the deflection clamps. The surfaces come as vehiclefm.js hands them over: the table's, their wet copies
  (`WET_OF`) and friction-scaled copies (`SCALED`).
- `peakB`'s cache (`_B`, keyed by C * 1000 + E) is a pure function of the key (no two surfaces share a key): kept as a
  per-thread table for speed; it cannot change a result.
- The differences that are not bit-identical are all downstream of `Math.sin` in `mf` (libm against V8's glibc copy).

### vehiclefm.js
- Each record is ONE frame (`S.step`) from a recorded JS state. `before` is what a step reads: the body (q, cgw, vel,
  w, L, cgb, mass, inertia), the drivetrain shafts (`solver.w`), the closure's clutch impulse `lamClutch` (it feeds
  the gearbox loss row of the next substep), the substep and probe count, the leftover `mu` of the two ground-query
  objects (an env that does not write `mu` leaves the last value: kept, `gout` / `gout2` persist in the Rust sim), the
  engine's slow states (running, crank, wet, misfire, boost, temperature, `runT` which `reset` never clears), fuel,
  air, battery, odometer, the event cooldowns and the events raised between frames, the damage model's state, and per
  wheel the strut travel and rate, last penetration, contact, lateral link force, spin angle and tyre deflections.
  A wheel in the air keeps its last contact's outputs (camber, toe, contact velocities, tyre outputs); those are in
  `before` too so the comparison of `after` is complete. `after` is everything the step writes. The JS state is read
  through a load hook (tools/golden/ground/_support/wheeled.mjs; nothing in the arithmetic changes).
- The runs are tools/wheeledbench.mjs's, shortened, for all six vehicles, plus walls (impacts into the damage model),
  a moving deck with wind and a hot day at four frame times, a rollover onto the hull points, gear grinds, reverse,
  the handbrake, an empty tank, the dev ground's bump course and the lumpy terrain at the three levels of detail. The
  grounds are data (`desc`) both sides build the same way (tests/common: flat, grade, tilt table, pond, split mu,
  ledge, step, wall, lumpy = index.js `makeTerrainEnv`, the dev ground = game/dev/vehicle-ground.js ported as a test
  helper). The dice (`Math.random`: misfires, the damage model) are recorded per step and replayed; the test fails on
  a draw too many or too few. Negative zeros in `before` and `ctl` are listed by path and restored.
- API calls (reset, placeOnGround, setLoad, launch, impulse, transport, setLod) are recorded as ops on the full state:
  100 % bit-identical.
- **The one value outside 1e-9, traced (not a port difference):** `spragTq` in one record (m35/side-trip-15 #6),
  9.21047245337735 against 9.210472561861764 (rel 1.2e-8). It is the sprag row's impulse / h, an OUTPUT of the
  drivetrain solve; it does not feed back. Traced substep by substep against the JS (a dump of `solver.w` before and
  after each solve from both builds): substeps 0-7 identical; at substep 8 one wheel's pre-solve speed differs by
  exactly one ulp (-0.1270178463441909 against -0.12701784634419094: its tyre force went through `Math.sin` in
  tyre.js `mf`, libm against V8). The solve is near-singular there (all wheels locked, the transfer and sprag rows
  redundant, the 1e-9 diagonal regularisation): a 1-ulp change of the gearbox shaft speed moves `spragTq` by 1.7e-7
  (measured). Every state value of that record is within 1e-9 and the next record is too. The test reports
  `clutchTq` / `spragTq` on their own line and names this one record; any other mismatch there fails it.
- `SCALED` (friction-scaled surfaces): JS DEFECT CARRIED, see below. A process-wide cache in the JS; a per-thread
  cache in Rust (each test is its own thread, like a fresh Node process).

### The benches
- **wheeledbench 65 / 65** (tests/wheeledbench.rs, 16 tests, 10 s with 4 threads; Node 37 s). Every printed number is
  Node's except: the fire run's fuel left (62.2 against Node's 62.4 L: Node's dice are unseeded `Math.random`, a
  mulberry32 here), the LOD timing line (machine time), and the AI M35 on the bump course (times 78 79 78 82 74 s
  against Node's 78 79 77 81 73 s): an 80 s free run of the AI through logs and a kerb, where a one-ulp difference
  from a sine grows; the one-frame goldens of the same run (m35/bumps-*) pass, worst speed gain 1.28 g on both.
- **wheeleddmgbench 18 / 18** (tests/wheeleddmgbench.rs): the bench's own seeded dice (damagecore `seeded(5)` =
  mulberry32), every number Node's.
- **wheelinputbench 14 / 14** (tests/wheelinputbench.rs).
- **tankbench 73 / 73** (tests/tankbench.rs, 5 tests, 2 s; Node 13 s): every printed line identical to Node's
  (static, road, range, reverse, gradients, side slope, steps, trenches, steering, soft ground, the fords, the M113
  swimming, the turret and stabiliser, the gun and the game armour table, the hygiene checks).
- **armordmgbench 18 / 18** (tests/armordmgbench.rs): every printed line identical to Node's.
- **armorgamebench**: needs armordriver.js and armorworld.js (next). **unit-groundbench**: not portable from this
  domain: it builds infantry soldiers (units/infantry/soldier.js, Sol's) and the RUNAWAY strider / hover tank / MBT and
  the ground war's mbttrack.js (the war domain); its M113 / M60A3 / wheeled checks run on ported code.

### driver.js, wheelinput.js
- driver.js: one call per record from the driver's state (its persistent ctl object, the steering wheel, shift
  timers, the launch engagement, the reverse latch) and the part of the sim it reads; 100 % bit-identical.
- wheelinput.js: `WHEEL_ID` is a regular expression; the workspace has no regex crate, so the pattern is written out
  (`wheel_id`: ASCII case folding as JS's /i without /u, `\b` as JS's ASCII word boundary, `.` stopping at line
  terminators); 454 ids agree. An axis index is a JS number (an override may name 1e23), so `Axis::i` is f64.
  The pad object's identity (the reader re-learns when it changes) is `Pad::uid`, given by the host.

### trackfm.js
- Each record is ONE frame (`sim.step`) from a recorded JS state: the hull, the drivetrain (engine, turbine,
  sprockets, the selected range, the shift timer, the automatic's gear, the lock-up latch), the engine's slow states
  (crank, fuel, injection, the start-up grace which `reset` never clears), damage, the water state, soil sinkage and
  its low-passed load and slip, per roadwheel the travel, the damper's last raw position (undefined after a reset) and
  the edge flag, the shear displacements of every contact (wheels, the bottom-run gaps, the ~100 envelope / hull
  contacts written sparsely), the gun muzzle probe (m60a3.js moves it every frame), the closure's rate-limited event
  clock, the knocked-down obstacles and the last obstacle list (it persists when the env has no obstacles). The
  outputs a frame that does nothing keeps (dt <= 0) are in it too.
- The runs drive the sim through m60a3.js / m113.js (they set the controls each frame), so the records carry what
  the vehicles really ask of it. Grounds are data (`desc`); the test ground is the crate's port of testground.js.
- Not ported: `sim.debug` / `sim.dbg` (per-contact-type force sums for the dev page). `env.normal` fills a fresh
  [0, 1, 0] here where the JS fills a shared array (an env that writes only part of it would differ; no env does).

## JS defects carried
- trackfm.js `reset`: the engine's start-up `grace` timer and `crank` are not reset (a reset during a start keeps
  them); the wheels' `hp` and the soil table's state too (deliberate: damage persists). Kept.
- trackfm.js `water`: `env.water` returning null at a column (but not at the hull origin) counts as height 0 in
  the arithmetic (JS null -> 0); `undefined` gives NaN. Kept: `TrackEnv::water` returns None for null, Some(NaN)
  for undefined.
- vehiclefm.js `SCALED(s, k)`: the cache key is `s.name + ':' + Math.round(k * 100)`. (1) A wet surface and the dry
  one of the same name share the slot (whichever comes first wins, so a wet tarmac with a grip multiplier can come out
  dry, or the other way round); (2) two multipliers that round to the same percent share the first one's friction.
  Ported as it is (`vehiclefm::scaled`). No golden run reaches either case (the tilt table's mu 2 is the only
  multiplier the bench uses).
- vehiclefm.js `engineTorque`: `e.runT` is never reset by `reset()`, so a vehicle reset with its engine off and
  started again keeps the previous run's time (the stall rule `runT > 0.8` applies at once). Kept.
- vehiclefm.js `systems`: `S.worldPoint` for the intake and ignition uses `S.pos` from the previous frame's pose (the
  pose is updated after `systems`). Kept.

## Not ported, and why
- **Goal 1, wheeled breadth.** `vehicleguns.js`: `createMountedGun` (rate, belt, reload, gaussian dispersion from
  `Math.random`) is small and pure but `createGunRounds` is THREE line segments + the war's `hitTest` / `damage` /
  `deckY` and the ground host's `treeHit`: port both with the war's interface (war domain) and the host. `delivery.js`
  (the CH-46 sling / LCM-8 run-in of a vehicle, 197 lines) and `motorpool.js` (394) drive THREE meshes, the war's
  carrier, rotor sounds and ngc-air's sling: game glue; their simulation pieces (the sling, the driver, the follower,
  the vehicle sim) are ported. `wheeledworld.js` needs the WORLD layout items (`townItems`, `farmItems`,
  `roadGraph`, `roadPoint`, `world/parked.js`): next once those are in ngc-world. `wheeledenv.js` needs the ground
  host (`GR.collide`, `GR.pushBox`, `GR.sample`, `GR.deckH`) = ground.js. The `*trace.js` files are blueprint
  polylines for the model fitting (model milestone).
- **Goal 2, tracked breadth.** `armorgunnery.js`: the shells fly on the ported armorballistics flight model, but every
  frame hits the war (`war.hitTest` / `damage` / `blast`), `fx` and audio; needs the war's interface.
  `armorworld.js` (279: cached Catmull-Rom terrain, decks, platforms via platform.js, surfaces, obstacles from the
  WORLD items and war structures) and with it `armorgamebench.mjs`: next (pure, a few hundred lines; platform.js is
  73). `lcm8.js`, `landinghard.js`, `armordelivery.js`: the landing craft's spec / deck function are pure but live
  beside THREE meshes and the naval damage model; port with the naval domain. `armorsight.js` (canvas overlay and the
  thermal shader) and `armorstations.js` (THREE hit boxes, crew figures) are renderer / UI: the ranging and lead rules
  are m60a3.js's `solve`, ported.
- **Goal 3.** `game/js/ground.js` (the on-foot / vehicle ground host: `GR.floor`, `GR.clearView`, colliders,
  decks, platforms; merged from ngc/native 85d2e789 with the qa-sweep's camera floor / clear-view / near-plane change)
  and `game/js/vehicle.js` (`createVehicleCraft`: the THREE craft glue) are not started.
- **unit-groundbench.mjs**: builds infantry soldiers (Sol's domain) and the RUNAWAY / ground-war units (war domain).

## Left for the renderer and model milestones
`*model.js` (m151model, m35model, civmodel, lcm8model, m113model, tankmodel), `modelkit.js`, `interior.js`,
`cabin.js`, `tankinterior.js`, `mggeo.js`, `armorloft.js`, `wheeledaudio.js`, `armoraudio.js`,
`wheeledbake.js`, `wheeledcraft.js` / `armorcraft.js` (input, camera, HUD wiring around the ported sims),
`armorsight.js`, `armorstations.js`, index.js `createWheeled` (model + interior + `sync`), testground.js
`gridLines`, trackfm.js `sim.debug`.

## Requests for ngc-core / the workspace
- None needed. Local helpers: JS `||` / `??` on numbers are small inline functions per module; the regex of
  wheelinput.js is written out (no regex crate wanted).

## Notes for the next agent on this domain
- (First pass; its "do first" list is done by the second pass: start from the second pass's State block above.)
- The record shape for a stepped sim (`inputs()` / `full()` in tools/golden/ground/_support/*.mjs): an output that a
  step does not always rewrite (a wheel in the air, a frame with dt <= 0, `R` before the first substep) must go into
  `before`, or the replay compares it against the fresh object's default. Missing `undefined` fields are modelled as
  NaN / Option and written as null.
- The drivetrain LCP of vehiclefm.js amplifies a last-bit tyre-force difference ~1e9-fold into the impulse of a
  redundant row (see vehiclefm.js above): if a new record shows a `clutchTq` / `spragTq` outlier, trace it the same
  way (dump `solver.w` per substep from both builds) before calling it anything else.
