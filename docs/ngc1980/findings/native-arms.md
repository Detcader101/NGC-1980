# Findings: arms1, the M21 (accurized M14) with its Adjustable Ranging Telescope (ngc/native-arms1, brief native-briefs/arms1.md)

### State (rewritten at every commit)
- The job is complete (all committed). The asset: `native/tools/arms/build.sh` (near 39,376 / 4,499 / 1,050
  triangles, m21.glb 3.2 MB, arms.json); the side fit IoU 0.943; the Blender sheet 01-08; ngc-soldier `arms.rs`
  (24 tests green); the program's `scope.rs` / `scope.wgsl` / `--scope-test open|village|war` with frame tables in
  three places (part 5) and the program's pictures 09-11 (evidence/native-arms/program/).
- Open faults (in the tables): the 300 m board hidden by a tree on the chosen bearing; the telescope's picture
  softer than it should be (not run down); the second view costs 1.3-2.1 ms, ~1.2-1.5 of it the sun's shadow
  cascades rendered again (the 6.67 ms budget is not kept with the telescope up).
- Do not trip: the program embeds the GLB at compile time: rebuild it after build.sh. Never run Blender while a
  picture run measures frames. `crate::MainCam` must filter every new query of the main camera.

## 0. The subject as pinned, and what the Marines of 1980 really carried

**Built: the US Army's M21 sniper rifle as fielded around 1980** (an M14 National Match rifle accurized to the Army
Marksmanship Training Unit's specification: selected barrel, walnut stock impregnated with epoxy and the receiver
glass-bedded, a reworked trigger of 4.5-4.75 lb; FM 23-10 app. B-1) **with the Adjustable Ranging Telescope II on its
spring-loaded side mount** (a commercially procured 3-9x telescope with a ranging reticle and a ballistic cam that
raises the telescope's rear as the power ring is turned, auto-ranging 300-900 m; TC 23-14 2-3). The rifle is
semi-automatic only (the selector replaced by the selector shaft lock).
- **Why the M21 and not a plain M14:** the user asked for "an m14 with a scope"; the M14 the force put a telescope on
  in this period is the M21 (XM21 from 1969, type-classified M21 in 1975). A plain M14 with a hunting scope would be
  a look-alike, not a configuration anyone fielded.
- **Why the ART II:** both ART I (the 1969-71 Redfield 3-9x with the cam on its power ring, one thumbscrew) and ART II
  (a separate power ring and cam, two thumbscrews, a three-post reticle whose posts subtend 1 m at the range on the
  cam) were in service (TC 23-14 1989: "two types of ARTs found on the M21 system"). The ART II's reticle is the
  more legible in a game and the 1980s Army photographs show the two-screw mount. The ART I's reticle is in the data
  (`arms.rs`) as the alternative.
- **What the Marines of 1980 carried (flagged, not built):** the Corps' sniper rifle was the **M40A1** (a Remington
  700 action in a McMillan fibreglass stock, adopted 1977), carrying a Redfield 3-9x until the **Unertl 10x** fixed
  telescope with the mil-dot reticle replaced it from about 1980; the M40 (1966) before it also carried the Redfield
  3-9x Accu-Range. The Marine rifleman's weapon was the M16A1; the M14 was gone from the Corps' rifle squads by 1970
  and survived in it only in odd roles (line-throwing, drill, ships). **So in a 1980 Marine squad this M21 is an Army
  rifle**: right for an Army sniper team, a joint operation or an Army-equipped side; the Marine sniper's own weapon
  is the M40A1, which the same scripts can make (part 7).

## 1. Sources (all stored or listed in `docs/ngc1980/reference/m14/SOURCES.md`, with their covers' statements)
TM 9-1005-223-10 (1972), TM 9-1005-223-20 (1972), TM 9-1005-223-12P (1968), FM 23-8 (1965): no restrictive statement,
the ordinary distribution blocks of their time. TC 23-14 (1989): "Approved for public release; distribution is
unlimited". FM 23-10 app. B (1994; extract without its cover: noted). Photographs: the Armémuseum's M14 (public
domain; traced), the Army's 1980s M21 photographs (public domain), the Springfield Armory NHS receiver photograph
(public domain), a dated March 1971 photograph of two XM21s (public domain).

## 2. Dimensions and optics (weapon frame: metres; the constants are `native/tools/arms/common.py` and the trace)

| Item | Value | Source |
|---|---|---|
| Length with flash suppressor | 44.3 in = 1.1252 m | TM 9-1005-223-10 1-6a (FM 23-8: 44 1/4 in) |
| Barrel | 22 in = 0.559 m (breech face at 506 mm from the butt plate, muzzle at 1065 inside the suppressor) | TM -10 1-6a |
| Mass with equipment | 9.1 lb = 4.13 kg (rifle); M21 with ART II and mount ~5.1 kg (est.: the mount and telescope ~1.0 kg) | TM -10; est. |
| Magazine | 20 rounds | TM -10 |
| Rate | 750 rpm automatic on an M14 with selector; the M21: semi-automatic | TM -10; FM 23-10 B-1 |
| Rear sight | one click = 1 MOA (0.7 cm at 25 m); National Match aperture 0.052 in | FM 23-8 para 4; TM -12P (NM) |
| Sight radius | 666 mm as built (front blade at 1043, aperture at 377: both from the trace) | trace; the M14's 26.75 in (679 mm) is not in the manuals read (-1.9 %) |
| Trigger | 4.5-4.75 lb | FM 23-10 B-1d |
| Butt height / drop | 128 mm; comb 37 mm, heel 37 mm below the bore line | trace |
| Telescope magnification | 3-9x, variable | TC 23-14 2-3a |
| Clicks | 0.5 MOA | TC 23-14 2-3b(3) |
| Ranging | 300-900 m on the cam; zero at 300 m | TC 23-14 2-3d, 2-3e |
| ART II reticle | crosshair; three posts (two horizontal, one bottom) each subtending 1 m at the range on the cam; two dots on the horizontal line 30 in each side of the vertical | FM 23-10 B-8a(4), TC 23-14 fig. 2-17 |
| ART I reticle | crosshair; stadia 15 in above and below the horizontal, 30 in left and right of the vertical | FM 23-10 B-8a(4), TC 23-14 fig. 2-16 |
| Focal plane | second (the reticle does not grow with the power: the ranging works by matching the target to a fixed reticle while the power changes; a first-plane reticle would subtend the same at every power and could not range) | follows from 2-3d |
| Range from power | the stadia match 1 m (or 30 in) at the range R when the power is R / 100 m: 3x = 300 m, 9x = 900 m (linear) | follows from the reticle and the cam's span |
| Objective | 40 mm (est.) | the period's commercial 3-9x40 (SOURCES "not found") |
| Field of view | 34 ft / 13 ft at 100 yd at 3x / 9x = 6.49 deg / 2.48 deg true (est.) | as above |
| Eye relief | 3.3 in = 84 mm (est.) | as above |
| Exit pupil | 13.3 mm at 3x, 4.4 mm at 9x | objective / power |
| Coating | magnesium fluoride ("for maximum light transmission") | TC 23-14 2-3b(2) |
| Telescope length | 322 mm eyepiece to objective; tube 1 in; objective bell 48 mm across (est.) | the 1980s M21 side photograph, +-10 mm |
| Telescope axis | 64 mm above the bore (est.: clears the rear sight's ears by 6 mm, as the 1980s photographs show) | est. |

## 3. The fit (the side view against the photograph's trace)
`native/tools/arms/trace.py` traces the Armémuseum M14's left side (dark metal or warm wood on the grey card, the
card's grey shadow left out; the bore axis fitted to the barrel; scaled by 44.3 in) into `trace.json` (stations every
5 mm, top and bottom) and a 1 mm mask; `rifle.py` builds the stock's loft from those stations (smoothed over 30 mm)
and places every feature at its traced station; `fit.py` compares the model's orthographic mask (the telescope,
mount, sling and magazine hidden: the photographed rifle has none) with the trace.
- **IoU 0.943, median edge gap 1.0 mm, max 19 mm at the butt's toe (s = 5 mm: the photograph's shaded butt-plate
  edge).** The skill's 0.97 is set for aircraft; for a rifle the edge is long against the area: a uniform 1 mm edge
  offset alone costs 3.4 % IoU on this outline (the trace against itself dilated by 1 px: 0.966), so 0.943 is a mean
  edge error of ~1.7 mm, inside the photograph's own edge (0.58 mm a pixel, soft edges).
- Residuals: the front sight's ears (s 1035: -10 mm: the photograph's ears are taller), the heel's step (s 320-325:
  +8 mm), the gas cylinder's front (s 940-945: the lug), the suppressor's mouth.
- Iterations: 0.894 (features at guessed stations, the mount in the mask) -> 0.938 (the rear sight at 377, the clip
  guide at 426, the front sight at 1043, all read off the trace; the mount separated) -> 0.943 (the bow, the gas
  cylinder's length, the suppressor and barrel radii from the trace, the butt plate flush).

## 4. The asset (`native/tools/arms/`, one command: `build.sh`, ~5 s; outputs `native/assets/arms/`)

Scripts (Blender 5.0.1 as a Python module, one process at a time under `nice -n 19`): `trace.py` (the photograph's
side outline -> `trace.json`), `textures.py` (walnut, parkerized steel, black anodized aluminium, OD web: colour,
normal and ORM maps by seeded numpy noise), `geom.py` (lofts of superellipse sections with arc-length UVs in metres,
lathes, bevelled boxes), `mats.py`, `rifle.py` (every part placed at its traced station; the moving parts as their
own objects with their pivots; the travel table and the sockets), `export.py` (levels, GLB, `arms.json`),
`glbread.mjs` (Node read-back), `render.py` / `compose.py` / `fit.py` / `evidence.sh` (the sheet and the fit).
**Two rebuilds give the same bytes** (`md5sum` of `m21.glb` compared).

**Read back (`readback.json`): `m21.glb` 3.22 MB** (Khronos glTF Blender I/O 5.0.21; textures PNG: the engine is built
without JPEG): 8 materials (`walnut`, `steel_parkerized`, `steel_bright`, `alu_anodized`, `glass_objective`,
`lens_ocular`, `web_od`, `marking`), 12 images (walnut 2048x512, steel 512, aluminium and web 256: colour, normal,
ORM each), one morph target (the sling's `taut`). Y up, metres, muzzle toward -Z, the bore axis x = y = 0, the butt
plate's rear at z = 0.

| Level | Nodes | Triangles (read back) | Budget and why | Meant for |
|---|---|---:|---|---|
| near | `m21` with `lod0_static` + 21 moving parts | **39,376** | 30-40k: the first-person weapon is the largest thing on the player's screen (20-35 % of a 1440p frame); 8 materials = 8 draws | first person, <= 5 m |
| middle | `m21_lod1` (one mesh, loose parts < 12 mm left out, decimated) | **4,499** | ~4.5k: another soldier's rifle at 5-40 m covers < 2 % of the frame | 5-40 m |
| far | `m21_lod2` (parts < 22 mm left out) | **1,050** | ~1k: a few dozen pixels; at 700 (and parts < 40 mm out) the telescope floated free of the rifle, its rings and mount gone (sheet 05, first take) | 40-250 m |

Near by part: static 27,208 (stock, receiver, barrel, gas system, sights, trigger guard, swivels, markings), mount
5,084 (too many for what it shows: its lofts are dense; a later pass can halve it), scope body 2,456, power ring
1,388 (24 knurl ribs), magazine 480, bolt 296, op rod 276, sling 320, the rest < 260 each.

**Moving parts and their travel** (`arms.json` `parts`: node, kind, axis and pivot in the weapon's frame, range,
unit, the source): bolt and operating rod (back 98 mm, est. the channel's length), trigger (9 deg), safety (0 fire ..
14 deg safe, pushed back into the guard, TM -10 2-2), magazine release (10 deg), magazine (seated .. 120 mm down;
the M14's rocks in front first: the program adds the turn), selector (the M21's shaft lock: travel 0; an M14 with a
selector turns it 180 deg, TM -10 2-2a), rear aperture (8 mm, one click 1 MOA = 0.198 mm on the 679 mm radius),
rear sight elevation and windage knobs, the sling (`taut` morph), the telescope (turned about the front ring by the
zero and the cam: 0 .. 0.70 deg), the power ring and the cam (150 deg for 3x .. 9x, est.), the elevation and windage
dials (0.5 MOA a click), the lens caps (flip-up, 105 deg).

**Sockets** (`arms.json` `sockets`, weapon frame): `grip_r` (the right palm on the pistol grip with the grip's
direction), `trigger`, `support_l` (under the fore-end ahead of the magazine), `butt` (the butt plate's centre,
-101 mm below the bore), `cheek` (the comb's left top edge, 200 mm ahead of the butt), **`eye_scope` (on the
telescope's axis 64 mm above the bore, 84 mm behind the eyepiece: 224 mm ahead of the butt plate)**, `eye_irons` (on
the iron sights' line 29 mm above the bore, 90 mm behind the aperture; the line passes under the telescope:
clearance 11 mm under the objective bell), `muzzle`, `ejection` (up and right), `mag_well`, the sling's swivels,
the telescope's axis points, the front and rear sights.

## 4b. The fault-finding sheet (`native/tools/arms/evidence.sh`; `docs/ngc1980/evidence/native-arms/`, 11 MB)

Cycles on the CPU (4 threads, 14-24 samples, denoised, `nice -n 19`), a physical sky with the sun 40 deg up.

| File | What it shows | What is wrong in it |
|---|---|---|
| `01-turnaround.png` | right side, front-left three-quarter, left side, from above, from behind the left shoulder (caps open) | the walnut reads a shade too red and its grain as even stripes (a real stock's figure is less regular); the open flip-up caps stand off their bells with no hinge between (no hinge geometry); the handguard's vent slots are flat dark bars; the sling reads thin and pale |
| `02-close.png` | the receiver's heel and its four lines of markings (the telescope hidden), the telescope and the ART II mount, the muzzle and front sight, the butt plate, the magazine from below | markings are a flat dark fill, not stamped (no depth); the mount's machined faces carry no tool marks or edge wear; the flash suppressor shows one long slot a side where the M14's has shorter ones and a cut front; the front sight's ears are plain boxes; the butt plate's trap is a raised slab, not a hinged door; the magazine is a ribbed box without its follower or the cartridge seen at the lips |
| `03-moving-parts.png` | each part at rest and at the other end: the bolt and operating rod (the handle back 98 mm), trigger and safety, the magazine out with the release pressed, the rear aperture raised 8 mm, the caps opened with the power ring and cam at 9x and the elevation dial turned, the sling slack and taut | the bolt itself hides under the rails and clip guide: only the handle shows its travel; the safety's travel is too small to see at this framing; the power ring's turn cannot be seen (no index marks or numbers on the ring); the sling's taut form is nearly the slack one at this distance |
| `04-levels-at-distance-1080p.png` | near at 0.8 m, middle at 15 m, far at 100 m in a 1080p 70 deg frame; below, the middle and far enlarged | at 15 and 100 m the rifle is a few pixels: the levels cannot be judged from this frame (05 shows what each is); the enlargements are soft from the crop |
| `05-levels-close.png` | the three levels side by side at 1.6 m | the middle level is close to the near one at this size; the far level's telescope is a faceted tube, its front sight a spike, the sling a flat plate (as meant at 40-250 m). Its first take (700 triangles, parts < 40 mm dropped) had the telescope floating above the receiver: fixed |
| `06-fit-overlay.png` | the side fit (red the photograph only, blue the model only, dark both) | see part 3: the front sight's ears, the heel's step, the gas cylinder's front lug |
| `07-photo-1980s-vs-render.png` | the Army's 1980s M21 photographs beside renders from the same side and three-quarter | the photograph's telescope sits a little higher over the receiver and its power ring is further back; the photograph's stock is darker and flatter in colour than ours; the render's framing is smaller |
| `08-from-the-eye.png` | from the eye at the telescope's eye relief (the cap flipped forward, the glass dark: Blender does not draw the program's picture), and on the iron sights' line under the telescope | the eyepiece's rim is a plain lathe (no rubber ring, no dioptre scale); the iron sights' line passes 11 mm under the objective bell: usable, as on the real mount, but the bell fills the upper half of that view |

## 5. The telescope's picture in the program (`native/app/ngc-app/src/scope.rs`, `scope.wgsl`; marked lines in main.rs)

**How it is made.** A second camera (`ScopeCam`, order -1) at the objective on the telescope's axis renders the
world at the telescope's true field (6.49 deg at 3x .. 2.48 deg at 9x, `Telescope::fov_at`) into a square
`Rgba16Float` image (512 px at 1080p: the lens's apparent 22 deg on a 60 deg view x 1.25, rounded to 64), **only
while an eye is at the telescope** (within 25 cm behind the eyepiece, 3 cm of the axis, looking along it). It
renders at the main camera's fixed exposure (ev100 13) with no tone mapping, grade, bloom, ambient occlusion,
contact shadows or temporal anti-aliasing of its own, so its pixels are the same linear light as the main view's;
the eyepiece glass (`lens_ocular`) draws them with `LensMaterial` and the main camera's auto exposure, grade, bloom
and tone mapping treat lens and world as one picture. The lens shader turns each pixel's view ray into the
telescope's frame (apparent tangents): the picture is looked up by direction (an image at infinity does not swim as
the eye moves), the ART II reticle is drawn in the second focal plane (fixed in the eye), the field stop has a soft
edge, the rim darkens and gets a slight blur and lateral colour, and the **eye box** is the overlap of the eye's
3 mm pupil with the exit pupil where each direction's rays cross the exit pupil's plane (the same model as
`Telescope::eye_box`): off the axis the picture dims evenly and goes black from one side; too near or too far the
black closes in from the field's edge. Outside the lens the main view goes on at its own 60 deg; the engine's depth
of field (focused at 300 m, a 3 mm pupil) blurs the telescope's body at a few centimetres while the lens, kept out
of the depth prepass, stays sharp. Between the two views every query of the main camera filters `crate::MainCam`.

**The test scene** `--scope-test open|village|war` (`native/tools/arms/scope-runs.sh`): the M21 on a rest on HOME
ISLAND (open: by the first pad; village: poppath's village camera; war: the pad with `--war 4`), targets (an olive
E-type silhouette on a white 1.2 x 1.7 m board with a 1 m black bar) at 100 m (5 m left), 300 m and 600 m (3 m right)
on the clearest bearing; the camera at `eye_scope` steps through the script and saves a picture at the end of each
step, and the frame times of each step.

**What the second view costs** (`scope-<place>.txt`; medians of 150 frames per step, 1080p, the RTX 5080 / Ryzen
9950X3D, the program's own frame clock; "down" = the same place with the eye 0.4 m back and the telescope's camera
off):

| Place (run, build) | down | up (eye at the telescope; 3x .. 9x, every eye position) | the second view | half-side image | far plane 2 km | sun's shadows off: down / up |
|---|---:|---:|---:|---:|---:|---:|
| open, HOME ISLAND's pad (run 2, dca49163+) | 6.12 ms | 7.43-7.84 | **+1.3-1.7 ms** | 7.62 | 7.50 | 5.06 / 5.35 (**+0.29**) |
| open (run 3, 67354ea7+) | 6.08 | 7.50-8.02 | +1.4-1.9 | 7.62 | 7.78 | 5.36 / 5.64 (+0.28) |
| village (run 2, 67354ea7+) | 6.49 | 7.80-8.21 | +1.3-1.7 | 8.02 | 8.07 | 5.35 / 5.74 (+0.39) |
| the war, `--war 4`, at the village (run 2, 8be0a808+) | 6.74 | 8.29-8.85 | +1.6-2.1 | 8.68 | 8.57 | 6.06 / 6.13 (+0.07) |
| village, 4 m stand (run 3, 81810b11+) | 6.42 | 7.91-8.21 | +1.5-1.8 | 7.73 | 7.90 | 5.70 / 6.17 (+0.47) |
| the war, 4 m stand (run 3, 81810b11+) | 6.64 | 7.96-8.89 | +1.3-2.2 | 8.00 | 8.05 | 5.80 / 6.14 (+0.34) |

(Medians of 150 frames a step (210 for "down"). The open run 3 at the 4 m stand, 8.8-9.0 up against 6.77 down, was
taken while a Blender render of ours ran in WSL: left out. The first war run stood at the pad under a parked craft
of the war's: kept in `program/`, not in the table.)

**Read:** the image's size and the far plane do not matter; **the sun's shadow cascades rendered a second time for
the telescope's view are ~1.2-1.5 of its 1.3-2.1 ms** (with shadows off in both views the second view costs
0.07-0.47 ms). The
engine renders a directional light's cascades per view and has no way to share them or to give one view fewer. So
**the frame's 6.67 ms budget is not kept with the telescope up**: the base is 6.1-6.7 ms already, the telescope adds
1.3-2.1 ms. What would bring it inside (Improvements): cascades fitted to the telescope's narrow frustum only (two
cascades from 50 m to 2 km instead of four from the eye), or the scope view reusing the main view's cascades
(its frustum lies inside the main view's at the ranges that matter), both changes inside the engine's shadow
code; or drawing the scope's view without shadows and taking their darkness from the main view's shadow map in the
lens shader (cheap; not done). The view's own cost without shadows (0.3 ms) is in budget.

**The program's pictures** (`docs/ngc1980/evidence/native-arms/program/`; 1080p, the user's PC; the frame tables
beside them):

| File | What it shows | What is wrong in it |
|---|---|---|
| `09-scope-open-lens-states.png` | the lens at HOME ISLAND's pad from a 4 m stand, ten states: on the axis 3x; 9x; 3 mm off the axis at 9x (dimmed evenly); 8 mm off at 3x (black: the exit pupil's edge); 30 mm too close and 40 mm too far at 9x (the black closes in to a small bright disc); the cam at 300 m and at 600 m (6x, the line laid on the 600 m board: the picture moves to it); 40 ms after the shot (the kick has thrown the picture); after the shot | **the 300 m board is not seen**: on this bearing a tree stands in the line at about 300 m (the bearing search knows the ground, not the trees; the log puts the line on the board to 0.2 mrad); the picture is **softer than a 3-9x telescope's** (not run down: part "not verified"); the stand-in sky is a little paler than the world's; the 100 m board shows at the field's left edge at 3x as it should |
| `10-scope-open-full-frames.png` | the whole frame: 3x, 9x, 40 ms after the shot, and the telescope down (the eye 0.4 m back: the 100 m board and the stand) | the stand is a plain brown block; the open rear cap sits above the eyepiece as a flat disc with no hinge; the telescope's body is out of focus as meant, the picture in the lens is not |
| `11-scope-village-and-war-lens.png` | the lens at the village (3x, 9x) and in the war at the village (3x, 9x), 4 m stand | trees fill the line on that bearing: the boards are not in the picture; the same softness |
| (first runs, not kept) | the first five runs found, in order: the engine's sky serves one camera (a validation error with two: the scope camera lost its sky); the main camera's 0.3 m near plane cut the telescope away; the closed lens caps; the tube's own end disc in front of the lens; the lens in the opaque pass blurred by the depth of field; grass and a rise hiding the 300 m board | fixed, each in its commit |

## 6. The rifle as data for the new soldier (`ngc-soldier` `src/arms.rs`, marked block in `gun.rs`; tests `tests/arms.rs`)

- **`m21_definition()`**: the M21 in the weapons data's own JSON shape (`ngc-infantry` weapons.data.json), so that the
  crate's `Profile` and the old crate's public calls read it unchanged: the round is the M60's **M80 ball**
  (`ngc_infantry::ballistics::round("M80")`: 9.53 g at 853 m/s, G7 0.200); `weapons::recoil_impulse` gives **11.85 N s**
  (M16A1: 5.84); mass 5.13 kg with the telescope (9.1 lb + 1.0 kg est.); 20 rounds; safe / semi (the M21 has no
  automatic: the 750 rpm action is shorter than the finger, `SEMI_MIN` 0.09 s governs); reloads 2.6 s empty, 4.4 s
  part-full (the M16A1's keys + 0.2 s for the M14 magazine's rock-in, est.); rise 0.06 (est.: the stock's drop and the
  heavier rifle near cancel, so the kick is the round's larger impulse); the iron sights 29 mm above the bore,
  100-1100 m by 100 (TM -10 2-2e); times to the sights 0.42 s irons (linear) and 0.55 s the telescope (slow, est.).
- **`gun.rs` (marked `arms1`)**: `Profile::of` asks `arms::profile` first; its former body is `Profile::from_definition`
  (unchanged), so any weapon this crate defines is read exactly as the data's are. `Soldier::new(.., "M21", ..)` works.
- **`Telescope` / `ART2`**: power 3-9; true field 6.49 / 2.48 deg (est. 34 / 13 ft at 100 yd); apparent field 19.3 /
  22.1 deg; exit pupil 13.3 / 4.4 mm; eye relief 84 mm (est.); 0.5 MOA clicks; zero 300 m; cam 300-900 m; second
  focal plane; `range_for_power` (100 m a power: 3x 300 m, 9x 900 m); the reticle's apparent subtensions (the 1 m
  stadia 10.0 mrad, the dots 7.62 mrad from the centre); **the cam from the M80's ballistics** (`bore_angle` =
  `ballistics::zero_angle` from the telescope's 64 mm): **600 m +3.70 mrad (12.7 MOA), 900 m +10.07 mrad (34.6 MOA)**
  over the 300 m zero, inside the asset's 0.70 deg of travel; **`eye_box`** (the same overlap model the shader uses).
- **Tests** (`cargo test -p ngc-soldier`: 24 tests, all green; clippy and fmt clean): the M21's profile; **the A3
  script with the M21 in his hands, the full state bit-identical at 60 / 144 / 360 fps** (the frame-rate check the
  others pass); semi-automatic taps at 4 Hz giving the same trace at the three rates, 6 shots in 1.5 s, the aim 26.5
  MOA up after the first shot before he pulls it down, the kick recovered to 10 % in 0.200 s; the telescope's numbers
  as documented; the eye box (on the axis: all lit; 4 mm off: lit at 3x, black at 9x; 2.5 mm off at 9x: dimmed
  evenly over the field; 30 mm too close at 9x: lit only to 0.068 of the field's 0.195: the black closes in).

## 7. For those who follow

**What SOLDIER.md's job 3 needs to put the M21 into the hands.**
1. Load `native/assets/arms/m21.glb` as scope.rs does (embedded, `WorldAssetRoot`, `GltfAssetLabel::Scene(0)`), parent
   the `m21` node to the soldier's `weapon_r` bone with the transform that puts `arms.json` `sockets.grip_r` on the
   skeleton's `weapon_grip` (point and the grip's direction), then solve the left hand to `support_l` and the
   shoulder to `butt` with the upper-body aim layer SOLDIER.md plans; the cheek to `cheek`.
2. In the sights: the camera's eye goes to `eye_irons` or `eye_scope` (the weapon frame; the telescope's eye box is
   about 12 mm across at 3x and 4 mm at 9x, so the aim layer must bring the eye within ~2 mm of the axis at 9x or the
   picture dims: that is the realism, and `Telescope::eye_box` says how much); `scope::Scope` + `set_lens` already
   switch the telescope's camera by the eye's place and feed the lens. `Profile::of("M21")` gives the weapon's
   handling; `ADS_SCOPE` (0.55 s, slow) when the telescope is used.
3. Drive the parts from `arms.json` `parts` (node, axis, pivot, range): the bolt and op rod from the weapon's cycle
   (`Gun` events: back on the shot, held back on an empty magazine: `holdOpen`), the trigger from the trigger input,
   the safety and the magazine from the reload's keys (`magRelease`, `magIn`), the power ring and cam from the
   player's power / range input (bind two keys: power up / down; in the auto-ranging mode the cam follows), the caps
   from a "caps" binding, the elevation and windage dials from their own (0.5 MOA a click: `Telescope::click`).
4. The muzzle (`sockets.muzzle`) for the flash and the round's start; the case from `ejection`.
5. The program's other cameras: every query of "the" camera now filters `crate::MainCam`; any new one must too.

**The M16A1 made the same way, and how long.** The scripts are general: `trace.py` takes any square side photograph
on a plain card (the Armémuseum has an M16A1 the same way, public domain) and any overall length; `rifle.py`'s
parts are functions of stations; the textures, export, read-back, fit and sheet run unchanged. The M16A1 needs its
own `rifle.py` part list (receiver halves, carrying handle with the rear sight, the triangular handguards, the
A1's forward assist, the 20-round magazine, the flash suppressor) from TM 9-1005-249-10: **about one agent-day**
(this job's asset took about half of one, the rest was the telescope and the program).

**What the arena's feed should say when an eye is at a telescope (ARENA.md F3).** A magnified view changes what can
be seen and how well a range can be judged, so the observation must carry it: `optic: {power, true_fov_rad,
eye_box (0..1: Telescope::eye_box at the eye's offset), range_estimate_m}` where the estimate's error follows the
reticle: with the ART's stadia a trained firer brackets a man to ~10 % of the range (FM 23-10's ranging by the
reticle), against ~25 % by eye alone; and the detection range of a target scales with the power (the eye's ~1 MOA
detail over the power, FM 23-10 B-8a(1): "1/4 MOA of detail can be seen with a 4-power scope"). An agent's view
and a person's must be the same rendered picture or the same numbers: give the agent the numbers, never a free
zoom.

**What a spotting scope, binoculars and a tank's sight could reuse.** All of `scope.rs` except the reticle: the
second camera at the objective with its true field, the lens material's eye box (an exit pupil and an eye relief),
the field stop, the rim, the grade by the main camera. Binoculars: two eyepieces and one camera (a 7x50's 7.1 deg
field, its 22 mm eye relief, its mil scale reticle in one barrel); the M49 observation telescope (20x, TC 23-14
2-7); a tank's sight: the same camera through a periscope's head (the camera at the head, the eyepiece in the
turret), its reticle a ballistic one from the gun's tables. `Telescope` generalises by its fields.

## Native departures

(The JS game has no M14, no telescope and no picture in a lens: everything here is new. What differs from the
program's own ways, and how to get the old behaviour back:)
- **Every query of "the" camera filters `crate::MainCam`** (`(With<Camera3d>, Without<scope::ScopeCam>)`) instead of
  `With<Camera3d>`: 38 `Single`s in 25 files, and `relief.rs`, `rt.rs`'s extract, `look.rs`'s auto exposure, the
  `query_filtered`s of `war.rs`, `fxtest.rs`, `testui.rs`. With one camera nothing changes; with the telescope's
  camera they keep finding the player's. (Without it a second `Camera3d` makes every `Single` skip its system: the
  war's units would freeze while an eye is at the telescope.)
- **The telescope's camera has no engine sky.** Bevy 0.19's atmosphere serves one camera (`write_atmosphere_buffer`
  takes `single()`); two crashed the first run with a validation error (bind group without bindings 31/32). The
  telescope's view has a sky colour, an ambient light from the sky (5000 cd/m2) and a distance haze (20 km) at the
  main camera's exposure in its place: the picture's sky and shadows are close to, not the same as, the world's
  around it. The main view keeps its atmosphere.
- **The lens is not in the depth prepass** (`enable_prepass` false): the depth of field reads the depth behind the
  glass, so the picture stays sharp while the telescope's body blurs; the price is that the temporal anti-aliasing has
  no motion vectors for the lens (a ghost when the rifle swings fast: not yet seen).
- **The depth of field while the eye is at the telescope** (`--scope-test` only): focused at 300 m with a 3 mm pupil.
- **The reticle's posts are drawn as TC 23-14's figure shows them** (thick, their tips at 0.45 / 0.52 of the field),
  not to a scale the manuals give; the ranging features (dots, the 1 m stadia) are to the manuals' subtensions.

## Improvements

**Done in this job** (against what the player had: a tube and a block held by an orange hand): a real rifle of one
dated configuration, built to a traced photograph and the manuals; its moving parts with their travel as data;
sockets for the hands, cheek and eye; three levels; a telescope whose picture is a second view of the world through
an optical model of its eyepiece (eye box, field stop, rim, second-plane ranging reticle) instead of a full-screen
overlay; the cam cut from the round's own ballistics; the weapon passing the controller's frame-rate check.

**Seen and not done** (a sentence each on what it would take):
- **The M21's match round M118** (173 gr, 2550 ft/s) is not in the ballistics data: the cam and the drop use the M80
  ball. A row in `ngc-infantry`'s rounds (another agent's crate) or a local `Round` in arms.rs; the cam table then
  changes by a few tenths of a mil at 900 m.
- **Edge wear and handling marks** on the parkerizing and the stock (bright edges, a worn comb, oil darkening at the
  wrist): a curvature bake in Blender (`bake` of pointiness into a mask) feeding the colour and roughness; half a day.
- **The mount is heavier than it shows** (5,084 triangles of lofts): fewer stations on the flat runs; an hour.
- **Telescope keys** in the program (power up / down, dials, caps, the auto-ranging lock): job 3 with the binding
  table; each its own binding, as the house rule asks.
- **The scope camera's sky**: when the engine's atmosphere serves several views (or with a copy of the main view's
  environment map as the scope camera's `EnvironmentMapLight`), give it the real sky and drop the stand-in colours.
- **Sharing the sun's shadow cascades** with the main view: the engine renders them per view; a custom cascade set
  fitted to both frusta would save most of the second view's shadow cost (part 5's table says how much there is).
- **Parallax**: the ART's image is parallax-free only at its focus; a target closer than ~150 m should show the
  reticle moving against it as the eye moves off the axis: a term in the shader (the image's apparent shift =
  eye offset x (1/range - 1/focus)), an hour, once the eye moves in play.
- **The sling's taut form** is a straightened copy of the slack one (with its twist); a proper hasty-sling and
  loop-sling pair of shapes from FM 23-10's figures with the support arm through it is part of job 3's poses.
- **The telescope's picture softness** (see "not verified"): first render a copy of the scope image in an 8-bit
  format to look at it alone; if the softness is in it, choose the trees' and the ground's levels for the scope view
  by the magnified distance (range / power) and bias the texture LOD by the power.
- **A clear range for the test**: a bearing search that also tests the trees (the nature crate's instances along
  the line), or a built range with cleared ground: so that the 300 and 600 m boards show in every place.

## What I did not verify

- **The telescope's field of view, eye relief, objective and exit pupil** are estimates (no manual found gives
  them); the reticle's thick posts follow TC 23-14's figure, not a measured reticle.
- **The ART I / ART II date split in 1980** (which telescope a given M21 carried that year): both were in service;
  the choice of the ART II is argued, not documented for a unit.
- **The top and front fits**: only the side view was traced and measured (IoU 0.943); the widths are estimates from
  the top photograph and the parts' figures, not traced.
- **The recoil's feel** (rise 0.06, the 26.5 MOA a shot stays) and the times to the sights are estimates; nobody has
  fired it in the program (the test scene's shot is a scripted kick).
- **Whether the scope's sky and light match the world's**: the stand-in sky colour, ambient, haze and the 0.75
  sunlight factor were set by eye from three runs' pictures, not measured against the main view.
- **The picture's softness at range**: the telescope's picture is softer than the eye expects at 3-9x; not run down
  (suspects: the far levels of trees and the ground's clutter chosen by the main camera's distance, then magnified;
  texture filtering at grazing angles). A direct dump of the telescope's image failed (the engine cannot save
  `Rgba16Float`: render a copy in `Rgba8UnormSrgb` to look at it).
- **VR**: the second camera and the lens were not tried with the OpenXR path.
- **Frame times on another machine** or at 1440p / 4K (the image's side follows the window's height: 1024 px at
  2160p, not measured).
- The Blender sheet's pictures are Cycles renders, not the program's; the program's pictures are only the test
  scene's.
