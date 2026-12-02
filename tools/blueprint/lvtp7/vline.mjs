// vline.mjs img.png x0 x1 y0 y1 [thr]: dark-pixel count per column in the window (find vertical lines)
import fs from 'node:fs';
import { createRequire } from 'node:module';
import { pathToFileURL } from 'node:url';
const puppeteer = (await import(pathToFileURL(createRequire(process.cwd() + '/').resolve('puppeteer-core')).href)).default;
const [img, x0, x1, y0, y1, thr = '150'] = process.argv.slice(2);
const b = await puppeteer.launch({ executablePath: process.env.CHROME_PATH, args: ['--no-sandbox'] });
const p = await b.newPage();
const r = await p.evaluate(async (src, x0, x1, y0, y1, thr) => {
  const im = new Image(); im.src = src; await im.decode();
  const c = document.createElement('canvas'); c.width = im.width; c.height = im.height;
  const x = c.getContext('2d'); x.drawImage(im, 0, 0); const d = x.getImageData(0, 0, im.width, im.height).data;
  const out = []; for (let i = x0; i <= x1; i++) { let n = 0; for (let j = y0; j <= y1; j++) if (d[(j * im.width + i) * 4] < thr) n++; out.push([i, n]); } return out;
}, 'data:image/png;base64,' + fs.readFileSync(img).toString('base64'), +x0, +x1, +y0, +y1, +thr);
console.log(r.filter(([, n]) => n > 0).map(([i, n]) => `${i}:${n}`).join(' '));
await b.close();
