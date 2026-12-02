// prep.mjs in.jpg out.(png|jpg) deg mirror(0|1) x y w h : rotate by `deg` (clockwise, about the page centre: the
// deskew), mirror left-right if asked (the drawings put the bow on the right; the tracer wants it on the left), then crop
// (x y w h in the rotated, mirrored page's pixels); then blank (paint white) the rectangles 'x,y,w,h;...' given as the
// ninth argument, in the cropped picture's pixels (the artist's signature, a page number: not the vehicle). Run where puppeteer-core resolves (CHROME_PATH=...).
import fs from 'node:fs';
import { createRequire } from 'node:module';
import { pathToFileURL } from 'node:url';
const puppeteer = (await import(pathToFileURL(createRequire(process.cwd() + '/').resolve('puppeteer-core')).href)).default;
const [inp, out, deg = '0', mir = '0', x = '0', y = '0', w = '0', h = '0', blank = ''] = process.argv.slice(2);
const BL = blank ? blank.split(';').map(r => r.split(',').map(Number)) : [];
const b = await puppeteer.launch({ executablePath: process.env.CHROME_PATH, args: ['--no-sandbox'] });
const p = await b.newPage();
const data = await p.evaluate(async (src, deg, mir, x, y, w, h, jpg, BL) => {
  const im = new Image(); im.src = src; await im.decode();
  const r = document.createElement('canvas'); r.width = im.width; r.height = im.height;
  const c = r.getContext('2d'); c.fillStyle = '#fff'; c.fillRect(0, 0, r.width, r.height);
  c.translate(r.width / 2, r.height / 2); if (mir) c.scale(-1, 1); c.rotate(deg * Math.PI / 180);
  c.drawImage(im, -im.width / 2, -im.height / 2);
  if (!w) { w = r.width - x; h = r.height - y; }
  const o = document.createElement('canvas'); o.width = w; o.height = h;
  const oc = o.getContext('2d'); oc.drawImage(r, x, y, w, h, 0, 0, w, h);
  oc.fillStyle = '#fff'; for (const [a, b2, c2, d] of BL) oc.fillRect(a, b2, c2, d);
  return o.toDataURL(jpg ? 'image/jpeg' : 'image/png', 0.92);
}, 'data:image/jpeg;base64,' + fs.readFileSync(inp).toString('base64'), +deg, +mir, +x, +y, +w, +h, out.endsWith('.jpg'), BL);
fs.writeFileSync(out, Buffer.from(data.split(',')[1], 'base64'));
await b.close();
