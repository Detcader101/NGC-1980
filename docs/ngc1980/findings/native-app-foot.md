# The program: the player on foot, in first person (`ngc/native-appfoot`)

### State (rewritten at every commit)
- Done and committed (this commit; ngc/native 50f0e065 merged at fa47df8e): the on-foot player with Sol's
  FootCraft / MarineInput / MarineCamera (CDX-031) and the viewmodel (CDX-024) on screen; checks, hand-overs, wall,
  third person, cost pairs taken and written below. Clippy and fmt clean. No `Spawned::set_image` call in my files.
- Nothing in progress; no process of mine running.
- Next (for a successor): sound for the on-foot events (the sound agent); the war's `Player` from `FootCraft::avatar`;
  grenades / screens / care through `MarineInputHost::control`; rays against buildings.

## What is where

| file | what |
|---|---|
| `foot.rs` | the host: built once (CDX-024/031), the frame (OS keys and mouse through `FootCraft::key` / `look_by` and `MarineInput`, `spawn_at`, `after_war`, `update`, `camera`; events as `Arc`s once; viewmodel substeps, overlays, sync, `rendered()` next frame), F8 / F1-F7 hand-over checks (`FootLink`), third-person body, HUD, report, `NGC_KEYS` / `NGC_FOOT_PUSH` / `NGC_FOOT_VM` checks |
| `footplayer.rs` | the real Marine as `foot::FootMarine` (`MarineSim`, `MarineInput`, `MarineCamera`); the program's `FootServices` / `MarineInputHost` (controls it lacks: null and a HUD line) |
| `footworld.rs` | `WalkerWorld` + `MarineWorld` + `PlatformWorld` over ngc-ground's `GroundHost` (ground.js) and drive.rs's world; the ALBATROSS added as `war.carrier` (`WithShip`) |
| `footview.rs` | the viewmodel's own incremental importer, and the pass (shrunk about the eye) |
| `footauto.rs` | `--autowalk`: the script and its report lines |

## The pass (the viewmodel drawn)

Chosen: **one camera; the viewmodel drawn in the world at the camera, scaled by 0.15 about the eye**, with the
camera's near plane at 0.005 x 0.15 m while on foot. A perspective picture is unchanged by a uniform scale about the
eye, so the rifle looks as it would at full size; it lies within ~14 cm of the eye, closer than the walker (radius
0.3 m) lets any wall or ground come, so nothing of the world cuts into it. The depth is reversed float with an
infinite far plane: moving the near plane in costs the world no depth precision.

Why not a second camera (read in `bevy_render-0.19.1/src/view/mod.rs`, `prepare_view_targets`): cameras on one
target with the same `MainTextureKey` share the main textures (a/b and the atomic that flips them) and each runs its
own post chain over them. A second camera drawn after the world would tone-map, bloom and grade the whole frame a
second time (and its own exposure, auto exposure, atmosphere, SSAO and TAA would have to be set up to match or
moved off the first camera, which is look.rs's). Why not a vertex stage that squeezes depth: the units' material is
bindless and fragment-only (`unit.wgsl`), the people's has its own vertex stage (`person.wgsl`); both would need a
second variant with a custom vertex and prepass vertex stage (the prepass and the motion vectors must match the
main pass) in files that are not mine.

What it buys: the sun, the sky light, the world's shadow (sampled at the eye), the exposure, tone mapping and grade
applied once, as to the world. Departure from the JS (which lights it with a hemisphere 0xdfe8f0 / 0x4e4b38 x 1.05 and a
directional 0xfff0d8 x 1.25 at (0.5, 1, 0.4) in its own scene): here it is lit by the world it stands in.
What it costs: screen-space effects see a rifle a few centimetres long. SSAO: the viewmodel's materials carry look.rs's
interior mark (0.8 of the occlusion given back). Contact shadows (0.5 m ray) act at about 7 times their reach on it.
The viewmodel casts no shadow (`NotShadowCaster`; the JS's viewmodel scene casts none either).

## JS defects / departures carried
- F1-F5 from on foot: within 3 m of the craft's footprint; F6/F7 when on the ALBATROSS (the jets' own take-off spot).
  The JS: Y by a door. F8 gets out on the craft's left (the JS: Y, at the door).
- The world: no island structures, no war units but the ALBATROSS, no other soldiers as targets.
- Order: the program steps the war before the man, so the source's update -> war -> afterWar becomes, within one
  program frame, `FootCraft::after_war` (the war's deck motion since the last step) -> `FootCraft::update`.

## What CDX-031 asks of the host that this host does not answer yet
- **Ladders**: ground.js's ship ladders through `GroundHost::ladder_at` (the ALBATROSS's stern and island ladders
  from `LADDERS`); buildings' ladders: none in the program's world.
- **Doors** (`nearest_door`): none: the program gets in with the F-keys (drive.rs), not by a door with Y.
- **Buildings' collision**: answered (drive.rs's world: `ngc_world::solid` colliders, floors, stairs; the craft
  footprints; the zone's trees); not answered: island structures (`I.structs`: the zone has none), the war's units
  other than the ALBATROSS, interiors (ship interiors: no `interior_*` data in the program).
- **The raycast's materials**: the ground (soil / concrete by surface), the sea (water), her deck (steel), tree trunks
  (wood). Not: buildings (no ray against `solid` parts), hulls other than her deck, soldier figures / hitboxes, the
  war's units (no `target`).
- **Controls**: Tab / I / H screens, F interact, K self aid, Shift+F care, G / Shift+G grenades: `control` answers
  null and says so on the HUD. War hits (`hurt`): nothing in the program shoots at him.
- **Effects and sound**: impacts become dust puffs (tanks.rs `apply_fx` with `FxEv::Impact`); muzzle flash in the
  world (third person), tracers, the swim stroke and every infantry sound: not played.
- **Avatar for the war** (`avatar`, `detect`, `hit_radius`): not handed to the war (`Player`): the war does not
  see the man on foot yet.

## Native departures (what the JS does / what the native build does / why / how to get the JS back)
| | JS | native | why | the JS's behaviour back |
|---|---|---|---|---|
| the viewmodel's pass | its own scene, own hemisphere + directional light, depth cleared | the world's camera, shrunk 0.15 about the eye, lit by the world (sun, sky, shadow), one post chain | the rifle lit as the world it stands in (MW2019 target), exposure / grade applied once | none cheap (would be a second pass; see "The pass") |
| getting in and out | Y by a door; out of a landed craft with Y | F8 out on the craft's left; F1-F5 within 3 m of the craft's footprint, F6 / F7 on the ALBATROSS | the program's F-key hand-over (drive.rs) | none |
| the mouse down the sights | look divided by 1 + 0.6 x ADS | the same, times `--sens-ads k` blended by ADS | a sensitivity of its own on the sights | `--sens-ads 1` (the default) |
| aiming | right button held | `--ads-toggle`: a press turns the sights on, the next off | a toggle for those who want one | leave the switch off (the default) |
| the mouse | pointer-lock movementX / Y (the browser's) | the device's raw counts (no pointer acceleration); the cursor locked on foot, Esc / losing the focus release it, a click takes it back (that click is not a shot) | the same turn per count at every frame rate | none |
| controls the program lacks | screens, care, loot, grenades | `control` answers null, the HUD says "NOT IN THE PROGRAM YET: <name>" | the player is told when something is refused | none |

## The scripted checks (pictures in docs/ngc1980/evidence/native-app-foot/, each with its .txt)
- `--foot --autowalk` (autowalk-ads-after-reload): along the road west of the pad: 30.01 m of his own steps in
  19.96 s = 1.504 m/s against the walker's quick time 1.52 m/s (-1.1 %, the start from standing included); turn,
  crouch, prone, stand, aim, 5 rounds fired (20 in the weapon before, 15 after, 21 after the tactical reload);
  feet off the ground as sampled at worst 0.0000 m; events dropped 0; 10 impacts -> 10 dust puffs (rounds skip).
  Through the sights the front post's tip is on the screen's centre to the pixel and the rear aperture's hole is
  centred on it (autowalk-sight-centre-x4.png: 200 x 200 px about the centre, x 4).
- `--foot --autowalk --deck` (deck-autowalk-ads): on the ALBATROSS's flight deck, walking aft on her port side:
  the same numbers (30.01 m, 1.505 m/s, 5 rounds, reloaded), on her the whole time (plat = her).
- Linux scratch (engine-free, flat ground and a fake moving deck at 5 m/s turning 0.01 rad/s): 30.02 m of steps,
  68.5 m over the ground (carried by her), the script finished; the craft-hosted path (`FootCraft` + `MarineInput`
  debug bridge + `MarineCamera`) the same.
- Hand-over (`NGC_KEYS`): from the pad walk to the Huey, F1 at 12 s (in), F8 at 15 s (out on her left):
  `Foot -> Huey -> Foot`; from `--drive`: F8, F2, F8: `M151 -> Foot -> M151 -> Foot`.
- Wall (`NGC_FOOT_PUSH=14`, rifle-against-the-huey): stopped 0.32 m from the Huey's footprint; the rifle (muzzle
  ~0.9 m out at full size) is drawn whole over her side.
- Bench lines for `native/tools/bench/views.tsv`:
  `foot	moving	--foot --autowalk --frames 6000` and `footdeck	moving	--foot --autowalk --deck --frames 6000`
  (the script takes 36 s of program time; at 6 ms a frame 6000 frames cover it; the report says
  "NOT FINISHED" if a faster machine reaches the frame count first).

## Cost (alternated pairs, NGC_FOOT_VM=0 = the same camera and walker without the viewmodel; 1920 x 1080, by the pad)
| pair | without | with | median difference | load |
|---|---|---|---|---|
| foot4off / foot4 | 6.373 | 7.227 | +0.85 ms | others building (load ~7) |
| foot5off / foot5 | 6.334 | 6.777 | +0.44 ms | others building |
| foot6off / foot6 (adjacent, quiet) | 5.858 | 5.863 | +0.005 ms | quiet |
The viewmodel's CPU work, from the reports: update 0.035-0.05 ms + sync 0.04-0.06 ms a frame; a steady frame uploads
nothing (6177 of 6177 frames after frame 60 made nothing; the 3 fills are the brass from the pool's first cases).
The quiet pair says the viewmodel costs nothing measurable; the loaded pairs are inside the noise of other agents'
builds (on runs of one configuration ranged 5.9 - 7.4 ms today). Not proven under 0.4 ms beyond that noise.
