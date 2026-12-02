# Native: the house pilot as a small trained network (policy1)

### State (rewritten at every commit)
- Done and committed: goals 1 to 6. `ngc-arena` `src/policy.rs` (encoder e0-obs/4, MLP forward pass, `PolicyPilot`,
  `fly`, `fly_session`), `examples/policy/main.rs` (routes, gen, fly, grid, held, time, es, client, results),
  `tests/policy.rs` (3 green); `native/tools/arena-policy/` (train.py, dagger.sh, README,
  `weights/e0-pilot.ngcpol` = m8). Shared files touched, marked `policy1`: `src/lib.rs` (one line), `examples/e0.rs`
  (`--policy`).
- Data, environment, checkpoints, records: `~/.cache/ngc-policy1/{venv,data,runs}` (outside the repository; survives
  a reboot). Nothing is running.
- Result: matches the scripted pilot at 10 to 360 decisions a second up to 200 ms (75 of 75); worse at 2 to 4 a second
  and at 400 ms; not beaten by trial (ES stuck on a plateau). Next: "Improvements" (a GRU for the slow cells first).

## What this is

The user, 2026-11-23: "make the scripted pilot a local decision model, small and quick to respond to the updating
yaml." Read here (the orchestrator's reading, to be corrected by him) as **a small trained policy network**: it reads
the same YAML frames through the crate's parser, writes the same action document, and runs in Rust inside
`ngc-arena`. Not a port (the JS game has no such thing): the whole of it is a native feature.

```text
cd native
W=tools/arena-policy/weights/e0-pilot.ngcpol
cargo run --release -j 4 -p ngc-arena --example e0 -- --policy $W --one 0 30 0          # one flight
cargo run --release -j 4 -p ngc-arena --example policy -- grid $W                     # the grid
cargo run --release -j 4 -p ngc-arena --example policy -- client $W --port 7360 --rate 30   # over the socket
```

## The encoding (goal 1): `e0-obs/4`, 140 numbers in, 7 out

`ngc_arena::policy::Encoder`: `read(&str)` folds a frame (full or delta) with the crate's own `yaml::parse` and
`feed::fold`, exactly as the scripted pilot does; `encode()` turns the frame it holds into numbers once a decision.
Its only inputs are `&str`.

**Per frame (40 numbers)**, each scaled to about one: the HUD (rotor %, torque, ground speed, vertical speed, height
over the ground twice (linear and log), on the skids, flying, the spool-up hint, the assist), the panel when in view
(slip ball, attitude pitch and bank, turn rate, each with a "seen" bit: a gauge out of view is 0 and its bit 0), the
ground's drift when low (with its bit), the velocity over the ground in the nose's axes (the drift when low, else the
speed along the nose), the head (yaw, pitch), the destination when it is in `view` (a bit; its bearing as sine and
cosine, its elevation, the range estimate's log and its band's share), the navigator's destination (distance log and
linear, relative bearing as sine, cosine and degrees, the elevation it would be at), the briefing card's distance,
and fine scales for the last metres (distance / 10 m, ground speed / 2 m/s, height / 5 m, vertical speed / 200 fpm).

**The input (126)**: those 40 for the frame it answers, for the frame of its previous decision, and for the frame of
about a second ago (the newest it read at least 1 s before); and its loop (6): the frame interval (from `t`), its
measured delay (from `ack`, the scripted pilot's own estimator), the loop gain both give, "first decision", the time
since it last saw the destination, the interval again on a finer scale; and running averages over 3 s and 10 s of
seven frame numbers (vertical speed, height, distance and ground speed on their fine scales, the velocity in the
nose's axes, the slip ball): 14 numbers.

**Why these, and what is left out on purpose** (each choice was flown; the numbers are in "Networks tried"):
- *The navigator* is a sense of place: nothing in a frame says where the destination is once it leaves the view
  (ARENA.md: what limits the language model is "memory and a sense of place"). A person keeps that in his head from
  the briefing card, the compass, his speed and each sighting; the encoder keeps it the same way (the same dead
  reckoning as the scripted pilot: the card's bearing and distance, heading and ground speed, the drift when low, each
  sighting's bearing and its distance from the elevation angle when steep). It is memory built from the text only,
  and it decides nothing: every axis, the head and the button come out of the network.
- *Three frames* (now, the last decision's, a second ago) give rates and trends (is she sinking faster, is the drift
  growing) without a recurrent network.
- *The running averages* (added in /4) are a recent impression: "I have been hovering over the pad for a while",
  "she has been sinking". With three frames only (/3) the network hovered over the pad at 3 to 4 m at 5 frames a
  second and never let down (the scripted pilot's let-down lives in its collective's integrator, which a
  memoryless network cannot rebuild); with the averages it lands 5 of 5 there.
- *Its own last action is NOT an input, and neither are the frame's `controls`* (the stick's position as applied).
  Both were tried (e0-obs/1 and /2): with its own last decision in the input the network learns "do what I did last
  time, a little changed" (validation error falls fivefold) and then flies it into oscillation and crashes, the
  well-known copycat failure of imitation; the teacher's integrators, which made that input look necessary, are
  instead learned as a function of the flight condition (the trim a speed and an attitude need), which is what they
  settle to. A person sees his hands, so the feed keeps `controls`; this entrant chooses not to read them.

**Out (7)**: cyclic x and y (clamped to 0.7 as the scripted pilot does), collective (0..0.9), pedals (0.8), head yaw
/ 150 deg and pitch / 90 deg (clamped to -80..-9 deg), and `sas_on` (a logit: pressed when > 0; the one button E0
needs). Written as the same action document the scripted pilot writes.

**The proof that it sees only the frame** (`tests/policy.rs the_encoding_sees_only_the_frame`): two sessions with the
same destination but other dice (seeds 0 and 5), 0.3 % less fuel (below the gauge's resolution) and the airframe 2 mm
aside, flown by the same scripted pilot at 10 frames a second: their digests differ at the end, their first 128
frames (12.8 s) are the same text, and the encoder's 140 numbers are the same bits for each of them. The type is the
first proof (the encoder's methods take `&str`); the test shows nothing else leaks in (no shared global, no clock).

## The data (goal 2)

`policy gen`: the scripted pilot (`pilot.rs`, unchanged) flies E0 in process; an [`Encoder`] reads the same text and
each decision becomes one row: the encoder's numbers, the teacher's answer as numbers, the flight and its rate. Per
flight, drawn at random:
- **the start**: half from HOME ISLAND (E0's own five destinations), half from the other islands' routes that the
  scripted pilot lands at 30 a second (`policy routes`: 81 routes from 17 islands; 21 fly through high ground at the
  pilot's height law and are left out); seeds >= 100 only.
- **held out, never flown in training**: islands 4, 7, 10, 13, 16 (29 routes, `policy held`), and every seed below
  100 (the grid's five are seeds 0..4).
- **the rate** from 360, 120, 60, 30, 30, 10, 10, 5, 4, 3, 2 frames a second, **the delay** from 0, 0, 100, 200, 300,
  400 ms (the conditions it will be used at; 1 a second and 800 ms and more are left out: untrained, measured below).
- **disturbances**, so that it sees recoveries and not only good flying: a slow random walk added to every axis of the
  sent action (an Ornstein-Uhlenbeck process, 1 s, its size drawn per flight from 0 to 0.12 of full travel, the
  collective at 0.3 of that; none in a fifth of the flights), and in half the flights gusts that push the airframe
  (about one every 8 s once above 8 m: 2 m/s across and 0.7 m/s up or down, a standard deviation). The label is the
  teacher's clean answer; the disturbance is on the stick, as the gust is on the airframe.
- rows thinned at high rates (each kept with probability min(1, 10 / rate)), so a 360-a-second flight does not
  outweigh fifty slow ones.

1000 flights (667 delivered under the disturbances): 1.58 million rows, 4.4 minutes on 12 threads.

**The cure for imitation's drift, tried: DAgger** (`--learner W --beta B`: the learner flies a share of the flights,
the teacher reads the same frames from the first one and says what it would do). It did not help here, and why is
worth knowing: the scripted pilot's answer contains three integrators (the cyclic's two, the collective) whose value is
the history of *its own* flight; shadowing a learner that flies differently, its integrators wind up on errors it did
not cause, and its labels stop being a function of anything the learner can see (validation error 0.25 against 0.05
for its own flights). A teacher re-synchronised to the learner's last action (`sync`, tried in round 3) makes the
labels consistent but needs the learner's own action as an input, which brings back the copycat failure.

## Networks tried (goal 2), each flown on four cells of the grid (five starts each)

| Net | Encoding | Trained on | Validation loss | 30/s 0 ms | 30/s 200 ms | 5/s 0 ms | 5/s 200 ms | What it did |
|---|---|---|---|---|---|---|---|---|
| m0 | /1: one frame back + its last action as sent (with the disturbance) | 600 teacher flights | 0.018 | 1/5 (845) | - | - | - | flew, hovered 3.5 m over the pad and did not let down |
| m1 | /2: + fine scales, its last action as decided | 800 teacher flights | 0.0014 | 0/5 | 0/5 | 3/5 | 0/5 | copycat: tiny error, oscillating cyclic, crashes |
| m2 | /2 | + 800 DAgger flights | 0.20 | 0/5 | 2/5 | 2/5 | 0/5 | labels of a shadowing teacher are not learnable |
| m3 | /2 | teacher synced to the learner's action | 0.011 | 0/5 | 0/5 | 2/5 | 0/5 | never lifted: the collective's ramp (0.005 a frame) is below its precision |
| m4 | /2, outputs as rates from its last decision | the same | (outliers) | 0/5 | 0/5 | 0/5 | 0/5 | unstable |
| **m5** | **/3: three frames, no own action, no controls** | **1000 teacher flights** | **0.050** | **5/5 (897)** | **5/5 (950)** | 0/5 | 1/5 | flies and lands at 30/s; at 5/s hovers over the pad |
| m6 | /3 | + 800 DAgger flights (learner m5 60 %) | 0.25 | 4/5 (6) | 1/5 | 2/5 | 2/5 | worse at 30/s, more torque breaks |
| m7 | /3 | 1000 + 500 low-rate (10..2/s) teacher flights, the last 15 m weighted x5 | 0.020 | 5/5 (885) | 5/5 (916) | 2/5 | 0/5 | 3/s 0 ms: 1/5 |
| **m8** | **/4: + running averages over 3 s and 10 s** | **the same, new data (d9, d10)** | **0.017** | **5/5 (883)** | **5/5 (888)** | **5/5 (880)** | 2/5 | 3/s: 2/5 at 0 and 200 ms |

The lesson, for the next event's policy: **imitate from the observation, not from the action**. A network that sees
its own last action learns to repeat it; one that sees only the frames learns what a flight condition asks for (the
integrators' trim is a function of speed and attitude in steady flight, which is what they settle to); what the
integrators remember beyond that (how long it has been over the pad) a few running averages of the frames supply. A
plain perceptron on three frames and those averages was enough; a recurrent network was not tried (see Improvements).

## The trial in the simulator (goal 3)

`policy es`: evolution strategies on every weight (antithetic pairs, centred ranks), the fitness the event's own score
over a batch of eight training starts at random rates (60 to 2 a second) and delays (0 to 400 ms), the same batch for
the whole population, from the imitation weights.

| Run | From | Noise on the weights (sigma) | Step | Result |
|---|---|---|---|---|
| es1 | m5 | 0.02 | 0.001 | generation 0: the unperturbed net 42 (4 of 8 delivered), the population's mean -1404, its best -700: two percent of noise on the weights breaks the flight; stopped after one generation (147 s a generation: the broken members fly to the 600 s limit) |
| es2 | m5 | 0.004 | 0.0001 | time limit 300 s in the trial; generation 0: 2 of 8 delivered, then from generation 1 every member of every batch timed out hovering (-400 each): a plateau with no slope; stopped at generation 7 |

**Not beaten by trial.** The event's score is a cliff (a delivery is worth about 900, everything else -400 to -2000),
and the imitation policy sits on a narrow ridge of it: small changes to its weights land it less often, and once a
batch's members all hover to the time limit they tie and the ranks carry no direction. What it would take: a shaped
fitness for the trial only (distance and height left at the end, sink at touchdown; declared, the ladder still scores
the event's own table), many more starts a generation (the variance of eight flights swamps the differences), or a
gradient method on the network's outputs (PPO with a Gaussian policy around the imitation weights) rather than on
its weights. Each is a day and its compute; the imitation's own improvements (/3 to /4 above) bought more for less.

## The forward pass in Rust (goal 4)

`ngc_arena::policy::{Mlp, PolicyPilot}`: the weights file (`NGCPOL 1`: a text header with the encoding's version,
what it was trained on and `dims`, then little-endian f32: input mean, input spread, each layer's weights and
biases) is read by `Mlp::from_bytes`; `forward` normalises the input and does three matrix products (tanh, tanh,
linear) in plain Rust, no dependency. `PolicyPilot` has the scripted pilot's interface (`read`, `act`, `decide`),
so it runs wherever a frame is text: in process (`policy::fly`, the same loop as `harness::run_with`: the scripted
pilot through both gives the same digest, b887955b76231bee for seed 2 at 10 a second, the findings' own), in `e0`
(`--policy W`), and over the socket (`policy client W --port P`). Test `the_weights_file_and_the_forward_pass` checks
the format and the arithmetic against a hand computation; `the_committed_policy_flies` lands seed 0 at 30 a second.

**Size**: 35,463 weights (+ 280 numbers of normalisation), dims 140 -> 128 -> 128 -> 7; the file is 143,211 bytes.
**Decision time** (`policy time`, release, measured while the user's benchmark ran, load average 10 on 32 threads):
the forward pass alone 11.4 us; **a whole decision at 360 frames a second (parse the YAML, fold the delta, encode,
forward, write the action) median 14.6 us, p99 31.6 us, max 154 us**, against the 2,778 us of a frame: it answers
every one of the 360 frames a second with 99 % of the frame to spare. The scripted pilot's whole decision is 3.7 us
median (13.5 p99): the network costs about 11 us more. A network twice as wide (m9, 256 x 256, 104,000 weights) took
51 us a decision over a grid and flew no better.

**Over the socket** (`serve --clock real --seed 0 --port 7391` + `policy client W --rate 30`): delivered, score 908 in
112.7 s (the scripted pilot's run in native-arena.md: 945 in 113.6 s); 3,384 frames, 30.0 a second; tick to the
client's read median 0.15 ms, p99 0.28 ms; a decision median 23.5 us, p99 53.4 us; the record (3,384 actions) replays
in process to the same digest, 3f8033b55b17bf98.

## Its place in the tables (goal 5)

**The responsiveness grid** (`policy grid W` and `policy grid teacher`: E0's five starts, seeds 0..4, which it never
trained on; delivered out of 5, the scripted pilot first, **the trained network bold**). The scripted pilot's row is
the findings' own (native-arena.md), re-flown through `policy::fly`: the same 54,664 simulated seconds.

| decisions a second \ delay | 0 ms | 100 ms | 200 ms | 400 ms | 800 ms | 1500 ms |
|---|---|---|---|---|---|---|
| 360 | 5 / **5** | 5 / **5** | 5 / **5** | 5 / **5** | 0 / **4** | 0 / **0** |
| 120 | 5 / **5** | 5 / **5** | 5 / **5** | 5 / **5** | 1 / **3** | 0 / **0** |
| 60 | 5 / **5** | 5 / **5** | 5 / **5** | 5 / **4** | 0 / **1** | 0 / **0** |
| 30 | 5 / **5** | 5 / **5** | 5 / **5** | 4 / **2** | 0 / **0** | 0 / **0** |
| 10 | 5 / **5** | 5 / **5** | 5 / **5** | 5 / **0** | 0 / **0** | 0 / **0** |
| 5 | 5 / **5** | 5 / **5** | 4 / **2** | 5 / **3** | 0 / **0** | 0 / **0** |
| 4 | 3 / **4** | 5 / **3** | 5 / **0** | 5 / **3** | 0 / **1** | 0 / **0** |
| 3 | 4 / **2** | 5 / **1** | 3 / **2** | 3 / **3** | 0 / **1** | 0 / **0** |
| 2 | 4 / **2** | 3 / **1** | 3 / **2** | 3 / **1** | 0 / **0** | 0 / **0** |
| 1 | 3 / **0** | 2 / **0** | 1 / **0** | 2 / **0** | 0 / **0** | 0 / **0** |

| Region of the grid | Scripted pilot: delivered, mean score | Trained network |
|---|---|---|
| 5 or more a second, 0..200 ms (18 cells) | 89 / 90, 844 | 87 / 90, 812 |
| 10 or more a second, 0..200 ms (15 cells) | 75 / 75, 864 | 75 / 75, 868 |
| 5 or more a second, 400 ms (6 cells) | 29 / 30 | 19 / 30 |
| 2..4 a second, 0..400 ms (12 cells; 2, 3 and 4 trained) | 46 / 60, 389 | 24 / 60, -218 |
| 1 a second (6 cells; never trained) | 8 / 30 | 0 / 30 |
| 800 ms (10 cells; never trained) | 1 / 50 | 10 / 50 |
| all 60 cells | 173 / 300, -59 | 140 / 300, -157 |

Mean scores per cell at 10 or more a second and 0..200 ms: 795 to 888 (the scripted pilot: 751 to 908).

**Beside the language model** (ARENA.md "Built so far"; not the same grid: Claude Haiku 5.5 decides 0.4 to 1.2
times a second with 0.9 to 2.8 s from frame to effect, so it flies through the declared inner loop): its best setup
landed 4 of 5 at about a third of the scripted score; the trained network lands 5 of 5 at the scripted score where
it is fast (every cell at 10 or more a second and 200 ms or less) and, like the scripted pilot, cannot fly the bare
controls at the language model's delays (0 of 5 at 1500 ms at every rate, 0 of 30 at one decision a second).

**Matched, not beaten.** Where it was trained most (5 to 360 decisions a second, up to 200 ms), it matches its
teacher: the same 75 of 75 at 10 a second and faster with 200 ms or less, the same mean score there (868 against
864), 87 of 90 against 89 of 90 down to 5
a second. Where decisions are slow (2 to 4 a second) or late (400 ms) it is clearly worse (24 of 60 against 46 of
60; the failures are time-ups hovering over the pad, the let-down not begun), and at one decision a second it never
lands. Off its training conditions in the other direction it is better: at 800 ms (never trained) it lands 10 of 50
where the scripted pilot lands 1 (it flies the approach more gently than the law at that delay). The trial in the
simulator did not move it (goal 3).

**Starts it never saw** (`policy held`: the 28 routes from the five held-out islands that the scripted pilot lands,
seeds 0..7):

| Rate, delay | Scripted pilot | Trained network |
|---|---|---|
| 30 /s, 0 ms | 28 / 28, 893 | 25 / 28, 712 (1 crash, 2 time-ups) |
| 30 /s, 200 ms | 27 / 28, 737 | 24 / 28, 644 |
| 5 /s, 0 ms | 27 / 28, 798 | 23 / 28, 563 |
| 5 /s, 200 ms | 18 / 28, 173 | 13 / 28, -88 |

It generalises to islands it never flew from, a little below its teacher: its crash is DRIFTWOOD to FORGE (island 13,
over high ground), the route the scripted pilot also loses at 200 ms; its time-ups at 30 a second are ECHO to SANDBAR
and ECHO to SOUTH REEF (island 16), hovering over the pad without letting down.

**The ladder's records** (`policy results W DIR`: the session's record and `ngc-ladder`'s result record for each of
E0's five starts at 30 a second, every record replayed to its digest; written to `~/.cache/ngc-policy1/runs/records`):
5 of 5 delivered, 922, 906, 896, 783, 906. The entrant record declares what it is:

```json
{"record": "entrant", "format": 1, "id": "policy-e0-d81f1277", "kind": "anchor",
 "name": "The house pilot as a trained network (policy1)",
 "declares": {"kind": "trained-policy", "network": "multi-layer perceptron [140, 128, 128, 7], tanh, 35463 weights",
   "encoding": "e0-obs/4", "weights_fnv1a64": "d81f12770ea8f67e",
   "trained_on": ["kind trained-policy (imitation of the scripted pilot, pilot.rs)",
                  "data d9.bin d10.bin (2078841 rows, 1500 flights)"],
   "held_out": "islands 4, 7, 10, 13, 16 (never flown in training); seeds 0..99 (the grid's dice)",
   "harness": "ngc-arena policy.rs PolicyPilot (frame text in, action text out; nothing else)",
   "decisions_per_s": 30.0, "added_delay_ms": 0.0}}
```
(`kind: anchor`: a player of fixed strength through the public interface; the declaration says it is a trained
policy, so a table can keep it apart from the hand-written anchor.)

## For those who follow (goal 6)

**A second event's policy, with the same tools** (the soldier's seat, `native-soldier1.md` §11: its actions are the
control table's axes `move_x move_y look_yaw look_pitch` and buttons, its seat's readings `heading_deg`, `stance`,
`speed_ms`, `sights`, `rounds`...):
1. A scripted teacher that reads only that seat's frame text (as `pilot.rs` does for the Huey), and an event with a
   score (a rifle course: targets hit, time; a walk to a point: arrival, time, falls).
2. An encoder for the seat (a second `Encoder`, its own `ENCODING` string, e.g. `e1-foot-obs/1`): the seat's
   readings scaled to about one, a "seen" bit for every key that can be absent, the targets in `view` as a fixed
   number of slots sorted by bearing (a list of things has no fixed length: give the nearest k, each with a present
   bit), the frame of the last decision and of a second ago, the loop's interval and delay. **No own action and no
   applied controls** (the copycat lesson above); a navigator if the task needs a sense of place.
3. `gen` with the seat's session and the disturbances that matter on foot (a push, a stumble: noise on the move and
   look axes), `train.py` unchanged but for `N_OBS`, `N_ACT`, `NF` and the output weights, `fly`/`grid` unchanged
   (they take any decider: frame text in, action text out).
4. The buttons as logits with a threshold (as `sas_on`); a button held over many frames (aim) as an axis-like output
   0..1 thresholded at 0.5.

**What would make it unfair, and how the encoding guards against it:**
- *Anything not in the frame*: the encoder's only inputs are `&str` (the type), and the test
  `the_encoding_sees_only_the_frame` shows two sessions with different hidden state and the same frames give the
  same numbers. A second event's encoder needs the same test.
- *Training on the match's own seed*: the dice of a rated match are drawn by the server (F10); this policy trained
  only on seeds >= 100 and never on islands 4, 7, 10, 13, 16. A ladder should rate it on seeds it never saw.
- *Training on hidden state as labels*: the labels are the scripted pilot's answers, which come from the same text;
  the disturbances (gusts) use the session's state only to push the airframe, never as an input or a label.
- *Its speed*: it answers in microseconds; F6 makes speed part of the result, and the ladder's profile shows its
  delay. A trained policy is declared as one (`kind: trained-policy` in the entrant record), so a table can keep
  "a model that thinks" and "a specialist that reacts" apart (F8).

**If he meant a small local language model** (the orchestrator's question to him): the same `fly` / `client`
interface takes it (frame text in, action text out). It would need a model that fits this PC's card (an RTX 5080,
16 GB: a 1 to 8 billion-parameter model at 4 or 8 bits) served locally (llama.cpp or vLLM), about 100 to 300 tokens a
second written and a few thousand read, so an answer of 40 tokens to a full frame of 380 takes 0.2 to 0.5 s: on the
edge of the grid's 400 ms, so it needs the arena-bot's inner loop as Haiku does; a fine-tune (LoRA) on
(frame, scripted answer) pairs from `gen` (the rows' text, not their numbers: `gen` would write the frame text and the
action text beside the numbers) would teach it the format and the law. A day to set up, a few hours of training on
the card when no benchmark runs.

**Requests (exact signatures).**
1. ngc-arena (owner): a decider trait in the crate so that `harness::run`, `examples/client.rs` and `serve` take any
   entrant without each runner growing a flag: `pub trait Decider { fn read(&mut self, frame: &str) -> bool; fn
   act(&mut self) -> String; }` implemented for `pilot::Pilot` and `policy::PolicyPilot`, and `harness::run_with`
   taking `&mut dyn Decider`. `policy::fly` is that loop for now (the same as `harness::run_with` without the costs
   and the record).
2. ngc-ladder: an entrant kind for a fixed trained policy, or the declaration's `kind: trained-policy` inside
   `anchor` as written here (`policy results`).
3. The workspace: none (no dependency was added; the forward pass is plain Rust).

## Native departures

All of it is native work with no JS counterpart (the JS game has no arena and no trained pilot); nothing in any other
crate, the program or the JS changed. Within the arena:
- **A second house entrant**: the trained network beside the scripted pilot. The scripted pilot is unchanged and
  stays the reference (`pilot.rs` untouched; its grid re-flown here gives the same 54,664 simulated seconds). To fly
  the old one: `policy grid teacher`, `e0 --one` without `--policy`, the `client` example.
- **The entrant reads `controls` but its network does not**: the feed gives the stick's position as a person feels
  it; the encoder leaves it out by choice (the copycat lesson). Nothing in the feed or the rules changed.
- **The trial's time limit**: `policy es` flew E0 with a 300 s limit (`--limit`) to make hovering members cheaper; every
  number in the tables is from the event's own 600 s.

## Improvements

**Made (beyond the brief's letter):**
- The encoding's version is in the weights file's header and checked by the test; the weights' FNV-1a hash names the
  entrant in its ladder records, so a table can tell two trainings apart.
- A navigator (a sense of place built from the text) and running averages (a recent impression) in the encoder: the
  two things ARENA.md found missing in the language model ("memory and a sense of place"), given here as numbers.
- The runner (`policy::fly`, `fly_session`) takes any decider (frame text in, action text out) and the training
  tools are generic over it: the grid and the held-out table fly the scripted pilot and the network the same way.
- `policy routes`: which starts from every island the scripted pilot can fly (21 of 81 routes fail: its height law
  flies 5 m + 8 % of the distance over the ground and meets high ground; see below).

**Seen, not done (a sentence each on what it takes):**
- *The low and late cells* (2 to 4 a second, 400 ms): the failures are a hover over the pad without the let-down.
  A small recurrent network (a GRU of 32 to 64 units in place of the running averages, trained on sequences of the
  same rows with the frames' interval as an input) is the next thing to try; a day.
- *Beating the teacher by trial*: a shaped fitness for the trial only (distance and height left at the end, sink at
  touchdown), 32 or more starts a generation, or PPO with a Gaussian policy around the imitation weights; a day and
  some hours of the processor, with the card when no benchmark runs.
- *The scripted pilot's height law* flies into high ground on 21 routes (`policy routes`): a terrain look-ahead from
  the islands' widths and elevations in `view`; then the policy can be trained on those routes too.
- *A faster forward pass*: the 11 us forward allocates a vector per layer; fixed buffers and a transposed layout
  would bring it to 3 to 5 us (it does not matter at 360 a second: 14.6 us of 2,778).
- *A decider trait in the crate* (request 1 above), so `serve`, `client`, `harness` and the ladder's runner fly any
  entrant without a flag each.
- *The assist's slip term* (native-arena.md, the suspected JS defect): the network learned the scripted pilot's
  pedal work-around for it; if the defect is confirmed and an option added, the data should be regenerated.

## What I did not verify
- Real-clock flights over the socket: one (seed 0 at 30 a second); not the grid over the socket.
- The decision times were measured while the user's benchmark and other agents loaded the processor (load average
  about 10); a quiet machine will read lower, not higher.
- The grid has five starts a cell: 5 of 5 against 4 of 5 is not a real difference, 75 of 75 against 75 of 75 and 24
  of 60 against 46 of 60 are.
- The graphics card was not used (a benchmark ran the whole time); training is CPU-only PyTorch 2.15 in
  `~/.cache/ngc-policy1/venv` (about 45 s for 30 epochs on 2 million rows, 12 threads).
- The datasets are not in the repository (`~/.cache/ngc-policy1/data`, 2 GB); `gen` with the same `--seed0` remakes
  them bit for bit only if the session and the scripted pilot are unchanged.
- No person has flown against it, and no language model has been tried on the same encoder.
