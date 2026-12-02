# Findings: ngc/native-dyn1 (the new units move: AH-1T flight model, LVTP-7 drive, PBR boat)

Brief: docs/ngc1980/native-briefs/dyn1.md. Branch ngc/native-dyn1 from ngc/native 2083abef.

### State (rewritten at every commit)
- Done and committed: (1) the AH-1T (`ngc_air::ah1t`, bench `validate ah1t` 37 / 40, tests/ah1t.rs,
  `rounds::AH1T_ARMAMENT`) a9ac874a; (2) the LVTP-7 (`ngc_ground::lvtp7`, bench `--example lvtp7` 9 / 10,
  tests/lvtp7.rs) 48fc5843; (3) the PBR Mk II (`ngc_naval::pbr`, bench `--example pbr` 5 / 5, tests/pbr.rs) and (4)
  "For the program's agent", Native departures, Improvements, Public items: this commit. fmt and clippy clean for the
  three crates; their tests green (ngc-air 131, ngc-ground 51, ngc-naval 33 passed).
- In progress: nothing uncommitted. The goldens air/, ground/, naval/ are run at the end (result in the report).
- Next (a successor): the Improvements list below, worst first: the AH-1T's autorotation drag, the LVTP-7's bow-down
  trim, a host for the PBR in the program.
- Do not trip over: examples/validate/ah1t.rs is compiled by tests/ah1t.rs, examples/lvtp7.rs by tests/lvtp7.rs and
  examples/pbr.rs by tests/pbr.rs (#[path]); the ground and naval benches include ngc-air's examples/validate/table.rs
  by path. FIT / AUTO / TRACE env vars and the `ah1t-dbg`, `ah1t-curve`, `--beach`, `--grade` modes are tuning aids.

## AH-1T SeaCobra: `ngc_air::ah1t` (a native unit, no JS source)

**Module and API.** `native/crates/ngc-air/src/ah1t.rs`. `Ah1tSim::new(grav, Tune)`, `reset(pos, yaw, landed, rpm)`,
`step(dt, &huey::Ctl, &huey::Env) -> Option<huey::EventKind>`: the Huey's host interface unchanged (collective,
cyclic, pedals, throttle, starter, beep, the ground / water / deck / damage callbacks, the same event kinds).
Her own: `throttles: Option<[f64; 2]>` (two throttles; None = both on `Ctl::throttle`), `engine_fail: [bool; 2]`,
`scas: Scas { on: [pitch, roll, yaw], gain, authority }`, `Tune { air, f_clean, f_tow, stores, mach_k, mach_dd, cd0 }`
(`Tune::new(Air, Stores)` is the validated set), `Stores::{Clean, Tow8, Rockets}`, `set_gross_lb` / `gross_lb`.
Read-outs for a HUD: `torque` (%Q, twin needle), `torque_sec` (each section, single-engine scale), `n1` (Ng each),
`rpm()` (Nr), `ias` (KIAS from the tune's air), `alt`, `nz`, `slip`, `vib`, `stall`, `vrs`, `low_rpm`,
`overtorque_s`, `fuel_flow`, `fuel_kg`, `scas_out`, `landed`, `agl`, `attitude()`, `heading()`. Free functions:
`power_available_int(&Air)`, `power_available_mcp(&Air)`, `t400_fuel_lbh(shp, &Air)`; `Q_NM_100`; the figures in
`ah1t::fig` (each with its source).

**Twins** (same equations, own constants; huey.rs untouched): `main_rotor` = `HueySim::main_rotor` without the
stabilizer bar (one sign corrected: see Native departures); `tail_rotor` = `HueySim::tail_rotor`; `drivetrain` =
`HueySim::drivetrain` with two power sections (each its own Ng, start, flame-out, throttle) on one governor and a
combining gearbox; `sub` = `HueySim::sub` plus two stub-wing halves in the rotor's wash and the SCAS; `contact`,
`rotor_strike` = the Huey's with her skids. Called as they are: `huey::inflow_target`, `huey::vrs_level`, `huey::Air`.

**Sources.** NAVAIR 01-H1AAB-1 (OCR text; fig. 11-13 sheet 4 read from the page image); the AH-1G's data in NASA
CR-3144 Table IV-1 / Figs. IV-2, IV-3 for what the T's manual does not print (SOURCES.md, dyn1 rows).

**Validation** (`cd native && cargo run --release -j 4 -p ngc-air --example validate ah1t [--md]`; 40 rows flown in
~1.3 s; tolerances: chart examples printed in the text ±5 %, chart reads ±6 kt (the scale is 3 px / kt, the curves
2-3 px thick), the climb chart's times ±15-20 %, speeds that are "approximately" in the text ±10-12 kt; rows marked
"fitted here" are the fits, every other row is held out):

#### AH-1T (ngc_air::ah1t, a native unit: one model): 37 / 40 pass

| id | condition | published | tol | model | diff | | source |
|---|---|---|---|---|---|---|---|
| hov.oge.4000 | hover OGE, 12,700 lb, 4000 ft std: torque | 81.5 %Q | ±5% | 82.0 | +0.6% | pass | N fig 11-8 example |
| hov.hw10.4000 | hover OGE, 10 kt headwind, same: torque | 75.5 %Q | ±5% | 78.8 | +4.4% | pass | N fig 11-8 example |
| hov.hw10.d | torque saved by a 10 kt headwind | 6.00 %Q | ±2.5 | 3.15 | -2.85 | FAIL | N fig 11-8 example |
| hov.ff.4000 | hover OGE, same: fuel flow | 996 lb/hr | ±6% | 998 | +0.2% | pass | N fig 11-16 example |
| hov.gwmax.4000 | max gross weight to hover OGE, 4000 ft std, intermediate power (power law fitted here) | 12700 lb | ±4% | 12748 | +0.4% | pass | N fig 11-7 example |
| eng.mcp.4000s | maximum continuous torque available, 4000 ft std (fitted here) | 70.0 %Q | ±3% | 70.6 | +0.8% | pass | N fig 11-5 example |
| eng.mcp.0 | max continuous torque, 0 ft, 0 C (table, OAT -10..+10 C) | 85.0 %Q | ±4% | 84.9 | -0.1% | pass | N fig 11-13 sh 4 table |
| eng.mcp.2000 | max continuous torque, 2000 ft, 0 C (table, OAT -10..+10 C) | 82.4 %Q | ±4% | 84.1 | +2.1% | pass | N fig 11-13 sh 4 table |
| eng.mcp.4000 | max continuous torque, 4000 ft, 0 C (table, OAT -10..+10 C) | 75.3 %Q | ±4% | 75.9 | +0.8% | pass | N fig 11-13 sh 4 table |
| eng.mcp.6000 | max continuous torque, 6000 ft, 0 C (table, OAT -10..+10 C) | 68.5 %Q | ±4% | 68.3 | -0.2% | pass | N fig 11-13 sh 4 table |
| eng.mcp.8000 | max continuous torque, 8000 ft, 0 C (table, OAT -10..+10 C) | 61.9 %Q | ±4% | 61.4 | -0.7% | pass | N fig 11-13 sh 4 table |
| eng.mcp.10000 | max continuous torque, 10000 ft, 0 C (table, OAT -10..+10 C) | 55.6 %Q | ±4% | 55.2 | -0.8% | pass | N fig 11-13 sh 4 table |
| eng.mcp.12000 | max continuous torque, 12000 ft, 0 C (table, OAT -10..+10 C) | 49.9 %Q | ±4% | 49.4 | -0.9% | pass | N fig 11-13 sh 4 table |
| ff.55.4000 | fuel flow at 55 %Q, 4000 ft, 0 C, twin | 750 lb/hr | ±5% | 753 | +0.4% | pass | N fig 11-6 example |
| ff.mcp.0 | fuel flow at max continuous (85 %Q), 0 ft, 0 C | 1052 lb/hr | ±5% | 1058 | +0.5% | pass | N fig 11-13 sh 4 table |
| ff.mcp.2000 | fuel flow at max continuous (82.4 %Q), 2000 ft, 0 C | 1019 lb/hr | ±5% | 1013 | -0.6% | pass | N fig 11-13 sh 4 table |
| ff.mcp.4000 | fuel flow at max continuous (75.3 %Q), 4000 ft, 0 C (fitted here) | 934 lb/hr | ±5% | 930 | -0.4% | pass | N fig 11-13 sh 4 table |
| ff.mcp.8000 | fuel flow at max continuous (61.9 %Q), 8000 ft, 0 C | 787 lb/hr | ±5% | 775 | -1.5% | pass | N fig 11-13 sh 4 table |
| ff.mcp.12000 | fuel flow at max continuous (49.9 %Q), 12000 ft, 0 C | 653 lb/hr | ±5% | 636 | -2.5% | pass | N fig 11-13 sh 4 table |
| ff.single | single engine: 37 %Q = shp (gauge scale) | 750 shp | ±1% | 750 | +0.0% | pass | N fig 11-3 example |
| lvl.mcp.cl.0 | max continuous (85 %Q), clean, 12,700 lb, 0 ft, 0 C: speed | 154 KCAS | ±6 | 153 | -1.02 | pass | N fig 11-13 sh 4 (read) |
| lvl.mcp.cl.4000 | max continuous (75.3 %Q), clean, 12,700 lb, 4000 ft, 0 C: speed (f_clean fitted here) | 141 KCAS | ±6 | 141 | -0.07 | pass | N fig 11-13 sh 4 (read) |
| lvl.mcp.cl.8000 | max continuous (61.9 %Q), clean, 12,700 lb, 8000 ft, 0 C: speed | 121 KCAS | ±6 | 123 | +2.21 | pass | N fig 11-13 sh 4 (read) |
| lvl.mcp.tow.4000 | max continuous (75.3 %Q), 8 TOW, 12,700 lb, 4000 ft, 0 C: speed (f_tow fitted here) | 131 KCAS | ±6 | 131 | -0.07 | pass | N fig 11-13 sh 4 example |
| lvl.br.4000 | best range 122 KCAS, 8 TOW, 12,700 lb, 4000 ft std: torque | 66.0 %Q | ±7% | 64.6 | -2.2% | pass | N fig 11-11 example |
| lvl.br.ff | same: fuel flow | 842 lb/hr | ±7% | 852 | +1.2% | pass | N fig 11-11 example |
| lvl.end.4000 | max endurance 70 KCAS, 12,700 lb, 4000 ft std: torque | 40.0 %Q | ±8% | 41.5 | +3.7% | pass | N fig 11-15 example |
| lvl.end.ff | same: fuel flow | 626 lb/hr | ±7% | 651 | +4.0% | pass | N fig 11-15 example |
| lvl.vbe.4000 | speed for least power (max endurance), 12,700 lb, 4000 ft std | 70.0 KCAS | ±10 | 70.7 | +0.68 | pass | N fig 11-15 example |
| se.min | one engine (intermediate), 12,000 lb, 8 TOW, 2000 ft, +11 C: least speed | 44.6 KCAS | ±10 | 44.6 | -0.02 | pass | N fig 11-24 example |
| se.max | same: greatest speed | 88.1 KCAS | ±10 | 93.0 | +4.88 | pass | N fig 11-24 example |
| clb.0-4000 | time to climb SL-4000 ft, 12,700 lb, std, intermediate (<= 100 %Q), 70 KCAS | 1.50 min | ±20% | 2.01 | +34.1% | FAIL | N fig 11-9 example |
| clb.0-10000 | time to climb SL-10,000 ft, same | 5.90 min | ±15% | 6.13 | +3.9% | pass | N fig 11-9 example |
| clb.ceiling | service ceiling (100 fpm), 13,000 lb, -5 C, max continuous | 12000 ft | ±1000 | 12709 | +708.76 | pass | N fig 11-10 example |
| turn.97.15 | 97 KTAS, 15 deg bank, level, balanced: turn rate | 3.00 deg/s | ±0.3 | 3.04 | +0.04 | pass | N fig 11-26 example |
| auto.vmin | speed for least rate of descent, average weight (11,000 lb) | 65.0 KIAS | ±10 | 60.0 | -5.00 | pass | N 3-16, 5-x |
| auto.vglide | best glide speed, same | 110 KIAS | ±12 | 80.0 | -30.00 | FAIL | N 3-16, 5-x |
| auto.overspeed | power off, collective full down, 13,500 lb, 80 KCAS: Nr exceeds the 105 % limit | 105 % Nr | >= | 115 | +9.80 | pass | N 4-9 (gross weight) |
| dive.slope | power dive at max continuous, 20 kt above Vh, 12,700 lb, 8 TOW: descent per 10 kt | 1000 fpm | ±30% | 741 | -25.9% | pass | N 4-x power dives |
| nz.pull.10000 | pull at 120 KIAS, 10,000 lb: 0.6 aft stick + 0.15 collective, 3 s: peak load factor (cleared to 3.5 g) | 3.50 g | >= | 4.77 | +1.27 | pass | N 1-71 fig 1-40 |

(40 rows flown in 1.0 s)

**The fits (four constants, each on one published point; nothing else tuned):** `cd0` 0.0103 (the UH-1H's 0.0072
gave the hover 6 % low and the endurance bucket 10 % low; fitted on the hover OGE example, the bucket then +3.7 %
held out); `f_clean` 12.5 sq ft and `mach_dd` 0.80 (fitted on fig. 11-13 sheet 4's clean line at 4000 ft and sea
level; 8000 ft held out, +2 kt); `f_tow` 8.0 sq ft (fitted on the 8-TOW example, 131 KCAS; the best-range point,
its fuel flow, the single-engine speeds, the dive and the ceiling held out). The engine: power available as
delta^1.4 theta^-2.83 through the 4000 ft standard-day examples (intermediate 81.5 %Q from the hover-weight
example, max continuous 70 %Q from fig. 11-5's), the theta exponent being the manual's "1 % per deg C" (3-1); the
whole fig. 11-13 table (0-12,000 ft) held out within 2.1 %. Fuel flow: referred fuel flow linear in referred power
through two 4000 ft points (40 %Q 626 lb/hr, 75.3 %Q 934 lb/hr); every other fuel row held out within 2.5 %.

**The three failures and their causes.**
- `hov.hw10.d` (6 %Q saved by a 10 kt headwind; model 3.2): uniform-inflow momentum theory (the Huey's
  `inflow_target`) gives ~2.5 %Q at 10 kt; the rest of the real saving is the wake leaving the fuselage and wings
  and the tail rotor's gain, which the Huey's wake fade (`sstep(4, 18, V)`) does not start until higher speed. The
  hover with the headwind itself passes (+4.4 %).
- `clb.0-4000` (1.5 min; model 2.0): the chart's climb speed and power are not printed; at 70 KCAS (the least-power
  speed) and intermediate power within 100 %Q she climbs ~2000 fpm at sea level where the chart's average to 4000 ft
  is 2667 fpm, but she reaches 10,000 ft in 6.1 min against 5.9 (passes): the chart's low part is faster than the
  model can be at that power. Not tuned: no figure separates the speed from the power.
- `auto.vglide` (best glide 110 KIAS; model 80): above ~90 KCAS the rotor sits on the collective's pitch stop and
  its speed falls (the manual's own fig. 4-3: "rotor rpm decreases above 60 to 80 KIAS"), and the descent grows
  steep: the fuselage's crossflow drag (Talbot's D3 w|w|, the term fm-audit found 280 fpm heavy in the UH-1H's
  autorotation) and the stub wings at 14 deg incidence stalled in the steep descent. The least-descent speed passes
  (60 against 65 KIAS). Cure (later): the crossflow drag and the wing's post-stall drag from data.

**Estimated (no figure in an open source read; each says so in `ah1t::fig`).** 100 % Nr = 300 rpm (the manual
prints percent only: fig. 1-37; the roster's Bell 214 estimate; ADA054297, ADA138179 and a web search gave nothing):
it sets the tip speed, so the profile drag (`cd0`) and the drag rise (`mach_dd`) are fitted to it; a different rpm
would move those fits, not the rows. Blade twist, shaft tilt (5 deg, the UH-1H's: the AH-1G's "zero" left her
needing full forward cyclic in cruise), Lock number, rotor inertia, the collective's span (17 deg from the
manual's 6.75 deg floor), the tail rotor's ratio (the AH-1G's tip speed), the CG (from the AH-1G's stations), the
inertias (the AH-1G's scaled by mass and length), the wing's incidence (14 deg as the OCR of CR-3144 reads it), the
elevator's rigging (`SE_RIG` 0.10 rad on the UH-1H's synchronized table: keeps the cyclic within ±0.4 of centre
from the hover to 160 kt), the SCAS gains, the T400's spool and governor dynamics (the T53's), the skids'
stiffness. The SCAS's authority (±12.5 %) and lags (0.08 / 0.05 s) are the AH-1G's.

**Characteristics a pilot will feel** (from the bench): she cruises nose-low (pitch -1.5 deg at 122 kt, -5 deg at
160 kt), the cyclic near centre; balanced flight in a turn needs ~13 deg of sideslip at 97 kt (the tail rotor's side
force against a slim fuselage: the turn rate is right when the ball is centred); full-down collective at 13,500 lb
overspeeds the rotor to 115 % in autorotation (the manual's warning); a pull of 0.6 aft stick with 0.15 collective
at 120 KIAS, 10,000 lb reaches 4.8 g in 3 s (cleared to 3.5: the limit is the pilot's to keep); one engine holds the
bucket (70 kt) at 11,000 lb but not the hover; the SCAS damps pitch, roll and yaw (each channel switchable).

**Her weapons** (`ngc_air::rounds::AH1T_ARMAMENT`, `Mount`): the M197 (650 rounds a minute, 750 rounds, ±110 deg,
-50 deg; fires `Ball::M56`, the M61A1's M50-series 20 mm), two LAU-61/A (19 x `Ball::Ffar`) and two LAU-68/A (7 x)
at `ah1tmodel::stations()`. On `Scale::Source` a native unit has no arcade twin: the war gives her the rules of the
craft she stands in for (the gunship's: hueygame's weapons) until a native rule is written.

## LVTP-7: `ngc_ground::lvtp7` (a native unit, no JS source)

**Module and API.** `native/crates/ngc-ground/src/lvtp7.rs`. `lvtp7::spec() -> TrackSpec` (her figures in
`lvtp7::fig`, each with its source); `Lvtp7::new()`, `v.sim` (the ported `armor::trackfm::TrackSim`: `reset(x, z,
yaw, env, &ResetOpts)`, its `out`, `eng`, `water`, `load`, `events`), `v.step(dt, &trackfm::Ctl, WaterCtl, &mut dyn
TrackEnv)`; `WaterCtl { jets, steer, reverse }`; read-outs `fwd_speed()`, `rpm()`, `jet_thrust`, `pump_torque`,
`freeboard_bow` / `freeboard_stern` (afloat), and everything `TrackSim` reports.

**On land and in the water she IS the port**: `TrackSim` called as it is (trackfm.js's hull, torsion-bar roadwheels,
track envelope, soils, diesel, converter, transmission, buoyancy columns, water drag, tracks paddling, ingress) with
her `TrackSpec` (the twin of params.rs `m113a2()`, every figure hers). Added around it, native: the two water jets (a
pump load K w^2 on the engine shaft each 1/240 s substep; the thrust from the pump's power by momentum, rho A vj (vj -
V) with 0.5 rho A vj (vj^2 - V^2) = eta P, applied with `TrackSim::impulse` at the outlets), the steering buckets (one
jet deflected up to 45 deg outboard), reverse (both buckets closed), and the bow wave (the stagnation head v^2/2g on
the bow plate, which the port's flat water does not have) flooding over the bow through `water.extra_leak`.

**Sources.** ARBRL-TR-02083 (BRL 1978: mass 23,654 kg, CG, inertias, running gear; the hull lines via the roster's
trace, `lvtp7trace`); DTIC ADA111447 (Davidson Laboratory 1980: 7.0 mph at 2700 rpm torque-limited, swamping from ~6
mph, water at the driver's hatch at 6.5-7 mph, freeboard Table 2); DTIC ADA148116 (the LVT7A1 product improvement
ROC, 1984: 40 mph on roads, 8 mph reverse, 60 % grade and side slope, 36 in wall, 8 ft trench, afloat 8 mph and 3.5
mph astern: requirements for the improved vehicle, cited as such). The 8V-53T's 400 hp at 2800 rpm is the brief's
figure (not in a document read here).

**Validation** (`cd native && cargo run --release -j 4 -p ngc-ground --example lvtp7 [--md]`; 10 rows, 0.4 s):

#### LVTP-7 (ngc_ground::lvtp7): 9 / 10 pass
| id | condition | published | tol | model | | source |
|---|---|---|---|---|---|---|
| w.fb.bow | static freeboard, bow (combat loaded; published range 25-37 in) | 31 in | ±6 | 25.41 | pass | ADA111447 Table 2 |
| w.fb.stern | static freeboard, stern (published range 26-38 in) | 32 in | ±6 | 31.82 | pass | ADA111447 Table 2 |
| w.vmax | top speed, jets at full rack, calm water (cd_x fitted here) | 7 mph | ±0.3 | 7.06 | pass | ADA111447 (1980) |
| w.rpm | engine speed at full rack afloat: torque-limited by the jets | 2700 rpm | ±60 | 2681.72 | pass | ADA111447 (1980) |
| w.trim | bow freeboard lost at full speed (the trim and the bow wave; > 0) | 0 in | >= | 20.38 | pass | ADA111447 (1980) |
| w.swamp | bow freeboard left at full speed with the bow wave (published: the bow swamps from ~6 mph, water at the driver's hatch at 6.5-7 mph: none left) | 0 in | ±3 | 5.03 | FAIL | ADA111447 figs 11, 14 |
| l.vmax | top speed on a paved road (the final drive is set to it: by construction) | 40 mph | ±3 | 37.50 | pass | ADA148116 4.b(2) (the LVT7A1 PI's requirement) |
| l.vrev | reverse speed on hard level ground | 8 mph | >= | 9.71 | pass | ADA148116 4.b(2) |
| l.grade60 | climbs a 60 % grade from a standing start, forward: height gained (the slope 6 m) | 5.5 m | >= | 6.00 | pass | ADA148116 4.c (the LVT7A1's characteristic) |
| beach.exit | swims in and climbs out on a 10 % beach: the ground under her above the water after 90 s | 1 m | >= | 3.00 | pass | scenario (no published slope) |

**Fits:** `cd_x` 0.55 and the pump constant (`PUMP_TRIM` 0.50 on the estimate from the engine curve) on ADA111447's
one water run (7.0 mph at 2700 rpm): w.vmax and w.rpm are therefore by construction; the final drive is set to the 40
mph road figure (l.vmax by construction; the converter's slip leaves it at 37.5). Held out: the freeboards (from the
hull's lines and her mass: 25.4 in bow, 31.8 in stern, inside the published 25-37 / 26-38 in), the trim, the 60 %
grade (climbed, 6 m in 40 s on dry paving: the ROC does not name a surface), reverse, the beach exit.

**The failure:** `w.swamp`: with the bow wave (v^2/2g = 0.5 m at 7 mph) she keeps 5.5 in of bow freeboard at full
speed; the report has the bow swamping from ~6 mph. The missing part is the bow-down trim with speed (the report's
figs. 7-14 show it; their numbers are not in the OCR): the port's water has no hydrodynamic lift on the hull (the
flat belly's suction). Cure: a sinkage-and-trim term from the report's photographs or a box-hull series.

**Not validated (no figure found), the model's:** 0-20 mph in 6.9 s on paving; a pivot turn at half throttle 20
deg/s; afloat with full bucket 21 deg/s at 3.2 mph (an 8 m circle: likely too tight; the port's yaw damping in the
water is its columns' side drag); astern afloat 5.5 mph (the PI's requirement 3.5); the wall and the trench (the
port's obstacle model can be given them: not done).

**Estimated:** the engine curve's shape (the 53 series' as params.rs's 6V-53), friction, fan, the converter (matched
to the engine as the M113A2's is to its), the HS-400-3A1's ratios, the suspension's rates (the M113's static travel),
the pump efficiency 0.70, the bucket's 45 deg and 70 %, reverse 45 %, the inlet's place, the hull's probes, fuel 647 l.

## PBR Mk II: `ngc_naval::pbr` (a native unit, no JS source)

**Where she belongs.** `ngc-naval` holds what floats (the ships, their motion, the helm) and reads the same water;
`ngc-ground`'s water is a tracked hull's (buoyancy columns, paddling tracks) and has nothing for a planing hull. No
ship code fits (displacement hulls at set speeds), so the boat is its own model, in `native/crates/ngc-naval/src/pbr.rs`.

**Module and API.** `PbrSim::new()`, `reset(x, z, heading)`, `step(dt, &PbrCtl, &PbrEnv) -> &[PbrEvent]`;
`PbrCtl { throttle: [f64; 2], wheel, gate: [f64; 2] (0 ahead, 0.5 neutral, 1 astern), engine: [bool; 2] }`,
`PbrCtl::ahead(throttle)`; `PbrEnv { water: &dyn Fn(x, z) -> f64, ground: &dyn Fn(x, z) -> f64, rho }`;
`PbrEvent::{Grounded, Afloat}`. State: `pos` (world, at the waterline), `heading`, `u` / `v` / `r` (surge, sway, yaw
rate), `rpm`, `thrust`, `trim`, `draft`, `resistance`, `planing`, `grounded`, `knots()`, `hull(v, rho)`. Free:
`hydrostatics(y)`, `draft_for(mass, rho)`, `savitsky(...)`, `LINES` (her lines, sampled from `pbrmodel::lines()`; the
test holds them to it), `fig`.

**Physics.** Statics from her own lines (the roster's trace): the displacement at the drawing's level 0.61 m
waterline and its centre fix the LCG (3.63 m from the transom). Planing by Savitsky's method (1964: lift, trim and
wetted length from Cv, the centre of pressure on the LCG, ITTC-57 friction; resistance W tan(trim) + Df / cos(trim));
below Cv 1 the displacement hull's resistance carried down with V^2 from the planing onset. Two 6V-53N / Jacuzzi 14YJ:
205 hp at the pump each with the propeller law; the flow by momentum (0.5 rho Q (vj^2 - V^2) = eta P); the gate turns
the exit (0 up: ahead, 0.5: the exit's push cancels, 1: astern at 50 %) while the inlet's ram drag rho Q V always
acts (it is most of the crash stop); the wheel swings both nozzles ±25 deg. Surge, sway and yaw with added mass,
cross-flow drag, the hull's lift and yaw damping (est.). The keel against the program's ground: grounded, she stops.

**Validation** (`cd native && cargo run --release -j 4 -p ngc-naval --example pbr [--md]`):

#### PBR Mk II (ngc_naval::pbr): 5 / 5 pass
| id | condition | published | tol | model | | source |
|---|---|---|---|---|---|---|
| st.disp | displacement at the drawing's level 2 ft waterline (fresh water) against 16,400 lb + crew | 7799 kg | ±10% | 8297.55 | pass | NAVSHIPS 0905-074-9010 |
| v.max | top speed, both engines full, fresh water (nozzle fitted here) | 28.5 kn | ±1.5 | 29.48 | pass | secondary (commonly published; the manual's appendix A is not in the scan) |
| v.stop | from full speed to a stop with both gates down: boat lengths ('a few') | 3 L | ±2 | 3.78 | pass | secondary |
| t.own | turns in her own length: full wheel, port gate up, starboard gate down, 30 % throttle: the circle's diameter | 1 L | ±1 | 0.21 | pass | secondary |
| v.trim | running trim at top speed (a planing hull's 3-5 deg; not published for her) | 4 deg | ±2 | 3.85 | pass | Savitsky's typical range |

**What it rests on.** One fit: the nozzle (its radius 0.068 m is not in the scanned manual; fitted on the commonly
published 28.5 kn, which no primary document read here gives: the manual's Appendix A, her trials, is missing from the
scan). Held out: the displacement from her lines against her published mass (+6 %), the running trim, the crash stop
and the pivot (both "secondary": popular accounts, not documents). The model's (not validated): resistance 1.8 kN at
5 kn, 7.1 at 10, the hump 9-10 kN from 12 kn, 10.1 kN at 28 kn (R/W 0.13); on plane in 4.9 s from rest; one engine:
10 kn (she cannot climb the hump on one: no figure says whether the real boat does); full wheel at full speed: 21
deg/s, the speed bleeding to 11 kn, a 31 m circle.

**Estimated:** the crew's mass (4 x 90 kg), the planing beam (3.2 m) and deadrise (10 deg) from her lines, the pump
efficiency 0.72, the nozzle's swing ±25 deg, reverse 50 %, the engines' 0.8 s response, the added masses, the lateral
drag and yaw damping, the yaw inertia.

## For the program's agent: flying, driving and steering them

**AH-1T (`ngc_air::ah1t::Ah1tSim`)** fits the Huey's host as it is: each frame `h.step(dt, &huey::Ctl, &huey::Env)`
with the same `Ctl` (collective 0..1, cyclic `cx` + right / `cy` + aft, `pedal` + right, `throttle`, `starter`,
`beep`, `gov_emer`, `fuel`) and `Env` (`ground_y(x, z)`, `water(x, z)`, `surf_vel` for a deck, `mods` for damage,
`fuel` %). Construct with `Ah1tSim::new(9.81, Tune::new(Air::standard(alt_m, dt_c), Stores::Rockets))` and keep
`h.tune.air` current with height and weather (the power, the fuel flow and the rotor all read it). Her own controls,
each wanting its own binding: two throttles (`h.throttles = Some([l, r])`, None = both on `Ctl::throttle`), the SCAS
channels (`h.scas.on = [pitch, roll, yaw]`), an engine failure (`h.engine_fail`). The HUD reads `torque` (the twin
needle, %Q: 100 = the 5-minute transmission limit; 84.9 continuous) and `torque_sec` (each section on the single-engine
scale: 53.1 the 30-minute limit), `n1` (Ng each), `rpm()` (Nr; 97-100 % normal, 105 max), `ias`, `alt`, `nz`,
`slip`, `vib`, `low_rpm`, `overtorque_s`, `fuel_kg`, `fuel_flow`, `scas_out`, `attitude()`, `heading()`; the events
are the Huey's. Contact: the six skid points and the tail skid against `ground_y`; water under a skid = ditched (the
Huey's rule). Seats: the gunner forward, the pilot aft (`ah1tmodel::SEATS`, eyes in the model frame); the pilot flies
(the gunner has flight controls too in the real aircraft: a host may hand over), the gunner aims the M197 (±110 deg,
-50 deg; `rounds::AH1T_ARMAMENT`) and both may fire the wing stores. The model frame of `ah1tmodel` is the CG's frame
shifted by `fig::CG_MODEL` (x right, y up, z aft; the CG at y 0.25, z -0.10).

**LVTP-7 (`ngc_ground::lvtp7::Lvtp7`)** fits the armour's host (`TrackSim` is inside it: `v.sim`): each frame
`v.step(dt, &trackfm::Ctl, WaterCtl, &mut env)` with the armour's `Ctl` (throttle, brake, steer, range "1-4", "1".."4",
"R", "N"; starter, park, fuel) and the water drive's `WaterCtl { jets, steer, reverse }`. The program's env is a
`trackfm::TrackEnv`: `height(x, z)`, `surface(x, z)` (the soil), `has_water()` and `water(x, z)` (the surface's height:
None over dry ground), obstacles if it has them. The transitions need nothing else: on a beach the tracks take her
weight as the water leaves (`sim.water.afloat`, the "swimming" events), the jets stop when their inlets leave the
water. A driver's seat wants: `fwd_speed()`, `rpm()`, the range, `sim.water.afloat`, `freeboard_bow` (a swamping
warning: the bow plate's top over the water with the bow wave), `sim.water.inside` (water aboard; the bilge pumps run
when `sim.water.pumps`), `sim.eng.flooded`. A gunner's seat (the M85 in the cupola-turret: `lvtp7model::lv::TURRET`,
its eye in `seats()`) wants the hull's attitude (`sim.out.pitch / roll / heading`) and `sim.to_world(...)` to place
the gun and its sight: the gun's own traverse and ballistics are the war's / armour gunnery's, not this model's. The
25 troops ride in `seats()`: the program moves them with the hull (`sim.to_world` of each seat, model frame z +
`Z_SHIFT`).

**PBR Mk II (`ngc_naval::pbr::PbrSim`)** wants a boat host (none exists): each frame `b.step(dt, &PbrCtl, &PbrEnv)`
with the water's height and the bottom's under her (`PbrEnv`); she sits on the water's height at her position
(`pos[1]`), with `trim` and `draft` for the renderer (pitch the hull by `trim`, the bow up). A coxswain's seat wants
the wheel, two throttles, two gate levers (each its own binding; a "both" binding is a convenience), and the HUD:
`knots()`, `rpm`, `trim`, `planing`, `grounded`. The forward gunner (the twin .50 in the tub) and the aft gunner (the
M60) want her heading and position and her rolling-free platform (no roll or heave in this model: a seaway would
add them); their guns are the war's.

## Native departures
- **AH-1T, retreating-blade stall**: huey.rs (hueyfm.js `aRet`) ADDS the inflow angle `atan2(lam, 0.75 - mu)` to the
  retreating blade's angle (lam is + down: the inflow reduces the blade's angle of attack). Kept in the port; the
  AH-1T's twin subtracts it and its stall onset is 14 deg (`STALL_A` 0.244) instead of the Huey's 0.37 rad. With the
  Huey's sign her rotor read "stalled" at 120 kt and 12,700 lb (CT/sigma 0.078, an ordinary loading). Possibly a JS
  defect in hueyfm.js: flagged for the fm-audit owner (the UH-1H's high-speed rows are not affected at its
  weights). No switch: the AH-1T has no JS.
- **LVTP-7**: nothing of the port changes; around `TrackSim` the native module adds the water jets (a pump load on
  the engine shaft between substeps, the thrust as impulses), the buckets and reverse, and the bow wave's flooding
  through the port's own `water.extra_leak` (a host opening in trackfm.js). A tracked vehicle in the JS swims only by
  paddling its tracks; she would without `WaterCtl::jets` (switch: `WaterCtl::default()`).
- **PBR**: a new model (no boat in the JS).
- **The validation table** (`examples/validate/table.rs`) gained `Tol::AtLeast` (a limit the aircraft is cleared to,
  a capability the vehicle must have); the existing rows are unchanged.

## Improvements
Done: three units that only stood in the program now fly, drive, swim and steer, each proved against its own
documents (90 % of 55 rows pass; every failure traced); the AH-1T has what the Huey lacks: two engines with their own
throttles and failures, the SCAS per channel, stores that change her drag, real air (the Huey's port flies in sea-level
air), percent-torque gauges with their limits; the LVTP-7's jets, buckets and bow wave; the PBR's gates (crash stop,
neutral, pivot).

Seen and not done (a sentence each on what it takes):
- **The UH-1H's retreating-blade stall sign** (see Native departures): check hueyfm.js `aRet` against a textbook;
  if a defect, a `huey::Tune` native option (fm-audit's owner).
- **AH-1T autorotation above 90 KCAS and the headwind's saving**: the crossflow drag and the wake's skew from data
  (the same cure as the UH-1H's autorotation in fm-audit); a rotor-speed figure (a Bell or Navy document with 100 %
  Nr in rpm) would replace the 300 rpm estimate and re-fit `cd0` / `mach_dd`.
- **AH-1T trims, derivatives and handling**: no open AH-1T trim or derivative table was found; the AH-1G's in CR-3144
  Table IV-3 could be flown as an AH-1G configuration (lighter, the 540 rotor) to check the equations' handling.
- **The AH-1T's weapons on `Scale::Source`** need a rule: the war's gunship rules or a native set (the war's owner).
- **LVTP-7 bow-down trim**: a sinkage-and-trim term in the water model (read off ADA111447's figs. 7-14 photographs)
  would bring the swamping to ~6 mph; the wall and the trench as obstacles in the bench; her yaw damping afloat
  (the 8 m turning circle is likely too tight).
- **PBR**: a seaway (heave, pitch and roll from `seamotion`'s waves), the wake and spray for the renderer, a primary
  source for the top speed (a NAVSEA trial report).
- **A host for the PBR and the LVTP-7's water drive in the program** (the app's agent): bindings for two throttles,
  two gates, the buckets, the jets' engagement.

## Public items (new)
- `ngc_air::ah1t`: `Ah1tSim` (fields as listed above; `new`, `reset`, `step`, `mass`, `gross_lb`, `set_gross_lb`, `rpm`,
  `up`, `forward`, `heading`, `attitude`, `world_point`), `Tune` (`new`, `flat_plate_ft2`), `Stores`, `Scas`,
  `power_available_int`, `power_available_mcp`, `t400_fuel_lbh`, `Q_NM_100`, `deg`, `fig::*`.
- `ngc_air::rounds`: `Mount`, `AH1T_ARMAMENT`.
- `ngc_ground::lvtp7`: `spec`, `Lvtp7` (`new`, `step`, `fwd_speed`, `rpm`, fields `sim`, `water_ctl`, `jet_thrust`,
  `pump_torque`, `freeboard_bow`, `freeboard_stern`), `WaterCtl`, `Z_SHIFT`, `fig::*`.
- `ngc_naval::pbr`: `PbrSim` (`new`, `reset`, `step`, `knots`, `hull`), `PbrCtl` (`ahead`), `PbrEnv`, `PbrEvent`,
  `hydrostatics`, `draft_for`, `savitsky`, `LINES`, `KT`, `fig::*`.
- Benches: `ngc-air --example validate ah1t`, `ngc-ground --example lvtp7`, `ngc-naval --example pbr`; tests
  `ngc-air/tests/ah1t.rs` (5), `ngc-ground/tests/lvtp7.rs` (2), `ngc-naval/tests/pbr.rs` (4).
- `ngc-naval/Cargo.toml`: a dev-dependency on `ngc-models-naval` (the lines test).

## What was not verified
- The AH-1T's 100 % Nr in rpm (300 estimated), her CG, inertias, twist, shaft tilt, wing incidence (the OCR's "14"),
  the elevator's rigging, the SCAS gains: estimates; their effect is on the handling, which no row tests.
- The climb chart's speed and power (not printed); the clean / 8-TOW chart values are my reading of one page image
  (±3 kt).
- The 8V-53T's and 6V-53N's torque curves, the HS-400-3A1's ratios, the jets' nozzles and efficiencies (the LVTP-7's
  and the PBR's), the PBR's 28.5 kn (no primary source), the "few boat lengths" stop and the pivot (popular accounts).
- The 1980 configuration's drag (the rocket pods' taken as the TOW launchers').
- No picture: these are engine-free models; the program's agent will see them first.
