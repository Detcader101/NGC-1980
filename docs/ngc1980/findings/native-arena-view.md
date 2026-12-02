# Native: the arena on two screens (arenaview1): the session drawn and flown, its feed live beside it, replays

### State (rewritten at every commit)
- **Goals widened by the coordinator's message of 2026-11-23 ~19:00 UTC** (the user's "dual renderer"): both
  directions live (`--arena-seat human|socket|pilot`), the YAML on his second monitor by default (a window of the
  program, `arenatext.rs`), one-line launchers (`tools/arena-view/arena.sh fly|pilot|model|replay`). All built.
- **Done**: everything in the brief and the widening; both picture batches taken (evidence/native-arena-view:
  live-*, person-*, replay-*, model-*, viewer-* from batch 1; agent-*, human-*, model-t186-* and their `-text` from
  batch 2). Tests: ngc-arena 7 + 6 + 2 (watch) green, node 4 green, fmt and both clippys clean.
- Not re-photographed after their fixes: the agent's head as the cockpit view, the last frame to every client, the
  overlay below the HUD, the YAML header (listed per picture).
- Next (for whoever follows): "Requests" (cross-platform bits in ngc-air; arena-bot's note line and record path)
  and "Improvements" (terrain ahead in the feed first).
- Do not trip over: the program *dials* WSL (viewer 7361, seat bridge 7362; the agent connects to 7360 there). The
  launcher builds into `%USERPROFILE%\NGC-1980-arena`, never over the main build.

## What this is

The user, 2026-11-23: "would we be able to have a test where we can have rendering on one screen and yaml on another
with it being linked so that we can see how it changes live with human inputs as a test for later when the AI will
have inputs that we can read into rendering like a csgo demo". Three things, all native work (no JS counterpart):

1. **The program draws an `ngc_arena::Session`** and a person flies it with the program's own controls, through
   exactly the actions an agent would send (`--arena e0`).
2. **The seat's feed, live, on a second screen**: the frames an agent holding that seat would be given, served while
   he flies, shown by a page with the changed keys lit and his inputs as the YAML action (`native/tools/arena-view/`).
3. **Any record plays back like a demo** in the renderer, with its feed and its actions beside it
   (`--arena-replay FILE`).

**Widened the same evening** (the coordinator's message, ~19:00 UTC; the user: "make the yaml a dual renderer so when
the AI is playing yaml you can see the yaml text interface as one screen, and the usual rendering on another screen
(using my 2nd monitor for the yaml rendering). so then we both can compare how human gameplay looks in yaml and how
yaml agent gameplay looks in rendering"):

4. **Both directions live.** `--arena-seat human | socket | pilot`: a person flies (the YAML beside it), **an agent's
   client on the session's socket flies while the program renders it** (the scripted pilot's `client`, the model
   harness `bot.mjs --port`), or the in-program scripted pilot. The cameras stay his in every mode.
5. **The YAML on his second monitor by default**: a second window of the program, full screen on the monitor that is
   not the primary one (`arenatext.rs`); the page stays for one monitor or a browser.
6. **One-line launchers**: `native/tools/arena-view/arena.sh fly | pilot | model | replay FILE`.

How to start each (the one-line commands are in "How to start it"):

| What | Where |
|---|---|
| the session drawn, the person's controls as actions, the replay | `native/app/ngc-app/src/arenaplay.rs` (new), main.rs (blocks marked `arenaview1`), Cargo.toml (`ngc-arena`, `ngc-ladder`) |
| the feed served to watchers (listen or dial), side documents, `canonical` | `native/crates/ngc-arena/src/watch.rs` (new) |
| what a renderer needs from a session (sounds, the cockpit's presses, the wreck); a record's session to step oneself | `ngc-arena` `session.rs` (`Session::drawn`, `take_drawn`, `Record::config`, `Record::session`), `world.rs` (`Out::presses`) |
| a record replayed in real time with its feed, no program | `ngc-arena` `examples/watch.rs` |
| the linked claim, in process | `ngc-arena` `tests/watch.rs` |
| the viewer: relay, page, the YAML subset and the fold, the end-to-end check, tests | `native/tools/arena-view/` `view.mjs`, `page.html`, `feed.mjs`, `check.mjs`, `test/feed.test.mjs` |
| the seat held through the socket (listen, or dial a bridge), the agent's notes and delays | `watch.rs` (`seat_listen`, `seat_dial`, `take_seat`, `action_noted`), `tests/watch.rs` `an_agent_on_the_seat_port_holds_the_controls` |
| the socket seat hosted headless (the program's calls without the window) | `ngc-arena` `examples/host.rs` |
| the bridge for WSL agents | `view.mjs --seat-bridge` (an agent connects to 7360, the program dials 7362) |
| the YAML window on the second monitor | `native/app/ngc-app/src/arenatext.rs` (new) |
| the launchers | `native/tools/arena-view/arena.sh` |

## How the program draws and steps the session

- **Stepping.** `arenaplay::fly` runs where `huey::fly` would (the latter does not run in arena mode). The session's
  clock is the real time since the 30th frame (the window and the shaders first), times the replay's speed, at most a
  second a frame (a longer hitch is lost time, not a burst). Each frame the ticks due are stepped (`TICK_HZ` = 360):
  at 144 frames a second that is 2 or 3 ticks a frame, at 60 it is 6. **The frame draws the newest tick, with no
  interpolation**: a tick is 2.78 ms, shorter than any display's frame, so what is drawn is at most one tick old and
  the pose never lags the simulation by more than a fraction of a frame. (An interpolation would draw a pose the
  session never had, which a demo should not do.)
- **Drawing.** The session's state is mirrored each frame into the program's `Flight` resource (`arenaplay::mirror`,
  the same fields huey.rs's `mirror` fills from its `HueyHost`): the flight model, `heliLook` for the exterior's
  animation, `heliPanel` for the cockpit's gauges, the HUD lines (`hueyLine`, the hint, the message), the counters,
  the Huey's own sound and its cues, the cockpit's switch presses, the events. So the program's own Huey model,
  cockpit, HUD, sound, cameras (chase, seat, the hat and mouse looks) and rotor wash draw it unchanged.
- **What is shared with the old host and what differs.**

| | The program's Huey (`HueyHost`) | The arena's session |
|---|---|---|
| the helicopter | `HueyGame` (the game's whole helicopter layer) | the same `HueyGame` |
| the step | the display's frame (1 ms .. 0.1 s) | the fixed tick, 1/360 s |
| the ground | `SimZone` on `Net::with_profile(Native)`, generating as it is touched | the same zone, laid out at start and frozen (`Net::freeze`) |
| the dice | `seeded_rnd(1980)` | `seeded_rnd(seed)` (`--seed`, default 0) |
| the start | HOME ISLAND's pad, heading 0.6 rad, hot, throttle rolling on | the same |
| the carrier | the ALBATROSS stands south of HOME ISLAND as a deck | none: **not drawn in arena mode** (setup skips `spawn_carrier`) |
| the inputs | keys and stick straight into the game's input layer | an `Action` (axes, buttons, the head) into a `HotasState` |
| the force trim, the keyboard's virtual stick | in the game's layer / trim.rs | integrated in arenaplay.rs into axis values (below) |
| the weapons, sight, flares, winch, logistics | the game's | not in E0's action set: a press shows "NOT IN THE ARENA'S CONTROLS" |
| the score, the end | none | the event's (`EventDef::e0`), the score table at the end |

  The program's `HueyHost` is still built (other systems look for it) but never stepped. The world drawn round her
  (the ground's mesh, houses, trees, the flightline) is the program's, from its own zone of the same profile: the
  ground she flies on and the ground drawn are the same heights (both `SimZone::exact` of one profile).

## The person's controls as actions

Each frame, before the frame's first tick, `ArenaPlay::person_action` makes **one `ngc_arena::Action`** from the
program's inputs (binds.rs's actions, hotas.rs's stick, throttle and pedals), with only what changed since the last
one (axes hold their value until set again, as for an agent), and applies it to the session at that tick. Nothing
else touches the session. The action is recorded (`Session::applied`), sent to watchers (`# doc: action`) and shown on
the screen (`YOU tick N: {...}`).

| Input | Becomes | How |
|---|---|---|
| a stick (any HOTAS) | `set.cyclic [x, y]` | its axes after the program's force trim (trim.rs, the same call huey.rs makes), to 0.001 |
| W A S D (no stick) | `set.cyclic` | integrated here at heli.js `read`'s own rates: with the assist 2.5 a second out and 4 back; without it and the FORCE TRIM holding, 1.2 out and it stays; without either, 1.2 out and 3 back |
| pedals / Q E | `set.pedal` | the rudder axis, or the keys at 3 out and 4 back |
| throttle lever / Shift Ctrl | `set.collective` | the keys at 0.4 a second, or the lever once it has moved 0.03 (whichever moved last: heli.js's rule) |
| the seat's look (hat, right mouse) | `head {yaw_deg, pitch_deg}` | huey.rs `follow`'s head (+ left, + up, on the eye's -0.16 rad) turned into the feed's (+ right, + up, degrees), to 0.5 deg; from the chase camera the seat's head looks ahead (yaw 0, the eye's pitch) |
| H, 7 (FORCE TRIM switch), I, U, O, N | `press: [sas]`, `[force_trim]`, `[engine]`, `[hyd_boost]`, `[fire_ext]`, `[landing_light]` | binds.rs `Sas`, `ForceTrimSw`, `Engine`, `HydBoost`, `FireExt`, `LandingLight` |
| the first keyboard stick input with the assist on | `press: [sas_on]` added once | in the program the keys never turn the assist off (only a real stick's first movement does): the session's input layer is a HOTAS, so a keyboard pilot's first action makes the assist his choice, as `sas_on` does for an agent |
| Backspace | a new attempt (a new session, same seed; the abandoned one is not written) | |

`seq` in each action is the tick the person was last shown (the tick of the previous frame's drawing): the delay
"frame -> action" for a person is therefore his display's frame time (6.9 ms at 144 Hz), the same quantity an agent's
`seq` measures.

At the end (landed, lost or time up) the score table shows on the screen and three files are written (default
`arena-runs\e0-<entrant>-s<seed>-a<attempt>-<unix>.rec` under the program's folder, or `--arena-record PATH`): the
record (`Record::to_text`), the ladder's result record (`Session::result_json`: entrant, attempt, the build's commit,
the delay median and 95th percentile, actions a minute) and **an entrant record of kind `person`**
(`ngc_ladder::record::Entrant`, canonical JSON; kind `anchor` with `--arena-pilot`).

## The feed, live, beside it

`ngc_arena::watch::Watch` (engine-free, std only) serves the seat's feed to watchers **exactly as `serve` serves an
agent**: the brief, then frames composed per watcher by its own `Feed` (full, then deltas against the last frame
*it* was given; newest wins; a window of two frames ahead of its receipts; the `# wall_us:` stamp), and each frame's
`ack` answers the seat's last action as the seat's holder would see it. Beside the frames, **side documents** headed
by a transport comment (a YAML reader ignores comments: an agent's client reads the stream unchanged):
`# doc: action` + `# tick: N` + the action's record line; `# doc: status` (four times a second), `# doc: result`,
`# doc: shot`. A watcher's own documents are read for `seq`, `rate_hz` and `resync` only; one that sets an axis,
presses or turns the head is refused in its next frame's `ack` ("a watcher's controls are not taken: the seat is
held by ...").

- **Rate**: a watcher's `rate_hz` (1 to 360), else the program's `--arena-feed-rate` (default 60; a replay: the
  entrant's own `rate_hz` from the record, so the line of sight is refreshed at the ticks it was in the match). A
  snapshot is taken only at ticks some watcher is due (or the scripted pilot's 30 a second): with no watcher the
  filter costs nothing.
- **Dial and listen.** On this PC the program runs on Windows and Node in WSL. Measured 2026-11-23: a WSL process
  cannot connect to a Windows listener on 127.0.0.1 (refused; WSL2 in NAT mode, no `.wslconfig`), and a Windows
  process can connect to WSL's 127.0.0.1 (WSL's localhost forwarding). So the program **dials** the viewer
  (`--arena-viewer P`, default 7361; again every second while none is connected) and **listens** only when asked
  (`--arena-feed-port P`, for a client on the Windows side). Neither binds anything but 127.0.0.1 (no firewall
  prompt).

## The viewer (second screen)

`node native/tools/arena-view/view.mjs` (Node 22, no dependency): it takes the program's feed on 127.0.0.1:7361,
folds it as an agent's client does (`feed.mjs`: the feed's YAML subset, `fold` ported from feed.rs, every scalar kept
as the text the feed printed), and serves a page on http://localhost:7370 (Server-Sent Events at 30 a second).

**Why a page and not a terminal program:** the second monitor is a browser window already (Opera GX), a page scales
its type to the monitor (the font follows the window's height: about 23 px on a 1080 p screen), it can light a key
and let the light fade, and the same page renders a saved state for the pictures; a terminal would need a fixed
font size and redraw tricks for the same.

**What it shows** (`evidence/native-arena-view/viewer-*.png`):
- left: **the frame an agent in this seat holds**, folded, in block YAML, with the frame's header (`seq`, `t`,
  full or delta and its base, bytes, `ack`). **Every key keeps its line**: a key not in this frame (the panel when
  the head looks away, `ground` above 60 m) is shown dimmed as `~`; the `view:` list is sorted by id (isl-4, isl-10,
  isl-11, pad-4, pad-9), a thing out of sight keeps its line dimmed. **A value that changed in the last half second
  is lit** amber, fading out over the half second.
- right, top: **the action**: his controls as the actions left them (`set: cyclic / collective / pedal`, `press`,
  `head`), each field lit for half a second after an action set it, the newest action's record line, the frame it
  answered and the delay from that frame to the action (ticks / 360).
- the feed: frames a second, bytes a second, full frames a second, the median frame -> action delay over 5 s, the
  stamp -> viewer delay (two clocks: Windows' and WSL's), frames folded and refused.
- the match: live or replay, the entrant and its kind, the goal, the clock, the score, the camera; for a replay the
  digest check (`THE SAME` in green, `DIFFERENT` in red). At the end, the score table.

## The replay and its controls

`--arena-replay FILE`: the record is first re-run in process to its end (`Record::replay`) and its digest compared
with the recorded one (shown on the screen and on the viewer: `CHECK re-run digest ..., recorded ...: THE SAME`);
then a fresh session (`Record::session`) is stepped in real time, each recorded action applied at its tick and sent
to the watchers. The entrant's name comes from `<record>.result.json` when it is beside the record.

| Key | |
|---|---|
| Space | pause |
| `-` / `=` | speed down / up: 1/4, 1/2, 1, 2, 4 (`--arena-speed X` at start) |
| Left / Right | 10 s back / on |
| 0 .. 9 | jump to 0 %, 10 %, ... 90 % of the record |
| Home | the start (`--arena-at S` at start) |
| V | chase -> **cockpit: the entrant's own head** (the session's head, where the feed's `view` and `panel` come from) -> free camera (right mouse to look, W A S D, Q / E down / up, Shift fast) |

A jump back re-runs from tick 0 (a 191 s record re-runs in about a second); the watchers are told to start over (a
new brief and a full frame).

## The linked claim

**What the viewer shows for tick N is what the session composed for tick N; the action shown for tick N is the one
recorded for it.**

1. In process, over a real socket (`cargo test -p ngc-arena --test watch`): a session flown by a script for 12 s
   (the assist chosen, the lift-off, a run forward, the head turned 60 deg right and down and back) is published to
   two watchers at 60 a second; each folds the frames as an agent's client does and holds, for every frame it took,
   the canonical content of the session's own snapshot of that tick (`watch::canonical`: header and sound cues aside,
   keys sorted, things sorted by id, every scalar as printed): **720 of 720 frames (716 deltas), both watchers; the
   actions shown = `Session::applied`, tick for tick**. The second watcher sends a control and is refused; the
   session's record holds only the script.
2. End to end, Rust to the viewer (`examples/watch --fulls` + `view.mjs --dump` + `check.mjs`): the session writes,
   for every snapshot, the canonical content of that tick; the viewer writes what it folded for each frame and each
   action document; `check.mjs` compares.

| Record | Frames folded by the viewer | = the session's composition of that tick | Actions shown | = the record's line at its tick |
|---|---|---|---|---|
| the scripted pilot, seed 0, 30 a second (delivered, 113.5 s) | 3,406 | 3,406 | 3,407 | 3,407 |
| Claude Haiku 5.5, configuration B, inner loop, seed 0, 60 a second (lost: CRASHED, 191.3 s; arena-bot1's run) | 11,472 | 11,472 | 11,620 | 11,620 |

  Both records re-run to their recorded digests (10c3bc920bb56133, 78fc2c3b1ceee579).

3. `node --test native/tools/arena-view/test/*.test.mjs`: the reader's parse, fold (a wrong base refused), `canon`,
   `leaves` and the documents' kinds (4 tests).
4. **The program's session is the crate's session.** The scripted pilot flown live in the program (`--arena-pilot`,
   Windows) wrote `evidence/native-arena-view/live-pilot-s0.rec` (delivered, 946, 113.5 s, digest ceb0432221eb9604).
   `ngc-arena`'s `examples/watch` built for Windows and run headless re-runs it to **ceb0432221eb9604, the same**.

## A record re-runs to its digest only on the platform that made it (found here; matters for F9)

The same records re-run on the other platform give a different digest:

| Record (made on) | Re-run on Linux (WSL) | Re-run on Windows (the program's target, x86_64-pc-windows-gnu) |
|---|---|---|
| scripted pilot, `serve` (Linux) | 10c3bc920bb56133 = recorded | ceb0432221eb9604 (DIFFERENT) |
| scripted pilot, the program (Windows) | 10c3bc920bb56133 (DIFFERENT) | ceb0432221eb9604 = recorded |
| Haiku B, `serve` (Linux) | 78fc2c3b1ceee579 = recorded | aa93c03ae1854f4c (DIFFERENT) |

The flights are the same flight: re-running the Haiku record on both and printing the pose every tick (`watch
--trace`), the digests first part at tick 1948 (t 5.41 s, as she lifts) and **the positions never differ by more
than 1e-9 m (the print's resolution) in 191 s**; the outcomes, end ticks and scores agree (the scripted run's
precision part: 64.0605904477857 on Windows, 64.06059044781773 on Linux). So it is a last-bit difference in some
arithmetic, not a different simulation. **Likely cause (not proven):** `ngc_core::jsmath` already uses the portable
`libm` crate, but `ngc-air`'s `huey.rs` calls `f64::powf` (the platform's C library) three times on the native tune's
path (lines 111, 212, 988: `Air::standard`'s pressure ratio, run every tick here; `aefa`; the power lapse), and glibc's
and mingw's `pow` round differently in the last bit. The on-screen check in a replay therefore says DIFFERENT for a
record made on the other platform; it is not a defect of the replay. For the ladder (F9: "anyone can re-run it") the
server and every auditor must re-run on the same platform, or the crates must use `libm` everywhere (request below).

## Pictures

All through `native/tools/win-run.sh` (NGC_DEST=NGC-1980-arenaview, full screen, the lock and the idle keyboard
honoured), build 63e079d0 (149 fps average over the 113 s live flight, 6.7 ms a frame, p99 8.8 ms, with the session, the filter at 60 a second and the feed on the main thread): one background batch (`--arena-shots` takes pictures at session
times in one run; `--shot` + `--frames 60` ends it). The viewer (WSL relay on 7361) saved its state at each picture
(`# doc: shot`); headless Chrome rendered the page from those states afterwards (`viewer-<name>.png`). Files in
`docs/ngc1980/evidence/native-arena-view/`.

| Picture | What it shows | What is wrong in it |
|---|---|---|
| `live-t9.png` + `viewer-live-t9.png` | the session flown by the scripted pilot through the program's arena mode (`--arena-pilot`), seat view, 9 s: just off the pad (AGL 4 m, VS 600 fpm), the overlay with the pilot's action at tick 3240; the viewer: the frame of tick 3246, the action lit | the overlay (top right) runs over the HUD's long second line (moved down to 150 px in a later commit, not re-photographed); the seat view does not follow the pilot's head (it looks 70 deg right in the feed): fixed after (the cockpit camera takes the session's head for the pilot), not re-photographed; a dark box on the right windscreen post is the cockpit's (seen in every seat view) |
| `live-t35.png` + `viewer-live-t35.png` | in flight, 62 m, 43 kt, the coast and a village ahead; the viewer: 11 things in view, the panel, the action lit | as above; the viewer's first capture lost its last lines (fixed: the type shrinks to fit; re-captured) |
| `live-end.png` | landed on FORGE's pad, 113.5 s: **delivered, 946** (precision 5.8 m, touchdown 0.07 m/s, one over-torque), the score table and the record's path on the screen | "-0" in the table (fixed); the score table sits over the sky and is hard to read without a backing |
| `person-t9.png` + `viewer-person-t9.png` | the person's path: `--press` held Shift (collective) then W: the keys became actions (`collective: 0.404`, `press: [sas_on]` with the first stick action), she is light on the skids in her own dust at 9 s; the viewer shows the action | the frame -> action delay reads 0.0 ms: the person's action was applied before the ticks of his frame (fixed after: now it is his frame's time); not re-photographed |
| `replay-t20.png`, `-t60`, `-t100` + `viewer-replay-*` | the scripted pilot's record (made by `serve` on Linux) replayed at x2, chase camera: crossing the strait at 36 m, the approach, the hover over FORGE's pad in the rotor's dust; `CHECK ... DIFFERENT` | the check says DIFFERENT because the record was made on Linux and re-run on Windows (see "A record re-runs to its digest only on the platform that made it"); the screen now says "(made on another platform?)" |

| `model-t40.png`, `-t120`, `-t186` + `viewer-model-*` | **Claude Haiku 5.5's flight of 18:13 (arena-bot1's run, configuration B with the inner loop) replayed from its record, x2, the camera on the entrant's own head** (V pressed by `--act`): at 120 s the model is looking 157 deg back through the cabin (the pad behind it), at 186 s, 5 s before CRASHED, it flies at 29 m and 35 kt into a hillside; the viewer at 186 s shows **an empty `view:`**: every island and pad out of its sight, the hill in front not a thing the feed names | the check says DIFFERENT (Linux-made record re-run on Windows: the same flight to 1e-9 m, see above); the 120 s picture is all cabin interior (it is what the model looked at, but a reader needs the chase view beside it); the terrain itself is not in the feed (no "ground ahead" key): the feed gave the model nothing to see the hill by, which is a finding about the perception filter (p0 has no terrain in `view`), not about this job |


**Batch 2** (after the widening; build 5d35cfb8+; the YAML window on monitor 2 captured by the program at the same
frame, `*-text.png`):

| Picture | What it shows | What is wrong in it |
|---|---|---|
| `agent-t9.png` + `agent-t9-text.png` | **the agent's direction, live**: the scripted pilot's `client` (WSL) holds the seat through the bridge; the program renders its lift-off; the YAML window on monitor 2 shows the frame it holds (most keys lit: everything moves at lift-off), its answer (`cyclic [0.540, -0.340]`, collective 0.504, pedal 0.5, head yaw 57), "its last answer: 1 ms after its frame", the seat and the watcher with their rates | the seat view is the person's head, not the agent's (yaw 57 in its feed): fixed after (10c6b185), not re-photographed; at lift-off nearly every line is lit, which says "everything changes" but reads as one amber block |
| `agent-t35.png` + `-text` | in flight at 62 m, the coast ahead, `AGENT tick 12588 ...` in the overlay | as above |
| `agent-end.png` + `agent-end-text.png` | landed: **delivered, 945** (5.8 m, 0.06 m/s, one over-torque), the score table on both screens, the record `socket-pilot-s0.rec` written with result and entrant (kind anchor), its median frame -> arrival 0.67 ms; the record re-run headless on Windows: the same digest (32a06aa595ace0b4) | the YAML window's last frame still said `state: running` and "the agent is flying" (the end's frame was not composed for it, nor sent to the agent: the client printed no outcome): fixed after (002d1d9a, `publish_end`; the client then reads "delivered"), not re-photographed |
| `human-t9.png` + `human-t9-text.png` | **the person's direction with the YAML on monitor 2**: `--press` held the collective keys, then W: 9 m up, the YAML shows the frame (AGL, heading, attitude lit) and "HIS INPUTS, AS THE ACTION AN AGENT SENDS": `collective: 0.470`, the newest action `{seq: 1769, set: {cyclic: [0, 0]}}` (W released) and "answers frame 1769: 8.3 ms later" (his frame time) | the frame's header line wraps ("47 B" on a line of its own) at that type size |
| `model-t186.png` + `model-t186-text.png` | the Haiku flight's replay at 186 s (x2, from `--arena-at 160`) with the YAML window: **its `view:` empty** (one slot, dimmed), 29 m and 35 kt, the entrant's held `set` lit (`cyclic [0.055, 0.167]`, collective 0.306), "flown by claude-haiku-5-5-B-inner", "check: DIFFERENT (other platform?)"; 5 s later it hits the hill | the same as the first batch's model pictures (the check, the terrain the feed does not name) |

## Both directions live: who holds the seat

`--arena-seat human` (the default), `pilot` (= `--arena-pilot`: the scripted pilot inside the program, reading the
frames' text) or **`socket`**: the program hosts the session and draws it, and the seat's controls come from one
client on the session's socket, exactly as on `serve`: it is given the brief and its frames (its own `Feed`, its
`rate_hz`, newest wins, the window of two), and its actions are taken at the next tick, recorded and answered in its
next frame's `ack`. Nothing else is sent to it (the side documents go to watchers only), so any client of `serve`
plays here unchanged. A second client on the seat is refused (`# doc: refused`). The match's clock starts with the
agent's first document (its `rate_hz`), as `serve`'s starts with the connection; if the agent leaves before the end,
the match stops there and its record is written with status `void`.

- **The WSL bridge.** The agents (`client`, `bot.mjs`) run in WSL and connect to 127.0.0.1; WSL cannot reach the
  program's loopback on Windows. `view.mjs --seat-bridge` listens for the agent on 7360 and for the program on 7362;
  the program (`--arena-seat-dial`, default 7362) dials it every second until it is there; the bytes go through
  unchanged (the program's brief waits in the bridge until the agent connects). A client on Windows' side can
  connect straight to the program with `--arena-seat-port P`.
- **Proven headless** (`examples/host.rs`: the program's seat calls without the window) through the bridge, real
  time: the scripted pilot's `client` at 30 a second **delivered (945, 113.5 s), its frame -> arrival median 0.59 ms,
  p95 0.85 ms through the bridge**; the record replays in process to the same digest. The model harness in its mock
  mode (no model called: `bot.mjs --model mock --delay-ms 300 --port 7374`, seed 1) joined the same way and **delivered
  (898, 121.6 s, 385 decisions at 3.2 a second, all applied; $0)**; its frames reached it 0.54 ms (median) after
  their ticks through the bridge. (Its summary prints `frame -> effect median undefined`: with `--port` the harness
  reads the delays from the server's record, which this host wrote to a path it was not told: pass `--record`.)
- **What the screens show of an agent**: its answer as the action (the right column of the YAML window and of the
  page), the delay of its last answer (frame -> arrival, wall clock, `# delay_ms:` in the action document), and **its
  own note**: any comment line in its action document (the harness's `# ` line, the model's memory) is kept and shown
  (`# note:` in the action document; "its note" on both screens).
- In the program's overlay: `SEAT waiting for the agent ...`, `the agent is flying, its last answer N ms after its
  frame`, or `the agent left`; `NOTE ...`; `AGENT tick N: {...}`.

## The YAML on the second monitor

`arenatext.rs`: a second window of the program, borderless full screen on the first monitor that is not the
primary one (`--arena-text auto`, the default in arena modes; `--arena-text 1` the next; `--arena-text off`).
His monitors (read with PowerShell, 2026-11-23): DISPLAY7 primary 1920 x 1080 at (0, 0); DISPLAY6 1536 x 864 (logical)
at (-884, 1080), below and to the left. The program composes the seat's frames from its own snapshots 60 times a
second with a `Feed` of its own, reads each back and folds it as an agent's client does, and draws:
- left, two columns: `task`, `head`, `hud` | `panel`, `ground`, `sound`, `controls`; below, the full width:
  `view`, one thing a line, sorted by id. Every key on its own line; a line whose value changed in the last half
  second **lit amber, fading**; keys this frame does not carry kept dimmed as `~`. The frame's header (`seq`, `t`,
  full / delta on its base, bytes) on top.
- right: the action being sent (his inputs, the agent's answer, the scripted pilot's or the record's: the held
  `set` lit for half a second after each action, `head`, the newest action's line, the frame it answers and how
  long after), the agent's last delay and its note, the match (live / replay, entrant and seat, goal, clock, score,
  outcome, the score table at the end, the replay's check), the feed (frames shown, watchers and their rates).
- The type is sized each refresh to the largest that fits the longest column and the widest line (10 to 34 px).

**Why a window of the program rather than the page in Opera GX** (the user's browser): the program has the frames in
memory (nothing to start beside the game, no socket, no WSL relay to lose), the engine places the window on the
monitor Windows reports (a Chromium started while the browser is already running opens its window in the running
instance and ignores `--window-position`; a separate profile would be needed), its picture is taken by the program's
own screenshot at the same frame as the game's (`<shot>-text.png`), and it closes with the game. Keys and the HOTAS
keep working whichever window has the focus (the engine's keyboard state and hotas.rs's devices are the process's).
**The page stays** (`view.mjs`, http://localhost:7370) for one monitor, another PC, or a browser; both read the same
feed.

## How to start it

The launcher, from WSL (it starts the page and the seat's bridge, the agent when there is one, and the game through
`win-run.sh` without waiting for an idle keyboard, since he starts it himself; the game is built from the checkout the
launcher is in and lands in `%USERPROFILE%\NGC-1980-arena`, never over the main build the desktop shortcut runs):

| He wants | One line |
|---|---|
| I fly, the YAML on monitor 2 | `native/tools/arena-view/arena.sh fly` (`fly 3 jayjay`: seed 3, entrant name) |
| the scripted pilot flies, I watch | `native/tools/arena-view/arena.sh pilot` |
| the model flies, I watch (**costs API credit**: arena-bot's ledger and caps; the key file must exist) | `native/tools/arena-view/arena.sh model 0 --config A` |
| replay this record | `native/tools/arena-view/arena.sh replay ~/.local/share/ngc-arena/runs/haiku/<file>.record` |

Without the launcher (PowerShell, in the game's folder; the YAML window opens by itself):
`.\ngc1980.exe --arena e0 --entrant jayjay` (fly); `.\ngc1980.exe --arena-replay recs\haiku-B.record` (replay);
`.\ngc1980.exe --arena e0 --arena-seat socket` (an agent; then in WSL `node native/tools/arena-view/view.mjs
--seat-bridge` and the agent on port 7360). Without the game (WSL): `cargo run --release -j 4 -p ngc-arena --example
watch -- --record <file> --dial 7361` (a record and its feed for the page).

## For those who follow

- **A second seat** (the soldier's, `native-soldier1.md`): `Watch` is per seat and knows nothing of the Huey: a
  soldier's session publishes its own snapshots and actions to its own `Watch` (a second port, or a `seat:` in the
  status note and a watch per seat on one relay). The viewer is generic over the feed's YAML (it lays out whatever
  keys come, keeps their lines, lights their changes); only the action panel names the Huey's axes (`cyclic`,
  `collective`, `pedal`) and needs the seat's action keys (from the brief) to be generic. What does not generalise:
  `arenaplay.rs`'s mirror into huey.rs's `Flight` is the Huey's; a soldier's seat needs the same three pieces against
  foot.rs (mirror, inputs as actions, the cameras).
- **A second event**: `Record::config` refuses an event this build does not know (only E0); `EventDef` by name and
  the program's `--arena <event>` parse are the two places to extend.
- **Two seats in one session** (E3): one `Watch` per seat, each fed its own filter's snapshot; the program draws the
  other seat's craft from the session (today only its own Huey is mirrored).
- **A network between the program and a session on another machine**: the program would stop stepping the session
  and read frames and the session's state from the server instead. Three things change: (1) the drawing needs more
  than the feed (the feed is the filtered, rounded view; the renderer needs the pose at full precision and the other
  things in sight): a second, renderer-side stream from the server, filtered by the same perception (ARENA.md F2);
  (2) the person's actions go up the socket with their `seq`, and the server measures the round trip (F7); (3) the
  drawn pose becomes a prediction between server ticks (here no prediction is needed because the session is local).
  The watch's framing, the side documents and the viewer carry over unchanged (the viewer would dial the server).
  Nothing here is networked beyond 127.0.0.1.

## Requests

0. **ngc-air (owner of huey.rs): cross-platform bits.** Replace `f64::powf` by `ngc_core::jsmath::pow` (or `libm::pow`)
   at huey.rs lines 111, 212 and 988, then re-run `ngc-arena`'s replay of one record on Linux and on Windows
   (`examples/watch --record F --speed 100000`, the Windows build run headless through WSL interop) until the
   digests agree; a workspace lint (`clippy::disallowed_methods` for `f64::powf`, `exp`, `ln`, `sin`, ... in the
   engine-free crates) would keep it so. Without it a record is auditable only on the platform that made it.
1. **Workspace / WSL**: none required. If the user ever turns on WSL's mirrored networking (`.wslconfig`:
   `networkingMode=mirrored`), the program could listen and the viewer connect (`view.mjs --connect P` already
   exists); nothing else changes.
2. **ngc-app owners (huey.rs)**: `pub(crate) struct FxGround` (arenaplay.rs keeps a private copy) and a
   `pub fn mirror_game(g: &HueyGame, vel: Vector3, res: f64, fl: &mut Flight)` shared by huey.rs's `mirror` and
   arenaplay.rs's, so the two cannot drift.
3. **arena-bot (its owner)**: (a) a `# ` comment line in each action document carrying the model's memory or
   reason (the screens show any comment line as "its note"; this branch's copy of bot.mjs sends none); (b) when it
   joins a match with `--port`, the delays are read from the server's record, which the program writes on Windows
   (`%USERPROFILE%\NGC-1980-arena\arena-runs\`): a `--record` that accepts that path through `/mnt/c/...`, or the
   program's `--arena-record` given a WSL path, would let it summarise a flight watched in the program.
4. **ngc-arena (whoever is next)**: `schema_text()` (asked by arena1 and arena-bot1) would also give the viewer the
   seat's action keys for a generic action panel.
5. `HueyHost::frame_fixed` (asked by arena1) is **not needed** for the arena any more: the program now draws a
   session instead of stepping its own host. It is still what E1 needs if a person's flight in the ordinary game
   (not the arena mode) is to be scored.

## Native departures

All of it is native (no JS counterpart). Against the program's ordinary Huey (how to get it back: run without
`--arena` / `--arena-replay`):
- **The step**: the session's fixed 1/360 s tick instead of the display's frame.
- **No carrier drawn** in arena mode (the session has none).
- **The keyboard's stick and collective** are integrated in arenaplay.rs at heli.js's rates into axis values and sent
  as a stick; the game's own key path (`Keys`, `coll_kb`) is not used. The feel is the same rates; what differs is
  that the session's input layer sees a HOTAS, so a keyboard pilot's first action carries `sas_on` (see above).
- **The cockpit's switches are not clickable** in arena mode (a click is not an action in E0's set); the weapons,
  the sight, flares, chaff, the winch, the starter and logistics are not in E0's action set and say so.
- **The pause menu stops the session's clock** (Escape): a rated match should not pause; a practice session may. The
  record is unaffected (it counts ticks).
- **The person's head from the chase camera** is sent as the seat's forward look: the chase camera sees more than
  the seat does (ARENA.md F4); arena mode starts in the seat for that reason, and the screen says "VIEW chase: not the
  seat's view" while it is on.

- **The socket seat's clock starts with the agent's first document** (`serve` starts it at the connection): the
  program may load for a minute before an agent arrives; the match should not run meanwhile. **An agent that leaves
  ends the match** (record status `void`), as `serve` ends on a closed socket.
- **A second window** (the YAML on monitor 2) in arena modes: `--arena-text off` gives the one-window program back.

## Improvements

**Made (beyond the brief's letter):**
- The replay's cockpit camera is **the entrant's own head** from the session (where the feed's `view` and `panel`
  come from): watching a model's flight from its eyes shows what it chose to look at (the Haiku flight of 18:13 looks
  157 deg back and 28 deg down at t 103 s, the pad behind it).
- The viewer keeps every key on its line (absent keys dimmed) and sorts the things in view by id: nothing jumps.
- The record of a live flight is written with the ladder's result **and** an entrant record of kind person, so a
  person's flight enters the ladder's ledger as it is.
- `examples/watch.rs`: any record and its feed without the program (for a monitor, a test, a headless box).
- The program's screen shows the arena's state (goal, clock, score, the action he is sending, the feed's watchers and
  rate), and at the end the score table and the record's path.

**Seen, not done (a sentence each on what it takes):**
- **The feed has no terrain in front of the seat**: the Haiku flight replayed flies into a hillside with an empty
  `view:` (every island and pad hidden by that hill, the hill itself not a thing p0 names); a person sees the slope
  fill the windscreen. The perception filter needs the ground ahead (e.g. `ground.ahead_m` along the velocity, or the
  terrain's height on a few bearings at the eye's level) for F2/F3 to hold; a day in `perception.rs` and a rules
  version p1.
- A model's own reasoning beside its actions: arena-bot1's `<record>.bot.json` holds each call's decision and timing;
  the viewer could show the decision that produced the action at tick N (an hour: read the file, index by tick).
- The F-keys still change craft in arena mode (F2 .. F8 leave the Huey while the session runs on): arena mode should
  refuse them (a run condition on drive.rs's switch, its owner's file).
- The cockpit's switches by mouse as actions (`press: [sas]` from a click on the SCAS switch): map the cockpit's hit
  ids to `Press` (an hour).
- A person's feed cadence: a live session takes snapshots only for watchers, so the line of sight's refresh ticks
  depend on who watches; harmless for the viewer, but for scoring "what was he shown" a fixed cadence (60 a second)
  regardless of watchers would make it reproducible (one line, costs about 2 % of a frame).
- The perception filter's thresholds against a person (ARENA.md F3): this mode is the scene for it: fly with the
  viewer beside, and ask at which range a pad is really seen.

## What I did not verify

- **No model was called** (by the standing conditions): the "model flies" launcher (`arena.sh model`) was not run; its
  path was exercised with the harness's mock (`--model mock`, no API call) through the bridge, headless (`host`), not
  with the program on Windows.
- **The launcher itself was not run** (it opens the game without the idle wait, for him only): its parts were (the
  bridge, the client, `win-run.sh` with the same arguments in the picture batches, the replay's copy). Its first
  `fly` / `pilot` builds the game into `%USERPROFILE%\NGC-1980-arena` (a minute or more the first time).
- **A person on a real stick, throttle and pedals**: only the keyboard path was driven (`--press`); the HOTAS path
  (force trim, the throttle's "whichever moved last") is code read against huey.rs, not flown.
- **Focus with two windows**: the YAML window is created unfocused; whether Windows still gives it the focus at start
  on his PC, and whether a HOTAS keeps reporting when the YAML window has the focus, was not tested with his devices.
- **The YAML window on a single-monitor PC** (it then does not open; the page is the way) and **on a monitor with
  another scale** than his (1.25) were not tried.
- **The pictures after the last fixes** (the agent's head as the cockpit view, the final frame to every client, the
  overlay below the HUD, the header that fits) were not re-photographed; each is listed under its picture.
- **Opera GX** was not opened (the page was captured with headless Chrome); the page's flags-free design should not
  depend on the browser.
- The cross-platform digest difference's cause (`f64::powf` in ngc-air) is a hypothesis: the first differing tick
  was found (1948), the operation was not.
