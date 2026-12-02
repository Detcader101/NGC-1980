
## Model ports (milestone M3): what every model agent works to

Every aircraft, vehicle, ship, building and weapon in the game is built in code (`build...()` functions returning a `THREE.Group`). A model port turns one family of those into Rust that returns the same thing **as data**: an `ngc_geo::Model`. The program (`native/app/ngc-app`, the orchestrator's) turns a `Model` into what the engine draws; you never touch an engine.

**What exists (read these before writing anything):**
- `native/crates/ngc-geo/` and `docs/ngc1980/findings/native-geo.md`: three's `BufferGeometry`, every primitive, curves, shapes, Earcut, extrusion, and the game's kits (`worldkit`, `loftkit`, `airkit`, `wheelkit`, `merge`), all hash-equal to three r170 / the JS.
- `native/crates/ngc-geo/src/model.rs`: `Model` (a `three::Graph` of objects, a mesh table, materials), `Material` (the parameters the JS material ended up with: three class, colour, RenderKit role, flags), `MaterialKind`, `Side`, `Blending`. **`model.rs` is yours to extend** when a model needs something it lacks (a field, a helper): keep it a description, never a shader.
- `ngc_core::three`: `Graph` (THREE.Object3D: `g[id].position`, `set_rotation`, `rotate_x`, `add`, `update_matrix_world`...), `Color` (a hex is sRGB, stored linear, as three does), vectors, quaternions, matrices.

**The contract for a ported `build...()`:**
- It returns a `Model` (plus whatever handles the JS returned: named parts the animation moves, as `ObjId`s in a small struct).
- Same tree: one object per JS object, same parent, same order of children, same `name`, same position / rotation / scale, same `visible`. Same geometry per mesh, built through the same kit calls. One `Material` entry per JS material object; meshes that share a material object in the JS share its key.
- `animate(...)` / `update(...)` functions that move parts are ported as functions on that struct, mutating the `Graph` the way the JS mutates its objects.
- Materials come through a port of `game/js/renderkit/gamemats.js` in `ngc-geo` (`ngc_geo::gamemats`: `ROLES`, `DETAIL`, `pbr`, `wrapFactory`, `glass`, `decal`, `worldSurface`, with RenderKit surface ON, the game's default: the legacy Lambert / Phong branch is not needed). Describe what it decides: role, roughness, metalness, colour, side, opacity, env intensity, the detail preset by name. **If `ngc_geo::gamemats` does not exist yet in your base, you write it first** (with a golden of the JS materials' parameters over the option combinations the call sites use) and say so in your report.
- Textures drawn on a 2D canvas (painted panels, markings, decals) and shader materials are NOT ported here: give the material a `map` / `shader` name the renderer can match later, port the geometry and placement of the surface that carries it, and list each one in your findings file.

**How to test (the oracle is the JS model built under Node).** Exporter: build the JS model, call `updateMatrixWorld(true)`, walk it with `traverse`, and for every object record: name, parent index, `visible`, the 16 `matrixWorld` elements; for a mesh also vertex count, index count, groups and the SHA-256 of each attribute and of the index (reuse the digest helper in `tools/golden/geo/_support/`), and its material's parameters. Rust test: build the `Model`, walk it the same way, compare. Hashes of geometry must be equal wherever no sine or cosine is upstream, and normally everywhere (the `f32` rounding absorbed every last-bit difference in the geometry kit); where one cannot be, compare with `Tol::F32`, print the share and say which meshes. World matrices: `Tol::DEFAULT`. Then the animation: export the same digest of the moving parts at several states (rotor angles, gear up / down, doors, control deflections) and compare.
If the JS needs a browser to build (a canvas for a texture, `document`), stub exactly what it touches in the exporter, as the existing node tools do (`tools/hueyfit.mjs`, `tools/unitcatalogbench.mjs` show how the repo builds models under Node), and keep the stub in `tools/golden/models/_support/`.

**Blueprint fits.** The JS models were fitted to open-access drawings (traces such as `uh1trace.js`, `f14trace.js`). The port must not change a shape: equal hashes are the proof. Do not re-fit, do not "improve" proportions.

**Not yours:** `game/js/units/infantry/**`, `interiors/crewfig.js`, `units/air/rotary/figures.js` (crew and soldier figures are another agent's). Where a model places crew figures, port the placement (the seat transforms) as named objects and leave the figure out; list them.
