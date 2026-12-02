# NGC-1980: the soldier from the ground up (design and plan)

## His words (2026-11-23)

- "the infantry is still too low tech tacky roblox knockoff. I think we should redo it from ground up" … "also the
  player controller of the infantry".
- Who builds it (about 16:10 UTC): "you do it all, codex had a try, take the good learnings and try again, I want
  something **smooth and modern feeling**." Every build job below is for Claude agents; Sol's crates are read
  through their public calls only.
- Tools (16:10 UTC): "well lets install python and blender then." Python 3.11 (`~/.local/bin/python3.11`, `uv`) and
  **Blender 5.0.1 as a Python module** (`~/.local/share/ngc1980/blender-python script.py [args]`, headless, glTF /
  FBX / OBJ / BVH import, glTF export with Draco) are on this PC.
- The feel (about 16:25 UTC): "lets try and make the infantry feel like rainbow six siege, thats simpler and easier
  to achieve", then: "**r6 player controller**". The controller (how he moves, leans, changes stance, aims, fires,
  and what the camera does) is to feel like Rainbow Six Siege. The soldier's **look** keeps the project's goal: a
  real US Marine of 1980, to the looks of "the looks and feel of codmw2019, the sandbox of Arma reforger and the
  depth of dcs" (2026-11-14).
- About 16:30 UTC: "**and it can have extra features than r6 too**" (Siege's controller is the base and the feel,
  not the limit: "Beyond the base" below), and "**just try to redo the character models too**" (the agent
  `soldier-body1` builds the first Marine model: brief `native-briefs/soldier-body1.md`, worktree
  `.claude/worktrees/native-soldierbody1`, outputs `native/tools/soldier/` and `native/assets/soldier/`; this plan's
  body jobs start from what it produces).

**The acceptance sentence is his: smooth and modern feeling.** Siege is his example of it. What makes it measurable
is in "Acceptance" below; the survey behind every number is `findings/native-soldier.md` (parts 1-5) and its
sources `reference/soldier/SOURCES.md`.

## What the soldier is, in one paragraph

A new engine-free crate, **`ngc-soldier`**, holds the man: a controller stepped on a fixed 360 Hz tick (the arena's
clock) from the control table's actions, one skeleton whose pose it computes from a small set of clips plus inverse
kinematics, the outfit as data, his hit volumes and his eye. It reads the old crate `ngc-infantry` for what is data
and right (weapons and their timed manipulation steps, ballistics, items and inventory, the medical model, classes,
seats) through its public calls, and never changes it. The program draws him: the same body in first and third
person, the pose copied into the engine's joints near the camera and into a pose buffer further away. Assets are
generated from licence-clean sources by committed Blender scripts. The old path (`FootCraft`, `MarineSim`, the SDF
figures) stays behind a switch as the reference.

## The controller (Siege's rules, a 1980 rifleman's numbers)

**Golden rules** (Ubisoft's "Golden Rules" of the 3Cs, taken as they are): input driven, never locked in a contextual
animation; always able to aim and shoot; any two-handed action cancellable to "shoot now"; no camera motion the
player did not cause.

| Part | Rule | Numbers (acceptance) |
|---|---|---|
| Tick | one fixed step of 1/360 s for movement, stance, lean, aim, sway, recoil, weapon state; inputs sampled per tick; render interpolates the last two ticks | bit-identical state at 60 / 144 / 360 rendered fps for one input stream |
| Inputs | the control table's actions (`binds.rs`): move axes, look (raw counts → radians, no smoothing, no acceleration), sprint, walk toggle, crouch, prone, lean left, lean right (hold; toggle as its own option), aim (hold; toggle option), fire, reload, fire selector, sight setting, breath hold, vault / use, weapon slots, grenade, interact | the same actions for a person and an AI agent (ARENA F5) |
| Move | wish velocity in the body frame; speeds: walk 1.52, run 2.74, sprint 5.5 (stamina- and load-limited), crouch 1.4, prone 0.5, ADS 1.5 m/s; backwards ×0.6, sideways at a run ×0.8; slope by Tobler (kept); load lowers the top speed (Billing: ~1 %/kg over 20 kg) | 90 % of target speed in ≤ 0.15 s; stop in ≤ 0.15 s (≤ 0.3 m from a run, ≤ 0.8 m from a sprint); no sliding of a planted foot (C14b) |
| Stances | stand, crouch, prone; no jump | stand↔crouch 0.25-0.3 s; stand→prone 0.7-0.9 s; prone→stand 1.0-1.2 s; × (1 + L/60); blocked by headroom (the source's rule) |
| Lean | free lean in every stance, standing still or moving, aimed or not; the head, shoulders and hit volumes move, the camera rolls | 0.15-0.2 s to full; head offset 0.32 m stand, 0.25 crouch, 0.20 prone; roll 12° / 10° / 6° |
| Sprint | forward only, weapon lowered; ends on release, on aiming, on firing, or when the reserve is spent (the source physiology) | weapon up from sprint: hip ≤ 0.25 s, sights ≤ 0.4 s |
| Aim (ADS) | per-weapon time and a per-class precision curve (Siege Y9S1: fast / linear / slow); the camera **is** the sight line in ADS; one FOV for world and weapon | M16A1 0.32 s (linear), M60 0.50 s (slow), M1911A1 0.22 s (fast); reload while aimed stays on target |
| Sway | the source's model (breathing figure-8, slow drift, pulse, tremor) at a Siege-calm scale: it moves the view itself in ADS | standing ADS ≤ 1.5 MOA, crouch 1.0, prone 0.4, rested ≈ 0; breath hold ≤ 8 s removes it; exertion ≤ 3× |
| Recoil | Siege's multi-stage pattern: shot 1 goes where aimed, shot n by its own step (from the weapon's recoil data), a seeded jitter ≤ 15 %; the player pulls down; part of the climb stays | recovery to 10 % in 0.15-0.25 s after the last shot; the same trace at any frame rate |
| Weapon handling | the old crate's `Weapon` (actions with timed keys: magazine release, reach, draw, magazine in, bolt release; malfunctions; heat; fire selector; round counts) driven by our inputs; every action cancellable (the round state stays honest) | an interrupted reload → weapon up in ≤ 0.25 s |
| Vault | prompted by the use / vault key at an edge ≤ 1.1 m high and ≤ 0.6 m deep; hands on the edge by IK | 0.5-0.7 s over a 1.0 m wall; the only locked action besides stance drops |
| Ladders, water | ladders (ships) and wading / swimming (islands) as the source has them, simplified to one state each | |
| Collision | a vertical capsule standing / crouched, a horizontal capsule prone (1.8 m long); the existing ground and collision protocol (`WalkerWorld`-like trait implemented by the program and by the arena's server); step-up ≤ 0.45 m smoothed over ≈ 0.1 s | |
| Camera | first person at the skeleton's eye point; bob ≤ 1 / 2 / 3 cm walk / run / sprint, 0 in ADS; no roll except lean; a vault or a fall lands with ≤ 1° dip settling in 0.3 s; a hit flinches ≤ 3° and returns; nothing but sway and recoil moves the aim ray | camera continuity (C14d) |
| Physiology | the source's (Pandolf / ACSM metabolic demand, VO2 kinetics, anaerobic reserve, heart rate, breath) as rules on the tick; it changes sprint endurance, sway and breath sound, never the response to an input | the source's bench numbers on the tick |

**Left out on purpose (the smaller scope):** jumping, mantling above 1.1 m, mounting, sliding, tactical sprint, free
look, the aim deadzone, weapon inertia on the aim ray (the weapon model may lag a little on screen; the bullet never
does), doors cracked open by aiming. Each can come later as its own named option.

## Beyond the base (what this game needs that Siege's controller lacks)

Each keeps the base's rules: input driven, cancellable to "shoot now" where a man could, no long locks, the camera
calm. Each is a state of the same controller on the same tick, with the smallest animation set that reads.

| Feature | Why the game needs it (survey) | Kept crisp by | Job |
|---|---|---|---|
| Seats: board, change seat, leave, from vehicles and aircraft (the Huey's cabin and doors, M151, M35, M113, the deck) | the sandbox's loop (SWEEP F1, G9); `seats.rs` (Sol's) already has `query_offers / board / change_seat / leave / board_foot / leave_foot` with point velocity and exit inheritance | one key to the nearest offer within reach, a short mount (≤ 0.6 s, cancellable before seating), digits to change seats; the camera keeps the eye path continuous (A4) | 6 |
| Moving platforms (the ALBATROSS's deck, landing craft) | the source rides decks (`footplatform.rs`, carry / settle, deck velocity on stepping off) | the controller works in the platform's frame; stepping off keeps the deck's velocity | 1 (frame), 6 (tests on the deck) |
| Wading and swimming, a dive | islands and the sea; the source swims at 0.8-0.9 m/s, dives to 4.5 m, holds 45 s | wading slows by depth (the source's rule); swimming = one state, rifle slung, breaststroke; out of the water by walking up the bottom | 6 |
| Ladders | ships and towers; the source climbs at 1.1 m/s, grabs by walking into it facing it | grab by use or by walking into it, hands over hand by IK on the rungs, off at the top in ≤ 0.5 s, jump off cancels | 6 |
| Carrying and treating a casualty (drag, fireman's carry, buddy aid, self aid) | the medical model and field care are the game's depth (marine.js: drag / carry / put down, buddy aid by dragging an item onto the patient); the speeds come from `medical::{drag_speed, carry_speed}` | each a held state with its own speed cap; dropping the casualty or stopping treatment is one key and gives the rifle back in ≤ 0.5 s (a man must set him down) | 10 (new, after 6) |
| Inventory and weight | the depth on foot (items, magazines with their rounds, kits by class); weight sets top speed, sprint endurance and stance times | weight never changes the response time; the screen pauses nothing in the world (a glance, as Reforger's) | 10 |
| Real weapon manipulation | tactical and empty reloads by timed steps, malfunctions and immediate action (SPORTS), the fire selector, sight settings, the M203's quadrant, the M60's belt and barrel change, the LAW's extend | all on the old crate's `Weapon` actions; every one cancellable with the honest state | 3 (rifle), 11 (the rest) |
| Grenades (frag, smoke) | the source's throw drill (pin, cook, overhand / underhand) | a hold-to-cook, release-to-throw, ≤ 0.6 s from key to release, the rifle back after | 11 |
| Parachute descent | the war uses it: the KC-130 para-drop repair team (drop.js, MC1-1 steerable canopy, jumper.js), ejected pilots under canopy (jetplay.js) | one state: steer with the move axes, flare with the use key, land into the stand or a roll; the body in the harness | 12 |
| Prone and crawl on slopes, a casualty's posture, death | the prone body is 1.8 m long (the source's 0.6 m disc was wrong); the war's dead | a horizontal capsule; the body follows the ground's plane (the first attempt's support-plane fit as the reference) | 4 |
| Voice, radio, orders to the fire team | the radio domain and the squad AI exist (SWEEP F5) | push-to-talk and an order wheel that never blocks the rifle | after 12 (with the radio's owner) |

Fast-rope is not in the JS game: not planned.

## The body

- **One skeleton** for first and third person, for the player, the squad, the war and the arena: MPFB2's CC0
  `game_engine` layout (53 bones: pelvis, spine 01-03, neck, head, clavicles, arms, 15 finger bones a hand, thigh,
  calf, foot, ball) plus forearm and upper-arm twist bones, an eye socket, a weapon bone and IK targets: about 62
  joints, under the engine's 256. Why one: the camera is in the head that is drawn (the first attempt's eye was 46 mm
  off the drawn head, 147 mm prone; its first-person arms were 20 mm longer than the third-person ones), the body casts
  its shadow and shows its legs, and the arena has exactly one body (F5).
- **Pose** = locomotion and action clips sampled and blended in the crate, then IK: feet to the ground, hands to the
  weapon (≤ 5 mm), spine / neck / head to the aim, lean as an additive layer. Transitions by inertialization (the
  pose's offset decays as a critically damped spring: no pops, nothing to wait for), which is what lets the
  controller answer in the first tick while the body catches up.
- **Proportions** from ANSUR 1988 (and the 1966 USMC survey when transcribed): the 50th-percentile Marine by default
  (stature 1.756 m, acromion 1.442, crotch 0.835, biacromial 0.397, hand 0.193, foot 0.269), the squad drawn from 5th to
  95th by MakeHuman's CC0 shape targets.
- **The outfit as data**: a class's kit from the 1980 table (findings part 3a; the Soviet side 3b), each item a mesh
  bound to one bone or a strap; class, side and loadout choose the set.
- **Level of finish for a first version** (enough for "a clean, well-proportioned, well-animated figure that reads as
  a soldier at 2 m and at 200 m"): an anatomical base body under separate garment shells with thickness at hems,
  cuffs and collar; folds as baked normal maps (one cloth-sim bake in rest pose, not per pose); the ERDL print and a
  cotton weave as textures (Poly Haven CC0 weave as the detail layer); the M1 helmet with its Mitchell cover, the
  M1955 vest, belt, suspenders, two ammunition cases, canteen, first-aid case, E-tool carrier, boots, the M16A1 with
  its sling; hands with finger bones and a per-weapon grip pose; eyes that blink and look where he aims. **Over-reach
  for a first version:** live cloth simulation, wrinkle maps driven by joint angles, subsurface scattering beyond
  the existing wrapped diffuse, facial animation beyond blink and jaw, per-pouch dangling straps, dirt and wetness
  layers, more than three faces. They are the second pass, after the first is accepted.
- **Tiers** (one skeleton throughout): hero ≤ 5 m 40-60k triangles; near ≤ 25 m 15-20k; mid ≤ 80 m 5-8k on 24 joints
  (no fingers or twists); far ≤ 250 m 1-2k on 16 joints, instanced; beyond 250 m the far mesh at 8 px is enough
  (B2: a man is 8 px tall at 200 m at 1080p and 70°). Pose rates: near 360 Hz-sampled, mid 30 Hz, far 15 Hz with a
  phase per soldier.

## First person: the player's own body (choice and reasons)

**Choice: true first person with the full body**, the camera at the skeleton's eye, the head and neck hidden from
the camera only (they still cast a shadow), an **upper-body aim layer** that brings the sight line exactly onto the
eye in ADS (a calibrated eye relief per weapon, then IK), and a short weapon pull-back near walls (the old crate's
`weaponclearance` rule as the reference). One field of view for world and weapon.

Reasons: (1) Siege's own recoil post shows what a separate viewmodel at its own field of view costs: the drawn
sights and the bullet disagree (parallax), which they had to remove; one FOV and one body avoid it by construction.
(2) The arena's fairness rule F5: one body for a person and an agent, the hit volumes where the drawn body is.
(3) Looking down shows legs and kit; the player's shadow is right; leaning moves a body others see. (4) One
animation set for both views halves the work the smaller scope asks for. The cost: the first-person arms must look
good from the eye (a camera-space pass of the hands and weapon at the hero tier, the same skeleton), and the
near-plane must be ≈ 5 cm with the pull-back keeping the muzzle out of walls. Separate arms stay possible as a
fallback (`NGC_SOLDIER_FP=arms`) if the measured clipping or the hands' look fail C14e.

## The pipeline (source → build, regenerable by a command)

Committed scripts under `native/tools/soldier/`, each run as
`nice -n 19 ~/.local/share/ngc1980/blender-python <script> <source> <out>` (Blender 5.0.1 bpy, Python 3.11.16), one
process at a time. Sources are fetched by a manifest (`sources.json`: URL, licence, SHA-256) into the gitignored
`native/tools/blueprint/src/soldier/`; nothing from any game.

| Step | Script | In | Out | Blender features used |
|---|---|---|---|---|
| fetch | `fetch.mjs` (Node) | `sources.json` | downloads checked by hash; zip members by HTTP range (`probes/ziprange.mjs`) | none |
| body | `body.py` | MakeHuman `base.obj` + its CC0 targets + MPFB2 `game_engine` rig and weights | body mesh at a percentile (ANSUR table), helpers removed, ≤ 4 influences a vertex, normalised, A-pose → bind pose | OBJ import, shape keys, armature, vertex groups (`vertex_group_limit_total`, normalise) |
| garments | `garments.py` | dimension tables (findings 3a), FM 21-15 figures | garment shells built by script over the body (from cross-sections and the blueprint dimensions), draped once with the cloth solver, folds baked to normal maps, weights transferred from the body | modifiers (Solidify, Shrinkwrap, Cloth bake), Data Transfer (weights), Cycles bake (normal, AO) headless |
| kit | `kit.py` | dimension tables, FM figures | helmet, vest, webbing, pouches, canteen, E-tool, boots; weapon models taken from the old crate's measured geometry as data | mesh scripting, bevel, UV unwrap (Smart UV / follow active quads) |
| motion | `motion.py` | 100STYLE BVH (CC BY 4.0), UAL glTF (CC0), our own keyed clips | clips retargeted to the skeleton (world-rotation deltas from matched rests, as `probes/retarget_probe.py` proved: 601 frames in 15 s), trimmed by `Frame_Cuts.csv`, foot contacts marked, root motion extracted, resampled to 60 Hz | BVH / glTF import, pose bones, actions, keyframe bake |
| keyed clips | `poses.py` | pose tables (joint angles per key, written from FM drill and manual figures) | stance transitions, rifle carry / aim / sprint-lowered poses, reloads to the weapons' timed keys, vault | armature keyframes from tables |
| LOD and bake | `lod.py` | hero meshes | near / mid / far by Decimate (collapse) with the normal maps re-baked; far tier's joint reduction | Decimate, Cycles bake |
| textures | `textures.py` | Poly Haven CC0 maps, the ERDL print (drawn by script from the pattern's published description) | packed `_c / _n / _m.webp` per layer, as `matlib.rs` already does | image I/O (WebP), bake |
| export | `export.py` | the above | `soldier.glb` (meshes, skin, LODs) for the program; `soldier.clips` (our binary: joint rotations per frame, contacts, root motion) and `soldier.skel` for the crate (engine-free, no glTF reader needed at run time) | glTF export |

**Committed:** the scripts, `sources.json`, the pose tables, the generated runtime files (`.glb`, `.clips`,
`.skel`, `.webp`: so a build needs no Blender, as the existing `assets/` already work), and a `regen.sh` that
rebuilds them; a test re-hashes them after a regeneration. **Not committed:** the downloads.

## The crowd (the war's hundreds of soldiers, the same body cheaply)

- **The same crate, decimated in time:** every soldier has the controller's state (the war's AI drives the same
  inputs, F5); the pose is evaluated at 360 Hz only for the player and soldiers within 25 m, at 30 Hz to 80 m, at
  15 Hz beyond, each with a phase offset so the cost spreads over ticks.
- **Near (≤ 25 m, ≤ 24 men):** the engine's skinned meshes on joint entities (Bevy batches skinned meshes on desktop).
- **Mid and far:** no joint entities. One instanced mesh per tier and a storage buffer of joint matrices (24 or 16
  per soldier) read by a custom vertex stage, as `crew.wgsl` already does for the deck crew's limb swing: one draw per
  tier and kit variant. Budget: ≤ 1 ms CPU and ≤ 2 ms GPU per frame for 200 soldiers.
- **No pool hitch:** all buffers allocated at load for the war's maximum (the first attempt hitched 60-90 ms as its
  pool grew).

## What stays switchable, and for how long

`NGC_SOLDIER=new|old` (default `old` until the first slice passes acceptance and he says so; then `new`). The old
path (`FootCraft` / `MarineSim` / SDF figures / viewmodel) stays compiled and selectable as the reference and for
comparison numbers until the new stack has covered everything the old one does on foot (weapons, care, inventory,
seats, ladders, water); removing it is his decision. `ngc-infantry` itself stays: it is the data and the rules the
new crate reads.

## Acceptance ("smooth and modern feeling", measured)

Every build job reports these on HOME ISLAND with a scripted input stream at 60, 144 and 360 fps:

| | Test | Pass |
|---|---|---|
| A1 | input → first frame that shows it | ≤ 1 frame; in-engine ≤ 20 ms at 60 Hz |
| A2 | start / stop | 90 % speed ≤ 0.15 s; stop ≤ 0.15 s, ≤ 0.3 m from a run |
| A3 | frame-rate independence | bit-identical controller state at 60 / 144 / 360 fps |
| A4 | no pose pop | no joint faster than 9 rad/s except impacts; no camera jump > 1 cm or 0.5° a frame |
| A5 | feet | planted foot slip ≤ 2 cm on ≥ 95 % of contacts on flat ground |
| A6 | hands and sights | hands on the weapon ≤ 5 mm; bullet leaves along the drawn sight line (0 px at the screen centre in ADS); stock-to-cheek ≤ 1 cm |
| A7 | Siege rules | no input locked > 1 tick except vault and stance drop; any action → weapon up ≤ 0.25 s; ADS times ± 10 ms of the table |
| A8 | cost | player + 24 near + 200 far within the budgets above; no hitch > 2 ms on spawning |
| A9 | pictures | a Marine at 2 m, 25 m, 200 m beside the old figure; first person: standing, aimed, leaning, prone, looking down; side-by-side with a dated 1980 photograph (blueprint skill) |

## The plan (Claude agents, in order; each small enough for one agent)

**What is needed from `soldier-body1`** (its skeleton is the one the controller's pose and the animation are planned
against): the bone list with names, parents and rest transforms in metres, Y up, facing −Z (the program's frame);
the eye point on the head bone; sockets for the weapon (right hand grip, support hand, cheek) and for the kit; the
weights limited to 4 influences; hit volumes per bone or the data to make them; a mid and a far bone subset; the
rebuild command. If its skeleton differs from the `game_engine` layout assumed above, its skeleton wins and this
plan's motion mapping follows it.

| # | Job | Proves | Measured by | Needs |
|---|---|---|---|---|
| **1** | **soldier1, the controller** (first build job): crate `ngc-soldier` with the fixed-tick controller (move, stances, lean, sprint, ADS state, collision through a world trait, physiology from the source as rules), a capsule body and the eye at the standing eye height; the program on foot behind `NGC_SOLDIER=new` with the existing viewmodel for the weapon only as a stopgap; scripted walks on HOME ISLAND against the old controller | the hands' feel before any art | A1, A2, A3, A7 (movement part); speed / stop / stance traces new vs old in one table | nothing; reads `ngc-infantry` physiology numbers |
| (0) | **`soldier-body1` (running, not scheduled here):** the first Marine rifleman of 1980 by Blender scripts: base body, skeleton and skin with stress poses, uniform and kit, materials, three LODs, GLB export, renders, one rebuild command (`native/tools/soldier/`, `native/assets/soldier/`, findings `native-soldier-body.md`) | the model | its own brief | parts 3 and 4 of `findings/native-soldier.md` |
| **2** | **soldier2, motion on soldier-body1's skeleton** (in parallel with 1): the motion step of the pipeline (`motion.py`: 100STYLE / UAL retargeted onto **that** skeleton, contacts, root motion, `.clips` / `.skel` export), the crate's clip sampler (engine-free) and the program's showcase drawing **soldier-body1's rifleman standing, walking and aiming beside the old figure** | the figure moves as a person; the pipeline regenerates by a command | A4, A5 on the showcase walk; regeneration hash test; A9 first pictures | soldier-body1's skeleton and GLB |
| 3 | soldier3, weapon and aim: the weapon on the skeleton (M16A1 from the old crate's geometry), Siege-style recoil patterns from the weapons' recoil data, ADS curve, sway at the calm scale, reload / selector / malfunction through `Weapon::{start, cancel, step}`; true first person from the head (the choice above) | the gun in the hands | A6, A7 (weapon part), A3 for recoil traces | 1, 2 |
| 4 | soldier4, the animation set: stance transitions, lean layer, aim offsets, sprint-lowered, crouch and prone locomotion, stride warping and foot IK, inertialization | smooth | A4, A5 across every transition | 2, 3 |
| 5 | soldier5, the kit's second pass on soldier-body1's model: what its report leaves open (the web-gear set by his choice, below; fits to the FM figures; the far tiers' budgets; the grip poses per weapon; faces) | the look of a real Marine | A9; triangle counts per tier; fit IoU on the figures used | soldier-body1, 2 |
| 6 | soldier6, vault, ladders, water, seats (`seats.rs` board / leave through its public calls) | the sandbox on foot | scripted runs at 0.6 / 1.0 m walls; ladder on the ALBATROSS | 1, 4 |
| 7 | soldier7, the crowd: AI soldiers on the same controller (the war's orders as inputs), pose decimation, the instanced mid / far tiers | the war on screen | A8 | 4, 5 |
| 8 | soldier8, the other side: the Soviet motor rifleman / naval infantryman as outfit data (3b) and their weapons from the old crate's data | the enemy | A9 for him | 5, 7 |
| 9 | soldier9, acceptance and switch: the full A1-A9 run, pictures for him, then `NGC_SOLDIER=new` by default on his word | done | the table | 1-8 |
| 10 | soldier10, casualties and inventory: drag, carry, buddy and self aid on the medical model; the inventory screen and kits by class; weight into the controller | depth on foot | scripted care runs; speeds = `medical::{drag_speed, carry_speed}` | 1, 4 |
| 11 | soldier11, the other weapons: M203, M60 (belt, barrel change, bipod), M72 LAW, M1911A1, frag and smoke grenades | depth | each action's timing against the weapons data; A7 | 3 |
| 12 | soldier12, parachute descent for the drop and the ejected pilots | the war's paratroopers | a scripted jump from the KC-130 | 4, 7 |

**What the smaller scope removed from the first draft of this plan:** mounting, mantling (only a vault ≤ 1.1 m),
tactical sprint, sliding, jumping, free look, the aim deadzone, door cracking; a motion-matching database (replaced
by a small clip set with inertialization); live cloth and wrinkle maps in the first version; a separate first-person
arms rig (kept only as a fallback); about half the animation states.

## Decisions for him

1. **Motion source for rifle handling.** No openly licensed (CC0 / CC BY) motion capture of rifle handling, stance
   drops or prone crawling was found: 100STYLE (CC BY 4.0) gives locomotion, UAL (CC0) gives generic clips. The rest
   would be keyed by script from pose tables (job 4), which can look stiff. Options: (a) accept keyed clips for the
   first version; (b) allow the CMU motion capture database (its own terms: free use, no resale of the data; not
   CC0 / CC BY); (c) **he records himself** (a phone video of stance drops, a reload with a stick, prone crawl), and a
   markerless tool turns it into motion: that needs a tool installed into a private Python environment (for example
   MediaPipe, Apache-2.0); his recording, his licence. Recommendation: (a) now, (c) when he can.
2. **The 1980 web gear**: ALICE (Army issue from 1974; Marines "around 1980") or M1967 nylon / M1956 cotton web gear,
   and ERDL camouflage utilities (general issue from 1976-77) or OG-107 sateen: a dated photograph of Marines in 1980
   settles both; one he has or chooses is enough.
3. **Switching the default** to the new soldier after job 9's pictures.

## What is asked of Sol

Nothing to build. The new crate reads these public items of `ngc-infantry` and needs them to stay public and
behave as now: `weapons::definition(key) -> &'static Value`, `weapons::{ItemAllocator, Weapon}` with
`Weapon::{new, start, cancel, step, cycle_mode, set_sight, rounds, busy, mass, def, sight_elevation, sight_windage}`,
`weapons::{recoil_impulse, free_recoil, sight_angle}`, `ballistics::{round, material}`, `inventory::Inventory`,
`medical::Medical::{new, hit, update, mods, vitals}`, `classes::{specification, build_kit}`, `seats::*`
(`query_offers`, `board`, `change_seat`, `leave`, `board_foot`, `leave_foot`), `soldier::{metabolic_demand, tobler}`,
`locomotion::step_length`. If he changes any of these, a line in the mailbox for the orchestrator is enough.
