# native/tools/materials: texture-set sources

**In the native tree (2026-11-13):** this folder came from the JS branch `ngc/look-materials` (`tools/materials/`) and
now packs for the native program: `fetch.mjs` downloads into `native/tools/materials/src/` (gitignored), `pack.mjs`
writes `native/app/ngc-app/assets/materials/<layer>_{c,n,m}.webp`, which `app/ngc-app/src/matlib.rs` compiles in.
The seven built-world layers are the JS branch's own files, copied; the nine ground layers were fetched and packed
here (`pack-report.json`). What follows was written for the JS game; the paths in it are the JS branch's.

```sh
node native/tools/materials/fetch.mjs <id ...>                                           # sources (CC0) into src/
CHROME_PATH=/home/jayjay/.cache/chs/chrome.sh node native/tools/materials/pack.mjs <id ...>   # -> assets/materials/
```

# tools/materials: texture-set sources (ngc/look-materials)

The RenderKit texture sets (`game/js/renderkit/matlib.js`, MW2019-LOOK.md step 4) come from two kinds of source:

1. **Authored graphs** (this repo, MIT like the game): the GLSL material graphs in `matlib.js` (`graph()`), rendered on the
   GPU when the game loads (no files): deck non-skid with tie-down padeyes, lusterless olive drab with chips, OG-107 cotton
   sateen, ERDL rip-stop poplin and print, haze-grey plate with rust and salt, cotton duck canvas, tyre rubber, sandbag
   hessian. `tools/scenes/mattex.mjs` draws every layer as a contact sheet.
2. **CC0 photoscans** from Poly Haven (below), fetched by `fetch.mjs` into `src/` (gitignored) and packed by `pack.mjs`
   into `game/img/materials/<layer>_{c,n,m}.webp` (the files the game ships).

## Rebuild

```sh
node tools/materials/fetch.mjs                          # the 1k PNG sources (CC0) into tools/materials/src/
CHROME_PATH=... node tools/materials/pack.mjs           # -> game/img/materials/*.webp + tools/materials/pack-report.json
CHROME_PATH=... node tools/snap.mjs tools/scenes/mattex.mjs --no-benchmark      # look at every layer
```

`pack.mjs` per set: quarter turns (`rot`), then the albedo is high-passed into a FACTOR around 1 (linear colour divided by
its own blur, sigma ~ `hp` x the tile, renormalised to a mean of exactly 1): the game's palette keeps the colour and the
scan adds only local structure, so nothing at the scale of the tile repeats at distance. Height and slope (n.xy / n.z,
a derivative map) are high-passed the same way; roughness and AO come from the ARM map. Files: `_c` 1024 RGB factor,
`_n` 2048 x 1024 grey slopes du | dv, `_m` 1536 x 512 grey height | roughness | AO; lossy WebP q 0.9 from Chrome's canvas
encoder, every file decoded again and its error recorded in `pack-report.json`.

**GPU compression (KTX2 / Basis): not done.** It needs an external encoder (KTX-Software `ktx` / `toktx`, or `basisu`,
both Apache-2.0); running a downloaded encoder binary was not permitted in the session that built this, so the game
keeps RGBA8 arrays (memory per tier: `renderkit/matlib.js` `memory()`, findings/look-materials.md). With an encoder,
the next step is a layered KTX2 (UASTC + zstd) per array and three's KTX2Loader -> CompressedArrayTexture, which would
quarter the arrays' memory and make a 2048 desktop tier affordable.

2026-11-07: a JS / WASM route exists that needs no downloaded binary: the npm package **ktx2-encoder** 0.6.0 (MIT,
github.com/gz65555/ktx2-encoder; it wraps Binomial's basis_universal encoder WASM, Apache-2.0; one dependency, ktx-parse,
MIT) encodes 2D images (and cubemaps) to KTX2 UASTC / ETC1S in a browser page, which is where pack.mjs already works.
It is NOT adopted yet because it does not fit the current runtime in one step: 8 of the 15 layers are generated on the
GPU at load (render targets: nothing to compress at rest), and the arrays are filled by rendering. The adoption plan:
(1) pack.mjs bakes the generated layers too (render the graphs in the page, read back), (2) encodes each layer's A and
B planes to UASTC KTX2 with mips (16 x 2 files), (3) the game loads them with three's KTX2Loader / basis transcoder
(BC7 desktop, ASTC on Quest, ETC2 elsewhere) into two CompressedArrayTextures (one format per array), keeping the
RGBA8 path as the fallback; the mean / AO / perceptual corrections are then computed at pack time. Expected: ~4x less
GPU memory (high 160 -> ~40 MB), a 2048 tier at ~160 MB, no GPU generation pass at load. Open item for Jay Jay (the
package would be the first WASM tool in tools/package.json).

## Sources (all CC0 1.0, Poly Haven, https://polyhaven.com/license)

| Layer | Set | URL | Author(s) | Real size | Used for |
|---|---|---|---|---|---|
| concrete | Concrete Wall 007 | https://polyhaven.com/a/concrete_wall_007 | Dario Barresi (processing), Rico Cilliers (tiling), Charlotte Baglioni (photography) | 2.16 m | board-formed concrete walls (surface class CONCRETE, walls) |
| cfloor | Hangar Concrete Floor | https://polyhaven.com/a/hangar_concrete_floor | Dimitrios Savva | 2.0 m | concrete floors, pads, aprons (CONCRETE, floors) |
| plaster | Plastered Wall | https://polyhaven.com/a/plastered_wall | Amal Kumar | 2.0 m | rendered / plastered walls (PLASTER) |
| brick | Brick Wall 006 | https://polyhaven.com/a/brick_wall_006 | Jan Burghardt | 3.0 m | brick walls (BRICK): stretcher bond, 75 mm courses |
| asphalt | Asphalt 01 | https://polyhaven.com/a/asphalt_01 | Dario Barresi (processing), Charlotte Baglioni (photography) | 2.08 m | tarmac roads, lanes, streets, road markings (TARMAC, MARKING) |
| dirt | Gravel Road | https://polyhaven.com/a/gravel_road | Amal Kumar | 2.0 m | dirt tracks, verges, earth (EARTH); its own roughness map (the ARM's is empty) |
| wood | Brown Planks 03 | https://polyhaven.com/a/brown_planks_03 | Rob Tuytel | 1.0 m (used at 1.6 m) | weatherboarding, sheds, crates (WOOD), turned so the boards run horizontally |
| grass (ground) | Sparse Grass | https://polyhaven.com/a/sparse_grass | Amal Kumar | 2.0 m | lush grass and meadow (native program only: look step 9) |
| dry (ground) | Withered Grass | https://polyhaven.com/a/withered_grass | Charlotte Baglioni | 2.0 m | dry summer grass (native program only: look step 9) |
| forest (ground) | Forest Ground 01 | https://polyhaven.com/a/forrest_ground_01 | Rob Tuytel | 2.0 m | forest floor on the wild islands (native program only: look step 9) |
| soil (ground) | Brown Mud Dry | https://polyhaven.com/a/brown_mud_dry | Rob Tuytel | 1.3 m | bare soil patches, dirt (native program only: look step 9) |
| mud (ground) | Brown Mud 03 | https://polyhaven.com/a/brown_mud_03 | Rob Tuytel | 1.3 m | mud and marsh (native program only: look step 9) |
| cliff (ground) | Cliff Side | https://polyhaven.com/a/cliff_side | James Ray Cock (photography), Jenelle van Heerden (processing), Dario Barresi (photography) | 1.8 m (used at 5.4 m) | bedded rock, triplanar on steep ground (native program only: look step 9) |
| granite (ground) | Rock Face | https://polyhaven.com/a/rock_face | Greg Zaal (photography), Dario Barresi (processing) | 2.4 m (used at 4.8 m) | massive rock, triplanar on steep ground (native program only: look step 9) |
| sand (ground) | Gravelly Sand | https://polyhaven.com/a/gravelly_sand | Dario Barresi | 2.5 m | sand, wet sand, snow (native program only: look step 9) |
| gravel (ground) | Ganges River Pebbles | https://polyhaven.com/a/ganges_river_pebbles | Amal Kumar | 2.2 m | shingle, scree (native program only: look step 9) |

Downloaded 2026-11-06 from `https://dl.polyhaven.org/file/ph-assets/Textures/png/1k/<id>/<id>_<map>_1k.png`
(maps diff, nor_gl, arm, disp; gravel_road also rough). Credits: `docs/ngc1980/CREDITS.md`.
