# Findings: ngc/native-fm-audit (the flight models against the real aircraft)

Brief: docs/ngc1980/native-briefs/fm-audit.md. Branch ngc/native-fm-audit from ngc/native 72953052.

### State (rewritten at every commit)
- Done and committed (head b59f9b6a + this file): the bench `native/crates/ngc-air/examples/validate/` (uh1h.rs 76
  rows, jets.rs 7 F/A-18A + 12 F-14A rows, `--md`, `--rows`, `--cost`); huey::Tune / huey::Air (native: atmosphere,
  T53 lapse, 20 sq ft flat plate, tip-Mach drag rise from 0.78, T53 fuel flow) 95b57291 and before; airframe::AfTune
  (real ISA air for the jets) b59f9b6a; tests/fmaudit.rs pins source() and the native rows. UH-1H port 49 / 76,
  native 66 / 76; F/A-18A 2 / 7 both; F-14A 12 / 12.
- In progress: nothing uncommitted.
- Next, in order: (1) UH-1H autorotation (12 % heavy in the port, 27 % native; rotor ~10 %, Talbot's crossflow D3
  the rest); (2) hover rotor damping (Lp, Mq, Nr twice Heffley's); (3) F/A-18A flap lift and internal fuel (native
  options on the Hornet's parameter set); (4) more F/A-18A rows from NFM Section XI charts (the text PDF is
  downloaded); (5) F-14A flown rows from open sources (the 1972 manual's performance samples are all marked
  CONFIDENTIAL and are not used).
- Do not trip over: the bench reuses tests/hueypilot through #[path]; tests/fmaudit.rs includes the example's
  table.rs and uh1h.rs; the pass counts are pinned there (update both when a row moves).

## How to run

    cd native && cargo run --release -j 4 -p ngc-air --example validate uh1h          # the table
    cd native && cargo run --release -j 4 -p ngc-air --example validate uh1h --md     # as markdown (this file)
    node native/tools/flightdata/fetch.mjs <archive.org id>                           # a document, to check a row

Each row flies the model to the stated condition: trimmed points by the bench autopilot of tools/hueypilot.mjs (ported
in tests/hueypilot; ground speed, heading, no drift, height through the vertical-speed target, rotor rpm through the
governor beep; 45 s, the last 8 s averaged), the rate-of-descent rows with the collective holding rotor rpm and the
throttle cut, the derivative rows on a held airframe (position, attitude, velocities, rates and the stabilizer bar
restored every 1/240 s substep for 0.6 s while the rotor, inflow and engine settle; then the accelerations of one
substep; central differences). The whole UH-1H table (72 rows, flown twice) takes 0.7 s in release.

**Tolerances.** Chart values read off the scanned TM: torque ±5 % in the hover (the reading reproduces the chart's own
example to 0.25 psi; the chart is a fairing of flight test), ±7 % in level flight (a smaller scale, the curves 1 psi
apart); printed examples ±5-7 %; Heffley's trims ±1 deg collective, ±1.5 deg attitudes and tail rotor pitch (they are
Bell's math model, not flight measurement); his derivatives ±30 % (the same, and a linearisation); AEFA's flight test
point ±8 %; the autorotation example ±10 %.

## UH-1H: the exact port at the first commit (8160b5ee), kept for the record

#### UH-1H (ngc_air::huey): port 47 / 72 pass

| id | condition | published | tol | port | diff | | source |
|---|---|---|---|---|---|---|---|
| trim.h.pitch | hover OGE: pitch attitude | 4.04 deg | ±1.5 | 4.22 | +0.18 | pass | H CR-3144 Tab V-3 case 122 |
| trim.h.coll | hover OGE: collective, root pitch | 14.5 deg | ±1 | 15.3 | +0.84 | pass | H CR-3144 Tab V-3 case 122 |
| trim.h.tr | hover OGE: tail rotor pitch | 6.44 deg | ±1.5 | 7.24 | +0.80 | pass | H CR-3144 Tab V-3 case 122 |
| trim.h.roll | hover OGE: roll attitude (+ right) | -1.07 deg | ±1.5 | -1.11 | -0.04 | pass | H CR-3144 Tab V-3 case 122 |
| trim.20.pitch | 20 kt level: pitch attitude | 3.70 deg | ±1.5 | 4.79 | +1.09 | pass | H CR-3144 Tab V-3 case 124 |
| trim.20.coll | 20 kt level: collective, root pitch | 13.6 deg | ±1 | 14.3 | +0.71 | pass | H CR-3144 Tab V-3 case 124 |
| trim.20.tr | 20 kt level: tail rotor pitch | 4.59 deg | ±1.5 | 5.26 | +0.67 | pass | H CR-3144 Tab V-3 case 124 |
| trim.40.pitch | 40 kt level: pitch attitude | 4.15 deg | ±1.5 | 3.71 | -0.44 | pass | H CR-3144 Tab V-3 case 125 |
| trim.40.coll | 40 kt level: collective, root pitch | 12.8 deg | ±1 | 13.2 | +0.47 | pass | H CR-3144 Tab V-3 case 125 |
| trim.40.tr | 40 kt level: tail rotor pitch | 2.71 deg | ±1.5 | 2.83 | +0.12 | pass | H CR-3144 Tab V-3 case 125 |
| trim.60.pitch | 60 kt level: pitch attitude | 3.91 deg | ±1.5 | 3.80 | -0.11 | pass | H CR-3144 Tab V-3 case 126 |
| trim.60.coll | 60 kt level: collective, root pitch | 12.6 deg | ±1 | 12.9 | +0.34 | pass | H CR-3144 Tab V-3 case 126 |
| trim.60.tr | 60 kt level: tail rotor pitch | 2.10 deg | ±1.5 | 1.92 | -0.18 | pass | H CR-3144 Tab V-3 case 126 |
| trim.80.pitch | 80 kt level: pitch attitude | 3.56 deg | ±1.5 | 3.16 | -0.40 | pass | H CR-3144 Tab V-3 case 127 |
| trim.80.coll | 80 kt level: collective, root pitch | 12.8 deg | ±1 | 13.0 | +0.18 | pass | H CR-3144 Tab V-3 case 127 |
| trim.80.tr | 80 kt level: tail rotor pitch | 2.07 deg | ±1.5 | 1.61 | -0.46 | pass | H CR-3144 Tab V-3 case 127 |
| trim.100.pitch | 100 kt level: pitch attitude | 3.02 deg | ±1.5 | 2.23 | -0.79 | pass | H CR-3144 Tab V-3 case 128 |
| trim.100.coll | 100 kt level: collective, root pitch | 13.4 deg | ±1 | 13.4 | -0.03 | pass | H CR-3144 Tab V-3 case 128 |
| trim.100.tr | 100 kt level: tail rotor pitch | 2.41 deg | ±1.5 | 1.63 | -0.78 | pass | H CR-3144 Tab V-3 case 128 |
| trim.100.roll | 100 kt level: roll attitude (+ right) | -0.940 deg | ±1.5 | -1.03 | -0.09 | pass | H CR-3144 Tab V-3 case 128 |
| trim.120.pitch | 120 kt level: pitch attitude | 2.22 deg | ±1.5 | 0.701 | -1.52 | FAIL | H CR-3144 Tab V-3 case 129 |
| trim.120.coll | 120 kt level: collective, root pitch | 14.5 deg | ±1 | 14.1 | -0.36 | pass | H CR-3144 Tab V-3 case 129 |
| trim.120.tr | 120 kt level: tail rotor pitch | 3.03 deg | ±1.5 | 1.92 | -1.11 | pass | H CR-3144 Tab V-3 case 129 |
| hov.oge.7000 | hover OGE, 7000 lb: torque | 31.3 psi | ±5% | 31.3 | +0.1% | pass | TM Fig 7-3 sh 2 (read) |
| hov.oge.8000 | hover OGE, 8000 lb: torque | 36.9 psi | ±5% | 36.5 | -1.1% | pass | TM Fig 7-3 sh 2 (read) |
| hov.oge.9000 | hover OGE, 9000 lb: torque | 42.9 psi | ±5% | 42.1 | -1.9% | pass | TM Fig 7-3 sh 2 (read) |
| hov.oge.9500 | hover OGE, 9500 lb: torque | 46.0 psi | ±5% | 45.0 | -2.1% | pass | TM Fig 7-3 sh 2 (read) |
| hov.ige2.7000 | hover IGE 2 ft skid height, 7000 lb: torque | 25.8 psi | ±5% | 27.1 | +4.9% | pass | TM Fig 7-3 sh 2 (read) |
| hov.ige2.8000 | hover IGE 2 ft skid height, 8000 lb: torque | 29.9 psi | ±5% | 31.3 | +4.5% | pass | TM Fig 7-3 sh 2 (read) |
| hov.ige2.9000 | hover IGE 2 ft skid height, 9000 lb: torque | 34.3 psi | ±5% | 35.8 | +4.3% | pass | TM Fig 7-3 sh 2 (read) |
| hov.ige2.9500 | hover IGE 2 ft skid height, 9500 lb: torque | 36.5 psi | ±5% | 38.2 | +4.6% | pass | TM Fig 7-3 sh 2 (read) |
| hov.ige5.9000 | hover IGE 5 ft skid height, 9000 lb: torque | 36.9 psi | ±5% | 37.7 | +2.1% | pass | TM Fig 7-3 sh 2 (read) |
| hov.ige10.9000 | hover IGE 10 ft skid height, 9000 lb: torque | 39.7 psi | ±5% | 39.4 | -0.8% | pass | TM Fig 7-3 sh 2 (read) |
| lvl.60.8000 | 60 KTAS, 8000 lb: torque | 19.9 psi | ±7% | 19.3 | -3.2% | pass | TM Fig 7-6 sh 13 (read) |
| lvl.90.8000 | 90 KTAS, 8000 lb: torque | 25.5 psi | ±7% | 22.8 | -10.8% | FAIL | TM Fig 7-6 sh 13 (read) |
| lvl.100.8000 | 100 KTAS, 8000 lb: torque | 29.7 psi | ±7% | 25.3 | -14.9% | FAIL | TM Fig 7-6 sh 13 (read) |
| lvl.110.8000 | 110 KTAS, 8000 lb: torque | 35.0 psi | ±7% | 28.5 | -18.5% | FAIL | TM Fig 7-6 sh 13 (read) |
| lvl.60.9500 | 60 KTAS, 9500 lb: torque | 23.5 psi | ±7% | 22.7 | -3.3% | pass | TM Fig 7-6 sh 13 (read) |
| lvl.90.9500 | 90 KTAS, 9500 lb: torque | 28.8 psi | ±7% | 25.3 | -12.2% | FAIL | TM Fig 7-6 sh 13 (read) |
| lvl.100.9500 | 100 KTAS, 9500 lb: torque | 32.8 psi | ±7% | 27.6 | -15.7% | FAIL | TM Fig 7-6 sh 13 (read) |
| lvl.110.9500 | 110 KTAS, 9500 lb: torque | 38.5 psi | ±7% | 30.7 | -20.1% | FAIL | TM Fig 7-6 sh 13 (read) |
| lvl.vbe.8000 | speed for least power (max R/C, max endurance), 8000 lb | 57.0 KTAS | ±8 | 60.0 | +3.00 | pass | TM Fig 7-6 sh 13 MAX R/C line (read) |
| lvl.vmax.shp | 123 KTAS, W/sigma 7400 lb, -8.7 C, 324 rpm: shaft power | 1140 shp | ±8% | 730 | -36.0% | FAIL | AEFA ADA125667 para 14 |
| lvl.vmax.ff | 123 KTAS, W/sigma 7400 lb, -8.7 C, 324 rpm: fuel flow | 714 lb/hr | ±8% | 532 | -25.4% | FAIL | AEFA ADA125667 para 14 |
| ff.hover.8000 | at the model's hover OGE power, 8000 lb (803 shp) | 588 lb/hr | ±6% | 575 | -2.3% | pass | AEFA ADA125667 Fig A fit |
| ff.cruise.8000 | at the model's 90 KTAS power, 8000 lb (502 shp) | 480 lb/hr | ±6% | 400 | -16.6% | FAIL | AEFA ADA125667 Fig A fit |
| climb.1200 | 1200 fpm climb at 60 KTAS, 7000 lb: torque above level flight | 14.6 psi | ±15% | 13.2 | -9.8% | pass | TM Fig 7-8 example (6000 lb: 12.5 psi), x W |
| auto.80.rod | autorotation 80 KIAS, 314 rotor rpm: rate of descent | 1725 fpm | ±10% | 1935 | +12.2% | FAIL | TM Fig 9-2.1 example |
| auto.80.glide | autorotation 80 KIAS, 314 rotor rpm: glide ratio | 4.50 :1 | ±10% | 4.19 | -6.9% | pass | TM Fig 9-2.1 example |
| der.h.Zw | hover: Zw heave damping | -0.385 1/s | ±30% | -0.247 | +35.9% | FAIL | H CR-3144 Tab V-3 case 122 |
| der.h.Mq | hover: Mq pitch damping | -0.190 1/s | ±30% | -0.296 | -55.6% | FAIL | H CR-3144 Tab V-3 case 122 |
| der.h.Lp | hover: L'p roll damping | -0.572 1/s | ±30% | -1.18 | -106.4% | FAIL | H CR-3144 Tab V-3 case 122 |
| der.h.Nr | hover: N'r yaw damping | -0.709 1/s | ±30% | -1.04 | -46.8% | FAIL | H CR-3144 Tab V-3 case 122 |
| der.h.Zdc | hover: Z per cm collective | -1.17 /s2/cm | ±30% | -0.961 | +18.1% | pass | H CR-3144 Tab V-3 case 122 |
| der.h.Mdb | hover: M per cm cyclic forward | -0.067 /s2/cm | ±30% | -0.066 | +1.0% | pass | H CR-3144 Tab V-3 case 122 |
| der.h.Lda | hover: L' per cm cyclic right | 0.222 /s2/cm | ±30% | 0.203 | -8.4% | pass | H CR-3144 Tab V-3 case 122 |
| der.h.Ndp | hover: N' per cm pedal (+ left) | -0.471 /s2/cm | ±30% | -0.439 | +6.9% | pass | H CR-3144 Tab V-3 case 122 |
| der.60.Zw | 60 kt: Zw heave damping | -0.876 1/s | ±30% | -0.864 | +1.4% | pass | H CR-3144 Tab V-3 case 126 |
| der.60.Mq | 60 kt: Mq pitch damping | -0.523 1/s | ±30% | -0.350 | +33.0% | FAIL | H CR-3144 Tab V-3 case 126 |
| der.60.Lp | 60 kt: L'p roll damping | -1.13 1/s | ±30% | -1.23 | -9.0% | pass | H CR-3144 Tab V-3 case 126 |
| der.60.Nr | 60 kt: N'r yaw damping | -1.28 1/s | ±30% | -1.74 | -35.7% | FAIL | H CR-3144 Tab V-3 case 126 |
| der.100.Zw | 100 kt: Zw heave damping | -0.996 1/s | ±30% | -0.991 | +0.5% | pass | H CR-3144 Tab V-3 case 128 |
| der.100.Mq | 100 kt: Mq pitch damping | -0.701 1/s | ±30% | -0.419 | +40.3% | FAIL | H CR-3144 Tab V-3 case 128 |
| der.100.Lp | 100 kt: L'p roll damping | -1.09 1/s | ±30% | -1.30 | -19.0% | pass | H CR-3144 Tab V-3 case 128 |
| der.100.Nr | 100 kt: N'r yaw damping | -1.71 1/s | ±30% | -2.12 | -24.5% | pass | H CR-3144 Tab V-3 case 128 |
| alt.hov.2000 | hover IGE 2 ft, 8500 lb, 2000 ft, -40 C: torque | 31.5 psi | ±5% | 33.5 | +6.3% | FAIL | TM Fig 7-3 sh 2 example |
| alt.tqa.10000 | max torque available (30 min), 10,000 ft, 15 C | 36.0 psi | ±6% | 68.7 | +90.9% | FAIL | TM Fig 7-2 example |
| alt.ceil.10600 | hover ceiling: 8500 lb at 2 ft, 10,600 ft, 10 C: torque available - required | 0.000 psi | ±2.5 | 35.3 | +35.26 | FAIL | TM Fig 7-3 sh 1 example |
| alt.cru.4000 | 100 KTAS, 9000 lb, 4000 ft, -30 C: torque | 41.2 psi | ±7% | 26.8 | -34.9% | FAIL | TM Fig 7-6 example |
| alt.ff.4000 | 100 KTAS, 9000 lb, 4000 ft, -30 C: fuel flow | 582 lb/hr | ±7% | 440 | -24.5% | FAIL | TM Fig 7-6 example |
| alt.cru.6000 | 100 KTAS, 9000 lb, 6000 ft, -30 C: torque | 40.2 psi | ±7% | 26.8 | -33.3% | FAIL | TM Fig 7-6 example |
| alt.ff.6000 | 100 KTAS, 9000 lb, 6000 ft, -30 C: fuel flow | 558 lb/hr | ±7% | 440 | -21.2% | FAIL | TM Fig 7-6 example |

(72 rows flown twice in 0.6 s)

### The failures, worst first, and their causes

1. **No atmosphere** (alt.tqa.10000 +91 %, alt.ceil.10600 +35 psi, alt.cru.4000 / 6000 -35 %, alt.ff.* -24 %,
   alt.hov.2000 +6 %). hueyfm.js:60 `const RHO = 1.225` everywhere, the tip Mach at a fixed 340 m/s
   (hueyfm.js:208), the fuselage, stabilizer and fin coefficients in N/(m/s)^2 at sea-level density (hueyfm.js:50,
   339-361), and the T53 delivers `P_MAX` (hueyfm.js:56, 1044 kW) at any altitude and temperature. The Huey hovers at
   10,600 ft with 35 psi to spare where the manual has it at its ceiling, and is untouched by a hot day. Not a defect
   of the port: the JS never modelled it (the game flies at sea level on a 1.3 km map).
2. **Level-flight power at speed too low** (lvl.110.9500 -20 %, lvl.100.* -15 %, lvl.90.* -11 %, AEFA's 123 KTAS point
   -36 % in shaft power). The model's parasite drag `FUS.D1` = 1.05 N/(m/s)^2 (hueyfm.js:50, Talbot) is an
   equivalent flat plate of 18.4 sq ft; the profile power has no compressibility worth the name (`0.25 *
   max(0, mtip - 0.89)^2`, hueyfm.js:209: at the advancing tip Mach of 0.92-0.96 of the AEFA point a NACA 0012 is
   past drag divergence). The power missing grows faster than V^3 (0.6 psi at 60 KTAS, 2.7 at 90, 6.5 at 110 for
   8000 lb): part flat plate, part advancing-tip compressibility.
3. **Rotor damping in the hover twice Heffley's** (der.h.Lp -1.18 against -0.57 /s, Mq -0.30 against -0.19,
   Nr -1.04 against -0.71) while the forward-flight Lp passes. The rate-flapping term `tf * p * 0.62`
   (hueyfm.js:222) plus a fixed `-600 * wb.x` roll damper (hueyfm.js:~345) give the same rotor damping at every speed;
   Heffley's hover damping is about half its forward-flight value. In forward flight Mq is 33-40 % low (the
   synchronized elevator / stabilizer contribution).
4. **Fuel flow at part power** (ff.cruise.8000 -17 %): `fuelFlow = 0.012 + gasP * SFC` (hueyfm.js:170) is linear in
   power, the T53's SFC rises steeply at part power (AEFA Fig A: 0.4933 + 2791 / SHP^1.4 lb/shp/hr).
5. **Autorotation rate of descent 12 % high** at 80 KIAS / 314 rpm (1935 against 1725 fpm), glide ratio 4.2 : 1
   against 4.5 (passes at 10 %).
6. trim.120.pitch: 0.7 deg nose up against 2.2 (1.5 deg off, at the edge).


## Current tables (head b59f9b6a): exact port and native

#### UH-1H (ngc_air::huey): port 49 / 76 pass, native 66 / 76

| id | condition | published | tol | port | diff | | native | diff | | source |
|---|---|---|---|---|---|---|---|---|---|---|
| trim.h.pitch | hover OGE: pitch attitude | 4.04 deg | ±1.5 | 4.22 | +0.18 | pass | 4.22 | +0.18 | pass | H CR-3144 Tab V-3 case 122 |
| trim.h.coll | hover OGE: collective, root pitch | 14.5 deg | ±1 | 15.3 | +0.84 | pass | 15.3 | +0.84 | pass | H CR-3144 Tab V-3 case 122 |
| trim.h.tr | hover OGE: tail rotor pitch | 6.44 deg | ±1.5 | 7.24 | +0.80 | pass | 7.24 | +0.80 | pass | H CR-3144 Tab V-3 case 122 |
| trim.h.roll | hover OGE: roll attitude (+ right) | -1.07 deg | ±1.5 | -1.11 | -0.04 | pass | -1.11 | -0.04 | pass | H CR-3144 Tab V-3 case 122 |
| trim.20.pitch | 20 kt level: pitch attitude | 3.70 deg | ±1.5 | 4.79 | +1.09 | pass | 4.78 | +1.08 | pass | H CR-3144 Tab V-3 case 124 |
| trim.20.coll | 20 kt level: collective, root pitch | 13.6 deg | ±1 | 14.3 | +0.71 | pass | 14.3 | +0.71 | pass | H CR-3144 Tab V-3 case 124 |
| trim.20.tr | 20 kt level: tail rotor pitch | 4.59 deg | ±1.5 | 5.26 | +0.67 | pass | 5.26 | +0.67 | pass | H CR-3144 Tab V-3 case 124 |
| trim.40.pitch | 40 kt level: pitch attitude | 4.15 deg | ±1.5 | 3.71 | -0.44 | pass | 3.65 | -0.50 | pass | H CR-3144 Tab V-3 case 125 |
| trim.40.coll | 40 kt level: collective, root pitch | 12.8 deg | ±1 | 13.2 | +0.47 | pass | 13.2 | +0.48 | pass | H CR-3144 Tab V-3 case 125 |
| trim.40.tr | 40 kt level: tail rotor pitch | 2.71 deg | ±1.5 | 2.83 | +0.12 | pass | 2.85 | +0.14 | pass | H CR-3144 Tab V-3 case 125 |
| trim.60.pitch | 60 kt level: pitch attitude | 3.91 deg | ±1.5 | 3.80 | -0.11 | pass | 3.66 | -0.25 | pass | H CR-3144 Tab V-3 case 126 |
| trim.60.coll | 60 kt level: collective, root pitch | 12.6 deg | ±1 | 12.9 | +0.34 | pass | 12.9 | +0.37 | pass | H CR-3144 Tab V-3 case 126 |
| trim.60.tr | 60 kt level: tail rotor pitch | 2.10 deg | ±1.5 | 1.92 | -0.18 | pass | 2.07 | -0.03 | pass | H CR-3144 Tab V-3 case 126 |
| trim.80.pitch | 80 kt level: pitch attitude | 3.56 deg | ±1.5 | 3.16 | -0.40 | pass | 2.91 | -0.65 | pass | H CR-3144 Tab V-3 case 127 |
| trim.80.coll | 80 kt level: collective, root pitch | 12.8 deg | ±1 | 13.0 | +0.18 | pass | 13.1 | +0.25 | pass | H CR-3144 Tab V-3 case 127 |
| trim.80.tr | 80 kt level: tail rotor pitch | 2.07 deg | ±1.5 | 1.61 | -0.46 | pass | 2.03 | -0.04 | pass | H CR-3144 Tab V-3 case 127 |
| trim.100.pitch | 100 kt level: pitch attitude | 3.02 deg | ±1.5 | 2.23 | -0.79 | pass | 1.83 | -1.19 | pass | H CR-3144 Tab V-3 case 128 |
| trim.100.coll | 100 kt level: collective, root pitch | 13.4 deg | ±1 | 13.4 | -0.03 | pass | 13.5 | +0.09 | pass | H CR-3144 Tab V-3 case 128 |
| trim.100.tr | 100 kt level: tail rotor pitch | 2.41 deg | ±1.5 | 1.63 | -0.78 | pass | 2.43 | +0.02 | pass | H CR-3144 Tab V-3 case 128 |
| trim.100.roll | 100 kt level: roll attitude (+ right) | -0.940 deg | ±1.5 | -1.03 | -0.09 | pass | -1.29 | -0.35 | pass | H CR-3144 Tab V-3 case 128 |
| trim.120.pitch | 120 kt level: pitch attitude | 2.22 deg | ±1.5 | 0.701 | -1.52 | FAIL | 0.119 | -2.10 | FAIL | H CR-3144 Tab V-3 case 129 |
| trim.120.coll | 120 kt level: collective, root pitch | 14.5 deg | ±1 | 14.1 | -0.36 | pass | 14.3 | -0.17 | pass | H CR-3144 Tab V-3 case 129 |
| trim.120.tr | 120 kt level: tail rotor pitch | 3.03 deg | ±1.5 | 1.92 | -1.11 | pass | 3.23 | +0.20 | pass | H CR-3144 Tab V-3 case 129 |
| hov.oge.7000 | hover OGE, 7000 lb: torque | 31.3 psi | ±5% | 31.3 | +0.1% | pass | 31.3 | +0.1% | pass | TM Fig 7-3 sh 2 (read) |
| hov.oge.8000 | hover OGE, 8000 lb: torque | 36.9 psi | ±5% | 36.5 | -1.1% | pass | 36.5 | -1.1% | pass | TM Fig 7-3 sh 2 (read) |
| hov.oge.9000 | hover OGE, 9000 lb: torque | 42.9 psi | ±5% | 42.1 | -1.9% | pass | 42.1 | -1.9% | pass | TM Fig 7-3 sh 2 (read) |
| hov.oge.9500 | hover OGE, 9500 lb: torque | 46.0 psi | ±5% | 45.0 | -2.1% | pass | 45.0 | -2.1% | pass | TM Fig 7-3 sh 2 (read) |
| hov.ige2.7000 | hover IGE 2 ft skid height, 7000 lb: torque | 25.8 psi | ±5% | 27.1 | +4.9% | pass | 27.1 | +4.9% | pass | TM Fig 7-3 sh 2 (read) |
| hov.ige2.8000 | hover IGE 2 ft skid height, 8000 lb: torque | 29.9 psi | ±5% | 31.3 | +4.5% | pass | 31.3 | +4.5% | pass | TM Fig 7-3 sh 2 (read) |
| hov.ige2.9000 | hover IGE 2 ft skid height, 9000 lb: torque | 34.3 psi | ±5% | 35.8 | +4.3% | pass | 35.8 | +4.3% | pass | TM Fig 7-3 sh 2 (read) |
| hov.ige2.9500 | hover IGE 2 ft skid height, 9500 lb: torque | 36.5 psi | ±5% | 38.2 | +4.6% | pass | 38.2 | +4.6% | pass | TM Fig 7-3 sh 2 (read) |
| hov.ige5.9000 | hover IGE 5 ft skid height, 9000 lb: torque | 36.9 psi | ±5% | 37.7 | +2.1% | pass | 37.7 | +2.1% | pass | TM Fig 7-3 sh 2 (read) |
| hov.ige10.9000 | hover IGE 10 ft skid height, 9000 lb: torque | 39.7 psi | ±5% | 39.4 | -0.8% | pass | 39.4 | -0.8% | pass | TM Fig 7-3 sh 2 (read) |
| lvl.60.8000 | 60 KTAS, 8000 lb: torque | 19.9 psi | ±7% | 19.3 | -3.2% | pass | 19.6 | -1.4% | pass | TM Fig 7-6 sh 13 (read) |
| lvl.90.8000 | 90 KTAS, 8000 lb: torque | 25.5 psi | ±7% | 22.8 | -10.8% | FAIL | 25.8 | +1.3% | pass | TM Fig 7-6 sh 13 (read) |
| lvl.100.8000 | 100 KTAS, 8000 lb: torque | 29.7 psi | ±7% | 25.3 | -14.9% | FAIL | 30.0 | +1.1% | pass | TM Fig 7-6 sh 13 (read) |
| lvl.110.8000 | 110 KTAS, 8000 lb: torque | 35.0 psi | ±7% | 28.5 | -18.5% | FAIL | 35.4 | +1.2% | pass | TM Fig 7-6 sh 13 (read) |
| lvl.60.9500 | 60 KTAS, 9500 lb: torque | 23.5 psi | ±7% | 22.7 | -3.3% | pass | 23.1 | -1.7% | pass | TM Fig 7-6 sh 13 (read) |
| lvl.90.9500 | 90 KTAS, 9500 lb: torque | 28.8 psi | ±7% | 25.3 | -12.2% | FAIL | 28.4 | -1.5% | pass | TM Fig 7-6 sh 13 (read) |
| lvl.100.9500 | 100 KTAS, 9500 lb: torque | 32.8 psi | ±7% | 27.6 | -15.7% | FAIL | 32.4 | -1.2% | pass | TM Fig 7-6 sh 13 (read) |
| lvl.110.9500 | 110 KTAS, 9500 lb: torque | 38.5 psi | ±7% | 30.7 | -20.1% | FAIL | 37.7 | -2.2% | pass | TM Fig 7-6 sh 13 (read) |
| lvl.vbe.8000 | speed for least power (max R/C, max endurance), 8000 lb | 57.0 KTAS | ±8 | 60.0 | +3.00 | pass | 55.0 | -2.00 | pass | TM Fig 7-6 sh 13 MAX R/C line (read) |
| lvl.vmax.shp | 123 KTAS, W/sigma 7400 lb, -8.7 C, 324 rpm: shaft power | 1140 shp | ±8% | 730 | -36.0% | FAIL | 1165 | +2.2% | pass | AEFA ADA125667 para 14 |
| lvl.vmax.ff | 123 KTAS, W/sigma 7400 lb, -8.7 C, 324 rpm: fuel flow | 714 lb/hr | ±8% | 532 | -25.4% | FAIL | 732 | +2.6% | pass | AEFA ADA125667 para 14 |
| ff.hover.8000 | at the model's hover OGE power, 8000 lb (803 shp) | 588 lb/hr | ±6% | 575 | -2.3% | pass | 598 | +1.6% | pass | AEFA ADA125667 Fig A fit |
| ff.cruise.8000 | at the model's 90 KTAS power, 8000 lb (502 shp) | 480 lb/hr | ±6% | 400 | -16.6% | FAIL | 528 | +1.6% | pass | AEFA ADA125667 Fig A fit |
| ff.flat.11000 | on the ground, 11,000 ft, 0 C, flat pitch, 324 rpm: fuel flow | 265 lb/hr | ±10% | 255 | -3.9% | pass | 280 | +5.7% | pass | TM Fig 7-9 example |
| ff.idle.11000 | on the ground, 11,000 ft, 0 C, engine idle: fuel flow | 223 lb/hr | ±10% | 110 | -50.8% | FAIL | 227 | +2.0% | pass | TM Fig 7-9 example |
| climb.1200 | 1200 fpm climb at 60 KTAS, 7000 lb: torque above level flight | 14.6 psi | ±15% | 13.2 | -9.8% | pass | 13.2 | -9.7% | pass | TM Fig 7-8 example (6000 lb: 12.5 psi), x W |
| auto.80.rod | autorotation 80 KIAS, 314 rotor rpm: rate of descent | 1725 fpm | ±10% | 1935 | +12.2% | FAIL | 2188 | +26.8% | FAIL | TM Fig 9-2.1 example |
| auto.80.glide | autorotation 80 KIAS, 314 rotor rpm: glide ratio | 4.50 :1 | ±10% | 4.19 | -6.9% | pass | 3.70 | -17.7% | FAIL | TM Fig 9-2.1 example |
| der.h.Zw | hover: Zw heave damping | -0.385 1/s | ±30% | -0.247 | +35.9% | FAIL | -0.246 | +36.0% | FAIL | H CR-3144 Tab V-3 case 122 |
| der.h.Mq | hover: Mq pitch damping | -0.190 1/s | ±30% | -0.296 | -55.6% | FAIL | -0.296 | -55.6% | FAIL | H CR-3144 Tab V-3 case 122 |
| der.h.Lp | hover: L'p roll damping | -0.572 1/s | ±30% | -1.18 | -106.4% | FAIL | -1.18 | -106.4% | FAIL | H CR-3144 Tab V-3 case 122 |
| der.h.Nr | hover: N'r yaw damping | -0.709 1/s | ±30% | -1.04 | -46.8% | FAIL | -1.04 | -46.9% | FAIL | H CR-3144 Tab V-3 case 122 |
| der.h.Zdc | hover: Z per cm collective | -1.17 /s2/cm | ±30% | -0.961 | +18.1% | pass | -0.951 | +19.0% | pass | H CR-3144 Tab V-3 case 122 |
| der.h.Mdb | hover: M per cm cyclic forward | -0.067 /s2/cm | ±30% | -0.066 | +1.0% | pass | -0.066 | +1.0% | pass | H CR-3144 Tab V-3 case 122 |
| der.h.Lda | hover: L' per cm cyclic right | 0.222 /s2/cm | ±30% | 0.203 | -8.4% | pass | 0.203 | -8.4% | pass | H CR-3144 Tab V-3 case 122 |
| der.h.Ndp | hover: N' per cm pedal (+ left) | -0.471 /s2/cm | ±30% | -0.439 | +6.9% | pass | -0.441 | +6.5% | pass | H CR-3144 Tab V-3 case 122 |
| der.60.Zw | 60 kt: Zw heave damping | -0.876 1/s | ±30% | -0.864 | +1.4% | pass | -0.863 | +1.4% | pass | H CR-3144 Tab V-3 case 126 |
| der.60.Mq | 60 kt: Mq pitch damping | -0.523 1/s | ±30% | -0.350 | +33.0% | FAIL | -0.351 | +32.9% | FAIL | H CR-3144 Tab V-3 case 126 |
| der.60.Lp | 60 kt: L'p roll damping | -1.13 1/s | ±30% | -1.23 | -9.0% | pass | -1.23 | -9.2% | pass | H CR-3144 Tab V-3 case 126 |
| der.60.Nr | 60 kt: N'r yaw damping | -1.28 1/s | ±30% | -1.74 | -35.7% | FAIL | -1.74 | -35.7% | FAIL | H CR-3144 Tab V-3 case 126 |
| der.100.Zw | 100 kt: Zw heave damping | -0.996 1/s | ±30% | -0.991 | +0.5% | pass | -0.982 | +1.4% | pass | H CR-3144 Tab V-3 case 128 |
| der.100.Mq | 100 kt: Mq pitch damping | -0.701 1/s | ±30% | -0.419 | +40.3% | FAIL | -0.422 | +39.8% | FAIL | H CR-3144 Tab V-3 case 128 |
| der.100.Lp | 100 kt: L'p roll damping | -1.09 1/s | ±30% | -1.30 | -19.0% | pass | -1.31 | -20.4% | pass | H CR-3144 Tab V-3 case 128 |
| der.100.Nr | 100 kt: N'r yaw damping | -1.71 1/s | ±30% | -2.12 | -24.5% | pass | -2.12 | -24.5% | pass | H CR-3144 Tab V-3 case 128 |
| alt.hov.2000 | hover IGE 2 ft, 8500 lb, 2000 ft, -40 C: torque required (chart 31.5 + cold correction 2.2) | 33.7 psi | ±5% | 33.5 | -0.7% | pass | 33.6 | -0.4% | pass | TM Fig 7-3 sh 2 example |
| alt.hov.6000 | hover OGE, 8000 lb, 6000 ft, 15 C: torque | 39.6 psi | ±5% | 36.5 | -7.8% | FAIL | 38.6 | -2.6% | pass | TM Fig 7-3 sh 2 (read) |
| alt.hov.10000 | hover OGE, 7000 lb, 10000 ft, 0 C: torque | 34.8 psi | ±5% | 31.3 | -9.9% | FAIL | 33.5 | -3.6% | pass | TM Fig 7-3 sh 2 (read) |
| alt.tqa.10000 | max torque available (30 min), 10,000 ft, 15 C | 36.0 psi | ±6% | 68.7 | +90.9% | FAIL | 36.2 | +0.6% | pass | TM Fig 7-2 example |
| alt.ceil.10600 | hover ceiling: 8500 lb at 2 ft, 10,600 ft, 10 C: torque available - required | 0.000 psi | ±2.5 | 35.3 | +35.26 | FAIL | -2.07 | -2.07 | pass | TM Fig 7-3 sh 1 example |
| alt.cru.4000 | 100 KTAS, 9000 lb, 4000 ft, -30 C: torque | 41.2 psi | ±7% | 26.8 | -34.9% | FAIL | 43.8 | +6.2% | pass | TM Fig 7-6 example |
| alt.ff.4000 | 100 KTAS, 9000 lb, 4000 ft, -30 C: fuel flow | 582 lb/hr | ±7% | 440 | -24.5% | FAIL | 601 | +3.2% | pass | TM Fig 7-6 example |
| alt.cru.6000 | 100 KTAS, 9000 lb, 6000 ft, -30 C: torque | 40.2 psi | ±7% | 26.8 | -33.3% | FAIL | 41.7 | +3.8% | pass | TM Fig 7-6 example |
| alt.ff.6000 | 100 KTAS, 9000 lb, 6000 ft, -30 C: fuel flow | 558 lb/hr | ±7% | 440 | -21.2% | FAIL | 569 | +2.0% | pass | TM Fig 7-6 example |

(76 rows flown twice in 0.7 s)

#### F/A-18A (ngc_air::jet on the airframe): port 2 / 7 pass, native 2 / 7

| id | condition | published | tol | port | diff | | native | diff | | source |
|---|---|---|---|---|---|---|---|---|---|---|
| f18.togw | takeoff weight, full internal fuel, gun, missiles (model: 2 AIM-9, no AIM-7) | 37000 lb | ±5% | 29595 | -20.0% | FAIL | 29595 | -20.0% | FAIL | NFM Fig 1-1 |
| f18.app.32k | approach, gear + flaps FULL, 32,000 lb, AoA 8.1 deg: speed | 135 KCAS | ±4% | 138 | +2.5% | pass | 142 | +5.0% | FAIL | NFM Fig 11-27 sample |
| f18.aoa.160 | gear down, flaps HALF, 160 KCAS, 35,000 lb: angle of attack | 6.50 deg | ±1 | 8.97 | +2.47 | FAIL | 12.9 | +6.40 | FAIL | NFM Fig 11-7 sample |
| f18.to.roll | ground run to liftoff | 2400 ft | ±12% | 591 | -75.4% | FAIL | 2009 | -16.3% | FAIL | NFM Fig 11-14 sample |
| f18.to.speed | takeoff speed | 158 KCAS | ±6% | 180 | +13.7% | FAIL | 167 | +5.7% | pass | NFM Fig 11-14 sample |
| f18.hold.ff | 230 KCAS, 17,500 ft, 32,000 lb: total fuel flow | 3600 lb/hr | ±15% | 7093 | +97.0% | FAIL | 5722 | +58.9% | FAIL | NFM Sec VI (holding) |
| f18.hold.v | speed of least fuel flow, 17,500 ft, 32,000 lb | 230 KCAS | ±25 | 220 | -10.00 | pass | 220 | -10.00 | pass | NFM Sec VI (holding: 220-240) |

(7 rows flown twice in 0.3 s)

#### F-14A (ngc_air::tomcat on the airframe): port 12 / 12 pass

| id | condition | published | tol | port | diff | | source |
|---|---|---|---|---|---|---|---|
| f14.sw.30 | Mach 0.3: wing sweep (the CADC's forward limit) | 20.0 deg | ±5 | 20.0 | +0.00 | pass | 14A Sec I emergency sweep schedule (U) |
| f14.sw.60 | Mach 0.6: wing sweep (the CADC's forward limit) | 25.0 deg | ±5 | 23.3 | -1.67 | pass | 14A Sec I emergency sweep schedule (U) |
| f14.sw.75 | Mach 0.75: wing sweep (the CADC's forward limit) | 40.0 deg | ±5 | 37.5 | -2.50 | pass | 14A Sec I emergency sweep schedule (U) |
| f14.sw.85 | Mach 0.85: wing sweep (the CADC's forward limit) | 50.0 deg | ±5 | 55.0 | +5.00 | pass | 14A Sec I emergency sweep schedule (U) |
| f14.sw.95 | Mach 0.95: wing sweep (the CADC's forward limit) | 60.0 deg | ±5 | 64.0 | +4.00 | pass | 14A Sec I emergency sweep schedule (U) |
| f14.sw.120 | Mach 1.2: wing sweep (the CADC's forward limit) | 68.0 deg | ±5 | 68.0 | +0.00 | pass | 14A Sec I emergency sweep schedule (U) |
| f14.w4000 | weight with 4000 lb of fuel (test aircraft, instrumented) | 48531 lb | ±10% | 44417 | -8.5% | pass | TM81972 Table I |
| f14.ixx | Ixx at 20 deg sweep | 89647 kg m2 | ±15% | 78000 | -13.0% | pass | TM81972 Table I |
| f14.iyy | Iyy at 20 deg sweep | 360217 kg m2 | ±15% | 330000 | -8.4% | pass | TM81972 Table I |
| f14.izz | Izz at 20 deg sweep | 444288 kg m2 | ±15% | 395000 | -11.1% | pass | TM81972 Table I |
| f14.span20 | span at 20 deg sweep | 19.6 m | ±2% | 19.5 | -0.1% | pass | TM81972 Table I |
| f14.area | wing reference area | 52.5 m2 | ±2% | 52.5 | -0.0% | pass | TM81972 Table I |

(12 rows flown twice in 0.0 s)


## The UH-1H native options (huey::Tune), one cause each

| commit | option | cause (JS line) | source of the cure | rows fixed (native before -> after) |
|---|---|---|---|---|
| be30e57c | `air`, `airframe_sigma` | no atmosphere: `RHO = 1.225` (hueyfm.js:60), airframe coefficients at sea level (:50, :339-361) | ISA | alt.hov.2000 |
| 675fee65 | `power` 0.77, `lapse`, `lapse_theta` -1.4 | T53 gives `P_MAX` everywhere (:56) | TM Fig 7-2 (example 10,000 ft / 15 C = 36.0 psi; referred power goes with delta, checked on the chart) | alt.tqa.10000 68.9 -> 36.2 psi, alt.ceil.10600 +32 -> -2.1 psi, alt.hov.6000 / 10000 |
| aa00ca7d | `d1` (20 sq ft), `mach_k` 0.5, `mach_dd` 0.78 | 18.4 sq ft flat plate (Talbot, :50), drag rise from tip Mach 0.89 at 340 m/s (:208-209) | USAAEFA ADA125667 (~20 sq ft); fitted on TM Fig 7-6 sheet 13 at 8000 lb, rms 1.3 % | the 6 level-flight rows at speed, AEFA's 123 KTAS point (730 -> 1165 shp, published 1140), the -30 C cruise examples (-35 % -> +6 / +4 %) |
| 59cecc67 | `t53_fuel` | fuel flow linear in power, no altitude (:170) | USAAEFA Fig A SFC fit, TM Fig 7-9 idle | ff.cruise, ff.idle (103 -> 227 lb/hr), lvl.vmax.ff, alt.ff.* |

One row the port passes fails natively: **auto.80.glide** (4.19 -> 3.70 : 1, published 4.5). The port's autorotation
is already 12 % heavy (1935 fpm against 1725 at 80 KIAS / 314 rpm) and passed the glide ratio only because its drag
was too low. Measured: the model's autorotation needs ~10 % more power than its own level flight at the same speed
(the real aircraft ~9 % less: no tail-rotor and transmission load); removing Talbot's vertical crossflow drag
(`D3 w|w|`, hueyfm.js:339) recovers ~280 fpm of the 460 fpm excess, the rest is in the rotor. Not cured: no data
separates the two, and a fit to the one autorotation figure would be tuning by eye.

## What the program should pass, and what a pilot will feel

- **UH-1H**: `huey.tune = Tune::native(Air::standard(alt_m, 0.0))` each frame (or `Air::isa(pressure_alt_ft,
  oat_c)` with weather). Felt: fast cruise needs ~5 psi more torque (110 kt at 8000 lb: 35 psi, so 50 psi tops out
  near the real VNE rather than past it); power falls with height and heat (36 psi available at 10,000 ft instead of
  69: a loaded Huey cannot hover high); more fuel burnt in cruise and at idle; on a cold day the advancing tip's
  compressibility costs power at speed. Not to change without the user flying it: the hover damping (half of it
  would make the Huey twitchier in the hover than he knows), the autorotation.
- **F/A-18A, F-14A**: `airframe.tune = AfTune::native()` with `Airframe::new(params, 9.81)` puts the jets at real
  scale. The orchestrator's decision (real scale or not) comes first; with it, the deck's catapult end speed
  (`DeckOps::cat_v`, a true speed: 38 m/s in the game's air ~ 148 KEAS) must double, and the ground-contact damage
  thresholds, which are true speeds tuned to half-speed jets, must be revisited: a native takeoff rotated with full
  aft stick at 160 KEAS is a crash (the tail strike at real ground speed), so the bench rotates to 10 deg.

### What real speeds mean for the world (the decision)

The zone is 5.12 km across. At 350 KEAS at low level the Hornet crosses it in 57 s in the game's air and in 28 s
for real; at Mach 0.8 at 20,000 ft in 20 s. A 6 g turn at 350 KEAS has a radius of ~150 m in the game's air and
~560 m for real. A carrier pattern (break at 300-350 kt, downwind 1.1-1.5 nm abeam, a 180 deg turn at ~140 kt and
25-30 deg of bank: radius ~900 m real against ~260 m now, a 0.75 nm final) is 5-6 km long: about the whole zone.
On approach the jet closes the deck at 69 m/s instead of 35, so the wires and the LSO calls come twice as fast.
F-14A the same within 10 %.

### The jets' gear (the models' agent's question)

Static deflection on the springs: Hornet mains ~0.10-0.12 m (K 480 kN/m each, ~85 % of 13-15 t at g 9.0), nose
~0.06-0.07 m; at g 9.81 9 % more. If the contact points (`GEAR`, wheel bottoms) sit on the drawings' static ground
line, the static deflection is counted twice. The geometry should move, not the springs: put the wheel bottoms at
the extended position (the static line lowered by the static deflection at a typical weight), keep `K` / `DAMP`
(the touchdown and the deck's feel). `REST_H` then follows from the new points. Not changed here (the models are
another agent's and `HORNET.GEAR` is a golden-pinned constant of the port: a native gear set would be a new option).

## Costs

`cargo run --release -p ngc-air --example validate --cost` (load 6.8 on this machine, eleven agents running): one
1/60 s step (four substeps): UH-1H 2.46 us port / 2.56 native; F/A-18A 1.32 / 1.30; F-14A 1.92 / 1.83. The native
options cost nothing measurable (one powf a substep for the lapse and the fuel flow).

## Native departures

- **UH-1H atmosphere, power, drag, Mach, fuel** (huey::Tune::native): the JS flies at ISA sea level, a T53 without
  lapse, 18.4 sq ft, drag rise from M 0.89, linear fuel flow; the native set as in the table above. Back to the JS:
  `Tune::source()` (the default), each field also alone.
- **Jets in real air** (airframe::AfTune::native): the JS's 4x-density air with sound at 170 m/s; native ISA. Back:
  `AfTune::source()` (the default).

## Improvements

Made: a rerunnable validation bench with cited published figures (95 rows over three aircraft) and the UH-1H's
native set (+17 rows over the port). Seen and not done:
- **UH-1H autorotation**: find the 10 % rotor excess (the 1.12 induced factor applied in the windmill state and the
  H-force counted both as drag and in the 4.65 mu^2 profile term are the suspects; the TM's Fig 9-2 chart gives the
  whole rate-of-descent curve to fit against, read at five speeds).
- **UH-1H hover damping**: Heffley's hover Lp is half the model's; the rate-flapping gain `0.62` and the fixed
  `-600 wb.x` damper are the levers; needs the user flying it before and after.
- **F/A-18A**: internal fuel (`FUEL_MAX` 2720 kg; NFM Fig 1-1 implies ~10,500 lb), flap / LEF lift in the landing
  configurations (AoA 9-13 deg where the NFM has 6.5 at 160 KCAS half flaps; on-speed 142 KEAS native against 135),
  then the NFM Section XI charts (stall speeds Fig 11-6, approach speed Fig 11-27 across weights, takeoff Fig 11-14,
  bingo / descent): a day's work with the chart reader.
- **F-14A**: no flown row from an open source yet; NASA TM-81972 gives the approach configuration and AoA bias, the
  NASA high-alpha and spin reports (archive.org) the departure behaviour.
- **CH-46E, C-130, SR-71**: no rows; their models keep their own air (c130.rs, sr71.rs) and need the same real-air
  option as the jets for any validation in real air.

## What was not verified

The chart reading is by pixel runs and visual curve identification (stated per row); the Heffley derivatives are
compared with the stabilizer bar held and the airframe held (quasi-static), which is how the bench defines them; the
native options are not flown by a person and not tried in the program (it does not build on Linux).
