# Findings: ngc/native-footsound (the man on foot heard)

Branch `ngc/native-footsound` off `ngc/native` 3d74fb7e. Program work on the ported modules, not a port: the binding
of the Marine's events to the infantry module (the mailbox's CDX-20261114-034, its correction -035 and the merged API
in -043, Sol's) and the native layers on top. `ngc-audio`'s tapes, goldens and tests are untouched (additions only).

**Nobody has listened to any of this.** Every statement about a sound below is a count, a number or a picture.

### State (rewritten at every commit)

- Done and committed (head: this commit): `ngc_audio::onfoot` (the binding, `FootCall`, `OnFoot`), its 8 tests, the
  board's and the lab's foot scenarios; the program's calls each frame (footsound.rs, foot.rs, footplayer.rs,
  sound.rs `foot`, main.rs); the native road surface for the steps; three scripted runs (open road twice, the deck)
  with their reports and recorded calls in docs/ngc1980/evidence/native-app-foot/; the offline render and pictures; the
  listening script's step 7 in native-app-sound.md.
- In progress: nothing uncommitted.
- Next (for a successor): read the worst render again on a quiet PC (section 3); incoming cracks once the war hands
  over its projectiles; the Improvements list.
- Do not trip over: the lab's `foot-replay` reads `LAB_FOOT` (default
  `../docs/ngc1980/evidence/native-app-foot/autowalk-sound.footsound.jsonl`, relative to `native/`); `NGC_SOUND=js`
  reaches the Windows program only through `WSLENV=NGC_SOUND/u`.

## 1. What is where

| File | What |
|---|---|
| `native/crates/ngc-audio/src/onfoot.rs` | The binding (CDX-034's table) and the player: `bind(events, medEvents, facts, out)`, `bind_event`, `bind_effect` (the services' `infantry.swim`, `sfx.thump` / `boom` / `hit`), `FootCall` (each call with its arguments; `to_json` / `from_json` for the recorded list), `FootFacts` (the eye, the listener's right, marine.js `floorSurface`'s inputs, the place), `OnFoot` (`InfantryAudio::new(sfx.master)` + `init` once, `play`, the tally and the report's lines) |
| `native/crates/ngc-audio/tests/onfoot.rs` | 8 tests: every event's call and arguments in order (31 events -> 24 calls), the MECH table and what has no sound, `floorSurface`, the native pan / the JS's 0, the services' sounds and the list's JSON round trip, a shot played (with the weight layer only natively), the breath following the body and stopping on leaving, the board's foot scenarios' counts |
| `native/crates/ngc-audio/src/board.rs` | `foot-walk-grass`, `foot-walk-deck`, `foot-mag` (`foot_script`: the calls a frame makes, from the simulation's numbers) |
| `native/crates/ngc-audio/examples/lab.rs` | the three board scenarios, and `foot-replay`: a program run's recorded calls played at their times |
| `native/app/ngc-app/src/footsound.rs` | What foot.rs hands the sound (`FootSound`: the calls, native or not, the services' unbound effects, the shots' places) and the world's facts (`floor`: `floorSurface`'s inputs; the place: the deck, between buildings, open) |
| `native/app/ngc-app/src/foot.rs` | Each frame on foot, after the camera: the input's sounds, the step's events, the medical events, the craft's sounds bound in that order; then the body; leaving his feet, natively, `Quiet` |
| `native/app/ngc-app/src/footplayer.rs` | `Services::effect` keeps the sounds with their arguments (`sounds`) and answers `sfx.hit` with true (audio.js's `hit()` returns true on every path, CDX-035) |
| `native/app/ngc-app/src/sound.rs` | `foot`: plays the frame's calls on the kept `OnFoot` with the native weight layers, counts them, records them with the context's time in a `--shot --foot` run; the report's lines |
| `native/app/ngc-app/src/main.rs` | `sound::foot` registered after `sound::tick` and `foot::frame`; `<shot>.footsound.jsonl` written beside the report |

## 2. The binding, row by row (CDX-034's table; what the program has to feed it)

Order within a frame (marine.js `Mr.update` then `Mr.render`): the input's sounds (`MarineInput::prepare_frame`'s
swim stroke, before the step), then each of the step's events in order (`handle(e)`), then `state.medEvents`
(`medEvent(e)`), then the foot craft's own (`FootCraft::kill`'s `sfx.boom(0.2)`, after the step), then once per
rendered frame `body`. The calls are made after the camera has moved (for the native pan); their order is the
source's.

| Event | Call | What the program gives it | Exercised by the scripted walk |
|---|---|---|---|
| `shot` | `shot({weapon, dist 0, pan 0, echo})`; native: `Weight::report(weapon, 0, 0, place)` | the weapon; the place from the world (section "Where he stands") | yes |
| `impact` | `impact(material, distance from his eye, pan, result)` | the raycast's material: `steel` (her deck), `water`, `concrete` (road, rock), `soil` (other ground), `wood` (tree trunks) | yes |
| `hit` (a figure) | `impact('flesh', ..., 'stop')` | **never made**: no soldier figure is a target in the program (footworld.rs) | no |
| `explode` | `explosion(dist, pan, dud ? 0.2 : 1)`; native: `Weight::blast` | the LAW's rocket (the rifleman's third slot: M16A1, M72A2, M1911A1) and an M203's grenade | no |
| `crack` | `crack(miss)` | MarineSim's own crack events | no |
| incoming cracks (war rounds passing) | `crack(miss)` once a round | **not wired**: the war's snapshot does not hand over its projectiles near the camera | no |
| `drop` | `mech('drop')` | the dropped magazine (its pile on the ground is not drawn) | yes (a reload that drops) |
| `swap` | `mech('chargeFwd', 'M1911A1')` | | no |
| `body.footstep` | `footstep(floorSurface(surface), gait, load, stance)` (the gear inside) | the ground's surface (`road` -> concrete, `deck` -> metal, the zone's ground, sand, rock, grass; `floorSurface`: `plat` -> metal, a raised floor -> wood) | yes |
| `body.stance` / `bipod` | `mech('stance')` / `mech('bipod')` | | stance yes |
| `body.breath` (`gasp`, not held) | `gasp()` | | only if he is blown |
| `walker.splash` / `land` (v > 3) | `Sfx.thump(0.25)` / `Sfx.thump(min(.5, v * .04))` | | no |
| `walker.rung` | `footstep('metal', 'walk', 10, 'stand')`, `rung()` | her stern and island ladders | no |
| `wpn` | `mech(MECH[e], weapon)` (an unmapped one: nothing) | | yes |
| `medEvents.treatStart` | `aid(action)` | **never made**: the care keys (H, K, F) are not in the program yet | no |
| the swim stroke (`infantry.swim`) | `swim(strong)` | MarineInput's stroke, through the services | no |
| the craft's death (`sfx.boom`) | `Sfx.boom(0.2)` | | no |
| an accepted hit on him | `Sfx.hit()` (no fallback boom, CDX-035) | **never made**: nothing in the program hurts the man on foot | no |
| resupply, the grenade drill, the voice's `reload` | `mech('magIn')`; `mech('pin')`, `mech('click')`, `Sfx.noiseBurst`, `explosion`; `voiceEngine.event('reload')` | **not in the program**: no resupply interaction, no grenade controller, no voice engine | no |
| per rendered frame | `body({phase, depth, rate, held, hr})` | the soldier's `breathPhase`, `breathDepth`, `breathRate`, `holdBreath`, `hr` | yes |

**Where the program does not have what an event needs** (nothing invented; the nearest honest value):
- *A material the raycast does not know*: the program's raycast (footworld.rs, marine.js `raycast`) answers the
  ground, the sea, her deck and the trunks; a round into a building's wall passes through it (no `brick` /
  `concrete` wall impact): the building is not in the raycast, so there is no impact to hear. The infantry module's
  `brick`, `armour`, `flesh` are bound and never reached.
- *A surface the ground does not report*: the zone's ground (`SURFACE[zoneSurf].ground`), roads, pads (`road`),
  sand, rock and grass come from ground.js; mud and dirt only where the zone says so. Floors of buildings: the source's
  rule (raised more than 0.2 m above the terrain: wood) is kept as it is; the program's buildings have floors only
  where `ngc_world::solid` gives them, so indoors is "wood" exactly where the source would say so.
- *Where he stands* for the weight layer (not in the JS): the deck when the walker is on her (`plat`) or the ground
  says `deck`; between buildings when hard walls (`ngc_world::solid`'s parts, not soft, at least 2.5 m above his
  feet) stand within 20 m on two sides 100 degrees apart as seen from him; else open ground. Trees do not make a
  street.

## 3. The proof

### The scripted walk in the program

`--foot --autowalk --sound --volume 0 --priority high --frames 6000 --shot ...` (NGC_DEST=NGC-1980-native-footsound;
the script: he stands 1 s, walks 30 m by the road west of the pad, turns 90 degrees, crouches, goes prone, stands, aims,
fires five single rounds, reloads with R). Run 1, built from a89cd983 (evidence `autowalk-sound-1.txt` / `.png`, the
calls in `autowalk-sound.footsound.jsonl`):

| What | Count | Against what it should be |
|---|---|---|
| `shot` (M16A1, open ground) | 5 | five presses, the M16A1 on semi: 5; each with its weight layer report (5) |
| `impact` | 7 | five rounds: 3 stopped in the soil, 2 ricocheted off it, and the 2 ricochets came down in the sea 1332 m and 1675 m away (`impact water`, heard 3.9 s and 4.9 s later through the module's own distance delay); the raycast asked 2353 paths, 7 hit |
| `mech`, in order | stance, stance, stance, magOut, magIn | crouch, prone, stand; the reload: R with rounds left is the **tactical** reload (weapons.js `tactical`: the old magazine stowed, not dropped: no `drop`; the bolt was not locked, so the `boltRelease` key is dropped from the action: weapons.js `start`); the magazine out 0.31 s after the fifth shot, in 2.66 s later |
| `footstep` | 40 (7 concrete, 33 grass; walk, standing, load 28.17 kg) | 30 m at 1.504 m/s with locomotion.js's step of 0.5 + 0.17 v = 0.756 m: 39.7; one every 0.498 s (2.0 Hz in the render's envelope); the first 7 on the pad's apron (`road` -> concrete), the rest **grass although he walks along the road**: the ground does not report roads (the JS's neither: main.js's `GR.addSurface(worldSolid.surface)` is commented out). Fixed natively after this run (the road's own surface for the sound): run 2 below |
| the gear's rattle | inside each footstep | at a walk, `gear` alone (the jingle is for running and sprinting) |
| `body` | 6240 frames; breath audible in 6026 | depth 0.30 - 0.55, 12 - 16.1 breaths a minute, never held (he did not hold his breath down the sights: the script does not press Shift); heart rate 65 - 108: no heartbeat (heard over 150) |
| `gasp`, `crack`, `explosion`, `rung`, `swim`, `aid`, `sfx.*`, `quiet` | 0 each | none of their events happened in the script (he stays on foot to the end: no Quiet) |
| the audio thread | 4300 callbacks, worst render 3.73 ms, late 0, errors 0 | 10 ms blocks at 48 kHz |

The same program frame: 6.56 ms on average, p99 7.79 ms (the on-foot agent's pass had 7.71 ms average for the same
script without the sound, on a different load).

Run 2, built from a196df96 (the road's own surface for the sound; `autowalk-sound-2.txt` / `.png` /
`.footsound.jsonl`): **40 footsteps, all `concrete`** (the pad's apron and the paved road), everything else as in
run 1: 5 shots with 5 weight reports, the mechanics stance, stance, stance, magOut, magIn, 6240 body frames with the
breath audible in 6036. This time the rounds went into a tree 93.7 m off: `impact` 13 (wood: 6 `pen`, 4 `stop`;
soil: 2 ricochets; water: 1, a ricochet coming down 1263 m away). **Each round into the trunk is heard two or three
times at once** (pen, pen, stop at the same 93.7 m in the same frame): the raycast finds the trunk again from the point
where the round left it. The JS's raycast does the same (marine.js `raycast`: `GR.treeHit` from the exit point), so
it is carried and listed under Improvements. The audio thread: 4272 callbacks, **worst render 9.54 ms, late 0**: the
machine's load average was 3.7-3.9 with other agents' builds and picture runs queued (run 1: 3.73 ms); the frame 6.46 ms
average, p99 8.15 ms.

Run 3, built from 3b035973, `--foot --autowalk --deck` (the same script on the ALBATROSS's flight deck, walking aft
on her port side; `deck-autowalk-sound.txt` / `.png` / `.footsound.jsonl`): **40 footsteps, all `metal`**, **5 shots
with the place `deck`** (the weight layer's plating ring), 5 impacts (soil 4, concrete 1: the shore across the
water), the same mechanics in the same order, 6240 body frames with the breath audible in 6013. The audio thread:
4051 callbacks, worst render 9.98 ms, late 0 (load average 1.6-3.0); frame 6.13 ms average, p99 7.06 ms.

**The worst render** (3.73, 9.54, 9.98 ms in the three runs, never late) is wall time on the device's thread, preemption
included; the lab's worst block for the same calls is 2.65 ms. Whether the 9.5-10 ms is the PC (other agents' builds
and picture runs were running beside these) or the graph is not settled by three runs: it is the first number to read
again on a quiet PC.

### The offline render of the same calls (`examples/lab.rs foot-replay`)

The 6297 recorded calls (6240 `body`, 57 others) played at their recorded times through the same `OnFoot`, once with
the native layers and once the JS's way (no weight, pan 0, no Quiet); the lab's own tally is the program's, call for
call. Pictures: `footsound-native-autowalk.png` (the whole 45 s: 40 footsteps from 2.3 s to 21.8 s, the three stance
changes, the five shots at 31.3 - 32.7 s, the breath as the slow humps at 250 Hz - 5 kHz throughout),
`footsound-native-fire-reload.png` and `footsound-js-fire-reload.png` (30.5 - 37.5 s: the shots, the magazine out at
33.0 s inside the reports' tails, in at 35.7 s), `footsound-js-autowalk.png`.

| Render | Loudness (LUFS, gated) | Peak | 60-250 Hz share | Audio thread, worst / mean per 10 ms block | Nodes at most |
|---|---|---|---|---|---|
| the whole walk, native | -29.7 | -1.3 dBFS (the limiter at -1.8 dB on the shots) | 68 % | 2.65 / 0.20 ms | 117 |
| the whole walk, the JS's | -37.7 | -7.5 dBFS | 38 % | 1.38 / 0.13 ms | 81 |
| fire and reload (7 s), native / JS | -20.7 / -28.5 | -1.3 / -7.5 | 73 % / 43 % | | |
| the walk (10 s), native / JS | -41.3 / -47.5 | -18.6 / -24.6 | 13 % / 13 % | | |

The walk is the same sound both ways (the footsteps have no native layer; the native master's +6 dB is all the
difference); the shots carry the weight layer's low end (60-250 Hz from 43 % to 73 % of the power). The footsteps sit
about 20 dB under the shots (-41 against -21 LUFS).

### The sound board (`--soundtest foot-walk-grass`, `foot-walk-deck`, `foot-mag`; rendered by the lab from the same
`Board`)

| Scenario | native: LUFS, peak, worst / mean block, nodes | the JS's |
|---|---|---|
| `foot-walk-grass` (8 s at 1.5 m/s: 16 steps, 28.2 kg, the breath at 16 a minute) | -39.7, -18.5 dBFS, 2.07 / 0.20 ms, 33 | -45.8, -24.5 dBFS |
| `foot-walk-deck` (the same on steel: the 640 Hz ring, 85 % of the power at 250 Hz - 2 kHz) | -46.4, -29.4 dBFS, 2.06 / 0.20 ms, 32 | -52.4, -35.4 dBFS |
| `foot-mag` (18 rounds 0.35 s apart, the dry click, the reload: out, drop, in, bolt) | -20.3, -1.2 dBFS, 3.03 / 0.78 ms, 109 | -28.2, -7.5 dBFS |

Pictures: `footsound-board-foot-walk-grass.png`, `-foot-walk-deck.png`, `-foot-mag.png` (the envelope's modulation
peaks at 2.0 Hz for the steps and 2.9 Hz for the shots: 1 / 0.503 s and 1 / 0.35 s). The board was not started in
the program by a run of mine (`--soundtest` is the same `Board::step` the lab drives).

### Tests (`cargo test -p ngc-audio --test onfoot`)

8 tests, all passing: the binding's whole table (31 events -> 24 calls, arguments and order), the MECH table and what
has no sound (eject, boltLock, empty, sight, info, noAmmo, backblast, action), `floorSurface` and the native road, the
native pan against the JS's 0, the services' sounds and the list's JSON both ways, a shot played (the weight layer
only natively), the breath following `body` and silent within 2 s of `Quiet` (under 5 % of its level), the board's
counts. `cargo test -p ngc-audio` whole and `node tools/golden/all.mjs audio/` (15 / 15) unchanged.

## 4. Costs

- **The audio thread** in the program (run 1): worst render 3.73 ms of a 10 ms block, none late; in the lab the
  walk's worst block 2.65 ms (native) / 1.38 ms (the JS's), mean 0.20 / 0.13 ms; at most 117 nodes alive (81 the JS's way: the
  difference is the weight layer on the shots). The breath is one looped
  source running for ever (the JS's: it is built at the module's `init`).
- **The game thread**: the binding is a pass over the frame's events (one to five a frame, plus the body);
  `footsound::floor` reads the terrain once a frame, and the collider sources within 20 m only in a frame with a shot;
  `Solid::surface` (the road) once a frame. Not measured separately: the Marine's whole step was 0.251 ms a frame
  with it in.

## Native departures

| What the JS does | What the native build does | Why | The JS's way back |
|---|---|---|---|
| his shot: `InfantryAudio.shot` alone (the blast, the body, a thump, the action, the reverb tail, the echo) | the same, plus `Weight::report(weapon, 0, 0, place)`: the body's low end, the chest thump, the place answering (open: the slap-back off the treeline; between buildings: early reflections; the deck: the plating's ring) | the sweep's "boomy and realistic"; the same layer every other gun in the program has had since ngc/native-appsound | `NGC_SOUND=js` |
| an explosion near him: `InfantryAudio.explosion` | plus `Weight::blast` (the pressure, the body, debris; far: the ground wave and the rolling boom) | the same | `NGC_SOUND=js` |
| on a road his steps are the zone's ground (grass): main.js leaves `GR.addSurface(worldSolid.surface)` commented out, so ground.js never says `road` there | for the sound only, the road's own surface (`ngc_world::solid::Solid::surface`: paved -> `concrete`, a track -> `dirt`), not on her deck, a raised floor or in water; the walker's surface and speed are left as they are | the walk along the road sounded like a lawn (run 1: 33 of 40 steps grass); run 2: 40 concrete | `NGC_SOUND=js` |
| impacts and explosions at pan 0 (in the middle of the head, wherever they are) | panned by their direction on the camera's right | a round landing to his left is heard on the left | `NGC_SOUND=js` |
| leaving his feet, `body` is no longer called and the breath voice stays at its last level (he goes on breathing in the helicopter) | one `body` with the breath held (`FootCall::Quiet`): the breath's gain to 0 | CDX-034 says the JS has no mute on exit and asks for any host policy to be labelled: this is it | `NGC_SOUND=js` |
| (the foot craft's `sfx.hit() ?? sfx.boom(.15)`: audio.js's `hit` returns true) | `Services::effect("sfx.hit")` answers true, so the fallback boom is not taken (CDX-035) | not a departure: the source's behaviour, which the program's services had answered with null | - |

## Improvements

**Done here**: the man on foot is heard (every row of CDX-034 the program can feed); his shots have the weight and the
place every other gun in the program has; impacts and explosions come from where they are; the breath stops when he
gets into a craft; the binding is engine-free and tested (`tests/onfoot.rs`), and what the program plays can be
replayed and measured offline (`foot-replay`), so the next change to it can be argued with numbers.

**Seen and not done**, with what each would take:
- **Incoming cracks** (marine.js `incomingCracks`: an enemy round passing within 6 m cracks once): the war's snapshot
  would have to hand over its live projectiles (position, velocity, side, kind, and a one-shot mark per round) near
  the camera; the binding is a dozen lines once they are there (war.rs is another agent's).
- **Hits on him** (`Sfx.hit`), **first aid** (`aid`), **resupply** (`mech('magIn')`), **the grenade drill** (pin,
  spoon, the M18's hiss, the detonation): each is bound or a one-line call, but the program has no war fire at the man,
  no care keys, no crates or pads to draw from and no grenade controller yet (footplayer.rs's list). They will sound
  the moment those exist, provided they push through the same services / events.
- **Building walls in the raycast**: a round into a wall should crack on brick or concrete (`impact('brick')` is
  there); the raycast would need `ngc_world::solid`'s boxes (a slab test per box near the ray).
- **Footsteps that know the room**: the JS's footsteps are dry everywhere; on the steel deck or indoors a short send
  to the master's space (as the weight layer does for shots) would put them in a place. It needs a send in the
  infantry module's bus or a native layer per step (cheap: two nodes).
- **Footsteps left and right**: the footstep event carries `side`; a pan of a few per cent per foot would give the
  walk its gait. `InfantryAudio::footstep` has no pan (a ported signature): a native wrapper with its own panner
  per step would do it.
- **The weight of a boot on a hollow deck**: the ship's deck plating would answer a step with a low thud (60-120 Hz)
  that the module's 640 Hz ring lacks; a native layer per step on `metal`.
- **A round into a tree trunk heard two or three times** (run 2: pen, pen, stop at one place in one frame): the
  raycast (footworld.rs, as marine.js's) finds the trunk again from the exit point. It also counts the round's
  penetrations, so the fix (skip the trunk just left, or start the next ray past its far side) changes the ballistics
  and is for the infantry crate's owner to rule on; the sound alone could drop an `impact` at the same place and
  material within one frame.
- **The voice's reload callout** (`window.__voiceEngine.event('reload')`): Sol's voice engine is not in the program.
