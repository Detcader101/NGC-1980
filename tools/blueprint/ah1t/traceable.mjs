// traceable.mjs: NAVAIR 01-H1AAB-1 fig. 1-2 (the page as a grey raster from the archive.org scan, 2519 x 3306) ->
// the traceable copy the tracer reads. Writes a PNG. Three edits, each so that the flood fill finds the body:
//   1. the top view: the two main rotor blades lie over it, the forward one over the right (upper) half forward of
//      the hub, the aft one over the left (lower) half aft of it: each half is replaced by its clean mirror image
//      about the centre line (py 1541); the aircraft is symmetric there but for the tail rotor, which is not traced
//   2. the side view's tail rotor disc circle (centre 1860, 2355, r 146) erased where no body line crosses it
//   3. the side view under the body: the skids, the ground line and everything below py 2604 whitened (they closed
//      the space under the belly), and the dimension arrows that touch the outline (1 ft 8 in, 3 ft 6 in, 4 ft 1 in,
//      4 ft 6 in) cut back to their labels; the nose extension line (px 511.5) above the nose
//   node traceable.mjs <page.gray> <out.png>   (<page.gray> with <page.gray>.hdr "W H": the min channel, 8 bit)
import fs from 'node:fs'; import zlib from 'node:zlib';
const [g, out] = process.argv.slice(2);
const [W, H] = fs.readFileSync(g + '.hdr', 'utf8').trim().split(' ').map(Number); const d = Buffer.from(fs.readFileSync(g));
const TOP = { cy: 1541, hubX: 1067, x0: 540, x1: 2100, y0: 1380, y1: 1700 };
for (let x = TOP.x0; x <= TOP.x1; x++) for (let k = 1; k <= TOP.cy - TOP.y0; k++) {
  const up = (TOP.cy - k) * W + x, dn = (TOP.cy + k) * W + x;
  if (x < TOP.hubX) d[up] = d[dn]; else d[dn] = d[up];
}
const C = { cx: 1860, cy: 2355, r: 146, keep: [[100, 150], [220, 230], [345, 355]] };
for (let y = C.cy - C.r - 8; y <= C.cy + C.r + 8; y++) for (let x = C.cx - C.r - 8; x <= C.cx + C.r + 8; x++) {
  const r = Math.hypot(x - C.cx, y - C.cy); if (Math.abs(r - C.r) > 5) continue;
  let a = Math.atan2(y - C.cy, x - C.cx) * 180 / Math.PI; if (a < 0) a += 360;
  if (!C.keep.some(([p, q]) => a >= p && a <= q)) d[y * W + x] = 255;
}
const WHITE = [[480, 2604, 2010, 2660], [1205, 2582, 1232, 2604], [1645, 2410, 1666, 2466], [1590, 2560, 1620, 2604], [1850, 2560, 1872, 2604], [509, 2280, 514, 2485],
  // the top view: the skid tubes clear of the stub wing (they closed the space between the cross tubes, the body and the wing)
  [780, 1425, 1010, 1460], [780, 1622, 1010, 1665], [1108, 1425, 1170, 1460], [1108, 1622, 1170, 1665]];
for (const [x0, y0, x1, y1] of WHITE) for (let y = y0; y <= y1; y++) for (let x = x0; x <= x1; x++) d[y * W + x] = 255;
const raw = Buffer.alloc((W + 1) * H); for (let y = 0; y < H; y++) { raw[y * (W + 1)] = 0; d.copy(raw, y * (W + 1) + 1, y * W, y * W + W); }
const crcT = []; for (let n = 0; n < 256; n++) { let c = n; for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1; crcT[n] = c >>> 0; }
const crc = (b) => { let c = 0xffffffff; for (const v of b) c = crcT[(c ^ v) & 255] ^ (c >>> 8); return (c ^ 0xffffffff) >>> 0; };
const chunk = (t, data) => { const l = Buffer.alloc(4); l.writeUInt32BE(data.length); const td = Buffer.concat([Buffer.from(t), data]); const c = Buffer.alloc(4); c.writeUInt32BE(crc(td)); return Buffer.concat([l, td, c]); };
const ih = Buffer.alloc(13); ih.writeUInt32BE(W, 0); ih.writeUInt32BE(H, 4); ih[8] = 8; ih[9] = 0;
fs.writeFileSync(out, Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), chunk('IHDR', ih), chunk('IDAT', zlib.deflateSync(raw, { level: 9 })), chunk('IEND', Buffer.alloc(0))]));
console.log('wrote', out, W, H);
