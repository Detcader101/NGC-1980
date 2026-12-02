---
name: benchmark
description: >
  Measure a game or simulation so that a claim about it can be believed: frame times and smoothness as a player
  feels them, behaviour at its edges (a controller's response, a vehicle's limits, a flight envelope) as a table of
  the new against the old, a gate of scripted runs a build must pass before a person gets it, and a before / after
  comparison that survives a second look. Use it whenever someone asks "is it faster", "is it smooth", "did this
  break anything", "benchmark the units", "test everything", "run the checks", "does it feel right", "prove the
  change helped", wants numbers for a hand-off or a report, is about to ship or deploy a build, or says a result
  "feels" better or worse without a measurement behind it. Use it too when briefing an agent whose work must be
  proven by numbers or scripted runs rather than by its own say-so.
---

# Benchmarks that can be believed

A benchmark is an argument made with numbers. It is worth making only if a sceptical reader, with the same
machine, could run it again and get the same answer, and if the number stands for something a person would
notice. Most bad benchmarks fail in one of four ways: they compare runs taken hours apart on a machine doing
different things; they report a mean when the complaint was a stutter; they measure what is easy instead of what
was asked; or they report a pass that never exercised the change. The rules below are there to stop those four.

## What kind of question is it

| The question | The measurement | The table's columns |
|---|---|---|
| "Is it smooth / fast enough?" | frame times over fixed scripted views | view, median, 99th percentile, worst frame, the machine's load during the run |
| "Did the change help or hurt?" | the same views or cases, old and new, **in one session, interleaved** | case, old, new, difference, is the difference outside the noise |
| "Does it behave right?" (a controller, a vehicle, an aircraft) | scripted inputs on the simulation without a window; edge cases as data | case, exact / old value, new value, target with its source, met or not |
| "Is this build safe to hand over?" | a gate: a fixed list of scripted runs, each pass or fail | run, exit code, error lines in its log, its picture exists, the tested file is the candidate |
| "Does it look right?" | not a number: a fault-finding sheet of pictures (the blueprint skill) | picture, what is wrong in it |

Say which of these you are doing before you run anything, and what number or picture would change the decision.

## Rules that protect the result

1. **Compare within one run.** Old and new on the same machine, the same hour, interleaved (A B A B), from the same
   client. A number from yesterday is not a baseline: the machine was doing something else. If no baseline can be
   built, say "no baseline" instead of comparing to an old figure.
2. **Find the noise before claiming a difference.** Run the unchanged setup twice; the gap between those two runs is
   the noise. A difference inside it is "cannot tell", which is a result. One run is indicative only: say so.
3. **Report what a person feels, not the mean.** For smoothness: the median, the 99th percentile and the worst
   frame, against the budget (a frame time for the display's rate; nothing over a hitch threshold after warm-up).
   The stalls people feel (the first time a model appears, starting a battle, changing vehicle) are often outside
   the measured window: log every frame over the threshold with what was being built or spawned in it.
4. **A quiet machine, or the load written beside the number.** Other builds, other test windows, a game the person
   is playing: each one changes frame times. Run benchmarks alone; record the load average in the table; if the
   machine was busy, label the result as taken on a loaded machine and schedule the quiet run.
5. **Fix everything that is not the subject**: the build (run one copied file to the end, whatever is built
   meanwhile), the seed, the scene, the resolution, the renderer, the sampling. A comparison with mismatched
   settings is refused, not footnoted.
6. **Behaviour must not depend on the frame rate.** Step the same scripted input at 60, 144 and 360 frames a second
   and compare the state: a fixed tick should give bit-identical results; where it does not, that is a finding of
   its own, usually more important than the number you came for.
7. **A target has a source.** "Stops in 0.3 m" means something only next to where 0.3 m comes from (a manual's
   chart, a published measurement, a stated design choice). A row without a source is the model agreeing with
   itself: mark it so.
8. **A pass must have exercised the change.** Read the run's own output for the line that proves the feature ran
   (the mode attached, the new path was taken, the counter moved). A window that opened and closed is not a test.
9. **Money and other people's screens need a yes.** A run that costs (a paid model, a cloud machine) or takes over
   the person's display waits for his word, states its cap first, and keeps a ledger. Forcing a window onto a
   screen someone is using is done only when he says so.
10. **Say what failed and what was not measured**, in the same table as what passed.

## Frame-time runs

- A fixed list of views (still cameras, a moving flight, a drive, a walk, the heaviest scene), each a scripted run
  with a frame count and a picture at the end; three repetitions a view; the table shows the best median of the
  three and the worst 99th percentile (other load only ever adds time).
- Measure from a moving camera as well as still ones: costs that scale with motion (streaming, shadows, culling)
  hide in a still view.
- When a view is over budget, split it: the GPU's time per pass, the CPU's time per system, with and without the
  suspect feature behind its switch, in the same session.
- Keep the baseline table in the findings with its date, its build and its conditions, and put each new table
  beside it rather than replacing it.

## Behaviour tables (edge cases)

A case is data: a start state, scripted inputs over time, the quantities to read, the target and its source. One
headless program runs every case on the old (or exact) path and on each new option, at the three step sizes, and
prints one table. Cover the ordinary response (time to 90 % of speed, stopping distance, time to the sights) and
the edges where things break (the limit of an envelope, an engine failure, a slope a vehicle stalls on, a landing at
the limit of sink rate, a wall, a step, a low ceiling). The first row of the report is the new against the old;
what a person should try first with his own hands is the last, because feel is not in the table.

## The gate

A build reaches a person only through a gate: build once, strip to a candidate file, copy it once into a test
folder, run every line of a committed list from that one file, and deploy only if all lines ran and passed and
nothing of his is running; keep the program it replaces. Things that have gone wrong and must not again:

- **A program started inside a `while read` loop reads the loop's stdin** and eats the rest of the list (a Windows
  program started from a Linux shell does this silently): put the list on its own file descriptor and give every
  program `< /dev/null`; then **count the runs against the list** and refuse to deploy on fewer.
- **A lock held by a child process outlives the parent you killed**: when a queue stalls, list who holds the lock
  (`lslocks`, `/proc/locks`) before assuming the tool is broken.
- **`pkill -f` and `pgrep -f` match your own command line** if it contains the pattern: put such helpers in a
  script file, or you kill your own shell.
- A queue that waits for an idle keyboard while holding the lock blocks everything behind it: a forced series of
  runs takes the lock once for the whole series.

## Report

Lead with the answer to the question that was asked, then the table. Always: the build's identity, the machine's
condition (quiet or loaded, and with what), how many runs stand behind each number, the noise, what failed, what
was not measured, and where the raw outputs are. Keep visual observations apart from automated checks: a non-blank
frame does not establish correct scenery, and a count of objects does not establish that they are visible.

## Project notes

Commands and paths for a particular project belong in a reference file: for NGC-1980 see `references/ngc1980.md`.
