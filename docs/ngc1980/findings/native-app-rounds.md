# Findings: ngc/native-approunds (the player's weapons on real rounds, in the program)

Brief: `docs/ngc1980/native-briefs/common.md` + `app-rounds.md`. Program files: `native/app/ngc-app/src/shots.rs`,
`shotsdraw.rs`, `range.rs`, `reticle.rs`, `reticle.wgsl` (new); one function in `ngc-models-air`
(`hueysight::harmonise_huey_sight`). Everything here runs only with `NGC_ROUNDS=real` (`crate::scale::rounds()` =
`Scale::Real`); with the default the program is what it was.

### State (rewritten at every commit)
- Committed: d046561f rounds flown and drawn without the war; 7429d63f the reflex sight (reticle.rs/.wgsl,
  `harmonise_huey_sight` + test, goldens `models/` 77/77 unchanged) and the range rig; 83642fd0 merge ngc/native
  9d85489e; b13f1d04 the elevation drum (`,` / `.`) + the engine-free table; ddf93a93 the rocket selector (C);
  2dcd407a the Tomcat's rounds flown with the war too; db7efdcb the far tracer as a 3 px point, findings; this commit: merge of ngc/native 824875a2 (the controls: binds.rs), the selector moved onto `binds::Ctl`, `,` `.` C ignored with a modifier. Batch 3 builds the merge.
- SEEN: the default pair (42a44a41 vs 83642fd0: same picture, report differs only by wall-clock jitter, no
  approunds line) and r-gun600-chase (gun on the pad at 600 m: 40 impacts 6.8 m short, = the engine-free 6.9 m;
  the tracers nearly invisible from behind: hence TRACER_DOT_PX). No log had wgsl/naga/ERROR/Validation/panicked.
- WRITTEN, NOT RUN (pictures frozen 09:3x while Jay Jay plays): batch 1's other 7 runs and batch 2 (both queued and
  SIGSTOPped inside win-run.sh: leave them), batch 3 (`approunds/batch3.sh`, not started: start it when pictures
  may run; it waits for batch 2). The reticle shader has never been drawn; the drum, the selector, the 3 px dot,
  the Hornet's and the Tomcat's tracers, rockets on screen, `--war` with real rounds: all unseen.
- Next: when allowed, read every log for wgsl/naga/ERROR/Validation/panicked first, then the pictures and the
  range lines; copy the best into evidence/ (at most 12).
- Do not trip over: picture runs copy a saved exe (scratchpad `run.sh`, NGC_KEEP=1, OUT=afterN); never build the
  Windows release while a batch's build step runs; cargo at -j 3 while he plays.

## The range table (engine-free, flat dry ground at y = 0)

The program's own `range.rs` (the hold's solve: her nose turned and pitched until the sight line from the design eye
passes through the target) and `shots.rs` (the rounds flown at 1/144 s steps, the impact where the frame's path meets
the ground), compiled outside the program on Linux (scratchpad `approunds/rangecalc`); the rounds fired as
hueygame.rs fires them (the gun: `p + aim * 5`, `launch(M80, aim, 0)`; the rockets: from `(+-1.7, -0.4, -0.6)` in
her frame, `launch(Ffar, fw, 0)`), the Huey 30 m above flat ground. "Seen" is the impact's angle from the target as
the eye sees it; `rounds::fly` is the reference time of flight to the target's distance along the launch line.

| Weapon, range | Drum | Time of flight (rounds::fly) | Drop below the launch line | Impact against the target | Seen from the eye |
|---|---|---|---|---|---|
| M60D 300 m | GUN 550 (harmony) | 0.42 s (0.41) | 0.7 m | long 8.9 m | +2.9 mil |
| M60D 300 m | GUN 300 | 0.41 s (0.41) | 0.7 m | long 0.1 m | 0.0 mil |
| M60D 600 m | GUN 550 (harmony) | 0.96 s (0.98) | 3.8 m | short 6.9 m | -0.6 mil |
| M60D 1,000 m | GUN 550 (harmony) | 1.62 s (2.13) | 16.1 m | **short 157.8 m** | -5.8 mil |
| M60D 1,000 m | GUN 1000 | 2.14 s (2.13) | 16.1 m | long 2.6 m | +0.1 mil |
| FFAR 500 m | ROCKETS 1500 (harmony) | 1.85 s (1.57) | 31.7 m | **long 162.3 m** | +15.1 mil |
| FFAR 500 m | ROCKETS 500 | 1.57 s (1.57) | 31.7 m | 0.0 m (+-1.7 m across: the pods) | 0.0 mil |
| FFAR 1,500 m | ROCKETS 1500 (harmony) | 3.40 s (3.41) | 123.8 m | short 3.4 m | 0.0 mil |
| FFAR 3,000 m | ROCKETS 1500 (harmony) | 4.12 s (6.95) | 344.6 m | **short 1,160 m** | -6.5 mil |
| FFAR 3,000 m | ROCKETS 3000 | 6.91 s (6.94) | 342.1 m | short 9.3 m | 0.0 mil |

The jets (the same physics outside the program: the Hornet at 150 m/s along her nose in a 10 deg dive on a ground
target, the nose set so the pipper lies on the target; the Mk 82 released level at 200 m/s):

| Weapon | Sight | Time of flight | Impact against the target |
|---|---|---|---|
| M61 500 m slant | pipper at its 450 m default (no radar target: ground targets never get one) | 0.46 s (fly 0.46) | short 0.6 m along the ground (0.1 m across the line of sight) |
| M61 500 m slant | pipper ranged 500 m | 0.46 s | 0.0 m |
| M61 1,000 m slant | pipper at 450 m | 1.01 s (fly 1.03) | short 15.2 m along the ground (2.6 m across the line of sight) |
| M61 1,000 m slant | pipper ranged 1,000 m | 1.03 s | 0.0 m |
| Mk 82 from 300 m | CCIP (`rounds::ccip`, 193 mil below the horizon, 1,564 m ahead) | 7.82 s | 0.01 m beyond the CCIP |
| Mk 82 from 1,000 m | CCIP (343 mil, 2,856 m ahead) | 14.28 s | 0.00 m |

**What it says.** The jets' sights are right on real rounds (the pipper and the CCIP fly the same `ngc_air::rounds`
as the round; the 450 m default pipper puts strafing rounds 15 m short along the ground at 1 km in a 10 deg dive:
2.6 mil, inside the pipper's 18 px ring). The Huey's sight, harmonised once, is right only near its harmony range:
the M60D's line bends 16 m by 1 km and the FFAR's 345 m by 3 km, so a fixed line misses by 160 m to 1,160 m along the
ground at a hover's grazing angle. The real XM60 is set from a range card with its elevation knob; the program now has
that knob (`,` / `.`), and with it set every case lands within 0.3 mil.

## Native departures

| What the JS does | What the program does on `NGC_ROUNDS=real` | Why | The JS's back |
|---|---|---|---|
| The player's rounds go into war.js; without the war the program counted them and drew nothing (the Huey) or a spark (the jets) | Without the war, shots.rs flies them on `ngc_air::rounds` and they strike the ground, the sea, her deck; with `--war` the war takes them as before | the rounds must be seen and land where they land | `NGC_ROUNDS` unset |
| Every round is drawn (war.js `tracer`) | Only tracers: one round in five of the M60D (FM 23-67: four ball to one tracer); every M61 projectile (each stands for five rounds: jetplay.js fires 20 a second for 100 rounds a second, and one in five of those is the tracer) | a belt is mostly ball | `NGC_ROUNDS` unset |
| The reflex sight's reticle is a collimating shader harmonised for the source's rockets (14 mil); the native program drew the glass without it | On Real the glass is drawn with the ported shader (reticle.wgsl) and harmonised to the weapon last fired (ROCKETS 1,500 m: 84.7 mil; GUN 550 m: 6.1 mil), the lamp given a gain in the HDR picture | the reticle must be seen and tell the truth | `NGC_ROUNDS` unset (the glass as before) |
| One fixed sight line | An elevation knob: `,` / `.` step the drum's range (ROCKETS 500-3,500 m, GUN 300-1,100 m), the message names the setting and its mils | a fixed line misses by 160 to 1,160 m away from its range (the table) | do not press `,` / `.` (each drum starts at its harmony range) |
| G ripples rockets while held (0.2 s apart) | A selector, C: SINGLE / PAIR / RIPPLE (RIPPLE the default: the JS's); on SINGLE or PAIR the program takes the ROCKETS action back (`binds::Ctl::held` and the HOTAS state's rocket button, which hueygame.rs reads as `ctl.rocket`) once one or two have left, until it is let go (reticle.rs `rockets`) | the M158 pilot chooses pairs or ripples | leave it on RIPPLE |
| (no such thing in the war's absence) | The TOMCAT's real rounds are flown by shots.rs with or without the war (war.rs does not take hers): seen and striking, harmless to the war's units | they were piling up unflown with `--war` | `NGC_ROUNDS` unset |
| A tracer is a dot (war.js `tracer`) | A streak `scale::streak(speed)` long, at least 1.6 px wide; seen end-on at least 3 px (`TRACER_DOT_PX`, not yet seen) | 28 m a frame at 838 m/s; from behind a 1.6 px tracer 600 m out was two dim pixels | `NGC_ROUNDS` unset |

## In the program (seen)

- **The default run is unchanged**: evidence `01-default-before-42a44a41.png` (the orchestrator's build of
  ngc/native) and `02-default-after-83642fd0.png` (this branch after the merge), `--autofly --frames 900 --press
  450-750:KeyF,600:KeyG`: the same picture but the rotor's phase; the reports differ only in what the wall-clock
  frame times give (13 against 14 door-gun rounds, AGL 4.8 against 4.6 m: the sim steps on real frame time); neither
  has a `player rounds` or `huey reticle` line (no resource of this job exists on the default). The later commits
  (drum, selector, Tomcat, dot) are all behind the same `Scale::Real` resources: batch 3's `r3-default` re-proves it.
- **The door gun at 600 m** (`03-real-gun600-chase.png`, `--range gun:600`): the Huey held 20 m above the ground
  north of HOME ISLAND's pad (34 m above it), nose -2.9 deg; 50 rounds fired (10 tracers), 40 struck, mean 0.96 s
  (rounds::fly 0.98 s), 6.8 m short and 0.0 m across (seen -0.7 mil), worst 7.0 m: the engine-free table's 6.9 m.
  The picture: the pad across the water; the tracers, seen from behind along their line, are two dim orange pixels
  (one is above the pad's shore at the crop's top) and the 7.62 mm dust at 600 m is not seen at all. Hence the 3 px
  end-on point; the impact's dust at that range needs the effects agent (fx.js `impact` is sized for 135 m).

## For the sim agents (faults and figures in the crates; nothing edited there)

- `ngc-air/src/hueysight.rs:41` `sight_line_for(eye, Real)`: correct in a hover, but the real FFAR weathervanes into
  the relative wind: fired at 40 kt from the hover attitude it lands **325 m short at 1,500 m** (80 kt: 384 m;
  3,000 m at 80 kt: 1,288 m short; the engine-free check `rockets_moving` in scratchpad `approunds/rangecalc`). The
  real card has airspeed columns; an airspeed term in the sight line (or the drum) is wanted.
- `ngc-air/src/jetplay.rs:1148`: the gun pipper is not drawn in A/G (`self.mode != JMode::Ag`) and ground targets
  never range it (the radar designates air contacts only), so strafing uses the 450 m default: 15 m short along the
  ground at 1 km in a 10 deg dive (2.6 mil: tolerable; a ground-ranged pipper would be exact).
- `ngc-air/src/tomcatplay.rs:129` `Wpn::Gun => [0.0, 800.0]` (the SHOOT cue's envelope): the M56 on Real reaches
  1,000 m in 1.03 s at 800 m/s; 800 m is the source's figure. The Hornet's `shoot` (jetplay.rs:1072, 120-1,100 m on
  lock) is the AIM-9's game envelope, not the gun's: unchanged.
- The war draws every round the player fires (no belt): `app-war3.md` item 5 should draw one in five as shots.rs does.

## The two streaks (this job's and the effects agent's)

shotsdraw.rs draws each tracer as its own entity: a unit cube scaled to (width, width, length) with an emissive
`ModelMaterial`, the width kept at 1.6 px (3 px end-on). `ngc/native-appfx`'s fxdraw.rs `streak_mesh` draws all of
the effects' streaks (fxlook.js `Streaks`: tracers, flashes, ricochets) as camera-facing quads in one mesh on the
streak atlas, also floored at 1.6 px but with its alpha cut by the square root of the widening. They should become
one: fxdraw's (one draw call for every streak, the atlas's hot core and soft edge) with this job's rules added, and
shotsdraw.rs pushing its tracers and rocket flames into it (an `Effects::push_streak(head, dir, len, color, w)`
filled each frame) instead of keeping its entity pool; the end-on point size and the scale's `streak(speed)` length
go with it, so the war's third pass draws by the same function.

## Improvements

Done: the player's rounds flown, drawn and striking without the war; the reflex sight drawn (its shader ported)
and harmonised to the weapon in use; an elevation drum that makes the sight true at every range (the table); a
rocket selector; the Tomcat's rounds with the war; a range rig that proves a weapon without a player (`--range`).

Seen and not done:
- **An airspeed term in the rocket sight** (above): the biggest remaining miss on Real (300-1,300 m).
- **The drum on screen**: the setting shows only in the message line for 2 s; the XM60's drum has a scale the
  pilot can read: a small text on the sight's bracket (the decal is there) or a HUD line while in the cockpit.
- **Three actions for the bindings table** (binds.rs, the controls agent's): SIGHT RANGE - / + (proposed `,` `.`:
  free in the Huey; Right Ctrl + `,` `.` are her trim, so reticle.rs ignores them with a modifier) and ROCKET
  SELECTOR (proposed C: free in the Huey, the Tomcat's weapon select and the car's clutch elsewhere). Until then
  reticle.rs reads the keys itself, they are not rebindable and the HUD's key help does not list them.
- **Impacts at range**: fx.js's impact dust is sized for the source's 135 m; at 600 m a 7.62 mm strike is invisible.
  A real burst raises a dust plume a couple of metres high: the effects agent's sizes by distance.
- **Recoil and the airframe's answer**: hueygame.rs gives the door gun none; the M60D's recoil on its mount moves
  nothing a pilot feels, but the rockets' launch (a pod's 34 m/s exit) could nudge her pitch.

## What was not verified

Everything on screen except the default pair and the 600 m chase picture: the reticle shader (never drawn: its WGSL
compiles only at run time), the drum, the selector, the 3 px point, rockets' flame and smoke, the Hornet's and the
Tomcat's tracers, the Mk 82 in the program, impacts' sounds heard late, `--war` with real rounds. The range rows other
than the gun at 600 m are engine-free (the same code, flat ground); batches 1 and 2 hold the in-program runs.

## Recommendations before the default turns over

1. Run batches 1-3 and read them (above all: the reticle's shader in the cockpit, and the far tracer's visibility).
2. The rocket sight's airspeed term (sim agent), or the drum stated as "hover" until then.
3. The war draws the player's rounds with the belt and `scale::streak` (app-war3), and the two streak functions
   become one (above), so a tracer looks the same whoever flies it.
4. The impact effects sized for real ranges (effects agent).
5. The bindings table gains SIGHT RANGE -/+ and ROCKET SELECTOR (controls agent).
