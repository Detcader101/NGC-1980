# Findings: the new on-foot controller (ngc/native-soldier1, brief native-briefs/soldier1.md; SOLDIER.md job 1)

### State (rewritten at every commit)
- Done (committed): crate `ngc-soldier` (controller, data, inputs, world trait and box world, frames into ticks,
  physiology, weapon stand-in and recoil pattern, the old controller headless, measurements, arena actions and
  observation; 19 tests; trace in `evidence/native-soldier1/trace.md`); the program behind `NGC_SOLDIER=new`
  (`soldierfoot.rs`, marked blocks in foot.rs, binds.rs, main.rs, the app's Cargo.toml), linted for Windows; the owed
  runs' script `native/tools/soldier1-owed.sh` (not run); findings sections 1-12, departures, improvements.
- In progress: nothing.
- Next (for the orchestrator / job 2-3): run `soldier1-owed.sh` when the screen is free; on merging app-units1 make
  `binds::SOLDIER` u16 (it becomes 512 by itself); after appfoot2, the pad into `soldierfoot::read`.
- Do not trip: no game window while `/tmp/PICTURE-HOLD.txt` exists; the program is linted for Windows only
  (`cargo clippy -j 2 -p ngc-app --target x86_64-pc-windows-gnu --target-dir target/win`).

## 1. The state and the step as built

`Soldier::step(&Input, &mut impl SoldierWorld)` advances one tick of 1/360 s; `Soldier::view() -> View` gives position,
velocity, stance (and the change under way), lean, the eye and the camera's yaw / pitch / roll, the aim ray, the
sights' progress and precision, the weapon's carriage, sprint / walk / vault, three hit volumes (head, torso, legs:
capsules that move with the lean), rounds, mode, reload, heart rate, breath, stamina, water depth. `Stepper` turns frames
into ticks (`frame(dt, &FrameInput, ..)`): whole ticks counted in tick units (1/60 s = 6 ticks exactly, 1/144 s = 2, 3,
2, 3 ...), the frame's mouse turn spread evenly over its ticks, presses given to the first tick, a frame with no tick
(above 360 fps) carried to the next; the drawn view is the last two ticks blended for positions (≤ 1 tick, 2.8 ms,
behind) and the newest tick's angles (the look is never drawn behind the mouse).

Order inside a tick: look (always) → toggles (walk, aim / lean toggles, selector) → vault key (probe; start or
`NoVault`) → stance keys (headroom and the prone body's room; `StanceBlocked`) → stance progress (smootherstep eye path,
prone eye moves ahead of the root) → sprint (forward only, standing, not aiming / firing / leaning; latched above 12 %
reserve, dropped at 5 %) → the weapon's carriage (down 0.25 s, up 0.2 s; canted to 0.6 while reloading) and the sights
(per-weapon time, × 1.2 while the weapon comes up, out 1.3× faster) → the move (speed table, ADS cap, load, injuries,
direction, Tobler on a two-half grade probe, wading; a first-order response τ 0.06 s, 0.12 s into a sprint above the
run; deck carry; walls by capsule push-out with the inward velocity removed; rises over a step slide axis by axis;
floor, step smoothing, fall, landing) → lean (critically damped, ω 28; the head sphere kept out of walls) → gait phase,
footsteps → physiology → sway → trigger / reload / shot (the shot leaves along the aim ray of that tick, before its kick)
→ the recoil's transient, the landing dip and the flinch (exact critically damped springs) → events.

Locks: only the vault and a stance change to or from prone (moving, firing and the sights are held; the look, the lean
and a reversing stance key are not). Everything else answers in its tick (test `golden_rule_every_input_answered_in_its_tick`).

## 2. The numbers

Every number is a named constant in `native/crates/ngc-soldier/src/data.rs` with its source sentence (SOLDIER.md's
table, findings part 2's C rows and 2c "Ours", the source's data). The main ones: tick 1/360; eye 1.62 / 1.12 / 0.36;
capsule r 0.30, prone r 0.20 over 1.8 m; step up 0.45 smoothed ω 45 (95 % in 0.105 s), step down 0.55; speeds walk
1.52, run 2.74, sprint 5.5 × (0.78 + 0.22 stamina), crouch 1.4 (walk toggle 1.0), prone 0.5, ADS 1.5 / 1.1 / 0.3;
backwards × 0.6, sideways above a walk × 0.8; load × clamp(1 - 0.007 (L - 20), 0.55, 1.05) above a walk; response
τ 0.06 s (sprint τ 0.12); stance times stand↔crouch 0.28, stand→prone 0.80, prone→stand 1.10, crouch→prone 0.62,
prone→crouch 0.73 at 20 kg; lean 0.32 / 0.25 / 0.20 m and 12° / 10° / 6°, ω 28; weapon down 0.25 s / up 0.2 s; ADS
M16A1 0.32 linear, M60 0.50 slow, M1911A1 0.22 fast; sway base 0.42 / 0.28 / 0.11 MOA; recoil climb 0.012 s × J × rise,
transient ω 24, jitter 15 %; bob 1 / 2 / 3 cm; landing dip 0.12°/(m/s) ≤ 1°, ω 19 (under 5 % by 0.3 s: test `a_landing_dips_at_most_one_degree_and_settles`); vault ≤ 1.1 m high, ≤ 0.6 m deep,
0.42 + 0.18 h s.

## 3. `SoldierWorld`

`floor(x, z, y, step) -> f64` (the highest walkable top at or below y + step; `INFINITY` = a rise taller than the step,
blocks like a wall; `NEG_INFINITY` = nothing) and `push_out(&Capsule) -> Option<Contact>` (deepest penetration, horizontal
normal) are required; `headroom`, `water_depth`, `surface`, `rest_at`, `carrier` (a deck's point velocity and turn
rate) and `vault_edge` (default: `probe_vault`, built on `floor` / `push_out` / `headroom`) have open-world answers.
The upright capsule starts above the step height (the floor query owns kerbs, stairs and slopes); prone it lies along
the body. `BoxWorld` (a height function, boxes, water, a moving deck strip) is the test world, also usable by the
arena's test rooms. Tests on built worlds: a 45° wall (slides 3+ m in 3 s, never inside it), a 1:5 slope (slower, on
the ground), a 0.3 m step (walked up, the eye's largest move in a tick < 2 cm), a 1 m ditch (falls in, lands, the bank
stops him, the vault gets him out), a 1.5 m ceiling (stopped standing, passes crouched, cannot stand under it).

## 4. The vault and the Golden Rules' tests

Vault (`the_vault`): over 1.0 × 0.3 m in 0.60 s, 0.6 × 0.2 m in 0.53 s, 1.1 × 0.6 m in 0.62 s; lands beyond, clear of the
wall; weapon up ≤ 0.25 s after; 1.3 m refused (`NoVault`); onto a 1 m platform (no drop within 0.6 m) lands on top.
Path: a Hermite curve from the entry speed to the exit speed (no velocity jump), the feet clear the top by 5 cm, the eye
tucks 0.45 m at mid-vault; landing dip from the drop. Golden Rules: `golden_rule_every_input_answered_in_its_tick`
(move, look, crouch, prone, lean ×2, aim, fire, walk, selector, vault (answered by `NoVault`), reload, sprint, breath
hold), `golden_rule_only_vault_and_stance_drop_lock` (prone change holds move and fire, then releases; a crouch moves and
fires through), `golden_rule_reload_cancelled_to_shoot` (a tactical reload 1 s in: magazine out, the chambered round
fired within 0.25 s, then honestly empty).

## 5. New against old (`evidence/native-soldier1/trace.md`, `cargo run --release -p ngc-soldier --example trace`)

At 360 fps (the other rates in the evidence file; the new controller's numbers differ between rates only by the frame's
sampling of the measurement, its state is bit-identical):

| | new | old (MarineSim) | target |
|---|---:|---:|---|
| walk: 90 % of speed | 0.139 s | 0.339 s | ≤ 0.15 |
| run: 90 % of speed | 0.139 s | 0.594 s | ≤ 0.15 |
| sprint: 90 % of speed from still | 0.217 s | 1.586 s | into sprint ≤ 0.3 (C6) |
| run: stop to 10 % / distance | 0.139 s / 0.161 m | 0.383 s / 0.563 m | ≤ 0.15 s / ≤ 0.3 m |
| sprint: stop to 10 % / distance | 0.139 s / 0.314 m | 0.778 s / 2.341 m | ≤ 0.8 m |
| ADS walk speed | 1.50 m/s | 1.20 m/s | 1.5 |
| stand→crouch / crouch→stand | 0.281 / 0.281 s | 0.664 / 0.736 s | 0.25-0.3 |
| stand→prone / prone→stand | 0.803 / 1.103 s | 1.617 / 2.353 s | 0.7-0.9 / 1.0-1.2 |
| lean to 95 % / 99 % | 0.169 / 0.239 s | 0.239 / 0.250 s (linear 4/s) | 0.15-0.2 |
| to the sights (M16A1) | 0.322 s | 0.281 s | 0.32 ± 0.01 |
| sprint → first shot (hip) | 0.192 s | 0.214 s | ≤ 0.25 |
| sprint → sights | 0.356 s | 0.281 s (the old one has no sprint-out penalty) | ≤ 0.4 |
| recoil recovery to 10 % | 0.189 s | 0.469 s | 0.15-0.25 |
| frame-rate dependence (10 s script, 60 / 144 / 360) | none: 120 of 120 checkpoints bit-identical | ends 7.6 mm apart | bit-identical |
| step cost | 0.6 µs a tick (221 µs a second of play) | 110 µs a 60 fps frame (6.6 ms a second) | |

## 6. A2, A3, A7 (movement part) at the three rates

A2 and the stance / lean / sights rows: the trace's tables at 60, 144, 360 (all within their targets at every rate;
at 60 fps the measured times read up to one frame later, 0.150 s, because the measurement samples frames). A3: 120 of
120 checkpoints of the full state (every field, printed in round-trip form) equal at 60 / 144 / 360
(`a3_bit_identical_at_60_144_360`). A7 movement: only the vault and the stance drop lock (above).

## 7. Recoil

M16A1 auto (750 /min), aimed, standing, 10 rounds: the aim at each shot 13.6, 35.6, 53.6, 73.7, 92.6, 111.6, 126.2,
137.6, 150.1, 165.3 MOA above the start (≈ 0.25-0.33° a shot: the pattern builds from 0.8 to 1.2 of the base over five
shots, the horizontal walks one way by the weapon's family); 144 MOA of it stays after 1 s (he pulls it down); the
transient recovers to 10 % in 0.19 s. M60 (550 /min) 9 rounds in 1 s: 155 MOA, recovery 0.19 s. Both: the soldier's
state after the trace bit-identical at 60 / 144 / 360. The old Marine (its selector not worked by the harness) fired 2
rounds in the same trigger hold, recovering in 0.47 s.

## 8. Sway

Peak half-amplitude of the aim ray over 20 s aimed and still: standing 1.33 MOA (target ≤ 1.5), crouched 0.89 (≤ 1.0),
prone 0.35 (≤ 0.4); breath held 0.18 / 0.12 / 0.05.

## 9. The program's side (`NGC_SOLDIER=new`; default the old path) and what is owed

`native/app/ngc-app/src/soldierfoot.rs` (new) and marked blocks (`soldier1`) in `foot.rs`, `binds.rs`, `main.rs` and
the app's `Cargo.toml` (the `ngc-soldier` dependency; the workspace already lists it).
- **The new soldier** moves, changes stance, leans, sprints, aims (the sights' progress), sways, vaults and carries the
  camera in first person (eye; yaw, pitch, roll as YXZ Euler angles); `Stepper` at 360 Hz from the frame's keys and
  mouse (raw counts × 0.0022 rad × `--sens`, ÷ (1 + 0.6 × sights) as before).
- **`SoldierWorld` on `FootGround`**: `floor` = the ground's `floor` (the old protocol: INFINITY = too high; below
  -1e8 = nothing); `push_out` = the ground's `collide` with a vertical circle (prone: three along the body; the head: a
  short one), the push it makes is the contact; `headroom` = a floor found above the feet within the asked height
  (a deck overhead, an upper floor); `water_depth` = the seabed below the sea's 0 (the old walker's rule), none on a
  deck; `surface` from the ground's sample; `carrier` = the deck's `plat_vel` at his feet when he stands on it
  (`v + w × r` as `ah1t.rs` / `rb.rs` take it).
- **The stopgap weapon and viewmodel**: the old Marine (MarineSim) keeps the weapon (trigger, rounds, reloads,
  malfunctions, ballistics, impacts, gun sounds) and the first-person viewmodel. Before his step he is put where the new
  soldier stands, aimed along the new aim ray (his sway and recoil zeroed), his weapon lowered while the new one's is
  (so he fires only when the new soldier could); his move, stance, lean, jump and sprint keys are withheld. After it his
  shots kick the new view (`Soldier::external_weapon`, `external_shot`: the Siege pattern by his weapon's data), and his
  state is set from the new one for the viewmodel and the breath's sound; the new soldier's footsteps, landings, stance
  changes and gasps are added to his events in the old form for the sound binding.
- **Keys** (the binding table's `soldier_*` actions on a new craft bit `SOLDIER`, read only while the new soldier is on,
  so they claim no key on the old path, and appfoot2's "program keys" claim does not take them): lean Q / E (held;
  `NGC_SOLDIER_LEAN=toggle`), crouch C, prone Z, vault Space, sprint Shift (from the hip), breath hold Shift (in the
  sights; its own action), walk toggle Left Ctrl. **Nothing moved**: these are the Marine's own keys (Q / E were
  already his lean on foot; in the aircraft and vehicles they stay the pedals and the gears, other crafts' bits). Space
  no longer jumps with the new soldier (no jump, SOLDIER.md). `--ads-toggle` works as before (the old input latches
  the right button).
- **Scripted runs**: `NGC_SOLDIER_SCRIPT="t:token,..."` (fwd back left right stop sprint crouch prone lean_l lean_r
  lean_off aim aim_off vault walk breath turn:<deg>); the summary prints the controller's cost a frame, its ticks, the
  kicks taken from the old trigger and the eye's largest move in a frame.
- **Linted**: `cargo clippy -j 2 -p ngc-app --target x86_64-pc-windows-gnu` clean. **Not run** (the user was playing:
  no window). **Owed**: `native/tools/soldier1-owed.sh` (runs through `win-run.sh` into `%USERPROFILE%\NGC-1980-soldier1`,
  `WSLENV` set for the variables): `walk-new` / `walk-old` (the same start on the road by `--autowalk`, new script
  against the old autowalk), `stand`, `crouch`, `prone`, `lean-left`, `lean-right`, `aimed`, `aimed-lean`,
  `prone-lean`, `vault` (presses the key every second walking forward: no wall of known height at the start; a built
  wall is job 6's), `sprint`.
- **Merges**: `git merge-tree` against `ngc/native-appfoot2`: clean. Against `ngc/native-appunits1`: only the
  conflicts it already has with `ngc/native` (main.rs's system tuple, Cargo.lock). **After app-units1 is merged**
  (crafts become u16 with COBRA 64, AMTRAC 128, BOAT 256) `pub const SOLDIER: u8 = (EVERY + 1).next_power_of_two();`
  fails to compile: make it `u16` and it is 512 by itself. **After appfoot2**: the console pad does not drive the new
  soldier yet (its foot axes go to the old Marine's collector): `soldierfoot::read` should take pad.rs's foot stick.

## 10. Beyond the base: what each needs of this controller (brief goal 6)

| Feature (job) | State it needs | `SoldierWorld` / inputs | Built here |
|---|---|---|---|
| Seats: board, change, leave (6) | a mode beside on-foot: `Mounting { t, seat }` (≤ 0.6 s, cancellable) and `Seated { seat }` (look limits from the seat, no move); the eye path kept continuous by easing from `view().eye` to the seat's eye | none: `seats.rs` (`query_offers / board / change_seat / leave / board_foot / leave_foot`) through the program; the use key is `Buttons::VAULT` ("vault_use"); seat digits as a new `Input.seat: Option<u8>`; leaving = `place()` + the deck / craft velocity into `deck_v` | `place`, `deck_v` |
| Moving platforms (1, tests 6) | none more: on the ground the deck's point velocity and turn carry him each tick; leaving it into the air keeps the deck's velocity | `carrier(x, y, z) -> Option<Carrier { v, yaw_rate }>` | yes (frame rule; `FootGround::carrier` on the ALBATROSS) |
| Wading, swimming, a dive (6) | `swimming` (one state: rifle slung = raise 0, 0.8-0.9 m/s, the body at depth - 1.45 as the source), a dive with its own breath (45 s) | `water_depth` (exists); a dive key (`Input` bit) | wading slow-down, the depth in the view |
| Ladders (6) | `Climb { ladder, t }` at 1.1 m/s, rungs every 0.3 m, off at the top ≤ 0.5 s, a jump-off cancel | `ladder_at(x, z, y, r) -> Option<Ladder { base, top, yaw }>` (the old protocol has it; the program maps it) | no |
| Casualty: drag, carry, aid (10) | `Carry { kind, who }` with its speed cap (`medical::{drag_speed, carry_speed}`), the weapon's carriage target 0 while the hands are busy, set down by one key (rifle up ≤ 0.5 s) | a "who is at hand" query belongs to the war, not the world | `Mods` (the medical effects on speed, sway, stance times) |
| Inventory and weight (10) | `body.load` from the inventory's mass | none | `set_load` (top speed, sprint endurance, stance times; never the response: tested) |
| Real weapon manipulation (3, 11) | the old crate's `Weapon` instead of `Gun`; the weapon's busy state as the carriage target (as the reload is now) | none | `external_weapon` / `external_shot` (the hook); `Gun` stand-in with the honest magazine on cancel |
| Grenades (11) | `Cook { t }` (one hand: carriage 0.5), release to throw ≤ 0.6 s | a grenade button bit | no |
| Parachute (12) | `Chute { v, steer }` as an air mode (move axes steer, the use key flares), landing into the stand or a roll (the landing dip exists) | `wind_at(x, y, z)` (default calm) | landing dip |
| Prone on slopes, death (4) | the prone body's plane from the floor at the capsule's ends (`floor` already answers it), `Mods.dead` → everything locked | none | the 1.8 m prone capsule |
| Voice, orders (after 12) | none (never blocks the rifle) | push-to-talk and the order wheel as buttons | no |

## 11. For the arena and the war (brief goal 7)

The actions are the control table's: `ngc_soldier::arena::input_of(&[(name, value)])` takes the axes `move_x move_y
look_yaw look_pitch` and the buttons by their table names (`Buttons::ALL`: sprint, walk, crouch, prone, lean_left,
lean_right, aim, fire, reload, fire_selector, breath_hold, vault_use) into one tick's `Input`; the arena steps it at its
360 Hz (F6) exactly as the program's `Stepper` does. **The war's AI soldier feeds the same step**: a heading to walk is
a look and a move axis, "take cover" a crouch or prone, "suppress" aim and fire, so its sway, recoil, breath and
fatigue are the player's (F5); a soldier far away can be stepped less often only by grouping ticks (job 7 decides,
the state stays bit-exact per tick).

The seat on foot, in the form of native-arena.md's "The seat" (`ngc_soldier::arena::observe`; the perception filter
of others and of sound is the arena's, F2-F4):

| What he has | Unit and resolution as shown | Where it comes from | Feed |
|---|---|---|---|
| The view: first person from the eye, the camera's heading and pitch | a picture; heading to 1°, pitch to 1° (a person reads them from the picture and the compass) | `View::{eye, cam_yaw, cam_pitch, cam_roll}` | `heading_deg`, `pitch_deg` (and `view[]` by the arena's filter) |
| His stance and a change under way | stand / crouch / prone; the change's progress | `View::{stance, stance_to, stance_progress}` | `stance`, `stance_to`, `stance_progress` |
| His lean | -1 left .. 1 right (the picture tilts) | `View::lean` | `lean` |
| How fast he moves | felt from the picture; to 0.1 m/s | `View::vel` | `speed_ms` |
| The sights and the weapon's carriage | sights 0..1, weapon up 0..1 | `View::{ads, raise}` | `sights`, `weapon_up` |
| Sprinting, vaulting | yes / no | `View::{sprinting, vault}` | `sprinting`, `vaulting` |
| Rounds in the weapon | as the program's HUD shows them | `View::rounds` | `rounds` |
| Reloading | its progress (the hands in the picture) | `View::reload` | `reloading` (-1 none) |
| His breath and how winded he is | heard (breath held, breathing hard) | `View::{holding_breath, stamina, exertion}` | `breath_held`, `winded` |
| Sway and recoil | seen as the sights move (not a number for anyone) | in the aim ray | none (F5: they apply to whoever holds the controls) |

## 12. Requests

None to ngc-core, the workspace or `ngc-infantry` (its public calls were enough: `weapons::{definition, data,
recoil_impulse}`, `soldier::{tobler, metabolic_demand}` (the latter as the test's oracle), `locomotion::step_length`,
`marinesim::MarineSim` (headless comparison), `footsim::WalkerWorld`, `inventory::Inventory`, `weapons::ItemAllocator`).
The program's `native/app/ngc-app/Cargo.toml` gained `ngc-soldier.workspace = true` (marked).

## Native departures (what the JS / the old path does, what the new controller does, why; the old behaviour: `NGC_SOLDIER=old`, the default, and `ngc_soldier::oldpath` headless)

1. **Fixed 360 Hz tick** instead of the frame cut into 1/120 s sub-steps with look, stance and actions only in the
   first: the same inputs give the same state at every frame rate (A3; ARENA F6, F9).
2. **Movement response**: a first-order lag on the velocity, τ 0.06 s (0.12 s into a sprint above the run), the same at
   every load, instead of constant acceleration 4.2 / braking 6.5 m/s² scaled by the load (90 % of a run in 0.14 s,
   not 0.59 s; a stop from a run in 0.16 m, not 0.56 m; from a sprint 0.31 m, not 2.34 m): "little inertia, quick
   stops" (Siege), load lowers the top speed and endurance, not the response (findings 2c).
3. **One speed table** (walk 1.52, run 2.74, sprint 5.5, crouch 1.4, prone 0.5, ADS 1.5) instead of soldier.js's and
   footsim.js's two (sprint 5.8, crouch 1.0 / 2.1, crawl 0.32 / 0.55, ADS 1.2).
4. **Stance times** 0.28 / 0.80 / 1.10 s (stand↔crouch / stand→prone / prone→stand) instead of 0.45-0.5 / 1.1 / 1.6
   (× load), the load factor taken relative to the 20 kg the table is for; a crouch is not a lock (move and fire through
   it; the source caps the speed at 0.3 m/s during any change); changes to or from prone lock move and fire.
5. **Lean**: a critically damped spring (95 % in 0.17 s) instead of a linear 4 /s; 0.32 / 0.25 / 0.20 m and 12° / 10° /
   6° instead of 0.34 / 0.30 / 0.20 and 14° / 12° / 6°; the head is kept out of walls; leaning ends a sprint.
6. **Sway at the calm scale** (base 0.42 / 0.28 / 0.11 MOA instead of 3.2 / 2.0 / 0.9), exertion capped at 3×, the
   breath hold also damps the drift to 20 % and lasts at most 8 s; in the sights the sway moves the camera itself (the
   camera is the sight line; the source eased the camera toward the bore).
7. **Recoil**: Siege's per-weapon pattern (build-up 0.8 → 1.2 over five shots, a fixed horizontal walk per weapon,
   15 % seeded jitter) on the source's numbers (climb 0.012 × J × rise stays; the transient's spring ω 24 instead of
   11, recovering in 0.19 s instead of 0.47 s); no separate camera shake or viewmodel kick spring in the controller.
8. **Sights**: M16A1 0.32 s (the data's 0.28), M60 0.50, M1911A1 0.22, precision by the class's curve; from a lowered
   weapon × 1.2; the weapon comes up from a sprint in 0.2 s (the source: 0.25 s both ways).
9. **Grade**: read over two half-lengths so a kerb or a stair is walked, not slowed for (the source slows to 0.26 m/s
   in front of a 30 cm step).
10. **No jump**; Space vaults (≤ 1.1 m high, ≤ 0.6 m deep, or onto a ledge).
11. **Camera**: bob 1 / 2 / 3 cm peak to peak by speed and none in the sights (the source: 1.8 / 3.5 / 5.5 cm by gait,
    × 0.3 in the sights, eased at 12 /s); a step's height eased out of the eye in ≈ 0.1 s (the source snapped the feet
    with `min(1, dt × 18)`); a landing's dip ≤ 1°.
12. **Prone body**: a horizontal capsule 1.8 m long (the source: a 0.6 m cylinder), the prone eye 0.62 m ahead of the
    pelvis.
13. **Frames into ticks**: the frame's mouse turn spread over its ticks (the rendered turn is the same; the path while
    turning and moving no longer depends on the frame rate); positions drawn ≤ 1 tick (2.8 ms) behind, angles never.

## Improvements

Made: everything above; the trace (`examples/trace.rs`) and the old controller driven headless (`oldpath.rs`) so any
later job can put its numbers beside the old ones; the box world (`BoxWorld`) for the arena's test rooms; the program's
scripted runs (`NGC_SOLDIER_SCRIPT`).

Seen and not done (a sentence each on what it takes):
- **The viewmodel follows the new soldier only as far as the old Marine's state carries it**: job 3's weapon on the body
  removes the stopgap (the old Marine's weapon, rounds and viewmodel) altogether.
- **A hit's flinch is not wired** in the program: on the old Marine's hit events call `Soldier::flinch(yaw, pitch)`
  with the direction of the round (a few lines in `soldierfoot::after_old`).
- **The console pad (appfoot2) does not drive the new soldier**: after that merge `soldierfoot::read` takes pad.rs's
  foot stick and buttons.
- **Prone turning**: the prone body turns about the pelvis at any rate and a wall pushes him; a turn-rate limit and a
  "feet blocked" rule for prone (the source's 1.6 rad/s) belong with job 4's prone animation.
- **Weapon inertia on screen** (the weapon lagging the view a little, never the aim ray: SOLDIER.md) is the viewmodel's
  job 3 / 4.
- **Interpolation**: positions are drawn up to one tick behind; extrapolating the last tick by the remainder would
  remove the 2.8 ms (worth it only if A1 measures it).
- **A frame-rate cap** (`--fps n`) in the program would let A3 be shown in the program itself; today only `--vsync`.
- **The stand-in `Gun`'s tactical reload** loses nothing to the inventory (6 spare magazines, stand-in): job 10.
- **SWEEP.md's on-foot rows** (F1, F2, the man on foot) can now point at this crate: the orchestrator's to update.

## What was not verified

- **The feel itself**: no one has held it. What he should try first: W from still and let go (the 0.14 s start and
  stop), A / D strafing at a run, Q / E lean while strafing and while aimed, C and Z (stance times), Space at a low
  wall, Shift then right-click (sights from a sprint, 0.36 s) and left-click (first shot 0.19 s), B to auto and a
  burst (the climb he pulls down).
- **The program was not run** (no window while he plays): the camera's Euler order and roll sign, the old viewmodel
  following the new state, the sound events in the old form, `FootGround`'s `push_out` through circles, the headroom
  probe, the water depth and the deck's carry are linted, not seen. A1 (input to the first frame in-engine) unmeasured.
- A4-A6, A8, A9 belong to the body and animation jobs (2-5).
- The old controller's recoil at full auto (the harness did not work its selector: 2 rounds in the trigger hold).
