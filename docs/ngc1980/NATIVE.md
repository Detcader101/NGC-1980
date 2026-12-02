# NGC-1980 native: the Rust port

Jay Jay, 2026-11-10: "I would like to port this to native rust no matter how long it takes."

The JS / three.js game in `game/` is the **reference build**: the specification and the test oracle. The native game
is built in `native/` on the long-lived branch `ngc/native`. Status, measurements and open items:
`docs/ngc1980/findings/native.md`. This file is the contract every porting agent works to; briefs point here.

## Better than the reference, not a copy of it (2026-11-14)

Jay Jay, 2026-11-14, about 17:25 UTC: "please use your smarts and understand I want every feature to be improved, communicate this to the agents and in whatever previous and to be claude documentation and design bibles etc." Earlier, 2026-11-13: "feel free to rejig anything to make it more authentic, because i want to make a military sim like game that looks good like mw2019. kinda a mix between DCS and such."

And the goal, in his words the same evening (about 17:40 UTC): "use your fable 5.2 smarts to sweep over the whole codebase while doing this native rust port, if you think something could be better: do it. My goal is a smooth, realistic authentic game that combines the looks and feel of codmw2019, the sandbox of Arma reforger and the depth of dcs. document this."

**The goal: a smooth, realistic, authentic game with the looks and feel of Call of Duty: Modern Warfare (2019), the sandbox of Arma Reforger and the depth of DCS.** Every decision in this port is measured against that sentence. What each part asks of the work, and the list of what would bring the game closer, is `docs/ngc1980/SWEEP.md`: a standing sweep of the whole codebase (the JS reference and the native build) that every agent feeds through its report's "Improvements" and the orchestrator works through. **The mandate is to act:** where something could be better and the change can be proven (a picture, a frame time, a spectrum, a scripted check, a test), it is made, as a native departure, without waiting to be asked.

So the JS game is the reference for **what the simulation computes**, and no longer the ceiling for **what the player gets**:

- **The engine-free crates** (`native/crates/**`) are ported to the parity standard below, unchanged. They are how we know the flight models, the war, the ballistics and the sound graphs are right. No golden is loosened, the JS is not edited, and an improvement is never mixed into a port.
- **The program** (`native/app/**`) and everything the player sees, hears and touches is to be better than the JS game: the look (the Modern Warfare 2019 target, `docs/ngc1980/MW2019-LOOK.md`), the sound (weight, space, the rotor's chop), the controls (a binding for every function, the same views and conveniences on every craft, a screen that shows and tests the bindings), the feedback, the frame rate, and the means to test all of it without a hand on the keyboard.
- **A native departure** is the unit of improvement: named, written down in the findings (the JS's behaviour, the native one, why, and how to get the JS's back for comparison), switchable where that is cheap, and proven by what can be measured (frame times, pictures, spectra, a scripted check) since nobody but Jay Jay can play or listen. Where an improvement needs something the engine-free crates lack, it is added there as a new, separately named function or option that leaves the ported path bit-identical.
- **Every agent's report ends with "Improvements"**: what it improved, and what it saw that should be and did not do.

The orchestrator keeps the list of improvements wanted and done in `docs/ngc1980/findings/native.md` ("Improvements over the JS game").

## A second purpose: the arena (2026-11-23)

Jay Jay, 2026-11-23: the simulation is also to be an arena in which AI agents play against people and against each
other on a ladder, as a benchmark of models, the agent seeing "a rapidly updating yaml that gives the same
information that the human would be able to gather from the rendered game version". The document is `ARENA.md`. For
this contract it means: **a crate's simulation must run without the rendering program and give the same result from
the same seed and inputs** (what the parity rules below demand of the ported crates holds for native features too),
and **what joins a crate's dynamics to the world is written so that a server can use it, not only the program** (new
craft hosts keep their rules in a crate and their drawing in the program).

## Layout

```
native/
  Cargo.toml              workspace root (orchestrator's; ask before editing)
  .cargo/config.toml      Windows cross-build linker
  crates/
    ngc-core/             JS-compatible maths (jsmath), three.js maths (three), the game's seeded generators (rng)   [orchestrator]
    ngc-golden/           reads golden traces, compares with a tolerance (dev-dependency)     [orchestrator]
    ngc-world/            the ground: terrain, air base, roads / towns / farms (`Net::island_h`), sea routes, forest,
                          colliders and floors (`Solid`), building plans, doors; findings/native-world.md
    ngc-infantry/, ngc-radio/                                                                 [Sol]
    ...one crate per domain as it is ported
  app/ngc-app/            the game program (binary ngc1980): window, renderer, input. The only place an engine crate
                          may appear; not in the workspace's default members                          [orchestrator]
  tools/win-run.sh        build for Windows, copy to %USERPROFILE%\NGC-1980-native, run on the Windows GPU
  golden/<domain>/        what the JS computed (written by the exporters, committed)
tools/golden/
  lib.mjs                 shared exporter helpers (writeGolden, sampler, seedRandom, nanAsNull, useThree)
  all.mjs                 runs every exporter twice and fails on any difference
  <domain>/<module>.mjs   one exporter per JS module
```

## The parity standard

1. **Golden traces.** An exporter runs the JS under Node (no browser), records inputs and outputs and writes
   `native/golden/<domain>/<module>.<set>.json`: `{ schema, module, js_commit, seed, cases: [{ name, input, output, steps? }] }`.
   `js_commit` is the last commit that touched `game/js`. Exporters are deterministic: `node tools/golden/all.mjs`
   runs each twice and compares the bytes.
2. **Numbers.** Every exported number is finite. Where the JS really produces NaN and the port must reproduce it,
   the exporter marks the field with `nanAsNull()`; `null` in a golden means NaN on purpose. JSON cannot carry the sign
   of a zero, so the comparison treats `-0` and `0` as the same.
3. **Tolerance.** `Tol::DEFAULT`: 1e-9 relative with a 1e-12 absolute floor. Code that only uses `+ - * / sqrt floor`
   and the integer coercions is expected to be **bit-identical** (`Tol::EXACT`) and is tested as such. Values that the
   JS keeps in a `Float32Array` are compared with `Tol::F32` when a transcendental function is upstream of them.
4. **Stepped simulations** are compared **one step from each recorded state** (the test feeds the JS state in and
   compares the state after one step), never as a free run: drift can then neither hide nor fake a difference. Long-run
   behaviour is covered by porting the node bench's own assertions unchanged as Rust tests.
5. **No waived tolerances.** A JS defect is ported as it is, with a comment, and listed under "JS defects carried"
   in the findings file. Fixes come after parity. A value outside the tolerance may stay in exactly two cases,
   both traced to their cause (which operation, which step, why it is magnified) and both listed under "Tolerance
   exceptions" in findings/native.md by the orchestrator:
   - **(a) an output that feeds nothing**: the test names that single record and fails on any other. One exists
     (ngc-ground, a near-singular drivetrain solve).
   - **(b) a boundary crossing**: a quantity that is exactly at a threshold in one build and one unit in the last
     place past it in the other (the unit comes from a sine or cosine where libm and V8 differ), fed to something
     that is not smooth there (a square root at zero, a comparison). No tolerance covers that: the step is the same
     physics on the other side of the threshold. The test accepts such a value **only by its signature** (the
     boundary quantity is exactly at the threshold on one side and within 1e-15 of it on the other, checked in the
     test for the unit the value belongs to), prints every one it let through, and fails on anything else. A node
     bench check whose outcome a free run's chaos then decides is kept, unchanged, as an `#[ignore]`d test with
     the reason. One exists (ngc-war, the STRIDER's step period at walking speed).
   Neither case is a licence to widen a tolerance: both would vanish with a sine and cosine that are V8's bit for
   bit, which is glibc's routine as V8 bundles it (LGPL), not ported.

## Porting rules

- Simulation numbers are `f64`; typed-array stores keep their JS width (`Float32Array` -> `f32`, `Uint8Array` -> `u8`).
- Keep the JS **order of operations**: write each expression with the same shape (Rust and JS share precedence and
  associativity for `+ - * /`). Do not simplify, reorder, fuse (`mul_add`) or hoist arithmetic.
- Call `ngc_core::jsmath` for `min max round hypot sin cos atan2 exp pow ...` and for `| 0`, `>>> 0`, `Math.imul`,
  `Math.fround`. The std methods differ from JS in corner cases (NaN in `max`, halves in `round`) and the platform
  maths libraries differ from each other.
- **`Array.prototype.sort` and numbers as strings are `ngc_core::jsutil`.** A JS comparator that is not consistent
  (`a < b ? -1 : 1`, `a > b`, anything that never answers "equal" the same both ways) leaves elements where V8's exact
  sequence of comparisons puts them: use `jsutil::v8_sort` (fewer than 64 elements; it panics above, and a consistent
  comparator there is a stable `sort_by`). A number turned into a string (a map key, a sort key, a label that is
  compared) is `jsutil::js_num_str`, not `format!`: JS switches to exponent notation outside 1e-6..1e21 and breaks
  ties between two shortest digit strings the other way (it matters for numbers that came out of a `Float32Array`).
- Randomness: the generator the JS used, from `ngc_core::rng`, seeded the same way. An exporter that needs dice
  replaces `Math.random` with `seedRandom(seed)`.
- Simulation and geometry crates are **engine-free**: no renderer, window, audio-device or engine crate.
- **Vectors, quaternions, Euler angles and matrices are `ngc_core::three`**, never glam or another vector library in a
  simulation crate. It is three.js r170 (the vendored revision) method for method in `f64`, bit-identical to three
  wherever no sine or cosine is inside (measured: 123 methods, 25,994 values). A general library forms `lerp`, the
  quaternion product, `slerp`, vector-by-quaternion and the Euler conversions differently and disagrees in the corners
  (a zero vector normalises to zero in three). How to read a chain: three mutates and chains
  (`a.copy(b).add(c).multiplyScalar(2)`), the port's types are `Copy` values (`a = b.add(c).multiply_scalar(2.0)`);
  `setFrom...` / `make...` are associated functions (`Quaternion::from_euler(e)`, `Matrix4::compose(p, q, s)`);
  `lookAt`, `setPosition`, `copyPosition` keep the rest of the matrix and take `self`. `THREE.Object3D` hierarchies
  (a rig, a turret on a hull) are `ngc_core::three::Graph`: objects are ids, `g[id].rotate_x(a)` for what touches one
  object, `g.update_matrix_world(id, force)` / `g.get_world_position(id)` for what walks the tree; `rotation` and
  `quaternion` stay in step through `set_rotation` / `set_quaternion`, and the cached matrices go stale exactly as
  three's do. A method that is missing: add it
  from game/vendor/three.module.min.js with a case in tools/golden/core/three.mjs (ask in the mailbox; ngc-core is the
  orchestrator's). glam appears only where numbers are handed to the renderer.
- Same axes and units as the JS: right-handed, Y up, metres, seconds, radians.
- A new crate takes `[lints] workspace = true` in its manifest: the workspace switches off the clippy lints that would
  reshape a ported expression (`manual_clamp`, `approx_constant`, ...). Do not "fix" a JS literal or ternary to please
  a lint; add the lint to the workspace list instead (ask in the mailbox).
- State the JS keeps between calls (module-level scratch objects, lazily baked tables) is kept the same way when it
  can change a result; say so in a comment.

## Porting a module

1. Read the JS module and its node bench. Note what it imports, what state it keeps, where it draws dice.
2. Write `tools/golden/<domain>/<module>.mjs`; run `node tools/golden/all.mjs <domain>/`.
3. Port into the domain's crate, expression by expression. Unit tests for the corners; `tests/golden.rs` replays
   the goldens and prints the bit-identical share (`cargo test -p <crate> -- --nocapture`).
4. Port the bench's assertions as Rust tests.
5. Log the result in the findings file: cases, bit-identical share, worst error, defects carried.

## Domains and their briefs

One port agent per domain, each on its own branch and worktree off `ngc/native`, reporting a head hash; the
orchestrator checks the merge (`cargo test`, fmt, clippy, `node tools/golden/all.mjs`) and merges into `ngc/native`.
A brief is `docs/ngc1980/native-briefs/common.md` followed by the domain's file (the agent is told to read both):

| Domain | Crate | Branch | Brief | State (2026-11-11 00:30 UTC) |
|---|---|---|---|---|
| world: terrain, air base, roads, towns, nav, forest, colliders | ngc-world | ngc/native-world | world.md | merged (islandH hash-equal to the JS); next: world/life.js after sim/zone.js |
| flight models, then AI pilots / damage / airlift / air war / helicopter controls | ngc-air | ngc/native-air (merged), ngc/native-air2 | air.md, air2.md | both passes merged |
| geometry kit (three's BufferGeometry, primitives, curves, shapes, Earcut, extrusion, the game's kits) | ngc-geo | ngc/native-geo | geo.md | merged (all buffers hash-equal) |
| infantry, people, voice, radio | ngc-infantry, ngc-radio | ngc/native-infantry-rs (Sol / Codex, mailbox .git/agent-chat/CHAT.md) | CLD-20261110-001 | first batch merged; continuing |
| ground vehicles (wheeled, tracked) | ngc-ground | ngc/native-ground | ground.md | merged (both cores, four benches); left: ground.js, wheeledenv, armorworld + armorgamebench, the glue that needs the war's hit interface |
| sea and ships, deck operations, sea life | ngc-naval | ngc/native-naval | naval.md | merged (sea, ships, deck operations, birds); left: the fish simulation, war.js deckFrame |
| the war: sim/**, economy, commanders, ground war, runaway, air defence | ngc-war | ngc/native-war, -war2 (merged), ngc/native-war3 | war.md, war2.md, war3.md | four passes merged (zone, tech tree, rules, commanders' think, orders, air defence, island set-up, battle maps, the RUNAWAY machines and squad AI, MBT tracks, the ground war's host, casevac, damagefx, wingman); left: war.js's tick, strike.js, the Marine adapter over ngc-infantry |
| unit models (every aircraft, vehicle, ship, building) on ngc-geo, as `ngc_geo::Model` | ngc-models-air, ngc-models-world, ngc-models-naval | ngc/native-models-huey, -huey2, -jets, -world (merged), ngc/native-models-ships | models.md + models-<family>.md | UH-1H, the fixed-wing aircraft, the built world, the ships, the ground vehicles merged; left: the air-defence sites, ship and building interiors |
| 2D drawings (canvas textures) on ngc-canvas | the model crates | ngc/native-canvas-air first | canvas.md + canvas-<family>.md | recorder, rasteriser, the UH-1H cockpit, the aircraft markings, the ships, the F-14A / F/A-18A / SR-71A cockpits merged; the C-130 and CH-46 cockpits, vehicles, UI maps queued |
| the program: renderer, materials, sky, sea, input, audio, UI, XR | app/ngc-app | ngc/native | orchestrator | the zone, the air base, the UH-1H flown, a static flight line; no sound, sea, XR yet |

## 2D drawings (canvas textures)

Instrument faces, lettering, markings and decals are drawn by the JS on 2D canvases. They are ported as **calls**:
a drawing function takes an `ngc_canvas::Ctx2d` and makes the JS's calls in the JS's order; goldens compare the
recorded tapes with a recording canvas under Node (`tools/golden/canvas/_support/tape.mjs`). `ngc-raster` turns a
tape into pixels for the program with the machine's fonts; it is checked against Chrome with
`tools/canvas-ab.mjs`, never bit for bit. The contract for agents: `native-briefs/canvas.md`.

## Commands

```
node tools/golden/all.mjs            # regenerate and verify every golden
cd native && cargo test              # all crates against their goldens (add -- --nocapture for the bit-identical shares)
cd native && cargo fmt --all --check && cargo clippy --all-targets   # both stay clean
native/tools/win-run.sh -- --shot 'C:\Users\<you>\NGC-1980-native\shots\a.png'   # build, run on the GPU, screenshot + frame times
```

## Milestones

M0 toolchain, workspace, harness, first module end to end, engine spike. M1 simulation core at parity with every
node bench. M2 first flyable native build (Huey / Tomcat, island, sky, sea, HOTAS, engine audio). M3 geometry kit and
every unit model (blueprint fits re-run on native renders). M4 war, commander, radio desk, UI, on foot, voices.
M5 OpenXR. M6 parity gate against the scene suite; native becomes the main build.
