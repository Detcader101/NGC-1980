#!/usr/bin/env node
// node tools/pic/crop.mjs in.png out.png x y w h [k]: a region of a picture, enlarged k times.
import { read, write, crop } from './png.mjs';
const [, , i, o, x, y, w, h, k = 1] = process.argv;
write(o, crop(read(i), +x, +y, +w, +h, +k));
