# Findings: ngc/native-models-vehicles (the ground vehicles and the air-defence sites as data; crate ngc-models-ground)

Branch `ngc/native-models-vehicles` off `ngc/native` b5a65cd8. Brief: `docs/ngc1980/native-briefs/common.md` + `models.md`
+ `models-vehicles.md`. Crate `native/crates/ngc-models-ground` (engine-free: ngc-core, ngc-geo, ngc-ground for the
vehicle specs the models share with the simulation). Exporters `tools/golden/models/ground-*.mjs` (shared walk
`tools/golden/models/_support/groundwalk.mjs` on the existing `digest.mjs` and `canvas-stub.mjs`), goldens
`native/golden/models/ground-*.json[.gz]`, tests `native/crates/ngc-models-ground/tests/`. Run:
`node tools/golden/all.mjs models/ground-`, then `cd native && cargo test -j 6 -p ngc-models-ground -- --nocapture`.

## Status

| Goal | JS file (lines) | Rust | Golden cases | Result | Status |
|---|---|---|---|---|---|
| 1 | units/wheeled/modelkit.js (294), scene half: `mat` + `WROLE` / `wheelRole`, `glassMat`, `lampMat`, `builder` into meshes, `wheelMesh` with its cache, `decal`, `decalTex` / `starTex` / `stencilTex` (named), `lookFrom`'s output (`Look`), `charModel` (geometry half: ngc_geo::wheelkit, already hash-equal) | src/modelkit.rs | ground-modelkit.json: 57 materials (every palette colour, vc false, lamps, chrome, double side, the headliner glow, glass), 10 wheels (every rim / tread key the models use, both sides) + the cache case, 4 decals | **82 / 82 buffers hash-equal**; materials 921 values 99.1 % bit-identical (sRGB colours, worst 1.9e-16) | done |
| 2 | units/wheeled/m151model.js (273) + m151trace.js | src/m151model.rs | ground-m151model.json: build (87 objects, 68 meshes, handles, M151_DIMS), 6 states (variants, animate, placed in the world, a short look, charModel on / off), materials | **228 / 228 buffers hash-equal; matrices 1,392 values 100 %**; animation 9,184 values 98.9 % (worst 1.1e-16 abs); materials 46 paired 99.7 % | done |
| 2 | units/wheeled/m35model.js (297) | src/m35model.rs | ground-m35model.json: build (152 objects, 111 meshes), 6 states, materials | **392 / 392 hash-equal; matrices 100 %**; animation 15,368 values 99.7 % (worst 2.8e-17); materials 43 paired 99.5 % | done |
| 2 | units/armor/mggeo.js (64): buildM2HB, buildM85, buildCoaxPort | src/mggeo.rs | through the M35, M60A3, M113 goldens | hash-equal there | done |
| 2 | units/wheeled/interior.js (305) + cabin.js (199) | src/interior.rs, src/cabin.rs | ground-cabin.json.gz: the M151 and M35 on their models, the four cars on a bare group: build (handles, hit boxes), 5 script steps (updates, clicks, setDriver, setBody, placed in the world), labels | **every buffer hash-equal (1,860), matrices 100 %** (Land Rover 99.8 %, worst 2.8e-17); scripts 52,746 values 99.5-99.9 % (worst 1.1e-16); labels and switch states exact | done |
| 3 | units/armor/armorloft.js (117): loftGeo, lathe, rbox, tube, paintVerts, mergeIndexed | src/armorloft.rs | through the M60A3 / M113 goldens | hash-equal there (the lofted shells' normals: below) | done |
| 3 | units/armor/tankmodel.js (638): paint (vnoise, camoColor, weathered), the kit, LM / MAT, wheelDisc / roadwheelGeos / sprocketGeo / linkGeos, beltPath / beltAt, buildRunningGear (instanced links), buildM60A3Mesh + animate | src/tankmodel.rs | ground-tankmodel.json.gz: build (190 objects, 138 meshes, 6 instanced link meshes of 80, handles, DWG / TANK / RETURN / teeth, the heat parts), 4 states (travel, track positions, turret, gun, recoil, cupola, hatches, TTS doors, searchlight, inside, thrown track, placed), the belts after each, beltAt at 8 arc lengths, materials | **553 / 554 buffers hash-equal** (hullShell.normal at Tol::F32: 42,711 values 99.96 % identical, worst 2.7e-14 abs); **matrices 100 %, link instances 46,080 values 100 %, belts 2,098 values 100 %**; animation 12,544 values 99.7 % (worst 1.1e-16); materials 24 paired 98.8 % | done |
| 3 | units/armor/m113model.js (154): the M113A2 and the M741A1 | src/m113model.rs | ground-m113model.json.gz: both builds, 4 M113 states, materials | **430 / 431 and 323 / 324 hash-equal** (hullShell.normal at Tol::F32: 99.87 %, worst 1.0e-15); matrices, instances (36,288 values), belts 100 %; animation 99.1 % (worst 2.2e-16) | done |
| 3 | units/armor/tankinterior.js (371): buildTankInterior (driver, gunner, commander roots), buildM113Interior (+ ramp / cargo roots), drumWall, soldierGeo, the gauges' needle map | src/tankinterior.rs | ground-tankinterior.json: both builds per root, 3 update steps each | **every buffer hash-equal (1,077); matrices 100 %**; scripts 17,376 values 99.9 % | done |
| 3 | units/armor/armorstations.js (180): buildStations on both interiors | src/armorstations.rs | ground-armorstations.json: the stations on the interiors (per root), hits by role, labels, the hover marker, update scripts | **every buffer hash-equal (1,549); matrices 100 %**; hits, labels exact; scripts 21,948 values 99.8 % | done |
| 3 | units/armor/armorsight.js (152) | - | - | - | not geometry: a 2D canvas overlay and a thermal post-process shader (the renderer's) |
| 4 | units/wheeled/civmodel.js (560) + beetletrace.js: the Land Rover 109 (tilt variant), the Hilux RN37, the VW Beetle (lofted from the trace), the Lada 2101; setVariant (paint colour: the body's wear colours re-baked; tilt), animate, charModel | src/civmodel.rs, src/beetletrace.rs (GENERATED by tools/golden/models/_support/beetletrace-rs.mjs) | ground-civmodel.json: the four built in one process (shared wheel cache), 6 states each (animate, colour 3 / -2 / 7.6, tilt off, placed, char on / off) with the re-baked paint geometry | **every buffer hash-equal (440), matrices 100 %**; re-baked paint buffers 36 / 36 hash-equal; animation 21,408 values 99.1-99.4 % (worst 1.1e-16); colours and roof checked against civilian.js | done |
| 4 | units/placeholder/boxcarmodel.js (55) | src/boxcarmodel.rs | ground-boxcarmodel.json: build, 3 animate steps | **136 / 136 hash-equal; matrices 100 %**; animation 98.8 % (worst 1.1e-16) | done |
| 5 | units/defence/kit.js (104), models.js (436), sam_sa2.js / sam_hawk.js / sam_talon.js geometry | src/defkit.rs, defmodels.rs, sams.rs | ground-defence-*.json | hash-equal (two normal buffers at F32), matrices 100 % | done (ngc/native-canvas-ground: "Goal 4" below) |

## Per vehicle (for the program)

No vehicle model has levels of detail (one band: the JS gives them none). Triangles count every mesh under the root once
(the M60A3's and M113's track links are instances: per link one steel shoe, the bright pins and guides, the rubber
pads, times 80 / 63 links per side).

| Model | Objects / meshes | Vertices | Triangles | Materials by role |
|---|---|---|---|---|
| M151A2 (`build_m151_mesh`) | 87 / 68 | 36,369 | 12,360 | 31: decals 10 (Standard, no role), paint 4, fabric 3, lamp 3, dark 2, flat 2 (OD + army detail), glass 2, grimy 2, rubber 2, wood 1 |
| + interior + cab | 155 / 122 | 38,576 | 13,990 | 52 (adds Lambert 6, Basic 1 hit material, Sprite 5 lamp glows) |
| M35A2 (`build_m35_mesh`) | 152 / 111 | 75,037 | 26,044 | 28: decals 9, paint 5, fabric 3, dark 2, flat 2, glass 2, grimy 2, lamp 2, rubber 1 |
| + interior + cab | 220 / 165 | 77,439 | 27,842 | 49 |
| M60A3 (`build_m60a3_mesh(3.7, 1)`) | 190 / 138 (6 instanced x 80) | 101,319 | 104,282 | 24: decals 7, lamp 6, fabric 3, armor 2 (the vertex-painted MERDC + army detail), grimy 2, dark, flat, metal, rubber |
| M60A3 interior (driver / gunner / commander roots) | 102 / 42 / 47 objects | 3,862 / 1,350 / 1,324 | 2,538 / 996 / 644 | 37: Basic 20 (gauges, labels, lamps), Lambert 17 |
| M113A2 (`build_m113_mesh(8.3, 1, false, ..)`) | 147 / 109 (6 instanced x 63) | 62,041 | 55,270 | 17: decals 5, lamp 3, armor 2, flat 2, grimy 2, dark, metal, rubber |
| M741A1 (`.., true, ..`) | 115 under the root | 59,964 | 53,338 | 17 |
| M113A2 interior (+ ramp / cargo roots) | 108 + 4 + 2 objects | 15,561 | 5,912 | 39: Basic 18, Lambert 21 |
| Land Rover 109 | 60 / 44 | 26,688 | 9,178 | 25: paint 11 (incl. the body paint and the Limestone roof), decals 3, lamp 3, dark 2, grimy 2, chrome, fabric, glass, rubber |
| Hilux | 48 / 34 | 19,948 | 6,932 | 22 |
| Beetle | 44 / 30 | 23,940 | 8,072 | 20 |
| Lada 2101 | 46 / 32 | 21,164 | 7,242 | 20 |
| Boxcar (placeholder) | 45 / 34 | 1,295 | 841 | 8 Lambert |

**What moves, and what drives it** (the look structs are the JS objects the models read; `modelkit.lookFrom(sim)`
itself, the mapping from the simulation, is not ported as a function):
- Wheeled (`M151::animate`, `M35::animate`, `Civ::animate` with `modelkit::Look`): per wheel `corner<id>` y (travel
  `dy` = vehiclefm `P.wk[i].s0 - W.s` (`ngc_ground::wheeled::vehiclefm` `Prep::wk[i].s0` minus `Wheel::s`), a flat tyre
  `W.ts.flat` lowers it 0.08 / 0.1 / 0.07 m), the steering group (`W.steer + W.toe`), the wheel group (spin `W.spin`,
  camber `W.camber`); the M151's suspension `arm`s and coil springs, the M35's `axleBeam` / `axleDiff` / `propShaft`, the
  cars' `axle` beams and differentials follow. Variants: M151 `windscreen` (rotation.x), `top` and `m60mount` (visible);
  M35 `cover` / `bows` / `ringMount` (visible), the troop-seat pivots (rotation.z), `windshield`; cars: the paint colour
  (re-baked wear), the Land Rover's `tilt`.
- Interior (`Interior::update` with `Look`): wheel (`steer` x the spec's lock-to-lock turns), horn button, the three
  pedals (`clutch`, `brake`, `throttle`), gear lever in its gate (`sim.gear`), the transfer / front-drive / parking-brake
  levers (`range`, `fwd`, `handbrake`), the arms (lookAt through world space, done right in the JS). Cab
  (`Cabin::update`): wipers (`wipeT`), lamp sprites (the light switch, `battery`), the extinguisher, the driver's legs.
- M60A3 (`Tank::animate` with `TankLook`): both running gears from trackfm's per-wheel suspension travel and the two
  track positions (wheels on their arms, shocks, rollers, idler, sprocket, every link on the belt); `turret` (az), `gun`
  (el), the recoil group (`recoil`), `cupola` (cupAz), the M85 mount (mgEl), `driverHatch` / `loaderHatch` /
  `cupolaHatch`, the TTS doors (default open), the searchlight shutter and lens emissive (`light`), the vision glass
  (`inside`), a thrown track hides its links. M113 (`Apc::animate` with `ApcLook`): running gears, cupola (mgAz), the M2
  (mgEl), `ramp`, vane, the driver's / cupola / cargo hatches, glass.
- Tank interiors: T-bar, pedals, range lever, parking brake, the power control handle (`trav`, `elev`), breech recoil and
  the round, the lamps (oil, gen, park, master, hot / bilge); the M113's laterals, selector, accelerator, the seated
  infantrymen per taken seat. Stations: the switch bats, the ready rack's bases per count, the crew inside.

**Named places:** the specs' seats (`ngc_ground` `Spec::seats`: driver eyes the interiors use), `tankmodel::tank`
(`DRIVER_EYE`, `GUNNER_EYE_T`, `COMMANDER_EYE_T`), `m113model::apc` (eyes, `RAMP_HINGE`, `VANE_HINGE`),
`tankinterior::M113_EYE_*`, the muzzles (`Tank::m85_muzzle`, `coax_muzzle`, `Apc::m2_muzzle`, `mggeo` M2HB / M85
constants), every hit box (`Cabin::hit_boxes`, `Stations::hits` with roles and labels), the M151's `m60` pivot and
the M35's `m2` group (the gun mounts craft.js aims).

**Ground contact as the models have it:** the wheeled models' origin is on the ground mid-wheelbase (M35: midway
between the front axle and the bogie centre): at zero travel the tyre bottoms are at y = 0 (corner at y = r: M151
0.381, M35 0.508, the cars their tyre's r). The M60A3's track pad faces are at y = 0.000 at zero travel (hub at
WHEEL_R + THICK = 0.4472, the belt's pitch line r + (THICK - 0.022) / 2 under it, shoe and 22 mm pad below); the
M113A2's are at y = -0.007 (hub 0.3798, its links thinner than THICK: `THICK * 0.8`). The program places the hull frame
on the ground the trackfm / vehiclefm state stands on.

## Design notes

- **Materials** are registered in the model by the JS cache key where the JS caches (`mat`: `<hex>{json}`), and one
  entry per call where it does not (tankmodel `LM` / `MAT`, decals, interior `M`, cabin and stations materials): the
  test pairs one JS material object with one port key both ways.
- **Process state kept:** modelkit's `_wheelCache` (per thread; `reset_caches()` for a fresh process: the test calls it).
  It keys on `JSON.stringify(o) + side` only, so the first caller's tyre / rim colours are baked into every later wheel
  with the same key (proven by the `wheel/cache` case). `_mats` / `_decals` / `_char` are per model.
- **Detached roots:** the JS returns some groups without a parent (the M60A3's gunner and commander stations, the
  M113's ramp and cargo-hatch inner faces): they are objects of the same graph that are not under `model.root`
  (the program attaches them where armorcraft.js does). The M741A1 removes the cupola and cargo hatch from the hull: they
  stay in the graph, detached (`Apc::cupola`, `Apc::cargo`), as in the JS.
- **decalOn** turns the decal with `lookAt` before it has a parent: ported as a lookAt in the decal's own frame.
- **Instanced track links** are `Model::instances` (one matrix per link, model-local to the running gear); the JS's fixed
  bounding sphere round the belt is `RunningGear::belt_sphere` (the renderer's culling).
- The hot parts (`userData.heat`, the TTS view) are listed per model (`Tank::heat`, `Apc::heat`).
- **Gauges and labels** (interior panels, tank interiors, stations' plates) are canvases: named with size and recipe
  (`CanvasTex`); the interiors' needle mapping is `GaugeDef::angle`.

## JS defects carried

1. **m151model.js `animate`: the suspension arms aim at a model-frame point as if it were a world point.** `arm.lookAt(_b)`
   takes `_b` (the hub, model frame) as a world position; once the jeep is placed in the world the arms point at the
   world origin's neighbourhood. Ported as is (`Graph::look_at` with the model-frame point); the golden's state 2
   places the jeep and proves the same wrong orientation.
2. **m35model.js `animate`: the propeller shafts, the same** (`p.lookAt(d)` with the differential's model-frame position).
   Ported as is; proven in state 2 of the M35 golden.
3. **m151model.js `shell`** is `top.getObjectByName('topCanvas')`, the FIRST mesh of that name: the bows' steel tubes,
   not the canvas (the builder names every material's mesh 'topCanvas'), so the canvas stays visible from inside.
   Ported as is (`M151::shell[0]` is the bows mesh).
4. **modelkit.js `_wheelCache`** keys on the options and side only (see Design notes): a second vehicle type with the
   same wheel key and other tyre or rim colours gets the first's wear colours. Ported as is.

## Left for the renderer

- **Canvases** (every one named on its material, size and recipe in the model's `canvases`): modelkit's `starfalse` /
  `startrue` (256²) and `st:<text><w><h><colour>` stencils (512 x 96: bumper codes, U.S. ARMY, registration numbers);
  `interior.<id>` (the live instrument panels: m151 1104 x 240, m35 1280 x 252, cars 672 x 256); `cabin.glow` (64², a
  radial gradient for the lamp sprites); tankmodel's stencils (256 x 64 / 512 x 64 / 256 x 96, Courier) and the MLC 60
  bridge disc (64²); m113model's stencils; tankinterior's 22 gauge faces (128²), labels (256 x h) and the M21 computer
  panel (256 x 184); armorstations' plates. Most draw `Math.random` wear: not reproducible pixel for pixel even in the JS.
- **Shader patches:** `rkud2` (RenderKit unit detail; values in `Material::detail`), the fallback environment.
- **armorsight.js** (the gunner's sight overlay and the thermal view: every mesh's `userData.heat`, here `heat` lists).
- **The hover marker's matrix** (`Stations::hover_matrix`) and the switch ray: the program's.

## Not ported (yet), and why

- Goal 5, the air defence: done on ngc/native-canvas-ground (section "Canvas drawings and air defence", Goal 4).
- `modelkit.lookFrom(sim, ctl)` as a function (the mapping from `ngc_ground`'s vehicle state to `Look`): the output
  struct is ported and the mapping is documented above; the function needs the wheeled sim's struct (the craft glue).
- cabin.js's game glue: `click` / `labelOf` / `extinguish` are ported for the cab's own state (the vehicle's ignition,
  crank, transfer and the damage model's `extinguish` come back as `Click` for the craft); `changeWheel` and the
  wheel-change job (tyre state, `ctx.say`) are the craft's, not ported.
- interior.js's and tankinterior.js's gauge drawing and the M21 panel's `drawCP`: ported as recorded calls on
  ngc/native-canvas-ground (section "Canvas drawings and air defence").
- armorstations.js's hover marker placement (`update`'s `hover`): needs the interior and exterior in one world;
  `Stations::hover_matrix` is the formula.

## Requests (orchestrator)

- `ngc-models-ground = { path = "crates/ngc-models-ground" }` in `[workspace.dependencies]` when the program takes the
  models (the crate is a member through `crates/*` already; `Cargo.lock` has its entry).
- The crate depends on `ngc-ground` (the M151 / M35 / car specs, the tyre table, the M60A3 / M113A2 track and turret
  tables): the models read the same numbers as the simulation. `m60a3.js TRACK.RETURN` / `REAR.teeth` and
  `m113.js TRACK.FRONT.teeth` are not in ngc-ground's track table: local constants here, checked against the JS.
- `Model` and `gamemats` were not changed. No ngc-core method was missing; no lint switched off (one `#[allow(clippy::neg_cmp_op_on_partial_ord)]` on a `!(x > 0)` that must stay NaN-true). native/app was not touched.

## For the next agent on this domain

1. **Goal 5, the air-defence models**, on this crate and its test pattern (`_support/groundwalk.mjs`, `tests/common`):
   first kit.js (`BAKED` / `BAKED_SMOOTH` / `lam` / `basic` materials, the primitive helpers, and `bake`: per-face
   weathering from its own LCG (`s = (s * 9301 + 49297) % 233280`), every painted mesh merged into its `userData.part`
   ancestor, the meshes removed), then models.js's builders in order (VADS on this crate's M741A1 hull, ZSU-23-4,
   CIWS, Sparrow, Talon, LANCE) with their userData contract (yaw / pitch / spin / radar / dish / muzzles / cells /
   lamp / flashes / team / glow), keeping models.js's module counter `SEED` (one per build, process order), then
   sam_sa2.js `buildSA2Site` / `buildGuideline`, sam_hawk.js `buildHawkBattery` / `buildHawkMissile`, sam_talon.js
   `buildTalonRound` (their behaviour is ngc-war's already).
2. Hand the program what it needs: the models are built with `build_*` (see "Per vehicle"); materials carry the
   RenderKit roles and `rkud2` detail; canvases are named in each model's `canvases`; track links are
   `Model::instances`; the detached station roots go under the turret / cupola / ramp as armorcraft.js does.
3. `modelkit.lookFrom` against `ngc_ground::wheeled` (a golden of a few sim states -> look) when the craft glue lands.

## Canvas drawings and air defence (ngc/native-canvas-ground)

### State (rewritten at every commit)

- Branch `ngc/native-canvas-ground` off `ngc/native` f3e6234d. Brief: common.md + models.md + canvas.md + canvas-ground.md.
- Done and committed: all four goals. Every vehicle canvas as recorded calls (tests/canvas_ground.rs, 6 tests) and
  the air defence as models (tests/defence.rs, 3 tests): tables below. fmt and clippy clean on the crate.
- In progress: nothing. Final checks passed: fmt, clippy (ngc-models-ground, ngc-models-naval), cargo test
  ngc-models-ground, `node tools/golden/all.mjs models/` 72/72 deterministic, no golden changed.
- Next (a successor): the HAWK's behaviour (`createHawkBattery`) is ported nowhere; `modelkit.lookFrom` against
  `ngc_ground::wheeled` when the craft glue lands (it now also fills the panels' `Look` fields).
- Do not trip over: canvas keys are material map names already in the model goldens: never rename them. Math.random
  canvases follow the C-130 pattern (`draw_canvas_with(name, measure, rnd)`; `draw_canvas` = Mulberry32(1980 + index)).
  ngc-models-naval `defence::next_seed` is pub (one models.js SEED for the process).

Exporters `tools/golden/models/canvas-ground-*.mjs` (shared `_support/groundcanvas.mjs`: recording canvases, Math.random
= mulberry32(1980) around each build and stamped at every canvas made), goldens `native/golden/models/canvas-ground-*`,
test `native/crates/ngc-models-ground/tests/canvas_ground.rs`. Drawing code: `src/canvas.rs` (the static recipes,
`Draw` on every `CanvasTex`), `src/interiordraw.rs` (interior.js's dial kit and panels).

| Goal | JS | Rust | Cases | Values, bit-identical | Status |
|---|---|---|---|---|---|
| 1 | modelkit.js starTex, stencilTex (decalTex's drawings) | canvas.rs `star`, `stencil` | canvas-ground-modelkit.json: 10 (both rings, every stencil argument) | 5,068, 100 % | done |
| 2 | m151model.js / m35model.js decals | `M151` / `M35` `canvas_names`, `draw_canvas(_with)` | canvas-ground-m151.json, -m35.json: 6 canvases each | 5,830, 100 % | done |
| 2 | interior.js P, dial, needle, odo, plate, shiftPattern, lampDot, toggleSw, PANELS.*.draw; cabin.js glowTex | interiordraw.rs; `Interior::{update_live, draw_background, draw_panel, draw_canvas(_with)}`; `Cabin::{canvas_names, draw_canvas}` | canvas-ground-interior.json: 6 vehicles, background + first drawing + 8 script steps each (30 redraws) | 74,435, 99.99 % (sin / cos: worst 1.2e-16 rel) | done |

Notes:
- **Math.random**: a canvas's dice start where the generator stood when it was made; `CanvasTexture` then takes 8
  more (its and its Source's uuids: `THREE.MathUtils.generateUUID`), proven in the modelkit cases.
- **The panels** (`interior.<id>`): the background canvas (not a texture) is drawn once at the build (260 wear strokes,
  1,300 dice) and every redraw is `drawImage(background)` then the gauges; `Interior::update_live(md, look, dt,
  inside)` returns true when the JS would redraw (every 1/12 s while inside): then draw `interior.<id>` again. The
  state a redraw inherits from the last (asserted in the test) is only what every drawing sets before use. The look's
  new fields (`Look::{kmh, odo, fuel, temp, oil, rpm, air, battery, running, generator, lights, starter, ignition,
  fire}`) are lookFrom's: `sim.kmh`, `sim.odometer`, `sim.fuelL / spec.fuel.capacity`, `sim.eng.temp`, `sim.eng.oilP`,
  `sim.eng.rpm`, `sim.airPsi`, `sim.battery`, `sim.eng.running`, `sim.genOn`, `sim.lights`, `ctl.starter`,
  `ctl.ignition !== false`, `sim.dmg.state.fire`.
| 2 | tankmodel.js stencil, the MLC 60 disc; m113model.js stencil | `Tank` / `Apc` `canvas_names`, `draw_canvas(_with)` | canvas-ground-tankmodel.json (7), canvas-ground-m113model.json (M113A2 + M741A1, 5 each) | in 22,484, 100 % | done |
| 2 | tankinterior.js dial, label, drawCP, the round-robin in both `update`s | `draw_dial`, `draw_cp`; `TankInterior` / `M113Interior` `update -> Vec<String>` (the names redrawn), `canvas_names`, `draw_canvas` | canvas-ground-tankinterior.json: both builds (27 canvases), 9 + 5 script steps (28 redraws incl. 2 M21 panels, the hidden-station gates) | 13,111, 100 % | done |
| 2 | armorstations.js plate | `Stations` `canvas_names`, `draw_canvas` | canvas-ground-armorstations.json: 9 + 5 plates | 420, 100 % | done |
| 3 | civmodel.js plate, lettering | `Civ` `canvas_names`, `draw_canvas(_with)` | canvas-ground-civmodel.json: the four cars (10) | in 22,484, 100 % | done |
| 3 | boxcarmodel.js | - | - | - | no canvas |

### Per vehicle: the canvases (the program's textures)

Values: the numbers on the tape (sizes included). Every one bit-identical except the panels' 7 of 74,435 (sin / cos).
"Dice": the drawing's own `Math.random` calls (the program's `draw_canvas` uses Mulberry32(1980 + index)).

| Vehicle | Canvas | Size | Static / redrawn (by what) | Calls | Values | Dice |
|---|---|---|---|---|---|---|
| M151A2 | `starfalse` | 256² | static | 257 | 387 | 240 (60 chips) |
| | `st:<text>51296#e2dfcf` x 5 (`1-7 CAV`, `HQ-4`, `U.S. ARMY`, `USA 4D2961`, `1-7 CAV   HQ-4`) | 512 x 96 | static | 87 each | 208 each | 160 (40 rects) |
| M35A2 | `starfalse`, `st:` x 5 (`USA 4C6620`, `2-504 FA`, `HQ-12`, `2-504 FA   HQ-12`, `U.S. ARMY`) | as above | static | as above | as above | as above |
| M151A2 interior | `interior.m151` | 1104 x 240 | redrawn 12 Hz while inside (`Interior::update_live` -> true) from the `Look` | 500 (+ the background: 823) | 504 (+ 1,448) | background 1,300 (260 wear strokes) |
| M35A2 interior | `interior.m35` | 1280 x 252 | as above | 779 (+ 651) | 775 (+ 1,209) | as above |
| cars' interiors | `interior.<id>` (landrover, hilux, beetle, lada) | 672 x 256 | as above | 285-309 (+ 522) | 286-310 (+ 1,046) | as above |
| every cab with lamps | `cabin.glow` | 64² | static (once per process) | 6 | 19 | none |
| M60A3 | `tank.stencil<n>:<text>` x 4, `tank.stencil.B21.-1`, `.1` | 256 x 64, 512 x 64, 256 x 96 | static | 807 each | 2,008 each | 1,200 (400 dots) |
| | `tank.mlc60` | 64² | static | 12 | 10 | none |
| M113A2 / M741A1 | `m113.stencil<n>:<text>` x 5 | 512 x 64, 256 x 64, 256 x 96 | static | 7 each | 8 each | none |
| M60A3 interior | `tankinterior.<n>:gauge <title>` x 6 | 128² | blank until the first update; then two a frame round-robin (`TankInterior::update` returns their names): speed `fm.out.fwd`, RPM `fm.eng.w`, oil `running` / `w`, oil temp `fm.eng.temp`, fuel `fm.eng.fuel / FUEL_L` (OFF without `elec.master`), volts `elec.volts` | ~130-150 a redraw | ~115-125 | none |
| | `tankinterior.<n>:label ...` x 8 | 256 x 43-77 | static | 5-7 | 4-8 | none |
| | `tankinterior.<n>:M21 computer panel` | 256 x 184 | blank until drawn; every third frame while the gunner's station shows: `laser.range`, `fc.battlesight`, `gun.round || next`, `fc.solved`, `laser.ready`, `gun.state`, `stab`, `hydP`, `ttsCool` | ~85 | ~90 | none |
| M113A2 interior | gauges x 6 (as the M60's; only while the driver's station shows: `water` temp), labels x 6 | 128², 256 x 38-68 | as above | | | none |
| crew stations | `armorstations.<n>:<text>` (M60 9, M113 5) | 256 x 30-64 | static | 7 each | 8 each | none |
| Land Rover 109 | `plate:KXA 409F#f2f0e6`, `plate:KXA 409F#e8c838`, `let:LAND-ROVER#e8e6dc` | 256 x 60, 512 x 80 | static | 10 / 6 | 13 / 8 | none |
| Hilux | `let:TOYOTA#d8dade`, `let:TOYOTA#e8e6dc`, `plate:JL-62-41#f2f0e6` | | static | | | none |
| Beetle | `plate:VW 1200#f2f0e6`, `plate:DK 54-17#f2f0e6` | | static | | | none |
| Lada | `let:ЖИГУЛИ#d8dade`, `plate:Ж 41-27 ГР#f2f0e6` | | static | | | none |

No drawing here uses `getImageData`, `shadowBlur`, `filter` or the wall clock; text is laid out by alignment, never
by `measureText`. The modelkit / tankmodel stencils and the star draw `destination-out` with `globalAlpha` (the
rasteriser's compositing).

### Goal 4: the air defence as models

Rust: `src/defkit.rs` (kit.js whole: `paint`, `BAKED` / `BAKED_SMOOTH`, `box` / `cyl` / `prism` / `prismZ` / `sphere` /
`group` / `star`, `bake` flat and smooth, `userData.stats`), `src/defmodels.rs` (models.js: `build_vads`,
`build_shilka`, `build_talon(side, mount)`, `build_lance`, `build_defence(type, side)` = `BUILD`; `buildCIWS` /
`buildSparrow` are ngc-models-naval's `defence::build_ciws` / `build_sparrow`, wrapped), `src/sams.rs` (sam_sa2.js
`build_guideline`, `build_sa2_site(_with)`, `Sa2Site::set_state`; sam_hawk.js `build_hawk_missile`,
`build_hawk_battery`; sam_talon.js `build_talon_round`). Exporters `tools/golden/models/ground-defence-{models,
sam_sa2,sam_hawk,sam_talon}.mjs` (shared `_support/defencewalk.mjs`), test `tests/defence.rs` (3 tests).

| JS (lines) | Cases | Result | Status |
|---|---|---|---|
| kit.js (104) + models.js (436) | ground-defence-models.json.gz: 10 builds in one process through `buildDefence` (vads 1, shilka 1, ciws 1, sparrow 2, talon 2, lance 2, talonm 2, lancem 0, sparrow 1, ciws 0: the SEED order), a pose each, materials | **every buffer hash-equal** except two compared value by value at Tol::F32: the carrier's `hullShell.normal` (99.87 %, worst 1.0e-15, as the M113 golden) and the ZSU-23-4's smooth `baked.normal` (125,208 values 99.95 %, worst 9.5e-16: loftkit's and the lathe's sin / cos); **matrices 100 %**; contract (handles, muzzles, cells, lens, vents, h, carrier, stats) exact; poses 6,840 values 99.40 % (worst 1.1e-16); materials 99-100 % (sRGB colours) | done |
| sam_sa2.js (geometry: 1-317 of 442) | ground-defence-sam_sa2.json: buildGuideline baked / bare, the site as BUILD.sa2 makes it (the six launchers' handles and numbers, loader, FAN SONG troughs, SPOON REST, cabins), a pose, setState destroyed / restored | **every buffer hash-equal (193 + 142), matrices 100 %**, handles exact; states 13,124 values 100 %; 60 materials paired (the 37 per-mesh dark copies) 100 % | done |
| sam_hawk.js (geometry: 1-106 of 172) | ground-defence-sam_hawk.json: the missile, the battery (handles), a pose | **all hash-equal, matrices and pose 100 %** | done |
| sam_talon.js (28) | ground-defence-sam_talon.json: the round, TALON_RND | **all hash-equal, matrices 100 %** | done |

**Per site (for the program).** One band, no LOD. Materials: one shared `baked` (flat) / `bakedSmooth` (RK armor
role with the army detail, dust 0.2, wear 0.06) for every painted part, plus the separate team, lamp, flash, glow, IFF
and cover materials.

| Model | Objects / meshes | Vertices | Triangles | Materials | Moving parts (what drives them) | Named places |
|---|---|---|---|---|---|---|
| M163 VADS (`build_vads`) | 133 / 92 | 68,722 | 56,293 | 20 (the carrier's 14 + baked smooth, team, lamp, flash x 1...) | `yaw` y (brain.js traverse), `pitch` x (elevation), `spin[0]` z (the M168's barrels while firing), `lamp` visible, `flashes[0]` visible; the carrier is the M741A1 model as built (`carrier`: its running gear and hatches are `Apc`'s, not driven here) | muzzle (-0.08, 0.02, -1.44) pitch frame; h 2.66; the carrier's 5 stencils (`canvas_names`) |
| ZSU-23-4 (`build_shilka`) | 30 / 19 | 68,827 | 23,000 | 7 | yaw, pitch, `radar` y (search spin), `dish` x (track tilt), lamp, 4 flashes | 4 muzzles (±0.62, -0.12 / 0.18, -2.28); h 3.1 |
| Phalanx (ngc-models-naval) | 16 / 9 | 4,543 | 1,550 | 4 | yaw, pitch, spin, lamp, flash | 1 muzzle; h 4.7 |
| Sea Sparrow (ngc-models-naval) | 17 / 13 | 2,531 | 904 | 11 | yaw, pitch, 8 cell covers (visible) | 8 cells; h 2.9 |
| RW TALON truck / mount | 47 / 36, 43 / 33 | 14,611, 4,259 | 5,004, 1,560 | 20 | yaw, pitch, radar y, dish x (track wobble), lamp, 4 flashes, 12 cell covers | 4 muzzles, 12 cells; h 3.9 |
| RW-5 LANCE | 35 / 27 | 3,709 | 1,408 | 5 | yaw, pitch, lamp; `glow` (seams, bearing, lens: emissive by charge), `fin_m` (fins glow after a shot) | lens / muzzle (0, 0, -4) pitch frame, 7 vents (yaw frame); h 4.0 |
| SA-2 site (`build_sa2_site`) | 262 / 59 | 73,553 | 24,724 | 17 | FAN SONG `yaw` / `pitch` / `dish` / `lamp`, troughs `az_t` x and `el_t` y (the search nod); SPOON REST `radar` y; per SM-63 `az` y / `el` x, its `lamp`, its round (`msl`, `slot`: the slide); the PR-11 `loader.root` (position, y: the drive); all ngc-war `defence::sa2` (`sam_animate`, `seat_site`, `sam_launch`); `set_state(dead)` | `Sm63::{msl_y, msl_z, z_r, z_f, az0}`, `Pr11::rear_z`, `sams::sa2` (the dimension table), h 4 |
| V-750 GUIDELINE (`build_guideline`) | 21 / 2 (bare: 57 / 38) | 3,012 | 1,004 | 1 (bare 6 paint Lamberts) | `booster` (detached at separation by samfx) | the JS's zTail / zSusTail are not kept (unused by the port's callers) |
| HAWK battery (`build_hawk_battery`) | 107 / 26 | 17,616 | 5,872 | 1 | per M192 `az` y / `el` x (12° at rest) and its 3 rounds; PAR `rot` y, CWAR `rot` y, HPIR `az` y / `el` x (createHawkBattery's logic: not ported anywhere yet) | `sams::hawk` |
| MIM-23B / TALON round | 7 / 1, 17 / 2 | -, 996 | -, 332 | 1 | the round's `booster` / `body` | `sams::talon_rnd` |

Notes:
- **SEED**: models.js's counter is ngc-models-naval's (`defence::next_seed`, made `pub` for this: the only change
  outside this crate), so a process that builds ships' mounts and ground units draws the same seeds as the JS. The
  SA-2 site and the rounds bake with fixed seeds (752, 75, 23, 1960, 57).
- The VADS's carrier is grafted (`navkit::graft`) with its materials keyed `m741.<key>`; its canvases are the
  M741A1's stencils (drawn: canvas-ground-m113model.json).
- `Sa2Site::set_state` keeps the JS's per-mesh dark copy (`userData.dmat`, made once, key `<key>#dead<ObjId>`).
- `keep_paints()` is buildGuideline's `baked: false` (the paint meshes stay with one Lambert per paint).

### Not ported here, and why

- `armorsight.js` (the gunner's sight overlay and the thermal post-process): the program's (brief).
- `units/defence/cm.js`'s canvas: the countermeasures HUD widget (a DOM canvas with CSS), UI, not a model texture.
- `samfx.js` `createSamVisual` (the missiles' flight visuals: smoke, the booster drop): ngc-war's `defence::samfx`
  has its behaviour; its meshes are effects for the program.
- sam_sa2.js `installSiteLogic` / `ud.refill` (ngc-war `defence::sa2` has the logic), sam_hawk.js `createHawkBattery`
  (lines 107-172: the HAWK's fire control and launcher drive; **not in ngc-war either**: whoever ports the HAWK's
  behaviour drives `HawkBattery`'s handles).
- buildGuideline's `zTail` / `zSusTail` (numbers the flight visual reads: `sams::sa2` has the terms).
- No drawing needs `getImageData`, `measureText` layout, `shadowBlur`, `filter` or the clock; nothing left behind a
  hook. No new JS defect found in this pass.

# ngc/native-models-war: the RUNAWAY's machines (brief `models-war.md`, goal 2)

### State (rewritten at every commit)

- Done and committed (55502dfb): stridermodel.js, hovertankmodel.js, mbtmodel.js as `src/runaway.rs`, on
  ngc-models-naval's `rwkit.rs` (which gained the seized-hardware palette, `rwMats().armor`, `scaleAll`, `placeSeg`,
  `placeBasis`); golden `ground-runaway.json` (exporter `tools/golden/models/ground-runaway.mjs`), `tests/runaway.rs` green.
- Nothing in progress. Next: the program's use (see below); groundwar.js's `mergeUnit` (static parts merged per rigid
  frame) is `ngc_geo::merge`'s, not these models'.

| JS | lines | Rust | golden cases | bit-identical | status |
|---|---|---|---|---|---|
| runaway/stridermodel.js | 233 | runaway.rs `build_strider` | xm7 + coil: build, 6 updates each, materials | build 100 %; 144/144 buffers; updates 99.46 % (worst abs 1.1e-16) | done |
| runaway/hovertankmodel.js | 138 | runaway.rs `build_hover_tank` | build (+ shadow), 4 updates, materials | 100 %; 62/62 buffers; updates 100 % | done |
| runaway/mbtmodel.js | 226 | runaway.rs `build_mbt` | m1a2, t90m: build, 3 updates each, materials | 100 %; 144/144 buffers; updates 100 % | done |

**STRIDER** (`build_strider(weapon, tag)`): 41 objects, 24 meshes, 7,468 vertices, 2,500 triangles (coil: 40 / 23 /
7,668 / 2,566); materials `rw.body` (ceramic, vertex colours, RW detail), `rw.glow` / `rw.glowDim`, `rw.shadow`, the tag
decal. Handles: `parts` (pelvis, torso, head, thigh/shin/meta/foot/upper/fore x2, gun: each a group with `<name>Body`
and `<name>Glow`), `shadow`, `glows`. The parts are placed in WORLD space from `S.pose()` (`update(StriderLook)`):
the root stays at identity; the program fills `StriderLook` from `MachineParts::Strider(&Strider)`: `Strider::pose()`
(ground, pelvis, basis.f/u, torso.f/u, head, legs: hip/knee/hock/toe/foot_f/n, arms: sh/elbow/hand, gun_pos, gun.f/u),
`up` (mode stand or walk), `head_yaw`, `head_pitch`, `armed`, `hp[weapon]`, `c`, `alive`, `dmg_taken`, `glitch`,
`id`. Contact: the feet from the pose (the pad bottom is the foot's origin); the shadow at `ground + 0.02`. Canvas: the
tag (`stencil_name(tag, 128, 48)`, no bars, #1a1d20, bold 30px monospace) on the torso's back plate.

**RW-7 hover tank** (`build_hover_tank(tag)`): 29 objects, 19 meshes, 12,574 vertices, 4,232 triangles; its blob shadow
is a second `Model` (`shadow`: one plane, placed at `groundY + 0.04` under the tank when a ground height is given).
Handles: hull, turret (rotation.y), gun (rotation.x), head (the sensor's slow sweep), pd, fans[4] (spin), under[4] and
`glow_mat` (the underglow's opacity). `update(HoverLook)` from `MachineParts::Hover(&HoverTank)`: `p`, `q`,
`turret_yaw`, `gun_pitch`, `fan`, `alive`, its yaw. The root IS the sim body (origin at the hull centre, 0.55 m above
the skirt hem: `rw7::SKIRT_Y`). Canvas: the tag (`stencil_name(tag, 256, 64)`) on the hull's left side.

**Seized MBTs** (`build_mbt(MbtType, tag)`): M1A2 SEPv3 45 objects, 24 meshes, 16,794 vertices, 5,600 triangles; T-90M
41 / 22 / 16,062 / 5,356; materials `rw.armor` (armor role, armour detail), glow, glowDim, shadow, two tag decals.
Handles: body (pitch / roll), hull, turret, gun, wheels[2][n], sprockets[2], shadow. `update(MbtLook)` from
`MachineParts::Mbt { pos, yaw, pitch, roll, turret_yaw, gun_pitch, wheel_spin }` and the machine's `alive`. Origin on the
ground under the hull centre: stand the root on the ground the drive stands it on. Canvas: the tag (`stencil_name(tag,
256, 64)`, #d8f6ff, bold 42px monospace) on both turret sides.

No LOD in the JS for any of the three (the war draws dozens): none added here (goal 4 not reached).

JS defects carried: hovertankmodel.js `head.rotation.y = sin(headA) * 0.9 + (T.alive ? 0 : 0)` (a no-op term, kept as
`+ 0.0`); stridermodel.js `torsoKit(tag)` never reads `tag` (and is called without it).
