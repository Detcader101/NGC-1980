#!/usr/bin/env node
// envtrace.mjs: trace the outer envelope of a line plot per column (side, top) or per row (front), for drawings whose
// outlines are too broken for trace3view.mjs's flood fill (the BRL ARBRL-TR-02083 CALCOMP plots of the LVTP-7, scanned:
// dashed and faded lines leak the flood). Output in trace3view.mjs's JSON format (side: {z, top, bottom}, top: {z, hw},
// front: {y, left, right}), so loft and fit read it the same way.
//
//   CHROME_PATH=<chrome> node envtrace.mjs config.json [--debug out.png]     (run where puppeteer-core resolves)
//
// Method: threshold (darkest channel < threshold); drop 8-connected specks under `minArea` px; per column (row) inside the
// window take the first and last dark pixel (the envelope: these views are convex along the scan direction, the turret on
// the roof and the tracks under the hull included); the line's centre is taken (half the line width `half` px in).
// `exclude` station ranges come out null (the MG barrel, a lifting eye), bridged later by the loft sampler.
// config: { image, out, source, frame, threshold, minArea, half,
//   side:  { x0, x1, rows:[y0,y1], s, zAtX0, groundPx, yGround, exclude:{top:[[z0,z1]],bottom:[]} },
//   top:   { x0, x1, rows:[y0,y1], s, sz, xRef, zRef, centrePx, exclude:[[z0,z1]] }, (hw = the larger half from centrePx;
//          sz: px/m along z when the scan is not square, default s)
//   front: { rows:[y0,y1], cols:[x0,x1], s, centrePx, groundPx, yGround } }
import fs from 'node:fs';
import path from 'node:path';
import { createRequire } from 'node:module';
import { pathToFileURL } from 'node:url';
const puppeteer = (await import(pathToFileURL(createRequire(process.cwd() + '/').resolve('puppeteer-core')).href)).default;
const cfgPath = process.argv[2];
const cfg = JSON.parse(fs.readFileSync(cfgPath, 'utf8')), base = path.dirname(path.resolve(cfgPath));
const di = process.argv.indexOf('--debug'), dbg = di > 0 ? process.argv[di + 1] : null;
const img = path.resolve(base, cfg.image), out = path.resolve(base, cfg.out);
const browser = await puppeteer.launch({ executablePath: process.env.CHROME_PATH, args: ['--no-sandbox'] });
const page = await browser.newPage();
const res = await page.evaluate(async (src, cfg, wantDbg) => {
  const im = new Image(); im.src = src; await im.decode();
  const W = im.width, H = im.height, cv = document.createElement('canvas'); cv.width = W; cv.height = H;
  const cx = cv.getContext('2d'); cx.drawImage(im, 0, 0); const px = cx.getImageData(0, 0, W, H).data;
  const thr = cfg.threshold ?? 150, minA = cfg.minArea ?? 12, half = cfg.half ?? 1;
  const dark = new Uint8Array(W * H); for (let i = 0; i < W * H; i++) dark[i] = Math.min(px[i * 4], px[i * 4 + 1], px[i * 4 + 2]) < thr ? 1 : 0;
  const lab = new Int32Array(W * H).fill(-1), st = [];
  for (let i = 0; i < W * H; i++) if (dark[i] && lab[i] < 0) {
    const comp = [i]; lab[i] = i; st.push(i);
    while (st.length) { const k = st.pop(), x = k % W, y = (k - x) / W;
      for (let dy = -1; dy <= 1; dy++) for (let dx = -1; dx <= 1; dx++) { const X = x + dx, Y = y + dy; if (X < 0 || Y < 0 || X >= W || Y >= H) continue; const j = Y * W + X; if (dark[j] && lab[j] < 0) { lab[j] = i; st.push(j); comp.push(j); } } }
    if (comp.length < minA) for (const k of comp) dark[k] = 0;
  }
  const D = (x, y) => x >= 0 && y >= 0 && x < W && y < H && dark[y * W + x];
  const ex = (z, list) => (list || []).some(([a, b]) => z >= a && z <= b);
  const r4 = v => +v.toFixed(4), result = {}, marks = [];
  const colExt = (x, y0, y1) => { let a = -1, b = -1; for (let y = y0; y <= y1; y++) if (D(x, y)) { if (a < 0) a = y; b = y; } return a < 0 ? null : [a + half, b - half]; };
  const rowExt = (y, x0, x1) => { let a = -1, b = -1; for (let x = x0; x <= x1; x++) if (D(x, y)) { if (a < 0) a = x; b = x; } return a < 0 ? null : [a + half, b - half]; };
  if (cfg.side) {
    const S = cfg.side, zOf = x => (x - S.x0) / S.s + S.zAtX0, yOf = py => (S.groundPx - py) / S.s + S.yGround, side = [];
    for (let x = S.x0; x <= S.x1; x++) { const z = zOf(x), r = colExt(x, S.rows[0], S.rows[1]); if (r) marks.push([x, r[0]], [x, r[1]]);
      side.push({ z: r4(z), top: r && !ex(z, S.exclude?.top) ? r4(yOf(r[0])) : null, bottom: r && !ex(z, S.exclude?.bottom) ? r4(yOf(r[1])) : null }); }
    result.side = side;
  }
  if (cfg.top) {
    const T = cfg.top, zOf = x => (x - T.xRef) / (T.sz ?? T.s) + T.zRef, top = [];
    for (let x = T.x0; x <= T.x1; x++) { const z = zOf(x), r = colExt(x, T.rows[0], T.rows[1]); if (r) marks.push([x, r[0]], [x, r[1]]);
      const hw = r ? Math.max(T.centrePx - r[0], r[1] - T.centrePx) / T.s : null;
      top.push({ z: r4(z), hw: hw != null && !ex(z, T.exclude) ? r4(hw) : null, l: r ? r4((r[1] - T.centrePx) / T.s) : null, r: r ? r4((T.centrePx - r[0]) / T.s) : null }); }
    result.top = top;
  }
  if (cfg.front) {
    const F = cfg.front, yOf = py => (F.groundPx - py) / F.s + F.yGround, front = [];
    for (let py = F.rows[0]; py <= F.rows[1]; py++) { const r = rowExt(py, F.cols[0], F.cols[1]); if (r) marks.push([r[0], py], [r[1], py]);
      front.push({ y: r4(yOf(py)), left: r ? r4((F.centrePx - r[0]) / F.s) : null, right: r ? r4((r[1] - F.centrePx) / F.s) : null }); }
    result.front = front;
  }
  if (wantDbg) { const id = cx.getImageData(0, 0, W, H);
    for (let i = 0; i < W * H; i++) if (!dark[i] && id.data[i * 4] < thr) { id.data[i * 4] = 255; id.data[i * 4 + 1] = 200; id.data[i * 4 + 2] = 200; }
    for (const [x, y] of marks) { const i = (Math.round(y) * W + Math.round(x)) * 4; id.data[i] = 0; id.data[i + 1] = 90; id.data[i + 2] = 255; }
    cx.putImageData(id, 0, 0); result.dbgUrl = cv.toDataURL('image/png'); }
  result.W = W; result.H = H; return result;
}, 'data:image/png;base64,' + fs.readFileSync(img).toString('base64'), cfg, !!dbg);
await browser.close();
if (dbg) fs.writeFileSync(dbg, Buffer.from(res.dbgUrl.split(',')[1], 'base64'));
const outJson = { source: cfg.source || cfg.image, frame: cfg.frame || '', calibration: { side: cfg.side, top: cfg.top, front: cfg.front }, side: res.side, top: res.top, front: res.front };
fs.writeFileSync(out, JSON.stringify(outJson));
const n = a => a ? a.filter(s => (s.top ?? s.hw ?? s.left) != null).length + '/' + a.length : '-';
console.log(`traced ${path.basename(img)} (${res.W}x${res.H}): side ${n(res.side)}, top ${n(res.top)}, front ${n(res.front)} -> ${out}`);
