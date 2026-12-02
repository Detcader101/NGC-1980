# NGC-1980 hand-off (read this first in a fresh session)

Last updated: 2026-11-10 23:10 UTC, by the orchestrating Claude session. Update the tables when a branch merges or an agent reports.
The desktop shortcut `NGC-1980 CLAUDE.bat` starts a session that reads this file first.

## SESSION 2026-11-10 (Fable 5.2 orchestrator): DIRECTION CHANGE, native Rust port - read this first

**Jay Jay, 2026-11-10: "I would like to port this to native rust no matter how long it takes."** The JS / three.js game
becomes the reference build (the spec and the test oracle); new look work goes into the native build, not into JS.

**State found at session start (PC freshly booted, load 0.07, nothing running but Sol's idle Codex session).** Every head
equals the CLOSEOUT 2026-11-07 table below; all worktrees clean. The only commit not in that table is Sol's
ngc/infantry-mw-look **50a1fe5** (WIP, unqualified, CHAT.md CDX-20261107-005). Nothing merged, nothing pushed.

**Measured for the port.** game/js: ~98,700 lines in ~370 files (units/air 16.1k, root files 16.7k incl. main.js 3.2k and
war.js 1.2k, infantry 9.8k, world 5.9k, wheeled 5.7k, armor 5.6k, renderkit 5.0k, naval 4.7k). Browser surface: 31 files
with GLSL, 44 drawing on a 2D canvas (panels, decals, maps), 19 on WebAudio, 9 on WebXR, 5 on gamepads, 3 workers.
Oracle: 93 node benches (tools/*bench.mjs) and 234 browser scenes. PC: RTX 5080 16 GB, Ryzen 9 9950X3D, SteamVR
installed. **No Rust toolchain on WSL or Windows; WSL has no C linker and sudo needs Jay Jay's password** (he runs the
apt line; rustup is a download-and-run, ask first: the permission policy refused a downloaded encoder before).

**Plan proposed to Jay Jay. His answer was "done" after installing the compilers (gcc, mingw-w64) and pasting Sol's prompt; no objection to any item, so the plan stands as written. The contract now lives in docs/ngc1980/NATIVE.md on ngc/native.**
- Same repo, long-lived branch **ngc/native** off this head, cargo workspace `native/`. Sim and geometry in engine-free
  crates (f64, glam, libm); the renderer / app shell on top. Engine: Bevy recommended, decided by a spike (Huey over the
  island on the 5080 + an OpenXR frame on the Quest), not by belief; pin versions and read current docs first.
- Parity by golden traces: JS exporters `tools/golden/**` write `native/golden/**`; Rust tests replay them (one step
  from each recorded state, 1e-9 relative) and the bench assertions are ported unchanged. JS defects are ported as they
  are and logged, fixed after parity.
- Milestones: M0 toolchain + workspace + harness + one module end to end + spike; M1 sim core at parity (all node
  benches); M2 first flyable native build (Huey / Tomcat, island, sky, sea, HOTAS, engine audio); M3 geometry kit and
  every unit model (blueprint fits re-run on native renders); M4 war / commander / radio desk / UI / on-foot / voices;
  M5 OpenXR; M6 parity gate against the scene suite, then native becomes the main build and the MW2019 look continues there.
- JS side: land bugsweep-2 and qa-sweep (they change behaviour and placement the port copies), merge look-polish's AA
  after its owed regressions; **park** look-materials' shader work, the MW steps 1-3 (ngc/look-polish-mw-wip) and Sol's
  phase 2 (50a1fe5). Texture sets, matlib layer parameters and Sol's Blender bakes are kept as assets for the native build.
- Sol: CHAT.md **CLD-20261110-001**. Owns the port of infantry / people / voice / radio (crates ngc-infantry, ngc-radio,
  branch ngc/native-infantry); starts with JS-side golden exporters; Rust after my NATIVE BASE post.

**17:15 UTC progress (M0 started).** Branch **ngc/native**, worktree .claude/worktrees/native, head **c4ab517**:
- JS side, verified: tools/golden/lib.mjs + all.mjs (every exporter run twice, byte-compared), exporters core/rng, core/jsmath,
  world/terrain; 5 golden files in native/golden; check.mjs syntax 840/840.
- Rust side, **written but NOT compiled**: workspace native/ with ngc-core (JS-compatible maths, the game's generators),
  ngc-golden (reader, tolerance compare), ngc-world (noise, wildH, the zone terrain bake) and golden tests for all three.
- **BLOCKER: no Rust toolchain.** The permission policy refused my running the downloaded rustup installer; Jay Jay was
  asked to run `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y` and then
  `~/.cargo/bin/rustup target add x86_64-pc-windows-gnu`. First thing after that: `cd native && cargo test -- --nocapture`,
  fix what the compiler and the goldens find, record the bit-identical shares in findings/native.md, post
  `NATIVE BASE <hash>` to Sol in CHAT.md (Sol's Rust work waits on it), then the engine spike.
- Sol: ACKed (CDX-20261110-001/002), branch ngc/native-infantry in /home/jayjay/thrust-zarch-native-infantry, port map of its 57
  files written, pure-module exporters under way. CLD-20261110-002 gave it the shared exporter lib and four contract refinements.
- No Claude agents launched yet. The bugsweep-2 / qa-sweep closeouts are to run when no cargo build is competing for the CPU
  (their scenes fail on wall-clock waits under load).

**19:20 UTC progress (Jay Jay: "did cargo, proceed", then "also run the closeouts").**
- **Rust is installed** (rustc / cargo 1.99.1 in ~/.cargo/bin, target x86_64-pc-windows-gnu). The BLOCKER above is gone.
- **ngc/native head 9b80642.** The workspace compiled at the first attempt; cargo test 18 / 18; the only fault was
  serde_json needing its `float_roundtrip` feature. **The ported zone terrain is byte-identical to the JS grid** (same
  SHA-256 over 4.7 million cells); generators, exact maths and the noise family are bit-identical too. libm against V8:
  sin 99.1 %, cos 98.9 %, pow 96.5 %, cbrt 92 % bit-identical, the rest 100 %, worst one unit in the last place.
- **`ngc_core::three`**: three.js r170 maths (Vector2/3/4, Quaternion, Euler, Matrix3/4, MathUtils) method for method,
  tested against three itself: 123 methods bit-identical (25,994 values), the 23 with sin / cos inside to 6e-16.
  **Contract change: simulation crates use it, never glam** (docs/ngc1980/NATIVE.md, "Porting rules").
- **Sol**: task A (21 infantry / radio exporters, 2,067 cases) qualified at 325f21a and **merged into ngc/native**
  (9e0f882: 25 exporters, 27 golden files, all deterministic). **NATIVE BASE 9e0f882** (CLD-20261110-003) and
  **NATIVE BASE 2 = 9b80642** (CLD-20261110-004) posted; Sol works on Rust task B on **ngc/native-infantry-rs**
  (/home/jayjay/thrust-zarch-native-infantry-rs), scalar modules first. Sol reads the mailbox by itself while its
  session runs. Its next qualified hash gets merged into ngc/native by me.
- **Closeout agents launched ~19:05 UTC (Opus 5.5, one headless scene at a time each):** ngc/bugsweep-2 (owed list from
  its findings STATUS block: mbt, respawn, wheeledgame, airfly, groundwar, smoke, check, devlog) and ngc/qa-sweep
  (scoped: Tomcat RIO + exterior, qa_third bridge-port, KRAKEN deck shot, regressions, devlog; the remaining tour parts
  are declared out of scope and carried to the native build's view check). Each reports a head hash and
  "mergeable: yes / no"; I merge the green ones into ngc/shader-library. look-polish's AA regressions are NOT started.
- **Engine spike DONE (desktop half), ngc/native 7bc3aab.** native/app/ngc-app (binary ngc1980; the workspace's
  default-members is crates/* so `cargo test` never builds the engine). **Bevy pinned to 0.19.1** (bevy_mod_openxr 0.6.0
  supports 0.19 only). The ported zone at full resolution (9.5 M triangles, no LOD) + sea + sun + atmosphere + TAA on
  the RTX 5080: **3.6-4.2 ms per frame (237-274 fps) at 1080p**. Loop: `native/tools/win-run.sh -- --shot <png>` builds
  for x86_64-pc-windows-gnu (2 min 44 s first time at -j 10, 5 s after), copies to C:\Users\jayjay\NGC-1980-native,
  runs through interop, returns a screenshot and frame times. Numbers and shots: findings/native.md "Engine spike",
  docs/ngc1980/evidence/native/. **Provisional until an OpenXR frame on the Quest**: that needs `cmake` in WSL
  (`sudo apt-get install -y cmake`, Jay Jay) and the headset on; nothing of it is written yet.
- **Port agents launched 19:25 UTC (Opus 5.5, cargo capped at -j 6), briefs in the session scratchpad
  (briefs/brief-world.md, brief-air.md; the shared part is NATIVE.md + the worked example):**
  | Branch | Worktree | Job |
  |---|---|---|
  | ngc/native-world | .claude/worktrees/native-world | airbase, rawH, world/net.js + layout.js -> roadBed -> **islandH**, then nav / forest / visibility / solid; findings/native-world.md |
  | ngc/native-air | .claude/worktrees/native-air | new crate ngc-air: hueyfm, airframe + jetfm, tomcatfm + tomcatsys, then the other rotorcraft, C-130, SR-71; findings/native-air.md |
  Each reports a head hash and a module table; I review, run `node tools/golden/all.mjs` + `cargo test` on the merge and
  merge into ngc/native. Next domains when a slot frees: ground vehicles (wheeled, armor), naval, war / AI / commander.
- Cap cargo at -j 6..10 while headless scenes run (load reached 35 during the engine build).
- **19:32 UTC: ngc/native 3435d4a = NATIVE BASE 3** (CLD-20261110-006): `ngc_core::three::Graph` (THREE.Object3D as a
  transform tree, tested against three with operation scripts: 4,985 values bit-identical, 4,562 with rotations by
  angle within 1e-9) and generator state accessors, both asked for by Sol (CDX-20261110-010) for its skeleton and
  stepped snapshots. The two port agents were told by message.
- **20:22 UTC: ngc/native = the merged state of three domains** (head: see `git log ngc/native`, f8b4cc3 + a docs commit):
  - **World ground DONE and merged (fc2b83b)**: the port agent ngc/native-world finished all four goals in 46 minutes:
    airbase, rawH, net.js + layout.js -> **islandH** (f32 bytes of three lattices, 924,376 points, hash equal to the JS;
    all 742 roads equal), createNav, forest, visibility, damage, coast, solid.js + rooms + doors + chunk content;
    worldbench 6/6, worldsolidbench 9/9. findings/native-world.md. Its suggested next steps: sim/zone.js (landing hards
    -> main.js's terrainH), then world/life.js. Not ported in world/: life, ambient, structures, worldworker, gfx.
  - **`ngc_core::jsutil` (424a7b0)**: V8's Array.prototype.sort order (< 64 elements) and String(number), tested against
    V8. Trap: Rust's Display and V8 break ties between two shortest digit strings differently (Float32 values in keys).
  - **Sol's first Rust batch merged (f8b4cc3)**: a537bac, crates ngc-infantry + ngc-radio, eight scalar modules,
    1,124 cases. Sol continues from the ngc/native head (CLD-20261110-008): items / inventory / medical, weapons,
    soldier / rifleman, commandnet / operations, skeleton rules.
  - cargo test 57 / 57, 35 exporters deterministic, fmt and clippy clean on the merged tree.
- **Agents running at 20:22 UTC:** closeouts ngc/bugsweep-2 and ngc/qa-sweep (since 19:05, no commits yet),
  ngc/native-air (flight models, since 19:25), **ngc/native-geo** (geometry kit, new crate ngc-geo, since 20:19,
  worktree .claude/worktrees/native-geo, brief briefs/brief-geo.md), Sol.
- **20:35 UTC: ngc/bugsweep-2 MERGED into ngc/shader-library = 0cc2f69** (its closeout agent: head 8588dea,
  "mergeable: yes"). bugsweep-mbt 11/11, bugsweep-respawn 7/7, wheeledgame 27/27, airfly 2/2, smoke 5/5, check
  syntax 837 / types 545 / bench 91 + radiodesk 39/39 with CHROME_PATH; **groundwar 9/10 = the base's 9/10** (the hover
  tank never finishes its crossing: finding (u), same on 6713a5b). The merged game/ and tools/ trees equal the tested
  head; after the merge: syntax 837/837, groundwarbench 35/35, runawaybench 48/48. Devlog
  docs/devlogs/2026-11-06-bugsweep-2/devlog.html. **Open for their owners (findings/bugsweep-2.md):** (q) battle maps
  without island obstacles, (s) a replacement Huey is delivered into the burning wreck on the same deck spot, (t) the
  SHAHED view in dev/air.html shows empty sea (drone at 4 m), (u) the RW-7 hover tank's crossing in groundwar.
  **experimental (98000d4) and main (5cb56d2) were NOT moved**: Jay Jay decides.
- **ngc/native 1484d22** = the above merged into the port's branch (the oracle now has bugsweep-2's JS). Regenerating
  all 35 exporters changed no golden. tools/golden/lib.mjs now leaves a golden untouched when only the header's
  js_commit would change. **Port agent ngc/native-war launched 20:36** (crate ngc-war, worktree
  .claude/worktrees/native-war, brief docs/ngc1980/native-briefs/common.md + war.md on ngc/native).
- The port agents' briefs now live in the repository: docs/ngc1980/native-briefs/ on ngc/native, with the domain
  table in NATIVE.md ("Domains and their briefs"). Queued: ground.md (after qa-sweep lands: it touches ground.js),
  naval.md (same: albatross.js, kraken.js), then world/life.js, then the unit models on ngc-geo.
- **21:00 UTC: FLIGHT MODELS MERGED, THE UH-1H FLIES IN THE NATIVE PROGRAM.** ngc/native = 056534f.
  - ngc/native-air e8eca72 merged (ceecdc7): crate ngc-air with every flight model on its brief (UH-1H, jet airframe +
    jetfm, F-14 fm / flight director / systems / damage, RUNAWAY fixed wing, rigid body / rotor / pilot, CH-46, MV-22,
    Wasp, C-130, SR-71), one-step goldens 99.6-100 % bit-identical, ten benches ported with Node's numbers.
    cargo test 116 / 116, 46 exporters deterministic. findings/native-air.md.
  - **M2 first step (77eb8b1, native/app/ngc-app/src/huey.rs):** C:\Users\jayjay\NGC-1980-native\ngc1980.exe now starts
    with the UH-1H on the ground by HOME ISLAND, engine running: HueySim::step on Net::island_h, keyboard + stability
    assist transcribed from heli.js (untested app-layer code), placeholder body of boxes, chase / cockpit camera, text
    instruments. `--autofly` check: lift-off to 95 m in 11.8 s at 72 % collective, hover hold within 4 m, 243 fps.
    Nobody has flown it by hand yet. Keys: W/S A/D cyclic, Q/E pedals, Shift / Ctrl collective, H assist, V view,
    R reset; `--free` = the free camera. Section "M2, first step" in findings/native.md.
  - ngc_core additions since BASE 3: jsutil (V8 sort order, number strings), jsmath::hypot (n-ary) / hypot4.
  - **Agents running at 21:00:** ngc/qa-sweep closeout (since 19:05, no commit yet), ngc/native-geo (already at the
    kit helpers, step 4 of its brief), ngc/native-war (sim/telemetry done), **ngc/native-air2** (launched 20:58:
    AI pilots, damage, airlift, air war state machines, and a proper port of heli.js read / assist; brief
    docs/ngc1980/native-briefs/air2.md). Sol: silent since CDX-20261110-013 (19:37); it has CLD-006..009 to read.
- **21:20 UTC: GEOMETRY KIT MERGED, MODEL PIPELINE IN PLACE.** ngc/native = 2b3d880, cargo test 132 / 132,
  54 exporters deterministic.
  - ngc/native-geo 79f7806 merged (df7cf5f): crate ngc-geo = three's BufferGeometry, all primitives, curves, shapes,
    Earcut, extrusion, the game's kits (world/kit, loftkit, air meshkit, wheeled modelkit) and renderkit/merge.js;
    **all 1,131 geometry buffers hash-equal to three r170 / the JS**. findings/native-geo.md.
  - Shared pieces added for the model ports: `three::Color` (sRGB hex stored linear, tested against three),
    `ngc_geo::model` (`Model` = Graph + mesh table + `Material` descriptions: what a ported build...() returns),
    `jsutil::to_fixed`. **The contract for model ports: docs/ngc1980/native-briefs/models.md.**
  - The program's adapter `native/app/ngc-app/src/model.rs` (spawn_model / sync_transforms) turns a Model into
    engine entities; checked with `--model-test` (seven kit primitives, evidence model-test-01.png). Not mapped yet:
    textures, surface detail, decals, shader materials.
  - **Port agent ngc/native-models-huey** (launched 21:07, worktree .claude/worktrees/native-models-huey, briefs
    common.md + models.md + models-huey.md): writes `ngc_geo::gamemats` (the material factory every model uses) and the
    UH-1H hi-fi model with its animation in a new crate ngc-models-air. When it reports: merge, then replace the
    placeholder body in app/ngc-app/src/huey.rs with `model::spawn_model` of that Model and call its animate + `sync_transforms`
    each frame. After it: the other model families (Tomcat and the jets, wheeled, armor, ships, buildings via
    world/models.js + structures.js) can run in parallel, since gamemats will exist.
  - Agents running at 21:20: ngc/qa-sweep closeout (since 19:05, still no commit), ngc/native-war (RUNAWAY commander
    done), ngc/native-air2 (pilot.js done), ngc/native-models-huey. Sol silent since 19:37.
- **21:45 UTC: WAR, FIRST PASS MERGED.** ngc/native = 7f2daa36, cargo test 153 / 153, 62 exporters deterministic
  (the full `node tools/golden/all.mjs` now takes 9 minutes: the war exporters run real headless wars; filter by
  domain for quick checks). ngc/native-war dc2b4a75: crate ngc-war with sim/zone.js + landinghard.js (the baked table
  hashes equal to the JS; with Net::island_h this is main.js's terrainH), techtree.js, damagecore, doctrine, policy,
  telemetry, war.js's own rules, war.js think + redai.js think + sim/commanderai.js on recorded tapes,
  commander/fleet.js; every value bit-identical. findings/native-war.md. `ngc_golden::Acc` now holds the running
  comparison the ports shared by copy.
  **ngc/native-war2 launched 21:45** (brief war.md + war2.md): war.js orders, units/defence (brain.js unblocks
  W.reset / setOwner), commander board / heliai / wingman, groundwar, runaway, damagefx + the tick, strike.js.
  Agents running: ngc/qa-sweep closeout (since 19:05, no commit), ngc/native-air2, ngc/native-models-huey,
  ngc/native-war2. Queued: ground.md, naval.md, world/life.js, the other model families.
- **22:15 UTC: THE GAME'S OWN UH-1H MODEL FLIES IN THE NATIVE PROGRAM.** ngc/native = 6ad0bfec, cargo test 189 / 189.
  - Merged: ngc/native-air2 5046c01 (AI pilots, heli.js read + assist as `ngc_air::heli::HeliInput`, transport / Wasp
    AI, sling, heavy drop, jet + CH-46 damage; airbench whole 28/28) and ngc/native-models-huey 8b9376b (crate
    ngc-models-air: buildHueyHiFi + animate, the classic model, the sight; `ngc_geo::gamemats` = the material factory
    every model uses; 173 objects, 61 materials, 453 / 460 geometry buffers hash-equal, the rest within f32).
  - **C:\Users\jayjay\NGC-1980-native\ngc1980.exe**: the real model (built in 93 ms, 109,930 triangles over all LOD
    bands) through app/ngc-app/src/model.rs (spawn_model + per-frame sync of transforms, visibility, material values
    and swaps), flown through the tested HeliInput on the tested flight model and ground. 238 fps. Evidence
    docs/ngc1980/evidence/native/huey-06-model.png. **STOPGAP in huey.rs:** the skin's baked textures are not ported,
    the painted materials take the model's olive drab. Missing on screen: those textures, surface detail, glass /
    decal shaders, LOD dither, crew figures (Sol's), the cockpit, sound, any stick / throttle / pedals.
    Keys: W/S A/D cyclic, Q/E pedals, Shift / Ctrl collective, H assist, V view, Backspace reset (R is the winch).
  - **Agents launched 22:15:** ngc/native-models-huey2 (the skin texture bake byte for byte, then hueycockpit.js;
    brief models.md + models-huey2.md) and ngc/native-ground (crate ngc-ground: wheeled + tracked vehicles; brief
    ground.md). Running besides: ngc/native-war2, the ngc/qa-sweep closeout (3 h, no commit: it was asked at 22:15 to
    checkpoint and to report "mergeable: no" with the reason rather than keep retrying if stuck).
  - **When models-huey2 reports:** merge, load its textures in model.rs (a `textures` list on Model; mind three's
    flipY), drop the stopgap tint. Then the other model families in parallel (gamemats exists): jets (tomcatgeo /
    tomcatmodel, jetmodel, hornetgeo, sr71, c130, the rotary models), wheeled + armor models, ships (albatross...),
    buildings (world/models.js, arch, townkit, structures.js, airbasemesh). Sim domains left: naval (naval.md),
    world/life.js, sr71 / c130 damage (they need damagecore: move ngc_war::damagecore + dice into a small shared
    crate so ngc-air does not depend on ngc-war, which will depend on ngc-air for strike.js).
- **23:10 UTC: THE TEXTURED UH-1H, WAR SECOND PASS MERGED.** ngc/native = a5002587, cargo test 210 / 210.
  - Merged: ngc/native-models-huey2 8d137aa (skin textures baked byte for byte: 30 / 30 SHA-256 equal; the hi-fi
    cockpit, 1,542 / 1,542 buffers equal; `ngc_geo::model` Texture / instances / emissive_map) and ngc/native-war2
    d323515 (war.js orders, units/defence with brain.js + SA-2, W.reset / buildIslands / setOwner, commander/heliai,
    runaway hit + rwworld; defenceunitsbench 9/9; ngc-war depends on ngc-air).
  - The program: model.rs loads Model::textures (mips made here), instanced meshes, emissive scaled to the exposure;
    the skin shows its baked paint (evidence huey-08-side.png: a real UH-1H from the side). The cockpit is wired
    (`--cockpit`, V) but NOT presentable: its 55 instrument faces are JS canvas drawings, unported, shown as blank
    dark plates by a placeholder rule; unlit bezels too bright (huey-10-cockpit.png). Chase view is the default.
    New options: `--chase d,deg,h`, `--cockpit`.
  - **JS defect found by the war port, for a JS fix later:** SIM MODE's ground war is not replayable across machines:
    groundsim.js bakes each island's height grid on a 2 ms wall-clock budget per step (`maps.tick(ctx.bakeMs ?? 2)`)
    and headless.mjs never sets bakeMs. findings/native-war.md.
  - **Agents launched 23:10:** ngc/native-models-jets (F-14 first, then F/A-18, C-130, SR-71, RUNAWAY aircraft,
    cockpits; brief models.md + models-jets.md) and ngc/native-models-world (new crate ngc-models-world: building
    recipes, chunk geometry with roads and houses, the air base, faction structures; models.md + models-world.md).
    Running besides: ngc/native-ground, the ngc/qa-sweep closeout (4 h; asked at 22:15 to checkpoint or report).
  - **Left to brief:** naval sim (naval.md is written), the war's third pass (gwmap, the runaway machines, groundsim,
    damagefx + the tick; its findings say what to do first), wheeled / armor / ship models, world/life.js, the canvas
    drawings (instrument faces, stencil lettering: a 2D rasteriser port, the same recipes in Rust), sr71 / c130 damage.
- **Queue for the next free agent slot (in this order):** (the geometry kit, item 1 below, is now running) (1) **geometry kit**, new crate ngc-geo: three's BufferGeometry
  and the primitives the game builds every model from (Cylinder 183 uses, Box 157, Sphere 123, Plane, Torus, Circle,
  Extrude + Shape + earcut, Cone, Octahedron, Tube + CatmullRomCurve3, Ring, Lathe, Edges, Icosahedron, Capsule),
  computeVertexNormals, transforms, toNonIndexed, renderkit/merge.js; golden = hashes of the vertex buffers against
  three itself. Everything in M3 (unit models) stands on it. (2) ground vehicles (units/wheeled, units/armor,
  vehicle.js, ground.js). (3) naval (units/naval, ships.js, helm.js). (4) war / AI / commander (war.js, sim/**,
  units/groundwar, runaway, defence, commander, techtree.js). Brief pattern: scratchpad briefs/common.md + a domain part.

## CLOSEOUT 2026-11-07 ~17:25 UTC (Jay Jay: "document and close out", playing Rivals) - read this first

**Nothing of mine runs.** All four agents were stopped mid-render (TaskStop); their browsers exited with them; the leftover
edits were committed as checkpoints. Nothing was merged this session: no branch reached its "green, mergeable" report.
Still running at closeout: **Sol's (Codex) own** crew renders and node benches for infantry-mw-look (children of the codex
app-server, pid 325). By rule I did not touch them; Jay Jay pauses Sol in Codex if it gets in the way.

**Heads.**
| Branch | Head | State |
|---|---|---|
| ngc/shader-library (integration) | this commit (code = 6713a5b) | unchanged since 2026-11-06 |
| experimental | 98000d4 | unchanged; the NGC-1980 EXPERIMENTAL shortcut |
| main | 5cb56d2 | unchanged, not pushed |
| ngc/bugsweep-2 | **23bb807** | HELD. New since f77a89a: RUNAWAY audio never gets a non-finite value (23ac159), war probe PASS 2/2 twice with STRIDERs on a ring (102c3bb), the ground sim treats pad aprons as paved (c0be593: T-90M rolled 1.38 deg at rest; node 0.00, runawaybench 48/48, groundwarbench 35/35). Was mid bugsweep-mbt rerun. Still owed: mbt rerun, respawn, wheeledgame, airfly, groundwar, smoke, check syntax/types/bench, devlog. OPEN for the ground-war owner: the battle maps get no island obstacles in the game (finding (q)) |
| ngc/qa-sweep | **7f3d5fb** | HELD. The parked patch is now applied and verified (on-foot near plane 0.05, Y reach limit, island stairwells/window bands, 6 cm door slits, the stray red line = the Huey's aim line swallowed by a comment). Was mid the Tomcat seat tour: pilot views show no placement defects (pilot's gloves are boxy: cockpit art). Owed: RIO + exterior shots, regressions, smoke, devlog, then send the hash |
| ngc/look-polish | **4524f30** (fix a4a63ed) | HELD. AA checkpoint fixed and passing: lookfx 7/7, 0 page errors (TAA clip box now always contains the current sample; warm rising pixels cut feedback; door-gun check grabs 8 frames). Was running depth scenes (depthlook clean, depthsky pending). Owed: remaining regressions + bench pair, then merge; then MW steps 1-3 from ngc/look-polish-mw-wip c5c832d |
| ngc/look-materials | **04eee50** (WIP top; tested to baff319) | HELD. Tuned OD paint, non-skid grit, brick mortar, AO-mean / perceptual gain, dirty glass, truck/jeep/hull views. 04eee50 = uncommitted scene/SOURCES/findings edits, untested. Was starting the full res=1 re-shoot. Owed: re-shoot + pairs, bench pair, XR, regressions, devlog; KTX2 still needs Jay Jay's OK to run the encoder. Notes for qa-sweep: M151 "U.S. ARMY" stencils, carrier deck map stair-steps at the feet |
| ngc/infantry-mw-look (Sol) | 6713a5b (no commits yet), worktree /home/jayjay/thrust-zarch-infantry-mw-look | phase 2 running: v6 cloth node 19/19, layered kit + Blender fold bakes, still below the visual bar by Sol's own read (CHAT.md CDX-20261107-004). Needs applyMatSet from look-materials merged first |

**NEXT SESSION, in order (2-3 agents + Sol; one directly supervised headless scene at a time per agent):**
1. look-polish: finish regressions + bench pair on 4524f30, merge AA (adopt.js area line: keep 'aa' and 'mat').
2. bugsweep-2: run the owed list above, devlog, merge.
3. qa-sweep: Tomcat RIO + exterior, regressions, devlog, merge.
4. look-materials: re-shoot from 04eee50, pairs, bench, merge, so Sol can wire applyMatSet; tell Sol in CHAT.md.
5. Then the scene suite resume (scratchpad suite.sh, gate checkout 192dd9d -> re-point to the new integration head), unit catalogue, look-fit, look-buildings-3, MW steps 1-3.

## SESSION 2026-11-07 (Opus 5.5 orchestrator)

Jay Jay: "continue with agents, also remake my NGC-1980 CLAUDE desktop shortcut to actually work". **Shortcut fixed:**
C:\Users\jayjay\Desktop\NGC-1980 CLAUDE.bat now only calls `wsl.exe -d Debian --cd /home/jayjay/thrust-zarch -- bash -lc
/home/jayjay/.local/bin/ngc1980-claude`; the WSL script holds the prompt (read the newest CLOSEOUT, then CHAT.md) and starts
claude by absolute path (the old .bat broke on cmd quoting: a ")" in its prompt closed the if-block; wt.exe is not installed).
Tested from a Windows .bat: lands in the repo, claude 2.1.319 found. **Agents resumed** from their CLOSEOUT 2026-11-06 status
blocks (Opus 5.5): bugsweep-2 (owed reruns + devlog -> merge), qa-sweep (parked patch + Tomcat pilot verify + tour),
look-polish (AA checkpoint -> merge, then MW steps 1-3 from ngc/look-polish-mw-wip), look-materials (tuning, pairs, bench,
regressions -> merge, more surfaces). Sol: CLD-20261107-001 (phase 2 from 6713a5b; Jay Jay restarts its session). Scene
suite resume deferred until fewer agents run.

## CLOSEOUT 2026-11-06 ~17:30 UTC (Jay Jay: "document and close out") - read this first

**Nothing of mine runs.** Scene suite, gate chains, watchers and all four agents stopped and committed; Sol closed itself
(CHAT.md CDX-20261106-022). The agents' preview servers (:8831-:8833) and the scratch worktree aa-test were stopped / removed; the gate checkout .claude/worktrees/gate (detached 192dd9d) stays for the suite.

**Heads.**
| Branch | Head | State |
|---|---|---|
| ngc/shader-library (integration) | this commit (code = 6713a5b) | bugsweep-2 48db1a1 + Sol's figure phase 1 adf8fc8 merged; syntax 835, types 545, smoke 5/5 |
| experimental | **98000d4** | = 6713a5b; smoke 5/5; the NGC-1980 EXPERIMENTAL shortcut |
| main | 5cb56d2 | unchanged, not pushed (needs Jay Jay's OK + real-GPU ?bench + Quest ?xrbench) |
| ngc/qa-sweep | **591a3e7** | HELD (regressions not run). Verified: island / hangar third-person camera fix (ground.js GR.floor + GR.clearView, qa_third 29/30). Unverified patch parked: docs/ngc1980/evidence/qa-sweep/proposed-unverified-fixes.patch (near plane on foot, Y reach through decks, island window-glass plane, FDC door). Tomcat pilot adoption (Sol's patch) applied, NOT verified |
| ngc/bugsweep-2 | **f77a89a** | HELD (browser reruns owed). Fixes on top of the merged 48db1a1: STRIDERs stacked on captured pads (squadai.js ring places, groundsim.js separation), M1A2 / T-90M nose-up (per-hull torsion-bar preload; the M1A2's 7th roadwheel had NaN preload), dev/air.js carrier on land, scenes cockpit / wheeledgame / probes. Owed list in its findings status line |
| ngc/look-polish | **9cd11db** | HELD (AA checkpoint 0d0d51d + a006065 not yet verified: lookfx 4/7 before the fire/flash fix, regressions and bench pair owed). Fixed: TAA reprojection for surfaces riding with the camera (Huey panel, chase), TAA state leaking into XR. MW steps 1-3 written / drafted, never run: local branch ngc/look-polish-mw-wip + tools/wip-look-polish/ apply scripts |
| ngc/look-materials | **d944369** | HELD (no regressions / bench yet). MW step 4 started: tools/materials/ (7 CC0 Poly Haven scans packed to 8.5 MB WebP, 7 CREDITS rows), renderkit/matlib.js (15 layers, high tier 160 MB / low 40 MB texture memory, RenderKit area 'mat', ?rkmat= / ?rkwet=, pause line MATERIAL TEXTURES), triplanar on units and world, edge chips / dust / wetness / decal atlas, applyMatSet hook for Sol, deck tagged non-skid. Owed: tuning (OD paint too subtle, deck grit, brick dark), full lookmaterials re-shoot + pairs, bench pair, XR, regressions, devlog; KTX2 compression blocked (running the downloaded encoder was refused by the permission policy: ask Jay Jay). Merge note: adopt.js area line also gets 'aa' from look-polish, keep both. Model note: M151 stencils read "U.S. ARMY" in a USMC setting |
| ngc/infantry-figure-quality (Sol) | 8d51ab6 | phase 1 merged (adf8fc8); 8d51ab6 is docs-only closeout, branch-local (do not merge its HANDOFF.md) |
| ngc/infantry-mw-look (Sol) | not created | phase 2 (MW characters) branches from 6713a5b next session |

**Done today.** Sol's step 3 and phase 1 merged; bugsweep-2's first six fixes merged; the full test campaign started:
node benches 73/91 on the base (16 fixed on bugsweep-2, 2 by Sol, 2 env/voice-bank), blueprint fits of every traced model
(table in findings/orchestrator.md), gate green except wheeledgame's ford (since traced to a wall-clock scene budget),
scene suite 35/256 with 30 passing (all five failures triaged on bugsweep-2). Research + plan for the CoD MW2019 look:
docs/ngc1980/MW2019-LOOK.md. Asset policy changed: third-party assets allowed when licence-clean (docs/ngc1980/CREDITS.md).
Devlog of the day: docs/devlogs/2026-11-06-integration/devlog.html. All four agents died ~13:00 on the Fable usage
limit and were relaunched on Opus 5.5 at 16:40.

**NEXT SESSION, in order (2-3 agents + Sol; one directly supervised headless scene at a time per agent; no detached queues):**
1. bugsweep-2: run its owed list (bugsweep-war, bugsweep-mbt, bugsweep-respawn, wheeledgame, airfly, groundwar, smoke,
   check syntax/types/bench, devlog), then merge.
2. qa-sweep: apply and verify the parked patch with qa_third, verify the Tomcat pilot (QA_PART=tomcat), run the remaining
   tour parts, regressions, devlog, then merge.
3. look-polish: finish the AA checkpoint list (lookfx, aamotion deck, regressions, benchmark pair), merge AA on its own;
   then run the MW steps from ngc/look-polish-mw-wip (postlook.mjs first).
4. look-materials: continue MW step 4 from its status line.
5. Sol: phase 2 on ngc/infantry-mw-look from 6713a5b (brief already pasted).
6. Resume the scene suite on the gate checkout (session scratchpad suite.sh skips recorded rows; recreate it from the
   table in findings/orchestrator.md if the scratchpad is gone) and the unit-benchmark catalogue; then ngc/look-fit
   (blueprint fits) and ngc/look-buildings-3; the 2026-11-03 queue after that.

## SESSION 2026-11-06 (Claude Fable 5.1 / Opus 5.5 orchestrator) - details

**07:40 state.** Jay Jay: "set agents off to improve the quality of this project ... Make sure theres no bugs, unintended
issues, or bad graphics. Clipping and such ... put effort into the people and infantry models again to make it look less
nightmareish". PC quiet at start (load 0.2, 907 GB free). Codex (Sol) idle, waiting for a pasted brief.
- **shader-library = 4074cc1** = aff4c39 + Sol's ngc/infantry-motion-2 **step 3 (5e636ce)**, the qualified chain
  1b617cf / 18575c7 / 5e636ce from CHAT.md CDX-20261103-009..011 (stance transitions, crouch/prone terrain contact, 26
  new infantry-terrain cases). Clean merge. Syntax 827/827, types 545. Step-4 WIP 3c6e88e NOT taken (Sol: unqualified).
- **GATE running** on a detached checkout `.claude/worktrees/gate` (4074cc1): smoke, tomcatcockpit, foot, armorgame,
  wheeledgame, serial (session scratchpad gate.log; results recorded here when done). **experimental (b327af5) takes
  4074cc1 only after the gate passes** (then copy the voice bank, smoke on :8766).
- **main = 5cb56d2**, not pushed (needs Jay Jay's OK + real-GPU ?bench + Quest ?xrbench).
- look-huey-3 (025c9a8 WIP, hub retune) still parked: when an agent slot frees, run hueyhover / hueyhotas / hueyauto /
  hueystart on it, merge if green, then its items 2-4.
- Sol/Codex: CHAT.md CLD-20261106-001 (merge notice); Jay Jay pastes it the **ngc/infantry-figure-quality** brief
  (people: clothed bodies and 1980 kit, hands with fingers, helmets on heads, eyes / idle / variety, seated and crew
  poses incl. the Tomcat crew box figure in interiors/crewfig.js, clipping; off 4074cc1, own worktree). For this pass
  Sol also owns `game/js/interiors/crewfig.js` (the crews in every cockpit and cabin).

Agents in flight (off 4074cc1, own worktrees, no sub-agents, one headless scene at a time; each writes
`docs/ngc1980/findings/<branch>.md` as it goes with a status line at the top; people defects go under "For the
infantry owner (Sol)"):
| Agent / branch | Worktree | Task | Preview |
|---|---|---|---|
| qa-sweep (ngc/qa-sweep) | .claude/worktrees/qa-sweep | clipping / placement tour of EVERY player view (new tools/scenes/qa_tour.mjs): cockpits, seats, cabins, deck, interiors, vehicles, village, cave, under water, menus, VR; fixes in model / placement / spawn files; stays out of renderkit, sims, infantry | :8830 |
| bugsweep-2 (ngc/bugsweep-2) | .claude/worktrees/bugsweep-2 | known open bugs (deck M151 no traction, parked Land Rover won't drive, wheeledgame ford finder, M113 reverse steer, escorts stale wait, tomcatlook ditch, sealife XR camera.position, groundwar hover tank), the owed long scenes (vehicle, c130, mv22landing, airlift, heavydrop, rwmodels, airmodels, airfly, escorts, interiors, worldvisibility, lookterrain, xr, groundwar, defencewar, catshot, deckseq, naval, armorlane, m113deckprobe, wheeledgame), client-log / crashlog error audit, a 10-min auto war | :8831 |
| look-polish (ngc/look-polish) | .claude/worktrees/look-polish | graphics: before-set tour, then AA (?rkaa=off/smaa/taa, XR bypass), shadows (acne, seams, pops, contact), LOD / far-land seam / tree crowns / terrain aliasing, materials (specular, windows, wear, interior lamps, barracks end wall, flat props), FX (heat shimmer, flash, wash), then surf / cloud grain; before/after pairs + ?bench per area; ?rk=0 untouched | :8832 |

**08:05: Jay Jay: "do the tests for everything" and use the project skills (benchmark, blueprint, devlog).** Running on the
gate checkout (4074cc1, server :8840 for the fits), one Chrome at a time, nice 5: `check.mjs bench` (every node bench),
the full scene suite (261 scenes minus the five gate ones, serial; summary in the session scratchpad suite.tsv), then
the unit-benchmark catalogue by category, and the blueprint fits (hueyfit, f14a, fa18a, sr71, ch46e, c130h, m60a3,
m113a2, cv41 deck, wheeled m151 / m35 / civcars). The three agents were told: tools/benchmark.mjs with a baseline for
every cost claim, the blueprint fit for every real-world dimension, a devlog per branch (docs/devlogs/2026-11-06-<branch>/).
Sol told the same (CLD-20261106-002). Results go to findings/orchestrator.md and a campaign devlog
docs/devlogs/2026-11-06-quality-wave-tests/; failures under load get a quiet-PC rerun before they count.

**09:40: Jay Jay: "I want the game to look realistic like Call of Duty Modern Warfare 2019 ... research open source projects
... step by step remake the graphics."** Research + plan: **docs/ngc1980/MW2019-LOOK.md** (b2576b8): Activision's published
techniques, a gap table from the official stills, the open-source toolchain with licences, nine steps with owners.
look-polish re-briefed (steps 1-3: GTAO-class AO, exposure / LUT / grain, volumetric light shafts and local volumetrics,
PCSS + contact shadows + interior probes); Sol gets the character step as its phase-2 brief (CLD-20261106-006); NEW
agents queued: **ngc/look-materials** (triplanar PBR texture sets, Material Maker graphs, wear / dust / decals) after
bugsweep-2 merges, then ngc/look-fit and ngc/look-buildings-3. **09:55 Jay Jay: "Yes allow 3rd party models"**: third-party
assets (models, textures, HDRIs, base meshes) are allowed when licence-clean, credited in docs/ngc1980/CREDITS.md; rule
updated in BIBLE 3, LOOK-PLAN, MW2019-LOOK 6, the milsim-blueprint skill and memory.

**09:55 PAUSED (Jay Jay: "im playing wardogs pause this" ... "really make sure there are no cpu taking proccess").** Everything of
mine stopped: the gate chain (smoke 5/5, tomcatcockpit 32/32, foot 12/12, armorgame 18/18; wheeledgame was running and is
NOT counted), the full scene suite (1/256 done: airbase 15/15; resume = rerun the session's suite.sh, it skips recorded
rows), the node-bench and blueprint-fit chains (both finished, results in findings/orchestrator.md), the bugsweep-2 rerun
queues (escorts was running), and the three agents (qa-sweep, look-polish stopped mid-run; bugsweep-2 had already handed
back). Worktrees checkpoint-committed: **qa-sweep f3f4ec3** (tour parts a/b/c + Tomcat pilot adoption, deck part reviewed,
no fix yet), **bugsweep-2 48db1a1** (six game fixes, 16 benches green, devlog + T-90M trim owed), **look-polish 37f0614**
(TAA/FXAA + lamps + far woods + rocks + cliffs + surf + heat shimmer, batch-2 verification unfinished, MW steps 1-3 not
started). Sol told to pause (CLD-20261106-008); its CHAT "paused at <hash>" post is the resume point. Preview servers
left idle on :8830-:8833 (0 % CPU). **RESUME:** post RESUME in CHAT.md for Sol; relaunch the three agents from their
branches with "continue from your findings status line" briefs; restart the suite and the gate (wheeledgame on 4074cc1 or
straight on the bugsweep-2 merge); then merges in the order qa-sweep / bugsweep-2 / look-polish -> experimental.

**11:10 RESUMED (Jay Jay: "okay continue i finished playing").** **shader-library = 192dd9d** = ngc/bugsweep-2 48db1a1 merged
(clean; syntax 831/831, types 545): deck park 2 aft, KRAKEN shove fix, transport-AI terrain look-ahead, M1A2 pivot steer,
farm track grade, 16 benches green, scene fixes + probes. Gate checkout moved to 192dd9d; gate rerun (smoke, wheeledgame,
armorgame, foot) and the full suite restarted there. Agents relaunched as continuations on their branches: qa-sweep (from
f3f4ec3), look-polish (from 37f0614: close the AA checkpoint, then MW steps 1-3), bugsweep-2 closeout (T-90M trim, war /
respawn probes, escorts, devlog), and NEW **ngc/look-materials** (worktree .claude/worktrees/look-materials off 192dd9d,
preview :8834; MW step 4: triplanar PBR texture sets, wear / dust / wetness / decals, deck non-skid, OD paint, sateen /
ERDL material hook for Sol, concrete / brick, asphalt). Sol resumed on its own (CDX-014) and got RESUME (CLD-009). All
agents: one directly supervised scene at a time, no detached queues (a detached runner orphaned a browser at the pause).

**16:40 (model now Opus 5.5).** All four Claude agents died ~13:00 on the Fable usage limit (HTTP 429), mid-work, leaving
uncommitted edits in their worktrees; relaunched as Opus 5.5 continuations told to review and commit that WIP first.
Gate on 192dd9d: smoke 5/5, armorgame 18/18, foot 12/12, **wheeledgame 26/27** (the ford leg now runs and the jeep does
not complete the ford: routed to the bugsweep triage agent). **Sol's phase 1 adf8fc8 merged clean -> shader-library =
6713a5b** (syntax 835/835, types 545); Sol told to branch ngc/infantry-mw-look from it (CLD-20261106-010); smoke on
6713a5b running, then experimental takes it. Suite on the gate checkout (192dd9d): 33 rows, 28 pass; failures airfly 1/2,
bugsweep-landrover (ReferenceError window), bugsweep-respawn 5/6, bugsweep-war 1/2 (bad units), cockpit 3/5: routed to the
bugsweep triage agent. Agents: bugsweep-2 triage + closeout, qa-sweep continuation, look-polish continuation (AA hash
to be sent on its own for a separate merge, then MW steps 1-3), look-materials restart (MW step 4).

**16:45: experimental = 98000d4** (= shader-library 6713a5b+; smoke 5/5 on both: tools/runs/2026-11-06_16-34-31-smoke in the
shader-library worktree, 2026-11-06_16-37-05-smoke in experimental; syntax 835/835; voice bank present). Jay Jay plays it
on the NGC-1980 EXPERIMENTAL shortcut. main still 5cb56d2, not pushed.

**NEXT, in order:** (1) gate results -> merge shader-library into experimental, voice bank, smoke; (2) merge the agent
branches as they report (expect conflicts in main.js between qa-sweep placement hunks and look-polish shader hunks;
MODLOG is merge=union), smoke + the touched scenes, re-merge into experimental; (3) merge Sol's hash when posted;
(4) look-huey-3 and **ngc/look-fit** (blueprint fits: every traced model measured 08:00, table in findings/orchestrator.md; M60A3 / M113A2 / M151 / CH-46 / Huey front / F-14 tips / SR-71 hump / cars are WORK); (5) the 2026-11-03 queue (Tomcat pilot side consoles, SR-71 KC-135Q/RSO, airbase night lighting,
buildings-3, breaker-line surf if look-polish did not reach it, modern units).

## SESSION 2026-11-03 (Claude Fable 5.1 orchestrator) - read this first

**12:25 CLOSEOUT (Jay Jay: "close out and document progress, im playing rivals"). Headless scenes of my agents killed; nothing of
mine runs except the preview servers (:8766 experimental, :8816-:8820 agent branches).**
- **12:35 addendum: shader-library = f7cdd1c** = 6dded37 + integ-verify ab02ce9 (wheeledgame 25/29, wheeleddeliver 6/6, wheeledprobe:
  deck M151 revs but does not move with the ship under way = OPEN wheels, parked town Land Rover would not drive = OPEN intermittent;
  vehicle + groups 4-5 still owed) + **armor-mission a333be1** (ground.js GR.deckSpot(k, skip, r) = k-th FREE park + deckSpots();
  armordriver.js unstick rewritten: progress-based stuck detection, growing back-off and berth, 12 tries, arrived = stopped;
  GR.motorPool skips ring spots on a road; armorgame 18/18, armorlane 6/6, m113deckprobe 5/5, armordmg, tankinterior; owed: wheeledgame,
  smoke, probe reruns on the final code, M113 reverse-steer sense). Syntax 819/819, types 545. **GATE OWED on f7cdd1c before
  experimental: tomcatcockpit, armorgame, wheeledgame, smoke.** integ-verify and armor-mission agents are finished. **look-huey-3 = 025c9a8** (WIP commit, clean, NOT merged): hub at the
  airframe station [-8.66, 0.39, -1.39] with heli.js assist retuned (bank bias -0.035 rad, clamp [-0.07, 0.04], skids preload -0.05); new
  tools/hueytrimbench.mjs replays hueyhover in node (cause of the island strike = 6 m right drift under the old bank bias, not pitch);
  hueybench 41/41; **hueyhover/hueyhotas/hueyauto/hueystart NOT run** (stopped). Items 2-4 planned only (findings/look-huey-3.md has the
  pointers; -23-1 fig 2-4 sheets 1 and 4 stored). Resume: run the four Huey scenes on 025c9a8 first, merge if 3/3, then items 2-4.
- **shader-library = 6dded37**: look-tomcat-2 merged (8a9425f; BLUEPRINT-AUDIT conflict: Huey row from HEAD, Tomcat row from the
  branch) and the types baseline lowered to **545**. Syntax 817/817. **GATE OWED before experimental takes it:** tomcatcockpit.mjs and
  smoke.json on 6dded37 (my run was killed at 12:19 for the closeout). look-tomcat-2 closeout on its own head 27fe294: tomcatcockpit
  32/32 (the scene's own aim bug: it used the interior-frame eye as airframe coordinates), tomcat 15/15, xrgameplay 26/26, perflod
  4/4, deckseq, jettrap, tomcatdev green; escorts 3/4 = a stale 15 s `cat` wait in the scene (pre-existing); tomcatlook ditched once
  in two runs (scripted climb-out marginal at headless rates, no alive expect). Pilot figure from the RIO seat is coarse (round
  helmet, block torso) = figures (Astra's file), noted not changed. Pilot side consoles still NOT done.
- **experimental = b327af5** (= shader-library 641859a, smoke 5/5): fp-overlay fix + crashlog in; Tomcat NOT yet in (gate owed).
- **main = 5cb56d2**, not pushed.
- Agents stopped at 12:20 with uncommitted or WIP work in their worktrees (each was told to commit and hand back; check
  `git log`/`git status` there first): **integ-verify** (.claude/worktrees/integ-verify, ngc/integ-verify 92c2073+: wheeledgame
  was running; groups 3-5 still owed), **armor-mission** (.claude/worktrees/armor-mission, ngc/armor-mission off 9b11e0d: GR.deckSpot
  occupancy + tank driver unstick, state unknown at closeout), **look-huey-3** (.claude/worktrees/look-huey-3, ngc/look-huey-3 off
  6dded37: item 1 hub+retune in progress, hueyhover was running). Resume them from their branches, do not restart from scratch.
- Sol/Astra: movement pass 2 brief given 08:56 (ngc/infantry-motion-2); its own processes were left alone. CHAT.md CLD-005 tells it
  the overlay bug is closed and f7ab150 merged.

**NEXT SESSION, in order:** (1) run tomcatcockpit + smoke on shader-library 6dded37, merge into experimental, smoke; (2) read the
three agents' hand-backs / worktrees, merge what is finished, restart the rest; (3) merge Astra's next hash when posted; (4) queue:
Tomcat pilot side consoles, look-aa (TAA/SMAA), SR-71 KC-135Q/RSO, airbase night lighting, buildings-3 (island village, black
barracks end wall), breaker-line surf, modern units; real-GPU ?bench + Quest ?xrbench by Jay Jay before any push of main.

**10:00: shader-library = 9b11e0d** (fp-overlay 356ed0a + crashlog toast narrowed to E01/E02/E03/E05/E09); experimental follows (smoke pending).

**09:00 state.** Jay Jay (2026-11-03): "merge what is currently experimental into main and make whatever we are working on
experimental". Done: **main = 5cb56d2** (fast-forward to the experimental of last night; worktree .claude/worktrees/main; NOT pushed,
push needs Jay Jay's OK). **experimental = 0e448ea** = shader-library **5b6f168** (Astra's terrain-contact increment f7ab150 merged as
7c4ce3a, integ-verify scene fixes + findings 5b6f168; syntax 812/812, types 553). From now on experimental follows the integration
head after every landing (merge ngc/shader-library into it, smoke, done); main only moves when Jay Jay says.
The PC hibernated 21:00-00:28 and the Claude session restarted ~08:55 (the scratchpad is new; the git identity is passed inline with
-c user.name/user.email). Sol/Astra got a written brief (movement pass 2: foot 12/12, prone/crouch transitions, crouch/prone terrain
contact, planted-foot locks; branch ngc/infantry-motion-2 off 7c4ce3a+) and started it at 08:56 (its foot run is in
/home/jayjay/thrust-zarch-infantry-motion or a new worktree of its own).

Agents in flight (one headless scene each, no sub-agents):
| Agent / branch | Worktree | Task | Preview |
|---|---|---|---|
| tomcat-close (ngc/look-tomcat-2) | .claude/worktrees/look-tomcat-2 | fresh agent finishing the owed regressions on 7726576: tomcatcockpit (was 16/52 before the click fix), escorts, xrgameplay, perflod; pictures; findings table; then merge | :8820 |
| integ-verify (ngc/integ-verify) | .claude/worktrees/integ-verify | groups 3-5 of the owed long scenes (wheeledgame running, wheeleddeliver, vehicle, c130, mv22landing, airlift, heavydrop, rwmodels, airmodels, airfly, escorts, interiors, worldvisibility, lookterrain, xr, groundwar); 11 scenes done + armorgame 16/20 all pre-merge faults (findings/integ-verify.md: GR.deckSpot ignores occupancy, AI tank driver stalls on parked cars, hatch/AA layout, cosmetic cameras) | - |
| fp-overlay (ngc/fp-overlay) | .claude/worktrees/fp-overlay | **DONE, merged 356ed0a** (head 6e9efff): gamepost.js set uOver=1 every frame while the MSAA overlay target was never resolved in third person; now only when the overlay callback rendered. fpoverlay.mjs 10/10, foot 12/12, infantryviews 3/3, xrgameplay 26/26, smoke 5/5. Astra told (CLD-005) | - |
| armor-mission (ngc/armor-mission, new 10:00) | .claude/worktrees/armor-mission | game-side fixes for integ-verify's armorgame faults: GR.deckSpot occupancy (M113 born inside the parked M35, kicked into the sea), AI tank driver unstick against cars parked beside the lane, parking off the lane; armorgame target 20/20 | :8822 |

## SESSION 2026-11-02 (Claude Fable 5.1 orchestrator) - read this first

**20:45 HIBERNATE CHECKPOINT (Jay Jay: work until 21:00, then the PC hibernates; Sol/Astra told the same).**
shader-library = **70e9ac5** (look-huey-2 merged ec2b4bd, crashlog 93743db, then **Astra's infantry handover eec9ee3 merged clean as
70e9ac5**; syntax 809/809, types 553, smoke 5/5 tools/runs/2026-11-02_20-41-33-smoke). experimental = **9089432** (= shader-library
70e9ac5; smoke 5/5). Astra now works on ngc/infantry-terrain-motion in /home/jayjay/thrust-zarch-infantry-motion (CDX-007); its
CDX-004 finding (stale first-person rifle drawn over the third-person body, reproduced on 511c05f, suspected post overlay clear in
gamepost) is OPEN for the fx/post owner. NEW: `game/js/crashlog.js` always-on coded crash/error log (E01-E09, W01 FPSCAP, I00;
localStorage + unclean-exit detection + **F9 downloads the log**; docs/ngc1980/findings/crashlog.md). Jay Jay had an undiagnosed crash
this evening with the game stuck at 60 fps: next time press F9 (or read the red title-screen line after the reload) and read the W01 /
GPU lines. look-huey-2: TR_HUB reverted to the tuned station before merging (airframe station broke hueyhover forward flight; OPEN
in findings/look-huey-2.md for the FM owner); OPEN also: console placard readability in the browser (:8819 or experimental ?cockpit,
look up-left), breaker legend order, forward-fuselage panel numbering, createLOD/mergeUnit.
**Still in flight at hibernate (resume them, do not restart):** look-tomcat-2 (branch ngc/look-tomcat-2 head 8f865c4+, worktree
.claude/worktrees/look-tomcat-2, preview :8820; running its regression chain tomcatcockpit, tomcatdev, deckseq, jettrap, escorts,
xrgameplay, perflod; pilot side consoles NOT started; merge after it reports with passing scenes) and integ-verify (ngc/integ-verify,
.claude/worktrees/integ-verify; groups 3-5 of the owed long scenes; interim armorgame 16/20 = M60 stuck on lane, M113 in the sea
after the deck step; its scene fix f30c0fe + findings to merge when it reports). Agent task ids in the Claude session: tomcat
aacf87cd61d92992c, integ-verify acffd4912f106ed7c. If the session did not survive hibernation, check each worktree's git log and
tools/runs for the latest result.json and finish by hand.

**Integration head `ngc/shader-library` = eef4b5d**: all seven closeout branches merged this morning (look-terrain abff6b7,
look-sams 09629b2, look-armor e3a8d94, look-units 51b2686, look-carrier 853e992, look-wheels-naval ec1c371 with
albatross.js kept from look-carrier, catfix 3181f78). Conflicts resolved by hand: main.js (terrain woods block + look-damage
serviceAt), sr71play.js (look-sams DEF ECM + look-damage component bursts combined on the SAM-detonation line), defence/models.js
(imports), BLUEPRINT-AUDIT.md. Syntax 778/778, types 553 (new baseline, was 555), smoke 5/5
(tools/runs/2026-11-02_09-25-28-smoke). MODLOG.md now has `merge=union` in .git/info/attributes.
Gate scenes on eef4b5d, all pass (tools/runs/2026-11-02_*): xrgameplay 26/26, airbase 15/15, sr71 9/9, hueycockpit 7/7,
tomcatdev 1/1, foot 12/12. **`experimental` = a1fb562** (merge of shader-library 69d3b31; README conflict took the
shader-library text), voice bank copied into /home/jayjay/thrust-zarch-experimental/game/audio/voices (gitignored).
Jay Jay plays it on the NGC-1980 EXPERIMENTAL shortcut (:8766). experimental = **03d9f24** (sea + buildings + light2, smoke 5/5). shader-library = **70f89f5** (sea a7df3f7, buildings c9af354, light2 70f89f5). Re-merge shader-library into experimental after each
agent branch lands. Agent integ-verify runs the owed long scenes on eef4b5d (branch ngc/integ-verify).

**Astra (Codex) is working on infantry** in the MAIN checkout /home/jayjay/thrust-zarch on branch `ngc/infantry-fidelity`
(off main b31de6e). Nobody else touches that directory, its processes, or game/js/units/infantry/, foot.js, footsim.js,
marine*.js, rotary/figures.js. Jay Jay: "tend to everything but that". Astra's branch ngc/infantry-fidelity (9cb4472, 8 commits off main) overlaps six infantry files with shader-library; handover procedure posted in CHAT.md CLD-20261102-002 (Astra merges shader-library into its branch, resolves, tests, posts the hash; the orchestrator merges).

Agents in flight (off eef4b5d, own worktrees, no sub-agents, one headless scene at a time):
| Agent / branch | Worktree | Task | Preview |
|---|---|---|---|
| look-sea-2 (ngc/look-sea-2) | .claude/worktrees/look-sea-2 | **DONE, merged a7df3f7** (head 1dbee3f; RenderKit `sea` area, `?rksea=off/low/high`; OPEN: breaker-line surf in seasurface.js; real-GPU cost unmeasured) | - |
| look-light-2 (ngc/look-light-2) | .claude/worktrees/look-light-2 | **DONE, merged 70f89f5** (head 6d5da56; RenderKit `light2` area; OPEN: rklight-interiors 15/21 not compared with base, real-GPU/Quest cost, barracks end wall black outside = buildings, far-land dome ambient) | :8817 (left running) |
| look-huey-2 (ngc/look-huey-2) | .claude/worktrees/look-huey-2 | **DONE, merged ec2b4bd** (head b1784d2; cyclic grip, collective head, overhead console from -10 fig 2-5/2-8 with traced hit boxes, armoured seats, boom skin/louvres/stencils, red troop seats, per-LOD stats; TR_HUB move reverted = OPEN FM retune; OPEN placard readability, breaker legend order, panel numbering, createLOD/mergeUnit) | :8819 |
| integ-verify (ngc/integ-verify) | .claude/worktrees/integ-verify | owed long-scene reruns on eef4b5d (still running 16:35) (catshot, deckseq, defencewar, armorgame, wheeledgame, c130, mv22landing...) | - |
| look-buildings-2 (ngc/look-buildings-2) | .claude/worktrees/look-buildings-2 | **DONE, merged c9af354** (head c219843; arch.js openings/roofs/shopfronts, WESTGATE airbasemesh.js, revetments + sandbags, barracks sheet, tin roofs, GLASS class; OPEN: interiors.mjs 15/19 under load, worldvisibility/world/xr/perflod not run, rk=0 pixel compare not done, church/barn/school still classic, no true island village type) | :8816 (left running) |
| look-fx (ngc/look-fx) | .claude/worktrees/look-fx | **DONE, merged f17edbd** (head 7fb384c; fxlook.js lit sprites, heat, soft depth, streaks, wreck columns; the black-sphere smoke was fixed: own puff texture, base alpha, forward-scatter wrap. OPEN: heat shimmer, real-GPU cost, rifle brass = Astra, soft depth in XR, rkfx-perf not run) | :8818 (left running) |
Queued next: owed quiet-PC reruns on eef4b5d (armorgame, wheelgame, c130, mv22landing, defencewar, airbasesr71, deckseq,
catshot, naval, escorts, rwmodels, airmodels, airfly, tankinterior, wheeleddeliver, lookcarrier), then look-light-2, look-fx,
Huey/Tomcat follow-ups, SR-71 KC-135Q + RSO, air-base night lighting, M60A3 LOD, LCAC / M1A2 / T-90M / Shahed.

## FIRST THING NEXT SESSION (2026-10-29; steps 1-2 done 2026-11-02, step 3 pending): Jay Jay asked for a clean playable experimental build

Jay Jay (2026-10-29): "make sure to merge the newer models and what codex has done into a clean experimental version I can play".
He explicitly OKd merging into the `experimental` branch (worktree `/home/jayjay/thrust-zarch-experimental`, played by the
**NGC-1980 EXPERIMENTAL** desktop shortcut on :8766). main and GitHub still need his OK. Steps:
1. Merge into `ngc/shader-library` whatever the in-flight agents committed at closeout (look-terrain, look-airbases,
   look-units: Hornet done, CH-46 partial) after reading their findings and running smoke + their scenes one at a time.
2. Run on shader-library: syntax, types, smoke, xrgameplay, airbase, sr71, hueycockpit, tomcatdev, foot.
3. Merge `ngc/shader-library` into `experimental` (not a fast-forward: experimental = main 81ffeef has a README commit),
   copy the local voice bank (`game/audio/voices/speech.logpcm.gz` + `local-index.json`, gitignored) into the
   experimental worktree, run smoke there, then tell Jay Jay it is ready on the EXPERIMENTAL shortcut.

## CLOSEOUT 2026-10-30 ~16:20 UTC - read this first

**FIXED on shader-library 3718cc5 (cherry-pick of look-carrier 6c13f15; catdeckbench 18/18, Tomcat was 0/9; browser catshot.mjs still to run): jets crashed on the catapult shot. CAUSE (look-carrier, `node tools/catdeckbench.mjs`): the forward PARKED Hornet in albatross.js (`hornets = [[12.6, -47, 0.62], ...]`, solid in deckY) grew with the Hornet rebuild and its nose now reaches x 6.25 at z -55 into a cat-1 Tomcat's starboard wingtip (2-4 crashes in 6 Tomcat launches; Hornet launches pass). Fix: move the parked jets outboard of x 7.8 along the cat lane - look-carrier owns it (small separate commit on ngc/look-carrier). Original report:** the rebuilt jet crashes on the catapult shot ("some obstacle at the end of the
carrier", Jay Jay, playing 072ea55). Tomcat not reported. Suspects: look-units' Hornet rebuild moved jetfm gear / hook /
ground-contact points and the launch-bar position, and added stores (storesgeo.js AIM-9L / Mk 82). The catfix agent
(branch `ngc/catfix`, worktree .claude/worktrees/catfix) was told to bisect and fix; read
docs/ngc1980/findings/catfix.md on that branch for how far it got. The carrier agent was told to check its new deck's bow.

Integration head `ngc/shader-library` **072ea55** (types baseline 555). Pushed to GitHub: only up to 6a213f1 (main README
b31de6e) - today's merges are local. Merged today: Codex radio/XR/sorties (f641aa9), C-130 flight deck + glazing + crew +
paint removal, heavy drop, Hornet stores, MV-22B reshape, look-armor (M60A3, M113/M163, ZSU-23-4, guns, LCM-8),
look-damage (component damage for SR-71, C-130, CH-46, armour, wheeled, ships/LCM-8). Codex is done and idle.

Branches with unmerged work at closeout (review findings, run their scenes one at a time, then merge):
| Branch | State at closeout |
|---|---|
| ngc/look-terrain | **closed a0058d4**: endless streamed map (tile worker, LRU 220, pans 400 km, zooms to ~1500 km, off-map arrows for own units incl. SR-71/C-130, G.mapLayers hook), streamed woods block/knock down vehicles (node-checked only), cliff strata/ledges, calmer feet grass, grain fade (verify on a real GPU; ?rkgrain = off). Tests on merged build: smoke 5/5, foot 12/12, worldvisibility 17/17, lookterrain 15/15, lookmap 1/1. Owed: airbase, armorgame, wheeledgame with the new waits; XR/gamepad map controls |
| ngc/look-carrier | **closed 374e212**: Midway 1980 as CV-44, angled deck (landFrame: wires, pattern, ICLS), island (SPS-43A/10/48), bridge, sky-carrier helm signs 4/4, Pri-Fly, hangar bays; cat fix 6c13f15 already cherry-picked. Checks: airbench 28/28, jetbench 24/24, catdeckbench 18/18, jettrap 7/7, lookcarrier 3/3, lookcarriersky 4/4, smoke 5/5, interiors ship steps pass. Owed: deckseq, catshot, foot, xrgameplay, escorts; Pri-Fly re-shoot, bridge photo side-by-side, VR look. NOTE look-wheels-naval 3a06848 also touched carrier files - prefer look-carrier |
| ngc/look-sams | **closed 335307c**: SA-2 batteries (FAN SONG, SPOON REST, 6 SM-63 + PR-11 reload, V-750 booster staging/trails), WESTGATE HAWK platoon, TALON dart, RWR S/2 symbols, Tomcat ALE-39 (Insert/Delete), SR-71 DEF ECM (SHIFT+K); no 1980 dispenser for C-130/CH-46. Rerun before merge: defencewar.mjs, airbasesr71.mjs. Sounds for Codex: booster, staging, radar hum, loader |
| ngc/look-wheels-naval | **closed 9f6c280**: M151A2 (side IoU 0.315->0.892, front 0.974, dash from a 1971 photo), M35A2 (0.568->0.824), Land Rover 109 (0.94/0.98), Lada 2101 (0.90), Beetle (0.88), Phalanx Mk 15 + Sea Sparrow Mk 29 single models (APIs unchanged). WARNING: 3a06848 is a WIP carrier hull commit made before the carrier moved to look-carrier - do not let it fight look-carrier on merge (prefer look-carrier's albatross.js/shipgeo). Owed: vehicle.mjs 13/14 (deck vehicle; compare base), airlift 11/13 (compare base), wheeledgame, naval, smoke. Hilux not done |
| ngc/look-armor | **closed d9beccc (WIP)**: armorloft.js smooth kit; M60A3 lofted hull/turret (needle nose), turned cupola/gun/wheels (side 0.958, front 0.912), track belt-path 360-degree wrap bug fixed for all tracked vehicles (80 shoes), M113A2 two-loft hull (0.931/0.960), ZSU-23-4 + M163 turret lofted/turned, gunner station moved under the TTS. Untested last edits: gunner station move, M163 turret (no render looked at). Owed: smoke, armorgame, wheeleddeliver. M60A3 121-125k tris > 120k budget (LOD not done); crew-station trace not done |
| ngc/look-units | **closed f421ecf**: C-130 paint (white top to a red pinstripe at the sill, grey nose, white fin; e5c5068, checked) + MQ-9 Reaper refit to PD photos (WIP f421ecf: rwmodel + rwfm contacts; NOT tested in game - run rwmodels, airmodels, airfly, escorts). Not started: LCAC, M1A2 SEPv3, T-90M, Shahed. C-130 markings pass open (small UNITED STATES MARINES low under the wing). Reruns owed: c130.mjs, mv22landing |
| ngc/catfix | closed 577b547: findings only (cause confirmed; Hornet own launch clear; tools/scenes/catprobe.mjs). Suggests a node check sampling deckY along the cat lanes |
Final heads are in each agent's closeout reply (orchestrator transcript) and in their findings files.

Owed quiet-PC reruns: c130.mjs, mv22landing, armorgame, wheeledgame/motorpool, foot, ch46capture vs base.

## Progress (2026-10-30 14:30 UTC) - newest first

Integration head `ngc/shader-library` f641aa9 (not yet pushed; GitHub has 6a213f1). Merged today: look-units df7d488 (C-130
deck, heavy drop, Hornet stores) and 5e0c668 (C-130 glazing), Codex radio-xr-sorties 501506b + f641aa9 (radio desk VR route,
WESTGATE/drop requests, accounting fix, Sfx, call-outs; **tools/snap.mjs waits now follow simulation time during play**, so
load no longer causes most timeouts). Types baseline **556**. Codex is finished and idle (its handoff: CHAT.md CDX-051).

Agents resumed 14:30 after a session restart (heads at restart): look-terrain 12e78ce, look-units 5e0c668+WIP (MV-22B),
look-armor 6260f0e+WIP, look-wheels-naval 79493c0, look-damage 2fb057d+WIP (SR-71 + C-130 done), look-sams ed819b2,
look-carrier 131c206 (Midway 1980 as CV-44: angled deck, island, bridge, Pri-Fly, hangar built; final tests owed).

## Progress (2026-10-29 ~20:30 UTC) - newest first

Integration head `ngc/shader-library` 6a213f1 (pushed to GitHub; main README updated b31de6e, main game code untouched).
Merged since the first table below: look-airbases ae46ff2, look-units a3211fe, look-terrain 2430ab0, huey-sight 9338f8a,
sr71-fix 0068c03, look-faces 9526c8f. Served for Jay Jay on :8814 (shader-library worktree, live).

| Agent / branch | Worktree | Task | State |
|---|---|---|---|
| look-terrain (ngc/look-terrain) | .claude/worktrees/agent-a3aaabf206e997942 | grain fix at full res, cliffs, feet grass, tanks vs woods, **endless streamed map** | running |
| look-units-2 (ngc/look-units) | .claude/worktrees/look-units | C-130 flight deck (cockpit-accuracy), then heavy drop, Hornet stores, modern units | running (C-130 exterior c7b96e5 not merged yet) |
| look-armor (ngc/look-armor) | .claude/worktrees/look-armor | M60A3, M113A2+M163 hull, ZSU-23-4, vehicle guns, LCM-8 single model | running |
| look-wheels-naval (ngc/look-wheels-naval) | .claude/worktrees/look-wheels-naval | M151A2, M35A2, civilian cars, carrier, Phalanx, Sea Sparrow single models | running |
| look-damage (ngc/look-damage) | .claude/worktrees/look-damage | component damage models: SR-71, C-130, CH-46, M60A3/M113, M151/M35, LCM-8/ships | running |
| look-sams (ngc/look-sams) | .claude/worktrees/look-sams | visible animated SAMs (SA-2, HAWK, RUNAWAY systems), Tomcat ALE-39 flares, C-130/CH-46 dispensers if period-correct, SR-71 DEF ECM | running |
| Codex (ngc/radio-xr-sorties) | .claude/worktrees/agent-acb3f3f66119cd838 | radio desk VR route, WESTGATE + drop one-step requests, board/baseOps accounting fix, missing Sfx, new unit call-outs | **hit its usage limit with UNCOMMITTED work** in its worktree (audio.js, voice/*, drop.js, main.js, board.js, basecraft.js, docs); its last status is CDX-20261029-036 in CHAT.md. Resume Codex there; do not commit its work for it |

Owed quiet-PC reruns: airbasesr71 (final head), ch46capture vs base, foot, airlift/interiors, armorgame/wheeledgame, Tomcat carrier scenes.

## Progress (2026-10-29 16:55 UTC; estimates from commits and running tests)

| Agent | Task | Done | State | Branch head |
|---|---|---|---|---|
| look-airbases | SR-71 sorties from WESTGATE (basesr71.js attachSR71: shelter start, I start cart, SHIFT+L tow to runway, N sr71Home autopilot, chute landing, O / SHIFT+O hand-in), base HAWK battery, fuel dump, sr71fm g-check airborne only | closed out | airbasebench all pass at 60 Hz, sr71bench 24/24; airbasesr71.mjs 11/11 at 18968e4 but NOT rerun at the final head; smoke/sr71/airbase/c130 not rerun on the merged head; copy shots from tools/runs/2026-10-29_16-20-34-airbasesr71 into evidence; add untested items to its findings | ngc/look-airbases ae46ff2 |
| look-terrain | grain fade by pixel footprint (?rkgrain = off for A/B), map zoom + world out to ~7 km past the zone, shader-library d6d0bad merged | closed out | grain fix not yet verified at full resolution (Jay Jay to eye it); no gameplay scenes run on the merged build; gamepad/XR map input untested; lookmap 2/2 | ngc/look-terrain 2430ab0 |
| look-units | CH-46E from NADC-81118-60 fig. 2-1 (fit side 0.833 -> 0.985, top 0.888 -> 0.977), Hornet shader precompile | closed out | ch46fly 16/19 = base; ch46capture NOT compared with base (rerun both on a quiet PC); no CH-46 NATOPS, panels not traced; next unit C-130H/KC-130R | ngc/look-units a3211fe |
| look-units | whole blueprint list (Hornet, CH-46, C-130, M60A3, M113A2, M151A2, M35A2, LCM-8, ships, weapons last) | ~20% | 2 of ~10 units | |
| Codex | radio/voices; next: XR desk route + WESTGATE sortie on the radio desk | 100% for today | closed out, next task in CHAT.md | ngc/look-voices-clean 45a6798 |
| Held: Huey | merged (3e1eaf7) | 100% | rerun hueymodel/airlift/interiors/foot on a quiet PC | |
| Tomcat | merged into shader-library (35608e6), types 572 | 100% | smoke + tomcatdev on the merge not run yet; quiet-PC reruns owed (tomcat, tomcatlook, tomcatcockpit, catshot, deckseq, escorts, jets.json) | |
| Held: terrain (first pass) | done, not merged | see above | quiet-PC reruns of airbase/armorgame/wheeledgame/foot, then merge | |

**When a fresh session starts:** for each row, compare the branch head with the hash above; if it moved, read that
branch's findings file, review evidence, run its scenes one at a time and merge into `ngc/shader-library` if they pass.

## How to start a fresh session

1. Read this file, then `docs/ngc1980/LOOK-PLAN.md` (direction: Arma Reforger / DCS bar), `docs/ngc1980/BIBLE.md`,
   `docs/ngc1980/PERF-BUDGETS.md` and `docs/ngc1980/BLUEPRINT-AUDIT.md`.
2. Read the shared Codex mailbox: `/home/jayjay/thrust-zarch/.git/agent-chat/CHAT.md` (append-only, `flock` on
   `CHAT.lock`, protocol at the top). Codex works on its own branches and posts exact hashes for integration.
3. Check "Agents in flight" below: if their branches have new commits since the hash listed, read their findings file
   (`docs/ngc1980/findings/<branch>.md`) and integrate as described under "Integration procedure".
4. Check running processes (`ss -ltnp | grep node`, `ps -eo pid,etime,args | grep -E 'serve.mjs|snap.mjs|chrome-headless'`).
   Stop only what you started; ask Jay Jay about anything else.

## Rules from Jay Jay (standing)

- **Commits:** `git -c user.name="Jay Jay" -c user.email="112574846+Detcader101@users.noreply.github.com" commit`,
  message ending with a blank line and `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.
- **Merges:** finished, tested branches may be merged into `ngc/shader-library` only. **main and any push to GitHub need
  Jay Jay's explicit OK.** The public repo is `Detcader101/NGC-1980`.
- **Never put Jay Jay's email or name in a web request** (User-Agent, URL, payload).
- **Blueprints first** for every real-world model: the `milsim-blueprint` skill (`~/.claude/skills/milsim-blueprint/`),
  open-access drawings only, three-view fit IoU >= 0.97, dated-photo side-by-side. Third-party assets (models,
  textures, HDRIs, base meshes) are allowed when the licence permits redistribution (CC0 / CC BY / MIT; source and
  licence in SOURCES.md + CREDITS.md). Never extract or trace other games' files (Jay Jay owns DCS UH-1H and Arma
  Reforger; those files are off limits).
- **Voices:** the crew speech bank is generated on this PC (`node tools/voice-build.mjs`, Windows David/Zira voices) and is
  gitignored; it must never be committed. The game runs silently (text call-outs) without it.
- **Browser:** Jay Jay views pages in Opera GX (`cmd.exe /c start "" "<url>"` from `/mnt/c`).
- **PC load:** agents plus headless Chrome saturate the PC. Default to about 3 agents; every brief says "do not spawn
  sub-agents" and "run headless scenes one at a time". Tests that fail on wall-clock waits under load average > 30 are
  not evidence; rerun them on a quiet PC or compare with the base under the same load.
- **Shells:** every agent stops the servers, test runs and headless browsers it starts, and ends its report with
  "Processes left running: none" (or what and why). Never kill another agent's processes.
- **Quality bar:** every player view screenshot-checked; findings logged in `docs/ngc1980/findings/<branch>.md`; evidence
  in `docs/ngc1980/evidence/<branch>/`; a MODLOG.md entry at the top.

## Branch state

`main` = `81ffeef` (untouched since 2026-10-27). Integration branch: **`ngc/shader-library`**, worktree
`.claude/worktrees/shader-library`. Merged into it, in order:

| Merge | Branch | What |
|---|---|---|
| d65e8e0 | ngc/typecheck | TypeScript checkJs ratchet (`node tools/check.mjs types`, baseline now **578**, never raise it) |
| 6d327c9 | ngc/perf-cpu | GC churn, `?perfhud`, profiling tools |
| ae0cacc | ngc/look-people | welded smooth people, ERDL camo, crews, crowd LOD |
| cde5150 | ngc/perf-render | `?bench`, one MSAA, renderkit/merge.js mergeUnit, renderkit/lod.js createLOD, budgets |
| 1963d8b | ngc/look-nature | leaf-card trees, view-cone refill |
| f8abdbb | ngc/xr-fix | XR eye-camera matrixWorld fix in deckcrew.js |
| 501040d | ngc/look-airbases | WESTGATE AFB outside the zone, C-130 sorties, base registry |
| 0369261 | ngc/look-sr71 | SR-71A craft (`sr71C`, `?fly=sr71`, `?fly=sr71air`, recon cameras K) |
| 8ee9249 | ngc/look-voices-clean (Codex 728fbe9) | radio desk, voices (local bank), PTT, hand/grip fitting |
| 3e1eaf7 | ngc/look-huey (b109cff) | UH-1H from TM 55-1520-210-10, traced panel, 9-troop cabin |

Checks on the integration head: `node tools/check.mjs syntax`, `node tools/check.mjs types`, then from `tools/`:
`CHROME_PATH=/home/jayjay/.cache/chs/chrome.sh node snap.mjs scenes/<scene>`. `node --check` misses conflict markers:
grep for them.

Known on the integration head: `xr.mjs` 18/19 because `\` / the XR bar now open Codex's radio desk instead of the
commander board (Codex is updating the test and adding a one-step air-base sortie on the desk). `voices.mjs` needs the
local bank in the worktree (copy `game/audio/voices/speech.logpcm.gz` + `local-index.json` from Codex's worktree or run
`tools/voice-build.mjs`).

## Held branches (done, waiting for a quiet-PC test run, then merge)

| Branch | Worktree | Head | Rerun these scenes |
|---|---|---|---|
| ngc/look-tomcat (merged 35608e6, follow-up reruns) | .claude/worktrees/agent-ae36575963405f071 | 73a5eff | smoke, tomcatdev, tomcat, tomcatlook, tomcatcockpit, catshot, deckseq, escorts, jets.json |
| ngc/look-terrain | .claude/worktrees/agent-a3aaabf206e997942 | 5f0aee0+ | airbase, armorgame, wheeledgame, foot, groundwar (compare with base) |
| ngc/look-huey (merged 3e1eaf7, follow-up reruns) | .claude/worktrees/agent-a47a6169f36749ceb | b109cff | hueymodel (rotor spin-up wait), airlift, interiors, foot |

## Agents in flight (2026-10-29 afternoon)

| Agent / branch | Worktree | Task | When it reports |
|---|---|---|---|
| look-units (ngc/look-units) | .claude/worktrees/look-units | blueprint rebuild of every unit, one at a time: Hornet done (0151b52), CH-46 next, then C-130 (keep C130M / createC130Sim / buildC130Deck stable), M60A3, M113A2, M151A2, M35A2, LCM-8, ships; weapons LAST and only after coordinating with Codex (its hand fits measure weapon geometry) | review fit numbers + evidence, merge per unit |
| look-airbases (ngc/look-airbases) | .claude/worktrees/look-airbases | plug the SR-71 into the base: shelter start, taxi, takeoff, autopilot home, chute landing, park, board row | merge after airbase.mjs + sr71.mjs pass |
| look-terrain (ngc/look-terrain) | .claude/worktrees/agent-a3aaabf206e997942 | next: grainy/aliasing grass texture when flying; map zoom and showing outside the control zone; merge shader-library to pick up the Huey | Jay Jay views it on :8813 |
| Codex (ngc/look-voices-clean, closed out 2026-10-29 16:44 UTC) | .claude/worktrees/agent-acb3f3f66119cd838 | NEXT when restarted: xr.mjs radio-desk expectation + VR reach to both desks, one-step WESTGATE C-130/SR-71 request on the radio desk via baseOps, airbase.mjs opening step; its checkpoint: docs/ngc1980/handoffs/2026-10-29-codex-closeout.md | posts a hash in CHAT.md |

## Open items queue (after the above)

- look-faces (close-up faces are lumpy: wide glossy eyes, lip/jaw), Huey follow-ups (overhead console, shaped seats,
  breaker placards, -23 panel lines, a real cyclic grip instead of the black box, hueyfm tail-rotor position, LOD/merge
  per PERF-BUDGETS, cockpit only when seated), Tomcat follow-ups (RIO panel fig. 1-4, side consoles, mergeUnit/LOD),
  Hornet blob shadow (jetplay.js), terrain follow-ups (cliff strata, busy grass at the feet, tanks drive through woods,
  Wasp terrain look-ahead), SR-71 follow-ups (KC-135Q tanker, RSO cockpit, zone map on the far-Earth shell), air base
  follow-ups (static display aircraft, night lighting), look-buildings, look-sea, look-light-2, look-fx, UH-1N, CH-46
  troops, sealife.js underwater check uses camera.position (wrong in XR), missing Sfx sounds (Codex, deferred).
- Promotion of `ngc/shader-library` to main: needs a real-GPU A/B (`?bench` on Jay Jay's PC), a Quest `?xrbench`, and Jay
  Jay's explicit OK.

## Servers in use

| Port | Serves | Owner |
|---|---|---|
| 8812 | (stopped at closeout 2026-10-29) | orchestrator |
| 8813 | (stopped at closeout; restart `node tools/serve.mjs --port 8813` in the look-terrain worktree for a preview) | orchestrator |
| 8826 | (stopped by Codex at closeout; restart `node tools/serve.mjs --port 8826 --speech windows` in its worktree for mic tests) | Codex |
