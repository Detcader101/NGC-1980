// UH-1H "Huey" cockpit: a full 3D interior in helicopter-local space (x right, y up, nose -z, origin = CG), so it rides
// with the airframe and free look finds a whole cockpit. Pilot on the RIGHT (x +0.55), copilot left.
// - Instrument panel (UH-1H layout): pilot's ASI / attitude / altimeter, RMI / turn & slip / VSI, course indicator /
//   radar altimeter / clock; centre engine column: EGT, gas producer (N1), torque, dual tachometer (rotor + engine:
//   split needles = freewheel open), XMSN / engine oil, fuel pressure, DC / loadmeters / AC, fuel quantity; copilot's
//   duplicate flight instruments; MASTER CAUTION, RPM and FIRE lights on the panel top. Every face is a canvas drawn
//   live, round-robin (~15 Hz each); AC instruments drop / flag OFF without the inverter, failing avionics flicker.
// - Pedestal: caution panel (the 20 heli.js CAPTIONS) with TEST/RESET and LOW RPM AUDIO, ENGINE panel (GOV, DE-ICE,
//   MAIN FUEL), MISC panel (FORCE TRIM, HYD CONTROL, STAB ASSIST), radios (ARC-51BX, ARC-131 with LOGISTICS call,
//   ARC-134, ARN-82, ARN-83, APX-72). Overhead console: DC / AC power (BATTERY, MAIN GEN, INVERTER) and breakers.
//   Collective switch box: STARTER trigger, LANDING LIGHT.
// - Cyclic, collective with the throttle twist grip, pedals (both seats, linked) move with the applied controls; the
//   pilot's gloved hands ride the cyclic and the collective, legs go to the pedals.
import * as THREE from 'three';
import { CAPTIONS } from './heli.js';
import { RKS } from './renderkit/gamemats.js';   // ngc/look-huey: with RenderKit surface on, the hi-fi airframe (hueyhifi.js) provides the glazing and walls
import { HUEY_SKIN } from './hueyhifi.js';
import { rbox } from './hueygeo.js';
import { UH1_PANEL } from './uh1panel.js';
import { UH1_PEDESTAL } from './uh1pedestal.js';
import { UH1_OVERHEAD } from './uh1overhead.js';   // ngc/look-huey-2: traced TM -10 fig. 2-5 sheet 3 (tools/hueyoverhead.mjs)
import { buildHueySight } from './hueysight.js';   // ngc/huey-sight: the pilot's XM60 reflex sight on the infinity reflex sight mount
import { fpHand, sleeveGeo } from './units/infantry/handkit.js';   // ngc/look-people: smooth gloved hands and sleeves
import { SdfKit } from './units/infantry/sdfmesh.js';
import { SdfHandRecorder } from './units/infantry/humanfig.js';
import { figMaterial } from './units/infantry/figgeo.js';
import { FIG } from './units/infantry/meshkit.js';
// the pilot's gloved hand round a grip as one smooth surface (the first-person viewmodel's hand, look-people)
function gloveGeo(o) {
  const S = new SdfKit(), rec = new SdfHandRecorder(S, { k: 0.0026, skin: 'handR' }); fpHand(rec, o); const m = S.mesh(0.0031, { iters: 4 });
  const g = new THREE.BufferGeometry();
  g.setAttribute('position', new THREE.BufferAttribute(m.pos, 3)); g.setAttribute('normal', new THREE.BufferAttribute(m.nor, 3)); g.setAttribute('color', new THREE.BufferAttribute(m.col, 3));
  g.setAttribute('aFig', new THREE.BufferAttribute(m.fig, 4)); g.setAttribute('aRM', new THREE.BufferAttribute(m.rm, 2));
  g.setIndex(m.verts > 65535 ? new THREE.Uint32BufferAttribute(m.index, 1) : new THREE.Uint16BufferAttribute(m.index, 1)); g.computeBoundingSphere();
  return g;
}   // traced TM 55-1520-210-10 fig. 2-5 sheet 2 (tools/hueypedestal.mjs)   // traced TM 55-1520-210-10 fig. 2-4 (tools/hueypanel.mjs)
import { drawRwr } from './units/defence/cm.js';   // ngc/cmpolish: the radar warning scope   // circular, but only read inside buildHueyCockpit (after both modules ran)

export const HUEY_EYE = new THREE.Vector3(0.55, 0.16, -1.95), HUEY_EYE_PITCH = -0.16;
const clamp = (v, a, b) => Math.min(b, Math.max(a, v));
const TAU = Math.PI * 2, D2R = Math.PI / 180;
const SANS = 'Arial, "Liberation Sans", Helvetica, sans-serif';
const FL = -1.05, RF = 0.45, WX = 1.13;   // floor, roof, inner wall
const _v = new THREE.Vector3(), _w = new THREE.Vector3(), _up = new THREE.Vector3(0, 1, 0), _m4 = new THREE.Matrix4(), _m5 = new THREE.Matrix4();

function canvasTex(w, h) {
  const cv = document.createElement('canvas'); cv.width = w; cv.height = h;
  const tex = new THREE.CanvasTexture(cv); tex.colorSpace = THREE.SRGBColorSpace; tex.anisotropy = 4;
  return { cv, ctx: cv.getContext('2d'), tex };
}
// ---------------------------------------------------------------- dial drawing (angles in degrees, clockwise from 12)
const P2 = (R, r, a) => [R + Math.sin(a * D2R) * r, R - Math.cos(a * D2R) * r];
function txt(c, t, x, y, col, size, align = 'center', bold = true) { c.fillStyle = col; c.font = `${bold ? 'bold ' : ''}${Math.round(size)}px ${SANS}`; c.textAlign = align; c.textBaseline = 'middle'; c.fillText(t, x, y); }
function faceBg(c, W) { const R = W / 2; c.clearRect(0, 0, W, W); c.fillStyle = '#0c0d0e'; c.beginPath(); c.arc(R, R, R, 0, TAU); c.fill(); }
function band(c, R, a0, a1, col, r, w) { c.strokeStyle = col; c.lineWidth = w; c.beginPath(); c.arc(R, R, r, (a0 - 90) * D2R, (a1 - 90) * D2R); c.stroke(); }
function radial(c, R, a, col, r0, r1, w) { const [x0, y0] = P2(R, r0, a), [x1, y1] = P2(R, r1, a); c.strokeStyle = col; c.lineWidth = w; c.beginPath(); c.moveTo(x0, y0); c.lineTo(x1, y1); c.stroke(); }
function needle(c, R, a, len, col = '#f2f2ea', w = R * 0.07, tail = 0.2, cx = R, cy = R) {
  c.save(); c.translate(cx, cy); c.rotate(a * D2R); c.fillStyle = col; c.beginPath();
  c.moveTo(-w / 2, tail * R); c.lineTo(-w * 0.32, -len * 0.8); c.lineTo(0, -len); c.lineTo(w * 0.32, -len * 0.8); c.lineTo(w / 2, tail * R); c.closePath(); c.fill(); c.restore();
}
function hub(c, R, r = 0.09) { c.fillStyle = '#2a2b2c'; c.beginPath(); c.arc(R, R, R * r, 0, TAU); c.fill(); c.strokeStyle = '#666'; c.lineWidth = 1; c.stroke(); }
function offFlag(c, W, t = 'OFF', x = 0.3, y = 0.62, rot = -0.35) {   // red/white striped failure flag
  const R = W / 2; c.save(); c.translate(W * x, W * y); c.rotate(rot); const w = R * 0.62, h = R * 0.24;
  c.fillStyle = '#d82a18'; c.fillRect(-w / 2, -h / 2, w, h); c.strokeStyle = '#f4f0e0'; c.lineWidth = R * 0.03;
  for (let i = -3; i <= 3; i++) { c.beginPath(); c.moveTo(i * w / 6 - h / 2, h / 2); c.lineTo(i * w / 6 + h / 2, -h / 2); c.stroke(); }
  c.fillStyle = '#111'; c.fillRect(-w * 0.32, -h * 0.36, w * 0.64, h * 0.72); txt(c, t, 0, 1, '#f4f0e0', h * 0.62); c.restore();
}
const lin = (v0, a0, v1, a1) => v => a0 + clamp((v - v0) / (v1 - v0), -0.02, 1.04) * (a1 - a0);   // needles stop just past the ends
// a standard round gauge face: ticks, labels, coloured arcs, red radials, title
function dialFace(c, W, o) {
  const R = W / 2, m = o.map; faceBg(c, W);
  for (const [va, vb, col] of o.bands || []) band(c, R, m(va), m(vb), col, R * 0.86, R * 0.09);
  c.strokeStyle = '#ecebe2';
  for (let v = o.v0; v <= o.v1 + 1e-6; v += o.minor) {
    const maj = Math.abs(v / o.major - Math.round(v / o.major)) < 1e-4; radial(c, R, m(v), '#ecebe2', R * (maj ? 0.74 : 0.8), R * 0.92, maj ? R * 0.045 : R * 0.025);
  }
  for (const v of o.reds || []) radial(c, R, m(v), '#e8281a', R * 0.7, R * 0.96, R * 0.06);
  for (const [v, t] of o.labels || []) { const [x, y] = P2(R, R * (o.lr || 0.56), m(v)); txt(c, t, x, y, '#ecebe2', R * (o.ls || 0.2)); }
  if (o.title) o.title.split('|').forEach((t, i, a) => txt(c, t, R, R * (o.ty || 1.36) + (i - (a.length - 1) / 2) * R * 0.15, '#cfcdc0', R * (o.ts || 0.12)));
  if (o.unit) txt(c, o.unit, R, R * (o.uy || 0.62), '#cfcdc0', R * 0.11);
}

export function buildHueyCockpit({ classic = false } = {}) {
  const HF = RKS && !classic;   // hi-fi: the nose skin, glass, frames and lining come from the exterior model, seen from inside
  const g = new THREE.Group(); g.visible = false; g.name = 'hueyCockpit';
  // interior fill: the cabin is lit through the greenhouse, so every surface gets some self-light (like the jet's M())
  const M = (c, o = {}) => new THREE.MeshLambertMaterial({ color: c, emissive: new THREE.Color(c).multiplyScalar(0.5), ...o });
  const black = M(0x161718), panelM = M(0x1d1f20), glareM = M(0x101112), olive = M(0x4a5236), oliveD = M(0x353b28), lining = M(0x5c604c);
  const floorM = M(0x34372e), seatM = M(0x3a3e34), cushion = M(0x2c3127), armour = M(0x56603f), metal = M(0x7b8186), frameM = M(0x2c3029);
  const suit = M(0x5b6340), vest = M(0x4a5233), glove = M(0x5a4a3a), bootM = M(0x141414), redM = M(0xb81a10), whiteM = M(0xd8d8d0);
  // hi-fi: every block is a rounded box (no knife edges), cylinders get twice the segments
  const box = (w, h, d, m, x, y, z, p = g, rx = 0, ry = 0, rz = 0) => { const o = new THREE.Mesh(HF ? rbox(w, h, d, Math.min(0.012, 0.3 * Math.min(w, h, d)), 2) : new THREE.BoxGeometry(w, h, d), m); o.position.set(x, y, z); o.rotation.set(rx, ry, rz); p.add(o); return o; };
  const cyl = (r0, r1, h, m, x, y, z, p = g, rx = 0, rz = 0, seg = 8) => { const o = new THREE.Mesh(new THREE.CylinderGeometry(r0, r1, h, HF ? Math.max(16, seg * 2) : seg), m); o.position.set(x, y, z); o.rotation.set(rx, 0, rz); p.add(o); return o; };
  const plane = (w, h, mat, x, y, z, p = g) => { const o = new THREE.Mesh(new THREE.PlaneGeometry(w, h), mat); o.position.set(x, y, z); p.add(o); return o; };
  const lit = c => new THREE.MeshBasicMaterial({ color: c, toneMapped: false });
  const canvasMat = (t, k = 0.6) => new THREE.MeshLambertMaterial({ map: t.tex, emissive: 0xffffff, emissiveMap: t.tex, emissiveIntensity: k });
  // a flat polygon in the y-z plane at x (pts / holes as [z, y]); used for doors, walls and the pedestal sides
  const wallGeo = (pts, holes = []) => {
    const sh = new THREE.Shape(pts.map(([z, y]) => new THREE.Vector2(-z, y)));
    for (const h of holes) sh.holes.push(new THREE.Path(h.map(([z, y]) => new THREE.Vector2(-z, y))));
    const geo = new THREE.ShapeGeometry(sh); geo.rotateY(Math.PI / 2); return geo;   // shape x = -z -> local z
  };
  const wall = (x, pts, m, holes) => { const o = new THREE.Mesh(wallGeo(pts, holes), m); o.material.side = THREE.DoubleSide; o.position.x = x; g.add(o); return o; };
  // a quad from four corners (p00 p10 p11 p01), optionally bulged along n by sin(pi u) sin(pi v) (curved glass)
  const quadGeo = (p00, p10, p11, p01, bulge = 0, n = null, nu = 1, nv = 1, bu = 0) => {
    const pos = [], idx = [], P = new THREE.Vector3(), A = new THREE.Vector3(), B = new THREE.Vector3();
    for (let j = 0; j <= nv; j++) for (let i = 0; i <= nu; i++) {
      const u = i / nu, v = j / nv; A.copy(p00).lerp(p10, u); B.copy(p01).lerp(p11, u); P.copy(A).lerp(B, v);
      if (n) P.addScaledVector(n, bulge * Math.sin(Math.PI * v) * (bu ? Math.sin(Math.PI * u) : 1) + (bu ? 0 : bulge * 0.6 * Math.sin(Math.PI * u) * (1 - v)));
      pos.push(P.x, P.y, P.z);
    }
    for (let j = 0; j < nv; j++) for (let i = 0; i < nu; i++) { const a = j * (nu + 1) + i, b = a + nu + 1; idx.push(a, a + 1, b, a + 1, b + 1, b); }
    const geo = new THREE.BufferGeometry(); geo.setAttribute('position', new THREE.Float32BufferAttribute(pos, 3)); geo.setIndex(idx); geo.computeVertexNormals(); return geo;
  };
  const V3 = (x, y, z) => new THREE.Vector3(x, y, z);
  const tube = (pts, r, m = frameM, p = g) => { const o = new THREE.Mesh(new THREE.TubeGeometry(new THREE.CatmullRomCurve3(pts), Math.max(4, pts.length * 4), r, 6), m); p.add(o); return o; };
  // a limb between two points (static) or re-aimed per frame (setLimb)
  // hi-fi: limbs are flight-suit sleeves with folds (cuff at the far end), not tubes
  const limbGeo = HF && FIG ? sleeveGeo(1, 1, 0.82, { seg: 16, rows: 10, folds: 0.8 }).translate(0, 0.5, 0).rotateX(Math.PI) : new THREE.CylinderGeometry(1, 0.9, 1, HF ? 16 : 8);
  if (HF && FIG) suit.side = THREE.DoubleSide;
  const limb = (a, b, r, m) => { const o = new THREE.Mesh(limbGeo, m); o.userData.r = r; g.add(o); setLimb(o, a, b); return o; };
  function setLimb(o, a, b) { _v.subVectors(b, a); const L = _v.length(); o.position.copy(a).addScaledVector(_v, 0.5); o.quaternion.setFromUnitVectors(_up, _v.multiplyScalar(1 / L)); o.scale.set(o.userData.r, L, o.userData.r); }

  // ---------------------------------------------------------------- glass
  const glass = new THREE.MeshBasicMaterial({ color: 0xb8dcff, transparent: true, opacity: 0.06, depthWrite: false, side: THREE.DoubleSide });
  const green = new THREE.MeshBasicMaterial({ color: 0x3fae5a, transparent: true, opacity: 0.26, depthWrite: false, side: THREE.DoubleSide });
  const pane = (geo, m = glass) => { const o = new THREE.Mesh(geo, m); o.renderOrder = 5; g.add(o); return o; };

  // ---------------------------------------------------------------- windscreen, greenhouse, doors, nose
  // windscreen halves: glare shield (y -0.135, z -2.93 at the centre post, sweeping back to z -2.76 at the sides) up to
  // the roof (y 0.45, z -2.10 .. -1.98); bulged outward so they read as the Huey's big curved panes
  const wsB = HF ? HUEY_SKIN.frontAt(-0.125) : x => -2.93 + (Math.abs(x) - 0.03) / 1.07 * 0.17;   // windscreen bottom edge z at x (hi-fi: the inner skin at the glare shield height)
  if (!HF) {
  const wsN = V3(0, 0.45, -0.89).normalize();
  for (const s of [-1, 1]) {
    const b0 = V3(s * 0.03, -0.135, -2.93), b1 = V3(s * 1.1, -0.1, -2.76), t0 = V3(s * 0.03, RF, -2.1), t1 = V3(s * 1.12, 0.43, -1.98);
    pane(s > 0 ? quadGeo(b0, b1, t1, t0, 0.05, wsN, 8, 6) : quadGeo(b1, b0, t0, t1, 0.05, wsN, 8, 6));
    tube([V3(s * 1.1, -0.1, -2.76), V3(s * 1.11, 0.188, -2.415), V3(s * 1.12, 0.43, -1.98)], 0.03);   // A-pillar
    tube([V3(s * 0.03, RF - 0.01, -2.1), V3(s * 0.6, RF + 0.005, -2.06), V3(s * 1.12, 0.43, -1.98)], 0.025);   // roof bow
  }
  tube([V3(0, -0.13, -2.94), V3(0, 0.18, -2.56), V3(0, RF - 0.01, -2.1)], 0.026);   // centre post (follows the bulge)
  // greenhouse: green-tinted roof windows over each pilot, solid strip in the middle for the overhead console
  for (const s of [-1, 1]) {
    pane(quadGeo(V3(s * 0.23, RF, -2.1), V3(s * 1.1, 0.43, -1.98), V3(s * 1.1, 0.43, -1.42), V3(s * 0.23, RF, -1.42)), green);
    box(0.04, 0.03, 0.7, frameM, s * 0.66, RF - 0.01, -1.76); box(0.9, 0.04, 0.04, frameM, s * 0.66, RF - 0.01, -1.42);
  }
  box(0.46, 0.02, 0.7, lining, 0, RF, -1.76);                                    // roof strip over the console
  box(2.28, 0.02, 0.47, lining, 0, RF, -1.185);                                  // cabin roof lining, aft of the greenhouse
  // crew doors: big upper window following the A-pillar, small lower window ("kick window")
  const doorPts = [[-2.76, FL], [-1.15, FL], [-1.15, 0.43], [-1.98, 0.43], [-2.76, -0.1]];
  const upWin = [[-2.64, -0.3], [-1.25, -0.3], [-1.25, 0.37], [-2.0, 0.37], [-2.64, -0.06]], loWin = [[-2.6, -0.92], [-2.1, -0.92], [-2.1, -0.5], [-2.6, -0.5]];
  for (const s of [-1, 1]) {
    wall(s * WX, doorPts, olive, [upWin, loWin]);
    for (const w of [upWin, loWin]) { const o = pane(wallGeo(w)); o.position.x = s * (WX + 0.004); }
    box(0.03, 0.03, 1.39, frameM, s * (WX - 0.02), -0.3, -1.945); box(0.03, 0.03, 1.2, frameM, s * (WX - 0.02), -0.42, -1.85);   // sill, armrest rail
    box(0.03, 0.05, 0.12, metal, s * (WX - 0.03), -0.3, -1.35);                 // door handle
    box(0.06, 1.5, 0.15, frameM, s * (WX - 0.01), -0.3, -1.075);                // door post behind the crew door
    // nose side under the A-pillar, forward of the door
    wall(s * (WX - 0.03), [[-3.6, FL + 0.05], [-2.76, FL], [-2.76, -0.1], [-3.0, -0.12], [-3.6, -0.3]], oliveD);
  }
  // nose under the glare shield: front bulkhead, keel strip and chin bubbles (the ground below the pedals)
  box(2.2, 0.6, 0.03, oliveD, 0, -0.55, -3.55);
  const chinN = V3(0, -0.95, -0.3).normalize();
  for (const s of [-1, 1]) {
    const a = V3(s * 0.2, FL, -2.66), b = V3(s * 0.98, FL, -2.66), c2 = V3(s * 0.95, -0.82, -3.5), d = V3(s * 0.22, -0.82, -3.5);
    pane(s > 0 ? quadGeo(a, b, c2, d, 0.06, chinN, 6, 4, 1) : quadGeo(b, a, d, c2, 0.06, chinN, 6, 4, 1), glass);
    tube([V3(s * 0.98, FL, -2.66), V3(s * 1.0, -0.88, -3.2), V3(s * 0.95, -0.8, -3.52)], 0.022);
    box(0.12, 0.03, 0.88, oliveD, s * 1.04, -0.95, -3.08, g, -0.25);
  }
  box(0.4, 0.04, 0.9, oliveD, 0, -0.95, -3.1, g, -0.27);                        // keel between the chin bubbles
  tube([V3(-0.98, FL + 0.005, -2.66), V3(0.98, FL + 0.005, -2.66)], 0.02);
  tube([V3(-0.95, -0.81, -3.51), V3(0.95, -0.81, -3.51)], 0.02);
  }
  if (HF) box(2.2, 0.03, 1.04, floorM, 0, FL - 0.016, -2.14);                 // cockpit floor up to the cabin floor (hueyhifi.js, from z -1.62)
  else box(2.28, 0.03, 1.71, floorM, 0, FL - 0.015, -1.805);                   // cockpit floor (the cargo cabin is hueymodel.js)
  // fire extinguisher bottle on the floor at the aft end of the pedestal
  cyl(0.055, 0.055, 0.34, redM, 0, FL + 0.17, -1.28); cyl(0.02, 0.02, 0.06, metal, 0, FL + 0.37, -1.28);

  // ---------------------------------------------------------------- glare shield
  {
    const pos = [], idx = [], N = 12;
    // hi-fi: as wide as the fig. 2-4 glare shield (+-0.64 m), resting on the hood over the panel, forward to the windscreen
    const GW = HF ? 0.64 : 1.02, GY = HF ? -0.118 : -0.125, GZ = HF ? -2.72 : -2.712;
    for (let i = 0; i <= N; i++) { const x = -GW + 2 * GW * i / N; pos.push(x, GY, Math.min(wsB(x) + 0.01, GZ - 0.03), x, GY, GZ); if (i < N) idx.push(i * 2, i * 2 + 1, i * 2 + 2, i * 2 + 1, i * 2 + 3, i * 2 + 2); }
    const geo = new THREE.BufferGeometry(); geo.setAttribute('position', new THREE.Float32BufferAttribute(pos, 3)); geo.setIndex(idx); geo.computeVertexNormals();
    const gs = new THREE.Mesh(geo, glareM); glareM.side = THREE.DoubleSide; if (!HF) g.add(gs);   // hi-fi: the hood over the panel is the glare shield
    if (!HF) box(2.04, 0.018, 0.02, glareM, 0, -0.128, -2.715);                 // padded lip, flush with the panel top
  }
  // standby magnetic compass on the centre post
  // (hi-fi: fig. 2-4 item 27, on a bracket at the panel's right edge)
  const CMP = HF ? [0.63, -0.43, -2.6] : [0, -0.085, -2.82];
  box(0.075, 0.06, 0.06, black, CMP[0], CMP[1], CMP[2]); if (!HF) cyl(0.006, 0.006, 0.05, metal, 0, -0.035, -2.84);
  const compass = canvasTex(160, 64); { const o = plane(0.05, 0.02, lit(0xffffff), CMP[0], CMP[1], CMP[2] + 0.031); o.material.map = compass.tex; }

  // ---------------------------------------------------------------- instrument panel
  // panel group: x right, y up the face, z toward the crew; tilted back
  const P = new THREE.Group(); P.position.set(0, -0.397, -2.653); P.rotation.x = -0.25; g.add(P);
  // hi-fi: the panel outline, every instrument's place and size from TM 55-1520-210-10 fig. 2-4 "Instrument panel
  // (typical)" (1988, change 7; archive.org tm-55-1520-210-10-operators-manual-uh-1-h-v-february-1988 page n68), read at
  // 800 px/m on the page (the 3 in instruments come out ~95 mm across): copilot flight group left, engine and systems
  // column in the centre, the pilot's tachometer / torque / gas producer / EGT column and flight group on the right
  // the traced panel table: panel millimetres -> panel metres; item lookup by fig. 2-4 id
  const PT = UH1_PANEL, PI_ = id => PT.items.find(i => i.id === id), PM_ = it => [it.x / 1000, it.y / 1000];
  const PTO = PT.outline, med = (k, i) => { const v = []; for (let j = Math.max(0, i - 2); j <= Math.min(PTO.length - 1, i + 2); j++) v.push(PTO[j][k]); v.sort((p, q) => p - q); return v[v.length >> 1]; };
  // the face: the glare shield's traced top edge less its 60 mm depth (the figure's inner line), down to the traced
  // bottom edge, between the face's side edges (x -468 .. 452 mm)
  const faceCols = PTO.map((o, i) => ({ x: o.x / 1000, top: (med('shieldTop', i) - 60) / 1000, bot: med('bottom', i) / 1000, sh: med('shieldTop', i) / 1000 }));
  const fc = faceCols.filter(c => c.x >= -0.468 && c.x <= 0.452);
  const PANEL_OUT = [...fc.map(c => [c.x, c.top]), ...fc.slice().reverse().map(c => [c.x, Math.min(c.bot, c.top - 0.05)])];
  if (HF) {
    // (the face itself is built once the instrument table is known: buildFace() below cuts a hole per instrument)
    // the glare shield's lip over the panel top, curved like the figure's outline
const sc = faceCols.filter(c => c.x >= -0.5 && c.x <= 0.49);   // the glare shield: its traced top edge over the face's top
    const lip = new THREE.Shape([...sc.map(c => new THREE.Vector2(c.x, c.sh)), ...sc.slice().reverse().map(c => new THREE.Vector2(c.x, Math.max(c.top - 0.005, c.sh - 0.075)))]);
    P.add(new THREE.Mesh(new THREE.ExtrudeGeometry(lip, { depth: 0.36, bevelEnabled: true, bevelThickness: 0.01, bevelSize: 0.01, bevelSegments: 2 }).translate(0, 0, -0.33), glareM));   // the glare shield hood, back to the windscreen
  } else { box(2.22, 0.48, 0.04, panelM, 0, 0.03, -0.025, P); box(0.56, 0.2, 0.04, panelM, 0.035, -0.31, -0.025, P); }
  // gauge layout (panel coords, diameter)
  const GL = {
    asi: [0.40, 0.14, 0.115], adi: [0.555, 0.14, 0.13], alt: [0.71, 0.14, 0.115], rmi: [0.40, 0.005, 0.105], ts: [0.555, 0.005, 0.095], vsi: [0.71, 0.005, 0.105],
    cdi: [0.40, -0.125, 0.095], ralt: [0.555, -0.125, 0.09], clk: [0.71, -0.125, 0.075],
    egt: [-0.155, 0.15, 0.1], n1: [-0.03, 0.15, 0.1], tq: [0.1, 0.15, 0.11], tach: [0.235, 0.145, 0.12],
    xop: [-0.16, 0.025, 0.08], xot: [-0.07, 0.025, 0.08], eop: [0.02, 0.025, 0.08], eot: [0.11, 0.025, 0.08], fp: [0.2, 0.025, 0.08],
    dcv: [-0.16, -0.085, 0.08], load: [-0.07, -0.085, 0.08], sload: [0.02, -0.085, 0.08], acv: [0.11, -0.085, 0.08], fuel: [0.235, -0.09, 0.1],
    asi2: [-0.71, 0.14, 0.115], adi2: [-0.555, 0.14, 0.13], alt2: [-0.40, 0.14, 0.115], rmi2: [-0.71, 0.005, 0.105], ts2: [-0.555, 0.005, 0.095], vsi2: [-0.40, 0.005, 0.105],
    cdi2: [-0.71, -0.125, 0.095], clk2: [-0.40, -0.125, 0.075],
  };
  if (HF) {   // fig. 2-4 item numbers in the comments
    for (const it of PT.items) if (it.id && GL[it.id]) GL[it.id] = [it.x / 1000, it.y / 1000, Math.min(it.w, it.h) / 1000 - 0.012];   // the dial inside a 6 mm bezel: bezel outer = the traced ring
    for (const k of ['ts2', 'cdi2', 'clk2']) delete GL[k];
    // the panel face: the traced outline with a bezel hole per instrument (round; the turn and slip square), extruded
    const sh = new THREE.Shape(PANEL_OUT.map(([x, y]) => new THREE.Vector2(x, y)));
    for (const k in GL) { const [x, y, d] = GL[k], r = d / 2 + 0.004, hp = new THREE.Path(); if (k === 'ts') { hp.moveTo(x - r, y - r); hp.lineTo(x + r, y - r); hp.lineTo(x + r, y + r); hp.lineTo(x - r, y + r); hp.closePath(); } else hp.absarc(x, y, r, 0, Math.PI * 2, true); sh.holes.push(hp); }
    P.add(new THREE.Mesh(new THREE.ExtrudeGeometry(sh, { depth: 0.03, bevelEnabled: true, bevelThickness: 0.004, bevelSize: 0.004, bevelSegments: 1, curveSegments: 10 }).translate(0, 0, -0.034), panelM));
    P.add(new THREE.Mesh(new THREE.ShapeGeometry(new THREE.Shape(PANEL_OUT.map(([x, y]) => new THREE.Vector2(x, y)))).translate(0, 0, -0.03), M(0x0c0d0e)));   // the instrument cases' dark back   // fig. 2-4: the copilot has no turn and slip, course indicator or clock
  }
  // static panel art: flat black with the sub-panel outlines, square bezels and screws, placards
  const art = canvasTex(1920, 700), PXM = 1000, ax = x => (x + 0.96) * PXM, ay = y => (0.27 - y) * PXM;
  {
    const c = art.ctx; c.clearRect(0, 0, 1920, 700);
    if (HF) { /* the face is geometry (the extruded outline with bezel holes): the art only carries decals */ }
    else {
    c.fillStyle = '#1b1d1e'; c.fillRect(0, 0, 1920, 480); c.fillRect(ax(-0.245), 0, 560, 700);
    c.strokeStyle = '#33373a'; c.lineWidth = 3;
    for (const [x0, x1] of [[-0.95, -0.3], [-0.245, 0.315], [0.33, 0.95]]) { c.strokeRect(ax(x0), ay(0.262), (x1 - x0) * PXM, (x0 === -0.245 ? 0.68 : 0.47) * PXM); }
    }
    if (!HF) for (const k in GL) {
      const [x, y, d] = GL[k], s = d * 1.12 * PXM; c.fillStyle = '#111213'; c.fillRect(ax(x) - s / 2, ay(y) - s / 2, s, s);
      c.fillStyle = '#5a5e60'; for (const [dx, dy] of [[-1, -1], [1, -1], [-1, 1], [1, 1]]) { c.beginPath(); c.arc(ax(x) + dx * s * 0.41, ay(y) + dy * s * 0.41, 4, 0, TAU); c.fill(); }
    }
    const lab = (t, x, y, s = 13, col = '#e0ddd0') => txt(c, t, ax(x), ay(y), col, s);
    if (HF) {   // decals in their fig. 2-4 places: 28 operating limits, 19 cargo caution, 31 engine caution, 14 compass card
      const decal = (n, lines, s = 10) => { const it = PT.items.find(i => i.n === n && !i.id), x = it.x / 1000, y = it.y / 1000, w = it.w / 1000 * PXM, h = it.h / 1000 * PXM; c.fillStyle = '#d8d4c4'; c.fillRect(ax(x) - w / 2, ay(y) - h / 2, w, h); lines.forEach((t, i) => txt(c, t, ax(x), ay(y) - h / 2 + (i + 0.8) * h / (lines.length + 0.6), '#151515', s)); };
      decal(28, ['OPERATING LIMITS', 'ROTOR 294 - 324 RPM', 'ENGINE 6400 - 6600 RPM', 'TORQUE 50 PSI   VNE 124 KIAS', 'EGT 625°C CONT  760°C 10 SEC START'], 6.5);
      decal(19, ['CARGO', 'HOOK 4000 LB'], 8); decal(31, ['ENGINE CAUTION'], 8); decal(14, ['COMP', 'CORR', 'CARD', 'N 000', 'E 090'], 7); decal(34, ['T53-L-13B'], 7); decal(35, ['XMTR SEL'], 8);
    } else {
    lab('PILOT', 0.86, 0.24, 12, '#8a8d88'); lab('COPILOT', -0.86, 0.24, 12, '#8a8d88');
    lab('ROTOR RPM 294 - 324', 0.04, -0.15, 12); lab('ENGINE RPM 6400 - 6600', 0.04, -0.17, 12); lab('VNE 124 KIAS', 0.04, -0.2, 12);
    lab('TORQUE LIMIT 50 PSI', 0.04, -0.23, 12); lab('EGT 760°C MAX START', 0.04, -0.26, 12);
    c.fillStyle = '#2a2d2e'; c.fillRect(ax(0.15), ay(-0.285), 140, 34); lab('UH-1H', 0.22, -0.302, 16, '#d0d0c8');
    lab('FIRE', -0.02, 0.205, 10, '#9a9d98'); lab('EXT', 0.06, 0.205, 10, '#9a9d98');
    }
    art.tex.needsUpdate = true;
  }
  plane(1.92, 0.7, new THREE.MeshLambertMaterial({ map: art.tex, emissive: 0xffffff, emissiveMap: art.tex, emissiveIntensity: 0.55, alphaTest: 0.5 }), 0, -0.08, HF ? 0.001 : 0, P);
  // gauges: a canvas face on a disc, a bezel ring; faces with a static part are pre-rendered into bg
  const gauges = [];
  const ringM = M(0x2a2c2e);
  function gauge(key, size, face, dyn) {
    const [x, y, d] = GL[key], t = canvasTex(size, size), sq = HF && key === 'ts';
    const o = new THREE.Mesh(sq ? new THREE.PlaneGeometry(d * 0.98, d * 0.98) : new THREE.CircleGeometry(d / 2, 36), new THREE.MeshBasicMaterial({ map: t.tex, toneMapped: false, color: 0xe2e2e2 }));
    o.position.set(x, y, HF ? -0.012 : 0.004); P.add(o);   // hi-fi: recessed in its hole, behind the bezel
    if (HF) {   // a bezel: a short tube round the hole (square for the turn and slip), with a glass cover catching light
      if (sq) { for (const [w, h, dx, dy] of [[d + 0.014, 0.007, 0, d / 2 + 0.0035], [d + 0.014, 0.007, 0, -d / 2 - 0.0035], [0.007, d, d / 2 + 0.0035, 0], [0.007, d, -d / 2 - 0.0035, 0]]) box(w, h, 0.02, ringM, x + dx, y + dy, -0.004, P); }
      else { const bz = new THREE.Mesh(new THREE.LatheGeometry([new THREE.Vector2(d / 2 + 0.004, -0.016), new THREE.Vector2(d / 2 + 0.004, 0.002), new THREE.Vector2(d / 2 + 0.006, 0.005), new THREE.Vector2(d / 2 + 0.002, 0.007)], 36).rotateX(Math.PI / 2), ringM); bz.position.set(x, y, 0); P.add(bz); }
      const gl = new THREE.Mesh(sq ? new THREE.PlaneGeometry(d, d) : new THREE.CircleGeometry(d / 2 + 0.003, 36), new THREE.MeshBasicMaterial({ color: 0x9fb4c0, transparent: true, opacity: 0.07, depthWrite: false })); gl.position.set(x, y, 0.004); gl.renderOrder = 4; P.add(gl);
    } else { const ring = new THREE.Mesh(new THREE.RingGeometry(d / 2, d / 2 + 0.007, 36), ringM); ring.position.set(x, y, 0.006); P.add(ring); }
    let bg = null; if (face) { bg = document.createElement('canvas'); bg.width = bg.height = size; face(bg.getContext('2d'), size); }
    const G = { key, W: size, ...t, bg, dyn, i: gauges.length }; gauges.push(G); return G;
  }

  // ---------------------------------------------------------------- lamps
  // a caption lamp: two pre-drawn textures (off / on), swapped by setLamp
  function lamp(parent, w, h, x, y, z, text, on, off = '#2a2420', ink = '#111') {
    const mk = lit => { const W = Math.round(w * 2400), H = Math.round(h * 2400), t = canvasTex(W, H), c = t.ctx; c.fillStyle = lit ? on : off; c.fillRect(0, 0, W, H); c.strokeStyle = '#000'; c.lineWidth = 4; c.strokeRect(0, 0, W, H);
      const L = text.split('|'); L.forEach((s, i) => txt(c, s, W / 2, H / 2 + (i - (L.length - 1) / 2) * H * 0.4, lit ? ink : '#5c5650', H * (L.length > 1 ? 0.34 : 0.5))); t.tex.needsUpdate = true; return t.tex; };
    const tOff = mk(false), tOn = mk(true), o = plane(w, h, new THREE.MeshBasicMaterial({ map: tOff, toneMapped: false }), x, y, z, parent);
    o.userData = { tOn, tOff, on: false }; return o;
  }
  const setLamp = (o, v) => { v = !!v; if (o.userData.on !== v) { o.userData.on = v; o.material.map = v ? o.userData.tOn : o.userData.tOff; } };
  const LP = HF ? { fire: PM_(PI_('L7')), rpm: PM_(PI_('L5')), mc: PM_(PI_('L4')), rpm2: PM_(PI_('L3')), fireBtn: PM_(PI_('L6')), rwr: [0.535, 0.05] } : { fire: [-0.02, 0.232], rpm: [0.47, 0.232], mc: [0.645, 0.232], rpm2: [-0.555, 0.232], fireBtn: [0.06, 0.232], rwr: [0.865, 0.13] };
  const fireL = lamp(P, 0.05, 0.026, ...LP.fire, 0.005, 'FIRE', '#ff2a14', '#3a0e08');
  const rpmL = lamp(P, 0.05, 0.026, ...LP.rpm, 0.005, 'RPM', '#ff2a14', '#3a0e08');
  const mcL = lamp(P, 0.065, 0.026, ...LP.mc, 0.005, 'MASTER|CAUTION', '#ffaa18', '#2e2408');
  const rpmL2 = lamp(P, 0.05, 0.026, ...LP.rpm2, 0.005, HF ? 'INLET|FILTER' : 'RPM', HF ? '#ffaa18' : '#ff2a14', '#3a0e08');   // hi-fi: item 3, the engine inlet filter clogged light, driven like the RPM light
  // CM (ngc/cmpolish): right of the pilot's flight instruments, the AN/APR-39 radar warning scope (green strobes toward
  // each radar painting you, longer as its lock builds), three threat lamps, and the M130 dispenser's counters
  const rwrT = canvasTex(192, 192);
  { const c = rwrT.ctx; c.fillStyle = '#071209'; c.fillRect(0, 0, 192, 192); c.strokeStyle = '#1d4a24'; c.lineWidth = 2; for (const r of [30, 60, 88]) { c.beginPath(); c.arc(96, 96, r, 0, TAU); c.stroke(); } c.beginPath(); c.moveTo(96, 6); c.lineTo(96, 186); c.moveTo(6, 96); c.lineTo(186, 96); c.stroke(); c.fillStyle = '#2c6a34'; c.fillRect(92, 88, 8, 16); rwrT.tex.needsUpdate = true; }   // idle CRT: range rings, cross, own-ship mark
  // (hi-fi: on a small add-on panel outboard of the pilot's flight group, as the APR-39 indicator was retrofitted)
  const [rx, ry] = LP.rwr; if (HF) box(0.13, 0.42, 0.03, panelM, rx, ry - 0.11, -0.02, P);
  { const o = new THREE.Mesh(new THREE.CircleGeometry(0.05, 32), new THREE.MeshBasicMaterial({ map: rwrT.tex, toneMapped: false })); o.position.set(rx, ry, 0.004); P.add(o);
    const ring = new THREE.Mesh(new THREE.RingGeometry(0.05, 0.057, 32), ringM); ring.position.set(rx, ry, 0.006); P.add(ring); }
  // hi-fi: the AN/APR-39(V)1 as the -10 para 3-30 describes it: the scope (IP-1150, idle face drawn below), the control's
  // PWR / DSCRM switches and BRIL / AUDIO knobs; its warnings are a fire-control radar tracking and an activated SAM
  // (radar track + missile guidance coincident), so the lamps read RADAR and SAM; no laser warning existed in 1980 (that
  // lamp is kept dark and unlabelled for the game's LANCE events, which show on the scope)
  const lockL = lamp(P, 0.075, 0.024, rx, ry - 0.078, 0.005, HF ? 'RADAR' : 'LOCK', '#ffaa18', '#2e2408');
  const mslL = lamp(P, 0.075, 0.024, rx, ry - 0.106, 0.005, HF ? 'SAM' : 'MISSILE', '#ff2a14', '#3a0e08');
  const lasL = lamp(P, 0.075, 0.024, rx, ry - 0.134, 0.005, HF ? '' : 'LASER', '#40e0ff', '#08262c'); if (HF) lasL.visible = false;
  const aprHead = () => {   // the APR-39 control head under the lamps: PWR and DSCRM toggles, BRIL and AUDIO knobs, legends (built once toggle() exists)
    for (const [x, t] of /** @type {[number, string][]} */ ([[-0.03, 'PWR'], [0.03, 'DSCRM']])) { toggle('apr' + t, P, rx + x, ry - 0.15, '', { dummy: true, on: t === 'PWR' }); }
    for (const x of [-0.03, 0.03]) cyl(0.011, 0.012, 0.012, black, rx + x, ry - 0.215, 0.006, P, Math.PI / 2, 0, 16);
    const lt = canvasTex(240, 120); { const c = lt.ctx; c.fillStyle = '#1d1f20'; c.fillRect(0, 0, 240, 120); txt(c, 'PWR', 66, 14, '#d8d6cc', 15); txt(c, 'DSCRM', 174, 14, '#d8d6cc', 15); txt(c, 'BRIL', 66, 106, '#d8d6cc', 15); txt(c, 'AUDIO', 174, 106, '#d8d6cc', 15); txt(c, 'APR-39', 120, 60, '#9a9d98', 14); lt.tex.needsUpdate = true; }
    plane(0.11, 0.055, new THREE.MeshBasicMaterial({ map: lt.tex, toneMapped: false }), rx, ry - 0.183, 0.0035, P);
  };
  const cmT = canvasTex(240, 150); plane(0.088, 0.055, new THREE.MeshBasicMaterial({ map: cmT.tex, toneMapped: false }), rx, ry - (HF ? 0.26 : 0.19), 0.004, P);   // M130 dispenser control (fit option: 1980 Army fielding unverified)
  let cmKey = '';
  function drawCm(S) {   // M130 dispenser control panel: counters and the ARM lamp (flat paint, white stencils)
    const d = S.cm, pw = S.volts > 18, k = d ? `${pw}${d.flare}${d.chaff}${d.queue.length > 0}` : '-';
    if (k === cmKey) return; cmKey = k; const c = cmT.ctx;
    c.fillStyle = '#1e2122'; c.fillRect(0, 0, 240, 150); c.strokeStyle = '#4a4f52'; c.lineWidth = 4; c.strokeRect(2, 2, 236, 146);
    txt(c, 'M130  DISPENSER', 120, 22, '#d8d6cc', 19);
    const win = (x, label, n) => { c.fillStyle = '#060606'; c.fillRect(x - 46, 44, 92, 50); txt(c, pw && d ? String(n).padStart(2, '0') : '', x, 70, '#ffb02a', 38, 'center'); txt(c, label, x, 112, '#d8d6cc', 17); };
    win(62, 'FLARE', d ? d.flare : 0); win(178, 'CHAFF', d ? d.chaff : 0);
    c.fillStyle = pw ? (d && d.queue.length ? '#ffe070' : '#3b8a3a') : '#1a2a1a'; c.fillRect(100, 124, 40, 18); txt(c, 'ARM', 120, 134, '#111', 13);
    cmT.tex.needsUpdate = true;
  }
  drawCm({ volts: 0, cm: null });   // the unpowered face, until the game's countermeasures update it


  // ---------------------------------------------------------------- switches and hit boxes
  const hitM = new THREE.MeshBasicMaterial({ visible: false }), hits = [], hitsOf = {}, sw = {}, push = {}, pt = {};
  const hit = (id, w, h, d, x, y, z, p, label) => { const o = new THREE.Mesh(new THREE.BoxGeometry(w, h, d), hitM); o.position.set(x, y, z); o.userData.sw = id; o.userData.label = label; o.userData.size = [w, h, d]; p.add(o); hits.push(o); (hitsOf[id] = hitsOf[id] || []).push(o); return o; };
  const batM = M(0xd6d6ce);
  // toggle: a bat on a panel (local z = out of the face); on = tipped toward local +y (sign -1 flips it)
  const toggle = (id, p, x, y, label, { sign = 1, guard = false, dummy = false, on = false } = {}) => {
    const base = cyl(0.009, 0.009, 0.006, metal, x, y, 0.003, p, Math.PI / 2);
    const piv = new THREE.Group(); piv.position.set(x, y, 0.005); p.add(piv);
    cyl(0.0035, 0.005, 0.03, batM, 0, 0, 0.015, piv, Math.PI / 2); piv.userData.sign = sign;
    if (guard) for (const s of [-1, 1]) box(0.003, 0.024, 0.03, redM, x + s * 0.013, y, 0.015, p);   // red guard cheeks
    if (!dummy) { hit(id, 0.05, 0.055, 0.05, x, y, 0.02, p, label); sw[id] = piv; } else piv.rotation.x = -(on ? 0.5 : -0.5) * sign;
    return piv;
  };
  const button = (id, p, x, y, r, mat, label) => { const b = cyl(r, r, 0.012, mat, x, y, 0.006, p, Math.PI / 2, 0, 14); push[id] = { o: b, z: 0.006 }; hit(id, r * 3, r * 3, 0.04, x, y, 0.015, p, label); return b; };
  // panel top: FIRE light, FIRE EXT push button, RPM / MASTER CAUTION lights (the master caution lamp also resets)
  button('fire', P, ...LP.fireBtn, 0.011, redM, 'FIRE EXTINGUISHER  -  PUSH');
  if (HF) aprHead();
  hit('mc', 0.075, 0.036, 0.03, ...LP.mc, 0.01, P, 'MASTER CAUTION RESET');
  // hover marker: a thin yellow frame on whatever the crosshair / cursor is over
  const hovs = [0, 1].map(() => { const o = new THREE.LineSegments(new THREE.EdgesGeometry(new THREE.BoxGeometry(1, 1, 1)), new THREE.LineBasicMaterial({ color: 0xffd040, depthTest: false, transparent: true })); o.renderOrder = 9; o.visible = false; o.matrixAutoUpdate = false; g.add(o); return o; });   // one per hit box of the id (MASTER CAUTION has two)

  // ---------------------------------------------------------------- pedestal
  // two faces: A slopes from the panel bottom down/aft (caution, ENGINE, MISC panels), B is nearly flat (radios).
  // face group: x right, y forward along the face, z up out of it; canvas top = forward
  const face = (y0, z0, y1, z1, hw) => { const L = Math.hypot(y1 - y0, z1 - z0), s = Math.atan2(y0 - y1, z1 - z0), o = new THREE.Group(); o.position.set(0, (y0 + y1) / 2, (z0 + z1) / 2); o.rotation.x = -Math.PI / 2 + s; g.add(o); o.userData.L = L; return o; };
  const PA = face(-0.66, -2.59, -0.83, -2.02), PB = face(-0.83, -2.02, -0.87, -1.4), LA = PA.userData.L, LB = PB.userData.L;
  for (const s of [-1, 1]) wall(s * 0.17, [[-2.6, -0.65], [-2.02, -0.83], [-1.4, -0.87], [-1.4, FL], [-2.6, FL]], panelM);
  box(0.34, 0.18, 0.02, panelM, 0, -0.96, -1.4);
  const pedA = canvasTex(680, Math.round(LA * 2000)), pedB = canvasTex(680, Math.round(LB * 2000));
  plane(0.34, LA, canvasMat(pedA, 0.55), 0, 0, 0.001, PA); plane(0.34, LB, canvasMat(pedB, 0.55), 0, 0, 0.001, PB);
  // caution panel captions (own canvas, redrawn when the lit set changes)
  const cautT = canvasTex(480, 320); plane(0.235, 0.155, new THREE.MeshBasicMaterial({ map: cautT.tex, toneMapped: false }), -0.042, 0.175, 0.003, PA);
  // hi-fi: the ENGINE and MISC panels laid out as TM -10 fig. 2-6 (engine: LOW RPM AUDIO and the guarded FUEL switch on
  // top, INT AUX FUEL left / right, DE-ICE and GOV AUTO / EMER below; misc: CHIP DET, FORCE TRIM, HYD CONT)
  if (HF) {
    toggle('mc', PA, 0.125, 0.22, 'MASTER CAUTION RESET');
    toggle('lowrpm', PA, -0.11, 0.03, 'LOW RPM AUDIO'); toggle('engine', PA, 0.0, 0.03, 'MAIN FUEL', { guard: true });
    toggle('auxL', PA, -0.13, -0.05, '', { dummy: true, on: true }); toggle('auxR', PA, -0.075, -0.05, '', { dummy: true, on: true }); toggle('deice', PA, 0.0, -0.05, '', { dummy: true }); toggle('gov', PA, 0.11, -0.05, 'GOVERNOR  AUTO / EMER', { guard: true });
    toggle('trim', PA, -0.04, -0.18, 'FORCE TRIM'); toggle('hyd', PA, 0.05, -0.18, 'HYD CONTROL'); toggle('sas', PA, 0.13, -0.18, 'STABILITY ASSIST  (GAME AID)');
    cyl(0.016, 0.016, 0.012, black, -0.125, -0.18, 0.006, PA, Math.PI / 2, 0, 16);   // CHIP DET rotary selector
  } else {
  toggle('mc', PA, 0.125, 0.22, 'MASTER CAUTION RESET'); toggle('lowrpm', PA, 0.125, 0.125, 'LOW RPM AUDIO');
  toggle('gov', PA, -0.1, -0.01, 'GOVERNOR  AUTO / EMER', { guard: true }); toggle('deice', PA, 0, -0.01, '', { dummy: true }); toggle('engine', PA, 0.1, -0.01, 'MAIN FUEL', { guard: true });
  toggle('trim', PA, -0.1, -0.18, 'FORCE TRIM'); toggle('hyd', PA, 0, -0.18, 'HYD CONTROL'); toggle('sas', PA, 0.1, -0.18, 'STABILITY ASSIST  (GAME AID)');
  }
  for (const x of [-0.12, -0.06, 0, 0.06, 0.12]) for (const y of [0.27, 0.16, 0.06, -0.05, -0.15, -0.25]) if ((x * 100 + y * 10) % 3 > 1) cyl(0.008, 0.009, 0.012, black, x, y, 0.006, PB, Math.PI / 2, 0, 10);   // radio knobs
  button('radio', PB, 0.12, 0.13, 0.011, M(0x2a62c8), 'LOGISTICS  -  RADIO CALL (FUEL DROP / FIELD REPAIR)');
  // pedestal art
  const pedPx = (t, L) => ({ X: x => (x + 0.17) * 2000, Y: y => (L / 2 - y) * 2000 });
  function plate(c, X, Y, x0, y0, x1, y1, title) {
    c.fillStyle = '#222527'; c.fillRect(X(x0), Y(y0), (x1 - x0) * 2000, (y0 - y1) * 2000); c.strokeStyle = '#43484b'; c.lineWidth = 3; c.strokeRect(X(x0), Y(y0), (x1 - x0) * 2000, (y0 - y1) * 2000);
    c.fillStyle = '#5a5e60'; for (const [x, y] of [[x0 + 0.008, y0 - 0.008], [x1 - 0.008, y0 - 0.008], [x0 + 0.008, y1 + 0.008], [x1 - 0.008, y1 + 0.008]]) { c.beginPath(); c.arc(X(x), Y(y), 5, 0, TAU); c.fill(); }
    if (title) txt(c, title, X((x0 + x1) / 2), Y(y0) + 26, '#e8e4d4', 26);
  }
  function drawPedA() {
    const c = pedA.ctx, { X, Y } = pedPx(pedA, LA), l = (t, x, y, s = 16, col = '#e8e4d4') => txt(c, t, X(x), Y(y), col, s * 1.45);
    c.fillStyle = '#17191a'; c.fillRect(0, 0, 680, pedA.cv.height);
    if (HF) {   // fig. 2-6 lettering
      plate(c, X, Y, -0.168, LA / 2 - 0.002, 0.168, 0.088, ''); l('TEST', 0.125, 0.256, 14); l('RESET', 0.125, 0.186, 14);
      plate(c, X, Y, -0.168, 0.084, 0.168, -0.092, ''); for (const [i, ch] of [...'ENGINE'].entries()) l(ch, -0.158, 0.05 - i * 0.02, 11);
      l('LOW RPM', -0.11, 0.07, 12); l('AUDIO', -0.11, 0.058, 10); l('OFF', -0.11, 0.003, 10);
      l('MAIN  FUEL', 0.0, 0.07, 12); l('ON', 0.0, 0.058, 10); l('OFF', 0.0, 0.003, 10);
      l('INT AUX FUEL', -0.1, -0.012, 10); l('LEFT   RIGHT', -0.1, -0.024, 9); l('OFF    OFF', -0.1, -0.078, 9);
      l('DE-ICE', 0.0, -0.012, 11); l('ON', 0.0, -0.024, 9); l('OFF', 0.0, -0.078, 9);
      l('GOV', 0.11, -0.012, 12); l('AUTO', 0.11, -0.024, 9); l('EMER', 0.11, -0.078, 10, '#ff8a5a');
      plate(c, X, Y, -0.168, -0.096, 0.168, -LA / 2 + 0.002, '');
      l('CHIP DET', -0.125, -0.135, 11); l('XMSN', -0.125, -0.15, 9); l('BOTH   TAIL ROTOR', -0.125, -0.212, 8);
      l('FORCE TRIM', -0.04, -0.135, 11); l('ON', -0.04, -0.148, 10); l('OFF', -0.04, -0.215, 10);
      l('HYD CONT', 0.05, -0.135, 11); l('ON', 0.05, -0.148, 10); l('OFF', 0.05, -0.215, 10);
      c.fillStyle = '#1e4a9a'; c.fillRect(X(0.095), Y(-0.126), 0.07 * 2000, 0.018 * 2000); l('STAB AID', 0.13, -0.135, 10, '#fff'); l('(GAME)', 0.13, -0.232, 9, '#9ab');
      pedA.tex.needsUpdate = true; return;
    }
    plate(c, X, Y, -0.168, LA / 2 - 0.002, 0.168, 0.088, '');
    l('TEST', 0.125, 0.256, 14); l('RESET', 0.125, 0.186, 14); l('LOW RPM', 0.125, 0.163, 13); l('AUDIO', 0.125, 0.15, 13); l('OFF', 0.125, 0.094, 13);
    plate(c, X, Y, -0.168, 0.084, 0.168, -0.092, 'ENGINE');
    l('GOV', -0.1, 0.035, 16); l('AUTO', -0.1, 0.022, 13); l('EMER', -0.1, -0.045, 13, '#ff8a5a');
    l('DE-ICE', 0, 0.035, 16); l('ON', 0, 0.022, 13); l('OFF', 0, -0.045, 13);
    l('MAIN FUEL', 0.1, 0.035, 16); l('ON', 0.1, 0.022, 13); l('OFF', 0.1, -0.045, 13);
    plate(c, X, Y, -0.168, -0.096, 0.168, -LA / 2 + 0.002, 'MISC');
    l('FORCE TRIM', -0.1, -0.135, 13); l('ON', -0.1, -0.148, 12); l('OFF', -0.1, -0.215, 12);
    l('HYD CONT', 0, -0.135, 13); l('ON', 0, -0.148, 12); l('OFF', 0, -0.215, 12);
    c.fillStyle = '#1e4a9a'; c.fillRect(X(0.06), Y(-0.126), 0.08 * 2000, 0.018 * 2000); l('STAB ASSIST', 0.1, -0.135, 13, '#fff'); l('ON', 0.1, -0.148, 12); l('OFF', 0.1, -0.215, 12); l('(GAME AID)', 0.1, -0.235, 11, '#9ab');
    pedA.tex.needsUpdate = true;
  }
  const RADIOS = [['AN/ARC-51BX  UHF', 0.31, 0.21, '251.0'], ['AN/ARC-131  FM', 0.21, 0.1, '30.00'], ['AN/ARC-134  VHF', 0.1, 0.0, '121.50'], ['AN/ARN-82  VOR', 0.0, -0.1, '108.00'], ['AN/ARN-83  ADF', -0.1, -0.2, '0350'], ['AN/APX-72  IFF', -0.2, -0.31, '1200']];
  // hi-fi: the radio stack as two Dzus columns with the traced panel heights (fig. 2-5 sheet 2), scaled to this face;
  // 1980 radio fit (the -10's communication / navigation chapter): interphone, UHF, FM, VHF, VOR, ADF, IFF and its codes
  const STACK = [['C-1611 INTERPHONE', 'AN/ARC-51BX  UHF', 'AN/ARC-131  FM', 'AN/ARC-134  VHF', 'AN/ARN-82  VOR', 'AN/ARN-83  ADF', 'AN/APX-72  IFF', 'TSEC/KY-28', 'C-6533 ICS'],
    ['SIGNAL DIST', 'COMPASS CONTROL', 'AN/ARC-131  FM 2', 'FM HOMING', 'TRANSPONDER CODE', 'MARKER BEACON', 'CARGO / HOIST', 'ARMAMENT', 'SPARE']];
  function drawPedBhf(pw) {
    const c = pedB.ctx, Hc = pedB.cv.height, l = (t, x, y, s, col = '#e8e4d4') => txt(c, t, x, y, col, s);
    c.fillStyle = '#121314'; c.fillRect(0, 0, 680, Hc);
    UH1_PEDESTAL.columns.forEach((col, ci) => {
      const tot = col.panels.reduce((m, q) => Math.max(m, q.top + q.height), 0), sy = Hc / tot, x0 = ci ? 342 : 4, w = 334;
      col.panels.forEach((q, j) => {
        const y = q.top * sy, h = q.height * sy - 4, name = STACK[ci][j] || '';
        c.fillStyle = '#222527'; c.fillRect(x0, y + 2, w, h); c.strokeStyle = '#43484b'; c.lineWidth = 3; c.strokeRect(x0, y + 2, w, h);
        c.fillStyle = '#6a6e70'; for (const [dx, dy] of [[10, 10], [w - 10, 10], [10, h - 8], [w - 10, h - 8]]) { c.beginPath(); c.arc(x0 + dx, y + 2 + dy, 6, 0, TAU); c.fill(); }   // Dzus fasteners
        l(name, x0 + w / 2, y + 22, 19);
        if (h > 90) { c.fillStyle = '#050605'; c.fillRect(x0 + 70, y + 40, w - 140, Math.min(54, h - 80)); l(pw ? ['', '251.0', '30.00', '121.50', '108.00', '0350', '1200'][j] || '' : '', x0 + w / 2, y + 40 + Math.min(54, h - 80) / 2, 30, pw ? '#ffb040' : '#2a2018'); }
        for (const kx of [40, w - 40]) { c.strokeStyle = '#555'; c.lineWidth = 3; c.beginPath(); c.arc(x0 + kx, y + h / 2 + 12, Math.min(26, h / 4), 0, TAU); c.stroke(); }
      });
    });
    l('LOGISTICS', 2000 * (0.12 + 0.17), 2000 * (LB / 2 - 0.13) - 34, 17, '#9cf'); l('CALL', 2000 * (0.12 + 0.17), 2000 * (LB / 2 - 0.13) + 34, 17, '#9cf');
    pedB.tex.needsUpdate = true;
  }
  function drawPedB(pw) {
    if (HF) return drawPedBhf(pw);
    const c = pedB.ctx, { X, Y } = pedPx(pedB, LB), l = (t, x, y, s = 15, col = '#e8e4d4') => txt(c, t, X(x), Y(y), col, s * 1.45);
    c.fillStyle = '#17191a'; c.fillRect(0, 0, 680, pedB.cv.height);
    for (const [name, y0, y1, f] of RADIOS) {
      plate(c, X, Y, -0.168, y0 - 0.002, 0.168, y1 + 0.002, ''); l(name, -0.03, y0 - 0.016, 15);
      c.fillStyle = '#050605'; c.fillRect(X(-0.07), Y(y0 - 0.032), 0.12 * 2000, 0.036 * 2000);
      l(f, -0.01, (y0 + y1) / 2 - 0.004, 34, pw ? '#ffb040' : '#2a2018');
      for (const x of [-0.14, 0.09]) { c.strokeStyle = '#555'; c.lineWidth = 2; c.beginPath(); c.arc(X(x), Y((y0 + y1) / 2 - 0.01), 22, 0, TAU); c.stroke(); }
      l(name.includes('IFF') ? 'MODE 3/A' : name.includes('ADF') ? 'ADF  ANT  LOOP' : 'OFF  T/R  T/R+G', -0.01, y1 + 0.012, 11, '#9a9d98');
    }
    l('LOGISTICS', 0.12, 0.183 - 0.003, 12, '#9cf'); l('CALL', 0.12, 0.112, 12, '#9cf');
    pedB.tex.needsUpdate = true;
  }
  drawPedA(); drawPedB(false);

  // ---------------------------------------------------------------- overhead console
  // ngc/look-huey-2: the console as TM 55-1520-210-10 fig. 2-5 shows it: it hangs from the roof between the greenhouse
  // windows from the windscreen bow aft; the DC circuit breaker panel (fig. 2-8) fills its forward part, the switch
  // panels (sheet 3, traced by tools/hueyoverhead.mjs into uh1overhead.js: DOME LTS, EXT LTS, MISC, CABIN HEATING, NVG
  // POSITION LTS on the copilot's column; INST LTG, AC POWER, DC POWER on the pilot's) its aft part, all on the
  // downward face. Placards read from the pilot's seat with the head tilted back (the top of the lettering aft).
  const OH = UH1_OVERHEAD, OHW = 0.332, OHL = 0.4287, OHZ1 = -1.40, OHZ0 = OHZ1 - OHL, CBL = 0.46, CBZ0 = OHZ0 - CBL, OHY = 0.33;   // switch section z OHZ0..OHZ1, breakers forward of it
  {
    const pts = [[-0.215, RF], [0.215, RF], [OHW / 2 + 0.012, OHY], [-OHW / 2 - 0.012, OHY]], L = OHZ1 - CBZ0;
    const sh = new THREE.Shape(pts.map(([x, y]) => new THREE.Vector2(x, y))), geo = new THREE.ExtrudeGeometry(sh, { depth: L, bevelEnabled: false }); geo.translate(0, 0, CBZ0);
    g.add(new THREE.Mesh(geo, panelM));
    box(0.012, 0.012, L, M(0x2e3134), 0, OHY - 0.004, (OHZ1 + CBZ0) / 2);                          // the centre Dzus rail between the columns
    for (const s of [-1, 1]) box(0.012, 0.012, L, M(0x2e3134), s * (OHW / 2 + 0.006), OHY - 0.004, (OHZ1 + CBZ0) / 2);
    // cockpit (map) lights on their coiled cords beside the console's forward end (sheet 1), and the free air
    // temperature indicator hanging at the aft end of the console
    for (const s of [-1, 1]) { cyl(0.016, 0.014, 0.05, black, s * 0.36, RF - 0.03, -2.22, g, 0.6 * s, 0, 10); cyl(0.017, 0.017, 0.004, lit(0xfff4d8), s * 0.36, RF - 0.055, -2.228, g, 0.6 * s, 0, 10); }
    cyl(0.006, 0.006, 0.07, metal, 0, OHY - 0.03, OHZ1 - 0.02, g, 0, 0, 8); cyl(0.012, 0.012, 0.012, black, 0, OHY - 0.07, OHZ1 - 0.02, g, 0, 0, 10);
  }
  // the switch section's downward face: local x right, local y aft (lettering up), z down (toward the crew)
  const OB = new THREE.Group(); OB.position.set(0, OHY - 0.002, (OHZ0 + OHZ1) / 2); OB.quaternion.setFromRotationMatrix(_m4.makeBasis(V3(1, 0, 0), V3(0, 0, 1), V3(0, -1, 0))); g.add(OB);
  const ohB = canvasTex(1992, 2572), OPX = 6;   // 6 px per console mm (lettering 6-8 mm: readable from the seat, larger than the real 3-4 mm placards)
  const obX = x => x / 1000, obY = y => y / 1000 - OHL / 2;   // table mm -> face metres (y aft of the forward edge -> centred)
  plane(OHW, OHL, canvasMat(ohB, 0.85), 0, 0, 0.0005, OB);
  const knob = (x, y, r, h = 0.012, m = black) => cyl(r, r * 0.92, h, m, x, y, h / 2 + 0.001, OB, Math.PI / 2, 0, 18);
  for (const it of OH.items) {
    const x = obX(it.x), y = obY(it.y), r = it.w / 2000;
    if (it.kind === 'toggle') {
      const live = { bat: 'BATTERY', gen: 'MAIN GENERATOR', inv: 'INVERTER  MAIN / OFF' }[it.id];
      toggle(it.id, OB, x, y, live || '', live ? {} : { dummy: true, on: it.id === 'stgen' || it.id === 'noness' || it.id === 'posFlash' });
    } else if (it.kind === 'rheostat') { knob(x, y, 0.0105, 0.016); box(0.003, 0.009, 0.004, whiteM, x, y + 0.004, 0.017, OB); }
    else if (it.kind === 'rotary') { knob(x, y, Math.min(0.014, r * 0.55), 0.014, M(0x2a2c2e)); box(0.006, Math.min(0.03, r * 1.2), 0.005, M(0x3a3c3e), x, y, 0.017, OB); }
    else if (it.kind === 'guard') { box(it.w / 1000 + 0.004, it.h / 1000 + 0.004, 0.018, M(0x9b1c14), x, y, 0.008, OB); box(it.w / 1000 - 0.004, it.h / 1000 - 0.004, 0.02, M(0x1d1f20), x, y, 0.008, OB); toggle('gen', OB, x, y - 0.006, 'MAIN GENERATOR'); }
  }
  // the DC circuit breaker panel forward of the switch panels (fig. 2-8: ESSENTIAL BUS three rows across, the 28 VAC and
  // 115 VAC bus rows and the NON-ESSENTIAL BUS block behind them); breakers as one instanced draw
  const CBX = 0.332, cbT = canvasTex(1328, 1840);
  const CBF = new THREE.Group(); CBF.position.set(0, OHY - 0.002, CBZ0 + CBL / 2); CBF.quaternion.copy(OB.quaternion); g.add(CBF);
  plane(CBX, CBL, canvasMat(cbT, 0.8), 0, 0, 0.0005, CBF);
  const ESS = [   // fig. 2-8 ESSENTIAL BUS: 3 rows x 19; the legends from the -10's equipment paragraphs (the row order on the figure is below this scan's legibility: OPEN)
    ['APR 39', 'IFF', 'XPNDR', 'FM 1', 'FM 2', 'UHF', 'VHF', 'ADF', 'VOR', 'MKR BCN', 'ICS PILOT', 'ICS COPLT', 'ICS CREW', 'COMPASS', 'TURN SLIP', 'RADAR ALT', 'GYRO', 'FUEL QTY', 'CARGO REL'],
    ['NAV LTS', 'FUS LTS', 'ANTI COLL', 'DOME LT', 'CONSOLE PED LTS', 'INST LTS', 'CAUTION LTS', 'FIRE DET', 'RPM WARN', 'LDG LT', 'SEARCH LT', 'SRCH LT CONT', 'PITOT HTR', 'WIPER PILOT', 'WIPER COPLT', 'HEATER', 'BLEED AIR', 'DC VM', 'NVG LTS'],
    ['BAT RELAY', 'GEN FIELD', 'GEN CONT', 'STBY GEN', 'NON ESS BUS', 'MAIN INVTR PWR', 'SPARE INVTR PWR', 'INVTR CONT', 'IGN', 'START RELAY', 'GOV CONT', 'FUEL VALVE', 'L FUEL BOOST', 'R FUEL BOOST', 'HYD CONT', 'FORCE TRIM', 'CHIP DET', 'HOIST', 'ARMT'],
  ];
  const CBROWS = [];   // [x, y] on the breaker face (metres) for the instanced breakers
  {
    const c = cbT.ctx, W = 1328, H = 1840, mm = 4;   // 4 px per mm: the face is 332 x 460 mm
    c.fillStyle = '#1d1f20'; c.fillRect(0, 0, W, H);
    const plate = (x0, y0, x1, y1, title) => { c.fillStyle = '#2a2d30'; c.fillRect(x0 * mm, y0 * mm, (x1 - x0) * mm, (y1 - y0) * mm); c.strokeStyle = '#4a5054'; c.lineWidth = 3; c.strokeRect(x0 * mm, y0 * mm, (x1 - x0) * mm, (y1 - y0) * mm);
      c.fillStyle = '#6a6e70'; for (const [x, y] of [[x0 + 5, y0 + 5], [x1 - 5, y0 + 5], [x0 + 5, y1 - 5], [x1 - 5, y1 - 5]]) { c.beginPath(); c.arc(x * mm, y * mm, 6, 0, TAU); c.fill(); }
      if (title) txt(c, title, (x0 + x1) / 2 * mm, (y1 - 7) * mm, '#e8e4d4', 24); };
    // canvas y runs aft -> forward (lettering up = aft): the essential bus block is nearest the switches (aft), the AC
    // rows and the non-essential block forward of it
    const cbAt = (x, y, label) => { c.fillStyle = '#0e0f10'; c.beginPath(); c.arc(x * mm, y * mm, 5.5 * mm, 0, TAU); c.fill(); txt(c, label, x * mm, (y + 11) * mm, '#e6e2d2', 17); CBROWS.push([x / 1000 - CBX / 2, CBL / 2 - y / 1000]); };
    plate(4, 2, 328, 200, 'ESSENTIAL BUS');
    for (let r = 0; r < 3; r++) for (let i = 0; i < 19; i++) { const lab = ESS[r][i].split(' '); const x = 14 + i * 16.6, y = 24 + r * 58; cbAt(x, y, lab[0]); if (lab[1]) txt(c, lab.slice(1).join(' '), x * mm, (y + 18) * mm, '#e6e2d2', 17); }
    plate(4, 206, 120, 300, '28VAC BUS'); for (let i = 0; i < 6; i++) cbAt(16 + i * 18, 232, ['FUEL', 'TORQUE', 'XMSN', 'ENG', 'COURSE', 'DME'][i]);
    txt(c, 'PRESSURE', 44 * mm, 262 * mm, '#9a9d98', 12);
    plate(126, 206, 268, 300, '115VAC BUS'); for (let i = 0; i < 7; i++) cbAt(138 + i * 19, 232, ['PILOT', 'COPLT', 'GYRO', 'FUEL', '28V', 'FAIL', 'APR 39'][i]);
    for (let i = 0; i < 7; i++) txt(c, ['ATTD', 'ATTD', 'CMPS', 'QTY', 'TRANS', 'RELAY', ''][i], (138 + i * 19) * mm, 254 * mm, '#d8d4c4', 12);
    plate(274, 206, 328, 300, 'NON ESS'); for (let i = 0; i < 3; i++) cbAt(286 + i * 15, 232, ['BLKT', 'BLKT', 'TILT'][i]);
    plate(4, 306, 328, 458, ''); txt(c, 'DC CIRCUIT BREAKERS', 166 * mm, 440 * mm, '#9a9d98', 22); txt(c, 'UH-1H   28 VDC ESSENTIAL BUS', 166 * mm, 420 * mm, '#9a9d98', 18);
    cbT.tex.needsUpdate = true;
  }
  {
    const cb = new THREE.InstancedMesh(new THREE.CylinderGeometry(0.0045, 0.0052, 0.012, 10), black, CBROWS.length), m = new THREE.Matrix4(), q = new THREE.Quaternion().setFromAxisAngle(V3(1, 0, 0), Math.PI / 2);
    CBROWS.forEach(([x, y], k) => { m.compose(V3(x, y, 0.007), q, V3(1, 1, 1)); cb.setMatrixAt(k, m); });
    cb.count = CBROWS.length; CBF.add(cb);
  }
  function drawOverhead() {
    // the switch section placards from the traced table: panel plates with Dzus fasteners, titles and position names
    const c = ohB.ctx, W = 1992, H = 2572, X = x => (x + 166) * OPX, Y = y => (OH.panels[5].y1 - y) * OPX;   // canvas y runs aft -> forward (lettering up = aft)
    c.fillStyle = '#1d1f20'; c.fillRect(0, 0, W, H);
    const l = (t, x, y, s = 40, col = '#eeeadb') => txt(c, t, X(x), Y(y), col, s);
    for (const q of OH.panels) {
      c.fillStyle = '#33373b'; c.fillRect(X(q.x0), Y(q.y1), (q.x1 - q.x0) * OPX, (q.y1 - q.y0) * OPX); c.strokeStyle = '#4a5054'; c.lineWidth = 4; c.strokeRect(X(q.x0), Y(q.y1), (q.x1 - q.x0) * OPX, (q.y1 - q.y0) * OPX);
      c.fillStyle = '#6a6e70'; for (const [x, y] of [[q.x0 + 5, q.y0 + 5], [q.x1 - 5, q.y0 + 5], [q.x0 + 5, q.y1 - 5], [q.x1 - 5, q.y1 - 5]]) { c.beginPath(); c.arc(X(x), Y(y), 9, 0, TAU); c.fill(); }
      if (q.title) { c.save(); c.translate(X(q.x0 + 6), Y((q.y0 + q.y1) / 2)); c.rotate(-Math.PI / 2); txt(c, q.title, 0, 0, '#eeeadb', 34); c.restore(); }   // the panel name reads up the left edge, as the figure letters it
    }
    for (const it of OH.items) {
      const r = it.w / 2, L = it.labels;
      if (it.kind === 'toggle') {
        const n = L.length, title = L.slice(0, n - 2), fwd = L[n - 2], aft = L[n - 1];
        title.forEach((t, i) => l(t, it.x, it.y - r - 14 - (title.length - 1 - i) * 8, 40)); l(fwd, it.x, it.y - r - 5, 34); l(aft, it.x, it.y + r + 6, 34);
        if (it.id === 'wiperSel') l('BOTH', it.x + r + 12, it.y, 30);
      } else if (it.kind === 'rheostat' || it.kind === 'rotary') {
        l(L[0], it.x, it.y - r - 9, 42); if (L[2]) l(L[2], it.x, it.y + r + 7, 36);
        const pos = L[1].split(' '), n = pos.length, a0 = -135, a1 = 135;   // position names round the knob, OFF first (counter-clockwise end)
        pos.forEach((t, i) => { const a = (a0 + (a1 - a0) * (n > 1 ? i / (n - 1) : 0.5)) * D2R; l(t, it.x + Math.sin(a) * (r + 9), it.y - Math.cos(a) * (r + 8), n > 4 ? 26 : 32); });
        c.strokeStyle = '#8a8d88'; c.lineWidth = 2; c.beginPath(); c.arc(X(it.x), Y(it.y), (r + 2) * OPX, (a0 - 90) * D2R, (a1 - 90) * D2R); c.stroke();
      } else if (it.kind === 'guard') { l(L[0], it.x, it.y - it.h / 2 - 8, 40); l(L[1], it.x + it.w / 2 + 12, it.y - 16, 32); l(L[2], it.x + it.w / 2 + 12, it.y + 2, 32); l(L[3], it.x + it.w / 2 + 12, it.y + 20, 32); }
    }
    ohB.tex.needsUpdate = true;
  }
  drawOverhead();

  // ---------------------------------------------------------------- seats
  // ngc/look-huey-2: the armoured pilot / copilot seat of TM 55-1520-210-10 fig. 2-3 and para 2-10b: a bucket pan and a
  // shoulder-high back protected by ceramic / aluminium armour, the tall sliding armour plate on the outboard side
  // (item 2, its adjustment lock) and a low plate inboard, lap belt with the quick release (6) and the inertia-reel
  // shoulder harness (1, 3) through the slot at the top of the back, on the fore-aft (7) and vertical (8) adjusters.
  // Proportions from the figure (the TM gives no dimensions): pan 0.50 x 0.48 m, back 0.72 m above the pan leaning
  // 6 deg, the outboard plate 0.42 m deep standing to shoulder height; sage-green cushions, the armour in grey-green.
  const armourM = M(0x4f5740), armourD = M(0x3d4433), cushionM = M(0x4a5038), beltM = M(0x6a6a50), buckleM = M(0x8a8d86);
  const seatProfile = (pts, depth, mat) => { const sh = new THREE.Shape(pts.map(([a, b]) => new THREE.Vector2(a, b))); const o = new THREE.Mesh(new THREE.ExtrudeGeometry(sh, { depth, bevelEnabled: HF, bevelThickness: 0.006, bevelSize: 0.006, bevelSegments: 2 }), mat); return o; };
  const seats = [];
  for (const s of [-1, 1]) {
    const x = s * 0.55, seat = new THREE.Group(); seat.position.set(x, -0.66, -1.86); g.add(seat); seats.push(seat);   // origin: the pan's top centre
    // pan: armoured bucket with side walls, the cushion inside, a rounded front lip
    box(0.50, 0.05, 0.48, armourM, 0, -0.025, 0, seat);
    for (const sx of [-1, 1]) box(0.03, 0.09, 0.44, armourM, sx * 0.235, 0.02, 0.0, seat);
    box(0.44, 0.065, 0.42, cushionM, 0, 0.03, 0.0, seat); box(0.44, 0.03, 0.06, cushionM, 0, 0.03, -0.23, seat);
    // back: the bucket shell (narrower at the shoulders, rounded top) and its cushion, leaning 6 deg aft
    const back = new THREE.Group(); back.position.set(0, 0.0, 0.22); back.rotation.x = -0.105; seat.add(back);
    const shell = seatProfile([[-0.25, 0.0], [0.25, 0.0], [0.25, 0.42], [0.22, 0.56], [0.17, 0.68], [0.1, 0.72], [-0.1, 0.72], [-0.17, 0.68], [-0.22, 0.56], [-0.25, 0.42]], 0.05, armourM); shell.position.z = 0.0; back.add(shell);
    const pad = seatProfile([[-0.21, 0.04], [0.21, 0.04], [0.21, 0.4], [0.18, 0.52], [0.13, 0.62], [-0.13, 0.62], [-0.18, 0.52], [-0.21, 0.4]], 0.04, cushionM); pad.position.z = -0.04; back.add(pad);
    box(0.12, 0.05, 0.08, black, 0, 0.66, 0.06, back);                                               // inertia reel housing at the top of the back
    for (const sx of [-1, 1]) box(0.03, 0.26, 0.04, armourD, sx * 0.235, 0.14, 0.03, back);            // the back's side armour returns (hip armour)
    // outboard sliding armour plate, tall at the back and cut down toward the front; inboard a low plate
    const wing = seatProfile([[0.24, 0.0], [-0.2, 0.0], [-0.2, 0.74], [0.0, 0.74], [0.2, 0.52], [0.24, 0.42]], 0.028, armourM);   // in the z-y plane: shape x = -z
    wing.rotation.y = Math.PI / 2; wing.position.set(s > 0 ? 0.265 : -0.293, 0.0, 0.0); seat.add(wing);
    box(0.02, 0.03, 0.4, black, s * 0.278, 0.6, -0.02, seat);                                        // the plate's slide rail and lock (item 2)
    box(0.028, 0.28, 0.44, armourM, -s * 0.265, 0.14, 0.0, seat);                                     // inboard plate (low: the collective and the pedestal beside it)
    // belts: lap belt from the pan sides to the quick release, the shoulder straps from the reel slot
    const lapL = tube([V3(-0.22, 0.02, -0.02), V3(-0.12, 0.08, -0.08), V3(-0.03, 0.09, -0.1)], 0.012, beltM, seat), lapR = tube([V3(0.22, 0.02, -0.02), V3(0.12, 0.08, -0.08), V3(0.03, 0.09, -0.1)], 0.012, beltM, seat);
    box(0.07, 0.025, 0.05, buckleM, 0, 0.095, -0.1, seat);                                           // quick release
    if (s < 0) { for (const sx of [-0.06, 0.06]) tube([V3(sx, 0.62, 0.2), V3(sx * 1.2, 0.4, 0.14), V3(sx * 1.4, 0.15, 0.0), V3(sx * 0.6, 0.1, -0.1)], 0.012, beltM, seat); }   // empty copilot seat: the harness hangs loose on the cushion
    lapL.visible = lapR.visible = true;
    // frame: the pan on its vertical adjuster links, fore-aft rails on the floor
    for (const sx of [-0.19, 0.19]) { box(0.035, 0.3, 0.035, metal, sx, -0.2, -0.12, seat); box(0.035, 0.3, 0.035, metal, sx, -0.2, 0.14, seat); box(0.04, 0.03, 0.5, metal, sx, -0.375, 0.0, seat); }
    box(0.46, 0.03, 0.04, metal, 0, -0.36, 0.22, seat);
    box(0.05, 0.02, 0.1, black, s * 0.2, -0.3, -0.26, seat); box(0.012, 0.02, 0.14, metal, -s * 0.2, -0.3, -0.28, seat);   // vertical (right) and fore-aft (left) adjustment handles under the pan
    box(0.012, 0.06, 0.03, buckleM, s * 0.24, 0.08, -0.2, seat);                                       // shoulder harness lock - unlock control (item 1), front outboard
  }

  // ---------------------------------------------------------------- flight controls (both seats, linked)
  const cyclics = [], collectives = [], pedalSets = [];
  for (const s of [1, -1]) {
    // cyclic: pivot in the floor, long stick with a slight bend, grip with trigger / trim buttons
    const cp = new THREE.Group(); cp.position.set(s * 0.55, FL + 0.04, -2.08); g.add(cp);
    cyl(0.06, 0.075, 0.07, black, 0, 0.0, 0, cp);                               // boot
    if (HF) { const t = tube([V3(0, 0.03, 0), V3(0, 0.3, 0.0), V3(0, 0.44, 0.03), V3(0, 0.52, 0.09), V3(0, 0.6, 0.06), V3(0, 0.64, -0.01)], 0.016, black, cp); t.material = black; cyl(0.03, 0.03, 0.04, metal, 0, 0.1, 0, cp); }   // fig. 2-5: the cyclic's S-bend, cyclic friction collar
    else cyl(0.014, 0.017, 0.62, metal, 0, 0.31, 0, cp);
    const grip = new THREE.Group(); grip.position.set(0, 0.68, -0.02); cp.add(grip);
    // ngc/look-huey-2: the Army cyclic grip, TM 55-1520-210-10 para 2-29 (the pilot's grip carries the cargo release
    // switch, the radio / ICS trigger, the armament fire control switch, the hoist switch and the force trim switch);
    // proportions from public photographs of the Bell 204/205 grip: a pistol handle 125 mm tall leaning 7 deg aft,
    // finger grooves down the front, a flat head 60 x 58 mm with the four-way hoist / searchlight hat in its middle,
    // the fire button under the thumb, cargo release aft left, force trim release forward right; the two-detent
    // trigger (first ICS, second radio) hangs under the head on the front face
    {
      const gripM = M(0x16181a), gripD = M(0x0d0e10);
      const hd = new THREE.Group(); hd.rotation.x = 0.12; grip.add(hd);                                   // the whole grip leans aft with the stick top
      box(0.036, 0.062, 0.046, gripM, 0, -0.03, 0.004, hd);                                             // handle, lower half
      for (let i = 0; i < 4; i++) box(0.037, 0.0125, 0.049 - (i % 2) * 0.004, i % 2 ? gripD : gripM, 0, 0.004 + i * 0.013, 0.003, hd);   // finger grooves
      box(0.038, 0.02, 0.05, gripM, 0, 0.062, 0.003, hd);                                               // neck
      box(0.062, 0.03, 0.06, gripM, 0, 0.087, 0.0, hd);                                                 // head
      cyl(0.0105, 0.0115, 0.004, metal, 0, 0.103, -0.004, hd, 0, 0, 16);                                // hat switch bezel
      cyl(0.0045, 0.006, 0.012, batM, 0, 0.109, -0.004, hd, 0, 0, 10);                                  // four-way hoist / searchlight hat
      { const dome = new THREE.Mesh(new THREE.SphereGeometry(0.0065, 10, 6), batM); dome.position.set(0, 0.115, -0.004); hd.add(dome); }
      cyl(0.0055, 0.0055, 0.006, M(0x4a4c4e), 0.019, 0.104, 0.012, hd, 0, 0, 12);                       // armament fire control switch (thumb)
      cyl(0.005, 0.005, 0.007, redM, -0.019, 0.104, 0.014, hd, 0, 0, 12);                               // cargo release switch
      cyl(0.0045, 0.0045, 0.007, M(0x9a9a92), 0.021, 0.098, -0.022, hd, Math.PI / 2, 0, 12);            // force trim release (forward face, right)
      cyl(0.0045, 0.0045, 0.006, M(0x3c3e40), -0.021, 0.098, -0.022, hd, Math.PI / 2, 0, 12);           // ICS / spare (forward face, left)
      const trig = new THREE.Group(); trig.position.set(0, 0.07, -0.026); hd.add(trig);
      box(0.013, 0.034, 0.005, M(0x55585a), 0, -0.016, 0.0, trig, -0.15);                                // radio / ICS trigger (two detents), hinged at the top
      box(0.046, 0.006, 0.052, gripD, 0, -0.064, 0.004, hd);                                            // base ring onto the stick
    }
    cyclics.push({ cp, grip });
    // collective: pivot aft beside the seat, lever forward and up; throttle twist grip and the switch box at its end
    const cx = s > 0 ? 0.255 : -0.88, cl = new THREE.Group(); cl.position.set(cx, -0.72, -1.55); g.add(cl);
    box(0.05, 0.08, 0.1, black, 0, -0.02, 0.02, cl);                            // pivot housing
    cyl(0.017, 0.017, 0.4, metal, 0, 0, -0.2, cl, Math.PI / 2);
    box(0.035, 0.012, 0.25, black, 0, -0.025, -0.15, cl);                       // friction rail
    // ngc/look-huey-2: the collective head, TM 55-1520-210-10 para 2-30: a grip-type throttle (twist grip) with the
    // friction adjuster and the engine idle stop release on the lever, and the switch box at the end of the lever
    // carrying the starter switch (a trigger underneath), the governor rpm INCR / DECR switch, the landing light and
    // searchlight switches and the four-way searchlight control; the copilot's lever has only the throttle, the
    // governor rpm switch and the starter
    cyl(0.021, 0.019, 0.03, black, 0, 0, -0.395, cl, Math.PI / 2, 0, 16);                                        // throttle friction collar
    cyl(0.004, 0.004, 0.012, M(0x9a9a92), 0.02, 0.0, -0.375, cl, 0, Math.PI / 2, 10);                             // engine idle stop release button, on the lever's side
    const tw = new THREE.Group(); tw.position.set(0, 0, -0.455); cl.add(tw);
    cyl(0.023, 0.023, 0.1, M(0x25272a), 0, 0, 0, tw, Math.PI / 2, 0, 16);                                        // twist grip (rubber)
    for (let i = -4; i <= 4; i++) cyl(0.0238, 0.0238, 0.004, M(0x1a1b1d), 0, 0, i * 0.011, tw, Math.PI / 2, 0, 16);   // grip ribs
    box(0.004, 0.006, 0.1, whiteM, 0, 0.023, 0, tw);                                                             // index mark on the grip
    const sb = new THREE.Group(); sb.position.set(0, 0.0, -0.545); cl.add(sb);
    const boxM = M(0x45494c);
    box(0.066, 0.05, 0.085, boxM, 0, 0.004, 0, sb);                                                              // switch box
    const trig = box(0.016, 0.022, 0.02, M(0x9a9a92), 0, -0.03, 0.012, sb);                                       // starter trigger underneath
    cyl(0.008, 0.008, 0.004, metal, -0.018, 0.03, -0.02, sb, 0, 0, 12); const gov = new THREE.Group(); gov.position.set(-0.018, 0.031, -0.02); sb.add(gov); cyl(0.0025, 0.0035, 0.018, batM, 0, 0.009, 0, gov);   // GOV RPM INCR / DECR (momentary, fore-aft)
    const ll = new THREE.Group(); ll.position.set(0.018, 0.031, -0.02); sb.add(ll);
    if (s > 0) {
      cyl(0.008, 0.008, 0.004, metal, 0.018, 0.03, -0.02, sb, 0, 0, 12); cyl(0.0025, 0.0035, 0.018, batM, 0, 0.009, 0, ll);   // LDG LT ON / OFF
      cyl(0.008, 0.008, 0.004, metal, 0.018, 0.03, 0.012, sb, 0, 0, 12); const sl = new THREE.Group(); sl.position.set(0.018, 0.031, 0.012); sl.rotation.x = 0.5; sb.add(sl); cyl(0.0025, 0.0035, 0.018, batM, 0, 0.009, 0, sl);   // SEARCH LT ON / OFF / STOW (at STOW)
      cyl(0.0095, 0.0105, 0.004, metal, -0.018, 0.03, 0.014, sb, 0, 0, 14); cyl(0.004, 0.0055, 0.011, batM, -0.018, 0.035, 0.014, sb, 0, 0, 10);   // four-way searchlight control (EXT / RET / L / R)
      { const dome = new THREE.Mesh(new THREE.SphereGeometry(0.0058, 10, 6), batM); dome.position.set(-0.018, 0.041, 0.014); sb.add(dome); }
      // placard on the box top (legends as the -10 names them)
      const pc = canvasTex(396, 510); { const c = pc.ctx; c.fillStyle = '#45494c'; c.fillRect(0, 0, 396, 510); const l = (t, x, y, sz = 26) => txt(c, t, x * 1.5, y * 1.5, '#eeeadb', sz);   // 6 px per mm
        l('GOV RPM', 66, 20, 26); l('INCR', 66, 44, 24); l('DECR', 66, 190, 24); l('LDG LT', 198, 20, 26); l('ON', 198, 44, 24); l('OFF', 198, 190, 24);
        l('SEARCH LT', 198, 214, 24); l('ON', 198, 236, 22); l('OFF', 198, 282, 22); l('STOW', 198, 318, 22); l('EXT', 66, 212, 22); l('L', 24, 272, 22); l('R', 108, 272, 22); l('RET', 66, 322, 22); pc.tex.needsUpdate = true; }
      const pl = plane(0.066, 0.085, canvasMat(pc, 0.5), 0, 0.0295, 0, sb); pl.rotation.x = -Math.PI / 2;
      hit('starter', 0.05, 0.035, 0.05, 0, -0.035, 0.0, sb, 'STARTER TRIGGER  -  ENGAGE TO 40% N1'); hit('light', 0.04, 0.035, 0.035, 0.018, 0.04, -0.02, sb, 'LANDING LIGHT');
    } else box(0.03, 0.03, 0.04, boxM, 0.012, 0.0, 0.0, sb);
    collectives.push({ cl, tw, trig, ll });
    // pedals hanging in front of the seat
    pedalSets.push([-0.13, 0.13].map(dx => { const p = new THREE.Group(); p.position.set(s * 0.55 + dx, -0.9, -2.8); g.add(p); box(0.1, 0.2, 0.025, metal, 0, 0, 0, p, -0.45); box(0.02, 0.02, 0.2, oliveD, 0, 0.09, 0.08, p); box(0.08, 0.02, 0.01, black, 0, 0.0, 0.015, p, -0.45); return p; }));
  }
  // the pilot: legs to the pedals, right hand on the cyclic grip, left hand on the collective twist grip
  const legs = [];
  for (const dx of [-0.13, 0.13]) {
    const hip = V3(0.55 + dx * 0.9, -0.52, -1.82), knee = V3(0.55 + dx * 1.4, -0.47, -2.36);
    limb(hip, knee, 0.066, suit);
    const shin = limb(knee, V3(0.55 + dx, -0.88, -2.74), 0.05, suit), boot = box(0.1, 0.09, 0.27, bootM, 0.55 + dx, -0.88, -2.82); boot.rotation.x = -0.45;
    legs.push({ knee, shin, boot, dx });
  }
  box(0.36, 0.38, 0.2, vest, 0.55, -0.31, -1.76);                              // torso (survival vest) below the eye
  for (const x of [0.48, 0.62]) box(0.05, 0.005, 0.22, M(0x6a6a50), x, -0.12, -1.86, g, -0.5);   // harness straps
  // forearms only (upper arms would sit right next to the eye): elbows low beside the body, re-aimed at the grips per frame
  const foreR = limb(V3(0.8, -0.44, -1.84), V3(0.55, -0.35, -2.1), 0.04, suit), foreL = limb(V3(0.32, -0.5, -1.76), V3(0.255, -0.68, -1.98), 0.04, suit);
  const handR = new THREE.Group(); cyclics[0].grip.add(handR);
  const handL = new THREE.Group(); collectives[0].cl.add(handL); handL.position.set(0, 0.0, -0.455);
  if (HF && FIG) {   // Nomex flight gloves (sage leather palms): the look-people hand closed round each grip
    const gm = figMaterial({ camo: 'og107', seed: 2, skin: 0x6e6448 });
    const r = new THREE.Mesh(gloveGeo({ side: 'R', gripR: 0.022, trigger: true }), gm); r.position.set(0, -0.005, 0.0); handR.add(r);
    const l = new THREE.Mesh(gloveGeo({ side: 'L', gripR: 0.024 }), gm); l.rotation.x = -Math.PI / 2; handL.add(l);
  } else { box(0.065, 0.085, 0.07, glove, 0.0, -0.005, 0.012, handR); box(0.02, 0.03, 0.04, glove, -0.03, 0.03, -0.01, handR); box(0.075, 0.06, 0.09, glove, 0, 0.012, 0, handL); }   // fist + thumb

  // ---------------------------------------------------------------- instruments
  const asiMap = v => v <= 20 ? v : 20 + (Math.min(v, 160) - 20) * 300 / 130;
  const vsiMap = v => { const a = Math.min(4, Math.abs(v) / 1000), f = a <= 1 ? a * 70 : a <= 2 ? 70 + (a - 1) * 45 : 115 + (a - 2) / 2 * 45; return -90 + Math.sign(v) * f; };
  const tachMap = e => e <= 5000 ? -150 + e / 5000 * 180 : 30 + (Math.min(e, 7200) - 5000) / 2000 * 120;
  const raltMap = f => f <= 200 ? f / 200 * 180 : 180 + (Math.min(f, 1500) - 200) / 1300 * 120;
  const F = {
    asi: (c, W) => { const R = W / 2; dialFace(c, W, { map: asiMap, v0: 20, v1: 150, major: 10, minor: 5, labels: [20, 40, 60, 80, 100, 120, 140].map(v => [v, String(v)]), reds: [124], title: 'AIRSPEED', ty: 1.32, unit: 'KNOTS', uy: 0.66 }); },
    alt: (c, W) => { dialFace(c, W, { map: lin(0, 0, 1000, 360), v0: 0, v1: 980, major: 100, minor: 20, labels: [...Array(10)].map((_, i) => [i * 100, String(i)]), ls: 0.24, lr: 0.6, title: 'ALT', ty: 1.38, unit: '100 FEET', uy: 0.76 });
      const R = W / 2; c.fillStyle = '#000'; c.fillRect(R * 1.2, R * 0.86, R * 0.58, R * 0.28); c.strokeStyle = '#555'; c.strokeRect(R * 1.2, R * 0.86, R * 0.58, R * 0.28); txt(c, '29.92', R * 1.49, R * 1.0, '#ecebe2', R * 0.16); },
    vsi: (c, W) => { const R = W / 2; faceBg(c, W);
      for (const v of [-4000, -3000, -2000, -1500, -1000, -500, 0, 500, 1000, 1500, 2000, 3000, 4000]) radial(c, R, vsiMap(v), '#ecebe2', R * 0.74, R * 0.92, R * 0.045);
      for (let v = -1000; v <= 1000; v += 100) if (v % 500) radial(c, R, vsiMap(v), '#ecebe2', R * 0.82, R * 0.92, R * 0.025);
      for (const v of [0, 1000, 2000, 4000, -1000, -2000, -4000]) { const [x, y] = P2(R, R * 0.56, vsiMap(v)); txt(c, String(Math.abs(v / 1000)), x, y, '#ecebe2', R * 0.2); }
      txt(c, 'UP', R * 0.66, R * 0.68, '#cfcdc0', R * 0.12); txt(c, 'DOWN', R * 0.66, R * 1.32, '#cfcdc0', R * 0.12); txt(c, 'VERT SPEED', R * 1.1, R * 0.7, '#cfcdc0', R * 0.1); txt(c, '1000 FT/MIN', R * 1.1, R * 1.3, '#cfcdc0', R * 0.09); },
    ts: (c, W) => { const R = W / 2; faceBg(c, W);
      for (const a of [-18, 18]) { c.strokeStyle = '#ecebe2'; c.lineWidth = R * 0.05; const [x, y] = P2(R, R * 0.8, a); c.strokeRect(x - R * 0.07, y - R * 0.1, R * 0.14, R * 0.2); }
      radial(c, R, 0, '#ecebe2', R * 0.72, R * 0.92, R * 0.05); txt(c, 'L', R * 0.42, R * 0.6, '#ecebe2', R * 0.2); txt(c, 'R', R * 1.58, R * 0.6, '#ecebe2', R * 0.2);
      band(c, R, 152, 208, '#c8c4b0', R * 0.62, R * 0.2); txt(c, '2 MIN TURN', R, R * 1.0, '#cfcdc0', R * 0.11); },
    tq: (c, W) => dialFace(c, W, { map: lin(0, -150, 60, 150), v0: 0, v1: 60, major: 10, minor: 2, labels: [0, 10, 20, 30, 40, 50, 60].map(v => [v, String(v)]), bands: [[0, 50, '#2db040']], reds: [50], title: 'TORQUE', unit: 'PSI' }),
    n1: (c, W) => { const R = W / 2; dialFace(c, W, { map: lin(0, -150, 100, 150), v0: 0, v1: 100, major: 10, minor: 2, labels: [0, 20, 40, 60, 80, 100].map(v => [v, String(v)]), reds: [101.5], title: 'GAS PROD', ts: 0.12, ty: 0.64, unit: '% RPM', uy: 0.78 });
      c.fillStyle = '#000'; c.beginPath(); c.arc(R, R * 1.3, R * 0.17, 0, TAU); c.fill();   // units sub-dial
      for (let i = 0; i < 10; i++) { const a = i * 36 * D2R; c.strokeStyle = '#ccc'; c.lineWidth = 2; c.beginPath(); c.moveTo(R + Math.sin(a) * R * 0.12, R * 1.3 - Math.cos(a) * R * 0.12); c.lineTo(R + Math.sin(a) * R * 0.16, R * 1.3 - Math.cos(a) * R * 0.16); c.stroke(); } },
    egt: (c, W) => dialFace(c, W, { map: lin(0, -135, 1000, 135), v0: 0, v1: 1000, major: 100, minor: 50, labels: [0, 200, 400, 600, 800, 1000].map(v => [v, String(v / 100)]), bands: [[400, 610, '#2db040'], [610, 760, '#e8c020']], reds: [760], title: 'EXH TEMP', unit: '°C x100' }),
    tach: (c, W) => { const R = W / 2; faceBg(c, W);
      band(c, R, tachMap(6400), tachMap(6600), '#2db040', R * 0.88, R * 0.08); radial(c, R, tachMap(6700), '#e8281a', R * 0.8, R * 0.96, R * 0.05);
      for (let e = 0; e <= 7000; e += 500) radial(c, R, tachMap(e), '#ecebe2', R * (e % 1000 ? 0.86 : 0.78), R * 0.93, e % 1000 ? R * 0.025 : R * 0.04);
      for (let e = 0; e <= 7000; e += 1000) { const [x, y] = P2(R, R * 0.66, tachMap(e)); txt(c, String(e / 100), x, y, '#ecebe2', R * 0.14); }
      const rm = r => tachMap(r * 6600 / 324);   // rotor scale on the inner ring, aligned so 324 rpm sits on 6600 (married needles)
      band(c, R, rm(294), rm(324), '#2db040', R * 0.46, R * 0.07); for (const r of [294, 339]) radial(c, R, rm(r), '#e8281a', R * 0.4, R * 0.53, R * 0.045);
      for (let r = 0; r <= 350; r += 50) radial(c, R, rm(r), '#ecebe2', R * 0.42, R * 0.5, R * 0.025);
      for (const r of [0, 100, 200, 300]) { const [x, y] = P2(R, R * 0.3, rm(r)); txt(c, String(r / 10), x, y, '#cfcdc0', R * 0.1); }
      txt(c, 'ENGINE', R * 0.7, R * 1.4, '#cfcdc0', R * 0.09); txt(c, 'ROTOR', R * 1.3, R * 1.4, '#cfcdc0', R * 0.09); txt(c, 'RPM', R, R * 1.55, '#cfcdc0', R * 0.1); },
    small: o => (c, W) => dialFace(c, W, { ls: 0.24, lr: 0.6, ts: 0.15, ty: 0.6, uy: 1.36, ...o }),   // title in the upper half, end labels only
    fuel: (c, W) => dialFace(c, W, { map: lin(0, -135, 1600, 135), v0: 0, v1: 1600, major: 200, minor: 100, labels: [0, 400, 800, 1200, 1600].map(v => [v, String(v / 100)]), ls: 0.22, title: 'FUEL', ts: 0.14, ty: 1.4, unit: 'LBS x100' }),
    ralt: (c, W) => { const R = W / 2; dialFace(c, W, { map: raltMap, v0: 0, v1: 200, major: 50, minor: 10, labels: [[0, '0'], [50, '50'], [100, '100'], [150, '150'], [200, '200']], ls: 0.15, title: 'RADAR ALT', ts: 0.11, ty: 0.68 });
      for (const f of [500, 1000, 1500]) { radial(c, R, raltMap(f), '#ecebe2', R * 0.74, R * 0.92, R * 0.045); const [x, y] = P2(R, R * 0.56, raltMap(f)); txt(c, String(f / 100), x, y, '#ecebe2', R * 0.15); } },
    clk: (c, W) => dialFace(c, W, { map: lin(0, 0, 60, 360), v0: 0, v1: 59, major: 5, minor: 1, labels: [12, 3, 6, 9].map(h => [h * 5 % 60, String(h)]), ls: 0.26, lr: 0.58 }),
    cdi: (c, W) => { const R = W / 2; faceBg(c, W); for (let a = 0; a < 360; a += 10) radial(c, R, a, '#ecebe2', R * (a % 30 ? 0.84 : 0.76), R * 0.94, R * 0.03);
      for (let a = 0; a < 360; a += 30) { const [x, y] = P2(R, R * 0.62, a); txt(c, a === 0 ? 'N' : a === 90 ? 'E' : a === 180 ? 'S' : a === 270 ? 'W' : String(a / 10), x, y, '#ecebe2', R * 0.15); }
      for (let i = -2; i <= 2; i++) if (i) { c.fillStyle = '#ecebe2'; c.beginPath(); c.arc(R + i * R * 0.17, R, R * 0.035, 0, TAU); c.fill(); }
      c.fillStyle = '#ecebe2'; c.beginPath(); c.moveTo(R, R * 0.08); c.lineTo(R - R * 0.06, R * 0.2); c.lineTo(R + R * 0.06, R * 0.2); c.fill(); },
  };
  const SM = (title, v0, v1, major, minor, labels, bands = [], reds = [], unit = '') => F.small({ title, map: lin(v0, -135, v1, 135), v0, v1, major, minor, labels: [labels[0], labels[labels.length - 1]].map(v => [v, String(v)]), bands, reds, unit });
  const GRN = '#2db040', YEL = '#e8c020';
  // the live parts. V = damped needle values (updated every frame), S = the panel snapshot
  const V = { ias: 0, alt: 0, vsi: 0, turn: 0, slip: 0, nr: 0, n2: 0, n1: 0, tq: 0, egt: 20, eop: 0, eot: 20, xop: 0, xot: 20, fuel: 0, fp: 0, dcv: 0, load: 0, acv: 0, agl: 0, p: 0, r: 0 };
  const flaky = (S, i) => S.avionics < 0.4 && ((performance.now() / 700 + i * 1.7) % 3) < 1.2;   // failing avionics drop gauges in and out
  const simple = (key, size, faceFn, val, a, opt = {}) => gauge(key, size, faceFn, (c, W, S, G) => {
    const R = W / 2; if (flaky(S, G.i)) { offFlag(c, W); return; }
    needle(c, R, a(val()), R * (opt.len || 0.86), '#f2f2ea', R * (opt.w || 0.09)); hub(c, R, 0.1); if (opt.ac && !S.ac) offFlag(c, W, 'OFF', 0.32, 0.7);
  });
  function adiDraw(c, W, S, G) {
    const R = W / 2; c.clearRect(0, 0, W, W); const ppd = R * 0.024;
    c.save(); c.beginPath(); c.arc(R, R, R * 0.97, 0, TAU); c.clip(); c.translate(R, R); c.rotate(-V.r);
    const off = clamp(V.p / D2R, -60, 60) * ppd;
    c.fillStyle = '#4a86c4'; c.fillRect(-W, -2 * W + off, 2 * W, 2 * W); c.fillStyle = '#5a3a1e'; c.fillRect(-W, off, 2 * W, 2 * W);
    c.strokeStyle = '#fff'; c.lineWidth = R * 0.03; c.beginPath(); c.moveTo(-W, off); c.lineTo(W, off); c.stroke();
    c.lineWidth = R * 0.018;
    for (let p = -30; p <= 30; p += 5) if (p) { const y = off - p * ppd, w = p % 10 ? R * 0.12 : R * 0.26; c.strokeStyle = p > 0 ? '#fff' : '#f0f0f0'; c.beginPath(); c.moveTo(-w, y); c.lineTo(w, y); c.stroke(); if (!(p % 10)) { txt(c, String(Math.abs(p)), -w - R * 0.12, y, '#fff', R * 0.11); txt(c, String(Math.abs(p)), w + R * 0.12, y, '#fff', R * 0.11); } }
    // bank pointer rides the ball
    c.fillStyle = '#fff'; c.beginPath(); c.moveTo(0, -R * 0.78); c.lineTo(-R * 0.06, -R * 0.66); c.lineTo(R * 0.06, -R * 0.66); c.fill();
    c.restore();
    // fixed bank scale and the miniature aircraft
    c.fillStyle = '#111'; c.beginPath(); c.arc(R, R, R, 0, TAU); c.arc(R, R, R * 0.8, 0, TAU, true); c.fill();
    for (const a of [-60, -30, -20, -10, 10, 20, 30, 60]) radial(c, R, a, '#ecebe2', R * 0.8, R * (Math.abs(a) % 30 ? 0.9 : 0.97), R * 0.03);
    c.fillStyle = '#ecebe2'; c.beginPath(); c.moveTo(R, R * 0.2); c.lineTo(R - R * 0.07, R * 0.06); c.lineTo(R + R * 0.07, R * 0.06); c.fill();
    c.strokeStyle = '#ff9a20'; c.lineWidth = R * 0.07; c.lineCap = 'round'; c.beginPath(); c.moveTo(R - R * 0.55, R); c.lineTo(R - R * 0.2, R); c.lineTo(R - R * 0.1, R + R * 0.1); c.moveTo(R + R * 0.55, R); c.lineTo(R + R * 0.2, R); c.lineTo(R + R * 0.1, R + R * 0.1); c.stroke();
    c.fillStyle = '#ff9a20'; c.beginPath(); c.arc(R, R, R * 0.045, 0, TAU); c.fill(); c.lineCap = 'butt';
    if (!S.ac || flaky(S, G.i)) offFlag(c, W, 'OFF', 0.28, 0.68, -0.5);
  }
  function rmiDraw(c, W, S, G) {   // compass card turning with the heading; no station tuned: both needles parked at 3 o'clock
    const R = W / 2; faceBg(c, W); if (flaky(S, G.i)) { offFlag(c, W); return; }
    c.save(); c.translate(R, R); c.rotate(-S.hdg);
    for (let a = 0; a < 360; a += 5) { const L = a % 30 ? (a % 10 ? 0.07 : 0.11) : 0.15; c.strokeStyle = '#ecebe2'; c.lineWidth = R * 0.025; c.beginPath(); c.moveTo(Math.sin(a * D2R) * R * 0.88, -Math.cos(a * D2R) * R * 0.88); c.lineTo(Math.sin(a * D2R) * R * (0.88 - L), -Math.cos(a * D2R) * R * (0.88 - L)); c.stroke(); }
    for (let a = 0; a < 360; a += 30) { c.save(); c.rotate(a * D2R); txt(c, a === 0 ? 'N' : a === 90 ? 'E' : a === 180 ? 'S' : a === 270 ? 'W' : String(a / 10), 0, -R * 0.6, '#ecebe2', R * 0.17); c.restore(); }
    c.restore();
    c.fillStyle = '#ff9a20'; c.beginPath(); c.moveTo(R, R * 0.14); c.lineTo(R - R * 0.07, R * 0.02); c.lineTo(R + R * 0.07, R * 0.02); c.fill();   // lubber
    needle(c, R, 90, R * 0.8, '#e8e4d4', R * 0.06); needle(c, R, 94, R * 0.66, '#9fd0e8', R * 0.1, 0.5); hub(c, R, 0.11);
    if (!S.ac) offFlag(c, W, 'OFF', 0.32, 0.72);
  }
  function altDraw(c, W, S, G) {
    const R = W / 2; if (flaky(S, G.i)) { offFlag(c, W); return; }
    const ft = Math.max(0, V.alt); needle(c, R, (ft % 10000) / 10000 * 360, R * 0.94, '#ecebe2', R * 0.03, 0); needle(c, R, (ft % 10000) / 10000 * 360 * 10 % 360, R * 0.5, '#ecebe2', R * 0.14, 0.12);
    needle(c, R, (ft % 1000) / 1000 * 360, R * 0.86, '#f2f2ea', R * 0.08); hub(c, R, 0.1);
  }
  function tsDraw(c, W, S, G) {
    const R = W / 2; if (flaky(S, G.i)) { offFlag(c, W); return; }
    const dc = S.volts > 18, a = dc ? clamp(V.turn / D2R / 3, -2.2, 2.2) * 18 : 0;
    needle(c, R, a, R * 0.8, '#f2f2ea', R * 0.09, 0.1, R, R * 1.05);
    const ba = 180 - clamp(V.slip, -1, 1) * 24, [bx, by] = P2(R, R * 0.62, ba);
    c.fillStyle = '#0a0a0a'; c.beginPath(); c.arc(bx, by, R * 0.085, 0, TAU); c.fill();
    for (const k of [-8, 8]) radial(c, R, 180 + k, '#111', R * 0.52, R * 0.72, R * 0.02);
    if (!dc) offFlag(c, W, 'OFF', 0.3, 0.38);
  }
  function tachDraw(c, W, S, G) {
    const R = W / 2;   // engine (N2) needle long with an E, rotor (NR) needle shorter with an R: married at 6600 / 324
    const ae = tachMap(V.n2 * 6600), ar = tachMap(V.nr * 324 * 6600 / 324);
    needle(c, R, ae, R * 0.88, '#f2f2ea', R * 0.07); needle(c, R, ar, R * 0.62, '#f2f2ea', R * 0.11);
    const [ex, ey] = P2(R, R * 0.62, ae), [rx, ry] = P2(R, R * 0.4, ar); txt(c, 'E', ex, ey, '#111', R * 0.08); txt(c, 'R', rx, ry, '#111', R * 0.08); hub(c, R, 0.11);
  }
  function n1Draw(c, W, S, G) {
    const R = W / 2, u = (V.n1 * 100) % 10 / 10 * 360;   // sub-dial: the units of % N1
    c.strokeStyle = '#f2f2ea'; c.lineWidth = R * 0.03; c.beginPath(); c.moveTo(R, R * 1.3); c.lineTo(R + Math.sin(u * D2R) * R * 0.14, R * 1.3 - Math.cos(u * D2R) * R * 0.14); c.stroke();
    needle(c, R, -150 + V.n1 * 100 * 3, R * 0.86, '#f2f2ea', R * 0.08); hub(c, R, 0.09);
  }
  function raltDraw(c, W, S, G) {
    const R = W / 2, ft = V.agl * 3.28084, on = S.volts > 18 && S.ac && !flaky(S, G.i);
    if (!on || ft > 1500) { c.fillStyle = '#222'; c.beginPath(); c.moveTo(R, R); c.arc(R, R, R * 0.7, (raltMap(1500) - 90) * D2R, (360 - 90) * D2R); c.fill(); }
    if (on && ft <= 1500) { needle(c, R, raltMap(ft), R * 0.84, '#f2f2ea', R * 0.08); }
    hub(c, R, 0.1); c.fillStyle = '#000'; c.fillRect(R * 0.62, R * 1.05, R * 0.76, R * 0.26); txt(c, on ? String(Math.round(Math.min(ft, 9999))) : '----', R, R * 1.18, on ? '#ffb040' : '#333', R * 0.2);
    if (!on) offFlag(c, W, 'OFF', 0.32, 0.36);
  }
  function clkDraw(c, W) {
    const R = W / 2, t = new Date(), s = t.getSeconds(), m = t.getMinutes() + s / 60, h = (t.getHours() % 12) + m / 60;
    needle(c, R, h * 30, R * 0.5, '#f2f2ea', R * 0.11); needle(c, R, m * 6, R * 0.8, '#f2f2ea', R * 0.08); needle(c, R, s * 6, R * 0.86, '#ff9a20', R * 0.03); hub(c, R, 0.08);
  }
  function cdiDraw(c, W, S, G) {   // course indicator: nothing tuned, so the NAV flag is in view and the bars are centred
    const R = W / 2; c.strokeStyle = '#ecebe2'; c.lineWidth = R * 0.05; c.beginPath(); c.moveTo(R, R * 0.35); c.lineTo(R, R * 1.65); c.stroke();
    c.lineWidth = R * 0.035; c.beginPath(); c.moveTo(R * 0.35, R); c.lineTo(R * 1.65, R); c.stroke(); offFlag(c, W, 'NAV', 0.7, 0.32, 0.3);
  }
  // pilot + copilot flight instruments
  for (const sfx of ['', '2']) {
    gauge('asi' + sfx, 256, F.asi, (c, W, S, G) => { const R = W / 2; if (flaky(S, G.i)) { offFlag(c, W); return; } needle(c, R, asiMap(V.ias), R * 0.86); hub(c, R); });
    gauge('adi' + sfx, 320, null, adiDraw); gauge('alt' + sfx, 256, F.alt, altDraw);
    gauge('rmi' + sfx, 256, null, rmiDraw); if (GL['ts' + sfx]) gauge('ts' + sfx, 224, F.ts, tsDraw);
    gauge('vsi' + sfx, 256, F.vsi, (c, W, S, G) => { const R = W / 2; if (flaky(S, G.i)) { offFlag(c, W); return; } needle(c, R, vsiMap(V.vsi), R * 0.86); hub(c, R); });
    if (sfx && HF) continue;   // fig. 2-4: no copilot turn and slip / course indicator / clock
    gauge('cdi' + sfx, 224, F.cdi, cdiDraw); gauge('clk' + sfx, 192, F.clk, clkDraw);
  }
  gauge('ralt', 224, F.ralt, raltDraw);
  // engine and systems
  gauge('tach', 320, F.tach, tachDraw); gauge('n1', 256, F.n1, n1Draw);
  simple('tq', 256, F.tq, () => V.tq, lin(0, -150, 60, 150), { ac: true });
  simple('egt', 256, F.egt, () => V.egt, lin(0, -135, 1000, 135));
  simple('xop', 192, SM('XMSN OIL|PRESS', 0, 100, 20, 10, [0, 50, 100], [[40, 70, GRN]], [30, 70], 'PSI'), () => V.xop, lin(0, -135, 100, 135), { ac: true });
  simple('xot', 192, SM('XMSN OIL|TEMP', -70, 150, 50, 10, [-50, 50, 150], [[15, 110, GRN]], [110], '°C'), () => V.xot, lin(-70, -135, 150, 135));
  simple('eop', 192, SM('ENG OIL|PRESS', 0, 100, 20, 10, [0, 50, 100], [[80, 100, GRN]], [25, 100], 'PSI'), () => V.eop, lin(0, -135, 100, 135), { ac: true });
  simple('eot', 192, SM('ENG OIL|TEMP', -70, 150, 50, 10, [-50, 50, 150], [[0, 93, GRN]], [93], '°C'), () => V.eot, lin(-70, -135, 150, 135));
  simple('fp', 192, SM('FUEL|PRESS', 0, 50, 10, 5, [0, 25, 50], [[5, 35, GRN]], [5, 35], 'PSI'), () => V.fp, lin(0, -135, 50, 135), { ac: true });
  simple('dcv', 192, SM('DC|VOLTS', 0, 30, 5, 1, [0, 10, 20, 30], [[26, 29, GRN]], []), () => V.dcv, lin(0, -135, 30, 135));
  simple('load', 192, SM('MAIN GEN|LOAD', 0, 1, 0.25, 0.05, [0, 0.5, 1], [], [1]), () => V.load, lin(0, -135, 1, 135));
  simple('sload', 192, SM('STBY GEN|LOAD', 0, 1, 0.25, 0.05, [0, 0.5, 1], [], [1]), () => 0, lin(0, -135, 1, 135));
  simple('acv', 192, SM('AC|VOLTS', 0, 150, 50, 10, [0, 50, 100, 150], [[112, 118, GRN]], []), () => V.acv, lin(0, -135, 150, 135));
  simple('fuel', 256, F.fuel, () => V.fuel, lin(0, -135, 1600, 135), { ac: true });

  // caution panel: 4 columns x 5 rows of captions, amber when lit
  const capLines = CAPTIONS.map(t => { const w = t.split(' '); if (w.length < 2) return [t]; const k = Math.ceil(w.length / 2); return [w.slice(0, k).join(' '), w.slice(k).join(' ')]; });
  let cautKey = -1, lampTest = 0;
  function drawCaut(S) {
    let key = 0; const L = S.cautions || []; for (let i = 0; i < CAPTIONS.length; i++) if (L.includes(CAPTIONS[i]) || (lampTest > 0 && S !== NOCAUT)) key |= 1 << i;   // TEST lights every segment
    if (key === cautKey) return; cautKey = key;
    const c = cautT.ctx; c.fillStyle = '#060606'; c.fillRect(0, 0, 480, 320);
    for (let i = 0; i < 20; i++) {
      const x = (i % 4) * 120 + 3, y = Math.floor(i / 4) * 64 + 3, on = key & (1 << i);
      c.fillStyle = on ? '#f0a418' : '#1c1a16'; c.fillRect(x, y, 114, 58);
      capLines[i].forEach((t, k, a) => txt(c, t, x + 57, y + 29 + (k - (a.length - 1) / 2) * 20, on ? '#1a1000' : '#4a463c', 15));
    }
    cautT.tex.needsUpdate = true;
  }
  function drawCompass(S) {
    const c = compass.ctx, h = ((S.hdg / D2R) % 360 + 360) % 360; c.fillStyle = '#e8e2c8'; c.fillRect(0, 0, 160, 64);
    for (let d = Math.floor((h - 40) / 5) * 5; d <= h + 40; d += 5) { const x = 80 + (d - h) * 2.2, dd = (d + 360) % 360; c.fillStyle = '#111'; c.fillRect(x - 1, 0, 2, dd % 10 ? 10 : 18);
      if (dd % 30 === 0) txt(c, dd === 0 ? 'N' : dd === 90 ? 'E' : dd === 180 ? 'S' : dd === 270 ? 'W' : String(dd / 10), x, 40, '#111', 22); }
    c.fillStyle = '#c01810'; c.fillRect(79, 0, 3, 64); compass.tex.needsUpdate = true;
  }

  // ---------------------------------------------------------------- per frame
  let slot = 0, pedPw = null;
  // ngc/huey-sight: the armament sight hangs from the cabin top in front of the pilot (hi-fi cockpit only)
  const sight = HF ? buildHueySight({ eye: HUEY_EYE, M, hit }) : null; if (sight) g.add(sight.group);
  const LBL = {}; for (const h of hits) LBL[h.userData.sw] = LBL[h.userData.sw] || h.userData.label;
  const stateLbl = {};   // "<label>  [ON]" strings, built once
  const lblOf = (id, st) => { const k = id + st; return stateLbl[k] || (stateLbl[k] = `${LBL[id]}  [${st}]`); };
  let lastS = null;
  const flip = (id, on) => { const p = sw[id]; if (p) p.rotation.x = -(on ? 0.5 : -0.5) * p.userData.sign; };
  return {
    group: g, panel: P, sight, hitBoxes: hits, cmLamps: { lock: lockL, msl: mslL, laser: lasL },   // CM: for tests
    canvases: () => [...gauges.map(G => G.cv), cautT.cv, pedA.cv, pedB.cv, ohB.cv],   // canvases: for test contact sheets
    labelOf(id) {
      const s = lastS && lastS.sw; if (!s || !LBL[id]) return LBL[id] || id;
      if (id === 'gov') return lblOf(id, s.gov); if (id === 'engine' || id === 'inv' || id === 'bat' || id === 'gen' || id === 'hyd' || id === 'trim' || id === 'light' || id === 'sas' || id === 'lowrpm') return lblOf(id, s[id] ? 'ON' : 'OFF');
      if (id === 'starter') return lblOf(id, s.starter ? 'ENGAGED' : 'OFF');
      if (sight && id === 'sight') return lblOf(id, sight.state.deployed ? 'OPERATE' : 'STOW');
      if (sight && id === 'sightLamp') return lblOf(id, sight.state.lamp ? 'ON' : 'OFF');
      if (sight && id === 'sightBril') return lblOf(id, Math.round(sight.state.bril * 100) + '%');
      return LBL[id];
    },
    press(id) { pt[id] = 0.18; if (id === 'mc') lampTest = 1.2; },   // the TEST / RESET switch: a lamp test, then the reset
    update(H, dt, S) {
      if (sight) { g.updateWorldMatrix(true, false); sight.update(dt, g.matrixWorld); }
      lastS = S; const k = Math.min(1, 7 * dt), kk = Math.min(1, 2.5 * dt), ac = S.ac, s = S.sw, c = S.ctl;
      // needles: pneumatic and self-generating ones always live, AC ones fall to zero without the inverter
      V.ias += (Math.max(0, S.ias) - V.ias) * k; V.alt += (S.alt - V.alt) * k; V.vsi += (S.vsi - V.vsi) * Math.min(1, 3 * dt);
      V.turn += (S.turn - V.turn) * k; V.slip += (S.slip - V.slip) * Math.min(1, 4 * dt); V.agl += (S.agl - V.agl) * k;
      V.nr += (S.nr - V.nr) * k; V.n2 += (S.n2 - V.n2) * k; V.n1 += (S.n1 - V.n1) * k; V.egt += (S.egt - V.egt) * k;
      V.tq += ((ac ? S.torque : 0) - V.tq) * k; V.eop += ((ac ? S.engOilP : 0) - V.eop) * kk; V.xop += ((ac ? S.xmsnOilP : 0) - V.xop) * kk;
      V.eot += ((S.volts > 18 ? S.engOilT : -70) - V.eot) * kk; V.xot += ((S.volts > 18 ? S.xmsnOilT : -70) - V.xot) * kk;
      V.fuel += ((ac ? S.fuelLb : 0) - V.fuel) * kk; V.fp += ((ac && s.engine && S.volts > 12 ? 10 + 14 * Math.min(1, S.n1 * 1.4) : 0) - V.fp) * kk;
      V.dcv += (S.volts - V.dcv) * k; V.load += (S.amps / 150 - V.load) * k; V.acv += ((ac ? 115 : 0) - V.acv) * k;
      // attitude gyro: follows when powered, slowly topples when the AC goes away
      if (ac) { V.p += (S.pitch - V.p) * Math.min(1, 12 * dt); V.r += (S.roll - V.r) * Math.min(1, 12 * dt); } else { V.p += (0.35 - V.p) * 0.03 * dt; V.r += (0.6 - V.r) * 0.03 * dt; }
      // controls: cyclic (+right / +aft), collective (+up, twist grip = throttle), pedals (+right = right pedal forward)
      for (const cy of cyclics) cy.cp.rotation.set(c.cy * 0.2, 0, -c.cx * 0.16);
      for (const cl of collectives) { cl.cl.rotation.x = 0.29 + c.coll * 0.38; cl.tw.rotation.z = -S.throttle * 1.3; cl.trig.position.y = s.starter || pt.starter > 0 ? -0.026 : -0.032; cl.ll.rotation.x = s.light ? -0.5 : 0.5; }
      for (const ps of pedalSets) { ps[0].position.z = -2.8 + c.pedal * 0.07; ps[1].position.z = -2.8 - c.pedal * 0.07; }
      for (const L of legs) { const pz = L.dx < 0 ? -2.8 + c.pedal * 0.07 : -2.8 - c.pedal * 0.07; _w.set(0.55 + L.dx, -0.88, pz + 0.06); setLimb(L.shin, L.knee, _w); L.boot.position.z = pz - 0.02; }
      // forearms reach the grips (computed in cockpit space from the lever angles)
      { const cy = cyclics[0].cp; _w.set(0, 0.66, 0).applyEuler(cy.rotation).add(cy.position); setLimb(foreR, V3e(0.8, -0.44, -1.84), _w); }
      { const cl = collectives[0].cl; _w.set(0, 0.012, -0.455).applyEuler(cl.rotation).add(cl.position); setLimb(foreL, V3e(0.32, -0.5, -1.76), _w); }
      // switches
      flip('bat', s.bat); flip('gen', s.gen); flip('inv', s.inv); flip('engine', s.engine); flip('gov', s.gov === 'AUTO'); flip('hyd', s.hyd); flip('trim', s.trim); flip('sas', s.sas); flip('lowrpm', s.lowrpm);
      sw.mc.rotation.x = pt.mc > 0 ? 0.5 : 0;   // TEST / RESET rests in the centre, flicked down to reset
      for (const id in pt) pt[id] -= dt;
      for (const id in push) push[id].o.position.z = push[id].z - (pt[id] > 0 ? 0.005 : 0);
      // lamps (DC powered); master caution steady amber, RPM / FIRE red
      const pw = S.volts > 18; lampTest -= dt; setLamp(mcL, pw && (S.masterCaution || lampTest > 0)); setLamp(rpmL, pw && S.rpmWarn); setLamp(rpmL2, pw && S.rpmWarn); setLamp(fireL, S.volts > 12 && S.fire);
      if (S.rwr) {   // CM: threat lamps (LOCK steady, MISSILE flashing, LASER while a LANCE charges or fires), scope, counters
        const R = S.rwr, fl = (performance.now() % 400) < 220;
        setLamp(lockL, pw && R.locked && !R.launch); setLamp(mslL, pw && R.launch && fl); setLamp(lasL, pw && R.laser);
        if (slot === 3) { drawRwr(rwrT.ctx, 192, R, S.hdg, performance.now() / 1000, 'apr39', pw); rwrT.tex.needsUpdate = true; drawCm(S); }
      }
      // hover marker
      hovs[0].visible = hovs[1].visible = false;
      const hl = S.hover && hitsOf[S.hover];
      if (hl) for (let i = 0; i < hl.length && i < 2; i++) { const h = hl[i], z = h.userData.size; h.updateWorldMatrix(true, false); _m4.copy(g.matrixWorld).invert().multiply(h.matrixWorld); hovs[i].matrix.copy(_m4).multiply(_m5.makeScale(z[0], z[1], z[2])); hovs[i].visible = true; }
      // canvases: a quarter of the gauges per frame (~15 Hz each at 60 fps), plus the caution panel / radios / compass
      slot = (slot + 1) % 4;
      for (let i = slot; i < gauges.length; i += 4) { const G = gauges[i], cx = G.ctx; if (G.bg) { cx.clearRect(0, 0, G.W, G.W); cx.drawImage(G.bg, 0, 0); } G.dyn(cx, G.W, S, G); G.tex.needsUpdate = true; }
      if (slot === 0) drawCaut(pw ? S : NOCAUT); else if (slot === 1) drawCompass(S); else if (slot === 2 && pedPw !== pw) { pedPw = pw; drawPedB(pw); }
    },
  };
}
const NOCAUT = { cautions: [] };
const _e = new THREE.Vector3(); function V3e(x, y, z) { return _e.set(x, y, z); }
// ngc/ch46fly: the dial kit, shared with the CH-46 cockpit (units/air/rotary/ch46cockpit.js)
export { canvasTex, P2, txt, faceBg, band, radial, needle, hub, offFlag, lin, dialFace };
