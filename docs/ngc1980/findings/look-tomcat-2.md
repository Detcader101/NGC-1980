# look-tomcat-2: the F-14A follow-up (branch ngc/look-tomcat-2, off ngc/shader-library f17edbd)

The first pass (findings/look-tomcat.md) built the airframe to the NASA three-views and the pilot's panel to NATOPS
fig. 1-3. This pass works its follow-up list: the "glitchy" report reproduced in play, the RIO's cockpit traced from
NATOPS fig. 1-4, RenderKit levels and merging for the budget, the Hornet's blob shadow. Process as before: the
milsim-blueprint skill (trace, place, check with pictures). Before pictures: `tools/runs/2026-11-02_18-04-43-tomcatlook/`
(the base head f17edbd, scene tomcatlook.mjs stopped after the climb-out: the 1200 / 3000 m legs take an hour at the
headless frame rate) and `tools/runs/2026-11-02_18-21-03-looktomcat2/` (the preview page, the first RIO panel cut).

## 2026-11-02 - The glitch report, reproduced before anything was changed

Every view the player reaches, on the base head, with RenderKit on: the deck orbit at 14 / 26 / 22 / 30 / 80 m, the
gear, the pilot's seat and panel, the RIO's seat, the cat stroke, the climb-out (game); the wings at 20 / 35 / 50 / 68 /
75 deg from above, front-left and below, gear / flaps / hook, the vanes at M 1.5, the burner (preview page).

| # | Finding | Evidence | Cause | Action |
|---|---|---|---|---|
| G6 | **From the RIO's seat the view ahead is a blank dark slab**: the pilot's seat back and headbox wall off everything forward, the pilot's helmet is not even visible, and the slab is textureless, so it reads as a hole in the model | `evidence/look-tomcat-2/before-rio-seat-headbox-wall.png` (before run `10-cockpit-rio.png`) | `tomcatcockpit.js seat()`: the headbox was 1.15-1.45 m above the floor, 25 cm ABOVE the pilot's helmet (eye 1.04, helmet top ~1.2), the seat back 0.25-1.25 m; the RIO's eye (1.08) was only 4 cm above the pilot's, so he looked into the back of the seat | headbox lowered to 0.83-1.03 m (its top at the pilot's eye level, 1.04: the GRU-7A's headrest is at ear height) with the face curtain on it at 1.05, the seat back 0.25-1.01 and the rails cut to it, the RIO's design eye raised to 1.22 m (TEYE_L; the back seat sits higher than the front). Measured on the preview page (`scenes/rioprobe.mjs`): the seat's top now at the helmet's centre (was at its top), so the RIO sees the upper half of the pilot's helmet over the headbox, the windscreen bow and the horizon past it. After: `evidence/look-tomcat-2/after-rio-view-ahead-helmet-over-headbox.png`, `rio-seat-before-after.png` |
| G7 | The RIO's panel was a flat grey slab with a made-up layout (DDD top centre, a column of three dials left, the RWR scope right) | before `10-cockpit-rio.png` | never traced | traced from fig. 1-4 (section 2) |
| G8 | Deck orbit views at 26 / 22 m put the camera inside the island (scene cameras, `tomcatlook.mjs` 02 / 03): not a model fault, the cat is 20 m from the island on the 0.43-scale deck | before run `02`, `03` | scene | none (recorded so nobody chases it) |
| G9 | A thin pink line through the jet on the deck in every `?debug` view (nose to tail along the cat lane) | before run `04`, `05`, `06` | the debug overlay's catapult lane line (the scenes run with `?debug`); not drawn without it | none |
| G10 | Off the cat with the stick held back the right engine compressor-stalls at 23 units AoA | before run `12-climb-out.png` (166 kt, AoA 23u, "R STALL") | the TF30's modelled inlet-stall limit (tomcatfm.js): the scene's scripted pull, not a bug; a real F-14A pilot keeps it under 15 units off the cat | none (the HUD and the voice say what to do) |
| - | Wing sweep 20 -> 75 from above, front and below: the panels swing inside the glove, no z-fighting, no root sliding (the first pass's G2 fix holds); the far 200 m views clean; gear / flaps / hook / doors / vanes / burner as drawn | `looktomcat2 01-18` | - | none |
| - | Shadows and dissolve: no blob square on the deck (G1 fixed in the first pass), the real sun shadow only; no screen-door on the jet at 14-80 m | before run `01`, `04`, `05` | - | none |

What "glitchy" most likely was, with the first pass's five fixes already in: the RIO seat (G6: the only view that is
plainly broken), and before that the blob square (G1) and the wing roots (G2).

## 2026-11-02 - RIO cockpit traced from NATOPS fig. 1-4

Source: NAVAIR 01-F14A-1 (1 June 1972) fig. 1-4 "NFO instrument panel and consoles" (public domain; the 1977-80
01-F14AAA-1 editions are not in public scans; the 1972 arrangement matches the 1980 airframe where it was
cross-checked). The page's left illustration (the near straight-on main panel) was cropped at 2x (`tools/crop.mjs`,
new: crops / magnifies with headless Chrome) into the trace image `evidence/look-tomcat-2/natops-fig1-4-rio-panel-trace-2x.png`;
the items were traced into `tools/blueprint/f14a/panel-rio.json` (the same shape as the pilot's `panel-pilot.json`)
and built from that table in `tomcatcockpit.js` (RIO_TRACE).

Scale: the RIO's airspeed / Mach indicator (14) and altimeter (13) are 3ATI instruments (3.125 in = 79.4 mm bezel) =
160 trace px -> **2016 px/m**. Checks: the TID (19) measures 470 px = 0.233 m = 9.2 in (the AWG-9's 9-inch TID tube);
the standby attitude indicator (16) 125 px = 2.4 in, the same 0.76 of a 3ATI the pilot's standby (43) measures in
fig. 1-3. Origin: the TID's centre = panel (0, 0), x right, y up.

| NATOPS item | Legend | centre x, y (m) | size (m) | built as |
|---|---|---|---|---|
| 17 | Detail data display panel (DDD) | 0.00, +0.320 | 0.486 x 0.188 (window 0.082 x 0.079) | hooded panel above the main face, the scope window a live CRT (B-scope), 10 knobs, 5 switches and the slide at their traced spots, the AWG-9 mode lights along the top (STT / TWS / RWS / PD / PULSE / ACM) |
| 16 | Standby attitude indicator | -0.324, +0.176 | d 0.062 | live gauge (the pilot's standby ADI drawing) |
| 15 | UHF remote indicator | -0.246, +0.163 | 0.079 x 0.037 | readout (243.00) |
| 14 | Airspeed Mach indicator | -0.365, +0.089 | d 0.079 | live gauge |
| 13 | Servopneumatic altimeter | -0.260, +0.089 | d 0.079 | live gauge (counter-pointer) |
| 23 | Clock | +0.258, +0.174 | d 0.062 | live |
| 22 | Fuel quantity totalizer | +0.320, +0.174 | 0.050 x 0.047 | drum readout (lb) |
| 24 | Threat advisory lights | +0.201, +0.129 | 0.035 x 0.082 | six captions (LAUNCH, SAM, AAA, AI, CW, MSL); LAUNCH is the RWR launch lamp |
| 26 | BDHI | +0.275, +0.097 | d 0.082 | live (the pilot's BDHI drawing) |
| 25 | Canopy jettison handle | +0.399, +0.126 | 0.025 x 0.109 | yellow / black striped T-handle (placard, not simulated) |
| 18 | Navigation control and data readout | 0.00, +0.161 | 0.298 x 0.045 | six readout windows (HDG, TCN, GS, TRK range, LAT, LNG) and two knobs |
| 19 | Tactical information display (TID) | 0.00, 0.00 | d 0.233, bezel 0.310 x 0.352 | the live TID (as before), now at the drawn size in its square bezel |
| 20 | Tactical information control panel | 0.00, -0.146 | 0.159 x 0.060 | six switches; the RANGE down / NEXT TRACK / RANGE up buttons live here |
| 21 | Hand control unit | 0.00, -0.255 | 0.149 x 0.099 | the pedestal between the knees (g frame (0, 0.36, -4.42)), the RIO's right hand on it |
| 12 | System test - system power panel (left knee) | -0.231, -0.069 | 0.119 x 0.184 | placarded panel, a selector, three switches, the guarded switch |
| 27 | Caution-advisory panel (right knee) | +0.228, -0.104 | 0.074 x 0.114 | the pilot's caution canvas repeated (the same 28 captions light in both seats), MASTER CAUTION and its reset on top |
| 11 | Armament panel (left vertical console) | -0.365, -0.117 | 0.129 x 0.278 | PH / SP / SW lights and select, STT lock, LAUNCH, mode switches, the jettison cap |
| 28 | Multiple display indicator (right vertical console) | +0.374, -0.117 | 0.159 x 0.278, scope d 0.134 | the ALR-45 azimuth scope repeated (the "ECM DISPLAY" of the figure) |
| 1-10 | Left side console | - | 0.20 x 0.60 console | the key diagram's panels in its arrangement: 10 eject command (the MCO / RIO selector lives here), 9 radar IR/TV, 8 computer address, 7 liquid cooling, 6 TACAN, 5 integrated control, 4 ICS, 3 comm/nav command, 2 oxygen, 1 G valve |
| 29-42 | Right side console | - | 0.20 x 0.60 console | 30 ECM display control, 29 DDI, 32 ECM control, 31 data link / interior light, 33 DECM, 35 IFF transponder, 34 defog lever (on the edge), 36 chaff / flare (look-sams's counters moved here), 38 ALE-29A programmer, 37 AA1, 39 IFF antenna test, 40 radar beacon, 41 KY-28, 42 electrical power test |

Geometry: the main face is one traced outline (left and right instrument panels under the coaming lip, the TID bezel
running down between the knee panels) with the dials cut out and the dark cases behind, tilted 0.30 rad, its TID
centre at airframe (0, 0.58, -4.78): 0.56 m ahead and 0.50 m below the RIO's eye (a 42 deg look down to the TID, the
DDD 20 deg down, straight ahead at the seat's resting pitch). The DDD panel is hooded above it, the knee panels hang
under it, the vertical consoles are angled in 0.35 rad at its sides. Readability: the TID's 560 px canvas spans 0.233 m
(2400 px/m), the DDD window 3000 px/m, the readouts 2400 px/m: the digits read at the seat.

Side consoles: the photographs in the figure are too oblique to measure, so the panel splits follow the numbered key
diagram (fractions of the console length, `panel-rio.json "consoles"`), with the NATOPS legends as the placards.
INFERRED: the widths of the two console columns (half each), the knob counts.

Not simulated (placards and switches that move nothing): the DDD's radar knobs, the TID control switches, the system
test panel, the canopy jettison handle, the console panels other than the eject command selector and the chaff / flare
counters. Everything that was interactive stays interactive on its drawn panel (hit ids unchanged: `rio:wpn`, `rio:stt`,
`rio:launch`, `rio:next`, `rio:rng+`, `rio:rng-`, `mc`, `eject`, `rio:cmd`).

## 2026-11-02 - Budget: RenderKit levels and merging (PERF-BUDGETS.md recipe)

**Before** (first pass): the model switched its own geometry (`setLod`, 70 / 260 m) on the same meshes, every small
part a draw of its own (154 meshes at LOD 0, 129 at LOD 2, 24,650 triangles at LOD 2: the airfoil slabs were never
thinned); no `renderkit/lod.js`, no `mergeUnit`; `perfbudget.mjs` judged it at LOD 0 only (`enforce: E0`).

**After** (`tomcatmodel.js`, `tomcatplay.js`, `airwar.js`):
- `createLOD(g, [{ skinLOD0, far: 150 }, { skinLOD1, far: 700 }, { skinLOD2 }])`: the lofted skins (fuselage, both
  nacelles) at full resolution to 150 m, thinned to 700 m; past 700 m the whole airframe is the far level: the coarse
  lofts, gloves, deck, beaver tail, stabilators and ventrals baked into one grey draw, the fins and the canopy one
  dark draw, and the two wings on their pivots (they follow the sweep in `animate`, so the hand-over band never shows
  a 20 deg wing under a swept one). Every other part dissolves out by 700 m (`detail(o, 700)`, one range: few shader
  variants). `setLod()` is a no-op kept for callers.
- `mergeUnit(model.group, [model, cockpit, crewMeshes], { name: 'tomcat' })` in `tomcatplay.js` and
  `mergeUnit(model.group, [model])` for the AI escorts in `airwar.js`: static parts one draw per material per rigid
  frame. Movers named so the watchdog never has to unmerge them: `vanePivot`, `noseSteer`, `noseOleo`, `mainOleo`,
  `burner` (+ `userData.noMerge`: the flame cones scale every frame), the nozzle `petals` (`noMerge`: their vertices
  move), the `lights` group (`noMerge`: strobes and beacons blink), the `launchBar` (`noMerge`: shown on the cat only).
  The cockpit interior is invisible at merge time (only drawn seated), so it is never merged and never drawn outside.
- `perfbudget.mjs`: `tomcat: enforce: ALL`.

Level costs (preview page, `looktomcat2.mjs levels`; the game's merge then folds the near levels' draws): see the
table in the test section.

## 2026-11-02 - Hornet blob shadow (jetplay.js)

**Finding:** the same G1 as the Tomcat's (findings/look-tomcat.md): with RenderKit `light` on, the sun draws the
Hornet's real shadow and the flat 11.4 x 17 m `MeshBasicMaterial` blob only added a dark rectangle under it on the
deck (findings/perf-render.md listed it). **Action:** the blob is drawn only without RenderKit's sun shadows
(`blob = !RK.on('light')`, as `tomcatplay.js` does), and as a blob it now follows the attitude: a silhouette projected
from above narrows with bank (the body x axis's horizontal component) and shortens with pitch (the forward axis's),
instead of a flat plate that kept its size in a 90 deg bank. The real cast shadow with RenderKit on needs nothing: the
jet's meshes cast into the sun's cascades already. Evidence: `catshot.mjs hornet-chase-on-the-cat` (RenderKit on: no
rectangle; the before is perf-render's).

## Not done / OPEN

- **Pilot side consoles per fig. 1-3 items 1-10 / 51-62** (task item 3): not started (the RIO cockpit and the levels
  took the session). The consoles keep the first pass's drawn layout (throttles with the finger lifts, sweep switch,
  flap handle, FUEL DUMP, AFCS; L / R GEN, ENG CRANK, lights, canopy, parking brake). A key-diagram layout like the
  RIO's (`panel-rio.json "consoles"`) is the recipe: trace fig. 1-3's left / right console key, keep the hit ids.
- The RIO's radar knobs, TID control switches and the system test panel move nothing (placards).
- The 1977-80 NATOPS editions (01-F14AAA-1) for the RIO panel's fleet differences (the ALE-39 fit replaced the
  ALE-29A programmer of the 1972 figure; the chaff / flare panel here keeps the 1972 position with the 1980 counters).

## Level costs (preview page, `looktomcat2.mjs levels`, run 2026-11-02_18-31-46)

| level | meshes | triangles | note |
|---|---|---|---|
| skinLOD0 (to 150 m) | 3 | 30,072 | fuselage + two nacelle lofts at full resolution |
| skinLOD1 (150-700 m) | 3 | 5,926 | the same lofts thinned |
| skinLOD2 far (past 700 m) | 4 | **3,930** | grey body (lofts, gloves, deck, beaver tail, stabilators, ventrals), dark fins + canopy, two wings on the pivots |
| whole model (every part, all levels, unmerged) | 667 | 130,786 | the game merges the static parts (mergeUnit) and dissolves everything but the far level by 700 m |

(The first pass's numbers: LOD 0 53,814 / 154 meshes, LOD 2 24,650 / 129 meshes, nothing under 24 k far away.)

## Tests (2026-11-02, headless SwiftShader, load average 17-20; the game at 0-3 fps)

| Test | Result | Run |
|---|---|---|
| `node tools/check.mjs syntax` | 792/792 pass | - |
| `node tools/check.mjs types` | 545 errors (baseline 553: 8 fewer; the baseline file not touched) | - |
| tomcatbench (node) | 31 pass / 1 fail: `jetfingerprint: Hornet bit-identical` fails identically on the base head f17edbd (not this branch) | - |
| tomcatsysbench (node) | 42 / 1: the same pre-existing fingerprint failure | - |
| jetbench (node) | 24 / 0 | - |
| catdeckbench (node) | 18 / 0 | - |
| looktomcat2.mjs (preview page: sweep 20-75, gear, vanes, burner, both cockpits + consoles, level costs) | PASS 1/1 (far level 3,930 tris in 4 meshes) | `tools/runs/2026-11-02_18-56-09-looktomcat2` |
| rioprobe.mjs (the RIO's view ahead) | PASS (seat top at the helmet's centre) | `tools/runs/2026-11-02_18-55-21-rioprobe` |
| tomcatpanels.mjs | PASS, 0 page errors | `tools/runs/2026-11-02_19-00-08-tomcatpanels` |
| catshot.mjs (game: Tomcat hands-off shot, Hornet shot, AI Tomcat shot with the merged models) | PASS 5/5 | `tools/runs/2026-11-02_18-35-35-catshot` |
| perfbudget.mjs (`tomcat: enforce ALL`) | PASS 1/1: tomcat lod0 8 draws / 5.3 k tris, 200 m 8 / 5.3 k, 800 m 12 / 9.3 k; hornet 11 / 3.7 k, 11 / 3.7 k, 21 / 6 k (its before, perf-render: Tomcat 152 draws / 49 k at LOD0). The 800 m row counting more than LOD0 says the probe's level switching does not match the model's bands exactly (it reads the whole model's draws at the moment of the switch): the preview-page table above is the per-level truth | `tools/runs/2026-11-02_19-01-21-perfbudget` |
| tomcatlook.mjs (base head, the before pictures) | stopped after `12-climb-out` (the 1200 / 3000 m legs run an hour at 1 fps) | `tools/runs/2026-11-02_18-04-43-tomcatlook` |

Not run in the session (time; each game scene is 10-20 minutes at the headless frame rate): smoke.json, tomcatdev.mjs,
tomcat.mjs, tomcatlook.mjs (after), tomcatcockpit.mjs, deckseq.mjs, jettrap.mjs, escorts.mjs, xrgameplay.mjs
(tomcat-pilot / tomcat-rio XR views), perflod.mjs, mergecheck over a Tomcat scene. **OPEN: rerun those before merging**;
the merge watchdog's `rec.check()` after a full flight (`SCENE=tomcat.mjs node snap.mjs scenes/mergecheck.mjs`) is the
one that can show a merged part I failed to name as a mover.

## 2026-11-02 evening - regression queue (coordinator's order), state at the 21:00 hibernation

| Scene | Result | Run |
|---|---|---|
| mergecheck over tomcat.mjs (the full flight: shot, sweep, hard turn, stall, RIO seat, trap, climb-out, oversweep, second jet, ejection) | **PASS 16/16**, `no merged part moved, hid or swapped material` (22 merged roots incl. tomcat, hornet, ch46, sr71, armour, wheeled; draws 2087 -> 1075 across them) | `tools/runs/2026-11-02_19-05-50-mergecheck-tomcat_mjs` (pictures: wings swept 64 deg in flight, the trap, the RIO seat in the game, oversweep on deck: copied to `evidence/look-tomcat-2/after-*.png`) |
| smoke.json | PASS 5/5 | `tools/runs/2026-11-02_19-34-52-smoke` |
| tomcatcockpit.mjs | **running at the hibernation** (started ~19:38): expect a timeout on resume = rerun, not a failure | `runs/reg-tomcatcockpit.log` |
| still owed, queued in this order | tomcatdev.mjs, deckseq.mjs, jettrap.mjs, escorts.mjs, xrgameplay.mjs (check tomcat-pilot / tomcat-rio pictures), perflod.mjs, then tomcat.mjs and tomcatlook.mjs (after) | logs `runs/reg-<scene>.log` |

## 2026-11-03 - closeout regression (resumed after the session restart; head 7726576 + the scene fixes below)

Box: SwiftShader, 1-2 fps in the game, two other agents' scenes running alongside (load average 17-24); one scene at a
time. Owed from the 2026-11-02 queue: tomcatcockpit, escorts (its 01:19 run died in the hibernate: `02-cat_shot.png` is a
zero-byte file), xrgameplay, perflod, tomcat, tomcatlook.

### tomcatcockpit.mjs: why it was 16/52 (and 30/40 after the 7726576 click fix), and the fix

Two faults, both in the scene (`tools/scenes/tomcatcockpit.mjs`, written in the first pass; nothing in the game):

1. **The click never operated a switch** (fixed in 7726576): `main.js` ignores a mousedown whose target is not the
   canvas; the scene dispatched it on `window`. The cold start cascaded from ENG CRANK R. With the fix the clicks work
   (run `tools/runs/2026-11-03_08-58-30-tomcatcockpit`, 30/40: every click that reached its switch passed).
2. **The hover waits on the throttle finger lifts, STAB AUG PITCH and the sweep handle timed out** (the same three
   targets in every run, deterministically, while ENG CRANK L/R, MASTER CAUTION, L GEN, FUEL DUMP and the sweep guard
   hovered at once). The scene's `__aim()` computed the head yaw / pitch from the eye at `(0, 1.04, -5.45)` - that is
   `TEYE_L[0]`, the **interior-frame** eye, used as airframe coordinates, so it was 0.66 m too high and 1.42 m too far
   forward (`TCAT.COCKPIT_OFFSET`). Controls ahead of the eye still landed in the frame; the controls over the left
   shoulder (the finger lifts at the lever bases, the AFCS panel, the sweep handle: 1.8 rad left, 0.8 rad down from the
   real eye) were aimed at 0.3 rad left and projected outside the frame, and `__at()` reported "off screen" for the
   whole wait. The ray through the off-screen cursor still hit the box, so the hint and the clicks worked (picture
   `05-hover-right-throttle.png` of the 08-58-30 run: the throttle's hint line, no hover marker in view); for STAB AUG
   PITCH the off-frame ray clipped the ROLL bat first (`08-hover-stab-aug-pitch.png`: "STAB AUG ROLL"), so that click
   flipped ROLL and the "pitch channel off" expectation failed too.
   Measured with the new probe `tools/scenes/tomcathover.mjs` (run `tools/runs/2026-11-03_09-42-56-tomcathover`,
   11/11): with the interior eye the right throttle projects at NDC (-0.82, -1.46), STAB AUG PITCH (-1.01, -1.36), the
   sweep handle aft (-1.18, -1.03), ENG CRANK R (0.49, -0.66), MASTER CAUTION (-0.11, 0.07); with the airframe eye
   (`C.TEYE[0]`) all five sit at the centre (thrR (0.05, -0.40)) and hover correctly. The head hold was NOT the cause:
   the camera used the aimed head exactly with the scene's timer too (`camHead` = `aim` in every row).
   Fix: `__aim()` takes `A.worldPoint(C.TEYE[0].toArray())`; the head is now set inside `T.cockpitCam` (where the camera
   is built) instead of a 5 ms timer racing the game loop.
3. **The hot-start check** (`T.D.hp.engR < 1 && egt > 800` read 300 ms after light-off) is timing-fragile: the wet
   light-off sets TIT 1010 and `D.hit(0.12, 'engR')` at once (`tomcatplay.js`), but the TIT falls back at 1.2/s
   (`airframe.js`: under 800 in 0.35 s) and a jet parked on the deck is serviced every frame (`D.repair(0.2 * dt)`: the
   0.12 is gone in 0.6 s of game time). At headless rates the read-out came 0.45 s later (egt 767, hp 1.00; the game's own
   "RIGHT ENGINE HOT START" message was up). The scene now samples both inside the poll at light-off.

Game behaviour noted, not changed: the deck crew's servicing repairs a hot-start-damaged engine in under a second once
the jet is parked (tomcatplay.js serviced; the same 20 %/s as any other damage).

### Regression table (head 7726576 + the scene fixes; one scene at a time; pictures of every run checked)

| Scene | Result | Run | Verdict |
|---|---|---|---|
| smoke.json | PASS 5/5 | `tools/runs/2026-11-02_19-34-52-smoke` (on 7726576's parent; the fix touched only tomcatcockpit.mjs) | green |
| mergecheck over tomcat.mjs | PASS 16/16 | `tools/runs/2026-11-02_19-05-50-mergecheck-tomcat_mjs` | green: no merged part moved, hid or swapped material |
| tomcatdev.mjs | PASS 1/1 | `tools/runs/2026-11-03_00-51-45-tomcatdev` | green; 6 pictures clean |
| deckseq.mjs | PASS 4/4 | `tools/runs/2026-11-03_00-55-31-deckseq` | green; 9 pictures clean (the pink line along the cat lane is the `?debug` overlay, G9) |
| jettrap.mjs | PASS 7/7 | `tools/runs/2026-11-03_01-09-27-jettrap` | green; 6 pictures clean |
| tomcatcockpit.mjs (before the scene fixes) | FAIL 30/40 | `tools/runs/2026-11-03_08-58-30-tomcatcockpit` (an earlier start the same morning, `08-54-12`, crashed at the second page load: "Navigating frame was detached", load 24 six minutes after boot) | every failure = the off-screen aim (cause 2) and the hot-start sample (cause 3) above; the cold start, both engines, generators, FUEL DUMP, the sweep handle, the wet start, the auto start and the cat shot all passed |
| tomcathover.mjs (new probe) | PASS 11/11 | `tools/runs/2026-11-03_09-42-56-tomcathover` | the measurement behind cause 2; 7 pictures clean |
| **tomcatcockpit.mjs (fixed)** | **PASS 32/32** | `tools/runs/2026-11-03_09-50-44-tomcatcockpit` | green; 16 pictures clean (the hover marker now sits on the finger lift, STAB AUG PITCH, the sweep guard and the crank; the RIO over either shoulder; both consoles) |
| escorts.mjs | crashed (page load) | `tools/runs/2026-11-03_10-14-14-escorts` | the second `goto` hit puppeteer's 30 s navigation timeout at load average 30-33 (the game never ran): a wall-clock failure, one rerun |
| escorts.mjs (rerun) | FAIL 3/4 | `tools/runs/2026-11-03_10-15-40-escorts` | the one failure is the 15 s game-time wait for the first escort's `ai.state === "cat"` (the same wait timed out in the 01:19 run); the escort's own log reads `0 DECK; 0 CAT; 6.9 CAT SHOT; 9 AIRBORNE; 21 CAP`, and the shot, the CAP, the SHRIKE fight (both shot down), the SHAHED salvo + REAPER, the pattern and the trap all pass. The scene's wait predates the deck sequence (the jet is chained on the spot and taxis behind a director first); not the branch's models. 8 pictures clean (cyan unit outlines in 05/06 = `?debug`) |
| xrgameplay.mjs | PASS 26/26 | `tools/runs/2026-11-03_10-41-27-xrgameplay` | green; tomcat-pilot / tomcat-rio / hornet-cockpit stereo pairs clean (the RIO sees the pilot's helmet over the headbox) |
| perflod.mjs | PASS 4/4 | `tools/runs/2026-11-03_10-53-27-perflod` | green (the createLOD self-test: LOD0 at 40 m, the complementary screen doors in the 60 m band, LOD1 at 90 m) |
| tomcat.mjs (the full flight) | PASS 15/15 | `tools/runs/2026-11-03_10-55-44-tomcat` | green; 17 pictures clean: cat, climb-out (the scripted pull stalls the right engine, G10), sweep 63 deg + gauge, hard turn, the RIO's TID / DDD in flight, approach, trap, out beside the parked jet, oversweep on deck, both chutes |
| tomcatlook.mjs (every view, deck + flight legs) | "PASS 1/1" but the flight legs did not happen | `tools/runs/2026-11-03_11-20-40-tomcatlook` | the deck views (01-10: the orbit at 14 / 26 / 22 / 30 / 80 m, both gear close-ups, both cockpits) and the cat stroke (11) are valid and clean (02 / 03 are the camera-inside-the-island scene positions, G8). Off the cat the scripted climb-out stalled the right engine (12: 167 kt, 21 units, "R STALL", G10) and the jet ditched: 13 is the command board "TOMCAT LOST - DITCHED IN THE SEA" and 14-19 are the Huey on the deck, so the 1200 / 3000 m orbits (the far LOD level in flight) were not seen. The scene has one expect (on the cat) and no check that the jet is alive, hence the "pass". The flight model is unchanged on this branch; the base-head before-run (`2026-11-02_18-04-43`) showed the same stall at the same point, and tomcat.mjs got it in its 03 picture and recovered: the scripted pull is marginal at headless rates. One rerun (documented as the frame-rate case): `tools/runs/2026-11-03_11-39-40-tomcatlook`, PASS 1/1 with the whole profile flown - the stall recovered off the cat (12: "RIGHT ENGINE RECOVERED"), the orbit at 1200 m front-left / side / below at 21 deg sweep (13-15), the orbit at 3000 m above / front-left / rear at 64 deg in burner (16-18), the cockpit at 3000 m (19); all 19 pictures clean. Note the orbits sit 22-24 m from the jet, so they show the near model at altitude; the far level (past 700 m) is still only measured on the preview page (`looktomcat2.mjs levels`) and by perfbudget, not pictured in the game |

Checks: `node tools/check.mjs syntax` 792/792; `node tools/check.mjs types` 545 errors (baseline 553, not raised).

Pictures: no black panels, missing geometry or text through surfaces in any run. Cosmetic notes (not defects of this pass):
the pilot's gloved hand on the throttles is a plain dark block at the over-the-shoulder angle (`09-50-44` run `05`, `08`);
the pilot's seat back and headbox seen from the RIO's seat are flat untextured slabs (as built in G6).

Not run this closeout: catshot.mjs (5/5 on 2026-11-02 at 18-35-35, before the merge watchdog run), jets.json,
tomcatpanels.mjs / looktomcat2.mjs / rioprobe.mjs / perfbudget.mjs (all green 2026-11-02 on the same code, see the
first table), any scene on a real GPU, the Quest `?xrbench`, and a base-head run of escorts.mjs for the 15 s wait.
