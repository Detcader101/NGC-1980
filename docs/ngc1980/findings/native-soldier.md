# Findings: the soldier from the ground up (ngc/native-soldier0, brief native-briefs/soldier0.md)

### State (rewritten at every commit)
- Branch `ngc/native-soldier0` from `ngc/native` a59813de. Documents only: no crate created or changed.
- **Done, all seven goals:** parts 1 (what exists, 1c lessons), 2 (targets; 2c = the Rainbow Six Siege controller
  target the user set at ~16:25 UTC: "r6 player controller"), 3 (1980 kit, Soviet side, ANSUR table), 4 (assets read
  with Node and Blender 5.0.1, retarget probe), 5 (Bevy 0.19.1) here; the design and plan in `docs/ngc1980/SOLDIER.md`;
  sources in `reference/soldier/SOURCES.md`; readers in `reference/soldier/probes/`.
- **For `soldier-body1`:** part 3 (the 1980 kit table with sources, 3a / 3b, and the ANSUR body table 3c) and
  part 4 (the licence-clean assets table, and what was read in each file) are complete and usable now.
- Since ~16:30 UTC: SOLDIER.md has "Beyond the base" (seats, platforms, water, ladders, casualties, inventory,
  weapons, grenades, parachute) and its body jobs start from what `soldier-body1` produces.
- Next (for the orchestrator): brief job 1 (soldier1, the controller) and job 2 (soldier2, the body pipeline) from
  SOLDIER.md "The plan"; ask the user the three decisions in SOLDIER.md.
- Downloads (gitignored, ~160 MB) in `native/tools/blueprint/src/soldier/` (refs, makehuman, ual, 100style, polyhaven).
- Nothing half-edited.

## 1. What is there, read first-hand (2026-11-23)

Read: `game/js/units/infantry/soldier.js` (430 lines, the body's rules; ported exactly as `ngc-infantry/src/soldier.rs`),
`game/js/footsim.js` (178, the walker: `footsim.rs`), `marinesim.rs` (the join), `game/js/marine.js` (camera),
`viewmodel.js`, `animation.js`, `bodyvm.js`, `throwvm.js`, `weapons.js`, the headers of `humanfig.js`, `soldiermodel.js`,
`figgeo.js`, `figinst.js`, `sdfmesh.js`, `meshkit.js`, `handrig.js`, `lowcontact.js`; `classes.rs`, `seats.rs` (their
public calls); the program's `foot.rs`; findings `native-infantry.md` (status, foot craft, figure-scale audit),
`native-app-people.md`, `look-people.md` (budgets), SWEEP.md (the Marine, F1-F8, the man on foot), MW2019-LOOK.md.
`ngc-infantry` is 44,824 lines with tests (the brief's 21,000 is the library alone, roughly).

### 1a. The controller as it is

The player is `FootCraft` -> `MarineSim::step(dt)` -> per sub-step `Rifleman::step` (-> `Soldier::step`, soldier.js) then
`Walker::step` (footsim.js) which overrides position, collision, ladder and swim. Two layers with **two sets of numbers**
(eye heights, speeds, jump speed) for the same man. Program frame: `dt = frame delta clamped 1 ms..100 ms`.

| What | The rule, in a line | Numbers | Where the frame rate enters | Why it feels as it does | Verdict |
|---|---|---|---|---|---|
| Step structure | MarineSim cuts the frame into 1/120 s sub-steps, the last one the remainder; look, stance, jump, bipod only in the first sub-step; Walker cuts again into ≤0.02 s | `STEP = 1/120`, `min(dt, 0.25)` | Everywhere: the sub-step count and the remainder change with fps; at 360 fps each frame is one 1/360 sub-step | Not a fixed tick: the same inputs at 60 and 360 fps give different paths (fails ARENA F6/F9) | **Replace** (fixed 360 Hz tick, inputs sampled per tick) |
| Wish direction | Move axes (strafe, forward) in the body yaw frame, normalised | backwards ×0.6, sideways ×(1-0.2·|x|) | none | conventional | keep as rule |
| Gait speeds | walk / run / sprint by keys; crouch, crawl, ADS caps | soldier: walk 1.52, run 2.74 (FM 22-5), sprint 5.8×(0.78+0.22·stamina), crouch 1.0/2.1, crawl 0.32/0.55, ADS 1.2; walker: sprint 5.5, crouch 1.4, prone 0.5 | none | numbers are sourced; the duplicate set in the walker is dead weight under `I.vel` | **keep as data** (one table) |
| Acceleration / stop | velocity steps toward the wish velocity at `accel` when speeding up along, `brake` otherwise; heavier = slower | accel 4.2 (sprint 3.2, prone 2.0) × (0.55+0.45·massF/0.8); brake 6.5 (prone 3) × (0.6+0.4·massF/0.8); 80 kg man + 20 kg: 0→run 0.65 s, run→stop 0.42 s / **0.58 m**, sprint→stop 0.89 s / **2.6 m**, 0→sprint ≈1.8 s | per-sub-step linear, fine | constant acceleration (no jerk), so a start is a ramp with no "push-off" and a stop a linear slide; no foot planting: reads as gliding. The constant is the same for a 2 kg and 30 kg load at walk | **replace** with a gait-aware model (push-off impulse on the first step, deceleration over one to two steps), keep the load scaling idea |
| Turning | mouse delta → yaw at once (standing); prone 1.6 rad/s, bipod 0.6 rad/s; weapon follows through a critically damped spring | k = 380/(1+m/4)·(1-0.4·arm); M16 (2.89 kg): ω ≈ 14.9 rad/s, ≈0.3 s to settle; snap if >0.6 rad behind | explicit Euler per sub-step | the body turns instantly at any speed: no turn-in-place step, no lean into a turn at a run | **keep as rule** (weapon inertia is right), add body turn rules for the figure |
| Stance | request → timed eye-height ease (smoothstep); transition caps speed 0.3 m/s; energy cost | stand>crouch 0.45, crouch>stand 0.5, crouch>prone 0.85, prone>crouch 1.05, stand>prone 1.1, prone>stand 1.6 s, ×(1+load/60)×injury×fatigue; eye 1.62/1.12/0.36 (walker: 1.62/1.05/0.30) | per step | a camera height slide; the body does not drop or kneel in a visible sequence; two eye sets disagree by 70 mm crouched | **keep the times as data**, replace the motion (a clip with contacts) |
| Sprint / stamina | sprint latches above 12 % anaerobic reserve, drops at 5 %; Pandolf / ACSM metabolic model, VO2 kinetics, EPOC, HR, breath | VO2max 50, MAOD 65 ml/kg, HR 65-194 | exact discretisations (exp) | physiologically sound; nothing shows it in the body (no heavy breathing posture) | **keep as rule** (the best part of the port) |
| Jump | standing only; soldier fires event, walker takes off | soldier 2.6 m/s, walker 2.97 m/s (≈0.45 m) | first sub-step | a hop with no wind-up or landing crouch | replace with vault/mantle as the primary obstacle verb; keep a small hop |
| Steps, slopes, falls | snap up ≤0.45 m, drop ≤0.55 m else fall; grade >0.75 blocks; Tobler pace on slopes; steep >1.0 slides; falls hurt >7 m/s (walker) | `STEP 0.45, DROP 0.55, SLOPE_TAN 0.75, FALL_HURT 7, FALL_KILL 12.5` | per ≤0.02 s | a 0.45 m kerb is climbed in one frame (no step-up motion); ground follow `min(1, dt·18)` | keep the numbers, **replace** the snap with a step-up over ~0.15 s |
| Collision | host `floor` / `collide` / `move` (cylinder r 0.30, height by stance) against terrain, decks, buildings, trees, craft | r 0.30, tall 1.8/1.2/0.45 | per sub-step | works; prone is a cylinder (a man 1.8 m long prone is a 0.6 m disc) | keep the host protocol; prone becomes a capsule along the body |
| Climbing | ladders only: walk into one facing it; hand-over-hand overlay | 1.1 m/s, rung every 0.3 m | per sub-step | no vault or mantle anywhere (SWEEP F2) | **replace/add** (vault ≤1.1 m, mantle ≤1.9 m) |
| Swimming | depth >1.3 m (walker) / >1.35 m (soldier); breaststroke overlay; dive with C to 4.5 m, breath 45 s | swim 0.8-0.9 m/s | per sub-step | fine for 1980 kit (no armour float) | keep as rule |
| Lean | analog −1..1, ±0.34 m stand, roll 14° | rate 4/s | per sub-step | a camera offset; the figure leans in third person | keep, add toggle/hold binding |
| Free look / deadzone | free-look key turns the head ±100°/±70°; aim deadzone (Arma) off by default | `deadzone 0` | `min(1, dt·8)` return: fps-dependent | right idea | keep as rule |
| Aim (ADS) | ADS fraction ramps over `adsTime·(1+0.8·arm)·(1+0.2·fatigue)`; down ×1.3 faster | M16 0.28 s, M60 heavier | per step | camera lerps from view to bore line by smoothstep: the sight arrives without the weapon's own travel arc | keep times as data; the motion belongs to the body/viewmodel model |
| Sway | breathing figure-8 + Ornstein-Uhlenbeck drift (τ 0.6 s) + pulse twitch + tremor + gait shake; ×hip 2.6 | stand 3.2, crouch 2.0, prone 0.9 MOA half-amplitude; bipod ×0.25, rested ×0.55; MG off bipod ×1.9 | OU exact, the rest per step | well-founded and arena-ready (it is in the sim, seeded); hip sway applies to the bore, not visible as a body motion | **keep as rule** |
| Breath hold | up to `8·(1-0.75·debt)·(1-0.5·rel)+1` s, then tremor and a gasp | | per step | good | keep |
| Recoil | shot impulse J·rise into a spring on the bore (k 120, ×2.4 when bipod); 1.2 % of the climb moves the view for good; camera shake | M16 rise 0.055, M60 0.03, M1911 0.16 | explicit Euler | the viewmodel adds a second, separate kick spring (ω 26/24) and the camera a third: three springs not driven by one event (SWEEP "one authoritative shot event") | **replace** by one recoil model the camera, weapon and body read |
| Fire, reload, actions | `weapons.js` actions with timed keys (magRelease, reach, draw, magIn, boltRelease …); malfunctions, heat, fire selector | M16 speed 2.4 s, tactical 4.2 s; M60 9.0 s; M1911 tactical 3.4 s | per step | correct as a state machine; the hands are animated against the keys | **keep as data and rule** (the manipulation steps are what the new body animates to) |
| Camera | first person at `S.eye` (+breath/heartbeat displacement from marine.js); shoulder camera; FOV 70° vertical | bob 0.018 / 0.035 / 0.055 m walk / run / sprint | `lerp(…, min(1, dt·12))` | a sine bob on the eye, not the head riding a body; no step impact; landing kick only in the viewmodel | **replace** (the eye rides the posed head with a stabiliser) |
| Seats | F1-F7 teleport within 3 m; F8 out. `seats.rs` (Sol, native) has `query_offers / board / change_seat / leave / board_foot / leave_foot` not yet wired | | | Arma's walk-to-door, climb-in is absent (SWEEP F1) | **keep `seats.rs` as the rule**; the act of mounting is new |

### 1b. The body as it is

| What | How it is made | Numbers | Why it reads as it does in the picture | Verdict |
|---|---|---|---|---|
| Skeleton | `soldiermodel.js` 17 bones (pelvis, spine, chest, neck, head, 3 per arm, 3 per leg); no clavicles, no fingers, no toes, no twist bones | "50th-percentile man 1.75 m" (rig) vs "1.78 m" (body header); shoulder joint span 0.380 m | no clavicle: shoulders cannot shrug or reach; no forearm twist: wrists candy-wrap or are hidden; no finger bones on the full body (fist/open morphs) | **replace** (a standard humanoid skeleton of ~60-70 joints) |
| Mesh | signed-distance primitives (capsules, ellipsoids) unioned and meshed by surface nets (`sdfmesh.js`), merged with rigid `meshkit` boxes/cylinders into one skinned geometry; QEM decimated | hero 77k, near 24k, mid 8.8k, crowd 3.9k triangles; 63,357 vertices over hero/near/mid | the tube limbs and pillowy torso are what an SDF union of capsules gives: no anatomy of cloth (no seams, hems, gathered fabric, collars that stand off the body), surfaces equally smooth everywhere | **replace** (an artist-topology base mesh with clothing as separate layers) |
| Materials | one draw, per-vertex colour + per-pixel procedural ERDL camo and Mitchell cover in the shader (`person.wgsl`), procedural bump for creases, roughness per vertex; skin tone uniform, wrapped diffuse | no textures, no normal maps | "plastic skin" and "printed camo": the camo is a 3D noise field glued to the bind pose, not a printed pattern on a cut cloth; no fabric weave, no wear, no thickness | **replace** (texture sets: albedo / normal / ORM per layer) |
| Kit | M1 helmet + Mitchell cover, M1955 vest, ALICE suspenders / pouches / canteens / E-tool / pack: SDF or Kit primitives fused into the body surface | | "a slab for a flak jacket": the vest is a box with rounded edges, no collar roll, no ribbed segments with depth, no gap between vest and shirt | replace geometry; **keep the item list as data** (it is the right 1980 list, to be checked in part 3) |
| Head and face | SDF head from ANSUR means and Farkas facial norms, `headbank` / `headcodec`; eyes with iris/pupil; blink morph on the program's clock | | "staring": no eye wetness, no eye motion, lids barely move; but the proportions are measured | keep the measurements as data; replace the mesh |
| Hands | full body: fist/open morph targets; first person: SDF hand per side, 3 morph targets (open, rail, index), ~15k triangles each; `handrig.js` jointed alternative | hero/near/crew 1800/1200/800 tris per hand on the body | hands that "close on the weapon" only as a baked fist | replace (finger bones, grip poses as data) |
| Posing | procedural poser `poseSkeleton`: stance/gait cycles from `locomotion.rs` (`step_length`, `gait_foot`), two-bone arm IK onto the weapon, `lowcontact` support-plane fit for crouch/prone, `stancepath` routes | step length 0.76 m at 1.52 m/s, 0.91 at 2.74 | no clips, no motion capture: joint angles by formula; the standing Marine of the picture is in the **rest (bind) pose** because nothing in the port poses a standing figure | **replace** with clips + IK; keep `step_length` / gait timing as the clip-speed rule |
| Hitboxes | per bone (`raycastHitboxes`), armour flag on the vest | | | keep as rule (rebuilt on the new skeleton) |
| First person | separate arms + weapon in camera space, own pass, near plane 5 mm; body hidden in first person; overlays for ladder / swim / aid / throw (`bodyvm`, `throwvm`); springs for lag, gait, kick, landing | FP arm links 0.31/0.28 m vs TP 0.30/0.27 | arms with no body: looking down shows nothing; no shadow of the player | **replace** (part 6 chooses) |
| Weapons | `weaponmodels` from TM figures, M16A1 high 7.6k / low 2.0k tris; crowd M16 1.180 m long (real 0.9995 m: a carried defect) | | the best-measured part | **keep geometry as data** for now; retexture later |
| Far tiers | full within 140 m (hero <7, near <26 / 28, mid); "lite" six-mesh Marine to 520 m; instanced crowd (`figinst`) with a limb-swing vertex shader for deck crew and townsfolk | 12 full soldiers ≈1.1 ms CPU pose, 60-90 ms hitch as the pool grows; lite pose 0.19 µs | lite kneel and prone sink 0.125 / 0.857 m into the ground; the instanced crowd's knees do not bend | **replace** (one body at all ranges, cheaper per tier) |
| Eye datum | camera eye 1.62 (sim) vs posed head eye 1.666 m (46 mm; 147 mm prone) | | the camera is not in the head the figure draws | replace: one datum |

### 1c. Lessons from the first attempt (the user, 2026-11-23: "codex had a try, take the good learnings and try again")

Read from `ngc-infantry`'s findings (`native-infantry.md`, `native-infantry-features.md`), `native-app-foot.md`,
`look-people.md` and the code. **Carry over as knowledge:**

| Lesson | Evidence | What the new stack does with it |
|---|---|---|
| The source steps by the frame: MarineSim's 1/120 s sub-steps with a remainder, look only in the first sub-step, explicit-Euler springs (weapon k ≈ 221, recoil k 120, viewmodel kick k 260/220 in the old path) | soldier.js / marinesim.rs; Sol's queue item "coordinated recoil/sway at 60/150/360" never reached | one fixed tick (360 Hz) for everything that shapes aim and movement; tests at 60/144/360 fps render rates give identical sim traces |
| Exact damped-spring integration (`animation.js` `stepSpring`: analytic, dt-independent) works; Sol's ADS 0→1→0 at 60/150/360 fps has largest weapon-position step 6.4 / 2.5 / 1.1 mm, below 25 mm | native-infantry.md l.1014 | every presentation spring uses the analytic form; the "largest step per frame" test is kept as an acceptance check |
| The source's hand-transition rotation never happens (a quaternion scratch aliases its slerp target): a 2.23 rad orientation jump per frame at any fps; Sol's corrected profile 0.62 / 0.25 / 0.11 rad at 60/150/360 | l.82, l.908 | transitions are blended by inertialization or slerp on owned values; a "max joint angle change per frame" test on every clip transition |
| A shouldered rifle cannot be posed onto an SDF body by IK alone: 12 cheek-weld candidates, 504,636 stock samples, all penetrate 40-54 mm | l.1087-1095 | the shouldered pose is authored (clip / pose asset) with the rifle in it; IK only corrects (≤ 5 cm); the body mesh near the stock is shaped for it |
| Datums disagree: sim eye 1.62 m vs posed head 1.666 m (46 mm; 147 mm prone); FP arm links 0.31/0.28 vs TP 0.30/0.27; seated datum 88 mm off; crowd M16 1.180 m vs 0.9995 m; lite kneel/prone 0.125 / 0.857 m into the ground | figure-scale audit l.917-985 | one skeleton, one eye (the head bone's eye socket), one rifle model at every tier; each is a test |
| Two movement layers with two numbers sets (soldier.js and footsim.js: eye, speed, jump) | 1a above | one controller, one table |
| `serde_json::Value` as state costs time and hides types: MarineSim walking frame 62-80 µs mean, RichMarine 28-38 µs, a squad's poses 1.1 ms for 12, a 60-90 ms hitch as the pool grows | l.754-806, l.1044 | typed state, pools allocated at load, a budget per soldier per tick in a test |
| Mouse by raw device counts with no acceleration gives the same turn per count at every fps | native-app-foot.md (departures) | kept: look input is counts → radians, applied in the tick it arrives |
| The physiology is sound and sourced (Pandolf, ACSM, VO2 kinetics, MAOD, Tanaka HR, Tobler) and already uses exact exponentials | soldier.js | kept as rules on the fixed tick; it drives breath, sway and the body's posture |
| The weapons' action tables (timed keys per manipulation step), malfunctions, heat, ballistics, inventory, medical, classes and seats are correct as data and rules | goldens, benches | read through the old crates' public calls; the new body animates to those keys |
| Load slows a rush measurably (Billing et al. 2015: +0.8 %/kg over 30 m, +1.1 %/kg over 6 m bounds); the source's `loadF = 1 - 0.007(L-20)` is in that band | part 2 | kept |

**Not to do again:**
- Port a presentation by expression and then try to make it look good: the look and feel are designed against
  targets from the start, the old path stays only as the switchable reference.
- Build a body from signed-distance primitives (tubes, blobs, a fused "body suit"): anatomy and cloth need authored
  topology, separate garment layers and texture sets.
- Pose a whole body with formulas: a stance change, a reload or a vault is a clip (motion capture or keyed),
  blended and corrected by IK, not a sum of sines.
- Draw first-person arms with a different length from the third-person ones, or a camera eye that is not in the head.
- Keep simulation state in a camera script or a renderer pass (the arena needs it in the crate, on the tick).

**What is kept (taken through the old crates' public calls, not re-ported):** the ballistics tables and exterior
ballistics (`ballistics.rs`), the items and inventory (`items.rs`, `inventory.rs`), the weapons' data and action
state machines with their timed keys (`weapons.rs`, `rifleman.rs`), the medical model and field care (`medical.rs`,
`fieldcare`), the classes and kits (`classes.rs`), the seats contract (`seats.rs`), the physiology of `soldier.rs`
(metabolic demand, VO2, reserve, HR, breath, sway terms) **as rules re-expressed on a fixed tick** (they are
written with exact exponentials already, so a fixed tick changes them little), the speeds and stance times as data,
the head measurements and the weapon geometry.

## 2. What the goal asks of a soldier: targets (public sources; `reference/soldier/SOURCES.md`)

The user's words for the target (2026-11-23): **"I want something smooth and modern feeling."** What the studios
published is features, not numbers; the numbers below come from the one measuring talk (Activision's latency
talk), the military and biomechanics literature, our own reading of open motion capture, and the first attempt's
measurements. Each row is a test the build can run. "Ours" = a budget we set and say so.

### 2a. The controller (what the hands notice)

> **Superseded in part (2026-11-23, ~16:25 UTC).** The user: "lets try and make the infantry feel like rainbow six
> siege, thats simpler and easier to achieve", then "r6 player controller". The controller's feel target is now
> Rainbow Six Siege: **2c below replaces C6, C8, C9, C11 and C15** and sets the scope; C1-C5, C7, C10, C12-C14 stand
> with the numbers 2c gives. The body (2b) keeps the project's look goal.

| # | Target | Number | Source / why | How measured |
|---|---|---|---|---|
| C1 | Input to visible effect | the first rendered frame after the input's sample shows it (look: the same frame; move / stance / fire: the camera or the weapon answers in that frame); in-engine latency ≤ 20 ms at 60 Hz, ≤ 10 ms at 144 Hz | Hogge (Activision): 20.3 ms in-engine in the low-latency configuration vs 57.3 ms; the rest (≈ 44 ms) is hardware | timestamp the input sample and the frame that first differs (a test hook), as the talk does |
| C2 | Start | 50 % of walk speed in ≤ 0.15 s, 90 % of run in ≤ 0.5 s at a 20 kg fighting load; × (1 + 0.009 · (L-20)) per kg above | feel: no "glide-in"; realism: Billing 2015 (+0.8 to 1.1 %/kg); the source's 0.65 s to run is a constant ramp (part 1) | speed trace from a scripted key press on flat ground |
| C3 | Stop | from walk ≤ 0.5 m (inside the current step), run ≤ 1.0 m, sprint ≤ 2.5 m; the stopping foot plants, it does not slide | human gait termination completes within one step at walking speed (biomechanics, not fetched); the source slides 0.58 m / 2.6 m at constant deceleration | distance from key release to v < 0.05 m/s; foot slip (C14) |
| C4 | Turn | view = mouse counts × sensitivity, applied in the tick it arrives, no smoothing; the weapon lags and settles critically damped in 0.15-0.3 s (rifle), ≈ 0.4 s (M60); at a run the body leans into the turn; standing, the feet step when body-to-view yaw > 60° | Grigsby: "leading with the head, and then the gun travels behind"; source weapon spring ω ≈ 14.9 rad/s (part 1) | step response of the weapon direction to a 30° flick |
| C5 | Stance | stand↔crouch 0.35-0.5 s, stand→prone 0.9-1.1 s, prone→stand 1.3-1.6 s, × (1 + L/60) (source data kept); the camera rides the head through the motion | source STANCE_T (FM drill INFERRED) | eye path through the transition: no linear slide, a dip and a settle |
| C6 | Sprint in / out | into sprint ≤ 0.3 s; sprint-out to the first aimed shot 0.25-0.35 s (rifle) | MW's tactical sprint and "sprint to fire" as named in its own notes; FAL ADS 280 → 260 ms as the scale of rifle handling there | event times in a scripted run |
| C7 | Time to the sights | M16A1 0.28 s (source), M60 0.45 s, M1911 0.2 s; also while moving at walk; reload in ADS stays on target | source weapons data; Grigsby (ADS reload) | the bore line's error to the sight line over time |
| C8 | Obstacles | vault ≤ 1.1 m in 0.6-0.9 s, mantle ≤ 2.0 m in 1.2-1.6 s, both by the jump key or by sprinting into the edge; hands on the edge (IK ≤ 2 cm) | MW mantling and Reforger climbing; SWEEP F2 | scripted runs at 0.6 / 1.0 / 1.8 m walls |
| C9 | Lean and rest | lean 0.2-0.25 s to full, hold or toggle (its own binding); weapon resting on an edge or a window sill (MW "mount", Arma "rest") cuts sway and recoil, released by moving | MW multiplayer notes; source rested ×0.55 sway / ×0.7 recoil | sway amplitude rested vs free |
| C10 | Sway and recoil | one model on the tick read by camera, weapon and body; M16A1 semi: the bore back within 10 % of its kick in 0.15-0.25 s; full auto climbs and is pulled down by the player (part of the climb stays, as the source does); **identical traces at 60, 144 and 360 rendered fps** | ARENA F5 / F6; Sol's queue item never reached; source physiology kept | trace comparison at three render rates, same input ticks |
| C11 | Camera | the eye is the head bone's eye point; walking head bob ≤ ± 2 cm vertical with the gaze stabilised (the head keeps the eyes on target); a footfall is felt as ≤ 0.3° pitch; landing dips with impact speed and settles in 0.3-0.5 s; a hit flinches ≤ 3° and returns; nothing moves the aim ray except the sway / recoil model | human head stabilisation (not fetched); SWEEP "landing and under-fire camera, never moving the aim ray" | camera traces; aim-ray trace unaffected by camera effects |
| C12 | Weight and fatigue | the source's physiology (Pandolf / ACSM / VO2 kinetics / MAOD / HR / breath) unchanged as rules; load slows start, sprint and stance per C2 / C5; blown = sway up, breath audible, sprint locked out until 12 % reserve | source (sourced) | as in the source's bench, on the tick |
| C13 | Same at every frame rate | the simulation steps at 360 Hz fixed; inputs are taken per tick; render interpolates; bit-identical state at 60 / 144 / 360 fps for the same input stream | ARENA F6, F9 | replay test |
| C14 | **Smooth** (the user's word, made measurable) | (a) no pose pop: in any non-impact transition, no joint rotates more than 0.15 rad between 60 Hz frames (half that at 120 Hz: the bound is on angular speed, ≤ 9 rad/s, except impacts and hits); (b) feet: a planted foot slips ≤ 2 cm per contact on ≥ 95 % of contacts on flat ground, ≤ 4 cm on slopes; (c) clip playback rate kept within 0.8-1.25× of the clip's own, stride warped beyond that; (d) the camera never jumps > 1 cm or 0.5° in a frame except a teleport; (e) the weapon never clips the body or the face (stock-to-cheek contact error ≤ 1 cm, the lesson of the 40-54 mm cheek penetration) | the first attempt's per-frame-step tests (6.4 mm ADS steps passed; hand rotation jumps 2.23 rad failed); MW's "not bolted to the camera" | automated checks over a scripted course at 60 / 144 / 360 fps |
| C15 | **Modern** (the user's word) | the controls MW and Reforger players know, each on its own binding and with its reverse: tactical sprint, slide is **not** 1980 (left out), mantle / vault, lean (hold / toggle), mount / rest, ADS (hold / toggle), free look, breath hold, doors (open, crack, push), fire selector, tactical / empty reload, inspect, holster; the camera FOV setting, separate ADS sensitivity, raw mouse | MW and Reforger features as published | the control table (`binds.rs`) lists them; each has a scripted test |

**Where realism and the shooter's feel pull apart, and the rule.** A Marine with 30 kg cannot reverse a sprint, strafe
at full run or stop dead; a modern shooter's player expects his input to show at once. **Rule: authentic in what
happens, immediate in how it answers.** The first frame after an input always shows it (the camera tips into the
start, the weapon dips, the body begins the step), so the hand feels heard; what the body then does (speed reached,
distance to stop, turn radius at a sprint, time to go prone, time to the sights with a tired arm) follows the real
limits of a loaded man. Strafing: full speed sideways only at a walk; at a run sideways ×0.8 and backwards ×0.6
(source factors); changing direction at a run costs a planted step (≈ 0.25 s) rather than an instant vector change.

### 2c. The controller target: Rainbow Six Siege (public sources only: Ubisoft's own posts and designer's notes)

| What Siege does (source) | Number / rule | For a 1980 rifleman on open islands | Ours |
|---|---|---|---|
| **"Golden Rules" of the 3Cs** (character, control, camera): "fully input driven … you'll never be stuck in a contextual cinematic animation"; "always being able to aim and shoot is a design priority"; every two-handed action "can be cancelled in a blink of an eye, giving you back your ability to shoot instantly"; "you shouldn't ever have to deal with … camera movement throwing you off" (Behind the Wall: Cover and Lean, Ubisoft, G. Galipot) | rules | taken as they are; a reload interrupted keeps the honest state (the magazine out is out: the old crate's action keys say which) | **G1** no input locked for more than one tick except a vault (≤ 0.7 s) and a stance drop; **G2** any action → weapon up and firing in ≤ 0.25 s; **G3** no camera motion the player did not cause beyond C11's bounds |
| **Free lean** left / right "in any stance at any moment while in ADS or holding a grenade", while moving ("lean into a strafe, pivoting around a corner"), from prone; exposure: "you reduce the overall surface area … you leave the most sensitive part … vulnerable" (same post) | lean as a core verb | taken; bindings Q / E hold, toggle as an option (both, each its own binding) | lean 0.15-0.2 s to full; head offset 0.30-0.35 m standing, 0.25 m crouched, 0.20 m prone; camera roll 10-15°; the body's capsule and hit volumes follow (exposure is real for both sides: ARENA F5) |
| Stances **stand, crouch, prone**; no jump; vaulting over low obstacles by a prompt | three stances | taken; vault only (≤ 1.1 m), no mantle, no slide, no tactical sprint, no mount | stance times from the source data, shortened for crispness: stand↔crouch 0.25-0.3 s, to prone 0.7-0.9 s, prone→stand 1.0-1.2 s, × (1 + L/60) for load |
| Speed by armour: 3-speed ≈ 5 m/s, 2-speed 90 %, 1-speed 75 % (Tom Clancy wiki, community); **ADS movement normalised to 2.34 m/s for every operator** (Y7S4 designer's notes, Ubisoft) | | a loaded Marine is a "2-speed"; his speeds stay the drill's (walk 1.52, run 2.74, sprint 5.5-5.8 m/s) | ADS movement 1.5 m/s (quick time, the drill's walk), crouch 1.4, prone 0.5 |
| **Little inertia, quick stops** (the feel the user names; no public number) | | load lowers top speed and sprint endurance, **not** responsiveness | start: 90 % of target speed in ≤ 0.15 s; stop ≤ 0.15 s (≤ 0.3 m from a run, ≤ 0.8 m from a sprint); C2 / C3 tightened to these |
| **ADS time**: Y4S4.3 rifles 0.30 → 0.40 s; Y9S1 "from idle / walk": assault rifle 520 ms, LMG 560, marksman 520, handgun 240, shotgun 340; iron sights +10 % speed; "ADS speed from sprint reduced (same proportion)"; **ADS curves by class**: fast = precision gained early, medium = linear, slow = precision gained late (Y9S1 designer's notes) | ms per class + a curve | an M16A1 on irons at Siege's 2024 rifle time would be 0.47 s; the source's 0.28 s is the other pole | M16A1 0.32 s, M60 0.50 s, M1911A1 0.22 s, with Siege's curve idea: hip-to-sight precision follows a per-class curve (rifle: linear) |
| **Recoil = a multi-stage pattern**: "the first bullet always goes exactly where you are aiming", each later shot by its own data set relative to the previous, "perfect control over where every bullet goes, with no other RNG", patterns grouped in families (Weapon recoil overhaul, Ubisoft 2017) | deterministic per weapon | taken, with a small seeded random part (≤ 15 % of each step) so that a 1980 rifle is not a laser at 300 m; patterns from the weapons' recoil data (impulse, rise, riseYaw) | **R1** shot n's kick = pattern[n] (+ seeded jitter); the player pulls it down; recovery to 10 % in 0.15-0.25 s when he stops |
| **Sights never off the screen centre**: Siege moved the weapon off centre for recoil; the viewmodel at a fixed 50° FOV against a 60-90° world made the bullet miss the reticle; they removed the offset (same 2017 post) | lesson | taken: **one FOV for world and weapon; the bullet leaves along the sight line drawn** | the camera *is* the sight line in ADS; recoil and sway move the view itself |
| Steady sight picture while aimed (no free sway in Siege) | | at 100-400 m a perfectly still sight is unreal and makes the rifle trivial | sway kept but small and slow: standing ADS ≤ 1.5 MOA (4.4 cm at 100 m), crouched 1.0, prone 0.4, rested / bipod ≈ 0; breath hold removes it for ≤ 8 s; exertion raises it (the source physiology, capped at 3×) |
| Little camera bob (Siege's camera is calm) | | taken | walking bob ≤ 1 cm, running ≤ 2 cm, sprint ≤ 3 cm, zero in ADS; no roll except lean; landing from a vault ≤ 1° |
| Sprint and the weapon up from it ("ADS speed from sprint") | | taken | sprint-out to the first shot ≤ 0.25 s (hip), to the sights ≤ 0.4 s |
| Lethal, readable gunfights (Siege: "a headshot is a headshot") | | the ballistics and the medical model stay the old crate's (real rounds, real wounds) | hit volumes on the skeleton's bones, read by the war and the arena |

**What stays from Arma and DCS on foot, without spoiling the feel:** the inventory and weight (they change top speed,
sprint endurance and stance times, never the response to an input); real weapon manipulation (tactical and empty
reloads with their timed steps, malfunctions and immediate action, the fire selector, rounds counted per magazine,
the sights' settings), all cancellable to "shoot now" (G2); the medical model (wounds slow and shake him); exterior
ballistics with drop and wind at island ranges. **Left out on foot (for now):** free look, the aim deadzone, weapon
inertia of the aim ray (a visual lag of the weapon model only), jumping, mounting, mantling, sliding.

### 2b. The body (what makes a soldier read as a person)

| # | Target | Number | Source |
|---|---|---|---|
| B1 | Proportions | built from ANSUR 1988 men (n 1774) and, when transcribed, the 1966 USMC survey (#33 in NASA RP-1024 vol. II); a platoon spans 5th-95th; table below | part 3 |
| B2 | Reads at 200 m | at 1080p and 70° vertical FOV a 1.8 m man at 200 m is **8 px tall** (at 100 m 16 px, at 25 m 64 px); what carries him there: helmet dome, rifle line, gait rhythm, the colour contrast of skin and webbing against the cloth; nothing finer | arithmetic: 1.8 / 200 / 1.222 rad × 1080 |
| B3 | Reads at 2 m | the whole frame: fabric weave and thickness at hems, cuffs and collar (2-4 mm), seams and pocket flaps, the vest's ribbed collar and segments with depth, webbing 44 mm wide (1¾ in, the ALICE and M1956 standard width) with buckles, skin with subsurface scattering, wet eyes that move (saccades, blinks 2.5-6 s as the program has), stubble; fingers closed on the weapon with contact | MW2019-LOOK.md character row; Jimenez separable SSS |
| B4 | Cloth | garments as separate shells over the body with thickness; folds baked from a cloth simulation into normal maps; joint-driven wrinkle maps or corrective shapes at elbows, knees, shoulders, hips | MW2019-LOOK.md step 6 |
| B5 | Kit as objects | every item of part 3's table as its own mesh, rigidly skinned to one bone or riding a strap; straps with thickness; pouches with flaps and snaps; it moves with the body and does not intersect it (≤ 5 mm) | blueprint skill; FM 21-15 figures |
| B6 | Walk weight shift | pelvis vertical range ≈ 5 cm per stride at walk, ≈ 16 cm at a jog (measured in 100STYLE Neutral FW / FR, part 4); pelvis lateral sway and counter-rotation of shoulders | our reading of open mocap |
| B7 | Feet and hands | feet planted and aligned to the ground by IK (C14b); hands on the weapon's grip and handguard within 5 mm; the support hand where the manual puts it | first attempt: the source's grip missed the handguard by 0.343 m |
| B8 | Range of motion | a reload reaches the actual pouch on the belt (the left ammunition case), the head turns to look at the magazine on a tactical reload, the elbow stays legal (≤ 145° flex, Sol's bound) | weapons' action keys (kept) |
| B9 | Tiers | hero ≤ 5 m 40-60k triangles with kit; near ≤ 25 m 15-20k; mid ≤ 80 m 5-8k; far ≤ 250 m 1-2k; beyond, an impostor or the far tier; one skeleton for all, fewer joints driven further away | ours (the first attempt measured hero 77k / near 24k / mid 8.8k / crowd 3.9k, and judged them heavy for XR) |
| B10 | How many on screen | the war: ≤ 24 soldiers on the full rig near the camera, a company (≤ 200) beyond at ≤ 2 ms GPU and ≤ 1 ms CPU per frame total | ours; first attempt: 12 full soldiers 1.1 ms CPU and a 60-90 ms hitch on pool growth |

## 3. The period, pinned (1980)

Sources and covers: `reference/soldier/SOURCES.md`. **Status** says how far the item's form and dimensions are
pinned: *figure* = a dated government figure shows its form; *dims* = dimensions from a government or museum
source; *secondary* = dated only by secondary sources; *open* = a question for a dated 1980 photograph.

### 3a. US Marine rifle squad, 1980 (FMFM 6-5: squad leader + three four-man fire teams: team leader, automatic rifleman, grenadier (M203), rifleman; M60 teams from the company's weapons platoon)

| Item | Rifleman | Grenadier | Machine gunner | Form / dimensions and source | Status |
|---|---|---|---|---|---|
| Helmet | M1 steel shell + liner, Mitchell reversible cloud cover (green / brown), elastic band, chin straps | same | same | shell ≈ 279 × 235-241 × 178 mm (`reference/people/SOURCES.md`); FM 21-15 (1977) p.47 "helmet, liner and camouflage cover" | dims / figure |
| Utilities | ERDL leaf-pattern camouflage utility coat and trousers (coat worn outside), sleeves down or rolled | same | same | general issue 1976-77, replaced by woodland 1982 (secondary); OG-107 sateen the alternative | **secondary / open** |
| Undershirt | OD green T-shirt | | | FM 21-15 ch.3 | figure |
| Body armour | M1955 armor vest ("flak jacket"): ballistic-nylon upper with ribbed shoulders and rope ridge, Doron plates in the lower torso, two pockets | same | same | NPS-FM-09-118 (rope ridge); FM 21-15 p.42 shows the **Army** vest (three-quarter collar, two bellows pockets, grenade hangers, sizes by chest 36½-45 in): not the M1955 | figure (Army); **M1955 dims open** |
| Load-carrying equipment | individual equipment belt, Y suspenders, 2 small-arms ammunition cases (M16 magazines; grenade sleeves on their sides), 2 × 1-qt canteens in covers, first-aid / compass case on a suspender, intrenching-tool carrier | + 40 mm grenade carrier (vest or bandoleer) | + .45 holster (M1916) and pistol magazine pouch; the assistant gunner: spare-barrel bag, belts | ALICE LC-1 (1974) per FM 21-15 pp.89-91 figure; M1956 / M1967 the alternative (FM 21-15 section III); webbing 44 mm | figure; **which set the Marines wore in 1980: open** (ALICE "around 1980" for reserves, secondary) |
| Pack | ALICE medium pack (or none in an assault) | | | FM 21-15 ch.5 | figure / open |
| Boots | black leather combat boots, direct-molded sole; jungle boots in some units | | | FM 21-15 p.18; jungle boot ≈ 254 × 330 × 114 mm (NMAH, `reference/infantry-figure-quality`) | figure / dims |
| Weapon | M16A1, 20-round magazines (30-round coming in), web sling, M7 bayonet in M8A1 scabbard | M16A1 + M203 | M60 with bipod, 100-round belts; M1911A1 | M16A1 0.986-0.99 m, 2.89 kg (TM 9-1005-249-10 / NMAH); M60 1.105 m (FM 23-67); M1911A1 0.218 m (FM 23-35): all already in the weapon data | dims |
| Grenades | M67 frags and M18 smoke on the ammunition cases' sleeves | | | weapons data | dims |

### 3b. The other side: Soviet motor rifleman (and naval infantryman), 1980

| Item | Motor rifleman | Naval infantryman | Source | Status |
|---|---|---|---|---|
| Helmet | SSh-68 steel helmet | same (in combat) | FM 30-40 (1975) "steel helmet" (form not shown in text) | **open** (form from a plate or photograph) |
| Uniform | summer field uniform (khaki cotton jacket and trousers, *pilotka* side cap) | black field uniform, black beret, striped *telnyashka* | FM 30-40 appendix B fig. B-7 "Enlisted field and work dress uniforms" (p. B-8; a JPEG 2000 plate not viewable on this PC without a decoder: the build job reads it with Python) | located |
| Boots | *kirza* tall boots | same | (plate) | open |
| Field equipment | waist belt with magazine pouch, bayonet, entrenching tool on the belt, gas mask, cape, gloves and decontamination packet in a bag on the belt, field pack, rolled overcoat around the pack in summer; field dressings in a pocket | same | FM 30-40 (1975) text, read | text |
| Weapon | AKM (FM 30-40, 1975) or AK-74 (in service from 1974; which in 1980 depends on the unit: **open**); RPK / RPK-74 squad automatic; RPG-7; PK at company | same | FM 30-40 text; FM 100-2-3 (located, not fetched) | open |

### 3c. The body (ANSUR 1988 men, n 1774, computed here from the per-subject file; mm, weight kg)

| Measure | 5th | 50th | 95th | | Measure | 5th | 50th | 95th |
|---|---:|---:|---:|---|---|---:|---:|---:|
| stature | 1649 | 1756 | 1868 | | biacromial breadth | 368 | 397 | 427 |
| weight (kg) | 61.9 | 77.7 | 98.7 | | bideltoid breadth | 450 | 491 | 534 |
| acromion height | 1342 | 1442 | 1545 | | chest breadth / depth | 284 / 210 | 320 / 242 | 366 / 281 |
| cervicale height | 1420 | 1518 | 1622 | | chest circumference | 886 | 986 | 1114 |
| suprasternale height | 1344 | 1436 | 1535 | | waist circ. (natural) | 730 | 833 | 970 |
| waist height (natural) | 1045 | 1125 | 1211 | | hip breadth | 310 | 341 | 376 |
| iliocristale height | 993 | 1072 | 1158 | | neck circ. (base) | 375 | 408 | 443 |
| trochanterion height | 854 | 926 | 1008 | | head circ. / length / breadth | 543 / 185 / 143 | 567 / 197 / 152 | 593 / 208 / 161 |
| crotch height | 766 | 835 | 916 | | acromion-radiale (upper arm) | 313 | 340 | 370 |
| knee (patella mid) height | 462 | 503 | 551 | | radiale-stylion (forearm) | 245 | 269 | 297 |
| lateral malleolus height | 59 | 67 | 76 | | hand length / breadth | 179 / 84 | 193 / 90 | 210 / 97 |
| sitting height | 855 | 914 | 972 | | foot length / breadth | 249 / 92 | 269 / 100 | 292 / 110 |
| eye height sitting | 737 | 792 | 848 | | span | 1692 | 1820 | 1961 |

Standing eye height is not in the file: stature minus the head's vertex-to-eye distance (≈ 115-120 mm) gives
≈ 1.64 m at the 50th, against the source's 1.62 (sim) and 1.666 (posed head). The new skeleton's eye is the head
bone's eye point and its height follows the chosen body (B1). The 1966 USMC survey (RP-1024 vol. II, #33, n 2008)
is the closer population; its tables are scans to be transcribed (`SOURCES.md`).

## 4. What can be built from (licences; what was read in the files)

Only CC0, CC BY, MIT or public domain counts as usable. The readers are committed in `reference/soldier/probes/`
(Node: `glbread.mjs`, `bvhread.mjs`, `mhread.mjs`, `ziprange.mjs` (fetches one member of a remote zip by HTTP range),
`pdfimgs.mjs`, `ansur.mjs`; Blender 5.0.1 headless: `probe.py`, `retarget_probe.py`; run
`nice -n 19 ~/.local/share/ngc1980/blender-python <script> <args>`).

| Kind | Candidate | Licence (text at) | Format → what converts it | Usable? |
|---|---|---|---|---|
| Base body mesh | **MakeHuman 1.x base mesh** (`base.obj`) + targets (body shape by percentile) | CC0 1.0 (`LICENSE.md` §C) | OBJ + targets → Blender (MPFB2 add-on GPL-3 as a tool, or plain bpy) → glTF | **yes** |
| Rig | MakeHuman `default.mhskel` (163 bones incl. face) / MPFB2 **`game_engine`** (53 bones: pelvis, spine 01-03, neck, head, clavicles, arms, 15 finger bones per hand, thigh / calf / foot / ball) / MPFB2 `cmu_mb` (31, the CMU mocap skeleton) | CC0 (MPFB2 `LICENSE.ASSETS.md`) | JSON → Blender | **yes** |
| Mesh + rig + clips | Quaternius **Universal Animation Library** Standard (45 clips) | CC0 1.0 (`License.txt` in the zip) | glTF / FBX → Blender or the build's own glTF reader | **yes**, as placeholders and as a retarget target |
| Motion capture | **100STYLE** (Mason, Starke, Komura 2022): 100 styles × walk / run fwd, back, side, idle, transitions; XSens, 60 fps, BVH | **CC BY 4.0** (Zenodo metadata; credit "The 100STYLE Dataset - Ian Mason") | BVH → Blender `import_anim.bvh` → retarget → glTF | **yes**, locomotion only |
| Motion capture | ACCAD Open Motion Project (Ohio State) | CC BY 3.0 (ACCAD page) | AMC/ASF, C3D (BVH not listed) → Blender needs an ASF/C3D importer (not bundled) | yes in licence; conversion tool needed (not fetched) |
| Motion capture | CMU Graphics Lab database (2,500+ clips incl. some military-ish moves) | CMU's own terms ("free for all uses … may not resell the data"), **not** CC0/BY | BVH (cgspeed conversions) | **not counted**: a decision for the user |
| Motion capture | Bandai Namco Research set; Ubisoft LaFAN1 | CC BY-NC-ND | BVH | **no** (non-commercial, no derivatives) |
| Motion capture | Mixamo, Rokoko free library | vendor terms (no redistribution of raw data) | FBX | **no** for the public repository |
| Materials | **Poly Haven** fabrics (`stretch_poplin`, `rough_linen`, `hessian_230`, `ribbed_corduroy`), leathers (`brown_leather`, `fabric_leather_01`), and the metals / plastics the project already uses; ambientCG the same (CC0) | CC0 1.0 | JPG / EXR 1-8k → resample and pack to the project's `_c / _n / _m.webp` (as `matlib.rs` does) | **yes** |
| Heads | MakeHuman head + expression targets (CC0); the project's own measured SDF heads (ANSUR / Farkas, `reference/faces`) as the measurement | CC0 / ours | as above | yes |
| Gear models | Sketchfab / OpenGameArt CC0 or CC BY items (M1 helmet, ALICE, canteen), per item, fitted to the blueprint like our own | per item | glTF | case by case |

**What was read in the downloaded files (not what their pages claim):**

| File | Read with | Found |
|---|---|---|
| MakeHuman `base.obj` | Node + Blender | 19,158 vertices, 18,486 quads (36,972 triangles), 21,334 UVs, **all quads**, 139 groups: `body` 13,378 quads plus helper geometry (tights 2,650, skirt 684, hair 198, eyes, teeth, tongue, lashes, genitals) and 123 six-face "joint" marker cubes that locate the joints; **units decimetres** (body 16.66 dm = 1.666 m, the neutral default); **rest pose an A-pose, arms 46.7° below horizontal**; eyes at 0.31 dm from the midline (IPD 62 mm) |
| `default.mhskel` + `default_weights.mhw` | Node | 163 bones (face: oris, levator, orbicularis, temporalis, tongue; toes; breast); 139 weighted bones; **up to 12 influences per vertex** (4,101 vertices with 1, 2,258 with 4, 1,661 with 5, … 20 with 12): must be reduced to 4 for the engine (Blender `vertex_group_limit_total` + normalise) |
| MPFB2 `rig.game_engine.json` / `rig.cmu_mb.json` | Node | 53 bones with UE-style names (pelvis, spine_01-03, neck_01, head, clavicle, upperarm, lowerarm, hand, 3 × 5 fingers, thigh, calf, foot, ball) / 31 bones with CMU names: both exist as ready weight sets for the same mesh |
| UAL Standard `AnimationLibrary_Godot_Standard.glb` | Node + Blender | glTF from Blender's exporter 4.3.47; mannequin 2 meshes 3,389 + 5,157 vertices (5,732 + 8,012 triangles), 1.829 m tall, T-pose rest; one skin of **53 joints** (Rigify DEF- bones: hips, spine 001-003, neck, head, shoulder / upper arm / forearm / hand, 15 finger bones per hand, thigh / shin / foot / toe); **45 clips at 30 fps** with translation + rotation + scale on all 53 joints: idle, walk, jog, sprint, crouch idle / forward, jump start / loop / land, roll, swim, sitting, driving, death, hits, pistol idle / aim up / neutral / down / shoot / reload, push, pick-up, interact; **no rifle, no prone, no stance transitions, no strafes in the Standard set** (keyframed, not motion capture) |
| 100STYLE `Neutral_FW.bvh` (5.5 MB) / `Neutral_FR.bvh` / `Neutral_TR1.bvh` | Node FK + Blender | 23 joints (Hips, Chest-Chest4, Neck, Head, collars, shoulders, elbows, wrists, hips, knees, ankles, toes: no fingers), **60 fps**, centimetres, rest T-pose, subject 1.68-1.74 m. Walk FW (frames 327-7445 by `Frame_Cuts.csv`): median speed over 1 s windows **0.75 m/s** (p90 0.89), ≈ 91 steps/min, pelvis vertical range 5.0 cm; run FR: median **1.26 m/s** (p90 1.54), ≈ 167 steps/min, pelvis range 15.8 cm. **The clips are slower than our gaits** (quick time 1.52 m/s, double time 2.74 m/s): playing them at our speeds needs stride warping (C14c), or captures at the right speeds |
| Retarget 100STYLE walk → UAL rig in Blender | `retarget_probe.py` | 22 bones mapped by name table, world-space rotation deltas from the two T-pose rests, hips scaled by leg length (0.870 → 0.829 m, k 0.954); 601 frames in 15 s wall; the target's toe joint stays ≥ 4.1 cm above ground (no sinking), 11 contacts vs the source's 12: **a BVH retargets headless with a short script**; the slip check needs a proper contact detector (heel and toe, velocity) before it can be an acceptance number |
| Poly Haven `stretch_poplin` 1k | Node (JPEG headers) | five maps (diffuse RGB, OpenGL normal RGB, roughness, AO, displacement: one channel each), **1024 × 988 px** (not square, not a power of two: the pipeline resamples) covering **291 × 281 mm** of cloth (0.28 mm per texel): a weave detail layer, tiled over the camouflage print |
| FM 30-40 (1975) plates | Blender (OpenJPEG) | JPEG 2000 pages decode (2535 × 4013, 4 channels) but the scan is layered (JPX colour background + JBIG2 text mask): the plate is unreadable until both layers are composed (a browser render of the PDF is the simpler path) |

**What this PC can do now (2026-11-23):** Node, Rust, headless Chrome, Python 3.11 with `uv`, and Blender 5.0.1 as a
Python module (`~/.local/share/ngc1980/blender-python`): import OBJ / FBX / glTF / BVH, edit, bake, export glTF
(with Draco) all work headless. Not here: an ASF/AMC or C3D importer (ACCAD), a JBIG2 decoder (PDF plates: use
Chrome), MPFB2 itself (a GPL add-on; the pipeline can read MakeHuman's files directly and does not need it).

## 5. What the engine gives (Bevy 0.19.1, read in `~/.cargo/registry/src/*/bevy_*-0.19.1/`)

| Need | What Bevy 0.19.1 has | Limit / cost | What we write |
|---|---|---|---|
| Skinned mesh | `SkinnedMesh { inverse_bindposes, joints: Vec<Entity> }`; joints are **entities** whose `GlobalTransform` is extracted every frame (`bevy_pbr/render/skin.rs`, `extract_skins`) | `MAX_JOINTS = 256` per skin; 4 influences per vertex (`ATTRIBUTE_JOINT_INDEX` Uint16x4, `JOINT_WEIGHT` Float32x4); previous-frame joints kept for motion vectors (TAA works) | the pose is computed in the crate; the program writes the joint entities' `Transform`s (one per joint per soldier) |
| Batching | on desktop (storage buffers) skinned meshes are batched with the rest; only uniform-buffer platforms (WebGL 2) force `NoAutomaticBatching` | each skinned figure still costs its joints' transform propagation and extraction on the CPU | crowds beyond the near tier skip the joint entities (below) |
| Morph targets | `MeshMorphWeights`, up to `MAX_MORPH_WEIGHTS = 256` per mesh (`mesh_types.wgsl`), position / normal / tangent | morphed meshes are not batched | faces (blink, jaw, expressions), corrective shapes at elbows and knees on the hero tier only |
| Animation | `bevy_animation`: `AnimationGraph` with clip, **blend** and **additive** nodes, per-node weights, **masks** (64 mask groups of bones), `AnimationTransitions` (cross-fade; "unstable, temporary API"), animation events; glTF clips import as `AnimationClip`s | the graph evaluates on the engine's frame clock, on entities: **not deterministic on a fixed tick and not available to a server** | **not used for the simulation's pose.** Our own sampler and blender in the crate (clips as data); Bevy's animation player at most for cosmetic far props |
| Inverse kinematics | none in 0.19.1 (no IK in `bevy_animation` or elsewhere) | | two-bone IK (legs, arms), look-at chain (spine, neck, head), foot-ground alignment, hand-to-weapon: ours, in the crate (the first attempt's two-bone solver and bounds are a reference) |
| glTF import | `bevy_gltf`: meshes, skins, morph targets, animations, materials (PBR, KHR extensions) | loading at run time | used at build time by our own converter or at load: see the pipeline |
| Materials on skin | the program's people use `PersonMaterial = ExtendedMaterial<StandardMaterial, PersonSurface>` (`people.rs`, `person.wgsl`, custom vertex stage `person_io.wgsl`); extensions of the standard material keep its skinning and prepass | | a `SoldierMaterial` extension: texture sets (albedo, normal, ORM) per garment layer plus the print (ERDL) as a tiled texture, the weave detail layer, wetness / dirt masks, skin with the project's wrapped-diffuse term and later SSS |
| Many figures | nothing built in for crowds (no vertex-animation textures, no GPU skinning of instanced meshes) | | far tiers: instanced mesh + a pose buffer read in the vertex shader (one storage buffer of joint matrices per soldier, reduced joints), or baked vertex-animation textures for walk / run / idle cycles; ours (a custom material's vertex stage, as `crew.wgsl` already does for the deck crew's limb swing) |

**What must not depend on the engine:** the controller's state, the skeleton's pose (local joint rotations from
clips, blends and IK), hit volumes, the eye point and the weapon's frame. All live in the new crate, computed on the
360 Hz tick (pose at a lower rate for far soldiers), so that the arena's server, the war's far figures and the
program read the same thing; the program only copies the pose into joint transforms or a pose buffer.

## Improvements

Done in this job: the survey of the first attempt with its lessons (1c); a measured target table for the
controller (2a, 2c) whose rows are tests; the 1980 kit and body tables with dated government sources (3);
licence-clean candidates read in their files, including a working headless BVH → rig retarget in Blender (4); the
engine's limits for skinning and animation read in its source (5); the design and a nine-job plan (SOLDIER.md).

Seen and not done (each for a build job or the orchestrator):
- The 1966 USMC survey (NASA RP-1024 vol. II, #33) is in a scanned table: render its pages (Chrome or Blender) and
  transcribe stature, segments and breadths; it is the population nearest a 1980 Marine.
- FM 30-40's Soviet uniform plates (fig. B-7) are MRC-layered scans: compose the JPX and JBIG2 layers (render the PDF
  in headless Chrome) to read the form of the 1975 field uniform.
- 100STYLE's walk and run are slower than the drill's gaits (0.75 / 1.26 m/s median against 1.52 / 2.74): stride
  warping must be in job 4, or the clips slide at our speeds.
- The contact detector in `retarget_probe.py` is crude (toe joint height only): build a heel-and-toe, velocity-based
  detector before A5 is used as a gate.
- MakeHuman's weights carry up to 12 influences a vertex: the 4-influence reduction changes the shoulders and hips
  most; check them in the hero pictures.
- The old crate's crowd M16 (1.180 m against 0.9995 m) and lite figure's sinking poses stay in the old path; the new
  far tier uses the one rifle model.
