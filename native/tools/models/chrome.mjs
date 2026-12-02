// chrome.mjs: the headless Chrome the scene harness uses (CHROME_PATH), as an image codec for trees.mjs: it decodes
// the downloaded JPEGs and PNGs to RGBA bytes and encodes WebP (and PNG previews). The sources are served from src/
// over a throwaway local server, as pack.mjs does. Nothing that came with a download is run.
import fs from 'node:fs';
import http from 'node:http';
import path from 'node:path';
import { createRequire } from 'node:module';
import { execFileSync } from 'node:child_process';
import { HERE, SRC } from './gltf.mjs';

function loadPuppeteer() {
  const roots = [path.resolve(HERE, '..', '..', '..', 'tools')];
  try { roots.push(path.join(path.dirname(execFileSync('git', ['-C', HERE, 'rev-parse', '--path-format=absolute', '--git-common-dir'], { encoding: 'utf8' }).trim()), 'tools')); } catch { /* not a git checkout */ }
  for (const r of roots) { try { return createRequire(path.join(r, 'x.js'))('puppeteer-core'); } catch { /* next */ } }
  throw new Error('puppeteer-core not found (npm install in tools/)');
}

export async function openCodec() {
  const server = http.createServer((req, res) => {
    const f = path.join(SRC, decodeURIComponent(req.url.split('?')[0]).replace(/^\/+/, ''));
    if (!f.startsWith(SRC) || !fs.existsSync(f)) { res.writeHead(404); res.end(); return; }
    res.writeHead(200, { 'Content-Type': f.endsWith('.png') ? 'image/png' : 'image/jpeg', 'Access-Control-Allow-Origin': '*' }); fs.createReadStream(f).pipe(res);
  });
  await new Promise(r => server.listen(0, '127.0.0.1', r));
  const base = `http://127.0.0.1:${server.address().port}/`;
  const browser = await loadPuppeteer().launch({ executablePath: process.env.CHROME_PATH, args: ['--no-sandbox'], protocolTimeout: 600000 });
  const page = await browser.newPage();
  await page.goto(base + 'nothing', { waitUntil: 'domcontentloaded' }).catch(() => {});
  const b64 = s => Buffer.from(s, 'base64');
  return {
    // a file under src/ as { w, h, d: RGBA bytes } (not premultiplied, no colour conversion)
    async decode(rel) {
      const r = await page.evaluate(async url => {
        const blob = await (await fetch(url)).blob();
        const bmp = await createImageBitmap(blob, { premultiplyAlpha: 'none', colorSpaceConversion: 'none' });
        const c = new OffscreenCanvas(bmp.width, bmp.height), x = c.getContext('2d');
        x.drawImage(bmp, 0, 0);
        const d = x.getImageData(0, 0, c.width, c.height).data;
        let s = ''; const CH = 0x8000;
        for (let i = 0; i < d.length; i += CH) s += String.fromCharCode.apply(null, d.subarray(i, i + CH));
        return { w: c.width, h: c.height, b: btoa(s) };
      }, base + rel);
      return { w: r.w, h: r.h, d: new Uint8Array(b64(r.b)) };
    },
    // RGBA bytes -> a WebP (quality q) or PNG (q null) file's bytes
    async encode(rgba, w, h, q) {
      const r = await page.evaluate(async (b, w, h, q) => {
        const bin = atob(b), d = new Uint8ClampedArray(bin.length);
        for (let i = 0; i < bin.length; i++) d[i] = bin.charCodeAt(i);
        const cv = new OffscreenCanvas(w, h); cv.getContext('2d').putImageData(new ImageData(d, w, h), 0, 0);
        const blob = await cv.convertToBlob(q == null ? { type: 'image/png' } : { type: 'image/webp', quality: q });
        return await new Promise(res => { const fr = new FileReader(); fr.onload = () => res(String(fr.result).split(',')[1]); fr.readAsDataURL(blob); });
      }, Buffer.from(rgba.buffer, rgba.byteOffset, rgba.byteLength).toString('base64'), w, h, q);
      return b64(r);
    },
    async close() { await browser.close(); server.close(); },
  };
}
