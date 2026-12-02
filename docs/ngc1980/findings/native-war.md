# Findings: ngc/native-war (the war in Rust: sim/**, tech tree and economy, war.js, commanders, ground war, RUNAWAY, air defence)

Branch `ngc/native-war` off `ngc/native` 1484d22. Crate `native/crates/ngc-war` (depends on ngc-core, ngc-world).
Contract: `docs/ngc1980/NATIVE.md`; brief: `docs/ngc1980/native-briefs/common.md` + `war.md`.
Exporters `tools/golden/war/<module>.mjs`, goldens `native/golden/war/`.
Run: `node tools/golden/all.mjs war/`; `cd native && cargo test -j 6 -p ngc-war -- --nocapture`.

**Ninth pass (branch `ngc/native-war9` off `ngc/native` 168c38ed, brief `war9.md`), 2026-11-13/14:** goal 1 done (the
Marine AI on ngc-infantry: every one of the 10,501 taped AI calls in the six ground goldens answered by the port); goal 2
done for field care (the production `Marines` host; W.update's 154 FC.step all on the port and checked), the rich Marine
runs but is not checked in the war's goldens; goal 3 done (squad.js ported, the transports' model dice: all 6,869 dice of
a W.update step's 515 recorded steps drawn by the port); goal 4 not done; goal 5 done (tests/nativewar.rs: a war with no
tape, simbench 10 / 12); ngc-air change (a) made (`AirKind::Strike`), (b) and (c) not. Rows marked *ninth pass*; notes under "Ninth pass notes".

**Eighth pass (branch `ngc/native-war8` off `ngc/native` b653da6d, brief `war8.md`), 2026-11-13:** goal 1 done (the helicopters
inside W.update on ngc-air's `Rotary`: `src/rotwar.rs`; ROT.update / ROT.tick / makeAir whole / chooseLZ / the transports);
goal 2 done (the air war on ngc-air's `AirWar`, the deck's callbacks routed to it: `src/awwar.rs`; the war's strike jets as
`AirUnit`s beside the war's records); goal 3 done (makeAir whole; the sea lanes on ngc-world's `Nav`); goal 4: the HAWK's 40 m
radius and 2 m label caught either side, a gunship strafing a squad proxy kept; the war's damage on a proxy is unreachable in
the JS (proxies are `noHit`) and a wipe was not reached; goal 5: below ("Eighth pass notes"). A W.update step's tape: 8,822 of
8,825 entries answered by the port (the telemetry's onOwner left). Rows marked *eighth pass*.

**Seventh pass (branch `ngc/native-war7` off `ngc/native` c37f5bf5, brief `war7.md`), 2026-11-13:** goal 1 done (the
ground war inside a whole W.update on the port: `src/groundwar/onwar.rs`, GW.update / GW.think / segHit / blast /
presence and the ground war's entry points the rotary module calls, in 473 steps of three real wars); goal 2 done (the
Marines' NaN stance clock on the infantry port: no body left on the tape, 86 before); goal 3 NOT done (the Marine AI's
10,423 taped decisions across the six ground goldens are still the tape: its whole state is not recorded; see "Seventh
pass notes"); goal 4 done (W.deck.update on ngc-naval's DeckOps, 473 updates); goal 5 done (the HAWK's fire control,
`src/defence/hawk.rs`, 10,500 frames); goal 6 not reachable (ngc/native-air6 not merged); goal 7 done (sim/damagefx.js
spawns into ngc-fx's pools). Three feeds the port had dropped (the raid, the LEVIATHAN, ENEMY LANDING) found and added.
Rows marked *seventh pass*; notes under "Seventh pass notes".

**Sixth pass (branch `ngc/native-war6` off `ngc/native` c5c80856, brief `war6.md`), 2026-11-13 (taken over from a stopped agent
after 59422564):** goals 1-5 done for the war's side: a whole W.update (update.rs) runs from recorded states of three real
headless wars with the ships' phase and the decks on ngc-naval (goal 1: ngc-naval's port, as a dev-dependency of the
test), updateAir's war side, updateGuns with the defence as the port's, the dispatch, deckFrame and the structures' looks
computed by the port; ROT.*, AW.*, GW.update / think and W.deck.update are still the tape (goal 5's "GW.update through
GroundWar": not done, below). Goal 6: simreportbench (report.mjs ported), economybench 1-2, commanderbench's wingman checks
done; warsimbench, simbench 1-2, telemetrybench part 2 and economybench's SHAHED check listed with what they need. Rows
marked *sixth pass*; notes under "Sixth pass notes".

**Fifth pass (branch `ngc/native-war5` off `ngc/native` 11684383, brief `war5.md`), 2026-11-13:** goal 1 done (sim/strike.js on
ngc-air's pilot and HORNET, every call stepped from recorded states on a stub war, 100 % bit-identical); goal 2 begun: war.js's
rounds (`updateProj` with targets, hitTest, damage, checkShip, blast, segD2: `tick.rs`) called once in place in three real
headless wars, 100 % bit-identical; the rest of W.update and its benches not started (see "For the next agent (after the fifth
pass)"); goal 3 done for the body: `groundwar::infantry` (the Marine's body on `ngc_infantry::marine::Marine`, the M67 drill on
`carepose::drill_at`), and every `body.*` / `partAt` / `drill` entry of the groundsim, casevac and groundwar tapes is now
answered by it and checked (the inventory's loadouts, the Marine AI, the rich Marine and field care stay on the tape: below);
goal 4 done but for the fourth pass's three uncaught mutations, which are written down nowhere I could find (a dropped live
grenade, men dying of their wounds, an LCAC at its full turn rate both ways, createWingman on the catapult: each added and
proven by mutation). Rows marked *fifth pass*; notes under "Fifth pass notes".

**Fourth pass (branch `ngc/native-war4` off `ngc/native` 0becc517, brief `war4.md`), 2026-11-11/13:** goal 1 done
(groundsim.js: the whole ground war stepped from recorded states, the Marines' domain as call-level traits replayed from
the JS's tape); goal 2 done as far as it stands without the infantry port (groundwar.js's simulation side and casevac.js,
each against its own golden; groundwarbench sections 1 and 4 wait for the Marines' simulation); goal 3 begun
(sim/damagefx.js done; war.js's tick not started); goal 4 done (the MBT's drive adapter stepped from recorded states with
trackfm's whole state; the ground-war goldens now carry it too); goal 5 half done (wingman.js on ngc-air's generic pilot;
strike.js not started). Rows marked *fourth pass* below; notes under "Fourth pass notes".

**Third pass (branch `ngc/native-war3` off `ngc/native` 73faa44b, brief `war3.md`), 2026-11-10/11:** goal 1 done (gwmap.js with
the bake budget as rows per tick); goal 2 done (strider, hovertank, mbt, squadai, sandbox: every module stepped from
recorded states; runawaybench A 19/19, B 10/10, C 6/6, D 12/13 with the 13th #[ignore]d and traced); goal 3 begun
(mbttrack.js done: groundwarbench sections 2 and 3, 19/19; groundsim / groundwar / casevac not started); goal 4 blocked on
ngc-air (below); goal 5 not started. 6 new exporters (gwmap, strider, machines, sandbox, mbttrack + the shared
gen/rwstate.mjs), all deterministic under all.mjs. Rows marked *third pass* below; notes under "Third pass notes"; the
next steps under "For the next agent on this domain (after the third pass)".

**Second pass (branch `ngc/native-war2` off `ngc/native` 7f2daa36, brief `war2.md`), 2026-11-10:** goal 1 (war.js's orders and
ship ticks) and goal 2 (units/defence/**: the brain, the SA-2 battery, the countermeasures, the SAM visuals' dice, the
tune table and the models' rig; then W.reset / buildIslands / setOwner on them) are done; goal 3's heliai.js is done
(board.js is UI, wingman.js waits for the jets' pilot); goal 5 begun (hit.js, rwworld.js). Every row marked *second
pass* below is at parity. 14 exporters (6 new) and two table generators (tools/golden/war/gen/), all deterministic under all.mjs; `cargo test -p ngc-war`: 35 tests in
19 files; fmt and clippy clean. See "Second pass notes" and "For the next agent".

**First pass status 2026-11-10: goal 1 and goal 2 done as far as they stand on their own; goal 3 begun.** sim/zone.js (the baked
table's SHA-256 equal to the JS), damagecore, doctrine, policy, telemetry, the tech tree, war.js's own rules, both CPU
commanders and the fleet ledger are at parity, every value EXACT. 8 exporters, all deterministic under all.mjs;
`cargo test -p ngc-war`: 35 tests in 11 files, all passing; fmt and clippy clean. What is left of war.js is its tick through
the other domains (listed below).

## Modules

| JS | Lines | Rust | Golden cases | Bit-identical | Bench assertions | Status |
|---|---|---|---|---|---|---|
| sim/zone.js (createZone: BASES, PADS, terrainH0, exact, terrainH on the baked table, isWater, bake, useGrid, navReady) + units/armor/landinghard.js (planHards, hardsH, onHard) | 64 + 83 | src/zone.rs, src/landinghard.rs | zone.json: one script on one fresh world (12 cases): 5 bases, 17 pads, 12 hards; terrainH0 / exact at 3,755 points; 4 far-off points and `Z.bad`; the sea lanes and carrier spots on the exact ground; **the whole bake (31,820,881 f32) as a SHA-256** plus every 40th row and column; terrainH / isWater on the table at 3,006 points; the sea lanes again on the table; planHards / hardsH / onHard on a synthetic archipelago (3 islands, 400 points) | **100 % (every value EXACT, though planHards has sines and cosines inside); the baked table's SHA-256 equal to the JS** | simbench check 3 (baked within 5 cm of exact: mean 0.1 cm, worst 148 cm at cliff edges, as the JS); visibilitybench checks 3 and 4 (the ones the world port left for sim/zone.js: dry level pads, a hard on every beach site but the five inland ones; fleet anchorages and the route between them in water) | done |
| techtree.js (TECH, GATES, MODS, DOCTRINES, createTech: reset / has / node / canResearch / research / cancel / update / progress / remaining / unlocked / allows / needFor / mod / available / snapshot / restore; unitAllowed, gateMsg, aiResearchPlan, aiPickResearch, techStartFromQuery) | 296 | src/techtree.rs (tables generated from the JS) | techtree.json: the four tables; 40 random scripts of 120 operations on trees of both sides and every kind of start (4,800 operations, the tree's whole state after each); techStartFromQuery on 29 URL strings | 100 % of 49,115 values (EXACT) | techbench 69 / 69 of its 98: the other 29 grep the JS sources (no Math.random in techtree.js, 26 "the game asks this gate", the mods applied, FLEET_TYPES): properties of the oracle's code, not of the port | done |
| sim/damagecore.js (createComponents: pick, zoneOf, hit by id / point / weight, burst, damaged, worst, repair, reset; seeded) | 54 | src/damagecore.rs, src/dice.rs | damagecore.json: the SR-71 and C-130 tables and two synthetic ones (capsules without b / r, no zones, a zero weight), 3 scripts of 150 operations each, health and the generator's cursor after each; seeded() | 100 % of 26,079 values (hypot inside: all bits equal) | (no bench of its own; the unit benches that use it are other domains') | done |
| sim/doctrine.js (BLUE, RED, doctrine, tweak) + sim/policy.js (installResearch) | 55 + 20 | src/doctrine.rs (tables generated from the JS), src/policy.rs | doctrine.json: both tables; doctrine() on 38 names (case, spaces, _ and - ignored; the error message); 40 tweaks; installResearch on 60 trees and the policy's pick and plan in 720 situations | 100 % (EXACT) | (simbench's doctrine checks need whole wars) | done |
| sim/telemetry.js (VALUE, strength, createTelemetry: sample, onOwner, decision, finish; leads, judge, fun) | 111 | src/telemetry.rs, src/jsfmt.rs (toFixed) | telemetry.json: 6 synthetic wars of 160 steps (units coming, dying, crashing, recovered, stowed, removed; ships sinking; rounds; the ground war's units; buildings down and rebuilt; islands changing hands; decisions), the telemetry's whole state after every sample, finish(); leads / judge / fun on 30 series | 100 % of 26,964 values; strength 1,920 / 1,920 EXACT | telemetrybench part 1 (synthetic: crashes counted once, recoveries and stowage excluded) 6 / 6 assertions; part 2 drives the live air war (airwar.js): later | done |
| war.js, its own rules: COST / CAP_TIME / PROD / SIGHT, the tech gate and mods (allow, gateMsg, techMod), spendable, aliveAA, updateEconomy, updateCapture (setOwner as a hook), pickExpansion, the research tick (researchTick, the RUNAWAY's held budget), visionSources, launchPoint, nearestLaunch | ~200 of 1,195 | src/war.rs | war.json: 1,320 one-call cases from **states recorded in two real headless wars** (seed 4 with every unit open, seed 11 under the tech tree; both CPU commanders and every subsystem running), 60 probe points each: the economy (incl. flattened buildings and hurt carriers), 3 pickExpansion origins, 4 players' sight, launch points / aliveAA / spendable, research on both sides (incl. richer stores: 19 programmes started), capture (incl. pads nearly taken: 67 setOwner calls, the island, side and how matched) | 100 % of 324,233 values (EXACT) | economybench 3 / 5 (the research budget held, released, cleared by W.reset); checks 1-2 need the rotary and air domains' spawns | in progress: the rest of war.js below |
| war.js think() (the RUNAWAY commander: defend, expand, fortify, raid, guards, supply, the LEVIATHAN, the ships' courses) and W.spawnGunship; sim/redai.js think() (the copy with a doctrine's knobs) | ~60 + ~70 | src/think.rs, src/redai.rs | think.json: 206 calls (war.js think and the six RED doctrines in turn) from states in three real headless wars, each with its TAPE: 2,987 dice, 170 builder calls (makeAir / buildAA / makeShip: other domains), the sea-lane queries | **every die think draws itself drawn at the JS's cursor position**; builder and nav arguments identical; 100 % of 84,461 state values after (EXACT) | (simbench's "the DEFAULT copy replays war.js think" needs whole wars: the tape test covers both functions one call at a time) | done (R.think's dispatch to the ground and air arms' plans: with those modules) |
| sim/commanderai.js (the TASK FORCE's CPU commander: reach, danger, pickTarget, think: the carrier's course, reinforce, expand, strike, fortify, CAP, the sky refit; strikeTarget, moveCarrier) | 152 | src/commanderai.rs | think.json, blue cases: 206 decisions from three real headless wars (BALANCED, AIRPOWER, AMPHIBIOUS; tech all and default), taped at war.js's public orders (sendDrone, orderAA, sendEscort, upgradeCarrier, orderCarrier, strike.launch) and the sea lanes | orders and nav queries identical (kind, arguments, order); 100 % of the commander's state after (1,829 values: timers, plan and danger, spent, last; 77 orders on the tapes) | (commanderbench drives the live war: later) | done (C.update's lostSK sweep and the orders themselves: with war.js's tick) |
| *second pass* war.js's orders: W.sendDrone, W.orderAA, W.orderCarrier, W.upgradeCarrier; updateFreighters (freightDest), updateBattleship (toWorld, angDiff, shoot) | ~110 | src/orders.rs | orders.json: 672 one-call cases from two real headless wars (seed 5 tech all, seed 17 tech default), each on its tape (dice, builder calls, sea lanes, the casevac pool): the TASK FORCE commander's own orders and probes (every refusal: gate, materiel, ours, cave, three out, no room, sky refit's every state), 140 freighter ticks (repaths, deliveries), 80 battleship ticks with **131 shells** (35 dice each) | **100 % of 166,462 values (EXACT where no sine is upstream; the turret training and the shells downstream of sin / cos / atan2 also all bits equal)** | (economybench's other three need W.reset) | done |
| *second pass* units/defence/cm.js (CM_RULES, flares, chaff, smoke and the smoke queries, chaffAt, the RWR pool and picture; module state) | 160 of 272 | src/defence/cm.rs | cm.json: 24 scripts of 160 operations on ONE module state (ids and stats run on across resetCM as in the JS), no effects / SIM MODE's effects proxy / effects with a wind; every die of the effects | 100 % of 581,466 values | (no bench of its own) | done (createDispenser: the aircraft's, with them) |
| *second pass* units/defence/tune.js (DEF, DEF_WAR) + the models' rig (models.js: the chain root -> yaw -> pitch, muzzles, cells, lens, vents, moving parts) | 97 + (436) | src/defence/tune.rs, src/defence/rig.rs (both generated: tools/golden/war/gen/) | defence.json's copy of DEF | 163 / 163 EXACT | | done |
| *second pass* units/defence/brain.js (pick, attach + seat, los, rayGround, update: search / track / lock / slew, gun: tracer and airburst, missileLauncher + launch (cells, the battery's rail), updateMissiles (guidance, decoys, fuse, visuals), decoy, chaffBloom, lance (charge / on / cool, dwell, damage), animate (the tells and their dice), tick, reset) + sam_sa2.js's site logic (seatSite, samReady, samLaunch, samAnimate, the PR-11 loader, setState) + samfx.js's simulation and dice (phases, smoke spacing, the falling booster) | 626 + ~170 + ~60 | src/defence/brain.rs, sa2.rs, samfx.rs | defence.json: 18 scenarios (each unit type the bench's way and the war's way: effects, the player flying a circuit and dropping flares and chaff, M18 smoke, drones, the sky ALBATROSS's aim point, a hilly seated island, ship mounts on a moving rolling hull, a gun knocked out and back; the SA-2 battery through its whole launch / reload cycle): **3,085 frames, each ONE step from the JS's recorded state** on its tape (38,643 dice, 420 host calls) | **99.81 % of 400,320 values bit-identical; worst 5.7e-14 (Tol::DEFAULT; all downstream of sin / cos / atan2 / asin / acos); every die and every host call in place** | **defenceunitsbench 9 / 9 units, every assertion as the JS states it** | done (sr71play's remoteLaunch / samFireNow, extras: with their hosts) |
| *second pass* war.js's islands: W.reset, buildIslands (addStruct, aaSlots, freeSlot, buildAA, addSam, coastPoint), W.setOwner (the burst's dice), killStruct (the rubble's dice), restoreStruct, end | ~140 | src/islands.rs | islands.json: 200 one-call cases from two real headless wars on their tapes: 2 W.reset (every island rebuilt, 66 structures sized by the world's models, both carriers made by the naval domain, the other domains' resets in order), 99 W.setOwner (every side, the guns killed, the new owner's gun or SA-2 battery, IRONHOLD's end), 58 buildAA, 41 addSam (old wrecks cleared); **41,400 dice, every one the port draws itself at the JS's cursor**; the ground is the zone's baked table | **100 % of 250,343 values EXACT; 99.998 % of 136,442 downstream of sin / cos / atan2 (positions round the pad, the seated guns' quaternions), worst 2e-16** | economybench 3 / 5 (+ check 5: a new war clears the held budgets) | done |
| *second pass* units/commander/heliai.js (createHeliAI: engage, off, step: transit / approach / descend / landed, the bench pilot's loops, the airlift's gentle / hover / cruise) | 103 | src/heliai.rs (reads ngc-air's `huey::HueySim` through `HeliView`) | heliai.json: the commanderbench's flights on the JS flight model (to a pad over a hill, onto a deck under way, out of a fast low descent, left landed, a loaded departure, an airlift hover): **3,419 frames, each ONE step from the recorded AI state** (what it read of the Huey, its target, its ground queries) | **100 % of 58,123 values bit-identical (Tol::DEFAULT, every bit equal)** | **commanderbench's Huey checks 5 / 5 groups (16 assertions), flown on ngc-air's UH-1H in closed loop**; the wingman checks need the jets' pilot.js (air domain) | done |
| *second pass* units/runaway/hit.js (normalizeHit / makeHit, estimatePen, armourTest, machineDamage, resolvePart, AMMO, hitFromAmmo) + rwworld.js (rng, makeWorldQuery: the 8 m bins keyed as the JS keys them, near, hitOb, terrainHit, normal, los, raycast, coverPoints, coverScore, hullDown, steer, the cover spots; bakeHeight; sandboxIsland) | 105 + 210 | src/runaway/hit.rs, src/runaway/rwworld.rs | rwworld.json: the sandbox island at two seeds (obstacles, trees, cover spots, 1,200 ground points exact and baked), 2,500 queries in order on the islands and two synthetic worlds; 400 random hits through the armour rule, 300 body-part lookups, the ammunition table | hit.js 100 % of 6,117 values EXACT; the world query 99.77 % of 21,710 bit-identical, worst 1.2e-15 (Tol::DEFAULT: the island's ground is sines and exponentials) | (runawaybench A-D need the machines: next) | done |
| *third pass* units/groundwar/gwmap.js (createIslandMaps: the 40 m island index `at`, get / has, the grid baked row by row, `M.height` / inside / water, setObstacles and its key, the facade's lazily rebuilt query) | 89 | src/groundwar/gwmap.rs (+ rwworld.rs split into `Prepared` and `World::view`) | gwmap.json: 3 scripts (900 operations) on a five-island archipelago (the sandbox island's ground, polynomial cones; two reaches overlapping), three res / pad sets: maps made in the order asked, **ticks with the row budget the golden names (1-60 rows, 4,000, bakeAll)**, at() on 1,800 points, heights before and after ready (inside, outside, grid nodes), obstacles set and set again, facade queries on maps baked and not (each obstacle's base and cover as the query built them); the maps' progress after every operation; each grid's SHA-256 | **99.77 % of 61,834 values bit-identical, worst 3.9e-15 (Tol::DEFAULT: the sandbox ground's sines); every grid's SHA-256 equal to the JS** | (groundwarbench has no gwmap check of its own; its fights bake with bakeAll) | done |
| *third pass* units/runaway/strider.js (createStrider: place, the queries, aimError, hit (hit.js contract, the part from the pose, the one die), kill, push, step: the LIPM over the CoP, DCM stepping with timing adaptation (cosh / sinh), the strut, the swing, touchdown and the speed integral, falls, lying, the get-up; pose (Rodrigues, ik2); terrainNormal, clampToPoly, hull, flatEnv, slopeEnv) | 695 | src/runaway/strider.rs | strider.json: 23 scenarios after runawaybench A (flat, 20 / 26° slopes at 5 headings, the sandbox island at 30 Hz with the world query's steering, 6 pushes and knock-downs, rifle / MG / HMG / LAW / blast hits, hits by point upright (the pose) and down (the die), a wandering command with aim points, aim yaws, look, face, crouch): **2,844 frames, each ONE step from the JS's state** (hits and pushes first, with their dice), the state, events and pose after | **99.94 % of 935,826 values bit-identical, worst 2.1e-14 (Tol::DEFAULT)** | **runawaybench A 19 / 19, the same numbers as the JS bench** | done |
| *third pass* units/runaway/hovertank.js (createHoverTank: place, yaw / up / forward / toWorld / tilt, muzzle, gunDir, fire, hit (two dice), kill, step: the cells' pressure by bisection, skirt contact, vectoring, the attitude and ride trims, turret weight shift, drag, governor, the quaternion; pointVel) + mbt.js (MBT, the placeholder drive, createMBT on any `Drive`: muzzle, gunDir, fire, hit (two dice), the autopilot (writing cmd.brake), turret, gun) | 255 + 142 | src/runaway/hovertank.rs, src/runaway/mbt.rs | machines.json: 20 scenarios after runawaybench B and C (hover, heave, top speed, 20° climb and traverse, the hard turn, weight shift, recoil, a dead fan, the island at 30 Hz; manual flying with lift cuts, aim points, hits; both MBTs on the road, on 20°, on the autopilot over the island with turret and gun, manual with brakes and hits): **5,956 frames, each ONE step from the JS's state** | **99.87 % of 674,831 values bit-identical, every value inside Tol::DEFAULT** | **runawaybench B 10 / 10 and C 6 / 6, the same numbers as the JS bench** | done |
| *third pass* units/runaway/squadai.js (createSquadAI: addSquad / order / addMember / removeSquad / hear / nearMiss; perceive (sweeps, spotting, the data link, sounds triangulated, decay), think (the link node, force ratio, retreat / regroup, contact, assault, the right flank), act (scan, targeting on the volley clock, suppressive fire, advance wedge, armour station and stand-off, hull-down positions, flank, defend ring, bounds, suppression), chooseCover, ringSlot, vehiclePosition, nearestAT, steerVel) + sandbox.js (WPN, createSandbox: units, dummies, sync, shoot, cadence, driveUnit, dummyStep, projStep (point defence, segCyl / segBox, hits, near misses, blasts), targets, step; setupScenario, placeDefenders) | 457 + 327 | src/runaway/squadai.rs, src/runaway/sandbox.rs | sandbox.json: the bench's fights (assault, combined, outnumbered x2, flank, defend, patrol; the controlled flat setup with near misses and the link node killed): **457 steps, each ONE step of the WHOLE sandbox from the JS's state** (sims, dummies, rounds, the AI with its shared contacts, claimed cover, both generators, events pending on the sims; the step's Math.random draws) | **99.986 % of 1,876,582 values bit-identical; 11 values outside 1e-9, all with the traced WALK-boundary signature (see Third pass notes; the test checks the signature and fails on anything else)**. A dense run of both "outnumbered" fights (3,000 steps) gave the same picture | **runawaybench D 12 / 13** (cover, the flank cycle, right flank x2, priority, volleys, suppression, link node, combined arms x2, cost, defend); "outnumbered" kept as written in its own #[ignore]d test: in free run it depends on the last bit of V8's cos (no dice drawn) | done (tolerance question to the orchestrator) |
| *third pass* units/groundwar/mbttrack.js (TRACK_PARAMS: the M60A3's spec re-dimensioned for the M1A2 SEPv3 and T-90M, hullShape, levelPreload; createTrackDrive: the driver on trackfm's controls, sync, setDetail (the placeholder and back), slopeUnder; roadRoute (Dijkstra over junctions and nodes), routeTarget) | 267 | src/groundwar/mbttrack.rs (on ngc-ground's `TrackSim`; mbt.rs's `Drive` trait) | mbttrack.json: every field of both parameter sets that mbttrack.js sets or derives (probes, columns, preloads, engine curves, ranges, lockups, steering, hull); road routes on the bench's T junction and four random graphs (260 queries, bent roads, junctions along roads and at ends, nodes, a junction to a missing road, every option), routeTarget walked along each | **100 % of 17,700 values bit-identical (EXACT; the sprocket radius under one sine too)** | **groundwarbench section 2: 17 / 17** (road speed, 0-32 km/h, braking, neutral pivot, level at rest with every wheel bearing, the autopilot to a point, the level of detail; the same numbers as the JS) and **section 3: 2 / 2** | done (the drive adapter is proven in closed loop by the bench; a stepped golden of it, with trackfm's state, is for the next agent: ngc-ground's tests/common/armor.rs has the loader) |
| *fourth pass* units/groundwar/groundsim.js (createGroundSim: GW_AMMO, MAR_WPN, RW_HURT, RICH_HIT; hAt and the three envs (land, hover, armour: the pad apron's concrete); battles per island; units (addStrider / Hover / MBT (placeholder or trackfm) / Marine), sync, squads, join, transit; shoot (lobbed or flat, the spread's dice), cadence; driveRW (apart, dry, landward, the lite walkers, the broken-twice shutdown, fire with the air range), vehicleStep; driveMarine, throwStep, dropDrill, driveRich, richState, enrich, carryWounds, richLod; targetsFor; stepBattle, lod, step (the bake as rows), stepTransit; unitT (marine.js's segCyl for the walkers), candidates, nearMissAt, groundT, applyHit (cheap and rich Marines, the lite walker's part die), projStep (point defence, grenades at rest and their fuses, the hooks' extSeg), explode, blast; segHit, hearWar, hitUnit, casualties, evacuate, place, reset; field care's callbacks: kill, rtd, drag, carry) | 722 | src/groundwar/groundsim.rs | groundsim.fights.json (near.1: 13 Marines dug in vs 8 STRIDERs, an RW-7 and an M1A2 on the island's obstacles, a helicopter overhead through segHit / blast / hearWar, a host showing it as an air target; far.2: no obstacles, the map baked 3 rows a step, the camera coming and going, an RW-7 crossing the sea, peace), groundsim.care.json (care.3: the rich Marines and casualty care in a fight; cave.4: a cave island at full detail), groundsim.wounded.json (care.5: casualty care alone: treatment, rtd, drags, fireman's carries, evacuations): **361 iterations, each the WHOLE ground war loaded from the JS's state and run once** (2,329 calls: steps, the war's rounds, the scripted ops), on 21,574 tape entries (the Marines' and the hooks' calls in order, with their arguments, answers and what they left behind) | **95.4 % of 2,540,093 values bit-identical, every value inside Tol::DEFAULT** (the share is lower than the sandbox's: ±0 counted as different, and the walkers' trig); every tape entry called by the port in the JS's order with the JS's arguments; every die in place | groundwarbench sections 1 and 4: wait for the infantry port (below) | done |
| *fourth pass* units/groundwar/casevac.js (EVAC; hueyTick: loading by the Huey, delivery on the ALBATROSS or a friendly HQ; CV.landing: the Sea Knight's unload hook; flightsTick, deliver, sickbayTick (the medic tech's rate), poolCredit / poolUse; loadIntoHuey; casualtyNear, woundedNear (the medical sim's bleed rate and pain: taped), bodiesNear) | 105 | src/groundwar/casevac.rs | casevac.json: a squad with casualty care and the rich model on, wounded by the war's rounds; the Huey hovering, down by the casualties, up, down on the ALBATROSS, again, at the HQ, shot down; a Sea Knight loading and stowed; the pool drawn on; the queries: **92 iterations, each the ground war and casevac loaded from the JS's state** (327 calls on their tape) | **89.6 % of 214,952 values bit-identical (the rest ±0), every value inside Tol::DEFAULT; the feed's messages identical** | | done (kitOfDead, setPlayer / patients: the player's Marine, the infantry port's) |
| *fourth pass* units/groundwar/groundwar.js, its simulation side (GW_T, WAR_AMMO / WAR_HP, nameOf; the hooks the war answers during a step: targetsFor (the player, AA sites, aircraft low over the island, the war's objects named 'w' + n in the JS's order), extSeg (with its apply on the player, an AA site, an aircraft), extBlast; makeProxy, contested, presence, updateProxies (capture, orders on the island changing hands), attachProxy, addSquad; landings (the stick filing off, the Osprey's eight, the corpsman last off a Sea Knight, casevac's flight); hotLZ and the LZ re-pick; launchPoint, beachOf, seaRoute, pickGroundTarget, launchHover, launchMBT, updateLCACs (run, beach, ramp and the MBT driving off, back, home; the spray's dice near the listener), think (the armour bank, the hover tanks as the mobile reserve); segHit / blast for the war's rounds; careNews, tallies, notes; effects: the particles' dice, the score, the feed, a proxy for armour ashore; update, reset) | ~420 of 603 | src/groundwar/groundwar.rs | groundwar.json: a stub war (W records every call groundwar.js makes into it) on three islands of the sandbox ground: a Marine squad, an MV-22's stick and a CH-46's coming off, the door gun and rockets, think every 2 s for 700 s (two RW-7s launched and ashore, a landing craft through every phase and its T-90M or M1A2 driving off), an MV-22 re-routed off a hot LZ, the listener near the island for 370 s: **100 iterations, each the ground war loaded from the JS's state with the stub war's** (603 calls; the Marines' and the stub war's calls on one tape, 8,378 entries; the seized MBT on trackfm, its whole state loaded) | **97.0 % of 1,405,123 values bit-identical (worst 1.1e-11: trackfm's), every value inside Tol::DEFAULT; every stub-war call (damage, blast, feed, score, sea lanes, chooseLZ, spendable, allow, aliveAA) in the JS's order with its arguments; every die in place** (mutation checks: a changed deck rate and each effect's dice count fail) | groundwarbench sections 1 and 4: wait for the infantry port | done as far as the war's side is concerned (the views, sound, the grenades drawn, the fog's flags: the renderer's) |
| *fourth pass* sim/damagefx.js (createDamageFx: emit (the jump, the listener's FAR, the rate, the streak), stop; the particles' dice: fire's flame only when its life is long enough and its smoke one time in three) | 79 | src/damagefx.rs | damagefx.json: 4 scripts of 400 emit / stop calls (every kind, k past 1 and below 0, velocities or none, jumps, a listener near / far / absent / SIM MODE's proxy that reads as the origin, a moving turning root): 3,304 dice | **100 % (EXACT): every call's dice and the count** | | done (scorch: the renderer's) |
| *fourth pass* units/groundwar/mbttrack.js createTrackDrive (the driver on trackfm's controls: D / R / N with the brakes, the pivot, slopeUnder; sync; setDetail both ways) under runaway/mbt.js (the autopilot, turret, gun, fire, hits) | (the adapter of 267) | src/groundwar/mbttrack.rs, src/runaway/mbt.rs | mbtdrive.json: both tanks on paved flat ground (the autopilot to points, turret and gun, fire, hits, the level of detail off and on while moving), on a 25 % dirt ramp (full throttle, braking from speed, a pivot, reverse) and on the armour test ground: **655 frames, each ONE step from the JS's state: the MBT, the adapter, its placeholder and trackfm's whole state** (tests/common/track.rs: ngc-ground's loader copied to fill the adapter's sim) | **99.996 % of 649,448 values bit-identical, worst 2.2e-16** | groundwarbench section 2 (17 / 17, third pass) | done |
| *fourth pass* units/commander/wingman.js (createWingman: the state from the jet's (trapped, home, climb, CAP; the catapult's not reached), recall; wingmanEnv as `WingmanEnv`) on ngc-air's `Pilot::new_on` / `wingman_params` | 43 | src/wingman.rs | wingman.json: each jet in 7 situations (*fifth pass*: on the catapult, attached to a deck's cat 1), recall() after | 100 % of 266 values (EXACT) | (commanderbench's wingman checks: with the war's tick) | done (WingmanEnv's mapping not against a golden: the pilot's flight under it is ngc-air's air/wingman.json) |
| *fifth pass* sim/strike.js (STRIKE; createStrikeWing: launch (NO DECK, two up, the deck turning, the fleet's reserve taken or bought, the pilot on `createJetSim(9)` with `WINGMAN.HORNET`, the deck's queue or spawned in the air), the deck's onAirborne / onCancel, update: losses and recoveries (shot down, crashed, the pilot's own trap), ingress to the IP, the dive on the CCIP solution (the bombs' fall, a ship's lead, the cross-track integral, release when the pipper crosses), round again, retarget, home, the kills counted, bingo; reset) | 121 | src/strike.rs (`StrikeWar` for the war; the pilot owns the airframe: `Pilot::new`, the JS's `u.sim` is `ai.a`) | strike.json.gz: a stub war (islands on the sandbox ground, ships under way, the ALBATROSS steaming) with the Hornets flown by the JS pilot between the wing's calls; 5 scenarios (guns with two jets and refusals; a ship with no deck ops and the reserve bought; losses: target gone (home, retarget in the dive and round the circuit), bingo, shot down, cancelled, into the sea, the deck sinking (written off after 60 s) and NO DECK, the pilot's trap, reset; no fleet; the thresholds: the IP height and the release cross-track error put just either side of their limits): **17,330 calls, each ONE call from the JS's state** | **100 % of 1,475,819 values bit-identical** (trig only feeds the heading-error comparison) | (commanderbench's wingman checks: with the war's tick) | done (mutations: DIVE_R, RELEASE_MISS 11.1 / 10.9, bingo 251, the off integral, RECOVER_R, the heading error, the reattack clock, the bombs' spacing, retarget's preference, the write-off clock, IP_ALT - 70 both ways, the recovery clock, the IP radius, the fall, TURN: all caught) |
| *fifth pass* war.js's rounds: updateProj (gravity exact at any frame rate, decoyCheck / homeAAM (ngc-air's gameproj), the proximity fuse, the effects' dice, flak bursts (aircraft, the player, the sky carrier), GW.segHit, the jet cannon's swept test, the ground and the decks, hitTest, the player's swept test, a deck hit through W.shipAt, each kind's damage and blast; the swap-remove), targets (lazily, as the JS's generator), hitTest (ships' guns, hull box, the carrier's island; aircraft; structures), damage (the player, a ship's gun, a hull with its component damage, an aircraft, a structure: killStruct), checkShip (sinking, the LEVIATHAN, a freighter's salvage, either carrier ends the war; the fires' and slicks' dice), blast, segD2 | ~140 of 1,195 | src/tick.rs (`TickHooks`: GW.segHit / GW.blast, W.deckY / W.shipAt (the naval deck models), the ship's damage model, the player) | proj.json.gz: three real headless wars (seed 4 and 23 tech all, AIRPOWER on 23; seed 11 default), updateProj called in place by a loader patch at 802 steps: every 40th, every one with a hit, and probes every 30 s that put rounds round every threshold into the live war (a structure's radius and height, ships' guns, hull sides / ends / deck height, the island, aircraft radii, a missile at its fuse's reach with decoys, the cannon past an aircraft and into the ground, flak at its reach, a gun knocked out, shells onto decks, a freighter and the LEVIATHAN sunk, the KRAKEN sunk at the end); the tape: 16,559 segHit, 19,582 deckY, 497 shipAt, 1,060 ship damage hits, 637 ground blasts, every die (values) | **100 % of 1,476,717 values bit-identical** (Tol::DEFAULT: a blast's reach into a hull is measured in the ship's frame; two of 1,060 damage-model arguments differ by one ulp) | | done (mutations: gravity, the cannon's step, the fuse, every damage and blast number tried, the radii and heights, the gun rebuild, the decoy, the dice counts: all caught) |
| *fifth pass* the Marines' body on ngc-infantry (groundsim's `MarineBody` and `MarineHost::body` / `drill_at` over `ngc_infantry::marine::Marine` and `carepose::drill_at`) | (adapter) | src/groundwar/infantry.rs (`InfantryBody`, `InfantryHost`) | every `body.new` / `body.step` / `body.hit` / `body.segHit` / `body.height` / `partAt` / `drill` entry of groundsim.fights / care / wounded, casevac and groundwar's tapes is answered by the adapter and compared with the JS's answer and the body it left; the bodies' whole state (`bodyFull`: the hit rolls' counters, the stance clock, the trunk roll, firedT, deadT) is recorded and compared after each iteration | **121,519 answer / state values checked in the groundsim goldens** (casevac's and groundwar's too, not counted), all inside Tol::DEFAULT; 86 body-iterations stay on the tape: the JS's NaN stance clock (JS defects, below) | groundwarbench section 1 is the infantry crate's (ported there) | done for the body (loadouts: below) |
| *sixth pass* war.js W.update (the tech clocks; the ships' phase as a hook; updateAir: the dying fall, flyTo, cruise, updateLander, updateGunship; the dead taken out (with War::ghosts: what a target still holds); ROT.tick; updateProj (tick.rs); updateGuns: enemiesOf, gunFire, the defence's update and tick with the war as its host (shoot, damage, hitTest, the structures it kills told to their units), the ships' guns rebuilt; GW.update; capture, economy, the LEVIATHAN, the freighters; the 2 s dispatch: research, war.js think or a doctrine's copy between the ground and air arms, the naval mix; AW.frame; deckFrame; the structures' looks; makeAir's own aircraft (`make_air_own`)) | ~420 of 1,195 | src/update.rs (`UpdateHooks`) | update.json.gz: three real headless wars (seed 4 and 23 tech all, 11 default), W.update called in place at 308 steps kept for what happens in them (rounds, missiles, falls, capture, guns built, ship guns rebuilt, tech done, the war's own aircraft, bare guns, think) plus probes (the war's own aircraft, bare guns, ship guns knocked out) and 23 edges a war (each threshold just either side); every other domain's call on the tape with its dice and what it changed of the war, compared as the port finds it; the ships' phase and the decks (deckY, shipAt, the ships' damage models) computed by ngc-naval in the test and compared | **98.786 % of 217,924 "as each taped call found it" and 99.566 % of 1,304,834 after-step values bit-identical, all inside Tol::DEFAULT (worst 8.0e-13: the ships' pose quaternions)**; every die and tape entry in place | economybench 1-2 (tests/economylive.rs: the whole W.update on a quiet host) | done for the war's side (mutations: every threshold of update.rs either side, the clocks, spreads, heights, the ghosts: all caught but two, see notes) |
| *sixth pass* commanderbench's jets' wingman (wingman.js on ngc-air's HORNET / TOMCAT and pilot.rs, recoveryCourse) | (bench) | tests/wingmanbench.rs | closed loop, the bench's carrierWorld | the same numbers as Node's (4 wire at 127 s / 132 s, 110 / 113 m, 221 m, 0.7853981633974483, 10 / 10 traps, 40 m) | **commanderbench wingman 13 / 13** | done |
| *seventh pass* the ground war inside W.update (groundwar.js / groundsim.js / casevac.js on the war: `OnWar` (GwWar over the port's `War` and the program's `UpdateHooks`), `gw_call` (the squad proxies' records in `W.units` kept in step with the ground war's `Proxy`: hp from the war's damage, `P.dead = true` from capture as `captured`, a wiped proxy dead for the war); `War::gone` (what the step took out: casevac reads a Sea Knight's fate from it); `UpdateHooks`'s transports / LZ choice / proxy ids; the raid's, the LEVIATHAN's and capture's feeds) | (glue) | src/groundwar/onwar.rs, src/update.rs, src/war.rs, src/think.rs, src/redai.rs | update.json.gz: 473 steps of three real wars (the old 308 kinds plus steps where the ground war acts, found by a scan pass: landings, the rotary module's hot-LZ choice, launches, proxies, casualties loaded, rounds on ground units, its events; and where the deck's queue moves); each GW call with its Marines' tape (11,672 entries replayed), the calls into the ground war made inside the rotary module's taped calls (11 landings, 8 hot-LZ choices, 13 unload hooks, 4 crash blasts) made again by the port | **99.780 % of 4,570,415 after-step values and 98.904 % of 424,415 "as found" values bit-identical, every value inside Tol::DEFAULT; every die and tape entry in place** | | done (mutations: a proxy's landed flag, capture's `captured`, the raid feed: caught; the war's damage on a proxy and a wipe: not reached by a kept step) |
| *seventh pass* the deck inside W.update (W.deck.update on ngc-naval's `DeckOps`) | (glue) | tests/update.rs | update.json.gz: the deck recorded just before and after its update in each of 473 steps (400 queue entries, every state but moveup), the callers' callbacks (attach with what it put on the catapult, onAirborne, the deck's feed) in the JS's order | **every value equal** | | done |
| *seventh pass* units/defence/sam_hawk.js `createHawkBattery` (engage, busy, rounds, update: the PAR / CWAR, the HPIR laid or sweeping, each job's M192 laid and fired, the rounds' pursuit, hits / time out / ground, reloads, the rails back; fire) | 66 (107-172) | src/defence/hawk.rs (the battery's transforms in a `three::Graph` with buildHawkBattery's numbers; the model's handles' angles and states for the program, named as `ngc_models_ground::sams::HawkBattery` names them) | hawk.json.gz: two scenarios (a hill and effects; flat and quiet), 8 targets (fast and high, slow and low, turning, behind the hill, out of reach, gone, overhead, close in), 10,500 frames, each ONE step from the JS's state, 15 rounds fired, 11 kills, 123,352 dice (samfx's) | **99.987 % of 946,056 values bit-identical, worst 2.5e-16** | | done (mutations: time out, the lay's 0.05 and 1.2 s, the reload, the 65 deg limit: caught; the 40 m kill radius and the 'ground' label's 2 m: not reached) |
| *seventh pass* sim/damagefx.js's particles (`fx.add.spawn` / `fx.mix.spawn` into `ngc_fx::Fx`'s pools, the JS's arguments one for one, the pool's own die when full) | (79) | src/damagefx.rs | damagefx.json: the same 1,600 calls, now with every spawn's arguments | **281 particles, every value EXACT (f32 as the pools keep them); the dice and count unchanged** | | done (mutations: sizes, gravity, colours, the inherited velocity: caught) |
| *seventh pass* the Marines' body with the JS's NaN stance clock (`Marine::stance_t` / `set_stance_t`) | (adapter) | src/groundwar/infantry.rs, tests/common/groundsim.rs | the groundsim, casevac, groundwar and update goldens | **0 bodies left on the tape (86 before); 3 body-iterations carry a NaN clock and run on the port**; 121,853 answer / state values checked | | done |
| *eighth pass* units/air/rotary/rotary.js inside W.update (ROT.update, ROT.tick, war.js makeAir whole, chooseLZ, the transports the ground war reads) on ngc-air's `Rotary` | (glue) | src/rotwar.rs (`RotWar`: `RotWorld` over the war and `RotHooks`), tests/update.rs | update.json.gz: 515 steps of three real wars, the rotary module's whole state before and after each (ngc-air's tests/rothost loaders); rot.update 2,079, rot.tick 515, makeAir 12, chooseLZ 3, each with its tape of the other domains' calls (the squads, the deck crew, the models' dice) and the ground war's entry points made inline | **99.633 % of 464,625 rotary-state values bit-identical (worst 3.7e-12, Tol::DEFAULT); every tape entry and die in place** | | done |
| *eighth pass* units/air/airwar.js inside W.update (AW.update, AW.frame, AW.think, the deck's callbacks) on ngc-air's `AirWar` | (glue) | src/awwar.rs (`AwWar`: `AirWarWorld` over the war and `AwHooks`; `AirState` beside the war), tests/airkit/, tests/update.rs | update.json.gz: air.update 419 (escort, SHRIKE, REAPER, SHAHED, strike), air.frame 515, air.think 33, 515 deck updates on ngc-naval's `DeckOps` with their callbacks into the air war; the air war's state before and after each step | **99.888 % of 202,782 air-state values bit-identical (worst 2.0e-14)** | | done |
| *eighth pass* the sea lanes in the step (`nav.wet`, `nearestWater`, `path`, the air war's `lineClear`) on ngc-world's `Nav` | | tests/update.rs | 24 queries | all equal to the JS's | | done |
| *eighth pass* units/defence/sam_hawk.js: probes of the 40 m kill radius while the round is slow and of the 2 m 'ground' label | | tools/golden/war/hawk.mjs, tests/hawk.rs | hawk.json.gz: + 4 short scenarios (10,860 frames in all; the two old ones byte for byte unchanged) | 99.986 % of 980,322 values bit-identical | | done (mutations 40 -> 39 / 41, 2 -> 1.9 / 2.1: all caught) |
| *sixth pass* tools/sim/report.mjs (wilson, at, cell, aggregate: cells, research, unit contribution, dominance; renderReport; deadBranches) | 130 | src/report.rs | report.json.gz: simreportbench's records and 24 random batches (doctrines, starts, winners, endings, samples (some none), units, research, first events, anomalies, the strike wing, failures and errors, sweeps, round robins, a dominant doctrine, dead branches), 60 wilson intervals | **100 % of 18,966 summary values EXACT; 25 / 25 reports byte for byte** | **simreportbench 11 / 11** | done (mutations: ties, dedupe, the 6 anomalies, both sorts, the median, the alive index, the start, the 't N:' strip: all caught but Rust's round on ties, unreachable with these non-negative numbers) |
| *ninth pass* units/groundwar/marineai.js inside the ground war (`InfantryAi` over `ngc_infantry::marineai::MarineAi`: the members kept in step with the units, the battle map's cover spots as JSON mirrors by index with the claims written back, a rebuilt query's held spots, the log's tail; `MarineAi::unit_gone`) | (adapter) | src/groundwar/infantry.rs, src/runaway/rwworld.rs (`Prepared::query_id`) | the six ground goldens, each battle's `B.mar` recorded whole (gen/gsstate.mjs `marSt`) | **10,501 taped AI calls answered by the port and checked; the AI's whole state compared after every iteration; every value inside Tol::DEFAULT** (groundsim 93.98 / 92.22 / 86.00 %, groundwar 94.86 %, casevac 84.44 %, update 99.81 % of all values bit-identical) | | done (mutations: a target field, the claims: caught; a rebuilt query while a spot is held: not reached) |
| *ninth pass* the Marines' production host (`Marines`: `InfantryRich` over richmarine.js, `InfantryCare` over fieldcare.js's whole loop with the live map; groundsim's `CareHost` extended) | (adapter) | src/groundwar/marines.rs | the ground goldens with field care's state recorded (gen/gsstate.mjs `careSt`) | **205 FC.step checked against the tape (update 154 / 154, groundwar 11, wounded 40): every callback in order with its arguments, `fc.end`'s views and generator** | | field care done; the rich Marine runs, not checked in the war's goldens (155 rich battles' FC.step replay the tape) |
| *ninth pass* units/air/rotary/squad.js (createSquad: deploy, stick, embark, boarded, boardNow, clear, center, hit, killAll, garrison, update; rotary.js's shooter / count; ch46troops.js keepAboard) + the figures' scale die + the transports' models' dice (`ModelDice`) | 122 | src/squad.rs, src/rotwar.rs (`squad_pool`, `ModelDice`), src/groundwar/groundwar.rs (`Stick` with the ground and the dice) | update.json: the squads recorded whole each step (`peopleOf`) | **565 squad calls, 39 stick updates, 16 model builds checked (answers, dice counts); the squads compared after every step; all 6,869 dice of the 515 steps drawn by the port** | | done |
| *ninth pass* a war with no tape (every domain on its port, held for the war; the TASK FORCE commander's orders) | (host) | tests/nativewar.rs, src/awwar.rs (`send_escort`, `AirState::held`) | none (no JS golden behind it) | invariants only | **simbench 10 / 12** (first contact and the Tomcats' order printed) | done (the strike wing, the telemetry, the player: not wired) |
| units/commander/fleet.js (FLEET_TYPES, createFleet: reset, type, has, take, give, lose, buy, total, losses, spent, strip, the 80-entry log) | 57 | src/fleet.rs (table generated from the JS) | fleet.json: the table; 5 random scripts of 100 operations, the whole ledger after each | 100 % (EXACT) | techbench's "fleet ids gated by the board exist in FLEET_TYPES" (now 70 / 98 of techbench; the rest grep the JS) | done |

## Notes

- **Tapes.** think() builds through war.js's makeAir / buildAA / makeShip (the rotary, defence and naval modules, with
  dice of their own) and asks the sea lanes. tools/golden/war/think.mjs wraps those three (loader patch) and records,
  per call: every Math.random value drawn, each builder call with its arguments, the dice cursor before and after it
  and what it made, each nav query and its answer. The Rust test (`tests/think.rs`) gives think a dice source that
  replays the draws and builders that check they are called at the recorded cursor and skip it to where the JS's
  builder left it: a die think draws out of place fails the test. The same harness will take commanderai.js and the
  rest of war.js's tick.

- **war.js is tested one call from recorded states.** war.js keeps its rules inside `createWar`; the exporter
  (tools/golden/war/war.mjs) registers a loader that appends `W.__int = { updateEconomy, updateCapture, ... }` to
  war.js's source as Node loads it (the oracle file is not changed; the exporter fails if the patch point moves).
  It runs real headless wars (tools/sim/headless.mjs) and at probe steps records the state, makes one call, and
  records the result and the state after. Some probes perturb the live war first (a richer store, a flattened
  building, a pad nearly taken) to reach the rarer branches; the run stays deterministic. The exporter takes 45 s
  and writes the baked ground table to tools/runs/sim (ignored by git) on its first run.
- The cross-domain calls in those rules are `war::WarHooks` (`GW.presence`, `W.setOwner`'s effects): the test
  replays the recorded values ("a tape").

- The war reads one generator for every die (`dice::Dice`, the JS `Math.random`): `Counted` keeps the cursor the
  goldens record. damagecore's `rng` is passed to each call that draws, not captured.
- `toFixed` (telemetry's `+x.toFixed(1)`) rounds ties to the larger magnitude in JS and to even in Rust's
  `{:.N}`: `jsfmt::to_fixed` rounds the exact decimal expansion itself (TODO(ngc-core): it belongs beside
  `js_num_str`).
- The telemetry reads a `WarView` (what the war shows it) with entities named by stable ids; the JS marks the
  entities themselves (`_simDown`, `_simSeen`, its `known` Set of objects). The port keeps those marks in
  insertion-ordered id sets. A unit that left `W.units` is still read by the JS through `known`: the caller passes
  the last states of the units removed since the previous sample.

- **sim/zone.js is the `terrainH` the world port was waiting for:** `SimZone::new()` (owns the lived-in world's `Net`),
  `terrain_h`, `exact`, `terrain_h0`, `is_water`, `bake` / `use_grid`, `nav_ready`, `pads[i]`, `bases`, `hards`.
  The world port's `zoneItems(hf)`, `createNav` and the zone solid take any height function: give them
  `|x, z| zone.terrain_h(x, z)`.
- Query order matters (the `Net` generates itself as it is asked): the golden is one script, the test replays it in
  order. createZone's own order is kept: islandH at the cave sites in tier order (BASES), then at the open sites in
  island order (PADS), then planHards island by island (IRONHOLD's keep-out ray first, then 120 rays, then
  `clearedAt` along the best candidates).
- planHards sorts its candidates with a consistent comparator (`a.score - b.score`) on up to 120 elements: V8's
  TimSort is stable there, so a stable `sort_by` gives the same order (no `v8_sort` needed).
- `Z.bad` names the callers from a JS stack trace; the port has no stack and always says "by ?" (what the JS says
  when no game module asked, as in the exporter).
- Timing (dev profile, opt-level 2): createZone 0.77 s (JS 1.7 s), the bake 5.1 s (JS about 12 s).

## JS defects carried

- *(ninth pass, a JS fact)* **A run's dice depend on what the process built before**: mv22model.js draws its RUNAWAY
  stencil (`glyph`, 600 dice) the first time a run builds an Osprey and caches the decal by name, so the first MV-22 of a
  process draws 602 dice and every later one 2 (`rotwar::ModelDice::stencil_made`; SIM MODE's three.js UUIDs have a
  stream of their own, these do not). Ported as is.
- *(ninth pass, a JS fact)* **A squad outlives `dispose()`** (squad.js only takes it off the scene) and **an evacuated
  Marine stays in the Marine AI's member index** after groundsim splices him out of his squad. Ported as is.
- *(sixth pass)* **A WASP strafes a removed unit** (war.js updateGunship): the war takes a dead Sea Knight out of W.units,
  but a gunship holding it as its target reads the removed object's last place until its next retarget (up to 1 s): it
  circles and fires at where the Sea Knight was. Ported as is (War::ghosts).
- *(sixth pass)* **report.mjs's "wars still going" counts the wrong records** when a record has no samples:
  `s.filter((x, i) => ok[i].time >= t * 60)` indexes the list filtered by `filter(Boolean)` against the unfiltered `ok`.
  Ported as is (report.rs).
- *(fifth pass)* **checkShip's explosions run on the wall clock** (war.js): six `setTimeout(..., i * 450)` explosions along a
  sinking hull draw three dice each when they fire: in SIM MODE after the run (the loop never yields), in the browser
  between frames, so the war's dice after a sinking depend on real time. Not drawn by the port (tick.rs, `check_ship`); the
  fires' and oil slicks' 26 dice, drawn in step, are.
- *(fifth pass)* **A Marine's stance clock goes NaN** (groundsim.js `richState` back to the cheap body: `M.stanceT = S.stanceT`
  copies the rich rifleman's clock into a body whose `M.stanceDur` was never set; marine.js's next step makes it
  `stanceT + dt / undefined` = NaN, and the body's stance is frozen from then on: no new transition, never 'moving',
  `segHit`'s prone capsule never used). ngc_infantry's Marine keeps its state as JSON, which holds no NaN and reads
  undefined as 0, so it cannot carry this: such a body stays on the JS's tape (tests/common/groundsim.rs `CBody`, counted).

- **updateBattleship's building target** (war.js): `for (const I ...) if (I.owner === 1) for (const s ...) if (...) { tgt = _w.set(...); break; }`:
  the `break` leaves only the inner loop, so the LEVIATHAN's railguns train on the first building in reach of the LAST
  of our islands in the list, not the first. Ported as is (orders.rs).
- **SIM MODE's ground war is not reproducible across machines** (units/groundwar/groundsim.js + gwmap.js): each
  island's battle map bakes its height grid on a wall-clock budget (`maps.tick(ctx.bakeMs ?? 2)` every step: rows are
  baked until 2 ms of real time have passed; tools/sim/headless.mjs never sets `bakeMs`). Until a map is `ready` the
  battle reads the exact ground, after it the bilinear grid (and the cover spots are rebuilt from it): the step at
  which that switch happens, and so every result after it, depends on the CPU's speed and load. Not ported yet
  (gwmap.js waits, see below); the port should take the bake's progress as an input (rows per step) so a replay can
  give the JS's, and SIM MODE should bake with a row budget instead of a time budget. Flagged for the orchestrator.
- *(third pass)* **The STRIDER's hanging arm** (strider.js pose): `add3(add3([0, 0, 0], sh, T.u, -0.62), sh, T.f, 0.05)`:
  add3 writes `sh + T.f * 0.05` into its first argument, over the inner result, so a disarmed or downed machine's
  hand target is 5 cm in front of the shoulder instead of 62 cm below it (the arm folds up). Ported as is (strider.rs).
- **W.orderCarrier takes orders from a carrier that has just begun to sink** (`!u || u.sinking`: `sinking` is 0 on
  the frame she is hit to 0 hp). Ported as is.

## Tenth pass notes (branch ngc/native-sim, with the crate ngc-sim)

The tenth pass's State block is in `findings/native-sim.md` (one agent, one block). What it changed in ngc-war:
- tests/nativewar.rs moved to `ngc-sim` (src/host.rs, tests/headless.rs, tests/simbench.rs): the same war, digest for
  digest (seed 4, ten minutes: 64161846694c929a, 326,979 dice).
- `War::fx: Vec<WarFx>` (war.rs), cleared at `W.update`'s start, pushed by `shoot` (orders.rs), `updateProj`'s round
  ends (tick.rs: the wet test the port had computed and dropped is its `wet`), `blast`, `damage` (not the player's),
  and a destruction (a gun mount, an aircraft, a ship starting to sink, `killStruct`). A record for the program only:
  nothing reads it. Two test literals of `War` gained the field (tests/common/warstate.rs, ngc-naval's
  tests/common/mod.rs).
- `Proj::id` and `War::shots` (orders.rs `shoot` numbers each round: the telemetry's `b._simSeen` needs an identity;
  `WarFx::Shot` / `Impact` carry it). Goldens compare rounds field by field in JSON: none reads the id.
- `War::drop_bomb`, `fire_jet_gun`, `fire_missile` (war.js `W.dropBomb`, `W.fireJetGun`, `W.fireMissile`: the strike
  wing's bombs and the player's shots).
- awwar: `deck_launch_new` (`AW.deckLaunch` for a jet not in `W.units`: the strike wing's Hornets) and `join`.
- The strike wing (strike.rs `StrikeWing`) now flies in the native war: see findings/native-sim.md.
- Milestone 3 (the player): `War::fire_bullet`, `fire_rocket`; `AwHooks::deck_recovery` (default false) answered
  through `AwWar`'s `AirWarWorld::deck_recovery` (airwar.js `frame`'s `W.deckHooks?.recovery?.()`: the port's air
  war had answered false); `DefUnit::lock_full` public.

- sim4 (findings/native-sim.md, "Field care without the copies"): groundwar/marines.rs field care works on the war's
  own rich models (ngc-infantry's `CareUnit<Rc<RefCell<RichMarine>>>`): `CareState::units: Vec<marines::CareUnit>`,
  `care_unit` returns it; the copies in and out (0.43-0.63 ms of a battle's step) are gone, every digest the same.

## Ninth pass notes

### State at the end of the ninth pass (kept for the record)
- Branch `ngc/native-war9` off `ngc/native` 168c38ed (brief `war9.md`). Head: see `git log`.
- Done and committed: goal 1 (the Marine AI's adapter: `InfantryAi` in src/groundwar/infantry.rs over
  `ngc_infantry::marineai::MarineAi`; gen/gsstate.mjs `marSt` records each battle's `B.mar` whole; tests/common/groundsim.rs
  `CAi` checks every taped AI call; all 10,501 AI entries of the six ground goldens answered by the port). Goal 2: the
  production `Marines` host (src/groundwar/marines.rs: bodies, AI, `InfantryRich`, `InfantryCare` on FieldCare::step;
  groundsim's `CareHost` gained `marine_ai` / `island_pad` / `h_at` / `world_at`); gen/gsstate.mjs `careSt` records field
  care's own state; `CFc` checks each `FC.step` (callbacks in order, `fc.end`'s views and cursor): update 154 / 154,
  groundwar 11, wounded 40; battles with a rich Marine still replay the tape (care 87, wounded 68).
- Goal 3: squad.js ported (src/squad.rs: `Squad`, `SquadPool`, `PoolStick`); `RotHooks::squad_pool` routes the rotary
  module's squads and the ground war's landing sticks to it (`squad_begin` / `squad_end` let the test check each call);
  `ModelDice` (the transports' builds' blade phases); update.mjs records the squads whole (`peopleOf`): 565 squad calls,
  39 stick updates, 16 model dice on the port; every one of the 6,869 dice of the 515 steps now drawn by the port.
- Goal 5: tests/nativewar.rs: a war built from a seed as headless.mjs does, every domain on its port (Navy, DeckOps
  held for the war, Rotary, AirWar, GroundWar on `Marines`, SquadPool, the naval deck crews on ngc-naval `DeckCrew`,
  CommanderAI), no tape; simbench ported (10 checks pass, first contact printed: needs the strike wing). awwar:
  `send_escort`, `AirState::held` (a pilot's target that left W.units stays readable, as the JS object does).
- Checks at this commit: cargo test -p ngc-war 43 binaries green (nativewar 60 s); fmt, clippy (ngc-war) clean.
- ngc-air change (a): `AirKind::Strike` (a4f6ad97). Findings written (Notes below: the wiring list a program follows, the
  W.update table). `node tools/golden/all.mjs war/` at a4f6ad97: 30 / 30 deterministic, 32 files, no golden changed;
  `all.mjs air/`: 40 / 40, 41 files, no golden changed; cargo test ngc-war 43, ngc-air 61, ngc-naval 19 binaries green.
- In progress: nothing uncommitted. Next: "For the next agent (after the ninth pass)": goal 4 (a wipe probe: one try
  reverted, see Notes), the rich Marine against the care goldens, ngc-air (b) and (c), the strike wing in the native war.
- Do not trip over: `gen` is a reserved word (edition 2024): the query's number is `Prepared::query_id`. Scratch files are
  prefixed `war9-`. The stale-cover path (a query rebuilt while a Marine holds a spot) is reasoned, not reached by a golden.

### Notes
- **The Marine AI on the infantry port (goal 1): `groundwar::infantry::InfantryAi`.** In the JS the AI's members ARE the
  ground war's units; the infantry AI keeps them as JSON. Before each call the units' fields (place, `alive`, `able`,
  `laws`, `frags`, `gl`, `role`) and their `MarAi` views (what groundsim and field care wrote: a firing position moved
  ashore, a grenade thrown, the host's peace, a medic's errands) are written into the AI's objects, after it the views
  are read out. A man who leaves `GS.units` (`MarineAi::unit_gone`: evacuated, which also takes him out of his squad as
  `S.members.splice` does, or his body removed) keeps his last fields. The battle map's cover spots go to the AI as
  JSON mirrors by their index in `W.allCover`, the claims written back after the call; a spot the AI holds (`a.cover`)
  is an object of one query in the JS, so when gwmap.js rebuilds the query (`Prepared::query_id` changes) the handle
  becomes the spot as it last was (reasoned: no kept step rebuilds a query while a Marine holds a spot). The log grows
  for ever in the JS: its length and last six entries are compared. The recording (gen/gsstate.mjs `marSt`, a loader
  patch exposing `R` and `byMember`) is the encoding of tools/golden/infantry/marineai.mjs `read()`; field care's keys on
  the squads (`cares`, `care`, `quietT`, `lastThreat`) and groundsim's (`B`, `marines`) are left out of it.
  **Counted: 10,501 taped AI calls now answered by the port and checked** (groundsim.fights 1,666, care 1,979, wounded
  2,301, casevac 1,071, groundwar 1,683, update 1,801; the seventh pass counted 10,423 in older goldens). Mutations: a
  target's `firing` left out, the cover claims not written back: both caught.
- **The production Marines' host (goal 2): `groundwar::marines::Marines`** (bodies, `InfantryAi`, `InfantryRich` over
  `richmarine::RichMarine`, `InfantryCare` over `fieldcare::FieldCare::step`, `fragmentHits`, loadouts, one inventory
  arena and item allocator for the war), after Sol's calls (CDX-20261113-013 / -014) and his battle harness
  (tools/golden/infantry/_support/warbench), with the battle's live map in place of the harness's fixed one: groundsim's
  `CareHost` gained `marine_ai(b)`, `island_pad(b)`, `h_at`, `world_at` (careWorld's `worldAt`). Field care writes its
  clocks on the AI's squads (the same objects in the JS) and the men's intent; both go back into the AI. **Checked
  against the tapes:** gen/gsstate.mjs `careSt` records field care's own state (the module, each battle's CCP cache and
  squads' jobs and clocks, the full casualty records); `CFc` (tests/common/groundsim.rs) runs the port's field care, each
  callback checked against the tape (order, arguments, `rtd`'s answer) and `fc.end` (the men's views, groundsim's
  generator) compared: **update 154 / 154 FC.step on the port, groundwar 11, groundsim.wounded 40**; a battle with a rich
  Marine still replays the tape (care 87, wounded 68: his models are not recorded). Mutation: groundsim's generator not
  written back: caught; the island's pad swapped: not reached (the CCP is cached in every kept step). **The rich Marine
  runs (ngc-infantry's goldens prove it) but is not checked against the war's goldens**: that needs his rifleman,
  soldier, medical and inventory recorded whole in gsstate.mjs (the next agent's).
- **The people in the helicopters (goal 3): `squad` (squad.js ported).** In SIM MODE three.js draws its UUIDs from a
  stream of their own (headless.mjs), so the figures' builds draw none of the war's dice except one: figures.js
  `buildFigure`'s scale (`o.scale ?? 0.95 + Math.random() * 0.1`, squad.js never gives a scale), drawn before the
  figure's phase. `RotHooks::squad_pool` routes every `Squads` call of the rotary module to the pool (`squad_begin` /
  `squad_end` bracket each: the test checks the call against the rotary tape there), and a landing's stick in the ground
  war is the same squad (`PoolStick`; `Stick::update` now takes the ground (`GwWar::ground_y`) and the dice). A squad
  outlives `dispose()` (which only takes it off the scene: the ground war goes on updating the stick). `ModelDice`: the
  CH-46's and MV-22's builds draw their blade phases (two dice), and the first Osprey of a run the RUNAWAY stencil's
  600 (mv22model.js `glyph`, cached by name: **a war's dice depend on what the process built before**, as the eighth
  pass found for the lazily built tables). update.mjs records the squads whole (`peopleOf`). **Counted: 565 squad
  calls, 39 stick updates and 16 model builds checked; all 6,869 dice of the 515 steps are drawn by the port** (304 were
  the tape's). Left on the rotary tape: the deck crew's `crew.new` / `crew.update` (333 entries, no dice; the native war
  runs them on ngc-naval's `DeckCrew`, unchecked against the tape). The figures (`FigureLibrary::build_counted`,
  `pose_counted`, CDX-028) are the program's: no war die in SIM MODE.
- **Goal 4 (a squad wiped out): not done.** Tried: a probe in update.mjs (every 3,600 steps, a RUNAWAY blast of power
  2,000 on each man of a formed TASK FORCE proxy, through groundsim's own `GS.blast`) plus a kept-step kind 'wipe'. It
  reached no wipe in the three wars and its dice changed them so much that the recording kept 437 steps instead of 515:
  reverted (update.mjs and its golden as before). A probe that does not perturb the wars needs its own short war (or the
  groundwar.mjs stub war, whose proxies are formed by a Sea Knight's stick): the next pass.
- **The ngc-air changes:** (a) made: `AirKind::Strike` (`as_str` 'strike', hp 4 and r 4.5 from strike.js's STRIKE, cost NaN,
  no branch in `AirWar::update`); `awwar::STRIKE_KIND` is it now (the update golden passes unchanged; one line in
  ngc-air's tests/airwar_golden.rs, an exhaustive match, takes the new kind with the SHAHED's `unreachable!`). (b)
  `AirWarWorld::model` and (c) `&mut self` on the deck and nav queries: not made (time; `models_due` and `AwWar`'s
  RefCell stand).
- **A war with no tape (goal 5): tests/nativewar.rs.** `run_war(Cfg)` builds the war as tools/sim/headless.mjs does
  (the zone's baked ground and `navReady`, the fleets' starting spots, main.js's opening store, both trees, the research
  policies, `W.reset`), holds every domain for the whole war and steps `W.tickSea`, `W.update`, the TASK FORCE's
  `C.update` (think every 2 s, a Sea Knight shot down marks its island). Seed 21 takes FORGE at 139.23 s and SANDBAR at
  157.83 s, the JS's 139.23 s first capture (its decisions at 1, 35, 109 s are the JS's too); the wars are not compared
  value for value. **simbench on native wars: 10 checks pass** (same seed same war, another seed another war, the
  doctrine copy replays war.js think() exactly, no NaN or runaways, the TASK FORCE gives orders and spends, the RUNAWAY
  builds, research under tech=default on both sides, the TASK FORCE takes islands (2 -> 9), every sample finite, the
  speed: 75 s per simulated hour). Not asserted: "first contact inside 8 minutes" (the JS's first round is the AI Hornet
  strike wing's bomb at 6.4 min; the strike wing is not wired), "Tomcats only after FLEET AIR DEFENCE" (the decision log
  against the tree's). warsimbench (the CLI: many wars in workers, its report) is not ported: its checks are the
  report's, which report.rs already passes on recorded data. The summary printed (seed 4, ten minutes, 4.4 s wall,
  0.24 ms a step; `cargo test -p ngc-war --test nativewar -- --nocapture`):

  ```
  a native war: seed 4, 18000 steps, 600 s of game time in 4.39 s wall (0.244 ms a step, worst 10.0 ms); 326979 dice
  units at the start (side type): {"1 carrier": 1, "2 carrier": 1}
  units at the end: {"1 carrier": 1, "1 drone": 2, "1 escort": 1, "1 squad": 4, "2 battleship": 1, "2 carrier": 1,
                     "2 freighter": 5, "2 gunship": 8, "2 reaper": 1, "2 squad": 3, "2 transport": 2}
  islands: neutral 5, TASK FORCE 5 (from 2, at most 5), RUNAWAY 7; materiel 14 / 22
  made: air drone (side 1) 6, gunship 8, transport 3; ships: battleship 1, freighter 7, both carriers
  landings 7, escorts launched 1; ground war at the end: 36 Marines and 25 machines alive, 3 KIA, 1 WIA
  islands changing hands (t, island, owner): (139.2, 9, 1) (157.8, 16, 1) (318.2, 10, 2) (357.6, 12, 1) (524.0, 15, 2)
  ships: carrier 1 at (-166, 441) hp 600; carrier 2 at (1937, -1800); battleship at (1180, -1100) hp 420; 5 freighters
  ```

  Two fixes the native war needed: `awwar::send_escort` (the commander's CAP order) and `AirState::held` (a pilot's
  target that has left `W.units` stays readable, dead, as the JS's pilot holds the object: without it ngc-air panics
  "contact not in W.units"). The rotary module's deck crew (`crew_new` / `crew_update`) must walk: embark.js waits for the
  chock men to reach their posts (`seg >= 1`) before the Sea Knight lifts; ngc-naval's `DeckCrew` gives the walk.
- **What a program must do to hold such a war** (tests/nativewar.rs is the reference; each item names the call):
  1. *Once, at the start:* `SimZone::new()`, its baked table (`bake` / `use_grid`) and `nav_ready()`; `War::on_islands`
     with both `Tech` trees; `w.carrier_start` / `w.enemy_start` from the zone; `w.p` = the opening store (90 materiel,
     250 fuel, a 600 l tank); a `Navy::new(4.0)` (the sea) and a host holding: `Rotary`, `AirState`, `GroundWar` (made in
     `reset_domain("GW.reset()")` over `GroundSim::new(terrain, islands, 1980, Marines::default(), rich, care: true,
     full: false)` and `GroundWar::new(sim, ear)`), `DeckOps` (made in `"W.deck.reset()"`), a `SquadPool`, `ModelDice`,
     the rotary deck crews (ngc-naval `DeckCrew` by id), one id allocator for ships, aircraft, proxies and deck entries;
     then `w.reset(host, dice)` (structures sized by kind: hq 9 x 12, shipyard 13 x 14, fuel 10 x 8, factory 10 x 9,
     radar 9 x 9; ships by `Navy::make_ship_in`, their guns' mounts from `refit_guns`); the research policies
     (`install_research`); `CommanderAI::new(doctrine, has_strike)`; the dice: `Sfc32::new(seed)` (SIM MODE's
     `Math.random`), one stream for everything.
  2. *Each frame, in order:* `navy.tick_sea(dt)`; `w.update(dt, &player, peace, RedPlans::Doctrine(&red), host, dice)`
     (inside it the host answers, in the war's order: the ships' phase (`navy.update_ships`, then the ships' poses, their
     guns' world places, `w.place_ship_guns`, `w.sync_defence`), each rotary unit (`rotwar::rot_update`), each air unit
     (`awwar::air_update`), `rotwar::rot_tick`, the rounds (`TickHooks::seg_hit` / `gw_blast` on the ground war,
     `deck_y` / `ship_at` / `ship_hit` on the navy), the ground war (`gw_call(.., |gw, ow, d| gw.update(ow, dt, peace, 3,
     d))`, `gw.think` every 2 s), the deck (`DeckOps::update` with the air war's callbacks: `awwar::deck_*`), the air
     war's frame and think, makeAir (`rotwar::make_air`), the sea lanes); then the commander (`think_t` every 2 s:
     `CommanderAI::think` with `TaskForceOrders` on `w.send_drone`, `w.order_aa`, `awwar::send_escort`,
     `w.upgrade_carrier`, `w.order_carrier`).
  3. *What it reads back to draw:* `w.units` (every unit: `ty`, `side`, `p`, `v`, `yaw`, `pose` (ships: position and
     quaternion), `dead` / `dying`, `hp`; the rotary units' attitudes and rotor states are `Rotary::units[k].craft`, the
     air units' `AirState::units[k].ai.a` (the airframe: position, quaternion, gear, flaps, hook, the catapult's tow);
     `w.islands` (owner, each structure's `kind`, `alive`, `hp`, `building`, the guns' turret yaw and pitch from
     `w.defence`); `navy.ships` (each hull's motion: heave, pitch, roll, the sea's `sea_y`); `w.proj` (the rounds in
     flight: kind, position, velocity); the ground war (`gw.sim.units`: every Marine's `MarBody` (stance, gait, place,
     yaw), his `MarAi` (aim, fire), `rich` (the rifleman's pose); every machine's sim (the STRIDER's feet, the hover tank's
     and the MBT's attitude); `gw.sim.proj`; `gw.sim.events` (shots, impacts, blasts, steps: the effects and sounds));
     the squads (`SquadPool`: each figure's place, yaw, `pose` (state, phase), `scale`, `visible`); the deck crews
     (`DeckCrew::poses`); the deck's queue (`DeckOps::entries`, its directors); the effects the war spawns into ngc-fx
     (`damagefx`); the feed (`IslandHooks::feed`, the air war's and casevac's).
  4. *Not wired yet* (each a host to write, its port done): the AI Hornet strike wing (strike.rs: `StrikeWar`;
     `strike_out` / `strike_launch`), the telemetry's sampling (telemetry.rs on a `WarView`), the player (SIM MODE has
     none: `deck_player`, `hurt_player`, the gunship's hunt of him), the figures and models (the program's).
- **How much of a W.update step the port computes** (update.json):

  | | sixth pass | seventh pass | eighth pass | ninth pass |
  |---|---|---|---|---|
  | steps | 308 | 473 | 515 | 515 |
  | dice drawn by the port's own code | 806 of 2,961 | 2,355 of 6,301 | 6,565 of 6,869 | **6,869 of 6,869** |
  | tape entries answered by the port (W.update level) | 1,979 of 4,730 | 4,358 of 8,224 | 8,822 of 8,825 | 8,822 of 8,825 (the telemetry's onOwner: the program's) |
  | the Marines' tape inside the ground war's calls | replayed | 11,672 replayed (bodies checked) | 11,672 | 12,509 entries: every one checked by the port (bodies, 1,801 AI calls, 154 FC.step with their callbacks, 39 stick updates) |
  | the rotary module's tape (squads, deck crew, models) | | | replayed (304 dice) | 565 squad calls and 16 model builds checked; the deck crew's 333 (no dice) replayed |
  | still replayed | | | the Marines, the squads, the deck crew, the models | the rotary deck crew's members (no dice) |

## Eighth pass notes

### State at the end of the eighth pass (kept for the record)
- Branch `ngc/native-war8` off `ngc/native` b653da6d (brief `war8.md`). Head: see `git log`. The pass is finished.
- Done and committed: goal 1 (the helicopters on ngc-air's `Rotary`: src/rotwar.rs, gen/rotstate.mjs), goal 2 (the air
  war on ngc-air's `AirWar`, the deck's callbacks routed to it: src/awwar.rs, gen/airstate.mjs, tests/airkit/), goal 3
  (makeAir whole; the sea lanes on ngc-world's `Nav`), goal 4 (the HAWK probes; the 'pstrafe' kept steps; the proxy wipe
  is not reached and the war's damage on a proxy is unreachable: see Notes), goal 5 (Notes), the findings.
- Checks at this commit: `cargo test` ngc-war 42 binaries (66 passed, 1 ignored as before), ngc-air 61, ngc-naval 19,
  all green; fmt and clippy (war, air, naval) clean; `node tools/golden/all.mjs war/`: 30 / 30 deterministic, 32 files,
  no golden changed. update.json.gz 28.5 MB (was 20.1 MB), hawk.json.gz 2.3 MB.
- In progress: nothing uncommitted. Next: "For the next agent (after the eighth pass)".
- Do not trip over: update.mjs imports air/_support/rottape.mjs FIRST (squad.js patched as Node loads it), then
  gen/rotstate.mjs and gen/airstate.mjs (airwar.js instrumented); scratch files are prefixed `war8-`.

### Notes
- **The helicopters inside the step (goal 1): `src/rotwar.rs`.** `RotWar` is ngc-air's `RotWorld` over the port's
  `War` and the program's `RotHooks` (an `UpdateHooks` + `Squads`): the ground (`terrain_h`, `deck_y` through the hooks
  the war's rules use), the units (with the ghosts), the carriers (the naval motion through `ship_motion`), islands,
  structures, `pick_expansion`, `shoot` into `W.proj`, `blast` (the war's damage and the ground war's through
  `TickHooks::gw_blast`), the defence's smoke and RWR are the war's; the decks' motion, the listener, the ground war's
  hooks (`hot_lz`, `landing`, casevac's unload: the program runs them on its `GroundWar` with `gw_call`), the models'
  dice, the deck crew and the people's squads are the program's. `rot_update` copies the war's `Unit` into a `UnitRec`
  and back; `make_air` is war.js makeAir whole (`Rotary::make` with the tech tree's `hp.<type>`, or `make_air_own`);
  `transports` / `set_lz` / `choose_lz` read and write the rotary module's own state (`u.lz`, `u.rot.AI.phase`,
  `u.rot.deployed`); the ground war's `u.hotChecked` is the program's (a map). `UpdateHooks::choose_lz` now takes
  `&mut War` (the LZ choice reads the ground and the structures). `RotEvent` is a trace of what the module did to the
  war (the test checks it against the JS's).
- **The golden**: update.mjs imports air/_support/rottape.mjs (squad.js's squads become proxies whose every call is
  on a tape) and gen/rotstate.mjs (rotary.js, the unit wrappers, embark.js, deckcrew.js and casevac.js instrumented as
  rotaryhost.mjs does, but the ground queries: the port answers those). Each step records the rotary module's whole
  state (rotaryhost.mjs's `unitSnap` for every unit it flies, those its crews still hold, its crews and squads, its
  clock: ngc-air's tests/rothost/mod.rs loads it, included by path) before and after; each ROT.update / ROT.tick /
  makeAir entry carries the TAPE of what it asked of other domains (`rt`: the squads, the deck crew, the models' dice;
  the war's calls, checked) and, as before, the ground war's entry points it reached (`gin`, now made by the port as the
  rotary module reaches them, with their Marines' tapes). The exporter's casevac wrapper lost the hook's `__cv` mark
  (an exporter artifact: the snapshot said `cv: false` for a Sea Knight casevac had taken); fixed.
- **The air war inside the step (goal 2): `src/awwar.rs`.** *How a unit's pilot reaches the air war (the choice):* the
  war keeps its `Unit` for every unit (what its rules read); the air war's own state of what it flies (the pilot that
  owns the airframe, or the SHAHED's point mass, and the air war's fields) is ngc-air's `AirUnit`, kept beside the war
  in `AirState::units` under the same id. Around every air call `pull` copies the war's record into the air units (the
  place and velocity: `u.p` *is* `u.sim.pos` in the JS and the war's dying fall writes it; hit points, flags, `ph`,
  decoys) and `push` copies them back. Nothing in the war's own code or records changes, so every existing golden stands
  (the smallest change); the alternative (the war adopting `AirUnit` in `Unit`) would have changed the war's records and
  every golden that holds them. The war's strike jets (sim/strike.js's HORNETs, flown by `AW.update` too) are `AirUnit`s
  of `STRIKE_KIND` = `AirKind::Shahed` with no drone: airwar.js has no branch for 'strike', and that kind takes none of
  `AirWar::update`'s, `frame`'s or the escort-only radio calls' branches (a stand-in; request below). strike.js's
  `opts.onAirborne` / `onCancel` (the pilot to 'climb', the jet written off) are made by the program.
- *The deck's callbacks* (`attach`, `onSpot`, `onUnspot`, `onAirborne`, `onCancel`) now go to the air war: the test runs
  ngc-naval's `DeckOps` from the JS's deck just before its update with each entry's tow and catapult taken from the
  port's airframes (and compared with the JS's), its callbacks into `awwar::deck_*`, the tow copied back onto the
  airframes; what they did to the war is compared after (no longer replayed).
- *JS fact found:* a strike jet can sit in the deck crew's queue while neither `W.units` nor `AW.pending` holds it
  (seed 11, step 13566: RAIDER 302 goes onto cat 1 from such an entry; its callbacks still fly it). The exporter records
  such jets with the air units (gen/airstate.mjs: the deck's entries mapped to their units at `deckLaunch`).
- *The models' builds* (`buildShrikeModel` & co.) are on the air tape with their dice (none in SIM MODE): ngc-air's
  `AirWarWorld` has no hook for a build, so `AwHooks::models_due` draws the dice of any build due before the next die and
  the next new unit (request below). `AwHooks::aam_id` names the air-to-air rounds as the JS's objects (`aamIds`).
- *The golden*: gen/airstate.mjs (airwar.js instrumented: its H and ctx wrapped onto the air tape, the TOMCAT's rng made
  readable as airwar.mjs does, the launch's `what`); each step records AW's state (the pending units), every unit it
  flies (airwar.mjs's `unitSnap`: the pilot, its FD, the airframe; ngc-air's tests/common and tests/pilotkit load them,
  included by path through tests/airkit/), the carriers' recovery-turn marks, before and after. A SHAHED's `ph` is
  'NaN' (war.js adds a frame to `undefined`). The pilots' anchor `y` compares -0 as 0 (JSON).
- **The sea lanes (goal 3)**: `wet` / `nearestWater` / `path` (and the air war's `lineClear`) answered by ngc-world's
  `Nav` on the zone's ground (`SimZone::nav_ready`), compared with the JS's: 24 queries, all equal. Left on the tape:
  the telemetry's `onOwner` (3 entries: the program's hook).
- **Probes (goal 4)**: the HAWK's 40 m kill radius while the round is slow and the 2 m 'ground' label, each just either
  side (hawk.mjs: four short scenarios at the end, the places found by search on fresh batteries off the record; the two
  old scenarios byte for byte unchanged): mutations 40 -> 39 / 41 and 2 -> 1.9 / 2.1 all caught (the label needs the
  effects on: it is what the end looks like). A gunship strafing a squad proxy: kept by a new reason ('pstrafe', 14 steps
  a war: the WASPs the probes make hunt the proxies; their rounds go to the Marines through GW.segHit). **Not
  reachable:** the war's own damage on a proxy: war.js's `targets()` skips `noHit` units and the proxies are `noHit`
  ("squad proxies are hit man by man, through GW"), so `proxies_in`'s hit-point copy only ever copies the ground war's
  own count (a mutation of it passes: unreachable, not untested). A proxy wiped out needs the ground war to kill every
  Marine of a squad; no kept step does, and a probe would have to kill the squad inside groundsim (the Marines' domain,
  still on the tape): left for the Marines' adapter.
- **How much of a W.update step the port computes** (update.json):

  | | sixth pass | seventh pass | eighth pass |
  |---|---|---|---|
  | steps | 308 | 473 | 515 (the 473 + 42 'pstrafe') |
  | dice drawn by the port's own code | 806 of 2,961 | 2,355 of 6,301 | 6,565 of 6,869 (the rest: the people's squads, the deck crew, the sticks: other domains') |
  | tape entries answered by the port and checked | 1,979 of 4,730 | 4,358 of 8,224 | 8,822 of 8,825 |
  | the helicopters (ROT.update, ROT.tick, makeAir, chooseLZ, the transports) | replayed | replayed | ngc-air's `Rotary` (rot.update 2,079, rot.tick 515, makeAir 12, chooseLZ 3) |
  | the air war (AW.update, AW.frame, AW.think) | replayed | replayed | ngc-air's `AirWar` (419 + 515 + 33) |
  | the deck's callbacks | replayed | replayed | ngc-air's `AirWar` on ngc-naval's `DeckOps` |
  | the sea lanes | replayed | replayed | ngc-world's `Nav` |
  | still replayed | ROT.*, AW.*, the deck, the ground war, makeAir, the sea lanes | ROT.*, AW.*, makeAir, the sea lanes, chooseLZ, the deck's callbacks' effects | the telemetry's onOwner (3); inside the port's calls: the Marines' tape (11,672 entries), the rotary module's squads / deck crew / model dice, the air war's model dice |

- **What a program must still implement to run a war with no JS tape (goal 5)**, each trait method with the crate that
  should answer it:
  - `UpdateHooks::ships`, `TickHooks::deck_y` / `ship_at` / `ship_hit`, `RotHooks::surf_vel` / `deck_at` /
    `ship_motion`, `AwHooks::aw_surf_vel` / `aw_deck_at` / `aw_ship`: ngc-naval (`Navy`; as tests/update.rs does).
  - `UpdateHooks::deck_update` with the deck's callbacks into `awwar::deck_*`, `AwHooks::deck_clear` / `want_deck` /
    `deck_request` / `deck_state` / `deck_place` / `deck_cancel`: ngc-naval (`DeckOps`, held by the program for the
    whole war; the test still loads it per call from the JS's deck).
  - `UpdateHooks::rot_update` / `rot_tick` / `make_air` / `transports` / `set_hot_checked` / `set_lz` / `choose_lz`:
    this crate's `rotwar` over ngc-air's `Rotary` (done); `RotHooks::model` (the dice the CH-46 / MV-22
    builds draw for their blade phases: the models' crates), `crew_new` /
    `crew_update` / `crew_dispose` (ngc-naval's deck crew, deckcrew.js: not yet ported as a host), the `Squads` (squad.js:
    the people agent's, ngc-infantry), `hot_lz` / `landing` / `casevac_unload` (this crate's `GroundWar` through
    `gw_call`, as the test does), `hear` (the program's listener).
  - `UpdateHooks::air_update` / `air_frame` / `air_think` / `deck_want_t`: this crate's `awwar` over ngc-air's `AirWar`
    (done); `AwHooks::models_due` (the models' dice), `air_unit_id` (the program's id allocator), `nav_line_clear` /
    `wet` / `nearest_water` / `path` (ngc-world's `Nav`, done in the test).
  - `UpdateHooks::gw_update` / `gw_think` / `presence`, `TickHooks::seg_hit` / `gw_blast`: this crate's `GroundWar`
    through `gw_call` (done); behind it `MarineHost` / `CareHost` (the Marines' bodies are ngc-infantry's already; **the
    Marine AI, the rich Marine and field care are the Marines' adapter: the next pass**), and the landings' sticks
    (squad.js figures: the people's).
  - `IslandHooks::on_owner` (the telemetry: this crate's `Telemetry`), `feed` / `add_score` / `hurt_player` (the
    program), `proxy_id` (the program's ids).
  - **Only the Marines' adapter stands behind**: `MarineHost` (the Marine AI's 10,000-odd taped decisions, the rich
    Marine, field care) under `gw_update` / `gw_think` / `seg_hit` / `gw_blast` / `landing` / `casevac_unload`. Every
    other remaining method is a wiring of a ported crate (naval, world, air) or the program's own (feed, ids, listener),
    except the people's `Squads` (squad.js figures) and the naval deck crew (deckcrew.js), which have no host port yet.

## Seventh pass notes

### State at the end of the seventh pass (kept for the record)
- Branch `ngc/native-war7` off `ngc/native` c37f5bf5 (brief `war7.md`). Head: see `git log`.
- Done and committed: goal 1 (the ground war inside W.update: src/groundwar/onwar.rs, tests/update.rs,
  tests/common/gwwar.rs, update.mjs), goal 2 (NaN stance clock, 0 bodies taped), goal 4 (the deck on DeckOps), goal 5
  (the HAWK: src/defence/hawk.rs, tests/hawk.rs, hawk.mjs), goal 7 (damagefx.rs spawns into ngc-fx), three dropped
  feeds added (raid, LEVIATHAN, ENEMY LANDING), the findings for all of it.
- Not done: goal 3 (the Marine AI's adapter: plan in "Notes" below; 10,423 taped AI calls), goal 6 (air6 not merged).
- Checks at this commit: `cargo test -p ngc-war` 66 passed (1 ignored: runawaybench D "outnumbered", as before),
  ngc-naval 29 / 29, fmt and clippy clean; all.mjs war/: 30 / 30 exporters deterministic, 32 files, no golden changed (17 min).
- In progress: nothing uncommitted.
- Next: "For the next agent (after the seventh pass)".
- Do not trip over: the scratchpad is shared with another session (prefix files `war7-`); never use `|` as a perl
  delimiter on patterns with pipes (it ate the first line of update.rs twice). update.mjs spawns its own scan child.

### Notes
- **The ground war on the war (goal 1).** update.mjs now imports gen/gsstate.mjs (its loader patches; the clock one tick
  per read: the battle maps bake floor(2) + 1 = 3 rows a step, not on the wall clock: SIM MODE's JS defect is lifted in
  the recording, and the port bakes 3 rows) and records with each step's state the ground war's (`groundOf`: groundsim's
  state as gsstate.mjs has it, groundwar.js's proxies by their id in W.units, landings with their sticks' figures,
  landing craft, timers, the names given to the war's objects (a structure's token 2^48 + island * 65536 + index),
  casevac, and the rotary module's transports' LZ and hot check). A call into the ground war (`gtaped`) is on the tape
  with its Marines' tape (`mt`) and its dice; what it calls of the war (the feed, the sea lanes, the LZ choice) follows
  it at the top level (`inner`). The ground war's entry points another domain calls inside its own taped call (the
  rotary module's `GW.landing`, `GW.hotLZ`, the Sea Knight's unload hook that casevac wraps, a crash's `W.blast` reaching
  `GW.blast`) are kept on that call's entry (`gin`) and made again by the port after the call's changes to the war. A
  landing's stick is the rotary module's squad.js: its `Q.update` is on the Marines' tape with the figures it left and
  its own dice (skipped). The squad proxies are one object in W.units and GW.proxies in the JS; the port keeps the
  ground war's `Proxy` and the war's `Unit` and copies between them around each call (`gw_call`), the war's capture
  setting `captured` on a proxy instead of `dead` (war.rs), the JS getter's semantics.
- **Which steps are kept.** The exporter runs each war twice: a scan in a child process (lazily built tables draw dice
  the first time a war uses them, so each pass needs a fresh process with the wars in the same order; the dice count
  every 900 steps proves the two runs are one war) notes the steps where the ground war acts and where the deck's queue
  moves; the recording keeps them (a budget per kind). update.mjs takes 1 min 45 s.
- **The deck (goal 4)** is recorded just before and after its update (the entries with their aircraft's tow, catapult
  and wings, the log, the directors) with its callbacks; the test runs `DeckOps::update` from the JS's deck before and
  compares the deck after. The air war's callbacks (`attach` puts the jet on the catapult: its `cat` state is recorded
  with the answer) change the war through the air war: those changes are still the taped entry's.
- **Three feeds the port had dropped** (found by goal 1: a kept step with a raid): think.rs and redai.rs's raid
  ('RADAR: ENEMY STRIKE HEADING FOR ...' / 'INBOUND ON THE ALBATROSS'), the LEVIATHAN's launch, war.rs's capture
  ('ENEMY LANDING ON ...'): `Builders::feed`, `WarHooks::feed` (no-op by default; update.rs forwards them).
- **How much of a W.update step the port computes** (update.json):

  | | sixth pass | seventh pass |
  |---|---|---|
  | steps | 308 | 473 |
  | dice drawn by the port's code (the war's, the defence's, the ships' phase and damage models; seventh: the ground war's) | 806 of 2,961 | 2,355 of 6,301 |
  | tape entries answered by the port and checked | 1,979 of 4,730 | 4,358 of 8,224 |
  | the ground war (GW.update, GW.think, segHit, blast, presence) | replayed | the port's (473 + 33 + 245 + 4 + 93 calls; 36 more made inside the rotary module's) |
  | W.deck.update | replayed | the deck on DeckOps (its callbacks' effects on the war still replayed: the air war's) |
  | still replayed | ROT.*, AW.*, the deck, the ground war, makeAir, the sea lanes | ROT.update 1,651 + ROT.tick 473 (rotary.js), AW.update 419 + AW.frame 473 + AW.think 33 (airwar.js), makeAir 12, the sea lanes 24, chooseLZ 3, the deck's callbacks' effects |

- **Traits a program must still implement to run a war**, each with the crate that should answer it:
  `UpdateHooks::ships` / `deck_y` / `ship_at` / `ship_hit` (ngc-naval `Navy`: run in tests/update.rs, the program wires
  it the same way); `rot_update` / `rot_tick` / `make_air` and the transports' `transports` / `set_hot_checked` /
  `set_lz` / `choose_lz` (units/air/rotary/rotary.js: ngc-air has the airframes and AIs, not the ROT host); `air_update`
  / `air_frame` / `air_think` / `deck_want_t` (units/air/airwar.js: ngc-air, its sixth pass); `deck_update` (ngc-naval
  `DeckOps` with the air war's callbacks: `DeckHooks`); `gw_update` / `gw_think` / `presence` / `seg_hit` / `gw_blast`
  (this crate: `GroundWar` through `onwar::gw_call`, as tests/update.rs does; the Marines' domain behind `MarineHost`:
  ngc-infantry, with the Marine AI's adapter still to write); `wet` / `nearest_water` / `path` (ngc-world's nav);
  `feed` / `add_score` / `hurt_player` / `on_owner` (the program); `proxy_id` (the program's id allocator, a default
  given).
- **Goal 3 (the Marine AI's adapter): not done.** The JS's taped Marine AI calls in the goldens: groundsim.fights
  1,666, care 1,979, wounded 2,301, casevac 1,071, groundwar 1,683, update 1,723 (`ai.update`, `ai.steerVel`, `ai.hear`,
  `ai.nearMiss`, `ai.casualty`, `ai.order`, `ai.addSquad`, `ai.addMember`). All are still answered from the tape because
  the goldens record only each member's AI view (gsstate.mjs `marAiSt`), not the AI's whole state that
  `ngc_infantry::marineai::MarineAi` needs (its squads with their knowledge maps, thinkT, formation, the members' whole
  `ai` objects with `own` / `spot` maps, their cover as a cover point, `byMember`, the sounds, the clock, the generator).
  What it takes: (1) gsstate.mjs records per battle `B.mar`'s whole state in the encoding tools/golden/infantry/
  marineai.mjs's `read()` uses (a loader patch exposing `R` and `byMember`, cover points as `{ $cover: k }` indexing the
  battle world's cover list), which changes the groundsim / casevac / groundwar / update goldens; (2) an adapter
  `MarineAi` over `ngc_infantry::marineai::MarineAi` in src/groundwar/infantry.rs: members' x, y, z, yaw, id, role,
  alive, able, laws, frags, gl written in from the `GsUnit`s before each call and the `ai` view read out after;
  `marineai::World` over the battle's `rwworld` world (height, los, is_water, cover_points / cover_score / raycast /
  steer) with the cover points mirrored as JSON and their `taken` / `takenT` claims written back to the typed world;
  (3) TAi's entries then become checks, as CBody's are.
- **Not reached by a kept step** (a mutation passes): the war's damage on a squad proxy (its hp copied into the ground
  war), a proxy wiped out (dead for the war); the HAWK's 40 m kill radius while the round is slow and the 'ground'
  label's 2 m; groundsim's segHit inside another domain's call (none happened: the replay reports it if one does).

## Sixth pass notes

### State at the end of the sixth pass (kept for the record)
- Branch `ngc/native-war6`; head at this block's commit: see `git log` (the work up to 213b87e0 and this findings commit).
- Done and committed: W.update assembled and its whole-step harness (59422564, 1d6600ae); War::ghosts; probes and edges
  in update.mjs; the ships' phase and the decks on ngc-naval in tests/update.rs; War::make_air_own, Tunables::allow_only,
  tests/economylive.rs (economybench 1-2); tests/wingmanbench.rs (commanderbench wingman 13 / 13); src/report.rs with
  tests/report.rs (simreportbench 11 / 11, 25 reports byte for byte). fmt, clippy (ngc-war --all-targets) clean;
  `cargo test -p ngc-war` all green; ngc-naval builds and its tests pass; all.mjs war/: 29 / 29 exporters deterministic, no golden changed (14 min).
- In progress: nothing uncommitted.
- Next, in order: "For the next agent (after the sixth pass)".
- Do not trip over: the scratch mutation script edits a src file and restores it with git checkout: run it only on a
  committed, clean file (it now refuses otherwise). tests/update.rs reads ngc-naval's tests/common by path.

### Notes
- **The previous agent's unfinished edit** (orders.rs: a shell's `age` / `spd` NaN; update.rs: `UpdateHooks::research_done`;
  update.mjs: steps kept by what happens in them, probes for the war's own aircraft and bare guns, the ships' damage-model
  hit as a query; tests/update.rs; the golden) built and passed as left: finished, not taken apart (1d6600ae). Its golden
  reproduced byte for byte.
- **Mutations showed the first golden proved little of update.rs's own code**: of 11 first mutations (gunFire's 45 m,
  the lander's 6 m and 12 m, the gunship's 110 m, the fall's 0.5 m, the deck's 14 m, the ship gun's rebuild price,
  enemiesOf's ground filter, AA ready, flyTo's floor, the idle clock) only the idle clock failed the test. Branch counts
  (a scratch counter per branch) showed why: SIM MODE's rotary module flies every type, so the war's own aircraft
  (updateLander, updateGunship, the fall) never existed in the kept steps, no gun lay bare in reach of a foe, no ship
  gun was ever knocked out. update.mjs now (1) probes: a WASP raiding one of our buildings, one by our aircraft, a drone
  sent home from under the ground, a RUNAWAY transport at a bare gun's island, a war aircraft shot down, ship guns knocked
  out with the rebuild due at exactly 0 and the stores at 10 and 9.999; (2) edges, each just either side: a bare gun's
  45 m and 150 m to a transport held over its pad (both sides), the pad's 6 m, the deck's 12 m (+- 5 mm: the deck sails
  first), the fall's 0.5 m (+- 1 um), the hunt's 160 m, the landed 0.5 m, AA ready at exactly 0; (3) keeps steps for each.
  Every mutation of those thresholds by more than the edge's gap now fails, as do the strafe radius, the tracer clock and
  spread, flyTo's floor, the drone's settle height and the hurt aircraft's smoke die.
  Not caught: the deck obstacle's 14 m (the rotary units' heights over the deck are the rotary module's: not placed by a
  probe) and enemiesOf's ground filter (the ground war's squad proxies never came within a bare gun's reach).
- **JS objects outlive their place in W.units**: a WASP kept strafing a Sea Knight the war had just removed (dead: stowed)
  until its next retarget (up to 1 s), reading the removed record's last place. The port names units by id; War::ghosts
  keeps a removed unit while a unit names it as target or raid (the war's own removal; a host that takes a unit out hands
  it over; the test does so for a taped call that drops one), `unit_or_ghost` reads it, unreferenced ones are dropped.
  The exporter records the JS's ghosts and the test compares them.
- **economybench 1-2** run through the port's whole W.update (tests/economylive.rs: W.reset on the zone, a quiet host:
  no rotary module, so makeAir is war.js's own fallback, ported as `War::make_air_own`; `W.allow` replaced as the bench
  does by `Tunables::allow_only`): war.js think and redai.js's copy each buy three WASPs and spend the 36 to 0. The SHAHED
  salvo (the block's third check) is AW.think: units/air/airwar.js, not ported.
- **commanderbench's wingman checks** (tests/wingmanbench.rs): 13 / 13 on ngc-air's HORNET and TOMCAT with wingman.rs, every
  number the same as Node's (traps on the 4 wire at 127 s and 132 s, 110 / 113 m, climb-out to 221 m with a 41 m low,
  recoveryCourse 0.7853981633974483, ten recoveries over the islands, 40 m clearance). 1.8 s.

- **The ships' phase and the decks on ngc-naval** (goal 1). ngc-naval already ports war.js's ship side on this crate's
  `War` (`Navy::update_ships`: sailShip with navalTick and checkShip, the shove, the decks' velocity; `deck_y`, `ship_at`,
  `ShipDamage::hit`) and proves it one sail at a time (its navy.json). tests/update.rs now takes ngc-naval as a
  dev-dependency (the brief's way round the cycle) and its golden loaders by path (`#[path]` to
  ngc-naval/tests/common/mod.rs: `sea_of`, `naval_of`); update.mjs records each ship's naval half (the sea, motion,
  damage model, lifts, turrets) and each gun mount's place on the hull. In each step the naval port sails the ships
  (its dice at the JS's place), the test host poses the hulls and puts the gun mounts on them (`placeShip`: the program's
  naval host must do the same), and every deckY / shipAt the war asks is answered by the naval port and compared with
  the JS's answer; the naval half is compared after the step. The JS's 'ships' tape entry is now only checked (its dice
  span and the ships it left), not applied.
- **How much of a W.update step the port computes** (update.json, 308 steps): every die but the other domains' own:
  806 of 2,961 dice drawn by the port's code (the war's, the defence's, the ships' phase and damage models); the
  rest are drawn inside the taped calls of other domains (ROT.update / ROT.tick, AW.update / AW.frame / AW.think,
  GW.update / GW.think, GW.segHit, W.deck.update, makeAir's rotary module). Calls: 1,979 of 4,730 (the ships' phase 308, deckY 1,657, the feed 14) entries answered by the port
  and checked against the tape (the ships' phase, deckY, shipAt, the ships' damage models, the feed); 2,751 (ROT.update 1,084, ROT.tick 308, AW.frame 308, AW.update 157, AW.think 19, W.deck.update 308, GW.update 308, GW.think 19, GW.segHit 190, GW.blast 3, GW.presence 32, makeAir 2, the sea lanes 13) still
  replayed. The war's state after each step (units, islands, rounds, stores, trees, the defence, ghosts, the naval half):
  1,304,834 values compared. **Still taped, by name** (what the program has to provide to run a war): `UpdateHooks::rot_update`
  / `rot_tick` / `make_air` (units/air/rotary/rotary.js: ngc-air has the airframes and AIs, not the ROT host),
  `air_update` / `air_frame` / `air_think` / `deck_want_t` (units/air/airwar.js: not ported), `gw_update` /
  `gw_think` / `presence` and `TickHooks::seg_hit` / `gw_blast` (the ground war: ported in this crate as
  `GroundWar` / `GroundSim`, but its state is not recorded in update.json and its Marines are still the infantry tape:
  below), `deck_update` (ngc-naval's `DeckOps`: ported, its state not recorded here), `ships` / `deck_y` / `ship_at` /
  `ship_hit` (ngc-naval: run in the test), the sea lanes (`wet` / `nearest_water` / `path`: ngc-world's nav), the feed.
- **Goal 5's ground side through `GroundWar`: not done.** GW.update in a real war steps groundsim with the Marines (marineai,
  richmarine, fieldcare, medical: the infantry agent's, on the tape in groundsim.json) and groundwar's proxies and
  landing craft; doing it here means recording the whole ground war's state (gen/gsstate.mjs does it for groundsim's
  goldens) plus the Marine tape inside update.json. groundsim.json / groundwar.json already prove the ground war's steps
  from recorded states; joining them to W.update is the next agent's first job. ngc_infantry's Marine is still JSON
  (`get` / `set`), so the NaN-stance bodies stay on the tape.
- **SIM MODE's report** (simreportbench): tools/sim/report.mjs is the warsim runner's, not the game's, but the brief names
  its bench: src/report.rs ports it on a typed `RunRecord` (serde_json's objects are sorted, the report lists counts in
  insertion order, so the golden writes them as pairs). Byte-for-byte markdown needs JS number printing (`js_num_str`),
  `toFixed`, Math.round, `JSON.stringify` of the start (`undefined` when absent) and V8's stable sorts.

## Fifth pass notes

- **The strike wing's golden is a stub war** (tools/golden/war/strike.mjs, as groundwar.json's): W records every call
  strike.js makes into it (dropBomb, feed, the deck's queue, the spawned unit); the stub's deck puts a jet in the air 3 s
  after deckLaunch and calls onAirborne; its bombs fall as war.js's (gravity 9, no drag) and knock out what they land by.
  The Hornets are the JS's, flown between the wing's calls by `P.update` as airwar.js flies them. Each case loads the
  wing, each jet's unit, the pilot's fields the wing reads and writes (state, stateT, wp, needsLane, recovered, t, anchor,
  strike, T.radar, the log's length and last line) and the airframe's (pos, vel, q, fuel, dead, brakeCmd) into a fresh
  `Pilot` on `create_jet_sim(9.0)`, and makes ONE call. The pilot owns its airframe (`Pilot::new`), the JS's `u.sim` is
  `ai.a` (the brief named `Pilot::new_on`, which is for an airframe someone else owns: the player's jet).
- **Probes put the thresholds in reach.** A real war or a stub flight seldom lands a value next to a limit, and a first
  strike golden let RELEASE_MISS 12, bingo 251 and IP_ALT - 60 through; a first updateProj golden let the fuse, the gun
  radius, the structures' height, the gun rebuild, the hull's length and the structures' blast reach through. The
  exporters now nudge the live state just either side of each limit (the strike: the IP height and the pipper's
  cross-track error as the stick would go; the war: rounds placed round every target's radius, height and box) and keep
  every call the nudge reaches; every mutation listed in the rows above then fails.
- **updateProj is called in place.** tools/golden/war/proj.mjs wraps the call inside W.update (loader patch), so the
  state is the war's own at that instant; the probes run before it and patch up afterwards what they hurt but did not
  knock out (the carriers' flooding would otherwise end the war, and bombing the AA sites silenced the war's air
  defence: no `ciws` or `jb` rounds were left to record).
- **The dice in updateProj** are the JS's values (`draws`), replayed in order; a taped call (the ground war's, the ship's
  damage model's) must start at the JS's cursor and skips what it drew. The effects' dice are drawn by the port: a
  missile's and a rocket's smoke (4), a decoy's flare (2), a sinking's fires and slicks (26); tracers draw none in SIM
  MODE or with RenderKit (`fx.tracer`).
- **The infantry adapter** (`groundwar::infantry`) keeps the two views of one body in step: groundsim reads and writes
  `MarBody` directly; before every call the fields groundsim may have written are copied into ngc_infantry's Marine state,
  after it the fields it may have changed are copied out. The groundsim exporters now record each body's whole state
  (`bodyFull`, gen/gsstate.mjs) and the tests load it (`InfantryBody::from_state`). tests/common/groundsim.rs `CBody`
  takes each body call's tape entry (order and arguments as before), lets the adapter answer, and compares the answer
  and the body it left with the JS's (`Tape::res`); the body then goes on from the port's state.
- **Left on the tape** (MarineHost): `loadout` (INV.loadout: a real `ngc_infantry::inventory` loadout could be made, but
  the golden holds only the JS object's token, not the inventory's content, and its users (the rich Marine, field care's
  kitOf, casevac's kitOfDead) are not ported: nothing would check it), `ai` (marineai.js), `rich` (richmarine.js),
  `field_care` (fieldcare.js), `fragment_hits` (medical.js), and the tables (`ROLE_KIT`, `MAR_T.SPEED`, `AI_RELEASE_T`, the
  cook time) read from the golden's header.

## Fourth pass notes

- **The Marines at the call level.** groundsim.rs defines what it needs of the infantry domain with the JS's ownership:
  a unit's body (`MarineBody`: `u.body`, its fields groundsim reads and writes as `MarBody`), a battle's Marine squad
  AI (`MarineAi`: `B.mar`, writing each man's intent `MarAi` and claiming cover spots on the battle's world), the rich
  model (`RichMarine`: `u.rich`, its rifleman / medical fields as `RichView`), casualty care (`FieldCare`, which calls
  back into the host through `CareHost`: kill, rtd, drag, carry, ev, kitOf, patients, the generator), the factory and the
  infantry's pure functions and tables (`MarineHost`: createMarine, createMarineAI, createRichMarine, createFieldCare,
  fragmentHits, INV.loadout, drillAt, ROLE_KIT, MAR_T.SPEED, AI_RELEASE_T, the cook time). The exporter
  (tools/golden/war/groundsim.mjs) wraps every one of those imports through a loader patch on groundsim.js and records a
  TAPE per call of the ground war: each Marine-domain call at the top level (their calls among themselves are theirs),
  with its arguments, its answer and what it left that groundsim reads; field care's calls back into groundsim are
  recorded inside its entry and the test MAKES them (the port's kill / rtd / drag / carry run, with their own nested
  body calls on the same tape). The replay (tests/groundsim.rs) fails on any call out of order, with other arguments,
  missing or extra. The Marine AI's cover claims are applied from the tape; the machines' claims on the same spots must
  already be the port's.
- **Field care and fragmentHits draw from groundsim's own generator** (R): the tape records R's cursor after them and the
  replay draws R forward to it (it must reach it). The exporter fails if any Marine-domain call draws Math.random or
  moves R where it should not.
- **Recorded iterations chosen by a scan.** Each fight runs twice (deterministic): a scan notes in which iterations each
  kind of call and event happens, then the recording run keeps every 150th-odd iteration plus, for every kind that is not
  everywhere, three spread over the fight (a first version recording only every 60th iteration let a changed Marine
  damage value through: no Marine was hit in a recorded iteration; mutation checks now fail as they should).
- **A RUNAWAY member removed from GS.units** (dead for 150 s) is still read by its squad AI (the JS keeps the object):
  the port keeps its last view as a battle's `ghosts`, and the golden records them.
- **Target ids and sound sources are `KnowId`** (squadai.rs): the host's targets have string keys ('player', the war's
  'w12'), and `hearWar`'s sounds carry 'player'. squadai.rs's `stateT0` now starts undefined (NaN) as in the JS (a member
  added by `GS.join` and not yet acted on showed 0).
- **groundsim.js reads the wall clock** for `GS.richCost.ms` (a statistic: feeds nothing): not kept. The bake budget is the
  rows of each step (gwmap.rs); the exporter's clock is a counter, so `bakeMs` 2 bakes 3 rows.
- marine.js's `segCyl` (the walkers' hit volume) is ported in groundsim.rs (it is not the sandbox's segCyl).
- **Not covered by the goldens** (*fifth pass*: field care's `kill` and a grenade dropped live are now, in groundsim.wounded.json's dow.7 and drop.6): MBTs on trackfm in groundsim (the stepped trackfm state is goal 4: the goldens use
  `placeholder` MBTs; the code path is the same `vehicleStep` with `setDetail`), field care's `kill` (a casualty dying of his
  wounds takes 4-12 min), a grenade dropped live (`dropDrill`'s live branch), the hooks' `patients`.

- **groundwar.js's hooks are answered by the war during the step**: `GroundSim::step` takes the hooks as an argument
  (`GsHooks`), and groundwar.rs's `WarHooks` borrows the war (`GwWar`) for the step, so a structure damaged by one round
  is seen dead by the next, as in the JS. `GsHooks::ext_seg` is handed the island under the segment's middle
  (`GS.maps.at`, which the JS's hook asks itself).
- **The stub war of groundwar.json** is the exporter's (tools/golden/war/groundwar.mjs), not war.js: the war's own
  arithmetic is war.rs's and is not exercised here; only the calls groundwar.js makes into it (recorded with their
  arguments and answers) and the state it reads. Loader patches on groundwar.js leave out renderUnits and drawGrenades
  (the renderer's: they build meshes when the listener is near) and expose its closures' maps (careT, noteT, the names
  'w' + n) for the state. The seized MBTs are on trackfm as the JS has them: the ground-war state carries each one's
  adapter, placeholder and trackfm's whole state (gen/gsstate.mjs `track`; loaded by tests/common/groundsim.rs, goal 4).
- groundwar.js's `u.goal` (set on the hover tanks and MBTs it launches, read by nothing in the simulation) is not kept;
  `u.posedDead`, `u.dimmed`, `u.fogVis`, `adoptView` are the views'.
- The effects' dice: SIM MODE's fx is a proxy that takes every call, so the particles' `rnd()` arguments are drawn; fx.js's
  own explode / impact / burn draw nothing there (the proxy). The browser's fx does draw inside them: the reference is
  SIM MODE.
- **damagefx.js in SIM MODE emits near the origin only**: the runner's fx proxy reads `fx.ear` as (0, 0, 0), so a part
  within 2,500 m (times the scale) of the origin emits and draws its dice. The port takes the listener as an argument.

## Third pass notes

- **The bake budget (gwmap.js).** `IslandMaps::tick(terrain, rows)` bakes `rows` rows (at least one: the JS checks the
  clock after each row) of the queued maps in the order they were made; a map turns ready when a tick finds all its rows
  baked, so a map whose last row ends a tick's budget turns ready on the next tick, as in the JS. The exporter replaces
  `performance.now` with a counter that advances by one per read: `tick(ms)` then bakes exactly `floor(ms) + 1` rows, and
  the golden names the rows of each tick. SIM MODE should bake with a row budget; until the JS does, a replay of a real
  war has to record the rows each step baked (the ground war's step takes them as an input).
- **The world query split.** rwworld.rs's `World` is now `Prepared` (the obstacles with their bases, radii, rotations and
  cover spots, and the 8 m bins: owned) seen over a height function (`World::new` owns its `Prepared`, `World::view`
  borrows one; `World` derefs to it). A battle map keeps its obstacles and its `Prepared`; `IslandMap::with_world` lends
  the facade over the map's height as it is at the call.
- **Walk stamps live on the obstacles** (`Obstacle::stamp`, the JS's `o._s`), not in a fresh `seen` list per walk: a query
  rebuilt over the same obstacle objects (a map's grid turning ready) starts its stamps at 1 again and skips an obstacle
  whose stale stamp it reaches before listing it again. Kept (no golden reaches it yet: in the war the maps get no
  obstacles, `setObstacles` is only called by the benches, after `bakeAll`).
- **The STRIDER's step period at the walking speed (traced; a question for the orchestrator).** strider.js takes
  `T0 = ... (T_WALK + (T_RUN - T_WALK) * sqrt(S.run)) / ...` with `S.run = clamp((vr - WALK) / (RUN - WALK), 0, 1)`. A
  machine walking steadily has its reference speed `vr` at exactly WALK (the command is clamped to 1.6 m/s), where
  sqrt has an infinite slope: one ulp of `vr` above WALK gives run = 7.4e-17 and sqrt(run) = 8.6e-9, a ~5e-9 shift of the
  step period, then of the swing target, the foot's lift and the stumble. The ulp comes from the trig functions:
  traced on assault.1980 step 1184 (tests/sandbox.rs, the reference velocity's 8 substeps replayed in both builds):
  `Math.cos(-2.9571558907333015)` is -0.9830397002334388 in V8 and -0.9830397002334389 from `ngc_core::jsmath::cos`
  (the libm crate). The true value is -0.98303970023343884094: the libm crate's is the correctly rounded one; **V8 (12.x,
  `v8_use_libm_trig_functions`) uses glibc's sin / cos**, which misround here by just over half an ulp. So a correctly
  rounded cosine would not help; only the glibc routine as V8 ships it would. In the sandbox golden 11 of 1,876,582
  values are outside 1e-9 for this reason. The test accepts a value outside the tolerance only when its unit's `run`
  is 0 on one side and below 1e-15 on the other (this signature) and fails on any other; NATIVE.md rule 5 asks for
  an output that feeds nothing, and the step period feeds the next steps, so **the orchestrator decides**: list it as a
  tolerance exception, or give `ngc_core::jsmath` V8's sin / cos (third_party/glibc in V8; a licence question: LGPL).
  The same bits decide runawaybench D's "outnumbered" in free run (those fights draw no dice; every one of their steps
  matches from its recorded state): kept as written in an #[ignore]d test with the reason.
- **Events pending on a machine.** A hit between steps (the sandbox's rounds) leaves its events on the sim (`S.events`:
  a fall from a leg shot off, a destroyed); they come out with the next step's and the host counts them then. They are
  state: the sandbox golden records them (`pending`), and the port keeps them in each sim's `events`.
- **The machines' `hit` takes the raw input** (`HitIn`) and normalises it, as the JS does: the sandbox hands a blast raw
  and a round already normalised (normalised twice in the JS: the direction is divided by its length again).
- **Cover spots carry their claim** (`Cover::taken`, `taken_t`: the JS's `cp.taken`, `cp.takenT`, written by the squad
  AI and by placeDefenders' `'tf'`); a member's chosen cover is a copy with the spot it came from (`CoverPick`).
- **Contacts are shared objects.** A contact a member sees with the link up is one object in its own picture and the
  squad's (the squad's decay writes it for both): `Rc<RefCell<Know>>`; the goldens give each distinct object a number.
  JS Maps keep insertion order (`OrdMap`).
- **A map's obstacle bases are read once.** makeWorldQuery writes `o.y` onto `M.obstacles` themselves, so the query rebuilt
  when the grid is ready keeps the bases read from the live terrain on the first build. Kept (`IslandMap::prepared` writes
  them back).

## Second pass notes

- **three.js's UUIDs and the dice.** Every new Object3D, geometry and material draws four `Math.random()` for its UUID
  (generateUUID). SIM MODE's runner (tools/sim/headless.mjs) sends those draws to a stream of their own
  (`globalThis.__uuidRandom`) so a mesh more or less does not move the war's dice; an exporter that seeds Math.random
  for a module that builds meshes as it runs (brain.js's missile rounds, samfx.js's flames) must do the same, or the
  launch frames draw 24 dice more than the port (found on the first defence golden: tools/golden/war/defence.mjs
  patches three.js as the runner does). In the browser the UUIDs still draw from Math.random: the reference for parity
  is SIM MODE.
- **Effects that draw dice.** The renderer's effects (fx.add / fx.mix spawns, flames, the beam's flicker, muzzle
  flashes) evaluate their `rnd()` arguments even headless (the runner's fx is a proxy that takes every call): the port
  draws each of those dice in the JS order and keeps none of the effect. Whether there are effects at all changes the
  count (the bench has none): `FxEnv` / `DefenceEnv::fx`. SIM MODE's fx proxy reads its wind as 0, 0.
- **The defence's transform tree.** Each unit is a `three::Graph` (the host's parent: a ship's hull or the islands'
  group; the model's root; the generated translation chain to the yaw node and on to the pitch node; for the SA-2 the
  six launchers' turntables, beams, rounds and the loader), so eye positions, barrel directions and the turret's local
  angles come out of three's own matrices: bit-identical where no sine is upstream. The nodes' rotations are state
  (they go stale exactly as three's: set at the end of update, read at the start of the next).
- **What a missile homes on** is the foe's own position vector (`m.tp = f.p`), live: the port asks the host each frame
  (`DefenceEnv::track`) and keeps the last value when the host no longer has it (the JS object keeps its last values);
  a decoy's point is the flare or chaff cloud (live), its velocity a copy taken at the decoy. A launcher whose mesh left
  the scene stays readable while a missile names it (`Defence::detached`).
- **cm.js's RWR picture** publishes the pooled threat objects themselves: the next frame's `rwrAdd` rewrites what the
  published picture shows. Kept (`Cm::threats` reads the pool).
- **W.reset and the structures' sizes.** world/structures.js sizes each faction structure from a module-level counter
  (`siteSeed++`): the sizes of a war's buildings depend on how many were built before in the process. The port asks
  the world's models (`IslandHooks::build_structure`); the golden tapes them.
- **The defence units live in the war** (`War::defence`); a structure names its unit (`Structure::def`) and its dead
  flag is kept in step with the unit's (the JS's unit is the structure object itself).
- The orders exporter (tools/golden/war/orders.mjs) also perturbs the war to reach the LEVIATHAN's guns (she is put in
  reach of a target for one tick with her turrets ready, then put back and her shells taken back).

## Left out, and why

- *(ninth pass)* Goal 4 (a squad wiped out: no probe yet). The rich Marine checked against the war's goldens (his models
  are not recorded: 155 field-care steps of rich battles replay the tape). The rotary deck crew against the tape. ngc-air's
  changes (b) and (c) (time). In the native war: the strike wing, the telemetry's sampling, the player.
- *(eighth pass)* **The Marines' adapter** (the Marine AI's taped decisions, the production `MarineHost` / `CareHost` on
  ngc-infantry's rich Marine and field care): not this pass (war8.md). **A squad proxy wiped out** and **the war's own
  damage on a proxy**: the latter is unreachable in the JS (war.js `targets()` skips `noHit` units: the proxies are hit
  man by man through the ground war); the former needs every Marine of a squad killed, which no kept step does (a probe
  would kill them inside groundsim, the Marines' domain: with the adapter).
- *(eighth pass)* The people's `Squads` (squad.js figures: the landings' sticks, the cabin troops), the naval deck crew
  (deckcrew.js: `crew_new` / `crew_update`) and the models' builds' dice stay on the rotary tape (other domains, no host
  port yet); the deck crew's `request` / an entry's `state` are not reached inside a step (`AW.sendEscort` and
  strike.js's launch are the commanders', outside W.update): the test flags them if one comes.
- *(eighth pass)* The deck (`DeckOps`) is loaded from the JS's deck at each `deck.update` (its entries' tow and catapult
  from the port's airframes): a program holds one `DeckOps` for the whole war; its calls from the air war in between
  (`deckClear`, `place`, `cancel`) are answered from the air tape in the test.
- *(eighth pass)* The rotary module's sound (`rotor_sound`), effects (`Fx`), the air war's `fx` / `sfx` / `boomAt`: the
  program's (the renderer, audio).

- *(seventh pass)* **Goal 3, the Marine AI's adapter**: not done (see "Seventh pass notes": the AI's whole state is not
  recorded; 10,423 taped Marine AI calls in the six ground goldens). **Goal 6** (the air war's hosts in the step): not
  reachable: `git log ngc/native` has no ngc/native-air6 merge at c37f5bf5 (nor at 2709bd0f, the infantry's rs4 merge
  that came in while this pass ran: not merged here, the brief allows `ngc/native` into the branch only for air6).
- *(seventh pass)* The HAWK's sound and effects (`host.sfx.boom` with `host.hear`, `host.fx.flak`): the program's (the
  battery reports `HawkEvent::Fired` / `Kill`); buildHawkMissile and the meshes: the model crate's.
- *(seventh pass)* The deck's callbacks' effects on the war (the air war's attach, onAirborne, onCancel, onSpot,
  onUnspot): replayed from the taped deck.update entry; DeckOps itself is the port's.

- *(sixth pass)* **The benches that need a whole war natively**: warsimbench (the warsim CLI: needs a native runner and every
  domain), simbench checks 1-2 (determinism, the commanders playing, speed: whole wars with the rotary module, the air war
  and the ground war running natively), telemetrybench part 2 (AW.sendEscort / spawnShrike / AW.update: units/air/airwar.js),
  economybench's SHAHED salvo (AW.think). Each needs units/air/airwar.js and the rotary module's host ported (air domain).
- *(sixth pass)* GW.update / GW.think through `GroundWar` inside the W.update golden (see Sixth pass notes).
- *(sixth pass)* update.rs's deck obstacle limits (14 m, 16 m, 64 m) and enemiesOf's ground filter are not probed either
  side (the rotary units' heights over the deck are the rotary module's; the ground war's squad proxies never came within
  a bare gun's reach): a mutation of either passes the test. W.deckHooks (the player's helicopter or jet on the deck) and
  the player himself (SIM MODE has none): `deck_player`, `hurt_player`, the gunship's hunt of the player are not reached.
- *(fifth pass)* **war.js's tick beyond the rounds**: W.update as a whole (the ships' separation and sailShip's war side,
  updateAir's (the dying fall, flyTo, updateLander, updateGunship), updateGuns / gunFire / enemiesOf with the defence on
  a tape, ROT.tick, GW.update, the commanders' dispatch, AW.frame, deckFrame, the structures' animation) and the benches
  that drive whole wars (warsimbench, simbench, simreportbench, economybench's rest, telemetrybench part 2,
  commanderbench's wingman checks): not started. The benches need every domain of a war running natively (rotary,
  air, naval, defence, ground): they are the end of goal 2, not the next step.
- *(fifth pass)* strike.js's `SW.debug` (a dev hook) and the Hornet's mesh (`buildMesh`, `parts.animate`: the renderer's).
- *(fifth pass)* The rest of MarineHost on the infantry port (see "Fifth pass notes": loadouts, the Marine AI, the rich
  Marine, field care, fragmentHits): their ports are the infantry agent's.
- *(fifth pass)* "The three mutations that were not caught" (war5.md goal 4): the fourth pass's findings, report lines and
  commit messages do not name them; this pass's mutation checks are listed in the rows above instead.

- *(fourth pass)* **war.js's tick** (W.update from a recorded state) and its benches: not started (see "For the next
  agent"). **sim/strike.js**: not started (unblocked by the merge of ngc/native 8b9ecce6).
- *(fourth pass)* groundwar.js's views, sound, the grenades drawn, the fog of war's flags, careLook / carriedView (the
  renderer's); `u.goal`. casevac.js's `kitOfDead` (the dead man's kit, the infantry's inventory) and the player's own
  Marine as a patient (`setPlayer`, `patients`: marine.js, the infantry's). damagefx.js's `scorch` (materials).
- *(fourth pass; fifth pass: all but the player Marine as a patient and the CH-46 hook through groundwar.json are reached now)* Not reached by the goldens: field care's `kill` (a casualty dying of his wounds: 4-12 min), a grenade
  dropped live, the hooks' `patients` with a player Marine, a CH-46's unload hook driven by groundwar.json (casevac.json
  drives it), an LCAC turning at its full rate to the left, createWingman on the catapult.

- **sim/strike.js** (the AI Hornet strike wing): it flies the HORNET flight model (jetfm.js) under the escorts' AI
  pilot (units/air/pilot.js): the flight-model domain's. The commander port reaches it through
  `TaskForceOrders::strike_launch` / `strike_out`.
- **sim/spectator.js**: the browser's SIM MODE page (DOM, the camera, buildJetMesh); its pure parts are the runner's
  (headless.mjs) wiring of the modules ported here. Nothing to port before the app has a sim view.
- **sim/damagefx.js**: emission draws dice even headless (the runner's fx is a proxy that accepts every call, so
  `emit` runs its loops): it has to be ported with war.js's tick (`navalTick`'s fires) so the dice stay in step.
  `scorch` (materials) is the renderer's.
- **sim/redai.js R.think's dispatch and the arms' throttles** (groundArm, airArm, naval): they call GW.think and
  AW.think (units/groundwar/groundwar.js: goal 4; units/air/airwar.js: the air domain).
- **Second pass, defence**: models.js / kit.js / sound.js / samfx.js's meshes (renderer); `refitCarrier` / `refitShip`
  (they pick the mounts off the naval models' `parts.mounts`: the port's `DefUnit` takes the type and the mount's pose
  from the host); `remoteLaunch` / `samFireNow` (sr71play.js's long-range SA-2) and `addExtra` (WESTGATE's HAWK:
  sam_hawk.js, a battery outside the war's islands; its logic mirrors the SA-2's) wait for their hosts; `smokeAlong` over
  the renderer's particle pool is `DefenceEnv::smoke_along` (none in SIM MODE).
- **war.js, the rest of the tick** (W.reset / buildIslands / setOwner are ported in the second pass): makeShip
  (ships.js builders, seamotion, navaldamage: the naval domain), makeAir (rotary.js: the flight-model domain),
  sailShip / flySky (seamotion), updateAir / updateLander / updateGunship (rotary units fly themselves), updateProj,
  hitTest, damage, blast (GW.segHit / GW.blast: goal 4), updateGuns / gunFire (defence), updateBattleship,
  updateFreighters, deckY / shipAt / surfVel (the ships' localDeck height fields: naval), deck operations.
  W.sendDrone / orderAA / upgradeCarrier / orderCarrier are small and next (the commander already calls them
  through a trait).
- units/armor/landinghard.js: the concrete strip's mesh (lcm8.js) is renderer work.
- Goal 3 (second pass): fleet.js and heliai.js done. **board.js** is the command board's DOM (rows, keys, clicks, the
  HUD strip) round main.js's roster callbacks: the program's UI (milestone M4), nothing of the war's simulation in it.
  **wingman.js** is a thin wrapper round units/air/pilot.js (`createPilot`, `PILOTS`), not in the base yet (the air
  domain's second pass): port it with the jets' pilot. **sam_hawk.js** (WESTGATE's HAWK platoon) serves basesr71.js (the
  SR-71 base, the air domain's game mode), not the war: with it. Goals 4-6 (units/groundwar, units/runaway,
  units/defence): not started in this session.

- *(third pass)* **units/groundwar/groundsim.js, groundwar.js, casevac.js** (goal 3's rest): not started. groundsim (722
  lines) hosts the battles: it is runaway/sandbox.js's host loop (ported: the same adapters, cadences, rounds, hits) plus
  the Marines on marine.js / marineai.js / richmarine.js / fieldcare.js / medical.js / inventory.js / carepose.js (the
  infantry agent's), RW-7 transits, MBTs on mbttrack's drive (ported), the level of detail, the war's hooks. casevac.js is
  glue over groundsim's units, war.js's units and the player. groundwar.js (603) is war.js's side of the ground war.
- *(third pass)* **units/commander/wingman.js and sim/strike.js** (goal 4): blocked on ngc-air. Both hand units/air/pilot.js
  the player's HORNET (jetfm.js) or TOMCAT sim with their own parameter table (`WINGMAN`: the TOMCAT pilot without weapons,
  with its own bingo, CAP and approach numbers). ngc-air's `Pilot::new(a: Airframe, o: PilotOpts)` takes only the generic
  escort airframe (airframe.rs) and picks its parameters by the airframe's name: it needs to take any of the jet sims
  (jet.rs, tomcat.rs) and a parameter set (`PilotOpts::params`). An air-domain change.
- *(third pass)* **runawaybench D "outnumbered"**: kept as written, `#[ignore]`d (see Third pass notes).
- *(third pass)* The mbttrack drive adapter (`TrackDrive`) is checked in closed loop by groundwarbench section 2 (the same
  numbers as the JS); a stepped golden of it needs trackfm's whole state: ngc-ground's tests/common/armor.rs
  (`load_track`, `track_json`) with tools/golden/ground/_support/armor.mjs (`full`) give it, once `load_track` takes a spec.

## Requests for ngc-core / the workspace

- *(ninth pass)* None blocking; no manifest or Cargo.lock change. ngc-air: changes (b) and (c) of war9.md still stand as
  requests (`AirWarWorld::model`, `&mut self` on the deck and nav queries); (a) is made on this branch (one line in
  ngc-air's tests/airwar_golden.rs follows it). The native war is a test
  because ngc-naval is a dev-dependency of ngc-war (ngc-naval depends on ngc-war): a program crate depending on both
  holds it.
- *(eighth pass)* **One line in ngc-air's tests/pilotkit/mod.rs**: `use crate::common;` -> `use super::common;` (the same
  module in ngc-air, where pilotkit sits at the crate root; ngc-war's tests/airkit/ includes ngc-air's tests/common and
  tests/pilotkit by path under one module). All ngc-air test binaries pass (61), clippy clean.
- *(eighth pass)* **ngc-air** (do not edit there; requests): (1) `AirKind::Strike` (or `AirKind::Other`) for the war's
  strike jets: `pub enum AirKind { Escort, Shrike, Reaper, Shahed, Strike }` with `as_str() == "strike"`, `hp()` /
  `r()` the strike wing's (`STRIKE.HP`, `STRIKE.R`), `cost()` NaN, and `AirKind::Strike => {}` in `AirWar::update`'s
  kind match (the JS's no-branch path); meanwhile `ngc_war::awwar::STRIKE_KIND` = `AirKind::Shahed` with no drone.
  (2) `AirWarWorld::model(&mut self, kind: &str)` called where airwar.js builds a model (`spawnShrike`, `spawnReaper`,
  `salvo`, `sendEscort`, before their first die), so a program can draw the build's dice in place (meanwhile
  `AwHooks::models_due` draws them before the next die). (3) `AirWarWorld::deck_y`, `surf_vel`, `ship_at`,
  `deck_clear`, `deck_state`, `deck_place`, `nav_line_clear`, `deck_at` take `&self`: a host whose answers go through
  `&mut` hooks needs a `RefCell` (`AwWar::h`); `&mut self` there would be simpler.
- *(eighth pass)* No new dependency: ngc-war already names ngc-air, ngc-world (ngc-naval as a dev-dependency).

- *(seventh pass)* **One line in ngc-naval's tests/common/mod.rs** (`empty_war`: `gone: Vec::new()`, the new `War`
  field): ngc-naval builds and its 29 tests pass. `Unit` gained `captured` (ngc-naval's literals use
  `..Default::default()`: no change there).
- *(seventh pass)* ngc-war's manifest names `ngc-fx.workspace = true` (war7.md goal 7; ngc-fx depends on ngc-core only);
  native/Cargo.lock follows.
- *(seventh pass)* ngc-naval: a public loader of a `DeckOps` from its recorded state (tests/update.rs has `deck_of`;
  ngc-naval's own test builds its decks by requests only).
- *(seventh pass)* ngc-infantry: nothing blocking; `marineai::MarineAi::load_snapshot` is what the war-side adapter
  needs, with the JS's state recorded (goal 3, next).

- *(sixth pass)* ngc-war's manifest names `ngc-naval.workspace = true` as a **dev-dependency** (tests/update.rs; ngc-naval
  builds on ngc-war, cargo allows the cycle for tests); native/Cargo.lock follows. tests/update.rs includes
  ngc-naval/tests/common/mod.rs by path: a change there can break this test.
- *(sixth pass)* **One line in ngc-naval's tests/common/mod.rs** (`empty_war`: `ghosts: Vec::new()`, the new War field):
  ngc-naval builds and its tests pass.
- *(sixth pass)* **ngc-naval**: a helper for the gun mounts' world places on a posed hull (`NavalShip` keeps the mounts;
  the war's `ShipGun::pos` and `Unit::pose` are set by the test host from them): the program's naval host needs it.
- *(sixth pass)* **ngc-infantry**: still the JSON Marine (the NaN stance clock, fifth pass request).

- *(fifth pass)* **ngc-infantry** (the infantry agent's): `marine::Marine` keeps marine.js's state as serde_json, which
  cannot hold NaN and reads an undefined number as 0 (`n()`), so the JS's NaN stance clock (JS defects) cannot be
  carried; typed f64 fields (with undefined as NaN where the JS does arithmetic on it, e.g. `stanceDur`) would let the
  adapter answer those bodies too.
- *(fifth pass)* **ngc-air**: `pilot::State` has no 'deck' (airwar.js's `AW.deckLaunch` sets it while a jet waits in the
  deck's queue); needed when the air war's deck ops are ported (strike.js's host).
- *(fifth pass)* ngc-war's manifest now names `ngc-infantry.workspace = true` and `serde_json.workspace = true` (both
  workspace dependencies already; the adapter builds marine.js's state as JSON for ngc_infantry); native/Cargo.lock follows.

- *(fourth pass)* None blocking. tests/common/track.rs is a copy of ngc-ground's tests/common/armor.rs with the loader
  taking the sim to fill (`load_track_into`): ngc-ground's helper could take a sim (or a spec) and be shared, if the
  workspace grows a shared test-support crate. No edit outside ngc-war on this branch.

- *(third pass)* **`jsmath::sin` / `cos` as V8 computes them** (glibc's, V8 12.x): see "Third pass notes", the STRIDER's
  step period. Evidence: cos(-2.9571558907333015) = -0.9830397002334388 (V8) / ...389 (libm, correctly rounded).
- *(third pass)* `Math.cosh` / `Math.sinh` in jsmath: ngc-war uses `libm::cosh` / `sinh` meanwhile
  (`runaway::cosh`, `TODO(ngc-core)`); ngc-war's manifest now names `libm.workspace = true` (a workspace dependency already).
- *(third pass)* ngc-war's manifest now names `ngc-ground.workspace = true` (war3.md). **ngc-ground's manifest named
  `ngc-war` without using it** (no `ngc_war` anywhere in its sources or tests): a dependency cycle; that one line is
  removed on this branch (ngc-ground builds and its tests pass unchanged).
- *(third pass)* ngc-air: `Pilot` generic over the jet sims and a `PilotOpts::params` override (wingman.js, strike.js).

- `jsfmt::to_fixed` (Number.prototype.toFixed: ties to the larger magnitude) belongs beside `jsutil::js_num_str`.
- The tests' `Acc` (copied from ngc-world's tests/common) could join ngc-golden, as the world port also asked.
- Nothing blocking.
- (second pass) `ngc-war` now depends on `ngc-air` (heliai flies its `huey::HueySim`; war2.md allows it).
- (second pass) The orchestrator may want SIM MODE's ground-war bake made deterministic in the JS (the JS defect above):
  it affects every replay of a war with landings.

## For the next agent on this domain (after the ninth pass)

1. Read "Ninth pass notes" (the wiring list is what the program builds on), then tests/nativewar.rs (the host a program
   needs, every domain on its port) and src/groundwar/marines.rs.
2. Goal 4 of war9 (a squad wiped out, `P.wiped` -> dead for the war): a probe in update.mjs (or groundwar.mjs's stub war)
   that kills every Marine of a proxy's squads inside groundsim; the Marines are the port's now, so the step is checked.
3. The rich Marine against the war's goldens: record each rich man's rifleman, soldier, medical and inventory whole in
   gen/gsstate.mjs (Sol's encoders: tools/golden/infantry/_support/richmarine-state.mjs) so `InfantryRich` replaces
   `TRich` and the 155 field-care steps of rich battles stop replaying the tape.
4. The rotary module's deck crew against the tape (`crew.new` / `crew.update`, 333 entries, no dice): the native war runs
   it on ngc-naval's `DeckCrew` (tests/nativewar.rs `crew_new` / `crew_update`); the update test still replays it.
5. The native war's missing hosts: the AI Hornet strike wing (strike.rs; simbench's "first contact inside 8 minutes"
   then passes as the JS's), the telemetry (telemetry.rs on a `WarView`), ngc-air changes (b) and (c) of war9.md.
6. Move tests/nativewar.rs's host into the crate (an `ngc_war::native` module behind a feature, or the program's crate)
   once ngc-naval is a normal dependency of the program: it is a test only because ngc-naval is ngc-war's
   dev-dependency.

## For the next agent on this domain (after the eighth pass)

1. Read "Eighth pass notes" (goal 5's list is what a native war still needs), then src/rotwar.rs and src/awwar.rs, and
   in tests/update.rs the host's `RotHooks` / `AwHooks` / `DeckAir` (the program's wiring, with the tapes of the
   other domains in place of their hosts).
2. The Marines' adapter (the next pass): the Marine AI on `ngc_infantry::marineai` (the plan is in "Seventh pass notes":
   record `B.mar`'s whole state in gen/gsstate.mjs, an adapter with a `World` over the battle's rwworld world, TAi's
   entries as checks), then the rich Marine and field care. It changes the groundsim, casevac, groundwar and update
   goldens: rerun their exporters and tests together (update.json.gz is 28.5 MB).
3. With the Marines' adapter: a probe that wipes a squad out (every Marine of a proxy killed in groundsim) to reach
   `P.wiped` -> dead for the war.
4. A native war with no tape at all: hold one `DeckOps` for the war (not one per `deck.update`), port deckcrew.js's
   host and squad.js's figures (other domains), then the benches that run whole wars (warsimbench, simbench 1-2,
   telemetrybench part 2, economybench's SHAHED salvo).

## For the next agent on this domain (after the seventh pass)

1. Read "Seventh pass notes", then tools/golden/war/update.mjs (`groundOf`, `gtaped`, `nested`, the scan in a child
   process) with tests/update.rs (`gw_run`, `replay_gin`, `gw_after`) and src/groundwar/onwar.rs.
2. Goal 3: the Marine AI on `ngc_infantry::marineai` (the plan is in the notes: record `B.mar`'s whole state in
   gen/gsstate.mjs as tools/golden/infantry/marineai.mjs's `read()` encodes it, an adapter `MarineAi` with a `World`
   over the battle's rwworld world, TAi's entries as checks). It changes four goldens (groundsim, casevac, groundwar,
   update): rerun their exporters and tests together.
3. When ngc/native has ngc/native-air6: merge it in, then answer `air_update` / `air_frame` / `air_think` /
   `deck_want_t` with ngc-air's air war and the deck's callbacks with its deck operations (update.json's deck entries
   carry the callbacks in order).
4. Probes for what no kept step reaches: a gunship strafing a squad proxy, a proxy wiped out, a HAWK round killing at
   its 40 m radius while slow.

## For the next agent on this domain (after the sixth pass)

1. Read "Sixth pass notes", then tools/golden/war/update.mjs with tests/update.rs: a whole W.update in place, the other
   domains on a tape (each call checked for its arguments, its dice cursor and the war it found), probes and edges that
   put each of update.rs's thresholds just either side. The scratch mutation script is described in the state block.
2. GW.update / GW.think through `GroundWar` in that golden: record the ground war's whole state (gen/gsstate.mjs) and the
   Marines' tape inside update.json's steps, answer `gw_update` / `gw_think` / `presence` / `seg_hit` / `gw_blast`
   with the port (as the ships' phase now is), and keep the Marines on the tape until ngc-infantry ports them.
3. W.deck.update through ngc-naval's `DeckOps` (record the deck's state in update.json) the same way.
4. The air war (units/air/airwar.js) and the rotary module's host are the air domain's: with them, telemetrybench part 2,
   economybench's SHAHED salvo and then simbench / warsimbench can run natively.

## For the next agent on this domain (after the fifth pass)

1. Read "Fifth pass notes", then tools/golden/war/proj.mjs with tests/proj.rs: a war.js function called IN PLACE inside
   W.update by a loader patch, the other domains on a tape with their dice, probes round the thresholds. The same
   harness takes the next pieces of W.update one at a time, in war.js's order: the ships' separation and sailShip's war
   side (the naval motion, damage model and parts on the tape), updateAir's war side (flyTo, updateLander,
   updateGunship, the dying fall; ROT.update and AW.update per unit on the tape), updateGuns / gunFire / enemiesOf
   (defence.update and defence.tick on the tape, with their callbacks: shoot, damage, hitTest made by the port as
   field care's are in groundsim's), then the whole W.update from recorded states with GW.update through
   `GroundWar` and the commanders' dispatch. tests/common/warstate.rs now loads ships' guns, hit radii, decoys,
   missiles' targets.
2. Then the benches that drive whole wars, when the rotary, air and naval sides run natively.
3. The rest of MarineHost as the infantry ports land (marineai, richmarine, fieldcare, medical): `InfantryHost` wraps the
   tape host; replace its delegations one by one and check each against the same tapes, as the body is now.

## For the next agent on this domain (after the fourth pass)

1. Read "Fourth pass notes", then tests/common/groundsim.rs (the ground war's state and the TAPE of the Marines' domain:
   `THost` / `TBody` / `TAi` / `TRich` / `TFc`) with tools/golden/war/gen/gsstate.mjs (the loader patch that wraps
   groundsim.js's imports from the infantry). Sol's ngc_infantry now has the items, inventory and the Marine body:
   an adapter implementing `MarineBody` / `MarineHost::body` over it can replace the tape for the body (the goldens'
   `body.*` entries then become a check of that adapter); medical, marineai, richmarine, fieldcare follow on Sol's side.
2. **sim/strike.js** (121 lines) is unblocked: ngc-air's `Pilot::new_on` + `wingman_params("HORNET")` on
   `jet::create_jet_sim(9.0)`. Its mission logic reads the pilot and airframe (pos, vel, fuel, state, stateT, recovered)
   and writes P.strike / P.anchor / P.T.radar / P.set: a synthetic golden like groundwar.json's (a stub W with deckY,
   surfVel, dropBomb, the fleet ledger, air.deckLaunch) with the jet flown by the JS pilot between the recorded calls.
3. **war.js's tick** (goal 3's rest): W.update from a recorded state with the rotary / air / naval sides as traits. The
   ground side is now `GroundWar` (groundwar.rs) over `GwWar`, which war.rs can implement (islands, W.units,
   damage, blast, the feed, the sea lanes, chooseLZ); `GroundWar::seg_hit` / `blast` / `presence` / `think` /
   `update` are the hooks war.js calls. Then warsimbench, simbench, simreportbench, the rest of economybench,
   telemetrybench part 2.
4. groundwarbench sections 1 and 4 wait for the Marines' simulation (marine.js, marineai.js: Sol's).

## For the next agent on this domain (after the third pass)

1. Read "Third pass notes", then tests/sandbox.rs with tools/golden/war/sandbox.mjs and gen/rwstate.mjs: a WHOLE host
   (units with their sims, the squad AI's shared contacts, claimed cover, generators, pending events) loaded from a
   recorded state and stepped once. groundsim.js is that host on the archipelago: build its golden the same way.
2. **groundsim.js** next, with the Marines as a trait (`MarineHost`: body step / hit / segHit / partAt, the Marine AI's
   update and order, richmarine, fieldcare) taped at the call level as think.rs tapes the builders (each call with its
   arguments and dice cursor, the answer recorded); the RUNAWAY side, rounds, blasts, transits, the level of detail and
   the bake (`IslandMaps::tick(rows)`: record the rows the JS baked per step) are ported pieces. Then groundwar.js and
   casevac.js; groundwarbench sections 1 and 4 need the infantry ports.
3. When ngc-air's pilot takes the jet sims and a parameter set: wingman.js (43 lines) and sim/strike.js (121).
4. The orchestrator's decision on the STRIDER's step period (Third pass notes) may change tests/sandbox.rs's signature
   check into a listed tolerance exception, or remove it if jsmath gets V8's sin / cos.

## For the next agent on this domain (after the second pass)

1. Read "Second pass notes", then `tests/defence.rs` and `tools/golden/war/defence.mjs` (a stepped simulation recorded
   with the module's closure state exposed by a loader patch, each frame replayed once from the JS's state on its tape
   of dice and host calls) and `tests/islands.rs` (the war's builders on a tape, the zone's real ground).
2. **gwmap.js** next (89 lines, now unblocked by rwworld.rs): the world query (`runaway::rwworld::World`) borrows its
   height function and owns its obstacles; a map's facade needs the query rebuilt lazily over the map's own grid, so
   split World into the prepared obstacles + bins (owned, cached as the JS caches `M.inner`) and a view that borrows
   the height per call. Take the bake's progress (rows per tick) as an input (see the JS defect above).
3. **units/runaway**: strider.js, hovertank.js, mbt.js (each draws a die or two), squadai.js, sandbox.js, with
   runawaybench A-D (the bench drives the sandbox island: `sandbox_island` + `Baked` + `World` are ready for it).
4. **groundsim.js / groundwar.js** need the runaway machines, mbttrack.js needs the armour track model (trackfm.js,
   m60a3.js: the ground domain, queued) and the infantry domain's marineai / marine / richmarine / fieldcare /
   medical / inventory (Sol's): port them as traits when those land. casevac.js needs infantry/inventory.js.
5. The war's tick: the tapes can shrink now: `think`'s `build_aa` and `WarHooks::set_owner` have real ports
   (`War::build_aa_on`, `War::set_owner`); W.update can be assembled from the ported pieces (defence.update per gun via
   `DefenceEnv` over the war, `Defence::tick`, updateCapture, updateEconomy, updateBattleship, updateFreighters, think)
   once the rotary / air / naval / ground hooks are traits.

## For the next agent on this domain (first pass, kept for the record)

1. Read this file, then `tests/think.rs` (the tape harness) and `tools/golden/war/think.mjs` (how the exporter taps
   war.js through a loader patch without touching the oracle).
2. war.js's tick next, in this order: the orders (sendDrone, orderAA, orderCarrier, upgradeCarrier), then
   updateFreighters / updateBattleship (nav + dice), then the unit modules' hooks become real ports as their domains
   land. Use the tape at the builder level (makeAir / buildAA / makeShip) until defence (goal 6) and the rotary and
   naval domains are in; then the tapes shrink to nothing and a whole `W.update` step can be compared from a
   recorded state.
3. Goal 3: board.js, heliai.js, wingman.js (fleet.js is done).
4. The exporters war.mjs and think.mjs run real wars (45 s and about 2 minutes each, twice under all.mjs) and bake
   the zone table into tools/runs/sim on the first run (127 MB, ignored by git).
