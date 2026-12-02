// sets.mjs (from the JS branch ngc/look-materials, for the native program): the third-party texture sets the program
// ships, one row each. fetch.mjs downloads the sources into native/tools/materials/src/<id>/ (gitignored), pack.mjs
// turns them into the files in native/app/ngc-app/assets/materials/ that app/ngc-app/src/matlib.rs compiles in.
// Every row here has a line in SOURCES.md and in docs/ngc1980/CREDITS.md.
//
// layer: the runtime layer id (renderkit/matlib.js MAT_LAYERS); size: the scan's real-world size (m, from the
// publisher's metadata) = the tile the shader repeats it at; rot: quarter turns applied when packing (planks: boards
// along u, so weatherboarding runs horizontally on a wall); hp: the high-pass radius as a fraction of the tile (the
// albedo becomes a FACTOR around 1: colour comes from the game's palette, the scan adds only local structure, and
// nothing larger than ~2 hp of the tile repeats visibly at distance); fmax: the largest albedo factor the 8 bits hold (2 by
// default; 4 where a channel's factor goes higher, at half the precision).
export const POLYHAVEN = 'https://dl.polyhaven.org/file/ph-assets/Textures/png/1k';
export const SETS = {
  concrete_wall_007: { layer: 'concrete', size: 2.16, rot: 0, hp: 1 / 16, authors: 'Dario Barresi (processing), Rico Cilliers (tiling), Charlotte Baglioni (photography)' },
  hangar_concrete_floor: { layer: 'cfloor', size: 2.0, rot: 0, hp: 1 / 16, authors: 'Dimitrios Savva' },
  plastered_wall: { layer: 'plaster', size: 2.0, rot: 0, hp: 1 / 16, authors: 'Amal Kumar' },
  brick_wall_006: { layer: 'brick', size: 3.0, rot: 0, hp: 1 / 12, fmax: 4, authors: 'Jan Burghardt' },   // (fmax 4: the light mortar between red bricks needs blue factors over 2)
  asphalt_01: { layer: 'asphalt', size: 2.08, rot: 0, hp: 1 / 16, authors: 'Dario Barresi (processing), Charlotte Baglioni (photography)' },
  gravel_road: { layer: 'dirt', size: 2.0, rot: 0, hp: 1 / 16, authors: 'Amal Kumar', rough: 'rough' },   // (its ARM map ships with an empty roughness channel: the separate rough map is used)
  brown_planks_03: { layer: 'wood', size: 1.0, rot: 1, hp: 1 / 10, fmax: 3, authors: 'Rob Tuytel' },   // (fmax 3: 2 % of the grain highlights clipped at 2)
  // ---- the ground (look step 9, native only: the JS generates its ground layers on the GPU, renderkit/terrainmat.js).
  // Chosen by eye from Poly Haven's previews, 2026-11-13; layer ids are terrainmat.js's TER_LAYERS ids.
  sparse_grass: { layer: 'grass', size: 2.0, rot: 0, hp: 1 / 16, fmax: 3, authors: 'Amal Kumar' },
  withered_grass: { layer: 'dry', size: 2.0, rot: 0, hp: 1 / 16, fmax: 3, authors: 'Charlotte Baglioni' },
  forrest_ground_01: { layer: 'forest', size: 2.0, rot: 0, hp: 1 / 16, fmax: 3, authors: 'Rob Tuytel' },
  brown_mud_dry: { layer: 'soil', size: 1.3, rot: 0, hp: 1 / 16, fmax: 3, authors: 'Rob Tuytel' },
  brown_mud_03: { layer: 'mud', size: 1.3, rot: 0, hp: 1 / 16, fmax: 3, authors: 'Rob Tuytel' },
  cliff_side: { layer: 'cliff', size: 1.8, rot: 0, hp: 1 / 8, fmax: 3, authors: 'James Ray Cock (photography), Jenelle van Heerden (processing), Dario Barresi (photography)' },   // (hp 1/8: the strata are the point of it)
  rock_face: { layer: 'granite', size: 2.4, rot: 0, hp: 1 / 8, fmax: 3, authors: 'Greg Zaal (photography), Dario Barresi (processing)' },
  gravelly_sand: { layer: 'sand', size: 2.5, rot: 0, hp: 1 / 16, fmax: 3, authors: 'Dario Barresi' },
  ganges_river_pebbles: { layer: 'gravel', size: 2.2, rot: 0, hp: 1 / 16, fmax: 4, authors: 'Amal Kumar' },
};
// the maps used: diff (albedo, sRGB), nor_gl (OpenGL normal: +Y = towards the image top), arm (R ambient occlusion,
// G roughness, B metal), disp (height); a set with rough: 'rough' also fetches <id>_rough_1k.png and takes roughness from it
export const MAPS = ['diff', 'nor_gl', 'arm', 'disp'];
