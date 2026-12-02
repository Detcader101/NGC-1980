#!/usr/bin/env node
// Golden for the UH-1H's outside drawings, on recording canvases (tools/golden/canvas/_support/tape.mjs):
//   classic <name>   hueymodel.js buildHueyClassic()'s two decals (huey.classic.army, huey.classic.serial)
//   glyph <key>      hueyhifi.js buildHueyHiFi()'s bake: the eight stencil canvases hueygeo.js glyphs() draws (the
//                    fillText calls; glyphs() then reads the canvas back with getImageData: here a blank image, so the
//                    bake under this canvas letters nothing, as under Node without a document)
// The sight's two canvases are in models/canvas-hueycockpit.mjs. Rust: tests/canvas_huey.rs.
import { useThree, game, writeGolden, report } from '../lib.mjs';
import { installCanvasTape, tapeOf } from '../canvas/_support/tape.mjs';

const made = installCanvasTape();
useThree();
const HM = await game('hueymodel.js');
const cases = [];

let first = made.length;
HM.buildHueyClassic();
const classic = made.slice(first);
const CLASSIC = { '256x40': 'huey.classic.army', '256x64': 'huey.classic.serial' };
if (classic.length !== 2) throw new Error(`classic: ${classic.length} canvases`);
for (const c of classic) cases.push({ name: `classic ${CLASSIC[`${c.width}x${c.height}`]}`, input: {}, output: tapeOf(c) });

const HF = await game('hueyhifi.js');
first = made.length;
HF.buildHueyHiFi(HM.HUEY);
const glyphCanvases = made.slice(first).filter(c => tapeOf(c).ops.some(o => o[0] === 'fillText'));
const KEYS = ['army', 'data', 'fuel', 'nostep', 'serial', 'ground', 'step', 'rescue'];
if (glyphCanvases.length !== KEYS.length) throw new Error(`glyphs: ${glyphCanvases.length} canvases with text`);
glyphCanvases.forEach((c, i) => cases.push({ name: `glyph ${KEYS[i]}`, input: {}, output: tapeOf(c) }));
report(writeGolden('models/canvas-huey.json', { module: 'game/js/hueymodel.js classic decals + hueygeo.js glyphs() (hueyhifi.js bake)', cases }));
