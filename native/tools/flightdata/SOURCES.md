# Flight data: the documents the validation bench cites

`node native/tools/flightdata/fetch.mjs <archive.org identifier>` downloads one item (the scan and the archive's OCR
text) into `src/<identifier>/` (gitignored: the repository keeps the figures read from them, in
`native/crates/ngc-air/examples/validate/`, never the documents). Every request carries the generic User-Agent
`texture-tools/1.0` and nothing else. The documents are data: they are read (the charts by eye and by pixel, the
text with grep), nothing in them is run. All are US Government works or NASA reports released for public
distribution, mirrored by the Internet Archive from DTIC and NTRS.

| key | document | archive.org identifier | used for |
|---|---|---|---|
| TM | TM 55-1520-210-10, Operator's Manual, Army Model UH-1H/V Helicopters, 15 Feb 1988 with changes to Change 19 (Department of the Army). Chapter 7 charts derived from YUH-1H flight test ASTA-TDR 66-04 (Nov 1970). | `tm-55-1520-210-10-operators-manual-uh-1-h-v-february-1988` | Fig 5-2 airspeed limits, Fig 7-2 torque available, Fig 7-3 hover ceiling and hover power, Fig 7-6 cruise (sheets 2, 13), Fig 7-8 climb, Fig 9-2.1 autorotative glide |
| H | Heffley, Jewell, Lehman, Van Winkle: A Compilation and Analysis of Helicopter Handling Qualities Data, Volume One: Data Compilation, NASA CR-3144, Aug 1979 | `NASA_NTRS_Archive_19800002851` | UH-1H Table V-1 (description), Fig V-2 (control travel), Table V-3 (trims and stability and control derivatives, SI) |
| AEFA | USAAEFA: Fuel Conservation Evaluation of U.S. Army Helicopters, Part 3: UH-1H Flight Testing (DTIC ADA125667) | `DTIC_ADA125667` | para 14 (level flight at W/sigma 7400 lb, 324 / 294 rpm), Figure A (T53-L-13 SFC fit), the rotor data table |
| TRT | Tail Rotor Performance and Translational Flight Handling Qualities Tests, UH-1H Helicopter (DTIC AD0901787) | `DTIC_AD0901787` | downloaded; not yet used |
| HUB | Combined Preliminary Airworthiness Evaluation and A&FC Evaluation of the UH-1H with Preproduction Hub Spring and Composite Main Rotor Blades (DTIC ADA202316) | `DTIC_ADA202316` | downloaded; not yet used |

## How a chart is read

The scans are CCITT fax strips. `pdf.js` (the copy in the local Codex runtime) decodes them; a short script in the
agent's scratchpad (`fmaudit/render.mjs`) places each strip on the page with its transform and writes a PNG, and
prints the dark runs along chosen rows and columns. A value is read by locating the chart's own grid lines (for the
axis scale) and the curve's run on the row or column of the entry value, then following the chart's own construction
(for Fig 7-3 sheet 2: pressure altitude -> FAT line -> gross-weight curve -> skid-height line, each straight line
fitted through clean rows). The method reproduces the chart's printed example (2000 ft, -40 C, 8500 lb, 2 ft:
31.5 psi) to 0.25 psi, which is the reading error claimed for the rows marked "(read)".

## The rounds (scale1: `ngc_air::rounds`, findings/native-scale.md)

Fetched by archive.org identifier (the OCR text only: `<identifier>_djvu.txt`) or, for the Navy fact files, the page
as the Internet Archive's Wayback Machine holds it; each in its own folder under `src/`, same User-Agent.

| key | document | folder | used for |
|---|---|---|---|
| FM1-140 | FM 1-140 Helicopter Gunnery (1986) | `FM_1_140_H_G_1986` | M60D max effective range and rate (A-12); FFAR burnout ~1.5 s (2-3c); M21 ranges (H-3); the combat sight at half the effective range (E-3); 7.62 tracer burnout |
| TC1-4 | TC 1-4 Helicopter Gunnery (1976) | `tc-1-4-76-helicopter-gunnery` | muzzle velocities (table 2-1); FFAR burnout ~1.7 s; its "gravity drop correction" read and not used |
| FM23-67 | FM 23-67 Machinegun 7.62-mm M60 (1984) | `fm-23-67-machinegun-7.62-mm-m-60-1984` | max range 3,725 m, tracer burnout 900 m, cyclic 550 |
| FM23-65 | FM 23-65 Browning Machine Gun Cal .50 HB M2 (1991, C1) | `milmanual-fm-23-65-browning-machine-gun-caliber-.50-hb-m2` | max range 6,764 m, max effective 1,830 m, cyclic 450-550 |
| FM44-1-2/84 | FM 44-1-2 ADA Reference Handbook (1984) | `fm-44-1-2-84-ada-reference` | Vulcan: 3,000 / 1,000 spm, max effective 1,200 m AD |
| FM44-1-2/78 | FM 44-1-2 ADA Reference (1978) | `fm441278airdefenseartileryreference.` | ZSU-23-4 ranges, SA-2 slant range |
| FM100-2-3 | FM 100-2-3 The Soviet Army: Troops, Organization and Equipment (1991) | `fm-100-2-3-the-soviet-army-troops-organization-and-equipment-1991` | ZSU-23-4 rates and ranges, SA-2 35-50 km |
| TM43-30 | TM 43-0001-30 Army Ammunition Data Sheets: Rockets (1981) | `Tm43000130812.75Rocket` | Mk 40 Mod 3: exit 112 ft/s, burn, burnout 1,965 ft/s at 445 m, max range 8,080 m |
| TM43-27 | TM 43-0001-27 Army Ammunition Data Sheets: Small Caliber (1994) | `tm-43-0001-27-small-caliber-ammunition` | M80, M62, M33, M17, M193, M56 muzzle velocities |
| NFF | US Navy Fact Files (Wayback Machine): AIM-9 (2009, 1999), AIM-54 (1999), MK 15 Phalanx (2011) | `navy-factfile-2200-1000`, `navy-factfile-1999-side`, `navy-factfile-1999-phoe`, `navy-factfile-2100-487` | AIM-9 range 16 km (1999) / classified (2009); AIM-54 184 km, 3,000+ mph; Phalanx 3,000 rds/min |

## Real scale's second step (sim5: `ngc_air::rounds::{REAL, REACH, tracer_every}`, findings/native-sim.md)

Fetched as above (archive.org identifier, the OCR text; User-Agent `texture-tools/1.0`), each in its own folder under `src/`.

| key | document | folder (archive.org identifier) | used for |
|---|---|---|---|
| FM3-22.68 | FM 3-22.68 Crew-Served Machine Guns, 5.56mm and 7.62mm (2003) | `fm-3-22.68-crew-served-machine-guns-2003` (`fm-3-22.68-crew-served-machine-guns-5.56mm-and-7.62mm-2003`) | the 7.62 mm belt: four ball to one tracer |
| FM23-65/02 | FM 23-65 Browning Machine Gun Caliber .50 HB, M2 (2002) | `fm-23-65-2002` (`Fm23-65`) | read for the .50's belt mix: none given |
| NFF-CIWS/99 | US Navy Fact File, MK 15 Phalanx CIWS (1999, Wayback 19991115160548) | `navy-factfile-1999-phal` | range classified; 3,000 / 4,500 rounds a minute; no muzzle velocity |
| NFF-F14/99 | US Navy Fact File, F-14 Tomcat (1999, Wayback 19991115144518) | `navy-factfile-1999-f14` | names the radars, no range |
| NFF-FA18/00 | US Navy Fact File, F/A-18 Hornet (2000, Wayback 20000229091519) | `navy-factfile-2000-fa18` | no radar range |
| USAF-AIM7/03 | USAF fact sheet AIM-7 Sparrow (2003, Wayback 20031224214415, fsID=77) | `usaf-factsheet-2003-aim7` | Hercules Mk 58 motor; thrust, speed, range classified |
| USAF-AIM9/03 | USAF fact sheet AIM-9 Sidewinder (2003, Wayback 20031224214319, fsID=78) | `usaf-factsheet-2003-aim9` | Mk 36 Mod 11 motor |

Read again from scale1's folders (in the `native-scale1` worktree's `src/`): FM 44-1-2 (1978, 1984) for the SA-2 (motor,
altitude, ranges) and the HAWK (motor, speed), FM 100-2-3 (1991) for the ZSU-23-4 and the SA-2.
| FM44-8/99 | FM 44-8 Combined Arms for Air Defense (1999) | `fm-44-8-1999` (`FM_44_8_C_A_A_D_1999`) | small arms against aircraft: volume fire, the aiming points, attacking aircraft only, 750 m convoy coverage |

## dyn1: the new units' dynamics (findings/native-dyn.md)

Fetched as above (archive.org identifier; the OCR text, and single page images through the archive's jp2 zip with
`&ext=jpg`, into their own folder `src/AH-1T-pages/`); User-Agent `texture-tools/1.0`.

| key | document | folder (archive.org identifier) | used for |
|---|---|---|---|
| N | NAVAIR 01-H1AAB-1, NATOPS Flight Manual Navy Model AH-1T (TOW) Helicopter (1983, change 1); Section XI charts dated 1 Aug 1978, data basis flight test | `AH-1T` (OCR text), `AH-1T-pages/leaf0315.jpg` (fig. 11-13 sheet 4) | every AH-1T row of `examples/validate/ah1t.rs`: the printed examples of Section XI, the table and clean / 8-TOW speed curves of fig. 11-13 sheet 4, the limits (fig. 1-37, 1-66 .. 1-71), sections III-IV (temperature lapse, autorotation speeds, power dives), sec. VIII (the M197, the launchers) |
| H-AH1G | Heffley et al., NASA CR-3144 (1979) Table IV-1, Figs. IV-2, IV-3 (the AH-1G) | read in the fm-audit worktree's `NASA_NTRS_Archive_19800002851` (the same item as H) | the AH-1G's twist, shaft tilt, wing, elevator and fin areas, hub and CG stations, inertias, SCAS authority and lags: the AH-1T's estimates |
| T-1975 | DTIC ADA054297 Testing of the TOW Missile-Configured AH-1T; DTIC ADA138179 The Attack Helicopter for the Marine Corps | `DTIC_ADA054297`, `DTIC_ADA138179` | read for the rotor speed: not given |
| LVT-W | DTIC ADA111447 (Davidson Laboratory 1980): LVTP-7 bow-plane water tests | `DTIC_ADA111447` | the LVTP-7's water rows: 7.0 mph at 2700 rpm, swamping, freeboard |
| LVT-ROC | DTIC ADA148116 (1984): the LVT7A1 product improvement required operational capability | `DTIC_ADA148116` | the LVTP-7's land rows (requirements, cited as such) |
