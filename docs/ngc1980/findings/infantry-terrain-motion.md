# Infantry terrain contact — 2026-11-02

## Finding: standing boots need separate surface heights

### Evidence

The completed infantry merge used the actor root's flat plane for both standing boots. In the unchanged inspection fixture on parent `eec9ee3661c0c6e97dfafc993ad215c4adfa4e9c`, the 35% cross-slope and 18 cm split step fail the sole-clearance assertions. The current version passes those checks, and the production range's hill supplies fitted contacts to the player's actual skeleton. The parent comparison retains the same model, fixture, camera, seed, viewport and browser. It is a functional/visual comparison; no timing samples were taken.

### Cause

A shared root height cannot put both boots on a cross-slope or different step levels. Raising the whole body to clear the higher boot leaves the other suspended. The existing root-plane correction after posing would also undo a downward terrain correction.

### Action

`poseSkeleton(sk, pose, dt, sampleHeight)` accepts an optional world-space `(x, z) => height` callback. The existing standing leg solver now samples each foot separately, fits its orientation to the local surface, tests all four sole corners, and adjusts the pelvis only as required by leg reach. Terrain correction remains before the special-pose cache. The final root-plane lift is skipped when it would undo a valid terrain fit.

The Marine host calls the existing `GR.floor(x, z, S.pos.y, .32)` so it selects the actual nearby terrain, floor or moving-deck layer. The firing range passes its existing height function. Only the visible player figure receives these host queries; crowd instancing and AI figure construction are unchanged. Bodies, heads, camouflage, hands, weapon fits and RenderKit materials are retained. A content audit confirms 20 model, hand, weapon, material, crowd and rendering-host modules are byte-identical to the parent; only the poser, two player call sites and new validation fixtures change.

Nine height queries per foot cover the centre, two local slope axes and the rotated sole corners. Valid corrections are bounded to **32 cm** from the root plane and a gradient of **0.75** (about 37 degrees). These are conservative implementation limits, not measured human capabilities. Missing, non-finite or unreachable samples retain the old foot pose. Flat samples preserve every bone transform exactly. The interface assumes an upright actor root, as used by the current player hosts.

The existing gait still determines support, swing and clearance. This change does not alter movement speed, collision, eye height, hitbox ownership, stamina, stance duration or action timing. `sk.state.footContacts` records active/fitted state, support, lift and world ankle targets for inspection; records become inactive when a special pose bypasses fitting.

## Finding: standing contact is a bounded first increment

### Evidence

An initial step fixture at the third heading pointed away from its world-aligned step, so its expected fitted-contact count failed despite clear soles. Aligning the fixture step with each test heading corrects that coverage error; the game code was unchanged. Its original diagnostic log remains.

The terrain bench sweeps cross-slopes, uphill/downhill ground and an 18 cm step at three headings, retaining world ankle targets and sampled sole gaps. All 35 contracts pass. At the tested steady walking speed of 1.52 m/s on constant-heading planar slopes, support drift stays below 0.001 m per sample, sampled soles clear by approximately 0.004 m, and segment length error stays below 1e-6 m. Invalid/flat/out-of-range floors preserve the fallback exactly; airborne, seated, ladder, swimming, down, crouched and prone poses issue no terrain queries.

### Cause

Ground contact is one part of movement weight. The current solver has no persistent planted-foot anchor through changing heading/speed, and the existing authored crouch/prone and ladder poses have different contact requirements. Applying the standing solve to them would erase their poses.

### Action

Keep this increment limited to standing terrain contact and its blend weight. Preserve existing special poses and report their limitations. Carrier inclined stairs can use the floor callback when the actor remains walking; vertical ladder rung IK remains open. This is not a sandbag vault, collision step-up implementation, new momentum model or finished movement-quality pass.

The controlled stand–prone–stand clip uses the production soldier's existing stance requests and timings. The capture fixture sends each stance as an edge event: repeatedly requesting prone would toggle it back to standing. An initial fixture with repeated requests failed its completed-prone assertion and is retained as a fixture diagnostic. An earlier frame-count-driven preview is also retained as diagnostic media; its slow encoded interval did not establish the full cycle.

## Validation and visual review

The existing prone-to-standing blend still sweeps the feet below the floor. Rendered-frame traces measure a lowest sampled sole gap of **-0.4868 m** here and **-0.4863 m** on the parent at comparable points in the rise. Both cycles reach prone and return to standing, but the intermediate pose is not visually acceptable. Flat-sample bone parity and the paired parent capture identify this as inherited choreography, not a completed terrain-transition fix. The clip remains visible evidence of that limit. A follow-up should author the tucked-leg/knee/torso contact sequence rather than lifting the entire prone body to hide the feet.

The range hill image proves the live production hook is exercised, but its rear gameplay camera crops the boots. Use the controlled slope/step close-ups and contact traces for contact evidence, rather than that crop alone. The preview ground has simple lighting without contact shadows; numerical clearance is more precise than its visual depth cues.

<!-- TERRAIN-VALIDATION-START -->
Current game SHA-256: `656c874a7adb78a4a47ef38a84aa1ba7b21b9cad94f13dd6ff8c4fe611aba185`. Base `eec9ee3661c0c6e97dfafc993ad215c4adfa4e9c` (completed `ee09aa5` gameplay merge plus devlog); own branch/worktree `ngc/infantry-terrain-motion` at `/home/jayjay/thrust-zarch-infantry-motion`.

Node: **terrain 35 + infantry 90 + animation 55 + host 9 + motion 38 + presentation 33 = 260 assertions**. Syntax **805/805**; types **553** against unchanged baseline **553**. [Logs and traces](../evidence/infantry-terrain-motion/node/results.json).

| Scene | Result | Runtime errors |
| --- | ---: | ---: |
| terrain-current | 8/8 | 0 |
| terrain-baseline | 5/8 (retained failure) | 0 |
| integration | 19/19 | 0 |
| xrgameplay | 26/26 | 0 |
| foot | 3/4 (deadline interrupted) | 1 |
| classic | 12/12 | 0 |
| views | 3/3 | 0 |
| hands | 0/0 | 0 |
| gait | 12/12 | 0 |
| xr | Deferred | — |

Current acceptance totals **80 browser assertions**. Capture-only hands has no behavioral assertions. The parent terrain run deliberately fails missing contact/hook checks; the separate earlier input fixture fails its completed-prone assertion. Neither is labelled current acceptance. Classic fixed-image parity: **12/12 byte-identical** to the completed parent merge. No timings were sampled.

[Portable report](../../devlogs/2026-11-02-infantry-terrain/devlog.html), [validation](../evidence/infantry-terrain-motion/validation.json), [contact CSV](../evidence/infantry-terrain-motion/node/contact-traces.csv), [stance trace](../evidence/infantry-terrain-motion/stance-traces.json).
<!-- TERRAIN-VALIDATION-END -->

## Remaining work

- Terrain fitting at sprint speed and changing heading/speed; persistent planted feet through acceleration, turns and changing support; crouch/prone terrain fitting; vertical ladder rung targets; steep/unsupported terrain and sloped-root handling.
- Sandbag/low-wall vaults, obstacle clearance in doorways, and the remaining movement-weight improvements requested in [INFANTRY_NEXT](../INFANTRY_NEXT.md). Existing momentum, stamina, stance timing and body lean remain the starting point.
- Visible stance-transition, procedural hand/contact, cabin seating, close head/wrist and inherited third-person post-overlay defects from the [merge findings](infantry-fidelity.md). A passing endpoint check does not certify the transition image.
- Isolated timing, native GPU performance, physical-headset comfort, sustained large squads, live transport seating and unscripted missions. Shared-load software-renderer captures do not establish smooth frame delivery.

The quality goals remain Modern Warfare (2019) for animation smoothness and high-fidelity realistic graphics, and Arma Reforger for movement weight and squad behavior, with 1980 USMC authenticity. This increment does not meet that full bar.

## Next movement pass: use the existing authorities

The code review found existing behavior worth retaining: `soldier.js` already scales acceleration/braking with load, times stance changes and blocks firing during them, uses stamina to limit sprint speed, drives exertion/breathing, and eases lean. `soldiermodel.js` already rolls the spine/chest with lean. These are starting points to tune and verify, rather than systems to duplicate. Weapon lowering currently responds to sprint/swimming; wall/doorway clearance is still a missing input. The highest visible transition issue is the prone-rise leg sweep documented above. Its next pass needs intermediate contact constraints and matched clips, not another endpoint-only check.

The portable report passes [10/10 offline checks](../evidence/infantry-terrain-motion/report-review/result.json), including both clips playing/seeking, images, internal links and desktop/390 px layout. [Visual observations](../evidence/infantry-terrain-motion/visual-review.json) distinguish inspected media from retained raw captures. The [process audit](../evidence/infantry-terrain-motion/process-audit.json) records no remaining owned test processes.
