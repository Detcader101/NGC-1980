# ngc/native-models-audit: the aircraft against their drawings, and one scale for everything (brief `models-audit-air.md`)

### State (rewritten at every commit)
- Done: goal 0 (387b8492: the instrument `ngc_models_air::measure`, the scale table `tests/common/scale.rs`, pinned by
  `tests/scale.rs`); goals 1-2 (942eb3c5: `tests/common/fit.rs` + `examples/fit.rs` + `tests/fit.rs`: each traced
  aircraft against its drawing, overlays in `docs/ngc1980/evidence/native-models-audit/`); goal 3 for the UH-1H
  (`src/hueyrefit.rs` `build_huey_hifi_native`, `tests/hueyrefit.rs`, the "UH-1H native" rows).
- Done also: the houses' refit (ngc-models-world `arch::with_scale_refit`, the "Houses native" rows); goals 4-5 written;
  `node tools/golden/all.mjs models/` 77/77, nothing modified in native/golden. The pass is complete.
- Left (see "Left, and why"): the F/A-18A canopy height; the CH-46E cabin width; program pictures.
- Trip-wires: `ngc-models-air` dev-depends on ngc-infantry, ngc-models-ground, ngc-models-naval, ngc-models-world,
  serde_json and depends on flate2 (PNG); Cargo.lock changed for that only. Downloads in `native/tools/blueprint/src/`
  (gitignored by `native/tools/blueprint/.gitignore`). `tests/scale.rs` pins every OFF row at its ratio: a fix
  fails it until the row leaves the KNOWN list.

## Goal 0: one scale for men, machines and buildings

**Method.** The Marine is the ruler: the hero figure (`soldiermodel::build_marine`, `detail: 'high'`, standing at rest)
measured on its posed, skinned vertices. His real figures are the ANSUR 1988 men's means, computed from the survey's own
data file (1774 men; US government work) plus stated kit allowances (boots 30 mm, the M1 helmet's crown 35 mm, sleeves
10 mm: estimates, said so in each row). Everything else is measured on the built model with the instrument (bounds,
slabs, rays from inside the cabins), in each model's documented frame (its drawing's static ground line). Where a part
has no native build to measure (the house interiors are the JS `rooms.js`), the row is read from the code that sizes it
and says so. Real figures are from public-domain manuals where one exists; copyrighted figures (Jane's, British
Standards, DMRB) are cited by number only.

**The table** (`cargo run -p ngc-models-air --example scale`; ratio = model / real; **OFF** = more than 3 %):

| Group | Item | Real (m) | Source | Model (m) | Model / real | |
|---|---|---|---|---|---|---|
| Marine | standing height in boots and M1 helmet | 1.821 | ANSUR 88 stature 1755.8 mm + boot 30 + M1 crown 35 (allowances estimated) | 1.803 | 0.990 |  |
| Marine | height in boots, bareheaded | 1.786 | ANSUR 88 stature + boot 30 mm | 1.780 | 0.997 |  |
| Marine | eye height standing, in boots | 1.664 | ANSUR 88: stature - (sitting ht - eye ht sitting) + boot | 1.659 | 0.997 |  |
| Marine | bideltoid breadth (no vest), sleeves | 0.502 | ANSUR 1988 men, mean (NATICK/TR-89/044, PD) | 0.531 | 1.058 | **OFF** |
| Marine | shoulder joint height (rig) vs acromion height - 4 cm | 1.432 | ANSUR 88 acromion ht 1442.5 mm; the joint centre ~4 cm under the acromion | 1.421 | 0.992 |  |
| UH-1H | fuselage belly above the ground | 0.440 | TM 55-1520-210-10 fig. 2-2 as drawn (0.43-0.45 m at 100.5 px/m; its label 1 ft 3.48 in = 0.393 m disagrees) | 0.447 | 1.016 |  |
| UH-1H | width over the skids | 2.606 | TM 55-1520-210-10 fig. 2-2 (8 ft 6.6 in) | 2.707 | 1.039 | **OFF** |
| UH-1H | cabin interior height (floor to ceiling) | 1.321 | TM 55-1520-210-10 fig. 6-8: 49 in door + 3 in to the ceiling | 1.450 | 1.098 | **OFF** |
| UH-1H | cargo floor width (wall to wall at the floor) | 2.438 | TM 55-1520-210-10 fig. 6-8 (96 in) | 2.485 | 1.019 |  |
| UH-1H | cargo door opening width (sliding door) | 1.880 | TM 55-1520-210-10 fig. 6-8 (74 in) | 1.960 | 1.043 | **OFF** |
| UH-1H | cargo door opening height (floor to header) | 1.245 | TM 55-1520-210-10 fig. 6-8: the 49 in arrow runs floor to door header | 1.370 | 1.101 | **OFF** |
| UH-1H | cabin floor above the belly (at the door) | 0.348 | TM 55-1520-210-10 fig. 6-8 scaled (13.7 in) | 0.343 | 0.986 |  |
| UH-1H | cabin floor above the ground | 0.788 | fig. 2-2 belly as drawn (0.44 m) + fig. 6-8 floor-to-belly (13.7 in) | 0.790 | 1.003 |  |
| UH-1H | pilot seated height, seat to SPH-4 top | 0.944 | ANSUR 88 sitting height 913.9 mm + SPH-4 crown 30 mm (estimate) | 1.002 | 1.061 | **OFF** |
| UH-1H | design eye above the pilot's seat (figure's lowest point) | 0.792 | ANSUR 88 eye height sitting 792.0 mm | 0.810 | 1.022 |  |
| F/A-18A | height to the top of the fins | 4.648 | NATOPS A1-F18AC-NFM-000 para 1.1.2 (USN) | 4.706 | 1.013 |  |
| F/A-18A | height to the top of the closed canopy | 3.200 | NATOPS A1-F18AC-NFM-000 para 1.1.2 (USN) | 3.357 | 1.049 | **OFF** |
| F/A-18A | length | 17.069 | NATOPS A1-F18AC-NFM-000 para 1.1.2 (USN) | 17.093 | 1.001 |  |
| F/A-18A | span with wingtip missiles | 12.319 | NATOPS A1-F18AC-NFM-000 para 1.1.2 (USN) | 12.197 | 0.990 |  |
| F/A-18A | design eye above the seat pan | 0.792 | ANSUR 88 eye height sitting (on the cushion) | 0.820 | 1.035 | **OFF** |
| F-14A | height (fin tips) | 4.877 | NATOPS 01-F14AAA-1 (1972) fig. 1-1 (USN, PD) | 4.881 | 1.001 |  |
| F-14A | length (no pitot) | 18.895 | NATOPS 01-F14AAA-1 (1972) fig. 1-1 | 19.210 | 1.017 |  |
| F-14A | span, 20 deg sweep | 19.545 | NATOPS 01-F14AAA-1 (1972) fig. 1-1 | 19.546 | 1.000 |  |
| F-14A | main gear track (tyre centres) | 5.004 | NATOPS 01-F14AAA-1 (1972) fig. 1-1 | 5.010 | 1.001 |  |
| F-14A | canopy sill above the ground | 2.559 | (model only: no open figure gives it; listed for the picture test) | 2.559 | - |  |
| CH-46E | cabin height (floor to ceiling, mid cabin) | 1.829 | Jane's All the World's Aircraft 1980-81 (c), number only: 6 ft 0 in | 1.870 | 1.023 |  |
| CH-46E | cabin width (mid cabin, 0.9 m up) | 1.829 | Jane's 1980-81 (c), number only: 6 ft 0 in | 2.040 | 1.115 | **OFF** |
| CH-46E | cabin floor above the ground (mid cabin) | 0.875 | (model only: no open figure; listed) | 0.875 | - |  |
| M60A3 | height over the cupola | 3.281 | MS52223 (TACOM 1985, PD): 129-3/16 in | 3.274 | 0.998 |  |
| M113A2 | height over the M2HB | 2.497 | TM 55-2350-224-14 fig. 1-4 (HQDA 1993, PD): 98.3 in | 2.430 | 0.973 |  |
| M113A2 | hull roof height | 1.880 | TM 55-2350-224-14 fig. 1-4 roof line (74 in as drawn) | 1.910 | 1.016 |  |
| Houses | house front door: clear height over the floor | 1.981 | BS 4787 (1972) standard door leaf 6 ft 6 in (c, number only) | 1.830 | 0.924 | **OFF** |
| Houses | house front door: clear width | 0.838 | BS 4787 external leaf 2 ft 9 in (c, number only) | 0.984 | 1.174 | **OFF** |
| Houses | cottage door: clear height over the floor | 1.981 | BS 4787 (1972) 6 ft 6 in (c, number only) | 1.680 | 0.848 | **OFF** |
| Houses | window sill over the floor (ground floor) | 0.850 | UK domestic practice 0.8-0.9 m (c, numbers only) | 0.680 | 0.800 | **OFF** |
| Houses | storey (floor to floor) | 2.750 | UK 1919-1939 house: 2.4-2.7 m ceiling + ~0.2 m floor | 2.800 | 1.018 |  |
| Houses | stair riser (house, ground to first floor) | 0.190 | Building Regulations 1976 H1: rise <= 220 mm; typical 190 mm (c) | 0.195 | 1.024 |  |
| Ship | island port door (watertight): clear height | 1.676 | USN standard watertight door 26 x 66 in clear (number only) | 1.900 | 1.133 | **OFF** |
| Ship | island port door (watertight): clear width | 0.660 | USN standard watertight door 26 x 66 in | 0.900 | 1.363 | **OFF** |
| Ship | flight deck length (Midway CV-41, 1980) at the game's hull scale | 298.4 | USN CV-41 979 ft overall (PD); the game's deck 126 m (look-carrier: deliberate x 0.43) | 126.0 | 0.422 | **OFF** |
| Roads | tarmac (A road) carriageway width | 7.300 | UK DMRB TD 9 standard single carriageway 7.3 m (c, number only) | 6.600 | 0.904 | **OFF** |
| Roads | lane (minor road) carriageway width | 5.500 | UK minor two-way road 5.5 m (c, number only) | 5.200 | 0.945 | **OFF** |
| Pads | helipad diameter against the UH-1H rotor + 2 x 1.2 m | 17.04 | (game rule, no 1980 doctrine figure for a painted pad) | 17.00 | 0.998 |  |

**What is out of scale, why, and whose it is.**

1. **The Marine is right** (height in kit 0.990, bareheaded 0.997, eye 0.997, shoulder joints 0.992). He is the
   ruler and stays. One soft finding for his owner (Sol, ngc-infantry): his bideltoid breadth with the vest off is
   1.058 of ANSUR's mean plus sleeves (0.531 against 0.502 m) at rest: the upper arms hang a little out from the
   trunk, or the deltoids are full. Not a scale error of the man (his heights are right); a proportion to look at.
2. **UH-1H: the cabin is about 10 % too tall inside, and its doorway too.** TM 55-1520-210-10 (1988) fig. 6-8 is drawn
   to scale (7.45 px/in on both axes, checked against its own 92, 74 and 49 in labels): the floor is 13.7 in over the
   belly (model 0.343 m: right), the sliding door's opening is 49 in from floor to header and 74 in wide, the ceiling
   3 in over the header (52 in = 1.32 m); the roof's outside is 57 in over the floor (the model's outer roof is right:
   the fuselage fits the three-view). The model has no roof structure under the doghouse deck: its ceiling is the deck
   at y 0.40 (1.45 m over the floor) and the doorway is cut 0.125 m higher and 0.08 m wider than the real one. A
   Marine at the door looks small against it. Mine to fix (goal 3): a native refit with the header, the jambs and a
   ceiling at the real heights; the troop seats (`hueycabin` CABIN.seat_y) are shared with the AI and the program and
   are not moved.
3. **UH-1H: the skids stand 0.10 m too wide** (2.707 over the tubes against fig. 2-2's 8 ft 6.6 in, whose extension
   lines are on the tubes' outer faces in the front view: 260 px at 99.9 px/m = 2.603 m, so the label and the drawing
   agree). Mine (goal 3). The flight model's skid contact points (ngc-air) would move with it: a request.
4. **UH-1H pilots sit 6 % tall** (seat to helmet top 1.002 m against 0.944): the crew figure (`crewfig`
   `attach_helo_pilot`) is Sol's. His eye, which the camera uses, is placed by the cockpit (HUEY_EYE, 0.810 over the
   seat: 1.022), so the player's view is right; the third-person figure is tall in the seat. Reported, not touched.
5. **F/A-18A: the canopy stands 0.16 m too high** (3.357 m to its top against NATOPS's 10 ft 6 in) while the fins are
   1.3 % high. The model follows the NASA Dryden three-view it was fitted to; NATOPS (the manual) is the better
   authority. The flight model adds its own static sink (gear points at the drawing's ground, springs that compress
   0.05 m at the nose and 0.12 m at the mains when parked full: `ngc-air` jet.rs `k`, `EMPTY + FUEL_MAX`), which
   brings the canopy to ~3.30 m and the fins to ~4.53 m: the attitude differs, the error stays. Mine (goal 3: the
   canopy and the cockpit tub with it, checked against the side-view photos), with a request to ngc-air for the gear
   points' static sink (below).
6. **F/A-18A design eye 0.820 m over the seat pan** (ANSUR eye height sitting 0.792 + the cushion's give): 3.5 %:
   follows from (5), the cockpit was shifted as a block to the drawn airframe (`COCKPIT_SHIFT`). Revisited with (5).
7. **CH-46E cabin width 2.04 m** inside against Jane's 6 ft (1.83 m): the outside (2.21 m, fig. 2-1) is right, the
   lining is thin. Jane's "max width" may be between the troop-seat frames; low confidence, listed, not refitted.
8. **The houses' doors are low and wide, their windows low** (ngc-models-world / the interiors):
   the shell's door is 2.1 m from y 0, but the floor inside stands at rooms.js LIFT 0.27 m, so the clear opening is
   1.83 m (the Marine in his helmet is 1.80); the cottage's is 1.68 m. Doors 1.0 m wide against a 0.84 m leaf.
   Window sills `row_pos` 0.95 m from y 0 are 0.68 m over the floor inside. Refitted in this branch (the orchestrator gave the houses to it):
   goal 3 below; the rooms behind them are a request.
9. **The ship's watertight doors are generous** (0.9 x 1.9 m against the 26 x 66 in standard) and the deck is the
   deliberate 0.43 hull (look-carrier.md section 2): game-play choices, listed for the user.
10. **Roads are narrow for their class** (tarmac 6.6 m against a 7.3 m A road; lanes 5.2 against 5.5 m): ngc-world's
    `RoadType::hw`, another agent's; listed.

**Picture test.** Not taken yet (the picture queue is long today; offline numbers first). Wanted for the report: the
Marine at the UH-1H's door, by the F/A-18A's ladder and the F-14A's canopy rail, at the CH-46E's ramp, by a house door.
The program stands one by the helipad already; a placement switch to stand him at a named spot is a request (below).

## Sources (goal 0)

| Source | Licence | Used for |
|---|---|---|
| ANSUR 1988 men, data file https://tools.openlab.psu.edu/publicData/ansurMen.csv (Gordon et al. 1989, NATICK/TR-89/027 and -044) | US government work, public domain (downloaded, gitignored) | stature 1755.8, sitting height 913.9, eye height sitting 792.0, bideltoid 491.8, acromion height 1442.5 mm (means computed from the file) |
| TM 55-1520-210-10 (HQDA, Feb 1988), https://archive.org/details/tm-55-1520-210-10-operators-manual-uh-1-h-v-february-1988, fig. 2-2 (already in reference/uh1) and fig. 6-8 (stored: `reference/uh1/tm55-1520-210-10_fig6-8_cargo_compartment.jpg`) | public domain | the UH-1H's skid width, belly, cabin, doorway |
| NATOPS A1-F18AC-NFM-000 para 1.1.2 (`reference/fa18a/natops-a1-f18ac-nfm-000-p1-1-dimensions.png`) | USN, public | F/A-18A heights, length, span |
| NATOPS 01-F14AAA-1 (1972) fig. 1-1 (reference/f14a) | USN, public domain | F-14A height, length, span, track |
| MS52223 (TACOM 1985) and TM 55-2350-224-14 (HQDA 1993) via reference/m60a3, reference/m113a2 | public domain | M60A3, M113A2 heights |
| Jane's All the World's Aircraft 1980-81; BS 4787; UK Building Regulations 1976; DMRB TD 9; USN watertight door standard | copyrighted or not found open: numbers only | CH-46E cabin; doors, sills, risers; roads; ship doors |

## Goals 1-2: the three views against the drawings

`cargo run -p ngc-models-air --example fit [-- <aircraft>] [--png <dir>]`. Each traced view compared station by
station against the trace (`*trace.rs`, the drawings the JS fitted to), as `tools/blueprint/<type>/fitall.mjs` did:
the same bands; the model's span per station by the run through the traced span (where the JS fit used runs) or by
the extreme outline; IoU = sum of span overlaps / sum of span unions; the gap is the worse edge. Body masks leave out
what moves or hangs (rotors, gear, stores, crew, open doors, flames); the UH-1H's also the skids and pylons merged with
the body (a clip under the belly and outboard of the cabin). 100 px/m. Pinned in `tests/fit.rs`. Overlays (model
blue, trace red, both purple): `docs/ngc1980/evidence/native-models-audit/<aircraft>-port-<view>.png`.

| Aircraft (drawing) | View | IoU | Max gap (m, % of length) at | Worst station, why |
|---|---|---|---|---|
| UH-1H (TM 55-1520-210-10 fig. 2-2) port | side | 0.9808 | 0.349 (2.8 %) z 2.56 upper | the door track's aft end over the roof line |
| | top | 0.9700 | 0.504 (4.0 %) z 1.84 | aft cabin to the boom root: the cowl overhangs the traced half width |
| | front | 0.9593 | 1.113 (8.8 %) y 0.46 | the doghouse row: the trace takes its width, the model's run there stops at the mast |
| UH-1H **native** | side | 0.9812 | 0.298 (2.4 %) z -3.69 (the nose tip column) | the track's end now under the roof line |
| | top / front | 0.9700 / 0.9605 | as the port | |
| F/A-18A (NASA Dryden three-view) | side | 0.9639 | 0.627 (3.7 %) z 5.99 lower | the nozzle's last columns (line-art ends) |
| | top | 0.9804 | 2.209 z 5.58 | a stabilator tip beyond a gap (the run stops; the same in the JS fit) |
| | front | 0.9737 | 0.341 y 1.31 | the canopy's top row |
| F-14A (NASA TP-2769 / CR-163098) | side | 0.9629 | 0.459 (2.4 %) z -5.92 lower | the forward fuselage underside at the nose gear bay |
| | top (68 deg) | 0.9821 | 0.328 z 6.48 | the stabilator trailing edges |
| | front | 0.9673 | 0.383 y 0.16 | the canopy rail row |
| CH-46E (NADC-81118-60 fig. 2-1) | side | 0.9706 | 1.127 z -6.85 | the nose tip: the model's nose ends 0.07 m short of the drawing |
| | top | 0.9583 | 0.761 z -4.02 | the forward cabin's sponson start |
| C-130 (USAF T.O. three-view) | side | 0.9661 | 0.616 (2.1 %) z -10.01 lower | the nose gear doors and the crew door's step |
| | top | 0.9925 | 0.253 z 3.95 | the wing-root fairing |
| SR-71A (USAF three-view) | side | 0.9819 | 0.278 (0.9 %) z 10.19 lower | the nacelle's lower lip near the exhaust |
| | top | 0.9976 | 2.037 z 9.12 | a fin root beyond a gap |
| | front | 0.8988 | 0.374 y -0.17 | the body hump rows: the weakest view (as the JS fit found) |

These are this instrument's numbers, not the JS fits' (those rendered masks in a browser with other part sets: the
C-130's 0.983 / 0.989 there against 0.966 / 0.9925 here, the side here including the crew door step and nose gear
doors). No fuselage is off by a scale: the largest errors are local (the CH-46's nose 0.07 m short, the F/A-18A's canopy
height, below). The MV-22 has no trace (its drawing was measured, never traced: BLUEPRINT-AUDIT).

## Goal 3: the refits

### UH-1H (`src/hueyrefit.rs`: `build_huey_hifi_native(&HUEY)` = `build_huey_hifi` + `refit_huey`)

| Item | TM 55-1520-210-10 | Port | Native |
|---|---|---|---|
| Cargo door opening width | 74 in = 1.880 m (fig. 6-8) | 1.960 | **1.880** |
| Cargo door opening height, floor to header | 49 in = 1.245 m (fig. 6-8) | 1.370 | **1.245** |
| Cabin interior height | 52 in = 1.321 m (fig. 6-8: 49 + 3 in) | 1.450 (open to the doghouse deck) | **1.360** (1.030: 1.5 in over the TM so that the seated Marine figure, 1.348 m boots to helmet, clears it) |
| Width over the skids | 8 ft 6.6 in = 2.606 m (fig. 2-2) | 2.707 | **2.606** |
| Side fit (IoU / max gap) | | 0.9808 / 0.349 | 0.9812 / 0.298 |

How: the skin's opening is cut by its texture's alpha, so the refit adds skin strips (the skin material without its
alpha test, uvs read from the painted skin aft of the doorway) and lining strips over the header band and both jambs,
both sides; it moves what frames the opening onto the new edges (the frame seals, the closed sliding doors in their
own frame, their rollers, the upper track along its whole run: everything near the side skin in the doorway band,
faded out 0.12 m beyond it); it adds `cabinCeiling` (a flat panel between the lining walls from behind the pilots'
heads, z -1.30, to the aft bulkhead); it moves the skid tubes and cross-tube ends in by 0.05 m in every level.
Proof: `tests/hueyrefit.rs` (rays: the closed bands are skin, the new opening is clear; the closed door covers exactly
the new opening; the ceiling is hit at its height over the troop seats; the seated figure clears it; the skids measure
2.606 m; the doors still slide 1.82 m aft) and the pictures `uh1h-port-doorway.png` / `uh1h-native-doorway.png` in
the evidence folder (side view, doors closed, skin left out: what frames the opening blue, the refit strips red). The
port stays as it was: `tests/hueyhifi.rs` (its golden) is green and untouched.

For the program: call `hueyrefit::build_huey_hifi_native(&HUEY)` where it calls `build_huey_hifi`. Handles:
`HueyParts` unchanged (the same door groups; three meshes added under `lodNear`: `doorwayRefitSkin`,
`doorwayRefitLining`, `cabinCeiling`). Contact heights unchanged. Animation: doors, rotor, gun, everything as before
(the door groups were not touched, only their meshes' vertices). Levels: mid and far keep the port's doorway (0.04 m a
side, 0.125 m at the header: under a pixel past their switch distances); the skids move in every level. The skids'
contact points in the flight model (ngc-air) are now 0.05 m outboard of the drawn tubes (a request). What a player
sees: a Marine in the door fills it as in the TM figure and the photographs (helmet top 1.80 m against a 1.245 m
opening over a 0.79 m floor: he stoops to board, as they did); the cabin closes over the troops' heads.

### The village houses (ngc-models-world: `arch::with_scale_refit(|| models::house(..))`, `cottage`, `terrace`)

The orchestrator gave the houses to this branch after the UH-1H. The port is unchanged (a thread-local switch like
`ARCH`, off by default: every recipe computes the same values; `tests/models.rs` and the world goldens stay green);
with it on (`arch::set_scale_refit(true)` or `arch::with_scale_refit(f)`):

| Item (measured on the built shell by rays into the front wall, arch on) | Real | Port | Native |
|---|---|---|---|
| House front door: clear height over the floor (rooms LIFT 0.27) | 1.981 (BS 4787 6 ft 6 in) | 1.824 | **1.982** |
| House front door: clear width | 0.838 (2 ft 9 in leaf) | 0.984 | **0.860** (the opening of that leaf in its frame) |
| House ground-floor sill over the floor | 0.85 | 0.688 | **0.858** |
| Cottage door: clear height over the floor | 1.981 | 1.672 | **1.982** (its walls 0.3 m taller: the port's steep roof hangs its gutter at 2.03 m over the ground, under any door that tall) |
| Cottage ground-floor sill over the floor | 0.85 | 0.638 | **0.858** |
| Storey, stair riser (unchanged: within 3 %) | 2.75, 0.19 | 2.80, 0.195 | the same |

What changes: door heads at LIFT + 1.981 (`arch::door_head`), door openings 0.86 m (`door_half_refit`), every
ground-floor window's sill at LIFT + 0.85 with its head no higher than the doors' (`ground_window`, in `row_pos` and
the no-arch `windows_z`), the door hoods and the porch moved up with the door heads, the cottage's eaves at 2.9 m
(`COTTAGE_EAVES`). Terrace houses' doors the same; the shop doors (2.2 m, 1.93 m clear: 0.974) and the hall's double
doors are left. Upper floors are untouched (their floors are at f x fh, their sills 0.95 m over them).

**What it means for the interiors and for what stands against a door or a sill.** The rooms (ngc-world
`rooms.rs`, the port of rooms.js: not this branch's, a terrain agent is in ngc-world today) still cut their door gaps
1.0 x 2.1 m (0.9 x 1.95 m in a cottage) and their window holes at sill 0.95, and register the door leaves (the voice
occlusion and the doors' hit boxes read them) at those sizes; under the refit the shell's openings and the rooms'
disagree by 0.16 m at a door head, 0.07 m a side and 0.17 m at a sill, and the cottage's rooms keep a 2.6 m ceiling
under 2.9 m walls (invisible from inside: the ceiling is lower than the roof). The switch belongs in ngc-world
(`rooms::LIFT` is there; ngc-models-world depends on it, not the other way): the request is to move
`set_scale_refit` / `door_head` / `ground_window` / `COTTAGE_EAVES` into `ngc_world::rooms`, have `house_plan`'s
`dw` / `dh`, `around_wins` and the cottage's `fh` read them, and the program turn the switch on for both or neither.
Furniture: the kitchen run (0.92 m worktop) now stands 0.07 m over a 0.85 m sill, as kitchens under windows do; the
beds and wardrobes are inside walls without windows; nothing else in rooms.rs is placed against a door head.

### Left, and why

- **F/A-18A canopy height (1.049)**: NATOPS says 10 ft 6 in to the top of the closed canopy against fins at 15 ft 3 in
  (ratio 0.688); the model, traced from the NASA Dryden three-view, has 0.713; the NASA F-18 HARV three-view (also
  PD) has 0.669. Two sources against the trace: the canopy bubble stands ~0.10 m too tall over its sill, and the jet
  0.06 m high on its gear. Not refitted in this pass: the interior cockpit (`jetcockpit`, shifted onto the airframe
  by `COCKPIT_SHIFT`) carries its own canopy and windscreen hoops, so the exterior canopy, the cockpit's frames and the
  design eye (0.820 m over the seat pan: 1.035) have to come down together, and the canopy's opening animation be
  re-checked. What it takes: a `jetrefit` beside `build_jet_mesh` and `build_jet_cockpit` lowering everything over
  the sill line between z -6.6 and -3.6 by up to 0.10 m (a bump in z, a ramp in y from the sill), the eye 0.03 m, the
  gear 0.06 m (with the flight model's static sink, see Requests), pinned against NATOPS's two heights and the HARV
  drawing's ratio.
- **CH-46E cabin width (1.115)**: the outside is right (fig. 2-1's 7 ft 3 in); Jane's 6 ft inside may be between the
  troop-seat frames. Low confidence; a NATOPS cabin figure would settle it.
- **The CH-46E's nose 0.07 m short of fig. 2-1** (the side fit's worst station): a 0.5 % length error, under the 1 %
  refit threshold.
- **The seated pilots and the Marine's shoulders** (Sol's figures), **the jets' parked sink** (ngc-air), **the
  carrier** (the user's decision), **the roads** (ngc-world): passed on by the orchestrator.

## Goal 4: the cockpits (what is missing or misplaced, by figure)

The three flown aircraft's cockpits were traced from their manuals by earlier passes and ported at parity
(native-models-air.md); this pass measured them against the man and lists what is open:

| Aircraft | Measured here | Open (figure) |
|---|---|---|
| UH-1H | design eye 0.810 m over the pilot's seat (ANSUR 0.792: 1.022); the cabin now closes at 1.36 m | TM 55-1520-210-10 fig. 2-8: the ESSENTIAL BUS breaker legends are the -10's breaker names, not read from the panel; fig. 2-4 sheets 1-4: the forward fuselage panel numbering is the earlier generic set (look-huey-2.md OPEN items); the third-person pilot figure sits 6 % tall (Sol) |
| F/A-18A | design eye 0.820 m over the seat pan (1.035) | NATOPS A1-F18AC-NFM-000 FO-1 front cockpit traced (panel-fo1.json); the canopy and eye height above (left); FO-1's left and right consoles are the earlier blocks |
| F-14A | canopy sill 2.559 m over the static ground (no open figure to check it) | NATOPS 01-F14AAA-1 (1972) fig. 1-3 pilot side consoles, items 1-10 and 51-62 (BLUEPRINT-AUDIT: still OPEN); fig. 1-4 RIO panel traced |

No cockpit was refitted in this pass: the scale rows show no cockpit more than 3.5 % off against the man, and the
open items are panel-face work for the cockpit agents.

## Goal 5: for the program's agents

| Aircraft | Call | What changed |
|---|---|---|
| UH-1H | `hueyrefit::build_huey_hifi_native(&HUEY)` instead of `hueyhifi::build_huey_hifi(&HUEY)` (`hueymodel::build_huey_mesh(false)` still returns the port) | handles unchanged; three meshes added under `lodNear` (`doorwayRefitSkin`, `doorwayRefitLining`, `cabinCeiling`); contact heights unchanged (skid bottoms at -1.84); `animate` unchanged; skids 0.05 m inboard |
| Village houses | `ngc_models_world::arch::set_scale_refit(true)` around the chunk builds (with `set_arch`), or `arch::with_scale_refit(|| ...)` | doors 1.98 x 0.86 m clear over the floor, ground-floor sills 0.85 m, cottage eaves 2.9 m; the rooms (ngc-world `rooms.rs`) must follow (request) |
| F/A-18A, F-14A, CH-46E, C-130, SR-71A, MV-22 | unchanged | |

Pictures from the program: none taken (this branch has no program build and the picture queue was long); the
evidence is the instrument's overlays. Wanted when the program calls the refit: the Marine standing in the UH-1H's
door, seated on its floor in the door, and at a house's front door (the placement switch is a request).

## Improvements

Done in this pass: an instrument that measures any built model without a window (bounds, slabs, rays, three-view
masks, the fit against a trace, PNG overlays); one scale table for men, aircraft, vehicles, houses, ship and roads with
its sources, pinned; the UH-1H's doorway, cabin ceiling and skid track to the TM; the village houses' doors and sills
measured from their floors.

Seen and not done (what it would take):
- **The F/A-18A canopy** (above): a refit of the exterior and the interior cockpit together, the eye with them.
- **The rooms behind the houses' refit**: the switch moved into ngc-world `rooms.rs`, its doors, windows and
  cottage ceiling reading it (half a day; a golden for the refit-on plan).
- **A full-size carrier** (the user's decision): the deck at 1.0 instead of 0.43 means a 298 m hull and island,
  catapult and wire spacing at Midway's stations (the 1970 plan is traced already at its own scale: x 1/0.433), the
  parking plan rebuilt for a 37 m wide bow, the deck crew walking times (2.3 x), the sea state and the LSO's glide
  slope geometry recomputed; the island doors to the 26 x 66 in standard at the same time.
- **A placement switch in the program** (`--stand <place>`) and the picture test of goal 0.
- **The mid and far levels of the UH-1H's doorway** (0.04 m a side, 0.125 m at the header, sub-pixel past their
  switch distances): a refit of their skins' alpha for completeness.
- **The CH-46E**: a NATOPS cabin figure (none is open) would settle its cabin width and let its cabin, ramp and seats
  be measured against the man the way the UH-1H's now are.
- **Every model in the program measured the same way at every change**: `examples/scale.rs` and `examples/fit.rs`
  run in seconds; a CI step would catch a refit or a port that drifts in scale.

## Native departures

- **UH-1H, `build_huey_hifi_native`**: the JS builds the doorway 1.96 x 1.37 m, the cabin open to 1.45 m and the
  skids 2.707 m over the tubes; the native refit builds them to TM 55-1520-210-10 (1.88 x 1.245 m, 1.36 m, 2.606 m),
  the scale a man is measured against. The JS's model is `build_huey_hifi` (unchanged); a program switch between the
  two (`--huey-port`) is a request to the program's agent.
- **Village houses, `arch::set_scale_refit(true)`**: the JS sizes doors and ground-floor windows from the shell's y 0
  while its floors stand 0.27 m higher (doors 1.82 m clear, 1.67 m in a cottage; sills 0.69 m); the refit measures
  them from the floor (doors 1.98 x 0.86 m, sills 0.85 m, cottage eaves 2.9 m). Off, the exact port.

## Requests

- ngc-air (the flight models): the F/A-18A's and F-14A's gear points sit on the drawings' static ground line and the
  springs then compress a further 0.05-0.12 m when parked: the aircraft sit lower than drawn and pitch tail-down. The
  gear points' rest y should be the static ground minus the static stroke (`y_contact - m g share / k`), so that
  parked they stand where the drawing stands them.
- ngc-world (`rooms.rs`): move the scale refit switch and its sizes (`set_scale_refit`, `door_head`, `door_half_refit`,
  `ground_window`, `COTTAGE_EAVES`, now in ngc-models-world `arch.rs`) into `ngc_world::rooms` beside `LIFT`, and
  have `house_plan` (`dw`, `dh`, the cottage's `fh`) and `around_wins` read them, so the rooms' door gaps, door
  leaves and window holes match the refitted shells.
- ngc-air: the UH-1H's skid contact points 0.05 m inboard with the refit (2.606 m over the tubes).
- The program: `build_huey_hifi_native` and `arch::set_scale_refit(true)` behind a switch (`--port-models` to get
  the JS's back).
- The program: a switch to stand the Marine at a named place beside an aircraft (`--stand huey-door|hornet-ladder|
  tomcat-rail|ch46-ramp|house-door`), for the picture test.
