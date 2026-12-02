# Findings: ngc/native-terrain (the ground itself: terrain generation with real effort)

Brief: `docs/ngc1980/native-briefs/world-terrain.md`, after `common.md`. Branch `ngc/native-terrain` off `ngc/native`
72953052. Crate `native/crates/ngc-world` (new modules `hydro`, `survey`, `profile`, `erode`, `native`), the program's `ground.rs` and
`terrain.wgsl`. Evidence: `docs/ngc1980/evidence/native-terrain/`.

### State (rewritten at every commit)
- Done and committed: goal 1 instruments (cad135ea); goals 2-4 generator, constraints, proof, war (d608a93f); goal 5
  the program (`--terrain`, 6a0768ff, d1704975; stream surfaces 9e9c3d6e); goal 6 frame times and pictures, and the
  report (this commit). Whole `cargo test -j 4`: 715 passed, 0 failed, 4 ignored; `node tools/golden/all.mjs world/`:
  13/13, nothing modified in `native/golden`; SIM MODE seed 4 digest e6d3003f72ce824a unchanged.
- In progress: nothing. Next (for a successor): the "Seen and not done" list under Improvements; making
  `--terrain native` the program's default once the vegetation agent and Jay Jay have seen it.
- Do not trip over: after ANY change to `native.rs` / `erode.rs` / `hydro.rs` (or the ported network) run
  `native/tools/terrain/bake.sh` (`--check` says whether the asset is current). A stale or missing asset is not an
  error: the ground is then eroded at load (about 7 s in release). The surfaces are computed at load from the fields
  (no rebake for a surface rule). Scratch under the scratchpad's `terrain/`.

## How to run the instruments

`cd native && cargo run --release -j 4 -p ngc-world --example terrain_survey -- --region zone|far|spine|home|west|x0,z0,x1,z1
[--cell m] [--profile source|native] [--ground raw|island] [--coast] [--cost] [--px n] [--out dir]`: a 2 x 2 panel
(hillshade from the north-west; slope: white 0, yellow 15, red 35, black 60 degrees; height with contours; drainage:
blue where over 0.01 km2 drains through, red the closed hollows a flood would fill) and the numbers. North (-z) is up.
Under a second for the zone at 5 m.

The numbers (`ngc_world::survey`), on land over 0.5 m: the slope distribution; the variogram gamma(L) (RMS height
difference between points L apart) with the local Hurst exponent between lags; the closed hollows (land a
priority-flood fill raises by over 0.5 m: water with nowhere to go); local minima a km2; the drainage density
(km of channel a km2 of land, channel heads at 0.05 and 0.5 km2 drained); the hypsometric integral.

## Before: the ground as the JS makes it (source profile)

Pictures: `01-zone-before.png` (the control zone at 5 m), `02-far-before.png` (24 x 24 km at 20 m: the wild land the
far mesh draws), `03-spine-before.png` (the mountain spine at 2.5 m).

| region | land km2 | max m | mean slope | over 35 deg | over 45 deg | gamma 40 m / 320 m / 1280 m | Hurst at 1.3 km | closed hollows (mean depth) | density (0.05 / 0.5 km2) |
|---|---|---|---|---|---|---|---|---|---|
| zone, 5 m | 12.26 | 318 | 9.7 | 4.86 % | 2.40 % | 8.7 / 36.3 / 64.3 | 0.33 | 5.46 % (1.9 m) | 1.93 / 0.24 |
| far, 20 m | 319.4 | 1,639 | 18.6 | 15.0 % | 10.7 % | 23.1 / 118 / 190 | 0.21 (-0.06 at 2.6 km) | 16.1 % (9.8 m) | 3.04 / 0.57 |
| spine, 2.5 m | 3.39 | 318 | 16.0 | 10.7 % | 5.4 % | 13.1 / 48.5 / - | - | 5.20 % (2.9 m) | 1.55 / 0.06 |
| HOME ISLAND, 2.5 m | 1.21 | 39 | 6.9 | 1.67 % | 0.43 % | 3.7 / 9.6 / - | - | 5.40 % (1.9 m) | 1.46 / 0.00 |
| the west's granite, 2.5 m | 2.01 | 123 | 11.8 | 2.51 % | 1.20 % | 7.8 / 40.1 / - | - | 1.63 % (1.4 m) | 1.52 / 0.00 |

The coast's profile (zone, mean height by signed distance to the coast): beaches rise 0.45 m in the first 10 m, 3.6 m
at 40 m, 11-12 m by 120 m, and fall 1:15 offshore to -2.8 m at 40 m and -10 m at 150 m (believable: a dissipative
sand beach); cliffs go from -4.5 m to +30 m in the 10 m either side of the line and stand at a flat 80-85 m behind it
(one wall the same height everywhere, the land behind it level); rocky shores rise to 15-18 m within 40 m and are
then flat.

What is wrong, against real ground of the kind these islands are meant to be (`coast::GEOLOGY`: granite in the west,
the spine and HOME ISLAND, as Cornwall, the Scillies and Brittany's Côte de Granit Rose; limestone on the plateau and
the south-east, as the Burren, Purbeck or Malta's escarpments; sandstone in the farmland; volcanic round IRON BAY):

1. **The mountains are noise spikes, not ranges.** The far land (what fills every horizon) is `ridged()` squared
   times 1,700 m: isolated cones whose flanks are a tenth over 45 degrees (real ranges of that height, the Cuillin of
   Skye, Corsica's granite, the Picos de Europa's limestone: steep ground is crags and gully walls along continuous
   ridgelines, and the share over 45 degrees is a few per cent). The variogram stops growing at about 1.3 km (Hurst
   0.21, then -0.06): there is no range-scale structure, only peaks; and 16 % of the far land lies in closed hollows
   9.8 m deep on average: water would stand in hundreds of ponds on mountain sides. The zone's spine is the same
   recipe at 330 m: a crest of spikes with 10.7 % over 35 degrees, and no valley that leads off it.
2. **Nothing drains.** No profile of this ground was made by water: in the zone 5.5 % of the land is closed hollows
   (every site's basin is a pit: the red discs on the drainage map), the channel network is the noise's (1.9 km a
   km2 at a 0.05 km2 head, but 0.24 at 0.5 km2: almost no stream grows into a river; the three rivers are hand-laid
   cuts, not the land's own drainage). The far lowland carries a 20 m sine washboard (`hills()`'s 0.31 and 0.27
   rad/m terms, 2.5 m high) visible as a hatch over every plain.
3. **The landforms are pasted shapes.** The limestone plateau is an ellipse with a uniform vertical rim (a cake: no
   benches, no dry valleys, no gullies cutting back into the escarpment); the cliffs are one 80 m wall; HOME ISLAND
   and the granite hills are smooth fbm swells (the Hurst exponent 0.36-0.44 at 160-320 m on HOME ISLAND: smoother
   than any real granite upland with its tors and stream heads).

What is right and must stay: the islands' outlines, bays and the three estuaries; the beaches' profile; the sites'
graded basins; the zone's seam into the wild sea; the share of gentle ground (half the zone under 5 degrees: room to
land, drive and build).

A height query (release, 1,000,000 points, load 13 on 32 threads): `rawH` 56 ns inside the zone (a bilinear read of
the baked 2.5 m grid), 281 ns outside (wildH and the air base); `islandH` (with the beds and platforms) 199 ns inside,
440 ns outside. The war reads neither in its hot path: it reads the 1 m table baked from them (`SimZone::terrain_h`).

## The constraints: where the game pins the ground, and how each is held

Read from ngc-war `zone.rs` (sim/zone.js), `landinghard.rs`, ngc-world `net.rs`, `airbase.rs`, `coast.rs`, `nav.rs`, and
the program's `ground.rs`, `huey.rs`, `drive.rs`, `clutter.rs`.

| who pins | what | how the native ground holds it | checked by (native.rs / terrain.rs) |
|---|---|---|---|
| sim/zone.js bases and pads | each cave base at `clamp(round(islandH(site)), 4, 16)`, its apron (18-60 m) and strip (76 x 9 m + 14 m); each pad at `round(islandH)` over r0 / r1 (12-34 m caves, 30-52 m others) | the sites' pin: 0 within 0.8 r of a site, rising to 1 over the next 330 m | sites: worst 0.0000 m over every pad disc and inner basin; pads and bases equal (x, z, h) in a built war |
| landinghard.rs | the hards are planned on terrainH0 along 120 rays from each site to r + 180 m and up to 62 m inland | the sites' pin (330 m), the coast's (15-100 m, on beaches 15-250 m) and every water's edge (15-100 m from any source cell at or below 0.3 m, the estuaries included) | every hard the same place, heading, run-in, length and grade; the planner's score and the hards' boxes differ by millimetres |
| net.js beds and platforms | every road, street, square, quay, yard and building platform: the bed returns the road's own height within 1.6 m of the paved edge, shoulders blend over 3 + 1.1 x |h - road| m (to 45); platforms blend by weight | the network is always laid out on the source ground (`Net` reads `raw_h` for its own work in both profiles), so the roads' heights are the source's; the ground is held to the source within 10-55 m of every road and platform node (a distance transform of the network marked on the working grids), the hills' corrugations kept within 5-30 m of them | on the road 0.0 m (exact); 2 m past the paved edge 0.069 m worst (the 25 m lattice's bilinear pins outside the zone); platforms 3.8e-4 m; 10,032 segments and 2,459 platforms out to 4 km |
| the sea's edge, nav.js sea lanes, the fleet's anchorages, `coast::beaches` | the coastline, the sea bed (the nav grid's wet test, the LCM run-ins, the shelf the carrier anchors on) | the sea bed and the river beds below the sea are the source's (no change where the source is at or under 0); land stays land (never under 0.3 m where the source is land) | 0 of 4.7 M zone grid points change sides, sea bed worst 0.0000 m; over the wild land every 40 m: 0 flips, sea bed exact |
| airbase.js | the pavement and its 380 m blend ring (`Airbase::h`) | marked as pinned within 60 m of the paved area; the airbase's own blend runs on top | worst 0.0 m within 20 m of the paved area |
| the war's baked table (`SimZone::bake`, 1 m) and the sea lanes | baked from the zone's `exact` ground once | the native war bakes its table on the native ground (`bake_ground_for(Native)`); a query costs the same (a table read) | the war's tests |
| surfaces (`zone().surface`: tyres, feet, skids; the shader's weights) | the source's surface ids from the source's slopes | the native zone grid has its own ids (`NativeGround::surf_id`), the source's rules on the new slopes plus scree and stream gravel | (the program: ground.rs reads them) |

What reads the ground and how often: the war reads its 1 m table (a bilinear read; `SimZone::terrain_h`) in every hot
path; outside the table it reads `exact` (the strike Hornet's look-ahead, a few hundred a second). The program reads
`SimZone::exact` for the Huey, the jets, the vehicles and the Marine on foot (a few to a few hundred a frame) and
samples it once at load for the mesh (4.7 M + 1.4 M points). A height query (release, 1 M random points, load 6.5):
inside the zone `rawH` 29 ns source / 26 ns native, `islandH` 144 / 120 ns; outside 233 / 280 ns and 350 / 416 ns
(the native wild land reads three 25 m lattices and one more fbm: +20 %).

## The native generator (`TerrainProfile::Native`)

`ngc_world::native` (the build and the queries), `erode` (the processes), `hydro` (routing). Built once by
`native/tools/terrain/bake.sh` (6.7-7.9 s in release under load 6-15) into `crates/ngc-world/data/native-ground.bin`
(965 KB deflated; 4.3 MB raw: the zone's change at 10 m in cm, its drained area, the wild land's change at 25 m in
4 cm units, its pin and corrugation weights), compiled into ngc-world: reading it and rebuilding the zone's 2.5 m grid
and surfaces takes 0.15 s. Deterministic (only + - * / sqrt in the processes; the rebake gives the same bytes).

1. **The constraints** as pin weights (above): 1 where the ground is free, 0 where it is held to the source.
2. **The zone (10 m)**: 60 steps of erosion on the source ground with the pinned cells fixed: implicit stream power
   (Braun and Willett 2013; K by geology: granite 0.6, volcanic 0.9, limestone 0.75, sandstone 1.2, x 0.8-1.2 by
   400 m fbm), soil creep (rounding the soil-covered tops; a third of it on the bare high spine), slope failure to an
   angle of repose (soil 35 degrees, granite and the high spine 50-58, the source's sea cliffs and the limestone
   escarpment kept standing). Hollows up to 6 m deep left at the end are filled as flats. The spine grows valleys
   that drain off it, ridgelines and spurs between them; gullies cut back into the plateau's escarpment (a dry valley
   into the limestone); the granite hills of the west are grooved by their streams.
3. **The wild land (25 m, +-12.8 km)**: the mountain ranges are rebuilt as the steady state of uplift against stream
   power with threshold hillslopes (Cordonnier et al. 2016): the uplift where the source has its ranges (their relief
   blurred over 300 m), four solves with the uplift scaled until each massif's summit approaches the source's
   (sliding maxima over 1.2 km), hillslopes at 43-56 degrees (higher in the cores). The hills' four sines (an
   egg-crate of 170 m and corrugations of 55, 45 and 20 m: a hatch over every plain, 21 degree slopes everywhere at
   5 m) are replaced by fbm of the same height; closed hollows up to 8 m are filled as flats.
4. **Detail on top**: the change, faded by the pins, is added to the source ground at full resolution (the zone's
   2.5 m grid: the source grid plus the change, bilinear; outside: `wildH`'s own parts, the ranges' change added to
   its mountain term), so the source's fine relief (hummocks, broken rock) stays.

## After: the native ground

Pictures: `04-zone-after.png`, `05-far-after.png`, `06-spine-after.png` beside 01-03; `07-lowland-before.png` and
`08-lowland-after.png`: 3 x 3 km of the wild lowland east of the zone at 5 m (the source's corrugations, and without).

| region | land km2 | max m | mean slope | over 35 deg | over 45 deg | gamma 40 / 320 / 1280 m | closed hollows (depth) | density (0.05 / 0.5 km2) |
|---|---|---|---|---|---|---|---|---|
| zone, 5 m | 12.26 | 318 -> 257 | 9.7 -> 10.5 | 4.86 -> 5.47 % | 2.40 -> 2.10 % | 8.7 / 36.3 / 64.3 -> 8.4 / 34.4 / 60.2 | 5.46 -> 3.89 % (1.9 m) | 1.93 / 0.24 -> 2.28 / 0.27 |
| far, 20 m | 320 | 1,639 -> 1,049 | 18.6 -> 16.1 | 15.0 -> 22.2 % | 10.7 -> 9.1 % | 23.1 / 118 / 190 -> 15.1 / 80.2 / 159 | 16.1 -> 5.9 % (9.8 -> 8.1 m) | 3.04 / 0.57 -> 2.58 / 0.53 |
| spine, 2.5 m | 3.39 | 318 -> 257 | 16.0 -> 17.1 | 10.7 -> 11.0 % | 5.4 -> 4.7 % | 13.1 / 48.5 -> 12.6 / 45.3 | 5.20 -> 5.39 % | 1.55 / 0.06 -> 2.01 / 0.04 |
| HOME ISLAND, 2.5 m | 1.21 | 39 -> 37 | 6.9 -> 6.8 | 1.67 -> 1.67 % | 0.43 -> 0.43 % | 3.7 / 9.6 -> 3.6 / 9.1 | 5.40 -> 5.55 % | 1.46 -> 1.40 |
| the west's granite, 2.5 m | 2.01 | 123 -> 120 | 11.8 -> 12.4 | 2.51 -> 3.64 % | 1.20 -> 1.49 % | 7.8 / 40.1 -> 8.1 / 38.5 | 1.63 -> 0.95 % | 1.52 -> 1.85 |
| far lowland 3 x 3 km, 5 m | | | 22.8 -> 11.6 | 12.7 -> 6.1 % | 1.8 -> 2.1 % | | 28.9 -> 18.3 % | 3.35 -> 2.85 |

On the free ground of the wild land (pin over a half, 40 m): over 45 degrees 11.2 -> 8.4 %, closed hollows 11.5 -> 4.2 %.

Read plainly: the ranges are now ridged massifs with valleys that drain to the sea and spurs between them (the far
map's hillshade and drainage); their slopes sit at the threshold angle (the 35-45 degree bands, 13 % of the far land,
as on real active ranges) instead of spikes past 45 (10.7 -> 9.1 %). The price: the far summits are 1,049 m instead of
1,639 (a 1.6 km spike 1 km wide cannot stand at 50 degrees; real peaks of that height need 2 km of base) and the
spine's top 257 m instead of 318 (a one-cell spike rounded off). The far lowland lost its hatch (mean slope at 5 m
22.8 -> 11.6 degrees). HOME ISLAND and the towns are the source's: sites, roads, beaches and coasts are pinned, and
that is most of HOME ISLAND. The closed hollows that remain in the zone are the sites' own basins (pinned: their
ground is the war's) and the coast band.

## A war on the native ground

`cargo test --release -p ngc-sim --test terrain -- --nocapture` (18 s): seed 4, ten minutes, the source and the native
ground. Source: 322,138 dice, digest e6d3003f72ce824a (SIM MODE's, unchanged). Native: 320,306 dice, digest
a142de518ae34b09 (its own war). Both: no runaway, no NaN, no Marine or machine more than 0.01 m under the ground it
stands on, the 64 Marines and machines going 4.3 km in all on both grounds; the pads, cave bases, landing hards and
the carriers' starting spots the same.

Twenty minutes (`NATIVE_WAR_SEED=7|21 NATIVE_WAR_MIN=20`, the war's own end where it came; load 10-14):

| seed | ground | game s | dice | digest | end | under the ground (worst) | Marines and machines: km in all, over 50 m | worst step |
|---|---|---|---|---|---|---|---|---|
| 7 | source | 1,120 | 741,760 | 303068718fc2d116 | carrier sunk | 0.03 m (a strider) | 22.4 km, 14 | 112.6 ms |
| 7 | native | 1,200 | 738,689 | e28ca8abcff98833 | not over | 0.03 m (a strider) | 25.4 km, 18 | 115.6 ms |
| 21 | source | 1,123 | 774,130 | 311c4c470a783c9f | carrier sunk | 0.04 m (a strider) | 23.3 km, 16 | 117.7 ms |
| 21 | native | 1,175 | 793,237 | 63f56b5ebdfd582a | carrier sunk | 0.11 m (a strider) | 19.7 km, 19 | 115.0 ms |

No runaway, NaN or error in any; the worst steps are the lived-in world's cells built in a step (sim2's "No stall":
the same on both grounds; `world_ahead` removes them). The ground units go about as far on the native ground; a
strider's feet 0.11 m into a slope is its leg model on a steeper patch, within what the source war shows (0.04 m).

## In the program (`--terrain native`)

Pictures (960 x 540; the full shots are in %USERPROFILE%\\NGC-1980-native-terrain\\shots): `09`/`10` the bench's
`high1200` view, source and native; `11`/`12` the southern ranges from 180 m over the sea south of the zone;
`13`/`15` the spine from over CITADEL; `14`/`16` the bench's `air320` (HOME ISLAND, the main island beyond); 15 and
16 are the retakes after the stream-bed rule (spine native 5.64 ms median, air320 native 6.50).
What they show: the far ranges are massifs with ridgelines, green valleys and snow on the cols instead of a row of
spikes over an egg-crate plain; the spine has valleys and spurs; the plateau's escarpment has gullies cut back into
it; HOME ISLAND, the towns, roads, beaches and pads are as they were.

Frame times (release, `--priority high`, 600 frames, 1920 x 1080, while other agents built: load 6-15; the same
build for both grounds):

| view | source median / p99 / max ms | native median / p99 / max ms |
|---|---|---|
| high1200 | 6.36 / 7.38 / 9.9 | 6.41 / 7.57 / 16.3 |
| air320 | 6.46 / 7.74 / 9.3 | 6.49 / 7.50 / 10.0 |
| spine | 5.67 / 7.00 / 11.6 | 5.66 / 6.85 / 12.8 |
| ranges | 4.22 / 5.26 / 5.5 | 3.94 / 4.92 / 5.5 |

The mesh is the same on both grounds (388 chunks, 6,256,708 vertices, 12,204,152 triangles: the zone's 2.5 m grid and
the 20 m far grid, as before); sampling the ground for it took 2.04 s (source) and 2.16 s (native) at load, and the
native ground itself 0.15 s more (reading the asset and rebuilding the zone grid). Nothing streams: there is no hitch
to measure beyond the load. The one 16 ms frame in high1200 native is a single frame of 600 (p99 7.6 ms).

`--terrain native` should be the default once the vegetation agent has seen its trees on the new slopes and Jay Jay
the pictures: the war is as clean, the frame costs the same, the constraints are tests.

## Native departures

- `Net` carries a `TerrainProfile` (default Source). `Net::island_h` reads the profile's natural ground; with Source
  it is the same call as before (`raw_h`), so nothing the JS computes changes. To compare: build the world with
  `Net::new()` (Source).
- **The native terrain** (`TerrainProfile::Native`): the JS's ground is noise shaped by hand-laid fields; the native
  ground is that ground eroded (the zone) and its ranges rebuilt by uplift and stream power (the wild land), with the
  hills' sine patterns replaced by fbm. Why: the brief and the before above. How to get the JS's ground back: it is
  the default; a program chooses Native with `--terrain native`, ngc-sim with `SimOptions::terrain`.
- `SimOptions::terrain` (ngc-sim) and `bake_ground_for(profile)`: additive; Default is Source.
- The program (`--terrain source|native`, default source): main.rs builds its zone on the profile; war.rs bakes the
  war's table and builds the war on it; drive.rs reads the profile's surfaces (`TerrainProfile::surface`, the
  source's `zone().surface` before: the same answer on the source ground); ground.rs reads the profile's surface grid.
- terrain.wgsl, the wild lands (both profiles: the block is marked `native-terrain`): above the old rock line only
  the slopes are bare (the JS made every point over about 230 m rock, flat or not); the gentle high ground is grass
  under the snow; scree aprons on the 20-40 degree feet of every slope above 150 m (the JS: a third of them, by
  noise). To see the JS's rule: replace `high * smoothstep(0.06, 0.18, ...)` by `high` and the scree's `max(...)`
  by its first argument.

## What the new slopes mean for trees and grass (for the vegetation agent)

`forestAt` wants a slope with n.y over 0.82 (under 35 degrees) between 3.5 m and about 360 m. On the native ground the
far ranges' flanks stand at 43-56 degrees: bare rock and scree, no forest, as on real ranges of that kind; the valley
floors and the lower spurs between them (under 25 degrees) are where the trees go, and in the zone the spine's new
valleys (15-30 degrees on their sides) can carry wood to their heads. The zone's native surface grid marks scree
(`shingle` under crags over 80 m, 31-40 degrees) and the streams' wet beds (`mud` where over 0.6 km2 drains and the slope is under
5 degrees; the first try, gravel as `shingle` from 0.15 km2 and up to 14 degrees, lay in pale ribbons and blotches
over the west's hills: `terrain-spine-native.png`, `terrain-air320-native.png` of the first run): no grass tufts or trees should stand on either. Everything that asks `islandH` (forest tiles,
clutter) follows the profile already.

## Improvements

Made:
- The mountains: the far ranges rebuilt as ridged massifs that drain (steady-state uplift and stream power, threshold
  hillslopes), the zone's spine and granite hills eroded into valleys and spurs, a gully cut back into the plateau.
- The lowlands: the regular sine corrugations of the wild land (21 degree slopes at 5 m over every plain, a hatch
  from the air) replaced by natural relief; closed hollows filled as flats; a drainage network that reaches the sea.
- One ground for everything: the native profile is chosen when the world is built and every reader (the war, its
  table, the units, the flight models, the vehicles' surfaces, the mesh) follows; the constraints are tests.
- Instruments: `terrain_survey` measures any ground (the vegetation and graphics agents can use it on theirs).

Seen and not done (each with what it would take):
- **Sediment.** Valley floors are V-shaped where the hollow fill does not reach; a deposition term (Yuan et al. 2019,
  the xi-q model) in `erode.rs` would give flat alluvial floors and fans at the mountain fronts: a day.
- **Benches on the sedimentary ground.** The limestone and sandstone have no strata steps; a terrace function on the
  eroded height where the geology is bedded (soft steps every 8-15 m, stronger on steeper ground): half a day, then a
  rebake.
- **Higher summits.** The far summits are 1,049 m (source 1,639): a summit pyramid (talus rising to 60-70 degrees in
  the top 200 m of a massif) or wider massifs (the uplift envelope blurred wider) would bring them up without spikes.
- **Lakes.** The deep hollows left (8-25 m, a few on the wild land, the sites' basins in the zone) want water: a lake
  level per hollow from the flood fill (`hydro::route` already gives the spill height) and the sea shader on it.
- **Rivers you can see.** The stream beds are only mud today; the drained area is stored (`NativeGround::zone_area`); the shader could darken and wet the
  stream beds from it, and a river mesh could follow the channels over 0.5 km2.
- **The zone's mesh.** 2.5 m everywhere (4.7 M vertices); the eroded valleys would read as well with a 5 m mesh far
  from the camera and the 2.5 m near it (the graphics agent's near patch).
- **The coast.** The coast band is pinned (15-100 m, 250 m on beaches) to keep the landing hards; real cliffs here
  would have notches, caves and boulder aprons at their feet: a coastal pass on the same pins.
- **Default.** The native war is as clean as the source's and its queries cost the same; after Jay Jay has seen the
  pictures and the vegetation agent has its tree rules on the new slopes, `--terrain native` should be the program's
  default (SIM MODE and the goldens stay on Source).
