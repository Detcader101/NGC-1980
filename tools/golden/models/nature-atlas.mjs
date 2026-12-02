#!/usr/bin/env node
// Golden for game/js/renderkit/nature.js leafAtlas(): the leaf cards' atlas, a 768 x 256 canvas drawing (broadleaf
// spray, pine needle tufts, fir branch spray) as its tape of calls (tools/golden/canvas/_support/tape.mjs), the
// DataTexture's settings, and the pass over the read-back pixels (alpha < 8 -> 170 grey, alpha 0).
// The recording canvas has no pixels: its getImageData is replaced here by seeded bytes (mulberry32(SEED), one byte
// = floor(r() * 256), alpha spread so both branches of the pass run), so the pass is checked on known input; the
// texture's bytes are then that input after the pass. Rust: native/crates/ngc-models-world/src/nature.rs
// draw_leaf_atlas / leaf_atlas_finish; test tests/nature.rs.
//
//   node tools/golden/models/nature-atlas.mjs
import { game, useThree, writeGolden, report, mulberry32, sha256 } from '../lib.mjs';
import { installCanvasTape, tapeOf } from '../canvas/_support/tape.mjs';
useThree();
const SEED = 4242001;
const made = installCanvasTape();
const make = globalThis.document.createElement;
let first = null;
globalThis.document.createElement = tag => {
  const c = make(tag); first ||= c;
  const ctx = c.getContext('2d'), r = mulberry32(SEED);
  const wrapped = new Proxy({}, {
    get: (_, k) => k === 'getImageData' ? (x, y, w, h) => ({ data: Uint8ClampedArray.from({ length: w * h * 4 }, () => Math.floor(r() * 256)), width: w, height: h }) : ctx[k],
    set: (_, k, v) => { ctx[k] = v; return true; },
  });
  c.getContext = () => wrapped;
  return c;
};
const N = await game('renderkit/nature.js');
const S = N.createNatureShared('high');
const t = S.uniforms.uLeafTex.value;
if (made.length !== 1 || made[0] !== first) throw new Error('one canvas expected');
const tape = tapeOf(first);
const data = t.image.data;
let zeroed = 0; for (let i = 3; i < data.length; i += 4) if (data[i] === 0) zeroed++;
report(writeGolden('models/nature-atlas.json', { module: 'renderkit/nature.js', seed: SEED, cases: [
  { name: 'atlas', input: { width: 768, height: 256 }, output: {
    tape, texture: { name: t.name, width: t.image.width, height: t.image.height, generateMipmaps: t.generateMipmaps, minFilter: t.minFilter, magFilter: t.magFilter,
      anisotropy: t.anisotropy, colorSpace: t.colorSpace, format: t.format, type: t.type, sha: sha256(data), zeroed } } },
] }));
