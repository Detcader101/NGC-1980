# Findings: the new soldier moves (ngc/native-soldier2, brief native-briefs/soldier2.md; SOLDIER.md job 2)

### State (rewritten at every commit)
- Done (committed): goal 1 (motion.py, poses.py tables, soldier.skel / .clips / clips.json, deterministic; progtex.py
  -> soldier.tex); goal 2 (`ngc-soldier` skelfile.rs, pose.rs, script.rs; tests/pose.rs 8 green; posedump: 9.4 us a
  tick; marked blocks in step.rs and soldier.rs); goal 3 (`soldierdraw.rs`, marked blocks in main.rs, showcase.rs,
  people.rs; `NGC_SOLDIER_BODY=new` the default); goal 4 (pictures, below); goal 5; Blender evidence 01-02.
- The body's second pass (ngc/native 302fbc8a) is merged here (50db4fda); motion.py and progtex.py rerun on it; the
  loader handles per-texture UV transforms and the packed ORM map.
- Goal 4 done: 14 program pictures (evidence 03-11, the reports in evidence/native-soldier2/logs), the frame's cost.
- Next (for whoever follows): job 3 / job 7 as section 5 says; the improvements' list.
- Do not trip: motion.py reads the committed GLB: a body rebuild needs a motion.py (and progtex.py) rerun after it;
  the test `files_parse_and_match_what_motion_py_reported` guards the pair.

**The switch (coordinator, 2026-11-23: "please implement your new infantry model").** `NGC_SOLDIER_BODY=new` (the
default) draws the new soldier, posed by the crate, in the place of the Marine by HOME ISLAND's pad (people.rs: the
only Marine the program stands near the player on foot); `NGC_SOLDIER_BODY=old` gives the old figure back there. The
`--show marine2*` comparisons draw both. Not covered (each listed in section 6 with what it would need): the riders
in the M151A2 / M35A2 (people.rs `init_riders`), the Huey's crew and pilots (`crew.rs`, the seat figures), the deck
crew, the war's drawn men (`warfoot.rs`: job 7), the player's own body on foot and first person (job 3).

## 1. The motion step (goal 1)

Command: `nice -n 19 ~/.local/share/ngc1980/blender-python native/tools/soldier/motion.py [--preview DIR]` (5 s;
numpy only, run in Blender's Python: our own readers for BVH and glTF, so no importer's axis or bone-orientation
heuristics come between the files and the numbers). `--preview DIR` also writes `preview.glb` (the body with the
clips as glTF animations) and `weapons.json` (the rifle's frame per pose) for `render_pose.py` (Cycles, CPU, 2
threads, about 3 s a 480 x 640 picture). `build.sh` runs it after the body's export, then `progtex.py`.

**Retarget.** World rotation deltas from matched rests (soldier0's probe), each target bone first turned from its own
rest direction onto the source's (our body rests in an A-pose with the arms 46.7 degrees down, the sources in a
T-pose: without this the arms come out 47 degrees low), the sources turned to face -Z, the pelvis's path scaled by leg
length (100STYLE k 1.010, UAL 1.059). 22 bones mapped (pelvis, spine 01-03, neck, head, clavicles, arms, legs, feet,
balls); fingers, twists, eye, weapon and IK joints keep their rest relative to their parent (the crate drives them).
**Cycle**: from a left foot strike to the next, chosen among straight cycles (path straightness >= 0.97, duration
within 15 % of the median) with a speed in the top 40 %, the one whose end matches its start best; made to loop by
spreading the end's difference over the cycle. **Root motion** out: the pelvis's offset from a root moving at
constant speed along -Z. **Ground**: the standing ankle at its rest height. **Stride stretch**: each ankle moved
along the travel about the pelvis by the stride scale and the leg solved by two-bone IK keeping the foot's model
rotation; the pelvis lowered where a leg cannot reach. **Contacts**: on the unstretched retarget (ball within 3 cm of
its rest height or ankle within 3 cm, the ball's world speed under 0.2 + 0.25 v m/s), runs of one frame removed.

| Clip | Source (licence) | Source cycle | Source speed | Ours | Stride scale | Frames (60 Hz) | Contact share L / R |
|---|---|---|---|---|---|---:|---|
| walk | 100STYLE Neutral_FW frames 1167-1248 (CC BY 4.0) | 1.350 s, 89 steps/min | 0.87 m/s | 1.52 m/s, 120 steps/min (USMC quick time: 30 in steps) | 1.30 | 60 | 0.62 / 0.58 |
| run | 100STYLE Neutral_FR frames 499-546 (CC BY 4.0) | 0.783 s, 153 steps/min | 1.89 m/s | 2.74 m/s, 180 steps/min (double time: 36 in) | 1.23 | 40 | 0.33 / 0.33 |
| sprint | UAL Sprint_Loop (CC0) | 0.667 s, 180 | 9.0 m/s (in place; the stance foot's speed) | 5.5 m/s, 200 | 0.55 | 36 | 0.11 / 0.11 |
| crouch_walk | UAL Crouch_Fwd_Loop (CC0) | 2.0 s, 60 | 0.74 m/s | 1.4 m/s, 109 | 1.05 | 66 | 0.53 / 0.62 |
| crouch_idle | UAL Crouch_Idle_Loop (CC0) | 2.93 s | in place | in place | - | 176 | 1 / 1 |

The source walk's best cycle is faster than soldier0's median (0.87 against 0.75 m/s): the stretch is 1.30, not 2.
**Not taken:** 100STYLE's idle (ID), backwards (BW, BR) and sideways (SW, SR) captures and its transitions (TR1 was
downloaded but is gait-to-gait, not start / stop): backwards plays the forward clips in reverse, sideways turns the
legs (section 2); the idle is the `stand` pose with the controller's breath in the chest.

**The rifleman's poses** (`poses.py` RIFLEMAN; clips of one frame): `stand` (legs: feet a little apart and turned
out, knees soft), `stand_ready` and `crouch_ready` (the butt in the shoulder pocket, the muzzle 35 / 30 degrees down
and 24 degrees across to his left: low ready), `stand_aim`, `crouch_aim`, `prone_aim` (the rifle on the sight line
through the right eye; the torso solved by coordinate descent on bounded angles so that the butt sits in the shoulder
pocket and the stock stays out of the face: the result is a bladed stance, about 40 degrees through the spine, the
upper body forward, the head forward and canted onto the stock), `sprint_port` (port arms, the rifle across the chest,
muzzle up to his left). Fingers closed by table (the right index along the receiver, outside the guard). The rifle's
anchors are `ngc-infantry`'s measured M16A1 (weaponmodels/m16.rs: grip, fore, butt, muzzle, cheek; eye relief 75 mm;
sight height 66 mm; length 0.99 m), read as data. The right eye is the eye bone (the eyeballs' midpoint) plus 31 mm
along its +X: the first solve put the sight line under the nose and drove the stock into the face.

| Aimed pose | Butt centre to shoulder pocket | Stock below the comb line in the face | Helmet brim above the sight line (14-degree cone) |
|---|---:|---:|---:|
| stand_aim | 53.9 mm | 8.0 mm | +1.5 degrees |
| crouch_aim | 44.8 mm | 7.9 mm | +1.4 |
| prone_aim | 50.1 mm | 16.6 mm | +1.7 |
On the body's first pass the helmet's front edge sat 11 mm under the eyeballs' centre at rest and no aimed pose could
clear it (the brim 28-34 degrees into the line of sight; the butt then 30-52 mm from the pocket). soldier-body2 wore
the helmet higher; the solver now keeps the brim above the sight line (a term in its cost), paying with the butt
15 mm further from the guessed pocket point. The stock "in the face" is measured against the comb line of a 40 mm box:
6-9 mm is the cheek resting on it; prone's 17 mm is the jaw over the stock (the head tipped back to see under the
brim).

**Formats** (`native/crates/ngc-soldier/src/skelfile.rs` documents them byte by byte): `soldier.skel` (2,729 bytes: the
63 joints in the skin's order with parents and the glTF nodes' rest locals, the middle and far joint sets, the
M16A1's anchors, the right eye's offset, the shoulder pocket, the elbow directions) and `soldier.clips` (393,539
bytes: 12 clips, per frame 63 local rotations, the pelvis's translation and the contact bits; one quaternion
hemisphere per joint along time). `clips.json` beside them: every clip's source, cycle, speeds, stretch, contact
share, the aimed poses' checks, and both files' SHA-256 and FNV-1a 64. **Deterministic**: two runs, identical bytes;
the crate's test `files_parse_and_match_what_motion_py_reported` fails if the binaries and clips.json part.
`soldier.tex` (1.5 MB): the GLB's ten images as WebP for the program (`progtex.py`).

## 2. The pose module (goal 2): `ngc-soldier` `pose.rs`

`Poser::step(&View, &mut impl SoldierWorld)` once a controller tick; then `local()` (63 local rotations and the
pelvis's translation: what the program writes into its joint entities), `model()`, `world(k)`, `weapon()`, `eyes()`,
`palms()` / `grips()`, `balls()`, `skin_matrices(Tier::{Near, Mid, Far}, &mut Vec<[f32; 16]>)` (63 / 24 / 16
model-space skinning matrices, joint x inverse bind, the inverse bind from the rest by FK: equal to the GLB's to
8e-7). The steps, in order (the module's header has them in full): (1) gait clips blended by a speed that follows the
controller's over about 0.15 s, on one phase advanced by the cadence (still -> moving over a quarter second, a start
from still beginning at the left foot's mid-stance), backwards = the clips reversed, sideways = the legs turned up to
60 degrees toward the travel with each foot's stride turned onto the true travel; stances weighted from the
controller's eye height (continuous through a reversed stance change: the controller's `stance`/`stance_to` are not);
(2) the torso from the tables, held in the model frame over the gait's spine (0.5 / 0.8 / 1.0 for spine 01-03), the
aim's pitch and yaw offset and the lean's roll through the spine (30 / 35 / 35 %), the breath in the chest;
(3) inertialization (half-life 0.08 s) when a target joint's turn rate changes by more than 6 rad/s in one tick or the
pelvis's speed by more than 1 m/s, or the gait turns round; (4) feet: planted while their clip says so (the ball
locked on the ground `floor` gives there; the heel's roll from the clip), released with the offset decaying
(half-life 0.05 s), re-stepped in an arc (0.22 s, 6 cm) when standing still and the body has turned 16 cm away;
two-bone IK, the knee toward the thigh's own forward, the pelvis lowered at most 10 cm for reach; (5) the rifle: aimed
on the sight line through the right eye along the aim ray, canted with the camera's lean roll; else held relative to
the chest from the tables; inertialized relative to the chest; (6) the hands: two-bone IK each arm (the arms' roll from
their rest, never from a clip), the right palm (`weapon_r`) on the pistol grip, the left palm under the handguard by
the delta ring, the hands' frames from the grip's, fingers from the tables, the twist bones taking half the roll;
(7) a last guard: no drawn joint turns faster than 30 rad/s (legs) or 9 rad/s (spine, neck, head, clavicles) in a
tick. The controller is not changed in its behaviour: two marked blocks add `View::eye_h` and `Stepper::frame_with` /
`run_with` (a hook after each tick, so that the pose is stepped on the controller's own tick at any frame rate).

**Tests** (`cargo test -p ngc-soldier --test pose -- --nocapture`; the 30 s `script::tour`: still, walk, run, sprint,
stop, aimed walk with both leans, backwards, sideways, diagonal, crouch, crouched walk, prone, up, a crouch reversed
half-way, a sprint stopped by aiming, a turn, a look up and down):

| Test | Measured | Bar | Met? |
|---|---|---|---|
| A4 no pop: spine, neck, head, clavicles | at most 9 rad/s (the cap holds 540 joint-ticks of 680,400) | 9 rad/s | yes, with the cap doing work in 0.08 % of joint-ticks |
| A4 legs | at most 30 rad/s (the cap); the clips themselves turn ankle and toe at 13-27 rad/s (walk ball 18, sprint foot 27, crouch walk thigh 16) | "no joint faster than 9 rad/s except impacts" | **no**: 9 rad/s is below what a real ankle does at push-off; measured against the clips' own speeds instead |
| A4 arms (IK on the rifle) | at most 17.7 rad/s (a sprint ended by aiming) | 9 rad/s | **no** (the rifle comes up in 0.2 s) |
| A4 the eye | its departure from the controller's eye changes at most 61 mm in a 60 Hz frame (sprint at port arms to aimed: the head goes 9 cm down and forward with the bladed torso) | 1 cm | **no** for that posture change; the drawn eye is not the camera yet (job 3) |
| A5 planted feet, flat ground | walk 13 contacts, run 19: 100 % within 2 cm (worst 3.4 mm walk, 0 run) | 95 % within 2 cm | yes |
| hands on the rifle | both palms within 0.00 mm of their grips over the whole tour | 5 mm | yes |
| the same pose at 60 / 144 / 360 fps | 84 samples, identical to the bit (the pose stepped on the controller's ticks) | identical | yes |
| cost (release, `posedump cost`) | pose 9.4 us a tick (controller 0.4): 56 us a 60 Hz frame for one soldier (12.1 before the tables were blended only where read) | - | for the player yes; 24 near soldiers at 360 Hz would be 1.3 ms: they need the 30 Hz rate SOLDIER.md plans |

## 3. In the program (goal 3): `app/ngc-app/src/soldierdraw.rs`

**Loading**: our own GLB reader (the file compiled into the program, as matlib.rs does its texture sets): every mesh
with its four joints and weights a vertex (`Uint16x4` / `Float32x4`), the skin's inverse bind matrices as the
engine's `SkinnedMeshInverseBindposes`, materials as the engine's `StandardMaterial` (base colour factor and texture,
normal map with MikkTSpace tangents generated at load, the packed occlusion / roughness / metalness map (glTF's
channels: occlusion red, roughness green, metalness blue; the factors default to 1 as glTF says), two-sided; each
texture's own `KHR_texture_transform` (the second pass tiles the print on the base colour only, the pores and the
weave on the normal maps only): the engine's material has one transform for all its textures but two UV channels with
a choice per texture, so a material's (at most two) distinct transforms are baked into the mesh's UV0 and UV1 and each
texture reads its channel, the brows' and lashes' cards alpha-tested at 0.4 instead of blended), textures from
`soldier.tex` (WebP: the program has no JPEG decoder; colour as sRGB, normal maps as linear), box-filtered mip chains,
trilinear, anisotropy 16. Not the engine's glTF loader (it would need JPEG, and brings its own joint entities and
animation player, which the crate's pose replaces). **Materials, honestly:** the engine's standard PBR, lit by the
program's own light and post-processing (sun, shadows, GTAO, contact shadows, the grade, auto exposure: look.rs's
steps act on every material); **not** the people's `person.wgsl` (its camouflage is computed per pixel from the old
figure's packed attributes, which this mesh does not have) and not yet the skin's wrapped diffuse or the poplin weave
as a detail layer (a `SoldierMaterial` extension: section 6). **Drawing**: one root entity (his feet and heading),
63 joint entities parented as the skeleton, every level's parts skinned to them, `NoFrustumCulling` (the engine's
bounds are the bind pose's); each frame the soldier's ticks run (controller and pose on the 360 Hz tick, the frame's
time in whole ticks) and the joints' local transforms are written from `Poser::local`; the level by the camera's
distance (near to 25 m, middle to 80 m, far beyond); the rifle is the old crate's measured M16A1 through the model
importer, placed at `Poser::weapon`. **Where**: `NGC_SOLDIER_BODY` (above); `--show marine2` (beside the old figure,
1.2 m west, at the ready; `NGC_SOLDIER_POSE=aim|crouch|crouchaim|prone` for another posture), `--show marine2-lineup`
(the old, then the new at the ready, aimed, crouched, crouched aimed, prone, 1.3 m apart westward), `--show
marine2-walk` (the walk script: 6 m west and back with a stop and a turn on the spot, 2.5 m north-east of the old
figure). `cargo clippy -j 4 -p ngc-app --target x86_64-pc-windows-gnu` clean. Marked blocks: main.rs (two lines),
showcase.rs (our names), people.rs (the old figure skipped when the new one stands in his place; the riders kept).

## 4. Seen in the program (goal 4): `docs/ngc1980/evidence/native-soldier2/`

Runs: `native/tools/soldier2-shots.sh LOGDIR [names]` (win-run.sh: its lock, the idle keyboard, the user's games;
`NGC_DEST=NGC-1980-soldier2`, 600 frames unless named, `--priority high`). Every log read for wgsl / naga / ERROR /
Validation / panicked: none in any run (one engine warning in every run, the old figure's too: "the default normal
prepass expects the mesh to have vertex normal attributes", not from these meshes: they all carry normals). The
reports beside the pictures are in `logs/`. All program pictures are of the body's second pass, built at 3fec286d.

| Picture | What it shows | What is wrong in it |
|---|---|---|
| `01-postures-blender.png` (Blender, Cycles, the crate's pose dumped by `posedump`) | standing at the ready front / three-quarter / side, aimed three-quarter / side, crouched at the ready, crouched aimed, prone aimed; the rifle a box stand-in of the M16A1's measured length | the crouch is still a deep squat (the UAL's, narrowed); prone, the head is low over the stock and the legs splay; aimed, the torso is bladed and hunched forward (what the M16's geometry asks with the shoulder-pocket guess) |
| `02-walk-blender.png` | the walk from the side (five moments at 1.52 m/s), the turn on the spot (from behind), the walk back | the knees stay bent through the stride (the pelvis lowered for the stretched strides: a "tactical" walk, not an upright march); the rifle rides at low ready without bob of its own |
| `03-pad-new-vs-old.png` | **the game's own place**: HOME ISLAND's pad, the camera of evidence/native-app-people/people-01; left the default (`NGC_SOLDIER_BODY=new`), right `NGC_SOLDIER_BODY=old` | new: the face shaded by the helmet's brim in this light, the vest's dark first-aid case reads as a black disc, the rifle at low ready reads nearly vertical from the front; old: the "roblox" figure as before |
| `04-beside-front-q3.png` | `--show marine2`: the new beside the old at 3 m, front and three-quarter | the new man is visibly slighter than the old figure (the old one's proportions are the wrong ones); the boots' and the pouches' darks crush at this exposure |
| `05-lineup-front.png` | `--show marine2-lineup`: from the right the old figure, then the new at the ready, aimed, crouched, crouched aimed, prone aimed | prone: the head nearly on the ground and the legs splayed; crouched: the knees wide; aimed standing: a strong forward hunch |

**The frame's cost** (the same camera, 600 frames, 1920 x 1080, `--priority high`): the default with the new soldier
6.547 ms a frame (median 6.491, p99 7.80), the old figure 6.433 (median 6.398, p99 7.92): **+0.11 ms**, within what
two runs of one build differ by. On the CPU the new soldier costs **0.042 ms a frame** (controller and pose on its
ticks: `soldierdraw`'s log, 1.9 us more to write the joints) against the old figure's pose at **0.131 ms a frame**
(people.rs's report). Load: 442 ms for the body (64 parts, the textures decoded and mip-mapped).

| `06-beside-side-and-lineup-side.png` | left: `--show marine2` from the west at 3 m (the new one nearer, the old behind him); right: the line-up from the south-west | both against the sun: the figures in their own shade, the print and the kit's shapes lost in it (the program's exposure, not the model); the old figure hidden behind the new in the left one (the camera's choice) |
| `07-aim-close.png` | aimed (`NGC_SOLDIER_POSE=aim`), 1.3 m from his right front: the cheek on the stock, the right eye behind the carry handle's aperture, the brim above the line of sight, the right hand on the pistol grip, the left under the handguard by the delta ring | the left hand's fingers lie flat along the handguard rather than wrapping it; the right thumb sits beside the grip; the chin strap hangs loose over the stock's line |
| `08-walk-program.png` | `--show marine2-walk` at frames 420, 470, 520, 570: walking west along the line north of the old figure, at quick time, the rifle at low ready | the camera sees him three-quarter from behind, not square from the side (the line was placed 2.5 m north of the figure and the camera south of both); the knees bent through the stride (as in the Blender strip) |
| `09-far30-and-crop.png` | 30 m: the middle level (7,938 triangles) beside the old figure, and an enlargement | at this size the rifle of the new one nearly vanishes (thin and dark); the middle level's helmet reads well |
| `10-far150-low-hidden.png` | the first 150 m camera, 5 m over the grass | **no soldier visible**: bushes and the trees between hide the pad at this height (a camera mistake): rerun from above as `s2-far150-high` |
| `11-far150-high-and-crop.png` | 150 m from 31 m up: the far level (1,897 triangles) beside the old figure at the pad's east edge, and an enlargement | two figures of a few pixels, one half behind a tree; nothing of the far level can be judged at this size (as SOLDIER.md expects: "8 px tall at 200 m") |

**Pictures owed and not taken:** a straight side view of the walk (the four walk frames are three-quarter from behind),
the 25 m picture as the brief names it (taken at 30 m, where the middle level shows), leaning, the stand -> prone
change in motion, first person (job 3's).

## 5. For those who follow (goal 5)

**Job 3 (the weapon in the hands, true first person from the `eye` bone).**
- The camera: `Poser::eyes()` gives the eye bone's world point (the eyeballs' midpoint) and the right eye; in ADS the
  rifle already sits on the sight line through the right eye at the eye relief, along the controller's aim ray
  (`View::aim_yaw/aim_pitch`), canted by `cam_roll`: put the camera at `eyes().1` in ADS (blend from `eyes().0`) and
  the drawn sights and the bullet agree by construction. The controller's own eye (`View::eye`, 1.62 m standing) and
  the skeleton's differ: standing at the ready the skeleton's is 1.669 m; aimed it is 1.53-1.60 m and up to 15 cm
  forward (the bladed, forward-leaning stance). Job 3 must choose: move the controller's eye to the skeleton's (the
  hit volumes too) or keep the controller's and let the pose follow it (an IK target for the head). Recommended: the
  skeleton's, with the controller's eye height table re-measured from the pose (`data::EYE`).
- The head is not hidden from a first-person camera yet; the near plane must be about 5 cm (SOLDIER.md).
- The rifle's model: `ngc_infantry::weaponmodels::build_weapon_model("M16A1")` is placed at `Poser::weapon()` and its
  anchors are the crate's `Skel::m16` (the same numbers): recoil and the reload's timed steps should move the weapon
  frame relative to the chest (a `Poser` input: an offset transform per tick from `gun.rs`), and the hands follow by IK
  for free. The reload needs the left hand off the handguard: an IK-target override (magazine well, pouch) with a
  weight: done here, `Poser::set_hand_target(side, Option<(hand rotation, palm point)>, weight)` (model frame; test
  `a_hand_sent_to_a_target_reaches_it`: 0.0 mm).
- The cheek weld numbers (stock 6-9 mm into the cheek's comb line, butt 30-52 mm from the pocket) and the helmet
  (request R1) are what the true first person will show first.

**Job 7 (the crowd on a pose buffer).**
- `Poser::skin_matrices(Tier::Mid | Tier::Far, &mut out)` gives 24 / 16 model-space matrices in the order of
  `Skel::mid` / `Skel::far` (the body's `skeleton.json` tiers). The middle and far meshes' `JOINTS_0` index the full
  63-joint skin: at load, remap them to the tier's index list (`Skel::mid.iter().position(..)`) so that the shader
  reads a 24- or 16-matrix buffer per soldier.
- The cost: 9.4 us a tick for one soldier's pose (controller 0.4 us). At 360 Hz that is 56 us a frame each: fine for
  the player and two or three near soldiers, not for 24. The pose can run at 30 Hz (`step` on every twelfth tick with
  the view of that tick: the springs and decays take `TICK` as their step and would need a `step_dt(dt)` variant;
  requested: `Poser::step_dt(&View, &mut W, dt)`), and most of its time is allocation (several `Vec<Quaternion>` of
  63 a tick) and four FK passes, both easy to cut.
- The war's AI soldiers drive the same controller (F5); their `View` feeds `Poser` unchanged.

**The program's other people** (what the loader, materials and pose call would need to serve each; none changed):
- the riders in the M151A2 / M35A2 (`people.rs init_riders`, seated by `vehiclefig::place_uniformed`): a seated pose
  table (`poses.py`: hips and knees at 90 degrees, hands on the wheel by IK to the vehicle's wheel points) and the
  vehicle's seat frame as the root; `soldierdraw::spawn` would need to take a parent entity;
- the Huey's pilots and door gunner (`crew.rs`, the seat views; Sol's figures): the same seated table plus hands on the
  controls by IK targets from the cockpit model, and the gunner's on the M60's grips; flight-suit and helmet variants
  of the body (the body job's outfit data);
- the deck crew (`crew.wgsl`'s limb swing): a far-tier walk on the pose buffer (job 7);
- the war's men (`warfoot.rs`): job 7;
- the player's own body (third person on foot, first person): job 3, through `NGC_SOLDIER=new`'s controller (soldier1's
  `soldierfoot.rs` already steps it: one `Poser` beside it and one `soldierdraw` body would draw him).

## Requests

- **R1, the body job:** answered by soldier-body2 (the helmet worn higher: the aimed poses now clear the brim by
  1.4-1.7 degrees). A joint of its own (`helmet`, child of `head`) would still let a pose push it back as Marines do.
- **R2, the body job:** the rest has the feet 0.39 m apart (the A-pose); the standing table brings them in. No change
  needed if the joint names and rest stay; if the rest changes, rerun `motion.py` (the test guards the pair).
- **R3, ngc-core / the workspace:** none.
- **R4, ngc-infantry (Sol):** none: `weapons.data.json` and `weaponmodels/m16.rs` anchors read as data; the anchors
  are copied into `poses.py` (not read at build time: the motion step is Python): if the M16A1's model changes, its
  anchors there should follow.

## Native departures

- **The soldier on screen is the new body posed by the crate (default), not the old figure.** The JS (and the native
  port's people.rs) stand the old SDF Marine by the pad posed by `soldiermodel::pose_skeleton`; the native build now
  draws the CC0 body with the crate's pose there. Why: the user's word (2026-11-23). Back: `NGC_SOLDIER_BODY=old`.
- **The pose is the crate's, on the controller's 360 Hz tick**, not an engine animation graph and not the JS's
  per-frame pose: identical at every frame rate (test), the same for a person and an agent.
- **The walk's cadence is the USMC quick time (120 steps a minute at 1.52 m/s) and the run's double time (180 at 2.74
  m/s)**, the clips stretched to them; the JS's figure has no gait clips.
- **The stance's weight comes from the controller's eye height**, not its `stance` / `stance_to` pair (a reversed
  stance change restarts that pair; the eye height is continuous).

## Improvements

Done in this job (beyond the brief): the support hand under the handguard by the delta ring so that the arm is never
straight (straight arms are unstable in IK: the first version's left hand missed by 9 cm in the ready pose); the
gait blend on a speed filtered over 0.15 s (a stop from a run settled instead of lurching upright in two frames); the
start from still at the left foot's mid-stance; re-steps when turning on the spot; the rifle inertialized with the
pose; the arms' roll from their rest, never from a clip's arm swing; contact runs of one frame removed; a last
per-joint rate guard; the frame-rate identity proven to the bit.

Seen and not done (each with what it would take):
- **Strafing and walking backwards** use the forward clips (legs turned up to 60 degrees; reversed): 100STYLE has
  Neutral BW / BR / SW / SR captures (the same zip, by HTTP range as soldier0 fetched FW / FR): four more clips and a
  direction blend in `pose.rs`; half a day.
- **Starts and stops** are blends, not clips (100STYLE has none for this style; the UAL none): a keyed start / stop
  pair in `poses.py` or the source's TR files; half a day.
- **The crouch is the UAL's wide squat**, stylised: a kneeling-ready table (one knee down, the support elbow on the
  knee) for still, the crouched walk narrowed by the feet's IK; job 4.
- **Stand <-> prone is a straight blend** (the body rotates through the crouch): the stance-drop clip (to a knee, the
  hands down, the legs back) is job 4's.
- **The materials**: a `SoldierMaterial` extension (the people's wrapped-diffuse skin term, the poplin weave as a
  detail layer, roughness and AO maps per layer) on the engine's standard material: a day with pictures.
- **The pose's cost** (9.4 us a tick): no allocation per tick and two FK passes instead of four: an hour or two; then a
  30 Hz rate for the crowd (job 7).
- **The aimed eye** sits 9 cm lower and up to 15 cm forward of the controller's: job 3 decides which wins.

## What I did not verify

- The new soldier on the war's ground beyond HOME ISLAND's pad (the showcase world answers only the zone's height;
  nothing pushes him out of walls); on slopes (the feet are planted at the ground's height but not turned to its
  slope); on a moving deck.
- 24 near soldiers' frame cost (one measured); the middle and far levels in motion at their distances other than in the
  pictures named; the skinned meshes' bounds (culling is off for them).
- That 100STYLE's other Neutral captures (BW, BR, SW, SR) exist in the zip under those names (Frame_Cuts.csv lists their
  frame ranges).
- The colour of the textures after WebP (quality 90) against the GLB's JPEGs, beyond looking at the pictures.
- Strafing, backwards and the stance changes in the program (seen only in the crate's numbers and the Blender renders).
