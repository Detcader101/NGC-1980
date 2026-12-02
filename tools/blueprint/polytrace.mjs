#!/usr/bin/env node
// polytrace.mjs - turn hand-digitised outlines (polylines in reference-image pixels) into a trace JSON that
// blueprint/fit.mjs reads (the same format trace3view.mjs writes), for references that a flood-fill tracer cannot read:
// photographs (a body in front of a wall, wheels, shadows) and busy maintenance drawings. Each view is registered on two
// reference points of known model position (wheel hub centres, lamp centres, a labelled dimension's ends): a similarity
// transform (scale, rotation, offset) maps image px to model metres, so a tilted photo or a scan needs no rectifying.
//   node blueprint/polytrace.mjs config.json            -> writes config.out (trace JSON) next to the config
// Config (model frame: x right, y up, nose -z; all polylines in image px; any view may be left out):
// {
//   "source": "...", "frame": "...", "out": "trace.json", "module": "NAME_TRACE" (optional: also write trace.js),
//   "side":  { "image": "...", "a": [px, py], "b": [px, py], "za": 1.08, "zb": -1.08, "ya": 0.381, "yb": 0.381,
//              "s": 200, "z": [-1.9, 1.9], "y": [-0.1, 2.1],
//              "top": [[[px,py],...], ...], "bottom": [[[px,py],...], ...],
//              "exclude": { "top": [[z0, z1]], "bottom": [[z0, z1]] } },
//   "front": { "image": "...", "a": [px, py], "b": [px, py], "xa": -0.67, "xb": 0.67, "ya": 0.0, "yb": 0.0,
//              "s": 200, "x": [-1.2, 1.2], "y": [-0.1, 2.1], "left": [[[px,py],...]], "right": [[[px,py],...]],
//              "exclude": [[y0, y1]] },
//   "top":   { "image": "...", "a": [px, py], "b": [px, py], "za": -1.08, "zb": 1.08, "xa": 0, "xb": 0,
//              "s": 200, "z": [-1.9, 1.9], "x": [-1.2, 1.2], "edge": [[[px,py],...]], "exclude": [[z0, z1]] }
// }
// "flip": true in a view mirrors the image first (needed when the image's left-right runs against the model axis while
// its up is model up: a right-side photo with the nose to the right maps image right to model -z).
// side: a / b are two points whose model (z, y) are (za, ya) / (zb, yb) (the hubs: same y). Per model z, the silhouette top
// is the highest point of any "top" polyline over that z, the bottom the lowest of any "bottom" polyline.
// front: a / b have model (x, y) = (xa, ya) / (xb, yb); per model y the left edge is the outermost "left" polyline
// point (most negative x), the right edge the outermost "right" one; written as half-widths left = -x, right = x.
// top: a / b have model (z, x) = (za, xa) / (zb, xb) (the hubs on the centre line or one side: give their x); per z the
// half-width is the largest |x| of any "edge" polyline.
// The output's calibration describes a virtual drawing at s px/m (side: z grows to the right, ground row = groundPx;
// top: z to the right, centre row centrePx; front: centre column centrePx), which is what the dev page's ?ref=...&mask=1
// renders for fit.mjs.
import fs from 'node:fs';
import path from 'node:path';
const cfgPath = process.argv[2]; if (!cfgPath) { console.error('usage: node polytrace.mjs config.json'); process.exit(1); }
const cfg = JSON.parse(fs.readFileSync(cfgPath, 'utf8')), base = path.dirname(path.resolve(cfgPath));
const r4 = v => v == null ? null : +v.toFixed(4);
// similarity: image px -> model (u, v) given two points a, b with model coords A, B (u along the first axis, v the second)
function sim(a, b, A, B, flip) {
  if (flip) { const F = p => [-p[0], p[1]], g = sim(F(a), F(b), A, B); return p => g(F(p)); }
  const dx = b[0] - a[0], dy = -(b[1] - a[1]), dU = B[0] - A[0], dV = B[1] - A[1];   // (image y flipped: up = +)
  // complex ratio (dU + i dV) / (dx + i dy) with the image's y flipped (image y grows down, model v grows up)
  const den = dx * dx + dy * dy, re = (dU * dx + dV * dy) / den, im = (dV * dx - dU * dy) / den;
  return p => { const px = p[0] - a[0], py = -(p[1] - a[1]); return [A[0] + re * px - im * py, A[1] + im * px + re * py]; };
}
// (local) projective registration for oblique photos: "pts": [[[px, py], [u, v]], ...] (4 or more points in one model
// plane, e.g. hub centres and the tyres' ground contacts on the near side) -> the least-squares plane homography.
// Off-plane features are read as if they lay in that plane (state their offset in the source note).
// (local) "affine": true with "pts": a least-squares affine map instead (telephoto photos: weak perspective; a homography
// on points that lie on two vertical lines only - the tyres - extrapolates keystone above them)
export function affine(pts) {
  const sol = k => { const N = Array.from({ length: 3 }, () => [0, 0, 0, 0]);
    for (const [[x, y], q] of pts) { const r = [x, y, 1]; for (let i = 0; i < 3; i++) { for (let j = 0; j < 3; j++) N[i][j] += r[i] * r[j]; N[i][3] += r[i] * q[k]; } }
    for (let c = 0; c < 3; c++) { let p = c; for (let r = c + 1; r < 3; r++) if (Math.abs(N[r][c]) > Math.abs(N[p][c])) p = r; [N[c], N[p]] = [N[p], N[c]]; for (let r = 0; r < 3; r++) if (r !== c) { const m = N[r][c] / N[c][c]; for (let j = c; j < 4; j++) N[r][j] -= m * N[c][j]; } }
    return N.map((r, i) => r[3] / r[i]); };
  const a = sol(0), b = sol(1); return [a[0], a[1], a[2], b[0], b[1], b[2], 0, 0, 1];
}
export function homography(pts) {
  const A = [], b = [];
  for (const [[x, y], [u, v]] of pts) { A.push([x, y, 1, 0, 0, 0, -u * x, -u * y]); b.push(u); A.push([0, 0, 0, x, y, 1, -v * x, -v * y]); b.push(v); }
  const N = Array.from({ length: 8 }, (_, i) => Array.from({ length: 9 }, (_, j) => j < 8 ? A.reduce((a, r) => a + r[i] * r[j], 0) : A.reduce((a, r, k) => a + r[i] * b[k], 0)));
  for (let c = 0; c < 8; c++) { let p = c; for (let r = c + 1; r < 8; r++) if (Math.abs(N[r][c]) > Math.abs(N[p][c])) p = r; [N[c], N[p]] = [N[p], N[c]];
    for (let r = 0; r < 8; r++) if (r !== c) { const k = N[r][c] / N[c][c]; for (let j = c; j < 9; j++) N[r][j] -= k * N[c][j]; } }
  const h = N.map((r, i) => r[8] / r[i]); h.push(1); return h;
}
const inv3 = m => { const [a, b, c, d, e, f, g, h, i] = m, A = e * i - f * h, B = -(d * i - f * g), C = d * h - e * g, det = a * A + b * B + c * C;
  return [A, -(b * i - c * h), b * f - c * e, B, a * i - c * g, -(a * f - c * d), C, -(a * h - b * g), a * e - b * d].map(v => v / det); };
// (local) a polyline off the registration plane: "K": { "f": px, "cx": px, "cy": px } and "x0" (the plane's model x) give
// the camera; a polyline written { "x": xp, "pts": [...] } is then mapped through the homography of the plane x = xp.
export function planeAt(h, K, x0, xp) {
  const Hi = inv3(h), Ki = [1 / K.f, 0, -K.cx / K.f, 0, 1 / K.f, -K.cy / K.f, 0, 0, 1];
  const mul = (A, B) => [0, 1, 2].flatMap(r => [0, 1, 2].map(c => A[r * 3] * B[c] + A[r * 3 + 1] * B[3 + c] + A[r * 3 + 2] * B[6 + c]));
  const M = mul(Ki, Hi), col = j => [M[j], M[3 + j], M[6 + j]], n = v => Math.hypot(...v);
  let c1 = col(0), c2 = col(1), t = col(2); const lam = (n(c1) + n(c2)) / 2 * (t[2] < 0 ? -1 : 1);
  c1 = c1.map(v => v / lam); c2 = c2.map(v => v / lam); t = t.map(v => v / lam);
  const rx = [c2[1] * c1[2] - c2[2] * c1[1], c2[2] * c1[0] - c2[0] * c1[2], c2[0] * c1[1] - c2[1] * c1[0]], rn = n(rx), d = xp - x0;
  const t2 = t.map((v, i) => v + d * rx[i] / rn), Kk = [K.f, 0, K.cx, 0, K.f, K.cy, 0, 0, 1];
  const P = mul(Kk, [c1[0], c2[0], t2[0], c1[1], c2[1], t2[1], c1[2], c2[2], t2[2]]), Hp = inv3(P);
  return Hp.map(v => v / Hp[8]);
}
// (local) full camera pose for oblique photos: "pts3": [[[px, py], [x, y, z]], ...] (6 or more model points, any planes)
// and "K" -> rotation + translation by Levenberg-Marquardt on the reprojection error, started from the homography of the
// points' (z, y) as if they lay in the plane x = x0. A polyline { "x": xp, "pts": [...] } is then mapped by intersecting
// each pixel's ray with the plane x = xp. Returns { map(xp) -> (px -> [z, y]), rms (px), res: per-point px errors }.
export function solvePose(pts3, K, x0) {
  const h0 = homography(pts3.map(([p, X]) => [p, [X[2], X[1]]]));
  const Hi = inv3(h0), Ki = [1 / K.f, 0, -K.cx / K.f, 0, 1 / K.f, -K.cy / K.f, 0, 0, 1];
  const mul = (A, B) => [0, 1, 2].flatMap(r => [0, 1, 2].map(c => A[r * 3] * B[c] + A[r * 3 + 1] * B[3 + c] + A[r * 3 + 2] * B[6 + c]));
  const M = mul(Ki, Hi), col = j => [M[j], M[3 + j], M[6 + j]], n = v => Math.hypot(...v), cr = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
  let c1 = col(0), c2 = col(1), t = col(2); const lam = (n(c1) + n(c2)) / 2 * (t[2] < 0 ? -1 : 1); c1 = c1.map(v => v / lam); c2 = c2.map(v => v / lam); t = t.map(v => v / lam);
  // R columns: x axis = c2 x c1, y = c2, z = c1 (orthonormalised); t for the model origin = t - x0 * rx
  let rz = c1.map(v => v / n(c1)), rx = cr(c2, rz); rx = rx.map(v => v / n(rx)); let ry = cr(rz, rx);
  let R = [rx[0], ry[0], rz[0], rx[1], ry[1], rz[1], rx[2], ry[2], rz[2]], T = t.map((v, i) => v - x0 * rx[i]);
  const rod = w => { const th = Math.hypot(...w); if (th < 1e-12) return [1, 0, 0, 0, 1, 0, 0, 0, 1]; const [a, b, c] = w.map(v => v / th), C = Math.cos(th), S = Math.sin(th), V = 1 - C;
    return [C + a * a * V, a * b * V - c * S, a * c * V + b * S, b * a * V + c * S, C + b * b * V, b * c * V - a * S, c * a * V - b * S, c * b * V + a * S, C + c * c * V]; };
  const proj = (Rm, Tv, X) => { const c = [0, 1, 2].map(i => Rm[i * 3] * X[0] + Rm[i * 3 + 1] * X[1] + Rm[i * 3 + 2] * X[2] + Tv[i]); return [K.f * c[0] / c[2] + K.cx, K.f * c[1] / c[2] + K.cy]; };
  const resid = q => { const Rm = mul(rod(q.slice(0, 3)), R), Tv = q.slice(3); return pts3.flatMap(([p, X]) => { const u = proj(Rm, Tv, X); return [u[0] - p[0], u[1] - p[1]]; }); };
  let q = [0, 0, 0, ...T], lamLM = 1e-3, e0 = resid(q), E0 = e0.reduce((a, v) => a + v * v, 0);
  for (let it = 0; it < 200; it++) {
    const J = q.map((_, k) => { const d = k < 3 ? 1e-6 : 1e-5, qq = q.slice(); qq[k] += d; return resid(qq).map((v, i) => (v - e0[i]) / d); });
    const A = q.map((_, a) => q.map((_, b) => J[a].reduce((s2, v, i) => s2 + v * J[b][i], 0) * (a === b ? 1 + lamLM : 1))), g = q.map((_, a) => -J[a].reduce((s2, v, i) => s2 + v * e0[i], 0));
    const N = A.map((r, i) => [...r, g[i]]); for (let c = 0; c < 6; c++) { let p = c; for (let r = c + 1; r < 6; r++) if (Math.abs(N[r][c]) > Math.abs(N[p][c])) p = r; [N[c], N[p]] = [N[p], N[c]]; for (let r = 0; r < 6; r++) if (r !== c) { const k = N[r][c] / N[c][c]; for (let j = c; j < 7; j++) N[r][j] -= k * N[c][j]; } }
    const dq = N.map((r, i) => r[6] / r[i]), q2 = q.map((v, i) => v + dq[i]), e2 = resid(q2), E2 = e2.reduce((a, v) => a + v * v, 0);
    if (E2 < E0) { q = q2; e0 = e2; if (E0 - E2 < 1e-9 * E0) { E0 = E2; break; } E0 = E2; lamLM /= 3; } else lamLM *= 4;
  }
  const Rf = mul(rod(q.slice(0, 3)), R), Tf = q.slice(3), Rt = [Rf[0], Rf[3], Rf[6], Rf[1], Rf[4], Rf[7], Rf[2], Rf[5], Rf[8]];
  const C = [0, 1, 2].map(i => -(Rt[i * 3] * Tf[0] + Rt[i * 3 + 1] * Tf[1] + Rt[i * 3 + 2] * Tf[2]));   // camera centre in model coords
  const map = xp => p => { const dc = [(p[0] - K.cx) / K.f, (p[1] - K.cy) / K.f, 1], d = [0, 1, 2].map(i => Rt[i * 3] * dc[0] + Rt[i * 3 + 1] * dc[1] + Rt[i * 3 + 2] * dc[2]); const k = (xp - C[0]) / d[0]; return [C[2] + k * d[2], C[1] + k * d[1]]; };
  const res = []; for (let i = 0; i < e0.length; i += 2) res.push(Math.hypot(e0[i], e0[i + 1]));
  return { map, rms: Math.sqrt(E0 / pts3.length), res, C, R: Rf, T: Tf };
}
const hmap = h => p => { const w = h[6] * p[0] + h[7] * p[1] + 1; return [(h[0] * p[0] + h[1] * p[1] + h[2]) / w, (h[3] * p[0] + h[4] * p[1] + h[5]) / w]; };
// value of a polyline (model coords [u, v]) at u: every segment that spans u, reduced by pick (max / min)
function at(lines, u, pick) {
  let best = null;
  for (const L of lines) for (let i = 1; i < L.length; i++) {
    const [u0, v0] = L[i - 1], [u1, v1] = L[i]; if ((u < Math.min(u0, u1)) || (u > Math.max(u0, u1))) continue;
    const v = u1 === u0 ? pick(v0, v1) : v0 + (v1 - v0) * (u - u0) / (u1 - u0);
    best = best == null ? v : pick(best, v);
  }
  return best;
}
const ex = (u, list) => (list || []).some(([a, b]) => u >= a && u <= b);
const out = { source: cfg.source, frame: cfg.frame, calibration: {} };
if (cfg.side) {
  const S = cfg.side, PO = S.pts3 ? solvePose(S.pts3, S.K, S.x0 ?? 0) : null, HM = S.pts ? (S.affine ? affine(S.pts) : homography(S.pts)) : null;
  const f = PO ? PO.map(S.x0 ?? 0) : HM ? hmap(HM) : sim(S.a, S.b, [S.za, S.ya], [S.zb, S.yb], S.flip);
  if (PO) console.log('side pose: rms ' + PO.rms.toFixed(1) + ' px, per point ' + PO.res.map(v => v.toFixed(1)).join(' ') + ' px; camera at x ' + PO.C.map(v => v.toFixed(2)).join(' '));
  if (HM) console.log('side homography residuals (m):', S.pts.map(([p, q]) => { const r = f(p); return Math.hypot(r[0] - q[0], r[1] - q[1]).toFixed(3); }).join(' '));
  // ("yScale": k) an illustration whose height disagrees with the official overall height: heights scaled about the
  // ground after the wheelbase registration (state both figures in the source note)
  const ys = S.yScale ?? 1, f2 = p => { const [u, v] = f(p); return [u, v * ys]; };
  const mapL = L => Array.isArray(L) ? L.map(f2) : L.pts.map(p => { const [u, v] = (PO ? PO.map(L.x) : HM && S.K ? hmap(planeAt(HM, S.K, S.x0 ?? 0, L.x)) : f)(p); return [u, v * ys]; });
  const T = (S.top || []).map(mapL), B = (S.bottom || []).map(mapL);
  const extra = Object.fromEntries(Object.entries(S.extra || {}).map(([k, v]) => [k, v.map(mapL)]));
  const W = Math.round((S.z[1] - S.z[0]) * S.s), H = Math.round((S.y[1] - S.y[0]) * S.s);
  out.calibration.side = { x0: 0, x1: W, rows: [0, H], s: S.s, zAtX0: S.z[0], groundPx: Math.round(S.y[1] * S.s), yGround: 0, W, H, image: S.image, flip: !!S.flip, hom: HM, pose: PO ? { R: PO.R, T: PO.T, K: S.K } : undefined, xPlane: S.x0, imageSize: S.imageSize, a: S.a, b: S.b, za: S.za, zb: S.zb, ya: S.ya, yb: S.yb };
  out.side = [];
  for (let i = 0; i <= W; i++) {
    const z = S.z[0] + i / S.s, t = at(T, z, Math.max), b = at(B, z, Math.min);
    out.side.push({ z: r4(z), top: t != null && b != null && !ex(z, S.exclude?.top) ? r4(t) : null, bottom: t != null && b != null && !ex(z, S.exclude?.bottom) ? r4(b) : null });
  }
  out.lines = out.lines || {}; out.lines.side = { top: T.map(L => L.map(p => p.map(r4))), bottom: B.map(L => L.map(p => p.map(r4))) };
  for (const [k, v] of Object.entries(extra)) out.lines.side[k] = v.map(L => L.map(p => p.map(r4)));   // ("extra": named outlines not sampled into the trace, e.g. a canvas cover)
}
if (cfg.front) {
  const F = cfg.front, f = sim(F.a, F.b, [F.xa, F.ya], [F.xb, F.yb], F.flip);
  // per y: swap to (y, x) so at() can scan along y
  const Lf = (F.left || []).map(L => L.map(p => { const [x, y] = f(p); return [y, x]; })), Rf = (F.right || []).map(L => L.map(p => { const [x, y] = f(p); return [y, x]; }));
  const W = Math.round((F.x[1] - F.x[0]) * F.s), H = Math.round((F.y[1] - F.y[0]) * F.s);
  out.calibration.front = { rows: [0, H], cols: [0, W], s: F.s, centrePx: Math.round(-F.x[0] * F.s), groundPx: Math.round(F.y[1] * F.s), yGround: 0, W, H, image: F.image, flip: !!F.flip, a: F.a, b: F.b, xa: F.xa, xb: F.xb, ya: F.ya, yb: F.yb };
  out.front = [];
  for (let j = 0; j <= H; j++) {
    const y = F.y[1] - j / F.s, l = at(Lf, y, Math.min), r = at(Rf, y, Math.max), ok = l != null && r != null && !ex(y, F.exclude);
    out.front.push({ y: r4(y), left: ok ? r4(-l) : null, right: ok ? r4(r) : null });
  }
  out.lines = out.lines || {}; out.lines.front = { left: Lf.map(L => L.map(([y, x]) => [r4(x), r4(y)])), right: Rf.map(L => L.map(([y, x]) => [r4(x), r4(y)])) };
}
if (cfg.top) {
  const P = cfg.top, f = sim(P.a, P.b, [P.za, P.xa], [P.zb, P.xb], P.flip);
  const E = (P.edge || []).map(L => L.map(f));
  const W = Math.round((P.z[1] - P.z[0]) * P.s), H = Math.round((P.x[1] - P.x[0]) * P.s);
  out.calibration.top = { rows: [0, H], s: P.s, xRef: 0, zRef: P.z[0], centrePx: Math.round(-P.x[0] * P.s), W, H, image: P.image, flip: !!P.flip, a: P.a, b: P.b, za: P.za, zb: P.zb, xa: P.xa, xb: P.xb };
  out.top = [];
  for (let i = 0; i <= W; i++) {
    const z = P.z[0] + i / P.s; let hw = null;
    for (const L of E) for (let k = 1; k < L.length; k++) { const [u0, v0] = L[k - 1], [u1, v1] = L[k]; if (z < Math.min(u0, u1) || z > Math.max(u0, u1)) continue; const v = u1 === u0 ? Math.max(Math.abs(v0), Math.abs(v1)) : Math.abs(v0 + (v1 - v0) * (z - u0) / (u1 - u0)); hw = hw == null ? v : Math.max(hw, v); }
    out.top.push({ z: r4(z), hw: hw != null && !ex(z, P.exclude) ? r4(hw) : null });
  }
  out.lines = out.lines || {}; out.lines.top = { edge: E.map(L => L.map(p => p.map(r4))) };
}
const dst = path.resolve(base, cfg.out || 'trace.json');
fs.writeFileSync(dst, JSON.stringify(out));
// ("module": "NAME") also a small ES module beside it with the traced lines in model metres, for the model to build from
if (cfg.module) fs.writeFileSync(dst.replace(/\.json$/, '.js'), '// generated by tools/blueprint/polytrace.mjs from ' + path.relative(path.resolve(base, '../../..'), path.resolve(cfgPath)) + ' (see ' + path.basename(dst) + ' and its source note)\nexport const ' + cfg.module + ' = ' + JSON.stringify(out.lines) + ';\n');
console.log('wrote', dst, ['side', 'front', 'top'].filter(v => out[v]).map(v => v + ' ' + out[v].filter(r => (r.top ?? r.left ?? r.hw) != null).length + ' samples').join(', '));
