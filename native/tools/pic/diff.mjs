#!/usr/bin/env node
// node tools/pic/diff.mjs a.png b.png [out.png]: how two pictures differ and where (out.png: the difference x 8).
import { read, write } from './png.mjs';
const [a, b] = [read(process.argv[2]), read(process.argv[3])];
let sum = 0, max = 0, n = 0, x0 = 1e9, y0 = 1e9, x1 = -1, y1 = -1;
const out = new Uint8Array(a.w * a.h * 4);
for (let y = 0; y < a.h; y++) for (let x = 0; x < a.w; x++) {
  const i = (y * a.w + x) * 4;
  const d = Math.max(Math.abs(a.data[i] - b.data[i]), Math.abs(a.data[i + 1] - b.data[i + 1]), Math.abs(a.data[i + 2] - b.data[i + 2]));
  sum += d; max = Math.max(max, d);
  if (d > 6) { n++; x0 = Math.min(x0, x); y0 = Math.min(y0, y); x1 = Math.max(x1, x); y1 = Math.max(y1, y); }
  const v = Math.min(255, d * 8); out[i] = v; out[i + 1] = v; out[i + 2] = v; out[i + 3] = 255;
}
console.log(`mean ${(sum / (a.w * a.h)).toFixed(3)} max ${max}; ${n} pixels differ by more than 6, in x ${x0}..${x1}, y ${y0}..${y1}`);
if (process.argv[4]) write(process.argv[4], { w: a.w, h: a.h, data: out });
