# Findings: ngc/native-air (the flight models in Rust, crate `ngc-air`)

Sixth pass (ngc/native-air6, from ngc/native 79dfe285, brief native-briefs/air6.md): the F-14's craft host, the air
war, the wingman path, the records earlier passes could not reach. Its rows are in "Sixth pass" below; the fifth pass's
findings follow unchanged.

## Sixth pass: status

### State (rewritten at every commit)
- Done and committed (goals 1-4 of air6.md): crafttomcat.js (src/crafttomcat.rs, tomcatcraft.json); airwar.js
  (src/airwar.rs, airwar.json) with pilot `State::Deck` (pilot.json 'corner-deck') and `Pilot::said`; the wingman path
  of both jets taped in jetcraft.json / tomcatcraft.json (tests/wingkit/); the HORNET's facing 0.15 caught; the SR-71
  ECM roll and the CH-46 rotor cone probed (sr71play.json, ch46play.json; their old flights byte-for-byte unchanged).
- Shared test modules: tests/tomcatlayer/ (the TOMCAT layer's loaders), tests/pilotkit/ (the pilot's), tests/wingkit/
  (the wingman tape); tools/golden/air/_support/pilotsnap.mjs (the pilot's snapshots).
- In progress: nothing.
- Next: goal 5 (airdrop.js's rules: `dropZone`, the sortie's phases; airlift.js is glue, jumper.js meshes).
- Do not trip over: all 56 ngc-air test binaries, fmt and clippy green at the last commit; ngc-war builds and its tests
  compile against `State::Deck` / `Pilot::said`.

| JS module | lines | Rust | golden records | values | bit-identical | worst rel err | bench checks | status |
|---|---|---|---|---|---|---|---|---|
| game/js/crafttomcat.js `createTomcatCraft` (all but camera / render / silence / hud / menuNote / fov / zoom / cockpitObj / click / gfx / glocNow) | 183 | src/crafttomcat.rs | 1,301 recorded API calls in 8 flights (update 987, afterWar 141, idle 99, launch 17 incl. the command launch, enter 3, setSeat 3, exit 5, recall 2, status 19, canExit, exitSpots per seat, flying, key, hurt, writeOff, bounds, frame, pl.alive, pl.sources) | 441,684 | 99.995 % | 3.5e-16 | (no node bench) | **done** (with the wingman path since 92b36089) |
| game/js/units/air/airwar.js `createAirWar` (all but the models, the scene, pose's exhaust / vapour, the sound) | 303 | src/airwar.rs (+ `pilot::State::Deck`) | 913 recorded calls in 6 runs of a stub war (update 441: escort, SHRIKE, REAPER, SHAHED; frame 176; think 270; sendEscort 11; the deck crew's attach 6, onSpot 2, onAirborne 5, onCancel 2) | 595,463 | 99.998 % | 1.8e-15 | (no node bench) | **done** |
| game/js/craftjet.js (fifth pass) + the wingman path (goal 3) and the facing threshold (goal 4) | 171 | src/craftjet.rs (unchanged but `Deferred` shared) | 568 recorded API calls in 7 flights (was 265 in 4): + the wingman flies her home, back from the wingman, nose near vertical | 161,557 | 99.994 % | 8.0e-15 | (no node bench) | **done** |
| game/js/units/air/pilot.js `'deck'` | (1 state) | src/pilot.rs `State::Deck` | pilot.json + 'corner-deck' (2,500 updates, 17 in 'deck'; the 41 old cases unchanged) | 775,532 | 99.965 % | 8.2e-12 (pre-existing) | (airbench unchanged) | **done** |
| game/js/units/air/sr71play.js (fourth pass): the ECM roll either side of 0.35 | | src/sr71play.rs (unchanged) | sr71play.json + 2 probe flights (the 17 old unchanged) | 818,168 | 99.947 % | 3.5e-9 on a value under the 1e-12 floor (pre-existing) | | **done** |
| game/js/units/air/rotary/ch46play.js (fourth pass): the rotor-strike cone 0.11 | | src/rotary/ch46play.rs (unchanged) | ch46play.json + 2 probe flights (the 24 old unchanged) | 498,815 | 99.974 % | 1.1e-13 | | **done** |

### Sixth pass: notes as they came
- **The TOMCAT craft** (`ngc_air::crafttomcat::TomcatCraft` over `TomcatCraftWorld`), on craftjet.rs's pattern
  (`LaunchStep`, `Park`, the platform layer's settle / carry, the deferred loss during the wingman's step). The JS
  builds the layer itself with its own `onLost` (= `D.lost`), `onEject: () => {}` and `toggleView` (flips
  `ctx.view.cockpit`, snaps the chase camera when it leaves the cockpit): the craft's layer world does exactly that
  (`TomcatCraftWorld::toggle_view` is the program's view). Differences from the HORNET carried as the JS has them: the
  hangar `G.tomcats` and `COST_TOMCAT` 100, `G.tomcatDownT`, `catFouled` (8 refused while a parked jet is on cat 1),
  two seats (`enter(1, ..)` runs `TP.setSeat(1)`, `D.setSeat` is the host's [ / ]), `exitSpots` from the host's seat,
  parking runs `TP.shutdown()` and puts the crew in the pilot's seat, the parked engines also cool (`egt` toward 20),
  `H0` = `TOMCAT_AF.REST_H` 2.38, the command enter on a parked jet sets the start on the switches (`startSet`).
  `TP.silence()` is sound only: `TomcatCraft::silenced` counts the JS's calls (park, wingman, stow).
- tomcatcraft.json: the real craft over the real tomcatplay.js on tomcatplay.mjs's worlds (imported under its tap for
  `pstate` / `place` / its instrument patch), the craft host real with a recorded helicopter, the platform layer a
  fake. Flights: 8 from the helicopter on the still deck (the cat shot after the TF30s spool to MIL, the climb-out,
  keys, a hit), placed on deck, out (parked, carried), in again on foot in the RIO's seat, the seats, 8 respots her,
  out on the cat, 8 from the helicopter takes the parked one; 8 refused (cave, no carrier, sinking, helicopter not on
  deck, cat fouled, no Tomcats and no materiel, not in the helicopter) and one bought; the commander's launch (cat busy,
  from the helicopter through the host, present already) and the commander's enter on a parked jet; a crash (mine:
  toHeli after 3 s), a write-off; the view toggled from the HOTAS, both seats out over the sea from the RIO's seat (the
  avatar on the player's seat; crew recovered, toHeli after 0.5 s); her nose near vertical frame by frame.
- Mutations caught: the avatar's facing threshold 0.15 (to 0.14 and to 0.16), the parked EGT's 0.1, H0, the
  footprint's 0.8, the 0.5 s after an ejection.
- **pilot.js's `'deck'` state** (`pilot::State::Deck`, asked for by the war agent): pilot.js has no case for it;
  `update` thinks (not airborne: no radar) and steps the airframe with the last stick. pilot.json gains the case
  'corner-deck' (the deck state on the moving deck, then `launch` and the shot); its 41 other cases are byte-for-byte
  unchanged. `Pilot::said` (not in the JS) counts the lines said: the air war reads an escort's calls from it.
- **The air war** (`ngc_air::airwar::AirWar` over `AirWarWorld`). Ownership as in the JS: a unit in `W.units` is the
  war's (the program hands it to `update`), a unit waiting outside the war (an escort below deck, a SHAHED on its rail)
  is the air war's (`AirWar::pending`); `activate` / `deactivate` move it across (`AirWarWorld::activate` /
  `deactivate`). `W.units` as the rules read it is a list of `UnitView`s; `W.proj`'s air-to-air rounds are `Aam`s;
  ships are `WShip`s (by id: `AW.spot.ship`, a salvo's target ship, the anchor). The pilot's world (`makeEnv(side)`) is
  built per call from them (`AwEnv`: foes, missiles, inFlight, fire, the carrier with `landAng` 0 for the KRAKEN,
  deckClear / wantDeck for our side only).
- `P.anchor = W.carrier.p` in the JS is the carrier's live position object (the SHRIKE's and the REAPER's CAP point
  moves with the ship): `AirUnit::anchor` = `Anchor::Ship(id)` and the pilot's copy is refreshed from the ship before
  each of its updates. The escort's `_anchor` (pad or ship, y floored at 0) is recomputed every update as in the JS.
- The escort's `onSay` (BINGO, WINCHESTER, BOLTER, WAVE OFF to the feed) runs after `P.update` from the lines said in
  it (`Pilot::said`). In the JS it runs inside the update; the only W calls a pilot makes in the same update after such
  a line are `wantDeck` (writes `W.deck.wantT`) and `deckClear` (a read): no result changes, and the golden records
  them as state (the input's `deckFoul`, `wantT` compared after) rather than in the ordered list.
- The deck crew (naval deckops.js): `deck_request` answers whether the request spotted the jet at once; the air war
  then runs the JS's `onSpot` itself (with `u.deckE` still unset, as the JS: `place(undefined)` = 0, no feed). Later
  callbacks are the program's to route (`deck_attach`, `deck_on_spot`, `deck_on_unspot`, `deck_on_airborne`,
  `deck_on_cancel`; the last two return `DeckNews` for the launch's `opts.onAirborne` / `onCancel`: strike.js's).
  A cancel the air war asks for itself (`'LOST'` in `onDeck`) runs its onCancel inline.
- airwar.json: the real airwar.js on the real flight models and pilots in a stub war (W, H, ctx and the deck crew
  recorded; the models stubbed by an instrument patch of airwar.js's imports: a THREE.Group's uuid would draw four
  dice; the escort's TOMCAT gets the same mulberry32(modex) with a readable state). Six runs: escorts through the deck
  (the gate, no materiel, three up), the enemy air arm (SHRIKEs, a REAPER, a SHAHED salvo at an island), bingo, a crash
  in the water, a flame-out, aircraft down (news, the REAPER's score), a foul deck; lost on a spot ('LOST'), the ship
  sinking ('NO DECK'); a spotted ship and a salvo on her (the warheads), a SHRIKE home; a recovery (the lane turn, the
  straight-in, the trap, RECOVERED); probes (the SHRIKE's 220 kg either side, the REAPER either side of 600 m, the
  recovery turn either side of 30 s); a merge (guns and missiles, a SHRIKE down). war.js's frame order: units
  (`AW.update`, dying aircraft fall in the war's own code), `AW.think` every 2 s, `AW.frame`, the deck.
- Mutations caught: the escort's `ph` 6.28, recT 2.5, the recovered +15, the 0.5 refund, the cat's 12 s, the lane check
  2 s and the recovery turn's 30 s (both sides) and 600 m, the salvo's 1.3 s and 0.12 rad, the think timers, the rail's
  14 m, the gun's 0.006 and 1.2 s, the flash 0.5, the flame-out's 2, the crash's 0.3, the KRAKEN's 40 m, the SHRIKE's
  60 m and 220 kg (both sides), the REAPER's 0.7 and 600 m (both sides). **Not caught**: the SHRIKE home radius 260
  (the probe stows it at its spawn point, far inside), `laneClear`'s 60 / 20 m samples, the damage smoke's 0.4 die, the
  drone's 2.5 s booster / 0.3 m floor / 5 m arrival (no warhead lands next to a limit), the warhead's damage to our
  ship (none of the salvo's three lands on the deck: they burst over it, `y < deck + 2` false).
- Not ported (the program's): the models, `mergeUnit`, `pose`'s mesh, exhaust and vapour particles (they read the
  model), `A.lights`, the drone's mesh pose, `AW.sound` (airsound.js: its WebAudio noise sources draw a die each).
- **The wingman path** (goal 3), the HORNET's (jetcraft.json) and the TOMCAT's (tomcatcraft.json): the craft's
  `ctx.createWingman` is units/commander/wingman.js's real `createWingman` (ngc-war's `create_wingman` in the
  program), taped: the hook carries the pilot it made (`plSnapOf`, `fdState`) and the jet as it left it (`spawnAir`
  changes the airframe); `ctx.aiEnv` is the real `wingmanEnv` over the record's world (the sea, the moving
  ALBATROSS, no foes). The tests (tests/wingkit/) answer `create_wingman` from the tape, give `JP.wingman` /
  `TP.wingman` that world (`Wenv`), and do `recall` as wingman.js does (`PL.recall`: climb / cap / patrol / fight ->
  rtb 'RECALLED'); the wingman's pilot is part of each record's state (`wing`) and compared after every call.
  Flights: off the cat, the player back in the helicopter while she climbs out (the wingman: climb, CAP, `recall`,
  the pattern, the trap, recovered -> parked; status CAP / RETURNING / RECOVERING / PARKED ON DECK); out during the
  cat stroke ('THE DECK CREW HAS HER', LAUNCHING), CAP, recalled, then `enter(.., 'command')` from him ('YOU HAVE
  THE HORNET  -  n FT  n KT'; the TOMCAT's into the RIO's seat). The TOMCAT's wingman traps and then rolls off the
  stub deck (jetplay.mjs's carrier box has no angled-deck sponson): 'TOMCAT DITCHED IN THE SEA' during `TP.wingman`,
  the loss applied after the call (the deferred onLost) — her "recovered -> parked" is the HORNET's only.
  Mutations caught: RECOVERING, LAUNCHING, the recovered feed. Not caught: the 3.28 ft / 1.944 kt factors (rounded
  away), the throttle clamp's 1 (the wingman's throttle never above 1).
  **What the program passes** (it sees both crates): `JetCraftWorld::create_wingman(j)` /
  `TomcatCraftWorld::create_wingman(a)` = `ngc_war::wingman::create_wingman(a, "HORNET" | "TOMCAT", same)`;
  `recall(p, a)` = `ngc_war::wingman::recall(p, a)`; `wing_worlds()` = (the layer's world, an
  `ngc_war::wingman::WingmanEnv` over the war: `air` the jet's own ground / water / deck, `terrain`, `carrier` the
  ALBATROSS with her deck height, `deck_clear` / `want_deck` the deck crew's).
- **The HORNET's facing threshold 0.15** (goal 4): jetcraft.json's 'nose near vertical' (her nose set either side of
  acos 0.15, frame by frame, every frame kept) catches 0.14 and 0.16; tomcatcraft.json has the same flight.
- **The SR-71's ECM** (goal 4): sr71play.mjs's ECM roll goes through a probe hook (instrument patch:
  `Math.random() > ecm` -> `__ecm(Math.random()) > ecm`, the identity in every old flight: their records are
  byte-for-byte unchanged); two new flights ('sam-ecm-0.3499', 'sam-ecm-0.3501') put the die just either side of
  DEF's 0.35 (the record carries the value used): defeated / hit into the components. 0.3498, 0.3502, 0.36 caught.
- **The CH-46's rotor strike cone** (goal 4): ch46play.mjs reads the strike check's lowest tip clearance (instrument
  patch, a read only); two new flights put the helicopter rolled 0.65 rad over flat ground at the height (bisection on
  fresh unrecorded layers, at the end of the exporter so the old flights' dice are untouched: 24 old flights
  byte-for-byte unchanged) where the lowest tip sits on the 0.05 m margin after one frame, recorded 4 mm above
  ('rotor-near-miss': no strike) and below ('rotor-strike-just': AFT). Caught: 0.11 -> 0.111 / 0.109, -0.05 -> -0.051.
  Not caught: the margin's 0.05 -> 0.051 (1 mm, inside the probes' 4 mm).

### Sixth pass: left out, and why; requests
- Not reached (time; goal 5 of the brief): airlift / airdrop / jumper. jumper.js is meshes only (the paratrooper and
  the MC1-1 canopy: the model milestone). airdrop.js (442 lines) has rules worth porting around ported heavydrop.js:
  `dropZone` (the DZ search over the island: slope rings, open-ground samples, wet ground, the score), the sortie's
  phases (`order`, `fly`, the CARP and the green light, the release, `update`, `status` / `lines`), costs; its meshes,
  the flight deck, the audio and the watch camera are the program's. airlift.js (421) is the AIRLIFT mode's glue (the
  Huey's cabin troops through rotary/squad.js and the figures, the sling's hookup man, audio, the HUD).
- In the ported modules, not in a golden: the air war's SHRIKE home radius 260 at its edge, `laneClear`'s 60 / 20 m
  samples, a SHAHED warhead landing on our ship's deck (`damage`), the drone's 2.5 s / 0.3 m / 5 m limits; the TOMCAT's
  wingman recovered -> parked (the stub deck's box lets her roll off after the trap: the HORNET covers that path).
- Requests for ngc-core / the workspace: none (no dependency added, no lint switched off).
- For the program (it sees both crates): the wingman's pilot and world come from ngc-war (see "The wingman path"
  above); the air war's units are the war's (see below); ngc-war's strike jets (`StrikeJet`, flown by `AW.update` in
  the JS) are not `AirUnit`s: the program moves the jet's pilot into an `AirUnit` for the call (or the war adopts
  `AirUnit`).

### Sixth pass: what the program runs each frame for the F-14 and for the air war
- **TOMCAT** (`crafttomcat::TomcatCraft`, world `TomcatCraftWorld`): build `TomcatCraft::new(TomcatPlay::new(9.0))`,
  register. 8 is `launch(w, h, command)` and the host does what the `LaunchStep` says, as for the HORNET. Each frame
  the host's update runs the active craft's `update` (it reads `w.tomcat_input()`: the held keys, `CTL.state` as
  `HotasState`, the trigger, performance.now; the layer flies; the avatar follows the player's seat after an
  ejection; `advise`; `tomcat_down_t` counts down to `to_heli`), every other present craft's `idle` (parked: the TF30s
  spool down and cool, the canopy opens; with the wingman: `TP.wingman` with `wing_worlds()`), then `after_war` (the
  parked jet rides the deck). Read back for the cockpit: `tp.hud_state(play_world, hover)` (-> ngc-models-air's
  `TomcatPanel`; it carries the seat, the start panel, the sweep control as the gauges show it, the AFCS, the AWG-9's
  tracks, the RWR, the cautions), `tp.carrier_info`, `tp.gun_pipper`; the RIO's seat is `tp.seat` (0 pilot, 1 RIO),
  its eye `tomcatplay::SEATS[tp.seat]`, its TID range `tp.tid_range`. The wing sweep for the model: `tp.a.tc.sweep`
  (the wing as it is) and `tp.sweep` (mode, commanded, the handle, the thumb switch); the gear, flaps, hook, canopy,
  the nozzles from `tp.a`. Camera: in the cockpit (`ctx.view.cockpit && alive && !ejected`) the head on the hat
  (yaw -= hatX 2.2 dt in +-2.6, pitch += hatY 1.6 dt in -1.1..0.9) or re-centred (exp(-6 dt)) unless free look,
  then the cockpit camera at the seat's eye; otherwise the chase camera; `look_reset` = head to 0 and `snapChase`;
  zoom: `zoomK = max(zoom, actions.zoom ? 1 : 0)` in the cockpit, fov `lerp(ck, 0.4 ck, zoomK)`; the layer's view
  toggle (the HOTAS's view button) is `TomcatCraftWorld::toggle_view` (flip the cockpit view, snap the chase camera
  when it leaves it). Sound: the engines from `tp.a.eng` (n, ab, egt); `silenced` counts the JS's `TP.silence()`
  (stop the engines, the seeker tone, the gun); another craft active: the parked / wingman jet's engines at
  `max(0, 1 - d / (wing ? 320 : 160))` if either TF30 is above n 0.05. HUD strings (`hudLine`, `hint`, `weapLine`,
  fuel `A.fuel / FUEL_MAX * 100`, `menuNote` 'TOMCAT FUEL n LB') are the program's UI.
- **The air war** (`airwar::AirWar`, world `AirWarWorld`): `AirWar::new()` beside the war. Each war frame, in
  war.js's order: for every unit of `W.units` with a sim or a drone that is not dying, `aw.update(w, &mut u, dt, pl)`
  (a dying aircraft falls in the war's own code; `u.ph += dt` is the war's); a `Some(DeckNews)` goes to the launch's
  caller (strike.js). Every 2 s of the war's think (after the ground war's and the enemy commander's think):
  `aw.think(w)`. Then `aw.frame(w, dt, pl)` (the recovery turn, the news of aircraft down, the SHAHEDs off their
  rails), then the deck crew's frame, whose callbacks for the air war's entries go to `deck_attach(w, &mut u)`,
  `deck_on_spot`, `deck_on_unspot`, `deck_on_airborne`, `deck_on_cancel`. Command 4 is `aw.send_escort(w, cap)` (the
  reply line). The war's hits write the unit's `hp` / `dying`; its rounds read `AirUnit::p()` / `v()`; it drops a unit
  that is `dead` (`stowed`: recovered or home). War reset: `aw.reset()`. Not the rules': the models, the scene,
  exhaust and vapour, `AW.sound`.

## Fifth pass: status

### State (rewritten at every commit)
- Done and committed: basecraft.js home / depart / homeAutopilot + basesr71.js sr71Home (9fc40836); craft.js host +
  createBaseOps + basedeploybench (47c22304); createC130Sortie (aeadda40); sr71play's HAWK fields / override hook
  (67bd90e0, the first agent's unfinished edit, finished); craftsr71.js + basesr71.js attachSR71 (99a1586b);
  craftjet.js, the HORNET craft (1cf4bdd4; golden jetcraft.json, 100 % bit-identical).
- In progress: nothing.
- Next, in order: crafttomcat.js (same pattern as craftjet: tests/jetlayer -> a tomcat layer module from
  tomcatplay_golden.rs, the exporter importing tomcatplay.mjs under its tap); airwar.js (+ pilot `'deck'` state);
  the CH-46 rotor near-miss record and the SR-71 ECM rolls round 0.35.
- Do not trip over: all ngc-air tests and clippy green at the last commit.

| JS module | lines | Rust | golden records | values | bit-identical | worst rel err | bench checks | status |
|---|---|---|---|---|---|---|---|---|
| game/js/units/air/basecraft.js `homeEnd`, `departEnd`, `homeAutopilot`; basesr71.js `sr71Home` | 4 + 33 + 57 | src/base/home.rs | 1,252 homeAutopilot + 641 sr71Home calls in 11 flights on the real air base; 70 + 3 end choices; the layout (16 numbers) | 260,442 + 162 | 99.999 % | 2.0e-15 | airbasebench sections 4-5: 6 / 6 (the C-130 and SR-71 sorties; the same printed numbers as Node) | **done** |
| game/js/craft.js `createCraftHost` (all but render / camera / fov / look / hud / silence) | 260 | src/craft.rs | 510 host operations in 23 scripts (the host; the base's 20 fault cases; modes; status) on scripted fakes, every call the host makes logged | 9,521 | 100 % | 0 | (with basedeploybench below) | **done** |
| game/js/units/air/basecraft.js `createBaseOps` (attach, add, deploy, status) | 35 | src/base/ops.rs | (in craft.json: basedeploybench's fixture, every fault it injects, both slots, an aircraft already out, 'runway' / the default modes, the status lines) | | 100 % | 0 | basedeploybench: 23 checks on the base and craft hosts (the board's accounting and the radio are not this crate's: see below) | **done** |
| game/js/units/air/basecraft.js `createC130Sortie` (all but camera / pose / deck drawing / sound / damage view / hud strings) | 318 | src/base/c130sortie.rs | 1,214 recorded API calls in 11 flights (update, idle, key, click, hurt, spawnAt, parkAt, lineUp, enter, exit, handIn, canExit, exitSpots, bounds) | 376,708 | 99.908 % | 2.0e-1 on a value under the 1e-12 floor (S.w.z); 0 outside | (no node bench) | **done** |
| game/js/craftsr71.js `createSR71Craft` (all but merge / strip meshes / look / camera / render / hud / map overlay) + game/js/units/air/basesr71.js `attachSR71` | 224 + 103 | src/base/sr71base.rs | 821 recorded API calls in 8 flights (update 617, idle 80, key 25, hurt 16, spawnAt, parkAt, lineUp, handIn, enter, setSeat, exit, canExit, exitSpots, placeOnGround / InAir, towTo, stow, status, frame, bounds, menuNote, defaultMode, flying, present, pl.*, the HAWK's kill and getPos) | 397,998 | 99.957 % | 1.9e-1 on a value under the 1e-12 floor (A.surf.rud); 0 outside | (no node bench) | **done** |
| game/js/craftjet.js `createJetCraft` (all but camera / render / silence / hud / fov / sounds) | 171 | src/craftjet.rs | 265 recorded API calls in 4 flights (update 204, idle, afterWar, launch 14 incl. the command launch through the host, enter, exit, canExit, exitSpots, flying, status, key, hurt, writeOff, bounds, frame, pl.alive, pl.sources) | 55,393 | 100 % | 0 | (no node bench) | **done** (the wingman path not in the golden) |

### Fifth pass: notes as they came
- ngc-air now depends on ngc-world (a normal dependency, it was a dev-dependency): the base aircraft read the field
  through `ngc_air::base::BaseLayout`, implemented for `ngc_world::airbase::Airbase` (and by the tests' made-up layouts).
  ngc-air still depends on no war, naval or model crate.
- basehome.json: the flights are airbasebench's sorties (sections 4 and 5, lined up on each end, home after the
  climb-out) and air starts round the field (far out, low, abeam, over the field, on a long final; the SR-71 heavy:
  the fuel dump). One call from each recorded state with the sim's whole state before and after
  (tests/c130state, tests/sr71state: the loaders c130_golden.rs / sr71_golden.rs had, moved so the new tests share
  them). The ground is `max(rawH, 0)` on both sides (ngc_world::airbase::raw_h); the test checks first that the
  Rust layout is the JS one, number for number.
- **JS defect carried (basesr71.js `sr71Home`, the flare):** `A.ap.hdg = Math.atan2(...)` toward the point 400 m down
  the centreline is inside the line's `//` comment, so the flare never steers: the heading hold keeps the final's
  last heading (the point is still computed, as the JS does).
- **The craft host** (`ngc_air::craft`): `CraftHost<W>` owns the crafts as `Box<dyn Craft<W>>` (W: the program's world,
  whatever a craft needs of main.js's ctx). A craft reads `crafts.active === D` / `crafts.seat` off the `HostInfo` each
  call gets. JS throws are part of the contract (the base's deploy rolls back on them; basedeploybench injects them):
  `enter`, `exit`, `onSwitch`, `spawnAt`, `parkAt` return `Js<T>` = `Result<T, String>`. `G.craft` is `host.g_craft`,
  main.js's avatar `Z` is `host.z`, `onSwitch` is `host.on_switch` (a boxed hook that may fail). The base hooks are an
  extension trait `BaseCraft` reached through `Craft::base()`.
- craft.json is a script of host operations on scripted fakes (as basedeploybench's are): each op's answer or throw,
  every call the host made on a craft in order with its arguments, and the host's state after. Mutations caught: the
  door height weight 0.6 -> 0.61, a message's wording. Not portable: `register(null)` (a null def cannot exist in Rust;
  the JS's throw is taken as read in the test).
- **JS hazard noted, not reproduced in the golden:** `createBaseOps().attach(def)` with an id the craft host already
  has keeps the host's old object but stores the new one in `ops.defs`: deploy and status then act on an object the
  host does not route to. The port keys both by id (one object); the script does not re-attach.
- basedeploybench drives the deploy through the commander's board (board.js, not ported: the war / commander domain)
  and the radio (voice/basestation.js, commandnet.js: the voice domain). tests/basedeploybench.rs keeps every check
  the bench makes on the base host and the craft hand-over (spawn / park / exit counts, presence, the active craft,
  per fault) without the board: 23 checks. Left out: the accounting (materiel, the fleet ledger, the reserve, refunds,
  the log cap), the radio task's states, the panel closing, the feed / picked hooks throwing, the motor-pool rows.
- **The C-130 as a base craft** (`ngc_air::base::c130sortie::C130Sortie`, a `Craft` and a `BaseCraft` over any
  `W: C130World`): `C130World` is main.js's BASE_CTX as the rules use it (terrainH, the held keys `C130Keys`, the
  HOTAS `Option<HotasState>` = `hwOn() ? CTL.state : null`, Math.random for the damage model, say / feed, G.bench,
  fx.explode, the sounds `sfx(kind, args)` = alarm / boom / hit / blip, onUnitLost, onSortieEnd, autoNext). The
  layout is `&'static dyn BaseLayout` (`ngc_world::airbase::airbase()`).
- c130sortie.json: the real craft under Node (its model and flight deck build on the stub document), the closure
  state through the load hook (`D.__c`: ctl, kb, parkBrake, crewStart, crewT, mcReset, t, lastC, deadT, dmg), the
  sim's negative zeros listed. Flights: see the exporter's header. Mutations caught: the engineer's 1.1 s, the
  structure's 0.6 share, the keyboard smoothing's 5.
- Observed (JS behaviour, ported as is): the crew's take-off when the player leaves the C-130 on the ground away from
  the pavement (`crewTakeoff`: the yoke at 0.5 above 105 KIAS) ends in a crash 7.6 s later at 120 KIAS on the flat
  field beside the runway (the exporter's case "a field landing left to the crew"); the HOME autopilot's landings
  are firm (745 to 1,818 fpm at the first touch, a bounce, then 18 to 750 fpm).
- **The SR-71 as a craft and a base craft** (`ngc_air::base::sr71base::Sr71Craft`, a `Craft` and, once
  `attach(layout, hawk)` ran, a `BaseCraft`): the JS adapter re-binds the craft's methods; the Rust type does in each
  method what the re-bound JS method does. Host: `Sr71CraftWorld` (terrainH, waterAt, the keys, CTL.state, Math.random,
  say / feed, the war's reconTargets / samSites / remoteLaunch with their JS filters in the docs, fog.intel pushes with
  performance.now, fx.boom, onUnitLost, autoNext, shake, onLanded, onSortieEnd, params quick, the HAWK battery's
  engage). The HAWK battery is the defence domain's: the program calls `hawk_hit(round)` when its HAWK reaches a round
  (the JS's onKill) and `hawk_pos(round)` for its getPos. The layer's frame is split for the controls hook:
  `Sr71Play::frame_controls` then the base's `override` then `frame_run` (`update` = both; the first agent's
  `update_hooked` is gone: its hook could not reach the base's ground without the world).
- sr71craft.json: the real craft and adapter under Node on the real air base (rawH, waterAt = rawH < 0), the war a
  fake (islands with SA-2 structs, a remoteLaunch that fires, units and islands to photograph), the HAWK battery a fake
  through an instrument patch of basesr71.js (2 rails, kills fired by the script), the war hooks wrapped through an
  instrument patch of craftsr71.js. Flights: shelter to shelter (the cart, the tow, a HOTAS take-off, N home to a stop,
  O, the automatic hand-in, SHIFT+O when not out); hot in front of the shelter and left there; left in the air (the
  crew flies her home, the fuel dump, final, rollout, hand-in); SAMs in the HAWK bubble (engaged, killed, the getPos
  before and after, a round left past 14 s); no rail left and a round outside the bubble (the burst into the
  components); the base keys; a shelter in the way; the craft alone (strips none, the API, a recon pass with the
  intel circles, hits by point / far / NaN / weight, lost while flown and while not, stow while active).
- Mutations caught: the HAWK's 14 s, the intel radius 180, the hit factor 0.8, the stop time 2 s before the hand-in,
  the 15 m airborne height, the tow's wheel height 0.045.
- Test loader gap found and fixed: tests/sr71layer's `load` did not restore the sim's `events` (sr71play.json never
  updates after a loss, so it never showed); a frame with no flight-model step (after a loss) leaves the last step's
  events on the sim in the JS. The loaders moved from sr71play_golden.rs to tests/sr71layer (shared), the snapshots
  from sr71play.mjs to tools/golden/air/_support/sr71snap.mjs (sr71play.json unchanged).
- JS facts noted, ported as they are: main.js gives the SR-71's ctx no `shake` (`ctx.shake?.(0.6)` on an unstart never
  runs in the game; the port calls `Sr71CraftWorld::shake`, default nothing); with no HAWK battery the craft's own
  samLaunch never fires either (`war.defence` absent), so the "no battery" branch of the bubble cannot be reached by
  the real craft; `D.handIn` after the hand-in answers 'NOT OUT' (the parked aircraft still exists, `out` is false);
  `status()` right after `placeInAir` reads the sim's stale `altFt` (the cameras' "BELOW 20,000 FT (0,000)").
- **The HORNET craft** (`ngc_air::craftjet::JetCraft` over `JetCraftWorld`): `launch` returns a `LaunchStep` where the
  JS calls the craft host (`Done(ret)`, `SetActive`, `Control`, `ControlThen` + `launch_after_control(ok)`); the
  world gives the layer's world (`play()`), the frame's `JetInput`, G (zarch, jets, mat, jetDownT, over), the
  helicopter on deck (onDeck, stowed, stow / unstow / spot), turnIntoClear, catBusy, deckCancel, the platform layer
  (`settle` / `carry` on the craft's `Park`), advise, toHeli, onUnitLost, CTL.toggle, and the wingman from ngc-war
  (`create_wingman`, `recall`, `wing_worlds` for `JP.wingman`). jetplay's `onLost` is intercepted and runs
  `D.lost` at the point the JS calls it (a forwarding PlayWorld); during `JP.wingman` the loss is applied right after
  the call (jetplay's `lose` ends with it).
- jetcraft.json: the real craft over the real jetplay.js on jetplay.mjs's worlds (imported under its tap for
  `pstate` / `place`), the craft host real with a recorded helicopter, the platform layer a fake whose effect on the
  park is recorded. Flights: 5 from the helicopter on the moving deck (the cat shot, the climb-out, keys, a hit, 5 in
  the air), placed on deck, out (parked: settle, spool-down, canopy, carried by the ship each frame), in again on foot,
  5 respots her, out on the cat, 5 from the helicopter takes the parked one; 5 refused (cave, no carrier, sinking,
  helicopter not on deck, no Hornets and no materiel, not in the helicopter) and a Hornet bought; the commander's
  launch (cat busy, from the helicopter through the host, present already); a crash (mine: toHeli after 3 s), a
  write-off. JS fact: `catBusy` is asked twice (`if (ctx.catBusy(D)) say(ctx.catBusy(D))`), ported so.
- Mutations caught: the spool-down 0.12, the canopy 0.25, the park height 1.92, the loss timer 3 s, the footprint
  8.2. **Not caught**: the avatar's facing threshold 0.15 (no flight points her nose near vertical).
- Not in the golden: the wingman (`D.wing`: exit while flying, `idle` flying her, recovered -> parked, `enter` from
  him, `status` CAP / RECOVERING / LAUNCHING / RETURNING, `recall`): its pilot is ngc-war's (`create_wingman`), which
  ngc-air cannot depend on; the port follows the JS line by line and is unproven there.
- Left for the program (HORNET): `camera` (the head on the hat or re-centred, `JP.cockpitCam` / `chaseCam`),
  `render` (the jet sound when another craft is active), `silence`, `hud` (line, hint, weapons, fuel / 27.2),
  `fov` / `zoomK`, `menuNote`, the gun / seeker sounds (`guns_off` counts the JS's stops), `look_reset`.
- Left for the program (SR-71): the model's merge and visibility, the strips' meshes, `look` / `camera` (the head,
  the hat rest, the chase orbit: `Sr71Craft::look_reset` is set where the JS re-centres them), `render` (the layer's,
  the sky when another craft is active), `silence`, `hud` (line, hint, recon status, fuel: `fuel_pct`, 'JP-7'),
  `mapFollow`, `mapOverlay` (drawn from `p.recon` strips / marks / trail).
- Left for the program, with the data each is given: `D.camera(cam, dt)` (DECK_EYE from the sim's pose, the look
  angles, the chase camera 62 m back and 14 m up + 40 x the orbit pitch), `pose` / `model.animate({ eng, flap, gear,
  ramp, door, ele, ail, rud, steer, wow, jumpLight: 'off' }, dt, t, inside)`, `deck.update(S, { ap, jumpLight,
  jumpSwitch, dz: { brg, dist } to the nearest runway end, agl - 2.6, cautions: gear in transit, flap overspeed,
  ramp, door, torque > 19,600, TIT > 1,083, NTS, an engine out, fuel < 1,800, stall, AF armed, damage lit or a
  fire; mcReset, time, ctl: lastC, checklist }, dt, hover)`, `snd.update({ eng, tas, inside, dist, vr, gtc, bleed })`,
  `dview.update(dmg, S, dt, inside, g)`, `D.hud()` / `D.menuNote()` / the checklist's strings (UI).
- (Second agent on this pass, taking over at de60ec41.) The first agent was stopped with an uncommitted edit to
  sr71play.rs / sr71play_golden.rs (a SAM round's `hawk` / `hawkT` / identity, `update_hooked` for `P.override`). It
  did not build: the `sam_seq` field it used was never declared. **Finished and committed** (67bd90e0): the field
  added, plus `Sr71World::on_lost_at(why, pos)` (default: `on_lost`) so craftsr71.js's `lost` can put the explosion
  at `A.pos`. sr71play.json unchanged and still passing.

### Fifth pass: left out, and why; requests
- Not reached (time; in the brief's order): crafttomcat.js (the TOMCAT craft: the HORNET's pattern applies, with
  tomcatplay.mjs's `pstate` and tomcatplay_golden.rs's loaders shared the way tests/jetlayer shares jetplay's), airwar.js
  with the pilot's `'deck'` state the war agent asked for, the CH-46 rotor near-miss record (cone constant 0.11), the
  SR-71 ECM rolls on both sides of 0.35.
- In the ported crafts, not in a golden: the HORNET's wingman path (ngc-war's pilot); the SR-71's "no HAWK battery"
  branch of the bubble (unreachable with the real craft: no battery means no `war.defence`, so no round is launched).
- Requests for ngc-core / the workspace: none (no dependency added, no lint switched off).

### Fifth pass: what the program runs each frame, per host
- **Every frame (craft.js order):** `host.update(&mut world, dt)` (the active craft's `update` with the avatar, every
  other present craft's `idle`, the avatar), then war.update, then `host.after_war(&mut world)` (a parked HORNET rides
  the deck), then for each `(id, first_person)` of `host.render_order` the program draws that craft; keys go to
  `host.with(active, |c, h| c.key(w, h, code, shift))`; the war reads `host.pl_*`.
- **C-130H** (`base::c130sortie::C130Sortie`, world `C130World`): build with `C130Sortie::new(airbase())`, register,
  `BaseOps::add`; deploy through `BaseOps::deploy` (it calls `spawn_at` / `line_up` and the host's `control`). Read
  back: `s` (the sim: pose for the model and the camera, `eng`, `flap`, `gear`, `ramp`, `door`), `dmg`, `last_c` (the
  yoke), `ap`, `sortie`, `cockpit`, `snap_chase`; sound from `s.eng`, `s.tas`. Notes above list the deck / sound /
  damage-view data.
- **SR-71A** (`base::sr71base::Sr71Craft`, world `Sr71CraftWorld`): `Sr71Craft::new(&geo, seed, Some(bound))`, then
  `attach(airbase(), hawk_built)`, register, `BaseOps::add`. Each frame the host's update runs the layer
  (`frame_controls` -> the way home's override -> `frame_run`) and the base's `track`. The HAWK battery: when the
  world's `hawk_engage(id, index)` answered true, the program's battery flies at `hawk_pos(id)` each frame and calls
  `hawk_hit(w, h, id)` when it gets there. Read back: `p.a` (pose, `eng`, `chute`, `gear`, `canopy`, `surf`),
  `p.extra()` (the cockpit), `p.dmg`, `p.recon` (the map overlay), `p.sams` (each round's `p` for its model),
  `p.view_cockpit`, `look_reset`, `status()`, `menu_note()`, `fuel_pct()`, `base.sortie` / `home` (the hint).
- **HORNET** (`craftjet::JetCraft`, world `JetCraftWorld`): `JetCraft::new(JetPlay::new(9.0))`, register. 5 is
  `launch(w, h, command)` and the host does what the `LaunchStep` says (`SetActive` -> `host.set_active("jet", 0)`;
  `Control` / `ControlThen` -> `host.control(w, "jet", 0, From::Command)`, then `launch_after_control(w, ok)`). Read
  back: `jp.j` (pose, gear, flaps, hook, canopy, engines), `jp.hud_state(..)` (the cockpit), `jp.ejected` (the
  chute), `park.on`, `status()`, `look_reset`, `guns_off`.
- **Helicopter -> jet and back:** with the UH-1H active and on the ALBATROSS's deck, `JetCraft::launch` (the world
  answers `heli_on_deck`, stows it) and `SetActive` makes the jet the active craft: the host then calls the jet's
  `update` and the helicopter's `idle`. Back: `Y` on deck is `host.can_exit` / `exit` (she parks: `settle`, the
  helicopter is spotted again by `spot_heli` if it was stowed) and `host.control(w, "heli", ...)` (or the program's
  foot craft); after a loss the jet's `update` counts `jet_down_t` down and calls the world's `to_heli(msg)`, which
  must do main.js's `toHeli` (`host.set_active("heli", 0)` and place it). The SR-71 / C-130 come from the board
  (`BaseOps::deploy`) and hand back through `on_sortie_end` (main.js: `autoNext`, back in the Huey).

Fourth pass (ngc/native-air4, from ngc/native cff17e51, brief native-briefs/air4.md): the jets' HUD helpers first. Its
rows are in "Fourth pass" below; the third pass's findings follow unchanged.

## Fourth pass: status

| JS module | lines | Rust | golden records | values | bit-identical | worst rel err | bench checks | status |
|---|---|---|---|---|---|---|---|---|
| game/js/jetplay.js `hudState`, `gunPipper`, `ccip` / `ccipFrom`, `carrierInfo` | 18 + 7 + 6 + 9 | src/jetplay.rs (`JetPlay::hud_state`, `gun_pipper`, `ccip`, `carrier_info`), src/playkit.rs (`carrier_info`, `gun_pipper`, `wpt`) | 2,572 frames in 29 flights (jethud.json: the 18 of jetplay.json + 11 of its own); 2,560 hudState (12 where the JS throws, see below) | 170,356 | 100 % | 0 | (no node bench) | **done** |
| game/js/units/air/tomcatplay.js `hudState`, `gunPipper`, `carrierInfo` | 15 + 7 + 9 | src/tomcatplay.rs (`TomcatPlay::hud_state`, `gun_pipper`, `carrier_info`) | 2,187 frames in 25 flights (tomcathud.json: the 20 of tomcatplay.json + 5 of its own) | 197,371 | 99.946 % | 5.2e-14 | (no node bench) | **done** |

| game/js/units/air/rotary/ch46play.js (all but `line` / `hint`) | 348 | src/rotary/ch46play.rs | 2,146 recorded API calls in 24 flights (read, step, toggle, hurt, repair, panel, damaged, extinguish, quickStart, shutdown, setCollective, sync) | 497,925 | 99.970 % | 6.1e-14 | ch46playbench 23 / 23 (sections 1-6; 7 is the troops), ch46dmgbench 26 / 26, Node's printed numbers | **done** |

| game/js/units/air/sr71play.js (all but render / cameras / sound / hudLine / hint) | 344 | src/sr71play.rs | 2,219 recorded API calls in 17 flights (2,125 update, 53 key, 4 cmd, 5 hurt, 3 placeOnGround, 15 placeInAir, 2 reconStatus, 2 reconSources, 10 samSoon) + `render`'s cockpit data after every kept update | 725,075 | 99.955 % | 3.5e-9 rel on a value under the 1e-12 floor (A.surf.rud) | (no node bench) | **done** |
| goal 4: craft.js, craftjet.js, crafttomcat.js, craftsr71.js, basecraft.js, basesr71.js, airwar.js | 1,752 | - | - | | | | basedeploybench: not ported | **not started** |

### Fourth pass: left out, and why
- **Goal 4, the craft hosts** (craft.js, craftjet.js, crafttomcat.js, craftsr71.js, basecraft.js, basesr71.js,
  airwar.js, basedeploybench): not started (time: goals 1-3 were done and proven first, as the brief orders).
- ch46playbench section 7 (the troops: ch46troops.js boarding and dismounting by the ramp): it builds the CH-46 model
  and figures (three.js meshes, crewfig / figures: other domains). `P.line()` / `P.hint()` of ch46play.js and
  `hudLine` / `hint` of sr71play.js (UI strings, as the jets' were left).
- Rendering, sound and cameras of all three layers (as in the third pass); the SR-71's SAM round visuals (`m.vis`).

### Fourth pass: requests for ngc-core / the workspace
- None. No dependency, no lint switched off. ngc-air uses `ngc_core::damagecore` (`Components::zone_of`) for the
  CH-46's hit points, `ngc_core::rng::Mulberry32` for the seeded damage generators.

### Fourth pass: notes for the next agent
- Do first: goal 4, the craft hosts, starting with basecraft.js / basesr71.js and basedeploybench (the deploy state
  machines), then craft.js / craftjet.js / crafttomcat.js / craftsr71.js as far as they are rules (which layer is
  flown, hand-over between the craft, the deck / runway placement), then airwar.js. The three player layers they drive
  are now all ported: `JetPlay`, `TomcatPlay` (with `hud_state`), `Ch46Play`, `Sr71Play` (with `extra`).
- The pattern that made the three new goldens quick: import the existing exporter and add a tap
  (`globalThis.__hudTap`, jetplay.mjs / tomcatplay.mjs: no golden written when the tap is set), or wrap the API with a
  depth guard, record `Math.random` and the host's hooks with their answers, list the negative zeros.
- The app can now fill the jets' cockpit panels from `hud_state` (field map above), the SR-71 cockpit's `Sr71Extra`
  from `Sr71Play::extra`, and the CH-46 cockpit (when the canvas domain ports it) from `Ch46Play::panel`.

### sr71play.js (goal 3)
- `ngc_air::sr71play::Sr71Play::new(&geo, seed, bound)` (`geo`: sr71geo's numbers for the damage model's zones, as
  sr71damage.rs takes them; `seed`: the sim's own `A.rand`; `bound`: `ctx.bound`). **Fill** each frame
  `update(&mut world, dt, &Sr71Input { keys: Sr71Keys::from_codes(..), hotas, inactive, override_ctl })`; keys
  `key(world, code, shift)`, `cmd(world, what)`; `place_on_ground`, `place_in_air`, `hurt(world, amount, why,
  point)`, `lose`, `sam_soon`, `clear_sams`; the host sets `wpt` (`P.wpt`) and a SAM's `doomed` (basesr71.js's HAWK).
  **Read**: `a` (the sim), `dmg` (the damage model: lamps, fire, shutoff, master caution / warning), `ctl`, `thr`,
  `recon` (on / ok / why, the strip, the pass, the marks, the track, the strips for the Nav Map), `sams`, `rwr`,
  `warn`, `caution`, `cautions`, `seat`, `time_k`, `starting` / `cart`, `def`, `recon_status()`, `recon_sources()`,
  and **`extra()`**: what `render` hands sr71cockpit.js's update (`brg`, `wptNm`, `wptRel`, `time`, `sched`, the
  cameras, `caution`, the Nav Map's centre / bound / range / swath) = `ngc_models_air` `Sr71Extra`.
- The host is `Sr71World` (ctx.env, `Math.random`, say / feed, hooks: reconTargets, onRecon, samSites, samLaunch as
  `Launch::{NoHook, Refused, Fired}`, onLost, onEvent). Targets and sites carry ids for the JS's object identities.
- Golden (tools/golden/air/sr71play.mjs): the real layer under Node (the cockpit on the stub document; its panel art's
  `ImageLoader` gets an image that never loads); `thrLastHw` / `samCd` through the load hook; `A.rand` a tracked
  mulberry32; `Math.random` (the ECM roll and the damage model's dice) recorded. Flights: the cart start, the MIL
  detent and through it, brakes, trim, every key on the ground; a hot take-off on the HOTAS lever and stick (toe
  brakes, the gear and view buttons); Mach 3.1 at 75,000 ft: every autopilot mode, time compression, the cameras over
  14 targets (passes ended by a bank and by switching off), inlet restart, spikes manual and moved (unstarts, a
  break-up), the seats, DEF, F with nothing burning, hits by point and by weight; both engines on fire, the fuel
  shutoffs and their re-opening, the wing burning through; SAMs from a site with no launch hook, a battery with
  rounds, a battery refusing, a doomed round, DEF off and on (the ECM defeating a burst), bursts into the components;
  the cameras below 20,000 ft; a ditching, a crash, inactive (AI) frames, the RSO's seat, the test hook `override`,
  frame times. `render`'s cockpit data captured from a stubbed `cockpit.update` after each kept update.
- Mutations caught: the SAM's acceleration, the PN gain 8, the fall-short 3000 m, the strip factor 0.12, the cart's
  0.2, the OBC's 2 frames/s, the trail's 900 points, the Nav Map's range 40, the throttle key rate, the stick ramp,
  the ECM chance (0.35 -> 0.05). **Not caught**: the ECM chance 0.35 -> 0.36 or 0.95 (the only DEF-on roll recorded
  is 0.10: a threshold the dice did not come near).
- JS defect carried: `update` with the player away (`o.active === false`) sets **both** throttles from the LEFT
  engine's run state (`P.ctl.throttle[0] = P.ctl.throttle[1] = A.eng[0].run ? P.thr : 0`). Notes: the SAM rounds'
  visuals (`m.vis`) are the host's and not modelled; with no `samSites` hook the launch cooldown is not reset.

### ch46play.js (goal 2)
- `ngc_air::rotary::ch46play::Ch46Play` (`createCH46Play`): **fill** each frame `read(dt, &JetKeys, Option<&HotasState>,
  Some(&env))` (the keys as keyDown answers them: the cyclic WASD / arrows, the pedals Q / E, the collective
  `spd_up` (Space, Shift) / `spd_dn` (Ctrl, Z); `None` for keyboard only) then `step(dt, &env, Some(&ctl), &mut rnd)`
  (`rnd`: `Math.random`); clicks `toggle(id)`; `reset(&ResetOpts, Some(&ground))`, `quick_start`, `shutdown`,
  `set_collective`, `sync_afcs` (`P.sync`), `hurt(amount, HitAt::{Part, Point, Random}, &mut rnd)`, `extinguish`
  (`P.dmg.extinguish`), `repair(dt)`, `zone_of(point)`. **Read**: `s` (the sim), `panel()` (`P.panel()`: the cockpit's
  read-outs, for the CH-46 cockpit when the canvas domain ports it), `sys` (switches, volts, cautions, master, the
  sequencer), `hp`, `fuel`, `ramp`, `marines`, `light`, `alive` / `dead`, `events`, `dmg_events`, `source`, `press`
  (the HOTAS buttons), `strike`, `max_sink`, `deck_rel`. `dmg_rng`: the damage model's own generator when a bench seeds
  it (`P.dmg.rng = seeded(n)`), else the damage draws from `rnd` as the JS's `Math.random`.
- Golden (tools/golden/air/ch46play.mjs): the real layer flown as ch46playbench / ch46dmgbench fly it (their worlds:
  flat, the cliff, the moving pitching deck recorded as numbers: heave, the sines of pitch and roll this frame; their
  hands) plus the start by hand (every switch, the ECLs cycled, the APU without the battery, mc), the HOTAS (the lever
  taking the collective, stick with force trim, rudder, toe brakes, every bound button, an empty source, no pedals),
  the AFCS off (the sticky keyboard stick), the boost gone (half authority), a holed fuel cell, ditching, a crash, a
  taxi, fuel running out, frame times. rb.js's closure through _support/rotary.mjs; negative zeros of the body, the
  sim's controls and the layer's stick / integrators listed and restored.
- Mutations caught: AFCS `KI` 0.5 -> 0.501, `HOLD` 0.045 -> 0.046, the heading hold's 0.8, the keyboard collective
  rate 0.4, the hit share 0.6, the fuel leak 0.6, the ramp's 2.5 s, the battery's 24 V, the sequencer's 90 s.
  **Not caught**: the rotor-strike cone's 0.11 (it only decides near-misses, and no record is a near-miss).
- Notes (ported as is): `P.hp` is empty until `reset` in the JS (here it starts full: every caller resets first);
  ch46play.js rewrites `S.mods.vib` every step before ch46damage.js adds the sync shaft's share, so the vibration
  that ch46damage.rs's carried defect accumulates does not grow when the layer drives it (it does with the damage
  model alone); `P.hurt(amount)` with no part draws by weight and falls back to the cabin.

### The HUD helpers: what fills which cockpit input
`JetPlay::hud_state(&world, hover)` returns `JetHud`, `TomcatPlay::hud_state(&world, hover)` returns `TomcatHud`: one
call per frame after the update (and after the war moved its units: the target's position is the unit's live `p`, as
the JS's `P.tgt.pos` is the unit's own vector). Field for field (ngc_models_air, findings/native-models-air.md
"ngc/native-canvas-air2"):
- **The three inputs the merged cockpits waited for**: `JetPanel.pipper` and `TomcatPanel.pipper` <- `hud.pipper`
  (`gunPipper()`, only where hudState shows it); `JetPanel.ccip` <- `hud.ccip` (`ccip()` in A/G); `JetPanel.carrier` /
  `TomcatPanel.carrier` (`JetCarrier` = `TcCarrier`) <- `hud.carrier` (`CarrierInfo { pos, dist, brg, icls }`, `icls`
  -> `Some([gs, loc])`). The seeker: `JetPanel.seeker` / `TomcatPanel.seeker` <- `hud.seeker` (`HudSeeker { dir,
  locked }`), the waypoint `wpt` <- `hud.wpt` (`Wpt { name, brg, dist }`, from the new `PlayWorld::selected_island`).
- **JetPanel** <- `JetHud`: `power`, `batt_power`, `batt`, `apu` (`String::from`), `crank` (`as f64`), `caut_lights`,
  `ddi_cautions` (DDI_SKIP / DDI_NAME applied), `ufc_opt`, `flicker`, `mode` (`JMode::as_str`), `arm`, `agl`, `bingo`,
  `fcs_ok` <- `dmg.mods.fcs_ok`, `tgt` <- `HudTgt` (`shoot` -> `Some(shoot)`), `seeker`, `pipper`, `ccip`, `carrier`,
  `radar_range`, `contacts` (`jetplay::Contact` -> `JetContact { az, range, ship, locked, alt }`), `wpt`,
  `master_caution`, `fire`, `lights`, `pbrake`, `warn`, `hover`, `cm`, `ufc`. Not from the layer: `rwr` (cm.js's
  global `RWR`, the host's air-defence picture) and the moving map (`draw_canvas_with_map`).
- **TomcatPanel** <- `TomcatHud`: `seat`, `power`, `ess`, `ss` -> `TcStart { thr_off, crank: Crank as 'OFF'/'L'/'R',
  gen_on: ss.gen_sw }`, `sas_ch`, `dump`, `flicker`, `avionics`, `mode`, `arm`, `wpn` (`as_str`), `count`, `agl`,
  `bingo`, `tgt` -> `TcTarget { pos, range, lock, shoot }`, `seeker`, `pipper`, `carrier`, `tracks` (`Track` ->
  `TcTrack`), `lock`, `tid_range`, `wpt`, `cautions`, `master_caution`, `fire`, `lights`, `pbrake`, `hover`, `sweep`
  (`HudSweep` -> `TcSweep`: 'STUCK' with the CADC failed, the handle 20 unless EMER / OVER), `afcs` (ApMode as
  'OFF'/'ATT'/'ALT'), `hsd_mode`, `gmax` / `gmin` (`Some(..)`), `rwr` (`RwrMark` -> `TcRwr`), `rwr_launch`, `cm`
  (`Some([flare, chaff])`), `wheels`, `alt_low`, `shaker`, `stall_cue`, `stby_off`; `cmd_sel` stays `None`
  (hudState does not set it). `st.eng` / `st.stalled` are read from the airframe (`TcAirframe` already carries them).

### How the HUD goldens are made (tools/golden/air/jethud.mjs, tomcathud.mjs)
- They import jetplay.mjs / tomcatplay.mjs and fly the very same flights (same frames, same dice) through a tap the
  two exporters now call after each frame (`globalThis.__hudTap`; with no tap they write their goldens as before:
  **jetplay.json.gz and tomcatplay.json.gz unchanged, byte for byte**). The load hook exposes `hudState`, `gunPipper`,
  `ccip`, `carrierInfo` (`P.__hud`). A record (every 20th frame, every 8th in the HUD's own flights, and every frame
  where what the HUD shows changes kind) holds the layer's whole state (the exporters' `pstate`: the existing tests'
  `load` restores it), the world and units after the frame, the selected island and a hover id; and the JS's
  hudState fields plus the helpers called unconditionally.
- Situations added: the carrier on the landing line from 3.6 km to over the deck and past it (ICLS on, off at 20 m),
  across the localizer cone's edge (|lx - LAND_X| = 0.4 R at R = 2250 m), abeam outside the cone, far out, ahead of
  the ship; a target walked along the nose from 300 m to 1.45 km (inside and outside the gun's 1200 m), held as the
  same unit so the AIM-9 / seeker locks, in A/A, NAV with the trigger, A/G (the TOMCAT: Sidewinder seeker, then the
  gun with and without the target's velocity, A/G, CRUISE firing, master arm off); bomb runs over flat land until the
  racks are empty, over rising ground, from too high for CCIP; damaged systems (the DDI wording, FCS, the fire light,
  failing avionics); the TOMCAT's sweep in EMER and STUCK (CADC failed), AFCS modes.
- Mutations caught: the pipper's drop 4.5 -> 4.51, the lead `-t` x1.001, the ICLS eye height 2.3 -> 2.31 (TOMCAT 2.4
  -> 2.41), the glide-slope offset 3.5 -> 3.6, the cone 0.4 -> 0.41, the CCIP station 1 -> 2, the DDI wording, the
  avionics flicker threshold, the pipper's A/A and A/G conditions, the TOMCAT's gun count x5, STUCK, the handle's 20,
  the seeker's direction. None found that was not caught.

### Fourth pass: JS defects carried, notes
- **jetplay.js `gunPipper` reads `P.tgt.u.v` without a guard** (tomcatplay.js has `&& P.tgt.u.v`): a HORNET target
  inside 1200 m whose unit has no velocity throws a TypeError in `render` (jetplay.mjs's bandits include such a
  gunship; whether the war builds air units without `v` was not checked). The JS cannot be "ported as is" here: `JetPlay::gun_pipper` gives such a target no lead (the
  TOMCAT's behaviour). The 12 records where the JS throws are kept (hud `null`, the helpers' CCIP and carrier still
  compared) and listed; nothing else differs.
- `ccip()` always predicts from the left inboard rack (`STATIONS.bomb[1]`) whichever racks still carry, while
  `dropBomb` releases in the order 0, 3, 1, 2: the HUD's cue is off by the racks' spacing for three of the four bombs.
  Ported as is.
- A host that removes a unit from `war.units` while the layer still holds it as its target: the JS keeps drawing it
  at its last position; `PlayWorld::unit(id)` (default: a search of `units()`) must keep answering for it, else
  `hud.tgt` is `None` (and the seeker looks along the nose).

Third pass (ngc/native-air3, from ngc/native 0becc517, brief native-briefs/air3.md): the player's jets first. Its
rows are in "Third pass" below; the earlier passes' findings follow unchanged.

## Third pass: status

| JS module | lines | Rust | golden records | values | bit-identical | worst rel err | bench checks | status |
|---|---|---|---|---|---|---|---|---|
| game/js/jetplay.js (all but drawing, sound, cameras) | 522 | src/jetplay.rs | 3,619 recorded API calls in 18 flights (3,521 update, 44 cmd, 35 key, 3 click, 6 hurt, 3 launch, 4 respot, 2 stoppedOnDeck, 1 stow) | 645,932 | 99.980 % | 7.2e-15 | (no node bench) | **done** |
| game/js/units/air/tomcatplay.js (all but drawing, sound, cameras) | 652 | src/tomcatplay.rs | 4,163 recorded API calls in 20 flights (4,026 update, 60 cmd, 56 key, 6 hurt, 3 setSeat, 3 launch, 4 respot, 2 shutdown, 2 stoppedOnDeck, 1 stow) | 1,212,851 | 99.983 % | 3.1e-15 | (no node bench) | **done** |
| game/js/units/defence/cm.js `createDispenser` | 48 | src/cmdisp.rs | (inside both goldens: every press, cartridge and drop) | | | | | **done** |
| game/js/units/air/pilot.js on the player's jets (WINGMAN table, `P.wingman`) | (517) | src/pilot.rs (`PilotOpts::params`, `wingman_params`, `new_on`, `with_airframe`), `JetPlay::wingman`, `TomcatPlay::wingman` | 592 recorded `PL.update` calls in 6 wingman flights (air/wingman.json); air/pilot.json unchanged, byte for byte | 239,861 | 99.985 % | 2.6e-14 | airbench 28 / 28 unchanged; tests/wingman_layer.rs 2 / 2 (the layer's plumbing) | **done** |
| game/js/units/air/c130damage.js | 171 | src/c130damage.rs | 1,033 recorded calls in 22 cases (hit / ignite / pullFire / update / aiCrew / repair / clearSim / damaged / critical / reset) | 164,437 | 100 % | 0 | c130dmgbench 35 / 35 | **done** |
| game/js/units/air/sr71damage.js | 193 | src/sr71damage.rs | the 17 parts' zones (267 numbers) + 695 recorded calls in 28 cases (hit / burst / ignite / shutoffToggle / update / ack / lamp / cautions / repair / reset / damaged) | 115,571 + 267 | 100 % | 0 | sr71dmgbench 42 / 42 | **done** |
| game/js/units/air/rotary/ch46play.js | 348 | - | - | | | | ch46playbench, ch46dmgbench: not ported | **not started** |
| game/js/units/air/sr71play.js | 344 | - | - | | | | | **not started** |
| goal 4: craft.js, craftjet.js, crafttomcat.js, craftsr71.js, basecraft.js, basesr71.js, airwar.js | 1,752 | - | - | | | | basedeploybench: not ported | **not started** |

The value counts include every host call's arguments (messages, effects, weapons, fuel), the result of each call and
both layers' whole state after it (the flight model's included); every die is the JS's and must be drawn as often.
Mutations bite: the g-tolerance rate 0.13 -> 0.1301 puts 101 values outside, one missing `Math.random` draw fails 4
records on the dice count; the TOMCAT's trim rate 0.025 -> 0.0251 puts 1,060 outside.

### The player's jets: what the native program fills and reads each frame
- **HORNET**: `ngc_air::jetplay::JetPlay` (`JetPlay::new(9.0)`, the game's `GRAV`). **Fill** a `JetInput` each frame:
  `keys: JetKeys` (`JetKeys::from_codes(&held_dom_codes)` or set the fields from the keyboard), `hotas: HotasState`
  (`ngc_air::heli::HotasState`, hotas.js `CTL.state`: stick x / y, throttle, rudder, toe brakes, hat, `actions`,
  `pressed` edges), `fire` (the trigger), `now` (ms, a monotonic clock: the eject hold is a real second). Call
  `jp.update(&mut world, dt, &input)`; key presses go to `jp.key(&mut world, code)` (DOM `code` names, returns true if
  used), cockpit clicks to `jp.click`, `jp.cmd` for anything else. `jp.launch(&mut world)` puts a fresh jet on cat 1
  (or the deck queue, through `PlayWorld::deck_spot`), `jp.place(...)` is the runway / air start (a host convenience
  that does what launch() does to the crew state; not in the JS), `jp.respot`, `jp.stow`, `jp.hurt(world, amount, why,
  now)`. **Read**: the flight model `jp.j` (`Airframe`: pos, q, vel, surfaces, gear, hook, flaps, canopy, engines'
  n / ab / nozzle, stores, gun) for the model and the cockpit; `jp.ctl` (the stick and throttles the model flew);
  `jp.thr`, `jp.mode`, `jp.arm`, `jp.tgt`, `jp.contacts`, `jp.cautions`, `jp.master_caution`, `jp.caut_lights`,
  `jp.warn`, `jp.voices`, `jp.agl`, `jp.gens`, `jp.apu`, `jp.batt`, `jp.crank`, `jp.blood` / `red` / `gloc` (the
  vignette), `shake` / `kick` (the cameras), `ejected` (the pilot's chute), `cm` (flares / chaff left), `d` (damage),
  `last_drop` (CCIP's prediction), `alive` / `active` / `dead_t`.
- **TOMCAT**: `ngc_air::tomcatplay::TomcatPlay` (`TomcatPlay::new(9.0)`), the same with `TomcatInput` (the same
  fields), plus `tp.set_seat(&mut world, 0 | 1)`, `tp.shutdown()`. **Read** besides the airframe `tp.a` (with
  `a.tc`: sweep, sweep mode, vanes): `sweep` (the sweep control: mode, handle, thumb, commanded), `ap` (AFCS mode),
  `ss` (switches, generators, buses), `sas_ch`, `hud_mode`, `hsd_mode`, `wpn`, `tracks` / `trk` / `hook` / `lock`
  (the TID), `seek`, `tgt`, `rwr` / `rwr_launch`, `cautions` (advisories in `ADVS`), `alt_low`, `alt_tone`, `wheels`,
  `shaker`, `stall_cue`, `tid_range`, `seat`, `rio`, `ejected` (both seats), `fd` (the pilot AI in the RIO's seat).
- **The host** is one trait, `ngc_air::playkit::PlayWorld`: the ground (`ground_y`, `water_at`, `surf_vel`,
  `carrier`, `on_carrier`), the war (`units`, `proj`, `rwr` = cm.js `RWR`, `fire_missile`, `fire_jet_gun`, `drop_bomb`,
  `drop_cm` = cm.js `dropFlare` / `dropChaff`), the game (`take_fuel`, `cat_clear`, `deck_spot`, `deck_status`,
  `add_score`, `on_lost`, `on_eject`, `toggle_view`), the messages (`say`, `feed`, `voice` = the Betty), the effects
  (`fx(kind, args)`: explode / flash / trail / the particle pools' 16 numbers as the JS passes them), `rnd`
  (`Math.random`), and for the TOMCAT the model's live wingtip (`wing_tip_world`). The app's existing hand
  transcriptions should be replaced by these two structs; nothing else in the app has to change for the jets to fly.

### How the jet goldens are made (tools/golden/air/jetplay.mjs, tomcatplay.mjs, _support/play.mjs)
- **The real layers under Node.** createJetPlay / createTomcatPlay build their models and cockpits; the cockpits draw
  on canvases, so `_support/dom.mjs` gives Node a document whose canvases accept every call and draw nothing.
  main.js's `ctx` and `war` are recorded hooks: every call in order with its arguments and answer (the test answers
  from the record and fails on a call the JS made and the port did not, or the other way round). `Math.random` is a
  recorded mulberry32 (the draws of each call are in the record; the port must draw exactly as many),
  `performance.now` a frame clock. The TOMCAT's compressor-stall generator is the tracked twin of its mulberry32(1981).
- **Closure state through the load hook**: jetplay.js `wasGround`; tomcatplay.js `wasGround`, `trk`, `trkN`. The one
  value the TOMCAT reads from its model's live pose (the wingtip in the world, for the vapour) is recorded as a hook
  through a wrapper that returns the value unchanged. The model is posed after every frame as `P.render` poses it.
- **Recording**: every call of the layer's API from outside (update, key, cmd, click, launch, respot, stow, hurt,
  stoppedOnDeck, setSeat, shutdown) is wrapped; updates are kept when they call the host, raise an event, drop a
  countermeasure or change `alive`, and every 8th otherwise. The record holds the layer's whole state before and after
  (`P` with its damage model, dispenser, flight director and the airframe's `snap` plus its negative zeros), the
  inputs (held key codes, `CTL.state`, the clock, the world's description, the war's units / missiles / RWR picture)
  and the outputs. The test compares the Rust state as JSON in the exporter's shape (`Acc::json`), the airframe with
  `common::numbers` / `flags`.
- **Flights** (HORNET): the cat launch from the moving deck with the cat held fouled, every key on the climb-out, AIM-9
  lock and shots, bombs with CCIP, the gun, flares and chaff until empty; a HOTAS flight (stick, lever taking the
  throttle, rudder, toe brakes, every pressed button, the speed brake held), engines off and the one-key airstart, the
  switches out of order, jettison, DIRECT, hits, fires and the bottles, a break-up by hits; the cold start on the
  switches, the APU's 60 s rundown, a taxi; G-LOC and red-out; DIRECT overstress to break-up; the trap (jetbench's
  scripted pilot through the test hook `P.autopilot`), the deck crew's service, the respot; a bolter; a ramp of rising
  ground (escape-check warnings, then the crash); bingo, fuel low, flame-out out of fuel; a hard landing; crashes on
  land and in the sea; both ejections (held over the sea, the handle twice over land) to the rescue; deck ops (spotted,
  bumped, the cat); dt 1/30, 1/144, 0.1. (TOMCAT): the same plus the RIO's seat (hook, cycle, STT, Phoenix and Sparrow
  shots, TID range, steering the pilot AI), the sweep switches, the emergency handle with and without its guard, the
  hat trim, the SAS channels, AFCS ATT / ALT and its drop, fuel dump, the start on the switches with the deck cart (by
  hand with a wet start, then the one-key start), windmill airstarts, compressor stalls and their recovery, the RWR
  with missiles closing and the ground air defence's picture.

### Third pass: JS defects carried, notes
- No new defect found in jetplay.js or tomcatplay.js. Behaviour ported as is and easy to "fix" by mistake:
  - tomcatplay.js `P.tgt.shoot` is `null` (not false) when the Sidewinder is selected and its seeker has nothing
    (`P.arm && ok && ...` with `ok = P.seek && P.seek.locked`): `TTgt::shoot` is an `Option<bool>`.
  - tomcatplay.js marks the hooked track `locked` before it breaks an out-of-range lock, so a track can read locked for
    the frame its lock broke.
  - The TOMCAT's RWR keeps units that are `gone` (its filter has no `u.gone`); the radar drops them.
  - The RIO's seat ejects 0.4 s before the pilot: its seat time starts at `-0` and is out the same frame.
- The airframe's events now carry `why` (tomcatfm.js `flameout { why: 'stall' }`, which tomcatplay.js reads for its
  message); `TomcatDamage::hit_with` draws from the caller's generator (tomcatplay.js creates the damage model on
  `Math.random`, the generator the whole layer draws from). Every existing golden is unchanged.
- `HotasState` (heli.rs) gained what the jets read: `actions.eject / sweepfwd / sweepaft / lookhat`,
  `pressed.missile / bomb / pickle / flare / chaff / sweepauto`, the toe brakes.

### Third pass: left out of goal 1, and why
- Drawing, sound and cameras: `render` / `renderParked`, `hudState` (the HUD's and displays' data: the gun pipper,
  CCIP's live point, TACAN / ICLS `carrierInfo`, the waypoint), `cockpitCam`, `chaseCam`, `snapChase`, `hudLine`,
  `weapLine`, `hint` / `startHint`, `gfx`, the blob shadow, the chute meshes, every `sfx` / `snd` call (the seeker
  tone, the gun, the TF30s, the chime, the clicks), `cockpit.press` (except the TID range, which the RIO's messages
  read). `carrierInfo` and `gunPipper` / `ccip` are pure and small: the HUD port should take them from here when it
  needs them (`ccip_from` is ported, private).
- `P.wingman` (both) is ported with goal 2 (below); it has no JS golden of its own (it is `pilot.update` with the
  jet's damage mods and leaks around it): tests/wingman_layer.rs proves the plumbing flies the player's jet exactly as
  a pilot owning the same airframe does.

### Goal 2: the pilot on the jet sims
- Every jet sim of ngc-air is already one type (`Airframe`: the escorts, the HORNET's jetfm, the TOMCAT's sim), so
  "generic" is two things: `PilotOpts::params` (a whole table spread over the type's own, as `createPilot(A, { ...WINGMAN.HORNET, ... })`
  does: the HORNET's `landX: undefined` replaces the TOMCAT's -4.5) with `pilot::wingman_params(kind)` (wingman.js
  `WINGMAN`); and a pilot on an airframe someone else owns: `Pilot::new_on(&mut a, opts)` writes `A.landX` / `A.catX`
  onto the player's jet as createPilot does, `Pilot::with_airframe(&mut a, |p| ...)` swaps the owner's airframe in for
  the call (the JS's pilot holds the very object). The war's wingman.js / strike.js: `Pilot::new_on(&mut jp.j,
  PilotOpts { params: Some(wingman_params("HORNET")), side, name, .. })`, then createWingman's state pick (`set` /
  `spawn_air` / `fd.reset`), then `jp.wingman(world, dt, &mut pilot, &mut ai_env, now)` each frame.
- Golden: tools/golden/air/pilot.mjs flies createWingman's starting states (on the cat to CAP, bingo and the trap;
  climb-out with the gear down; CAP recalled to the trap; handed over on final with hook and gear; trapped on deck; an
  unknown kind falling back to the TOMCAT's table) on the HORNET and the player's TOMCAT (fuelX 2, seed 1981) in
  wingmanEnv's world (no foes, no fire) into a separate golden, air/wingman.json; air/pilot.json stays byte for byte
  (checked with cmp). The test's replay loop is pilot_golden.rs's, shared.

### Goal 3: damage on ngc_core::damagecore
- **c130damage.rs**: every call recorded with the model's state, the sim fields it reads or writes and the
  generator's state. 100 % bit-identical. The JS writes cockpit-only gauge fields onto the sim (`e.oilK`, `e.oilHot`,
  `e.oilQf`, `e.firePulled`, `S.hydGauge`) that the Rust `C130` does not have (the flight model never reads them):
  they are `C130Damage::gauges`, `fire_pulled`, `hyd_gauge`. `D.gen` is `gens` (`gen` is reserved in Rust 2024).
  **c130dmgbench ported unchanged: 35 / 35, the same printed numbers as Node.**
- **sr71damage.rs**: the hit zones are built from sr71geo.js's six numbers (`Sr71Geo`: nacelle buttline, axis height
  and tilt, the model frame's CG station and height, the chute station); the test takes them from
  `ngc_models_air::sr71geo` (a dev-dependency) and the 17 parts' 267 zone numbers match the JS bit for bit. The JS's
  `A.dm` carries the cockpit's fields too (recon factor, ANS error, buses, autopilot / ANS availability, oil, hydraulic
  pressures): `Sr71Mods`; the flight model's part is `A.dm` (`sr71::Dm`). 100 % bit-identical over 695 calls.
  **sr71dmgbench ported unchanged: 42 / 42, the same printed numbers as Node** (the one cosmetic difference: the JS
  prints its fire flag `0`, the port `false`).
- No defect found in either. Noted: c130damage.js's `D.hit` passes `'ailerons'` (the bench) straight to
  `C.hit`, which falls back to a pick by weight (damagecore's rule); sr71damage.js's `D.mods` aliases `D.oil` and
  `D.hydP` (the same objects), which no caller can observe between updates.

### Third pass: left out, and why
- **ch46play.js (348) with ch46playbench / ch46dmgbench, and sr71play.js (344)**: not started (time). ch46play.js is
  pure (no DOM): the next agent can drive it under Node directly as ch46playbench does; its damage hand-off
  (`createCH46Damage(P)`, `dmg.after`, `dmg.update`, `dmg.boost`) is ported (rotary/ch46damage.rs). The recording
  kit of this pass (_support/play.mjs: recorded hooks, dice, clock) fits it.
- **Goal 4, the craft hosts** (craft.js, craftjet.js, crafttomcat.js, craftsr71.js, basecraft.js, basesr71.js,
  airwar.js, basedeploybench): not started.

### Third pass: requests for ngc-core / the workspace
- None needed. ngc-air gained two dev-dependencies, both workspace members: `serde_json` (the tests build the Rust
  state as JSON in the exporters' shapes for `Acc::json`) and `ngc-models-air` (the SR-71's geometry numbers).
- Two local `#![allow(clippy::neg_cmp_op_on_partial_ord)]` (jetplay.rs, tomcatplay.rs) keep the JS's
  `!(e.start > 0)` (false for NaN as well as 0), as gameproj.rs already does.

### Third pass: notes for the next agent
- Do first: ch46play.js (pure; ch46playbench drives it in node) on rotary/ch46.rs and rotary/ch46damage.rs, then
  ch46dmgbench; then sr71play.js on sr71.rs + sr71damage.rs. Then the craft hosts.
- The pattern for a layer that talks to a host (tools/golden/air/_support/play.mjs): build the real JS (a stub
  document for anything that draws on a canvas), replace the host with recorded hooks, wrap the API with a depth
  guard so nested calls are not recorded twice, record `Math.random` and the clock, compare the Rust state as JSON
  in the snapshot's shape (`ngc_golden::Acc::json`). The tests' `RecWorld` (tests/play/mod.rs) answers the hooks and
  fails on any call the two sides do not make alike.
- The app should replace its jet parking with `JetPlay` / `TomcatPlay` (see "what the native program fills and
  reads" above); `ngc_air::heli::HotasState` is the one HOTAS struct for the helicopter and both jets.

Second pass (ngc/native-air2, from ngc/native 25766e3, brief native-briefs/air2.md): the AI pilots, damage, airlift,
the air war's state machines, the player's helicopter control layer. Its rows are in "Second pass" below; the first
pass's findings follow unchanged.

## Second pass: status

| JS module | lines | Rust | golden records | values | bit-identical | worst rel err | bench checks | status |
|---|---|---|---|---|---|---|---|---|
| game/js/units/air/pilot.js | 517 | src/pilot.rs | 2,435 recorded `PL.update` calls in 40 flights + 48 `recoveryCourse` ships | 767,225 + 11 | 99.965 % (recoveryCourse 100 %) | 8.2e-12 | airbench 22 / 22 (+ airbench_rw 6 / 6 = the bench's 28) | **done** |
| game/js/heli.js `createHeliInput` (read, assist) | 172 (66 ported) | src/heli.rs | 2,873 recorded `read()` calls in 9 flights of the real UH-1H model | 54,587 | 100 % | 0 | - | **done** |
| game/js/units/air/rotary/transportai.js | 203 | src/rotary/transportai.rs | 1,386 recorded `AI.step` calls (every phase) in 5 missions, 1,258 hook calls | 52,131 | 99.996 % | 1.2e-16 | rotarymission 18 / 18 | **done** |
| game/js/units/air/rotary/ch46ai.js + mv22ai.js | 32 + 33 | src/rotary/ch46ai.rs, mv22ai.rs | 1,323 recorded `flyCH46` / `flyMV22` calls (242 on the ground) | 27,000 | 99.952 % | 2.5e-15 | (in rotarymission) | **done** |
| game/js/units/air/rotary/waspai.js | 127 | src/rotary/waspai.rs | 814 recorded `AI.step` calls (every mode, 158 dice) + 18 `waspTiltLimit` | 10,138 | 99.941 % | 1.9e-15 | waspmission 8 / 8 | **done** |
| game/js/jetdamage.js | 48 | src/jetdamage.rs | 400 scripted calls (random / aimed hits, fires, bottles, updates, repairs) | 5,335 | 100 % (EXACT) | 0 | - | **done** |
| game/js/units/air/rotary/ch46damage.js | 92 | src/rotary/ch46damage.rs | 600 scripted calls (after, ignite, extinguish, update, repair) | 13,797 | 100 % (EXACT) | 0 | ch46dmgbench: not portable yet (see below) | **done** |
| game/js/units/air/airlift/sling.js | 182 | src/airlift/sling.rs | 487 one-step records in 13 runs + 45 `hookExt` calls on the UH-1H + pure functions | 12,662 + 1,620 + 15 | 100 % | 0 | slingbench 34 / 37 (the 3 others fly heliai.js) | **done** |
| game/js/units/air/airlift/heavydrop.js | 104 | src/airlift/heavydrop.rs | 156 load-flight steps + drops + pure functions | 2,102 | 100 % | 0 | (in slingbench) | **done** |
| game/js/fixedwing.js | 74 | src/fixedwing.rs | 1,068 recorded steps and autopilot calls in 5 flights | 17,939 | 100 % | 0 | - | **done** |
| game/js/units/air/gameproj.js | 32 | src/gameproj.rs | 3,101 missile frames in 40 engagements (decoyCheck + homeAAM) | 34,111 | 100 % | 0 | (in airbench) | **done** |

Head of the second pass: see the last commit on ngc/native-air2. 19 exporters (tools/golden/air/), all deterministic
(`node tools/golden/all.mjs air/`); `cargo test` all green, `cargo fmt --check` and `cargo clippy --all-targets`
clean on the whole workspace. Benches now ported whole or nearly: airbench 28 / 28, rotarymission 18 / 18, waspmission
8 / 8, slingbench 34 / 37 (three checks fly the commander's heliai.js).

### Second pass: left out, and why
- **Goal 2, sr71damage.js / c130damage.js**: built on `createComponents` of sim/damagecore.js (the war brief's
  module: hit allocation by weight and by zone, bursts, a generator shared with the damage model); sr71damage.js also
  takes its zones from sr71geo.js (model geometry). Their benches (sr71dmgbench, c130dmgbench, ch46dmgbench) import
  damagecore's `seeded` and `createComponents` too, and ch46dmgbench flies ch46play.js. Port them after damagecore
  (or behind a `Components` trait with a recorded stand-in: the shared generator makes that fiddly).
- **Goal 3, airlift.js / airdrop.js / jumper.js**: airlift.js is the AIRLIFT mode's glue (troops in the Huey's cabin
  through rotary/squad.js and the figures, the sling's hookup man, audio, the HUD) on a THREE scene; airdrop.js the
  C-130 airdrop sortie (the dropship model, cockpit, audio, the vehicles' meshes, figures) around heavydrop.js, whose
  physics is ported; jumper.js is the paratrooper figure and canopy meshes (model milestone, and infantry's meshkit).
- **Goal 4, the air war and the craft state machines**: airwar.js, basecraft.js, basesr71.js, rotary.js, the
  ch46unit / mv22unit / waspunit wrappers, squad.js, ch46troops.js, embark.js are the war's spawning and the units'
  glue around the ported brains: each builds and drives meshes (tomcatmodel, rwmodel, waspmodel, renderkit merge,
  figures.js - another agent's), the deck crew (naval/deckcrew.js), sounds, and the war's projectiles. craft.js /
  craftjet.js / crafttomcat.js / craftsr71.js / jetplay.js / tomcatplay.js / sr71play.js / ch46play.js are the
  player-craft host and the cockpit / input / camera / HUD layers. The pieces of them that are simulation are what
  this pass ported (the AI brains, the hands, the damage models that stand alone, the sling and the drop, the
  missile, fixedwing.js); the benches that drive the rest (embarkbench, basedeploybench, ch46playbench, catdeckbench,
  deckopsbench) need the naval deck crew, the war or the models first. ch46play.js (348 lines: the player's CH-46
  input, systems, AFCS, damage hooks) is the closest to portable: it needs damagecore for its health table.
- transportbench.mjs runs the whole war (tools/sim/headless.mjs): the war domain.

### Second pass: requests for ngc-core / the workspace
- `jsutil::to_fixed` (`Number.prototype.toFixed`): a local one is `ngc_air::jsfmt::to_fixed` (`TODO(ngc-core)`),
  exact on the binary value, ties away from zero; ngc-radio has a one-digit copy. The airlift's `toLocaleString('en-US')`
  on whole numbers is written out in sling.rs.
- `jsmath::hypot4`: still local in rotary/rb.rs (`TODO(ngc-core)`) if the base lacks it.
- Nothing else: no workspace dependency, no lint switched off (one local `#[allow(clippy::neg_cmp_op_on_partial_ord)]`
  on gameproj's `!(u.decoys > 0)`, which treats NaN as none like the JS).

### Second pass: notes for the next agent
- Do first: sim/damagecore.js lands with the war port -> sr71damage.js, c130damage.js and their benches; then
  ch46play.js (+ ch46playbench) on ch46damage.rs, which is ready.
- The recorded-hooks pattern (transportai_golden.rs `RecHooks`): a callback the JS calls is recorded with its answer
  in call order and replayed; the test fails on a call the JS made and the port did not. Dice the same way (waspai,
  the damage models): the step draws from a slice and must draw exactly as many.
- **Negative zeros.** JSON drops the sign of -0 and atan2 reads it: the pilot exporter lists the airframe's and the
  contacts' negative zeros (`negz`) and the test restores them. Expect the same wherever a heading comes from a
  velocity that can be exactly north.
- The app's hand transcription of heli.js (native/app/ngc-app/src/huey.rs) should be replaced by `ngc_air::heli`;
  the six differences are listed under heli.js below.

### heli.js: the player's helicopter control layer (goal 5)
- `ngc_air::heli`: `HeliInput::read` (the keyboard's virtual stick, the collective from the keys or the HOTAS
  throttle whichever moved last, the HOTAS stick that takes over and switches the assist off unless the user chose it,
  rudder, pedals, buttons, hat, the starter and switch buttons, `out.raw`) and `assist` (attitude command with the
  hands-off hover hold, yaw-rate command fading into a damper at speed, the hover trim on the skids, nothing with the
  hydraulics out). Engine-free: the keys arrive as `Keys` (what `keyDown(...)` answers for each combination),
  the hardware as `HotasState` (hotas.js `CTL.state`), `hwOn()` as a bool; the closure's state (`sas`, `sasByUser`,
  `collKb`, `collSrc`, `lastHw`, `kb`, `I`) and `api.stickUsed` are `HeliInput`.
- Golden: the exporter flies the real hueyfm.js through `read()` (keyboard with the assist; the assist off with force
  trim on and off; `toggleSas` / `setCollective`; a HOTAS taking over, the throttle taking and losing the collective,
  null throttle, a stick with no y, rudder, pedals, named / empty sources, buttons; keyboard-only mode; the user's own
  assist choice kept; the hydraulics out; the 2D cave without H; dt 1/144 .. 0.1) and reads the closure through the
  load hook. 2,873 reads (2,353 through the assist): **54,587 values, 100 % bit-identical**, every flag, source string
  and message identical.
- **What differs in the app's hand transcription (native/app/ngc-app/src/huey.rs, not edited: the orchestrator's):**
  1. The assist's integrators start at zero (`Assist::default()`) and the R reset zeroes them; heli.js starts them at
     `{ lon 0, lat 0, ped -0.2, th 0.07, ph -0.02 }` (`AssistI::default()` here): the first seconds after spawning
     differ (pedal trim -0.2 and the pitch / bank targets' trims missing) until the first frame on the skids sets the
     hover trim.
  2. With the assist off the transcription always holds the stick where it is left: it has no force-trim switch. heli.js
     holds it only with `trim` on (`SY.trim`); with it off the stick centres at 3 /s.
  3. No hardware path at all: no throttle-to-collective merge (`collSrc` / `lastHw`, the 0.03 move threshold), no
     stick takeover (assist off and the "FLIGHT STICK" message unless the user toggled it), no rudder / pedals, no
     buttons (fire, winch, rockets, bombs, hat, starter, the switch presses), no `source`, no `raw`.
  4. The assist ignores `mods.hydOk` (harmless today: the app passes no mods to the flight model either).
  5. It uses three's `MathUtils.clamp` (`max(min, min(max, v))`) where heli.js has `Math.min(b, Math.max(a, v))`:
     the same for numbers, different for NaN.
  6. R is the app's reset key; in heli.js R is the winch (`out.winch`).
  The keyboard stick's rates and the assist's arithmetic are otherwise expression for expression the JS's. Replacing the
  transcription with `ngc_air::heli::HeliInput` (`Keys` filled from Bevy's `ButtonInput`, `HotasState` from gilrs)
  removes all six.

### transportai.js, ch46ai.js, mv22ai.js
- The exporter flies tools/rotarymission.mjs's three missions whole (CH-46 deck -> LZ -> deck, the same with the zone
  fouled on the first approach, MV-22 KRAKEN -> airplane mode -> LZ -> KRAKEN) and two more: a CH-46 whose boarding
  holds the spool, sent home on short final, losing its home on the way (hover) and finding it again; a deck turning at
  0.03 rad/s. `AI.step` is recorded every 10th frame of each phase (and at every phase change) with the AI's whole
  state (the persistent `AI.cmd`, `ta`, `spot`, the logs), the pilot's view, what it reads of the sim, the dev
  world's two decks and every hook call with its answer; the Rust test replays the hooks' answers in order and fails on
  a hook the JS called and the port did not. Every phase is covered (spool 101, lift 155, transit 155, waveoff 31,
  hoverchk 47, descend 124, ground 124, lift2 124, rtb 155, sidestep 124, hoverchk2 52, descend2 124, parked 39,
  hover 31): 99.996 % of 52,131 values bit-identical.
- The hands: `flyCH46` reads five sim numbers (wheels on the ground, the collective, both rotors' power, the
  transmission limit), `flyMV22` eleven (plus what the tilt pilot reads: ias, nacelles, beta, mass, density); the
  record carries them, the test sets them on fresh sims. The JS returns the pilot's own `ctl` object and then clips
  its collective: the port clips both the returned stick and `p.ctl`. The MV-22's `cmd.nac` / `cmd.gear` /
  `cmd.agl` (written on the AI's command object for the tilt pilot) are compared too.
- `devworld.js` (the benches' island and two ships) is rebuilt as a test helper (tests/devworld), not in the crate:
  the brief lists it for the renderer milestone, but it is pure and the mission benches fly in it.
- **rotarymission ported (tests/rotarymission.rs): 18 / 18, every printed number equal to Node's** (phase times, sink
  rates 0.18 / 0.20 / 0.23 m/s, LZ offsets 0.52 / 0.47 / 0.71 m, min AGL 27 / 32 m with where, torque 105 % / 97 %
  with when, the wave-off line, min nacelle 0 deg, 205 KIAS): free runs of up to 21,000 frames.
- transportbench.mjs is not portable here: it runs the whole war (tools/sim/headless.mjs `runWar`), the war domain.

### waspai.js
- The exporter flies tools/waspmission.mjs's swarm and ambush physically in the dev world plus a guard corner (no
  target, sweeps; a target that comes and goes; a WASP with no options) with `Math.random` replaced by a mulberry32
  whose draws are recorded per step; the Rust step takes the dice as a parameter (`rnd`) and must draw exactly as
  many. The swarm's `ctx.others` are the JS's `me` objects, compared by identity and skipped until they have a
  position: `Vec<Option<Me>>` and `me_index`. 814 steps over guard / ambush / strafe / snipe / swarm: 99.941 % of
  10,138 values bit-identical.
- **waspmission ported (tests/waspmission.rs): 8 / 8.** The ambush prints Node's numbers (7.7 s hidden, sprung at
  25.0 s); the swarm's differ (min 11.1 m to the target, 9.0 m separation, firing windows 31 / 48 / 56 / 52 s against
  Node's 12.1 m, 8.7 m, 22 / 35 / 39 / 39 s) because the bench's dice are unseeded `Math.random` (a seeded
  mulberry32 here): the JS bench itself changes run to run there.

### Damage (goal 2)
- jetdamage.js and ch46damage.js stand alone: scripted call sequences with the dice recorded (tools/golden/air/
  damage.mjs), 100 % bit-identical at `Tol::EXACT` (only + - * and the generator). The CH-46's health table and
  systems (`P.hp`, `P.sys`: ch46play.js's) are passed in; `S.mods` is the CH-46 sim's `Mods` (engK, vib).
- **sr71damage.js and c130damage.js are not ported**: both are built on `createComponents` of sim/damagecore.js (the
  hit allocation by weight and by zone, bursts, the shared generator), which the war brief owns, and sr71damage.js
  takes its hit zones from sr71geo.js (the model's geometry: the renderer milestone). The way in, once damagecore is
  ported (or as a trait now): `C.hit` / `C.burst` / `C.hp` behind a trait, the generator shared through it.
  sr71dmgbench / c130dmgbench / ch46dmgbench all import damagecore too (`seeded`, `createComponents`), and
  ch46dmgbench flies ch46play.js (goal 4).

### Airlift (goal 3): sling.js, heavydrop.js
- **The Huey's `Env::ext` hook now has its other half.** `sling::SlingHook` is `hookExt`: the load in a `RefCell`
  (the flight model calls its hook through `&`), the sling's world from a closure (`envOf`: the downwash at the load,
  `downwashAt` from the sim's inflow and rotor speed). One-step records of `S.step` from slingbench's own runs (the
  fixed-hook pendulum, the period against the pendant length, static tension and bounce, the coupled pendulum, a snatch
  that parts the load) and corners (wind, a load lowered into the sea, a free fall, the load's yaw after a turning
  hook), and the UH-1H hovering, cruising at 95 kt (the sail-and-oscillate force) and setting the load down with the
  load on `env.ext`: 100 % bit-identical; the `hookExt` callback from 45 recorded helicopter states (force, torque,
  hook position and velocity, downwash): 100 %. `hookCheck`'s `toLocaleString('en-US')` is written out (thousands
  separators on whole numbers).
- **slingbench ported (tests/slingbench.rs): 34 / 34 of the checks that stay in this domain, every printed number equal
  to Node's** (periods 4.93 / 5.74 s, damping 93 %, 1.000 g / 8.0 %, 1.01 Hz, coupled 4.33 s, snatch 4.99 g PARTED, the
  hook-limit strings, hover 33.8 -> 49.8 psi, +4.7 %, 9916 lb, swing 11 deg / 4.0 deg/s, trail 4.5 deg, 95 kt 59.0 deg,
  set-down at 23.1 s, release +4.5 m/s, the drops 7.8 / 8.0 / 8.7 m/s, 2.9 g, 133 m in 36 s). Not ported: the three AI
  ferry checks (they fly units/commander/heliai.js, the commander's). The Huey autopilot of tools/hueypilot.mjs moved
  from hueybench.rs into tests/hueypilot (shared; hueybench unchanged and passing).

### pilot.js
- **One update from a recorded state.** The exporter (tools/golden/air/pilot.mjs) flies airbench's own scenarios (both
  sorties, the wave-off and the bolter, the ridge, the REAPER orbit, the 12 BVR / merge fights with both pilots
  recorded, the 3 SHAHED salvos) and corners the bench does not reach: a cat held by `catClear === false`, a foul deck
  in the pattern (`env.deckClear`), `env.wantDeck`, a straight-in, high ground under the final (`needsLane`,
  HOLDING), islands that force a terrain wave-off and a flipped pattern, a strike (guard off inside 400 m) then no
  strike point (patrol) then no carrier (orbit the anchor), a dive into the sea and the dead state. `PL.update` is
  wrapped: a sampled or eventful call is stored with the pilot's whole state (every field the JS adds to `PL` on
  first use; the terrain look-ahead cache `PL._nc` and the orbit floor `PL.orbF`, which change results), the FD's,
  the airframe's, and the world (the carrier as numbers, the terrain by kind: flat, airbench's ridge, gaussian
  islands; the foes and missiles as snapshots with ids for the JS's object identities; `inFlight`; the deck
  callbacks). After it: the same states, the events, every `env.fire` call (kind, store index, target, weapon), every
  message said (with its `+t.toFixed(1)`), the `wantDeck` calls.
- 99.965 % of 767,225 values bit-identical, none outside 1e-9; all 203 messages, 46 shots and every event, state,
  mode, target and threat identical. A 0.55 -> 0.5501 change of the orbit lead puts 9,478 values outside.
- **Trap: a negative zero decides a branch.** `need()` keys its cache on `Math.round(Math.atan2(dx, dz) * 20)`; a
  jet flying due north has `vel.x = -0`, `atan2(-0, -1) = -pi`: key -63 where `+0` gives 63, so the cache gets two
  entries and the next look-ahead reads a different one. JSON cannot carry -0, so the exporter lists the negative
  zeros of the airframe's and the contacts' vectors by name (`negz`) and the test restores them.
- `Number.prototype.toFixed` is in the messages (`FOX THREE AIM54  1498 m`, `BINGO 1900 kg`, the LSO's wave-off
  reason) and in the log's time stamps: `ngc_air::jsfmt::to_fixed` rounds the exact binary value half away from zero
  as V8 does (Rust's `{:.N}` rounds exact ties to even). TODO(ngc-core).
- Port shape: the pilot owns its airframe (`Pilot::a`); `env` is the `PilotEnv` trait, a method exactly where the JS
  calls one (`with_air` hands `A.step` / `A.attachCat` the airframe's own `Env`). Object identities (`t !== PL.tgt`,
  `m.tgt === PL.unit || m.tgt === A`) are the host's ids (`Contact::id`, `Pilot::unit` / `Pilot::aid`).
- **airbench ported (tests/airbench.rs, with airbench_rw.rs the whole bench): 28 / 28 and the same printed numbers as
  Node** for the sorties (cap at 20 s, r 446-490 m, alt 249 m, rtb at 313 s, 3 wire at 415 s, td -2.3 m/s, 3.3 g,
  111 m), the recovery, the ridge (57 m / 115 m), the REAPER orbit (r 264 m), all 12 fights (wins, losses, times,
  weapons, g, min alt) and the drone salvos (9 / 12) - free runs of up to 54,000 frames. The one difference: BVR seed 6,
  the SHRIKE's rounds fired (20 here, 21 in Node): the bench's gun dispersion is unseeded `Math.random` (a seeded
  mulberry32 here), so the JS bench itself varies there. The bench's worlds are rebuilt as it builds them; the
  ALBATROSS' angled-deck sponson reads `CV41_PLAN` from units/naval/cv41plan.js (the naval domain's file, read-only).

Contract: `docs/ngc1980/NATIVE.md`. Base: ngc/native 35246e8, merged forward to 3435d4a (three::Graph, RNG state accessors).
Exporters `tools/golden/air/`, goldens `native/golden/air/`, crate `native/crates/ngc-air`.

## Status

| JS module | lines | Rust | golden records | values | bit-identical | worst rel err | bench checks | status |
|---|---|---|---|---|---|---|---|---|
| game/js/hueyfm.js | 452 | src/huey.rs | 1,683 one-step records in 77 flights + 320 inflow / VRS points | 124,648 + 640 | 99.83 % (+ 99.4 % / 100 %) | 7.4e-13 | hueybench 41 / 41 | **done** |
| game/js/units/air/airframe.js + game/js/jetfm.js | 450 + 69 | src/airframe.rs, src/jet.rs | 1,250 one-step records in 39 flights + 396 aeroCoeffs points + 46 pure-function values | 89,094 + 1,584 + 46 | 99.96 % (aero 99.2 %) | 6.0e-15 | jetbench 24 / 24; jetfingerprint 12 scenarios: same frame count (15,411), `crash` bit-identical over its free run | **done** |
| game/js/units/air/tomcatfm.js | 173 | src/tomcat.rs | 1,182 one-step records in 47 flights + cadcSweep / wingTip / aeroAt / loadouts | 112,185 + 560 | 99.92 % (pure 100 %) | 5.4e-14 | tomcatbench 31 / 31 (+ its Hornet fingerprint check = tests/jetfingerprint.rs) | **done** |
| game/js/units/air/fd.js | 104 | src/fd.rs | 768 recorded calls (steer, dirTo, dirHdg, wingsLevel, pitchFor, rollFor, throttleFor, setThrottle) on the Hornet (NDI) and the Tomcat (SAS) | 75,911 | 99.93 % | 1.9e-16 | (the bench pilot of tomcatbench / tomcatsysbench) | **done** |
| game/js/units/air/tomcatsys.js | 167 | src/tomcatsys.rs | 344 recorded calls (sweepPress / sweepStep / afcsEngage / afcsStep / startAir / startPress / startAuto / startStep / startPost) | 33,299 | 99.99 % | 3.7e-16 | tomcatsysbench 42 / 42 (+ its Hornet fingerprint check) | **done** |
| game/js/units/air/tomcatdamage.js | 59 | src/tomcatdamage.rs | 2 x 123 scripted calls (mulberry32(7) and a constant generator) | 3,044 | 100 % | 0 | (in tomcatsysbench) | **done** |
| game/js/units/air/rwfm.js | 150 | src/rwfm.rs | 374 SHRIKE / REAPER one-step records in 12 flights; 753 SHAHED step / guide records | 23,815 + 13,096 | 99.69 % / 99.88 % | 3.3e-16 (rel, above the 1e-12 floor) | airbench RUNAWAY section 6 / 7 (the REAPER orbit needs pilot.js) | **done** |
| game/js/units/air/rotary/rb.js, rotor.js, pilot.js, ch46fm.js | 136 + 112 + 64 + 197 | src/rotary/rb.rs, rotor.rs, pilot.rs, ch46.rs | 576 CH-46 one-step records in 34 flights + 60 pilot calls + rotor / rb pure functions | 60,344 + 780 + 244 | 99.82 % (pilot 99.87 %, rotor inflow 100 %, hypot4 100 %) | 1.9e-14 | ch46bench 21 / 21 | **done** |
| game/js/units/air/rotary/mv22fm.js, tiltpilot.js | 207 + 82 | src/rotary/mv22.rs, tiltpilot.rs | 383 one-step records in 30 flights + 160 pilot calls + vStall / corridor / nacFor | 40,684 + 3,040 + 108 | 99.61 % (pilot and corridor 100 %) | 7.0e-14 | mv22bench 21 / 21 | **done** |
| game/js/units/air/rotary/waspfm.js | 100 | src/rotary/wasp.rs | 232 one-step records in 21 flights + 24 flowFor points | 9,744 + 48 | 99.72 % (flowFor 100 %) | 1.1e-14 | waspbench 13 / 13; rotarycontactbench 27 / 27 (all three aircraft) | **done** |
| game/js/units/air/c130fm.js | 525 | src/c130.rs | 700 one-step records in 27 flights + 120 autopilot calls + aero / prop pure functions | 85,846 + 1,560 + 791 | 99.81 % (autopilot 100 %, pure 99.1 %) | 4.1e-16 (rel, above the 1e-12 floor) | c130bench 46 / 46 | **done** |
| game/js/units/air/sr71fm.js | 404 | src/sr71.rs | 510 one-step records in 22 flights + aero / j58 / ISA / spike pure functions | 48,806 + 1,255 | 99.76 % (pure 98.1 %) | 3.1e-14 | sr71bench 24 / 24 | **done** |

## How the goldens are made

- **One frame step from a recorded state.** The exporter flies the node bench's own flights (tools/hueybench.mjs through
  tools/hueypilot.mjs's autopilot) plus corners the bench does not reach, wraps `H.step` and records, at sampled frames
  and at every frame with an event: the complete state before, the controls, the ground (`env.desc`), the state after,
  the event list and the returned event. The Rust test restores the state, steps once, compares every number (1e-9),
  every flag, the death, the event list and the returned event (exact).
- **Closure state read through a load hook.** hueyfm.js keeps the skid slip anchors (`slip`) and the touchdown latch
  (`wasDown`) in its closure, where no caller can see them, and both change results. `tools/golden/air/_support/instrument.mjs`
  registers a Node load hook that appends a read-only accessor (`H.__hidden`) before the factory's `return H;` as Node
  loads the file: nothing in the arithmetic changes, game/js is not written, a patch that does not match exactly once
  fails the export.
- **Grounds the Rust test rebuilds exactly:** sea (-500, water), flat at a height (wet or dry), a plane slope, the
  bench's moving turning deck (its surface velocity exported as numbers, not re-derived with sin / cos), and the zone
  terrain (`world/terrain.js zoneH` on the JS side, `ngc_world::zone().height` on the Rust side, which is bit-identical).
- Flights recorded (hueyfm): hover trim and each control stepped and at its stops (and beyond: the servos clamp),
  Heffley's level-flight trims, 124-145 kt (retreating blade stall), ground effect, 50 psi climbs, vortex ring and the
  recovery, autorotation (NR held, full down, engine failure in cruise, the flared landing to touchdown), pedal steps,
  tail rotor loss in the hover and at 100 kt, governor droop, cold start, hung start, roll-on, parked, the moving deck
  and lift-off from it, inverted, knife edge, 60 deg nose down, a tumble, tail-first, sideways, fast vertical descent and
  climb, hydraulics off, damaged / dead engine, failed transmission, damaged rotor and tail rotor, EMER governor,
  beep, quick start flags, a draining tank (`env.fuel`), the game's 9.0 gravity with an external mass, six frame times
  (1/30 .. 1/240 and 0.1 s), sloped landing and reset on a slope, hard landing, crash on sink and on slide, ditching
  (water as function and as boolean), tilted touchdown, roll-over, tail strike, nose-in, rotor strike, skid tolerance,
  hover-taxi and landing on the zone terrain, the 2D cave's `axial()`.

## Measured

- hueyfm one-step: 1,683 records, 124,648 values, **124,440 bit-identical (99.83 %)**, none outside 1e-9 (worst
  7.4e-13 relative); every flag, death, event list and returned event identical. The differences come only from
  sin / cos / pow / atan2 / exp / tan (libm against V8) and stay at the last bits for one frame.
- inflowTarget 99.4 % bit-identical (pow for `xc ** 3`, `xc ** 4`), vrsLevel 100 %.
- The harness bites: changing the skid spring from 160000 to 160000.5 puts 11,566 values outside the tolerance.
- **hueybench, ported unchanged (tests/hueybench.rs, with the autopilot of tools/hueypilot.mjs): 41 / 41 pass, and every
  printed number equals the JS bench's to the printed digits** (hover 36.5 psi, 15.3 deg collective, 4.2 deg pitch,
  autorotation 1925 fpm, 334 rpm full down, cold start light-off 3.8 s / idle 12.6 s / governed 20.7 s, Nr -0.70 ...).
  The whole bench runs in 0.14 s in Rust (debug profile at opt-level 2) against several seconds in Node.

- **Hornet (airframe.js + jetfm.js), one step from 1,250 recorded states** (the 12 jetfingerprint scenarios, the
  jetbench flights, and: 6 km altitude, supersonic, DIRECT-mode overstress and break-up, CAS failed, gear and hook
  failed, the gear cycled above the gear speed, an inverted spin, belly landings on land and in the sea, gear collapse,
  hard and firm landings, a tail scrape, a towed jet on a heeling deck (deck pitch / roll), a catapult shot from it, a
  fouled deck (`catClear` false), the straight-deck trap (`landAng` 0)): 89,094 values, **89,057 bit-identical
  (99.96 %)**, none outside 1e-9 (worst 3.6e-15); every flag, death, store, event and event value identical.
  aeroCoeffs over 396 (a, b, M, configuration) points: CL / CY / sep 100 %, CD 97 % (the `flap ** 1.5`, `sin`);
  rhoAt, sasGearing (with and without `gexp`), landFrame / landToShip within 6e-15.
- **jetbench ported unchanged: 24 / 24, the same printed numbers as Node.**
- **Tomcat (tomcatfm.js on the airframe), one step from 1,182 recorded states**: tomcatbench's flights (flown by the JS
  flight director as the bench flies them) and the corners: every sweep mode (auto, manual, emergency incl. a command
  out of range, oversweep on deck to 75 deg), half-rate sweep on one hydraulic system, the glove vanes fully out (M > 1.4
  at 9 km), deep-AoA compressor stalls with four seeds (141 records with a stalled engine), a stall held into a
  flame-out and one cleared, `stallRisk`, throttle slams slow, the AI fuel factor `FUEL_X`, every loadout, a trim, SAS
  failed, one engine out at high AoA, an inverted departure, cat shots (incl. the hands-off flyaway), trap, tow, belly
  and hard landings: 112,185 values, **112,090 bit-identical (99.92 %)**, none outside 1e-9 (worst 5.4e-14); every
  flag, sweep mode, event (compstall / stallclear / flameout included) identical. The compressor-stall dice are the
  same draws: the exporter swaps the sim's mulberry32 for an identical one whose state it can read
  (`trackedRng`), the Rust side resumes it with `Mulberry32::new(state)`.
- cadcSweep, wingTip, aeroAt (the sweep tables, the spoiler lock-out past 57 deg, the vanes), loadouts: 100 %.
- **tomcatbench ported unchanged: 31 / 31, the same printed numbers as Node**; the bench's pilot is ngc_air::fd (the
  port of fd.js), so the flight director is exercised end to end here too.
- **Flight director (fd.js)**: the exporter wraps every FD method during AI-style flights on both airframes (a
  waypoint circuit with climb / dive limits and speed changes, heading steering, a reversal with push-instead-of-roll,
  the inner loops in the PA configuration with `grav` 9.81, wings level on the cat stroke, a stalled TF30 idled) and
  records sampled calls with the FD's and the airframe's whole state before and after: 768 calls, 99.93 % of 75,911
  values bit-identical, none outside 1e-9.
- **Tomcat systems (tomcatsys.js)**: every call of tomcatsysbench's flights is wrapped and sampled with the state of
  everything it reads or writes (sweep control / AFCS / start state, airframe, the AFCS's FD, the pilot's stick):
  344 calls, every message string, mode and event identical, 99.99 % of 33,299 values bit-identical.
  **tomcatsysbench ported unchanged: 42 / 42, the same printed numbers as Node.** tomcatdamage.js: two scripted
  sequences of 123 calls each, 100 % bit-identical (it uses only + - * and the generator).
- The aero cache of aeroAt (`A._K` keyed on sweep + 1000 vane) is kept as the JS keeps it (`TomcatState::k_cache`) and
  restored from the recorded state: on a key collision (a sweep and vane pair summing to the cached key) the JS keeps
  the stale table, and so does the port.
- **jetfingerprint** (tests/jetfingerprint.rs): the 12 scenarios flown free from their start, hashed as the JS hashes
  them. Both sides fly 15,411 frames (every death on the same frame); `crash` hashes equal to tools/jetfingerprint.ref
  over its whole free run, the other eleven differ: a last-bit difference of libm's sin / cos / pow against V8's enters
  somewhere in thousands of frames and is carried on. The free-run hash is therefore informational (one scenario pinned
  as a regression guard); parity is the one-step test.

- **RUNAWAY aircraft (rwfm.js)**: the SHRIKE (NDI, one engine, list stores) and the REAPER (the turboprop engineFn: lagged
  power, eta P / EAS capped by static thrust, an exponential EGT, a flame-out out of fuel, a damaged engine) fly on the
  same airframe code; 374 one-step records (top speed, pull and roll, DIRECT overstress, cat, taxi, landing, stores gone,
  fuel factors; cruise, idle, out of fuel, damaged, ground run, cold): 99.69 % of 23,815 values bit-identical. The
  SHAHED point mass and its autopilot: 753 records off the rail, over a hill, in hard turns, in the dive, with the throttle
  cut, at the speed floor: 99.88 % of 13,096 values bit-identical. airbench's RUNAWAY checks 6 / 7 with the JS's numbers.

- **The rotary kit and the CH-46E** (rb.js, rotor.js, pilot.js, ch46fm.js): rb.js keeps its gear state (slip anchors,
  `wasDown`, the previous load sum) and the gear objects, whose friction the CH-46's wheel brakes rewrite, in its closure:
  the exporter reads them through the same load-hook instrumentation. 576 one-step records (ch46bench's flights, the
  player's cold start with condition levers, starters and the rotor brake, wheel brakes released, damage, the N2 beep,
  hard and crash landings, a roll-over, ditching and floating, an obstruction, thin air up to 11,000 ft, other frame
  times): 99.82 % of 60,344 values bit-identical, none outside 1e-9; every flag and event identical. The AI pilot's
  step: 60 calls, 99.87 %. **ch46bench ported unchanged: 21 / 21, the same printed numbers as Node.**
- rb.js normalises its quaternion with `Math.hypot` of 4 arguments; ngc_core has 2 and 3. A local `hypot4` follows V8's
  MathHypot builtin (max out, Kahan-summed squared ratios) and matches it to the bit on the test values (marked
  `TODO(ngc-core)`).

- **The SR-71A** (sr71fm.js): all its state is on `A` (no closure state), so no instrumentation; `A.rand` (Math.random
  unless the host sets it) is a tracked mulberry32 in the exporter and `sr71::Rand` here (`Mulberry` restored from the
  recorded state, or `Const(1.0)`, the bench's `() => 1`). 510 one-step records (sr71bench's flights: take-off, level
  at 20,000 / 30,000 ft, the climb to Mach 3 on the Mach / KEAS holds, Mach 3.2 cruise, full AB past the CIT limit with
  the engine damage, the forced unstart and restart, the landing with the chute, roll and pitch; and the corners:
  sr71damage.js effects in `A.dm`, manual spikes off schedule with random unstarts and the restart switch off, a cart
  start with TEB light-off, an engine shut down, fuel out, the chute torn off, gear overspeed, overstress, overspeed, the
  canopy open, SAS and limiter off, trim, the heading / KEAS / attitude holds, refuelling, a hard landing, gear collapse,
  belly scrape and crash, ditching, a high-alpha unstart): 99.76 % of 48,806 values bit-identical, none outside 1e-9,
  every flag, event and the generator state identical. **sr71bench ported unchanged: 24 / 24, the same printed numbers
  as Node.** Events' `why` strings (`flameout` 'fuel', `engineDamage` 'CIT', `chuteFail` 'damage') are not carried.

## JS defects carried

- **ch46damage.js: the sync shaft's vibration accumulates.** `m.vib = (m.vib || 0) + (1 - h.sync) * 0.3` adds to the
  persistent `S.mods` every step, so with a damaged shaft `M.vib` grows without bound (the flight model then caps
  `S.vib` at 1: a damaged shaft reads as full vibration within a few frames). Ported as is.

- **waspai.js: the firing window ignores a blocked line of sight.** `AI.fire = AI.aimOk && (ctx.los ? ctx.los : true)`
  is true when `ctx.los` is false (meant: `ctx.los ?? true`), so a WASP fires through the hill it hides behind.
  Ported as is (`fire = aim_ok`, with a comment).

- **c130fm.js: the wheel brakes never anchor.** In `gearForces` the slip-anchor update (`A.slip[i] = bmax > 0 ? A.slip[i] + vlong * h : 0;`)
  is on the same line as, and after, the `// anti-skid, effective mu ~0.42 (INFERRED)` comment, so `A.slip` stays 0 and the
  brakes hold by the deadbeat term alone (the bench's "brakes hold 10,000 in-lb" still passes). Ported as is.

- **mv22fm.js: the landing gear never moves.** The actuator line (`if (ctl.gear !== undefined) S.gearCmd = ...; S.gear = mv(...);
  body.gearDown = S.gear > 0.9;`) is on the same line as, and after, the `//` comment that ends the nacelle line, so it
  is a comment: `ctl.gear` does nothing, `S.gear` stays at its reset value 1 (the bench's `S.gear = 0` above 80 kt only
  changes the fuselage drag term) and `body.gearDown` stays true unless the host sets it. Ported as is (no gear code in
  `Mv22::sub`); the golden includes belly landings with `body.gearDown` set false by hand to cover the gear-up branch.

- **airframe.js `hardT` never returns to zero.** After a hard landing `A.hardT = 0.5` and `if (A.hardT) A.hardT -= h`
  runs every gear pass; repeated subtraction of 1/240 from 0.5 never lands on exactly 0 (it reaches -0.0125 after 123
  passes and keeps going), so `!A.hardT` stays false and no second 'hardland' event is ever raised for that airframe
  (reset() does not clear it either). Ported as is (`hard_t` keeps decrementing).

None found in hueyfm.js. Notes of behaviour ported as is (not defects, but easy to "fix" by mistake):
- `contact()` returns early on water / crash, but the substep carries on (integration, read-outs, `rotorStrike`, which
  can overwrite `dead` with 'rotor'); the frame loop stops only at the next substep.
- `axial()` does not clear `H.events`, so they pile up across calls.
- `slip` read-out: `vb.y / max(5, V) * 2.5 + (-Fb.y / (m g)) * 0`: the `* 0` term is kept (it turns an infinite or
  NaN force into NaN).

- **sr71fm.js: the wheel brakes never anchor** (the same pattern as c130fm.js): the slip-anchor update
  (`A.slip[i] = bmax > 0 ? A.slip[i] + vlong * h : 0;`) is after the `// (ngc/look-damage: no brakes ...)` comment on the
  `bmax` line, so `A.slip` stays 0. Ported as is (the landing still stops: the chute does the work).
- sr71fm.js `resetGround(..., { running: false })` re-creates the engines with `Object.assign(e, newEngine(false))`,
  which keeps `abFill` / `lit` / `calm`; ported the same way (not a defect, a trap).

## Left for later / out of scope

- (first pass) `env.ext` had no golden case: done in the second pass (sling.js, `SlingHook`).
- sr71damage.js (the SR-71's systems / damage layer that writes `A.dm`) and tools/sr71dmgbench.mjs are not ported;
  `A.dm` is a plain struct (`sr71::Dm`) the host fills.

- AI behaviours that fly these models (units/air/pilot.js for the jets, rotary/transportai.js, waspai.js, ch46ai.js,
  mv22ai.js) are not ported: airbench's carrier-sortie and combat sections and its REAPER-orbit check need pilot.js
  (and gameproj.js, the naval models).
- Renderer-side code is out of scope (models, cockpits, sounds: c130model.js, ch46model.js, mv22model.js, waspmodel.js,
  ch46cockpit.js, rotorsound.js, ...).

## Requests for ngc-core / the workspace

- `jsmath::hypot4` (or an n-ary `hypot`): rb.js normalises quaternions with a 4-argument `Math.hypot`. A local
  `ngc_air::rotary::rb::hypot4` follows V8's MathHypot builtin and is bit-identical on the test values
  (`TODO(ngc-core)`).
- Nothing else was needed: ngc_core::three covered every three.js call in these models.

## The UH-1H's game layer

Branch ngc/native-hueygame (from ngc/native 09232ec4, brief native-briefs/hueygame.md): heli.js's systems, main.js's
helicopter layer (`updateHeli` and what it calls), hueysight.js. New files only: `src/helisys.rs`, `src/hueygame.rs`,
`src/hueysight.rs`, `tests/hueykit/`, `tests/helisys_golden.rs` (and the game layer's tests), `tools/golden/air/helisys.mjs`
(and the others named below).

### State (rewritten at every commit)
- Done and committed, all three goals: heli.js `createHeliSystems` -> `src/helisys.rs` (helisys.json); hueysight.js's
  numbers -> `src/hueysight.rs` (hueysight.json); main.js's helicopter layer and the craft `heliC` -> `src/hueygame.rs`
  (hueygame.json, main.js cut between anchors: "How hueygame.json is made"). Every golden passes at its tolerance;
  `node tools/golden/all.mjs air/` 38 / 38 deterministic; all 59 ngc-air test binaries, fmt and clippy green.
- In progress: nothing.
- Next (for a successor): the program adopts `HueyGame` (the per-frame sequence below); the world hooks left to
  main.js code that is not ported yet (the rescue / logistics, heliHome, the deck stow) are the natural next ports.
- Do not trip over: ngc-air now depends on ngc-ground (for `ngc_ground::root::damage::HeliDamage`, damage.js, already
  ported and golden-tested there); one line in crates/ngc-air/Cargo.toml.

| JS module | lines | Rust | golden records | values | bit-identical | worst rel err | bench checks | status |
|---|---|---|---|---|---|---|---|---|
| game/js/heli.js `createHeliSystems`, `CAPTIONS`, `fuelBurnPct`, `HELI` | 35-101 (+ 13-27) | src/helisys.rs | 4,027 frames in 10 flights of the real flight model (66 switch / damage actions) | 488,431 | 100 % | 0 (`Tol::EXACT`) | (no node bench) | **done** |
| game/js/hueysight.js `MIL`, `SIGHT_HARMONY`, `sightLine`, the frame and mount placement of `buildHueySight`, `toggle` / `lampToggle` / `brighter` / `update` | 22-26, 92-93, 108-123 | src/hueysight.rs | sightLine at 6 eyes x 3 harmonies, 6 frames, 278 calls in 2 sequences (scripted, 200 seeded) | 1,937 + 2,502 | 100 % + 78.6 % (uToLocal: the test frame from sin / cos) | 0 + 2.7e-14 | (no node bench; the model crate's port gives the same sight line, checked) | **done** |
| game/js/main.js `updateHeli`, `advise`, `serviceAt`, `service`, `refuelAtBase`, `killPlayerZ`, `hurtHeli`, `doSwitch`, `toggleEngine`, `operateSwitch` / `pickSwitch` (rules), `heliLook`, `heliPanel`, `hueyLine`, `hueyHint`, `hueySound`, `resetZarch`, the craft `heliC` | 230-240, 1319-1327, 1363-1404, 1417-1621, 1634-1684, 2151-2155 | src/hueygame.rs | 2,029 updates + 260 other calls in 20 flights (each with its tape of world effects and its dice), 2,029 views | 621,381 + 58,743 + 161,900 | 99.945 % + 100 % + 100 % | 5.4e-14 (H.w after a step: sin / cos) | (no node bench) | **done** |

### Notes as they came
- **helisys.json**: flights of the real hueyfm.js with the real damage.js and the real createHeliInput, each frame
  in updateHeli's order (actions, `HI.read`, `starterKey`, `controls` merged into ctl, `H.step`, `update`, the fuel).
  Flights: a cold start by the switches (BAT, MAIN FUEL, the grip to idle on PgUp, the starter held on Home to 40 %
  N1, GEN, INV, the master caution reset, the grip open, a lift-off, LOW RPM AUDIO, FORCE TRIM, an unknown id); the
  starter latch (released at 42 % N1; a second start released by the battery off); the quick start (crank, rollon,
  PgDn stopping the roll-on, PgUp); a hot start from the pad and the governor to EMER flown on the grip (the beep set
  and cleared), back to AUTO; the generator, inverter and battery off in a hover with the landing light; damage
  lighting the captions (engine, fuel tank, transmission, tail, hydraulics and the boost switch, a fire, low fuel,
  two random hits with their dice, a repair); a shut-down on the pad; an engine cut in the air (RPM light, horn, the
  LOW RPM AUDIO switch); a quick start at dt 1/144 and 0.1. Each call is run from the JS state before it: the
  actions from `pre`, `controls` from `s0`, `update` from `s1`; the flight model's fields the systems read come from
  the record (n1, n2, omega, run, gasP, torque, starter, c.coll, fuelFlow).
- `S.gen` is `generator` in Rust (`gen` is a reserved word); `toggle` answers `Option<SwitchPos>` (`undefined` for
  'mc' and unknown ids is `None`). `S.mcSeen` is an insertion-ordered list (a JS Set). `G` is passed to `update` as
  `g_fuel` / `g_light`; `D` is `HeliDamage`.
- JS facts noted: `S.beep` is never written by the game (it reaches the flight model as 0); `say` is handed to
  `createHeliSystems` and never called; `S.n2Prev` is never read. The cockpit's MAIN FUEL switch is not a plain
  switch in the game: `doSwitch('engine')` is `toggleEngine` (the quick start when the engine is stopped).
- **hueysight.rs** (goal 3): the mesh, hit boxes and reticle shader are already the cockpit model's
  (`ngc_models_air::hueysight`, which ngc-air may not depend on); ngc-air gets the numbers the helicopter layer works:
  `Sight` (`toggle` / `lamp_toggle` / `brighter` / `update(dt, frame) -> SightPose { arm_z, lamp_sw_x, lamp,
  to_local }`) and `sight_frame(eye)` (bore, right, up, the mount's root position). Everything but `uToLocal` is
  bit-identical; `uToLocal` comes from the test's frame matrices, built from Euler angles (sin / cos), at 2.7e-14.

### How hueygame.json is made (tools/golden/air/hueygame.mjs, _support/hueymain.mjs)
- main.js is not loaded: `_support/hueymain.mjs` reads its text and cuts ten segments between anchor strings, each
  of which must be found exactly once (else the export throws); the end anchor is the first match after the start.
  The segments' line ranges and hashes go into the golden (`segments`). At this commit of game/js:
  S1 doSwitch + toggleEngine 1363-1387 (`function doSwitch(id) {` .. `// enemy fire / rams: break a part`);
  S2 hurtHeli 1395-1404 (`function hurtHeli(` .. `function callLogistics() {`);
  S3 killPlayerZ, serviceAt, service, `_rk`, COMPASS, bearing, advise 1417-1463 (`function killPlayerZ(why) {` ..
  `// ---...--- the Huey's moving parts`); S4 `_hl`, heliLook, `_hp`, heliPanel, hueyLine, hueyHint, hueySound,
  HUEY_CM_KEYS, cmH, `_cmQ`, cmPose, `_parkCtl`, updateHeli 1464-1621 (.. `// ===...=== FOUNDATION: the crafts`), with
  the rotor-wash block 1583-1593 (`  // rotor downwash: dust` .. `  if (!piloted) return;`, the anchors fx/ uses)
  replaced by one call `__wash(P, dt)`; S5 yawOfQ + `_yawF` 1634-1635 (`const yawOfQ = q =>` .. `// --- the UH-1H:`);
  S6 heliC 1637-1684 (`const heliC = crafts.register({` .. `// COMMANDER: what both jets get`); S7 refuelAtBase
  2151-2155 (.. `// ===...=== THRUST`); S8 pickSwitch 230-236 (.. `const _ndc0`); S9 operateSwitch 238-240
  (.. `addEventListener('mousedown'`); S10 resetZarch 1319-1327 (.. `// Emergency landing: set down`).
- The segments are compiled into one `new Function` of their free variables (70 of them: H, HI, SY, D, G, Z, T, kd,
  CTL, drop, helm, heliAI, airlift, war, groundY, waterAt, fx, rnd, lerp, sfx, say, feed, voices, holeOf, enterCave,
  autoNext, onUnitLost, cancelRescue, updateRescue, callLogistics, addScore, PADS, ISLANDS, KIND_NAME, cockpit,
  document, zCam, crafts, createDispenser, spawnSpot, params, performance, RWR, ...); main.js's `let cockpitCam,
  chaseCam, bigMap` are locals of that function with accessors. The real modules: hueyfm.js (instrumented for `slip` /
  `wasDown`), heli.js (instrumented for the input's closure), damage.js, cm.js `createDispenser` (its cartridges read
  back from `CM.flares` / `CM.chaff`), hueysight.js `buildHueySight` (on the canvas stub). Everything else is a
  recording stub: pure functions of position for the ground (a slope), the sea (x < -200), the carrier's deck (a
  moving surface at x 300..400) and a cave's hole (the Rust test has the same), facts for the rest (G.craft / state /
  mode / over / bench / benchAI, T.alive, the cockpit shown, the sounds present, the camera, performance.now, the
  sling, the spawn spot, the battleship, the dropship / helm / crew-AI answers ...), and a tape of every effect.
  `performance` is replaced globally too (cm.js stamps `lastT` with it). Math.random is mulberry32 per flight; the
  draws of each call are recorded (damage.js's hit and main.js's `rnd` for the brass share the stream).
- Flights: from the pad (roll-on, lift-off, the advisor with each of its answers, a friendly pad: refuel, unload
  with the score, repair, rearm, the M130 reload, the stores empty); every switch from cold and dark, the quick start,
  the fire and the bottle, every toggleEngine branch, refuelAtBase; the weapons on a HOTAS (door gun by the game's
  fire and the trigger, brass on and off, rockets to empty with the sight swung down, bombs to empty, flares and chaff
  to empty, the hat, the switch and view buttons, the starter button, the crew's AI with you aboard); enemy fire
  (random parts, every message, the bench, another craft); ditched, crashed (game over), a hard landing, a tail
  strike, a rotor strike, lost while parked; parked (serviced quietly, the crew's AI flying her home and down, the
  dropship's update, stowed); the deck (and the carrier sinking); the dropship and the helm; a cave's hole; fuel out
  (FUEL EXHAUSTED every frame, the flame-out); a hot start (the overtemp); the craft entry (present, frame, enter from
  foot / command / swap, every canExit refusal, exitSpots, exit on the ground and in the air with the big map, bounds,
  pl, hurt, silence); the switch routes; a cockpit with no sight; a sling load with troops aboard.
- Mutations caught (each in a separate run): the door gun's 0.14 s, the 20 %/s fill, the crew timer 2.4 s, the
  facing threshold 0.15, a canExit message.
- **Departure, the craft host's shape:** `enter(seat, 'command')` writes `Z.pos` / `Z.vel` at once in the JS; the Rust
  `Craft::enter` has no avatar, so the write is kept (`HueyZ::pending_avatar`) and made by `Craft::avatar` (the host
  calls it after every frame) and at the start of the next `update_heli`. The test calls `avatar` after `enter`.
- JS facts noted, ported as they are: FUEL EXHAUSTED is said every frame while the tank is empty in the air;
  a running engine burns fuel while it is serviced, so `refuelling` never ends and FUELLED AND ARMED is never said while
  the engine runs (the deck flight); `sfx.hit?.() ?? sfx.boom(0.3)` plays the boom only without a hit cue (audio.js's
  cue answers true even when it does not play); `operateSwitch` with the armour's crew stations calls
  `crafts.active.click` without checking it exists (the exporter's armour has one); the parked branch merges the crew
  AI's answer with `Object.assign(ctl, null)` when the AI answers nothing (no change).

### What the program runs each frame to fly the UH-1H as the game does
- **Build once:** `HueyGame::new(HeliDamage::new(rnd), sight)` (`rnd`: the game's Math.random stream, shared with the
  world's `random()`; `sight`: the hi-fi cockpit has the XM60), register it in the craft host
  (`CraftHost::register(Box::new(game))`; it is a `Craft<W>` for any `W: HueyWorld`), then `reset_zarch(w, true, None,
  &mut host.z)` (the deck / home pad, hot at flight idle; `?cold` through `param_cold`), `host.set_active("heli", 0)`.
- **Fill each frame** (the world's `input()`): `HueyInput { keys: heli::Keys from the held keys, home: Home, page_up:
  PageUp, page_down: PageDown, key_g: G, key_b: B, helm_up: Space | ShiftLeft, helm_down: ControlLeft | Z, hotas: the
  stick / throttle / pedals / buttons as `HotasState` (None or `{}` when nothing is plugged in), hw: hwOn() (XR motion
  input or not keyboard-only), fire: the game input's fire }`.
- **Keys and clicks between frames:** H `hi.toggle_sas(say)`; I `toggle_engine(w)`; O `do_switch(w, "fire")`; L
  `w.call_logistics()`; backtick `do_switch(w, "sight")`; a cockpit click: `pick_switch(switch_cockpit(..), shown,
  nearest hit)` then `operate_switch(w, id, operate_switch_route(..))` (the program makes the call for every route but
  Heli); enemy fire: `hurt_heli(w, amount, why, part)` (or the host's `hurt`).
- **Every frame, craft.js order:** `host.update(w, dt)` (the Huey's `update` when flown = `update_heli(w, dt, true,
  &mut host.z)`, its `idle` when parked = `update_heli(w, dt, false, ..)`; inside, in main.js's order: the advisor,
  the crew timer after a loss, the input layer, the dropship and the helm, the HOTAS switch buttons, the engine
  controls, the crew's AI, the flight model's step with `extra_mass` and the sling's force, the systems, the
  overtemp / flame-out / mast bumping, the fuel, the avatar and the door gun's aim, the rescue, the sound, servicing
  or the loss checks, `w.rotor_wash` (ngc_fx::rotor_wash with `Z.washT`), the weapons, the M130, the cave's hole).
- **Read back after it:** the exterior model `heli_look()` (rotor speed, disc tilt tx / ty, coning, collective,
  pedal, rockets, light, gun aim, firing, tail lost, rotor health, run, N1); the cockpit `heli_panel(hover)` (mapping
  below) plus `cockpit_press(id)` events and the sight's state; the HUD `huey_line(ias, hdg, agl, sas, source)` with
  `ias = hypot(z.vel.x, z.vel.z) * 1.944`, `hdg = (h.heading() * 180 / PI + 360) % 360`, `agl` (the hole's rim when over
  one), `sas` / `source` from `z.ctl`; the hint `huey_hint()`; the sound `Sfx::Huey(HueySound)` the world got; the
  pose `h.pos`, `h.q`; the camera eye from `h` and the head; `g.fuel` / `g.rockets` / `g.bombs` / `cm` counts.
- **heliPanel -> ngc_models_air::hueycockpit::PanelState** (the program can stop feeding the instruments by hand):
  ias, alt, vsi, pitch, roll, hdg, slip, turn, agl, nr, n2, n1, torque, egt, eng_oil_p, eng_oil_t, xmsn_oil_p,
  xmsn_oil_t, fuel_lb, volts, amps, ac, throttle, master_caution, rpm_warn, fire, hover, avionics: the same names;
  `cautions`: `p.cautions` as Strings; `sw`: `Switches { bat, main_gen: sw.generator, inv, engine, gov:
  sw.gov.as_str().into(), hyd, trim, light, sas, lowrpm, starter }`; `ctl`: `Controls { cx: ctl.0 (H.c.lat), cy:
  ctl.1 (H.c.lon), pedal: ctl.2, coll: ctl.3 }`; `cm`: `Dispenser { flare: cm.flare as u32, chaff: cm.chaff as u32,
  queued: cm.queue.len() as u32 }` from `HueyGame::cm`; `rwr`: the war's APR-39 lamps (not this layer's). heliPanel's
  `landed`, `fuel_pct`, `hyd_psi`, `vrs`, `stall` have no PanelState field: hueycockpit.js never reads
  them (checked: no `S.landed`, `S.fuelPct`, `S.hydPsi`, `S.vrs`, `S.stall` in it). The sight: copy `game.sight`'s `deployed`, `lamp`, `bril` into
  the cockpit model's `sight.state` before `HueyCockpit::update` (the model animates `k` itself), and `press(id)` on
  `cockpit_press`.
- **Of the six differences listed under "heli.js" above**, the app has since moved to `HeliInput` (1 the integrators'
  start, 5 the clamp: gone already). With `HueyGame` the rest go: 2 the force trim (`sy.trim`, the FORCE TRIM switch and
  HOTAS button 7), 3 the buttons (fire, rockets, bombs, the starter, STAB ASSIST / FORCE TRIM / LANDING LIGHT / VIEW,
  the winch to the world's `airlift_update` through `ctl.winch`), 4 the hydraulics (`read` and the flight model get
  `D.mods()`), 6 R (the winch, main.js has no reset key). What stays with the program: building `HueyInput` from Bevy's
  keys and gilrs, the world (`HueyWorld`), and its own Backspace reset, which main.js does not have.

### The UH-1H's game layer: left out, and why; requests
- Left to the world (`HueyWorld`), each is main.js code outside the brief's list or another domain's: the rescue and
  logistics (`updateRescue`, `callLogistics`, `cancelRescue`: drop.js's para-drop and the crate), `heliHome` (the
  commander's crew AI, heliai.js), `stowHeli` / `unstowHeli` / `spotHeli` (the deck), `autoNext`, `onUnitLost`,
  `enterCave` (the 2D cave and its helicopter, `crashThrust` and the cave's `axial` flight), the dropship and the
  helm, the airlift, the rotor wash (ngc_fx), the M130 squib's sound (the program plays it on `drop_cm`), `hurtPlayer`
  (one line: `voices.event('hurt')` then `hurtHeli` / the active craft's hurt), the HUD's Huey branch (`setText`).
- `hurtHeli` with a part damage.js does not know: the JS writes NaN into `D.hp[part]`; ngc-ground's `HeliDamage::hit`
  panics. Nothing in the game passes one.
- No JS defect found in these functions. The JS facts worth knowing are listed under "How hueygame.json is made".
- Requests: none for ngc-core; one dependency added to ngc-air's own manifest (ngc-ground, already a workspace member,
  for damage.js) and nothing in `native/Cargo.toml`.

## Notes for the next agent

- **How a stepped model is tested here** (copy it for the next model): an exporter wraps the sim's `step`, records
  the complete state before and after sampled frame steps (and every frame with an event) plus the controls and a
  description of the ground the Rust test can rebuild exactly; closure state the JS hides is read through
  `tools/golden/air/_support/instrument.mjs` (a Node load hook that appends an accessor before the factory's
  `return`). The Rust test restores the state, steps once, compares every number at 1e-9 and every flag / event exactly.
  Benches are ported with their own pilots and print the same numbers as Node (compare the two outputs by eye).
- The JS models' `x ** 2` are written `x * x` (fdlibm's pow returns `x * x` for y = 2, so the bits are the same);
  other powers go through `jsmath::pow`.
- Each JS file has its own `clamp`: hueyfm.js / rb.js / rotor.js write `v < a ? a : v > b ? b : v` (NaN passes),
  airframe.js / fd.js / tomcatsys.js `Math.min(b, Math.max(a, v))` (NaN propagates). Use the one the file defines.
- Undefined-until-written JS fields (`H.n2p ?? H.n2`, `A.aRef === undefined`, `e.thrF`...) are `Option`s; `x || 0` is
  `or0`, a JS truth test on a number is `truthy` (0, -0 and NaN are false).
- Read for scratch aliasing: mv22fm.js's `surface()` returns early without writing the closure's `_f`, and the caller
  then reads `_f[2]` (the download read-out): the port threads that scratch through (`Mv22::surface(fs, ...)`).
- The free-run fingerprint (jetfingerprint) cannot be bit-identical over thousands of frames while sin / cos / pow come
  from libm rather than V8 (see findings/native.md); one scenario (`crash`) is, and is pinned.

## Seventh pass: the rotary host

(ngc/native-air7, from ngc/native c37f5bf5, brief native-briefs/air7.md. Appended at the end of the file so that it
merges cleanly with ngc/native-air6, which works in this crate at the same time.)

### State (rewritten at every commit)
- Done and committed: rotary.js (`R.make`, `R.update`, `R.tick`, `R.reset`, `chooseLZ`) + ch46unit.js / mv22unit.js +
  waspunit.js + embark.js (src/rotary/host.rs, unit.rs, waspunit.rs, embark.rs; golden air/rotaryhost.json, test
  tests/rotaryhost_golden.rs + tests/rothost/: 56 make, 2,380 update, 152 tick records); ch46troops.js (src/rotary/
  troops.rs; golden air/ch46troops.json, test tests/ch46troops_golden.rs: 584 calls). mv22.rs: the belly-height ground
  query made conditional, as the JS's ternary. All at 2000b436 and the findings commit after it.
- Checked at the last commit: `cargo test -p ngc-air` all 56 binaries green; clippy (ngc-air, ngc-war, --all-targets)
  and `cargo fmt --all --check` clean; `node tools/golden/all.mjs air/`: 35 / 35 exporters deterministic.
- In progress: nothing uncommitted.
- Next, in order: ch46craft.js (the craftjet.rs pattern; its troops are `troops::Ch46Troops`, its crew home flight
  transportai + ch46ai, its door gunners as host.rs's); the CH-46 rotor near-miss record if ngc/native-air6 has not
  taken it.
- Do not trip over: rotaryhost.mjs takes ~2 min a run (three headless wars), its golden is 7.3 MB; the tape and the
  squad wrapper live in tools/golden/air/_support/rottape.mjs (import it before any game module).

| JS module | lines | Rust | golden records | values | bit-identical | worst rel err | bench checks | status |
|---|---|---|---|---|---|---|---|---|
| game/js/units/air/rotary/rotary.js (all but meshes, sound voices) | 365 | src/rotary/host.rs | 56 make, 2,380 update, 152 tick from 3 headless wars | 624,609 (+ 381,466 arguments to other domains) | 99.723 % (args 99.998 %) | 1.9e-10 | (no node bench of its own) | **done** |
| game/js/units/air/rotary/ch46unit.js + mv22unit.js (all but the models' animation) | 75 + 77 | src/rotary/unit.rs | (in rotaryhost.json) | | | | | **done** |
| game/js/units/air/rotary/waspunit.js | 52 | src/rotary/waspunit.rs | (in rotaryhost.json) | | | | | **done** |
| game/js/units/air/rotary/embark.js (all but the crew's group) | 102 | src/rotary/embark.rs | (in rotaryhost.json: boarding on the ALBATROSS / KRAKEN and the pads) | | | | embarkbench: not ported (its checks are on the figures and the deck crew: people / naval) | **done** |
| game/js/units/air/rotary/ch46troops.js (all but the seats' figure placement) | 86 | src/rotary/troops.rs | 584 recorded calls in 2 scripts (board 9 incl. 6 refusals, dismount 6, update 562, lost 2, reset 2) | 7,161 (+ 7,269 arguments) | 100 % | 0 | (ch46playbench section 7 needs the figures: not ported) | **done** |

### Seventh pass: notes
- **How the host talks to the rest** (`ngc_air::rotary::host`): `Rotary` keeps this module's state of each unit
  (`RotUnit`: lz, door guns, crash, the AI CH-46's component damage, the WASP's ambush, and `u.rot`: `Craft::Transport`
  (`TransportUnit`: the flight model, the hands, the mission AI, the ramp, the loading) or `Craft::Wasp`); the war's own
  record comes in as `UnitRec` (the fields of ngc-war's `Unit`); everything else is `RotWorld` (all `&self`: the flight
  models' ground callbacks read it while the mission AI's hooks call into it, so an implementation keeps its state in
  cells). Every die comes from the `d` each call is given; a `RotWorld` call that draws dice in the JS takes `d` too.
- **The golden** (tools/golden/air/rotaryhost.mjs): three SIM MODE wars (seed 1 with the ground war, 900 s, with
  probes: a CH-46 hit in transit, its engine, its fall; an Osprey's engine and fall; a WASP hurt and falling; a live
  player for the WASPs to hunt for 35 s; seed 3 with `R.ground` taken off, 700 s: the troops hold the pads as rotary.js's
  own squads; seed 5 at a 0.05 s frame, 300 s: two pilot steps a frame). Every R.make, every R.tick that changes the
  crews or squads, and R.update calls kept by rule (each unit's first three, every 240th, phase changes, hits, crashes,
  every feed / blast / landing / squad deploy / boarding, a few of each round fired, the casevac's loading). Each record:
  the state before (the unit: the war's record, rotary.js's fields, the sim with rb.js's closure, the pilot, the AI,
  the loading and the deck crew's members, the model's place; the world: the units as rotary.js reads them, the islands,
  the carriers, the player, ghosts and raided structures the unit holds), every die, the TAPE (each call into another
  domain, outermost only, with its arguments, answer and the dice drawn inside it), the state after. Negative zeros
  of the loaded states travel as the string "-0".
- **Calls on the tape** (what `RotWorld` must answer, by name): the ground `g` (groundY), `w` (env.water), `sv`
  (surfVel), `da` (deckAt), `iw` (isWater), `structs`, `smoke`; the war `shoot`, `feed`, `boom`, `blast` (the units
  after it), `hear`, `score`, `pick` (pickExpansion), `rwr`; the ground war `hotLZ`, `landing`, `cv` (casevac.js's
  unload hook), `addUnit` (a squad made here); the models `model` (the build's dice); the people `squad` and every
  `q.*` call (squad.js is the people agent's: `squad_*` by handle); the deck crew `crew.new`, `crew.update` (naval).
  The test's `TapeWorld` answers them in order and checks every argument the port passes (378,488 values, 99.997 %
  bit-identical): the order of every query the flight models make is now proven too. Both exporters are
  deterministic (all.mjs: rotaryhost 242 s for the two runs, ch46troops 8 s).
- **Port fixes found by the tape** (call order only; no number changed): mv22.rs asked the ground under the belly every
  substep where the JS asks it only with the gear up (`S.agl = body.gearDown ? body.agl : ...groundY...`); fixed.
- **JS facts carried** (ported as they are): the WASP model's sensor head moves in saccades on a timer that draws on
  the war's dice (waspmodel.js `animate`; the build's `animate({})` draws the first three); the timer is in
  `WaspUnit::sacc`, the head's angles are the renderer's. `startCrash`'s `S.mods = { liftA: 0.2 }` on a catastrophic
  hit does nothing to an Osprey (mv22fm.js reads no `liftA`): her mods become an empty set. The door gunners read
  their target's live place, and a target the war has removed keeps its last record (ngc-war's ghosts: `unit_view`).
  A unit's mission cmd object (transportai's `AI.cmd`) carries `tilt` / `nac` / `gear` / `agl` / `fold` written by the
  hands (JS-only fields, read by nothing). rotary.js's `onParked` / the MV-22's fold, the casevac's wrapper on the
  unload hook (taking effect from the call after the landing), and rb.js's ground queries keep the JS's order.
- Not reproduced in the golden: `R.blocked` (the player's Sea Knight on a spot: main.js only), `R.reset`, a WASP
  targeting an island (its position fields are undefined in the JS: NaN here), the sound list (`rotor_sound`: SIM
  MODE has no audio; the `_hadTgt` it writes is ported, not compared), the CH-46's `engines = false` (never set).
- Left for the renderer, with what it is given: the models' animation (`TransportUnit::pose` + the sim: rotor rpm,
  flapping, collective, ramp `ramp`, gun aim `gun_aim` / `gun_firing`, the MV-22's `fold`; `WaspUnit::pose`, `target`,
  `firing`), `Fx` (trails, sparks, spray, explosions, blips), `Voice` (rotorsound.js), the deck crew's group and the
  squads' figures.
- **What the war's hooks call** (ngc-war `UpdateHooks`; the program holds one `ngc_air::rotary::host::Rotary` and a
  `RotWorld` over the war, the naval decks, the ground war, the people's squads and the deck crews):
  - `make_air(w, d, ty, side, p, target, reinforce)`: give the unit an id as for `War::make_air_own`, call
    `rotary.make(&world, d, id, ty, side, p, Extra { target, reinforce })`; `Some(rec)`: push a war `Unit` made from
    `rec` (id, ty, kind, side, p, v, yaw, hp, hp_max, r, cd, ph, state, landed, target, reinforce; `rot: true`) after
    war.js's hpMod (`tech_mod(side, "hp.<ty>")` on hp and hp_max); `None` ('escort'): `War::make_air_own`. A gunship's
    `phase` (u.id), `home`, `raid`, `target` are set by the war's spawnGunship after, as in the JS.
  - `rot_update(w, id, dt, pl, peace, d)`: copy the unit into a `UnitRec` (id, ty, kind, side, p, v, yaw, hp, hp_max, r,
    cd, ph, state, landed, dead, dying, gone, stowed, target, raid, home, reinforce, phase, retarget, cap_time), call
    `rotary.update(&world, d, &mut rec, dt, &PlayerView { alive, in_cave, pos, vel }, peace)` with `pl`'s fields, write
    the same fields back. 'squad' units made here (no ground war) go through the same call.
  - `rot_tick(w, dt, d)`: `rotary.tick(&world, d, dt)`.
  - The world over the war: `ground_y` = max(terrain_h, 0, deck_y(x, z, 0)); `water` = is_water && deck_y < -1e8;
    `surf_vel` / `deck_at` = the naval decks' (W.surfVel, W.deckAt on W.carrier / W.enemyCarrier); `units` from
    `War::units` (`rot_s`: a rotary unit with a flight model, i.e. kind ch46 / mv22 / wasp), `unit_view` =
    `War::unit_or_ghost`; `carrier(side)`: p, v, yaw, yaw rate, att, sinking, sky.up; `island` / `hq` / `structs` /
    `struct_view` from `War::islands`; `pick_expansion` = `War::pick_expansion`; `shoot` = `War::shoot("b", ...)`;
    `blast` = the war's blast (with the ground war's); `feed`, `boom_at`, `hear`, `add_score` the war's; `hot_lz`,
    `landing`, `casevac_unload` the ground war's (GW.hotLZ with `host::choose_lz`, GW.landing, casevac.js's unload
    wrapper); `model` the dice the CH-46 / MV-22 model builds draw; `squad_*` the people's squads; `crew_*` ngc-naval's
    deck crew. The ground war's own reads of a transport (`u.rot.deployed`, `u.rot.AI.phase`, `u.lz`, set `u.lz`) are
    `rotary.unit_mut(id)`: `Craft::Transport(t)` -> `t.deployed`, `t.ai.phase`, `RotUnit::lz`.
- **ch46troops.js** (`troops::Ch46Troops`, world `TroopsWorld`: the ground, the ground war's hand-over
  `on_deployed`, the `Squads`): the flight host passes `TroopsCtx` (P.S.landed, contacts, P.ramp, P.rampCmd, the body's
  position, the model's pose, `&mut P.marines`). Golden (tools/golden/air/ch46troops.mjs): the real module on the real
  CH-46 model and squads (figures.js under the stub document), the flight host a stand-in, the aircraft on a heaving,
  turning deck, the ground war's squad moved by the script between frames. New squad calls it needs: `squad_count`
  (figures by state), `squad_keep_aboard` (the dead of cabin hits stay aboard), `squad_seat` (the seated figures:
  figures.js builds a full Marine on first use, so the seats draw dice: on the tape as `q.seat`).
- Mutations (each a constant changed in the port, the golden run): caught: the downwash's 2.5 rotor radii, the WASP's
  aim error per metre 0.0006, the troop handler's 2.5 s call. Not caught: chooseLZ's flatness weight 4 (the pads in
  the wars are flat: `flat` is 0), embark's 1.5 s before the stick moves (the ramp takes 2.4 s to come down, so it
  never binds), the door gunners' 150 m (no target sits between 150 and 151 m). With the door-gun probe (a WASP put
  90 m beside a Sea Knight on its way in, 5 m below) also caught: the gunners' spread 1/5000 per m, the 0.14 s
  between rounds, the 8 m height window.
