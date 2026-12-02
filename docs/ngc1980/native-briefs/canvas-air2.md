
## Your drawings and instruments: the jets' cockpits (crate `ngc-models-air`, which exists)

Worktree `/home/jayjay/thrust-zarch/.claude/worktrees/native-canvas-air2`, branch `ngc/native-canvas-air2` (created from the current `ngc/native`). Findings file: continue `docs/ngc1980/findings/native-models-air.md` (read first: "ngc/native-canvas-air: Canvas drawings" with its "Next on this domain", and the cockpit sections of the jets' port: the builds of `tomcatcockpit.js`, `jetcockpit.js` and `sr71cockpit.js` are ported with their hit boxes, lamps and named canvases; their `update()` is not). Exporters: `tools/golden/models/canvas-<module>.mjs` and, for the updates, beside the existing cockpit exporters; goldens: `native/golden/models/`.

**Why.** The player's layers for the F-14A and the F/A-18A are ported and merged (`ngc_air::tomcatplay::TomcatPlay`, `ngc_air::jetplay::JetPlay`: read what state they expose in `docs/ngc1980/findings/native-air.md`, third pass). The native program is about to put a pilot in them, and their cockpits are still dark plates with nothing moving: the UH-1H's cockpit shows what done looks like (`src/hueycockpit.rs` `update`, `src/hueydraw.rs`, `tests/canvas_hueycockpit.rs`, exporter `tools/golden/models/canvas-hueycockpit.mjs`): imitate it.

**Goal, in order:**
1. **The F-14A's front cockpit** (`units/air/tomcatcockpit.js`, 951 lines): `update()` (needles, drums, lamps, the stick and throttles, whatever it moves, and which canvases it redraws), then every canvas: `drawArt` (panel art and side consoles), the roughly 25 gaugekit dial faces (`ngc_models_air::gaugekit` is ported), the AoA indexer's faces, the lamps (their texts and colours need a table: the Rust `Lamp` does not keep them), the HUD / VDI / HSD displays as far as they are canvases. Feed for the golden: the cockpit's own input state as the JS takes it (the same shape `tomcatplay.js` hands over), over a scripted flight; record what drives each redraw. `draw_canvas(name, measure)` and `redraws` per `canvas.md`.
2. The RIO's cockpit of the same file (`drawRioArt`, DDD, TID, the armament and ECM panels) the same way.
3. **The F/A-18A** (`game/js/jetcockpit.js`, 637 lines): `update()` and its canvases (DDIs, the HUD if it is a canvas, the UFC, standby instruments).
4. `units/air/sr71cockpit.js` and, if time is left, `units/air/c130cockpit.js` (701 lines: the flight deck's build is not ported yet: build first, per `models.md`) and `rotary/ch46cockpit.js`.

Random and clocks: the Tomcat's CRT flicker draws `Math.random` (seed or record it) and its clocks read the wall clock (drive them from a field, as the Huey's `clock`). Not yours: `native/app/**`, `ngc-raster`, `ngc-air`; any change to geometry, materials or names of the existing builds (their goldens must keep passing).

**Report additionally:** per cockpit, the table of canvases (name, size, static or redrawn and by what, calls, golden values, bit-identical share), the parts `update()` moves and what drives each (which field of `TomcatPlay` / `JetPlay` or of the flight model), every random / clock / shadow / filter met, and exactly what the native program fills each frame and reads back.
