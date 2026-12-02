
## Your models: the fixed-wing aircraft (crate `ngc-models-air`, which exists)

Worktree `/home/jayjay/thrust-zarch/.claude/worktrees/native-models-jets`, branch `ngc/native-models-jets` (created from the current `ngc/native`). Findings file: continue `docs/ngc1980/findings/native-models-air.md` (read it first: how the UH-1H was done is your worked example, including building under Node, the canvas stub, the texture bake, generated data files, pairing unnamed objects by traverse order). Exporters: `tools/golden/models/<module>.mjs`; goldens: `native/golden/models/`.

**State.** The UH-1H (hi-fi and classic models, animation, sight, skin textures byte for byte, the cockpit) is ported and the native program flies it. `ngc_geo::gamemats` (the material factory), `ngc_geo::model` (`Model`, `Material`, `Texture`, instances), `ngc_geo::loftkit` and `airkit` (units/air/loftkit.js, meshkit.js) exist.

**Goal, in order:**
1. **The F-14**: `units/air/f14trace.js` (data), `tomcatgeo.js`, `tomcatmodel.js` with its animation (wing sweep, gear, flaps, hook, nozzles, control surfaces, stores) and `storesgeo.js`. It is the player's jet: the result that matters most.
2. **The F/A-18**: `game/js/jetmodel.js` `buildJetMesh` (the Hornet and its squadron markings by `fsd`) with `units/air/hornetgeo.js`, `fa18trace.js`, its animation.
3. **The C-130**: `units/air/c130model.js` (835 lines), `c130trace.js`, animation (props, ramp, gear, flaps).
4. **The SR-71**: `units/air/sr71geo.js`, `sr71model.js`, `sr71trace.js`.
5. **The RUNAWAY aircraft**: `units/air/rwmodel.js`.
6. If time remains, the cockpits as geometry and placement (instrument faces are canvas drawings: name them): `units/air/tomcatcockpit.js` (924 lines) first, then `game/js/jetcockpit.js`, `c130cockpit.js`, `sr71cockpit.js`; `gaugekit.js`.

Textures that are per-texel arithmetic are ported byte for byte like the Huey's; canvas-drawn ones (text, markings drawn with the 2D API) are named and listed. Crew figures are another agent's: placements only.

**Report additionally**, per aircraft: totals (objects, meshes, vertices, triangles per LOD band, materials by role), the names of the parts its animation moves and the state struct it reads, every texture / shader name left for the renderer.
