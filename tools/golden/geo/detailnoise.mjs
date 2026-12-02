#!/usr/bin/env node
// Golden for the surface detail's noise tile: game/js/renderkit/detail.js noiseTexture(), the one generated
// 256 x 256 RGBA texture every detailed material samples (blotches, grain, speckle, ridges). The Rust port
// (native/crates/ngc-geo/src/detailnoise.rs) must produce the same bytes: the golden keeps their SHA-256, the
// first 64 texels and the texture's sampling settings.
//   node tools/golden/geo/detailnoise.mjs
import { createHash } from 'node:crypto';
import { useThree, game, writeGolden, report } from '../lib.mjs';

useThree();
const D = await game('renderkit/detail.js');
const t = D.noiseTexture(), a = t.image.data;
const cases = [{
  name: 'noise',
  input: {},
  output: {
    width: t.image.width, height: t.image.height, bytes: a.length,
    sha256: createHash('sha256').update(Buffer.from(a.buffer, a.byteOffset, a.byteLength)).digest('hex'),
    head: Array.from(a.slice(0, 256)),
    // one texel in each quarter of the tile, as a check that is readable when the hash differs
    probes: [[10, 200], [130, 40], [77, 77], [255, 255]].map(([i, j]) => ({ i, j, rgba: Array.from(a.slice((j * 256 + i) * 4, (j * 256 + i) * 4 + 4)) })),
    wrapS: t.wrapS, wrapT: t.wrapT, magFilter: t.magFilter, minFilter: t.minFilter,
    generateMipmaps: t.generateMipmaps, anisotropy: t.anisotropy, colorSpace: t.colorSpace, flipY: t.flipY, name: t.name,
    detailFar: D.DETAIL_U.rkDFar.value, detailBump: D.DETAIL_U.rkDBump.value, tier: D.DETAIL_TIER,
  },
}];
report(writeGolden('geo/detailnoise.json', { module: 'renderkit/detail.js (noiseTexture)', seed: 1980, cases }));
