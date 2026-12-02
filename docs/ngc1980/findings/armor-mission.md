# armor-mission: the two game-side faults of the armour mission (deck park occupancy, the AI tank driver's unstick)

Branch `ngc/armor-mission` off `ngc/shader-library` 9b11e0d, worktree `.claude/worktrees/armor-mission`. Both faults were
diagnosed by integ-verify (findings/integ-verify.md, armorgame (1) and (4), `tools/scenes/m113deckprobe.mjs`); this
branch fixes them in the game and proves it with the probes and the owed scenes. Headless runs one at a time with
`CHROME_PATH=... SNAP_NAV_MS=120000 node snap.mjs scenes/<scene>` (SwiftShader, res 0.45, 1-3 fps, load average 25-35
with two other agents on the PC). Every PNG of every run opened and looked at. Evidence in
`docs/ngc1980/evidence/armor-mission/`.

## Fault 1 - `GR.deckSpot(k)` returned parks by deck height only: the M113 was spawned into the fleet's M35

**Cause** (`game/js/ground.js`): `GR.deckSpot(k)` filtered the five deck parks (plus the spare) only on `deckClear`
(the deck flat at deck height over a car's footprint) and returned candidate `k`, whoever stood there. motorpool.js
`newGame` parked the fleet's M151 at `deckSpot(0)` and the M35A2 at `deckSpot(1)` (PARK 2); armorgame step 4 (and any
"next deck park" caller) spawned the M113 at the same `deckSpot(1)`, inside the truck's bounds box; armorworld's obstacle
push kicked it 2.9 m/s aft and the carrier's turn dropped it in the sea.
**Fix**: `GR.deckSpot(k, skip = null, r = 3.2)` is now the k-th FREE park: flat deck AND `GR.clearAt(x, z, r, skip)` (no
craft, wing or structure within r = the vehicle's half length; `skip` = the craft being re-spotted, which may stand on
its own park). New `GR.deckSpots()` lists every free park forward to aft. Callers: motorpool.js `newGame` asks for the
M35's park after the M151 is on the deck (`deckSpot(0, null, 3.6)` = PARK 2 as before); `spotFor('deck')` =
`deckSpot(0, null, r)`; main.js `placeVehicles` puts the M113 on `deckSpot(0, m113C, 2.6)` (PARK 3 as before),
`deckSpotFor` = `deckSpot(0, def, r)`, `marineSpots` lists `deckSpots()`. With every park taken `deckSpot` returns null
and the callers report "no room" as they did.
**Scene**: `m113deckprobe.mjs` part A spawns at the ORIGINAL `GR.deckSpot(1)` again and asserts it is a free park (nothing
of the fleet within 5 m, `clearAt` true), the track loads on control are its weight and it does not move, and it holds
its ship-frame spot through the carrier's 700 m turn. `armorgame.mjs` step 4 is back to the original `deckSpot(1)` call
(the integ-verify first-free-spot workaround removed).

## Fault 2 - the AI tank driver stalled against vehicles parked beside the lane

**Cause** (`game/js/units/armor/armordriver.js`): the obstacle avoidance only looked at obstacles between the hull and the
look-ahead point (`t < 0` skipped), so a parked car the hull was already abeam of (after cutting the T-junction corner
at 21 km/h with a 9 m look-ahead) was ignored while the hull side rubbed on it; stuck was detected only from the hull
speed (< 0.25 m/s for 4 s), and the unstick backed 3 s on a timer steering "the other way from the last steer" (no
knowledge of what it was against), then re-ran the identical approach; after three tries it gave up (`state 'stuck'`).
With the M151 parked on the motor-pool ring right on the tank's line to the lane, and the village Lada at the inside of
the T-junction, the identical approach lost 1 time in 2.
**Fix**: (a) stuck is detected from real progress along the route too (`D.dist` not shortening by 0.6 m for 5 s with a
speed commanded); (b) at a jam the driver finds what it is against (`opt.env.obstacles`, the nearest solid thing at
the nose: `D.jam`), backs a growing distance (4, 5.5, 7 ... 10 m, distance-measured, time-capped) with the T-bar set to
swing the nose away from it (the forward sense for the M60's cross-drive, which yaws the same way in reverse; the
opposite for the M113's controlled differential, as trackfm models them); (c) the avoidance margin for that obstacle
grows 1.4 m a try (`D.off`, up to 6 m) and obstacles abeam (`t > -halfL`) are now avoided with an aim point ahead of the
hull beside them; (d) the tries reset once the route is 12 m past the jam; `state 'stuck'` only after 12 tries with no
progress. (e) `'arrived'` now means stopped: within `arrive` of the last point the driver brakes and stays `'driving'`
until the hull is below 0.4 m/s (armorcraft's `canExit` refuses a rolling tank: armorgame's hatch exit after the
hillside failed because Y was pressed at 'arrived' with the tank still rolling at 8.8 km/h). armorcraft passes
`halfL: TY.L / 2`.
**Parking**: `GR.motorPool` (ground.js) now skips ring spots whose footprint (+2 m) lies on a road (`GR.roadAt`, set by
main.js from world/net.js `roadAt`); the village kerbside cars (wheeledworld.js) park at `hw + 1.0` from the centreline,
off the lane already. See the armorlane probe for the check of every parked vehicle near the home pad against the road net.

## Runs

| # | Scene | Result | Run folder (tools/runs/) | Pictures looked at | Notes |
|---|---|---|---|---|---|
| 1 | m113deckprobe.mjs (first code state) | PASS 5/5 expects; snap flagged "Game source changed during this run" (my main.js type-cast edit landed mid-run: not a page error; rerun as row 7) | 2026-11-03_10-08-36-m113deckprobe | 5/5: the M113 on PARK 5 at +3 s, +6 s, after the turn (sea moving past, island astern); the M60 at the lane end in the village square from the chase and from above | `GR.deckSpot(1)` = PARK 5 (free parks: 4, 5, 6: the M151 on 1, the M35 on 2, the M113 itself on 3 at game start), fleet 26-30 m away; loads on control 56.7 / 56.6 kN (its weight, was 7.8 MN), vel 0; held ship-local (-10.51, -42.02) through the turn. Lane: one jam at (-1479, 1536) against the kerbside `landrover-15`, backed once, arrived in 97 s game time. Camera note: the chase camera at the lane end sits inside a house roof (scripted cosmetic) |
| 2 | armorlane.mjs (new probe, before the crawl-past change) | PASS 6/6 | 2026-11-03_10-30-22-armorlane | 7/7: the lane past the motor pool, three lane ends in the square, the nose-on jam, backing off, round it | Parking check: the motor pool's M151 (-1497, 1545) and M35 (-1505, 1545) are off the road net (in integ-verify's run the M151 stood at (-1489, 1531) = the lane's first metres, lane start (-1490, 1532)); the M60's spot (-1515, 1525) off road. Three drives arrived (run 1: one jam vs `beetle-19` at the T-junction, 1 try; runs 2-3: one jam between them, 1 try). The deliberate nose-on jam (6.5 m short of `landrover-13`, the spawn put the hull against `house38`): backed, went round, arrived at the point 20 m past the car; no parked car wrecked. Picture 05 carries a "THROWN ABOUT - 1 FRAGMENT - THORAX" crew message from the probe's spawn against the house (a probe artefact, not a lane event). Picture 04: a plain blue box on the lane behind the tank = an ambient traffic lorry at its far LOD (world/ambient, cosmetic, not armour) |
| 3 | armorgame.mjs | **PASS 18/18**, 0 page errors (was 16/20 on 5b6f168: 18 expects + 2 waitFor timeouts) | 2026-11-03_11-05-03-armorgame | 18/18 | Step 1: the lane drive from the motor pool arrived (`drv: arrived`, 0 km/h, 17 km/h on the lane in picture 03 with the M151 off it). Hatch exit after the hillside PASSES: `arrived` reported at -1.2 km/h (stopped), Y gets the crew out 2.75 m beside the hull. Gunnery: target line clear of AA guns, first round hit (`last: fuel`, NORTH ROCK fuel destroyed), 2 hits. Step 4: `deckSpot(1)` = PARK 5, `free: true`, the M113 held its ship-frame spot through the turn (< 0.3 m). Swim, LCM-8 landing all pass. Visible notes: 02 driver head-out looks into the gun tube's underside / mantlet (the eye point under the hatch lip, pre-existing: same in integ-verify's run); 11 gunner station = coarse blocks (look-armor open item); 16 the commander afloat sees the hull roof as a flat dark slab |
| 4 | armordmg.mjs | PASS 3/3 | 2026-11-03_11-39-38-armordmg | 4/4: thrown track + engine fire, engine deck, smoke and fuel stains, repaired | The M60 at the home motor pool with the M151 and M35 on the ring beside it (off the lane, the pad ring and flagpole in frame); the fire's smoke column is the opaque black smoke look-fx holds (known) |
| 5 | tankinterior.mjs | PASS 2/2 | 2026-11-03_11-46-21-tankinterior | 14/14 | dev/tank.html, identical to integ-verify's row 10: periscopes, panel, T-bar, range selector, head-out (the gun tube over the hatch), moving; day 8x, TTS 8x WH / 3x BH; gunner station (coarse blocks, look-armor's open item); commander |
| 6 | wheeledgame.mjs | **not run (stopped 12:20)** - the coordinator stopped all scenes (Jay Jay needs the CPU); 6 of its pictures taken, no result | 2026-11-03_11-48-13-wheeledgame (partial) | 0 | owed: the motor-pool change moves the ring spots off the lane and `GR.deckSpot` semantics changed (first free park); the scene's deck steps use the parked M151 on PARK 1 (unchanged) |
| 7 | m113deckprobe.mjs rerun on the final code | **not run (stopped 12:20)** | - | - | owed: row 1 ran before the driver's crawl-past change and the type-cast edit (the deck part is unaffected by either) |
| 8 | armorlane.mjs rerun on the final code | **not run (stopped 12:20)** | - | - | owed: row 2 ran before the crawl-past change (`vs <= 3 m/s` while passing a close obstacle), which armorgame row 3 did run with |
| 9 | smoke | **not run (stopped 12:20)** | - | - | owed |

Checks on the final code: `node tools/check.mjs syntax` 814/814, `node tools/check.mjs types` 553 (baseline 553).

## State at the stop (2026-11-03 12:20)
- Fault 1 (deck park occupancy): FIXED in the game and VERIFIED by m113deckprobe (row 1, the original `deckSpot(1)` call) and
  armorgame step 4 (row 3) on the final game code. The scene workaround in armorgame.mjs is removed (step 4 back on
  `deckSpot(1)`); the integ-verify probe keeps the "free park" assert as a regression check.
- Fault 2 (the AI driver's unstick): FIXED in the game; VERIFIED by armorlane (row 2, 3 lane drives + the nose-on jam, 6/6)
  on the code before the crawl-past tweak and by armorgame step 1 (row 3) on the final code. The motor-pool parking fault
  (the M151 on the lane's first metres) is fixed and verified (row 2's road-net check).
- armorgame's two scene-layout fails: the hatch exit was a game fault after all (`'arrived'` reported while still rolling,
  `canExit` refused) - fixed in the driver; the AA gun in front of the target was the scene's target picker - fixed in
  the scene (rejects a line with another structure on it). armorgame 18/18.
- Owed: wheeledgame, smoke, and the two probe reruns on the final code (rows 6-9); a quiet-PC look at the lane drive in
  the browser (does the crawl past parked cars look right); the M113's reverse-steer sense in `unstick` (controlled
  differential: coded from trackfm's comment, not exercised by a scene - the M113 is never AI-driven on a lane here).
- Processes left running: none (the wheeledgame browser was stopped at 12:20).
