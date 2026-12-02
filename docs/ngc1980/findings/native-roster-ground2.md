# ngc/native-roster-ground2: the roster's second wave, ground and sea (brief `roster2.md`, job D)

### State (rewritten at every commit)
- All three units of job D are built and fitted; **no picture has been taken** (2026-11-23: the user was playing,
  /tmp/PICTURE-HOLD.txt; no game window, no win-run, cargo -j 2). Next: when the hold is gone, run
  `bash scratchpad/roster-ground2/shots.sh` in the background (kept in the worktree, not committed; its 19 shots are
  listed under "Pictures owed"), read each log, put the pictures and the BTR-60PB's photo side-by-side (DD-ST-85-01236)
  in evidence/native-roster-ground2/, fill a pictures table. Then the report.
- LVTP-7 second pass (commit 9f53c2e1): faceted hull, interior (`lvtp7interior.rs`), `seats()` unchanged,
  `crew_figures()`, `seat_exits()`; showcase `lvtp7-ramp`. LCM-8 (11a737ec): `lcm8stations.rs`; showcase `lcm8`, `lcm8-ramp`.
- BTR-60PB (135032fc research, ae675b10 model, 869df503 showcase + findings, 95ac3274 arches closed, then the visors test): reference/btr-60pb/SOURCES.md (covers
  read: USAREUR Pam 30-60-1 Vol IV 1973, PD); traces tools/blueprint/btr60/; `btr60model.rs`, generated `btr60trace.rs`;
  `tests/btr60.rs` (side IoU 0.9807 / 1.24 %, top 0.9979 / 0.22 %); showcase `btr60`, `btr60-open`. Goldens unchanged.
- Do not trip over: regenerate btr60trace.rs only through tools/blueprint/btr60 (prep.mjs, envtrace.mjs with the two
  configs, gen-rs.mjs; run node where puppeteer-core resolves: /home/jayjay/thrust-zarch/tools). The BRL pages of the
  LVTP-7: archive.org DTIC_ADA057756/page/n<N>.jpg (page N+1), read rotated 90 deg (tools/blueprint/lvtp7/img.mjs).

## The solid table read for the interior (ARBRL-TR-02083 Table B-I; BRL mm: x forward from the sprocket, y left, z up)
Model frame: x = -y/1000, y = z/1000, z = -x/1000 - 2.7.
| Solid | Type | Parameters (mm) | Remarks |
|---|---|---|---|
| 222 / 223 | RPP | x -5822.21..-5408.95, y 700.03..863.60, z 979.94..1016.00 / 1016.00..1041.40 | seat rear (left) / its cushion |
| 224 / 225 | RPP | x -5359.42..-1777.25 (225: -5384.82), y 700.03..863.60, z 951.23..990.60 / 990.60..1016.00 | left bench / cushion |
| 226-230 | RPP | x -5088.91..-5054.62, -4291.60..-4257.31, -3479.31..-3445.02, -2678.19..-2643.90, -1888.50..-1854.21; y 645.42..959.11, z 891.04..951.23 | braces (left) |
| 231, 232 | RPP | x -5792.49..-5767.09, -5516.90..-5491.50; y 861.57..959.11; z 979.94..1016.00 | hinges, rear seat |
| 233 / 234 | RPP | x -5822.21..-5514.87, y -863.60..-566.93, z 940.69..976.76 / 976.76..1002.16 | seat rear (right, empty) / cushion |
| 235, 253 | RPP | x -5881.65..-5856.25, -5527.57..-5502.17; y -959.11..-863.60; z 889.89..976.76 | hinges (right rear) |
| 236 / 237 | RPP | x -5359.42..-1777.25, y -863.60..-700.03, z 951.23..990.60 / 990.60..1016.00 | right bench / cushion |
| 238-242 | RPP | x -5187.72..-5162.32, -4378.09..-4352.69, -3587.51..-3562.11, -2787.41..-2762.01, -1977.78..-1952.38; y -959.11..-863.60; z 891.04..951.23 | braces (right) |
| 243 / 244 | RPP | x -5359.42..-3573.16, y ±167.64, z 982.73..1025.15 / 1025.15..1050.55 | centre bench, aft / cushion |
| 248 / 249 | RPP | x -3547.76..-1736.10, y ±167.64, same z | centre bench, forward / cushion |
| 245-247, 250-252 | RPP | x -5257.82..-5232.42, -4504.45..-4479.05, -3700.16..-3674.76, -3522.36..-3496.96, -2785.76..-2760.36, -1863.10..-1837.70; y ±104.90; z 571.50..982.73 | centre bench supports (the floor at z 571.50) |
| 147 / 148 | RPP | x -1452.12..-832.36, y ±148.08 / ±75.18, z 815.09..1257.31 / 1257.31..1313.95 | engine block |
| 149-154 | BOX | from x -1452.12 / -1450.60 / -1447.81, the two banks and heads tilted 34 deg out, to y ±360, z 1450 | engine block, heads, valve covers |
| 145 | RPP | x -1651.01..-1553.98, y -346.46..-202.69, z 1282.71..1503.69 | thermostat (the engine's rearmost solid) |
| 209-218 | RCC | to x -1600.97, y +381.0 .. -548.4 | radiator water hoses |
| 620 / 622 | ARB8 | x 333.76..683.77 / 610.11..990.26, y 474.47..660.40, z 1867.35..2153.67 / 2047.17..2371.10 | driver's control console, lower / upper part |
| 625 | RCC | (773.43, 429.26, 2073.92) + (0, 698.50, 0), r 25.40 | steering support bar |
| 626 | ARB8 | x 350.78..489.17, y 737.62..1116.33, z 2140.95..2253.75 | steering wheel |
| 660 / 661 | RPP | x -38.10..373.64 / -38.10..0, y 823.98..1023.88, z 1603.51..1630.94 / 1630.94..1943.62 | driver's seat supports |
| 662 / 663 | RPP | x 67.56..428.50 / 0..42.16, y 691.64..1156.21 / 729.74..1118.11, z 1630.94..1730.25 / 1757.69..2007.12 | driver's seat / back rest |
| 664-673 | | head ELL1 (123.44, 923.93, 2452.76); hips REC base z 1730.25; legs forward, feet at z 1352 | the driver |
| 592-595 | RPP | posts from z 1037.85 (592: x -936.25..-784.10, y 1415.04..1487.94, to z 1912.63) | troop commander's seat supports |
| 596 / 597 | RPP | x -1029.97..-977.90 / -963.17..-633.48, y 933.71..1316.99 / 904.50..1358.65, z 1629.42..1887.74 / 1504.19..1593.86 | troop commander's back rest / seat |
| 674-683 | | head (-896.62, 1125.22, 2316.36); hips base z 1593.86; feet at z 1445 | the troop commander |
| 644 | RPP | x -1550.17..-960.38, y -902.47..-759.46, z 1917.96..2356.11 | magazine (the .50's) |
| 645 / 646 | RPP | x -1564.65..-1310.14 / -1615.45..-1564.65, y -1303.79..-973.08 / -1286.77..-982.48, z 1799.09..1900.18 / 2026.17..2179.84 | vehicle commander's seat / back |
| 647-649 | | 649 RCC (-1330.97, -1498.61, 1461.27) + z 1053.09, r 28.58 | his seat supports (the basket floor at z 1461) |
| 657 | RPP | x -1199.39..-1038.36, y -1380.50..-1134.11, z 2831.10..3144.79 | sight (the region table: "periscope"): the first pass's unidentified stub on the turret's roof |
| 684-693 | | head (-1483.37, -1134.88, 2622.68); hips base z 1900.18 | the vehicle commander (gunner) |
| 624 | RCC | (-2336.81, 1469.65, 1066.80) + z 450.85, r 87.63 | fire extinguisher (stands on the left sponson's top: the ledge at z 1067) |
| 920-1100 | ARB6 / ARB8 | MIDDECK 1-8, FRUSIDE 1-38, FLUSIDE 1-38, HULLBOT 1-4, R/L R/M/F LSIDE, STERN, RSJET / LSJET ... | the hull plates (not transcribed: see Improvements) |

## LVTP-7, second pass

### The hull, faceted (`lvtp7model.rs`: `fv`, `sec_at`, `outer_poly`, `facet_loft`)
**Finding.** The first pass lofted the hull as superellipse sections: one smooth surface where the vehicle is welded
aluminium plates meeting at sharp lines. **Evidence.** Figs. 6, 7 and 9 draw the plates' edges (the hatched bow
section); the solid table builds the hull from ARB6 / ARB8 plates (solids ~920-1100: MIDDECK 1-8, FRUSIDE 1-38,
FLUSIDE 1-38, HULLBOT, the side and stern plates). **Action.** Each station is a polygon: the flat roof; over the bow
section the sloped upper side plate from the roof's edge down and out to the knuckle; the vertical side over the
track; the sponson's flat underside. Lofted one strip per polygon edge (every corner a crease, normals smooth along
the length: the BRL's triangle fans show the bow plates are ruled surfaces, not flat facets). The lines read from the
drawings at the trace's calibration:
| Line | Points (z m: value m) | Source |
|---|---|---|
| The roof's half width over the bow section | -4.41: 0.85 (the bow plate's top corners), -3.95: 0.92, -1.81: 0.93 | fig. 7 (rows 265-275 right, 745-760 left) |
| The knuckle (the sloped plate's lower edge) | -4.41: 1.68, -3.95: 1.60, -2.82: 1.435, -1.73: 1.34 | fig. 6 (the hatched plate's lower edge) |
| The sloped plate's aft end | a diagonal from the side at z -1.81 to the roof's edge at -0.46; between them the section blends to the full-width roof | fig. 7 |
| Aft of z -0.46 | the roof out to the sides, a 0.05 m chamfer at the edge | figs. 7, 8 |
The trough between the tracks is open-topped now (its top was a lid inside the troop compartment); the stern's ramp
volume (the trace's envelope aft of z 3.22 inside x ±1.06 is the ramp itself) is open, closed by the ramp.

**Fit before / after** (`cargo test -p ngc-models-ground --test lvtp7 -- --nocapture`):
| View | IoU before | IoU after | Max gap before | Max gap after | Worst after |
|---|---|---|---|---|---|
| Side (fig. 6) | 0.9797 | 0.9792 | 0.35 m (4.4 %) at z 3.33 | 0.366 m (4.6 %) at z 3.48 | 3.48 l (the stern's foot under the ramp: the first pass filled it with the hull's block behind the ramp), -1.51 u (the sight's edge column), 2.99 / 2.70 l (the belt round the idler) |
| Top (fig. 7) | 0.9901 | 0.9900 | 0.064 m (0.80 %) | 0.070 m (0.88 %) at z 3.55 | 3.55, -3.15, -2.89 |
| Front (fig. 8) | 0.9796 | 0.9767 | 0.13 m (1.6 %) | 0.130 m (1.63 %) at y 2.86 | 2.86 (the turret's raised front), 0.07 / 0.44 (the drawing's right track 8 cm in) |
The front view's IoU fell 0.003 with the roof's edge: the superellipse's rounding filled the drawing's corners a
little more than the 0.05 m chamfer does. All three stay over 0.97.

### The interior (`lvtp7interior.rs`), as built against the report
| Part | Built from | Model (m) |
|---|---|---|
| Troop compartment floor | 245-252 (the centre bench's posts stand on z_BRL 571.50) | y 0.5715, between the walls over the tracks, z -3.70 .. 3.22 (rising over the lower bow plate ahead of z -3.47) |
| Walls over the tracks | 226-242 (braces and hinges end at \|y_BRL\| 959.11) | x ±0.959, from the floor to the sponsons' tops |
| Sponsons' tops (the ledges) | 624 (the fire extinguisher stands at z_BRL 1066.80 on the left one) | y 1.067 out to the side walls |
| Side walls, sloped plates, roof | the outer hull 45 mm in (aluminium armour 1.25-1.75 in) | the faceted section inset |
| Left bench, cushion | 224 / 225 | x -0.864 .. -0.700, y 0.951 .. 1.016, z -0.923 .. 2.659 (2.685 the cushion) |
| Right bench, cushion | 236 / 237 | x 0.700 .. 0.864, same |
| Rear seats | 222 / 223 (left, the ninth man's: cushion to 1.041), 233 / 234 (right, empty) | z 2.709 .. 3.122 |
| Braces, hinges | 226-232, 235, 238-242, 253 | exact |
| Centre bench (two parts), cushions, six posts | 243 / 244, 248 / 249, 245-247, 250-252 | x ±0.168, cushion top 1.0505, z -0.964 .. 0.848 and 0.873 .. 2.659 |
| Driver's station | 660-663 (seat top 1.730, back rest to 2.007), 620 / 622 console, 625 bar, 626 wheel (0.38 m, tilted back 52 deg) | seat x -1.156 .. -0.692, z -3.128 .. -2.768 |
| Driver's platform | estimated from his figure (feet at z_BRL 1352) | y 1.30, z -3.70 .. -2.50 |
| Troop commander's station | 592-597 (seat top 1.594 on posts from the ledge), footrest estimated (his feet at 1.445) | seat x -1.359 .. -0.904, z -2.067 .. -1.737 |
| Vehicle commander's (gunner's) station | 645-649 (seat top 1.900, back to 2.180, post from 1.461), 644 magazine: in the turret basket, turning with the turret | seat x 0.973 .. 1.304, z -1.390 .. -1.135 |
| Turret basket floor | estimated: the seat post's foot (649, z_BRL 1461.27), r 0.50 | y 1.461 |
| Turret's inside | a lining under the dome (the cupola's inside: the commander's head is in it) | |
| Engine compartment | estimated walls clearing the engine (145-161, rearmost the thermostat at z -1.049), the radiator hoses (209-218, out to x +0.55), the driver's console (x -0.474) and the magazine (x +0.759); an access panel on its aft wall | x -0.46 .. 0.62, z (-3.70) -2.95 .. -1.00, floor to roof |
| Fuel cell | estimated from figs. 10 and 11 (along the left wall behind the left bench) | x -1.61 .. -1.00, y 1.067 .. 1.80, z -0.20 .. 2.62 |
| Fire extinguisher | 624 | (-1.470, 1.067 .. 1.518, -0.363) |
| Ramp's inner face | the ramp's plates (first pass) faced with the compartment's paint, two ribs and a top stiffener (estimated: the report models the ramp as plates); the troop door's inner face and handle | |
| The stern's opening | the inner skin ends at z 3.22; the lintel at y 2.25, jambs at x ±1.06 out to where the hull narrows round the ramp; walls beside it hide the water-jet units (fig. 11) | |
| Roof openings | under the cupolas (the driver's, the troop commander's: r 0.30, a collar up into the cupola's inner wall r 0.28) and the turret ring (r 0.50) | |
| Cargo hatch | the roof open under the two leaves (z -0.32 .. 2.72, x ±0.84), its coaming | |
Paint: the compartment semi-gloss white (US vehicle interiors of the period: not checked on a dated LVTP-7 photo),
cushions olive-drab vinyl, the floor's non-skid dark grey.

**Seats** (`seats()` unchanged). Every published troop seat has its bench's cushion under the hips (to 3 cm) and every
crew seat its station under the eye (`tests/lvtp7.rs` `interior_from_every_seat`, which also looks forward and up from
every eye: open space, then an inner face seen from its front). **Finding: the report does have crew figures** (the
first pass said it had none): solids 664-673 (the driver), 674-683 ("TRP CMDR"), 684-693 (the vehicle commander).
Against them the published crew seats (estimated from the hatches) are: the driver's hips 0.16 m under his seat's
cushion (published hip y 1.57, eye 2.37; the report's hips 1.730, head centre 2.453), the troop commander's eye 0.10 m
higher (2.42 against the head's 2.316), the gunner's eye 0.21 m ahead of the report's head (z -1.431 against -1.217).
They are not moved (the program's seat agent uses them); `crew_figures()` publishes the report's figures beside them
for a later refit. The turret's "stub" of the first pass is the commander's sight (solid 657; the region table calls
it the periscope).

## The Marines' boat from ship to beach: the LCM-8 (job D item 2)

### The subject as pinned, and why
**LCM-8 Mod 1 (steel, 74 ft), the ported model `ngc-models-naval` `lcm8.rs`** (the JS's `units/armor/lcm8.js`, pinned
by the look-armor pass to TM 55-1905-217-34 fig. 1-1: 73 ft 7 in x 21 ft, two 12V-71). **What is missing for the
LCM-8 is its use, not a model**: the craft is built (hull, well deck, bow ramp with its wires, pilothouse, the
coxswain and two deckhands as figures, its deck function `lcm_deck`) and stays exactly as ported; the program does not
show it (tanks.rs: "the LCM-8 is not in the program"), no one has a place in it, nothing drives it.
**Not a new model, because no candidate has open drawings**: searched 2026-11-17 for the LCVP Mk 7 (the Navy's 36 ft
GRP personnel boat of 1966-69, 36 troops or 3.5 t: the brief's first choice): no NAVSEA manual, no NAVSHIPS drawing on
archive.org, DTIC or Wikimedia Commons; the drawings found are of the WWII Higgins LCVP (East Carolina University's
digital collection: 36 ft LCVP Mk 3 sheets, licence unstated) and a 1942 construction manual (a different boat); the
Mk 7's figures exist only on subscription pages (Military Periscope: cargo deck 17 ft 2 in x 7 ft 5 in, ramp 6 ft 6 in).
The rubber raiding craft of 1980 (the IBS, Inflatable Boat Small, 7 men; the F470 CRRC came in the later 1980s):
manufacturers' sheets and a 2018 Marine Corps CRRC sheet (15 ft 5 in x 6 ft 3 in), no dimensioned drawing of the 1980
boat. The LCM-8's own Army manuals on archive.org (TM 55-1905-217-34 and the two repair-parts lists,
micro_IA41152603_0203 / 0204, micro_IA41152639_0646) give the oblique figure and exploded views, no general
arrangement: the LCM-8 still has no three-view fit (recorded in reference/lcm8/SOURCES.md by the look-armor pass).

### What was built (`ngc-models-naval` `lcm8stations.rs`, native, no JS source)
`stations()`: `Station { kind: Coxswain | Deckhand | Troop, feet, eye, facing, source }` in lcm8.rs's frame (x
starboard, y up from the waterline, z aft): the coxswain where the ported figure stands (his head out of the
pilothouse's roof hatch at y 4.47, the wheel ahead of him), the two deckhands on the gunwale walkways where the ported
figures stand, and **a rifle squad of 13** (three fire teams of four in ranks 1.0 m across and 0.9 m fore and aft from
1.5 m behind the ramp's hinge, the squad leader behind) standing on the well deck facing the ramp. `well_room()`: the
well's 58.5 m2 holds 48 men at the squad's spacing (a platoon). The test pins every place on the ported model's own
deck (`lcm_deck`), the squad inside the well's walls, the coxswain's eye over the pilothouse roof. In the program:
`--show lcm8` (ramp up) and `--show lcm8-ramp` (ramp down, lcm8.rs `RAMP_DOWN`) on the water 70 m off the ALBATROSS.

### What a drive model needs (figures in the ported model; sources as lcm8.js cites them)
`lcm8.rs` `dims`: length 22.43 m, beam 6.42 m, draft 1.5 m, speed 4.6 m/s loaded (9 kn) and 6.2 m/s light (12 kn);
the ramp's angles (up 1.42 rad, down -0.42 rad) and its length 3.7 m. Two 12V-71 diesels on two screws (Navy fact
file), steered by the coxswain's wheel; the ramp lowered by a winch (the deckhands). A drive job takes the PBR's and
the LVTP-7's water figures as the pattern (findings native-roster-ground.md).

## LVTP-7: triangles and the configuration table
Triangles: near 92,016 (first pass 81,926: the faceted hull, the open trough, the interior's 13,168 and the turret's
lining; the ~150 instanced track links a side still dominate), far (from 250 m) 1,416 (unchanged: the far level keeps
the superellipse loft, its few hundred triangles cannot show the facets).

Outside (the first pass's 22 rows): the hull row is now "done (faceted, figs. 6-7)"; the turret's stub is identified
(the commander's sight, solid 657): **17 of 22 done (77 %), 2 partial** (rub strips / tow eyes, the vehicle number);
still todo: mooring cleats and pintle, antennas, individual periscope heads, stowage and fillers; track shoes are the
kit's (see Improvements).
Interior (new, 14 rows): inner skin and floor, ledges and walls over the tracks, the three benches with braces and
hinges, the two rear seats, the driver's station (seat, back, supports, console, wheel), the troop commander's (seat,
back, posts), the vehicle commander's in the basket (seat, back, supports, magazine), the fire extinguisher, the
ramp's and the door's inner faces, the stern's opening, the roof openings and collars, the cargo hatch's coaming:
**done 11 from solids or the outer hull; partial 3 estimated** (the engine compartment's walls, the fuel cell, the
driver's platform and the basket's floor). Not modelled: the transmission and final drives' housings inside the
bow (behind the bulkhead), the water-jet units (behind the stern walls), the radios, the periscopes' inner heads,
the interior lights, stowage: **11 of 14 (79 %), 3 partial**.

## The opposing wheeled carrier: the BTR-60PB (job D item 3)

### The subject as pinned, and why
**BTR-60PB, Soviet Army motor rifle units and Soviet Naval Infantry, 1980**: the BTR-60PA's roofed hull with the
BRDM-2's conical turret (14.5 mm KPVT, coaxial 7.62 mm PKT), first seen 1965. USAREUR Pam 30-60-1 (1973) calls the
BTR-60P series "the standard armored personnel carrier of the Soviet Naval Infantry" (the Marines' opposite number);
FM 100-2-3 (1991) dates the BTR-70's arrival from 1978, so in 1980 the PB is still the commonest wheeled carrier on the
other side. The brief asked for it "only if the first two are fitted and seen": the first two are fitted, **not seen**
(the pictures are owed: below); it was built on the launch message's instruction.

**Sources** (`docs/ngc1980/reference/btr-60pb/SOURCES.md`, every cover read and its statement written there):
USAREUR Pamphlet 30-60-1 Vol. IV (HQ US Army Europe, 1 March 1973; unclassified, no distribution statement, no
export-control warning: a US government work, public domain): p. 91 (the data table), p. 92 (the BTR-60PA cutaway with
the stations), pp. 102-103 (the BTR-60PB's flank and top, drawn by Thomas Forbus, 1971); two DoD stills of 14 Nov 1984
(DD-ST-85-01236 side, -01237 front left: PD). Read: FM 100-2-3 (1991, "approved for public release; distribution is
unlimited"). Measured only for a cross-check: an undated CC0 museum photograph (Overloon). No front view exists in
either manual.

### Calibration and the dimension table
The flank is calibrated on its running gear: the four hub centres (circle fits) against the table's wheelbase give
346.21 px/m with residuals under 0.2 px; at that scale the tyre's drawn diameter is 1.112 m (13.00x18: 1.118 m). The
top view is drawn at the same scale along z to 1 % (343.2 px/m: bow and stern on the flank's) and 3.6 % too wide; it is
scaled across to the table's width (358.6 px/m). Traces: `tools/blueprint/btr60/` (prep.mjs deskews 0.426 deg, mirrors
the bow to the left and blanks the signature; envtrace.mjs as the LVTP-7's; gen-rs.mjs writes `btr60trace.rs`).
| Dimension | Table (p. 91) | Drawing (traced) | Model | Source of the model's figure |
|---|---|---|---|---|
| Length | 7.560 m | 7.007 m (bow tip to stern) | 7.057 m (the water-jet cover 5 cm proud) | the drawing (the photographs, measured by a projective fit to the axles, give about 6.4-6.6 m: the table's figure is not borne out by either; recorded, not used) |
| Width | 2.825 m | 2.93 m at the flank's scale | 2.830 m | the table (the top view scaled across) |
| Height over the turret | 2.310 m | 2.638 m | 2.321 m (the sight's head 7 cm more) | **the table**: the drawn cone stands 0.52 m over the roof, the DoD photograph shows about 0.37 m and the Overloon one 0.28-0.32 m (2.28 m overall) |
| Roof | (BTR-60PA, same hull: 2.055 m "w/o MG") | 2.04-2.13 m | as drawn | the drawing |
| Wheelbase | 1.350 + 1.525 + 1.350 m | (the calibration) | exact | the table |
| Track | 2.370 m | - | exact | the table |
| Tyres | 13.00x18 | 1.112 m across | r 0.556, w 0.33 m | the drawing / the tyre size |
| Ground clearance | 0.475 m | belly 0.52-0.55 m | the drawn belly | the drawing (7 cm over the table: recorded) |
| Ledge along the knuckle | - | top 1.338, foot 1.281 m; 0.148 m wide | as drawn | flank rows 786 / 806, top view |
| Chine | - | 0.720 m (flank row 1000) | half width 1.00 m (estimated: inside the tyres) | flank / estimated |
| Turret | - | top view circles r 0.69 / 0.40, centre z -0.63 | as drawn, top at 2.31 | top view + table |
| KPVT axis of bore | 2.130 m | - | 2.13 m | the table |

### The fit (the native instrument, `cargo test -p ngc-models-ground --test btr60 -- --nocapture`)
| View | Stations | IoU | Max gap | Worst stations |
|---|---|---|---|---|
| Side (p. 102) | 581 | **0.9807** | 0.087 m (1.24 %) at z 0.21 lower | 0.21 l (the belly between the 2nd and 3rd wheels: the drawing's lowest line there is the tyre's edge), -3.06 l (the tow hook), -3.32 l (the breakwater), 1.31 l, 0.76 u (the troop hatch's hinges) |
| Top (p. 103) | 1195 | **0.9979** | 0.015 m (0.22 %) at z 3.27 upper | 3.27 (the stern's last column), -2.45, -3.39, -3.04 (the bow's sides, 1 cm) |
Columns left out of the side fit: the drawn turret (z -1.50 .. 0.20: built to the table, above), and those masked in
the trace (the bow's handrail and the stowed bar over the glacis, the searchlight, the guns, the antenna: z -2.93 ..
-1.14; the stowage hoops on the engine deck: 2.63 .. 3.16). Between z -2.95 and the roof's front corner (flank px 580,
-2.255 / 2.049) the glacis' top edge is a straight line read off the drawing under those parts. **No front view**: the
section's lower half (chine 1.00 m, belly 0.85 m) is estimated (`bt::CHINE_HW`, `bt::BELLY_HW`). Overlays:
`evidence/native-roster-ground2/fit-btr60-side.png`, `fit-btr60-top.png` (model blue, drawing red, both purple).
**Photo side-by-side: owed** (`btr60-photo-match` in the picture script, against DD-ST-85-01236).

### What was built (`ngc-models-ground` `btr60model.rs`, native, no JS source; `tests/btr60.rs`)
The hull as plates through `lvtp7model::facet_loft` (a polygon section per station: roof, upper plates leaning in 31
deg, the ledge, the lower plates, chines, belly; 160 stations), the windows cut in the upper glacis with dark panes and
the visor covers hinged over them, the crew's two hatches and the troops' two cut in the roof with their lids hinged,
the turret's ring cut and its cone on a ring plate, the wheel arches cut in the lower plates with their shells and inner
walls, eight wheels (the kit's `mil` rim, cross-country tread) with hub reduction gears, the front four on steer pivots.
Animated (`Btr60Look`): steer, roll, turret azimuth, gun elevation (clamped to the table's -5 .. +30), the four hatches,
the visors. Interior: an inner skin to the engine bulkhead (z 1.586), the floor, the turret's lining, the crew's three
seats, two troop benches. Paint: Soviet protective green per vertex with mud and dust; the tactical number "245" on both
upper plates. Triangles: **near 45,682, far (from 250 m) 572**.

**Configuration table (outside, 30 rows): 20 done, 4 partial, 6 todo (67 % done).** Done: hull plates, glacis,
breakwater, windows and visor covers, crew hatches, troop hatches, turret and ring, firing ports (6), side hatches,
handrails, steps over the arches, wheel arches, steering, engine-deck grille, silencers, water-jet cover, headlights (4),
searchlight, antenna, tow hooks, tactical number. Partial: the mantlet (a block), the turret's sight (position
estimated), the wheels (the kit's rim; no tyre-pressure valves), the stern plate's details. Todo: the stowage hoops on
the engine deck, the stowed bar and the bow's handrail, the commander's and driver's side vision slits (cutaway item
19), the tyre-pressure system's valves and lines (item 13), the infra-red driving lights, the suspension arms and shock
absorbers under the hull (items 9, 11). **Interior (12 rows): 4 done, 4 partial, 4 todo**: done the inner skin, floor,
engine bulkhead, turret lining; partial (estimated) the driver's, commander's and gunner's seats and the troop benches;
todo the driver's controls and instruments, the radios, the periscopes, the engines (behind the bulkhead).

**Seats as data** (`btr60model::seats()`, the LVTP-7's `Seat` / `SeatKind`; `exit_points()` in the same order): the
driver (left front) and the commander (right front), eyes 0.35 m behind the windows at y 1.80 (cutaway items 14, 17;
estimated); the gunner under the turret's sight (estimated); **8 troops** on two transverse benches at z 0.42 and 1.12
facing forward (FM 100-2-3: "up to eight passengers"; the 1973 table says 14 passengers with a crew of 2: the 1980
layout is not documented in either: estimated). Ways out: the crew's hatches (the gunner by the left one: the BRDM-2
turret has no hatch), the troop hatch over each bench. The test puts a cushion under every hip, the eye under the roof,
open space ahead of every eye.

### What a drive model needs (p. 91 unless said)
Combat weight 10.3 t; 8x8, the front four wheels steer; two GAZ-49B six-cylinder petrol engines of 90 hp (one driving
each side's wheels); 80 km/h on the road, 10 km/h swimming (one water jet, steered by a rudder in the jet's port and by
the front wheels: FM 100-2-3); range 500 km, 290 l, 58 l/100 km; trench 2.0 m, step 0.4 m, slope 30 deg, tilt 25 deg;
13.00x18 tyres with central pressure regulation; clearance 0.475 m; armour 14 mm at most (FM 100-2-3: proof against
small arms only, vulnerable to HE fragments and the .50); KPVT 500 rounds, +30 / -5 deg, 360 deg; PKT 2000 rounds.

## Pictures owed (not taken: the user was playing; /tmp/PICTURE-HOLD.txt held every picture run)
The script **`scratchpad/roster-ground2/shots.sh` has not run** (it is kept in the worktree, not committed: the same
commands are listed here): it waits while the hold file exists, then takes one picture a line through win-run.sh (NGC_DEST=NGC-1980-native-roster4, --show-yaw 55.62) and checks each log. LVTP-7 second
pass: lvtp7-faceted-front-left, lvtp7-ramp-rear-left, lvtp7-ramp-straight-in, lvtp7-seat-driver, lvtp7-seat-trpcmdr,
lvtp7-seat-gunner, lvtp7-seat-troop-left. LCM-8: lcm8-side-left, lcm8-ramp-front. BTR-60PB: btr60-side-left,
btr60-front-right, btr60-rear-left, btr60-top, btr60-photo-match, btr60-open-front-left, btr60-open-troop-hatch,
btr60-seat-driver, btr60-seat-gunner, btr60-seat-troop. Each line is `--show <unit> --free --cam x,y,z,tx,ty,tz` (the
units on the pad at (-1500, 9.00, 1530), yaw 90: model (x, y, z) -> world (-1500 + z, 9 + y, 1530 - x)); the cameras are
in the script. The fit overlays (no window needed) are in `evidence/native-roster-ground2/` (fit-btr60-side, -top; fit-lvtp7-pass2-side, -top, -front).

## Native departures
- The LVTP-7's hull is faceted (polygon sections) where the first pass lofted superellipses: no JS model; the first
  pass's surface is in its commit (lvtp7model.rs at 35659ffc) for comparison.
- The LVTP-7 has an interior; the open ramp shows a compartment; the cupolas and the ring open into the hull.
- The LCM-8's places (`lcm8stations.rs`) and its showcase rows: the JS has the figures but no places as data.
- The BTR-60PB is a native unit (no JS model); its turret is built to the data table's height, not to its drawing
  (the cone 0.21 m tall where the drawing has 0.52 m: `bt::TURRET_TOP`; set it to 2.638 for the drawing's); the top
  view is scaled across to the table's width. Showcase rows `btr60`, `btr60-open`.

## Public items
- `ngc_models_ground::lvtp7model`: `fv` (the facets' lines), new `Lvtp7` fields `interior`, `basket`; the rest as the
  first pass (seats unchanged).
- `ngc_models_ground::lvtp7interior` (new): `iv`, `bx`, `CrewFigure`, `crew_figures()`, `SeatExit`, `seat_exits()`,
  `exit_point()`, `Interior`.
- `ngc_models_naval::lcm8stations` (new): `LcmPlace`, `Station`, `stations()`, `well_room()`, `EYE`, `RANK_X`,
  `RANK_Z0`, `RANK_DZ`.
- `ngc_models_ground::btr60model` (new): `bt`, `Btr60Look`, `Btr60`, `build_btr60`, `Sec`, `section`, `seats`,
  `exit_points`, `traced_extents`, `BOW`, `STERN`, `ARCH_R`, `TROOP_BENCH_Z`, `TROOP_BENCH_HW`, `TROOP_HIP_Y`, `TROOP_X`;
  `ngc_models_ground::btr60trace` (generated: `SIDE`, `TOP`, `SOURCE`, `FRAME`, `CALIBRATION`).
- In the program: `showcase::UNITS` rows `lvtp7-ramp`, `lcm8`, `lcm8-ramp`, `btr60`, `btr60-open` (job D block).

## Not verified
- The facets' lines are read off the CALCOMP plots at about 1-2 cm; the exact plates are in the solid table (ARB6 /
  ARB8, not transcribed). The stern's foot under the ramp (z 3.45-3.56, y 1.49-1.9): the drawing's envelope reaches
  lower than the ramp's plate: the ramp's side frame or its hinge region is not identified.
- The interior's estimated parts (engine compartment walls, fuel cell, driver's platform, turret basket floor and
  radius), the interior's paint colour, the ramp's stiffeners.
- The published crew seats against the report's crew figures (above): left as they are by the brief.
- The LCM-8: no general-arrangement drawing (no fit); the squad's ranks are a layout, not a document's.
- Nothing of the BTR-60PB has been seen in the program (pictures owed). (A gap over the fourth wheel's arch, seen in
  the first fit overlay, is closed and pinned: `the_arches_are_closed`.) The lower
  hull's section (chine and belly widths), the visor covers' hinge, the interior's layout and the troop count (8 or
  14), the turret's height (table against drawing and photographs), the length (table 7.56 m against the drawing's
  7.01 m), the paint colour and the number are estimates or choices recorded above.

## Improvements
- Done: the BTR-60PB built to the US Army's 1973 drawings (hull as plates, arches, the table's running gear and turret
  height, hatches, windows, ports, an interior, seats and ways out), its side and top fit pinned by tests;
  the LVTP-7's hull built as plates; a troop compartment a man can sit in and look out of, every bench and
  station placed by the Army's solid table; the open ramp shows the compartment; the turret's sight identified; the
  report's crew figures found and published beside the seats; the ways out of each seat; the LCM-8 given places for its
  crew and a squad, and put on show.
- To do (what it would take):
  - **Refit the three crew seats to the report's figures** (`crew_figures()`): a coordinated change with the program's
    seat agent (`ngc/native-appunits1`), who must move his cameras with them.
  - **Transcribe the hull's ARB plates** (solids ~920-1100, pages n99-n110, about 12 pages of 6-vertex rows): the
    exact facets, replacing the lines read off the plots.
  - **The LVT7's own track shoes**: the BRL models the track as slabs; the shoe's shape needs the LVT7 maintenance
    manual's track figure (TM 09674A series, not public) or a dated close photograph; the kit's M113 link is kept.
  - **Interior lights and the troop compartment's dome lamps** (the program has no interior lighting for vehicles: a
    renderer job), the radios and the periscopes' inner heads (solid table pages n72-n73 hold the hatches' parts).
  - **The LCM-8's three-view fit** when a general arrangement is found (TM 55-1905-217-12, the operator's manual, is not
    on archive.org), and a drive model for it (figures above).
  - **The LCVP Mk 7** if its NAVSEA manual or drawings surface (the right boat for a platoon from an LPD).
  - **The BTR-60PB's front view**: no front drawing is public; a square-on dated photograph measured (or the Soviet
    technical description's general view, measured only) would fix the lower hull's section, now estimated.
  - **The turret's height** settled by a square-on dated photograph measured against the tyres (the table, the drawing
    and two photographs disagree: 2.31 / 2.64 / 2.28-2.47 m).
  - **The BTR-60PB's remaining rows**: the hoops and the stowed bar, the vision slits, the tyre-pressure system, the
    infra-red lights, the suspension under the hull, the driver's controls and instruments, the radios.
  - **The BTR-60PB in the war**: the opposing force's men in vehicles (a war / AI job: the seats and ways out are
    published), a drive model from the figures above (the LVTP-7's and the PBR's water figures as the pattern), its
    damage and the 14.5 mm's ballistics.
