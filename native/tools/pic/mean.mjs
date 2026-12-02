#!/usr/bin/env node
// node tools/pic/mean.mjs file x y w h: the mean colour of a region (0..255 a channel).
import { read } from './png.mjs';
const [, , f, x, y, w, h] = process.argv;
const img = read(f);
let r = 0, g = 0, b = 0, n = 0;
for (let j = +y; j < +y + +h; j++) for (let i = +x; i < +x + +w; i++) { const o = (j * img.w + i) * 4; r += img.data[o]; g += img.data[o + 1]; b += img.data[o + 2]; n++; }
console.log(f.split('/').pop(), (r / n).toFixed(1), (g / n).toFixed(1), (b / n).toFixed(1));
