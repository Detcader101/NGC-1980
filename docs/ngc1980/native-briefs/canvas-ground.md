
## Your drawings and the models left over: the ground vehicles (crate `ngc-models-ground`, which exists)

Worktree `/home/jayjay/thrust-zarch/.claude/worktrees/native-canvas-ground`, branch `ngc/native-canvas-ground` (created from the current `ngc/native`). Findings file: continue `docs/ngc1980/findings/native-models-ground.md` with a section "Canvas drawings and air defence" (read the file first: it names every canvas texture the model port left, with size and recipe in each model's `canvases`, and lists the air-defence sites as not started). Exporters: `tools/golden/models/canvas-ground-<module>.mjs` and `tools/golden/models/ground-defence-<module>.mjs`; goldens: `native/golden/models/`. Read `canvas.md` (the contract every canvas port follows) and `models.md`, and take `ngc-models-air`'s and `ngc-models-naval`'s canvas ports as the worked examples (`canvas_names()` / `draw_canvas(name, measure)` on each model, `redraws` for a face that changes).

**Why.** Four vehicles stand by the pad in the native program (M151A2, M35A2, M60A3, M113A2) with their stars, bumper numbers, stencils, number plates and dashboard faces missing: every canvas-drawn surface shows as a blank dark plate. And the missile sites and guns that defend the islands do not exist as models at all.

**Goal, in order:**
1. `units/wheeled/modelkit.js`'s drawing half (the star, the stencil and number-plate helpers, whatever `CanvasTex` recipes the kit makes) as recorded calls.
2. The player's vehicles' own canvases: `m151model.js`, `m35model.js`, `cabin.js` / `interior.js` (the dashboard's gauge faces: static faces as tapes; live ones as `redraws` driven by the plain values the JS's update reads: name the `ngc-ground` state field for each), then `tankmodel.js`, `m113model.js`, `tankinterior.js` and the stations' plates.
3. The village cars (`civmodel.js`: plates, badges) and the boxcar.
4. **Air defence as models** (the vehicle brief's goal 5, not started): `units/defence/kit.js` (104 lines) and `models.js` (436): the launchers, radars and guns as `ngc_geo::Model` with their traverse and elevation parts and what drives each; `sam_sa2.js` / `sam_hawk.js` / `sam_talon.js` only where they build or move geometry (their behaviour is in `ngc-war`: do not port it again). Their canvases too.

Not yours: `native/app/**`, `ngc-raster`, `ngc-canvas` (if the recorder lacks a call, say so and work round it locally as `canvas.md` says); any change to the geometry, materials or names already ported (the model goldens must keep passing unchanged); `armorsight.js`'s overlay and thermal shader (the program's).

**Report additionally:** per vehicle, the table of canvases (name, size, static or redrawn and by what, calls on the tape, golden values, bit-identical share); per air-defence site, totals (objects, meshes, triangles), the moving parts and what drives them, the named places; every canvas and module you did not port and why.
