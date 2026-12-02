# Findings: people on screen (ngc/native-apppeople, brief native-briefs/app-people.md)

### State (rewritten at every commit)
- Done and committed (head: see git log; all steps of the brief): step 1 (model.rs: skins, morph targets, a
  person's LOD levels by distance), step 2 (people.rs, person.wgsl, person_io.wgsl: `lp-person-v2` as
  `PersonMaterial`; crew.rs / crew.wgsl: the deck crew wears it behind its limb swing), step 3 (the Marine by the
  pad; the Huey's door gunner and crew chief; the M151A2 / M35A2 riders; tanks: the JS shows no crew outside),
  step 4 (six pictures in evidence/native-app-people/, frame-time pairs below).
- Not done: troops on the M35's benches (the program never boards any), a standing pose for the Marine (the port
  has none), the Huey cabin's troops (rotary `Squads`: nothing boards in the program).
- Next for whoever takes this up: see "Next" at the end.
- Nothing half-edited. Pictures: scratchpad/apppeople/people-shot.sh (a script name of its own: another agent
  overwrote a shared `shot.sh` in the same scratchpad tonight).

## What the importer does now (model.rs)

- **A mesh whose material carries `lp-person-v2`** (`people::owns`) is built by `people::mesh_of`: position, normal,
  colour, the person's channels packed in the tangent slot (`aFig` xy, `aFig` zw, `aRM`, `aPaint`: two channels a
  float as whole 255ths, `hi * 1024 + lo`, unpacked in the vertex stage: person_io.wgsl), and, if the geometry has
  `skinIndex` / `skinWeight`, the engine's joint indices and weights. Its material is given by a queued command
  (`people::dress`: the importer has no access to that asset store): one `PersonMaterial` per figMaterial key and
  patch list (a cockpit's copy, marked `ngc:interior`, is its own).
- **`Model::skins`**: each binding's mesh entities get the engine's `SkinnedMesh`: the joints are the entities of
  the binding's 17 bone objects (which `spawn_model` already spawns and `sync` moves), the inverse bind matrices an
  engine asset. three's "attached" mode with an identity bind matrix puts a vertex at the sum of weight * bone world
  matrix * inverse bind matrix * position: exactly the engine's skinning, so `bind_matrix` / `bind_matrix_inverse`
  are not needed. Ignored: `bounding_sphere` / `bounding_box` (the engine bounds the mesh itself), `cast_shadow` /
  `receive_shadow` (the JS's skinned people neither cast nor receive; here they do both: a departure, for the look).
- **`Model::morph_targets`**: position targets as the engine's morph displacements (three's absolute targets,
  `relative` false, as `target - position`; relative ones as they are), names kept, the influences as the mesh
  entity's `MeshMorphWeights`; `model::sync_morphs` copies the model's influences each frame. No normal or tangent
  targets (the JS has none).
- **A person's `Model::lods`** (any level holding a person's mesh) are chosen by the camera's distance as three's
  `LOD.update` chooses them (`LodRange` on each level, [near, next level's distance)); `sync` leaves those levels'
  visibility alone. Other models' LODs are as before (the nearest level only).
- Still ignored for people: the rest of SkinnedMesh's API (bone texture size, `normalizeSkinWeights` is done by the
  crate), morph normals, three's per-object frustum flags.

## The people's surface (people.rs, person.wgsl, person_io.wgsl)

A PORT of figgeo.js `figMaterial` (the `lp-person-v2` patch) as an extension of the standard material, not bindless
(a few dozen people; crew.rs says the same). Uniforms `lpCam`, `lpMit`, `lpSeed`, `lpPlain`, `lpSkin` from
`Material::extra`; binding 101, which crew.rs's extension carries too, so that one fragment stage serves both.
Everything the patch does is here; departures (all written at the head of person.wgsl):
- the skin's wrapped diffuse light: the JS replaces the Lambert term inside three's light loop; here the difference
  between the wrapped and the plain term is added after the engine's lighting, for the sun only (with its shadow,
  its colour through the atmosphere, the exposure);
- the camouflage, the Mitchell cover and the hair are computed for every pixel and applied where the channel says
  (their antialiasing takes screen derivatives, which WGSL forbids in a branch on a per-pixel value);
- the roughness floor is three's 0.0525 without three's `geometryRoughness`;
- the screen-space occlusion is treated as unit.wgsl treats it (`AO_CEILING`; an interior gets 0.8 of it back).
`NGC_PEOPLE=plain` gives the importer's people the units' plain material (before / after).

**The deck crew** (crew.rs) keeps crew.wgsl's limb swing and colours (jersey, skin tone) and hands the people's
surface the channels; a departure from the JS, whose deck crew wears the plain standard material (roughness 0.82).

## People where the game has them

- **The Marine by HOME ISLAND's pad** (x -1490, z 1530, ground 9.00 m): `create_skeleton` + `attach_marine`
  (`{seed 1, detail high, weapon null}`: open hands), hero / near / mid levels (63,357 vertices over the three; built
  in 185 ms), standing in the rig's REST pose (the bind pose; nothing of the port poses a standing figure yet),
  facing south. He blinks on the program's own clock (2.5 to 6 s; the JS's blink is in the pose code not ported).
  `NGC_PEOPLE=0` leaves him out; `NGC_LIDS=x` holds the eyelids.
- **The UH-1H's crew**: hueyhifi.js puts a heloPilot figure (seated, hands on the controls) in all four places: the
  two pilots, the door gunner (seed 4), the crew chief (seed 2). The program filled only the pilots; now all four.
- **The M151A2's and the M35A2's rider** (wheeledcraft.js `figs.me`): `vehiclefig::uniformed_driver` built at the
  start (the JS: the first time he is seated) and seated once so that the lazily built seated rig exists before
  its entities do; each frame `place_uniformed` at the player's seat (`at.y - 0.47`, yaw `-face * PI / 2`; the
  gunner standing at the gun's `stand`, turned with the gun), shown while the player is in that vehicle and not in
  its first-person view, as the JS does. A parked vehicle is empty (as in the JS); `NGC_RIDERS=all` seats a driver
  in each parked one within 260 m (a check, for a picture of the face). Troops on the M35's benches: the code path
  is not written (the program never boards any: `troops` stays 0).
- **The tanks**: the JS shows no crew figure from outside the M60A3 or the M113A2 (armorcraft.js; interiors.js's
  `crewMesh` people are the carrier's interior): nothing to do.

## Pictures (evidence/native-app-people/, each with the run's report beside it)

| Picture | Run | What it shows |
|---|---|---|
| people-01-marine-3m.png | `--free --cam -1490.8,10.6,1532.9,-1490,10.35,1530` | the Marine by the pad at 3 m, the sun on his face: ERDL trousers with their leaf blotches glued to the cloth, the helmet's Mitchell cover in its own smaller pattern, the vest, the pouches, an insect-repellent bottle in the helmet band, black boots, his shadow on the pad; the hero level (skinned on the rig's 17 bones, in the REST pose: arms straight down) |
| people-02-marine-lids-shut.png | the same with `NGC_LIDS=1` | the eyelid morph target at full influence: in the face crop the dark eyes of people-01 are gone under skin-coloured lids (the morph target is drawn) |
| people-03-seat-glove.png | `--autofly --cockpit --head 52,0` | from the pilot's seat looking down: the right glove round the cyclic is now olive-grey leather (`lpSkin` 0x6e6448 on the skin-flagged glove, as the JS) without the hot highlights of look-19 (which was skin-pink and waxy); the sleeves are the cockpit's suit material (not a person's) |
| people-04-jeep-driver-face.png | `NGC_RIDERS=all --free --cam -1431.6,11.2,1492.2,-1430.6,10.5,1496` | the parked M151A2 from the front with a Marine in the driver's seat (the check switch: in the JS a parked jeep is empty), helmet, face, chin strap, facing forward; behind it the M35A2 with its driver in the cab |
| people-05-jeep-chase.png | `--drive --autodrive --frames 900` | the M151A2 driven off by the player, chase view: the player's Marine seated at the wheel, seen from behind (the JS's `figs.me`) |
| people-06-huey-cabin.png | `--autofly --chase 7,150,1.2` | the UH-1H lifting off, from its left side: the door gunner seated at his M60 in the cabin door (new: the program filled only the pilots), the right-hand pilot's face through the windscreen; the cabin side is in its own shadow |

Also looked at, not kept: the Marine from behind (his back to the camera was the first picture: the rig faces -z), at
25 m (a small figure beside the pad, near level), the deck crew from look-18's place (the same people, colours and
swing as look-18: at 8 to 10 m the surface's detail is below a pixel, and the deck crew has no camouflage), the
overview of the motor pool with `NGC_RIDERS=all`.

**What a face at 3 m shows, and what is missing** (crops of people-01 / -02 and -04): it reads as a person: open eyes
under the brow ridge, nose, lips, chin, a neck, the skin tone of his seed (0xb5835e), the chin strap.
Missing: the skin is one smooth warm tone with no visible pores or stubble at that distance (the patch's pores are
0.07 mm and its hair fades out below a pixel; not compared with the JS at the same distance), the eyes are small dark
shapes with no catch-light, the expression is a mannequin's (rest pose, no idle motion but the
blink). The REST pose's arms hang straight and stiff.

## Frame time (the report beside each picture; `frame ms` average / median over 600 or 900 frames)

Other agents build and take pictures on this PC tonight; a run caught by their work shows a long tail (p99 15 to 22
ms) whichever way it is switched, and the first run of a new variant compiles its pipelines during the measurement.
Pairs were therefore taken alternately, and the quiet runs compared:

| View | With the people | Without (`NGC_PEOPLE=0`: no Marine, no riders) or plain (`NGC_PEOPLE=plain`) |
|---|---|---|
| the Marine at 3 m | 6.58 / 6.52 | none 6.71 / 6.67 |
| the Huey's cabin, chase 7 m | 5.81 / 5.73, 5.74 / 5.67 (a first, compiling run: 8.08) | plain 5.62 / 5.53 (a disturbed run: 8.60) |
| the Marine at 25 m | 6.61 / 6.59 (three disturbed runs: 9.4 to 11.4 avg, p99 22) | none 6.63 / 6.56, 6.71 / 6.62 (disturbed: 10.6, 13.4) |
| the seat view looking down | 8.80 / 7.80 | look-19 (the plain material, the build before): 8.4 |
| the deck crew near | 5.28 / 5.19 | look-18 (before): 5.3 |

The people cost nothing measurable in these views.

## Lines changed outside the files the brief gives me

- `src/huey.rs` `spawn_body`: the crew loop fills every `h.parts.crew` place (it filled only those named "pilot");
  its comment and log line.
- `src/main.rs`: `mod people`; `.add_plugins(people::PeoplePlugin)`; `people::init` in the Startup chain after
  `drive::init`; `people::riders` in the vehicles' chain after `drive::animate`; `people::animate` beside
  `model::apply_lod_ranges`; `bench` takes `Option<Res<people::People>>` and adds `people::summary` to the report.
- `src/drive.rs`, `src/tanks.rs`, `src/carrier.rs`, `src/look.rs`, `unit.wgsl`: unchanged (the riders read drive.rs's
  public `Drive::cars`; the interior's occlusion share 0.8 is copied into people.rs with a KEEP IN STEP note
  because look.rs's constant is private).
- Mine: `model.rs` (people's parts, skins, morphs, LOD ranges, `sync_morphs`; `sync` leaves a person's LOD levels
  alone), `crew.rs`, `crew.wgsl` (outputs the people's vertex struct; fragment = person.wgsl), new `people.rs`,
  `person.wgsl`, `person_io.wgsl`. `crew_prepass.wgsl` unchanged.

## Requests for ngc-infantry (for Sol, through the orchestrator)

- A standing pose for an attached Marine: `soldiermodel::pose_stand(sk: &mut Skeleton, figures: &mut HumanFigures)`
  (poseSkeleton with `makePose({})` at t = 0, the way `pose_initial_seat` is the seated one), so that a Marine on
  the ground is not in the bind pose. Better still the stepped `pose_skeleton(sk, &pose, t)` when task B has it.
- The blink's clock (`state.blink`) as part of that pose, so that the program can drop its own.

## Not verified

- The skin's wrapped light was not compared against the JS's picture of the same face; it is a port of the
  formula, added for the sun only.
- `NGC_RIDERS=all` and the gunner's standing pose at the M151's M60 / the M35's M2 (`place` takes it; no picture).
- The riders at the keyboard (F2 / F3, V to first person: he should vanish), the seat cycling.
- Shader compile on any machine but this one (DX12 here); the morph targets' uniform-buffer path (WebGL-class
  devices) never ran.

## Next

1. A standing (and idle) pose for the Marine once ngc-infantry has one; then his rifle (`weapon: "M16A1"`).
2. The far levels of everyone else's `Model::lods` (only a person's are chosen by distance now).
3. The Huey cabin's troops when the program boards a squad (`ngc_air::rotary::host::Squads`, `figures` CDX-028).
4. Leather / webbing / steel detail (figurematerials.js `applyFigureMaterial`) is a different patch the JS gives
   kit parts, not people: not used by any person here.
