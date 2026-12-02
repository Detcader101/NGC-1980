// Lockheed KC-130R Hercules (USMC, 1980): exterior model with every moving part - four 54H60 props (spin, blade angle,
// feathering, blur discs), Fowler flaps, ailerons, elevators, rudder, tandem main gear that retracts straight up into the
// sponsons, nose gear, the cargo ramp and upper cargo door, the two paratroop doors, lights - plus markings and wear.
// Low-poly, flat-shaded, real-world metres, built like hueymodel.js / jetmodel.js (lofts, plates, merged statics).
//
// Shape (blueprints first, docs/ngc1980/reference/c130h): traced from the USAF technical-order three-view of the C-130
// (Commons "Lockheed C-130A Hercules (late) 3-view line drawing.png", public domain; the C-130H airframe is the same:
// length 97 ft 9 in, span 132 ft 8 in, height 38 ft 4 in, tailplane 52 ft 8 in, wheelbase 29 ft 4 in, track 14 ft 3 in),
// stretched 2.9 % vertically to undo the scan's squash (tools/blueprint/c130h/correct.mjs). The fuselage stations are
// sampled from c130trace.js (tools/blueprint/c130h/merge.mjs); wing, nacelles, tail, gear and doors are placed from the
// same figure's views (cited where they are built). The H's 54H60 props (13 ft 6 in, four blades) replace the A's.
//
// Markings (decision, see MODLOG): a Marine KC-130R of VMGR-352 (tail code QB) - the Marines' tanker/transport, a
// C-130H airframe - fits the carrier task force: the Marines' own Hercules flies the stick out from the beach. 1980 paint:
// gloss light gull grey with a white top and fin down to a dark red pinstripe at the windows' sill (paintY; no anti-glare
// panel), MARINES on the fuselage, star-and-bar, "QB" on the fin, BuNo 160021 (a KC-130R-range number used for flavour,
// not checked against a real airframe's history), the refuelling pods and pylon tanks of a KC-130. Wear: vertex-colour
// grime (exhaust soot over the wings, a dirty belly, oil streaks, faded and touched-up panels), so no textures.
//
// Local frame: +x right, +y up, nose along -z, origin at the CG (the wing root's quarter chord on the centreline); the
// ground under the gear (struts at static compression) is at y = -2.64. Same frame as c130fm.js.
// API: buildC130Mesh() -> { group, shell, animate(S, dt, time, inside), parts }, S = { eng: [{N, beta}] x4, flap, gear,
//   ramp, door: [l, r], ele, ail, rud, steer, wow: [5], lights, beacon, jumpLight: 'off'|'red'|'green', hp (0..1) }
import * as THREE from 'three';
import { wrapFactory, glass, decal as rkDecal, DETAIL } from '../../renderkit/gamemats.js';   // RENDERKIT surface
import { sampler, pl } from './loftkit.js';
import { createLOD, detail } from '../../renderkit/lod.js';
import { crewGeometry, crewMaterial } from '../../interiors/crewfig.js';
import { C130_TRACE } from './c130trace.js';

const D2R = Math.PI / 180;
export const C130M = {
  GROUND: -2.64, SPAN: 40.44, LENGTH: 29.79,
  // T.O. three-view: nacelles 5.08 / 10.18 m out (top view), hubs 3.81 m above the ground (front view), prop plane
  // 9.23 m behind the nose (top view; the figure's "29 ft 11 in")
  ENG_X: [-10.18, -5.08, 5.08, 10.18], ENG_Y: 1.17, PROP_Z: -3.55, PROP_R: 2.057,
  NOSE_Z: -12.78, TAIL_Z: 16.9,                                          // nose tip 11.55 m ahead of the wing root's LE (top view)
  EYE_L: [-0.42, 1.0, -9.78], EYE_R: [0.42, 1.0, -9.78],                 // pilot / copilot design eye over the seat centre lines (T.O. 1C-130B-1 panel trace)
  DECK_SHIFT: [0, 0, 0],                                                 // the flight station (c130cockpit.js) is built in this frame now
  CARGO_FWD_Z: -6.62,                                                    // forward cargo compartment bulkhead: the hold is 41 ft (12.5 m) to the ramp hinge
  DOOR: [[-2.14, -0.55, 4.87], [2.14, -0.55, 4.87]],                     // paratroop door centres (left, right); side view 4.39..5.35
  DOOR_Z: [4.39, 5.35], FLOOR_Y: -1.45, RAMP_HINGE: [0, -1.45, 5.9], CARGO_DOOR_HINGE: [0, 1.67, 11.85],
  MAIN_WHEEL_R: 0.71, NOSE_WHEEL_R: 0.5,
  // side view: nose wheel 3.73 m behind the nose, the mains 29 ft 4 in behind it and 5 ft apart; track 14 ft 3 in (front)
  GEAR: { nose: [0, -2.75, -9.05], main: [[-2.17, -2.72, -0.16], [2.17, -2.72, -0.16], [-2.17, -2.72, 1.38], [2.17, -2.72, 1.38]] },
};

// RENDERKIT surface: semi-gloss paint by default (the same Phong with ?rk=0); skins (MV) also get dust / paint wear
const M = wrapFactory((c, o = {}) => new THREE.MeshPhongMaterial({ color: c, flatShading: true, shininess: 18, ...o }), 'paint', DETAIL.air);
const MV = (c, o = {}) => M(c, { vertexColors: true, rk: { detail: true }, ...o });   // painted skins carry the wear in vertex colours
const B = (c, o = {}) => new THREE.MeshBasicMaterial({ color: c, ...o });
const V = (x = 0, y = 0, z = 0) => new THREE.Vector3(x, y, z);
const AV = a => (a.isVector3 ? a : V(...a));
const clamp = (v, a, b) => Math.min(b, Math.max(a, v)), smooth = THREE.MathUtils.smoothstep;

// ------------------------------------------------------------------------------------------- geometry helpers
function geom(pos, groups) {
  const g = new THREE.BufferGeometry(); g.setAttribute('position', new THREE.Float32BufferAttribute(pos, 3));
  if (groups) for (const [s, n, m] of groups) g.addGroup(s, n, m);
  g.computeVertexNormals(); return g;
}
function soup(pos) {
  let vol = 0;
  for (let i = 0; i < pos.length; i += 9) {
    const [ax, ay, az, bx, by, bz, cx, cy, cz] = pos.slice(i, i + 9);
    vol += ax * (by * cz - bz * cy) - ay * (bx * cz - bz * cx) + az * (bx * cy - by * cx);
  }
  if (vol < 0) for (let i = 0; i < pos.length; i += 9) for (let k = 0; k < 3; k++) { const t = pos[i + 3 + k]; pos[i + 3 + k] = pos[i + 6 + k]; pos[i + 6 + k] = t; }
  return geom(pos);
}
// thin plate from a 2D outline [[a, b, thick, below = 0.5]...]; map(a, b, w) -> [x, y, z]
function slab(poly, map) {
  const n = poly.length, area = poly.reduce((s, p, i) => { const q = poly[(i + 1) % n]; return s + p[0] * q[1] - q[0] * p[1]; }, 0);
  const tris = THREE.ShapeUtils.triangulateShape(poly.map(p => new THREE.Vector2(p[0], p[1])), []);
  const top = poly.map(p => map(p[0], p[1], p[2] * (1 - (p[3] ?? 0.5)))), bot = poly.map(p => map(p[0], p[1], -p[2] * (p[3] ?? 0.5)));
  const pos = [], tri = (a, b, c) => pos.push(...a, ...b, ...c);
  for (let [i, j, k] of tris) {
    const [a, b, c] = [poly[i], poly[j], poly[k]];
    if (((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])) * area < 0) [j, k] = [k, j];
    tri(top[i], top[j], top[k]); tri(bot[i], bot[k], bot[j]);
  }
  for (let i = 0; i < n; i++) { const j = (i + 1) % n; tri(top[i], bot[i], bot[j]); tri(top[i], bot[j], top[j]); }
  return soup(pos);
}
// skin through rings (open polylines of equal length); matFn(r, k) -> material index, -1 = hole; optional end fans
function loft(rings, matFn = () => 0, capA = -1, capB = -1) {
  const buckets = [], put = (m, ...pts) => (buckets[m] ||= []).push(...pts.flat());
  for (let r = 0; r < rings.length - 1; r++) for (let k = 0; k < rings[r].length - 1; k++) {
    const m = matFn(r, k); if (m < 0) continue;
    const a = rings[r][k], b = rings[r][k + 1], c = rings[r + 1][k + 1], d = rings[r + 1][k];
    put(m, a, c, b); put(m, a, d, c);
  }
  const fan = (R, m, front) => {
    const c = R.reduce((s, p) => [s[0] + p[0] / R.length, s[1] + p[1] / R.length, s[2] + p[2] / R.length], [0, 0, 0]);
    for (let k = 0; k < R.length - 1; k++) front ? put(m, R[k], R[k + 1], c) : put(m, R[k], c, R[k + 1]);
  };
  if (capA >= 0) fan(rings[0], capA, true);
  if (capB >= 0) fan(rings[rings.length - 1], capB, false);
  const pos = [], groups = [];
  buckets.forEach((b, m) => { if (b) { groups.push([pos.length / 3, b.length / 3, m]); pos.push(...b); } });
  return geom(pos, groups);
}
function merge(geos) {
  const pos = [], nor = [];
  for (let g of geos) { g = g.index ? g.toNonIndexed() : g; if (!g.attributes.normal) g.computeVertexNormals(); pos.push(...g.attributes.position.array); nor.push(...g.attributes.normal.array); }
  const g = new THREE.BufferGeometry(); g.setAttribute('position', new THREE.Float32BufferAttribute(pos, 3)); g.setAttribute('normal', new THREE.Float32BufferAttribute(nor, 3)); return g;
}
// The aircrew headset (a David Clark-type H-series: two ear cups, the headband over the cap, the boom mike at the
// left cup) fitted to a crewfig seated figure: the head is found from the figure's own vertices (the top 0.15-0.09 m:
// the widest span is the skull at the ears), so it follows any face / seed. Facing +z like the figure.
export function headsetGeometry(crewGeo) {
  const p = crewGeo.attributes.position; let top = -9;
  for (let i = 0; i < p.count; i++) top = Math.max(top, p.getY(i));
  let hx = 0; for (let i = 0; i < p.count; i++) { const y = p.getY(i); if (y > top - 0.15 && y < top - 0.09) hx = Math.max(hx, Math.abs(p.getX(i))); }
  let zs = 0, n = 0; for (let i = 0; i < p.count; i++) { const y = p.getY(i); if (y > top - 0.15 && y < top - 0.09 && Math.abs(p.getX(i)) > hx - 0.012) { zs += p.getZ(i); n++; } }
  let mz = -9; for (let i = 0; i < p.count; i++) { const y = p.getY(i); if (y > top - 0.22 && y < top - 0.18 && Math.abs(p.getX(i)) < 0.03) mz = Math.max(mz, p.getZ(i)); }   // the lips
  const ey = top - 0.13, ez = n ? zs / n : 0, ex = hx + 0.014, parts = [];
  for (const s of [-1, 1]) {
    parts.push(new THREE.CylinderGeometry(0.043, 0.047, 0.032, 12).rotateZ(Math.PI / 2).translate(s * ex, ey, ez));             // the ear cup
    parts.push(new THREE.BoxGeometry(0.012, 0.05, 0.016).translate(s * (ex + 0.004), ey + 0.06, ez));                          // its yoke up to the band
  }
  parts.push(new THREE.TorusGeometry(1, 0.009, 5, 18, Math.PI).scale(ex, top + 0.012 - (ey + 0.08), 1).translate(0, ey + 0.08, ez));   // the headband over the crown of the cap
  { const a = new THREE.Vector3(ex - 0.006, ey - 0.012, ez + 0.02), b = new THREE.Vector3(0.028, top - 0.2, mz + 0.018), d = b.clone().sub(a);   // the boom mike, round to the mouth
    parts.push(new THREE.CylinderGeometry(0.004, 0.004, d.length(), 5).applyQuaternion(new THREE.Quaternion().setFromUnitVectors(new THREE.Vector3(0, 1, 0), d.clone().normalize())).translate(...a.clone().add(b).multiplyScalar(0.5).toArray()));
    parts.push(new THREE.SphereGeometry(0.012, 8, 6).scale(1.2, 1, 1).translate(b.x, b.y, b.z)); }
  return merge(parts);
}
const cylZ = (r0, r1, len, seg = 10, open = false) => new THREE.CylinderGeometry(r1, r0, len, seg, 1, open).rotateX(Math.PI / 2);   // r0 at -z
const cylX = (r, len, seg = 10) => new THREE.CylinderGeometry(r, r, len, seg).rotateZ(Math.PI / 2);
const boxG = (w, h, d, x = 0, y = 0, z = 0) => new THREE.BoxGeometry(w, h, d).translate(x, y, z);
const mesh = (geo, mat, parent, name) => {
  if ((Array.isArray(mat) ? mat.some(m => m.vertexColors) : mat.vertexColors) && !geo.attributes.color) applyWear(geo, "gear");   // painted parts outside the buckets
  const m = new THREE.Mesh(geo, mat); if (name) m.name = name; parent && parent.add(m); return m;
};
const group = (parent, name, x = 0, y = 0, z = 0) => { const o = new THREE.Group(); o.name = name; o.position.set(x, y, z); parent.add(o); return o; };
const _m4 = new THREE.Matrix4(), _q0 = new THREE.Quaternion(), ONE = V(1, 1, 1), ZAX = V(0, 0, 1);
function rodG(a, b, w, seg = 0) {
  a = AV(a); b = AV(b); const d = V().subVectors(b, a), L = d.length();
  const g = seg ? new THREE.CylinderGeometry(w / 2, w / 2, L, seg).rotateX(Math.PI / 2) : new THREE.BoxGeometry(w, w, L);
  return g.applyMatrix4(_m4.compose(V().addVectors(a, b).multiplyScalar(0.5), _q0.setFromUnitVectors(ZAX, d.normalize()), ONE));
}
const tubeG = (pts, r, seg = 16, rad = 6) => new THREE.TubeGeometry(new THREE.CatmullRomCurve3(pts.map(AV)), seg, r, rad);

// ------------------------------------------------------------------------------------------- wear
// Vertex colours from the position in the airframe frame (offset = where the part sits when it moves): faded and
// touched-up panels (value noise on a 1.6 m grid), exhaust soot over the wing behind each nacelle, a grimy belly with
// streaks running aft, oil streaks under the nacelles, dirt on the ramp and gear.
const hash = (i, j, k) => { let h = (i * 374761393 + j * 668265263 + k * 2147483647) | 0; h = (h ^ (h >>> 13)) * 1274126177; return ((h ^ (h >>> 16)) >>> 0) / 4294967295; };
function vnoise(x, y, z) {
  const i = Math.floor(x), j = Math.floor(y), k = Math.floor(z), fx = x - i, fy = y - j, fz = z - k, s = t => t * t * (3 - 2 * t);
  const u = s(fx), v = s(fy), w = s(fz), L = (a, b, t) => a + (b - a) * t;
  return L(L(L(hash(i, j, k), hash(i + 1, j, k), u), L(hash(i, j + 1, k), hash(i + 1, j + 1, k), u), v),
    L(L(hash(i, j, k + 1), hash(i + 1, j, k + 1), u), L(hash(i, j + 1, k + 1), hash(i + 1, j + 1, k + 1), u), v), w);
}
export function wearAt(x, y, z, kind = 'skin', out = [1, 1, 1]) {
  let r = 1, g = 1, b = 1;
  const n = vnoise(x / 1.6, y / 1.6, z / 1.6), n2 = vnoise(x / 0.45 + 7, y / 0.45, z / 3.5);
  const fade = 0.94 + 0.09 * n; r *= fade; g *= fade; b *= fade * 1.01;
  if (n > 0.82) { r *= 0.93; g *= 0.95; b *= 0.98; }   // a touched-up panel in a slightly different grey
  if (kind === 'wing' || kind === 'nacelle') {         // T56 exhaust over the wing top and the flaps
    for (const ex of C130M.ENG_X) {
      const dx = Math.abs(x - ex), behind = z - 1.0;
      if (dx < 1.3 && behind > 0 && y > 1.5) { const k = (1 - dx / 1.3) * Math.min(1, behind / 1.5) * Math.exp(-behind / 7) * 0.62; r *= 1 - k; g *= 1 - k * 1.02; b *= 1 - k * 1.05; }
    }
  }
  if (kind === 'nacelle' && y < 1.0) { const k = 0.22 * smooth(n2, 0.4, 0.9); r *= 1 - k * 0.8; g *= 1 - k; b *= 1 - k * 1.2; }   // oil streaks
  if (kind === 'skin' || kind === 'ramp') {
    const belly = smooth(-y, 0.6, 1.8), streak = 0.75 + 0.25 * Math.sin(x * 5.3 + n2 * 3);
    const k = belly * (0.18 + 0.12 * streak) + (kind === 'ramp' ? 0.12 : 0) + (z > 7 && y < 0 ? 0.06 : 0);
    r *= 1 - k * 0.9; g *= 1 - k * 0.95; b *= 1 - k * 1.1;
    if (y > 1.5 && Math.abs(x) < 1.6) { const s = smooth(z, -9, 2) * 0.08 * n2; r *= 1 - s; g *= 1 - s; b *= 1 - s; }   // walkway scuffs
  }
  if (kind === 'gear') { const k = 0.25 * n; r *= 1 - k; g *= 1 - k; b *= 1 - k * 1.1; }
  out[0] = r; out[1] = g; out[2] = b; return out;
}
function applyWear(geo, kind, off) {
  const p = geo.attributes.position, c = new Float32Array(p.count * 3), w = [1, 1, 1];
  for (let i = 0; i < p.count; i++) {
    wearAt(p.getX(i) + (off ? off[0] : 0), p.getY(i) + (off ? off[1] : 0), p.getZ(i) + (off ? off[2] : 0), kind, w);
    c[i * 3] = w[0]; c[i * 3 + 1] = w[1]; c[i * 3 + 2] = w[2];
  }
  geo.setAttribute('color', new THREE.BufferAttribute(c, 3)); return geo;
}
// static parts collect here per material and become one mesh each; vertex-coloured materials get the wear
function bucket() {
  const m = new Map();
  return { add(geo, mat, kind) { (m.get(mat) || m.set(mat, []).get(mat)).push([geo, kind]); return geo; },
    flush(parent, name, off) {
      const out = [];
      for (const [mat, list] of m) {
        let geo;
        if (mat.vertexColors) { geo = merge(list.map(([g0]) => g0)); const kinds = list.map(([, k]) => k || 'skin'); let o = 0; const cols = []; const w = [1, 1, 1];
          for (let i = 0; i < list.length; i++) { const g0 = list[i][0].index ? list[i][0].toNonIndexed() : list[i][0], P = g0.attributes.position; for (let v = 0; v < P.count; v++) { wearAt(P.getX(v) + (off ? off[0] : 0), P.getY(v) + (off ? off[1] : 0), P.getZ(v) + (off ? off[2] : 0), kinds[i], w); cols.push(...w); } o += P.count; }
          geo.setAttribute('color', new THREE.Float32BufferAttribute(cols, 3)); }
        else geo = merge(list.map(([g0]) => g0));
        out.push(mesh(geo, mat, parent, name));
      }
      m.clear(); return out;
    } };
}

// ------------------------------------------------------------------------------------------- fuselage sections
// rounded rectangle half profile, 14 points top centre -> keel (see hueymodel.js): roof, upper corner arc (rt), three
// side points at the levels LV (para door top, mid, floor), lower corner arc (rb), belly. Quads per half (qh):
// 0 roof, 1-4 upper arc, 5-8 side (5 above LV0, 8 below LV2), 9-11 lower arc, 12 belly.
const LV = [0.35, -0.5, -1.4];
function rr(z, top, bot, w, rt, rb, yc = 0) {
  rb = Math.min(rb, w, (top - bot) / 2); rt = Math.min(rt, w, top - bot - rb);
  const p = [[0, top], [w - rt, top]], yT = top - rt, yB = bot + rb;
  for (const a of [0.3927, 0.7854, 1.1781]) p.push([w - rt + rt * Math.sin(a), yT + rt * Math.cos(a)]);
  p.push([w, yT]);
  for (const y of LV) p.push([w, clamp(y + yc, yB, yT)]);
  p.push([w, yB]);
  for (const a of [1.0472, 0.5236]) p.push([w - rb + rb * Math.sin(a), yB - rb * Math.cos(a)]);
  p.push([w - rb, bot], [0, bot]);
  return p.map(([x, y]) => [x, y, z]);
}
const full = h => [...h, ...h.slice(0, -1).reverse().map(([x, y, z]) => [-x, y, z])];   // 27 points
const QH = k => (k < 13 ? k : 25 - k);
// [z, top, bottom, half width, top corner r, bottom corner r]: radome, flight deck, cargo hold, upswept tail, sampled
// from the traced T.O. three-view (c130trace.js). Hand-set where the drawing is hidden or the tracer can't see:
// the radome's tip (one column), the belly over the nose wheel well (its doors' lines), the fuselage under the wing
// and the sponsons (top view: the hold is 2.22 m half wide there as ahead of them), the roof under the wing fairing and
// the fin (side view: it runs level, 1.97 m, to the tail), and the tail cone under the tailplane (top view).
// The stations -11.98 .. -9.33 are the flight deck's glazing frame lines; 4.39 / 5.35 the para doors; 5.9 the ramp
// hinge, 9.02 the ramp's end, 11.85 the upper cargo door's hinge.
const TR = C130_TRACE, sTop = sampler(TR.side, 'top', { median: 0.12 }), sBot = sampler(TR.side, 'bottom', { median: 0.15 }), sHW = sampler(TR.top, 'hw', { median: 0.12 });
const ROOF = 1.97, wellBot = pl([[-9.6, -1.93], [-8.4, -2.07]]);
const tailHW = pl([[11.6, 2.04], [13.0, 1.86], [14.5, 1.62], [15.6, 1.42], [16.06, 1.3], [16.35, 0.55], [16.9, 0.1]]);
const FZS = [-12.78, -12.72, -12.62, -12.5, -12.38, -12.2, -11.98, -11.7, -11.53, -11.3, -11.08, -10.83, -10.58, -10.28, -9.98, -9.65, -9.33, -8.63, -7.83, -6.62, -6.5, -5.0, -3.5, -2.0, 0, 2.0, 3.4,
  4.39, 5.35, 5.9, 6.6, 7.3, 8.1, 9.02, 9.7, 10.4, 11.1, 11.85, 12.6, 13.4, 14.2, 15.0, 15.6, 16.1, 16.5, 16.9];
const FUS = FZS.map(z => {
  if (z <= -12.78) return [z, -0.47, -0.68, 0.12, 0.08, 0.08];   // the radome's tip
  const top = z < -8.63 ? sTop(z) : ROOF, bot = z > -9.6 && z < -8.4 ? wellBot(z) : sBot(z), h = top - bot;
  const w = z >= 11.6 ? tailHW(z) : z > -7.0 && z <= 3.4 ? 2.22 : z > 3.4 && z < 4.39 ? 2.22 + (z - 3.4) / 0.99 * 0.05 : sHW(z);
  if (z < -8.63) return [z, top, bot, w, Math.min(1.45, w * 0.92, h * 0.62), Math.min(0.85, w * 0.75, h * 0.42)];   // radome, flight deck
  if (z <= 5.35) return [z, top, bot, w, 1.45, 0.6];                                                                // cargo hold
  return [z, top, bot, w, Math.min(1.45, w * 0.75, h * 0.6), Math.min(0.6, w * 0.5, h * 0.3)];                       // upswept tail
});
const FZ = FUS.map(f => f[0]), FI = z => FZ.indexOf(z);
// skin material by panel: 0 grey, 1 glass, 2 anti-glare black, 3 white top, 4 radome, -1 hole (ramp, cargo door, para
// doors), -2 the glazing patch, -3 the paint patch (outside only: the lining runs through it)
function skinMat(z0, z1, qh) {
  if (z0 >= GZ[0] - 1e-6 && z1 <= GZ[1] + 1e-6) return -2;                       // the glazed flight deck: the glazing patch (below)
  if (z0 >= PAINT_Z[0] - 1e-6 && z1 <= PAINT_Z[1] + 1e-6) return -3;             // where the white top's line eases down off the sill: the paint patch
  if (z1 <= -11.98) return 4;                                                   // radome
  // (radome to windscreen: grey, as the rest of the nose under the line; no black anti-glare panel on a 1980s USMC KC-130)
  if (z0 >= -11.53 && z1 <= -10.58 && qh <= 4) return 1;                         // windscreen (two centre panes either side of the post, corners)
  if (z0 >= -10.58 && z1 <= -9.33 && qh >= 4 && qh <= 5) return 1;               // side windows
  if (z0 >= -10.58 && z1 <= -9.98 && qh === 2) return 1;                         // eyebrow windows over the pilots
  if (z0 >= -11.53 && z1 <= -11.08 && qh === 7) return 1;                        // lower (chin) windows by the rudder pedals
  if (z0 >= 4.39 && z1 <= 5.35 && (qh === 6 || qh === 7)) return -1;             // paratroop doors
  if (z0 >= 5.9 && z1 <= 11.85 && qh >= 9) return -1;                            // ramp + upper cargo door
  if (qh <= 4 && z0 >= PAINT_Z[1] - 1e-6) return 3;                              // white top: down to the top of the flat side wall (ring point 5), up the tail cone with it
  return 0;
}

// ------------------------------------------------------------------------------------------- flight deck glazing
// The glazed nose between the stations GZ is built on a fine grid over the loft's own surface (the same rings, so it
// meets the coarse skin exactly): cells inside a pane are glass (recessed), cells round them are the window frames,
// the rest is skin / lining. Panes are traced from the USAF T.O. three-view (side view: the upper row of four small
// windows over the pilots, the divider bar, the lower row of two side windows behind the corner pane, two lower side
// windows and the forward chin window; front view: the two centre windscreen panes either side of the centre post and
// the corner panes, the chin windows), checked against the 1984 head-on photograph (DF-ST-84-09439), the 2015 ROCAF
// C-130H side photograph and the cockpit photographs (MC-130H 2014, LC-130 1996). Side-projection panes give z and the
// heights y; front-projection panes give x and y; both become polygons in (z, u) on the surface (u: the ring index,
// 0 top centre .. 13 bottom centre on the right; the left side is the mirror, 26 - u).
const GZ = [-11.53, -9.33];
const insetRing = (f, d) => d ? [f[0], f[1] - d, f[2] + d, f[3] - d, Math.max(0.05, f[4] - d), Math.max(0.05, f[5] - d)] : f;
const surfOf = d => {
  const R = FUS.map(f => full(rr(...insetRing(f, d))));
  return (z, u, out = [0, 0, 0]) => {
    let i = 0; while (i < FZ.length - 2 && FZ[i + 1] < z) i++;
    const t = clamp((z - FZ[i]) / (FZ[i + 1] - FZ[i]), 0, 1), k = Math.min(Math.max(0, Math.floor(u)), 25), q = u - k;
    for (let c = 0; c < 3; c++) { const a = R[i][k][c] + (R[i][k + 1][c] - R[i][k][c]) * q, b = R[i + 1][k][c] + (R[i + 1][k + 1][c] - R[i + 1][k][c]) * q; out[c] = a + (b - a) * t; }
    return out;
  };
};
const S0 = surfOf(0), _sp = [0, 0, 0];
const bis = (f, a, b, target, inc) => { for (let i = 0; i < 40; i++) { const m = (a + b) / 2; if ((f(m) < target) === inc) a = m; else b = m; } return (a + b) / 2; };
const uAtY = (z, y) => bis(u => S0(z, u, _sp)[1], 0, 13, y, false);            // y falls with u on the right half
const uAtX = (z, x) => bis(u => S0(z, u, _sp)[0], 0, 5, x, true);
const zAtY = (u, y) => bis(z => S0(z, u, _sp)[1], GZ[0], -10.0, y, true);       // the windscreen rises aft
// Panes as regions on the surface in the coordinates they were measured in: (|x|, y) for the windscreen (front view),
// (z, y) for the side, upper, lower and chin windows (side view). e widens a pane by e on every side: the frames are
// the band of FRAME_W round the panes (so panes closer than 2 FRAME_W share one bar, as the real lattice).
const lerpC = (a, b, t) => a + (b - a) * clamp(t, 0, 1);
const cornerTop = z => lerpC(1.27, 1.18, (z + 10.75) / 0.2), cornerBot = z => lerpC(0.82, 0.70, (z + 11.0) / 0.4);
const box4 = (name, z0, z1, y0, y1, xMin) => ({ name, z: [z0, z1], y: [y0, y1], test: (x, y, z, e) => x > xMin && z >= z0 - e && z <= z1 + e && y >= y0 - e && y <= y1 + e });
export const C130_GLAZING = [
  // windscreen centre panes either side of the 0.10 m centre post (front view x 0.05 .. 0.31, the 1984 head-on photograph
  // ~0.40: 0.36 taken; y 0.88 .. 1.29)
  { name: 'windscreen centre', x: [0.05, 0.36], y: [0.88, 1.29], test: (x, y, z, e) => z < -10.55 && x >= 0.05 - e && x <= 0.36 + e && y >= 0.88 - e && y <= 1.29 + e },
  // corner panes: from the next post (x 0.41) round onto the side; the top falls from the windscreen's top to the
  // divider bar, the aft edge is the first side post (side view z -10.40), the bottom follows the lower row's sill
  { name: 'windscreen corner', x: [0.41, 9], y: [0.70, 1.27], test: (x, y, z, e) => x >= 0.41 - e && z <= -10.40 + e && y >= cornerBot(z) - e && y <= cornerTop(z) + e },
  // the side windows' lower row (side view: y 0.69 .. 1.18; posts at z -10.37, -9.89, aft edge -9.53)
  box4('side window', -10.33, -9.93, 0.69, 1.18, 0.6), box4('side window', -9.86, -9.55, 0.69, 1.18, 0.6),
  // the upper row over the pilots: four small windows above the divider bar
  box4('upper window', -10.44, -10.215, 1.235, 1.45, 0.4), box4('upper window', -10.175, -9.955, 1.235, 1.45, 0.4),
  box4('upper window', -9.915, -9.735, 1.235, 1.45, 0.4), box4('upper window', -9.695, -9.55, 1.235, 1.45, 0.4),
  // two lower side windows under the side windows, by the side shelves
  box4('lower side window', -10.75, -10.44, -0.25, 0.23, 0.6), box4('lower side window', -10.37, -10.04, -0.25, 0.23, 0.6),
  // chin windows by the rudder pedals
  box4('chin window', -11.48, -11.12, -0.05, 0.32, 0.3), box4('chin window', -11.0, -10.78, 0.40, 0.62, 0.3),
];
const FRAME_W = 0.055;
const cellClass = (P) => { const x = Math.abs(P[0]), y = P[1], z = P[2]; if (C130_GLAZING.some(p => p.test(x, y, z, 0))) return 2; return C130_GLAZING.some(p => p.test(x, y, z, FRAME_W)) ? 1 : 0; };

// ------------------------------------------------------------------------------------------- paint: the white top
// Dated public-domain photographs of USMC KC-130s (KC-130F QH 8895 at NAS Pensacola 1986 in colour, KC-130R QB 020 of
// VMGR-352 refuelling F/A-18As 1986, KC-130R BH 0625 of VMGR-252 1978; docs/ngc1980/reference/c130h): the white top ends at
// a thin dark red pinstripe level with the side windows' sill (the lower edge of their frames). Behind the windows the
// line eases down ~0.1 m to the top of the flat side wall (ring point 5, 0.52 m: level with the top of the star-and-bar's
// bars aft of the wing) and runs level aft; behind the insignia it sweeps up the tail cone with that ring line to the
// tailplane's root. Forward of the side windows the white stops at the windscreen's frames: the nose round and under the
// windscreen, down to the radome, is grey (both photographs), and so are the lower side and chin windows' frames. The fin is
// white, the tailplane grey.
const PAINT_Z = [-9.33, -7.83];                     // the paint patch: the coarse skin behind the glazing, where the line eases down
const SILL_Y = 0.69 - FRAME_W, SILL_Z = -9.55 + FRAME_W;   // the side windows' frames' lower edge, their aft edge
const ring5Y = z => S0(z, 5, [0, 0, 0])[1];        // the top of the flat side wall
const paintY = z => z < -10.40 ? cornerBot(z) - FRAME_W : z <= SILL_Z ? SILL_Y
  : z < PAINT_Z[1] ? SILL_Y + (ring5Y(PAINT_Z[1]) - SILL_Y) * (1 - Math.cos(Math.PI * (z - SILL_Z) / (PAINT_Z[1] - SILL_Z))) / 2 : ring5Y(z);
// white above the line (P on the right or left side); ahead of z -10.55 and inside the corner posts the line is the
// windscreen centre panes' lower frame edge
const isWhite = P => P[1] > (P[2] < -10.55 && Math.abs(P[0]) < 0.36 + FRAME_W ? 0.88 - FRAME_W : paintY(P[2]));
const exteriorMat = (c, z, u) => c === 2 ? 1 : isWhite(S0(z, u, [0, 0, 0])) ? 3 : 0;

// the grid: z lines at every station, pane edge (+-FRAME_W) and ~3 cm (step); per strip, u lines at every ring point, at
// every pane edge (x or y, +-FRAME_W, through uAtX / uAtY at the strip's middle) and ~0.075. The paint patch (o.panes
// false) has the stations and the step only.
const glazeZ = (o = {}) => {
  const Zr = o.zone || GZ, inZ = v => v > Zr[0] && v < Zr[1];
  const zs = new Set([Zr[0], Zr[1], ...FZ.filter(z => z >= Zr[0] && z <= Zr[1])]);
  if (o.panes !== false) {
    for (const p of C130_GLAZING) if (p.z) for (const z of p.z) for (const e of [-FRAME_W, 0, FRAME_W]) { const v = z + e; if (inZ(v)) zs.add(v); }
    for (const z of [-10.40, -10.75, -10.55]) for (const e of [-FRAME_W, 0, FRAME_W]) if (inZ(z + e)) zs.add(z + e);
    // the centre panes' top and bottom lie across the windscreen's top, where height hardly changes round the section:
    // they are z lines there (the station where the windscreen reaches that height)
    for (const y of C130_GLAZING[0].y) for (const e of [-FRAME_W, 0, FRAME_W]) for (const u of [0.4, 1.2]) { const v = zAtY(u, y + e); if (inZ(v)) zs.add(v); }
  }
  const step = o.step || 0.03, a = [...zs].sort((p, q) => p - q), out = [a[0]];
  for (let i = 1; i < a.length; i++) { const n = Math.ceil((a[i] - a[i - 1]) / step - 1e-6); for (let k = 1; k <= n; k++) out.push(a[i - 1] + (a[i] - a[i - 1]) * k / n); }
  return out.filter((v, i, o) => i === 0 || v - o[i - 1] > 2e-4);
};
// u lines as curves: { k: 'u', v } a constant ring index, { k: 'y', v } / { k: 'x', v } the surface's height / half
// width (right side; m: mirrored to the left), { k: 'mix', a, b, t } between two curves. A strip's corners on its two z
// lines are the curves evaluated there, so the pane edges run straight along their y / x (no steps). o.paint adds the
// white top's line (paintY), o.panes false leaves out the panes' lines.
const glazeLines = (z, o = {}) => {
  const top = S0(z, 0, [0, 0, 0])[1], /** @type {any[]} */ L = [];
  for (let u = 0; u <= 26; u++) L.push({ k: 'u', v: u });
  const ys = [], xs = [];
  if (o.panes !== false) for (const p of C130_GLAZING) { if (p.y) ys.push(...p.y); if (p.x) xs.push(...p.x.filter(v => v < 5)); }
  for (const y of ys) for (const e of [-FRAME_W, 0, FRAME_W]) if (y + e < top - 0.02) for (const m of [0, 1]) L.push({ k: 'y', v: y + e, m });
  if (o.panes !== false) for (const fy of [cornerTop, cornerBot]) for (const e of [-FRAME_W, 0, FRAME_W]) if (fy(z) + e < top - 0.02) for (const m of [0, 1]) L.push({ k: 'y', f: zz => fy(zz) + e, m });   // the corner pane's sloping edges
  if (o.paint && paintY(z) < top - 0.02) for (const m of [0, 1]) L.push({ k: 'y', f: paintY, m });
  for (const x of xs) for (const e of [-FRAME_W, 0, FRAME_W]) if (x + e > 0.01) for (const m of [0, 1]) L.push({ k: 'x', v: x + e, m });
  const at = d => lineU(d, z); L.sort((p, q) => at(p) - at(q));
  const out = [L[0]];
  for (let i = 1; i < L.length; i++) { const u0 = at(L[i - 1]), u1 = at(L[i]); if (u1 - u0 < 1e-3) continue; const n = Math.ceil((u1 - u0) / 0.075 - 1e-6); for (let k = 1; k < n; k++) out.push({ k: 'mix', a: L[i - 1], b: L[i], t: k / n }); out.push(L[i]); }
  return out;
};
const lineU = (d, z) => {
  if (d.k === 'u') return d.v;
  if (d.k === 'mix') return lineU(d.a, z) + (lineU(d.b, z) - lineU(d.a, z)) * d.t;
  const v = d.f ? d.f(z) : d.v, u = d.k === 'y' ? (v >= S0(z, 0, [0, 0, 0])[1] - 0.005 ? 0.001 : uAtY(z, v)) : uAtX(z, v);
  return d.m ? 26 - u : u;
};
// one patch over the zone: cells at their class's depth, merged along u inside a loft patch, walls where depth changes
// (between neighbours in a strip, between strips, and at the zone's two ends against the coarse skin / lining at edgeD)
function glazingPatch(depthOf, matOf, wallMat, edgeD, o = {}) {
  const Z = glazeZ(o), surf = {}, S = d => surf[d] ||= surfOf(d), buckets = [], put = (m, ...p) => (buckets[m] ||= []).push(...p.flat());
  const strips = [], mono = a => { for (let j = 1; j < a.length; j++) a[j] = Math.max(a[j], a[j - 1]); return a; };
  for (let i = 0; i < Z.length - 1; i++) {
    const zm = (Z[i] + Z[i + 1]) / 2, Ld = glazeLines(zm, o), U = Ld.map(d => lineU(d, zm)), U0 = mono(Ld.map(d => lineU(d, Z[i]))), U1 = mono(Ld.map(d => lineU(d, Z[i + 1]))), cls = [];
    // keep the ring points fixed and every curve between the two ring points it sits between at the strip's middle (a
    // cell never spans a ring point at either end: the edges then lie on the ring polylines and meet without cracks)
    let lo = 0; const hiOf = []; for (let j = Ld.length - 1, h = 26; j >= 0; j--) { if (Ld[j].k === 'u') h = Ld[j].v; hiOf[j] = h; }
    Ld.forEach((d, j) => { if (d.k === 'u') { lo = d.v; U0[j] = U1[j] = d.v; } else { U0[j] = clamp(U0[j], lo, hiOf[j]); U1[j] = clamp(U1[j], lo, hiOf[j]); } });
    for (let j = 1; j < U0.length; j++) { U0[j] = Math.max(U0[j], U0[j - 1]); U1[j] = Math.max(U1[j], U1[j - 1]); }
    for (let j = 0; j < U.length - 1; j++) cls.push(cellClass(S0(zm, (U[j] + U[j + 1]) / 2, [0, 0, 0])));
    strips.push({ z0: Z[i], z1: Z[i + 1], zm, U, U0, U1, cls, Ld });
  }
  const quad = (m, d, z0, z1, a0, a1, b0, b1) => { const s = S(d), a = s(z0, a0), b = s(z0, a1), c = s(z1, b1), e = s(z1, b0); put(m, a, c, b); put(m, a, e, c); };
  const wallU = (m, d1, d2, z0, z1, u0, u1) => { const p = S(d1)(z0, u0), q = S(d1)(z1, u1), p2 = S(d2)(z0, u0), q2 = S(d2)(z1, u1); put(m, p, q, q2); put(m, p, q2, p2); };
  const wallZ = (m, d1, d2, z, u0, u1) => { const p = S(d1)(z, u0), q = S(d1)(z, u1), p2 = S(d2)(z, u0), q2 = S(d2)(z, u1); put(m, p, q, q2); put(m, p, q2, p2); };
  for (const st of strips) {
    const { z0, z1, zm, U, U0, U1, cls, Ld } = st;
    for (let j = 0; j < cls.length;) {
      const c = cls[j], m = matOf(c, zm, (U[j] + U[j + 1]) / 2), k = Math.floor(U0[j] + 1e-6); let j1 = j;
      while (j1 + 1 < cls.length && cls[j1 + 1] === c && Ld[j1 + 1].k !== 'u' && matOf(c, zm, (U[j1 + 1] + U[j1 + 2]) / 2) === m) j1++;   // (never across a ring point)
      if (m >= 0 && (U0[j1 + 1] > U0[j] || U1[j1 + 1] > U1[j])) quad(m, depthOf(c), z0, z1, U0[j], U0[j1 + 1], U1[j], U1[j1 + 1]);
      j = j1 + 1;
    }
    for (let j = 0; j + 1 < cls.length; j++) { const d1 = depthOf(cls[j]), d2 = depthOf(cls[j + 1]); if (d1 !== d2) { const m = wallMat(cls[j], cls[j + 1]); if (m >= 0) wallU(m, d1, d2, z0, z1, U0[j + 1], U1[j + 1]); } }
  }
  const classAt = (L, cls, u) => { let j = 0; while (j < cls.length - 1 && L[j + 1] <= u) j++; return cls[j]; };
  const seam = (z, A, B, dA, dB) => {   // walls along the line z between strip A (its top: U1) and strip B (its bottom: U0)
    const br = [...new Set([...(A ? A.U1 : []), ...(B ? B.U0 : [])])].sort((p, q) => p - q);
    for (let j = 0; j + 1 < br.length; j++) {
      if (br[j + 1] - br[j] < 1e-6) continue;
      const u = (br[j] + br[j + 1]) / 2, cA = A ? classAt(A.U1, A.cls, u) : -1, cB = B ? classAt(B.U0, B.cls, u) : -1, d1 = A ? depthOf(cA) : dA, d2 = B ? depthOf(cB) : dB;
      if (Math.abs(d1 - d2) > 1e-6) { const m = wallMat(cA, cB); if (m >= 0) wallZ(m, d1, d2, z, br[j], br[j + 1]); }
    }
  };
  for (let i = 0; i + 1 < strips.length; i++) seam(strips[i].z1, strips[i], strips[i + 1]);
  seam(strips[0].z0, null, strips[0], edgeD, 0); seam(strips[strips.length - 1].z1, strips[strips.length - 1], null, 0, edgeD);
  const pos = [], groups = [];
  buckets.forEach((b, m) => { if (b) { groups.push([pos.length / 3, b.length / 3, m]); pos.push(...b); } });
  return geom(pos, groups);
}
// the exterior: groups as the skin (0 grey, 1 glass, 3 the white top above its line, paintY); the glass 1.5 cm in, grey
// reveals
const glazeCache = {};   // built once (~0.5-1 s), cloned for every aeroplane
export function glazingExteriorGeo() {
  return (glazeCache.ext ||= glazingPatch(c => c === 2 ? 0.015 : 0, exteriorMat, () => 0, 0, { paint: true })).clone();
}
// the paint patch behind the glazing (PAINT_Z): the coarse skin's own rings on a 12 cm grid, split along the white top's
// line where it eases down off the sill (groups as the skin: 0 grey, 3 white)
export function paintPatchGeo() {
  return (glazeCache.paint ||= glazingPatch(() => 0, exteriorMat, () => 0, 0, { zone: PAINT_Z, step: 0.12, panes: false, paint: true })).clone();
}
// the pinstripe along the white top's line, both sides: a 4 cm ribbon on the skin (5 mm out), from under the windscreen's
// corner pane to the end of the tail cone; its middle row on the line (on the ring line aft of PAINT_Z, so it folds
// over the crease between the corner arc and the flat side exactly)
export function pinstripeGeo(width = 0.04) {
  const SO = surfOf(-0.005), h = width / 2, zs = [], pos = [], p = [0, 0, 0];
  for (let z = -10.6; z < PAINT_Z[1]; z += 0.04) zs.push(z);
  for (let i = FI(PAINT_Z[1]); i < FZ.length - 1 && FZ[i] <= 16.06; i++) { const n = Math.max(1, Math.ceil((FZ[i + 1] - FZ[i]) / 0.5)); for (let k = 0; k < n; k++) zs.push(FZ[i] + (FZ[i + 1] - FZ[i]) * k / n); }
  const rows = zs.filter(z => z <= 16.06).map(z => { const y = paintY(z), uc = z >= PAINT_Z[1] - 1e-6 ? 5 : uAtY(z, y); return [uAtY(z, y + h), uc, uAtY(z, y - h)].map(u => [z, u]); });
  for (const m of [0, 1]) for (let i = 0; i + 1 < rows.length; i++) for (let j = 0; j < 2; j++) {
    const q = [rows[i][j], rows[i][j + 1], rows[i + 1][j + 1], rows[i + 1][j]].map(([z, u]) => SO(z, m ? 26 - u : u, p).slice());
    if (m) pos.push(...q[0], ...q[1], ...q[2], ...q[0], ...q[2], ...q[3]); else pos.push(...q[0], ...q[2], ...q[1], ...q[0], ...q[3], ...q[2]);
  }
  return geom(pos);
}
// the inside: groups 0 lining, 1 the window frames (the bands round the panes, standing 4.5 cm proud of the lining, and
// every reveal), 2 the glass (2 cm inside the skin)
export function glazingInteriorGeo() { return (glazeCache.int ||= glazingPatch(c => c === 2 ? 0.02 : c === 1 ? 0.095 : 0.05, c => c, () => 1, 0.05)).clone(); }

// (kept for callers: no separate frame lines now, the frames are part of the glazing patch)
export function windowFrames() { return []; }
// the inside of the nose skin from the radome bulkhead back to the hold (inset), glass panels left open; group 0 only
export function noseLiningGeo(inset = 0.05) {
  const sh = f => [f[0], f[1] - inset, f[2] + inset, f[3] - inset, Math.max(0.05, f[4] - inset), Math.max(0.05, f[5] - inset)];
  const i0 = FI(-11.98), i1 = FI(-6.62), rings = FUS.slice(i0, i1 + 1).map(f => full(rr(...sh(f))));
  return loft(rings, (r, k) => { const m = skinMat(FZ[i0 + r], FZ[i0 + r + 1], QH(k)); return m === 1 || m === -2 ? -1 : 0; });
}
// glass panes only (for the inside view: the exterior shell is hidden then)
export function noseGlassGeo() {
  const i1 = FI(-8.63), rings = FUS.slice(0, i1 + 1).map(f => full(rr(...f)));
  return loft(rings, (r, k) => skinMat(FZ[r], FZ[r + 1], QH(k)) === 1 ? 0 : -1);
}

// ------------------------------------------------------------------------------------------- decals
const texCache = {};
function decalTex(key, w, h, draw) {
  if (texCache[key]) return texCache[key];
  const c = document.createElement('canvas'); c.width = w; c.height = h; draw(c.getContext('2d'), w, h);
  const t = new THREE.CanvasTexture(c); t.colorSpace = THREE.SRGBColorSpace; t.anisotropy = 4; return texCache[key] = t;
}
// US national insignia (1947 star-and-bar with the red stripe), true proportions: star in a circle of radius R, bars 2R x R
function starBar(x, w, h) {
  const R = h * 0.42, cx = w / 2, cy = h / 2;
  x.fillStyle = '#1d2a55'; x.beginPath(); x.arc(cx, cy, R, 0, 7); x.fill();
  x.fillRect(cx - R * 2.05, cy - R * 0.55, R * 4.1, R * 1.1);
  x.fillStyle = '#f4f4ef'; x.fillRect(cx - R * 1.95, cy - R * 0.45, R * 3.9, R * 0.9);
  x.fillStyle = '#b3242a'; x.fillRect(cx - R * 1.95, cy - R * 0.16, R * 3.9, R * 0.32);
  x.fillStyle = '#f4f4ef'; x.beginPath();
  for (let i = 0; i < 10; i++) { const a = -Math.PI / 2 + i * Math.PI / 5, r = i % 2 ? R * 0.382 : R * 0.97; x.lineTo(cx + Math.cos(a) * r, cy + Math.sin(a) * r); }
  x.fill();
  x.fillStyle = 'rgba(40,40,30,0.18)'; for (let i = 0; i < 30; i++) x.fillRect(Math.random() * w, Math.random() * h, 2 + Math.random() * 6, 1 + Math.random() * 2);   // scuffs
}
function text(x, w, h, str, size, col = '#141414', font = 'bold') {
  x.font = `${font} ${size}px "Arial Narrow", Arial, sans-serif`; x.textAlign = 'center'; x.textBaseline = 'middle'; x.fillStyle = col; x.fillText(str, w / 2, h / 2 + size * 0.04);
  x.fillStyle = 'rgba(200,200,190,0.25)'; for (let i = 0; i < 40; i++) x.fillRect(Math.random() * w, Math.random() * h, 1 + Math.random() * 4, 1);   // chipped paint
}
function decal(parent, tex, w, h, pos, rotY, name, rotX = 0) {
  const m = mesh(new THREE.PlaneGeometry(w, h), rkDecal(() => new THREE.MeshLambertMaterial({ map: tex, transparent: true, depthWrite: false, polygonOffset: true, polygonOffsetFactor: -3 }), { map: tex, polygonOffsetFactor: -3, polygonOffsetUnits: -3 }), parent, name);
  m.position.set(...pos); m.rotation.set(rotX, rotY, 0, 'YXZ'); m.renderOrder = 1; return m;
}

// ------------------------------------------------------------------------------------------- the model
export function buildC130Mesh() {
  const g = new THREE.Group(); g.name = 'c130';
  const greyM = MV(0xa9adb0), whiteM = MV(0xe6e6e1), radomeM = MV(0x555a5e), blackM = M(0x16181a, { shininess: 6, rk: 'dark' }), darkM = M(0x2a2d30);
  const metalM = M(0x6d7175, { shininess: 50 }), tyreM = M(0x1b1b1b, { shininess: 4, rk: 'rubber' }), hubM = M(0x8a8e90), gearM = MV(0x9a9fa3);
  const propM = M(0x1e1f20, { shininess: 22 }), tipM = M(0xe2c21a), spinnerM = MV(0xa3a7aa), nacM = MV(0xa5a9ac), wingM = MV(0xa7abae), tailM = MV(0xa9adb0);
  const innerM = M(0x5d645a, { side: THREE.BackSide }), floorM = M(0x2e3236, { rk: 'rubber' }), seatM = M(0x8a2b22, { rk: 'fabric' }), rampM = MV(0x9fa3a6, { side: THREE.DoubleSide });
  const glassM = glass(() => new THREE.MeshPhongMaterial({ color: 0x8aa4b0, specular: 0xffffff, shininess: 90, transparent: true, opacity: 0.3, depthWrite: false, side: THREE.DoubleSide }), { color: 0x8aa4b0, opacity: 0.3 });
  const portM = M(0x1d2a33, { shininess: 90, specular: 0x9fb8cc, rk: 'lamp' }), deckM = M(0x26292b, { side: THREE.DoubleSide });
  const body = bucket(), front = bucket(), shellG = group(g, 'shell'), shell = [shellG], farParts = [];

  // ---- fuselage: the nose (radome, flight deck skin, glazing; hidden from inside) and the rest
  const rings = FUS.map(f => full(rr(...f)));
  const skin = a => (r, k) => skinMat(FZ[a + r], FZ[a + r + 1], QH(k));
  const fMats = [greyM, glassM, blackM, whiteM, radomeM];
  const iN = FI(-9.33);
  { const geo = loft(rings.slice(0, iN + 1), skin(0), 4); applyWear(geo, 'skin'); mesh(geo, fMats, shellG, 'noseSkin'); }
  { const geo = glazingExteriorGeo(); applyWear(geo, 'skin'); mesh(geo, fMats, shellG, 'noseGlazing'); }
  { const geo = loft(rings.slice(iN), skin(iN), -1, 0); applyWear(geo, 'skin'); mesh(geo, fMats, g, 'fuselage'); }
  { const geo = paintPatchGeo(); applyWear(geo, 'skin'); mesh(geo, fMats, g, 'paintPatch'); }   // the white top's line easing down behind the windows
  mesh(pinstripeGeo(), M(0x6a1c1e, { shininess: 12, polygonOffset: true, polygonOffsetFactor: -2, polygonOffsetUnits: -2 }), g, 'pinstripe');   // dark red, on the white top's line
  // cargo hold lining (inside of the skin, holes where the doors and the ramp are) and the floor
  const lining = a => (r, k) => { const m = skinMat(FZ[a + r], FZ[a + r + 1], QH(k)); return m === -1 || m === 1 ? -1 : 0; };
  const iH0 = FI(-6.62), iH1 = FI(16.1);
  mesh(loft(rings.slice(iH0, iH1 + 1), lining(iH0)), innerM, g, 'holdLining');
  body.add(boxG(3.02, 0.08, 14.55, 0, -1.49, -1.37), floorM);   // the cargo floor, bulkhead to ramp hinge
  // the crew entrance under the flight station (z -8.63 .. -6.62, cargo floor level): its lining, its forward wall under
  // the flight station floor, the forward cargo compartment bulkhead with the doorway in its lower left, and the ladder
  // up through the floor (T.O. 1C-130B-1 fig. 1-3: crew bunks, galley, ladder, forward cargo compartment bulkhead; the
  // cargo compartment is 41 ft from that bulkhead to the ramp hinge)
  mesh(loft(rings.slice(FI(-8.63), FI(-6.62) + 1), lining(FI(-8.63))), innerM, g, 'entryLining');
  {
    const sect = (z, inset) => { const h = rr(...FUS[FI(z)].map((v, i) => i === 1 ? v - inset : i === 2 ? v + inset : i === 3 ? v - inset : v)); return [...h, ...h.slice(0, -1).reverse().map(p => [-p[0], p[1], p[2]])]; };
    const below = (pts, yc) => { const out = []; for (let i = 0; i < pts.length; i++) { const a = pts[i], b = pts[(i + 1) % pts.length]; if (a[1] <= yc) out.push([a[0], a[1]]); if ((a[1] - yc) * (b[1] - yc) < 0) out.push([a[0] + (b[0] - a[0]) * (yc - a[1]) / (b[1] - a[1]), yc]); } return out; };
    const fwd = below(sect(-8.63, 0.05), -0.3);
    body.add(new THREE.ShapeGeometry(new THREE.Shape(fwd.map(([x, y]) => new THREE.Vector2(x, y)))).translate(0, 0, -8.58), deckM);
    const blk = new THREE.Shape(sect(-6.62, 0.05).map(p => new THREE.Vector2(p[0], p[1]))), door = new THREE.Path();
    door.moveTo(-1.4, -1.44); door.lineTo(-0.5, -1.44); door.lineTo(-0.5, -0.42); door.lineTo(-1.4, -0.42); door.closePath(); blk.holes.push(door);
    body.add(new THREE.ShapeGeometry(blk).translate(0, 0, -6.64), M(0x6f776a, { side: THREE.DoubleSide }));   // lining grey-green, as the hold   // (both faces: the hold's front wall, the flight station's back wall behind its lining)
    const ladM = M(0x8a8f93);
    for (const x of [-1.25, -0.6]) body.add(new THREE.CylinderGeometry(0.02, 0.02, 1.52, 6).rotateX(-0.66).translate(x, -0.87, -7.2), ladM);   // stringers, cargo floor (z -6.75) to the flight station floor (-7.68)
    for (let i = 1; i < 5; i++) { const t = i / 5; body.add(boxG(0.6, 0.025, 0.09, -0.925, -1.45 + t * 1.17, -6.75 - t * 0.93), ladM); }
  }
  { // from outside the flight deck reads as a room through its windows: a floor over the nose wheel well (the deck module
    // draws the real one from inside)
    const xAt = (f, y) => { const p = rr(...f); for (let i = 1; i < p.length; i++) { const [x0, y0] = p[i - 1], [x1, y1] = p[i]; if ((y0 - y) * (y1 - y) <= 0 && y0 !== y1) return x0 + (x1 - x0) * (y - y0) / (y1 - y0); } return 0; };
    const FY = -0.28, L = FZS.filter(z => z >= -11.53 && z <= -6.62).map(z => [xAt(FUS[FI(z)], FY) - 0.04, z]);
    const sh = new THREE.Shape([...L.map(([x, z]) => new THREE.Vector2(x, z)), ...L.slice().reverse().map(([x, z]) => new THREE.Vector2(-x, z))]);
    front.add(new THREE.ShapeGeometry(sh).rotateX(Math.PI / 2).translate(0, FY, 0), deckM);
  }
  // troop seats: red nylon webbing benches along both sides and down the middle, as in the 1980 hold
  // (their own meshes: rigged for a heavy drop the side seats are folded up against the wall and the centre line comes
  // out - parts.stowSeats(true), AIRLIFT airdrop.js)
  const seatB = bucket(), seatSB = bucket();
  for (const x of [-1.72, -0.25, 0.25, 1.72]) {
    seatB.add(boxG(0.42, 0.05, 11.0, x, -1.0, -1.115), seatM);   // bulkhead (-6.62) to the para doors (4.39)
    seatB.add(boxG(0.05, 0.5, 11.0, x + (Math.abs(x) > 1 ? Math.sign(x) * 0.2 : -Math.sign(x) * 0.2), -0.7, -1.115), seatM);
  }
  const wallM = M(0x5d645a);   // the lower sidewall lining the folded seats sit against (it hides the main gear wells)
  for (const s of [-1, 1]) { seatSB.add(boxG(0.05, 0.5, 11.0, s * 1.92, -0.05, -1.115), seatM); seatSB.add(boxG(0.06, 0.42, 11.0, s * 1.87, -0.07, -1.115), seatM); seatSB.add(boxG(0.03, 1.0, 11.0, s * 1.57, -0.99, -1.115), wallM); seatSB.add(boxG(0.36, 0.03, 11.0, s * 1.74, -0.49, -1.115), wallM); }
  const seatsDown = group(g, 'troopSeats'), seatsUp = group(g, 'troopSeatsStowed'); seatB.flush(seatsDown, 'seats'); seatSB.flush(seatsUp, 'seatsStowed'); seatsUp.visible = false;
  const stowSeats = v => { seatsDown.visible = !v; seatsUp.visible = !!v; };
  // portholes (small round windows along the hold; side view: two ahead of the sponsons, two aft of the wing), the crew
  // entrance door (side view 3.95 .. 4.7 m behind the nose, left side), escape hatches ahead of and behind the wing
  const portG = new THREE.CircleGeometry(0.17, 10);
  for (const s of [-1, 1]) for (const z of [-6.5, -5.38, 2.52, 3.55]) { const p = portG.clone().rotateY(s * Math.PI / 2).translate(s * 2.232, 0.15, z); body.add(p, portM); }
  body.add(boxG(0.03, 1.5, 0.75, -2.205, -1.05, -7.72), M(0x7d8184)); body.add(boxG(0.035, 0.06, 0.3, -2.215, -0.9, -7.5), darkM);   // crew door + handle
  for (const z of [-5.5, 4.6]) body.add(boxG(0.95, 0.03, 0.75, 0, 1.98, z), M(0x8e9295));                                      // overhead hatches
  // sponsons: main gear fairings bulging from the lower fuselage, with the gear wells
  // section: from the fuselage side out and down round the wheel bays to the bottom corner; [z, scale] tapers the ends
  // side view: -3.42 .. 3.8, top -0.05, bottom -1.87; top view: 2.68 m half wide
  const SP = [[-3.42, 0.05], [-2.95, 0.55], [-2.3, 0.92], [-1.5, 1.0], [2.3, 1.0], [3.05, 0.9], [3.5, 0.55], [3.8, 0.08]];
  const SPX = [[2.2, -0.05], [2.45, -0.25], [2.62, -0.6], [2.68, -1.1], [2.62, -1.5], [2.42, -1.75], [2.05, -1.87], [1.7, -1.97]];
  for (const s of [-1, 1]) {
    const rs = SP.map(([z, k]) => SPX.map(([x, y]) => [s * (2.2 + (x - 2.2) * k), y, z]));
    if (s < 0) rs.forEach(r => r.reverse());
    const geo = loft(rs, () => 0, 0, 0); farParts.push(body.add(geo, greyM, "skin"));
  }
  // fuselage-top: wing centre fairing, antennas, beacon base
  { // wing-to-fuselage fairing over the centre section (side view: off the roof at the wing's LE, 2.38 at its crest;
    // front view: inside the roof's curve) [z, height over the roof, half width]
    const FA = [[-1.75, 0.0, 1.0], [-1.25, 0.2, 1.55], [-0.4, 0.37, 1.8], [1.5, 0.41, 1.85], [3.2, 0.32, 1.8], [4.2, 0.12, 1.45], [4.9, 0.0, 0.9]];
    farParts.push(body.add(loft(FA.map(([z, h, w]) => full(rr(z, ROOF + h, ROOF - 0.55, w, Math.min(w, 1.4), 0.05))), () => 0, 0, 0), greyM, 'skin'));
  }
  body.add(rodG([0, 2.32, -5.5], [0, 2.87, -4.8], 0.05), blackM); body.add(boxG(0.06, 0.45, 0.6, 0, 2.22, -3.1), blackM);       // antennas
  body.add(boxG(0.04, 0.35, 0.5, 0, -2.2, -4.0), blackM); body.add(boxG(0.04, 0.35, 0.5, 0, -2.2, 4.0), blackM);
  front.add(rodG([0.0, 1.97, -9.43], [0.0, 2.27, -8.93], 0.04), blackM);                                                   // flight deck mast
  front.add(rodG([-1.06, -0.15, -11.2], [-1.2, -0.15, -11.65], 0.03, 5), metalM); front.add(rodG([1.06, -0.15, -11.2], [1.2, -0.15, -11.65], 0.03, 5), metalM);   // pitots


  // ---- wing: centre section constant chord out past the inboard nacelles, outer panels taper with 2 deg 31 min of
  // dihedral; NACA 64A318 -> 64A412. Top view: root LE 11.55 m behind the nose, root chord 4.93, taper from 5.75 m out,
  // tip chord 2.13 with its LE 0.34 m aft of the root's; front view: root upper surface 4.77 m above the ground, lower 3.94
  // chord stations: x, LE z, chord, mean line y, thickness
  const WS = [[0, -1.23, 4.93, 1.66, 0.86], [5.75, -1.23, 4.93, 1.66, 0.84], [20.22, -0.89, 2.13, 2.30, 0.26]];
  const wingAt = x => { let i = 0; while (i < WS.length - 2 && x > WS[i + 1][0]) i++; const a = WS[i], b = WS[i + 1], t = (x - a[0]) / (b[0] - a[0]); return a.map((v, k) => v + (b[k] - v) * t); };
  // aerofoil section: points (u along chord 0..1, thickness factor) top then bottom
  const AF = [[0, 0], [0.02, 0.32], [0.08, 0.62], [0.2, 0.9], [0.35, 1.0], [0.55, 0.88], [0.72, 0.62]];   // ends at the flap / aileron hinge (72 %)
  const section = (x, uEnd = 0.72) => {
    const [, le, c, ym, t] = wingAt(Math.abs(x)), top = [], bot = [];
    for (const [u, f] of AF) { if (u > uEnd + 1e-6) break; top.push([x, ym + t * 0.55 * f, le + u * c]); bot.push([x, ym - t * 0.45 * f - 0.05 * t * u, le + u * c]); }
    return [...top.reverse(), ...bot.slice(1)];
  };
  for (const s of [-1, 1]) {
    const xs = [0, 2.2, 5.08 - 0.85, 5.75, 7.6, 10.18 - 0.85, 10.18 + 0.85, 14.0, 17, 20.22].map(x => s * x);
    const rs = xs.map(x => section(x));
    if (s < 0) rs.reverse();
    const geo = loft(rs, () => 0, s > 0 ? -1 : 0, s > 0 ? 0 : -1);
    farParts.push(body.add(geo, wingM, 'wing'));
    // wing tip fairing
    const [, le, c, ym, t] = wingAt(20.22);
    body.add(new THREE.SphereGeometry(1, 10, 6).scale(0.18, t * 0.45, c * 0.5).translate(s * 20.27, ym + 0.02, le + c * 0.5), wingM, 'wing');
  }
  // fixed trailing-edge shrouds over the flaps (the flap slides out from under them)
  // ---- moving surfaces: Fowler flaps (fuselage to x 14, two pieces per side), ailerons (14 - 20)
  const flaps = [], ails = [];
  const surfSlab = (x0, x1, u0, u1, name, mat) => {
    const pts = [], seg = (x, u) => { const [, le, c, ym, t] = wingAt(Math.abs(x)); return [le + u * c, ym - 0.06 * t, t]; };
    const a0 = seg(x0, u0), a1 = seg(x1, u0), b1 = seg(x1, u1), b0 = seg(x0, u1);
    // hinge line at u0: local frame origin = hinge at x0; plate in (x, z) with thickness
    const hinge = V(x0, a0[1], a0[0]);
    const poly = [[x0, a0[0], a0[2] * 0.5], [x1, a1[0], a1[2] * 0.5], [x1, b1[0], 0.03], [x0, b0[0], 0.03]];
    const geo = slab(poly, (x, z, w) => { const [, le, c, ym, t] = wingAt(Math.abs(x)); const yy = ym - 0.06 * t + w; return [x - hinge.x, yy - hinge.y + (z - le - u0 * c) * -0.04, z - hinge.z]; });
    const G = group(g, name, hinge.x, hinge.y, hinge.z), dir = V(x1 - x0, a1[1] - a0[1], a1[0] - a0[0]).normalize();
    const mm = mesh(applyWear(geo, 'wing', [hinge.x, hinge.y, hinge.z]), mat, G, name + 'Skin');
    return { G, axis: dir, mesh: mm };
  };
  for (const s of [-1, 1]) {
    for (const [x0, x1] of [[2.3, 9.0], [9.0, 14.0]]) flaps.push({ ...surfSlab(s * x0, s * x1, 0.72, 1.0, 'flap', wingM), s });
    ails.push({ ...surfSlab(s * 14.05, s * 19.9, 0.72, 1.0, s < 0 ? 'aileronL' : 'aileronR', wingM), s });
  }
  // ---- nacelles: deep T56 nacelles with the chin intake, under-wing, running past the trailing edge. Front view: 1.0 m
  // wide, 3.25 .. 4.8 m above the ground (top inside the wing); top view: the spinner 0.6 m ahead of the prop plane
  // [z, half width, half height, centre below the axis]
  const NAC = [[-2.65, 0.42, 0.45, 0.0], [-2.25, 0.48, 0.58, -0.03], [-1.4, 0.52, 0.72, -0.07], [0.1, 0.52, 0.78, -0.08], [2.0, 0.5, 0.75, -0.05], [3.4, 0.42, 0.58, 0.08], [4.15, 0.26, 0.36, 0.22], [4.6, 0.1, 0.14, 0.3]];
  const nacRing = (x0, [z, w, h, dy]) => { const pts = []; for (let i = 0; i <= 14; i++) { const a = i / 14 * Math.PI * 2; pts.push([x0 + Math.sin(a) * w, C130M.ENG_Y + dy + Math.cos(a) * h * (Math.cos(a) < 0 ? 1.05 : 0.95), z]); } return pts; };
  for (const ex of C130M.ENG_X) {
    farParts.push(body.add(loft(NAC.map(n => nacRing(ex, n)), () => 0, 0, 0), nacM, 'nacelle'));
    body.add(new THREE.SphereGeometry(1, 10, 6, 0, Math.PI * 2, 0, Math.PI / 2).scale(0.36, 0.26, 0.5).rotateX(Math.PI / 2).translate(ex, C130M.ENG_Y - 0.48, -2.95), darkM);   // chin intake
    body.add(boxG(0.44, 0.22, 0.6, ex, C130M.ENG_Y - 0.55, -2.85), blackM);
    // exhaust: the tailpipe exits up the nacelle's back over the wing's trailing edge (soot streams over the flaps)
    const [, wle, wc, wym, wt] = wingAt(Math.abs(ex)), te = wle + wc, ey = wym + wt * 0.3;
    body.add(cylZ(0.22, 0.25, 0.7, 10, true).rotateX(-0.25).translate(ex + 0.22, ey, te - 0.45), M(0x2f2c29, { side: THREE.DoubleSide }));
    body.add(new THREE.CircleGeometry(0.2, 10).rotateX(-0.25).translate(ex + 0.22, ey + 0.09, te - 0.1), blackM);
    body.add(boxG(0.03, 0.55, 1.6, ex - 0.53, C130M.ENG_Y, -0.55), M(0x8b8f92));                                     // cowl seam
  }
  // KC-130 refuelling pods outboard of the outboard engines, 1,360 gal pylon tanks between the engines
  for (const s of [-1, 1]) {
    // (pods hang a metre under the wing, their noses behind the prop plane; the tanks midway between the nacelles, clear
    // of both prop discs' plane)
    body.add(cylZ(0.38, 0.32, 4.2, 12).translate(s * 13.4, 0.76, 0.35), greyM, 'nacelle'); body.add(new THREE.ConeGeometry(0.38, 0.9, 12).rotateX(-Math.PI / 2).translate(s * 13.4, 0.76, -2.2), greyM, 'nacelle');
    body.add(cylZ(0.18, 0.05, 0.6, 8, true).translate(s * 13.4, 0.76, 2.7), darkM); body.add(boxG(0.12, 0.7, 2.0, s * 13.4, 1.45, 0.15), greyM, 'nacelle');   // drogue opening, pylon
    body.add(new THREE.CircleGeometry(0.3, 10).translate(s * 13.4, 0.76, 3.0), M(0xd8d8d0));
    farParts.push(body.add(cylZ(0.62, 0.62, 5.6, 12).translate(s * 7.63, 0.35, 0.7), greyM, 'nacelle')); body.add(new THREE.SphereGeometry(0.62, 12, 6).scale(1, 1, 2.0).translate(s * 7.63, 0.35, -2.1), greyM, 'nacelle');
    body.add(new THREE.SphereGeometry(0.62, 12, 6).scale(1, 1, 2.4).translate(s * 7.63, 0.35, 3.5), greyM, 'nacelle'); body.add(boxG(0.14, 0.6, 2.6, s * 7.63, 1.15, 0.7), greyM, 'nacelle');
  }

  // ---- empennage: dorsal fillet, fin, rudder, tailplane, elevators
  // side view: the dorsal fillet rises off the roof 18.2 m behind the nose, the LE runs up to the tip 26.3 m back and
  // 11.16 m above the ground, the rudder hinges on a vertical line (z 14.9) and its TE leans from 15.41 at the tip to 16.68
  // at the root; a rounded cap (with the beacon) tops the fin at 11.68 m (38 ft 4 in)
  const FIN = [[5.43, 1.9, 0.3], [8.0, 2.3, 0.4], [9.47, 2.58, 0.48], [10.73, 2.88, 0.5], [11.24, 3.59, 0.46], [11.99, 4.98, 0.4], [12.96, 7.51, 0.3], [13.5, 8.52, 0.22], [14.9, 8.52, 0.18], [14.9, 1.9, 0.36]];
  farParts.push(body.add(slab(FIN, (z, y, w) => [w, y, z]), whiteM, 'skin'));   // the fin white with the white top (1978 / 1986 photographs), the tailplane grey
  body.add(new THREE.SphereGeometry(1, 10, 6).scale(0.11, 0.5, 0.99).translate(0, 8.52, 14.48), whiteM, 'skin');   // fin cap
  const rudG = group(g, "rudder", 0, 1.95, 14.9);   // hinge line vertical
  mesh(applyWear(slab([[0, 0, 0.32], [6.57, 0, 0.18], [6.52, 0.51, 0.05], [0.0, 1.78, 0.07]], (a, b, w) => [w, a, b]), "skin", [0, 1.95, 14.9]), whiteM, rudG, 'rudderSkin');
  // tailplane: top view LE 12.15 at the root fairing (2.07 out) to 13.54 at the 8.03 m tip, TE 15.43 at the tip, the
  // elevators hinge on a straight line (z 14.75) from 1.59 m out to the tip; side view: on the tail cone's top, 4.21 m up
  const TPY = 1.57, elevs = [];
  for (const s of [-1, 1]) {
    const tp = [[s * 0.6, 11.81, 0.42], [s * 8.03, 13.54, 0.2], [s * 8.03, 14.75, 0.12], [s * 0.6, 14.75, 0.3]];
    farParts.push(body.add(slab(tp, (x, z, w) => [x, TPY + w, z]), tailM, 'skin'));
    body.add(new THREE.SphereGeometry(1, 8, 4).scale(0.12, 0.1, 0.95).translate(s * 8.05, TPY, 14.48), tailM, 'skin');
    const eG = group(g, "elevator", s * 1.59, TPY, 14.75), eLen = 6.26;
    mesh(applyWear(slab([[0, 0, 0.26], [s * eLen, 0, 0.1], [s * eLen, 0.68, 0.03], [0, 1.29, 0.05]], (x, z, w) => [x, w, z]), 'skin', [s * 1.59, TPY, 14.75]), tailM, eG, s < 0 ? 'elevatorLSkin' : 'elevatorRSkin');
    elevs.push(eG);
  }

  // ---- props: four 54H60s turning clockwise seen from behind; spinner, four paddle blades with the yellow tips,
  // pitch about each blade's axis (blade angle beta: 0 = flat in the disc, 92.5 = feathered edge-on), blur discs
  const blurTex = decalTex('blur', 128, 128, (x, w, h) => {
    const gr = x.createRadialGradient(w / 2, h / 2, 6, w / 2, h / 2, w / 2);
    gr.addColorStop(0, 'rgba(20,20,20,0.0)'); gr.addColorStop(0.18, 'rgba(25,25,25,0.6)'); gr.addColorStop(0.86, 'rgba(30,30,30,0.42)'); gr.addColorStop(0.9, 'rgba(210,180,30,0.5)'); gr.addColorStop(0.985, 'rgba(210,180,30,0.35)'); gr.addColorStop(1, 'rgba(0,0,0,0)');
    x.fillStyle = gr; x.fillRect(0, 0, w, h);
  });
  const props = [];
  const bladeShape = [[0.32, -0.12, 0.1], [0.55, -0.2, 0.08], [1.1, -0.27, 0.06], [1.6, -0.27, 0.045], [1.85, -0.22, 0.035], [2.0, -0.1, 0.025], [2.05, 0.05, 0.02], [2.0, 0.18, 0.025], [1.6, 0.27, 0.04], [1.1, 0.29, 0.05], [0.55, 0.22, 0.07], [0.32, 0.12, 0.09]];
  const bladeG = slab(bladeShape.filter(p => p[0] <= 1.86), (r, c, w) => [c, r, w]);   // span along +y, chord along x, thickness z
  const tipShape = [[1.85, -0.22, 0.035], [2.0, -0.1, 0.025], [2.05, 0.05, 0.02], [2.0, 0.18, 0.025], [1.85, 0.25, 0.03]];
  const tipG = slab(tipShape, (r, c, w) => [c, r, w]);
  for (let k = 0; k < 4; k++) {
    const P = group(g, 'prop' + k, C130M.ENG_X[k], C130M.ENG_Y, C130M.PROP_Z), spin = group(P, 'spin');
    mesh(new THREE.SphereGeometry(1, 12, 6, 0, Math.PI * 2, 0, Math.PI / 2).scale(0.45, 0.45, 0.85).rotateX(-Math.PI / 2), spinnerM, spin, 'spinner').position.z = -0.1;
    mesh(cylZ(0.47, 0.5, 0.5, 12), spinnerM, spin, 'spinnerAft').position.z = 0.2;
    const blades = [];
    for (let b = 0; b < 4; b++) {
      const arm = group(spin, 'arm', 0, 0, 0); arm.rotation.z = b * Math.PI / 2;
      const pitch = group(arm, 'pitch'); mesh(bladeG, propM, pitch, 'blade'); mesh(tipG, tipM, pitch, 'bladeTip');
      mesh(cylZ(0.13, 0.13, 0.36, 8).rotateX(Math.PI / 2).translate(0, 0.35, 0), propM, pitch, 'cuff');
      blades.push(pitch);
    }
    const discM = new THREE.MeshBasicMaterial({ map: blurTex, transparent: true, opacity: 0, depthWrite: false, side: THREE.DoubleSide });
    const disc = mesh(new THREE.CircleGeometry(C130M.PROP_R, 40), discM, P, 'propDisc'); disc.renderOrder = 3; disc.position.z = -0.02;
    props.push({ P, spin, blades, disc, discM, psi: k * 0.7 });
  }

  // ---- main gear: two tandem pairs per side on vertical struts (they retract straight up into the sponsons)
  const mainG = [], wheelGeo = cylX(C130M.MAIN_WHEEL_R, 0.5, 14), hubGeo = cylX(0.32, 0.52, 10);
  for (let i = 0; i < 4; i++) {
    const [x, y, z] = C130M.GEAR.main[i], G = group(g, 'mainGear' + i, x, y + C130M.MAIN_WHEEL_R, z), strut = group(G, 'strut');
    mesh(new THREE.CylinderGeometry(0.11, 0.11, 1.3, 8).translate(0, 0.65, 0), gearM, strut, 'oleo');
    mesh(new THREE.CylinderGeometry(0.15, 0.15, 0.5, 8).translate(0, 1.15, 0), gearM, G, "cylinder");
    const wl = group(strut, 'wheel'); mesh(wheelGeo, tyreM, wl, 'tyre'); mesh(hubGeo, hubM, wl, 'hub');
    mainG.push({ G, strut, wl, y0: G.position.y });
  }
  // nose gear: twin wheels, steerable, folds forward into the nose bay; bay doors
  const noseG = group(g, 'noseGear', 0, -1.55, C130M.GEAR.nose[2]), noseStrut = group(noseG, 'noseStrut'), noseSteer = group(noseStrut, 'noseSteer');
  mesh(new THREE.CylinderGeometry(0.1, 0.1, 0.75, 8).translate(0, -0.37, 0), gearM, noseStrut, "noseOleo");
  const nw = group(noseSteer, "noseWheels", 0, -0.7, 0);
  for (const s of [-1, 1]) { mesh(cylX(C130M.NOSE_WHEEL_R, 0.32, 12).translate(s * 0.25, 0, 0), tyreM, nw, 'tyre'); mesh(cylX(0.22, 0.34, 8).translate(s * 0.25, 0, 0), hubM, nw, 'hub'); }
  const noseDoors = [-1, 1].map(s => { const d = group(g, 'noseDoor', s * 0.55, -1.98, -9.08); mesh(boxG(0.03, 0.55, 1.9, 0, -0.27, 0), greyM, d, 'noseDoorSkin'); return d; });   // (hinged at the bay's outer edges)
  // ---- ramp and upper cargo door: lofted from the hole they fill, pivoting about their hinges
  const holeRings = (z0, z1) => rings.slice(FI(z0), FI(z1) + 1).map(R => R.slice(9, 18));
  const RH = C130M.RAMP_HINGE, CH = C130M.CARGO_DOOR_HINGE;
  const RE = RH[2] + 3.12, rampG = group(g, 'ramp', ...RH), rampGeo = loft(holeRings(RH[2], RE)).translate(-RH[0], -RH[1], -RH[2]);
  mesh(applyWear(rampGeo, 'ramp', RH), rampM, rampG, 'rampSkin');
  mesh(boxG(3.0, 0.06, 3.1, 0, 0.0, 1.55).rotateX(-Math.atan2(sBot(RE) - sBot(RH[2]), 3.12)), floorM, rampG, 'rampFloor');   // the ramp's floor
  const doorUG = group(g, 'cargoDoor', ...CH), doorUGeo = loft(holeRings(RE, CH[2])).translate(-CH[0], -CH[1], -CH[2]);
  mesh(applyWear(doorUGeo, 'ramp', CH), rampM, doorUG, 'cargoDoorSkin');
  // paratroop doors: plug doors that slide up inside the hold; the jump platform folds out below each
  const paraDoors = [-1, 1].map(s => {
    const D = group(g, 'paraDoor', s * 2.19, -0.53, 4.87);
    mesh(boxG(0.05, 1.75, 0.9), M(0x9a9ea1, { side: THREE.DoubleSide }), D, 'paraDoorSkin');
    mesh(new THREE.CircleGeometry(0.13, 8).rotateY(s * Math.PI / 2).translate(s * 0.03, 0.35, 0), portM, D, 'paraDoorWindow');
    const plat = group(g, 'jumpPlatform', s * 2.22, -1.42, 4.87); mesh(boxG(0.35, 0.04, 0.9, s * 0.17, 0, 0), darkM, plat, 'platform'); plat.visible = false;
    // air deflector (spoiler) that swings out ahead of the open door
    const defl = group(g, 'airDeflector', s * 2.22, -0.53, 4.35); mesh(boxG(0.04, 1.6, 0.5, 0, 0, 0.25), greyM, defl, 'deflector'); defl.rotation.y = 0;
    return { D, s, plat, defl };
  });

  // ---- lights: red rotating beacons (top and belly), nav lights at the wing tips, white tail light, landing lights,
  // the jump lights (red / green) by each para door
  const beaconM = B(0xff2414), beaconOffM = M(0x5a120e), navOff = M(0x333333);
  const beacons = [[0, 2.42, 2.6], [0, -2.14, 1.8], [0, 9.06, 14.43]].map(p => { const h = mesh(new THREE.SphereGeometry(0.11, 8, 4), beaconOffM, g, 'beacon'); h.position.set(...p); return h; });
  const navs = [[-20.42, 2.32, -0.35, B(0xff2a1a)], [20.42, 2.32, -0.35, B(0x2aff5a)], [0, 1.68, 16.93, B(0xffffff)]].map(([x, y, z, m]) => { const o = mesh(new THREE.SphereGeometry(0.08, 6, 3), navOff, g, 'navLight'); o.position.set(x, y, z); o.userData.on = m; return o; });
  const jumpLights = [-1, 1].map(s => {
    const r = mesh(new THREE.SphereGeometry(0.05, 6, 3), M(0x330000), g, 'jumpRed'), gr = mesh(new THREE.SphereGeometry(0.05, 6, 3), M(0x003300), g, 'jumpGreen');
    r.position.set(s * 2.1, 0.55, 4.22); gr.position.set(s * 2.1, 0.42, 4.22); return { r, g: gr };
  });

  // ---- markings
  const marinesT = decalTex('marines', 512, 96, (x, w, h) => text(x, w, h, 'MARINES', 82));
  const qbT = decalTex('qb', 256, 192, (x, w, h) => text(x, w, h, 'QB', 170));
  const bunoT = decalTex('buno', 256, 96, (x, w, h) => { text(x, w, h * 0.55, '160021', 40); x.translate(0, h * 0.45); text(x, w, h * 0.55, 'VMGR-352', 30); });
  const navyT = decalTex('navy', 512, 64, (x, w, h) => text(x, w, h, 'U.S. MARINE CORPS', 44));
  const starT = decalTex('star', 256, 128, (x, w, h) => starBar(x, w, h));
  const noStepT = decalTex('nostep', 256, 48, (x, w, h) => text(x, w, h, 'NO STEP', 34, '#2a2a2a'));
  const rescueT = decalTex('rescue', 256, 96, (x, w, h) => { x.strokeStyle = '#d84a18'; x.lineWidth = 6; for (let i = 0; i < 4; i++) { x.beginPath(); x.moveTo(10 + i * 4, 10 + i * 4); x.lineTo(w - 10 - i * 4, 10 + i * 4); x.stroke(); } text(x, w, h + 30, 'RESCUE', 26, '#d84a18'); });
  for (const s of [-1, 1]) {
    decal(g, marinesT, 4.6, 0.86, [s * 2.228, 0.97, -4.8], s * Math.PI / 2, 'marines');
    decal(g, navyT, 3.2, 0.4, [s * 2.228, -0.95, -5.7], s * Math.PI / 2, 'usmc');
    decal(g, starT, 2.3, 1.15, [s * 2.278, 0.3, 7.3], s * Math.PI / 2, 'insignia');
    decal(g, qbT, 2.0, 1.5, [s * 0.2, 6.0, 13.6], s * Math.PI / 2, 'tailCode');
    decal(g, bunoT, 1.6, 0.6, [s * 0.25, 3.7, 13.9], s * Math.PI / 2, 'buno');
    decal(g, rescueT, 1.0, 0.38, [s * 2.142, 0.35, -8.1], s * Math.PI / 2, 'rescue');
  }
  decal(g, starT, 3.6, 1.8, [-15.0, 2.36, 0.5], 0, 'insigniaWing', -Math.PI / 2);   // upper left wing
  { const d = decal(g, starT, 3.6, 1.8, [15.0, 1.83, 0.5], 0, 'insigniaWingLow', Math.PI / 2); d.rotation.z = Math.PI; }   // lower right wing
  for (const s of [-1, 1]) decal(g, noStepT, 1.4, 0.26, [s * 11.8, 2.24, 1.0], 0, 'noStep', -Math.PI / 2);
  // the red propeller warning band on the fuselage sides in the plane of the props, white border and lettering
  const propT = decalTex('propwarn', 64, 512, (x, w, h) => { x.fillStyle = '#f2f2ea'; x.fillRect(0, 0, w, h); x.fillStyle = '#c0281c'; x.fillRect(8, 0, w - 16, h);
    x.save(); x.translate(w / 2, h / 2); x.rotate(-Math.PI / 2); x.font = 'bold 26px Arial'; x.textAlign = 'center'; x.textBaseline = 'middle'; x.fillStyle = '#f2f2ea'; x.fillText('DANGER  PROPELLER', 0, 1); x.restore(); });
  for (const s of [-1, 1]) decal(g, propT, 0.32, 2.6, [s * 2.227, -0.2, C130M.PROP_Z], s * Math.PI / 2, 'propWarning');
  // wing walkways: black edge lines from the fuselage out past the inboard nacelles
  const walkT = decalTex('walk', 256, 32, (x, w, h) => { x.fillStyle = '#1a1a1a'; x.fillRect(0, 2, w, 3); x.fillRect(0, h - 5, w, 3); });
  for (const s of [-1, 1]) decal(g, walkT, 3.4, 0.9, [s * 3.9, 2.16, 1.0], 0, 'walkway', -Math.PI / 2);
  // the HF long-wire antenna from the flight deck roof to the fin, a C-130 signature
  { const lg = new THREE.BufferGeometry(); lg.setAttribute('position', new THREE.Float32BufferAttribute([0, 2.27, -8.93, 0, 2.62, 2.5, 0, 2.62, 2.5, 0, 8.0, 13.25], 3));
    const wire = new THREE.LineSegments(lg, new THREE.LineBasicMaterial({ color: 0x202020 })); wire.name = 'hfWire'; g.add(wire);
    body.add(rodG([0, 2.36, 2.5], [0, 2.64, 2.5], 0.04), blackM); }

  // ---- the crew seen through the windscreen from outside (the flight deck module draws its own inside)
  { for (const s of [-1, 1]) {   // the pilots (interiors/crewfig.js seated aircrew, as inside), their seats
      const m = new THREE.Mesh(crewGeometry('pilot', 'seated', { arms: 'controls', seed: s > 0 ? 3 : 4 }), crewMaterial()); m.position.set(s * 0.42, 0.225, -9.72); m.rotation.y = Math.PI; m.name = 'crewSeen'; shellG.add(m);
      front.add(headsetGeometry(m.geometry).rotateY(Math.PI).translate(s * 0.42, 0.225, -9.72), blackM);   // their headsets
      front.add(boxG(0.5, 0.2, 0.5, s * 0.42, 0.12, -9.78), darkM);
    }
    front.add(boxG(1.4, 0.56, 0.12, 0, 0.42, -10.52), blackM); front.add(boxG(1.0, 0.04, 0.55, 0, 0.7, -10.83), blackM);   // panel + glare shield (c130cockpit.js DECK)
    front.add(boxG(0.19, 0.17, 0.26, 0, 0.83, -10.72), darkM);                                                            // the radar indicator on the coaming
  }

  body.flush(g, 'airframe'); front.flush(shellG, 'flightDeckExterior');
  // levels: past 900 m the airframe is one coarse draw (the fuselage on every other station, wing, tail, nacelles,
  // sponsons, tanks and the control surfaces at rest); the airframe's big parts dissolve out by 900 m, the small ones
  // (under 1.5 m across: decals, lights, crew, gear, blades, door bits) by 250 m (renderkit/lod.js)
  { const near = group(g, 'skinLOD0'), far = group(g, 'skinLOD2');
    farParts.push(loft(rings.filter((r, i) => i % 2 === 0 || i === rings.length - 1), () => 0, 0, 0));
    for (const o of [...flaps.map(F => F.G), ...ails.map(A => A.G), rudG, ...elevs]) o.traverse((/** @type {any} */ m) => { if (m.isMesh) farParts.push(m.geometry.clone().translate(o.position.x, o.position.y, o.position.z)); });
    mesh(merge(farParts), M(0xa9adb0), far, 'farBody');
    g.traverse((/** @type {any} */ o) => { if (!o.isMesh || o.parent === far) return; const G = o.geometry; if (!G.boundingSphere) G.computeBoundingSphere(); detail(o, G.boundingSphere.radius < 0.75 || o.name === 'pinstripe' ? 250 : 900); });   // (the 4 cm pinstripe: sub-pixel past ~250 m)
    createLOD(g, [{ object: near, far: 900 }, { object: far }]); }

  // ---- animation (no allocations)
  const _q = new THREE.Quaternion();
  function animate(S = {}, dt = 0, time = 0, inside = false) {
    // props: rpm 1021 at 100 %; blades fade into a blur disc above ~30 % rpm
    for (let k = 0; k < 4; k++) {
      const e = S.eng ? S.eng[k] : { N: 0, beta: 92.5 }, pr = props[k], N = e.N || 0;
      pr.psi = (pr.psi - N * 106.9 * dt) % (Math.PI * 2);   // clockwise seen from behind = negative about +z... (nose -z)
      // show the blades at the rate the eye reads them: a slow sweep when the rpm is high (stroboscopic look), real when slow
      pr.spin.rotation.z = N > 0.35 ? pr.psi * 0.02 + time * -2.3 : pr.psi;
      const beta = (e.beta ?? 92.5) * D2R;
      for (const b of pr.blades) b.rotation.y = -(beta - 0.0);
      const blur = smooth(N, 0.2, 0.6);
      pr.discM.opacity = (inside ? 0.45 : 0.85) * blur;
      for (const b of pr.blades) b.visible = blur < 0.97;
      pr.disc.visible = blur > 0.01;
    }
    // flaps: Fowler - aft along the chord and down (100 % = 1.0 m aft, 35 deg down; INFERRED from drawings)
    const f = clamp(S.flap || 0, 0, 1);
    for (const F of flaps) { F.G.position.copy(F.G.userData.p0 || (F.G.userData.p0 = F.G.position.clone())); F.G.position.z += f * 0.95; F.G.position.y -= f * 0.18; _q.setFromAxisAngle(F.axis, F.s * -f * 0.61); F.G.quaternion.copy(_q); }
    const ail = clamp(S.ail || 0, -0.4, 0.4);
    for (const A of ails) { _q.setFromAxisAngle(A.axis, -A.s * ail * A.s * (A.s < 0 ? 1 : -1)); A.G.quaternion.copy(_q); }
    for (const E of elevs) E.rotation.x = -clamp(S.ele || 0, -0.4, 0.5);
    rudG.rotation.y = -clamp(S.rud || 0, -0.62, 0.62);
    // gear: mains straight up 0.95 m into the sponsons, struts compress with weight; nose folds forward
    const gd = clamp(S.gear ?? 1, 0, 1);
    for (let i = 0; i < 4; i++) { const m = mainG[i]; m.G.position.y = m.y0 + (1 - gd) * 0.95; m.strut.position.y = (S.wow ? S.wow[i + 1] || 0 : 0); }
    noseStrut.rotation.x = (1 - gd) * 1.55; noseSteer.rotation.y = -(S.steer || 0) * gd; noseStrut.position.y = S.wow ? S.wow[0] || 0 : 0;
    // nose wheel doors: open (hanging, splayed 20 deg out) with the gear down, swung shut flush with the belly once it is up
    // (they hung open with the gear up and nearly shut with it down)
    for (let i = 0; i < 2; i++) { const k = smooth(gd, 0, 0.3); noseDoors[i].rotation.z = (i ? -1 : 1) * (Math.PI / 2 * (1 - k) - 0.35 * k); }
    // ramp (down to level = 24 deg, further to the ground) and the upper door (up into the tail)
    const rp = clamp(S.ramp || 0, 0, 1.25);
    rampG.rotation.x = rp * 0.42; doorUG.rotation.x = clamp(rp, 0, 1) * 0.55;
    // para doors slide up inside; platforms and air deflectors come out when open
    for (let i = 0; i < 2; i++) {
      const d = paraDoors[i], o = clamp(S.door ? S.door[i] : 0, 0, 1);
      d.D.position.y = -0.53 + o * 1.5; d.D.position.x = d.s * (2.19 - o * 0.6);   // slides up and in, along the curved side
      d.plat.visible = o > 0.9; d.defl.rotation.y = -d.s * o * 0.9;
    }
    // lights
    const live = (S.eng || []).some(e => e.N > 0.05), fl = live && (time % 1.1) < 0.12;
    for (const b of beacons) { b.material = fl ? beaconM : beaconOffM; b.scale.setScalar(fl ? 1.5 : 1); }
    for (const n of navs) n.material = live ? n.userData.on : navOff;
    const jl = S.jumpLight || 'off', blink = (time % 0.5) < 0.3;
    for (const j of jumpLights) { j.r.material.color.setHex(jl === 'red' ? 0xff2010 : 0x330000); j.g.material.color.setHex(jl === 'green' && blink ? 0x30ff40 : 0x003300); }
    for (const o of shell) o.visible = !inside;
  }
  animate({});
  return { group: g, shell, animate, parts: { props, flaps, ails, elevs, rudder: rudG, mainG, noseGear: noseG, ramp: rampG, cargoDoor: doorUG, paraDoors, beacons, jumpLights, stowSeats } };
}
