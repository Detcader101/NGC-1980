#!/usr/bin/env node
// pack.mjs (from the JS branch ngc/look-materials, for the native program): turns the CC0 photoscan sources
// (fetch.mjs, native/tools/materials/src/<id>/) into the files app/ngc-app/src/matlib.rs compiles in for each layer, in
// native/app/ngc-app/assets/materials/ (lossy WebP from Chrome's canvas encoder):
//   <layer>_c.webp  1024 x 1024 RGB   albedo FACTOR / fmax (linear; fmax 2 by default: 0.5 = the palette colour itself;
//                                     a set with fmax 4 holds factors up to 4, e.g. light mortar between red bricks). Colour is what
//                                     4:2:0 chroma subsampling is made for: full-resolution luminance, half-res hue.
//   <layer>_n.webp  2048 x 1024 grey  surface slope du | dv (a derivative map, -1..1 -> 0..1), side by side. Grey
//                                     (r = g = b) so the encoder spends nothing on chroma and nothing is subsampled.
//   <layer>_m.webp  1536 x 512 grey   height | roughness | ambient occlusion at half resolution (masks, not detail)
// The game assembles them on the GPU into its two RGBA8 layer arrays (A: factor + height, B: slopes + roughness + AO)
// with exact texelFetch reads, so nothing bleeds across the atlas halves and the tiles stay seamless.
// Processing per set: the maps are turned (rot), then the albedo is HIGH-PASSED into a factor (linear colour / its
// own blur, renormalised to a mean of exactly 1 per channel): the game's palette keeps the colour, the scan adds the
// local structure (mortar, aggregate, grain), and nothing at the scale of the tile is left to repeat at distance.
// Height and slope are high-passed the same way; AO and roughness come from the ARM map unchanged. Every file is
// decoded again the way the game decodes it and the error is reported (pack-report.json).
//   CHROME_PATH=... node native/tools/materials/pack.mjs [id ...]          (default: every set in sets.mjs; Q=0.9 quality)
// Needs only the headless Chrome the scene harness uses; no image libraries, no external encoders. (KTX2 / Basis
// would need an external encoder binary: see SOURCES.md, "GPU compression".)
import fs from 'node:fs';
import http from 'node:http';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { createRequire } from 'node:module';
import { execFileSync } from 'node:child_process';
import { SETS } from './sets.mjs';

const HERE = path.dirname(fileURLToPath(import.meta.url)), SRC = path.join(HERE, 'src');
const OUT = path.resolve(HERE, '..', '..', 'app', 'ngc-app', 'assets', 'materials');
// puppeteer-core from the repository's tools/ install (this worktree's, else the main checkout's), as tools/audio-ab.mjs
function loadPuppeteer() {
  const roots = [path.resolve(HERE, '..', '..', '..', 'tools')];
  try { roots.push(path.join(path.dirname(execFileSync('git', ['-C', HERE, 'rev-parse', '--path-format=absolute', '--git-common-dir'], { encoding: 'utf8' }).trim()), 'tools')); } catch { /* not a git checkout */ }
  for (const r of roots) { try { return createRequire(path.join(r, 'x.js'))('puppeteer-core'); } catch { /* next */ } }
  throw new Error('puppeteer-core not found (npm install in tools/)');
}
const puppeteer = loadPuppeteer();
const Q = +(process.env.Q || 0.9);
const want = process.argv.slice(2).length ? process.argv.slice(2) : Object.keys(SETS);
fs.mkdirSync(OUT, { recursive: true });

// the sources over a throwaway local server (the page fetches them; big data URLs through the protocol are slow)
const server = http.createServer((req, res) => {
  const f = path.join(SRC, decodeURIComponent(req.url.split('?')[0]).replace(/^\/+/, ''));
  if (!f.startsWith(SRC) || !fs.existsSync(f)) { res.writeHead(404); res.end(); return; }
  res.writeHead(200, { 'Content-Type': 'image/png', 'Access-Control-Allow-Origin': '*' }); fs.createReadStream(f).pipe(res);
});
await new Promise(r => server.listen(0, '127.0.0.1', r));
const base = `http://127.0.0.1:${server.address().port}/`;
const browser = await puppeteer.launch({ executablePath: process.env.CHROME_PATH, args: ['--no-sandbox'] });
const page = await browser.newPage();
await page.goto(base + 'nothing', { waitUntil: 'domcontentloaded' }).catch(() => {});
const report = {};
try {
  for (const id of want) {
    const S = SETS[id]; if (!S) throw new Error('unknown set ' + id);
    for (const m of ['diff', 'nor_gl', 'arm', 'disp']) if (!fs.existsSync(path.join(SRC, id, `${id}_${m}_1k.png`))) throw new Error(`missing ${id}_${m}_1k.png: run fetch.mjs ${id}`);
    const t0 = Date.now();
    const r = await page.evaluate(PACK, base, id, S.rot, S.hp, Q, S.rough || null, S.fmax || 2);
    for (const k of ['c', 'n', 'm']) { fs.writeFileSync(path.join(OUT, `${S.layer}_${k}.webp`), Buffer.from(r.files[k].b64, 'base64')); delete r.files[k].b64; }
    report[S.layer] = { source: id, size_m: S.size, quality: Q, fmax: S.fmax || 2, ...r, kb: Math.round((r.files.c.bytes + r.files.n.bytes + r.files.m.bytes) / 1024), ms: Date.now() - t0 };
    console.log(S.layer.padEnd(8), JSON.stringify(report[S.layer]));
  }
} finally { await browser.close(); server.close(); }
const repFile = path.join(HERE, 'pack-report.json');
const prev = fs.existsSync(repFile) ? JSON.parse(fs.readFileSync(repFile, 'utf8')) : {};
fs.writeFileSync(repFile, JSON.stringify({ ...prev, ...report }, null, 1) + '\n');
console.log('wrote', want.length, 'layers to', path.relative(process.cwd(), OUT), '- total', Object.values({ ...prev, ...report }).reduce((s, r) => s + r.kb, 0), 'KB');

// ------------------------------------------------------------------------------------------------- in the page
async function PACK(base, id, rot, hp, Q, roughMap, fmax) {
  const N = 1024, NN = N * N;
  const load = async m => {
    const blob = await (await fetch(`${base}${id}/${id}_${m}_1k.png`)).blob();
    const bmp = await createImageBitmap(blob, { premultiplyAlpha: 'none', colorSpaceConversion: 'none' });
    if (bmp.width !== N || bmp.height !== N) throw new Error(`${id}_${m}: ${bmp.width}x${bmp.height}, expected ${N}`);
    const c = new OffscreenCanvas(N, N), x = c.getContext('2d'); x.drawImage(bmp, 0, 0);
    return x.getImageData(0, 0, N, N).data;   // opaque sources: no premultiplication involved
  };
  const [D, NM, ARM, H] = await Promise.all(['diff', 'nor_gl', 'arm', 'disp'].map(load));
  const ch = (src, c, f = v => v / 255) => { const o = new Float32Array(NN); for (let i = 0; i < NN; i++) o[i] = f(src[i * 4 + c]); return o; };
  const lin = v => { v /= 255; return v <= 0.04045 ? v / 12.92 : Math.pow((v + 0.055) / 1.055, 2.4); };
  // arrays are in image order (rows down); texel (u, v) with v up is row N - 1 - v
  let R = ch(D, 0, lin), G = ch(D, 1, lin), B = ch(D, 2, lin), Hh = ch(H, 0), Nx = ch(NM, 0, v => v / 127.5 - 1), Ny = ch(NM, 1, v => v / 127.5 - 1), Nz = ch(NM, 2, v => v / 127.5 - 1);
  let Rg = roughMap ? ch(await load(roughMap), 0) : ch(ARM, 1), Ao = ch(ARM, 0);   // (a set whose ARM lacks roughness names its own map)
  // quarter turns counter-clockwise in (u, v): the new texel (u, v) is the old (v, 1 - u); the normal turns with it
  const idx = (u, v) => (N - 1 - v) * N + u;
  const turn = a => { const o = new Float32Array(NN); for (let v = 0; v < N; v++) for (let u = 0; u < N; u++) o[idx(u, v)] = a[idx(v, N - 1 - u)]; return o; };
  for (let k = 0; k < (rot & 3); k++) {
    [R, G, B, Hh, Nz, Rg, Ao] = [R, G, B, Hh, Nz, Rg, Ao].map(turn);
    const nx = turn(Nx), ny = turn(Ny); Nx = ny.map(v => -v); Ny = nx;   // (x, y) -> (-y, x)
  }
  // wrap-around box blur, three passes (~Gaussian, sigma ~ r)
  const blur = (a, r) => {
    let s = a; const t = new Float32Array(NN), w = 2 * r + 1, wrap = i => ((i % N) + N) % N;
    for (let pass = 0; pass < 3; pass++) {
      for (let y = 0; y < N; y++) { let acc = 0; const row = y * N; for (let k = -r; k <= r; k++) acc += s[row + wrap(k)];
        for (let x = 0; x < N; x++) { t[row + x] = acc / w; acc += s[row + wrap(x + r + 1)] - s[row + wrap(x - r)]; } }
      const o = new Float32Array(NN);
      for (let x = 0; x < N; x++) { let acc = 0; for (let k = -r; k <= r; k++) acc += t[wrap(k) * N + x];
        for (let y = 0; y < N; y++) { o[y * N + x] = acc / w; acc += t[wrap(y + r + 1) * N + x] - t[wrap(y - r) * N + x]; } }
      s = o;
    }
    return s;
  };
  const r = Math.max(2, Math.round(hp * N));
  const mean = a => { let s = 0; for (let i = 0; i < NN; i++) s += a[i]; return s / NN; };
  // albedo factor: colour / its local mean, renormalised to a mean of 1, clamped to what the 8 bits hold (0..fmax; the
  // game measures the stored mean and rescales, so fmax needs no runtime switch). clip: the fraction of texels clamped
  let clip = 0;
  const fac = a => { const lp = blur(a, r), f = new Float32Array(NN); for (let i = 0; i < NN; i++) f[i] = a[i] / Math.max(lp[i], 1e-4); const m = mean(f); for (let i = 0; i < NN; i++) { const v = f[i] / m; if (v > fmax * 0.995) clip++; f[i] = Math.min(fmax * 0.995, v); } return f; };
  const FR = fac(R), FG = fac(G), FB = fac(B);
  // height: high-passed, centred on 0.5, the 0.5 / 99.5 percentiles at 0.02 / 0.98
  const hl = blur(Hh, r), hh = new Float32Array(NN); for (let i = 0; i < NN; i++) hh[i] = Hh[i] - hl[i];
  const sorted = Float32Array.from(hh).sort(), hs = Math.max(Math.abs(sorted[Math.floor(NN * 0.005)]), Math.abs(sorted[Math.floor(NN * 0.995)]), 1e-4);
  // slope (derivative map): n.xy / n.z, high-passed (the scan's broad tilts would repeat with the tile), clamped to +-1
  const SX = new Float32Array(NN), SY = new Float32Array(NN);
  for (let i = 0; i < NN; i++) { const z = Math.max(Nz[i], 0.25); SX[i] = Nx[i] / z; SY[i] = Ny[i] / z; }
  const sxl = blur(SX, r), syl = blur(SY, r);
  const q = v => Math.max(0, Math.min(255, Math.round(v)));
  // the three files (RGBA bytes, rows down)
  const C = new Uint8Array(NN * 4), Nf = new Uint8Array(NN * 2 * 4), M = new Uint8Array(NN / 4 * 3 * 4);
  let sl = 0;
  for (let y = 0; y < N; y++) for (let x = 0; x < N; x++) {
    const i = y * N + x;
    const fs = 255 / fmax; C.set([q(FR[i] * fs), q(FG[i] * fs), q(FB[i] * fs), 255], i * 4);
    const sx = Math.max(-1, Math.min(1, SX[i] - sxl[i])), sy = Math.max(-1, Math.min(1, SY[i] - syl[i])); sl += Math.hypot(sx, sy);
    const gx = q(sx * 127.5 + 127.5), gy = q(sy * 127.5 + 127.5);
    Nf.set([gx, gx, gx, 255], (y * 2 * N + x) * 4); Nf.set([gy, gy, gy, 255], (y * 2 * N + N + x) * 4);
  }
  // half resolution: 2 x 2 means (the height after its high-pass, roughness, AO)
  const H2 = N / 2;
  for (let y = 0; y < H2; y++) for (let x = 0; x < H2; x++) {
    let h = 0, rg = 0, ao = 0; for (const [dx, dy] of [[0, 0], [1, 0], [0, 1], [1, 1]]) { const i = (2 * y + dy) * N + 2 * x + dx; h += hh[i]; rg += Rg[i]; ao += Ao[i]; }
    const hv = q((0.5 + 0.48 * Math.max(-1, Math.min(1, h / 4 / hs))) * 255), rv = q(rg / 4 * 255), av = q(ao / 4 * 255), row = y * 3 * H2;
    M.set([hv, hv, hv, 255], (row + x) * 4); M.set([rv, rv, rv, 255], (row + H2 + x) * 4); M.set([av, av, av, 255], (row + 2 * H2 + x) * 4);
  }
  // encode: canvas 2D (opaque data: no premultiplication), lossy WebP; decode it back like the game (ImageBitmap)
  const encode = async (data, w, h, grey) => {
    const cv = new OffscreenCanvas(w, h), x = cv.getContext('2d'); x.putImageData(new ImageData(new Uint8ClampedArray(data.buffer), w, h), 0, 0);
    const blob = await cv.convertToBlob({ type: 'image/webp', quality: Q });
    const bmp = await createImageBitmap(blob, { premultiplyAlpha: 'none', colorSpaceConversion: 'none' });
    const c2 = new OffscreenCanvas(w, h), x2 = c2.getContext('2d'); x2.drawImage(bmp, 0, 0); const back = x2.getImageData(0, 0, w, h).data;
    let maxErr = 0, sum = 0, n = 0;
    for (let i = 0; i < w * h; i++) for (let c = 0; c < (grey ? 1 : 3); c++) { const e = Math.abs(back[i * 4 + c] - data[i * 4 + c]); maxErr = Math.max(maxErr, e); sum += e; n++; }
    const b64 = await new Promise(res => { const fr = new FileReader(); fr.onload = () => res(String(fr.result).split(',')[1]); fr.readAsDataURL(blob); });
    return { b64, bytes: blob.size, maxErr, meanErr: +(sum / n).toFixed(2) };
  };
  const files = { c: await encode(C, N, N, false), n: await encode(Nf, 2 * N, N, true), m: await encode(M, 3 * H2, H2, true) };
  const avg = c => { let s = 0; for (let i = 0; i < NN; i++) s += C[i * 4 + c]; return +(s / NN / (255 / fmax)).toFixed(3); };
  let rs = 0, as = 0; for (let i = 0; i < NN; i++) { rs += Rg[i]; as += Ao[i]; }
  return { files, factorMean: [avg(0), avg(1), avg(2)], factorClip: +(clip / (3 * NN)).toFixed(4), roughMean: +(rs / NN).toFixed(3), aoMean: +(as / NN).toFixed(3), slopeMean: +(sl / NN).toFixed(3), heightScale: +hs.toFixed(4), hpRadiusPx: r };
}
