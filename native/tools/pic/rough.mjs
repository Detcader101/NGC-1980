#!/usr/bin/env node
// node tools/pic/rough.mjs file x y w h: how uneven a region is (the mean absolute difference in green between a pixel
// and the one four to its right): banding and hatching show as a number well above a flat surface's.
import { read } from './png.mjs';
const [, , f, x, y, w, h] = process.argv;
const img = read(f);
let s = 0, n = 0;
for (let j = +y; j < +y + +h; j++) for (let i = +x; i < +x + +w - 4; i++) { const o = (j * img.w + i) * 4; s += Math.abs(img.data[o + 1] - img.data[o + 17]); n++; }
console.log(f.split('/').pop(), 'unevenness', (s / n).toFixed(2));
