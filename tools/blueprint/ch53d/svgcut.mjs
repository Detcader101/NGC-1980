// svgcut.mjs in.svg out.png scale "sel1;sel2;..." [crop x,y,w,h in svg px] : remove the elements matching each CSS
// selector, then rasterize on white at `scale` (headless Chrome). Prints nothing; writes out.png.
import fs from 'node:fs';
import { createRequire } from 'node:module';
import { pathToFileURL } from 'node:url';
const puppeteer = (await import(pathToFileURL(createRequire(process.cwd() + '/').resolve('puppeteer-core')).href)).default;
const [inp, out, sc = '1', sels = '', crop = ''] = process.argv.slice(2);
const b = await puppeteer.launch({ executablePath: process.env.CHROME_PATH, args: ['--no-sandbox'] });
const p = await b.newPage();
await p.setContent('<html><body style="margin:0">' + fs.readFileSync(inp, 'utf8').replace(/<\?xml[^>]*>/, '') + '</body></html>');
const data = await p.evaluate(async (sels, sc, crop) => {
  const svg = document.querySelector('svg');
  let n = 0; for (const s of sels.split(';').filter(Boolean)) for (const e of svg.querySelectorAll(s)) { e.remove(); n++; }
  const W = +svg.getAttribute('width'), H = +svg.getAttribute('height');
  const [cx, cy, cw, ch] = crop ? crop.split(',').map(Number) : [0, 0, W, H];
  const xml = new XMLSerializer().serializeToString(svg);
  const im = new Image(); im.src = 'data:image/svg+xml;base64,' + btoa(unescape(encodeURIComponent(xml))); await im.decode();
  const c = document.createElement('canvas'); c.width = Math.round(cw * sc); c.height = Math.round(ch * sc);
  const x = c.getContext('2d'); x.fillStyle = '#fff'; x.fillRect(0, 0, c.width, c.height);
  x.drawImage(im, -cx * sc, -cy * sc, W * sc, H * sc);
  return c.toDataURL('image/png');
}, sels, +sc, crop);
fs.writeFileSync(out, Buffer.from(data.split(',')[1], 'base64'));
await b.close();
