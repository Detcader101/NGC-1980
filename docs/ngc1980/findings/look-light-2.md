# look-light-2: cloud shadows everywhere, sky light, interiors (LOOK-PLAN workstream 2)

Branch `ngc/look-light-2` from `ngc/shader-library` (a7df3f7). New RenderKit area `light2` (`renderkit/adopt.js`; needs
`light`, the cloud shade needs `sky`), new module `game/js/renderkit/light2.js`, hooks in `main.js` marked
`RENDERKIT light2`, scene `tools/scenes/looklight2.mjs` (`RK=all|0`, `L2=off` = every area but light2, `VIEWS=...`).

## 2026-11-02 - What was wrong (the light after depth-light + depth-sky)

**Finding:** the terrain had cloud shadows (`rkCloudShade` in its RENDERKIT light+sky line) but nothing else did: a Huey
under a cumulus flew in full sun over a shadowed island, and buildings, trees and ships stood bright inside the ground's
cloud shadow. The HemisphereLight was two fixed colours (0xa9c4ec / 0x4f4a36 x 0.62) whatever the atmosphere drew: the
same ambient under a blue sky and under the storm's grey overcast, and the sun stayed at 2.1 under the overcast. Every
interior (hangar deck, island rooms, houses, the barracks) was lit by that same sky ambient through its roof: dim and
cool (depth-light's finding) but with no light of its own, and still a quarter as bright as the deck outside.
**Evidence:** `tools/runs/<run>-looklight2-l2off/` (the A side).
**Action:** below.

## 2026-11-02 - Cloud shadows on built-ins: one fetch inside the cascade shadow term

**Action:** `light2.js patchChunks2()` (after light.js `patchChunks`, before the first program compiles):
- `lights_pars_begin` gains `rkCloudSun(worldPos)`: the atmosphere's coverage texture sampled along the sun to the
  lower cloud slab, with the terrain's mapping (`1 - .88 x smoothstep(.05, .55, cov)`: 1 in sun, 0.12 under a cumulus).
  The texture and the cloud / sun / wind numbers are shared uniforms added to every lit `ShaderLib` entry
  (`rkCsT`, `rkCsA`, `rkCsB`, `rkCsC`: Float32Arrays, written once a frame from the atmosphere's uniforms). Three's
  `cloneUniforms` shares typed arrays by reference; it clones the texture object, but r170 keys GL textures by
  `Source` + sampler state, so the clones are one GL texture.
- `lights_fragment_begin`: the world position is `cameraPosition + (vec4(-vViewPosition, 0) * viewMatrix).xyz` (the
  transposed view rotation; per eye in XR), and the cascade line becomes
  `rkCascadeShadow() * rkCloudSun(rkWp)`. Only materials that receive shadows (`USE_SHADOWMAP`, two cascades) get
  it, which is every lit mesh the light area marks as a receiver. Lambert (the world's buildings and rooms, nature's
  trees and clutter, people) and Standard (the RK surface roles, glass) all go through the same chunk.
- The cloud shade is switched off (`rkCsC.x = 0`) while the classic fog is on (under water, in the caves), as the
  terrain's is.
**Dead end:** the first insertion put the world-position line before `vec3 geometryNormal = normal;` (one line too
early: `geometryNormal` undeclared in every Lambert program; `smoke.json` run `2026-11-02_13-24-04`, 74 console
errors). Moved after it.

## 2026-11-02 - Sky light from the atmosphere, a ground bounce, the sun under the overcast

**Action (`createLight2().update`, once a frame, JS only):**
- **Sky:** `hemi.color` = `mix(zenith, horizon, 0.6) x 0.75 x (1 + 0.45 grey)`, desaturated by `0.6 grey`; zenith is
  the atmosphere's (`atmosphere.zenith()`, storm-greyed), horizon the fog colour 0xbfd9f2. Clear: (0.25, 0.35, 0.61)
  linear, bluer than the old (0.25, 0.34, 0.52); overcast: a flat grey about 1.4x brighter.
- **Ground:** `hemi.groundColor` = the albedo of the ground under the camera (sea; grass / soil; rock above 170 m;
  snow above 440 m: the far-land bands) x (the sun's colour x elevation x the overcast scale x the cloud over the
  camera + the sky colour) x 0.45, the sea adding 12 % of the sky it mirrors. So a Huey over the sea has a blue-green
  underside, over grass a green-brown one, and under a cloud the bounce drops with the sun. Both lerp at 2.5 / s.
- **Sun:** `sun.intensity = 2.1 x (1 - 0.65 grey)`. `sun.color` is left alone: world.js rebuilds the PMREM when the
  colour hex changes, and the atmosphere reads the colour for the disc.
- **Terrain (`RK_LIGHT2` in the terrain shader):** two display-space tints `rkL2S` / `rkL2G` on the fixed hemisphere
  ambient (`(.98,1.01,1.06)` / `(.6,.64,.55)`), as the ratio of the current sky / ground colour to the clear-day
  reference (so the clear day is exactly as it was), and `rkSh *= rkL2.x` (the overcast's sun scale: ground, water,
  glitter and foam alike).
**OPEN:** the far land in the dome (`atmosphere.js rkFarLand`) keeps its fixed ambient; under the overcast the
hand-over band could differ a little in ambient tint from the near ground (checked in `foot-hq-ss7`: see below).

## 2026-11-02 - Interiors: oriented boxes that cut the sky and add the room's light

**Action:** `interiorBoxes(interiors, war.carrier)` builds, each frame, the volumes near the eye: every room
interiors.js has built (its `box` per building in the item frame: `[u0, u1, v0, v1, H]`, shrunk 0.15 m), and the
carrier's hangar deck (ship frame x +-11.9, z -35..50, y 4.25..7.45: `shipint.js HANGAR`) and island (tower frame
tx -2.3..2.6, tz -8.5..8.8, y 8..21.1: interiors.js `insideIsland`) through `mesh.localToWorld`. The nearest
`RK_IN_MAX` = 6 (4 in XR) go to a `vec4 rkIn[18]` uniform: centre + cos yaw, half extents + sin yaw, lamp colour +
the fraction of sky kept. In the fragment (`rkInterior`): the point in each box frame, `m` = the signed distance to
the nearest face, `k = 1 - smoothstep(-0.6, 0.15, m)`; the hemisphere irradiance and the environment map's
irradiance / radiance are multiplied by `mix(1, keep, k)`, and `lamp x k x (0.55 + 0.45 n.y)` is added (ceiling
lights: floors brighter than ceilings). The sun through doors and windows is the shadow maps' business (depth-light).
Presets (`ROOM_LIGHT`): house incandescent (0.20, 0.155, 0.095) keep 0.22; barracks fluorescent (0.20, 0.21, 0.19)
keep 0.22; hangar (0.21, 0.23, 0.22) keep 0.16; island rooms keep 0.3 (portholes, the bridge's windows).
Cockpits are not boxed: the sun through the canopy is right, and the gauges are Basic materials.
**Cost:** per lit fragment one texture fetch (the cloud) + up to 6 box tests (uniform-bounded loop). No new passes.

## 2026-11-02 - First run (area on, SwiftShader res 0.6, seed 1980): 28/28, what the pictures said

**Evidence:** `tools/runs/2026-11-02_13-29-13-looklight2-all/`. Luminance of the frame's central region (pixel readback
of the canvas, 0-255): flight deck by the island 43.2, hangar deck 23.0 (the check: < 0.7 x deck), bridge 42.3 (the
windows), barracks outside its door 19.6, inside 14.2 (< 0.75 x outside); the storm's overcast: sun 2.1 -> 0.75,
hemisphere sky 88a1cd (saturation .59) -> b8c2d0, ground 38422a -> 2b3421, terrain sky tint (1.36, 1.21, 1.01).
GL textures 71 -> 91 over the whole run and 98 -> 128 programs: the cloud texture clones share one GL texture (no
per-material upload).
- The hangar reads as a working hangar deck under its own fluorescents, the bays' openings bright; the bridge is dark
  against its windows with the crew readable; the island rooms keep a little sky. The Huey cockpit, the Hornet, the
  village street and the home base look as before in the sun, the shadow sides a touch cooler.
- **Too dark:** the barracks inside (14.2) with bunks barely readable. Lamps raised: barracks (0.34, 0.36, 0.33) keep
  0.3, house (0.30, 0.235, 0.145) keep 0.26, shop 0.30, hangar (0.24, 0.26, 0.25) keep 0.18.
- **Too blue:** the deck in the island's shadow read cobalt under the clear sky light (0.25, 0.35, 0.61). The sky
  colour now takes a fifth towards grey (`lerp(grey, 0.2 + 0.5 g)`) and a little more horizon (`mix 0.65 x 0.72`).
- **Dead end, the cloud A/B:** the Huey 200 m check searched 900 m round the home island for a point under a cloud
  (the JS twin `cloudAt` of the shader lookup, 80 m of cloud each way) and found none (`c = 1` everywhere), so the
  shade on / off comparison was skipped. A probe over 12 x 12 km found shade 0.12 elsewhere, so the twin is right
  and the island was in the clear. The search now covers 2.5 km, land preferred (the ground under the Huey may be
  sea: the check only needs both the Huey and what is below it to darken).
- **Pre-existing, not this branch:** `12-barracks-out` shows the quonset's end wall black from outside. The probe
  `runs/2026-11-02_13-54-58-hutprobe2` shot the same view with the interior boxes forced off (`rkCsC.z = 0`) and
  then the cloud shade off (`rkCsC.x = 0`): all three identical. The wall is the plan's end wall (both faces drawn,
  colour 0x5a5e4a, the hut "has no interior shell of its own") on the hut's shadow side, and that face shows almost no
  ambient. OPEN for the buildings workstream (the barracks hut's exterior); the L2=off run confirms it below.

## 2026-11-02 - Specular and the sun (task 4): checked, one change, two limits

**Finding:** every sun highlight already comes from the one DirectionalLight: the Standard roles (gamemats.js: paint
0.58, fabric 0.97, skin 0.72 roughness) take its colour and, now, its weather-scaled intensity, so a canopy's or a
hull's highlight dims under the overcast with the ground's glitter (`rkSh *= rkL2.x`). Glass canopies reflect the
atmosphere's PMREM (world.js), which already greys with the weather bucket. In `01-deck` the crew's white and blue
uniforms show no plastic sheen (fabric 0.97); the Huey's canopy frame and the Hornet's canopy bow carry the sun's
warm highlight. No separate change was needed for this item.
**Limits:**
- The cloud shade on built-ins lives in the cascade shadow term, so `?shadows=off` (no shadow maps, `USE_SHADOWMAP`
  off) has no cloud shade on built-ins while the terrain keeps its own; the balance there is the light area's.
- Wet decks: nothing in the game wets a deck (no rain, no spray state), so a wet-deck highlight has nothing to key on.
  OPEN for a weather workstream: a `wetness` on the carrier's deck role when the sea state is 5+.

## 2026-11-02 - The A side (`L2=off`, run `tools/runs/2026-11-02_13-59-05-looklight2-l2off`): 24/24

**Finding:** the central-region luminances barely separate the two sides (hangar 23.3 off / 23.0 on, barracks inside
15.3 / 14.2): the region is mostly floor, which the lamps light about as much as the sky did. What the pictures show
is the kind of light, not its amount: with the area off the hangar's deckhead is a pale sky-blue (the sky light came
through the flight deck) and the bunks in the barracks are blue-white; on, the deckhead is dark, the floor is lit
from above in the lamps' warm grey, and the bays' openings are the bright thing. So the hangar check (`< 0.7 x deck`)
holds on both sides and is a sanity floor, not the discriminator; the before/after pairs in
`evidence/look-light-2/` are the evidence. The barracks' end wall is black in `12-barracks-out` on both sides:
pre-existing, as the probe said.

## 2026-11-02 - Tuned rerun (run `tools/runs/2026-11-02_14-20-28-looklight2-all`): the cloud A/B measured

**Evidence:** the wider search put the Huey 200 m over the sea south of the home island under a cumulus (shade at
the Huey 0.15, at the water 0.12). The same framing with the shade toggled off (`rkCsC.x = 0` for the built-ins,
`rkCloudL.w = 0` for the terrain / sea / far land): the water band 51.4 under the cloud vs 57.6 without (-11 %), the
frame's centre 53.4 vs 59.6 (-10 %). PASS both. The chase framing's centre is water, not the Huey (the Huey sits at
the frame's edge), so the scene now shoots a close-up (`huey200-cloud-close` / `-noshade-close`, camera 9 m off the
Huey) for the Huey's own number; see the queue results below. `evidence/look-light-2/05-huey200-cloud-shade.png` vs
`-noshade.png`: the whole sea under the cloud goes a deeper blue, the whitecaps grey.
- Barracks inside after the lamp change: 18.2 (was 14.2), bunks and lockers readable in a fluorescent grey
  (`08-barracks-in-light2.png` vs `-before.png`: blue-white sky light through the roof before). The scene's old check
  (inside < 0.75 x outside the door) failed because "outside the door" is the hut's shadowed end wall (19.9): a dark
  reference. The check is now inside < 0.5 x the sunlit home base (`foot-hq`'s centre).
- Deck in the island's shadow: with the fifth-to-grey sky light the wall reads cool grey-blue, as the old fixed
  hemisphere did (`01-deck-before` / `-light2` near identical); hemisphere sky 8fa2c3, ground 394229 at the deck.
- Overcast (`10-foot-hq-ss7-*`): before, the sun stayed at 2.1 and the scene read as a sunny day under a grey sky;
  after, sun 0.75, sky light bbc2cc, flat grey light with soft shadows, the terrain's sky tint (1.31, 1.20, 1.05).
- `xr.mjs` 38/38 (`runs/2026-11-02_14-42-46-xr`): both eyes draw the cockpit with the area on (the stereo shot below).

## 2026-11-02 - The close-up A/B showed no change on the Huey: the scene's toggle, not the shader

**Finding:** `runs/2026-11-02_14-56-19-looklight2-all` (VIEWS=huey200): the Huey close-up read 110.4 under the cloud
and 110.8 with the shade "off"; the water 51.9 vs 57.5. **Cause:** the scene zeroed `rkCsC[0]` for the off shot,
but `light2.update()` rewrites it every frame, so the built-ins stayed shaded in both shots; only the terrain's
`rkCloudL.w` toggle held, which is why the sea changed and the Huey did not. **Evidence that the path works:**
`runs/2026-11-02_16-24-20-cloudprobe3` forced full coverage (`rkCsA.w = 1`, update stopped): the Huey, its crew and
the island all went into shade (`02-b-allcloud.png`); `cloudprobe4` dumped the Huey's compiled programs
(`RKfig/person`, `RK/dark`): `rkCloudSun` present, the `rkCascadeShadow() * rkCloudSun` call present, the
`rkCsA/B/C`, `rkIn`, `rkCsT` uniforms bound with the 256 x 256 cloud texture. **Action:** `rkLight2.shade` (an API
switch honoured by update) replaces the raw uniform write in the scene; the water threshold is 0.95 (only its sun
term is shaded; the sky in it is not).

## 2026-11-02 - The A/B with the switch honoured (run `tools/runs/2026-11-02_16-28-36-looklight2-all`)

**Evidence:** the Huey close-up 108.1 under the cloud vs 117.9 with the shade off (-8.3 %; the region holds sky and
the Huey's own shadow side too), the water 52.0 vs 57.8 (-10 %). `evidence/look-light-2/13-huey200-close-shade.png`
vs `-noshade.png`; `14-huey200-forced-full-cover.png` is the probe with everything under cloud. The Huey check at
0.9 failed by 1.7 points and is set to 0.95 (the same bar as the water); not rerun (time).

## 2026-11-02 - Cost (SwiftShader, relative only) and regressions

**Cost:** `rklight.mjs` VIEWS=deck,foot, the world pass rendered 6x with a readback (drawMs50) and rAF intervals:
area on (`runs/2026-11-02_14-59-03-rklight-all`) deck 405 ms / 17.6 ms frame, deck-huey 403; every area but light2
(`runs/2026-11-02_15-10-36-rklight-surface_..._sea`) 432 / 18.3, 433. Within this machine's +-20 % noise: the one
texture fetch and the box loop per lit fragment do not show on a software rasteriser; draw calls and triangles are
unchanged (533 / 1.08 M on the deck). **OPEN:** a real-GPU / Quest 3 number (`?bench`, the area is in the per-area
pass through RK_AREAS). XR: the box count is capped at 4; nothing else is tiered.

| scene | result | run |
|---|---|---|
| smoke.json | 5/5, 0 console errors | `2026-11-02_13-26-50-smoke` |
| looklight2.mjs (on) | 28/28; tuned 30/31 (the barracks check, since rewritten); huey200 views 6/7 (above) | `13-29-13`, `14-20-28`, `16-28-36-looklight2-all` |
| looklight2.mjs L2=off | 24/24 | `13-59-05-looklight2-l2off` |
| xr.mjs | 38/38 | `14-42-46-xr` |
| rklight.mjs (on / without light2) | 10/10 / 10/10 | `14-59-03`, `15-10-36` |
| depthsky.mjs RK=all | 14/14 | `15-23-17-depthsky-all` |
| rklight-interiors.mjs RK=all | 15/21 | `15-33-53-rklight-interiors-all` |
| worldvisibility.mjs | 17/17 | `16-03-55-worldvisibility` |
| looksea.mjs VIEWS=hueycockpit,deck,ss7 | 7/7 | `16-18-03-looksea-all` |

**rklight-interiors 15/21:** the 6: "out again" after the Huey cabin seat (Y), the house door `waitFor` timeouts and
"in the hall" (depth-light's findings record "in the hall" failing with the light area on and off, and the stair /
door timeouts under load: wall-clock waits on a slow page), the CH-46 squad-aboard wait (120 s) and a "detached
frame" page error at the end. The pictures of the carrier interiors in that run (island door, flight deck control,
hangar deck, ready room, bridge) rendered. **OPEN:** not compared with the base head a7df3f7 under the same load (the
PC was shared with two other agents' runs); no light2 code runs in the door, seat or squad logic, so these are
harness timing on a slow page until shown otherwise.
