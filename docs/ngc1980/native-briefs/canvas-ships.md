
## Your drawings: the ships (crate `ngc-models-naval`, which exists)

Worktree `/home/jayjay/thrust-zarch/.claude/worktrees/native-canvas-ships`, branch `ngc/native-canvas-ships` (created from the current `ngc/native`). Findings file: continue `docs/ngc1980/findings/native-models-naval.md` with a section "Canvas drawings" (read the file first: it lists the canvas textures the model port named and left: `albatross.deck` 720 x 2304, `albatross.decals`, `kraken.deck`, `kraken.decals`, `leviathan.decals`, `containership.decals`, `lcm8.num.*`, `rw.stencil:*`, `bridgegear.*`). Exporters: `tools/golden/models/canvas-naval-<module>.mjs`; goldens: `native/golden/models/canvas-naval-*.json(.gz)`.

**Why.** The carrier is in the native program, at sea off HOME ISLAND, and her flight deck is one bare dark plate: no landing area, no centreline, no catapult track, no hull number, no lift hazard strips. That paint is one canvas drawing in `units/naval/albatross.js` (`deckTexture()`), and it is what a pilot lines up on.

**Goal, in order:**
1. `units/naval/navkit.js`'s drawing half: `canvasTex` (as the name and the tape), `DecalSheet` (the sheet canvas and what each `draw(...)` call puts in its cells: the model port kept the cells and the names of the drawings, `DecalSheet::draw(i0, span_x, span_y, what)`), `drawStreak`, `drawText`, `drawGlyphs` and any other drawing helper in it.
2. **`albatross.js` `deckTexture()`**: the whole drawing, call for call (it draws 26,000 grit specks from `rng(42)`: the generator is `navkit::rng`, already ported; every dice draw must come in the JS's order, the specks included). Then the carrier's decal sheet (`albatross.decals`). `Albatross::draw_canvas(name, measure)` per the contract.
3. `kraken.js` (`kraken.deck`, `kraken.decals`), `leviathan.js`, `containership.js`, `armor/lcm8.js` (`lcm8.num.*`), `units/runaway/rwkit.js` (`rw.stencil:*`), `interiors/bridgegear.js` (the bridge's seven faces: the static ones, and the live ones with what drives them).

Not yours: `native/app/**`, `ngc-raster`; any change to geometry, materials or names (the model goldens must keep passing unchanged).

**Report additionally:** per ship, the table of canvases (name, size, static or redrawn and by what, calls on the tape, golden values, bit-identical share), the dice each drawing consumes, every canvas you did not port and why, and any call you had to add to the recorder.
