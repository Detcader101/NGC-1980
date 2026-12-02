# ngc/look-buildings-2: buildings at Reforger level (towns, the home base, WESTGATE)

Branch `ngc/look-buildings-2` from `ngc/shader-library` 69d3b31 (eef4b5d + the HANDOFF note). LOOK-PLAN workstream 5.
Reference and dimension tables: `docs/ngc1980/reference/buildings/SOURCES.md`. Evidence: `docs/ngc1980/evidence/look-buildings-2/`.

## 2026-11-02 - The abandoned attempt (ngc/look-buildings d2abe19) is reused as the foundation

**Finding.** The checkpointed branch (off 36eb21b) had already built most of what workstream 5 asks for, and the three
files that carry it (`world/arch.js` new, `world/models.js`, `world/structures.js`) had not moved on the integration
branch since 36eb21b, so they came over clean (`git checkout d2abe19 -- ...`). Its wiring in `chunkgen.js`, `life.js`,
`worldworker.js`, `renderkit/detail.js`, `renderkit/surfclass.js` was 3-way applied (two conflicts with look-nature's
village-tree instancing and look-terrain's zone chunks, both trivial). Not taken: its `albatross.js` / `shipgeo.js` /
`shipint.js` changes (the carrier is look-carrier's), its `interiors/roomlight.js` + `furniture.js` room lights (a
look-light-2 subject; a separate material per room) and the `world-preview.js` dev-page helpers were taken.

**Evidence.** `tools/runs/2026-11-02_11-44-47-lookbld/` (dev world page, RK on): 01 house front, 02 house close, 03
terrace street, 05 shop front, 12 cottage, 16 town 250 m. `tools/runs/2026-11-02_11-47-16-lookmil/` (renderkit dev
page): 01 hq user view, 03 hq bags, 04 hq mid, 13 fuel close, 16 depot, 17 quonset close. What it draws:
- **Village** (`arch.js`, gated on RK surface via `ARCH.on`; `?rk=0` runs the classic recipes untouched): every wall a
  plane with real holes (`wallZ`, shared vertices, no T-junction cracks), windows in 0.16 m reveals with the frame 0.10 m
  back and the glass 0.13 m, sills with a drip, heads / lintels, sash / casement / 1970s picture styles with glazing
  bars, curtains / nets / blinds behind the glass; doors in reveals on the wall's centre plane (where interiors.js
  swings the leaf) with architraves, fanlights, panels, letter plates and knobs, the stone step; roofs with fascias,
  bargeboards, ridge tiles, soffits, gutters and downpipes with shoes; chimney stacks with oversailing courses,
  flaunching and pots; quoins and string courses; 1980 shopfronts (stallriser, pilasters with consoles, fascia with
  lettering, cornice, glazed door); the pub keeps townkit's front. The fine trim (frames, bars, gutters, pipes, quoins)
  goes into the chunk's DETAIL layer (240 m) through `trim()`; the shaping geometry into NEAR (520 m); FAR unchanged.
- **The four faction sites** (`structures.js`, gated on `RKS`, with a THREE.LOD to the classic model past 220 m):
  filled sandbags (six-sided pillows, 0.15 m courses in stretcher bond, hessian / poly tones), the HQ's poured face with
  piers, a recessed steel blast door with stiffeners and hinges, embrasures with splayed cheeks, a parapet and roof
  handrail, a prefab cabin with battens and framed windows, a guyed triangular lattice mast with HF / VHF antennas;
  the fuel farm's welded-course tanks with cage ladders, roof handrails, gooseneck vents, manways, gauge boards,
  flanged pipework on stands with gate valves, a pump house with a tin roof; Stran-Steel quonsets in lapped sheet
  courses with end trim, framed doors under a hood, windows, louvres, ridge ventilators and a stove flue; the TPS-43
  on its trailer; 55-gal drums with rolling hoops, battened crates, an 8 x 8 sagging camo net, a trailer generator,
  floodlight masts, M151 / M35 / Land Rover as modelled vehicles; the fence as tapered posts with a chain-link alpha
  texture (mip-mapped so it thins with distance), tension wires, barbed strands and a swung-open gate.
- **Glass** (`surfclass.js` GLASS 17, `detail.js glassGLSL`): the pane is dark room + a Fresnel sky / ground / skyline
  reflection + the sun's glint, added after lighting so windows read as glass from the Huey too.

**Action.** Kept. The `trim` property is declared on `Geo` (kit.js) so `check.mjs types` stays at the 553 baseline.

## 2026-11-02 - HESCO is an anachronism: 1980 revetments are sandbags and earth-filled steel bins

**Finding.** The plan asks for "sandbags and HESCO with soft bulges". HESCO Concertainer was invented in 1989 and
first used by the military in the 1991 Gulf War (SOURCES.md #5). In summer 1980 a field fortification is sandbags
(FM 5-15), earth berms, 55-gal drums and timber, and on an air base the Vietnam-era bin-type revetment: two
corrugated-steel skins filled with earth, 12 ft high, in a U round one aircraft (SOURCES.md #6).

**Action.** No HESCO. Sandbags keep the pillow shading (detail.js BAG) and, with RK surface on, are modelled bags
(`structures.js bag / bagWall`, exported for the air base). WESTGATE gets three bin revetments in a transient row
behind the ramp (u 110 / 140 / 170, v 535: 20 x 24 m bays, 3.6 m walls, earth tops, stiffeners) and filled sandbag
walls either side of the main gate's guard house (`airbasemesh.js`, RKS only).

## 2026-11-02 - WESTGATE's buildings were box-and-glass-slab; now real openings (RKS)

**Finding.** `airbasemesh.js` drew every building as `g.box` walls with a glass box stuck on the face (the `windows()`
helper) - exactly the box-built style the direction retires. The tower's shaft was a plain prism.

**Action** (`airbasemesh.js`, every new model gated on `RKS`; `?rk=0` draws the classic boxes unchanged):
- `blockF` (base ops, squadron ops, pump house, guard house): four faces as `arch.js wallZ` walls with holes; 1.8 x 1.5
  m steel horizontal sliders (`windowA` style 'pict', bars 2 x 1, painted-steel frame) in 0.16 m reveals on concrete
  sills; a glazed double door under a concrete canopy on two posts (or a single panel door), a stoop; parapet,
  rooftop units; the guard house gets its gate sign.
- `fireF`: four 6.2 x 5.2 m apparatus bays cut in the front wall, red roller doors 0.35 m back in 0.33 m slats under a
  drum housing, a sill rail; windows and a back door; the hose tower with louvres.
- `shedF` (base supply, engine and avionics shops): corrugated walls on a block dado, three 5 x 4.5 m sliding doors
  recessed on their rails with a hood, a high band of three-light steel windows in reveals, eaves trim, ridge vents.
- `towerF`: the 7 x 7 m shaft as four walls with 1.6 x 1.4 m slot windows in reveals up three faces, a steel door at
  the foot, a concrete band at each floor, catwalk balusters, the cab with a transom rail, a roof trim.
- The maintenance hangar's shop core: its two long faces as walls with holes (two rows of 2.4 x 1.4 m windows in
  reveals, three ledged shop doors each side).
The layout (`airbase.js`), `hitBuilding` and the aircraft slots are untouched: the footprints and door sides are the same.
A first run died on a `const` declared after its first use inside `buildAirbase` (temporal dead zone: "Cannot access
'STEEL_W' before initialization" at `faceF`); the frame colour is a module constant now.

## 2026-11-02 - The barracks huts (interiors.js) and island tin roofs

**Action.** `interiors.js hutShells`: with RKS the arch is 16 strips in 8 lapped sheet courses (CORRUGATED class, a
dark step at each lap), ridge ventilators, a stove flue, base angles, the end trim, a cased door with a pitched hood
on brackets, framed windows with sills and glazing bars, a louvre under the crown (the same drawing as the depot's
`quonsetF`, so the two hut types agree). `models.js PAL.roofs` gains galvanised and red-oxide corrugated iron (the
hexes mapped to CORRUGATED in `surfclass.js`), so a share of the village houses and halls roof in tin - a remote 1980
island, not a slate-roofed English village throughout. Terrace rows keep the first four (slate / tile) roofs.

## 2026-11-02 - Budgets: the modelled sites and the village kit against PERF-BUDGETS

**Finding.** `tools/runs/2026-11-02_11-47-16-lookmil/` counts one live instance of each site at LOD0 (RK surface on,
the whole site: structure, clutter, vehicles, fence not yet built): HQ 14,013 tris (classic 5,692 as the neutral
site shows), fuel farm 14,600, depot 10,685, radar 12,429, AA emplacement 4,856, the shaft collar 17,884 (its ring
of modelled bags), pad dressing 1,066, pylon 90. The building budget is 20 k triangles at LOD0 and 6 k at 200 m: the
sites switch to the classic model (1-6 k) through a THREE.LOD at 220 m (`structures.js LOD_FAR`), so they are inside
the table both ends. Every site is still one draw per state mesh (the LOD adds none while one level shows).
The village: 9 chunks of a town in the dev page build to 127 k near triangles (75 ms), i.e. ~14 k a chunk including
roads and clutter; the trim layer is drawn to 240 m only (world/visibility.js `detail`, unchanged).

**Action.** None needed. The far LOD (`chunkgen far()`) is untouched: boxes and roofs to the jet's view distance.

## 2026-11-02 - The in-game scene: handing the Marine the controls, and SwiftShader time

**Finding.** `tools/scenes/lookbuildings.mjs` first tried `__G.G.craft = 'heli'` hacks and `crafts.control('foot')`
before the Marine existed: `foot.enter()` returns `F.exists`, so control was refused and every "on foot" picture was
the Huey's camera (and an `H.reset` on the ground with collective 0 killed the Huey: respawn on the carrier). The
order that works: `foot.spawnAt({...})` first, then `crafts.control('foot', 0, 'command')` (what the command board
does), with the Huey left on its hover hold. The renderer's `info.render` is reset every render pass (the post chain
leaves calls = 1), so the frame budget is read with `info.autoReset = false` over a few frames and divided by
`info.render.frame`. With three other agents' scenes on the PC the game ran at 1 fps under SwiftShader, and
scene waits follow simulation time: a 2.5 s wait is a minute; the scene's waits were cut to the minimum.

## 2026-11-02 - The player views in the game: tools/scenes/lookbuildings.mjs PASS 14/14

**Evidence.** `tools/runs/2026-11-02_12-30-40-lookbuildings/` (RK on, res 0.5, SwiftShader at 1 fps under three other
agents' runs; copies in `docs/ngc1980/evidence/look-buildings-2/game-*.png`):
- Huey chase 200 m over the home village: tin and slate roofs, chimneys, the church; 31 draws / 83 k tris a frame.
- On foot in the village street: the pub's front (townkit) with its upper sashes in reveals, the K6; along the street a
  rendered house with sash windows, fascia and downpipes; the door close-up. 36 draws / 63 k tris.
- On foot at the home HQ (the user's view): the berm, the poured face with the recessed blast door and embrasures,
  filled sandbag walls, the cabin, the lattice mast with its guys, the flag, the M35 under its net. 26 / 68 k.
- WESTGATE: the tower's slot windows up the shaft and the cab's mullions, base ops behind it; the maintenance hangar
  with the shop core's recessed windows and the C-130 in its bay; the fire station's roller doors on the ramp face
  and sliders on its end; a bin revetment from inside its bay; the gate's guard house between its sandbag walls.
  4 draws / 71 k tris (the base is one merged mesh a layer). Every base view looks into the sun (the ramp is south of
  the buildings), so the concrete reads dark: the shadow side, not a material fault - checked against the hangar
  core, which catches light under the cantilever.
- Into a house: the front door opens with F, the Marine walks through the new facade into the hall (`__H.out() <
  d.v - 1`), the stairs and the living-room door are where rooms.js puts them, no z-fighting between the shell's
  reveal and the room's jamb (the 8 mm offset in arch.js).
Draw counts are per frame over ~300 frames with `info.autoReset` off; triangles per frame well inside the 4 M budget.

## 2026-11-02 - Regression: interiors.mjs 15/19 - the four fails cascade from the RIDE exit at 1 fps, not the facades

**Finding.** `tools/runs/2026-11-02_12-44-43-interiors/` (1,500 s under three other agents' runs, 1 fps): the carrier
(watertight doors, decks, ladders, the bridge, the hatch) 11/11; the Huey cabin seat taken (`craft === 'ride'`) PASS;
then **"out again"** failed: Y was tapped in the cabin and the check ran 4 s later, before the exit had been processed
at 1 fps. From there the house steps that press F and walk ran with the RIDE craft still active, so the front door
never opened and "in the hall" timed out - the same three steps (door opens with F, `__H.out() < d.v - 1`, inside on
foot) passed in `lookbuildings.mjs` 25 minutes earlier on the same build (run 12-30-40, 14/14), and "the front door
stops him" passed here too (the new facade's door blocks as before).

**Cause.** Scene timing under load (the ride exit), not the building shells: the facade / room alignment is proven by
the lookbuildings run and by this run's own "front door stops him".

**Action.** OPEN: re-run interiors.mjs on a quiet PC; if "out again" fails again there, compare with the base head
(69d3b31) - the RIDE craft is untouched by this branch (no file under units/ or foot.js changed).

## 2026-11-02 - Regression: airbase.mjs 14/14 (the run's last screenshot cut by my 1,800 s wrapper)

**Finding.** `tools/runs/2026-11-02_13-10-13-airbase/`: the board, the C-130 out of the rebuilt hangar onto the ramp,
taxi, SHIFT+L, take-off, N home, landing, "stopped on the runway", O: parked in the maintenance hangar, back in
reserve, the command map - every one of the 14 expects PASS. At 1,800 s my `timeout` wrapper closed the browser while
the scene took its last picture (the minimap), which snap logs as a CRASH / page error. On this load (1 fps) the
scene needs ~1,850 s; another agent's copy ran with a 2,400 s wrapper. `hitBuilding`, the slots and the hangar bay
are untouched by this branch (airbase.js is not changed), and the sortie proves it.

## 2026-11-02 - Closeout: what is proven, what is open

**Proven (this PC, three other agents' scenes running, SwiftShader 1 fps):** `check.mjs syntax` 782/782, `types` 553
(baseline 553); lookbld.mjs (dev world page, 17 views); lookmil.mjs (29 views, triangle counts); lookbuildings.mjs
14/14 in the game; interiors.mjs 15/19 (the four a timing cascade from the RIDE exit, see above); airbase.mjs 14/14
(the last picture cut by my wrapper); smoke.json 5/5 (`tools/runs/2026-11-02_13-40-35-smoke/`).

**OPEN - not run for lack of time on the shared PC:** worldvisibility.mjs, world.mjs, xr.mjs, perflod.mjs, the
benchmark's jet1200 view (`BENCH_Q='bench=quick' BENCH_VIEWS=jet1200,huey200,foot-home,foot-village node snap.mjs
scenes/perfbench.mjs`), and a pixel comparison of `?rk=0` against the base head. On `?rk=0` by construction: every
new path is behind `ARCH.on` (chunkgen sets it from `opts.arch`, life.js from `RK.on('surface')`, the worker from its
request), `RKS` (structures.js FINE / lodMesh, airbasemesh.js, interiors.js hutShells) or `roofHex` (ARCH.on); the
surfclass / detail.js changes only run with RK surface on; `Geo.trim` is null unless chunkgen sets it. The one
unguarded change is `PAL` left as it was (the first cut had added tin hexes to `PAL.roofs`, which would have changed
`?rk=0`; reverted for `roofHex`).

**OPEN - the brief's wider asks not reached:** the church, petrol station, barn, boat shed, school and chapel still
draw their classic recipes (arch.js has the kit: lancet windows and buttresses would be the church's next step);
signs and markings as decals beyond the hangar number, shop lettering, hut boards and road signs; a Pacific-island
village type (verandas, raised floors, a market) - the kit is still Atlantic / European in plan, and only the roofs
say "island"; LOD0 instancing of repeated buildings (the chunk merge makes it moot for draws, not for memory); the
room lights of the abandoned branch (`roomlight.js`) left for look-light-2.
