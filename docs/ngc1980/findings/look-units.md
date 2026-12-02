# look-units: blueprint-first rebuilds of every real-world unit (2026-10-29)

Branch `ngc/look-units` from `ngc/shader-library` f8abdbb. Method: the milsim-blueprint skill (pin one airframe and
date, open-access drawings, cited dimension table, trace, loft, fit IoU >= 0.97 / max gap ~1 % per view, dated-photo
side-by-side, cockpit panels traced from the manual). Audit of every unit: [BLUEPRINT-AUDIT.md](../BLUEPRINT-AUDIT.md).
Evidence: `docs/ngc1980/evidence/look-units/<unit>/`. Headless timings are SwiftShader: relative only.

## 2026-10-29 - Audit: which models are drawn, which are boxes

**Finding:** none of the units outside the Huey / Tomcat workstreams was built from a drawing. All are primitives or
hand-typed rings inside overall dimensions from a TM or Jane's. Four real items exist twice (LCM-8, Phalanx, Sea
Sparrow, the M113 hull of the M163). **Evidence:** BLUEPRINT-AUDIT.md (19 real units, sources and licences found).
**Action:** rebuild in the briefed order, one unit per commit.

## 2026-10-29 - F/A-18A Hornet: pin, sources, dimension table

**Pin:** FSD #3, BuNo 160777, Naval Air Test Center, the carrier-suitability jet (USS America, Oct-Nov 1979); in summer
1980 only the eleven FSD jets exist (VFA-125 forms Nov 1980). The game's player jet already was this airframe.

**Sources** (`docs/ngc1980/reference/fa18a/SOURCES.md`): NASA Dryden F/A-18 three-view (Commons, 2865 px, PD); NASA
F-18 HARV three-view (3030 px, PD: an F/A-18A, used for the hook); NATOPS A1-F18AC-NFM-000 (2008, US Navy, PD) para
1.1.2 dimensions and fig. FO-1 front cockpit F/A-18A; dated USN photos of 160777 (USS America 1979) and 160775 (KA-3B
tanking, April 1979).

| Dimension | Value | Source |
|---|---|---|
| Length | 56 ft = 17.07 m (nose tip to stabilator tip) | NATOPS 1.1.2; drawing calibrated on it: 111.42 px/m |
| Span over tip rails | 37 ft 6 in = 11.43 m (drawing reads 11.58 m, +1.3 %: drawing kept, both recorded) | NATOPS 1.1.2 / NASA three-view |
| Span with AIM-9s / folded | 40 ft 5 in = 12.32 m / 27 ft 6 in = 8.38 m | NATOPS 1.1.2 |
| Height to fin tops | 15 ft 3 in = 4.65 m (side view 4.72 m, front view 4.63 m) | NATOPS 1.1.2 / NASA |
| Height to closed canopy | 10 ft 6 in = 3.20 m (drawing 3.36 m on its ground line) | NATOPS 1.1.2 / NASA |
| Wheelbase / main track | 5.51 m / 3.09 m (Jane's 5.42 / 3.11) | NASA side / front view |
| Nose tip to main wheels | 11.08 m (old model 9.2 m) | NASA side view |
| Wing LE sweep / anhedral | 25.5 deg / 3.2 deg | NASA top / front view |
| Fin cant | 20 deg (front view reads 18-21 deg) | NATOPS fig. / NASA front view |
| Nozzle exit | centres x +-0.38, y -0.12, z 6.05; exit r 0.30 (cruise) | NASA side / top view |
| Hook | pivot (0, -0.66, 3.22), arm 2.97 m, tip on the deck at z 5.89 | NASA HARV side view (114 px/m on its wheelbase) |
| Design eye | (0, 0.88, -5.05): 0.43 m under the canopy top, 0.93 m aft of the bow | NASA side view |
| DDI display / standby dials | 5 in / 2 in and 3 in: 2126 px/m on FO-1 | NATOPS FO-1 |

Frame: the sim's (origin at the CG, main wheel centres z 0.6, wheel contact y -2.05) so jetfm's physics stays put;
the airframe moved round it. Conversion once, in `game/js/units/air/hornetgeo.js` (G).

## 2026-10-29 - F/A-18A: the box model was 17 % short ahead of the main gear

**Finding:** on the NASA three-view the old model's silhouette fit was side IoU 0.674 (max gap 2.18 m), top 0.784,
front 0.788: nose to main wheels 9.2 m against the drawn 11.08 m, the wings and LEX hand-placed, the fins 0.5 m too
far aft, the nozzles 1.8 m aft of the real exit. **Evidence:** `evidence/look-units/fa18a/ref_side.png`,
`ref_top.png`, `ref_front.png` (left: before). **Cause:** 17 hand-typed rings and slab outlines, no drawing.
**Action:** rebuilt from the trace:
* `tools/blueprint/fa18a/` (configs, `merge.mjs`, `fitall.mjs`, `panel-fo1.json`) -> `units/air/fa18trace.js`.
* `units/air/hornetgeo.js`: fuselage loft (superellipse sections from the side/top trace, tumblehome and crown from
  the front view, arc-length UVs), canopy loft on the drawn sill with the fairing behind the seat, D-section intake
  ducts with splitter gap, the LEX from the traced top outline, airfoil wings / stabilators / canted fins on the traced
  planforms (control surfaces as chord strips of the same airfoil, so they close flush), stabilator actuator fairings,
  F404 nozzles at the drawn stations.
* `jetmodel.js` keeps every handle, name and the animate() / hookTip() / parts API; JET constants now come from the
  drawing (gear, hook, stations, EYE, SEAT, COCKPIT_SHIFT).

**Fit after** (`node tools/blueprint/fa18a/fitall.mjs`, masks from `dev/jet-preview.html?ref=<view>&mask=1`):

| view | IoU before | IoU after | max gap after |
|---|---|---|---|
| side (fins and the AIM-7 masked) | 0.674 | **0.987** | 0.099 m (0.58 %) |
| top (planform, runs through the centre line) | 0.784 | **0.980** | 0.18 m (1.05 %) without the 9 trailing-edge columns z 2.20-2.29; 0.72 m with them (the TE runs parallel to the columns: a 1 px offset reads as metres) |
| front (canopy + intake bands) | 0.788 | **0.981** | 0.072 m (0.42 %) |
| front canopy band | 0.668 | 0.977 | 0.072 m |
| front intake band | 0.903 | 0.983 | 0.054 m |

Residuals on the configuration list, not fudged: the AIM-7 Sparrows semi-recessed under the nacelles (in the drawing,
not carried by the game's jet), the front view's lower belly (0.04-0.08 m lower than the side view says: the views of
the drawing disagree by that much; front registered on the canopy top).

## 2026-10-29 - F/A-18A: 160777 was white and blue in 1979, not gull grey

**Finding:** the model wore the fleet gull grey over white with an INFERRED day-glo fin band. The dated USN photograph
of 160777 trapping aboard USS America in 1979 shows the McDonnell Douglas FSD scheme: gloss white, dark blue wing tops
and LEX, a blue band down each fin's leading edge widening to an all-blue tip with the FSD number in white, a cream
radome tip; 160775 (April 1979) shows the same scheme with MARINES aft of the intake insignia on the right side and a
thin blue chine stripe. **Evidence:** `reference/fa18a/photo-yf18a-160777-uss-america-1979-hires.jpg`,
`photo-yf18a-160775-ka3b-1979.jpg`; `evidence/look-units/fa18a/proportions.png` (photo left, model right).
**Action:** repainted; the fin band is a chord station of the fin loft (no stair-steps); NAVY on the left side is
INFERRED (the FSD jets' split titles; not in either photo).

## 2026-10-29 - F/A-18A cockpit moved with the airframe; main panel traced from FO-1

**Finding:** fixing the airframe put the design eye 0.70 m further forward and 0.10 m lower than the old cockpit; and
the old panel had its DDIs at x +-0.255 (6.8 cm too far out) and 12 cm low against the UFC. **Action:** jetcockpit.js
is built in its old frame and shifted as a block (`COCKPIT_SHIFT`); `JEYE` follows; the HUD projection works in the
build frame (no change in conformality). The main panel items sit at their FO-1 centres (`PANEL_FO1`, scale from the
5 in DDI, checked on the 2 in and 3 in standby dials to 4 %); the seated pilot figure uses `JET.SEAT`. Coaming strips
close the gap between the consoles and the narrower drawn canopy rail. **Evidence:** `evidence/look-units/fa18a/`
cockpit shots. Deviations (in panel-fo1.json): the right vertical panel is not modelled, so the caution light panel
stays on the main panel face; the EFD keeps its landscape canvas at the traced centre.

## 2026-10-29 - F/A-18A: levels of detail and budgets

**Finding / action:** LOD0 the full model; the lofted skins have mid (1/6) and far levels; past 700 m the whole jet is
two draws (coarse skins + wings, LEX, fins, stabilators baked at rest), every separate part dissolves by 700 m (small
fittings, decals, lamps by 180 m). `perfbudget.mjs`: hornet 59 draws / 9.6 k tris at LOD0, 67 / 13.5 k at 200 m,
20 / 6 k at 800 m (budget 160 / 110 / 40 draws): `enforce: ALL`.

## 2026-10-29 - F/A-18A: tests

| check | result | base (shader-library, same machine) |
|---|---|---|
| `node tools/check.mjs syntax` | 565/565 | |
| `node tools/check.mjs types` | 605 (baseline 606) | 606 |
| `scenes/jetmodel.mjs` (wheel contacts, hook tip on the drawn hook, cockpit volume clear, every surface sense) | PASS 4/4 | (old contract) |
| `scenes/jettrap.mjs` (trap with the moved hook and gear) | PASS 7/7 | |
| `SCENE=jettrap.mjs scenes/mergecheck.mjs` | PASS 8/8 | |
| `scenes/perfbudget.mjs` (hornet now `enforce: ALL`) | PASS: 59 / 67 / 20 draws | 152 / 160 / 160 |
| `scenes/jet.mjs` | 6/10 | 6/10, identical failures (keyboard throttle ramp under load) |
| `scenes/hornetcockpit.mjs` | 9/11, then 6/12 | 10/10 twice |

**Finding (open):** hornetcockpit fails at `waitFor apu === "READY"`. A debug run shows the APU timer advancing
normally (READY 12 s of jet time after the click, ~66 s wall, the same as base). snap.mjs's waitFor also gives up once
40 s of wall time have passed if a single frame then takes over 1 s. The new jet adds about 8 shader programs (LOD and
dissolve ranges: 21 against 13 outside, 26 in the cockpit). Compiling these when the view first turns to the console
plausibly causes that >1 s SwiftShader frame. **Action taken:** every part dissolves on one range (700 m), and all
paints are smooth Phong (one variant less). **Remaining:** a shader prewarm at jet build (renderer.compile) would remove
the first-look compile on real GPUs too. That is a main.js / jetplay change, left for the owner of the render loop.

## 2026-10-29 - F/A-18A: shader precompile, lighter LOD0 skin (coordinator: "precompile the Hornet's shaders")

**Action:** jetplay.js compiles every program of the jet and its cockpit right after the jet first draws (a
one-triangle warm-up handle catches renderer / camera; the compile runs in a setTimeout after that frame: compiling
inside the render pass broke three's state, `Cannot read properties of null (reading 'state')`). No main.js change. The
LOD0 fuselage dropped from 150 x 48 to ~115 x 36 quads (fit unchanged: side 0.986, top 0.980, front 0.981). Smoke
and flare ports moved to the drawn nozzle / belly stations.

**Finding (load, not logic):** hornetcockpit with the precompile: 9/10 (FUEL LO), 10/10 (flagged only for a source edit
mid-run), 9/11 (APU READY) in three runs; base 10/10 in three runs. Measured cockpit frame times on the cat in the same
session (SwiftShader, res 0.6, a loaded machine): median 1.37 s (base 1.08 s) looking out ahead, 0.87 s (0.82 s) at the
panel, 0.45 / 0.48 s (0.43 / 0.48 s) at the consoles. Frames sit near the 1 s limit of snap.mjs's waitFor (it gives up
once 40 s have passed and a single frame takes over 1 s). The base trips that limit less often, the new jet a little more.
On a real GPU these are 1-2 ms frames.

## 2026-10-29 - CH-46E Sea Knight: pin, sources, dimensions

**Sources:** NADC-81118-60 (Naval Air Development Center 1981, DTIC ADA134320, public domain) fig. 2-1 "Helicopter
Geometry": a dimensioned three-view of the CH-46E, the master; a dated 1983 USMC photo of an HMM-261 CH-46 on USS Guam.
No CH-46 NATOPS manual is publicly available (only sold copies), so the cockpit panels were not traced; the CH-46
cockpit (ch46cockpit.js) is unchanged.

| Dimension | Value | Source |
|---|---|---|
| Fuselage length | 45 ft 8 in = 13.92 m (calibration: 99.4 px/m) | fig. 2-1 |
| Rotor diameter | 51 ft = 15.54 m (the figure's top view draws 50 ft) | fig. 2-1 label, NNAM, NASM |
| Hub spacing | 33 ft 4 in = 10.16 m label; STA 96.1 / 492.4 = 10.07 m, drawn 10.06 m | fig. 2-1 |
| Height to the aft hub | 16 ft 8 in = 5.08 m (drawn 5.10 m) | fig. 2-1 |
| Wheelbase | 24 ft 10 in = 7.57 m (drawn 7.52 m): nose 5.08 m ahead of the hub midpoint, mains 2.43 m behind | fig. 2-1 |
| Main gear track | 3.78 m (top view; the front view's 14 ft 4 in reads 8 % short: the front view is too small to trust) | fig. 2-1 |
| Cabin width | 7 ft 3 in = 2.21 m (top view 2.24 m) | fig. 2-1 |
| Shaft angles | 9.5 / 7.0 deg forward of the datum; the datum sits 3.4 deg nose-up on the gear -> 6.1 / 3.6 deg | fig. 2-1 |

## 2026-10-29 - CH-46E: rebuilt on the drawing

**Finding:** the old model (20 hand stations, a level box cabin 2.26 m tall, nose gear at -4.6, mains 1.6 m aft)
fit fig. 2-1 at side IoU 0.833 (max gap 0.96 m), top 0.888. **Action:**
* `tools/blueprint/ch46e/`: the side view traced by trace3view.mjs from a cleaned copy (the dimension extension lines
  closed the area under the belly); the top view, crossed by blades and disc arcs, read by a column scan in `merge.mjs`
  (outermost run inside the cabin / sponson band, to the line's centre; blade crossings left null) -> `ch46trace.js`.
* `ch46model.js`: fuselage stations every 0.06-0.2 m from the traced profiles (side outline, the drawn cabin roof line
  under the pylons, top-view widths; the nose rounds into a bulb), pylons with traced tops, sponsons with the top view's
  plan (bulging to x 2.0 only between z 1.0 and 2.55), round cabin windows and the escape hatch at the drawn stations,
  gear, hubs (2.53 / 3.33 m, 10.06 m apart), shaft tilts 6.1 / 3.6 deg, blades 51 ft, nacelles on the pylon flanks, the
  ramp as the drawn sloping underside (hinge z 3.55, 3.77 m, lip on the deck when lowered). The drawn 3.4 deg nose-up
  posture is kept (the cabin floor starts at z -4.3: ahead of it the drawn belly rises to the floor line).
* `ch46fm.js`: gear contact points moved to the drawn stations (were INFERRED).

**Fit after** (`node tools/blueprint/ch46e/fitall.mjs`, masks from `dev/ch46-ref.html?ref=<view>&mask=1`):

| view | IoU before | IoU after | max gap after |
|---|---|---|---|
| side (masts, gear masked) | 0.833 | **0.985** | 0.22 m (1.59 %): the pylon's trailing-edge corner and the forward mast's edge |
| top (to z 6.15) | 0.888 | **0.977** | 0.20 m (1.45 %) without z 1.15-1.21, where the drawn sponson outline has a break; 0.48 m with it |

**Deviations (on the list, not fudged):** aft of z 6.15 the drawing's plan tapers to 0.5 m at the tail while the ramp
(the squads walk on it) stays 2 m wide; the flight model keeps its 50 ft rotors and its hubs 0.3 m lower with 4.5 deg
shafts (fig. 2-1 gives STA / WL and 9.5 / 7.0 deg: for the flight-model owner).

**Levels (perf recipe):** past 700 m the CH-46 is one coarse draw (fuselage every 4th station, pylons, sponsons);
every other part dissolves by 700 m. `perfbudget.mjs`: 54 / 54 / 3 draws at near / 200 m / 800 m (budget 160 / 100 /
40): `enforce: ALL`.

**Tests:** `scenes/ch46fly.mjs` (the player's CH-46 end to end: cold start, 13 Marines up the ramp, flight, landing,
dismount) 16/19 on look-units and 16/19 on the base under the same load, identical failures (the boarding waitFor and
the 45 kt waitFor time out at ~1 fps in SwiftShader); every screenshot checked (deck, cockpit, cabin, LZ, dismount).
* `SCENE=ch46capture.mjs scenes/mergecheck.mjs` (the AI CH-46 taking SANDBAR): no merged part moved (`bad: []`). The
  scene's AI waitFors timed out at ~1 fps: 3/14 expects; the AI did lift off and fly to the LZ. **UNTESTED against the
  base:** the base comparison run was stopped part-way when the PC was handed back. Rerun both on a quiet machine
  before merging (ch46capture on look-units and on ngc/shader-library).

## 2026-10-29 - C-130H / KC-130R Hercules: pin, sources, dimensions

**Pin:** KC-130R of VMGR-352 (the game's existing markings: tail code QB, BuNo 160021 for flavour), summer 1980: a
C-130H airframe with T56-A-15s, four-blade 54H60 props, pylon tanks and refuelling pods.

**Sources** (`docs/ngc1980/reference/c130h/SOURCES.md`): the USAF technical-order three-view of the C-130A (late,
radome nose) from Commons (U.S. military, PD). Every main dimension is labelled: 97 ft 9 in, 132 ft 8 in, 38 ft 4 in,
tailplane 52 ft 8 in, wheelbase 29 ft 4 in, mains 5 ft apart, track 14 ft 3 in, nose wheel 11 ft 8 in, dihedral
2 deg 31 min. The H keeps the A's outline. Only the props (15 ft 1 in on the A, 13 ft 6 in on the H) differ, and they
come from the H's figures in c130fm.js. Dated photo: KC-130R BuNo 160625, VMGR-252, refuelling AV-8As, 1978-12-01
(USMC, PD). No public C-130H flight manual with panel figures was found, so the flight deck panels are not traced. The
deck module keeps its simplified C-130H layout.

**Finding: the scan is squashed 2.9 % vertically.** The horizontal labels read exactly (39.57 / 39.64 px/m). The
vertical ones read short: the height by 3.0 %, the prop circle by 2.7 % (175 px tall, 180 px wide), and the top view's
length by 3.4 %. `tools/blueprint/c130h/correct.mjs` stretches the image by 1.029 vertically, so one scale serves both
axes. The traces and the fit use the corrected image. The dimension table is in SOURCES.md.

## 2026-10-29 - C-130: the old model's hold was 3.2 m too long, its nose 1.0 m too long, its wing 0.86 m too high

**Finding** (fit against the corrected drawing, ngc/look-units base): side IoU 0.862 (max gap 1.34 m), top 0.874
(1.14 m).
- The nose sat 12.55 m ahead of the wing's LE. The drawing gives 11.55.
- The props were 3.6 m ahead of the LE. The drawing gives 2.3.
- The ramp hinge was 21.9 m behind the nose (hold 17.75 m). The drawing gives 18.7 m (hold 14.5 m). The cargo
  compartment is 41 ft (12.5 m) plus the ramp.
- The tail cone behind the cargo door was 1.9 m long. The drawing gives 5 m.
- The radome and flight deck were up to 0.5 m too wide in plan.
- The wing's mean line was 0.86 m too high: it sat above the roof instead of on it.
- The tailplane was 0.9 m too high.
- The nacelles were 0.24 / 0.48 m too far inboard.

**Action:** the fuselage was rebuilt from the trace, and the rest was placed from the drawing's views. Result: side
IoU **0.983** (max gap 0.23 m, 0.76 %), top **0.989** (0.28 m, 0.93 %).
- `c130trace.js/.json` comes from `tools/blueprint/c130h/merge.mjs`:
  - the roof line and the plan are traced by trace3view;
  - the belly and the radome are read by a column scan, because the flood tracer closes the gap between belly, wheels
    and ground line;
  - columns more than 8 cm off their neighbours' median are breaks in the line and are nulled;
  - excluded: the A's edge-on prop line, the flight deck mast, the nose gear doors and the wheels.
- FUS is sampled from the trace at 41 stations. Kept on exact stations: the glazing frame lines (old -12.3 .. -9.4,
  now -11.53 .. -8.63), the para doors (4.39 / 5.35), the ramp hinge (5.9), the ramp's end (9.02) and the upper door's
  hinge (11.85).
- Wing:
  - root LE -1.23, chord 4.93; taper from 5.75 m out; tip chord 2.13 with its LE 0.34 m aft;
  - front view: root upper surface 2.13, lower 1.30;
  - dihedral 2 deg 31 min outboard;
  - the section gets the drawn thickness (it was 70 % of t).
- Nacelles at 5.08 / 10.18 m. Hubs 3.81 m up (front view). Prop plane -3.55. Each tailpipe exits at its own wing TE.
- Fin from the side view: dorsal fillet, LE to an 8.52 m tip, a vertical rudder hinge at 14.9, the drawn leaning TE
  and the rounded cap. Tailplane at y 1.57, with the drawn plan and a straight elevator hinge at 14.75.
- Sponsons -3.42 .. 3.8 (their section was already right). Gear at the drawn stations: nose -9.05, mains -0.16 / 1.38,
  x 2.17. Crew door, portholes, hatches, para doors, ramp, beacons, nav lights and decals moved onto the new skin.
  (The old "rescue" arrow floated 0.4 m off the skin. It now sits on it.)
- The wing fairing is a loft that rises to the drawn 2.38 crest (it was a box).
- From outside, the flight deck reads as a room through its windows: a deck floor over the nose wheel well, and the
  bulkhead is now drawn on both faces. Before, the red troop seats showed through the side windows.
- The KC-130 tanks hang between the nacelles. Their noses sit behind the prop plane, clear of both discs. The pods
  hang a metre under the wing.
- c130fm.js: ENG_X / ENG_Y / PROP_Z, GEAR, HULL, DOOR and RAMP_HINGE match.
- The hold keeps its floor (FLOOR_Y -1.45) and its front bulkhead (now -8.6). The seats run from the bulkhead to the
  para doors (12.2 m).
- The flight deck (c130cockpit.js) moved as a block by C130M.DECK_SHIFT (0, -0.08, +0.77). Only the nose lining,
  glass and frames stay in the airframe frame, built from FUS. DECK_EYE follows EYE_L (-9.78).
- The public API is unchanged (C130M, createC130Sim, buildC130Deck). Its values moved: DOOR, DOOR_Z, RAMP_HINGE,
  CARGO_DOOR_HINGE, GEAR, ENG_X, ENG_Y, PROP_Z, EYE_L/R. New fields: NOSE_Z, TAIL_Z and DECK_SHIFT.
- Span and length are unchanged (40.44 / 29.79), so the air base hangar (40.4 x 29.8) still fits.

**Known deviations:**
- The hold is 14.5 m long, against the real 12.5 m. The flight deck module is short: it was built 1.15 m long behind
  the eye, and the real flight deck is ~4 m with the crew rest. The hold's front bulkhead therefore sits 2 m forward
  of the real one.
- The C-130A drawing shows an extra side-door outline ahead of the sponson. The H has no such door, and it is not
  modelled.

**Evidence:** `docs/ngc1980/evidence/look-units/c130h/`

**Fixed on the way:** the nose wheel doors were inverted: they hung open with the gear up and were nearly shut with
it down. They now hang splayed with the gear down, clear of the ground, and swing shut flush once the gear is up.

## 2026-10-29 - C-130: levels of detail and tests

**Levels** (renderkit/lod.js; counted on dev/c130-ref.html): 143 draws / 11.3k tris at LOD0 and 200 m, 79 at 800 m,
2 past ~1000 m. The far level is one merged draw (the fuselage on every other station, wing, tail, nacelles, sponsons,
tanks, the control surfaces at rest), plus the HF wire. Parts under 1.5 m across dissolve by 250 m, the rest by 900 m.
The C-130 is not in the game scene at start, so perfbudget.mjs can't count it. The numbers come from the dev page.

**Tests** (the machine was shared with other agents' scene runs, load ~20):
- c130model.mjs: 2/2 PASS (span 40.98 with the nav lights, length 29.77, height 11.81). The scene's framing moved to
  the new door, ramp, nose and tail stations, and its span target went from 40.6 to 40.8.
- c130.mjs: 8/8 PASS (deck views, autopilot, condition lever clicked through its projected hit box, drop run,
  take-off, cold start).
- Flight deck look-around, base vs new (six views): the same deck, now under the traced nose's lining. Evidence
  deck-base-vs-new-*.png.
- airdrop.mjs: not judged. A Backslash press now opens the voice "Command radio" panel (voice/commandpanel.js, from
  the shader-library merge) on top of the board, so the scene never orders the drop. This is independent of the C-130
  and should go to the coordinator. The run was stopped after its first five shots.
- c130jump.json: navigation timeout at 30 s, twice, under load (the main game page). Not judged.
- Types 572 (baseline 572). Syntax: all modules pass.

## 2026-10-29 - C-130H / KC-130R flight station: research (look-units-2)

**Sources** (`docs/ngc1980/reference/c130h/SOURCES.md`): no C-130H flight manual is public, but the USAF flight manual
for the C-130B / HC-130B / C-130E is: **T.O. 1C-130B-1, 13 Nov 1970** (usaf-sig.org technical-order library, a scan of
a U.S. Air Force publication, public domain). The E's flight station is the 1980 H's arrangement (the H changed the
engines and avionics). Its section I has every figure the skill asks for: fig. 1-3 general arrangement (crew stations,
bunks, galley, ladder), 1-5 flight station photo, 1-6 / 1-7 pilot's and copilot's stations, 1-8 / 1-9 side shelves,
1-10 overhead control panel, 1-11 main instrument panel, 1-15 throttle quadrant, 1-16 flight control pedestal, 1-20
engine instrument panel, 1-59 control wheels, 1-76 / 1-77 pilot's and copilot's instrument panels with legends, 1-86
crew seats. Dated photographs: USMC KC-130F flight deck 1966 (CC BY 2.0, USMC History Division), RNZAF C-130H NZ7005
1998 (original analogue panel, CC BY-SA 2.5), USCG HC-130H 2008, RNoAF C-130H museum 2018 (CC BY-SA).

**Finding: the old flight deck was a look-alike, wrong in its main lines** (checked against the T.O.):
- the **condition levers were on the overhead**; the T.O. puts them on the pedestal's quadrant, right of the throttles
  (fig. 1-16 item 8, "four pedestal-mounted condition levers", p. 1-25), in the order AIR START (forward, spring loaded)
  / RUN / GROUND STOP / FEATHER (aft);
- the **navigator sat on the left** at a table by the pilot; the T.O. puts him **behind the copilot, facing outboard**
  (p. 1-8), the flight engineer on the centre line behind the pilots;
- the **main panel was 3.1 m wide**, an even grid of same-size dials; the traced E panel is **1.37 m** (scale from the
  3 ATI airspeed case and the 5 in ADI, checked on the 2 in engine dials: tools/blueprint/c130h/panel.mjs), with the
  basic-T round each pilot's ADI, a 4 x 8 stack of 2 in engine gauges (torque, rpm, TIT, fuel flow, oil temperature,
  oil pressure, oil quantity, oil cooler flap: fig. 1-20; the old stack had 4 x 4), the gear lever and hydraulic panel
  on the **copilot's** side, the flap position indicator on the copilot's panel, fuel quantity on the **overhead**;
- the pilots sat at x +-0.62 with the panel's dials far outboard; the traced ADIs are at -0.378 / +0.437 and the seats
  now at +-0.42 either side of a 0.36 m pedestal;
- a big **elevator trim wheel** on the pedestal: the C-130 has none (electric tabs: switches on the wheels, the
  pedestal's trim tab panel, fig. 1-16 item 22, 1-59);
- the overhead carried four engine oil gauges (they are on the main panel's engine stack) and lacked the fire panel's
  stripes, the fuel panel and the electrical / air conditioning / anti-icing panels;
- the **flight deck ended 2 m short**: its back wall was at z -8.65 and the cargo compartment ran 14.5 m to the ramp
  hinge, against the real 41 ft (12.5 m). The T.O.'s fig. 1-3 has the crew bunks, galley and the ladder down to the
  crew entrance behind the pilots, ending at the forward cargo compartment bulkhead.

## 2026-10-29 - C-130 flight station rebuilt on the T.O. figures

**Action** (`game/js/units/air/c130cockpit.js`, rewritten; public API unchanged: `buildC130Deck()`, `DECK_EYE`,
`DECK_EYE_PITCH`, every hit-box id kept):
- **Trace:** `tools/blueprint/c130h/panel.mjs` turns the pixel tables read off figs. 1-76 / 1-77 sheet 4 (pilot's and
  copilot's panels, 0.5 mm/px from the 3 ATI cases and the 5 in ADIs), fig. 1-11 (the engine stack and the outline, 0.71
  mm/px), fig. 1-10 (overhead, 0.8 mm/px from its 2 in fuel dials) and fig. 1-16 (pedestal; its 0.36 m width INFERRED)
  into `panel-c130e.json` / `game/js/units/air/c130panel.js`: 101 panel items with their figure item numbers and legend
  names, the panel outline, 11 overhead sub-panels and 27 controls, 16 pedestal panels and 16 controls. Overlays of
  the table on the figures: `evidence/look-units/c130h-deck/trace-overlay-*.png`.
- **Panel:** the face is the traced outline extruded with a real cut-out for every dial (round) and case (square); every
  instrument sits at its traced centre and size with a face drawn from the T.O.'s instrument: the "KNOTS x100" airspeed,
  the grey-over-black ADI ball with the slip ball under it (the E panel has no separate turn and slip), the counter-pointer
  altimeter, HSIs with course and DME windows, RMIs / BDHIs with bearing needles to the DZ beacon, the three trim tab
  position indicators, the 32-dial engine stack of fig. 1-20, the copilot's gear panel (wheel knob, three position
  windows) and hydraulic panel (seven pressure dials), the placards (the airspeed limitations verbatim). Paint from the
  1998 RNZAF and 1966 USMC photographs: grey face, black cases and sub-panels, light grey engine panel, black coaming.
- **Glare shield** follows the panel's top edge forward to the windscreen glass, carrying the pilot's radar indicator
  (APN-59 scope, live) and the two angle-of-attack indicators.
- **Pedestal** (fig. 1-16): the quadrant hood with four paddle throttles (fig. 1-15: 0 max reverse, 18 ground idle, 34
  flight idle, 90 take-off) and the four condition levers right of them (AIR START / RUN / GROUND STOP / FEATHER, front to
  back), the friction knob, the trim tab panel, the autopilot controller and control panel, the flap lever, the ADS panel
  (the RAMP & DOOR switch moved here from the side shelf), the radios as painted sub-panels.
- **Overhead** (fig. 1-10): sloping from the windscreen's top frame back over the pilots; the four engine start buttons
  at its front, the striped fire emergency panel with the four engine T-handles and the GTC's, the fuel panel with eight
  tank gauges and the totalizer, the electrical, GTC, air conditioning and anti-icing panels; battery, GTC start, bleed
  air and autofeather switches at their panels (autofeather's place INFERRED).
- **Stations:** pilots' seats (fig. 1-86) at x +-0.42, eyes over them (`C130M.EYE_L/R` [-+0.42, 1.0, -9.78]); control
  wheels on floor columns (fig. 1-59); pedals under the panel; side shelves with the paratroop panels (fig. 1-8 / 1-9);
  the flight engineer on his pedestal seat on the centre line; the navigator behind the copilot facing outboard with his
  table, stowage cabinet, radar scope and Doppler; circuit breaker panels on the walls; crew bunks (aft right), galley
  (aft left), the ladder well down to the crew entrance, the overhead escape hatch.
- **Hold back to 41 ft:** the flight station now runs to the forward cargo compartment bulkhead at z -6.62
  (`C130M.CARGO_FWD_Z`); c130model.js has the crew entrance under the flight station (lining, its forward wall, the
  bulkhead with the doorway in its lower left, the ladder), the hold lining and the troop seats from -6.62 (11.0 m to the
  para doors), the cargo floor to the ramp hinge 12.5 m (was 14.5 m). `C130M.DECK_SHIFT` is [0, 0, 0] (kept for the API).
- **Draws:** the static parts merge (renderkit/merge.js, `mergeStatic`, movers listed) and the small dial faces share one
  1024 px atlas, the lamps another: 458 meshes -> 141 draws for the whole flight station; `mergeRec.check()` stays
  empty after the controls move. The atlas uploads at a third of the frame rate.

## 2026-10-29 - C-130 flight station: proof, controls, deviations

**Panel trace check** (`tools/blueprint/c130h/deckoverlay.mjs` on the straight-on render, 858 px/m): every dial's
rendered centre against the traced table: median 1.2 mm, worst 2.6 mm (the HSIs' square cases, engine 4 oil temperature);
sizes are the table's by construction. Evidence `evidence/look-units/c130h-deck/panel-render-vs-table.png`,
`trace-overlay-pilot-fig1-76.png`, `trace-overlay-copilot-fig1-77.png` (the table drawn on the T.O.'s figures).

**Seat views:** `seat-view-vs-fig1-5.png` (the T.O.'s 1970 photograph from behind the seats, model at the same place)
and `seat-view-vs-rnzaf-1998.png` (pilot's design eye vs the RNZAF C-130H photograph); eye views `01..09-*.png`.
The panel's size, the engine stack, the basic-T, the pedestal quadrant and the shelves read as in the photographs.

**Controls follow the input** (`controls-yoke-pedals-sign.png`, `controls-quadrant-sign.png`; scenes/c130deck.mjs sets
the inputs): column aft with pitch +1 (nose up), forward with -1; the wheel turns clockwise with roll +1; right pedal
forward with yaw +1; throttles forward to take-off (90 deg), aft to flight idle; condition levers AIR START (forward) ..
FEATHER (aft) at their own positions; flap lever aft for 100 %; gear handle down / up with the gear command. The same
deck.update drives the dev page, drop.js, airdrop.js and the air-base sortie (keyboard, gamepad and HOTAS all reach it
through ctl.pitch / roll / yaw and the sim's levers). **Camera:** the deck views (basecraft.js, drop.js, airdrop.js,
dev/c130.js) still start at DECK_EYE looking ahead (look yaw/pitch zeroed on V / entry), pointer lock on click, look
limits yaw +-2.6, pitch -1.1..+1.0, unchanged; DECK_EYE moved 0.2 m inboard to the traced seat line.

**Configuration table** (share done: 21 of 31 rows done, 9 partial, 1 not fitted):
| Item | Source | 1980 fit note | Status |
|---|---|---|---|
| Main panel outline, pilot / engine / copilot sections, bezel cut-outs | fig. 1-11 (E), 1-76 / 1-77 sh. 4 | E panel = H panel arrangement | done |
| Pilot basic-T: ASI, ADI (5 in), altimeter, HSI, VVI | fig. 1-76 items 29, 6, 10, 9, 14 | period faces (grey / black ADI ball, counter-pointer altimeter) | done |
| Pilot: RMI, BDHI, radar altimeter, clock, accelerometer, magnetic compass | fig. 1-76 items 33, 31, 25, 28, 2, 1 | | done |
| Pilot: trim tab position indicators (rudder, aileron, elevator) | fig. 1-76 items 20, 19, 18 | elevator tab live | done |
| Pilot: radio instruments selector, marker beacon, test panel, fuel correction panel, air diverter, card holder | fig. 1-76 items 13, 16, 11, 21, 22, 23 | legends painted, knobs not modelled | partial |
| Pilot: placards (airspeed limitations verbatim, approach speeds) | fig. 1-76 items 24, 32 | | done |
| Warning lights: door open, master fire, AP off, beam coupler off, low altitude, engine low oil | fig. 1-76 items 3, 12, 7, 8, 30, 17 | live where the sim has the state | done |
| Engine stack, 32 x 2 in gauges (torque, rpm, TIT, fuel flow, oil temp, oil press, oil qty, oil cooler flap) | fig. 1-20, 1-11 | oil qty / cooler flap static | done |
| Copilot basic-T + RMI, BDHI, clock, cabin altimeter, FAT, flap position | fig. 1-77 items 4, 6, 9, 13, 12, 23, 25, 15, 1, 2, 24 | | done |
| Copilot: landing gear panel (wheel-knob lever, three position indicators), landing / taxi lights | fig. 1-77 items 22, 21 | gear lever moves | done / partial |
| Copilot: hydraulic panel, 7 pressure gauges; LOX quantity; nacelle overheat lights 1-4 | fig. 1-77 items 19, 17, 3 | switches painted | done / partial |
| Glare shield, pilot's radar indicator (APN-59), AoA indicators | fig. 1-11 item 2, fig. 1-76 item 4 | radar scope live | done |
| Master caution and the caution strip on the glare shield | - | game annunciator, INFERRED (the E has separate lights) | partial (deviation) |
| Pedestal: throttles x 4 with friction knob, quadrant hood | fig. 1-15, 1-16 items 26, 27 | 0 / 18 / 34 / 90 deg detents | done |
| Pedestal: engine condition levers x 4 | fig. 1-16 item 8, p. 1-25 | AIR START fwd .. FEATHER aft | done (moved from the overhead) |
| Pedestal: flap lever, trim tab panel, AP controller + control panel, ADS panel (ramp & door) | fig. 1-16 items 16, 22, 13, 21, 19 | | done |
| Pedestal: radios (liaison, VHF nav/comm, UHF, TACAN, interphone, radio compass), temp datum strip | fig. 1-16 items 1-7, 11, 15, 17, 20, 24 | painted sub-panels | partial |
| Overhead: 11 sub-panels at the traced places | fig. 1-10 | | partial (painted, main controls modelled) |
| Overhead: engine start buttons x 4, fire T-handles x 4 + GTC, striped fire panel | fig. 1-10 items 11, 7 | | done |
| Overhead: fuel quantity x 8 + totalizer, AC frequency / volts, cabin rate / altitude, GTC dial | fig. 1-10 items 6, 5, 2, 3 | tank split INFERRED | done |
| Overhead: battery, GTC start, bleed air, autofeather switches | fig. 1-10 items 5, 3; autofeather INFERRED place | | done |
| Side shelves: pilot's (paratroop panel, lighting, oxygen, PA), copilot's (paratroop, prop controls, lighting) | fig. 1-8, 1-9 | para door switches a game liberty | partial |
| Control wheels (ram's horn, chart holder, emblem) on floor columns | fig. 1-59 | | done |
| Rudder pedals | fig. 1-6 / 1-7 (photo) | | partial |
| Pilot / copilot seats (tall tapered back, head rest, arm rests, rails) | fig. 1-86 | | done |
| Flight engineer's seat on its pedestal, centre line | fig. 1-3, 1-5, 1-86 | | done |
| Navigator's station (seat facing outboard, table, stowage cabinet, radar scope, Doppler) behind the copilot | fig. 1-3, 1-5 text | was on the left: moved | done |
| Crew bunks, galley, ladder well, escape hatch, back wall (oxygen, extinguisher, axe) | fig. 1-3 | places INFERRED within the figure | partial |
| Circuit breaker panels on the side walls | fig. 1-6, 1-7, 1-71.. | | partial |
| Windscreen, upper, side, lower side and chin windows; frames with their depth | three-view side + front, photos 1984 / 1996 / 1998 / 2014 / 2015 (glazing pass 2026-10-30) | cream-grey frames (photos) | done |
| Night lighting (red / white flood, instrument edge light) | fig. 1-8 controls | | not fitted |

**Deviations / open (not fudged):**
- (fixed 2026-10-30: the glazing pass below) The windscreen frames were the exterior model's: the real C-130 has
  more, smaller panes (the 1998 photo); the flight station's glazing frame layout is the next job there.
- Source is the C-130E manual (1970); differences for a 1980 KC-130R not drawn: the KC-130's refuelling panel (at the
  flight engineer's / in the cargo compartment), the H's later avionics boxes. Master caution / caution strip on the
  glare shield are a game annunciator (the E has separate warning lights).
- The pedestal width (0.36 m) and the places of the autofeather switch, the ladder well, bunks and galley are INFERRED
  within the figures; the tank split of the fuel gauges is INFERRED.
- Night lighting (red / white flood, edge-lit placards) not fitted.
- The navigator's station is now behind the copilot on the right: drop.js / airdrop.js views that looked at the old
  left-side navigator are unaffected (they use DECK_EYE + look angles).

## 2026-10-29 - #17 heavy-drop rigging on the Type V platform's TM figures

**Finding:** the platform was 2.74 m wide with 0.12 m panels, 0.2 m rails and 0.3 m honeycomb (all INFERRED); the
honeycomb carried two glue lines. **Sources** (`docs/ngc1980/reference/heavydrop/SOURCES.md`): TM 10-1670-268-20&P
"Type V Airdrop Platform" (US Army, public domain; read as text): width 108 in for every length, main / rear panels
101 x 24 x 2.5 in, side rails 6 3/8 x 3 11/16 in, roller pads 13 7/16 x 1 in; FM 4-20.102: honeycomb in 3 in layers.
**Action** (`units/air/airlift/heavydropmodel.js`): 2.743 m wide (measured in the render: 2.743), 24 in panels on four
roller pads, the side rails at their size with a tie-down clevis at every panel joint (the chains now run from them),
D-rings on the panels, front tandem links and the rear panel's extraction bracket; honeycomb four 3 in layers with the
glue lines. Turntable `dev/heavydrop.html`, `scenes/heavydrop.mjs`; evidence `evidence/look-units/heavydrop/`.
**Deviations:** the 1980 Army rigged on the Type II modular platform (same 108 in class); the Type V is drawn because its
TM is public and the brief names it. Platform lengths stay heavydrop.js's (3.7 / 7.3 m: not the Type V's 4 ft steps,
which would change the drop maths; for the flight-model owner). The G-11A canopy and the ring-slot chute unchanged.

## 2026-10-29 - #18 the Hornet's stores: AIM-9L and Mk 82 from fact sheets and photographs

**Finding:** the AIM-9 was a 2.85 m tube with flat cruciform plates, the Mk 82 a capsule with plate fins. **Sources**
(`docs/ngc1980/reference/stores/SOURCES.md`, all public domain): USAF / NAVAIR AIM-9 fact sheets (2.87 m, 5 in, 0.63 m
span), the US Navy's 1975 AIM-9L side photograph (planform stations at 3.28 mm/px), the 1982 USAF photo of an AIM-9L on
an F-16 tip; the USAF Mk 82 fact-sheet side view (body traced column by column, 3.17 mm/px on its 10.75 in diameter;
the traced body comes out at the fact sheet's 5 ft 6.2 in). **Action:** `units/air/storesgeo.js` (lathe bodies, the
AIM-9L's double-delta canards, wings with rollerons, the grey guidance section, yellow / brown bands; the Mk 82's traced
ogive, fuze, conical fin, yellow bands, lugs 14 in apart); `jetmodel.js` builds them by paint, one merged geometry per
paint per store (parts.aam / parts.bombs keep their names and stations). Measured lengths 2.870 / 2.210 m.
`scenes/hornetstores.mjs`; evidence `evidence/look-units/stores/` (`aim9l-photo-1982-vs-model.png`).
**Deviations:** the Mk 82's conical fin length and span are INFERRED (the picture shows a later fin); the AIM-9L canard
span (0.53 m) is the least sure value.

## 2026-10-30 - C-130 flight deck glazing: the windscreen and window frames traced (coordinator: "thin rods with huge open gaps")

**Finding:** the flight deck's windows were whole cells of the coarse nose loft (five stations, 14 points a half ring)
framed by 2-3 cm tubes along the loft's lines: one tall windscreen per side from the glare shield's height up to the
roof (z -11.53 .. -10.58, y 0.48 .. 1.47), a horizontal bar across its middle, eyebrow and side panes as cell strips.
The real deck (T.O. three-view side and front views; the 1984 head-on photograph; the MC-130H 2014 and LC-130 1996
flight deck photographs; the 2015 ROCAF C-130H side photograph) has: two centre windscreen panes either side of a heavy
centre post, set high (the bottom at y ~0.88, top ~1.29: the pilots look over a deep coaming); a corner pane each side
wrapping onto the side, its top falling to the divider bar; behind it a lower row of two side windows (y 0.69 .. 1.18,
posts at z -10.37 / -9.89, aft edge -9.53) under a row of four small upper windows over the pilots (y 1.235 .. 1.45);
two lower side windows by the side shelves; chin windows by the rudder pedals. The overhead panel reaches forward to the
windscreen's top frame. **Evidence:** `evidence/look-units/c130h-deck/glazing-*` (before / after, seat views matched to
the photographs).

**Action:** `c130model.js`:
- `C130_GLAZING`: every pane as a region in the coordinates it was measured in: (|x|, y) for the windscreen (front
  view), (z, y) for the side, upper, lower and chin windows (side view). The frames are the band of 5.5 cm round every
  pane, so panes closer than 11 cm share one bar, as the real lattice.
- The glazed nose (z -11.53 .. -9.33) is a fine grid over the loft's own rings (it meets the coarse skin and lining
  exactly): z lines at every station and pane edge (~3 cm), u lines as curves of constant x or y (so the pane edges run
  straight, no steps). Outside: paint and glass recessed 1.5 cm with reveals (`glazingExteriorGeo`, in the hidden-from-
  inside shell). Inside (`glazingInteriorGeo`): the lining 5 cm in, the frames standing 4.5 cm proud of it (9.5 cm in)
  with every reveal down to the glass (2 cm in): the frames have their depth. Four more nose stations (-11.3, -10.83,
  -10.28, -9.65) follow the traced profile over the windscreen.
- The old frame tubes (exterior and interior) are gone; `windowFrames()` returns [] (kept for callers).
- `c130cockpit.js`: the overhead panel's front edge moved to the windscreen's top frame (z -10.74, y 1.20), as the
  photographs.
- The exterior stand-ins seen through the windows (glare shield + panel box, crew) moved to the traced deck: the old
  2.5 m panel box stuck out through the skin under the corner panes (a black block in every side view).
- Built once and cloned per aeroplane (the grid takes ~0.8 s; every sortie builds a C-130). 11.1 k triangles outside,
  13.3 k inside; no holes (75,900 rays from the axis out through the zone all hit the exterior patch).

**Evidence:** `glazing-seat-rnzaf.png`, `glazing-seat-mc.png`, `glazing-seat-lc.png` (the photographs and the model
at matched places), `glazing-rnzaf-before-after.png`, `glazing-ext-headon.png` (the 1984 photograph), `glazing-ext-side.png`
(the 2015 ROCAF photograph), `glazing-10-in_pilot_eye_forward.png`, `glazing-08-in_pilot_eye_up.png`,
`glazing-09-in_pilot_eye_left.png`, `glazing-03-ext_front34.png`; scene `tools/scenes/c130glazing.mjs`.

**Deviations (not fudged):** the panes' edges follow lines of constant x / y / z on the surface, the real posts lean
(the side view's lower-row posts slope aft at the top): straight, not leaning, here. The windscreen panes' height comes
from the front view (y 0.88 .. 1.29) and the side view; the head-on photograph reads 20 % wider centre panes than the
drawing (0.36 m taken, between the two). The nose surface is still the loft's 4-segment corner arcs (flat facets show on
the windscreen in grazing light). The frames are plain bands (no rivet rows); the crew figures and seat backs inside
are the old ones.

**Tests (load 75-106: other agents' scenes):** syntax 715/715, types 567 (= baseline). `scenes/c130glazing.mjs` no
page / console errors, every shot checked. `scenes/c130.mjs` 6/11 on look-units and 6/9 on ngc/shader-library 501506b
in the same hour: the same three checks fail on both (autopilot height hold, the feathered engine's height window, the
green light waitFor) plus two wall-clock waitFors on look-units (take-off, cold start); the condition lever click, the
cold-start TIT limit and the drop run pass on both. Not evidence either way at ~1 fps; rerun both on a quiet PC.

## 2026-10-30 — C-130 crew: look-people seated aircrew with headsets; the anti-glare band checked (none in 1980)

**Crew.** The capsule stand-ins (copilot, flight engineer, navigator inside; the two pilots seen through the windscreen
outside) are the shared look-people seated aircrew (`interiors/crewfig.js` `crewGeometry('pilot', 'seated', ...)`,
detail 'near' inside): sage flight suit, navy ball cap, real faces, the same people as the Huey's and the Tomcat's.
Poses: copilot 'controls' (hands on the wheel), navigator 'table' at his table facing outboard, flight engineer 'knees'
on his raised seat ('table' arms reached into the air: there is no table at his place). A headset is fitted to each
head (`c130model.js` `headsetGeometry`: ear cups, yokes, the band over the cap, the boom mike to the lips), found from
the figure's own vertices, so it follows any face or seed (checked seeds 3, 4, 6, 9: the same fit). Deck draw calls
386 -> 124 after merging (was 383 -> 123); the exterior model's mesh count is unchanged (172; the headsets join the
black bucket).

**Anti-glare band.** The model had a black panel between the radome and the windscreen (z -11.98 .. -11.53). Dated
public-domain photographs of USMC KC-130s show none: KC-130R QB 020 of VMGR-352 (the game's squadron) refuelling
F/A-18As in 1986, KC-130F QH 8895 at NAS Pensacola in 1986, and the KC-130F VMGR-152 photographs of 1968 and c1973. The
white top runs to the radome (black on QH 8895, light on QB 020). The band is now the white top. Both photographs are
in `docs/ngc1980/reference/c130h/` with SOURCES.md rows.

**Evidence:** `crew-nose-paint.png` (both photographs, the model before and after), `crew-copilot.png`,
`crew-fe-nav.png`, `crew-nav.png`, `crew-rnzaf.png`, `crew-ext-side.png`; scene `tools/scenes/c130glazing.mjs`
(three crew views added).

**Not done / deviations:** the photographs put the white / grey boundary at a pinstripe level with the windscreen sill,
running aft; the model's white top stops one ring higher (qh <= 3) and has no pinstripe. A paint pass, not done here. (Done 2026-10-30, "C-130 paint" below; it also found the nose round the windscreen is grey, not white.)
The crewfig 'pilot' has no headset of its own (look-people's `HEADGEAR` has none); the C-130 fits one on top. The match
views stand where the photographers stood, at the engineer's place, so his head is at the lens edge in
`in_match_mc130h_2014` (not a player view).

**Tests:** syntax 722/722, types 556 (= baseline) after merging ngc/shader-library f641aa9. `scenes/c130glazing.mjs`
no page / console errors (load ~1 for the first run, ~80 later), every shot looked at.
`scenes/c130.mjs` (load 80-88, with Codex's simulation-time waits): 6/12, the same failures as before on both branches
(autopilot height hold, the feathered engine's height window, the green light, take-off and cold-start waitFors) and
one page error that is mine: I edited mv22model.js during the run ("Game source changed during this run"). Still owed:
a rerun on a quiet PC. The scene's `deck_navigator` view looked at the galley (head yaw +2.3, left) since the T.O.
trace put the navigator aft on the right in a48a721: now yaw -2.4. The copilot view (`deck_copilot`) shows the new
copilot with his headset.

## 2026-10-30 — MV-22B fitted to the 1990 NPS thesis three-view

**Source.** NPS thesis "The V-22 tilt rotor, a comparison with existing Coast Guard aircraft" (Mahan, 1990), Appendix
A p. 97: a three-view with the aircraft characteristics, reproduced from V-22 Program Office / Bell-Boeing diagrams.
The thesis is on Commons as public domain (US Navy); the figure is used to measure only. Low resolution (~36 px/m at
400 dpi, lines 3-5 px wide): readings good to ~0.1-0.15 m, and the views disagree by ~2 % in scale (each calibrated
on its own) and on the tail span (front view 5.6 m, top view 5.0 m). No IoU fit (no trace at this resolution): overlays
only, `game/dev/mv22-ref.html?ref=side|top|front&sil=1` (the drawing's shafts at the model's nacelle pivots, its ground
at MV22M.GROUND). Dimension table in `docs/ngc1980/reference/mv22/SOURCES.md`.

**What was wrong.** The model's nose was 8.7 m ahead of the rotor shafts (the drawing: 6.55 m) and its tail 2 m short:
the wing and nacelles sat at mid-fuselage instead of 37 % back. The fins stood 7.0 m over the ground (5.5 m: the
folded height), the horizontal tail was 1.5 m too far forward, 0.65 m too high and skewed (its planform was not
symmetric). The cabin roof was 0.25 m high, the wing 0.6 m high at the root, the nacelles 0.9 m short at their aft end,
the main gear track 3.9 m (4.65 m).

**Changed (mv22model.js).** New fuselage stations (nose, windscreen, cabin, the aft upsweep under a 2.1 m wide top, the
tail cone); the H-tail on the tail cone with the twin fins at its tips, above and below it, rudders and elevator moved
with them; the wing on the fuselage top with 3.5 deg dihedral to the same tips (the nacelle pivots stay where the
flight model has them), the dorsal fairing down to the wing's top; nacelles 0.9 m longer aft; sponsons 0.2 m further
out over a 4.64 m track; the refuelling probe low on the right of the nose; cockpit windows, chin windows, crew door,
cabin windows, the RUNAWAY sensor ball (now 0.24 m off the ground: it hung through the ground before), pitot, antennas,
beacons and decals moved with the stations. The ramp hinge stays at z 4.6 (the troopers' path and embark.js use it);
its closed angle follows the new underside (0.36 rad).

**Kept, for the flight model's owner (mv22fm.js, INFERRED values):** the hub is 6.02 m over the ground (the drawing
reads 6.4-6.7 m; the 22 ft 7 in overall height fits either), the nacelle pivots 0.33 m over the drawing's wing-tip
centre (PIVOT z -1.9, MAST 1.9: the drawing reads a ~2.9 m mast from a ~1.57 m pivot). HT x -8.3 and VT x -8.6 in the
FM against the model's 9.0 / 9.4 m (tail arm now as drawn). GEAR lateral 2.2 against the model's 2.32 (invisible).

**Evidence:** `docs/ngc1980/evidence/look-units/mv22/` fit-before-*/fit-after-* (side, top, front: red the drawing,
blue the model), `fit-side-before-after.png`, `model-hover-34.png`, `model-airplane-34.png`, `model-folded.png`.

**Tests:** syntax 723/723, types 556 (= baseline). `scenes/mv22landing.mjs` at load 68-88 (1 fps): 3/4 - the Osprey
spools up on the KRAKEN, lands on its LZ within 4 m and the machine troopers march out down the ramp and take SANDBAR;
the "transit within 300 m" waitFor timed out at 903 s (it got there later) and my 2400 s timeout closed the page
before the last shot (the one page error). Shots looked at: the Osprey on final, touchdown, lifting off: nothing
broken. Rerun on a quiet PC owed.

## 2026-10-30 — C-130 paint: the white top's boundary and its pinstripe (look-units-3)

**Finding.** The white top stopped one ring too high: at ring point 4, y 1.07 on the hold and above the side windows on
the flight deck, with no pinstripe. Crops of the dated photographs, enlarged 4-7 times, show where it really stops:
KC-130F QH 8895 at NAS Pensacola 1986 (colour, from above, right side), KC-130R QB 020 of VMGR-352 in 1986 (B&W, left
side, slightly from below and aft), and KC-130R BH 0625 in 1978 (colour, from below).
- **At the flight deck**, a thin dark red pinstripe runs right at the sill of the side windows' lower row, under their
  frames. In both 1986 photographs the line starts at the windscreen corner pane's lower aft corner.
- **Behind the windows** it eases down. QH 8895 shows a kink about 1.5 m aft, and the line runs level after it.
- **At the star-and-bar**, the line passes at the top of the bars. Measured on QB 020, that is ~0.43 of the local depth
  below the roof, y ~0.52.
- **On the tail cone**, from the aft end of the bars, it sweeps up to meet the tailplane's root.
- **The nose round and under the windscreen is grey, down to the radome.** QH 8895 shows grey between the windscreen
  and its black radome, the same grey as the "895" panel, and QB 020 shows the same tone as its "020" panel. The 2026-10-30
  crew pass had read this area as white ("the white top runs to the radome"). That was wrong: only the roof above and aft
  of the windscreen is white.
- **The fin is white** (both 1986 photographs; BH 0625 in 1978 is white-grey). The model's fin and rudder were grey. The
  tailplane is grey in QH 8895, as modelled.

**Action** (`game/js/units/air/c130model.js`):
- **The line, `paintY(z)`:**
  - under the corner pane, its frame's lower edge;
  - from z -10.40 to the side windows' aft frame (-9.495), the side windows' frame's lower edge, y 0.635;
  - a cosine ease down to ring point 5 (y 0.52, the top of the flat side wall) at z -7.83;
  - from there it is ring point 5 itself, which stays level to z 9.0 and then rises with the tail cone's upsweep:
    0.79 at z 10.4, 1.19 at 11.85, 1.46 at 13.4, 1.64 at 16.1.
- **White** is everything above the line, plus the roof over the windscreen. Ahead of z -10.55 and inside the corner
  posts, the windscreen centre panes' lower frame edge (y 0.825) is the line. So the windscreen frames are white, and the
  nose under and ahead of them is grey. The lower side windows' and chin windows' frames are grey.
- **The boundary is cut exactly into the skin, with no stair-steps:**
  - the glazing patch gets the line as one more u-curve (`glazeLines` `o.paint`), and each cell's paint comes from its
    centre's height (`exteriorMat`);
  - behind the glazing, the coarse skin between z -9.33 and -7.83 is replaced by a paint patch: the same grid
    machinery, generalised (`glazingPatch(..., { zone, step, panes, paint })`), 12 cm strips, no panes;
  - aft of that, the coarse skin is white for qh <= 4 (above ring point 5).
  - The interior lining is unchanged: `skinMat` returns -3 for the paint patch, a hole outside only.
- **Pinstripe** (`pinstripeGeo`): a 4 cm ribbon on both sides, 5 mm off the skin (the offset surface `surfOf(-0.005)`),
  dark red 0x6a1c1e with polygon offset.
  - It runs from z -10.6 (under the corner pane) to the tail cone's end (16.06).
  - Its middle row lies on the line. Aft of z -7.83 that is ring point 5 exactly, so the ribbon folds over the crease
    between the corner arc and the flat side.
  - It dissolves by 250 m (sub-pixel beyond that).
- **Fin, fin cap and rudder:** `whiteM`. The tailplane and elevators stay grey.
- **Also removed:** the white nose band between the radome and the windscreen (z -11.98 .. -11.53) is now grey. The
  header comment no longer claims a black anti-glare panel.

**Evidence** (`docs/ngc1980/evidence/look-units/c130h/`):
- `paint-nose-photos-vs-model.png`: QH 8895 and QB 020 nose crops beside the model at matched angles;
- `paint-aft-photos-vs-model.png`: the line at the bars' top rising up the tail cone (QB 020); the white fin and grey
  tailplane (QH 8895);
- `paint-before-after.png`: front three-quarter and full side views.

Every shot of `scenes/c130glazing.mjs` (6 outside, 9 inside) and `scenes/c130model.mjs` (15) was looked at. Inside, the
flight station is unchanged: no stripe or patch shows through, and the lining behind the navigator is intact.

**Cost:** cold build 684 ms against 715 ms on the base, the same within noise (the patches are cached per page). Outside
LOD0: 44.2 k triangles against 42.5 k (+1.7 k: glazing patch +0.8 k, paint patch 0.7 k, stripe 1.0 k), 174 meshes
against 171.

**Deviations / open (not fudged):**
- **Where the tail-cone rise starts.** On QB 020 the line starts rising right at the aft end of the bars (z ~8.3). The
  model's ring line starts at z 9.0, 0.7 m later.
- **How far the line drops behind the windows.** QB 020 seems to show more drop than the model's 0.12 m between the
  windows and the prop plane: 0.2-0.3 m, read off a perspective view taken from below and aft. QH 8895 shows a short
  ease and then a level line, and that is what was modelled. Readings are good to about ±0.15 m.
- **The far level (past 900 m)** is still one grey draw, so the white top and fin turn grey there (as before for the top).
- **Markings, not changed here.** The 1978 and 1986 photographs carry "UNITED STATES MARINES" in small letters low on the
  fuselage under the wing. The model has a large "MARINES" at y 0.97, on the white top, and "U.S. MARINE CORPS" at
  y -0.95. These decals are flat planes at x 2.228, and above y 0.52 they stand off the curved shoulder by up to 0.12 m.
  Both points belong to a markings pass.
- **A second dark line in QH 8895, not explained.** Along the top of the fuselage, from the fin root forward to the wing,
  there is another dark line. It is probably the far side's silhouette against the concrete, not a painted stripe, and
  it is not modelled.

**Tests:**
- syntax 750/750; types 555 (= baseline); no conflict markers;
- `scenes/c130glazing.mjs`: no page or console errors;
- `scenes/c130model.mjs`: 2/2 PASS (span, length, height, tyre contacts).

The load average was 52-60 throughout, from other agents' runs.

## 2026-10-30 — MQ-9 (RUNAWAY side): proportions from dated USAF photographs (look-units-3, closed out mid-unit)

**Finding.** No public dimensioned drawing exists (`reference/mq9/SOURCES.md`), so the model is fitted to a near
side-on USAF photograph of 2009, calibrated on the fact sheet's 11 m, and checked against a head-on photograph of 2007.
The old box model was badly off:
- the V-tail and ventral fin sat ~0.9 m too far aft, and the V-tail was 0.8 m too low (overall height 3.0 m against the
  real 3.8 m);
- the gear was 0.45 m too short;
- the satcom hump was missing, and the fuselage was a 6-point diamond section;
- the sensor ball sat 0.3 m too far aft.

Evidence: `evidence/look-units/mq9/fit-side-before.png`, `fit-side-after.png` (the model in translucent red over the
greyscale photo) and `photo-vs-model.png`.

**Action:**
- **`rwmodel.js`:**
  - `MQ9_FUS`: 19 stations with superellipse sections;
  - the dorsal intake;
  - wing root chord 1.7 m;
  - V-tail at 36 deg with its tips 3.84 m over the ground;
  - ventral fin, the sensor ball, the mushroom antenna and the forked mast, all at the measured stations;
  - the gear legs splayed to the wheel contacts;
  - spinner tip at 11.0 m.
- **`rwfm.js` REAPER** (the sim's contact points follow the model):
  - GEAR y -1.25 -> -1.70, nose z -2.93, mains z 0.2, track +-1.75;
  - REST_H 1.65;
  - HULL points on the new shape.
- **`dev/mq9-ref.html?ref=side&sil=1`:** the photo overlay page.

**Not measured / owed:**
- There is no IoU number, because a photograph is not a drawing: read the overlay to about 0.1 m.
- The wing tip chord and the main track are INFERRED.
- The fit is not yet checked against the sim:
  - `scenes/rwmodels.mjs`, `airmodels.mjs`, `airfly.mjs` and `escorts.mjs` were not run (load average 65-80 at
    closeout);
  - the AI Reaper's take-off and landing with the taller gear (`airwar.js`) is untested.
- Not started: LCAC, M1A2 SEPv3, T-90M (probably no public drawings; record as skipped), Shahed-136 (photos only;
  likely stays as is).
- **Task 3 not done:** the owed quiet-PC reruns of `c130.mjs` and `mv22landing.mjs`. The PC was not quiet (load
  52-80).

**Checks:** syntax 751/751; types 554, one under the baseline of 555. The baseline was not updated.
