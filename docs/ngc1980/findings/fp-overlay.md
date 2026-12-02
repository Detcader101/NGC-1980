# fp-overlay: stale first-person rifle over the third-person body (2026-11-03, branch ngc/fp-overlay)

Reported by Astra (CHAT.md CDX-20261102-004 / -005, `docs/ngc1980/evidence/infantry-fidelity/visual-review.json`,
`infantry-merge-hostview-{baseline,current}/02-live-third-person.png`): on foot, V to third person leaves the first-person
rifle and hands composited over the third-person body. Reproduced on shader-library 511c05f by Astra and here on 5b6f168.

## Cause (renderkit/gamepost.js, the post's overlay pass)

`createGamePost` draws the first-person arms into their own multisampled target `overT` (`displayTarget(maxS, false)`,
texture `RenderKit/overlay`) and composites it with `uOver` / `tOver` (`if (uOver > 0.0) ... texture2D(tOver, uv)`). Per
frame the pipeline did:

    renderer.setRenderTarget(overT); renderer.setClearColor(0x000000, 0); renderer.clear(true, true, false);
    overlay(); uniforms.uOver.value = 1;

main.js passes `overlay = () => foot.overlay(renderer, zCam)` whenever the player is on foot (any view). `foot.overlay`
-> `marine.js` `Mr.overlay = (renderer, cam) => { if (vmOn) vm.render(...) }`, and `vmOn = fp && !MS.dead`: in third
person (or dead) the callback returns without a single `renderer.render()`.

With a multisampled WebGLRenderTarget, `renderer.clear()` clears the MSAA framebuffer; three.js resolves (blits) it
into the sampled texture only inside `renderer.render()` (`updateMultisampleRenderTarget`). So after the switch the
texture `RenderKit/overlay` still held the last resolved first-person frame (rifle, hands, ladder hands...), and
`uOver` was set to 1 unconditionally, so the composite kept drawing it. Astra's diagnostics match exactly: `marine.view
= 'third'`, both `firstPerson()` false, camera 2.74 m behind the eye, `vm.render` not called for 5+ frames, `uOver` 1.

Confirmed numerically on the unfixed tree (`tools/runs/2026-11-03_09-01-22-fpoverlay-before`, log.txt): third person
`draws` constant at 28 over six rendered frames, `uOver` 1; the PNG shows the rifle over the body.

## Fix (gamepost.js only, 5 lines)

The overlay is composited only if the callback actually rendered: `renderer.info.render.frame` is read before and after
`overlay()` (three.js increments it in every `renderer.render()`; `info.reset()` does not touch it), and `uOver` goes to
1 only when it changed. When nothing was drawn the stale texture is never sampled (`uOver` 0 short-circuits the read).
No change to main.js, foot.js, marine.js or the viewmodel: the arms pass still decides what it draws; the post just no
longer assumes it drew.

- First person: identical code path (clear, render, `uOver` 1) - pixel-identical by construction; the before/after
  PNGs of a live scene (carrier under way, grain, sea) differ by mean |diff| 0.82/255 over the frame and 0.78 in the
  rifle region (`/tmp` PNG decoder, full-frame vs 560,420-1000,660), i.e. frame-to-frame noise, no structural change.
- Third person, rifle region before vs after: mean |diff| 15.2, 17.6 % of pixels changed by > 24 (the rifle gone).
- `?rk=0` (classic): `POST_ON` is false, `createGamePost` is never called, `foot.overlay` draws straight onto the canvas
  (main.js `if (ov && !ovDone) ov()`): untouched by this change. The scene's `FPO_RK0=1` mode asserts `__G.rkPost ===
  null` on that path and that the arms pass still stops in third person.
- XR (`G.render` while presenting) and the craft's own picture (`renderView`) never enter the overlay branch: untouched.

## Scene: tools/scenes/fpoverlay.mjs (new)

Starts on foot on the ALBATROSS deck (as foot.mjs / Astra's infantry-hostview.mjs), wraps `marine.vm.render` to count
real arms-pass draws, waits six rendered frames (rAF, not wall clock) after each change and reads `view`, both
`firstPerson()` predicates, camera-eye distance, draw count, `uOver` and `renderer.info.render.frame`. Asserts: post
present (or absent with `FPO_RK0=1`); first person draws each frame and `uOver` 1; `marine.view = 'third'` -> camera
> 1 m behind, no draws, `uOver` 0; V back -> draws resume, `uOver` 1; V again -> `uOver` 0. Four PNGs
(first-person, third-person, return-first-person, third-person-by-key).

## Runs (all one at a time, SwiftShader, CHROME_PATH=/home/jayjay/.cache/chs/chrome.sh, --no-benchmark)

| Run folder (tools/runs/) | Tree | Result | Notes |
|---|---|---|---|
| 2026-11-03_09-01-22-fpoverlay-before | 5b6f168 unfixed | **FAIL 8/10** | the two "uOver 0 in third person" expects fail; PNG 02 shows the rifle over the body (evidence/fp-overlay/before/) |
| 2026-11-03_09-06-52-fpoverlay | fixed | PASS 10/10 | third person clean, first person unchanged (evidence/fp-overlay/after/) |
| 2026-11-03_09-12-41-foot, 2026-11-03_09-13-31-foot | fixed | not evidence | puppeteer navigation timeout (30 s) at the page load, load average 38-52 with three other agents' headless Chromes running; reran with SNAP_NAV_MS=120000 |
| 2026-11-03_09-15-03-foot | fixed | PASS 12/12 | 21 min under load 54 (frame-based waits); 02-out-on-deck-third-person and 06-stern-ladder clean (copied to evidence/fp-overlay/foot/), the two shots Astra flagged |
| 2026-11-03_09-36-16-infantryviews | fixed | PASS 3/3 | dev/infantry.html first-person placements, 19 PNGs |
| 2026-11-03_09-38-09-xrgameplay | fixed | PASS 26/26 | 13 min; XR never enters the post (renderer.xr.isPresenting -> renderer.render + overlay direct) |
| 2026-11-03_09-51-32-smoke | fixed | PASS 5/5 | |
| 2026-11-03_09-54-08-fpoverlay-rk0 | fixed, `?rk=0` (FPO_RK0=1) | PASS 10/10 | `__G.rkPost === null`: the classic path never instantiates the post; arms pass stops in third person as before (evidence/fp-overlay/rk0/) |

Checks: `node tools/check.mjs syntax` 813/813; `node tools/check.mjs types` 553 errors = baseline 553.

## Evidence
`docs/ngc1980/evidence/fp-overlay/before/` and `after/`: the four PNGs, result.json and log.txt of the two fpoverlay runs.
Compare `before/02-third-person.png` (rifle + hands over the body) with `after/02-third-person.png` (clean), and
`before/01-first-person.png` with `after/01-first-person.png` (same).

## Not run / open
- Not run: a `?rk=0` run on the unfixed tree (the classic path does not load the changed code: `POST_ON` false, `createGamePost` never called, proven by the `__G.rkPost === null` expect, so a before/after pair there would be byte-identical by construction); `?rkpost=low/medium` tiers (the overlay branch is tier-independent); the owed long scenes; Opera GX / real GPU.
- Real-GPU check (desktop Chrome / Opera GX): the SwiftShader run proves the uniform and the composite; a non-multisampled
  context (`maxSamples` 0) was never the failing case and is also covered (same gate).
- Astra's own fixture `tools/scenes/infantry-hostview.mjs` (reads `uOver` too) was not rerun here; it should now show
  `overlayWeight: 0` in its third-person observations.
