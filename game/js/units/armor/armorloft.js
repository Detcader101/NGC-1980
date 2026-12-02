// Smooth-surface kit for the armour models (ngc/look-armor shape pass). The milsim-blueprint rule: lofted superellipse
// sections with analytic normals and arc-length UVs (units/air/loftkit.js, as the UH-1H / Hornet / SR-71 use), turned
// (lathe) profiles for wheels, cupolas and gun tubes, and rounded boxes for plate stowage: no flat-shaded box primitives.
// Every builder returns an indexed BufferGeometry with smooth normals (creases where the profile asks for them) and uv.
//
//   loftGeo(at, zs, { n, caps })   at(z) -> { T, B, W, ym, nT, nB, lean?, crown? } (loftkit's section terms)
//   lathe(profile, segs)          profile [[r, y, crease?]...] walked bottom -> outside -> top -> inward (outward normals)
//   rbox(w, h, d, r, seg)          box with every edge rounded to r (r is clamped to the smallest half extent)
//   tube(a, b, r0, r1, segs)       a smooth cylinder between two points (rods, struts, arms, rails)
//   paintVerts(geo, fn)            per-vertex colour fn(position, normal) -> THREE.Color (camouflage, weathering)
import * as THREE from 'three';
import { stationList, stationKeys, bodySurface, gridArrays, pl, smooth01, track, TAU } from '../air/loftkit.js';
export { stationList, pl, smooth01, track, TAU };

export const ringPhis = n => Array.from({ length: n + 1 }, (_, j) => TAU * j / n);
const geoOf = (pos, nor, uv, idx) => {
  const g = new THREE.BufferGeometry();
  g.setAttribute('position', new THREE.Float32BufferAttribute(pos, 3)); g.setAttribute('normal', new THREE.Float32BufferAttribute(nor, 3));
  g.setAttribute('uv', new THREE.Float32BufferAttribute(uv, 2)); g.setIndex(idx); return g;
};

// ---- lofted body: superellipse sections along z (loftkit). Caps close the end stations with a flat fan (skipped where
// the section has already shrunk to nothing). keep(i, j) drops quads (openings).
export function loftGeo(at, zs, { n = 32, caps = true, keep = null, phis = ringPhis(n) } = {}) {
  const S = bodySurface(stationKeys(zs, at)), a = gridArrays(S, zs, phis, { uv: 'arc', keep });
  const pos = Array.from(a.position), nor = Array.from(a.normal), uv = Array.from(a.uv), idx = Array.from(a.index), np = phis.length;
  // the centre-line columns (phi 0, PI, 2 PI) exactly on x = 0: sin(2 PI) is -2.4e-16, not 0, and loftkit's |s|^(2/n)
  // turns that into x = -0.04 W at superellipse exponents ~20 (a 5 cm slit along the M113's roof). (ngc/look-armor)
  phis.forEach((p, j) => { if (Math.abs(Math.sin(p)) < 1e-9) for (let i = 0; i < zs.length; i++) { const k = (i * np + j) * 3; pos[k] = 0; nor[k] = 0; } });
  if (caps) for (const [i, sg] of [[0, -1], [zs.length - 1, 1]]) {
    const p = S.params(zs[i]);
    if (p[2] < 2e-3 || p[0] - p[1] < 2e-3) continue;
    const c = pos.length / 3; pos.push(0, p[3], zs[i]); nor.push(0, 0, sg); uv.push(0, p[3]);
    for (let j = 0; j < np; j++) { const k = (i * np + j) * 3; pos.push(a.position[k], a.position[k + 1], a.position[k + 2]); nor.push(0, 0, sg); uv.push(a.position[k], a.position[k + 1]); }
    for (let j = 0; j < np - 1; j++) sg < 0 ? idx.push(c, c + 1 + j, c + 2 + j) : idx.push(c, c + 2 + j, c + 1 + j);
  }
  const g = geoOf(pos, nor, uv, idx); g.userData.surface = S; return g;
}

// ---- lathe about +y. Smooth normals along the profile except at points flagged as creases (third element truthy).
export function lathe(prof, segs = 24, { phi0 = 0, phiLen = TAU } = {}) {
  const sn = [];
  for (let i = 0; i < prof.length - 1; i++) { const dr = prof[i + 1][0] - prof[i][0], dy = prof[i + 1][1] - prof[i][1], L = Math.hypot(dr, dy) || 1; sn.push([dy / L, -dr / L]); }
  const rows = [];
  for (let i = 0; i < prof.length; i++) {
    const [r, y, c] = prof[i], a = sn[i - 1], b = sn[i];
    if (c && a && b) { rows.push({ r, y, n: a, brk: true }); rows.push({ r, y, n: b }); }
    else { let n = a && b ? [a[0] + b[0], a[1] + b[1]] : (a || b); const L = Math.hypot(n[0], n[1]) || 1; rows.push({ r, y, n: [n[0] / L, n[1] / L] }); }
  }
  const pos = [], nor = [], uv = [], idx = [], W = segs + 1;
  let v = 0;
  rows.forEach((R, k) => {
    if (k) v += Math.hypot(R.r - rows[k - 1].r, R.y - rows[k - 1].y);
    for (let j = 0; j <= segs; j++) {
      const t = phi0 + phiLen * j / segs, s = Math.sin(t), c = Math.cos(t);
      pos.push(R.r * s, R.y, R.r * c); nor.push(R.n[0] * s, R.n[1], R.n[0] * c); uv.push(j / segs * TAU * Math.max(R.r, 0.01), v);
    }
  });
  for (let k = 0; k < rows.length - 1; k++) {
    if (rows[k].brk) continue;
    for (let j = 0; j < segs; j++) { const a = k * W + j, b = a + 1, d = a + W, c = d + 1; idx.push(a, b, d, b, c, d); }
  }
  return geoOf(pos, nor, uv, idx);
}

// ---- rounded box, centred at the origin (translate it after). seg divisions per rounded edge.
export function rbox(w, h, d, r = 0.02, seg = r < 0.02 ? 1 : 2) {
  const H = [w / 2, h / 2, d / 2]; r = Math.max(1e-4, Math.min(r, ...H.map(x => x * 0.98)));
  const m = 2 * seg + 1, g = new THREE.BoxGeometry(2, 2, 2, m, m, m), p = g.attributes.position, n = g.attributes.normal;
  const map = (c, Hx) => { const k = Math.round((c + 1) / 2 * m); return k <= seg ? -Hx + r * k / seg : Hx - r + r * (k - seg - 1) / seg; };
  const v = new THREE.Vector3(), q = new THREE.Vector3(), dd = new THREE.Vector3();
  for (let i = 0; i < p.count; i++) {
    v.set(map(p.getX(i), H[0]), map(p.getY(i), H[1]), map(p.getZ(i), H[2]));
    q.set(Math.max(-H[0] + r, Math.min(H[0] - r, v.x)), Math.max(-H[1] + r, Math.min(H[1] - r, v.y)), Math.max(-H[2] + r, Math.min(H[2] - r, v.z)));
    dd.subVectors(v, q); const L = dd.length();
    if (L > 1e-7) { dd.multiplyScalar(1 / L); v.copy(q).addScaledVector(dd, r); n.setXYZ(i, dd.x, dd.y, dd.z); }
    p.setXYZ(i, v.x, v.y, v.z);
  }
  return g;
}

// ---- a smooth cylinder from a to b (radius r0 at a, r1 at b), open ends capped
const _ya = new THREE.Vector3(0, 1, 0);
export function tube(a, b, r0 = 0.02, r1 = r0, segs = 10, caps = true) {
  const A = a.isVector3 ? a : new THREE.Vector3(...a), B = b.isVector3 ? b : new THREE.Vector3(...b), d = new THREE.Vector3().subVectors(B, A), L = d.length();
  const g = new THREE.CylinderGeometry(r1, r0, L, segs, 1, !caps);
  g.applyMatrix4(new THREE.Matrix4().compose(new THREE.Vector3().addVectors(A, B).multiplyScalar(0.5), new THREE.Quaternion().setFromUnitVectors(_ya, d.normalize()), new THREE.Vector3(1, 1, 1)));
  return g;
}

// ---- per-vertex paint (indexed geometry keeps its smooth normals; colours blend over one grid cell)
const _p = new THREE.Vector3(), _n = new THREE.Vector3();
export function paintVerts(geo, fn) {
  const p = geo.attributes.position, n = geo.attributes.normal, col = new Float32Array(p.count * 3);
  for (let i = 0; i < p.count; i++) {
    _p.fromBufferAttribute(p, i); _n.fromBufferAttribute(n, i);
    const k = fn(_p, _n); col[i * 3] = k.r; col[i * 3 + 1] = k.g; col[i * 3 + 2] = k.b;
  }
  geo.setAttribute('color', new THREE.BufferAttribute(col, 3));
  return geo;
}

// merge indexed geometries that share the same attribute set (position, normal, uv, color?) into one indexed geometry
export function mergeIndexed(geos) {
  const keys = ['position', 'normal', 'uv', 'color'].filter(k => geos.every(g => g.attributes[k]));
  const out = {}, idx = []; let base = 0;
  for (const k of keys) out[k] = [];
  for (let g of geos) {
    if (!g.index) { const n = g.attributes.position.count; g = g.clone(); g.setIndex(Array.from({ length: n }, (_, i) => i)); }
    for (const k of keys) { const A = g.attributes[k].array, O = out[k]; for (let i = 0; i < A.length; i++) O.push(A[i]); }
    for (const i of g.index.array) idx.push(i + base);
    base += g.attributes.position.count;
  }
  const g = new THREE.BufferGeometry();
  for (const k of keys) g.setAttribute(k, new THREE.Float32BufferAttribute(out[k], k === 'uv' ? 2 : 3));
  g.setIndex(idx); return g;
}
