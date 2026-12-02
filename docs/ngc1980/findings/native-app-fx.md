# Findings: the effects on screen, second pass (branch ngc/native-appfx)

### State (rewritten at every commit)
- Third pass done and committed on ngc/native-appfx (merge of ngc/native db7cff1b at e7232e3c; see "Third pass"):
  (a) smoke billows / light / soot colour and fire tongues, seen a7 vs b7, a3, a16 vs b16, a14; (b) one streak for
  every round (`Effects::push_streak`, shotsdraw.rs + warfire.rs call it), far streaks 4.5 px bars, seen a15 (400 m
  stream) and a10 (600 m, end-on); (c) the war's debris / decals / fire slots, seen a16 (the ALBATROSS burning); (d)
  `far_floor`, seen a10; (e) the test menu's page "effects" (written, not opened in a picture).
- Not yet seen: a17 (the last fire change: puffs torn at any heat, flame slots dimmer), the far-tracer colour change
  (after a15), the menu page. Cost pair c1/c2 taken; c3..c8 (the second battle pair, none, --autofly) and a17 were
  stopped unrun (the keyboard busy for over half an hour): scratchpad appfx/after.sh has their lines.
- Next: the fire is still a soft orange mass at a wreck (a14): a flipbook flame texture is the step after this; the
  ship's fires burn at the waterline (warfire.rs, the war agent's); the haze with straight edges (graphics).
- Trap: pictures from the before build: C:\Users\jayjay\NGC-1980-native-fx-before (NGC_KEEP=1; scratchpad
  appfx/shotb.sh). Rebuilding release while a queued run starts can hand that run the new build.

## Third pass (2026-11-17): smoke and fire, one streak, far impacts, the war's leftovers, the menu
Pictures (C:\Users\jayjay\NGC-1980-native-fx\shots, before from the pre-pass build in ...-native-fx-before; the
same cameras): b7 / a7 `--fxtest explode:30:3` (smoke against sky and ground), b3 / a3 `explode:30:0.6` (the
fireball), b2w / a8 / a14 `wreck:30:12` (the column and the fire), b4 / a4 / a10 `NGC_ROUNDS=real --range gun:600`
(the door gun, chase), b5 / a5 the same `--cockpit`, b9 / a9 `tracer:400`, b1 / a1 and b6 / a6 the war, a11 / a12
`--war-cam strike`, b13 / a13 the fight from the orchestrator's camera without `--war-cam`.
- **(a) Smoke** (seen: a7 against b7): the "dark brown translucent blob" was the JS's brown tint on its explosion
  smoke lit mostly by the ground-coloured ambient, one soft sprite repeated. Now: each puff turned by its own seed
  and its edge eroded into billows by turbulence that rolls with its age (the seed and age ride in the vertex normal:
  `seed_normal`); the billows' slope bends the normal so they catch the sun; a narrower wrap (lit side, shaded
  side); a forward-scatter rim on thin edges toward the sun; a bluer sky ambient at 0.46 of the sun and a green-brown
  bounce below; soot neutral (the tint cut to a fifth) and no darker than 0.2 display, greying as it ages; the tan
  dust keeps its colour. a7: a grey cloud with lit tops and darker billows, over sky and over the hill.
- **(a) Fire** (a3 against b3; a8 still blobby, a14 is the retake after the last change): hot puffs lick upward
  (turbulence rising at 2.2 / s), tongue-shaped, hottest where whole and darkening through red to soot at their
  torn edges, capped below white (rk_hot at 0.75 of the heat, 1.25 x the sun's white); the wrecks' GPU flame slots
  as rising tongues with a white-yellow core while young (not separately seen: they sit inside the hot puffs). The
  flashes and fires already light the smoke and the ground (second pass, `lights`).
- **(b) One streak for every round**: `Effects::push_streak(head, dir, len, col, w)` (fxdraw.rs) is the one way a
  round is drawn; shotsdraw.rs (tracers at `scale::streak(speed)`, the rocket motor's flame) and warfire.rs (every
  round but a missile's body, at its own length rule) call it in blocks marked `fx-streaks`; their tracer cuboids
  and materials are gone (shotsdraw.rs `Look::{Tracer, Tracer20, Flame}`, `MIN_PX`, `TRACER_DOT_PX`; warfire.rs's
  private `FxHost` copy, now fxdraw's). `streak_mesh` holds every streak 4.5 px wide and lays one seen end-on across
  the view 4.5 px long (`DOT_PX`), a point and never a sliver. Seen: a1 / a6 report 6 and 9 rounds handed in at once;
  a far tracer stream in a9 (tracer:400); the door gun pictures caught no tracer in flight at the picture's frame
  (1 in 5 rounds, 0.96 s each): see "Not verified".
- **(c) What the war spawns** is drawn by the second pass's code since the merge: the war's `fx.explode` debris and
  craters, the scorch, the RenderKit fire slots that `fx.burn` takes (warfire.rs moves the emitter; gamefx.js's slot
  follows the emitter at `assign_fires` / `update`). The war's reports: a1 "18 debris, 6 scorch, 3 fire slots
  shown, 2 fires following units". Picture: see a11 / a12 / a13.
- **(d) Far impacts**: `far_floor` (fxdraw.rs step): a pool particle spawned since the last step grows to at least
  16 px (smoke, dust) or 7 px (flash, flame, spark) across at its full size, at most x8, its alpha up by the square root
  of the growth (to 0.85). Nearer than about 125 m (a 2 m strike dust at 1080p) nothing changes. a4: a strike at 600 m
  showed as an orange glint and faint dust (232 particles enlarged, x8 at most); the alpha raise came after it (a10).
- **(e) The test menu**: page "effects" (fxtest.rs `menu`): each `--fxtest` kind 30 m ahead of the camera as it
  stands, and "stop"; the menu closes on a choice. Not opened in a picture.
- **A straight-edged haze** over thin old smoke against the sky (b3 and a7 alike, upper right: a vertical and a
  horizontal edge): it is in the before picture too, so not this pass's; not traced (the post stack or the clouds'
  composite are the suspects: the graphics agent's).

## What is drawn now that was not
- **`--fxtest kind[:metres[:age]]`** (fxtest.rs): one kind of effect fired on a loop `metres` (30) in front of a free
  camera, every call ngc-fx's own: `explode` (`fx.hit('shell105')`), `bomb` (mk82), `impact`, `water` (rounds into
  the sea and a shell bursting in it), `muzzle` (an MG across the view: `fx.muzzle`, tracers, `fx.casing`),
  `cannon`, `wreck` (`fx.hit('wreck')`), `trail` (a missile: `fx.trail`, its motor as `fx.tracer`), `flak`,
  `tracer`, `battle` (a shell every 7 s beside a burning wreck: the cost case), `all`, `none`. Without `--cam`
  the camera places itself (HOME ISLAND's pad, the most even heading; `water`: the nearest shore). In a `--shot` run
  the effects step 1/60 s a frame and a firing falls `age` s before the picture: the same picture at any frame rate.
  `--autofly` flies the camera through the spot at 6 m/s. The report gains two `fxtest:` lines and a second
  `effects:` line (streaks, GPU slots, lights, emitters, debris, brass, decals).
- **Flames, sparks, flashes** (the `add` pool) added as light (the blend was wrong before: "Defects"), at `GLOW` 3
  times the sun's white: they outshine the sunlit ground and bloom.
- **The RenderKit's GPU slots** (gamefx.js through `fx.rk`): the burning wrecks' flame and ember slots (the nearest
  ten fires) and the spark bursts, from `ngc_fx::effects`'s motion; flames torn by effects.js's noise.
- **Streaks** (fxlook.js `Streaks`, its atlas computed pixel for pixel): tracers, muzzle stars, ricochets, burning
  fragments, as quads from tail to head turned about their axis to the eye.
- **Lights** of flashes, fireballs and fires on the smoke and the ground (see "Native departures").
- **Decals** (fxdecal.rs, fx.js's `decalAtlas` computed with its seed): scorch and craters on the ground, rings, foam,
  oil and the shock ring on the sea and land.
- **Debris and brass**: the pieces an explosion throws, bouncing and staying; the MG's brass.

Pictures (evidence/native-app-fx/): see the table at the end.

### What `warfire.rs` should call (it is another agent's file; it was not edited here)
- Drop its private `FxHost` copy: `use crate::fxdraw::FxHost;` is the same host (public tuple struct, `FxHost(&ground)`,
  `impl ngc_fx::Host`; `follow` answers None as its copy does). Or spawn through
  `Effects::spawn(&ground, |fx, dice, host| ...)` with the effects' own dice.
- Rounds: one path for both. war.js calls `fx.tracer(b, x, y, z, px, py, pz)` for every bullet each frame and
  `fx.muzzle(x, y, z, dir, s)` on each shot (s 0.5 MG, 0.8 jet gun, 2.5 shell); fxdraw.rs draws those streaks
  (white-hot core, glow in the round's colour, at least 2.5 px wide at any range). warfire.rs draws its rounds as emissive
  cuboids from an entity pool and calls `fx.flash` on shots: it should call `fx.tracer` / `fx.muzzle` instead and
  keep entities only for what has a body (missiles, bombs, shells in flight: war.js draws those as meshes).
- Missile trails: `fx.trail` every 50 ms leaves a dotted line at a missile's speed; every 0.5 m or so of the path
  (fxtest.rs's `trail` does 0.4 m) makes one line.
- Nothing else: lights, decals, debris and the GPU slots are drawn from whatever is spawned.

## Native departures
`NGC_FX_JS=1` (an environment variable; from WSL also `WSLENV=NGC_FX_JS`) turns every departure marked (switch) off,
for a picture of the JS's look beside the native one. Those not marked are forced by the engine.

| | the JS | the native build | why |
|---|---|---|---|
| soot (switch) | a puff keeps its colour to its death: a wreck's column is an opaque black pillar to the top | dark smoke (0.45 and brighter is left alone) greys toward 0.46 by `1.2 sqrt(t)` of its life and loses up to half its alpha (fxdraw.rs `soot_ages`) | soot dilutes as it rises and spreads; the black pillar against the sky was a look held back before |
| hot puffs (switch) | a fireball's and a fire's hot puffs are the smoke's round sprite, glowing | torn by effects.js's own flame noise, the more the hotter (puff.wgsl, mode 0, `heat`) | a soft glowing ball is not a flame; ragged tongues are |
| fire slots (switch) | 28 additive flames, tint doubled | the same at 0.45 of the colour (`FLAME`) | at full they add up to white in the engine's tone map; at 0.45 the core is yellow-orange and the edges red |
| smoke shading (switch) | each puff lit alone | the lit puffs' density on a 3 m grid; each puff's sun cut by the smoke between it and the sun, at most 85 % (`self_shadow`) | a column lit on one side and dark in its own shadow, a thick cloud with a dark core |
| lights (switch) | the effects light nothing | the four strongest clusters of flashes, hot puffs and GPU fires light the smoke (puff.wgsl `lp` / `lc`) and the ground and units (engine point lights, no shadows; 200 000 lm per unit of alpha x size^2, a 105 mm flash about 3e7 lm) (`lights`) | a flash lights the ground and the smoke round it for the fraction of a second it lasts; a fire glows on what is near it |
| sparks (switch) | dots (the additive pool's sparks, the GPU bursts) | short streaks along their velocity, 1/25 s of flight | what the eye keeps of a fast spark is a streak |
| tracers at range (switch) | a streak as wide as the round says (0.22 to 0.45 m): under a pixel past a few hundred metres | held at 4.5 pixels wide (`STREAK_PX`), its alpha cut by the fourth root of the widening, drawn as its core (a solid bar in the round's colour: puff.wgsl mode 2, `uv_b.x`) | the engine's TAA clamps each pixel's history to its 3 x 3 neighbourhood: a line under 3 px has background in every neighbourhood and a tracer living one frame keeps a tenth of itself (a9-tracer400 at 2.5 px: 30 tracers at 400 m, none seen; a15 at 4.5 px: the stream reads) |
| debris (switch) | unit boxes scaled | the box's corners pulled in by a fixed share per slot (0 to 45 %), flat-shaded triangles | boxes read as black cubes in the air; a chunk is not square |
| scorch (switch) | the atlas colour drawn unlit over the ground (black in sun and shade alike), a flat quad tilted to the normal | darkens the ground it lies on (multiply blend, the scorch's albedo over 0.12, never below a fifth), draped over the ground on a grid of up to 8 x 8 cells, 6 cm up | the ground keeps its own sun and shadow; a flat quad cuts into slopes |
| water decals (switch) | unlit | lit as a matt surface by the sun and the sky | foam in the sun is brighter than foam in shade |
| dust ring (switch) | the blast's shock ring is white on land as on sea | tinted dust (0.68, 0.58, 0.44) on dry ground | a blast on land throws a ring of dust, not of foam |
| smoke billows (switch) | one lumpy sprite, the same for every puff | each puff turned by its own seed (a hash of what it was born with, carried in the vertex normal with its age) and its edge eaten in and pushed out by turbulence that rolls as it ages; the turbulence's slope bends the normal (puff.wgsl mode 0) | a column of identical soft balls reads as a blurred blob; cauliflower billows catching the sun read as smoke |
| smoke light (switch) | a wide wrap (0.75), the sky and ground at 0.26 of the sun | a narrower wrap (0.45) so a column has a lit and a shaded side; a forward-scattering rim (Henyey-Greenstein g 0.6) on thin edges looking toward the sun; a bluer sky and a green-brown ground bounce at 0.46 | the shaded side of smoke under a clear sky is blue-grey, not brown; a backlit column has a bright rim |
| soot colour (switch) | the explosions' smoke tinted brown (blue at 0.78 to 0.9 of red) | the tint of smoke darker than 0.45 cut to a fifth (`soot_ages`): soot neutral black greying as it thins; the tan dust keeps its colour | brown means dust, black means burning fuel and explosive; the brown blob the orchestrator saw at the fight was this tint in the ground's light |
| flames (switch) | the slots' particles as torn round dots | tongues: wide at the root, narrowing upward, torn by turbulence that rises through them at 3.4 / s (the flicker); a white-yellow core while young and low, orange-red tips (puff.wgsl mode 1) | fire licks upward; a dot does not |
| rounds (switch for the width floor) | war.js draws its rounds as fx.js streaks; the program drew three ways (fxdraw.rs streaks, emissive cuboids in warfire.rs and shotsdraw.rs) | one streak for every round: `Effects::push_streak` (fxdraw.rs) from warfire.rs (every round but a missile's body) and shotsdraw.rs (tracers, the rocket's flame); at least 4.5 px wide; seen end-on laid across the view 4.5 px long (`DOT_PX`) | one look and one rule for every round; a cube seen end-on is a dot of no glow, a streak's core and glow read at any angle |
| far impacts (switch) | an impact sized for the JS's 135 m rounds at any range | a particle spawned since the last frame grows to at least 16 px (smoke, dust) or 7 px (flash, flame, spark) across at its full size (`far_floor`, at most x8); nearer than about 125 m nothing changes | on real rounds a strike is hundreds of metres out: its dust was a pixel or two, its flash nothing |
| fxtest's missile trail | (war.js puffs every 50 ms: 4 to 30 m apart at a missile's speed) | a puff every 0.4 m of the path | one line, not a string of beads (the war's trail is warfire.rs's: see the report) |
| GPU slots' range | they fade with the game's fog, 87 to 250 m | 2 to 4 km (`SLOT_NEAR`, `SLOT_FAR`) | the native world has no fog at 250 m |
| sprites | point sprites, capped at 500 px | quads turned to the camera, sorted far to near (lit) | engine |
| colour | display values, the JS's own sun and sky constants | the JS's display colour linearised times the engine's sun luminance (what a white matt surface in the sun returns) times `GLOW` 3 (flames, sparks, streaks) or `HOT` 1.8 (hot puffs) | the engine's light and exposure; GLOW makes a flash outshine sunlit ground and bloom |
| haze | `rkAerial` on every sprite | none | the engine's atmosphere is not applied to transparent things |
| the wash's ring | (effects.js: billows 0.8 to 3.7 m across) | twice that, as fxdraw.rs drew it before this pass (`SysLook::Wash`) | kept as seen and approved; the error is written down |

## Defects found in what was there
- **The additive pool was not additive.** The engine's `AlphaMode::Add` is the premultiplied blend (`src + dst * (1 -
  src.a)`); the old puff.wgsl returned the straight colour with its alpha, so a flame or spark would have been drawn
  "over" (darkening what is behind by its alpha), never added. Nothing spawned into `add` before the war, so it was
  never seen. Now the shader returns `colour * alpha` with alpha 0.
- **The RenderKit emitters' size.** effects.js's quad is `PlaneGeometry(1, 1)` (corners at +-0.5) times `rkSize` times
  the growth, added in view space after the model-view matrix (the mesh's scale moves the centres, not the size).
  fxdraw.rs drew the wash's billows with the system's size as the half width and multiplied it by the mesh scale:
  twice the JS's size. The new fire / ember / burst slots are drawn at the JS's size from the state's `rkSize`; the
  wash is left as it was seen and approved (a sheet, not popcorn) and the factor is written at `SysLook::Wash`.
- **A shader handle shared with the clouds.** `uuid_handle!(..0007)` was taken by clouds.rs; a second shader under it
  replaced the clouds' and the pipeline failed validation at the first frame (`multiply_mesh_pipeline`, "Buffer
  structure size 32 ... min_binding_size 16"). fxdecal.rs uses `..1980a17ef0c1`. Whoever adds a shader: grep
  `uuid_handle!(` first.

## Measurement note
At about 15:07 UTC three agents' picture runs were on screen together (the run script's idle wait let them start at
once). Fixed by 93ade2a0 (cherry-picked here as 9792c43b: a lock held through the run). Every number and picture in
this file was taken after that fix unless it says otherwise; the first fx1-explode run (15:07) was thrown away.

## Traps met
- **/tmp is a 7.7 GB tmpfs (memory).** The cost script's two copies of the unstripped program (870 MB each) filled it
  with everyone else's files (20:05 UTC): Claude Code's own output went with it. Big files go in the worktree's
  `native/target/`, never in the scratchpad.
- **`pkill -f <pattern>` kills the shell that runs it** when the pattern is in its own command line (exit 144).
- **Windows programs from WSL see only the variables named in `WSLENV`**: `NGC_FX_JS=1 WSLENV=NGC_FX_JS ...`.
- **A shader handle shared** (see Defects): grep `uuid_handle!(` before adding one.

## Cost
Third pass, frame ms medians at 1080p with `--priority high`, the same camera before (the pre-pass build) and after;
single runs unless named a pair (the PC shared with other agents' builds: about +-0.1 ms between runs):
| view | before | after | |
|---|---|---|---|
| `--fxtest battle:30:3` (a shell beside a burning wreck, 239 particles), alternated pair c1 / c2 | 6.01 | 6.26 | +0.25 |
| `explode:30:0.6` (b3 / a3) | 5.98 | 6.09 | +0.11 |
| `explode:30:3` (b7 / a7) | 6.02 | 6.16 | +0.14 |
| `wreck:30:12` (b2w / a8, a14) | 6.00 | 6.12, 6.14 | +0.13 |
| the war, the ALBATROSS burning, 3,700 to 4,100 particles (b16 / a16) | 5.91 | 6.20 | +0.29 |
| the war, the fight's camera (b13 / a13; b1 / a1 with `--war-cam battle`) | 6.25, 6.21 | 6.21, 5.97 | none seen |
| `tracer:400` (b9 / a9, a15: streaks only) | 6.22 | 6.19, 6.16 | none |
| the door gun at 600 m, chase (b4 / a4, a10) and cockpit (b5 / a5) | 6.15, 6.14 | 7.23 (once), 5.62; 6.10 | none (a4 not repeated) |
Every view holds 6.67 ms. What costs is the smoke's fragment work (the billows' turbulence, one more texture sample,
the derivatives): about 0.1 ms per wreck or shell in view at 30 m and 0.3 ms with a ship burning, 4,000 puffs. With
nothing spawned nothing runs (the layers stay empty and untouched; `far_floor` loops over no new particle).

## Not at the bar / not drawn
- **Fire at a wreck** (a14) is still a soft orange mass with brighter roots, though torn: the RenderKit's 28 additive
  quads and the hot puffs are soft shapes; MW2019's fire is a flipbook of real flame. The next step is a computed
  flame flipbook (a few frames of rising licks) sampled by the slots.
- **The ALBATROSS's fires burn at her waterline** (a16: `burning at -132,1.4,428`, inside the hull, the smoke rising
  through the deck): warfire.rs puts `fx.burn` at the ship's position plus an offset in her frame; the deck's height
  is missing there (the war agent's file).
- **Burning fragments' trails** are strings of beads (a3, a16: grey dotted arcs): fx.js's puff every so often along a
  fast fragment; a puff every metre or a streak would make one line.
- **Splashes** of debris into the sea are clusters of small white balls (a16): read as popcorn from 40 m.
- **The fireball** is a soft dome cut flat where it meets the ground (the soft-depth fade): no inner structure, no
  rolling; it reads as a fireball for the half second it lives, not as MW2019's.
- **The scorch** reads black at a grazing angle from 30 m (its multiply floor of 0.2 is lost in the ground's own
  shade); seen from above it is a dark patch.
- **Spray, foam and the wash over water** were looked at once (fx5-water: the splash column, two rings, foam): good;
  not from the air.
- **Smoke at 300 m** (g5, fy5) is a thin plume: the JS's sizes. Real wreck smoke at 300 m is a broader column.
- **TAA** smears what moves fast and thin (tracers, sparks): no motion vectors for transparent things.
- **Not looked at:** the cannon (105 mm muzzle), the bomb (mk82), flak from close, the casings landing, the smoke
  swallowing the camera (`--autofly` through smoke: only its frame time was taken), effects at night.

## Requests
None to the crates. (`Effects::spawn` and `FxHost` are the program's.)

## What a program should sound (for the sound agent: the calls carry all of it)
Each is a call into ngc-fx a program makes; the sound would hang off the same call. Positions in world metres.
- `explode(x, y, z, s, o)` / `hit(kind, ...)`: an explosion: position, size `s` (0.25 an M16 round's puff, 0.55
  20 mm, 2.4 a 105 mm shell, 2.8 a Mk 82), over water or land (the host says), in the air (`o.air`) or on the ground
  (low: `y - groundY < 2.5 + 2 s`), a fire left burning (`o.fire` seconds).
- `flash(x, y, z, s)`: a muzzle or a blast flash (s 0.1 a rifle, 0.6 a gun); `muzzle(x, y, z, dir, s)`: a gun firing
  along `dir` (s 0.5 MG, 0.8 jet gun, 2.5 105 mm).
- `tracer(b, x, y, z, px, py, pz)`: a round passing (its path this frame: a supersonic crack when it passes near the
  ear, `fx.ear`).
- `impact(x, y, z, kind)`: a bullet hitting ground, water or metal.
- `flak(x, y, z)`: an airburst. `splash(x, z, s)`: something falling into the sea. `casing(...)`: brass landing
  (the debris pool's `update` knows when a piece lands: a request on ngc-fx for a landing event would be needed).
- `burn(x, y, z, secs, s)` / `chimney`: a fire burning (a loop at the emitter's position while `t > 0`, size `s`).
- `fx.shake`: the camera's shake, already summed from near explosions (0 to 1.5).
