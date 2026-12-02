# Infantry locomotion and embodied handling — 2026-11-02

This pass adds grounded standing locomotion, preserves phase through gait changes, removes a third-person reload wrist discontinuity, and gives swimming/climbing/self-aid hands the articulation supplied by the first-person hand rig. The merged implementation composes these changes onto the newer continuous skins, heads, fitted grip frames and role/LOD pipeline from `511c05f`. New visual corrections are FIG-gated; classic mode retains its baseline expressions. It does not claim parity with a motion-captured AAA character library.

## Research and decisions

- Bohemia's [Animation Editor sync tutorial](https://community.bohemia.net/wiki/Arma_Reforger:Animation_Editor:_Sync_Tutorial) describes carrying animation time between locomotion states so feet remain in sequence. Here the soldier simulation continues to own a distance-driven `gaitPhase`; the renderer never resets it when speed changes.
- Bohemia's [animation improvements in Reforger 1.1](https://reforger.armaplatform.com/news/modding-update-animation-1-1) documents world-space IK targets and plane targets, and sharing global time between character and weapon. The implementation uses the same general principles: analytic leg targets on the character root's ground plane and reload progress taken directly from the weapon action. The engine-specific implementation and values here are original; no assets or code were copied.
- The existing movement, stamina, recoil, and weapon action timelines remain the gameplay authority. Rendering corrections do not change collision height or the soldier's movement speed. Bone-attached hitboxes follow the resulting posed limbs as before.

## Implementation map for Codex and Claude

| File | Contract |
| --- | --- |
| `game/js/units/infantry/locomotion.js` | `stepLength(speed, stance)` is the existing stride equation moved into one shared location. `gaitFoot(phase, speed, side, stride, out)` writes support/swing distance, lift and foot pitch without allocating when an output object is provided. |
| `game/js/units/infantry/soldier.js` | Owns phase and footsteps. `pose()` exports the exact stride length and breath-hold attenuation. Lateral head bob now traverses both sides once per full gait cycle, fixing the old half-frequency sine discontinuity when phase wrapped. |
| `game/js/units/infantry/soldiermodel.js` | Applies a two-bone leg solve after the authored stance/aim layers and before weapon/arm placement. Standing influence blends with crouch/prone transitions; wounded limp reduces correction. Down, seat, ladder, swim and airborne poses bypass it. Chest, spine and neck share breathing rather than moving the entire character as one rigid unit. |
| `game/js/units/infantry/bodyvm.js` | Optional `vm.poseHand(side, open)` calls blend finger articulation into swimming, ladder reach and self-aid. A separate periodic sculling phase removes the stationary swimming wrist jump; exit blending retains the last body target. The existing arm solver remains authoritative. |
| `tools/infantrymotionbench.mjs` | Runs gait periodicity, support contact, limb length, sole clearance, stance/special-pose, action continuity and simulation bob checks against production modules. |
| `tools/scenes/infantry-gait.mjs` | Benchmarks and records real walk/run/strafe inputs on the range, checks crouch/prone transitions, then captures isolated seated/climbing/swimming/self-aid gallery poses. |

Support moves a boot backwards relative to the root by exactly the root's travel at steady speed and heading. The swing trajectory matches support velocity at lift-off and touchdown, with zero vertical velocity at contact. A speed-dependent duty cycle allows shorter contact during running. Feet roll during swing with conservative sole clearance. Pelvis height lowers only enough to keep both chains within reach; the joint lengths never scale.

The third-person reload previously switched its target from magwell to pouch at the exact moment of maximum blend weight. That produced a visible wrist jump. It now moves continuously through foregrip → magwell → pouch → magwell → foregrip, with a separate charging/check path. This remains a simplified third-person hand path; first-person authored action tracks contain the finer weapon-specific mechanics.

## Validation

Commands from the repository root:

```sh
node tools/infantrymotionbench.mjs
node tools/infantrybench.mjs
```

The merged implementation passes **38 motion checks** and **90 existing infantry checks**. Three integration checks verify standing-to-seat/ladder/swim continuity: the standing correction runs before the special-mode pose cache, so blends start from the corrected pose. The earlier recovery suite had 35 checks. These are software contracts, not a subjective animation review. Motion checks sample standing forward, backward, lateral and diagonal locomotion at 1.52, 2.74 and 5.8 m/s over two cycles; maximum measured support displacement per sample was below 4e-15 m on the ideal flat-plane fixture, and soles stayed approximately 4 mm above the plane. Reload samples use 0.005 increments of normalized action time and found no step larger than 15 mm. The bob crossed both sides at approximately ±6.38 mm with a largest 120 Hz step of 0.334 mm.

Five recovery checks cover the exact stride exported during a prone transition, stationary swimming wrist continuity, ladder and self-aid exit targets, and hiding the field dressing when swimming replaces aid. The old sculling path multiplied a wrapped phase by 1.6; that made it jump each time the phase wrapped. Its own wrapped phase now produces a maximum wrist step of 2.13 mm at 240 Hz over five seconds. This does not prove continuity when switching between moving breaststroke and stationary sculling.

Those tiny ideal contact errors reflect analytic geometry, not real-world validation. Acceleration, turning, host movement interpolation and terrain can cause sliding. Use the [integration findings](findings/infantry-fidelity.md) for current rendered evidence, test outcomes and source identity. The original infantry devlog remains historical.

## Limits and next work

- Grounding uses the plane through the model root. It does **not** query terrain below each boot, solve stairs, lock to moving platforms, or model terrain-normal ankle rotation. A follow-up should supply per-foot ground samples through the host contract and reject discontinuous/colliding targets.
- Direction and stride are driven by current movement. At a sudden turn, the targets can relocate; there is no persistent world-space foot lock or authored turn-in-place library.
- Lateral movement uses the same analytic alternating stride; it does not solve cross-foot avoidance or choose authored lateral step patterns. Low-speed planting fades below 0.3 m/s and therefore does not maintain an exact world-space lock while stopping.
- Crouch, prone/crawl, casualty, seat, ladder and swimming retain the existing body poses. Standing blending is improved but is not a replacement set of motion-captured transitions.
- Repeated low-detail squads should be checked in a full mission because the added analytic solve introduces CPU work even though it adds no meshes, draw calls or GPU materials. Do not infer whole-game FPS from the mathematical checks.
- Medical hands still use the existing wound targets. Finger articulation improves silhouette, not treatment simulation or item contact accuracy.

When extending this code, keep the fixed-step movement simulation and visual pose layers separate, preserve shared phase, and run both check commands plus the rendered gait fixture. Do not make animation-only modifications alter fire eligibility, reload completion, stance duration, or the ballistics origin.
