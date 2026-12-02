#!/usr/bin/env node
// pbrlines.mjs: the PBR Mk II's profile and plan from NAVSHIPS 0905-074-9010 fig. 2-1 (sheets 2 and 1), rendered with
// pdf.js at 4x (3168 x 2448 px a page). Per profile column: the silhouette's envelope (top, bottom = the keel), the
// sheer (the topmost of the line pair over the hull side, scanning up from a row inside it) and the chine (the lowest
// line over the keel's own run). Per plan column: the half beam, the smaller of the two halves' outermost marks
// (the callout leaders and the cleats cross one side at a time). Output: pbr-trace.json (model metres), then
// gen-rs.mjs writes native/crates/ngc-models-naval/src/pbrtrace.rs.
//   CHROME_PATH=<chrome> node pbrlines.mjs <sheet2.png> <sheet1.png>     (run where puppeteer-core resolves)
import fs from 'node:fs';
import { createRequire } from 'node:module';
import { pathToFileURL } from 'node:url';
const puppeteer = (await import(pathToFileURL(createRequire(process.cwd() + '/').resolve('puppeteer-core')).href)).default;
const here = new URL('.', import.meta.url).pathname;
const C = JSON.parse(fs.readFileSync(here + 'pbr.config.json', 'utf8'));
const [prof, plan] = process.argv.slice(2);
const b = await puppeteer.launch({ executablePath: process.env.CHROME_PATH, args: ['--no-sandbox'] });
const p = await b.newPage();
const load = async file => p.evaluate(async src => {
  const im = new Image(); im.src = src; await im.decode();
  const c = document.createElement('canvas'); c.width = im.width; c.height = im.height;
  const x = c.getContext('2d'); x.drawImage(im, 0, 0); const d = x.getImageData(0, 0, im.width, im.height).data;
  const g = new Array(im.width * im.height); for (let i = 0; i < g.length; i++) g[i] = d[i * 4];
  return { w: im.width, h: im.height, g };
}, 'data:image/png;base64,' + fs.readFileSync(file).toString('base64'));
const P = await load(prof), T = await load(plan);
await b.close();
const dark = (I, x, y) => I.g[y * I.w + x] < C.threshold;
const runs = (I, x, y0, y1) => { const r = []; let a = -1; for (let y = y0; y <= y1 + 1; y++) { const d = y <= y1 && dark(I, x, y); if (d && a < 0) a = y; if (!d && a >= 0) { r.push([a, y - 1]); a = -1; } } return r; };
const S = C.side, s = S.s, zOf = x => -(x - S.xMid) / s, yOf = py => (S.basePx - py) / s, r4 = v => +v.toFixed(4);
const pl = (pts, v) => { if (v <= pts[0][0]) return pts[0][1]; for (let i = 1; i < pts.length; i++) if (v <= pts[i][0]) { const [a, A] = pts[i - 1], [c, B] = pts[i]; return A + (B - A) * (v - a) / (c - a); } return pts[pts.length - 1][1]; };
const side = [];
for (let x = S.x0; x <= S.x1; x += 2) {
  const all = runs(P, x, S.rows[0], S.rows[1]).filter(([a, c]) => c - a < 40);
  const z = r4(zOf(x));
  if (!all.length) { side.push({ z, top: null, bottom: null, sheer: null, chine: null }); continue; }
  const ex = (S.excludeTop || []).some(([a, c]) => z >= a && z <= c);
  const top = all[0][0], bot = all[all.length - 1][1];
  // sheer: from the seed row up, the first run, then up through the runs closer than 30 px (the gunwale pair)
  const seed = Math.round(pl(S.seed, x));
  const up = all.filter(([a]) => a < seed).reverse();
  let sheer = null;
  if (up.length) { sheer = up[0][0]; for (let k = 1; k < up.length && sheer - up[k][1] < 30; k++) sheer = up[k][0]; }
  // chine: the lowest run over the keel's run (the keel's run: the last), within the hull side's band
  const below = all.filter(([a, c]) => a > seed && c < bot - 6);
  const chine = below.length ? (below[below.length - 1][0] + below[below.length - 1][1]) / 2 : null;
  side.push({ z, top: ex ? null : r4(yOf(top)), bottom: r4(yOf(bot)), sheer: sheer == null ? null : r4(yOf(sheer)), chine: chine == null ? null : r4(yOf(chine)) });
}
const Tp = C.top, top = [];
for (let x = Tp.x0; x <= Tp.x1; x += 2) {
  const all = runs(T, x, Tp.rows[0], Tp.rows[1]);
  const z = r4(-(x - Tp.xMid) / Tp.s);
  if (!all.length) { top.push({ z, hw: null }); continue; }
  const hwUp = (Tp.centrePx - all[0][0]) / Tp.s, hwDn = (all[all.length - 1][1] - Tp.centrePx) / Tp.s;
  top.push({ z, hw: r4(Math.max(0, Math.min(hwUp, hwDn))), up: r4(hwUp), dn: r4(hwDn) });
}
// medians against the leaders, the chain plates and the ports
const med = (arr, k, h) => arr.map((c, i) => { if (c[k] == null) return null; const w = arr.slice(Math.max(0, i - h), i + h + 1).map(o => o[k]).filter(v => v != null).sort((a, b) => a - b); return w[w.length >> 1]; });
const sm = med(side, 'sheer', 15), cm = med(side, 'chine', 15), hm = med(top, 'hw', 30);
const km = med(side, 'bottom', 15);
side.forEach((c, i) => { if (c.sheer != null && Math.abs(c.sheer - sm[i]) > 0.03) c.sheer = null; if (c.chine != null && Math.abs(c.chine - cm[i]) > 0.03) c.chine = null; if (c.bottom != null && Math.abs(c.bottom - km[i]) > 0.03) c.bottom = null; });
// the deck edge is a fair curve: a cubic in z fitted by least squares, the samples more than 2 cm off it dropped and
// the fit repeated (the gun tub's coaming, the chain plates and the handrails' posts cross the line in the drawing)
const fitCubic = pts => { const A = Array.from({ length: 4 }, () => new Array(5).fill(0)); for (const [z, y] of pts) { const p = [1, z, z * z, z * z * z]; for (let r = 0; r < 4; r++) { for (let c = 0; c < 4; c++) A[r][c] += p[r] * p[c]; A[r][4] += p[r] * y; } }
  for (let k = 0; k < 4; k++) { let mx = k; for (let q = k + 1; q < 4; q++) if (Math.abs(A[q][k]) > Math.abs(A[mx][k])) mx = q; [A[k], A[mx]] = [A[mx], A[k]]; for (let q = 0; q < 4; q++) if (q !== k) { const g = A[q][k] / A[k][k]; for (let w = k; w < 5; w++) A[q][w] -= g * A[k][w]; } }
  const co = A.map((r, i) => r[4] / r[i]); return z => co[0] + co[1] * z + co[2] * z * z + co[3] * z * z * z; };
let keep = side.filter(c => c.sheer != null && c.z > -4.5 && c.z < 4.4).map(c => [c.z, c.sheer]);
for (let it = 0; it < 4; it++) { const fz = fitCubic(keep); keep = keep.filter(([z, y]) => Math.abs(y - fz(z)) < 0.02 + 0.03 * (3 - it)); }
const fair = fitCubic(keep);
side.forEach(c => { if (c.sheer != null && c.z > -4.5 && c.z < 4.4 && Math.abs(c.sheer - fair(c.z)) > 0.02) c.sheer = null; });
top.forEach((c, i) => { if (c.hw != null && Math.abs(c.hw - hm[i]) > 0.02) c.hw = null; });
side.reverse(); top.reverse(); // z ascending (bow first)
fs.writeFileSync(here + 'pbr-trace.json', JSON.stringify({ source: C.source, frame: C.frame, calibration: C, side, top }));
console.log('side', side.length, 'with sheer', side.filter(c => c.sheer != null).length, 'chine', side.filter(c => c.chine != null).length, '; top', top.length, 'with hw', top.filter(c => c.hw != null).length);
