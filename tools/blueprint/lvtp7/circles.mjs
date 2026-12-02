// circles.mjs img.png "x,y,r0,r1;..." : refine circle centres: least-squares circle fit (Kasa) to dark pixels in the
// annulus r0..r1 around the guess, iterated; prints centre and radius.
import fs from 'node:fs';
import { createRequire } from 'node:module';
import { pathToFileURL } from 'node:url';
const puppeteer = (await import(pathToFileURL(createRequire(process.cwd() + '/').resolve('puppeteer-core')).href)).default;
const [img, spec, thr = '140'] = process.argv.slice(2);
const G = spec.split(';').map(s => s.split(',').map(Number));
const b = await puppeteer.launch({ executablePath: process.env.CHROME_PATH, args: ['--no-sandbox'] });
const p = await b.newPage();
const res = await p.evaluate(async (src, G, thr) => {
  const im = new Image(); im.src = src; await im.decode();
  const c = document.createElement('canvas'); c.width = im.width; c.height = im.height;
  const x = c.getContext('2d'); x.drawImage(im, 0, 0); const d = x.getImageData(0, 0, im.width, im.height).data;
  const dark = (i, j) => d[(j * im.width + i) * 4] < thr;
  const out = [];
  for (let [cx, cy, r0, r1] of G) {
    let r = 0;
    for (let it = 0; it < 8; it++) {
      let Sx = 0, Sy = 0, Sxx = 0, Syy = 0, Sxy = 0, Sxz = 0, Syz = 0, Sz = 0, n = 0;
      for (let j = Math.floor(cy - r1); j <= cy + r1; j++) for (let i = Math.floor(cx - r1); i <= cx + r1; i++) {
        const rr = Math.hypot(i - cx, j - cy); if (rr < r0 || rr > r1 || !dark(i, j)) continue;
        const z = i * i + j * j; Sx += i; Sy += j; Sxx += i * i; Syy += j * j; Sxy += i * j; Sxz += i * z; Syz += j * z; Sz += z; n++;
      }
      // solve [Sxx Sxy Sx; Sxy Syy Sy; Sx Sy n] [a b c] = [Sxz Syz Sz]; centre (a/2, b/2)
      const A = [[Sxx, Sxy, Sx, Sxz], [Sxy, Syy, Sy, Syz], [Sx, Sy, n, Sz]];
      for (let k = 0; k < 3; k++) { let m = k; for (let q = k + 1; q < 3; q++) if (Math.abs(A[q][k]) > Math.abs(A[m][k])) m = q; [A[k], A[m]] = [A[m], A[k]];
        for (let q = 0; q < 3; q++) if (q !== k) { const f = A[q][k] / A[k][k]; for (let w = k; w < 4; w++) A[q][w] -= f * A[k][w]; } }
      const a = A[0][3] / A[0][0], bb = A[1][3] / A[1][1], cc = A[2][3] / A[2][2];
      cx = a / 2; cy = bb / 2; r = Math.sqrt(cc + cx * cx + cy * cy);
    }
    out.push([+cx.toFixed(2), +cy.toFixed(2), +r.toFixed(2)]);
  }
  return out;
}, 'data:image/png;base64,' + fs.readFileSync(img).toString('base64'), G, +thr);
for (const r of res) console.log(r.join(' '));
await b.close();
