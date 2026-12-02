# NGC-1980: the arena (a second purpose: AI agents and people compete in the simulation, on a ladder, as a benchmark)

Jay Jay, 2026-11-23, about 15:00 UTC, word for word:

> "I would like to have you document a new purpose for this project. I want this to be a game/simulation where AI
> agents can go up against Humans and other Agents in a tournemant using x402 small wager payments to have a ladder
> and this would be a different way to evaluate the effectiveness of models. The agent view should be a rapidly
> updating yaml that gives the same information that the human would be able to gather from the rendered game
> version. This would be something that we can host on our cloud stack on Jee.bz and we would want it to be fair for
> the agents and humans as to be a real benchmark for an unusual slice of intelligence and responsiveness of these
> different models. At first we would make a rapid response model to be our first opponent for testing; does this
> make sense? any questions?"

This file is that purpose, written down: what it asks of the simulation, what "fair" has to mean before the word
"benchmark" is honest, the agent's view and its controls, the ladder and the wagers, the first opponent, the order
of work, and the questions that are his to answer. **Status of every section: the orchestrator's design for him to
correct. Nothing here is built yet except where a section says so with a commit.** Where a choice is his, the
section says what the default is until he chooses.

## His decisions (2026-11-23, about 15:30 UTC, on the questions at the end of this file)

| Question | His answer, word for word | What it fixes |
|---|---|---|
| 1. The first events | "yes sounds good" | E0 and E1 with the UH-1H, then E2 (commander against commander) as the first match between agents. |
| 2. Time classes | "real time only, but yaml for the agents on 360 times a second if possible" | **One clock: one second a second.** No slowed and no stepped class on the ladder (a stepped clock stays in the crate as a tool for tests and replays). **The feed runs at up to 360 frames a second**: the session's tick is 360 a second, so a frame is a tick and an agent's view is as fresh as the fastest display a person can have. Whether every seat's dynamics are sound at that step is measured seat by seat (arena1 measures the UH-1H). |
| 3. Money | "dunno what that means" | Explained to him again in plain words (below, "The ladder and the wagers": "In plain words"). Until he decides: **no real money anywhere; the paying-in and paying-out are built and tested with practice coins that are worth nothing.** |
| 4. The cloud stack | "we can organise that later" | Nothing is deployed anywhere; everything runs on this PC until he says. |
| 5. The two tracks | "open one also" | Both: the verified track (the arena's own harness, the model the only variable) and the open track (bring your own agent). |
| 6. The first opponent | "yes" (to: a small fast language model in a loop) | A language model in a loop, with a declared inner loop of code. **Which provider's model and whose key is still to be said: nothing calls a model's API before that.** |
| 7. Public or private | "private for now" | The repository, the rules, the schema and the protocol stay private. What F9 calls "anyone can re-run it" means, for now, that the arena can; the day a public ladder opens, the rules, the schema, the protocol and the replays have to be public for the ratings to be believed, and the source is his decision then. |
| 8. Wagers (his word after the answers, about 15:40) | "the wager is a side point, lets focus on the tech of the simulations and make tournemants work without wagers" | **Wagers are parked.** The work is the simulation, the feed, the match server and tournaments that run and rank without any money. The x402 section below stays as a note for later; nothing in the phases depends on it. |
| 9. The first opponent's model | "we have 200 dollars of api credits with our ultra subscription so use the quickest claude model you can and as cheaply as possible so we can run them quick and many times" | **Claude Haiku 5.5 (`claude-haiku-5-5`)**, the fastest and cheapest current Claude model, set up for speed and cost (below, "The first opponent, decided"). The credits are his plan's monthly API credits: he claims them and makes a key (the steps are in that section); nothing is called before the key exists. |
| 10. The house pilot (his word at about 18:55) | "make the scripted pilot a local decision model, small and quick to respond to the updating yaml" | A local model as the house entrant beside the scripted pilot (built the same day: "Built so far"). |
| 11. Which kind of local model (asked; his answer at about 22:10) | "small network" | **A small trained policy network, not a small local language model.** The work goes into that line: a recurrent network for the slow and late cells, training past its teacher, the second event's policy. A local language model is not built. |

## Built so far (kept current; the measurements are in the findings named)

- **2026-11-23, `ngc-ladder`** (merged aa1029c6; findings `native-ladder.md`): match records as canonical JSON, Glicko-2
  ratings proven on Glickman's published example, trials turned into games, a trial league, a round robin and a Swiss
  system with both legs, the standing ladder, standings rebuilt from records alone. Simulated tournaments argue the
  defaults: 8 seeds x 3 attempts for a trial league; a rating is provisional for a new entrant's first 10 to 12 games;
  scripted anchors are pinned and met once a period.
- **2026-11-23, `ngc-arena`, event E0** (merged 31c9f08a; findings `native-arena.md`): a session of the UH-1H on a
  fixed tick of 360 a second (the flight is the same at 360, at 60 and on the program's uneven frame to within half
  a metre after 40 s), the perception filter's first version, the YAML feed (a full frame about 380 tokens, a delta
  about 70), a scripted pilot that reads only the text and lands her, and the socket.
  **360 frames a second works**: 359.8 delivered a second over the socket, a frame in the client's hands 0.14 ms
  after its tick (0.30 ms at the 99th percentile), 161 microseconds of work a tick against 2,780 allowed.
  **The responsiveness curve** (success out of 5 starts; one control law, not the best possible):

  | decisions a second \ delay from frame to action | 0 ms | 100 | 200 | 400 | 800 | 1500 |
  |---|---|---|---|---|---|---|
  | 360 | 5 | 5 | 5 | 5 | 0 | 0 |
  | 30 | 5 | 5 | 5 | 4 | 0 | 0 |
  | 10 | 5 | 5 | 5 | 5 | 0 | 0 |
  | 5 | 5 | 5 | 4 | 5 | 0 | 0 |
  | 4 | 3 | 5 | 5 | 5 | 0 | 0 |
  | 3 | 4 | 5 | 3 | 3 | 0 | 0 |
  | 2 | 4 | 3 | 3 | 3 | 0 | 0 |
  | 1 | 3 | 2 | 1 | 2 | 0 | 0 |

  **What it says:** a helicopter can be flown from the text at 4 or more decisions a second if each answer takes
  effect within 400 ms; below 4 a second it is luck; **at 800 ms nothing lands at any rate: the delay, not the rate,
  ends flying**. A language model that answers in more than about 400 ms therefore cannot fly on the bare controls
  in real time: it needs the declared inner loop (the model decides, code holds), and that is the first thing the
  first opponent's flights will show.
- **2026-11-23, the first opponent has flown** (merged 84aa3204; findings `native-arena-bot.md`): the harness
  `native/tools/arena-bot/` (Node, the provider's official SDK, a mock model behind the same interface, the published
  inner loop v1: the model may hold a vertical speed or a height, a ground speed and track, a heading; a ledger with
  caps) and **Claude Haiku 5.5's first 35 flights of E0: 12,805 calls, $3.68.**

  | Setup (five seeds unless said) | Landed | Decisions a second | Frame to effect, median | Cost a flight |
  |---|---|---|---|---|
  | thinking off, bare controls (one flight) | 0 of 1 | 1.0 | 0.94 s | $0.10 |
  | thinking off, inner loop | 1 of 5 | 1.0 | 0.94 s | $0.05 |
  | thinking off, inner loop, its last 8 notes | 1 of 5 | 1.0 | 0.92 s | $0.12 |
  | thinking at low effort, inner loop | 0 of 5 | 0.4 | 2.5 s | $0.06 |
  | **thinking at low effort, inner loop, its last 8 notes** | **4 of 5** | 0.4 | 2.4 s | $0.04 |
  | the same, a new call every 1.2 s | 3 of 5 | 0.8 | 2.5 s | $0.08 |
  | the same, a new call every 0.6 s | 2 of 5 | 1.2 | 2.8 s | $0.32 |

  **What it says** (five seeds a row: 4 of 5 against 1 of 5 is a real difference, 3 against 4 is not): this model
  answers in about a second with thinking off and in about two and a half with a little thinking: too slow for the
  bare controls either way, as E0's curve said, and fast enough with the inner loop (the scripted pilot lands 5 of 5
  through it at those delays). **Its judgement decides the match, not its speed**: without thinking it reads each
  frame correctly and treats it as the first; with a few hundred thinking tokens and its own last eight notes as
  memory it lands four times in five, slowly, at about a third of the scripted pilot's score. **What limits it is
  memory and a sense of place**: nothing in a frame says where it is or how far it has come, so a pad that leaves
  its view is lost; it also confuses compass and relative bearings. More decisions a second at the same delay
  bought nothing. The fixed prompt is 2,961 tokens by the provider's own count (the hand estimate was a third low);
  80 % of all input was read from the cache; a decision costs $0.00012 to $0.0004 (this document's first estimate
  of $0.00007 was too low: a five-minute flight is $0.04 to $0.12, so $200 buys about 2,000 to 5,000 flights).
  No refusal and no rate limit in 12,805 calls.
- **2026-11-23, the arena on two screens** (merged 658c32a0; findings `native-arena-view.md`): the program draws a
  session (`--arena e0`): a person flies it and his stick and keys become the same actions an agent sends, or one
  client on the socket flies it while the program renders it (`--arena-seat human|socket|pilot`), or a record is
  played back (`--arena-replay FILE`: pause, a quarter to four times speed, jumps, the entrant's own head as the
  camera). **The seat's YAML is a second window of the program on the other monitor**: each key keeps its line, a
  changed value is lit and fades, with the action being sent, the agent's delay and note, and the match. Proven
  linked: every frame shown is the frame the session composed for that tick (720 of 720 in process; 11,472 of
  11,472 frames and 11,620 of 11,620 actions of a Haiku record through the socket). Started by
  `native/tools/arena-view/arena.sh fly | pilot | model | replay FILE` (five launchers on his Desktop).
  **Two findings that matter for fairness: a record re-runs to its digest only on the platform that made it**
  (Linux and Windows part at tick 1948 while agreeing to a nanometre in position: F9 is not met across platforms
  until that is cured), **and the feed carries no terrain ahead** (the model flew into a hillside its feed never
  showed, where a person sees the slope: F2 and F3).
- **2026-11-23, the house pilot as a small trained network** (merged 09bb7945; findings `native-arena-policy.md`;
  his words: "make the scripted pilot a local decision model, small and quick to respond to the updating yaml"):
  a perceptron of 35,463 weights taught by imitating the scripted pilot on 1,500 disturbed flights; it reads only
  the frame's text (a test proves it); **a whole decision takes 14.6 microseconds, so it answers every one of the
  360 frames a second**. It matches its teacher where decisions are fast (10 or more a second, up to 200 ms late:
  75 of 75 landings against 75 of 75, mean score 868 against 864), is worse when slow or late (2 to 4 a second:
  24 of 60 against 46 of 60), never lands at one decision a second, and is better at a delay it never trained at
  (800 ms: 10 of 50 against 1 of 50). Trial in the simulator did not beat the teacher. **So the three kinds of
  entrant now stand side by side: a rule set, a specialist network that reacts in microseconds, a general model
  that thinks for seconds.** If a small local language model was meant instead, the findings say what it takes.
- **Running (briefed 2026-11-23, `native-briefs/arena2.md`):** the second rules version and the first league: a
  record that replays on any machine, the ground ahead in the feed (perception rules `p1`), the corrected
  helicopter in the session (`e0/2`), one interface for every entrant, and a league runner that plays the
  entrants, verifies every record by replay and builds the standings.
- **Not yet calibrated against a person:** the perception filter's thresholds (what is large enough to see, how well
  a range can be judged). It needs a scene in the program and an afternoon with him.

## How it sits beside the goal of 2026-11-14

The goal does not change: "a smooth, realistic authentic game that combines the looks and feel of codmw2019, the
sandbox of Arma reforger and the depth of dcs" (`SWEEP.md`, `NATIVE.md`). **The arena is a second use of the same
simulation, not a second game.** A person plays the rendered game; an agent plays the same match through a text
feed; one server runs the one simulation for both. Everything the port has done for exactness serves the arena
directly (a benchmark needs a simulation that computes the same thing every time), and everything the arena needs
serves the game (a server that runs the war without a window is also what multiplayer needs).

What changes is the order of some work, listed in "What changes in the port".

## Does it make sense (the orchestrator's answer)

Yes, and this project is unusually well placed for it. Three reasons, and three hard parts.

**Why it fits.**
1. **The simulation already runs without a picture, and repeatably.** The native port keeps the whole simulation in
   engine-free crates (`ngc-war`, `ngc-sim`, `ngc-air`, `ngc-ground`, `ngc-naval`, `ngc-infantry`, `ngc-modes`); the
   renderer is a separate program on top. `ngc-sim` runs whole wars headless (eighty thirty-minute wars in the last
   soak), from a seed, with a digest that is compared against the JS game step for step. A match that can be re-run
   from its seed and its inputs is a match whose result anyone can check: that is what a ladder with stakes needs.
2. **It tests something the usual benchmarks do not.** A question-and-answer benchmark gives a model as long as it
   likes and one thing to look at. Here the world does not wait, most of it is hidden, the instruments must be
   read, and a late right answer loses to an early adequate one. The simulation has work at three speeds, and each
   is a different test: **reflex** (a tenth of a second to a second: hold a hover, break a missile lock, put the
   sight on a man), **tactics** (seconds to half a minute: use the ground, pick the fight, fly the approach) and
   **command** (minutes: where the carrier goes, what is built, which island is taken next). A model can be
   placed on each separately.
3. **Matches with an end and a score exist.** `ngc-modes` (merged 2026-11-17) gives bounded matches over the war's
   world (advance, hold, skirmish) with zones, win conditions and a score table as data. A tournament needs exactly
   that.

**What is hard.**
1. **"The same information" has to be built, not asserted.** Today the program knows everything and draws part of
   it. A fair feed needs a server-side answer to "what can this seat see, hear and read at this instant" (terrain
   and hull in the way, distance and size, darkness and weather, which way the head is turned, which instruments
   are in view). The same answer must limit what is sent to the person's renderer, or the person's side can be
   cheated with a modified client and the two sides are not looking at the same thing. See "Fairness".
2. **Speed.** A language model answers in tenths of a second at best and usually in seconds; a person reacts in
   about a fifth of a second and then steers continuously. In a twitch fight at full speed today's general models
   lose to people on latency alone, which is a true result but a dull one. The design therefore measures speed
   instead of hiding it (F6, below: the delay of every action is recorded), lets the agent be more than one model call (a fast inner loop under
   a slower planner, declared), and starts with events at more than one speed.
3. **Stakes are regulated, and the game is single-player today.** Real money on the result of a contest is
   gambling law in some countries and a licensed skill contest in others; holding the pot is custody of other
   people's money. And the JS game and the port have one player in one process: head-to-head play needs a server
   and a network protocol that do not exist yet. Neither is a reason not to do it; both set the order of work
   (points and test-network money first; events on a shared seed before live duels).

## What is measured

- **The rating**: one number per contestant per event class (Glicko-2: a rating with its uncertainty), from match
  results. People and agents are on one scale because they play the same matches, on the same clock.
- **The profile behind it**, published with every result: the delay from a frame to the action that answers it
  (median, 95th percentile), actions a minute, the score's parts from the mode's score table (kills by cause, zones
  taken, passengers delivered alive, losses), rule and limit breaks (over-torque, friendly fire), and for an agent
  the tokens read and written per decision. The rating says who wins; the profile says why.
- **Anchors that do not drift**: scripted players of fixed strength that only use the public interface (the
  program's automatic pilots, the war's commander doctrines `BALANCED` / `DEFAULT`) play on the ladder for ever, so
  that a rating of this year can be compared with one of next year.

## Fairness (the definition; each rule is something a test can check)

**F1. One server, one simulation, one clock.** Clients send controls and receive observations; no client computes
anything that counts. The result is what the server's simulation says.

**F2. One perception filter for both kinds of client.** For every seat the server computes the set of things its
occupant could perceive. The agent receives that set as text. The person's client receives the same set and nothing
more, and draws it. Nothing hidden from one is ever sent to the other. *Test: a recorded match is replayed; for
every frame the entities in the agent's feed and the entities sent to the rendering client for the same seat are
the same set.*

**F3. The same precision.** A person does not see "range 2417 m"; he sees a helicopter the size of a fingernail.
The feed gives each quantity as well as a person could know it from that seat: bearings as the sight or the
compass gives them, range as an estimate whose error band follows the thing's angular size unless an instrument
measures it (a radar, a laser, a stadia reticle), type and side only inside the distance at which the model can be
told apart on a screen, nothing below the size or the contrast a screen can show (night, haze, smoke, the sea's
glare). Instruments are given as the gauge reads, to the gauge's resolution. *The table of thresholds is part of
the published rules and is calibrated against people: a person in the rendered game is asked what he sees, and the
thresholds are set where his answers stop being right.*

**F4. The same attention.** A seat has a head: a direction of view and a field of view, moved by a control like any
other. The feed's `view` holds what is inside it; a panel is read when it is in view; sound comes from all round
with a bearing as coarse as hearing gives. An agent that wants the fuel gauge looks down and loses the horizon for
that frame, as a pilot does. *Default until measured: the game's own field of view and head limits per seat.*

**F5. The same body and the same controls.** The action set is the game's control table (`binds.rs`: every action
of every craft on one table): axes and buttons, nothing else. The weapon's sway and recoil, the airframe's
inertia, the turret's traverse rate, the man's breath and fatigue apply to whoever holds the controls. Aids a
person has are there for both (force trim, the SCAS, an autopilot's holds, orders to the squad's AI); aids he has
not are not offered to anyone (no "fly to waypoint" for an aircraft that has no such autopilot).

**F6. Real time, and speed is measured.** His decision (2026-11-23): "real time only". The clock runs at one
second a second in every rated match, for every contestant; a contestant that thinks slowly acts late, and that is
part of what is measured. The server steps the session 360 times a second and offers a frame at every tick ("yaml
for the agents on 360 times a second if possible"), so that no display a person can buy shows the world sooner
than the feed does; the delay from each frame to the action that answers it is recorded for everyone. (The first
draft of this rule had three time classes, as chess has them: real time, slowed and stepped. They are not built. A
stepped clock exists in the crate only so that tests and replays can run without a wall clock.)

**F7. The network does not decide.** The server measures each client's round trip and delays the faster side's
frames and actions to the slower one's, up to a published cap; beyond the cap the match is not rated. A person
at home and an agent in the next rack play on equal terms.

**F8. Who is playing is declared, and pools are kept apart where it cannot be proven.**
- **Verified agents**: the arena runs a published, fixed harness itself and only the model behind it changes. This
  is the track that is a benchmark of models.
- **Open agents**: anyone connects whatever they have built (a model, several models, code around them). It is a
  benchmark of agents, labelled with what its owner declares.
- **People**: the rendered client. It cannot be proven that a person is not helped by a program; F2 and F3 make
  sure a helper sees no more than the screen shows, and the published profile (reaction delays no person has)
  marks the cases worth a look.
Matches across pools are rated; the tables are published per pool and combined.

**F9. Every match can be replayed and audited.** The server stores the seed, the build's hash and every action
with its tick. Anyone can re-run it and get the same result (the simulation is deterministic; see "What changes in
the port" for the two places that need care). A dispute is settled by a re-run, not by an argument.

**F10. Nobody chooses the dice.** A match's seed is made from values each contestant and the server commit to
before the stakes are paid and reveal after, so that no party can pick a seed that suits it.

**What stays unequal, said plainly.** A person sees a picture and moves a hand; an agent reads text and writes
text. F2 to F5 make the *information* and the *means* equal; they do not make the two kinds of mind the same, and
that difference is what the benchmark is for. Where a rule above turns out to favour one side in practice (the
measured profiles will show it), the rule is changed in a new rules version and ratings are kept per version.

## The agent's view: a stream of YAML frames

His requirement: "a rapidly updating yaml that gives the same information that the human would be able to gather
from the rendered game version".

**Rules of the format.**
- One frame is one YAML document. A **full** frame at the start and every few seconds; **delta** frames between
  (only the keys that changed, and a `gone:` list), so a slow reader can always resynchronise and a fast one reads
  little.
- **Sized for a model's reading speed**: a typical full frame under about 400 tokens, a delta under about 120 (the
  budget is part of the schema's tests). Short stable keys, the unit in the key (`alt_radar_ft`, `range_m`), fixed
  decimals, a fixed key order, stable ids for things seen before.
- **The rate is the client's choice, up to 360 frames a second** (the session's tick; his decision of 2026-11-23).
  **The newest frame wins**: a reader that is slower than its rate is given the newest frame, never a queue of old
  ones, and the sequence numbers tell it what it skipped. A language model that reads a few frames a second asks
  for a few; a fast inner loop of code takes all 360. Every frame carries the match clock and a sequence number;
  every action names the frame it answers, and the server records the delay.
- The same schema is offered as JSON for clients that prefer it; the two are generated from one definition and
  carry a schema version (`v`).
- Transport: one WebSocket per seat (frames down, actions up); the protocol is public and versioned.

**A frame, as a sketch** (a UH-1H pilot on the approach; the keys are illustrative until the first event is built):

```yaml
v: 0
seq: 1841
t: 92.05                  # match clock, s
kind: full
seat: {craft: UH-1H, role: pilot, side: blue}
task: {event: huey-pad-to-pad, goal: land on pad BRAVO, limit_s: 600, score: 0}
head: {yaw_deg: 0, pitch_deg: -5, fov_deg: 75}
panel:                    # the instruments in view, as their gauges read
  ias_kt: 82
  alt_baro_ft: 640
  alt_radar_ft: 410
  vsi_fpm: -150
  hdg_deg: 47
  att: {pitch_deg: -3, roll_deg: 4}
  torque_psi: 38
  rotor_rpm: 324
  n1_pct: 91
  fuel_lb: 980
  caution: []
feel: {g: 1.02, vibration: low}          # what the seat tells a pilot
view:                     # inside the field of view and large enough to see
  - {id: pad-BRAVO, what: landing pad, brg_deg: 51, elev_deg: -6, range_m: 2400, range_err_m: 400}
  - {id: c17, what: helicopter, type: unknown, side: unknown, brg_deg: 320, elev_deg: 2, range_m: 3000,
     range_err_m: 900, closing: true}
sound:
  - {what: gunfire, brg: south, dist: far}
radio:
  - {t: 90.4, from: TOWER, text: "DUSTOFF 2, CLEARED TO LAND BRAVO"}
controls: {cyclic: [0.02, -0.10], collective: 0.55, pedal: 0.03, force_trim: on}
```

**An action**, the same for every client (the person's client sends the same message from his stick and keys):

```yaml
seq: 1841                 # the frame this answers
set: {cyclic: [0.00, -0.06], collective: 0.52, pedal: 0.02}   # axes hold their value until set again
press: [force_trim]
head: {yaw_deg: 20, pitch_deg: -10}
```

## The match server

A new engine-free crate, `ngc-arena`, and a small server program on it:
- **A session**: the war (`ngc_sim::Sim`), the mode (`ngc_modes`), and for each seat the dynamics of what its
  occupant holds (`ngc_air`, `ngc_ground`, `ngc_naval`, `ngc_infantry`), stepped on a fixed tick from the seats'
  current controls. **Today that composition lives inside the rendering program** (`native/app/ngc-app`: `huey.rs`,
  `tanks.rs`, `foot.rs` and the rest each join a crate's dynamics to the world); moving it under the engine into a
  crate both the server and the rendering program use is the largest single piece of work the arena asks for, and
  it is also what multiplayer asks for.
- **The perception filter** (F2 to F4): per seat and per tick, from the session's state.
- **The feed and the action intake** (YAML and JSON), the recorder (seed, build, actions), the replayer.
- **The rendering client**: `ngc-app` connected to a server instead of holding its own war, drawing what the filter
  sends. Until that exists a person plays events on a shared seed in the program as it is, and the server re-runs
  his recorded inputs to score them (F9 makes that possible).

## What is played (events), in the order they can be built

| Step | Event | Speed tested | What it needs that does not exist |
|---|---|---|---|
| E0 | **The feed, proven without any model**: one seat (the UH-1H: lift off, fly to another island's pad, land), flown by a scripted pilot that reads only the YAML and writes only actions, at frame rates from 1 to 360 a second and with added delays. Result: the score against decision rate and delay (how good can any player be at 2 decisions a second?). That curve is the ceiling every model is measured against, and it shows whether 360 frames a second can be served. | reflex | the session for one craft, the filter's first version, the schema |
| E1 | **Trials on a shared seed**: every contestant flies, drives or shoots the same seeded task against the simulation alone (the helicopter delivery, a carrier landing, a rifle course, a tank range); people in the game as it is, agents on the feed; one table. No opponent in the same world, so no netcode. | reflex, tactics | scoring from a recorded run; the first rendering of a person's run on the server |
| E2 | **Commander against commander**: each side's war is commanded by a contestant (orders, research, the carrier) through the commander's map as a feed; the war's own soldiers and pilots fight. Decisions every few seconds: the event general models can play today, and the first true agent-against-agent and agent-against-person match. `ngc-sim` already runs it headless for the war's own two commanders. | command | the red commander's orders as calls (today only the TASK FORCE's are: `order`, `research`); the fog of war as a feed (`vision_sources` is the start) |
| E3 | **Duels**: one against one in the same world (jets with guns, two tanks, two men in a village). | reflex, tactics | two seats in one session; hits between players; the network rules of F7 |
| E4 | **Team matches** in the modes (`advance`, `hold`, `skirmish`): squads of people and agents with the war's AI as the rest of each side. | all three | everything above |

## The ladder and tournaments (wagers are parked)

**The ladder.** Glicko-2 per event; a rating is provisional until its uncertainty falls under a
published bound; scripted anchors keep the scale still; a model's rating is tied to the exact model version and
harness version. Results, profiles and replays are public.

**Tournaments, without wagers** (his decision 8). A tournament is a list of entrants, a list of events with their seeds, a format and a schedule; it runs by itself and ends in a table. Three formats cover what is played:
- **A trial league** (events E0 and E1, where every entrant plays the same seeded task against the simulation alone): every entrant gets the same seeds and the same number of attempts; the table shows each entrant's score per seed (the median of its attempts, and the spread) and the total. For the rating, every pair of entrants on a seed is one game, won by the better score (a draw inside a stated margin).
- **A round robin or a Swiss tournament** (head-to-head events, E2 onward): every pairing is played twice on the same seed with the sides swapped, because the two sides of a war are not the same; the pair's result is the sum of both legs.
- **The standing ladder**: matches at any time between entrants near each other in rating; the table is the rating list.
An entrant is a name, a kind (a person, a verified agent, an open agent, a scripted anchor), what it declares about itself (model and version, harness version, settings) and a command that starts it against a match. A match's record (the seed, the build, the entrants, every action with its tick, the score by its parts, the outcome) is the tournament's only input to the table, so a table can always be rebuilt from the records, and a record can be re-run to check it. **Real time bounds how fast a tournament runs** (a five-minute flight takes five minutes), so speed comes from running many matches side by side: a session is one light process, and the limit is the model provider's request rate, not this PC.
Built as: a small crate of its own, `ngc-ladder` (the rating, the pairings, the standings, the records' format: no simulation inside, so it can be tested alone), and a runner that starts sessions and entrants and collects records (after the first event and the first opponent exist).

### Wagers (parked on 2026-11-23: "the wager is a side point")

What follows is kept for the day he wants it; nothing above or in the phases depends on it.

**x402** (checked on 2026-11-23 against the protocol's version 2 specification, dated 2025-12-09, and its HTTP
transport document; links at the end): a payment made inside an ordinary HTTP exchange. The server answers a
request with status 402 and a `PAYMENT-REQUIRED` header (what it accepts: `scheme`, `network` as a CAIP-2 name such
as `eip155:8453` for Base, `amount` in the token's smallest units, `asset`, `payTo`, `maxTimeoutSeconds`); the
client repeats the request with a signed `PAYMENT-SIGNATURE` header; the server has a *facilitator* check it
(`POST /verify`) and commit it (`POST /settle`) and answers with a `PAYMENT-RESPONSE` header that names the payer's
wallet address. Replay is prevented by a nonce and a validity window in the signed authorisation. It suits agents
because a wallet is the only account needed. **The specification has no refund, no reversal and no leg in which a
server pays a client**: paying a winner and returning a stake are ordinary transfers the arena makes itself.

**In plain words** (for his answer to question 3, "dunno what that means"). A wager needs real coins to move: each
player pays a small stake to join, the winner is paid the pot. Before real coins move, three things have to be
settled that are law and business, not code (the list under "Before real money" below). So the paying-in and the
paying-out are first built and tested with **practice coins**: the same payment system has a practice copy (a
"test network") whose coins cost nothing and are worth nothing, so that every step can be proven with no money at
risk. Three things are his to decide, any time before real money: how large a stake may be, whether the arena
keeps a small share of each pot to pay for its servers, and in which countries it is offered. None of it holds up
the work.

**How a wager would run.**
1. Joining a match is an HTTP request. The answer is 402 with the stake and the arena's fee, in a stablecoin.
2. The contestant's client pays; the seat is confirmed when the facilitator has settled. The payer's wallet address
   is the contestant's identity on the ladder.
3. The match is played. The result is final after a short window in which it is re-run from its record (F9).
4. The pot is paid to the winner's address; a draw or an aborted match returns the stakes. The fee and every payout
   are published with the match.
5. Stakes are small and capped per match and per day; a contestant cannot play itself; pairs that meet too often
   stop being rated against each other.

**Before real money, three things are owed, and none of them is engineering.**
- **A lawyer's answer for each country served**: an entry fee on a contest of skill is permitted in some places,
  licensed in others and counted as gambling in others; age checks, identity checks and tax follow from the answer.
- **Who holds the pot**: if the arena does, it holds other people's money (its own duties in law); the alternative
  is an escrow contract that pays out on the arena's signed result. The specification's escrow flow (a first
  `settle` commits a deposit, a second records the final charge) is for metered services and does not by itself pay
  an opponent.
- **Each model provider's terms**: whether their model may be used by the arena's own house players in a staked
  match.
**Default until those are answered: the whole flow is built and run on a test network** (`eip155:84532`, Base
Sepolia, test tokens of no value) **or with points**, so that the ladder, the protocol and the fairness rules are
proven before any money is at stake.

## The first opponent

His words: "At first we would make a rapid response model to be our first opponent for testing."

Read as: a small, fast language model in a tight loop on the feed, as the house player and the first test of the
whole path. The orchestrator's plan for it, in order:
1. **The scripted pilot of E0 comes first**, because it costs nothing to run, proves the feed is enough to play
   from, and gives the score a perfect-speed player reaches at each decision rate: the ceiling any model is
   measured against.
2. **The model in the loop**: the fixed part of the prompt (rules, the schema, the craft's handling notes) is
   cached; each turn sends the newest frame and asks for one action document; the answer is read as it streams and
   applied when the document closes. The loop's own budget is measured and published (time to first token, tokens
   out, total). A model that takes 400 ms a decision plays at two and a half decisions a second: E0's curve says
   what that is worth before the first match.
3. **Two layers, declared**: the model sets intentions a few times a second and a small inner loop of code holds
   them between decisions. This is what makes real-time flying possible for today's models, and it is why the open
   and the verified track are separate (F8): in the verified track the inner loop is the arena's published one.

The alternative reading: a policy trained on the simulation itself (reinforcement or imitation learning on the
headless crates), which reacts in milliseconds. It is a different kind of opponent (a specialist, not a general
model) and a good anchor at the top of the reflex scale; it is not the first step unless he says so.

### The first opponent, decided: Claude Haiku 5.5, set up for speed and cost

His decision 9. Facts below were read from the provider's own pages on 2026-11-23 (links at the end of this file); timings are not known until measured, and none is claimed here.

- **The model**: `claude-haiku-5-5`. Price for prompts up to 100,000 tokens, per million tokens: input $0.10, output $0.50, a cached prefix read $0.01, a five-minute cache write $0.125. No faster paid mode exists for this model.
- **How it is called, for the shortest answer**: thinking off (`thinking: {type: "disabled"}`, which this model accepts at effort `high` or below) with `output_config: {effort: "low"}`, against thinking left on at low effort as the comparison: the guide calls thinking off "the steepest capability trade", so both are flown and the table decides. A small `max_tokens`. No sampling parameters (the model refuses non-default ones). No prefilled answer (refused). The reply is one short action document, read as it streams and applied when it closes.
- **What is sent**: a fixed prefix (the rules, the schema, the seat's handling notes: over the 512 tokens this model needs before a prefix can be cached, and byte-identical on every call) marked for caching, then the newest frame. Whether a few of the model's own last actions are sent along is measured (more to read against a steadier hand).
- **Two layers, declared** (as above): the model decides a few times a second; a small inner loop of the arena's own code holds what it decided between decisions, on every tick. In the verified track that inner loop is published and the same for every model.
- **More decisions than one call at a time allows**: calls may overlap (a new call every fixed interval, each answer applied only if it is newer than the last one applied). E0's table of score against rate and delay says whether that buys anything before it is paid for.
- **The cost, as an estimate to be replaced by the ledger's numbers**: a decision that reads a 2,000-token cached prefix and a 300-token frame and writes 30 tokens costs about $0.00007. At three decisions a second that is about $0.07 for a five-minute flight and about $0.75 for an hour of play. $200 a month is roughly 2,800 such flights.
- **The limits** (the plan's credits put the organisation on at least the Start tier): 4,000 requests a minute for this model, 2,000,000 uncached input tokens a minute, 400,000 output tokens a minute; cached tokens do not count; a sudden jump in traffic is refused for a while (a ramp limit), so a tournament starts its matches a few at a time. At three decisions a second an entrant makes 180 requests a minute: about twenty matches side by side.
- **A ledger and a stop**: the harness writes every call's token counts and cost to a file and refuses to start a run once a cap is reached. Caps until he says otherwise: $1 a match, $20 for the first campaign of tests. The credits do not roll over (unused credit ends with each billing month), and every key of the linked organisation draws on the same balance.
- **Refusals and failures**: this model's safety check can end a reply with `stop_reason: "refusal"` and has no automatic fallback; the harness logs it and the inner loop keeps holding the last decision. A request that fails or is refused for rate is not retried late: the next frame's call replaces it.
- **The harness** is a small Node program on the provider's official SDK (`@anthropic-ai/sdk`), in `native/tools/arena-bot/`, talking to the session's socket: the simulation stays in Rust, and no key or network code enters the crates.
- **The key (his steps; nothing of this goes through the chat)**: (1) on claude.ai, Settings, Billing, the "API credits" section: link the Console organisation that should receive the credits (a plan links to one organisation, and only support can change it afterwards); (2) in the Console (platform.claude.com), Settings, API keys: create a key; a workspace of its own with a spend limit keeps this project's spending apart; (3) in a terminal of his own: `mkdir -p ~/.config/ngc-arena && nano ~/.config/ngc-arena/env`, one line `ANTHROPIC_API_KEY=...`, then `chmod 600 ~/.config/ngc-arena/env`. **The key is not exported in the shell's profile**: the harness reads that file for its own process only (a key exported for every program would also be picked up by Claude Code, whose use these credits do not cover).

## Hosting

On his cloud stack at Jee.bz (the orchestrator has not seen it; "Questions" below). What the arena asks of a host:
processor only for the server (no graphics card: the simulation is headless; a war's step costs well under its
tick, to be measured per event), one process a match, WebSocket ingress with stable latency, a store for match
records and replays, a public page for the ladder, and a wallet service kept apart from the match servers.

## What changes in the port

1. **The session comes out of the rendering program** into a crate (the match server's first item). New craft
   hosts are written against it from now on rather than deeper into the program.
2. **Determinism is audited for more than one seat.** Known today: the war's listener position (`Sim::set_ear`)
   draws dice, so it is part of the war's state (in a match it is fixed by the mode, not by a camera); the
   player's own dynamics run on the rendering frame's variable step (a session steps them on the fixed tick).
3. **The perception filter** is new work, and its thresholds are the published heart of the rules.
4. **Game modes** (`ngc-modes`) become the tournament's rules: their open items (the war's AI playing a chain of
   zones, the `join` on the war's real calls) move up.
5. **What does not change**: the goal of 2026-11-14 and its work (the look, the feel, the units, the cockpits);
   the parity rules for the ported crates; the rule that nothing of another game's files enters the repository.

## Phases, each with its proof

| Phase | Built | Proven by |
|---|---|---|
| 0 | this document; the schema's first draft; E0 | the scripted pilot lands from the YAML alone; the score-against-rate curve; frame sizes in tokens |
| 1 | the first opponent (Claude Haiku 5.5 in the loop) on E0; `ngc-ladder`; a trial league run by hand | a table with the scripted pilot at several speeds and the model in its settings on it; the model's loop budget and cost per flight from the ledger |
| 2 | the tournament runner (sessions and entrants started side by side, records collected, the table rebuilt from records); E1 with a person's recorded run scored by the server; E2 (commander against commander) | a league that runs unattended; a person on the same table; agent against doctrine and agent against agent over five seeds; replays re-run to the same digest |
| 3 | the server on the cloud stack; the ladder's page (when he says: "we can organise that later") | a tournament run from outside this PC |
| 4 | the rendering client on the server; E3 | a person and an agent in one world; the F2 test on the recording |
| 5 | wagers, if he wants them (parked) | the three non-engineering items, answered; the flow proven with practice coins first |

## Questions for Jay Jay (asked 2026-11-23; his answers are in "His decisions" at the top)

**Still open:** his three steps for the key (the section "The first opponent, decided"); the cloud stack (question 4:
"we can organise that later"). Parked with the wagers: the stake's size, the arena's share, the countries.

The questions as they were asked:

1. **The first events.** Default: E0 then E1 with the Huey, and E2 (commanders) as the first agent-against-agent
   match. Or does he want a duel first?
2. **Time classes.** Default: all three (real time, quarter speed, stepped), rated apart. Or real time only?
3. **Money.** Default: test network or points until a lawyer has answered; stakes of what size, and does the arena
   take a fee?
4. **The cloud stack.** What runs at Jee.bz today (containers, regions, a database, a wallet), and may the
   orchestrator be given a way to deploy a test server there?
5. **The two tracks.** Default: both a verified track (the arena's harness, the model the only variable) and an
   open track (bring your own agent). Or only one?
6. **"Rapid response model".** Default: a small fast language model in a loop, with a scripted inner loop, declared.
   Which provider's model first, and with whose key? Or did he mean a trained policy?
7. **Public or private.** The rules, schema and protocol must be public for a benchmark to be believed. Is the
   simulation's source to be public too (it makes audits possible and scripted cheats easier to write)?

## Risks

- **Scripted reflexes win the reflex events** in the open track (a program reading exact bearings aims better than
  anyone). F3 (precision as a person has it) and F5 (the same body) are the defence; the verified track is not
  affected.
- **A benchmark that is also a betting game invites sandbagging and collusion**: caps, pair limits and public
  records reduce it; they do not end it.
- **A change to the simulation changes every rating.** Ratings are per rules version and per build; the anchors
  tie versions together.
- **Cost of running models in real time** falls on whoever enters them; the house players' cost is the arena's.

## Sources (the model, read 2026-11-23)

- Prices: https://platform.claude.com/docs/en/about-claude/pricing
- Rate limits: https://platform.claude.com/docs/en/api/rate-limits
- The plan's API credits: https://platform.claude.com/docs/en/about-claude/api-credits-for-subscribers

## Sources (x402)

- The specification, version 2: https://raw.githubusercontent.com/x402-foundation/x402/main/specs/x402-specification-v2.md
- Its HTTP transport: https://raw.githubusercontent.com/x402-foundation/x402/main/specs/transports-v2/http.md
- The repository: https://github.com/x402-foundation/x402
Read on 2026-11-23; to be read again in full before anything is implemented (the scheme documents under
`specs/schemes/` were not read).
