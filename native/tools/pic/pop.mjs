#!/usr/bin/env node
// node tools/pic/pop.mjs <shot>.png.seq [--out dir] [--top n] [--json file]
//
// Pop along a scripted camera path (the program's `NGC_PATH`, src/poppath.rs): the sequence of pictures it saved,
// each adjacent pair differenced with the camera's own motion taken out. Each 16 x 16 block of the later picture is
// looked for in the earlier one (coarse to fine: a quarter-size search of +-48 px, then +-2 px at half and full
// size; and the block split in four, each quarter with its own shift, for the edges where two depths move apart).
// What the best match leaves is the change the motion does not explain: the block's residual (mean over its pixels
// of the largest of |dR|, |dG|, |dB|, 0..255). A pair's pop is its largest block residual; the report gives per path
// the pairs' median, 95th percentile and largest pop, the pairs over 12 and over 24, and the worst events. Its
// **spike** is the largest block residual above what the same content shows in the pairs either side (parallax at an
// edge is unexplained pair after pair; a pop comes once): median, p95, max, pairs over 8 and over 16. With
// --out, the worst events are written as crops (the outermost 32 px all round are not measured: the frame's new edge) (the two pictures and their difference, the block marked) to look at.
import fs from 'node:fs';
import path from 'node:path';
import { write } from './png.mjs';

const args = process.argv.slice(2);
const seqFile = args[0];
const opt = (k, d) => { const i = args.indexOf(k); return i >= 0 ? args[i + 1] : d; };
const outDir = opt('--out', null), top = +opt('--top', 8), jsonOut = opt('--json', null);
const only = opt('--path', null);
const B = 16;

const lines = fs.readFileSync(seqFile + '.txt', 'utf8').split('\n').filter(l => l && !l.startsWith('#'));
const idx = lines.map(l => {
  const f = l.trim().split(/\s+/);
  return { i: +f[0], path: f[1], step: +f[2], frame: +f[3], x: +f[4], y: +f[5], z: +f[6], s: +f[9], w: +f[10], h: +f[11] };
});
const fd = fs.openSync(seqFile, 'r');
// (each line is the picture at that place in the file; they can arrive out of order: pair them by their index)
{ let o = 0; for (const e of idx) { e.off = o; o += e.w * e.h * 3; } }
idx.sort((a, b) => a.i - b.i);
const offs = idx.map(e => e.off);
const readPic = k => {
  const e = idx[k], buf = Buffer.alloc(e.w * e.h * 3);
  fs.readSync(fd, buf, 0, buf.length, offs[k]);
  return { w: e.w, h: e.h, rgb: buf };
};
const lum = p => {
  const y = new Float32Array(p.w * p.h);
  for (let i = 0, j = 0; i < y.length; i++, j += 3) y[i] = 0.299 * p.rgb[j] + 0.587 * p.rgb[j + 1] + 0.114 * p.rgb[j + 2];
  return { w: p.w, h: p.h, y };
};
const half = l => {
  const w = l.w >> 1, h = l.h >> 1, y = new Float32Array(w * h);
  for (let j = 0; j < h; j++) for (let i = 0; i < w; i++) {
    const a = (2 * j) * l.w + 2 * i;
    y[j * w + i] = 0.25 * (l.y[a] + l.y[a + 1] + l.y[a + l.w] + l.y[a + l.w + 1]);
  }
  return { w, h, y };
};
// mean |a - b| of luminance over a block of b at (x, y) size n, matched against a at (x + dx, y + dy); Infinity off the picture
const sadL = (a, b, x, y, n, dx, dy, m) => {
  if (x + dx < 0 || y + dy < 0 || x + dx + n > a.w || y + dy + n > a.h || x < 0 || y < 0 || x + n > b.w || y + n > b.h) return Infinity;
  let s = 0;
  for (let j = 0; j < n; j += m) {
    let pa = (y + dy + j) * a.w + x + dx, pb = (y + j) * b.w + x;
    for (let i = 0; i < n; i += m) { s += Math.abs(a.y[pa + i] - b.y[pb + i]); }
  }
  return s;
};
// the residual in colour: the mean over the block of max |dR|, |dG|, |dB|
const resRGB = (a, b, x, y, n, dx, dy) => {
  if (x + dx < 0 || y + dy < 0 || x + dx + n > a.w || y + dy + n > a.h) return Infinity;
  let s = 0;
  for (let j = 0; j < n; j++) for (let i = 0; i < n; i++) {
    const pa = ((y + dy + j) * a.w + x + dx + i) * 3, pb = ((y + j) * b.w + x + i) * 3;
    s += Math.max(Math.abs(a.rgb[pa] - b.rgb[pb]), Math.abs(a.rgb[pa + 1] - b.rgb[pb + 1]), Math.abs(a.rgb[pa + 2] - b.rgb[pb + 2]));
  }
  return s / (n * n);
};
// the same at a shift in fractions of a pixel (bilinear in the earlier picture)
const resSub = (a, b, x, y, n, dx, dy) => {
  const ix = Math.floor(dx), iy = Math.floor(dy), fx = dx - ix, fy = dy - iy;
  if (x + ix < 0 || y + iy < 0 || x + ix + n + 1 > a.w || y + iy + n + 1 > a.h) return Infinity;
  let s = 0;
  for (let j = 0; j < n; j++) for (let i = 0; i < n; i++) {
    const p = ((y + iy + j) * a.w + x + ix + i) * 3, q = p + a.w * 3, pb = ((y + j) * b.w + x + i) * 3;
    let m = 0;
    for (let c = 0; c < 3; c++) {
      const v = (a.rgb[p + c] * (1 - fx) + a.rgb[p + 3 + c] * fx) * (1 - fy) + (a.rgb[q + c] * (1 - fx) + a.rgb[q + 3 + c] * fx) * fy;
      m = Math.max(m, Math.abs(v - b.rgb[pb + c]));
    }
    s += m;
  }
  return s / (n * n);
};
// the best shift of a block of size n at (x, y) of level b in level a, within +-r of (cx, cy)
const best = (a, b, x, y, n, cx, cy, r, m) => {
  let bd = Infinity, bx = cx, by = cy;
  for (let dy = cy - r; dy <= cy + r; dy++) for (let dx = cx - r; dx <= cx + r; dx++) {
    const d = sadL(a, b, x, y, n, dx, dy, m);
    if (d < bd || (d === bd && Math.abs(dx) + Math.abs(dy) < Math.abs(bx) + Math.abs(by))) { bd = d; bx = dx; by = dy; }
  }
  return [bx, by];
};

function pair(pa, pb) {
  const a0 = lum(pa), b0 = lum(pb), a1 = half(a0), b1 = half(b0), a2 = half(a1), b2 = half(b1);
  const nx = Math.floor(pa.w / B), ny = Math.floor(pa.h / B);
  const res = new Float32Array(nx * ny), sx = new Int16Array(nx * ny), sy = new Int16Array(nx * ny);
  let worst = { r: -1 };
  // (the outermost two blocks all round are left out: what enters the frame at its edge is not pop)
  for (let by = 2; by < ny - 2; by++) for (let bx = 2; bx < nx - 2; bx++) {
    const x0 = bx * B, y0 = by * B;
    // quarter size: an 8 x 8 window round the block's 4 x 4, +-12 (= +-48 px)
    let [dx, dy] = best(a2, b2, (x0 >> 2) - 2, (y0 >> 2) - 2, 8, 0, 0, 12, 1);
    if (!isFinite(sadL(a2, b2, (x0 >> 2) - 2, (y0 >> 2) - 2, 8, dx, dy, 1))) [dx, dy] = best(a2, b2, x0 >> 2, y0 >> 2, 4, 0, 0, 12, 1);
    [dx, dy] = best(a1, b1, x0 >> 1, y0 >> 1, 8, dx * 2, dy * 2, 2, 1);
    [dx, dy] = best(a0, b0, x0, y0, B, dx * 2, dy * 2, 2, 1);
    let r = resRGB(pa, pb, x0, y0, B, dx, dy);
    // also no motion at all (a still part: sky, the HUD-free corners)
    r = Math.min(r, resRGB(pa, pb, x0, y0, B, 0, 0));
    // and a quarter-pixel shift round the best (a slow camera slides a sharp edge by part of a pixel)
    if (r > 4) {
      for (let fy = -0.75; fy <= 0.75; fy += 0.25) for (let fx = -0.75; fx <= 0.75; fx += 0.25) {
        if (fx === 0 && fy === 0) continue;
        r = Math.min(r, resSub(pa, pb, x0, y0, B, dx + fx, dy + fy));
      }
    }
    if (r > 4) {
      // the block in four, each its own shift round the block's (two depths at an edge)
      let q = 0;
      for (const [ox, oy] of [[0, 0], [8, 0], [0, 8], [8, 8]]) {
        const [ex, ey] = best(a0, b0, x0 + ox, y0 + oy, 8, dx, dy, 4, 1);
        q += resRGB(pa, pb, x0 + ox, y0 + oy, 8, ex, ey) / 4;
      }
      r = Math.min(r, q);
    }
    if (!isFinite(r)) r = 0; // (off the picture's edge: what came in at the border is not pop)
    res[by * nx + bx] = r;
    sx[by * nx + bx] = dx;
    sy[by * nx + bx] = dy;
    if (r > worst.r) worst = { r, bx, by, dx, dy };
  }
  // a block's residual counts only as far as it stands above its neighbourhood's (TAA and shadow noise are broad)
  const sorted = Float32Array.from(res).sort();
  return { res, sx, sy, nx, ny, worst, median: sorted[sorted.length >> 1], p99: sorted[Math.floor(sorted.length * 0.99)] };
}

const crop = (p, x, y, w, h, k) => {
  const out = new Uint8Array(w * k * h * k * 4);
  for (let j = 0; j < h * k; j++) for (let i = 0; i < w * k; i++) {
    const sx = Math.min(p.w - 1, Math.max(0, x + Math.floor(i / k))), sy = Math.min(p.h - 1, Math.max(0, y + Math.floor(j / k)));
    const s = (sy * p.w + sx) * 3, d = (j * w * k + i) * 4;
    out[d] = p.rgb[s]; out[d + 1] = p.rgb[s + 1]; out[d + 2] = p.rgb[s + 2]; out[d + 3] = 255;
  }
  return { w: w * k, h: h * k, data: out };
};

const byPath = new Map();
for (let k = 1; k < idx.length; k++) {
  if (idx[k].path !== idx[k - 1].path) continue;
  if (only && idx[k].path !== only) continue;
  if (!byPath.has(idx[k].path)) byPath.set(idx[k].path, []);
  byPath.get(idx[k].path).push(k);
}
const report = {};
for (const [name, ks] of byPath) {
  const pops = [], rs = [];
  let prev = readPic(ks[0] - 1);
  for (const k of ks) {
    const cur = readPic(k);
    const r = pair(prev, cur);
    rs.push(r);
    pops.push({ k, s: idx[k].s, step: idx[k].step, pop: r.worst.r, at: [r.worst.bx * B, r.worst.by * B], shift: [r.worst.dx, r.worst.dy], median: r.median, p99: r.p99 });
    prev = cur;
  }
  // the spike: a block's residual above the largest in its neighbourhood in the pair before (where its content came
  // from: its own shift) and in the pair after (where it goes: the shift again), so that what the motion keeps
  // unexplained pair after pair (parallax at an edge) cancels and a change that comes once stands out
  const near = (r, x, y) => {
    if (!r) return 0;
    const bx = Math.floor(x / B), by = Math.floor(y / B);
    let m = 0;
    for (let j = by - 1; j <= by + 1; j++) for (let i = bx - 1; i <= bx + 1; i++) {
      if (i >= 0 && j >= 0 && i < r.nx && j < r.ny) m = Math.max(m, r.res[j * r.nx + i]);
    }
    return m;
  };
  for (let n = 0; n < rs.length; n++) {
    const r = rs[n];
    let best = { v: -1 };
    for (let b = 0; b < r.res.length; b++) {
      if (r.res[b] <= 0) continue;
      const x = (b % r.nx) * B + B / 2, y = Math.floor(b / r.nx) * B + B / 2;
      const around = Math.max(near(rs[n - 1], x + r.sx[b], y + r.sy[b]), near(rs[n + 1], x - r.sx[b], y - r.sy[b]));
      const v = r.res[b] - around;
      if (v > best.v) best = { v, b };
    }
    pops[n].spike = Math.max(0, best.v);
    pops[n].spikeAt = [(best.b % r.nx) * B, Math.floor(best.b / r.nx) * B];
  }
  const v = pops.map(p => p.pop).sort((a, b) => a - b);
  const q = f => v[Math.min(v.length - 1, Math.floor(v.length * f))];
  const worst = [...pops].sort((a, b) => b.pop - a.pop).slice(0, top);
  const sv = pops.map(p => p.spike).sort((a, b) => a - b);
  const sq = f => sv[Math.min(sv.length - 1, Math.floor(sv.length * f))];
  const spikes = [...pops].sort((a, b) => b.spike - a.spike).slice(0, top);
  report[name] = {
    pairs: pops.length, median: q(0.5), p95: q(0.95), max: v[v.length - 1],
    over12: v.filter(x => x > 12).length, over24: v.filter(x => x > 24).length,
    floor: pops.map(p => p.p99).sort((a, b) => a - b)[pops.length >> 1],
    worst: worst.map(p => ({ k: p.k, s: +p.s.toFixed(1), pop: +p.pop.toFixed(1), at: p.at, shift: p.shift })),
    series: pops.map(p => +p.pop.toFixed(1)),
    spike: { median: sq(0.5), p95: sq(0.95), max: sv[sv.length - 1], over8: sv.filter(x => x > 8).length, over16: sv.filter(x => x > 16).length },
    spikes: spikes.map(p => ({ k: p.k, s: +p.s.toFixed(1), spike: +p.spike.toFixed(1), at: p.spikeAt })),
  };
  console.log(`${name}: ${pops.length} pairs; pop median ${q(0.5).toFixed(1)}, p95 ${q(0.95).toFixed(1)}, max ${v[v.length - 1].toFixed(1)}; pairs over 12: ${report[name].over12}, over 24: ${report[name].over24}; the blocks' p99 (noise floor) median ${report[name].floor.toFixed(1)}`);
  for (const w of worst) console.log(`  #${w.k} at ${w.s.toFixed(1)} m: ${w.pop.toFixed(1)} at x ${w.at[0]} y ${w.at[1]} (shift ${w.shift})`);
  console.log(`${name} spikes: median ${sq(0.5).toFixed(1)}, p95 ${sq(0.95).toFixed(1)}, max ${sv[sv.length - 1].toFixed(1)}; pairs over 8: ${report[name].spike.over8}, over 16: ${report[name].spike.over16}`);
  for (const w of spikes) console.log(`  spike #${w.k} at ${w.s.toFixed(1)} m: ${w.spike.toFixed(1)} at x ${w.spikeAt[0]} y ${w.spikeAt[1]}`);
  if (outDir) {
    fs.mkdirSync(outDir, { recursive: true });
    const events = [...worst.slice(0, Math.min(top, 4)).map(w => ({ k: w.k, at: w.at, t: 'pop' })), ...spikes.slice(0, Math.min(top, 6)).map(w => ({ k: w.k, at: w.spikeAt, t: 'spike' }))];
    for (const w of events) {
      const a = readPic(w.k - 1), b = readPic(w.k);
      const [x, y] = w.at, cw = 96, ch = 64, cx = Math.max(0, x - 40), cy = Math.max(0, y - 24);
      const ca = crop(a, cx, cy, cw, ch, 3), cb = crop(b, cx, cy, cw, ch, 3);
      const tag = `${name}-${w.t}-${String(w.k).padStart(4, '0')}`;
      // one picture: the earlier crop, the later, their difference times four
      const W = ca.w, H = ca.h, trip = { w: 3 * W + 8, h: H, data: new Uint8Array((3 * W + 8) * H * 4).fill(255) };
      for (let j = 0; j < H; j++) for (let i = 0; i < W; i++) {
        const s0 = (j * W + i) * 4;
        for (let c = 0; c < 4; c++) {
          trip.data[(j * trip.w + i) * 4 + c] = ca.data[s0 + c];
          trip.data[(j * trip.w + W + 4 + i) * 4 + c] = cb.data[s0 + c];
          trip.data[(j * trip.w + 2 * W + 8 + i) * 4 + c] = c === 3 ? 255 : Math.min(255, 4 * Math.abs(ca.data[s0 + c] - cb.data[s0 + c]));
        }
      }
      write(path.join(outDir, `${tag}-ab.png`), trip);
      // the whole later picture with the block marked
      const full = crop(b, 0, 0, b.w, b.h, 1);
      for (let i = 0; i < B; i++) for (const [px, py] of [[x + i, y], [x + i, y + B - 1], [x, y + i], [x + B - 1, y + i]]) {
        const d = (py * b.w + px) * 4; full.data[d] = 255; full.data[d + 1] = 0; full.data[d + 2] = 255;
      }
      write(path.join(outDir, `${tag}-full.png`), full);
    }
  }
}
if (jsonOut) fs.writeFileSync(jsonOut, JSON.stringify(report));
