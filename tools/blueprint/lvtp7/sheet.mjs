// sheet.mjs out.png scale rot "x0,x1;x0,x1" y0 y1 page1.jpg page2.jpg ... : per page, rotate, crop each column band, stack bands
// side by side, pages side by side, label with the file name.
import fs from 'node:fs';
import path from 'node:path';
import { createRequire } from 'node:module';
import { pathToFileURL } from 'node:url';
const puppeteer = (await import(pathToFileURL(createRequire(process.cwd() + '/').resolve('puppeteer-core')).href)).default;
const [out, sc, rot, bands, y0, y1, ...files] = process.argv.slice(2);
const B = bands.split(';').map(s => s.split(',').map(Number));
const b = await puppeteer.launch({ executablePath: process.env.CHROME_PATH, args: ['--no-sandbox'] });
const p = await b.newPage();
const srcs = files.map(f => ['data:image/jpeg;base64,' + fs.readFileSync(f).toString('base64'), path.basename(f)]);
const data = await p.evaluate(async (srcs, sc, rot, B, y0, y1) => {
  const bw = B.reduce((a, [x0, x1]) => a + x1 - x0 + 10, 0), h = y1 - y0;
  const o = document.createElement('canvas'); o.width = Math.round(bw * sc * srcs.length); o.height = Math.round((h + 40) * sc);
  const oc = o.getContext('2d'); oc.fillStyle = '#fff'; oc.fillRect(0, 0, o.width, o.height);
  let k = 0;
  for (const [src, name] of srcs) {
    const im = new Image(); im.src = src; await im.decode();
    const r = document.createElement('canvas'); const odd = rot % 180 !== 0;
    r.width = odd ? im.height : im.width; r.height = odd ? im.width : im.height;
    const c = r.getContext('2d'); c.translate(r.width / 2, r.height / 2); c.rotate(rot * Math.PI / 180); c.drawImage(im, -im.width / 2, -im.height / 2);
    let x = k * bw * sc;
    oc.fillStyle = '#c00'; oc.font = `${Math.round(30 * sc)}px sans-serif`; oc.fillText(name, x + 4, 30 * sc);
    for (const [x0, x1] of B) { oc.drawImage(r, x0, y0, x1 - x0, h, x, 40 * sc, (x1 - x0) * sc, h * sc); x += (x1 - x0 + 10) * sc; }
    oc.fillStyle = '#888'; oc.fillRect(k * bw * sc + bw * sc - 3, 0, 3, o.height);
    k++;
  }
  return o.toDataURL('image/png');
}, srcs, +sc, +rot, B, +y0, +y1);
fs.writeFileSync(out, Buffer.from(data.split(',')[1], 'base64'));
await b.close();
