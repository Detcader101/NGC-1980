# Findings: ngc/native-naturehost (where the trees, scrub, clutter and outcrops stand; crate ngc-world)

Branch `ngc/native-naturehost` off `ngc/native` c5c80856. Brief: `docs/ngc1980/native-briefs/common.md` + `world.md` +
`naturehost.md`. Rust: `native/crates/ngc-world/src/naturehost.rs`. Exporters `tools/golden/world/naturehost-*.mjs`
(with the helper `tools/golden/world/gen/mainhost.mjs`), goldens `native/golden/world/naturehost-*.json`.

**Status: goals 1-5 done, everything at parity.** Every list (the zone's 9,600 trees, the 6,000 bushes, the chunks'
forests and scrub) is equal to the JS's to the bit; every open / openGround decision on 38,341 points (x 3 queries)
equal; the clutter's and the outcrops' samples equal in every hit / miss on 57,610 points each, values bit-identical
but for an ulp here and there downstream of the wild land's sines (worst 2.4e-13 relative, inside Tol::DEFAULT).

## How main.js is taken (no hand copy)

main.js is the browser game's entry point and does not load under Node. `tools/golden/world/gen/mainhost.mjs` cuts
main.js's own lines out of the file as text, between anchors (the first line's start, unique in main.js; the end by a
prefix or a predicate), and evaluates them, in order, as one strict-mode function body whose parameters are the
bindings those lines read (world.js, net.js, landinghard.js, hypot.js, forest.js, terrain.js, nature.js `CL`,
terrainmat.js exports; a stub `forest` that records `forest.add`; the world solid). No line is copied into an exporter.
The SHA-256 of every lifted range's text is in each golden's header (`lifted`): an edit to those lines changes the
golden.

Ranges lifted (`hostSetup`): `clamp` / `lerp` / `smooth`; `PAD_R ... MAXLEAN`; `CS ... STRIP_Z`; `BASES` through `inHole`
(BASES, PADS, stripW, terrainH0, HARDS (planHards), terrainH, holeOf, inHole); `DRAW`; `TG ...`; `siteIdx`; the tree
block; `geoAt` and the `forest.add('zone')` block; `open`; `inPart`; `padKit`; `openGround`; `shrubs` / `buildShrubs`;
`lat4` through the clutter's `sample`; and, in a second scope (it declares its own `rockC`), the OUTCROPS block's
`rockC` / `strata` / `sample` with `NAT = { open }`.

The host is built in the game's order: (a SIM MODE war at t = 0 from tools/sim/headless.mjs for the structures, whose
`I.structs` are left on ISLANDS as main.js's war leaves them), the ground, the zone trees, the NAT pieces, life.js's
zone (`zoneItems(terrainH)`: life.js's `world.zone` entries are exactly its `{ I, items, roads }`; buildGeo only adds
`it.y` on 'ground' items, which world/solid.js recomputes itself), the world solid as main.js makes it
(`createWorldSolid({ hf: islandH, zoneHf: terrainH, zone })`), then the outcrops' sample.

**main.js's terrainH = sim/zone.js's exact ground, checked on every call**: the trees exporter wraps the lifted
terrainH and compares each answer with `createZone({ pure: true }).exact` (sim/zone.js on copies of the islands), and
throws on a difference: 67,319 calls, all equal (`Object.is`). So the Rust test's ground, `ngc_war::SimZone` on the exact
ground (proven against sim/zone.js by war/zone.json), is main.js's ground.

## Where the tests live

The code is ngc-world's (`naturehost.rs`; ngc-world does not depend on the war: main.js's globals come in through the
`NatureGround` trait, a `ZoneKeep` and the war's structures as `Structs`). The ground under the zone's trees is
main.js's `terrainH`, which has the landing hards: that is `ngc_war::SimZone` / `landinghard.rs`. So the golden tests
that need the ground are in **`native/crates/ngc-war/tests/naturehost.rs`** (a new file; nothing else in ngc-war
touched), and implement `NatureGround` there the way the program will. The pure ones (rkN2js, sstep, the chunks'
sources on islandH) are in `native/crates/ngc-world/tests/naturehost.rs`. Run:
`cargo test -j 6 -p ngc-world --test naturehost -- --nocapture` and `cargo test -j 6 -p ngc-war --test naturehost -- --nocapture`.

The world solid's `zoneHf` (main.js terrainH on the Net it is handed) is built in the test from a second `SimZone`
whose network is swapped with the one handed in for each call (`terrain_h0` is private in ngc-war's zone.rs; see the
requests).

## Modules

| Goal | JS (main.js lines) | Rust | Golden | Result | Status |
|---|---|---|---|---|---|
| 1 | `siteIdx`, the tree block (`TREES`, `ZONE_TREES`, the LCG seed 12345), the nature block's species (`geoAt`, `treeKind(..., natureHash(round(x * 10), round(z * 10)), geo)`) and source (`forest.add('zone', d, kinds, { far: true })`): 926-958 | `site_idx`, `Lcg`, `zone_tree_cap`, `zone_trees`, `zone_tree_kinds`, `zone_tree_source` | naturehost-trees.json: the ground main.js built (5 bases, 17 pads, 12 hards), the 9,600 trees (x, y, z, k, r), the species, SHA-256 of `d` (Float32Array) and of the kinds | **9,600 / 9,600 trees, x / z / k / r / y 100 % bit-identical; species equal (fir 0, pine 4,200, broad 5,400, scrub 0); `d` and kinds hash-equal** | done |
| 2 | `open(x, z, pad)`, `inPart`, `padKit`, `openGround(x, z)`: 960-971 | `NatureHost::open`, `open_ground`, `in_part`, `pad_kit`, `StructDisc`, `Structs`, `ZoneKeep::strip_w`, `in_hole` | naturehost-open.json.gz: open(0), open(2), openGround on a 161 x 161 lattice over the zone (32 m) and either side (+-1 cm) of every keep-out: the hards (m 3 / 4 / 6, sides and ends), the pads (8 radii), the pad dressing, the bases (6 radii, the strip's 14 m edge), the war's 59 structures (+2 / +3 / +5), 5,580 points round the zone's roads and 4,080 round the sites, 3,988 on the solid footprints' 0.5 m edges | **38,341 points x 3 queries: every answer equal** | done |
| 3 | `buildShrubs()` (seed 777, 360,000 tries, 6,000 bushes): 973-985 | `NatureHost::build_shrubs` | naturehost-open.json.gz `shrubs`: the 24,000 floats and their SHA-256 | **6,000 bushes, 24,000 f32 100 % bit-identical, hash-equal** | done |
| 4 | the clutter's `sample` with `lat4` / `h4` / `latH` / `renderH`, `rockC`, `SURF_CL`: 986-1005; the outcrops' `rockC` / `strata` / `sample`: 1044-1062 | `NatureHost::clutter_sample`, `lat_h`, `render_h`, `lat4_len`, `surf_cl`, `cl`, `ClutterSample`; `NatureHost::outcrop_sample`, `OutcropSample`, `GRANITE_BASE` | naturehost-sample.json.gz: 8 point sets in order (a 121 x 121 lattice over the zone and its margin, 400 near-grid cells x 12, 3,400 round the sites, 200 round the shafts, 1,500 round the air base, 4,000 on the zone's edge, 24,000 in the wild lands to 16 km (lat4 passes 60,000 and clears), 5,710 in 8 m cells), both samples per set; the host's tables (rockC both, strata, padKit) | **hits equal everywhere; clutter y 24,925 of 24,946 bit-identical (worst 2.9e-16), s and rock equal; lat4's size equal after every set (25,284 ... 49,476, through a clear); outcrops 209,122 of 209,331 values bit-identical (worst 2.4e-13: a slope's normal from the wild land's sines); tables bit-identical (padKit has cos / sin: still 100 %)** | done |
| 4 | renderkit/terrainmat.js `rkN2js`, `sstep` (only these two) | `rk_n2js`, `sstep` | naturehost-terrainmat.json: 5,000 rkN2js points (on and off the lattice, big arguments), 2,008 sstep triples (incl. a = b: NaN / 1 / 0) | **100 % bit-identical (EXACT)** | done |
| 5 | what a streamed chunk hands the forest: chunkgen.js `buildChunk(ci, cj, islandH, { nature })` -> `forest`, `kinds`, `scrub` (and `vtrees` / `vkinds`) | `ChunkNature`, `chunk_kinds`, `chunk_nature` (forest, kinds, scrub without the geometry); `vtrees` / `vkinds`: `ngc_models_world::chunkgen::build_geo` (already ported, golden models/world-chunks.json) | naturehost-chunks.json: 17 chunks (zone, edge, wild, the air base) on one fresh generator | **5,237 trees and 2,425 bushes: forest and scrub bytes hash-equal, kinds equal, in all 17** | done |

No node bench covers main.js's host code (`grep -l "openGround\|buildShrubs\|zoneTrees" tools/*.mjs`: none): the goldens
are the whole check. (tools/scenes/*.json check the nature in the browser: not ported, screenshots.)

## Timings (dev profile, opt-level 2; `host_timings` test)

| Call | When | Time |
|---|---|---|
| `SimZone::new()` (BASES, PADS, HARDS; the program has it for the war) | start | 0.64 s (first: includes the zone bake's OnceLock) |
| `zone_trees(&mut host, &keep)` | start | 19 ms (9,600 trees; JS: ~0.1 s of the exporter) |
| `zone_tree_source(&trees)` | start | 1.4 ms |
| `net.zone_items(terrainH)` + `Solid::new` | start | 0.12 s (with a second SimZone for the test's swap) |
| `NatureHost::new(keep)` | start | < 10 us |
| `build_shrubs(&mut host, structs)` | first frame with a war | **12 ms** (6,000 bushes; JS 28 ms in node) |
| `clutter_sample` x a full high-tier refill (105 m ring of 8 m cells x 34: 21,488 calls) | when the eye crosses a cell / turns (the clutter sliced at 4 ms a frame in the JS) | 30 ms cold, 25 ms warm (1.15-1.4 us a call) |
| `outcrop_sample` x a full high-tier refill (460 m ring of 16 m cells x 3: 8,328 calls) | when the eye crosses a 16 m cell | 6.6 ms (0.8 us a call) |
| `chunk_nature` | a chunk streams in | 17 chunks in 0.97 s on a fresh generator (~57 ms a chunk, mostly the network generating; the worker's buildChunk does the same work) |

Cold first visits to the wild lands cost more: the clutter's `wild` set averaged 355 us a call (the network's cells
and the solid's chunks generating), the zone ~1 us.

## What the program does (the calls, in order, with their types)

Host: a struct that owns `ngc_war::SimZone` (main.js's ground), `ngc_world::solid::Solid` and
`ngc_world::damage::Damage` and implements `ngc_world::naturehost::NatureGround` (`terrain_h` = `SimZone::terrain_h`;
`cleared_at` / `clearing_at` = `Net::cleared_at` / `clearing_at(..).is_some()` on `SimZone::net`; `on_hard` =
`ngc_war::landinghard::on_hard(&zone.hards, x, z, m).is_some()`; `solid_near` = `Solid::near(&mut zone.net, &dmg,
&mut |n, x, z| n.island_h(x, z), x, z, r)`), exactly as `Host` in `native/crates/ngc-war/tests/naturehost.rs`.

At start:
1. `let keep = ZoneKeep { pads: zone.pads -> KeepPad { x, z, r, cave: ISLANDS[p.isl].cave() }, bases: zone.bases -> KeepBase { x, z } }`.
2. `let trees: Vec<ZoneTree> = zone_trees(&mut host, &keep);` (the colliders too: ground.js `trees: TREES` reads x, z, r).
3. `let (d, kinds): (Vec<f32>, Vec<u8>) = zone_tree_source(&trees);` -> `forest.add("zone", &d, &kinds, true)`.
4. `let mut nat = NatureHost::new(keep);`
5. life.js's zone: `zone.net.zone_items(&terrainH)` -> per piece `ngc_models_world::chunkgen::build_geo(.., terrainH, natTrees)`
   -> `forest.add("zone-v<i>", vtrees, vkinds, false)` (**with main.js's terrainH, not islandH**: the models golden used
   islandH, life.js passes terrainH); `Solid::new(Some(pieces), Some(terrainH boxed))`.

First frame with a war (`!nat.shrubs`): `let (d, k) = nat.build_shrubs(&mut host, Some(&structs));` ->
`forest.add("zone-scrub", &d, &k, false)`. `structs: Vec<Vec<StructDisc>>`, one list per island in ISLANDS order,
from the war's `I.structs` (x, z, r; dead ones too, as the JS reads them).

Every frame:
- `clutter.update(&shared, &eye, &mut |x, z| nat.clutter_sample(&mut host, x, z, Some(&structs)).map(|q| Sample { y: q.y, s: q.s, rock: q.rock }))`
  (`ngc_models_world::natureplace::Sample`; `ClutterSample` has the same fields; `cl` = `nature::cl`).
- `oc.update(eye, max(0, host.terrain_h(eye.x, eye.z)), &mut |x, z| nat.outcrop_sample(&mut host, x, z, Some(&structs)).map(|q| OcSample { y, sl, nx, nz, rock, layer, tint }))`.
- As wild chunks stream: `chunk_nature(&mut net, ci, cj, &mut islandH)` -> `forest.add(key, &forest, &kinds)`,
  `forest.add(key + "s", &scrub, [SCRUB; n])`; `vtrees` / `vkinds` from the chunk's `build_geo` -> `key + "v"` (the
  renderer builds the geometry anyway: `ChunkGeo::forest` / `kinds` / `scrub` are the same arrays as `chunk_nature`'s).

## JS defects carried (none changes a result today)

1. `open` / `openGround` read every structure in `I.structs`, dead ones included (no `s.dead` test): a destroyed AA
   site still keeps scrub, clutter and outcrops out. Kept (the rubble may be meant to stay bare).
2. `buildShrubs` runs once, on the first frame with a war, against the structures of that moment: a structure built
   later (an AA site, a SAM battery) does not clear the bushes already there, while the clutter and the outcrops,
   asked every refill, do keep off it. Kept.
3. `inPart` on a part with `r: 0` (a circle in the JS, no hw / hl) falls to the box branch on undefined sizes (NaN:
   false). Latent (no part has r = 0); the port answers false for it the same way.
4. `lat4`'s key `i * 131072 + j` collides for |j| >= 65,536 (262 km out): the game's world never gets there. Kept.
5. The tree loop draws `r()` for the classic cone's height scale even with RenderKit nature on (the draw order is part
   of the trees): kept, the value thrown away.

## Order dependence (measured)

The JS exporters for open / samples generate the lived-in world in a different order from the Rust test (a SIM MODE
war is built first in the JS process, and sim/zone.js's createZone runs twice); every answer still matched: more
evidence (after native-world's) that the network's results do not depend on the order it is generated in. lat4's
fill and clearing do depend on the query order: the test replays it and compares the size after every set.

## Left out, and why

- The classic cones (`?rk=0`: `THREE.InstancedMesh` of cones, `TREES.mesh`, `TREES.fell` through the mesh) and the
  NAT block's renderer parts (`createNatureShared`, `createForest`, `createClutter`, `applyTier`, `place(cam)`, the
  XR tier swap, `why` (debug), `stats`): renderer / program, already ported as `ngc_models_world::natureplace`.
- The OUTCROPS block's `createOutcrops`, `update` (XR tier, the eye from `terrain.onBeforeRender`): renderer / program.
- `NAT.open` is ported as `NatureHost::open` with the structures as an argument; the program decides when the war
  exists (`Structs = None` before).
- `vtrees` / `vkinds`: drawn by the item recipes during the geometry pass (chunkgen.js `tree()` pushes to
  `NAT_TREES`): `ngc_models_world::chunkgen::build_geo` has them (golden-tested there); not duplicated here.

## Not verified

- The zone pieces' `vtrees` on main.js's terrainH (life.js) rather than islandH (the models golden): the code path is
  the same `build_geo`; the values with the hards are not compared anywhere.
- In the browser: the screenshots of the nature (tools/scenes) are the renderer milestone's.

## Requests (orchestrator)

- ngc-war `zone.rs`: make `terrain_h0` (the free function) public, or add `SimZone::terrain_h_on(&self, net: &mut Net,
  x, z)`, so a world solid / zoneItems can be given main.js's terrainH on the Net they hand in without the second
  SimZone and the swap the test uses.
- No ngc-core method missing; no lint switched off; no workspace dependency added.
