# integ-verify: owed long scenes on the merged integration build

Branch `ngc/integ-verify` off `ngc/shader-library` a3149e2 (code head eef4b5d: look-terrain, look-sams, look-armor,
look-units, look-carrier, look-wheels-naval, catfix merged 2026-11-02). Each scene run headless with
`CHROME_PATH=... node snap.mjs scenes/<scene>` (SwiftShader, res 0.45) from this worktree, ONE AT A TIME, with
three other agents on the PC (load average 20-40 at the start). PNGs of every run opened and looked at.
The pre-merge head for comparisons is 542986f (worktree `integ-base`, detached).

## Results (updated after every scene)

| # | Scene | Result | Run folder (tools/runs/) | Pictures | Verdict |
|---|---|---|---|---|---|
| 1 | catshot.mjs | PASS 5/5, 0 page errors | 2026-11-02_12-53-23-catshot | Player Tomcat hands-off off cat 1 (lowest 9.8 m, climbs at +7.3 m/s), player Hornet (y 43 m climbing), AI Tomcat escort stroke + climb-out; no parked jet in the cat-1 lane, bow clear, deck crew and JBD in place, cockpit and chase views clean | PASS: the catapult crash is gone in the browser (catfix / look-carrier 6c13f15 confirmed on the merged build) |
| 2 | deckseq.mjs | PASS 4/4, 0 page errors | 2026-11-02_13-09-42-deckseq | Three AI Tomcats + player Hornet through the launch queue: spotted aft of the island, taxi behind the yellow shirt, hold short, JBD up on cat 1, four shots >= 8 s apart, all four airborne; deck crew, tractors, M113 and trucks on the deck at deck height, nothing floating or clipping | PASS |
| 3 | lookcarrier.mjs | PASS 3/3, 0 page errors | 2026-11-02_13-22-40-lookcarrier | On foot: angled deck from the stern (Huey, crew, wires) and bow (M113, tractors, island "44"), Sea Sparrow sponson; bridge helm / lee helm / captain's chair / deckhead / sill console with the repeaters; Pri-Fly door, the deck and the groove through its windows, status board; hangar deck with the tractor. All geometry present, nothing sunk or floating | PASS |
| 4 | naval.mjs | PASS 5/5, 0 page errors | 2026-11-02_13-36-20-naval | JBD up behind the Hornet; ALBATROSS under way with wake and funnel smoke, bow, deck aft (new Phalanx radome and Mk 29 on the sponsons, crew, tractors, M35 truck), island "44"; fueller clears from under the Huey; KRAKEN with its drones, LEVIATHAN and its railgun, the container ship. Deck at the wires moves with the sea 6.8-9.2 m, deckY == deckAt | PASS |
| 5 | jettrap.mjs | PASS 7/7, 0 page errors | 2026-11-02_13-48-36-jettrap | Hornet approach from the cockpit (HUD, carrier in the velocity vector) and the chase, the trap on the 1 wire with the crew, the parked Hornet beside the pilot on foot, the Huey and the Hornet from the island side; wires, JBD, deck edge and sponsons all in place | PASS (group 1 carrier / naval owed scenes: 5/5 pass) |
| 6 | defencewar.mjs | first run FAIL 4/5 (the `MISSILE LAUNCH` feed check); rerun after the scene fix: see row 6b | 2026-11-02_13-57-56-defencewar | ALBATROSS bow mounts, Phalanx and Mk 29 close-ups (new models, on their sponsons), ZSU-23-4 in its berm at HOME, TALON and LANCE on ANVIL / IRONHOLD, M163 VADS at PELICAN, the TALON's missile inbound with "MISSILE LAUNCH - BREAK LINE OF SIGHT" in the feed and the RWR cue, the Huey hidden behind the hill (lock lost). 07-talon-ironhold is a scripted overlay camera looking into the tower's leg - identical in look-sams' own run of 2026-10-30, not a player view | load artefact of the check, see the entry below |

## 2026-11-02 - defencewar.mjs: the `MISSILE LAUNCH` feed check fails on a loaded PC although the line is on screen
**Finding:** 4/5 on the merged build: `document.getElementById('feed').textContent.includes('MISSILE LAUNCH')` was false
17 ms after the `09-missile-inbound` screenshot, which shows "MISSILE LAUNCH - BREAK LINE OF SIGHT" in the feed and
the RWR cue (evidence/integ-verify/defencewar-09-missile-inbound-feed-line-present.png). look-sams' own run of
2026-10-30 14:48 failed the same check (3/5, before its SA-2 wording fix); the wording fix is in (brain.js:353).
**Cause:** feed lines live 14 s of wall-clock (`main.js` feedItems, `performance.now()`), but the scene's sim-time
`wait(500)` + screenshot between the launch and the check took 34 s of wall-clock at 1-2 fps (log 429.0 -> 463.7 s),
so the line had expired from the DOM by the time the expect ran. Not a merge regression: the game emitted the line.
**Action:** scene fix on ngc/integ-verify: `tools/scenes/defencewar.mjs` records every change of `#feed` with a
MutationObserver from before the launch and checks the record (`window.__feedLog`), with a 15 s sim-time waitFor.
Rerun: row 6b.
| 7 | airbasesr71.mjs | PASS 26/26, 0 page errors (47 min at load 35) | 2026-11-02_14-07-28-airbasesr71 | Command board SR-71 row, WESTGATE radio readback, the SR-71 cold in her shelter, start cart, taxi out past the tractor, lined up on 36, AB take-off, home autopilot final over the coast, touchdown 148 KIAS with the drag chute, stopped, towed in; C-130 ramp view at the end. Not shot down by the SA-2 near WESTGATE this time (look-sams' doomed-round rule works). 04-engines-running-in-shelter is a wall: the scripted chase (yaw 0, 40 m) stands outside the shelter's rear wall - identical in look-sams' run of 2026-10-30, pre-merge (evidence/integ-verify/airbasesr71-04-chase-40m-behind-the-shelter-wall.png; a player's chase in the shelter would see the same: cosmetic, owner look-airbases / look-sr71) | PASS |
| 6b | defencewar.mjs (rerun, scene fix f30c0fe) | PASS 5/5, 0 page errors | 2026-11-02_14-54-31-defencewar | Same ten views as row 6; the recorded feed contains MISSILE LAUNCH | PASS (look-sams' two owed reruns both pass) |
| 8 | samgame.mjs | PASS 7/7, 0 page errors | 2026-11-02_15-03-44-samgame | Hornet vs the IRONHOLD SA-2: RWR search / lock / MISSILE LAUNCH, the V-750's booster trail from the ground and from the cockpit, the round and its burst astern, chaff; Tomcat ALE-39 flare pairs (visible in 08), the RIO's CHAFF/FLARE panel; the SR-71's SAM off the rail with its visual, climbing. Weak scene cameras, identical in look-sams' run of 2026-10-30 15:55: 03 (ground camera at the rail: dark ground, launcher only as a cyan outline at the frame edge) and 09 / 10 (flare trails and chaff: the Tomcat and the trails are not in the frame; evidence/integ-verify/samgame-10-tomcat-chaff-empty-frame.png). Owner look-sams, cosmetic | PASS (group 2 SAM scenes: 3/3 pass) |
| 9 | armorgame.mjs | FAIL 16/20, 0 page errors (41 min) | 2026-11-02_15-09-24-armorgame | M60A3: driver's periscopes and head-out, chase on the lane, up the landing hard, out at the hatch, day / thermal sights with the fall of shot, gunner's station, hit; M113: on the deck, swimming, commander afloat; LCM-8 ramp down, tank ashore. Fails: (1) the AI driver "stuck" on the paved lane at the village T-junction (drv: stuck, 0 km/h, picture 03: beside the flagpole), (2) getting out at the hatch after the hillside (foot not within 5 m: known pre-merge, look-terrain list), (3) the first 105 mm round's hit timed out but 2 hits then passed (known pre-merge), (4) **the M113 is NOT carried by the ALBATROSS: the ship sails from under it and it ends in the sea** (picture 14, "ENGINE DROWNED"; look-terrain's run had it creeping 4 m, now it is lost) | see the entries below; (4) is being probed |
| 10 | tankinterior.mjs | PASS 2/2 | 2026-11-02_15-50-43-tankinterior | dev/tank.html: driver periscopes / panel / T-bar / selector / head-out / moving, gunner day 8x, TTS 8x white-hot and 3x black-hot with the lased 1500, gunner's station (coarse blocks: look-armor's open item), commander's cupola | PASS |
| 11 | armordmg.mjs | PASS 3/3, 0 page errors | 2026-11-02_15-51-59-armordmg | M60A3 at the motor pool: sabots through the running gear, the engine deck smoke, fuel stains, engine fire, the field repair (pictures reviewed after the resume) | PASS |

## 2026-11-02 - armorgame.mjs 16/20 on the merged build: two known pre-merge fails, two to diagnose
**Finding:** run 2026-11-02_15-09-24-armorgame (41 min, load 30-37). Fails (2) "out at the hatch after the hillside"
(`craft === 'foot' && foot within 5 m of the tank` false after Y) and (3) the first 105 mm round's hit wait timed
out (the next expect, 2 hits and hp down, passed) are the two look-terrain listed as left on its own 16/19 run of
2026-10-30 ("hatch exit after the hillside; first round hits an AA in front of the CITADEL target", picture 07 shows
"IRONHOLD: AA GUN DESTROYED" on the first round) - not merge regressions, owner look-terrain / look-armor (scene layout).
**Fails (1) the AI driver stuck on the lane and (4) the M113 lost off the ALBATROSS's deck:** diagnosed below with
`tools/scenes/m113deckprobe.mjs` (written for this; part A the deck, part B the lane).

## 2026-11-02 20:50 - WIP state before the 21:00 hibernation (coordinator's request)
Done: group 1 (catshot, deckseq, lookcarrier, naval, jettrap) all pass; group 2 (defencewar after the scene fix,
airbasesr71, samgame) all pass; group 3: armorgame 16/20 (above), tankinterior 2/2. armordmg.mjs finished PASS 3/3 just before the hibernation (row 11). **Nothing running at hibernation.** **Not yet run:** group 3 rest (armordmg
rerun if needed, wheeledgame, wheeleddeliver, vehicle), the probe `tools/scenes/m113deckprobe.mjs` (M113 deck carry +
M60 lane stuck), group 4 (c130, mv22landing, airlift, heavydrop, rwmodels, airmodels, airfly, escorts), group 5
(interiors, worldvisibility, lookterrain, xr, groundwar). No integ-base worktree made yet.

## 2026-11-03 - armorgame (4): the M113 is spawned INTO the fleet's parked M35 on DECK PARK 2 and thrown off the deck - pre-merge
**Finding:** `tools/scenes/m113deckprobe.mjs` part A, run 2026-11-03_00-28-50 on the merged head and the same scene on
the base 542986f (worktree integ-base, run in its tools/runs): the carrier stationary, the M113 spawned by
`GR.deckSpot(1)` = ALBATROSS DECK PARK 2 (ship-local 8.99 / -25.01, y = deckY 8.03, shipAt true). Idle it does not move.
The frame the crew takes control (`crafts.control('m113', 1, 'foot')`) the track loads read `[0, 7.8e6]` N (head) /
`[0, 7.66e6]` (base) - 100x its weight on one side - and it leaves at 2.9 m/s aft, 1.2 m/s to starboard, rising to
1.5 m over the deck, drifting 6 m in 7 s; with the ship under way and turning (armorgame step 4) that takes it off
the deck into the sea (evidence/integ-verify/armorgame-14-m113-in-the-sea-after-the-deck-step.png).
**Cause:** `units/wheeled/motorpool.js` (stock at game start) parks the fleet's M151 at `GR.deckSpot(0)` and **the M35A2
at `GR.deckSpot(1)`** (ngc/bugsweep moved it there from the island fallback where it stood under a Tomcat's wing);
armorgame step 4 spawns the M113 at **the same `GR.deckSpot(1)`**. `GR.deckSpot` only filters on the deck height
(`deckClear`), never on occupancy, so the M113's hull is born inside the M35's bounds box and armorworld's obstacle
push (`obstacles()`: other crafts' boxes) kicks it. The deck itself is flat at 8.00 all round PARK 2 on both heads
(node sample of `parts.localDeck`), and `deckSpot(1)` is PARK 2 on both heads. Identical numbers on base and head:
**not a merge regression** (the merge did not touch trackfm.js, m113.js, armorcraft.js or platform.js). look-terrain's
"creeps 4 m" of 2026-10-30 was the same collision seen through the ship's motion.
**Action:** scene fix on ngc/integ-verify: armorgame.mjs step 4 spawns the M113 at the first deck park that
`GR.clearAt(x, z, 3.2)` reports free (PARK 3 in practice); the probe does the same and then orders the carrier round
as the scene does. **OPEN for the game (owner wheels / armor):** `GR.deckSpot(k)` should skip occupied spots (or
motorpool should mark the spots it fills), so anything else that spawns on "the next deck park" cannot land in a truck.

## 2026-11-03 - armorgame (1): the AI driver "stuck" on the lane is parked vehicles beside the route - intermittent, pre-merge code
**Finding:** probe part B (same run): the M60 ordered along the zone lane from the motor pool arrived (PASS) in 83 s
of game time with one stuck episode at (-1456, 1540), waypoint 3, where `env.obstacles()` listed the parked civilian
`craft:lada-16` 5.5-5.8 m away; the driver reversed once (`tries` 1) and got round. In the armorgame run it stalled for
good at (-1489.7, 1531.8) by the motor pool (`drv: 'stuck'` after 3 tries; picture 03 shows the M60 beside the
flagpole with an M151 parked at the lane edge - the probe saw `craft:m151-7` 4 m off at that place). The route itself
is drivable (arrived in the probe). Civilian cars parked in the village and the motor pool's jeeps came with
ngc/wheeledgame (pre-merge); the driver's three-try unstick sometimes loses. **OPEN (owner wheels: parking spots off
the lane; armor: the driver's unstick), intermittent (1 stuck of 2 runs).** Not a merge regression.
**Verified 2026-11-03 00:5x** (probe rerun, tools/runs/2026-11-03_*-m113deckprobe, log in evidence/integ-verify/
m113deckprobe-head-free-spot-and-turn-log.txt): spawned at the first free park (PARK 4) the M113's track loads on
control are 58.7 / 58.5 kN (its weight), it does not move, and through the carrier's 700 m turn (ship 3.8 / -1.8 m/s)
it holds ship-local (-10.51, -29.02) to the centimetre: the deck carries it. PASS 3/3 (the lane part arrived again).
| 12 | wheeledgame.mjs | FAIL 25/29, 0 page errors (58 min, load 20-30; first attempt 2026-11-03_01-00-08 died with the hibernate) | 2026-11-03_08-54-35-wheeledgame | M151 at the motor pool (gauges), village street, over the bridge (chase + driver), off road, M60 pedestal gunnery (sight, tracers, hit), parked cars, deck under way, M35 troops / bench seat / ring mount, commander spawns. Fails: (a) ford: the scene's shallows finder returned null for its only candidate [4004,1194] so `__FP` was never set and the ford leg never ran (look-terrain's own scene rewrite, listed open on its branch); (b) the commandeered Land Rover 109 did not move with W held 5.5 s (idle 580 rpm, 0 km/h, gear 1; evidence/integ-verify/wheeledgame-14-landrover-idle-with-W-held.png); (c) the deck M151's 12 m drive along the deck: a 100 s wall-clock waitFor at ~1 fps (the following ship-frame checks passed) | (b) and (c) probed with tools/scenes/wheeledprobe.mjs - see below |
| 13 | wheeleddeliver.mjs | PASS 6/6, 0 page errors (14 min) | 2026-11-03_09-53-30-wheeleddeliver | CH-46 brings the slung M151 to the motor pool and sets it down on its wheels; the LCM-8 runs the M35 in, ramp down, the truck drives up the sand  (the LCM-8 views are from a swimming observer at the beach: 04-06 show the ramp and the truck only as a dark shape on the bank - identical to look-wheels-naval's run of 2026-10-30 14:45, cosmetic scene camera) | PASS (look-armor's LCM-8 truck delivery owed rerun done) |
| - | wheeledprobe.mjs (my probe for wheeledgame b/c) | FAIL 4/5 | 2026-11-03_10-07-58-wheeledprobe (log in evidence/integ-verify/wheeledprobe-log.txt) | (A) a Land Rover 109 spawned at the home motor pool, commandeered and driven: 0 -> 40 km/h in 6 s with the same keys (handbrake released by W, throttle 1) - so wheeledgame (b) is specific to that parked town car (its HUD read COOLANT LEAK: hit in the M60 fight?) - OPEN, intermittent, owner wheels. (B) the deck M151 with the ship under way: throttle 1, gear 1, handbrake 0, clutch 0, **rpm pegged 4390-4400, 0 km/h for 16 s of game time, surf 'deck'** - the engine revs free and the jeep does not move on the deck (it stays on its spot in the ship frame); look-wheels-naval saw the same vehicle.mjs deck check fail (13/14) on its own branch before the merge | **OPEN, owner wheels: no drive / no traction on the moving deck (tyre slip against the world velocity instead of the deck's?). Pre-merge by look-wheels-naval's own note; not compared with base (stopped 12:20)** |
| 14 | vehicle.mjs | NOT RUN (stopped 12:20 - Jay Jay needs the CPU) | - | - | owed |

## 2026-11-03 12:20 - stopped by the coordinator (CPU needed). Still owed
Group 3: vehicle.mjs. Group 4: c130, mv22landing, airlift, heavydrop, rwmodels, airmodels, airfly, escorts. Group 5:
interiors, worldvisibility, lookterrain, xr, groundwar. Also owed: the base comparison of wheeledprobe part B (deck
M151 drive) and a look at why the parked town Land Rover would not drive in wheeledgame (COOLANT LEAK in its HUD).
