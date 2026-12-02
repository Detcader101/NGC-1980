// deckoverlay.mjs - draw the traced panel table (panel-c130e.json) over the straight-on render of the built panel
// (scenes/c130deck.mjs shot "panel_straight_on": camera 6 m out along the panel's normal, 8 deg vertical lens) and
// measure each dial's centre in the render (the darkest-ring search round the expected centre) against the table.
//   CHROME_PATH=... node blueprint/c130h/deckoverlay.mjs <panel_straight_on.png> <out.png>
import fs from 'node:fs'; import path from 'node:path'; import { fileURLToPath, pathToFileURL } from 'node:url'; import { createRequire } from 'node:module';
const puppeteer = (await import(pathToFileURL(createRequire(process.cwd() + '/').resolve('puppeteer-core')).href)).default;
const D = path.dirname(fileURLToPath(import.meta.url));
const J = JSON.parse(fs.readFileSync(path.join(D, 'panel-c130e.json'), 'utf8'));
const [src, out] = process.argv.slice(2);
const br = await puppeteer.launch({ executablePath: process.env.CHROME_PATH, args: ['--no-sandbox'] }); const pg = await br.newPage();
const res = await pg.evaluate(async (data, J) => {
  const im = new Image(); im.src = data; await im.decode(); const W = im.width, H = im.height, c = document.createElement('canvas'); c.width = W; c.height = H;
  const x = c.getContext('2d'); x.drawImage(im, 0, 0); const px = x.getImageData(0, 0, W, H).data;
  const half = 6 * Math.tan(4 * Math.PI / 180), k = (H / 2) / half;   // px per metre
  const P = (u, v) => [W / 2 + u * k, H / 2 - (v + 0.28) * k];
  const lum = (i, j) => { const o = (j * W + i) * 4; return px[o] + px[o + 1] + px[o + 2]; };
  // a dial's face is a disc edged by the dark bezel ring: search +-2 cm for the centre whose ring (radius d/2 + 2 mm) is darkest
  const meas = [];
  for (const it of J.items) {
    if (it.shape === 'b' || !it.d) continue;
    const [cx, cy] = P(it.x, it.y), r = (it.d / 2 + 0.0015) * k, S = Math.round(0.02 * k); let best = null;
    for (let dy = -S; dy <= S; dy += 1) for (let dx = -S; dx <= S; dx += 1) {
      let s = 0, n = 0; for (let a = 0; a < 48; a++) { const i = Math.round(cx + dx + Math.cos(a / 48 * 6.283) * r), j = Math.round(cy + dy + Math.sin(a / 48 * 6.283) * r); if (i < 0 || j < 0 || i >= W || j >= H) continue; s += lum(i, j); n++; }
      const v = s / Math.max(1, n); if (!best || v < best.v) best = { v, dx, dy };
    }
    meas.push({ id: it.id, n: it.n, err_mm: +(Math.hypot(best.dx, best.dy) / k * 1000).toFixed(1) });
  }
  x.lineWidth = 2;
  for (const it of J.items) { const [cx, cy] = P(it.x, it.y); x.strokeStyle = it.shape === 'b' ? '#1060ff' : '#ff2020'; x.strokeRect(cx - it.w / 2 * k, cy - it.h / 2 * k, it.w * k, it.h * k); if (it.d) { x.strokeStyle = '#10c010'; x.beginPath(); x.arc(cx, cy, it.d / 2 * k, 0, 6.283); x.stroke(); } }
  x.strokeStyle = '#ff9000'; x.lineWidth = 3; x.beginPath(); J.outline.pts.forEach(([u, v], i) => { const [a, b] = P(u, v); i ? x.lineTo(a, b) : x.moveTo(a, b); }); x.closePath(); x.stroke();
  return { png: c.toDataURL('image/png'), meas, k };
}, 'data:image/png;base64,' + fs.readFileSync(src).toString('base64'), J);
fs.writeFileSync(out, Buffer.from(res.png.split(',')[1], 'base64'));
const m = res.meas.sort((a, b) => b.err_mm - a.err_mm);
console.log(`px/m ${res.k.toFixed(0)}; dial centres, render vs table (mm): worst`, m.slice(0, 6).map(q => `${q.id} ${q.err_mm}`).join(', '), `| median ${m[m.length >> 1].err_mm}`);
fs.writeFileSync(out.replace(/\.png$/, '.json'), JSON.stringify(m, null, 1));
await br.close();
