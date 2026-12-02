# Findings: ngc/native-scale1 (real scale, step 1: one physics for every round in the fight)

Brief: `docs/ngc1980/native-briefs/common.md` + `scale1.md`. Crates `ngc-war`, `ngc-air`, `ngc-sim`. The survey this
step answers: `docs/ngc1980/SWEEP.md`, section 0, item X1 (and the data half of X2).

### State (rewritten at every commit)
- Done and committed: the inventory (a8a77c30); ngc/native 0f33c1a4 merged (0e48708d); the profile (e8b974d5); the
  benches' results, the faster swept test, `RoundView::{ball, age}`, the reach table, the sight test, the findings'
  sections 3-5, departures, improvements, requests (this commit).
- Proof on Source: `cargo test -j 4 -p ngc-war -p ngc-air -p ngc-sim`: 120 result lines, 223 passed, 0 failed
  (416 s, load 2.4 -> 4.8). `node tools/golden/all.mjs war/`: every exporter PASS, deterministic; `air/`: 40/40 (section 6).
- Benches: `cargo run --release -j 4 -p ngc-war --example rounds`; `cargo run --release -j 4 -p ngc-sim --example realwar`.
- In progress: nothing. Done: goals 1-6 (section 6: the goldens war/ 30/30, air/ 40/40, nothing modified). Next: the
  rows marked "not read" (Improvements), the program's requests (Requests).
- Do not trip over: `native/Cargo.lock` changes (ngc-air depends on ngc-infantry). Scratch in the scratchpad's `scale1/`.
  The downloads in `native/tools/flightdata/src/` are gitignored (their rows: SOURCES.md, "The rounds").

## Sources read (each in its own folder under `native/tools/flightdata/src/`, OCR text only)

| key | document | folder (archive.org identifier) |
|---|---|---|
| FM1-140 | FM 1-140 Helicopter Gunnery (Department of the Army, 1986) | `FM_1_140_H_G_1986` |
| TC1-4 | TC 1-4 Helicopter Gunnery (1976) | `tc-1-4-76-helicopter-gunnery` |
| FM23-67 | FM 23-67 Machinegun 7.62-mm M60 (1984) | `fm-23-67-machinegun-7.62-mm-m-60-1984` |
| FM23-65 | FM 23-65 Browning Machine Gun Caliber .50 HB, M2 (1991, with C1) | `milmanual-fm-23-65-browning-machine-gun-caliber-.50-hb-m2` |
| FM44-1-2/84 | FM 44-1-2 Air Defense Artillery Reference Handbook (1984) | `fm-44-1-2-84-ada-reference` |
| FM44-1-2/78 | FM 44-1-2 Air Defense Artillery Reference Handbook (1978) | `fm441278airdefenseartileryreference.` |
| FM100-2-3 | FM 100-2-3 The Soviet Army: Troops, Organization and Equipment (1991) | `fm-100-2-3-the-soviet-army-troops-organization-and-equipment-1991` |
| TM43-30 | TM 43-0001-30 Army Ammunition Data Sheets: Rockets (1981) | `Tm43000130812.75Rocket` |
| TM43-27 | TM 43-0001-27 Army Ammunition Data Sheets: Small Caliber Ammunition (1994) | `tm-43-0001-27-small-caliber-ammunition` |
| NFF-AIM9 | US Navy Fact File, AIM-9 Sidewinder (2009, via the Wayback Machine) | `navy-factfile-2200-1000` |
| NFF-CIWS | US Navy Fact File, MK 15 Phalanx CIWS (2011, via the Wayback Machine) | `navy-factfile-2100-487` |
| NFF-AIM9/99 | US Navy Fact File, AIM-9 Sidewinder (1999, via the Wayback Machine) | `navy-factfile-1999-side` |
| NFF-AIM54/99 | US Navy Fact File, AIM-54 Phoenix (1999, via the Wayback Machine) | `navy-factfile-1999-phoe` |

Their rows are also in `native/tools/flightdata/SOURCES.md` ("The rounds").

## 1. The inventory

Speeds in m/s, ranges in m. "Reach" is speed x life for a round on the source rules (no drag; the arcade gravity
bends it a little). JS lines are `game/js/`; port lines are `native/crates/`. **Real** figures are headline numbers
only, each with its source (key above, page or paragraph); "not read" means no open source was read for it today and
the row stays at its source value in `Scale::Real`.

### The aircraft's weapons

| Weapon | JS | Port | Source value | Real figure (citation) | What depends on it |
|---|---|---|---|---|---|
| UH-1H door gun (M60D, 7.62 mm M80 ball / M62 tracer), the player's | main.js:1600 (75 m/s along the aim + 0.5 x the Huey's velocity; 0.14 s a round), war.js:703 (`fireBullet`: kind 'b', life 1.8 s), war.js:796 (gravity 2.2 for 'b') | ngc-air/src/hueygame.rs:1371; ngc-war/src/orders.rs:91; ngc-war/src/tick.rs:380 | 75 m/s, life 1.8 s: **reach 135 m**, g 2.2, no drag, 429 rds/min | MV 2,750 ft/s = **838 m/s** (TM43-27, M80 and M62 sheets; FM1-140 table 2-1; TC1-4 table 2-1); max effective **1,100 m**, 550-650 rds/min (FM1-140 A-12); max range **3,725 m** (FM23-67 1-3); tracer burns out at **~900 m** (FM1-140 3-2; FM23-67 1-3); gravity drop at 1,000 m **7.05 mil** (TC1-4 table 2-1) | the hit test (a point test each frame: at 838 m/s a round moves 14 m a frame and tunnels through an aircraft; see 2.); the program's tracer streak; the casing effect; the 0.5 x velocity the JS adds (a real round takes the whole platform velocity) |
| UH-1H rockets (2.75 in FFAR, Mk 40 Mod 3 motor, M151 10 lb HE), the player's | main.js:1609 (105 m/s along the airframe + the Huey's velocity; 0.2 s a rocket), war.js:704 (life 3 s), war.js:796 (gravity 1.2 for 'rocket'); hueysight.js:24 (`SIGHT_HARMONY` {range 250, v 105, g 1.2}) | ngc-air/src/hueygame.rs:1391; ngc-war/src/orders.rs:95; ngc-air/src/hueysight.rs:24 | 105 m/s constant, life 3 s: **reach 315 m**, g 1.2 | launcher exit **34 m/s** (112 ft/s), burn **1.55-1.69 s**, at burnout **599 m/s at 445 m**, 35-45 g, max range **8,080 m** at 43 deg QE (TM43-30, Mk 40 Mod 3 sheet p. 5-3); burnout ~1.5 s after launch (FM1-140 2-3c); max effective **3,000 m**, max employable 9,300 m (FM1-140 H-3, the M21's FFARs); six pairs a second (FM1-140 A-10) | the reflex sight's harmony (the pipper's depression is computed for 105 m/s and g 1.2: hueysight.rs `sight_line`); the rocket's blast; the AI's nothing (only the player fires them) |
| UH-1H bombs (a game weapon: a UH-1H carries none) | main.js:1613 (released at the Huey's velocity, 0.45 s), war.js:705 (life 12 s), war.js:796 (gravity 9) | ngc-air/src/hueygame.rs:1408; ngc-war/src/orders.rs:100 | g 9, life 12 s | no real weapon; gravity **9.80665** (standard gravity, the infantry ballistics' `G0`); no drag figure | life 12 s ends a bomb in the air if released above ~650 m |
| F/A-18A M61A1 (20 mm M56 HEI), the player's | jetplay.js:206 (520 m/s + the jet's velocity, 100 rds/s), war.js:706 (`fireJetGun`: 'jb', life 1.3 s), war.js:796 (gravity 9 for 'jb') | ngc-air/src/jetplay.rs:985; ngc-war/src/orders.rs:104 | 520 m/s, life 1.3 s: **reach 676 m** beyond the jet's own motion, g 9 | MV 3,380 ft/s = **1,030 m/s** (TM43-27, M56 sheet; FM1-140 / TC1-4 table 2-1, 20 mm); gravity drop at 1,000 m **5.88 mil** (TC1-4 table 2-1); the rate: not read for the aircraft gun (FM44-1-2/84 gives 3,000 / 1,000 rds/min for the M61 on the VADS mount) | the gun pipper (jetplay.js:236 `out.y -= 4.5 t^2` and `t = R / 520`: ngc-air jetplay.rs:1080); the swept hit test ('jb' is already walked in 2.5 m steps) |
| F-14A M61A1, the player's | tomcatplay.js:285 (520 m/s), :353 (the pipper), :33 (`RNG.GUN` [0, 800]) | ngc-air/src/tomcatplay.rs:1357, :1608, :124 | as the Hornet's | as the Hornet's | as the Hornet's |
| AI jets' guns (TOMCAT, SHRIKE) | pilot.js:62, :68 (`gun.speed` 520 / 480, `range` 380 / 280), airwar.js:57 (life 1.2 s) | ngc-air/src/pilot.rs:238, :182; ngc-air/src/airwar.rs:638 | 520 / 480 m/s, life 1.2 s (624 / 576 m), open fire inside 380 / 280 m | TOMCAT: as the Hornet's (1,030 m/s); SHRIKE (a RUNAWAY type): not a real aircraft, its gun not read | the AI's gun solution (pilot.rs reads `gun.speed` for its lead) |
| AIM-9 (the Hornet's, the Tomcat's 'SW', the AI's) | jetplay.js:188 (v0 15 + the jet's velocity), war.js:707 (life 7 s); gameproj.js:6 (`AAM`: boost 2.2 s at 150 m/s^2 to 340 m/s, then -6 %/s, turn 270/v); pilot.js:60 (130-520 m, life 6 s); tomcatplay.js:33 (`RNG.SW` [150, 1100]); jetplay.js:217-229 (lock inside 1,150 m, SHOOT 120-1,100 m) | ngc-air/src/jetplay.rs:951, :1037, :1058; ngc-air/src/gameproj.rs:13; ngc-air/src/pilot.rs:236; ngc-air/src/tomcatplay.rs:124 | top speed 340 m/s; reach ~2 km in 7 s; envelopes 130-1,100 m | range **10+ miles (16 km)**, speed "supersonic" (NFF-AIM9/99); speed and range classified in the 2009 file (NFF-AIM9): a data row (4.), not wired; the flight stays at the source value | the decoys' radii (gameproj.js:9, 350 / 150 m), the proximity fuse (7 m) |
| AIM-7 (Tomcat 'SP', the AI TOMCAT) | tomcatplay.js:33 (`RNG.SP` [250, 1700]), :274 (v0 15); pilot.js:59 (380-1,000 m, life 8 s) | ngc-air/src/tomcatplay.rs:125; pilot.rs:235 | flies the same `AAM` as the AIM-9 | not read yet (the USAF fact sheet: Wayback offline today) | the STT lock (tomcatplay.js:215: inside 3,200 m, broken past 3,400 m) |
| AIM-54 (Tomcat 'PH', the AI TOMCAT) | tomcatplay.js:33 (`RNG.PH` [450, 3600]), :274 (v0 22); pilot.js:58 (650-1,500 m, life 10 s) | ngc-air/src/tomcatplay.rs:126; pilot.rs:234 | the same `AAM` | range **in excess of 184 km** (100 nm), speed **in excess of 3,000 mph** (1,341 m/s) (NFF-AIM54/99): a data row (4.), not wired | the AWG-9's reach (below) |
| Mk 82 (the Hornet's, the strike wing's) | jetplay.js:197; war.js:705 (life 12 s, g 9); jetplay.js:244-246 (CCIP: g 9, no drag, 40 ms steps); strike.js (the wing's release) | ngc-air/src/jetplay.rs:966, :1063; ngc-war/src/orders.rs:100; ngc-war/src/strike.rs:513 | g 9, vacuum, life 12 s | gravity **9.80665**; the bomb's drag: not read (no open figure); life must outlast the fall | the CCIP (its g must be the bomb's: jetplay.rs `ccip_from`); the strike wing's release solution |
| Hornet radar (APG-65) | jetplay.js:211-229 (120 deg cone to 2 km; designation inside 1.5 km) | ngc-air/src/jetplay.rs:1009, :1021, :1157 | 2,000 m | not read yet | the HUD's radar range; the AIM-9's lock |
| Tomcat radar (AWG-9) | tomcatplay.js:31 (`RADAR_R` 4,000 m, +-65 deg) | ngc-air/src/tomcatplay.rs:54 | 4,000 m | not read yet (the JS's own comment: "the real one sees 100+ nm") | the TWS tracks, the STT lock, the AIM-54 |
| AI jets' radar | pilot.js:57, :66 (`radar` 1,700 / 1,400 m) | ngc-air/src/pilot.rs:224, :172 | 1,700 / 1,400 m | TOMCAT: as the AWG-9; SHRIKE: not a real aircraft | the AI's intercept and its weapon choice |

### The war's rounds

| Weapon | JS | Port | Source value | Real figure (citation) | What depends on it |
|---|---|---|---|---|---|
| CH-46 door guns (M2 .50, M33 ball) | rotary.js:186-209 (`doorGuns`: target inside 150 m, lead t = d/100, 100 m/s + the aircraft's velocity, life 1.6 s, 0.14 s a round, error 0.03 + d/5000 rad) | ngc-air/src/rotary/host.rs:1419-1480 | 100 m/s, **reach 160 m**, g 2.2, opens inside 150 m | MV 2,910 ft/s = **887 m/s** (TM43-27, M33 sheet); max effective **1,830 m**, max range **6,764 m**, 450-550 rds/min (FM23-65 1-?, general data) | the lead (t = d/100); the opening range; the error grows with range at the 1.3 km map's rate |
| The squads' small arms (holding figures on a pad: blue M16A1, red the RUNAWAY's seized rifle) | rotary.js:313-323 (reach 130 m blue / 110 m red, lead t = d/90, 90 m/s, life 1.6 s, error 0.035 + d/4000 rad) | ngc-air/src/rotary/host.rs:1027-1055 | 90 m/s, **reach 144 m** | blue M193: **991 m/s** (TM43-27 M193 sheet: 3,250 ft/s; ngc-infantry's `M193`); red: the war's own seized-rifle round, `xm7` 900 m/s (units/runaway/hit.js:98, a game figure: no real weapon) | the lead; the opening range |
| RW-3 WASP's pulses (RUNAWAY, fictional) | rotary.js:121 (90 m/s, life 2.2 s, error 0.03 + 0.0006 d); waspai.js:42 (reach 110 m) | ngc-air/src/rotary/waspunit.rs:200; waspai.rs:227 | 90 m/s, reach 198 m | none (a fictional energy weapon): stays at the source value | the WASP's strafing geometry |
| The RUNAWAY's old saucer gunship (fictional) | war.js:643-666 (target inside 170 / 260 m, fire inside 110 m, 55 m/s, life 3 s, lead 0.6 x d/55) | ngc-war/src/update.rs:743-815 | 55 m/s | none: stays | |
| The islands' and ships' plain AA guns (no `def`: `gunFire`) | war.js:859-876 (flak 90 m/s fused at the aim point, a tracer stream 'ciws' 140 m/s life 0.6 s inside 45 m, lead t = d/90, error 5-7 m per 100 m); war.js:886 (islands: range 150 m); war.js:297 (ships: 150 m carrier, 130 m others) | ngc-war/src/update.rs:904-964, :1038; ngc-naval/src/navy.rs:324 | 90 / 140 m/s, reach 150 m | a generic gun (no real weapon named): in `Real` each side's gun is its side's DEF gun (blue the VADS, red the TALON's guns), see 2. | the lead; the flak fuse |
| M163 VADS (blue, DEF `vads`) | units/defence/tune.js (`gun` range 150, near 55, 0.045 s a round, speed 150); brain.js:265 (life = min(range + 15, d + 25) / speed), :279 (flak) | ngc-war/src/defence/tune.rs; brain.rs:935-937 | 150 m/s, 150 m | M61A1 20 mm, MV **1,030 m/s** (TM43-27 M56); **3,000 / 1,000 rds/min**; radar 250-5,000 m; max effective **1,200 m** air defence, 2,200 m ground (FM44-1-2/84 1-6, Vulcan capabilities) | the lead (brain.rs 749: a linear prediction with `gun.speed`); the lock window; the flak's fuse |
| ZSU-23-4 SHILKA (blue, the starting guns, DEF `shilka`) | tune.js (`gun` 140 m/s, range 150, near 55) | tune.rs | 140 m/s, 150 m | 4 x 23 mm, 800-1,000 rds/min a barrel (FM100-2-3 ZSU-23-4); effective AA range **2,500 m** optical, **3,000 m** with the GUN DISH (FM44-1-2/78 16-x; FM100-2-3); **muzzle velocity: not read** (the OCR of FM100-2-3's data table is unreadable) | as the VADS |
| PHALANX CIWS Block 0 (the ALBATROSS, DEF `ciws`) | tune.js (`gun` 170 m/s, range 95, 0.03 s a round) | tune.rs | 170 m/s, 95 m | M61A1 20 mm, Block 0 deployed 1980; **3,000 rds/min** (NFF-CIWS, "asymmetric threats"; 4,500 against missiles is Block 1B); APDS; **muzzle velocity and range: not read** | as the VADS |
| SEA SPARROW (the ALBATROSS, DEF `sparrow`) | tune.js (`msl` speed0 22, speed 95, accel 120, life 5.5 s, range 220 m) | tune.rs; brain.rs:1048, :1161 | 95 m/s, 220 m | not read yet (the Navy fact file: Wayback offline today) | |
| TALON (RUNAWAY truck: guns and missiles, fictional "seized" refit) | tune.js (`gun` 140 m/s, range 150; `msl` 70 m/s, 190 m) | tune.rs | 140 / 70 m/s | none: a fictional unit (the JS names it after the Pantsir-S1, which is not a 1980 system); stays | |
| RW-5 LANCE (RUNAWAY laser, fictional) | tune.js (`beam` 150 m) | tune.rs; brain.rs:1391 | 150 m | none: stays | |
| S-75 DVINA (SA-2), the RUNAWAY's seized battery | tune.js `DEF.sa2` (`msl` speed 560, accel 190, life 13 s, range 2,400 m, min 300 m; searchR 3,600 m) | tune.rs; sa2.rs | 2,400 m | slant range **40 km** (FM44-1-2/78 "approximately 40 kilometers"; table 16-2: 45 km), 35-50 km (FM100-2-3, SA-2); altitude to 27-28 km; **speed: not read** | the battery's search and track radii (searchR 3,600, toneRange 2,600) |
| MIM-23B HAWK (WESTGATE AFB) | units/defence/sam_hawk.js:17 (`SPEED` 1,500 m/s, +900 m/s^2, time out 16 s) | ngc-war/src/defence/hawk.rs:26 | 1,500 m/s | **speed: not read** (FM44-1-2/84's HAWK sheet: the value is lost in the OCR) | |
| LEVIATHAN's 'rails' (RUNAWAY, fictional) | war.js:1062-1070 (targets inside 320 / 260 m, flight time 2 + d/70, g 9 in the solution and in flight) | ngc-war/src/orders.rs:276-320 | g 9 | none (fictional): stays, but its solution and its flight must use the same gravity (see 2.) | |
| Tanks, vehicles, the Marines and the player on foot | units/armor/armorgunnery.js, units/groundwar/groundsim.js:42-58 (`GW_AMMO`, `MAR_WPN`), units/infantry/ballistics.js | ngc-ground, ngc-war/src/groundwar/, ngc-infantry | already real (headline muzzle velocities; the infantry flies G7 / G1 drag) | nothing to do | |

### The radii the AI decides by

| Radius | JS | Port | Source value | Real | Note |
|---|---|---|---|---|---|
| `SIGHT` (what each side sees: helicopter, carrier, drone, island, radar island) | war.js:37 | ngc-war/src/war.rs:80-84 | 180 / 230 / 100 / 130 / 380 m | an eye sees a helicopter at kilometres, a radar much further | vision, not a round: stays in step 1 (it sizes the war's tempo: X4 with the theatre) |
| AA guns' engagement (`gunFire` range, ships' `g.range`) | war.js:886, :297 | update.rs:1038; ngc-naval navy.rs:324 | 150 / 150 / 130 m | the gun's effective range (VADS 1,200 m, ZSU 2,500 m) | see 2. for the rule |
| The door gunners' and squads' opening ranges | rotary.js:192, :318 | rotary/host.rs:1419, :1027 | 150 m / 130 / 110 m | half the maximum effective range (FM1-140 E-3: the combat sight set at "about half the effective range ... the range at which the greatest number of targets will be engaged") | see 2. |
| The gunship's targeting and firing | war.js:643-660 | update.rs:743, :806 | 170 / 260 / 110 m | fictional: stays | |

## 2. The profile: `ngc_air::rounds::Scale`

**One option, chosen when a war or a craft is built.** `Scale::Source` (the default) is the exact port: nothing in
this section is read and every golden and digest is what it was (proved in 6.). `Scale::Real` is a named native
departure. It sits beside the flight models' native options (`huey::Tune`, `huey::Air`, `airframe::AfTune`) and does
not touch them: it is about the rounds only. The rounds fly in the sea-level standard atmosphere of the infantry's
ballistics (`ngc_infantry::ballistics::std_atmos`), not in an aircraft's air.

**The table** (`ngc_air::rounds::REAL`, one `RoundSpec` per `Ball`):

| Ball | MV | Drag | Max range (the round's life) | Max effective | Tracer | Where the drag comes from |
|---|---|---|---|---|---|---|
| `M80` (M60D) | 838.2 m/s | G7 0.20 | 3,725 m | 1,100 m | 900 m | the infantry's M80 (it gives 3,939 m at the best elevation: +5.7 % on FM 23-67) |
| `M33` (M2) | 887.0 m/s | G7 0.435 | 6,764 m | 1,830 m | not read | fitted here to FM 23-65's maximum range |
| `M193` (M16A1) | 990.6 m/s | G7 0.12 | 2,653 m | 460 m | - | the infantry's M193 (the range figures are the infantry's; FM 23-9 not read) |
| `Xm7` (RUNAWAY rifle, a game round) | 900 m/s | G7 0.20 | 3,725 m | 600 m | - | as the M80 |
| `M56` (M61A1) | 1,030.2 m/s | G7 0.435 | 4,500 m | 1,200 m | not read | **an estimate**: no open drag figure was read; it flies on the M33's fitted coefficient (the two projectiles have about the same sectional density) |
| `Ffar` (Mk 40 Mod 3 + M151) | 34.1 m/s off the launcher, 599 m/s at burnout | constant k 1.95e-4 /m | 8,080 m | 3,000 m | - | the thrust (374 m/s^2 for 1.62 s) and k fitted to TM 43-0001-30's burnout speed and its maximum range at 43 deg QE |
| `Mk82` | released at the aircraft's velocity | none (no figure) | 2 min (it ends on the ground) | - | - | standard gravity only |

The physics (`rounds::step`): drag a = -k(v) |v| v on the infantry's G7 table (`ngc_infantry::ballistics::cd_std`,
called, not copied) or a constant k, standard gravity 9.80665 m/s^2, a rocket's thrust along its path while it burns,
on Heun's method in steps of at most 1/240 s (the infantry's integrator). `ngc-air` now depends on `ngc-infantry` for
it (one line in `crates/ngc-air/Cargo.toml`; no cycle: ngc-infantry depends on ngc-core and ngc-geo only). The tests
`rounds::tests` hold each fit to its figure and check the M80 against the infantry's own `trajectory()` (the time of
flight to 800 m agrees within 0.01 s).

A figure from TC 1-4 was **not** used: its table 2-1 gives the 7.62 mm a "gravity drop correction" of 7.05 mil at
1,000 m, within 2 % of the drop in vacuum (6.95 mil); a round with drag drops about twice that (16.4 mil on the
infantry's M80). It is a sight correction, not the drop. Fitting the M56 to its 5.88 mil gave an implausible G7 0.51,
and that fit was dropped.

**The war** (`ngc-war`): `Tunables::scale` (`War::tun.scale`; ngc-sim sets it from `SimOptions::scale`). On `Real`:
- `War::shoot_ball(kind, side, p, v, ball)`: `shoot` with the ball's lifetime (`rounds::life`: the time to fly its
  maximum range of path), the round tagged (`Proj::ball`, and `Proj::bt` its age).
- `updateProj` (`tick.rs`): a tagged round flies on `rounds::step` instead of its kind's arcade gravity, and its whole
  path this frame is tested: the ground in 2.5 m samples (as the JS walks the jet cannon), then the targets with
  `War::seg_hit_test` (the same shapes as `hitTest`; the first one along the path). The impact and the blast are where
  the path met them. Untagged rounds (the missiles, the flak, the fictional weapons) keep every source rule, gravity
  included, so the LEVIATHAN's rails stay consistent with their own launch solution (g 9 in both).
- The player's rounds: `fire_bullet` the M80, `fire_rocket` the FFAR, `drop_bomb` the Mk 82, `fire_jet_gun` the M56.
- The TASK FORCE's plain AA guns (`gun_fire` with no defence unit) fire as the VADS they stand for (`gun_fire_real`).
  The RUNAWAY's plain guns (no real weapon) keep the JS's rules.
- The defence (`Defence::scale`, set before the reset): the M163 VADS is built on `defence::realdef::VADS_REAL`
  (1,030 m/s, 3,000 rounds a minute, a tracer stream to 1,200 m, no airburst) and lays its gun by `rounds::aim`. The
  other units keep their rows (see the inventory: not read, or fictional).
- The rotary module (`Rotary::scale`): the CH-46's door gunners fire the M33, the squads the M193 (blue) and the
  seized rifle (red). The WASP keeps its pulses.
- The air war (`AirWar::scale`): the AI F-14As fire the M56 and their pilots lead for 1,030 m/s. The SHRIKE keeps its
  gun. The AI pilot's lead still adds the drop as 0.5 x 9 x t^2 (pilot.rs, the flight model's gravity): close to the
  M56's for the ranges it fires at (under 380 m: 0.37 s), not changed.

**The aim follows the round** (the rule). Every AI that fires a real round lays its gun by `rounds::aim`: the round
flown from the shooter (with the shooter's velocity) to meet the target on its present course, the aim point
corrected four times by the miss (lead, drop and the round's slowing in one). The error the JS adds keeps its constant
term (the door gunner's 0.03 rad, the squads' 0.035, the VADS's 0.02) and drops its range term (`d / 5000`,
`d / 4000`): that term stood for the slow round's lead error at the 1.3 km map's ranges, and the lead is now computed
for the round as it flies.

**The opening range** (the rule): a gunner opens fire at **half the weapon's maximum effective range**. FM 1-140 E-3
sets a sight "at about half the effective range of the weapons or the range at which the greatest number of targets
will be engaged". The CH-46's door guns open at 915 m (M2: 1,830 m), the blue squads at 230 m (M16A1: 460 m), the red
at 300 m. Radar-directed air defence opens at its maximum effective range against aircraft (FM 44-1-2: VADS 1,200 m),
because that figure already is the gun's engagement range.

**The player's craft** (`ngc-air`): `HueyGame::scale`, `JetPlay::scale`, `TomcatPlay::scale` (Source by default; the
program sets them with the war's):
- The UH-1H: the door gun fires the M80 at 838 m/s with the whole platform velocity (the JS adds half of it) at the
  M60D's 600 rounds a minute (0.1 s; the JS 0.14 s). The rockets leave at 34 m/s and the motor does the rest. The
  rocket cadence stays at the JS's 0.2 s (the M21's six pairs a second is a ripple setting, not one pod's).
- The reflex sight: `hueysight::sight_line_for(eye, scale)` and `sight_frame_for`: on `Real` the pipper sits on the
  FFAR's point of impact at 1,500 m fired in a hover (FM 1-140: harmonise at about half the effective range; the
  sight card is entered at 0 kt). See 5. for what the model needs.
- The jets: the M61A1 fires the M56; `gun_pipper` (`playkit::gun_pipper_on`) and the Hornet's `ccip` fly the real
  round from the aircraft's own velocity, so they are right at either true speed (the game's air or
  `AfTune::native`): they read the velocity, not the air.

**What else real scale needs, which this profile does not change** (for the flight models' and the world's agents;
from findings/native-fm-audit.md): the jets' gravity is 9.0 in the flight models (`create_jet_sim(9)`,
`create_tomcat_sim(9.0)`) where the rounds now use 9.80665; with `AfTune::native` true speeds double, so the
catapult's end speed (38 m/s) and the ground-contact limits, tuned as true speeds for half-speed jets, need their own
real values; the carrier at 0.44 scale (X3) and the 5.12 km theatre (X4). Constants of mine that assume the JS's air:
none of the rounds' (they fly in their own standard atmosphere), but the HUD conventions kept from the JS (the pipper's
450 m default range, its 1,200 m target window, the Hornet's 2 km radar and its 1,100 m SHOOT cue) were sized for
half-speed jets on a 1.3 km map.

## 3. Proof without a player

Rerun: `cd native && cargo run --release -j 4 -p ngc-war --example rounds` (seconds) and `cargo run --release -j 4 -p ngc-sim --example realwar -- --min 30` (about four minutes). Taken on 2026-11-14 with ten agents on the machine (load average 2-3): the wall times are inflated.

### 3.1 The board (Scale::Real, sea-level standard atmosphere, fired flat)

| round | MV m/s | 100 m | 300 m | 600 m | 1,000 m | max effective | max range on the level (published) | life | tracer out |
|---|---|---|---|---|---|---|---|---|---|
| 7.62 mm M80 / M62 (M60D) | 838 | 0.13 s, drop 0.1 m, 762 m/s | 0.42 s, drop 0.8 m, 622 m/s | 0.99 s, drop 3.9 m, 439 m/s | 2.15 s, drop 16.4 m, 297 m/s | 1100 m: 2.50 s, drop 22.0 m, 284 m/s | 3939 m at 33 deg (3725 m) | 17.2 s | 1.82 s (900 m) |
| .50 cal M33 (M2) | 887 | 0.12 s, drop 0.1 m, 851 m/s | 0.36 s, drop 0.6 m, 780 m/s | 0.77 s, drop 2.7 m, 680 m/s | 1.42 s, drop 8.5 m, 559 m/s | 1830 m: 3.31 s, drop 40.3 m, 346 m/s | 6764 m at 35 deg (6764 m) | 24.9 s | - |
| 5.56 mm M193 (M16A1) | 991 | 0.11 s, drop 0.1 m, 855 m/s | 0.38 s, drop 0.6 m, 614 m/s | 1.05 s, drop 3.9 m, 332 m/s | 2.49 s, drop 21.1 m, 243 m/s | 460 m: 0.69 s, drop 1.8 m, 451 m/s | 2861 m at 30 deg (2653 m) | 13.8 s | - |
| seized rifle (RUNAWAY, game figure) | 900 | 0.12 s, drop 0.1 m, 821 m/s | 0.39 s, drop 0.7 m, 675 m/s | 0.91 s, drop 3.3 m, 484 m/s | 1.98 s, drop 13.8 m, 309 m/s | 600 m: 0.91 s, drop 3.3 m, 484 m/s | 4024 m at 33 deg (3725 m) | 16.7 s | - |
| 20 mm M56 HEI (M61A1) | 1030 | 0.10 s, drop 0.0 m, 991 m/s | 0.31 s, drop 0.5 m, 915 m/s | 0.66 s, drop 2.0 m, 806 m/s | 1.20 s, drop 6.2 m, 673 m/s | 1200 m: 1.51 s, drop 9.5 m, 611 m/s | 7178 m at 34 deg (4500 m) | 12.3 s | - |
| 2.75 in FFAR Mk 40 Mod 3 / M151 | 34 | 0.65 s, drop 4.3 m, 273 m/s | 1.19 s, drop 17.0 m, 462 m/s | 1.74 s, drop 39.6 m, 591 m/s | 2.45 s, drop 73.9 m, 547 m/s | 3000 m: 6.95 s, drop 345.4 m, 374 m/s | 8250 m at 36 deg (8080 m) | 26.8 s | - |

The FFAR at burnout (1.62 s): 597 m/s at 527 m (TM 43-0001-30: 599 m/s at 445 m, burn 1.55-1.69 s).
The Mk 82 released level at 150 m and 450 kt: lands 1280 m ahead after 5.5 s (vacuum, g 9.80665; the source profile's g 9: 1337 m, and its 12 s life ends a release above 648 m at this speed in the air).
The Mk 82 released level at 900 m and 450 kt: lands 3136 m ahead after 13.5 s (vacuum, g 9.80665; the source profile's g 9: 3274 m, and its 12 s life ends a release above 648 m at this speed in the air).

The source profile (war.js `shoot` and `updateProj`): door gun 75 m/s x 1.8 s = 135 m (g 2.2); rockets 105 m/s x 3 s = 315 m (g 1.2); jet cannon 520 m/s x 1.3 s = 676 m (g 9); CH-46 door guns 100 m/s x 1.6 s = 160 m; squads 90 m/s x 1.6 s = 144 m; VADS 150 m/s to 150 m; plain AA guns' tracer 140 m/s x 0.6 s = 84 m, flak 90 m/s fused at the aim point to 150 m.

### 3.2 The CH-46's door gunner against a crossing WASP (2.2 m), 40 m above it, 30 m/s across

The source gunner opens fire inside 150 m (rotary.js); here he is made to fire at every range to show what his rounds do there. 120 s of fire a cell (0.14 s a round), seeds 1-3.

| range | source: fired, hit, rate | real: fired, hit, rate | real: time of flight |
|---|---|---|---|
| 120 m | 2403, 89, 3.7 % | 2403, 538, 22.4 % | 0.14 s (source: 1.20 s, or never past 160 m) |
| 400 m | 2403, 0, 0.0 % | 2403, 67, 2.8 % | 0.49 s (source: 4.00 s, or never past 160 m) |
| 800 m | 2403, 0, 0.0 % | 2403, 22, 0.9 % | 1.08 s (source: 8.00 s, or never past 160 m) |


Every published figure the board can check, it meets: the M33 its fitted maximum range exactly (6,764 m), the M80 FM 23-67's 3,725 m within +5.7 % on the infantry's own coefficient (3,939 m), the M193 the infantry's 2,653 m within +8 %, the FFAR its burnout speed (597 m/s against 599) and its 43 deg range (8,080 m fitted; 8,250 m at its best elevation). Two do not: the FFAR reaches burnout at 527 m, not 445 m (a constant thrust; the real Mk 40 is front-loaded), and the M56's maximum range is unchecked (its drag is the estimate above; the 4,500 m in its row is the VADS's indirect range, used only as the round's life).

**The gunner**: on the source rules the door gunner hits 3.7 % at 120 m and nothing beyond his rounds' 160 m; on the real ones 22.4 % at 120 m, 2.8 % at 400 m and 0.9 % at 800 m (where his own 0.03 rad error is a 24 m cone round a 2.2 m target). He opens fire at 915 m now; at that range a burst of 20 rounds hits about once in five bursts.

### 3.3 A war on real rounds (SIM MODE, both CPU commanders, the strike wing, seeds 4 and 21, 30 game minutes)

#### Seed 4, up to 30 game minutes

| | Scale::Source | Scale::Real |
|---|---|---|
| the war | lose (OUR CARRIER WAS SUNK) at 16.4 min | running at 30.0 min |
| islands blue / red / neutral at the end | 8 / 9 / 0 | 9 / 8 / 0 |
| first hit by blue / red | - / - | 319.5 s / 1582.4 s |
| check (sanity each minute, runaways at the end) | clean | clean |
| wall time | 16.0 s | 96.6 s |
| rounds side 1 b | 0 fired, 0 hit (0.0 %) | 842 fired, 1 hit (0.1 %) |
| rounds side 1 bomb | 14 fired, 0 hit (0.0 %) | 8 fired, 0 hit (0.0 %) |
| rounds side 1 ciws | 0 fired, 0 hit (0.0 %) | 20980 fired, 477 hit (2.3 %) |
| rounds side 2 aam | 2 fired, 0 hit (0.0 %) | 9 fired, 1 hit (11.1 %) |
| lost: side 1 carrier | 1 | 0 |
| lost: side 1 drone | 8 | 16 |
| lost: side 1 escort | 6 | 30 |
| lost: side 1 strike | 6 | 5 |
| lost: side 2 freighter | 3 | 1 |
| lost: side 2 gunship | 1 | 1 |
| lost: side 2 reaper | 0 | 8 |
| lost: side 2 shahed | 16 | 48 |
| lost: side 2 shrike | 0 | 22 |
| lost: side 2 squad | 0 | 1 |
| lost: side 2 transport | 4 | 15 |

#### Seed 21, up to 30 game minutes

| | Scale::Source | Scale::Real |
|---|---|---|
| the war | lose (OUR CARRIER WAS SUNK) at 18.4 min | running at 30.0 min |
| islands blue / red / neutral at the end | 8 / 9 / 0 | 9 / 8 / 0 |
| first hit by blue / red | 627.9 s / 678.0 s | 319.0 s / 853.2 s |
| check (sanity each minute, runaways at the end) | clean | clean |
| wall time | 19.9 s | 69.2 s |
| rounds side 1 aam | 0 fired, 0 hit (0.0 %) | 14 fired, 4 hit (28.6 %) |
| rounds side 1 b | 9 fired, 1 hit (11.1 %) | 112 fired, 0 hit (0.0 %) |
| rounds side 1 bomb | 14 fired, 1 hit (7.1 %) | 20 fired, 0 hit (0.0 %) |
| rounds side 1 ciws | 0 fired, 0 hit (0.0 %) | 14323 fired, 416 hit (2.9 %) |
| rounds side 2 aam | 4 fired, 1 hit (25.0 %) | 8 fired, 3 hit (37.5 %) |
| rounds side 2 flak | 8 fired, 0 hit (0.0 %) | 0 fired, 0 hit (0.0 %) |
| lost: side 1 carrier | 1 | 0 |
| lost: side 1 drone | 10 | 14 |
| lost: side 1 escort | 9 | 35 |
| lost: side 1 strike | 7 | 8 |
| lost: side 2 freighter | 3 | 2 |
| lost: side 2 gunship | 2 | 18 |
| lost: side 2 reaper | 0 | 7 |
| lost: side 2 shahed | 21 | 41 |
| lost: side 2 shrike | 0 | 8 |
| lost: side 2 squad | 0 | 3 |
| lost: side 2 transport | 4 | 14 |

Load average after: 3.07 / 2.71 / 2.57

The step's phases on seed 4 over the same 30 minutes (`Sim::laps`, ms a step, Source / Real): the rounds (`proj`)
0.000 / 0.115, the guns 0.012 / 0.050, the ground war 0.124 / 0.408, the telemetry 0.006 / 0.149, the air 0.076 /
0.123. The rounds and the guns are what `Real` itself costs (about 0.15 ms a step: the VADS fire 50 M56 rounds a second while they hold a target, and a round that misses
flies its 12 s). The rest is a different war: on `Source` the
carrier is sunk at 16 minutes and the war is over, on `Real` it runs the whole 30 minutes with more islands, troops
and aircraft in play. Over the first 10 minutes (the same war on both until the TASK FORCE's guns start to reach) the
step is 0.14 ms on `Source` and 0.16 ms on `Real` (wall time over steps, 4.9 s and 5.7 s for 36,000 steps).

**What changed in how the war goes** (both seeds the same way):
- **The TASK FORCE's air defence starts to fight.** On `Source` the VADS and the plain guns never fired a round in
  either war (nothing came within their 150 m); on `Real` they fired 21,000 and 14,000 rounds and hit 2-3 % of them,
  from the 5th minute (first hit 319 s on both seeds).
- **The carrier survives.** Both `Source` wars end with OUR CARRIER WAS SUNK (16.4 and 18.4 minutes); both `Real` wars
  are still running at 30 minutes with the TASK FORCE holding one island more (9 / 8).
- **Losses**: the RUNAWAY loses 3 to 4 times the aircraft (Shaheds 16 -> 48 and 21 -> 41; SHRIKEs 0 -> 22 and 0 -> 8;
  transports 4 -> 15 and 4 -> 14; gunships 1 -> 1 and 2 -> 18). The TASK FORCE loses more escorts (6 -> 30, 9 -> 35)
  and Sea Knights (8 -> 16, 10 -> 14) over a war that lasts twice as long; the `lost` count is every unit the war took
  out (shot down, crashed, ditched), not attributed to a cause, so this is a census, not a kill table.
- **First contact**: the first hit by a blue round comes at 319 s on `Real` (seed 21: 628 s on `Source`; seed 4: none
  in 16 minutes on `Source`). The red side's first round hit is later on `Real` (853 s against 678 s on seed 21): its
  guns are the fictional and the not-read ones, which kept their source reach, and the blue guns now kill its aircraft
  before they close.
- **The door gunners and the squads** fire more (842 and 112 'b' rounds against 0 and 9) and hit almost nothing (1 in
  954): they open at 915 m / 230 m on fleeting targets, with the JS's 0.03 rad error. That is about right for a door
  gun at those ranges, and it is the right place for a later tuning pass (the error is the JS's, not a figure).
- `ngc_sim::check`: sanity every game minute and the runaways at the end: clean on every war, both scales.

**Who can hit whom from where in a 5.12 km theatre** (real reach, before the not-read rows are filled in):
- A VADS covers a 1.2 km radius: two on an island cover most of its air approaches; the 17 islands' guns (once built)
  overlap across the inner channels.
- A CH-46's door guns reach 1.8 km (they open at 0.9 km); a UH-1H's M60D 1.1 km and its rockets 3 km: a Huey in the
  middle of the zone can put rockets on most of the islands' near shores without crossing water.
- The M61A1 reaches past 4 km (its round, not its useful range: 1.2 km against aircraft).
- With the real reaches of the data table (4.), an SA-2 site covers the whole zone (40 km) and an AIM-54 could be
  fired from anywhere at anything in it (184 km): the reason those are data and not yet rules.

## 4. Seekers and radar as data

`ngc_air::rounds::REACH` holds each seeker's and radar's source value beside its published reach where one was read:
the AIM-54 "in excess of 100 nm (184 km)" at "in excess of 3,000 mph" (US Navy fact file, 1999); the AIM-9 "10+ miles
(16 km)", speed "supersonic" (1999; the 2009 file gives both as classified); the SA-2 about 40 km (FM 44-1-2, 1978).
The AIM-7, the AN/AWG-9 and the AN/APG-65 have no figure read (the 1997 F-14 and F/A-18 fact files name no radar
range; the USAF Sparrow sheet was out of reach).

**They are data, not yet what the weapons read**, and that is a decision, not an omission: the missiles fly
gameproj.js's one `AAM` model (2.2 s of boost to 340 m/s, then a 6 %/s coast: about 2 km of reach), and the radars that
would cue a long shot have no real figure. Opening `RNG.PH` to 184 km would light the Tomcat's SHOOT cue for a
missile that falls out of the sky at 2 km, and the AWG-9 would still see 4 km. The step that makes them read it needs
three things together: a per-missile motor model (burn time and thrust: not in any open source read today), the two
radars' detection ranges, and room to shoot in (the theatre, X4). In a 5.12 km square every one of these real reaches
covers the whole map from anywhere in it.

For the flight-model agent (ngc/native-fm-audit): no constant of mine assumes the JS's air. The rounds fly their own
standard atmosphere; the pipper and the CCIP read the aircraft's actual velocity. What does assume the half-speed jets
are the JS's own HUD conventions I kept: the pipper's 450 m default and its 1,200 m target window, the Hornet's 2 km
radar and its 120-1,100 m SHOOT cue, the Tomcat's `RNG` table. They should move with the jets' real speeds and the
theatre, as one change.

## 5. For the program's agents

**Choosing the profile.** One option where the war is built and one where each craft is built, the same value in all:
- the war: `SimOptions { scale: Scale::Real, .. }` (ngc-sim sets `War::tun.scale` and `War::defence.scale` before the
  reset, and the rotary module and the air war take it at their reset);
- the player's craft: `HueyGame::scale`, `JetPlay::scale`, `TomcatPlay::scale` (set after `new`; nothing else reads
  it, so it can change between sorties but not in flight with rounds still up);
- the Huey's sight model: `ngc_models_air::hueysight::build_huey_sight` builds the reticle on its own copy of
  `SIGHT_HARMONY`; on `Real` it needs the bore line from `ngc_air::hueysight::sight_line_for(eye, scale)` (or the whole
  frame from `sight_frame_for`). **Request** (the model crate is not mine): `build_huey_sight(eye: Vector3, bore:
  Vector3)` or a `Scale` argument, so the reticle sits where `sight_line_for` says (84 mil below the rockets' line on
  `Real`, 14 on `Source`).
- `PlayerShot` needs nothing new: the war tags the player's rounds by its own scale.

**What it draws.** A real round crosses the screen in a frame or two, so a tracer is a streak, not a spark:
- the streak runs back from the round along its velocity, `min(speed x 1/30 s, 30 m)` long: about 28 m out of the
  M60D's muzzle, 10 m at 1,000 m (297 m/s), the eye's persistence over two frames rather than the 0.5 m sparks of
  war.js `tracer()`;
- a tracer burns out: the M80/M62 at 1.82 s (900 m, `rounds::tracer_time(Ball::M80)`); stop drawing it then (the round
  flies on, unseen, to its impact). The other balls have no tracer figure read: draw their tracers for 2 s;
- `RoundView::ball` and `RoundView::age` (and the snapshot's `snap::Round`, the same two fields, added here) say
  which real round it is and how long it has flown: the draw reads them;
- impacts happen at ranges the JS never reached: a door gun's splashes 1 km off, a rocket's burst 3 km off. The
  effects' distance culling and the sound's distance model (the boom's delay at 340 m/s) matter now.
- the FFAR: its motor burns for 1.62 s (a flame and a smoke trail for those 520 m, then a dark coasting body);
  it leaves the pod at 34 m/s, so it visibly drops 4 m in the first 100 m before the motor carries it.

**Which HUD numbers change.**
- The UH-1H reflex sight: the pipper 84 mil below the rocket line (harmonised at 1,500 m) instead of 14 (250 m).
- The jets' gun pipper: computed on the M56's flight at twice the JS's speed: at the 450 m default the round falls
  about 1 m below the gun line instead of about 2 m, so the pipper sits nearer the gun cross.
- The Hornet's CCIP: standard gravity (the impact point moves about 4 % short of the JS's g 9 at the same release),
  and it now answers up to 60 s of fall, where the JS's gave up after 24 s.
- The door gun's ammunition goes faster (600 rounds a minute instead of 429).

**Against the snapshot**: the player's real rounds should be tested against `Snapshot::ground_hits` (each Marine's
`HitVolume`), segment by segment as the war tests them (`War::seg_hit_test`'s rule: the whole path of the frame).


## Native departures

All of them only on `Scale::Real`; `Scale::Source` (the default everywhere) is the JS. To get the JS's behaviour back
for comparison: build the war and the craft on `Scale::Source` (`SimOptions::scale`, `HueyGame::scale`,
`JetPlay::scale`, `TomcatPlay::scale`); one switch per program, no rebuild.

| What the JS does | What `Real` does | Why |
|---|---|---|
| Every round falls at its kind's arcade gravity (2.2, 1.2, 9, 0) with no drag, and lives a fixed 0.6-12 s | A round with a real counterpart flies its muzzle velocity, drag (the infantry's G7 table) and standard gravity, and lives until it has flown its maximum range | one physics for the whole fight (X1) |
| A round is tested for hits at the end of each frame (the jet cannon alone is walked) | A real round's whole path this frame is tested against the ground and the targets (`seg_hit_test`) | at 900 m/s a round moves 15 m a frame and would pass through a helicopter |
| The door gun fires 75 m/s plus half the Huey's velocity, every 0.14 s | The M80 at 838 m/s plus the whole velocity, every 0.1 s (600 rounds a minute) | FM 1-140, TM 43-0001-27; a round carries all of its platform's velocity |
| The rockets fly 105 m/s from the pod | 34 m/s off the pod, the Mk 40's 1.62 s burn to 599 m/s, then a coast | TM 43-0001-30 |
| The reflex sight is harmonised for 105 m/s at 250 m | for the real FFAR at 1,500 m in a hover (84 mil below the rocket line) | FM 1-140 E-3 |
| The jets' gun 520 m/s; the pipper on g 9 in vacuum | the M56 at 1,030 m/s; the pipper on the round's flight | TM 43-0001-27 |
| The CCIP on g 9, for at most 24 s of fall | on 9.80665 for up to 60 s | standard gravity; bombs from altitude |
| AI gunners lead for their slow round and add an error that grows with range | lead, drop and slowing from the fire-control solution (`rounds::aim`); the constant error kept, its range term dropped | the lead is now the round's own |
| Door gunners open inside 150 m, squads inside 130 / 110 m, AA guns inside 150 m | at half the weapon's maximum effective range (915 / 230 / 300 m); the VADS at 1,200 m | FM 1-140 E-3; FM 44-1-2 |
| The VADS fires 150 m/s tracer inside 55 m and 90 m/s flak beyond | 1,030 m/s M56 tracer all the way to 1,200 m at 3,000 rounds a minute | FM 44-1-2 (1984) |
| The TASK FORCE's plain AA guns: the same tracer / flak | as the VADS | the gun they stand for |

## Improvements

Improved here: every round with a published figure on real ballistics, with the gunners', the AI's and the player's
sights on the same numbers, and a bench that proves each against its manual (above).

Seen and not done (each a sentence on what it would take):
- **The missiles' flight model.** gameproj.js flies every air-to-air missile on one model (340 m/s, 2 km). The AIM-54
  (Mach 4+, 184 km) and the AIM-9 (16 km) have published reaches; a per-missile motor (burn time and thrust) needs a
  source that gives them (a declassified test report or a NASA aerodynamics report) and then the `REACH` table wired to
  the envelopes, together with the radars (below).
- **The radars' reach.** No open figure for the AWG-9 and the APG-65 was read today (the Wayback Machine was offline
  for part of the afternoon). The F-14's and F/A-18's flight manuals' unclassified sections or a DTIC report would do.
- **The SHILKA's and the CIWS's muzzle velocities**, the HAWK's and the SA-2's speeds: FM 100-2-3's and FM 44-1-2's
  data tables are in the scans but lost in the OCR; reading the PDF pages (as fm-audit reads its charts) would give
  them, and then those units join `realdef` in a line each.
- **The M56's drag** is an estimate (the M33's fitted coefficient). A 20 mm firing table (FT 20-?) or the M61's max
  range would fix it.
- **The FFAR's burnout distance** comes out at 527 m where TM 43-0001-30 says 445 m: the fitted thrust is constant;
  a thrust curve front-loaded as the Mk 40's is would bring it in (one more parameter to fit to the same sheet).
- **The rocket cadence**: the M158's pods fire singly here (0.2 s); a ripple selector (pairs, 6 pairs a second,
  FM 1-140) is a player control the native Huey could have, with a binding and its own switch.
- **Tracer mixes**: the war's rounds are all drawn as tracers. A belt is ball with tracer every fifth round (a figure
  to read); drawing only those, and only until burnout, would make fire readable at real ranges.
- **The squads' engagement against aircraft**: a holding squad fires its rifles at helicopters to 230 m; real infantry
  air defence (small-arms fire at low aircraft, FM 44-8) has its own rule and figures.
- **The RUNAWAY's fictional weapons** (the WASP's pulses at 90 m/s, the saucer gunship's 55 m/s, the TALON, the LANCE,
  the LEVIATHAN's rails) stay as they were: they now meet blue fire that reaches 5 to 10 times as far. They need game
  figures on the same physics (a pulse at a speed and reach chosen against the real guns), which is a design decision.
- **The AI pilot's drop** (pilot.rs adds 0.5 x 9 x t^2 for its gun lead): reading the round's own drop from `rounds`
  would make the AI F-14A's gun exact at any range.
- **The theatre** (X4): with real reach the 5.12 km square is inside one SA-2's envelope and a door gun covers a fifth
  of it; real scale's later steps (the carrier, the theatre, the jets' real air) are what make these numbers play.

## Requests

- **ngc-models-air** (`hueysight`): build the reticle on a bore line the program passes (`build_huey_sight(eye, bore:
  Vector3)` or a `ngc_air::rounds::Scale` argument), so that on `Scale::Real` it sits where
  `ngc_air::hueysight::sight_line_for(eye, Scale::Real)` puts it. Today the model has its own copy of `SIGHT_HARMONY`.
- **The program** (`native/app/**`): one `Scale` where the war is built (`SimOptions::scale`) and the same on each craft
  (`HueyGame::scale`, `JetPlay::scale`, `TomcatPlay::scale`); draw `RoundView`s with `ball` as streaks and stop the tracer at
  `rounds::tracer_time` (5.); test the player's real rounds against `Snapshot::ground_hits` along the frame's path.
- None for ngc-core or the workspace manifest. `crates/ngc-air/Cargo.toml` gained `ngc-infantry` (so `native/Cargo.lock`
  changed); the workspace already declares it.

## What was not verified

- Nothing was flown by a player or seen on screen: the program does not build here, and it is not mine.
- The M56's drag (an estimate), the FFAR's burnout distance (527 m against 445 m), and every row marked "not read".
- The AI's hit rates in a war are from two seeds and 30 minutes each; the losses are a census, not attributed.
- The ground war (Marines, machines) was not changed: its rounds were already real. The war's rounds now reach troops
  on the ground from much further (`GW.segHit` is called for each frame's path as before); how that changes the ground
  battles was not measured separately.
- The real wars were not run to their end (30 minutes each); a longer run may end differently.

## 6. The ported paths did not move

On the final code, with every option at `Scale::Source` (the default):
- `cargo test -j 4 -p ngc-war -p ngc-air -p ngc-sim`: 120 result lines, 223 passed, 0 failed (416 s, load average
  2.4 rising to 4.8 with the other agents);
- `node tools/golden/all.mjs war/`: 30/30 exporters passed, 32 golden files, deterministic;
  `node tools/golden/all.mjs air/`: 40/40 exporters passed, 41 golden files, deterministic;
  `git status native/golden`: nothing modified;
- `cargo fmt --all --check` and `cargo clippy -j 4 -p ngc-war -p ngc-air -p ngc-sim --all-targets`: clean.
- The war's digest on Source is unchanged by construction: every `Real` branch is behind `scale.real()` or a `ball`
  that only `Real` sets; the realwar bench's Source column reproduces the cost bench's SIM MODE wars (carrier sunk at
  16.4 and 18.4 minutes on seeds 4 and 21).
