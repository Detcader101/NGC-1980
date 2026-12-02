# Findings: ngc/native-naval (the sea and the ships in Rust, crate `ngc-naval`)

Branch `ngc/native-naval` off `ngc/native` 85d2e789. Crate `native/crates/ngc-naval` (depends on ngc-core, ngc-world, ngc-air, ngc-war).
Contract: `docs/ngc1980/NATIVE.md`; brief: `docs/ngc1980/native-briefs/common.md` + `naval.md`.
Exporters `tools/golden/naval/<module>.mjs`, goldens `native/golden/naval/`.
Run: `node tools/golden/all.mjs naval/`; `cd native && cargo test -j 6 -p ngc-naval -- --nocapture`.

**Status 2026-11-11: goals 1-3 done, goal 4 begun.** The sea (surface, motion, weather, visibility, the shader's
uniforms), the ships (every builder's deck, the ALBATROSS's island / lifts / parked aircraft / JBD / tug / crew, the
damage model, the helm) with war.js's ship side (makeShip, sailShip incl. the sky carrier, the ships' phase, deckY /
shipAt / surfVel / deckAt) on two real headless wars, deck operations and the deck crew are at parity; the deck benches
run ngc-air's F-14A and F/A-18A off the ported deck with Node's numbers. Sea life: fishlooks.js (atlas byte-identical)
and seabirds.js done, fishsim.js's tables; the fish simulation itself is not ported (see Left out). 10 exporters, all
deterministic (`node tools/golden/all.mjs naval/`, the war one ~20 s twice); 10 golden test files and 7 bench ports, 29
tests, all passing; fmt and clippy clean on the workspace.

| Bench | Ported | Result |
|---|---|---|
| seabench.mjs | whole | 15 / 15, every number Node's |
| navalbench.mjs | whole | 22 / 22, every number Node's (the deck-maths samples seeded) |
| navaldmgbench.mjs | whole | 11 / 11, every number Node's |
| catdeckbench.mjs | whole | 18 / 18 on ngc-air's jets, every number Node's |
| deckopsbench.mjs | whole | 16 / 16 on ngc-air's jets, every number Node's |
| navalunitsbench.mjs | 12 of 16 tests | the other 4 (and two halves) measure meshes or are other domains' boats |
| fishlooksbench.mjs | 16 of 22 checks | the other 6 check sealifegfx.js's mesh, uniforms, shaders (renderer) |
| fishbench.mjs, fishvisibilitybench.mjs | not ported | they drive createFishSim (not ported) |

## Modules

| JS | Lines | Rust | Golden cases | Bit-identical | Bench assertions | Status |
|---|---|---|---|---|---|---|
| units/naval/seamotion.js (SEA_STATES, SHIPS, spectrum, makeSea, seaRow, retuneSea, advanceSea, seaElevation, createShipMotion: setSea / step at a position or by the encounter frequency, shipPointY / VY) | 183 | src/seamotion.rs | sea.json: tables + seaRow at 72 states + spectrum at 400 points; makeSea for 40 argument sets (glassy, fractional, out of range, n 0..20, both spreads); 10 live-sea scripts of 160 operations (clock incl. the 1e4 wrap, retune with and without a direction, elevations with and without the slope); 13 ships (every type, sea states 0..7, at a position / by encounter frequency / both, a setSea mid-run, the default arguments): **1,529 steps, each ONE step from the JS's recorded state** (the motion's state and the sea's phases loaded first); shipPointY / VY at 600 points | **draws, frequencies, the sea's clock, setSea: 100 % of 38,593 values EXACT**; amplitudes / directions / elevations / slopes 91.9-98.9 % of 10,429, worst 2.6e-12; ship motion 97.7 % of 36,696, worst 4.2e-13; shipPointY / VY 99.0 % of 1,200 (all Tol::DEFAULT: sin / cos / exp / pow / atan2 upstream) | **seabench 15 / 15** (with weather), **navalbench 22 / 22**: every printed number equal to Node's | done |
| units/naval/seaweather.js (WEATHER, createSeaWeather: set, step, pick, the feed message) | 53 | src/seaweather.rs | sea.json: 8 scripts (defaults, out-of-range bases, drift never set) of 400 operations, the whole weather state after each | 100 % of 40,070 values EXACT; 87 feed messages identical | (seabench 5 / 5) | done |
| units/naval/seavisibility.js (underwaterVisibility) | 13 | src/seavisibility.rs | sea.json: 144 grid points incl. undefined / NaN / +-Infinity inputs, 100 random | 100 % of 732 EXACT | (fishvisibilitybench: with sea life) | done |
| units/naval/navaldamage.js (SHIP_SPECS, createShipDamage: hit by place or at random, update: flooding, list / trim / settle, sinking, fires and damage control, speed and helm; damaged, repair) | 84 | src/navaldamage.rs | navaldamage.json: the three specs; 18 random scripts of 220 operations (hits at random places, aimed at the plants / the steering gear / below the waterline / off the hull; updates; repairs; queries), the dice cursor and the whole state after each | **100 % of 187,338 values EXACT** | **navaldmgbench 11 / 11**, every printed number equal to Node's | done |
| units/naval/albatross.js, the simulation side (deckHalf, ANGLED, landCentreX / landAt, deckEdge, ISLAND_BOXES, islandFloor, waterHalf, localDeck, hullRings, the ladders, ELEVATORS, deckOutline, the mounts; heightField / fpTop; the built ship: the deck with the lifts and the parked aircraft, lift / liftAt / liftY / boxes / setJBD / tick, the fantail tug) + cv41plan.js (cv41Edge; the table generated) | ~330 of 795 + 9 | src/albatross.rs, src/cv41plan.rs, src/tables.rs (generated: tools/golden/naval/gen/tables.mjs) | ships.json: the plan on grids (deck at 3,400 points, the island at 1,500, 540 z stations, the landing frame at 300 points, both outlines, both hull section sets); heightField on the baked Tomcat and 6 synthetic geometries (indexed, degenerate) with 2,400 fpTop probes; the footprint tables' SHA-256; the built ship (with and without the Tomcat) through 400 random operations each (lifts sent up / down / toggled, ticks near and far, the JBD with and without a dt, rails, 30 deck queries round the lifts and parked aircraft) | **100 % of 88,363 values EXACT** (the deck, the island, the lifts, the parked aircraft, the footprints: every hash equal); the landing frame, the mounts' arcs and the tug **100 % of 7,814 bit-identical** (Tol::DEFAULT) | **catdeckbench 18 / 18**: ngc-air's F-14A and F/A-18A shot off the ported deck (lifts, parked aircraft, the seaway, the heel in a turn) at 1/60, 1/30, 0.1 s, every printed number equal to Node's | done |
| units/naval/kraken.js, leviathan.js, containership.js, the simulation side (DECK_POLY, ELEVS, inPoly, localDeck, hullHalf, deckHalf, waterHalf, the mounts; the LEVIATHAN's turrets: fire, tick) + ships.js (CARRIER, FAN_POS, TEAM, the builders' dims / motion / waterline / halfW / fx / ladders / mounts) | ~120 + ~90 of 160 | src/kraken.rs, leviathan.rs, containership.rs, ships.rs (`ShipParts`) | ships.json: 3,000 / 2,000 / 3,300 deck points, 577 z stations each, every builder's parts, 200 turret operations | 100 % of 14,779 EXACT; pow / atan2 / normalised 99.67 % of 3,375, worst 2.1e-16 | **navalunitsbench 12 / 16 tests** (the simulation's: sea-state motion per ship, the refit's unit types, the port lift and the JBD, the KRAKEN's bow and island, the LEVIATHAN's cradles, the feeder's roof edge / water / no funnel); the other 4 and two halves measure meshes (model milestone) or are other domains' boats (LCM-8, LCAC) | done (mounts.js: meshes, see below) |
| war.js's ship side: makeShip (the builders, refitCarrier / refitShip's mounts, the guns' cooldowns and their defence units' dice, the turrets, the motion's seed), sailShip (tickParts SIM MODE, sinking, navalTick, the course, the jammed rudder, the shore guard, the seaway at the ship's position, flooding's list / trim / settle, the smoke's dice), the SKY CARRIER (flySky, skyVisuals' dice, skyFall, skyRefit, hullFloor), the ships' phase of W.update (shove, deck velocity), W.deckY / shipAt / surfVel / deckAt, W.sea / weather / tickSea / setSea / setSeaDrift / seaY | ~200 of 1,195 | src/navy.rs (`Navy`, `NavalShip`, `NavyHost`, `ShipYard` / `DefenceYard`) | navy.json: **two real headless wars** (seed 7 tech all, seed 21 tech default) with war.js tapped: 20 makeShip calls; **1,454 sailShip calls, each ONE step from the JS's recorded ship and sea** (535 of the sky carrier: refit, autopilot over the islands, manual levers, scraping over an island, shot down and falling; ships sinking, flooded and listing, a jammed rudder, fires) on their tapes (7,270: every die, terrain query, checkShip call and feed line in the JS's order); 170 frames of the ships' phase (41 with a shove) from the recorded after-sail states; 20,280 deck queries on the frames' states | makeShip **100 % of 1,458** (every die at the JS's cursor; the defence units' search phase, flak and missile timers, radar angle); sailShip 99.05 % of 85,421, worst 6.4e-14; the phase **100 % of 5,410**; deck queries 99.85 % of 100,590, worst 2.6e-13 (Tol::DEFAULT: sin / cos upstream) | - | done |
| helm.js, the simulation side (canTake, take, leave, toggleView, update: the telegraph, the wheel, the lift lever by keys or a throttle; status; the levers' angles, the console's LOW; camera: the bridge eye in the island's frame on the moving hull, the lagging outside view) | ~90 of 163 | src/helm.rs | helm.json: 8 scripts of 160 operations on a stand-in war (keyboard and HOTAS controls with undefined fields, the carrier moving, rolling, grounded, shot down; the INTERIORS bridge) | **levers, messages, status: 100 % of 21,898 EXACT**; cameras 89.9 % of 556, worst 4.0e-16 | - | done (the bridge room, console canvas: renderer) |
| units/naval/deckcrew.js, the simulation side (JERSEY; createCrew's draws: phase, look timer, walking speed, skin tone; crewUpdater: idle, walk, march, signal, kneel, lso, seated, talk; clearing out from under an aircraft and drifting back; stepping aside round someone on foot) + albatross.js's crew list | ~110 of 229 | src/deckcrew.rs (`DeckCrew`, `ALBATROSS_CREW`; in `Albatross::tick`) | deckcrew.json: the ALBATROSS's 36 people, created and driven through 4 scripts of 110 frames of the ship's tick (near and far; aircraft coming down, people on foot, vehicles; deck ops placing the directors), every pose() call (a loader patch taps crewUpdater) and every member's state | 99.94 % of 479,150, worst 5.5e-15 | - | done (the figures, their instancing and LOD: renderer) |
| units/naval/deckops.js (DECK_OPS, createDeckOps: request (the player's jet bumps the last AI jet spotted), spot, quick, bump, cancel, update: move-up, hangar, spots, taxi, hold-short, onto the cat, tension, the shot, cycle ops, the JBD, the two directors; status, place, catFreeNow, crewAvoid, isDirector, deckClear, inLandingArea, reset) | 228 | src/deckops.rs (`DeckOps`, `DeckHooks`, `Entry` with the aircraft's deck state) | deckops.json: 16 scripts of 260 operations with stand-in aircraft (the catapult going tension, stroke, airborne between frames; Tomcats with swing wings), the callers' callbacks with their answers (attach failing), obstacles on the lane and the spots, recoveries, the deck lost, resets; the whole queue after each | 99.92 % of 299,429, worst 3.6e-14; every callback (attach, onAirborne, onCancel, onSpot, onUnspot, feed) in the JS's order | **deckopsbench 16 / 16** on ngc-air's F-14A / F/A-18A towed and launched off the ported deck, every printed number equal to Node's | done |
| units/naval/fishlooks.js (FISH_LOOK, fishPigment, makeFishPatternAtlas) | 101 | src/fishlooks.rs | fishlooks.json: the table, the atlas for SPECIES' keys, fishPigment at 3,600 points (in and outside 0..1) | **the atlas's SHA-256 equal to the JS (all 196,608 bytes)**; table 100 % EXACT; fishPigment 95.7 % of 10,800, worst 1.8e-15 | **fishlooksbench 16 / 22**, every printed number Node's; its 6 on sealifegfx.js's production mesh, uniforms and shaders are the renderer's | done |
| units/naval/fishsim.js, the tables and pure helpers (SPECIES, QUALITY, SUB, SUB_BASE, subOffset, tailBeatHz) | ~140 of 965 | src/fishsim.rs | fishsim.json: the tables; subOffset at 500 seeds, tailBeatHz at 300 | tables 100 % of 576 EXACT; helpers 99.1 % of 2,000, worst 1.9e-11 (subOffset's hash multiplies sin's last bit by 43,758) | - | **the simulation (createFishSim) not ported**: see Left out |
| units/naval/seabirds.js (BIRD_SPECIES, BIRDS, createSeaBirds: wants, spawn, steer, update: recruit, leave, circle and feed, the gannet's plunge and under-water run, sitting on the swell, takeoff, the tern's hover and dive, the gull's pick, flushing, keeping apart; hash) | 242 | src/seabirds.rs | seabirds.json: 5 scripts of 1,100 updates over the live sea (and one without a surface): foci of every kind coming, going and moving, aircraft flushing the birds, night, storm, frames to 0.6 s (substeps); **240 updates, each ONE step from the JS's recorded state** (the generator's state exposed by a loader patch) | states, counts, events, the generator's state, B.hash: **100 % of 5,844 EXACT**; the flight 99.49 % of 102,584, worst 8.6e-14 | (fishbench's bird checks need fishsim's foci) | done (B.write: the renderer's instance packing) |
| units/naval/seasurface.js, the simulation side (CAPS, zOf, capTh, capAt, createSeaUniforms, updateSeaUniforms) | 75 of 192 | src/seasurface.rs | sea.json: 14 seas x 6 frames with random ship lists (sinking, gone, sky carriers, no waterline, no speed), the uniforms persistent across frames as in the JS | 99.87 % of 7,658, worst 1.5e-16 | - | done (the GLSL: renderer) |

## Notes

- The JS sea is one object shared by reference (the war's `W.sea`, every ship's `mo.sea`, the weather's retunes). In
  the port the `Sea` is a value the caller owns and passes to `ShipMotion::step`; `Sea::live` is the JS's
  `sea.comps === sea._all` (makeSea at Hs 0 empties `comps` until the next retune; the clock still runs every
  component).
- seamotion.js / seaweather.js / navkit.js share one generator (`rng`: an LCG, `Math.imul(s, 1664525) + 1013904223
  >>> 0`): `seamotion::Lcg` (u32 wrapping arithmetic, the same bits).
- `x ** n` in the JS is written `jsmath::pow(x, n)` here (spectrum, the cos^2 rejection of makeSea): the draws and
  every rejection decision come out identical.
- `THREE.Vector4()` is (0, 0, 0, 1): the uniforms' initial ship slots carry w = 1, and `updateSeaUniforms` leaves
  `uShipP` stale where there is no ship (only `uShipD` is cleared). Kept.
- navalbench's deck-maths check draws its 200 samples from an unseeded `Math.random`; the port seeds a mulberry32 (the
  check is a bound). Every other number it prints is Node's.

- **war.js's ship side lives in `Navy`** (src/navy.rs). The war's record of a ship stays its `ngc_war::war::Unit`
  (position, velocity, heading, hp, path, sinking, sky, turrets); what war.js keeps on `u` beyond it (the parts, the
  motion model, the attitude, `u.speed`, `u.w`, `u.max`, the guns, `u.dmgN`, `u._frameP`) is a `NavalShip` matched by id.
  The war host gets: `Navy::make_ship_in(w, d, id, ...)` (its own `W.defence`, unit ids from `W.next_def`: what
  ngc-war's `Builders::make_ship` / `IslandHooks::make_ship` should call), `update_ships` (the ships' phase of
  W.update), `deck_y` / `ship_at` / `surf_vel` / `deck_at` (what the aircraft's `env.groundY` / `surfVel` /
  `carrier().deckAt` read), `tick_sea`. ngc-naval depends on ngc-war (not the other way): the glue that implements
  ngc-war's hook traits with ngc-naval belongs to the crate that assembles W.update (the app or a sim crate).
- **checkShip is the host's** (`NavyHost::check_ship`): the war's (sinking starts, the score, the end, `W.battleship`
  cleared). Its six delayed explosions are `setTimeout`s: under SIM MODE's synchronous loop they fire after the war has
  run (their dice land after the last step); the burn and water-foam dice are drawn at once. The golden tapes the
  call (its dice span and what it did to the ship).
- **Effects' dice.** SIM MODE's fx is a proxy that takes every call, so the dice in the arguments of `fx.explode`,
  `fx.trail`, `fx.add.spawn`, `fx.mix.spawn` and `toWorld` are drawn by the port in the JS order (sinking ships'
  explosions, damage smoke, the sky carrier's downwash spray, welding sparks, scraping) and nothing else is done. The
  wakes, bow waves and fire effects (`nfx.ship`, `shipDfx.emit`) run only with a renderer (`!headless`): not ported
  (navalfx.js is the renderer's; `shipDfx`'s key draws one `Math.random()` per burning ship, browser only).
- **The exporter for the war** (tools/golden/naval/navy.mjs) patches war.js as Node loads it (makeShip, sailShip,
  checkShip, terrainH, two markers round the ships' phase; it fails if a patch point moves) and forces scenarios
  into the running wars (the sky refit and flight, manual levers, the carrier put low over an island so it scrapes,
  hits into the damage models, a freighter sunk, a freighter laid alongside the ALBATROSS so the hulls are shoved
  apart, the sky carrier shot down). A freighter laid alongside the KRAKEN delivers its cargo and leaves the war
  (updateFreighters): the shove scenario uses the ALBATROSS. W.reset's own two carriers are made before the dice are
  watched: the golden's makeShip calls are the exporter's own (each builder once per war, then taken out) and the
  war's freighters and LEVIATHANs.
- **The parked aircraft's footprints** (the Hornet on the forward starboard lift, the oversweep Tomcat on the aft one)
  are model data: `heightField` is ported and tested on the baked Tomcat and synthetic geometry, and the two
  footprints are generated from the JS into src/tables.rs (their SHA-256 checked against the JS's), until the model
  port can bake those meshes itself. buildAlbatross with `opts.buildTomcat` (ships.js's, the war's) parks the Tomcat;
  the deck benches build it without (`ShipParts::albatross(false)`).

## JS defects carried

- **deckcrew.js, a walker at a corner of his loop** (`case 'walk'`): when `p.s` passes the segment's length the
  segment index moves on, but the position that frame is taken along the OLD segment (`a`, `b` and `L` were read
  before), at the remainder: he is drawn back near the start of the segment he just finished for one frame, then
  jumps to the new one. Ported as is (deckcrew.rs).
- **war.js W.surfVel answers for a ship on the frame she starts to sink** (`if (!u || u.sinking)`: `sinking` is 0
  then, falsy). Ported as is (navy.rs `surf_vel`); W.orderCarrier has the same test (ngc-war carries it).
- **checkShip's delayed explosions** are `setTimeout`s: in SIM MODE (a synchronous loop) their dice are drawn after the
  war has run, in the browser at wall-clock times. Not the naval port's (checkShip is the war's); noted for whoever
  ports it: a replay cannot match the browser's dice there.

## Left out, and why

- **fishsim.js's simulation (createFishSim, ~820 of 965 lines)**: the schools of boids on Float32Array stores (every
  stored value rounded to f32 between the f64 arithmetic), the bed cache in 64 x 64 tiles, the threats / anchors /
  transients, fear, the neighbour grid, predators and bait balls, leaps and glides, dolphins bow-riding and breathing,
  blasts, the spawn / despawn budget round the camera and the units. It is the next thing to port in this domain:
  its tables and pure helpers are in (fishsim.rs); its generator is `seamotion::Lcg`; the exporter should expose the
  closure's `s` (as seabirds.mjs does) and record each school's `Float32Array` before and after one `update`. Then
  fishbench.mjs (404 lines) and fishvisibilitybench.mjs (207) follow, and seabirds' foci (sealife.js builds them
  from fishsim) can be fed by the real fish.
- **sealife.js**: the host of the fish and the birds in the game (the bed mesh, the underwater view, signs on the top,
  wrapping fx recipes so splashes reach the fish, Math.random for looks only): renderer glue round fishsim / seabirds;
  what of it is simulation (which units become threats and anchors) comes with fishsim.
- **deckY's fallback for a ship without `parts.localDeck`** (war.js's carrier / freighter / battleship boxes): every
  naval builder has a localDeck, so it is never reached; not ported.
- **refitCarrier's fallback** (generic guns when a carrier has no mounts): never reached with the naval builders.
- **makeShip for a side-1 freighter or battleship** (plain guns without a defence unit): never made by the war.
- **helm.js's console** (canvas gauges, the LOW blink on `performance.now()`) and the bridge room: renderer; the levers'
  angles and the LOW condition are ported.
- The SKY CARRIER's lift fans' animation (`addLiftFans`, the fold-out scale in skyRefit, rotor spin, glow opacity):
  renderer; their dice (the downwash spray) are drawn.

## Left for the renderer and model milestones

- seasurface.js's GLSL (SEA_VS, SEA_FS_*, SEABED_GLSL, SEA_NOISE_GLSL).
- The ships' meshes: albatross.js / kraken.js / leviathan.js / containership.js's hull kits, deck textures (canvas),
  decals, lights, the island and its radars, parked aircraft instances, the lifts' platforms, the console lamps, the
  JBD panel's mesh (its angle is `Albatross::jbd_rot_x`); ships.js's buildTomcat / addLiftFans / buildGun /
  buildStructure (shipyard) / buildRubble (its `Math.random` sizes: the war's killStruct, ported in ngc-war) and the
  aircraft wrappers; navkit.js (Kit, bake, mergeGeos, DecalSheet, canvas textures, hull and glow materials: `rng` is
  `seamotion::Lcg`); mounts.js (rig, buildRAM, buildLaser: meshes; the laser's beam timer is the renderer's; the
  Phalanx and Sea Sparrow are the defence models); navalfx.js; helm.js's bridge room, console canvas and camera.
- sealifegfx.js (the fish, ray, jelly, dolphin, bird and sign meshes and shaders), seabirds.js's `B.write` (instance
  packing), the deck crew's figures (deckcrew.js geometry, instancing, LOD; the poses are ported).

## Requests for ngc-core / the workspace

- `ngc-naval` is not in `[workspace.dependencies]`: add `ngc-naval = { path = "crates/ngc-naval" }` when the app or a
  sim crate depends on it. It depends on ngc-war, ngc-air and ngc-world through their workspace entries (no path
  dependencies used).
- Nothing else: no ngc-core method missing, no lint switched off in the workspace (local `allow`s: two
  `neg_cmp_op_on_partial_ord` where `!(a > b)` keeps the JS's NaN behaviour, two `unused_assignments` where the JS
  declares a default every branch overwrites; `#[rustfmt::skip]` on the generated tables module).
- `ngc_air::airframe::Tow` and deck ops' `Tow` are two shapes of the JS's one `A.tow` object; the deck benches sync
  them around each deck-ops call. If the air domain makes `Airframe` carry deck ops' state (or a shared type), that
  sync goes away.

## For the next agent on this domain

1. Read Notes, then tests/navy.rs + tools/golden/naval/navy.mjs (war.js tapped by a loader patch; each sailShip
   replayed once from the JS's state on its tapes) and tests/seabirds.rs (a closure's generator exposed by a loader
   patch, one update from the recorded state).
2. fishsim.js next (see Left out), then fishbench / fishvisibilitybench, then sealife.js's simulation side.
3. Wiring for the war host: ngc-war's `Builders::make_ship` / `IslandHooks::make_ship` -> `Navy::make_ship_in`; the
   ships' phase of W.update -> `Navy::update_ships` (with `NavyHost::check_ship` the war's checkShip); the aircraft's
   env (`ground_y`, `surf_vel`, `carrier().deck_at`) -> `deck_y` / `surf_vel` / `deck_at`; the deck crew's avoidance ->
   `DeckOps::crew_avoid` (tickParts' non-headless path: the player's own avoid round it); `W.deck` -> `DeckOps`
   (war.js's `W.deck.update` wiring at the end of W.update, lines ~1171-1192, is small and not ported yet: the
   obstacles from the deck's helicopters, the landing flag, the JBD and the directors into the ALBATROSS's parts).

