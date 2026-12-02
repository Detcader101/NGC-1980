# Orchestrator findings

## 2026-10-25 - Tech tree merged; normal play now starts on the default tree
**Finding:** after ngc/techtree (047a748) a normal game starts with tier 0 only: no parked M60A3/M113A2, no Tomcat
escorts, logistics or sky carrier until researched. `?debug` with no `?tech` and `?tech=all` give the old game.
**Evidence:** techbench 95/95, techtree.mjs 26/26, smoke 5/5, commander/groundwar/air benches pass on the merge.
**Action:** balance is a first cut; the sim tunes it. Shift+6 / F6 free sky carrier skips the gate on purpose.

## 2026-10-25 - First sim tournament: wars don't end
**Finding:** in the first partial tournament (BALANCED vs each RUNAWAY doctrine, 8 seeds each, 45 min limit,
default tech) nearly every war ran to the time limit with the Task Force slightly ahead. Decisive ends: 2 ALBATROSS
sinkings (vs SWARM, HORDE), 1 RUNAWAY carrier sunk (vs DREADNOUGHT), out of 42 games.
**Evidence:** tools/runs/sim/2026-10-25-14-41-30-tournament-default/runs.jsonl on ngc/simmode (c1083ff).
**Cause:** not yet known: enemy too passive, objectives too hard to finish, or both. Small sample, one blue doctrine.
**Action:** OPEN - SIMREPORT.md (ngc/simmode) and the balance pass.

## 2026-10-25 - Sim shortcut did nothing until simmode merged
**Finding:** the NGC-1980 SIM MODE desktop shortcut opened the normal game: `?sim` lived only on ngc/simmode.
**Action:** merged the first cut (613739b); simmode.json 6/6, simbench 13/13. Launcher shortcuts are on main (3d2e3a4).

## 2026-10-25 - USER REPORT: Tomcats can't fly off the ALBATROSS
**Finding:** the player F-14 is destroyed at the end of the catapult stroke and the AI Tomcat never leaves the cat
(jets.json); known since 2026-10-24. User asked for a launch queue, one aircraft at a time, and a taxi coordination sim.
**Action:** OPEN - ngc/bugsweep owns the catapult fix + new deck ops module (launch queue, taxi, fouled-deck holds).

## 2026-10-25 - USER REPORT: the sides aren't symmetrical
**Finding:** the user wants each side to have an equivalent for every unit, matched in role, size and power. Two
examples they gave: the KRAKEN has container freighters that the ALBATROSS lacks, and only the ALBATROSS can be refitted
into a flying SKY CARRIER.
**Action:** OPEN - ngc/parity. First a role-by-role matrix (docs/ngc1980/PARITY.md), then every gap filled across the
game, tech tree, AI and sim, with sim win rates measured before and after.

## 2026-10-25 - Paused at the user's request (weekly usage)
**Action:** all agents stopped, every worktree checkpoint-committed. Merged into experimental: techtree, the simmode
first cut, healthbars. Paused mid-work: simmode (tournament, SIMREPORT), sealife2, bugsweep (catapult fix + deck
ops), commander2, qa-ship, airlift, parity, ch46fly. The repo was made public at the user's request.

## 2026-10-27 - RenderKit adoption: four branches merged into ngc/shader-library
**Finding:** The Continuum RenderKit (ngc/shader-library, rebased onto main 914b5f3) was adopted in four areas by parallel agents, each gated by `game/js/renderkit/adopt.js` (`?rk=0` = classic look, pause menu RENDERKIT GRAPHICS).
**Evidence:** `findings/rk-surface.md`, `rk-world.md`, `rk-fx.md`, `rk-ui.md`, and `evidence/rk-*/`. On the merged branch: smoke 5/5, xr 19/19, rkfx-xr 10/10, rkfx-motion 7/7, menu 9/9, rksurface/rkui pass, renderkit fixture 20/20.
**Cause / decisions:**
- The renderer stays NoToneMapping. Post runs display-referred through an sRGB XR-style target (rk-fx), because four custom shaders write sRGB directly.
- The terrain and sea keep the game's own shader, with the kit's methods compiled in under `#ifdef RK_WORLD`; the kit's terrain/water materials would have lost LOD, live waves, caustics and fog of war.
- rk-world owns `zScene.environment` (PMREM of the kit sky, environmentIntensity 0.5). With the scene environment, Three r170 uses `scene.environmentIntensity` for every Standard material whose own envMap is null, so the per-role intensities in `gamemats.js` no longer apply. A/B of the Huey (surface vs surface+world): paint slightly lighter, canopy unchanged. Accepted.
- Merge conflicts were only in main.js imports and the `__G` debug object (union of keys).
**Action:** Integration commit b12e2e9 calls `useSceneEnvironment()` after `createWorldSky`. OPEN: real-GPU / Quest frame times (SwiftShader A/B: surface +5–10 %, world +3–14 %, post +5–20 %); fish.mjs downwash and sealife bow-dolphin checks fail with RenderKit off too (pre-existing); caves still reflect the sky.

## 2026-10-27 - Fish-visibility pixel checks after the RenderKit merges
**Finding:** `underwater.mjs` and `visibility.mjs` read 0 changed fish pixels whenever RenderKit post was on, and `visibility` 220 m failed intermittently with everything on (27–39 changed pixels against a threshold of 80).
**Evidence:** Underwater bisect by area: only rk=post read 0; the others read 262–636. Visibility 25/80/220 m changed pixels: rk=0 6941/1825/276, world 5076/3438/224, surface 4265/2884/568, post 14955/1648/536, all 518/490/39. Side-by-side 25 m screenshots (rk=0 vs all): the same dark school patches and signs; the rk=0 frame also caught a large splash near the camera.
**Cause:** (1) Post draws the scene into an MSAA render target, and `gl.readPixels` on it returns zeros. (2) The count is dominated by random near-camera splashes, and the fish in view vary (0–23 at 220 m), so the 220 m threshold is noisy.
**Action:** Fixed (1) in 2a10eda: the hooks measure on the canvas. underwater 6/6 with everything on. (2) OPEN: no visual regression seen; the 220 m check needs a seeded school under the camera or a lower threshold. The fx/ui bisect runs crashed with "Node is detached from document" (a harness click race).

## 2026-11-06 - Quality wave: Sol's step 3 merged, three sweep agents, Sol on figure quality
**Finding:** Jay Jay asked for a quality pass over everything (bugs, unintended behaviour, bad graphics, clipping) and
for the people to look like people. Sol's qualified infantry-motion-2 chain (5e636ce) merged clean into shader-library
as 4074cc1 (syntax 827/827, types 545). Current people defects, from the evidence shots: skin-tight camo body suit with
no cloth cut or kit shape, mitt hands, staring identical faces, floating helmets, clay troopers holding nothing in the
Huey cabin, a white-sphere-on-box crew figure seen from the Tomcat RIO seat (interiors/crewfig.js 'jetPilot').
**Action:** agents ngc/qa-sweep (clipping tour), ngc/bugsweep-2 (bugs + owed scenes), ngc/look-polish (AA, shadows,
LOD, materials, FX) off 4074cc1; Sol gets ngc/infantry-figure-quality (incl. crewfig.js). Gate on 4074cc1 running
before experimental takes it. HANDOFF.md "SESSION 2026-11-06".

## 2026-11-06 - Blueprint fits of every traced model on 4074cc1 (test campaign, part 1)
**Finding:** `tools/hueyfit.mjs`, `tools/blueprint/<unit>/fitall.mjs`, `cv41/deckfit.mjs` and `wheeledfit.mjs` run against a
`serve.mjs` of the integration head (:8840, gate checkout). Target per view: IoU >= 0.97 and max gap <= ~1 % of length.
PASS/WORK as the tools print it; "claimed" = the number in the owning branch's findings or BLUEPRINT-AUDIT.md.

| Unit | side IoU / gap | top IoU / gap | front IoU / gap | vs claimed | verdict |
|---|---|---|---|---|---|
| UH-1H (hueyfit) | 0.9845 / 0.87 % | 0.9891 / 0.80 % | 0.9753 / **3.33 %** (station 0.487: 42 px) | look-huey 98 % | front gap: WORK |
| F-14A | 0.983 / 0.71 % PASS | 0.9827 / **1.71 %** (z 6.4-6.5, wingtips at 68 deg) | 0.9755 / 0.52 % PASS; canopy 0.9656 | same as look-tomcat | top tips + canopy: WORK |
| F/A-18A | 0.9864 / 0.58 % PASS | 0.980 / 4.21 % at the wing TE (TE columns excluded: 0.981 / 1.05 % PASS) | 0.9807 / 0.42 % PASS | look-units 0.983 / 0.989 | PASS (TE convention) |
| SR-71A | 0.9819 / 0.92 % PASS | 0.9972 / **6.41 %** at z 30.3 (the tail end) | **0.8979** / 1.09 % (body hump) | look-sr71 table | top tail + front hump: WORK |
| CH-46E | 0.9853 / 1.59 % | 0.9761 / 3.43 % (z 1.2, the sponson break noted in fitall) | no front view | look-units side 0.983 / top 0.989?? (see note) | WORK |
| C-130H | 0.9847 / 0.76 % PASS | 0.9901 / 0.93 % PASS | - | look-units-2 0.983 / 0.989 | PASS |
| M60A3 | 0.9558 / **18.8 %** (z 0.58: 1.31 m) | - | 0.9137 / **15.0 %** (cupola rows) | look-armor 0.938 / 0.920 (better now) | WORK (large) |
| M113A2 | 0.9309 / **13.9 %** (z 2.37) | - | rear 0.960 / 14.8 % | look-armor 0.907 / 0.962 | WORK (large) |
| CV-41 deck plan | plan IoU 0.831 (regions 0.739 / 0.946 / 0.785) | | | look-carrier 0.83 by design (gameplay core deck) | as designed |
| M151A2 | **0.8662** / 2.35 % | 0.959 / 7.67 % (bumper) | 0.9597 / 4.67 % | look-wheels-naval **0.892** / 0.959 / **0.974** | side + front read lower |
| M35A2 | 0.8197 / 21 % (z 3.29) | - | - | 0.824 | same |
| Land Rover 109 | **0.9207** / 21 % (z 0.44 cab edge) | 0.9304 / 3.3 % | 0.9791 / 3.3 % | **0.944** / 0.930 / 0.979 | side reads lower |
| Lada 2101 | **0.8354** / 10.5 % (C-pillar) | - | - | **0.900** | reads lower |
| VW Beetle | 0.9273 / 8.7 % | - | - | 0.883 | reads higher |
| Hilux | no trace (`hiluxtrace.json` missing) | | | audit: not done | not fitted |
| ZSU-23-4 | trace only, no fitall | | | look-armor: no fit | not fitted |

**Evidence:** session scratchpad `fits/<unit>/log.txt` + masks (not kept in the repo; rerun = the commands above, ~3 min total).
**Cause / notes:** (1) The wheeled numbers are not reproducible from the documented commands: the car runs with the branch's
`--q '&glass=1&skip=^(tilt|tiltCanvas)$'` give the same numbers as without, so the branch's per-view column exclusions
were extra fit.mjs flags that are not recorded as a command (no `fitall.mjs` exists for the wheeled units). (2) The CH-46E
numbers in look-units.md line 228 (0.983 / 0.989) are the C-130's; the CH-46 fit on its base was 0.833 / 0.888 and no
"after" table was found. (3) The armour fits improved since look-armor but stay far from 0.97: the max gaps (1.3 m, 0.7 m)
sit at the turret ring / cupola rows and the M113 bow, where the fitall conventions and the drawing's line art differ.
**Action:** OPEN, queued as a blueprint-fit agent (ngc/look-fit) after the three sweep agents: one reproducible `fitall.mjs`
per unit (wheeled included), then bring the WORK views to the target in this order: M60A3, M113A2, M151A2 side/front, CH-46E
top, UH-1H front, F-14A tips/canopy, SR-71 front hump, Lada / Land Rover sides. Hilux: find an open reference or drop it.

## 2026-11-06 - Node benches on 4074cc1: 73/91 (test campaign, part 2)
**Finding:** `node tools/check.mjs bench` (every `tools/*bench.mjs` + hotas-selftest + rotarydeck), load 40-56, logs
`tools/runs/check-2026-11-06T07-41-45-510Z` in the gate checkout. 18 fail:
| Bench | Failure | Routed to |
|---|---|---|
| armorgamebench | M60A3 blocked by a wall: 5 tries, bench wants 'stuck' after 3 (armor-mission raised the driver to 12 tries; stale test) | bugsweep-2 |
| commanderbench | wingman over the islands: 1 terrain recovery (wants 0) | bugsweep-2 |
| fishbench, fishvisibilitybench | HOME ISLAND: 0 fish in 0 schools; 0 near schools / 0 drawable bodies | bugsweep-2 |
| groundwarbench | M1A2 SEPv3 does not pivot-steer in neutral | bugsweep-2 |
| navalunitsbench | TypeError p.ramp.localToWorld is not a function (LCM-8 ramp) | bugsweep-2 |
| simbench | first contact 6.4 min (wants < 5) | bugsweep-2 |
| tomcatbench, tomcatsysbench | jetfingerprint: HORNET CHANGED, 7 scenario hashes differ (jetfingerprint.ref stale or the Hornet FM changed) | bugsweep-2 |
| transportbench | boarding spans a carrier turn | bugsweep-2 |
| unitcatalogbench | missing fleet unit sr71 (no tools/unit-cases entry) | bugsweep-2 |
| visibilitybench | expected 1280 | bugsweep-2 |
| worldbench | a track/dirt road steeper than 16 % at (4908, 4800) | bugsweep-2 |
| worldsolidbench | no farm found; the bridge has no parapets | bugsweep-2 |
| peoplebench, unit-groundbench | prone body 6 cm into flat ground; crawl-cycle leg geometry in the terrain | Sol (CLD-20261106-003) |
| radiodeskbench | needs CHROME_PATH: rerun 39/39 (tools/runs/2026-11-06T07-54-05-824Z-radiodesk) | none (env) |
| voicebench | local voice bank lacks newer authored male fragments; rebuilding with tools/voice-build.mjs | orchestrator |
**Action:** OPEN until the branches report; the bench summary line is required in each report.
**08:35 update:** voice bank rebuilt (`node tools/voice-build.mjs` in the experimental checkout: 1590 clips x 2 voices,
53.6 MiB, gitignored; copied into the gate and the three agent checkouts) and voicebench reruns **19/19**; radiodeskbench
39/39 with CHROME_PATH. Node benches now effectively 75/91 with 16 routed to bugsweep-2 and 2 to Sol.

## 2026-11-06 - Gate, scene suite and merges (test campaign, part 3) and closeout
**Finding:** gate on the integration head 192dd9d (bugsweep-2 merged): smoke 5/5, armorgame 18/18, foot 12/12,
wheeledgame **26/27**. The ford leg runs for the first time (bugsweep-2 fixed its finder) and fails: the HUD reads
"TOO DEEP - 0.54 m (FORDING 0.53 m)", so the scene picks water 1 cm deeper than the M151A2's 0.53 m fording depth
(gate checkout run 2026-11-06_10-43-50-wheeledgame, shot 07-fording-chase).
Full scene suite (gate checkout, serial, airbase on 4074cc1 and the rest on 192dd9d), stopped at closeout:
35 of 256 scenes, 30 pass. Failures, routed to the bugsweep-2 triage agent:
| Scene | Failure | First read |
|---|---|---|
| airfly | `!!__F.units[0].pilot.trapped` false | AI pilot trap state never set |
| bugsweep-landrover | CRASH ReferenceError: window is not defined (1 page error) | the probe itself |
| bugsweep-respawn | "the Huey is lost: !__G.Z.alive" false | the probe no longer kills the Huey |
| bugsweep-war | `__snap().bad.length === 0` false after ~11 min of war | real units in the sea / inside another / stranded: most important |
| cockpit.json | engine switch and fire checks false | Huey cockpit click targets moved with the cockpit rebuild? |
**Merges:** ngc/bugsweep-2 48db1a1 -> 192dd9d; Sol's ngc/infantry-figure-quality phase 1 adf8fc8 -> **6713a5b** (clean;
syntax 835/835, types 545; smoke 5/5 tools/runs/2026-11-06_16-34-31-smoke); experimental -> **98000d4** (smoke 5/5,
experimental tools/runs/2026-11-06_16-37-05-smoke). Devlog of the day's integration:
docs/devlogs/2026-11-06-integration/devlog.html (devlogcheck 8/8).
**Cause / notes:** all four Claude agents died ~13:00 on the Fable usage limit (HTTP 429) mid-work; relaunched on Opus
5.5 at 16:40 as continuations, then closed out at 17:00 at Jay Jay's request ("document and close out").
**Action:** OPEN items carried in HANDOFF.md "CLOSEOUT 2026-11-06".
