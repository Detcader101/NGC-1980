# bugsweep-2: bugs and unintended behaviour on the integration head (2026-11-06)

Branch `ngc/bugsweep-2` off `ngc/shader-library` 4074cc1, worktree `.claude/worktrees/bugsweep-2`. Brief: no bugs, no
unintended behaviour a player can hit. Headless runs one at a time from `tools/` with
`CHROME_PATH=... SNAP_NAV_MS=120000 node snap.mjs scenes/<scene> --no-benchmark` (SwiftShader, res 0.45, 1-4 fps: the
timings are relative only). The orchestrator runs the full suite on the base 4074cc1 in the gate checkout; this branch
runs the probes and the scenes its fixes touch. Evidence in `docs/ngc1980/evidence/bugsweep-2/`. Devlog: see the end.

**STATUS (updated as work goes):** 17:30 CLOSED OUT on the orchestrator's order (Jay Jay: "document and close out"); my
browser / bench runs stopped, nothing of mine running. **DONE:** the lost session's WIP reviewed and committed (47607c2),
shader-library 684ca7c merged in (23c3fa5). Triage of the suite failures on 192dd9d (section "Triage" below):
bugsweep-war = **GAME BUG** (STRIDERs holding a captured island stood inside each other on its pad) fixed in squadai.js
(perimeter places) + groundsim.js (walker separation) + squadai.js (vehicle overwatch places), node repro 28/28 pairs
stacked -> min 10 m, runawaybench 48/48, groundwarbench 35/35; **T-90M trim FIXED** at the root (per-hull torsion-bar
preload; the M1A2's seventh station had none): node 1.96 / 1.71 deg -> 0.00 / 0.00, in game the M1A2 at rest on SANDBAR
pitch 0.00 deg, all seven stations bearing 39-54 kN (run 2026-11-06_17-14-42-bugsweep-mbt, stopped at the close-out
before the T-90M half); wheeledgame's ford = the scene's wall-clock budget (new probe bugsweep-ford PASS 4/4,
2026-11-06_16-43-21: the ford takes 24.3 s of game time) - scene fixed (game-clock track, corners chamfered);
airfly = dev/air.js's carrier on land since look-terrain, fixed, PASS 2/2 (2026-11-06_16-57-30); cockpit.json = clicks
on window, fixed, PASS 5/5 (2026-11-06_16-54-24); bugsweep-landrover = my probe's node-side line, fixed, PASS 4/4
(2026-11-06_16-59-19); bugsweep-respawn = my probe never killed the Huey, fixed (killPlayerZ), NOT rerun.
**2026-11-10 CLOSEOUT (the owed list run, head 23bb807 + this commit):** every owed item run one at a time from tools/
(headless SwiftShader, load 11-27 from a Rust build and another agent's scenes: under the 30 limit throughout; every
picture looked at). Run folders in `tools/runs/` (gitignored); the reviewed pictures and logs copied to
`docs/ngc1980/evidence/bugsweep-2/runs/`.

| # | Owed item | Result | Run folder | Notes |
|---|---|---|---|---|
| 1 | bugsweep-war.mjs | **PASS 2/2** (twice) | 2026-11-07_15-53-37, 2026-11-07_16-23-04 | done 2026-11-07 (rows 24 / 27): min STRIDER pair 9.45 / 9.35 m |
| 2 | bugsweep-mbt.mjs (both tanks, pictures) | **PASS 11/11** | 2026-11-10_19-17-36-bugsweep-mbt | M1A2 pitch / roll 0.00 / 0.00 deg, loads 39-54 kN both sides; T-90M 0.00 / 0.00, 35-43 kN both sides (the apron fix c0be593 holds). The 18-59-33 run passed 7/7 but its M1A2 side picture was taken from inside a mesh: probe fixed, (r) |
| 3 | bugsweep-respawn.mjs | **PASS 7/7** | 2026-11-10_19-23-41-bugsweep-respawn | two real losses (killPlayerZ) and NEW CREWs; nodes 8628 -> 8631 -> 8631, pool 6 -> 8 -> 6, lives 3 -> 2 -> 1. New open finding (s): the next Huey is delivered into the last one's wreck fire |
| 4 | wheeledgame.mjs | **PASS 27/27** (27 min) | 2026-11-10_19-29-24-wheeledgame | the chamfered ford: max depth 0.20 m (the right-angle path had 0.67 m, TOO DEEP), WADING 0.12 / 0.53 m in the picture, engine on, out on the sand |
| 5 | airfly.mjs | **PASS 2/2** | 2026-11-10_19-56-30-airfly | 3 wire; the REAPER view draws the land again. The SHAHED view is empty sea at ALT 4 m - the same on the gate's base run, not this branch: open finding (t) |
| 6 | groundwar.mjs | **FAIL 9/10 = the base's 9/10** (and 8/10 once) | 2026-11-10_20-10-33-groundwar (branch), base 6713a5b: scratchpad extract, 2026-11-10_20-05-13 | the one failing expect, "the hover tank came ashore and joined the fight", fails on the base 6713a5b too (the RW-7 is still crossing after its 150 s); the branch's first run (19-57-51) also missed "both sides fire" when the scripted door gunner left one STRIDER, which died before it fired (the second run and the base passed it). Not this branch's: open finding (u) |
| 7 | smoke.json | **PASS 5/5** | 2026-11-10_20-03-00-smoke | the climb-out picture matches the gate's base run |
| 8 | check.mjs syntax / types / bench | **837/837; 545 = baseline 545; 91/92** | check-2026-11-10T18-59-40-309Z, check-2026-11-10T19-29-54-334Z | the one bench "failure" is radiodeskbench without CHROME_PATH (it launches a browser); with CHROME_PATH: **39/39** (2026-11-10T20-26-16-283Z-radiodesk) |
| 9 | devlog | built and checked | docs/devlogs/2026-11-06-bugsweep-2/ | see the end of this file |

## Runs (updated after every run)

| # | Scene | Result | Run folder (tools/runs/) | Verdict |
|---|---|---|---|---|
| 1 | bugsweep-deck.mjs (new probe, before the fix) | FAIL 2/3 (the 12 m drive) | 2026-11-06_07-35-43-bugsweep-deck | the deck M151 pinned against the M35: see the entry below |
| 2 | bugsweep-landrover.mjs (new probe) | FAIL 3/4 (the probe's own last expect read the speed after the crash, as the scene had) | 2026-11-06_07-43-51-bugsweep-landrover | the evals show the commandeered kerbside Land Rover driving (0 -> 18 km/h in 3 s, a 191 kN contact at 4 s): the integ-verify fail was the crash into the next parked car: entry (b). The committed probe reads its best speed while W is held; its node-side `window.__vmax` line (a ReferenceError) was removed in the closeout - not rerun |
| 3 | bugsweep-deck.mjs (PARK 2 at z -38) | PASS 3/3 but with W held 10 s the jeep met the truck after 4 s at 9 m/s (the probe's event buffer hid it) | 2026-11-06_07-58-41-bugsweep-deck | not enough lane: PARK 2 moved to z -40 and the deck legs brake after 8 m |
| 4 | bugsweep-deck.mjs (PARK 2 at z -40, the scenes' leg: W to 10 m, brakes) | PASS 3/3: W off at 10 m / 25 km/h, stopped at 14.6 m, 0 impacts, 1.3 m short of the truck | 2026-11-06_08-06-23-bugsweep-deck | the fix verified; the scenes release at 8 m for margin at low frame rates |
| 5 | smoke.json (after every game edit) | PASS 5/5 | 2026-11-06_08-37-01-smoke | green |
| 6 | vehicle.mjs | PASS 14/14 | 2026-11-06_08-39-43-vehicle | the deck leg on PARK 2 at z -40 passes in the real scene (look-wheels-naval had 13/14 on this leg) |
| 7 | tomcatlook.mjs | PASS 4/4 | 2026-11-06_08-52-14-tomcatlook | the AI's climb-out recipe flown by the scene, alive at 1200 m and at 3000 m swept (53eeb7e) |
| 8 | escorts.mjs | voided (stopped at the 09:55 pause, no log) | 2026-11-06_09-22-33-escorts | owed: the orchestrator's suite (alphabetical) reaches it |
| 9 | naval.mjs | not run here (the suite's) | - | war.js mover / separation / freighter changes |
| 10 | mv22landing.mjs | not run here (the suite's) | - | transportai.js climb-first rule |
| 11 | groundwar.mjs | not run here (the suite's; owed again after the closeout's squadai / groundsim / mbttrack changes) | - | transportai.js, mbttrack.js, squadai.js, groundsim.js |
| 12 | m113deckprobe.mjs | not run here (the suite's) | - | ground.js deck parks |
| 13 | armorlane.mjs | PASS 6/6 in the orchestrator's suite on 192dd9d | gate: 2026-11-06_12-52-39-armorlane | ground.js (regression): green |
| 14 | unit-benchmark sr71, defence-sa2 | not run (owed; unitcatalogbench 7/7 in node) | - | the two new unit cases in a browser |
| 15 | wheeledgame.mjs | FAIL 26/27 in the gate on 192dd9d (the ford leg) | gate: 2026-11-06_10-43-50-wheeledgame | triage (i): the leg's wall-clock budget; rerun row 25 |
| 16 | bugsweep-respawn.mjs (new probe) | FAIL 5/6 in the suite on 192dd9d | gate: 2026-11-06_14-02-46-bugsweep-respawn | triage (l): the probe never lost the Huey; rerun row 23 |
| 17 | bugsweep-war.mjs (new probe, a war left to run) | FAIL 1/2 in the suite on 192dd9d (a first run here, 08-32-16, was voided by the probe's own scene-root bug) | gate: 2026-11-06_14-07-24-bugsweep-war | triage (h): STRIDERs inside each other on two captured pads - a game bug; rerun row 24 |
| 18 | bugsweep-ford.mjs (new probe; 23c3fa5 = the integration head, before any closeout change) | PASS 4/4 | 2026-11-06_16-43-21-bugsweep-ford | the ford done in 24.3 s of GAME time, engine on, no hydrolock (triage (i)) |
| 19 | cockpit.json (scene fix) | PASS 5/5 | 2026-11-06_16-54-24-cockpit | MAIN FUEL and FIRE EXT clicked on the canvas (triage (m)) |
| 20 | airfly.mjs (dev/air.js fix) | PASS 2/2 | 2026-11-06_16-57-30-airfly | trapped, 3 wire (triage (j)) |
| 21 | bugsweep-landrover.mjs (probe fix) | PASS 4/4, 0 page errors | 2026-11-06_16-59-19-bugsweep-landrover | 0 -> 25 km/h in 3 s with W, then the car parked ahead (triage (k)) |
| 22 | bugsweep-mbt.mjs (preload fix) | three attempts, all stopped: 17-05-56 (followed the sim: NaN camera, black view, audio threw), 17-10-44 (the tanks unstepped, then driving to an overwatch), **17-14-42: M1A2 at rest on SANDBAR, speed 0, pitch 0.00 deg on 0.00 deg ground, loads 39 42 44 47 49 52 54 kN** (stopped at the close-out before the T-90M) | 2026-11-06_17-14-42-bugsweep-mbt | the probe fixed (battle + frozen squad + follow the unit); the full run is OWED |
| 23 | bugsweep-respawn.mjs (probe fix) | **PASS 7/7** | 2026-11-10_19-23-41-bugsweep-respawn | a real Huey loss and respawn, twice: no growth; the new Huey stands in the wreck fire, (s) |
| 24 | bugsweep-war.mjs (STRIDER fix, f77a89a) | **PASS 2/2**, 0 page / console errors, crash log E01-E05/E08/E09 empty | 2026-11-07_15-53-37-bugsweep-war | the bad list empty in every snapshot (t 0-689); CINDER and SPIRE each held by 8 STRIDERs in 'defend' on a ring 13.6-14.3 m from the pad, **minimum pair 9.37 m** (gate: 7 pairs within 0.4 m on each pad). The aerial picture drew no STRIDER (the war draws them near its ear only, and fog of war): probe fixed in 23ac159, rerun row 27 |
| 27 | bugsweep-war.mjs (picture with the ear moved, fog lifted; rwaudio guard; 23ac159) | **PASS 2/2**, 0 page / console errors, crash ring E01-E05/E08/E09 empty | 2026-11-07_16-23-04-bugsweep-war | bad list empty in all 10 snapshots (t 0-689); CINDER / SPIRE 8 STRIDERs each on a 13.7-14.3 m ring, minimum pair 9.45 / 9.35 m; with the ear over CINDER all 8 on the full walker sims and drawn, still 9.45 m apart; picture 07: eight machines spaced round the pad among the sandbag rings. **(h) verified in the browser** |
| 25 | wheeledgame.mjs (game-clock track, chamfered ford) | **PASS 27/27** | 2026-11-10_19-29-24-wheeledgame | the ford leg on game time, max depth 0.20 m |
| 26 | smoke.json | **PASS 5/5** | 2026-11-10_20-03-00-smoke | final |
| 28 | bugsweep-mbt.mjs (c0be593 apron fix) | PASS 7/7, M1A2 side picture inside a mesh | 2026-11-10_18-59-33-bugsweep-mbt | numbers right, picture not: probe fixed (r) |
| 29 | bugsweep-mbt.mjs (clear-camera probe) | runs 19-05-47 (7/7, camera helper threw: no scene on the bridge) and 19-11-36 (7/11, Raycaster.camera unset for sprites) were my helper's bugs; **19-17-36 PASS 11/11** | 2026-11-10_19-17-36-bugsweep-mbt | all four pictures show the tanks, level |
| 30 | airfly.mjs | **PASS 2/2** | 2026-11-10_19-56-30-airfly | (t) SHAHED view as on the base |
| 31 | groundwar.mjs | FAIL 8/10, then **FAIL 9/10** (base 9/10) | 2026-11-10_19-57-51 / 20-10-33-groundwar | (u) |
| 32 | groundwar.mjs on the base 6713a5b (git archive into my scratchpad) | FAIL 9/10 | scratchpad base-6713a5b/tools/runs/2026-11-10_20-05-13-groundwar (log copied) | the same hover tank expect |
| 33 | groundwar hover diagnostic (scratch copy of the scene to the hover leg) and groundwar with a 480 s crossing (scene edit tried, then reverted) | info / FAIL 7/10 | 2026-11-10_20-16-12-gwdiag, 2026-11-10_20-20-46-groundwar | (u) |

## 2026-11-06 - (a) The deck M151 "revs free at 4400 rpm and does not move": it is nose-to-tail with the fleet's M35A2, 0.5 m away
**Finding:** `tools/scenes/bugsweep-deck.mjs` (run 2026-11-06_07-35-43) dumps every craft footprint on the ALBATROSS in
the ship frame at game start: `m151-11` on DECK PARK 1 at (9.2, -19), half length 1.7 (nose at z -20.7); `m35-12` on DECK
PARK 2 at (9.0, -24.6), half length 3.4 (tail at z -21.2): **0.5 m between the jeep's nose and the truck's tail, on the
same lane, both facing the bow.** With W held (throttle 1, gear 1, handbrake off) the jeep moves 0.37 m and stops:
`sim.contactForce` 4604-4759 N against the two rear tyres' 2301 + 2256 N of drive (one rear wheel spinning at 29.5 rad/s
through the open differential, the other held), the engine at the 4400 rpm limiter with the clutch slipping (clutchTq
-59..-67 Nm), `kmh` 0 and the ship-frame spot (9.20, -19.37) unchanged for 10 s. Releasing W: `stall` event, "STALLED -
I TO RESTART", ENGINE OFF, the contact force still 4550 N (picture `01-deck-m151-after-w-chase.png`: the jeep's nose
under the truck's tailgate). A player who gets into the deck jeep and presses W gets exactly this.
**Cause:** `game/js/ground.js` DECK_SPOTS: PARK 1 (9.2, -19) and PARK 2 (9, -25) are 6 m apart on one lane. motorpool.js
`newGame` parks the M151 on PARK 1 and the 6.7 m M35A2 on PARK 2 (`GR.deckSpot(0, null, 3.6)`: the occupancy check is a
3.6 m circle at the spot's centre, which the jeep's box 4.3 m away passes). Not the tyre model: the carry is kinematic
(platform.js), the deck's ground velocity is 0 in the vehicle's frame and the tyre forces were right.
**Action:** fixed in 0182724: PARK 2 moved forward to (9, -40): 15.9 m of clear lane ahead of a jeep on PARK 1 (the deck
is 13.3 m to its edge at the truck's nose, the truck's port side at x 7.8 keeps the same 0.5 m from a Tomcat's spread
wingtip on cat 1 (x 7.3) it had at z -25, the red / brown shirts at x 12.6-12.8 and the forward starboard lift (x 14-23,
z -24..-10) are clear). A jeep with W held still meets the truck after 4 s at 33 km/h (run 3): any deck has an end, the
player steers; the scenes' deck leg (vehicle.mjs, wheeledgame.mjs) releases W at 8 m and brakes (a 4.6 m stop from 25
km/h, run 4: 1.3 m to spare from 10 m). Port-side parks 3-5 (x -10.5) were not used for the truck: they lie under a
cat-1 Tomcat's spread port wing (x -12.3 at 2.4 m; the M35's cover is 2.85 m high). Reruns: rows 3-4; vehicle / wheeledgame below.

## 2026-11-06 - (b) The commandeered town Land Rover "would not drive": it drove 15 m into the next parked car, and the scene checked afterwards
**Finding:** integ-verify's wheeledgame run (2026-11-03_08-54-35) commandeered `landrover-47`, parked at (5590, 259) in
a row of kerbside cars, held W 5.5 s, released it, switched to the chase view and only then read the speed: 0 km/h,
1 / 580 rpm, COOLANT LEAK, pitch -0.077 / roll -0.081, at (5575.2, 254.5) = the spot of `landrover-46`, 15.6 m down the
row (picture 14: the grey Land Rover's nose under the beige one's tail). My probe `tools/scenes/bugsweep-landrover.mjs`
(run 2026-11-06_07-43-51) commandeers the car at the same spot with the same keys: 0 -> 18 km/h in 3 s, 4575 rpm, driver's
pedals and clutch right (`sim.lastCtl`), damage state clean, heading (-0.95, -0.31) = straight at where car 46 stood.
So the game drove it as asked; it rammed the car parked ahead (the collision's radiator hit is the COOLANT LEAK, the
contact held it at 0 km/h), and the scene's check came after the crash. integ-verify's own probe (a fresh Land Rover at
the motor pool) drove for the same reason. Not intermittent and not a game fault; the parked-car spacing (~15 m along
the verge) is ordinary.
**Action:** scene fix in <commit>: wheeledgame.mjs step 4 reads the speed while the car accelerates (`waitFor kmh > 8`)
and lifts off before the car ahead. OPEN cosmetic for the owner of wheeledworld.js if wanted: nothing.

## 2026-11-06 - (c) wheeledgame's ford leg never ran: the finder rejected every candidate by construction
**Finding:** the shallows finder in `tools/scenes/wheeledgame.mjs` collected candidates C with the terrain at -0.42..-0.30
(under water), then `if (!P || T(C[0], C[1]) < 0.3) continue;` - a test that the candidate itself is dry land, which it
never is, so `__FP` stayed unset and the leg was skipped (integ-verify (a)). **Cause:** the land test was meant for the
start point 14 m back along the approach (S0), computed two statements later. **Action:** scene fix in <commit>: S0 is
computed first and tested (`T(S0) >= 0.3`). Verified by the wheeledgame rerun (row below).

## 2026-11-06 - (e) escorts.mjs 3/4: the 15 s wait for the first escort's 'cat' state predates DECK OPS
**Finding:** since units/naval/deckops.js the AI Tomcat is spotted, chained and taxied behind a director before it is on
the cat; pilot.js only sets 'cat' from `PL.launch` once `attachCat` succeeds. The scene waited 15 s of game time for
`ai.state === 'cat'` right after `command(4)` and failed every run since (look-tomcat-2 closeout: "a stale 15 s cat
wait"), while the shot, CAP, fight, salvo, pattern and trap all passed. **Action:** scene fix in <commit>: waits up to
240 s of game time for 'cat' or anything past it, logs the escort's own state log, expects it.

## 2026-11-06 - (f) tomcatlook.mjs ditched on its scripted climb-out, with no expect to say so
**Finding:** the scene held S until pitch > 0.1 rad (one poll = one frame at headless rates: an overshoot to 21-23 units
AoA), the TF30's modelled inlet stall took the right engine (G10) and in one run of two the jet ditched; the scene had
one expect (on the cat) so it "passed" with the Huey's deck pictures in place of the flight views. The AI escorts fly the
same airframe off the same cat every run with pilot.js 'climb': the flight director from the moment the cat lets go (no
manual pull), 150 kt EAS, gamma 0.16 rad for 4 s then 0.22, gear up once climbing. Nothing in the FM or the AI's
autopilot ditches: the manual rotation did. **Action:** scene fix in <commit>: the scene flies the AI's recipe (FD from
`!A.cat`, gear up at vel.y > 1.5, flaps up past 30 m) and expects `T.alive` after the climb-out, at 1200 m and at
3000 m with the wings swept. Verified by the tomcatlook rerun (row below).

## 2026-11-06 - (d) The M113's reverse steering sense in armordriver.unstick: verified, no change
**Finding:** `armordriver.js` backs off a jam with `backSteer = s * 0.6 * (revSame ? 1 : -1)`, `revSame` = the
transmission's STEER.REF === 'input' (the M60A3's CD-850). Measured in node (`trackfm` through createM60A3 / createM113,
`steer +1` held, 14 s, the mean yaw rate over the last 6 s): M60A3 forward -0.070 rad/s, reverse -0.392 rad/s (**the same
sense**: a cross-drive's steer input sets the track speed difference whatever the range); M113A2 forward -0.623 rad/s,
reverse +0.694 rad/s (**the opposite sense**: a controlled differential brakes one output, so the slower track is the
same side but the hull now swings the other way). That is how the real transmissions behave (a double-differential
tank is steered "the wrong way" in reverse from the driver's seat; an M113 reverses like a car). The driver's sense is
therefore right for both: the nose swings away from the obstacle going backwards.
**Evidence:** `docs/ngc1980/evidence/bugsweep-2/revsteer-node.txt`. **Action:** none (verified).

## 2026-11-06 - (g) sealife.js underwater check in XR: already fixed on this head
**Finding:** `units/naval/sealife.js` scene.onBeforeRender reads the eye from `camera.matrixWorld`
(`L.cam.setFromMatrixPosition(camera.matrixWorld)`, commented "(ngc/look-sea-2)"), not `camera.position`; the open item
in HANDOFF.md predates that merge. **Action:** none (closed; the HANDOFF queue entry is stale).

## 2026-11-06 - The KRAKEN sails into the mainland: an enemy freighter that can never arrive shoves it ashore (headless war, seed 1)
**Finding:** `tools/transportbench.mjs` (seed 1, deterministic) failed with its first enemy MV-22 dead of 'collision' 0.1 s
after birth. Traced in the headless war (`evidence/bugsweep-2/kraken-track-*.log`): the KRAKEN anchors at its goal 46 m
off a cliff coast (the red AI's expansion target is a mainland site since look-terrain; `nearestWater` gives the shore
nearest it), an enemy freighter bound for `freightDest()` = the carrier's own position holds 82 m off (the hull
separation: (120 + L) x 0.42) and never reaches the 75 m delivery radius, so the separation shoves both hulls at ~2 m/s
for ever; the carrier's own mover had speed 0 (its grounding guard only brakes propulsion, and stood down during big
turns anyway) and the shove walked the hull 170 m inland (t 330: 167 m of terrain under the ship). The MV-22 then spawned
on the forward deck spot over 148 m of ground (penetration > 2 m = obstructed = dead). In the live game the same
freighter deadlock and the same shove exist (the freighters are the enemy's supply run).
**Cause:** war.js: the freighters' delivery radius (75 m) inside the separation hold-off (82 m for a freighter against the
carrier); the separation shove and the mover's guard ignore the ground.
**Action:** fixed in <commit>: a freighter delivers at the hold-off distance + 12 m; a shoved hull is never moved into
land (the other hull takes the whole push); the mover's bow guard also tests the heading it is turning onto and the hull
never advances into land while its centre is in water. Verified: the KRAKEN stays in -14 m water through the whole
sequence (track 3), the MV-22 is born on the deck and boards for 31 s.

## 2026-11-06 - AI transports fly into the mainland's cliffs
**Finding:** with the KRAKEN kept at sea the same MV-22 lifted off, entered transit and died of 'collision' at t 332 at
92 m over (1100, -1075), where the coast stands 150-167 m: the transport AI (transportai.js) slows to 30 % of cruise
when it is well below its cruise height, but an MV-22 at 30 % of cruise reaches a wall 60-100 m away in a few seconds
while 150 m of climb at vClimb takes 20-25 s. Our CH-46 Sea Knights fly the same AI.
**Action:** fixed in <commit>: ground ahead ABOVE the aircraft sets a safe forward speed (the distance to the first sample
higher than the aircraft over the time the climb rate needs to clear the highest sample plus the clearance): creep, climb,
then go. Verification: the transport trace and transportbench (below).

## 2026-11-06 - The RUNAWAY tanks sat nose-up on flat ground; the M1A2 could not pivot (groundwarbench)
**Finding:** groundwarbench "M1A2 SEPv3: pivots in neutral - -0.0 deg/s". Through trackfm directly both MBTs pivot (M1A2
-15.9 deg/s at 0.8 throttle, T-90M -21.7). Through the drive wrapper (mbttrack.js createTrackDrive) the neutral-steer
branch keeps the brakes half on "on a slope" when |hull pitch| > 0.03 rad: on flat paved ground the M1A2 sits at +2.32 deg
(0.040 rad) and the T-90M at +1.71 deg (0.030: just under), the M60A3 and M113 at 0.00. The two seized tanks' parameter
sets put the CG 0.15 / 0.1 m off the roadwheel span's centre with one torsion-bar rate for every station, so the
static deflection differs front and rear and the hull sits nose-up: visible in any side view, and it read as a slope.
**Action:** fixed in 0182724: the slope test reads the ground's grade (env.height 3 m ahead and astern), and the M1A2's CG
is over the span's centre (static pitch 0.0). The T-90M keeps its 0.1 m (1.7 deg) - OPEN cosmetic for the owner of
mbttrack.js / the T-90M model: trim its CG z or preload the bars. groundwarbench 33/33.
**Update (16:50, the closeout):** the CG move did not level her. Through the real drive in node (createMBT + createTrackDrive,
flat paved ground, 10 s braked at rest: `scratchpad bs2/station7.mjs` of the lost session, rerun) the M1A2 with the CG at
z 0 still sat **1.96 deg** nose-up and the T-90M **1.71 deg**, and the M1A2's seventh (rearmost) station read preload
**NaN**, load **NaN**: her rear roadwheels never bore. **Cause:** both parameter sets are `clone(M60A3)` and kept the
M60A3's `SUSP.LOADF` = [1.162 ... 0.838], a six-station torsion-bar preload table made so the M60A3 sits level with ITS CG
0.16 m forward (linear in z). On the T-90M (CG 0.1 m aft) it preloads the front bars hardest: nose-up; on the M1A2
(seven stations) `LOADF[6]` is undefined, trackfm's `pre` is NaN, the force NaN and the wheel never "on". **Fix:**
mbttrack.js `levelPreload(P)` computes each hull's own table by the M60A3's rule (linear in z, mean 1, no pitching moment
about its CG: a = n (zCG - zmean) / sum (z - zmean)^2; it reproduces the M60A3's table to the digit for its stations and
CG), and the M1A2's CG goes back to its tagged 0.15 m (the 0182724 move only masked the table). Node: M1A2 pitch -0.00
deg, every station at zero deflection, loads 39.4 ... 54.2 kN front to rear; T-90M 0.00 deg, 35.1 ... 43.3 kN; pivots
-17.7 / -21.6 deg/s, top speeds, 0-32 times and the autopilot unchanged. New groundwarbench check "sits level at rest on
flat ground, every roadwheel bearing" (both pass). groundwarbench 35/35. In-game: tools/scenes/bugsweep-mbt.mjs (row below).

## 2026-11-06 - A farm track climbed a 14 m cliff in 6.9 m (worldbench)
**Finding:** worldbench "no road steeper than 16 %: track/dirt at (4908, 4800) y 86.9 -> 100.9 d 6.9" (a 203 % grade; a
second track at (8478, 2281) 30 %). net.js farmOf pins the track's first 14 m to the yard's height and its end to the
road's; when the yard sits on a shelf 20 m under its road the grade limiter cannot serve both pinned ends and leaves the
step at the pin boundary. The road bed cuts the terrain to the track, so a jeep or an AI car on that track meets a wall.
**Action:** fixed in 0182724: no farm where its track would exceed the dirt grade limit x 1.15. worldbench 6/6.

## 2026-11-06 - The 16 failing node benches of `check.mjs bench` on the base 4074cc1 (orchestrator's list)
`node tools/check.mjs bench` on this branch (67a97a8, load ~70): **88/91 checks passed** (the base: 73/91); logs tools/runs/check-2026-11-06T08-39-55-964Z. The three left are the orchestrator's "not yours" set (see the FAIL lines in that log).
| Bench | Verdict | What changed |
|---|---|---|
| armorgamebench | stale test | the driver gives up after 12 tries (armor-mission), ~10-14 s each against a wall: the bench waits 300 s and wants 'stuck' with > 12 tries. 20/20 |
| commanderbench | stale fixture | the +-1100 m spot search found 7 open-water spots and 1 with a 4.5 km lane since look-terrain (the zone is land); zone-wide (+-2400) 131 of 150 spots have a lane. 39/39 (the slower-carrier variant trapped 1 of 10: the AI's recovery wants a ship under way: speed 5 kept) |
| fishbench, fishvisibilitybench | stale fixtures | HOME ISLAND's east side is the mainland since look-terrain (islandH 15-33 m 35-300 m off its radius; the old fish point (-530, 720) is 14.9 m up): the camera stands off the first side with 6 m+ of water 100 m off the radius; the dive point is the strait south of HOME (-1642, 1158, 14 m deep). 78/78, 21/21 |
| groundwarbench | game bug | the M1A2's neutral pivot (entry above). 33/33 |
| navalunitsbench | stale test | the truck LCM-8 is an adapter over the armour model (look-armor): its Object3D ramp is `mike.ramp`, a group lying along -z from the hinge, so the test probes the ramp's TIP. 16/16 |
| simbench | deterministic, the world is twice the size | "first contact 6.4 min" twice to the digit (seeded): the fleets start 5.0 km apart on the 2560 zone; the check wants 8 min now. 13/13 (6.1 min with this branch's naval fixes) |
| tomcatbench, tomcatsysbench | intended change, ref re-baselined | 7 of 12 fingerprint scenarios differ: ground, cold, cat, trap, crash and cas (which ends in the sea at 25.7 s) all touch the deck or the sea; limiter, ab, config, direct, mods, restart (pure air) are bit-identical. look-units moved the Hornet's gear / hook / hull to the drawn stations (0151b52). `jetfingerprint.mjs --write`. 32/32, 43/43 |
| transportbench | game bugs (3) + a stale precondition | the KRAKEN / freighter / transport entries above; the "carrier turn" precondition is 0.02 rad/s now (the parked ship's pirouette) |
| unitcatalogbench | missing cases | an SR-71 case (dev/sr71.html?start=air&ap=keas: the autopilot holds her) and a defence-sa2 case (six launchers, one slews, a hit on a practice jet). 7/7, 50 fixtures |
| visibilitybench | stale test (4 asserts) | BOUND 2560 (look-terrain 2446f03); 8 sites have no beach (NORTH ROCK, CITADEL, ANVIL, LOOKOUT, CINDER, WELLSPRING, DRIFTWOOD, SPIRE) and 5 no LCM-8 landing hard (LOOKOUT, BEACON, CINDER, WELLSPRING, SPIRE: zone.js planHards finds no shore); the `coves` metric is 0 on every site and nothing in the game reads it (dropped). Green |
| worldbench | game bug | the farm track entry above. 6/6 |
| worldsolidbench | stale fixture | farms only beyond BOUND + 700 (3260 m) and not every cell has one with fields (the +-4-cell search round (3600, 1800) found one yard with no fields); the first bridge in the road list sits inside the zone, whose parapets come from life.js's zone that the bench does not build: it takes a wild-lands bridge. 9/9 |

## 2026-11-06 - simbench "first contact inside 5 minutes" at 6.4 min: the fleets start 5 km apart on the 2560 zone
**Finding:** deterministic (two runs, 6.4 min to the digit; the war is seeded). Traced (`evidence/bugsweep-2/simbench-first-shot.log`):
the ALBATROSS starts at (-1140, 2220) and the KRAKEN at (1100, -2260), 5,009 m apart (the 1280 zone had them ~2.5 km
apart); both sail toward the middle at 4-6 m/s and the first projectile of the war is the TASK FORCE's own strike bomb
on neutral SANDBAR at 381 s (the drones and the strike wing had been launched at 3-4 min). Nothing stalls: the world
is twice the size. **Action:** the bench wants the first contact inside 8 minutes now, with the reason in the check.
OPEN balance signal for the designer: on the 2560 zone the first round of a war falls at 6.4 min (3-ish before).

## 2026-11-06 - Eight island sites have no landing beach since look-terrain (visibilitybench)
**Finding:** `terrain.beaches()` lists 9 islands with a beach; NORTH ROCK, CITADEL, ANVIL, LOOKOUT, CINDER, WELLSPRING,
DRIFTWOOD and SPIRE have none (inland or cliff-bound sites of the mainland). The game handles it: the M35 delivery
spawns the truck at the motor pool instead of landing it (delivery.js: "MOTOR POOL: M35A2 AT ..."), the armour delivery
(armordelivery.js) looks for a beach round the island and reports none; the hover tanks and LCACs take `seaRoute`,
which returns null without a beach (no launch). **Action:** the bench's "one beach per island" assert is replaced by the
list above (>= 9, every beach-less site named); no game change. OPEN for the world owner if landings on those sites are
wanted: cut a beach into the nearest shore of each.

## 2026-11-06 (closeout) - Triage of the orchestrator's suite failures on the integration head (192dd9d / 6713a5b)
Branch merged with ngc/shader-library 684ca7c (= 6713a5b + HANDOFF) as 23c3fa5 first, so every rerun below is on the
integration head plus this branch's fixes. Gate runs (read-only) in `.claude/worktrees/gate/tools/runs/`.

| Scene (gate run) | Cause | Kind | Fix | Rerun |
|---|---|---|---|---|
| bugsweep-war.mjs 1/2 (14-07-24) | the STRIDERs holding a captured island all walked onto its pad's centre and stood inside each other | **game bug** | squadai.js perimeter places (ringSlot), groundsim.js walker separation, squadai.js vehicle overwatch places | (h) |
| wheeledgame.mjs 26/27 (10-43-50) | the ford leg ended on a WALL-clock budget (260 samples of a 400 ms interval) with the jeep two thirds through, wading at 4 km/h | scene / harness (load) | the scene's track samples on the game clock | (i) |
| airfly.mjs 1/2 (11-58-34) | dev/air.js's fixed carrier spot is on HOME ISLAND's land since look-terrain: high ground on the final, the AI held, waved off for terrain, ditched | stale dev fixture | the carrier searched into open water with a clear pattern; the islands drawn round her | (j) |
| bugsweep-landrover.mjs CRASH (13-59-30) | the probe's own `window.__vmax = 0` ran in node (the scene module), not the page | probe bug (mine) | removed (47607c2, the lost session's WIP) | (k) |
| bugsweep-respawn.mjs 5/6 (14-02-46) | 60 hits never kill a Huey: damage.js makes every failure survivable and the deck repairs it; the probe never tested a respawn | probe bug (mine) | the Huey lost by killPlayerZ (the game's own crash / ditching path) | (l) |
| cockpit.json 3/5 (16-13-09) | the scene dispatched its mousedown on window; main.js works a switch only on a mousedown whose target is the canvas (2216951, so HTML UI clicks never reach the cockpit) | stale scene | the click goes to `document.elementFromPoint` at the switch, as a real click does | (m) |

### (h) The STRIDERs holding a captured island stood inside each other on its pad (bugsweep-war 1/2) - GAME BUG, fixed
**Finding:** the gate's war run (192dd9d, 11 min of war, seed as the game) had nothing in its bad list but "two ground units
inside each other": from t 429 the eight STRIDERs that took CINDER stood as {1, 4, 6, 8} at (831, -639) and {3, 5} at
(830, -639) (7 pairs within 0.4 m, y 109 on the pad), from t 549 the eight that took SPIRE likewise at (-249, -1719) (7
more pairs), unchanged to the end (t 690): two clumps of machines inside one another on each pad, what a player flying
over an enemy island sees. No unit in the sea, no NaN, no stranded aircraft, crash log clean (only E06 / E07 from
SwiftShader). **Cause:** `runaway/squadai.js` act(), state 'defend' (the order groundwar.js gives every squad on an island
its side holds): each member's place is `chooseCover(...)`, which returns null with no known threat (and when nothing
hides); the fallback was `[ox, oz]`, the order point itself, for every member of every squad, so all of them walked onto
the pad's centre and stopped within 1.5 m of it. Reproduced in node (`scratchpad bs2c/stack.mjs`: the bench's sandbox
island, 8 STRIDERs in two squads with 'defend' at the pad, nobody to fight, 150 s): **all 28 pairs within 1.2 m, minimum
0.00 m** (kinematic, far) / **0.02 m** (full walker sims, near), and 0.3-0.5 m apart in the column walking in.
**Fix:** (1) `squadai.js ringSlot`: with no cover to take, a walker gets a place of its own on a perimeter round the
point - one ring for every squad of the side holding that point (the squads of one landing share the order), evenly
spaced at half the order's radius (15 m for r 30), pulled in toward the point off water and out of obstacles; refreshed
every 15 s (the Marines' AI does the same: marineai.js ringSlot). Node: minimum pair **10.0 m** (far) / **10.3 m** (near),
no pair under 1.2 m during the walk-in either. (2) `groundsim.js apart()`: a walker separation, the safety net for the
other places the squad AI can give two squads' members the same spot (assault slots `(n - 1) * 4` by index in the
squad, flank `(n % 3) * 3`, one retreat rally): a push away from any other live STRIDER of the battle within APART
m. Two or three STRIDERs sent to one point now stand 1.8-2.0 m apart (base: 0.09 m). (3) `squadai.js` vehicles in a
mixed squad's overwatch take their place by rank among the squad's vehicles (it was the member index's parity: a
third vehicle took the first one's spot). Benches: runawaybench 48/48 (its defend check unchanged: furthest machine 24 m,
r 28), groundwarbench 35/35. Balance: see (h2). In-game rerun of the war probe: row below.

### (i) wheeledgame 26/27: the ford was not too deep, the follower and the engine were right - the leg ran out of wall time
**Finding:** the gate run's ford leg (now that the finder works) ended with the jeep at (4002.3, 1182.5), 4.3 km/h, gear 1,
947 rpm, wading 0.46 / 0.53 m, engine running, no hydrolock: still on the shallows leg. New probe
`tools/scenes/bugsweep-ford.mjs` (the same finder, the same driver.js follower at 5 m/s, every sample on the GAME clock,
the terrain along the path) on the integration head before any change (run 2026-11-06_16-43-21, PASS 4/4): the path
S0 -> P -> Q -> R is 51 m, deepest ground -0.36 m; the jeep enters at 9 km/h, slows to 4 km/h in the water, leaves, and the
follower is done **24.3 s of game time** after it started, engine running at 1232 rpm, no hydrolock, depth 0 (the
wheels saw 0.67 m once: the follower cuts the right-angle turn at P over -0.52 m ground; two 'deepWater' events, no
harm). The gate's position is this run's at t 21.8 s: ~15 s of the 24 the ford takes. **Cause:** the scene's `track`
pushed a sample every 400 ms of WALL time and the leg ended at 260 samples (104 s of wall), which at the gate's 1-4 fps
(load 30+) is 10-40 s of game. **Fix:** wheeledgame.mjs `track` samples every 0.4 s of GAME time (a 50 ms poll of
`__G.war.time`), so every leg's sample budget (70, 120, 60, 260) is game time. Not the shallows, not driver.js, not the
engine model.

### (j) airfly.mjs 1/2: the dev page's ALBATROSS was parked on HOME ISLAND
**Finding:** reproduced in node with dev/air.js's own placement, env and step (`scratchpad bs2c/airsortie.mjs`): the fixed
spot (-350, -40) has islandH **+2.6 m** (land since look-terrain), the lane search found 0 m of water in every direction
(yaw 0), the Tomcat's RTB logged "HOLDING - HIGH GROUND ON THE FINAL" for 240 s (pilot.js asks the host to turn the ship:
the dev page never does), went to FINAL at t 280 and "WAVEOFF - TERRAIN" at 289, and ditched; lso at the scene's check R
1083 m, lineup -174 m. The airbench sortie (its own sea-only world) traps. **Fix:** `game/dev/air.js` searches outward
from the old spot for deep water (< -8 m) with clear water over the sortie's box in the ship frame (2.6 km ahead, 1.6 km
astern, 700 m either side; 0.6 s in node) - (-875, -2535) heading west - draws the islands round her (3.2 km, 16 m
cells) and gives the AI the game's ground everywhere (`terrain = max(0, islandH)`, no 800 m window). Node: RTB 40 s,
FINAL 89 s, trapped on the 3 wire at 139 s (lso at 500 m: lineup 3.0 m, glideslope -0.4 m, AoA 10.3, 60.7 m/s - the
2026-10-24 passing run had 2.3 / -0.3 / 10.3 / 60.5). Rerun 2026-11-06_16-57-30-airfly **PASS 2/2** (3 wire).

### (k) bugsweep-landrover CRASH "ReferenceError: window is not defined"
My probe's own line: `window.__vmax = 0;` stood in the scene module (node), not in an eval (the page). Removed in
47607c2 (the lost session's uncommitted WIP, reviewed): the page-side eval keeps `window.__vmax || 0`. Rerun: row below.

### (l) bugsweep-respawn 5/6: the probe's way of losing the Huey never could
`__G.hurtPlayer(0.5)` x 60 on the deck: alive, "FUEL TANK HIT - LEAKING". By design (damage.js since 2fb18f3: "failures
are simulated, survivable states rather than instant deaths"; the Huey dies by ditching, a rotor strike or a crash) and
on the ALBATROSS the deck service repairs it every frame - so the probe's five passing expects compared a Huey with
itself and never saw a respawn. **Fix:** the probe loses it by `__G.killPlayerZ('TEST: ...')`, the path those three
events take (wreck, onUnitLost, then autoNext's NEW CREW from the fleet after 2.4 s), and expects the loss both times.
Rerun: row below.

### (m) cockpit.json 3/5: switch clicks dispatched on window
main.js's switch handler runs only for a mousedown whose target is the canvas (2216951, 2026-10-25: so a click on the
HTML radio desk or a menu never works a cockpit switch; ch46fly / tomcatcockpit were updated then, cockpit.json was not).
The hover worked ("MAIN FUEL [ON] - CLICK", "FIRE ...") and the mousedown on window was ignored. **Fix:** the scene clicks
`document.elementFromPoint(x, y)` at the switch's projected position (a real click's target; an overlay over the switch
would now fail the scene for a real reason). Rerun 2026-11-06_16-54-24-cockpit **PASS 5/5**; the element under both the
MAIN FUEL switch and the FIRE EXT button is the canvas `#gl`.

### (h2) Balance: does the separation change the bench fights? Not measurably
groundwarbench's 8-seed fight set (13 dug-in Marines vs 8 STRIDERs with 'take', 360 s; `node tools/groundwarbench.mjs fight
<seed> 360`, `scratchpad bs2c/fightab.sh`), base = 23c3fa5 vs this branch, Marines standing per set of 8 fights: three
3-set batches looked like a shift (base 34.0 / 27.3 / 28.3 vs branch 26.0 / 17.7 / 23.7) but the third batch had the
separation DISABLED (APART 0: the fights' code paths identical to the base), and a larger interleaved batch (stopped at
the close-out: 5 base sets, 4 branch sets) gave **22.8 vs 23.8**. The walker sims use Math.random (the bench says so):
set-to-set spread ~5-6 Marines; no balance effect is claimed either way. The bench's balance checks pass.

### (n) The MBT trim probe had three bugs of its own (bugsweep-mbt.mjs, the lost session's)
It spawned the tanks with no battle (the ground sim steps only battle units with a squad AI: the drive would show the
placement), followed the tank's sim object (its p is an array: the camera and the war's ear went to NaN, rwaudio's
setTargetAtTime threw every frame, war time stopped and the view went black - the 10:50 and 17:05 runs), and once
stepped, its squad saw the parked Huey and drove off to an overwatch stand-off at 6 m/s. Now: SANDBAR's battle, a squad
of its own frozen in place, the camera on the ground-sim unit. A non-finite value reaching rwaudio throws inside the war's
update; in play that needs a NaN camera or unit first (none seen), so no game change - noted for robustness.

### (o) 2026-11-07 - A non-finite value reaching the RUNAWAY audio threw inside the war update every frame - guarded at the source
**Finding:** the 17:05 MBT probe run (a NaN camera = the war's ear) had rwaudio's setTargetAtTime throw a TypeError every
frame; the throw is inside war.update (groundwar.js sound()), so the war's time stopped and the view went black. Reproduced
in node with a WebAudio mock whose AudioParam throws on a non-finite value as Chrome's does
(`evidence/bugsweep-2/rwaudio-nan-node.mjs`): a NaN ear with loops() or an event(), a unit at NaN in loops(), an event at
NaN: **4 throws of 4**. In play it needs a NaN camera or unit first (none seen in any run), but one bad value anywhere
upstream then took the whole war down with it. **Fix** (23ac159, `runaway/rwaudio.js`): listener() keeps the last finite
ear, near() is 0 for a non-finite distance, loops() reads each unit's servo / fan / charge / engine / speed as 0 when
non-finite and never sets a param to a non-finite value, event() returns unless k > 0.01 (NaN fails), burst() / tone()
return on non-finite arguments. Node: 0 throws, a finite strider still sounds (servo gain > 0).

### (p) 2026-11-07 - A seized T-90M at rest on SANDBAR's concrete apron rolled 1.38 deg - the ground sim did not know the apron is paved
**Finding:** bugsweep-mbt run 2026-11-07_16-59-18 (after the probe was moved clear of the fuel farm: the 16:51 run's M1A2 side
picture was the inside of a building wall): both tanks pitch 0.00 deg on 0.00 deg ground (the preload fix holds), but the
T-90M rolled **-1.38 deg** with left loads 36-44 kN against right 35-43 kN. Run 17-07-14 measured the ground the drive stands
on (GS.hAt, the battle map's 2 m grid, +-3 x +-5 m): relief 0, cross grade 0.00 deg - FAIL on the new roll expect. Reproduced
in node through GS.addMBT on dead-flat ground (`evidence/bugsweep-2/mbt-roll-node.mjs`, before: roll -1.38, the direct
createMBT harness with a 'paved' env: 0.00). **Cause:** groundsim.js armorEnv.surface: above 1.2 m it is grass or dirt by
`sin(x 0.05) cos(z 0.047) > 0.3`, with no notion of the pad aprons; the boundary ran between the T-90M's tracks, and Bekker
sinkage at ~80 kPa is ~5 cm on 'grass' (sandy loam, n 0.9) and ~0 on 'dirt' (clay, n 0.2): one side sat 6-7 cm lower. The
player's armour world (armorworld.js) has always called every pad within 26 m (20 on a cave island) paved. **Fix:** the ground
sim does the same (`onApron`, via maps.at). Node after: roll 0.00 / 0.00 inside the apron and 60 m out; runawaybench 48/48,
groundwarbench 35/35. Off the aprons a soil boundary under one track still tilts a tank at rest, in the ground sim and for
the player's M60 alike (armorworld's grass/dirt noise threshold): physically what a 5 cm softer soil does, left as it is.

### (q) 2026-11-07 - OPEN (not fixed here): the ground war's battle maps have no obstacles in the game
gwmap.js keeps an obstacle list per island for the RUNAWAY squad AI (cover points, line of sight, ringSlot's 'out of
obstacles', walker steering) and the sim's segment tests, but `maps.setObstacles` is called only by the node benches and my
evidence scripts - nothing in the game feeds the islands' buildings (I.structs, which GR.collide uses for the player) into
it. So STRIDERs, RW-7s and seized MBTs neither collide with nor take cover behind island buildings, and the squad AI's cover
search finds only terrain. Not seen as a defect in any picture yet (the war run's defenders stood on a ring clear of the
buildings); it needs a design decision (which structs, obstacle shapes, the cost of re-keying on rubble) for the ground-war
owner. Noted here, not changed.

### (r) 2026-11-10 - The MBT probe's M1A2 side picture was taken from inside a fuel-farm mesh (probe, fixed)
**Finding:** bugsweep-mbt run 2026-11-10_18-59-33 passed 7/7 (both tanks pitch 0.00 / roll 0.00 on 0.00 deg ground, loads
M1A2 39-54 kN, T-90M 35-43 kN, both sides equal), but its `m1a2-side` picture is a grey wall with a post in front and the
tank's tracks showing under it (copied as `evidence/bugsweep-2/runs/mbt-18-59-33-m1a2-side-obstructed.png`): the camera
17 m off the right flank stood inside a mesh that is not in `I.structs`, which is all the spot search keeps clear of.
**Fix (probe only):** `tools/scenes/bugsweep-mbt.mjs __clearYaw` raycasts from each candidate camera spot to the hull
against the scene's visible plain meshes (no sprites, instanced grass or skinned figures) and takes the first yaw with
nothing in the line of sight (right flank, left flank, then +-0.25 rad), and two new expects per tank say the side and
front-quarter cameras see the hull. Run 2026-11-10_19-17-36: the M1A2's right flank reported `Mesh @0.0` (the camera
inside it), the left flank clear; PASS 11/11, all four pictures show the tank.

### (s) 2026-11-10 - OPEN (not fixed here): the next Huey is delivered into the burning wreck of the last one
**Finding:** bugsweep-respawn run 2026-11-10_19-23-41 (PASS 7/7: two losses by `killPlayerZ`, NEW CREW each time, scene
nodes 8628 -> 8631 -> 8631, pool 6 -> 8 -> 6, lives 3 -> 2 -> 1): in pictures 03 `respawned` and 04 `respawned-twice` the
new Huey stands on the deck spot under a column of fire and black smoke - the fire is the wreck's, the new aircraft looks
as if it is burning (`evidence/bugsweep-2/runs/respawn-03-respawned.png`, `respawn-04-respawned-twice.png`). **Cause
(read, not traced further):** `main.js killPlayerZ` calls `fx.explode(H.pos..., { fire: 45, ... })` (45 s of fire at the
spot), and autoNext brings the NEW CREW 2.4 s later onto the same deck spot. In play this needs a loss on or right over
the deck spot (a deck crash, a ditching alongside). Picture 03 also shows the HUD's "RPM! OVERTORQUE" caution on the new
Huey at NR 92 %, TQ 57 PSI, collective 0 while the rotor comes up - possibly part of the same delivery, unverified. Not
this branch's change; for the owner of main.js / fleet delivery: move the fire with the wreck, cut it short when a new
craft is delivered to that spot, or deliver to another spot while it burns.

### (t) 2026-11-10 - OPEN (not fixed here, dev page only): airfly's SHAHED salvo view is empty sea, the drone at ALT 4 m
**Finding:** airfly run 2026-11-10_19-56-30 (PASS 2/2: CAP, 3 wire) picture 09 `shahed_salvo` is sea and a far coast, no
drone in view, the HUD "SHAHED [1/5] CRUISE hp 1 / EAS 70 kt ALT 4 m" 12 s after the start; on 2026-10-24 (run
agent-a760c589c7dc32d71 09-25-43) the same view showed the drone in frame at ALT 70 m, EAS 110 kt. The gate's base run
(192dd9d, 2026-11-06_11-58-34, before this branch's dev/air.js change) has the identical 4 m / 70 kt picture, so it is
not this branch's change (it predates it; most likely since look-terrain moved the world, as for the carrier spot (j)).
Evidence: `evidence/bugsweep-2/runs/airfly-09-shahed_salvo.png` (now), `airfly-2026-10-24-09-shahed_salvo.png`
(before). Not chased: `?fly=shahed` is a dev page; the game's own SHAHED salvos were not checked here. For the owner of
dev/air.js / the drone AI. The REAPER view (picture 08) now draws the land again (closeout item 5): verified.

### (u) 2026-11-10 - OPEN (not this branch's): groundwar.mjs - the RW-7 hover tank never arrives at SANDBAR; the scene's door-gunner leg can leave one STRIDER
**Finding:** groundwar.mjs on this branch: 8/10 (19-57-51), 9/10 (20-10-33); on the base 6713a5b (a `git archive` of
6713a5b's game/ and tools/ in my scratchpad, the same scene, same load) 9/10 (20-05-13). The failing expect in all three:
"the hover tank came ashore and joined the fight" after `__ff(150, until !__hv.transit)`. A diagnostic copy of the scene
(2026-11-10_20-16-12-gwdiag, log copied) read the RW-7 after those 150 s: still in transit at (2254, -1229), waypoint 5
of 17 of its sea route, 2.7 km from SANDBAR's pad (526, 917), drawn by no view (an enemy unit under fog of war: `fogVis`,
so picture 08 shows empty sea on the branch; the base run's picture happened to show it). A try with 480 s (20-20-46,
scene edit reverted): still in transit at (817, 1145), ~370 m from the pad, after 480 s - so it is not only the budget
(it may be stuck short of its beach; not traced). That run also had the Sea Knight not on the ground inside its 260 s
(t 504), so 7/10: the scene's fixed war-time budgets are tight on the 2560 m zone (its own comment: "the KRAKEN is ~3 km
out on the 5 km zone"). The second failure of the first run, "both sides fire since the landing", is the scripted door
gunner's leg (bullets with Math.random spread and a rocket every 2 s until two STRIDERs are left): a rocket took two of
three, leaving one STRIDER, which died before firing (`since: { 2: 0 }`); the base run and the branch's second run left
two and passed it. Nothing in this branch's diff touches the hover transit (GS.transit / stepTransit, launchHover, the
sea route), the Sea Knight or the gunner. **Evidence:** `evidence/bugsweep-2/runs/groundwar-*` (logs of all five runs,
the base's and the branch's picture 08). **For the ground-war owner:** why the RW-7's crossing does not finish (stuck
short of SANDBAR's beach?), and the scene's budgets on the large zone.

## 2026-11-06 - Error audit of the headless runs (crash-log codes, console errors, THREE warnings, NaN)
All runs of this branch and the gate's base runs finished so far (smoke, tomcatcockpit, foot) carry only E06 LONGTASK
and E07 LOWFPS lines in client-log.txt (SwiftShader at 1-4 fps: expected) - no E01-E05 / E08 / E09, no console errors,
no THREE warnings, no NaN / undefined in log.txt. Updated below as the queue and the war run finish.
**2026-11-10 closeout runs** (12 run folders 2026-11-10_*): E06 / E07 only, 0 page errors, 0 console errors, except
19-11-36-bugsweep-mbt's 4 E04 = my camera helper's own "Raycaster.camera needs to be set" console errors (fixed in the
next run); the NaN / THREE matches in the logs are the scenes' own code echoed by `eval` lines, not output.

## Not fixed here, for the owners

### For the infantry owner (Sol)
(none yet)

### For qa-sweep / look-polish
(none yet)

### For the owners of main.js / ground war / dev pages (open, from the 2026-11-10 closeout)
(s) the next Huey delivered into the last one's wreck fire (main.js killPlayerZ fire 45 s + autoNext on the same spot);
(t) dev/air.html's SHAHED salvo view (ALT 4 m, no drone in view; the base the same); (u) groundwar.mjs - the RW-7's
crossing to SANDBAR never finishes (2.7 km out after 150 s, ~370 m out after 480 s), base and branch alike, and the
scene's fixed war-time budgets; (q) the battle maps have no island obstacles (ground-war owner, unchanged).

## Devlog
`docs/devlogs/2026-11-06-bugsweep-2/devlog.html` (built 2026-11-10 from the draft in
`docs/ngc1980/evidence/bugsweep-2/devlog-draft/`: notes-head.json + notes-results.json -> notes-build.mjs ->
`docs/devlogs/2026-11-06-bugsweep-2-notes.json` -> tools/devlog.mjs with 21 runs; ten changes, 16 media items, each
looked at before `reviewed: true`). `tools/devlogcheck.mjs`: **8/8** (manifest, links, images, no overflow at 1280 /
390 px, no browser errors; review shots tools/runs/2026-11-10T20-28-10-145Z-devlog-review).
