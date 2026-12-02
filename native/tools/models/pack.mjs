#!/usr/bin/env node
// pack.mjs: turns the photoscanned models fetched by fetch.mjs (native/tools/models/src/<id>/, CC0, Poly Haven) into
// the files app/ngc-app/src/flora.rs compiles in, in native/app/ngc-app/assets/flora/:
//   <id>.mesh      the shapes of sets.mjs at three levels of detail each (format below), normalised to the size of the
//                  clutter mesh they stand in for (so ngc_models_world::natureplace's sizes keep their meaning)
//   <id>_c.webp    colour, linear RGB: rocks and stones a FACTOR around 1 (stored halved: the island's rock colour is
//                  the instance's, the scan adds its own light and dark), bushes the leaf colour scaled to a mean
//                  luminance of 0.5 under the leaves' alpha (the program sets the level)
//   <id>_a.webp    bushes only: the leaf cut-out (grey), from the asset's alpha map
//   <id>_n.webp    rocks and stones: the OpenGL normal map's x | y side by side, grey (z is rebuilt at load)
//   <id>_m.webp    rocks and stones: ambient occlusion | roughness side by side at half size, grey
// Grey planes, because the WebP encoder halves the chroma's resolution (as native/tools/materials/pack.mjs).
//   CHROME_PATH=... node native/tools/models/pack.mjs [id ...]          (default: every set in sets.mjs)
// Needs the headless Chrome the scene harness uses (to read the JPEGs and write WebP) and meshoptimizer's simplifier
// (npm install in this folder: node_modules/, gitignored). Nothing that came with a download is run: the glTF is
// read by gltf.mjs.
//
// .mesh (little-endian): "NGCF", u32 version 1, u32 shapes; per shape u32 levels; per level u32 vertices n,
// u32 indices m, f32 position[3n], f32 normal[3n], f32 uv[2n], u8 leaf[n] (1 = leaf, 0 = bark / stone) padded
// to 4 bytes, u32 index[m].
import fs from 'node:fs';
import http from 'node:http';
import path from 'node:path';
import { createRequire } from 'node:module';
import { execFileSync } from 'node:child_process';
import { SETS, LODS } from './sets.mjs';
import { HERE, SRC, primitives, bounds } from './gltf.mjs';
import { MeshoptSimplifier } from './node_modules/meshoptimizer/meshopt_simplifier.module.js';

const OUT = path.resolve(HERE, '..', '..', 'app', 'ngc-app', 'assets', 'flora');
const Q = +(process.env.Q || 0.9);
const want = process.argv.slice(2).length ? process.argv.slice(2) : Object.keys(SETS);
fs.mkdirSync(OUT, { recursive: true });
await MeshoptSimplifier.ready;

// ------------------------------------------------------------------------------------------------- the meshes

// a shape's primitives merged into one indexed mesh
function merge(prims, g) {
  let n = 0, m = 0;
  for (const p of prims) { n += p.pos.length / 3; m += p.idx.length; }
  const pos = new Float32Array(n * 3), nor = new Float32Array(n * 3), uv = new Float32Array(n * 2), leaf = new Uint8Array(n), idx = new Uint32Array(m);
  let v = 0, k = 0;
  for (const p of prims) {
    const cnt = p.pos.length / 3;
    pos.set(p.pos, v * 3); nor.set(p.nor, v * 3);
    if (p.uv) uv.set(p.uv, v * 2);
    // leaves: the material says so (wild_rooibos_bush: "..._leaves"; a single-material plant is all leaf)
    const name = (g.materials[p.material] || {}).name || '';
    const isLeaf = /leaves|leaf/.test(name) || g.materials.length === 1;
    leaf.fill(isLeaf ? 1 : 0, v, v + cnt);
    for (let i = 0; i < p.idx.length; i++) idx[k + i] = p.idx[i] + v;
    v += cnt; k += p.idx.length;
  }
  return { pos, nor, uv, leaf, idx };
}

// the clutter mesh each kind stands in for (ngc_models_world::nature): the rock and the stone are a jittered
// icosahedron / octahedron of radius 1 scaled (1.1, 0.8, 0.95), centred on the ground; the bush the scrub's crown,
// 1.9 m across and 1.1 m high from just below the ground. A scan is scaled so its widest horizontal half-extent is
// the old one's, and sunk so its flat, cut-off underside is out of sight.
const FIT = {
  rock: { half: 1.0, sink: 0.22 },
  stone: { half: 1.0, sink: 0.3 },
  bush: { half: 1.15, top: 1.25, sink: 0.04 },
};
function normalise(mesh, kind) {
  const b = bounds(mesh.pos), f = FIT[kind];
  const cx = (b.lo[0] + b.hi[0]) / 2, cz = (b.lo[2] + b.hi[2]) / 2;
  const half = Math.max(b.hi[0] - b.lo[0], b.hi[2] - b.lo[2]) / 2, h = b.hi[1] - b.lo[1];
  let s = f.half / half;
  if (f.top) s = Math.min(s, f.top / h);
  for (let i = 0; i < mesh.pos.length; i += 3) {
    mesh.pos[i] = (mesh.pos[i] - cx) * s;
    mesh.pos[i + 1] = (mesh.pos[i + 1] - b.lo[1]) * s - f.sink * (kind === 'bush' ? 1 : h * s);
    mesh.pos[i + 2] = (mesh.pos[i + 2] - cz) * s;
  }
  return { scale: +s.toFixed(4), size_m: [b.hi[0] - b.lo[0], h, b.hi[2] - b.lo[2]].map(v => +v.toFixed(3)) };
}

// drop the vertices no index uses
function compact(mesh, idx) {
  const map = new Int32Array(mesh.pos.length / 3).fill(-1);
  let n = 0;
  for (const i of idx) if (map[i] < 0) map[i] = n++;
  const out = { pos: new Float32Array(n * 3), nor: new Float32Array(n * 3), uv: new Float32Array(n * 2), leaf: new Uint8Array(n), idx: new Uint32Array(idx.length) };
  for (let i = 0; i < map.length; i++) {
    const j = map[i]; if (j < 0) continue;
    out.pos.set(mesh.pos.subarray(i * 3, i * 3 + 3), j * 3); out.nor.set(mesh.nor.subarray(i * 3, i * 3 + 3), j * 3);
    out.uv.set(mesh.uv.subarray(i * 2, i * 2 + 2), j * 2); out.leaf[j] = mesh.leaf[i];
  }
  for (let k = 0; k < idx.length; k++) out.idx[k] = map[idx[k]];
  return out;
}

// rocks and stones: the simplifier, to `target` triangles (seams kept; the error it reports, relative to the size)
function simplified(mesh, target) {
  if (mesh.idx.length / 3 <= target) return { mesh: compact(mesh, mesh.idx), err: 0 };
  const [idx, err] = MeshoptSimplifier.simplify(mesh.idx, mesh.pos, 3, target * 3, 1.0, []);
  return { mesh: compact(mesh, idx), err };
}

// bushes: the leaf cards are separate pieces of a few triangles that no simplifier can merge. A level keeps a share
// of them (chosen by a hash of the piece, the same pieces at every level that has them) and enlarges each kept one
// about its centre by 1 / sqrt(share), so the cover stays; the bark (pieces of many triangles) is simplified.
function thinned(mesh, keep) {
  const n = mesh.pos.length / 3, parent = Int32Array.from({ length: n }, (_, i) => i);
  const find = i => { while (parent[i] !== i) { parent[i] = parent[parent[i]]; i = parent[i]; } return i; };
  const join = (a, b) => { a = find(a); b = find(b); if (a !== b) parent[a] = b; };
  // weld split vertices (UV seams) by position, then join along the triangles
  const key = i => `${Math.round(mesh.pos[i * 3] * 1e4)},${Math.round(mesh.pos[i * 3 + 1] * 1e4)},${Math.round(mesh.pos[i * 3 + 2] * 1e4)}`;
  const seen = new Map();
  for (let i = 0; i < n; i++) { const k = key(i); if (seen.has(k)) join(i, seen.get(k)); else seen.set(k, i); }
  for (let t = 0; t < mesh.idx.length; t += 3) { join(mesh.idx[t], mesh.idx[t + 1]); join(mesh.idx[t], mesh.idx[t + 2]); }
  const tris = new Map();
  for (let t = 0; t < mesh.idx.length; t += 3) { const r = find(mesh.idx[t]); if (!tris.has(r)) tris.set(r, []); tris.get(r).push(t); }
  const pos = Float32Array.from(mesh.pos), out = [];
  let cards = 0, kept = 0;
  const hash = r => { let h = Math.imul(r ^ 0x9e3779b9, 0x85ebca6b); h ^= h >>> 13; h = Math.imul(h, 0xc2b2ae35); h ^= h >>> 16; return (h >>> 0) / 4294967296; };
  const bark = [];
  for (const [r, ts] of tris) {
    if (ts.length > 24) { for (const t of ts) bark.push(mesh.idx[t], mesh.idx[t + 1], mesh.idx[t + 2]); continue; }
    cards++;
    if (keep < 1 && hash(r) >= keep) continue;
    kept++;
    const vs = new Set(); for (const t of ts) { vs.add(mesh.idx[t]); vs.add(mesh.idx[t + 1]); vs.add(mesh.idx[t + 2]); }
    const c = [0, 0, 0]; for (const v of vs) for (let a = 0; a < 3; a++) c[a] += mesh.pos[v * 3 + a] / vs.size;
    const s = keep < 1 ? 1 / Math.sqrt(keep) : 1;
    for (const v of vs) for (let a = 0; a < 3; a++) pos[v * 3 + a] = c[a] + (mesh.pos[v * 3 + a] - c[a]) * s;
    for (const t of ts) out.push(mesh.idx[t], mesh.idx[t + 1], mesh.idx[t + 2]);
  }
  // the bark: to the same share of its triangles (but never below a few hundred: stems are thin)
  let barkIdx = Uint32Array.from(bark);
  if (keep < 1 && barkIdx.length) {
    const target = Math.max(Math.round(barkIdx.length / 3 * keep), Math.min(barkIdx.length / 3, 60));
    [barkIdx] = MeshoptSimplifier.simplify(barkIdx, mesh.pos, 3, target * 3, 1.0, []);
  }
  const all = Uint32Array.from([...out, ...barkIdx]);
  return { mesh: compact({ ...mesh, pos }, all), cards, kept, barkTris: barkIdx.length / 3 };
}

function writeMesh(file, shapes) {
  const parts = [];
  const u32 = v => { const b = Buffer.alloc(4); b.writeUInt32LE(v); parts.push(b); };
  parts.push(Buffer.from('NGCF')); u32(1); u32(shapes.length);
  for (const lods of shapes) {
    u32(lods.length);
    for (const m of lods) {
      const n = m.pos.length / 3; u32(n); u32(m.idx.length);
      for (const a of [m.pos, m.nor, m.uv]) parts.push(Buffer.from(a.buffer, a.byteOffset, a.byteLength));
      const leaf = Buffer.alloc((n + 3) & ~3); Buffer.from(m.leaf.buffer, m.leaf.byteOffset, n).copy(leaf); parts.push(leaf);
      parts.push(Buffer.from(m.idx.buffer, m.idx.byteOffset, m.idx.byteLength));
    }
  }
  const buf = Buffer.concat(parts); fs.writeFileSync(file, buf); return buf.length;
}

// ------------------------------------------------------------------------------------------------- the textures

// puppeteer-core from the repository's tools/ install (this worktree's, else the main checkout's), as materials/pack.mjs
function loadPuppeteer() {
  const roots = [path.resolve(HERE, '..', '..', '..', 'tools')];
  try { roots.push(path.join(path.dirname(execFileSync('git', ['-C', HERE, 'rev-parse', '--path-format=absolute', '--git-common-dir'], { encoding: 'utf8' }).trim()), 'tools')); } catch { /* not a git checkout */ }
  for (const r of roots) { try { return createRequire(path.join(r, 'x.js'))('puppeteer-core'); } catch { /* next */ } }
  throw new Error('puppeteer-core not found (npm install in tools/)');
}

const report = {};
const jobs = [];
for (const id of want) {
  const S = SETS[id]; if (!S) throw new Error('unknown set ' + id + ' (add it to sets.mjs first)');
  const { g, prims } = primitives(id);
  const shapes = [], info = [];
  const uvTris = [];   // the UV triangles of every shape, for the coverage mask of the textures
  for (const nodes of S.shapes) {
    const ps = prims.filter(p => nodes.includes(p.node));
    if (!ps.length) throw new Error(`${id}: no node ${nodes}`);
    const mesh = merge(ps, g);
    const fit = normalise(mesh, S.kind);
    for (let t = 0; t < mesh.idx.length; t++) uvTris.push(mesh.uv[mesh.idx[t] * 2], mesh.uv[mesh.idx[t] * 2 + 1]);
    const lods = [], li = [];
    for (const target of LODS[S.kind]) {
      if (S.kind === 'bush') {
        const r = thinned(mesh, target);
        lods.push(r.mesh); li.push({ tris: r.mesh.idx.length / 3, verts: r.mesh.pos.length / 3, cards: `${r.kept}/${r.cards}`, bark: r.barkTris });
      } else {
        const r = simplified(mesh, target);
        lods.push(r.mesh); li.push({ tris: r.mesh.idx.length / 3, verts: r.mesh.pos.length / 3, err: +r.err.toFixed(4) });
      }
    }
    shapes.push(lods);
    info.push({ nodes: nodes.join('+'), source_tris: mesh.idx.length / 3, ...fit, lods: li });
  }
  const bytes = writeMesh(path.join(OUT, `${id}.mesh`), shapes);
  report[id] = { kind: S.kind, mesh_kb: Math.round(bytes / 1024), shapes: info };
  // the maps the glTF's material names (the first material's; a bush's materials share one set)
  const mat = g.materials[0], tex = i => g.images[g.textures[i].source].uri;
  const maps = { diff: tex(mat.pbrMetallicRoughness.baseColorTexture.index), nor: tex(mat.normalTexture.index), arm: tex(mat.pbrMetallicRoughness.metallicRoughnessTexture.index) };
  const alpha = `textures/${id}_alpha_1k.png`;
  if (S.kind === 'bush') { if (!fs.existsSync(path.join(SRC, id, alpha))) throw new Error(`${id}: no alpha map (fetch.mjs)`); maps.alpha = alpha; }
  jobs.push({ id, S, maps, uvTris: Array.from(uvTris) });
}

// the sources over a throwaway local server (as materials/pack.mjs)
const server = http.createServer((req, res) => {
  const f = path.join(SRC, decodeURIComponent(req.url.split('?')[0]).replace(/^\/+/, ''));
  if (!f.startsWith(SRC) || !fs.existsSync(f)) { res.writeHead(404); res.end(); return; }
  res.writeHead(200, { 'Content-Type': f.endsWith('.png') ? 'image/png' : 'image/jpeg', 'Access-Control-Allow-Origin': '*' }); fs.createReadStream(f).pipe(res);
});
await new Promise(r => server.listen(0, '127.0.0.1', r));
const base = `http://127.0.0.1:${server.address().port}/`;
const puppeteer = loadPuppeteer();
const browser = await puppeteer.launch({ executablePath: process.env.CHROME_PATH, args: ['--no-sandbox'] });
const page = await browser.newPage();
await page.goto(base + 'nothing', { waitUntil: 'domcontentloaded' }).catch(() => {});
try {
  for (const j of jobs) {
    const r = await page.evaluate(PACK, base, j.id, j.maps, j.S.kind, j.S.tex, j.uvTris, Q);
    let kb = 0;
    for (const [k, f] of Object.entries(r.files)) { fs.writeFileSync(path.join(OUT, `${j.id}_${k}.webp`), Buffer.from(f.b64, 'base64')); delete f.b64; kb += f.bytes / 1024; }
    report[j.id] = { ...report[j.id], ...r, tex_kb: Math.round(kb) };
    console.log(j.id.padEnd(24), JSON.stringify(report[j.id]));
  }
} finally { await browser.close(); server.close(); }
const repFile = path.join(HERE, 'pack-report.json');
const prev = fs.existsSync(repFile) ? JSON.parse(fs.readFileSync(repFile, 'utf8')) : {};
const all = { ...prev, ...report };
for (const k of Object.keys(all)) if (!SETS[k]) delete all[k];
fs.writeFileSync(repFile, JSON.stringify(all, null, 1) + '\n');
console.log('wrote', want.length, 'sets to', path.relative(process.cwd(), OUT), '- in all', Object.values(all).reduce((s, r) => s + r.mesh_kb + r.tex_kb, 0), 'KB');

// ------------------------------------------------------------------------------------------------- in the page
async function PACK(base, id, maps, kind, T, uvTris, Q) {
  const SAT = 0.35;
  const load = async (rel, w, h) => {
    const blob = await (await fetch(`${base}${id}/${rel}`)).blob();
    const bmp = await createImageBitmap(blob, { premultiplyAlpha: 'none', colorSpaceConversion: 'none' });
    const c = new OffscreenCanvas(w || bmp.width, h || bmp.height), x = c.getContext('2d');
    x.imageSmoothingQuality = 'high'; x.drawImage(bmp, 0, 0, c.width, c.height);
    return x.getImageData(0, 0, c.width, c.height).data;
  };
  const NN = T * T;
  // the texels the shapes use: their UV triangles drawn white (glTF's UV origin is the image's top left)
  const mc = new OffscreenCanvas(T, T), mx = mc.getContext('2d');
  mx.fillStyle = '#fff';
  for (let i = 0; i < uvTris.length; i += 6) {
    mx.beginPath(); mx.moveTo(uvTris[i] * T, uvTris[i + 1] * T); mx.lineTo(uvTris[i + 2] * T, uvTris[i + 3] * T); mx.lineTo(uvTris[i + 4] * T, uvTris[i + 5] * T); mx.closePath(); mx.fill();
  }
  const cover = mx.getImageData(0, 0, T, T).data;
  const lin = v => { v /= 255; return v <= 0.04045 ? v / 12.92 : Math.pow((v + 0.055) / 1.055, 2.4); };
  const D = await load(maps.diff, T, T);
  const A = maps.alpha ? await load(maps.alpha, T, T) : null;
  // the weight of a texel in the mean: covered, and (bushes) under the leaf
  const w = i => (cover[i * 4] / 255) * (A ? A[i * 4] / 255 : 1);
  let sw = 0; const sm = [0, 0, 0];
  for (let i = 0; i < NN; i++) { const k = w(i); if (!k) continue; sw += k; for (let c = 0; c < 3; c++) sm[c] += k * lin(D[i * 4 + c]); }
  const mean = sm.map(v => v / Math.max(sw, 1e-6));
  const lum = 0.2126 * mean[0] + 0.7152 * mean[1] + 0.0722 * mean[2];
  // rocks and stones: per channel over its own mean (a factor around 1, stored halved); bushes: over the mean
  // luminance (the hue kept), to a mean of 0.5
  const div = kind === 'bush' ? [lum * 2, lum * 2, lum * 2] : mean.map(v => v * 2);
  const q = v => Math.max(0, Math.min(255, Math.round(v * 255)));
  const C = new Uint8Array(NN * 4);
  let clip = 0;
  for (let i = 0; i < NN; i++) {
    const f = [0, 1, 2].map(c => lin(D[i * 4 + c]) / div[c]);
    // rocks and stones: a third of the scan's own colour variation kept (its orange lichen and red quartz turned the
    // island's grey rock pink and orange in the first pictures); the light and dark all kept
    if (kind !== 'bush') { const l = 0.2126 * f[0] + 0.7152 * f[1] + 0.0722 * f[2]; for (let c = 0; c < 3; c++) f[c] = l + (f[c] - l) * SAT; }
    for (let c = 0; c < 3; c++) { const v = f[c]; if (v > 1) clip++; C[i * 4 + c] = q(v); }
    C[i * 4 + 3] = 255;
  }
  const encode = async (data, w, h) => {
    const cv = new OffscreenCanvas(w, h), x = cv.getContext('2d'); x.putImageData(new ImageData(new Uint8ClampedArray(data.buffer), w, h), 0, 0);
    const blob = await cv.convertToBlob({ type: 'image/webp', quality: Q });
    const b64 = await new Promise(res => { const fr = new FileReader(); fr.onload = () => res(String(fr.result).split(',')[1]); fr.readAsDataURL(blob); });
    return { b64, bytes: blob.size, w, h };
  };
  const grey = (planes, w, h) => {
    const o = new Uint8Array(w * planes.length * h * 4);
    for (let p = 0; p < planes.length; p++) for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
      const v = planes[p][y * w + x], k = (y * w * planes.length + p * w + x) * 4; o[k] = o[k + 1] = o[k + 2] = v; o[k + 3] = 255;
    }
    return o;
  };
  const files = { c: await encode(C, T, T) };
  let coverShare = 0; for (let i = 0; i < NN; i++) coverShare += cover[i * 4] / 255;
  const out = { meanLinear: mean.map(v => +v.toFixed(4)), factorClip: +(clip / (3 * NN)).toFixed(4), cover: +(coverShare / NN).toFixed(3) };
  if (A) {
    const a = new Uint8Array(NN); for (let i = 0; i < NN; i++) a[i] = A[i * 4];
    files.a = await encode(grey([a], T, T), T, T);
  } else {
    const N = await load(maps.nor, T, T), H = T / 2, M = await load(maps.arm, H, H);
    const nx = new Uint8Array(NN), ny = new Uint8Array(NN);
    for (let i = 0; i < NN; i++) { nx[i] = N[i * 4]; ny[i] = N[i * 4 + 1]; }
    files.n = await encode(grey([nx, ny], T, T), 2 * T, T);
    const ao = new Uint8Array(H * H), rg = new Uint8Array(H * H);
    // (a set whose material names a roughness map, not an ARM, has no occlusion: none)
    const arm = !/_rough_/.test(maps.arm);
    for (let i = 0; i < H * H; i++) { ao[i] = arm ? M[i * 4] : 255; rg[i] = arm ? M[i * 4 + 1] : M[i * 4]; }
    files.m = await encode(grey([ao, rg], H, H), 2 * H, H);
  }
  return { files, ...out };
}
