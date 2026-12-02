## Your models: the ground vehicles and the air-defence sites (new crate `ngc-models-ground`)

Worktree `/home/jayjay/thrust-zarch/.claude/worktrees/native-models-vehicles`, branch `ngc/native-models-vehicles` (created from the current `ngc/native`). Crate `native/crates/ngc-models-ground` (manifest like `ngc-models-world`'s; dependencies `ngc-core`, `ngc-geo`, all `.workspace = true`; dev `ngc-golden`). Findings file: `docs/ngc1980/findings/native-models-ground.md`. Exporters: `tools/golden/models/ground-<module>.mjs`; goldens: `native/golden/models/`.

**Why.** The ground war is fought with these: the jeep and the truck the player drives, the M60A3 and the M113 the player fights, the cars in the villages, the missile sites that shoot at the aircraft. Their simulation is already at parity (`ngc-ground`, `ngc-war`'s defence); the native program has none of them to show.

**What exists (read first):** `docs/ngc1980/findings/native-models-air.md` and `native-models-world.md` (how model ports are built, exported under Node and tested: the UH-1H, the jets and the built world are your worked examples; `ngc-models-air/src/lod.rs` is RenderKit's LOD range views as data), `ngc_geo` (geometry, the kits incl. `wheelkit` and `loftkit`, `Model`, `gamemats`, textures, instances, LODs), `docs/ngc1980/findings/native-ground.md` (what the simulation side ported, so you know which numbers the models share with it).

**Goal, in order:**
1. `units/wheeled/modelkit.js` (294 lines: the vehicle-building kit) as geometry.
2. **The player's wheeled vehicles**: `m151model.js` (273) and `m35model.js` (297) with their traces, wheels, steering and suspension animation, lights, the canvas cover; then `cabin.js` (199) and `interior.js` (305): the driver's place, the dashboard's geometry, the hit boxes of the controls.
3. **The armour**: `units/armor/armorloft.js` (117), `mggeo.js` (64), `tankmodel.js` (638: the M60A3 with turret, gun elevation, cupola, tracks and road wheels as the animation moves them), `m113model.js` (154), `tankinterior.js` (371), `armorsight.js` (152) and `armorstations.js` (180) as far as they are geometry and placement (the crew stations' transforms are named places).
4. `units/wheeled/civmodel.js` (560: the village cars) and `units/placeholder/boxcarmodel.js`.
5. **Air defence**: `units/defence/kit.js` (104) and `models.js` (436): the launchers, radars and guns as models with their traverse / elevation parts; `sam_sa2.js` / `sam_hawk.js` / `sam_talon.js` only where they build or move geometry (their behaviour is in `ngc-war` already: do not port it again).

`units/wheeled/lcm8model.js` and `units/groundwar/lcacmodel.js` are the ship-model agent's. Driver and crew figures are another agent's: placements only. Canvas-drawn surfaces (dashboard faces, number plates, hull numbers, stencils) are named, not drawn; markings built as geometry are ported.

**Report additionally**, per vehicle: totals (objects, meshes, vertices, triangles per LOD band, materials by role), the parts its animation moves and what drives each (which `ngc-ground` state field), the named places (seats, hatches, muzzles, sights), every texture / shader name left for the renderer, and the wheel / track contact height as the model has it (the program must put it on the ground the simulation stands on).
