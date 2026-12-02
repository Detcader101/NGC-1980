# The Blackbird's interior, finished (ngc/native-sr71cockpit1)

### State (rewritten at every commit)
- Done and committed: goal 1 audit (bffd4390); goals 2-6 (this commit): SOURCES.md re-sourced (manual release NOT
  verified), `sr71pittrace.rs` (tables measured on photographs), `sr71pit.rs` (`build_sr71_pit`, `Sr71Pit::update`,
  `draw_canvas`, `graft`; 6 tests + the table printer), showcase rows `sr71` / `sr71-port` (marked block).
- Checks at this commit: fmt clean; clippy -p ngc-models-air --all-targets and -p ngc-app (x86_64-pc-windows-gnu)
  clean; cargo test -p ngc-models-air all 36 binaries green; node tools/golden/all.mjs models/ 77/77, native/golden
  untouched.
- Owed: the picture batch `scratchpad/sr71cockpit1/shots.sh` (uncommitted; text below) has NOT run (picture hold).
- Next for a successor: run the batch, compare with p10 / p11, fix clipping; draw the port's 27 faces natively;
  hit boxes (Improvements).
- Trap: photographs live in native/tools/blueprint/src/sr71cockpit/ (gitignored; p1-p14 as SOURCES.md names them).

## Audit of every cockpit (goal 1: "check all this")

Read from the code of `native/crates/ngc-models-air` (each cockpit's build module and the module that draws and updates
it), not from names. Every row is an item the code builds; what the real panel has and the code does not name is
counted under (d) where it can be counted from the code, and described otherwise.

**Categories.**
- **(a)** built geometry with a live state: a lever, switch, handle or control that moves with the simulation or the
  player (no cockpit in the game has an instrument whose needle is geometry; every live instrument is a drawn face).
- **(b)** a flat disc or plate with a live drawn face (a canvas redrawn from the simulation: dial, tape, display, lamp).
  The column "depth" says whether it sits behind a built bezel, recessed, under a glass (the Huey's), or flat with a
  ring or none.
- **(c)** a flat still picture: **(c-img)** a picture file loaded from `game/img/` (only the Blackbird has these), or
  **(c-drawn)** still art drawn by our own code (placards, painted knobs, labelled boxes standing in for panels).
- **(d)** absent.
- **(s)** built geometry that is static: a blank bezel, a knob that does not turn, a handle that does not move.

### Summary

| Cockpit (module) | (a) live built | (b) live flat face | depth of the (b) faces | (c-img) picture files | (c-drawn) still art standing in for controls | (s) static built | (d) absent |
|---|---|---|---|---|---|---|---|
| **SR-71A** (`sr71cockpit.rs`, `sr71draw.rs`) | 5 (9 %) | 39 (68 %) | torus ring on round dials, no recess, no glass; plates none | **7 whole panels** (fwd side L/R, fwd consoles L/R, aft panel, aft consoles L/R): every instrument, switch and placard on them is a picture (12 % of rows; their items cannot be counted from code) | 0 | 6 (11 %) | the centre panel's placards; any caution / annunciator panel; the RSO's instruments other than the viewsight, the display and the OBC panel |
| **F-14A** (`tomcatcockpit.rs`, `tomcatdraw.rs`, `tomcatupdate.rs`) | 56 (37 %) | 68 (45 %) | flat ring on dials (flush, the panel face has holes cut), box bezel on the four CRTs | 0 | **the RIO's two side consoles: 23 panels drawn as labelled boxes with painted knobs and 5 still readout windows**; 4 painted controls on the pilot's consoles (VEC/PCD, ACL, CABIN TEMP, OXYGEN) | 26 (17 %) | the pilot's console panels other than the built switches (drawn as placards only) |
| **F/A-18A** (`jetcockpit.rs`, `jetdraw.rs`, `jetupdate.rs`) | 17 (31 %) | 23 (43 %) | none: the bezels are painted squares on the panel art | 0 | 0 (consoles carry placards only) | 14 (26 %) | almost every console panel (7 toggles and the crank stand for both consoles) |
| **UH-1H** (`hueycockpit.rs`, `uh1panels.rs`, `hueydraw.rs`) | 31 (18 %) | 39 (23 %) | **yes: lathe bezel, face recessed 12 mm, glass** on all 28 gauges; ring on the APR-39 scope; plates flat | 0 | **the radio stack: 18 radio panels drawn flat** (frequency windows live) | 27 + 73 breakers (instanced) (59 %) | the radios' own knobs and switches (10 knobs placed by a formula, not traced) |
| **AH-1T** (`ah1tmodel.rs`) | 0 | 0 | - | 0 | 0 | 13 gunner panel items (10 blank bezels with blank faces, 3 black slabs), 2 sticks, the pilot's sight | **every instrument of the pilot's panel** (a bare slab); every console, collective, pedal and throttle of both seats |
| **CH-53D** (`ch53dmodel.rs`) | 0 | 0 | - | 0 | 0 | panel slab, glare shield, centre console box, 2 sticks, 2 seats | **every instrument, switch, console, collective and pedal** (outlines only; "the NATOPS's cockpit figures were not found open") |

Shares are of the rows the code builds (the AH-1T and CH-53D have no instrument rows to share out).

**Plainly:**
- **The Blackbird's fault (flat pictures where instruments should be)** is in the SR-71 only in its exact form: seven
  picture files cut from a flight manual's figures, standing in for both forward side panels, all four consoles and the
  whole aft instrument panel. The user is right.
- **The same fault in drawn form** (flat still art standing in for panels of controls, drawn by our own code, no
  picture file): the **F-14A RIO's side consoles** (23 panels, fig. 1-4's key diagram as labelled boxes with painted
  knobs) and the **UH-1H's radio stack** (18 radios drawn flat; 10 knobs placed by a formula). Smaller: 4 painted
  controls on the F-14A pilot's consoles.
- **Lacking depth only** (live faces, but flat): the **F-14A** (flush discs with a flat ring) and the **F/A-18A**
  (displays with painted bezels) and the SR-71's centre panel (discs with a torus ring, no recess, no glass).
- **The one cockpit with instruments as instruments** (bezel, recessed face, glass, live needle on the face): the
  **UH-1H**. Even there, no needle is geometry: it is drawn on the face's canvas.
- **Not cockpits yet**: the **AH-1T** and the **CH-53D** have outline slabs and blank bezels; they are absent rather
  than pictured.

**Sources under the same cloud as the SR-71's** (the reference audit of 2026-11-17, in each `reference/<type>/SOURCES.md`):
the F/A-18A's panel layout (`PanelFo1`, from NATOPS A1-F18AC-NFM-000: distribution statement C) and the AH-1T's gunner
panel (`GUNNER_PANEL`, from NAVAIR 01-H1AAB-1: "distribution is limited to U.S. Government agencies") are traced from
limited manuals and are listed there as to be re-sourced. The UH-1H's (TM 55-1520-210-10) is public; the F-14A's
(NAVAIR 01-F14A-1, 1972) is recorded as declassified with no distribution statement noted.

### SR-71A (the exact port), item by item

Pilot's centre panel (`ITEMS`, 42 traced items; the atlas redrawn at 12 Hz by `sr71draw.rs`):

| Item(s) | Count | Category | Notes |
|---|---|---|---|
| spike L/R, bypass L/R, CIP, temp, CIT, ASI, AoA, standby ADI, ADI, clock, altimeter, IVSI, rpm L/R, EGT L/R, nozzle L/R, fuel flow L/R, oil L/R, hyd L/R, hyd A/B, HSI, accelerometer, pitch trim, yaw trim | 29 round | (b), torus ring | a disc 0.9 of the traced diameter, face cut from one atlas |
| TDI, nav map | 2 plates | (b), no bezel | |
| roll trim (`trimR`) | 1 | (s): a blank face in a ring | JS defect carried (the L/R regex strips its R; no dial drawn) |
| L / R UNSTART, MASTER CAUTION, KEAS lamps | 4 | (b) | colour live, legend fixed |
| drag chute handle | 1 | (s) | a yellow box |
| restart L/R, spike, bypass switches | 4 | (s) | cylinder stubs, no lever, no hit box |
| placards | 0 | (d) | none drawn |

| Panel / control | Category |
|---|---|
| forward side panels L, R (`fwdSideL`, `fwdSideR`) | (c-img) whole panel |
| forward consoles L, R (`fwdConsoleL`, `fwdConsoleR`) | (c-img) whole panel on a grey box |
| aft instrument panel (`aftPanel`) | (c-img) whole panel, with the viewsight (b, hood built) and the RSO display (b) on it |
| aft consoles L, R (`aftConsoleL`, `aftConsoleR`) | (c-img) whole panel; the NOSE OBC panel (b) lies on the right one |
| throttles L/R, stick, pedals L/R | (a), 5 |
| glare shield (3 boxes), seats, D-rings, tubs, bulkhead, periscope | built, static (not counted as items) |

### F-14A, by station

| Station | (a) | (b) | (c-drawn) | (s) |
|---|---|---|---|---|
| Pilot main panel and its two angled side panels | gear, hook, master arm, WPN, 5 HUD modes, HSD mode | 17 dials, 6 tapes / plates, VDI, HSD, 7 lamps + caution panel | placards (flat lettering on the panel art) | jettison button |
| Glare shield | | HUD, fire L/R, AoA indexer (3) | | |
| Pilot consoles | throttles 2, flaps, dump, SAS P/R/Y, autopilot 2, gen L/R, crank, lights, canopy, park brake, sweep switch | | placards; VEC/PCD, ACL switches and CABIN TEMP, OXYGEN knobs painted | guard, AIR SOURCE box, detents |
| Pilot left wall | emergency sweep lever and guard | | | |
| Stick, pedals | 3 | | | |
| RIO panel (TID, DDD, knee panels, armament, ECM) | 19 toggles, 6 buttons | 6 dials, 3 readouts, TID, DDD, 16 lamps, caution repeat, CHAFF / FLARE window | placards | 15 knobs, canopy jettison handle, hand control unit, others (21) |
| RIO side consoles | command eject selector | | **23 panels as labelled boxes with painted knobs and 5 still readout windows** | 1 lever |

### F/A-18A

| Station | (a) | (b) | (s) | (d) |
|---|---|---|---|---|
| Main panel | gear, hook, master arm, EMER JETT | DDI L/R, HI, UFC, EFD, standby, caution, gear lights, RWR, threat, advisory (11, painted bezels); hook lamp | 13 DDI / HI page buttons (static boxes with hit boxes) | the DDIs' own push buttons (20 each on the real ones), every other panel item |
| Glare shield | | HUD, AoA (3), lock, shoot, fire L/R, MC, APU fire | | |
| Consoles | flaps, FCS, battery, APU, lights, canopy, park brake, crank (8) | APU ready | | the console panels themselves (placards only) |
| Stick, throttles, pedals | 5 | | ejection handle | |

### UH-1H

| Station | (a) | (b) | (c-drawn) | (s) |
|---|---|---|---|---|
| Instrument panel (fig. 2-4, traced) | fire push button, APR-39 PWR / DSCRM | 28 gauges (bezel, recess, glass), 4 lamps, APR-39 scope and 2 lamps (a third hidden), M130 counters, magnetic compass | 6 decals in their traced places, APR-39 legend | 2 APR-39 knobs |
| Pedestal face A (caution, ENGINE, MISC) | 10 toggles | caution panel | placards | CHIP DET knob |
| Pedestal face B (radio stack) | logistics radio button | frequency windows | **18 radio panels drawn flat** | 10 knobs at formula places (none on the left half: the JS `%` keeps the sign) |
| Overhead console (fig. 2-5 sheet 3, traced) | 11 toggles (3 live, 8 set in their position) | | placards | 7 rotaries, 6 rheostats, the generator guard |
| DC breaker panel | | | breaker legends | 73 breakers (one instanced draw) |
| Cyclics, collectives, pedals (both seats) | 6 | | | |

## The sources (goal 2)
Written into `docs/ngc1980/reference/sr71/SOURCES.md` (its new top section). In short:
- **The SR-71A-1 manual's release: not verified.** No releasing authority's statement lifting the export-control
  warning and the limited distribution statement was found (archive.org and sr-71.org say "declassified"; a
  facsimile publisher says some pages "were never declassified"; af.mil refuses automated requests; DTIC and NASA had
  nothing). The manual stays unused; the decision is the orchestrator's with the user.
- **Photographs**: the National Museum of the USAF's Cockpit360 set (61-7976; public domain on Commons): the
  instrument panel square-on (**p11, the master**), the forward view, the left and right sides. Alan Wilson's front
  and rear cockpits of 61-7975 (CC BY-SA 2.0), Bill Abbott's (CC BY-SA 2.0), Jonathan Cutrer's (CC BY 2.0), Triddle's
  ("copyrighted free use"), kitmasterbloke's (CC BY 2.0), NASA EC94-42883-1 (PD). Measured, credited, not committed or
  shipped (they sit in `native/tools/blueprint/src/sr71cockpit/`, gitignored).
- **Scale**: 2165 px/m on p11, from three kinds of standard case that agree: 3 ATI (3.25 in) 175-180 px, 2 ATI (2.0 in)
  105-110 px, the 5 in attitude director 270 px.
- **Not settled by any open photograph**: the RSO's sensor panels (removed or blanked on every museum airframe), the
  RSO's console layout beyond the lighting panel, the legends of most console panels (oblique views), the windows above
  the EGT dials (taped over on 61-7976), the screen behind the stick (legend unread).

## Configuration tables (goal 2c), measured from the photographs
Generated from `sr71pittrace.rs` by `cargo test -p ngc-models-air --lib print_config -- --ignored --nocapture`
(so the table and the code cannot differ). Nothing here comes from `panel-pilot.json`, `consoles.json` or
`game/img/sr71/`. Panel frame: metres from the attitude director's centre, x right, y up.

### The pilot's instrument panel (p11; 83 built rows + 6 placard-only titles)

| id | legend as read | centre on p11 (px) | case (px) | panel frame (m) | status |
|---|---|---|---|---|---|
| `sby` | standby attitude (CLI-MB / DI-VE) | 942, 92 | 200 | 0.001, 0.135 | (b) the port's live face, recessed behind bezel and glass |
| `aoa` | ANGLE OF ATTACK | 760, 142 | 96 x 125 | -0.083, 0.112 | (b) the port's live face, recessed behind bezel and glass |
| `lampMC` | CAUTION (master caution: legend partly read) | 1110, 145 | 75 x 28 | 0.079, 0.111 | built, live |
| `swAirRefuel` | AIR REFUEL / OFF | 683, 232 | - | -0.119, 0.071 | (a) built, lever live |
| `lampNWS` | NWS | 652, 305 | 30 x 30 | -0.133, 0.037 | built, live |
| `lampKEAS` | KEAS | 700, 300 | 40 x 34 | -0.111, 0.039 | built, live |
| `lampRefuel` | AIR RFL PUSH TO RESET: READY / DISC | 750, 300 | 40 x 40 | -0.088, 0.039 | built, live |
| `clock` | clock | 1160, 272 | 130 | 0.102, 0.052 | (b) the port's live face, recessed behind bezel and glass |
| `asi` | MACH / KNOTS IAS | 690, 432 | 180 | -0.115, -0.022 | (b) the port's live face, recessed behind bezel and glass |
| `cit` | COMP INLET TEMP deg C | 515, 457 | 120 | -0.196, -0.033 | (b) the port's live face, recessed behind bezel and glass |
| `adi` | attitude director (CLIMB / DIVE) | 940, 385 | 270 x 300 | 0.000, -0.000 | (b) the port's live face, recessed behind bezel and glass |
| `alt` | ALT | 1185, 437 | 180 | 0.113, -0.024 | (b) the port's live face, recessed behind bezel and glass |
| `rpmL` | RPM x100, left | 1335, 462 | 108 | 0.182, -0.036 | (b) the port's live face, recessed behind bezel and glass |
| `rpmR` | RPM x100, right | 1445, 462 | 108 | 0.233, -0.036 | (b) the port's live face, recessed behind bezel and glass |
| `chute` | DRAG CHUTE: PULL TO DEPLOY, JETTISON - PUSH | 380, 515 | 160 x 34 | -0.259, -0.060 | (a) built, live |
| `lampRsoEj` | RSO EJECTED | 510, 580 | 95 x 42 | -0.199, -0.090 | built, dark (no simulation value) |
| `swRsoBailout` | RSO BAILOUT: GO / OFF / ALERT | 440, 681 | - | -0.231, -0.137 | built, lever in its normal position |
| `cip` | CIP PSIA | 540, 682 | 115 | -0.185, -0.137 | (b) the port's live face, recessed behind bezel and glass |
| `tdi` | EAS-KNOTS / ALTITUDE-FT / MACH counters | 700, 642 | 150 x 178 | -0.111, -0.119 | (b) the port's live face, recessed behind bezel and glass |
| `hsi` | horizontal situation (MILES, COURSE) | 940, 662 | 270 x 215 | 0.000, -0.128 | (b) the port's live face, recessed behind bezel and glass |
| `lampMarker` | MARKER BEACON | 1085, 545 | 22 | 0.067, -0.074 | built, dark (no simulation value) |
| `ivsi` | IVSI VERTICAL SPEED | 1175, 645 | 180 | 0.109, -0.120 | (b) the port's live face, recessed behind bezel and glass |
| `lampUnstL` | window above the left EGT (legend taped over): L UNSTART here, unverified | 1300, 555 | 70 x 55 | 0.166, -0.079 | built, live |
| `lampUnstR` | window above the right EGT (legend taped over): R UNSTART here, unverified | 1450, 552 | 70 x 55 | 0.236, -0.077 | built, live |
| `egtL` | EGT deg C, left | 1330, 645 | 108 | 0.180, -0.120 | (b) the port's live face, recessed behind bezel and glass |
| `egtR` | EGT deg C, right | 1440, 645 | 108 | 0.231, -0.120 | (b) the port's live face, recessed behind bezel and glass |
| `swPusher` | PUSHER/SHAKER / OFF / SHAKER ONLY (APW) | 375, 784 | - | -0.261, -0.184 | built, lever in its normal position |
| `spike` | SPIKE INCHES AFT (L and R needles) | 465, 800 | 108 | -0.219, -0.192 | (a) geometry needle, live |
| `byp` | FWD BYPASS DOOR % OPEN (L and R needles) | 590, 800 | 108 | -0.162, -0.192 | (a) geometry needle, live |
| `acc` | ACCELERATION G UNITS | 710, 800 | 108 | -0.106, -0.192 | (b) the port's live face, recessed behind bezel and glass |
| `knobHdg` | HEADING SET | 838, 762 | 40 | -0.047, -0.174 | built (static) |
| `knobCrs` | COURSE SET | 1035, 760 | 40 | 0.044, -0.173 | built (static) |
| `map` | screen under the HSI, behind the stick (legend unread): the port's nav map here | 905, 890 | 205 x 225 | -0.016, -0.233 | (b) the port's live face, recessed behind bezel and glass |
| `rotMode` | DISPLAY MODE SEL: ANS / INS / TACAN / ADF / ILS / APPROACH | 1120, 795 | 60 | 0.083, -0.189 | built, pointer at a fixed position |
| `btnTacan` | TACAN | 1225, 775 | 34 x 30 | 0.132, -0.180 | built (static) |
| `lampDerichL` | FUEL DERICH, left | 1270, 712 | 24 | 0.152, -0.151 | built, dark (no simulation value) |
| `lampDerichR` | FUEL DERICH, right | 1490, 712 | 24 | 0.254, -0.151 | built, dark (no simulation value) |
| `nozL` | nozzle PERCENT OPEN x10, left | 1315, 772 | 105 | 0.173, -0.179 | (b) the port's live face, recessed behind bezel and glass |
| `nozR` | nozzle PERCENT OPEN x10, right | 1430, 772 | 105 | 0.226, -0.179 | (b) the port's live face, recessed behind bezel and glass |
| `swBrgSel` | BEARING SELECT TAC/ADF / NORMAL | 1108, 905 | - | 0.078, -0.240 | built, lever in its normal position |
| `hydLR` | HYD PRESS SPIKE PSI x1000 | 1195, 885 | 105 | 0.118, -0.231 | (b) the port's live face, recessed behind bezel and glass |
| `ffL` | FUEL FLOW PPH x1000, left | 1315, 885 | 105 | 0.173, -0.231 | (b) the port's live face, recessed behind bezel and glass |
| `ffR` | FUEL FLOW PPH x1000, right | 1430, 885 | 105 | 0.226, -0.231 | (b) the port's live face, recessed behind bezel and glass |
| `swAttRef` | ATT REF SELECT ANS | 1105, 1022 | - | 0.076, -0.294 | built, lever in its normal position |
| `hydAB` | HYD PRESS SURF CONT PSI x1000 | 1195, 1012 | 105 | 0.118, -0.290 | (b) the port's live face, recessed behind bezel and glass |
| `oilL` | OIL PRESS PSI, left | 1315, 1012 | 105 | 0.173, -0.290 | (b) the port's live face, recessed behind bezel and glass |
| `oilR` | OIL PRESS PSI, right | 1430, 1012 | 105 | 0.226, -0.290 | (b) the port's live face, recessed behind bezel and glass |
| `rotSpikeL` | SPIKE MACH INCR, left: AUTO, 2.2 - 3.2 | 394, 937 | 70 | -0.252, -0.255 | (a) built, pointer live |
| `rotSpikeR` | SPIKE MACH INCR, right | 530, 940 | 70 | -0.189, -0.256 | (a) built, pointer live |
| `rotBypL` | FWD BY PASS, left: AUTO, CLOSE - OPEN | 630, 940 | 60 | -0.143, -0.256 | built, pointer at a fixed position |
| `rotBypR` | FWD BY PASS, right | 745, 940 | 60 | -0.090, -0.256 | built, pointer at a fixed position |
| `swRestartL` | RESTART L / OFF | 355, 1050 | - | -0.270, -0.307 | (a) built, lever live |
| `swRestartR` | RESTART R / OFF | 470, 1050 | - | -0.217, -0.307 | (a) built, lever live |
| `trimP` | PITCH TRIM | 550, 1042 | 92 | -0.180, -0.303 | (b) the port's live face, recessed behind bezel and glass |
| `trimR` | ROLL TRIM | 640, 1042 | 92 | -0.139, -0.303 | (a) geometry needle at its rest value (no simulation value) |
| `trimY` | YAW TRIM | 750, 1042 | 92 | -0.088, -0.303 | (b) the port's live face, recessed behind bezel and glass |
| `rotTempSel` | TEMP IND SELECTOR: R BAY / CKPT / E-BAY / IND | 194, 606 | 70 | -0.345, -0.102 | built, pointer at a fixed position |
| `tempF` | TEMP deg F | 347, 634 | 119 | -0.274, -0.115 | (a) geometry needle at its rest value (no simulation value) |
| `knobAutoTemp` | AUTO TEMP: COLD - MED - WARM | 75, 666 | 75 | -0.400, -0.130 | built, pointer at a fixed position |
| `swRefrigL` | REFRIG L: ON / OFF | 178, 688 | - | -0.352, -0.140 | built, lever in its normal position |
| `swRefrigR` | REFRIG R: ON / OFF | 262, 688 | - | -0.313, -0.140 | built, lever in its normal position |
| `swTempMode` | AUTO TEMP / MAN / HOLD, COLD - WARM | 125, 790 | - | -0.376, -0.187 | built, lever in its normal position |
| `swDefog` | DEFOG: OPEN / HOLD / CLOSED | 240, 781 | - | -0.323, -0.183 | built, lever in its normal position |
| `swDryWet` | DRY / WET | 197, 859 | - | -0.343, -0.219 | built, lever in its normal position |
| `swAntiSkid` | ANTI SKID: ON / OFF | 266, 859 | - | -0.311, -0.219 | built, lever in its normal position |
| `lampGearL` | LDG GEAR: DN | 34, 937 | 30 | -0.418, -0.255 | built, live |
| `lampGearN` | LDG GEAR (nose) | 88, 906 | 30 | -0.394, -0.241 | built, live |
| `lampGearR` | LDG GEAR: LKD | 147, 925 | 30 | -0.366, -0.249 | built, live |
| `btnIndTest` | IND & LT TEST | 262, 941 | 30 x 30 | -0.313, -0.257 | built (static) |
| `btnGearSig` | GEAR SIG REL | 216, 991 | 30 x 30 | -0.334, -0.280 | built (static) |
| `gear` | landing gear handle: UP / DN | 147, 1037 | - | -0.366, -0.301 | (a) built, live |
| `swDerich` | FUEL DERICH: ARM / REARM / OFF | 250, 1062 | - | -0.319, -0.313 | built, lever in its normal position |
| `cabin` | CABIN ALT (the picture cuts its left edge) | 37, 1050 | 110 | -0.417, -0.307 | (a) geometry needle, live |
| `fuel` | FUEL POUNDS x1000 with totaliser | 1622, 679 | 197 | 0.315, -0.136 | (a) geometry needle, live |
| `liqN` | LIQ N | 1778, 642 | 100 | 0.387, -0.119 | (a) geometry needle at its rest value (no simulation value) |
| `liqNL` | LIQ N LITERS | 1794, 748 | 131 x 131 | 0.394, -0.168 | (a) geometry needle at its rest value (no simulation value) |
| `cg` | CG % MAC | 1594, 826 | 119 | 0.302, -0.204 | (a) geometry needle at its rest value (no simulation value) |
| `ftank` | FUEL TANK (pressure) | 1594, 932 | 119 | 0.302, -0.253 | (a) geometry needle at its rest value (no simulation value) |
| `lampSeq` | AFT TRANSFER / TRANSFER: the tank sequence lights | 1731, 945 | 50 x 262 | 0.365, -0.259 | built, dark (no simulation value) |
| `swFwdTrans` | FWD TRANS / OFF | 1828, 867 | - | 0.410, -0.223 | built, lever in its normal position |
| `swFuelDump` | EMER FUEL DUMP / OFF (guarded) | 1853, 1020 | - | 0.422, -0.293 | built, lever in its normal position |
| `swIgniter` | IGNITER PURGE | 1572, 1048 | - | 0.292, -0.306 | built, lever in its normal position |
| `swManFuel` | MAN-FUEL AFT TRANS | 1634, 1070 | - | 0.321, -0.316 | built, lever in its normal position |
| `tAPW` | APW (the pusher / shaker group) | 330, 785 | - | -0.282, -0.185 | placard only |
| `tLdg` | LDG GEAR (group title) | 90, 875 | - | -0.393, -0.226 | placard only |
| `tAftTr` | AFT TRANSFER (column title) | 1690, 860 | - | 0.346, -0.219 | placard only |
| `tRadio` | RADIO CALL (placard under the TDI) | 640, 725 | - | -0.139, -0.157 | placard only |
| `tManOr` | MAN O'RIDE AIR REFUEL (placard) | 690, 262 | - | -0.115, 0.057 | placard only |
| `tJett` | JETTISON - PUSH (the chute's placard) | 395, 465 | - | -0.252, -0.037 | placard only |

### The consoles (estimated from p10, p12, p13: places +-2 cm; console 0.20 m wide, 0.80 m long)

| left console: panel | span aft of the forward end (m) | contents | read on | status |
|---|---|---|---|---|
| (unread) | 0.00 - 0.24 | throttle quadrant, two levers | p10, p12 | built |
| EXHAUST GAS TEMP | 0.00 - 0.10 | EXHAUST GAS TEMP L: INCR / HOLD / DECR; EXHAUST GAS TEMP R: INCR / HOLD / DECR | p10 | built |
| INLET AFT BY-PASS | 0.10 - 0.19 | INLET AFT BY-PASS L: CLOSE / A / B / OPEN; INLET AFT BY-PASS R: CLOSE / A / B / OPEN | p10 | built |
| MANUAL MACH | 0.19 - 0.24 | MANUAL MACH: OFF / AUTO | p10 | built |
| (unread) | 0.24 - 0.32 | 2 knobs, 2 toggles: legends unread, places not settled | p12 | built as knobs and toggles in rows (places estimated) |
| (unread) | 0.24 - 0.32 | 4 knobs, 0 toggles: legends unread, places not settled | p12 | built as knobs and toggles in rows (places estimated) |
| (unread) | 0.32 - 0.40 | 3 knobs, 2 toggles: legends unread, places not settled | p12 | built as knobs and toggles in rows (places estimated) |
| (unread) | 0.40 - 0.46 | 2 knobs, 3 toggles: legends unread, places not settled | p12 | built as knobs and toggles in rows (places estimated) |
| (unread) | 0.46 - 0.64 | 48 circuit breakers | p12 | built |

| right console: panel | span aft of the forward end (m) | contents | read on | status |
|---|---|---|---|---|
| FUEL QTY IND SELECT | 0.00 - 0.06 | FUEL QTY IND SELECT: 1 - 6, TOTAL | p10 | built |
| STAB AUG | 0.06 - 0.15 | STAB AUG PITCH: ON / OFF; STAB AUG ROLL: ON / OFF; STAB AUG YAW: ON / OFF; STAB AUG PITCH failure lamp; STAB AUG ROLL failure lamp; STAB AUG YAW failure lamp; LTS TEST | p10, p13 | built |
| AUTOPILOT | 0.15 - 0.25 | MACH HOLD / KEAS HOLD; AUTO NAV; HEADING HOLD; ROLL / TURN; PITCH TRIM wheel | p10, p13 | built |
| PREFLIGHT BIT | 0.00 - 0.06 | (legend partly read) ... PREFLIGHT BIT, red guard | p10 | built |
| (unread) | 0.25 - 0.33 | 3 knobs, 1 toggles: legends unread, places not settled | p13 | built as knobs and toggles in rows (places estimated) |
| (unread) | 0.25 - 0.33 | 2 knobs, 2 toggles: legends unread, places not settled | p13 | built as knobs and toggles in rows (places estimated) |
| EMER AC | 0.33 - 0.44 | 30 circuit breakers | p13 | built |
| ESSENTIAL AC | 0.44 - 0.64 | 48 circuit breakers | p13 | built |

### The RSO's forward panel (p9, estimated; scaled by its 2 ATI dials)

| RSO panel: id | legend as read | place (m, estimated) | status |
|---|---|---|---|
| `rsoCg` | CG % MAC (red arc) | -0.205, 0.170 | (a) geometry needle at its rest value (no simulation value) |
| `rsoFwdTr` | FWD TRANSFER (push-light, orange) | -0.225, 0.115 | built, dark (no simulation value) |
| `rsoLox` | LIQUID OXYGEN (legend partly read) | -0.165, 0.100 | (a) geometry needle at its rest value (no simulation value) |
| `rsoCabin` | CABIN ALT (legend partly read) | -0.215, 0.045 | (a) geometry needle, live |
| `rsoClock` | 60-tick dial, numerals unread: a clock | -0.155, 0.025 | (b) the port's live face, recessed behind bezel and glass |
| `rsoBlank` | black plate (removed equipment) | -0.200, -0.035 | built (static) |
| `rsoAtt` | toggle (legend unread) | -0.215, -0.090 | built, lever in its normal position |
| `rsoCamera` | CAMERA ... rotary (legend partly read) | -0.165, -0.115 | built, pointer at a fixed position |
| `rsoFaceHeat` | FACE HEAT rheostat | -0.225, -0.150 | built, pointer at a fixed position |
| `rsoGreen` | green lamp (legend unread) | -0.190, -0.165 | built, dark (no simulation value) |
| `rsoDial2` | dial right of the display (face unread): an altimeter repeater here, unverified | 0.170, 0.170 | (b) the port's live face, recessed behind bezel and glass |
| `rsoSw2` | toggle right of the display (legend unread) | 0.170, 0.115 | built, lever in its normal position |
| `rsoKnob1` | knob on the display's lower edge (legend unread) | 0.125, -0.070 | built (static) |
| `rsoKnob2` | knob on the display's lower edge (legend unread) | 0.105, -0.105 | built (static) |
| `rsoKnob3` | knob on the display's lower edge (legend unread) | 0.075, -0.130 | built (static) |

The RSO's consoles: the right one carries the lighting panel (12 knobs, 4 toggles; legends partly read: NAV INST,
SEAT, SPOT, WARN LTS, HOT BUS FUEL QTY) and, aft, the port's NOSE optical bar camera panel (live; its place is not
settled by any photograph); the rest of both consoles are blank plates, as on every museum airframe photographed
(**not sourced**).

### Share of rows built
| Station | rows | built | live reading or state | static / rest |
|---|---|---|---|---|
| Pilot's instrument panel and wings | 83 | 83 (100 %) | 47: 27 port faces (b, now recessed behind bezel and glass), 4 dials with live geometry needles (spike and bypass with two needles each, fuel, cabin), 7 switches, handles and pointers live, 9 lamps live | 36: 6 geometry needles at rest values, 15 switches in their normal position, 5 rotaries fixed, 5 knobs / buttons, 5 lamps dark |
| Left console | 9 panels | 9 | throttles (2 levers) | EGT trim, inlet aft by-pass, MANUAL MACH built static; 4 unread panels as rows of knobs and toggles; 48 breakers |
| Right console | 8 panels | 8 | STAB AUG 3 levers and 3 lamps, autopilot 2 levers | fuel select, PREFLIGHT BIT guard, 2 unread panels, 78 breakers |
| RSO forward panel | 15 + sight + display | all | viewsight, display (the port's live drawings), clock, altimeter repeater (port faces), CABIN needle live | CG and LOX needles at rest, 2 lamps dark, switches and knobs static, blank plate |
| RSO consoles | 6 panels | 6 | OBC panel (live drawing) | lighting panel (unread rows), 4 blank plates (not sourced) |

**Triangles** (one level, as the other cockpits: none of them has levels of detail): **44,432 triangles in 713 mesh
parts** (instanced breakers counted), against the port's flat cockpit's few thousand. Every geometry is built once;
nothing per frame but transforms and lamp colours.

## Readings (goal 4)
- **Live from the port's drawing** (12 Hz, needle drawn on the face): standby attitude, AoA, clock, Mach / IAS, CIT,
  attitude director, altimeter, RPM L/R, CIP, triple display, HSI, IVSI, EGT L/R, accelerometer, nozzle L/R, fuel flow
  L/R, oil L/R, hydraulics (spike, surface), pitch and yaw trim, the screen under the HSI (the nav map); the RSO's
  clock and altimeter repeater, viewsight, display, OBC panel.
- **Live geometry needles**: SPIKE INCHES AFT L and R (`eng[k].spike` x 26 in), FWD BYPASS DOOR L and R
  (`eng[k].bypass`), FUEL POUNDS (`Sr71Systems::fuel_kg`, with the totaliser drum), CABIN ALT (the altitude held at
  26,000 ft: **the cabin schedule is the commonly quoted figure, unsourced here**).
- **Live switches, handles and lamps**: throttles, stick, pedals; RESTART L/R (`restart_arm`), AIR REFUEL and its
  READY lamp (`refuel`), SPIKE MACH INCR knobs (`spike_auto`, `spike_manual`), STAB AUG levers and lamps (`sas`),
  autopilot MACH / KEAS HOLD and HEADING HOLD (`ap`), drag chute handle (pulled), gear handle (`gear_cmd`) and its red
  light (in transit), gear lamps (down and locked), NWS (`steer`), L / R UNSTART, MASTER CAUTION, KEAS (> 440, the
  port's rule).
- **At rest, with what they would need** (`sr71pit::REST`): LIQ N 40 and 80 litres (a nitrogen quantity in the
  simulation), CG 20 % MAC (a CG from the fuel sequence: `ngc-air` has the fuel, not its distribution), FUEL TANK 1.5
  psi (tank pressurisation), TEMP 70 deg F (a cockpit temperature and the selector's other sources), LOX 8 litres
  (oxygen use), ROLL TRIM 0 (`ngc-air` trims pitch only); lamps dark: RSO EJECTED, MARKER BEACON, FUEL DERICH,
  the transfer sequence lights (a tank sequence).

## Pictures owed (goal 5): not taken
The user was playing (`/tmp/PICTURE-HOLD.txt`): **no window was opened and the batch has not run.** The script is
`scratchpad/sr71cockpit1/shots.sh` in the worktree (uncommitted, as the other agents' batches); its text:
```
#!/usr/bin/env bash
# The SR-71 cockpit pictures owed by ngc/native-sr71cockpit1 (goal 5). NOT RUN when written (the user was playing:
# /tmp/PICTURE-HOLD.txt). Run from the worktree root: bash scratchpad/sr71cockpit1/shots.sh
# It waits while the hold file exists, builds once, then takes one picture a line from the program's own copy
# (NGC_DEST) and copies each into docs/ngc1980/evidence/native-sr71-cockpit/. The unit stands on HOME ISLAND's pad
# with --show-yaw 55.62 (yaw 90): model (x, y, z) -> world (-1500 + z, 10.97 + y, 1530 - x) (pad y 9.00, the
# SR-71's ground offset -1.97; check the log's "showcase: sr71 at ..." line and shift the cameras if it differs).
# Pilot's eye world (-1515.253, 11.58, 1530.0), the RSO's (-1513.253, 11.62, 1530.0); the nose points to -x.
set -u
while [ -e /tmp/PICTURE-HOLD.txt ]; do sleep 60; done
DEST=NGC-1980-native-sr71cockpit1
WIN="C:\\Users\\jayjay\\$DEST\\shots"
OUT=docs/ngc1980/evidence/native-sr71-cockpit
mkdir -p "$OUT" "/mnt/c/Users/jayjay/$DEST/shots"
first=1
shot() { # name unit cam
  local b=--no-build; [ $first = 1 ] && b= && first=0
  NGC_DEST=$DEST native/tools/win-run.sh $b -- --show "$2" --show-yaw 55.62 --free --cam "$3" \
    --shot "$WIN\\$1.png" --frames 400 > "/tmp/sr71pit-$1.log" 2>&1
  echo "$1: exit $? $(grep -o 'showcase: [^,]*at [^:]*' "/tmp/sr71pit-$1.log" | head -1)"
  cp "/mnt/c/Users/jayjay/$DEST/shots/$1.png" "$OUT/" 2>/dev/null || echo "  (no picture for $1)"
}
E=-1515.253,11.58,1530.0
R=-1513.253,11.62,1530.0
# the pilot's seat: whole cockpit, the panel up close, each wing, each console, the throttles
shot pilot-whole            sr71 "$E,-1515.873,11.33,1530.0"
shot pilot-panel-close      sr71 "-1515.45,11.47,1530.0,-1515.873,11.33,1530.0"
shot pilot-wing-left        sr71 "$E,-1515.82,11.18,1530.36"
shot pilot-wing-right       sr71 "$E,-1515.82,11.18,1529.64"
shot pilot-console-left     sr71 "$E,-1515.40,11.08,1530.335"
shot pilot-console-right    sr71 "$E,-1515.40,11.08,1529.665"
shot pilot-throttles        sr71 "$E,-1515.65,11.08,1530.377"
# the RSO's seat: whole, the panel up close, each console
shot rso-whole              sr71 "$R,-1513.853,11.29,1530.0"
shot rso-panel-close        sr71 "-1513.45,11.52,1530.0,-1513.853,11.29,1530.0"
shot rso-console-left       sr71 "$R,-1513.45,11.12,1530.335"
shot rso-console-right      sr71 "$R,-1513.45,11.12,1529.665"
# the comparison pair: the exact port's flat cockpit from the same eyes
shot port-pilot-whole       sr71-port "$E,-1515.873,11.33,1530.0"
shot port-rso-whole         sr71-port "$R,-1513.853,11.29,1530.0"
# outside: the open canopies, three-quarter front left
shot outside-canopies       sr71 "-1530.0,16.0,1548.0,-1512.0,11.5,1530.0"
```

## For those who follow (goal 6)
**What a host needs to fly her with this cockpit.** Build `build_sr71_pit()` once, graft or parent `pit.model` to
the airframe's root (the frame is the airframe's, as `build_sr71_cockpit`'s; `sr71pit::graft` does it for a separate
model), and each frame call `pit.update(&airframe, &controls, dt, &extra, &systems)` with `Sr71Systems` copied from
`ngc-air`'s `Sr71` (`fuel`, `gear`, `gear_cmd`, `chute != Stowed`, `spike_auto`, `spike_manual`, `restart_arm`,
`sas`, `ap.on`, `ap.pitch`, `ap.roll_hdg`, `steer > 0`, `refuel > 0`); then redraw the canvases `pit.redraws()` names
with `pit.draw_canvas`. Views: the pilot's and the RSO's eyes are `Sr71M::eye()` / `eye_rso()` (a seat switch, the
hat-switch look the jets have, and the free look the Huey has). **Switches that should act** (they move with the
state already; none is clickable yet: the cockpit has no hit boxes): RESTART L/R, SPIKE MACH INCR L/R (auto and
manual), STAB AUG P/R/Y, autopilot MACH/KEAS HOLD and HEADING HOLD, AIR REFUEL, the drag chute handle, the gear
handle, NWS; then the throttles' cut-off, EMER FUEL DUMP, the canopy. Hit boxes as the Tomcat's (`HitBox` with an id
and a placard) are the next step for clicking them.

**What of the old derived data native code still reads after this work** (the aim was none in the cockpit):
- In the native cockpit: **the port's 27 dial faces** (`sr71draw.rs`'s drawings: their scales and limit marks were
  written with the manual at hand, e.g. CIT's 427 deg C red line, the EGT band 800-860 and red 950), **the port's
  OBC panel drawing** (fig. 4-29's legends: FILM REMAIN, POWER, OPERATE, MODE, FILM DRIVE, SELF TEST), and **the
  viewsight and the RSO display drawings**. The atlas *cells* (`Sr71Cockpit::slots`, laid out in `panel-pilot.json`'s
  item order) are only texture places, not measurements. To get to none: draw those faces here from p11 (most are
  legible on it) and drop the atlas.
- Outside the cockpit, untouched: `sr71cockpit.rs` (`ITEMS`, `OUTLINE`, `ART`, `CENTRE`, `PX_PER_M` = panel-pilot.json
  and consoles.json; the `mapFile` picture names) is the exact port and stays as the JS-faithful choice;
  `sr71trace.rs` (the 107.4 ft length and 18.5 ft height "SR-71A-1 fig 1-1 text": both also in NASA TM-104330 and
  public fact sheets, so re-citable); `ngc-air`'s SR-71 flight model (J58 thrust and fill times, procedures speeds,
  limits from the manual's sections I, II and V, SOURCES.md's "Text sources"); `sr71damage.rs`'s component labels
  ("fig. 1-12 ..." item numbers).
- `game/img/sr71/*.png` and `tools/blueprint/sr71/panel-pilot.json` / `consoles.json` / `panelart.mjs` are still in
  the repository (the JS game loads the pictures). **Not edited or deleted: the user's decision.**

## Native departures
- **The SR-71's cockpit is `sr71pit.rs`, beside the port** (`sr71cockpit.rs`, `game/js/units/air/sr71cockpit.js`).
  The JS builds the side panels, the consoles and the RSO's panel as seven flat planes carrying pictures cut from the
  limited manual, and the centre panel's dials as flat discs with a torus ring; the native cockpit builds every panel as
  geometry from open photographs (above). **To get the JS's back**: `build_sr71_cockpit()` (unchanged, its goldens
  green); in the program `--show sr71-port` stands it beside `--show sr71`.
- The panel follows the photographed aircraft, not the manual's figure: one SPIKE dial and one FWD BYPASS dial with
  two needles each where the port has four dials; a TEMP deg F dial (40-160, with its selector) where the port has a
  skin-temperature dial (0-1000 deg F) that no photograph shows; a ROLL TRIM dial drawn (the port's is blank: JS
  defect carried there); the fuel quantity, LIQ N (two), CG, fuel tank pressure and cabin altitude added; the
  windows above the EGT dials used for L / R UNSTART (unverified); MASTER CAUTION beside the standby attitude, where
  p11 shows a "CAUTION" legend.
- The pilot's panel is lower than the port's by about 0.12 m at the HSI (the attitude director 0.25 m under the eye;
  the port put its origin, near the HSI, 0.27 m under it). Both are estimates: no photograph gives the eye point.
- `Sr71Systems` (new): what the cockpit reads of `ngc-air`'s `Sr71` beyond the port's `Sr71Airframe`.
- `impl Sr71Airframe { fn parked() }` added in `sr71pit.rs` (a rest state for the cockpit's first pose).

## Improvements
Made:
- Every panel and console of both cockpits is geometry: instruments with bezels, recessed faces and glass (the
  port's are flat discs); 15 geometry needles (12 + the RSO's 3) where the JS draws needles on canvases; switches with
  levers in their state; guards, rotaries with pointers, push buttons, the chute T-handle and the gear handle (with its
  in-transit light), 126 breakers instanced; placards drawn by our own code at their photographed places.
- Readings the port never showed: fuel quantity with its totaliser, cabin altitude, the gear lamps and handle light,
  NWS, air-refuel READY, the STAB AUG and autopilot switches following the simulation's modes.
- The pilot's panel now matches the photographed aircraft (one spike and one bypass dial, the real temperature dial).
Seen and not done (each with what it would take):
- **The port's 27 faces** should be drawn here from p11 (each legible on it) with geometry needles, and the atlas
  dropped: about a day; it also removes the last manual-derived numbers from the cockpit.
- **Hit boxes and `press(id)`** for the live switches (the Tomcat's `HitBox` pattern): half a day, plus the host's
  bindings.
- **Night lighting** (the panel's red-white flood and the lamps' glow): materials exist per lamp; needs the
  renderer's emissive pass and a cockpit-lights switch.
- **The consoles' legends**: the NMUSAF left / right side pictures at full resolution (2560+ px exist behind the
  Cockpit360 tour) would settle most console panels; the RSO's sensor panels need a photograph of an operational
  aircraft (NASA's SR-71s 1991-99 are the likeliest open source).
- **The other cockpits** (the audit): the F-14A RIO's consoles and the UH-1H's radio stack drawn flat should be built
  the same way; the AH-1T's and the CH-53D's cockpits do not exist yet (outline slabs); the F-14A and F/A-18A faces lack
  depth (no recess, no glass).

## What I did not verify
- **No picture of the new cockpit has been taken or looked at** (the hold): the geometry is checked only by tests
  (every item built, no picture file, every canvas drawn, needles, lamps and controls following the state); a seat-view
  side-by-side with p10 / p11 is owed, and so is a check for clipping between the panel wings, the consoles and the
  airframe's own cockpit walls and canopy frames.
- The eye-to-panel distance and drop, the wings' fold (0.5 rad), the consoles' size and place, the RSO's panel layout:
  estimates from oblique photographs, not measured.
- Every reading's scale on the new faces was read off the photographs by eye (angles to about 10 deg).
- The cabin altitude schedule (26,000 ft) is a commonly quoted figure, not from a source read here.
- The stick's sign was checked against `ngc-air` (`sr71.rs`: positive pitch raises the elevons, so the stick leans
  aft) by a test, not in the running program.
- Whether the screen behind the stick is a map display, and whether the windows above the EGT dials are the unstart
  lights: unread legends.
