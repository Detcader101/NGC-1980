// sets.mjs: the photoscanned models the program ships, one row per Poly Haven asset. fetch.mjs downloads the sources
// into native/tools/models/src/<id>/ (gitignored), pack.mjs makes of them the files in
// native/app/ngc-app/assets/flora/ that app/ngc-app/src/flora.rs compiles in. Every row here has a line in SOURCES.md
// and in docs/ngc1980/CREDITS.md.
//
// kind: what the shapes stand in for in the clutter (src/clutter.rs): 'rock' (kind 2), 'stone' (kind 3), 'bush'
// (kind 1, and the island's scrub). shapes: the scene's nodes that make each shape (a set of several stones is
// several shapes). tex: the side of the packed textures. lods: triangles per level of detail (rocks and stones:
// the simplifier's targets; bushes: the share of leaf cards kept, the rest enlarged to keep the cover).
export const SETS = {
  // ---- rocks: the clutter's boulders (0.7 .. 3 m across). (Tried and dropped: boulder_01, whose scan splits nearly every
  // vertex at a UV seam, so the simplifier cannot take it below 56,000 triangles; rock_moss_set_01, six rocks on one
  // 1k texture: too little of it to each.)
  namaqualand_boulder_03: { kind: 'rock', shapes: [['boulder_03_LOD0']], tex: 1024, authors: 'Jenelle van Heerden (modeling), Dario Barresi (photography)' },
  namaqualand_boulder_04: { kind: 'rock', shapes: [['boulder_04']], tex: 1024, authors: 'Jenelle van Heerden' },
  namaqualand_boulder_05: { kind: 'rock', shapes: [['namaqualand_boulder_05']], tex: 1024, authors: 'Jenelle van Heerden (modeling), Dario Barresi (photography)' },
  rock_07: { kind: 'rock', shapes: [['rock_07']], tex: 1024, authors: 'Jenelle van Heerden' },
  // ---- stones: the clutter's stones (7 .. 30 cm)
  namaqualand_stones_01: { kind: 'stone', shapes: [['namaqualand_stones_01_b'], ['namaqualand_stones_01_c'], ['namaqualand_stones_01_e']], tex: 512, authors: 'Greg Zaal (photography), Jenelle van Heerden (modeling)' },
  rock_09: { kind: 'stone', shapes: [['rock_09_LOD0']], tex: 512, authors: 'Jenelle van Heerden' },
  // ---- bushes
  wild_rooibos_bush: { kind: 'bush', shapes: [['wild_rooibos_bush_a'], ['wild_rooibos_bush_b'], ['wild_rooibos_bush_c'], ['wild_rooibos_bush_d']], tex: 1024, authors: 'James Ray Cock (modeling), Jenelle van Heerden (photography)' },
};

// the levels of detail per kind (triangles for rocks and stones; the share of cards kept for bushes)
export const LODS = {
  rock: [4000, 900, 200],
  stone: [800, 160, 40],
  bush: [1.0, 0.4],   // (and from 40 m the JS's crown: flora.rs)
};
