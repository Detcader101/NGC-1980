// runs.mjs img "c1,c2,..." [rows|cols] [thr]: the dark runs (start-end px) along each listed column (or row, with
// `rows`): where the drawing's lines cross it. Run where puppeteer-core resolves.
import fs from 'node:fs';
import { createRequire } from 'node:module';
import { pathToFileURL } from 'node:url';
const puppeteer = (await import(pathToFileURL(createRequire(process.cwd() + '/').resolve('puppeteer-core')).href)).default;
const [img, list, mode = 'cols', thr = '150'] = process.argv.slice(2);
const b = await puppeteer.launch({ executablePath: process.env.CHROME_PATH, args: ['--no-sandbox'] });
const p = await b.newPage();
const r = await p.evaluate(async (src, L, rowsMode, thr) => {
  const im = new Image(); im.src = src; await im.decode();
  const c = document.createElement('canvas'); c.width = im.width; c.height = im.height;
  const x = c.getContext('2d'); x.drawImage(im, 0, 0); const d = x.getImageData(0, 0, im.width, im.height).data;
  const dark = (i, j) => Math.min(d[(j * im.width + i) * 4], d[(j * im.width + i) * 4 + 1], d[(j * im.width + i) * 4 + 2]) < thr;
  return L.map(k => { const n = rowsMode ? im.width : im.height, out = []; let s = -1;
    for (let t = 0; t <= n; t++) { const v = t < n && (rowsMode ? dark(t, k) : dark(k, t)); if (v && s < 0) s = t; if (!v && s >= 0) { out.push(s === t - 1 ? `${s}` : `${s}-${t - 1}`); s = -1; } }
    return `${rowsMode ? 'row' : 'col'} ${k}: ${out.join(' ')}`; });
}, 'data:image/jpeg;base64,' + fs.readFileSync(img).toString('base64'), list.split(',').map(Number), mode === 'rows', +thr);
console.log(r.join('\n'));
await b.close();
