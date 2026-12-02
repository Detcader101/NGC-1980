
## Your domain: effects (new crate `ngc-fx`)

Worktree `/home/jayjay/thrust-zarch/.claude/worktrees/native-fx`, branch `ngc/native-fx` (created from the current `ngc/native`). The crate's skeleton exists: `native/crates/ngc-fx` (a manifest and an empty `lib.rs`; other crates can already name it as `ngc-fx.workspace = true`). Findings file: `docs/ngc1980/findings/native-fx.md` (new). Exporters: `tools/golden/fx/<module>.mjs`; goldens: `native/golden/fx/`.

**Why.** The native program has no effects at all: no dust under the Huey's rotor, no spray over water, no smoke, fire, tracers, explosions, scorch marks or wakes. The JS's effects are a simulation (pools of particles, debris that bounces and stays, decals that never go away, emitters that burn for minutes) with a look on top. The simulation is yours; the program draws what you hand it.

**Goal, in order:**
1. `game/js/fx.js` (431 lines), the CPU side whole: `Pool` (spawn; update with gravity, drag, wind, heat; the ring and its caps), `Decals`, `Debris` (bounce, rest, smoky trails), `Streaks`, the emitters (`burn`, `chimney`), and every call on `createFx`'s object (`flash`, `hit` with the `WEAPON` table, `muzzleLook`, `tracer`, `muzzle`, `casing`, `explode`, `explodeLook`, `splash`, `impact`, `flak`, `wake`, `trail`, `downwash`, `update`, `clear`). `Math.random` is the JS's: take the generator from the caller as the other crates do, and record with a seeded one. Golden: scripts of calls and `update(dt)` steps, comparing after each step what the JS has written into its buffers (each live particle's position, size, colour, alpha, heat and the rest), the decals, the debris, `shake`.
   **What the program needs out of it:** for each pool a flat draw list per frame in the JS buffers' layout, filled without allocating. Name every attribute and what it means in the findings.
2. `renderkit/gamefx.js` (135): the fire slots (which burning emitters get one, nearest first), the burst slots (round robin), the rotor's downwash emitter (`downwash(x, y, z, k, wet)`: dust over land, spray over water), reduced motion. And as much of `renderkit/effects.js` (173: `PARTICLE_PRESETS`, `createParticleSystem`) as is rule and number: the presets, an emitter's parameters, a particle's motion as a function of its age and seed. That motion lives in a vertex shader in the JS: write it as a Rust function the program's shader can be checked against, and mark it "transcribed, no golden" (a JS mirror of the shader written by you is not an oracle).
3. The callers' rules where they are numbers: main.js's rotor wash inside `updateHeli` (about lines 1570 to 1595: when the Huey raises dust or spray, and how strongly), and where the damage views put their smoke and fire (`units/air/c130dmgview.js`, `sr71dmgview.js`, `rotary/ch46dmgview.js`) as far as it is positions and rates handed to `fx`.
4. If time remains: `game/js/fog.js` (70 lines: the fog of war's grid, `visible` and `explored`).

**Left for the program (list each with the data it is given):** `renderkit/fxlook.js` (the sprites' shading), the textures (`softTex`, `puffTex`), every THREE object, `setView`, `softDepth`.

**Report additionally:** a table per pool (capacity, attributes per particle, who spawns into it), and for the rotor wash the exact call the program must make each frame from the helicopter's state (name the `ngc_air` fields).

`ngc-fx` depends on `ngc-core` only, unless a rule you port needs a type from another crate (say which and why).
