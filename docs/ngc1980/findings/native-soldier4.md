# Findings: the soldier's motion, second pass (ngc/native-soldier4, brief native-briefs/soldier4.md; SOLDIER.md job 4)

### State (rewritten at every commit)
- Branch `ngc/native-soldier4` from `ngc/native` 023b041b. Worktree `.claude/worktrees/native-soldier4`.
- Sources: 100STYLE Neutral BW / BR / SW / SR / ID / TR1 fetched by HTTP range (ziprange.py) into the gitignored
  `native/tools/blueprint/src/soldier/100style/`; FW / FR / Frame_Cuts / UAL copied from the soldier2 worktree.
  Hashes in `motion_sources.json`.
- Done (commits c2269cf8, df4123ca and the findings commit): goals 1-8 (gaits, postures, stance keys, lean, start /
  stop lean, slopes, no allocation, step_dt, fingers, sheets 01-14 in evidence/native-soldier4, findings).
- Running when handed back (22:39 UTC): `native/tools/soldier4-shots.sh /tmp/claude-1000/-home-jayjay-thrust-zarch/bace8b1e-f4b9-4e14-a466-874e80fa8826/scratchpad/soldier4/shots`
  (started 22:32 from commit ee8733ba, built for Windows; queued on win-run.sh's lock and the idle keyboard). **Owed
  if it did not finish**: all 12 program pictures (s4-lineup-front, s4-lineup-side, s4-aim-close, s4-drill-120 /
  170 / 260 / 360 / 445 / 600, s4-drill-30m, s4-drill-100m). To run them: from the worktree,
  `native/tools/soldier4-shots.sh LOGDIR [names...]` (NGC_DEST=NGC-1980-soldier4 is set inside; pictures land in
  %USERPROFILE%\NGC-1980-soldier4\shots, reports beside them; read each log for wgsl / naga / ERROR / panicked).
- Next (if resumed): copy those pictures into evidence/native-soldier4/program/ and write what is wrong under each;
  then the list "Seen and not done".
- Commands: `export PATH="$HOME/.cargo/bin:$PATH"; cd native; nice -n 10 cargo test -j 4 -p ngc-soldier --release`;
  motion: `nice -n 19 ~/.local/share/ngc1980/blender-python native/tools/soldier/motion.py`.

## 0. The first pass, looked at before its captions were trusted (evidence/native-soldier2)

Seen in `01-postures-blender.png` (the crate's pose rendered in Blender) and `02-walk-blender.png`, `05`, `07`, `08`:
- **Standing at the ready**: the support hand hangs palm-up under the handguard like a waiter's tray, the fingers
  flat; the muzzle 35 degrees down reads nearly vertical from the front; the head pitched down.
- **Standing aimed**: the whole trunk leans forward over the hips, the shoulders rounded, the head pushed forward
  and down into the stock; the feet together and square (no stance: no foot forward); the right elbow low.
- **Crouched (ready and aimed)**: a deep squat on both feet, knees wide apart, heels lifted; the butt low; nobody
  holds a rifle like that for more than a second. It is not the kneeling position of any manual.
- **Prone aimed**: the head hangs low over the stock (the helmet nearly on the ground); the legs in a wide V with the
  feet on their toes, soles up; the chest flat rather than propped on the elbows.
- **The walk**: the knees never straighten (a crouched "Groucho" stride), the rifle rigid in the hands; walking back
  looks like the forward walk run backwards.
- **Hands (07)**: the left fingers lie straight along the handguard; the right thumb sits beside the grip; the chin
  strap hangs across the stock's line.
- `03`, `04`, `06`, `09`: the program's pictures; the posture faults above show in them too (05: the prone man's head
  on the pad, the crouched men squatting); `10` / `11` show the levels at distance (nothing of the motion to judge).

## 1. The survey, as numbers (goal 1)

**Sources read** (each a US government work; the cover or report page read for its statement before measuring):
- FM 23-9 *M16A1 and M16A2 Rifle Marksmanship*, HQ Department of the Army, **3 July 1989** (archive.org item
  `M16_Marksmanship_Training_Manual_FM_23-9`, its text read). The text layer carries no cover page; the 1989 edition's
  cover statement is "Distribution Restriction: approved for public release; distribution is unlimited" by the
  edition's own distribution block (p. last: "DISTRIBUTION: Active Army, USAR, and ARNG"), **not read on a scanned
  cover**: nothing of it is stored in the repository (quoted and measured here only). It is nine years later than
  1980; its M16A1 firing positions are the ones the 1974 edition taught (the 1974 edition was not found online).
- ARI Research Product 85-02 *Basic Rifle Marksmanship Shooter's Book* (Fort Benning, January 1985; DTIC ADA160410):
  report page read: "Approved for public release: distribution unlimited". M16A1 era.
- Naval Postgraduate School thesis *Using motion capture to determine marksmanship shooting profiles* (2008):
  "Approved for public release; distribution is unlimited". Read: prone supported only, no joint table; not used.
- The motion capture: 100STYLE Neutral FW, FR, BW, BR, SW, SR, ID (CC BY 4.0), measured by
  `scratchpad/soldier4/py/srcstats.py` (the numbers below).

**What the manuals fix (FM 23-9, 1989, ch. 3 "steady position elements" and "firing positions"):**
"The rifle handguard rests on the heel of the hand in the V formed by the thumb and fingers"; "the butt of the stock
is placed in the pocket of the firing shoulder"; the firing hand "fits the V formed by the thumb and forefinger";
the firing elbow "should allow shoulders to remain level"; "the nonfiring elbow is positioned firmly under the
rifle"; "the firer's neck should be relaxed, allowing his cheek to fall naturally onto the stock ... touch his nose
close to the charging handle". Standing: "executes a facing movement to his firing side, and spreads his feet a
comfortable distance apart ... his weight is evenly distributed on both feet". Kneeling unsupported: "the nonfiring
elbow should be pushed forward of the knee so that the upper arm is resting on a flat portion of the knee ... The
trailing foot can be placed in a comfortable position". Prone unsupported: "spreads his feet a comfortable distance
apart, and drops to his knees. Using the butt of the rifle as a pivot, the firer rolls onto his nonfiring side,
placing the nonfiring elbow close to the side of the magazine ... adjusts the position of his firing elbow until his
shoulders are about level ... keeping his heels close to the ground". (ARI 85-02 says the same for the prone: "the
non-firing elbow should be as far under the rifle as possible. Your legs should be spread a comfortable distance
apart.")

**The targets** (a picture or the crate is measured against these; "ours" = a reasoned number with no document):

| | Target | Source |
|---|---|---|
| Standing aimed: feet and hips | turned 30-45 degrees to the firing side, left foot ahead, weight even | FM 23-9 "facing movement" |
| Standing aimed: trunk | upright over the hips: forward lean at most 7 degrees, sideways at most 5 | the brief ("the standing aim upright"); ours |
| Standing aimed: head | cheek down on the stock, cant at most 12 degrees; the eye 75 mm behind the rear sight; the helmet's brim above the sight line | FM 23-9 (eye relief, "nose close to the charging handle"); ours |
| Shoulders | level within 3 cm (right shoulder raised into the butt allowed to 6 cm) | FM 23-9 "shoulders remain level" |
| Support elbow | under the rifle: within 10 cm of the bore's vertical plane (prone 5 cm) | FM 23-9 "firmly under the rifle" |
| Support hand | the handguard in the V of thumb and fingers: thumb on his left of it, fingers round its right side, 35-45 mm from its axis (radius 29 + finger 9) | FM 23-9; the M16A1's handguard (ngc-infantry m16.rs anchors) |
| Firing hand | fingers round the grip's front to its left side; the thumb on the left of the grip (not off it) | FM 23-9 "V formed by the thumb and forefinger" |
| Kneeling | the right knee on the ground, the left shin upright, the support arm over the left knee; the eye at the controller's crouch, **1.12 m** | FM 23-9 kneeling; data.rs EYE[1] |
| Prone | the body in line, at most ~15 degrees off the line of fire; legs a comfortable distance apart; heels close to the ground (feet turned out, ankles low); both elbows on the ground; the eye at **0.36 m** | FM 23-9 prone; data.rs EYE[2] |
| Walk (1.52 m/s, 120 steps/min, quick time) | knee at heel strike 0-5 degrees, mid-stance 5-15, swing 60-65; pelvis rises and falls 40-60 mm, sways 40-50 mm | Perry & Burnfield *Gait Analysis* (knee curve); Inman / Saunders (pelvis); 100STYLE FW measured: knee p5 4 degrees, median 12-15, max 67; pelvis 26 mm at 0.75 m/s |
| Run (2.74 m/s, 180 steps/min) | knee at foot strike 15-25, mid-stance about 40, swing 70-100; pelvis 60-90 mm | Novacheck 1998 (*Gait & Posture* 7: knee at initial contact ~20, stance peak ~40); 100STYLE FR: knee median 39-41, pelvis 86 mm |
| Sprint (5.5 m/s) | knee at strike 25-30, mid-stance ~45, swing 110-130 | Novacheck 1998 |
| Rifle's own motion | a few mm to a cm against the chest each step (it is carried, not bolted) | ours (MW2019's "the weapon not bolted to the camera", soldier0 sources) |
| Stance times | the controller's: stand-crouch 0.28 s, stand-prone 0.80, prone-stand 1.10, crouch-prone 0.62, prone-crouch 0.73 | data.rs STANCE_T (Siege-crisp; a trained man needs about 0.5 s to a knee and 1.5-2 s up from prone: **the controller is faster than a man; the pose follows the controller**, no change requested) |
| A4, by joint group (rad/s) | trunk, neck, head, clavicles 9 (SOLDIER.md); arms 9 in a gait, 12 for a deliberate raise of the rifle (0.2 s weapon-up from a sprint); hips 14, knees 22, ankles 28, toes 30 | 100STYLE at its own cadence (walk / run / backward / sideways, p99.9): spine 0.3-0.8, neck-head 1.1-3.7, clavicle 0.4-3.2, arms 2.3-6.0, hips 3.1-5.5, knees 4.0-8.9, ankles 6.0-10.7, toes 11.6-16.5, toe max 28.2; our clips at our cadences: hip to 13.2 (sprint), knee to 16.5, ankle to 25.0, toe to 20.7. **9 rad/s is right for the trunk and wrong for a foot**: the bars are the clips' own fastest plus a tenth |
| The eye | the drawn eye's departure from the controller's eye changes by at most **10 mm in a 60 Hz frame** (A4's 1 cm a frame for the camera) | SOLDIER.md A4 |
| Feet | planted slip at most 2 cm on 95 % of contacts on flat ground (A5); on slopes and a deck, soles neither into nor above the ground by more than 3 cm | SOLDIER.md A5; ours |

## 2. The postures (goal 2): `poses.py` RIFLEMAN, solved by `motion.py`, measured in the crate

Measured by `examples/posemeasure.rs` (the crate's own pose after 2-3 s of each input; first pass = the same program
on the first pass's assets, `scratchpad/soldier4/first-measure.txt`), and by motion.py's solver (`clips.json`).
Signs: blade + = his right side back from the line of fire; "drawn eye - controller eye" in his frame.

| Posture: measure | First pass | This pass | Target |
|---|---:|---:|---|
| Standing aimed: trunk forward / sideways | 11.4 / 9.9 deg | **9.4 / 6.4** | at most 7 / 5 (**not met** for the lean: the M16A1's straight stock puts the butt 105 mm under the sight line and 275 mm behind the eye; an upright trunk with the head on the stock leaves the butt 61 mm off the pocket; the solver traded) |
| Standing aimed: shoulders / hips / feet blade | 40 / 0 / 0 deg (a 40-degree twist above square feet) | 46 / 32 / 48 | 30-45 everywhere (a "facing movement"): met, the twist now 14 |
| Standing aimed: head cant (about the head's own axis, motion.py) | not measured on this definition | 12.6 deg | at most 12 (borderline) |
| Standing aimed: butt to shoulder pocket / stock into the cheek / brim over the sight line | 53.9 mm / 8.0 / +1.5 deg | **40.6 / 10.2 / +3.1** | the pocket a guessed point; under 40 mm; cheek on the stock |
| Standing aimed: drawn eye height | 1.540 m | 1.568 | 1.60-1.62 (the controller's 1.62: **not met** by 5 cm, head down on the stock) |
| Standing at the ready: feet | together, square | left foot 29 cm ahead, 26 cm across, hips 32 deg | a fighting stance |
| Crouched, still: what it is | a deep squat on both feet (knees 97 / 136, pelvis 0.48 m, lowest knee 35 cm up) | **a kneel**: right knee on the ground (6 cm), left shin upright (knee 104), pelvis 0.50 m | FM 23-9 kneeling |
| Crouched: eye (ready / aimed) | 1.090 / 1.007 m | **1.152 / 1.096** | 1.12 (met within 3 cm) |
| Crouched aimed: trunk forward / butt / stock | 26.8 deg / 44.8 mm / 7.9 | **14.3 / 38.7 / 10.8** | at most 16 / under 40 |
| Prone: eye | 0.338 m | **0.366** | 0.36 |
| Prone: butt to pocket / stock into the cheek | 50.1 / 16.6 mm (the jaw over the stock) | **22.5 / 8.2** | under 40 / cheek on the stock |
| Prone: elbows on the ground (left / right joint height) | 89 / 27 mm | 76 / 44 | both under 80: met |
| Prone: feet | on the toes, soles up, ankles 113 mm up, toes 36 deg down | **turned out, heels down, ankles 83 mm up** | "heels close to the ground" |
| Prone: legs spread / body to the line of fire | 37 deg / -6 | 36 / -10 | "a comfortable distance" / up to 15 |
| Prone: shoulders level | right 62 mm high | 47 mm | within 30 (**not met**: the solver raised the right shoulder into the butt) |
| Support elbow from the bore's vertical plane (aimed: standing / kneeling / prone) | 251 / 248 / 208 mm out to his left | **175 / 142 / 155** | within 100 (prone 50): **not met**, halved only; the arm's IK cannot put it under the rifle without a narrower shoulder line (the body's biacromial is +12 % on ANSUR: body findings) |
| Left hand: the middle finger's tip round the handguard | at 232 deg (under, left), **8 mm from the axis: inside the handguard** | at 51 deg (its right side, as the manual's "V"), 57 mm from the axis | 0-60 deg, 35-45 mm |
| Right hand: fingers / thumb | middle tip on the grip's right side (+24 mm); thumb 41 mm left of centre (25 mm off the grip) | **middle tip on the left (-24 mm)**; thumb 26 mm left (10 mm off) | round the front to the left; thumb on the left side |
| Sprint: carry | port arms, muzzle 38 deg up and 62 to his left; butt 437 mm from the pocket | **low, muzzle 45 deg down to his left**, butt in the pocket (30 mm) | "the weapon lowered" (SOLDIER.md) |
| Sprint: drawn eye height / ahead of the controller's | 1.418 m / 388 mm | **1.606 / 279** | 1.606 (the controller's) |

The chin strap: it is part of the body's helmet mesh and follows the head; with the head canted 12.6 degrees instead
of 27 it no longer lies across the stock's line in `14-hands` (the cheek is on the stock, the strap behind it), but it
is not measured: a request to the body's next pass (below) for a strap that can be tucked.

## 3. The gaits (goal 3): `motion.py` GAITS, `pose.rs` step 2

**Why the first pass's knees never straightened (found, not guessed):** its IK let a leg reach only 0.985 of its
length (`leg_ik`): that is a knee bent 20 degrees, the floor under every stretched frame; and the runtime pose reached
0.995 (11 degrees) and lowered the pelvis in fast dips (`MAX_DROP`, omega 60) whenever a foot was short: the walk's
pelvis rose and fell **187 mm** (target 40-60). This pass: legs reach to 3 degrees of a straight knee (`REACH_K`), a
foot out of reach first rolls (a trailing foot onto its ball up to 45 degrees, a leading one back on its heel up to
15), only then the pelvis drops, around double support; the walk's pelvis is carried by the stance leg at 8 degrees
of knee (`pendulum_pelvis`); the keyed loops (UAL sprint, crouched walk) are started at the phase where their legs
match the capture they blend with.

| Gait (clip, motion.py) | First pass: knee at heel strike / mid-stance / swing; pelvis rise-fall | This pass | Target |
|---|---|---|---|
| walk 1.52 m/s, 120/min (clip) | 23.6 / 32.4 / 68 deg (clip, re-measured); 26 mm | **3.0 / 4.2 / 60.4; 55.6 mm** | 0-5 / 5-15 / 60-65; 40-60 |
| walk, in the crate (posemeasure) | 19 / 57 / 61-79; **187 mm**; rifle up-down 192 mm | **6 / 21 / 60-62; 66 mm**; rifle 74 mm | as above |
| run 2.74 m/s, 180/min (clip) | 19.9 / 39 / 72 | **15.0 / 39.2 / 71.9**; 79 mm | 15-25 / ~40 / 70-100; 60-90 |
| run, in the crate | 23 / 38; 55 mm | 14 / 40; 79 mm | |
| sprint 5.5 m/s, 200/min (clip, UAL keyed) | 71 / 72.5 / 129 | **52 / 52 / 118**; 96 mm | 25-30 / ~45 / 110-130 (**not met** at strike: a keyed in-place clip, raised 93 mm; no open sprint capture) |
| crouched walk 1.4 m/s (clip) | 89.7 / 127 / 135; pelvis 0.48 m | **59 / 93 / 103**; pelvis raised 209 mm | a low crouched walk at the 1.12 m eye (measured 1.15 m drawn) |
| backward walk 0.91 m/s | the forward walk played backward | **own clip (BW)**: 2 / - / 51; 34 mm | |
| backward run 1.64 m/s | the forward run backward | **own clip (BR)**: 6 / - / 66; 53 mm | |
| sideways walk 1.52 m/s | the forward walk, legs turned 60 deg | **own clips (SW, left and right)**: 180 steps/min, stride x1.3-1.4 | a side-step: **too wide** (the capture is a 0.6 m/s side-step, stretched) |
| sideways run 2.19 m/s | the forward run, legs turned | **own clips (SR)**, 218/min, stride x1.4-1.5 | |

Directions: one direction's clips at a time (the nearest of forward, back, left, right, switched with 8 degrees of
hysteresis), cross-faded over about 0.3 s; between them the feet's strides are turned onto the travel. (Blending two
directions' clips at once put their feet out of step: 36 mm slips on a diagonal; now 4.5 mm.)

**Starts and stops**: the body leans into a start and back against a stop from its own acceleration (0.35 rad per g,
at most 8 degrees, a spring of 11 rad/s: the controller's 0.14 s start peaks at about 25 m/s², which leans him about
4 degrees for a quarter second); a start from still begins at the left foot's mid-stance (the first step is taken);
a stop lets the swinging foot come down where its offset decays and re-steps the feet, **one at a time** (the first
pass could hop both), 12 cm off and over 0.24 s. Not keyed clips: 100STYLE's TR1 is gait-to-gait, and no open start
/ stop capture was found (next pass: key a start and a settling step).

## 4. Stance changes, the lean, the aim, the sprint (goal 4)

**Stance changes as motions:** the four keys on the eye's height (standing 1.62, kneeling 1.12, both knees bent
forward at its own 0.833, prone 0.36): the controller's continuous `eye_h` picks the pair and the share, so a change
runs through the kneel and the knees to prone in exactly the controller's time (stand->prone 0.80 s, prone->stand
1.10), and a change reversed half-way runs back along the same keys. Through a change the feet follow the keys (no
lock) and the body is carried so that the drawn eye's departure from the controller's eye moves from key to key with
it (`key_dep`, `carry`). Sheets 09-11.

**The eye's path** (the camera's, job 3): A4 asks 1 cm a frame. Measured (tests/pose.rs, the change of the drawn eye's
departure from the controller's eye between 60 Hz frames): **the drill (kneel, aim, prone, up, walk off, stop, turn):
22.6 mm at most** (at the turn on the spot); **the tour: 41.4 mm** (a sprint's start); first pass 61.3 mm. **Not
met.** Why, measured: a walking man's head rises and falls 60-100 mm a stride (the pelvis curves above), a sprinter's
leans ahead; the controller's camera bob is 1 / 2 / 3 cm by design. A camera on the drawn eye would move with the
body, more than SOLDIER.md allows. What would meet it: job 3 puts the camera at the controller's eye plus the drawn
eye's departure low-passed (a 0.15 s filter takes the stride's motion out and keeps a posture's), or a head-stabilising
layer (the neck counter-rotating the pelvis's rise, as people do); both are job 3's choice, measured by this test.

**The lean** (aimed, standing; `posemeasure lean`): the hips take 30 % sideways with both feet planted (feet drift
0.0 mm), the spine rolls about the line of fire, the neck rolls back so the head tilts as the camera does. The drawn
eye moves **256 mm left / 232 mm right** against the controller's 320 (80 / 73 %), and **up 42 mm on a left lean,
down 93 mm on a right** against the controller's 60 down: **not met** (the aimed head sits 18 cm right of the spine;
rolling about the hips lifts it on a left lean). What would meet it: the lean as a target for the head (IK through
the spine to the controller's leaned eye) instead of a roll. Sheet 12.

**Aim over the pitch range:** the rifle is placed on the aim ray from the right eye at any pitch (the controller's
+-85 degrees standing, -25..+35 prone); the spine takes the pitch 30 / 35 / 35 % up to 69 degrees. Hands within 0.00 mm
over the tour (which looks 0.4 rad up and 0.7 down). Not rendered at the extremes.

**Sprint and back to the sights:** the rifle carried low (above). The arms' fastest turn over the tour: **18.0 rad/s**
(first pass 17.7), now **not in the sprint-to-aim** (that is under 12) but where he goes down to prone through the
kneel (the support arm's elbow rolling over as the trunk pitches 50 degrees: `lowerarm_l` at 18.78 s); the bar
(12 rad/s for a deliberate raise) is **not met** there.

## 5. Under the feet (goal 5): tests/pose.rs `under_the_feet_slopes_steps_and_a_rolling_deck`

The sole turned to the ground's slope (four probes 10 cm apart, at most 30 degrees) as the foot comes down to it;
the pelvis drops for a lower foot, led by the need's own rate (a plain spring lagged 15 mm behind it on a slope).

| Case (6 s) | Planted sole into the ground (worst) | Planted sole above it (the lower of ball and heel) | Slip within 4 cm |
|---|---:|---:|---:|
| 20 deg up, walking | 5 mm | 21 mm | 100 % (worst 0 mm) |
| 20 deg down, walking | 3 mm (a swinging foot 41) | 30 mm | 100 % (14 mm) |
| 20 deg across, walking | 3 mm | 30 mm | 100 % (2 mm) |
| 20 deg across, standing | 2 mm | 0 mm | - |
| stair, 0.18 m risers, walking up | **235 mm** | **251 mm** | **14 % (182 mm)**: **not met** |
| deck rolling 5 deg each way every 8 s, standing | 0 mm | 0 mm | - |
| the deck, side-stepping | 0 mm | 32 mm | 100 % (8 mm) |

The stair: the gait does not choose its footholds, so a foot lands across a nosing, and the rear leg cannot reach two
risers down; what would meet it: foot placement from the world (the swing's landing point moved to the nearest tread,
the stride shortened or lengthened to it) and a stair gait. **What the program's world must give:** nothing new for
slopes and decks (`SoldierWorld::floor` is enough: four extra calls a foot a tick). For stairs, a request (to the
controller's owner, not built): `fn tread(&mut self, x: f64, z: f64, y: f64) -> Option<(f64, [f64; 2])>` (the step's
top and its front edge's direction near a point), so a swing can aim for a tread.

## 6. Cost (goal 6): `examples/posedump.rs cost` (release, one thread)

No allocation in `Poser::step` (tests/pose.rs: **0 allocations in 10,080 ticks**; first pass: several 63-element
vectors a tick). `Poser::step_dt(&View, &mut W, dt)`: every spring exact for its step; at 30 Hz against 360 Hz over
the tour the joints differ by 0.015 rad on average, 1.35 rad at worst (a foot at the moment it is planted).

| | First pass (its findings) | This pass (two runs, machine loaded: load average 10-13 from other agents) |
|---|---:|---:|
| one soldier's pose, a tick | 9.4 us | 6.9-8.3 us |
| 24 soldiers posed every tick (360 Hz) | (1.3 ms, estimated) | **1.18-1.35 ms a 60 Hz frame** |
| 200 soldiers at 30 Hz (step_dt, phases spread) | - | **0.93-0.97 ms** |
| 200 soldiers at 15 Hz | - | **0.42-0.55 ms** |

SOLDIER.md's budget is 1 ms CPU for 200: met at 15 Hz, at the edge at 30 Hz, on one thread. 24 near soldiers at
360 Hz are over it: the near tier should pose at 60-120 Hz (only the player needs 360), or run on threads (each
soldier's pose is independent). Not compared in one session with the first pass (rule 1 of the benchmark skill): the
first pass's number is its own.

## 7. The sheets (goal 7): `docs/ngc1980/evidence/native-soldier4/` (`native/tools/soldier/evidence4.sh`)

Blender (Cycles) renders of the crate's own pose (posedump), the rifle a box stand-in of the M16A1's measured size.
Upper row the first pass (its assets, its own tour), lower row this pass, unless named.

| Sheet | What it shows | What is still wrong |
|---|---|---|
| `01-posture-stand-first-vs-new` | at the ready: front, side, three-quarter, above | the support hand still palm-up under the handguard at the ready; the muzzle low across the body reads nearly vertical from the front; the left foot's stagger (29 cm) may be more than a man stands with |
| `02-posture-aim-first-vs-new` | standing aimed | upright now, feet bladed, the head less canted; still a slight forward lean; **the support elbow out to his left** (175 mm off the bore's plane), seen from the front; the head low behind the sights |
| `03-posture-crouch-first-vs-new` | crouched at the ready: the squat becomes **a kneel** | the trailing foot lies on its instep rather than on tucked toes in some views; the rifle at low ready is held a little high on the chest |
| `04-posture-crouchaim-first-vs-new` | kneeling aimed | a rifleman's kneel; the support elbow floats above the left knee (the manual's supported kneel needs the eye at about 1.0 m, the controller's is 1.12); the right shoulder high (83 mm) |
| `05-posture-prone-first-vs-new` | prone aimed | the legs in, heels down, toes out (the first pass's feet were soles-up); the trunk bends 24 degrees to the side (the solver's way to the butt); the right shoulder 47 mm high |
| `06-walk-side-first-vs-new` | the walk, eight moments of a cycle | the stance knee straightens now; the rifle still moves only with the chest (no carry sway); the arms rigid |
| `07-run-side-first-vs-new` | the run | similar to the first pass (the run was the better clip); no rifle sway |
| `08-back-side-crouch-walks` | backward, sideways (front view), crouched walking | the side-step is wide and stiff (a slow capture stretched 1.4x); the crouched walk deep |
| `09-stand-to-knee-first-vs-new` | down to a knee, six moments | the drop now ends in a rifleman's kneel (the first pass: a squat); the right foot slides back along the ground to the kneel rather than being lifted; the rifle stays at the ready throughout (a man would bring it up as he settles) |
| `10-to-prone-first-vs-new` | knee to prone | through both knees; **the muzzle goes into the ground** at the knees key (the rifle held against the pitched chest; turning it back broke the arms' reach: tried 0.2-0.6, reverted); the legs slide back rather than kick back |
| `11-up-and-walk-off-first-vs-new` | prone to standing, then walking off (third row) | up through the knees and a lunge; the muzzle into the ground again at the knees; the walk-off fine |
| `12-lean-left-right` | aimed, full left and full right, front and back | the left lean is small and lifts him, the right drops and bends at the hips (section 4) |
| `13-slope-and-stair` | walking up 20 degrees; walking up the stair | the slope reads; on the stair the feet do not choose treads (a foot across a nosing, a heel in a riser) |
| `14-hands-first-vs-new` | aimed: the support hand from his left, the firing hand from his right | the fingers wrap the right side of the handguard and the front of the grip now; at this resolution the change is small; the box rifle hides the grip's real shape |

**In the program** (`native/tools/soldier4-shots.sh LOGDIR`, `NGC_DEST=NGC-1980-soldier4`, through win-run.sh's lock and
idle-keyboard wait): the line-up front and side, the aim from close, the drill square from the side at six moments,
the drill at 30 m and 100 m. **Started in the background at the end; see the report for whether they came back.**

## 8. For those who follow (goal 8)

**Job 3 (the weapon in the hands, true first person).** What `Poser` gives: `eyes()` (the eyeballs' midpoint and the
right eye), `weapon()` (the rifle on the aim ray from the right eye in ADS, held by the tables otherwise),
`set_hand_target(side, Some((rotation, palm point)), weight)` for reloads (unchanged), `palms()` / `grips()`. What
it must not touch: the tables' torsos (solved against the M16A1's anchors: a new weapon needs its anchors in
`poses.py` and a motion.py rerun), the stance keys (their eye heights are the controller's), the feet. What it must
decide: the camera. Measured here: the drawn eye departs from the controller's by up to 22.6 mm a frame in the drill
and 41 in a sprint's start (section 4) and sits 17-19 cm right of it when aimed standing or prone (the bladed stance:
the right eye behind the sights). Recommended: the camera at the controller's eye, offset by the drawn right eye's
departure **low-passed** (about 0.15 s) when in the sights, so the sight picture is exact and the stride's motion is
out of it; then A4's eye test (tests/pose.rs) measures what the camera does.

**Job 7 (the crowd).** `Poser::step_dt(view, world, dt)` (no allocation), `skin_matrices(Tier::Mid | Far)`. Measured
cost above: 200 at 15 Hz 0.4-0.55 ms on one thread. Each soldier's `Poser` is independent (a `Vec<Poser>` can be
stepped on threads). Not built: an interpolation between two posed steps for drawing at 60 Hz from a 15 Hz pose (slerp
of the locals, or of the skin matrices' rotations).

## Requests

- **The body's next pass:** a chin strap that can be tucked (or a joint for it) so the pose can keep it off the
  stock; a `helmet` joint (the first pass's R1, still open); the biacromial (+12 % on ANSUR) narrower: the support
  elbow cannot get under the rifle with the shoulders this wide.
- **The controller's owner:** none required. Noted: the controller's stance times are faster than a man (a trained
  man needs ~0.5 s to a knee, 1.5-2 s up from prone; the controller 0.28 and 1.10); the pose follows them. For stairs,
  `SoldierWorld::tread` (section 5) when a stair gait is wanted.

## Native departures

- **The crouch is a kneel when still** (the JS and the first pass: a squat); the crouched walk stays a low walk.
- **Stance changes run through keyed postures** (stand, kneel, both knees, prone) driven by the controller's eye
  height, not a blend of two poses; the body is carried with the controller's eye through them.
- **Backward and sideways gaits from their own captures** (100STYLE BW / BR / SW / SR), not the forward clips reversed
  or turned; the sideways gaits at 180 / 218 steps a minute (the drill's quick time is a forward cadence).
- **The standing stance is bladed** (a facing movement to the firing side, FM 23-9) at the ready and aimed.
- **The sprint carries the rifle low**, not at port arms.

## Improvements

Made beyond the brief: the knee-floor bug found and fixed (the 0.985 reach); the foot roll (ball and heel) in the
retarget; the pendulum pelvis; phase alignment of the keyed loops; the released foot starts from where it was drawn
(a planted foot the leg could not reach whipped the leg at 30 rad/s on release); re-steps one foot at a time; the legs'
own gait no longer trips the inertialization; the feet unlocked while rising off a knee; `posemeasure` (postures,
gaits, `trace`, `joint`, `lean`, `slope`) for whoever follows; the program's `--show marine2-drill`.

Seen and not done (what each would take):
- **The eye's path for a camera**: a low-passed departure or a head-stabilising layer (job 3, an hour or two).
- **The lean as a head target**, IK through the spine (half a day).
- **The muzzle into the ground at the knees key**: a keyed rifle path for the stance change (the rifle lifted as the
  trunk pitches, the support arm's elbow kept on one side), half a day.
- **The support elbow under the rifle**: with the shoulders narrowed (the body job) or a pole per posture solved with
  the torso in motion.py (an hour).
- **Starts and stops as keyed clips** (a first step with a push, a settling step), half a day; or captures if found.
- **A stair gait with footholds** (section 5), a day.
- **The rifle's own sway** against the chest in a gait (a spring on the rifle frame driven by the chest's
  acceleration), an hour.
- **A prone crawl** (prone moving slides: no clip), keyed, half a day.
- **The near tier's pose rate** (60-120 Hz) and threads for the crowd (job 7).

## What I did not verify

- Anything in the program unless the background runs below came back (the report says which).
- The 1974 FM 23-9 (the edition of 1980): the 1989 edition was read; its cover not seen as an image.
- The fingers' wrap at the real M16A1's shapes (a box stand-in in the renders; the grip and handguard as cylinders).
- The aim at the pitch range's ends in pictures (only the hands' numbers over the tour).
- The first pass's costs re-measured in this session (its own number is quoted).
- Leaning while prone or crouched, and stance changes while moving, beyond the tour's numbers.
