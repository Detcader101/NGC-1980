# look-wheels-naval: blueprint rebuilds of the wheeled vehicles and the ships (2026-10-29)

Branch `ngc/look-wheels-naval` from `ngc/shader-library` 200e0d7. Method: the milsim-blueprint skill. Order: M151A2,
M35A2, the 1980 civilian cars, the ALBATROSS carrier, Phalanx Mk 15 / NATO Sea Sparrow Mk 29 (one model each).
Evidence: `docs/ngc1980/evidence/look-wheels-naval/<unit>/`. Headless timings are SwiftShader on a shared, loaded PC:
relative only.

## Tools added

* `tools/blueprint/polytrace.mjs`: for references a flood-fill tracer cannot read (photographs, busy TM line art):
  outlines digitised as polylines in image pixels become a trace JSON in the format `fit.mjs` reads. Registration:
  a similarity on two known points (square-on photos, scans; `flip` for mirrored axes), a plane homography on 4+
  points, or a full camera pose (`pts3` + `K` from the EXIF focal length, Levenberg-Marquardt) for oblique photos, where
  each outline is mapped from its own plane (`{ "x": 1.22, "pts": [...] }`: bed side, cab side, hood side...). It also
  writes a small ES module of the traced lines (model metres) that the model builds from.
* `game/dev/wheeled-ref.html?unit=<id>&ref=side|top|front[&mask=1|&sil=1|&photo=1]`: the wheeled units' blueprint
  preview on the trace's calibration (the reference registered under the model, the traced outline in green).
* `tools/blueprint/wheeledfit.mjs <unit> [--overlay]`: renders the masks from that page and runs `fit.mjs`.

## 2026-10-29 - M151A2: pin, sources, dimensions

**Pin:** M151A2, US Army 1980, open top, windscreen up (canvas top and the M60 pedestal as variants).
**Sources** (`reference/m151a2/SOURCES.md`): no orthographic side elevation of the M151 is public (Commons, archive.org,
DTIC searched; TM 9-2320-218-10 is only sold as reprints). Used: a public-domain square-on photograph of M151A2
02843073 (right side) and its head-on twin, the US Army TACOM underside plan (PD line art), the PD TM perspective
figures, a CC0 open-top photo and a dated 1981 DoD photo (MERDC TOW jeep).
The side photo is read only in the plane of the hubs (the near-side body panels lie in it), so its perspective does not
scale what is measured; it is registered on the two hub centres (238.6 px/m on the 85 in wheelbase, 1.1 deg tilt).

| Dimension | Value | Source |
|---|---|---|
| Wheelbase / track | 85 in = 2.159 m / 53 in = 1.346 m | TM 9-2320-218-10 (m151.js) |
| Overall L x W x H | 133 x 64 x 71 in (3.378 x 1.626 x 1.803 m), reducible to 53 in | TM |
| Body (fender lip to rear panel) | z -1.48 .. +1.545 = 3.03 m (plan drawing: -1.42 .. +1.51) | side photo / TACOM plan |
| Bumper front / spare rear face | z -1.505 / about +1.75 (the 133 in is bumper to spare) | side photo |
| Rear quarter top (belt) | 0.90-0.92 m | side photo |
| Door-opening floor (sill top) / rocker underside | 0.44 m / 0.33-0.35 m | side photo (the doors' bottom edge) |
| Hood side top edge | 1.05-1.07 m (crown ~1.07-1.08) | side photo |
| Front fender shelf / lip underside | 0.865 m / 0.82-0.84 m, front curl to 0.70 m | side photo |
| Rear arch top / front arch top | 0.88 m / 0.82-0.84 m | side photo |
| Tub half-width / fender half-width / hood half-width | 0.775 / 0.795 / 0.615 m | plan drawing / front photo |
| Headlamp centres | x +-0.378, y 0.88 | front photo |
| Grille (A2: 7 horizontal slots) | x +-0.25, y 0.68-0.94 | front photo |
| Bumper | y 0.48-0.635, x +-0.58 | side / front photo |
| Windscreen frame top | ~1.65 m | side photo (the top's front edge) |
| Canvas top: roof edge / crown / rear bow | 1.70 m / 1.79 m / z 1.32 | side photo / TM 71 in |

## 2026-10-29 - M151A2: what the trace changed

**Finding:** the old model was built inside the TM's overall dimensions, and took the 133 in overall length (bumper to
spare wheel) as the body length: the body ran z -1.70 .. +1.68 against the traced -1.48 .. +1.545 (0.3 m too long), and
the side opening dipped to 0.86 m where the real tub's door opening goes down to a sill at 0.44 m (the M151's defining
look). **Evidence:** before overlays `evidence/look-wheels-naval/m151a2/`, fit table below. **Action:** `m151model.js`
body rebuilt from the traced lines (`m151trace.js`): one outer stamping per side extruded from the traced profile
(belt, opening, sill, cowl side, arches, rocker, rear panel), the flat fender shelves with their front curl, the
hood with its traced side edge and crown, the A2 grille (7 horizontal slots between the sealed beams), bumper at its
traced height; windscreen 0.58 m (top ~1.65 m, was 1.50 m), canvas top to the photo's roof edge and rear bow.
Seats and the running gear are their own meshes (`m151Seats`, `m151Under`); every API (`buildM151Mesh`, wheels,
`animate`, `setVariant`, `parts`, `shell`) is kept; cabin.js lamp / wiper positions follow.
Construction note: the M151 is flat stamped panels, so it is built as extrusions of the traced profiles, not lofted
superellipse rings (the skill's loft is for curved bodies); the trace is still the only shape source.

**Fit** (`node tools/blueprint/wheeledfit.mjs m151 [--model m151model.orig.tmp.js] -- --runs side --front-y -0.1,1.0`;
masks from `dev/wheeled-ref.html?unit=m151&ref=<view>&mask=1`, the trace's virtual drawing at 238.6 px/m; the
old model measured against the same trace):

| view | IoU before | IoU after | max gap after | note |
|---|---|---|---|---|
| side (near-side panels; the spare, seats, tools, wells and hitch masked) | 0.315 | **0.892** | 0.052 m (1.55 %) | columns z < -1.37 (bumper under the fender) and the door post's notch excluded: two spans per column |
| top (plan half-widths) | 0.927 | **0.959** | 0.259 m (7.7 %) at the bumper end only | the TACOM plan's bumper is wider than the body (z -1.49 .. -1.42): the model's bumper is +-0.58 |
| front (above the bumper; y -0.1 .. 1.0) | 0.908 | **0.974** | 0.145 m (4.3 %) at y 1.0 | the photo's fender lamps |

**Not at 0.97 in the side view, and why:** the side trace is the near-side panel outline from a photograph; what is
left is (a) the tub's inner skin and wheel wells seen through the opening, which a photo of a canvas-doored jeep
does not show, (b) the 2-3 cm the side panel's rolled bead and the arch flanges stand proud, (c) the photo's own
~2 cm edge noise at 238 px/m (one photo pixel is 4.2 mm). An orthographic M151 side elevation would settle it;
none is public. **Evidence:** `evidence/look-wheels-naval/m151a2/`: before / after photo overlays
(`*-photo-side|top|front.png`: the reference under the model at the trace's registration), the masks with the trace
drawn on them (`*-mask-trace-*.png`, red top / blue bottom), `fit-before.json`, `fit-after.json`, the trace on its
references (`trace-*.png`), model views (`model-*.png`), the game's dev-ground shots and the cockpit views
(`game-*.png`, `cockpit-*.png`).

## 2026-10-29 - M151A2 driver's position (cockpit accuracy)

**Sources:** no public copy of TM 9-2320-218-10's panel figure; the reference is a CC BY-SA photo of a January 1971
Ford M151A2's driver's position and its data plate (`reference/m151a2/ccbysa-m151a2-interior-*.jpg`).
**Finding:** the game's panel was a 0.92 m slab centred left of the truck's centre line, with the speedometer behind
the wheel rim and the ignition and light switches right of the wheel; the real dash is full-width, the rotary ignition
and the main light switch are outboard left of the wheel, the cluster just right of it. The shift gates were the M35's
R-1 / 2-3 / 4 pattern; the M151A2 plate shows 1-2 left, 3-4 centre, R right and forward (front drive IN up, OUT down).
**Action:** the panel (1.40 m, centred) and every item at its photo position; the clickable switches (cabin.js hit
boxes) moved with them; the shift gates and the drawn pattern plate corrected; m151.js's pattern string too.

| Item | Position (model x, y) | Source | Status |
|---|---|---|---|
| Rotary ignition OFF / ON / START | -0.62, 0.92 | photo (left of the wheel, with its chain) | done |
| Main light switch + panel light | -0.55 / -0.47, 0.81 | photo (switch block under it) | done (2 toggles stand in for the military rotary switch's 4 positions: INFERRED) |
| Fuel LEVEL / speedometer | -0.07 / +0.05, 0.92 | photo | done |
| Oil PRESS / water TEMP / battery-generator | -0.07 / +0.05 / +0.15, 0.83 | photo (PRESS bottom left; the other two hidden by the wheel: INFERRED) | done |
| Caution plates | +0.18, 0.93 / 0.86 | photo | done (legends partly INFERRED) |
| Data plate, transfer and shift patterns | +0.44 .. +0.68 | photo of the plate | done |
| Shift lever gates | 1-2 / 3-4 / R | data plate | done |
| Front-drive lever IN / OUT | IN forward | data plate | was right |
| Steering wheel (3-spoke, black) | hub -0.36 | photo | was right |
| Seat-view side-by-side with a dated photo | - | - | todo (no 1980 driver's-eye photo found) |

**M35 ring mount:** the M36 ring over the cab keeps its `ringMount` group and the `m2` gun group as the mount point;
the M2HB itself belongs to ngc/look-armor (unchanged here).

## 2026-10-29 - M35A2: pin, sources, dimensions

**Pin:** M35A2 cargo (LDT 465-1C multifuel, stack exhaust, no winch), US Army 1980. **Sources:** `reference/m35a2/
SOURCES.md`. No orthographic M35 drawing and no square-on open-licence side photo exist; the side is traced from a CC0
three-quarter photo of a 1969 Kaiser M35A2 by **camera pose**: the EXIF focal length (11 mm on the 17.3 mm Four Thirds
sensor: f = 2320 px) and six tyre points (tread tops, ground contacts) give the camera by Levenberg-Marquardt (rms 22
px), and each outline is mapped from its own plane: bed side x 1.22 m, cab 0.98, fenders 1.12, hood side 0.55.

| Dimension | Value | Source |
|---|---|---|
| Wheelbase / bogie | 154 in (front axle to bogie centre) / 52 in | TM 9-2320-209-10-1 table 2-3 (m35.js) |
| Overall L x W x H | 264 1/4 in without winch (278 1/4 with) x 96 x 112 in (81 reduced) | TM table 2-2 |
| Windscreen base / cowl | z -1.84 (0.12 m behind the front axle), cowl top 1.74 m | side trace |
| Windscreen pillar top / cab roof | 2.17 m / 2.30 -> 2.39 m at the back wall (z -0.41) | side trace |
| Hood side edge | 1.67 m at the radiator (z -2.88) -> 1.73 m at the cowl | side trace |
| Front fender top / nose / tail | 1.21-1.26 m from z -1.54 to -2.54 / down to 0.94 m at -2.65 / down to the step at -1.39 | side trace |
| Cargo body | z -0.20 .. 3.60, side 1.27 .. 1.68 m | side trace |
| Cover shoulder | 2.73-2.75 m (TM 112 in = 2.845 m to the ridge) | side trace / TM |
| Fuel tank | right side behind the cab, z -0.48 .. 0.51, y 0.49 .. 0.99 | side trace; TM fig. 2-5 |
| Stack exhaust | right front corner of the cab, z -1.55, x 1.08, to ~2.7 m | side trace; TM fig. 2-10 |

**Finding:** the old cab sat 0.3 m too far aft (windscreen at z -1.52, behind the front tyre instead of over it), the
hood and fenders 0.1 m too high, the stack behind the cab (the TM puts it at the cab's right front corner), the air
cleaner on the right fender (it is on the engine) and the fuel tank on the left under the door (it is on the right,
behind the cab). **Action:** `m35model.js` stations from the trace (M35_DIMS), cowl sides ahead of the doors, the
canvas cab top following the traced roof, chassis and running gear as their own mesh (`m35Chassis`); the windshield
pane height 0.43 m; interior.js panel and cabin.js lamps / wipers moved with the cab. The AIRLIFT `exhaustStack` group
and every other API are kept. **Open:** the M36 ring mount and its M2 belong to look-armor (left as they were).

**M35A2 fit** (`node tools/blueprint/wheeledfit.mjs m35 [--model m35model.orig.tmp.js] --length 6.71 -- --runs side`,
the trace's virtual side drawing at 120 px/m; the cover, bows, racks, stack, spare, ring and running gear masked;
glass counts, the photo's outline includes it):

| view | IoU before | IoU after | max gap after | note |
|---|---|---|---|---|
| side | 0.568 | **0.824** | 0.42 m at z -1.35 (the fender tail's step edge) | columns under the fuel tank (z -0.5 .. 0.56) and ahead of z -2.62 (bumper hidden by flags in the photo) excluded |

**Why not 0.97:** the side trace comes from a three-quarter photo by camera pose (rms 22 px at the registration
points, ~5 cm at the tyres), each outline mapped from its assumed plane (x offsets INFERRED from the TM's width);
the photo shows the fenders' underside at 1.22-1.27 m where an orthographic side view would show the hood sides and
engine below them; the hood's crown is above the camera (1.64 m) and is not in the photo's outline (the model's crown
stands 3-7 cm over the traced side edge on purpose). A dimensioned M35 side elevation would fix this; none is public.
Further fixes from the fit: the cab sill under the doors, the door curtains forward to the windscreen pillar (the cab
had a hole between the cowl and the doors), the fenders without the deep outer skirt (traced underside 1.22 m), the
cab step at its traced 0.5 m, the cover's hem over the bed side's top rail. **Evidence:** `evidence/look-wheels-naval/
m35a2/` (before / after photo overlays and mask-with-trace, `fit-*.json`, `trace-side.png` on the photo,
`model-*.png`, game and cockpit shots).

## 2026-10-29 - Phalanx Mk 15 Block 0 and Sea Sparrow Mk 29: one model each

**Finding:** each system existed twice (naval/mounts.js stand-ins and defence/models.js units), and both Sea Sparrow
models were a single 2 x 4 box (the earlier Mk 25 BPDMS shape); the US Navy's 1975 drawing of the GMLS Mk 29 shows the
NATO Sea Sparrow's two 2 x 2 pods either side of a central yoke on a cylindrical pedestal. The old CIWS was 2.4 m tall;
the Block 0 is 4.7 m from the barbette foot to the radome top. **Evidence:** `reference/ciws-sparrow/` (dated 1986 DoD
photo of a Block 0 on Saratoga; the 1975 Mk 29 drawing; the Jan 1979 NSSMS chart). **Action:** `defence/models.js`
buildCIWS / buildSparrow rebuilt (contract kept: type, yaw, pitch, spin, muzzles, cells, lamp, flashes, team, h);
`naval/mounts.js` buildPhalanx / buildSeaSparrow now return those models (with the caller's team material, no defType:
war.js's mount contract `userData.yaw / pitch / team` unchanged). The ALBATROSS's Phalanx sponsons moved to 4.85 m
under the flight deck (the radome top at deck level, as on the photo) and the Mk 29s to 3.3 m under it; the sponsons
run in to the hull skin at that height. Phalanx proportions scaled on the 4.7 m height (279 px/m on the photo): barbette
1.15, base 0.18, cradle 1.54 (1.22 -> 0.89 m square), radome 1.04 x 1.40 m with a 0.43 m dome, M61A1 barrels 1.52 m;
the model measures 4.75 m to the dome top. Mk 29 sizes INFERRED from the drawing on the 0.38 m cell.

**For ngc/look-carrier:** the Phalanx Block 0 is 4.7 m from its barbette foot to the radome top (the old stand-in was
~2.4 m) and the Mk 29 2.6 m with its pods level; on the old sponsons (deck - 1.0 / - 1.4) the radome stands 3.7 m above
the flight deck. My carrier commit lowers them (Phalanx sponsons deck - 4.85, Mk 29 deck - 3.3); the carrier agent owns
that now. Builders: `buildPhalanx(team)` / `buildSeaSparrow(team)` (naval/mounts.js) and `buildCIWS(side)` /
`buildSparrow(side)` (defence/models.js), APIs unchanged.
**Tests:** `scenes/defence.mjs` 11/11 PASS (both units in the sandbox); node build checks of both wrappers and both
defence builders (sizes, yaw / pitch groups, team plate, cells, spin, muzzles); `scenes/naval.mjs` (the ALBATROSS
with the mounts at sea) was cut short by the PC restart: see the later entry.
**Evidence:** `evidence/look-wheels-naval/ciws-sparrow/model-ciws.png`, `model-sparrow.png` (dev/defence.html).

## 2026-10-29 - ALBATROSS: what a blueprint pass can change inside the deck contract

**Pin:** USS Midway (CV-41) as in 1980 (SCB-101.66 configuration, pre-blister), at the game's 0.44 hull scale.
**Sources:** `reference/albatross/SOURCES.md` (1970 deck plan, 1979 / 1980 / 1984 Navy photographs; no public booklet of
general plans). **Finding:** the ALBATROSS is a game-scaled hybrid by design and most of its shape is gameplay contract:
the 28 m straight deck (Midway x 0.44 would be ~18 m of straight deck plus a 35 m-wide angled-deck outline: the game's
deck is widened for real-size aircraft), `deckHalf`, the catapult and landing line, the wires, the elevator stations
(`ELEVATORS`: the port lift forward is the Forrestal arrangement; Midway's is aft on the port quarter), and the island,
whose decks are real-size rooms (`ISLAND_BOXES`, the interiors): at 0.44 Midway's island would be ~24 m long and ~9 m
high, too small for the bridge the player walks. So the deck outline, island and lift positions were NOT changed.
What follows the references inside the contract:
* the hull section: the waterline half-beam was 10.6 m (21.2 m: a 0.44-scale ship would have 16.2 m from Midway's
  121 ft); now 8.1 m (`WL_HALF`, `waterHalf`, the sea foam's `waterline.hw`), the side nearly upright to just under the
  hangar deck and then the shelf out to the hangar side (12.2 m) that carries the hangar, galleries and sponsons, as on
  the 1980 broadside; the enclosed bow keeps its flare. The KRAKEN shares `buildHull` and gets the same section.
* the mounts: the Phalanx Block 0 and Mk 29 at real size (above), their sponsons lowered under the deck edge.
**Decision for Jay Jay:** an authentic Midway outline (angled deck, port lift aft, island proportions) needs the deck
and landing contracts re-cut (war.js deckY, jetfm DECKOPS, deckops, deck crew spots, interiors).
**Handed over (2026-10-30):** the carrier moved to ngc/look-carrier (orchestrator). This branch committed what it had
(`units/naval/albatross.js`: the waterline / shelf hull section, `WL_HALF`, `waterline.hw`, the four mount
sponsons lowered and run in to the hull for the 4.7 m Phalanx and the Mk 29; `docs/ngc1980/reference/albatross/`) and
stops there. Untested on the ship: `naval.mjs`, `deckseq`, `catshot`, `jettrap`, `interiors`, `depthdeck`
(the hull change touches the sea foam's hull width and the sponson heights; KRAKEN shares buildHull). The carrier agent
may keep or drop it.

## 2026-10-29 - Civilian cars: sources and traces

* **Land Rover Series III 109 pick-up:** Mick Bell's 1/76 three-view (CC BY 4.0), side, front and top registered on the
  109 in wheelbase (234.8 px/m; the drawing's 66 in width reads 1.695 m). The old model had the bumper 0.14 m too far
  forward, the cab 0.34 m too short (its back at z 0.10 against the drawn 0.44, so the tub started too far forward),
  bonnet and wing tops 7-10 cm low, a vertical windscreen (drawn raked about 20 deg) and the cab glass as wide as the
  wings (drawn stepped in to +-0.74 above the waist). `buildLandRover` rebuilt from the traced constants.
* **Lada 2101:** the public-domain Lada 1200 side elevation, read automatically by `tools/blueprint/filltrace.py`
  (filled flat colours); heights scaled to the 1440 mm specification (the drawing reads 1.351 m at the wheelbase scale:
  the illustration is 6 % squat; both recorded). The old body sat 0.2 m too far forward over the wheels (overhangs
  0.81 / 0.84 m against the traced 0.60 / 1.02 m; their sum matches the 4073 mm specification), the windscreen base at
  -0.93 (traced -0.82), the roof line short at the back (C-pillar to 0.78, traced 0.95).
* **VW Beetle 1200:** the public-domain 1966 Kaefer 1300 side elevation (same shell; 1966 lamps and bumpers differ),
  heights scaled to 1500 mm (the drawing reads 1.543 m). The old cabin sat 0.45 m too far forward (windscreen base at
  z -1.07, 0.13 m behind the front axle; traced -0.60, 0.6 m behind it, as on the car): the ring tops now follow the
  trace, glass, doors, dash and controls moved with it.
* **Toyota Hilux RN37:** no open-licence orthographic drawing or square-on photo exists; a public-domain 1982 HiLux
  photo was traced (affine, telephoto) and **rejected** (registration residuals 4-5 cm, roof read 1.78-1.82 m against
  the 1.71 m specification, a later 1983-88 tray on the photo truck). The Hilux model is unchanged.

**Fit** (`node tools/blueprint/wheeledfit.mjs <car> -- --runs side`; the old model measured through
`--model civmodel.orig.tmp.js --q '&glass=1&skip=^(tilt|tiltCanvas)$'` with the same masks; glass counts, as the
drawings include it; tilt, mirrors, spare, seats, wheel wells, chassis and axles left out):

| car / view | IoU before | IoU after | max gap after | note |
|---|---|---|---|---|
| Land Rover side | 0.540 | **0.944** | 0.32 m at the bumper's end (z -1.88); one column at the cab's back edge (pixel boundary) reads 0.72 m | drawing at 234.8 px/m |
| Land Rover top | 0.939 | 0.930 | 0.11 m (2.5 %) | the plan draws the doors at the cab's 0.776 m half-width; the front view steps them out to 0.85 m below the waist (model) |
| Land Rover front | 0.928 | **0.979** | 0.11 m (2.5 %) at the roof's corners | |
| Lada side | 0.581 | **0.900** | 0.35 m at z 1.15 (the C-pillar: the model's sail is flat, the drawing's curved) | heights scaled to the specification |
| Beetle side | 0.728 | **0.883** | 0.25 m at z -1.69 (the 1966 headlamp and bumper iron) | bumper irons / valance columns excluded (1966 vs 1980) |

Fixes the fits found: the ring loft's floor line and the Beetle's floor pan showed through the arches (raised to the
traced arch inside the fenders; the pan with the underbody), the fender skirts hung 0.1-0.15 m under the traced arches,
the Beetle's cabin trim showed through the arches (moved to the interior mesh), the Lada's side glass started 1 cm over
the belt, the Land Rover's cab back stood 2.5 cm aft of the drawn line, the drawing's chassis line under the tub had
been digitised as the tub's edge (corrected in the trace). **Evidence:** `evidence/look-wheels-naval/civcars/`: the
traces on their drawings (`*-trace-*.png`), before / after reference overlays and mask-with-trace images,
`*-fit-*.json`, game shots (`game-*.png`; the Beetle's from the dev page, `model-beetle-*.png`, after its trim fix).
**Also found by eye:** the Beetle's footwell, door and rear trims (sized for the old cabin under a 1.2-1.4 m cowl) poked
through the traced, lower cowl's rounded sides; resized to stay inside. **Tests:** `wheeledmodel.mjs` (the four cars)
PASS 4/4; `wheeledcockpit.mjs` (the four cars) PASS 8/8 on the rerun, then PASS 4/4 for the Land Rover and Beetle after two
fixes the seat views showed: the Land Rover's new upper cab side was a solid panel over its door and quarter glass (now
the frame: roof rail, pillar strip, B-post, the quarter round its small window), the Beetle's glass bands were still
sized for the old cabin (the windscreen widened, the vent windows glazed). The Beetle's dash and trims are relocated,
not rebuilt (open: no open Beetle 1200 dash reference was traced); the Hilux cockpit is unchanged. Shots:
`evidence/look-wheels-naval/civcars/cockpit-*.png`; `node tools/check.mjs syntax` 696/696, `types` 571 (baseline 572).

## 2026-10-30 - The M35's exhaust smoke follows its stack

**Finding:** wheeledcraft.js emitted the M35's exhaust smoke at the old stack position behind the cab ([0.95, 2.45,
-0.62]). **Action:** the emitter is at the stack's outlet at the cab's right front corner ([1.08, 2.80, -1.68];
m35model.js puts the bent outlet at z -1.67, y 2.78). The M151's emitter (rear, low) is unchanged.

## 2026-10-30 - Close-out: tests on the merged head (8fa0fdb, shader-library ba38a14 merged)

| check | result | note |
|---|---|---|
| `node tools/check.mjs syntax` | 730/730 | |
| `node tools/check.mjs types` | 555 (baseline 556) | |
| `perfbudget.mjs` (before the merge, 79493c0) | PASS: M151 79 draws / 13.1 k tris at LOD0 (budget 80 / 40 k: tight), M35 97 / 26.7 k (110 / 60 k), ALBATROSS 87 / 256 k | |
| `wheeleddrive.mjs` | PASS 7/7 | |
| `SCENE=wheeleddrive.mjs mergecheck.mjs` | PASS 8/8 | |
| `wheeleddeliver.mjs` | PASS 6/6 | |
| `vehicle.mjs` | 13/14: FAIL `__V.C().P.plat === __G.war.carrier && |loc.x - d0.x| < 1.5` (a vehicle carried on the carrier's deck) | NOT compared with base yet: could be my WIP ALBATROSS hull / sponsons commit (3a06848) or load; rerun on base and on this head |
| `airlift.mjs` | 11/13: the Huey troop flight timed out (waitFor landed, 3117 s) and a detached-frame page error | wall-clock / load symptoms; not compared with base |
| `wheeledgame.mjs`, `naval.mjs`, `smoke.json` | NOT RUN (stopped at close-out) | owed |

**Left:** the Hilux (no usable open reference), the Beetle's dash / trim (relocated, not rebuilt), an orthographic
M151 side elevation and an M35 drawing would lift those fits (0.892 / 0.824), the base comparisons above, wheeledgame /
naval / smoke on this head. Carrier: ngc/look-carrier.
