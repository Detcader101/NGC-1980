# The program's controls (ngc/native-appcontrols)

### State (rewritten at every commit)
- Done and committed: goal 1 (d5eb21a4 .. 301b6c70, merged into ngc/native); goals 2-6 (10f27f7a, 7eed8d06, 6cfbcb8f,
  4eee566a: binds.rs, trim.rs, steer.rs, testui.rs with the pause menu and settings, the jeep interpolation, scripted
  HOTAS / --act); every check of the table below run on 2026-11-14 and read (evidence/, "What the runs showed").
- 2026-11-17 (the successor after the reboot): ngc/native 42a44a41 merged (f375779f). On foot joined the bindings
  (FOOT bit, `craft_foot` F8, Y out / Y into the nearest craft; the screen and the pause take foot.rs's input and
  free the cursor; tomcat.rs on_demand reads the action); on foot's key help shown as the crafts' (dcc6fc95); the
  pause ducks the sound to 15 %, the volume setting at once (9b21cae4). Proven by runs: Y out (c7_huey_y_out), Y in
  (c7_foot_y_in: Huey -> Foot -> Huey), F9 on foot with W held 450 frames: he did not move (c7_foot_screen).
- Written, NOT yet run (the picture queue was frozen by the orchestrator while the user plays; the batch
  scratchpad/appcontrols/list5.txt via shots.sh is SIGSTOPped mid-queue, its results land in
  C:\Users\jayjay\NGC-1980-native-controls\shots): c7_foot_pause (Escape on foot: PAUSED, he stands still), c7_jet_renew
  and c7_m151_renew (regressions after the merge), c8_pause_duck (`the sound at 15 % (ducked by the pause)`),
  c8_foot_help (no key list on foot after ten seconds). If the batch is gone, rerun those five lines of list5.txt.
- Next: read those five reports; nothing else is open in this job's scope.

## 1. The four quick ones

### a. The hat looks round in every craft
- **The Huey** (`huey.rs` `follow`, `look_step`): in the seat the hat turns the head at the jets' rates (2.2 rad/s round,
  1.6 up / down) and the right mouse button looks too; let go, it eases back to centre (e^-6t, as the jets). Limits fit
  her cabin: 2.75 rad (158 deg) either way, so that from the right seat he sees the cabin and the door gunner behind him
  over the left shoulder and the right door gunner's place over the right; 1.3 rad (74 deg) down, through the chin
  bubble at his feet; 0.85 rad up (the roof windows). Turned far round he leans (inboard and forward to see past the
  seat's armoured wing, outboard to the door), and looking far down he stoops forward a little.
- In the chase view the hat (or the mouse) swings the camera right round her and up or down; let go, it swings back
  astern lazily (e^-1.5t).
- The JS game's hat aims the weapons in the Huey (`ctl.hat_x` -> `Z.aim_off`, +-15 deg). `Flight::look_hat` (true by
  default) gives the hat to the look and the game a centred hat; false gives the JS's aiming hat back.
- **The vehicles and the tanks** (`drive.rs`): the hat is fed to their own look (`play.look`) as mouse motion at the
  same rates, and their cameras are told the look is held while it is, so each seat, hatch and sight looks with the
  hat as with the right mouse button (the gunner's seat aims the gun with it, as with the mouse).
- **The jets** already had it (jet.rs, tomcat.rs).

### b. The Huey's sight: down and up as two functions
- The backquote still toggles (`doSwitch('sight')`). Beside it (hueyworld.rs `Key::SightDown` / `SightUp`): **K swings
  the sight down, J flips it back up**; each calls the game's toggle only when the sight is not already there (a press
  that changes nothing says "DOWN ALREADY" / "STOWED ALREADY"), so the game's own message, sound and switch animation
  are kept. The game still swings it down by itself when he fires with it stowed; J puts it away after.
- The reticle lamp: M toggles (`sightLamp`); `LampOn` / `LampOff` exist as functions (no key by default: for the
  bindings screen). The brilliance: = a quarter brighter (`sightBril` below full; at full it stays instead of the JS's
  wrap to a quarter), - a quarter dimmer (the knob back: the JS has only `brighter`; the program sets `bril` and says
  and sounds what `doSwitch` does for a turn).
- The report: `huey sight: DOWN (deployed) | UP (stowed), reticle lamp on | off, brilliance n %`.

### c. Backspace: a new craft where this one started, in every craft; the ejection made deliberate
- **The Huey**: as before (`HueyHost::reset`: a new Huey on the pad).
- **The F/A-18A and the F-14A** (`JetGame::renew`, `TomcatGame::renew`): the craft replaced by a fresh one
  (`JetCraft::new(JetPlay::new(9.0))`, `TomcatCraft::new(TomcatPlay::new(9.0))`) and the commander's launch that F6 / F7
  gives: on cat 1, engines turning, tanks and stores from the fleet's, whatever became of the old one (flying, wrecked,
  ejected, parked). Refused while the other jet holds cat 1 (main.js `catBusy`: the message says so and the old jet is
  kept); a launch that fails for another reason puts the player back in the UH-1H. The Tomcat comes back in the pilot's
  seat.
- **The ejection** (both jets): Backspace is no longer the game's eject (`JetKeys::eject` is never set by a key);
  **Ctrl+E three times within two seconds** pulls the handle (the game's own command, `P.cmd('eject')` twice: armed,
  then out); the first two pulls say "EJECT - CTRL+E n MORE". E with Ctrl held is not the rudder. The HOTAS 4's eject
  button (11) held a second still ejects, as hotas.js binds it.
- **The vehicles** (`drive.rs` `renew`, `Tanks::renew`): a new M151A2 / M35A2 / M60A3 / M113A2 at its motor pool slot,
  cold as at the start, the player in the driver's seat with the view he had. Backspace is no longer passed to the
  vehicles' own key handlers (none of them used it).
- The HUD's key line of each craft says it ("Backspace new Hornet  Ctrl+E x3 eject", "Backspace: a new M60A3"); the
  report counts it (`jet controls: new Hornets (Backspace) n, ejected yes|no`, the same for the Tomcat and
  `drive controls: new vehicles (Backspace) n`).

### d. Steering with weight (`steer.rs`)
The vehicle simulation is not touched: `WheeledPlay` is handed the steering wheel's position as a racing wheel hands
it (`WheeledInput::wheel`, `WheelRead::steer`: the game sets its `steer` to it), the tanks' `ArmorPlay` the yoke's or
laterals' position as an analog stick (`ArmHotas::stick`; the game slews it at its own 3/s). `NGC_STEER=js` gives the
JS's steering back (the keys and the stick straight to the game). Only the driver's seat is shaped.

**The wheeled vehicles' wheel** (`Wheel`, `WheelSpec`): the position `u` is a fraction of full lock.
- **The box.** M151A2: manual recirculating ball, about 24:1 over the road wheels' +-27 deg (`steer_max` 0.47 rad):
  **3.6 turns lock to lock**. M35A2: the hydraulically assisted box, **about 6 turns** over +-23 deg (0.40 rad). These
  are reasoned from the ratios such boxes have and the lock in ngc-ground's specs, not taken from a TM: a TM's figure
  should replace them when one is found (an Improvement below).
- **The hands.** Turns a second: the M151 0.9 standing (an unassisted box scrubbing the tyres) and 1.8 rolling; the
  M35 1.5 and 1.8 (assisted); slowing with speed to half at 50 km/h (the M151) / 40 km/h (the M35): a driver turns
  carefully at speed.
- **The lock a key asks for**: the lock that gives 0.30 g (the M151) / 0.22 g (the tall M35) at this speed
  (`atan(wheelbase * a / v^2)`), full lock at a crawl; held longer than half a second it asks for up to twice that over
  the next second (a deliberate turn). So a tap at 80 km/h is a lane change. (The JS's floor of 12 % of full lock at
  any speed, `steer_limit`, is what rolled her: 3.2 deg at 80 km/h is over 1.3 g on paper.)
- **The stick or the pedals** are a position for the wheel: deflection with a gentle curve near the centre
  (`x (0.4 + 0.6 x^2)`), times a lock that narrows with speed (a quarter of full lock at least); the hands still move it.
- **Let go**: the caster brings it back, its pull growing with speed (1.4 / 1.0 of full lock a second at speed, half of
  that at 18 / 22 km/h) and easing near the centre; standing still the wheel stays where it was left but for a slow
  creep (0.04 / s), as a stopped vehicle's does.
- **The HOTAS with a wheel**: the game reads none of the HOTAS when a wheel is given, so the program hands on its lever
  (once moved, as the game takes it), its toe brakes and the stick's aft half as the wheel's pedals, and its buttons
  (pickle = engine, view, gear = next seat, trigger = horn, flaps = lights, wheel brake = parking brake) as the game
  would have.

The headless check (`scratchpad/appcontrols/steercheck`: `steer.rs` on Linux, 120 steps a second; a key held 2.5 s,
then let go):

| | 0 km/h | 30 km/h | 60 km/h | 80 km/h |
|---|---|---|---|---|
| M151A2: lock a press asks for (held 1.5 s) | 100 % | 19 % (39 %) | 4.9 % (9.7 %) | 2.7 % (5.5 %) |
| M151A2: to it / back to centre | 1.99 s / stays | 0.26 s / 0.69 s | 0.11 s / 0.27 s | 0.09 s / 0.17 s |
| M35A2: lock a press asks for (held 1.5 s) | 100 % | 30 % (60 %) | 7.6 % (15 %) | 4.3 % (8.5 %) |
| M35A2: to it / back to centre | 1.99 s / stays | 0.78 s / 1.41 s | 0.41 s / 0.51 s | 0.35 s / 0.34 s |

**The tanks** (`Tiller`, `TillerSpec`): the M60A3's yoke is pulled at 2 / s (half a second to full) and comes back on
its centring spring at 4 / s; the M113A2's laterals pulled at 3 / s and spring forward at 6 / s; a key's reach narrows
with speed as the game narrows a key's (`steer_floor` / `steer_kmh`: 0.35 / 40 and 0.22 / 30), since the game does not
narrow an analog input. The game's own slew (3 / s) follows.

The report: `drive controls: ... steering with weight (steer.rs); the tanks' M60A3 yoke +0.00, M113A2 laterals +0.00`
and, per wheeled vehicle steered, `steer M151A2: n presses; while steering the most roll r deg, lateral g g, upright`
with a line per press (its speed, the time to the hands' lock, the peak lock, how long held, the time back to centre).

## 2. One binding scheme (`binds.rs`)
- **Actions, not keys.** `binds::DEFS` lists every function (109 actions): its id, its label, the crafts that answer
  it (bits: the UH-1H, the wheeled vehicles, the tanks, the F/A-18A, the F-14A), its default keys (chords: a key, or a
  modifier with a key) and HOTAS buttons, and per craft the key code its game is handed for it. `binds::read`
  (PreUpdate, after the keyboard and the scripted keys) polls the HOTAS once (hotas.rs: the crafts no longer poll) and
  fills `Ctl`: the actions held and pressed in the craft the player is in, the game's key codes, the HOTAS state.
- **The crafts read actions.** The Huey's whole input (`huey.rs` `fly`: the switches, `heli.js Keys`, the starter, the
  grip, the weapons), the jets' program keys and their `JetKeys` (built from the codes the actions hand the game), the
  vehicles' and tanks' hand-over, seats, Y, Backspace, parking brake, fire.
- **The game's own keys pass through.** A key no action of the craft claims reaches the game under its own code (the
  tanks' seat-by-seat keys, the vehicles' gunner's arrows); a code an action hands the game is only ever handed by that
  action (rebind the Hornet's gear to K and G no longer lowers it).
- **Chords.** While a modifier's chord is down, the plain bindings of its key are not held (LCtrl+E ejects and is not
  right rudder), and while the chord's key is down the modifier is not its own plain binding (RCtrl is collective down
  in the Huey and the trims' modifier: RCtrl+; trims without lowering the collective).
- **The HOTAS** keeps hotas.js's fourteen slots (`SLOTS`: what each does is the game's, per craft: the gear slot is the
  Huey's stability assist and the vehicles' next seat); each slot's button is rebindable, every axis (roll, pitch,
  throttle, twist, rudder, the toe brakes) can be moved to another device axis and inverted, and any button can be bound
  to any action besides.
- **Saved** beside the program as `bindings.txt` (`act <id> = <key>, <Mod+Key>, button <n>`; `slot <name> = <n>`;
  `axis <name> = <n | auto> [inverted]`), read at start; deleting it, or End twice on the screen, gives the defaults.
- **The HUD's key help** is made from the bindings in force (`binds::key_line`), shown for ten seconds after taking a
  craft and while F12 is held (SWEEP "a clean screen": the help is no longer a permanent line on the picture; the full
  list is the F9 screen).

### The binding table, before and after
Before: each craft matched keys in its own file (huey.rs, jet.rs / tomcat.rs through ngc-air's `JetKeys` and key
handlers, drive.rs / tanks.rs through ngc-ground's). After: one table; "=" means the same as before.

| Function | UH-1H | M151 / M35 | M60 / M113 | F/A-18A | F-14A |
|---|---|---|---|---|---|
| bindings and test screen | F9 (new) | F9 (new) | F9 (new) | F9 (new) | F9 (new) |
| pause and the menu | Escape (new) | Escape (new) | Escape (new) | Escape (new) | Escape (new) |
| key help (held) | F12 (new) | F12 (new) | F12 (new) | F12 (new) | F12 (new) |
| frame time | F11 (new) | F11 | F11 | F11 | F11 |
| into a craft | F1 - F7 = | = | = | F1 - F5 before (F6 / F7 were passed to the game), now F1 - F7 | F1 - F6 before, now F1 - F7 |
| out on foot | F8 (2026-11-17, the on-foot merge) | F8 | F8 | (F8: "Y: back to the UH-1H first") | = |
| view | V = | V = | V = | V = | V = |
| look | hat (new), RMB (new) | RMB =, hat (new) | RMB =, hat (new) | hat =, RMB = | hat =, RMB = |
| hat mode | \ (look / aim) (new) | - | - | \ (look / trim) (new) | \ (look / trim) (new) |
| a new craft where it started | Backspace = | Backspace (new) | Backspace (new) | Backspace (was eject) | Backspace (was eject) |
| eject | - | - | - | LCtrl+E x3 (was Backspace held) | LCtrl+E x3 (was Backspace held) |
| get out / Y | out on foot (2026-11-17; was "not ported") | out on foot (was "not ported") | out on foot (was "not ported") | back to the UH-1H = | back to the UH-1H = |
| seats | - | ] Tab next, [ prev = | = | - | [ or ] = (either) |
| engine | I = | I = | I = | I = | I = |
| stick / cyclic | W S A D, arrows = | (throttle, brake, steer: W S A D =) | = | W S A D, arrows = | = |
| pedals / rudder | Q E = | (gears E Q =) | = | Q E = | Q E = |
| collective / throttle down | LCtrl, Z; RCtrl (new) | - | - | LCtrl, Z, PgDn; RCtrl (new) | = |
| throttle idle / cut-off | - | - | - | End / RCtrl+End (new) | End / RCtrl+End (new) |
| trim here / release / reset | T / RCtrl+T / LCtrl+T (new) | - | - | = (new) | = (new) |
| trim keys (DCS) | RCtrl + ; . , / Z X (new) | - | - | = (new) | RCtrl+; and RCtrl+. (was ; and ', JS's own trim keys) |
| FORCE TRIM switch | RCtrl+H (new; the JS: HOTAS slot 6 only) | - | - | - | - |
| sight toggle / down / up | ` = / K / J (new) | - | (the gunner's E =) | - | - |
| reticle lamp / brilliance | M (new) / - = (new) | - | - | - | - |
| flares / chaff | Insert ; / Delete ' = | - | - | Insert ; / Delete ' = | Insert / Delete =; ; and ' now too (were trim) |
| gun | F X = | F (and LMB) = | LMB F = | F X = | F X = |
| gear / hook / flaps | - | - | - | G / H / L = | = |
| flaps up / down a step | - | - | - | 1 / 2 (new) | 1 / 2 (new) |
| speed brake / in / out | - | - | - | O = / 3 / 4 (new) | = |
| wheel brakes / left / right / parking | - | Space (handbrake) =, P parking (new) | Space = | . = / unbound (new) / unbound (new) / P (new) | = |
| lights | N (landing light) = | O = | (the game's) | N = | N = |
| horn | - | H = | - | - | - |

**On foot** (2026-11-17, after the on-foot agent's merge): the Marine is a craft of the bindings (`FOOT`) for the
program's own actions only: F1 - F8 hand over (F8 itself answers nothing on foot), F9 the screen, Escape the pause,
F11 / F12, and **Y gets into the nearest craft he can reach** (the UH-1H or a vehicle's driver's seat, the same
reach as the F-keys': "NOTHING WITHIN REACH" otherwise). His own keys (WASD, R, B, C / Z / X, 1 - 4, V...) are
marine.js's, read by foot.rs, not rebindable yet (Improvements).

Disagreements removed: F6 / F7 handed to the vehicles' and jets' own key handlers; Backspace ejecting in the jets
while it gives a new Huey in the Huey; the Tomcat's ; and ' trimming while they are flares and chaff in the Hornet and
the Huey (now flares and chaff everywhere, the trim on DCS's RCtrl keys in every aircraft); Y meaning nothing in the
Huey and the jeep but "not ported" in the tanks; the hat looking in the jets and aiming in the Huey (now looking
everywhere, `\` for the other mode).

Disagreements kept, and why: **lights** are N in the aircraft and O in the vehicles (N is the vehicles' gearbox mode,
which the JS's drivers know; moving both is a change for nothing a player gains); **H** is the Huey's assist, the
jets' hook and the vehicles' horn (three different functions of three crafts: each is the JS's); **E / Q** are the
pedals in the aircraft and the gears in the vehicles (the same: different functions); **the tanks' seat-by-seat keys**
pass through as the JS has them (a binding per seat role is a table of its own: Improvements).

## 3. Controls a DCS pilot expects
What the real aircraft (or the DCS module) gives the pilot's hands, what the ported layer takes, and what was done.

| Function | Aircraft | The game's input | Done |
|---|---|---|---|
| force trim (trimmer: the stick's deflection becomes the trim, the stick then re-centred) | UH-1H | none (heli.js's FORCE TRIM only holds the keys' virtual stick) | **built** (trim.rs on the HOTAS stick and pedals: T, held release RCtrl+T, reset LCtrl+T) |
| pedal trim | UH-1H | none | **built** (RCtrl+Z / X; the trimmer's pedal axis) |
| cyclic trim keys | UH-1H | the keys' stick held by FORCE TRIM | **built** (RCtrl+; . , /: on the HOTAS through the trimmer, on the keys' stick when FORCE TRIM holds it) |
| FORCE TRIM switch | UH-1H | `doSwitch('trim')` | **bound** (RCtrl+H; HOTAS slot 6 as the JS) |
| pitch trim | F-14A | `JetKeys::trim_up / trim_dn`, the hat with `lookhat` false | **bound** (RCtrl+. / ;, the hat in trim mode) |
| roll and rudder trim | F-14A, F/A-18A | none | **built** on the HOTAS stick and pedals (trimmer); **asked for** with keys alone (below) |
| pitch trim | F/A-18A | none (CAS holds 1 g hands off: "FCS DIRECT - NO TRIM") | **built** on the HOTAS stick (trimmer); keys alone asked for |
| trim hat | F-14A, F/A-18A | `actions.lookhat` | **built**: `\` switches the hat between look and trim |
| reset to take-off trim | jets | the F-14A's `a.trim` (launch: 0.02) | **built** (LCtrl+T: the trimmer to none, the F-14A's stabilizer trim to its launch value) |
| wheel brakes left / right | jets | `brake_l`, `brake_r` (toe brakes) | **bound** (unbound keys by default; bindable to buttons) |
| parking brake | jets, M151 / M35 | `cmd('pbrake')`; the vehicles' `click('park')` | **bound** (P) |
| flaps up / down a step | jets | the flap cycle (`KeyL`) | **built** (1 / 2: the cycle pressed as often as it takes) |
| speed brake in / out | jets | the toggle (`KeyO`), `actions.airbrake` held | **built** (3 / 4) |
| throttle idle / cut-off | jets | `thr`, `cmd('engines')` | **built** (End: the lever to idle; RCtrl+End: shut down when running) |
| nose-wheel steering on / off | jets | none: the nose wheel always follows the rudder (`Airframe::steer = ctl.yaw`) | **asked for** |
| external lights | jets, Huey | `cmd('lights')`, `doSwitch('light')` | bound (N) |
| handbrake, gears, lights, horn | vehicles | the game's keys | bound (Space, E / Q, O, H) |
| handbrake (brake), lights | tanks | the game's keys | Space bound; the rest pass through |

**Asked for** (ngc-air, exact signatures): `JetInput::trim: [f64; 3]` and `TomcatInput::trim: [f64; 3]` (roll,
pitch, yaw offsets added to the controls whatever flies them: the keys' virtual stick included), so that the jets
trim with the keyboard alone; `Airframe::nws: bool` (and `JetInput::nws_toggle: bool`) so that the nose wheel castors
unless nose-wheel steering is engaged, with `steer = if nws { ctl.yaw } else { 0.0 }`. ngc-ground: `ArmorInput::keys`
as `Vec<&'static str>` (a `String` per held key per frame now, SWEEP 17). sound.rs (the sound agent's):
`Sound::set_volume(&self, v: f32)` so that the pause can duck the sound and the settings' volume applies at once.

## 4. The bindings screen (`testui.rs`), and 5. the test menu
- **F9** opens it over the game in every craft (F9 is free in every craft; F8 is the on-foot agent's); **Escape**
  pauses (the simulations, the war, the effects and the carrier stand still: `testui::running` on their systems;
  `Time<Virtual>` paused) and opens it on the menu: resume, bindings, axes and devices, test menu, settings, quit.
  The mouse chooses a row, a click is Enter, the wheel scrolls. While it is open the keyboard is the screen's (`Ctl::blocked`); the HOTAS still flies the craft (axes can be tested
  in flight).
- **Bindings**: every action of the craft with its keys and buttons, lit `[ON]` while held; the HOTAS slots with their
  buttons and what each does here. Enter (replace) / Insert (add), then a key, a modifier with a key, a modifier alone
  (pressed and let go) or a HOTAS button; Delete unbinds; Home the row's defaults; End twice all defaults. Saved at once.
- **Axes and devices**: each axis as a bar with the device's raw reading and what the craft is handed; Enter then a
  movement binds it, I inverts, - / = its dead zone and [ / ] its curve (roll, pitch, twist, rudder; saved as
  `shape <axis> = <dead zone> <curve>`, hotas.js's 0.04 / 0.06 and linear by default); the trimmer's and the steering wheels' state; every device with its axes, buttons held
  and hat.
- **Test menu**: into any craft; the UH-1H onto the home pad, the ALBATROSS's deck, the air base's runway
  (`HueyHost::put_at`); bloom, TAA, the sun's shadows, contact shadows on and off; the frame time (also F11: mean and
  99th percentile of the last two seconds, top right).
- **Settings** (saved to `settings.txt`): the field of view of every seat and chase view (one setting instead of
  three: SWEEP 24), the mouse look's sensitivity, the volume (at once since 2026-11-17: `Sound::set_volume`, a marked
  block in sound.rs; **the pause ducks the sound to 15 %**, `testui::duck`), vertical
  sync (on by default in play: SWEEP small thing 6; a picture run keeps it off), the look's level (next start), how long
  the key help shows.
- **The interface scales with the window's height** (`UiScale`, 1 at 1080: SWEEP small thing 7).

**Adding to the test menu** (for the sound board, the effects' cases): in the plugin's or main.rs's build,
`crate::testui::entry(&mut app, "sound", "the sound board", |world: &mut World| { ... })`. Entries are listed by page
in the order added; `run` gets the whole world when Enter is pressed on it; `testui::close(world)` closes the screen
(and unpauses) for an entry that hands the player somewhere. `Ctl::inject` (an action's index, `Binds::index(act)`)
presses an action at the next frame, as the craft entries do.

## The jeep drawn between its steps (SWEEP's third item)
`WheeledPlay` steps at a fixed 60 Hz; at 150 frames a second the vehicle and its camera moved on two frames of five.
drive.rs `Pose` keeps the pose of the last two steps and the frame's fraction into the next (`play.acc * 60`); the
model's root and the camera (carried rigidly from the last step's pose to the drawn one) are drawn in between, one step
behind the simulation, which is not touched. `NGC_LERP=off` draws at the last step as before. The report: `drive camera
above 10 km/h: n frames, m without travel (p %), speed ... mean, ... deviation`.

## SWEEP.md's small things in these files
Done: 5 (`--press` names every key the bindings know: `binds::key_of`), 7 (UI scale), 8 (RCtrl collective down; the
jets' throttle down too), 12 (the hand-over keys are actions, claimed in every craft: no F-key reaches a game), 13 (Y
answers "walking is not ported" in the Huey, the vehicles and the tanks; in the jets it is the way back to the UH-1H),
16 (the device list is compared in place, built only when it changed; the pads are still cloned under the reader's
lock), 17 (the game's key codes are static names: no allocation per held key, but for the tanks' `ArmorInput::keys`,
which takes `String`s: asked for), 24 (one field of view), 6 (vertical sync on in play, by the settings).
Not done: 9 (Backspace's free rearm): the user asked for Backspace to give a new craft at once in every craft, as the
Huey's does; the test menu has it too. A held Backspace (half a second) would guard against a slip and keep his key: a
line in `binds::read` if he wants it.

### What the runs showed (2026-11-14; evidence/native-app-controls/)
- **The cabin look** (c1_huey_look_cabin.png): head yaw +158 deg; from the right seat the cabin bench and the right door
  gunner's M60 behind. **Down** (pitch -74 deg): the cyclic grip in the pilot's glove, his knees and the console; the
  chin bubble lies forward of that, at 40 - 55 deg down. **The chase swing** (c1_huey_chase_swing.png): the camera round
  to her right side and still turning with the hat held.
- **The sight** (c1_huey_sight_down.png): K: DOWN, M: the lamp off (it starts on), =: brilliance 85 -> 100 %; K then
  J: UP (stowed).
- **The trim** (c3): the stick held at roll +0.3, pitch -0.4, T at frame 600, the stick let go at 650: the Huey is still
  handed +0.27 / -0.38 (through the 0.04 dead zone) with the stick at centre: `trim roll +0.27 pitch -0.38 (1 trims set)`.
- **A new Hornet** (c1_jet_renew.png): Backspace on cat 1: "A NEW HORNET ON CAT 1"; it took its fuel from the fleet's
  stores as F6 does (250 -> 50 after two launches). **A new Tomcat**: on cat 1, in the pilot's seat. **The ejection**:
  three Ctrl+E pulls within 60 frames, airborne at 222 kt: `ejected yes`.
- **A new jeep**: driven 14 km/h, Backspace: back at its slot (0.0 m from where it stood), cold.
- **Steering** (c1_m151_steer): a full-lock press standing: 1.96 s to full lock, and the wheel stays turned standing
  (the jeep then drives off on it until the caster brings it back as she gathers speed: the run's largest lateral
  0.66 g is that). The slalom on keys, 0.28 s presses every 2 s at 19 - 35 km/h: the most lock 26 % at 19 km/h, 16 % at
  32 km/h, 14 % at 35 km/h, 0.20 - 0.22 s to it, back to centre in 0.37 - 0.81 s; the most roll 6.0 deg, upright.
- **The camera between the steps**: above 10 km/h, 1995 frames at 147 fps, **0 % without travel** (stepped at 60 Hz
  without the interpolation, three frames of five would not move).
- **The screen** (c5_screen_bindings.png): opened by `--act 300:screen` with W held: "stick / cyclic forward [ON]" lit
  green while the Huey got nothing. **Axes** (c5_screen_axes.png): the virtual roll at +0.60 handed +0.58, button 5
  held, the hat right. **Pause** (c5_pause_menu.png): Escape at frame 300; the Huey's clock stood at 2.3 s while the run
  went on for seven. **The test menu** (c5_test_menu.png).

- **On foot** (2026-11-17, built from b5357712): Y in the landed UH-1H puts the Marine on the pad beside her
  (c7_huey_y_out.png: `the player in the MARINE ON FOOT`); Y again takes him back in (`Huey -> 2.6 s Foot -> 4.5 s
  Huey`). F9 on foot with W held over 450 frames: the screen open on BINDINGS and he stood where he started (x
  -1487.50 z 1531.00 both): the screen has his keys.

## Native departures
Each: what the JS does, what the program does, why, and how to get the JS's back.
- **Steering** (steer.rs): the JS takes a key to a target lock at a fixed ramp (2.2 / s, 3.2 / s back) with a floor
  of 12 % of full lock at any speed; the program turns a wheel by hand with the box's turns, offers less lock at speed
  and lets the caster bring it back. `NGC_STEER=js`.
- **Backspace in the jets**: the JS ejects on Backspace held a second; here a new jet on cat 1, the ejection LCtrl+E
  three times (the HOTAS button as the JS). In the vehicles Backspace is new (the JS has no reset). Rebind on the
  screen (`renew`, `eject`).
- **The Huey's hat** looks round instead of aiming the weapons; `\` (or `Flight::look_hat = false`) gives the JS's
  aiming hat.
- **The Huey's sight**: K / J down / up, M the lamp, - / = the brilliance are the program's (the JS has the backquote
  and clicks); = stops at full instead of wrapping (the click on the knob still wraps).
- **The F-14A's trim keys**: the JS's ; and ' trim; here they are flares and chaff as in the other aircraft, and the
  trim is on DCS's RCtrl+; / RCtrl+. (rebind `trim_nose_down` / `trim_nose_up` to ; and ' for the JS's).
- **Trim on the HOTAS** (trim.rs): the JS has none for a spring stick (the Huey's FORCE TRIM holds the keys' virtual
  stick only); the trimmer is the program's. Reset (LCtrl+T) takes it off.
- **One field of view** (settings): the JS's F-14A uses 70 deg in the seat and 62 in the chase view, the rest 60; the
  program uses the setting (60 by default) everywhere. Set 70 in the settings for the JS's Tomcat seat.
- **Vertical sync on in play** (settings; off in picture runs as before).
- **Escape pauses** (the JS game pauses on its own menu; the program had none). On foot Escape pauses and frees the
  cursor (marine.js: Esc only lets the pointer go); the bindings screen frees it too and takes his keys and mouse.
- **Y on foot and out** (2026-11-17): the JS gets in by a door with Y (and out with Y in wheeledplay.js); the program
  gets out with Y or F8 beside the craft and in with Y into the nearest craft within reach (F1 - F5 still choose).
- **The key help** shows for ten seconds after taking a craft and while F12 is held, instead of always (settings: 60 s).
- **The jeep's drawn pose** is between its last two 60 Hz steps, one step behind the simulation (`NGC_LERP=off`).

## Testing without hands (goal 6)
- `--hotas from[-to]:what,...` (hotas.rs `Virt`): a virtual T.Flight HOTAS 4 is the only device read in the run:
  `hat=x/y`, `btn=n` (held), `axis=n/v` (0 roll, 1 pitch, 2 throttle with +1 its rear stop, 3 twist), `sweep=n/v0/v1`.
- `--press from-to:Key` holds a key over a span of frames; `--press` names every key the bindings know.
- `--act frame:id` presses an action by its binds.rs id whatever its keys (`screen`, `trim`, `sight_down`, ...);
  `--act 300:screen` opens the screen, `--press 400:Tab` pages it, `--press 300:Escape` pauses.
- The report has a line per scripted input (`scripted key`, `scripted HOTAS`, `scripted action`), the craft the player
  is in, whether the game is paused and the screen open and on which page, and per craft the state the checks read:
  `huey look`, `huey sight`, `huey controls` (the trim, the stick handed, FORCE TRIM), `jet controls` / `tomcat
  controls` (new jets, ejected), `drive controls` (new vehicles, the steering, the tanks' yoke and laterals, the camera's
  travel), `steer M151A2` (each press).

The checks (`cd native && NGC_DEST=NGC-1980-native-controls NGC_IDLE_WAIT=3600 JOBS=6 bash tools/win-run.sh --
--shot 'C:\Users\jayjay\NGC-1980-native-controls\shots\<name>.png' --priority high <args>`; the list is
scratchpad/appcontrols/list2.txt, run by shots.sh):

| Check | Arguments | What the report must say |
|---|---|---|
| hat: the cabin | `--cockpit --hotas 300-1150:hat=-1/0 --frames 900` | `huey look: seat view, head yaw +158 deg` |
| hat: the chin bubble | `--cockpit --hotas 300-1150:hat=0/-1 --frames 900` | `pitch -74 deg` |
| hat: the chase swing | `--hotas 300-1150:hat=1/0 --frames 900` | `chase swing` not 0 |
| sight down | `--cockpit --press 300:KeyK,450:KeyM,500:Equal --frames 900` | `huey sight: DOWN (deployed)` |
| sight up | `--cockpit --press 300:KeyK,600:KeyJ --frames 600` | `huey sight: UP (stowed)` |
| trim | `--hotas 300-650:axis=1/-0.4,300-650:axis=0/0.3 --act 600:trim --frames 900` | `huey controls: trim roll +0.2.. pitch -0.3..` with the stick back at centre |
| a new Hornet | `--jet --press 500:Backspace --frames 900` | `jet controls: new Hornets (Backspace) 1` |
| the ejection | `--autojet --press 1300-1400:ControlLeft,1320:KeyE,1350:KeyE,1380:KeyE --frames 1300` | `ejected yes` |
| a new Tomcat | `--press 300:F7,700:Backspace --frames 900` | `tomcat controls: new Tomcats (Backspace) 1` |
| a new jeep | `--drive --press 250:KeyI,400-900:KeyW,1000:Backspace --frames 900` | `new vehicles (Backspace) 1`, the M151 at its slot |
| steering | `--drive --press 250:KeyI,300-700:KeyD,800-3200:KeyW,1500-1540:KeyD,...` | the `steer M151A2` lines, upright |
| the screen | `--act 300:screen --press 400-1100:KeyW --frames 800` | `screen OPEN on page 2 (BINDINGS)` |
| axes | `--act 300:screen --press 400:Tab --hotas 300-1100:axis=0/0.6,...` | page 3 |
| pause | `--press 300:Escape --frames 600` | `PAUSED`, page 1 (PAUSED) |
| test menu | `--act 300:screen --press 400:Tab,450:Tab --frames 600` | page 4 |
| hand-overs | `--press 300:F4,500:KeyV --frames 600`; `--press 300:F6,700:KeyY --frames 900` | `the player in the M60A3 / M113A2`; back `in the UH-1H` |
| HOTAS slot | `--hotas 400:btn=5 --frames 600` | the Huey's assist off (`MANUAL` on the HUD line: seen) |
| Y out on foot | `--press 300:KeyY --frames 700` | `the player in the MARINE ON FOOT` (seen) |
| Y back in | `--press 300:KeyY,600:KeyY --frames 900` | `Huey -> ... Foot -> ... Huey` (seen) |
| F9 on foot | `--foot --act 300:screen --press 400-850:KeyW --frames 900` | screen OPEN, foot `at` = `started` (seen) |
| Escape on foot | `--foot --press 300:Escape,350-850:KeyW --frames 900` | PAUSED, foot `at` = `started` (not yet run) |
| the pause ducks | `--sound --press 300:Escape --frames 700` | `the sound at 15 % (ducked by the pause)` (not yet run) |
| foot help hidden | `--foot --frames 1800` | `key help hidden`, no key list on the picture (not yet run) |

## Improvements
Done: the hat looks from every seat (the Huey's cabin, chin bubble, the chase swing; the vehicles' seats and hatches);
two sight functions and lamp / brilliance steps; one "new craft" key in every craft and a deliberate ejection; a
steering wheel with weight; one binding scheme with rebinding and a saved file; DCS's trim keys and a trimmer for a
spring stick in every aircraft; the jets' flaps and speed brake as steps, idle and cut-off, parking and differential
brakes; a pause with a menu and saved settings; a bindings, axes and test screen; one field of view; the key help off
the picture; the interface scaled to the window; the jeep drawn between its steps; scripted HOTAS, held keys and
actions for checks.

Seen and not done, a sentence each on what it takes:
- **The jets' trim on the keys alone** and **nose-wheel steering**: the ngc-air inputs asked for in goal 3, then a line
  each in jet.rs / tomcat.rs.
- **A binding per seat role in the tanks** (the gunner's, the commander's and the loader's keys pass through as the
  JS's): actions with a role mask beside the craft mask, and `binds::read` told the seat.
- **The M151's and M35's steering figures from their TMs** (turns lock to lock, ratio): steer.rs's numbers are reasoned
  from the boxes' ratios and the specs' lock; a TM figure replaces them in one line each.
- **Interpolation for the Huey and the jets** if their steps are fixed too: they step with the frame today (only the
  wheeled vehicles have a fixed 60 Hz step); the tanks' FM likewise steps with the frame.
- **The vehicles' own key help**: wheeledplay.js's HUD hint is a key list ("W / S DRIVE ... Y GET OUT") on the picture
  at all times; it should go behind F12 like the program's, keeping the hint's situational lines (a line in drive.rs
  once the hint's key list can be told from its situational messages: ngc-ground could hand them apart).
- **The stopped wheel**: standing, the wheel keeps its lock (as a real one does); a player who turned it standing
  drives off on it. A held centring key, or the hands bringing it back when he presses neither key standing, is a choice
  for him to make.
- **A held Backspace** (SWEEP small thing 9) if the user wants a guard against a slip: one condition in `binds::read`.
- **The look level at once** rather than at the next start: look.rs's level is a plugin parameter (look.rs is not
  this job's): a resource it reads each frame would do.
- **The Marine's own keys in the bindings** (WASD, R, B, C / Z / X, 1 - 4, V: marine.js's, read by foot.rs from the
  keyboard): actions with the FOOT bit and foot.rs handed the codes `binds::read` makes, as the vehicles are.
