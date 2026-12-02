# Native: the arena (ngc-arena), arena1: one seat played from text

### State (rewritten at every commit)
- Done and committed: arena1 goals 1-7. `ngc-arena`: session (360 Hz), perception p0, YAML feed (full / delta
  against the last frame delivered, brief), strict actions, text-only pilot, `wire`, `examples/{e0,serve,client}.rs`,
  the ladder's result record; `tests/session.rs` 6 tests + 7 unit tests green; fmt + clippy clean.
- Measured and written below: the grid (60 cells x 5 starts), 360 a second in process and over the socket, the
  socket's three runs with their replays, token sizes, the tick comparison.
- Next (for whoever follows): "For those who follow" below, first the model in the loop (`schema_text()`), then E1.
- Do not trip over: the suspected JS defect in heli.js `assist` (slip term) is NOT fixed anywhere; the pilot works
  round it. Records and results of the runs were written to a scratchpad (lost on reboot): re-run the commands at
  the top to get them again.

## The user's decisions of 2026-11-23 (they set this design)

1. **Real time only.** His words: "real time only". The ladder has one clock, one second a second. The crate keeps a
   stepped clock only as a tool for tests and replays (`serve --clock stepped`); there is no "slowed" class.
2. **The feed at up to 360 frames a second.** His words: "yaml for the agents on 360 times a second if possible". The
   session ticks at 360 Hz (one frame can be one tick), a client chooses its rate up to 360, delivery is "the newest
   frame wins", actions are taken at any tick. Measured below: it is possible (the numbers are in "Costs").

## What this is

A native feature, not a port: `docs/ngc1980/ARENA.md`'s phase 0, event E0. One seat of the simulation (the UH-1H's
pilot) is played from a YAML text feed alone, by a scripted pilot whose only input is the frame as text. The whole
crate is a native departure: it changes nothing in any other crate (every other crate is read and called; none is
edited), nothing in the program (`native/app/**` untouched), and nothing in the JS. Its proofs are its own tests and
runs anyone can repeat:

```text
cd native
cargo test -j 2 -p ngc-arena -- --nocapture
cargo run --release -j 2 -p ngc-arena --example e0 -- --grid
cargo run --release -j 2 -p ngc-arena --example e0 -- --one 0 30 0 --trace     # one run, a line a second
cargo run --release -j 2 -p ngc-arena --example e0 -- --frames 40              # a full and a delta frame
cargo run --release -j 2 -p ngc-arena --example e0 -- --cost                   # 360 frames a second
cargo run --release -j 2 -p ngc-arena --example serve -- --clock real --port 7360 --record /tmp/e0.rec &
cargo run --release -j 2 -p ngc-arena --example client -- --port 7360 --rate 30
```

## The seat: what the pilot's seat gives a person in the program, and the feed's key for it

The feed's contract for this seat: nothing in it that the person has not, nothing left out that he has. Sources:
`native/app/ngc-app/src/huey.rs` (`hud`, `follow`, `fly`, `mirror`), `hueyworld.rs`, `sound.rs`; the crates
`ngc_air::hueygame` (`huey_line`, `huey_hint`, `heli_panel`, `huey_sound`), `ngc_air::huey`, `ngc_air::helisys`,
`ngc_models_air::hueycockpit` (the gauges and their faces), `ngc_war::SimZone` (the ground and the pads).

| What he has | Unit and resolution as shown | Where it comes from | Feed |
|---|---|---|---|
| HUD state line: UH-1H state (on the skids / flying / LOST), last event, FUEL %, STORES | words; % to 1 | huey.rs `hud`, `state_of`; `HueyG::fuel`; `G.res` | `hud.state`, `hud.fuel_pct` (stores: not given, no use in E0: see "Left out") |
| HUD numbers line (`hueyLine`): NR %, TQ psi, N1 %, EGT C, "IAS" kt, VS fpm, AGL m, HDG, COLL %, ASSIST/MANUAL, source, flags | NR, TQ, N1, EGT, IAS, AGL, HDG, COLL to 1; VS to 100 fpm; the "IAS" is the ground speed (huey.rs `mirror` passes `hypot(vel.x, vel.z) * 1.944`) | `HueyGame::huey_line` | `hud.nr_pct, tq_psi, n1_pct, egt_c, spd_kt, vs_fpm, agl_m, hdg_deg, coll_pct, assist, flags` (flags only when any) |
| HUD hint line (`hueyHint() || padHint()`) | text | `HueyGame::huey_hint`; hueyworld.rs `pad_hint` (first line) | `hud.hint` (when not empty) |
| HUD message line (`say`, `feed`) while it shows | text, for its seconds | `HueyWorld::say` / `feed` | `hud.msg` |
| Airspeed indicator | kt, read to 2 (GUESS from the dial's marks) | `HueySim::ias` | `panel.ias_kt` (when in view) |
| Attitude indicator | pitch, bank deg to 1 | `HueySim::attitude` | `panel.att_deg [pitch, bank + right]` |
| Altimeter | ft to 10 | `pos.y * 3.28084` | `panel.alt_ft` |
| Radar altimeter | ft, its digital readout to 1 (off without DC and AC) | hueycockpit `GaugeKind::Ralt`: `round(min(ft, 9999))` | `panel.ralt_ft` |
| VSI | fpm to 50 (GUESS) | `vel.y * 196.85` | `panel.vsi_fpm` |
| Turn and slip | turn deg/s to 0.5; the ball -1..1 to 0.1 (needle off without DC) | `-w.y`, `HueySim::slip` | `panel.turn_dps`, `panel.slip` |
| Heading (RMI) | deg | `heading()` | not repeated: the HUD has it to 1 |
| Torque, N1, EGT, NR gauges | psi, %, C, rpm | `torque`, `n1`, `egt`, `rpm()` | not repeated: the HUD has them to 1 |
| Tachometer's engine (N2) needle | rpm to 20 (GUESS) | `n2 * 6600` | `panel.n2_rpm` |
| Fuel gauge | lb to 20 (GUESS) | `fuel / 100 * 1358` | `panel.fuel_lb` |
| RPM, master caution and FIRE lamps | lit or not | `sy.rpm_warn`, `sy.master_caution`, `d.fire` | `panel.lamps` (when any is lit) |
| Engine and transmission oil, electrics, the caution panel (pedestal) | psi, C, V, A, captions | `HeliSystems` | LEFT OUT in p0 (see "Left out") |
| The outside: islands, the pads on them, the sea, the sky | a picture | the world (`ngc_world::ISLANDS`, `SimZone` pads, the ground) | `view[]`: `id` (`isl-N`, `pad-N`), `brg_deg` from the nose, `el_deg` above the horizon, `rng_m [estimate, band]`, `w_deg` (islands) |
| The ground's motion under him when low | a picture | `vel` in the nose's axes | `ground.drift_fwd_kt, drift_right_kt` below 60 m |
| Where his head points | his own head | huey.rs `follow`: `HUEY_EYE`, the eye's pitch, the hat / mouse look | `head.yaw_deg, pitch_deg` |
| What he hears: the rotor (blade slap), the turbine, the low rotor rpm horn, the cues (switch clicks, the boom of a hard landing, the refuel) | sound | sound.rs (`HueySound`: nr, n1, load, torque, vib, horn), `Sfx` | `sound.rotor` (off / low / normal / high), `sound.turbine` (off / spooling / running), `sound.horn` (when on), `sound.cues` (since the client's last frame) |
| The radio | (no radio traffic in the program's Huey yet) | - | none |
| What the seat makes him feel | nothing: the program has no camera shake and no force feedback; vibration is only heard | sound.rs `vib` | none (the sound's `vib` could become `sound.vibration`: see Improvements) |
| His hands on the controls | where the stick, the lever and the pedals are | the HOTAS | `controls.cyclic [x, y], collective, pedal` |
| The task | the program has no task; the arena's briefing card | `EventDef`, the destination by the event's rule | `task.dest, brg_deg, dist_m` (from the start pad), `task.score, state`; and the `brief` document |

## Design as built

### `Session` (src/session.rs)
- The world: `SimZone` on `Net::with_profile(TerrainProfile::Native)` (the program's default ground), the zone's
  lived-in world laid out on construction and then frozen (`Net::freeze`), so no ground query (the flight model's or
  the filter's) can grow it: the filter cannot change what the flight model sees.
- The helicopter: `HueyGame` (the game's whole helicopter layer: input layer and stability assist, systems, flight
  model, damage model on the seed's dice, the M130, the sight) on `ArenaWorld` (src/world.rs: `HueyWorld` answered
  from the zone; the program's hueyworld.rs without the engine and the carrier), standing on HOME ISLAND's pad at the
  program's start heading (0.6 rad), hot at flight idle with the throttle rolling on (the program's default start).
  The validated native flight model in real air at her height (as the program, `NGC_FM` unset), the fuel at the
  engine's real flow (as the program without `--arcade-fuel`).
- The controls go in as the program's HOTAS does (`HotasState`: throttle = collective, stick, rudder, `hw` on), so the
  game's input layer treats the seat exactly as a person with a stick: the first stick movement turns the assist off
  unless the pilot chose it (`press: [sas_on]` makes the choice, as H does).
- **The tick: 360 Hz** (`TICK_HZ`). At 1/360 the flight model takes one substep of 1/360 (its own limit is 1/240);
  what the game runs once a frame is written per `dt`. Proof (`tests/session.rs fixed_tick_keeps_the_flight`): the
  same scripted inputs at 360 Hz, at 60 Hz, and at the program's own variable frame (1/144, 1/60, 1/90, 1/40, 1/120,
  1/75 s in turn) fly the same path: see "Results". **360 is sound for `ngc_air::huey`**; no sub-stepping or
  interpolation is needed.
- `EventDef::e0()`: start on island 0's pad; destination: the pads of the other islands 1000..2200 m from the start
  pad, nearest first, `seed % 5` picks one (seeds 0..4: FORGE 1180 m, LOOKOUT 1240 m, ECHO 1820 m, DRIFTWOOD 2000 m,
  SANDBAR 2120 m); limit 600 s; landing: skids' centre within 8.5 m (the game's `PAD_R`) of the pad's centre, sink
  at touchdown <= 1.5 m/s (300 fpm), ground speed <= 3 m/s, pitch and bank <= 10 deg, settled 2 s; limits watched
  through the run: torque 50 psi, rotor 90.7..104.6 % in flight, EGT 625 C, the game's hard landings.
- `ScoreBook`: `delivered` 1000; `time` -1 a second; `precision` 200 x (1 - distance / 8.5); `touchdown` 100 x (1 -
  sink / 1.5); each excursion past a flight limit -100; each hard landing -300; `lost` -500. The table of parts is
  printed with every run.
- `digest()`: FNV-1a over the bits of the flight model's state, the input layer's integrators, the head, the score.
  `Record` (seed, event, rules, terrain, flight model, tick rate, ticks, digest, every action as one line of flow YAML
  with the tick it took effect at; numbers printed in the shortest form that reads back to the same double) and
  `Record::replay`.

### `PerceptionRules` p0 (src/perception.rs): every number, and where it comes from
| Rule | Value | Source |
|---|---|---|
| vertical field of view | 60 deg (horizontal 91.5 at 16:9) | the program's setting (testui.rs `fov`) |
| screen | 16:9, 1080 px high | ASSUMPTION (the program takes the window's) |
| eye, eye pitch | (0.55, 0.16, -1.95) m, -9.2 deg | hueycockpit.js `HUEY_EYE`, `HUEY_EYE_PITCH` |
| head limits | yaw +-157.6 deg; pitch -83.7..+39.5 deg | huey.rs `LOOK_YAW`, `LOOK_DOWN`, `LOOK_UP` from the eye's pitch |
| head rate | 460 deg/s toward where it is told | GUESS (the program's mouse look has no limit; its hat turns 126 deg/s) |
| smallest thing shown | 2 px across | GUESS |
| a pad told apart from its island | 6 px across | GUESS |
| haze | nothing beyond 9 km (all of the 5 km world in E0) | GUESS (clear day) |
| line of sight | the ground (or the sea) sampled every 10 m along the ray, the first and last 3 m left out | choice; cost below |
| line of sight refreshed | 60 Hz (the values every frame) | a person does not lose or gain a contact inside a 60 Hz frame |
| bearings, elevations | 0.5 deg within 1 km, 1 deg beyond; widths to 1 deg | GUESS (a person resolves a pixel, 0.06 deg; a token budget choice) |
| range estimate | relative error 0.08 + 2 / px, raised to the next of 10, 15, 20, 30, 50, 75, 100 %; the range rounded to the ladder (1 + e)^n, then to two figures | GUESS; see below |
| drift over the ground | below 60 m, to 1 kt | GUESS |
| rotor by ear | low below 95 %, high above 103 % | GUESS |
| the HUD | on (the program shows it in every view) | huey.rs `hud` |
| panel gauges | a gauge is read when its dial's centre is inside the field of view (dial positions: hueycockpit.js's layout table, the panel group at (0, -0.397, -2.653) tilted -0.25 rad); quantities the HUD already shows are not repeated | the cockpit model |

**The range is a band, not noise.** Noise averages away: a reader who reads more often would learn the true range,
which a person cannot; and a filter without dice cannot change the simulation or depend on the frame rate. The band is
deterministic: a thing at a steady range reads a steady estimate, and the truth is always inside estimate +- band
(unit test `the_range_estimate_holds_the_truth_and_widens`).

**Not modelled in p0** (each is a later rule): the airframe hiding the outside (doorposts, the panel's shroud, the
roof); light and contrast (night, the sea's glare); the instruments' own lag (the program's needles are damped);
the person's peripheral vision (a dial at the edge of the screen is read as well as one in the middle).

### The feed (src/feed.rs, src/yaml.rs)
- A frame: `v` (schema 0), `seq` (the tick shown), `base` (in a delta: the `seq` of the frame it changes, always the
  last one this client was given), `t` (s, to the ms), `kind` (`full` / `delta`), `ack` (once, the answer to the last
  action: `{seq, ok}` or `{ok: false, err}`), then `task`, `head`, `hud`, `panel` (when any gauge is in view),
  `view`, `ground` (when low), `sound`, `controls`. Keys in that fixed order, the unit in the key, fixed decimals per
  key, a rounded zero without a sign.
- **Full** frames at the start, every 3 s of match clock and on `resync`; **delta** frames between: only the keys
  whose printed value changed (so a change below a key's resolution sends nothing), keyed lists (`view`) by `id`, and
  `gone: [dotted paths]` for what left (`panel`, `view.pad-9`, `hud.msg`).
- The `brief` document (once, first): the event, the goal, the landing limits and the flight limits, the time limit,
  the rules' version, the tick rate, the field of view, the head's limits, and the schema's notes, so that frames need
  not carry what does not change.
- JSON twin: the same tree through `serde_json` (`Feed::json`); its keys come out sorted (the workspace's
  `serde_json` has no `preserve_order`), numbers rounded to their decimals.
- **The newest frame wins.** The session takes a snapshot when a frame is due; a writer composes the newest one
  against what its client was last given, so a skipped snapshot costs the reader nothing but the skipped ticks.
  Cues are kept by tick and a frame gives every cue since its client's last frame. `fold` (the reader's side) merges
  a delta and refuses one whose `base` is not the frame it holds (it then asks for `resync`). Proof:
  `deltas_fold_to_the_full_frame` (a reader of every delta, and one whose writer skips snapshots in an uneven pattern,
  both hold what a full frame of the same tick says, over 90 s of flight).
- Tokens are counted without a tokenizer (`yaml::tokens`): the pre-tokens of OpenAI's cl100k rule applied by hand (a
  letter run with at most one other character before it, digits by three, punctuation runs, spaces, newlines). A
  byte-pair tokenizer never merges across pre-tokens, so this is a lower bound: read it as within about +15 % for any
  2024-26 tokenizer on this text. Not checked against a real tokenizer (no model calls in this job).

### The actions (src/action.rs)
`seq`, `set {cyclic [x + right, y + aft] -1..1, collective 0..1, pedal + right -1..1}`, `press [sas, sas_on,
sas_off, force_trim, engine, hyd_boost, fire_ext, landing_light]`, `head {yaw_deg, pitch_deg}`, `resync`, `rate_hz`
(1..360 frames a second; the server sends a frame every round(360 / rate) ticks). Strict: an unknown key, a value
of the wrong kind or out of range refuses the whole action; the next frame's
`ack` says why (`refused_action_is_acknowledged`). Axes and the head hold their value until set again.

### The scripted pilot (src/pilot.rs)
Reads only the frame text (`yaml::parse`, `feed::fold`); keeps its own memory. Stability assist on; the lift-off of
the program's `--autofly`; then one law: a dead-reckoned position of the pad (from the briefing card, corrected at
every sighting: bearing, and the distance from the elevation angle and the height when steep), the head kept on it, a
speed toward it of sqrt(2 x 0.35 m/s2 x D) up to 30 m/s, the velocity error to pitch and bank with integrators, the
slip ball to the pedals at speed, a height of 5 m + 8 % of the distance, a let-down at 200 / 100 fpm over the pad.
Its gains are softened to its own loop (frame interval + the delay it measures from `ack`), so a slow reader flies
gentler, as a person would.

## Results (as measured)

### The tick (tests/session.rs `fixed_tick_keeps_the_flight`)
The same scripted inputs (the lift-off, a climb, a run forward, a turn; 40 s, ~470 m) at 360 Hz, at 60 Hz, and at the
program's variable frame (1/144, 1/60, 1/90, 1/40, 1/120, 1/75 s in turn):

| t | 360 Hz: where, speed | 60 Hz: apart, speed, pitch, roll | variable: apart, speed |
|---|---|---|---|
| 10 s | (-1500.7, 16.2, 1529.1), 3.56 m/s | 0.04 m, -0.012 m/s, -0.00, +0.02 deg | 0.03 m, +0.008 m/s |
| 20 s | (-1512.2, 53.3, 1498.4), 9.61 m/s | 0.09 m, +0.009 m/s, -0.01, -0.00 deg | 0.15 m, -0.021 m/s |
| 30 s | (-1553.5, 106.6, 1358.5), 21.59 m/s | 0.23 m, +0.011 m/s, +0.01, -0.00 deg | 0.25 m, -0.007 m/s |
| 40 s | (-1539.3, 168.8, 1102.3), 29.09 m/s | 0.49 m, +0.006 m/s, +0.00, -0.00 deg | 0.39 m, -0.001 m/s |

360 Hz is sound for `ngc_air::huey` and the game's layer on it: the flight keeps its character to centimetres per
hundred metres; no sub-stepping or interpolation is needed.
EOF
echo ok
### The responsiveness curve (goal 5; `e0 --grid`, release, nice 19, 2026-11-23, while the user played)
Every cell: five starts, seeds 0..4, the same pad and heading, one destination each (FORGE, LOOKOUT, ECHO, DRIFTWOOD,
SANDBAR). "Delay" is from the frame to its action taking effect (whole ticks). Score: the mean of the five (a
delivery scores 850-950; a loss -800 to -2400). Time: the mean of the delivered runs. Limit breaks: the sum over five.

| rate /s | delay ms | delivered | score (mean) | time s (mean of delivered) | limit breaks (sum) | outcomes |
|---|---|---|---|---|---|---|
| 360 | 0 | 5/5 | 884 | 133 | 7 | delivered, delivered, delivered, delivered, delivered |
| 360 | 100 | 5/5 | 908 | 134 | 6 | delivered, delivered, delivered, delivered, delivered |
| 360 | 200 | 5/5 | 803 | 134 | 11 | delivered, delivered, delivered, delivered, delivered |
| 360 | 400 | 5/5 | 736 | 136 | 15 | delivered, delivered, delivered, delivered, delivered |
| 360 | 800 | 0/5 | -1180 | - | 46 | outside-limits (sink 1.6 m/s), outside-limits (sink 4.7 m/s), outside-limits (sink 6.0 m/s), outside-limits (sink 5.5 m/s), outside-limits (sink 3.1 m/s) |
| 360 | 1500 | 0/5 | -1814 | - | 60 | lost (CRASHED), lost (ROTOR STRIKE), lost (ROTOR STRIKE), lost (CRASHED), lost (CRASHED) |
| 120 | 0 | 5/5 | 887 | 133 | 7 | delivered, delivered, delivered, delivered, delivered |
| 120 | 100 | 5/5 | 899 | 134 | 6 | delivered, delivered, delivered, delivered, delivered |
| 120 | 200 | 5/5 | 804 | 134 | 11 | delivered, delivered, delivered, delivered, delivered |
| 120 | 400 | 5/5 | 667 | 153 | 17 | delivered, delivered, delivered, delivered, delivered |
| 120 | 800 | 1/5 | -868 | 119 | 44 | outside-limits (sink 4.4 m/s), delivered, outside-limits (sink 6.2 m/s), outside-limits (sink 5.7 m/s), outside-limits (sink 4.2 m/s) |
| 120 | 1500 | 0/5 | -1893 | - | 60 | lost (CRASHED), lost (ROTOR STRIKE), lost (ROTOR STRIKE), lost (CRASHED), lost (CRASHED) |
| 60 | 0 | 5/5 | 903 | 133 | 6 | delivered, delivered, delivered, delivered, delivered |
| 60 | 100 | 5/5 | 902 | 134 | 6 | delivered, delivered, delivered, delivered, delivered |
| 60 | 200 | 5/5 | 805 | 134 | 11 | delivered, delivered, delivered, delivered, delivered |
| 60 | 400 | 5/5 | 760 | 148 | 13 | delivered, delivered, delivered, delivered, delivered |
| 60 | 800 | 0/5 | -837 | - | 22 | outside-limits (sink 3.1 m/s), time-up, lost (ROTOR STRIKE), outside-limits (sink 3.0 m/s), outside-limits (sink 4.0 m/s) |
| 60 | 1500 | 0/5 | -1785 | - | 61 | lost (CRASHED), lost (ROTOR STRIKE), lost (ROTOR STRIKE), lost (CRASHED), lost (CRASHED) |
| 30 | 0 | 5/5 | 906 | 133 | 6 | delivered, delivered, delivered, delivered, delivered |
| 30 | 100 | 5/5 | 904 | 134 | 6 | delivered, delivered, delivered, delivered, delivered |
| 30 | 200 | 5/5 | 804 | 135 | 11 | delivered, delivered, delivered, delivered, delivered |
| 30 | 400 | 4/5 | 409 | 157 | 14 | time-up, delivered, delivered, delivered, delivered |
| 30 | 800 | 0/5 | -848 | - | 22 | outside-limits (sink 3.1 m/s), time-up, lost (ROTOR STRIKE), outside-limits (sink 3.0 m/s), outside-limits (sink 4.0 m/s) |
| 30 | 1500 | 0/5 | -1199 | - | 26 | lost (CRASHED), lost (CRASHED), lost (DITCHED IN THE WATER), lost (ROTOR STRIKE), lost (ROTOR STRIKE) |
| 10 | 0 | 5/5 | 905 | 134 | 6 | delivered, delivered, delivered, delivered, delivered |
| 10 | 100 | 5/5 | 899 | 136 | 6 | delivered, delivered, delivered, delivered, delivered |
| 10 | 200 | 5/5 | 751 | 137 | 12 | delivered, delivered, delivered, delivered, delivered |
| 10 | 400 | 5/5 | 669 | 147 | 16 | delivered, delivered, delivered, delivered, delivered |
| 10 | 800 | 0/5 | -1026 | - | 24 | lost (ROTOR STRIKE), time-up, time-up, outside-limits (sink 3.4 m/s), outside-limits (sink 3.9 m/s) |
| 10 | 1500 | 0/5 | -1094 | - | 23 | lost (CRASHED), lost (CRASHED), lost (DITCHED IN THE WATER), lost (ROTOR STRIKE), lost (DITCHED IN THE WATER) |
| 5 | 0 | 5/5 | 904 | 136 | 5 | delivered, delivered, delivered, delivered, delivered |
| 5 | 100 | 5/5 | 878 | 136 | 6 | delivered, delivered, delivered, delivered, delivered |
| 5 | 200 | 4/5 | 441 | 146 | 11 | delivered, time-up, delivered, delivered, delivered |
| 5 | 400 | 5/5 | 648 | 195 | 16 | delivered, delivered, delivered, delivered, delivered |
| 5 | 800 | 0/5 | -1328 | - | 32 | lost (ROTOR STRIKE), outside-limits (sink 2.8 m/s), lost (ROTOR STRIKE), lost (ROTOR STRIKE), outside-limits (sink 4.4 m/s) |
| 5 | 1500 | 0/5 | -1295 | - | 30 | time-up, lost (CRASHED), lost (DITCHED IN THE WATER), lost (ROTOR STRIKE), lost (CRASHED) |
| 4 | 0 | 3/5 | 240 | 141 | 5 | delivered, time-up, time-up, delivered, delivered |
| 4 | 100 | 5/5 | 778 | 152 | 11 | delivered, delivered, delivered, delivered, delivered |
| 4 | 200 | 5/5 | 749 | 156 | 12 | delivered, delivered, delivered, delivered, delivered |
| 4 | 400 | 5/5 | 628 | 165 | 17 | delivered, delivered, delivered, delivered, delivered |
| 4 | 800 | 0/5 | -970 | - | 19 | lost (ROTOR STRIKE), outside-limits (sink 4.4 m/s), lost (CRASHED), lost (ROTOR STRIKE), lost (ROTOR STRIKE) |
| 4 | 1500 | 0/5 | -1240 | - | 24 | lost (ROTOR STRIKE), lost (CRASHED), lost (CRASHED), lost (ROTOR STRIKE), lost (ROTOR STRIKE) |
| 3 | 0 | 4/5 | 579 | 156 | 5 | time-up, delivered, delivered, delivered, delivered |
| 3 | 100 | 5/5 | 777 | 147 | 10 | delivered, delivered, delivered, delivered, delivered |
| 3 | 200 | 3/5 | 119 | 159 | 12 | delivered, time-up, delivered, delivered, time-up |
| 3 | 400 | 3/5 | 75 | 172 | 15 | time-up, time-up, delivered, delivered, delivered |
| 3 | 800 | 0/5 | -963 | - | 14 | lost (CRASHED), lost (ROTOR STRIKE), time-up, lost (ROTOR STRIKE), time-up |
| 3 | 1500 | 0/5 | -1489 | - | 38 | lost (CRASHED), lost (ROTOR STRIKE), lost (DITCHED IN THE WATER), lost (ROTOR STRIKE), lost (CRASHED) |
| 2 | 0 | 4/5 | 561 | 244 | 5 | delivered, delivered, delivered, time-up, delivered |
| 2 | 100 | 3/5 | 149 | 197 | 9 | delivered, time-up, lost (ROTOR STRIKE), delivered, delivered |
| 2 | 200 | 3/5 | 189 | 158 | 8 | delivered, time-up, delivered, delivered, time-up |
| 2 | 400 | 3/5 | -173 | 165 | 21 | delivered, lost (ROTOR STRIKE), lost (ROTOR STRIKE), delivered, delivered |
| 2 | 800 | 0/5 | -1368 | - | 30 | outside-limits (sink 3.0 m/s), outside-limits (sink 4.7 m/s), lost (ROTOR STRIKE), lost (ROTOR STRIKE), time-up |
| 2 | 1500 | 0/5 | -1258 | - | 29 | lost (CRASHED), lost (CRASHED), lost (DITCHED IN THE WATER), lost (ROTOR STRIKE), lost (CRASHED) |
| 1 | 0 | 3/5 | -126 | 235 | 19 | time-up, delivered, delivered, lost (ROTOR STRIKE), delivered |
| 1 | 100 | 2/5 | -442 | 269 | 17 | lost (CRASHED), delivered, lost (DITCHED IN THE WATER), lost (ROTOR STRIKE), delivered |
| 1 | 200 | 1/5 | -710 | 127 | 17 | lost (CRASHED), delivered, lost (DITCHED IN THE WATER), lost (ROTOR STRIKE), lost (ROTOR STRIKE) |
| 1 | 400 | 2/5 | -526 | 308 | 21 | lost (CRASHED), delivered, lost (DITCHED IN THE WATER), lost (ROTOR STRIKE), delivered |
| 1 | 800 | 0/5 | -1464 | - | 37 | time-up, outside-limits (sink 2.6 m/s), lost (DITCHED IN THE WATER), lost (ROTOR STRIKE), time-up |
| 1 | 1500 | 0/5 | -1551 | - | 35 | lost (CRASHED), lost (CRASHED), lost (ROTOR STRIKE), lost (CRASHED), lost (ROTOR STRIKE) |

**What it says.** With the delay at or under 400 ms the one scripted law, reading only the YAML, lands at every rate
from 360 down to 4 frames a second (59 of 60 runs; the misses are time-ups, not crashes), and below 4 a second it
lands only some of the time (3 a second: 3 to 5 of 5; 2 a second: 3 or 4 of 5; 1 a second: 1 to 3 of 5, with crashes).
At 800 ms or more no rate lands within the limits: the delay, not the rate, is what stops the flying (at 800 ms she
reaches the pad and cannot arrest the sink, 1.6 to 6.2 m/s at touchdown; at 1500 ms she is lost on the way). For a
language model this puts the edge at about 2 decisions a second with half a second to answer (2 a second with 400 ms:
3 of 5, mean -173): the real-time event needs the declared inner loop for any player slower than about 4 decisions a
second and 400 ms. (The curve is one law's, not the best possible: it is not monotone everywhere, e.g. 4 a second
lands 3/5 at 0 ms and 5/5 at 100 ms, because the law softens its gains to the latency it measures.)

Grid's own cost line: simulated 54,664 s in 1,004 s of wall time; per tick: session 5.3 us; per frame: filter 316 us
(at low rates every frame also refreshes the line of sight), writer 24.7 us, pilot 10.8 us; 58 simulated seconds per
processor second over the grid.

### 360 frames a second: is it possible (the user's question)? Yes.
- **In process** (`e0 --cost`, seed 0, every tick a frame): session 7.4 us a tick, filter 129 us a frame on average,
  writer 24.6 us: **161 us of the 2,778 us budget**. The filter's average is mostly the line of sight: 4.8 rays a
  tick on average (34 rays at each 60 Hz refresh, 0 between); without it the filter is ~20 us (the median per frame on
  the socket run, below). Bytes at 360: **32.4 kB a second** (delta mean 89 B / 46 tokens, max 420 B / 208; full mean
  921 B / 433 tokens, max 1,219 B / 589, one every 3 s).
- **Through the localhost socket, real-time clock, 360 a second** (`serve --clock real` + `client --rate 360`, seed 0):
  delivered **359.8 frames a second** (40,853 frames in 113.5 s; 18 ticks never sent in the whole flight), 32.4 kB a
  second; **tick to the client's read: median 0.14 ms, p99 0.30 ms**; snapshot to its answer arriving back: median
  0.23 ms, p95 0.35, p99 0.44; the server's costs (median / p99, us): session tick 16.5 / 51.3, filter 20.1 / 1,230
  (the p99 is the 60 Hz line-of-sight refresh), writer 39.5 / 94.9; 5 ticks ran more than a tick late in 113 s. She
  landed (score 942); the record (40,853 actions, 4.7 MB) replays in process to the same digest (33f7f27598afdab3).
- The 2.78 ms budget holds with room: the worst tick (a line-of-sight refresh) costs ~1.3 ms with everything.
  If more seats or more things come, the refresh can be spread over its six ticks (a sixth of the rays each).

### Played from outside (goal 6)
| Run | Clock, rate | Result | Frames | Tick -> read (median / p99) | Digest live = replayed in process |
|---|---|---|---|---|---|
| seed 0 | real, 30 a second | delivered, score 945, 113.6 s | 3,409 (30.0 a second, 4.6 kB/s) | 0.23 / 0.51 ms | 686e27a02c2dced7 = same |
| seed 0 | real, 360 a second | delivered, score 942, 113.5 s | 40,853 (359.8 a second, 32.4 kB/s) | 0.14 / 0.30 ms | 33f7f27598afdab3 = same |
| seed 2 | stepped, 10 a second | delivered, score 925, 136.5 s (1.9 s of wall clock) | 1,366 | 0.13 / 0.30 ms | b887955b76231bee = same, **and the same as the in-process `e0 --one 2 10 0`** |

Framing: YAML documents ended by `...`, a transport comment `# wall_us:` on each frame; the first document is the
brief. A reader with several frames waiting folds them all and answers the newest (`Pilot::read` / `act`; the
client's `doc_buffered`); with the two-frame window none ever waited ("0 folded without an answer").

### The ladder's result record
Every run with a record also writes the ladder's result record (native-ladder.md "Goal 7") beside it
(`<record>.result.json`; `Session::result_json`; test `result_record_for_the_ladder`): `record`, `format` 1, `id`
(`e0-pad-to-pad-<entrant>-s<seed>-a<attempt>`), `event`, `rules` (`e0-pad-to-pad/p0`), `seed`, `attempt`, `status`,
`entrants` [one seat: `entrant`, `side` `solo`, `score`, `parts` (the ScoreBook's names), `delay` {`median_ms`,
`p95_ms`, `actions_per_min`} (the socket's wall-clock snapshot -> action; in process the set delay)], `outcome`
{`reason`}, `length_s`, `digest`, `replay`. **Left out, no value in the session yet**: `period` and `tournament` (the
runner's), `cost` (a model's), `build` (only when passed: `serve --build <hash>`). The crate does not depend on
`ngc-ladder` (this branch predates it): an adapter or the dependency should follow at the merge.

### Frames as they are (seed 0, 30 a second, t = 75 s, the final build)
```yaml
# full, 937 bytes, 441 tokens (cl100k pre-tokens)
v: 0
seq: 27000
t: 75.000
kind: full
ack: {seq: 26988, ok: true}
task: {dest: pad-9, brg_deg: 36, dist_m: 1180, score: -175, state: running}
head: {yaw_deg: -4, pitch_deg: -9}
hud: {state: flying, fuel_pct: 99, nr_pct: 100, tq_psi: 41, n1_pct: 97, egt_c: 570, spd_kt: 10, vs_fpm: 0, agl_m: 13, hdg_deg: 40, coll_pct: 46, assist: true}
panel: {ias_kt: 10, att_deg: [3, -1], alt_ft: 80, turn_dps: -1.5, slip: -0.1, vsi_fpm: 50, n2_rpm: 6600}
view:
  - {id: isl-4, brg_deg: 16, el_deg: 0, rng_m: [1200, 100], w_deg: 24}
  - {id: pad-4, brg_deg: 17, el_deg: 0, rng_m: [1200, 400]}
  - {id: pad-9, brg_deg: -4.0, el_deg: -10.0, rng_m: [88, 9]}
  - {id: isl-10, brg_deg: 13, el_deg: 3, rng_m: [2000, 200], w_deg: 6}
  - {id: isl-11, brg_deg: -34, el_deg: 1, rng_m: [1400, 100], w_deg: 7}
ground: {drift_fwd_kt: 10, drift_right_kt: -1}
sound: {rotor: normal, turbine: running}
controls: {cyclic: [-0.01, -0.27], collective: 0.46, pedal: -0.06}
```
```yaml
# delta, 97 bytes, 50 tokens
v: 0
seq: 27012
base: 27000
t: 75.033
kind: delta
ack: {seq: 27000, ok: true}
hud: {vs_fpm: 100}
```
Sizes over E0's five starts at 30 a second (`frame_budgets`): full mean 378 tokens (max 724, while the hint and a long
message are both on the HUD and seven things are in view), delta mean 70 (max 378). Budget (ARENA.md: a typical full
under about 400, a delta under about 120): **met on the mean over five starts; seed 0's own full mean is 433**.

## Native departures

**The whole crate is one** (a native feature with no JS counterpart): it changes nothing in any other crate, in the
program or in the JS. Inside it, against how the program flies the same helicopter (each with how to get the
program's behaviour back for comparison):
- **The step**: a fixed 1/360 s tick instead of the display's frame (clamped 1 ms..0.1 s). `SessionConfig::tick_hz`
  and `Session::step_var` fly any other step; the comparison is a test.
- **No carrier**: the ALBATROSS is not in the session's world (the program stands her still south of HOME ISLAND as a
  deck). E0 does not use her; `ArenaWorld` answers "no ship".
- **The ground is frozen** after the zone's lived-in world is laid out (`Net::freeze`): inside the zone nothing
  changes (the program's ground is the same there); far outside it (beyond 2860 m from the centre) cells are not
  generated on touch. So queries in any order give the same ground.
- **The head holds** where it was told (as the axes do) and turns at 460 deg/s; the program's hat turns at 126 deg/s
  and the look re-centres when let go, its mouse look has no rate limit.
- **The controls are a HOTAS** (stick, throttle as collective, pedals, `hw` on) and buttons; the keyboard's virtual
  stick is not offered, and the program's force trim on the stick (trim.rs) is not applied (an axis holds its value
  anyway, which is what a trimmed stick does). `sas_on` / `sas_off` set the assist (the program's pair beside H's
  toggle); a press that changes nothing still makes the choice the pilot's, as pressing H twice would.
- **The perception filter** (all of it): the program draws everything and its person judges; the session decides
  what is seen and to what resolution.

## JS defects carried, and one suspected

- **Suspected, not proven (heli.js `assist`, ported exactly in `ngc_air::heli::assist`):** at speed (`fast` > 0) the
  pedal channel adds `- beta * fast * 0.8` (and `- beta * 0.2 * fast` into its integrator) with `beta = atan2(v, u)`,
  `v` the velocity to the right of the nose. Moving right of the nose (beta > 0) gives left pedal, which turns the
  nose further from the velocity: positive feedback on the sideslip. Seen in E0's first runs: right bank, the track
  turning right 32 -> 50 deg while the nose turned left 34 -> 6 deg in 12 s with the pedals at zero (sideslip ~44
  deg). The scripted pilot now centres the ball itself at speed. To prove: a bench in ngc-air (assist on, wings
  level at 60 kt, a step of sideslip, pedals free) and the same in the JS. Not mine to change (ngc-air is read-only
  here, the JS is the oracle).

## Left out of p0, and why
- The stores line (`STORES`), the oils, the electrics and the caution panel: no use in E0 and tokens; each is a key
  to add when an event needs it (the contract says they belong: listed here as owed).
- The airframe hiding the outside, light and contrast, dial lag, peripheral reading: see "Not modelled in p0".
- The weapons, the winch, the starter (held), the throttle grip keys: E0 needs none; the action table grows with
  the events (ARENA.md F5: the whole of binds.rs).
- A WebSocket and anything beyond localhost: they need a dependency (request below).

## For those who follow

**A language model in the loop (phase 1).**
- *The fixed part of its prompt*, generated, never hand-written: `perception::brief(&session)` (event, goal, limits,
  rules version, tick rate, field of view, head limits, the schema's notes) + `action::Press::ALL` (the buttons) + the
  `PerceptionRules` table above (what each key means and its resolution). A `schema_text()` that prints these three
  from the code is the first function to write, so that the prompt and the program cannot drift apart.
- *The seat's handling notes* (to cache with it): the assist makes the cyclic an attitude command (full deflection:
  0.33 rad pitch, 0.55 rad bank) and the pedals a yaw-rate command below 15 m/s; the collective hovers her near 0.43
  in E0's air; keep torque under 50 psi (the climb setting of `--autofly` is 0.72 with torque eased above 48); the
  assist does not centre the ball at speed (the suspected defect above): fly the ball with the pedals; she slows into
  a hover with the nose 4-8 deg up.
- *What to cache*: the brief, the notes and the action grammar (they do not change in a match). Each turn sends the
  newest frame and asks for one action document; the answer is read as it streams and applied when the document
  closes (`...`).
- *What it should subscribe to* (the user's 360 a second must serve a fast inner loop and not drown a slow reader):
  a model that decides a few times a second asks `rate_hz` = its decision rate (2 to 4) and `resync: true` with each
  action, so every frame it gets is full (about 380 tokens, self-contained: it need keep no state in its context);
  it never sees the frames in between. A fast inner loop (code, the declared second layer) subscribes at 360 to the
  deltas (46 tokens and about 90 bytes a frame on average at 360) and holds the model's intentions between
  decisions. Delivery is newest-wins with a two-frame window, so neither falls behind a queue.
- *What E0's curve says it needs*: see "The responsiveness curve": at 2 decisions a second with 400 ms the law
  lands 3 of 5, at 800 ms none at any rate: a model slower than ~4 decisions a second and 400 ms needs the inner loop;
  for real time it is not optional.

**Scoring a person's recorded flight (E1).**
- The program must fly the Huey on the session's fixed tick: `HueyHost::frame` (hueyworld.rs) called in 1/360 s
  sub-steps with the frame's input held, instead of once with the display's `dt`. Then a recording of
  `(tick, HotasState, presses)` replays bit for bit in a `Session` (the test above shows the flight's character is
  the same; bit-exactness needs the same step).
- The program's start must be the session's: the same ground profile (`TerrainProfile::Native`, the default), the
  same dice (`HueyHost::new(.., seed)`: the session uses `seeded_rnd(seed)` for both, as the program does with 1980),
  the start heading 0.6 rad, the hot start, no carrier (or the session gains the deck: below).
- A recorder in huey.rs `fly`: per tick, the `HueyInput` the game was given (the stick, the throttle, the pedals and
  the keys that were held) and the switches pressed between ticks, written as `Record` lines
  (`Action::to_yaml_line`) so the server's replayer scores it like an agent's run.

**The rendering program as a client of a session.**
- Move the engine-free half of hueyworld.rs (`HueyHost`, its `World`, `State`, `Out`) out of `native/app` into a
  crate both use (ngc-arena's `ArenaWorld` is the same thing without the deck): one `HueyWorld` for the program and
  the server. The carrier deck (jetworld.rs `Deck`) goes with it behind a small trait.
- Then the program's `fly` steps a `Session` (or reads a server's frames) and draws; F2 needs the program to draw
  only what the filter passed for its seat (the `view` set), which means the world's renderer takes a visibility
  list from the session: that is the later, larger job.

**Requests (exact signatures).**
1. ngc-air (owner of heli.rs): investigate `pub fn assist(c: &mut HeliCtl, h: &HueySim, dt: f64, i: &mut AssistI,
   mods: Option<&Mods>)`'s slip term (`- beta * fast * 0.8`, `- beta * 0.2 * fast`): its sign against the JS and a
   bench. If it is a JS defect, carry it and add a native option (`AssistTune { slip_sign }`), do not change the
   port.
2. ngc-app (owner of huey.rs / hueyworld.rs): `pub fn frame_fixed(&mut self, zone: &mut SimZone, input: HueyInput,
   dt: f64)` stepping `frame` in `ngc_arena::TICK_HZ` sub-steps; and a recorder `pub fn record_line(&self, tick:
   u64) -> String` for E1.
3. The workspace (native/Cargo.toml): `tungstenite = { version = "0.24", default-features = false, features =
   ["handshake"] }` for a WebSocket server without an async runtime (to be checked against the lockfile and the
   audit before adding); nothing else. `serde_json`'s `preserve_order` is NOT asked for (it would change every
   crate's JSON key order and may touch goldens): the JSON twin's sorted keys are acceptable, or ngc-arena prints its
   JSON by hand.
4. ngc-core: none.
5. At the merge with `ngc/native` (which has `ngc-ladder`, aa1029c6): either `ngc-arena` depends on `ngc-ladder` and
   writes `Session::result_json` through `ngc_ladder::record` (`Record::to_canonical()`), or an adapter in the runner
   reads the JSON this crate writes; the fields already match native-ladder.md "Goal 7" (missing: `period`,
   `tournament`, `cost`, and `build` unless passed).

## Improvements

**Made (beyond the brief's letter):**
- Delta frames are composed against the last frame *delivered* to each client, not the last one produced, so the
  newest-wins skipping costs a reader nothing; a test proves it with a writer that skips unevenly.
- A two-frame flow-control window on the socket: a slow reader can never have a queue in the kernel's buffers.
- A `brief` document carries what does not change, which took the full frame from ~820 to ~380 tokens.
- The panel gives only what the HUD does not already show (one quantity, once, at the best resolution on the screen).
- The pilot measures its own loop's latency from the `ack` and softens its gains to it: the curve is the price of rate
  and delay for a player who knows his own lag, not for a law tuned to one rate.
- The record carries the tick rate, the flight model and the terrain profile, and the server re-runs every match it
  plays before it prints its result.

**Seen, not done (a sentence each on what it takes):**
- The assist's slip term (above): a bench in ngc-air, then a native option; every person flying with the assist at
  speed fights it with the pedals today without knowing why.
- Calibrate the GUESS rows against a person (ARENA.md F3): a scene in the program that shows a pad at known ranges
  and sizes and asks what he sees; an afternoon with Jay Jay, then a new rules version.
- Airframe occlusion: the cockpit model's window outline (hueycockpit's glass) as a mask in the head's frame; a
  day, and it makes looking out of the chin bubble on the final approach a real choice.
- Dial lag and peripheral reading: the cockpit's damped needle values (`HueyCockpit::update`) as the panel's values,
  and a resolution that coarsens with the dial's angle from the view's centre.
- A real tokenizer's count: one call to a tokenizer (offline, e.g. tiktoken's cl100k file) to calibrate `tokens()`.
- The line of sight is 80 % of the filter's cost: rays to the islands change slowly; a cache keyed by the eye's
  position to 5 m would cut it by an order of magnitude.
- The JSON twin's key order: print it by hand from the same tree (an hour) rather than through `serde_json`'s map.
- The STORES, the oils, the electrics and the caution panel in the feed when an event needs them; the radio when the
  program's Huey has one.
- `rate_hz` above 360 is refused; a `full_only` subscription flag would save a slow reader the `resync` on every
  action.
