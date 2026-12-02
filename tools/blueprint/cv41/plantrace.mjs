#!/usr/bin/env node
// plantrace.mjs (ngc/look-carrier): trace a carrier's flight-deck PLAN (an asymmetric outline: angled deck to port,
// island and elevators to starboard) into per-column port and starboard edges. The skill's trace3view.mjs traces a
// symmetric half-width; a carrier deck is not symmetric, so this keeps both edges.
//   CHROME_PATH=... node plantrace.mjs <image> <out.json> [--debug dbg.png] [--thr 150] [--dilate 1]
// Image: plan view, bow LEFT, starboard UP. Output: { W, H, cols: [{ x, top, bot }] } in image px (top = starboard
// edge, bot = port edge; null where the column has no deck), plus the outline's extent.
import fs from 'node:fs';
import path from 'node:path';
import puppeteer from 'puppeteer-core';
const [img, outp] = process.argv.slice(2), arg = k => { const i = process.argv.indexOf(k); return i > 0 ? process.argv[i + 1] : null; };
const thr = +(arg('--thr') || 150), R = +(arg('--dilate') || 1), dbg = arg('--debug');
const browser = await puppeteer.launch({ executablePath: process.env.CHROME_PATH, args: ['--no-sandbox'] });
const page = await browser.newPage();
const res = await page.evaluate(async (src, thr, R, wantDbg) => {
  const im = new Image(); im.src = src; await im.decode();
  const W = im.width, H = im.height, cv = document.createElement('canvas'); cv.width = W; cv.height = H;
  const cx = cv.getContext('2d'); cx.drawImage(im, 0, 0); const px = cx.getImageData(0, 0, W, H).data;
  const wall = new Uint8Array(W * H);
  for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) { const i = (y * W + x) * 4; if (Math.min(px[i], px[i + 1], px[i + 2]) < thr && px[i + 3] > 100) for (let dy = -R; dy <= R; dy++) for (let dx = -R; dx <= R; dx++) { const X = x + dx, Y = y + dy; if (X >= 0 && Y >= 0 && X < W && Y < H) wall[Y * W + X] = 1; } }
  const bg = new Uint8Array(W * H), st = [];
  const push = (x, y) => { const i = y * W + x; if (!wall[i] && !bg[i]) { bg[i] = 1; st.push(i); } };
  for (let x = 0; x < W; x++) { push(x, 0); push(x, H - 1); } for (let y = 0; y < H; y++) { push(0, y); push(W - 1, y); }
  while (st.length) { const i = st.pop(), x = i % W, y = (i - x) / W; if (x > 0) push(x - 1, y); if (x < W - 1) push(x + 1, y); if (y > 0) push(x, y - 1); if (y < H - 1) push(x, y + 1); }
  const cols = []; let x0 = -1, x1 = -1;
  for (let x = 0; x < W; x++) { let a = -1, b = -1; for (let y = 0; y < H; y++) if (!bg[y * W + x]) { if (a < 0) a = y; b = y; } cols.push(a < 0 ? { x, top: null, bot: null } : { x, top: a + R, bot: b - R }); if (a >= 0) { if (x0 < 0) x0 = x; x1 = x; } }
  let dbgUrl = null;
  if (wantDbg) { const o = cx.getImageData(0, 0, W, H); for (let i = 0; i < W * H; i++) if (!bg[i]) { o.data[i * 4 + 2] = 255; o.data[i * 4] *= 0.6; } cx.putImageData(o, 0, 0); dbgUrl = cv.toDataURL('image/png'); }
  return { W, H, x0, x1, cols, dbgUrl };
}, 'data:image/png;base64,' + fs.readFileSync(img).toString('base64'), thr, R, !!dbg);
await browser.close();
if (dbg) fs.writeFileSync(dbg, Buffer.from(res.dbgUrl.split(',')[1], 'base64'));
delete res.dbgUrl;
fs.writeFileSync(outp, JSON.stringify({ source: path.basename(img), thr, dilate: R, ...res }));
console.log('extent px', res.x0, res.x1, 'W', res.W, 'H', res.H);
