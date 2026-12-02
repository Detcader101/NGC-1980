# look-fx: fire, smoke, explosions, tracers and muzzle flashes (LOOK-PLAN workstream 6)

Branch `ngc/look-fx` from `ngc/shader-library` (c9af354). RenderKit area `fx` (no new area: everything here is gated
on `RK.on('fx')`, and `?rk=0` builds the classic shaders and recipes untouched). New module
`game/js/renderkit/fxlook.js` (lit point-sprite shaders, the streak pool, weapon presets), hooks in `game/js/fx.js`,
`renderkit/gamefx.js`, `war.js` (`tracer`, `shoot`) and `main.js` (`fx.setView` sun, `fx.softDepth`, door-gun brass),
all marked `RENDERKIT fx` / `ngc/look-fx`. Scene `tools/scenes/lookfx.mjs` (`RK=all|0`, `VIEWS=tank,sam,bomb,wreck,
column,doorgun,ship,busy`). Evidence: [evidence/look-fx](../evidence/look-fx/).

## 2026-11-02 - What was wrong (the base, c9af354)

**Finding:** every effect was an unlit sprite. Smoke and dust (`fx.js` mix pool) wrote their authored colour straight
out, so a column looked the same from the sun side and the shadow side, and the fog mix (`mix(col, fogCol, vFog)`)
pulled it to one colour at range instead of the sky's aerial perspective the rest of the world gets. An explosion was
an additive orange flash that faded out, with grey smoke appearing beside it: no fireball turning into smoke, no hot core
for the post's bloom (depth-post OPEN: "fires bloom only weakly"). Tracers were 1-4 soft dots per frame along the
round's step (no streak, no glow). There was no muzzle flash on the war's rounds (the Huey's gun, the AI gunners, the
ships' guns); the player rifle and the Marines had a 0.05-0.06 m soft dot. Sprites cut hard into the ground and
vehicles (no depth test softening: the kit's `setDepthTexture` was never fed). Wreck smoke lived 6-11 s and faded out
by `fog.far`, so a burning wreck was invisible from 2 km.
**Evidence:** `tools/runs/2026-11-02_13-52-14-lookfx-before/` (the same scene on the base, 4/7): the Mk 82 from
1200 m peaks at R 201 (bloom threshold 231 sRGB), the wreck fire at R 210; the two halves of the smoke column read
within 3 luma of each other (152 / 149: nothing in the shader knows where the sun is); the door-gun view shows no
tracer at all (the 0.04 s sparks die before a headless frame draws them: max luma 166 near the muzzle); the column
from 2 km reads 204 against 208 beside it (two dark blobs, see `evidence/look-fx/column-2km-before.png`).
**Cause:** the pools' shaders were written for a flat-shaded game; the RenderKit emitters (rk-fx) only added flames and
sparks on top.

## 2026-11-02 - The design (what the kit does now, when `fx` is on)

- **Lit sprites (fxlook.js `MIX_FS`).** A smoke / dust / spray sprite is shaded as a translucent ball: the normal comes
  from the point coordinate, the sun term is wrapped (`(n.L + .55) / 1.55`, light leaks round the limb as it does in a
  cloud), plus a sky / ground hemisphere. The sun and the world's up are passed in view space (`fx.setView` gets the
  DirectionalLight's position from main.js; sun and zenith colours are the atmosphere's `HAZE` arrays, shared by
  reference). So the sun side of a column is bright and the far side is in shadow, from any camera.
- **Aerial perspective, one function.** When the sky area is on (`rkHaze.z`), the mix shader runs `rkAerial` (the same
  GLSL the fog chunk, the terrain and the dome use; `RK_HAZE_GLSL` sliced before the far-land part) instead of the
  one-colour fog mix; additive sprites and streaks get its extinction only (`exp(-rkOD * (.80,.95,1.16))`), because the
  in-scatter is already in what they are drawn over. With the sky off, the classic ramp.
- **Heat.** A per-particle `aHeat` (1 = white-yellow, through orange and red to soot; decays by `hd` per second) makes
  a mix sprite self-luminous: the fireball is the same puff that becomes the smoke column, so it rolls over into black
  smoke instead of fading out beside it. The hot colour is where the post's bloom (red channel over 0.8 linear) picks
  up: no threshold change.
- **Soft depth.** The post pipeline's scene target has a depth texture (resolved by the MSAA blit at the end of each
  frame). The pools and the GPU emitters sample it during the NEXT frame's world pass (one frame old, legal: the MSAA
  framebuffer being drawn into has its own depth renderbuffer; checked in three's `setupRenderTarget`), and fade a
  sprite over about half its size as it nears the scene (`rkSoft`). Off in XR (no post), for a craft's own picture, and
  when `WEBGL_multisampled_render_to_texture` is present (then the depth texture is the one being rendered into).
- **Streaks (`Streaks`).** One instanced draw of oriented quads from a generated 512 x 128 atlas (tile 0: a thin
  white-hot core with a wider glow, bright at the head fading to the tail; tile 1: a star). Tracers: `war.tracer` ->
  `fx.tracer`: one streak per round per frame, 3.5-14 m long along the step just flown, the core white, the glow in
  the round's colour (own cyan, enemy orange, WASP pulses `b.col`, as before). Muzzle flashes: `war.shoot` ->
  `fx.muzzle` for every gun-launched round (b, jb, ciws, shell; both sides): a star at the muzzle and a jet along the
  barrel, 0.9-2.3 m for an MG, bigger with a smoke ring and ground dust for a 105 mm. Ricochets: `fx.impact` on ground
  or metal throws a spark on a shallow arc 35 % of the time. Burning fragments: streaks on ballistic arcs out of every
  explosion. Lives are `max(0.05 s, 1.3 x last dt)`, so a streak is drawn at least once at any frame rate (the old
  0.04 s sparks never showed in headless runs: depth-post.md).
- **Explosions by weapon (`WEAPON`, `fx.hit(kind, ...)`).** m16, cannon20, shell105, mk82, sam, fuel, wreck: the
  `fx.explode` scale plus heat / soot / dust / fire. `fx.explode` itself (every existing caller) now runs
  `explodeLook`: flash with a hot core, fireball (heat puffs), hot gas, GPU spark burst, burning fragments, a slow dark
  column, a dust skirt, scorch + shock ring on land, spray column + pressure ring (+ oil) on water, debris, fire.
- **Burning wrecks.** Hot tongues over the flames (heat sprites) and a sparse tall column: 0.3 x 14 / s puffs of
  18-30 s life rising 3.5-6 m/s to 24 m across, so a wreck stands a 100-150 m black column; the smoulder smoke lives
  9-16 s. GPU flames (gamefx.js): opacity 0.24 -> 0.4, taller (stretch 1.6), hotter core 0xffb060 -> 0x9a2c08.
- **Brass.** `fx.casing` (a 160-slot Debris pool, brass colour, 5 cm) from the Huey's door gun (main.js). The
  first-person rifle lives in foot.js (Astra's): its call site would be next to `war.fireBullet` at foot.js:162.
- **Tiers.** `uCheap` (XR): classic fog mix, no haze function, no soft test; the GPU emitters as before.

## 2026-11-02 - tsc check-order quirk: a new error in an untouched file

**Finding:** with the new fx.js / fxlook.js in the program, `node tools/check.mjs types` reported 554 (baseline 553):
`world/airbasemesh.js:416` "No overload matches this call" on `doors.concat([{ x0, x1 }])`, a line I never touched,
while the base tree reports 553 with no error there. `const doors = []` + `push` is an evolving array type; its element
type at line 416 came out `{x0, x1, y1}` in my tree and (apparently) `any[]` in the base, i.e. the inference depends on
checker order, which my fx.js changes shifted.
**Action:** pinned the array's type with a JSDoc (`{ x0, x1, y1? }[]`) on that one line (no behaviour change);
553 / 553 again.

## 2026-11-02 - Dead ends and corrections on the way

- **The kit-off path crashed (caught by the fx-off A/B run).** `fx.tracer` and `fx.muzzle` were defined for every
  build and only *returned early* without the kit, but `fx.tracer` reached `fx.streaks.spawn` on a null pool:
  `TypeError ... reading 'spawn'` on the first round fired with `?rk=0` or the fx area off, and the game loop died.
  Both are now `undefined` without the kit, which is also what war.js tests (`if (fx.tracer) ...`), so the classic
  sparks run exactly as before. Regression: `smoke.json` with `?rk=0`, below.
- **"Sun side brighter" on the column was not a lighting test.** The left / right halves of a screen box round the fire
  compare how much smoke each half holds (the wind blows the column to one side): the base passed it by 3 luma and the
  lit build "failed" it by 20 because the sun-side box was full of (dark) smoke. Replaced by a controlled check: one
  static grey puff 40 m ahead of the eye against the sky, the sun to the camera's right; its right half must beat its
  left half by 8+ luma (`lit-puff.png`).
- **The sun was transformed with the wrong camera.** `fx.setView` turned the sun into view space with
  `zCam.quaternion` on the CPU; the scenes' render-time camera override (and anything else that draws the scene with
  another camera) then lit the sprites for the wrong view. The shader now takes the world direction into view space
  with `viewMatrix` per vertex (two flat varyings, no CPU step).
- **Muzzle flash, first cut:** a 0.95 m star 1.2 m from the eye, alpha 1, additive, and the scene fired `fx.muzzle`
  on top of the one `war.shoot` already raised: a sun on the door gun (`tools/runs/2026-11-02_14-14-03-lookfx-after/
  15-doorgun-firing.png`). Film of an M60 shows a 30-50 cm flash: star 0.3 + 0.35 s m, jet 0.5 + 0.7 s m, alpha 0.75.
- **First fireball was a black ball.** Heat 0.6-0.8 after the first frame read as `h = heat * (.55 + .6 t)`: red at
  the lumps, soot at the edges, and the soot albedo (0.05-0.11) under the sky light alone gave a flat black mass
  (`...-after/03-tank-hit-fireball.png`). Now `h = heat * (.85 + .4 t)`, hot puffs opaque from birth (no fade-in,
  alpha x (1 + 1.6 heat)), HE soot 0.14-0.26 brown-grey, airbursts (SAM) 0.22-0.34 and thrown 2.2 x wider so they do
  not clump into one ball (`...-after/06-sam-cloud.png`), the fireball starts at 3 s metres.
- **A cooling fireball went black before it went grey.** `rkHot(h)` bottoms out at soot, and the heat blend was
  `smoothstep(0, .15, heat)`, so every HE / SAM puff passed through a black phase between red and its lit grey
  (`evidence/look-fx/sam-cloud-after.png`: one black ball at 1 s). The blend is now by the hot colour's own heat
  (`smoothstep(.1, .45, h)`): the red glow fades out over the lit smoke colour. Applied after the after3 run; the SAM
  and tank views were not re-shot (OPEN: `VIEWS=sam,tank`).
- **Wreck column, first cut, too fat:** 24 s + 8 m puffs leaning over with the wind read as a hovering black cloud
  (`...-after/13-wreck-huey200-later.png`); now 12 s + 6 m, drag 0.15 so they keep rising, alpha 0.5.
- **Headless timing:** the machine runs these scenes at 0-3 fps under three agents; a particle born between two frames
  lives one simulation step. Every streak lives `max(0.05 s, 1.3 x last dt)`, and the scene's pixel readback keeps the
  max over 3 consecutive frames, so a check does not depend on which frame the readback lands on.

## 2026-11-02 - Before / after and checks (SwiftShader, res 0.6, seed 1980, three agents on the machine)

Scene `tools/scenes/lookfx.mjs`; the base run is `tools/runs/2026-11-02_13-52-14-lookfx-before` (4/7), the branch runs
`..._14-14-03-lookfx-after` (first cut, 5/7), `..._14-38-55-lookfx-after2` (4/7: the muzzle flash resized, the
column-halves test), `..._15-08-39-lookfx-after3` (4/6: see the dead ends above), `..._15-5x-lookfx-after4` (bomb +
wreck with the final fireball size and the lit-puff check; result in the closing entry). Pairs in
`evidence/look-fx/<view>-before.png` / `-after.png`.

| check | base | branch |
|---|---|---|
| 105 mm on the M60 at 50 m: brightest R in the fireball box | 255 (the old additive flash) | 255 |
| SAM burst from the cockpit at 3000 m: brightest R | 255 | 255 |
| Mk 82 from 1200 m: brightest R at the aim point | 201 | 194-204 (hazed; see the 1200 m entry) |
| wreck fire from the Huey at 200 m: brightest R | 210 (no bloom) | 255 (blooms) |
| door gun: brightest luma near the muzzle | 166 (no tracer drawn) | 251 (flash + streak) |
| column from 2 km: smoke vs the air beside it | 204 vs 208 | 204 vs 208 (same reading; the column is a tall plume now) |

**Draw calls / particles, the busy view** (10 explosions, 6 wreck fires, 80 rounds; one whole frame with every pass;
`VIEWS=busy`, fx area on vs off, same seed and state): before the spawn 1177 / 1153 calls; 0.25 s after 1222 (fx on)
vs 1145 (fx off); 1.75 s after 908 vs 1140 (the world's own count moves with what the camera sees: LOD and chunk
fades dominate). The fx area's own draws: 10 fire + 10 ember + 8 burst emitters, 1 streak draw, 1 brass draw, 2 point
pools, 3 instanced layers = at most ~35 (unchanged apart from streaks and brass, +2). Live particles 0.25 s after:
mix 1623 (on) vs 1034 (off), add 8 vs 118 (GPU bursts replace the CPU sparks); 1.75 s after 1546 vs 1199. The pools
are fixed (5000 + 6000 + 900 streaks + 160 brass): a long fight costs the same as a short one. Triangles 2.88 M vs
2.83 M (the brass boxes and the streak quads are a few thousand). **OPEN:** no real-GPU frame time (SwiftShader only;
the rAF sampler in the scene returns the 16.7 ms vsync figure headless, so it is not reported).

**Regressions:** `smoke.json` with `?rk=0` 5/5 (the classic path, after the tracer fix), `smoke.json` 5/5,
`rkfx-xr.mjs` 10/10 (GPU fires in both eyes, no post while presenting, soft depth reset in VR), `rkfx-motion.mjs`
7/7. groundwar / defencewar / rkfx / xr: in the closing entry.

## 2026-11-02 - Closeout (about 3 h of work; what is verified, what is OPEN)

**lookfx-after4** (`tools/runs/2026-11-02_15-48-47-lookfx-after4`, `VIEWS=bomb,wreck`, 2/3): the Mk 82 from 1200 m
now reads at the aim point (a hot pixel R - B = 90; R 202, under the bloom threshold because 1.5 km of the sky's haze
sits in front of a display-referred fireball, by the same `rkAerial` the terrain gets); the wreck fire blooms (R 255).
**FAIL, OPEN: the lit-puff check** (`07-lit-puff.png`): right half 124 vs left 132.8 luma, i.e. the sun side is NOT
brighter. Reading the picture: the puff is a dark blue-grey ball, lit mostly by the sky term; the sun term
(`uSunC * sun * .95` on albedo .35 = 0.42 display) is too weak to beat the sky behind it, and the puff texture's lumps
are not symmetric, so the half with more coverage reads darker whatever the light does. The sun term is now x 1.6
(not re-shot). Next step for whoever picks this up: re-run `VIEWS=wreck`, and if the halves still disagree, test the
shader with a flat (non-lumpy) texture or compare the same puff under a sun moved to the opposite azimuth.
**Not re-shot after the last tuning:** the 105 mm on the tank (HE albedo 0.24-0.40, alpha 0.7; the after3 picture is
still a black ball: `evidence/look-fx/tank-hit-fireball-after.png`), the SAM burst (no black phase now), the brass
size. `VIEWS=tank,sam` is the first thing to run.
**Regressions run on the branch:** smoke.json `?rk=0` 5/5, smoke.json 5/5, rkfx-xr 10/10, rkfx-motion 7/7, rkfx
(on, seed 7) 2/2 (`tools/runs/..-rkfx-on`), xr.mjs 38/38, groundwar.mjs 8/10 (FAIL "both sides fire since the
landing" and "the hover tank came ashore": AI / war-timing expects, no page errors), defencewar.mjs 4/5 (FAIL the
"MISSILE LAUNCH" feed line). **OPEN:** groundwar and defencewar were not re-run on the base head c9af354 under the
same load (three agents on the machine, 0-3 fps), so they are not yet confirmed as pre-existing; nothing in this
branch touches the ground war's shot counting or the SAM launch feed (the hooks are `war.tracer` -> `fx.tracer` and
`war.shoot` -> `fx.muzzle`, both additive and both absent with the kit off). rkfx-perf.mjs not run.
**Not done (OPEN):** heat shimmer near fires (needs a distortion pass in gamepost.js); a real-GPU cost figure; the
first-person rifle's brass (foot.js, Astra's); soft depth in XR (no post there); side-by-side composites
(`tools/sidebyside.mjs`; the pairs are separate files in `evidence/look-fx/`).

## 2026-11-02 - HELD by the coordinator: the smoke was an opaque black sphere (regression against the base)

**Finding:** the re-shot of d18a6e2 (`tools/runs/2026-11-02_16-37-22-lookfx-all`) showed the 105 mm smoke and the lit
puff as large, opaque, near-black balls with hard clipped edges, no sun side; the base's soft translucent grey puff
read better. Three causes, found with a probe scene (`tools/scenes/lookfx-probe.mjs`, run
`..._16-48-43-lookfx-probe`: one puff with the symmetric soft texture, the sprite shader's sun FORCED to the camera's
right, left and behind):
1. **The lighting itself is right.** Forced right: right half 148.5 vs left 133 (+15.5); forced left: -17; behind:
   both 165. So the view-space sign and the sun term are fine; the earlier "sun side darker" readings were the puff
   texture, not the light.
2. **The classic puff texture is asymmetric and edge-clipped.** `puffTex` draws 9 lumps at random centres with radii
   up to 0.36 of the canvas, so lumps run past the sprite edge (a hard silhouette once the puff is dense) and the
   coverage is lopsided (the half with more lumps reads darker against a bright sky whatever the light does). The
   classic look hid both at alpha <= 0.6 and few overlaps. The kit now uses its own `puffTexRK` (12 lumps kept inside
   the disc under a soft radial envelope; the classic pool keeps `puffTex`, `?rk=0` untouched) and the shader fades
   the alpha out over the outer 30 % of the sprite regardless of the texture.
3. **Far too much fireball.** (7 + 9 s) puffs of up to (6 + 3 soot) s + 3 m (30 puffs of 25 m for a 105 mm) at alpha
   0.7-0.85 with a heat alpha boost of up to 2.6 x: an opaque ball, black because 20 layers of albedo 0.3 under the
   ambient term alone (the sun was behind the camera's left in that view) compound to ~0.15. Now (5 + 4 s) puffs,
   1.2 s + 0.4 s^2 -> (4 + 2 soot) s + 2 m, alpha 0.55 (the base's explosion smoke is 0.55), heat boost <= 1.5 x,
   HE albedo 0.3-0.45 brown-grey, column 0.18-0.3 at alpha 0.5; wreck smoke stays sooty (0.1-0.2) at alpha 0.45-0.6
   so its lit rim shows. Sun term narrowed and strengthened (wrap 0.35, x 1.7, a flatter ball normal) so the lit
   side reads on a single puff.
**Evidence:** the after5 run and the pictures, below.

## 2026-11-02 - Regressions compared with the base under the same load

A detached worktree of the base head (`.claude/worktrees/look-fx-base`, c9af354) ran the same scenes right after the
branch, same machine load:
- **defencewar.mjs: branch 4/5, base 4/5, the same failing expect** ("MISSILE LAUNCH" in the feed): pre-existing, not
  this branch's (`tools/runs/..-defencewar` in both worktrees).
- **groundwar.mjs: base 9/10** (FAIL "the hover tank came ashore and joined the fight"): pre-existing. The branch's
  earlier 8/10 also failed "both sides fire since the landing" (a shot count over a window of war time at 0-3 fps);
  the branch re-run is in the closing entry.
- smoke.json (kit on) 5/5 and with `?rk=0` 5/5; rkfx-xr.mjs 10/10 (second runs, after the smoke fixes).

## 2026-11-02 - Closeout after the HELD fix

**Final re-shoots** (`tools/runs/2026-11-02_16-51-55-lookfx-after5` tank/sam/wreck/bomb/busy, `..._17-08-18-lookfx-after6`
tank/sam/wreck, `..._17-47-05-lookfx-after7` tank/wreck: 3/3): the lit-puff check passes **104.6 vs 71.5 luma (+33)**
with the wide forward-scatter wrap (the solid-ball wrap lit only the fading limb when the sun stood at 90 deg to the
view: run 17-08-18). Pictures, all opened and compared with the `-before` pair: `lit-puff-after.png` (sunlit right
side, dark left, soft edge), `tank-hit-flash-after.png` (red-orange burst, dust skirt, fragments, debris),
`tank-hit-fireball-after.png` (1.4 s: a translucent grey-brown cloud rolling up, lighter on top),
`tank-hit-smoke-after.png` (5.4 s: a soft translucent plume drifting off, as translucent as the base's puff with more
body), `sam-cloud-after.png` (a ragged grey airburst with trailing fragments; the dark centre is the puffs' overlap),
`wreck-huey200-after.png` / `-later` (a translucent wind-blown black plume with a lit rim rising from the village),
`bomb-fireball-after.png` (a hot orange point at the aim point through the haze), `busy-fight-after.png`.
**Opacity vs the base:** explosion smoke alpha 0.55 (base 0.55), column 0.5 (base 0.55), wreck smoke 0.45-0.6 (base
0.6), heat boost <= 1.5 x on the fireball puffs only (<= 0.5 s). The kit's puff texture peaks at 0.5 per lump under a
soft disc (the classic 0.55, edge-clipped).
**Regressions after the fix:** smoke.json 5/5, smoke.json `?rk=0` 5/5, rkfx-xr.mjs 10/10, defencewar.mjs 4/5 =
base 4/5 (same expect), groundwar.mjs 9/10 = base 9/10 (same expect: the hover tank ashore; "both sides fire" passed
on the re-run). Checks: syntax 787/787, types 553/553. rkfx.mjs / rkfx-motion / xr.mjs were run before the smoke fix
(2/2, 7/7, 38/38); the fix touched only the mix shader's lighting, the kit puff texture and spawn parameters.
**Still OPEN:** heat shimmer; real-GPU cost; the first-person rifle's brass (foot.js); soft depth in XR; rkfx-perf.
