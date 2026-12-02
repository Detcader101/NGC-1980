# NGC-1980: the Modern Warfare (2019) look, step by step

Jay Jay, 2026-11-06: "research any open source projects that can help you make model meshes and characters for the
purpose of having high quality graphics. I want the game to look realistic like Call of Duty Modern Warfare 2019.
Research images and videos of mw2019 and compare ... and try to step by step remake the graphics of that game".

**Jay Jay, 2026-11-23 22:53 UTC:** "I want higher tier graphics and higher tier shaders, something that could compare to a
screenshot of call of duty mw2019 or mirrors edge catalyst." (And at 22:49: "also develop LOD and gpu shaders, apply as
you see fit".) **Mirror's Edge Catalyst is a second named reference; the test of the look is a side-by-side with a
still of either game.** The jobs on it: `native-briefs/tier1.md` (the frame as a whole: bounce light, reflections,
light with body, shadows, the lens and the film), `shader1.md` (surfaces), `lod1.md` (levels of detail).

This document is the board for that work. It sits on top of LOOK-PLAN.md (Arma Reforger / DCS direction, blueprints
first) and BIBLE.md section 3. Owners and order are at the end. Reference screenshots were viewed from the public
Activision press releases (links below); they are NOT stored in the repo (copyright). Our own comparison shots go in
`docs/ngc1980/evidence/mw2019-look/`.

## 1. What MW2019 actually does (from Activision's own publications and interviews)

Sources: Activision Research publications (research.activision.com/publications), the Activision blog "Initial Intel"
engine interview with Michal Drobot (2019-06), Game Informer 2019-08-26, dsogaming / GamesBeat photogrammetry pieces.

| Pillar | What they do | Published reference (open PDF/PPTX) |
|---|---|---|
| Materials | Photogrammetry (200-camera rig, 2 TB of desert scans), laser-measured reflectance, multilayer physically based materials (powder, ceramic, oil film on guns), measured real-world material values | Drobot, "Practical Multilayered Materials in CoD: Infinite Warfare" (2017); Chan, "Material Advances in CoD: WWII" (2018), "Real-World Measurements for CoD: Advanced Warfare" (2018) |
| Lighting | Every light is a volumetric light (artist-set air density: dust, humidity, fog); spectral rendering (IR for NVG); precomputed GI in spherical harmonics with fast updates for flickering lights and doors; ray-traced shadows for local lights on PC | Sloan & Silvennoinen, "Precomputed Lighting Advances in CoD: Modern Warfare" (SIGGRAPH 2020); Silvennoinen, "Large-Scale GI in CoD" (2021); Olejnik & Kozlowski, "Raytraced Shadows in CoD: MW" (2020) |
| Image | Temporal AA that doubles as dynamic-resolution upsampling (Filmic SMAA lineage), GTAO ambient occlusion, separable subsurface scattering for skin, software variable-rate shading | Jimenez, "Dynamic Temporal Antialiasing and Upsampling in CoD" (2020), "Filmic SMAA" (2016), "Practical Real-Time Strategies for Accurate Indirect Occlusion" (GTAO, 2016/2020), "Separable Subsurface Scattering" (TR-19-02); Drobot, "Software-based VRS" (2020) |
| Geometry | 16-24 M triangles per frame on console (5x the previous engine); subdivision surfaces and on-the-fly mesh adaptation for characters; LOD slider by distance | Raymond, "Lima Oscar Delta! Scaling Content in CoD: MW" (2020) |
| Characters | Performance capture incl. wrinkles and skin tautness ("performance capture 2.0"), expanded skin texture data ("LMB caching"), scanned heads | Game Informer interview; 80.lv "behind the scenes ... character heads" |

## 2. What the screenshots show, and where we stand (gap table)

Viewed: the six campaign reveal stills (Activision via charlieintel.com, 2019-05: MW_Reveal_01..06.png) and the two
E3 multiplayer stills (gematsu.com, 2019-06). Our side: the evidence shots of 2026-11-02/06 (look-polish BEFORE tour
`tools/runs/2026-11-06_07-32-20-lookterrain-all-high`, infantry-fidelity faces/lookpeople, the Huey cabin, Tomcat RIO).

| What reads "real" in MW2019 | How they get it | Where NGC-1980 is today | Gap |
|---|---|---|---|
| Light has body: god rays, haze, bloom haloes round the sun and headlights, smoke lit from behind, dust in the air | volumetric lights everywhere, HDR exposure, bloom, lens bokeh | atmosphere + cloud shadows + a lit smoke pass; no light shafts, no local volumetrics, fixed exposure | **large** |
| Deep soft shadows with contact darkening in every crease (under pouches, in brick joints, under rubble) | GTAO + precomputed GI + soft shadow maps | 2-cascade CSM, depth AO (SSAO class), a contact band at wall feet | medium |
| Every surface has micro-structure: weave, pits, scuffs, dust, oil, rust, decals; wet asphalt reflects lights | scanned 4K PBR sets, multilayer materials, detail maps, decals, wetness | flat vertex colours + a procedural detail library; no normal/roughness maps, no decals, no wetness | **large** |
| Clean edges, no shimmer, thin cables and antennas hold still | TAA + upsampling | 4x MSAA on the scene target; TAA/FXAA being added (ngc/look-polish) | in progress |
| Buildings: brick courses, mortar, broken edges with individual bricks, window frames and bars, cables, pipes, rubble piles, debris on the floor | high-density authored geometry + photogrammetry | boxes with painted windows; one rubble sprite; no cables | **large** |
| Soldiers: tailored cloth with seams and folds, plate carrier with real pouches and dangling straps, helmet with cover, rails, NVG mount and counterweight, gloves with fingers, beard stubble, wet eyes, cheek weld on the rifle | scanned heads, cloth simulation, 4K skin, SSS, layered gear meshes | smooth SDF bodies in a camo "body suit", slab webbing, mitt hands, helmets sitting high; faces good at 1 m in the studio but staring | **large** (Sol, in progress) |
| Weapons: rails, optics, flash hider, anodised and oiled metal, edge wear, 5.56 stencils | high-poly + normal maps + multilayer materials | extruded M16A1 with flat paint | medium |
| Fire and sparks that light their surroundings, embers, debris chunks flying, dust kicked up | lit particles, local lights per effect | GPU puffs lit by the sun only | medium |
| Film look: warm/cool grade, grain, vignette, slight chromatic aberration, bokeh on bright points | filmic post chain | filmic grade + bloom; no grain, DoF, lens effects, grading LUT | small |

## 3. Open-source tools that can get us there (licence, what for, how it fits a self-authored browser game)

Asset policy (Jay Jay, 2026-11-06): **third-party assets are allowed** (models, textures, HDRIs, base meshes) whenever
the licence allows redistribution in this public repo (CC0, CC BY, MIT ...); record source and licence in SOURCES.md and
docs/ngc1980/CREDITS.md. Other games' files stay off limits. Nothing below needs a licence fee.

| Need | Tool | Licence | How we use it |
|---|---|---|---|
| Human base bodies, proportions, rig | **MPFB 2** (MakeHuman Plugin for Blender, makehumancommunity/mpfb2; Blender >= 4.2) | add-on GPLv3, bundled assets **CC0** (exported meshes free to ship) | generate ANSUR-matched bodies and a Rigify rig as the shipped base mesh under our uniforms (and the topology reference for the LODs); our SDF heads can stay (they are measured) or be sculpted on the MPFB head |
| Ready-made models (gear, props, vehicles, weapons, vegetation) | **Sketchfab** (filter CC0 / CC BY), **Poly Haven models**, **OpenGameArt**, **Quaternius**, Blender add-on outputs | per asset: CC0 / CC BY (attribution) / MIT | a licence-clean M1 helmet, ALICE pack, M16A1, 1980 car or prop is fine to adopt: fit it to the blueprint like our own (IoU), re-LOD it to PERF-BUDGETS, retexture to our palette, credit it in CREDITS.md |
| Sculpt, cloth folds, retopo, bake | **Blender** 4.x | GPL (tool) | cloth simulation of the OG-107 utilities, M1955 vest and webbing over the body, then bake folds to normal maps and decimate to the LOD budgets; bake AO / curvature / wear masks |
| Procedural PBR materials | **Material Maker** (RodZilla; Godot-based) | MIT | author tileable albedo / normal / roughness / AO sets (sateen weave, ERDL print, parkerised steel, olive drab paint with chips, brick, plaster, asphalt, deck non-skid) as node graphs we keep in the repo and export at 1-4K |
| Hand-painted PBR on our meshes | **ArmorPaint** | zlib (source free; binaries paid or self-built) | stencils, wear on edges, decals on units |
| Scanned-looking surfaces, HDRIs | **ambientCG** (2000+ materials), **Poly Haven** (textures + HDRIs) | **CC0** | ground, rock, plaster, metal, fabric detail layers; HDRI for IBL validation of our sky (not shipped as the sky) |
| Photogrammetry of our own objects | **Meshroom** (AliceVision) | MPL2 | optional: scan real gear/props Jay Jay owns (a helmet, a canteen) into our own meshes |
| Trees and plants | **Blender Sapling** add-on (Weber-Penn), **Arbaro**, **ngPlant** | GPL | generate species we export as our own glTF + baked impostors; replaces the cone trees at mid distance |
| Animation data | CMU Graphics Lab mocap (free, verify terms), MoCap Online free pack (commercial OK per vendor) | mixed | reference for walk / run / kneel timing; our animation stays procedural (Sol's rig); Bandai Namco set is CC BY-NC-ND: **not usable** |
| Post-processing | **pmndrs/postprocessing** (SMAA, bloom, DoF, LUT, grain, vignette), **N8AO** (SSAO/GTAO-class, MIT), **realism-effects** (SSGI, SSR, TRAA, motion blur, HBAO; MIT, v2 in progress), **three-volumetric-pass** (raymarched volumetrics, MIT) | MIT | evaluate against our RenderKit post (gamepost.js); adopt the pieces that run under our MSAA/XR constraints, or port the technique (Activision's GTAO and separable SSS papers are open) |
| Shadows | three.js **CSM** addon (`three/addons/csm/CSM.js`), PCSS pattern (`webgl_shadowmap_pcss`, drei softShadows chunk injection) | MIT | we already run our own 2-cascade CSM (depth-light); add PCSS soft penumbrae and contact shadows |
| Skin | three.js SSS example + Jimenez separable SSS (Activision TR-19-02) | MIT / open paper | screen-space SSS pass for faces at close range (hero / near LOD) |

## 4. The step-by-step remake (what, how, owner, proof)

Each step ends with before/after side-by-sides at the same cameras as the MW2019 stills we compared against
(squad mate at 2 m with the sun behind; interior doorway with window light; village street with rubble; deck at
dusk with wet non-skid; cockpit), `?bench` numbers on Jay Jay's GPU (SwiftShader only relative), and the Quest tier
intact. `?rk=0` stays the classic game.

1. **Image pipeline** (ngc/look-polish, in flight): TAA (done in WIP) -> GTAO-class AO with proper horizon search and
   temporal filter (replace the depth-AO) -> physically based exposure with auto-exposure and a grading LUT -> bloom
   with a lens-dirt / ghost term for the sun and headlights -> film grain, vignette, slight chromatic aberration ->
   optional DoF for sights and cinematics, per-object motion blur (velocity buffer). Evaluate pmndrs postprocessing /
   N8AO / realism-effects for reuse; keep XR bypass.
2. **Volumetric light** (ngc/look-polish, after 1): sun shafts from the cascade shadow maps (screen-space raymarch
   through the CSM, scene-wide density knob = MW's "air density"), then local volumetric cones for interior lamps,
   vehicle headlights, muzzle flash and fires; smoke and dust particles lit by those lights, not only the sun.
3. **Shadows and contact** (look-polish): PCSS penumbrae, contact shadows under vehicles and people, cascade pop
   removal, local shadowed lights in interiors and cockpits (a few, culled), SH probe grid for interior GI using the
   light2 volume data.
4. **Materials** (NEW agent **ngc/look-materials**, after bugsweep-2 lands): a texture-set pipeline: Material Maker
   graphs in `tools/materials/` -> exported 1-2K albedo / normal / roughness / AO (KTX2 / basis compressed) ->
   **triplanar** detail mapping in the RenderKit surface shader so every procedural mesh (no UVs) gets weave,
   paint chips, rust, dust and brick without re-modelling; wear masks from curvature + AO; world-up dust; wetness on
   the deck and roads; decals (stencils, bullet holes, oil). Start with the five surfaces the player sees most: deck
   non-skid, olive drab paint, OG-107 sateen, concrete/plaster, asphalt. Budget: texture memory per tier.
5. **Geometry density** (ngc/look-buildings-3 + look-polish nature items): brick courses and mortar on walls, window
   recesses with frames and bars, doors, cables and pipes, roof tiles; rubble piles and floor debris as instanced
   meshes; boulders with real texture; mid-distance trees from Sapling species with impostors; grass with a
   soil layer and worn paths. Everything instanced, everything with LODs.
6. **Characters** (Sol, ngc/infantry-figure-quality then phase 2): layered gear as real meshes (helmet shell + cover +
   band + chinstrap, M1955 vest with collar and pouches, M1956/M1967 belt + suspenders + canteens + E-tool, trouser
   blousing, jungle boots), cloth folds baked from a Blender cloth sim onto normal maps, gloves / fingers, skin with
   SSS and pores at hero LOD, eyes with cornea and wetness, hair/beard stubble, cheek weld and natural stances,
   crews with HGU-33 / SPH-4 / cranials. MPFB 2 bodies as the base mesh and proportion reference; licence-clean gear
   models from Sketchfab / OpenGameArt may be adopted and fitted.
7. **Weapons** (Sol, phase 3): M16A1 / M60 / M203 / M1911 / LAW to the MW2019 weapon standard: high-detail from the
   TM drawings, parkerised steel with edge wear, oil sheen, stencils, brass, muzzle flash as a light.
8. **FX** (look-polish / look-fx-2): fires and sparks as local lights, embers, debris chunks, dust kicked by
   vehicles and rotor wash, heat shimmer, tracers lighting smoke.
9. **Verification**: `tools/scenes/mw2019look.mjs` shoots the five comparison cameras; devlog per step with the
   side-by-sides; Jay Jay's real-GPU `?bench` before anything promotes to main.

## 5. Order and owners (2026-11-06)

| When | Branch / owner | Steps |
|---|---|---|
| now | ngc/look-polish | 1, 2, 3 (extend its brief) |
| now | Sol: ngc/infantry-figure-quality | 6 (phase 1 under way), then 7 |
| after bugsweep-2 merges | NEW ngc/look-materials | 4 |
| after qa-sweep merges | NEW ngc/look-fit (blueprint fits, see orchestrator findings) then ngc/look-buildings-3 | 5 |
| each step | orchestrator | 9 + merges into shader-library -> experimental |

## 6. Asset policy (decided by Jay Jay, 2026-11-06: "allow 3rd party models")

Third-party assets are allowed: models, textures, HDRIs, base meshes, animation data, when the licence allows
redistribution in this public repo (CC0, CC BY with attribution, MIT and the like; no NC / ND assets, no other games'
files). Every adopted asset gets a line in docs/ngc1980/CREDITS.md (asset, URL, author, licence, where used) and, for a
real-world object, the same blueprint fit and LOD budget as our own work. Agents may use them from now on.

## Sources
- https://research.activision.com/publications (papers above; PDFs/PPTX on activision.com/cdn/research/)
- https://blog.activision.com/call-of-duty/2019-06/Initial-Intel-Call-of-Duty-Modern-Warfares-game-engine-is-put-through-its-paces
- https://gameinformer.com/2019/08/26/the-impressive-new-tech-behind-call-of-duty-modern-warfare
- https://www.dsogaming.com/news/call-of-duty-modern-warfare-will-be-using-photogrammetry/ , https://gamesbeat.com/call-of-duty-modern-warfares-photogrammetry-captures-gritty-realism-like-never-before/
- Screenshots: https://charlieintel.com/official-call-of-duty-modern-warfare-screenshots-released/54411/ , https://gematsu.com/2019/06/call-of-duty-modern-warfare-e3-2019-multiplayer-screenshots
- Tools: https://github.com/makehumancommunity/mpfb2 , https://github.com/N8python/n8ao , https://github.com/0beqz/realism-effects , https://github.com/Ameobea/three-volumetric-pass , https://threejs.org/docs/pages/CSM.html , https://ambientcg.com , https://polyhaven.com , Material Maker (github.com/RodZilla/material-maker), ArmorPaint (armorpaint.org), Meshroom (alicevision.org)
