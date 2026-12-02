# Findings: ngc/native-nature (trees, scrub, ground clutter, rock outcrops; crate ngc-models-world)

Branch `ngc/native-nature` off `ngc/native` 0e3be6fe. Brief: `docs/ngc1980/native-briefs/common.md` + `models.md` +
`nature.md`. Crate `native/crates/ngc-models-world` (new modules `nature.rs`, `natureplace.rs`, `natureshader.rs`,
`outcrops.rs`; new dependency `ngc-canvas` for the leaf atlas). Exporters `tools/golden/models/nature-*.mjs`, goldens
`native/golden/models/nature-*.json`, tests `native/crates/ngc-models-world/tests/nature*.rs`. Run:
`node tools/golden/all.mjs models/nature-`, then `cd native && cargo test -j 6 -p ngc-models-world -- --nocapture`.

There is no node bench for renderkit/nature.js or outcrops.js (`grep -l nature tools/*.mjs`: none), so there are no
bench assertions to port; the goldens are the whole check.

## Status

| Goal | JS (lines) | Rust | Golden cases | Bit-identical | Status |
|---|---|---|---|---|---|
| 1 | nature.js Builder, prng, PAL, treeGeo / treeGeoLite, tuftGeo, rockGeo (geometry part of the 787 lines) | src/nature.rs | nature-geo.json: data (tiers, CL, constants, the shared uniforms per tier), the forest's 16 sets and the clutter's 4 with and without the fog of war (geometry, triangles, capacity, mesh flags, shadow role, material, depth material) | **40 / 40 meshes hash-equal** (7 attributes each: position, normal, color, aSway, aLeaf, aLUv, aCard), first build | done |
| 1 | nature.js leafAtlas | src/nature.rs `draw_leaf_atlas`, `leaf_atlas_finish` | nature-atlas.json: the tape (13,832 calls) and the texture settings; the pixel pass on seeded bytes | tape 42,320 values, 99.93 % bit-identical, worst 1.0e-15 relative (cos / sin / pow of the spray angles); the pixel pass's bytes hash-equal | done |

## Sizes (goal 1)

Triangles per instance (vertices = 3 x triangles; non-indexed):

| Species | detail | mid | lite (the zone's far set) |
|---|---|---|---|
| fir | 170 | 74 | 38 |
| pine | 118 | 44 | 48 |
| oak (broad) | 118 | 40 | 40 |
| scrub | 50 | 20 | 16 |

Clutter: grass tuft 30, bush 50 (= the scrub's detail mesh, built again from its own generator), rock 20, stone 8.

## Design notes

- The geometry is built in `f64` arrays and rounded once to `f32` (`Float32BufferAttribute`), as the JS does.
- `clump` / `rockGeo` key the corners of the icosahedron / octahedron by `toFixed(3)` strings (`ngc_core::jsutil::to_fixed`)
  so shared corners jitter once; the generator draws in the corners' first-seen order, kept.
- The per-vertex shade functions draw from the same generator as the builder; they take it as an argument
  (`Fn(V3, &mut Prng) -> V3`) and are called in the JS's order (a card's four corners after its flip draw).
- Materials are descriptions: `nature_material(kind, fog, side, gain)` (Lambert, vertex colours, alpha to coverage,
  the program cache key first in `patches`, then the patches by name), `grass_material(fog)`, `depth_material(kind)`
  (a MeshDepthMaterial is not a `MaterialKind`: its own small struct).

## Placement (goal 2)

| Goal | JS | Rust | Golden | Result | Status |
|---|---|---|---|---|---|
| 2 | nature.js viewCone / inCone / coneMoved / coneMark, createForest (add, remove, fell, the refill job, commit, update), createClutter (gen, update, the ring order, the cell cache), main.js `place(cam)` | src/natureplace.rs | nature-place.json.gz: the forest script (6 sources of 40 to 2,500 seeded trees, the zone's with its far set; 15 updates: moved, turned, zoomed, felled, removed, re-added, no cone, no direction, far clip 300, tiers low / med, a jet at 600 m) and the clutter script (13 updates on a TAPED host `sample`: 63,048 calls) | **every set's instance count, visibility, aP and aC hash-equal after every update**; aR: forest records 99.92 % bit-identical (fed in from the JS so the sets compare exactly), clutter 99.991 % bit-identical, the rest within Tol::F32 | done |

- **Why aR is not hash-equal.** A tree's yaw, tilt and seed are `fract(sin(x * 12.9898 + z * 78.233) * 43758.5453)`
  and its descendants; a clutter instance's position, yaw, tilt and seed are `fract(sin(ci * 127.1 + cj * 311.7 + ...)
  * 43758.5453)`. The argument is large (up to ~2e5) and the result is multiplied by 43,758 before `fract`, so a sine
  one unit in the last place off (libm vs V8: **1.3 % of these sines**, measured: 818 of the 63,048 sample positions
  are not bit-identical, all within 1e-13 relative) moves the low bits; `h3 = fract(fract(h1 * 91.7 + .31) * 53.3 +
  .77)` multiplies that by another ~4,900, so a seed can be 1 Float32 ulp off. Positions (aP) and colours (aC) absorb
  it in the Float32 rounding: hash-equal. No placement decision (cell membership, density by seed rank, the
  candidates' surface thresholds) flipped anywhere in the scripts.
- **The forest test feeds the JS's records in** after comparing them (the rule of comparing one step from the JS's
  state): x, y - 0.05, z and scale exactly, the rest at Tol::F32; then the sets (which only copy records, in pick order)
  are compared by hash.
- **The clutter's host callback is taped.** The exporter's `sample` is a stand-in on world.js `islandH` with main.js's
  rule for the wild lands (sand / dune by height, rock by slope or height, dirt and mud patches, grass) and a rock colour
  east of x = 0; every call is recorded with its answer, and the Rust test answers from the tape and checks it is asked
  the same (x, z) in the same order (within Tol::DEFAULT; 98.7 % bit-identical, as above) and the same number of times
  per update.
- **Slicing.** The JS refills the forest under 2 ms a frame and stops generating clutter cells after 4 ms; the
  exporter stops the clock (`performance.now = () => 0`) so each refill finishes in the update that starts it. The
  Rust port counts instead (`Forest::update_sliced(.., Some(trees))`, checked every 256 trees as the JS reads the clock;
  `Clutter::update_limited(.., Some(cells))`); a test checks a sliced refill commits exactly what a whole one does.
- **State kept.** Sources in their Map order (`add` of an existing id keeps its place); a refill job holds the sources
  it started with (`Rc<RefCell<Source>>`: a source removed mid-job is still scanned, a tree felled mid-job is copied as
  felled at the commit); the clutter's cells while in reach (forgotten when more than 4 (2n + 2)^2 + 64 are cached and
  not used this refill), the ring orders per n (`ringCache`: a stable sort by distance, as V8's), the last cell, height
  step and view direction.
- `fell(id, i)` with i past the source: the JS writes past the end of a Float32Array, which does nothing; kept (the
  script tries it).
- A clutter cell's key is `i * 65536 + j` (kept as i64): two cells 65,536 apart in z with i one apart would collide;
  the game's world (±20 km, 8 m cells: ±2,500) never gets there.

### What the program does each frame (nature)

1. At start: `NatureShared::new(tier)`; the 16 tree meshes (`tree_geo(kind, Detail | Mid | Lite)`, the far level is the
   lite mesh) and the 4 clutter meshes (`clutter_geos()`), the leaf atlas (`draw_leaf_atlas` rasterised, then
   `leaf_atlas_finish`); `Forest::new(Forest::game_tris())`, `forest.add("zone", trees, kinds, true)` with main.js's zone
   trees (x, y, z, k per tree; the species from `ngc_world::forest::tree_kind` with `nature_hash(round(x * 10), round(z
   * 10))` and the island's geology), `Clutter::new(Clutter::game_tris())`.
2. Once the war has placed its structures: the zone's scrub (`buildShrubs`, main.js: not ported, see below) as
   `forest.add("zone-scrub", d, [SCRUB; n], false)`; each zone piece's village trees (`ChunkGeo::vtrees` / `vkinds`) as
   `"zone-v<i>"`.
3. As the wild chunks stream: `forest.add(key, forest, kinds)`, `forest.add(key + "s", scrub, [SCRUB; n])`,
   `forest.add(key + "v", vtrees, vkinds)`; `remove` all three when a chunk is dropped. A tank pushing a tree over:
   `fell("zone", i, dx, dz)`.
4. Every frame: `u_wind += dt` while playing, the sun's direction and colour into `u_nat_sun` / `u_nat_sun_col`; the eye
   of the camera that renders (`eye_from_camera`); `forest.update(&shared, &eye)` (a refill only when the eye moved 6 m,
   the far clip 40 m, the view turned CONE_TURN, or a source changed: then all 16 sets are rewritten; use
   `update_sliced` to spread it); `clutter.update(&shared, &eye, &mut sample)` (a refill when the eye crosses an 8 m
   cell, a 4 m height step, or turns). Upload a set's aP / aR / aC only after a refill. Draw each non-empty set as one
   instanced draw (16 + 4 draws at most); the far sets only when `forest.stats.far_on`.
5. XR: the low tier while a session runs (`shared.set_tier("low")`, `clutter.reset()`, `forest.mark_dirty()`, and back).

## Rock outcrops (goal 3)

| Goal | JS (lines) | Rust | Golden | Result | Status |
|---|---|---|---|---|---|
| 3 | outcrops.js (183): OUTCROP_TIERS, hash3, vnoise, rockGeometry, mergeVerts, rockMaterial / depthMat as descriptions, createOutcrops (gen, update, push, setTier, reset) | src/outcrops.rs | nature-outcrops.json.gz: tiers; the 8 meshes with and without the fog of war; a placement script of 11 updates (moved across cells, the same and the next 8 m height step, 600 m up, tiers low / high, reset) on a TAPED host `sample` (22,383 calls: main.js's OUTCROPS rule for the wild lands on islandH and terrainmat.js rkN2js) | **16 / 16 meshes hash-equal** (welded index, position, normal; the noise is `sin`-hashed and still matched); placement: every set's count and visibility equal, aP / aR 9,056 values **100 % bit-identical**, aC hash-equal; 98.7 % of the sample positions bit-identical (the cell hash's sine), the rest within 1e-13 | done |

- Sizes: a shape is 320 triangles / 162 vertices near (IcosahedronGeometry detail 3: three subdivides linearly,
  20 (n + 1)^2 faces), 80 / 42 far. The meshes' `castShadow` / `receiveShadow` stay three's false; RenderKit light
  reads `userData.rkShadow` (near 'both', far 'receive').
- `(reach + CELL) ** 2` is written `x * x` (fdlibm's pow, which V8 uses, returns x * x for an exponent of 2).
- The JS's 5 ms generation budget is a cell count here (`Outcrops::update_limited`), as for the clutter.
- Counts in the script (med tier, 320 m ring, 16 m cells): ~1,400-1,600 cells cached, 93-100 rocks drawn far, 3-7 near,
  8,400-10,240 triangles; the high tier (460 m): ~2,800 cells, 154-174 rocks, 13,000-17,000 triangles. Cheap.

### What the program does each frame (outcrops)

At start `Outcrops::new(tier)` and the 8 meshes (`outcrop_geos()`). Every frame: `oc.update(eye, ground_y_under_eye,
&mut sample)` with main.js's sample (`OUTCROPS.sample`: terrainH, the 2 m slope and normal, in the zone `NAT.open(x, z,
2)` and the zone surface, outside the clearings; rkN2js for layer and tint: these are the host's, not ported here). A
refill only when the eye crosses a 16 m cell or an 8 m height step (or after `set_tier` / `reset`); upload the 8 sets'
aP / aR / aC then. XR: `set_tier("low")` while a session runs.

## The shaders (goal 4): a transcription checked against itself

| Goal | GLSL | Rust | Golden | Result | Status |
|---|---|---|---|---|---|
| 4 | nature.js VERT_HEAD natRot, patchVertex (begin_vertex: scale, the clutter's shrink, rotate, translate, the wind; beginnormal; color_vertex), the grass's color_vertex, LOD_GLSL natDoor + the door rules, the card patch, leaf mottling, light through the leaves; outcrops.js ocRot / begin_vertex, the door with the ring edge, the triplanar scale / weights / colour, ocBump and the bumped normal; NATURE_TERRAIN_GLSL (text) | src/natureshader.rs (+ src/nature_terrain.glsl) | nature-shader.json: 200 seeded inputs per function, evaluated by a JS transcription of the GLSL written by hand in the exporter | 9,560 values, 98.4 % bit-identical, worst 2.0e-14 relative (pow / sin / cos: libm vs V8); every door decision equal; NATURE_TERRAIN_GLSL byte-identical | done (**not a GPU check**) |

- What this proves: the Rust functions say what the GLSL says, as read twice. Not what a GPU computes: the GLSL runs
  in `f32`, `pow` is `exp2(y * log2(x))` there, and `fwidth` is the GPU's (`card_alpha` takes it as an argument). GLSL
  built-ins are written as the spec defines them (`mix(x, y, a) = x * (1 - a) + y * a`, column-major `mat3`).
- `NATURE_TERRAIN_GLSL` (the terrain's near detail: patches, the shore, grass grain, pebbles, strata, ripples, snow, the
  swash lace) is carried verbatim (`natureshader::NATURE_TERRAIN_GLSL`, `include_str!` of `src/nature_terrain.glsl`,
  SHA-256 equal to the JS string): it is the terrain shader's, needs RenderKit world's `rkN2` / `rkH2`, and is the
  ground renderer port's to translate. Its uniforms: `uNatK` = tier.micro (0 at low: off), `uNatR` = tier.microR (0 /
  110 / 170 m), set by main.js `applyTier`.

### Every uniform, attribute and where it comes from

| Name | Where | Value / source |
|---|---|---|
| `aP` (vec4) | nature, outcrops | per instance: x, y, z, scale (natureplace / outcrops sets) |
| `aR` (vec4) | nature, outcrops | per instance: yaw, tilt x, tilt z, seed |
| `aC` (vec3 nature, vec4 outcrops) | | colour (linear); outcrops: tint and the terrain layer (6 / 7) |
| `position`, `normal`, `color`, `aSway`, `aLeaf`, `aLUv`, `aCard` | nature meshes | nature.rs Builder |
| `position`, `normal` + index | outcrop meshes | outcrops.rs |
| `uWind` | nature | game seconds, `+= dt` while playing (stops in the pause menu) |
| `uClutR` | nature | tier.clutterR (38 / 70 / 105) |
| `uNatLod` | nature | (detailR - band, detailR + band, 410, 630): low (60, 120, 410, 630), med (125, 215, ...), high (200, 320, ...) |
| `uNatSun` | nature | the sun light's position, normalised, every frame (default (0.5, 1, 0.3) normalised) |
| `uNatSunCol` | nature | the sun light's colour, every frame (default (1, 0.94, 0.82)) |
| `uLeafTex` | nature (+ depth) | the leaf atlas, `RenderKit/nature-leaves` |
| `uNatGain` | nature, per material | 1.4 trees and bushes, 1.5 rocks / stones, 1.9 grass; 1 in the depth materials |
| `uFogT`, `uFogB`, `uTime` | nature, outcrops with the fog of war | fog.js (the zone's fog texture and its bounds), the terrain's clock |
| `uTA`, `uTN`, `uTerK[14]` | outcrops | renderkit/terrainmat.js: the layer texture arrays (albedo + alpha, normal + ao) and per-layer colour factors |
| `uOcLod` | outcrops | (tier.lod, 15, tier.R, 0) |
| `uNatK`, `uNatR` | the terrain shader (NATURE_TERRAIN_GLSL) | tier.micro, tier.microR |

### Textures and shader names left for the program

- Texture `RenderKit/nature-leaves` (768 x 256 RGBA8, no colour space, mipmapped trilinear, linear magnification,
  anisotropy 4): rasterise `draw_leaf_atlas`'s tape (ngc-raster), then `leaf_atlas_finish` over the pixels.
- The terrain's rock layer arrays `uTA` / `uTN` and `uTerK` (terrainmat.js: the ground's port).
- `rtGrassMean` (terrainmat.js `RT_GRASS_GLSL`: the grass colour the tufts take at their root): the terrain port's.
- fog.js `FOG_GLSL` / `fogOfWar` (the zone's fog of war): the fog port's.
- Shader patches by name (`Material::patches`): `rknature-<kind>[F]<side>` / `rknature-grass[F]` /
  `rkoutcrop-<n|f>[F]` (program keys), `natureVertex:<kind>`, `natureColor`, `grassColor`, `natureDoor:<kind>`,
  `natureCards`, `natureLeaf`, `bothFacesLit`, `fogOfWar`, `outcropVertex`, `outcropDoor:<near|far>`,
  `outcropTriplanar`, `outcropNormal`; depth materials `rknature-depth-<kind>`, `rkoutcrop-depth` (in `extra` as `depth`).
  Their formulas are `natureshader.rs`.

## Instances at the high tier

- **The zone's trees** (main.js, `ZONE_TREES` = round(3200 * 3 * (2560 / 1280)^2 / 4) = **9,600**: the cap is reached).
  Species by `tree_kind` on the island's geology, estimated with world.js islandH, clearedAt and the zone-tree rule
  (the pads, bases, landing hards and structures left out: a few per cent): **fir 0, pine 4,203, oak 5,397, scrub 0**
  (the zone is low ground: firs grow above ~300 m and on the cold geologies). **The zone's scrub**: **6,000** (the
  `buildShrubs` cap). The wild chunks add their own as they stream (ngc_world `forest_tile` / `scrub_tile`, 400 m
  chunks).
- **What is drawn** depends on the eye. In the forest script (synthetic sources, 4,540 trees round a 2.2 km square,
  high tier): 75-265 detail, 180-900 mid, 0-2,400 far instances; 47,000-160,000 triangles.
- **Clutter per 8 m cell** (the stand-in host on islandH, mostly grass): ~30 instances a cell at the high tier (tufts
  ~26, stones ~3.4, bushes ~0.4, rocks ~0.25); the high-tier ring is ~620 cells: ~19,000 instances and ~530,000
  triangles all round, ~9,000 instances and ~240,000 triangles in a 1.2 tan view cone. The tufts are ~85 % of it.
- **Outcrops**: ~2,800 cells cached at the high tier (460 m, 16 m cells); 150-175 rocks far, 3-11 near; 13,000-17,500
  triangles (med: 93-100 rocks, ~9,000 triangles).
- Per species and LOD, triangles per instance: the table under "Sizes" above (vertices = 3 x triangles).

## JS defects carried

None changed a result. Oddities kept as they are (not defects, listed for the next reader):

1. `NATURE_TIERS`: only `low` has `liteMid` (false); med and high leave it out. No tier ever fills the `lite` sets: they
   are emptied at every commit and drawn empty (4 meshes, 4 empty draws in the JS). Kept (the sets exist, empty).
2. `createForest`: `farDirty` is set and cleared but never read.
3. `Builder.tier(..., under)`: every call passes `under = false`; the under-skirt branch is never built.
4. `createClutter`'s comment says "26 candidates a cell", the loop has 34. The code is ported.
5. `createClutter.update` from high up (reach 0, n = 1): the cache limit is 4 * 4^2 + 64 = 128 cells, so climbing
   above the ring forgets every cell and descending again regenerates the whole ring (~21,000 sample calls at the
   high tier). Kept; a candidate for later (a cost spike, not a look).
6. `fell(id, i)` with i past the source writes past a Float32Array's end (ignored by JS); kept.

## Not ported, and why

- main.js's host callbacks: the clutter's `sample` (renderH on the near grid's triangles, zoneSurf, `openGround`:
  roads, pads, bases, structures, world/solid.js footprints) and the outcrops' `sample` (`NAT.open`, zoneSurf,
  rkN2js tints and layers), the zone trees and `buildShrubs`: they are main.js's (the program's) and need the zone
  surface, the war's structures and terrainmat.js; the ports take `sample` as a callback and were tested on a tape.
- `natureTierName`'s `location` / `localStorage` (a browser's): `nature_tier_name(query, saved)` takes them.
- The time budgets (2 ms forest refill, 4 / 5 ms cell generation): counts instead (see Placement).
- The GPU side itself: no shader is compiled here (engine-free); `natureshader.rs` is the specification.

## Not verified

- Pixels: the leaf atlas is compared as calls, not rasterised against Chrome (ngc-raster / canvas-ab.mjs: the
  orchestrator's).
- The shaders against a GPU (see goal 4).
- The instance counts of the real zone are an estimate (above); the placement goldens use synthetic sources and a
  stand-in host, which exercise the same code.

## Requests (orchestrator)

- `ngc-models-world` now depends on `ngc-canvas` (a workspace dependency already; `Cargo.lock` updated) for the leaf
  atlas's drawing.
- No ngc-core method was missing; no lint switched off. A V8-exact `jsmath::sin` (glibc's routine as V8 bundles it)
  would make the trees' and the clutter's aR hash-equal too (1.3 % of these large-argument sines differ by an ulp).
- The program: draw the sets as instanced meshes with the custom per-instance transform (`natureshader.rs`), 16 + 4 +
  8 draws at most; rasterise the leaf atlas once at start.

## For the next agent on this domain

1. Wire it into the program (main.js lines 950-1073 are the host): the zone's trees and scrub as forest sources, the
   chunks' trees as they stream (`ChunkGeo::forest` / `kinds` / `scrub` / `vtrees` / `vkinds` are already ported), the
   clutter's and the outcrops' `sample` on the native terrain (the zone surface, `openGround`'s keep-outs).
2. The shaders in WGSL from `natureshader.rs`, then a side-by-side against the JS in Chrome at the HQ (the brief's
   screenshot check).
