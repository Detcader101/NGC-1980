#!/usr/bin/env node
// crop.mjs - crop (and magnify) a region of a PNG / JPG with headless Chrome (no image libraries needed).
//   CHROME_PATH=... node crop.mjs in.png out.png x y w h [scale]      (x y w h in source pixels)
import fs from 'node:fs';
import path from 'node:path';
import puppeteer from 'puppeteer-core';
const [inp, out, x, y, w, h, scale = '1'] = process.argv.slice(2);
if (!inp || !out || !h) { console.error('usage: node crop.mjs in.png out.png x y w h [scale]'); process.exit(1); }
const ext = path.extname(inp).slice(1).replace('jpg', 'jpeg');
const src = `data:image/${ext};base64,` + fs.readFileSync(path.resolve(inp)).toString('base64');
const W = Math.round(+w * +scale), H = Math.round(+h * +scale);
const html = `<html><body style="margin:0;background:#fff"><canvas id="c" width="${W}" height="${H}"></canvas><script>
  const im = new Image(); im.onload = () => { const c = document.getElementById('c').getContext('2d'); c.imageSmoothingQuality = 'high'; c.drawImage(im, ${+x}, ${+y}, ${+w}, ${+h}, 0, 0, ${W}, ${H}); document.title = 'done'; }; im.src = ${JSON.stringify(src)};
</script></body></html>`;
const browser = await puppeteer.launch({ executablePath: process.env.CHROME_PATH, args: ['--no-sandbox'] });
const page = await browser.newPage();
await page.setViewport({ width: W, height: H });
await page.setContent(html, { waitUntil: 'load' });
await page.waitForFunction(() => document.title === 'done', { timeout: 30000 });
await page.screenshot({ path: out, clip: { x: 0, y: 0, width: W, height: H } });
await browser.close();
console.log('wrote', out, W + 'x' + H);
