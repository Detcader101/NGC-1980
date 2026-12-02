# Findings: ngc/qa-sweep (clipping and placement sweep of every player view)

**Status (2026-11-10, closeout for merge; branch head: see the last commit):**
- Done 2026-11-10 (headless SwiftShader, load 15-28 from other work, one scene at a time):
  - Tomcat verification (qa_tour_a `QA_PART=tomcat`): run `2026-11-10_18-59-31-qa_tour_a`, 9/10, 37 shots all looked at.
    RIO-seat views, exterior canopy / crew, gear, stores and the crew probe clean (entry "Tomcat pilot and RIO figures"
    below). The one FAIL is the tour's own 10 s wall-clock wait for the climb-out (the jet still rolling: STOP FIRST).
  - Open item `bridge-port`: the face 2.33 m ahead was the port bridge wing's top behind the bridge's wall, i.e. the
    probe's (it raycast the island model through the interior): qa_third's hull check now skips faces behind interior
    meshes (runs `2026-11-10_19-25-16-qa_third` old check FAIL, `2026-11-10_19-28-46-qa_third` new check 6/6, the view
    identical to its model-hidden twin).
  - New, found on the way and fixed: the bridge's window band laid a dark plane across the bridge in third person
    (albatross.js; entry below); it had passed on 2026-11-07 because the hull check looks for `albatross-hull` only.
    Full qa_third on the fix: run `2026-11-10_19-37-34-qa_third`, 54/54, 40 shots all looked at.
  - KRAKEN deck shot (qa_tour_a new `QA_PART=kraken`): run `2026-11-10_20-15-00-qa_tour_a` 1/1: `parts.deck` found,
    `flightdeck` at local y 8.01 (8.013 over her waterline). Its shots show empty sea: the enemy's ships are drawn only
    where the fog of war is lifted (war.js `fog.visibleAt`); the scene now lifts the fog for the fleet part.
    The naval regression (run `2026-11-10_21-21-49-naval` 07 / 08) shows her painted deck on top of the hull
    (markings, the angled deck lines, the parked drones on it). Rerun with the fog lifted: run
    `2026-11-10_22-56-39-qa_tour_a` 2/2 ("the KRAKEN is drawn", the deck probe), 8 shots looked at: the painted deck on
    her deck under the parked drones (`after-kraken-deck-close.png`); the same frame with the mesh moved back to y 0 at run
    time (the old placement) shows the hull frames and the sea inside her
    (`before-kraken-deck-close-old-placement-y0.png`).
  - Regressions (every shot looked at): smoke 5/5 (`2026-11-10_20-19-25-smoke`); hueycockpit 7/7
    (`_20-46-22-hueycockpit`); tomcatcockpit 32/32 (`_20-57-24-tomcatcockpit`); xrgameplay 26/26 (`_21-13-41-xrgameplay`);
    naval 5/5 (`_21-21-49-naval`); lookcarrier 3/3 (`_22-21-44-lookcarrier`, the bridge, its deckhead and Pri-Fly clean);
    interiors 16/20 (`_20-21-21-interiors`): the same four FAILs, same steps, as the look-huey-2 run of 2026-11-02 on the
    older base (`look-huey-2/tools/runs/2026-11-02_18-07-15-interiors` 16/20): "out again" (Y out of the Huey cabin seat
    0.6 s after V, wall clock) and the village house door / hall waits, so not this branch's; no placement defect in its
    17 shots. qa_ship (`_21-31-43-qa_ship`) 56/57 over parts fp, inside, deck (78 shots), then cut off by my own 3000 s
    `timeout` (the "Target closed" page error); the one FAIL is the FRONT CHECK at `fp-deck-island-street-2`: a walking
    deck crewman within 0.8 m for one frame (the 1.6 m list a second earlier had him, the frame after had nobody;
    `qa_ship-island-street-walker-passing.png`), not a placement defect. Its parts ext, sea, sky, ships, rerun
    on their own (`2026-11-10_22-32-53-qa_ship`, 26 shots looked at, no placement defect): 1/2, the FAIL a 30 s
    wall-clock wait for the AI escort Tomcat to reach the catapult (`tomcat-escort-on-the-cat`; jet AI, not this
    branch's; its LCM-8 and the KRAKEN shots there show empty sea because of the fog of war, as above).
    Scripted camera `deck-island-street` (73) also has a passing crewman's head in front of it (tour camera, not a view).
  - `node tools/check.mjs syntax` 840/840; `types` 545 (baseline 545).
- Not swept, carried to the native build's view check: qa_tour_a parts hangar, hornet, ch46, huey, fleet (beyond the
  KRAKEN shots), menu, title; all of qa_tour_b (foot, armor, wheeled, village, westgate, c130, mv22, sr71, cave, water);
  all of qa_tour_c (VR, both eyes). The deck and island parts were swept on 2026-11-06 (before the 6713a5b merge);
  qa_third re-covers the island and hangar on the merged code.
- Open: none in this branch's area. Questions left for others: the Tomcat's view straight back from the RIO seat
  (tomcatmodel.js, entry "Tomcat pilot and RIO figures"), the F-14 crew datum (Sol, below), the four swallowed
  statements (bugsweep-2, below).
- Devlog: `docs/devlogs/2026-11-10-qa-sweep/devlog.html` (devlogcheck 8/8, run `tools/runs/2026-11-10T23-01-20-828Z-devlog-review`).
- **Resume**: nothing owed; merge. The tour's remaining parts are for the native port's own view check.

**Status (2026-11-07, superseded by the block above):**
- Done 2026-11-07: the parked patch applied and verified (near plane, Y through the deck, window bands, the painted door
  slab); its leaf-sliver fix was not enough: the slits came from the wall inset (shipgeo.js) and narrow leaves (fixed);
  new: the island model's level boxes closed all three stairwells (albatross.js `open()` / `islandRoofs()`), the stray
  red line was the Huey's aim line left on by a comment that swallowed its statement (main.js), the KRAKEN's deck 8 m
  down (same mistake, kraken.js); four more such statements in vehicle sims / ground reported for bugsweep-2. qa_third
  extended (stair wells, port door, line probe, real crouch / prone). Runs `2026-11-07_15-53-48`, `_16-14-12`,
  `_16-39-41-qa_third`.
- Next: the Tomcat pilot / RIO verification (qa_tour_a `QA_PART=tomcat`), regressions (smoke, interiors, hueycockpit,
  tomcatcockpit, xrgameplay, naval, qa_ship, lookcarrier), then the tour parts one at a time: qa_tour_a hangar, hornet,
  ch46, huey, fleet, menu, title; qa_tour_b foot, armor, wheeled, village, westgate, c130, mv22, sr71, cave, water;
  qa_tour_c; deck + island again on the merged code.
- Open: qa_third `bridge-port` (its spot lands on the stairs up to the bridge) reports an island-model face 2.33 m in
  front of the camera after the stairwell fix; the check now prints which face (next run).
- For the infantry owner (Sol): nothing yet.
- **Resume**: from tools/, one scene at a time: `QA_PART=tomcat node snap.mjs scenes/qa_tour_a.mjs --no-benchmark` (with
  CHROME_PATH / SNAP_NAV_MS as in the brief), look at every shot, then the next part. Load 45-55 all day (other agents).

Base: ngc/shader-library 4074cc1, merged up to 58ea673 (6713a5b: bugsweep-2, Sol's figure phase 1) at 16:35. Scenes: `tools/scenes/qa_tour_a.mjs` (parts `QA_PART=deck,island,hangar,tomcat,hornet,
ch46,huey,fleet,menu,title`), `qa_tour_b.mjs` (`foot,armor,wheeled,village,westgate,c130,mv22,sr71,cave,water`),
`qa_tour_c.mjs` (VR, both eyes). Every first-person spot runs qa_ship.mjs's FRONT CHECK (a 9 x 7 ray fan from the
rendering camera; no person mesh within 0.8 m of the eye). Every parked craft gets the CLEARANCE PROBE (`__Q.gap`: the
lowest visible mesh point, precise world AABB per mesh, against the floor the game finds under it with `GR.floor`;
|gap| > 0.2 m is flagged: floating or sunk in). Run folders are under `tools/runs/` (not committed); the reviewed shots
are copied to `docs/ngc1980/evidence/qa-sweep/`.

Off limits in this pass (Codex/Sol owns them): `game/js/units/infantry/**`, `foot.js`, `footsim.js`, `marine*.js`,
`units/air/rotary/figures.js`, `interiors/crewfig.js`. Figure defects go under "For the infantry owner (Sol)" below.

## For the infantry owner (Sol)
- 2026-11-10, F-14 crew datum (from your CDX-20261106-006 patch, applied here in tomcatcockpit.js; crewfig.js untouched):
  qa_tour_a's crew probe measures the seated `jetPilot` person's pelvis bottom 0.11 m under the GRU-7A pan's top in both
  seats (pilot origin y 0.25, pelvis 0.22, pan 0.33; RIO 0.30 / 0.27 / 0.38), i.e. the origin sits 8 cm under the cushion
  the comment says it sits on, and the person's lowest hip point 3 cm under the origin. Not visible in any player view
  (run `2026-11-10_18-59-31-qa_tour_a`: the seat and sills hide it; the helmets clear the glass by 0.26 / 0.31 m and the
  exterior crew sit 5 cm lower still, so pilot and exterior match). If the figure is meant to sit on the cushion, FIG_PILOT
  / FIG_RIO y + 0.11 (and tomcatmodel.js's exterior datum with them) would do it; left as is for you to decide.
- 2026-11-10, the deck tractor's driver (deckcrew.js `seated` pose: `drop = 0.42; lL = lR = 1.45`): seen close from the
  fantail (qa_ship `fp-deck-fantail-1`, run `2026-11-10_21-31-43-qa_ship` 25), he sits on top of the seat back with both
  legs straight out level over the hood, 0.3 m or so above it, no knee bend: legs in the air
  (`for-sol-tractor-driver-legs-in-the-air.png`). Not this branch's file; not changed.
- No figure defect in the island / hangar shots of run `2026-11-10_19-37-34-qa_third` (ready room pilots seated, the
  Pri-Fly Boss on his chair, the bridge crew at the console, the deck crew on the deck).

## 2026-11-10 - The bridge's window band laid a dark plane across the bridge in third person (fixed)
**Finding**: qa_third `third-bridge` (V on the navigation bridge, the camera 2.33 m over the floor) showed a flat dark
blue plane over the whole middle of the frame, the Marine's helmet just under it and the bridge, the crew and the sea
gone. The 2026-11-07 run already had it (`2026-11-07_16-39-41-qa_third` 02) and passed: the hull-face check looks for
`albatross-hull` only.
**Evidence**: before `before-third-bridge-window-band-top.png` (run `2026-11-10_19-28-46-qa_third` 01); the same view
with the band hidden `probe-third-bridge-band-hidden.png` (run `2026-11-10_19-33-40-qa_third` 02); the new
`__Q.firstHit` (the first visible carrier mesh through the frame centre): `Mesh<Group<ALBATROSS` at ship y 19.4, normal
up, 0.16 m from the camera, i.e. the top of the tower's window band (island frame 11.4, the camera at 11.43). After:
`after-third-bridge-window-band-open.png` (run `2026-11-10_19-37-34-qa_third` 07, identical to its band-hidden twin 08).
**Cause**: albatross.js's bridge window band (ngc/look-carrier) is a closed `BoxGeometry` 10.15-11.4 over the island frame
as long and wide as the bridge, with a full 5.4 x 10.4 m "eyebrow" slab on it (11.46-11.54): the same mistake as the
flag plot's band. A standing eye (10.7) is inside the band and sees neither face; a camera above 11.4 sees its top, one
below 10.15 (the stairs up from O-7) its underside. On 2026-11-06 the plane was there too but the 0.5 m near plane cut
almost all of it (it lies 3 cm under the camera): only a dark strip at the horizon showed (run
`2026-11-06_16-42-49-qa_third` 07). This branch's on-foot near plane of 0.05 (below) exposed it.
**Action**: albatross.js: the band's top and bottom triangles collapsed (as `open()` does), the eyebrow a 0.2 m rim
outside the bridge's walls (x 2.5-2.7, z 5.0-5.2 either end) instead of a slab across it. From outside the band and the
eyebrow look the same (the band's 6 cm top rim sits under the eyebrow rim). helm.js still hides the band in its bridge
view. Model geometry only, no dimension changed. The band's underside had also closed the view up the stairs from O-7:
first person at the foot of the O-7 -> bridge ladder looking up saw black above the steps
(`before-well-o7-bridge-foot-looking-up-band-underside.png`, run `2026-11-07_16-39-41-qa_third` 13); now the bridge's
deckhead, its lights and cableway (`after-well-o7-bridge-foot-looking-up-band-open.png`, run `2026-11-10_19-37-34-qa_third`
32), and `third-bridge-port` (the camera at 9.47 on those stairs) shows the bridge's windows above 10.15
(`after-third-bridge-port.png`). Full qa_third on the fix: run `2026-11-10_19-37-34-qa_third`, 54/54, 40 shots all looked at.

## 2026-11-10 - qa_third `bridge-port`: the island-model face 2.33 m ahead was the probe's (probe fixed, nothing in view)
**Finding**: after the stairwell fix the `bridge-port` spot (which lands on the stairs up to the bridge: feet at ship y
15.47) failed "no face of the island model within 2.5 m in front of the camera". The check's printout: centre ray, 2.32
m, an up-facing face 1.66 m over the feet; the new `tower` coordinates (-2.55, 9.12, -2.75): the top of the port bridge
wing (albatross.js `kit.box(1.4, 0.15, 2.4, ..., -3.2, 9.05, -3.2)`, 9.125), outside the bridge's port wall, by the shut
wing door. **Evidence**: run `2026-11-10_19-25-16-qa_third` (old check, FAIL: `{"d":2.32,"at":{"y":1.66,"ny":1}}`), run
`2026-11-10_19-28-46-qa_third` (new check: no unoccluded face, the wing's top `hidden` behind an interior mesh at 1.88 m;
`third-bridge-port` and `third-bridge-port-model-hidden` identical: `probe-third-bridge-port{,-model-hidden}.png`).
**Cause**: the check raycast the island model alone, so it saw through the interior's walls. **Action**: qa_third
`__Q.hullRay` counts a hull face only when no visible mesh of the `albatross-interior` group (walls, furniture, crew) or
a door leaf is nearer on the same ray (the hidden one is printed with what hides it). Not a game defect.

## 2026-11-07 - The island's stairwells were closed by the island model's level boxes (fixed)
**Finding**: on the stairs up to the bridge (qa_third `fp-bridge-stairs-looking-down`, `bridge-port`, whose spot lands on
those stairs) the well below was a flat blue floor, no steps; from the head of each of the three inclined ladders (O-3 ->
O-5, O-5 -> O-7, O-7 -> the bridge) looking down, a flat floor across the well; from the foot looking up, a dark ceiling
where the next level should show. The model hidden, the same views show the steps and the level beyond.
**Evidence**: before `before-well-{o3-o5,o5-o7,o7-bridge}-head-looking-down.png`, `before-well-o3-o5-foot-looking-up.png`,
`before-well-o{3-o5,7-bridge}-head-looking-down-model-hidden.png`, `before-fp-bridge-stairs-looking-down-lip-over-the-well.png`
(runs `2026-11-07_15-53-48-qa_third`, `2026-11-07_16-14-12-qa_third`: the new `well-*` spots' vertical rays found island-model
faces across the shafts at ship y 11.2, 14.4 and 16.91 / 17.01); after `after-well-*.png`, `after-fp-bridge-stairs-looking-down.png`
(run `2026-11-07_16-39-41-qa_third`: no face in any shaft, both directions; each view identical to its model-hidden twin).
**Cause**: albatross.js builds the island as stacked closed boxes (O-3/O-4, O-5/O-6, O-7, the bridge, the bridge-deck lip),
and their tops and bottoms lie on the floors of the interior's levels (interiors/shipint.js); the interior leaves a hole
in its own deck for each inclined ladder, the model's faces closed it. The window bands (previous fix) were the same
kind of face.
**Action**: albatross.js: `open()` builds a box with chosen faces collapsed to degenerate triangles (still 12, so the hull
kit's colour jitter and grime draw the same random numbers for every part after it): the O-3/O-4 top, the O-5/O-6 and
O-7 tops and bottoms, the bridge's bottom, the whole lip, the two window bands' tops and bottoms. `islandRoofs()`, called
last before the hull mesh is made, draws again only the parts seen from outside: each level's roof round the level above
(level planes), O-7's and the bridge's undersides where they overhang to port, and the lip as a rim round the bridge
(its sides 8.9-9.1, its fore / aft ends on the O-7 roof). Model geometry only; no dimension changed (no blueprint step).
Observation, not changed: the inclined ladders' stringers are stepped 0.25 m blocks per tread (interiors/shipgeo.js
`steps`), which read as a sawtooth of floating slabs from below or the side (`after-fp-flag-plot-prone-window-band.png`);
a real ladder has straight channel stringers. Cosmetic, left for a look pass.

## 2026-11-07 - The stray red line in the deck / island / hangar shots: the Huey's aim line, left on (fixed)
**Finding**: a thin pink-red line across many on-foot shots (deck, island rooms, hangar, the FDC door), drawn over
everything, the Marine's helmet 0.45 m from the camera included; the Marine had fired nothing (qa_third logs
`R.shots` 0, no live rounds at every spot): not a tracer. It slopes with perspective (2 px over 350), so a world line.
**Evidence**: `after-third-bridge-wing-port-near-plane.png` (the line at y 630, over the helmet), qa_third `lines-probe`
(run `2026-11-07_16-39-41-qa_third`): every visible line in the scenes drawn: one `THREE.Line` straight under the
scene, colour ff5a70, depthTest false, renderOrder 10, 2 points; all lines hidden, the red line is gone
(`probe-aimline-third-bridge-wing-port{,-lines-hidden}.png`).
**Cause**: main.js `aimLine` (the Huey's aim line from the helicopter to its 3D reticle 40 m out). Its visibility
statement `aimLine.visible = reticle.visible && !inCockpit;` sat at the end of a line after the comment cdc4ff0
(huey-sight, 2026-10-29) added in front of it, so it never ran: the line stayed visible wherever it was last drawn
(from the Huey on its spot to 40 m along its last aim), over everything, in every craft and on foot.
**Action**: main.js: the statement on its own line again. The same mistake elsewhere (a statement swallowed by a comment
added in front of it), found by a scan of game/js: kraken.js (below, fixed: placement), and four I did not touch (vehicle
sims / ground, bugsweep-2's): see "For bugsweep-2" below.

## 2026-11-07 - The KRAKEN's painted flight deck lay 8 m down inside her hull (fixed)
**Finding / Cause**: kraken.js `buildDeck`: `m.position.y = DECK + 0.01; m.name = 'flightdeck';` sat after the RENDERKIT
comment (bcc4169, 2026-10-27), so the textured deck mesh stood at y 0 (her waterline, inside the hull) and `parts.deck`
(`getObjectByName('flightdeck')`) was undefined. **Action**: the statement restored (placement only). Shot owed: the
fleet part of qa_tour_a.

## For bugsweep-2 (vehicle sims / ground; not changed here)
Statements swallowed by a comment added in front of them (same scan):
- `units/air/rotary/mv22fm.js` 133: `if (ctl.gear !== undefined) S.gearCmd = ctl.gear ? 1 : 0; S.gear = mv(S.gear, S.gearCmd,
  0.12); body.gearDown = S.gear > 0.9;` is inside the nacelle actuator's comment: the MV-22's gear never moves.
- `units/air/c130fm.js` 452 and `units/air/sr71fm.js` 379: `A.slip[i] = bmax > 0 ? A.slip[i] + vlong * h : 0;` inside the
  anti-skid comment: the brake slip integrator never accumulates (the next line reads it).
- `main.js` 1631: `GR.addSurface((x, z) => worldSolid.surface(x, z));` inside a comment since fff4b84 (2026-10-24): roads and
  dirt tracks are not reported as surfaces to the ground model.

## 2026-11-06 - Island part: the third-person camera in the island rooms and the hangar stood outside the ship (fixed)
**Finding**: V (third person) in any island room put the camera outside the ship: the player saw the island's outer
wall (the "44"), the sea and the flight deck instead of the room, the Marine not even in the frame (FDC, ready room,
flag plot, bridge). With that fixed, the same views put the camera on the island's top deck (FDC, ready room, flag
plot, O-7 catwalk: camera at ship-frame y 21.6, the top deck 21.33 + 0.3), on the Pri-Fly roof (bridge, Pri-Fly: y
24.1) or, from the hangar deck, on the flight deck (y 8.3), looking at a deck from deck level. The other 35 island views
(every room first person, the ladders, the trunk, the doors, the wings, the top deck, Pri-Fly) are clean: the figures
stand on the floors, the furniture meets the walls, nothing in front of the eye (FRONT CHECK clean at all of them, the
nearest things the plot table at 0.37 m and the wing bulkheads at 0.25-0.32 m, where the spots put the eye against them
on purpose; `prifly-to-the-groove` stands at the Boss's elbow, 0.76 m, also on purpose and now exempt).
**Evidence**: before `docs/ngc1980/evidence/qa-sweep/before-island-in-{fdc-board,ready-room,flag-plot,bridge,
prifly-status-board,catwalk-o7}-third.png` (runs `2026-11-06_09-09-47-qa_tour_a`, `2026-11-06_10-44-56-qa_tour_a`);
after the first fix only (camera on the top deck / the flight deck): run `2026-11-06_10-58-40-qa_island_third`; after
both fixes: the new regression scene `tools/scenes/qa_third.mjs`
(CAMERA CHECK: the rendering camera in the ship frame against the Marine's feet and the interior wall boxes), run
`2026-11-06_16-42-49-qa_third` 29/30: camera over the feet / behind them FDC 2.22 / 0.69 m, ready room 2.10 / 0.85,
flag plot 2.15 / 0.71, bridge 2.33 / 2.66, Pri-Fly 2.04 / 0.45, O-7 catwalk 2.26 / 1.91, top deck 2.64 / 2.62, hangar
2.25 / 2.66, by the island on the deck 2.10 / 0.85 (it stopped at the island's outer wall; it used to go inside it), in
no wall box; the one FAIL is the scene's own threshold (hangar looking down: 3.01 m over the deck, 0.19 m under the 7.45
deckhead; now 3.15). Evidence `after-island-in-{fdc-board,ready-room,flag-plot,bridge,catwalk-o7}-third.png`,
`before-/after-hangar-mid-third.png`, `after-deck-back-to-the-island-third.png`, the half-fixed state
`mid-island-in-ready-room-third-camera-on-the-top-deck.png`.
**Cause**: two, both in ground.js. (1) `GR.clearView`, which the on-foot and chase cameras call to pull the camera in
front of whatever is between it and the head, tested only the floors / decks (`GR.floor`) and the crafts' footprints;
the island's rooms and the hangar's walls are ship-frame boxes (`carrier.interior.boxes()`, the ones `GR.collide` walks
the Marine against) that it never looked at. (2) After clearView every camera clamps itself above the surface under it
with `GR.floor(cam.x, cam.z, cam.y, 50)` (marine.js 588, foot.js 378, vehicle.js 164, wheeledcraft.js 491): a 50 m
"step". `GR.floor` asks the carrier's interior for the highest deck at or under y + step (`deckH(x, z, y + step)` ->
shipint `floorAt`), which inside the island is the top deck or the Pri-Fly roof, and in the hangar (whose zone ends at
the deckhead, y 7.55) the flight deck: the camera was lifted onto it. A camera placement bug, not a sim change.
**Action**: fixed in ground.js (a2569d2 + 91715ad). (1) (previous session, kept) `GR.clearView` takes the carrier within 70 m of the eye,
converts each sample on the eye-to-camera line into her frame (`PF.toShip`) and stops at the first interior box (0.15 m
margin, the same pull-in as before). (2) `GR.floor`: a step over 2 m is no step up (the cameras ask with 50, the
spawns with 1e5 from y 1e4); when the point itself is inside the carrier's interior zones (shipint `zoneOf` at the
point's own height) such a query answers the floor under the point (step 0.2), not the top deck. Walking queries
(footsim / marinesim / boxcar steps up to 1.25 m) never reach the branch; the spawns' answer is unchanged (nothing is
above y 1e4). marine.js and foot.js (Sol's) are untouched: they keep calling the same two functions.

## 2026-11-06 - Third person on foot: the 0.5 m near plane cut the Marine's helmet open against a bulkhead (fixed, verified 2026-11-07)
**Finding**: with the camera kept inside the island (entry above), V with a bulkhead within ~0.5 m behind the Marine
(Pri-Fly at the status board, the port bridge wing with his back to the bridge, the stairwell up to the bridge:
`third-bridge-stairwell-marine-out-of-frame.png`) stands
the camera 0.3-0.6 m from his head: the near plane sliced the helmet, the player saw the inside of the helmet shell and
the eyes from behind (Pri-Fly), a thin green arc of the helmet rim across the flight deck (bridge wing), or no Marine at
all (the stairwell).
**Evidence**: before `docs/ngc1980/evidence/qa-sweep/before-third-{prifly-status-board,bridge-wing-port}-near-plane.png` (run
`2026-11-06_16-42-49-qa_third` 09 / 10: camera 0.45 m behind the eye point, `zCam.near` 0.5); no after shot yet.
**Cause**: main.js picks the near plane per view: 0.05 in every first-person view (cockpits, on foot), 0.5 otherwise;
the on-foot third-person view took 0.5, sized for a chase camera 7-30 m behind a vehicle, not for one GR.clearView may
pull to 0.31 m (its minimum, 12 % of the 2.6 m line).
**Action** (in `proposed-unverified-fixes.patch`, not applied): main.js: on foot the near plane is 0.05 in third person too (the same as first person at the same far
plane, so no new depth-precision cost). The vehicle chase cameras keep 0.5.

**Verified (2026-11-07)**: `proposed-unverified-fixes.patch` applied; qa_third run `2026-11-07_15-53-48-qa_third`: the
Pri-Fly status board (camera 0.45 m behind the eye point) and the port bridge wing show the Marine's helmet whole, from
behind, no inside of the shell (`after-third-{prifly-status-board,bridge-wing-port}-near-plane.png`). The vehicle chase
cameras keep 0.5 (the hangar jeep chase in the same run is unchanged).

## 2026-11-06 - Hangar: Y offered the jeep parked on the flight deck 3.75 m overhead (fixed, verified 2026-11-07)
**Finding**: standing on the hangar deck by lift 1 (ship frame 9, 4.25, -17) the HUD said "Y: GET IN THE M151A2 MUTT (M60
GUNNER (PEDESTAL))": the deck M151 on DECK PARK 1 (9.2, -19) stands on the flight deck right overhead. Y would have put
the Marine into it through the deck; likewise a chair upstairs from the room below.
**Evidence**: `before-hangar-lift1-third-get-in-through-the-deck.png` (run `2026-11-06_16-42-49-qa_third` 15 `third-hangar-lift1`, the hint at the bottom); qa_third now checks the
door in reach at every spot (`Y does not reach a craft on another deck`).
**Cause**: `craft.js` `nearestDoor` measures the reach as `hypot(dx, 0.6 * dy, dz)`: 3.55 m of height counted 2.1 m,
under the 2.6 m reach.
**Action** (in `proposed-unverified-fixes.patch`, not applied): craft.js: a door more than 1.6 m above or below the reach point (the man's waist) is not in reach. Every
seat door in the game is within about a metre of a man standing on its own level (the SR-71's sill 0.95 m, the
Tomcat's ladder 0.1 m, a tank's hatch rail 0.25 m), so no real door is lost. The craft registry's seat-entry test, not a
vehicle sim.

**Verified (2026-11-07)**: run `2026-11-07_15-53-48-qa_third` `third-hangar-lift1`: no door in reach, no "Y: GET IN" hint
(`after-hangar-lift1-third-no-get-in-through-the-deck.png`); the deck jeep is still entered from the deck (qa_third
`hangar-jeep`: the M151 driven down lift 1, chase camera 7.2 m, under the 7.45 deckhead).

## 2026-11-06 - Flag plot and Pri-Fly: the island model's window-band boxes laid a dark plane across the rooms (fixed, verified 2026-11-07)
**Finding**: in third person at the forward end of the flag plot (O-7) a dark blue band covered the middle of the frame,
the Marine and the room behind it. A ray from the camera found the face: `albatross-hull` at world y 16.32, 0.24 m under
the camera, i.e. the top of the flag bridge's window band in the ISLAND MODEL (albatross.js `kit.box(4.95, 0.75, 13.25,
GLASS, ...)`: a solid dark-glass box from 1.18 to 1.93 m over the flag plot's floor, as long and wide as the room). A
standing eye (1.6 m) is inside that slab and sees neither face (both cull), so the first-person tour never showed it;
a camera above 1.93 m (third person, the stairs up to the bridge) sees its top, one below 1.18 m (crouched, prone) its
underside: a glass ceiling at shoulder height over the whole room. Pri-Fly has the same box (0.8-2.2 m: prone).
**Evidence**: `tools/runs/2026-11-06_17-03-12-door_probe` 06 + its ray table (centre / low rays: `albatross-hull` at
0.53-1.2 m, y 16.32), qa_third 06 of run `2026-11-06_16-42-49`: `before-flag-plot-fwd-third-window-band{,-near05}.png`. The first-person
crouched / prone / stairs spots were added to qa_third (`fp-*`) but not run yet.
**Cause**: the interior (interiors/shipint.js) puts its own window gaps exactly where the model's glass band is (1.2-1.9
m, Pri-Fly 0.8-2.2 m) and relies on the model's glass being seen from inside only through those gaps; the model draws
it as a closed box whose top and bottom faces run straight through the rooms.
**Action** (in `proposed-unverified-fixes.patch`, not applied): albatross.js builds the two bands as boxes with their top
and bottom triangles collapsed (the four sides drawn; still 12 triangles, so the hull kit's colour jitter and plate
grime draw the same random numbers for every part built after them). From outside only the 2.5 / 5 cm rim on top of
the band goes.

**Verified (2026-11-07)**: run `2026-11-07_15-53-48-qa_third` `third-flag-plot-fwd` (the room, the plot table, the
Marine; nearest island-model face 3.68 m, was 0.24) and run `2026-11-07_16-14-12-qa_third` first person crouched (eye 1.12
m) and prone (0.36 m) in the flag plot and prone in Pri-Fly: no glass plane, the band reads as the window sill
(`after-flag-plot-fwd-third-window-band.png`, `after-fp-flag-plot-{crouch,prone}-window-band.png`). The scene's crouch /
prone spots had never crouched (`marine.press('stance:...')` queues actions only; stance goes through
`marine.input({ stance })`): fixed in qa_third, with an expect on the stance. The patch's `band()` is now the general
`open()` of the next entry.

## 2026-11-06 - The island's port door: black from the deck (the tour's timing), a dark slab from inside, slits round the shut door (fixed, verified 2026-11-07)
**Finding**: (1) from the deck the open port door and the shut one both showed a black rectangle (tour shots
`in-island-door-outside`, `island-door-shut-*`). A probe with the door set at once (`__DOORS.set`) shows the FDC through
the open door and the dark leaf when shut: the tour had opened / shut it with `DOORS.open / close`, 0.9 s of dogs and a
1.8 s swing in game time, which at SwiftShader's 1 fps (game time capped at 0.1 s a frame) had not started when the
shot was taken. Not a game defect; the tour now sets the doors at once. (2) Real: from inside the FDC the open door
showed a dark slab, not the flight deck: the island MODEL paints three doors on its port face as 8 cm DARK boxes
(albatross.js) and the middle one stands in the real door's opening; inside the island the doorway punch is off, the
model's outer face culls from behind, but the painted box's inner face does not. (3) A shut door showed a sliver of the
room past its edge: the watertight leaf is 0.98 of the opening (furniture.js leafGeo 'wt').
**Evidence**: `tools/runs/2026-11-06_17-03-12-door_probe` 01 (open, from the deck), 03 (interior only), 04 (shut: the
blue sliver at its right edge), 05 (open, from inside: the slab); Copies: `probe-island-door-open-from-the-deck.png`, `before-island-door-shut-leaf-sliver.png`,
`before-island-door-open-from-inside-painted-slab.png`.
**Action** (in `proposed-unverified-fixes.patch`, not applied): albatross.js paints only the two dummy doors (z -6.8, 4.8), the middle one shrunk to nothing (the kit's rng again), it is the real door (shipint
`door('port')`, drawn by interiors.js); furniture.js: the 'wt' leaf plate is the full width of its opening.

**Verified (2026-11-07)**: (2) holds: run `2026-11-07_16-14-12-qa_third` `fp-port-door-open-from-inside`: the flight deck
through the open door, no slab (`after-island-door-open-from-inside-no-painted-slab.png`). (3) did NOT hold on its own:
with the 'wt' plate at full width, a shut door seen from inside still had bright slits of sky and deck down both sides,
running above the door too (`before-island-door-shut-from-inside-wall-slits.png`, zoomed). Two more causes: (a)
interiors/shipgeo.js insets every bulkhead the model's skin covers outside (`noDrawOut`) by 3 cm on all four sides, along
its length too, so wherever two pieces meet end to end (the wall either side of a doorway and the piece over the door)
a 6 cm slit opened, and from inside the island the model's skin is culled: the outside showed through; (b) the leaf was
0.85 in a 0.90 opening (Pri-Fly's 5 cm narrower and lower than its opening). Fixed: shipgeo.js insets those bulkheads
through their thickness only; shipint.js: the port door's leaf (and its facade punch) and the Pri-Fly leaf are as wide /
tall as their openings. Run `2026-11-07_16-39-41-qa_third` `fp-port-door-shut-from-inside`: the leaf meets the wall,
no slit (`after-island-door-shut-from-inside-no-slits.png`), open from the deck and from inside unchanged.

## 2026-11-06 - Tomcat pilot and RIO figures: Sol's shared-person adoption applied (verification NOT done)
**Finding**: from the RIO seat the pilot was a box torso with a white sphere helmet (`tomcatcockpit.js` `pilotFig`);
from the pilot's seat the RIO was a box torso with a sphere helmet on a separately animated head group (`rioHead`:
down on the TID, a look out to either side, braced under g). The exterior crew in `tomcatmodel.js` had already moved
to the shared `crewGeometry('jetPilot', 'seated')` person when RENDERKIT figures are on, so the two did not match.
**Evidence**: tomcatcockpit.mjs `rio-over-the-left-shoulder` / `tomcat-pilot-rio-*` shots on the base; after: the
`tomcat` part of `tools/scenes/qa_tour_a.mjs` (`tomcat-pilot-rio-over-*-shoulder`, `tomcat-rio-pilot-close`,
`tomcat-ext-canopy-crew-*`) plus its crew probe (pelvis bottom vs the pan top, helmet top vs the canopy glass by an
upward ray, the head vs the headbox) - run folder to follow.
**Cause**: the cockpit module predates the shared figures.
**Action**: applied from Sol's unapplied patch (CHAT.md CDX-20261106-006,
`thrust-zarch-infantry-figure-quality/docs/ngc1980/evidence/infantry-figure-quality/proposed-tomcat-pilot-adoption.patch`)
on this branch, with these changes to make it fit: (1) the patch's target is `units/air/tomcatcockpit.js` (the
cockpit module; the orchestrator's brief said tomcatmodel.js, which already carries the exterior adoption); (2) the
seat datum is a named constant `FIG_PILOT = [0, 0.25, -5.36]` (Sol's proposal, the pan at y 0.33 = seat y0 0.05 +
cushion top 0.28) with `FIG_RIO = [0, 0.30, -4.11]` (the RIO seat sits 0.05 higher and 1.25 aft), both documented
against tomcatmodel.js's exterior datum (EYE - [0, 0.84, -0.06] - COCKPIT_OFFSET = 0.20, -5.39 / 0.25, -4.16: 5 cm
lower, 3-5 cm aft); the pan contact is measured by the probe, not assumed; (3) the RIO follow-up Sol flagged: with
figures on, the RIO body is the same shared person, and his head-turn is kept by baking six head poses of him
(`headYaw` -0.9 / -0.45 / 0 / 0.45 / 0.9 and `look: 'down'`, which crewfig/humanfig honour) and showing in `update()`
the one nearest the angle the old `rioHead` pivot would have had; the poses are built on the first frame in the RIO's
view (a seat change), not at start-up; the classic path (figures off) is untouched, including the animated sphere head;
(4) the back-seater's own legs (drawn to the cockpit group, not to `rioFig`) stay in both paths. Verification owed:
the tour's RIO-seat and exterior canopy-closed shots and the probe numbers; the `crewfig.js` person itself stays Sol's.

**Verified (2026-11-10)**: run `2026-11-10_18-59-31-qa_tour_a` (`QA_PART=tomcat`), 37 shots, every one looked at. From
the front seat the RIO is the shared seated person, helmet and mask, harness, sitting back in his seat over the
shoulder either side (09 / 10, `tomcat-pilot-rio-over-{left,right}-shoulder.png`); from the back seat the pilot's white
helmet with its stripes sits over the headbox ahead (11, 15, 16, `tomcat-rio-pilot-close.png`), the RIO's own legs on
the pan (17), the panel, consoles and both sides clean (12-14). Outside, both crew sit in the cockpit with their helmets
under the canopy arches, nothing through the sills (25 / 26, `tomcat-ext-canopy-crew-{close,side}.png`); front / rear
quarter, nose and main gear, from the deck ahead, the stores: the jet on its wheels on the cat (clearance probe: tyre
-0.19 m on the cat, the hook shoe -0.07 m trapped; both within 0.2). FRONT CHECK clean in both seats; "the pilot person's
helmet is not inside the headbox" PASS. Crew probe (cockpit frame): pilot origin y 0.25, pelvis bottom 0.22 against the pan
top 0.33 (`onPan` -0.11), helmet top 1.22, the canopy glass 0.26 m above it; RIO 0.30 / 0.27 / 0.38 (-0.11), helmet top
1.27, glass 0.31 m above; six RIO head variants. The 11 cm of pelvis below the cushion's top is not seen from either seat
or outside (the sills and seat hide it); left as is, noted for Sol below. The run's one FAIL is the tour's: the climb-out
step (`Y` at the ladder) waits 10 s of wall clock for `craft === 'foot'` after the trap; the jet was not stopped (HUD IAS
8 -> 19 kt, THR 0) and `canExit` says STOP FIRST, so 36 / 37 are still the cockpit (not chased: jet sim). Tour
artefacts, not game defects: `tomcat-ext-side` (21) and `tomcat-trapped-side` (34) put the camera inside the deck crane /
a parked jet 16 m to starboard; after `__hy = null` the cockpit kept the last held head turn, so `tomcat-approach-cockpit`
and `tomcat-trapped-cockpit` (29, 32) look back at the RIO. One question for a look pass (tomcatmodel.js, not this
branch): `tomcat-rio-behind` (18) shows past the spine a dark blue area with two missiles seen from above between the
nacelles, the same in the 2026-11-07 run; whether that is the tunnel through a missing upper skin or the deck between
the fins was not settled (`question-tomcat-rio-behind.png`).

## 2026-11-06 - Deck part: 67 views, no placement defect; the tour's own two misses fixed
**Finding**: the flight deck from 31 scripted cameras (bow, stern, wires, cat 1, island street / base / high, ladders,
mast, funnel, catwalk, vehicle park, LSO platform, fantail, overhead, crew at work, lift 1, JBD, edge nets, all with a
close-up), the Huey on its spot (front quarter, side, rear, skids side and front-low, tail rotor, rotor head, cargo
door), and 19 first / third person spots (the Huey's seat, out of the Huey, bow street, island street, aft lane, cat
lane, starboard edge, fantail, under the island, by the parked Tomcat and Hornet, looking down at the feet, over the
deck edge): the Huey's skids and chocks sit on the deck, the door gunner sits in the doorway with his legs over the
sill, the LSO team and the deck crew stand on the deck (feet on it, nothing through the island, the tractor or the
trucks), the ladders meet the catwalks, the parked Hornet (lift 1) and Tomcat (aft lift, wings over-swept) stand on
their wheels with chocks. FRONT CHECK clean at every spot (the walkers pass at 1.2-1.6 m at the starboard edge and the
island street, never within 0.8 m).
**Evidence**: `tools/runs/2026-11-06_07-58-25-qa_tour_a/` 01-67 (reviewed one by one at 1280x720); the run's 12/13
expects: the one failure and the one "page error" are the tour's own (below).
**Cause / Action** (tour fixes, commit to follow): (1) the clearance probe on `__G.cockpit.group.parent` searched the
whole scene and found a hangar airframe's `landingLight` lens 2 m under the hangar deck (gap -2.03): the probe now
takes the `huey` group nearest `H.pos` (`__Q.find`). (2) `pool.first('m151')` is the home island's motor-pool jeep (a
parked instance, `V.model === null`, drawn by world/parked.js): the deck vehicles are now the pooled ones standing on
the carrier (`war.shipAt`), and the probe runs when they are driven (qa_tour_b wheeled part). (3) the parked aircraft
cameras were aimed at guessed spots (the Hornets no longer park on the bow): now aimed from the instanced meshes'
own positions (`parked-hornets` / `parked-tomcats` instanceMatrix). (4) "Game source changed during this run" is the
harness fingerprint tripping on my tomcatcockpit.js edit mid-run, not a game error. The island-base close camera sat
inside the deck tractor; moved. Suggestion only (not a defect): the helicopter HUD's FUEL box covers the lower-left
gauges of the Huey panel in the cockpit view (ui layout, rk-ui territory).
