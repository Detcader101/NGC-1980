# Findings: ngc/native-heliedge1 (the behaviour harness; the UH-1H's handling faults as named options; QUALITY.md Q2)

Brief: docs/ngc1980/native-briefs/heli-edge1.md. Branch ngc/native-heliedge1 from ngc/native 79c12468.

### State (rewritten at every commit)
- Done (head: see git log; every result is in this file): the harness (`examples/edge`: form.rs, uh1h.rs,
  main.rs; `tests/edge_huey.rs`); the slip fault proven and cured (`heli::AssistTune::NATIVE`); `huey::Tune` fields
  with `autorotation_fit()` (50-80 kt within 5 %, 94 / 100 kt not met) and `hover_damping(Edge | Heffley)`; the
  envelope cases; the whole table in `evidence/native-heli-edge/table.md`; validate 66 -> 68 with the fit.
- In progress: nothing uncommitted. Gate at the last code commit: `cargo test -p ngc-air` 65 binaries green, fmt and
  clippy clean, `node tools/golden/all.mjs air/` 41 / 41 exporters, 42 files, nothing modified in native/golden.
- Next (a successor): the improvements list below, the autorotation's high-speed end first.
- Do not trip over: the chart reading scripts were in the scratchpad only (`render.mjs`, `curve.mjs`: pdf.js from
  the Codex runtime with DOMMatrix stubbed); the sweeps use `ATUNE`, `AUTO`, `DAMP`, `FIT` environment variables.

## TM 55-1520-210-10 Fig 9-2.1 as read (autorotational glide, power off)

Document: TM 55-1520-210-10 (15 Feb 1988, Change 19), already in `native/tools/flightdata/SOURCES.md` (key TM); its
cover reads "DISTRIBUTION STATEMENT A: Approved for public release; distribution is unlimited" (checked again for this
job in the archive's OCR text, lines 33 and 131). PDF page 406 (Fig 9-2.1; page 405 is the superseded Fig 9-2, the
same curves). The chart's note: "autorotational descent performance is a function of airspeed and is essentially
unaffected by density altitude and gross weight". Data basis: "derived from flight test data of similar aircraft".

Method: the page's CCITT strips decoded with pdf.js and placed at 4 px / pt; the curves isolated by erosion (a 7 x 7
window 75 % dark keeps the 5-6 px curves and drops the dotted and dashed grid); the axes from the chart's own lines:
rate of descent 2600 fpm at y 479, 226.3 px per 200 fpm (seven major lines, spread 224.5-228 px); glide ratio 0 at
y 2628, 113 px per unit; airspeed (ROOF pitot scale) from the two dashed lines the chart labels itself, 59 KIAS at
x 1538.5 and 94 KIAS at x 1937 (11.386 px / kt; the printed labels agree within 0.5 kt). Reading error: about
+-15 fpm and +-0.05 in glide ratio.

314 rotor rpm (the example's line; 0.969 of 324):

| KIAS (roof) | 40 | 45 | 50 | 55 | 59 | 65 | 70 | 75 | 80 | 85 | 90 | 94 | 100 | 105 | 110 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| rate of descent, fpm | 1769 | 1672 | 1625 | 1602 | 1600 (min, circled) | 1618 | 1652 | 1715 | 1786 | 1878 | 1980 | 2062 (circled) | 2204 | 2322 | 2449 |
| glide ratio | - | - | 3.25 | - | 3.88 (circled) | 4.15 | 4.32 | 4.45 | 4.59 | 4.67 | 4.70 | 4.71 (circled, best) | 4.63 | 4.58 | 4.50 |

Check: speed / rate of descent reproduces the glide curve within 0.1 at every speed (80 kt: 8101 / 1786 = 4.54
against 4.59). The printed example (80 KIAS: 1725 fpm, 4.5 : 1) sits 60 fpm and 0.1 below the drawn curve: the example
is the chart's rounding; the curve is what is fitted here. Best glide: 94 KIAS roof (82 nose), 4.7 : 1 on the curve;
the brief's target 4.5 +- 0.2 contains it at its edge.

## The harness (`native/crates/ngc-air/examples/edge/`)

    cd native && cargo run --release -j 4 -p ngc-air --example edge -- uh1h [--md] [--only slip,auto] [--trace DIR]

- `form.rs`: the craft-independent form. A **case is data** (`Case { id, what, start, script, secs, options, reads }`);
  the script is the soldier's grammar for axes (`T:axis=V` a step, `T:axis=V~D` a ramp); a **read** is a probe on
  the recorded trace (`Mean`, `MeanAbs`, `MaxAbs`, `At`, `Ratio`, `Settle`, `Rise`, `Overshoot`, `Event`,
  `FirstAbove/Below`) with a target (`Within`, `WithinRel`, `AtMost`, `AtLeast`, `Range`, or `Info` = the model's own
  behaviour) and its source, marked published or a goal. `fly` runs every case under each of its options at 60, 144
  and 360 frames a second; `table` prints one row per read and option: the three values, the target, met at every
  rate / at some / NOT, `~` where the value depends on the frame rate (spread > 2 %). `--trace DIR` writes one CSV
  per case, option and rate.
- `uh1h.rs`: the Huey's starts (`Level { kt, alt, gw }`, `Hover { skid_ft, alt, gw }`, each trimmed 30 s by the
  validation bench's autopilot at the case's own rate, the assist warm-started on the trim), the axes (`ap` the bench
  autopilot with `spd`, `hdg`, `vs`, `alt`; `sas` the assist; `cx cy pedal coll throttle`; `dcx dcy dped dcoll` added
  to the trim; `rpmhold` the collective holding rotor rpm; `hold` the airframe held), 24 channels, the options, the
  cases.
- **A second craft** adds a module beside `uh1h.rs` (its `Start`, `option(name)`, `run(case, option, rate) -> Trace`,
  `cases()`) and one block in `main.rs`; another crate copies `form.rs` unchanged into its own `examples/edge/`.
  Request: a dev crate `native/tools/edge` (workspace member) holding `form.rs`, so the crafts' tables print as one.

## The assist's slip term: a fault (goal 2)

**It is a fault of heli.js, carried exactly by the port.** The evidence:
1. *The source.* `heli.js:157-168` (ported line for line in `heli.rs` `assist`; the parity of one call from recorded
   states is the golden `heli_golden.rs`): `v = vel.x * -f.z + vel.z * f.x` is the velocity component along
   `(-f.z, 0, f.x)`, which for three's axes (y up, nose -z) is the RIGHT of the nose; `beta = atan2(v, u)` > 0 when
   moving right of the nose; the pedal is + right (hueyfm.js:128, `ctl.pedal +right`) and `r = -H.w.y` is + nose
   right (the assist's own rate command `(rc - r)` with `rc = pedal * 0.8` relies on that). The term
   `- beta * fast * 0.8` therefore gives LEFT pedal when moving right of the nose: the nose turns away from the
   velocity; the sideslip grows until the fin's weathervaning balances it. The comment above it says "slip-ball
   centring": the intent is the opposite of what it does.
2. *The bench.* With the assist on, hands off the pedals, a 16 deg bank: the exact port flies a skid of 33 deg at
   60 kt (the nose 52 deg off the track after 12 s, turning at 2.1 deg/s where the bank is worth 5.0), 13 deg at 80,
   7 deg at 100. Rolled out hands-off after a 31 deg bank, the sideslip does not come back: 46 deg at 60 kt, 16 at
   80, 7 at 100, steady (the arena's E0 trace: "track 32 -> 50 deg right, nose 34 -> 6 left": the same case). A held
   half right pedal (-47 deg at 60 kt) flips to +63 deg when released: the nose goes past the velocity and the term
   holds it there.
3. *The flight model is not the cause.* The same flight model with the sign corrected (`port+assist`) centres the
   ball in every case (table below); `native` (fm-audit's set) behaves as the port.

The cure, `heli::AssistTune` (`HeliInput::assist_tune`; `assist_tuned`; `AssistTune::SOURCE` = heli.js, the
default, bit-identical: it calls `assist`): `slip_p` 3.0 and `slip_i` 0.6 with the sign corrected (moving right of
the nose gives right pedal), and `turn` 1.0: the damper's yaw-rate reference at speed (and the slow integrator's)
gains `fast * g tan(bank) / u`, the rate of a coordinated turn at the bank flown, so the damper no longer fights the
turn. Measured (`--only slip`, 1/60 s; the 144 and 360 values within 0.01 deg of these; * = target not met):

| row | port | native | +assist | port+assist | target |
|---|---|---|---|---|---|
| turn 60 kt: steady \|beta\| | 33.0* | 33.3* | **1.51** | 1.55 | <= 2 deg |
| turn 60 kt: heading - track at 12 s | -51.8* | -52.5* | **-0.20** | -0.21 | within 3 deg |
| turn 60 kt: turn rate (bank 14-16 deg) | 2.1 | 2.1 | 5.1 | 5.1 | (coordinated: 5.0) |
| turn 80 kt: steady \|beta\| | 13.1* | 12.9* | **1.04** | 1.11 | <= 2 |
| turn 80 kt: heading - track | -15.6* | -15.5* | **-0.03** | -0.04 | within 3 |
| turn 100 kt: steady \|beta\| | 6.91* | 6.53* | **0.71** | 0.82 | <= 2 |
| turn 100 kt: heading - track | -7.56* | -7.21* | **-0.03** | -0.04 | within 3 |
| bank step 60 / 80 / 100: \|beta\| after the roll-out | 45.7* / 16.3* / 6.8* | 46.3* / 16.0* / 6.2* | **0.15 / 0.08 / 0.04** | 0.15 / 0.08 / 0.04 | <= 2 |
| bank step: largest \|beta\| rolling in | 13.3 / 7.3 / 4.8 | 13.4 / 7.3 / 4.7 | 2.7 / 1.9 / 1.4 | 2.8 / 2.0 / 1.5 | (model) |
| pedal 0.5 held 8 s: sideslip | -47.3 / -32.0 / -24.3 | -47.3 / -32.8 / -25.9 | -6.9 / -2.8 / -2.7 | same | (model) |
| ... 4-8 s after release: \|beta\| | 63.6* / 35.9* / 26.0* | 63.2* / 36.6* / 27.7* | **0.76 / 1.91 / 1.79** | 0.75 / 1.90 / 1.78 | <= 2 (goal) |

The gains, swept (`ATUNE=slip_p,slip_i,turn`; worst rows): sign alone (0.8, 0.2, 0): 60 kt turn 3.7 deg (NOT), the
release rows 3.6 / 3.0 (NOT); (0.8, 0.2, 1): 60 kt turn 1.9, release 3.7 / 3.0 (NOT); (2.0, 0.5, 1): release 2.4 /
2.3 (NOT); **(3.0, 0.6, 1): all met**, no oscillation in the traces, the pedal never at its stop. What it changes in
the hands: at speed the pedals trim the ball for him; a deliberate held sideslip (half pedal) now holds 3-7 deg and
bleeds off over ~5 s instead of 25-47 deg; with the assist off (full manual) nothing changes.

## The autorotation (goal 3): fitted where physics allows, not met above 80 kt

New `huey::Tune` fields, each with the JS's constant as its source value (the port's arithmetic unchanged, the
goldens pin it; `tests/edge_huey.rs` pins the values): `d3_fwd` (Talbot's fuselage vertical drag at speed, a factor
fading in with the rotor wake), `ind_k` (1.12), `prof_mu` (4.65), `h_cd` (0.0087), `acc_q` (300 N m).
`Tune::autorotation_fit()` sets `d3_fwd` 0 and `prof_mu` 2.65.

**Where the excess is** (the harness's power-budget channels, `p_*`, from the model's own formulas, 8000 lb, 314 rpm;
`native` = fm-audit's set): in a glide at 80 kt the fuselage meets the flow ~19 deg nose-up of the path (pitch +3.6,
path -15.4 deg), and Talbot's `D3 w|w|` (a coefficient of 30.92 N/(m/s)^2, 50 m^2 of crossflow area, what the hover
download needs) costs **107 kW at 80 kt and 164 kW at 100 kt** (`p_fz`), more than the fuselage's whole parasite drag
(50 / 108 kW). In level flight the same term costs 1 kW. That is the "~10 % more power than level flight" fm-audit
measured. The rest: the H-force is applied to the airframe as a force AND counted in the rotor torque's
`1 + 4.65 mu^2` (the textbook coefficient already contains the H-force's work): 8-13 kW, removed by `prof_mu` 2.65.
At 94-100 kt in `native` the collective reaches its stop and the rotor droops to 90-92 % (the descent cannot drive
it): with the fit it holds 97 %.

What the fit gives (1/60 s; 144 and 360 within 1 fpm; chart = Fig 9-2.1 as read above, 314 rpm):

| KIAS | chart rod | port | native | **+auto** | +auto err | chart glide | port | native | **+auto** |
|---|---|---|---|---|---|---|---|---|---|
| 50 | 1625 | 1719 | 1726 | **1637** | +0.7 % | 3.25 | 2.95 | 2.93 | 3.09 |
| 59 | 1600 | 1740 | 1764* | **1623** | +1.4 % | 3.88 | 3.44 | 3.39 | 3.68 |
| 70 | 1652 | 1837* | 1930* | **1706** | +3.3 % | 4.32 | 3.90 | 3.67 | 4.16 |
| 80 | 1786 | 2011* | 2229* | **1872** | +4.8 % | 4.59 | 4.04 | 3.63 | **4.33** |
| 94 (best glide) | 2062 | 2414* | 2498* | **2289*** | +11.0 % | 4.71 | 3.93* | 3.80* | **4.16*** |
| 100 | 2204 | 2578* | 2665* | **2523*** | +14.5 % | 4.63 | 3.92 | 3.79 | 4.00 |

Met: the rate of descent within 10 % at four speeds (50-80 kt), not at 94 and 100. The glide: 4.33 at the model's
best-glide speed (80 kt), within 4.5 +- 0.2; 4.16 at the chart's best-glide speed (94 kt), not. Level flight with the
fit (TM Fig 7-6 sh 13, 314 rpm): 60 / 90 / 100 kt 19.4 / 25.1 / 29.0 psi (-2.6 / -1.6 / -2.4 %; native 19.6 / 25.8 /
30.0). `validate uh1h` with the fit (`FIT=d3=0,prof=2.65`): **68 / 76 rows** against native's 66 (auto.80.rod 1860
fpm +7.8 %, auto.80.glide 4.35, both now pass; no row lost; lvl.110.9500 -6.0 % the closest to its edge).

**Why not further.** The sweep (`AUTO=k=v,...`, every row in one run):
- The high-speed excess follows the advancing tip's drag rise (`mach_k` 0.5 from M 0.78, fm-audit's fit on the
  level-flight chart): without it 94 kt would sit at 2106 fpm (+2 %) and the glide at 4.8. But `validate` then loses
  13 rows (AEFA's 123 KTAS point at -8.7 C -15 %, the -30 C cruise examples -15 / -17 %): the held-out cold-day data
  say the compressibility is real. Not done.
- A loss that exists only under power (gear losses as a fraction of the driven torque; tried as `xmsn` 0.04-0.14 and
  removed) leaves the autorotation untouched by design and needs `d1` refitted to 13 sq ft (AEFA: ~20) to keep level
  flight: not physical. Not done.
- `ind_k` 1.0 helps 20-70 fpm and puts every hover torque row 10 % low. Not done.
- `d3_fwd` 0 is itself at the edge of the defensible: a slender-body estimate of the UH-1H's planform (17-18 m^2,
  crossflow Cd 1.0-1.2) is about 0.4 of Talbot's D3; at 0.4 the fit is +9 / +13 / +21 % at 70 / 80 / 94 kt. The chart
  wants none of it. Its own note: "derived from flight test data of similar aircraft" (the UH-1H's own descent tests,
  USAAEFA 1988, DTIC ADA202316 para 17, distribution unlimited, composite blades: minimum 1575 fpm at 60 KCAS and
  5000 ft density altitude, 7700 lb; agrees with the chart's low-speed end; no high-speed point).
So the chart's 94-100 kt end is 11-15 % lighter than this rotor model can glide with its level-flight drag; closing it
needs a source that separates the rotor's profile power from the airframe's drag at speed (flight-test autorotation
data at 90-110 kt for the UH-1H; ADA202316's figures E-33 / E-34 are charts, not read).

## Hover damping (goal 4): two candidates for his flight, the default unchanged

New fields: `flap_p`, `flap_q` (the tip-path plane's rate-flapping gains on roll and pitch rate in the hover, fading
to the JS's 0.62 with translational lift, so the forward-flight derivatives, which pass, do not move), `roll_damp`
(600), `yaw_damp` (2600), `yaw_base` (0.4). `Tune::hover_damping(HoverDamping::{Source, Edge, Heffley})`.
Measured with the validation bench's method (held airframe, bar held, 8000 lb; Heffley CR-3144 Table V-3 case 122):

| | Heffley | port / native | **Edge** (0.28 / 0.44, 1400) | **Heffley** (0.18 / 0.33, 300) |
|---|---|---|---|---|
| hover L'p, 1/s | -0.572 | -1.18 (+106 %) | -0.72 (+26 %) | -0.58 (+2 %) |
| hover Mq | -0.190 | -0.296 (+56 %) | -0.23 (+21 %) | -0.19 (-1 %) |
| hover N'r | -0.709 | -1.04 (+47 %) | -0.91 (+28 %) | -0.79 (+11 %) |
| 60 kt L'p / Mq / N'r | -1.13 / -0.52 / -1.28 | -1.23 / -0.35* / -1.74* | -1.23 / -0.35* / -1.70* | -1.23 / -0.35* / -1.67 |

What each changes in the hands (hover OGE, 300 m, 8000 lb; `resp.*` assist off, `hover.*` assist on; 1/60 s):

| | port / native | Edge | Heffley |
|---|---|---|---|
| roll rate 1 s after a 0.1 lateral step (1.65 cm) | 7.2 deg/s | 8.6 (+20 %) | 9.1 (+27 %) |
| yaw rate 2 s after a 0.1 pedal step | 23.6 deg/s | 25.6 | 28.0 (+19 %) |
| pitch rate 1 s after a 0.1 forward step | -4.5 deg/s | -4.7 | -4.7 |
| assist on, 0.5 s of stick 0.6: largest bank / time to hold within 1 deg | 13.5 deg / 4.3 s | 14.7 / 4.0 | 15.1 / 3.9 |
| assist on, 1 s of pedal 0.6: heading change / yaw settled | 27.9 deg / 0.77 s | 27.9 / 0.73 | 28.0 / 0.72 |

Read: without the assist, the hover answers the stick a fifth to a quarter faster and coasts further (less of the
rotor's own braking); with the assist (his default) the difference shrinks to a degree or two of bank and a third of a
second of settling, because the assist's own rate feedback does most of the damping. The default stays `Source`
until he has flown both.

## The whole table (goal 5)

`docs/ngc1980/evidence/native-heli-edge/table.md` (357 rows: every case, every option, at 60 / 144 / 360;
`cargo run --release -j 4 -p ngc-air --example edge -- uh1h --md`, 3.4 s). Options: `port` (heli.js / hueyfm.js),
`native` (fm-audit's `Tune::native`, the program's today), `+assist` (`AssistTune::NATIVE`), `port+assist`,
`+auto` (`autorotation_fit`), `+dampE` / `+dampH` (`hover_damping`), `+rec` (the recommended set: native +
autorotation_fit + AssistTune::NATIVE), `+rbs` (the retreating blade's inflow sign, below). Published targets are
marked by source; "(goal)" = this game's handling goal; "(model)" = no target, the model's behaviour on record.
The rows not shown above, at 1/60 s:

| row | port | native | +rec | target, source |
|---|---|---|---|---|
| level 60 / 90 / 100 kt, torque, psi | 19.3 / 22.7* / 25.3* | 19.6 / 25.8 / 30.0 | 19.4 / 25.1 / 29.0 | 19.9 / 25.5 / 29.7 +-7 %, TM Fig 7-6 sh 13 |
| vortex ring: rate of descent when the ring state reaches 0.3 (hover, collective -0.12) | 593 fpm | 591 | 591 | >= 300 fpm below ETL, FAA-H-8083-21 ch 11 (met) |
| vortex ring: largest rate of descent (fully developed, no speed) | 4895 fpm | 4898 | 4789 | (model; high: real fully developed ring states are quoted at 2000-3000) |
| ring recovery (cyclic 0.3 forward, collective to trim at 8 s): time out / height lost | 6.6 s / 97 m ~ | 6.6 / 93 ~ | 6.6 / 87 ~ | (model; the height depends on the frame rate: 97 / 93 / 93 m at 60 / 144 / 360) |
| retreating-blade stall onset (8000 lb, SL, accelerating), KIAS | 117 | 115 | 115 | (model; VNE from TM Fig 5-2 not read) |
| ... pitch / roll rate at the onset | +0.19 / -0.12 deg/s | +0.21 / -0.53 | +0.17 / -0.41 | nose up, roll toward the retreating (left) side, FAA-H-8083-21 ch 11: **met** (the response's sign is right) |
| engine failure at 90 kt, collective down after 1 s: lowest rotor rpm | 87.3 %* | 86.7 %* | 87.3 %* | >= 90.7 % (294 rpm, the chart's lowest line) (goal) |
| ... then the autorotation at 80 kt, fpm | 2086* | 2291* | 1960 | 1786 +-10 %, TM Fig 9-2.1 |
| engine failure in the hover OGE, collective not lowered: to the low-rpm warning (92.6 %) / to 294 rpm / rpm after 5 s | 0.58 s / 0.73 s / 60 % | same | same | (model) |
| engine failure in a 3 ft hover, collective held: largest sink / event | 304 fpm / none | same | same | (model) |
| landing from 30 ft, collective -0.06 / -0.10 / -0.16: sink, event | 1112 hard / 1385 hard / 1634 crash fpm | same | same | (model: hard above 886 fpm, crash above 1575) |
| 40 s circuit with the assist (frame-rate independence): position spread 60 vs 360 | 0.6 m in 2.1 km | | 1.8 m | (model) ... and the port ends 150 m low, nose 199 deg round; +rec level, 9 deg |

Frame-rate dependence (rows marked `~`, spread > 2 %): the ring recovery's height lost (4 m: the ring state's
roughness `sin(t 7.3) sin(t 2.9 + 1)` is sampled per substep, 1/240 s at 60 Hz, 1/288 at 144, 1/360 at 360); the
assist-on hover pulse's largest bank (13.5 against 13.0 deg: the assist samples once a frame); the roll response's
63 % time (0.383 / 0.382 / 0.375 s). Everything else agrees across the rates within 1 %.

**The retreating blade's inflow sign** (QUALITY.md #34, findings/native-dyn.md): hueyfm.js adds the inflow angle to the
retreating blade's angle of attack where blade-element theory subtracts it. New field `ret_lam` (source +1); `+rbs` =
native with -1: the stall's onset moves from 115 to 140 KIAS (beyond any UH-1H VNE), the pitch rate at the onset is
then -0.02 to -0.04 deg/s (NOT nose-up: the autopilot is pitching down to accelerate there). Left as an option, not
in `+rec`: VNE (TM Fig 5-2) should be read first; the stall should begin just beyond it.

## For the program and the arena (goal 6)

Public items (all `ngc-air`; nothing else edited):
- `heli::AssistTune { slip_p, slip_i, turn }`, `AssistTune::SOURCE` (heli.js; the default), `AssistTune::NATIVE`
  (3.0, 0.6, 1.0); `heli::assist_tuned(c, h, dt, i, mods, &AssistTune)`; the field `HeliInput::assist_tune`.
- `huey::Tune` fields `d3_fwd, ind_k, prof_mu, h_cd, acc_q, flap_p, flap_q, roll_damp, yaw_damp, yaw_base, ret_lam`
  (source values = hueyfm.js); `Tune::autorotation_fit(self) -> Tune`; `Tune::hover_damping(self, HoverDamping) ->
  Tune`; `huey::HoverDamping::{Source, Edge, Heffley}`.

The program (`native/app/ngc-app/src/hueyworld.rs:568` sets the tune every frame), as he would switch them:
- **Assist: default `AssistTune::NATIVE`** (a cure of a JS fault in a game aid, not the aircraft): `game.hi.assist_tune
  = AssistTune::NATIVE` once at creation; a key or the settings page to go back to `SOURCE` for comparison ("ASSIST
  YAW: JS / COORDINATED"). With the assist off nothing changes.
- **Autorotation: default on**: `Tune::native(Air::standard(alt, 0.0)).autorotation_fit()`; a switch back to
  `Tune::native(...)` alone.
- **Hover damping: default `Source`**, a switch cycling Source -> Edge -> Heffley, shown on the testing screen.
- **Fly first** (what to feel for): (1) the assist at 80 kt: bank 15-30 deg hands off the pedals and roll out: the
  nose should follow the turn and the ball stay centred, the turn rate about 4 deg/s at 15 deg; then a deliberate pedal
  slip: it now bleeds off in ~5 s. (2) An autorotation at 60-80 kt: about 1600-1900 fpm at 314 rpm, 4.3 : 1 at
  80 kt, the rpm held with the collective just off the bottom. (3) The hover, assist OFF, Edge then Heffley: the roll
  answers a fifth to a quarter faster and coasts further; say which is the Huey he knows.

The arena (`native/crates/ngc-arena/src/session.rs:454` sets the tune; `pilot.rs:237-244` centres the ball itself
because of the fault): the session should set `game.hi.assist_tune = AssistTune::NATIVE` and the tune with
`.autorotation_fit()`, and say so in the rules version (entrants' notes say "the assist does not centre the ball");
the scripted pilot's slip loop can then go (not flown here with both on: they should not fight, both push the same
way, but that is untested). Hover damping stays `Source` in the arena until he has chosen.

## Requests

- **A dev crate `native/tools/edge`** (a workspace member, the orchestrator's `Cargo.toml`) holding `form.rs`, with
  `ngc-air`, `ngc-ground`, `ngc-naval`, `ngc-soldier` as dependencies, so every craft's rows print in one table
  (QUALITY.md part 6). Until then each crate copies `examples/edge/form.rs`.
- **The program** (orchestrator): the three switches above, each its own binding and on the testing screen.
- **ngc-arena** (its owner): the two lines above and the rules version.

## Native departures

- **The assist's yaw channel** (`AssistTune::NATIVE`): heli.js turns the nose away from a sideslip (the slip term's
  sign) and its damper opposes the turn's yaw rate; the native one centres the ball (slip_p 3.0, slip_i 0.6, the sign
  corrected) and feeds the coordinated turn's rate `g tan(bank) / u` to the damper. Back to the JS:
  `HeliInput::assist_tune = AssistTune::SOURCE` (the default in the crate).
- **The autorotation** (`Tune::autorotation_fit`): no fuselage vertical drag at speed (`d3_fwd` 0; the hover download
  kept) and the H-force's power counted once (`prof_mu` 2.65). Back: `Tune::native(..)` alone, or the fields to their
  source values.
- **Hover damping** (`Tune::hover_damping(Edge | Heffley)`): rate-flapping gains 0.28 / 0.44 or 0.18 / 0.33 in the
  hover (fading to 0.62 with translational lift), the yaw damper 1400 or 300. Back: `HoverDamping::Source` (the
  default).
- **The retreating blade's inflow sign** (`ret_lam` -1): not proposed for the program yet. Back: +1 (the default).

## Improvements

Made: the behaviour harness (a case is data, three rates, one table, traces, power-budget channels); the slip fault
proven and cured; the autorotation from 26.8 % heavy (native, the validation row) to within 5 % from 50 to 80 kt and
validate 66 -> 68 / 76; two hover-damping candidates inside Heffley's 30 %; the retreating blade's inflow sign as an
option. Seen and not done:
- **The autorotation's high-speed end** (+11 / +15 % at 94 / 100 kt): needs a UH-1H flight-test source at 90-110 kt
  separating rotor profile power from airframe drag (read ADA202316 figures E-33 / E-34 first: a day with the chart
  reader).
- **VNE**: read TM Fig 5-2 and add the stall onset's row against it; then decide `ret_lam`.
- **Forward-flight Mq** (-0.35 against -0.52 at 60 kt, -0.42 against -0.70 at 100: the synchronized elevator) and
  **60 kt N'r** (-1.74 against -1.28): the derivative rows that still fail; a `Tune` field on the stabilizer's lift
  slope and on the fin / tail rotor's damping, fitted the same way.
- **The fully developed vortex ring** descends at 4900 fpm with no speed: the empirical curve's depth deserves a
  published bound (Johnson's or the FAA's figures) and a row.
- **An engine failure at cruise** drops the rotor to 87 % with a one-second delay; whether the real Huey's inertia
  does better is worth a source (the -10's emergency procedures give no number; flight test might).
- **Frame-rate**: the ring-state roughness sampled per substep and the assist sampled per frame make two rows depend
  on the rate by 2-4 %; a fixed 1/240 s inner tick for both (a native option in the host) would make them identical.
- **The jets and the ground vehicles** in this harness (QUALITY.md part 6's other rows): copy `form.rs`, add a
  craft module.

## What I did not verify

- **The feel in his hands**: none of this has been flown by a person or tried in the program (no game window was
  opened). He should fly first: the assist at 80 kt in 15-30 deg turns with his feet off the pedals; an autorotation
  at 60-80 kt; then the hover with the assist off, Edge against Heffley.
- The JS was not run for the slip cases: the port's one-step parity with heli.js is the golden `heli_golden.rs`, and
  the exact port's table rows are therefore the JS's behaviour; a free run in Node was not made.
- The chart reading's error (+-15 fpm, +-0.05) is from the reading's own consistency checks, not a second reader.
- `d3_fwd` 0 is a fit (the chart's answer), not a measured crossflow; the slender-body estimate (0.4) is mine.
- The arena with the new assist and its scripted pilot's own slip loop together.
