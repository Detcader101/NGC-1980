# native/tools/models: photoscanned model sources

The native program's scanned stones, rocks and bushes (`app/ngc-app/src/flora.rs`, look work: not in the JS) come
from Poly Haven (polyhaven.com), every asset CC0 1.0 (https://polyhaven.com/license). `fetch.mjs` downloads an asset's
1k glTF, its `.bin`, its 1k JPEG maps and (plants) its alpha map into `src/<id>/` (gitignored); `pack.mjs` reads them
with this folder's own glTF reader (`gltf.mjs`: nothing that comes with a download is run) and writes what the program
compiles in, `app/ngc-app/assets/flora/`, and `pack-report.json` (sizes, triangles per level, the simplifier's error).

```sh
node native/tools/models/fetch.mjs <id ...>                                          # sources (CC0) into src/
(cd native/tools/models && npm install)                                              # meshoptimizer (MIT), into node_modules/ (gitignored)
CHROME_PATH=/home/jayjay/.cache/chs/chrome.sh node native/tools/models/pack.mjs [id ...]   # -> assets/flora/
node native/tools/models/gltf.mjs <id>                                               # what an asset holds (nodes, triangles, bounds)
```

**Trees of photographed cards** (`trees.mjs`, with `raster.mjs`, our own software rasteriser, and `chrome.mjs`, the
headless Chrome as an image codec): per species (`SPECIES` in trees.mjs) twelve clusters of a scan's leaves and twigs
(the densest places on the outside of its crown, a sphere of `R` metres each) rendered orthographically, 3 x 3 samples a
texel, into 256 x 256 tiles of colour, cut-out and normals; a tile of the scan's bark; the tree itself (our own trunk,
limbs and card layout in the JS's unit size) at three levels, the far level's three tiles rendered from the detail
level. Writes `tree_<sp>{.tree,_c,_a,_n}.webp` and `trees-report.json`.

```sh
CHROME_PATH=/home/jayjay/.cache/chs/chrome.sh node --max-old-space-size=12000 native/tools/models/trees.mjs [broad pine scrub] [--preview <dir>]
```

Every request's User-Agent is `texture-tools/1.0`; nothing about the project or its owner goes into a request.

**The simplifier** is meshoptimizer 0.22.0 (Arseny Kapoulkine, MIT, npm `meshoptimizer`: its WebAssembly build of
`meshopt_simplify`), installed into `node_modules/` here and not committed. It keeps the UV seams, so a level keeps
its texture. A bush's leaf cards are not simplified (they are separate pieces of a few triangles each): a level keeps
a share of them and enlarges each kept card by 1 / sqrt(share) about its centre, so the bush keeps its cover; only
its bark goes through the simplifier.

**What a set becomes** (`pack.mjs` has the details): each shape is scaled to the clutter mesh it stands in for (a
rock's or stone's widest half-extent 1, a bush's 0.95 and at most 1.05 high) and sunk so its cut-off underside does
not show; its colour is divided by its own mean (rocks and stones: a factor around 1, the island's rock colour stays
the instance's; bushes: the luminance only, the hue kept); normal maps and occlusion / roughness as grey planes
(WebP halves the chroma).

## Sources (all CC0 1.0, Poly Haven)

| Set | URL | Author(s) | Real size | Used for |
|---|---|---|---|---|
| Namaqualand Boulder 03 | https://polyhaven.com/a/namaqualand_boulder_03 | Jenelle van Heerden (modeling), Dario Barresi (photography) | 2.4 x 1.5 x 3.1 m | a rock shape (clutter kind 2) |
| Namaqualand Boulder 04 | https://polyhaven.com/a/namaqualand_boulder_04 | Jenelle van Heerden | 2.5 x 1.9 x 2.5 m | a rock shape |
| Namaqualand Boulder 05 | https://polyhaven.com/a/namaqualand_boulder_05 | Jenelle van Heerden (modeling), Dario Barresi (photography) | 1.4 x 0.5 x 0.7 m | a rock shape |
| Rock 07 | https://polyhaven.com/a/rock_07 | Jenelle van Heerden | 0.17 x 0.14 x 0.32 m (used as a boulder) | a rock shape |
| Namaqualand Stones 01 | https://polyhaven.com/a/namaqualand_stones_01 | Greg Zaal (photography), Jenelle van Heerden (modeling) | five stones of 8 .. 15 cm (b, c, e used) | three stone shapes (clutter kind 3) |
| Rock 09 | https://polyhaven.com/a/rock_09 | Jenelle van Heerden | 7 x 3 x 15 cm | a stone shape |
| Wild Rooibos Bush | https://polyhaven.com/a/wild_rooibos_bush | James Ray Cock (modeling), Jenelle van Heerden (photography) | five bushes of 0.24 .. 0.54 m (a .. d used, at 1 m) | the bushes (clutter kind 1) |
| Island Tree 02 | https://polyhaven.com/a/island_tree_02 | Rob Tuytel (scanning, processing), Rico Cilliers (cleanup, processing) | 3.9 x 3.4 x 4.0 m, 1.07 M triangles (29,781 leaves) | the oaks' foliage cards and bark (trees.mjs) |
| Pine Sapling Small | https://polyhaven.com/a/pine_sapling_small | Rob Tuytel (photography), Rico Cilliers (modeling) | three saplings of 1.0 .. 1.3 m | the maritime pines' needle cards and bark (trees.mjs) |
| Searsia Lucida | https://polyhaven.com/a/searsia_lucida | James Ray Cock (modeling), Jenelle van Heerden (photography) | four bushes of 1.4 .. 2.3 m | the scrub's foliage cards (trees.mjs) |
| Grass Medium 01 | https://polyhaven.com/a/grass_medium_01 | Rob Tuytel, Rico Cilliers | tufts of 9 .. 32 cm (large_a .. mid_c used) | the grass tufts' cards (trees.mjs) |

Tried and dropped: `boulder_01` (nearly every vertex split at a UV seam: the simplifier stops at 56,000 triangles);
`rock_moss_set_01` (six rocks on one 1k texture). Credits: `docs/ngc1980/CREDITS.md`.
