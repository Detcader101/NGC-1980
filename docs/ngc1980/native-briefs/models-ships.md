
## Your models: the ships (new crate `ngc-models-naval`)

Worktree `/home/jayjay/thrust-zarch/.claude/worktrees/native-models-ships`, branch `ngc/native-models-ships` (created from the current `ngc/native`). Crate `native/crates/ngc-models-naval` (manifest like `ngc-world`'s; dependencies `ngc-core`, `ngc-geo`, all `.workspace = true`; dev `ngc-golden`). Findings file: `docs/ngc1980/findings/native-models-naval.md`. Exporters: `tools/golden/models/naval-<module>.mjs`; goldens: `native/golden/models/`.

**Why.** The carrier is the player's base: every sortie starts and ends on her deck, and the fleet is what the war is fought with. The native program has no ship in it.

**What exists (read first):** `docs/ngc1980/findings/native-models-air.md` and `native-models-world.md` (how model ports are built, exported under Node and tested: the UH-1H and the built world are your worked examples), `ngc_geo` (geometry, kits, `Model`, `gamemats`, textures, instances, LODs). A simulation agent is porting the ships' behaviour in parallel in `ngc-naval` (sea motion, `makeShip`, deck operations, damage): **you port what the ships look like, not how they sail**; where a model file mixes both, port the geometry and placement and name the simulation parts you left.

**Goal, in order:**
1. `units/naval/navkit.js` (the ship-building kit: hull lofts, plating, the shared parts) as geometry.
2. **The carrier**: `units/naval/albatross.js` (748 lines) with `cv41plan.js`: hull, flight deck with its markings as geometry, island (the levels, the bridge with its window band as it is in your worktree: a closeout just fixed it), elevators, catapult tracks, arresting gear, the hangar; its animation (elevators, jet blast deflectors, wires) and the named places the game parks and launches aircraft from. The result that matters most.
3. `units/naval/kraken.js` (the enemy carrier; its deck height was just fixed), `leviathan.js`, `containership.js`, `mounts.js` (gun and missile mounts as models), `units/groundwar/lcacmodel.js`, `units/wheeled/lcm8model.js`.
4. `interiors/shipgeo.js`, `shipint.js`, `bridgegear.js` (the carrier's interior: passageways, the bridge's equipment) as far as time allows; `interiors/interiors.js`, `furniture.js`, `seats.js` are a later job: list them.

Deck crew and sailors are figures (another agent's): placements only. Canvas-drawn markings (deck numbers, hull numbers, signs) are named, not drawn; markings built as geometry are ported.

**Report additionally**, per ship: totals (objects, meshes, vertices, triangles per LOD band, materials by role), the named places and the parts its animation moves, every texture / shader name left for the renderer, and the deck's height and outline as the model has them (the simulation agent and the program need to agree with it).
