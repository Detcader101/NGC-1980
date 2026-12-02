# Findings: ngc/native-models-ships (the ships as data; crate ngc-models-naval)

Branch `ngc/native-models-ships` off `ngc/native` 8971d145. Brief: `docs/ngc1980/native-briefs/common.md` + `models.md`
+ `models-ships.md`. Crate `native/crates/ngc-models-naval` (engine-free: ngc-core, ngc-geo). Exporters
`tools/golden/models/naval-*.mjs` (shared walk `tools/golden/models/_support/navalgeo.mjs`, the deck-crew stub
`_support/deckcrew-stub.mjs`), goldens `native/golden/models/naval-*.json`, tests `native/crates/ngc-models-naval/tests/`.
Run: `node tools/golden/all.mjs models/naval-`, then `cd native && cargo test -j 6 -p ngc-models-naval -- --nocapture`.

## Status

| Goal | JS file (lines) | Rust | Golden cases | Bit-identical | Status |
|---|---|---|---|---|---|
| 1 | units/naval/navkit.js (224): T, rng, Kit (add with wear / grime / mirror flip, box, cyl, rod, sphere, prism, rail, loft, floor, slab, geometry), hullMat, glowMat, bake, mergeGeos, DecalSheet (cell, draw, place, mesh) | src/navkit.rs | through every ship (the carrier exercises all but `prism`) | in the carrier's 227 buffers | done (the drawing half: "Canvas drawings" below) |
| 2 | units/naval/cv41plan.js (9) | src/cv41plan.rs (the plan copied number for number) | naval-albatross.json `deck` | cv41Edge 100 % EXACT | done |
| 2 | units/naval/albatross.js (795): the deck contract (deckHalf, deckEdge, deckOutline, landAt, landCentreX, waterHalf, islandFloor, localDeck, ISLAND_BOXES), hullRings, buildHull, buildIsland, islandRoofs, the ladders, the flight deck, buildDeckGear, the sponsons, the deck vehicles, tomcatGeo, heightField / fpTop, chocks, buildAlbatross with its tower group, window band, radars, mounts, JBD, tug, deck crew placements, lifts and the aircraft on them; parts.tick / setJBD / lift | src/albatross.rs | naval-albatross.json: build (97 objects), places, deck (17,319 values), anim (23 steps), materials | **227 / 227 geometry buffers hash-equal**; world matrices 1,552 values 100 %; materials 1,270 values 99.5 % (colours, worst 1.1e-16); places 239 values 100 %; deck 100 % EXACT; animation 36,064 values 100 % | done |
| 2 | ships.js buildTomcat (the escort fighter the carrier bakes for its aft lift) | src/escort.rs | through the carrier (the baked `lift-tomcat` mesh and its footprint) | hash-equal; footprint 100 % | done |
| 2 | units/defence/models.js buildCIWS, buildSparrow + units/defence/kit.js (paint, lam, basic, box, cyl, sphere, group, bake) | src/defence.rs | through the carrier (2 Phalanx, 2 Sea Sparrow: every baked part hash-equal) | hash-equal | done |
| 3 | units/naval/mounts.js (58): rig, buildPhalanx, buildSeaSparrow, buildRAM, buildLaser (beam, fireBeam, tick) | src/mounts.rs (`MountModel::attach` puts a mount on a ship, `Gun::tick` / `fire_beam`) | through the ships: RAM and laser (s 1.2) on the KRAKEN, laser (s 1.0) on the LEVIATHAN and the container ship, Phalanx / Sea Sparrow on the ALBATROSS | hash-equal; beam timers 100 % | done |
| 3 | units/naval/kraken.js (231): DECK_POLY, ELEVS, localDeck, hullHalf, the deck, rwDroneGeos, pod, buildKraken, tick | src/kraken.rs | naval-kraken.json: build (42 objects, the 9 drones' instance matrices), deck (localDeck on 7,000 points), anim (beacon, beams) | **82 / 82 buffers hash-equal**; world 672 values, instances + mounts 312 values, animation 4,718 values: 100 % | done |
| 3 | units/naval/leviathan.js (143): deckHalf, localDeck, waterHalf, the hull, railTurret (fire, tick), buildLeviathan | src/leviathan.rs | naval-leviathan.json: build (54 objects), deck, anim (turret fire / cool, laser beams) | **109 / 109 buffers hash-equal**; world 100 %; deck / animation 9,690 values 99.9 % (pow: worst 2.2e-16 rel) | done |
| 3 | units/naval/containership.js (121): deckHalf, localDeck, the hull, boxGeo, buildContainerShip (the containers as one InstancedMesh with a colour per box) | src/containership.rs | naval-containership.json: build (13 objects, 109 container matrices and colours in full), deck, anim | **28 / 28 buffers hash-equal**; instances, deck, animation 3,394 values 100 % | done |
| 3 | units/armor/lcm8.js (238): LCM8, lcmDeck, buildLCM8Mesh (+ animate: the ramp, its wires, the kedge) + units/wheeled/lcm8model.js (17: the adapter) | src/lcm8.rs | naval-landingcraft.json: lcm8/default, lcm8/8-12, lcm8/anim (7 steps through animate and the adapter), lcm8/deck (lcmDeck at 4 ramp angles on 2,700 points) | **1,268 / 1,268 buffers hash-equal**; world 99.5 % (worst 2.8e-17); animation + deck 29,611 values 99.7 % | done (lcmSound: audio, not a model) |
| 3 | units/groundwar/lcacmodel.js (96) on units/runaway/rwkit.js (136: Kit with box, taper, prism, cyl, sphere, oct, strip, glowBox, glowDisc, build; mat, mergeGeos, rwMats, decal) | src/lcac.rs, src/rwkit.rs | naval-landingcraft.json: lcac/tagged (groundwar.js's stencil), lcac/plain, lcac/anim | **52 / 52 buffers hash-equal**; world, materials, animation 100 % | done (rwkit's placeSeg / placeBasis / scaleAll / transformAll: no naval caller) |
| 4 | interiors/shipint.js (285): HANGAR, HANGAR_DIV, ISL, BRIDGE_GLASS, PRIFLY, createAlbInterior (walls, floors, inclined ladders, fittings, the people's places, the doors' specs, the bridge ladder, the punches, zones) and its queries zoneOf, floorAt, stairAt, boxes (doorBox) | src/shipint.rs | naval-interior.json: plan (169 walls, 42 floors, 270 fittings, 20 people, 6 doors), queries (zoneOf / floorAt / stairAt at 11,197 points with the hatch shut and open; boxes with the doors shut and open, a lift down) | plan 2,306 values 99.9 % (sin / cos of the fittings' footprints: worst 3.4e-16), queries 17,970 values 99.98 % | done (the doors' state and swing are doors.js's registry: the queries take the leaves' opening) |
| 4 | interiors/bridgegear.js (215) createBridgeLive: the canvas faces (sill console, steering stand, lee helm dials, two radar scopes, Pri-Fly's console, the status board), the four engine order handles, the lit diffusers; update() | src/shipgeo.rs (`create_bridge_live`, `BridgeLive::update`) | naval-interior.json: bridgeLive (42 objects, 4 update steps) | **120 / 120 buffers hash-equal**; world, materials, update 100 % | done (the faces' drawing is canvas: listed) |
| 4 | interiors/shipgeo.js (149): the fitting recipes, buildShipGeo, steps, wheel / helmWheelGeo + bridgegear.js bridgeStatic + furniture.js RECIPES.counter | src/shipgeo.rs | naval-interior.json: geometry (the whole interior and the wheel as world-kit builds) | **both builds hash-equal** (positions, normals, colours, surface bytes: 48,534 vertices; the wheel 744) | done |

### The carrier against the JS (goal 2)

- **Exporter** (`tools/golden/models/naval-albatross.mjs`): `buildAlbatross(1, { buildTomcat })` as ships.js builds it,
  under Node with the canvas stub. deckcrew.js (the deck crew: figures, another agent's port) is replaced through a
  module-resolution hook by `_support/deckcrew-stub.mjs`, which returns an empty group named `deckcrew` and records the
  placements the carrier hands it (the seated tug driver's `at()` read at build time).
- **Tree:** 97 objects, names, types, parents, order, visibility, render order, world matrices: all 100 % bit-identical.
- **Geometry:** every buffer of 64 meshes hash-equal (the hull: 34,539 vertices through the kit's colour jitter, the
  per-triangle grime and its generator; the four mounts' weathering bakes; the Tomcat bake). The two Hornet meshes
  (`parked-hornets`, an InstancedMesh with no instances, and `lift-hornet`) are jetmodel.js's Hornet baked: their
  geometry is an input ([`AlbOpts::hornet`], the jets port's `buildJetMesh(1)` through `navkit::bake`); their
  transforms and materials are compared, the geometry is not (the golden carries its digest for when it arrives).
- **Materials:** 34 in the model: `hull` (shared by the hull, mullions, SPS-48, JBD, tug, lift platforms and chocks,
  the parked aircraft), `glow`, `deck` (concrete with its detail preset and the `albatross.deck` map), `decal`
  (RK/decal on `albatross.decals`, render order 1), `band` (lamp role, the window band), `dish` (paint, double sided),
  `lamp` (masthead, MeshBasic), `team`, `baked` (the mounts' armour bake, one object for all four as in the JS), the
  three lift-console lamps `liftLamp0..2`, and per mount its lamp, flash and (Sea Sparrow) eight cell covers.
- **Animation:** 23 steps of tick / setJBD / lift (lifts going down, toggling, arriving; the console lamps flashing on
  `t % 0.8`; the JBD easing at 0.7 / s and set at once; the tug lapping the fantail within 450 m; the crew group shown
  within 450 m): every object's world matrix and visibility, the lamp colours, the lifts' y / target / moving, jbdK:
  100 % bit-identical.
- Built in 10 ms (test profile); the JS under Node ~260 ms with ships.js's imports.

### Totals (for the program)

- 97 objects, 66 meshes, 67,965 vertices, 23,281 triangles without the Hornet (the baked Hornet adds 132,294 vertices
  / 44,098 triangles on the forward lift). No LOD bands: everything is one band.
- Big meshes: `albatross-hull` 11,513 triangles (hull, island, deck gear, sponsons, ladders, vehicles), lift platforms
  ~1,100 each, `albatross-lights` 912, `lift-tomcat` 732, the mounts' baked parts 470-720 each.
- 34 materials by role: paint 18 (team, dish, 16 Sea Sparrow cell covers), hull 1, armor 1 (`baked`), concrete 1
  (deck), lamp 1 (band), RK/decal 1, MeshBasic 11 (glow, masthead lamp, 3 lift lamps, 4 mount lamps, 2 flashes).

### The deck as the model has it (the simulation and the program must agree)

- Flight deck top: y = **8.01** (the deck mesh at `DECK + 0.01`; `DECK` = 8 for every query). Lifts: 8 up, 4.25 down.
- Outline: `deck_outline(0)` (508 points: the starboard edge stern to bow, then the port edge bow to stern); straight
  deck |x| < 14 from z 60 to -40, the bow narrowing to 4 m half-width at z -66 (`deck_half`: 4 + 10 sqrt((z + 66) /
  26)); the angled deck's sponson to port from z -25 to 22 with the traced CV-41 edge (`deck_edge`: min of -14 and the
  plan's port edge), x down to -22.76 at z ~ -19. `local_deck` takes the deck to 0.985 of the edges.
- Island block (`local_deck`): |x - 10.5| < 2.9, |z - 6| < 9 at 25 m; walkable roofs `island_floor`; solid boxes
  `ISLAND_BOXES`. Waterline half-beam `water_half` (10.6 amidships), hull rings `hull_rings`.
- Landing frame: `land_at(u, v)` / `land_centre_x(z)` (13.5 degrees through (-2.5, 35)); wires at v 44, 39.5, 35, 30.5.

### Named places and moving parts

- **Moved by `tick` / `set_jbd` / `lift`:** `parts.sps48` (rotation.y += 1.57 dt), the tug mesh (`Tug::step`: laps
  the fantail path, its seat), the three lift groups `lift-1..3` (position.y between 8 and 4.25 at 0.42 m/s) and their
  console lamps' colours (`liftLamp0..2`: 0xffb020 flashing while moving, else 0x5a3a08), `parts.jbd` (rotation.x =
  -0.95 jbdK), the `deckcrew` group's visibility.
- **Moved by others (handles):** `parts.dish` (war.js spins the SPS-43A), each gun's `yaw` / `pitch` / `spin` /
  `lamp` / `flashes` / Sea Sparrow `cells` (war.js, the defence port), `parts.band` (helm.js hides it from the
  bridge), `parts.tower` (helm.js mounts the bridge interior there).
- **Places:** `ISLAND_BOXES`, `island_ladders()` / `stern_ladder()` (footsim's ladders), `ELEVATORS` and each lift's
  console (`Lift::con`), `MOUNTS` and `Albatross::mounts` (kind, position, direction, training arc), the catapult and
  wires (`deckops`), `Albatross::crew` (36 placements: 28 standing, 5 walkers with their paths, the tug driver, the two
  deck-ops directors; createCrew seed 21), `Albatross::parked` (the Hornet on lift 1 at 2.05 m over the platform, the
  Tomcat on lift 2, each with its height-field footprint `height_field` / `fp_top`), `funnel`, `bow`, `stern`,
  `waterline` (61 x 10.6), `half_w` 27.4.

### The other ships, the landing craft, the interior (goals 3 and 4)

| Model | Objects / meshes | Vertices / triangles | Materials by role | Moving parts (`tick` / `animate`) | Deck (y, outline) |
|---|---|---|---|---|---|
| KRAKEN (`build_kraken`) | 42 / 26 | 48,036 / 16,063 (the 9 drones instanced: body + glow) | hull 1, concrete 1 (deck), RK/decal 1, MeshBasic 4 (glow, beacon, 2 laser beams); `team` (paint) registered unworn | the beacon blinks (`t % 1.1 < 0.5`), the lasers' beams (`Gun::fire_beam` / `tick`); handles: `dish`, guns' yaw / pitch | y 8 inside `DECK_POLY` (25 points), island block \|x - 10.5\| < 2.9, \|z - 22\| < 9 at 21 m |
| LEVIATHAN (`build_leviathan`) | 54 / 35 | 11,784 / 3,952 | hull 1, MeshBasic 9 (glow, decals unlit, 3 bores, 4 beams) | 3 railgun turrets (`RailTurret::fire` / `tick`: the cradle kicks back, the bore's opacity and colour follow the heat), 4 lasers | y 5 inside `deck_half` (pow 0.55 bow), the blade block at 16 m |
| container ship (`build_container_ship`) | 13 / 9 | 100,575 / 33,531 (109 containers instanced, a colour each) | hull 1, paint 2 (containers with DETAIL.ship, team), RK/decal 1, MeshBasic 2 | the laser's beam | y 4, the forecastle 5.6 forward of z -27, the stacks and the deckhouse roof (`local_deck`) |
| LCM-8 (`build_lcm8`) | 167 / 159 | 5,803 / 5,078 | hull 29, lamp 4 (masthead, port / starboard lights, glass), Lambert 2 (the hull numbers) | `animate`: the ramp (rotation.x), its two wires re-laid, the kedge's visibility; `set_ramp_rotation` (lcm8model.js's adapter) | `lcm_deck(lx, lz, ramp)`: the well at 0.4, the stern deck 2.3, the ramp |
| LCAC (`build_lcac`) | 16 / 9 | 8,148 / 2,718 | ceramic 1 (rw.body), MeshBasic 2 (rw.glow, the cushion shadow), RK/decal 2 (the stencil tags) | `animate`: the two propellers spin, the bow ramp pivot | the cargo deck at 2.05 (`dims::DECK`) |
| ALBATROSS interior (`build_ship_geo`) | one world-kit build | 48,534 / 16,178 (+ the wheel 744 / 248) | the world material (interiors.js MAT) | the wheel (helm.js turns it at `wheel_at`) | the plan's floors (`floor_at`) |
| bridge live parts (`create_bridge_live`) | 42 / 30 | small | Lambert 3, MeshBasic 8 (7 faces, the diffusers) | the four telegraph handles (`update(dt, tel)`) | - |

- **Textures left for the renderer (canvas drawings):** `kraken.deck` (640 x 2016: the angled deck's lines, AAG wires,
  EMALS tracks, elevator outlines, the painted-out "82" with glyphs, conduits, oil), `kraken.decals` (the island's "82"
  painted over with glyphs, a rust streak rng(14), the stern's "DORIS MILLER" painted out, rust rng(23)),
  `leviathan.decals` (512 x 512, 4 x 4: two glyph strings rng(19) / rng(29), unlit MeshBasic), `containership.decals`
  ("NORDKAPP AUTONOM" painted out with glyphs rng(4), rust rng(41)), `lcm8.num.port` / `.starboard` (256 x 96: the hull
  number, bold 72px Arial), `rw.stencil:<tag>:256x64` (rwkit stencilTex: the tag in bold 42px monospace with barcode
  bars), `bridgegear.sill` (2024 x 176), `.helm` (392 x 322), `.eot` (644 x 280), `.scope0` / `.scope1` (260 x 260),
  `.prifly` (1804 x 189), `.board` (988 x 494): the instrument faces drawn from bridgegear.js's dial / needle /
  compass / eotDial recipes and the status board (`drawBoard`). Each decal sheet's cells are on the ship's
  `decal_cells`; the faces' names and sizes on `BridgeLive::faces`.
- **The people:** the interior's 20 people (`IntPlan::crew`: kind, pose, place, heading, jersey / arms / hat / look /
  seat height, the helmsman's step aside) are figures (another agent's); the LCM-8's coxswain and two deckhands are
  built in lcm8.js from boxes and spheres, so they are ported as geometry.

## Canvas drawings (ngc/native-canvas-ships)

Branch `ngc/native-canvas-ships` off `ngc/native` 152f924e. Brief: `common.md` + `canvas.md` + `canvas-ships.md`. Every
canvas a ship's material names is now drawn as the JS draws it: a function making the JS's calls on an
`ngc_canvas::Ctx2d`, compared call for call with the JS's tape on the recording canvas
(`tools/golden/canvas/_support/tape.mjs`). Exporters `tools/golden/models/canvas-naval-*.mjs` (shared
`_support/navalcanvas.mjs`: the ship built as `naval-*.mjs` build it, with `installCanvasTape()` in place of the canvas
stub), goldens `native/golden/models/canvas-naval-*.json(.gz)`, tests `tests/canvas_navkit.rs`, `tests/canvas_ships.rs`.
Run: `node tools/golden/all.mjs models/canvas-naval-`, then `cargo test -j 6 -p ngc-models-naval --test canvas_ships
--test canvas_navkit -- --nocapture`.

| Goal | JS | Rust | Cases | Bit-identical | Status |
|---|---|---|---|---|---|
| 1 | navkit.js canvasTex, DecalSheet (the sheet's canvas), drawStreak, drawText, drawGlyphs | navkit.rs `canvas_tex`, `DecalSheet::{draw, paint, tape}` (each draw keeps its drawing, `DecalCell::paint`), `draw_streak`, `draw_text`, `draw_glyphs` | canvas-naval-navkit.json: 29 (every option, three sheets of other grids) | 9,705 / 9,705 | done |
| 2 | albatross.js deckTexture(), the decal sheet | albatross.rs `deck_texture`, `draw_deck`, `Albatross::{canvas_names, draw_canvas}` | canvas-naval-albatross.json.gz (1.05 MB) | 252,981 / 252,981 | done |
| 3 | kraken.js deckTexture(), its sheet; leviathan.js, containership.js sheets | kraken.rs `deck_texture`, `draw_deck`; `canvas_names` / `draw_canvas` on each ship | canvas-naval-kraken.json.gz (0.96 MB), -leviathan, -containership | 233,378, 318, 667: all | done |
| 3 | armor/lcm8.js hull numbers; runaway/rwkit.js stencilTex (the LCAC's tag) | lcm8.rs `draw_num`, `Lcm8::{canvas_names, draw_canvas}`; rwkit.rs `stencil_tex`, `draw_stencil`; `Lcac::{canvas_names, draw_canvas}` | canvas-naval-landingcraft.json: three numbers, the tag, stencilTex x 5 | 561 / 561 | done |
| 3 | interiors/bridgegear.js dial, needle, compass, eotDial, the live faces' draw(u, S, t), drawBoard | bridgegear.rs (new); shipgeo.rs `BridgeLive::{update_live, canvas_names, draw_canvas}`, `LIVE_FACES`, `BridgeView` | canvas-naval-bridgegear.json.gz: the seven faces as made, 13 update steps (9 redraws) | 130,408 values, 99.95 % (sin / cos: worst 1.4e-15) | done |

### Per ship (the program's textures)

| Ship | Canvas | Size | Static / redrawn | Calls | Values | Bit-identical | Dice |
|---|---|---|---|---|---|---|---|
| ALBATROSS | `albatross.decals` | 1024 x 1024 | static | 278 | 1,027 | 100 % | rng(11) 12, rng(5) 18, rng(9) 12 (3 a streak run) |
| | `albatross.deck` | 720 x 2304 | static | 55,945 | 251,954 | 100 % | rng(42) **132,130**: patches 70 x 5, grit 26,000 x 5, tyre marks 90 x 6, oil 40 x 7, scuffs 160 x 6 (tested) |
| KRAKEN | `kraken.decals` | 1024 x 1024 | static | 452 | 1,578 | 100 % | glyphs rng(3), rng(8) (2 a glyph); streaks rng(14) 15, rng(23) 21 |
| | `kraken.deck` | 640 x 2016 | static | 51,107 | 231,800 | 100 % | rng(81) **121,170**: patches 90 x 5, grit 24,000 x 5, tyre marks 70 x 6, oil 50 x 6 (tested); the bow's glyphs rng(5) |
| LEVIATHAN | `leviathan.decals` | 512 x 512 | static | 99 | 318 | 100 % | glyphs rng(19), rng(29) |
| container ship | `containership.decals` | 1024 x 1024 | static | 191 | 667 | 100 % | glyphs rng(4); streak rng(41) 15 |
| LCM-8 | `lcm8.num.port`, `lcm8.num.starboard` | 256 x 96 | static | 4 each | 18 each | 100 % | none |
| LCAC | `rw.stencil:<tag>:256x64` (when tagged) | 256 x 64 | static | 17 | 96 | 100 % | none |
| bridge | `bridgegear.sill` | 2024 x 176 | redrawn (4 Hz, near) | 1,767 | 5,582 | 99.96 % | none (the clock is the game time `t`) |
| | `bridgegear.helm` | 392 x 322 | redrawn | 535 | 1,644 | 99.94 % | none |
| | `bridgegear.eot` | 644 x 280 | redrawn | 658 | 2,041 | 100 % | none |
| | `bridgegear.scope0`, `.scope1` | 260 x 260 | redrawn (the sweep) | 178 each | 565 each | 99.47 % | none |
| | `bridgegear.prifly` | 1804 x 189 | redrawn | 835 | 2,605 | 99.92 % | none |
| | `bridgegear.board` | 988 x 494 | static (drawn once) | 87 | 366 | 100 % | none |

Values as made; the bridge's nine redraws add 117,040 values (99.955 %, worst 7.6e-16). Nothing in these drawings
uses `measureText`, `getImageData`, `shadowBlur`, `filter`, `Math.random` or the wall clock.

### What the program calls

- **Names and tapes:** each model has `canvas_names()` (in the JS's creation order) and `draw_canvas(name, measure)
  -> Option<Tape>` (the rasteriser's `measure`; none of these drawings measures text). Hand the tape to `ngc-raster`
  and bind the texture to the material whose `map` is that name.
  - `build_albatross(..)` -> `albatross.decals`, `albatross.deck`; `build_kraken()` -> `kraken.decals`, `kraken.deck`;
    `build_leviathan()` -> `leviathan.decals`; `build_container_ship()` -> `containership.decals`; `build_lcm8(num)`
    -> `lcm8.num.port`, `lcm8.num.starboard`; `build_lcac(tag)` -> `rw.stencil:<tag>:256x64` when tagged;
    `create_bridge_live()` -> the seven `bridgegear.*` faces.
  - The deck textures are free functions too: `albatross::deck_texture(measure)`, `kraken::deck_texture(measure)`
    (they depend on nothing the ship holds); a sheet's canvas is `ship.sheet.tape(measure)`.
- **Static:** every ship texture and the status board: draw once after the build.
- **Redrawn:** only the bridge's six live faces. Call `BridgeLive::update_live(u, dt, t, s, near)` every frame
  (u: `BridgeUnit { yaw, speed, deck_status }` or None; s: `HelmState { tel_v, helm_v }` or None; near: the camera in the
  island's upper levels). It turns the telegraph handles and advances the sweep as `update(dt, tel)` did, and returns
  **true** when the faces were redrawn (every 0.25 s while near): then draw the names in `LIVE_FACES` again
  (`bridgegear.sill`, `.helm`, `.eot`, `.scope0`, `.scope1`, `.prifly`). The board never changes.

### Notes

- **A redraw over the last (bridge).** The JS draws each 4 Hz redraw on top of the last on the same canvas; the
  recorder's tape therefore grows by one drawing per redraw. `draw_canvas` gives the latest drawing alone. That is
  what shows: every live face begins with an opaque fill of the whole canvas (source-over, alpha 1). The test compares
  each redraw with the calls the JS added to the canvas for it, and checks that none of those calls reads context state
  the previous drawing left (font, textAlign, fillStyle, strokeStyle, lineWidth leak; each is set again before use).
- **The clock** (`new Date(1980, 4, 12, 9 + floor(t / 3600) % 12, floor(t / 60) % 60, floor(t) % 60)`) is ported as
  the Date's carry of local fields (`bridgegear::clock`): exact for any t, given no daylight-saving change within a day
  of 12 May 1980 (none in the zones the game is played in). The golden includes a negative t.
- **DecalSheet keeps its drawings.** `DecalSheet::draw(i0, span_x, span_y, what, paint)` now takes the drawing; the
  ships keep their whole sheet (`sheet: DecalSheet`, which replaced the `decal_cells` list; `sheet.cells` is that
  list; tests/albatross.rs prints `a.sheet.cells`). Model goldens unchanged.
- **Not part of the ship models (not ported):** lcm8.js `buildHardMesh`'s sign board ('LANDING HARD', 256 x 128): the
  beach hard is not in the model port. The carrier's build makes eight more canvases (the Tomcat and Hornet models' own
  markings) that `bake` throws away with the materials: no ship material names them.
- **JS behaviours carried:** `opts.num || '8-41'` (an empty number draws "8-41": `draw_num`); `(u && u.deckStatus) ||
  'GREEN'` and `u && u.speed` (zero or NaN count as absent) in `bridgegear::readings`. `build_lcac(Some(""))` still makes
  a tag (the JS's `opt.tag &&` would not); unchanged from the model port.

## JS defects carried

1. **albatross.js: the lift consoles are never drawn.** Each lift's console (`kit.box(0.55, 1.05, 0.45, ...)` and its
   black panel at `con`) is added to the hull kit after `kit.mesh()` built the hull, so the boxes go nowhere; only the
   console lamp appears, floating 1.15 m over the deck edge. Ported as it is (not built: nothing reads the kit after).

## Left for the renderer

- **Canvas textures** (named on their materials). *Since drawn as tapes: "Canvas drawings" above; what each shows:*
  - `albatross.deck` (deckTexture(): `DT_W` = round(39.4 x 2304 / 126) = 720 x 2304 px, sRGB, anisotropy 4): the
    non-skid patches and grit (rng(42)), padeyes every 1.6 m, tyre marks, the angled deck's white edge lines, dashed
    centreline and yellow foul line clipped to the deck outline, the stern ramp's red and white, the wires' worn bands
    and numbers, both catapults' shuttle slots, the yellow cat centreline, the "1", the JBD outline and hatching, the
    lift hazard strips and stand-clear lines, taxi lines, the helicopter spot circle, the bow's "44", the deck-edge
    line, scuffs. The canvas frame: px x = (x + 25) x PXM, z = (z + 66) x PXM, PXM = 2304 / 126 (`DT_X0`, `PXM`).
  - `albatross.decals` (DecalSheet 1024 x 1024, 8 x 8 cells): `Albatross::decal_cells` lists each draw (cell, span,
    recipe): the island's "44" (cells 0-1), the scupper rust streak rng(11) (cell 3, 1 x 2), the stern name
    "ALBATROSS" (cells 16-23), two rust streaks rng(5) / rng(9) (cells 24, 25, 1 x 3), the draft marks 36-30 (cell 26).
- **Shader patches:** `rkud2` (RenderKit unit detail) on `hull` (DETAIL.ship), `baked` (armor), `deck` (concrete with
  panel 3.2); the fallback environment `rk-fallback-env` on the lamp-role band.

## Not ported (yet), and why

- The deck crew's figures and motion (deckcrew.js: figures, another agent's; its placements are ported).
- The Hornet's geometry (jetmodel.js `buildJetMesh`: the jets port, `ngc/native-models-jets`); `AlbOpts::hornet`
  takes its baked geometry (`navkit::bake(&mut hornet_model, root, &BakeOpts::default())` after `animate({ gear: 1,
  hook: 0, canopy: 0, flap: 0, lights: false })`).
- interiors/interiors.js (the scene glue: the world material, the door leaves drawn, the punches cut), furniture.js
  (only `RECIPES.counter` is reached from the ship), seats.js, doors.js (the game-wide door registry with its swing and
  the leaves as colliders): a later job, as the brief says. shipgeo.js `S.helm` and `S.telegraph` are never placed by
  the plan (the bridge uses `helmStand` / `leeHelm`): not ported.
- navkit.js `bake` through a multi-material mesh (geometry groups with a material array): ported, but no naval golden
  reaches it (the Tomcat has none); the Hornet bake will.
- The simulation side of `parts`: `localDeck` with the lifts and parked aircraft (`deckWith`), `liftAt`, `liftY`,
  `boxes()` (the naval simulation's; the plain deck functions are here because the geometry is built from them).

## Requests (orchestrator)

- `ngc-models-naval = { path = "crates/ngc-models-naval" }` in `[workspace.dependencies]` when the program takes the
  ships (the crate is a member through `crates/*`; `Cargo.lock` has its entry).
- No ngc-core method was missing; no lint had to be switched off; `ngc_geo::model` and `gamemats` were not changed.

## For the next agent on this domain

1. **Hand the program the ships:** `build_albatross(1, AlbOpts { hornet: Some(<the jets port's Hornet baked>), .. })`,
   `build_kraken()`, `build_leviathan()`, `build_container_ship()`, `build_lcm8(num)`, `build_lcac(tag)`; the
   interior `create_alb_interior()` -> `build_ship_geo(&plan).build()` (world material) and `create_bridge_live()`.
   Draw the canvas textures named above (or flat stand-ins) and the instanced meshes (`Model::instances` /
   `instance_colors`).
2. When the jets port lands the Hornet: bake it (`navkit::bake`) and compare with the digest the albatross golden
   already carries for `lift-hornet` (the test skips it today); the parked footprint `height_field` then follows.
3. Then interiors.js / furniture.js / seats.js / doors.js (the island's door leaves, the furniture recipes for the
   houses), and deckcrew.js's figures with the figure agent.

# ngc/native-models-war: what ships.js still builds itself (brief `models-war.md`, goal 3)

### State (rewritten at every commit)

- Done and committed (ca98a65f): `buildGun`, `buildStructure('shipyard')`, `buildRubble`, `addLiftFans` (+ war.js's
  three fan poses) as `src/warships.rs`; golden `naval-ships.json` (exporter `tools/golden/models/naval-ships.mjs`),
  `tests/warships.rs` green. `rwkit.rs` gained the seized-hardware palette, `rwMats().armor`, `scaleAll`, `placeSeg`,
  `placeBasis` (for ngc-models-ground's RUNAWAY machines).
- Nothing in progress.

| ships.js | Rust | golden | result |
|---|---|---|---|
| `buildGun(side, s)` | `build_gun`, `Gun::lay` | sides 0, 1, 2 (scale 1.6), laid | 16/16 buffers each, matrices and colours 100 % |
| `buildStructure('shipyard', side)` | `build_shipyard`, `set_progress` (war.js:1157), `set_side` (war.js:244) | build + 4 steps | 44/44 buffers, matrices 100 %, colours 95.8 % (worst abs 1.4e-17) |
| `buildRubble(r)` | `build_rubble(r, random)` (63 Math.random draws) | r 4.5, seeded | 36/36 buffers, 100 % |
| `addLiftFans(parts)` | `add_lift_fans`, `fans_unfold` (war.js:374), `fans_spin` (435), `fans_fall` (459) | build + 6 steps | 256/256 buffers, 100 % |

Totals: gun 7 objects, 4 meshes, 156 vertices, 92 triangles (base on the ground at y 0; `yaw` group at 1.2 s, the
barrels' cradle `pitch`, laid from `ngc_sim::GunAim::yaw / pitch`); shipyard 12 / 11 / 264 / 132 (on the ground, y 0; the
LEVIATHAN's hull grows with `W.E.bship`; h 14, r 13); rubble 10 / 9 / 216 / 108; the lift fans 109 objects, 64 meshes,
3,872 vertices, 4,688 triangles in the carrier's frame (`ngc_sim::ShipView::sky`: `refit`, `spin`, `lift_v` drive them).
No canvases, no LOD (the JS has none). The war's code (war.js) calls none of `buildGun` (it imports it; the naval mounts
are mounts.js's).

### Every unit class of the war against a model

| the war's unit (`ngc_sim` view, `u.type` / kind) | model | where |
|---|---|---|
| Ship 'carrier' side 1 / 2 | ALBATROSS / KRAKEN | ngc-models-naval albatross.rs, kraken.rs |
| Ship 'battleship' | LEVIATHAN | leviathan.rs |
| Ship 'freighter' | container ship | containership.rs |
| Rotary 'drone' (ch46) | CH-46E | ngc-models-air ch46model.rs (this pass) |
| Rotary 'transport' (mv22) | MV-22B | mv22model.rs (this pass) |
| Rotary 'gunship' (wasp) | RW-3 WASP | waspmodel.rs (this pass) |
| Air 'escort' | F-14A (tomcatmodel.rs); ships.js's low-poly `buildTomcat` (escort.rs) only where makeAir falls back | ngc-models-air / naval |
| Air 'strike' | F/A-18A | jetmodel.rs |
| Air 'shrike', 'reaper', 'shahed' | RUNAWAY drones | rwmodel.rs |
| Squad / Marine / Fig | figures | ngc-infantry (another agent's) |
| Machine 'strider', 'hovertank', 'mbt' | STRIDER, RW-7, M1A2 / T-90M | ngc-models-ground runaway.rs (this pass) |
| Struct 'hq', 'factory', 'fuel', 'radar' | faction structures | ngc-models-world structures.rs |
| Struct 'shipyard' | the slipway | warships.rs (this pass) |
| Struct 'aa' (gun or SAM battery) | defence models | ngc-models-ground defmodels.rs, sams.rs |
| a flattened structure (`rubble`) | rubble | warships.rs (this pass) |
| the ALBATROSS's sky refit (`ShipView::sky`) | lift fans | warships.rs (this pass) |
| landing craft (LCAC, LCM-8) | | lcac.rs, lcm8.rs |
| the para-drop C-130 | KC-130R | c130model.rs |
| paratroopers (jumper.js `buildParatrooper`, `buildMC1Canopy`, `buildDoorBundle`) | NOT PORTED | no `ngc_sim` view draws them yet; the trooper is a figure (another agent's), the canopy and bundle are the next model work |
