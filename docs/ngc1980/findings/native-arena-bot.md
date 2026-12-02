# Native: the arena's first opponent (arena-bot1): Claude Haiku 5.5 in the loop on the text feed

### State (rewritten at every commit)
- Branch `ngc/native-arenabot1` (from `ngc/native` cc156e64; merged into `ngc/native` at 318e2343; the goal-6 commits are on top). The harness is `native/tools/arena-bot/` (Node 22, `@anthropic-ai/sdk` 1.12.0 pinned; `npm install` there, `node_modules` ignored), now **`arena-bot/2`**.
- Done: goals 1 to 7. Goal 6 flown on 2026-11-23 with the key the user put in `~/.config/ngc-arena/env`: 35 billed flights of `claude-haiku-5-5` (the grid in "Goal 6: the flights"), **12,805 calls, $3.68 of the $20 campaign cap; the dearest match $0.42 of the $1 cap**. No refusal, no rate refusal, no 4xx; one dropped connection error. `npm test` 16/16.
- **Result**: the best configuration is **B (adaptive thinking, effort low) with the inner loop and its last 8 decisions sent back: 4 of 5 delivered** at 0.39 decisions a second and 2.4 s from frame to effect. Without the last decisions both A and B fail (1/5, 0/5): the model has no memory of where it has been. A (thinking off) answers in 0.94 s but lands 1 in 5 with or without memory; the bare controls cannot fly at its speed (0/1, stopped). Overlapping calls did not help (3/5 at 1.2 s, 2/5 at 0.6 s).
- The harness changed on the first flight (arena-bot/1 -> /2, "What the first flight showed"): 174 of 219 thinking-off answers had prose around the document and were refused; now the answer may open with one `# ` comment line, a prose preamble is dropped (counted), and the comment rides along in `--last N` as the model's own short-term memory. The prompt gained the compass-vs-relative rule, distance keeping, the approach's geometry and the island warning.
- In progress: nothing.
- Next: the model's judgement, not its speed, is the limit ("Goal 6: the flights", "What limits it"). Cheapest next steps: five more seeds of B-last8 before ranking it; `--last 16` on B; a `look_at` hold (Improvements).
- Do not trip over: flights need the release `serve` binary (`cargo build --release -j 2 -p ngc-arena --examples`, in `native/`); runs write to `~/.local/share/ngc-arena/runs`, the ledger to `~/.local/share/ngc-arena/ledger/<campaign>.jsonl` (both outside the repository, never committed).
- Request: `ngc_arena::schema_text()` (see "Requests"): the prompt's frame key is written by hand from the findings until it exists.

## What this is

The verified track's harness (ARENA.md F8, "The first opponent, decided"): a small Node program on the provider's
official SDK that plays one seat of a match through the session's socket. The simulation stays in Rust; no key and no
network code enter the crates. The model is the only variable: the same harness, prompt and inner loop for any model.

Files (`native/tools/arena-bot/`):
| File | What |
|---|---|
| `bot.mjs` | the command line (flights, `--declare`, `--prompt`, `--count-tokens`) |
| `src/wire.mjs` | the socket (`ngc_arena::wire` framing: YAML documents ended by `...`), and starting the `serve` binary |
| `src/feedtext.mjs` | the feed's YAML subset (a port of `yaml.rs` `parse`), `fold` (port of `feed.rs`), the token estimate (port of `yaml::tokens`) |
| `src/inner.mjs` | the inner loop, version 1 |
| `src/action.mjs` | the model's answer, read strictly (as `action.rs` reads an action) |
| `src/prompt.mjs` | the fixed prefix, the brief block, the user message |
| `src/model.mjs` | the model on the SDK (configurations A and B, streaming, typed errors, no retries) |
| `src/mock.mjs` | the mock model: the scripted pilot's law (`pilot.rs`) ported, behind the model's interface |
| `src/ledger.mjs` | prices, caps, the ledger, the key |
| `src/run.mjs` | one match: the loop, the calls, the summary |
| `test/` | unit tests and one flight through the server (stepped clock) |

## The loop (goal 1)

- The harness starts the session's server (`serve --clock real --seed N --record F --entrant E`, port 0) or joins one
  (`--port P`), reads the brief, subscribes at 60 frames a second (`rate_hz: 60`) and folds every frame (deltas onto
  the state held; a frame it cannot fold asks `resync`).
- It names every frame it reads in an action, so the server's two-frame window never holds it back: it always holds a
  frame at most 1/60 s old. With the inner loop each such action carries the inner loop's controls; on the bare
  controls it is a read receipt (`seq: N`) only.
- **A decision**: the harness sends `resync: true` at once (an action of its own, naming no frame), takes the full
  frame that follows (the server's own text, the `# wall_us` stamp removed: the model reads exactly what the feed
  writes) and calls the model with it. The answer is read as it streams; when its document closes (a `...` line) it is
  applied at once: with the inner loop the holds change and an action goes out naming the newest frame; on the bare
  controls the answer goes out as an action naming the frame it answered (so the server's own delay measure is the
  model's).
- **Calls**: one at a time (the next asked as soon as one ends) or overlapping (`--overlap-ms I`: a new call every I
  ms, at most 8 in flight; an answer is applied only if its frame is newer than the last applied).
- **The mock** (`--model mock --delay-ms D`): `pilot.rs`'s law ported, reading the same frame text, answering after D ms
  in the same answer form as the model (holds with the inner loop; the bare controls, gains softened to its loop, on
  the bare controls). It costs nothing and never touches the ledger.
- At the end: the server writes its record and the ladder's result record (`<record>.result.json`, arena1) and
  replays the record in process (digest check); the harness writes its own summary beside them
  (`<record>.bot.json`: settings, outcome, score, every call with its timings, tokens, cost and decision).

## The inner loop, version 1 (goal 2): the verified track's published second layer

`src/inner.mjs`, `INNER_VERSION = inner-v1`. It runs on every frame the harness reads (60 a second) and holds what the
model last decided. What the model may hold (the `hold:` key of its answer), each until it sets it again:

| Hold | Range | The pilot's hand that does it | Read from |
|---|---|---|---|
| `vs_fpm` | -1500..1500 | left hand on the collective holding a rate of climb | the VSI (`panel.vsi_fpm`, else `hud.vs_fpm`) |
| `agl_m` | 0..300 | the same hand holding a height (a vertical-speed hold toward it: 40 fpm a metre, at most 600) | the HUD's AGL |
| `gs_kt` + `trk_deg` / `trk_rel_deg` | 0..120 kt; 0..360 / -180..180 | right hand on the cyclic holding a speed and direction over the ground, through the attitude the assist commands | the HUD's ground speed and heading; the ground's drift when low (as `pilot.rs`) |
| `hdg_deg` | 0..360 | the feet holding a heading when slow; at speed the feet centre the ball | the HUD's heading; the slip ball |

**Why this is no more than a pilot's own hands.** Every input is a number the frame gives the model too (no position,
no destination, nothing the filter hides); every output is a control a person moves; the gains are the scripted
pilot's at its full rate (a careful pilot's, not a machine's: the same law flies 5/5 through the YAML at 4 decisions a
second). It does not navigate (it never knows where the pad is: the model chooses speed, direction and height every
time), does not take off or land by itself (a climb asked on the skids lifts her, `vs_fpm <= 0` on the skids lowers
the collective: the model says when), and its only discipline is a careful pilot's: the collective eases off above 46
psi (the limit is 50) and is not raised with the rotor below 95 %. A direct control (`set:`) passes through and
releases its hold (`set.collective` releases vs/agl, `set.cyclic` gs/trk, `set.pedal` hdg); `press` and `head` pass
through. It presses `sas_on` in its first action (its gains assume the attitude command; a pilot turns it on before
lifting). `--bare` flies the model on the bare controls for comparison (no `hold:` offered; the prompt changes
accordingly).

## The prompt (goal 3)

Two system blocks, both marked `cache_control: {type: ephemeral}`, byte-identical on every call of a match (a test):
1. the fixed part, the same for every match of a configuration: the task's rules and scoring, the frame's key (every
   key of schema v0, its unit and resolution, from arena1's findings), the answer's form (bare or with holds), the
   seat's handling notes in plain words (the assist's attitude command, the hover collective 0.43, torque under 50,
   the ball at speed, slowing with the nose up, the order of a take-off and a landing);
2. the match's brief: the server's `brief` document verbatim (the destination differs per seed, so this block is
   cached per match; block 1 is shared by every match of a configuration).
Then the user message: (variant `--last N`) the model's last N applied decisions, each with the match clock of the
frame it answered and (arena-bot/2) its own comment line, then the newest frame as the server wrote it.

Sizes without a tokenizer (the crate's `yaml::tokens` rule, ported, a lower bound; real tokenizers about +15 %): fixed
part **1,987 tokens** with the inner loop (7,766 bytes), **1,580** bare (6,288 bytes); with the brief about 2,300; a
full frame about 380-450. The model needs 512 tokens before a prefix can be cached (ARENA.md): the prefix is about four
times that.

**Measured (2026-11-23, the provider's token counting, free):** the hand estimate is 33-35 % low for this model's
tokenizer. arena-bot/1: fixed part 2,961 tokens with the inner loop (estimate 1,987), 2,369 bare (1,580); with the brief
and a full frame 3,964 / 3,372. **arena-bot/2 (the prompt now flown): 3,736 inner (estimate 2,545), 2,969 bare
(2,016); with the brief and a full frame 4,739 / 3,972.** Seven times the cacheable minimum.
**The cache works as built**: the first call of the first match wrote 3,432 tokens (`cache_creation_input_tokens`),
the second read 3,432 (`cache_read_input_tokens`) with 528 uncached (the frame); every later call read the prefix. A
new match of the same configuration writes only its brief block (about 480 tokens): block 1 stays cached across
matches. Over the campaign 80 % of all input tokens were cache reads (75-91 % by configuration; the `--last` decisions
are in the uncached user message).
Nothing in the prompt names the project or its user (a test).

The schema text is written by hand in `src/prompt.mjs` from arena1's findings, and every run checks the brief's `v`
against the version the text was written for (0) and refuses to fly on any other.

## The ledger and the stop (goal 4)

- `~/.local/share/ngc-arena/ledger/<campaign>.jsonl` (default campaign `arenabot1`), one line per billed call: time,
  run, model, configuration, settings, seed, call number, `usage` (uncached input, cache writes, cache reads, output)
  as the API returned it, stop reason, error kind, and its cost at ARENA.md's prices ($/M: input 0.10, output 0.50,
  cache read 0.01, five-minute cache write 0.125; a test pins them).
- A call that fails after the stream started is still written with what was billed up to the failure.
- **Caps** (ARENA.md, the orchestrator's; never raised here): **$1 a match, $20 a campaign**. A run refuses to start
  when the campaign's total has reached $20; before each call the harness adds that call's worst case (every prompt
  token at the cache-write price plus `max_tokens` of output) to the match's and the campaign's totals and stops the
  match if either cap would be passed.
- **The key** is read from `~/.config/ngc-arena/env` (`ANTHROPIC_API_KEY=...`) into this process only and passed to the
  SDK's constructor explicitly, with the base address fixed (so neither an environment variable's key nor a redirected
  address can be used); it is never exported, printed or written. Missing file: the program says so and stops; it
  looks nowhere else. **At launch the file was missing.**

## Timing (goal 5)

Per call (`<record>.bot.json`): the time to the stream's first event, to the first text token (`ttftMs`), to the
answer's `...` line (`closeMs`), to the stream's end; tokens in (uncached, cache write, cache read) and out (and the
thinking share for B). Per run: median, p95 and max of each; decisions applied a second (match clock); the delay from
a frame (its `# wall_us` stamp) to its answer being applied (wall clock), and **the delay as the session recorded it**:
the tick at which the action carrying the decision took effect (the server's record) minus the frame answered.
**Retries**: the SDK's are off (`maxRetries: 0`, `timeout` 20 s): a failed call is dropped and the next frame's call
replaces it. A rate refusal (429) slows the loop for 60 s (one call at a time, starts at least 1 s apart); a 429 for
the spend limit, a 400/401/402/403/404 stop the match.

## Results (with the mock; real time)

Real clock (one second a second), seeds 0..4 (FORGE 1180 m, LOOKOUT 1240 m, ECHO 1820 m, DRIFTWOOD 2000 m, SANDBAR
2120 m), three flights side by side at nice 19 while the user played; one call at a time; the harness reading 60
frames a second. The mock answers after exactly its delay, so "frame -> effect" (as the session recorded it) is the
delay plus at most a tick. `node bot.mjs --table ~/.local/share/ngc-arena/runs/mockgrid`:

| entrant | delivered | score (mean) | time s (mean of delivered) | limit breaks (sum) | decisions /s | frame -> effect ms (median / p95) | arena1's curve, nearest cell: delivered, score | outcomes |
|---|---|---|---|---|---|---|---|---|
| mock300-inner | 5/5 | 844 | 135 | 6 | 3.16 | 300 / 300 | (3/s, 200 ms): 3/5, 119 | all landed |
| mock300-bare | 5/5 | 682 | 155 | 16 | 3.16 | 300 / 300 | (3/s, 200 ms): 3/5, 119 | all landed |
| mock800-inner | 5/5 | 871 | 135 | 5 | 1.23 | 800 / 800 | (1/s, 800 ms): 0/5, -1464 | all landed |
| mock800-bare | 0/5 | -1040 | - | 24 | 1.23 | 800 / 800 | (1/s, 800 ms): 0/5, -1464 | 2 landed outside the limits (sink 4.1, 4.0 m/s), crashed, rotor strike, ditched |
| mock1500-inner | 5/5 | 908 | 135 | 5 | 0.66 | 1500 / 1500 | (1/s, 1500 ms): 0/5, -1551 | all landed |
| mock1500-bare | 0/2 | -1425 | - | 13 | 0.67 | 1500 / 1500 | (1/s, 1500 ms): 0/5, -1551 | crashed, crashed (seeds 2-4 not flown: the branch plainly cannot fly) |
| mock3000-inner | 0/2 | -750 | - | 3 | 0.33 | 3000 / 3000 | (1/s, 1500 ms): 0/5, -1551 | time up, time up (stopped after two: 10 minutes a flight) |

**What it says.**
- **The loop works end to end with no key**: 29 real-time flights in this grid through the server's socket, no refused action, no invalid answer, no
  resync, every record replayed in process to the same digest.
- **The inner loop is what makes a slow decider fly.** The same law, deciding at the same rate with the same delay,
  lands 15 of 15 through the inner loop at 300, 800 and 1,500 ms, and 5, 0 and 0 of 12 on the bare controls (the bare
  cells agree with arena1's curve: at 800 ms and more nothing lands). With the inner loop the score barely depends on
  the delay (844 / 871 / 908; the 300 ms runs lose a little to more torque excursions in the climb, where its holds
  change most often). The ceiling a model can reach through inner-v1 at up to 1.5 s a decision is therefore about 900,
  not arena1's bare-control curve, and the table of goal 6 should be read against these rows as well as the curve.
- **Its edge is the landing's precision, not safety.** At 3 s a decision the law reached the skids safely in both
  flights but outside the 8.5 m radius (it drifts while letting down on 3-second-old pictures) and has no "lift and
  reposition", so it sat there until the 600 s limit. A model that can notice it is off the pad could recover; this
  law cannot. So: up to 1.5 s a decision the inner loop flies the event as well as the fastest bare reader; at 3 s the
  last metres need a deliberate final approach (slower, or a re-lift), which is the model's judgement to supply.

**Overlapping calls** (a call every 500 ms at 1,500 ms delay: three in flight, about two decisions a second at the same
delay):

| entrant | delivered | score (mean) | time s | limit breaks | decisions /s | frame -> effect ms |
|---|---|---|---|---|---|---|
| mock1500-inner (one at a time) | 5/5 | 908 | 135 | 5 | 0.66 | 1500 / 1500 |
| mock1500-inner-ov500 | 5/5 | 886 | 135 | 5 | 1.98 | 1500 / 1500 |

Three times the decisions at the same delay buy nothing for this law (22 points less, within its spread): with the
inner loop holding, the delay and the quality of each decision count, not their number. For a model this means: pay
for overlap only if its decisions improve with fresher pictures in a way this law's do not; try it last (goal 6's
plan already orders it last).

## Goal 6: the flights (billed; 2026-11-23)

`claude-haiku-5-5` on event E0, real clock, seeds 0..4 (FORGE 1180 m, LOOKOUT 1240 m, ECHO 1820 m, DRIFTWOOD 2000 m,
SANDBAR 2120 m), harness arena-bot/2, inner loop inner-v1, 60 frames a second read. Configurations: **A** thinking
disabled, effort low, `max_tokens` 256; **B** adaptive thinking, effort low, `max_tokens` 4096. `-last8`: the model's
last 8 applied decisions, each with its own comment line, go before the frame (`--last 8`; the plan said 4: at about
one decision a second, 8 is 8 seconds of memory, still short). `-ovN`: a new call every N ms. Flights ran 2 to 13 side
by side, started 8 to 12 s apart; the provider never refused one. The table is `node bot.mjs --table
~/.local/share/ngc-arena/runs/haiku` (the three earlier seed-0 flights that found and fixed the harness's faults are in
`runs/haiku-v1`, `haiku-v2a`, `haiku-v2b` and not in it).

| entrant | seeds | delivered | score (mean) | time s (mean of delivered) | limit breaks (sum) | decisions /s | answers valid | frame -> effect ms (median / p95) | first token ms (median / p95) | call to `...` ms (median) | tokens in / out a call (median) | cache share of input | $ / flight | curve cell (rate, delay): delivered, score | mock at that delay: delivered, score | outcomes |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| A-bare | 0 | 0/1 | -7400 | - | 68 | 1.03 | 100 % | 942 / 1061 | 477 / 548 | 942 | 4336 / 92 | 80 % | 0.1044 | (1/s, 800 ms): 0/5, -1464 | (800 ms): 0/5, -1040 | time up (hovering at 200-400 m, 67 overtorques; seeds 1-4 not flown: plainly cannot fly) |
| A-inner | 0,1,2,3,4 | 1/5 | -1175 | 211 | 42 | 1.04 | 99 % | 939 / 1058 | 479 / 558 | 939 | 4683 / 97 | 90 % | 0.0539 | (1/s, 800 ms): 0/5, -1464 | (800 ms): 5/5, 871 | rotor strike, time up, landed (560), rotor strike, time up |
| A-inner-last8 | 0,1,2,3,4 | 1/5 | -1558 | 468 | 56 | 1.05 | 100 % | 917 / 1061 | 482 / 572 | 920 | 5550 / 106 | 75 % | 0.1185 | (1/s, 800 ms): 0/5, -1464 | (800 ms): 5/5, 871 | landed (150), ditched, time up, rotor strike, time up |
| B-inner | 0,1,2,3,4 | 0/5 | -947 | - | 14 | 0.38 | 100 % | 2456 / 3692 | 2133 / 3336 | 2455 | 4574 / 436 | 91 % | 0.0551 | (1/s, 1500 ms): 0/5, -1551 | (3000 ms): 0/2, -750 | crashed, time up, time up, time up, crashed |
| **B-inner-last8** | 0,1,2,3,4 | **4/5** | -57 (delivered: 313) | 297 | 32 | 0.39 | 100 % | 2431 / 4272 | 2064 / 3948 | 2431 | 5634 / 440 | 76 % | 0.0414 | (1/s, 1500 ms): 0/5, -1551 | (3000 ms): 0/2, -750 | landed (608), landed (475), crashed, landed (-381: 9 overtorques and 3 low-rotor excursions, 441 s), landed (548) |
| B-inner-last8-ov1200 | 0,1,2,3,4 | 3/5 | -264 | 242 | 32 | 0.76 | 100 % | 2481 / 4211 | 2192 / 4314 | 2537 | 5614 / 449 | 75 % | 0.0786 | (1/s, 1500 ms): 0/5, -1551 | (3000 ms): 0/2, -750 | landed (587), landed (-11), landed outside the limits (sink 4.2 m/s), crashed, landed (602) |
| B-inner-last8-ov600 | 0,1,2,3,4 | 2/5 | -1152 | 257 | 59 | 1.24 | 100 % | 2764 / 3881 | 2648 / 4372 | 2979 | 5431 / 513 | 77 % | 0.3221 | (1/s, 1500 ms): 0/5, -1551 | (3000 ms): 0/2, -750 | landed (900), time up, time up, time up, landed (738) |

Columns: "frame -> effect" is the session's own measure (the tick the carrying action took effect minus the frame
answered); "first token" is the first *text* token (for B it comes after the thinking; the stream's first event comes
at about 450-500 ms in both); "tokens in" counts uncached + cache write + cache read. B thinks about 300 tokens a
decision (`output_tokens_details.thinking_tokens` 160-300 in the calls read) and writes about 100 of answer; A writes
about 100 (a comment line of about 30 and the action). Output streams at about 200 tokens a second, so A's 0.94 s is
0.48 s to the first token plus 0.46 s of writing; B's 2.4 s is mostly its thinking. Stale answers (overlap only): 63-272
a flight at 600 ms, 10-18 at 1200 ms.

**The ledger** (`~/.local/share/ngc-arena/ledger/arenabot1.jsonl`, outside the repository): 35 flights, 12,805 calls;
uncached input 12,929,202 tokens, cache writes 32,118, cache reads 52,939,483, output 3,699,683; **$3.6762 of the $20
campaign cap**. The dearest flight $0.4243 (B-last8-ov600, 600 s, 972 calls) of the $1 match cap; a one-at-a-time
flight costs $0.02-0.15. Stop reasons: 12,778 `end_turn`, 27 `max_tokens` (A, prose overrunning 256 tokens, 11 of them in
the first flight), no `refusal`. Errors: one `APIConnectionError` before any byte (not billed, so not in the ledger; dropped, the next call
replaced it); no 429, no 4xx. The cost estimate in ARENA.md ($0.00007 a decision) was low: a decision costs about $0.00012 (A) to $0.0004 (B),
because the frame is 450-550 uncached tokens, the prompt 3,700 cached ones and B writes about 400 tokens.

### What the first flight showed (and what changed: arena-bot/1 -> /2)

1. **The request was accepted as built**: thinking `disabled` with effort `low`, the two cached system blocks, the key
   as the SDK sends it (`Authorization: Bearer`). `--count-tokens` and the first call worked at once.
2. **The answer form failed**: A with inner loop, seed 0: 174 of 219 answers refused by the strict reader, 28 applied
   (0.11 decisions a second), lost (rotor strike) at 250 s. With thinking off, the model reasons in the visible text:
   a sentence before the document ("Engine is running, rotor at 100 %, so lift off. ..."), braces around the whole
   answer copied from the prompt's own `hold {vs_fpm: 300, gs_kt: 0}` pattern, prose after a value on the same line.
   Fixed in the prompt and the reader: the answer may open with **one `# ` comment line** (at most 15 words: what it
   sees and does; a YAML comment, not applied), the example and the pattern are written as the exact lines to send, and
   `documentOf` drops prose lines before the first line that opens the document (a comment or `hold:` / `set:` /
   `press:` / `head:` at the margin; counted per run as `preamble`). Inside the document nothing is forgiven. After the
   fix: 99-100 % valid in every configuration.
3. **The judgement failed in three ways**, each answered in the fixed prompt (handling notes a pilot is given, the same
   for every model): it took `task.brg_deg` (a compass bearing from the start pad) as relative to the nose (now: the
   compass-vs-relative rule with a worked example); it hovered over the pad at 20-30 m holding a height instead of
   letting down (now: the approach's geometry, distance from the elevation angle, height coming down with the
   distance, `vs_fpm` over the pad because an `agl_m` hold keeps it up); losing the pad from view as it passed below,
   it read the frame afresh and flew off on the start bearing (now: "a pad that was close and is no longer listed is
   below or behind you: look down"; distance keeping by speed and time; search instead of flying on). Islands: agl is
   the height over what is beneath, so climb or go beside.
4. **The memory**: every call is independent, so a frame without the pad in it looks like the start of the trip. The
   `--last N` variant now carries each decision's comment line (`- t 123.40: hold: {...}  # pad-9 20 m ahead, letting
   down`): the model's own short notes are its short-term memory.
5. `ClaudeModel` now passes `authToken: null`, so an `ANTHROPIC_AUTH_TOKEN` in the environment can never add a second
   credential beside the key (the SDK reads it when the option is left undefined).

### Beside the curve and the mock

Every Haiku configuration sits in arena1's curve cells that the scripted pilot cannot fly at all on the bare controls
(1 decision a second at 800 ms: 0/5; at 1.5 s: 0/5). Through inner-v1 the mock (the scripted pilot's own law at the
same delay) lands 5/5 at 800 ms and 1.5 s and scores about 870-910; at 3 s it reaches the skids but not the circle. So
the ceiling for these cells is about 900 with 5/5, and:
- **A** (0.94 s, the speed of the 800 ms mock row) reaches 1/5 and a mean of -1175 against the mock's 5/5 and 871: its
  speed is enough, its decisions are not.
- **B with its last decisions** (2.4 s, between the mock's 1.5 s and 3 s rows) reaches 4/5 with a delivered mean of
  313 (608, 548, 475, -381): it lands inside the circle where the mock at 3 s reached the skids but not the circle
  (two flights), but it flies slowly (297 s against the mock's 135) and breaks limits (32 in five
  flights against the mock's 5).
- Overlap buys decisions, not quality: at 1,200 ms twice the decisions for 3/5, at 600 ms three times for 2/5 and
  the most limit breaks; answers overtake each other (up to 272 stale ones a flight) and successive decisions from
  frames 0.6 s apart pull the holds back and forth. As with the mock, the delay and the quality of each decision
  count, not their number.

### How fast, how good, what limits it

- **How fast**: with thinking off Haiku 5.5 decides in 0.94 s from frame to effect (p95 1.06 s; first token 0.48 s),
  about one decision a second; with adaptive thinking at low effort in 2.4 s (p95 4.3 s), 0.4 a second; both far too
  slow for the bare controls (0/1, as arena1's curve said), both fast enough for the inner loop, which flies 5/5 at
  these delays with a scripted mind behind it.
- **How good**: its judgement, not its speed, decides the match: thinking off it reads the frame well (it names the
  pad, its bearing, its range) but acts on each frame as if it were the first and lands 1 time in 5; with a few
  hundred tokens of thinking and its own last 8 notes it lands 4 times in 5, slowly, with torque excursions, scoring
  about a third of the scripted pilot's 900.
- **What limits it**: memory and spatial reasoning: nothing in the frame says where it is or how far it has come, so a
  pad that drops out of view (below the nose, behind it) is lost and the model sets off again on the start bearing;
  it confuses compass and relative bearings and turns the wrong way; and when it gives direct controls (`set:`) at a
  second's delay it overcorrects into overtorques, low rotor rpm and the water.

## As an entrant (goal 7)

A tournament runner starts the server for a match and then the entrant against its port:
```text
native/target/release/examples/serve --clock real --seed S --port 0 --record R --entrant E    # prints "listening 127.0.0.1:P"
node native/tools/arena-bot/bot.mjs --model claude-haiku-5-5 --config B --last 8 --port P --record R --entrant E
```
(or one command that starts the server itself: `node bot.mjs --model claude-haiku-5-5 --config B --last 8 --seeds 0,1,2,3,4`; the best configuration of goal 6).
Joining with `--port`, the harness waits for the server's `R.result.json` (at most 15 s after the match) and writes
its own summary as `R.bot.json` beside it; without `--record` it writes `<out>/<run>.bot.json` without the session's
delays. Tried on a separately started server (seed 3, stepped clock, the mock): landed, the record replayed to the same
digest, the three files side by side. Exit codes: 0 done, 2 no key, 3 the campaign's cap reached, 1 an error.
The declaration (`node bot.mjs --declare [settings]`), what a table needs beside the result record:
```json
{"entrant": "claude-haiku-5-5-B-inner-last8", "track": "verified", "harness": "arena-bot/2", "inner_loop": "inner-v1",
 "model": "claude-haiku-5-5", "model_version": "claude-haiku-5-5",
 "settings": {"thinking": "adaptive", "effort": "low", "max_tokens": 4096, "last_n": 8, "overlap_ms": 0, "inner_hz": 60},
 "prompt_sha256": "8c389ef10b58328b",
 "command": "node native/tools/arena-bot/bot.mjs --model claude-haiku-5-5 --config B --last 8 --port <P> --record <R> --entrant claude-haiku-5-5-B-inner-last8"}
```
(`prompt_sha256`: the first 16 hex digits of the fixed part's SHA-256; arena-bot/2 (flown in goal 6): inner
8c389ef10b58328b, bare b86c4d604475b9cf; arena-bot/1 was inner f423f65c55186768, bare 86daba2075a6550e.
A table compares entrants only at the same harness, inner loop and prompt hash.)
The result record's `cost` field (missing in arena1's record: "no value in the session yet") is the harness's: the
run's dollars from the ledger are in `<record>.bot.json` (`summary.usd`), with the decision delays the record's own
`delay` does not describe (with the inner loop the server's delay is the inner loop's, sub-millisecond).

## Native departures

None: the harness is a native tool with no JS counterpart; it changes nothing in any crate, the program or the JS.

## Requests (exact signatures)

1. ngc-arena: `pub fn schema_text() -> String` printing the brief's notes, `action::Press::ALL`, and the feed's key
   table (each key, its unit, its decimals, when it is present), so the prompt's frame key is generated from the code
   (arena1's findings, "For those who follow"); the harness would then read it from the server (a `schema` document
   after the brief, or `serve --schema`) instead of `src/prompt.mjs`'s hand-written text.
2. ngc-arena `serve`: `--cost-usd X` (or the result record reading a `cost` line the client sends before closing), so
   the ladder's result record carries the model's cost (the field arena1 left out).

## Improvements

What this job improved (against arena1's scripted pilot as the only client):
- The arena has a client that any model can sit behind with no code change (one interface: `call({system, user,
  onText})`; a second model needs its prices in `PRICES`, an adapter if it is not on this SDK, nothing else), and a
  mock behind the same interface, so the whole loop is tested with no key and no cost (16 tests, one of them a flight
  through the real server).
- The inner loop is published, versioned and argued (which holds, why they are a pilot's hands), with `--bare` beside
  it, so the verified track has the declared second layer ARENA.md asks for.
- Money is guarded before the first call: a ledger per campaign, the caps checked against each call's worst case,
  no retries (no paying twice), and the key confined to one file and one process.
- A run leaves three files side by side (the session's record, the ladder's result record, the harness's summary with
  every call's timings, tokens, cost and decision), and `--table` sets runs beside arena1's curve.
- Goal 6 (arena-bot/2): the first measured model in the arena, with its cost, timings and cache proven on 12,805 calls
  for $3.68; the answer form made robust for a thinking-off model (a sanctioned comment line, a dropped preamble,
  nothing forgiven inside the document: 14 % valid -> 99-100 %); the model's own comment lines sent back as its memory
  (`--last N`), which turned B from 0/5 into 4/5; the handling notes taught the compass-vs-relative bearing, distance
  keeping and the approach's geometry; `--table` now shows validity, first token, tokens a call, cache share and the
  mock's row at the same delay; the SDK client can no longer pick up a second credential from the environment.

Seen and not done (each: what it would take):
- **A sense of position for the model.** The decisive failure of every configuration is a pad lost from view and
  the trip started again: the frame tells nothing of where the helicopter is or how far it has come. A person keeps
  that in mind; the model needs it written down. Cheapest: a harness-side running note (time since lift-off, distance
  flown by integrating `hud.spd_kt` along `hdg_deg`: what a pilot's clock and airspeed give him) in the user message;
  or a longer `--last` (16, 32: about $0.00003 more a call for each 8). Both to be measured on B, five seeds each.
- **The final approach in the inner loop.** The model holds a height over the pad instead of letting down, and its
  direct `set:` controls at a second's delay are where the overtorques and the losses come from. An inner-loop v2 hold
  `land: true` (let down at 150 fpm holding zero ground speed until the skids touch, then lower the collective) is a
  pilot's own technique, not navigation; and `set:` could be withheld from the inner-loop answer form (the bare form
  keeps it): both to be argued in ARENA.md (F4, F8) before they change the verified track.
- **A decision key in the action protocol.** With an inner loop the server's recorded delay is the inner loop's (under
  a millisecond); the model's delay is recovered here from the record by matching the carrying action's `seq`. An
  optional action key `of: <seq>` (the frame whose reading this action carries out) recorded by `Session::apply` would
  let the session measure the decision delay itself, for every entrant of the open track too: a few lines in
  action.rs and session.rs, and a field in the result record.
- **The ground's motion above 60 m.** The feed gives `ground.drift_*` only below 60 m, so above it the inner loop (like
  the scripted pilot) assumes the velocity lies along the nose; a person sees the ground slide at any height over land
  and sea with texture. A perception rule for the drift at height (coarser with height) would let the inner loop and
  the model hold a track at cruise: perception.rs and the key table.
- **Keeping the eyes on a thing.** A person keeps looking at the pad without thinking about it; the model has to set
  the head yaw each decision from the last bearing, and loses the pad if it turns between decisions. An inner-loop v2
  hold `look_at: <id>` (the head follows that thing while it is in view; the model's answer, not the code, chooses
  it) is a person's reflex, not navigation: to be argued in ARENA.md's rules first (F4).
- **The frame for a decision.** Each decision asks `resync` and waits for the next full frame (about one frame at 60 a
  second). A per-client setting "full frames only at rate X, deltas between" in the server would make that free.
- **The schema text from the code** (request 1) and **the cost in the result record** (request 2).
- **The lift-off by the inner loop** copies `--autofly`'s collective ramp; a person feels her get light. With the
  sound's `vib` in the feed (arena1's improvement list) the inner loop could ease the pull at the moment of lift-off.

## What I did not verify

- **Five seeds is a small sample**: 4/5 against 1/5 is a clear difference; 3/5 against 4/5 (overlap at 1.2 s against
  one at a time) is not. Nothing was flown twice on the same seed with the final harness, so the spread of one
  configuration on one seed is unknown (the model is not deterministic).
- The three faults found on the first flight were fixed between flights, so the grid was flown with the prompt as it
  stood after them (arena-bot/2, inner hash 8c389ef10b58328b); its own wording was not tuned further and other
  wordings were not compared. The prompt's added handling notes (approach geometry, distance keeping) were written for
  this model's failures and might help or hinder another model.
- What caused each rotor strike and crash was read from the model's own comments and the outcome, not from the
  recorded flight path (the record replays, but no flight-path tool reads it): islands, vortex ring and the model's
  direct controls are the likely causes, not proven ones.
- Config B's "first token" is the first text token; its time to the first thinking token is in each call's
  `firstEventMs` (about 450-500 ms) but not in the table.
- The A-bare branch was stopped after one flight (0/1, 67 overtorques, as arena1's curve predicts for 1 a second at
  800 ms); B-bare was not flown.
- The SDK sends the key as `Authorization: Bearer`; the API accepted it (every call), so this is verified now.
- The table's "curve cell" is the nearest measured cell (the next rate at or below, the nearest delay): a coarse
  comparison, not an interpolation.
