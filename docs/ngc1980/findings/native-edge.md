# Findings: edge-case sheets for every unit (ngc/native-edge1, brief native-briefs/edge1.md)

### State (rewritten at every commit)
- Done, committed: the tool (`native/tools/stress/`, showcase.rs edge1 block); 17 units' sheets (82 JPEGs, 15 MB in
  `docs/ngc1980/evidence/native-edge/`) with notes under every picture; the roster's 19 and the SR-71's 14 owed
  pictures; the ranked faults below (first wave 10 each + the fifteen worst; second wave by unit). Last run 21:48 (the
  F-14A's final retake); no batch is running.
- Single frames: `/mnt/c/Users/jayjay/NGC-1980-edge/shots/` (1920x1080), logs and status.tsv beside them.
- Next (for whoever follows): brief the fixes unit by unit from the lists; retake a unit with `sheet.sh <unit>`; the
  framing misses noted under some pictures want their views re-aimed (the Huey's cabin and door-gun views already are).

## How to take a sheet (goal 1)
```
native/tools/stress/sheet.sh <unit> [set|all] [view] [--no-build]    # pictures, then the contact sheets
native/tools/stress/batch.sh [--build] <unit> <unit> ...             # several units, one after the other
node native/tools/stress/sheet.mjs <unit> [set ...]                  # the contact sheets again (after editing notes)
```
- **One run a unit.** `views.mjs` gives every state of the unit its own copy: `--show <unit> --show-pose <p0;p1;...>
  --show-seq <file>` builds one copy a pose on the same spot (all hidden but the one a view is of: `@<i>` in the view
  file; `EDGE_SPLIT=1` goes back to a run a state). The showcase then walks the camera through the file's views, holding each 75 frames (the exposure settles) before its screenshot
  (`showcase.rs`, `run_seq`). A run costs its start-up; a view costs about a second. Every run goes through
  `tools/win-run.sh` (its lock, its idle-keyboard wait, its hold for the user's games); its log is checked for
  `wgsl|naga|ERROR|Validation|panicked` and the count goes into `logs/status.tsv` with the pictures found.
- **Where things land:** `%USERPROFILE%\NGC-1980-edge\shots\<unit>--<set>--<view>.png` (1920x1080), `...\logs\`,
  `...\seq\`; the sheets in `docs/ngc1980/evidence/native-edge/<unit>-<set>.jpg`.
- **A unit's .views file** (`native/tools/stress/<unit>.views`): `unit` (the `--show` name), `length` (for `1.5L`),
  `centre` (what orbits look at, model axes from the ground), `state <name> <pose> [unit]`, then one line a view:
  `<set> <view> <state> eye <az> <dist>` | `orbit <az> <el> <dist>` | `g|m|w x y z tx ty tz [fov [near]]` | `- file
  <repo path>` (a reference shown beside the renders), and `-- caption`. Sets: `turn`, `close`, `move`, `lod`,
  `seat`, `ref`, `owed`. Camera frames: `g` model axes from the ground under the model's origin, `m` the model's
  own frame (its eye points as the crates give them), `w` world metres.
- **What is wrong under each picture**: `<unit>.notes`, lines `<set>/<view>: text`; `sheet.mjs` prints them in orange.
- **The pose keys** every unit takes: `lod=<i>` (level `i` of every THREE.LOD first), `rk=<i>` (RenderKit's ranged
  level `i` drawn at every distance, the others never), `burnt=1` (the ground kit's `char_model` on the whole
  model). The rest are each unit's, documented on its build function in `showcase.rs` (edge1 block); a key the build
  never read is logged as `pose keys not used (states this unit cannot be put in)`. The log also gives the model's
  bounds (span, height, length) and its THREE.LOD levels: a measure to hold against the reference table.

### How to add a unit (goal 5)
1. If the program has no showcase row for it: a build function in `showcase.rs`'s edge1 block that builds the model as
   its host does (markings drawn, crew attached) and reads its look structure from `pose()`, and a row in `UNITS`
   with `ground: f64::NAN` (its lowest point stands on the pad) or a `Place::Water`.
2. `<unit>.views`: `length` and `centre` from the bounds line of a first run (or a probe of `measure::Soup`), the
   states, the six sets. Eye points from the crates (`HUEY_EYE`, `teye()`, `jeye()`, `TANK_*_EYE`, the wheeled
   specs' `seats`), written in the `m` frame.
3. `sheet.sh <unit> all`, then look at the sheets, then `<unit>.notes` and `sheet.mjs <unit>` again.

### States the tool cannot set, and what each model would need to expose (goal 5; read from the look structures)
| Unit | State | Why not | What the model would need |
|---|---|---|---|
| all | night (lights at night) | the program has no time-of-day switch: the sun is fixed (`main.rs` setup) | a `--time <h>` that moves the sun and the sky's exposure; the lights' states exist |
| all | wet | the program draws no wet surfaces | a wetness term in the material (look.rs) and a switch |
| all | damaged (short of burnt) | no model has a damage state other than the ground kit's char and a few named breaks (the Huey's rotor and tail rotor, thrown tracks, flat tyres) | per-part damage looks (holes, missing panels, scorched areas) driven by the damage models the sims already have |
| all machines | each level of a THREE.LOD | the program draws a machine's nearest THREE.LOD level only (`model.rs`, "the nearest level only, except for a person's levels"): the far levels of the BTR-60PB and LVTP-7 (from 250 m) are never seen in play | (the tool shows them with `lod=<i>`; the program would need machines' levels chosen by distance as people's are) |
| UH-1H | rotor azimuth | `psi` only accumulates `nr * omega * dt` | a `psi` field in `HueyLook` (a picture with the blades fore-aft) |
| UH-1H | crew doors (the pilots' doors), windscreen wipers, landing / search light extended | not modelled as parts | parts and look fields |
| F-14A | the refuelling probe out; the boarding ladder and steps; the stores loadout by station (only `stores` on/off lists) | not modelled / not a look field | look fields (`probe`, `ladder`) and the parts |
| F/A-18A | the wing fold (a carrier jet on a deck); the refuelling probe; the boarding ladder | not modelled | parts and look fields |
| M151 | doors, the canvas top's side curtains; the windscreen's cover | only `top` on/off | variants |
| M60A3 | the smoke grenade launchers firing, the bustle rack's stowage, the gun's travel lock | not modelled as states | look fields |
| CH-53D, AH-1T | coning, flapping, rotor droop | `Ch53dLook` / `Ah1tLook` take only `nr` (and the turret / ramp, door) | the Huey's and the CH-46's cone and tip-path fields |
| AH-1T | stores (rockets, TOW) by station; the canopy open | not look fields | look fields |
| KC-130R | the refuelling drogues trailed; propeller feathering | `C130Look` has no hose field; the blade pitch is not a field | look fields |

### Behaviour: the same idea for the way a machine moves (a proposal, not built)
A scripted run per craft that drives it to the edges of its envelope and measures, as the sheets photograph the edges
of its looks. Each a short `--act` / `--hotas` script with a measured outcome in the run's report, compared with the
type's published figure:
- **UH-1H**: hover out of ground effect at the max gross weight (power margin, N2 droop); a full-pedal hover turn
  (the yaw rate the tail rotor gives, the torque limit); autorotation entry from 100 kt (rotor rpm decay, flare,
  touchdown speed); a run-on landing at the skid's limit sink rate; the retreating-blade stall speed; mast bumping
  (a negative-g push-over, the teeter stop).
- **F-14A**: the sweep schedule against Mach (the auto sweep's positions); a carrier arrestment at the hook's limit
  sink rate (7.6 m/s) and an off-centre trap; a cat stroke's end speed against the weight; the departure at high
  alpha with the wings forward (the flat-spin entry); the approach at on-speed AoA (the indexer).
- **F/A-18A**: the AoA limiter at 35 deg; a roll at the rate limit; a trap and a bolter; the 7.5 g limit; a
  single-engine approach.
- **M151**: the static-rollover angle (the jeep is known for it: a J-turn at 40 km/h), the steepest climb before the
  wheels slip, the fording depth, the turning circle.
- **M60A3**: the 60 % slope and the 30 % side slope (does it slide or roll), the 0.9 m vertical step, the 2.6 m
  trench, the gun stabiliser on the move (the error over a course of bumps), a track thrown at speed.
- **KC-130R, CH-46, CH-53D, AH-1T**: the same per type (the CH-46's tandem-rotor yaw by differential tilt, the
  CH-53D's hover at weight, the AH-1T's TOW launch envelope); the boats: the PBR's turn at full speed (heel, the jet
  drives' cavitation), the LCM-8's beaching at speed with the ramp, the LVTP-7's swim speed and the surf-zone exit.

## The first wave: what the player sits in (goal 2)
Sheets: `docs/ngc1980/evidence/native-edge/<unit>-<set>.jpg`, sets `turn` `close` `move` `lod` `seat` `ref`; under each
picture what is wrong in it (from `native/tools/stress/<unit>.notes`). Every run's log was clean (no wgsl / naga /
Validation / panic lines). Sizes are rough: S = a few lines or a constant, M = a part rebuilt, L = a new model pass.

### UH-1H (`hueyhifi.rs`, `hueyrefit.rs`, `hueycockpit.rs`; host `huey.rs`)
Bounds from the build: span 14.66 (rotor at rest across), height 4.56, length 13.65 (fuselage + tail rotor); the
fit's overlays agree in side and top (purple), as the models-audit found.
1. **She reads as one near-black olive mass at 26 m in full sun**, no panel contrast, markings not readable (turn/*).
   The paint's albedo and the baked panel / wear layers (`hueyhifi.rs` `buildTextures` paint, `role_mat` colours)
   against the light; compare the Reforger-era photographs. M.
2. **The cabin windows carry a large swirl pattern** (move/gundown, gunup; close/gun): the glass material's
   `alpha_map: huey.glassMask.aux` with `alpha_test 0.5` (`hueyhifi.rs`, glass `c.pm("glass", ...)`) draws the
   mask's grain as a cut-out. S-M.
3. **The troop seats are glossy white tubes with flat saturated-red slabs** (close/cabin, seat/left): the seat frame
   and canvas materials (`hueycabin.rs` / the refit's seats): matte aluminium, faded red nylon with sag. M.
4. **Destroyed reads as parked**: `rotor_hp 0` / `tail_lost` make the parts vanish (no stubs, no torn skin, no debris),
   and the char only darkens her (move/broken, broken2, burnt). A damage look in `hueyhifi.rs` `animate` (broken blade
   stubs exist in the JS?) and a stronger char with soot. M.
5. **The mid LOD band turns the open cargo door into a black void** and drops the seats and the gunner at 65 m: a
   visible pop (lod/mid, far): the mid band needs a cabin silhouette (`hueyhifi.rs` LOD bands, `HUEY_LOD_NM`). M.
6. **At 100 % rpm the rotor is drawn as two crisp blades** (move/turning, turning2): the blur disc (`disc`, `tip_ring`
   materials in `hueyhifi.rs` `animate`) is all but invisible, so a still frame shows a stopped rotor; and the
   searchlight's beam is a solid pale wedge by day (`beam_m` `basic_fx(0xfff2c0, 0.1, true)`). S-M.
7. **The door gun does not follow its aim** between -0.7 and +0.4 rad, and no muzzle flash with `firing`
   (move/gundown, gunup; confirmed on the retake): the `aim` path in `animate` (`g_yaw` / `g_pitch`). S-M.
8. **The main blades' upper surfaces are a pale tan** where the real blades are dark grey (close/hub, turn/above34).
   S.
9. **Flapping at its limit lets a blade cross the cabin roof line** (move/flapping): the 0.2 rad tip-path tilt
   plus droop at the aft azimuth needs a check against the tail boom's clearance (the flight model's limit, not only
   the look). S.
10. **The exhaust is a plain tube, the cowling bare, the beacon a flat disc** (close/engine, exhaust). M.
From the seats (retaken): the panel, the pedestal, the gloved hands and the overhead console read well; the panel sits
low under a deep glareshield and its faces are small at 1080p; the windscreen posts are thick flat black bands.

### F-14A (`tomcatmodel.rs`, `tomcatcockpit.rs`; host `tomcat.rs`)
1. **The afterburner plume is an opaque orange cone with faceted pink discs** (move/launch2): the TF30 nozzle's
   afterburner meshes (`tomcatmodel.rs`, the per-engine nozzle struct) want an additive, soft, length-varying flame with
   shock diamonds, and to fade by daylight. M.
2. **The tyres are coarse polygons with flat white hubs** (close/maingear, nosegear): `k::wheel` segments in
   `tomcatmodel.rs` (gear, ~l. 971, 1008): 24-32 segments, smoothed normals, a hub with detail. S.
3. **The cockpits seen from outside are boxes** (close/canopy, move/canopy2): the exterior's crew stand-ins
   (`helmet`, `seatBack`, `headbox`, `glareshield`, `rioPanel`) are blocks; and with the canopy up there is no crew and
   no seat. A low-detail ejection seat and crew figures for the exterior. M.
4. **The canopy glass is near-invisible; open, its frame is a thin black wire** (close/nose, move/canopy): the canopy
   glass material's opacity / Fresnel and the frame's section. S-M.
5. **The skin is rippled**: the spine and the radome shade as crumpled (close/markings, move/steer): the loft's normals
   (`tomcatmodel.rs` fuselage sections) or a noisy section table. M.
6. **The stores under the tunnel are flat boards** (close/stores): no Phoenix / Sparrow shapes on the pallets. M.
7. **A black box stands proud of the spine behind the canopy** (close/intake): a crew stand-in drawn outside the glass.
   S.
8. **The nozzles are plain cylinders** (close/exhaust): no petals, no inner cone. M.
9. **Destroyed reads as parked**: the char barely darkens the grey (move/burnt). S-M.
10. **Level 2 (from 700 m) drops the gear and turns the canopy into a black blob** (lod/l2; level 1 keeps both), and the
    cockpits' dials are blank until updated (seat/*: the showcase does not update them). S-M.

### F/A-18A (`jetmodel.rs`, `jetcockpit.rs`; host `jet.rs`)
1. **The afterburner plume is the F-14's opaque orange cone** (move/launch2): `jetmodel.rs` F404 nozzle,
   `afterburner` group (~l. 792). M (one fix for both jets).
2. **The tyres are 16-sided with flat white hubs** (close/maingear, stores): `jetmodel.rs` `wheel` closure
   (`cylinder_geometry(r, r, w, 16.0)`, hub 10). S.
3. **White rectangular slabs stand out of each nozzle's rim** (close/exhaust, move/hook): the F404 petal ring's parts.
   S.
4. **Her side number changes with every build** (move/*: 5, 6, 11, 1, 8, 9): `build_jet_mesh(1, None)` takes the next
   FSD jet from the module counter `FSD_NEXT` (the JS's module state, carried). The host should pass the player's jet
   its own `Some(n)`. S.
5. **The cockpit seen from outside is an empty dark tub with a boxy seat** (close/canopy, move/canopy2). M.
6. **The canopy's open frame is a black wire; the glass almost invisible** (move/canopy). S-M.
7. **The skin behind the canopy is crumpled where the LEX meets the spine** (close/lex). M.
8. **The markings are the FSD test scheme** (white and blue, MARINES, BuNo 160778): no squadron flew the type in 1980
   (service from 1983): a decision for the war's date, not a modelling fault. S (a paint choice).
9. **No wing fold** for a carrier jet parked on a deck (cannot be set: not modelled). M.
10. **Destroyed reads as parked** (move/burnt). S-M.

### M151A2 (`m151model.rs`, `interior.rs`; host `drive.rs`)
1. **The headlamps are flat white discs** (turn/front, move/lights) and look the same on and off by day. S-M.
2. **The canvas top is a box over the rear half** (move/top, ref/render-right): the real top runs from the windscreen to
   the tail with doors and side curtains (the photograph beside it); no bows, no sag, no windows. M.
3. **The folded windscreen disappears into the hood** (move/screen): `set_variant`'s -1.62 rad puts it inside the
   hood: the fold angle and the hinge height. S.
4. **The spare wheel's face is a flat beige disc** (turn/rear): the tyre's side wall and the rim's dish. S.
5. **The seats and the tub are plain boxes**: no cushions, rolled lips or rivets (turn/top, close/inside). M.
6. **The driver's hands are faceted lumps like stones on the wheel** (seat/driver; `interior.rs` `set_driver`'s hand
   meshes). S-M.
7. **Suspension travel and flat tyres do not show** at a jeep's scale (move/bump, droop, flat): `animate`'s `dy` and
   `flat * 0.08`: a flat tyre wants a bulge. S-M.
8. **Destroyed reads as parked** (move/burnt: her own `char_model`). S-M.
9. **The steering wheel is thin and flat** (close/inside). S.
10. **The marking colours**: the white star and white stencils are right for some 1980 units, black (MERDC) for others:
    a choice to make per unit. S.

### M60A3 (`tankmodel.rs`, `tankinterior.rs`; host `tanks.rs`)
1. **The track is a comb of separate pale blocks with gaps** (close/running, sprocket): the links do not join and the
   end connectors read white (`tankmodel.rs` `RunningGear`, the track's link meshes). M.
2. **A thrown track vanishes** (move/thrown): `set_track(md, false)` hides it; a thrown track lies on the ground behind
   the sprocket. M.
3. **The char turns her flat black** (move/burnt), while the aircraft barely darken: `modelkit::char_model`'s charred
   material is too dark for her paint and too weak for theirs: one char tuned for all, with soot and burnt-out rubber. S-M.
4. **The road wheels' travel does not move the track** (move/bump, droop): the track's run is not re-laid over the
   wheels. M.
5. **The driver's periscopes are flat black slabs; the hull has no weld seams, bolts or cast texture** (close/driver,
   mantlet). M.
6. **The searchlight is a flat white disc** on and off (close/sight, move/light). S.
7. **The rear lamps are flat red squares; the bustle rack is empty** (close/rear). S-M.
8. **The turret's surface is smooth plastic** (close/*): a cast-armour normal / roughness layer. M.
9. **No pioneer tools, tow cables or stowage** on the hull (close/rear, markings). M.
10. **The interior from the seats is boxes** (seat/*, retaken): white walls, periscopes with the world in them, but
    every station a few plain blocks and the dials black (blank before an update); and against the Reforger photograph
    the turret reads small and low, without its bustle load (ref/photo-left). M.

### The fifteen worst across the five
1. Both jets' afterburner plumes: opaque orange plastic cones (F-14 1, F/A-18 1).
2. Destroyed looks: nothing reads as destroyed; the char is near-invisible on aircraft and jeep, pure black on the
   tank; broken parts and a thrown track vanish (UH-1H 4, F-14 9, F/A-18 10, M151 8, M60 2-3).
3. The UH-1H reads as a near-black mass at play distance, markings unreadable (UH-1H 1).
4. Both jets' tyres: coarse polygons with flat white hubs (F-14 2, F/A-18 2).
5. The jets' cockpits seen from outside: boxes, no seats, no crew (F-14 3, F/A-18 5).
6. The M60A3's track: a comb of separate blocks (M60 1).
7. The Huey's cabin windows: a swirl pattern cut into the glass (UH-1H 2).
8. Canopy glass near-invisible and open frames like wire (F-14 4, F/A-18 6).
9. Lamps as flat white discs everywhere: headlamps, searchlights, beacon; the Huey's beam a solid wedge by day
   (M151 1, M60 6, UH-1H 6).
10. Rippled / crumpled skins: the Tomcat's spine and radome, the Hornet's LEX (F-14 5, F/A-18 7).
11. The Huey's mid LOD band: the open door turns into a black void, a pop at 65 m (UH-1H 5).
12. The Huey's troop seats: white glossy tubes and saturated red slabs (UH-1H 3).
13. The Huey's rotor at speed drawn as two crisp blades (UH-1H 6); the M151's canvas top a box, the folded windscreen inside the hood (M151 2-3).
14. The F-14's stores: flat boards under the tunnel (F-14 6).
15. The Hornet's number changing with every build (F/A-18 4) and the white slabs in her nozzles (F/A-18 3).

## The second wave (goal 3)
Taken in batch 5 (20:02-21:20+), one run a unit, every log clean. Sheets as the first wave's; the faults in the order
they change the picture most (each unit's full list is under its pictures, `<unit>.notes`).

- **SR-71A** (`sr71-*.jpg`; its **14 owed cockpit pictures** are the `seat` set, from the cameras in
  native-sr71-cockpit.md): the native cockpit reads (live, legible dials, the ADI, the viewsight, the OBC panel), a
  large step from the exact port's glowing flat planes (port-pilot-whole, port-rso-whole beside it). Faults: (1) the sill
  and the canopy's inner frame are one black void round the panels; (2) the consoles are blue-grey boxes with flat
  switch rows, the throttles two levers on a box; (3) the RSO's NAV MAP is a dark placeholder screen; (4) the drag chute
  deployed is a flat translucent grey wedge (move/chute); (5) burnt is black on black. The owed `outside-canopies`
  camera is 30 m off: too far to judge the canopies.
- **KC-130R** (`kc130-*`): (1) the nose and the spinners show their polygon facets; (2) burnt is a uniform darkening.
  Right: the turning propellers are blur discs with a tip ring (the helicopters have none), the hold through the ramp,
  the gear sponsons, VMGR-352's "QB".
- **AH-1T** (`ah1t-*`): (1) the main blades look wider than the fuselage from above (her chord is 0.84 m, the fuselage
  0.98 m): to be measured against `ah1tmodel.rs`'s table; (2) the near-black olive of the Huey, markings unreadable at
  21 m; (3) her look takes only `nr`, the turret and `run`: no coning, flapping or droop can be shown.
- **CH-46** (`ch46-*`): (1) no markings at all (no canvases: no MARINES, BuNo or squadron code); (2) the fuselage is
  coarsely faceted (nose, pylons, sponsons); (3) both rotors at 100 % are crisp blades, no blur disc; (4) burnt is patchy
  black blotches, unlike every other unit's char.
- **CH-53D** (`ch53d-*`): the silhouette reads right (six blades, the canted pylon); (1) the near-black olive; (2) the
  blades' upper surfaces pale tan (as the Huey's); (3) her look takes only `nr`, ramp, door, run.
- **M35A2** (`m35-*`): reads well (cab, bed, bows, the ring-mounted .50); (1) the headlamps are flat white discs; (2) the
  bed's floor and the cab roof are flat planes. (The rear view was blocked by the showcase's scale Marine: his face shows
  the old figure's glossy plastic skin.)
- **M113A2** (`m113-*`): (1) a thrown track vanishes; (2) the track is the M60's comb of separate blocks; (3) the .50 has
  no shield and the cupola is a smooth lump; (4) burnt is near-black.
- **LVTP-7** (`lvtp7-*`; the `owed` set = the roster's 7): (1) **the hull is see-through from the driver's and the troop
  commander's seats**: the outer shell is one-sided and those stations have no inner walls, so the grass shows beside
  the wheel; (2) the gunner's eye point is inside a solid part; (3) the outside shows at the troop compartment's rear
  corners. Right: the faceted hull, the ramp, the troop compartment's benches.
- **BTR-60PB** (`btr60-*`; the `owed` set = the roster's 10, with the photograph's angle): (1) a strip of sky shows
  through a join of the roof from the driver's and the troop seats; (2) the interior is flat pale walls and a few dark
  blocks; (3) the hull's plates are smooth, no welds or bolts, the paint flat with no dust. The silhouette agrees with the
  photograph's angle.
- **LCM-8** (`lcm8-*`; the `owed` set = the roster's 2): reads (hull, fenders, pilothouse, well deck); (1) every surface is
  flat grey with no rust, scuffs or welds; (2) the stern is a plain box.
- **PBR Mk II** (`pbr-*`): (1) the hull's edge is ragged where it meets the water; (2) the bow tub's twin .50 has no
  shield detail; (3) the radar dome is a pale plain cylinder; the hull one flat tan.
- **The ALBATROSS from her deck** (`albatross-deck.jpg`, world cameras, heading -90, deck at y 8): (1) the island is a
  stack of flat grey boxes with dark bands for windows, and its base has no doors, pipes or ladders; (2) the deck edge
  is a plain slab: no catwalks, safety nets or edge lights; (3) the deck is one flat plane: no tie-downs or non-skid;
  (4) from the sea the hull side is flat grey with no boot topping. The deck's markings, the crew and the parked
  aircraft read.

### The roster's 19 owed pictures and the SR-71's 14: all taken
The LVTP-7's 7 and the BTR-60PB's 10 are the `owed` sets of `lvtp7-owed.jpg` and `btr60-owed.jpg`, the LCM-8's 2 of
`lcm8-owed.jpg`; the SR-71's 14 are `sr71-seat.jpg`; each from the camera its findings file gave, with the unit it named.
Single frames are in `%USERPROFILE%\NGC-1980-edge\shots\` (`<unit>--owed--<name>.png`, `sr71--seat--<name>.png`).

## Native departures
None in play: everything is in `showcase.rs`'s edge1 block and runs only with `--show`. The showcase's own changes:
new units (uh1h, f14a, fa18a, m151, m60a3, kc130, m35, m113 and `<unit>-pose` rows beside the roster's fixed ones);
`--show-pose` (several copies of a unit on one spot, one a pose), `--show-seq` (many views a run), the ground of a
`NAN` row from its lowest solid point (transparent parts excluded), `lift`, `lod`, `rk`, `burnt`; a grafted cockpit is
shown (the hosts build them hidden) and the body round it marked as interior (as huey.rs does); the Tomcat's crew
stand-ins hidden from a seat (as tomcat.rs does); the M60A3's interior mounted as tanks.rs mounts it. The pre-existing
rows (`ch46`, `ah1t`, `lvtp7*`, `pbr`, `ch53d*`, `lcm8*`, `btr60*`, `sr71*`) are unchanged.

## Improvements
Made: a sheet is one command and retakeable (`sheet.sh <unit>`); one program run a unit instead of one a picture (the
first wave's 76 runs became 5; a unit's sheet takes one start-up and 15-50 s of views); the model's bounds (span, height,
length) and its LOD levels are in every run's log, a measure to hold against the reference tables; a state a unit
cannot be put in is logged by name (`pose keys not used`); the roster's 19 and the SR-71's 14 owed pictures are taken.

Seen and not done (each a pass to brief from the lists above):
- **One afterburner for both jets** (additive, soft, length with throttle, shock diamonds, faded by day): the single
  fix that changes the most pictures. M.
- **One char for every unit**, tuned on a grey jet, an olive helicopter and a MERDC tank alike, with soot and burnt
  rubber; and damage looks for the named breaks (rotor stubs, a thrown track lying on the ground). M.
- **Rotor blur for the helicopters** as the KC-130's propellers already have it (disc + tip ring, faded with rpm). S-M.
- **Wheels and tyres**: one shared high-segment tyre with a dished hub for the jets (the M151 / M35 tyres show it can be
  done). S.
- **Lamps**: one lamp part (lens, reflector, emissive on, glow at night) for headlamps, searchlights, beacons. S-M.
- **The Huey family's paint**: the UH-1H, AH-1T and CH-53D read near-black at play distance: the albedo of the olive
  and its panel / wear layers, checked against dated photographs. S-M.
- **Interiors seen from their seats**: the LVTP-7's see-through hull and the BTR-60PB's roof gaps (S each); the cockpit
  tubs seen from outside the jets (M).
- **Tool**: a `--time` switch in the program for night pictures (lights) and a wet switch, then add `night` / `wet`
  states to every views file; machines' THREE.LOD levels chosen by distance in play (the BTR-60PB's and LVTP-7's far
  levels are never drawn; the tool can show them with `lod=<i>`); per-copy model positions so that a sheet's copies can
  also stand side by side for one picture (the LOD comparison in a single frame).

## What I did not verify
- Exposure: each view is held 75 frames (0.4-0.8 s at this PC's rates); the auto exposure may not have fully settled
  after a large jump (the seat views after an exterior view); no frame was compared with a single-view run.
- The game's own fields of view: the sheets use 60 deg (the program's default camera; the LOD set), 30 deg (turnaround,
  moving parts), 50 deg (close) and 75 deg (seats); the cockpits' in-play fov was not read.
- Night and wet states (the program cannot set them); the lights' "on" pictures are by day.
- Moving parts' exact limits: the poses use the sims' `LIM` values where I found them (F-14) and round figures elsewhere
  (F/A-18 surfaces, the turrets, the suspension travel); a few "both ends" pictures show no visible change at their
  distance (M151 / M60 suspension, the jets' surfaces): measured on the mesh they may move as they should.
- The AH-1T blade chord against her table, the BTR-60PB's length (7.05 m in the bounds against 7.56 m published: its
  fit test passes against its drawing), and the M60A3's turret size against the photograph: seen, not measured.
- Several close and seat views missed their subject (framing) and are marked so under the picture; they were not all
  retaken (the Huey's cabin and door-gun views were re-aimed in the views file, not retaken).
