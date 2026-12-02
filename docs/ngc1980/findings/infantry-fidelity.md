# Infantry fidelity integration — 2026-11-02

## Finding: preserve the newer people and port the behavior improvements

The integration combines `ngc/infantry-fidelity` with `ngc/shader-library` **511c05f63ba169578ea06f0536b1b3685ed6a6ed**, in the infantry branch only. The completed merge is **ee09aa56b8739fa14fbdbe7a8c850342db41b0aa**, posted in the shared `.git/agent-chat/CHAT.md`. The earlier infantry pass started at `b31de6e`; its implementation ends at `68bdc64`, and `9cb4472` records its original evidence. This document is the selective integration guide for Claude.

### Evidence

The integration branch already contains the look-people continuous bodies, ANSUR/Farkas heads, per-pixel ERDL, roles, crowd instancing/LOD, and the fitted first/third-person hands from `728fbe9`. Its newer model and material code is the foundation for this merge. The original infantry screenshots and timings describe the older source and are retained as historical evidence in [the original devlog](../../devlogs/2026-11-02-infantry/devlog.html).

### Cause

The two branches changed the same presentation files from different starting points. Replacing those files with the older infantry versions would lose newer art, fitted sockets, materials and crew behavior. Conversely, taking the integration versions unchanged would lose independent action channels, event delivery, pistol timing, periodic motion fixes and the new review controls.

### Action: what was kept from each side

Paths in the following table are relative to `game/js/units/infantry/`, except where stated.

| File | Keep from the integration branch | Port from infantry fidelity / resolution |
| --- | --- | --- |
| `game/js/marine.js` | Current production host, high-detail own body, care/crew/XR integration | Queue presentation events immediately after each simulation step; select the walker's actual touchdown; clear hidden effects; reset enhanced presentation on spawn/exit. Classic reset is a no-op. |
| `viewmodel.js` | Welded SDF hands, fitted socket offsets/quaternions and thumb profiles, smooth sleeves, dorsal cuff/watch roll, existing sights and tracked-hand placement | Independent sparse channels, mechanical slide-release timing, exact springs, restrained idle, action blends, bounded model/item/case reuse, one-render flash, queued impulses, constrained body reach. Keep explicit baseline classic placement/update/arm/effect/model-creation paths. Read the XR camera's existing `matrixWorld`; never update the render-time eye camera. |
| `bodyvm.js` | Fitted open-palm treatment orientation, rail grip targets, preserved exit target/state | Blend the effective shoulder from the current solved weapon/throw pose into the pitched body frame; constrain free-hand reach; fix stationary sculling phase; blend finger articulation; hide stale dressings; an inactive overlay does not erase the weapon's finger pose. Classic pose expressions remain unchanged. |
| `soldiermodel.js` | `attachMarine`, continuous skins/heads/materials, bone names/lengths, roles/LOD, fitted weapon grip frames, newer kneel/prone and special poses | Apply the shared standing foot solve before the special-mode pose cache, preserving seat/ladder/swim transition origins. Compose reload travel with fitted wrist rotation; distribute breathing. New visual motion is FIG-gated. |
| `meshkit.js` | Smooth normals, material/paint attributes, rounded primitives and RenderKit gates | Repair reflected prism/section winding on the FIG path, swapping every vertex attribute before crease smoothing. Preserve the classic branch's output. |
| `weaponmodels.js` | Richer weapon shapes, physical materials, paint, mechanical hierarchy, sight/hand anchors and existing shared M16 magazines | Share the fitted M1911 magazine builder, retain its existing loose-item origin, add bounded high-detail magazine surfaces through existing materials. Older Phong substitutions and redundant bevel geometry are superseded by RenderKit. |
| `handrig.js`, `handkit.js` | Existing fitted grip/open/rail surfaces, primitive correspondence and skin material attributes | Adapt independent finger controls to the welded surface using cached morph targets. Optional finger-range callbacks do not alter geometry. The earlier ten-bone hand builder remains a separate export; it does not replace the better default hand model. |
| `animation.js`, `locomotion.js`, `soldier.js` | Simulation remains authoritative for actions, recoil, gait and movement | Add pure spring/channel helpers and shared stride/contact functions. Correct lateral bob and breath attenuation on the enhanced path. Do not change fire eligibility, reload duration, stance duration, ballistics or collision height. |
| `game/dev/infantry*`, new benches/scenes | Production models and simulation APIs | Add the animation lab and reproducible behavior/media fixtures. Preserve classic debug-step cadence for parity. |

The merged first-person hand adapter is intentional: fitted grip `G`, full opening `O`, rail grip `R`, and index-only opening `I` share the same welded topology. The index target uses the original primitive influence weights and nail-parent transforms. Opening, rail and independent-index weights are composed once; geometry/materials are cached and not rewritten while posing. This preserves the newer art while retaining independent finger behavior. See [animation contracts](../INFANTRY_ANIMATION.md).

The welded body and crowd-instancing implementations themselves are not replaced or duplicated. Standing pose corrections act on their existing bone transforms. Crew instancing remains owned by the integration pipeline. The weapon/item cache is bounded within each viewmodel; it is not a new global cache for every squad member. Hero figure reduction toward the requested 15k budget remains follow-up work.

A [file-content audit](../evidence/infantry-fidelity/node/preserved-integration-files.json) confirms that `humanfig`, `figgeo`, `figinst`, figure materials, head bank/codec, SDF construction/simplification, rotary crew figures, and the main/foot/post host files are byte-identical to `511c05f`. The merge composes through the existing bone and fitted-grip interfaces; it does not substitute the older body pipeline.

The fixed M60 support close-up gives a useful concrete geometry comparison: at `511c05f`, reflected receiver/handguard exterior faces disappear under culling; the merged winding correction restores those surfaces while retaining the fitted hand, weapon bounds and anchors. The baseline and merged PNGs are retained. The same comparison also shows why wrist/watch joins remain a separate art-quality item.

## Finding: classic compatibility requires gating shared helpers too

### Evidence

The weapon bench compares 20 exact classic geometry/material fingerprints against `511c05f`. Review also found that sharing the new brass spawner, model cache and reset routine would change classic case orientation or continuation after re-entry, even with a copied classic animation evaluator.

### Cause

RenderKit-off compatibility depends on the complete presentation path, including lifecycle/effects helpers and debug-step cadence. A material gate alone is insufficient.

### Action

Classic mode retains its baseline evaluator, placement, arm solver, model creation, brass behavior and final debug visual step. Enhanced reset/event/finger behavior is gated. The reflected-winding correction is deliberately FIG-only: repairing the classic geometry would violate the requested baseline compatibility. The requested XR matrix-read rule is applied in both modes. Exact screenshot comparison is recorded in the validation section; constructor fingerprints alone are not a pixel-equivalence claim.

## Finding: passing state checks are not visual acceptance

### Evidence

The original pass retained a self-aid wrist-gap screenshot and an M60 clip in which no reload had actually started, despite passing earlier state checks. The corrected fixtures assert action start and inspect the sleeve endpoint and posed wrist. The merged transition diagnostic passed all 12 behavior checks but the harness rejected it because source changed during capture.

### Cause

Assertions prove only their stated contract. Media can show the wrong action, miss a contact defect, or carry invalid source provenance.

### Action

Keep those diagnostics labelled as failures/invalid evidence. A scripted spare M60 belt belongs only to the capture fixture, not the player's loadout. The final transition media was rerun on frozen source. Inspect actual first/third-person, kneel/prone, cabin/deck crew, sight and XR screenshots and decoded motion frames before final handover.

## Finding: inspect crew with the same camera used for culling

### Evidence

The first integrated crew fixture passed **16/19**, failing near/far visibility and near LOD selection. The exact unchanged fixture on detached `511c05f` also passed **16/19**, with the same three failures and no page/console errors. Both reported 36 persistent members, finite transforms, `crew.group.visible=false`, zero visible instanced draws and all 36 members in the far tier.

### Cause

The fixture replaced the rendering camera while production distance culling still used the unrelated player camera. Hidden meshes never delivered the inspection camera to the crew's existing `onBeforeRender` LOD observer. This was a fixture setup error; no deck-crew or crowd-instancing game source changed in the merge.

### Action

The fixture now calls the production carrier tick with the inspection camera's actual distance before rendering, then updates the existing LOD partition at frozen simulation time after its camera observer runs. It retains visibility, member identity, finite transforms, shader compilation and near/far population assertions. Both failed runs remain recorded. This is a paused inspection of the actual game crew, not a player traversal or performance measurement.

## Finding: the all-seat Huey preview is preserved but visually unfinished

### Evidence

Both source trees show crowded/stacked cabin seating and raised hands around simplified upright rifles in the all-seat preview. The opposite-side PNG is byte-identical between the merged source and `511c05f`; the closer view shows the same body arrangement. All 11 production troop/door anchors contain finite shared figure geometry.

### Cause

This preview uses the existing baked `crewGeometry('marine', 'seated', {arms:'rifle'})` path and populates every troop/door place. That pose/placement pipeline is inherited. Counts and anchor checks do not establish convincing seating or hand contact.

### Action

Keep the newer models in this merge and record the seating/contact presentation as follow-up figure-quality work. Do not present these images as improved cabin animation or evidence of live embark/disembark behavior. Extreme third-person hand close-ups also expose existing procedural wrist/watch boundaries; fitted targets passing their contracts does not make those joins invisible. See the [ordered follow-up plan](../INFANTRY_NEXT.md).

The retained close face also shows lumpy brow/cheek forms, and the pistol inspection shows bulky, overlapping hands with an unfinished grip/thumb silhouette. Those are visible limits, not a completed authenticity pass. The existing `lookpeople` shot named `hands` mostly crops the hands; use the separate fixed M203/M60/LAW support inspections for hand-contact evidence.

## Finding: live third-person retains a stale first-person post overlay

### Evidence

The live foot deck and stern-ladder captures show the third-person body with a first-person rifle or ladder hands still composited over it. The exact `511c05f` baseline reproduces the stale rifle in `infantry-hostview.mjs`. Its frame-synchronised observations show both first-person predicates false, camera distance **2.7386 m**, no increase in `vm.render` calls across five further frames, and post `uOver=1`. The camera and viewmodel draw gate work; the image still contains the previous overlay. The paired baseline/current diagnostic and raw observations are retained separately from the fixed model views.

### Cause

The incoming `main.js` supplies a foot overlay callback even in third person. `gamepost.js` clears the multisampled overlay target, calls that now-empty callback, then composites it with `uOver=1`. Source inspection indicates a stale resolved texture: Three resolves this target after `renderer.render`, while the empty callback only leaves the clear. This is the likely rendering mechanism, not a newly measured GPU trace. The main, foot and post files are byte-identical to `511c05f` in this merge.

### Action

Record this as an inherited visual defect, not a failure of the new camera or hand rig. Do not label the affected live third-person screenshots visually clean. A separate renderer fix should stop compositing an inactive overlay (or explicitly resolve its cleared target), with first/third/first, ladder, death/exit and classic/XR checks. No speculative post-pipeline change is included in the infantry merge. The diagnostic's assertions prove camera/draw gating; its passing count does not certify the composited image.

## Finding: short clips and cropped handoffs have narrower coverage than their names

### Evidence

Eight selected clips were inspected through 16 decoded-frame samples each. Rifle rotation/return, M60 cover opening/closing, LAW raising/sight deployment and alternating walking/strafe legs are visible. Much of the magazine/belt work is below the camera, and the M203 chamber/round handoff is occluded. The short self-aid recording remains on the treatment arms in its visible samples; it does not establish the full rendered return. The separate post-cancellation screenshot shows the rifle restored, and the state assertion confirms the overlay has finished.

### Cause

Wall-time recording, shared software-renderer load, dropped encoded frames and the chosen camera crops limit what the clips show. A finished action in simulation can outlast the useful visible interval. Encoding rate is not game frame rate.

### Action

Keep the clips, their decoded review sheets and these limits. Use the final screenshot/state check for the self-aid end pose, not the clip as proof of continuous return. Treat the weapon clips as gross mechanical/hand motion rather than complete, authentic manual-of-arms contact. Terrain contact, persistent world-space foot locking and movement weight remain follow-up evidence requirements.

## Validation

The incoming `firstpersonbench.mjs` initially stopped at “gait starts softly”: it read `vm.gaitE`, the retained classic envelope, while the enhanced path now uses `vm.motion.gait`. The unchanged suite passed on exact `511c05f` under the same ongoing browser load. Updating that one diagnostic reference, with the same bounds, passes all **886** sampled weapon/action/body/degenerate poses; maximum cuff error is **2.24e-16 m**. No game source changed for this adaptation. The initial failure, baseline pass and adapted pass are retained. Additional preservation checks pass: **6** third-person grip contracts, **12** actual LOD hand surfaces with **9** reused profile combinations, and **4** figure-surface modes covering five weapons in three states each.

<!-- MERGE-VALIDATION-START -->
Validated game content SHA-256: `5071c3009d02a3a4618b723cb1ab3ef6ce9506d4862a3cb438f7fc6f61f0b1a6`. Captures were made with the merge pending, then the same fingerprint was checked against the committed game. Merge parents are `9cb4472` and inspected integration head `511c05f`; later integration-branch movement is not silently included.

Node checks: **syntax 803/803; types 553 against unchanged baseline 553**. Focused suites: infantry **90/90**, animation **55/55**, host **9/9**, motion **38/38**, presentation **33/33** (**225 assertions**). The type result is baseline compliance, not zero existing type errors. [Node logs and results](../evidence/infantry-fidelity/node/frozen-checks.json) retain initial failures and final adaptations described above.

| Scene | Assertions | Captured PNGs / clips | Evidence / raw run folder |
| --- | ---: | ---: | --- |
| infantry-fidelity | 3/3 | 7 / 3 | [result](../evidence/infantry-fidelity/infantry-fidelity/result.json) · `tools/runs/infantry-merge-final-infantry-fidelity` |
| infantry-gait | 12/12 | 9 / 0 | [result](../evidence/infantry-fidelity/infantry-gait/result.json) · `tools/runs/infantry-merge-final-infantry-gait` |
| infantry-handling | 5/5 | 5 / 0 | [result](../evidence/infantry-fidelity/infantry-handling/result.json) · `tools/runs/infantry-merge-final-infantry-handling` |
| infantry-lab | 11/11 | 2 / 0 | [result](../evidence/infantry-fidelity/infantry-lab/result.json) · `tools/runs/infantry-merge-final-infantry-lab` |
| infantry-media | 32/32 | 14 / 7 | [result](../evidence/infantry-fidelity/infantry-media/result.json) · `tools/runs/infantry-merge-final-infantry-media` |
| infantry-reach | 3/3 | 1 / 0 | [result](../evidence/infantry-fidelity/infantry-reach/result.json) · `tools/runs/infantry-merge-final-infantry-reach` |
| infantry-transitions | 12/12 | 5 / 2 | [result](../evidence/infantry-fidelity/infantry-transitions/result.json) · `tools/runs/infantry-merge-final-infantry-transitions` |
| infantry-integration | 19/19 | 16 / 0 | [result](../evidence/infantry-fidelity/infantry-integration/result.json) · `tools/runs/infantry-merge-final-infantry-integration` |
| marine | 17/17 | 10 / 0 | [result](../evidence/infantry-fidelity/marine/result.json) · `tools/runs/infantry-merge-final-marine` |
| infantry | 3/3 | 4 / 0 | [result](../evidence/infantry-fidelity/infantry/result.json) · `tools/runs/infantry-merge-final-infantry` |
| infantryviews | 3/3 | 19 / 0 | [result](../evidence/infantry-fidelity/infantryviews/result.json) · `tools/runs/infantry-merge-final-infantryviews` |
| infantryhands | Capture only (0 assertions) | 16 / 0 | [result](../evidence/infantry-fidelity/infantryhands/result.json) · `tools/runs/infantry-merge-final-infantryhands` |
| foot | 12/12 | 9 / 0 | [result](../evidence/infantry-fidelity/foot/result.json) · `tools/runs/infantry-merge-final-foot` |
| xrgameplay | 26/26 | 14 / 0 | [result](../evidence/infantry-fidelity/xrgameplay/result.json) · `tools/runs/infantry-merge-final-xrgameplay` |
| xr | 38/38 | 9 / 0 | [result](../evidence/infantry-fidelity/xr/result.json) · `tools/runs/infantry-merge-final-xr` |
| smoke | 5/5 | 2 / 0 | [result](../evidence/infantry-fidelity/smoke/result.json) · `tools/runs/infantry-merge-final-smoke` |
| lookpeople | Capture only (0 assertions) | 25 / 0 | [result](../evidence/infantry-fidelity/lookpeople/result.json) · `tools/runs/infantry-merge-final-lookpeople` |
| faces | Capture only (0 assertions) | 61 / 0 | [result](../evidence/infantry-fidelity/faces/result.json) · `tools/runs/infantry-merge-final-faces` |
| infantry-merge-classic-final | 12/12 | 12 / 0 | [result](../evidence/infantry-fidelity/infantry-merge-classic-final/result.json) · `tools/runs/infantry-merge-classic-final` |
| infantry-merge-hostview-current | 3/3 | 3 / 0 | [result](../evidence/infantry-fidelity/infantry-merge-hostview-current/result.json) · `tools/runs/infantry-merge-hostview-current` |

All required current browser scenes have zero page and console errors. Capture-only rows have no behavioral assertions and are not labelled assertion passes. The harness uses HeadlessChrome 156 / SwiftShader; all requested scenes ran serially. [Machine-readable validation](../evidence/infantry-fidelity/validation.json), [actual visual observations](../evidence/infantry-fidelity/visual-review.json), and [classic PNG hashes](../evidence/infantry-fidelity/classic-png-sha256.json) accompany the selected PNGs and all captured clips. The table counts all captured images in the raw run folders; visual-review.json identifies the inspected selections copied into durable evidence.

The **12 fixed classic PNGs are byte-identical to 511c05f**, and both classic scene runs pass 12/12. That is a bounded pixel-parity result, not a claim about every possible gameplay state. Retained diagnostics include the three crew fixture failures on both trees, the source-drift-rejected transition capture, and the original first-person gait-field failure with its baseline/adapted results.

**Unmeasured/untested:** isolated merged-build frame times (deferred while other agents' browsers remain active); native GPU speed; physical headset fit/comfort; sustained large-squad missions; live Huey embark/disembark; complete manual-of-arms/blueprint accuracy; per-foot terrain contact and vaults. The documented cabin, close-hand and live post-overlay limitations remain visible. Earlier accepted fidelity/gait timings are historical and do not qualify this merge.

[Open the portable integration report](../../devlogs/2026-11-02-infantry-integration/devlog.html). Its authored media captions separate observed motion, final poses and state assertions, and its final section explains what Claude should retain, compare or leave behind. The [offline report check](../evidence/infantry-fidelity/report-review/result.json) passes **16/16**, including all eight selected clips playing/seeking and desktop/390 px layouts without overflow. The [navigation review](../evidence/infantry-fidelity/report-review/navigation.json) also verifies the integration guide and 19 expanded assertions. The [process audit](../evidence/infantry-fidelity/process-audit.json) finds no remaining processes from this work; Claude's separate watcher is left untouched.
<!-- MERGE-VALIDATION-END -->

Use the same `CHROME_PATH=/home/jayjay/.cache/chs/chrome.sh` browser, fixture, seed and viewport for the current and `511c05f` baseline runs. The baseline checkout is detached at `/tmp/infantry-baseline-511c05f`; it is not an integration branch. Existing-scene failures must be checked there under comparable load before attribution.

`tools/snap.mjs --no-benchmark` explicitly records skipped timing cases while running behavior/screenshots under shared load. This does not produce performance samples. It avoids treating the other agents' ongoing browser work as a valid performance comparison. Capture and timings remain separate.

## What Claude should integrate, compare, or leave behind

The quality direction is Call of Duty: Modern Warfare (2019) for animation smoothness and high-fidelity realistic graphics, alongside Arma Reforger for movement weight and squad behavior, applied to the 1980 USMC rifleman. These are goals for the next passes, not a quality level established by the current checks.

- **Integrate the resolved behavior contracts:** event queue/lifecycle, mechanical slide timing, independent action channels, exact springs, body-overlay continuity, periodic sculling/bob, shared standing stride and the review/tests. Use the resolved merge, not isolated early commits that lack subsequent wrist/pistol fixes.
- **Preserve the newer art:** continuous body/hand surfaces, heads, camouflage, role geometry, fitted sockets, crew instancing/LOD and physical materials. The older segmented visible hand and Phong replacement are not the default merged art path.
- **Compare visually after future model changes:** hand contact/rotation for each weapon, independent index behavior, wound/rail placement, cuff roll, held/seated magazine alignment, standing-to-special-pose transitions, and all sight pictures. Preserve the target rig's wrist/socket conventions.
- **Leave historical evidence qualified:** original `68bdc64`/`9cb4472` captures and measurements describe the pre-integration game. The accepted original fidelity/gait runs total 720 intervals; the first original handling attempt was rejected for overlap. They cannot establish merged-build speed or an improvement over `511c05f`.
- **Do not infer missing capabilities:** feet use a root plane rather than per-foot terrain samples; there is no persistent world foot lock, stair solver, turn-in-place or motion-captured library. Finger/contact poses remain procedural. This pass does not qualify native GPU performance, large squads, physical XR comfort or long missions.

The original commit sequence for forensic review is `48eb61f` (weapon surfaces/winding), `19d40df` (gait/body), `4d3f1f0` (animation/events), `b6b9d03` (lab/evidence), `2d4cdf4` (reach), `8cded18` (throw/capture assertions), `68bdc64` (overlay boundaries/pistol release), and `9cb4472` (documentation/media). Their historical tests remain useful, but their model implementations are superseded where the table above says to preserve the newer pipeline.
