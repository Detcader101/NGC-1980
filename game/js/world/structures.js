// Faction structures for the island war (ships.js buildStructure delegates here for hq / factory / fuel / radar).
//
// Every site carries two styles and their wreckage, and switches between them as the island changes hands:
//   1980 (player side 1, neutral side 0): HQ bunker in an earth berm with sandbags, antennas and a flag; fuel farm with
//     bunded tanks, a pump house and a nodding pumpjack; depot with quonset huts, a workshop and stacked crates; radar
//     site with an AN/TPS-43-style planar array on its trailer and a radome. Military clutter (jeep, M35, camo net,
//     sandbags) only while the task force holds it; the islanders' flag and a Land Rover while it is neutral.
//   RUNAWAY (side 2): command node, siphon spire, fabricator, sensor spire - matte ceramic and dark composite with
//     pale cyan seams. When the machines take a site their structure grows out of the ground over the 1980 ruin; when
//     we take it back the machine goes dark and is left as shards round the rebuilt 1980 site.
//   Condition: intact, damaged (smoke, scorch, broken antennas, flickering seams), destroyed (ruin, fire, scorch).
//
// userData kept for war.js: team (recoloured material), kind, h, r, stackTops (factory chimneys), beam / flag / dish /
// hull are left out on purpose (this module animates its own parts). New hooks war.js calls when present:
//   attach({ fx, s })  setSide(side)  onHp(fraction)  setState('intact' | 'destroyed')  tick(dt, time)
import * as THREE from 'three';
import { Geo, col, shade, mixc, surf, SURF } from './kit.js';
import { worldMaterial, geoFrom } from './gfx.js';
import { pbr, worldSurface, RKS } from '../renderkit/gamemats.js';   // RENDERKIT surface
import { rng } from './rng.js';

// RENDERKIT materials: with RK surface on the team colours are old paint (readable at a glance, not toy-bright)
const TEAMC = RKS ? { 0: 0x5f7f56, 1: 0x35557f, 2: 0xa3342a } : { 0: 0x4f9a5a, 1: 0x2f6fd0, 2: 0xff3322 };
const MAT = { solid: null, glow: null, glowDead: null };
const mats = () => {
  if (!MAT.solid) {
    MAT.solid = worldSurface(() => worldMaterial());   // RENDERKIT surface: weathered concrete / sandbag / steel, one material
    MAT.glow = new THREE.MeshBasicMaterial({ color: 0x8ff4ff });
    MAT.glowDead = new THREE.MeshBasicMaterial({ color: 0x1c2224 });
    MAT.flagW = pbr(() => new THREE.MeshLambertMaterial({ color: 0xf2f2ea, side: THREE.DoubleSide }), 0xf2f2ea, { side: THREE.DoubleSide, rk: 'fabric' });
  }
  return MAT;
};
const mesh = (g, m) => { const o = new THREE.Mesh(geoFrom(g.build()), m || mats().solid); return o; };
// look-buildings: with RK surface on (RKS) the sites are proper models - the same footprints and part positions (so
// the damage overlays, war.js's h / r and the fences still fit), but sandbags are filled bags, the quonsets corrugated
// sheet with laps and framed end walls, the HQ a poured face with a recessed blast door under a guyed lattice mast,
// tanks with cage ladders, handrails and flanged pipework, the TPS-43 on its trailer with outriggers and a curved
// lattice reflector, the RUNAWAY plates chamfered and panelled. FINE is true while such a model is built; the same
// builders with FINE off are the classic look (?rk=0, unchanged) and, with RK on, the far level of detail (LOD_FAR).
const HI = RKS, LOD_FAR = 220;
let FINE = HI;
const coarse = f => { const was = FINE; FINE = false; try { return f(); } finally { FINE = was; } };
// smooth shading across soft edges: normals of coincident vertices averaged where their faces meet under `crease`
// degrees (pillows, tanks, arches, berms go round; box edges at 90 stay sharp). On Geo.build() output, in place.
function smoothData(d, crease = 72) {
  const P = d.pos, N = d.nrm, n = P.length / 3, ct = Math.cos(crease * Math.PI / 180), map = new Map(), fn = new Float32Array(n * 3);
  for (let v = 0; v < n; v++) {
    const o = v * 3; fn[o] = N[o] / 127; fn[o + 1] = N[o + 1] / 127; fn[o + 2] = N[o + 2] / 127;
    const k = Math.round(P[o] * 500) + ',' + Math.round(P[o + 1] * 500) + ',' + Math.round(P[o + 2] * 500);
    const a = map.get(k); if (a) a.push(v); else map.set(k, [v]);
  }
  for (const a of map.values()) {
    if (a.length < 2) continue;
    for (const v of a) {
      const o = v * 3; let x = 0, y = 0, z = 0;
      for (const u of a) { const q = u * 3; if (fn[o] * fn[q] + fn[o + 1] * fn[q + 1] + fn[o + 2] * fn[q + 2] >= ct) { x += fn[q]; y += fn[q + 1]; z += fn[q + 2]; } }
      const l = Math.hypot(x, y, z) || 1; N[o] = Math.round(x / l * 127); N[o + 1] = Math.round(y / l * 127); N[o + 2] = Math.round(z / l * 127);
    }
  }
  return d;
}
const meshS = (g, m) => new THREE.Mesh(geoFrom(smoothData(g.build())), m || mats().solid);
// near (fine, smoothed) / far (classic) pair: a THREE.LOD past LOD_FAR, or the one mesh
function lodMesh(near, far, m, smooth = true) {
  const nm = HI && smooth ? meshS(near, m) : mesh(near, m);
  if (!far) return nm;
  const L = new THREE.LOD(); L.addLevel(nm, 0); L.addLevel(mesh(far, m), LOD_FAR); return L;
}
// chain-link: one tileable diamond-mesh texture (alpha), mip-mapped so it thins out with distance like the real thing
const _chain = {};
function chainMat(hw = 2.2, color = 0xb0b4b4) {
  const key = hw + ":" + color; if (_chain[key]) return _chain[key];
  const N = 64, a = new Uint8Array(N * N * 4);
  for (let j = 0; j < N; j++) for (let i = 0; i < N; i++) {
    const u = (i + 0.5) / N * 2, v = (j + 0.5) / N * 2, d1 = Math.abs(((u + v) % 1) - 0.5), d2 = Math.abs(((u - v + 4) % 1) - 0.5);
    const w = Math.max(0, 1 - Math.min(d1, d2) * N / 2 / hw);   // ~2 hw px wires on a 32 px diamond
    a.set([168, 172, 172, Math.round(Math.min(1, w * 1.6) * 255)], (j * N + i) * 4);
  }
  const t = new THREE.DataTexture(a, N, N, THREE.RGBAFormat); t.wrapS = t.wrapT = THREE.RepeatWrapping; t.magFilter = THREE.LinearFilter; t.minFilter = THREE.LinearMipmapLinearFilter; t.generateMipmaps = true; t.colorSpace = THREE.SRGBColorSpace; t.needsUpdate = true;
  // blended, not alpha-tested: the mips average the wires into the faint grey veil chain-link is at 20 m+ (an alpha
  // test made it vanish as soon as the diamond was a few pixels); it writes no depth, so it never hides what is behind
  return (_chain[key] = new THREE.MeshLambertMaterial({ map: t, transparent: true, depthWrite: false, alphaTest: 0.02, side: THREE.DoubleSide, color }));
}
// panels of mesh for chainMat: quads [a, b, c, d] (bottom-left, bottom-right, top-right, top-left), uv in metres / pitch
class Net {
  constructor(pitch = 0.11, mat = null) { this.p = []; this.uv = []; this.k = pitch; this.mat = mat; }
  quad(A, B, C, D) {
    const L = Math.hypot(B[0] - A[0], B[1] - A[1], B[2] - A[2]) / this.k, Hh = Math.hypot(D[1] - A[1], D[0] - A[0], D[2] - A[2]) / this.k, u0 = (A[0] * 3.1 + A[2] * 1.7) % 7;
    this.p.push(...A, ...B, ...C, ...A, ...C, ...D); this.uv.push(u0, 0, u0 + L, 0, u0 + L, Hh, u0, 0, u0 + L, Hh, u0, Hh);
  }
  mesh() {
    if (!this.p.length) return null;
    const g = new THREE.BufferGeometry(); g.setAttribute('position', new THREE.Float32BufferAttribute(this.p, 3)); g.setAttribute('uv', new THREE.Float32BufferAttribute(this.uv, 2)); g.computeVertexNormals();
    const m = new THREE.Mesh(g, this.mat || chainMat()); m.name = 'chainlink'; return m;
  }
}
// palette
const OD = col(0x4b5320), OD2 = col(0x5d6532), SAND = RKS ? col(0x9c9070) : col(0xb8a678), SAND2 = RKS ? col(0x8a8064) : col(0xa89668), CONC = col(0x9a978e), CONC2 = col(0x86847c);
const EARTH = col(0x6a6644), GRASS = col(0x55753a), STEEL = col(0x6c7276), DARK = col(0x2a2c2e), BLACK = col(0x18191a), WHITE = col(0xe8e8e2);
const RUST = col(0x7a4a32), WOODC = col(0x8a6a3a), CHAR = col(0x2e2b28), CHAR2 = col(0x45403a), ASH = col(0x5a5650);
const CER = col(0xd9dcd6), CER2 = col(0xc4c8c4), COMP = col(0x2a2e33), COMP2 = col(0x3a3f45), DEADC = col(0x5c5e5c);

// ------------------------------------------------------------------------------------------- shared 1980 bits
function sandbags(g, x0, z0, x1, z1, rows = 3, r) {   // a wall of bags between two points
  if (FINE) return bagWall(g, x0, z0, x1, z1, rows * 0.3, r);
  const L = Math.hypot(x1 - x0, z1 - z0), n = Math.max(1, Math.round(L / 0.62)), yaw = Math.atan2(-(z1 - z0), x1 - x0);
  g.push(x0, 0, z0, yaw);
  for (let k = 0; k < rows; k++) for (let i = 0; i < n - (k % 2); i++) g.box(0.31 + i * L / n + (k % 2) * 0.31, k * 0.3, 0, 0.58, 0.3, 0.4, (i + k) % 3 ? SAND : SAND2, 1);
  g.pop();
}
// look-buildings: a tyre on its rim (axis along local x), capped, a hub and a lighter wheel disc on the outside
function tyre(g, x, y, z, R, w, s = 1) {
  g.push(x, y, z, 0, 0, Math.PI / 2); g.cyl(0, -w / 2, 0, R, w, 12, BLACK, 3, R, col(0x222324)); g.pop();
  g.push(x + s * (w / 2 + 0.005), y, z, 0, 0, Math.PI / 2); g.cyl(0, -0.01, 0, R * 0.6, 0.02, 10, OD2, 3); g.cyl(0, 0.01, 0, R * 0.2, 0.05, 6, DARK, 2); g.pop();
}
function jeepF(g, x, z, yaw) {   // M151A2: the tub, a sloped bonnet with its flat wings, the folding screen, seats, spare and jerrycan
  g.push(x, 0, z, yaw);
  const Q = (A, B, C, D, c, o = [0, 0.8, 0]) => quadO(g, g.at(...A), g.at(...B), g.at(...C), g.at(...D), c, g.at(...o)), T = (A, B, C, c, o = [0, 0.8, -1]) => triO(g, g.at(...A), g.at(...B), g.at(...C), c, g.at(...o));
  const B = OD, B2 = shade(OD, 0.9), GL = col(0x3a4a50);
  g.box(0, 0.42, -0.35, 1.58, 0.62, 2.0, B, 1);                                     // the tub
  Q([-0.79, 1.04, 0.65], [0.79, 1.04, 0.65], [0.72, 0.98, 1.62], [-0.72, 0.98, 1.62], B);   // bonnet
  Q([-0.72, 0.98, 1.62], [0.72, 0.98, 1.62], [0.72, 0.42, 1.66], [-0.72, 0.42, 1.66], B2);  // grille panel
  for (const s of [-1, 1]) { Q([s * 0.79, 0.42, 0.65], [s * 0.79, 0.42, 1.62], [s * 0.72, 0.98, 1.62], [s * 0.79, 1.04, 0.65], B); if (s < 0) { } g.box(s * 0.78, 0.82, 1.15, 0.36, 0.04, 1.0, B2, 0); }   // bonnet sides, wings
  for (let i = 0; i < 7; i++) g.box(-0.42 + i * 0.14, 0.5, 1.665, 0.06, 0.4, 0.02, DARK, 0);   // grille slots
  for (const s of [-1, 1]) g.cyl(s * 0.5, 0.82, 1.66, 0.08, 0.04, 8, col(0xd8d4c0), 3);           // headlamps (blacked-out covers)
  g.push(0, 1.04, 0.62, 0, -0.18, 0); g.box(0, 0, 0, 1.5, 0.04, 0.04, DARK, 0); for (const s of [-1, 1]) g.box(s * 0.73, 0, 0, 0.04, 0.48, 0.04, DARK, 0); g.box(0, 0.46, 0, 1.5, 0.04, 0.04, DARK, 0); Q([-0.7, 0.04, 0.005], [0.7, 0.04, 0.005], [0.7, 0.44, 0.005], [-0.7, 0.44, 0.005], GL, [0, 0.25, -1]); g.pop();
  for (const s of [-1, 1]) { g.box(s * 0.38, 0.75, 0.05, 0.5, 0.12, 0.5, DARK, 1); g.box(s * 0.38, 0.87, -0.2, 0.5, 0.5, 0.08, DARK, 1); }   // seats
  g.box(0, 0.75, -0.95, 1.3, 0.12, 0.5, DARK, 1);
  for (const [wx, wz] of [[0.74, 1.1], [-0.74, 1.1], [0.74, -1.05], [-0.74, -1.05]]) tyre(g, wx, 0.38, wz, 0.38, 0.24, Math.sign(wx));
  g.push(0, 0.78, -1.42, 0, Math.PI / 2); g.cyl(0, -0.1, 0, 0.36, 0.2, 12, BLACK, 3); g.pop();   // spare on the back
  g.box(0.6, 0.45, -1.42, 0.16, 0.46, 0.34, OD2, 1);   // jerrycan
  g.cyl(-0.68, 0.85, -1.3, 0.03, 2.3, 5, DARK, 0, 0.01); g.box(-0.68, 0.7, -1.3, 0.1, 0.15, 0.1, DARK, 1);   // whip antenna and its base
  g.pop();
}
function deuceF(g, x, z, yaw, canvas) {   // M35A2: bonnet and grille guard, open cab with canvas top, fenders, the bed with bows and canvas, 10 wheels
  g.push(x, 0, z, yaw);
  const Q = (A, B, C, D, c, o = [0, 0.8, 0]) => quadO(g, g.at(...A), g.at(...B), g.at(...C), g.at(...D), c, g.at(...o)), T = (A, B, C, c, o = [0, 0.8, -1]) => triO(g, g.at(...A), g.at(...B), g.at(...C), c, g.at(...o));
  const B = OD, B2 = shade(OD, 0.88), CV = col(0x5a5a38), GL = col(0x3a4a50);
  g.box(0, 0.75, 2.5, 1.0, 0.95, 1.5, B, 1); g.box(0, 0.75, 3.27, 1.05, 0.95, 0.06, DARK, 0);   // bonnet, grille
  for (let i = 0; i < 5; i++) g.box(-0.4 + i * 0.2, 0.8, 3.31, 0.05, 0.85, 0.03, B2, 0);
  for (const s of [-1, 1]) { g.box(s * 0.82, 0.95, 2.6, 0.62, 0.06, 1.4, B, 0); Q([s * 1.13, 0.95, 3.3], [s * 1.13, 0.95, 1.9], [s * 1.13, 0.55, 1.9], [s * 1.13, 0.55, 3.3], B); g.cyl(s * 0.8, 1.02, 3.0, 0.11, 0.06, 8, col(0xd8d4c0), 3); }
  g.box(0, 0.6, 1.25, 2.2, 1.0, 1.1, B, 1);                                  // cab body
  g.push(0, 1.6, 1.78, 0, -0.08); g.box(0, 0, 0, 2.1, 0.06, 0.05, DARK, 0); g.box(0, 0.62, 0, 2.1, 0.06, 0.05, DARK, 0); for (const s of [-1, 0, 1]) g.box(s * 1.02, 0, 0, 0.06, 0.62, 0.05, DARK, 0); Q([-1.0, 0.06, 0.03], [1.0, 0.06, 0.03], [1.0, 0.6, 0.03], [-1.0, 0.6, 0.03], GL, [0, 0.3, -1]); g.pop();
  g.box(0, 2.22, 1.2, 2.2, 0.06, 1.25, CV, 0);
  g.box(0, 1.0, -1.05, 2.4, 0.12, 4.6, B2, 1);                                // the bed and its sides
  for (const s of [-1, 1]) g.box(s * 1.17, 1.12, -1.05, 0.06, 0.55, 4.6, B, 0); g.box(0, 1.12, -3.32, 2.4, 0.55, 0.06, B, 0);
  if (canvas) { g.push(0, 1.62, -1.05); for (let i = 0; i < 8; i++) { const a0 = i / 8 * Math.PI, a1 = (i + 1) / 8 * Math.PI, P = a => [Math.cos(a) * 1.2, Math.sin(a) * 0.55 + 0.75, 0]; Q([P(a0)[0], P(a0)[1], 2.28], [P(a1)[0], P(a1)[1], 2.28], [P(a1)[0], P(a1)[1], -2.28], [P(a0)[0], P(a0)[1], -2.28], i % 2 ? CV : shade(CV, 0.95)); }
    for (const s of [-1, 1]) Q([s * 1.2, 0, -2.28], [s * 1.2, 0, 2.28], [s * 1.2, 0.75, 2.28], [s * 1.2, 0.75, -2.28], CV);
    g.push(0, 0, 2.28); for (let i = 0; i < 8; i++) { const a0 = i / 8 * Math.PI, a1 = (i + 1) / 8 * Math.PI; T([0, 0.75, 0], [Math.cos(a1) * 1.2, Math.sin(a1) * 0.55 + 0.75, 0], [Math.cos(a0) * 1.2, Math.sin(a0) * 0.55 + 0.75, 0], CV); } Q([-1.2, 0, 0], [1.2, 0, 0], [1.2, 0.75, 0], [-1.2, 0.75, 0], CV, [0, 0.8, -1]); g.pop(); g.pop(); }
  g.box(0, 0.45, -1.05, 0.25, 0.2, 5.8, DARK, 1);   // the chassis rails show under the bed
  for (const s of [-1, 1]) { tyre(g, s * 1.0, 0.5, 2.5, 0.5, 0.36, s); for (const wz of [-0.5, -1.85]) { tyre(g, s * 0.95, 0.5, wz, 0.5, 0.3, s); } g.box(s * 1.0, 1.0, -1.2, 0.5, 0.05, 2.6, B2, 0); }
  g.pop();
}
function landRoverF(g, x, z, yaw) {   // Series III 109 station wagon: body, bonnet with its spare, hard top with alpine lights, police lamp bar
  g.push(x, 0, z, yaw);
  const Q = (A, B, C, D, c, o = [0, 0.8, 0]) => quadO(g, g.at(...A), g.at(...B), g.at(...C), g.at(...D), c, g.at(...o)), T = (A, B, C, c, o = [0, 0.8, -1]) => triO(g, g.at(...A), g.at(...B), g.at(...C), c, g.at(...o));
  const W = col(0xe6e4dc), W2 = shade(W, 0.9), GL = col(0x3a4a50);
  g.box(0, 0.5, -0.35, 1.68, 0.95, 3.0, W, 1); g.box(0, 0.5, 1.6, 1.5, 0.75, 0.9, W, 1); g.box(0, 0.5, 2.06, 1.52, 0.6, 0.04, col(0x3a3c3e), 0);
  for (const s of [-1, 1]) { g.box(s * 0.72, 1.18, 1.55, 0.26, 0.06, 1.0, W2, 0); g.cyl(s * 0.55, 0.9, 2.07, 0.09, 0.03, 8, col(0xe8e4c8), 3); }
  g.push(0, 1.27, 1.6, 0, Math.PI / 2 - 0.05); g.cyl(0, -0.1, 0, 0.36, 0.2, 12, BLACK, 3); g.pop();   // the spare on the bonnet
  g.box(0, 1.45, -0.5, 1.66, 0.62, 2.4, W, 1); g.box(0, 2.07, -0.5, 1.7, 0.05, 2.45, W2, 0);
  g.push(0, 1.47, 0.72, 0, -0.1); Q([-0.78, 0, 0], [0.78, 0, 0], [0.78, 0.55, 0], [-0.78, 0.55, 0], GL, [0, 0.3, -1]); g.pop();
  for (const s of [-1, 1]) for (const zz of [0.1, -0.9]) Q(s > 0 ? [0.835, 1.55, zz + 0.4] : [-0.835, 1.55, zz - 0.4], s > 0 ? [0.835, 1.55, zz - 0.4] : [-0.835, 1.55, zz + 0.4], s > 0 ? [0.835, 1.98, zz - 0.4] : [-0.835, 1.98, zz + 0.4], s > 0 ? [0.835, 1.98, zz + 0.4] : [-0.835, 1.98, zz - 0.4], GL);
  for (const [wx, wz] of [[0.78, 1.25], [-0.78, 1.25], [0.78, -1.2], [-0.78, -1.2]]) tyre(g, wx, 0.4, wz, 0.4, 0.24, Math.sign(wx));
  g.box(0, 2.1, -0.3, 0.9, 0.12, 0.25, col(0x2a5ad0), 0);
  g.pop();
}
function jeep(g, x, z, yaw) {   // M151 MUTT, parked
  if (FINE) return jeepF(g, x, z, yaw);
  g.push(x, 0, z, yaw);
  g.box(0, 0.45, 0, 1.6, 0.55, 3.35, OD, 1); g.box(0, 1.0, 0.55, 1.5, 0.08, 1.2, OD2, 0);
  g.box(0, 1.0, 0.1, 1.45, 0.45, 0.06, col(0x3a4a50), 0);   // windscreen
  for (const [wx, wz] of [[0.72, 1.1], [-0.72, 1.1], [0.72, -1.05], [-0.72, -1.05]]) g.push(wx, 0.38, wz, 0, 0, Math.PI / 2).cyl(0, -0.12, 0, 0.38, 0.24, 7, BLACK, 0).pop();
  g.push(0, 0.85, -1.75, 0, Math.PI / 2).cyl(0, -0.1, 0, 0.36, 0.2, 7, BLACK, 2).pop();   // spare on the back
  g.cyl(-0.6, 1.0, -1.4, 0.03, 2.2, 4, DARK, 0);   // whip antenna
  g.pop();
}
function deuce(g, x, z, yaw, canvas = true) {   // M35A2 2.5 t truck: cab, bed with canvas cover, six wheels
  if (FINE) return deuceF(g, x, z, yaw, canvas);
  g.push(x, 0, z, yaw);
  g.box(0, 0.6, 2.4, 2.2, 1.2, 1.6, OD, 1); g.box(0, 1.8, 2.0, 2.1, 0.9, 1.1, OD, 1); g.box(0, 1.85, 2.56, 1.9, 0.5, 0.04, col(0x3a4a50), 0);
  g.box(0, 1.0, -1.0, 2.4, 0.5, 4.6, OD2, 1);
  if (canvas) { g.box(0, 1.5, -1.0, 2.35, 1.4, 4.5, col(0x5a5a38), 1); g.push(0, 2.9, -1.0, Math.PI / 2).gable(0, 0, 0, 4.5, 2.35, 0.3, col(0x55553a), col(0x5a5a38), 0.02).pop(); }
  for (const wz of [2.4, -0.4, -1.8]) for (const s of [-1, 1]) g.push(s * 1.0, 0.5, wz, 0, 0, Math.PI / 2).cyl(0, -0.2, 0, 0.5, 0.4, 8, BLACK, 0).pop();
  g.pop();
}
function landRover(g, x, z, yaw) {   // the islanders' white Land Rover
  if (FINE) return landRoverF(g, x, z, yaw);
  g.push(x, 0, z, yaw);
  g.box(0, 0.45, 0, 1.7, 1.0, 3.9, col(0xe6e4dc), 1); g.box(0, 1.45, -0.3, 1.66, 0.55, 2.6, col(0xe6e4dc), 1); g.box(0, 1.45, 1.02, 1.6, 0.45, 0.05, col(0x3a4a50), 0);
  for (const [wx, wz] of [[0.78, 1.2], [-0.78, 1.2], [0.78, -1.2], [-0.78, -1.2]]) g.push(wx, 0.4, wz, 0, 0, Math.PI / 2).cyl(0, -0.12, 0, 0.4, 0.24, 7, BLACK, 0).pop();
  g.box(0, 2.0, -0.3, 0.9, 0.12, 0.25, col(0x2a5ad0), 0);   // blue lamp bar (coastguard / police)
  g.pop();
}
// look-buildings: 55-gallon drums with their rolling hoops and bungs, crates with battens and rope handles
function drumsF(g, x, z, n, r, c) {
  for (let i = 0; i < n; i++) {
    const cc = i % 4 === 3 ? col(0x8a2a1a) : shade(c, 0.92 + r() * 0.16), px = x + (i % 3) * 0.62 + (r() - 0.5) * 0.05, pz = z + Math.floor(i / 3) * 0.62 + (r() - 0.5) * 0.05;
    g.cyl(px, 0, pz, 0.29, 0.88, 12, cc, 2, 0.29, shade(cc, 0.8));
    for (const y of [0.29, 0.59]) g.cyl(px, y - 0.015, pz, 0.3, 0.03, 12, shade(cc, 0.85), 0);
    g.cyl(px, 0.88, pz, 0.29, 0.02, 12, shade(cc, 0.75), 2); g.cyl(px + 0.17, 0.9, pz, 0.035, 0.03, 6, STEEL, 2);
  }
}
function cratesF(g, x, z, r, n) {
  for (let i = 0; i < n; i++) {
    const big = r() < 0.5, c = r() < 0.5 ? WOODC : OD, w = big ? 1.2 : 1.0, h = big ? 0.9 : 0.6, px = x + (i % 3) * 1.25, py = Math.floor(i / 6) * 0.9, pz = z + (Math.floor(i / 3) % 2) * 1.1;
    g.push(px, py, pz, (r() - 0.5) * 0.08); g.box(0, 0, 0, w - 0.04, h - 0.04, 0.96, c, 1); const bt = shade(c, 0.82);
    for (const s of [-1, 1]) { g.box(s * (w / 2 - 0.05), 0, 0, 0.1, h, 1.0, bt, 1); g.box(0, h / 2 - 0.05, s * 0.48, w, 0.1, 0.04, bt, 3); }
    g.box(0, h - 0.06, 0, w, 0.06, 1.0, bt, 1); g.box(0, h * 0.45, 0.5, 0.5, 0.18, 0.012, col(0xd8d0b0), 0); g.pop();
  }
}
function drums(g, x, z, n, r, c = OD) { if (FINE) return drumsF(g, x, z, n, r, c); for (let i = 0; i < n; i++) g.cyl(x + (i % 3) * 0.62, 0, z + Math.floor(i / 3) * 0.62, 0.29, 0.88, 8, i % 4 === 3 ? col(0x8a2a1a) : c, 2, 0.29, shade(c, 0.8)); }
function crates(g, x, z, r, n = 6) { if (FINE) return cratesF(g, x, z, r, n); for (let i = 0; i < n; i++) { const big = r() < 0.5; g.box(x + (i % 3) * 1.25, Math.floor(i / 6) * 0.9, z + (Math.floor(i / 3) % 2) * 1.1, big ? 1.2 : 1.0, big ? 0.9 : 0.6, 1.0, r() < 0.5 ? WOODC : OD, 1); } }
function camoNet(g, x, z, w, d, h, r) {   // a sagging net over poles, mottled
  if (FINE) {   // look-buildings: 8 x 8, sagging between the poles and spreaders, hanging down at the edges, three tones of garnish
    const n = 8, CC = [col(0x3e4a2a), col(0x5a5034), col(0x4a5230), col(0x34402a)], hy = [], J = (i, j) => hy[j * (n + 1) + i];
    for (let j = 0; j <= n; j++) for (let i = 0; i <= n; i++) { const u = i / n, v = j / n, edge = Math.min(u, 1 - u, v, 1 - v), pole = (Math.abs(u - 0.5) < 0.07 && Math.abs(v - 0.5) < 0.07) || ((u < 0.07 || u > 0.93) && (v < 0.07 || v > 0.93)); hy.push([x - w / 2 + u * w + (r() - 0.5) * 0.12, h - 0.35 * Math.sin(u * Math.PI * 2) ** 2 * Math.sin(v * Math.PI) - (edge < 0.01 ? 1.2 + r() * 0.4 : 0) - (pole ? -0.15 : r() * 0.08), z - d / 2 + v * d + (r() - 0.5) * 0.12]); }
    for (let j = 0; j < n; j++) for (let i = 0; i < n; i++) { const c = CC[(r() * 4) | 0]; g.quad(J(i, j), J(i, j + 1), J(i + 1, j + 1), J(i + 1, j), c); g.quad(J(i + 1, j), J(i + 1, j + 1), J(i, j + 1), J(i, j), shade(c, 0.65)); }
    for (const [px, pz] of [[-1, -1], [1, -1], [1, 1], [-1, 1]]) g.cyl(x + px * (w / 2 - 0.3), 0, z + pz * (d / 2 - 0.3), 0.05, h - 0.1, 5, WOODC, 0, 0.035);
    g.cyl(x, 0, z, 0.05, h + 0.1, 5, WOODC, 0, 0.035);
    return;
  }
  const nx = 4, nz = 4, P = (i, j) => [x - w / 2 + i * w / nx, h - (Math.sin(i / nx * Math.PI) * Math.sin(j / nz * Math.PI)) * -0.2 - (i % 2 + j % 2) * 0.15 - (i === 0 || i === nx || j === 0 || j === nz ? 0.5 : 0), z - d / 2 + j * d / nz];
  for (let j = 0; j < nz; j++) for (let i = 0; i < nx; i++) { const c = r() < 0.5 ? col(0x3e4a2a) : col(0x5a5034); g.quad(P(i, j), P(i, j + 1), P(i + 1, j + 1), P(i + 1, j), c); g.quad(P(i + 1, j), P(i + 1, j + 1), P(i, j + 1), P(i, j), shade(c, 0.7)); }
  for (const [px, pz] of [[-1, -1], [1, -1], [1, 1], [-1, 1]]) g.cyl(x + px * w / 2, 0, z + pz * d / 2, 0.06, h - 0.4, 4, WOODC, 0);
}
function floodlightF(g, x, z) {   // a tubular mast on a base plate, a cross-arm with two lamp heads (housing, rim, lens), the cable box
  g.box(x, 0, z, 0.5, 0.04, 0.5, STEEL, 1); g.cyl(x, 0, z, 0.08, 6, 8, STEEL, 0, 0.055); g.box(x, 1.0, z + 0.08, 0.22, 0.3, 0.1, DARK, 1);
  g.box(x, 5.95, z, 1.3, 0.06, 0.08, STEEL, 0);
  for (const u of [-0.42, 0.42]) { g.push(x + u, 6.0, z + 0.05, 0, -0.35); g.box(0, 0, 0, 0.42, 0.34, 0.3, DARK, 1); g.box(0, 0.02, 0.15, 0.46, 0.38, 0.03, shade(DARK, 1.3), 0); g.box(0, 0.05, 0.165, 0.36, 0.28, 0.01, col(0xf0eccc), 0); g.pop(); }
}
function generatorF(g, x, z, yaw) {   // a trailer-mounted 10 kW set: skid, canopy with louvres, control panel, exhaust, wheels, tow bar, earth rod
  g.push(x, 0, z, yaw);
  g.box(0, 0.32, 0, 1.4, 0.1, 2.4, DARK, 1); g.box(0, 0.42, 0, 1.3, 1.0, 2.1, OD, 1); g.box(0, 1.42, 0, 1.36, 0.05, 2.16, shade(OD, 0.9), 0);
  for (const s of [-1, 1]) for (let i = 0; i < 6; i++) g.box(s * 0.655, 0.62 + i * 0.1, -0.55, 0.01, 0.04, 0.7, DARK, 0);
  g.box(0, 0.6, 1.06, 0.8, 0.6, 0.02, col(0x3a3e36), 0); for (let i = 0; i < 3; i++) g.cyl(-0.25 + i * 0.25, 0.95, 1.075, 0.05, 0.01, 8, col(0xd8d4c0), 0);
  g.cyl(0.4, 1.42, -0.6, 0.05, 0.45, 6, DARK, 2); g.cyl(0.4, 1.87, -0.6, 0.07, 0.04, 6, DARK, 3);
  for (const s of [-1, 1]) tyre(g, s * 0.78, 0.32, -0.2, 0.32, 0.18, s);
  g.strut([-0.4, 0.35, 1.2], [0, 0.35, 1.9], 0.06, DARK); g.strut([0.4, 0.35, 1.2], [0, 0.35, 1.9], 0.06, DARK); g.cyl(0, 0, 1.9, 0.04, 0.35, 6, DARK, 2);
  g.cyl(0.8, 0, 1.4, 0.015, 0.5, 4, col(0xb07040), 2);
  g.pop();
}
function floodlight(g, x, z) { if (FINE) return floodlightF(g, x, z); g.strut([x, 0, z], [x, 6, z], 0.12, STEEL); g.box(x, 6, z, 1.2, 0.5, 0.4, DARK, 0); for (const u of [-0.35, 0.35]) g.box(x + u, 6.1, z + 0.21, 0.3, 0.3, 0.02, col(0xf0eccc), 0); }
function generator(g, x, z, yaw) { if (FINE) return generatorF(g, x, z, yaw); g.push(x, 0, z, yaw); g.box(0, 0.4, 0, 1.4, 1.1, 2.2, OD, 1); g.box(0, 1.5, 0.5, 0.15, 0.4, 0.15, BLACK, 0); for (const s of [-1, 1]) g.push(s * 0.75, 0.32, -0.5, 0, 0, Math.PI / 2).cyl(0, -0.1, 0, 0.32, 0.2, 6, BLACK, 0).pop(); g.cyl(0, 0, 1.4, 0.05, 0.6, 4, DARK, 0); g.pop(); }
function stripe(g, x, y, z, w, h, d, c) { g.box(x, y, z, w, h, d, c, 1); }
// earth berm: a frustum from (w0, d0) at y0 to (w1, d1) at y1
function berm(g, x, z, w0, d0, w1, d1, y0, y1, side = EARTH, top = GRASS) {
  const A = [[-w0 / 2, -d0 / 2], [w0 / 2, -d0 / 2], [w0 / 2, d0 / 2], [-w0 / 2, d0 / 2]], B = [[-w1 / 2, -d1 / 2], [w1 / 2, -d1 / 2], [w1 / 2, d1 / 2], [-w1 / 2, d1 / 2]];
  for (let i = 0; i < 4; i++) { const j = (i + 1) % 4; g.quad([x + A[j][0], y0, z + A[j][1]], [x + A[i][0], y0, z + A[i][1]], [x + B[i][0], y1, z + B[i][1]], [x + B[j][0], y1, z + B[j][1]], side); }
  g.quad([x + B[3][0], y1, z + B[3][1]], [x + B[2][0], y1, z + B[2][1]], [x + B[1][0], y1, z + B[1][1]], [x + B[0][0], y1, z + B[0][1]], top);
}
// ------------------------------------------------------------------------------------------- RUNAWAY bits
// a slanted ceramic slab: base w x d at y0, top shifted by (sx, sz) and scaled by k, height h
function slab(g, x, z, w, d, h, sx, sz, k, c, top) {
  const b = [[-w / 2, -d / 2], [w / 2, -d / 2], [w / 2, d / 2], [-w / 2, d / 2]], t = b.map(([u, v]) => [u * k + sx, v * k + sz]);
  if (FINE) {   // look-buildings: crafted, not a box - a chamfered crown, the faces split into plates by recessed seams
    // (dark grooves proud by 1.5 cm on 1.6 m courses and a centre joint), and a darker plinth course at the foot
    const ch = Math.min(0.35, h * 0.08), L = (p, q, f) => [p[0] + (q[0] - p[0]) * f, p[1] + (q[1] - p[1]) * f], cx = sx / 2, cz = sz / 2;
    const mid = b.map((p, i) => L(p, t[i], (h - ch) / h)), tc = [t.reduce((s, p) => s + p[0], 0) / 4, t.reduce((s, p) => s + p[1], 0) / 4], tp = t.map(p => L(p, tc, ch / Math.max(0.5, Math.hypot(p[0] - tc[0], p[1] - tc[1]))));
    const O = g.at(x + cx, h * 0.45, z + cz), P = (p, y) => g.at(x + p[0], y, z + p[1]), G2 = shade(c, 0.55), FT = shade(c, 0.8);
    for (let i = 0; i < 4; i++) {
      const j = (i + 1) % 4, fc = i % 2 ? c : shade(c, 0.9);
      quadO(g, P(b[i], 0), P(b[j], 0), P(mid[j], h - ch), P(mid[i], h - ch), fc, O);
      quadO(g, P(mid[i], h - ch), P(mid[j], h - ch), P(tp[j], h), P(tp[i], h), shade(fc, 1.08), O);
      const fx = (b[i][0] + b[j][0]) / 2 - cx, fz = (b[i][1] + b[j][1]) / 2 - cz, fl = Math.hypot(fx, fz) || 1, ox = fx / fl * 0.015, oz = fz / fl * 0.015;
      const E = (p, q, y) => { const f = y / h, a = L(p, q, f); return [a[0] + ox, a[1] + oz]; };
      const band = (y, hh, cc) => quadO(g, P(E(b[i], t[i], y), y), P(E(b[j], t[j], y), y), P(E(b[j], t[j], y + hh), y + hh), P(E(b[i], t[i], y + hh), y + hh), cc, O);
      band(0, Math.min(0.5, h * 0.12), FT);
      for (let y = 1.6; y < h - ch - 0.5; y += 1.6) band(y, 0.05, G2);
      const w2 = 0.03 / Math.max(0.5, Math.hypot(b[j][0] - b[i][0], b[j][1] - b[i][1]));
      const ma = L(b[i], b[j], 0.5 - w2), mb = L(b[i], b[j], 0.5 + w2), na = L(mid[i], mid[j], 0.5 - w2), nb = L(mid[i], mid[j], 0.5 + w2);
      quadO(g, P([ma[0] + ox, ma[1] + oz], 0.5), P([mb[0] + ox, mb[1] + oz], 0.5), P([nb[0] + ox, nb[1] + oz], h - ch), P([na[0] + ox, na[1] + oz], h - ch), G2, O);
    }
    quadO(g, P(tp[0], h), P(tp[1], h), P(tp[2], h), P(tp[3], h), top || shade(c, 1.05), O);
    return;
  }
  for (let i = 0; i < 4; i++) { const j = (i + 1) % 4; g.quad([x + b[j][0], 0, z + b[j][1]], [x + b[i][0], 0, z + b[i][1]], [x + t[i][0], h, z + t[i][1]], [x + t[j][0], h, z + t[j][1]], i % 2 ? c : shade(c, 0.9)); }
  g.quad([x + t[3][0], h, z + t[3][1]], [x + t[2][0], h, z + t[2][1]], [x + t[1][0], h, z + t[1][1]], [x + t[0][0], h, z + t[0][1]], top || shade(c, 1.05));
}
function hexPlinth(g, x, z, r, h, c) {
  if (FINE) {   // look-buildings: a stepped plinth - the base course, a dark recessed joint, the chamfered cap; grilles in the riser
    g.cyl(x, -1.5, z, r, 1.5 + h * 0.55, 6, c, 0); g.cyl(x, h * 0.55, z, r * 0.985, 0.06, 6, shade(c, 0.5), 0);
    g.cyl(x, h * 0.55 + 0.06, z, r * 0.99, h * 0.45 - 0.16, 6, shade(c, 1.04), 0); g.cyl(x, h - 0.1, z, r * 0.99, 0.1, 6, shade(c, 1.1), 2, r * 0.94, shade(c, 1.1));
    for (let k = 0; k < 6; k++) { const a = (k + 0.5) / 6 * Math.PI * 2, R = r * Math.cos(Math.PI / 6) + 0.01; g.push(x + Math.cos(a) * R, 0, z - Math.sin(a) * R, a + Math.PI / 2); for (let i = 0; i < 5; i++) g.box(-0.6 + i * 0.3, h * 0.12, 0, 0.12, h * 0.3, 0.03, shade(c, 0.6), 0); g.pop(); }
    return;
  }
  g.cyl(x, -1.5, z, r, h + 1.5, 6, c, 2, r * 0.94, shade(c, 1.1)); }
// a seam: a thin glowing strip between two points (goes in the glow geometry)
function seam(gl, a, b, w = 0.07) { gl.strut(a, b, w, WHITE); }
function shard(g, x, z, h, w, lean, yaw, c) { g.push(x, 0, z, yaw, lean, 0); g.pyramid(0, -0.3, 0, w, w * 0.5, h, c); g.pop(); }

// ------------------------------------------------------------------------------------------- look-buildings: fine kit
// a triangle (world points) wound to face away from O
function triO(g, A, B, C, c, O) {
  const e1x = B[0] - A[0], e1y = B[1] - A[1], e1z = B[2] - A[2], e2x = C[0] - A[0], e2y = C[1] - A[1], e2z = C[2] - A[2];
  const nx = e1y * e2z - e1z * e2y, ny = e1z * e2x - e1x * e2z, nz = e1x * e2y - e1y * e2x;
  const dx = (A[0] + B[0] + C[0]) / 3 - O[0], dy = (A[1] + B[1] + C[1]) / 3 - O[1], dz = (A[2] + B[2] + C[2]) / 3 - O[2];
  if (nx * dx + ny * dy + nz * dz >= 0) g.triW(A, B, C, c); else g.triW(A, C, B, c);
}
const quadO = (g, A, B, C, D, c, O) => { triO(g, A, B, C, c, O); triO(g, A, C, D, c, O); };
// one filled sandbag in the current frame: lying along x, its bottom on y = 0. Six-sided section (flat bottom, bulged
// sides, slumped top), the ends tucked in and lifted where the bag is tied / folded under; 42 triangles
const BAG_X = [[-0.44, 0], [0.44, 0], [0.5, 0.42], [0.3, 1], [-0.3, 1], [-0.5, 0.42]];
function bag(g, L, W, H, c, r) {
  const cy = H * 0.42, sl = r() * 0.1, rings = [[-L / 2, 0.7, 0.8], [-L * 0.32, 1, 1], [L * 0.32, 1, 1], [L / 2, 0.7, 0.8]];
  const R = rings.map(([x, sz, sy], i) => BAG_X.map(([pz, py], k) => {
    const top = k === 3 || k === 4, mid = i === 1 || i === 2;
    return g.at(x, cy + (py * H - cy) * sy - (top && mid ? H * sl : 0), pz * W * sz * (k === 2 || k === 5 ? 1 + (r() - 0.5) * 0.08 : 1));
  }));
  const O = g.at(0, cy, 0);
  for (let i = 0; i < 3; i++) for (let k = 1; k < 6; k++) { const k1 = (k + 1) % 6; quadO(g, R[i][k], R[i][k1], R[i + 1][k1], R[i + 1][k], c, O); }
  for (const [i, e] of [[0, -1], [3, 1]]) { const P = g.at(e * (L / 2 + L * 0.035), cy * 0.95, 0); for (let k = 0; k < 6; k++) triO(g, R[i][k], R[i][(k + 1) % 6], P, c, O); }
}
// bag palette: hessian / poly, a few muddy, a few sun-bleached (canvas class: the weave, no box-course pillow shading)
let _bagC = null;
const bagCols = () => _bagC || (_bagC = [0.86, 0.93, 1, 1.06, 1.12].flatMap(k => [surf(shade(SAND, k), SURF.CANVAS), surf(shade(SAND2, k), SURF.CANVAS)]).concat([surf(col(0x7a7058), SURF.CANVAS), surf(col(0xa89a78), SURF.CANVAS)]));
// a wall of bags from (x0, z0) to (x1, z1), height h: 0.15 m courses in stretcher bond, every bag a little off line
export function bagWall(g, x0, z0, x1, z1, h, r, W = 0.36) {   // (exported: ngc/look-buildings-2, the air base gate)
  const L = Math.hypot(x1 - x0, z1 - z0), BL = 0.56, n = Math.max(1, Math.round(L / BL)), bl = L / n, yaw = Math.atan2(-(z1 - z0), x1 - x0), C = bagCols(), courses = Math.max(1, Math.round(h / 0.15));
  g.push(x0, 0, z0, yaw);
  for (let k = 0; k < courses; k++) {
    const odd = k % 2, m = n - odd + (odd && n === 1 ? 1 : 0), top = k === courses - 1;
    for (let i = 0; i < m; i++) {
      const x = (odd ? bl : bl / 2) + i * bl;
      g.push(x + (r() - 0.5) * 0.04, k * 0.148, (r() - 0.5) * 0.05, (r() - 0.5) * 0.1, 0, (r() - 0.5) * 0.05);
      bag(g, bl * 1.02, W, top ? 0.15 : 0.165, C[(r() * C.length) | 0], r); g.pop();
    }
  }
  g.pop();
}
// a round pipe / tube between two local points (seg sides), optional end caps
function pipe(g, a, b, rad, seg, c, caps = 0) {
  const dx = b[0] - a[0], dy = b[1] - a[1], dz = b[2] - a[2], L = Math.hypot(dx, dy, dz); if (L < 1e-4) return g;
  g.push(a[0], a[1], a[2], Math.atan2(-dz, dx), 0, Math.atan2(dy, Math.hypot(dx, dz)) - Math.PI / 2); g.cyl(0, 0, 0, rad, L, seg, c, caps); g.pop(); return g;
}
// a polyline of pipe through points (bends drawn as plain joints)
function pipeLine(g, pts, rad, seg, c) { for (let i = 0; i + 1 < pts.length; i++) pipe(g, pts[i], pts[i + 1], rad, seg, c, 0); return g; }
// a flange / collar: a short fat ring round the pipe at a (axis along a -> b)
function flange(g, a, b, rad, c) { const dx = b[0] - a[0], dy = b[1] - a[1], dz = b[2] - a[2], L = Math.hypot(dx, dy, dz), t = 0.05 / L; pipe(g, [a[0] - dx * t, a[1] - dy * t, a[2] - dz * t], [a[0] + dx * t, a[1] + dy * t, a[2] + dz * t], rad, 8, c, 3); }
// a ring of tube (handrails, cage hoops) round the local y axis at height y: radius R, from angle a0 to a1, n pieces
function ring(g, x, y, z, R, a0, a1, n, rad, c) { for (let i = 0; i < n; i++) { const p = a0 + (a1 - a0) * i / n, q = a0 + (a1 - a0) * (i + 1) / n; pipe(g, [x + Math.cos(p) * R, y, z - Math.sin(p) * R], [x + Math.cos(q) * R, y, z - Math.sin(q) * R], rad, 4, c); } return g; }
// a UV sphere (or the top part of one, from latitude lat0 in radians), seg x rings
function sphere(g, x, y, z, R, seg, rings, c, lat0 = -Math.PI / 2, c2 = null) {
  const P = (i, j) => { const la = lat0 + (Math.PI / 2 - lat0) * j / rings, lo = i / seg * Math.PI * 2; return [x + Math.cos(la) * Math.cos(lo) * R, y + Math.sin(la) * R, z - Math.cos(la) * Math.sin(lo) * R]; };
  const O = g.at(x, y, z);
  for (let j = 0; j < rings; j++) for (let i = 0; i < seg; i++) {
    const A = g.at(...P(i, j)), B = g.at(...P(i + 1, j)), C = g.at(...P(i + 1, j + 1)), D = g.at(...P(i, j + 1)), cc = c2 && (j + i) % 2 ? c2 : c;
    if (j === rings - 1) triO(g, A, B, C, cc, O); else quadO(g, A, B, C, D, cc, O);
  }
  return g;
}
// an earth berm as a soft mound: a rounded-rectangle frustum from (w0, d0) at y0 to (w1, d1) at y1, four rings, the
// middle two bulged and jittered; the top ring and the flat top stay true (things stand on them). Earth low, turf high.
function bermFine(g, x, z, w0, d0, w1, d1, y0, y1, r, side = EARTH, top = GRASS) {
  const rr = (a, b, rc, y, jit, out) => {   // 12 points round a rounded rectangle, half sizes a, b, corner radius rc
    const P = [];
    for (const [sx, sz, a0] of [[1, 1, 0], [-1, 1, Math.PI / 2], [-1, -1, Math.PI], [1, -1, Math.PI * 1.5]]) for (let k = 0; k < 3; k++) {
      const an = a0 + k * Math.PI / 4, cx = sx * (a - rc), cz = sz * (b - rc);
      P.push([x + cx + Math.cos(an) * rc + (r() - 0.5) * jit + Math.cos(an) * out, y + (r() - 0.5) * jit * 0.6, z + cz + Math.sin(an) * rc + (r() - 0.5) * jit + Math.sin(an) * out]);
    }
    return P;
  };
  const t = [0, 0.38, 0.78, 1], hy = y1 - y0;
  const R = t.map((f, i) => rr(w0 / 2 + (w1 - w0) / 2 * f, d0 / 2 + (d1 - d0) / 2 * f, 1.4 + (0.8 - 1.4) * f, y0 + hy * (i === 2 ? 0.86 : f), i === 1 || i === 2 ? 0.35 : 0, i === 1 ? 0.25 : i === 2 ? 0.2 : 0));
  const O = [x, y0 + hy * 0.2, z], ga = g.at(...O);
  for (let i = 0; i < 3; i++) for (let k = 0; k < 12; k++) { const k1 = (k + 1) % 12, c = i === 0 ? side : i === 1 ? mixc(side, top, 0.35 + r() * 0.3) : top; quadO(g, g.at(...R[i][k]), g.at(...R[i][k1]), g.at(...R[i + 1][k1]), g.at(...R[i + 1][k]), c, ga); }
  const T = R[3], C = g.at(x, y1, z); for (let k = 0; k < 12; k++) g.triW(C, g.at(...T[(k + 1) % 12]), g.at(...T[k]), top);
}
// a wall with a trapezoid elevation (wing walls, bund walls): from local (xa, za) to (xb, zb), base y0, tops ya / yb, thickness t
function wedgeWall(g, xa, za, xb, zb, y0, ya, yb, t, c) {
  const dx = xb - xa, dz = zb - za, L = Math.hypot(dx, dz), nx = -dz / L * t / 2, nz = dx / L * t / 2;
  const A = [xa + nx, y0, za + nz], B = [xb + nx, y0, zb + nz], A2 = [xa - nx, y0, za - nz], B2 = [xb - nx, y0, zb - nz];
  const At = [A[0], ya, A[2]], Bt = [B[0], yb, B[2]], A2t = [A2[0], ya, A2[2]], B2t = [B2[0], yb, B2[2]], O = g.at((xa + xb) / 2, (y0 + Math.min(ya, yb)) / 2, (za + zb) / 2);
  quadO(g, g.at(...A), g.at(...B), g.at(...Bt), g.at(...At), c, O); quadO(g, g.at(...A2), g.at(...B2), g.at(...B2t), g.at(...A2t), c, O);
  quadO(g, g.at(...At), g.at(...Bt), g.at(...B2t), g.at(...A2t), shade(c, 1.06), O); quadO(g, g.at(...A), g.at(...At), g.at(...A2t), g.at(...A2), c, O); quadO(g, g.at(...B), g.at(...Bt), g.at(...B2t), g.at(...B2), c, O);
}
// a framed window on the plane z = zf (facing +z): frame proud of the wall, glass just behind it, a sill, a glazing bar
const GLASS_C = col(0x2b3846), GLASS_C2 = col(0x3d4e5c);
function windowF(g, cx, y0, zf, w, h, frame = WHITE, bars = 1, sill = CONC) {
  g.quad([cx - w / 2, y0, zf + 0.012], [cx + w / 2, y0, zf + 0.012], [cx + w / 2, y0 + h, zf + 0.012], [cx - w / 2, y0 + h, zf + 0.012], (cx * 7 | 0) % 2 ? GLASS_C : GLASS_C2);
  const f = 0.06; g.box(cx, y0 + h, zf, w + 2 * f, f, 0.07, frame, 1); g.box(cx - w / 2 - f / 2, y0, zf, f, h, 0.07, frame, 1); g.box(cx + w / 2 + f / 2, y0, zf, f, h, 0.07, frame, 1);
  g.box(cx, y0 - 0.06, zf + 0.03, w + 0.24, 0.06, 0.14, sill, 0);
  for (let i = 1; i <= bars; i++) g.box(cx - w / 2 + w * i / (bars + 1), y0, zf + 0.012, 0.035, h, 0.04, frame, 3);
  g.box(cx, y0 + h * 0.5, zf + 0.012, w, 0.035, 0.045, frame, 3);
}
// a framed door on the plane z = zf: casing, a leaf set 2 cm proud with two panels, a handle; steps below if `step`
function doorF(g, cx, zf, w, h, leaf, frame = WHITE, step = 0) {
  const f = 0.08; g.box(cx, h, zf, w + 2 * f, f, 0.08, frame, 1); g.box(cx - w / 2 - f / 2, 0, zf, f, h, 0.08, frame, 1); g.box(cx + w / 2 + f / 2, 0, zf, f, h, 0.08, frame, 1);
  g.box(cx, 0, zf, w, h, 0.04, leaf, 1);
  for (const [y, hh] of [[0.2, h * 0.38], [h * 0.52, h * 0.38]]) g.box(cx, y, zf + 0.025, w - 0.24, hh, 0.02, shade(leaf, 0.86), 1);
  g.box(cx + w / 2 - 0.12, 1.0, zf + 0.06, 0.03, 0.03, 0.1, STEEL, 0); g.box(cx + w / 2 - 0.12, 0.98, zf + 0.1, 0.03, 0.07, 0.03, STEEL, 0);
  if (step) g.box(cx, -step, zf + 0.35, w + 0.5, step, 0.7, CONC, 1);
}
// a prefab cabin w x H x d centred at the origin (front +z): skid sills, plywood walls with battens over the joints,
// corner trims, a felt roof slab with fascia and a drip; openings { door: [x, w], wins: [[x, w, y0, h]] } on the front,
// backWins on the back
function cabinF(g, w, H, d, c, o = {}) {
  g.box(0, -0.12, 0, w + 0.06, 0.14, d + 0.06, CONC2, 1);
  g.box(0, 0, 0, w, H, d, c, 1);
  const bat = shade(c, 0.9);
  for (let x = -w / 2 + 1.2; x < w / 2 - 0.3; x += 1.2) for (const s of [1, -1]) g.box(x, 0.02, s * (d / 2 + 0.015), 0.07, H - 0.04, 0.03, bat, 3);
  for (let z = -d / 2 + 1.2; z < d / 2 - 0.3; z += 1.2) for (const s of [1, -1]) g.box(s * (w / 2 + 0.015), 0.02, z, 0.03, H - 0.04, 0.07, bat, 3);
  for (const [sx, sz] of [[1, 1], [-1, 1], [1, -1], [-1, -1]]) g.box(sx * w / 2, 0, sz * d / 2, 0.1, H, 0.1, bat, 1);
  g.box(0, H, 0, w + 0.3, 0.12, d + 0.3, DARK, 1); g.box(0, H - 0.06, d / 2 + 0.15, w + 0.34, 0.2, 0.04, shade(c, 0.75), 0); g.box(0, H - 0.06, -d / 2 - 0.15, w + 0.34, 0.2, 0.04, shade(c, 0.75), 0);
  for (const s of [1, -1]) g.box(s * (w / 2 + 0.15), H - 0.06, 0, 0.04, 0.2, d + 0.34, shade(c, 0.75), 0);
  if (o.door) doorF(g, o.door[0], d / 2, o.door[1], 2.0, o.doorC || col(0x3a3e36), shade(c, 0.8), 0);
  for (const [x, ww, y0 = 0.95, hh = 0.9] of o.wins || []) windowF(g, x, y0, d / 2, ww, hh, shade(c, 0.8), 1, shade(c, 0.85));
  if (o.backWins) { g.push(0, 0, 0, Math.PI); for (const [x, ww, y0 = 0.95, hh = 0.9] of o.backWins) windowF(g, x, y0, d / 2, ww, hh, shade(c, 0.8), 1, shade(c, 0.85)); g.pop(); }
}

// ------------------------------------------------------------------------------------------- ngc/world-polish
// the ground under a site (main.js terrainH, set by world/life.js): fences and AA revetments follow the slope
const GROUND = { fn: null };
export function setStructGround(fn) { GROUND.fn = fn; }
// war.js's AA slots round a pad (aaSlots: repeated here, keep in step)
const aaSlotsOf = I => { const p = I.pad, r = I.cave ? 15 : 22; return p ? [0, 1, 2, 3].map(k => { const a = k * Math.PI / 2 + Math.PI / 4; return [p.x + Math.cos(a) * r, p.z + Math.sin(a) * r]; }) : []; };
function sentryBox(g, x, z, r) {   // a sentry box with a sandbag skirt and a red-and-white barrier pole leaning on it
  if (FINE) {   // look-buildings: a framed sentry hut with its windows and door, the bag skirt, a counterweighted boom on its pivot post
    g.push(x, 0, z, Math.PI / 2);
    cabinF(g, 1.4, 2.3, 1.4, OD2, { wins: [[0, 0.9, 1.1, 0.7]], door: null }); g.push(0, 0, 0, Math.PI); doorF(g, 0, 0.7, 0.75, 1.95, col(0x3a3e36), shade(OD2, 0.8), 0.12); g.pop();
    sandbags(g, -1.2, 1.0, 1.2, 1.0, 2, r);
    g.box(1.0, 0, 0.1, 0.25, 1.0, 0.25, WHITE, 1); g.box(1.0, 1.0, 0.1, 0.3, 0.12, 0.3, DARK, 0);
    for (let i = 0; i < 6; i++) pipe(g, [1.0, 1.06, -0.05 - i * 0.55], [1.0, 1.06, -0.6 - i * 0.55], 0.06, 8, i % 2 ? RED_ : WHITE, i === 5 ? 1 : 0);
    g.box(1.0, 0.86, 0.55, 0.3, 0.4, 0.4, DARK, 1); g.box(1.0, 0, -3.35, 0.2, 0.95, 0.2, WHITE, 1);   // counterweight, the rest post
    g.pop(); return;
  }
  g.push(x, 0, z, Math.PI / 2); g.box(0, 0, 0, 1.4, 2.3, 1.4, OD2, 1); g.box(0, 2.3, 0, 1.6, 0.12, 1.6, DARK, 0);
  g.quad([-0.45, 1.2, 0.71], [0.45, 1.2, 0.71], [0.45, 1.8, 0.71], [-0.45, 1.8, 0.71], col(0x2b3846));
  sandbags(g, -1.2, 1.0, 1.2, 1.0, 2, r);
  for (let i = 0; i < 6; i++) g.push(1.0, 0.95, -0.4 - i * 0.55).box(0, 0, 0, 0.12, 0.12, 0.55, i % 2 ? RED_ : WHITE, 0).pop();
  g.pop();
}
const RED_ = col(0xb02a22);
// the perimeter fence: concrete posts every 3 m, chain-link (its four line wires: the mesh itself would not read),
// three strands of barbed wire on cranked arms; round the back and sides (the front stays open to the pad), stepping
// round the pad, the AA slots and the other sites on the island
function buildFence(g, I, half) {
  const G = new Geo(), gx = g.position.x, gy = g.position.y, gz = g.position.z, yaw = g.rotation.y, c = Math.cos(yaw), s = Math.sin(yaw);
  const W = (u, v) => [gx + c * u + s * v, gz - s * u + c * v], slots = aaSlotsOf(I), pad = I.pad;
  const blocked = (u, v) => {
    const [x, z] = W(u, v);
    if (pad && Math.hypot(x - pad.x, z - pad.z) < (pad.r || 8.5) + 5) return true;
    if (slots.some(([sx, sz]) => Math.hypot(x - sx, z - sz) < 7)) return true;
    for (const o of I.structs || []) { if (o.kind === 'aa' || o.mesh === g) continue; if (Math.hypot(x - o.x, z - o.z) < (o.r || 8) + 2.5) return true; }
    return false;
  };
  const hAt = (u, v) => { const [x, z] = W(u, v); return GROUND.fn(x, z) - gy; };
  const runs = [[[-half, half * 0.45], [-half, -half]], [[-half, -half], [half, -half]], [[half, -half], [half, half * 0.45]]];
  const POST = CONC2, WIRE = col(0x8a9094), net = new Net(0.11);
  let n = 0;
  for (const [[u0, v0], [u1, v1]] of runs) {
    const L = Math.hypot(u1 - u0, v1 - v0), k = Math.max(1, Math.round(L / 3));
    let prev = null;
    for (let i = 0; i <= k; i++) {
      const u = u0 + (u1 - u0) * i / k, v = v0 + (v1 - v0) * i / k;
      if (blocked(u, v)) { prev = null; continue; }
      const y = hAt(u, v);
      const ou = -(v1 - v0) / L, ov = (u1 - u0) / L;   // outward (left of the run, which goes round clockwise)
      if (FINE) {   // look-buildings: a tapered concrete post with its cranked top, chain-link panels (alpha mesh), line and
        // tension wires, three barbed strands; a raking strut at each run end; a swung-open gate at the open front
        const ya = Math.atan2(-(v1 - v0), u1 - u0);
        G.push(u, y, v, ya); G.box(0, -0.4, 0, 0.13, 2.45, 0.13, POST, 1); G.box(0, 2.0, 0, 0.11, 0.05, 0.11, shade(POST, 0.9), 0); G.pop();
        G.strut([u, y + 2.0, v], [u - ou * 0.45, y + 2.45, v - ov * 0.45], 0.08, POST);
        const ends = i === 0 || i === k || blocked(u0 + (u1 - u0) * (i + 1) / k, v0 + (v1 - v0) * (i + 1) / k) || !prev;
        if (ends) { const d = i === 0 || !prev ? 1 : -1; G.strut([u, y + 1.6, v], [u + d * (u1 - u0) / L * 1.4, hAt(u + d * (u1 - u0) / L * 1.4, v + d * (v1 - v0) / L * 1.4) + 0.05, v + d * (v1 - v0) / L * 1.4], 0.1, POST); }
        if (prev) {
          net.quad([prev.u, prev.y + 0.04, prev.v], [u, y + 0.04, v], [u, y + 1.95, v], [prev.u, prev.y + 1.95, prev.v]);
          for (const h of [0.05, 1.0, 1.95]) G.strut([prev.u, prev.y + h, prev.v], [u, y + h, v], 0.012, WIRE);
          for (const q of [0.15, 0.29, 0.43]) G.strut([prev.u - ou * q, prev.y + 2.0 + q, prev.v - ov * q], [u - ou * q, y + 2.0 + q, v - ov * q], 0.01, DARK);
        }
        n++; prev = { u, v, y }; continue;
      }
      G.box(u, y - 0.3, v, 0.14, 2.75, 0.14, POST, 1); n++;
      G.strut([u, y + 2.4, v], [u - ou * 0.4, y + 2.75, v - ov * 0.4], 0.05, POST);
      if (prev) {
        for (const h of [0.1, 0.8, 1.5, 2.2]) G.strut([prev.u, prev.y + h, prev.v], [u, y + h, v], 0.025, WIRE);
        for (const q of [0.15, 0.27, 0.39]) G.strut([prev.u - ou * q, prev.y + 2.4 + q * 0.85, prev.v - ov * q], [u - ou * q, y + 2.4 + q * 0.85, v - ov * q], 0.018, DARK);
      }
      prev = { u, v, y };
    }
  }
  if (!n) return null;
  if (!FINE) return mesh(G);
  // the gate: tube posts at the front end of the first run and a leaf (tube frame, chain-link) standing open
  const gu = -half, gv = half * 0.45;
  if (!blocked(gu, gv)) {
    const y = hAt(gu, gv), gl = 3.2;   // the leaf swung open, out and forward
    const P0 = [gu, y, gv + 0.15], P1 = [gu - gl * 0.55, y, gv + 0.15 + gl * 0.83];
    G.cyl(gu, y - 0.3, gv + 0.15, 0.06, 2.4, 8, STEEL, 2); G.cyl(gu, y + 2.1, gv + 0.15, 0.075, 0.05, 8, STEEL, 2);
    const gy0 = hAt(P1[0], P1[2]);
    for (const h of [0.08, 1.9]) pipe(G, [P0[0], y + h, P0[2]], [P1[0], gy0 + h, P1[2]], 0.03, 5, STEEL);
    pipe(G, [P1[0], gy0 + 0.08, P1[2]], [P1[0], gy0 + 1.9, P1[2]], 0.03, 5, STEEL); pipe(G, [P0[0], y + 0.08, P0[2]], [P1[0], gy0 + 1.9, P1[2]], 0.02, 4, STEEL);
    for (const h of [0.6, 1.3]) G.cyl(P0[0], y + h, P0[2] + 0.02, 0.05, 0.12, 6, DARK, 3);
    net.quad([P0[0], y + 0.1, P0[2]], [P1[0], gy0 + 0.1, P1[2]], [P1[0], gy0 + 1.88, P1[2]], [P0[0], y + 1.88, P0[2]]);
  }
  const grp = new THREE.Group(); grp.add(meshS(G)); const nm = net.mesh(); if (nm) grp.add(nm); return grp;
}
// the AA emplacements on an island's slots, [[x, z, gapA]...] (world/life.js places them; side 1: dug in, side 2:
// machine plates), merged: two meshes an island
export function buildAASite(hf, slots) {
  const g = new THREE.Group(), X0 = slots[0][0], Z0 = slots[0][1], Y0 = hf(X0, Z0); g.position.set(X0, Y0, Z0);
  const HU = new Geo(), RW = new Geo(), GL = new Geo(), r = rng(((X0 * 7) | 0) ^ ((Z0 * 13) | 0));
  for (const [x, z, gapA] of slots) {
  HU.push(x - X0, 0, z - Z0); RW.push(x - X0, 0, z - Z0); GL.push(x - X0, 0, z - Z0);
  const R0 = 4.4, R1 = 6.2, n = 16, h = (a, R) => hf(x + Math.cos(a) * R, z + Math.sin(a) * R) - Y0;
  for (let i = 0; i < n; i++) {
    const a0 = i / n * Math.PI * 2, a1 = (i + 1) / n * Math.PI * 2, am = (a0 + a1) / 2;
    if (Math.abs(Math.atan2(Math.sin(am - gapA), Math.cos(am - gapA))) < 0.5) continue;   // the way in, from the pad side
    const P = (a, R, dy) => [Math.cos(a) * R, h(a, R) + dy, Math.sin(a) * R];
    const i0 = P(a0, R0, 1.0), i1 = P(a1, R0, 1.0), b0 = P(a0, R0, -0.3), b1 = P(a1, R0, -0.3), t0 = P(a0, R0 + 0.7, 1.05), t1 = P(a1, R0 + 0.7, 1.05), o0 = P(a0, R1, -0.15), o1 = P(a1, R1, -0.15);
    HU.faceW(b0, b1, i1, i0, EARTH, -Math.cos(am), 0, -Math.sin(am));
    HU.faceW(i0, i1, t1, t0, GRASS, 0, 1, 0); HU.faceW(t0, t1, o1, o0, i % 2 ? GRASS : EARTH, Math.cos(am), 0.8, Math.sin(am));
    const m0 = P(am, R0 + 0.35, 1.0);   // a row of sandbags along the lip
    HU.push(m0[0], m0[1], m0[2], -am - Math.PI / 2); if (FINE) bagWall(HU, -1.15, 0, 1.15, 0, 0.3, r); else for (let k = 0; k < 3; k++) HU.box(-0.85 + k * 0.6, 0, 0, 0.56, 0.28, 0.4, k % 2 ? SAND : SAND2, 1); HU.pop();
    // RUNAWAY: a ring of leaning ceramic plates
    if (i % 2 === 0) { const p = P(am, R0 + 0.4, -0.2); RW.push(p[0], p[1], p[2], -am + Math.PI / 2, -0.25, 0); RW.box(0, 0, 0, 2.2, 1.6, 0.25, i % 4 ? CER : CER2, 1); RW.pop(); const q = P(am, R0 + 0.25, 1.35); GL.strut([q[0] - Math.sin(am) * 0.9, q[1], q[2] + Math.cos(am) * 0.9], [q[0] + Math.sin(am) * 0.9, q[1], q[2] - Math.cos(am) * 0.9], 0.06, WHITE); }
  }
  // ready-use ammunition and a camouflage-netted crew shelter outside the ring, away from the pad
  const ba = gapA + Math.PI, bx = Math.cos(ba) * (R1 + 2.2), bz = Math.sin(ba) * (R1 + 2.2), by = h(ba, R1 + 2.2);
  HU.push(bx, by, bz, -ba); if (FINE) cratesF(HU, -1.2, 0, r, 5); else for (let k = 0; k < 5; k++) HU.box(-1.2 + (k % 3) * 0.9, Math.floor(k / 3) * 0.32, 0, 0.8, 0.3, 0.45, k % 2 ? OD : OD2, 1); HU.pop();
  const ca = gapA + Math.PI * 0.6, cx = Math.cos(ca) * (R1 + 3.5), cz = Math.sin(ca) * (R1 + 3.5), cy = h(ca, R1 + 3.5);
  HU.push(cx, cy, cz, -ca); camoNet(HU, 0, 0, 3.2, 3.2, 2.0, r); HU.box(0, 0, 0, 2.2, 0.9, 1.8, OD2, 1); HU.pop();
  HU.pop(); RW.pop(); GL.pop();
  }
  HU.weatherAll(-1, 1.6, 0.22, 0.08);
  const hu = HI ? meshS(HU) : mesh(HU), glowMat = mats().glow.clone(), rw = new THREE.Group(); rw.add(mesh(RW), new THREE.Mesh(geoFrom(GL.build()), glowMat));
  g.add(hu, rw); hu.visible = false; rw.visible = false;
  g.userData = { setSide(side) { hu.visible = side === 1; rw.visible = side === 2; } };
  return g;
}
// ------------------------------------------------------------------------------------------- the four kinds
// each returns { human: { solid: Geo, mil: Geo, civ: Geo, parts }, rw: { solid, glow, parts }, ruinH: Geo, ruinR: Geo,
//                shards: Geo, damageH: Geo, h, r, stackTops }
function buildHQ(r) {
  if (FINE) return buildHQFine(r);
  const H = new Geo(), mil = new Geo(), civ = new Geo(), dmg = new Geo();
  berm(H, 0, -1, 17, 13, 11, 8, -0.5, 3.0);                       // the bunker under its earth berm
  H.box(0, -0.4, 5.4, 8.4, 3.0, 1.4, CONC, 1); H.box(0, 2.6, 5.4, 8.8, 0.35, 1.8, CONC2, 0);   // concrete face
  H.quad([-1.0, 0, 6.12], [1.0, 0, 6.12], [1.0, 2.2, 6.12], [-1.0, 2.2, 6.12], col(0x3a3e36));  // blast door
  for (const x of [-3, 3]) H.quad([x - 0.8, 1.5, 6.12], [x + 0.8, 1.5, 6.12], [x + 0.8, 1.75, 6.12], [x - 0.8, 1.75, 6.12], BLACK);   // embrasures
  H.box(0, 0, 6.3, 2.4, 0.15, 1.2, CONC2, 1);
  // the hut on top: a prefab cabin with windows and a door
  H.push(-1, 3, -1.5); H.box(0, 0, 0, 6.2, 2.6, 2.6, OD2, 1); H.box(0, 2.6, 0, 6.5, 0.15, 2.9, DARK, 0);
  for (const x of [-2, 0, 2]) H.quad([x - 0.5, 1.0, 1.32], [x + 0.5, 1.0, 1.32], [x + 0.5, 1.9, 1.32], [x - 0.5, 1.9, 1.32], col(0x2b3846));
  H.quad([2.5, 0, 1.32], [3.0, 0, 1.32], [3.0, 2.1, 1.32], [2.5, 2.1, 1.32], col(0x3a3e36)); H.pop();
  // antennas: a guyed lattice mast and two whips; HF wire to the mast
  const mast = new Geo(); for (let i = 0; i < 4; i++) mast.strut([3.5 + (i % 2) * 0.5, 3 + (i >> 1) * 0, -2.5 + (i >> 1) * 0.5], [3.75, 15, -2.25], 0.08, STEEL);
  for (let y = 4; y < 15; y += 2) mast.box(3.75, y, -2.25, 0.5, 0.06, 0.5, STEEL, 0);
  mast.strut([-3.6, 3, -2.2], [-3.6, 10, -2.2], 0.05, DARK); mast.strut([1.6, 5.6, -1.6], [1.6, 12, -1.6], 0.04, DARK);
  // flag pole at the front corner (the flag itself is a separate, team-coloured mesh)
  H.cyl(-5.4, 0, 6.6, 0.07, 9.5, 5, WHITE, 0); H.cyl(-5.4, 9.5, 6.6, 0.14, 0.14, 6, col(0xd8b030), 2);
  stripe(H, 0, 2.95, 6.16, 8.8, 0.25, 0.02, WHITE);   // the band above the door (team colour mesh sits on it)
  // the task force's clutter: sandbagged entrance, jeep, M35 under a camo net, generator, drums, floodlight
  sandbags(mil, -4.5, 7.2, -1.4, 7.6, 3, r); sandbags(mil, 1.4, 7.6, 4.5, 7.2, 3, r); sandbags(mil, -6.5, 3, -6.8, 7, 2, r);
  jeep(mil, 7.5, 6.5, 0.3); deuce(mil, -9.5, 1.5, 0.1); camoNet(mil, -9.5, 1.0, 5, 8.5, 3.6, r); generator(mil, 7, 1.5, 1.2); drums(mil, 8.5, -2, 5, r); floodlight(mil, 6.5, -5);
  // the islanders': a Land Rover, a notice board, flower tubs
  landRover(civ, 7, 6, 0.4); civ.cyl(4.5, 0, 7.5, 0.06, 1.6, 4, WOODC, 0); civ.box(4.5, 1.2, 7.5, 1.4, 0.9, 0.06, col(0x2a5a2a), 0);
  for (const x of [-3.5, 3.5]) { civ.cyl(x, 0, 7.6, 0.45, 0.5, 8, CONC2, 2); civ.blob(x, 0.75, 7.6, 0.45, 0.3, 0.45, col(0xc84a6a), col(0x4a8a3a)); }
  // damage: scorched face, the hut's roof blown, sandbags scattered
  dmg.box(-1.5, 0.6, 6.13, 3.2, 1.6, 0.03, CHAR, 1); dmg.box(-1, 5.65, -1.5, 3.5, 0.06, 2.7, CHAR, 0); dmg.box(2.3, 2.9, 5.0, 2.5, 0.2, 1.4, CHAR2, 1);
  dmg.strut([3.75, 3, -2.25], [11, 1.2, -7], 0.12, STEEL); dmg.strut([-3.6, 3, -2.2], [-3.2, 7, -2.0], 0.05, DARK);   // the mast blown over
  // ruin: the berm cratered, the face collapsed, the hut a burnt frame, vehicles burnt out
  const ruin = new Geo(); berm(ruin, 0, -1, 17, 13, 10, 7, -0.5, 1.8, col(0x4a4434), col(0x3e3a2e));
  for (let i = 0; i < 9; i++) ruin.push((r() - 0.5) * 9, 0, 4 + r() * 3, r() * 6, (r() - 0.5) * 0.6, (r() - 0.5) * 0.6).box(0, -0.2, 0, 0.8 + r() * 2.2, 0.4 + r() * 1.0, 0.6 + r() * 1.2, r() < 0.5 ? CONC2 : CHAR2, 1).pop();
  ruin.push(-1, 1.8, -1.5, 0.3, 0.25, 0.1).box(0, 0, 0, 6, 0.9, 2.6, CHAR, 1).pop(); ruin.strut([3.5, 1.5, -2.5], [12, 0.3, -4], 0.15, CHAR);   // the mast fell
  ruin.cyl(-5.4, 0, 6.6, 0.07, 4.5, 5, CHAR, 0);
  return { H, mil, civ, mast, dmg, ruin, flagAt: [-5.4, 9.2, 6.6], bandAt: [0, 2.95, 6.2, 8.8], h: 12, r: 8, rw: rwHQ(r) };
}
// a guyed triangular lattice mast: three tube legs tapering from w0 to w1, zig-zag bracing every bay, a platform-less top
function latticeMast(g, x, y0, z, Hm, w0, w1, c, bay = 0.7) {
  const leg = (k, t) => { const R = (w0 + (w1 - w0) * t) / Math.sqrt(3), a = k * Math.PI * 2 / 3 + Math.PI / 6; return [x + Math.cos(a) * R, y0 + Hm * t, z - Math.sin(a) * R]; };
  for (let k = 0; k < 3; k++) pipe(g, leg(k, 0), leg(k, 1), 0.035, 5, c);
  const n = Math.round(Hm / bay);
  for (let i = 0; i < n; i++) for (let k = 0; k < 3; k++) { const t0 = i / n, t1 = (i + 1) / n, k1 = (k + 1) % 3; g.strut(leg(k, t0), leg(k1, t1), 0.022, c); g.strut(leg(k, t1), leg(k1, t1), 0.022, c); }
  return (k, t) => leg(k, t);
}
function buildHQFine(r) {
  const H = new Geo(), mil = new Geo(), civ = new Geo(), dmg = new Geo();
  const hB = (x, z) => Math.max(0, 3 - 3.5 * Math.max(Math.min(1, Math.max(0, (Math.abs(x) - 5.5) / 3)), Math.min(1, Math.max(0, (Math.abs(z + 1) - 4) / 2.5))));
  bermFine(H, 0, -1, 17, 13, 11, 8, -0.5, 3.0, r);
  // the poured face: piers and spandrels round a recessed door and two embrasures (real openings), the roof slab
  // with its drip and a parapet upstand, wing walls holding the berm back
  const FC = CONC, FC2 = CONC2, y0 = -0.4, zf = 6.1, zb = 4.7, dep = zf - zb, zc = (zf + zb) / 2;
  const bx = (xa, xb, ya, yb, c = FC, sk = 1) => H.box((xa + xb) / 2, ya, zc, xb - xa, yb - ya, dep, c, sk);
  for (const s of [-1, 1]) {
    bx(s > 0 ? 3.8 : -4.2, s > 0 ? 4.2 : -3.8, y0, 2.6); bx(s > 0 ? 1.1 : -2.2, s > 0 ? 2.2 : -1.1, y0, 2.6);
    bx(s > 0 ? 2.2 : -3.8, s > 0 ? 3.8 : -2.2, y0, 1.5); bx(s > 0 ? 2.2 : -3.8, s > 0 ? 3.8 : -2.2, 1.75, 2.6, FC, 0);
    // the embrasure: splayed cheeks inside the slot and a dark back (a firing port into the bunker)
    H.quad([s * 3 - 0.8, 1.5, zf - 0.7], [s * 3 + 0.8, 1.5, zf - 0.7], [s * 3 + 0.8, 1.75, zf - 0.7], [s * 3 - 0.8, 1.75, zf - 0.7], BLACK);
    H.box(s * 3, 1.42, zf + 0.04, 1.8, 0.08, 0.12, FC2, 0);   // the cill, weathered
    wedgeWall(H, s * 4.2, zf - 0.15, s * 6.9, zf - 2.0, y0, 2.6, 0.2, 0.3, FC2);   // wing wall
  }
  bx(-1.1, 1.1, 2.3, 2.6, FC, 0);   // lintel
  H.box(0, 2.6, 5.4, 8.8, 0.35, 1.8, FC2, 0); H.box(0, 2.55, 6.24, 8.8, 0.05, 0.06, shade(FC2, 0.8), 0);   // roof slab, drip groove
  H.box(0, 2.95, 6.07, 8.8, 0.2, 0.16, FC2, 0);   // parapet upstand (the team band is painted on its face)
  // the blast door: recessed 0.3 m, a steel leaf with stiffeners, three hinges, a locking lever; the steel frame
  const DOORC = col(0x3a3e36), dz = zf - 0.3;
  H.quad([-1.1, 0, dz - 0.01], [1.1, 0, dz - 0.01], [1.1, 2.3, dz - 0.01], [-1.1, 2.3, dz - 0.01], DARK);
  H.box(0, 0, dz + 0.03, 1.9, 2.2, 0.08, DOORC, 1);
  for (const y of [0.45, 1.1, 1.75]) H.box(0, y, dz + 0.08, 1.78, 0.09, 0.05, shade(DOORC, 0.9), 1);
  for (const y of [0.3, 1.1, 1.9]) H.cyl(-0.96, y, dz + 0.1, 0.045, 0.22, 6, DARK, 3);
  H.box(0.72, 1.0, dz + 0.13, 0.06, 0.38, 0.06, STEEL, 0); H.box(0.62, 1.15, dz + 0.17, 0.3, 0.05, 0.05, STEEL, 0);
  for (const s of [-1, 1]) H.box(s * 1.07, 0, zf - 0.15, 0.07, 2.3, 0.3, STEEL, 1); H.box(0, 2.24, zf - 0.15, 2.2, 0.07, 0.3, STEEL, 1);
  // step and apron with a drain grating; a bulkhead lamp in its cage over the door; a conduit up the face; signs
  H.box(0, 0, 6.3, 2.4, 0.15, 1.2, FC2, 1); H.box(0, -0.02, 7.3, 3.2, 0.06, 0.9, FC2, 1); H.box(0, 0.04, 6.95, 2.2, 0.02, 0.12, BLACK, 0);
  H.box(0, 2.42, zf + 0.06, 0.32, 0.18, 0.12, DARK, 0); H.box(0, 2.45, zf + 0.125, 0.22, 0.1, 0.01, col(0xf0eccc), 0);
  pipe(H, [-2.0, -0.2, zf + 0.04], [-2.0, 2.6, zf + 0.04], 0.025, 5, STEEL); H.box(-2.0, 1.2, zf + 0.06, 0.16, 0.22, 0.08, DARK, 0);
  H.box(1.65, 1.35, zf + 0.01, 0.6, 0.42, 0.02, WHITE, 0); H.box(1.65, 1.62, zf + 0.022, 0.6, 0.1, 0.01, col(0xa8281e), 0);
  // pipe handrail along the front of the roof, the conduit run to the mast
  for (let i = 0; i <= 6; i++) pipe(H, [-4.2 + i * 1.4, 2.95, 5.9], [-4.2 + i * 1.4, 4.05, 5.9], 0.025, 5, STEEL);
  for (const y of [3.6, 4.05]) pipe(H, [-4.2, y, 5.9], [4.2, y, 5.9], 0.022, 5, STEEL);
  // the cabin on top: a prefab with battens, framed windows, a door and its step, a stove pipe
  H.push(-1, 3, -1.5);
  cabinF(H, 6.2, 2.6, 2.6, OD2, { door: [1.45, 0.85], wins: [[-2.2, 1.0], [-0.5, 1.0], [2.65, 0.5, 1.1, 0.7]], backWins: [[0, 1.2]] });
  H.box(1.45, -0.02, 1.7, 1.2, 0.14, 0.8, CONC2, 1);
  pipe(H, [-2.6, 2.6, -0.6], [-2.6, 3.5, -0.6], 0.07, 8, DARK, 2); H.cyl(-2.6, 3.5, -0.6, 0.16, 0.04, 8, DARK, 3); H.cyl(-2.6, 3.58, -0.6, 0.12, 0.12, 8, DARK, 2, 0.02);
  H.box(2.9, 1.9, -1.32, 0.5, 0.35, 0.25, col(0x8a8e88), 1);   // air conditioner on the back wall
  H.pop();
  // the antennas: a guyed triangular lattice mast (12 m) with an HF whip and VHF dipoles on its head; two whips on
  // insulated bases; a wire doublet from the mast head to the whip on the left
  const mast = new Geo(), legs = latticeMast(mast, 3.75, 3, -2.25, 12, 0.55, 0.32, STEEL);
  mast.box(3.75, 2.9, -2.25, 0.9, 0.2, 0.9, FC2, 1);
  pipe(mast, [3.75, 15, -2.25], [3.75, 18, -2.25], 0.025, 4, DARK); for (const a of [0, 2.1, 4.2]) mast.strut([3.75, 14.6, -2.25], [3.75 + Math.cos(a) * 0.9, 14.1, -2.25 - Math.sin(a) * 0.9], 0.02, DARK);
  mast.box(3.75, 15.0, -2.25, 0.3, 0.06, 0.3, STEEL, 0);
  for (const [a, ad] of [[0.2, 10], [2.2, 10], [4.6, 7.9]]) {   // anchors on flat ground past the berm, the third on the bunker roof
    const ax = 3.75 + Math.cos(a) * ad, az = -2.25 - Math.sin(a) * ad, ay = Math.abs(ax) < 4.3 && az > 4.6 ? 2.95 : hB(ax, az);
    mast.box(ax, ay - 0.3, az, 0.6, 0.45, 0.6, FC2, 1);
    for (const t of [0.5, 0.97]) { const k = Math.round(((a / (Math.PI * 2 / 3)) + 3) % 3) % 3, p = legs(k, t); mast.strut([ax, ay + 0.15, az], p, 0.012, DARK); }
  }
  for (const [x, z, h0, h1] of [[-3.6, -2.2, 3, 10], [1.6, -1.6, 5.75, 12]]) { mast.cyl(x, h0, z, 0.09, 0.3, 6, col(0xd8d4c0), 3); mast.cyl(x, h0 + 0.3, z, 0.03, h1 - h0 - 0.3, 5, DARK, 0, 0.008); }
  mast.strut([3.75, 14.8, -2.25], [-3.6, 9.6, -2.2], 0.01, DARK);
  // the flag pole: a tapered white pole on a plinth, the gilded truck, the halyard and its cleat
  H.box(-5.4, -0.1, 6.6, 0.6, 0.3, 0.6, FC2, 1); H.cyl(-5.4, 0.2, 6.6, 0.075, 9.3, 8, WHITE, 0, 0.045);
  sphere(H, -5.4, 9.6, 6.6, 0.12, 8, 4, col(0xd8b030)); H.strut([-5.33, 1.3, 6.6], [-5.36, 9.45, 6.6], 0.008, col(0xd8d4c8)); H.box(-5.32, 1.25, 6.6, 0.03, 0.18, 0.05, STEEL, 0);
  // the task force's clutter: sandbagged blast walls either side of the door, jeep, M35 under a camo net, generator, drums, floodlight
  sandbags(mil, -4.5, 7.2, -1.4, 7.6, 3, r); sandbags(mil, 1.4, 7.6, 4.5, 7.2, 3, r); sandbags(mil, -6.5, 3, -6.8, 7, 2, r);
  jeep(mil, 7.5, 6.5, 0.3); deuce(mil, -9.5, 1.5, 0.1); camoNet(mil, -9.5, 1.0, 5, 8.5, 3.6, r); generator(mil, 7, 1.5, 1.2); drums(mil, 8.5, -2, 5, r); floodlight(mil, 6.5, -5);
  // the islanders': a Land Rover, a notice board, flower tubs
  landRover(civ, 7, 6, 0.4); for (const x of [3.9, 5.1]) civ.cyl(x, 0, 7.5, 0.05, 1.7, 6, WOODC, 0); civ.box(4.5, 1.15, 7.5, 1.4, 0.85, 0.05, col(0x2a5a2a), 0); civ.box(4.5, 1.25, 7.53, 1.2, 0.6, 0.01, col(0xe8e4d4), 0); civ.box(4.5, 2.0, 7.5, 1.6, 0.06, 0.25, WOODC, 0);
  for (const x of [-3.5, 3.5]) { civ.cyl(x, 0, 7.6, 0.45, 0.5, 12, CONC2, 2, 0.5); civ.cyl(x, 0.5, 7.6, 0.5, 0.06, 12, CONC2, 3); civ.blob(x, 0.75, 7.6, 0.45, 0.3, 0.45, col(0xc84a6a), col(0x4a8a3a)); }
  // damage: scorched face, the cabin's roof burnt, the parapet broken, the mast blown over
  dmg.box(-1.5, 0.6, 6.13, 3.2, 1.6, 0.03, CHAR, 1); dmg.box(-1, 5.73, -1.5, 3.5, 0.06, 2.7, CHAR, 0); dmg.box(2.3, 3.0, 5.6, 2.5, 0.2, 1.0, CHAR2, 1);
  dmg.box(-1, 3.4, -0.17, 2.2, 1.2, 0.02, CHAR, 0);
  dmg.strut([3.75, 3, -2.25], [11, 1.2, -7], 0.12, STEEL); dmg.strut([-3.6, 3, -2.2], [-3.2, 7, -2.0], 0.05, DARK);
  // ruin: the berm cratered, the face collapsed, the cabin a burnt frame, the mast fallen
  const ruin = new Geo(); bermFine(ruin, 0, -1, 17, 13, 10, 7, -0.5, 1.8, r, col(0x4a4434), col(0x3e3a2e));
  for (let i = 0; i < 14; i++) ruin.push((r() - 0.5) * 9, 0, 4 + r() * 3, r() * 6, (r() - 0.5) * 0.6, (r() - 0.5) * 0.6).box(0, -0.2, 0, 0.5 + r() * 2.0, 0.3 + r() * 0.9, 0.4 + r() * 1.1, r() < 0.5 ? CONC2 : CHAR2, 1).pop();
  for (const s of [-1, 1]) ruin.box(s * 3.4, -0.4, 5.4, 1.6, 1.2 + r(), 1.4, CONC2, 1);
  ruin.push(-1, 1.8, -1.5, 0.3, 0.25, 0.1); for (const [x, z] of [[-3, -1.2], [3, -1.2], [-3, 1.2], [3, 1.2], [0, 1.2]]) ruin.box(x, 0, z, 0.1, 0.8 + r() * 1.2, 0.1, CHAR, 1); ruin.box(0, 0, 0, 6, 0.3, 2.6, CHAR, 1); ruin.pop();
  ruin.strut([3.5, 1.5, -2.5], [12, 0.3, -4], 0.15, CHAR); ruin.cyl(-5.4, 0, 6.6, 0.07, 4.5, 5, CHAR, 0);
  return { H, mil, civ, mast, dmg, ruin, flagAt: [-5.4, 9.2, 6.6], bandAt: [0, 2.95, 6.2, 8.8], h: 12, r: 8, rw: rwHQ(r) };
}
function rwHQ(r) {
  const S = new Geo(), G = new Geo();
  hexPlinth(S, 0, 0, 7.5, 0.8, COMP);
  slab(S, -1, 0, 7, 6, 14, 1.2, -0.6, 0.55, CER);                 // the main monolith, leaning
  slab(S, 3.6, 1.4, 3.2, 3.6, 6.5, -0.5, 0.4, 0.6, COMP2, CER2); // a dark annex
  slab(S, -4.2, -2, 2.4, 2.4, 4.5, 0.4, 0.3, 0.5, CER2);
  S.box(0.2, 14, -0.6, 2.4, 0.4, 2.0, COMP, 0);                   // sensor head
  for (let i = 0; i < 3; i++) S.push(-0.5 + i * 0.7, 14.4, -0.6 + (i - 1) * 0.4).blob(0, 0.3, 0, 0.32, 0.32, 0.32, COMP2, DARK).pop();
  for (const s of [-1, 1]) S.push(s * 2.6, 4, 0, 0, 0, s * 0.35).box(0, 0, 0, 0.12, 6, 2.6, COMP, 1).pop();   // fins
  // seams: up the monolith's edges and round the plinth
  for (const [x, z] of [[-4.5, -3], [2.5, -3], [2.5, 3], [-4.5, 3]]) seam(G, [x, 0.8, z], [x * 0.55 + 0.2, 14, z * 0.55 - 0.6], 0.08);
  for (let i = 0; i < 6; i++) { const a0 = i / 6 * Math.PI * 2, a1 = (i + 1) / 6 * Math.PI * 2; seam(G, [Math.cos(a0) * 7.6, 0.85, -Math.sin(a0) * 7.6], [Math.cos(a1) * 7.6, 0.85, -Math.sin(a1) * 7.6], 0.1); }
  for (let i = 0; i < 3; i++) G.push(-0.5 + i * 0.7, 14.45, -0.27 + (i - 1) * 0.4).box(0, 0, 0, 0.12, 0.12, 0.12, WHITE, 0).pop();
  const ruin = new Geo(); hexPlinth(ruin, 0, 0, 7.5, 0.6, DEADC);
  slab(ruin, -1, 0, 7, 6, 3.8, 0.4, -0.2, 0.75, DEADC); for (let i = 0; i < 7; i++) shard(ruin, -1 + (r() - 0.5) * 6, (r() - 0.5) * 5, 1.5 + r() * 3.5, 1 + r(), (r() - 0.5) * 0.8, r() * 6, i % 2 ? DEADC : COMP);
  const core = new Geo(); core.push(0, 0, 0).blob(0, 0, 0, 0.9, 1.5, 0.9, WHITE).pop();   // the node's core, floating over it
  return { S, G, ruin, core, coreAt: [0.2, 17.5, -0.6] };
}
// look-buildings: a vertical fixed-roof fuel tank: concrete ring base, welded shell courses, cone roof, roof handrail,
// a caged ladder on the `la` side (angle), the vent gooseneck, a manway, the level gauge board
function tankF(g, x, z, R, Hs, la, c) {
  g.cyl(x, -0.2, z, R + 0.3, 0.45, 24, CONC, 2);
  g.cyl(x, 0.25, z, R, Hs, 24, c, 0);
  for (let y = 0.25 + 1.1; y < 0.25 + Hs - 0.3; y += 1.1) g.cyl(x, y, z, R + 0.008, 0.025, 24, shade(c, 0.9), 0);
  const top = 0.25 + Hs; g.cyl(x, top, z, R + 0.03, 0.08, 24, shade(c, 0.88), 0); g.cyl(x, top + 0.08, z, R + 0.03, 0.42, 24, shade(c, 0.95), 2, 0.55);
  for (let i = 0; i < 12; i++) { const a = i / 12 * Math.PI * 2; pipe(g, [x + Math.cos(a) * (R - 0.08), top + 0.08, z - Math.sin(a) * (R - 0.08)], [x + Math.cos(a) * (R - 0.08), top + 1.15, z - Math.sin(a) * (R - 0.08)], 0.022, 4, STEEL); }
  for (const y of [top + 0.62, top + 1.15]) ring(g, x, y, z, R - 0.08, 0, Math.PI * 2, 16, 0.022, STEEL);
  // the ladder and its cage (hoops from 2.2 m up), turned to face out at angle la
  const lx = x + Math.cos(la) * (R + 0.25), lz = z - Math.sin(la) * (R + 0.25), tx = -Math.sin(la), tz = -Math.cos(la), ox = Math.cos(la), oz = -Math.sin(la);
  for (const s of [-1, 1]) pipe(g, [lx + tx * s * 0.22, 0.2, lz + tz * s * 0.22], [lx + tx * s * 0.22, top + 1.15, lz + tz * s * 0.22], 0.025, 4, STEEL);
  for (let y = 0.5; y < top + 0.9; y += 0.3) g.strut([lx - tx * 0.22, y, lz - tz * 0.22], [lx + tx * 0.22, y, lz + tz * 0.22], 0.025, STEEL);
  const cx = lx + ox * 0.36, cz = lz + oz * 0.36;
  for (let y = 2.2; y < top + 1.0; y += 0.7) for (let k = 0; k < 6; k++) { const a0 = la - Math.PI / 2 - 0.3 + k / 6 * (Math.PI + 0.6), a1 = la - Math.PI / 2 - 0.3 + (k + 1) / 6 * (Math.PI + 0.6); g.strut([cx + Math.cos(a0) * 0.38, y, cz - Math.sin(a0) * 0.38], [cx + Math.cos(a1) * 0.38, y, cz - Math.sin(a1) * 0.38], 0.02, STEEL); }
  for (const a of [la - 0.9, la, la + 0.9]) g.strut([cx + Math.cos(a) * 0.38, 2.2, cz - Math.sin(a) * 0.38], [cx + Math.cos(a) * 0.38, top + 0.9, cz - Math.sin(a) * 0.38], 0.02, STEEL);
  // the vent and its gooseneck at the crown, a manway on the shell, the gauge board
  pipe(g, [x, top + 0.45, z], [x, top + 0.95, z], 0.08, 8, STEEL); pipe(g, [x, top + 0.95, z], [x + 0.25, top + 0.85, z], 0.08, 8, STEEL); g.cyl(x + 0.25, top + 0.6, z, 0.13, 0.25, 8, STEEL, 3);
  const ma = la + 2.2; g.push(x + Math.cos(ma) * R, 0.95, z - Math.sin(ma) * R, ma); g.push(0, 0, 0, 0, 0, Math.PI / 2); g.cyl(0, -0.08, 0, 0.32, 0.12, 12, shade(c, 0.9), 3); g.pop(); g.pop();
  const ga = la - 0.7; g.push(x + Math.cos(ga) * (R + 0.02), 0, z - Math.sin(ga) * (R + 0.02), ga - Math.PI / 2); g.box(0, 0.4, 0.03, 0.18, Hs - 0.6, 0.03, WHITE, 1); g.box(0, 0.4 + (Hs - 0.6) * 0.62, 0.05, 0.12, 0.05, 0.02, col(0xa8281e), 0); g.pop();
}
// a gate valve on a pipe at p, turned to `yaw`: body, bonnet, stem and handwheel
function valveF(g, p, yaw, c = col(0xa8281e)) {
  g.push(p[0], p[1], p[2], yaw); g.box(0, -0.15, 0, 0.26, 0.3, 0.2, STEEL, 0); g.box(0, 0.15, 0, 0.14, 0.2, 0.14, STEEL, 0); g.cyl(0, 0.35, 0, 0.02, 0.2, 4, STEEL, 0);
  ring(g, 0, 0.55, 0, 0.17, 0, Math.PI * 2, 8, 0.018, c); g.strut([-0.17, 0.55, 0], [0.17, 0.55, 0], 0.02, c); g.pop();
}
function buildFuelFine(r) {
  const H = new Geo(), mil = new Geo(), civ = new Geo(), dmg = new Geo();
  for (const [x, z, w, d] of [[0, -6.5, 17, 1.6], [0, 6.5, 17, 1.6], [-8.3, 0, 1.6, 11.4], [8.3, 0, 1.6, 11.4]]) berm(H, x, z, w + 1.2, d + 1.2, w - 0.4, d * 0.4, -0.3, 1.2);
  const tanks = [[-4.5, -2.2, 0.8], [1.2, -2.2, 2.4], [-1.6, 3.0, 2.0]], TC = surf(col(0xd8d8cc), SURF.METAL);
  for (const [x, z, la] of tanks) tankF(H, x, z, 2.3, 4.4, la, TC);
  // pipework: a flanged nozzle on each tank, a gate valve, the line on its stands to the pump house manifold
  const PC = surf(col(0x8a7a3a), SURF.METAL), M = [5.2, 0.9, 4.6];
  for (const [x, z] of tanks) {
    const dx = M[0] - x, dz = M[2] - z, L = Math.hypot(dx, dz), ux = dx / L, uz = dz / L, a = [x + ux * 2.3, 0.9, z + uz * 2.3], v = [x + ux * 3.1, 0.9, z + uz * 3.1], yaw = Math.atan2(-uz, ux);
    flange(H, a, v, 0.17, STEEL); pipe(H, a, M, 0.1, 8, PC); flange(H, v, M, 0.16, STEEL); valveF(H, [x + ux * 3.4, 0.9, z + uz * 3.4], yaw); flange(H, [x + ux * 3.7, 0.9, z + uz * 3.7], M, 0.16, STEEL);
    for (let s = 4.6; s < L - 0.8; s += 2.4) { const px = x + ux * s, pz = z + uz * s; H.push(px, 0, pz, yaw); H.box(0, -0.1, 0, 0.25, 0.25, 0.6, CONC2, 1); for (const q of [-0.18, 0.18]) H.box(0, 0.15, q, 0.06, 0.65, 0.06, STEEL, 1); H.box(0, 0.76, 0, 0.06, 0.06, 0.42, STEEL, 0); H.pop(); }
  }
  pipe(H, [M[0], 0.9, M[2] - 0.6], [M[0], 0.9, M[2] + 0.3], 0.16, 8, PC, 3);
  // the pump house: rendered block, a framed steel door, a louvre, a window, a pitched tin roof with overhang and ridge
  H.push(6, 0, 5.5);
  const PH = col(0xc8c0a8); H.box(0, -0.1, 0, 4.4, 0.2, 3.4, CONC2, 1); H.box(0, 0.1, 0, 4.2, 2.7, 3.2, PH, 1);
  H.gable(0, 2.8, 0, 4.2, 3.2, 0.7, surf(col(0x7d8288), SURF.CORRUGATED), PH, 0.3); H.box(0, 3.48, 0, 4.9, 0.08, 0.16, shade(col(0x7d8288), 0.85), 0);
  doorF(H, -0.6, 1.6, 1.0, 2.05, col(0x2f5a3a), shade(PH, 0.85), 0.12);
  H.box(1.0, 1.7, 1.6, 0.7, 0.5, 0.04, DARK, 0); for (let i = 0; i < 5; i++) H.box(1.0, 1.73 + i * 0.09, 1.63, 0.66, 0.03, 0.04, shade(PH, 0.8), 0);
  H.push(0, 0, 0, Math.PI / 2); windowF(H, 0, 1.1, 2.1, 0.8, 0.7, WHITE, 1, CONC2); H.pop();
  H.box(1.5, 0.1, 1.62, 0.8, 0.5, 0.02, WHITE, 0); H.box(1.5, 0.48, 1.635, 0.8, 0.1, 0.01, col(0xa8281e), 0);
  H.pop();
  // the sign board at the bund (the team band runs along its foot); the drip trays and the fire point with extinguishers
  for (const x of [-1.4, 1.4]) H.cyl(x, 0, -7.75, 0.05, 1.7, 6, STEEL, 2); H.box(0, 0.95, -7.75, 3.0, 0.75, 0.05, WHITE, 0); H.box(0, 1.5, -7.72, 3.0, 0.14, 0.01, col(0xa8281e), 0); H.box(0, 1.05, -7.72, 2.2, 0.08, 0.01, DARK, 0); H.box(0, 1.25, -7.72, 1.6, 0.08, 0.01, DARK, 0);
  H.push(6.8, 0, -4.8); H.box(0, 0, 0, 1.2, 1.4, 0.4, col(0xa8281e), 1); for (const x of [-0.3, 0.3]) H.cyl(x, 0.2, 0.3, 0.09, 0.6, 8, col(0xb02a22), 2); H.box(0, 1.1, 0.21, 0.9, 0.2, 0.02, WHITE, 0); H.pop();
  // the pumpjack (nodding donkey): frame, A-frame samson post, motor and its belt guard, the wellhead; the beam is separate
  H.push(-3, 0, -11); H.box(0, -0.1, 0, 1.9, 0.25, 7.0, CONC2, 1); H.box(0, 0.15, 0, 1.6, 0.35, 6.5, STEEL, 1);
  for (const s of [-1, 1]) for (const zz of [0.6, -0.6]) pipe(H, [s * 0.65, 0.5, zz], [0, 4.6, 0], 0.07, 6, col(0x8a7a2a));
  for (const s of [-1, 1]) H.strut([s * 0.65, 2.3, 0.6], [s * 0.65, 2.3, -0.6], 0.06, col(0x8a7a2a));
  H.box(0, 0.5, -2.5, 1.3, 1.0, 1.4, col(0x3a5a3a), 1); H.box(0.7, 0.6, -1.6, 0.12, 1.6, 1.2, col(0xd0a020), 1);
  H.cyl(0, 0.5, 3.0, 0.25, 0.3, 10, STEEL, 2); H.cyl(0, 0.8, 3.0, 0.1, 0.9, 8, STEEL, 2); H.cyl(0, 1.0, 3.0, 0.18, 0.1, 8, STEEL, 3); H.pop();
  const beam = new Geo(); beam.box(-0.2, -0.25, 0, 0.4, 0.5, 6.0, col(0xd0a020), 0); beam.push(0, 0, 3.0).box(0, -1.4, 0.2, 0.5, 1.8, 0.8, col(0xd0a020), 1).pop(); beam.box(0, -1.2, -2.8, 0.6, 1.0, 0.9, DARK, 0);
  beam.cyl(0, -0.3, 0, 0.12, 0.1, 8, DARK, 3); for (const s of [-1, 1]) beam.strut([s * 0.08, -1.0, 3.3], [s * 0.04, -3.6, 3.3], 0.025, DARK);
  // military: guard post with sandbags, a fuel bowser, drums
  sandbags(mil, 4, -12, 7, -12, 3, r); sandbags(mil, 7, -12, 7, -9, 3, r); deuce(mil, 6.5, -15, Math.PI / 2, false); mil.push(6.5, 0, -15, Math.PI / 2).push(0, 1.6, -1.0, Math.PI / 2); mil.cylX(0, 0.5, 0, 0.95, 4.0, 16, OD2, OD); for (const xx of [-1.2, 0, 1.2]) mil.cylX(xx, 0.5, 0, 0.97, 0.05, 16, shade(OD2, 0.85)); mil.cyl(0, 1.42, 0, 0.25, 0.12, 10, DARK, 2); mil.pop().pop(); drums(mil, -9, -10, 6, r); floodlight(mil, 10, 8);
  civ.push(6.5, 0, -15, Math.PI / 2).box(0, 0.5, 2.2, 2.2, 1.9, 1.7, col(0xe8e4d8), 1).push(0, 0, 0, Math.PI / 2).cylX(0.8, 1.6, 0, 1.1, 4.4, 16, col(0xd8d8cc), WHITE).pop().pop(); drums(civ, -9, -10, 4, r, col(0x2a5a8a));
  dmg.cyl(-4.5, 1.5, -2.2, 2.34, 1.6, 24, CHAR, 0); dmg.box(6, 3.0, 5.5, 4.4, 0.1, 3.4, CHAR, 0); dmg.cyl(1.2, 3.2, -2.2, 2.34, 1.0, 24, CHAR2, 0);
  const ruin = new Geo();
  for (const [x, z, w, d] of [[0, -6.5, 17, 1.6], [0, 6.5, 17, 1.6], [-8.3, 0, 1.6, 11.4], [8.3, 0, 1.6, 11.4]]) berm(ruin, x, z, w + 1.2, d + 1.2, w - 0.4, d * 0.4, -0.3, 1.0, col(0x4a4434), col(0x3e3a2e));
  ruin.cyl(-4.5, 0, -2.2, 2.3, 1.6, 16, CHAR, 0); ruin.push(1.2, 1.4, -2.2, 0.6, 0, Math.PI / 2 - 0.15).cyl(0, -2.2, 0, 2.2, 4.4, 16, CHAR2, 0).pop(); ruin.cyl(-1.6, 0, 3.0, 2.3, 2.6, 16, CHAR, 0, 1.9);
  ruin.push(6, 0, 5.5).box(0, 0, 0, 4.2, 1.2, 3.2, CHAR2, 1).pop(); ruin.push(-3, 0, -11, 0, 0, 0.5).box(0, 0, 0, 1.6, 0.5, 6.5, CHAR, 1).pop();
  return { H, mil, civ, beam, beamAt: [-3, 4.6, -11], dmg, ruin, flagAt: null, bandAt: [0, 0.75, -7.85, 3], h: 8, r: 9, rw: rwFuel(r) };
}
function buildFuel(r) {
  if (FINE) return buildFuelFine(r);
  const H = new Geo(), mil = new Geo(), civ = new Geo(), dmg = new Geo();
  // the bund: a low earth wall round three tanks
  for (const [x, z, w, d] of [[0, -6.5, 17, 1.6], [0, 6.5, 17, 1.6], [-8.3, 0, 1.6, 11.4], [8.3, 0, 1.6, 11.4]]) berm(H, x, z, w + 1.2, d + 1.2, w - 0.4, d * 0.4, -0.3, 1.2);
  const tanks = [[-4.5, -2.2], [1.2, -2.2], [-1.6, 3.0]];
  for (const [x, z] of tanks) {
    H.cyl(x, -0.2, z, 2.6, 0.45, 12, CONC, 2);
    H.cyl(x, 0.25, z, 2.3, 4.4, 12, col(0xd8d8cc), 0); H.cyl(x, 4.65, z, 2.3, 0.5, 12, col(0xc8c8bc), 2, 1.5);   // shell and cone roof
    H.strut([x + 2.32, 0.3, z], [x + 2.32, 4.7, z], 0.06, STEEL); for (let y = 0.6; y < 4.6; y += 0.45) H.box(x + 2.4, y, z, 0.04, 0.04, 0.5, STEEL, 0);   // ladder
  }
  // pipes on stands to the pump house; the pump house
  for (const [x, z] of tanks) { H.push(x, 0.9, z); H.strut([0, 0, 0], [5.8 - x, 0, 5.5 - z], 0.24, STEEL); H.pop(); }
  H.push(6, 0, 5.5); H.box(0, 0, 0, 4.2, 2.8, 3.2, col(0xc8c0a8), 1); H.gable(0, 2.8, 0, 4.2, 3.2, 0.7, col(0x7d8288), col(0xc8c0a8), 0.2); H.quad([-0.6, 0, 1.62], [0.6, 0, 1.62], [0.6, 2.0, 1.62], [-0.6, 2.0, 1.62], col(0x2f5a3a)); H.pop();
  H.box(0, 0.6, -7.8, 3, 0.15, 0.6, WHITE, 0);   // sign board base
  // the pumpjack (nodding donkey) beside the farm: frame, samson post, motor; the walking beam is a separate part
  H.push(-3, 0, -11); H.box(0, 0, 0, 1.6, 0.5, 6.5, STEEL, 1); for (const s of [-1, 1]) H.strut([s * 0.6, 0.5, 0.6], [0, 4.6, 0], 0.16, col(0x8a7a2a)); H.box(0, 0.5, -2.5, 1.3, 1.1, 1.4, col(0x3a5a3a), 1); H.cyl(0, 0, 3.0, 0.2, 1.0, 6, STEEL, 2); H.pop();
  const beam = new Geo(); beam.box(-0.2, -0.25, 0, 0.4, 0.5, 6.0, col(0xd0a020), 0); beam.push(0, 0, 3.0).box(0, -1.4, 0.2, 0.5, 1.8, 0.8, col(0xd0a020), 1).pop(); beam.box(0, -1.2, -2.8, 0.6, 1.0, 0.9, DARK, 0);
  // military: guard post with sandbags, a fuel bowser, drums
  sandbags(mil, 4, -12, 7, -12, 3, r); sandbags(mil, 7, -12, 7, -9, 3, r); deuce(mil, 6.5, -15, Math.PI / 2, false); mil.push(6.5, 0, -15, Math.PI / 2).push(0, 0, 0, Math.PI / 2).cylX(1.0, 1.7, 0, 1.0, 4.0, 10, OD2, OD).pop().pop(); drums(mil, -9, -10, 6, r); floodlight(mil, 10, 8);
  civ.push(6.5, 0, -15, Math.PI / 2).box(0, 0.5, 2.2, 2.2, 1.9, 1.7, col(0xe8e4d8), 1).push(0, 0, 0, Math.PI / 2).cylX(0.8, 1.6, 0, 1.1, 4.4, 10, col(0xd8d8cc), WHITE).pop().pop(); drums(civ, -9, -10, 4, r, col(0x2a5a8a));
  dmg.cyl(-4.5, 1.5, -2.2, 2.33, 1.6, 12, CHAR, 0); dmg.box(6, 2.85, 5.5, 4.4, 0.08, 3.4, CHAR, 0);
  const ruin = new Geo();
  for (const [x, z, w, d] of [[0, -6.5, 17, 1.6], [0, 6.5, 17, 1.6], [-8.3, 0, 1.6, 11.4], [8.3, 0, 1.6, 11.4]]) berm(ruin, x, z, w + 1.2, d + 1.2, w - 0.4, d * 0.4, -0.3, 1.0, col(0x4a4434), col(0x3e3a2e));
  ruin.cyl(-4.5, 0, -2.2, 2.3, 1.6, 12, CHAR, 0); ruin.push(1.2, 1.4, -2.2, 0.6, 0, Math.PI / 2 - 0.15).cyl(0, -2.2, 0, 2.2, 4.4, 10, CHAR2, 0).pop(); ruin.cyl(-1.6, 0, 3.0, 2.3, 2.6, 12, CHAR, 0, 1.9);
  ruin.push(6, 0, 5.5).box(0, 0, 0, 4.2, 1.2, 3.2, CHAR2, 1).pop(); ruin.push(-3, 0, -11, 0, 0, 0.5).box(0, 0, 0, 1.6, 0.5, 6.5, CHAR, 1).pop();
  return { H, mil, civ, beam, beamAt: [-3, 4.6, -11], dmg, ruin, flagAt: null, bandAt: [0, 0.75, -7.85, 3], h: 8, r: 9, rw: rwFuel(r) };
}
function rwFuel(r) {
  const S = new Geo(), G = new Geo();
  hexPlinth(S, 0, 0, 6.5, 0.5, COMP);
  S.cyl(0, 0.5, 0, 1.6, 14, 6, CER, 0, 0.7); S.cyl(0, 14.5, 0, 0.7, 2.5, 6, COMP, 2, 0.05);   // the spire
  for (const [x, z] of [[-4.6, 2], [4.4, 1.6]]) { for (let k = 0; k < 3; k++) S.strut([x + Math.cos(k * 2.1) * 1.8, 0.5, z + Math.sin(k * 2.1) * 1.8], [x, 2.4, z], 0.18, COMP2); S.push(x, 3.6, z).blob(0, 0, 0, 2.3, 2.1, 2.3, COMP2, COMP).pop(); }
  for (const [x, z] of [[-4.6, 2], [4.4, 1.6]]) S.strut([x * 0.3, 1.0, z * 0.3], [x, 2.6, z], 0.35, COMP);
  for (let y = 3; y < 14; y += 2.6) G.cyl(0, y, 0, 1.6 - y * 0.065 + 0.08, 0.18, 6, WHITE, 0, 1.6 - y * 0.065 + 0.06);
  for (const [x, z] of [[-4.6, 2], [4.4, 1.6]]) G.cyl(x, 3.5, z, 2.36, 0.2, 10, WHITE, 0);
  G.push(0, 16.6, 0).blob(0, 0, 0, 0.35, 0.6, 0.35, WHITE).pop();
  const ruin = new Geo(); hexPlinth(ruin, 0, 0, 6.5, 0.4, DEADC); ruin.cyl(0, 0.5, 0, 1.6, 4.5, 6, DEADC, 2, 1.2); ruin.push(3, 0.8, -2, 0, 0, 1.35).cyl(0, 0, 0, 1.2, 8, 6, DEADC, 3, 0.7).pop();
  ruin.push(-4.6, 1.2, 2).blob(0, 0, 0, 2.2, 1.4, 2.2, COMP, DEADC).pop(); for (let i = 0; i < 5; i++) shard(ruin, (r() - 0.5) * 10, (r() - 0.5) * 9, 1 + r() * 2.5, 0.8 + r(), (r() - 0.5), r() * 6, DEADC);
  return { S, G, ruin };
}
// look-buildings: a quonset (Stran-Steel) hut along local z at (x, z): slab, corrugated arch in sheet courses that lap
// (a step at each course), the end trim, plywood end walls with a framed door (hood, step) or windows, louvres,
// ridge ventilators and a stove flue
function quonsetF(g, x, z, len, c, R = 3.1, door = 1) {
  g.push(x, 0, z);
  g.box(0, -0.25, 0, 2 * R + 0.5, 0.3, len + 1.0, CONC2, 1);
  const n = 16, O = g.at(0, 0, 0), arc = (a, rr, zz) => g.at(Math.cos(a) * rr, Math.sin(a) * rr, zz);
  for (let i = 0; i < n; i++) {
    const a0 = i / n * Math.PI, a1 = (i + 1) / n * Math.PI, k = i >> 1, lap = 0.028, r0 = R + (k % 2) * lap, cc = k % 2 ? c : shade(c, 0.95);
    quadO(g, arc(a0, r0, -len / 2), arc(a1, r0, -len / 2), arc(a1, r0, len / 2), arc(a0, r0, len / 2), cc, O);
    if (i % 2 === 1 && i < n - 1) { const A = arc(a1, R, -len / 2), B = arc(a1, R + lap, -len / 2), C = arc(a1, R + lap, len / 2), D = arc(a1, R, len / 2); g.quadW(A, B, C, D, shade(c, 0.7)); g.quadW(D, C, B, A, shade(c, 0.7)); }
  }
  const END = col(0x6e6c5c), TRIM = shade(c, 0.8);
  for (const s of [-1, 1]) {
    const ze = s * len / 2;
    for (let i = 0; i < n; i++) { const a0 = i / n * Math.PI, a1 = (i + 1) / n * Math.PI; quadO(g, arc(a0, R - 0.06, ze), arc(a1, R - 0.06, ze), arc(a1, R + 0.07, ze), arc(a0, R + 0.07, ze), TRIM, g.at(0, R * 0.5, -s * len)); }
    const zw = ze - s * 0.12, C0 = g.at(0, 0, zw), Oi = g.at(0, 1, -s * len);
    for (let i = 0; i < n; i++) { const a0 = i / n * Math.PI, a1 = (i + 1) / n * Math.PI; triO(g, C0, arc(a0, R - 0.02, zw), arc(a1, R - 0.02, zw), END, Oi); }
    for (let i = 0; i < n; i++) { const a0 = i / n * Math.PI, a1 = (i + 1) / n * Math.PI; quadO(g, arc(a0, R - 0.02, zw), arc(a1, R - 0.02, zw), arc(a1, R + 0.0, ze - s * 0.01), arc(a0, R + 0.0, ze - s * 0.01), shade(END, 0.8), Oi); }
    g.push(0, 0, zw, s > 0 ? 0 : Math.PI);
    for (const xx of [-1.2, 1.2]) g.box(xx, 0, 0.02, 0.08, 2.6, 0.04, shade(END, 0.85), 1);   // the end wall's framing battens
    if (s === door) { doorF(g, 0, 0.02, 1.5, 2.1, col(0x3a3e36), shade(END, 0.8), 0.14); g.push(0, 2.3, 0.4).gable(0, 0, 0, 2.0, 0.8, 0.25, shade(c, 0.9), null, 0.05).pop(); for (const xx of [-0.9, 0.9]) g.strut([xx, 2.3, 0.75], [xx, 1.8, 0.05], 0.04, STEEL); }
    for (const xx of [-2.0, 2.0]) windowF(g, xx, 1.0, 0.02, 0.8, 0.85, WHITE, 1, shade(END, 0.8));
    if (s !== door) { g.box(0, R - 0.95, 0.02, 0.9, 0.45, 0.05, DARK, 1); for (let k = 0; k < 4; k++) g.box(0, R - 0.92 + k * 0.1, 0.06, 0.86, 0.035, 0.05, shade(END, 0.8), 0); }   // louvre (the door end carries the unit's band)
    g.pop();
  }
  for (const zz of [-len / 4, len / 4]) { g.cyl(0, R - 0.05, zz, 0.18, 0.45, 8, STEEL, 0); g.cyl(0, R + 0.4, zz, 0.32, 0.18, 8, shade(STEEL, 0.9), 3, 0.08); }
  const fa = 0.7; pipe(g, [Math.cos(fa) * R, Math.sin(fa) * R, len / 2 - 2.2], [Math.cos(fa) * R + 0.4, Math.sin(fa) * R + 1.4, len / 2 - 2.2], 0.08, 8, DARK); g.cyl(Math.cos(fa) * R + 0.4, Math.sin(fa) * R + 1.4, len / 2 - 2.2, 0.17, 0.15, 8, DARK, 3, 0.03);
  for (const s of [-1, 1]) g.box(s * R, 0.0, 0, 0.12, 0.12, len, STEEL, 0);   // the base angles
  g.pop();
}
function buildDepotFine(r) {
  const H = new Geo(), mil = new Geo(), civ = new Geo(), dmg = new Geo();
  quonsetF(H, -5, -1, 12, surf(col(0x6a6e5a), SURF.CORRUGATED)); quonsetF(H, 3, -2, 10, surf(col(0x727664), SURF.CORRUGATED));
  // the workshop: block walls, a roller door with its box and guides, framed windows, a tin roof with ridge, gutters and
  // downpipes, the forge flue
  H.push(4, 0, 6.5);
  const WC = col(0xa8a290), RC = surf(col(0x7d8288), SURF.CORRUGATED);
  H.box(0, -0.1, 0, 8.3, 0.2, 5.8, CONC2, 1); H.box(0, 0.1, 0, 8, 3.9, 5.5, WC, 1); H.gable(0, 4, 0, 8, 5.5, 1.2, RC, WC, 0.3); H.box(0, 5.15, 0, 8.7, 0.1, 0.2, shade(RC, 0.85), 0);
  H.box(-1.5, 0.1, 2.76, 3.0, 3.1, 0.04, DARK, 1);
  for (let i = 0; i < 18; i++) H.box(-1.5, 0.12 + i * 0.17, 2.78, 2.96, 0.13, 0.04, mixc(col(0xc8c4b0), col(0xb8b4a0), (i % 3) / 3), 0);   // roller door slats
  for (const xx of [-3.05, 0.05]) H.box(xx, 0.1, 2.8, 0.1, 3.3, 0.1, STEEL, 1); H.box(-1.5, 3.25, 2.85, 3.3, 0.45, 0.35, col(0x8a8e88), 1);
  for (const xx of [1.5, 3]) windowF(H, xx, 1.2, 2.75, 1.0, 1.0, WHITE, 2, CONC2);
  for (const s of [-1, 1]) { H.box(0, 3.62, s * 3.18, 8.6, 0.12, 0.14, DARK, 0); pipe(H, [3.95, 3.6, s * 3.18], [3.95, 0.15, s * 3.18], 0.045, 6, DARK); }
  pipe(H, [3, 4.6, -1.5], [3, 7.0, -1.5], 0.15, 8, DARK, 0); H.cyl(3, 7.0, -1.5, 0.3, 0.2, 8, DARK, 3, 0.05); H.cyl(3, 6.9, -1.5, 0.22, 0.04, 8, DARK, 3);
  H.push(0, 0, 0, Math.PI); for (const xx of [-2.5, 0, 2.5]) windowF(H, xx, 1.2, 2.75, 1.0, 1.0, WHITE, 2, CONC2); H.pop();
  H.pop();
  crates(H, -9, 7, r, 9); crates(H, -5.5, 8.5, r, 6); H.box(-11, 0, 3, 1.2, 0.15, 1.2, WOODC, 1); for (let k = 0; k < 3; k++) H.box(-11, 0.15 + k * 0.12, 3, 1.2, 0.02, 1.2, WOODC, 0);
  // military: an M35, a forklift, drums, sandbags at the gate, a floodlight
  deuce(mil, 0, -12, Math.PI / 2 - 0.1);
  mil.push(-1, 0, 8); mil.box(0, 0.3, 0, 1.2, 1.0, 2.0, col(0xc8a020), 1); mil.box(0, 2.1, -0.5, 1.1, 0.06, 1.0, DARK, 0);
  for (const s of [-1, 1]) { mil.strut([s * 0.5, 2.1, -0.95], [s * 0.5, 1.3, -0.95], 0.05, DARK); mil.strut([s * 0.5, 2.1, -0.05], [s * 0.5, 1.3, -0.05], 0.05, DARK); mil.box(s * 0.35, 0, 1.15, 0.1, 2.3, 0.1, DARK, 1); mil.box(s * 0.22, 0.1, 1.55, 0.12, 0.05, 0.9, STEEL, 0); tyre(mil, s * 0.6, 0.3, 0.5, 0.3, 0.22, s); tyre(mil, s * 0.6, 0.25, -0.6, 0.25, 0.18, s); }
  mil.box(0, 0.8, -0.95, 1.0, 0.5, 0.25, col(0x3a3a3a), 1); mil.pop();   // the forklift: body, overhead guard, mast, forks, counterweight
  drums(mil, 9, 6, 6, r); sandbags(mil, -12, -8, -9, -8, 2, r); floodlight(mil, 11, 8);
  civ.push(0, 0, -12, Math.PI / 2 - 0.1); civ.box(0, 0.5, 1.6, 2.2, 1.8, 1.6, col(0x2a5a8a), 1); civ.box(0, 0.6, -1.2, 2.4, 2.2, 4.0, col(0xd8d4c8), 1); civ.box(0, 1.6, 2.42, 1.9, 0.6, 0.02, col(0x3a4a50), 0);
  for (const s of [-1, 1]) { tyre(civ, s * 1.0, 0.45, 1.6, 0.45, 0.3, s); tyre(civ, s * 1.0, 0.45, -2.2, 0.45, 0.3, s); } civ.pop();   // a box van
  dmg.push(-5, 0, -1).box(0, 2.2, 0, 4.5, 0.9, 12.2, CHAR, 0).pop(); dmg.box(4, 4.25, 6.5, 8.3, 0.1, 5.8, CHAR, 0);
  const ruin = new Geo();
  ruin.push(-5, 0, -1).box(0, 0, 0, 6.2, 1.0, 12, CHAR, 1).pop(); ruin.push(3, 0, -2, 0.2).box(0, 0, 0, 6.2, 1.4, 10, CHAR2, 1).pop();
  ruin.push(-5, 0, -1); for (let i = 0; i < 6; i++) { const a = 0.3 + i * 0.5, zz = -5 + i * 2; ruin.strut([Math.cos(a) * 3.1, 0, zz], [Math.cos(a) * 2.2, 1.8 + r(), zz + 0.3], 0.12, CHAR); } ruin.pop();   // ribs left standing
  ruin.push(4, 0, 6.5).box(-2, 0, 0, 4, 1.6, 5.5, CHAR2, 1).box(2.5, 0, 1, 3, 0.9, 3, CHAR, 1).pop();
  for (let i = 0; i < 12; i++) ruin.push(-9 + r() * 6, 0, 6 + r() * 4, r() * 6).box(0, 0, 0, 0.6 + r(), 0.3 + r() * 0.4, 0.6 + r(), r() < 0.5 ? CHAR : ASH, 1).pop();
  return { H, mil, civ, dmg, ruin, flagAt: null, bandAt: [-5, 2.75, 4.93, 1.6], h: 9, r: 9, stackTops: [[7, 7.2, 5]], rw: rwFab(r) };   // (the band on the hut's end wall over the door: it floated 0.7 m over the arch)
}
function buildDepot(r) {
  if (FINE) return buildDepotFine(r);
  const H = new Geo(), mil = new Geo(), civ = new Geo(), dmg = new Geo();
  const quonset = (g, x, z, len, c) => {   // half-cylinder hut along local z, end walls with door and windows
    g.push(x, 0, z, 0, Math.PI / 2, 0); for (let i = 0; i < 9; i++) { const a0 = i / 9 * Math.PI, a1 = (i + 1) / 9 * Math.PI; g.quad([Math.cos(a0) * 3.1, -len / 2, -Math.sin(a0) * 3.1], [Math.cos(a1) * 3.1, -len / 2, -Math.sin(a1) * 3.1], [Math.cos(a1) * 3.1, len / 2, -Math.sin(a1) * 3.1], [Math.cos(a0) * 3.1, len / 2, -Math.sin(a0) * 3.1], i % 2 ? c : shade(c, 0.92)); } g.pop();
    for (const s of [-1, 1]) { for (let i = 0; i < 9; i++) { const a0 = i / 9 * Math.PI, a1 = (i + 1) / 9 * Math.PI; g.tri([x, 0, z + s * len / 2], [x + Math.cos(s > 0 ? a0 : a1) * 3.1, Math.sin(s > 0 ? a0 : a1) * 3.1, z + s * len / 2], [x + Math.cos(s > 0 ? a1 : a0) * 3.1, Math.sin(s > 0 ? a1 : a0) * 3.1, z + s * len / 2], col(0x8a8676)); } g.quad([x - 0.8, 0, z + s * (len / 2 + 0.03)], [x + 0.8, 0, z + s * (len / 2 + 0.03)], [x + 0.8, 2.1, z + s * (len / 2 + 0.03)], [x - 0.8, 2.1, z + s * (len / 2 + 0.03)], s > 0 ? col(0x3a3e36) : col(0x2b3846)); }
  };
  quonset(H, -5, -1, 12, surf(col(0x6a6e5a), SURF.CORRUGATED)); quonset(H, 3, -2, 10, surf(col(0x727664), SURF.CORRUGATED));   // (RENDERKIT materials: corrugated iron)
  H.push(4, 0, 6.5); H.box(0, 0, 0, 8, 4, 5.5, col(0xa8a290), 1); H.gable(0, 4, 0, 8, 5.5, 1.2, col(0x7d8288), col(0xa8a290), 0.3); H.quad([-3, 0, 2.77], [0, 0, 2.77], [0, 3.2, 2.77], [-3, 3.2, 2.77], col(0xc8c4b0)); for (const x of [1.5, 3]) H.quad([x - 0.5, 1.2, 2.77], [x + 0.5, 1.2, 2.77], [x + 0.5, 2.2, 2.77], [x - 0.5, 2.2, 2.77], col(0x2b3846)); H.cyl(3, 4.6, -1.5, 0.15, 2.4, 5, DARK, 2); H.pop();
  crates(H, -9, 7, r, 9); crates(H, -5.5, 8.5, r, 6); H.box(-11, 0, 3, 1.2, 0.15, 1.2, WOODC, 1);
  // military: an M35, a forklift, drums, sandbags at the gate, a floodlight
  deuce(mil, 0, -12, Math.PI / 2 - 0.1); mil.push(-1, 0, 8).box(0, 0.3, 0, 1.2, 1.1, 2.0, col(0xc8a020), 1).box(0, 1.4, 0.3, 1.0, 1.1, 0.06, DARK, 0).box(0, 0.2, 1.4, 1.0, 0.08, 1.0, STEEL, 0).pop();
  drums(mil, 9, 6, 6, r); sandbags(mil, -12, -8, -9, -8, 2, r); floodlight(mil, 11, 8);
  civ.push(0, 0, -12, Math.PI / 2 - 0.1).box(0, 0.5, 1.6, 2.2, 1.8, 1.6, col(0x2a5a8a), 1).box(0, 0.6, -1.2, 2.4, 2.2, 4.0, col(0xd8d4c8), 1).pop();   // a box van
  dmg.push(-5, 0, -1).box(0, 2.2, 0, 4.5, 0.9, 12.2, CHAR, 0).pop(); dmg.box(4, 4.05, 6.5, 8.3, 0.1, 5.8, CHAR, 0);
  const ruin = new Geo();
  ruin.push(-5, 0, -1).box(0, 0, 0, 6.2, 1.0, 12, CHAR, 1).pop(); ruin.push(3, 0, -2, 0.2).box(0, 0, 0, 6.2, 1.4, 10, CHAR2, 1).pop();
  ruin.push(4, 0, 6.5).box(-2, 0, 0, 4, 1.6, 5.5, CHAR2, 1).box(2.5, 0, 1, 3, 0.9, 3, CHAR, 1).pop();
  for (let i = 0; i < 12; i++) ruin.push(-9 + r() * 6, 0, 6 + r() * 4, r() * 6).box(0, 0, 0, 0.6 + r(), 0.3 + r() * 0.4, 0.6 + r(), r() < 0.5 ? CHAR : ASH, 1).pop();
  return { H, mil, civ, dmg, ruin, flagAt: null, bandAt: [-5, 4.0, 5.05, 4], h: 9, r: 9, stackTops: [[7, 7.2, 5]], rw: rwFab(r) };
}
function rwFab(r) {
  const S = new Geo(), G = new Geo();
  hexPlinth(S, 0, 0, 9, 0.5, COMP);
  S.box(0, 0.5, 0, 13, 4.5, 9, COMP, 1);
  S.push(0, 5, 0); slab(S, 0, 0, 13, 9, 3.5, -1, 0.5, 0.75, CER, CER2); S.pop();   // the sloped ceramic roof shell
  S.quad([-3, 0.6, 4.55], [3, 0.6, 4.55], [2.4, 4.2, 4.55], [-2.4, 4.2, 4.55], BLACK);   // the maw
  for (const x of [-5, 5]) S.strut([x, 5, -3], [x, 10, -3], 0.4, COMP2); S.box(0, 10, -3, 11, 0.6, 0.8, COMP2, 0);   // gantry
  for (const [x, z] of [[4.5, -2.5], [5.6, 1.5]]) S.cyl(x, 4, z, 0.55, 3.0, 6, COMP2, 2, 0.4);   // vents
  for (let i = 0; i < 7; i++) S.cyl(-8 + (i % 3) * 1.3, Math.floor(i / 3) * 0.9, 6 + (i % 2) * 0.6, 0.6, 0.85, 6, CER2, 2);   // printed stock
  seam(G, [-3, 0.6, 4.6], [-2.4, 4.2, 4.6]); seam(G, [3, 0.6, 4.6], [2.4, 4.2, 4.6]); seam(G, [-2.4, 4.2, 4.6], [2.4, 4.2, 4.6]);
  for (const s of [-1, 1]) seam(G, [s * 6.5, 0.6, 4.55], [s * 6.5, 5, 4.55], 0.06);
  const arm = new Geo(); arm.box(0, -3.4, 0, 0.5, 3.4, 0.5, COMP2, 0); arm.push(0, -3.6, 0).blob(0, 0, 0, 0.5, 0.35, 0.5, CER, COMP).pop();
  const ruin = new Geo(); hexPlinth(ruin, 0, 0, 9, 0.4, DEADC); ruin.box(0, 0.5, 0, 13, 2.2, 9, DEADC, 1); ruin.push(2, 2.7, 0, 0, 0.3, 0.2).box(0, 0, 0, 9, 0.6, 7, COMP, 1).pop(); ruin.strut([-5, 0.5, -3], [-1, 3, -6], 0.4, COMP);
  for (let i = 0; i < 6; i++) shard(ruin, (r() - 0.5) * 14, (r() - 0.5) * 10, 1 + r() * 2.5, 1 + r(), (r() - 0.5), r() * 6, DEADC);
  return { S, G, ruin, arm, armAt: [0, 10, -3], stackTops: [[4.5, 7.6, -2.5], [5.6, 7.6, 1.5]] };
}
// look-buildings: the AN/TPS-43 as fielded: the S-280 type shelter on its trailer chassis (rails, two axles of duals,
// mudguards, the A-frame drawbar and its dolly), four outriggers with screw jacks on pads, the pedestal and rotary joint;
// the antenna (separate, it turns): a doubly curved reflector (lattice ribs and a see-through mesh), the backing truss,
// the stacked feed-horn column on its two booms, the IFF bar along the top
function buildRadarFine(r) {
  const H = new Geo(), mil = new Geo(), civ = new Geo(), dmg = new Geo();
  const SH = col(0x5d6532), SH2 = shade(SH, 0.9);
  H.box(0, 0.62, 0, 0.9, 0.22, 6.6, DARK, 1); for (const s of [-1, 1]) H.box(s * 0.55, 0.6, 0, 0.12, 0.28, 6.4, DARK, 1);
  H.box(0, 0.9, 0, 2.5, 2.2, 6.2, SH, 1);
  for (const s of [-1, 1]) { for (let z = -2.7; z <= 2.71; z += 0.6) H.box(s * 1.26, 0.95, z, 0.03, 2.1, 0.06, SH2, 3); for (const zz of [-3.1, 3.1]) for (const yy of [0.9, 3.0]) H.box(s * 1.2, yy, zz, 0.16, 0.12, 0.16, DARK, 0); }
  for (const yy of [0.98, 2.98]) H.box(0, yy, 3.12, 2.52, 0.06, 0.06, SH2, 0);
  H.push(0, 0.9, -3.1, Math.PI); doorF(H, 0.5, 0.0, 0.8, 1.85, SH2, shade(SH, 0.75), 0); H.box(-0.6, 1.2, 0.08, 0.7, 0.55, 0.3, col(0x6a6e5a), 1); for (let k = 0; k < 4; k++) H.box(-0.6, 1.26 + k * 0.12, 0.24, 0.62, 0.04, 0.02, DARK, 0); H.pop();
  H.push(0, 0.9, -3.1, Math.PI); for (let k = 0; k < 3; k++) H.strut([0.3 + k * 0.25, -0.05, 0.1], [0.3 + k * 0.25, -0.8, 0.5], 0.08, col(0x5a5a50)); H.pop();   // steps down from the door
  for (const s of [-1, 1]) for (const z of [-1.6, -0.5]) { tyre(H, s * 1.0, 0.5, z, 0.5, 0.26, s); tyre(H, s * 0.72, 0.5, z, 0.5, 0.26, s); }
  for (const s of [-1, 1]) { H.box(s * 0.95, 1.05, -1.05, 0.8, 0.05, 2.4, DARK, 0); H.box(s * 1.33, 0.75, -1.05, 0.05, 0.35, 2.4, DARK, 0); }
  H.strut([-0.45, 0.6, 3.1], [0, 0.6, 4.5], 0.12, DARK); H.strut([0.45, 0.6, 3.1], [0, 0.6, 4.5], 0.12, DARK); H.cyl(0, 0.52, 4.6, 0.12, 0.08, 8, DARK, 3); H.box(0, 0, 3.8, 0.1, 0.62, 0.1, DARK, 1); H.box(0, 0, 3.8, 0.3, 0.04, 0.3, STEEL, 1);
  for (const [x, z] of [[-1.4, -2.8], [1.4, -2.8], [-1.4, 2.8], [1.4, 2.8]]) {   // outriggers: arm, screw jack, pad
    const ox = x * 1.45, oz = z * 1.05; H.strut([x * 0.5, 0.75, z * 0.95], [ox, 0.75, oz], 0.14, DARK); H.cyl(ox, 0.08, oz, 0.07, 0.75, 6, STEEL, 2); H.cyl(ox, 0.5, oz, 0.1, 0.22, 6, DARK, 2); H.box(ox, 0, oz, 0.45, 0.06, 0.45, STEEL, 1);
  }
  H.cyl(0, 3.1, 0, 0.9, 0.12, 16, DARK, 2); H.cyl(0, 3.22, 0, 0.7, 0.75, 16, STEEL, 2, 0.6); H.cyl(0, 3.97, 0, 0.66, 0.13, 16, DARK, 2);
  for (const zz of [-2.4, 2.4]) for (const s of [-1, 1]) { H.box(s * 1.0, 3.1, zz, 0.06, 0.6, 0.06, STEEL, 1); } for (const s of [-1, 1]) H.box(s * 1.0, 3.66, 0, 0.05, 0.05, 4.8, STEEL, 0);   // roof guard rail
  // radome on its tower: a stepped base with a door, the sphere in 16 x 10 with alternating panel tones
  H.push(-9, 0, -3); H.cyl(0, 0, 0, 2.2, 3.2, 16, col(0xb8b8b0), 2); H.cyl(0, 3.2, 0, 2.35, 0.15, 16, col(0xa8a8a0), 2); H.push(0, 0, 0, 0.6); doorF(H, 0, 2.21, 0.8, 1.9, col(0x8a8a84), col(0xa8a8a0), 0); H.pop();
  sphere(H, 0, 5.3, 0, 2.9, 16, 7, col(0xf0f0ea), -0.85, col(0xeaeae4)); H.pop();
  // the operations shelters on their trucks, A/C units, the cable runs on the ground between them
  deuce(H, 7.5, -4, Math.PI / 2, false); H.push(7.5, 0, -4, Math.PI / 2); H.box(0, 1.25, -1.0, 2.2, 2.0, 3.6, col(0xc8c4b4), 1); for (let z = -2.6; z < 0.7; z += 0.6) for (const s of [-1, 1]) H.box(s * 1.11, 1.3, z, 0.03, 1.9, 0.05, col(0xb8b4a4), 3); H.box(0, 2.0, -2.84, 0.8, 0.6, 0.12, col(0x8a8e88), 1); H.pop();
  H.push(7.5, 0, 4, Math.PI / 2); H.box(0, -0.1, 0, 2.4, 0.15, 3.8, CONC2, 1); H.box(0, 0.05, 0, 2.2, 2.15, 3.6, col(0xc8c4b4), 1); for (let z = -1.5; z < 1.6; z += 0.6) for (const s of [-1, 1]) H.box(s * 1.11, 0.1, z, 0.03, 2.05, 0.05, col(0xb8b4a4), 3); H.push(0, 0, 0, Math.PI / 2); doorF(H, 0.6, 1.1, 0.8, 1.85, col(0xb0ac9c), col(0xa8a494), 0.1); H.pop(); H.pop();
  const cable = (pts) => { for (let i = 0; i + 1 < pts.length; i++) pipe(H, pts[i], pts[i + 1], 0.035, 4, BLACK); };
  cable([[1.25, 1.2, 0.5], [1.4, 0.04, 0.8], [3.0, 0.04, 0.2], [4.2, 0.04, -1.5], [5.4, 0.04, -3.0], [6.3, 0.9, -3.4]]);
  cable([[1.25, 1.2, 1.0], [1.4, 0.04, 1.4], [3.2, 0.04, 2.6], [4.6, 0.04, 3.8], [6.35, 0.6, 4.0]]);
  cable([[-1.25, 1.2, -1.0], [-1.6, 0.04, -1.6], [-4.5, 0.04, -2.2], [-6.8, 0.04, -2.8], [-6.85, 0.5, -3.0]]);
  // the antenna (origin at the rotary joint; it turns): reflector 6.7 x 4.3 m, curved both ways, tilted back
  const ant = new Geo(), net = new Net(0.05, chainMat(4.5, 0x58606a)), FR = col(0x5a6066), FR2 = col(0x4a5056);
  const RP = (u, v) => { const x = (u - 0.5) * 6.7, y = 0.2 + v * 4.3, z = -0.55 + x * x / 26 + (y - 0.6) * (y - 0.6) / 14; const t = -0.22, c = Math.cos(t), s = Math.sin(t); return [x, 0.4 + y * c - z * s, y * s + z * c]; };
  const NU = 8, NV = 5;
  for (let i = 0; i <= NU; i++) for (let j = 0; j < NV; j++) ant.strut(RP(i / NU, j / NV), RP(i / NU, (j + 1) / NV), i % 4 === 0 ? 0.08 : 0.05, FR);
  for (let j = 0; j <= NV; j++) for (let i = 0; i < NU; i++) ant.strut(RP(i / NU, j / NV), RP((i + 1) / NU, j / NV), j % 5 === 0 ? 0.08 : 0.045, FR);
  for (let j = 0; j < NV; j++) for (let i = 0; i < NU; i++) net.quad(RP(i / NU, j / NV), RP((i + 1) / NU, j / NV), RP((i + 1) / NU, (j + 1) / NV), RP(i / NU, (j + 1) / NV));
  // backing truss from the turntable to the reflector frame
  const hub = [0, 0.15, -0.2];
  ant.cyl(0, 0, -0.2, 0.55, 0.3, 12, FR2, 2); ant.box(0, 0.3, -0.75, 1.0, 1.2, 0.9, STEEL, 1);
  for (const [u, v] of [[0, 0], [1, 0], [0, 1], [1, 1], [0.5, 1], [0.25, 0.5], [0.75, 0.5]]) { const p = RP(u, v); ant.strut([hub[0] + (u - 0.5) * 0.8, 0.9, -1.0], [p[0], p[1], p[2] - 0.05], 0.07, FR2); }
  ant.strut([-3.3, 0.9, -1.0], [3.3, 0.9, -1.0], 0.1, FR2);
  // the feed: two booms out from the reflector's foot to the stacked horn column at the focus
  const F0 = [0, 0.15, 2.1];
  for (const u of [0.3, 0.7]) ant.strut(RP(u, 0), [F0[0] + (u - 0.5) * 0.6, F0[1] + 0.1, F0[2]], 0.07, FR2);
  ant.box(0, F0[1], F0[2], 0.6, 0.12, 0.3, STEEL, 0);
  for (let k = 0; k < 6; k++) { ant.push(0, F0[1] + 0.12 + k * 0.2, F0[2], 0, 0.1 + k * 0.05); ant.box(0, 0, 0, 0.42, 0.18, 0.35, FR2, 0); ant.box(0, 0.02, -0.19, 0.36, 0.14, 0.04, DARK, 0); ant.pop(); }
  ant.strut([0, F0[1] + 1.35, F0[2] - 0.05], RP(0.5, 0.3), 0.04, FR2);
  // IFF / SSR bar along the top edge, its dipoles
  const T0 = RP(0, 1), T1 = RP(1, 1); ant.strut([T0[0], T0[1] + 0.25, T0[2]], [T1[0], T1[1] + 0.25, T1[2]], 0.18, STEEL);
  for (let i = 0; i <= 10; i++) { const p = RP(i / 10, 1); ant.box(p[0], p[1] + 0.34, p[2] + 0.06, 0.04, 0.18, 0.04, WHITE, 0); }
  sandbags(mil, -4, 5, -1, 6.5, 2, r); sandbags(mil, 1, 6.5, 4, 5, 2, r); generator(mil, -4, 4.5, 0.4); jeep(mil, -4, -8, 1.2); camoNet(mil, 7.5, -4, 4.5, 6, 4.2, r);
  landRover(civ, -4, -8, 1.2);
  dmg.push(-9, 0, -3); sphere(dmg, 1.0, 6.4, 1.0, 1.7, 8, 4, CHAR, -0.4, CHAR2); dmg.pop(); dmg.box(7.5, 2.22, 4, 3.7, 0.05, 2.3, CHAR, 0);
  const ruin = new Geo(); ruin.box(0, 0, 0, 2.5, 1.2, 6.2, CHAR, 1); ruin.push(2.5, 0.4, 3, 0.8, 1.1, 0.2).box(0, 0, 0, 6.6, 0.2, 4.2, CHAR2, 1).pop();
  for (const s of [-1, 1]) for (const z of [-1.6, -0.5]) ruin.push(s * 1.0, 0.45, z, 0, 0, Math.PI / 2).cyl(0, -0.13, 0, 0.42, 0.26, 10, CHAR, 3).pop();
  ruin.push(-9, 0, -3).cyl(0, 0, 0, 2.2, 3.2, 16, CHAR2, 2); sphere(ruin, 0, 3.6, 0, 2.6, 12, 3, CHAR, 0.2, ASH); ruin.pop(); ruin.push(7.5, 0, 4, Math.PI / 2 + 0.3, 0, 0.35).box(0, 0, 0, 2.2, 1.6, 3.6, CHAR, 1).pop();
  return { H, mil, civ, dmg, ruin, ant, antNet: net, antAt: [0, 4.1, 0], flagAt: null, bandAt: [0, 2.1, 3.12, 2.4], h: 9, r: 8, rw: rwSpire(r) };
}
function buildRadar(r) {
  if (FINE) return buildRadarFine(r);
  const H = new Geo(), mil = new Geo(), civ = new Geo(), dmg = new Geo();
  // the antenna's trailer / shelter with its pedestal; the array itself rotates (separate)
  H.push(0, 0, 0); H.box(0, 0.9, 0, 2.5, 2.2, 6.2, OD2, 1); for (const s of [-1, 1]) for (const z of [-1.6, -0.5]) H.push(s * 1.1, 0.5, z, 0, 0, Math.PI / 2).cyl(0, -0.15, 0, 0.5, 0.3, 8, BLACK, 0).pop(); H.box(0, 0.2, 3.6, 0.3, 0.3, 1.6, STEEL, 0);
  for (const [x, z] of [[-1.4, -2.8], [1.4, -2.8], [-1.4, 2.8], [1.4, 2.8]]) H.strut([x, 0, z], [x * 0.85, 0.9, z * 0.95], 0.18, STEEL);   // jacks
  H.cyl(0, 3.1, 0, 0.7, 1.0, 8, STEEL, 2); H.pop();
  // radome on a short tower
  H.push(-9, 0, -3); H.cyl(0, 0, 0, 2.2, 3.2, 8, col(0xb8b8b0), 2); H.push(0, 5.4, 0).blob(0, 0, 0, 2.9, 2.6, 2.9, col(0xf0f0ea), col(0xe4e4dc)).pop(); H.pop();
  // operations shelters on trucks, cables
  deuce(H, 7.5, -4, Math.PI / 2, false); H.push(7.5, 0, -4, Math.PI / 2).box(0, 1.25, -1.0, 2.2, 2.0, 3.6, col(0xc8c4b4), 1).pop();
  H.push(7.5, 0, 4, Math.PI / 2).box(0, 0, 0, 2.2, 2.2, 3.6, col(0xc8c4b4), 1).pop();
  for (const [x, z] of [[1.3, 0], [5, -4], [5, 4]]) H.box(x + 1.2, 0.02, z, 2.4, 0.05, 0.1, BLACK, 1);
  // the array: a planar lattice ~6.7 x 4.3 m tilted back, with its feed row
  const ant = new Geo(); ant.push(0, 0.6, 0, 0, -0.22, 0); for (let i = 0; i <= 6; i++) ant.strut([-3.35 + i * 1.117, 0, 0], [-3.35 + i * 1.117, 4.3, 0], 0.09, col(0x5a6066)); for (let j = 0; j <= 5; j++) ant.strut([-3.35, j * 0.86, 0], [3.35, j * 0.86, 0], 0.07, col(0x5a6066));
  ant.box(0, 0, 0.05, 6.8, 4.3, 0.08, col(0x3a4046), 1, col(0x3a4046)); ant.pop(); ant.box(0, 0, -0.9, 1.2, 0.8, 1.6, STEEL, 0); ant.box(0, -0.3, 1.2, 6.2, 0.4, 0.4, col(0x5a6066), 0);
  sandbags(mil, -4, 5, -1, 6.5, 2, r); sandbags(mil, 1, 6.5, 4, 5, 2, r); generator(mil, -4, 4.5, 0.4); jeep(mil, -4, -8, 1.2); camoNet(mil, 7.5, -4, 4.5, 6, 4.2, r);
  landRover(civ, -4, -8, 1.2);
  dmg.push(-9, 0, -3).blob(1.4, 6.2, 1, 1.6, 1.3, 1.6, CHAR, CHAR2).pop(); dmg.box(7.5, 3.3, 4, 3.7, 0.05, 2.3, CHAR, 0);
  const ruin = new Geo(); ruin.box(0, 0, 0, 2.5, 1.2, 6.2, CHAR, 1); ruin.push(2.5, 0.4, 3, 0.8, 1.1, 0.2).box(0, 0, 0, 6.6, 0.2, 4.2, CHAR2, 1).pop();
  ruin.push(-9, 0, -3).cyl(0, 0, 0, 2.2, 3.2, 8, CHAR2, 2).blob(0, 3.6, 0, 2.6, 1.0, 2.6, CHAR, ASH).pop(); ruin.push(7.5, 0, 4, Math.PI / 2 + 0.3, 0, 0.35).box(0, 0, 0, 2.2, 1.6, 3.6, CHAR, 1).pop();
  return { H, mil, civ, dmg, ruin, ant, antAt: [0, 4.1, 0], flagAt: null, bandAt: [0, 2.1, 3.12, 2.4], h: 9, r: 8, rw: rwSpire(r) };
}
function rwSpire(r) {
  const S = new Geo(), G = new Geo();
  hexPlinth(S, 0, 0, 5, 0.5, COMP);
  for (let k = 0; k < 3; k++) { const a = k * 2.094; S.strut([Math.cos(a) * 4.2, 0.5, Math.sin(a) * 4.2], [Math.cos(a) * 0.6, 7, Math.sin(a) * 0.6], 0.45, COMP2); }
  S.cyl(0, 0.5, 0, 1.1, 18, 6, CER, 0, 0.45); S.cyl(0, 18.5, 0, 0.45, 1.6, 6, COMP, 2, 0.1);
  for (let k = 0; k < 3; k++) { const a = k * 2.094 + 1.05; seam(G, [Math.cos(a) * 1.05, 1, Math.sin(a) * 1.05], [Math.cos(a) * 0.48, 18.3, Math.sin(a) * 0.48], 0.07); }
  G.push(0, 20.6, 0).blob(0, 0, 0, 0.45, 0.9, 0.45, WHITE).pop();
  const ring = new Geo(); for (let i = 0; i < 8; i++) { const a = i / 8 * Math.PI * 2; ring.push(Math.cos(a) * 2.6, 0, -Math.sin(a) * 2.6, a + Math.PI / 2).box(0, -0.6, 0, 1.3, 1.2, 0.12, COMP2, 0).pop(); ring.strut([0, 0, 0], [Math.cos(a) * 2.5, 0, -Math.sin(a) * 2.5], 0.08, COMP); }
  const ruin = new Geo(); hexPlinth(ruin, 0, 0, 5, 0.4, DEADC); ruin.cyl(0, 0.5, 0, 1.1, 5, 6, DEADC, 2, 0.95); ruin.push(2, 1.0, 1, 0.4, 0, 1.4).cyl(0, 0, 0, 0.95, 12, 6, DEADC, 3, 0.45).pop();
  for (let k = 0; k < 3; k++) { const a = k * 2.094; ruin.strut([Math.cos(a) * 4.2, 0.5, Math.sin(a) * 4.2], [Math.cos(a) * 1.8, 3, Math.sin(a) * 1.8], 0.45, COMP); }
  return { S, G, ruin, ring, ringAt: [0, 13, 0] };
}

// ------------------------------------------------------------------------------------------- the site
const BUILD = { hq: buildHQ, fuel: buildFuel, factory: buildDepot, radar: buildRadar };
let siteSeed = 1;
export function buildFactionStructure(kind, side) {
  const seed = (siteSeed++) * 7919, M = mats(), r = rng(seed), B = BUILD[kind](r);
  // ngc/world-polish: a sentry box by the way in, weathering (grime up the walls, every face a shade off), and the
  // perimeter fence once the site knows where it stands (tick)
  sentryBox(B.mil, -(B.r + 4.5), B.r * 0.7 + 1, r);
  for (const k of ['H', 'mil', 'civ', 'ruin', 'dmg']) if (B[k]) B[k].weatherAll(0, 1.2, 0.3, 0.06);
  if (B.rw && B.rw.S) B.rw.S.weatherAll(0, 0.9, 0.12, 0.03);
  // look-buildings: the classic model of the same site as the far level of detail (RK surface on only)
  const F = HI ? coarse(() => { const r2 = rng(seed), F = BUILD[kind](r2); sentryBox(F.mil, -(F.r + 4.5), F.r * 0.7 + 1, r2); for (const k of ['H', 'mil', 'civ']) F[k].weatherAll(0, 1.2, 0.3, 0.06); F.rw.S.weatherAll(0, 0.9, 0.12, 0.03); return F; }) : null;
  const sm = g => HI ? meshS(g) : mesh(g);
  const g = new THREE.Group();
  const team = pbr(() => new THREE.MeshLambertMaterial({ color: TEAMC[side] ?? 0x888888 }), TEAMC[side] ?? 0x888888, { rk: 'paint' });   // RENDERKIT surface: team paint (flag, band, ring)
  // ---- 1980
  const human = new THREE.Group(), hIntact = new THREE.Group(), hRuin = sm(B.ruin), hDmg = sm(B.dmg); g.add(human); human.add(hIntact, hRuin, hDmg);
  hIntact.add(lodMesh(B.H, F && F.H)); const mil = lodMesh(B.mil, F && F.mil), civ = lodMesh(B.civ, F && F.civ); hIntact.add(mil, civ);
  let mast = null, flag = null, beam = null, ant = null;
  if (B.mast) { mast = lodMesh(B.mast, F && F.mast); hIntact.add(mast); }
  if (B.flagAt) {   // the flag: team colour with a white canton stripe, on a pivot at the pole
    flag = new THREE.Group(); flag.position.set(...B.flagAt); hIntact.add(flag);
    const f = new THREE.Mesh(new THREE.BoxGeometry(2.4, 1.5, 0.05), team); f.position.set(1.22, -0.7, 0); flag.add(f);
    const s = new THREE.Mesh(new THREE.BoxGeometry(2.42, 0.3, 0.06), M.flagW); s.position.set(1.22, -0.7, 0); flag.add(s);
  }
  if (B.bandAt) { const [x, y, z, w] = B.bandAt, b = new THREE.Mesh(new THREE.BoxGeometry(w, 0.32, 0.08), team); b.position.set(x, y, z); hIntact.add(b); }
  if (B.beam) { beam = new THREE.Group(); beam.position.set(...B.beamAt); beam.add(sm(B.beam)); hIntact.add(beam); }
  if (B.ant) { ant = new THREE.Group(); ant.position.set(...B.antAt); ant.add(lodMesh(B.ant, F && F.ant)); if (B.antNet) ant.add(B.antNet.mesh()); hIntact.add(ant); }
  // ---- RUNAWAY
  const R = B.rw, rw = new THREE.Group(), rIntact = new THREE.Group(), rRuin = mesh(R.ruin), glowMat = M.glow.clone(); g.add(rw); rw.add(rIntact, rRuin);
  rIntact.add(lodMesh(R.S, F && F.rw.S, null, false)); const glow = new THREE.Mesh(geoFrom(R.G.build()), glowMat); rIntact.add(glow);
  let ring = null, arm = null;
  if (R.ring) { ring = new THREE.Group(); ring.position.set(...R.ringAt); ring.add(mesh(R.ring)); rIntact.add(ring); }
  let core = null; if (R.core) { core = new THREE.Mesh(geoFrom(R.core.build()), glowMat); core.position.set(...R.coreAt); rIntact.add(core); }
  if (R.arm) { arm = new THREE.Group(); arm.position.set(...R.armAt); arm.add(mesh(R.arm)); rIntact.add(arm); }
  const rTeam = new THREE.Mesh(new THREE.CylinderGeometry(B.r * 0.95, B.r * 0.95, 0.2, 6, 1, true), team); rTeam.position.y = 0.95; rIntact.add(rTeam);   // a red band round the plinth: readable ownership
  // shards left round a site the machines lost
  const shards = new Geo(); for (let i = 0; i < 7; i++) { const a = r() * 6.28, d = B.r + 2 + r() * 4; shard(shards, Math.cos(a) * d, Math.sin(a) * d, 1 + r() * 2.2, 0.8 + r() * 0.8, (r() - 0.5) * 0.9, r() * 6, i % 2 ? DEADC : COMP); }
  const rShards = mesh(shards); g.add(rShards);

  const st = { side, style: side === 2 ? 'rw' : 'human', cond: 'intact', grow: 1, hadRW: false, hp: 1, flicker: 0, smoke: null, fx: null, s: null, t: 0 };
  const ud = { team, kind, h: B.h, r: B.r + 1, stackTops: B.stackTops || R.stackTops || null, faction: true };
  function apply() {
    const H = st.style === 'human', dead = st.cond === 'destroyed', dmg = st.cond === 'damaged';
    human.visible = H || st.side === 2;   // under a machine site the 1980 ruin stays
    hIntact.visible = H && !dead; hRuin.visible = (H && dead) || (!H); hDmg.visible = H && dmg;
    rw.visible = !H; rIntact.visible = !H && !dead; rRuin.visible = !H && dead;
    rShards.visible = H && st.hadRW;
    mil.visible = st.side === 1; civ.visible = st.side === 0;
    if (flag) flag.visible = !dmg;
    if (mast) mast.visible = !dmg;   // shot away (a fallen one is in the damage geometry)
    glow.material = dead ? M.glowDead : glowMat;
  }
  ud.setSide = side => {
    const was = st.side; st.side = side;
    team.color.setHex(TEAMC[side] ?? 0x888888);
    if (side === 2 && st.style !== 'rw') { st.style = 'rw'; st.grow = 0; if (st.cond === 'destroyed') st.cond = 'intact'; }   // the machines build over the ruin
    else if (side !== 2 && st.style === 'rw') { st.style = 'human'; st.hadRW = true; st.cond = st.cond === 'destroyed' ? 'destroyed' : 'intact'; }
    apply();
  };
  ud.attach = ({ fx, s }) => { st.fx = fx; st.s = s; };
  ud.onHp = k => {
    st.hp = k;
    if (k < 0.5 && k > 0 && st.cond === 'intact') {
      st.cond = 'damaged'; apply();
      if (st.fx && st.s) { const e = st.fx.burn(st.s.x + (r() - 0.5) * 4, st.s.y + B.h * 0.5, st.s.z + (r() - 0.5) * 4, 6, 0.9); e.smoulder = 1e9; st.smoke = e; st.fx.scorch.add({ x: st.s.x + 3, y: st.s.y + 0.1, z: st.s.z + 2, size: 5, a: 0.8, tile: 0, n: new THREE.Vector3(0, 1, 0) }); }
    }
  };
  ud.setState = state => {
    if (state === 'destroyed') { st.cond = 'destroyed'; if (st.smoke) { st.smoke.smoulder = 90; st.smoke = null; } if (st.fx && st.s) for (let i = 0; i < 3; i++) st.fx.scorch.add({ x: st.s.x + (r() - 0.5) * B.r * 1.6, y: st.s.y + 0.1, z: st.s.z + (r() - 0.5) * B.r * 1.6, size: 4 + r() * 4, a: 0.9, tile: 0, n: new THREE.Vector3(0, 1, 0) }); }
    else { st.cond = 'intact'; st.hp = 1; if (st.smoke) { st.smoke.smoulder = 20; st.smoke = null; } if (st.style === 'rw') st.grow = 0; }
    apply();
  };
  let fenced = false;
  ud.tick = (dt, t) => {
    st.t = t;
    if (!fenced && GROUND.fn && st.s && st.s.I) { fenced = true; const f = buildFence(g, st.s.I, B.r + 4); if (f) hIntact.add(f); }   // ngc/world-polish
    if (flag && flag.visible) { flag.rotation.y = Math.sin(t * 2.1 + g.position.x) * 0.35 - 0.3; flag.children[0].rotation.y = Math.sin(t * 5 + g.position.z) * 0.08; }
    if (beam && hIntact.visible && st.cond !== 'destroyed') beam.rotation.x = Math.sin(t * 1.4 + g.position.x) * 0.28;
    if (ant && hIntact.visible && st.cond !== 'damaged') ant.rotation.y += dt * 1.25;   // ~12 rpm
    if (ring && rIntact.visible) ring.rotation.y -= dt * 2.2;
    if (core && rIntact.visible) { core.rotation.y += dt * 0.8; core.position.y = R.coreAt[1] + Math.sin(t * 1.3) * 0.4; }
    if (arm && rIntact.visible) arm.position.x = Math.sin(t * 0.7) * 4;
    if (rIntact.visible) {
      if (st.grow < 1) {   // growing out of the ground, seams blazing, sparks
        st.grow = Math.min(1, st.grow + dt / 9); rIntact.scale.set(1, Math.max(0.02, st.grow), 1);
        glowMat.color.setRGB(0.6 + 0.4 * Math.sin(t * 12), 1, 1);
        if (st.fx && st.s && Math.random() < dt * 14) st.fx.add.spawn(st.s.x + (Math.random() - 0.5) * B.r * 1.6, st.s.y + B.h * st.grow * Math.random() * 1.6, st.s.z + (Math.random() - 0.5) * B.r * 1.6, 0, 1.5, 0, 0.5, 0.6, 0.1, 0.5, 0.95, 1, 1);
      } else {
        const p = 0.75 + 0.25 * Math.sin(t * 1.7 + g.position.x * 0.1), f = st.cond === 'damaged' ? (Math.sin(t * 23) * Math.sin(t * 7.3) > 0.2 ? 0.25 : 1) : 1;
        glowMat.color.setRGB(0.56 * p * f, 0.96 * p * f, 1.0 * p * f);
      }
    }
  };
  ud.state = st;
  apply();
  if (side === 2) { st.style = 'rw'; apply(); }
  g.userData = ud;
  return g;
}

// ------------------------------------------------------------------------------------------- site dressing
// Not war targets: the helipad's windsock, edge lights and ops shack; the fortress collar over a cave shaft; the
// RUNAWAY power pylons that march across a machine-held island. world/life.js owns these and polls island owners.
export function buildPadDressing(r0 = 8.5) {
  const g = new THREE.Group(), G = new Geo(), lights = G;   // one mesh for the static parts (draw calls)
  for (let i = 0; i < 12; i++) {
    const a = i / 12 * Math.PI * 2, x = Math.cos(a) * (r0 + 1.2), z = Math.sin(a) * (r0 + 1.2);
    if (!RKS) { lights.box(x, 0, z, 0.35, 0.25, 0.35, i % 3 ? col(0xffe860) : col(0x50c060), 1); continue; }
    // RENDERKIT materials: a real edge light - a squat grey housing on a concrete footing, a small amber / green lens
    lights.box(x, 0, z, 0.42, 0.06, 0.42, CONC2, 1).box(x, 0.06, z, 0.2, 0.16, 0.2, col(0x3a3c3e), 1).cyl(x, 0.22, z, 0.07, 0.09, 6, i % 3 ? col(0xc9a646) : col(0x4f8a58), 2);
  }
  if (FINE) {   // look-buildings: a hinged windsock mast with its frame, red / white bands, an obstruction lamp; the ops shack
    // as a framed hut with its door, windows, a radio aerial and the fire point
    G.box(r0 + 6, -0.1, 0, 0.9, 0.22, 0.9, CONC, 1); G.box(r0 + 6, 0.12, 0, 0.3, 0.08, 0.3, STEEL, 1); G.cyl(r0 + 6, 0.2, 0, 0.07, 5.2, 8, col(0xd8d8d0), 0, 0.05);
    for (let k = 0; k < 4; k++) G.cyl(r0 + 6, 1.2 + k * 1.1, 0, 0.072, 0.5, 8, col(0xb02a22), 0, 0.071);
    G.cyl(r0 + 6, 5.45, 0, 0.09, 0.14, 8, col(0xc9a646), 2); G.box(r0 + 6.2, 0.9, 0, 0.12, 0.12, 0.05, STEEL, 0);
    G.push(r0 + 9, 0, 4); cabinF(G, 3.2, 2.5, 2.4, col(0xc8c4b0), { door: [0.8, 0.85], wins: [[-0.7, 1.0]], backWins: [[0, 1.2]], doorC: col(0x2f5a3a) });
    G.box(0.8, -0.05, 1.55, 1.1, 0.12, 0.7, CONC, 1); pipe(G, [-1.4, 2.6, -0.9], [-1.4, 6.5, -0.9], 0.02, 4, DARK); G.box(-1.4, 2.6, -1.0, 0.1, 0.2, 0.1, DARK, 0);
    G.box(1.8, 0, -0.4, 0.5, 1.0, 0.3, col(0xa8281e), 1); G.pop();
  } else {
  G.cyl(r0 + 6, 0, 0, 0.07, 5.5, 5, col(0xd8d8d0), 0); G.box(r0 + 6, 0, 0, 0.8, 0.12, 0.8, CONC, 1);
  G.push(r0 + 9, 0, 4).box(0, 0, 0, 3.2, 2.5, 2.4, col(0xc8c4b0), 1).box(0, 2.5, 0, 3.4, 0.12, 2.6, DARK, 0).pop();
  }
  const solid = HI ? meshS(G) : mesh(G); g.add(solid);
  // windsock: a cone of orange and white bands that swings to the wind and fills with it
  const sock = new THREE.Group(); sock.position.set(r0 + 6, 5.3, 0); g.add(sock);
  const S = new Geo(); for (let k = 0; k < 4; k++) S.push(0, 0, 0, 0, 0, -Math.PI / 2).cyl(0, k * 0.55, 0, 0.42 - k * 0.07, 0.55, 8, k % 2 ? col(0xf0f0ea) : col(0xe8641e), 0, 0.35 - k * 0.07).pop();
  const sm = new THREE.Mesh(geoFrom(S.build()), worldMaterial({ side: THREE.DoubleSide })); sock.add(sm);
  g.userData = { sock, sm };
  return g;
}
// the collar over a cave shaft: machine fortress (side 2) or our sandbagged, floodlit shaft head (side 1)
export function buildShaftCollar(holeR = 9) {
  const g = new THREE.Group(), RW = new Geo(), GL = new Geo(), HU = new Geo(), r = rng(4242);
  // RUNAWAY: an armoured ring with four leaning pylons, seams round the lip
  for (let i = 0; i < 12; i++) { const a0 = i / 12 * Math.PI * 2, a1 = (i + 1) / 12 * Math.PI * 2, R0 = holeR + 2.2, R1 = holeR + 5; RW.quad([Math.cos(a1) * R0, 1.4, -Math.sin(a1) * R0], [Math.cos(a0) * R0, 1.4, -Math.sin(a0) * R0], [Math.cos(a0) * R1, 0, -Math.sin(a0) * R1], [Math.cos(a1) * R1, 0, -Math.sin(a1) * R1], i % 2 ? COMP : COMP2); RW.quad([Math.cos(a0) * R0, 1.4, -Math.sin(a0) * R0], [Math.cos(a1) * R0, 1.4, -Math.sin(a1) * R0], [Math.cos(a1) * R0, -1, -Math.sin(a1) * R0], [Math.cos(a0) * R0, -1, -Math.sin(a0) * R0], COMP); }
  for (let k = 0; k < 4; k++) { const a = k * Math.PI / 2 + Math.PI / 4, x = Math.cos(a) * (holeR + 4), z = Math.sin(a) * (holeR + 4); RW.push(x, 0, z, -a + Math.PI / 2, 0, 0); RW.push(0, 0, 0, 0, -0.32, 0).pyramid(0, 0, 0, 1.6, 1.1, 12, CER).pop(); RW.pop(); GL.push(x, 0, z, -a + Math.PI / 2).push(0, 0, 0, 0, -0.32, 0).box(0, 10.6, 0.1, 0.25, 1.2, 0.25, WHITE, 0).pop().pop(); }
  for (let i = 0; i < 24; i++) { const a0 = i / 24 * Math.PI * 2, a1 = (i + 1) / 24 * Math.PI * 2, R0 = holeR + 2.25; seam(GL, [Math.cos(a0) * R0, 1.45, -Math.sin(a0) * R0], [Math.cos(a1) * R0, 1.45, -Math.sin(a1) * R0], 0.12); }
  // 1980: sandbag ring with gaps, floodlights, a hoist frame
  const huBuild = (HU, r) => {
    for (let k = 0; k < 6; k++) { const a0 = k / 6 * Math.PI * 2 + 0.15, a1 = a0 + 0.75, R = holeR + 3; sandbags(HU, Math.cos(a0) * R, Math.sin(a0) * R, Math.cos(a1) * R, Math.sin(a1) * R, 2, r); }
    for (const a of [0.6, 2.2, 3.8, 5.4]) floodlight(HU, Math.cos(a) * (holeR + 6), Math.sin(a) * (holeR + 6));
  };
  huBuild(HU, r);
  const HUF = HI ? coarse(() => { const G2 = new Geo(); huBuild(G2, rng(4242)); return G2; }) : null;   // look-buildings: the classic ring past LOD_FAR
  const rw = new THREE.Group(), glowMat = mats().glow.clone(); rw.add(mesh(RW), new THREE.Mesh(geoFrom(GL.build()), glowMat));
  const hu = lodMesh(HU, HUF); g.add(rw, hu);
  g.userData = { rw, hu, glowMat, setSide(side) { rw.visible = side === 2; hu.visible = side === 1; } };
  return g;
}
// a RUNAWAY power pylon: a tapered composite mast with insulator rings; cables are drawn between them
export function buildRWPylon() {
  const S = new Geo(), G = new Geo();
  S.cyl(0, -0.5, 0, 0.9, 1.0, 6, COMP, 2, 0.9); S.cyl(0, 0.5, 0, 0.55, 11, 6, CER2, 0, 0.25); S.box(0, 10.6, 0, 3.2, 0.3, 0.4, COMP, 0);
  for (const x of [-1.4, 1.4]) G.cyl(x, 9.9, 0, 0.16, 0.7, 6, WHITE, 2);
  G.cyl(0, 4, 0, 0.5, 0.12, 6, WHITE, 0, 0.48);
  const g = new THREE.Group(), glowMat = mats().glow.clone(); g.add(mesh(S), new THREE.Mesh(geoFrom(G.build()), glowMat));
  g.userData = { glowMat, tops: [[-1.4, 10.4, 0], [1.4, 10.4, 0]] };
  return g;
}
