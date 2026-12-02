// raster.mjs: our own small software rasteriser for trees.mjs (no GPU, no download run): orthographic views of
// textured, alpha-cut triangles into a tile of colour, coverage, normal and depth. Supersampled (SS x SS samples a
// pixel), nearest texel per sample (the supersampling filters), a z-buffer per sample.
//
// A view: c (the tile's centre in the world), F (the direction it looks along, unit), half (the half-width of the
// tile in metres). Screen right R = F x up, screen up U = R x F (up = +y, or +z when F is vertical).
// The tile's normal is in the view's frame: x along R, y along U, z towards the viewer (-F), each leaf's normal turned
// to the viewer (leaves show both faces).

export function frame(F) {
  const up = Math.abs(F[1]) > 0.95 ? [0, 0, -1] : [0, 1, 0];
  const R = norm(cross(F, up)), U = cross(R, F);
  return { R, U };
}
export const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
export const dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
export const norm = a => { const l = Math.hypot(a[0], a[1], a[2]) || 1; return [a[0] / l, a[1] / l, a[2] / l]; };
export const sub = (a, b) => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
export const add = (a, b) => [a[0] + b[0], a[1] + b[1], a[2] + b[2]];
export const mulv = (a, k) => [a[0] * k, a[1] * k, a[2] * k];

// sRGB byte -> linear
const LIN = Float32Array.from({ length: 256 }, (_, v) => { const x = v / 255; return x <= 0.04045 ? x / 12.92 : Math.pow((x + 0.055) / 1.055, 2.4); });

// A texture as the rasteriser samples it: { w, h, d: RGBA bytes }, `alpha` an optional cut-out of the same size (its
// red channel), `xf` a KHR_texture_transform ({ scale, offset }), `wrap` repeats.
export function sampler(tex, alpha, xf) {
  const { w, h, d } = tex;
  const sx = xf ? xf.scale[0] : 1, sy = xf ? xf.scale[1] : 1, ox = xf ? xf.offset[0] : 0, oy = xf ? xf.offset[1] : 0;
  const ad = alpha ? alpha.d : null, aw = alpha ? alpha.w : 0, ah = alpha ? alpha.h : 0;
  return (u, v, out) => {
    u = u * sx + ox; v = v * sy + oy;
    u -= Math.floor(u); v -= Math.floor(v);
    const x = Math.min(w - 1, (u * w) | 0), y = Math.min(h - 1, (v * h) | 0), k = (y * w + x) * 4;
    out[0] = LIN[d[k]]; out[1] = LIN[d[k + 1]]; out[2] = LIN[d[k + 2]];
    if (ad) { const xa = Math.min(aw - 1, (u * aw) | 0), ya = Math.min(ah - 1, (v * ah) | 0); out[3] = ad[(ya * aw + xa) * 4] / 255; } else out[3] = 1;
  };
}

// Draws `parts` ({ pos, nor, uv, idx: Float64Array / Uint32Array, tris: indices of the triangles to draw (into idx / 3),
// sample: a sampler, shade(p) -> a factor, or the per-vertex `col` }) into a T x T tile seen from `view`.
// Returns { T, rgb: Float32Array 3T², a: Float32Array T² (coverage), n: Float32Array 2T² (x, y), z: Float32Array T² }.
export function render(parts, view, T, SS = 3) {
  const N = T * SS, NN = N * N;
  const { R, U } = view.R ? view : { ...view, ...frame(view.F) };
  const F = view.F, c = view.c, half = view.half;
  const zb = new Float32Array(NN).fill(Infinity);
  const col = new Float32Array(NN * 3), nrm = new Float32Array(NN * 3);
  const px = new Float64Array(3), py = new Float64Array(3), pz = new Float64Array(3);
  const tx = [0, 0, 0, 0];
  const k = N / (2 * half);
  for (const part of parts) {
    const { pos, nor, uv, idx, tris, sample, shade, vcol } = part;
    for (const t of tris) {
      for (let j = 0; j < 3; j++) {
        const i = idx[t * 3 + j], q = [pos[i * 3] - c[0], pos[i * 3 + 1] - c[1], pos[i * 3 + 2] - c[2]];
        px[j] = (dot(q, R) + half) * k; py[j] = (half - dot(q, U)) * k; pz[j] = dot(q, F);
      }
      const area = (px[1] - px[0]) * (py[2] - py[0]) - (px[2] - px[0]) * (py[1] - py[0]);
      if (Math.abs(area) < 1e-12) continue;
      const x0 = Math.max(0, Math.floor(Math.min(px[0], px[1], px[2]))), x1 = Math.min(N - 1, Math.ceil(Math.max(px[0], px[1], px[2])));
      const y0 = Math.max(0, Math.floor(Math.min(py[0], py[1], py[2]))), y1 = Math.min(N - 1, Math.ceil(Math.max(py[0], py[1], py[2])));
      if (x0 > x1 || y0 > y1) continue;
      const i0 = idx[t * 3], i1 = idx[t * 3 + 1], i2 = idx[t * 3 + 2];
      for (let y = y0; y <= y1; y++) {
        const sy = y + 0.5;
        for (let x = x0; x <= x1; x++) {
          const sx = x + 0.5;
          const w0 = ((px[1] - sx) * (py[2] - sy) - (px[2] - sx) * (py[1] - sy)) / area;
          const w1 = ((px[2] - sx) * (py[0] - sy) - (px[0] - sx) * (py[2] - sy)) / area;
          const w2 = 1 - w0 - w1;
          if (w0 < 0 || w1 < 0 || w2 < 0) continue;
          const z = w0 * pz[0] + w1 * pz[1] + w2 * pz[2], s = y * N + x;
          if (z >= zb[s]) continue;
          let r, g, b;
          if (sample) {
            sample(w0 * uv[i0 * 2] + w1 * uv[i1 * 2] + w2 * uv[i2 * 2], w0 * uv[i0 * 2 + 1] + w1 * uv[i1 * 2 + 1] + w2 * uv[i2 * 2 + 1], tx);
            if (tx[3] < 0.5) continue;
            [r, g, b] = tx;
          } else {
            r = w0 * vcol[i0 * 3] + w1 * vcol[i1 * 3] + w2 * vcol[i2 * 3];
            g = w0 * vcol[i0 * 3 + 1] + w1 * vcol[i1 * 3 + 1] + w2 * vcol[i2 * 3 + 1];
            b = w0 * vcol[i0 * 3 + 2] + w1 * vcol[i1 * 3 + 2] + w2 * vcol[i2 * 3 + 2];
          }
          zb[s] = z;
          let nx = w0 * nor[i0 * 3] + w1 * nor[i1 * 3] + w2 * nor[i2 * 3];
          let ny = w0 * nor[i0 * 3 + 1] + w1 * nor[i1 * 3 + 1] + w2 * nor[i2 * 3 + 1];
          let nz = w0 * nor[i0 * 3 + 2] + w1 * nor[i1 * 3 + 2] + w2 * nor[i2 * 3 + 2];
          // in the view's frame, turned to the viewer
          let a = nx * R[0] + ny * R[1] + nz * R[2], bb = nx * U[0] + ny * U[1] + nz * U[2], cc = -(nx * F[0] + ny * F[1] + nz * F[2]);
          if (cc < 0) { a = -a; bb = -bb; cc = -cc; }
          const l = Math.hypot(a, bb, cc) || 1;
          const f = shade ? shade(w0, w1, w2, i0, i1, i2, z) : 1;
          col[s * 3] = r * f; col[s * 3 + 1] = g * f; col[s * 3 + 2] = b * f;
          nrm[s * 3] = a / l; nrm[s * 3 + 1] = bb / l; nrm[s * 3 + 2] = cc / l;
        }
      }
    }
  }
  // down to the tile: coverage, the mean colour and normal of the covered samples, the nearest depth
  const rgb = new Float32Array(T * T * 3), A = new Float32Array(T * T), n = new Float32Array(T * T * 2), Z = new Float32Array(T * T).fill(Infinity);
  for (let y = 0; y < T; y++) for (let x = 0; x < T; x++) {
    let cnt = 0, r = 0, g = 0, b = 0, nx = 0, ny = 0, nz = 0, zmin = Infinity;
    for (let j = 0; j < SS; j++) for (let i = 0; i < SS; i++) {
      const s = (y * SS + j) * N + x * SS + i;
      if (zb[s] === Infinity) continue;
      cnt++; r += col[s * 3]; g += col[s * 3 + 1]; b += col[s * 3 + 2];
      nx += nrm[s * 3]; ny += nrm[s * 3 + 1]; nz += nrm[s * 3 + 2]; zmin = Math.min(zmin, zb[s]);
    }
    const p = y * T + x;
    A[p] = cnt / (SS * SS);
    if (cnt) {
      rgb[p * 3] = r / cnt; rgb[p * 3 + 1] = g / cnt; rgb[p * 3 + 2] = b / cnt;
      const l = Math.hypot(nx, ny, nz) || 1; n[p * 2] = nx / l; n[p * 2 + 1] = ny / l; Z[p] = zmin;
    }
  }
  return { T, rgb, a: A, n, z: Z };
}

// Fills the colour and normal of the uncovered texels from their covered neighbours (rings outwards), so that the
// mips of a cut-out do not darken at its edges.
export function dilate(tile, rings = 64) {
  const { T, rgb, a, n } = tile;
  let have = Uint8Array.from(a, v => (v > 0 ? 1 : 0));
  for (let r = 0; r < rings; r++) {
    const next = have.slice();
    let any = false;
    for (let y = 0; y < T; y++) for (let x = 0; x < T; x++) {
      const p = y * T + x;
      if (have[p]) continue;
      let cnt = 0, s = [0, 0, 0, 0, 0];
      for (const [dx, dy] of [[1, 0], [-1, 0], [0, 1], [0, -1]]) {
        const X = x + dx, Y = y + dy;
        if (X < 0 || Y < 0 || X >= T || Y >= T) continue;
        const q = Y * T + X;
        if (!have[q]) continue;
        cnt++; s[0] += rgb[q * 3]; s[1] += rgb[q * 3 + 1]; s[2] += rgb[q * 3 + 2]; s[3] += n[q * 2]; s[4] += n[q * 2 + 1];
      }
      if (!cnt) continue;
      rgb[p * 3] = s[0] / cnt; rgb[p * 3 + 1] = s[1] / cnt; rgb[p * 3 + 2] = s[2] / cnt; n[p * 2] = s[3] / cnt; n[p * 2 + 1] = s[4] / cnt;
      next[p] = 1; any = true;
    }
    have = next;
    if (!any) break;
  }
  return tile;
}
