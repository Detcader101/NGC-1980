# look-huey-2: the UH-1H follow-up list (ngc/look-huey-2)

Branch `ngc/look-huey-2` from `ngc/shader-library` 70f89f5 (2f4e426 HANDOFF). Follow-up to
[look-huey.md](look-huey.md): cyclic grip and collective head, overhead console, armoured seats, skin detail from the
-23-1 skin figures, the flight model's tail rotor station, the LOD / merge budget. Everything from public-domain US
Army manuals (TM 55-1520-210-10 February 1988 and TM 55-1520-210-23-1 1987, archive.org) stored or cited in
`docs/ngc1980/reference/uh1/SOURCES.md`; no other game's files.

## Reference set added

| Source | Licence | Used for |
|---|---|---|
| TM 55-1520-210-10 fig. 2-5 sheet 3, overhead console (page n71) | public domain | traced into `game/js/uh1overhead.json` by `tools/hueyoverhead.mjs` |
| TM 55-1520-210-10 fig. 2-5 sheet 1, crew compartment (page n69) | public domain | the console's place and orientation (breakers forward, switch panels aft, pilot's column on the right), map lights, FAT indicator |
| TM 55-1520-210-10 fig. 2-8 electrical system (page n75) | public domain | the DC circuit breaker panel's blocks (ESSENTIAL BUS 3 x 19, 28 VAC, 115 VAC, NON ESS) |
| TM 55-1520-210-10 fig. 2-3 pilot / copilot seat (page n65), para 2-10b | public domain | the armoured seat's parts |
| TM 55-1520-210-10 para 2-29, 2-30 | public domain | the cyclic grip's and the collective switch box's switches (the 1988 -10 has no grip figure) |
| TM 55-1520-210-23-1 fig. 2-4 sheets 1-5, fig. 2-5 (pages n137-n142) | public domain (microfilm) | skin panel joints, cowl louvres, Dzus fastener rows |

## Dimension table (model metres; sources; "figure" = proportion read off the TM drawing, which gives no number)

| Item | Value | Source / note |
|---|---|---|
| Overhead console switch section | 332 x 429 mm (two 146 mm panel columns on a centre rail) | fig. 2-5 sheet 3 traced; scale from the 5.75 in (146 mm) console panel width (MS 25212) |
| Console switch panels (copilot column, fwd to aft) | DOME LTS 70 mm, EXT LTS 60, MISC 69, CABIN HEATING 78, blank 77, NVG POSITION LTS 71 | traced (`uh1overhead.json` panels) |
| Console switch panels (pilot column) | INST LTG 205 mm, AC POWER 69, DC POWER 108, blank 40 | traced |
| Rheostat knob bezels | 33 mm; rotary selectors 50 mm (AC PHASE VM, DC VM), 50 (WIPERS), 32 (BLEED AIR / AFT OUTLET); toggles 13-19 mm bases | traced |
| Console place | z -2.29 .. -1.40 (0.89 m), bottom face y 0.33, 0.35 m wide at the bottom, 0.43 at the roof | sheet 1 (from the windscreen bow aft, between the greenhouse windows); the breaker section 0.46 m forward of the switch section |
| DC breaker panel | ESSENTIAL BUS 3 rows x 19, 28 VAC 6, 115 VAC 7, NON ESS 3 | fig. 2-8 (counts); legends from the -10's equipment paragraphs where legible, otherwise the UH-1H breaker names in the text: **row order OPEN** (the scan's lettering is too small) |
| Cyclic grip | handle 125 x 36 x 46 mm leaning 7 deg aft, head 62 x 30 x 60 mm; hat 12 mm, buttons 9-11 mm, trigger 13 x 34 mm | figure proportions from public photographs of the Bell 204/205 grip; switch set per para 2-29 |
| Collective switch box | 66 x 50 x 85 mm at the end of the lever, twist grip 46 mm dia x 100 mm | para 2-30 (switch set); proportions from photographs |
| Armoured seat | pan 0.50 x 0.48 m, back 0.72 m above the pan leaning 6 deg, outboard armour plate 0.42 m deep to 0.74 m, inboard plate 0.28 m | fig. 2-3 proportions; para 2-10b (what is armoured) |
| Tail rotor hub (FM) | 8.66 m aft of the CG, 0.39 m right, 1.39 m above | -23-1 station diagram FS 479.4; -10 fig. 2-2 10 ft 2.5 in above the ground (ground 1.84 m below the CG); was [-8.70, -0.39, -2.03] |
| Boom skin joints | z 2.62 (boom attach), 3.12 (forward section), 5.2, 7.05; lap joints 2 cm above the widest line and 16 cm above the keel | -23-1 fig. 2-5 (forward section, top / side / bottom forward, centre, aft skins) - stations read off the figure, not dimensioned there |
| Cowl louvres | three pairs per side at z 1.02 / 1.37 / 1.72, 13 x 2 cm, y 0.585 / 0.645 | -23-1 fig. 2-4 sheet 5 item 3 (upper cowl louvers) - count and place from the drawing |
| Dzus fasteners | 9 cm pitch along the cowl seams at z -0.6 / 0.15 / 0.95 / 1.9 and the y 0.7 lower edge | -23-1 fig. 2-4 sheet 5 (the fastener rows drawn on the cowl) |

## Findings

(entries below, dated)

### 2026-11-02 - The 1988 -10 has no cyclic grip figure; the switch set is in the text
**Finding:** TM 55-1520-210-10 (February 1988, change 17) describes the grip in para 2-29 (cargo release switch, radio
ICS switch, armament fire control switch, hoist switch, force trim switch) and the collective head in para 2-30
(grip-type throttle, switch box with the starter switch, governor rpm switch, engine idle stop release switch, landing
light / searchlight switches; the copilot's lever with only the throttle, governor rpm and starter) but draws neither
(the figure list stops at fig. 2-10 servicing, then chapter 3 avionics). **Action:** built from the text's switch set
with proportions from public photographs of the Bell 204/205 grip (pistol handle with finger grooves, flat head with
the four-way hat in the middle, thumb buttons, the two-detent trigger under the head). The game's hit boxes stay where
they were (starter trigger, LDG LT on the box top). Evidence: `evidence/look-huey-2/cyclic_grip.png`,
`collective_head.png` (after) vs `cyclic_before.png`.

### 2026-11-02 - Overhead console: sheet 3 is a plan-view layout, sheet 1 settles the sides
**Finding:** fig. 2-5 sheet 3 draws the two switch-panel columns with FWD at the top; read as a true bottom view that
would put the pilot's column (INST LTG / AC POWER / DC POWER) on the copilot's side. Sheet 1 (the crew compartment from
the cabin) shows the six large INST LTG rheostats at the console's aft end on the right (pilot's) side, so sheet 3 is
laid out like a plan view: pilot's column at +x, forward at the top, mirrored for the page. The breakers fill the
forward part (dense rows in sheet 1), the switch panels the aft part. **Action:** the console is built that way:
switch section 0.43 m (traced 429 mm) aft, breaker section 0.46 m forward, from the windscreen bow (z -2.29) to
z -1.40, downward face at y 0.33, lettering with its top aft so it reads from the seat with the head tilted back.
**Trace:** `tools/hueyoverhead.mjs`, 4.30 px/mm from the 146 mm panel width; panel edge fits 0.96-1.0, item ring fits
0.84-1.0 (`uh1overhead.json`); overlay `evidence/look-huey-2/overhead_trace.jpg`.
**Dead end:** the placards were first drawn at the real 3-4 mm letter height (4 px/mm canvas) and were unreadable in
the 1280 x 720 headless frame; the face is now 6 px/mm with 6-8 mm lettering, as the earlier side-face console had.
**OPEN:** the ESSENTIAL BUS breaker legends are the -10's breaker names (NAV LIGHTS, CONSOLE PED LIGHTS, MAIN INVTR PWR,
FUEL QTY ...) in an order of our own: fig. 2-8's lettering is below the scan's legibility at 1547 px.

### 2026-11-02 - Armoured seat from fig. 2-3
**Finding:** fig. 2-3 (pilot / copilot seat) and para 2-10b give the parts (back, bottom and sides armoured; the
outboard armour plate with its adjustment lock; inertia reel at the top of the back with the lock-unlock control on
the front; lap belt with quick release; fore-aft and vertical adjusters) but no dimensions. **Action:** proportions
read off the figure (pan 0.50 x 0.48, back 0.72 above the pan at 6 deg, outboard plate 0.42 deep to 0.74 high, inboard
plate 0.28 high so the collective and pedestal clear it); the copilot's harness hangs loose on the cushion. Evidence:
`evidence/look-huey-2/seat_copilot.png`, `seat_pilot_wing.png`. The exterior stand-ins (hueyhifi.js shell) follow.

### 2026-11-02 - Skin joints from the -23-1 skin figures
**Finding:** TM 55-1520-210-23-1 fig. 2-5 (tailboom skins) names the boom's skins: a short forward section (items
15-17), top forward / centre / aft (2, 4, 5), side forward / centre aft / aft (13, 10, 9), bottom forward / aft (14,
11), the drive-shaft cover doors (1, 3); fig. 2-4 sheet 5 draws the upper cowl's louvre pairs and the Dzus fastener
rows along its seams, sheet 1 the forward fuselage panel numbering. The figures are exploded views without stations,
so the joint stations were read off the drawings against the boom length. **Action (hueyhifi.js bake):** boom frame
lines at z 2.62 / 3.12 / 5.2 / 7.05 (were 2.62 / 3.9 / 5.2 / 6.5), the top-side and side-bottom lap joints with 4 cm
rivet rows, three louvre pairs per side on the cowl, Dzus heads at 9 cm along the cowl seams, RESCUE arrows at the crew
doors and STEP at the kick-in steps. The microfilm sheets were not stored (legibility); URLs and pages in SOURCES.md.
Evidence: `evidence/look-huey-2/boom_skin.png`, `cowl_louvres.png` (hueymodel / hueylook views).
**OPEN:** the forward fuselage panel layout (fig. 2-4 sheets 1-4 numbering) is still the earlier generic set; the
louvre count per side on the real cowl varies with the IR suppressor fit.

### 2026-11-02 - Flight model tail rotor station
**Finding:** `hueyfm.js` TR_HUB [-8.70, -0.39, -2.03] (Heffley's hub, x forward / y right / z down) put the thrust
point 2.03 m above the CG and on the left; the airframe's hub (-23-1 station diagram FS 479.4, -10 fig. 2-2 10 ft 2.5
in above the ground, right side per the -10 top view and 1980s photographs) is 8.66 m aft, 0.39 m right, 1.39 m above.
The brief's "about FS 522 / WL 170" does not fit the airframe: the tail cone ends at FS 489.4 (41 ft 5 in from the nose
at FS -7.6) and the -10 height to the hub, 3.11 m, gives WL ~130 on the fuselage datum; the first pass found the -23-1
boom WL 137.555 drawn on its own tilted datum. **Effect:** the yaw arm changes 4 cm (0.5 %); the lateral offset of a
y-directed thrust makes no moment either way, so the side was cosmetic for the FM; the roll moment of the tail rotor
thrust drops by a third (1.39 / 2.03), which the lateral cyclic trim in a hover shows. Hover trim (scenes/hueyhover.json,
10 s hands-off at 8 m with the stability assist): see the table below.

## Hover trim before / after the tail rotor station (scenes/hueyhover.json, 10 s hands-off at 8 m, stability assist)

| | base 70f89f5 (TR_HUB [-8.70, -0.39, -2.03]) | ngc/look-huey-2 ([-8.66, 0.39, -1.39]) |
|---|---|---|
| torque | 36 psi, coll 0.43, NR 100 % | 36 psi, coll 0.43, NR 100 % |
| pedal | -0.22 | -0.23 |
| lateral cyclic | **-0.14** | **-0.05** |
| longitudinal cyclic | 0.15 | 0.14 |
| pitch / roll | 4.1 deg / -1 deg | 4.1 deg / -2 deg |
| drift | 0.09 m/s | 0.22 m/s |
| run | shader-library/tools/runs/2026-11-02_17-03-38-hueyhover (PASS 3/3) | tools/runs/2026-11-02_17-09-27-hueyhover (2/3) |

As predicted: the yaw trim (pedal) is unchanged, the roll moment of the tail rotor thrust drops by a third with the
hub 0.64 m lower, so a third less left cyclic holds the hover (the real UH-1H hovers left-skid-low with a little left
cyclic: -0.05 is the more plausible figure). The after-run's third expect (forward flight) failed with a **rotor
strike on the ALBATROSS's island**: the scene hovers 8 m over the deck pointing at the island (HDG 092,
`evidence/look-huey-2/hover_chase_after.png`), 5 s of W at ~1 fps game time put the nose 12 deg down at 23 kt into
it; the base run left at +5.7 deg / 32 kt. The drift (0.22 vs 0.09 m/s) is the only hover difference; one run each
under load 25: **re-run below** before attributing it.

## Per-LOD budget (tools/scenes/hueymodel.mjs, `hyStats`)

| LOD | draws | triangles | note |
|---|---|---|---|
| near | 108 | 149.6 k | exterior + cabin + crew figures (the cockpit module is separate: ~109 draws when seated) |
| mid | 22 | 4.9 k | (26 / 50.1 k before the stats fix) |
| far | 14 | **1.35 k** | first counted as 18 / 46.6 k: the four crew figures (untagged meshes under the near group) were counted in every level; stats fixed (tagOf for untagged meshes), re-run 2026-11-02_19-29-51-hueymodel PASS 6/6 |

All LODs together 154.9 k (budget 160 k), 132 meshes; skids on the ground line, 17.39 m with the rotors turning. The
model keeps its own three-level screen-door dissolve (hueyhifi.js `lodify`, the same technique as renderkit/lod.js);
createLOD / mergeUnit adoption and the cockpit merge (its moving groups need names, the hit boxes an `extra` keep) are
still the open perf follow-up (PERF-BUDGETS.md).

## Regression status (2026-11-02, one scene at a time, load average 19-30 from other agents' browsers; "load" = a game-time wait that ran out at ~1 fps)

| Scene | Result | Run folder | Notes |
|---|---|---|---|
| check.mjs syntax / types | 788/788; 553 errors = baseline | tools/runs/check-* | |
| hueycockpit.mjs (base, before any edit) | 7/7 | tools/runs/2026-11-02_16-38-57-hueycockpit | snap's "source changed" note only (edits during the run) |
| hueycockpit.mjs (items 1-3) | 7/7 | tools/runs/2026-11-02_16-51-49-hueycockpit | same note; placards unreadable at 3-4 mm (fixed) |
| hueycockpit.mjs | **PASS 7/7**, 0 errors | tools/runs/2026-11-02_17-28-53-hueycockpit | BATTERY hover + click lands on the traced DC POWER switch |
| hueyhover.json (base 70f89f5) | PASS 3/3 | shader-library/tools/runs/2026-11-02_17-03-38-hueyhover | trims in the table above |
| hueyhover.json | 2/3 | tools/runs/2026-11-02_17-09-27-hueyhover | forward flight: rotor strike on the island (see above; re-run below) |
| hueymodel.mjs | 5/6 | tools/runs/2026-11-02_17-16-01-hueymodel | the new far-LOD expect failed on the stats' counting of untagged meshes (fixed, re-run below); size / ground line / 160 k / shell PASS |
| hueyhotas.mjs | **PASS 11/11** | tools/runs/2026-11-02_17-40-00-hueyhotas | starter trigger, LDG LT, view on the new collective head |
| smoke.json | **PASS 5/5** | tools/runs/2026-11-02_17-45-15-smoke | |
| perflod.mjs | **PASS 4/4** | tools/runs/2026-11-02_17-47-02-perflod | |
| xr.mjs | **PASS 38/38** | tools/runs/2026-11-02_17-48-57-xr | stereo cockpit: `evidence/look-huey-2/xr_cockpit_stereo.png` |
| hueylook.mjs | PASS (pictures, 0/0) | tools/runs/2026-11-02_18-00-29-hueylook | boom joints, cowl Dzus / louvres, red troop seats checked |
| interiors.mjs | 16/20 | tools/runs/2026-11-02_18-07-15-interiors | FAIL: "out again" Y-tap at ~1 fps, the house door / hall waits (no Huey code; the first pass had the same set at 11/31). The Huey troop place PASSES |
| airlift.mjs | **PASS 14/14** | tools/runs/2026-11-02_18-36-14-airlift | nine troops aboard (945 kg), dismount, jeep slung to the island |
| hueysight.mjs | PASS (pictures, 0/0) | tools/runs/2026-11-02_19-27-24-hueysight | |

Re-runs after the stats / placard fix (one at a time):

| Scene | Result | Run folder | Notes |
|---|---|---|---|
| hueymodel.mjs | **PASS 6/6** | tools/runs/2026-11-02_19-29-51-hueymodel | far LOD 1.35 k tris / 14 draws, mid 4.9 k / 22, near 149.6 k / 108 |
| hueycockpit.mjs | **PASS 7/7** | tools/runs/2026-11-02_19-45-11-hueycockpit | the two new overhead looks were aimed at the roof (retargeted; final run below) |
| hueyhover.json | 2/3 (reproduces) | tools/runs/2026-11-02_19-58-57-hueyhover | see the OPEN entry below |

### 2026-11-02 - hueyhover.json forward flight: a reproducible regression of the tail rotor station (OPEN)
**Finding:** the re-run (tools/runs/2026-11-02_19-58-57-hueyhover) reproduces the first after-run to the digit
(hover: lat -0.05, pedal -0.23, drift 0.22 m/s; after 5 s of W: 23 kt, pitch -12.2 deg, then "HUEY LOST - ROTOR
STRIKE" on the ALBATROSS's island), while the base passed 3/3 (32 kt, +5.7 deg). Two identical after-runs against one
base pass under the same load: **attributable to the FM change**, not to load.
**Cause (mechanism):** the thrust point only enters the FM through `cross(TRH, F)` and `cross(wb, TRH)`: the yaw arm
is unchanged (8.66 vs 8.70 m), pitch is untouched, the tail rotor's roll moment falls from 2.03 T to 1.39 T and its
roll-rate coupling with it. The stability assist's lateral trim and the drift it leaves (0.22 vs 0.09 m/s) change
the first seconds of the transition, and the scene's hover sits 8 m over the deck pointing at the island (HDG 092),
so the path difference ends in the superstructure. `UH1H.CYC_BIAS` ("INFERRED from H trims") and the assist gains were
tuned against the old 2.03 m arm. **Action:** the station is kept (it is the airframe's); the lateral trim / assist
retune is **OPEN** for the FM owner, and `scenes/hueyhover.json` should take off along the deck, not toward the island.
Evidence: `evidence/look-huey-2/hover_forward_before.png` (base: away over the bow), `hover_forward_strike_after.png`.
If a merge cannot wait for the retune, reverting `TR_HUB` to [-8.70, -0.39, -2.03] restores the base behaviour
(one-line change, hueyfm.js).

| hueycockpit.mjs (final, retargeted looks) | **PASS 7/7** | tools/runs/2026-11-02_20-07-10-hueycockpit | `evidence/look-huey-2/overhead_switches_after.png`, `overhead_breakers_after.png`: the console's downward face lit (emissive 0.85), plates and label rows visible; at the headless 60 % resolution and the grazing angle the words are not resolvable - **check in the browser at full resolution** (preview server 8819), OPEN if still too small |

## 2026-11-02 20:25 orchestrator: TR_HUB reverted before merge
`hueyfm.js` `TR_HUB` put back to `[-8.70, -0.39, -2.03]` (the forward-flight regression above: 23 kt / -12 deg / rotor strike at the island with the airframe station). hueyhover.json after revert: PASS 3/3 (32 kt, +5.3 deg; run `tools/runs/2026-11-02_20-22-10-hueyhover`). OPEN for the FM owner: move the hub to the airframe station [-8.66, 0.39, -1.39] together with a retune of `UH1H.CYC_BIAS` / lateral assist so hueyhover stays 3/3.
