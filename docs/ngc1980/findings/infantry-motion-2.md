# Infantry movement pass 2

## 2026-11-03 — step 1: base qualified

Branch `ngc/infantry-motion-2`, worktree `/home/jayjay/thrust-zarch-infantry-motion-2`, base `7c4ce3a` from `ngc/shader-library`. Ownership excludes `main.js`, `gamepost.js`, and FX/post. The inherited stale first-person overlay on third-person images remains assigned to Claude.

The requested `tools/scenes/foot.json` does not exist on this base. The complete existing 12-assertion traversal is `tools/scenes/foot.mjs`; qualification uses that fixture unchanged, with `CHROME_PATH=/home/jayjay/.cache/chs/chrome.sh`. The first run is `tools/runs/motion2-step1-foot-base`. Its source is unchanged from the requested base.

Base Node checks: syntax 811/811 (no removed modules); types 553 against the unchanged 553 baseline. Focused infantry benches: terrain 35, infantry 90, animation 55, host 9, motion 38, presentation 33 (260/260). Foot and Marine simulation benches also pass. Logs: `../evidence/infantry-motion-2/step1/node/`.

Runs use SwiftShader on a shared machine. E06 long tasks and E07 low FPS at approximately 2 fps are expected software-renderer limitations, retained and counted in the client-log audits. Other E01–E08 codes are failures to investigate. No frame-time or hardware/headset qualification is claimed.

The untouched base is qualified: the full foot traversal passes **12/12**, with zero page or console errors. No gameplay fix was needed. No motion implementation began before this qualification. Incomplete or deadline-interrupted runs remain excluded.

| Untouched-base measurement | Observed | Acceptance |
| --- | ---: | ---: |
| Standing ship-local displacement during sailing/turning | 0.01 m | <0.15 m |
| Deck-walk forward travel | 8.15 m | >8 m |
| Deck-walk lateral displacement | 0.00 m at fixture precision | <1 m |
| Island roof, ship-local height | 21.33 m | 21.33 ±0.20 m |
| Stern-ladder return, ship-local height | 8.00 m | deck ±0.10 m |
| Prone hit radius / detect factor | 0.35 m / 0.18 | <0.40 m / <0.25 |

Inspected base screenshots show the occupied roof/catwalk and the sea-level swimming view. These establish traversal context; they do not establish new stance choreography, sole contact, or smooth frame delivery.

All accepted runs have game SHA-256 `e8c10971a4c7246b579ef153fb158360fb74b52e405db539c2b07ca6d9c2a952`, identical to `7c4ce3a`. **311/311 Node assertions** include foot 28 and Marine 23 in addition to the 260 focused infantry assertions.

| Scene | Assertions | Run | E06 / E07 |
| --- | ---: | --- | ---: |
| foot | 12/12 | [tools/runs/motion2-step1-foot-base](../evidence/infantry-motion-2/step1/motion2-step1-foot-base/result.json) | 22 / 2 |
| infantry-gait | 12/12 | [tools/runs/motion2-step1-infantry-gait](../evidence/infantry-motion-2/step1/motion2-step1-infantry-gait/result.json) | 2 / 0 |
| infantry-transitions | 9/9 | [tools/runs/motion2-step1-infantry-transitions](../evidence/infantry-motion-2/step1/motion2-step1-infantry-transitions/result.json) | 6 / 1 |
| infantry-terrain | 7/7 | [tools/runs/motion2-step1-infantry-terrain](../evidence/infantry-motion-2/step1/motion2-step1-infantry-terrain/result.json) | 0 / 0 |
| infantry-integration | 19/19 | [tools/runs/motion2-step1-infantry-integration](../evidence/infantry-motion-2/step1/motion2-step1-infantry-integration/result.json) | 7 / 1 |
| xrgameplay | 26/26 | [tools/runs/motion2-step1-xrgameplay-retry](../evidence/infantry-motion-2/step1/motion2-step1-xrgameplay-retry/result.json) | 27 / 1 |
| smoke | 5/5 | [tools/runs/motion2-step1-smoke](../evidence/infantry-motion-2/step1/motion2-step1-smoke/result.json) | 5 / 1 |

Seven accepted scenes: **90/90**, zero page/console errors, and no E01–E05/E08 lines. The dev-only terrain scene does not load the game crash logger and posted no client-log file; its harness reports zero page/console errors. [Run manifest and code counts](../evidence/infantry-motion-2/step1/runs.json).

The first XR attempt failed its second navigation at the default 30-second wall limit before any assertions. This is retained as a diagnostic, excluded from acceptance. The full unchanged fixture passes 26/26 with the existing `SNAP_NAV_MS=120000` setting. Future runs retain that navigation limit. This is a harness configuration correction, not a gameplay fix.

Not run in step 1: clips, isolated timing, native GPU/headset qualification, or any new transition/stance-contact/foot-lock checks. Gait, transitions and terrain ran with `--no-benchmark`, without `--capture`; the transitions/terrain counts therefore exclude their clip-only assertions. The 0.49 m rise defect remains open for step 2. [Visual review](../evidence/infantry-motion-2/step1/visual-review.json).

## 2026-11-03 — step 2: stance choreography qualified

The old direct pelvis/leg quaternion blend swept extended legs through the floor. Partial blending with the standing IK did not constrain that sweep. Stock geometry extends behind its butt anchor; the bare M16 also used a wrist directly on the grip anchor. The independent probe detects floor penetration and torso overlap in the base, including at ADS endpoints.

The new route passes through kneeling and a four-point tuck in either direction. The torso lowers before the legs unfold, or stays low while they tuck during rising. Each leg solves to ankle and knee paths with its original lengths; a constrained knee pole keeps the joint above the support plane. A left palm supports the thigh, then the ground; the right hand carries the rifle to the side while the torso moves. The existing simulation still owns stance duration, load scaling, movement, stamina, eye height, collision and firing permission.

The M16 uses the existing fitted right-hand socket; the supporting palm uses one finite cached open-hand profile. Body/head/material and weapon geometry are retained. Rifle presentation clears the stock with root-frame biases: 8 cm forward while upright, 25 cm right and 4 cm up while prone, and 12 cm up at ADS, plus a continuous carry arc. These are measured presentation fits, not changes to gameplay anchors or ballistics. Full manual-of-arms, eye-relief alignment and first/third-person muzzle parity are not qualified in this pass.

| Dimension / constraint | Value |
| --- | ---: |
| Thigh / shin | 0.44 / 0.42 m, unchanged |
| Upper arm / forearm | 0.30 / 0.27 m, unchanged |
| Minimum knee target height | 0.075 m |
| Sole target clearance | 0.004 m |
| Supporting wrist target height | 0.045 m |
| Geometric sampling | 240 Hz, all six routes |
| Carried loads / support elevations / ADS | 0, 20, 40 kg / 0, 8 m / off, held |

Every sample tests all 17 body bones plus actor root, all eight sole corners, actual posed hand surfaces and every rifle mesh vertex. Hands/rifle are checked against the existing torso volumes. The 72 complete simulated transitions contain 21436 samples. **264/264 transition assertions pass**, including actual palm clearance under 2 cm while supporting on every prone route. All hand/rifle torso-overlap counts are zero. Limb lengths are unchanged within floating-point precision.

| Route | Before min sole, cm | After min sole, cm | After min hand, cm | After min rifle, cm | Max joint step at 240 Hz, cm | Duration across loads, s |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| stand → crouch | -0.10 | -0.05 | 62.74 | 35.19 | 3.16 | 0.45–0.75 |
| stand → prone | -48.73 | 0.00 | 1.03 | 12.72 | 3.39 | 1.10–1.83 |
| crouch → stand | -0.10 | -0.05 | 62.71 | 35.08 | 3.06 | 0.50–0.83 |
| crouch → prone | -54.26 | -0.05 | 1.03 | 12.70 | 3.08 | 0.85–1.42 |
| prone → stand | -48.73 | 0.00 | 1.02 | 12.65 | 2.34 | 1.60–2.67 |
| prone → crouch | -54.26 | -0.05 | 1.02 | 12.66 | 2.97 | 1.05–1.75 |

[Per-route measurements and every-bone minima](../evidence/infantry-motion-2/step2/node/transitions-after.summary.json), [CSV](../evidence/infantry-motion-2/step2/node/transition-measurements.csv), and complete [after](../evidence/infantry-motion-2/step2/node/transitions-after.json.gz) / [base](../evidence/infantry-motion-2/step2/node/transitions-before-240hz.json.gz) frame traces. The final base probe uses identical 240 Hz settings and fails 168 assertions (96 pass); it is retained as an expected missing-feature diagnostic. Intermediate failed iterations are labelled and excluded.

The unchanged-game capture `tools/runs/motion2-step2-transitions-before` fails 7 of 22 new/old assertions, with zero browser errors. Its decoded 16-frame sheets retain the disappearing legs during the rise. Camera, seed, browser, model and viewport are fixed for the after capture.

An intermediate clearance change caused a 3.48 cm care-entry wrist pop in the M16/M203 regression. Keeping clearance underneath the existing sling/care interpolation fixes it: entry 0.99 cm, final restoration step 0.057 cm; all six grip checks pass. This diagnostic remains separate from acceptance.

Frozen Node validation: **581/581 assertions**, syntax **817/817**, types **553** against unchanged baseline **553**. All seven requested scenes pass **103/103**, with zero page/console errors and only the previously explained E06/E07 client-log codes. The first-person overlay/post defect remains untouched. Timing, native GPU, headset, vaults, ladder rung IK and manual-of-arms work were not run.

Frozen accepted game SHA-256: `d6df44c66845b8b9f13f1eefccdf5214b6857e0f3e5c1e4bfe581239e7c6273c`. [Ownership/source audit](../evidence/infantry-motion-2/step2/source-audit.json) confirms all four changed game files are under `units/infantry/`; main/post/crashlog are byte-identical to the requested base.

| Scene | Assertions | Run | E06 / E07 |
| --- | ---: | --- | ---: |
| foot | 12/12 | [tools/runs/motion2-step2-foot](../evidence/infantry-motion-2/step2/motion2-step2-foot/result.json) | 19 / 2 |
| infantry-gait | 12/12 | [tools/runs/motion2-step2-infantry-gait](../evidence/infantry-motion-2/step2/motion2-step2-infantry-gait/result.json) | 2 / 0 |
| infantry-transitions | 22/22 | [tools/runs/motion2-step2-infantry-transitions](../evidence/infantry-motion-2/step2/motion2-step2-infantry-transitions/result.json) | 6 / 1 |
| infantry-terrain | 7/7 | [tools/runs/motion2-step2-infantry-terrain](../evidence/infantry-motion-2/step2/motion2-step2-infantry-terrain/result.json) | 0 / 0 |
| infantry-integration | 19/19 | [tools/runs/motion2-step2-infantry-integration](../evidence/infantry-motion-2/step2/motion2-step2-infantry-integration/result.json) | 6 / 1 |
| xrgameplay | 26/26 | [tools/runs/motion2-step2-xrgameplay](../evidence/infantry-motion-2/step2/motion2-step2-xrgameplay/result.json) | 11 / 1 |
| smoke | 5/5 | [tools/runs/motion2-step2-smoke](../evidence/infantry-motion-2/step2/motion2-step2-smoke/result.json) | 5 / 2 |

Before/after [PNG pairs](../evidence/infantry-motion-2/step2/png-pairs/pairs.json) and [after sixteen-frame sheets](../evidence/infantry-motion-2/step2/after-sheets/decoded-clips.json) were inspected with the matching before sheets. The stance clips retain 9.49 s and 6.24 s of encoded video. The separate self-aid clip retains only 0.27 s after (0.67 s before), so it does not show the complete return; endpoint and Node assertions provide that behavioral coverage. The pistol sheet crops magazine/pouch work. [Visual review](../evidence/infantry-motion-2/step2/visual-review.json) distinguishes these limits from stance acceptance. No deadline-interrupted run is counted. Terrain fitting for crouch/prone and persistent foot locks are still steps 3/4; loads above 40 kg, timing and full weapon drills remain unqualified.

## 2026-11-03 — step 3: crouch and prone terrain contact

The old terrain fitter ran only for standing legs. Crouch/prone retained the root-plane pose, leaving the downhill body buried in slopes and step treads. The new low-stance pass fits a support plane to the soles, knees/shins and (prone) elbows/hip equipment, rotates the complete posed body and rifle together, then solves bounded residual contacts with unchanged limb lengths. Kneeling replants the rear boot where needed; prone plants the supporting elbow before choosing the free wrist. The firing hand keeps its rifle grip. A discontinuous tread uses a vertical contact constraint rather than treating the averaged body slope as the tread normal.

The 32 cm cap applies to root floor/intercept correction, residual terrain heights and individual ankle/wrist translations. The rigid body rotation follows grades up to 0.75 (36.87 degrees); the displacement of a long prone body's ends due to that rotation is not a 32 cm vertical nudge. Every cloud/residual sample must be finite and bounded. A flat zero-height callback, invalid or unreachable callback, or a callback becoming invalid after partial fitting restores the old bone and weapon transforms exactly. Hand-profile/cache changes happen only after successful validation.

| Dimension / measurement | Value |
| --- | ---: |
| Terrain gradient bound / residual authority | 0.75 / 0.32 m |
| Static fixture matrix | 2 stances × 6 fixtures × 3 headings = 36 |
| Fixtures | 35% and 75% cross-slope, 75% uphill/downhill, 18 cm split/forward steps |
| Static minimum sampled surface gap | +4.00 mm |
| Maximum measured residual/ankle correction | 316.09 mm |
| Height queries per static low-stance pose | 114–222 |
| Link-length error | below 1 micrometre |
| Moving load coverage | crouch/crawl, 0 and 40 kg, 35%/75% slopes and split step; 24 samples each |
| Exact fallback coverage | both stances × flat/NaN/Infinity/unreachable, plus 10 late-invalid histories |

On planar slopes, the kneeling rear knee clears by 10.6–12.5 mm; prone knees by 11.9–13.3 mm, support elbow by 5.3–6.3 mm, firing elbow by 13.1–14.7 mm and hip equipment by approximately 8 mm. Soles retain 4 mm clearance. Contact is an envelope fit: nonplanar steps can leave supports bridging a lower tread. Across headings, the split-step rear knee gap reaches 190 mm beside the edge, prone knees 65 mm and hip equipment 91 mm on the forward step. These are measured gaps, not claims that every support point touches simultaneously. The raised/front knee in the kneeling posture intentionally stays raised. This pass does not change collision geometry or simulation eye height.

The expanded terrain bench passes **195/195**, including dense hand/rifle floor and torso checks. The identical final probe on step 2 passes 64 and fails 131, retained as an expected missing-feature diagnostic. All 960 standing trace rows are byte-identical before/after: **zero standing regressions**. [Measurement rows](../evidence/infantry-motion-2/step3/node/terrain-measurements.json), complete [before](../evidence/infantry-motion-2/step3/node/terrain-before-final.json.gz) / [after](../evidence/infantry-motion-2/step3/node/terrain-after.json.gz) traces. Earlier fitter/fixture iterations are labelled and excluded.

Frozen Node validation: **741/741** assertions (including the unchanged 264 transition and 6 grip checks), syntax **819/819**, types **553**. Seven serial browser scenes and visual evidence are recorded below after completion. No timing, native GPU/headset, vault, ladder-rung IK or manual-of-arms qualification; the query count is disclosed without a frame-time claim. Main/post/FX/crashlog remain untouched. [Source audit](../evidence/infantry-motion-2/step3/source-audit.json).

Accepted game SHA-256: `e2ad95602da1eff252ff683d0734336490f54373ff9a6bef377126e25abe87ec`. All seven scenes pass **122/122**, with zero page/console errors, only E06/E07 client-log lines, and no interrupted run counted. The dev-only terrain host does not load crashlog; its harness collectors report zero errors.

| Scene | Assertions | Run | E06 / E07 |
| --- | ---: | --- | ---: |
| foot | 12/12 | [tools/runs/motion2-step3-foot](../evidence/infantry-motion-2/step3/motion2-step3-foot/result.json) | 18 / 2 |
| infantry-gait | 12/12 | [tools/runs/motion2-step3-infantry-gait](../evidence/infantry-motion-2/step3/motion2-step3-infantry-gait/result.json) | 2 / 0 |
| infantry-transitions | 22/22 | [tools/runs/motion2-step3-infantry-transitions](../evidence/infantry-motion-2/step3/motion2-step3-infantry-transitions/result.json) | 6 / 1 |
| infantry-terrain | 26/26 | [tools/runs/motion2-step3-infantry-terrain](../evidence/infantry-motion-2/step3/motion2-step3-infantry-terrain/result.json) | 0 / 0 |
| infantry-integration | 19/19 | [tools/runs/motion2-step3-infantry-integration](../evidence/infantry-motion-2/step3/motion2-step3-infantry-integration/result.json) | 6 / 1 |
| xrgameplay | 26/26 | [tools/runs/motion2-step3-xrgameplay](../evidence/infantry-motion-2/step3/motion2-step3-xrgameplay/result.json) | 17 / 1 |
| smoke | 5/5 | [tools/runs/motion2-step3-smoke](../evidence/infantry-motion-2/step3/motion2-step3-smoke/result.json) | 5 / 1 |

All four standing slope/step PNGs are byte-identical to step 2. Nineteen [matched PNG pairs](../evidence/infantry-motion-2/step3/png-pairs/pairs.json) retain the low-stance differences. Inspected the slope-bound and step pairs and all six decoded 16-frame sheets: terrain before 7.19 s / after 7.43 s, four transition clips including stance cycles 9.35 s / 6.07 s. The terrain clip tests the unchanged flat stance cycle; slope/step low poses have static views and Node motion coverage. The 1.15 s self-aid clip does not contain a full return, and pistol magazine/pouch work is cropped. Neither is counted as complete weapon-drill evidence. [Visual review](../evidence/infantry-motion-2/step3/visual-review.json).
