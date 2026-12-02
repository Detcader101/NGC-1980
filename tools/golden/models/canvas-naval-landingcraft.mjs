#!/usr/bin/env node
// Golden for the landing craft's 2D drawings: the LCM-8's hull numbers (game/js/units/armor/lcm8.js buildLCM8Mesh:
// lcm8.num.port / .starboard, 256 x 96, the default "8-41" and "8-12") and the LCAC's stencil tag
// (game/js/units/groundwar/lcacmodel.js on units/runaway/rwkit.js stencilTex: rw.stencil:<tag>:256x64, groundwar.js's
// tag). Built as naval-landingcraft.mjs builds them, on recording canvases. Rust:
// native/crates/ngc-models-naval/src/lcm8.rs, rwkit.rs, lcac.rs; test tests/canvas_ships.rs.
//
//   node tools/golden/models/canvas-naval-landingcraft.mjs
import { game, writeGolden, report } from '../lib.mjs';
import { tapeOf } from '../canvas/_support/tape.mjs';
import { setupTape, mappedCanvases, canvasCases } from './_support/navalcanvas.mjs';
setupTape();
const L8 = await game('units/armor/lcm8.js');
const LC = await game('units/groundwar/lcacmodel.js');
const RW = await game('units/runaway/rwkit.js');
const cases = [];
for (const num of [undefined, '8-12', '']) {
  const M = L8.buildLCM8Mesh(num === undefined ? {} : { num }), canvases = {};
  M.group.traverse(o => { const im = o.isMesh && o.material.map && o.material.map.image; if (im) canvases[`lcm8.num.${o.position.x < 0 ? 'port' : 'starboard'}`] = im; });
  if (Object.keys(canvases).length !== 2 || mappedCanvases(M.group).length !== 2) throw new Error('lcm8: not two number canvases');
  cases.push(...canvasCases(canvases, `lcm8/${num ?? 'default'}/`));
}
{
  const tag = 'ᚱ⟟⋔ 04', C = LC.buildLCAC({ tag }), all = mappedCanvases(C.group);
  if (all.length !== 1) throw new Error(`lcac: ${all.length} canvases`);
  cases.push(...canvasCases({ [`rw.stencil:${tag}:256x64`]: all[0] }, 'lcac/tagged/'));
  if (mappedCanvases(LC.buildLCAC({}).group).length !== 0) throw new Error('lcac: a canvas without a tag');
}
// rwkit stencilTex on its own: the defaults, a background, no bars, other sizes (the bars stop short of the edge)
for (const [text, o] of [['ᚱ⟟⋔ 04', {}], ['RW-9', { bg: '#202428', color: '#ff5040' }], ['X', { bars: false, w: 128, h: 32 }], ['NODE 7', { w: 64, h: 48, font: 'bold 20px monospace' }], ['', { w: 300, h: 40 }]]) {
  const t = RW.stencilTex(text, o);
  cases.push({ name: `stencilTex#${cases.length}`, input: { text, o }, output: tapeOf(t.image) });
}
report(writeGolden('models/canvas-naval-landingcraft.json', { module: 'units/armor/lcm8.js, units/groundwar/lcacmodel.js, units/runaway/rwkit.js (canvas)', cases }));
