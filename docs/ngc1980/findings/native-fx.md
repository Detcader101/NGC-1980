# ngc-fx: the effects as a simulation (branch ngc/native-fx)

### State (rewritten at every commit)
- Done, committed: all four goals of native-briefs/fx.md. fx.js whole + fxlook.js Streaks / WEAPON + gamefx.js CPU
  side (`src/{pool,decals,debris,streaks,gamefx,fx}.rs`, `tests/golden.rs`); renderkit/effects.js (`src/effects.rs`,
  `tests/effects.rs`; shader motion transcribed, no golden); main.js rotor wash (`src/wash.rs`); the damage views'
  emit rules (`src/dmgviews.rs`); fog.js (`src/fog.rs`, `tests/fog.rs`). Every test green; fmt and clippy
  (-p ngc-fx --all-targets) clean; `node tools/golden/all.mjs fx/` 5/5 deterministic.
- In progress: nothing.
- Next (outside this crate, see Requests): ngc-war's damagefx.rs to spawn into ngc_fx pools; the program to draw the
  draw lists below and call `rotor_wash` / `Fx::update` each frame.
- Trap: the exporters instrument renderkit/gamefx.js (a load hook adds a read-only `__peek`) and slice main.js's
  rotor-wash block out by two anchors; both throw if their anchor text moves. The exporter's camera for `setView`
  is made before the dice are seeded (three draws `Math.random` for an Object3D's uuid).

## Modules

| JS | lines | Rust | golden | values | bit-identical | worst | status |
|---|---|---|---|---|---|---|---|
| fx.js (Pool, Decals, Debris, createFx: every call) + fxlook.js Streaks, WEAPON + gamefx.js CPU side, RenderKit build | 431 + 118 + 135 | pool.rs, decals.rs, debris.rs, streaks.rs, gamefx.rs, fx.rs | fx/fx.look.json.gz: 8 scripts, 388 steps | 1,830,014 f32 + 246,808 f64 + 88,403 exact | f32 100 %; f64 99.994 % | 2.2e-16 (debris vz: a sine) | done |
| the same, classic build (?rk=0) | | | fx/fx.classic.json.gz: 5 scripts, 254 steps | 812,659 f32 + 43,972 f64 + 17,538 exact | f32 100 %; f64 99.998 % | 1.6e-16 | done |

| main.js `updateHeli` rotor wash (lines 1583-1595) | 13 | wash.rs | the `heliwash` script in both fx goldens (36 frames: land, sea, every gate) | 50,375 f32 + 9,982 f64 + 3,284 exact | 100 % | 0 | done |
| units/air/c130dmgview.js, sr71dmgview.js, rotary/ch46dmgview.js: the emit calls of `update` | 82 + 77 + 46 | dmgviews.rs | fx/dmgviews.json: 180 damage states, 503 calls | 3,198 | 100 % | 0 | done (the lamps / panels are the program's) |
| game/js/fog.js (createFog: update, intel, explore, reset, visibleAt, exploredAt, the texture bytes) | 70 | fog.rs | fx/fog.json: N 24, 34 calls from recorded states; N 112, 12 calls by hash | 121,300 | 100 % | 0 | done (FOG_GLSL / fogPatch are the program's) |
| renderkit/effects.js (PARTICLE_PRESETS, createParticleSystem) + gamefx.js systems (fire, ember, burst slots, wash) | 173 (+ 135) | effects.rs | fx/effects.json: presets, 11 systems by options, 10 validation cases, 30 gamefx systems | 14,816 f32 + 1,017 | f32 100 %; uniforms 99.1 % | 2.1e-16 (colours: sRGB pow) | done; `motion` / `quad` / `look` transcribed, no golden |

Bench assertions: no node bench drives fx.js or the RenderKit emitters (0 / 0).

How the goldens are made (`tools/golden/fx/_support/run.mjs`): fx.js runs under Node with a no-op 2D canvas (the
textures; nothing the simulation reads) and, for the classic build, a localStorage answering `tz_rk = 0`. Math.random is
mulberry32(seed). After every call of a script (`_support/scenarios.mjs`) the whole state is dumped: every pool's live
slots (and its `col` / `size` up to the high-water mark: see the first defect), the decals, the debris, the streaks,
the brass, the emitters, the GPU slots (closure state, read through an accessor the load hook adds), wind, shake, the
number of dice drawn. The Rust test loads the state before each call, draws the same number of dice, replays the call,
compares everything. Scripts: every recipe (land, sea, air), every WEAPON kind and an unknown one, options (oil, fire,
dust, soot, slow, air, colour, shake, crater, debris count), the emitter cap (72 burns), fires near and past the fog
(slot assignment, nearest first, the GPU burst refusing past the fog), a chimney switched off and on, an emitter
following something that then goes, smoulder, `clear`, debris from flight to rest on land and sinking at sea, the
rings' caps (905 wakes, 452 scorches, 163 casings, 703 debris, 905 tracers), both pools full (random replacement),
the rotor wash easing in and out over land and sea, reduced motion, `update(0)`.

The rotor-wash oracle is main.js itself: the exporter slices the block out of main.js between two anchors (the comment
line and `if (!piloted) return;`) and runs it with the heli state, the stub world and the seeded dice. It throws if
an anchor moves.

## JS defects carried
1. `Pool.kill` does not move `col` (the draw colour and alpha): the particle moved into a dead one's slot is drawn for
   the rest of that frame with the dead particle's colour and near-zero alpha (a one-frame blink). Likewise a new
   particle shows its slot's stale `col` and `size` until the next `update` (spawn writes neither). Ported as is.
2. `burn` caps the emitters at 71 (`length > 70` before the push) but `chimney` pushes without a cap, and a chimney can
   be the one `shift()` removes. Ported as is.
3. A GPU fire slot's opacity is `0.24 * min(1, e.t / 2) * fade` with `e.t` already decremented this frame: it goes
   negative for the frame the fire runs out. Ported as is.

## Left out (for the program)
- renderkit/fxlook.js's shaders (`POINT_VS`, `MIX_FS`, `ADD_FS`, the streak shaders), the classic `PVS` / `PFS_*`,
  `DVS` / `DFS`; the textures `softTex`, `puffTex`, `puffTexRK`, `decalAtlas`, the streak atlas; every THREE object.
- `setView`'s uniforms (`uScale = heightPx / (2 tan(fov / 2))`, the fog, the sun from the atmosphere): the port keeps
  only what the simulation reads (the camera position and fog distances for the GPU slots: `Fx::set_view`).
- `softDepth` (uniforms only).
- `muzzleLook` / `explodeLook` called directly in the classic build throw in the JS (no streaks); no caller does. The
  port's `muzzle_look` is a no-op there and `explode_look` panics.

## What the program draws (all `f32`, borrowed, nothing allocated per frame)
- `Pool::draw()`: `n` particles; `p` 3 (world position, m), `col` 4 (r, g, b, alpha with the fade applied), `size` 1
  (sprite size in metres; the shader's pixel size is `min(size * uScale / depth, 500)`), `heat` 1 (RenderKit lit
  pools only: a fireball's heat 0..1).
- `Decals::draw()`: `count` instances; `m` 16 (column-major instance matrix of a unit quad in XZ), `ad` 4 (0, 0,
  opacity, atlas tile 0 scorch / 1 ring / 2 foam / 3 oil).
- `Debris::draw()` (debris and brass): `count` instances; `m` 16 (unit box), `c` 3 (linear colour).
- `Streaks::draw()`: `n` instances; `aP` 3 (head), `aD` 4 (head minus tail, tile 0 streak / 1 star), `aCol` 4, `aW` 1.
- `GameParticles` (`fx.rk`): per fire slot `fire` / `embers`, per burst slot `s`, and `wash.dust` / `wash.spray`, each a
  `Sys` (visible, mesh position, uniform scale, `rkSize`, `rkOpacity`, `rkTime`).

| pool | capacity | per particle | spawned by |
|---|---|---|---|
| `add` (additive) | 5000 | p3 col4 size1 heat1 (+ v3 life L s0 s1 rgb3 a grav drag wind hd) | flash, explode fireball / hot gas / CPU sparks, impact sparks, flak flash + sparks, burning emitters' CPU flames |
| `mix` (normal) | 6000 | same | explode smoke / column / dust / spray, splash, impact puffs, flak puffs, trail, muzzleLook smoke ring, chimneys, burning emitters' tongues and columns, smouldering, smoky debris |
| `streaks` (RK) | 900 | aP3 aD4 aCol4 aW1 (+ v3 life L a0 grav fade) | flash (s <= 0.1), muzzleLook, tracer, explodeLook fragments, impact ricochets |
| `scorch` decals | 450 | m16 ad4 | explode / explodeLook (crater), impact on ground (15 %), callers (structures.js) |
| `water` decals | 900 | m16 ad4 | splash (ring + foam), explode shock ring and oil, impact on water, wake |
| `debris` | 700 | m16 c3 | explode / explodeLook |
| `casings` (RK) | 160 | m16 c3 | casing |

## The rotor wash: the call the program makes
Once per frame for the flown Huey while it is alive, after its physics step (main.js order: after the crash / ditch
checks, before the weapons), with `h: &ngc_air::huey::HueySim`:

    let k = ngc_fx::rotor_wash(&mut fx, &mut dice, &host,
        ngc_fx::Rotor { x: h.pos.x, z: h.pos.z, agl: h.agl, rpm: h.rpm(), thrust: h.thrust }, dt, &mut wash_t);

`wash_t` is main.js's `Z.washT`, an f64 the program keeps (0 at start). `host.is_water` is main.js's `waterAt`,
`host.ground_y` its `groundY`. Then `fx.update(&mut dice, &host, dt)` once per frame (dt 0 while paused).

## Requests
- ngc-war `damagefx.rs` draws the dice of every damage particle but spawns nothing: the program gets no smoke or fire
  from damaged parts until it spawns into `ngc_fx::Fx::add` / `mix` (`Pool::spawn`, the JS's arguments one for one;
  ngc-war would depend on ngc-fx, which depends on ngc-core only). The views' calls (`dmgviews.rs`) feed it.
