# Findings: ngc/native-modes1 and ngc/native-modes2 (game modes as rulesets over the war's world: crate `ngc-modes`)

Brief: `docs/ngc1980/native-briefs/modes1.md` after `common.md`. Not a port: the whole file is a native departure (the
JS game has one ruleset, the war itself). Scratch: the scratchpad's `modes1/` (`runs.sh`: the matches; `runs/`: their
outputs).

### State (rewritten at every commit)
- **modes2 is done** (ngc/native-modes2 from ngc/native d360d90e; brief `native-briefs/modes2.md`; "Second pass" at
  the end of this file): goal 1 (c5f3afbd: `join` on sim5's calls, the kill table as the intake, the owner lock),
  goal 2 (the stall's cause and cure; the matches v4-v18; "The balance": advance 6 / 4, hold 3 / 7, skirmish 10 / 0),
  goal 3 (429b587f: `MatchRecord`), goal 4 (29db5534: the commander's seat, requests R8-R12). Tests: 21 passed; the
  campaign's digest 863c0c7dd4bb8aea unchanged.
- Nothing running, nothing uncommitted. Scratch (gone at a reboot; every result is in this file): the scratchpad's
  `modes2/` (`runs.sh`, `sum.sh`, `queue*.sh`, `defs/*.json` every definition tried, `runs/` the outputs).
- Next: the program's change ("What the program must change"); R9 in ngc-sim (then the RUNAWAY's waves flown in);
  "Seen, not done" in "Improvements (second pass)".
- Do not trip over: **the program (`native/app/ngc-app/src/modes.rs`) does not compile against this crate until it
  makes that change** (`Command` has new variants and is `non_exhaustive`).

## What a ruleset can read and do to the war today (goal 1)

| | What | Where (ngc-sim on ngc/native 2034579c) | Enough for a mode? |
|---|---|---|---|
| read | the war's time, steps, `over` | `Snapshot::{time, steps, over}` | yes |
| read | islands: index, name, kind (`hq`, `fortress`, `fuel`, `factory`, `radar`), owner, the war's capture (`cap`: side, t), centre, radius, pad (x, z, h, r) | `Snapshot::islands` (`snap::Island`) | yes: the chain and the zones' places |
| read | men on foot by side and place: the ground war's Marines (`alive`, `able`, `at`), the people's pool's figures (`Squad::figs`: pos, `st`, `gw`, `visible`) | `Snapshot::{marines, squads}` | yes (only the men the war simulates: the ground war's men exist at its battles) |
| read | ground vehicles (RUNAWAY machines: alive, pos) | `Snapshot::machines` | yes |
| read | aircraft on the ground or in flight (`UnitClass`, `UnitState::Landed`) | `Snapshot::units` | yes |
| read | carriers (for a carrier spawn) | `Snapshot::units` (ty `carrier`) | yes |
| read | the terrain's height (the hill) | `Sim::terrain_h` (on the war's thread: `WarThread::call`) | yes, at attach |
| read | losses: war units lost (id, ty, kind, side, pos); the ground war's `kia` (id) / `destroyed` (id, side), `rtd` (a wounded man back on his feet) | `Batch::{lost, ground}` | losses yes; **who and how: no** (stand-in: the other side, cause `?`) |
| read | losses by cause and killer side: the kill table (`KillKey { side, what, cause, by }` -> n, cumulative) | **ngc/native-sim5** `Snapshot::kills` (not on ngc/native yet) | yes once merged: the score's source (`Intake::kill_rows`) |
| read | passengers landed / lost by the player's craft | `Sim::{land_troops, troops_lost}` (the program calls them: it knows the count) | yes, the program passes them in (`Intake::passengers`) |
| do | an island changes hands | `Sim::set_owner(isl, side, how)` / `WarThread::set_owner` | yes (the war's consequences follow: guns of the other side knocked out, the RUNAWAY's AA brought; IRONHOLD to side 1 ends the war "win") |
| do | the TASK FORCE sends Marines / a CAP to an island | `Sim::order(Order::{SendDrone, SendEscort})` | yes, for side 1 only |
| do | stop the war | `WarThread::pause(true)`; a loop stops stepping | stand-in for an end (R3) |
| missing | the war keeps an island's owner as the mode says (no capture by landing, no retake) | none | **R1** |
| missing | the RUNAWAY's commander sends troops to / defends an island the mode names | none | **R2** |
| missing | the war ends with the mode's result | none (`War::end` runs only from the war's own checks) | **R3** |
| missing | the player's own kills named as his | sim5's cause `"player"` covers `Sim::damage` / `blast` only | **R4** |

## Requests for ngc-sim (exact signatures; the mode is built against the stand-ins named)

- **R1** `Sim::set_owner_lock(&mut self, isl: usize, lock: bool)` and `WarThread::set_owner_lock(&self, isl: usize,
  lock: bool)`; `snap::Island::locked: bool`. While locked, the war's own capture (war.rs's landing cap timer) does not
  change the island's owner; `set_owner` still does. Stand-in: `Mirror::Hold`: the mode sees the war's owner differ
  from its holder and sends `SetOwner` again, at most every `ASSERT_EVERY` (2 s) a zone. Its cost in the war: each
  re-assert after a war capture is a real `set_owner` (guns knocked out, an AA built for the RUNAWAY).
- **R2** `Sim::set_objective(&mut self, side: u8, isl: Option<usize>)` and `WarThread::set_objective(&self, side: u8,
  isl: Option<usize>)`: the side's commander sends its next reinforcements (troops, the ground war's battle) to `isl`
  before its own choice; defends it when it owns it. Without it the RUNAWAY does not fight for the chain in order and
  only the TASK FORCE can be sent (`SendDrone`, which the mode orders at the attackers' next zone every 300 s).
- **R3** `Sim::end(&mut self, result: &str, why: &str)` and `WarThread::end(&self, result: &str, why: &str)`: war.js
  `W.end` from outside (`over()` says it; the thread stops stepping as at a war's own end). Stand-in: `Command::End`:
  `apply_thread` pauses the war; a loop stops.
- **R4** In the kill table (sim5), the cause `"player"` also for a loss whose last hit was the player's own round
  (`Player::fired`'s shots, `Sim::foot_round_hit`), so the man's kill points are his.
- **R5** (the orchestrator) merge sim5's `Snapshot::kills`; then a program fills the intake in one line:
  `i.kill_rows = Some(f.now.kills.rows.iter().map(|(k, n)| KillRow { side: k.side, what: k.what.clone(), cause:
  k.cause.clone(), by: k.by, n: *n }).collect());` (the mode diffs the cumulative table itself; what was lost before
  the match is not scored).
- **R7** (from the matches) `Order::SendDrone` paid from the store fails with NOT ENOUGH MATERIEL after the first in
  every advance match: `Sim::order_free(&mut self, o: Order) -> String` (and `WarThread::order_free`), the same order
  without its cost (a match's reinforcements are the ruleset's, not the economy's); or, better, R2.
- **R6** (a wish, for AI respawns at forward spawns) `Sim::add_squad(&mut self, side: u8, at: [f64; 3], men: u32) ->
  u64`: a squad of the side put down at a point (the people's pool / the ground war), as the player's landings are.

## The design as built

**Layers.** `def` (`ModeDef`, read from JSON with `serde_json::Value` readers: serde is not a workspace dependency)
-> `resolve` (places made coordinates from the world: the islands of a snapshot, the terrain's height) -> `state`
(`ModeState`, stepped from `Intake`s only) -> `join` (`Command`s applied to a `Sim` or a `WarThread`). `intake`
builds an `Intake` from a snapshot and its events (`Intake::from_frame`), or a test builds one by hand.

**`ModeDef`** `{ name, title, zones: Vec<ZoneDef>, chain: Option<ChainDef>, spawns: Vec<SpawnDef>, wins: Vec<Win>,
score: BTreeMap<String, Points { man, side }>, lives: Option<Lives { start: [f64; 2], cost: class -> n }>, orders:
Vec<OrderDef>, mirror: Mirror::{None, Push, Hold}, source: Value }`.
- `ZoneDef { name, place: Place::{Island(name), Point { x, z }, Hill(HillRule)}, radius, start: Start::{Neutral,
  Side(s), War}, rule: ZoneRule }`; `ZoneRule { take_s, margin_speeds, max_mult, empty: Empty::{Stay, Holder, Neutral},
  drift_s, foot, vehicle, landed }`.
- `ChainDef { attacker, max_leg, radius, lock, rule, names }` (its zones come after `zones`).
- `SpawnDef { side, points: Vec<SpawnAt::{Base, Carrier, Island(name), Forward}>, delay_s, open_after_s,
  closed_contested, choose }`.
- `Win::{Zone { side, zone: ZoneRef::{Last, Name} }, Hold { zone, limit, presence, decay: Decay::{Keep, Fall { rate },
  Reset} }, Score { limit }, Time { limit, then: OnTime::{Side(s), Score, Hold, Draw} }, Lives, War}`: the first met
  in the definition's order decides.
- `OrderDef { side: 1, on: OrderOn::Next, kind: OrderKind::{Drone, Escort}, every_s }`.
- In JSON a side is `1`, `2`, `"attacker"` or `"defender"`; points are `[man, side]`; every field but `name` has a
  default; an error names the field (`DefError("zones[0].rule: take_s and drift_s above 0, ...")`).

**The zone's rule.** Men inside (horizontal distance <= radius) are counted by side with the rule's weights: on foot
`foot`, a ground vehicle `vehicle`, a landed aircraft `landed`, an aircraft in flight never. The balance runs from -1
(side 2's) to +1 (side 1's). The side with more weight moves it toward its end at `2 / take_s` a second (a full take
from the other side lasts `take_s`, from neutral half), times the margin up to `max_mult` when `margin_speeds`; equal
weights hold it still (contested when both are inside); an empty zone stays, drifts to its holder's end, or drifts to
neutral (`2 / drift_s` a second). The holder loses it at 0 (`zone_neutralised`, scored to the side that pushed it there)
and a side takes it at its end (`zone_taken`). **The chain's lock**: a side may push chain zone k only if its neighbour
on its own side of the chain is its own (the attacker's first and the defender's last: always); a locked side's men
still contest (a winner who is locked moves nothing).

**`ModeState`** (all `pub`, plain data, `Send`, `PartialEq`): `def, t0, t, zones: Vec<ZoneState>, scores: [f64; 2],
player, lives: [f64; 2], hold: [f64; 2], tally: "<side> <event>" -> Tally { count, side, man }, log: Vec<ModeLine { t,
text, side }>, fed, outcome: Option<Outcome { winner, why, t }>, bases, carriers, islands, kills_seen, ty_class,
orders_last, commands`. `ZoneState { name, island, x, z, r, rule, chain, bal, holder, men: [f64; 2], locked: [bool;
2], contested, push, held_since, player_in, open: [bool; 2] }` (+ two private clocks). One step, in this order: the
clock; each zone (lock, count, balance, neutralised / taken with its feed line and `SetOwner`, the referee's re-assert,
`zone_held_s` while the holder has men in it); the hold clock of the first `hold` win; the forward spawns' opening
(feed "FORWARD SPAWN OPEN AT ..."); the losses (`lost:<class>` to the loser, the lives, `kill:<class>:<cause>` /
`kill:<class>` / `kill` to the killer side, `teamkill:<class>` / `teamkill` when the killer is the loser's own); saves
(`save`); passengers (`passenger_delivered`, `passenger_lost`); orders (to the side's `next_zone`, again every `every_s`);
the wins (`Command::End`). After the outcome a step does nothing.

**Save and read back**: `save() -> Value` (the definition's own JSON inside, every f64 as a JSON number: the
workspace's serde_json has `float_roundtrip`; infinities as null), `load(&Value) -> Result<ModeState, String>`.

## The three modes (and the campaign), `src/builtin.rs`

| mode | zones | spawns | wins | orders, mirror |
|---|---|---|---|---|
| **advance** | the chain (below), radius 80 m, take 30 s at a margin of one (x3 at most), an empty base drifts back to its holder in 120 s; foot 1, vehicle 2, landed 0 | attackers: base, carrier, forward (open after 15 s held, shut while contested); defenders: forward (their chain held from the start: open at once), carrier; 10 s | the attackers hold the last base; at 30 min the defenders; the war's own end | Marines (`SendDrone`) to the attackers' next base, again every 300 s; `mirror: hold` (the referee) |
| **hold** | the hill (below), radius 60 m, start neutral, take 20 s, an empty hill stays as it is | each side's base and carrier, 10 s | a side's hold clock (runs while it holds the hill with men on it; falls back at 0.5 s a second otherwise) to 300 s; at 20 min the longer clock (then the score); the war's end | Marines to the island nearest the hill that is not a cave (SANDBAR) when the TASK FORCE does not hold it, every 300 s; `mirror: none` |
| **skirmish** | none | base, carrier, 8 s | 250 points; at 20 min the higher score; the war's end | none |
| **campaign** | none | carrier, base | the war's own end | none: **no command ever** |

Score tables (man / side): `zone_taken` 20 / 100 (hold: 20 / 50), `zone_neutralised` 10 / 25 (hold 10 / 20),
`zone_held_s` 0.2 / 0.05 a second (hold: 1 / 1), `kill:infantry` 5 / 5, `kill:vehicle` 15 / 20, `kill:aircraft` 25 /
30, `kill:ship` 50 / 100, `kill:structure` and `kill:gun` 5 / 5, `teamkill` -20 / -10, `save` 10 / 5,
`passenger_delivered` 3 / 2 a man, `passenger_lost` -5 / -2 a man. Our own tuning: a base is worth twenty Marines,
a man brought in alive about half a kill, a teamkill costs four.

**How the chain is chosen (any seed).** From the islands of the war at the attach: the attacker's headquarters (the
island of kind `hq` it owns) to the defender's; over every island's pad, legs of at most `max_leg` (1600 m); the path
whose sum of squared leg lengths is least (Dijkstra; ties to the lower index): it prefers stepping stones to long legs
and stays near the line between the two headquarters. The attacker's headquarters is his base, every other island of
the path a zone at its pad, held by the defender. On our islands (the pads move with the seed; the sites do not):
HOME ISLAND -> **ALPHA (FORGE) -> BRAVO (CITADEL) -> CHARLIE (CINDER) -> DELTA (IRONHOLD)**, on the synthetic world and
on seed 4's war alike; the rule test moves every pad by up to 150 m eight ways and always gets a chain from HQ to HQ
with no leg over 1600 m. At the attach the mode hands the war's neutral FORGE and CINDER to the RUNAWAY (`set_owner`).

**How the hill is chosen.** On a grid of 25 m within 500 m of the midpoint of the two headquarters' pads: the point of
land at least 6 m high whose slope to its four neighbours 12.5 m away is at most 0.6, with the greatest `height -
0.05 x |distance to HOME ISLAND - distance to IRONHOLD|` (a hill, made fair: 100 m nearer one side costs 5 m of height);
the first of equals in the grid's order. Seed 4: **(370, 355), 20.6 m** (east of CITADEL).

## What the tests prove (`cargo test -j 4 -p ngc-modes`: 17)

tests/rules.rs (synthetic intakes on the world's sites, 0.02 s): the built-ins read and a bad definition names its
field; the chain (above, and under moved pads, and none when legs are too short); the hill (the grid point nearest a
bump's top without fairness, within 60 m with it; none on a sea); **the contested count** (2 v 2 still; 3 v 1 twice
the rate; a man outside the radius and one in flight count nothing; a vehicle counts 2; the take and its feed line; a
`stay` zone holds its balance empty); **the chain's lock** (no progress on BRAVO while ALPHA is the defender's; free once
taken; the defender's end never locked); **the hold clock** (runs 20 s in 20 s, falls back 5 s in 10 s empty, a
`reset` rule zeroes it, the limit wins with `Command::End`, nothing moves after); **a forward spawn's delay** (shut 14
s after the take, open at 15 s with its feed line, shut while contested; the defenders' chain open from the start;
`respawn_at`); **each score event once** (a cumulative kill table fed twice scores once, a third Marine once more; a
teamkill by the player costs him and his side; losses, saves, passengers without a table once each); a take scores
once and the player inside gets his part; **the referee** re-asserts an island the war disagrees on, at most every 2
s; advance won at DELTA and lost on time; lives spent; **determinism** (3,000 scripted intakes twice: equal states,
commands and saves) and **save and read back** (saved halfway as text, read back equal, run on to the same end as the
unbroken match); a match crosses threads (`ModeState`, `ModeDef`, `Intake`, `Command` are `Send`); every built-in mode ends with the war's end and its result.
tests/war.rs (two wars of seed 4, ~10 s): **the campaign changes nothing** (300 steps with the campaign attached and
stepped every step: no command, digest 863c0c7dd4bb8aea and the dice drawn equal to the bare war's); advance on the
war's own pads gives the same chain, hands FORGE and CINDER to the RUNAWAY and orders Marines to FORGE, the war steps on;
the hill on the war's terrain is land (20.6 m); a mode attached through `attach_thread` and stepped from a threaded
war's frames.

## The matches (goal 5)

`cargo run --release -j 4 -p ngc-modes --example match -- <mode> <seed> <minutes> [--squad]` (SIM MODE's war, the
telemetry off; the mode stepped after every war step from a snapshot taken for it). Release, `-j 4`, one at a time;
the machine otherwise idle but for other agents' builds. The first batch ran on 782ee83c's binary (advance had no
`war` win yet: a war that ends leaves the match without an outcome; the example stops there).

**advance, the AI alone** (30 min limit):
| seed | the timeline | the end | score (TF / RW) | war step | snapshot + intake | mode step mean / worst | mode / war |
|---|---|---|---|---|---|---|---|
| 4 | ALPHA neutralised 6:45.5, taken 6:50.5, its forward spawn open 7:05.5 | the war: OUR CARRIER WAS SUNK at 18:18 | 1519 / 595 | 250.7 us | 17.4 us | 2.11 / 100.8 us | 0.84 % |
| 21 | ALPHA 6:45.5 / 6:50.5 / 7:05.5 | carrier sunk 16:32 | 1204 / 535 | 215.0 | 15.1 | 1.81 / 56.6 | 0.84 % |
| 7 | ALPHA 6:43.4 / 6:48.4 / 7:03.4 | carrier sunk 20:22 | 1786 / 760 | 314.1 | 21.3 | 2.25 / 140.6 | 0.72 % |
| 13 | ALPHA 6:47.8 / 6:52.8 / 7:07.8; ALPHA contested 17:16.9 (its spawn shut, open again 17:23.4) | carrier sunk 20:32 | 1646 / 750 | 249.3 | 17.0 | 2.01 / 105.1 | 0.81 % |
| 42 | ALPHA 6:07.3 / 6:12.3 / 6:27.3 | carrier sunk 21:23 | 1901 / 845 | 268.0 | 19.2 | 2.16 / 56.9 | 0.81 % |
What it shows: the TASK FORCE's Marines (the mode's `SendDrone` at the start) take ALPHA in every seed at about 6:45
(the margin of three or more: half a take in 5 s); **no seed gets further**: BRAVO (CITADEL, a cave fortress) is never
reached by a man within 80 m of its pad; and every war ends at 16-21 min with the TASK FORCE's carrier sunk. The score
is nearly all the air war's kills (seed 4: 38 aircraft and 2 ships to the TASK FORCE). Whether the carrier's loss is the
war's own (SIM MODE) or the mode's doing (FORGE and CINDER handed to the RUNAWAY, an AA gun built on each) is what the
campaign runs below answer. **The mode's step: 1.8-2.3 us mean, under 1 % of the war's** (the worst steps, 57-141 us,
are the machine's: one in 66,000).

**hold, the AI alone** (20 min limit; the hill at (370, 355) on seed 4):
| seed | the timeline | the end | score (TF / RW) | war step | snapshot + intake | mode step mean / worst | mode / war |
|---|---|---|---|---|---|---|---|
| 4 | nobody on the hill | carrier sunk 16:24 | 810 / 655 | 239.0 us | 16.4 us | 1.12 / 136.2 us | 0.47 % |
| 21 | nobody | carrier sunk 18:22 | 960 / 835 | 290.9 | 18.5 | 1.19 / 54.2 | 0.41 % |
| 7 | nobody | carrier sunk 18:05 | 1320 / 885 | 294.9 | 19.5 | 1.21 / 71.3 | 0.41 % |
| 13 | nobody | carrier sunk 18:56 | 1130 / 1070 | 330.2 | 21.2 | 1.25 / 44.6 | 0.38 % |
| 42 | nobody | the run's 20 min end one step short of the limit (72,000 steps: 1199.98 s): no outcome printed; on time the rule gives the TASK FORCE (hold 0 / 0, then the score) | 1240 / 610 | 288.1 | 19.8 | 1.19 / 51.4 | 0.41 % |
What it shows: **no man of either side comes within 60 m of the hill in any seed**: the war's men exist where its
battles are (the islands' landings), and the Marines the mode orders go to an island, not to a point. A hill is only a
match for the AI once the war can be told to send its men to a point (R2 with a place, or the scripted / player squad).

**skirmish** (250 points or 20 min):
| seed | the end | score (TF / RW) | points by kills (TF; RW) | war step | snapshot + intake | mode step mean / worst | mode / war |
|---|---|---|---|---|---|---|---|
| 4 | TASK FORCE, score limit, 8:16.6 | 320 / 105 | 4 aircraft 120, 2 ships 200; 3 aircraft 90, 3 infantry 15 | 118.6 us | 9.9 us | 0.67 / 48.0 us | 0.57 % |
| 21 | TASK FORCE, 8:16.8 | 250 / 105 | 5 aircraft 150, ship 100; aircraft 90, infantry 15 | 123.8 | 10.2 | 0.69 / 66.8 | 0.56 % |
| 7 | TASK FORCE, 9:08.1 | 320 / 120 | aircraft 120, 2 ships 200; aircraft 120 | 117.3 | 9.7 | 0.63 / 14.6 | 0.54 % |
| 13 | TASK FORCE, 8:15.5 | 250 / 90 | aircraft 150, ship 100; aircraft 90 | 117.2 | 9.6 | 0.64 / 96.2 | 0.55 % |
| 42 | TASK FORCE, 8:17.1 | 290 / 90 | aircraft 90, 2 ships 200; aircraft 90 | 113.1 | 9.5 | 0.62 / 24.2 | 0.55 % |
What it shows: the war's own air and sea fight decides a skirmish within the same minute on every seed (the strike
wing sinks a ship at about 8:16 and a ship is 100 points, 40 % of the limit). A skirmish for a player wants ships worth
less, or the limit higher, or a table that counts only what the men on the ground do: a tuning, in the definition.
**campaign** seed 4 (20 min): **THE RUNAWAY WINS: OUR CARRIER WAS SUNK at 16:24.2** (the war's own end, through
the campaign's `war` win), score 810 / 655, mode step 0.81 us mean (0.34 % of the war's 241 us). The same end and the
same score as hold seed 4: **the carrier's loss is the war's own** (SIM MODE's war loses its carrier in 16-21 min
without any mode), and hold's orders changed nothing in it (see the second batch). Advance's war, which the mode does
change (FORGE and CINDER handed over, Marines sent), lasted longer on seed 4 (18:18).

**The second batch** (212bc518's binary: orders in the feed, the war's answers, `--trace`: every 60 s the men within
80 / 400 m of the TASK FORCE's next zone). advance seed 4: the same war as the first batch to the step (ALPHA 6:45.5 /
6:50.5, the end 18:18.7, 1519 / 595), now with **THE RUNAWAY WINS: OUR CARRIER WAS SUNK** (the `war` win). The orders:
MARINES ORDERED TO FORGE at 0:00 (answered at the attach: those are the Marines who take ALPHA at 6:45), again at 5:00,
then to CITADEL at 6:50, 11:50, 16:50; **every order after the first is answered NOT ENOUGH MATERIEL**: the TASK
FORCE's store cannot pay for a Sea Knight of Marines, so the mode's only lever on the war's AI is spent at once. The
trace: the war has 13-49 men of the TASK FORCE and 8-43 of the RUNAWAY on the ground over the match, **none within 400
m of CITADEL at any minute**. A chain match with the AI needs the war to move men itself (R2), or the mode's orders to
be free of the store (R7 below).
hold seed 4 again: MARINES ORDERED TO CITADEL (the island nearest the hill) at 0, 5, 10, 15 min: NOT ENOUGH MATERIEL
twice, then **"CAVE ISLANDS: STEAL THE POD FROM THE CAVE"**: the war refuses a drone to a cave island at all (so the
first order, at the attach, was refused too, and hold's war is the campaign's to the step: the same end at 16:24.2, the
same 810 / 655). The trace: 26-75 TASK FORCE and 0-34 RUNAWAY men on the ground, none within 400 m of the hill.
**campaign seed 21**: THE RUNAWAY WINS: OUR CARRIER WAS SUNK at 18:22.6, 960 / 835 (hold seed 21's end and score
exactly), mode step 0.83 us (0.30 %).
**Fixed after it** (in this crate): an order never goes to a cave island (`order_island` skips `hq` and `fortress`; a
point's order goes to the nearest island that is not a cave: the hill's is SANDBAR, 565 m off); a chain zone on a
cave island (BRAVO, DELTA) gets no order. Not rerun (the materiel answer stands either way).

**advance with the scripted squad** (four men, one the player, from HOME ISLAND to the TASK FORCE's next zone at 8
m/s, unseen by the war), every seed (4, 21, 7, 13, 42) **the same timeline to the tenth of a second**: ALPHA
neutralised 2:22.2, taken 2:27.2, its spawn open 2:42.2; BRAVO 4:37.3 / 4:42.3 / 4:57.3; CHARLIE 6:37.7 / 6:42.7 /
6:57.7; DELTA neutralised 9:02.8, taken 9:07.8: **THE TASK FORCE WINS: TASK FORCE HOLDS DELTA (IRONHOLD)** at 548 s.
Scores 944 / 240, 844 / 240, 724 / 240, 784 / 240, 754 / 270 (seed 4: 4 takes 400 + 4 neutralisations 100 + 16
passengers 32 to the side; the player 80 + 40 + 48 and his time held). Mode step 1.11-1.21 us mean (33-53 us worst),
1.0-1.1 % of a war step that is cheap this early (105-123 us). What it shows: the chain's rules, the lock, the forward
spawns, the passengers and the win work end to end on the war's own islands; and **no man of the RUNAWAY ever stands
within 80 m of a pad of its chain** (a margin of four never met a man: the takes are 5 s each half, the squad's walk
sets the pace). The defenders are the war's guns and aircraft, not men: R2 (and R6) are what turns it into a match.

The losses the stand-in cannot class (`kill:other:?`: war units that left the snapshot before the step's batch was
read, of a type not seen alive) score nothing.

## For the program's agents (goal 6)

**Attaching** (one call where the war is built, beside `WarThread::spawn`):
```rust
let war = WarThread::spawn(&opts, Some(grid), thread_opts);
let attach = ngc_modes::attach_thread(ngc_modes::builtin::mode("advance").unwrap(), &war); // or ModeDef::parse(file)
// each frame until it answers (the war must be built first):
if let Some(r) = attach.try_take() { let (mode, cmds) = r?; ngc_modes::apply_thread(&war, &cmds); /* keep mode */ }
```
The mode is resolved on the war's thread (its islands, its terrain) and handed back; it then **steps on the
program's thread** (it is `Send` and needs nothing of the war but the frame: a `Resource`):
```rust
if let Some(f) = war.frame() {
    let mut i = Intake::from_frame(&f.now, &f.events, Some(PlayerAt { side: 1, pos, how }));
    i.passengers.extend(landed_this_frame); // from land_troops / troops_lost answers
    let cmds = mode.step(&i);
    if ngc_modes::apply_thread(&war, &cmds) { /* the match is over: show the score screen */ }
}
```
`How` for the player: `Foot` on foot, `Vehicle` in a ground vehicle, `Landed` in an aircraft on the ground,
`Flying` in the air. A mode steps in about a microsecond (see the matches); a frame without a new snapshot need not step.
A held war (`Sim` in a loop): `attach_sim` and `apply`, the intake from `join::intake_of_sim`.

**What it draws** from `ModeState`: each zone's ring (`x, z, r`), its progress (`bal`: the fill `|bal|` in the colour of
its sign; `holder` the flag; `contested`; `locked[player side]` greys a base he may not take yet; `player_in` lights the
HUD's capture bar), `score_line()`, the feed's new lines (`take_feed()`: `ModeLine { t, text, side }`; colour by
`side` against the player's), the outcome (`outcome`), the hold clocks (`hold`) and lives (`lives`).
**A spawn screen** needs `spawn_points(side)` (`SpawnPoint { name, x, z, open, opens_in }`, in the definition's
order: a map with the points, shut ones grey with their countdown), `respawn_at(side, died)` minus the war time for the
wait, and `def.spawns[..].choose` (false: put him at the first open point). **A score screen**: `scores`, `player`,
`tally` (rows `"<side> <event>"` with count, side points and the player's), `clock()`, `def.title`.

**Every public item.** `def::{side_name, DefError, ModeDef::{parse, from_json}, ZoneDef, Place, HillRule, Start,
ZoneRule, Empty, ChainDef::defender, SpawnDef, SpawnAt, ZoneRef, Win, Decay, OnTime, Lives, Points, OrderDef, OrderOn,
OrderKind, Mirror}`; `intake::{IslandAt, How, Man, Class::{key, from_key}, Loss, KillRow, Save, Passengers, Intake::
from_frame, PlayerAt, class_of_what}`; `resolve::{Resolved, ResolveError, hq, chain_path, hill, LETTERS, zones}`;
`state::{ASSERT_EVERY, CONTEST_FEED_EVERY, ZoneState, SpawnPoint, ModeLine, Outcome, Tally, ModeState::{new, clock,
take_feed, zone_of, step, spawn_points, respawn_at, next_zone, score_line, save, load}}`; `join::{Command::{SetOwner,
SendDrone, SendEscort, End}, apply, apply_thread, batch_of, intake_of_sim, attach_sim, attach_thread}`;
`builtin::{ADVANCE, HOLD, SKIRMISH, CAMPAIGN, NAMES, mode}`; re-exported at the root: `ModeDef, side_name, How, Intake,
Man, PlayerAt, Command, apply, apply_thread, attach_sim, attach_thread, ModeLine, ModeState, Outcome, SpawnPoint,
ZoneState`.

## Native departures
The crate is one (the JS has no modes); nothing in any other crate is changed. To compare with the JS's war: the
`campaign` mode (no command, the same digest). Choices of this crate a reader may not expect:
- A neutralised zone is not mirrored to the war (`set_owner(isl, 0)` would print "ENEMY HAS TAKEN" and knock out
  every gun); the war keeps the last holder's owner until a side takes the zone.
- Only the first `hold` win keeps a clock (one hill); several hills want a clock per zone.
- Kills before R5: every loss credited to the other side, cause `?`; a teamkill cannot be seen.
- The scripted squad of the example is the mode's alone (the war does not see or shoot it).

## Improvements
Done: modes as data over the same world (four built-in, any JSON of one's own); a chain and a hill chosen by stated
rules that hold on any seed; the campaign gets a score (kills, saves, passengers) without changing the war; a referee;
forward spawns with a delay; save and read back.
Seen, not done (a sentence each on what it would take):
- R1-R3 and R7 in ngc-sim (above): small calls in the war's capture tick, its commander's target choice, `War::end`
  and the order's cost. **The matches' main finding**: with the AI alone no zone past the first is ever reached (no
  man of either side within 400 m of CITADEL or of the hill in twenty minutes), because the war's men exist only at its
  own landings and the mode's one lever (a paid drone) runs out of materiel at once; R2 is the one that matters.
- A chain that avoids cave fortresses (`"avoid_caves"`: the middle of the chain without `fortress` islands: HOME ->
  FORGE -> WELLSPRING -> CINDER -> IRONHOLD by the same rule) so that the war's landings can reach every base: a
  filter in `chain_path`, an hour with its test.
- A hill rule on an island (the search inside the nearest non-cave island's radius) so the war's landings fight on it:
  a parameter of `HillRule`.
- Skirmish's tuning: a ship is 40 % of the limit and the strike wing decides every seed at 8:16; ships at 25 and a
  limit of 400, or a table of the men's deeds only.
- The stand-in's unclassed losses (`kill:other:?`): fixed by the kill table (R5).
- The AI respawning at forward spawns (R6), so the defenders' and attackers' numbers follow the spawns.
- A co-operative mission ruleset: `Win::Destroy { island, kind }` over the structures in the snapshot (a radar, a
  battery), and objectives in a list: an afternoon in this crate.
- A ticket bleed (a side's lives fall while the other holds more zones): a `lives.bleed` parameter, an hour.
- The program's map, spawn and score screens (the controls agent's menu): drawing what goal 6 lists.

## Second pass (modes2)

Brief `native-briefs/modes2.md`. Branch ngc/native-modes2 from ngc/native d360d90e (ngc-sim with sim5's answers to
R1-R7 merged). Only `native/crates/ngc-modes` and this file are changed.

### Goal 1: `join` on the war's real calls, the stand-ins gone

**The four functions the program asked for** (native-app-modes.md's State block), as built:

| asked | built | why it differs |
|---|---|---|
| `apply_thread(war, cmds) -> bool` with `order_free` (R7) and `end` (R3) | the same signature: `SendDrone` / `SendEscort` as `war.order_free(..)`, `End { winner, why }` as `war.end(war_result(winner), why)` (`"win"` / `"lose"` / `"draw"`, the TASK FORCE's side), and the new commands below. **Plus `apply_thread_answers(war, cmds) -> (bool, Vec<(Command, Answer<String>)>)`**: the orders' answers beside their orders (the program feeds them to its feed today) | - |
| `attach_thread(def, war)` to lock every mirrored zone's island (R1) | the same signature; **the locks are commands** of the attach: `ModeState::new` returns `Command::Lock { island, lock: true }` for every zone's island first (with `mirror: hold`), applied by `apply_thread` with the rest | one path for every command (a war held as a `Sim` gets the same through `apply`), the locks are counted with the commands and visible to a test (`the_war_capture_is_locked_not_refereed`) |
| `attach_sim(def, sim)` to fill the first intake's `kill_rows` from `sim.kills()` | the same signature; **`Intake::from_frame` fills `kill_rows` from `Snapshot::kills` always**, so the first intake (and every one after) carries the war's table, and `ModeState::new` seeds `kills_seen` from it | the program's line that copies the table into the intake goes too |
| `ModeState::objectives(&self) -> [Option<usize>; 2]` (R2) | the same, and **`Command::Objective { side, island }` returned by `new` and `step` at every change** (applied by `apply` / `apply_thread` as `set_objective`); `ModeState::objective` (pub) keeps what was last given; `ModeState::defend_zone(side)` | the objective follows the mode's state at every change of zone without the program's own loop. The rule: a side's next zone (`next_zone`), else the zone it defends (the one the other side goes for next, while it holds it); a zone off the islands: the nearest island that is not a cave |

**`Command`** (now `#[non_exhaustive]`: a program applies commands with `apply` / `apply_thread` and need not match
them): `SetOwner { island, side }`, **`Lock { island, lock }`** (`set_owner_lock`, R1), **`Objective { side, island:
Option<usize> }`** (`set_objective`, R2), `SendDrone { island }` and `SendEscort { island }` (now `order_free`, R7),
**`AddSquad { side, at: [f64; 3], men }`** (`add_squad`, R6: the mode's own reinforcements, goal 2), `End { winner,
why }` (now `Sim::end` / `WarThread::end`, R3: the war steps no more; it was a pause). `join::war_result(winner)`,
`apply_answers(sim, cmds) -> (bool, Vec<(Command, String)>)` for a war held as a `Sim`.

**The kill intake** is the war's kill table: `Intake::from_frame` no longer makes losses from `Batch::lost` and the
ground war's `kia` / `destroyed` with cause `"?"` and the other side as killer; it copies `Snapshot::kills` into
`kill_rows` (side, what, cause, by, n), and the mode scores what is new since its last step, with the table's cause
(`b`, `ciws`, `jb`, `aam`, `sam`, `crash`, `ground:<ammo>`, `player`, ...) and its killer side. A loss with no hit within
the table's window (`cause "none"`, `by 0`) scores the loser's `lost:<class>` and no one's kill; a loss whose killer is
its own side is a teamkill. `Intake::losses` stays for hand-built intakes (a test; a program's own event) and is read
only when `kill_rows` is None. The mode skips the table when its total is the one it last read (a step without a loss
costs one sum: the first runs showed 7.6 us a step for the diff of every row by its text key, now see the matches).
tests/war.rs checks on the war that the intake's rows are the snapshot's and none is `"?"`.

**The referee is gone**: the first pass's `SetOwner` every 2 s (`ASSERT_EVERY`, removed) while the war disagreed is
replaced by the war's lock, given once at the attach; a take is handed over once (`SetOwner`), never asked again
(test `the_war_capture_is_locked_not_refereed`, which replaces `the_referee_puts_the_war_back`).

**The campaign still changes nothing**: tests/war.rs, 300 steps of seed 4 with the campaign attached and stepped:
no command, digest **863c0c7dd4bb8aea** and the dice drawn equal to the bare war's (the same digest as the first
pass). The tests changed, each for a stated reason: the rules' tests stand on the first pass's advance kept verbatim
in the test file (`ADVANCE1`: its four bases through the caves), because the built-in one's chain changed (goal 2);
`the_chain_from_the_islands` now also expects the locks and the objectives among the attach's commands, and checks
the built-in chain has no cave and ends next to IRONHOLD; tests/war.rs expects the built-in chain on seed 4's pads
(FORGE, WELLSPRING, SPIRE, ANVIL), the four islands locked and the RUNAWAY's, and the kill table as the intake.

**What the program must change** (`native/app/ngc-app/src/modes.rs`; it does not compile against this crate until
then, because its `Modes::apply` matches `Command` without a wildcard):
1. `Modes::apply` (its body, ~lines 166-197): replace the `match` with
   `let (_, said) = ngc_modes::apply_thread_answers(w, cmds);` and push each answer as now (`Command::SendDrone {
   island }` -> "MARINES TO <island>", `SendEscort` -> "CAP OVER <island>", any other `_ => {}`); count `applied.owner`,
   `applied.orders`, `applied.locks` (`Command::Lock`), `applied.objectives` (`Command::Objective`) and `applied.end`
   (`format!("{} ({why})", ngc_modes::join::war_result(*winner))`) from `cmds` with `matches!` and a wildcard.
2. At the attach's answer (~lines 370-386): delete the loop that seeds `st.kills_seen` from `snap.kills` and the loop
   that calls `w.set_owner_lock` (both are in the attach now); keep `m.apply(w, &cmds)`.
3. At each step (~lines 412-456): delete `i.kill_rows = Some(...)` (from_frame fills it), `let want = ...` and the loop
   that calls `w.set_objective` (the step's commands carry `Command::Objective`); the field `Modes::objective` and the
   import `ngc_modes::intake::KillRow` go with them. For the HUD, `st.objective` / `st.objectives()` say each side's.

### Goal 3: a match record (`record::MatchRecord`)

`MatchRecord::new(&ModeState, build, seed, WarEnd) -> MatchRecord`, `MatchRecord::of_sim(&m, &sim, build, seed)`
(`WarEnd::of(&sim)`: the war's time, steps, `check::digest` as 16 hex digits, its own end if any; on a threaded war
`war.call(|s| WarEnd::of(s))`). `to_json() -> Value`, `to_bytes() -> String` (one line), `from_json(&Value) ->
Result<MatchRecord, String>`, `line()` (one line for a table), `record::def_sha256(&Value)`, `RECORD_FORMAT` (1).
Plain JSON through `serde_json` (serde's derive is not a workspace dependency; a request if a ladder wants typed
serde): every key in a fixed order, every number as `serde_json` writes it (the workspace's `float_roundtrip` reads it
back to the bit), an infinity as null. The crate's `Cargo.toml` gains `sha2.workspace = true` (already in the
lockfile; `Cargo.lock` gains one line: `"sha2"` in ngc-modes' dependency list, no new package).

What it carries: `format`; `build` (the caller's build id: its git head; the example's `--build`) and
`crate_version`; `mode`, `def_sha256` (SHA-256 of the definition's JSON as `serde_json` writes it) and the definition
itself (`def`: a record replays without the build's built-ins); `seed` (the war's); `zones` (name, island, the holder
at the end, `takes`: every take and neutralisation with its match time and side, from the new `ModeState::takes:
Vec<ZoneEvent { t, zone, side, taken }>`); `sides` (side, name, score, `events`: every event of the side counted,
scored or not, as `[count, points]`: `zone_taken`, `zone_held_s`, `kill:<class>`, `lost:<class>`, `teamkill`, `save`,
`passenger_*`); `men` (the seat `player`: his score and his own events with their counts, from the new
`Tally::mine`); `kills` (the war's kill table's rows of the match only: the new `ModeState::kills_at_start` is
subtracted; side lost, what, cause, by side, n); `outcome` (winner, why, time) or null; `length_s`; `war` (time,
steps, digest, its own end); `commands` (how many the mode gave the war).
**By man or squad**: by side and by seat only. The war's AI scores by side, because the kill table counts losses by
side (`KillKey::by` is a side, not a unit or a squad): a request for E4 (below, "The commander's seat").

**Tests**: `a_match_record_is_the_same_bytes_twice` (rules.rs: a scripted match twice gives the same bytes; read back
equal; four zones each neutralised then taken in order; the outcome and its time; the side's `zone_taken` 4 / 400; the
player's kill (cause `player`) his and his side's; the four fighters lost before the match not in `kills`; the
definition's hash) and `a_match_record_on_the_war_is_the_same_bytes_twice` (war.rs: two wars of seed 4 with advance
attached, 300 steps each, the same bytes: 1,729 with the advance of 429b587f (the war's digest in it 0251a235cdec2cec), 2,043 with the final built-in (357ea42149f8b1e4)). The example writes it with
`--record <file>` and prints `line()`.

### Goal 2: the stalled advance (the cause and the cure)

**The cause: the first pass's chain ran through cave islands, and the war's TASK FORCE never lands on a cave.**
HOME ISLAND -> ALPHA (FORGE) -> **BRAVO (CITADEL, a `fortress`)** -> CHARLIE (CINDER) -> **DELTA (IRONHOLD, the
RUNAWAY's `hq`)**. In the war (the JS's design, ported as it is) a cave island is the pilot's to take ("CAVE ISLANDS:
STEAL THE POD FROM THE CAVE"); every path by which the war's AI could put a TASK FORCE man on BRAVO is shut:
- the mode's order: `Order::SendDrone` to a cave is refused by the war, so the first pass's `order_island` gives a
  cave zone no order at all;
- the objective (sim5 R2): `CommanderAI::pick_target` returns the objective only `!w.islands[ii].cave`
  (commanderai.rs 159-165), so the TASK FORCE's commander picks for itself, never BRAVO;
- `Sim::add_squad` (R6) lands its squad on the nearest island **that is not a cave** (troops.rs);
- `War::update_capture` skips a TASK FORCE landing party on a cave (`if cave && u.side == 1 { continue }`).
The "hot" rule the program's agent and sim5 named (`danger > (0.5 + 3 risk) x max(0.5, mix.ground)`: no Sea Knight
sent) is real but is not the stall: it comes after the cave check, and the mode's own free order (R7) is not subject
to it. **Proof** (this pass, the new `join`, the first pass's definition verbatim, `--def defs/advance1.json`, seed 4,
30 min): MARINES ORDERED TO FORGE 0:00 and 5:00, both SEA KNIGHT LAUNCHED; ALPHA neutralised 5:48.1, taken 5:53.1, its
spawn open 6:08.1; **then no order and no landing for 24 minutes** (the next zone is BRAVO, a cave); THE RUNAWAY WINS:
TIME LIMIT 30 MIN, 1757 / 575. The same seed with the cure (below) takes three zones by 13:30.

**The cure, in the definition and the resolver (no call is missing for it):** `ChainDef::caves` (false: the path's
middle avoids `hq` and `fortress` islands) and `ChainDef::hq_zone` (false: the defender's headquarters is his base
beyond the last zone, as the attacker's is his; IRONHOLD, a cave, cannot be a zone the AI can take). The built-in
advance sets both false. On seed 4's war the chain is now HOME ISLAND -> **ALPHA (FORGE) -> BRAVO (WELLSPRING) ->
CHARLIE (SPIRE) -> DELTA (ANVIL)** (-> IRONHOLD, the RUNAWAY's base); on the world's sites with pads at the centres the
test checks no zone is a cave and the last is within one leg of IRONHOLD. And each side's objective follows the
mode's state at every change of zone (`Command::Objective`), the TASK FORCE's orders are free (R7).
**The first run of the cure** (seed 4, 30 min, the orders as the first pass: Marines to the next zone every 300 s):
ALPHA taken 5:40.6, BRAVO 10:37.9, CHARLIE 13:29.8 (each by the war's Sea Knights' Marines, each the RUNAWAY's
objective to defend); the RUNAWAY retakes CHARLIE at 17:21.2 (its R2 objective: the zone the TASK FORCE took last) and
holds it with 8-9 men to the end against three more Sea Knights; DELTA never landed on; no outcome at 1799.98 s (the
example stopped one step short of the 30-minute limit, since fixed: it steps two past). Score 2182 / 1108.

**The hill had the same kind of cause**: no man of the war ever stood within 400 m of it (the first pass's trace),
because the war's men exist only at its islands' landings. The built-in hold now holds **the middle island's pad**
(`Place::Middle { caves: false }`: of the islands that are neither headquarters nor a cave, the one whose farther
headquarters' pad is nearest; seed 4: WELLSPRING (-720, -780)), radius 80 m, `mirror: hold`; `Place::Hill` stays for a
match of players. Its title is now HOLD THE MIDDLE.

### Goal 4: the commander's seat (a survey; no code outside this crate)

What a commander of each side can **know** and **do** today, by the exact items of `ngc-sim` (on ngc/native d360d90e)
and `ngc-war`, for ARENA.md's step E2 (commander against commander).

| | the TASK FORCE (side 1) | the RUNAWAY (side 2) |
|---|---|---|
| **who commands it today** | `CommanderAI` (ngc-war commanderai.rs, sim/commander.js) when `SimOptions::task_force_cpu` (SIM MODE: on; a program with the player: off, and then nobody but the player's keys); thinks every 2 s (`Sim::step`: `cmd.think_t`), reads `War` directly | `War::think` (think.rs, war.js) or `War::red_think` (redai.rs, sim/redai.js) with the doctrine `SimOptions::red_doctrine` (`red_copy` picks the copy), called inside `War::update` through `RedPlans::Doctrine` every step; **no option turns it off**; reads `War` directly |
| sight (the fog's circles) | `Sim::vision_sources(&Player) -> Vec<[x, z, r]>` (war.js `W.visionSources`): the player's craft, every side-1 unit (`SIGHT_DRONE`, a carrier `SIGHT_CARRIER` by height), every side-1 island (`SIGHT_ISLAND + 0.4 r`, a radar island `SIGHT_RADAR`), times the `sight` research | **none** (`vision_sources` is side 1's only) |
| what is in sight | `Sim::set_visibility(&dyn Fog)` (the program's fog grid from the circles) -> `Sim::visibility() -> &Visibility { hidden: the RUNAWAY's units (war and ground war) out of sight, explored: islands' structures, spotted: container ships }`; also `snap::Snapshot::visibility`. **It changes the war** (`I.seen` set to the owner of an island whose pad is in sight; a feed line for a container ship) | **none** (`Visibility::hidden` is the RUNAWAY's units only) |
| the islands | `Snapshot::islands` / `Sim::islands()`: owner, capture, structures with `GunAim`, `locked` (every island's true owner: no fog on owners; `War::islands[i].seen` is the owner last seen by side 1) | the same, all of it |
| the enemy's forces | every unit of both sides in `Snapshot::{units, ships, marines, machines, squads}` (the program filters by `Visibility::hidden`) | the same (nothing filters it) |
| the store | `Sim::store(1) -> &Store { mat, fuel, fuel_max, bship }` | `Sim::store(2)` (`bship`: the LEVIATHAN's progress) |
| research | `War::tech[1]: Option<Tech>` (`Tech::available(Some(&Econ))`); `Sim::research(1, id) -> Result<(), String>` | `War::tech[2]`; **`Sim::research(2, id)` exists** (the call takes a side) |
| the feed and the log | `Sim::feed()`, `Events::feed` (`FeedLine`), `Sim::log() -> &WarLog { feed, owners, made, landings, hot_lz, escorts, orders }`: **the TASK FORCE's voice** ("WE HAVE TAKEN ...", "ENEMY HAS TAKEN ...") | none of its own (the same lines are the TASK FORCE's view of the war) |
| losses | `Sim::kills() -> &KillTable` / `Snapshot::kills` (both sides, every cause: omniscient) | the same |
| threats to the player | `Sim::threats() -> Threats` (the player's RWR) | - |
| **orders** | `Sim::order(Order)`: `SendDrone(isl)` (a Sea Knight, 13 Marines), `OrderAa(isl)`, `SendEscort(Option<isl>)` (an F-14 CAP), `UpgradeCarrier { free, instant }`, `OrderCarrier(x, z)`; each paid from the store (`order_free`: the mode's, unpaid); the strike wing's Hornets are the `CommanderAI`'s only (`strike_target`, no call) | **none**: its transports, gunships, AA guns, carrier course, the LEVIATHAN are `red_think`'s / `think`'s decisions only |
| steering the AI | `Sim::set_objective(1, Some(isl))` (sim5 R2: `pick_target`'s first choice unless a cave; first to reinforce) | `Sim::set_objective(2, Some(isl))` (`pick_expansion`'s first choice unless the TASK FORCE's HQ and no landing party on its way; first to fortify) |
| the end | `Sim::end(result, why)` (R3), `Sim::over()` | the same |

**What is missing for two outside commanders, each seeing no more than its side knows** (requests for `ngc-sim`;
each is a named native option or a read beside the port; none changes a golden or the digest of a war that does not
call it):
- **R8** `SimOptions::red_cpu: bool` (default true) and `Sim::set_red_cpu(&mut self, on: bool)`: off, `Sim::step`
  passes a new `RedPlans::Outside` to `War::update`, whose red phase then skips `think` / `red_think` (the red units
  still fly, fight and land by their own unit AI). Touches ported code: one arm in update.rs's dispatch on
  `RedPlans`; the default path (`Doctrine`) is the same code, so bit-identical (proof: every golden and the soak's
  digest with the option at its default). Without it an outside red commander only steers the CPU (R2).
- **R9** `Sim::order_side(&mut self, side: u8, o: SideOrder) -> String` with `pub enum SideOrder { Land(usize),
  Aa(usize), Air(usize), Carrier(f64, f64), Research(String) }`: for side 1 the existing `Order`s (`SendDrone`,
  `OrderAa`, `SendEscort`, `OrderCarrier`); for side 2 the calls `red_think` itself makes, paid as it pays: `Land` ->
  `make_air(.., "transport", 2, launch_point(2), Target::Island(isl))` and `e.mat -= 25`; `Aa` -> `build_aa` (30);
  `Air` -> `spawn_gunship` over the island (12); `Carrier` -> the enemy carrier's course (no such call in the port:
  `order_carrier` is side 1's: a new function on `War` beside it). New functions only: no ported path changes. **This
  is also the mode's stand-in's request**: the built-in modes put the RUNAWAY's reinforcements down with `add_squad`
  (no aircraft to shoot down) because there is no free red transport to order: `SideOrder::Land` with an
  `order_side_free` twin (as R7) would replace it.
- **R10** `Sim::vision_sources_of(&self, side: u8, player: Option<&Player>) -> Vec<[f64; 3]>`: side 1's as today;
  side 2's from its units and islands with the same constants and its own `sight` research. A read beside
  `vision_sources` (which stays as it is).
- **R11** `Sim::seen_by(&self, side: u8, fog: &dyn Fog) -> Seen { units: BTreeSet<u64>, ground: BTreeSet<u64>,
  structures: Vec<bool>, islands: Vec<Option<u8>> }`: what of the other side is in sight, **read-only** (unlike
  `set_visibility`, which writes `I.seen` and the feed: an outside commander's view must not change the war). Each
  side's fog grid is the arena's (the program's today).
- **R12** the kill table's killer as a unit: `KillKey::by_unit: Option<u64>` (or a second table `KillsByUnit`), so a
  match can score a squad or a seat of the war's AI by name (E4's "by man or squad"; today by side only). Native
  record (sim5), not a port: no parity at stake, but the snapshot's key changes: a second table keeps it.
- Not a call but a fairness note for E2's anchors: both CPU commanders read the whole war (`CommanderAI::danger` sums
  every red gun; `red_think` sees every TASK FORCE unit). A doctrine anchor that plays an agent through the fog would
  need the CPU to read through R11 as well: that changes the ported AI's results (not bit-identical), so it would be
  a named option (`fair_cpu`, default off), and its ratings a separate pool.
- What the arena builds itself, no request: each side's feed (the war's feed is the TASK FORCE's voice) from the
  owner log (`WarLog::owners`), the kill table filtered by R11 and its own orders' answers.

### Goal 2: the matches (both sides the war's AI; `examples/match.rs`, release, `nice -n 19`, one at a time)

Seeds: the first pass's 4 21 7 13 42 and five new, 8 15 33 57 100. SIM MODE's war (BALANCED vs DEFAULT, the
telemetry off). Each line: the outcome, the length, the score, the zones' takes. The machine was in use (the user's
game): the war's step 300-620 us, so the mode's share is given in microseconds, not as a share of a quiet war.

**advance v4** (the built-in at 429b587f: the chain without caves, IRONHOLD the RUNAWAY's base; orders as the first
pass: Marines (a free Sea Knight) to the TASK FORCE's next zone every 300 s; each side's objective from the mode;
30 min, the defender wins on time):

| seed | outcome | length | score TF / RW | the takes |
|---|---|---|---|---|
| 4 | RUNAWAY, time | 30:00 | 2182 / 1108 | A 5:40 TF; B 10:38 TF; C 13:30 TF; C 17:21 RW |
| 21 | RUNAWAY, carrier sunk | 27:15 | 2243 / 996 | A 5:51 TF; A 24:01 RW |
| 7 | RUNAWAY, time | 30:00 | 2239 / 929 | A 5:40 TF; A 25:24 RW |
| 13 | RUNAWAY, time | 30:00 | 2175 / 866 | A 5:40 TF; A 21:19 RW |
| 42 | RUNAWAY, carrier sunk | 29:42 | 2297 / 936 | A 5:41 TF; A 20:22 RW |
| 8 | RUNAWAY, time | 30:00 | 2320 / 900 | A 5:41 TF; A 19:04 RW |
| 15 | RUNAWAY, carrier sunk | 26:43 | 1716 / 1161 | A 5:51 TF; A 26:23 RW |
| 33 | RUNAWAY, time | 30:00 | 2848 / 850 | A 5:41 TF; B 10:38 TF |
| 57 | RUNAWAY, time | 30:00 | 2273 / 895 | A 5:40 TF; B 9:46 TF; B 16:43 TF again (neutralised 16:33) |
| 100 | RUNAWAY, carrier sunk | 24:48 | 1663 / 1117 | A 5:51 TF; A 24:18 RW |

**The RUNAWAY wins all ten** (six on time, four by the war's own end: the TASK FORCE's carrier sunk at 24-30 min).
The TASK FORCE takes ALPHA in every seed at 5:40-5:51 (the second Sea Knight's Marines); BRAVO in three, CHARLIE in
one; the RUNAWAY retakes ALPHA in seven (19-26 min: its R2 objective is the zone the TASK FORCE took last). Why the
advance stops at BRAVO: **the Sea Knights are shot down on the way** (seed 13's kill table: 22 `drone/ch46` lost, 9 to
`sam`, 4 to `ground`, 2 each to `flak`, `aam`, `ciws`); the mode hands the war's neutral islands of the chain to the
RUNAWAY at the start, and with each island the war brings it an AA gun (`set_owner`), so the chain is defended by
the war's own air defence. The score (the TASK FORCE's 2-3x) is nearly all the air war's kills, as in the first pass.
Mode step 3.6-4.7 us mean.

**hold v4** (the built-in at 429b587f: the middle island (on every seed WELLSPRING at (-720, -780): the pads did not move with these seeds), radius 80, take
20 s, `mirror: hold`; the TASK FORCE's Sea Knight to the zone when it does not hold it and again every 300 s (and to
defend it, every 300 s while it has fewer than 6 men there); the RUNAWAY's squads put down by `add_squad` (6 men at
the zone every 300 s while it does not hold it; 6 more every 120 s while it holds it with fewer than 6), the stand-in
for R9): **the RUNAWAY wins all ten, identically**: its first squad is put down at 0:00, takes the neutral zone at
0:03.4 (six men: the margin's x3, half a take in 3.3 s), holds it 300 s and wins at 5:03 (470 / 0; seed 8 440 / 0),
before the first Sea Knight lands (about 5 min). A squad put down on the zone at once against a side that must fly
in is no contest: the levers must be the same for both sides (next: hold v7).

**hold-a** (hold v4 without the RUNAWAY's squads: `defs/hold-a.json`; the RUNAWAY's commander only steered by its
objective): **the TASK FORCE wins nine of ten**, eight of them at 9:55 exactly (its first Sea Knight's Marines take
the empty zone at 4:55.3 and hold it 300 s; seeds 13 and 15 at 10:12-10:14 after a neutralisation and a retake), and
**the RUNAWAY one (seed 33)**: it neutralises the zone at 6:12.5, takes it at 6:16.5 and holds it to 11:16 (577 /
495). Scores 577-1076 / 0-495. The RUNAWAY's transports reach the middle in two seeds of ten in ten minutes.

**skirmish v4** (as the first pass: 250 points or 20 min; the kill table as the score's source): **the TASK FORCE
wins all ten at 8:16-8:18** (250-320 / 0-5): the strike wing sinks two container ships (`freighter`, cause `bomb`:
`kill:ship` 100 each) at about 8:16 on every seed. The RUNAWAY scores almost nothing now: most of the TASK FORCE's
losses in the first eight minutes are `none` in the kill table (no hit within its 60 s window: seed 4's four Sea
Knights, three Marines, a Hornet), and a loss without a killer scores no one's kill (the first pass's stand-in gave
every loss to the other side).

**advance v5** (v4 with the TASK FORCE's Sea Knight every **150 s** instead of 300 and a CAP (`SendEscort`) over
the next zone every 300 s: `defs/adv-v5.json`): **the RUNAWAY wins all ten, on time**. ALPHA falls sooner (4:36.0 on
every seed, a minute earlier), BRAVO never (none of ten, against three in v4), and the RUNAWAY retakes ALPHA in all
ten (17:49-25:19). No carrier is sunk in 30 min (the CAPs). Seed 4's kill table says why more Sea Knights do not
help: 31 `drone/ch46` lost, **16 to `sam`**, 5 to `flak`, 3 to `ground`; every Sea Knight to WELLSPRING after 4:36
is shot down. The defence of BRAVO is the war's air defence on and near it, not men. Scores 2108-2580 / 1073-1289.

**advance v6** (v4 with **`hand_over: false`**: the attach no longer hands the chain's neutral islands to the
RUNAWAY, so the war brings it no AA gun on each; the zones are still the RUNAWAY's in the mode, the islands locked:
`defs/adv-v6.json`; orders as v4, Sea Knights every 300 s): **the RUNAWAY still wins all ten** (nine on time, seed 7
by the carrier sunk at 28:12), **but the chain is now fought over**: the TASK FORCE takes ALPHA (4:13.5) and BRAVO
(6:28.4) on every seed; CHARLIE on three (seed 4 13:29, seed 21 11:01, seed 7 15:45), retaken by the RUNAWAY each time
(14:30-17:43); the RUNAWAY retakes BRAVO on six seeds (11:06-29:14) and the TASK FORCE takes it back on four; DELTA is
never reached. Scores 1667-2884 / 566-1135.

| seed | outcome | the takes (TF: the TASK FORCE, RW: the RUNAWAY) |
|---|---|---|
| 4 | RW, time | A 4:13 TF, B 6:28 TF, B 13:06 TF again, C 13:29 TF, C 17:21 RW |
| 21 | RW, time | A, B as above; C 11:01 TF, C 14:30 RW, B 21:10 RW, B 22:09 TF |
| 7 | RW, carrier sunk 28:12 | A, B; B 12:44 TF again; C 15:45 TF, C 17:43 RW |
| 13 | RW, time | A, B; B 13:02 RW |
| 42 | RW, time | A, B; B 18:29 TF again |
| 8 | RW, time | A, B; B 13:00 RW, B 13:47 TF |
| 15 | RW, time | A, B; B 11:06 RW; A 28:29 RW |
| 33 | RW, time | A, B; B 11:15 TF again; B 29:14 RW |
| 57 | RW, time | A, B; B 13:02 RW |
| 100 | RW, time | A, B |

**hold v7** (the same squads for both sides: 6 men put down at the zone's rim on each side's own side while it does
not hold the zone, 6 at the centre while it holds it, each while it has fewer than 6 there and at most every 120 s;
no Sea Knight orders; `defs/hold-v7.json`): **the RUNAWAY wins all ten at 5:03** (seed 8 at 5:35 after a
neutralisation at 2:37), taking the zone at 0:03.5 on every seed. **The trace** (`--trace-every 1`, seed 4): both squads appear at 0:00 (6 and 6 within the zone); the six Marines
are dead by 0:08 (the kill table: `ground marine` lost to `ground:xm7` and `ground:needle`), the RUNAWAY's six are
walking machines that become striders in the ground war, much stronger man for man (over hold v10's seed 4: 19
Marines lost for 4 striders). The same number of men is not the same strength. (A change that counted a machine
squad's figure as a man on foot was tried (bf3a7161, the batch v10: the same result) and taken back: the figure
becomes a strider, which the intake counts as a vehicle, so it counts as one from the start.)

**skirmish v8** (`defs/skirmish-v8.json`: the limit 250 -> **400**; `kill:ship` [50, 100] -> **[50, 50]**; and **a
loss costs the loser's side**: `lost:infantry` 3, `lost:vehicle` 10, `lost:aircraft` 15, `lost:ship` 25,
`lost:structure` and `lost:gun` 3, so a crash or a loss the kill table cannot credit (`none`) still counts):
**the TASK FORCE wins all ten** (eight by the score limit at 17:00-19:21, two on time at 20:00 with 257 and 381), the
RUNAWAY ends between -385 and -10. Seed 4: the TASK FORCE 18 aircraft and 3 ships killed (690), 17 aircraft lost
(-255); the RUNAWAY 8 aircraft killed (240), 26 aircraft and 3 ships lost (-465). The match lasts twice as long
(17-20 min against 8:16), but a skirmish of two AIs is the war's own air and sea fight, which the TASK FORCE wins in
its first twenty minutes on every seed: no score table makes it a contest short of a handicap (a side's points
scaled), which would be a choice of the ruleset, not a balance.

**hold v12** (`defs/hold-v12.json`: the TASK FORCE's squads 12 Marines (while it has fewer than 12 there), the
RUNAWAY's 3 machines (fewer than 6 counted: a machine counts two); otherwise as v7): **the TASK FORCE wins all ten,
identically** (takes at 0:05.3, holds 300 s, 5:05, 410 / 5). The opposite of v7: whoever outnumbers at the first
second takes the empty zone in seconds and the ground fight never turns it. **Every seed gives the same match to the
tenth of a second in hold** (here and in v4, v7): the seeds change the war's far fights, not what happens at the
middle in the first five minutes; ten seeds of a five-minute match are one match.

**advance v13** (`defs/adv-v13.json`: v6 (no hand-over, Sea Knights every 300 s) and **squads for both**: the TASK
FORCE's 12 Marines put down at its next zone's rim while it has fewer than 12 there, the RUNAWAY's 3 machines at the
zone it defends while it has fewer than 6 counted, each every 120 s; the squads are abstracted landings the air
defence cannot touch): **the TASK FORCE wins seven, the RUNAWAY three** (seeds 7, 15, 42 on time, 2414 / 2397,
2358 / 2419, 1823 / 1986). The first contest: but a blitz. A new next zone called a squad at once, so ALPHA 0:11.6,
BRAVO 0:23.0, CHARLIE 0:34.6 on every seed; DELTA is fought over from 0:41 (taken by the RUNAWAY's squads twice by
1:33); five seeds end at 3:17-7:17 (four at 3:17.5 exactly), one at 25:18, three go the full 30 min. Since d60619bb
a squad order is a wave (at most one every `every_s`, whatever its zone): v15.

**hold v14** (`defs/hold-v14.json`: 6 Marines against 3 machines, equal counts in the zone (a machine counts two),
squads as waves): **the RUNAWAY wins all ten, identically** (takes at 0:09.2, 5:09, 485-520 / 0). With v12 (12 against
3: the TASK FORCE all ten at 5:05) the match is decided in its first ten seconds by the ground fight of the first two
squads, and on every seed the same way.

**advance v15** (`defs/adv-v15.json`: v13 with the squads as waves (d60619bb) and the TASK FORCE's every **180 s**):
**the RUNAWAY wins nine, the TASK FORCE one** (seed 15: DELTA at 6:12). On every seed ALPHA 0:11.6 (the first wave),
BRAVO 2:30-2:41, CHARLIE 3:10.2; then the RUNAWAY's waves (3 machines every 120 s at the zone it defends) and its
commander take CHARLIE back at 6:05-7:35 (and DELTA's neutralisation back at 6:21-6:27 on four seeds), and BRAVO goes
back and forth on six seeds to the end. Eight on time, seed 57 by the carrier sunk at 29:38. Scores 2125-3409 /
1291-1766 (seed 15: 718 / 98).

| seed | outcome | the takes |
|---|---|---|
| 4 | RW, time | A 0:12 TF, B 2:34 TF, C 3:10 TF, D 6:26 RW (after a neutralisation), C 6:40 RW |
| 21 | RW, time | A, B 2:33, C 3:10 TF; C 6:06 RW |
| 7 | RW, time | A, B 2:31, C 3:10 TF; D 6:21 RW; C 7:24 RW, C 10:01 TF, C 13:41 RW; B 21:38 RW, B 24:22 TF |
| 13 | RW, time | A, B 2:41, C 3:10 TF; C 6:11 RW |
| 42 | RW, time | A, B 2:33, C 3:10 TF; C 7:35 RW; B 29:57 RW |
| 8 | RW, time | A, B 2:33, C 3:10 TF; D 6:27 RW; C 7:25 RW; B 12:51 TF |
| 15 | **TF, DELTA held, 6:12** | A, B 2:34, C 3:10, D 6:12 TF |
| 33 | RW, time | A, B 2:36, C 3:10 TF; C 6:28 RW; B 17:22 RW |
| 57 | RW, carrier sunk 29:38 | A, B 2:32, C 3:10 TF; C 6:06 RW; B 21:19 RW |
| 100 | RW, time | A, B 2:36, C 3:10 TF; D 6:25 RW; C 6:35 RW; B 13:10 RW, B 13:46 TF, B 24:12 RW, B 27:42 TF |

**hold v16** (`defs/hold-v16.json`: the TASK FORCE's waves 9 Marines (fewer than 9 there), the RUNAWAY's 3
machines (fewer than 6 counted), each every 120 s; **the hold limit 300 -> 900 s and the time limit 20 -> 30 min**,
so the match outlasts the first fight and the seeds' divergence): **the RUNAWAY wins seven, the TASK FORCE three**.
The RUNAWAY takes the middle at 0:26.1 on every seed, it is neutralised at 2:05-2:09 and retaken; at 6:05-6:16 the
TASK FORCE takes it on four seeds (21, 57, 7, 8) and holds it to the limit on three (21:13-21:15, 2070-2515 /
819-1011); on seed 7 the war ends first (the TASK FORCE's carrier sunk at 20:56 with its clock at 881 of 900 s: the
`war` win stands before the hold). The RUNAWAY's six by the hold at 15:48-16:17 (1467-1627 / 460-650).

| seed | outcome | length | score TF / RW | the zone |
|---|---|---|---|---|
| 4 | RW, held 900 s | 15:48 | 460 / 1467 | RW 0:26, n 2:05, RW 2:20 |
| 21 | **TF, held 900 s** | 21:15 | 2515 / 1011 | RW 0:26, n 2:05, RW 2:20, n 6:07, TF 6:16 |
| 7 | RW, carrier sunk | 20:56 | 2021 / 1011 | as 21 (TF 6:16; its clock 881 s) |
| 13 | RW, held | 15:53 | 560 / 1539 | RW 0:26, 2:20, 8:10 |
| 42 | RW, held | 16:17 | 590 / 1617 | RW 0:26, 2:17, 4:22, 6:16 |
| 8 | **TF, held** | 21:13 | 2195 / 819 | RW 0:26, 2:20; TF 6:13 |
| 15 | RW, held | 16:17 | 650 / 1627 | RW 0:26, 2:17, 4:22, 6:16 |
| 33 | RW, held | 16:10 | 570 / 1575 | RW 0:26, 2:20, 6:21 |
| 57 | **TF, held** | 21:15 | 2070 / 871 | as 21 |
| 100 | RW, held | 15:58 | 480 / 1626 | RW 0:26, 2:20, 8:12 |

**advance v17** (`defs/adv-v17.json`: v15 with the TASK FORCE's waves every **120 s** instead of 180): **the TASK
FORCE wins all ten**, at 6:11-12:12 (DELTA held), a zone every wave: ALPHA 0:11.6, BRAVO 2:11.4, CHARLIE 4:11.4-4:13.1
on every seed; the RUNAWAY retakes CHARLIE on six seeds (4:44-6:29) and DELTA's take on four (6:16-10:30) for a wave
or two. Scores 756-1334 / 116-641. With v15 (180 s: the RUNAWAY nine of ten) the balance of advance turns on the
attackers' wave period between 120 and 180 s (v18: 150 s).

**advance v18** (`defs/adv-v18.json`, **the built-in since this commit**: v15 with the TASK FORCE's waves every
**150 s**): **the TASK FORCE wins six, the RUNAWAY four.**

| seed | outcome | length | score TF / RW | the takes |
|---|---|---|---|---|
| 4 | **TF**, DELTA held | 5:18 | 651 / 140 | A 0:12, B 2:34, C 2:44, D 5:18 |
| 21 | RW, time | 30:00 | 2724 / 1542 | A, B 2:33, C 2:44 TF; D 5:26 RW (neutralised), C 5:36 RW; B 14:22 TF again |
| 7 | **TF** | 5:12 | 651 / 55 | A, B 2:31, C 2:41, D 5:13 |
| 13 | **TF** | 10:20 | 1034 / 346 | A, B 2:40, C 5:11; D 8:04 RW (neutralised); D 10:21 TF |
| 42 | **TF** | 5:19 | 672 / 100 | A, B 2:33, C 2:43, D 5:19 |
| 8 | RW, time | 30:00 | 2690 / 1477 | A, B 2:33, C 2:43 TF; D 5:30 RW, C 5:40 RW |
| 15 | **TF** | 15:11 | 1348 / 692 | A, B 2:34, C 5:11; D 12:53 RW; D 15:12 TF |
| 33 | **TF** | 5:17 | 651 / 80 | A, B 2:36, C 2:46, D 5:17 |
| 57 | RW, time | 30:00 | 2451 / 1266 | A, B 2:32, C 2:43 TF; D 5:33 RW, C 5:43 RW |
| 100 | RW, time | 30:00 | 1970 / 1273 | A, B 2:36, C 2:46 TF; D 5:25 RW, C 5:35 RW |

The match turns at DELTA at about 5:15-5:35: when the TASK FORCE's third wave reaches it before the RUNAWAY's
machines, it wins there (five seeds at 5:12-5:19, two later at 10:20 and 15:11); when the machines hold it, they
take CHARLIE back ten seconds later and the TASK FORCE never gets past CHARLIE again in 25 minutes (four seeds, on
time). Mode step 2.8-6.1 us mean (worst 0.2-3.0 ms: the machine's, in use by the user's game).

### The balance (goal 2's answer)

Ten seeds each (4 21 7 13 42 8 15 33 57 100), both sides the war's AI, SIM MODE's war:

| mode, definition | TASK FORCE wins | RUNAWAY wins | length | what decides it |
|---|---|---|---|---|
| advance v4 (the first pass's orders on the cured chain) | 0 | 10 (6 time, 4 carrier) | 24:48-30:00 | Sea Knights shot down at BRAVO (the AA the hand-over brings) |
| advance v5 (Sea Knights x2, CAPs) | 0 | 10 (time) | 30:00 | the same: 16 of 31 Sea Knights to `sam` |
| advance v6 (no hand-over) | 0 | 10 (9 time, 1 carrier) | 28:12-30:00 | A and B taken every seed, C on three, retaken |
| advance v13 (+ squads for both, at once) | 7 | 3 | 3:17-30:00 | a blitz: three zones in 35 s |
| advance v15 (squads as waves, 180 s) | 1 | 9 | 6:12-30:00 | the RUNAWAY's machines retake C at 6-7 min |
| advance v17 (waves 120 s) | 10 | 0 | 6:11-12:12 | a zone every wave |
| **advance v18, the built-in (waves 150 s)** | **6** | **4** | **5:12-30:00** | the race for DELTA at 5:15-5:35 |
| hold v4 (TF Sea Knights, RW squads at once) | 0 | 10 | 5:03 | the RUNAWAY's squad takes the empty middle at 0:03 |
| hold-a (no squads) | 9 | 1 | 9:55-11:16 | the first Sea Knight takes the empty middle at 4:55 |
| hold v7 (6 v 6 squads) / v14 (6 Marines v 3 machines) | 0 | 10 | 5:03 / 5:09 | the first ground fight, the same on every seed |
| hold v12 (12 Marines v 3 machines) | 10 | 0 | 5:05 | the same, the other way |
| **hold v16, the built-in (9 v 3, hold 900 s, 30 min)** | **3** | **7** (6 hold, 1 carrier) | **15:48-21:15** | who holds the middle after 6:05-6:16 |
| skirmish v4 (the first pass's) | 10 | 0 | 8:16-8:18 | the strike wing sinks two container ships |
| **skirmish v8, the built-in** | **10** | **0** | **17:00-20:00** | the war's air war: **one side always wins** |
| campaign | (the war's own end; not run again: no command, the digest unchanged) | | | |

**Skirmish is one-sided**: with no zone, a skirmish of two AIs is the war's own air and sea fight, and the TASK
FORCE wins it on every seed; no table of points changes who kills more, only a handicap would (not done: a choice of
the ruleset). A skirmish is a contest only with people or agents in it.

**Every number changed in the built-in definitions** (before -> after, why):
- advance `chain.caves` (new; true -> **false**) and `chain.hq_zone` (new; true -> **false**): the war's TASK FORCE
  never lands on a cave island, so a chain through CITADEL and to IRONHOLD stalls at its first cave (the cure).
- advance `hand_over` (new; true -> **false**): handing the chain's neutral islands to the RUNAWAY gives it an AA gun
  on each, and the Sea Knights are shot down (v4, v5: no BRAVO); without it A and B fall on every seed (v6).
- advance `orders`: + a TASK FORCE squad wave (**12 Marines every 150 s while fewer than 12 at its next base**) and +
  a RUNAWAY squad wave (**3 machines every 120 s at the base under attack while fewer than 6 counted**): the war's
  own landings do not carry the chain past BRAVO or CHARLIE (v6); 120 s gives the TASK FORCE all ten (v17), 180 s
  the RUNAWAY nine (v15). The Sea Knight every 300 s stays. 3 machines against 12 Marines: man for man a machine
  (a strider in the ground war) beats about four Marines (hold v10's seed 4: 19 Marines lost for 4 striders).
- hold: the place (a hill -> **the middle island's pad**), the radius 60 -> **80**, `mirror` none -> **hold**, the
  title HOLD THE HILL -> **HOLD THE MIDDLE**: no man of the war ever reached the hill.
- hold `orders`: the TASK FORCE's Sea Knights -> **waves of 9 Marines** (next and defend, while fewer than 9, every
  120 s); + **the RUNAWAY's waves of 3 machines** (next and defend, while fewer than 6 counted, every 120 s): the same
  lever for both (a Sea Knight against a squad already there is no contest: v4, hold-a).
- hold `wins`: the hold limit 300 -> **900 s**, the time limit 1200 -> **1800 s** (then the longer clock): a
  five-minute hold is decided by the first ten seconds' fight, identically on every seed (v7, v12, v14).
- skirmish: the score limit 250 -> **400**, `kill:ship` [50, 100] -> **[50, 50]**, + **`lost:<class>`** for the
  loser's side (infantry -3, vehicle -10, aircraft -15, ship -25, structure and gun -3): a match of 8 minutes decided
  by two container ships becomes one of 17-20 minutes in which every loss counts (still one-sided, above).
- campaign: unchanged (no zones, no orders, no commands).

### Every public item added or changed (second pass)
- `join`: `Command` now `#[non_exhaustive]`, new variants `Lock { island, lock }`, `Objective { side, island }`,
  `AddSquad { side, at, men }`; `SendDrone` / `SendEscort` applied as `order_free`, `End` as `Sim::end` /
  `WarThread::end` (was a pause); new `war_result`, `apply_answers`, `apply_thread_answers`; `apply`,
  `apply_thread`, `attach_sim`, `attach_thread`, `intake_of_sim` keep their signatures.
- `intake`: `IslandAt::pad_h` (new field); `Intake::from_frame` fills `kill_rows` from `Snapshot::kills` and no
  longer makes `losses` (the `"?"` stand-in is gone); `Intake::losses` and `kill_rows` documented anew.
- `def`: `ChainDef::{caves, hq_zone}`, `Place::Middle { caves }`, `OrderOn::Defend`, `OrderKind::Squad { men }`,
  `OrderDef::below`, `ModeDef::hand_over`; orders of side 2 allowed for squads; `Mirror::Hold` now means the lock.
- `resolve`: `cave`, `middle`; `chain_path` honours `caves`; `zones` honours `hq_zone` and `Middle`.
- `state`: `ASSERT_EVERY` removed (the referee); `ModeState::{objective, takes, kills_at_start}` (new fields),
  `ModeState::{objectives, defend_zone}` (new); `Tally::mine`; `ZoneEvent` (new); `ZoneState`'s private
  `last_assert` gone; `next_zone` allocation-free (same answers). Save and load carry the new fields (and read a
  first-pass save: every new field has a default when it is missing; not tested on a saved first-pass match).
- `record` (new): `MatchRecord`, `WarEnd`, `ZoneRecord`, `TakeRecord`, `SideRecord`, `ManRecord`, `EventRecord`,
  `def_sha256`, `RECORD_FORMAT`.
- `builtin`: `ADVANCE` (the chain without caves, IRONHOLD the RUNAWAY's base; the tuning below), `HOLD` (the middle
  island; mirrored; the tuning below), `SKIRMISH` (400 points, losses cost); `CAMPAIGN` as it was.
- Re-exported at the root: `apply_answers`, `apply_thread_answers`, `MatchRecord`, `ZoneEvent`.
- `Cargo.toml`: `sha2.workspace = true` (`Cargo.lock`: one line, `"sha2"` in ngc-modes' list; no new package). examples/match.rs: `--def <file>`, `--record
  <file>`, `--build <id>`; runs two steps past the limit; prints the war's kill table and the record's line.

### Native departures (second pass)
The crate is a native feature (the JS has one ruleset); what a reader may not expect of this pass:
- The built-in advance no longer runs through the caves and no longer ends on the RUNAWAY's headquarters (the
  first pass's chain is the definition with `"caves": true, "hq_zone": true`, kept verbatim in tests/rules.rs as
  `ADVANCE1`); the built-in hold holds the middle island, not a hill (`HOLD1` in the tests; `Place::Hill` stays).
- A mode with `mirror: hold` locks its islands to the war's own capture for the whole match: the war's landing
  parties still land and fight there, but only the mode changes the owner.
- The mode steers both commanders (`set_objective`) at every change of zone: the war's AI fights the mode's battle;
  a mode without zones (skirmish, campaign) gives no objective and the commanders choose as in the JS.
- The RUNAWAY's reinforcements of a mode are squads put down by `add_squad` (no aircraft): a stand-in for R9's
  ordered transport; the TASK FORCE's are the war's free Sea Knights or the same squads (the definitions say which).
- `ModeDef::hand_over` and `OrderDef::below` are read from the definition's JSON (`"hand_over"`, `"below"`).
- The program's HUD (native-app-modes.md) names hold's zone by its letter mark: the zone is now named after its island
  (`WELLSPRING`), so `mark_of` shows the whole name where it showed `HILL`.

### Improvements (second pass)
Done: the mode on the war's own calls (the lock, the objectives, free orders, squads, the war's end) with one
`apply` path for a `Sim` and a thread; the kill table as the score's source (causes and killers, no `?`); the cause
of the stalled advance found (the caves) and cured in the definition; a chain and a middle the war's AI fights over to
an end; advance and hold made contests by measured tuning (6 / 4 and 3 / 7 over ten seeds); the match record (the
same bytes twice, readable back); the commander's seat surveyed for E2.
Seen, not done (a sentence each on what it would take):
- **R9 in ngc-sim (the RUNAWAY's transports on order, `order_side`)**: the modes' red reinforcements are squads put
  down without aircraft (a stand-in); with R9 they would be flown in and could be shot down, like the TASK FORCE's
  Sea Knights. A small set of new functions beside `red_think`'s own calls.
- **The TASK FORCE's waves are put down at the rim of the next zone**, an abstracted air landing that no air defence
  can touch; a wave from the forward spawn (the last base taken) flown by the war's own Sea Knight once R9-like calls
  exist for both sides would make the air war part of the advance again.
- **Every seed gives the same match for its first minutes** (hold v4-v14 identical to the tenth of a second; advance's
  first three takes the same on every seed): the seeds vary the war's far fights, not the mode's. A ladder that wants
  varied matches needs the mode's own variety: the zone's place drawn from the seed (the chain's legs, a middle among
  the near-equals), or the waves' timing jittered from a seeded die of the mode's own (not the war's).
- **Skirmish of two AIs is the war's own air war** and the TASK FORCE wins it every time: a contest only with players;
  a handicap (`"score_scale": [1, k]`) would be a ruleset choice for an AI-only ladder anchor.
- **The `war` win ends a match the mode was about to decide** (hold seed 7: the TASK FORCE at 881 of 900 s when its
  carrier sank): a definition may want `war` after `time` only, or the war's end scored rather than decisive.
- **Losses the kill table cannot credit (`none`)** are many in the first minutes (seed 4's skirmish: 4 Sea Knights,
  3 Marines, a Hornet): a longer window or the ground war's abstract fights naming their killer side would give
  more kills their killer (ngc-sim's kill table).
- **A per-seat and per-squad score for the war's AI** (R12: the killer as a unit) for E4's "by man or squad".
- **The mode's step is 2-6 us** on a loaded machine (the war's 200-620 us): the zone count walks every man for every
  zone (fine at four zones; a grid of men by place would keep it flat with many zones).
- **The program's change** ("What the program must change") and a whole match to its banner on screen (the first
  pass's open item) remain the program's.

### What was not verified (second pass)
- The program (`ngc-app`) was not built against this crate (not mine to edit; it does not compile until its change).
- `apply_thread` / `apply_thread_answers` on a running `WarThread` with the new commands (Lock, Objective, AddSquad,
  End as `war.end`): only through `attach_thread` + a skirmish (no commands) in tests/war.rs; the matches used
  `apply_answers` on a held `Sim`.
- The matches' balance under a player (one man in the zones changes every count) and on other war settings (the
  player's war has `strike_wing: false`, and `task_force_cpu` as the program sets it: with it off the TASK FORCE's
  commander lands nobody and only the mode's own waves and orders move the TASK FORCE's men).
- Loading a match saved by the first pass (the new fields default; not run).
- Whether 150 s is the balance point or one of several (a batch at 135 and 165 s would place it); ten seeds give a
  coarse share (6 / 4 is within chance of 5 / 5).
- The middle island and the chain on a seed whose pads move (on these ten seeds the pads did not move: every seed
  gave the same chain and middle).
