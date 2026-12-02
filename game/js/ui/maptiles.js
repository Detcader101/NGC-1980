// maptiles.js - (ngc/look-terrain) the map's endless world: square tiles in levels (level L: 2048 x 2^L m a side,
// 128 samples, so 16 x 2^L m a sample), baked in their own worker (ui/mapworker.js) as the view asks for them, coloured
// and hill-shaded here into small canvases, kept in an LRU cache. A tile not baked yet is drawn from the nearest coarser
// tile already in the cache, so panning and zooming never show a hard edge, only detail arriving. At most two tiles are
// in flight and the queue is nearest-the-centre first, so nothing stalls a frame.
//   const T = createMapTiles()
//   T.draw(ctx, view)         view: { half (px per m), px(x), py(z), x0, x1, z0, z1 (the world rectangle on screen) }
//   T.drawSettlements(ctx, view)   the wild villages and towns of the baked tiles (levels 0-3)
//   T.stats()                 { tiles, inflight, queued, level }
const N = 128, L0 = 2048, CAP = 220, MAXL = 10, FLIGHT = 2;
const clamp = (v, a, b) => v < a ? a : v > b ? b : v, lerp = (a, b, t) => a + (b - a) * t;
export function createMapTiles() {
  const tiles = new Map();   // key -> { L, i, j, cv, S, t }
  const pending = new Set(); let queue = [], frame = 0, lastL = 0, worker = null;
  try { worker = new Worker(new URL('./mapworker.js', import.meta.url), { type: 'module' }); } catch (e) { worker = null; }
  const key = (L, i, j) => L + ':' + i + ':' + j, size = L => L0 * 2 ** L;
  if (worker) worker.onmessage = ({ data: d }) => {
    pending.delete(d.key); const [L, i, j] = d.key.split(':').map(Number);
    tiles.set(d.key, { L, i, j, cv: colour(d.h, size(L) / N), S: d.S, t: frame });
    if (tiles.size > CAP) {   // the least recently drawn go
      const old = [...tiles.entries()].sort((a, b) => a[1].t - b[1].t);
      for (let k = 0; k < old.length && tiles.size > CAP; k++) if (old[k][1].t < frame) tiles.delete(old[k][0]);
    }
    pump();
  };
  function pump() {
    while (worker && pending.size < FLIGHT && queue.length) {
      const k = queue.shift(); if (pending.has(k) || tiles.has(k)) continue;
      const [L, i, j] = k.split(':').map(Number), S = size(L);
      pending.add(k); worker.postMessage({ key: k, x0: i * S, z0: j * S, size: S, n: N, sett: L <= 3 });
    }
  }
  function colour(h, c) {
    const cv = typeof OffscreenCanvas !== 'undefined' ? new OffscreenCanvas(N, N) : Object.assign(document.createElement('canvas'), { width: N, height: N });
    const x = cv.getContext('2d'), im = x.createImageData(N, N);
    const M = N + 2, at = (i, j) => h[(j + 1) * M + i + 1];   // (the worker's border: neighbours across the tile edge)
    for (let j = 0; j < N; j++) for (let i = 0; i < N; i++) {
      const y = at(i, j), o = (j * N + i) * 4; if (y !== y) { im.data[o + 3] = 0; continue; }   // NaN: the zone (drawn on its own)
      let col;
      if (y <= 0) { const t = clamp(-y / 30, 0, 1); col = [lerp(28, 8, t), lerp(92, 34, t), lerp(118, 78, t)]; }
      else if (y < 2.5) col = [176, 164, 112];
      else {
        const t1 = clamp((y - 4) / 60, 0, 1), t2 = clamp((y - 60) / 140, 0, 1), t3 = clamp((y - 200) / 250, 0, 1), t4 = clamp((y - 600) / 500, 0, 1);
        col = [lerp(lerp(lerp(lerp(52, 92, t1), 128, t2), 150, t3), 235, t4), lerp(lerp(lerp(lerp(112, 120, t1), 112, t2), 146, t3), 238, t4), lerp(lerp(lerp(lerp(52, 62, t1), 78, t2), 140, t3), 244, t4)];
        const g = (u, v) => { let t = 0; for (let k = -1; k <= 1; k++) t += at(Math.max(-1, Math.min(N, u)), Math.max(-1, Math.min(N, v + k))); return t / 3; }, g2 = (u, v) => { let t = 0; for (let k = -1; k <= 1; k++) t += at(Math.max(-1, Math.min(N, u + k)), Math.max(-1, Math.min(N, v))); return t / 3; };
        const a = g(i + 1, j), b = g(i - 1, j), e = g2(i, j + 1), f = g2(i, j - 1);   // (gradients over a 3-sample band: the wild land's 20-55 m sine ripples don't stripe the map)
        const hx = (a === a && b === b) ? a - b : 0, hz = (e === e && f === f) ? e - f : 0, sh = clamp(1 + (hx + hz) / (4 * c) * 0.8, 0.6, 1.3);   // (gentle: the wild land's short sine ripples alias into stripes when shaded hard)
        col = col.map(v => clamp(v * sh, 0, 255));
      }
      im.data[o] = col[0]; im.data[o + 1] = col[1]; im.data[o + 2] = col[2]; im.data[o + 3] = 255;
    }
    x.putImageData(im, 0, 0); return cv;
  }
  const levelFor = half => clamp(Math.round(Math.log2(Math.max(1e-9, 2 / half) / (L0 / N))), 0, MAXL);   // ~2 screen px a sample
  function visit(view, L, fn) {
    const S = size(L), i0 = Math.floor(view.x0 / S), i1 = Math.floor(view.x1 / S), j0 = Math.floor(view.z0 / S), j1 = Math.floor(view.z1 / S);
    if ((i1 - i0 + 1) * (j1 - j0 + 1) > 400) return;
    for (let j = j0; j <= j1; j++) for (let i = i0; i <= i1; i++) fn(i, j, S);
  }
  const T = {
    draw(ctx, view) {
      frame++; const L = levelFor(view.half); lastL = L; const want = [];
      const cx = (view.x0 + view.x1) / 2, cz = (view.z0 + view.z1) / 2;
      visit(view, L, (i, j, S) => {
        const k = key(L, i, j), t = tiles.get(k), X = view.px(i * S), Y = view.py(j * S), W = S * view.half;
        if (t) { t.t = frame; ctx.drawImage(t.cv, X, Y, W + 0.5, W + 0.5); return; }
        if (!pending.has(k)) want.push([Math.hypot((i + 0.5) * S - cx, (j + 0.5) * S - cz), k]);
        for (let up = 1; up <= 5; up++) {   // a coarser tile already here: its part of this one
          const P = L + up; if (P > MAXL) break; const f = 2 ** up, pi = Math.floor(i / f), pj = Math.floor(j / f), p = tiles.get(key(P, pi, pj));
          if (!p) continue; p.t = frame; const s = N / f, sx = (i - pi * f) * s, sy = (j - pj * f) * s;
          ctx.drawImage(p.cv, sx, sy, s, s, X, Y, W + 0.5, W + 0.5); break;
        }
      });
      // and one coarse level under the view, so a fast zoom-out or pan always has something
      const Lc = Math.min(MAXL, L + 3); visit(view, Lc, (i, j, S) => { const k = key(Lc, i, j); if (!tiles.has(k) && !pending.has(k)) want.push([1e12 + Math.hypot((i + 0.5) * S - cx, (j + 0.5) * S - cz), k]); else if (tiles.has(k)) tiles.get(k).t = frame; });
      want.sort((a, b) => b[0] - a[0]); queue = want.map(w => w[1]).reverse(); pump();
    },
    drawSettlements(ctx, view, style = {}) {
      const L = levelFor(view.half); if (L > 3) return;
      ctx.font = '11px monospace'; ctx.textAlign = 'left';
      visit(view, L, (i, j) => {
        const t = tiles.get(key(L, i, j)); if (!t || !t.S) return;
        for (const [x, z, R, sz] of t.S) {
          const X = view.px(x), Y = view.py(z), r = Math.max(2.5, R * view.half * 0.5);
          ctx.fillStyle = 'rgba(200,170,140,.85)'; ctx.fillRect(X - r, Y - r, 2 * r, 2 * r);
          if (view.half > 0.06 || style.labels) { ctx.fillStyle = 'rgba(230,220,200,.8)'; ctx.fillText(sz.toUpperCase(), X + r + 4, Y + 4); }
        }
      });
    },
    stats: () => ({ tiles: tiles.size, inflight: pending.size, queued: queue.length, level: lastL }),
  };
  return T;
}
