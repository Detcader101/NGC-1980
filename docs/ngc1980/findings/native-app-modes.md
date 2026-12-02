# Findings: ngc/native-appmodes1 (a game mode on screen: `native/app/ngc-app`, `--mode`)

Brief: `docs/ngc1980/native-briefs/app-modes1.md` (after `common.md`). Program work, not a port: the crate it attaches
(`ngc-modes`) is a native feature; everything here is a native departure from the JS (which has one ruleset).

### State (rewritten at every commit)
- **Done, all six goals proven by runs** (build 97ea8697 / 476c78df; "What the runs showed"; evidence 10 PNGs): 1 and
  3 m1 (the man on foot takes ALPHA alone in 31 s), 2 m8 / m9 / m10 (rings, pillar, labels, HUD), 4 m3 / m4 (the spawn
  panel; stood up on the carrier's deck), 5 m5 (fail_at_step) and m7 (the kill table, radii, island, tracers), 6 m6
  (without `--war`) and m11 (restart within a war). Code: modes.rs; marked blocks in war.rs, warfoot.rs, warfire.rs,
  foot.rs, main.rs. clippy for Windows and fmt clean at every commit.
- Nothing running, nothing uncommitted. Scripts: `scratchpad/appmodes1/{runs.sh, list1-3.txt}` (runs.sh: one run a
  line `name|env|args`; stdin from /dev/null, or the game eats the list).
- Next (none in the brief): "Seen, not done" in Improvements; "What was not verified".
- Do not trip over: the mode is a non-send `modes::Modes` (only with a war); `frame` is exclusive; a restart
  (`WarHost::restart`) needs the ground table kept at the first start (false until the bake is there).
- **Requests, ngc-modes** (the crate's `join` still uses the stand-ins; modes.rs `Modes::apply` does this itself):
  `pub fn apply_thread(war: &WarThread, cmds: &[Command]) -> bool` to send `SendDrone` / `SendEscort` with
  `war.order_free(..)` (R7) and `End { winner, why }` with `war.end(if winner == 1 { "win" } else if winner == 2 {
  "lose" } else { "draw" }, why)` (R3); `pub fn attach_thread(def: ModeDef, war: &WarThread)` to lock every mirrored
  zone's island (`war.set_owner_lock(isl, true)` when `def.mirror == Mirror::Hold`: R1); `pub fn attach_sim(def,
  sim: &Sim)` to fill the first intake's `kill_rows` from `sim.kills()` (the program seeds `kills_seen` today);
  `pub fn ModeState::objectives(&self) -> [Option<usize>; 2]` (each side's next zone's island for
  `WarThread::set_objective`: R2). **ngc-sim**: nothing.

## How the mode is held (modes.rs)

- **Named**: `--mode advance|hold|skirmish|campaign` (implies `--war 4` when no war is named); with `--war` and no
  mode, the campaign (no zones, no orders, no command ever: only its score and the spawn choice). `modes::init`
  (Startup, after the war's drawing) puts a non-send `Modes` beside `war::WarHost` and builds the HUD's nodes (also
  without a war: the test menu can start one).
- **Attached** (`modes::frame`, exclusive, each frame after the man on foot's frame and before `war::launch`): the
  first frame the war has a snapshot, `ngc_modes::attach_thread(builtin::mode(name), war)`; its answer (resolved on
  the war's thread a frame or two later) taken with `try_take`. At the answer the mode's `kills_seen` is seeded from
  the snapshot's kill table (what the war lost before the match is not the match's: `attach_sim`'s first intake has
  no kill table), its commands applied, and with `mirror: hold` every zone's island locked to the war's own capture
  (`WarThread::set_owner_lock`, R1).
- **Stepped** once per new snapshot (`Frame::events.first <= last` and a new `steps`): `Intake::from_frame(&now,
  &events, Some(PlayerAt { side: 1, pos, how }))` with `how` from the war's player (`foot` Foot, `ground` Vehicle,
  `air` landed Landed, else Flying; none while he is dead or the free camera has no craft), and `kill_rows` from
  `Snapshot::kills` (the modes' findings' R5 line); `ModeState::step`; the commands through the war's own calls
  (`Modes::apply`: `set_owner`; `SendDrone` / `SendEscort` as `order_free` (R7), their answers into the feed; `End`
  as `WarThread::end("win" | "lose" | "draw", why)` (R3)); then each side's objective, its next zone's island
  (`next_zone(side)`), sent with `set_objective` when it changes (R2). The mode's new feed lines (`take_feed`) go
  into the war's feed (`WarHost::mode_say`): green the TASK FORCE's news, red the RUNAWAY's, amber nobody's.
- **Drawn** (`modes::draw`, after `frame`): each zone, built once at the attach, three meshes in world coordinates
  over the ground's own height (`SimZone::exact` at each of 128 vertices, lifted 0.45 m, depth bias 16): a band
  1.4 m wide at the zone's radius in the holder's colour, a curtain of light 3.2 m high on its outer edge (22 %
  opacity), and inside them an arc (2.6 m wide) filled to `|bal|` of the circle in the colour of the side pushing it
  (or the side its balance leans to), redrawn only when it moves by a segment (1/128); while contested the arc and
  the curtain pulse amber (6 rad/s). A zone the chain locks for the player is grey. The material is the war's
  tracers' kind (`model_material_of` of a `Basic` transparent two-sided `ngc_geo::Material`), its colour set in
  place. Over each zone (14 m up, projected to the screen each frame) its letter, its island, the distance and
  CONTESTED / LOCKED / YOU ARE IN IT; on the HUD (top centre) the row of zone marks in their holders' colours (the
  next one for the TASK FORCE bracketed, a contested one blinking amber), `ModeState::score_line()` (the scores and
  the clock; the hold clocks in hold), a capture bar while the player is inside a zone (`ALPHA (FORGE) [#####-----]
  54 % TASK FORCE - TAKING / LOSING / CONTESTED / LOCKED / HELD`), and the outcome as a banner. `NGC_MODE_DRAW=0`
  hides the rings (the other half of a cost pair).
- **The spawn choice**: the man on foot dead (foot.js `F.exists && !F.alive`: `FootGame::mode_dead`) or the UH-1H
  lost (`Flight::alive` false while in her): a feed line "YOU WERE KILLED - <why> - LAST HIT: <the war's last hit on
  him within 10 s>", and a panel (the pause menu's look) with `ModeState::spawn_points(1)` in the definition's order
  (base, carrier, forward zones held; shut ones with their countdown; the distance from the camera), 1 - 9 or Up /
  Down and Enter to choose, the wait from `respawn_at(1, died)`; at the end of the wait with a point chosen he stands
  up on foot there (`FootLink::enter`; `Active::Foot` when he was in the UH-1H): the TASK FORCE's base beside the
  Marine by its pad (where `--foot` starts), the carrier on the ALBATROSS's flight deck where `--foot --deck` starts
  (her pose now), a forward zone 4 m off its pad facing the next zone. A definition with `choose: false` takes the
  first open point.
- **Test hooks**: `--mode-at <letter>` (on foot: put 3 m off the zone's centre once the mode is attached; in the
  UH-1H: put on the first of sixteen bearings 300 m from the zone, from the TASK FORCE's base round, that is land,
  facing it); `--mode-die s` (the man on foot killed, foot.js `F.kill`, at s s of the match). A scripted choice:
  `--press <frame>:Digit2`.
- **Chosen without a command line** (goal 6): the test menu's page (F9, Tab twice; or Escape, "test menu") has a
  "MODE" group: ADVANCE, HOLD THE HILL, SKIRMISH, CAMPAIGN. Enter restarts the war with that mode
  (`WarHost::restart`: the war's thread dropped, a new one of the same seed on the ground table kept from the first
  start, no warp) or, when the program was started without `--war`, starts it (`war::prebake`, `war::init` and the
  war's drawing systems' startup run once there and then); the old mode's rings and labels are taken down and the
  new mode attaches at the new war's first snapshot.

## What the runs showed

**m1-foot-zone** (goals 1 and 3; build f88f69e8; `--mode advance --war 4 --warp 5 --foot --mode-at A --frames
7200`, evidence `m1-foot-zone.png`): the mode attached at 7.0 s of war; the chain ALPHA (FORGE) (-800, 580), BRAVO
(CITADEL) (120, 10), CHARLIE (CINDER) (830, -640), DELTA (IRONHOLD) (1690, -1420), radius 80 m. The man put 3 m off
ALPHA's pad, standing (no script: a `--shot` run on foot without `--autowalk` gives no input). **His presence alone
moved the balance**: -1.00 at 1 s of the match, -0.06 at 15.1 s, neutralised at 16.0 s ("ALPHA (FORGE)
NEUTRALISED"), +0.88 at 29.2 s, **taken at 31.0 s** ("ALPHA (FORGE) TAKEN BY THE TASK FORCE"; the war's own line
"WE HAVE TAKEN FORGE": the mode's `set_owner`), its forward spawn open at 46.0 s ("FORWARD SPAWN OPEN AT ALPHA
(FORGE)") - the rule's 30 s for a take by one man (a margin of one), 15 s held before the spawn. Then BRAVO unlocked
(`locked [false, false]`), CHARLIE and DELTA still locked for the TASK FORCE. Score TASK FORCE 126 (take 100,
neutralised 25, held 1), the player's own 33. Applied: 5 `set_owner` (FORGE and CINDER handed to the RUNAWAY at the
attach, the take, ...), 4 owner locks (R1), 1 free order (R7: "SEA KNIGHT LAUNCHED - 13 MARINES FOR FORGE"), 3
objectives (R2). The war's own reaction: "RAIDER 301 ON CAT 1 - STRIKE ON THE GUNS AT FORGE". The kill table's
report line (goal 5): `blue: -; red: -` (nothing lost in the first 50 s). The HUD in the picture: the zone row `A
[B] C D` (A blue, the next one B bracketed red, C and D locked grey), `TASK FORCE 126 RUNAWAY 0 00:46`, the capture
bar `ALPHA (FORGE) [####################] 100 % TASK FORCE - HELD`, the feed's green "FORWARD SPAWN OPEN AT ALPHA
(FORGE)"; CHARLIE's and DELTA's labels at the right edge (cut there: since kept whole on the screen, 97ea8697). The
ring is not in this view (80 m off behind the hangar): `--mode-at` on foot now stands him 50 m out toward the shore
facing out (m1b). Frame 6.03 ms median, 7.31 p99. **The mode on the main thread: its step and spawn logic 8.6 us a
frame mean (101.8 worst), its drawing 12.0 us mean (607.6 worst: the frame the rings are built)**. The log: no
`wgsl`, `naga` (but the crate's compile line), `ERROR`, `Validation` or `panicked`.

**m1b-foot-ring** (build 97ea8697; `--mode-at A` now 50 m out from FORGE's pad toward its shore, facing out; 2400
frames; evidence `m1b-foot-ring.png`): inside ALPHA at (-800, 630), the bar `[#---] 6 % TASK FORCE - TAKING` (the
zone neutralised at 16 s: the feed's green line), the zone row `[A] B C D`. The zone's curtain (neutral: pale grey)
crosses the village street 30 m ahead as a translucent veil over the houses beyond: seen, but **it read as haze, not
as a line** - since de5ee04b it has a bright top edge in the band's colour, and since bed4328c a light pillar at the
centre (below). Frame 5.85 ms median.

**m2-huey-300** (97ea8697; `--mode advance --war 4 --warp 5 --mode-at A --autofly --cockpit --frames 900`; evidence
`m2-huey-300-before.png`): the UH-1H put at (-978, 822), 300 m from ALPHA (lifting, 6 m AGL at the picture). **Not
good enough, fixed in bed4328c and re-run as m8**: the RUNAWAY's red ring did not show from the seat at that height
(3.2 m of 22 % curtain at 220-380 m behind houses and grass), CHARLIE's and DELTA's labels (2.3 and 3.5 km off) piled
up on the horizon over ALPHA's, and the score line ran into the Huey's second HUD line (top left, as wide as 1070
px). Now: a light pillar 60 m tall at each zone's centre in the curtain's colour, the curtain 4.5 m at 30 %, the band
2 m; a label in full only for the zone he is in, the next one and those within 1.2 km (a far zone is its letter
alone), and a label that would lie on one already placed is left out; the mode's HUD in the top right corner.
**The cost pair** m2 / **m2b** (`NGC_MODE_DRAW=0`, the rings hidden, the same view): frame median **6.638 / 6.643
ms**, p99 7.82 / 8.29: the rings cost nothing measurable. On the main thread: the mode's step and spawn logic 7.5 us
a frame mean, its drawing (materials, arcs, labels, HUD) 12.2 us mean; the frame that builds the rings 0.6-1.1 ms
once (the worst).

**m3-spawn-panel** (goal 4; `--foot --mode-die 2 --frames 1200`; evidence `m3-spawn-panel.png`): killed at 2 s of
the match (8.9 s of war) by the test hook: the feed's red "YOU WERE KILLED - THE TEST HOOK (--mode-die)", the view
from outside (marine.js's death), and the panel: "CHOOSE WHERE TO DEPLOY (1 - 9, or Up / Down and Enter)", `> 1 HOME
ISLAND (0.0 km) open`, `2 CARRIER (0.8 km) open`, "READY IN 2 S" (the advance's 10 s wait).

**m4-spawn-carrier** (goal 4; the same with `--press 1500:Digit2 --frames 3600`; evidence `m4-spawn-carrier.png`):
the report: `scripted key: Digit2 at frame 1500`; "death 1 at 8.9 s of war (on foot)"; "spawn: chose CARRIER after
10.0 s (on foot); deployed at 18.9 s of war" (the choice made during the wait, the deployment at its end); **"the
player stood up at CARRIER at 18.9 s of war: asked (-1069.8, 8.1, 2182.8), his feet (-1069.8, 8.1, 2182.8)"**. The
picture: on the ALBATROSS's flight deck (`DECK | ON THE ALBATROSS`), facing aft, the M16A1 with 20 rounds (a fresh
Marine: marine.js's `needsFresh`), the deck crew and a Sea Knight on deck. Frame 5.66 ms median.

**m5-fail** (goal 5, the war's fail test on ngc-sim's hook; `WSLENV=NGC_WAR_FAIL_AT NGC_WAR_FAIL_AT=8 --war 4 --warp
5 --frames 900`): `NGC_WAR_FAIL_AT=8` is now `ThreadOptions::fail_at_step = 481` (the step that begins at 8 s; the
program's own call that panicked on the war's thread is gone). The log: the war's thread panicked at
`ngc-sim/src/thread.rs:729` (the hook: expected), then `ERROR ngc1980::war: war: the war's thread failed at 7.9 s of
war: the test hook: the war fails at step 481 ... (step 481, war time 8.00 s); the war stands still, the game goes
on`; the report's first war line **"war FAILED at 7.9 s of war (the war stood still from then, the game went on): the
test hook: the war fails at step 481 at crates/ngc-sim/src/thread.rs:729 (step 481, war time 8.00 s)"**; the feed's
red line; the 900 frames run to the end (5.98 ms median). With `--war` and no `--mode` the campaign attached
("CAMPAIGN: THE MATCH BEGINS"; it changes nothing).

**m6-menu** (goal 6, a mode without a command line; started **without `--war`**: `--foot --act 300:screen --press
400:Tab,450:Tab,500:ArrowUp x4,600:Enter --frames 3000`; evidence `m6-menu.png`): F9, Tab twice to the test menu
(21 entries: the controls' 17 and the four of the "MODE" group, last), Up four times from the top (it wraps to the
last: CAMPAIGN, SKIRMISH, HOLD, ADVANCE), Enter: the log's `test menu: ADVANCE: take the chain of bases in order
(restarts the war)`, five seconds later `modes: advance attached at 0.6 s of war` (the ground table baked on its
thread meanwhile); the feed "NEW WAR - MODE: ADVANCE", "ADVANCE: THE MATCH BEGINS", "MARINES TO FORGE: SEA KNIGHT
LAUNCHED - 13 MARINES FOR FORGE"; the report: "mode chosen from the test menu: advance (the war started)", the
chain, the score. The picture: on foot by the home pad with the zone row `[A] B C D` and the score line. **The cost
of choosing**: one frame of **1.29 s** (the frame max) while the war's drawing is built there and then (the islands'
24 kinds of structure, the twelve full soldiers: 0.7 s and 0.45 s at a normal start); the median 5.89 ms. Within a
running war (`WarHost::restart`) nothing is rebuilt: not measured (every run here was either).

**m7-tracers** (goal 5, the radii, the island, the tracers, the kill table; `WSLENV=NGC_ROUNDS NGC_ROUNDS=real --war
7 --warp 960 --cam 640,40,960,545,10,882 --war-cam battle --frames 900`, the war's third pass's FIGHT): the report's
lines: **"war kills (losses by side and cause): blue: 10 none, 7 sam, 2 flak, 1 aam; red: 19 ciws, 4 none, 2 bomb, 1
sam"** (the kill table); **"war hit tests on the snapshot (Snapshot::hit_test): units' own r: aircraft 2.0-2.0 m,
helicopters 2.2-7.5 m, ships none (no u.r); carrier's island (tower): carrier [10.5, 6.0, 17.0], carrier [10.5, 22.0,
13.0]"** (the radii the man on foot's rounds and the tanks' gunnery now test with: warfoot.rs guessed 6 m and 7 m, and
3.6 m for every aircraft and helicopter for his rounds; the war's 2.0 m aircraft are drones and Hornets at 2 m, its
helicopters 2.2 to 7.5 m; a ship's hull is a box, not a radius); **"rounds in flight with a ball 388, tracers among
them 388"**: in this fight every round of the war in flight is a tracer by the war's own rule (`rounds::is_tracer`:
one in five only for a belt with a mix read, the M60's and the M2's; the war's guns here are CIWS and flak, whose
balls carry no mix), so the filter hid nothing here: it is in place for the belts that have one. Frame 5.62 ms
median. With `--war` and no mode the campaign attached at 962 s and scored the air war's kills (TASK FORCE 30).

**After the readability fixes** (build 476c78df, everything above but the menu runs):
- **m8-huey-300** (evidence `m8-huey-300.png`, the same run as m2): from the UH-1H's seat 300 m off at 6 m AGL the
  RUNAWAY's red light pillar stands over FORGE among the village's houses, its label "A / FORGE 297 M" beside it,
  BRAVO a letter alone on the horizon, the zone row and the score in the top right clear of the Huey's lines. The ring
  itself is behind the houses from that height. **Cost pair m8 / m8b (`NGC_MODE_DRAW=0`)**: 6.656 / 6.473 ms median,
  p99 7.83 / 7.83 (the pillars' see-through fill: at most 0.18 ms, at the spread between two runs of one view); on
  the main thread 7.8 us (step) + 11.8 us (drawing) a frame mean; 28 entities for four zones.
- **m9-above** (`--cam -700,140,780,-800,0,580`, the free camera 140 m up 220 m off; evidence `m9-above.png`): **the
  ring on the ground** round FORGE's pad and village, in the RUNAWAY's red: the band with its curtain and bright
  edge, following the ground over the road and between the houses; the pillar from the pad; the label over it; BRAVO's
  label "B / CITADEL 1132 M / LOCKED" grey to the right. Frame 6.06 ms median.
- **m10-foot-ring** (the same as m1b; evidence `m10-foot-ring.png`): the neutral ring 30 m ahead across the village
  street now reads as a line (the bright edge at 4.5 m) over its pale curtain; the bar `[----] 1 % TASK FORCE -
  TAKING` in the top right. Frame 5.59 ms median.
- **m11-restart** (goal 6 within a running war; `--mode advance --war 4 --warp 5 --foot`, F9, Tab twice, Up three
  times, Enter; evidence `m11-restart.png`): advance attached at 7.0 s, then `test menu: HOLD THE HILL ...`, **"hold
  attached at 0.0 s of war"** half a second later (the new war from its start on the kept table), the feed "NEW WAR -
  MODE: HOLD", "HOLD THE HILL: THE MATCH BEGINS", "MARINES TO SANDBAR: SEA KNIGHT LAUNCHED" (a free order: R7);
  the report "mode chosen from the test menu: hold (the war restarted)", THE HILL at (370, 355) r 60, the score line
  with `HOLD 0 / 0`, the advance's four rings taken down (1 zone, 7 entities). The HUD `[HILL]`. The restart's worst
  frame 22.3 ms (median 5.79).

## Every line changed in shared files
- `main.rs`: the header's three options; `mod modes;`; `Args::{mode, mode_at, mode_die}` and their defaults; three
  arms in the argument match (`--mode` sets `--war 4` when none); `modes::entries(&mut app)` after the built-in test
  entries; `modes::init` (Startup, after `warmachines::init`); `modes::frame` / `modes::draw` (Update, after
  `foot::frame` and `war::feed`, before `war::launch`); `Option<NonSend<modes::Modes>>` in `bench`'s tuple and its
  summary in the report (all marked appmodes1).
- `war.rs`: the module doc's sentence on `NGC_WAR_FAIL_AT`; `WarHost::grid` (the kept table) in place of `fail_at` /
  `fail_sent`; `start` keeps a copy of the table; `init` sets `ThreadOptions::fail_at_step` from `NGC_WAR_FAIL_AT`
  (the old `fail_now` call and its block in `step` removed); a marked `impl WarHost` (`thread`, `frame_ref`,
  `has_failed`, `mode_say`, `restart`); two report lines in `summary` (the kill table; the hit tests' radii, the
  carrier's island, the tracers).
- `warfoot.rs`: the ray's aircraft and helicopter sphere `u.r.min(4.5) * 0.8` (was 3.6 m); `hit_test` is
  `Snapshot::hit_test` (its own copy with radii by class and no island removed, `unit_r` with it); the module doc's
  line.
- `warfire.rs`: one marked block (`if !r.tracer { continue; }`) in the real-rounds streak test only.
- `foot.rs`: a marked `impl FootGame` at the end (`mode_dead`, `mode_kill`, `mode_deck_spot`).
- `Cargo.toml` (ngc-app): `ngc-modes.workspace = true` (the workspace already had it); `Cargo.lock` with it.
- Not touched: the crates, `look.rs`, the shaders, `fxdraw.rs`, `model.rs` (only called), `testui.rs` (entries only,
  through its `entry`), `footauto.rs` / `footplayer.rs` (nothing was needed: a `--shot` run on foot without a script
  stands still), the craft files (`HueyHost::put_at` only called).

## Native departures
Everything here is one (the JS has one ruleset). The nearest to the JS's game: `--war` without `--mode` (the
campaign: no command ever, the war's own end), with one difference: **a death offers the spawn choice in every war**
(the campaign's points: carrier, base), where the JS's man on foot stays dead until the player changes craft; without
`--war` there is no mode and no spawn choice. Others a reader may not expect:
- The mode's commands go through the war's sim5 calls, not the crate's stand-ins: orders are free (R7), mirrored
  zones' islands are locked to the war's own capture (R1), each side's commander is given its next zone (R2), the
  match's end ends the war (R3: `WarThread::end`; the world stops, as at the war's own end).
- The zone's colours: the TASK FORCE blue, the RUNAWAY red, nobody pale grey, contested amber (pulsing), locked grey.
- `NGC_WAR_FAIL_AT=<s>` fails the step that begins at s s (ngc-sim's hook) instead of a call made once the war's time
  passed s: the same proof, one step's difference.
- The man on foot's rounds test the war's own radii (warfoot.rs's 3.6 m for every aircraft is gone) and the tanks'
  gunnery the war's own `hitTest` on the snapshot (the carrier's island now hit).

## Improvements
Made: a game mode can be played and seen (rings with a progress arc, a light pillar, labels, the HUD row, the score,
the capture bar, the banner); the man on foot counts in a zone and takes it alone in 30 s; a death leads to a spawn
choice and a deployment (on the carrier's deck with a fresh kit: m4) instead of a dead man forever; a mode from the
test menu, with or without a war at the start; the war's sim5 handles used where the crate still has stand-ins; the
tanks' and the man's hits on the war's own shapes.
Seen, not done (a sentence each on what it would take):
- **Starting a war from the menu without `--war` stalls one frame 1.3 s** (m6): the war's drawing built there and
  then; a "STARTING THE WAR" banner for that frame, or the drawing systems' builds spread over frames as they are at a
  normal start (warland's `prebuilt` and warground's `init_full` are the 1.2 s).
- **The Huey's pilot sees the ring only from above** (m8: behind houses at 6 m AGL): the pillar carries it; a ring
  drawn without the depth test beyond 150 m (a second material) would show it through the village.
- **The neutral colour reads as haze on a bright day** (m1b, m10): a warmer white or a dashed band for nobody's zone.
- **A label of a zone near the screen's top can sit under the HUD** (m9: D under the score line): place labels below
  the HUD's box.
- **The spawn choice on a map**: the points as marks on the island map (none exists in the program yet), with their
  countdown; today a list with distances.
- **Passengers** (`Intake::passengers`): the UH-1H's landed and lost troops (`land_troops`, `troops_lost`) are not
  handed to the mode yet: a line in modes.rs once hueyworld.rs says what the war answered.
- **A jet or vehicle lost** leads to the craft's own flow (the jets back to the UH-1H), not to the spawn choice; the
  same detection as the UH-1H's (`JetGame` and the vehicles' wrecks) would bring them in.
- **The spawn choice's hit cause**: only the test hook's death was seen; a death by the war's fire gives "LAST HIT:
  <why>" from `PlayerHurt::why` (not yet seen in a run).
- **The war's belts**: the tracer filter hides nothing in the fights seen (every war round in flight is a tracer by
  the war's rule: its CIWS and flak carry no belt mix); it matters once the war's M60s and M2s fire on real rounds.

## What was not verified
- A death by the war's own fire (only the test hook's), a UH-1H lost (the code path: `Flight::alive`), and a forward
  spawn chosen (only HOME ISLAND's and the carrier's points were offered in the runs; ALPHA's opened in m1, no death
  there).
- A whole match to its outcome on screen (the banner: not seen; the outcome's end of the war through `WarThread::end`:
  not reached in any run), skirmish's and the campaign's HUD with a score (m7 has the campaign's 30 points in the
  report only), the hold clock running.
- Two restarts in one run; a restart while dead on foot.
