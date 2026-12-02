
## Your models: the UH-1H (new crate `ngc-models-air`)

Worktree `/home/jayjay/thrust-zarch/.claude/worktrees/native-models-huey`, branch `ngc/native-models-huey` (created from the current `ngc/native`). Crate `native/crates/ngc-models-air` (manifest like `ngc-world`'s; dependencies `ngc-core.workspace = true`, `ngc-geo.workspace = true`; dev `ngc-golden.workspace = true`). Findings file: `docs/ngc1980/findings/native-models-air.md`. Exporters: `tools/golden/models/<module>.mjs`; goldens: `native/golden/models/`.

**Why this one first.** The native program already flies the UH-1H on the ported flight model, as nine boxes and a disc. The real model replaces the boxes: it is the first thing the player will see that is the game.

**Goal, in order:**
1. `ngc_geo::gamemats` (see the model contract: it does not exist yet; you write it).
2. `game/js/stationtable.js`, `game/js/hueycabin.js`, `game/js/uh1trace.js` (data), `game/js/hueygeo.js` (the lofted fuselage: it has its own copy of the loft code; `ngc_geo::loftkit` is the same idea, compare before duplicating).
3. `game/js/hueyhifi.js` `buildHueyHiFi` (907 lines): **the model the game shows** (`buildHueyMesh()` in `hueymodel.js` returns it when RenderKit surface is on, the default), with its `animate(S, dt, time, inside)` and the `shell` / group handles it returns. This is the result that matters most.
4. `game/js/hueymodel.js`: `buildHueyMesh`'s options and the classic model `buildHueyClassic` (the fallback, lower priority), `game/js/hueysight.js` if it is geometry.
5. If time remains: `game/js/hueycockpit.js` (914 lines: the cockpit shell, panel, pedestal, seats as geometry; the instrument faces are canvas textures: name them, do not draw them).

Node tools that already build and measure this model, useful for how to load it and as extra assertions: `tools/hueyfit.mjs` (the three-view fit against the trace), `hueyoverhead.mjs`, `hueypanel.mjs`, `hueypedestal.mjs`, `hueypilot.mjs`, `hueytrace.mjs`.

The crew (`crewGeometry`, `crewMaterial` from `interiors/crewfig.js`, `FIG` from `units/infantry/meshkit.js`) is another agent's: port the seat placements as named empty objects.

**Report additionally:** the model's totals as the program will need them (objects, meshes, vertices, triangles, materials by role), the names of the parts `animate` moves, and every texture / shader name you left for the renderer.
