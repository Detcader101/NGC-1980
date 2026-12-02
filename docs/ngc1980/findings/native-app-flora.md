# Findings: scanned rocks, stones and bushes round the camera (ngc/native-appflora, brief native-briefs/app-flora.md)

## Third pass: vegetation that never pops (ngc/native-appflora3, brief app-flora3.md)

### State (rewritten at every commit)
- Done and committed (head: this commit): the pop meter (`src/poppath.rs`, `tools/pic/pop.mjs`); the trees' and scans'
  hand-over without the dither; the clutter's reach over the terrain, cells fetched ahead (six a frame); grass cards
  on, flat in the depth prepass; one gust field; the clutter's bushes as card scrub; the far trees to 2..3 km and
  terrain.wgsl's FLORA CANOPY beyond; the far cards lit and brightened to the mid level. Evidence flora-17 .. 24.
- Seen: every path before and after (sections 3 .. 5); the final build's timing (A7-time). The final build's own
  path pictures were not re-taken: a5 .. a7 change the far cards' shading and the look-ahead's rate only.
- Not done: the rotor's wash (Improvements says how). Clippy (Windows) and fmt clean. Nothing half-edited.
- The runs' scripts and logs: scratchpad/appflora3 (queue.sh, q1.txt, q2.txt, times.mjs, levels.mjs).

### 1. A pop meter without a pilot

**The paths** (`src/poppath.rs`, `NGC_PATH=<names>` with `WSLENV=NGC_PATH`, `--shot <png> --free --frames N`): the
camera flies scripted paths one after the other, each held still for 240 frames at its start (the clutter and the
trees settle), then moved a fixed distance a frame (the path's speed as at 60 frames a second: the slow machine's
streaming case, and every run puts every picture at the same place), saving a picture every few frames into one raw
sequence (`<shot>.seq`, half size, 960 x 540, RGB; `<shot>.seq.txt` the index: place, step, frame) on a writer
thread; `<shot>.frames.txt` has every frame's time. `NGC_PATH_PICS=0` takes no pictures (for frame times). When the
last path is done the run's own report and screenshot follow, as for any `--shot`.

| Path | What | Length, speed | Picture every |
|---|---|---|---|
| `low60` | the helicopter's low pass, 60 m above the ground (eased like a pilot's terrain following), south-east across HOME ISLAND, 15 deg down | 892 m at 50 m/s | 3 frames (2.5 m) |
| `pad` | the approach to the pad from 800 m out over the woods, 100 m to 12 m, 45 m/s slowing to 3, looking at the pad | 760 m | 4 frames |
| `walk` | eye height (1.7 m) through the open grass by the pad, 8 m beside the grass camera's line (which runs into a pine) | 60 m at 3 m/s | 2 frames (10 cm) |
| `jet300` | a jet's pass at 300 m, south-east over the island, 18 deg down | 3,111 m at 250 m/s | 2 frames (8.3 m) |
| `grass`, `village`, `low`, `air320` | the bench's standing cameras (tools/bench/views.tsv), 600 frames each | still | (frame times) |
| `levels` | the 60 m camera with every card tree forced to its detail, mid and far level in turn (nature.rs `ForceLevel`) | still | one a level |

**The number** (`node native/tools/pic/pop.mjs <shot>.png.seq [--path p] [--out dir]`): each adjacent pair of
pictures differenced with the camera's own motion taken out. Each 16 x 16 block of the later picture is looked for in
the earlier one, coarse to fine (a quarter-size search of +-48 px, then +-2 px at half and at full size), and also
split in four, each quarter with its own shift (the edges where two depths part); what the best match leaves is the
block's residual: the mean over its pixels of the largest of |dR|, |dG|, |dB| (0..255). A pair's **pop** is its
largest block residual; per path the report gives the pairs' median, 95th percentile and largest pop, the pairs over
12 and over 24, and the worst events, which `--out` writes as one picture each (earlier | later | difference x 4)
with the whole later picture and the block marked. The outermost 32 px all round are left out (what enters the frame
at its edge is not pop). **What it cannot tell apart:** parallax that no shift explains (a house sliding over the
ground from 300 m, a near blade over far ground) counts as change too: the per-pair median is that floor, and every
event quoted below was looked at.

### 2. The cures

**Trees and bushes that change level unseen** (nature.wgsl, nature_prepass.wgsl: `lod_presence`, `card_grow`,
`lod_noise`). The engine fades a level in and out across its visibility range's bands with a 4 x 4 screen-door
pattern in 16 steps: a chequer in a still, a shimmer in motion (the pad's hover showed a crown at ~300 m changing
shape from picture to picture). Now the vertex stage reads the same range (the engine's `visibility_ranges` table,
the instance's index in its flags) as a continuous presence, 1 inside the level's range and 0..1 across a band,
measured from the view's LOD origin as the engine measures it (so the shadow cascades fade with the picture), and
hands it to the fragment stage in the dither's own slot. A card tree's turning cards grow and shrink about their
pivots, each card (by a hash of its pivot) on its own 40 % of the band: a crown thins and fills card by card.
Everything else (bark, the far cards, the scans' levels, the rocks') dissolves by an interleaved-gradient noise that
moves every frame, which the TAA resolves into a blend; the depth prepass and the shadow passes discard the same
pixels on the same frame (the picture is drawn greater-or-equal against the prepass's depth). No level is ever cut
in one frame, so a camera hovering at a band's edge sees a still mixture: the hysteresis the brief asks for is not
needed. The card trees' bands are wider now: 105..140 m and 280..350 m (the scrub's a third of those).

**The far field** (terrain.wgsl, the block `FLORA CANOPY`; nature.rs `FAR_TREES`). The zone's trees and scrub
stand where main.js puts them: tries spread evenly over the zone, each kept with a probability from a woodland field
(the trees: the JS's gradient noise, its permutation table packed into the shader, `fbm` of three octaves at 900 m
and one `noise` at 240 m; the scrub: a product of sines), on land of the right height and slope. The expected trees
a square metre is that probability times the tries a square metre, worked out offline from the real counts (9,600
trees, 6,000 scrub; 0.002629 and 0.002996 per m2 per unit probability; a throwaway tool in the scratch folder
against the crates; in 100 m cells the expectation follows the real trees with a correlation of 0.93, the scrub
0.80; the shader's transcription of the noise matches the Rust to 1e-6). The card trees' far level now ends at
2,000..3,000 m (the zone's trees were drawn to the horizon); from there the ground draws the woods itself: a
stipple on a 14 m lattice, each cell a crown with the woods' probability, at a place and size of its own, drawn as
the ellipse a crown hides on the ground as seen from the eye (stretched along the view by one over the sine of the
view's angle, set back by the crown's height) with the ellipse of its shadow; where a crown is under a pixel the
stipple gives way to its average (the crowns' cover as seen from the eye and the shadows' share). The scrub, whose
crowns cover under 1 % of the ground, is the average from 410..630 m, where its cards end. A first try with only
the average (and the hand-over at 1,400..2,200 m) kept the far woods' mean colour to 1..2 % (measured on the jet's
last picture, four regions) but lost their grain: the dots the far trees made were gone past 2.2 km.

**Grass and ground cover that grows in.** The JS's own rule already does most of it: each instance shrinks into
the ground over its own band (by its rank: the rare ones last farther), so a cell never arrives whole. What made
cells arrive and leave whole was the ring's reach: it was taken from the eye's height above the clutter's sample,
which is "nothing" over a road, a pad or a house, where the eye then counted as high above the sea: the ring
collapsed and its cells were let go, and came back whole over grass (clutter.rs `update`: now the terrain's height).
The near grass's 26 m ring is now taken in three dimensions as its shrink is (nothing is built from more than 26 m
up, where every tuft would be shrunk to nothing). The grass cards are on by default: their contact-shadow wedges
(the second pass's reason to keep them off) came from the depth prepass, which the contact shadows march; the tufts
are now laid flat at their roots in the prepass only (nature_prepass.wgsl `GRASS_DEPTH_H`) and the picture still
draws them standing. No `look.rs` switch was needed. The ground under the grass's end: the tufts already take the
splatted ground's mean colour at their root (look step 9), and in the walk the end of the ring is not seen as a line
(pictures below).

**Speed.** Cells are now also fetched round where the eye will be 40 frames on (its motion over the last frame), the
ones in reach now first, at most six of those ahead a frame; at most 1.2 ms of building a frame (and the report says how many were built, the most in a
frame and the longest frame's building). No material is written in flight (the second pass's cure stands); the
trees' hand-over has no CPU side at all.

**Wind.** One gust field over the island that the grass, the bushes and the crowns all read: patches of stronger
wind some 60 m across carried downwind at 7 m/s (0.35 in a lull to 1.65 in a gust, on the JS's sway; the leaves'
flutter 0.6..1.0 with it). The rotor's wash is not done (Improvements).

**The clutter's bushes** are the island's card scrub (trees.rs `scrub_clutter`: the scrub's material with the
clutter's shrink) at the scrub's own levels, instead of the first pass's needle scan that turned into the JS's crown
at 40 m.

### 3. Pop, before and after

Before = 72953052 (the merged second pass) with the meter (`before-s.exe`, `before2-s.exe` for the re-routed walk);
after = this branch's a4 build (everything but the far cards' round normal, which changes no level's timing). The
**spike** (a block's unexplained change above what the same content shows in the pairs either side) is the pop
number; the **pop** (the largest unexplained block residual of a pair) is given too, since steady parallax sets its
floor. Values 0..255 of colour, the mean over a 16 x 16 block at 960 x 540.

| Path (pairs) | Spike before: median / p95 / max; pairs over 8 / over 16 | Spike after | Pop before: median / p95 / max | Pop after |
|---|---|---|---|---|
| walk, eye height (600) | 5.4 / 14.5 / 33.9; 186 / 17 | **2.4 / 7.6 / 15.4; 24 / 0** | 13.8 / 22.9 / 44.2 | 11.6 / 22.2 / 38.6 |
| pad approach (463) | 1.7 / 6.8 / 15.0; 11 / 0 | **1.7 / 6.2 / 14.0; 6 / 0** | 7.6 / 11.5 / 18.4 | 7.5 / 11.2 / 17.9 |
| low pass at 60 m (357) | 1.5 / 8.4 / 12.8; 22 / 0 | 1.4 / 8.4 / 12.6; 23 / 0 | 6.9 / 12.7 / 16.1 | 7.0 / 12.7 / 16.1 |
| jet at 300 m (373) | 2.3 / 10.2 / 36.2; 40 / 3 | 2.2 / 10.5 / 37.7; 42 / 4 | 12.3 / 20.7 / 40.0 | 11.8 / 19.9 / 40.4 |

What each step bought (the a2 build: the hand-over, the reach, the grass cards, the gusts, a smooth canopy; a4 adds
the card bushes and the stipple): the walk's spikes over 8 went 186 -> 44 (a2) -> 24 (a4), its largest 33.9 -> 29.5
-> 15.4: the needle scan's own levels (12.6..15.4 m) were the walk's worst events before and after a2, gone with the
card bush. The pad's hover lost its worst vegetation event with a4: a clutter bush whose shadow changed from a large
round blob to a small one in one step (pad #792, before and a2 alike; the scan bush's far level, the JS's crown,
cast the blob); and the crown at ~300 m that changed shape from picture to picture in the hover (the dither; #770 at
16 in the first, integer-shift meter) no longer shows.

**What the worst events after are** (each looked at): the jet's are a village and a sea cliff sliding over the ground
from 300 m (#1651, #1653, #1757: parallax that no block shift explains); the low pass's are tree shadows sliding
against the ground as the shadow cascades re-fit to the moving camera (#231, the same before: the engine's cascades,
not a level change) and crowns passing over their own shadows; the pad's #507 is crowns sliding over each other at
~60 m; the walk's #1120 is a card bush a metre from the eye whose cards turn as the eye passes (the price of cards
that face the eye, close up). No event after is a level, a cell or a ring appearing. The low pass and the jet show
no change in the numbers because their worst events were never vegetation; the far field's change is seen in the
pictures (below).

### 4. Frame times

One run gives every camera (`NGC_PATH=grass,village,low,air320,low60,pad,walk,jet300 NGC_PATH_PICS=0`, `--priority
high`, the run lock, Jay Jay at the PC between runs): the bench's four standing cameras (600 frames each) and the four
paths, each after 240 frames held at its start (left out). Mean ms (and frames over 10 ms in brackets; none over
16.7 ms in any run). Before = B-time (72953052 + the meter; the old 120 m walk) and B2-time (the re-routed 60 m
walk); after = A2-time (the a4 build), A5-time (a5: + the far cards' round normal) and A7-time (the final build:
+ the far gain, at most six cells fetched ahead a frame).

| Camera | Before B / B2 | After A2 / A5 / A7 | Difference (means of the runs) |
|---|---|---|---|
| grass (standing) | 6.03 (1) / 6.26 (0) | 6.09 (0) / 6.10 (2) / 6.12 (1) | -0.04 |
| village (standing) | 6.42 (1) / 6.44 (1) | 6.45 (1) / 6.33 (1) / 6.28 (0) | -0.08 |
| low, 60 m (standing) | 6.55 (0) / 6.61 (0) | 6.49 (1) / 6.30 (0) / 6.36 (0) | -0.20 |
| air320 (standing) | 6.42 (0) / 6.49 (0) | 6.59 (2) / 6.38 (0) / 6.40 (0) | 0.00 |
| low60, 50 m/s (moving) | 7.05 (1) / 7.54 (8) | 6.35 (2) / 6.27 (3) / 6.36 (0)60 | -0.2060 |
| pad approach (moving) | 6.77 (0) / 7.28 (3) | 6.54 (1) / 6.47 (0) / 6.50 (2) | **-0.52** |
| walk (moving) | - / 6.91 (0) | 6.13 (0) / 6.10 (0) / 6.10 (0) | **-0.80** (B2 only) |
| jet300, 250 m/s (moving) | 6.10 (0) / 6.15 (1) | 6.27 (1) / 6.16 (0) / 6.15 (0) | +0.07 |

The standing cameras are within the noise of the runs (the bar: no more than 0.3 ms in all); the moving paths are
faster after (the far cards beyond 3 km are not drawn; the clutter no longer lets its ring go and builds it again over
roads). The frames over 10 ms: in the a4 and a5 runs, low60's three were its first three frames of motion (243 ..
245: the eye going from still to 50 m/s at once, and the look-ahead asking for ~30 cells 33 m ahead in one frame,
whose entities cost more to spawn than their building, which the 1.2 ms budget measures); a7 fetches at most six cells
ahead a frame. In the a7 run low60 has none over 10 ms (its first frames of motion 6..8 ms); the clutter's longest frame of building is 4.0 ms, on a path's first frame (the camera put down 1 to 3 km from the last path: every cell let go and the nearest 32 built; a vehicle switch would do the same). The others are single frames scattered over standing cameras and the jet's pass at 300 m,
where no clutter is built and the trees have no CPU work, in the before runs as much as the after: the machine
(other agents' builds), not the vegetation.

**What each step cost** (from the runs above; single runs are noisy to about 0.2 ms): the trees' hand-over: nothing
measurable at the standing cameras (a few ALU a vertex; the card trees' wider bands draw both levels over a wider
ring); the grass cards on: +0.06 at the grass camera; the canopy: at most the 0.1 .. 0.17 of air320 and the jet, where
the most ground lies beyond 410 m (the stipple only beyond 2 km); the look-ahead and the reach: faster in motion.
GPU memory: no new textures. Start-up: the first run of a new terrain shader showed the ground ~2.5 s late (the
driver's compile; Improvements).

### 5. Pictures (docs/ngc1980/evidence/native-app-flora/, flora-17 .. 24; half size from the path sequences)

| Picture | What it shows |
|---|---|
| flora-17 / 18 `walk30-before` / `-after` | the same step of the walk (30 m in): the JS's blades and the needle scan bushes; after, the grass cards (on by default) and the clutter's bushes as card scrub. The near ring's end is not seen as a line in either. |
| flora-19 / 20 `farwoods-before` / `-after` | the jet's last picture, the woods 1.5 .. 3 km out (2x crop): before, the far cards drawn to the horizon; after, the far cards to 2..3 km and the canopy's stipple beyond. Means of four regions within 1 %. (The smooth canopy of the a2 build lost the dots past 2.2 km: not kept.) |
| flora-21 / 22 `village-grass-before` / `-after` | from the village camera, 13.5 m up (3x crop): the blades' contact-shadow lines before; the grass cards after, with no contact-shadow wedge (the reason they were off). |
| flora-23 / 24 `levels-mid-forced` / `levels-far-forced` | the `levels` camera, every tree forced to the mid level, then to the far level (3x crop, after the far gain): the far crowns fuller and a little darker in their lower halves (rows 300 .. 400: green 76.6 against 78.3; before the gain 75.0). |

### Native departures (vegetation, this pass)

| The JS | The native build | Why | The JS's back |
|---|---|---|---|
| A tree's levels hand over by refilling instance sets with a screen-door mask (the program until now: the engine's 4 x 4 dither in 16 steps) | a continuous presence read from the same visibility ranges; a card tree's turning cards grow and shrink about their pivots, each on its own 40 % of the band; everything else (bark, far cards, the scans' levels) dissolves by a noise that moves every frame, resolved by the TAA; the depth and shadow passes draw the same pixels | the dither was a chequer in a still and a shimmer in motion | none in the program (the JS's trees, `NGC_TREES=0`, hand over the same way now) |
| Card trees' bands (the program's own) 115..135 / 300..340 m | 105..140 / 280..350 m | a hand-over that is not seen can take a wider band | constants in nature.rs `card_ranges` |
| The zone's trees drawn to the horizon (its far set) | the card trees' far level ends at 2,000..3,000 m; beyond, terrain.wgsl's canopy term: the woods' density from the JS's own placement rule, drawn as a stipple of crowns (each the ellipse it hides on the ground from the eye) with their shadows, and as their average where a crown is under a pixel | the woods do not end at a radius, and the far cards beyond 3 km are not drawn | `NGC_TREES=0` (the JS's trees, to the horizon; the canopy term is still on beyond 2 km) |
| The clutter's ring measured from the eye's height above its clutter sample (none over a road, a pad, a house: then above the sea) | above the terrain | the ring shrank and its cells were let go over every road and came back whole | none (a one-line change in clutter.rs `update`) |
| Cells built round the eye, a fixed number a frame | also round where the eye will be 40 frames on (at most six of those a frame); at most 1.2 ms of building a frame | no cell built on the frame it comes into reach; no long frame at speed | `LEAD_FRAMES` 0, `BUILD_MS` large |
| The near grass (a native addition, look step 12) within 26 m on the ground | within 26 m in three dimensions (none from more than 26 m up) | nothing near is built that its shrink would hide | constant in clutter.rs |
| The clutter's bushes: the JS's crown (the program: a needle-bush scan, the JS's crown from 40 m) | the island's card scrub at its own three levels, shrinking with the clutter | the switch at 40 m was a change of look | `NGC_TREES=0` (the scan, then the crown) |
| Grass tufts: ten flat blades (the program: grass cards only with `NGC_GRASS=1`) | grass cards by default, laid flat in the depth prepass | the cards' contact-shadow wedges came from the prepass's depth; the picture still draws them standing | `NGC_GRASS=0` |
| Each tree sways on its own phase | the same sway scaled by one gust field over the island (patches 60 m across carried downwind at 7 m/s; 0.35 to 1.65) that the grass, the bushes and the crowns all read | a gust is seen to cross a field into the trees | none (`gust` returning 1 in both nature shaders) |

### Shared files changed (one place each)
- `main.rs`: `mod poppath;` and `.add_plugins(poppath::PathPlugin)` (the plugin does nothing unless `NGC_PATH` is set).
- `terrain.wgsl`: the block `FLORA CANOPY` above `fragment` (functions only) and the three marked lines after
  `ground_splat` in `fragment` that call it.
- `native/tools/pic/pop.mjs`: new, beside diff.mjs.

### Improvements

**Improved this pass:** a way to see pop without a pilot (paths, stills, forced levels; a number per pair and a
spike measure that leaves steady parallax out); the trees' and every scan's levels hand over without the chequer or
the shimmer, in the picture and in the shadows alike; the clutter's ring no longer collapses over roads and pads;
cells are fetched ahead of the eye; the grass cards are on, without their contact-shadow wedges; the clutter's bushes
are the card scrub (no switch to the JS's crown at 40 m); the far woods are the ground's own stipple of crowns and
shadows beyond 3 km, the zone's far cards no longer drawn there; the far cards lit like the mid level; one gust field.

**Seen and not done** (a sentence each on what it would take):
- **The rotor's wash.** The Huey's place and collective must reach the nature shaders without writing a material
  (a written material re-prepares every entity that wears it: the second pass's 3.7 ms). The clean way is a
  `ShaderStorageBuffer` handle in `NatureSurface` (bindless: one more entry in its index table) whose contents a
  system rewrites each frame: the buffer asset changes, the material does not. Then the vertex stage bends grass,
  bushes and crowns away from the hub within ~30 m by the thrust, the gust field's sway added on top.
- **The terrain shader's first compile.** The first run of a new terrain shader showed the ground black for ~2.5 s
  at start (330 frames) while the driver compiled it (Vulkan; later runs hit the driver's cache). The canopy block
  makes it longer: a player sees it once after an update. Precompiling the pipelines behind the loading screen
  (or a cheaper canopy: the permutation table as a texture, which needs a binding in look.rs's terrain material)
  would hide it.
- **The levels' brightness and coverage**: the mid level is about 2 % brighter than the detail level where they hand
  over, and the far level is fuller than the mid (its tile has none of the mid's gaps); a factor on the mid level's
  cards and a thinner far tile (the far tiles rendered from the mid level, not the detail) in trees.mjs would match them.
- **Card bushes close up**: a card scrub a metre from the eye turns its cards as the eye passes (the walk's worst
  spike after, 15): a near level of fixed, crossed cards for the first few metres would not turn.
- **The village and garden trees** (`zone-v<i>`) end at 410..630 m like the scrub and have no canopy term (their
  places are not a field the shader can evaluate): a few dozen trees vanish at 630 m. A small list of them in a
  storage buffer, drawn as the stipple's crowns, would carry them.
- **Clouds' shadows**: the low pass showed a whole hillside going from dark to lit between two pictures (low60 #31,
  after only): the clouds' shadow on the ground, or the terrain's first compile (it falls in the first 330 frames):
  the clouds agent's domain if it repeats.
- **The meter** counts parallax at buildings from 300 m (the jet's worst pairs are a village sliding over the ground)
  and the near blades' parallax at a walk: a depth buffer saved with each picture would let it take the camera's own
  motion out exactly (reprojection) instead of by block matching.

## Second pass: the in-flight cost cured, trees of photographed cards (ngc/native-appflora2, brief app-flora2.md)

### State (rewritten at every commit)
- Done and committed (head: this commit): the in-flight cure (04bcffa1); the oaks, pines and scrub of photographed
  cards with their own three levels (5f6e86ad .. f43d3574); grass cards, opt-in (`NGC_GRASS=1`); evidence flora-9 ..
  16; the orchestrator's run lock (93ade2a0, cherry-picked) and `--priority high` (903e67ed, merged). Clippy
  (Windows) and fmt clean on the merged tree; the merged build seen (H-grass-on).
- Frame times: the in-flight pairs and the grass camera re-taken with the lock and `--priority high`
  (section 6); the standing pairs at 60 m and 320 m and the grass camera's `NGC_TREES=0` side have only
  pre-lock numbers (Jay Jay at the PC; the queue was stopped to report).
- Next pass: section 7 ("Improvements"), first the standing pairs under the lock with `--priority high`
  (scratchpad/appflora2/q5.txt, lines 6 .. 10).
- Nothing half-edited.

### 1. The cost in flight, cured

The engine already has the value every view of a frame can read: `view.lod_view_world_position`, the view's LOD
origin. For a camera's own views (the picture, its depth prepass) it is the camera's place; for a directional
light's shadow cascades bevy_render 0.19.1 (`view/mod.rs`, `prepare_view_uniforms`) sets it to the place of the
camera the cascades are drawn for, so that LOD dithering casts the shadows of what is seen. The clutter's shrink is
now measured from it in both vertex stages, for every clutter material; nothing writes a material in flight, and
`flora::eye` with its 6 m step is gone. The picture and the shadows now shrink with the same frame's place (the
material was a frame and up to 6 m late).

**Measured before the run lock (93ade2a0) and without `--priority high`: indicative only** (another agent's window
may have been on screen in any of these; the re-taken numbers are in section 6) (the lift-off `--autofly --chase 17,35,11 --frames 1300`, which climbs to 50 m at 2,300 ft/min; the drive
`--drive --autodrive --frames 1300`, the M151 off through the clutter; the same executable with `NGC_FLORA=0` as the
reference; every pair back to back; the machine shared with other agents' builds and pictures all afternoon, so
single runs are noisy):

| Run (frame ms: mean / p99 / max) | before (6534cbba, `EYE_STEP`) scans | before, `NGC_FLORA=0` | cured (04bcffa1) scans | cured, `NGC_FLORA=0` |
|---|---|---|---|---|
| lift-off, first pair | 6.30 / 8.35 / 12.0 | 8.18 / 35.2 / 40.7 | 7.28 / 9.13 / 20.9 | 6.47 / 24.2 / 36.3 |
| lift-off, second pair | 9.52 / 17.2 / 17.5 | 7.49 / 12.4 / 16.5 | **6.58 / 8.22 / 9.62** | **6.26 / 8.12 / 8.99** |
| drive | 7.12 / 9.83 / 12.0 | 8.14 / 11.0 / 12.6 | 7.05 / 8.29 / 14.2 | 6.78 / 8.23 / 20.9 |

The quietest pair (the cured lift-off, second) has the scans' tail within 0.1 ms (p99) and 0.6 ms (max) of
`NGC_FLORA=0`; the drive's p99 is the same to 0.06 ms. The first pairs' tails of 24 to 35 ms with `NGC_FLORA=0`
(both builds) are other programs on the machine, not this one: the JS meshes write nothing either. What the cure
proves by construction: no clutter material is written after start (the system that wrote them is gone), so there
is nothing left that could make a longer frame at speed.

### 2. Trees of photographed cards (`src/trees.rs`, `native/tools/models/trees.mjs`)

**The route** the first pass named, built: our own trunk and limbs, and a crown of cards that carry pictures of real
foliage rendered from CC0 scans.
- **The atlas** (trees.mjs, with `raster.mjs`, our own software rasteriser, and `chrome.mjs`, headless Chrome as
  the image codec): per species twelve clusters of a scan's leaves and twigs (the densest places on the outside of
  its crown, a sphere of R metres; only whole leaves and twigs) rendered orthographically, 3 x 3 samples a texel,
  into 256-texel tiles of colour, cut-out and normals (each leaf's normal in the tile's frame, turned to the
  viewer); the colour to a mean luminance of 0.5 with the scan's hue (the program sets the level); the scan's own
  tileable bark as a tile; three tiles of the whole tree (two sides, above) rendered from the detail level, for the
  far level. One 2048 x 1024 RGBA texture per species: the colour and cut-out on the left, the normals' x, y on the
  right. Its mips keep each tile's coverage (trees.rs: each mip's alpha scaled per tile until as many texels pass the
  half-way cut as at full size), so the crowns do not thin to nothing with distance and the shader needs no held-up
  mask for them.
  - oak: island_tree_02 (29,781 leaves; R 0.6 m; its tileable branch bark); maritime pine: pine_sapling_small
    (needle sprigs, R 0.4 m, each cluster laid from three sides round the upright: the sapling covers a tenth of a
    tile from one side); bark: island_tree_02's in a red-brown; scrub: searsia_lucida (R 0.32 m), a grey bark.
- **The tree** (trees.mjs `broadTree`, `pineTree`, `scrubTree`, in the JS's unit size: natureplace still scales,
  turns, tilts and tints each one; the JS decides where every tree stands and of which kind): the oak a trunk forking
  at 1.6 m into six rising, spreading limbs with two branches each, foliage at every branch end and over the top,
  the crown a little broader and lower than the JS's (2.35 / 1.75 / 2.25 about 3.25 m: the JS's own proportions
  on a long bare trunk read as a lollipop in the first offline render); the pine a tall, slightly leaning trunk with
  five limbs to an umbrella crown (2.2 / 1.05 / 2.1 about 4.65 m); the scrub three short stems under a dome of 19
  cards (the JS's crown). Cards: 59 (oak), 76 (pine), 19 (scrub) at the detail level.
- **Cards that turn to the eye** (`nature.wgsl` `card_corner`, the same in `nature_prepass.wgsl`): a crown card's
  corners are stored at rest round its pivot (colour.a 2, the offset in colour.g / .b); the vertex stage puts them in
  the plane facing the eye, upright as the view is, so no crown card is ever seen edge-on. In a sun's shadow cascade
  (orthographic) they face the sun, so the shadow has the crown's full shape. Each card is lit by its own leaves'
  normals (the atlas's right half, in the eye's frame) half-mixed with the crown's round normal; the JS's leaf light
  (light through the leaves, the wrap, the mottling) applies as to its cards.
- **Levels** (engine `VisibilityRange`, nature.rs `card_ranges`): the detail level to 115..135 m; a mid level of
  22 larger cards (the detail's merged by k-means) and the main limbs to 300..340 m; the far level beyond: one
  upright card of the whole tree (tile 12, or 13 for half the trees by the seed) turning about the upright to the eye
  and one flat card from above (tile 14), traded by the eye's elevation (`far_card_fade`, `cut_threshold`: a far
  card thins out as it turns away, so none is a blade). The scrub's distances are a third of these. Three
  entities a tree, as before. The first far level (three fixed crossed cards) read as folded paper from 320 m:
  replaced.
- **Bark**: a limb's UVs are metres round and along it; the fragment stage wraps them in the bark tile with
  explicit derivatives (`bark_at`), in the bark's own colour (`p1.rgb` of a card tree's material, whose `p1.w` is
  3), under the instance's tint.
- **Colour**: the leaves' factor (trees.rs `SPECIES`) aims the albedo a little darker and less saturated than the
  JS's crowns (oak about 0.075 / 0.13 / 0.035), which stood brighter than the grass under them.
- **Departures from the JS** (look work, by Jay Jay's leave): the island's oaks, pines and scrub are these trees,
  not the JS's meshes (`NGC_TREES=0` draws the JS's in the same build); the oak's and the pine's crowns are broader;
  the far level is a card of the whole tree, not the JS's clump crown; the LOD distances are the program's own.
  The JS's fir is not built (none grows in the zone): it keeps the JS's mesh. The villages' trees (sources
  `zone-v<i>`) are the same trees, drawn to the JS's mid distance (410..630 m).
- Triangles a tree: oak 438 / 136 / 4, pine 456 / 144 / 4, scrub 74 / 32 / 4 (the JS's: oak 118 / 40 / 40, pine
  118 / 44 / 48, scrub 50 / 20 / 16).

### 3. Bushes with mass

The island's 6,000 scrub are the card bush above (searsia_lucida's leaves: a dense, green, leathery maquis), its
far level cards instead of the JS's crown, so the switch at 40 m of the first pass is gone. The clutter's own bushes
(kind 1, round the camera) are still the first pass's rooibos scans.

### 4. Grass (opt-in: `NGC_GRASS=1`)

trees.mjs `grassSpecies`: six of grass_medium_01's tufts rendered from two sides (12 tiles, a fifth of the scan's
hue kept: the ground's grass colour tints them as it tints the JS's tufts), four tufts of three crossed cards each,
in the JS tuft's unit size; clutter.rs draws its tufts and the near grass with them (the ground's colour, the shrink,
unchanged). From a man's height it reads as a rough meadow, better than the JS's blades (pictures z2-grass,
z2-scrub5). From the village camera, 13 m up, each card tuft's contact shadow is a dark wedge on the ground where a
blade's was a thin line: worse there. So it is off unless `NGC_GRASS=1` (trees.rs `grass_enabled`), as the brief
asks. The cure would be a tuft that throws a thinner contact shadow, or the contact shadows off for grass (look.rs:
not this agent's file).


### 5. Pictures, per camera (after = f43d3574 unless named; before = 6534cbba, kept as before.exe)

Evidence (docs/ngc1980/evidence/native-app-flora/): flora-9 / 10 the oak and pine at 15 m, flora-11 / 12 from 60 m,
flora-13 / 14 the island from 320 m, flora-15 / 16 the scrub at 5 m. The rest in the shots folder of the flora
build (`x-b-*`, `zb-*` before; `z2-*` .. `z6-*` after; scratchpad/appflora2/q1 .. q4 list them).

| Camera | Better? |
|---|---|
| Oak and pine at 15 m (`-1546.5,11.6,1473.2 -> -1560.1,13.5,1467.4`; `-1541.5,11,1470 -> -1554.6,15,1463.4`) | **Yes.** The oak is a spreading broadleaf of real leaves and twigs on a forked, barked trunk (the JS's: a stick and a ball of bright leaf cards); the pine a red-barked stone pine with a dense umbrella of needles (the JS's: a pole under a flat star of cards). No card is seen edge-on. Not at the bar: the pine's needle cards read as small leaves rather than needles at 15 m; the bark is a photograph without its own relief (no normal map). |
| Open grass (`-1543,11.2,1478 -> -1556,10.5,1464`) | **Yes for the trees** (z6-grass). The grass is the JS's (the cards are opt-in). |
| From the helicopter at 60 m (`-1700,60,1850 -> -1350,5,1500`) | **Yes.** Trees of their kinds with trunks, limbs and broken crowns, darker and less saturated, instead of bright lollipops. The first try put the detail / mid switch at 60 .. 90 m, where it showed as a dither chequer on the near crowns: moved to 115 .. 135 m, gone from this view. |
| The island from 320 m (`-1900,320,2000 -> -1350,0,1350`) | **Yes, with one doubt.** Irregular dark crowns with shadows, no cards seen (the first far level of three fixed cards read as folded paper: replaced by a turning upright card and a flat one). They are darker than the JS's bright blobs and stand out less from the grass: a matter for the eye (the factor is `SPECIES` in trees.rs). Shimmer cannot be judged from a still; the mips keep coverage and the cut is a one-pixel edge, as for the JS's crowns. |
| Scrub at 5 m (`-1545,11.6,1430.5 -> -1545,10.6,1425`) | **Yes.** A dense leathery green maquis bush with mass, where the first pass's was a sparse needle bush; and no switch to the JS's crown at 40 m (its own far cards). |
| Village edge, motor pool | **Yes for the trees and scrub in them**; the clutter (rocks, stones, clutter bushes) is the first pass's. |
| A slow approach (the oak group at 114, 130, 150 m: `z2-a110`, `-a125`, `-a145`) | **Mostly.** The detail and mid levels have the same trunk, limbs and crown outline; a tree inside the 115 .. 135 m band shows the engine's dither in a still (it cross-fades in motion, as every level in this program does). |
| Grass cards (`NGC_GRASS=1`: z2-grass, z2-scrub5, z5-village) | **Better at a man's height, worse from 13 m up** (a dark contact-shadow wedge per tuft): kept off, section 4. |

### 6. Frame times

**With the run lock and `--priority high`** (merged build abde3d37 = f43d3574 + 903e67ed, kept as t7.exe; one
executable, pairs back to back; "on" = everything of this branch, the grass cards off as shipped; the JS reference
= `NGC_FLORA=0 NGC_TREES=0`: the JS's clutter meshes and trees; mean / p99 / max ms over the report's frames; the
frame-tail column counts frames over 10 / 16.7 / 25 ms in the 600-frame windows after the first):

| Camera | This branch | JS reference | Difference | Frames over 10 / 16.7 / 25 ms (this / JS) |
|---|---|---|---|---|
| Lift-off (`--autofly --chase 17,35,11`, 1300 frames) | 6.22 / 7.32 / 7.80 | 6.12 / 7.20 / 8.35 | +0.10 mean, +0.12 p99, -0.55 max | 0 / 0 / 0 both; longest 7.6 / 7.5 |
| Drive (`--drive --autodrive`, 1300 frames) | 6.76 / 8.23 / 13.4 | 6.94 / 8.90 / 13.0 | -0.18 mean, -0.67 p99 | 0 / 0 / 0 both; longest 9.3 / 10.0 |
| Open grass (600 frames) | 5.92 / 7.01 / 11.4 | not taken (queue stopped) | | |

The tail in flight is the JS reference's: the cure leaves nothing that writes a material, and the trees cost
nothing measurable.

**Before the lock and without the priority (indicative only)**, the same executable each pair (t5 = f43d3574
without the whole-leaf tiles; "on" with the grass cards; "off" = `NGC_TREES=0 NGC_GRASS=0`, the scans on):

| Camera | on | off |
|---|---|---|
| Open grass | 6.03 / 6.96 / 12.2; again 6.04 / 7.71 / 8.15 | 7.34 / 9.79 / 10.6; again 6.09 / 7.11 / 11.6 |
| 60 m | 6.55 / 8.81 / 10.4 | 6.89 / 7.82 / 12.5 |
| 320 m | 6.49 / 7.75 / 15.3 | 6.91 / 8.43 / 9.50 |

Nowhere slower than the JS's trees in the mean; the trees are 438 / 136 / 4 triangles at their three levels against
the JS's 118 / 40 / 40, but the far level (most of the 9,679 from any height) is four triangles. GPU memory: three
2048 x 1024 RGBA atlases with mips (about 11 MB each). Start-up: the atlases decoded and mipped in 84 ms on threads.

### Native departures (vegetation, this pass)

| The JS | The native build | Why | The JS's back |
|---|---|---|---|
| Clutter shrink measured from each view's eye; its bushes and rocks cast no shadow in the program until the first pass | measured from the view's LOD origin (the camera's place in the shadow cascades too) | shadows that match the shrinking clutter with no material written in flight | `NGC_FLORA=0` (the JS's clutter meshes) |
| Oaks, pines: a few flat-shaded limbs and a round crown of drawn leaf cards; 3 levels by refilled instance sets | our own skeleton, a crown of photographed foliage cards turning to the eye, a far level of whole-tree cards; levels at 115..135 / 300..340 m | the target look (MW2019): the JS's read as lollipops from the air | `NGC_TREES=0` |
| Scrub: the JS's crown (the first pass: a needle-bush scan, then the JS's crown from 40 m) | a dense card bush of a broadleaf maquis scan, its own far cards | mass, and no switch at 40 m | `NGC_TREES=0` |
| Crown colours bright, saturated green | darker, less saturated (the leaf factors in trees.rs) | the foliage stood brighter than the grass under it | `NGC_TREES=0` |
| Grass tufts: ten flat blades | the same (cards of a grass scan only with `NGC_GRASS=1`) | the cards are worse from 13 m up (section 4) | default |

### 7. Improvements

**Improved this pass:** the in-flight stutter's cause removed; trees that read as an oak and a stone pine at 15 m,
60 m and 320 m; scrub with mass and no visible switch; grass cards ready behind a switch.

**Seen and not done** (a sentence each on what it would take):
- **The grass cards' contact shadows** (the reason they are off): either a tuft whose cards lean outward so the
  screen-space contact shadow is thin, or a per-material opt-out of contact shadows in look.rs (not this agent's
  file); then `NGC_GRASS=1` becomes the default.
- **Wind that reaches the grass and the crowns together**: one wind field (direction, gusts travelling across the
  island) in a uniform every nature material reads, replacing the per-tree phase of `nat_wind`; the tufts already
  take the same offset by height.
- **Trees that react to the rotor's wash**: the Huey's position and collective into the same uniform; within
  ~30 m the vertex stage bends crowns and grass away from it (the cards' pivots make a crown bend as one).
- **A felled tree on screen**: the war's felling decides it; the program would swap the tree's three entities for a
  fallen pose (the same meshes, the transform turned about the root) and keep the shadow.
- **Colour by season or island**: the leaf factors per species are one constant each; a per-island tint table
  (the JS's `natureplace` colour already varies per tree) and a season factor in the material would do it.
- **The pine's needles read as small leaves at 15 m**: a needle-dense scan (fir_sapling, or pine_tree_01 at its
  lightest) rendered from longer sprigs; or the needle tiles drawn with a narrower cut-out.
- **Bark without relief**: the bark tile's normal map in the atlas's right half (now flat), used for code-0
  fragments.
- **The clutter's bushes** (round the camera) are still the first pass's needle scans: give them the scrub's card
  bush.
- **The LOD dither in a still**: the engine's dithered cross-fade shows as a chequer on a tree inside a band; a
  per-card fade (cards shrinking out over the band) would hide it.

## First pass (ngc/native-appflora, brief app-flora.md)

### State at the end of the first pass
- Done and committed (head below): the model pipeline (`native/tools/models/`), 7 Poly Haven sets in
  `assets/flora/` (7.2 MB), `src/flora.rs`, clutter.rs (kinds 1-3 scanned; rocks and bushes cast shadows), nature.rs
  (the scrub's detail level is the scanned bush, then from 40 m the JS's crown in the scan's colour), nature.wgsl /
  nature_prepass.wgsl, main.rs (`mod flora`, `flora::eye`), CREDITS.md rows, 8 evidence PNGs (23 MB).
- Seen in pictures: every camera of the brief, before and after (below). Clippy (Windows target) and fmt clean.
  Frame time A/B done (+0.26 / +0.34 / -0.05 ms at grass / pool / low).
- Not done: the stretch tree (verdict below: not with jacaranda_tree, not tonight).
- Next: whoever picks this up: a denser, greener bush scan (the list has none: see Assets), and impostor cards for
  the far bushes instead of the JS's crown; then a tree (see the verdict).
- Nothing half-edited. `NGC_FLORA=0` draws the JS's meshes in the same build (the A/B switch).

## What was done

**A model pipeline** beside the texture one (`native/tools/models/`, SOURCES.md there):
- `fetch.mjs <id>`: the asset's row of Poly Haven's public list, its file listing, the 1k glTF with its `.bin` and
  1k JPEG maps, and a plant's alpha map (the glTF's diffuse is a JPEG: the alpha is a separate PNG). User-Agent
  `texture-tools/1.0`; downloads only from dl.polyhaven.org, into the gitignored `src/`.
- `gltf.mjs`: our own reader of those glTFs (the JSON, the `.bin`, node transforms); `node gltf.mjs <id>` prints
  what an asset holds. Nothing that came with a download is run.
- `pack.mjs`: per shape (a node, or several stones of a set) the primitives merged, scaled to the clutter mesh it
  stands in for and sunk so its cut-off underside does not show; levels of detail (rocks and stones: meshoptimizer
  0.22's simplifier, MIT, npm, in the gitignored `node_modules/`, at 4000 / 900 / 200 and 800 / 160 / 40 triangles;
  bushes: all leaf cards, then 40 % of them each enlarged by 1 / sqrt(0.4), the bark simplified); textures in headless
  Chrome as the materials' pack does: the colour divided by its own mean (rocks: a factor around 1 with a third of
  its chroma; bushes: the luminance only), the normal map and occlusion / roughness as grey planes, the leaves'
  cut-out as a grey plane; WebP q 0.9. `.mesh`: positions, normals, UVs, a leaf flag and u32 indices per level
  (format in pack.mjs's header). `pack-report.json`: triangles per level, the simplifier's error, scales, sizes.

**In the program** (`src/flora.rs`): the sets are compiled in (include_bytes, as matlib's), decoded at start on a
thread each (150 ms), given mip chains, and made into one bindless `NatureMaterial` per set (no new material type:
`nature.wgsl` draws them): rocks and stones the standard material's colour, normal (tangents by mikktspace, the
slopes steepened 1.7x: at 1x a rock at 2 m read smooth), occlusion and roughness maps, opaque and single-sided; a
bush the scan's own texture as the leaf atlas, cut out and lit by nature.wgsl's own card rules (both faces, the
light through the leaves, the wind by height above the root, the flutter on the leaf flag). A level of detail is an
entity with the engine's `VisibilityRange` (rocks 22 / 55 m, stones 7 / 22 m, bushes 14 / 40 m; the cross-fade is
the engine's dither). Which shape an instance gets is a hash of its seed. `ngc_models_world` is unchanged: gen_cell
still decides where, how big, how tilted and what tint; the instance colour (the island's rock times a random
factor) and the rock gain 1.1 are applied as before, the scan adding only its own light and dark.

**The bushes' far level is the JS's crown** (`clutter_geos()[1]`, the leaf atlas) in the scan's colour
(`FAR_SCRUB`), from 40 m: a scanned bush's needles, thinned and enlarged, alias away to nothing at 60 m and more
(the low camera lost every bush within 90 m below it in the first try). For the island's 6,000 scrub this replaces
the JS's detail level: scan, scan, crown to 200..320 m, the JS's mid level beyond, as before.

**Shader changes** (nature.wgsl, nature_prepass.wgsl, the same in both passes): the leaf atlas's size comes from the
texture (`textureDimensions`) instead of the constant 768 x 256, so a scan's 1024 x 1024 cut-out is held up in the
small mips by the same rule; the vertex stage writes the world tangent (normal maps); `clutter_eye`: a clutter
material whose `p1.w` is 2 measures its shrink from `p1.xyz`, the camera's place, which `flora::eye` writes each
frame (only when it moved), so the rocks and bushes now cast shadows that shrink with them. (The first flag, w > 0.5,
caught the clutter's other materials, which carry the grass colour in p1 with w = 1: with `NGC_FLORA=0` the JS's
rocks and bushes shrank about the world's origin to nothing. Found in the A/B pictures, fixed, the A/B redone.)

**Departures from the JS** (look work, by Jay Jay's leave): the clutter's bushes, rocks and stones and the scrub's
detail level are scans, not the JS's meshes; the clutter's rocks and bushes cast shadows (the JS's do; the program's
did not); the far bushes are the JS's crown darkened towards the scan (`FAR_SCRUB` 0.58 / 0.64 / 0.56).

## Assets

| Set | Kind | Shapes | Triangles per level (first shape) | Committed |
|---|---|---|---|---|
| namaqualand_boulder_03 | rock | 1 | 4000 / 900 / 200 (from 64,826) | mesh 154 KB, maps 951 KB |
| namaqualand_boulder_04 | rock | 1 | 4000 / 900 / 200 (from 59,066) | 152 KB, 1018 KB |
| namaqualand_boulder_05 | rock | 1 | 4000 / 900 / 200 (from 89,618) | 160 KB, 1153 KB |
| rock_07 | rock | 1 | 4000 / 899 / 199 (from 14,844; a 32 cm rock used as a boulder) | 159 KB, 707 KB |
| namaqualand_stones_01 | stone | 3 (b, c, e) | 800 / 160 / 40 | 100 KB, 307 KB (512 px) |
| rock_09 | stone | 1 | 800 / 160 / 40 | 35 KB, 229 KB (512 px) |
| wild_rooibos_bush | bush | 4 (a .. d) | a 13,151 / 5,510; d 2,684 / 1,121; then the JS crown (50) | 1.9 MB, 245 KB |

All 7.2 MB; with the evidence 30 MB committed. Credits: `docs/ngc1980/CREDITS.md` (a row per set and one for
meshoptimizer, a tool only).

Tried and dropped: **boulder_01** (nearly every vertex is split at a UV seam: 67,042 vertices on 33,063 places, so
meshoptimizer stops at 56,000 triangles whatever the target); **rock_moss_set_01** (six rocks on one 1k texture);
the list's other plants, by their previews and sizes: shrub_02 (willow saplings 1.2 - 1.7 m, a few leaves),
shrub_03 / _04, nettle_plant, weed_plant_02 (sprigs of 10 - 30 cm), fern_02 (fern clumps): none is a 1 to 2 m bush.
wild_rooibos_bush is the only dense bush on the list; it is a dry karoo bush of needles, tinted green here
(`BUSH_COLOUR`), so the island's maquis is now a needle-leaved scrub rather than a broadleaf one.

## Pictures (docs/ngc1980/evidence/native-app-flora/, before = the unchanged build 65bd22eb or `NGC_FLORA=0`)

| Camera | Before | After | Better? |
|---|---|---|---|
| Motor pool with the bush (`-1422,11.2,1490 -> -1430,10.3,1497`) | flora-1 | flora-2 | **Yes.** The lump and its cards are a bush of real twigs and needles, shadowed; the far bushes behind are scans and stones are weathered lumps, not white pyramids. |
| Village edge (`-1405,13.5,1512 -> -1375,12.5,1492`) | flora-3 | flora-4 | **Yes for the rocks** (pale facetted pyramids -> weathered boulders with cast shadows, sitting in the grass); **the bushes are smaller and sparser** than the JS's round crowns: a scan of a sparse needle bush has less mass than the JS's leaf-card ball. |
| A stone at 1.2 m (`-1404.6,10.6,1511.6 -> -1405.57,9.99,1510.86`) | flora-5 | flora-6 | **Yes.** Two pyramids -> a broken, weathered rock with its own shading and shadow, and a stone flake. At 1.5 m the rock_07 texture is a little soft (a 32 cm scan used at 1.9 m). |
| A bush at 5 m (`-1404.67,11.4,1508.8 -> -1404.67,10.7,1503.65`) | flora-7 | flora-8 | **Yes.** No lump, no cards edge-on: twigs, needles, light through them. A little yellow in full sun. |
| Open grass (`-1543,11.2,1478 -> -1556,10.5,1464`) | b-grass | f-grass | **Mixed.** The stones are better; the near bushes read as bushes; but the field has less bush mass than the JS's (the near scans are thinner than its crowns) and at 40 m a bush turns into the JS's crown, a little rounder and brighter than the scan it replaces. |
| Low over the island (`-1700,60,1850 -> -1350,5,1500`) | b-low | f-low | **The same.** From 60 m up the clutter is out of reach and the bushes are the JS's crowns, darker. |

## Frame times

Same build (8e93bbbe), `NGC_FLORA=0` (the JS's meshes) against the scans, alternated, three runs each, median frame
ms of 300 frames (the `.png.txt` report). The machine was shared with three other agents' builds and pictures all
night: single runs ranged from 5.5 to 14.6 ms at one camera, so only the alternated pairs count.

| Camera | JS meshes (3 runs) | Scans (3 runs) | Difference |
|---|---|---|---|
| Open grass | 6.16, 5.80, 5.79 (mean 5.92) | 6.20, 6.36, 5.97 (6.18) | **+0.26 ms** |
| Motor pool | 5.90, 5.95, 5.82 (5.89) | 6.34, 6.22, 6.13 (6.23) | **+0.34 ms** |
| Low over the island | 6.91, 6.89, 6.82 (6.87) | 6.80, 6.87, 6.78 (6.82) | -0.05 ms (none: the clutter is out of reach) |

Within the brief's half millisecond. What it buys: about 1,300 stones, 150 rocks and 240 clutter bushes in reach
(each three entities now, one per level), the rocks and bushes in the shadow passes, the near scrub as scans.
Earlier single runs (a1-pool 5.39, a4-village 6.64 against b-village 6.56) agree. Not measured: the start-up cost
beyond the 150 ms decode, and GPU memory (four rock sets of three 1k RGBA8 maps, two stone sets at 512, one bush map, with mips: about 80 MB; the maps could be one or two channels fewer, or BC-compressed).

## The tree (stretch): not tonight

jacaranda_tree's 1k glTF is a 200 MB `.bin` of 3.86 million triangles: 1.23 M of branches, 230 k of trunk and
2.40 M of leaves in 116,084 separate sprigs of 10 to 46 triangles. The leaf-card thinning that works for a bush
(keep a share, enlarge it) would have to keep 0.2 % of the sprigs, each enlarged 22 times, to come near the 5,000
triangles a tree drawn in hundreds can afford: that is not the jacaranda any more, and the branches alone simplify
no lower than tens of thousands of triangles with their seams. A scanned tree needs a different pipeline: the trunk
and main limbs simplified, the crown baked into a few dozen clustered cards (or octahedral impostors) by rendering
the scan, which is a day's work with its own checks. Nothing of it was started: 2 and 3 took the night.
