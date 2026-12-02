
## Your domain: where the trees, scrub, clutter and outcrops stand (crate `ngc-world`, which exists)

Worktree `/home/jayjay/thrust-zarch/.claude/worktrees/native-naturehost`, branch `ngc/native-naturehost` (created from the current `ngc/native`). Findings file: `docs/ngc1980/findings/native-naturehost.md`. Exporters: `tools/golden/world/naturehost-<part>.mjs`; goldens: `native/golden/world/`. Read `world.md` beside this file and `docs/ngc1980/findings/native-world.md` first (the world port you are extending: `islandH`, the zone's surface map, clearings, hards, pads, bases, `solid.js`, the air base), then `docs/ngc1980/findings/native-nature.md` (the nature port that consumes what you produce: `Forest::add`, the clutter's and the outcrops' `sample` callbacks).

**Why.** Trees, scrub, ground clutter and rock outcrops are ported as meshes and as placement machinery (`ngc_models_world::nature`, `natureplace`, `outcrops`), but what feeds them is still only in `game/js/main.js`, between about lines 925 and 1075, as host code: the zone's tree list, the rule for open ground, the scrub, and the two `sample` callbacks. Without it the native program has forests it cannot plant.

**Goal, in order (each a pure function of the world, with a golden against the JS's own values):**
1. **`TREES`** (main.js about 928 to 947): the zone's trees as the game places them (x, y, z, k, the collider radius), in order, with the species the nature block gives each (`treeKind` with `natureHash(round(x * 10), round(z * 10))` and the island's geology). The whole list must be equal to the JS's.
2. **`open(x, z, pad)` and `openGround(x, z)`** (the NAT block): what counts as ground where things may grow. The war's structures are an argument (a list of circles), as the JS reads `I.structs`; `worldSolid.near` is ported (`solid.js`). Test on a grid over the zone and on points just either side of every kind of keep-out.
3. **`buildShrubs()`**: the zone's scrub list (its own generator, seed 777), equal to the JS's.
4. **The clutter's `sample(x, z)`** with `renderH`, `latH` and its 4 m lattice cache (the cache's clearing at 60,000 entries can change nothing, but keep it), the zone and the wild rules, the rock colours per island. Then the outcrops' `sample` (about 1040 to 1061), which needs `rkN2js` and `sstep` from `renderkit/terrainmat.js`: port those two functions only, with their own golden.
5. **The wild chunks' sources**: what a streamed chunk hands the forest (`forest`, `kinds`, `scrub`, `vtrees` / `vkinds`: find where `world/life.js` or `chunkgen.js` builds them; much of it is ported already in `ngc_world::forest` and `ngc-models-world`): say which Rust call gives each list, and add what is missing.

Where the JS reads the global scene or the war, take an argument. `ngc-world` must not depend on the war or the model crates.

**Report additionally:** for the program, the exact calls, in order, that plant the zone at start and feed the clutter and the outcrops every frame (with the Rust types), and how long each takes (the JS's `buildShrubs` tries 360,000 points: time the port).

Not yours: `renderkit/nature.js` and `outcrops.js` (ported), `terrainmat.js` beyond the two functions, `native/app/**`.
