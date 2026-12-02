# Findings: ngc/native-sim (the war as one host: crate `ngc-sim`; the war's tenth pass), ngc/native-sim2 and ngc/native-sim3

Briefs: `docs/ngc1980/native-briefs/sim.md` (milestones 1 to 4, branch ngc/native-sim) and `sim2.md` (the second
job, branch ngc/native-sim2) and `sim3.md` (the third, branch ngc/native-sim3), after `common.md`. What changes in `ngc-war` is also written in `findings/native-war.md`.

### State (rewritten at every commit)
- **The test hook (goal 2, d402a6dd): `ThreadOptions::fail_at_step: Option<u64>`** (the war panics as it begins step
  n, 1 the first, the warp counted; message `thread::FAIL_AT_STEP_MESSAGE` + " n"); `WarThread::failure() ->
  Option<Failure>` (`Failure { message, location, step, time, in_call }`); calls after a failure answered None.
- sim5 (ngc/native-sim5 from ngc/native 836d3486; merged ngc/native 5d199704 and db7cff1b). Faults F1-F6, all the
  port's, all cured as parity fixes: F1-F3 8309d042, F4 ships' guns bf92790c, F5 ships' dimensions d2105451, F6 a
  carry by a gone carrier 9035f6b4. Goal 3 (bf92790c), goal 4 code (bf92790c, 2b5d2ab0), goal 5 data (6ef3295a), the
  modes' requests R1-R4, R6, R7 and the third pass's Unit::r, Ship::tower (d2105451; R2 proved with the modes' match).
- The soak after F5: 80 wars (40 seeds x both scales, 30 min) one panic (F6, cured: its seed reruns clean); 20 on the
  native ground, none. Tables in "The soak (sim5, goal 1)".
- The wars to their end (5 seeds x both scales): Source all lost (30-65 min), Real 4 lost (60-133 min), 1 at 240 min.
- Next: nothing of the brief open but what "What was not verified (sim5)" lists.
- Scratch: the scratchpad's sim5/ (jsguns.mjs, grep.js, state.js; soak logs soak*.md).

## The public API of `ngc-sim` (for a program's author)

Everything is documented in the crate (`cargo doc -p ngc-sim`); this is the list.

- `Sim::new(&SimOptions) -> Sim`: a war as headless.mjs builds it. `SimOptions { seed, tech: TechStart::{All,
  Default}, blue_doctrine, red_doctrine, red_copy, task_force_cpu, sea_state, grid, ear, bake_rows, headless,
  strike_wing, telemetry }`; `Default` = SIM MODE (seed 4, BALANCED vs DEFAULT, tech all, sea 4, the far ear, 3 rows a
  step, headless, the strike wing and the telemetry on). A program with the player: `headless: false`,
  `strike_wing: false` (he flies the Hornet), `telemetry: false`, `task_force_cpu` as the game mode wants.
  `bake_ground()` bakes the zone's table once to share between wars (`grid`).
- `Sim::step(dt, &Player)`: `W.tickSea`, `W.update`, the TASK FORCE commander's `C.update` (the strike wing's update,
  then its think), the telemetry's sample; a no-op once `over()`. `Sim::peace` (pub field): `W.peace`.
  `Sim::set_ear(p)`: the listener (the camera): the ground war's near effects draw dice by it, so it is part of the
  war's state; in a program's war the ALBATROSS's deck crew walk within 450 m of it.
- `Player` (craft.js `PL`: `kind`, `craft`, `alive`, `landed`, `in_cave`, `pos`, `vel`, `hit_r`, `sight`, `sources`,
  `detect`, `cap_time`, and `fired: Vec<PlayerShot>`, `deck: PlayerDeck`); `Player::none()` (headless.mjs's PL),
  `Player::flying(kind, craft, pos, vel)` (DEFAULT_PL). `PlayerShot::{Bullet, Rocket, Bomb, JetGun, Missile { target },
  Flare, Chaff}`; `PlayerDeck { on_deck: Vec<DeckPresence::{SeaKnight, Huey, ParkedJet}>, jets: Vec<PlayerJet>,
  needs_lane }`.
- The player's give-back and calls: `events().hurt` (main.js `hurtPlayer`), `threats() -> Threats { missiles, sams,
  trackers: Vec<Tracker>, hunters, rwr, rwr_threats }`; `deck_y`, `ship_at`, `surf_vel`, `deck_at`; `hit_test`,
  `damage`, `blast` (a vehicle's gunnery, between steps); `order(Order::{SendDrone, OrderAa, SendEscort,
  UpgradeCarrier, OrderCarrier})`; `vision_sources(&Player)`; `set_owner(isl, side, how)`.
- The war at large: `time()`, `steps()`, `over() -> Option<(result, why)>`, `dice_drawn()`, `store(side)`,
  `sea_y(x, z)`, `terrain_h(x, z)`, `log() -> &WarLog` (feed, owners, made, landings, orders), `commander()`,
  `strike_wing()`, `fleet()`, `telemetry()`, `telemetry_record(reason)` (`T.finish`).
- Views (src/view.rs; places `[f64; 3]`, quaternions `[x, y, z, w]`):
  `units() / unit(id) -> UnitView` (id, ty, kind, side, `UnitClass`, `UnitState` {Alive, Landed, OnDeck, Stowed,
  Dying, Dead}, pos, vel, att, yaw, hp, target); `ships() -> ShipView` (pose with heave, pitch, roll, speed, yaw rate,
  sinking, dims, guns with `GunAim`, turrets, sky, `albatross`: lifts, JBD, radar, tug, deck crew poses);
  `rotary() -> RotaryView` (airframe, rotor rad/s, MV-22 nacelle and fold, ramp, crashing, squad, door gun);
  `aircraft() -> AirView` (kind, name, gear, hook, canopy, six surfaces, two engines' spool and burner, on ground /
  catapult / tow / wire, ejected, drone; the strike wing's Hornets are kind `strike`); `islands() -> IslandView` (owner,
  cap, pad, structures with look and `GunAim`); `rounds() -> RoundView` (with `id`), `sams()`, `ground_rounds()`;
  `marines() -> MarineView` (`&MarBody`, `&MarAi`, `&RichView`); `machines() -> MachineView`
  (`MachineParts::{Strider, Hover, Mbt}`); `squads().iter() -> SquadView` (figures: place, yaw, pose, scale,
  visible); `deck_crews() -> DeckCrewView` (round a transport: the spot's frame, jerseys, poses); `events() -> Events {
  war: &[WarFx] (Shot / Impact carry the round's id), ground: &[SbEvent] (read with the `GroundEvent` trait), lost:
  &[UnitLost], hurt: &[PlayerHurt], feed: &[FeedLine] }`; `feed()`.
- The records behind them (read-only): `war()`, `navy()`, `rotary_module()`, `air_war()`, `ground_war()`,
  `deck_ops()`, `squad_pool()`.
- `check::{runaways, sanity, census, digest}`: headless.mjs's checks and simbench's determinism digest.

## API changes since milestone 1

All additive (a program written against milestone 1 still builds, unless it built `SimOptions` or `Player` with a
struct literal and no `..Default::default()`):
- `SimOptions::{headless, strike_wing, telemetry}` (defaults: SIM MODE's, true).
- `Sim::{strike_wing, fleet, telemetry, telemetry_record}`; `ShipView::albatross`; `RoundView::id`.
- `WarFx::Shot { id, .. }`, `WarFx::Impact { id, .. }` (the round's `Proj::id`): a match on these with all fields named
  needs the new one.
- `Player::none()` now carries headless.mjs's `hit_r: Some(2.6)`, `detect: Some(1.0)` (no change in the war:
  digest equal).
- Milestone 3: `Player::{fired, deck}` (a literal needs them: start from `Player::none()` or `Player::flying`);
  `PlayerShot`, `PlayerDeck`, `DeckPresence`, `PlayerJet`, `Threats`, `Tracker`, `Order`; `Sim::{threats, deck_y,
  ship_at, surf_vel, deck_at, hit_test, damage, blast, order, vision_sources, set_owner}`. `Events::war` now starts
  with the player's own shots of the step (fired before `W.update`).
- Milestone 4: `Sim::{profile, laps, hook_laps}` (the step's phases and the hooks' times, ms).
- sim2 goal 1: `SimOptions::world_ahead` (None by default), `WORLD_AHEAD`, `Sim::zone()` (the war's ground, read-only).
- sim2, the program's requests: `AirView::sweep` (the F-14A's wing sweep in degrees, 0 without swing wings); a
  step once the war is over empties the step's records (`events()`, `feed()` empty after it).
- sim3 goal 1: modules `thread` and `snap` (the war on its own thread; see "The war on a thread of its own").
- sim3 goal 2: `RotaryView::{tpp, coll, cone, n1, landing_light, th75, gear, flap, controls, fan, vanes, aim, alert,
  legs}` and `RotaryView::defaults` (a struct literal of `RotaryView` needs them); `snap::Rotary` likewise.
- sim3 goal 3: `Sim::{land_troops, troops_lost, set_player_sea_knight}`, `TroopCraft`, `TroopFig`, `TroopLanding`,
  `TroopsLanded`, `WarThread::{land_troops, troops_lost, set_player_sea_knight}`.
- sim4 goal 2: `snap::Soldier` gained `source: ngc_infantry::richmarine::PoseSource` (it was empty and
  `#[non_exhaustive]`: nothing could build it); `snap::Marine::{at, seed, rich_on, laws, thr, cas, crawl, fired_t}`;
  `snap::Snapshot::ear`; `snap::POSE_R` (a struct literal of `snap::Marine` or `Snapshot` needs the new fields:
  only `Snapshot::take` builds them).
- sim4 goal 4: `Snapshot::ground_hits`; `snap::Marine::{order, volume}` (`ngc_infantry::marine::HitVolume`),
  `snap::Machine::{shape, order}` (`ngc_war::groundwar::groundsim::HitShape`).
- sim3 goal 4: `Sim::{add_external, move_external, remove_external, ground_hits, hit_ground_unit, foot_round_hit}`,
  `External`, `Foot`, `Player::on_foot`, module `onfoot` (`war_dmg`); `WarThread::{add_external, move_external,
  remove_external, ground_hits, hit_ground_unit, foot_round_hit}`.
- sim2 goal 3: `Sim::{deck_spot, deck_cancel, deck_status, deck_jet, set_deck_jet, deck_news}`, `DeckJetView`, `PlayerDeckNews`. `Sim::{research, set_sea, set_sea_drift, set_visibility, visibility}`, `Fog`, `Visibility`.

## Changes in the other crates (each listed; none changes a golden)

- ngc-war: `War::fx: Vec<WarFx>` (milestone 1); `Proj::id` and `War::shots` (a round's identity, given at `shoot`;
  the telemetry's `b._simSeen`); `War::drop_bomb`, `fire_jet_gun`, `fire_missile` (war.js `W.dropBomb`,
  `W.fireJetGun`, `W.fireMissile`); `awwar::deck_launch_new` (`AW.deckLaunch` for a jet the war does not hold yet:
  into the hangar, `AW.pending`, and the deck's queue) and `awwar::join` (a jet spawned in the air). Milestone 3:
  `War::fire_bullet`, `fire_rocket` (`W.fireBullet`, `W.fireRocket`); `AwHooks::deck_recovery` (default false) and
  `AwWar`'s `deck_recovery` forwarding to it (`W.deckHooks?.recovery?.()`, which the port had left at false);
  `DefUnit::lock_full` public. Milestone 4: none. Test literals of
  `War` / `Proj` gained the fields (tests/common/warstate.rs; ngc-naval tests/common/mod.rs).
- ngc-world (milestone 4; not named in the brief: a speed change with the same results): `Nav::path` caches each
  cell's heuristic for the call and keeps the best open entry's value through the scan (the same comparisons on the
  same numbers; its golden passes).
- ngc-naval: `NavyHost::{parts_dist, crew_avoids, crew_avoid, crew_avoid_soft}` (default methods: SIM MODE's answers)
  and `Navy::sail_ship`'s browser path of war.js `tickParts` (taken only when `NavyHost::headless()` is false: the
  port never took it before, so every golden stands).
- ngc-war (sim4 goal 1): groundwar/marines.rs field care on the war's own rich models (`RichCore`, `CareUnit`; `CareState::units` and `care_unit` take the shared record type): no copy of a model, the same war.
- ngc-war (sim3 goal 3): `RotHooks::blocked` (default false) and `RotWar`'s `RotWorld::blocked` forwarding to it.
- ngc-world (sim2 goal 1): `Net::{is_cell_ready, cells_ready, build_ahead, freeze, is_frozen}` (a private `frozen` flag,
  false unless a host sets it: `ensure` then skips building; SIM MODE never sets it, ngc-world's goldens pass).
- ngc-war (sim2, request 3): `prof` (a span instrument, off by default) and spans in groundsim's step and field care;
  groundwar/marines.rs field care's glue: `cids` (the records by id once a step), the AI intent by a map,
  `unit_into` / `body_into` (the care record written in place): the same values (the battle digests, SIM MODE's
  digests, ngc-war's tests).

## Notes

- **The move (milestone 1).** tests/nativewar.rs's `Native` is `host::Host`, unchanged in what it answers; three
  additions capture the frame for a program and change no result: the feed's lines go to the frame as well as the
  log; the ground war's events are harvested after every call into it (its step clears them first; `seg_hit`,
  `blast`, `hot_lz`, `landing`, `casevac_unload`, `think` add to them between steps); `hurt_player` is recorded
  (SIM MODE's player is not in the war, so none arrive). casevac's feed lines left after a call outside the ground
  war's step are said (the test dropped them; no result reads them). Losses are found by the host: a unit that stood
  after the last step and is now dying, dead or sinking (or was taken out so).
- **The war's effects (`War::fx`, ngc-war).** war.js hands its effects to the renderer and the sound at the places the
  port marked "(the explosion, the boom: the renderer's)": `shoot`, a round's end in `updateProj` (with the wet test the
  port computed and dropped), `blast`, `damage`, a gun mount / an aircraft / a structure / a ship destroyed. They are
  pushed onto `W.fx` (cleared at `W.update`'s start; the strike wing's bombs, dropped after it, are in the same
  step's record); nothing in the war reads it, so no golden can change.
- **Check that the move changed nothing:** the old test (ngc-war tests/nativewar.rs at 6534cbba) and the new
  (`cargo test -p ngc-sim --test headless -- --nocapture`) printed the same summary line for line (seed 4, ten minutes:
  digest 64161846694c929a, 326,979 dice, the same islands changing hands, orders and feed).
- **The strike wing (milestone 2, src/wing.rs).** headless.mjs gives the CPU commander sim/strike.js's wing (with the
  fleet's ledger) when `pilot` is not 'none' and the doctrine flies (`blue.mix.air > 0`); `C.update` calls
  `SW.update(dt)` before its think. A Hornet is one JS object for the wing, the air war and the war; the port keeps the
  wing's `StrikeJet` (with a copy of the pilot), the air war's `AirUnit` (the live pilot) and the war's `Unit` under one
  id, copying the pilot and the flags in before each call into the wing and out after (`sync_in` / `sync_out`). The
  deck's `onAirborne` / `onCancel` (and the air war's `DeckNews::Cancelled` from `AW.update`) reach the wing after the
  air war's own handling. Seed 4: the first strike is ordered at 321 s (a container ship), RAIDER 301 is on cat 1 at
  342 s, off at 348 s, the first bomb falls at 381.5 s (simbench's "first contact" 6.4 min; the JS's comment says the
  first round of seed 4 is the strike bomb at 6.4 min: the same minute, a different target, as the wars are not the
  same value for value). Ten minutes: 4 sorties, 8 bombs, 3 recovered, a container ship sunk.
- **Left out of the wing's wiring:** a strike target that is a structure is named by its place in `I.structs`; the
  one removal of a structure (an SA-2 wreck cleared for a new battery) shifts the ones after it, so a jet aimed at one
  of those would read its neighbour (the JS holds the object). Not reached in the runs here.
- **The telemetry (milestone 2, src/tel.rs).** `T.sample()` after every step on a `WarView` of the war: units by id,
  rounds by `Proj::id`, structures by island, kind and place (structures do not move; see the module's notes for the
  one removal), the units the step took out (`W.gone`) as the JS's `known` Set still holds them; `T.onOwner` from the
  island hook; the decisions are the CPU commander's notes (`what` only: the JS's `extra` fields, the RUNAWAY doctrine
  copy's and the research policies' decisions are not logged: the port's redai and policy leave their logs to the
  caller and the host has none). The jets the wing brings home are `recovered` (not counted lost). Cost: building the
  view every step put the ten-minute war from 0.245 to 0.315 ms a step (milestone 4 looks at it; a program runs
  without it).
- **The ALBATROSS in a program's war (milestone 2).** war.js `tickParts` in the browser: the ship's parts tick with
  the listener's distance (the deck crew walk under 450 m: naval/deckcrew.js on ngc-naval's `DeckCrew`, its own
  generator, no war die) and an `avoid` (the player under a helicopter or a jet coming down: 9 m, scatter; on foot or in
  a vehicle on deck: a body's width, step aside; then `W.deck.crewAvoid`, out of a taxiing jet's way and the cat lane).
  JS defect carried: on the carrier the player's `avoid` is wrapped with the deck's in a new function without `soft`,
  so a Marine on foot there makes the crew scatter (inside 1.05 m) instead of stepping aside. war.js `deckFrame`'s
  `setJBD(W.deck.jbd)` and the two directors placed from `W.deck.directors` (the port's update left them "the deck's
  and the ship's parts") are the host's after the deck's update. None of it draws a die or feeds a result: SIM MODE's
  war is unchanged (digest equal).
- **What the browser's war does that the port's does not (a program's war):** navalfx.js `nfx.ship` (wakes, spray,
  smoke) and the burning ships' `shipDfx.emit` key (`Math.random().toString(36)`, one die per ship on fire) are not
  ported; in the browser they draw `Math.random` from the war's stream, so a program's war and the browser's part ways
  there (neither is comparable value for value anyway).
- **The player (milestone 3, src/player.rs).** The war reads craft.js's `PL` (no attitude: the war never reads one);
  the program adds what main.js and the crafts do around `W.update`: the shots of the frame (`W.fireBullet` 'b' 1.8 s,
  `W.fireRocket` 'rocket' 3 s, `W.dropBomb`, `W.fireJetGun`, `W.fireMissile` with `{ tgt, age 0, spd }`, cm.js's
  `dropFlare` / `dropChaff`), applied after the sea's clock and before `W.update` as main.js's frame runs (sea, the
  player's craft, the war); `war.deckHooks.obstacles` / `.landing` / `.recovery` (main.js 1242-1256) ported with
  main.js's numbers (the Sea Knight 12 m under 14 m up, the Huey 7.5 m under 12 m, a parked jet 4 m at any height,
  the deck's 16 x 64 m box; a jet on approach with hook and gear down inside 3 km and under 400 m). The recovery
  hook needed `AwHooks::deck_recovery` in ngc-war (airwar.js `frame` asks `W.deckHooks?.recovery?.()`; the port's
  air war answered false). Checked: tests/player.rs (a Huey hovering 300 m off IRONHOLD for 40 s, firing at the pad:
  one site tracks him, the RWR reaches launch, 5 hurts arrive; his 400 rounds lead each step's record as side 1
  'b' shots) and the unit test `player_on_the_deck` (each hook's cases, and `DeckOps::landing` set by his approach).
- **What main.js (and the crafts) do with the war that has no call in ngc-sim yet** (each with its JS line):
  - the player's jet in the deck's queue: main.js 1209-1222 `deckSpot(A, env, who)` (`DO.request({ player: true,
    attach: () => A.attachCat(env) })`, `DO.quick`, `DO.bump`), `deckCancel(A)`, `deckStatus(A)`: the deck's `attach`
    for his entry needs his airframe, which is the program's; the host's deck callbacks find no air unit for it and
    answer false. Needs a request call with the attach answered by the program (its airframe's `attachCat`) and his
    entry's tow handed back each frame.
  - the fog: main.js 3110 `war.setVisibility(fog)` (the war's units hidden by the player's fog): not ported
    (`vision_sources` is).
  - the sea: main.js 361 / 1193 `war.setSea(ss)`, `war.setSeaDrift(on)`: ngc-naval's `Navy` is built with a sea
    state; no call to change it in a running war.
  - a heavy drop's vehicle joining the war: drop.js 128 `war.addExternal(u)`.
  - the player's helicopters landing troops: units/air/airlift/airlift.js 345 `war.ground.landing(unit, { squad }, 1,
    I)`, units/air/rotary/ch46craft.js 49 (`war.ground` for the player's Sea Knight), ch46craft.js 92
    `war.rotary.blocked`.
  - the player on foot in the ground war: marine.js 107 / 482 (`war.ground.sim`: the Marine among the war's
    Marines), marine.js 499 (`war.proj`: rounds passing him), marinecare.js 22 (casevac with the player); the voices
    (voice/hooks.js 167-177 `war.ground.onEvents`: the program reads `Events::ground` instead).
  - the SR-71's bases: units/air/basesr71.js 85 `war.defence.addExtra`, craftsr71.js 46 `war.defence.remoteLaunch`.
  - the research page: techui.js 192 `war.research(side, id)`; the map markers: ui/unitmarkers.js 163
    `war.markerExtra`.
  - main.js 2412 / 3240 `war.reset()` (a new game): a new `Sim`.
  - In the browser every `Math.random` of the craft and the effects (jetplay.js 207's muzzle flash die, the flares'
    dice) is the war's stream too: a program's war cannot be the browser's die for die (nor need it be).

## The cost of a frame (milestone 4)

tests/framecost.rs (removed in sim2: replaced by examples/cost.rs, see "The war's cost bench"): a program's war (SIM MODE less the telemetry: both CPU
commanders and the strike wing, the heavier case), ten minutes, every step timed with its phases (`W.update`'s
marks: main.js's perf HUD laps) and the time inside the host's hooks. Other agents were building on the PC: the means
move by ~20 % between runs; the spikes' causes do not.

| run | steps | mean | median | p99 | p99.9 | worst | steps over 2 ms (cause) |
|---|---|---|---|---|---|---|---|
| seed 4, dt 1/60, before | 36,000 | 0.172 ms | 0.106 | 0.630 | 0.825 | 108.5 ms | 6: 4 sea-lane paths 3.0-10.0 ms; 2 world cells 108.5, 13.1 ms |
| seed 4, dt 1/120, before | 72,000 | 0.128 ms | 0.090 | 0.626 | 0.897 | 10.5 ms | 4: sea-lane paths 5.6-10.5 ms |
| seed 4, dt 1/60, after | 36,000 | 0.188 ms | 0.115 | 0.743 | 1.047 | 114.9 ms | 2: world cells 114.9, 14.3 ms |
| seed 4, dt 1/120, after | 72,000 | 0.131 ms | 0.095 | 0.630 | 0.937 | **1.56 ms** | 0 |
| seed 21, dt 1/60, after | 36,000 | 0.196 ms | 0.118 | 0.849 | 1.049 | 124.6 ms | 2: a world cell 124.6; a path 2.65 (1.83 in the path) |
| seed 21, dt 1/120, after | 72,000 | 0.146 ms | 0.100 | 0.752 | 1.094 | 114.7 ms | 2: a world cell 114.7; a path 2.17 |

Where the time goes (seed 4, 1/60): the ground war 60 % (the Marines' AI and bodies, the machines, the battle maps'
bake at 3 rows a step), the air (rotary units and the air war) 25 %, the ships 6 %, the guns and the air defence 6 %,
the commanders, the economy and the deck 1-2 %, the strike wing 0.6 %; the CPU commander's think, a landing, a map's
bake never reached 2 ms (the bake is already spread: 3 rows a step).
- **The sea lanes' A* (cut).** ngc-world `Nav::path` (world.js `createNav`'s path) scans its unsorted open list for the
  lowest `g + h`, recomputing the heuristic (a `hypot`) for both sides of every comparison: a long route (a freighter
  or the KRAKEN replanning round the islands) took 8-10 ms. The heuristic of a cell is now computed once a call and
  the best entry's value kept through the scan: the same comparisons on the same `f64` values in the same order (the
  JS's tie-breaking, the `swap_remove` stand), so the same path, 4-5x faster. Proof of no change: ngc-world's nav
  golden and ngc-war's update and zonebench goldens pass; the headless run's summary (seed 4, ten minutes) is
  identical line for line before and after (digest e6d3003f72ce824a, 322,138 dice); simbench's digests unchanged.
- **The lived-in world's cells (not cut: the orchestrator's call).** ngc-world `Net::ensure` generates the roads,
  towns and farms outside the control zone a 1,600 m cell at a time the first time anything asks the ground there
  (world/net.js does the same): ~110-125 ms a cell. In these wars the strike Hornet's terrain look-ahead (ngc-air
  pilot `ahead_clear` / `leg_clear` through the zone's `exact` ground, outside the baked table) is the first to reach
  a new cell, about 370 s in. Spreading it is not possible (the answer is needed in the call); building the cells
  ahead of time changes results, because the order cells are generated in changes the roads a farm's track joins and
  sums (ngc-world net.rs header: the JS accepts 2e-3 m between orders). Options: (a) a program builds every cell the
  war can reach at load, in a fixed order (a departure from the JS, by millimetres, and the native war stops being the
  same war as a lazily built one); (b) widen the baked table so the war's ground questions never leave it (the same
  departure, for the war only); (c) accept one stall per new cell. A program that runs the war on its own thread
  (the war's step is 0.1-0.2 ms) hides it behind the frame either way.
- **The instrument.** `Sim::profile(true)`, then `Sim::laps()` (the step's phases: 'sea', `W.update`'s marks,
  'strike', 'commander', 'telemetry', 'losses') and `Sim::hook_laps()` (inclusive time inside 'ships', 'rot_update',
  'air_update', 'air_frame', 'air_think', 'gw_update', 'gw_think', 'deck_update', 'make_air', 'path', ...). Off by
  default; a guard reads one thread-local per hook call.

## No stall in a program's war (sim2, goal 1)

**The cure.** `SimOptions::world_ahead: Option<f64>` (None by default: SIM MODE and the JS are untouched; a program
passes `Some(WORLD_AHEAD)`, 8 km). `Sim::new` then calls ngc-world `Net::build_ahead(r)` (the zone's network, then
every 1,600 m cell within r of the centre, ring by ring outward from the zone's four cells, each ring row by row: a
fixed order) and `Net::freeze(true)` (from then on `Net::ensure` generates nothing: a query where no cell was built
reads the ground as it stands). Cost at load: 96 cells, ~0.36 s in release (the first ring ~0.19 s, the next three
~0.05 s each: neighbours share their roads); the whole map (1,440 cells) would be 2.3 s, over the brief's second.
Measured first (scratch probe, seeds 4, 21, 7, up to 18 minutes at 1/60): the wars build cells (0, 1) at 370 s
(100-122 ms: the first cell builds the roads of a 7 x 7 block), then a few more from 562 s on (1-36 ms each); none
further than ring 2 (4.8 km from the centre). 8 km leaves 3.2 km of margin.

**What it changes (tests/worldahead.rs).** `world_ahead_builds_at_load` (always run): 96 cells at load, the flag on,
a sweep of queries out to the map's edge builds no cell; SIM MODE's first query outside builds one.
`world_ahead_error` (`--ignored`, 7 s in release): the war's ground (`SimZone::exact`, outside the baked table)
compared point for point:
| compared | points | differ | worst | mean of those that differ |
|---|---|---|---|---|
| inside 8 km: the ring against the whole map built in the same order, every 10 m | 2,241,904 | 0 | 0 | - |
| seed 4's lazily built cells (0, 1), (-1, 1) (SIM MODE) against the ring, every 10 m | 12,160 | 0 | 0 | - |
| seed 7's nine lazily built cells against the ring, every 10 m | 122,552 | 0 | 0 | - |
| beyond 8 km: frozen (bare) against the whole map, every 40 m | 2,090,000 | 29,235 (1.4 %) | 466 m (14180, -28740) | 7.1 m |
So inside 8 km the cell order makes no difference at any sampled point (the millimetres net.rs's header allows did
not show), and the wars are digest for digest the same with the option on: seeds 4, 21, 7 at ten minutes and seeds 7
and 21 at twenty (to the war's end), dt 1/30 (`NATIVE_WAR_AHEAD=1` on tests/headless.rs). Beyond 8 km, where no war
measured goes, a query gets the bare ground without the roads' beds, the towns' platforms and the farmyards (1.4 % of
the land there; the worst is a deep road cut or platform near the map's edge); nothing in the war reads it in practice.

**Not done, and why:** a worker thread building the rest of the map (2.3 s) behind the war: the step at which the
war picked it up would depend on the wall clock, so a program's war would stop being a function of its seed and
inputs; a cell spread over steps cannot be split (one `cell_ready` is 1-130 ms).

**Proof (tests/framecost.rs at 6511b5ee, `FRAMECOST_AHEAD=1`, release; other agents building: load 2.9-3.7).** Seed 4 was run
twice (one 4.7 ms step in `rot_update` in the first run, at 214.7 s, did not recur: preemption); the lower is given.
| run (world ahead on) | steps | mean | median | p99 | p99.9 | worst | over 2 ms |
|---|---|---|---|---|---|---|---|
| seed 4, dt 1/60 | 36,000 | 0.162 ms | 0.104 | 0.606 | 0.686 | 1.77 ms | 0 |
| seed 4, dt 1/120 | 72,000 | 0.120 ms | 0.083 | 0.581 | 0.664 | 1.99 ms | 0 |
| seed 21, dt 1/60 | 36,000 | 0.167 ms | 0.105 | 0.620 | 0.960 | 1.55 ms | 0 |
| seed 21, dt 1/120 | 72,000 | 0.132 ms | 0.095 | 0.664 | 0.982 | 1.68 ms | 0 |

## The war's cost bench (sim2, goal 2)

`cd native && cargo run --release -j 6 -p ngc-sim --example cost` (about two minutes; `--min`, `--seeds`, `--rates`,
`--ahead both|on|off`, `--repeat`): a program's war (no telemetry, not headless, both CPU commanders and the strike
wing), ten game minutes, seeds 4 and 21, dt 1/60 and 1/120, the lived-in world built ahead (on) and lazily (off). Each
step's time is the lowest of two runs (the war is a function of its seed: step i is the same work every run, so the
minimum strips most of what other processes add); the machine's load average is printed before and after. Each step
over 2 ms is named by its cause (a world cell generated in the step, else the biggest host hook or phase). The
"load" column is `Sim::new` with the zone's table already baked (4.6 s once). It prints markdown: paste it here.

First run (sim2, 2026-11-14; load average 1.25 / 2.49 / 2.65 before, 1.37 / 2.19 / 2.52 after):

| run | load | steps | mean | median | p99 | p99.9 | worst | steps over 2 ms |
|---|---|---|---|---|---|---|---|---|
| seed 4, dt 1/60, world ahead on | 0.48 s | 36000 | 0.147 ms | 0.095 | 0.544 | 0.593 | 1.66 ms | 0 |
| seed 4, dt 1/120, world ahead on | 0.48 s | 72000 | 0.105 ms | 0.072 | 0.503 | 0.553 | 1.41 ms | 0 |
| seed 21, dt 1/60, world ahead on | 0.48 s | 36000 | 0.141 ms | 0.092 | 0.514 | 0.568 | 1.44 ms | 0 |
| seed 21, dt 1/120, world ahead on | 0.48 s | 72000 | 0.107 ms | 0.073 | 0.506 | 0.552 | 1.56 ms | 0 |
| seed 4, dt 1/60, world ahead off | 0.15 s | 36000 | 0.146 ms | 0.091 | 0.526 | 0.575 | 98.48 ms | 2: 98.5 ms a world cell at 370 s; 11.6 ms a world cell at 562 s |
| seed 4, dt 1/120, world ahead off | 0.15 s | 72000 | 0.105 ms | 0.072 | 0.500 | 0.546 | 1.45 ms | 0 |
| seed 21, dt 1/60, world ahead off | 0.15 s | 36000 | 0.144 ms | 0.092 | 0.515 | 0.565 | 98.07 ms | 1: 98.1 ms a world cell at 370 s |
| seed 21, dt 1/120, world ahead off | 0.15 s | 72000 | 0.107 ms | 0.072 | 0.500 | 0.544 | 98.27 ms | 1: 98.3 ms a world cell at 369 s |

Where a step's time goes (mean ms a step, share of the phases' sum):

| run | ground war | air | ships | guns | the rest |
|---|---|---|---|---|---|
| seed 4, dt 1/60, world ahead on | 0.088 (60 %) | 0.037 (25 %) | 0.010 (7 %) | 0.009 (6 %) | 0.002 (1 %) |
| seed 4, dt 1/120, world ahead on | 0.057 (54 %) | 0.028 (27 %) | 0.009 (9 %) | 0.009 (9 %) | 0.002 (1 %) |
| seed 21, dt 1/60, world ahead on | 0.086 (61 %) | 0.035 (25 %) | 0.010 (7 %) | 0.009 (6 %) | 0.002 (1 %) |
| seed 21, dt 1/120, world ahead on | 0.057 (53 %) | 0.030 (28 %) | 0.009 (9 %) | 0.009 (8 %) | 0.002 (1 %) |
| seed 4, dt 1/60, world ahead off | 0.086 (59 %) | 0.039 (27 %) | 0.010 (7 %) | 0.009 (6 %) | 0.002 (1 %) |
| seed 4, dt 1/120, world ahead off | 0.057 (54 %) | 0.028 (27 %) | 0.009 (9 %) | 0.009 (9 %) | 0.002 (1 %) |
| seed 21, dt 1/60, world ahead off | 0.086 (60 %) | 0.037 (26 %) | 0.010 (7 %) | 0.009 (6 %) | 0.002 (1 %) |
| seed 21, dt 1/120, world ahead off | 0.057 (53 %) | 0.031 (29 %) | 0.009 (9 %) | 0.009 (8 %) | 0.002 (1 %) |

No stall (world ahead on, no step over 2 ms): yes. (The wars at 1/120 are other wars than at 1/60: seed 4's reaches
no new cell in ten minutes.) The domains: the ground war `war.ground`; the air `war.air` and the strike wing; the
ships `sea` and `war.ships`; the guns `war.guns+aa` and the rounds `proj`; the rest research, the AI and the deck, the
structures, the commander, the losses. The phases' sum is the step less the clock's own reads.

The run at the end of sim2 (both sets; the far wars' digests are the same with the world ahead on and off, at both rates: a
program's war loses nothing by the cure):


**The listener far** (10 game minutes):

| run | load | steps | mean | median | p99 | p99.9 | worst | steps over 2 ms | digest, dice |
|---|---|---|---|---|---|---|---|---|---|
| seed 4, dt 1/60, world ahead on | 0.48 s | 36000 | 0.121 ms | 0.093 | 0.397 | 0.442 | 1.50 ms | 0 | 3859a1526f18635a, 538951 |
| seed 4, dt 1/120, world ahead on | 0.52 s | 72000 | 0.096 ms | 0.074 | 0.388 | 0.445 | 1.40 ms | 0 | c8aeb9f079c5c6be, 1212784 |
| seed 21, dt 1/60, world ahead on | 0.48 s | 36000 | 0.117 ms | 0.092 | 0.378 | 0.421 | 1.44 ms | 0 | 08b8ead814a34fde, 537253 |
| seed 21, dt 1/120, world ahead on | 0.49 s | 72000 | 0.095 ms | 0.073 | 0.370 | 0.415 | 1.45 ms | 0 | 876f62ae6d58db2d, 1197704 |
| seed 4, dt 1/60, world ahead off | 0.15 s | 36000 | 0.123 ms | 0.092 | 0.394 | 0.439 | 99.82 ms | 2: 99.8 ms a world cell at 370 s; 11.5 ms a world cell at 562 s | 3859a1526f18635a, 538951 |
| seed 4, dt 1/120, world ahead off | 0.15 s | 72000 | 0.096 ms | 0.073 | 0.394 | 0.466 | 1.58 ms | 0 | c8aeb9f079c5c6be, 1212784 |
| seed 21, dt 1/60, world ahead off | 0.18 s | 36000 | 0.139 ms | 0.105 | 0.484 | 0.713 | 114.18 ms | 1: 114.2 ms a world cell at 370 s | 08b8ead814a34fde, 537253 |
| seed 21, dt 1/120, world ahead off | 0.16 s | 72000 | 0.108 ms | 0.080 | 0.428 | 0.673 | 106.83 ms | 1: 106.8 ms a world cell at 369 s | 876f62ae6d58db2d, 1197704 |

Where a step's time goes (mean ms a step, share of the phases' sum):

| run | ground war | air | ships | guns | the rest |
|---|---|---|---|---|---|
| seed 4, dt 1/60, world ahead on | 0.063 (52 %) | 0.037 (31 %) | 0.010 (8 %) | 0.009 (7 %) | 0.002 (2 %) |
| seed 4, dt 1/120, world ahead on | 0.046 (48 %) | 0.030 (31 %) | 0.009 (10 %) | 0.009 (9 %) | 0.002 (2 %) |
| seed 21, dt 1/60, world ahead on | 0.062 (53 %) | 0.035 (30 %) | 0.010 (8 %) | 0.009 (7 %) | 0.002 (2 %) |
| seed 21, dt 1/120, world ahead on | 0.045 (47 %) | 0.030 (32 %) | 0.009 (10 %) | 0.009 (9 %) | 0.002 (2 %) |
| seed 4, dt 1/60, world ahead off | 0.063 (51 %) | 0.040 (32 %) | 0.010 (8 %) | 0.009 (7 %) | 0.002 (2 %) |
| seed 4, dt 1/120, world ahead off | 0.047 (48 %) | 0.030 (31 %) | 0.009 (10 %) | 0.009 (9 %) | 0.002 (2 %) |
| seed 21, dt 1/60, world ahead off | 0.072 (52 %) | 0.043 (31 %) | 0.011 (8 %) | 0.010 (7 %) | 0.002 (2 %) |
| seed 21, dt 1/120, world ahead off | 0.050 (47 %) | 0.035 (33 %) | 0.010 (10 %) | 0.010 (9 %) | 0.002 (2 %) |

The ground war's own split (mean ms a step, exclusive):

| run | maps' bake | detail | targets | RUNAWAY AI | Marines' AI | field care | care: prep | care: core | care: flush | care: back | care: AI copy | care: refresh | care: rich in | care: rich out | Marines' bodies | rich Marines | machines | rounds | groundsim rest | ground war rest |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| seed 4, dt 1/60, world ahead on | 0.000 | 0.000 | 0.000 | 0.000 | 0.011 | 0.001 | 0.000 | 0.000 | 0.002 | 0.001 | 0.001 | 0.011 | 0.000 | 0.000 | 0.006 | 0.000 | 0.000 | 0.000 | 0.025 | 0.003 |
| seed 4, dt 1/120, world ahead on | 0.000 | 0.000 | 0.000 | 0.000 | 0.006 | 0.000 | 0.000 | 0.000 | 0.001 | 0.001 | 0.001 | 0.006 | 0.000 | 0.000 | 0.003 | 0.000 | 0.000 | 0.000 | 0.024 | 0.003 |
| seed 21, dt 1/60, world ahead on | 0.000 | 0.000 | 0.000 | 0.000 | 0.010 | 0.001 | 0.000 | 0.000 | 0.002 | 0.001 | 0.001 | 0.011 | 0.000 | 0.000 | 0.006 | 0.000 | 0.000 | 0.000 | 0.025 | 0.003 |
| seed 21, dt 1/120, world ahead on | 0.000 | 0.000 | 0.000 | 0.000 | 0.006 | 0.000 | 0.000 | 0.000 | 0.001 | 0.001 | 0.001 | 0.006 | 0.000 | 0.000 | 0.003 | 0.000 | 0.000 | 0.000 | 0.023 | 0.003 |
| seed 4, dt 1/60, world ahead off | 0.000 | 0.000 | 0.000 | 0.000 | 0.011 | 0.001 | 0.000 | 0.000 | 0.002 | 0.001 | 0.001 | 0.011 | 0.000 | 0.000 | 0.006 | 0.000 | 0.000 | 0.000 | 0.025 | 0.003 |
| seed 4, dt 1/120, world ahead off | 0.000 | 0.000 | 0.000 | 0.000 | 0.006 | 0.000 | 0.000 | 0.000 | 0.001 | 0.001 | 0.001 | 0.006 | 0.000 | 0.000 | 0.003 | 0.000 | 0.000 | 0.000 | 0.024 | 0.003 |
| seed 21, dt 1/60, world ahead off | 0.000 | 0.000 | 0.000 | 0.000 | 0.012 | 0.001 | 0.000 | 0.001 | 0.002 | 0.002 | 0.001 | 0.012 | 0.000 | 0.000 | 0.007 | 0.000 | 0.000 | 0.000 | 0.028 | 0.004 |
| seed 21, dt 1/120, world ahead off | 0.000 | 0.000 | 0.000 | 0.000 | 0.007 | 0.000 | 0.000 | 0.000 | 0.001 | 0.001 | 0.001 | 0.007 | 0.000 | 0.000 | 0.004 | 0.000 | 0.000 | 0.000 | 0.026 | 0.003 |

No stall (world ahead on, no step over 2 ms): yes

**The listener at a battle** (20 game minutes, world ahead on; the steps with a battle on its detailed path):

| run | load | near steps (of all) | mean | median | p99 | p99.9 | worst | steps over 2 ms | digest, dice |
|---|---|---|---|---|---|---|---|---|---|
| seed 4, dt 1/60, ear at a battle | 0.52 s | 5143 (59051) | 1.992 ms | 1.804 | 3.045 | 3.299 | 3.88 ms | 2142: 3.9 ms gw_update 3.6 at 898 s; 2.0 ms gw_update 1.8 at 898 s; 2.5 ms gw_update 2.2 at 899 s; 2139 more | 506fe49205764b09, 1085673 |
| seed 21, dt 1/60, ear at a battle | 0.48 s | 12266 (66174) | 2.473 ms | 2.320 | 4.678 | 5.100 | 5.75 ms | 8184: 3.0 ms gw_update 2.7 at 898 s; 2.5 ms gw_update 2.2 at 899 s; 2.2 ms gw_update 1.9 at 899 s; 8181 more | a7de5df1da3710c8, 1205000 |

Where a step's time goes (mean ms a step, share of the phases' sum):

| run | ground war | air | ships | guns | the rest |
|---|---|---|---|---|---|
| seed 4, dt 1/60, ear at a battle | 1.720 (86 %) | 0.209 (11 %) | 0.028 (1 %) | 0.022 (1 %) | 0.013 (1 %) |
| seed 21, dt 1/60, ear at a battle | 2.113 (85 %) | 0.295 (12 %) | 0.028 (1 %) | 0.023 (1 %) | 0.013 (1 %) |

The ground war's own split (mean ms a step, exclusive):

| run | maps' bake | detail | targets | RUNAWAY AI | Marines' AI | field care | care: prep | care: core | care: flush | care: back | care: AI copy | care: refresh | care: rich in | care: rich out | Marines' bodies | rich Marines | machines | rounds | groundsim rest | ground war rest |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| seed 4, dt 1/60, ear at a battle | 0.000 | 0.001 | 0.007 | 0.005 | 0.112 | 0.008 | 0.004 | 0.006 | 0.053 | 0.027 | 0.013 | 0.195 | 0.233 | 0.217 | 0.033 | 0.673 | 0.013 | 0.000 | 0.106 | 0.012 |
| seed 21, dt 1/60, ear at a battle | 0.000 | 0.005 | 0.008 | 0.009 | 0.134 | 0.009 | 0.005 | 0.007 | 0.056 | 0.032 | 0.016 | 0.214 | 0.318 | 0.296 | 0.050 | 0.806 | 0.013 | 0.001 | 0.122 | 0.012 |

## The ground war near the listener (sim2, the program's request 3)

**(a) Reproduced** (examples/cost.rs, the battle set: the ear 60 m south and 20 m up of the busiest fight's centroid,
re-aimed each game second; the table is over the steps with a battle on its detailed path only). Before the cuts
(load average 2.0-2.3; one run each):

| run | near steps (of all) | mean | median | p99 | p99.9 | worst |
|---|---|---|---|---|---|---|
| seed 4, dt 1/60, ear at a battle | 5,143 (59,051) | 2.568 ms | 2.284 | 4.460 | 6.352 | 7.17 ms |
| seed 21, dt 1/60, ear at a battle | 12,266 (66,174) | 3.033 ms | 2.914 | 5.883 | 6.788 | 11.69 ms |

The program measured 5.63 ms mean (p99 12.1, worst 17.5) at seed 4's KILN line: its war is another (the player in it,
its own camera); the shape is the same. Where it goes (ms a step, seed 21, ngc-war `prof` spans, exclusive): field
care's glue 1.6 of it (preparing the care records 1.08 of which the rich models' copies 0.35, the write-back 0.43 of
which the rich copies back 0.32; field care's own loop in ngc-infantry 0.007), the rich Marines 0.84 (ngc-infantry's
rifleman and medical sims, `Rich::step`), the Marines' squad AI 0.14, groundsim's own loop 0.14, the Marines'
bodies 0.06, everything else under 0.02 each (the maps' bake, the RUNAWAY AI, the machines, the rounds, the targets).
The air is 0.2-0.3, ships and guns 0.05.

**(b) Spent again each step that need not be** (ngc-war groundwar/marines.rs, `InfantryCare::step`: the glue between
the ground war's typed Marines and ngc-infantry's JSON field care; the JS has none of it: its care units are
groundsim's own objects):
- every field-care step (every frame for the near battle, every 0.2 s for each far one) rebuilds the care record of
  EVERY Marine in the war, not only the battle's: `unit_json` and `body_json` built and cloned key by key (~35 JSON
  values a man), the man's AI intent cloned twice, and each rich man's whole `RichMarine` (rifleman, soldier,
  medical, inventory bridge: serde_json states) cloned in, then cloned back out after field care's loop;
- `cid` (a record by id) scanned every record for every man, and `flush` likewise: O(n^2) JSON key lookups;
- for ngc-infantry's owner (not edited here): `Rich::step` (0.67-0.84 ms for up to 14 rich men, ~50 us a man a
  frame) and the Marine AI keep their state as `serde_json::Value`s; each read is a string-keyed map lookup and each
  write a reallocation; `RichMarine` is cloned whole because field care's `CareUnit` owns its copy
  (`CareUnit::rich: Option<RichMarine>`): a `CareUnit` that borrowed the war's rich model (an index or an
  `Rc<RefCell<..>>`) would remove both copies (0.45-0.65 ms a step).

**(c) The cuts that change no result** (ngc-war groundwar/marines.rs): the records by id once a step (`cids`: a
`HashMap` of the first record of each id, what `position` found); the man's AI intent found by a map; the care
record's unit and body fields written in place (`unit_into`, `body_into`: the same `serde_json` values, no record
built; anything that is not already a body record with exactly its keys is replaced whole as before). Proof: the
battle runs' digest with every step's ground units (place, heading, hp, alive) folded in is the same before and
after (seed 4 506fe49205764b09, 1,085,673 dice; seed 21 a7de5df1da3710c8, 1,205,000 dice), SIM MODE's digests are
unchanged (seed 4 e6d3003f72ce824a, seed 21 2eafab36f4cd809f), ngc-war's tests (the ground war's goldens) pass.
After (load 3-5 for this run, so the means are high rather than low):

| run | near steps (of all) | mean | median | p99 | p99.9 | worst |
|---|---|---|---|---|---|---|
| seed 4, dt 1/60, ear at a battle | 5,143 (59,051) | 1.961 ms | 1.771 | 2.991 | 3.510 | 4.57 ms |
| seed 21, dt 1/60, ear at a battle | 12,266 (66,174) | 2.573 ms | 2.283 | 5.903 | 9.089 | 14.86 ms |

Field care's preparation went from 1.08 to 0.23 ms (seed 21), the write-back from 0.43 to 0.06 (less the rich copies).

**(d) Not under 2 ms: what is left, and the choice for the orchestrator.** What remains at a battle (seed 21, ms a
step): the rich Marines 0.84 (ngc-infantry), the rich copies in and out 0.65 (removable only by changing ngc-infantry's
`CareUnit` to borrow the rich model, or by a host that keeps the copies only for the battle's own squads: the second
is not provably the same war, field care's loop reads its squads' members, the callbacks write back every man),
the care records 0.23, the Marines' AI 0.14, groundsim 0.13, the air 0.28. A budget that changes results: (1) the
rich model for fewer men (`RICH_MAX` 14 -> 6: ~0.45 ms less; the JS has 14, 120 m), (2) field care for the near
battle every 0.1 s instead of every frame (its timers run on `dt`: a 6x cut of its share, its decisions land up to
0.1 s later), (3) the near battle's detailed path at 30 Hz when the program runs at 60. In the browser the JS pays
the rich models and the Marine AI on its main thread (no copies: the care units are the war's objects; groundsim.js's
`near` 560 m, `RICH_R` 120 m, `RICH_MAX` 14) and its perf HUD shows the ground war the largest lap at a battle.

## The player's calls (sim2, goal 3)

- **The player's jet in the deck's queue** (main.js 1209-1222; src/deck.rs, tests/deck.rs): `Sim::deck_spot(jet, who,
  sweep_mode) -> 'cat' | 'spot' | 'bump' | ''`, `deck_cancel(jet)`, `deck_status(jet)`, `deck_jet(jet) ->
  Option<DeckJetView>` (state, place, tow, cat, sweep mode, status), `set_deck_jet(jet, cat, sweep_mode)` (before a
  step: the airframe's `A.cat` state and `A.sweepMode`, which the deck reads live in the JS), `deck_news() ->
  &[PlayerDeckNews::{OnCat, Airborne, Cancelled}]` (cleared as a step begins). `jet` is the program's handle for its
  airframe. The deck's `attach` for his entry is answered by the host as jetplay.js's `A.attachCat(env)` answers
  (true while the ALBATROSS is afloat) with the entry's catapult set to 'hold'; the program puts its airframe on the
  shuttle on `OnCat`. His entries' ids are apart from the war's (`1 << 60` up): the war's own ids are not drawn.
  Checked (tests/deck.rs, through `Sim`): an empty deck puts his HORNET straight on cat 1; his TOMCAT asked meanwhile
  is spotted second in oversweep; the HORNET's shot ('stroke', then off the cat) launches her (`Airborne`, the deck's
  count 1); the TOMCAT taxis spot -> taxi -> hold -> oncat -> tension in 21.1 s (the cat's 8 s reset first), her wings
  to 'auto' at the hold-short line, attached; stood down on the cat (`Cancelled 'STOOD DOWN'`, the cat's 2 s gap).
  The HUD's lines (main.js `say`) are the program's.
- **The research page** (techui.js 192 `war.research(side, id)`): `Sim::research(side, id) -> Result<(), String>`
  (war.js `W.research`: `T.research(id, econ)` paid from the side's store; the tree's reason as the error).
  tests/calls.rs: a node open at the start is paid (the store less its materiel) and its clock runs.
- **The sea menu** (main.js 361 / 1193): `Sim::set_sea(ss, dir) -> name`, `Sim::set_sea_drift(on)` (ngc-naval's
  `Navy::set_sea` / `set_sea_drift`, already ported). tests/calls.rs: a state-6 sea is over twice the surface motion
  of a state-1 sea; drift keeps the set state as its base.
- **The fog of war** (main.js 3110 `war.setVisibility(fog)`, war.js 1161, groundwar.js 199): `Sim::set_visibility(&dyn
  Fog)` (`Fog::{visible_at, explored_at}`: the program's grid) and `Sim::visibility() -> &Visibility { hidden,
  explored, spotted }` (what war.js puts on the meshes: the RUNAWAY's war and ground units out of sight, each island's
  structures explored), `I.seen` set to the owner where the pad is in sight, a container ship's first sighting in the
  feed. tests/calls.rs (a fog seeing the west half, explored north of 0, after a minute of war): every side-2 unit
  hidden exactly where it should be, the islands' explored and seen. The container ship's line is not reached there
  (none in sight in that minute).
- **Still no call:** the player's helicopters landing troops (airlift.js 345 and ch46craft.js 49 `war.ground.landing`
  with the player's own squad of figures: needs an ngc-war `Stick` for the program's figures; ch46craft.js 92
  `war.rotary.blocked`), drop.js 128 `war.addExternal`, the SR-71's bases (`defence.addExtra`, `remoteLaunch`), the
  map markers (`war.markerExtra`), the Marine on foot (waits for foot.js's port).

## The war on a thread of its own (sim3, goal 1)

**The host** (src/thread.rs, src/snap.rs). `Sim` is not `Send` (`Rc` throughout): `WarThread::spawn(&SimOptions,
ground: Option<Vec<f32>>, ThreadOptions)` starts a thread that builds the `Sim` there (the options cross without their
`Rc`; the zone's table as a `Vec`, or `options.grid` copied), steps the warp, publishes the first snapshot and starts
the clock. The program then, each frame: `set_player(Player)` (the latest wins; `fired` accumulates over the frames
until a step takes it: each shot once), `set_ear(V3)`, any calls, and `frame() -> Option<Frame>` (None until the
war is built): `Frame { now: Arc<Snapshot>, prev: Option<Arc<Snapshot>>, events: Batch }`.
- **Calls**: `call(FnOnce(&mut Sim) -> R) -> Answer<R>` runs on the war between two steps (before the next one; at
  once while paused or held), in the order made; `Answer::{try_take, wait, wait_for}`. On it: `deck_spot`,
  `deck_cancel`, `set_deck_jet`, `research`, `set_sea`, `set_sea_drift`, `set_visibility(fog: impl Fog + Send)`,
  `order`, `set_owner`, `hit(p, side, rad, dmg)` (hit_test then damage), `damage`, `blast`, `set_peace`. What a call
  leaves in the step's records (the deck's news, a blast's effects, the feed's line of a sighting) is moved to the
  events at once: a step clears those records as it begins, and through `Sim` a program that called between steps and
  read after the next step lost them.
- **Control**: `pause(bool)` (the clock stops; calls still served; a snapshot is published with `rate` 0, so a
  frame's war time is the snapshot's own while it stands), `hold_at(Option<u64>)`, `stats() -> ThreadStats`
  (steps, snapshots, slow-downs, step and snapshot costs, build and warp), `failed()` (a panic's message: the last
  snapshot stays readable), `latest()`, `stop()` / drop (stops and joins).
- **The snapshot** (`snap::Snapshot`): `steps`, `time`, `dt`, `due` (the wall instant its war time stands for) and
  `rate`, `over`, `peace`, `stores`, `dice_drawn`; `units ships rotary aircraft islands rounds sams ground_rounds
  marines machines squads deck_crews` (each view owned: `String` for `&str`, the records cloned; `.view()` lends the
  old view type back where it is cheap, so drawing code written for `Sim`'s views runs on it); `threats`; `deck_jets`
  (the deck's answer for each of the player's jets in the queue); `albatross: Option<DeckMotion>`; `visibility`
  (an `Arc`, not copied). The squads' figures are `snap::Figure` (squad.js's `Fig` holds an `Rc`). The Marines' rich
  model: `Marine::soldier` (sim4: ngc-infantry's `PoseSource`, see "The rich Marine in the snapshot"; it was a marked empty place until then): `Sim::marine_rich` is a borrow that cannot cross
  threads, and the fields a program reads wait for ngc-infantry's owner (the orchestrator's instruction).
- **Events once**: each step's records (`Sim::events`, `deck_news`) are moved (not copied) onto a batch after the
  step; a publish appends the batch to the shared one; `frame()` takes it whole. `Batch { first, last, war, ground,
  lost, hurt, feed, deck_news }`.

**Fixed steps (a departure from the JS).** main.js steps the war once a frame with the frame's dt (clamped to
[1e-3, 0.1] s), so the browser's war depends on the frame rate. The thread steps at `ThreadOptions::dt` (1/60 s): step
n is due at the clock's start + n dt / rate; it sleeps (on a condition variable: a message wakes it) until then; behind,
it steps again at once up to `catch_up` (5) steps, then lets the war run slow (the clock is moved on; counted in
`ThreadStats::slow`, `slow_s`) rather than skip or lengthen a step. `Pace::Free` steps as fast as it can (tests,
tools). With `Player::none()` the war is a function of its seed and dt; with a player in it, of which step his
messages reach (the wall clock's).

**Drawing between steps: interpolation, one step late.** Chosen over extrapolation by what the views carry: most have
`vel`, but not all mean the motion (a Sea Knight on the ALBATROSS's spot reports its airframe's own velocity, about
half the deck's: extrapolated it would slide aft and jump back each step), and the Marines' gait, the rotors, the
figures, the turrets have no rate at all; blending two snapshots needs neither. `Frame::war_time(at)` (the present war
time: `now.time` plus the wall time since it was due times the rate, held to one step past it), `show_time(at)` (a
step earlier), `alpha(at)` (where it falls between `prev` and `now`), `tau(at)` (for extrapolation where wanted:
rounds, which live a few steps), `unit_poses(alpha)` (each unit lerped and slerped), `matched(now, prev)` (records of
one identity in both lists, walked together). The shown time never runs backwards; when a snapshot is late it holds
and then catches up the lateness. **Test** (tests/thread.rs `smooth_motion_at_150_hz`, a simulated clock: snapshot n
readable from its due time plus 0, 1 or 3 ms): seed 4 from 390 s, 20 s at 60 steps, 150 frames a second: 51,081
frame-to-frame moves (2,161 of units over 50 m/s: the strike Hornets, the escorts): the largest is 1.0000 of the
unit's speed over the frame (its speed the faster of the two snapshots; a unit on the deck: the deck's speed there
plus its own), at every lateness; the shown time never advanced more than 6.667 ms a frame.

**The moving deck.** `DeckMotion` (the snapshot's `albatross`; `DeckMotion::of(&Sim, id)` for any ship) holds her pose
as of the step (`ShipPose`: the fields of the program's `jetworld::ShipMotion`, exactly the war's), her speed and the
deck's height, her helm's last change of turn rate and speed (`acc_w`, `acc_speed`: `Sim` notes them before each
step), and clones of her seaway model and the sea. `at(t)` carries her to war time `t` with the war's own formula:
ngc-naval `seamotion::advance_sea` (the sea's clock), her turn rate and speed along the helm's change, the heading,
velocity and place as `Navy::sail_ship` integrates them, then `ShipMotion::step` at that place (heave, pitch, roll and
their rates; the heel's lag), the step's list and trim kept; `deck_y(t, lx, lz)` is war.js `deckAt` there.
`ShipPose::{point_y, point_vy, to_world}` are ngc-naval's `ship_point_y`, `ship_point_vy` and navy.js `toWorld`. A
retune of the sea by the weather (a few times an hour) is not foreseen: the deck moves by its change at that step.
**Test** (`deck_to_a_millimetre`): the ALBATROSS under way and turning (up to 0.09 rad/s, 5.1 m/s) in a state-7 sea
(heave up to 0.81 m), a point of her deck (9 m starboard, 40 m forward) at 150 frames a second for 30 s (4,501 frames),
each placed from the newest snapshot: off the war's own `Sim::deck_at` by 4e-14 m at a snapshot's own step, 9.8e-7 m
carried a whole step on to the next step, and 2.3e-6 m between steps against a cubic through the war's heights at four
steps round the frame (12 frames, where her helm's rates change inside those four steps, have no smooth reference and
are covered by the whole-step check). Without the helm's rates it was 0.91 mm a step on in the turn.

**Events once** (`events_once`): seed 4, twelve minutes stepped as fast as the thread can; a reader every 40 ms (178
frames) and one every 0.5 ms (12,788 frames) each got the loop's events step for step: 92 war effects, 101 ground
events, 21 losses, 53 feed lines (and the hurts), nothing twice, nothing lost, the steps 1..43,200 covered.
**Determinism** (`threaded_war_is_the_loops_war`): seed 4, `Player::none()`, dt 1/60, the program's options: the
threaded war at 600 s (36,000 steps, `Pace::Free`) has the loop's digest (eb4f1a3068782980, 538,951 dice); seed 21
against the wall clock at 20x to 30 s likewise. `calls_pause_and_the_players_shots`: paused, no step and a call is
answered; three frames' bullets sent before one step reach the war once each.

**What it costs** (examples/snapcost.rs, release, each step the lowest of two runs; load average 1.2-1.5):
| war | steps | units, Marines, rounds, squads (mean / most) | build: mean | median | p99 | worst | read: mean | median | p99 | worst |
|---|---|---|---|---|---|---|---|---|---|---|
| seed 4, the listener far, 10 min | 36000 | 17 / 28, 26 / 39, 0 / 5, 5 / 9 | 0.0083 ms | 0.0086 | 0.0169 | 0.029 ms | 0.0021 ms | 0.0021 | 0.0042 | 0.005 ms |
| seed 4, at a battle, 20 min (near steps) | 5143 | 40 / 45, 71 / 75, 0 / 0, 15 / 16 | 0.0323 ms | 0.0326 | 0.0375 | 0.063 ms | 0.0053 ms | 0.0053 | 0.0058 | 0.007 ms |
Building a snapshot is under the brief's 0.05 ms mean in both, so every view is cloned whole each publish (no deltas, no
buffer reuse). The read is a program's whole frame of it: every unit lerped and slerped, every Marine, machine and
round matched and placed, every list walked, the ALBATROSS's pose at the frame time. The war's step itself is the war
thread's: 0.12 ms far, 2 ms at a battle (the cost bench), no longer the program's frame.

**The war's step before and after goal 1** (examples/cost.rs, release, the lowest of two runs; before: load average
4.4 / 3.8 / 3.4 at the start, 2.1 / 3.3 / 3.4 at the end; after: 0.5 / 1.1 / 2.0 and 1.4 / 1.3 / 1.8): the far wars'
means 0.122 / 0.096 / 0.126 / 0.097 ms (seeds 4 and 21 at 1/60 and 1/120, world ahead) before and 0.119 / 0.094 /
0.118 / 0.096 after; at a battle seed 4 1.950 -> 1.889 ms, seed 21 2.376 -> 2.359 ms; every digest the same before and
after (far: 3859a1526f18635a, c8aeb9f079c5c6be, 08b8ead814a34fde, 876f62ae6d58db2d; battles 506fe49205764b09,
a7de5df1da3710c8). Goal 1 adds to a step only the ALBATROSS's helm noted before it (a lookup).

**What the program changes in war.rs to hold the threaded war** (for the program's agents, step by step):
1. `WarHost::sim: Sim` becomes `war: WarThread` (not `NonSend` any more: it is `Send`; a `Resource` will do).
   `init`: `WarThread::spawn(&SimOptions { seed, headless: false, telemetry: false, strike_wing: true, world_ahead:
   Some(WORLD_AHEAD), ..Default::default() }, Some(grid), ThreadOptions { warp, ..Default::default() })` with the
   prebaked `grid` as it is (no `Rc`); `--warp` is `ThreadOptions::warp` (stepped on the thread before the clock
   starts). `init` no longer waits for the bake or the build: `frame()` is None until the war is built (show nothing
   of the war till then).
2. `step` (each frame): `war.set_ear(eye)`, `war.set_player(player_now(..))` (`fired` with the frame's shots),
   then `let f = war.frame()`; keep `f` for the drawing systems this frame (a `Resource` holding `Option<Frame>`).
   The frame clamp and `h.sim.step` go; `fresh` / `last_steps` go (the batch is exactly the new events).
   `keep_feed` reads `f.events.feed` (each line carries its war time `t`); the hurts are `f.events.hurt`.
3. Drawing: `sim.units()` -> `f.now.units` (or `.iter().map(snap::Unit::view)`); likewise `ships rotary aircraft
   islands rounds sams ground_rounds marines machines squads deck_crews`; `sim.unit(id)` -> `f.now.unit(id)`;
   `sim.events()` -> `f.events`; `sim.war().carrier` -> `f.now.albatross.as_ref().map(|d| d.id)`;
   `sim.navy().ship(id).att` -> `f.now.albatross`'s `pose`. Place moving things at `alpha = f.alpha(Instant::now())`
   between `f.prev` and `f.now` (`thread::matched`, `lerp`, `slerp`, `lerp_angle`; `f.unit_poses(alpha)` for units).
4. The ALBATROSS (warships.rs `motion` / `publish`): publish `d.at(f.war_time(Instant::now()))` (a `snap::ShipPose`,
   the fields of `jetworld::ShipMotion`) every frame, not the step's pose: the flight models then read her where the
   war will have her at that instant, and the hull is drawn there too (draw her at the present time, not interpolated:
   the player stands on her).
5. `check::census(&h.sim)` and the report's counts: from `f.now` (`units` by side and type), or `war.call(|s|
   check::census(s)).wait()` once for the picture's report; the step's cost: `war.stats()`.
6. The player's calls (deck queue, research, sea, fog, orders, gunnery): the `WarThread` methods of the same names;
   an answer is an `Answer` read a frame or two later (`try_take` each frame), not a return value.
7. Pause (the game's menu): `war.pause(true/false)`; a new game: drop the `WarThread` and spawn another.

## What the helicopter models read, in the views (sim3, goal 2)

`RotaryView` (and `snap::Rotary`) gained what the models' agent asked for (findings/native-models-air.md, "Requests"),
each from the rotary module's own state as the JS units hand it to their models (`U.sync`'s `animS`):
| field | CH-46E (ch46unit.js 62-71) | MV-22B (mv22unit.js 66-73) | WASP (waspunit.js 42-48) |
|---|---|---|---|
| `tpp: [(f64, f64); 2]` | `S.rf`, `S.ra` (tx, ty) | `S.rR`, `S.rL` | zero (no rotor) |
| `coll` | `S.c.coll` | `S.c.tcl` | 0.3 (the models' default) |
| `cone` | `min(0.12, 0.75 max(0, (rf.ct + ra.ct) / 2) / 0.058)` | 0.06 (default: not passed) | 0.06 |
| `n1` | `S.eng[0].n1` | 0 (not passed) | 0 |
| `landing_light` | `AI.phase` 'descend' / 'descend2', or 'transit' with `AI.cmd.dist < 200` | false | false |
| `th75: Option<f64>` | None | `S.th75` | None |
| `gear`, `flap` | 1, 0 (defaults: fixed gear) | `S.gear`, `S.flap` | 1, 0 |
| `controls: [f64; 3]` (el, rud, ail) | zero | `-S.c.lon`, `S.c.ped`, `S.c.lat` | zero |
| `fan` | 0.6 (default) | 0.6 | `S.power / WASP.P_MAX` (`rotor` stays the thrust share) |
| `vanes: (f64, f64)` | zero | zero | (`S.c.pitch` = 0, `P.ctl.lat`) |
| `aim: Option<[f64; 3]>` | None | None | the target less the body's place (world), None without one |
| `alert` | 0 | 0 | 0: not the war's (below) |
| `legs` | 0 | 0 | `clamp(1 - S.agl / 3, 0, 1)` (the model's `gear`) |
`RotaryView::defaults(unit, airframe)` makes a view at rest with the models' own defaults (`S.x ?? d` in
ch46model.js / mv22model.js / waspmodel.js `animate`).
- **Not the war's:** the WASP's `alert` lives in the model's inputs (waspunit.js 46: towards 1 at 1 a second while it
  has a target, back to 0 at 0.3 a second without): the view leaves it 0; a program integrates it from `aim`. The
  MV-22's `nr` while folding (`max(0, rpm (1 - 2 fold))`) is the model's from `rotor` and `fold` (already in the
  view).
- **JS defect carried:** waspfm.js sets `S.c = { thr: 0, pitch: 0, roll: 0, yaw: 0 }` at its start and never writes it,
  so waspunit.js's `animS.pitch = S.c.pitch ?? P.ctl.lon` is always 0 (`??` passes a 0): the pitch vanes never
  follow the pilot. `vanes.0` is 0.
- **Checked** (tests/rotaryview.rs): seed 4, twelve minutes at 1/30 s: every view of 33,951 CH-46, 24,811 MV-22 and
  121,350 WASP views equals the module's state field for field; the CH-46's landing light on in 6,090 (the descents);
  the MV-22's `th75` given in all but its first. No WASP was given a target in that war (no player): `aim` is checked
  only against the unit's own target, which stayed None.

## The player's helicopters landing troops (sim3, goal 3)

src/troops.rs. `Sim::land_troops(&TroopLanding { craft: TroopCraft::{Huey, SeaKnight}, island, figs: Vec<TroopFig {
path, slot, delay, scale, phase }> }) -> Result<TroopsLanded { squad, proxy }, String>`: airlift.js 345 (the Huey's
squad out of both doors) and ch46craft.js 49 (the player's Sea Knight's stick off the ramp), both
`GW.landing(proxy, { squad: Q }, 1, I)`. The JS's squad is the craft's (squad.js, made at boarding, deployed along the
craft's own paths); here the program hands over each figure's path (world points: the door or the ramp first), slot
(`[x, z, yaw]`) and delay, and the war makes the squad in its own people's pool (drawn with the others:
`squads()`, the snapshot's `squads`), deployed as the craft's code deploys it, and lands it with the pool's stick:
ngc-war's `GroundWar::landing` walks it on and turns each figure into a Marine as it comes off (the first the squad
leader, a squad with orders from the first man; the last of six or more the corpsman). No war die is drawn by the call:
the figures' builds (`scale`, the gait's `phase`) are the program's (the JS drew them at boarding). The transport is a
handle that is none of the war's units (`1 << 61`): the JS's is the craft's own object, not in `W.units`, and has no
`U.AI`, so no casevac flight is booked for it (groundwar.js 314). The feed's line is the craft's (airlift.js 346
"HUEY: n MARINES ASHORE ON <island>  -  THEY JOIN THE FIGHT", ch46craft.js 51 "<island>: n MARINES OFF THE RAMP"); the
HUD's `say` and the checks before (the water, the deck: back to the barracks, an island within 60 m) are the program's.
- `Sim::troops_lost(squad)`: ch46craft.js 203 (`proxy.dying = proxy.dead = true` when the player's Sea Knight goes
  down): the figures still aboard or on the ramp die with her (groundwar.js 347 `Q.killAll()`). Departure: at the call,
  before the next step; the JS kills them inside the next step, after that step's walk (a figure that would have come
  off in that step dies here).
- `Sim::set_player_sea_knight(Option<[f64; 2]>)`: ch46craft.js 92 `war.rotary.blocked`: the AI Sea Knights choose
  no deck spot within 16 m of the player's Sea Knight while it is out. Needed in ngc-war (additive, no golden reads
  it): `RotHooks::blocked` (default false) and `RotWar`'s `RotWorld::blocked` forwarding to it (it answered false).
- On the threaded war: `WarThread::{land_troops, troops_lost, set_player_sea_knight}`.
- **Checked** (tests/troops.rs): a Huey's eight on HOME ISLAND (seed 4, 30 s in): the call's feed line, the landing
  counted, the squad in the pool 'deploying'; the first man off after 1.70 s; after 20 s eight new side-1 Marines
  (sl tl ar aar gren tl ar doc) in one squad, all eight figures taken. A Sea Knight lost 2.5 s into her landing: 3 of 8
  got off, the rest died. The same landing through the threaded war: the feed line reaches the program's frame, the
  squad's eight figures are taken in the snapshot. The lib test `the_players_sea_knight_blocks_a_spot`.

## The second job's leftovers (sim3, goal 4)

- **A squad wiped out, through `Sim`** (tests/troops.rs `a_squad_wiped_out`): the Huey's eight landed on HOME ISLAND
  with `Sim::land_troops`, formed after 20 s; a RUNAWAY blast (`Sim::blast`, side 2) on each man every half second:
  groundwar.js `updateProxies` finds no man up in a formed proxy, drops it, says "HOME ISLAND: MARINE SQUAD WIPED OUT"
  (at once), and the war's record of the proxy is dead and taken out (`onwar::proxies_out`: a proxy the ground war
  dropped is dead for the war; `P.dead` reads `P.wiped`). Note: the port's `updateProxies` removes the proxy without
  setting its `wiped` (the JS sets it, then splices): nothing reads a dropped proxy's flag, the war's record is dead
  either way.
- **`addExternal`** (war.js 692; drop.js 128, airdrop.js 92, armordelivery.js 92): `Sim::add_external(&External { ty,
  side, pos, vel, r, hp }) -> id` (into `W.units` with `u.ext`: the war neither sails nor flies it, sees it, shoots at
  it, gives sight from it; its id from the host's counter), `move_external(id, pos, vel)` (each frame: the JS shares
  the craft's own position object), `remove_external(id)` (drop.js 103 `u.gone = true`). Its damage reads back from
  `unit(id).hp` (a unit of class `War`). tests/calls.rs `an_external_unit`: in the war, where the program puts it,
  a blast takes 14 -> 7.65 hp, gone after `remove_external`.
- **The Marine on foot as the war's player** (src/onfoot.rs; tests/onfoot.rs): `Player::on_foot(&Foot { feet, vel,
  stance, tall, sprinting, fired_ago, on_ground, swim, alive })`: foot.js 347-357 (`F.pl`, `F.avatar`): kind and craft
  'foot', his place at the chest (`W.y + (prone ? 0.25 : tall 0.58)`), `landed` on the ground and not swimming, `hitR`
  0.45 / 0.4 / 0.35 by stance, `sight` 110, `capTime` 12, `detect` `clamp(stance 0.45 / 0.32 / 0.18 + 0.12
  sprinting + 0.25 a shot in the last 3 s, 0.1, 1)` (marine.js 803 with the rich Marine: the program passes his stance
  blend's). His rifle: `Sim::ground_hits(a, b) -> Vec<(id, t, marine)>` (marine.js 107-112: the ground war's units a
  segment enters, `GS.unitT`), `Sim::hit_ground_unit(id, round, at, dir) -> Option<HitRes>` (`warHit`'s ground branch:
  `GS.hitUnit(1, ammo, u, ...)` with M80 / M62 as 'm60' 70 hp, M1911 36, else 'm16' 60; its events are the step's),
  `Sim::foot_round_hit(HitT, round) -> bool` (`warHit`'s war branch by `WAR_DMG`: a hull nothing, an enemy ship's
  gun mount 0.4, our own and neutral nothing, an island's AA gun 0.7 and buildings 0.08, aircraft and RUNAWAY units the
  whole), `onfoot::war_dmg`. On the threaded war: `WarThread::{ground_hits, hit_ground_unit, foot_round_hit}` (their
  answers a step later: a program that needs the answer inside its frame does its own ray on the snapshot's bodies; see
  the requests). Checked: the PL's fields per stance, sprint and shot, swimming; a segment through a Marine enters
  him at t 0.849, the M193 hits his thorax (an event of the step); a RUNAWAY unit takes 0.35 of an M80, ours nothing.
  Not ported here: marinecare.js (casevac with the player), the war's rounds passing him (the program reads
  `rounds()`), the voices (the program reads `Events::ground`).

## Field care without the copies (sim4, goal 1)

ngc-war groundwar/marines.rs adopts ngc-infantry's shared care records (CDX-20261114-036, 2c8212d6): a care record
holds the man's own model (`CareUnit<RichCore>`, `RichCore = Rc<RefCell<RichMarine>>`, the same `Rc` his
`InfantryRich` and `Shared::rich` hold), `Callbacks` is a `CareHost<RichCore>`. `refresh` writes the ground war's
view of the man (`rich_write`) into the model itself where it wrote it into the copy, and keeps an `Rc` clone;
`flush` reads the view back from the model and no longer copies anything back (field care treated the model itself);
`kit_of` reads `read_rich()`. Why it is the same war: between `refresh` and the flush only field care and its
callbacks touch the model, and each callback flushed first (the old copy-back), so the model held the copy's values at
every read; one model per man (a man once rich stays rich; `Shared::rich` is never pruned, so the first entry of an id
is his). No borrow is held across `fc.step`'s callbacks (Sol's guards end before each).

Proof (each the same before and after): the cost bench's battle digests (state of the ground units every step folded
in) seed 4 506fe49205764b09, 1,085,673 dice and seed 21 a7de5df1da3710c8, 1,205,000 dice (checked first on the
unchanged tree: the second job's values); SIM MODE seed 4 ten minutes e6d3003f72ce824a, 322,138 dice; simbench's
f49a9ea7e63229f8 (seed 21, 7 min) and 04a7ca84e2e267af (seed 4, 20 min); `cargo test -p ngc-war -p ngc-sim` (95 tests,
the ground war's goldens among them) passed.

The battle rows of `cargo run --release -j 6 -p ngc-sim --example cost -- --set battle` (each step the lowest of two
runs; before: load average 2.95 / 2.69 / 3.05 at the start, 2.87 / 2.93 / 3.10 at the end; after: 2.94 / 2.94 / 3.10
and 2.35 / 2.72 / 3.00; five other agents building on the machine):

| run | mean | median | p99 | p99.9 | worst | steps over 2 ms | care: rich in | care: rich out | care: flush |
|---|---|---|---|---|---|---|---|---|---|
| seed 4 at a battle, before | 1.989 ms | 1.811 | 3.046 | 3.548 | 4.89 ms | 2130 of 5143 | 0.232 | 0.215 | 0.055 |
| seed 4 at a battle, after | 1.548 ms | 1.464 | 2.285 | 2.736 | 3.27 ms | 530 of 5143 | 0.017 | 0.011 | 0.037 |
| seed 21 at a battle, before | 2.740 ms | 2.470 | 5.627 | 6.495 | 7.75 ms | 8608 of 12266 | 0.352 | 0.311 | 0.060 |
| seed 21 at a battle, after | 1.886 ms | 1.742 | 3.102 | 3.604 | 4.47 ms | 3956 of 12266 | 0.023 | 0.015 | 0.041 |
| seed 4 at a battle, after, repeated (load 2.47 / 1.70 / 2.25 -> 2.62 / 2.03 / 2.30) | 1.412 ms | 1.343 | 2.023 | 2.460 | 2.91 ms | 70 of 5143 | 0.016 | 0.011 | 0.034 |
| seed 21 at a battle, after, repeated | 1.740 ms | 1.637 | 2.715 | 2.902 | 3.88 ms | 3360 of 12266 | 0.021 | 0.014 | 0.039 |

The copies cost 0.43 ms (seed 4) and 0.63 ms (seed 21) of a battle's step, as the second job measured (0.45-0.65); what
is left in those spans is the view written into the model and read back. The step's mean fell by 0.44 and 0.85 ms (the
seed 21 "before" ran on a busier machine than the sim3 record's 2.376 ms; the spans are the measure that does not move
with the load). Left at a battle (seed 21, ms a step): the rich Marines' own step 0.81 (ngc-infantry), the care
records' refresh 0.22, the Marines' AI 0.14, groundsim 0.13, the air 0.29.

## The rich Marine in the snapshot (sim4, goal 2)

src/snap.rs. `Snapshot::take` (on the war's thread, after the step) fills each `snap::Marine` from the ground war's
unit beside its view (the same men in the same order as `Sim::marines`):
- `soldier: Option<Soldier>`, `Soldier { source: PoseSource }`: ngc-infantry's `RichMarine::pose_source()`
  (CDX-20261114-037: the soldier's pose with the rifleman's weapon pose applied, `source.pose` with the poser's keys,
  and `source.weapon`, the carrier's draw key), taken for a man on the rich branch of CDX-032 (`u.mar.richOn`, his body
  alive, and able or walking wounded: `crawl.walk`) whose unit is within `POSE_R` = 150 m of the listener. **The
  gate:** the source draws the full soldier within 140 m of the camera (CDX-033) and the rich pose is read only by the
  full soldier (the lite figure is posed from `body`), so 140 m is the source's own bound; 10 m more because the
  program draws the snapshot a step late with the frame's camera, so a man the camera closes on between the step and
  the frame still has his pose. In practice the rich branch is the gate: groundsim's `richLod` keeps `richOn` only
  within 120 m of the same listener (144 m once on) in the same step, so every man on it is inside 150 m.
- The rest of what a program draws a Marine from (CDX-032), each from the ground war's unit: `at` (`u.x, u.y, u.z`: the
  centre of the source's cull, 520 m, and full-soldier, 140 m, tests; he is drawn at `body`'s place or his
  carrier's), `seed` (`u.mar.seed`: camo `seed % 5 == 4` og107, the full soldier's seed + 1), `rich_on`
  (`u.mar.richOn`), `laws` (`u.mar.laws`: the LAW drawn when `ai.fire == "law"` and laws > 0), `thr` (`u.mar.thr`:
  the throw's phase, progress, gone), `cas` (`u.cas`: `carry` the carrier's id), `crawl` (`u.crawl`: `walk`),
  `fired_t` (`u.firedT`: the cheap branch's ADS under 1.5 s). Already there: `body` (alive, able, stance and its
  blend, gait, speed, place, yaw), `ai` (fire, aim, state), `alive` (`u.alive`), `evac`, `role`, `side`; the war
  time is `Snapshot::time`. `Snapshot::ear`: the listener the gate measured from. Not the war's (the program's):
  fog visibility, `hidden`, the player's `viewAt` (the carried override when he carries a man).

**What a program does with a snapshot's Marine** (for the program's agent; CDX-032 and -037 are the full binding):
1. Cull: shown if `|at - camera| < 520`, side 1 or fog-visible, not hidden; full soldier if under 140 m, else lite
   (`Figure::pose_lite` from `body`). Keep one retained figure per `id` (built lazily, `seed`).
2. Carried: `cas.carry` names a carrier who is in the snapshot and `alive`: place the wrapper off the carrier's body
   (CDX-032 item 1's formula), pose stand / down, skip the rest.
3. Rich: `soldier` is Some (it is Some exactly on the rich branch inside the gate): clone `source.pose`, set
   `down` false, lay the care look (`thr`, `ai.state` carrying / dragging / treating, with `Snapshot::time`) and the
   LAW intent (`ai.fire == "law" && laws > 0`: draw key M72A2, `cls` "law" when `source.weapon` is not M72A2); else
   draw key `source.weapon`, changing the skeleton's weapon only when it changes; `pose_skeleton`.
4. Cheap / casualty / dead: from `body`, `ai`, `fired_t`, `laws`, `crawl` (CDX-032 item 3; `stance_t` NaN read as
   1 for the poser only); a dead man posed once and kept.
5. A round of the player's: `f.now.ground_hits(a, b)` (every unit it enters, in the source's order: take the
   first strictly nearest against the rest of the world); `volume.hit` for the part; the damage by
   `WarThread::hit_ground_unit`.
6. Between snapshots: place by `thread::matched` on `id` and lerp `body`'s place and yaw; the pose is the newer
   snapshot's (the poser keeps its own clocks).

**Checked** (tests/soldier.rs, through `WarThread`, seed 4, the listener 60 m from the busiest fight; the war held at
each step): at every held step the snapshot's payload equals `Sim::marine_rich(id).pose_source()` read by a call
at that same step, and every other new field the ground war's own: 83,144 Marine readings over the held steps, 1,200
steps from the first rich man (906 s), 12,000 payloads equal, at most 10 at once; no payload off the rich branch or beyond `POSE_R`, none
missing on it; a payload sent to another thread comes back equal; the listener moved far away: in the next step the 10
men keep their rich models and no Marine has a payload.

**What it costs** (examples/snapcost.rs, release, each step the lowest of two runs; "posed": men with a payload; the
read now clones each payload as a program does for its overlays):
| war | posed (mean / most) | build: mean | median | p99 | worst | read: mean | median | p99 | worst |
|---|---|---|---|---|---|---|---|---|---|
| seed 4 at a battle, before (load 1.47 / 2.27 / 2.77 -> 1.27 / 2.08 / 2.67) | - | 0.0355 ms | 0.0354 | 0.0433 | 0.059 ms | 0.0053 ms | 0.0053 | 0.0059 | 0.008 ms |
| seed 4 at a battle, after (load 1.17 / 1.40 / 2.20 -> 2.21 / 1.62 / 2.23) | 10.0 / 10 | 0.0644 ms | 0.0639 | 0.0802 | 0.114 ms | 0.0124 ms | 0.0124 | 0.0140 | 0.023 ms |
| seed 4 far, after | 0 / 0 | 0.0087 ms | 0.0091 | 0.0177 | 0.026 ms | 0.0021 ms | 0.0022 | 0.0042 | 0.005 ms |
About 2.9 us a posed man on the war's thread (Sol's extract 1.8 us; the rest is the owned JSON moved into the snapshot
and the gate), 0.7 us on the program's to clone it: under the brief's 0.1 ms mean with ten men (the source's cap is
14: about 0.076 ms).

## The thread's clock when the war cannot keep up; a WASP with a target (sim4, goal 3)

tests/clock.rs (the two tests one at a time):
- `a_war_too_slow_for_its_clock_runs_slow`: seed 4 against a clock at 1000x (a step due every 17 us, which no step
  makes), held at 0 and released for 1,800 steps: 1,800 steps counted, the war's time exactly 1,800 dt (none skipped
  or lengthened); every round at most the catch-up's five steps (385 snapshots); 349 slow-downs; the war 30.0 s
  against 86 s of its clock, behind by `slow_s` = 55.4 s; and the identity the module doc states holds to the clock's
  start: (the last running snapshot's `due` - the release) x rate = the war's time + `slow_s` (the clock's start 0.029
  ms after the release call).
- `a_stalled_war_catches_up_then_runs_slow`: seed 4 at the game's rate; a call on the war's thread sleeps 45 ms (1.7
  to 2.7 steps behind): caught up at once (a round of more than one step), no slow-down; then 250 ms (15 steps): one
  slow-down, the clock moved on by 0.168 s (15 steps less the five caught up), no step skipped; over the whole run each
  snapshot's `due` minus the first's equals the war's time between them plus what the clock was moved on by (to
  1e-6 s), and the test's own wall clock agrees within three steps (1.500 s of war in 1.668 s).
- (Load: the 45 ms stall leaves 38 ms before the catch-up's five steps run out; a machine that stalls the war's thread
  that much more at that moment fails the "no slow-down" assertion, and says so.)

tests/rotaryview.rs `a_wasp_with_a_target_aims_at_it`: SIM MODE's war with a player flown 100 m off (and 20 m above)
the first WASP up, kept there each step: inside 170 m rotary.js's retarget takes the player; from 3 s on, 601 WASP
views over 20 s have the player for target, and each `aim` is exactly his place less the WASP's body. Found in the
port (not a defect of the view): a WASP whose war target is an island is handed `{x, y, z}` NaN (the JS hands the
island object, which has no x / y / z), so its `aim` is NaN in all three: a program must treat a non-finite `aim`
as no aim (the view passes it as the war has it; not reached in these runs).

## A round against the snapshot (sim4, goal 4)

The Marine on foot fires at the war's men; through the thread `ground_hits` answers a step late. Now a program tests
the round against the snapshot in its own frame: `Snapshot::ground_hits(a, b) -> Vec<(u64, f64, bool)>` is
`Sim::ground_hits` (marine.js 107-112: `GS.unitT` over `GS.units`) on the snapshot's data: every ground war unit the
segment enters, in the ground war's order (`order`; the source keeps the first strictly nearest), with the source's
filter (the dead but for a strider; a Marine taken away by a casevac) and broad phase (more than the segment's length
+ 8 m off in x or z), pad 0. What the snapshot carries for it:
- **The Marines**: `snap::Marine::volume`: ngc-infantry's `HitVolume` (CDX-20261114-040, 63b2e20a, merged here with
  ngc/native 83704a64): 48 bytes, `Copy + Send`, built on the war's thread for every Marine (not only the posed ones:
  the source tests every man along the shot) from `body` (`x, y, z, yaw, stance_from, stance_to, stance_t, able`;
  `MarBody` is cloned, so a NaN stance clock stays NaN). `volume.hit(a, b, pad)` gives the point and the body part
  (head, thorax, stomach, armL/R, legL/R) with t.
- **The machines**: ngc-war `groundsim::HitShape` (`StriderUp`, `StriderDown`: `unitT`'s cylinders; `Box`: the hover
  tank's and the MBT's turned box) and `GroundSim::hit_shape(k)` (None for a Marine), taken as `unitT` computes its
  numbers before the pad; `HitShape::seg_t(a, b, pad)` adds the pad in `unitT`'s order. `unit_t` itself is unchanged.
  `snap::Machine::shape`, `snap::Machine::order`, `snap::Marine::order` (the index in `GS.units` at the step).
- **Checked** (tests/hits.rs, seed 4 beside the fights for 20 minutes, a snapshot every 30 steps, each against the
  war at that step): 1,998,816 segments against 38,802 standing striders and 2,840 boxes (pad 0 and 0.05; 267,494
  hits) and 5,285,088 against the Marines (285,496 hits): every t bit-identical to `unit_t`, and `volume.hit`'s t
  the same; 151,748 rays from the listener through each unit and on: `Snapshot::ground_hits` equals
  `Sim::ground_hits` list for list (152,951 hits, ids, t bit for bit, the Marine flag). Not reached in these runs: a
  strider down, a stance clock NaN (Sol's fixture covers the NaN clock: 810 clocks exact).
- For the program: on a hit, the war's damage is still the war's: `WarThread::hit_ground_unit(id, round, at, dir)`
  (answered a step later); the snapshot's answer is exact at the snapshot's step, which the program draws a step late:
  a man may have moved up to a step's walk (about 6 cm running) since.

## The end of sim4 (goal 5)

`node tools/golden/all.mjs war/` (on 0f14b843, with the merge of 83704a64 made during its run: the merge touches no
war exporter, no `game/js`, no `tools/golden/lib.mjs` or `all.mjs`): 30/30 exporters deterministic, 32 golden files,
21 min 37 s (load average 6-9: other agents' builds); nothing modified in `native/golden`.

The whole `cargo test -j 6` on the merged tree with sim4: 712 passed, 0 failed, 3 ignored (10 min 41 s, load 7-10).

**The step on the merged tree** (83704a64 brings Sol's rich-Marine cost pass, so goal 1's "before" moved; "before" is
this tree with groundwar/marines.rs as it was at 348e3eb2, "after" as it is; load average 7.97 / 7.24 / 7.46 ->
7.21 / 7.26 / 7.43 before, 7.43 / 7.30 / 7.45 -> 6.04 / 6.88 / 7.28 after):
| run | mean | median | p99 | p99.9 | worst | steps over 2 ms | care: rich in | rich out | rich Marines | digest, dice |
|---|---|---|---|---|---|---|---|---|---|---|
| seed 4 at a battle, before | 1.973 ms | 1.767 | 3.037 | 3.479 | 4.67 ms | 2041 of 5143 | 0.235 | 0.219 | 0.626 | 506fe49205764b09, 1085673 |
| seed 4 at a battle, after | 1.448 ms | 1.372 | 2.112 | 2.737 | 3.37 ms | 150 of 5143 | 0.017 | 0.012 | 0.599 | 506fe49205764b09, 1085673 |
| seed 21 at a battle, before | 2.557 ms | 2.276 | 5.479 | 6.440 | 7.64 ms | 8076 of 12266 | 0.342 | 0.307 | 0.770 | a7de5df1da3710c8, 1205000 |
| seed 21 at a battle, after | 1.725 ms | 1.638 | 2.674 | 2.856 | 3.94 ms | 3049 of 12266 | 0.022 | 0.015 | 0.713 | a7de5df1da3710c8, 1205000 |

**The snapshot with the hit volumes** (examples/snapcost.rs, load 6.04 / 6.85 / 7.26 -> 4.98 / 6.48 / 7.11): at a battle
build 0.0653 ms mean (p99 0.0793, worst 0.096; 10 posed men, 71 volumes), read 0.0126 ms; far 0.0094 / 0.0023 ms.
Under the brief's 0.1 ms. (`Snapshot::ground_hits`'s own cost a call is not measured; it is a scan of the
Marines and machines, ~110 at a battle, with Sol's 0.08 us a volume query.)

## The soak (sim5, goal 1)

`cargo run --release -j 4 -p ngc-sim --example soak -- <seeds> <minutes> [--scale source|real|both] [--terrain
source|native] [--threads N] [--check S] [--ear x,y,z] [--sim]` (examples/soak.rs): each seed's war on the program's
options (`war.rs` `build`: `headless: false, telemetry: false, strike_wing: true, world_ahead: Some(WORLD_AHEAD)`, the
scale and the ground given; `Player::none()`, 60 steps a second, SIM MODE's far ear unless `--ear`) to its end or the
time limit; `check::sanity` and `check::runaways` every `--check` steps; a panic caught with seed, war time, step,
message and place (`SOAK_BT=1`: its backtrace) and the command that reproduces it; a markdown table, then the losses by
cause (the kill table's line) for each war. A war is a function of seed, scale and ground with `Player::none()`: the
repro column is the whole state needed (a snapshot of the war is not serialisable, so the fastest repro is the run).

**The faults the first soak found (sim5's predecessor session, 2026-11-14; the table of that run was not written down
and is lost with the scratchpad):** three panics, on seeds 2, 24 and 20 (Source scale; which seed found F2 and F3 is not
recorded). All three are the port's: the JS's war limps on through the same state (its objects outlive their lists).
- **F1** ngc-air airwar.rs `contact` ("contact … not in W.units nor W.proj", seed 2 at 759.85 s, step 45592): ngc-war
  awwar.rs `AwHooks::aam_id(i)` named a pilot's threat missile by its index in `W.proj` (2^40 + i); when a missile left
  `W.proj` the index named another or none. The JS's pilot holds the object (`PL.threat`). Cure (parity): identity by
  `Proj::id`, a missile gone this step kept readable (`War::aams_gone`, `AirState::held_aams` / `held_threats`); golden
  `air/airthreat.json` (tools/golden/air/airthreat.mjs), test `a_threat_gone` (8309d042).
- **F2** host.rs `deck_place`: the deck queue's onSpot callback reached for the deck the host had lent out. Cure: the
  deck lent to the callbacks (ngc-naval `DeckHooks::seen`) (8309d042).
- **F3** groundsim.rs `place`: a buddy dragging a man a casevac had flown out (gone from `GS.units`). Cure: `place_gone`
  on his care record, as the JS writes to the object it holds (8309d042).

**F4, found by goal 3's hit table, not by the soak (no panic: a silent parity fault), cured here:** a ship of the
native war had **no gun mounts**. war.js `makeShip` keeps them on the war's unit (`u.guns = m.guns.map(..)`, each with
its defence unit); ngc-naval's `Navy::make_ship` keeps them on its `NavalShip` and attaches their defence units to
`W.defence`, but nothing put them on the war's `Unit::guns`, which is what `hitTest` tests first, what `damage` flattens
(`GUN DESTROYED`, 300 points, the 45 s rebuild) and what the ships' phase runs each defence unit from. So the
ALBATROSS's Phalanx and Sea Sparrows never fired and no mount was ever struck. The JS (scratch `sim5/jsguns.mjs`:
`runWar` seed 4 to 900 s, SIM MODE): the carriers 4 mounts each, a freighter 1, a battleship 4; rounds fired `ciws 1`:
75, `flak 1`: 19, `aam 1`: 5, `bomb 1`: 8, `aam 2`: 2. The native war before the cure (program's options, seed 4, 15
min): every ship `guns []`; rounds `bomb 1`: 14, `aam 2`: 2 and no `ciws` or `flak`; after: `ciws 1`: 95, `flak 1`: 2,
`b 1`: 5, and tests/warhits.rs strikes 18,422 mount points (0 before). Cure (parity): ngc-sim host.rs `make_ship` puts
the naval port's mounts on the war's unit with their defence units' ids (`W.next_def` onward, in the guns' order, as
`DefenceYard` attached them). No golden caught it: the war's goldens load `u.guns` from the JS's state, and the host has
no JS tape. **Every war result measured before this commit (the soak's ends, the cost benches, real scale's thirty
minutes in native-scale.md) was a war with unarmed ships: rerun them.**

**F5, found by the modes' test of `snap::Ship::tower` (no panic: a silent parity fault), cured after the first soak
below:** a ship's **dimensions** were not on the war's unit either. war.js `makeShip` gives `u.dims` (CARRIER `{ L: 120,
W: 28, DECK: 8, TOWER_X: 10.5, TOWER_Z: 6, TOWER_H: 17 }`, the builders' own for the others); ngc-naval's
`make_ship` set only `dims_l`, so `dims_w` and `dims_deck` stayed 0 and `tower` None: `hitTest` tested every hull as a
box of no width whose top was 3 m above the waterline (a round had to pass within its pad, 0.25-0.6 m, of the keel
line), a carrier's island was never struck (its test reads `NaN`), and `blast` measured a ship's distance from a box
of no width. Rounds still hit a ship landing on her deck (`ship_at`, the naval port's own deck). Cure (parity): host.rs
`make_ship` puts `parts.dims`' beam, deck and island on the war's unit. **The soak's first table below ran with F4
cured and F5 not: it is superseded by the second.**

**F6, found by the soak after F5 (seed 25, Real, panic at 1,770.37 s, step 106,223: `Option::unwrap()` on None at
groundsim.rs `care_carry`, "let mk = self.ix(mid).unwrap()"):** F3's twin. Field care's fireman's carry moves a
casualty onto his carrier (groundsim.js `carry(u, m, from)`: `GS.place(u, m.x, m.z, m.yaw)`); when the *carrier* (or
`from`, the man who puts him down) has been flown out by a casevac, the JS reads the object's last place and goes on;
the port looked the carrier up in `GS.units` and panicked. The port's (the JS limps on, by its code: it holds the
object). Cure (parity): marines.rs `carry` reads a gone carrier's last place from his care record (as F3's `at`
does) and places the man with the host's `GS.place`. Proof: `soak 25 31 --scale real` runs to 31 min clean (it panicked at 29.5).

**The soak after F5 (2026-11-17, d2105451: F4, F5, the modes' requests uncalled; `soak 1-40 30 --scale both --threads 4`, the source ground, the far ear; 967 s wall, load 8.1 -> 4.5): 80 wars, 1 panicked (F6 below), 0 with a check's finding.** Source: 37 running at 30 min, 3 lost (OUR CARRIER WAS SUNK at 17.4, 23.0, 26.3 min: seeds 20, 38, 35). Real: 37 running, **2 won (ENEMY CARRIER SUNK at 23.8 and 27.0 min: seeds 15, 22)**, 1 panic (seed 25 at 1,770.37 s). Units lost: Source blue 1,651 / red 3,378; Real blue 1,590 / red 4,024.

| scale | side lost | the causes, all forty seeds (the kill table's lines summed) |
|---|---|---|
| Source | blue | 1,147 none, 555 ground:needle, 435 sam, 364 ground:xm7, 230 aam, 126 crash, 112 ground, 94 ground:mg, 34 flak, 25 b, 10 ground:coil120, 7 ground:m60, 2 ciws, 1 ground:mbt120 |
| Source | red | 1,247 ciws, 1,071 none, 910 sam, 651 ground:m16, 84 bomb, 47 b, 32 ground:m203, 30 ground:law, 15 aam, 12 flak |
| Real | blue | 1,313 none, 633 sam, 473 ground:needle, 189 crash, 187 ground:xm7, 107 aam, 105 ground, 46 flak, 27 ground:mg, 12 ground:coil120, 8 b, 3 ciws, 1 each ground:mbt120, mbt125, m60 |
| Real | red | 2,023 ciws, 1,707 none, 308 ground:m16, 195 sam, 62 bomb, 47 b, 17 ground:law, 13 ground:m203, 9 aam |

No loss in 80 wars is put down to `jb`, the AI F-14As' and the strike Hornets' cannon (nor in the first soak): the jets' guns kill nothing in the war on either scale; the Hornets' bombs and the ALBATROSS's Phalanx and Sea Sparrows do red's killing from the sea. On Real the Phalanx's share rises from 1,247 to 2,023.

| seed | scale | end | steps | dice | lost blue / red | standing blue / red, owners | checks | wall s | repro |
|---|---|---|---|---|---|---|---|---|---|
| 1 | source | running at 30.0 min | 108001 | 2563734 | 56 / 86 | 8 / 39, 12222121222112221 | 180 clean | 77 |  |
| 2 | source | running at 30.0 min | 108001 | 1627255 | 26 / 87 | 1 / 44, 12222122222222222 | 180 clean | 40 |  |
| 3 | source | running at 30.0 min | 108001 | 3405828 | 56 / 99 | 9 / 31, 12222120222121121 | 180 clean | 66 |  |
| 4 | source | running at 30.0 min | 108001 | 2500069 | 46 / 90 | 8 / 36, 12222122212112221 | 180 clean | 60 |  |
| 5 | source | running at 30.0 min | 108001 | 2325615 | 35 / 80 | 17 / 27, 12222122212211121 | 180 clean | 58 |  |
| 6 | source | running at 30.0 min | 108001 | 1792479 | 24 / 78 | 5 / 32, 12222122222222221 | 180 clean | 34 |  |
| 7 | source | running at 30.0 min | 108001 | 2185323 | 43 / 90 | 7 / 37, 12222121222121221 | 180 clean | 63 |  |
| 8 | source | running at 30.0 min | 108001 | 2023761 | 41 / 95 | 4 / 42, 12222122222221221 | 180 clean | 47 |  |
| 9 | source | running at 30.0 min | 108001 | 2804166 | 60 / 98 | 12 / 32, 12222120222121121 | 180 clean | 78 |  |
| 10 | source | running at 30.0 min | 108001 | 2088231 | 34 / 98 | 3 / 35, 12222122212222221 | 180 clean | 42 |  |
| 11 | source | running at 30.0 min | 108001 | 1678077 | 28 / 86 | 2 / 45, 12222122222222221 | 180 clean | 42 |  |
| 12 | source | running at 30.0 min | 108001 | 2153134 | 54 / 115 | 12 / 34, 12222121212222121 | 180 clean | 57 |  |
| 13 | source | running at 30.0 min | 108001 | 2552497 | 35 / 84 | 3 / 39, 12222120222222221 | 180 clean | 44 |  |
| 14 | source | running at 30.0 min | 108001 | 2029683 | 32 / 90 | 4 / 36, 12222122212222221 | 180 clean | 35 |  |
| 15 | source | running at 30.0 min | 108001 | 2671650 | 43 / 89 | 14 / 32, 12222121212121221 | 180 clean | 56 |  |
| 16 | source | running at 30.0 min | 108001 | 2304162 | 51 / 80 | 9 / 31, 12222121222222121 | 180 clean | 55 |  |
| 17 | source | running at 30.0 min | 108001 | 3234643 | 38 / 91 | 10 / 36, 12222120222121221 | 180 clean | 52 |  |
| 18 | source | running at 30.0 min | 108001 | 1925614 | 39 / 81 | 3 / 40, 12222122222221221 | 180 clean | 41 |  |
| 19 | source | running at 30.0 min | 108001 | 2444181 | 50 / 81 | 16 / 42, 12222121212112121 | 180 clean | 64 |  |
| 20 | source | lose (OUR CARRIER WAS SUNK) at 17.4 min | 62490 | 1303276 | 29 / 28 | 9 / 27, 12222120212011121 | 104 clean | 17 |  |
| 21 | source | running at 30.0 min | 108001 | 2033898 | 34 / 92 | 3 / 34, 12222122212222221 | 180 clean | 34 |  |
| 22 | source | running at 30.0 min | 108001 | 2414815 | 58 / 72 | 10 / 34, 12222121222121121 | 180 clean | 57 |  |
| 23 | source | running at 30.0 min | 108001 | 2273875 | 48 / 91 | 3 / 35, 12222120222222221 | 180 clean | 52 |  |
| 24 | source | running at 30.0 min | 108001 | 2178173 | 39 / 89 | 3 / 36, 12222122222221221 | 180 clean | 39 |  |
| 25 | source | running at 30.0 min | 108001 | 2429120 | 33 / 71 | 5 / 46, 12222122222212221 | 180 clean | 38 |  |
| 26 | source | running at 30.0 min | 108001 | 1877052 | 33 / 82 | 4 / 37, 12222122212222221 | 180 clean | 33 |  |
| 27 | source | running at 30.0 min | 108001 | 2210891 | 41 / 90 | 3 / 40, 12222120222221221 | 180 clean | 43 |  |
| 28 | source | running at 30.0 min | 108001 | 2115545 | 45 / 72 | 6 / 36, 12222121222121222 | 180 clean | 47 |  |
| 29 | source | running at 30.0 min | 108001 | 2358598 | 37 / 79 | 3 / 38, 12222120222221221 | 180 clean | 41 |  |
| 30 | source | running at 30.0 min | 108001 | 2319294 | 50 / 94 | 5 / 32, 12222120222021121 | 180 clean | 44 |  |
| 31 | source | running at 30.0 min | 108001 | 2232409 | 41 / 85 | 1 / 36, 12222120222222222 | 180 clean | 41 |  |
| 32 | source | running at 30.0 min | 108001 | 2390598 | 48 / 82 | 3 / 38, 12222120222222221 | 180 clean | 45 |  |
| 33 | source | running at 30.0 min | 108001 | 2218737 | 52 / 94 | 4 / 32, 12222120222022121 | 180 clean | 45 |  |
| 34 | source | running at 30.0 min | 108001 | 1968913 | 34 / 92 | 4 / 34, 12222122212222221 | 180 clean | 34 |  |
| 35 | source | lose (OUR CARRIER WAS SUNK) at 26.3 min | 94708 | 2248625 | 37 / 69 | 13 / 32, 12222121222212121 | 157 clean | 46 |  |
| 36 | source | running at 30.0 min | 108001 | 2405079 | 42 / 85 | 8 / 39, 12222121222121221 | 180 clean | 52 |  |
| 37 | source | running at 30.0 min | 108001 | 2212334 | 42 / 89 | 8 / 37, 12222122222121221 | 180 clean | 48 |  |
| 38 | source | lose (OUR CARRIER WAS SUNK) at 23.0 min | 82709 | 1694742 | 42 / 54 | 9 / 32, 12222120212221121 | 137 clean | 32 |  |
| 39 | source | running at 30.0 min | 108001 | 2090894 | 41 / 85 | 3 / 37, 12222122222222221 | 180 clean | 43 |  |
| 40 | source | running at 30.0 min | 108001 | 2159617 | 34 / 85 | 2 / 40, 12222120222222221 | 180 clean | 39 |  |
| 1 | real | running at 30.0 min | 108001 | 1827471 | 38 / 96 | 3 / 29, 12222120222222121 | 180 clean | 36 |  |
| 2 | real | running at 30.0 min | 108001 | 2766063 | 47 / 108 | 6 / 27, 12222120222011121 | 180 clean | 46 |  |
| 3 | real | running at 30.0 min | 108001 | 2060884 | 40 / 87 | 3 / 34, 12222122222021221 | 180 clean | 42 |  |
| 4 | real | running at 30.0 min | 108001 | 1795093 | 39 / 93 | 4 / 35, 12222120212222221 | 180 clean | 38 |  |
| 5 | real | running at 30.0 min | 108001 | 1960540 | 27 / 49 | 16 / 23, 12222121212112121 | 180 clean | 56 |  |
| 6 | real | running at 30.0 min | 108001 | 1802723 | 28 / 87 | 3 / 38, 12222120222212221 | 180 clean | 32 |  |
| 7 | real | running at 30.0 min | 108001 | 2329805 | 29 / 125 | 2 / 28, 12222122222222221 | 180 clean | 43 |  |
| 8 | real | running at 30.0 min | 108001 | 2654408 | 39 / 130 | 4 / 23, 12222120212022221 | 180 clean | 55 |  |
| 9 | real | running at 30.0 min | 108001 | 2272725 | 43 / 103 | 3 / 30, 12222120212022221 | 180 clean | 50 |  |
| 10 | real | running at 30.0 min | 108001 | 2602094 | 40 / 131 | 5 / 18, 12222120212020101 | 180 clean | 45 |  |
| 11 | real | running at 30.0 min | 108001 | 2306138 | 36 / 96 | 6 / 30, 12222120222020121 | 180 clean | 46 |  |
| 12 | real | running at 30.0 min | 108001 | 2266571 | 52 / 106 | 13 / 24, 12222121212021121 | 180 clean | 57 |  |
| 13 | real | running at 30.0 min | 108001 | 2722941 | 44 / 126 | 8 / 19, 12222120222012121 | 180 clean | 61 |  |
| 14 | real | running at 30.0 min | 108001 | 2222546 | 26 / 92 | 7 / 25, 12222120212022221 | 180 clean | 39 |  |
| 15 | real | win (ENEMY CARRIER SUNK) at 23.8 min | 85571 | 1952648 | 28 / 98 | 12 / 15, 12222121212111101 | 142 clean | 41 |  |
| 16 | real | running at 30.0 min | 108001 | 2517328 | 44 / 74 | 10 / 23, 12222121212012121 | 180 clean | 60 |  |
| 17 | real | running at 30.0 min | 108001 | 2365482 | 52 / 112 | 12 / 15, 12222121212011201 | 180 clean | 58 |  |
| 18 | real | running at 30.0 min | 108001 | 2462750 | 43 / 102 | 9 / 29, 12222121022111121 | 180 clean | 57 |  |
| 19 | real | running at 30.0 min | 108001 | 2134644 | 55 / 84 | 10 / 33, 12222120212111101 | 180 clean | 45 |  |
| 20 | real | running at 30.0 min | 108001 | 1896890 | 28 / 81 | 2 / 36, 12222122222222221 | 180 clean | 36 |  |
| 21 | real | running at 30.0 min | 108001 | 1692936 | 34 / 134 | 3 / 21, 12222120212020201 | 180 clean | 36 |  |
| 22 | real | win (ENEMY CARRIER SUNK) at 27.0 min | 97110 | 1973272 | 30 / 97 | 4 / 25, 12222120212210221 | 161 clean | 35 |  |
| 23 | real | running at 30.0 min | 108001 | 2331072 | 36 / 118 | 9 / 24, 12222121222111221 | 180 clean | 48 |  |
| 24 | real | running at 30.0 min | 108001 | 2323451 | 55 / 99 | 2 / 32, 12222120212222221 | 180 clean | 46 |  |
| 25 | real | PANIC at 1770.37 s (step 106223): called `Option::unwrap()` on a `None` value @ crates/ngc-war/src/groundwar/groundsim.rs:3884 | 106222 | 2073964 | 30 / 85 | 8 / 32, 12222120212212221 | 177 clean | 45 | `soak 25 29.52 --scale real --terrain source` |
| 26 | real | running at 30.0 min | 108001 | 1970463 | 33 / 106 | 4 / 23, 12222120212222221 | 180 clean | 38 |  |
| 27 | real | running at 30.0 min | 108001 | 2490009 | 46 / 111 | 4 / 25, 12222120222021221 | 180 clean | 46 |  |
| 28 | real | running at 30.0 min | 108001 | 2289195 | 47 / 99 | 3 / 32, 12222120222221221 | 180 clean | 47 |  |
| 29 | real | running at 30.0 min | 108001 | 3340578 | 46 / 98 | 13 / 28, 12222121222111121 | 180 clean | 62 |  |
| 30 | real | running at 30.0 min | 108001 | 2667041 | 38 / 103 | 10 / 35, 12222121222122121 | 180 clean | 63 |  |
| 31 | real | running at 30.0 min | 108001 | 4066017 | 44 / 97 | 7 / 37, 12222120222112121 | 180 clean | 54 |  |
| 32 | real | running at 30.0 min | 108001 | 2189811 | 46 / 84 | 3 / 42, 12222120222222221 | 180 clean | 50 |  |
| 33 | real | running at 30.0 min | 108001 | 2424301 | 50 / 102 | 3 / 35, 12222121222222221 | 180 clean | 52 |  |
| 34 | real | running at 30.0 min | 108001 | 2219853 | 46 / 118 | 14 / 17, 12222120212111101 | 180 clean | 48 |  |
| 35 | real | running at 30.0 min | 108001 | 2329869 | 42 / 91 | 6 / 20, 12222120222021121 | 180 clean | 51 |  |
| 36 | real | running at 30.0 min | 108001 | 2085766 | 39 / 105 | 2 / 25, 12222120222022221 | 180 clean | 44 |  |
| 37 | real | running at 30.0 min | 108001 | 2291478 | 27 / 124 | 3 / 32, 12222122222222221 | 180 clean | 42 |  |
| 38 | real | running at 30.0 min | 108001 | 1883156 | 27 / 77 | 16 / 18, 12222121112011101 | 180 clean | 51 |  |
| 39 | real | running at 30.0 min | 108001 | 2006512 | 42 / 83 | 8 / 44, 12222121222121221 | 180 clean | 54 |  |
| 40 | real | running at 30.0 min | 108001 | 3448201 | 54 / 113 | 5 / 30, 12222120222021221 | 180 clean | 52 |  |

**Superseded (ran before F5):** **The soak after the cures (2026-11-17, the tree of 6ef3295a plus the modes' requests R1-R7 uncalled; `soak 1-40 30 --scale both --threads 4`, the source ground, the far ear; 1,074 s wall, load 5.5 -> 3.6): 80 wars, 0 panicked, 0 with a check's finding.** Source: 37 running at 30 min, 3 lost (OUR CARRIER WAS SUNK at 26.3, 27.9, 28.2 min: seeds 10, 33, 29); Real: 40 running at 30 min. Units lost (the war's, all 40 seeds): Source blue 1,554 / red 3,322; Real blue 1,715 / red 4,357.

Losses by cause, all forty seeds (the kill table's lines summed; `ground:<ammo>` the ground war's rounds; `?` was a blast with no cause named: the rotary module's, an aircraft falling in, the ground war's blasts on the war's units: named `rotary`, `crash`, `ground` after this run):

| scale | side lost | none | the largest causes |
|---|---|---|---|
| Source | blue | 1,123 | ground:needle 501, ground:xm7 435, sam 406, aam 234, ? 86, ground 73, ground:mg 60, crash 48, flak 35, b 33 |
| Source | red | 1,058 | ciws 1,302, sam 845, ground:m16 506, bomb 68, ground:law 32, b 28, ground:m203 26, flak 17 |
| Real | blue | 1,511 | ground:needle 567, sam 476, ground:xm7 193, crash 151, aam 141, ? 105, ground 72, ground:mg 42, flak 41 |
| Real | red | 1,637 | ciws 2,449, ground:m16 419, sam 178, b 61, bomb 40, ground:m203 24, ground:law 19 |

On Real the carrier survives every one of the forty wars to 30 min (three lost on Source) and the ALBATROSS's Phalanx is red's first killer (2,449 against 1,302 on Source; why it nearly doubles was not traced).

| seed | scale | end | steps | dice | lost blue / red | standing blue / red, owners | checks | wall s | repro |
|---|---|---|---|---|---|---|---|---|---|
| 1 | source | running at 30.0 min | 108001 | 2282466 | 44 / 82 | 8 / 38, 12222121222122221 | 180 clean | 55 |  |
| 2 | source | running at 30.0 min | 108001 | 1932678 | 32 / 86 | 2 / 37, 12222120222220221 | 180 clean | 38 |  |
| 3 | source | running at 30.0 min | 108001 | 2260421 | 48 / 82 | 4 / 43, 12222120222122221 | 180 clean | 54 |  |
| 4 | source | running at 30.0 min | 108001 | 2044967 | 33 / 89 | 4 / 36, 12222122212222221 | 180 clean | 37 |  |
| 5 | source | running at 30.0 min | 108001 | 2159626 | 30 / 86 | 15 / 29, 12222122212212121 | 180 clean | 56 |  |
| 6 | source | running at 30.0 min | 108001 | 1853833 | 23 / 88 | 6 / 33, 12222122222212221 | 180 clean | 35 |  |
| 7 | source | running at 30.0 min | 108001 | 1756843 | 30 / 86 | 2 / 41, 12222122222222221 | 180 clean | 41 |  |
| 8 | source | running at 30.0 min | 108001 | 2272988 | 47 / 93 | 2 / 39, 12222120222222221 | 180 clean | 54 |  |
| 9 | source | running at 30.0 min | 108001 | 2792530 | 59 / 96 | 12 / 42, 12222121222121121 | 180 clean | 64 |  |
| 10 | source | lose (OUR CARRIER WAS SUNK) at 26.3 min | 94556 | 1738790 | 30 / 74 | 3 / 35, 12222120212222221 | 157 clean | 28 |  |
| 11 | source | running at 30.0 min | 108001 | 2283588 | 47 / 84 | 4 / 39, 12222121222122222 | 180 clean | 57 |  |
| 12 | source | running at 30.0 min | 108001 | 2197892 | 53 / 81 | 14 / 31, 12222120112212121 | 180 clean | 50 |  |
| 13 | source | running at 30.0 min | 108001 | 1586431 | 28 / 78 | 1 / 42, 12222122222222221 | 180 clean | 41 |  |
| 14 | source | running at 30.0 min | 108001 | 1936585 | 31 / 91 | 4 / 35, 12222122212222221 | 180 clean | 37 |  |
| 15 | source | running at 30.0 min | 108001 | 2062154 | 34 / 90 | 4 / 39, 12222122212222221 | 180 clean | 37 |  |
| 16 | source | running at 30.0 min | 108001 | 2200896 | 56 / 70 | 9 / 29, 12222121022221221 | 180 clean | 47 |  |
| 17 | source | running at 30.0 min | 108001 | 2026735 | 38 / 78 | 2 / 39, 12222120222222221 | 180 clean | 42 |  |
| 18 | source | running at 30.0 min | 108001 | 2677725 | 30 / 78 | 4 / 39, 12222121222221221 | 180 clean | 42 |  |
| 19 | source | running at 30.0 min | 108001 | 2889921 | 59 / 79 | 15 / 40, 12222121212011121 | 180 clean | 69 |  |
| 20 | source | running at 30.0 min | 108001 | 2617620 | 48 / 102 | 9 / 37, 12222120222112221 | 180 clean | 59 |  |
| 21 | source | running at 30.0 min | 108001 | 1995111 | 45 / 89 | 4 / 37, 12222122212222221 | 180 clean | 43 |  |
| 22 | source | running at 30.0 min | 108001 | 2265996 | 48 / 94 | 6 / 37, 12222121222122221 | 180 clean | 58 |  |
| 23 | source | running at 30.0 min | 108001 | 2298607 | 48 / 81 | 8 / 38, 12222121222122221 | 180 clean | 58 |  |
| 24 | source | running at 30.0 min | 108001 | 2265793 | 46 / 77 | 3 / 39, 12222120222221221 | 180 clean | 46 |  |
| 25 | source | running at 30.0 min | 108001 | 1899066 | 32 / 94 | 1 / 41, 12222122222222222 | 180 clean | 37 |  |
| 26 | source | running at 30.0 min | 108001 | 1879294 | 34 / 84 | 4 / 36, 12222122212222221 | 180 clean | 34 |  |
| 27 | source | running at 30.0 min | 108001 | 1701584 | 29 / 82 | 2 / 41, 12222122222222221 | 180 clean | 40 |  |
| 28 | source | running at 30.0 min | 108001 | 2390479 | 54 / 80 | 3 / 39, 12222121222222221 | 180 clean | 49 |  |
| 29 | source | lose (OUR CARRIER WAS SUNK) at 28.2 min | 101659 | 2107525 | 46 / 76 | 8 / 33, 12222121222111121 | 169 clean | 49 |  |
| 30 | source | running at 30.0 min | 108001 | 1974218 | 28 / 82 | 1 / 39, 12222122222222222 | 180 clean | 38 |  |
| 31 | source | running at 30.0 min | 108001 | 2495153 | 48 / 71 | 16 / 40, 12222121212111221 | 180 clean | 58 |  |
| 32 | source | running at 30.0 min | 108001 | 1881271 | 27 / 76 | 2 / 41, 12222122222222221 | 180 clean | 38 |  |
| 33 | source | lose (OUR CARRIER WAS SUNK) at 27.9 min | 100339 | 1742036 | 28 / 73 | 1 / 40, 12222120222220222 | 167 clean | 35 |  |
| 34 | source | running at 30.0 min | 108001 | 2003414 | 33 / 90 | 4 / 35, 12222122212222221 | 180 clean | 38 |  |
| 35 | source | running at 30.0 min | 108001 | 2477070 | 51 / 94 | 4 / 38, 12222121222122221 | 180 clean | 56 |  |
| 36 | source | running at 30.0 min | 108001 | 1824301 | 38 / 78 | 1 / 45, 12222122222222222 | 180 clean | 42 |  |
| 37 | source | running at 30.0 min | 108001 | 2075685 | 30 / 86 | 2 / 46, 12222120222222221 | 180 clean | 42 |  |
| 38 | source | running at 30.0 min | 108001 | 1834865 | 30 / 71 | 6 / 33, 12222122212222221 | 180 clean | 33 |  |
| 39 | source | running at 30.0 min | 108001 | 1748790 | 33 / 75 | 2 / 39, 12222122222222221 | 180 clean | 36 |  |
| 40 | source | running at 30.0 min | 108001 | 1810798 | 26 / 76 | 2 / 48, 12222120222222221 | 180 clean | 38 |  |
| 1 | real | running at 30.0 min | 108001 | 2250329 | 36 / 96 | 5 / 30, 12222120222220121 | 180 clean | 45 |  |
| 2 | real | running at 30.0 min | 108001 | 2982175 | 49 / 103 | 13 / 16, 12222121212121101 | 180 clean | 77 |  |
| 3 | real | running at 30.0 min | 108001 | 2361349 | 41 / 120 | 4 / 32, 12222120212220121 | 180 clean | 51 |  |
| 4 | real | running at 30.0 min | 108001 | 1666796 | 32 / 107 | 4 / 35, 12222120212222221 | 180 clean | 39 |  |
| 5 | real | running at 30.0 min | 108001 | 2081809 | 30 / 87 | 15 / 24, 12222120212211121 | 180 clean | 51 |  |
| 6 | real | running at 30.0 min | 108001 | 1810348 | 25 / 80 | 7 / 29, 12222120222212221 | 180 clean | 40 |  |
| 7 | real | running at 30.0 min | 108001 | 2559738 | 39 / 140 | 4 / 33, 12222120212222221 | 180 clean | 56 |  |
| 8 | real | running at 30.0 min | 108001 | 2593747 | 39 / 94 | 3 / 28, 12222120222220121 | 180 clean | 48 |  |
| 9 | real | running at 30.0 min | 108001 | 1826610 | 37 / 85 | 2 / 44, 12222120222222221 | 180 clean | 41 |  |
| 10 | real | running at 30.0 min | 108001 | 3014757 | 40 / 138 | 14 / 15, 12222121212121101 | 180 clean | 74 |  |
| 11 | real | running at 30.0 min | 108001 | 2705124 | 39 / 124 | 4 / 22, 12222120212220221 | 180 clean | 53 |  |
| 12 | real | running at 30.0 min | 108001 | 2216883 | 55 / 71 | 15 / 23, 12222120112011221 | 180 clean | 56 |  |
| 13 | real | running at 30.0 min | 108001 | 3019937 | 45 / 125 | 9 / 25, 12222121222112121 | 180 clean | 77 |  |
| 14 | real | running at 30.0 min | 108001 | 2562545 | 53 / 132 | 6 / 25, 12222121212022221 | 180 clean | 79 |  |
| 15 | real | running at 30.0 min | 108001 | 3457164 | 33 / 148 | 14 / 17, 12222121212111201 | 180 clean | 80 |  |
| 16 | real | running at 30.0 min | 108001 | 2202609 | 55 / 73 | 15 / 24, 12222121112121121 | 180 clean | 59 |  |
| 17 | real | running at 30.0 min | 108001 | 2342909 | 49 / 124 | 15 / 21, 12222121212111101 | 180 clean | 69 |  |
| 18 | real | running at 30.0 min | 108001 | 2348215 | 56 / 96 | 15 / 28, 12222121212011121 | 180 clean | 67 |  |
| 19 | real | running at 30.0 min | 108001 | 2289940 | 52 / 100 | 14 / 18, 12222121212111101 | 180 clean | 62 |  |
| 20 | real | running at 30.0 min | 108001 | 2139871 | 39 / 98 | 2 / 39, 12222120222222221 | 180 clean | 52 |  |
| 21 | real | running at 30.0 min | 108001 | 2139315 | 59 / 114 | 11 / 17, 12222120212111101 | 180 clean | 50 |  |
| 22 | real | running at 30.0 min | 108001 | 2910530 | 30 / 133 | 2 / 39, 12222120222222221 | 180 clean | 50 |  |
| 23 | real | running at 30.0 min | 108001 | 1952864 | 47 / 125 | 6 / 28, 12222120222211121 | 180 clean | 45 |  |
| 24 | real | running at 30.0 min | 108001 | 2351420 | 54 / 100 | 6 / 32, 12222121222121221 | 180 clean | 59 |  |
| 25 | real | running at 30.0 min | 108001 | 1812672 | 33 / 92 | 3 / 33, 12222120222220221 | 180 clean | 43 |  |
| 26 | real | running at 30.0 min | 108001 | 2669190 | 34 / 130 | 3 / 30, 12222120212222221 | 180 clean | 48 |  |
| 27 | real | running at 30.0 min | 108001 | 2275568 | 49 / 101 | 8 / 23, 12222120222011121 | 180 clean | 49 |  |
| 28 | real | running at 30.0 min | 108001 | 2056156 | 45 / 86 | 6 / 36, 12222121222211221 | 180 clean | 50 |  |
| 29 | real | running at 30.0 min | 108001 | 2380838 | 48 / 98 | 7 / 41, 12222121222121221 | 180 clean | 71 |  |
| 30 | real | running at 30.0 min | 108001 | 3981800 | 54 / 131 | 14 / 25, 12222121212011121 | 180 clean | 80 |  |
| 31 | real | running at 30.0 min | 108001 | 2522445 | 53 / 99 | 11 / 34, 12222121122011121 | 180 clean | 68 |  |
| 32 | real | running at 30.0 min | 108001 | 2828143 | 34 / 106 | 13 / 29, 12222121222111121 | 180 clean | 77 |  |
| 33 | real | running at 30.0 min | 108001 | 2229050 | 49 / 131 | 2 / 31, 12222120222222221 | 180 clean | 51 |  |
| 34 | real | running at 30.0 min | 108001 | 2602667 | 51 / 120 | 12 / 12, 12222121212011101 | 180 clean | 66 |  |
| 35 | real | running at 30.0 min | 108001 | 3125446 | 47 / 139 | 17 / 26, 12222121212121121 | 180 clean | 82 |  |
| 36 | real | running at 30.0 min | 108001 | 2552141 | 40 / 128 | 4 / 24, 12222120212222221 | 180 clean | 54 |  |
| 37 | real | running at 30.0 min | 108001 | 2408908 | 28 / 108 | 3 / 33, 12222120222220221 | 180 clean | 42 |  |
| 38 | real | running at 30.0 min | 108001 | 2688401 | 32 / 106 | 17 / 25, 12222121212111201 | 180 clean | 76 |  |
| 39 | real | running at 30.0 min | 108001 | 1660756 | 29 / 89 | 1 / 38, 12222120222222202 | 180 clean | 34 |  |
| 40 | real | running at 30.0 min | 108001 | 2542360 | 55 / 80 | 20 / 25, 12222121112211121 | 180 clean | 76 |  |

**The native ground after F5 (`soak 1-10 30 --scale both --terrain native --threads 4`, d2105451; 261 s wall): 20 wars, 0 panicked, 0 with a check's finding.** Source: 7 running at 30 min, 3 lost (OUR CARRIER WAS SUNK at 23.2, 28.5, 29.1 min: seeds 7, 2, 10); Real: 9 running, 1 won (ENEMY CARRIER SUNK at 25.5 min: seed 5).

| seed | scale | end | steps | dice | lost blue / red | standing blue / red, owners | checks | wall s | repro |
|---|---|---|---|---|---|---|---|---|---|
| 1 | source | running at 30.0 min | 108001 | 1628985 | 29 / 89 | 2 / 39, 12222120222222221 | 180 clean | 38 |  |
| 2 | source | lose (OUR CARRIER WAS SUNK) at 28.5 min | 102644 | 1769492 | 32 / 91 | 3 / 39, 12222122212222221 | 171 clean | 33 |  |
| 3 | source | running at 30.0 min | 108001 | 1719206 | 29 / 86 | 2 / 41, 12222122222222221 | 180 clean | 37 |  |
| 4 | source | running at 30.0 min | 108001 | 2081773 | 32 / 77 | 3 / 42, 12222120222222221 | 180 clean | 39 |  |
| 5 | source | running at 30.0 min | 108001 | 2151672 | 46 / 101 | 13 / 30, 12222122212222121 | 180 clean | 48 |  |
| 6 | source | running at 30.0 min | 108001 | 2079874 | 46 / 81 | 5 / 32, 12222122222212121 | 180 clean | 39 |  |
| 7 | source | lose (OUR CARRIER WAS SUNK) at 23.2 min | 83392 | 1744357 | 28 / 63 | 2 / 30, 12222120222220221 | 138 clean | 24 |  |
| 8 | source | running at 30.0 min | 108001 | 1916176 | 29 / 84 | 2 / 40, 12222122222222221 | 180 clean | 36 |  |
| 9 | source | running at 30.0 min | 108001 | 2863994 | 59 / 93 | 5 / 39, 12222120222122221 | 180 clean | 54 |  |
| 10 | source | lose (OUR CARRIER WAS SUNK) at 29.1 min | 104739 | 2341176 | 45 / 88 | 5 / 37, 12222120222122221 | 174 clean | 49 |  |
| 1 | real | running at 30.0 min | 108001 | 2579985 | 52 / 110 | 13 / 22, 12222120212121101 | 180 clean | 65 |  |
| 2 | real | running at 30.0 min | 108001 | 2453184 | 57 / 78 | 12 / 11, 12222120012011101 | 180 clean | 49 |  |
| 3 | real | running at 30.0 min | 108001 | 1909088 | 37 / 102 | 4 / 34, 12222120222021221 | 180 clean | 39 |  |
| 4 | real | running at 30.0 min | 108001 | 2224547 | 55 / 106 | 2 / 31, 12222120222212201 | 180 clean | 48 |  |
| 5 | real | win (ENEMY CARRIER SUNK) at 25.5 min | 91717 | 1761567 | 24 / 60 | 14 / 15, 12222121212111121 | 152 clean | 39 |  |
| 6 | real | running at 30.0 min | 108001 | 2215861 | 37 / 114 | 10 / 25, 12222120222211121 | 180 clean | 46 |  |
| 7 | real | running at 30.0 min | 108001 | 1856099 | 28 / 101 | 6 / 34, 12222120222212221 | 180 clean | 40 |  |
| 8 | real | running at 30.0 min | 108001 | 1795546 | 29 / 107 | 3 / 34, 12222120222212221 | 180 clean | 38 |  |
| 9 | real | running at 30.0 min | 108001 | 2082401 | 28 / 92 | 2 / 42, 12222120222222221 | 180 clean | 38 |  |
| 10 | real | running at 30.0 min | 108001 | 3019163 | 40 / 124 | 10 / 21, 12222121212112221 | 180 clean | 70 |  |

(Before F5 the same twenty wars were all running at 30 min, none panicked.)

## A war that fails stops and says so (sim5, goal 2; d402a6dd)

The test hook: **`ThreadOptions::fail_at_step: Option<u64>`**: the war's thread panics as it begins step n (1 the
first; the warp's steps counted) with the message `thread::FAIL_AT_STEP_MESSAGE` + " n". `WarThread::failed() ->
Option<String>` and **`WarThread::failure() -> Option<Failure>`** (`Failure { message, location: Option<String>, step,
time, in_call }`, its Display `failed()`'s line); the last snapshot stays readable (`frame()`, `latest()`); every call
after a failure is answered `None` at once (never hung). tests/thread.rs `a_failed_war_stops_and_says_so`,
`a_call_that_panics_fails_the_war`.

## The program's requests (sim5, goal 3)

From native-app-war.md "Requests (second pass)":
- **The MBT's type and the STRIDER's weapon**: `MachineView::mbt_type: Option<&'static str>` ("m1a2", "t90m"; `u.mbtType`)
  and `MachineView::weapon: &'static str` (`u.weaponName`: "xm7", "coil", the seized rifle; "" for the vehicles); the
  same on `snap::Machine`.
- **The shipyard's build progress**: `StructView::hull: Option<f64>` (war.js's `ud.hull.scale.y = Math.max(0.01,
  W.E.bship / 100)`; Some only for the shipyard), on `snap::Structure` too.
- **The vehicles' gunnery through the threaded host**: the calls that exist: `WarThread::hit(p, side, rad, dmg) ->
  Answer<Option<HitT>>` (the test and the damage in one call, answered at the next step), `WarThread::damage(t, dmg,
  side)`, `WarThread::blast(p, r, dmg, side)` (queued, applied before the next step), `WarThread::ground_hits`,
  `hit_ground_unit`, `foot_round_hit`. Added: **`Snapshot::hit_test(x, y, z, side, rad) -> Option<HitT>`** on
  **`Snapshot::targets: Vec<snap::HitTarget>`** (`HitTarget { t, side, body: HitBody }`, `HitBody::{Sphere, Ship,
  Struct}`, `HitTarget::table(&War)`, `HitTarget::hit`): war.js `hitTest` in the program's own frame, so that a
  round's path (vehicleguns.js, armorgunnery.js: walked in steps, each tested) is tested without waiting a step, and its
  hit handed to the war with `damage` / `blast`. tests/warhits.rs: 450 snapshots of seed 4 (15 min), 2,644,200 points
  (both sides, pads 0.25 / 0.3 / 0.6) answered as `Sim::hit_test` answers at the same step: 267,375 hits (mounts
  18,422, hulls 136, aircraft and units 75,191, structures 173,626), every answer the war's.
- **The strike Hornets' gear**: neither the JS's nor the war port's: the war's view says the gear is up. pilot.js's
  'climb' raises it (`gearCmd = 0` once `vel.y > 1.5` and 1.5 s in the state) and the port does the same:
  tests/strikegear.rs (seed 4, 12 min): RAIDER 301-304 above 150 m in 66-80 samples each, `AirView::gear` 0 in every
  one (the REAPER's too). The program's warair.rs draws `a.gear` near and the gear-up far mesh in the air; if the
  Hornets are still seen with the gear down, it is the program's side (a far mesh keyed wrong, or the look caught on
  the deck or in the pattern, where the gear is down by rule): its agent should look with the war's `AirView::gear`
  printed beside the picture.
- **The kill table by cause** (who lost what to what): `ngc_sim::kills::{KillTable, KillKey}`; **`Sim::kills() ->
  &KillTable`**, **`Snapshot::kills: Arc<KillTable>`**, `UnitLost::cause: String`, `UnitLost::by: u8`;
  `KillTable::{rows, lost(side), lost_to(side, cause), markdown(), line(), WINDOW}`. A loss is put down to the last hit
  on it within 60 s; causes: a round's kind (`b`, `ciws`, `jb`, `aam`, `rocket`, `bomb`, `shell`, `flak`), `sam`,
  `laser`, `ground`, `crash`, `player`, the ground war's ammunition (`ground:<ammo>`), `none` (no recent hit: a crash,
  ditching, fuel, the far ground war's abstract losses). It covers the war's units, ships' gun mounts (`"<ship> gun"`),
  structures (`"struct <kind>"`) and the ground war's units (`"ground <kind>"`). The war names the cause of each damage
  in **`War::cause: Option<&'static str>`** (set around the call by `updateProj` per round, the defence's
  `DefenceEnv::set_cause` for its missiles and beams, the ground war's `damage_struct` / `damage_unit`, the air war's
  crash, `Sim::damage` / `Sim::blast`), carried on **`WarFx::Hit::cause`**; nothing of the war reads it (every golden
  unchanged). tests/kills.rs. The player's own death is told by `PlayerHurt::why` / `kind` as before.

## The game modes' requests (sim5; native-modes.md "Requests for ngc-sim")

Each is a named native option: nothing of the war calls it, every digest and golden is as it was without it.
- **R1** `Sim::set_owner_lock(isl, lock)`, `WarThread::set_owner_lock`, `IslandView::locked` / `snap::Island::locked`;
  `War::locked: BTreeSet<usize>`: war.rs's capture loop skips a locked island (no cap timer, no `set_owner` of its
  own); `Sim::set_owner` still changes it.
- **R2** `Sim::set_objective(side, isl: Option<usize>)`, `WarThread::set_objective`; `War::objective: [Option<usize>;
  2]`, `War::objective_first(side, Vec<usize>)`: the TASK FORCE's `CommanderAI::pick_target` returns the objective
  while it is not blue's (not a cave); the RUNAWAY's `War::pick_expansion` returns it while it is not red's (not the
  TASK FORCE's HQ, which transports cannot take) and no landing party of theirs is on its way; both put it first among
  their own islands to reinforce (blue) or fortify (red).
- **R2 proved with the modes' own example** (`cargo run --release -p ngc-modes --example match -- advance 4 30`, the
  merged ngc-modes of db7cff1b; for the second run the example was patched for the run only, not committed: after each
  `m.step`, `sim.set_objective(1, z)` and `sim.set_objective(2, z)` with `z` the island of `m.next_zone(1)`):

  | | ALPHA (FORGE) taken | after | Marines lost (blue) | score blue / red |
  |---|---|---|---|---|
  | the mode alone (SendDrone every 300 s, the second refused: NOT ENOUGH MATERIEL) | 08:16.9 by the TASK FORCE | held to the end; BRAVO never attacked | 3 | 3,450 / 765 |
  | with R2 on both sides | **02:43.9** by the TASK FORCE | the RUNAWAY counter-attacks ALPHA and **retakes it at 25:50.7**; BRAVO never landed on | 21 | 3,382 / 1,221 |

  So the AI now fights for the chain's next zone on both sides (the first zone falls five and a half minutes sooner
  and is fought back over), but the TASK FORCE does not go on to BRAVO (CITADEL, the RUNAWAY's guarded island) in
  the 23 minutes it holds ALPHA. Not traced; the likely reason is `CommanderAI::think`'s own caution, which R2 leaves
  in place: a pick whose danger is above `(0.5 + 3 risk) x max(0.5, mix.ground)` is "hot" and no Sea Knight is sent
  (the doctrine waits for a strike to knock the guns out). A mode that wants the push regardless would need R2 to
  override that rule too (a flag on the objective: "at any danger"), which is a design choice for the modes' owner.
- **R3** `Sim::end(result, why)`, `WarThread::end`: war.js `W.end` from outside (the first end stands; the war steps
  no more).
- **R4** a program's player's rounds (`Player::fired`) are kept by id (`War::player_proj`) and named `"player"` in
  `WarFx::Hit::cause` and the kill table; `Sim::damage` / `blast` (the on-foot `foot_round_hit` included) already were.
- **R6** `Sim::add_squad(side, at, men) -> u64`, `WarThread::add_squad -> Answer<u64>`: a squad (Marines; the
  RUNAWAY's: squad.js "machine") put down at a point, walking off a 1.5 m ring, landed by the ground war on the
  island nearest the point (as `land_troops` lands the player's); the pool's handle.
- **R7** `Sim::order_free(o) -> String`, `WarThread::order_free -> Answer<String>`: the order with the TASK FORCE's
  materiel put back as it was.
- The war's third pass: **`UnitView::r` / `snap::Unit::r`** (war.js `u.r`), **`ShipView::tower` / `snap::Ship::tower`**
  (`Option<[f64; 3]>`: the carrier's island box, None for the other ships).
- The kill table's `?` (a blast with no cause) is gone: the rotary module's blasts are `"rotary"`, an aircraft falling
  in `"crash"` (update.rs), the ground war's blasts on the war's units `"ground"`.
- tests/modes.rs (one test per request).

## Real scale, what needs no new decision (sim5, goal 4)

- **The FFAR's burnout distance**: `Motor::ramp` (the thrust `accel * (1 + ramp * (2 t / burn - 1))`; 0 for a constant
  thrust: the old arithmetic exactly), `FFAR_RAMP = 0.5075`, `FFAR_ACCEL` 374.18 -> 369.63, `FFAR_K` 1.95246e-4 ->
  1.948883e-4, fitted together (rounds.rs `fit::print_fits`, three figures, three parameters) to TM 43-0001-30's
  burnout speed (599.0 m/s), burnout distance (**445.0 m**, was 527) and range at 43 deg (8,080 m; maximum range 8,186
  m). The thrust **rises** over the burn (0.49 to 1.51 times its mean): the brief asked for a front-loaded curve, but
  with the exit and burnout speeds fixed a front-loaded thrust raises the speed at every moment of the burn and
  *lengthens* the burnout distance; only a rising thrust shortens it. No published Mk 40 thrust curve was read: the
  ramp is the one linear shape that meets the sheet's three figures. Test `the_fits_hold_their_figures` holds 445 m
  to 4 m. (The program's rocket ranges on Real, native-app-rounds.md's table, move by the burn's first 445 m.)
- **Ball and tracer**: `ngc_air::rounds::tracer_every(Ball) -> Option<u64>` and `is_tracer(Ball, n) -> bool`;
  `RoundView::tracer` / `snap::Round::tracer` (true on the source rules, as the JS draws every round). The M60D's 7.62 mm
  four ball to one tracer (FM 3-22.68, 2003, ch. 1: "mixed with ball ammunition in a ratio of four ball rounds to one
  tracer round"); the M2's .50 four to one as the brief gives it, **not read** (FM 23-65, 2002, names the M17 tracer
  and gives no mix); the M61's 20 mm unknown (drawn every round). The war numbers its rounds by `Proj::id` across all
  guns: the mix holds over a fight, not round for round on one gun (a per-gun belt would need the shooter on `Proj`).
  Test `the_belts_mix_four_ball_to_one_tracer`.
- **The AI pilots' lead on Real**: `pilot::Gun::ball: Option<Ball>` (None: pilot.js's lead, the source rules; the
  AI F-14A's is `Some(M56)` on Real, `AirWar::add_escort`): the gun's lead and the 'lead' mode's steering then take
  `rounds::aim` (the M56's drop and slowing, the shooter's own velocity in the round) instead of `r / speed` and `0.5 *
  9 * tof^2`. The aim alone (ngc-air tests/lead.rs: 45 shots from 200 m/s at targets 150-380 m out, 0-20 deg off the
  nose, crossing at up to 120 m/s, each flown on the M56's ballistics; the war's 0.006 rad dispersion and the firing
  cone come on top in a war): mean miss 150 m 5.43 -> 0.08 m, 250 m 9.29 -> 0.05 m, 380 m 14.43 -> 0.10 m; **within
  3 m (a fighter's hit sphere): 9 of 45 -> 45 of 45**. pilot.js's lead leaves out the shooter's velocity that the round
  carries (`fire`: `f * speed + a.vel`): at 200 m/s behind a target at 190 m/s that alone is metres at these ranges.
  The war's hit rate (examples/rounds.rs's duel extended to the AI F-14A) waits for the rerun.
- **The squads against aircraft on Real: the rule, from the manual (proposed, not applied).** Today (scale1) a
  holding squad fires at anything of the other side, aircraft or troops, inside half its rifle's maximum effective
  range (the M16A1: 230 m; FM 1-140's rule for a sight setting). FM 44-8 Combined Arms for Air Defense (1999, ch. 5,
  `src/fm-44-8-1999`) gives small arms against aircraft their own rule: **volume fire** on command, at the target's
  **aiming point** (a hovering helicopter or one coming straight in: "slightly above" the body; a crossing helicopter:
  "one half football field in front of the nose", about 50 m; a jet: two football fields), held on that point and not
  adjusted, "until the aircraft is hit or flies out of effective range", and only at aircraft **attacking the unit**
  ("do not engage aerial platforms not attacking you except on the command of the next higher authority"); its convoy
  figure gives small arms 750 m of coverage. The rule for the war: a squad opens on an aircraft that is attacking it (it
  fired at the squad or is inbound inside the rifle's effective range: 460 m for the M193) or hovers inside it, with
  the whole squad's rate (volume fire) and the manual's aiming point as its aim error's centre (instead of the fire
  control solution scale1 gives it, which is better than a rifleman can do); troops stay at 230 m. What it would do: a
  helicopter hovering 300-460 m from a holding squad starts taking fire (today it is safe beyond 230 m). It changes how
  a landing goes on Real: it needs the wars on Real rerun beside it (held), so it is written down, not applied. It
  needs: a "fired at us" flag on the squad (the round's side and target are in `W.proj`), the aircraft's speed in
  `views`, and two figures that are judgement (the hover speed, ~5 m/s; the volume-fire rate, the squad's rifles at
  their sustained rate).
- **Wars on Real to their end, beside Source** (`soak 1-5 240 --scale both --threads 4`, 9035f6b4 with F1-F6 cured;
  2,836 s wall): 10 wars, 0 panicked, 0 check findings.

  | seed | Source: end | lost blue / red | Real: end | lost blue / red |
  |---|---|---|---|---|
  | 1 | lose (OUR CARRIER WAS SUNK) at 65.4 min | 71 / 221 | lose (OUR CARRIER WAS SUNK) at 59.8 min | 49 / 288 |
  | 2 | lose at 30.2 min | 27 / 93 | lose at 88.6 min | 127 / 388 |
  | 3 | lose at 43.3 min | 74 / 183 | lose at 133.3 min | 79 / 570 |
  | 4 | lose at 33.9 min | 50 / 108 | lose at 71.2 min | 92 / 367 |
  | 5 | lose at 51.7 min | 70 / 191 | **running at 240 min** (blue 47 standing, red 26) | 237 / 992 |

  Losses by cause (the kill table) to the end, Real: red's first killer is the ALBATROSS's Phalanx in every war (135,
  280, 399, 229, 489), then "none" (SHAHEDs diving in, aircraft lost without a hit); blue loses most to SAMs (17-37)
  and losses without a hit; the jets' cannon (`jb`) kill nothing. On Source the Phalanx kills 37-115 and the Marines'
  rifles (ground:m16) 5-74.

  **What it says.** A war on Real **can still be lost**, and is: four of five seeds end with the ALBATROSS sunk, at 60
  to 133 minutes against Source's 30 to 65 (the same seeds); the fifth is a stalemate at four hours. The first thirty
  minutes' picture (the carrier surviving, red's losses two to four times higher) was the early war: red's losses are
  1.3 to 3 times Source's to the end, and the carrier goes down all the same, later. (Before F4/F5 the ships had no
  guns and no width, so no earlier figure of a war's end stands.) No seed on either scale is won by the TASK FORCE
  to its end; in the 30-minute soak two Real seeds were (ENEMY CARRIER SUNK). **Nothing needs changing for it to be lost.** What
  would bring Real's tempo to Source's, as a proposal (not applied; the balance is the user's): first trace why the
  ALBATROSS's Phalanx kills about twice as many on Real (2,023 against 1,247 in the soak) **with its source row
  unchanged** (`realdef` changes only the VADS: the CIWS keeps 95 m and 170 m/s rounds): the likely reading is that
  red's raids on Real arrive at the carrier more often and less damaged (blue's real guns elsewhere kill differently),
  not that the Phalanx is stronger. The two levers with numbers behind them: the RUNAWAY's raid interval (`red_think`
  4.: `raid_t` 50-110 s; halving it would roughly double the raids the carrier meets) and the Phalanx's own real row
  (its muzzle velocity is still unread: on real rounds it would reach far beyond 95 m and make the carrier harder to
  sink, not easier).

## Real scale's second step, as data only (sim5, goal 5)

`ngc_air::rounds::REACH` gained `Reach::motor` and three rows (the HAWK, the ZSU-23-4, the Phalanx); the AIM-7, AWG-9,
APG-65 and SA-2 rows carry what was read. **Nothing reads the table** (no weapon, no radar wired). Sources in
`native/tools/flightdata/SOURCES.md` ("Real scale's second step"); fetched with the User-Agent `texture-tools/1.0`.

| item | the port reads | read | not read (searched) | wiring it would take; what it would do in a 5.12 km theatre |
|---|---|---|---|---|
| ZSU-23-4 | gun 150 m, rounds 140 m/s | effective AA 2,500 m (FM 100-2-3, 1991); 4 x 23 mm, 4,000 rpm, 3,000 m radar / 2,500 m optical (FM 44-1-2, 1978, table 16-1) | muzzle velocity (FM 100-2-3's table is lost in the OCR; FM 44-1-2 gives none) | a `RoundSpec` (23 mm, a fitted drag) and the `realdef` row as the VADS has; reaches half the map's width from an island |
| Phalanx | gun 95 m, rounds 170 m/s | M61A1 20 mm APDS, 3,000 (4,500 from 1988) rounds a minute; range classified (US Navy Fact File, 1999, 2011) | muzzle velocity (neither fact file) | the M61's table row with an APDS drag and the CIWS's `realdef`; the ALBATROSS would defend herself 10-20 times further out |
| SA-2 | missile reach 2,400 m | slant range ~40 km, altitude ~27,000 m (FM 44-1-2, 1978; 45 km in its table 16-2); 50-70 km, 28-40 km (1984); 35-50 km, to 28 km (FM 100-2-3, 1991); a solid booster and a liquid sustainer | speed; booster and sustainer times | a two-phase motor model and the FAN SONG's reach: one battery would cover the whole theatre and anything above it to 27 km |
| HAWK (MIM-23B) | 1,500 m/s for 16 s (sam_hawk.js: the SR-71 base's, outside the war) | speed supersonic, dual-phase solid motor, semiactive homing (FM 44-1-2, 1984) | range (not given), the phases' times | the motor phases and an envelope; it is the SR-71's base defence, not the island war's |
| AIM-7 | RNG.SP 1,700 m | Hercules Mk 58 solid motor; thrust, speed and range classified (USAF fact sheet, 2003) | everything numeric | a per-missile motor (gameproj.js's one AAM model flies 340 m/s for ~2 km) and the AWG-9's reach together |
| AIM-9 | RNG.SW 1,100 m | 16 km (US Navy, 1999), Mk 36 Mod 11 (1999; USAF 2003) | speed (supersonic), burn time, thrust | as the AIM-7 |
| AIM-54 | RNG.PH 3,600 m | 184 km, 3,000+ mph (1999), a Hercules solid motor | burn time, thrust | as the AIM-7; 184 km is 36 theatres |
| AN/AWG-9, AN/APG-65 | 4,000 m, 2,000 m | nothing: the Navy's F-14 (1997, 1999) and F/A-18 (1997, 2000) fact files name the radars and no range | detection ranges | the radars' reach with the missiles' envelopes; on real figures each sees the whole theatre from the carrier |

`REAL` is unchanged: the two guns' muzzle velocities (the figures a `RoundSpec` needs) are still unread. Next sources to
try: the PDF pages of FM 100-2-3's AA gun table (the OCR loses it), a DTIC report on the Phalanx (its MV is in the
Navy's ordnance publications, OP 4154 era), NASA/DTIC aerodynamics reports on the AIM-9's and AIM-7's motors.

## Native departures (sim5)

- **F4 is a parity fix, not a departure** (the JS's ships have their mounts).
- **The FFAR's rising thrust** on `Scale::Real` only (the source rules have no FFAR flight): scale1 flew a constant
  thrust (burnout at 527 m). Back: `FFAR_RAMP = 0.0`, `FFAR_ACCEL = 374.18`, `FFAR_K = 0.000_195_246`.
- **The AI F-14A's lead on Real** from the M56's own flight (`Gun::ball`); scale1 kept pilot.js's lead with the M56's
  speed. Back: `ball: None` in `AirWar::add_escort`.
- **The tracer flag** is a reading for the program (nothing of the war reads it): on Real a program that draws only
  tracers draws one round in five of the M60D and the M2. Back: draw every round (ignore `tracer`).
- **The kill table, `War::cause`, `WarFx::Hit::cause`**: records beside the war; no result reads them.

## Improvements (sim5)

Done: the war's ships armed as the JS's are (F4: the carrier's close-in defence now fires); a kill table a program can
show the player ("lost to a SAM", "to the ALBATROSS's Phalanx") and two wars can be compared by; the snapshot answers
a round's path without waiting a step; the MBTs and STRIDERs drawn as what they are; the slipway's hull grows; the FFAR
burns out where the TM says; tracers one in five as the belt is loaded; the AI F-14A's gun leads for its own round.

Seen and not done (a sentence each on what it would take):
- **The jets' cannon kill nothing in the war**: in 160 wars of 30 minutes not one loss is put down to `jb` (the AI
  F-14As' and the strike Hornets' M61): the AI pilots almost never get a gun solution (their missiles and the
  ships do the killing). The lead on Real is now exact (tests/lead.rs) but it changes no war's numbers; why the
  pilots do not close to guns (pilot.rs's modes, the `Gun::range` 280-380 m against the fight's geometry) is the
  next question for the dogfight.
- **R2 at any danger**: the TASK FORCE's commander keeps its "hot" rule under an objective, so a mode's chain
  stops at a guarded island; a flag on the objective that waives it is one line in `CommanderAI::think`.
- **The kill table's "none"**: a third to a half of the losses (the SHAHEDs that dive in, the MV-22s and strike jets
  taken off the board, the far ground war's abstract losses) have no hit behind them. Naming the war's own removals
  (`expended`, `recovered`, `ditched`) where war.js sets `dead` without a hit would make the table complete; whether a
  jet recovered aboard is among them (`UnitLost` counts every unit set `dead`) was not checked: if so, it is no loss.
- **A per-gun belt**: the tracer count is by `Proj::id` across all guns; a shooter id on `Proj` (one field, set in
  `shoot`) would make one gun's belt exactly four and one.
- **The squads against aircraft** (goal 4 above): the FM 44-8 rule, after the wars on Real are rerun with it.
- **A war is not saved**: the soak's repro is a rerun from the seed (a war at 30 minutes is 108,000 steps, about a
  minute of wall time). A `Sim` that serialises (the war, the host, the dice) would let a fault be replayed from the
  step before; it is a large change across every ported crate.
- **The player is told what killed him** only by `PlayerHurt::why` ("MISSILE", "FLAK", "LASER", "HIT"); the round's
  kind and shooter (`WarFx` carries them) could name it ("SA-2", "ZSU-23-4", "a TALON's LANCE").

## What was not verified (sim5)

- The soak ran forty seeds to 30 minutes on each scale on the source ground (none to its end beyond 30 minutes);
  F4's effect on who wins is read from those 80 wars only.
- The JS's war was run only for F4's evidence (SIM MODE seed 4 to 900 s); F1-F3's JS runs (seeds 2, 24, 20) are from
  the predecessor session and their output was lost with the scratchpad.
- The kill table's attribution is checked for consistency (tests/kills.rs), not against a JS record (the JS keeps
  none).
- The program's drawing of the new fields (the MBT's type, the hull, the tracers) was not seen: the program is not
  mine and was not built.

## The end of sim5

The whole `cargo test -j 6` on f75332cc (ngc/native db7cff1b merged): **807 passed, 0 failed, 5 ignored** (11 min 22 s).
`node tools/golden/all.mjs air/`: 41/41 exporters deterministic, 42 golden files (9 min 30 s); `war/`: 30/30, 32 files
(18 min 52 s); nothing modified in `native/golden` (run on the tree after the 5d199704 merge; no exporter, `game/js`
or `native/golden` file changed since). `cargo fmt --all --check` and `cargo clippy -j 6 --all-targets` clean.

## For the next agent on this domain

0. (sim5) **Rerun the soak after any change to the war** (`cargo run --release -j 4 -p ngc-sim --example soak --
   1-40 30 --scale both`, 16 min; `--terrain native` for the native ground): F4 and F5 were silent (no panic, the war
   just played differently), so also compare the soak's ends and the losses by cause with the tables here. Two of
   six faults (F4, F5) were the host not copying a naval record onto the war's unit: anything else ngc-naval's
   `make_ship` builds and war.js keeps on `u` (`u.parts`' lifts? `u.max`?) is worth one look. The game modes'
   R2 does not override the TASK FORCE's "hot" rule (see R2's proof).
1. Read the State block, "The public API", src/lib.rs's crate doc, src/thread.rs's module doc, src/host.rs.
   `cargo test -p ngc-sim -- --nocapture` prints the headless summary, simbench and the thread tests' numbers;
   `cargo run --release -j 6 -p ngc-sim --example cost` is the step's bench, `--example snapcost` the snapshot's.
2. (sim4) The rich Marine is in the snapshot (`snap::Soldier`); field care runs on the war's own models. A battle's
   step is now 1.4-1.9 ms; what is left (seed 21): the rich Marines' own step 0.76-0.81 ms (ngc-infantry), the care
   records' refresh 0.2 (every Marine in the war is refreshed each care step: a per-battle refresh would need proof
   that the other records are never read), the Marines' AI 0.12-0.14, the air 0.26-0.29.
3. The battle's cost (sim2 request 3 (d)) still waits for the orchestrator's decision.
4. Left of sim2.md goal 4 (ngc-war's tenth-pass leftovers): (b) the rich Marine in the war's goldens (gen/gsstate.mjs
   with Sol's encoders, so `InfantryRich` replaces `TRich`); (c) ngc-air's `AirWarWorld::model`. A squad wiped out
   is now reached through `Sim` (tests/troops.rs), not yet by a golden of the stub war.
5. marinecare.js (casevac with the player on foot) has no call yet; the SR-71's bases (`defence.addExtra`,
   `remoteLaunch`) and the map markers (`war.markerExtra`) neither.
6. ngc-war `marines::Shared::rich` is never pruned (a dead man's model stays, and `refresh` finds a man's model by a
   linear scan of it): a long war grows it; pruning the dead or keying it by id changes no result (each id has one
   entry) and is a plain speed-up.
