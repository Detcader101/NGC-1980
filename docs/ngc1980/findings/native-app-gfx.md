# The renderer's next tier (ngc/native-appgfx)

Brief: `docs/ngc1980/native-briefs/app-gfx.md`. Program: `native/app/ngc-app`. Evidence:
`docs/ngc1980/evidence/native-app-gfx/`.

### State (rewritten at every commit)
- 2026-11-17, a successor took over (the first agent was stopped 2026-11-14). Merged ngc/native 42a44a41 (9f572fac:
  main.rs conflicts only, both sides kept). The rays' ground (rt.rs `ground_for_rays`) reads `SimZone::exact`,
  which follows the zone's `Net` profile (`--terrain`): checked in ngc-war zone.rs / ngc-world net.rs.
- Committed and seen running before: `--rt shadows,ao,reflections,show`, `--relief` (default 1), `--blur`
  `--sharpen` `--lens`, the noise tile's anisotropy. `--gputime` first run m1-pool-off: works (per-pass GPU ms).
- Written 2fb7eeca, not yet run: `--relief-ground` (relief.rs; terrain.wgsl: `ground_splat_d`, `RtOut.h`,
  `GroundOut.h`, `relief_depth_g`, the `NGC_RELIEF_PATCH` vertex stage; ground.rs `GroundPoint`/`near_point`
  block) and `--dof` (look.rs `sight_focus`; foot.rs one getter `FootGame::aim`).
- Stopped before running (the run was ended 2026-11-17 09:12): the b2 queue (scratchpad appgfx/b2.txt, frozen build
  exe-m2 = 2fb7eeca) never started; only m1-pool-off (rt off, 6.19 ms avg, 9f572fac) finished; m1-pool-on was running.
- Next: run b2 (ADS --dof 0/1, grass --relief-ground 0/1 first: the first compile of the patch's vertex stage), read
  the logs for wgsl/naga errors; then read the logs for wgsl/naga errors; the cost table (section 3), defaults, evidence pairs, Improvements.

## The plan for ray tracing (settled 2026-11-14 18:10 UTC, before any code)

**The API.** wgpu 29's ray queries (`Features::EXPERIMENTAL_RAY_QUERY`, Vulkan only: `wgpu-types-29.0.4/src/
features.rs`). Nothing has to be asked for in the program: bevy_render 0.19.1 asks the device for **every feature
the adapter has** (`renderer/mod.rs`, `WgpuSettingsPriority::Functionality` is the default: `features =
adapter.features()`, and `experimental_features: ExperimentalFeatures::enabled()`). So the program checks
`RenderDevice::features()` at start and switches the rays off with one line in the log when the feature is not there
(any non-Vulkan backend, any GPU without ray queries). In the shader: `enable wgpu_ray_query;`, `acceleration_structure`,
`ray_query`, `rayQueryInitialize(&q, tlas, RayDesc(flags, cull_mask, tmin, tmax, origin, dir))`, `rayQueryProceed`,
`rayQueryGetCommittedIntersection(&q).kind != RAY_QUERY_INTERSECTION_NONE` (naga-29.0.4 `front/wgsl/lower/mod.rs`,
`front/type_gen.rs`, `parse/conv.rs`; naga_oil 0.22 passes `enable` directives through: `compose/preprocess.rs`).

**Our own scene, not the engine's.** The engine's ray-traced lighting (bevy_solari) is not among the vendored 0.19.1
crates (no `bevy_solari-0.19.1` in the registry; the `bevy_solari` feature would need a download) and its path-traced
lighting is not wanted. `src/rt.rs` holds its own acceleration structures:
- **One BLAS per mesh asset**, built once from the engine's own vertex and index buffers (no copy of the geometry):
  the mesh allocator is given `BufferUsages::BLAS_INPUT` on its slabs (`MeshAllocatorSettings::extra_buffer_usages`,
  `bevy_render-0.19.1/src/mesh/allocator.rs`) only when the device has ray queries; a BLAS reads a mesh's vertices
  in place with the mesh's own stride (the position is the first attribute at offset 0: `bevy_mesh` lays the
  attributes out by id, `Mesh::ATTRIBUTE_POSITION` is id 0) and its slice of the index slab.
- **One TLAS rebuilt every frame** from the entities drawn with the units' material (`ModelMaterial`: vehicles,
  aircraft, ships, the carrier, the built world, the flight line, the cockpits, the posed Marine's parts):
  opaque materials only, visible ones only (`InheritedVisibility`, not the frustum's: what is behind the camera still
  casts into the view; the LODs switch by visibility, so the shown one is the one in the scene), within 600 m of the
  eye by their bounds. Moving things are simply instances with this frame's transform.
- **Left out, and why:** the ground (it is the receiver; its own shadow on itself is the cascades'), grass, clutter
  and trees (alpha-tested cards: the cascades keep them; an opaque stand-in for a crown is a later item), the deck
  crew (posed in the vertex shader: the BLAS would hold their rest pose), glass and every blended surface, the sea,
  smoke and the effects.

**The first effect: the sun's shadow by rays, near the eye** (`--rt shadows`, `NGC_RT=shadows`).
- A compute pass after the depth/normal prepass and before the main pass (the slot the engine's own occlusion uses:
  `Core3d`, `.after(Core3dSystems::Prepass).before(Core3dSystems::MainPass)`, `bevy_pbr-0.19.1/src/ssao/mod.rs`):
  one ray a pixel from the prepass's surface towards the sun, jittered inside the sun's disc (0.53 degrees) for a
  true penumbra, any hit ends it, at most 120 m long; the temporal anti-aliasing integrates the jitter.
- Applied where the shadow maps are weakest: within 150 m of the eye, fading to the cascades from 110 m. The
  sun's visibility there is `min(cascade, ray)`: a shadow the rays find and the cascade misses (contact under a skid,
  a wheel or a boot; a rotor blade, an antenna, a rifle's barrel; the cascade's peter-panning) appears; a shadow
  only the cascade has (a tree, the ground's own relief, anything left out of the ray scene) stays.
- How it reaches the light: the engine computes the sun's shadow inside `apply_pbr_lighting`, which cannot be
  overridden (naga_oil only overrides `virtual` functions and bevy_pbr declares none; `override_any` is off). So the
  materials that receive it (the units' and the built world's `unit.wgsl`, the ground's `terrain.wgsl`, each in a
  marked block) read the rays' result, clear the mesh's shadow-receiver flag for that pixel (the engine then skips
  its own cascade lookup), fetch the cascade themselves, and take `(1 - visibility)` of the sun's own term off the
  result (`lighting::directional_light` with the same inputs `apply_pbr_lighting` builds:
  `bevy_pbr-0.19.1/src/render/pbr_functions.wgsl`). The result reaches the materials as an ordinary texture of the
  material (the bindless units' index table grows by two entries), sampled by `textureLoad` at the pixel.
- **Expected cost:** 0.2 to 0.4 ms of rays at 1920 x 1080 on the RTX 5080, under 0.1 ms to rebuild the TLAS, about
  0.1 ms in the materials. If a view then misses 6.67 ms: half-resolution rays with a depth-aware upsample.

**Then, in order, each behind its own switch:** ray-traced occlusion at short range (`--rt ao`: written into the
engine's own occlusion texture after its pass, so every material gets it; the cockpits are the test); reflections
(`--rt reflections`: the sea at grazing angles and window and canopy glass, screen space first); `--rt off` the
picture as before.

## 1. Texture filtering: what is left after the anisotropy (read 2026-11-14)

The orchestrator raises the samplers' anisotropy to 16 today (matlib.rs, flora.rs, canvas.rs, model.rs); not redone
here. What else was checked, texture by texture:
- **Mip chains: every texture the program makes has one.** The built world's and the ground's photographed sets
  (matlib.rs `mip_chain`, box-filtered as data), the noise tile and every model texture (model.rs `image_of`, sRGB-
  correct box filter), the trees' and bushes' cards (trees.rs, flora.rs: coverage kept per level so a crown does
  not thin out), the cockpits' faces (canvas.rs: every level written when a face is drawn again), the clouds'
  noise (clouds.rs; read at level 0 by design inside the raymarch). The rays' textures are read texel for texel
  (`textureLoad`) and need none.
- **The one texture without anisotropy that matters: the noise tile** (`ngc_geo::detailnoise`, anisotropy 1 as the
  JS's): its dust, grain, streaks and wood grain on every unit and building went to an even grey on a road or a
  wall seen at a grazing angle. Now 16 (look.rs, a native departure).
- **Bias.** The engine's temporal anti-aliasing brings `MipBias(-1.0)` with it (bevy_render-0.19.1 `camera.rs`
  `MipBias::default`; `TemporalAntiAliasing` requires it: bevy_anti_alias-0.19.1 `taa/mod.rs`). It acts only where
  the engine samples a standard material's own textures (`pbr_fragment.wgsl`: the cockpits' faces, model
  textures). The photographed sets in `unit.wgsl` and `terrain.wgsl` are read with `textureSampleGrad` on their own
  derivatives and take no bias: they are a mip softer than the faces under the same anti-aliasing. Left so (a
  negative bias on scans of gravel and grass is shimmer in motion); `--sharpen` below is the cheaper cure.
- **The ground's far tiling** (terrain.wgsl `rt_splat`, the terrain agent's block): the anti-tiling offsets
  stop at 220 m (`NEAR_R`), but the scans' own contrast is faded by `rt_detail` with the pixel's footprint
  before that, so far ground is the layer's mean colour and repeats are not seen (air320 and high1200 pictures).
- **Shimmer on fine patterns in motion:** the procedural lines (panel lines, roof tiles, slate, corrugations) fade
  before they alias (`rk_aa` in unit.wgsl), the sets' highlights are widened by the normal's screen variance
  (`mat_saa`), and the anti-aliasing is temporal. The relief below adds no new pattern beyond 30 m.

## 2. Relief: what tessellation is for, without a tessellation stage

**wgpu has no tessellation stage.** `wgpu-types-29.0.4/src/binding.rs` `ShaderStages` has VERTEX, FRAGMENT, COMPUTE,
TASK, MESH and the ray-tracing stages, and no hull / domain (tessellation control / evaluation) stage: WebGPU left
it out and wgpu follows. (Mesh shaders, `EXPERIMENTAL_MESH_SHADER`, could amplify geometry on the GPU, but the
engine's mesh pipeline does not use them.) What tessellation buys a 2019 frame is depth near the eye; here:

**Parallax occlusion with its own shadow on the built world** (`--relief s`, default 1; `unit.wgsl` block
`relief_march`). Where a building, a road, a pad or a wall wears one of the seven photographed sets (concrete,
concrete floor, plaster, brick, asphalt, dirt, planks) and is within 30 m (fading from 12 m), the set's height (the
alpha of array A, 1 = the top) is taken as a real depth below the face: brick joints 16 mm, dirt 14 mm, boards 7 mm,
concrete and asphalt 6 mm, the concrete floor 4 mm, plaster 3 mm (`relief_depth`). The eye's ray is marched into it
in the face's own frame (6 steps head-on, 24 at a grazing view, then the crossing between the last two), and the
set's colour, slopes, roughness and occlusion are read where it meets the surface; from there six steps towards
the sun say whether the relief itself hides it, and that share comes off the sun alone (`rtsun.wgsl` `rt_begin`,
the same road the rays' shadow takes). Faces looking down are left flat.
- **Silhouettes do not change**, nor does the depth the face writes (the occlusion and the contact shadows see the
  flat face). What breaks a silhouette less: a kerb or a wall's coping is geometry in the world model (world.rs,
  not mine); rock outcrops are the scanned rocks of flora.rs, real meshes.

**The near ground displaced as geometry** (`--relief-ground s`, default 1; `relief.rs`, terrain.wgsl's
`NGC_RELIEF_PATCH` vertex stage). Built 2026-11-17 by the successor, once the terrain agent's height function had
landed (the first agent left it for that reason). How:
- **The surface, copied exactly.** ground.rs keeps its zone grid after meshing and gives one point as its chunks
  carry it (`near_point`: position, normal, colour, the surface weights in the two UV sets; the chunks now build
  their vertices through the same `Grid::point`, one rule for both). relief.rs draws the 11 x 11 zone cells round
  the eye once more, each 2.5 m cell cut 32 x 32 (7.8 cm), every fine point placed on the ground's own triangle
  (ground.rs's split: the diagonal from (1, 0) to (0, 1); the fine diagonals run the same way, so none crosses it)
  with all attributes interpolated barycentrically, which is what the rasteriser does to the plain ground. Undisplaced
  the patch is the plain ground; it follows whatever profile the ground was built on (`--terrain`), because it reads
  the built grid and not a height function.
- **The lift, on the GPU.** The patch's material is the terrain's (same bindings, same `terrain.wgsl`) with a vertex
  stage of its own (`MaterialExtension::vertex_shader` plus a define added in `specialize`:
  bevy_pbr-0.19.1 `extended_material.rs`; the vertex body follows `render/mesh.wgsl`). Each point calls
  `ground_splat_d` (the fragment's own `ground_splat`, its footprint given instead of `dpdx`) and is raised along the
  normal by `RtOut.h`: the scans' heights blended with the very weights the colour takes, times each scan's depth
  (`relief_depth_g`: grasses 1 cm, sand 1.5, soil 2.5, mud and forest floor 3, gravel 4, granite 8, cliff 10). The
  footprint is the larger of a pixel's and the spacing, so a point's height does not change from frame to frame.
  Faded from 4 m to 7 m from the eye, worked out per frame from the eye, so a re-centre (when the eye leaves the
  middle cell by more than one cell) changes nothing on screen.
- **Upwards only.** The main pass compares `GreaterEqual` and writes depth (bevy_pbr-0.19.1 `render/mesh.rs`), so
  the lifted patch wins over the plain ground under it; where the lift is nil the two coincide with the same colour.
  A boot, a wheel, a grass tuft or a stone standing on the simulation's height is inside the relief by at most its
  depth, never above it.
- **What sees it:** the main pass only. The prepass (and so the screen-space occlusion, the contact shadows and
  the rays' mask), the cascades and the rays' scene see the flat ground (`enable_shadows` false, `NotShadowCaster`).
  Hidden more than 30 m above the ground.

## 3. Ray tracing, hybrid (as built)

`--rt shadows,ao,reflections` (`on` = all three, `off` = none, `show` = the rays' own shadow tinted red: a check),
`NGC_RT` the same in the environment; default `off` until the costs below decide it. `src/rt.rs` (the scene and the
pass), `rt_shadow.wgsl` (the compute pass), `rtsun.wgsl` (the materials' side). The report beside a picture has a
`rays:` line: instances, BLAS, triangles, the CPU's cost.

**Engine traps met on the way (each a crash at start, fixed):**
- `MeshAllocator` and every `init_gpu_resource` resource are made at `RenderStartup`, after every plugin's
  `finish` (bevy_render-0.19.1 `lib.rs` `GpuResourceAppExt`): a plugin that wants a BLAS-readable mesh buffer sets
  `MeshAllocatorSettings::extra_buffer_usages` in its `finish`, and its own pipeline resource is
  `init_gpu_resource`, not `init_resource` (the `PipelineCache` is not there yet).
- Bevy's contact shadows are computed inside `apply_pbr_lighting` with the cascade; a material that clears the
  receiver flag to light the sun itself loses them, and with them the shadow at the foot of every grass tuft (none
  of which is in the rays' scene). `rtsun.wgsl` calls the engine's own `calculate_contact_shadow` beside its cascade
  fetch.
- A batch script reading a list with `while read` lost every line after the first: `win-run.sh` (the program)
  reads stdin. (Scratchpad only; noted for any agent who scripts pictures.)

**The scene, measured:** at the motor pool 1,293 instances in the TLAS (447 BLAS, 242,108 triangles: every part
of the vehicles, the built world within reach, the flight line); in the lift-off 1,383 instances, 539 BLAS, 309,706
triangles. The people (skinned: a BLAS would hold the rest pose) are not in it: the Marine's M16A1 is (a rigid part),
and its barrel's shadow on the pad is the rays' (gfx-02: the cascade has the man and only a blur for the rifle).

**The shadow terminator** (seen in the first `show` picture, gfx-03 before the fix): a low-polygon hull shaded with
smoothed normals has faces whose shading still faces the sun while the face itself grazes it or is turned away;
a ray from there meets the hull's neighbouring faces and paints their facets dark on the truck's bonnet and the
tank's side. The pass now works the face's own normal out of the depths round the pixel (the nearer neighbour on
each axis, so an edge does not bend it) and sends no shadow ray where that normal is within 4.6 degrees of
grazing the sun: the cascade and the lighting's own fall-off are left there.

## 4. What else a 2019 AAA frame has, against what `look.rs` already does

`look.rs` before today: GTAO (High) with a temporal filter, contact shadows (0.5 m), shadow edges filtered with the TAA,
a grade, bloom, auto exposure on a curve, the clouds with their shadows and self-shading, the ground's bounce on
units, occlusion baked into the models, and the photographed sets. What Modern Warfare (2019) has beyond that, each
built or not, with what it takes:

| Item | State | Switch / what it would take |
|---|---|---|
| Per-object motion blur (rotor blades, a fast pass, never the instruments) | built from the engine (`MotionBlur`, bevy_post_process-0.19.1 `motion_blur/mod.rs`: it reads the motion vectors the TAA already has; what moves with the eye has none, so a cockpit's instruments stay sharp) | `--blur 0.5` (shutter as a fraction of the frame); default off until seen in motion |
| Sharper image after the TAA | built from the engine (`ContrastAdaptiveSharpening`, bevy_anti_alias-0.19.1) | `--sharpen 0.3`; default off until seen |
| Lens: vignette, a trace of colour fringing | built from the engine (`Vignette`, `ChromaticAberration`, bevy_post_process-0.19.1 `effect_stack`) | `--lens 1`; default off (taste: Jay Jay's) |
| Depth of field when aiming down sights | built (`--dof s`, default 1; look.rs `sight_focus`, foot.rs `FootGame::aim`): the engine's `DepthOfField` (Gaussian) on the camera only while the sights come up, focused at 100 m with the aperture of an eye's 3 mm pupil (N = f / pupil), the pupil shrunk with the viewmodel (footview.rs `SHRINK`) so the rifle blurs as at full size and the world by nothing | see section 5 |
| Screen-space reflections | not built: the engine's SSR draws only with deferred rendering (bevy_pbr-0.19.1 `ssr/mod.rs`: requires `DeferredPrepass`), and this program's materials are forward extensions | rays do the sea (below); a forward SSR of our own in `sea.wgsl` / `unit.wgsl` would read the previous frame's colour |
| Volumetric light (sun shafts through smoke, dust, haze) | not built | the engine's `VolumetricFog` + `FogVolume` + `VolumetricLight` on the sun (bevy_pbr `volumetric_fog/`) is a raymarch through the cascades: a cost to measure first; the effects agent's smoke would need a density it can write into a fog volume |
| Soft shadow penumbrae | built near the eye (the rays sample the sun's disc); not for the cascades | the engine's PCSS (`experimental_pbr_pcss` cargo feature, a `soft_shadow_size` on the sun) |
| Subsurface scattering for skin | not built | the people's material (`lp-person-v2`) is not a shader in the program yet (Sol, crew.rs / person.wgsl); Jimenez's separable SSS as a pass on a skin mask |
| A sharper upscale (DLSS) | not built | the engine's `dlss` feature needs the `dlss_wgpu` crate and NVIDIA's SDK: a download, the orchestrator's call |
| Film grain | not built | not in the engine; a few lines in a post pass |

## Native departures

| What the JS does | What the native build does | Why | The JS's behaviour back |
|---|---|---|---|
| Shadows from cascaded shadow maps only (with RenderKit's contact term); occlusion from the depth buffer; the ocean reflects its environment | `--rt shadows`: the sun's visibility near the eye is `min(cascade, ray)` (the rays from the program's own TLAS); `--rt ao`: short rays' occlusion where deeper than the screen's; `--rt reflections`: the sea mirrors the units, ships and the zone's ground that the rays meet | contact shadows, thin casters and off-screen occluders a rasteriser cannot see; asked for by Jay Jay ("raytracing ... not path tracing, still want high fps") | `--rt off` (the default until the costs are accepted) |
| matlib.js's sets are flat: a normal from the scan's slopes | `--relief 1`: parallax occlusion with the relief's own sun shadow within 30 m | depth at the eye where the GPU layer has no tessellation | `--relief 0` |
| The detail noise tile has no anisotropic filtering | anisotropy 16 | its detail went grey at a grazing view | `NGC_NOISE_ANISO=1` (with `WSLENV`) |
| No motion blur, sharpening or lens effects | `--blur`, `--sharpen`, `--lens` (all off by default) | MW2019's filmic chain | the default |

## Native departures

(none yet)

## Improvements

**Made (this branch):** the sun's shadow by rays near the eye with the sun's penumbra (contact under skids, wheels
and boots; rotor blades, antennas and a rifle's barrel casting); occlusion by short rays where the screen misses it;
the sea mirroring hulls, ships and the zone's ground; parallax occlusion with its own shadow on every photographed
surface of the built world; the noise tile's anisotropy; motion blur, sharpening and lens switches; a check mode
(`--rt show`) and a `rays:` line in every picture's report.

**Seen and not done (what each would take):**
- **The people in the rays' scene.** They are skinned: a BLAS refitted each frame from the skinned positions (a
  compute pass writing posed positions to a buffer the BLAS reads, `AccelerationStructureUpdateMode::PreferUpdate`).
  The deck crew (posed in the vertex shader) the same way, or a capsule per limb as an opaque stand-in.
- **Trees in the rays' scene:** an opaque stand-in per crown (an ellipsoid of triangles, a third of the crown's
  radius in, so that its shadow is the crown's core and the cards' cascade shadow keeps the lace).
- **Glass and canopies reflecting by rays:** a ray query in the fragment shader of the glass needs the TLAS in the
  material's bind group; the engine's `AsBindGroup` has no acceleration-structure binding, so it would be a
  second bind group of our own on a custom material pipeline (a `specialize` that adds a layout).
- **What the reflection meets is lit by a guess** (a hull's side turned to the ray, the part's base colour): with
  `EXPERIMENTAL_RAY_HIT_VERTEX_RETURN` the hit triangle's own normal comes back with the hit (naga
  `getCommittedHitVertexPositions`), and the vertex colours would need a buffer of their own beside the BLAS.
- **The rays at half resolution** with a depth-aware upsample, if a camera is found over budget with them on.
- **The near ground displaced as geometry** (section 2 says what it takes).
- **A floating origin** (already on the sweep): the rays reconstruct positions relative to the eye for this reason.
- **For the effects agent:** smoke and fire are not in the rays' scene; a smoke column would need a volume the
  rays can march (or the cascades' own shadow of it), and fire's light reaching the ground is a local light the
  engine already shadows (point lights with shadow maps), not a ray question.

