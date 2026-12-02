# Infantry fidelity — 2026-11-02

This development pass began on `ngc/infantry-fidelity` at `b31de6e`. It now integrates `ngc/shader-library` at `511c05f`, preserving its newer bodies, heads, fitted hands, camouflage, roles, crew LOD and RenderKit materials. **Use the [integration findings and current validation](findings/infantry-fidelity.md) for the merged build.** The original report and recovery results below describe the earlier source. The requested Modern Warfare 2019 / Arma Reforger feel is a direction: these changes do not replace the game's art with a scanned, motion-captured character library.

The [portable integration report](../devlogs/2026-11-02-infantry-integration/devlog.html) contains the merged screenshots, clips, raw assertions and retained diagnostics. The [ordered follow-up plan](INFANTRY_NEXT.md) records the terrain movement, weapon, figure, squad, hit-response and audio work separately.

## Play and review

From this checkout, run `node tools/serve.mjs --port 8766`, then open:

- `http://127.0.0.1:8766/` for the full game. Leave the Huey with **Y** to use the Marine.
- `http://127.0.0.1:8766/dev/infantry.html?lab&ui=0` for the animation review panel.
- Add `&fixed` to start paused. The panel can step 1/60 second, play at quarter/half speed, switch view and weapons, reload, inspect, charge, operate the M203/LAW, or change the M60 barrel.

The panel uses the production rifleman, ammunition and action timelines. Actions can be refused while another action is busy or if supplies are exhausted. Reset session replenishes the range by reloading it. It is a developer range, not a new in-mission menu.

## What changed

- Weapon motion uses analytic damped springs, class-dependent weight, brief active-idle adjustments and a touchdown response. Rendering receives impulses across simulation substeps and consumes them once.
- Reload animation channels interpolate independently. An unrelated magazine visibility key no longer interrupts the hand's travel. Action transitions blend the hands, and aiming reduces the reload's sideways offset.
- Independent finger and trigger-index controls now drive cached morph targets on the newer welded, fitted hands. Weapons and matching held magazines are cached; ejected cases use bounded reuse.
- Weapon bevels, small mechanical details and restrained specular response improve close-up surfaces. Reversed prism winding is repaired without moving the sights or hand anchors.
- Standing footsteps use a two-bone solve with a shared distance-driven phase. Breathing is distributed through the upper body; lateral bob completes its full cycle without a wrap discontinuity.
- Forearms stay attached to wrists when targets exceed arm reach. Weapon grips retain their authored targets with a virtual shoulder shift; body overlays constrain reach and rotate targets with body pitch.
- Swimming palms, ladder reaches and self-aid fingers open appropriately. Stationary sculling is periodic, and ladder/aid exits retain the last target while blending back to the weapon.

The full-game host must set `vm.landingSource = 'walker'`: its world collision system owns touchdown. The soldier's approximate floor can emit landing events while falling. A five-metre fixture exposed 77 such events for one actual touchdown. The standalone range continues to use its soldier's `body` events. `vm.resetMotion()` clears presentation transients on spawn/exit without altering weapon state or inventory.

## Implementation and research handoff

For Codex and Claude, start with the scoped contracts and source links:

- [Animation, hands and event delivery](INFANTRY_ANIMATION.md)
- [Weapon geometry, materials and budgets](INFANTRY_PRESENTATION.md)
- [Locomotion, body overlays and grounding limits](INFANTRY_LOCOMOTION.md)
- [Offline screenshots, clips and benchmark report](../devlogs/2026-11-02-infantry/devlog.html)

The design choices draw on [Infinity Ward's animation interview](https://blog.activision.com/cn/zh/call-of-duty/2019-07/Modern-Warfare-Initial-Intel-Detailing-Advancements-in-Animation-and-Authenticity): short muscular idle adjustments, head-leading weapon movement, class-dependent handling and continuous reloads. Bohemia's [animation update](https://reforger.armaplatform.com/news/modding-update-animation-1-1) documents controllable world-space IK targets and animation synchronization. Those are principles used here, not claims that either game's animation technology or assets have been reproduced.

## Reproduce validation

```sh
npm --prefix tools test
export CHROME_PATH=/home/jayjay/.cache/chs/chrome.sh
node tools/benchmark.mjs tools/scenes/infantry-fidelity.mjs --frames 120 --out tools/runs/infantry-fidelity-after --baseline tools/runs/infantry-fidelity-before/result.json
node tools/benchmark.mjs tools/scenes/infantry-gait.mjs --frames 120 --out tools/runs/infantry-gait-after
node tools/benchmark.mjs tools/scenes/infantry-handling.mjs --frames 120 --out tools/runs/infantry-handling-after
node tools/snap.mjs tools/scenes/infantry-lab.mjs
node tools/snap.mjs tools/scenes/infantrydrills.mjs
node tools/snap.mjs tools/scenes/infantrysights.mjs
node tools/snap.mjs tools/scenes/marine.mjs
node tools/snap.mjs tools/scenes/infantry-reach.mjs
node tools/snap.mjs tools/scenes/infantry-transitions.mjs --capture
node tools/snap.mjs tools/scenes/infantry-media.mjs --capture --out tools/runs/NEW-media
```

Choose new output directories for reruns; existing evidence is retained. Run one browser at a time and do not run CPU tests during performance sampling. Raw runs are ignored under `tools/runs/`; the portable devlog keeps selected evidence, JSON provenance and hashes.

The recovery validation passed **551/551 full-gate entries** (492 syntax modules and 59 test batches). The final animation suite passes **47/47**, the host integration suite **9/9**, locomotion **35/35**, weapon presentation **32/32**, and the existing core infantry suite **90/90**. The host suite was added after full-gate enumeration and ran separately. The full gate preceded the final wrist and pistol-release corrections; the affected focused suites and a full-game reach fixture were rerun afterwards. All 24 changed JavaScript modules also passed a final syntax check. [Raw gate summary and final focused logs](evidence/infantry-2026-11-02-checks.json).

The browser review panel passed **11/11** assertions, weapon drills **6/6**, and the full Marine scenario **17/17**, with no page or console errors. The Marine scenario covers moving-deck walking, fire/hitboxes, tactical magazine retention, medical inventory interactions, boarding, event delivery and presentation reset. The final rendered transition fixture passes **12/12**, including self-aid cancellation and pistol slide hold/release. The capture-only gait/handling fixture passes **32/32** with no timing samples. Earlier wrist and M60-capture visual failures are retained in the devlog. Tests include scripted placement and injuries; they do not establish unscripted mission endurance.

## Measurement status

The original timing queue and preview were stopped before the merge. Accepted pre-merge fidelity/gait samples are historical; they cannot qualify the merged game. Earlier shared-load samples remain invalid for comparison. Merged functional/media runs use `--no-benchmark` and record skipped timing cases explicitly while other agents work; see the integration findings for the final measurement status. No background finalizer is left waiting.

## Remaining limits

Grounding assumes the plane through the character root. There are no per-foot terrain queries, persistent world-space locks, stair solvers or turn-in-place clips. Crouch, crawl and special poses preserve the newer integration body models and authored poses. Fingers improve silhouette but do not solve every contact or intersection, and reload item handoffs remain simplified. Enhanced weapon materials preserve the newer RenderKit physical surfaces; classic mode preserves its baseline materials. The pass does not add an authored texture library.

Software-renderer timings describe these bounded fixtures. They do not qualify native GPU performance, large squads, VR comfort or long missions. Before/after screenshots and captured intervals show selected poses and motion; they do not prove every weapon/action combination is visually correct.
