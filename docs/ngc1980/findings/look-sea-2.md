# look-sea-2: the ocean (LOOK-PLAN workstream 1)

Branch `ngc/look-sea-2` from `ngc/shader-library` (eef4b5d). New RenderKit area `sea` (`renderkit/adopt.js`), new module
`game/js/renderkit/ocean.js`, hooks in `main.js` marked `RENDERKIT sea`, the far sea in `renderkit/atmosphere.js`
(`rkFarSeaC`), scene `tools/scenes/looksea.mjs` (`RK=all|0`, `SEA=off|low|high`, `VIEWS=...`). The earlier checkpoint
`ngc/look-sea` (0a650b2, off an old base) supplied the wave tile and the lighting model; its `aa` area (TAA in the post)
and `cropstrip.mjs` were left out (LOOK-PLAN workstream 4 owns anti-aliasing).

## 2026-11-02 - What was wrong with the water from the air

**Finding:** the sea's per-pixel normal was three fixed sines (`seasurface.js SEA_FS_NORMAL` a1/a2/a3 at 0.19 / 0.23 /
0.11 rad/m) plus, with the world kit, a second pair of sines inside 140 m (`rkf`). From a Huey at 100 m+ that is a
regular lattice ("fish scales") that never changes with distance, so far water aliased into a moire instead of
converging to the atmosphere's far-sea colour. The sun's glint was `pow(dot(R,V),64)` on that lattice, multiplied by a
value-noise sparkle mask: a blob of light, not a glitter path. The sky in the water was `rkSkyRay`, the two-colour
gradient, so a cumulus sky over an empty blue sea. Foam came from blind value noise: no relation to the crests.
**Evidence:** `tools/runs/<run>-looksea-all-seaoff/` (the same scene with `SEA=off`: the kit water before this branch).
**Action:** below.

## 2026-11-02 - The wave tile and its octaves

**Action:** `ocean.js seaWaveTexture()`: one 256 x 256 RGBA8 tile, generated at load (~190 waves with integer wave
numbers 2.5-46 cycles per tile so it tiles exactly, k^-1.5 amplitudes, cos^2-ish spreading round the wind with 18 %
cross seas; R/G the slope, B the height, A the crest curvature = minus the Laplacian, each quantised at +-3 sd). The
shader (`rkOcean`) reads it at 229 / 61.3 / 16.7 / 4.37 m (incommensurate), each rotated 0 / 0.53 / -0.41 / 0.97 rad
off the wave direction (`uSeaD`) and drifting at its own deep-water phase speed, and a 2.4 km "gust" read of the same
tile scales the chop (cat's paws). Slopes per sea state follow Cox & Munk 1954 (mean-square slope 0.003 + 0.00512 U
for the Beaufort wind of the state, `WIND[]`), shared 26 / 30 / 24 / 12 % over the octaves + 8 % below the finest.
**Footprint:** per octave `lost = smoothstep(.6, 5, texels per pixel)` from `fwidth(vW.xz)`: what the mip average has
removed from the slope goes into `rsVar`, the roughness of the sun's lobe, so far water gets a wide glitter path and a
flat Fresnel instead of a moire. The live swell (`seasurface.js`, per vertex: the waves the ships ride) is untouched;
the small waves ride on it.
**Tiers:** high = 4 octaves (desktop), low = 2 (XR, or `?rksea=low`); `?rksea=off` leaves the area out for an A/B.

## 2026-11-02 - Light on the water

**Action (main.js sea branch, `#ifdef RK_SEA`):** troughs darker and thin crests lighter (the tile's height, +-9 %);
a green-blue subsurface term through the crests towards the sun; Schlick Fresnel (F0 .02) damped by the roughness
(`/(1+3 rsVar)`, a stand-in for masking) against `rkSeaSky`: the depth-sky clear sky along the reflected ray
(`rkSkyBase`) with the cumulus coverage met at the cloud base along that ray (`rkCloudRefl`: one `rkCov` fetch,
hazed by the distance to it); the sun as a Beckmann lobe of width `rsVar` (sparkle near the eye where the slope is
resolved, one path towards the sun far off), capped at 5x display white (the post's shoulder and bloom take the peak).
Whitecaps: the crest-curvature channel shapes the old value-noise threshold (Monahan coverage kept), with a lacy
texture from the tile's A channel; wind streaks along the wave direction at sea state 5-7, within 1.4 km. Foam in a
hull's shadow is greyer. Surf, the hull foam (`vHull`) and the nature swash lace are unchanged.
**Far sea:** `atmosphere.js rkFarSeaC` is the same model on the mean (flat) normal, with the whole slope variance as
the roughness (`HAZE.sea.w`, written by `updateOcean`) and the clouds in it, so the terrain's hand-over band and the
dome past the draw distance match the near water. With the area off it is the depth-sky `rkFarSeaCol`.

## 2026-11-02 - Underwater test used the XR local pose

**Finding:** `units/naval/sealife.js scene.onBeforeRender` read `camera.position` to decide "the camera is under
water" (and the water colour, fog and motes round it). In XR the camera argument is a parentless eye camera whose
`.position` is the LOCAL head pose (centimetres from the tracking origin), so in VR the test compared the wrong point
(noted as pre-existing in findings/xr-fix.md).
**Action:** `L.cam.setFromMatrixPosition(camera.matrixWorld)`, which reads the world pose three has already set and
does not touch the camera (the xr-fix rule: never `getWorldPosition` / `updateMatrixWorld` on a render-time camera).
Desktop is unchanged (zCam's matrixWorld = its position + the parent chain).

## 2026-11-02 - Before / after (SwiftShader, res 0.6, seed 1980, sea state 4)

**Evidence:** `docs/ngc1980/evidence/look-sea-2/NN-<view>-before.png` (`SEA=off`: every RenderKit area on but the
sea = the kit water as it was) vs `-sea.png` (the area on). Runs `tools/runs/2026-11-02_11-46-17-looksea-all` and
`2026-11-02_12-10-02-looksea-all-seaoff`.
- `huey30` / `sun200`: before, the sine lattice (regular rows of "scales" from 30 m, a moire of bright rows towards
  the sun from 200 m); after, irregular chop that converges to the far-sea colour, and one glitter path.
- Glitter check (the brightest column band of the lower frame against the sun's screen column, pixel readback of
  the drawn frame): `seasun` dx .059, peak/median 2.13 (before: .021, 1.27); `sun200` dx .023, 1.84 (before: .012,
  1.15). So the path is where the sun is in both, but the new one is a path (2x the median water) where the old was
  a faint blob. Threshold in the scene: dx < .12, ratio > 1.1.
- Far water (horizontal pixel-to-pixel luminance step in the 45-60 % band): huey200 1.01 (before .59), jet1200 .66;
  a few whitecap dots and the swell's crests are the remaining structure. No moire in either, the old had the fog.
- `ss7`: before, hard blocky streaks; after, streaks along the wind on a grey sea (first cut `.56/.8 x .55` still
  read as diagonal lines: softened to `.62/.84 x .38`).
- Real player views (`hueycockpit` 30 m, `hornet1200`, `deck`, `ss1`, `carrier`, `carrierlow`): the sea is plausible
  from each; the wake and hull foam are the live sea's and unchanged.

## 2026-11-02 - On foot at the waterline: a white sea (pre-existing)

**Finding:** standing on the beach looking out (`footshore`), the near sea reads as a white sheet in BOTH versions
(`17-footshore` in the two runs). **Cause:** the surf foam (`SEA_FS_FOAM surf`) is 55-100 % wherever the water is
shallower than `1.4 + 3.5 x state` m (3.4 m at state 4), which on a flat beach is a band 30-80 m wide, and at grazing
angles the Fresnel term reflects the pale horizon sky. **Action:** with the sea area on, the surf is multiplied by
the tile's lace channel (`.45 + .55 smoothstep(.25,.75,A)`) so it is patches of foam, not a sheet; the depth ramp
itself is the live sea's (`seasurface.js`) and was left alone. The grazing reflection is physically right for a
hazy day. OPEN: a proper breaker line (foam at the break depth, not from 0 to 3.4 m) belongs in `seasurface.js`.

## 2026-11-02 - Scene notes

- `looksea.mjs` sets the camera at render time; a `__G.zCam.position` check on foot is the LOCAL position (zCam is
  parented), so the deck check reads `matrixWorld`.
- The underwater shelf recipe from `underwater.mjs` (east of island 0 only) finds nothing on this base; the scene
  searches 16 bearings.

## 2026-11-02 - Second pass (run `tools/runs/2026-11-02_12-17-10-looksea-all`)

**Evidence:** `evidence/look-sea-2/12-ss7-sea.png` (streaks softened: foam streaks on a grey sea, not lines),
`13-footshore-before/-sea.png` (the surf as patches), `14-underwater-sea.png` (the surface from below: Snell's
window, fish; the sealife.js world-pose change leaves the desktop view as it was), `15-shore-sea.png`.
underwater check PASS once the shelf search covers 16 bearings. 9/10 expects: the one FAIL was the scene's own deck
check (local vs world camera position, fixed to a distance-to-carrier test); the picture shows the soldier on the deck.

## 2026-11-02 - underwater.mjs never dived on this base (scene bug, pre-existing)

**Finding:** `tools/scenes/underwater.mjs` fails 4 checks (`foot.W.swim` never true, no dive, fish pixels 0) with or
without this branch's changes. **Cause:** its shelf search walks only EAST of island 0 (`x = I.x + d, z = I.z`) for a
6-9 m bed; on the current base (after the look-terrain merges) there is none there, the eval throws
"No natural underwater shelf found", and `h.eval` returns `{ __error }` instead of failing the scene, so the Marine
is never placed and every later wait times out (20 min of wall time). The same recipe threw in `looksea.mjs` run 1.
**Action:** the scene searches 16 bearings out to 2.5 x the island radius (as looksea.mjs does) and faces the
Marine along the bearing: 6/6 (fish pixels 9189, the bed, visibility 48 m+; `tools/runs/2026-11-02_13-05-36-infantry-underwater`), so the sealife.js world-pose read keeps the desktop dive as it was. Suggestion for the harness owner: a `{ __error }` from a setup eval should fail
the scene at once, not 20 minutes later.

## 2026-11-02 - Regression runs (this branch, SwiftShader, shared machine)

looksea.mjs RK=all 26/30 first run (the 4: the deck check's local-position threshold, the shelf search: both scene
bugs, fixed) then 9/10 and the deck check fixed (camera 9.4 m above the sea on the deck, 32 m from the carrier's
centre); RK=0 8/8 (classic shader, no wave tile); SEA=off 12/15 (the 3: expects for views not in the VIEWS subset,
now guarded). smoke.json 5/5; xr.mjs 38/38 (the sea's low tier compiles for XR, both eyes draw); `node
tools/check.mjs syntax` 780/780; types 553 = baseline.
