// M113A2 exterior model: the aluminium box at real dimensions (4.86 x 2.69 m, hull roof 1.85 m), sloped glacis with the
// plywood trim vane (folded / raised), driver's hatch with periscopes, exhaust and intake grilles on the right front,
// commander's cupola with the M2HB, rear cargo hatch, the power ramp (opens to the ground), 5 dual roadwheels per
// side on torsion arms, front sprocket, rear idler, T130 track without support rollers (the top run rides the wheels).
// Same house style and running-gear kit as the M60A3 (tankmodel.js); smooth lofted hull, turned and rounded parts
// (ngc/look-armor shape pass, armorloft.js). Frame: trackfm's hull frame (z aft), origin midway
// between roadwheels 1 and 5.
// Blueprint (ngc/look-armor): TM 55-2350-224-14 fig. 1-4 "M113A3 and M113A2" (HQDA, PD), side and rear views traced at
// 90.04 px/m (tools/blueprint/m113a2/): hull z -2.316..2.549 (191.5 in), nose top 0.95 m, 45 deg glacis to the 1.85 m roof
// at z -1.416, the rear face leaning in to z 2.30 at the roof, 16 in clearance, hull +-1.283 (rear view); the commander's
// cupola at z -0.95 (side trace, TM 55 fig. 1-3 photo). The same hull carries the M163 VADS (variant 'm741').
import * as THREE from 'three';
import { M113A2 } from './m113.js';
import { weathered, buildRunningGear, MAT, camoColor, LM } from './tankmodel.js';
import { loftGeo, lathe, rbox, tube, paintVerts, mergeIndexed, stationList, pl } from './armorloft.js';   // ngc/look-armor shape pass: smooth lofts
import { decal as rkDecal } from '../../renderkit/gamemats.js';   // RENDERKIT surface
import { buildM2HB } from './mggeo.js';

const V3 = (x = 0, y = 0, z = 0) => new THREE.Vector3(x, y, z);
/** @param {THREE.BufferGeometry} g @param {THREE.EulerOrder} [order] */
const placed = (g, x, y, z, rx = 0, ry = 0, rz = 0, order = 'XYZ') => g.applyMatrix4(new THREE.Matrix4().compose(V3(x, y, z), new THREE.Quaternion().setFromEuler(new THREE.Euler(rx, ry, rz, order)), V3(1, 1, 1)));
const cylY = (r, h, seg = 12, x = 0, y = 0, z = 0, r2 = r) => new THREE.CylinderGeometry(r2, r, h, seg).translate(x, y, z);

function stencil(text, w = 256, h = 64) {
  if (typeof document === 'undefined') return null;   // (headless node builds: tools/defenceunitsbench.mjs builds the M163 on this hull)
  const c = document.createElement('canvas'); c.width = w; c.height = h; const x = c.getContext('2d');
  x.font = 'bold 44px "Courier New", monospace'; x.textAlign = 'center'; x.textBaseline = 'middle'; x.fillStyle = '#e4e0cc'; x.fillText(text, w / 2, h / 2 + 2);
  x.globalCompositeOperation = 'destination-out'; x.fillRect(0, h / 2 - 1, w, 2);
  const t = new THREE.CanvasTexture(c); t.colorSpace = THREE.SRGBColorSpace; return t;
}
function decal(tex, w, h, pos, rotY = 0, rotX = 0) {
  if (!tex) return new THREE.Group();
  const m = new THREE.Mesh(new THREE.PlaneGeometry(w, h), rkDecal(() => new THREE.MeshLambertMaterial({ map: tex, transparent: true, depthWrite: false, polygonOffset: true, polygonOffsetFactor: -2 }), { map: tex }));   // RENDERKIT surface
  m.position.copy(pos); m.rotation.set(rotX, rotY, 0, 'YXZ'); return m;
}

export const APC = {
  DRIVER_EYE: [-0.62, 1.62, -1.40], COMMANDER_EYE: [0.06, 1.75, -0.95], TROOP_EYE: [0, 1.4, 1.9],
  RAMP_HINGE: [0, 0.55, 2.53], RAMP_LEAN: -0.197, VANE_HINGE: [0, 0.95, -2.32],   // the ramp leans in 0.249 m over 1.25 m (D)
  NOSE: -2.316, REAR: 2.549, ROOF: 1.85, ROOF_FRONT: -1.416, ROOF_REAR: 2.30, HW: 1.283,
};
export function buildM113Mesh(opts = {}) {
  const T = M113A2.TRACK, seed = opts.seed ?? 8.3, dirt = opts.dirt ?? 1;
  // opts.variant 'm741': the M741A1 carrier of the M163 VADS (TM 55-2350-224-14 fig. 1-16): same hull, no commander's
  // cupola / M2 / cargo hatch (the Vulcan turret sits on the roof); opts.codes = [unit, vehicle] bumper codes
  const M741 = opts.variant === 'm741', [UNIT, VEH] = opts.codes || ['2-41IN', 'C-12'];
  const root = new THREE.Group(); root.name = 'M113A2';
  const paintM = MAT.paint(), steel = MAT.steel(), bright = MAT.bright(), rubber = MAT.rubber(), glass = MAT.glass(), black = MAT.black();
  const steelP = LM(0x4c4a3c, {}, 'armor'), trackSteel = LM(0x34302a, {}, 'grimy');   // RENDERKIT surface roles
  const W = weathered(seed, null, dirt), P = g => paintVerts(g, W);
  const hull = new THREE.Group(); hull.name = 'hull'; root.add(hull);
  const shell = [], glassIn = [];
  // ---- hull (ngc/look-armor shape pass): the welded 5083 aluminium box as two smooth lofts with tight superellipse
  // corners (exponents ~20-24: plate edges with a weld radius, not facets). (A) the lower hull between the tracks: the
  // lower front plate from the nose back to the 16 in belly, the floor, the rear face's foot. (B) the upper hull out over
  // the tracks from the sponson floor (0.80, just above the track's top run): nose plate, 45 deg glacis to the roof at
  // z -1.416, roof 1.85, the rear face leaning in from 2.549 to 2.30 (TM 55 fig. 1-4, traced)
  const c = M113A2.HULL.CLEAR, uw = APC.HW, lw = 0.88, sy = 0.80, N = APC.NOSE, R = APC.REAR;
  const topPL = pl([[N, 0.95], [APC.ROOF_FRONT, APC.ROOF], [APC.ROOF_REAR, APC.ROOF], [R, 0.62]]);
  const topY = z => { let s = 0; for (const d of [-0.03, -0.015, 0, 0.015, 0.03]) s += topPL(Math.min(R, Math.max(N, z + d))); return s / 5; };   // welded edges: ~3 cm round
  const gY = z => Math.min(APC.ROOF, 0.95 + (z - N));   // 45 deg glacis (placements)
  const lowPL = pl([[N, 0.66], [N + (0.66 - c) / 0.62, c], [2.30, c], [R, 0.50]]);
  const zsA = stationList([[N + 0.005, N + 0.5, 0.04], [N + 0.5, 2.2, 0.3], [2.2, R, 0.03]]);   // (5 mm behind the nose: its cap does not fight (B)'s
  const hullA = loftGeo(z => { const t = Math.min(topY(z), sy + 0.1), b = lowPL(z); return { T: t, B: b, W: lw, ym: b + 0.55 * (t - b), nT: 12, nB: 20 }; }, zsA, { n: 36 });
  const zB1 = 2.30 + (APC.ROOF - sy) / (APC.ROOF - 0.62) * (R - 2.30) - 0.01;
  const zsB = stationList([[N, APC.ROOF_FRONT + 0.1, 0.03], [APC.ROOF_FRONT + 0.1, 2.2, 0.3], [2.2, zB1, 0.03]]);
  const hullB = loftGeo(z => { const t = Math.max(sy + 0.003, topY(z)); return { T: t, B: sy, W: uw, ym: Math.min(sy + 0.03, (sy + t) / 2), nT: 40, nB: 30 }; }, zsB, { n: 44 });   // (nT 40: the side plates stay flat to ~4 cm under the roof edge)
  const parts = [P(hullA), P(hullB)];
  for (const s of [-1, 1]) {
    parts.push(P(rbox(0.05, 0.1, 4.6, 0.012).translate(s * (uw + 0.02), sy + 0.04, 0.1)));   // track shroud lip along the sponson edge
    // headlight clusters with their bent brush guards on the glacis corners, tail lights on the rear face
    parts.push(P(rbox(0.22, 0.16, 0.12, 0.03).translate(s * 1.0, 1.22, -2.06)));
    hull.add(new THREE.Mesh(lathe([[0, 0], [0.055, 0, 1], [0.055, 0.025], [0.045, 0.032], [0, 0.034]], 14).rotateX(-Math.PI / 2).translate(s * 0.95, 1.24, -2.12), glass));
    hull.add(new THREE.Mesh(rbox(0.12, 0.1, 0.04, 0.01).translate(s * 1.05, 1.62, 2.37), MAT.red()));
    const g0 = V3(s * 0.86, 1.12, -2.15), g1 = V3(s * 0.86, 1.33, -2.04), g2 = V3(s * 0.9, 1.37, -2.02), g3 = V3(s * 1.12, 1.37, -2.02), g4 = V3(s * 1.16, 1.33, -2.04), g5 = V3(s * 1.16, 1.12, -2.15);
    for (const [a, b] of [[g0, g1], [g1, g2], [g2, g3], [g3, g4], [g4, g5]]) parts.push(P(tube(a, b, 0.013, 0.013, 8)));
    // tow eyes front and rear
    hull.add(new THREE.Mesh(mergeIndexed([placed(new THREE.TorusGeometry(0.05, 0.022, 6, 12), s * 0.65, 0.74, -2.33, 0, Math.PI / 2, 0), rbox(0.1, 0.12, 0.06, 0.015).translate(s * 0.65, 0.74, -2.29)]), steelP));
    hull.add(new THREE.Mesh(mergeIndexed([placed(new THREE.TorusGeometry(0.05, 0.022, 6, 12), s * 0.7, 0.62, 2.57, 0, Math.PI / 2, 0), rbox(0.1, 0.12, 0.06, 0.015).translate(s * 0.7, 0.62, 2.54)]), steelP));
    // pioneer tools in their brackets on the roof sides (shovel, pick, axe)
    parts.push(P(rbox(0.06, 0.05, 1.2, 0.015).translate(s * 1.1, 1.88, 0.4)));
    for (const z of [-0.1, 0.9]) parts.push(P(rbox(0.1, 0.04, 0.04, 0.008).translate(s * 1.1, 1.87, z)));
  }
  // exhaust grille and air inlet on the right front (roof / glacis), the exhaust outlet on the glacis
  { const gr = []; for (let k = 0; k < 7; k++) gr.push(rbox(0.55, 0.02, 0.035, 0.006).translate(0.75, 1.86, -1.33 + k * 0.1)); hull.add(new THREE.Mesh(mergeIndexed(gr), black)); }
  parts.push(P(rbox(0.62, 0.03, 0.78, 0.01).translate(0.75, 1.852, -1.03)));   // the grille's frame
  const ex = new THREE.Mesh(rbox(0.42, 0.06, 0.32, 0.02), black); ex.position.set(0.95, 1.40, -1.88); ex.rotation.x = -Math.PI / 4; ex.userData.heat = 1; hull.add(ex);
  // driver's hatch (front left) with four periscopes: coaming ring, the hatch hinged at the rear
  const dh = new THREE.Group(); dh.position.set(-0.62, 1.86, -1.12); hull.add(dh);   // at the roof's front edge (TM 55 fig. 1-3 photo)
  parts.push(P(lathe([[0.29, -0.02], [0.36, -0.02, 1], [0.365, 0.03], [0.35, 0.05, 1], [0.29, 0.05, 1], [0.29, -0.02]], 28).translate(-0.62, 1.86, -1.12)));
  for (const a of [-0.9, -0.3, 0.3, 0.9]) { const pe = new THREE.Mesh(rbox(0.13, 0.08, 0.06, 0.012), glass); pe.position.set(Math.sin(a) * 0.3, 0.06, -Math.cos(a) * 0.3); pe.rotation.y = -a; dh.add(pe); glassIn.push(pe); }
  const dHatch = new THREE.Group(); dHatch.position.set(0, 0.05, 0.18); dh.add(dHatch); dHatch.add(new THREE.Mesh(P(lathe([[0, 0], [0.28, 0, 1], [0.28, 0.025], [0.22, 0.045], [0, 0.05]], 24).translate(0, 0, -0.18)), paintM));
  // cargo hatch (roof rear): its frame, and the hatch hinged at the rear
  if (!M741) parts.push(P(rbox(1.7, 0.03, 1.55, 0.012).translate(0, 1.865, 1.45)));
  const cargo = new THREE.Group(); cargo.position.set(0, 1.88, 2.22); hull.add(cargo);
  cargo.add(new THREE.Mesh(P(rbox(1.6, 0.05, 1.45, 0.015).translate(0, 0, -0.72)), paintM));
  for (const x of [-0.5, 0.5]) cargo.add(new THREE.Mesh(tube([x - 0.1, 0.03, -1.2], [x + 0.1, 0.03, -1.2], 0.012, 0.012, 6), steel));
  // ramp: hinged at the bottom of the rear plate, leaning in with the rear face; the door in it, handle, stencil
  const ramp = new THREE.Group(); ramp.name = 'ramp'; ramp.position.set(...APC.RAMP_HINGE); hull.add(ramp);
  const rp = [P(rbox(1.86, 1.3, 0.06, 0.02).translate(0, 0.65, 0.0)), P(rbox(0.62, 1.02, 0.03, 0.012).translate(0.42, 0.72, 0.04))];
  for (const x of [-0.75, 0.75]) rp.push(P(lathe([[0, -0.06], [0.05, -0.06, 1], [0.05, 0.06, 1], [0, 0.06]], 10).rotateZ(Math.PI / 2).translate(x, 0.02, 0.0)));   // the ramp hinges
  ramp.add(new THREE.Mesh(mergeIndexed(rp), paintM));
  ramp.add(new THREE.Mesh(rbox(0.06, 0.12, 0.03, 0.008).translate(0.18, 0.75, 0.065), steel));   // door handle
  ramp.add(decal(stencil(UNIT + '  ' + VEH, 512, 64), 0.9, 0.11, V3(-0.4, 1.05, 0.04), 0, 0));
  // trim vane: the plywood board hinged at the bottom of the glacis with its handles and edge frame; folded on the
  // glacis, raised it stands forward of the bow (TM 55 fig. 1-5 photo)
  const vane = new THREE.Group(); vane.position.set(...APC.VANE_HINGE); hull.add(vane);
  const vaneM = LM(0x6a6a46, {}, 'flat');
  vane.add(new THREE.Mesh(paintVerts(rbox(2.2, 0.03, 1.12, 0.012).translate(0, 0, 0.56), (ctr) => camoColor(ctr.x, ctr.y + 5, ctr.z - 3, seed, new THREE.Color())), paintM));
  vane.add(new THREE.Mesh(mergeIndexed([rbox(2.25, 0.05, 0.05, 0.015).translate(0, 0.02, 1.1), ...[-0.35, 0.35].map(x => tube([x, 0.02, 0.35], [x, 0.02, 0.65], 0.012, 0.012, 6))]), vaneM));
  // commander's cupola + M2HB on its pintle (rotates with the gun): the cast ring with 5 vision blocks, domed hatch
  const cup = new THREE.Group(); cup.position.set(...M113A2.MG.PIVOT.map((v, i) => i === 1 ? 1.85 : v)); hull.add(cup);
  cup.add(new THREE.Mesh(P(lathe([[0.36, 0], [0.49, 0, 1], [0.49, 0.03], [0.475, 0.22], [0.45, 0.25, 1], [0.38, 0.27], [0.36, 0.27, 1], [0.36, 0.0]], 32)), paintM));
  { const vb = []; for (let k = 0; k < 5; k++) { const a = (k - 2) * 0.6; vb.push(placed(rbox(0.13, 0.07, 0.03, 0.008), Math.sin(a) * 0.475, 0.13, -Math.cos(a) * 0.475, 0.05, -a, 0, 'YXZ')); }
    const vbm = new THREE.Mesh(mergeIndexed(vb), glass); cup.add(vbm); glassIn.push(vbm); }
  const mg = new THREE.Group(); mg.position.set(0, 0.42, -0.05); cup.add(mg);   // receiver top ~2.35 m; the 98.3 in overall height is to the top of the gun (D)
  const mgEl = new THREE.Group(); mg.add(mgEl);
  { const m2 = buildM2HB({ metal: black, dark: steel, can: LM(0x4a4a32, { flatShading: false }, 'flat') }).group; m2.position.z = 0.05; mgEl.add(m2); }   // M2HB from FM 23-65 / TM 9-1005-213-10 (units/armor/mggeo.js)
  mg.add(new THREE.Mesh(cylY(0.03, 0.3, 8, 0, -0.15, 0), steelP));                          // pintle
  const cHatch = new THREE.Group(); cHatch.position.set(0, 0.28, 0.3); cup.add(cHatch); cHatch.add(new THREE.Mesh(P(lathe([[0, 0], [0.37, 0, 1], [0.37, 0.025], [0.3, 0.05], [0, 0.056]], 28).translate(0, 0, -0.3)), paintM));
  // antennas
  for (const [x, z] of [[-1.05, 1.9], [1.05, -0.9]]) { const a = new THREE.Mesh(cylY(0.011, 2.6, 4, 0, 1.3, 0), black); a.position.set(x, 1.85, z); a.rotation.x = 0.1; hull.add(a); hull.add(new THREE.Mesh(cylY(0.045, 0.1, 10, x, 1.9, z), steelP)); }
  // M243 smoke grenade dischargers (4 tubes each) on the front corners of the roof - an M113A2 feature: one draw
  { const sm = []; for (const s of [-1, 1]) for (let k = 0; k < 4; k++) sm.push(placed(lathe([[0, -0.1], [0.042, -0.1, 1], [0.042, 0.09, 1], [0.047, 0.1], [0.032, 0.1, 1], [0.032, 0.05, 1], [0, 0.05]], 10).rotateX(-Math.PI / 2), s * (1.08 - (k % 2) * 0.09), 1.92 + Math.floor(k / 2) * 0.09, -1.35, 0.5, -s * 0.6, 0));
    hull.add(new THREE.Mesh(mergeIndexed(sm), steelP)); }
  // tow cable coiled on the left of the roof
  hull.add(new THREE.Mesh(mergeIndexed([0, 1, 2].map(k => new THREE.TorusGeometry(0.2 - k * 0.015, 0.02, 6, 18).rotateX(Math.PI / 2).translate(-0.85, 1.87 + k * 0.025, 1.3))), steel));
  // (no jerry cans on the rear: TM 55-2350-224-14 fig. 1-4 shows a clean rear face)
  const hullMesh = new THREE.Mesh(mergeIndexed(parts), paintM); hullMesh.name = 'hullShell'; hull.add(hullMesh); shell.push(hullMesh);
  hull.add(decal(stencil(UNIT), 0.4, 0.1, V3(-0.6, 0.82, -2.21), Math.PI, 0.55));
  hull.add(decal(stencil(VEH), 0.32, 0.08, V3(0.6, 0.82, -2.21), Math.PI, 0.55));
  for (const s of [-1, 1]) hull.add(decal(stencil(VEH.replace('-', ''), 256, 96), 0.5, 0.19, V3(s * (uw + 0.004), 1.45, 0.6), s * Math.PI / 2, 0));
  // ---- running gear: front sprocket, rear idler, 5 roadwheels, no support rollers
  const gearDef = s => ({
    x: s * T.GAUGE / 2, wheels: T.WHEELS.map(z => ({ z, r: T.WHEEL_R })), hubY0: T.WHEEL_R + T.THICK, armLen: 0.38, armUp: 0.12, armFwd: 1, housingIn: 0.12,
    rollers: [], idler: T.REAR, sprocket: T.FRONT, frontIsSprocket: true,
    track: { pitch: T.PITCH, width: T.WIDTH, thick: T.THICK * 0.8, pads: true, links: T.SHOES }, shocks: [0, 1, 4], discW: 0.09, discGap: 0.08,
  });
  const gear = [-1, 1].map(s => { const rg = buildRunningGear(gearDef(s), { steelP, steel, rubber, trackSteel, bright }, s); hull.add(rg.group); return rg; });
  if (M741) { hull.remove(cup); hull.remove(cargo); root.name = 'M741A1'; }
  const api = { group: root, hull, gear, shell, glassIn, setInside: v => { for (const m of glassIn) m.visible = !v; }, cupola: cup, mg, mgEl, ramp, vane, hatches: { driver: dHatch, cupola: cHatch, cargo } };
  // state: { travel, trackPos, mgAz, mgEl, ramp 0..1, vane 0..1, hatches: { driver, cupola, cargo }, inside }
  api.animate = (st = {}) => {
    for (let i = 0; i < 2; i++) { gear[i].update(st.travel ? st.travel[i] : null, st.trackPos ? st.trackPos[i] : 0); gear[i].setTrack(!(st.thrown && st.thrown[i])); }
    cup.rotation.y = st.mgAz || 0; mgEl.rotation.x = st.mgEl || 0;
    ramp.rotation.x = APC.RAMP_LEAN + (st.ramp || 0) * (1.32 - APC.RAMP_LEAN);   // from leaning with the rear face down to the ground
    vane.rotation.x = -Math.PI / 4 - (st.vane || 0) * 1.31;   // folded on the 45 deg glacis -> standing forward of the bow
    const h = st.hatches || {};
    dHatch.rotation.x = (h.driver || 0) * 1.7; cHatch.rotation.x = (h.cupola || 0) * 2.6; cargo.rotation.x = (h.cargo || 0) * 1.6;
    for (const m of glassIn) m.visible = !st.inside;
  };
  api.animate({});
  return api;
}
