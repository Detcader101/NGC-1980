// M60A3 TTS exterior model (and the shared running-gear kit the M113 uses): real dimensions, house style (flat-shaded
// Lambert, no image textures, small details as geometry), 1980 US Army MERDC camouflage painted per face, dust and mud
// by height, stencilled markings as canvas decals. Every moving part animates from the sim state: roadwheels ride their
// torsion arms with the suspension travel and spin with the track, the sprocket and idler turn, the track links run
// round the real belt (6 roadwheels, 3 support rollers, idler, sprocket; links instanced), turret, gun (recoil),
// cupola and its .50, hatches, the TTS armoured doors, the xenon searchlight.
//
// Frame: the hull frame of trackfm (origin on the ground at static ride, x right, y up, z aft; forward is -z).
import * as THREE from 'three';
import { M60A3 } from './m60a3.js';
import { pbr, decal as rkDecal, DETAIL } from '../../renderkit/gamemats.js';   // RENDERKIT surface
import { buildM85, buildCoaxPort } from './mggeo.js';
import { loftGeo, lathe, rbox, tube, paintVerts, mergeIndexed, stationList, pl, smooth01, track } from './armorloft.js';   // ngc/look-armor shape pass: smooth lofts

const V3 = (x = 0, y = 0, z = 0) => new THREE.Vector3(x, y, z);
const TAU = Math.PI * 2;

// ---------------------------------------------------------------------------------------------------- paint
// MERDC (1975-85) "Summer Verdant": forest green, field drab, sand, black blotches. A deterministic 3-D value noise
// picks the colour of each face from its centroid (the pattern wraps over edges like brushed paint). Dust settles on
// the lower hull and the horizontal surfaces; mud on the running gear.
export const MERDC = { green: 0x56653f, drab: 0x74603f, sand: 0xb3a171, black: 0x2c2b26 };
const hash = (x, y, z) => { let h = Math.sin(x * 127.1 + y * 311.7 + z * 74.7) * 43758.5453; return h - Math.floor(h); };
function vnoise(x, y, z) {
  const xi = Math.floor(x), yi = Math.floor(y), zi = Math.floor(z), xf = x - xi, yf = y - yi, zf = z - zi;
  const s = t => t * t * (3 - 2 * t), u = s(xf), v = s(yf), w = s(zf);
  const L = (a, b, t) => a + (b - a) * t;
  return L(L(L(hash(xi, yi, zi), hash(xi + 1, yi, zi), u), L(hash(xi, yi + 1, zi), hash(xi + 1, yi + 1, zi), u), v),
    L(L(hash(xi, yi, zi + 1), hash(xi + 1, yi, zi + 1), u), L(hash(xi, yi + 1, zi + 1), hash(xi + 1, yi + 1, zi + 1), u), v), w);
}
export function camoColor(x, y, z, seed = 0, out = new THREE.Color()) {
  const n = vnoise(x * 0.9 + seed, y * 0.9, z * 0.9) * 0.65 + vnoise(x * 2.1, y * 2.1 + seed, z * 2.1) * 0.35;
  const m = vnoise(x * 1.3 + 40 + seed, y * 1.3, z * 1.3 + 9);
  let c = n < 0.38 ? MERDC.green : n < 0.56 ? MERDC.drab : n < 0.7 ? MERDC.green : MERDC.sand;
  if (m > 0.78 && n > 0.45) c = MERDC.black;
  return out.setHex(c);
}
const DUST = new THREE.Color(0x8a7a5c), MUD = new THREE.Color(0x4a3d2c), _c = new THREE.Color(), _n = new THREE.Vector3();
// give every face of a (non-indexed) geometry a colour: fn(centroid, normal) -> THREE.Color
export function paintFaces(geo, fn) {
  if (geo.index) geo = geo.toNonIndexed();
  const p = geo.attributes.position, n = p.count, col = new Float32Array(n * 3), a = V3(), b = V3(), c = V3(), ctr = V3();
  for (let i = 0; i < n; i += 3) {
    a.fromBufferAttribute(p, i); b.fromBufferAttribute(p, i + 1); c.fromBufferAttribute(p, i + 2);
    ctr.copy(a).add(b).add(c).multiplyScalar(1 / 3);
    _n.subVectors(c, b).cross(V3().subVectors(a, b)).normalize();
    const k = fn(ctr, _n);
    for (let j = 0; j < 3; j++) { col[(i + j) * 3] = k.r; col[(i + j) * 3 + 1] = k.g; col[(i + j) * 3 + 2] = k.b; }
  }
  geo.setAttribute('color', new THREE.BufferAttribute(col, 3));
  return geo;
}
// camouflage + weathering, evaluated in a reference frame (hull frame) so the pattern is continuous across parts
export function weathered(seed = 0, worldOf = null, dirt = 1) {
  const w = V3();
  return (ctr, nrm) => {
    if (worldOf) worldOf(w.copy(ctr)); else w.copy(ctr);
    camoColor(w.x, w.y, w.z, seed, _c);
    const low = THREE.MathUtils.clamp(1 - (w.y - 0.3) / 0.9, 0, 1) * 0.75 * dirt;   // splashed mud low down
    const top = Math.max(0, nrm.y) * 0.28 * dirt;                                     // dust on horizontal surfaces
    const spot = vnoise(w.x * 6, w.y * 6, w.z * 6) * 0.18;                              // chipped / scuffed paint
    _c.lerp(MUD, Math.min(0.8, low * (0.6 + spot)));
    _c.lerp(DUST, top + spot * 0.4);
    return _c;
  };
}

// ---------------------------------------------------------------------------------------------------- geometry kit
const box = (w, h, d, x = 0, y = 0, z = 0) => new THREE.BoxGeometry(w, h, d).translate(x, y, z);
// a part with a thermal signature (userData.heat 0..1, read by the TTS view): exhaust grilles, engine deck
export const hot = (parent, mesh, heat = 0.9) => { mesh.userData.heat = heat; parent.add(mesh); return mesh; };
const cylX = (r, len, seg = 12, x = 0, y = 0, z = 0, r2 = r) => new THREE.CylinderGeometry(r2, r, len, seg).rotateZ(Math.PI / 2).translate(x, y, z);   // axis along x (r at -x)
const cylY = (r, h, seg = 12, x = 0, y = 0, z = 0, r2 = r) => new THREE.CylinderGeometry(r2, r, h, seg).translate(x, y, z);
const cylZ = (r, len, seg = 12, x = 0, y = 0, z = 0, r2 = r) => new THREE.CylinderGeometry(r2, r, len, seg).rotateX(Math.PI / 2).translate(x, y, z);   // r at -z... (CylinderGeometry top = +y -> after rotateX(+90) top -> +z)
export function merge(geos) {
  const pos = [], nor = [], col = [];
  let hasCol = geos.some(g => g.attributes.color);
  for (let g of geos) {
    g = g.index ? g.toNonIndexed() : g;
    if (!g.attributes.normal) g.computeVertexNormals();
    pos.push(...g.attributes.position.array); nor.push(...g.attributes.normal.array);
    if (hasCol) { if (g.attributes.color) col.push(...g.attributes.color.array); else for (let i = 0; i < g.attributes.position.count; i++) col.push(1, 1, 1); }
  }
  const g = new THREE.BufferGeometry(); g.setAttribute('position', new THREE.Float32BufferAttribute(pos, 3)); g.setAttribute('normal', new THREE.Float32BufferAttribute(nor, 3));
  if (hasCol) g.setAttribute('color', new THREE.Float32BufferAttribute(col, 3));
  return g;
}
// loft through rings (each ring = closed list of [x, y] at a z), mirrored half-rings given from top centre to bottom
// centre with x >= 0. Caps on both ends. Returns a non-indexed geometry with flat normals.
export function loftHalfRings(stations) {
  const rings = stations.map(([z, half]) => {
    const full = half.map(([x, y]) => [x, y, z]);
    for (let i = half.length - 2; i >= 1; i--) full.push([-half[i][0], half[i][1], z]);
    return full;
  });
  const pos = [], tri = (a, b, c) => pos.push(...a, ...b, ...c);
  const n = rings[0].length;
  for (let r = 0; r < rings.length - 1; r++) for (let k = 0; k < n; k++) {
    const a = rings[r][k], b = rings[r][(k + 1) % n], c = rings[r + 1][(k + 1) % n], d = rings[r + 1][k];
    tri(a, c, b); tri(a, d, c);
  }
  const cap = (R, flip) => { const c = R.reduce((s, p) => [s[0] + p[0] / R.length, s[1] + p[1] / R.length, s[2] + p[2] / R.length], [0, 0, 0]); for (let k = 0; k < n; k++) flip ? tri(R[k], R[(k + 1) % n], c) : tri(R[(k + 1) % n], R[k], c); };
  cap(rings[0], true); cap(rings[rings.length - 1], false);
  const g = new THREE.BufferGeometry(); g.setAttribute('position', new THREE.Float32BufferAttribute(pos, 3));
  fixWinding(g); g.computeVertexNormals(); return g;
}
// make a closed soup outward-facing (signed volume > 0)
function fixWinding(g) {
  const p = g.attributes.position.array; let vol = 0;
  for (let i = 0; i < p.length; i += 9) vol += p[i] * (p[i + 4] * p[i + 8] - p[i + 5] * p[i + 7]) - p[i + 1] * (p[i + 3] * p[i + 8] - p[i + 5] * p[i + 6]) + p[i + 2] * (p[i + 3] * p[i + 7] - p[i + 4] * p[i + 6]);
  if (vol < 0) for (let i = 0; i < p.length; i += 9) for (let k = 0; k < 3; k++) { const t = p[i + 3 + k]; p[i + 3 + k] = p[i + 6 + k]; p[i + 6 + k] = t; }
}
// a rod (thin box) between two points
export function rodGeo(a, b, w, h = w) {
  const d = V3().subVectors(b, a), g = new THREE.BoxGeometry(w, h, d.length());
  const m = new THREE.Matrix4().compose(V3().addVectors(a, b).multiplyScalar(0.5), new THREE.Quaternion().setFromUnitVectors(V3(0, 0, 1), d.normalize()), V3(1, 1, 1));
  return g.applyMatrix4(m);
}
// RENDERKIT surface: LM(colour, opts, role) is the same Lambert with ?rk=0, else a RenderKit role material; the paint
// (vertex colours carry the camouflage and baked mud) is painted armour with dust and chipped-to-steel wear on top
export const LM = (color, o, rk) => pbr(() => new THREE.MeshLambertMaterial({ ...(color !== undefined ? { color } : {}), flatShading: false, ...o }), color, { flatShading: false, ...o, rk });   // (smooth: the lofted and turned parts carry their own normals; plain boxes stay flat by their face normals)
export const MAT = {
  paint: () => LM(undefined, { vertexColors: true }, { role: 'armor', detail: DETAIL.armor }),
  steel: () => LM(0x3c3a36, {}, 'grimy'),
  bright: () => LM(0x6d6a62, {}, 'metal'),    // worn track guides / pins
  rubber: () => LM(0x1d1c1a, {}, 'rubber'),
  glass: () => LM(0x1f3a3e, { emissive: 0x0a1a1c }, 'lamp'),
  canvas: () => LM(0x5b5a3e, {}, 'fabric'),
  black: () => LM(0x141412, {}, 'dark'),
  red: () => LM(0x8a1a12, { emissive: 0x200404 }, 'lamp'),
  amber: () => LM(0xc08a2a, { emissive: 0x2a1a04 }, 'lamp'),
  lamp: () => LM(0xd8d8cc, { emissive: 0x000000 }, 'lamp'),
  mud: () => LM(0x4a3f30, {}, 'concrete'),
};

// ---------------------------------------------------------------------------------------------------- running gear
// One road wheel disc turned from its section (axis +y, the hub face at +y): rubber tyre with rounded shoulders, the
// steel disc dished in from the rim to a raised hub, the hub cap and a bolt circle (ngc/look-armor shape pass: MS52223
// draws a 10-bolt hub inside the rim on every roadwheel; the Reforger '82 photo shows the dish and the cap)
function wheelDisc(r, w, holes = 10, segs = 24) {
  const h = w / 2, k = Math.min(1, r / 0.33);   // (hub cap heights scale down on the small support rollers)
  const tyre = lathe([[r * 0.80, -h, 1], [r * 0.955, -h], [r, -h + w * 0.16], [r, h - w * 0.16], [r * 0.955, h], [r * 0.80, h, 1]], segs);
  const disc = lathe([[0, -h + 0.006], [r * 0.81, -h + 0.006, 1], [r * 0.81, h - 0.004, 1], [r * 0.77, h + 0.004], [r * 0.70, h - 0.004],
    [r * 0.45, h - w * 0.28], [r * 0.36, h - w * 0.26, 1], [r * 0.33, h + 0.006 * k], [r * 0.30, h + 0.012 * k, 1], [r * 0.19, h + 0.016 * k, 1], [r * 0.175, h + 0.035 * k], [r * 0.12, h + 0.05 * k], [0, h + 0.054 * k]], segs);
  const bolts = [];
  for (let q = 0; q < holes; q++) { const a = q / holes * TAU; bolts.push(new THREE.CylinderGeometry(r * 0.032, r * 0.036, 0.024 * k, 6).translate(Math.sin(a) * r * 0.245, h + 0.018 * k, Math.cos(a) * r * 0.245)); }
  return { tyre, disc: mergeIndexed([disc, ...bolts]) };
}
// dual roadwheel with rubber tyres (axis x), centred at 0: the two discs back to back, each hub facing out
export function roadwheelGeos(r, discW = 0.1, gap = 0.08, holes = 10) {
  const steel = [], rubber = [];
  for (const s of [-1, 1]) {
    const d = wheelDisc(r, discW, holes || 6, r > 0.25 ? 24 : 14), x = s * (gap / 2 + discW / 2), rot = g => g.rotateZ(-s * Math.PI / 2).translate(x, 0, 0);
    rubber.push(rot(d.tyre)); steel.push(rot(d.disc));
  }
  steel.push(new THREE.CylinderGeometry(r * 0.2, r * 0.2, gap + 0.02, 14).rotateZ(Math.PI / 2));   // spindle between the discs
  return { steel: mergeIndexed(steel), rubber: mergeIndexed(rubber) };
}
// sprocket: two toothed rings with rounded teeth (bevelled), the dished hub with its bolt circle (axis x)
export function sprocketGeo(rp, teeth, width = 0.26) {
  const g = [], rt = rp + 0.05, rr = rp - 0.035, P = (a, r) => [Math.cos(a) * r, Math.sin(a) * r];
  const ring = x => {
    const sh = new THREE.Shape(), da = TAU / teeth; let first = true;
    const add = (a, r) => { const [u, v] = P(a, r); if (first) { sh.moveTo(u, v); first = false; } else sh.lineTo(u, v); };
    for (let i = 0; i < teeth; i++) {
      const a0 = i * da, aL = a0 + da * 0.16, aR = a0 + da * 0.84, aM = a0 + da * 0.5;
      add(a0, rr); add(aL, rr);
      for (let k = 1; k <= 5; k++) { const t = k / 5; add(aL + (aM - aL) * t, rr + (rt - rr) * Math.sin(t * Math.PI / 2)); }    // flank up into the round tip
      for (let k = 1; k <= 5; k++) { const t = k / 5; add(aM + (aR - aM) * t, rr + (rt - rr) * Math.cos(t * Math.PI / 2)); }
    }
    const geo = new THREE.ExtrudeGeometry(sh, { depth: 0.024, bevelEnabled: true, bevelThickness: 0.008, bevelSize: 0.008, bevelSegments: 2, curveSegments: 2 });
    return geo.rotateY(Math.PI / 2).translate(x - 0.012, 0, 0);
  };
  g.push(ring(-width / 2 + 0.02), ring(width / 2 - 0.02));
  g.push(new THREE.CylinderGeometry(rp * 0.76, rp * 0.76, width - 0.03, 24).rotateZ(Math.PI / 2));
  for (const s of [-1, 1]) {
    const hub = lathe([[rp * 0.76, 0, 1], [rp * 0.7, 0.012], [rp * 0.5, 0.03], [rp * 0.44, 0.032, 1], [rp * 0.42, 0.06, 1], [rp * 0.2, 0.07], [0, 0.072]], 24);
    g.push(hub.rotateZ(-s * Math.PI / 2).translate(s * (width / 2 - 0.015), 0, 0));
    for (let k = 0; k < 8; k++) { const a = k / 8 * TAU; g.push(new THREE.CylinderGeometry(0.02, 0.022, 0.03, 6).rotateZ(Math.PI / 2).translate(s * (width / 2 + 0.05), Math.cos(a) * rp * 0.31, Math.sin(a) * rp * 0.31)); }
  }
  return mergeIndexed(g);
}
// track link (shoe) geometry: along the belt the link spans +-pitch/2 in z, the ground face at -y (outside), width w.
// 'pads': rubber road pads on the outside (T142); guides: a centre guide horn pair on the inside.
export function linkGeos(pitch, w, o = {}) {
  const t = o.t ?? 0.035, steel = [], rubber = [], bright = [];
  const L = pitch * 0.94;
  steel.push(box(w * 0.98, t, pitch * 0.9, 0, 0, 0));                               // shoe body (shoes nearly touch)
  for (const s of [-1, 1]) { bright.push(box(0.05, t * 1.3, pitch * 0.32, s * (w / 2 + 0.02), 0, pitch * 0.5)); }   // end connectors at the pin line
  bright.push(box(w * 0.94, t * 0.6, pitch * 0.18, 0, 0.004, pitch * 0.5));          // pin / bushing tube
  if (o.pads) for (const s of [-1, 1]) rubber.push(box(w * 0.42, 0.022, L * 0.64, s * w * 0.24, -t / 2 - 0.011, 0));
  else for (let k = -1; k <= 1; k++) steel.push(box(w * 0.96, 0.012, 0.02, 0, -t / 2 - 0.006, k * L * 0.26));   // grousers
  if (o.guide !== false) { bright.push(box(0.035, 0.085, L * 0.4, -0.025, t / 2 + 0.042, 0)); bright.push(box(0.035, 0.085, L * 0.4, 0.025, t / 2 + 0.042, 0)); }
  return { steel: merge(steel), rubber: rubber.length ? merge(rubber) : null, bright: merge(bright) };
}

// The track belt as a closed polyline (y, z) around circles traversed CLOCKWISE in the (z right, y up) view: from the
// front wheel over the top (support rollers front to back), round the rear wheel and back along the bottom (roadwheels
// rear to front). circles: [{ y, z, r, sag? }]: r includes half the track thickness (the belt's pitch line).
// Returns { pts: [[y, z, s]...], len } with s the arc length.
export function beltPath(circles, out = null, arcStep = 0.06) {
  const n = circles.length, pts = out || [];
  pts.length = 0;
  // external tangent points between circle i and i+1 (belt on the left of travel = outside for a clockwise loop)
  const tan = [];
  for (let i = 0; i < n; i++) {
    const A = circles[i], B = circles[(i + 1) % n];
    const dz = B.z - A.z, dy = B.y - A.y, L = Math.hypot(dz, dy), uz = dz / L, uy = dy / L;
    const s = (A.r - B.r) / L, c = Math.sqrt(Math.max(0, 1 - s * s));
    // left normal of (uz, uy) in (z, y) is (-uy, uz); rotate toward the direction by asin(s)
    const nz = -uy * c + uz * s, ny = uz * c + uy * s;
    tan.push({ a: [A.y + ny * A.r, A.z + nz * A.r], b: [B.y + ny * B.r, B.z + nz * B.r], ny, nz, sag: A.sag && B.sag ? Math.min(A.sag, B.sag) : 0 });
  }
  let s = 0, last = null;
  const push = (y, z) => { if (last) s += Math.hypot(y - last[0], z - last[1]); const p = [y, z, s]; pts.push(p); last = p; };
  for (let i = 0; i < n; i++) {
    const T = tan[i];
    // straight run (with a little sag on long unsupported top spans)
    const span = Math.hypot(T.b[0] - T.a[0], T.b[1] - T.a[1]);
    const sag = T.ny > 0.7 && span > 0.5 ? (T.sag || 0.03) * Math.min(1, span / 1.5) : 0;
    const k = sag ? 6 : 1;
    for (let j = 0; j <= k; j++) { const f = j / k; push(T.a[0] + (T.b[0] - T.a[0]) * f - sag * 4 * f * (1 - f), T.a[1] + (T.b[1] - T.a[1]) * f); }
    // arc round circle i+1 from this tangent's normal to the next tangent's normal (clockwise in z-y view)
    const C = circles[(i + 1) % n], N = tan[(i + 1) % n];
    const a0 = Math.atan2(T.ny, T.nz);
    let sweep = ((a0 - Math.atan2(N.ny, N.nz)) % TAU + TAU) % TAU;   // clockwise: decreasing angle
    // a support that sits a little below the line between its neighbours (the M60's third support roller under the rise
    // to the sprocket) turns the belt slightly counter-clockwise: the belt leaves it with a kink, it does not wrap it.
    // (It used to wrap the full 360 deg: the links ringed the roller like a second sprocket. ngc/look-armor)
    if (sweep > TAU - 0.6) sweep = 0;
    const a1 = a0 - sweep;
    const steps = Math.max(0, Math.ceil((a0 - a1) * C.r / arcStep));
    for (let j = 1; j < steps; j++) { const a = a0 + (a1 - a0) * j / steps; push(C.y + Math.sin(a) * C.r, C.z + Math.cos(a) * C.r); }
  }
  // close
  if (pts.length) { const f = pts[0]; s += Math.hypot(f[0] - last[0], f[1] - last[1]); }
  return { pts, len: s };
}
// sample the belt at arc length s (wrapped): position (y, z) and tangent (ty, tz)
export function beltAt(path, s, out) {
  const P = path.pts, L = path.len; s = ((s % L) + L) % L;
  let lo = 0, hi = P.length - 1;
  while (lo < hi) { const m = (lo + hi + 1) >> 1; if (P[m][2] <= s) lo = m; else hi = m - 1; }
  const a = P[lo], b = P[(lo + 1) % P.length], segL = (lo + 1 < P.length ? b[2] : L) - a[2];
  const f = segL > 1e-6 ? (s - a[2]) / segL : 0;
  out[0] = a[0] + (b[0] - a[0]) * f; out[1] = a[1] + (b[1] - a[1]) * f;
  const ty = b[0] - a[0], tz = b[1] - a[1], l = Math.hypot(ty, tz) || 1; out[2] = ty / l; out[3] = tz / l;
  return out;
}

// the torsion arm (unit length along z, stretched per frame) and the shock absorber (unit length along y): smooth
const ARM_GEO = new THREE.CylinderGeometry(0.045, 0.06, 1, 12).rotateX(Math.PI / 2).scale(1.25, 1, 1);
const SHOCK_GEO = lathe([[0, -0.5], [0.05, -0.5, 1], [0.05, 0.05, 1], [0.03, 0.06, 1], [0.03, 0.5, 1], [0, 0.5]], 12);
// A complete running-gear side: roadwheels on torsion arms, support rollers, idler, sprocket, shock absorbers and the
// instanced track. def: { x (track centre), wheels: [{ z, r }], hubY0 (static hub height), armLen, armUp (pivot above
// hub), armFwd (+1: pivot ahead of the wheel / trailing arm), rollers: [{ z, y, r }], idler: { z, y, r }, sprocket:
// { z, y, r, teeth }, track: { pitch, width, thick, pads }, shocks: [indices], hullX (inner pivot x) }
export function buildRunningGear(def, mats, side) {
  const g = new THREE.Group(); g.name = 'runningGear' + (side < 0 ? 'L' : 'R');
  const x = def.x, wheels = [], arms = [], shocks = [], housings = [];
  const rw = roadwheelGeos(def.wheels[0].r, def.discW ?? 0.11, def.discGap ?? 0.09);
  for (const w of def.wheels) {
    const piv = new THREE.Group(); piv.name = 'wheelPivot'; piv.position.set(x, def.hubY0, w.z);   // (names: renderkit/merge.js keeps every moving part a rigid frame)
    const spin = new THREE.Group(); spin.name = 'wheelSpin'; piv.add(spin);
    spin.add(new THREE.Mesh(rw.steel, mats.steelP), new THREE.Mesh(rw.rubber, mats.rubber));
    g.add(piv); wheels.push({ piv, spin, z: w.z, r: w.r });
    // torsion arm: from the hull pivot to the hub
    const arm = new THREE.Mesh(ARM_GEO, mats.steelP); arm.name = 'arm'; g.add(arm); arms.push(arm);
    // the roadwheel arm support housing bolted to the hull side: a flanged boss, its cap facing out (the round caps between
    // the roadwheels on MS52223 and the Reforger '82 photo), the tube running in to the lower hull
    const hx = x - side * 0.3, hy = def.hubY0 + def.armUp, hz = w.z + def.armFwd * def.armLen, hIn = def.housingIn ?? 0.2;
    housings.push(lathe([[0, -hIn], [0.075, -hIn, 1], [0.075, -0.02, 1], [0.12, -0.01], [0.12, 0.02, 1], [0.085, 0.03, 1], [0.085, 0.07, 1], [0.06, 0.085], [0, 0.088]], 18).rotateZ(-side * Math.PI / 2).translate(hx, hy, hz));
  }
  g.add(new THREE.Mesh(mergeIndexed(housings), mats.steelP));
  for (const i of def.shocks || []) {
    const sh = new THREE.Mesh(SHOCK_GEO, mats.steel); sh.name = 'shockStrut'; g.add(sh); shocks.push({ i, mesh: sh });
  }
  const rollers = [];
  const rr = def.rollers.length ? roadwheelGeos(def.rollers[0].r, 0.07, 0.07, 0) : null;
  for (const r of def.rollers) { const m = new THREE.Group(); m.name = 'roller'; m.position.set(x, r.y, r.z); m.add(new THREE.Mesh(rr.steel, mats.steelP), new THREE.Mesh(rr.rubber, mats.rubber)); g.add(m); rollers.push(m); }
  const idl = new THREE.Group(); idl.name = 'idler'; idl.position.set(x, def.idler.y, def.idler.z);
  const ig = roadwheelGeos(def.idler.r, 0.1, 0.09, 5); idl.add(new THREE.Mesh(ig.steel, mats.steelP), new THREE.Mesh(ig.rubber, mats.steel)); g.add(idl);
  const spr = new THREE.Group(); spr.name = 'sprocket'; spr.position.set(x, def.sprocket.y, def.sprocket.z);
  spr.add(new THREE.Mesh(sprocketGeo(def.sprocket.r, def.sprocket.teeth, def.track.width * 0.42), mats.steelP)); g.add(spr);
  // final drive housing
  g.add(new THREE.Mesh(cylX(def.sprocket.r * 0.5, 0.3, 10, x - side * (def.track.width * 0.25 + 0.15), def.sprocket.y, def.sprocket.z), mats.steelP));
  // track links
  const lk = linkGeos(def.track.pitch, def.track.width, { pads: def.track.pads, t: def.track.thick });
  const count = def.track.links;
  const parts = [[lk.steel, mats.trackSteel], [lk.bright, mats.bright]]; if (lk.rubber) parts.push([lk.rubber, mats.rubber]);
  // ngc/perf-render: a fixed sphere round the whole belt (the links stay on it) instead of frustumCulled = false, so a
  // tank behind the camera or outside a shadow box no longer draws its ~100 links x 3 parts
  const zs = [...def.wheels.map(w => w.z), def.sprocket.z, def.idler?.z ?? 0], z0 = Math.min(...zs), z1 = Math.max(...zs), beltS = new THREE.Sphere(V3(x, def.sprocket.y, (z0 + z1) / 2), (z1 - z0) / 2 + 1.5);
  const inst = parts.map(([geo, m]) => { const im = new THREE.InstancedMesh(geo, m, count); im.boundingSphere = beltS.clone(); g.add(im); return im; });
  const circles = [], path = { pts: [], len: 0 }, tmp = [0, 0, 0, 0], M4 = new THREE.Matrix4(), Q = new THREE.Quaternion(), P = V3(), S = V3(1, 1, 1), E = new THREE.Euler();
  const half = def.track.thick / 2;
  const state = { travel: def.wheels.map(() => 0), trackPos: 0, sink: 0 };
  function update(travel, trackPos) {
    // wheels on their arms: the hub moves up by the travel (arm swings about its pivot)
    for (let i = 0; i < wheels.length; i++) {
      const W = wheels[i], t = travel ? travel[i] : 0;
      const pivY = def.hubY0 + def.armUp, pivZ = W.z + def.armFwd * def.armLen;
      // arm length fixed: hub at (pivZ - armFwd * sqrt(L^2 - dy^2)) with dy = pivY - hubY
      const hubY = def.hubY0 + t, dy = pivY - hubY, L = Math.hypot(def.armLen, def.armUp), dz = Math.sqrt(Math.max(0.01, L * L - dy * dy));
      const hubZ = pivZ - def.armFwd * dz;
      W.piv.position.set(x, hubY, hubZ); W.hubZ = hubZ;
      W.spin.rotation.x = -trackPos / W.r;
      const a = V3(x - side * 0.12, hubY, hubZ), b = V3(x - side * 0.3, pivY, pivZ);
      const arm = arms[i], d = V3().subVectors(b, a); arm.position.addVectors(a, b).multiplyScalar(0.5); arm.scale.set(1, 1, d.length()); arm.quaternion.setFromUnitVectors(V3(0, 0, 1), d.normalize());
    }
    for (const s of shocks) { const W = wheels[s.i]; const a = V3(x - side * 0.25, W.piv.position.y + 0.05, W.hubZ + def.armFwd * 0.25), b = V3(x - side * 0.3, def.hubY0 + def.armUp + 0.35, W.hubZ + def.armFwd * 0.5); const d = V3().subVectors(b, a); s.mesh.position.addVectors(a, b).multiplyScalar(0.5); s.mesh.scale.set(1, d.length(), 1); s.mesh.quaternion.setFromUnitVectors(V3(0, 1, 0), d.normalize()); }
    for (const r of rollers) r.rotation.x = -trackPos / def.rollers[0].r;
    idl.rotation.x = -trackPos / def.idler.r; spr.rotation.x = -trackPos / def.sprocket.r;
    // belt round: front wheel (idler or sprocket), rollers front->back, rear wheel, roadwheels back->front
    circles.length = 0;
    const F = def.frontIsSprocket ? def.sprocket : def.idler, Rr = def.frontIsSprocket ? def.idler : def.sprocket;
    const rF = def.frontIsSprocket ? def.sprocket.r - 0.03 : def.idler.r, rR = def.frontIsSprocket ? def.idler.r : def.sprocket.r - 0.03;
    circles.push({ y: F.y, z: F.z, r: rF + half });
    for (const r of def.rollers) circles.push({ y: r.y, z: r.z, r: r.r + half, sag: 0.03 });
    if (!def.rollers.length) for (let i = 0; i < wheels.length; i++) { if (i === 0 || i === wheels.length - 1) continue; }   // no rollers: the belt sags on the wheel tops
    circles.push({ y: Rr.y, z: Rr.z, r: rR + half });
    for (let i = wheels.length - 1; i >= 0; i--) circles.push({ y: wheels[i].piv.position.y, z: wheels[i].hubZ, r: wheels[i].r + half });
    // M113 style (no rollers): add the wheel tops as supports for the top run
    if (!def.rollers.length) { const top = []; for (let i = 1; i < wheels.length - 1; i++) top.push({ y: wheels[i].piv.position.y, z: wheels[i].hubZ, r: wheels[i].r + half - 0.01, sag: 0.05 }); circles.splice(1, 0, ...top); }
    Object.assign(path, beltPath(circles, path.pts, 0.05));
    const n = count, pitch = path.len / n;
    for (let k = 0; k < n; k++) {
      beltAt(path, k * pitch - trackPos, tmp);
      // link frame: z along the tangent, y = outward normal (left of travel in the z-y view => (ty, tz) rotated)
      const ty = tmp[2], tz = tmp[3];
      // outward normal (left of travel) = (y: tz, z: -ty) -> link's -y must point outward: so local +y = (-tz, ty) inward
      P.set(x, tmp[0], tmp[1]);
      const ang = Math.atan2(-ty, tz);   // rotation about x taking +z to (ty, tz)
      E.set(ang, 0, 0); Q.setFromEuler(E);
      M4.compose(P, Q, S);
      for (const im of inst) im.setMatrixAt(k, M4);
    }
    for (const im of inst) im.instanceMatrix.needsUpdate = true;
  }
  update(null, 0);
  return { group: g, update, wheels, path, def, setTrack: on => { for (const im of inst) im.visible = on; } };
}

// ---------------------------------------------------------------------------------------------------- decals
function stencil(text, w = 256, h = 64, color = '#e8e4d4', font = 'bold 44px "Courier New", monospace') {
  const c = document.createElement('canvas'); c.width = w; c.height = h; const x = c.getContext('2d');
  x.font = font; x.textAlign = 'center'; x.textBaseline = 'middle'; x.fillStyle = color;
  // stencil bridges: draw then cut thin gaps
  x.fillText(text, w / 2, h / 2 + 2);
  x.globalCompositeOperation = 'destination-out'; x.fillRect(0, h / 2 - 1, w, 2);
  for (let i = 0; i < 400; i++) { x.globalAlpha = Math.random() * 0.5; x.fillRect(Math.random() * w, Math.random() * h, 2, 2); }   // worn
  const t = new THREE.CanvasTexture(c); t.colorSpace = THREE.SRGBColorSpace; return t;
}
function decal(tex, w, h, pos, rotY = 0, rotX = 0) {
  const m = new THREE.Mesh(new THREE.PlaneGeometry(w, h), rkDecal(() => new THREE.MeshLambertMaterial({ map: tex, transparent: true, depthWrite: false, polygonOffset: true, polygonOffsetFactor: -2 }), { map: tex }));   // RENDERKIT surface
  m.position.copy(pos); m.rotation.set(rotX, rotY, 0, 'YXZ'); return m;
}

// ---------------------------------------------------------------------------------------------------- the M60A3
// Blueprint (ngc/look-armor): MS52223(AT) sheet 1, TACOM military standard drawing 8736945 "Tank, Combat, Full Tracked:
// 105 mm Gun, M60A3 Passive" (26 Aug 1985, Distribution A; docs/ngc1980/reference/m60a3/), side and front views traced at
// 165.04 px/m (tools/blueprint/m60a3/: trace-side.json, trace-front.json). Hull frame z: the origin is midway between
// roadwheels 1 and 6. Every number in DWG carries its source: (L) a label on the drawing, (T) read off the traced line
// art, (S) a section shape the two views cannot fix (no top view on the drawing): from period photos, kept inside the
// traced outlines.
export const DWG = {
  HULL_FRONT: -3.443, HULL_REAR: 3.504,          // 273-1/2 in (L); track 261-5/8 in, 3-9/16 / 8-5/16 in overhangs (L)
  BELLY: 0.457,                                   // ground clearance 18 in (L)
  ROOF: 1.754,                                    // the turret datum line, 69-1/16 in (L)
  DECK: 1.80, DECK_REAR_TOP: 1.43,                // engine deck and the rear plate's top edge (T: side trace z 2.2-3.46)
  NOSE_Y: 1.10, GLACIS_DEG: 65,                   // the cast nose; upper glacis 65 deg from vertical (S, Hunnicutt via AFVDB)
  SPONSON_Y: 1.53, HULL_HW: 1.45, LOWER_HW: 1.10, // sponson floor over the track top run (rollers 1.24 + r 0.15 + 0.12 track, T); hull sides (S); lower hull = track inner edge (L 115 - 28)
  FENDER_Y: 1.545, FENDER_HW: 1.816,              // fender top 1.57 (T side trace z -3.34..-2.54), out to the track's outer edge (143 in, L)
  BOX_TOP_F: 1.70, BOX_TOP_R: 1.84,               // the fender stowage boxes: front pair, rear (T)
  HEADLIGHT: [0.82, 1.44],                        // front view headlight clusters: x, y (T)
  DRIVER_HATCH_Z: -1.86,
  IDLER_Y: 1.013,                                 // the drawn idler hub (T); the sim's contact circle is M60A3.TRACK.FRONT
};
export const TANK = {
  RING: M60A3.TURRET.RING, TRUNNION: M60A3.TURRET.TRUNNION, MUZZLE_FWD: M60A3.TURRET.MUZZLE_FWD,
  // crew eye points (hull frame / turret frame) for the interiors and cameras: the commander under the M19 cupola
  // (21-3/4 in right of the centre line, 25 in aft of the turret centre: L), the driver under his hatch
  DRIVER_EYE: [0, 1.60, -1.95], GUNNER_EYE_T: [0.56, 0.58, -0.40], COMMANDER_EYE_T: [0.552, 1.08, 0.635],
};
// a decal laid on a surface point (p) facing along its normal (n), upright
function decalOn(tex, w, h, p, n, lift = 0.006) {
  const m = decal(tex, w, h, V3().copy(p).addScaledVector(n, lift)); m.lookAt(V3().copy(m.position).add(n)); return m;
}
// a point on a lofted surface (armorloft.loftGeo's userData.surface) at station z: by half-width x on the top or bottom
// half, or by height y on one side. Returns { p, n } (Vector3s, the loft's frame)
function surfAtX(S, z, x, top = true) { const ph = S.xToPhi(z, Math.abs(x), top, x < 0 ? -1 : 1), o = S.at(z, ph, {}), q = S.normal(z, ph, {}); return { p: V3(o.x, o.y, o.z), n: V3(q.x, q.y, q.z) }; }
function surfAtY(S, z, y, side = 1) { const ph = S.yToPhi(z, y, side), o = S.at(z, ph, {}), q = S.normal(z, ph, {}); return { p: V3(o.x, o.y, o.z), n: V3(q.x, q.y, q.z) }; }
// put a geometry on a matrix (position + Euler) and return it (to merge many small parts into one draw)
/** @param {THREE.BufferGeometry} g @param {THREE.EulerOrder} [order] */
const placed = (g, x, y, z, rx = 0, ry = 0, rz = 0, order = 'XYZ') => g.applyMatrix4(new THREE.Matrix4().compose(V3(x, y, z), new THREE.Quaternion().setFromEuler(new THREE.Euler(rx, ry, rz, order)), V3(1, 1, 1)));
// a turned part about the z axis (+y of the lathe -> -z: forward), e.g. the gun tube, a lens bezel
const latheZ = (prof, segs) => lathe(prof, segs).rotateX(-Math.PI / 2);

export function buildM60A3Mesh(opts = {}) {
  const T = M60A3.TRACK, seed = opts.seed ?? 3.7, dirt = opts.dirt ?? 1;
  const root = new THREE.Group(); root.name = 'M60A3';
  const paintM = MAT.paint(), steel = MAT.steel(), bright = MAT.bright(), rubber = MAT.rubber(), glass = MAT.glass(), canvas = MAT.canvas(), black = MAT.black();
  const steelP = LM(0x4c4a3c, {}, 'armor');   // painted running gear, muddy
  const trackSteel = LM(0x34302a, {}, 'grimy');
  const W = weathered(seed, null, dirt);
  const P = geo => paintVerts(geo, W);
  const hull = new THREE.Group(); hull.name = 'hull'; root.add(hull);
  const shell = [], glassIn = [];   // exterior shell; vision-device glass hidden when a crewman looks out through it
  const D = DWG, F = D.HULL_FRONT, R = D.HULL_REAR, SP = D.SPONSON_Y;
  // ---- hull body (ngc/look-armor shape pass): two smooth superellipse lofts instead of polyline rings.
  // (A) the cast lower hull between the tracks, the M48 / M60 "boat": its floor is a bowl across the width (MS52223 front
  //     view: 18 in clearance at the centre rising to the track's inner edge), the bow rounded in plan and section, the
  //     upper glacis rolling over the nose into the lower front plate; its top follows the hull's top line wherever that
  //     dips below the sponsons (the nose ahead of z -2.52, the rear plate behind 3.39) and hides under (B) elsewhere.
  // (B) the upper hull out over the tracks: flat sponson floor at 1.53, the 65 deg glacis, roof (the 69-1/16 in datum),
  //     engine deck and rear slope, top edges rounded; it starts and ends as a wedge where the top line meets the floor.
  const tg = Math.tan(D.GLACIS_DEG * Math.PI / 180), glacisTopZ = F + (D.ROOF - D.NOSE_Y) * tg;   // the glacis meets the roof at -2.04
  const glacisY = z => Math.min(D.ROOF, D.NOSE_Y + (z - F) / tg);
  const topPL = pl([[F, D.NOSE_Y], [glacisTopZ, D.ROOF], [1.30, D.ROOF], [1.45, D.DECK], [2.70, D.DECK], [3.05, 1.78], [3.30, 1.62], [R, D.DECK_REAR_TOP]]);
  const topY = z => { let s = 0; for (const d of [-0.05, -0.025, 0, 0.025, 0.05]) s += topPL(Math.min(R, Math.max(F, z + d))); return s / 5; };   // cast edges: the kinks rounded over ~5 cm
  const noseK = z => 0.045 * Math.max(0, 1 - (z - F) / 0.07) ** 2;   // the nose edge rounded in the side view
  const lowerPL = pl([[F, 0.98], [F + 0.747, D.BELLY], [2.45, D.BELLY], [2.70, 0.50], [3.05, 0.62], [3.30, 0.82], [R, 1.0]]);   // lower front plate at 35 deg, belly, rear (T)
  const aT = z => { const t = topY(z); return Math.min(t - 0.015 * smooth01(SP - 0.06, SP, t), 1.62) - noseK(z); };
  const aB = z => lowerPL(z) + noseK(z);
  const aW = pl([[F, 0.80], [F + 0.06, 0.92], [F + 0.15, 1.0], [F + 0.3, 1.045], [F + 0.5, 1.06], [R - 0.3, 1.06], [R - 0.08, 1.02], [R, 0.97]]);
  // the bow is the deep bowl of the front view's arc (widest line 1.10, nB 2.2); behind it the drawing's floor lines run
  // from the 18 in centre out to the tracks' inner edges at 0.55 m (front view, under the arc): a flat floor with rounded
  // chines (widest line 0.75, nB 4), the hull side vertical above it where the arm housings bolt on
  const aYm = pl([[F, 1.10], [F + 0.75, 1.10], [F + 1.5, 0.75], [R - 0.7, 0.75], [R - 0.2, 0.95], [R, 1.05]]);
  const aNT = pl([[F, 3], [F + 0.5, 5], [F + 1.2, 10], [R - 0.5, 10], [R, 6]]), aNB = pl([[F, 2.0], [F + 0.75, 2.2], [F + 1.5, 4], [R - 0.7, 4], [R, 2.6]]);
  const zsA = stationList([[F, F + 0.3, 0.02], [F + 0.3, F + 1.4, 0.06], [F + 1.4, 2.4, 0.2], [2.4, R, 0.05]], [glacisTopZ, F + 0.747]);
  const hullA = loftGeo(z => { const t = aT(z), b = aB(z); return { T: t, B: b, W: aW(z), ym: Math.min(aYm(z), b + 0.55 * (t - b)), nT: aNT(z), nB: aNB(z) }; }, zsA, { n: 44 });
  const SA = hullA.userData.surface;
  const zB0 = F + (SP + 0.004 - D.NOSE_Y) * tg, zB1 = 3.39, bNT = pl([[zB0, 5], [glacisTopZ + 0.15, 20], [3.0, 20], [zB1, 8]]);
  const zsB = stationList([[zB0, glacisTopZ + 0.12, 0.03], [glacisTopZ + 0.12, 1.2, 0.25], [1.2, 1.6, 0.04], [1.6, 2.9, 0.2], [2.9, zB1, 0.04]]);
  const hullB = loftGeo(z => { const t = Math.max(SP + 0.003, topY(z)); return { T: t, B: SP, W: D.HULL_HW, ym: Math.min(SP + 0.02, (SP + t) / 2), nT: bNT(z), nB: 12 }; }, zsB, { n: 48 });
  const parts = [P(hullA), P(hullB)];
  // fenders over the tracks: the level run (1.545, side trace), the wider front section over the idler ahead of the
  // sponsons, its end plate down over the track, the turned-down outer lip, the rear mud flaps
  const fw = D.FENDER_HW - D.HULL_HW + 0.02, fx = D.HULL_HW + fw / 2 - 0.02, fz0 = zB0 + 0.05, fz1 = R - 0.25;
  for (const s of [-1, 1]) {
    parts.push(P(rbox(fw, 0.025, fz1 - fz0, 0.008).translate(s * fx, D.FENDER_Y, (fz0 + fz1) / 2)));
    const fwF = D.FENDER_HW - 1.04; parts.push(P(rbox(fwF, 0.025, fz0 - F - 0.03, 0.008).translate(s * (1.04 + fwF / 2), D.FENDER_Y, (fz0 + F + 0.03) / 2)));
    parts.push(P(placed(rbox(fwF, 0.36, 0.03, 0.01), s * (1.04 + fwF / 2), D.FENDER_Y - 0.17, F + 0.06, 0.2)));   // the end plate down over the track, its foot forward (DF-ST-83-05566; MS52223 draws it to 1.6 m at the nose)
    parts.push(P(rbox(0.02, 0.22, fz0 - F - 0.05, 0.006).translate(s * 1.05, D.FENDER_Y - 0.12, (fz0 + F + 0.05) / 2)));   // the front fender's inboard flange down to the track (MS52223 side view: no daylight between the fender and the track over the idler)
    parts.push(P(rbox(0.035, 0.11, fz1 - F - 0.03, 0.01).translate(s * (D.FENDER_HW - 0.017), D.FENDER_Y - 0.04, (fz1 + F + 0.03) / 2)));
    parts.push(P(rbox(0.36, 0.3, 0.015, 0.006).translate(s * 1.63, D.FENDER_Y - 0.17, R - 0.2)));
    // fender stowage boxes with lids and hasps: two forward of the turret (lower), three aft beside the engine deck
    for (const [z0, z1, top] of [[-2.48, -1.98, D.BOX_TOP_F], [-1.9, -1.38, D.BOX_TOP_F], [1.40, 2.05, D.BOX_TOP_R], [2.12, 2.72, D.BOX_TOP_R], [2.80, 3.12, D.BOX_TOP_R - 0.04]]) {
      const h = top - D.FENDER_Y - 0.04, zc = (z0 + z1) / 2;
      parts.push(P(rbox(0.38, h, z1 - z0, 0.025).translate(s * 1.62, D.FENDER_Y + 0.012 + h / 2, zc)));   // (0.38 wide: they sit against the hull side)
      parts.push(P(rbox(0.40, 0.03, z1 - z0 + 0.02, 0.012).translate(s * 1.62, top - 0.01, zc)));
      for (const dz of [-0.15, 0.15]) parts.push(P(rbox(0.012, 0.07, 0.05, 0.005).translate(s * 1.825, top - 0.05, zc + dz * (z1 - z0))));   // hasps on the outer face
    }
    // headlight clusters on the glacis corners (front view x 0.82, y 1.44): the housing, two lamps, the bent brush guard
    const [hx, hy] = D.HEADLIGHT, hz = F + (hy - D.NOSE_Y) * tg - 0.06;
    parts.push(P(rbox(0.3, 0.2, 0.18, 0.04).translate(s * hx, hy, hz)));
    hull.add(new THREE.Mesh(latheZ([[0, 0], [0.07, 0, 1], [0.07, 0.03], [0.06, 0.04], [0, 0.042]], 16).translate(s * (hx - 0.07), hy + 0.03, hz - 0.08), glass));
    hull.add(new THREE.Mesh(rbox(0.06, 0.05, 0.02, 0.008).translate(s * (hx + 0.08), hy - 0.04, hz - 0.095), MAT.amber()));
    const gA = V3(s * (hx - 0.17), hy - 0.12, hz - 0.08), gB = V3(s * (hx - 0.17), hy + 0.12, hz - 0.11), gC = V3(s * (hx - 0.12), hy + 0.17, hz - 0.12), gD = V3(s * (hx + 0.12), hy + 0.17, hz - 0.12), gE = V3(s * (hx + 0.17), hy + 0.12, hz - 0.11), gF = V3(s * (hx + 0.17), hy - 0.12, hz - 0.08);
    for (const [a, b] of [[gA, gB], [gB, gC], [gC, gD], [gD, gE], [gE, gF]]) parts.push(P(tube(a, b, 0.014, 0.014, 8)));
    // tow hooks on the nose (the lower front plate) and the rear: a clevis with its pin
    const tw = surfAtX(SA, F + 0.16, s * 0.72, false);
    hull.add(new THREE.Mesh(rbox(0.09, 0.15, 0.16, 0.03).translate(tw.p.x, tw.p.y - 0.02, tw.p.z - 0.04), steelP));
    hull.add(new THREE.Mesh(rbox(0.09, 0.16, 0.14, 0.03).translate(s * 0.78, 1.12, R + 0.04), steelP));
    // rear: tail light clusters on the rear plate's top corners
    hull.add(new THREE.Mesh(rbox(0.14, 0.12, 0.05, 0.012).translate(s * 0.82, D.DECK_REAR_TOP - 0.05, R + 0.015), MAT.red()));
  }
  // exhaust grilles over the rear deck sides and the engine deck grille doors: one heat mesh each (the TTS view)
  { const ex = [], gd = [];
    for (const s of [-1, 1]) for (let k = 0; k < 6; k++) ex.push(rbox(0.42, 0.02, 0.03, 0.006).translate(s * 1.0, D.DECK + 0.006, 2.25 + k * 0.12));
    for (let k = 0; k < 9; k++) gd.push(rbox(1.05, 0.02, 0.04, 0.007).translate(0, D.DECK + 0.046, 1.55 + k * 0.13));
    hot(hull, new THREE.Mesh(mergeIndexed(ex), black), 1); hot(hull, new THREE.Mesh(mergeIndexed(gd), black), 0.85); }
  parts.push(P(rbox(1.2, 0.04, 1.25, 0.015).translate(0, D.DECK + 0.02, 2.1)));
  // driver's hatch with three M27 periscopes, just aft of the glacis: the coaming ring and the domed hatch
  const dh = new THREE.Group(); dh.position.set(0, D.ROOF - 0.02, D.DRIVER_HATCH_Z); hull.add(dh);
  dh.add(new THREE.Mesh(P(lathe([[0.25, 0.0], [0.33, 0.0, 1], [0.335, 0.03], [0.32, 0.05, 1], [0.25, 0.05, 1], [0.25, 0.0]], 28)), paintM));   // (low: MS52223 shows daylight between the hull roof and the gun shield here)
  for (const a of [-0.45, 0, 0.45]) { const pe = new THREE.Mesh(rbox(0.16, 0.09, 0.07, 0.015), glass); pe.position.set(Math.sin(a) * 0.22, 0.035, -Math.cos(a) * 0.22); pe.rotation.y = -a; dh.add(pe); glassIn.push(pe); }
  const dHatch = new THREE.Group(); dHatch.position.set(0, 0.03, 0.0); dh.add(dHatch); dHatch.add(new THREE.Mesh(P(lathe([[0, 0], [0.27, 0, 1], [0.27, 0.02], [0.22, 0.035], [0, 0.04]], 28)), paintM)); dHatch.name = 'driverHatch';
  // rear plate details: infantry phone box, towing pintle, tow cable (coiled)
  parts.push(P(rbox(0.28, 0.3, 0.12, 0.02).translate(0.62, 1.22, R + 0.05)));
  hull.add(new THREE.Mesh(rbox(0.12, 0.12, 0.2, 0.03).translate(0, 1.05, R + 0.08), steelP));
  { const tc = []; for (let k = 0; k < 5; k++) tc.push(new THREE.TorusGeometry(0.2 - k * 0.012, 0.018, 6, 20).translate(0, 1.28, R + 0.03 + k * 0.012)); hull.add(new THREE.Mesh(mergeIndexed(tc), steel)); }   // (coiled flat against the rear plate)
  // (no jerry cans on the rear plate: MS52223 draws a clean rear, as the TM does for the M113A2)
  // spare track blocks on the glacis (a common field fit)
  hull.add(new THREE.Mesh(mergeIndexed([0, 1, 2].map(k => { const zz = F + 0.35 + k * 0.17; return placed(rbox(0.7, 0.05, 0.16, 0.012), 0, glacisY(zz) + 0.03, zz, -(Math.PI / 2 - D.GLACIS_DEG * Math.PI / 180)); })), trackSteel));
  const hullMesh = new THREE.Mesh(mergeIndexed(parts), paintM); hullMesh.name = 'hullShell'; hull.add(hullMesh); shell.push(hullMesh);
  // markings (AR 750-58 / TB 43-0209, 1980): bumper codes on the lower front plate (unit left, vehicle right), the
  // registration number on the glacis (subdued black over MERDC), the yellow bridge classification disc (MLC 60) on the
  // right headlight guard, the rear bumper codes
  const gRot = -(Math.PI / 2 - D.GLACIS_DEG * Math.PI / 180);
  { const a = surfAtX(SA, F + 0.13, -0.52, false), b = surfAtX(SA, F + 0.13, 0.55, false);
    hull.add(decalOn(stencil('3-64AR', 256, 64), 0.5, 0.125, a.p, a.n), decalOn(stencil('B-21', 256, 64), 0.42, 0.105, b.p, b.n)); }
  hull.add(decal(stencil('U.S.ARMY  9A1274', 512, 64, '#1c1c18'), 0.9, 0.11, V3(0, glacisY(F + 0.95) + 0.012, F + 0.95), Math.PI, gRot));
  { const c = document.createElement('canvas'); c.width = c.height = 64; const x = c.getContext('2d'); x.fillStyle = '#d8b21c'; x.beginPath(); x.arc(32, 32, 30, 0, TAU); x.fill(); x.strokeStyle = '#111'; x.lineWidth = 3; x.stroke();
    x.fillStyle = '#111'; x.font = 'bold 30px Arial'; x.textAlign = 'center'; x.textBaseline = 'middle'; x.fillText('60', 32, 34);
    const t = new THREE.CanvasTexture(c); t.colorSpace = THREE.SRGBColorSpace; const [hx, hy] = D.HEADLIGHT; hull.add(decal(t, 0.2, 0.2, V3(hx, hy + 0.2, F + (hy - D.NOSE_Y) * tg - 0.2), Math.PI, 0)); }
  hull.add(decal(stencil('3-64AR  B-21', 512, 64), 0.9, 0.11, V3(0, 1.12, R + 0.005), 0, 0));
  // ---- running gear (both sides)
  const gearDef = s => ({
    x: s * T.GAUGE / 2, wheels: T.WHEELS.map(z => ({ z, r: T.WHEEL_R })), hubY0: T.WHEEL_R + T.THICK, armLen: 0.48, armUp: 0.14, armFwd: -1, housingIn: 0.16,
    rollers: T.RETURN.map(r => ({ z: r.z, y: r.y, r: 0.15 })), idler: { ...T.FRONT, y: DWG.IDLER_Y }, sprocket: T.REAR, frontIsSprocket: false,
    track: { pitch: T.PITCH, width: T.WIDTH, thick: T.THICK - 0.022, pads: true, links: T.SHOES }, shocks: [0, 1, 5], discW: 0.12, discGap: 0.1,   // 80 shoes (AFVDB): the belt round the traced idler and sprocket is 14.3-14.5 m (the 15.5 m measured before was the extra 360 deg wrap round the third support roller); the 22 mm rubber pads bring the ground face to T.THICK (4-5/8 in, MS52223)
  });
  const mats = { steelP, steel, rubber, trackSteel, bright };
  const gear = [-1, 1].map(s => { const rg = buildRunningGear(gearDef(s), mats, s); hull.add(rg.group); return rg; });
  // ---- turret (frame: ring centre)
  const turret = new THREE.Group(); turret.name = 'turret'; turret.position.set(...TANK.RING); hull.add(turret);
  const toHull = v => v.set(v.x + TANK.RING[0], v.y + TANK.RING[1], v.z + TANK.RING[2]);   // turret frame -> hull (az = 0) for the paint pattern
  const WT = weathered(seed, toHull, dirt * 0.7), PT = geo => paintVerts(geo, WT);
  // The M60A1 / A3 "needle nose" casting as one smooth loft, turret frame (ring centre on the 69-1/16 in datum line).
  // Side trace (T): roof 0.965 over the ring, sloping forward to the nose tip at z -1.42 / y 0.655 just ahead of the
  // trunnion (-1.121); the lower edge on the roof between z -1.12 and 1.14 (the ring, r 1.08), the bustle undercut behind
  // it; the rear plate at z 1.91. Front trace (T): sides near vertical at +-1.32 from y 0.15 to 0.75, rounding in to
  // +-1.1 at the roof, the lower edge undercut toward the ring: superellipse sections, nT ~5 / nB ~4.5, a little
  // tumblehome. Plan taper of the nose (S: no top view on MS52223; period photos, inside both outlines).
  const TS = track([   // z, half-width W, top T, bottom B
    [-1.42, 0.34, 0.655, 0.42], [-1.36, 0.43, 0.70, 0.22], [-1.30, 0.50, 0.735, 0.08], [-1.21, 0.62, 0.77, 0.02], [-1.12, 0.72, 0.795, 0.0],
    [-0.95, 0.92, 0.812, 0.0], [-0.80, 1.05, 0.805, 0.0], [-0.65, 1.15, 0.825, 0.0], [-0.50, 1.24, 0.87, 0.0], [-0.25, 1.31, 0.945, 0.0], [0.0, 1.33, 0.965, 0.0],
    [1.08, 1.33, 0.965, 0.0], [1.14, 1.32, 0.965, 0.30], [1.5, 1.26, 0.955, 0.35], [1.80, 1.18, 0.93, 0.37], [1.91, 1.10, 0.90, 0.38], [1.95, 1.0, 0.86, 0.42]]);
  const tNT = pl([[-1.42, 2.5], [-1.1, 3.5], [-0.6, 5], [0, 6.5], [1.95, 5.5]]), tNB = pl([[-1.42, 2.5], [-1.1, 3.5], [-0.5, 6], [1.08, 7], [1.2, 4], [1.95, 3]]);   // (front view: the sides stand near vertical from 0.15 to 0.75, the roof shoulders tight)
  const zsT = stationList([[-1.42, -0.9, 0.025], [-0.9, 1.1, 0.07], [1.1, 1.3, 0.02], [1.3, 1.95, 0.05]]);
  const turretGeo = loftGeo(z => { const [w, t, b] = TS(z); return { T: t, B: b, W: w, ym: b + (0.40 + 0.10 * smooth01(0, 0.3, b)) * (t - b), nT: tNT(z), nB: tNB(z), lean: 0.04, crown: 0.01 }; }, zsT, { n: 56 });
  const ST = turretGeo.userData.surface;
  const tparts = [PT(turretGeo)];
  // the turret ring's casting lip on the hull roof, lifting eyes, grab rails on standoffs
  tparts.push(PT(lathe([[1.06, -0.04], [1.15, -0.04, 1], [1.15, 0.04, 1], [1.10, 0.06]], 48)));
  for (const [x, z] of [[-0.95, -0.7], [0.95, -0.7], [-1.0, 1.55], [1.0, 1.55]]) { const q = surfAtX(ST, z, x); tparts.push(PT(new THREE.TorusGeometry(0.06, 0.018, 6, 12).rotateY(Math.PI / 2).translate(q.p.x, q.p.y + 0.05, q.p.z))); }
  for (const s of [-1, 1]) { tparts.push(PT(tube([s * 1.37, 0.7, -0.4], [s * 1.37, 0.7, 0.9], 0.016, 0.016, 8))); for (const z of [-0.35, 0.25, 0.85]) tparts.push(PT(tube([s * 1.30, 0.7, z], [s * 1.37, 0.7, z], 0.012, 0.012, 6))); }
  // side stowage boxes on the turret flanks (the front trace's +-1.40 at y 0.35-0.55)
  for (const s of [-1, 1]) tparts.push(PT(rbox(0.1, 0.24, 0.62, 0.025).translate(s * 1.37, 0.46, 0.55)));
  // loader's hatch (left) with his M37 periscope ahead of it: coaming ring and the domed hatch
  tparts.push(PT(lathe([[0.3, -0.04], [0.38, -0.04, 1], [0.385, 0.03], [0.37, 0.06, 1], [0.3, 0.06, 1], [0.3, -0.04]], 28).translate(-0.6, 0.965, 0.05)));
  const lHatch = new THREE.Group(); lHatch.position.set(-0.6, 1.0, 0.05); turret.add(lHatch); lHatch.add(new THREE.Mesh(PT(lathe([[0, 0], [0.31, 0, 1], [0.31, 0.025], [0.25, 0.045], [0, 0.05]], 28)), paintM)); lHatch.name = 'loaderHatch';
  tparts.push(PT(rbox(0.2, 0.09, 0.16, 0.025).translate(-0.6, 0.965, -0.4)));
  turret.add(new THREE.Mesh(rbox(0.16, 0.07, 0.02, 0.006).translate(-0.6, 1.03, -0.485), glass));
  // TTS sight head (gunner's AN/VSG-2 thermal + day channel) in its armoured box on the roof's right front: the side
  // trace's step at z -0.43..-0.23 to y 1.03, the front view's box at x 0.55, 0.42 m wide; armoured doors on the front
  const tz0 = -0.45, tz1 = -0.22, ty0 = 0.80, ty1 = 1.03, tx = 0.55, tw = 0.44;
  tparts.push(PT(rbox(tw, ty1 - ty0, tz1 - tz0, 0.035).translate(tx, (ty0 + ty1) / 2, (tz0 + tz1) / 2)));
  tparts.push(PT(rbox(tw + 0.04, 0.03, tz1 - tz0 + 0.04, 0.012).translate(tx, ty1, (tz0 + tz1) / 2)));
  const ttsDoorL = new THREE.Group(), ttsDoorR = new THREE.Group();
  ttsDoorL.position.set(tx - tw / 2 + 0.01, 0.94, tz0 - 0.005); ttsDoorR.position.set(tx + tw / 2 - 0.01, 0.94, tz0 - 0.005); turret.add(ttsDoorL, ttsDoorR);
  ttsDoorL.add(new THREE.Mesh(PT(rbox(0.2, 0.15, 0.025, 0.008).translate(0.1, 0, -0.012)), paintM)); ttsDoorR.add(new THREE.Mesh(PT(rbox(0.2, 0.15, 0.025, 0.008).translate(-0.1, 0, -0.012)), paintM));
  turret.add(new THREE.Mesh(rbox(0.34, 0.12, 0.02, 0.006).translate(tx, 0.94, tz0 - 0.002), glass));   // TTS window (germanium: dark)
  // smoke grenade launchers (M239, 6 tubes each side) on the front flanks: one draw
  { const sm = []; for (const s of [-1, 1]) for (let r = 0; r < 2; r++) for (let c = 0; c < 3; c++) sm.push(placed(latheZ([[0, -0.11], [0.045, -0.11, 1], [0.045, 0.1, 1], [0.05, 0.11], [0.034, 0.11, 1], [0.034, 0.06, 1], [0, 0.06]], 10), s * (1.14 + c * 0.07), 0.58 + r * 0.1, -0.86 + c * 0.1, 0.35, -s * 0.5, 0));   // (muzzles forward, up and out)
    turret.add(new THREE.Mesh(mergeIndexed(sm), steelP)); }
  // crosswind sensor mast and antennas on the rear roof
  turret.add(new THREE.Mesh(cylY(0.015, 0.5, 6, 0.2, 1.21, 1.6), steel)); turret.add(new THREE.Mesh(cylY(0.04, 0.08, 8, 0.2, 1.48, 1.6), steel));
  for (const s of [-1, 1]) { turret.add(new THREE.Mesh(cylY(0.05, 0.12, 10, s * 0.95, 0.99, 1.7), steelP)); { const ant = new THREE.Mesh(cylY(0.012, 2.8, 4, 0, 1.4, 0), black); ant.position.set(s * 0.95, 1.04, 1.7); ant.rotation.x = 0.12; turret.add(ant); } }
  // bustle rack (z 1.91-2.57, y 0.38-0.90: T) of welded rails, with the crew's stowage
  const rz0 = 1.91, rz1 = 2.57, ry0 = 0.38, ry1 = 0.98, rx = 1.05, rk = [];   // rack top 2.73 m (side trace 2.71-2.86 with the kit)
  for (const x of [-rx, rx]) rk.push(tube([x, ry0, rz0], [x, ry0, rz1], 0.017), tube([x, ry0, rz1], [x, ry1, rz1], 0.017), tube([x, ry1, rz0], [x, ry1, rz1], 0.014), tube([x, ry0, rz0 + 0.33], [x, ry1, rz0 + 0.33], 0.012));
  rk.push(tube([-rx, ry1, rz1], [rx, ry1, rz1], 0.017), tube([-rx, ry0, rz1], [rx, ry0, rz1], 0.017), tube([-rx, (ry0 + ry1) / 2, rz1], [rx, (ry0 + ry1) / 2, rz1], 0.012));
  for (let k = -3; k <= 3; k++) rk.push(tube([k * 0.3, ry0, rz1], [k * 0.3, ry1, rz1], 0.009));
  rk.push(rbox(2.1, 0.04, rz1 - rz0, 0.01).translate(0, ry0, (rz0 + rz1) / 2));
  turret.add(new THREE.Mesh(mergeIndexed(rk), steelP));
  // the crew's kit in the rack: bedrolls, duffel bags, ammo cans, a water can, the folded tarpaulin on top
  const kit = LM(0x3c4630, {}, 'fabric'), duffel = LM(0x55553a, {}, 'fabric');
  { const br = []; for (let k = 0; k < 3; k++) br.push(placed(lathe([[0, -0.31], [0.11, -0.31], [0.13, -0.28], [0.13, 0.28], [0.11, 0.31], [0, 0.31]], 14), -0.62 + k * 0.6, ry0 + 0.16, 2.40, 0, (k - 1) * 0.05, Math.PI / 2));
    turret.add(new THREE.Mesh(mergeIndexed(br), canvas)); }
  turret.add(new THREE.Mesh(mergeIndexed([[-0.75, 0.42], [0.55, 0.5]].map(([x, w]) => placed(lathe([[0, -w / 2], [0.14, -w / 2], [0.17, -w / 2 + 0.05], [0.17, w / 2 - 0.05], [0.14, w / 2], [0, w / 2]], 12), x, ry0 + 0.2, 2.15, Math.PI / 2))), duffel));
  turret.add(new THREE.Mesh(mergeIndexed([0, 1, 2].map(k => rbox(0.28, 0.2, 0.15, 0.015).translate(0.05 + (k - 1) * 0.3, ry0 + 0.13, 2.05))), kit));
  turret.add(new THREE.Mesh(rbox(0.17, 0.46, 0.33, 0.025).translate(0.85, ry0 + 0.26, 2.38), LM(0x3e4a2e, {}, 'flat')));   // water can
  turret.add(new THREE.Mesh(rbox(1.5, 0.12, 0.5, 0.05).translate(-0.15, ry1 - 0.08, 2.3).rotateZ(0.03), canvas));
  const turretShell = new THREE.Mesh(mergeIndexed(tparts), paintM); turretShell.name = 'turretShell'; turret.add(turretShell); shell.push(turretShell);
  // turret markings: vehicle number on both sides (on the flank aft of the side stowage boxes), laid on the casting
  for (const s of [-1, 1]) { const q = surfAtY(ST, 1.3, 0.52, s); turret.add(decalOn(stencil('B21', 256, 96, '#e2ddc8', 'bold 80px "Courier New", monospace'), 0.5, 0.18, q.p, q.n)); }
  // ---- M19 cupola with the M85 .50: centre 21-3/4 in right of the centre line and 25 in aft of the turret centre (L).
  // Front view (T): a low cast body 1.22 m across the base, its sides sloping in ~40 deg to the 0.65 m top in which the
  // hatch sits, 8 vision blocks in the slope; the M36 periscope head to 1.527 (129-3/16 in overall height, L), 0.19 m
  // ahead of the cupola centre (T); the M85 in its armoured mount out of the front wall (barrel at y 1.23, T)
  const cupola = new THREE.Group(); cupola.name = 'cupola'; cupola.position.set(TANK.COMMANDER_EYE_T[0], 0.955, TANK.COMMANDER_EYE_T[2]); turret.add(cupola);
  const cp = [PT(lathe([[0, 0], [0.60, 0, 1], [0.618, 0.02], [0.618, 0.16, 1], [0.59, 0.19, 1], [0.385, 0.38], [0.36, 0.40], [0.335, 0.412, 1], [0.30, 0.412, 1], [0.30, 0.395, 1], [0, 0.395]], 40))];   // (front view: a vertical base band to ~0.17, then the vision-block slope)
  const vbs = [];
  for (let k = 0; k < 8; k++) {
    const a = k / 8 * TAU + Math.PI / 8, r = 0.495, y = 0.28;
    cp.push(PT(placed(rbox(0.17, 0.1, 0.06, 0.015), Math.sin(a) * r, y, -Math.cos(a) * r, 0.82, -a, 0, 'YXZ')));   // the block's armoured frame
    vbs.push(placed(rbox(0.13, 0.065, 0.02, 0.005), Math.sin(a) * (r + 0.02), y + 0.022, -Math.cos(a) * (r + 0.02), 0.82, -a, 0, 'YXZ'));
  }
  cp.push(PT(rbox(0.36, 0.1, 0.12, 0.03).translate(0, 0.43, 0.33)));   // the hatch hinge block at the rear
  cp.push(PT(rbox(0.22, 0.17, 0.2, 0.035).translate(0.04, 0.48, -0.19)));   // M36 periscope head
  cupola.add(new THREE.Mesh(mergeIndexed(cp), paintM));
  const vbm = new THREE.Mesh(mergeIndexed(vbs), glass); cupola.add(vbm); glassIn.push(vbm);
  cupola.add(new THREE.Mesh(rbox(0.16, 0.07, 0.02, 0.006).translate(0.04, 0.50, -0.291), glass));
  const cHatch = new THREE.Group(); cHatch.position.set(0, 0.42, 0.3); cupola.add(cHatch); cHatch.add(new THREE.Mesh(PT(lathe([[0, 0], [0.31, 0, 1], [0.31, 0.03], [0.24, 0.06], [0, 0.068]], 28).translate(0, 0, -0.3)), paintM)); cHatch.name = 'cupolaHatch';
  const mg50 = new THREE.Group(); mg50.position.set(-0.17, 0.27, -0.52); cupola.add(mg50);   // left of centre, at the cupola's front wall (M19); the barrel reaches 1.16 m past it (MS52223)
  mg50.add(new THREE.Mesh(PT(rbox(0.30, 0.42, 0.36, 0.05).translate(0, -0.06, 0.02)), paintM));   // (down to the cupola base: the side trace has it standing on the roof)   // the M85's armoured mount in the cupola front
  mg50.add(buildM85({ metal: black, dark: steel }).group);
  // ---- gun: shield (pitches with the gun) under its laced canvas dust cover, the canvas bellows boot, the M68 tube
  // (trunnion to muzzle 168 in, L) in its thermal sleeve with the band clamps and the bore evacuator, the AN/VSS-1
  // searchlight on the shield. Front view (T): the covered shield 0.96 m wide, 0.76 m tall
  const gun = new THREE.Group(); gun.name = 'gun';
  const trT = [TANK.TRUNNION[0] - TANK.RING[0], TANK.TRUNNION[1] - TANK.RING[1], TANK.TRUNNION[2] - TANK.RING[2]];
  gun.position.set(...trT); turret.add(gun);
  gun.add(new THREE.Mesh(mergeIndexed([PT(rbox(0.84, 0.74, 0.26, 0.07).translate(0, 0.07, -0.13)), PT(rbox(0.64, 0.52, 0.06, 0.03).translate(0, 0.1, -0.27))]), paintM));   // the shield: face 0.29 ahead of the trunnion, top 0.43 above it (side trace)
  { const cvW = pl([[-0.35, 0.40], [-0.32, 0.46], [-0.15, 0.48], [0.30, 0.50]]), cvT = pl([[-0.35, 0.40], [-0.32, 0.45], [-0.1, 0.47], [0.30, 0.45]]), cvB = pl([[-0.35, -0.20], [-0.32, -0.23], [-0.1, -0.24], [0.30, -0.24]]);   // the covered front (side trace z_t -1.46..-0.82, y_t 0.05..0.82; front 0.96 m wide)
    gun.add(new THREE.Mesh(loftGeo(z => ({ T: cvT(z), B: cvB(z), W: cvW(z), ym: 0.06, nT: 6, nB: 5, lean: 0.06 }), stationList([[-0.35, -0.29, 0.01], [-0.29, 0.30, 0.06]]), { n: 32 }), canvas)); }
  { const bp = []; for (let k = 0; k <= 14; k++) { const t = k / 14; bp.push([0.215 - 0.075 * t + 0.012 * Math.cos(k * Math.PI), 0.30 * t]); }
    gun.add(new THREE.Mesh(latheZ(bp, 20).translate(0, 0, -0.30), canvas)); }   // canvas bellows boot over the gun port
  const recoil = new THREE.Group(); gun.add(recoil);
  const L = TANK.MUZZLE_FWD;
  { const pr = [[0, 0.55], [0.125, 0.55, 1], [0.122, 0.68], [0.113, 1.05], [0.106, 1.62, 1], [0.098, 1.64, 1]], band = d => pr.push([0.098, d - 0.03, 1], [0.107, d - 0.018], [0.107, d + 0.018], [0.098, d + 0.03, 1]);
    band(1.82); band(2.16); const e0 = L - 1.90, e1 = L - 1.20;
    pr.push([0.098, e0 - 0.02, 1], [0.112, e0], [0.13, e0 + 0.06], [0.132, (e0 + e1) / 2], [0.13, e1 - 0.06], [0.112, e1], [0.098, e1 + 0.02, 1]);   // bore evacuator
    band(L - 0.85); band(L - 0.45);
    pr.push([0.098, L - 0.12, 1], [0.09, L - 0.11, 1], [0.088, L, 1], [0.055, L, 1], [0.055, L - 0.2]);   // the bare muzzle, the bore
    recoil.add(new THREE.Mesh(paintVerts(latheZ(pr, 22), (c, n) => { camoColor(c.x, c.y + 3, c.z, seed, _c); return _c.lerp(DUST, 0.15); }), paintM)); }
  recoil.add(new THREE.Mesh(cylZ(0.055, 0.02, 14, 0, 0, -L + 0.19), black));   // the bore's dark end
  // the AN/VSS-1 xenon searchlight on brackets over the shield, elevating with the gun: side view housing 0.67 m long,
  // 0.39 m tall, centred 0.92 m ahead of and 0.49 m above the trunnion (T); front view lens r ~0.19 (T)
  const searchlight = new THREE.Group(); searchlight.position.set(0, 0.49, -0.92); gun.add(searchlight);
  searchlight.add(new THREE.Mesh(mergeIndexed([PT(rbox(0.46, 0.39, 0.67, 0.07)), PT(latheZ([[0.17, 0], [0.215, 0, 1], [0.215, 0.05, 1], [0.19, 0.06], [0.17, 0.06]], 28).translate(0, 0, -0.32))]), paintM));
  searchlight.add(new THREE.Mesh(mergeIndexed([-1, 1].map(s => rbox(0.05, 0.3, 0.34, 0.012).translate(s * 0.17, -0.32, 0.22))), steelP));
  searchlight.add(new THREE.Mesh(rbox(0.1, 0.1, 0.12, 0.02).translate(0.2, 0.22, 0.2), black));
  const lens = new THREE.Mesh(cylZ(0.18, 0.03, 24, 0, 0, -0.36), MAT.lamp()); searchlight.add(lens);
  const slDoor = new THREE.Mesh(PT(rbox(0.42, 0.36, 0.03, 0.012).translate(0, 0, -0.385)), paintM); searchlight.add(slDoor);   // closed armoured shutter
  // the coax port on the shield
  { const cx = buildCoaxPort({ metal: black, dark: steel }).group; cx.position.set(0.28, -0.05, -0.30); gun.add(cx); }   // M240 coax (MS52223 sheet 2)
  // ---- collect
  const api = { group: root, hull, turret, gun, recoil, cupola, mg50, gear, shell, glassIn, setInside: v => { for (const m of glassIn) m.visible = !v; }, hatches: { driver: dHatch, loader: lHatch, cupola: cHatch }, tts: [ttsDoorL, ttsDoorR], searchlight: { group: searchlight, lens, door: slDoor }, materials: { paintM, steel, steelP, trackSteel, rubber } };
  // state: { travel: [[6],[6]], trackPos: [L, R], az, el, recoil (m), cupAz, mgEl, hatches: { driver, loader, cupola } 0..1,
  //          tts: 0..1 doors open, light: 0..1, inside: hide the shell (interior views) }
  api.animate = (s = {}) => {
    for (let i = 0; i < 2; i++) { gear[i].update(s.travel ? s.travel[i] : null, s.trackPos ? s.trackPos[i] : 0); gear[i].setTrack(!(s.thrown && s.thrown[i])); }
    turret.rotation.y = s.az || 0; gun.rotation.x = s.el || 0; recoil.position.z = s.recoil || 0;
    cupola.rotation.y = s.cupAz || 0; mg50.rotation.x = s.mgEl || 0;
    const h = s.hatches || {};
    dHatch.position.x = (h.driver || 0) * 0.5; dHatch.position.y = 0.03 + (h.driver || 0) * 0.08;   // the M60 driver's hatch lifts and swings aside
    lHatch.rotation.z = -(h.loader || 0) * 1.9; cHatch.rotation.x = (h.cupola || 0) * 1.7;
    ttsDoorL.rotation.y = -(s.tts ?? 1) * 1.6; ttsDoorR.rotation.y = (s.tts ?? 1) * 1.6;
    slDoor.visible = !(s.light > 0); lens.material.emissive.setScalar(s.light > 0 ? 1 : 0);
    for (const m of glassIn) m.visible = !s.inside;
  };
  api.animate({});
  return api;
}
