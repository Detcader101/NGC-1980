// img.mjs in.jpg out.png rot(0|90|180|270) [x y w h (in rotated px)] [scale]
// rotates (clockwise) then crops then scales; writes PNG. Run from a dir that resolves puppeteer-core.
import fs from 'node:fs';
import { createRequire } from 'node:module';
import { pathToFileURL } from 'node:url';
const puppeteer = (await import(pathToFileURL(createRequire(process.cwd() + '/').resolve('puppeteer-core')).href)).default;
const [inp, out, rot = '0', x = '0', y = '0', w = '0', h = '0', sc = '1'] = process.argv.slice(2);
const b = await puppeteer.launch({ executablePath: process.env.CHROME_PATH, args: ['--no-sandbox'] });
const p = await b.newPage();
const ext = inp.endsWith('.png') ? 'png' : 'jpeg';
const data = await p.evaluate(async (src, rot, x, y, w, h, sc, OUTJPG) => {
  const im = new Image(); im.src = src; await im.decode();
  const r = document.createElement('canvas'); const odd = Math.abs(rot % 180) === 90;
  r.width = odd ? im.height : im.width; r.height = odd ? im.width : im.height;
  const c = r.getContext('2d'); c.fillStyle = '#fff'; c.fillRect(0, 0, r.width, r.height); c.translate(r.width / 2, r.height / 2); c.rotate(rot * Math.PI / 180); c.drawImage(im, -im.width / 2, -im.height / 2);
  if (!w) { w = r.width - x; h = r.height - y; }
  const o = document.createElement('canvas'); o.width = Math.round(w * sc); o.height = Math.round(h * sc);
  const oc = o.getContext('2d'); oc.imageSmoothingQuality = 'high'; oc.drawImage(r, x, y, w, h, 0, 0, o.width, o.height);
  return o.toDataURL(OUTJPG ? 'image/jpeg' : 'image/png', 0.9);
}, `data:image/${ext};base64,` + fs.readFileSync(inp).toString('base64'), +rot, +x, +y, +w, +h, +sc, out.endsWith('.jpg'));
fs.writeFileSync(out, Buffer.from(data.split(',')[1], 'base64'));
await b.close();
