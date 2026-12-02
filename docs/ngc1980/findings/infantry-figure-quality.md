# Infantry figure quality — 2026-11-06

Base: `4074cc1`; branch `ngc/infantry-figure-quality`; worktree `/home/jayjay/thrust-zarch-infantry-figure-quality`.
Step-4 checkpoint `3c6e88e` remains parked. No merges or pushes. Status: phase-1 functional qualification complete; visual target and performance qualification remain open.

## Phase-1 closeout

Final frozen game SHA `a9dd1a3c2ec9a5d3ff80969e9cd53e41c630e4ff273302caaa9b0f9f8d535fbd` (final-source.json). Latest Node summary independently checked:18 benches, all exit0; terrain195/195 and transitions264/264. Earlier4dcd candidate was17/18, and its earlier18/18 report is corrected below. Final-source rendered rerun complete: 15 serial runs, 145/145 assertions, zero page/console errors. Offline report review 8/8. Commit hash is posted separately in the shared mailbox to avoid a self-referential hash. Prior directory names containing “qualified” do not certify acceptance.

Both seated hands now grasp the handguard in transport carry. Near-squad stature is five torso lengths, measured 1.735..1.857 m within the cited ANSUR bounds, with fixed arm/leg links. Reference player/seated/low-pose rig retained; live near rigs blend torso variation away through low-stance transitions and while seating. Suspenders run to the belt and use torso-chain weights, with flat shoulder webbing replacing raised wire hoops. Body counts now hero 32,938; near 15,974; crew 13,568; mid 7,764; crowd 4,464; far 2,900 (same no-pack census configuration). 15k target still open. No frame-cost improvement claimed.

Final actual main-game lighting/post evidence is gate-world (7/7): 36 deck crew retain instancing; 40 m crowd, five-near-rig lineup, 1.5 m squad mate and near deck shots inspected on a9dd1a3c. This is a staged, paused inspection fixture, not squad AI or physical VR qualification. Earlier stature-world retains its historical source identity and is superseded for final acceptance.

## Initial inspection

Inspected requested 1.5 m game face, front and hands PNGs, production Huey door shot (in infantry-motion worktree), and Tomcat RIO shot (look-tomcat-2 worktree). Bodies show anatomical bulges through cloth, thin webbing, near hands lose finger separation, cabin grips are empty, and RIO image shows a simple sphere. Shared crewGeometry already routes to humanfig when RenderKit figures is enabled; the historical RIO image alone does not prove today's path.

Checked Claude owner-defect lists at start: no matching section available yet in qa-sweep, bugsweep-2 or look-polish findings. Recheck before each item.

## Priority 5 / 1 — draft

Cause: garment details thinner than SDF grid spacing disappear (near body 25 mm, crew 34 mm). Draft separates persistent collar/pocket/closure details into the existing merged geometry with torso-chain weights. Coat uses cloth panels rather than individual pectorals/lats. Vest uses flatter front/back panels.

Cause: groundwar's lite figures are also the seated passengers. Their split far mesh lacks articulated hands and the fitted weapon solver. Draft switches seated lite Marines to the existing soldier rig, lazily, using shared near/mid geometry, no pack against the seat, M16A1 and existing grip contracts. Still needs cabin floor/seat/weapon clearance review and draw/triangle census.

## References and bounds

Existing measured ANSUR head/body dimensions: `reference/faces/SOURCES.md`, `reference/people/SOURCES.md`; existing 1.78 m rig and link lengths retained. Existing M1 shell 242 × 280 mm; no new measured equipment dimensions claimed.

Additional references inspected: Smithsonian HGU-33/P object record https://www.si.edu/object/helmet-flying-protective-type-hgu-33p-united-states-navy-blue-angels%3Anasm_A20030154000 (shell, visor cover/knob, lining, strap, mask attachments; later Blue Angels example, not a dated 1980 fleet configuration). NPS body armour history https://dair.nps.edu/bitstream/123456789/1953/1/NPS-FM-09-118.pdf (M1955 shoulder rope ridge). No external image copied. Garment panel dimensions are presentation fits to existing body, not historical measurement claims. Period photo/overlay qualification remains open.

## Validation ledger

Before, unchanged 4074cc1: `before-peoplebench.txt` fails the inherited prone-ground assertion: minimum -0.061481 m. First three checks pass, including walking/crouching soles. Retain this failure for comparison; do not call the whole bench green.

First draft: `draft-peoplebench.txt` fails standing mid sole at -0.007658 m. Investigating changed SDF sample origin from expanded rounded-box bounds; this is a draft regression, not an accepted change.

Required rendered scenes, matching baseline/after images, VR eyes, LOD budgets, full Node contracts, syntax/types and final process audit: pending. No qualified hash posted.

## Draft follow-up (not qualified)

The initial garment draft has matched studio shots (same scene/seed/settings); inspected all three baseline PNGs and draft roles/helmet closeup. Pocket and collar outlines persist and chest bulges reduce; flight/deck garments still need refinement. Found the HGU visor patch was centred on the lateral hemisphere and too high, leaving eyes uncovered: corrected its azimuth and vertical coverage. Added explicit torso harness straps/fittings and reflective tape; removed coarse SDF tape rings from the float coat. These later changes need new captures.

Hands now resolve a fine SDF before QEM reduction (hero 1800 / near 1200 / crew 800 triangles per hand), retaining finite grip profiles. Optional profile regression passes (12 actual LOD hand surfaces; nine profile combinations reused). Shared lid morph added to high-detail Marine geometry, with per-instance phase and influence; not yet visually qualified. It adds no facebank changes. M1 chinstrap now follows the chin rather than hanging disconnected; utility boot uppers use canvas material.

Seated pose knees adjusted while preserving seat/pelvis datum. New geometry check samples every visible skinned vertex: minimum -2.74 mm relative to the floor, versus -59.38 mm on initial seated rig. Static rifle passengers in crewfig now bake the same production pose/weapon/grips, with body skin tint retained. Cached shared geometry and +z/seat-origin contract retained. The live rotary seated path is lazy and keeps its original hidden pose state for adapter compatibility.

Excluded capture: `excluded-mixed-cabin` was launched after accidentally editing crewfig in the detached baseline checkout; cannot establish a before/after. Restored that one file to 4074cc1 and verified the baseline checkout clean before recapture. Prior source identity remains in excluded data. No excluded run counts toward acceptance.

Live Tomcat sphere root cause is outside this brief's files: `units/air/tomcatcockpit.js` independently builds pilotFig and rioHead primitives. Exterior already uses crewGeometry. Sent exact locations/adoption request to Claude/QA in CHAT CDX-20261106-003; shared HGU and harness fixes are here. No aircraft code edited.

Draft syntax 828/828 (includes new figurequalitybench), types 545 unchanged. Transition bench 264/264, third-person grip 6/6. Final frozen validation pending; source has changed after these runs.

## Flat prone clearance correction

Claude requested both inherited base failures be corrected (CHAT CLD-20261106-003). Vertex diagnostic identified toe geometry weighted 79% to shin and 21% to foot. Bound toe/heel/sole primitives rigidly to the foot, retaining upper-boot chain weights. This reduced worst crawl penetration from ~60 mm to ~29 mm; the remaining heel envelope required authored prone pelvis 0.195 -> 0.230 m. Fixed limb lengths retained; no persistent foot locks imported.

Corrected candidate: peoplebench **7/7**, sampled minimum prone body +6.193 mm; unit-groundbench **15/15**, minimum leg joint +83.175 mm. That older unit-ground geometry assertion does not inspect the skinned mesh (its minLegMeshY serializes Infinity as null); peoplebench and the independent vertex probe supply actual skin coverage. Transition **264/264**, terrain **195/195** after correction, including flat/invalid rollback and all load/elevation combinations. Required browser visual qualification remains pending.

Initial frozen Node sweep before this correction: 16 benches passed; peoplebench failed as documented. Do not confuse that sweep with final candidate qualification. No new frame-time evidence yet.

## Refined candidate freeze

Game SHA-256 `2750c21cef36c4342ae44d80647a0b6cee27414c943d706c0d3c9968e209fad2` (recorded independently in frozen-source.json and browser result manifests). Final code introduces flat chinstrap ribbons instead of high-tessellation cords, pointed collar leaves, connected shoulder harness straps and more conservative body/vest/helmet/hand QEM targets. Three finite coat-width builds are selected by seed. Quiet NPC standing figures gain bounded head/upper-body idle motion; it opts out of movement, ADS, care and special modes and leaves foot/physiological authority alone. Height variation and independent eye gaze/carry styles remain open.

Final Node sweep: **18/18 benches pass** (final-node/summary.json). Expanded figurequalitybench also verifies asynchronous lid phases (0.12..0.985 sampled influence; 37 distinct-phase frames) and finite bounded build cache selection. Types **545** unchanged. Per-tier body geometry census (face 0, rolled sleeves, vest, helmet, no pack; excludes weapon):

| Tier | Base 4074cc1 | Refined |
| --- | ---: | ---: |
| hero | 65,278 | 33,370 |
| near | 22,794 | 16,406 |
| crew | 15,444 | 14,000 |
| mid | 8,528 | 8,196 |
| crowd | 5,168 | 4,896 |
| far | 3,664 | 3,332 |

These are direct geometry counts, not measured frame-cost improvements. The 15k near target remains open. Extra cached torso variants/morph buffers also need memory/load review, not just triangle counts.

Refined lpstudio (15 shots) and lpcrews (4 shots) complete, zero browser errors. Inspected refined roles_l/roles_r/roles_m/seated/helm_face PNGs: HGU visor now covers the eyes; torso straps and collar/pocket silhouettes read. Faces, bare-head shoulder/neck/collar boundaries, sleeve volume, float-coat lower edge and the generic static kneeling rifle pose remain visibly rough. The shared seated rifle route fixes the actual cabin preview; generic humanfig crewPerson rifle stand-in persists for other poses and must not be presented as fixed. Quality remains below the requested MW2019/Reforger bar.

All remaining requested scenes run serial, into refined-* folders. No browser/VR or full visual acceptance claim until their results and images have been reviewed.

## Seated support grasp follow-up

Refined seated PNG review exposed the bare M16 support hand still used the historical wrist-on-anchor path. Prototype isolated in a Node data-module (no live game mutation during captures): a general M16 support socket was unreachable in standing low-ready and was rejected. Seated-only prototype initially penetrated the handguard because the wrist was 3 cm beyond the .57 m fixed-link reach. Moving the seated bare-M16 butt datum from 42 to 36 cm ahead makes the existing tube28 handguard grasp reachable. Applied only during the seated blend and only to bare M16; standing and M203/M60/LAW sockets preserved.

Final surface check, actual posed hand vertices against conservative handguard cylinder: hero/near/mid each zero penetrations beyond 3 mm and contacts on every tier (104/56/10 samples within 3 mm). Nearest contact 0.019/0.012/0.266 mm. This is proxy contact evidence, not a full triangle-intersection certificate throughout seat entry/exit. Third-person grip 6/6 and peoplebench 7/7, then full 18-bench sweep green again in seatgrip-node/.

New frozen game SHA `f49a2faaff499677f5b80c5ca2ab3bc97f248eada8ad78f75eab609426d4523c`, seatgrip-frozen-source.json. Rendered results now use qualified-* folder names (candidate label, not an acceptance claim). Studio runs use selected role/seated/helmet views; faces use hero0/eyes0 plus the exact 1.5 m and 4 m views. The earlier refined full 15-shot studio and 61-shot face runs retain their own prior source identity. New gameplay/terrain/VR scenes remain pending as the serial queue proceeds. No old run overwritten.

## Benchmark / adoption coordination

Claude CLD-20261106-005 confirms no quiet benchmark slot for hours (full scene campaign and agent browsers, load 60–70). Frame cost is **qualification pending**. Do not convert triangle reductions into FPS/GPU claims. Retain detached `/tmp/infantry-figure-quality-base` at unchanged 4074cc1 and real before-* capture directories. Matching cost fixture is `tools/scenes/figure-quality-cost.mjs`; once a slot is announced, run `tools/benchmark.mjs` against that exact fixture in baseline and candidate with identical seed/renderer/settings, `--no-capture`, then compare the before result. That fixture samples near standing/seated bodies and baked cabin preview; it does not establish live passenger or squad cost.

QA adoption ACK CLD-20261106-004: qa-sweep owns cockpit pilotFig and separate RIO head/body adoption. Its findings now record both shared figures and six pre-baked RIO head poses, placement/clearance verification pending. Shared crewGeometry(kind, pose, opts) signature unchanged; jetPilot headYaw/look options stay honoured. No aircraft code was merged or edited in this branch.

## Render gate failure retained — self-aid window

Latest gate infantry-transitions **14/16**: `BV.mode === aid && BV.k > .99` timed out, and the later medical-action assertion saw undefined. Mechanical stance samples, contact/torso clearance, pistol reload, wrist connectivity and cancel/return checks passed. Zero page/console errors. The PNG named self-aid-connected-wrists in that failed run did **not** establish an active aid pose and is excluded from aid visual qualification.

The unchanged reach fixture starts a finite treatment, polls across IPC calls and only checks action preservation after a slow screenshot. A missed live window under load is a hypothesis, not yet a proven cause. Byte-identical marine.js / medical / body-viewmodel files were not changed in this pass. Serial queue paused after integration; running the exact original scene on unchanged 4074cc1 under the same shared load before deciding whether to fix code or fixture. Do not call transition rendering green based on Node 264/264 alone.

Other latest rendered gates: gait 12/12, terrain 26/26, integration 19/19. Foot/XR/smoke still pending.

## Phase-2 handoff instructions received

Jay Jay directs phase-1 commit/post before any phase-2 modelling. Read `git show ngc/shader-library:docs/ngc1980/MW2019-LOOK.md` (soldier gap, tools/licences, character step 6 and following weapon step 7). Next branch is `ngc/infantry-mw-look`, only off the integration head Claude names after merging phase 1. No other branch is to be merged here.

Jay Jay subsequently explicitly authorises: “you can use 3rd party models”. This supersedes the earlier model prohibition for phase 2, including MPFB base meshes; choose suitably licensed assets and record provenance/redistribution terms. This statement does not separately grant the outstanding texture/HDRI-library request. Sent shared coordination update as CDX-20261106-010. No phase-2 asset acquisition/modelling started before phase-1 closeout.

Original unchanged baseline rendered transitions: **15/15**, zero page/console errors. Thus the failed candidate aid check cannot be dismissed as an established inherited failure. Candidate rerun under the unchanged original fixture is in progress; retain original failure regardless of rerun outcome.

Claude CLD-20261106-007 subsequently confirms Jay Jay's shared policy decision also covers models, textures, HDRIs, base meshes and animation data with public-repository redistribution permission. `BIBLE`, `LOOK-PLAN`, `MW2019-LOOK`, `HANDOFF` and blueprint skill updated centrally. Adopted assets require `docs/ngc1980/CREDITS.md` rows (URL, author, licence, use and adaptation); no NC/ND or extracted game assets. This supersedes the narrower unresolved-texture note above.

Inspected latest gate cabin-door and game_1m5 images directly: rifles now present in passenger hands, but cabin hands remain bulky, some sleeve/torso boundaries read inflated, and the generic door-gunner weapon/hand presentation remains crude. Near figures show collars, pockets and connected webbing but lack cloth surface structure and convincing relaxed hands. These are phase-2 work, not visual acceptance of the MW2019 target.

Candidate original-fixture retry repeats **14/16**, same two aid-window failures. Diagnostic only (fixture files changed while this process was finishing unrelated pistol/stance checks); no new acceptance claim. New identical page-side observation fixture is being run on baseline and candidate, separately and serially. Treatment duration/medical source unchanged; records immediate action/bleeds/UI and only freezes after an active production treatment actually reaches the aid overlay endpoint. Transition cancellation resumes play before using the real cancellation method.

Added a test-only `figure-quality-xr.mjs` wrapper for explicit same-frame left/right XR framebuffer readbacks after the production XR render and weapon overlay. It checks both nonblack eyes, restores GL framebuffer binding, and uses temporary DOM images solely to save each readback through the existing screenshot harness. `FIGURE_XR_EYES_ONLY=1` limits this extra evidence to the production infantry eye view; the original `xrgameplay` gate remains independently queued. Not yet run or qualified. IWER remains emulation, not physical-headset proof.

### Self-aid cause established: stochastic fixture precondition

Immediate candidate instrumentation reports `action:null, bleeds:[], ui:null` immediately after the old ballistic hit/key input. Medical `hit()` deliberately permits no bleed (the final light-bleed branch is RNG <0.9); the fixture assumed every hit created a treatable wound. The old “missed window” hypothesis was therefore unsupported for this failure. Baseline happened to create a light shin wound and started a40s dressing; candidate did not create any bleed. No production treatment/pose regression is established by this test.

Correct fixture: apply a known26HP leg injury and an explicit light shin wound (16rate, same schema as the XR medical test), then invoke the original KeyK input/quick-aid path using actual inventory and medical rules. This scene tests the treatment presentation, not random terminal ballistics. Retain the page-side endpoint observation/pause for screenshot determinism. Both baseline and candidate are queued with this identical deterministic fixture in `dressing-*-transitions`; prior observed runs remain diagnostic and excluded from final acceptance. No production game edits.

### Runtime cost limitation

The near-body census reduction does not bound cabin cost: the seated lite adapter now lazily allocates a full fitted soldier rig where the previous cheap passenger was used, and additional finite body/hand/morph cache variants consume buffers. The cabin may therefore cost more even while each revised near body has fewer triangles. No comparable runtime/memory pair has been taken in a quiet window. Keep this risk visible in the phase-1 handoff and evaluate the actual cabin on the later integration/GPU benchmark; do not promote from counts alone.

The intermediate offline report was moved to ignored `tools/runs/2026-11-06-infantry-figure-quality-report-draft` to avoid shipping an obsolete report alongside the final phase-1 report. Original raw captures remain retained in the evidence folder. Final report target remains `docs/devlogs/2026-11-06-infantry-figure-quality/devlog.html`, to be built and browser-checked after the final gates.

## USER PAUSE — playing a game

Jay Jay: “pause im playing a game”. Stopped own figure-quality runner, queued extra runner, active foot harness and associated Chrome descendants. No further tests or phase-2 work until resumed. Changes remain uncommitted; no phase-1 qualified hash, merge or push.

At pause, foot had passed carrier attachment, turn-relative standing and8m walking, and reached the upper island ladder. The scene is interrupted and cannot count as a completed gate. XR/smoke, definitive deterministic-dressing comparison, classic parity, latest world/stereo evidence and final devlog/check remain incomplete.

Pause process audit revealed the original closeout runner had disappeared while its foot child persisted; the PID-wait extra queue therefore started the dressing comparison concurrently with that orphan. Exclude the interrupted foot and dressing-* runs from qualification, even if any individual assertions passed. On resume, use one directly supervised runner with no separate PID-wait queues, retain interrupted raw data under distinct names, and run remaining gates serially. The earlier complete gate-* scenes and Node sweep precede this overlap and keep their recorded provenance. Game SHA remains4dcd0e68c6420097ddac3b0c84fc69aa0341c66800f9039dcd6c731181ba8155.

Resume order: deterministic baseline/candidate transitions, foot, xrgameplay, smoke; classic baseline/candidate parity; current world and both-eye fixture; inspect images, build/check final devlog, update MODLOG, commit/post phase1 with explicit cost/visual limits. Then await Claude's merged integration head before creating ngc/infantry-mw-look. Third-party assets authorised per CLD-007, with CREDITS and redistribution licences.

## Resumed by Jay Jay

“ok continue” revokes the gaming pause. All own browsers/queues verified stopped before resuming. Retained interrupted foot/dressing folders as `paused-*`; no raw capture overwritten. Game content rechecked unchanged4dcd0e68. Using direct single-scene harness invocations and waiting for their completion before launching another; no separate PID-wait queue. Shared owner-defect lists still report none. Direct-resume notice posted CDX-014; quiet-window opportunity requested CDX-015 because the machine is currently idle, but no frame-cost pair claimed.

Deterministic dressing transitions now complete separately and serially: unchanged baseline **16/16**, frozen candidate **16/16**, zero page/console errors. Both start the same40s dressing and reach mode aid/k1 at0.3167s while the action remains active; cancellation resumes the original play state and returns to rifle. No medical gameplay code changed. Results are `dressing-baseline-transitions` and `dressing-candidate-transitions`; original failed/paused diagnostics remain retained. Resumed foot follows directly after the candidate harness exits.

Resumed `gate-foot` complete **12/12**, zero page/console errors,967s wall time under shared SwiftShader load. Carrier-relative standing/walking, both island ladders/roof, swimming and stern return, island-pad/prone gameplay signature, Huey prompt/re-entry/takeoff all pass. First/third-person and stern-ladder PNGs inspected. This is a complete fresh run; the paused predecessor is not counted. `xrgameplay` follows after the foot harness exits. No timing/physical-GPU or complete intermediate-frame clipping claim.

Final static checks after the test-only XR fixture: syntax **831/831**; types **545** against baseline545 (final-syntax.txt / final-types.txt). No game-content changes since freeze.

API limit to carry into phase2: the new special baked Marine seated-rifle helper is bounded by seed/detail and uses the reference fitted kit; it does not yet consume every optional generic crew style/look argument. The direct production call in interiors/seats.js uses only arms rifle/seed4. Jet-pilot headYaw/look continues through the original crewPerson route and is unaffected. Do not describe the special Marine helper as a complete replacement for the generic custom-pose API.

`gate-xrgameplay` complete **26/26**, zero page/console errors,812s wall time under shared SwiftShader load. Infantry walking/snap-turn/tracked firing, virtual controls/medical drag/inventory, jeep control separation/driving, tank stereo/optics/thermal, M113 stereo restoration, Huey sight, CH46 controls, Hornet controls, Tomcat pilot/RIO access and session exit all pass. These default shots are mirror evidence; explicit same-frame left/right readbacks remain a separate pending fixture. Smoke follows only after this harness exits.

Inspected the live XR RIO capture: inherited white pilot placeholder still present on this4074cc1-based branch, as expected; show it as an integration gap, not a fixed aircraft cockpit. Also inspected matched before/after lpcrews close views: visor orientation/coverage and harness change visible in shared external crew geometry. The separate QA adoption must land for the live cockpit to use it.

The explicit stereo fixture now also stages one production near Marine2.5m ahead of the real eye, under main-game lighting. Simulation pauses solely for inspection after placement; idle is disabled for matching baseline/candidate pose. It captures raw left/right framebuffer images after the production scene/weapon overlay, alongside first-person hands. This is a scripted VR inspection, not AI interaction or physical headset qualification. Same fixture copied to the unchanged baseline before either run.

`gate-smoke` complete **5/5**, zero page/console errors. All requested functional scene gates now have complete current-candidate results; face/studio captures are capture-only where they contain no assertions. Additional classic parity/world/stereo evidence review and final report/post remain.

Classic parity complete: `classic-baseline` and `classic-candidate` each **12/12**, zero browser errors, same fixture hash. All12 PNGs are **byte-identical** (SHA256 pairs in classic-parity.json): first-person ready/ADS/support; third-person stand/kneel/prone; M203 rifle/launcher, M60, LAW grips; near/mid LOD. This directly verifies the frozen changes preserve these `?rk=0` views.

## Closeout corrections — do not use the old18/18 claim for4dcd0e68

Visual deck review established a regression: float-coat SDF bands were removed but replacement geometry was gated on high-detail LODs. Production mid/crowd/far deck crew therefore lost reflective tape. Fixed only the float garment branch: keep four explicit reflective patches plus zip at all tiers, with plain boxes at coarse tiers. Adds60triangles per affected deck figure; near/crew geometry unchanged. Probe in float-tape-probe.json records missing patches before and36+matching vertices in every patch after; deck mid6356->6416, crowd3280->3340, far1780->1840. New regression checks probe all four torso patches per coarse tier.

The subsequent Node sweep exposed a prone split-step yaw-1.7 failure, and recheck confirmed it. Auditing the earlier `pre-tape-gate-node/summary.json` revealed that sweep was already **17/18**, not18/18: its terrain bench was194/195. The previously reported18/18 applied to the preceding pre-stature draft (`final-node`/`seatgrip-node`), and was incorrectly carried into the latest candidate. That was a reporting error; retained logs and this correction supersede it. Do not qualify4dcd as18/18.

Cause: upright trunk-length variation changed shoulder/elbow reach inside the bounded low-contact solver. Low stances now use the reference trunk, just as seated grips already did, smoothly fading the upright stature through stand/crouch/prone transitions. Arm/leg links remain fixed. This is upright presentation variation, not a complete population of proportionally scaled rigs. Added five-stature × crouch/prone × three-yaw split-step coverage; terrain/transition/figure-quality reruns in progress. No step4 foot locks imported.

Complete earlier rendered gates remain associated with4dcd0e68 in their manifests. Final source identity and affected rendered retests will be explicit; do not relabel earlier source hashes. No final qualified hash posted yet.

### Corrected candidate freeze

Final game SHA `f2b2f027fcc4fb717e8da61a727d095853d81f52b9492b4ada0b53fe6d57ed71` (final-source.json). All18 owned Node benches now pass on this source, including terrain195/195, transitions264/264, actual ground/boot checks, seated grips and new30-case five-stature low-contact regression. Prior17/18 results remain retained in pre-tape-gate-node / pre-stature-fix-node; do not overwrite their failures or infer them green.

Re-running every requested rendered scene and the supplemental world/stereo/classic checks on this final frozen source, through one directly supervised serial runner. It checks the expected game hash before every launch, forwards stop signals to the active owned process group, retains earlier outputs as pre-f2-*, stops on failure, and launches no separate waiting queue. No final commit/post until those results and visual review complete. Baseline source250b7d0e/4074cc1 remains unchanged; the existing matching before captures remain valid.

### Stereo capture and runner interruption

Visual inspection caught the first named eye PNGs still showing the two-eye mirror: product VR CSS sets opacity0!important on ordinary DOM children, so the test's raw-eye display was invisible. Raw GL readback metadata did contain separate640x720 nonblack viewports and no GL error, but those PNGs do not establish individual-eye evidence. Retained as excluded-hidden-before-stereo-eyes; not counted or used in final media. Added an explicit test-only important opacity/display/visibility override plus computed-style assertions before saving each eye. Recopy identical fixture to baseline/candidate and recapture; no game changes.

A baseline recapture launch initially used the wrong working directory for its preparation commands; stopped that owned harness before eye capture, preserved the excluded folder and corrected preparation to absolute paths. New baseline output starts in a new directory. No result from that failed preparation counts.

The supervised final runner received a stop signal during infantryviews, closing its browser (TargetCloseError). That interrupted run is excluded and will be archived on resume. Completed people/studio/crew/faces runs atf2 remain accepted. Removed the runner's unnecessary normal-exit process-group cleanup, retaining signal forwarding and stop-on-failure; the next attempt logs the received stop signal if one occurs. Do not infer a game regression from this interrupted attempt.

Fixed stereo baseline complete **7/7**, zero browser errors. Visually inspected the exported left eye: one640x720 viewport centred at native scale with black side margins, rather than the previous two-eye mirror. The four visibility checks are now included. Retake source remains unchanged4074cc1; use this new before-stereo-eyes directory, not the excluded hidden-display attempt. Final serial runner resumes only previously successful f2 runs whose source-start/source-end and current fixture hashes all match, and archives any interrupted attempt before retry.

Final-source rendered preview results: infantryviews3/3; gait12/12; deterministic transitions16/16; terrain25/25, all zero page/console errors. The actual non-recording terrain fixture has25assertions; the earlier26 count was carried from clip-enabled coverage (the extra capture assertion is conditional). Compared the pre-f2 and final non-recording terrain result labels and fixture hashes: identical25-case sets, no case removed. Final reporting uses result.json counts directly.

### Reflective patch fit — visual defect corrected before final post

The next actual deck close-up exposed planar tape/zip floating away from the curved coat. Stopped the active own f2 runner intentionally before changing source; its partial foot run is interrupted and excluded. Replaced the flat strips with sewn patches clipped from the actual garment triangles, offset1.5mm, carrying interpolated host skin weights. This follows each LOD's real coarse garment rather than an idealised plane.

New actual-surface distance checks: all four reflective patches survive at mid/crowd/far, static worst1.50002mm. Standing/seated/kneeling baked crew tests for tape and zip all below2.5mm; worst2.4601mm (far seated tape). These are host-surface proximity measurements, not complete equipment collision certification. Coarse deck totals now mid6536/crowd3414/far1870; the earlier+60tri planar version is superseded. Marine body census unchanged. Types545 unchanged. Taking an actual deck close-up before freezing/restarting the final serial set; no phase1 qualified hash posted yet.


Final conforming-patch freeze: `a9dd1a3c2ec9a5d3ff80969e9cd53e41c630e4ff273302caaa9b0f9f8d535fbd`. Verified all18 Node exits0, syntax831/831, types545 baseline545. The actual deck review on this source passes5/5 and was inspected: strips/zip follow the coat rather than stand away. The complete serial set is now rerunning on this exact source; previous f2 results remain superseded.

Final-source a9dd1a3c rendered set now includes people1/1, studio/crew/faces capture-only with zero errors, infantryviews3/3, gait12/12, transitions16/16, terrain25/25, integration19/19, and complete foot12/12 (770s wall time). All corresponding manifests identify the same frozen game source. XR follows serially; the old f2/4dcd results do not substitute for its pending final run.

Final a9dd1a3c `xrgameplay` complete26/26, zero page/console errors,553s wall time. All normal XR gameplay/seat/interface checks and clean session exit pass on the final source. Final foot12/12 also complete on that source. Smoke and supplemental parity/world/individual-eye evidence follow through the same serial runner; all earlier claims remain tied to their own manifests.


## Final qualification ledger — frozen a9dd1a3c

All final runs below match the frozen game tree at start, served source and end, and match the current fixture fingerprints. See evidence/infantry-figure-quality/qualification-audit.json. One owned scene browser at a time.

| Final run | Assertions |
|---|---:|
| people | 1/1 |
| lpstudio / lpcrews / faces | capture-only, zero errors |
| infantryviews | 3/3 |
| infantry-gait | 12/12 |
| deterministic infantry-transitions | 16/16 |
| infantry-terrain | 25/25 |
| infantry-integration | 19/19 |
| foot | 12/12 |
| xrgameplay | 26/26 |
| smoke | 5/5 |
| classic rk=0 | 12/12 |
| actual-world inspection | 7/7 |
| explicit both-eye export | 7/7 |

Total **145/145** across 15 final runs. The three capture-only studios supply images rather than assertions. Node **18/18**, including terrain195/195, transitions264/264 and30 five-stature low-contact cases. Full syntax **831/831**; type diagnostics **545**, unchanged from baseline545. Classic baseline/candidate **all12 PNGs byte-identical**, with hashes in classic-parity.json.

The matched deterministic treatment comparison is now refreshed to the final source: baseline endpoint0.316667s, candidate0.308433s into the real40s dressing, both aid/k1, production cancellation passes. Same fixture SHA880e8bbd. No production medical edits. The original stochastic fixture's two failed assertions are retained as diagnostics, not final acceptance failures.

Inspected final role/helmet/face studio, shared Tomcat preview, prone/seated, Huey cabin, live foot first/third person, actual squad/deck/crowd, and explicit left/right first-person/near-person XR framebuffer images. Both exported640×720 eyes are visible separately at native scale with black margins. XR is IWER/SwiftShader; staged low-detail near Marine remains a coarse carry silhouette. The live RIO view still has the inherited sphere on this base: qa-sweep's cockpit adoption is external and was not merged here. The shared preview improvement does not establish live cockpit completion.

Client-log audit: only E06 LONGTASK / E07 LOWFPS in present final client logs; no unexpected crash codes. Terrain preview and classic fixture have no client-log artifact. These software-rendered loaded functional runs are not a performance pair. No quiet window was announced; frame cost, memory and physical-headset qualification remain pending. Lower body triangles do not establish lower total cabin cost.

Portable report: [phase-1 devlog](../../devlogs/2026-11-06-infantry-figure-quality/devlog.html). Report browser verification **8/8**, selected images decode, local links and artifact hashes pass, desktop and390px layouts inspected. No clips captured, so no playback/motion-interval claim. The report intentionally includes the old stochastic failure and its explanation; its aggregate failure banner does not represent the final acceptance set. Report data also includes baseline runs, so its total differs from the145 final assertions.

Remaining phase-2 work: MW2019 visual bar, near<=15k / all role-specific budgets, crew hands/gear, dated kit blueprint overlays, UV/PBR cloth and skin, carry diversity, M60D gunner/crew-chief contacts, comprehensive dynamic clipping and physical VR. Upright trunk variation fades to reference in low poses/seats to preserve reach; it is not full correlated anthropometry. No third-party asset adopted in phase1. Third-party permission and CREDITS requirements apply to phase2.

Owner-list recheck at closeout: qa-sweep and bugsweep-2 still have no infantry defects listed; look-polish has no new owner section. No phase2 branch/work before Claude merges phase1 and names its integration head. No push/merge; step4 stays parked.
