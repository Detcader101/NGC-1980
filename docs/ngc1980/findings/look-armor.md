# Findings: ngc/look-armor (blueprint rebuild of the armour: M60A3, M113A2/M163, ZSU-23-4, vehicle guns, LCM-8)

Branch from ngc/shader-library 200e0d7. Method: the milsim-blueprint skill (trace3view / fit.mjs), one unit at a time.
Format per finding: Finding / Evidence / Cause / Action.

## 1. M60A3 TTS (pinned: US Army, USAREUR 1980, 3-64 AR, MERDC Summer Verdant)

### Sources
- **MS52223(AT)**, TACOM military standard drawing 8736945 "Tank, Combat, Full Tracked: 105 mm Gun, M60A3 Passive",
  26 Aug 1985 (Distribution A, public domain): dimensioned side and front views + vehicle characteristics. Stored in
  `docs/ngc1980/reference/m60a3/` with SOURCES.md. No top view exists on it.
- Dated photos: Reforger '82 left side (Bob Simons, 22 Sep 1982), DF-ST-83-05566 (3AD, Apr 1982), both PD.
- TM 9-2350-253-10 (the operator's manual with the crew-station figures) is **not online** anywhere I could find
  (archive.org, DTIC, military-references, Commons); the -20P-1 parts manual is (PD, not yet used).

### Dimension table (hull frame: x right, y up, z aft; origin midway between roadwheels 1 and 6)

| Dimension | Drawing | Model before | Model after | Source |
|---|---|---|---|---|
| Hull length | 273-1/2 in = 6.947 m | 6.94 (z -3.47..3.47) | 6.947 (z -3.443..3.504) | MS52223 label |
| Track length / overhangs | 261-5/8 in; 3-9/16 front, 8-5/16 rear | - | idler/sprocket from the trace | label |
| Roadwheel 1 to 6 | 166-11/16 in = 4.234 m (even, 0.847 m) | 4.0 m (0.8 m) | 4.234 m | label + circle fit |
| Roadwheel hub height / tyre r | 0.45 m / 0.333 m (26 in) | 0.415 / 0.330 | 0.447 / 0.330 | traced |
| Track thickness (ground to wheel path) | 4-5/8 in = 0.117 m | 0.085 | 0.117 | label |
| Idler hub (z, y, r rim) | -2.910, 1.013, 0.336 | -2.93, **0.60**, 0.31 | -2.91, 1.01, 0.31 | traced |
| Sprocket hub (z, y) | 2.901, 1.10 | 2.95, **0.67** | 2.90, 1.10 | traced |
| Support rollers (z; y; r) | -1.910 / 0.041 / 1.465; 1.24; 0.15 | -1.45 / 0 / 1.45; **1.0**; 0.12 | as drawing | traced |
| Ground clearance | 18 in (15 in at the escape hatch) | 0.463 | 0.457 | label |
| Hull roof (turret datum line) | 69-1/16 in = 1.754 m | **1.86-1.90** | 1.754 | label |
| Turret ring centre z | 113-1/2 in from the hull front (label) / 115.5 in (line art) | -0.25 | -0.510 (line art) | traced |
| Trunnion (gun axis height, z) | 82-9/16 in = 2.097 m; 43-1/2 in ahead of the turret centre | **2.36**, -1.30 | 2.097, -1.631 | label |
| Trunnion to muzzle | 168 in = 4.267 m | 4.65 | 4.267 | label |
| Gun overhang (0 deg, forward) | 98 in = 2.489 m (label); 9.436 m overall | 2.95 | 2.455 (line art turret) | label |
| Turret roof | 2.72 m (y_t 0.965) | 2.96 | 2.719 | traced |
| Cupola centre | 21-3/4 in right, 25 in aft of the turret centre | x 0.6, z_t 0.30 | x 0.552, z_t 0.635 | label |
| Overall height (periscope) | 129-3/16 in = 3.281 m | ~3.5 | 3.281 | label |
| Antenna top | 136-3/8 in | - | (antennas 2.8 m whips) | label |
| Width over tracks / track centres / track width | 143 / 115 / 28 in | same | same | label |
| CG | 125 in aft of the track front, 1.07 m up | [0, 1.18, 0.05] | [0, 1.07, -0.16] (+ level preload LOADF) | drawing mark |
| Approach / departure | 34 deg 45 min / 44 deg 30 min | - | from the idler/sprocket positions | label |

**Finding: the old model was 12 cm too tall in the hull and its turret sat 22 cm too high; the whole running gear was
wrong in height (idler 41 cm low, sprocket 43 cm low, rollers 24 cm low), so the track top run and the fenders were
~0.35 m too low and the hull side was a slab.** Cause: built from overall dimensions (Jane's / AFVDB) with the parts
eyeballed inside them. Action: rebuilt from the drawing (below).

**Finding: the drawing's gun tube is drawn at half length** (muzzle extension line 13 in ahead of the hull front vs the
98 in label; the reversed gun 21 in past the rear vs 51-1/2 in). The labels govern; the tube is excluded from the fit.

**Finding: the scan is anisotropic** (vertical px/in +0.8 % in the side view, +1.7 % in the front view): both views are
resampled to isotropic crops before tracing (tools/blueprint/m60a3/traceable.py).

**Finding: the published contact length (4.235 m, AFVDB) equals the drawing's first-to-last roadwheel span (166-11/16
in)**; trackfm's generic estimate (span + 0.64 x wheel radius) gave 4.52 m with the true span. Action: `TRACK.CONTACT`
(optional per vehicle) in trackfm; tankbench 73/73 as before.

### Configuration table (exterior, one row per visible item)

Status: **done** = placed from the drawing (D) or a dated photo (P); **kept** = the earlier part, re-seated on the new
hull / turret; **todo**.

| Item | Where (hull / turret frame) | Source | Status |
|---|---|---|---|
| Hull loft: nose, 65 deg upper glacis, lower front plate, sponsons over the tracks, belly bowl, engine deck, rear slope | z -3.443..3.504 | D (side + front traces); glacis angle AFVDB | done |
| Fenders, front fender slope over the idler, lips, mud flaps | y 1.545, out to 1.816 | D | done |
| Fender stowage boxes (2 front, 3 rear per side) | tops 1.70 / 1.84 | D (side trace) + P | done |
| Headlight clusters with brush guards, blackout marker | x 0.82, y 1.44 | D (front view) | done |
| Tow hooks front / rear, pintle, infantry phone box, tow cable coil, jerry cans | | P (Reforger '82) | kept |
| Engine deck grille doors, exhaust grilles (TTS heat) | | P | kept (re-seated) |
| Driver's hatch + 3 M27 periscopes | z -1.86 | D (behind the glacis top) | done |
| Spare track blocks on the glacis | | P | kept |
| Running gear: 6 dual roadwheels, torsion arms, 3 shocks, 3 support rollers, compensating idler, 11-tooth sprocket, T142 track (80 shoes, rubber pads) | positions D | D + circle fits | done |
| Turret casting (needle nose, sides, bustle) | ring z -0.51, y 1.754 | D (side, front) + S (plan) | done |
| Turret side stowage boxes, grab rails, lifting eyes | | D (front width) + P | done |
| Loader's hatch, M37 periscope | x -0.6 | P | kept |
| TTS armoured head + doors (gunner) | z_t -0.45..-0.22, x 0.55 | D (side step, front box) | done |
| M239 smoke launchers (2 x 6) | front flanks | P | done |
| M19 cupola, 8 vision blocks, hatch, M36 periscope head, M85 + mantlet | x 0.552, z_t 0.635 | D (labels + trace) | done |
| Gun: shield + canvas cover, M68 tube with thermal sleeve and bore evacuator, coax port | trunnion D, length D | D + P | done (lengths) |
| AN/VSS-1 searchlight on the shield (armoured shutter) | 0.92 ahead / 0.49 above the trunnion | D | done |
| Bustle rack + crew kit, antennas (2), crosswind sensor mast | | D (rack extent) + P | done |
| Markings: bumper codes, registration, MLC 60 disc, turret number | | AR 750-58 (1980) | kept (re-seated) |
| Mine-plow mounting brackets on the nose (seen on the Reforger '82 tank) | | P | todo (fit, not all tanks) |
| Commander's / loader's M240 / skate mount | | P | todo |
| Panel lines, weld seams, casting texture of the turret | | P | todo (normal/detail map) |

### Fit (tools/blueprint/m60a3/fitall.mjs; side + front, no top view exists)

| View | Before (200e0d7) | After | Target |
|---|---|---|---|
| Side IoU / max gap | 0.656 / 1.44 m | **0.938** / 1.31 m (a few edge columns at the ring's rear edge) | 0.97 / ~1 % |
| Front IoU / max gap | 0.822 / 1.49 m | **0.920** / 1.04 m (asymmetric cupola rows) | 0.97 / ~1 % |

Measurement conventions (in fitall + the dev page, documented there): the gun tube forward of the shield is excluded
(drawn at half length); the running gear is filled ground-to-wheel-top between the outer roadwheels in the mask, as the
line art draws it; the tow cable under the bustle is whitened so the open air under the bustle stays open (Reforger '82
photo). Residual by z bin (fitbins): nose -3.5..-3.0 (the drawing's line art closes the 7 cm gap between the track over
the idler and the fender), the gun shield / chin (-2.0..-1.75, +0.2 m), the rear deck at 1.75 (+0.23: unidentified
connector), front rows 2.8-2.9 (the fit mirrors the cupola side onto the loader's side). Not chased further this pass.

**Finding: the dev overlay had every camera at identity orientation** (a comment I inserted swallowed
`ortho.lookAt`); caught by the empty side masks, fixed before any number above was taken.

**Finding: the belt path round the traced idler and sprocket is 15.5 m; with AFVDB's 80 shoes of 6.94 in the links
gap.** The visual track now has 88 links (the sim does not use the shoe count). Open: reconcile with a T142 source.

Evidence: `docs/ngc1980/evidence/look-armor/m60a3/`: before/after-ref_side.png, before/after-ref_front.png (red =
MS52223, blue = model), view-front34 / view-left / view-rear34 / before-view-front34.png, proportions.png (Reforger '82
left side vs the model), trace-*-debug.png. tankmodel.mjs PASS 2/2 (38.9 k tris, 369 meshes).

### The sim on the drawing's hull (2026-10-30)

**Finding: the drawing's geometry broke three gameplay checks, each traced to a stale number, not to the drawing.**
tankdrive.mjs went 10/10 on 200e0d7 to 7/10 on this branch: (1) the hull contact probes were still on the old hull (the
"nose" probe 15 cm below the new lower front plate caught the 0.91 m step's lip); re-seated on the drawn surfaces.
(2) With the drawn 2.10 m gun axis (was 2.36) the stabilised muzzle ran into the 60 % ramp face before the tracks
reached it: four `gunDug` events (0.25 hp each) put the gun out, so the gunnery lanes never fired. The test lane now
elevates the gun 15 deg first (crew procedure for an obstacle); the mantlet plate and the gun / breech components moved
to the new trunnion. (3) tankbench "cannot climb 1.2 m" failed: with the idler hub at the drawn 1.013 m, track traction
on the wall face walks the hull up a 1.2 m step. The sim's front envelope circle (`M60A3.TRACK.FRONT`, trackfm
contacts) is now a tuned value (y 0.70: 0.91 m climbs, 1.2 m does not, 2.59 m trench crosses) and the model draws the
idler at the drawing's hub (`DWG.IDLER_Y`); recorded as a sim calibration, not geometry.

| Check (this branch, quiet PC) | Result |
|---|---|
| tankbench.mjs | 73/73 |
| defenceunitsbench.mjs | 8/8 |
| tankdrive.mjs | 10/10 (7/10 before the fixes; 10/10 on 200e0d7) |
| mergecheck.mjs (tankdrive, merged meshes) | 11/11 (8/11 before the fixes) |
| armorgame.mjs | 9/12 before the fixes (the step + gunnery causes above). After the fixes, on the merged head (a5c69d1) under load 80-90: 5/7 when my 30 min cap stopped it (the landing-hard climb wait timed out at ~2000 s wall clock): not evidence; **owes a quiet-PC re-run** |
| merged head a5c69d1 (ngc/shader-library ba38a14 merged) | syntax 728/728, types 555 (baseline 556), tankbench 73/73, defenceunitsbench 8/8, smoke 5/5, tankdrive 10/10 |
| tankmodel.mjs (M60A3 / VEH=m113) | 2/2 / 2/2 |
| tankinterior.mjs, tankm113.mjs | 2/2, 5/5 |
| defence.mjs | 11/11 |
| smoke.json | 5/5 |
| syntax / types | 697/697; 571 on the committed tree (baseline 572; the uncommitted _base_m60 scratch copies add 18 locally) |

### Crew stations (partial this pass)
The exterior now puts the TTS head at z_t -0.45..-0.22 (it was -0.98..-0.62); the gunner's sight camera moved with it.
The cupola moved 0.335 m aft (25 in behind the turret centre, label): the commander's station (attached to the cupola)
follows; his eye, the head-out crewman and the commander figure were re-seated. The driver's hatch moved to z -1.86 and
the roof to 1.754: eye and head-out figure re-seated. **Open:** the gunner's interior (eyepiece, power control handle,
M21 computer panel, handwheels) is still laid out round the old TTS position (~0.3 m forward of the new head; only
visible from inside, where it is self-consistent) and was not traced from TM 9-2350-253-10, which I could not find online
(the -20P-1 parts manual is available; its figures would fix the panel layouts). No DCS-grade cockpit pass was done on
the crew stations: that remains the next job for this unit.

Sources located for that job (not yet used): DTIC ADA174006 "M60A3 Tank Procedure Guides" (ARI Research Product 85-09,
Feb 1985, archive.org DTIC_ADA174006, PD): the commander's and gunner's procedures as flowcharts with the real switch
names and sequences (e.g. "Set ELEV/TRAV POWER switch to ON ... range from gunner's handles", "Last round sensing
switch"): the legends and sequences for the stations' switches and placards; no panel drawings. Candidate figure
sources on archive.org (Army TMs, PD): micro_IA41152635_0467..0470 (DS/GS maintenance, turret for the M60A1 (RISE),
Jul 1980: the gunner's and commander's stations share most of their layout with the A3) and micro_IA41152605_1102
(DS/GS/depot maintenance for the M68 gun, mounts M116/M140 and the tank commander's cupola, 1966).

## 2. M113A2 (pinned: US Army 1980, 2-41 IN) and the M163 VADS on the same hull

### Sources
TM 55-2350-224-14 (HQDA 1993, PD) fig. 1-4 (M113A2 / M113A3 side + rear, dimensioned) and fig. 1-16 (M741A1 Vulcan
carrier, vector line art); fig. 1-3 photo (M113A2 from the front quarter, above). TM 9-2300-257-10 (1978) tabulated
data. Stored in `docs/ngc1980/reference/m113a2/`.

### Dimension table (hull frame: origin midway between roadwheels 1 and 5)

| Dimension | Drawing | Model before | Model after |
|---|---|---|---|
| Hull length | 191.5 in = 4.864 m, z -2.316..2.549 (the hull sits 0.117 m aft of the wheel centre) | z -2.43..2.43 | as drawing |
| Roadwheel 1 to 5 | 105 in = 2.667 m (even, 0.667) | **2.44 m (0.61)** | 2.667 m |
| Sprocket (front) / idler (rear) hubs | z -2.18 y 0.53 / z 2.03 y 0.45 | -1.98 / 1.97 | as drawing |
| Roadwheel hubs | y 0.38 (24 in wheels -> 0.075 m track) | 0.365 | 0.38 |
| Ground clearance | 16 in = 0.406 m | 17.1 in (AFVDB) | 16 in |
| Nose / glacis | nose top 0.95 m, 45 deg to the roof at z -1.416 | nose 1.0 at -2.43, roof edge -1.52 | as drawing |
| Roof | 1.85 m (72 in label at the rear; line art 1.85) | 1.85 | 1.85 |
| Rear face | leans in: z 2.549 low -> 2.30 at the roof (0.249 m over 1.25 m) | vertical at 2.43 | as drawing (ramp hinge 0.55 / 2.53, ramp leans 11.3 deg when up) |
| Hull width | +-1.283 (rear view); 105.8 in over the rear boxes; 85 in track centres; 15 in tracks | 1.27 | 1.283 |
| Commander's cupola / M2 pivot | z -1.28..-0.62 (side trace), just right of the centre line (photo) | **x 0.25, z -0.35** | x 0.06, z -0.95 |
| Driver's hatch | at the roof's front edge (photo) | z -1.35 | z -1.12 (interior driver room moved with it) |
| Height over the MG | 98.3 in = 2.497 m | ~2.3 | MG raised to ~2.35 receiver top |

Contact length: `TRACK.CONTACT` = 105 in (AFVDB 2.67 m = the drawing's roadwheel span). tankbench 73/73 before and after.

### M163 VADS (units/defence/models.js buildVADS)
**Finding: the VADS had its own extruded-prism M113 hull** (a second, different model of one vehicle). Action: the
M741A1 carrier is now `buildM113Mesh({ variant: 'm741' })` (no cupola / M2 / cargo hatch; bumper codes 5-52ADA A-23),
and the turret is re-proportioned from fig. 1-16: ring at z -0.02 on the roof (was 0.6 m further aft), side shields
sloping from the roof at z -0.82 to the 2.66 m top (104.8 in label), gun axis 2.40 m (was 2.60), muzzles at z -1.44 in
the pitch frame (fig. 1-16: -1.654 hull). The userData contract (yaw, pitch, spin, muzzles, lamp, flashes, team, h) is
unchanged; defenceunitsbench 8/8 before and after. The M113 stencil decals are skipped in headless node builds.

### Fit (tools/blueprint/m113a2/fitall.mjs; side + rear)

| View | Before | After |
|---|---|---|
| Side IoU | 0.877 | **0.907** |
| Rear IoU | 0.944 | **0.962** |

Residual: the cupola / M2 band (z -1.25..-0.5: the line art draws the gun ~0.4 m lower than its own 98.3 in "top of
machine gun" label; the model keeps the label), the rear (the rear face's top edge, 2.3-2.4). The rear jerry cans were
removed (not on the TM figure). Low resolution: 1 px = 1.1 cm.

## 3. ZSU-23-4 (defence/models.js buildShilka)
Sources: FM 100-2-3 (1991, PD) 6.5 x 3.1 m, 2.60 / 3.75 m; TRADOC Bulletin 4 (1976, PD; 21 x 8.9 x 7.5 ft intel
figures); the US recognition graphic on Commons (File:ZSU234graphic2.gif, PD) traced at 35.2 px/m (2.8 cm/px); the MHM
Dresden side photo (CC BY-SA 3.0, LutzBruno). **Finding:** hull roof 1.42 m in the model vs 1.66 m (graphic and photo
agree); roadwheel pitch 0.92 vs 0.77 m; the turret 0.7 m too far forward. Rebuilt hull (lower hull + full-width upper
hull), running gear, turret profile (front z -1.85, roof hump 2.32-2.57 m), gun cradle. Side IoU against the graphic:
0.624 (the dish/mast columns and the coarse 427 px source dominate). **Open:** a better dimensioned source (the Soviet
GM-575 / ZSU-23-4M drawing albums on military-references.com are measure-only, licence unclear), then a proper fit.

## 4. Vehicle guns (units/armor/mggeo.js)
One builder per gun, used by every carrier: M2HB (FM 23-65 table 1-1: 65.13 in, 45 in barrel; TM 9-1005-213-10 fig.
1-1 for the receiver / support / exposed barrel split) on the M113A2 cupola and the M35A2 M36 ring (only the gun block
in m35model.js changed); M85 (TM 9-1005-231-10: 54-1/2 in) in the M60A3's M19 cupola, its barrel now reaching 1.16 m
past the cupola front as on MS52223 (it reached 0.75 m); the M240 coax port on the M60A3 shield (MS52223 sheet 2:
M240 coax). The M113 sim's muzzle point moved to the new barrel end (1.29 m). The M151's pedestal M60 is an infantry
weapon (not mine). Evidence: evidence/look-armor/guns/.

## 5. LCM-8 Mod 1
**One model now:** units/wheeled/lcm8model.js is an adapter over units/armor/lcm8.js (the armour delivery's model and
constants, its deck function and buildHardMesh untouched), keeping its API (`ramp.rotation.x = -1.32 k`, WELL, BOW_Z,
L, W) by mapping k onto the armour model's ramp angle. Source: TM 55-1905-217-34 (1974, PD) fig. 1-1 (oblique, with
the fittings key); US Navy fact file 73.7 x 21 ft. **Open:** no orthographic profile found (TM 55-1905-217-12 not
located), so no three-view fit; the truck delivery (wheeledgame / motorpool scenes) not re-run.

## 6. Shape pass (look-armor-2, 2026-10-30): proportions were right, shapes were boxes

**Finding: every armour model was built from flat-shaded polyline rings (`loftHalfRings`), extruded prisms and box
primitives, so a hull on the drawing's lines still read as a stack of boxes.** Cause: the house kit (`flatShading: true`
on every armour material, 7-14 rings per hull, boxes for everything else). Action: `units/armor/armorloft.js`, a smooth
kit over `units/air/loftkit.js` (the Huey / Hornet / SR-71 lofts): `loftGeo` (superellipse sections, analytic normals,
uv 'arc', capped ends), `lathe` (turned parts with creases where the section asks), `rbox` (every edge rounded),
`tube`, `paintVerts` (the MERDC camouflage per vertex), `mergeIndexed`. `LM` in tankmodel.js is now smooth-shaded (plain
boxes keep their face normals). No box primitives are left in the M60A3 or M113A2 builders; the track shoes stay
boxes (instanced, 12 triangles each: they are blocks).

### M60A3 TTS (`buildM60A3Mesh`)
| Part | Before | After (source) |
|---|---|---|
| Hull | 13 polyline rings, flat | two lofts: (A) the cast lower hull between the tracks: the bow a deep bowl (the front view's arc, nB 2.2), behind it a flat floor with rounded chines (the floor lines at 0.55 m out to the tracks under the arc, front view), the glacis rolling over the rounded nose into the 35 deg lower plate; (B) the upper hull over the tracks from the sponson floor (1.53): 65 deg glacis, roof on the datum line, engine deck, rear slope, starting and ending as wedges where the top line meets the floor; cast edges rounded ~5 cm |
| Turret | 14 rings of a 7-point polygon | one loft of 59 sections, 56 around: the needle nose from the side trace, sides near vertical from 0.15 to 0.75 rounding into tight roof shoulders (front view), the undercut toward the ring, the bustle step behind the ring at z_t 1.08 (side trace: daylight under the bustle from there) |
| M19 cupola | two cylinders | turned casting: vertical base band to 0.16, the vision-block slope (front view: 1.22 m base, 0.65 m top) to the roof at 1.37 (turret frame, T), 8 blocks set in the slope at its angle, domed hatch, M36 head, the M85's armoured box the full height of the front wall (side trace) |
| Gun | cylinders | turned M68 tube in its thermal sleeve with 4 band clamps, the bore evacuator with tapered ends, bare muzzle and bore; canvas bellows boot; the laced canvas dust cover a loft over the rounded shield (front view 0.96 m wide) |
| Searchlight, TTS box, stowage, fenders, headlights, hatches, smoke launchers, rack | boxes, rods | rounded boxes, turned rings and lenses, bent tube brush guards and rack rails, smoke tubes with bores (one draw) |
| Running gear | cylinder stacks | turned dual roadwheels (tyre with rounded shoulders, dished disc, raised hub, 10-bolt circle: MS52223 / Reforger '82), the same for the support rollers and idler; 11-tooth sprocket with rounded bevelled teeth and dished hubs; the roadwheel arm support housings as flanged bosses on tubes to the hull side; tapered arms; turned shocks |

**Finding: the "toothed rear support roller" (evidence/look-armor/m60a3/proportions.png) was the track, not a part.**
`beltPath` forced every turn clockwise: the third support roller (z 1.465) sits 1.5 cm below the line from the second
roller to the sprocket top, so the belt turns slightly counter-clockwise there, and the arc code wrapped it the full
360 deg: the links ringed that roller like a second sprocket (MS52223's overlay shows the same ring). Fixed in
`beltPath` (a small counter-clockwise bend leaves the support with a kink). With the extra 1.24 m wrap gone the belt
round the traced idler and sprocket is 14.3-14.5 m, so the 88-link workaround goes back to the 80 T142 shoes (AFVDB).
It also fixes the M113's belt over its roadwheel tops.

**Finding: loftkit's sections leave a slit along the top centre line at high exponents.** sin(2 PI) is -2.4e-16, and
`|s|^(2/n)` turns that into x = -0.04 W at n ~20: a 5 cm slit along the M113's roof (raycast at x -0.05..-0.01) and a
4 cm one along the M60's deck. `armorloft.loftGeo` snaps the centre-line columns to x = 0. loftkit.js is untouched (the
air units use exponents <= ~4, where the error is under 0.1 mm); worth the same snap there if anyone raises n.

**Finding: the bowl.** The front view draws the bow as a deep arc from the tracks' inner edges down to the 18 in centre;
a bowl that deep along the whole hull (first try) dropped the front IoU to 0.847, because under the arc the drawing
also draws the floor lines at 0.55 m running out to the tracks: behind the bow the floor is flat with rounded chines
(widest line 0.75, nB 4), and the arm housings bolt to a vertical side. The drawing's own arc bottom reads 0.50 m
against its 18 in (0.457) label; the label governs.

**Finding: the dev page measured the running gear unlike the drawing.** The drawing's tracer floods from the border,
so the whole inside of the track loop is silhouette; the mask filled only a box between the outer roadwheels, which left
the region between the idler / sprocket and the end wheels open (nose bin -2.75..-2.5 +0.16 m, rear 2.25..2.5 +0.12 m).
The mask now fills the belt path polygon (game/dev/m60-ref.js), for the M113 too. Numbers below are on the new
convention.

Removed: the rear jerry cans (MS52223 draws a clean rear, as the TM does for the M113). Fixed: the tow cable coil was
edge-on to the side view (0.4 m ring behind the hull); now coiled flat on the rear plate. The driver's hatch is lower
(MS52223 shows daylight between the roof and the covered gun shield at z -2.0..-1.84).

| Fit (MS52223) | Before (672f54b) | After | Target |
|---|---|---|---|
| Side IoU / max gap | 0.938 / 1.31 m | **0.958** / 1.31 m | 0.97 / ~1 % |
| Front IoU / max gap | 0.920 / 1.04 m | **0.912** / 1.05 m | 0.97 / ~1 % |

Residuals (tools: a per-bin diff of trace vs mask, rows / columns over 0.15 m listed): side, the columns at z 0.58
(the drawing's daylight under the bustle starts 3 cm ahead of the ring edge), the driver's hatch columns z -1.86 (the
turret chin and the hatch still touch at the pixel), the nose -3.4..-2.9 (the line art closes the gap between the track
over the idler and the fender; the fender's inboard flange now closes most of it); front, rows 2.8-2.95 (the drawing's
cupola covers the centre line higher than a cupola 21-3/4 in off centre with a 0.62 m base can), rows 1.8-1.85 (the
deck edge and the fender boxes meet at the pixel), rows 0.4-0.5 (the label's 18 in floor against the line art's 0.50).
Photo side-by-side: evidence/look-armor/m60a3/proportions-shape.png (Reforger '82). Overlays shape-ref_side /
shape-ref_front.png; views shape-front34 / -left / -rear34 / -gear / -turret.png.

Triangles: 121 k on the dev page (LOD0, instanced links counted), 125 k / 312 meshes in tankmodel.mjs (with the crew
station interior); the PERF-BUDGETS tank line is 120 k at LOD0: LOD (step 4) owes the cut.

### M113A2 / M163 carrier (`buildM113Mesh`)
Two lofts like the tank's: (A) the lower hull between the tracks, (B) the upper hull over them from the 0.80 m sponson
floor: nose plate, 45 deg glacis, roof, the rear face leaning in; plate edges with a weld radius (superellipse n 40 at
the roof edge, 20-30 elsewhere: the side plates stay flat). Turned cupola (5 blocks), driver's hatch coaming and hatch,
smoke dischargers with bores (one draw), headlight guards as bent tube, tow eyes, ramp hinges, the trim vane with its
handles and edge frame, grille frame; the shared running gear above. Fit (TM 55-2350-224-14 fig. 1-4): side 0.907 ->
**0.931**, rear 0.962 -> **0.960**. Residual: the rear face's top corner (z 2.36-2.39: the drawing's ramp line leans the
other way at the top), the cupola / M2 band (the line art's gun sits below its own label, as before).

### ZSU-23-4 and the defence kit
`kit.js` `bake(root, { smooth: true })` (opt-in, `BAKED_SMOOTH`) keeps each part's normals instead of recomputing flat
ones; the other defence units (CIWS, Sea Sparrow, RUNAWAY) are untouched. The ZSU's hull is two lofts (lower hull,
upper hull with the glacis), its turret one loft with sloped sides and chamfered corners from the traced side profile,
the 2A7 barrels turned (jacket, barrel, flash hider), the RPK-2 dish a turned paraboloid shell (0.5 m, 0.19 m deep,
rolled rim, focus 0.33 m at the feed horn), hatches turned, boxes rounded. The userData contract is unchanged.

### Crew stations (partial) and the M163 turret, at closeout
- The M60A3 gunner's station (tankinterior.js sight housing, eyepiece, power control handle, handwheels, M21 panel,
  seat; armorstations.js TURRET POWER panel, computer panel hits, TTS knobs) moved 0.32 m aft under the drawn TTS head
  and round GUNNER_EYE_T. **Untested in a scene** (tankinterior.mjs was run before this change: 2/2). The trace from DTIC
  ADA174006 / micro_IA41152635_0467..0470 / micro_IA41152605_1102 (cockpit-accuracy section) is **not done**.
- M163 turret (models.js buildVADS): turned ring, plates with rolled edges, rounded housings, the AN/VPS-2 pod turned
  with its radome; baked smooth. defenceunitsbench 8/8 after it; **not looked at in a render** (the defence scene ran
  before this change).

### Tests (this pass, load 50-80)
| Check | Result |
|---|---|
| tankbench / defenceunitsbench / armordmgbench | 73/73, 8/8 (also after the M163 change), 18/18 |
| tankmodel.mjs M60A3 / VEH=m113 | 2/2 / 2/2 (125 k tris, 312 meshes) |
| tankinterior, tankm113, defence, tankdrive, mergecheck, armordmg | 2/2, 5/5, 11/11, 10/10, 11/11, 3/3 (before the gunner / M163 edits) |
| syntax / types | 750/750, 555 (baseline 555) |
| **Not run** | smoke, armorgame (still owed), wheeleddeliver / wheeledgame (LCM-8 truck delivery still owed), tankinterior + defence after the last edits |

### Left
LOD (step 4: the M60A3 is 121-125 k tris at LOD0 against 120 k; createLOD / mergeUnit levels not built), the crew
station trace (step 3), a second look at the M60's covered gun shield (the photo's cover is smaller and lower than the
drawing-sized loft), the M113 rear-corner residual, the scenes above.
