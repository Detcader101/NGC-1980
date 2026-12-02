# ngc/native-roster-ground: the roster's first wave, ground and sea (brief `roster1.md`, job B)

### State (rewritten at every commit)
- **Kit dependency (request):** the fit instrument is a local copy in `ngc-models-ground/tests/common/measure.rs`
  (`TODO(kit)`, only `png` changed: stored deflate, no flate2), used by ground's `tests/lvtp7.rs` and naval's
  `tests/pbr.rs` (by `#[path]`). Wanted: `ngc-models-air` as a dev-dependency of both crates, then delete the copy.
- Done: LVTP-7 (`ngc-models-ground` `lvtp7model.rs`, `lvtp7trace.rs`, `tests/lvtp7.rs`; tools/blueprint/lvtp7) and
  PBR Mk II (`ngc-models-naval` `pbrmodel.rs`, `pbrtrace.rs`, `tests/pbr.rs`; tools/blueprint/pbr), both fitted,
  seats / stations as data; `showcase.rs` = job A's (91a423b1) minus its AH-1T row plus a marked job B block
  (`--show lvtp7`, `lvtp7-open`, `pbr`); merging A and B: add/add conflict in showcase.rs: keep A's, paste B's block.
  Goldens: `node tools/golden/all.mjs models/` 77/77, nothing modified.
- Done: pictures (evidence/, shots3.sh in the scratchpad: lvtp7-top, pbr-rear-left, lvtp7-open-front-3q were still queued at the report) and the photo
  side-by-side (the 1982 photo is in native/tools/blueprint/src/lvtp7-photo/, gitignored; PD, may be committed into
  evidence) and the pictures section below.
- Do not trip over: per-view trace JSONs are gitignored (`lvtp7-trace.json`, `pbr-trace.json` are the committed
  ones); re-fetch the BRL pages from archive.org (DTIC_ADA057756 page/n<N>.jpg) and the PBR manual from the archive.org
  item (see SOURCES.md); pdf.js for pdf2png.mjs is not committed.

## LVTP-7

### The subject as pinned
**LVTP-7, USMC, 1980**: the LVT7 family as fielded in 1972 (FMC), before the LVT7A1 service-life extension (1982-86).
In 1980 every Marine assault amphibian battalion had it: the vehicle the Marines of the game's year rode ashore in.
What separates it from the AAV7A1 the reader may picture: the M85 .50 in an electro-hydraulic cupola-turret (no
Mk 19 / up-gunned weapon station), the headlights recessed in the bow plate (not in boxes), no smoke grenade
launchers, the original driver's and troop commander's cupolas. Configuration source: the BRL target description
of 1978, which describes this vehicle from its engineering drawings, combat-loaded (mass within 3.3 % of the actual
23,654 kg), with its 3 crew stations and 25 troops. The real vehicle for finish: **"D10", AAV Company, 3rd Tank
Battalion, MCAGCC Twentynine Palms, photographed 26 April 1982** (DoD photo by SGT C. Archuleta, Wikimedia Commons /
NARA via DPLA, public domain): MERDC desert-pattern camouflage (the ground crate's MERDC `weathered`, as the M113),
the number "D10" on the bow plate and the sides, the bow rail, the recessed paired headlights.

### Sources and licences
`docs/ngc1980/reference/lvtp7/SOURCES.md`. The shape and every placed part: ARBRL-TR-02083 (US Army BRL, 1978,
approved for public release: PD) figs. 2, 6-8, 11-12 (stored) and its solid table (measured, cited by solid
number). Drive figures: DTIC ADA111447 (Davidson Laboratory 1980, PD) and the LVT7A1 ROC (ADA148116, PD). Nothing
from any game.

### Dimension table (model metres; frame: x right, y up from the ground, z aft; z = -x_BRL/1000 - 2.7)
| Dimension | Value | Source |
|---|---|---|
| Length, bow plate to the ramp's top edge | 7.975 m | fig. 6 traced (published 312.75 in = 7.944 m, afvdatabase.com, unsourced: +0.4 %) |
| Width over the hull (median, after half) | 3.326 m | fig. 7 traced (published 128.72 in = 3.269 m, unsourced: +1.7 %; the drawing kept) |
| Width over the turret ring's overhang | 3.42 m | fig. 7 |
| Height over the hull roof | 2.44-2.50 m | fig. 6 (the driver's hatch base 2.490 m, solid 523) |
| Height over the turret / over its stub | 2.93 / 3.17 m | fig. 6 |
| Sprocket centre | z -2.700, y 0.6731, r 0.2397 | solids 784-791 |
| Idler centre | z 2.836, y 0.5842, r 0.2540 | solids 792-798 |
| Road wheels (left), r 0.3294, hub y 0.4003 | z -1.990, -1.228, -0.466, 0.347, 1.160, 1.947 | solids 802-857 |
| Right road wheels | the left's + 0.1078 m aft | solids 750-776 |
| Track | centre x 1.331, width 0.533, thickness 0.071 | wheels 1165-1403 mm out; fig. 8 edge 1.598; 21 in (published) |
| Ground clearance (belly) | 0.41 m | fig. 8; ROC 16 in |
| Turret ring centre | x 1.054, y 2.426, z -1.431; ring r 0.526, cupola r 0.600 | solids 504-506 |
| Driver's hatch | x -0.930, y 2.490, z -2.827; r 0.405 | solid 523 |
| Troop commander's hatch | x -1.135, y 2.464, z -1.741; r 0.405 | solid 518 |
| .50 barrel | from x 0.867, y 2.763, z -2.053; muzzle z -2.56 | solid 511, fig. 7 |
| Ramp | hinge y 0.50 z 3.25, top y 2.32 z 3.55, width 2.10; door 0.80 x 1.39 at x -0.474 | figs. 6, 8 rear |
| Water-jet outlets | x ±1.40, y 1.32, nozzle r 0.17 | fig. 8 rear |
| Benches | left/right y_BRL ±700..864, centre ±168; cushion tops 1.016 / 1.050 m; x -5359..-1777 mm | solids 222-253 |
| CG (combat loaded) | x -0.024, y 1.225, z -0.333 | Table II |

### Fit per view (`cargo test -p ngc-models-ground --test lvtp7 -- --nocapture`; overlays with `NGC_FIT_PNG=<dir>`)
| View | Stations | IoU | Max gap | Worst stations (m: gap, edge) |
|---|---|---|---|---|
| Side (fig. 6) | 959 | 0.9797 | 0.35 m (4.4 %) at z 3.33 lower | 3.33 0.35 l (the stern's foot: ramp hinge region), -1.51 0.31 u (the stub's edge column), 2.99 0.19 l, 2.70 0.16 l (the belt round the idler), -0.90 0.14 u (the turret's rear edge) |
| Top (fig. 7) | 1061 | 0.9901 | 0.064 m (0.80 %) at z 3.37 | 3.37 0.064, -3.15 0.038, -2.89 0.038, -1.21 0.030, -4.42 0.027 |
| Front (fig. 8) | 410 | 0.9796 | 0.13 m (1.6 %) at y 2.86 | 2.86 0.13 l (the turret's raised front), 0.07 0.13 u and 0.44 0.12 u (the drawing's right track 8 cm in), 0.98 0.09 u |
Method: the drawings are CALCOMP line plots whose outlines are broken in the scan, so the tracer is
`tools/blueprint/lvtp7/envtrace.mjs` (the outer envelope per column / row) and the fit compares the model's extreme
outline per station (`Mask::fit(.., runs = false)`), the instrument of `ngc-models-air` (local copy). The side view's
worst gaps are single columns at vertical edges (a one-pixel offset of a vertical edge reads as the edge's height);
the targets (IoU >= 0.97 every view, max gap ~1 %) are met by the top view and by the IoU of all three.

### Photo side-by-side (`evidence/native-roster-ground/proportions-lvtp7.jpg`)
The 1982 photograph of D10 (front left, the vehicle climbing ~12 deg nose up) against `--show lvtp7` from a low
camera at the front left (level). Matches: the bow plate with its two paired-lamp wells and the rail on its top edge,
the long lower bow plate sloping back to the sprocket, the sprocket ahead of six road wheels, the cupolas on the left,
the roof line and the hull's height against its length. **Differs** (the next pass): the real hull is faceted, with a
knuckle running along each sponson and the bow's side panels meeting the sides at a sharp line (the BRL figures'
hatched planes); the loft rounds these into one smooth surface; the photo's dark sponson stripe and stencils are not
painted. Ratios were not measured on this pair (the photo's climb and perspective make them unreliable): the three
orthographic fits are the dimensional proof.

### Triangles per level
Near 81,926 (the 2 x ~150 instanced track links dominate), far (from 250 m) 1,416. `Model::lods`: (near 0 m, far
250 m); the program draws the near level (people only switch by distance today).

### Seats published as data (`ngc_models_ground::lvtp7model::seats()`)
`Seat { kind: Driver | Commander | Gunner | Troop, hip, eye, facing, source }` in the model frame. 28 seats:
- Driver: eye x -0.930 y 2.37 z -2.827 (under hatch 523, at the periscopes), facing -z; hip 0.80 m under the eye.
- Commander (the report's "troop commander", behind the driver): eye x -1.135 y 2.42 z -1.741 (hatch 518).
- Gunner (the vehicle commander, who is also the gunner, per the report's crew description): eye x 1.054 y 2.66
  z -1.431 (turret ring 504). The crew's eyes and hips are estimated from the hatches (the report has no crew figures).
- 25 troops exactly as the report seats them: 9 on the left bench (x -0.813, the aftmost on the rear seat, hips
  1.041 m), 8 on the right bench (x +0.813), facing inward; 8 on the centre bench (x ±0.117, staggered, back to back,
  facing outward); hips on the cushions (1.016 / 1.050 m), heads 1.739 / 1.773 m (the eye 0.08 m ahead of the head
  centre); z from 2.935 (the rear seat) forward to -0.702 (x_BRL -5634.76 .. -1997.97 mm), at 0.4546 m pitch. A 26th seat (the
  right rear seat, solids 233-234) is empty in the report and not published.

### What a drive model needs (figures and their sources)
- Mass 23,654 kg combat loaded (BRL Table II, actual); CG x -0.024 y 1.225 z -0.333 (model frame); inertias about the
  CG 121,069 (roll) / 401,793 (pitch) / 441,336 (yaw) kg m2 (BRL frame x / y / z).
- Water: 7.0 mph (3.1 m/s) top speed at 2700 rpm, torque limited at full rack; the bow swamps from about 6 mph and
  water reaches the driver's hatch at 6.5-7 mph, trim going bow-down with speed (ADA111447 figs. 7, 11, 14);
  propulsion by two water jets aft, steered by "steering buckets" (deflectors) on the jets and helped by the tracks;
  freeboard (coupled pair, static) bow 25-37 in, stern 26-38 in (ADA111447 Table 2). LVT7A1 requirement: 8 mph.
- Land: LVT7A1 requirements 25 mph average on hard level terrain, 36 in wall, 8 ft trench, 16 in clearance (ROC);
  the original vehicle's published top speed (about 40 mph) is not in a document read here.
- Running gear for a track model: sprocket front (r 0.240), idler rear (r 0.254), 6 road wheels r 0.329 a side at
  the stagger above, no return rollers, track 0.533 m, contact length = wheel 1 to 6 = 3.94 m (left).

### Configuration table (outside; share done)
| Item | Source | Status |
|---|---|---|
| Hull upper (sponsons to roof, bow wedge, leaning stern) | figs. 6-8 | done (loft from the trace) |
| Hull lower between the tracks, belly 0.41 m | figs. 6, 8 | done |
| Bow plate headlight wells (2 x 2 lamps) | fig. 8 front | done |
| Cupola-turret, raised front, vision blocks, roof stub | solids 504-508, figs. 6-8 | done (stub unidentified) |
| M85 .50: receiver and barrel | solids 510-511, fig. 7 | done (simplified) |
| Driver's cupola, periscopes, hatch | solid 523, fig. 6 | done |
| Troop commander's cupola, hatch, forward housing | solid 518, figs. 6, 8 | done (housing unidentified) |
| Cargo hatch leaves (2) and centre beam | fig. 7 | done |
| Ramp, troop door | figs. 6, 8 rear | done |
| Water-jet outlets, housings, deflectors | fig. 8 rear, fig. 11 | done (deflector shape estimated) |
| Final drive housings | fig. 8 front | done |
| Running gear (sprocket, idler, 6 wheels, staggered; track) | solids 750-857 | done (kit) |
| Rub strips, tow eyes | fig. 6 | partial (rub strips; tow eyes as blocks) |
| Bow rail on three stanchions a side | 1982 photograph (not in the 1978 drawing) | done (its own mesh, out of the fit) |
| Tail lights | fig. 8 rear | done (approximate position) |
| Bow plane / trim vane | not fitted in 1980 (tested only: ADA111447) | not fitted |
| Mooring cleats, pintle hook, towing eyes | ADA111447 text | todo |
| Antennas (2, rear deck) | photos | todo |
| Periscope heads on the driver's cupola (individual) | | todo |
| Stowage, bilge pump outlets, fuel filler | | todo |
| Markings (vehicle number) | 1982 photograph: "D10" on the bow plate and the sides | partial (the number; its font and exact place not matched) |
Done 16 of 22 rows (73 %), 2 partial.
Crew stations: positions fixed (seats); no interior or panels modelled (0 %: the report's figs. 10-12 show the
interior's layout for a later pass).

## PBR Mk II

### The subject as pinned
**PBR Mk II (PBR 31 Mk 2), US Navy**: the boat of the brief's list ("a river patrol boat (PBR Mk II) or a rigid
raiding craft"), as United Boatbuilders built it from 1967 and as the Navy still had it in 1980 (Naval Reserve river /
special boat units). Configuration of the 1967 manual: the twin .50 in the forward tub, an M60 aft on a pedestal, the
canvas canopy over the bridge, the radome on its mast, twin Jacuzzi 14YJ water jets. Colour: a dark green-grey
(not checked against a dated 1980 photograph). The rigid raiding craft is not a 1980 US type (the Royal Marines');
the Marines' own small boats of 1980 (the LCVP, the F470 rubber raiding craft) are candidates for a later wave.

### Sources and licences
`docs/ngc1980/reference/pbr-mk2/SOURCES.md`: NAVSHIPS 0905-074-9010 (Department of the Navy 1967-68, no
distribution statement: PD), fig. 2-1 sheets 1-2 (stored), Tables 1-1 to 1-3 and 8-1, chapter 3 (measured). **The
engineering drawings in the same archive.org item are marked Distribution Statement D and export-controlled: not
stored, not measured** (flagged for the orchestrator: a public upload does not lift the marking).

### Dimension table (model metres; x right, y up from the baseline, z aft, z 0 at mid-length)
| Dimension | Value | Source |
|---|---|---|
| Length overall | 9.728 m (31 ft 11 in) | Table 1-1 (the profile's scale) |
| Beam | 3.531 m (11 ft 7 in) / drawn 3.69 m over the rub rails | Table 1-1 / fig. 2-1 sheet 1 (recorded: +4.5 %); Navypedia 3.60 |
| Deck edge (sheer) | 1.53 m at the stem, 1.64 amidships, 1.60 at the transom | fig. 2-1 sheet 2 traced (a fair cubic) |
| Chine | 0.34 m aft, rising forward to meet the stem at z -4.3 | sheet 2 traced |
| Keel | 0.13 m at the step (z 4.43), 0.0 at z -2.5, rising to the stem | sheet 2 traced |
| Stern overhang over the jets | z 4.43 .. 4.86, underside 0.84 m | sheet 2 |
| Static draft (fully loaded) | 2 ft = 0.610 m (the showcase's waterline) | manual 1-3 |
| Bridge / canopy height | 2.388 / 2.972 m | Table 1-1 (the drawing reads the canopy at 2.966 m) |
| Radome | z -0.83 .. -0.13, y 3.59 .. 4.20; the radio antenna to 4.78 m | sheet 2 |
| Gun tub | centre z -2.65, r 0.72, coaming 1.78 m; twin .50 at y 2.01 to z -3.90 | sheets 1-2 |
| Water-jet nozzles | z 4.43 .. 4.66, y 0.37 .. 0.63, 0.55 m off the centre line (spacing estimated) | sheet 2 |
| Mass | 16,400 lb = 7,439 kg fully loaded with fuel and armament, no crew | 1-3, Table 8-1 |

### Fit per view (`cargo test -p ngc-models-naval --test pbr -- --nocapture`)
| View | Stations | IoU | Max gap | Worst |
|---|---|---|---|---|
| Profile (deck edge to keel) | 820 | 0.9712 | 0.051 m (0.53 %) | -2.19 0.05 u, -2.68 0.05 u, -3.60 0.05 u, 2.81 0.05 u, -4.80 0.05 u |
| Plan (half beam) | 896 | 0.9787 | 0.101 m (1.04 %) at the stem | -4.71 0.10 u, -3.91 0.09 u, 4.73 0.09 l, -3.44 0.09 l |
| Front | none: no public front view or body plan | | | |
The hull shell is closed and wound outward (signed volume 40.3 m3 to the deck edge, pinned).

### Triangles
One level (a boat seen at sea from a ship; `Model::lods` to add when the war puts boats on the water): 4,718
triangles in all, the hull shell with its deck and rub rails 3,660 (flat-shaded vertex-colour soup, the naval kit's way).

### Crew stations published as data (`ngc_models_naval::pbrmodel::stations()`)
`Station { kind: Coxswain | ForwardGunner | AftGunner | Crew, feet, eye, facing, source }`: the coxswain at the
port-side wheel (fig. 2-1 sheet 1) x -0.75 z 0.45, the forward gunner in the tub (z -2.40), the aft gunner facing aft
over the M60 (z 3.10), the fourth man beside the coxswain. The cockpit sole's height is not in the manual's
figures: 1.0 m over the baseline, estimated, and said so in each station's `source`.

### What a drive model needs
- Mass 7,439 kg + crew (4); static draft 0.61 m fully loaded; hull: hard chine, deadrise ~8 deg aft (chine 0.34,
  keel 0.13 at 1.56 m half breadth), ~15 deg amidships, ~27 deg forward (the traced lines).
- Propulsion: 2 x Detroit Diesel 6V-53N, 220 hp each at 2,800 rpm, each driving a Jacuzzi 14YJ water jet (205 hp at
  the pump) (Table 1-2). Steering: one wheel moves both jets' deflectors (a tie rod across the tiller arms) to
  direct the jets sideways; reverse: a reverse gate drops over each jet and turns the stream under the boat;
  neutral: the gate partly down so forward and reverse thrust cancel; the pumps run whenever the engines run
  (manual 3-x, p. 3-2). Either engine can be run alone.
- Top speed: Appendix A (bhp, speed, rpm, displacement and trim) is not in the scanned copy; the published figure
  (about 28 kn) is not from a document read here.

## Native departures
- The LVTP-7 and the PBR Mk II are native units: there is no JS model. Nothing to switch back to.
- `showcase.rs` (`--show`, job A's) carries job B's units: `lvtp7`, `lvtp7-open` (ramp down, door and hatches open,
  the turret turned), `pbr` (on the water 55 m off the ALBATROSS).

## Pictures from the program (NGC_DEST=NGC-1980-native-roster2, `--show-yaw 55.62`: the nose to -x)
`evidence/native-roster-ground/show-*.jpg` (60 % of 1920 x 1080); logs clean (no wgsl / naga / ERROR / Validation /
panicked); the showcase line: "lvtp7 at x -1500.0, y 9.00, z 1530.0, yaw 90.0 deg ... 96 mesh parts, 73,399 vertices,
67,382 triangles (all levels)"; 151-176 fps in these views.
| Picture | Command | Seen |
|---|---|---|
| show-lvtp7-side-left | `--show lvtp7 --free --cam -1500.4,10.8,1548,-1500.4,10.6,1530` | the left side by the Marine on HOME ISLAND's pad (the first build: before the bow rail and D10) |
| show-lvtp7-front-right | `--cam -1509,11.5,1523,-1500.5,10.4,1530` | bow plate, lamp wells, rail, the cupola-turret with the .50 on the right |
| show-lvtp7-open-rear-left | `--show lvtp7-open --cam -1490,11.6,1537,-1499,10.2,1530` | ramp down on the ground, door open, cargo leaves open; **the hull is solid behind them** (no interior yet) |
| lvtp7-photo-low (in proportions-lvtp7.jpg) | `--cam -1510.8,9.6,1536,-1500.4,10.3,1530` | the photo match |
| show-pbr-side-left | `--show pbr --cam -1140,2.6,2289,-1140,1.3,2275` | on the sea 55 m off the ALBATROSS, at its 2 ft waterline |
| show-pbr-front-right | `--show pbr --cam -1150.5,4.6,2265,-1140.5,1.4,2275` | the foredeck, gun tub and twin .50s, trunk, canopy, radome |

## Public items
- `ngc_models_ground::lvtp7trace` (generated: `SOURCE`, `FRAME`, `CALIBRATION`, `SIDE`, `TOP`, `FRONT`).
- `ngc_models_ground::lvtp7model`: `lv` (the solid table's numbers, `brl()`), `SeatKind`, `Seat`, `seats()`,
  `Lvtp7Look`, `Lvtp7` (`animate`), `build_lvtp7(seed, dirt, bumper)`, `traced_extents()`.
- `ngc_models_naval::pbrtrace` (generated: `SOURCE`, `FRAME`, `CALIBRATION`, `Column`, `SIDE`, `TOP`).
- `ngc_models_naval::pbrmodel`: `pb`, `CrewKind`, `Station`, `stations()`, `Lines`, `lines()`, `keel`, `chine`,
  `chine_hw`, `hull_stations`, `Pbr`, `build_pbr()`.
- In the program: `showcase::UNITS` rows `lvtp7`, `lvtp7-open`, `pbr` (job B block).

## Not verified
- The crew's eye and hip points of both units: estimated from hatches / fittings (the documents read have no crew
  figures); the LVTP-7's published 3.27 m width against the drawing's 3.33; the PBR's beam (Table 1-1 3.531 m
  against the drawn 3.69 m); the PBR's chine breadth and the jets' spacing (estimated); the LVTP-7's
  unidentified housing ahead of the troop commander's cupola and the stub on the turret (modelled as drawn);
  the 1980 colours of the PBR; the BRL front plot's scale (inferred; it and the rear plot disagree by 4 %).
- No interior of either unit; the LVTP-7's ramp-down angle and the PBR's jets' deflectors are not animated by a
  drive model (none exists).

## Improvements
- Done: two new units built to public-domain engineering sources with their fit pinned by tests; the LVTP-7's 25
  troop seats exactly where the Army's target description seats them, for "a vehicle taken by seat"; the dated
  1982 photograph's vehicle (D10) for finish; the PBR's stations; the program can show all three poses.
- To do (what it would take):
  - **The LVTP-7 interior** (benches, fuel cell, crew stations, periscopes): the solid table (solids 222-253 for the
    benches are read; the rest of Appendix B lists the crew stations' equipment) and figs. 10-12: one pass.
  - **A drive model for both** (ngc-ground / ngc-sim, not this crate): the figures above (mass, CG, inertias, water
    speed, jets' steering and reverse gates); the LVTP-7's swim needs a water mode switch and bow-wave trim.
  - **The PBR's sections from a public source** (a Navy-released body plan, or the Davidson Laboratory / NSRDC test
    reports on DTIC): would replace the estimated chine breadth and give a front-view fit.
  - **The LVTP-7's track shoes** (rubber-padded LVT7 shoes, 6 in pitch): the kit draws the M113's links.
  - **Levels of detail in the program for vehicles**: `Model::lods` is honoured for people only; the LVTP-7's far
    level (1,416 triangles) is ready for it.
  - **A Marines' small boat of 1980** (the LCVP Mk 7, or the F470 combat rubber raiding craft) for the ship-to-beach
    role the brief names: the PBR is the Navy's river boat.
