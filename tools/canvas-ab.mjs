#!/usr/bin/env node
// canvas-ab.mjs - the native rasteriser against a browser's canvas, on the same drawing.
//
// ngc-canvas records the game's 2D drawing calls (a tape); ngc-raster turns a tape into pixels for the native
// program. This tool replays the same tape on a real <canvas> in headless Chrome and compares the two pictures.
//
//   cd native && cargo run -p ngc-raster --example face -- /tmp/ab <font dir>     # writes face.png + face.replay.json
//   CHROME_PATH=<chrome> node tools/canvas-ab.mjs /tmp/ab/face.replay.json /tmp/ab/face.png [/tmp/ab/face-ab.png]
//
// Prints the mean absolute difference per colour channel (0..255, both pictures over black), the share of pixels
// whose worst channel differs by more than 24, and the bounding box of those pixels; writes native | chrome |
// difference x 4 side by side. The two can only agree if they use the same fonts: give the native side the browser's
// font folder (the example's second argument).
import fs from 'node:fs';
import path from 'node:path';
import zlib from 'node:zlib';
import { createRequire } from 'node:module';
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const HERE = path.dirname(fileURLToPath(import.meta.url));
function loadPuppeteer() {
  // this worktree's tools/node_modules, else the main checkout's (worktrees share one install)
  const roots = [HERE];
  try { roots.push(path.join(path.dirname(execFileSync('git', ['-C', HERE, 'rev-parse', '--path-format=absolute', '--git-common-dir'], { encoding: 'utf8' }).trim()), 'tools')); } catch { /* not a git checkout */ }
  for (const r of roots) { try { return createRequire(path.join(r, 'x.js'))('puppeteer-core'); } catch { /* next */ } }
  throw new Error('puppeteer-core not found (npm install in tools/)');
}

// ---- PNG: 8-bit RGBA, non-interlaced (what a canvas and ngc-raster write)
function decodePng(buf) {
  let o = 8, w = 0, h = 0, type = 0; const idat = [];
  while (o < buf.length) {
    const len = buf.readUInt32BE(o), t = buf.toString('latin1', o + 4, o + 8), body = buf.subarray(o + 8, o + 8 + len);
    if (t === 'IHDR') { w = body.readUInt32BE(0); h = body.readUInt32BE(4); type = body[9]; if (body[8] !== 8 || (type !== 6 && type !== 2) || body[12] !== 0) throw new Error('png: only 8-bit RGB / RGBA, not interlaced'); }
    if (t === 'IDAT') idat.push(body);
    o += 12 + len;
  }
  const bpp = type === 6 ? 4 : 3, raw = zlib.inflateSync(Buffer.concat(idat)), stride = w * bpp, out = new Uint8Array(w * h * 4), cur = new Uint8Array(stride), prev = new Uint8Array(stride);
  for (let y = 0; y < h; y++) {
    const f = raw[y * (stride + 1)], line = raw.subarray(y * (stride + 1) + 1, (y + 1) * (stride + 1));
    for (let i = 0; i < stride; i++) {
      const a = i >= bpp ? cur[i - bpp] : 0, b = prev[i], c = i >= bpp ? prev[i - bpp] : 0;
      let p = 0;
      if (f === 1) p = a; else if (f === 2) p = b; else if (f === 3) p = (a + b) >> 1;
      else if (f === 4) { const q = a + b - c, pa = Math.abs(q - a), pb = Math.abs(q - b), pc = Math.abs(q - c); p = pa <= pb && pa <= pc ? a : pb <= pc ? b : c; }
      cur[i] = (line[i] + p) & 255;
    }
    for (let x = 0; x < w; x++) { out[(y * w + x) * 4] = cur[x * bpp]; out[(y * w + x) * 4 + 1] = cur[x * bpp + 1]; out[(y * w + x) * 4 + 2] = cur[x * bpp + 2]; out[(y * w + x) * 4 + 3] = bpp === 4 ? cur[x * bpp + 3] : 255; }
    prev.set(cur);
  }
  return { w, h, data: out };
}
function encodePng(w, h, rgba) {
  const raw = Buffer.alloc((w * 4 + 1) * h);
  for (let y = 0; y < h; y++) Buffer.from(rgba.buffer, rgba.byteOffset + y * w * 4, w * 4).copy(raw, y * (w * 4 + 1) + 1);
  const crcT = Array.from({ length: 256 }, (_, n) => { let c = n; for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1; return c >>> 0; });
  const crc = b => { let c = 0xffffffff; for (const v of b) c = crcT[(c ^ v) & 255] ^ (c >>> 8); return (c ^ 0xffffffff) >>> 0; };
  const chunk = (t, body) => { const head = Buffer.concat([Buffer.from(t, 'latin1'), body]), out = Buffer.alloc(body.length + 12); out.writeUInt32BE(body.length, 0); head.copy(out, 4); out.writeUInt32BE(crc(head), body.length + 8); return out; };
  const ihdr = Buffer.alloc(13); ihdr.writeUInt32BE(w, 0); ihdr.writeUInt32BE(h, 4); ihdr.set([8, 6, 0, 0, 0], 8);
  return Buffer.concat([Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]), chunk('IHDR', ihdr), chunk('IDAT', zlib.deflateSync(raw)), chunk('IEND', Buffer.alloc(0))]);
}

// ---- the tape on a real canvas (runs in the page)
function replayInPage(tape) {
  const PROPS = new Set(['fillStyle', 'strokeStyle', 'lineWidth', 'lineCap', 'lineJoin', 'miterLimit', 'lineDashOffset', 'font', 'textAlign', 'textBaseline', 'globalAlpha', 'globalCompositeOperation', 'shadowBlur', 'shadowColor', 'imageSmoothingEnabled', 'filter']);
  const num = v => v === null ? NaN : v;   // a null in a tape is a number JSON could not carry
  const draw = t => {
    const cv = document.createElement('canvas'); cv.width = t.width; cv.height = t.height;
    const c = cv.getContext('2d'), grads = [];
    for (const [name, ...a] of t.ops) {
      if (PROPS.has(name)) { c[name] = a[0] && typeof a[0] === 'object' ? grads[a[0].gradient] : a[0]; continue; }
      if (name === 'createLinearGradient' || name === 'createRadialGradient') { grads.push(c[name](...a.map(num))); continue; }
      if (name === 'addColorStop') { grads[a[0]].addColorStop(a[1], a[2]); continue; }
      if (name === 'drawImage') { c.drawImage(draw(a[0].tape), ...a.slice(1).map(num)); continue; }
      if (name === 'putImageData') { const d = c.createImageData(a[0].width, a[0].height); d.data.set(a[0].data); c.putImageData(d, a[1], a[2]); continue; }
      if (name === 'setLineDash') { c.setLineDash(a[0]); continue; }
      if (name === 'fillText' || name === 'strokeText') { c[name](a[0], ...a.slice(1).map(num)); continue; }
      c[name](...a.map(v => typeof v === 'number' || v === null ? num(v) : v));
    }
    return cv;
  };
  return draw(tape).toDataURL('image/png');
}

const [tapeFile, nativeFile, outFile] = process.argv.slice(2);
if (!tapeFile || !nativeFile) { console.error('usage: canvas-ab.mjs <tape.replay.json> <native.png> [side-by-side.png]'); process.exit(2); }
const exe = [process.env.CHROME_PATH, 'C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe', 'C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe'].filter(Boolean).find(p => fs.existsSync(p));
if (!exe) { console.error('no Chrome found: set CHROME_PATH'); process.exit(2); }
const puppeteer = loadPuppeteer();
const browser = await puppeteer.launch({ executablePath: exe, headless: 'new', args: ['--no-first-run', '--no-default-browser-check'] });
let chrome;
try {
  const page = await browser.newPage();
  await page.setContent('<!doctype html><title>canvas a/b</title>');
  const url = await page.evaluate(replayInPage, JSON.parse(fs.readFileSync(tapeFile, 'utf8')));
  chrome = decodePng(Buffer.from(url.slice(url.indexOf(',') + 1), 'base64'));
  console.log(`browser: ${await browser.version()}`);
} finally { await browser.close(); }
const native = decodePng(fs.readFileSync(nativeFile));
if (native.w !== chrome.w || native.h !== chrome.h) { console.error(`sizes differ: native ${native.w} x ${native.h}, browser ${chrome.w} x ${chrome.h}`); process.exit(1); }
const { w, h } = native, n = w * h, over = (d, i, k) => d[i * 4 + k] * d[i * 4 + 3] / 255;   // over black
let sum = 0, far = 0, worst = 0, x0 = w, y0 = h, x1 = -1, y1 = -1, alpha = 0;
const side = new Uint8Array(w * 3 * h * 4);
for (let i = 0; i < n; i++) {
  let m = 0; const x = i % w, y = (i - x) / w;
  for (let k = 0; k < 3; k++) {
    const a = over(native.data, i, k), b = over(chrome.data, i, k), d = Math.abs(a - b);
    sum += d; m = Math.max(m, d);
    side[(y * w * 3 + x) * 4 + k] = a; side[(y * w * 3 + w + x) * 4 + k] = b; side[(y * w * 3 + 2 * w + x) * 4 + k] = Math.min(255, d * 4);
  }
  for (let s = 0; s < 3; s++) side[(y * w * 3 + s * w + x) * 4 + 3] = 255;
  alpha += Math.abs(native.data[i * 4 + 3] - chrome.data[i * 4 + 3]);
  worst = Math.max(worst, m);
  if (m > 24) { far++; x0 = Math.min(x0, x); x1 = Math.max(x1, x); y0 = Math.min(y0, y); y1 = Math.max(y1, y); }
}
console.log(`${w} x ${h}: mean abs difference ${(sum / n / 3).toFixed(3)} of 255 per channel (alpha ${(alpha / n).toFixed(3)}); ` +
  `${(100 * far / n).toFixed(2)} % of pixels differ by more than 24 (worst ${worst.toFixed(0)})` + (far ? `, within x ${x0}..${x1}, y ${y0}..${y1}` : ''));
if (outFile) { fs.writeFileSync(outFile, encodePng(w * 3, h, side)); console.log(`wrote ${outFile} (native | browser | difference x 4)`); }
