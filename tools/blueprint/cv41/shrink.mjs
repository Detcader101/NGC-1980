// shrink.mjs: write a downscaled (and optionally cropped) JPEG/PNG copy of an image, through headless Chrome's canvas.
//   CHROME_PATH=... node shrink.mjs in out maxW [cropX cropY cropW cropH]
import fs from 'node:fs'; import puppeteer from 'puppeteer-core';
const [inp, out, maxW, ...cr] = process.argv.slice(2);
const b = await puppeteer.launch({ executablePath: process.env.CHROME_PATH, args: ['--no-sandbox'] }); const p = await b.newPage();
const ext = inp.split('.').pop().toLowerCase(), mime = ext === 'png' ? 'image/png' : 'image/jpeg';
const url = await p.evaluate(async (src, maxW, cr, png) => { const im = new Image(); im.src = src; await im.decode();
  const [cx, cy, cw, ch] = cr.length ? cr.map(Number) : [0, 0, im.width, im.height]; const k = Math.min(1, maxW / cw);
  const c = document.createElement('canvas'); c.width = Math.round(cw * k); c.height = Math.round(ch * k); c.getContext('2d').drawImage(im, cx, cy, cw, ch, 0, 0, c.width, c.height);
  return [c.toDataURL(png ? 'image/png' : 'image/jpeg', 0.88), im.width, im.height]; }, `data:${mime};base64,` + fs.readFileSync(inp).toString('base64'), +maxW, cr, out.endsWith('.png'));
fs.writeFileSync(out, Buffer.from(url[0].split(',')[1], 'base64')); console.log('src', url[1], 'x', url[2]); await b.close();
