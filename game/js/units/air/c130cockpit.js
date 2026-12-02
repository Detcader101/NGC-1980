// C-130H / KC-130R flight deck, 1980 analog, traced from the USAF flight manual T.O. 1C-130B-1 (C-130B / HC-130B /
// C-130E, 13 Nov 1970, public domain; the E's flight station is the 1980 C-130H's: the H changed engines and avionics,
// not the arrangement). Built in airframe space (x right, y up, nose -z, origin = the wing root's quarter chord; the same
// frame as c130model.js), so it rides with the aeroplane and free look finds a whole flight station.
// Sources (docs/ngc1980/reference/c130h/, the table in tools/blueprint/c130h/panel.mjs -> c130panel.js):
// - main instrument panel, fig. 1-11 (E) and the pilot's / copilot's panels fig. 1-76 / 1-77 sheet 4 (AF62-1784 and up):
//   the panel face is the traced outline with a real cut-out for every dial and case; every instrument sits at its traced
//   centre and size (3 ATI basic-T round the 5 in ADI and HSI, the 32-gauge engine stack of fig. 1-20, the copilot's gear
//   panel and hydraulic panel, the trim tab indicators, the placards with their real legends).
// - flight control pedestal, fig. 1-16: four throttles (fig. 1-15 quadrant: max reverse 0, ground idle 18, flight idle 34,
//   take-off 90 deg) and four engine condition levers on the quadrant (AIR START forward, RUN, GROUND STOP, FEATHER aft,
//   T.O. p. 1-25), the flap lever, the trim tab panel, the autopilot controller and control panel, the ADS panel (ramp and
//   door, fig. 1-16 item 19).
// - overhead control panel, fig. 1-10: engine start buttons and the ice detection / boost / oil cooler row at the front,
//   the striped fire emergency panel (four engine T-handles and the GTC's), the fuel control panel with its quantity
//   gauges, the electrical panel, the GTC, air conditioning and anti-icing panels at the back.
// - side shelves, fig. 1-8 / 1-9 (paratroop panel: jump signal, alarm bell, air deflectors; lighting; oxygen), crew seats
//   fig. 1-86, control wheels fig. 1-59, the crew stations fig. 1-3 / 1-5: navigator behind the copilot facing outboard,
//   the flight engineer on the centre line behind the pilots, crew bunks and galley at the back, the ladder down to the
//   crew entrance. The flight station runs back to the forward cargo compartment bulkhead (z -6.62), so the cargo
//   compartment is the real 41 ft.
// Every gauge face is a canvas drawn live, round-robin; static faces are drawn once. Switches are clickable (hit boxes;
// the hover gets a yellow frame), like the Huey and Hornet cockpits.
// API: buildC130Deck() -> { group, hitBoxes, labelOf(id, S, X), update(S, X, dt, hoverId), canvases() }
//   S = c130fm sim, X = { ap, jumpLight: 'off'|'red'|'green', jumpSwitch, dz: { brg (rad, heading convention), dist (m) }
//   | null, agl (m), cautions: { ... }, mcReset, time, checklist, ctl: { pitch, roll, yaw } }
import * as THREE from 'three';
import { C130M, noseLiningGeo, glazingInteriorGeo, headsetGeometry } from './c130model.js';
import { KT, K_EQ } from './c130fm.js';
import { C130_PANEL as PNL } from './c130panel.js';
import { mergeStatic } from '../../renderkit/merge.js';
import { crewGeometry, crewMaterial } from '../../interiors/crewfig.js';

export const DECK_EYE = new THREE.Vector3(...C130M.EYE_L), DECK_EYE_PITCH = -0.13;
const clamp = (v, a, b) => Math.min(b, Math.max(a, v));
const TAU = Math.PI * 2, D2R = Math.PI / 180, FT = 3.28084;
const SANS = 'Arial, "Liberation Sans", Helvetica, sans-serif';
export const DECK = {
  FLOOR: -0.28,                          // flight station floor (1.17 m over the cargo floor)
  AFT: -6.62,                            // forward cargo compartment bulkhead: the flight station's back wall
  PANEL: [0, 0.70, -10.56], PANEL_TILT: -0.17,   // main panel top on the centre line; face tilted back 9.7 deg
  PED: [0, 0.25, -10.47],                // pedestal front edge under the engine instruments
  OH: [0, 1.20, -10.74], OH_TILT: 1.105, // overhead panel front edge at the windscreen's top frame (photos), rising 26.7 deg aft under the roof
  SEAT_X: 0.42, SEAT_Z: -9.78,           // pilots' seat centre lines (eyes over them: C130M.EYE_L / EYE_R)
};
const FLOOR = DECK.FLOOR;
const _v = new THREE.Vector3(), _up = new THREE.Vector3(0, 1, 0), _mInv = new THREE.Matrix4();

function canvasTex(w, h) {
  const cv = document.createElement('canvas'); cv.width = w; cv.height = h;
  const tex = new THREE.CanvasTexture(cv); tex.colorSpace = THREE.SRGBColorSpace; tex.anisotropy = 4;
  return { cv, ctx: cv.getContext('2d'), tex };
}
// ---------------------------------------------------------------- dial drawing (angles in degrees, clockwise from 12)
const P2 = (R, r, a) => [R + Math.sin(a * D2R) * r, R - Math.cos(a * D2R) * r];
function txt(c, t, x, y, col, size, align = 'center', bold = true) { c.fillStyle = col; c.font = `${bold ? 'bold ' : ''}${Math.max(6, Math.round(size))}px ${SANS}`; c.textAlign = align; c.textBaseline = 'middle'; c.fillText(t, x, y); }
function faceBg(c, W) { const R = W / 2; c.clearRect(0, 0, W, W); c.fillStyle = '#0c0d0e'; c.beginPath(); c.arc(R, R, R, 0, TAU); c.fill(); }
function band(c, R, a0, a1, col, r, w) { c.strokeStyle = col; c.lineWidth = w; c.beginPath(); c.arc(R, R, r, (a0 - 90) * D2R, (a1 - 90) * D2R); c.stroke(); }
function radial(c, R, a, col, r0, r1, w) { const [x0, y0] = P2(R, r0, a), [x1, y1] = P2(R, r1, a); c.strokeStyle = col; c.lineWidth = w; c.beginPath(); c.moveTo(x0, y0); c.lineTo(x1, y1); c.stroke(); }
function needle(c, R, a, len, col = '#f2f2ea', w = R * 0.07, tail = 0.2, cx = R, cy = R) {
  c.save(); c.translate(cx, cy); c.rotate(a * D2R); c.fillStyle = col; c.beginPath();
  c.moveTo(-w / 2, tail * R); c.lineTo(-w * 0.32, -len * 0.8); c.lineTo(0, -len); c.lineTo(w * 0.32, -len * 0.8); c.lineTo(w / 2, tail * R); c.closePath(); c.fill(); c.restore();
}
function hub(c, R, r = 0.09) { c.fillStyle = '#2a2b2c'; c.beginPath(); c.arc(R, R, R * r, 0, TAU); c.fill(); c.strokeStyle = '#666'; c.lineWidth = 1; c.stroke(); }
const lin = (v0, a0, v1, a1) => v => a0 + clamp((v - v0) / (v1 - v0), -0.02, 1.04) * (a1 - a0);
function dialFace(c, W, o) {
  const R = W / 2, m = o.map; faceBg(c, W);
  for (const [va, vb, col] of o.bands || []) band(c, R, m(va), m(vb), col, R * 0.86, R * 0.09);
  for (let v = o.v0; v <= o.v1 + 1e-6; v += o.minor) {
    const maj = Math.abs(v / o.major - Math.round(v / o.major)) < 1e-4; radial(c, R, m(v), '#ecebe2', R * (maj ? 0.74 : 0.8), R * 0.92, maj ? R * 0.045 : R * 0.025);
  }
  for (const v of o.reds || []) radial(c, R, m(v), '#e8281a', R * 0.7, R * 0.96, R * 0.06);
  for (const [v, t] of o.labels || []) { const [x, y] = P2(R, R * (o.lr || 0.56), m(v)); txt(c, t, x, y, '#ecebe2', R * (o.ls || 0.2)); }
  if (o.title) o.title.split('|').forEach((t, i, a) => txt(c, t, R, R * (o.ty || 1.34) + (i - (a.length - 1) / 2) * R * 0.16, '#cfcdc0', R * (o.ts || 0.13)));
}

// ---------------------------------------------------------------- the flight station
export function buildC130Deck() {
  const root = new THREE.Group(); root.visible = false; root.name = 'c130Deck';
  const g = root;
  const M = (c, o = {}) => new THREE.MeshLambertMaterial({ color: c, emissive: new THREE.Color(c).multiplyScalar(0.45), ...o });
  // paint (RNZAF C-130H NZ7005 1998 and the 1966 USMC KC-130F photographs; T.O. figures): grey panel faces with black
  // instrument cases and sub-panels, black glare shield, light grey-green lining, cream-grey window frames
  const black = M(0x151617), panelM = M(0x5f6568), subM = M(0x18191a), glareM = M(0x1d1f20), wallM = M(0x8d9586), wallD = M(0x6f7769), floorM = M(0x34383a);
  const seatM = M(0x6a6e64), cushion = M(0x4a4f45), metal = M(0x8a8f93), frameM = M(0xb3ad96), redM = M(0xc01a10), whiteM = M(0xdedbd0), creamM = M(0xd8d0b0);
  const knobM = M(0x1a1a1a);
  const box = (w, h, d, m, x, y, z, p = g, rx = 0, ry = 0, rz = 0) => { const o = new THREE.Mesh(new THREE.BoxGeometry(w, h, d), m); o.position.set(x, y, z); o.rotation.set(rx, ry, rz); p.add(o); return o; };
  const cyl = (r0, r1, h, m, x, y, z, p = g, rx = 0, rz = 0, seg = 8) => { const o = new THREE.Mesh(new THREE.CylinderGeometry(r0, r1, h, seg), m); o.position.set(x, y, z); o.rotation.set(rx, 0, rz); p.add(o); return o; };
  const plane = (w, h, mat, x, y, z, p = g) => { const o = new THREE.Mesh(new THREE.PlaneGeometry(w, h), mat); o.position.set(x, y, z); p.add(o); return o; };
  const canvasMat = (t, k = 0.6) => new THREE.MeshLambertMaterial({ map: t.tex, emissive: 0xffffff, emissiveMap: t.tex, emissiveIntensity: k });
  const V3 = (x, y, z) => new THREE.Vector3(x, y, z);
  const tube = (pts, r, m = frameM, p = g) => { const o = new THREE.Mesh(new THREE.TubeGeometry(new THREE.CatmullRomCurve3(pts.map(q => q.isVector3 ? q : V3(...q))), Math.max(4, pts.length * 4), r, 6), m); p.add(o); return o; };
  const grp = (p, x, y, z, rx = 0, ry = 0, rz = 0) => { const o = new THREE.Group(); o.position.set(x, y, z); o.rotation.set(rx, ry, rz); p.add(o); return o; };

  // ---------------------------------------------------------------- shell: lining, glass, frames, floor, back wall
  g.add(new THREE.Mesh(noseLiningGeo(0.05), [M(0x8d9586, { side: THREE.DoubleSide })]));
  // the glazed nose (c130model.js glazingInteriorGeo: lining, the window frames with their depth, the glass), traced from
  // the T.O. three-view and the photographs: centre and corner windscreen panes, the side windows, the upper row over the
  // pilots, the lower side and chin windows
  const glassM = new THREE.MeshBasicMaterial({ color: 0xb8d4e6, transparent: true, opacity: 0.07, depthWrite: false, side: THREE.DoubleSide });
  { const gl = new THREE.Mesh(glazingInteriorGeo(), [M(0x8d9586, { side: THREE.DoubleSide }), M(0xbdb79f, { side: THREE.DoubleSide }), glassM]); gl.name = 'glazing'; gl.userData.noMerge = true; g.add(gl); }
  // floor: inside the skin at floor height (top view half widths less the lining), from the rudder pedals back to the
  // bulkhead, with the ladder well (aft left) cut out
  const FLW = [[-11.45, 0.84], [-11.0, 1.08], [-10.5, 1.3], [-10.0, 1.55], [-9.5, 1.76], [-9.0, 1.9], [-8.5, 2.0], [-7.8, 2.08], [DECK.AFT, 2.1]];
  const HATCH = { x0: -1.25, x1: -0.6, z0: -7.75, z1: DECK.AFT };   // ladder well down to the crew entrance (INFERRED place: fig. 1-3)
  {
    const sh = new THREE.Shape([...FLW.map(([z, w]) => new THREE.Vector2(w, z)), ...FLW.slice().reverse().map(([z, w]) => new THREE.Vector2(-w, z))]);
    const hole = new THREE.Path(); hole.moveTo(HATCH.x0, HATCH.z0); hole.lineTo(HATCH.x0, HATCH.z1 - 0.001); hole.lineTo(HATCH.x1, HATCH.z1 - 0.001); hole.lineTo(HATCH.x1, HATCH.z0); hole.closePath(); sh.holes.push(hole);
    const geo = new THREE.ExtrudeGeometry(sh, { depth: 0.04, bevelEnabled: false }).rotateX(Math.PI / 2).translate(0, FLOOR, 0);
    g.add(new THREE.Mesh(geo, floorM));
    for (const z of [-11.0, -10.2, -9.4, -8.6, -7.8]) box(1.4, 0.004, 0.02, M(0x26292a), 0, FLOOR + 0.002, z);   // floor panel seams
  }
  // the back wall (cargo compartment side is c130model's bulkhead), with the hand axe, a portable oxygen bottle and a fire
  // extinguisher (fig. 1-3 inset)
  box(4.0, 2.4, 0.03, wallD, 0, FLOOR + 1.2, DECK.AFT - 0.02);
  cyl(0.06, 0.06, 0.45, M(0x2f6a2f), -0.2, FLOOR + 1.1, DECK.AFT - 0.1); cyl(0.07, 0.07, 0.4, redM, 0.1, FLOOR + 1.0, DECK.AFT - 0.1);
  box(0.04, 0.38, 0.03, M(0x6a4a2a), 0.32, FLOOR + 1.2, DECK.AFT - 0.06); box(0.14, 0.05, 0.02, metal, 0.32, FLOOR + 1.36, DECK.AFT - 0.06);
  // ladder well rail (the ladder itself is c130model.js's: seen from the cargo compartment too)
  for (const x of [HATCH.x0, HATCH.x1]) tube([[x, FLOOR, HATCH.z0 + 0.05], [x, FLOOR + 0.9, HATCH.z0 + 0.05], [x, FLOOR + 0.9, HATCH.z1 - 0.15]], 0.016, metal);
  tube([[HATCH.x0, FLOOR + 0.9, HATCH.z0 + 0.05], [HATCH.x1, FLOOR + 0.9, HATCH.z0 + 0.05]], 0.016, metal);
  // overhead escape hatch (aft roof) and window curtains rolled at the side windows
  box(0.62, 0.03, 0.62, M(0x7a8174), 0, 1.86, -8.2); box(0.18, 0.04, 0.04, metal, 0, 1.83, -8.2);

  // ---------------------------------------------------------------- main instrument panel (traced, fig. 1-11 / 1-76 / 1-77)
  const P = grp(g, ...DECK.PANEL, DECK.PANEL_TILT); P.name = 'mainPanel';   // x right, y up the face (0 at the top edge), z toward the crew
  const items = Object.fromEntries(PNL.items.map(i => [i.id, i]));
  const xs = PNL.outline.pts.map(p => p[0]), ys = PNL.outline.pts.map(p => p[1]);
  const BX0 = Math.min(...xs), BX1 = Math.max(...xs), BY0 = Math.min(...ys), BY1 = Math.max(...ys), BW = BX1 - BX0, BH = BY1 - BY0;
  const art = canvasTex(2048, Math.round(2048 * BH / BW)), PXM = 2048 / BW, ax = x => (x - BX0) * PXM, ay = y => (BY1 - y) * PXM;
  {
    const sh = new THREE.Shape(PNL.outline.pts.map(([x, y]) => new THREE.Vector2(x, y)));
    for (const it of PNL.items) {
      if (it.shape === 'r') { const h = new THREE.Path(); h.absarc(it.x, it.y, it.d / 2 + 0.0025, 0, TAU, true); sh.holes.push(h); }
      else if (it.shape === 'q') { const w = it.w / 2 - 0.004, hh = it.h / 2 - 0.004, h = new THREE.Path(); h.moveTo(it.x - w, it.y - hh); h.lineTo(it.x - w, it.y + hh); h.lineTo(it.x + w, it.y + hh); h.lineTo(it.x + w, it.y - hh); h.closePath(); sh.holes.push(h); }
    }
    const geo = new THREE.ExtrudeGeometry(sh, { depth: 0.018, bevelEnabled: false, curveSegments: 20 }).translate(0, 0, -0.018);
    art.tex.repeat.set(1 / BW, 1 / BH); art.tex.offset.set(-BX0 / BW, -BY0 / BH);
    P.add(new THREE.Mesh(geo, [new THREE.MeshLambertMaterial({ map: art.tex, emissive: 0xffffff, emissiveMap: art.tex, emissiveIntensity: 0.42 }), subM]));
    box(BW, BH + 0.02, 0.01, subM, (BX0 + BX1) / 2, (BY0 + BY1) / 2, -0.07, P);   // the instruments' back plane (seen past the dials)
    // static art: grey face, black instrument sub-panels and cases with their four screws, placards, legends
    const c = art.ctx; c.fillStyle = '#62686b'; c.fillRect(0, 0, art.cv.width, art.cv.height);
    const rect = (x0, y0, x1, y1, col) => { c.fillStyle = col; c.fillRect(ax(x0), ay(y1), (x1 - x0) * PXM, (y1 - y0) * PXM); };
    rect(-0.134, -0.508, 0.134, 0.0, '#8d9396');                   // the engine instrument panel: light grey (fig. 1-11)
    rect(-0.62, -0.385, -0.145, -0.03, '#1d1f20'); rect(0.145, -0.37, 0.575, -0.03, '#1d1f20');   // flight instrument sub-panels
    const lab = (t, x, y, s = 11, col = '#e0ddd0', b = true) => txt(c, t, ax(x), ay(y), col, s, 'center', b);
    for (const it of PNL.items) {
      const s = PXM;
      if (it.shape === 'r' || it.shape === 'q') {
        c.fillStyle = '#121314'; c.fillRect(ax(it.x - it.w / 2), ay(it.y + it.h / 2), it.w * s, it.h * s);
        c.fillStyle = '#5a5e60'; for (const [dx, dy] of [[-1, -1], [1, -1], [-1, 1], [1, 1]]) { c.beginPath(); c.arc(ax(it.x + dx * it.w * 0.41), ay(it.y + dy * it.h * 0.41), 2.6, 0, TAU); c.fill(); }
      } else if (/Plac$/.test(it.id)) {
        c.fillStyle = '#16181a'; c.fillRect(ax(it.x - it.w / 2), ay(it.y + it.h / 2), it.w * s, it.h * s);
      } else if (/Pnl$|Pnl2$|^airDiv|^cardHld|^callPl/.test(it.id)) {
        c.fillStyle = '#17191a'; c.fillRect(ax(it.x - it.w / 2), ay(it.y + it.h / 2), it.w * s, it.h * s);
        c.strokeStyle = '#3a3e40'; c.lineWidth = 2; c.strokeRect(ax(it.x - it.w / 2), ay(it.y + it.h / 2), it.w * s, it.h * s);
        c.fillStyle = '#6a6e70'; for (const [dx, dy] of [[-1, -1], [1, -1], [-1, 1], [1, 1]]) { c.beginPath(); c.arc(ax(it.x + dx * (it.w / 2 - 0.006)), ay(it.y + dy * (it.h / 2 - 0.006)), 2.4, 0, TAU); c.fill(); }
      }
    }
    // placards (fig. 1-76 item 24: the airspeed limitations, verbatim)
    { const it = items.asPlac, L = ['DO NOT EXCEED', 'INDICATED AIRSPEED KNOTS', '150 ...... RAMP OPEN', '145 ...... 100% FLAPS', '168 ...... GEAR DOWN', '183 ...... 50% FLAPS', '168 ...... LDG LT EXTENDED', '150 ...... PARATROOP AIR', '           DEFLECTORS OUT'];
      L.forEach((t, i) => txt(c, t, ax(it.x), ay(it.y + it.h / 2 - 0.016 - i * 0.0095), '#e8e6dc', 11, 'center')); }
    { const it = items.apPlac; txt(c, 'APPROACH SPEED', ax(it.x), ay(it.y + it.h / 2 - 0.012), '#e8e6dc', 11);
      c.strokeStyle = '#d8b020'; c.lineWidth = 7; for (let i = 0; i < 4; i++) { c.beginPath(); c.moveTo(ax(it.x - 0.04 + i * 0.03), ay(it.y + 0.02)); c.lineTo(ax(it.x - 0.01 + i * 0.03), ay(it.y - 0.035)); c.stroke(); }
      for (let r = 0; r < 5; r++) txt(c, `${130 + r * 10}  ${113 + r * 9}  ${108 + r * 8}`, ax(it.x), ay(it.y + 0.012 - r * 0.011), '#c8c6bc', 10, 'center', false); }
    const plate = (id, lines, col = '#cfcdc0', s = 10) => { const it = items[id]; if (!it) return; lines.forEach((t, i) => txt(c, t, ax(it.x), ay(it.y + (lines.length - 1) / 2 * 0.012 - i * 0.012), col, s)); };
    plate('callPl', ['RADIO CALL  KC-130R']); plate('callPl2', ['RADIO CALL  160021']); plate('testPnl', ['ANGLE OF ATTACK AND', 'STALL WARNING TEST']);
    plate('risPnl', ['NORMAL', 'FLT DIR', 'MANUAL', '', 'TAC  VOR/ILS', 'DOP  HDG', 'MODE SEL', '', 'VOR 2', 'TAC', 'POINTER SEL'], '#d8d6cc', 9);
    plate('risPnl2', ['NORMAL', 'FLT DIR', 'MANUAL', 'TAC 1  TAC 2', 'DOP  VOR/ILS', 'HDG', 'MODE SEL', 'SELECTOR', 'ADI  POINTER', 'NORMAL VOR 1', 'PILOT  VOR 2', 'REPEAT'], '#d8d6cc', 9);
    plate('mkrPnl', ['MARKER', 'BEACON', '', '', 'HI   LO']); plate('efcPnl', ['ELECTRONIC FUEL CORRECTION']); plate('airDiv', ['AIR', 'CHEST MIX FEET']); plate('airDiv2', ['AIR', 'FEET MIX CHEST']);
    plate('cardHld', ['COMPASS', 'CORRECTION', 'CARD']); plate('ovhtPnl', ['NORM', 'TEST', '', 'CAUTION', 'NACELLE', 'OVERHEAT'], '#d8d6cc', 8);
    plate('lightPnl', ['LANDING LIGHTS', 'LEFT MOTOR  RIGHT MOTOR', 'EXTEND  HOLD  RETRACT', 'TAXI     LEFT   RIGHT', 'LIGHTS   LIGHT  LIGHT'], '#d8d6cc', 9);
    plate('gearPnl', ['LEFT  NOSE  RIGHT', '', '', '', 'UP', '', '', 'DN', '', 'LOCK REL   HANDLE LT'], '#d8d6cc', 9);
    { const it = items.hydPnl; ['BRAKES', 'AUXILIARY', 'UTILITY', 'BOOSTER', 'RUDDER BOOST PRESS'].forEach((t, i) => txt(c, t, ax([items.hyd0.x, items.hyd1.x, items.hyd2.x, items.hyd3.x, items.hyd4.x][i]), ay(it.y + it.h / 2 - 0.01), '#d8d6cc', 9));
      txt(c, 'ENGINE PUMP     PRESSURE WARNING', ax(it.x + 0.02), ay(it.y - 0.035), '#d8d6cc', 9); txt(c, 'SUCTION BOOST PUMP', ax(it.x + 0.02), ay(it.y - it.h / 2 + 0.01), '#d8d6cc', 9);
      c.fillStyle = '#3a3e40'; for (let i = 0; i < 6; i++) { c.beginPath(); c.arc(ax(it.x - 0.06 + i * 0.03), ay(it.y - 0.055), 9, 0, TAU); c.fill(); c.beginPath(); c.arc(ax(it.x - 0.06 + i * 0.03), ay(it.y - 0.075), 7, 0, TAU); c.fill(); } }
    ['1', '2', '3', '4'].forEach((n, k) => lab(n, items['tq' + k].x, -0.045, 15, '#1a1a1a'));
    lab('KC-130R', 0, -0.02, 14, '#1a1a1a'); lab('LANDING GEAR', items.gearPnl.x, items.gearPnl.y - items.gearPnl.h / 2 - 0.01, 10, '#d8d6cc');
    lab('PILOT', -0.40, -0.012, 10, '#c8c6bc'); lab('COPILOT', 0.40, -0.012, 10, '#c8c6bc');
    art.tex.needsUpdate = true;
  }
  // glare shield: a padded black shelf following the panel's top edge forward to the windscreen sill, with the pilot's
  // radar indicator (fig. 1-11 item 2, the APN-59) on it and the two angle of attack indicators (fig. 1-76 item 4)
  const GSY = DECK.PANEL[1] + 0.012, GSZ = DECK.PANEL[2];
  // the coaming runs forward to the windscreen's glass (z -11.25; narrower there, inside the nose's taper) and dips 4 cm
  { const sh = new THREE.Shape([new THREE.Vector2(-0.70, 0), new THREE.Vector2(0.69, 0), new THREE.Vector2(0.45, 0.69), new THREE.Vector2(-0.45, 0.69)]);
    const geo = new THREE.ExtrudeGeometry(sh, { depth: 0.035, bevelEnabled: false }).rotateX(-Math.PI / 2);   // shape y -> forward (-z), depth -> up
    const o = new THREE.Mesh(geo, glareM); o.position.set(0, GSY - 0.035, GSZ); o.rotation.x = -Math.atan2(0.045, 0.69); o.name = 'glareShield'; g.add(o); }
  for (const [x0, x1, y0, y1] of [[-0.70, -0.134, -0.03, 0], [-0.134, 0.134, 0, 0], [0.134, 0.69, 0, -0.04]])
    box(x1 - x0, 0.05, 0.025, glareM, (x0 + x1) / 2, GSY - 0.02 + (y0 + y1) / 2, GSZ + 0.008, g, 0, 0, Math.atan2(y1 - y0, x1 - x0));   // padded lip
  const radar = grp(g, 0, GSY + 0.12, GSZ - 0.16);
  box(0.19, 0.17, 0.26, M(0x2a2c2e), 0, 0, 0, radar); box(0.21, 0.02, 0.1, M(0x2a2c2e), 0, 0.09, 0.15, radar); for (const s of [-1, 1]) box(0.01, 0.17, 0.1, M(0x2a2c2e), s * 0.1, 0.0, 0.15, radar);
  cyl(0.05, 0.07, 0.11, M(0x2a2c2e), 0, -0.12, 0, radar);
  const radScope = canvasTex(128, 128); { const o = new THREE.Mesh(new THREE.CircleGeometry(0.068, 24), canvasMat(radScope, 0.9)); o.position.set(0, 0, 0.131); radar.add(o); }
  for (const [x, id] of /** @type {[number, string][]} */ ([[items.asi.x, 'aoa'], [items.asi2.x, 'aoa2']])) {
    const t = canvasTex(160, 96), c = t.ctx; c.fillStyle = '#0c0d0e'; c.fillRect(0, 0, 160, 96); c.fillStyle = '#e8e6dc'; c.fillRect(14, 30, 132, 24); c.fillStyle = '#d82a18'; c.fillRect(110, 30, 36, 24); c.fillStyle = '#2a8a3a'; c.fillRect(60, 30, 26, 24);
    for (let i = 0; i <= 10; i++) { c.fillStyle = '#111'; c.fillRect(14 + i * 13.2, 30, 2, i % 2 ? 8 : 14); } txt(c, 'ANGLE OF ATTACK', 80, 14, '#cfcdc0', 13); txt(c, 'UNITS', 80, 76, '#cfcdc0', 12); t.tex.needsUpdate = true;
    const o = box(0.085, 0.052, 0.07, M(0x2a2c2e), x, GSY + 0.045, GSZ - 0.06); o.name = id; plane(0.08, 0.048, canvasMat(t, 0.7), x, GSY + 0.045, GSZ - 0.024);
  }

  // ---------------------------------------------------------------- gauges (canvas faces in the cut-outs)
  // The small faces share one 1024 px atlas (10 x 10 cells; one material, so the static merge makes them one draw); the
  // four big ones (ADIs, HSIs) keep their own canvases. Lamps share a second atlas, redrawn when one changes.
  const gauges = [], statics = [], ringM = M(0x0e0f10);
  const GA = canvasTex(1024, 1024), GAC = 102, gaMat = new THREE.MeshBasicMaterial({ map: GA.tex, toneMapped: false, color: 0xe2e2e2 }); let gaN = 0;
  const cellUV = (geo, cx, cy, cw, ch, AW, AH) => { const uv = geo.attributes.uv; for (let i = 0; i < uv.count; i++) uv.setXY(i, (cx + uv.getX(i) * cw) / AW, 1 - (cy + (1 - uv.getY(i)) * ch) / AH); return geo; };
  const faceMesh = (r, size, seg) => {   // -> { mesh, G-fields }: an atlas cell, or its own canvas when size > the cell
    if (size > 200) { const t = canvasTex(size, size); return { mesh: new THREE.Mesh(new THREE.CircleGeometry(r, seg), new THREE.MeshBasicMaterial({ map: t.tex, toneMapped: false, color: 0xe2e2e2 })), f: { ...t, W: size, cx: 0, cy: 0 } }; }
    const cx = (gaN % 10) * GAC + 1, cy = Math.floor(gaN / 10) * GAC + 1; gaN++;
    return { mesh: new THREE.Mesh(cellUV(new THREE.CircleGeometry(r, seg), cx, cy, GAC - 2, GAC - 2, 1024, 1024), gaMat), f: { ...GA, W: GAC - 2, cx, cy, atlas: true } };
  };
  const paint = (G, fn) => { const c = G.ctx; if (G.atlas) { c.save(); c.translate(G.cx, G.cy); c.beginPath(); c.rect(0, 0, G.W, G.W); c.clip(); } fn(c); if (G.atlas) c.restore(); else G.tex.needsUpdate = true; };
  function gauge(key, size, face, dyn) {
    const it = items[key]; if (!it) return null;
    const d = it.d || Math.min(it.w, it.h) * 0.85, F = faceMesh(d / 2, size, 36), o = F.mesh; size = F.f.W;
    o.position.set(it.x, it.y, -0.011); P.add(o);
    if (it.shape === 'q') {   // square case: black bezel plate with the round window, set into the cut-out
      const s = new THREE.Shape(), w = it.w / 2 - 0.004, h = it.h / 2 - 0.004; s.moveTo(-w, -h); s.lineTo(w, -h); s.lineTo(w, h); s.lineTo(-w, h); s.closePath();
      const hl = new THREE.Path(); hl.absarc(0, 0, d / 2, 0, TAU, true); s.holes.push(hl);
      const b = new THREE.Mesh(new THREE.ShapeGeometry(s, 24), ringM); b.position.set(it.x, it.y, -0.004); P.add(b);
    } else { const ring = new THREE.Mesh(new THREE.RingGeometry(d / 2 - 0.002, d / 2 + 0.003, 36), ringM); ring.position.set(it.x, it.y, -0.006); P.add(ring); }
    let bg = null; if (face) { bg = document.createElement('canvas'); bg.width = bg.height = size; face(bg.getContext('2d'), size); }
    const G = { key, ...F.f, bg, dyn, k: -1 }; (dyn ? gauges : statics).push(G); return G;
  }
  // ---------------------------------------------------------------- lamps
  const LA = canvasTex(1024, 512), laMat = new THREE.MeshBasicMaterial({ map: LA.tex, toneMapped: false }); let laX = 0, laY = 0, laRow = 0;
  function lamp(parent, w, h, x, y, z, text, on, off = '#2a2420', ink = '#111') {
    let W = Math.max(16, Math.round(w * 2400)), H = Math.max(12, Math.round(h * 2400)); const k = Math.min(1, 150 / W, 80 / H); W = Math.round(W * k); H = Math.round(H * k);
    if (laX + W > 1024) { laX = 0; laY += laRow + 2; laRow = 0; }
    const cx = laX, cy = laY; laX += W + 2; laRow = Math.max(laRow, H);
    const draw = litOn => { const c = LA.ctx; c.save(); c.translate(cx, cy); c.fillStyle = litOn ? on : off; c.fillRect(0, 0, W, H); c.strokeStyle = '#000'; c.lineWidth = 3; c.strokeRect(0, 0, W, H);
      const L = text.split('|'); L.forEach((s, i) => txt(c, s, W / 2, H / 2 + (i - (L.length - 1) / 2) * H * 0.4, litOn ? ink : '#5c5650', H * (L.length > 1 ? 0.32 : 0.46))); c.restore(); LA.tex.needsUpdate = true; };
    const o = plane(w, h, laMat, x, y, z, parent); cellUV(o.geometry, cx, cy, W, H, 1024, 512);
    draw(false); o.userData = { draw, on: false }; return o;
  }
  const setLamp = (o, v) => { v = !!v; if (o.userData.on !== v) { o.userData.on = v; o.userData.draw(v); } };
  const pl = (id, text, on, off, ink) => { const it = items[id]; return lamp(P, it.w * 0.9, it.h * 0.9, it.x, it.y, 0.002, text, on, off, ink); };
  const L = {
    door: pl('doorLt', 'DOOR|OPEN', '#ffb020', '#2a2008'), fire: pl('fireLt', 'FIRE', '#ff2010', '#300806', '#fff'), apOff: pl('apOffLt', 'AUTOPILOT|OFF', '#ffb020', '#2a2008'),
    bcOff: pl('bcOffLt', 'BEAM CPLR|OFF', '#ffb020', '#2a2008'), lowAlt: pl('lowAltLt', 'LOW ALT', '#ff2010', '#300806', '#fff'), oil: pl('oilLt', 'ENG|OIL|LOW', '#ffb020', '#2a2008'),
    propOil: pl('propOilLt', 'PROP|OIL|LOW', '#ffb020', '#2a2008'), navOff: pl('navOffLt', 'SELECTED|NAV OFF', '#ffb020', '#2a2008'), adiRep: pl('adiRepLt', 'ADI|REPEAT', '#ffb020', '#2a2008'),
    lox: pl('loxLt', 'LOX LOW', '#ffb020', '#2a2008'), engOil: pl('engOilLt', 'ENG|OIL', '#ffb020', '#2a2008'), propOil2: pl('propOilLt2', 'PROP|OIL', '#ffb020', '#2a2008'),
  };
  const ovht = [0, 1, 2, 3].map(k => pl('ovht' + k, String(k + 1), '#ff2010', '#2a2a2a', '#fff'));
  const greens = ['gearL', 'gearN', 'gearR'].map(id => { const it = items[id]; return lamp(P, it.w, it.h, it.x, it.y, 0.002, '', '#30d040', '#1c1e1f'); });
  // the glare shield's lip: master caution (INFERRED for the 1980 H), jump light repeaters, autopilot, and the game's
  // caution strip (a gameplay annunciator: the T.O.'s E panel has separate warning lights, listed in the findings)
  const GS = grp(g, 0, GSY - 0.02, GSZ + 0.022, -0.25);
  const mcL = lamp(GS, 0.07, 0.03, -0.62, 0, 0, 'MASTER|CAUTION', '#ffaa18', '#2e2408'), mcR = lamp(GS, 0.07, 0.03, 0.62, 0, 0, 'MASTER|CAUTION', '#ffaa18', '#2e2408');
  const jrL = lamp(GS, 0.04, 0.03, -0.52, 0, 0, 'RED', '#ff2010', '#2a0806', '#fff'), jgL = lamp(GS, 0.04, 0.03, -0.475, 0, 0, 'GREEN', '#30ff40', '#062a08');
  const apL = lamp(GS, 0.05, 0.03, -0.41, 0, 0, 'AUTO|PILOT', '#40e050', '#0a2a10');
  const CAUT = [['GEAR|UNSAFE', 'gear'], ['FLAP|OVERSPEED', 'flapOs'], ['RAMP|OPEN', 'ramp'], ['PARA|DOOR', 'door'], ['OVER|TORQUE', 'otq'], ['TIT|HIGH', 'tit'],
    ['NTS', 'nts'], ['ENGINE|OUT', 'eng'], ['FUEL|LOW', 'fuel'], ['STALL|BUFFET', 'stall'], ['AUTO|FEATHER', 'af'], ['DOOR|OVERSPEED', 'doorOs']];
  const cautL = CAUT.map(([t, k], i) => /** @type {[string, THREE.Mesh]} */ ([k, lamp(GS, 0.042, 0.022, -0.26 + (i % 6) * 0.045 + (i % 6 > 2 ? 0.25 : 0), i < 6 ? 0.012 : -0.012, 0, t, k === 'af' ? '#e8e8e0' : '#ffb020', '#24200c')]));
  // gear handle (fig. 1-77 item 22: a wheel-shaped knob with the warning light in it) on the copilot's gear panel
  const gi = items.gear, gearPiv = grp(P, gi.x, gi.y + 0.02, 0.0);
  box(0.012, 0.07, 0.012, metal, 0, 0, 0.03, gearPiv, 0.6); const gearKnob = cyl(0.022, 0.022, 0.016, whiteM, 0, -0.035, 0.05, gearPiv, Math.PI / 2, 0, 14);
  const gearRed = lamp(gearPiv, 0.016, 0.012, 0, -0.035, 0.059, '', '#ff2010', '#3a2a2a');

  // ---------------------------------------------------------------- switches and hit boxes
  const hitM = new THREE.MeshBasicMaterial({ visible: false }), hits = [], hitsOf = {};
  const hit = (id, w, h, d, x, y, z, p, label) => { const o = new THREE.Mesh(new THREE.BoxGeometry(w, h, d), hitM); o.position.set(x, y, z); o.userData.sw = id; o.userData.label = label; o.userData.size = [w, h, d]; p.add(o); hits.push(o); (hitsOf[id] = hitsOf[id] || []).push(o); return o; };
  const batM = M(0xd6d6ce), sw = {};
  const toggle = (id, p, x, y, label, { guard = false, three = false } = {}) => {
    cyl(0.009, 0.009, 0.006, metal, x, y, 0.003, p, Math.PI / 2);
    const piv = grp(p, x, y, 0.005);
    cyl(0.0035, 0.005, 0.03, batM, 0, 0, 0.015, piv, Math.PI / 2);
    if (guard) for (const s of [-1, 1]) box(0.003, 0.024, 0.03, redM, x + s * 0.013, y, 0.015, p);
    hit(id, 0.045, 0.05, 0.05, x, y, 0.02, p, label); sw[id] = piv; piv.userData.three = three; return piv;
  };
  const setToggle = (id, v) => { const p = sw[id]; if (p) p.rotation.x = -0.5 * v; };   // v: -1 down, 0 centre, 1 up
  hit('gear', 0.07, 0.14, 0.08, gi.x, gi.y, 0.03, P, 'LANDING GEAR LEVER');
  hit('mc', 0.08, 0.04, 0.03, -0.62, 0, 0.01, GS, 'MASTER CAUTION  -  RESET'); hit('mc', 0.08, 0.04, 0.03, 0.62, 0, 0.01, GS, 'MASTER CAUTION  -  RESET');
  hit('ap', 0.06, 0.04, 0.03, -0.41, 0, 0.01, GS, 'AUTOPILOT');

  // ---------------------------------------------------------------- pedestal (fig. 1-16): quadrant, flap lever, trim, autopilot, ADS
  const PDD = PNL.pedestal, PW = PDD.width, PLN = PDD.length;
  const PED = grp(g, ...DECK.PED, 0.05); PED.name = 'pedestal';   // x right, y up, z aft along the pedestal; the top surface at y 0
  box(PW, 0.55, PLN, panelM, 0, -0.275, PLN / 2, PED);
  const pedArt = canvasTex(400, Math.round(400 * PLN / PW)), PX = u => (u + PW / 2) / PW * 400, PZ = w => w / PLN * pedArt.cv.height;
  { const o = plane(PW, PLN, canvasMat(pedArt, 0.45), 0, 0.001, PLN / 2, PED); o.rotation.x = -Math.PI / 2; }
  {
    const c = pedArt.ctx; c.fillStyle = '#5f6568'; c.fillRect(0, 0, 400, pedArt.cv.height);
    for (const p of PDD.panels) { c.fillStyle = '#18191a'; c.fillRect(PX(p.u0) + 2, PZ(p.w0) + 2, (p.u1 - p.u0) / PW * 400 - 4, PZ(p.w1) - PZ(p.w0) - 4);
      c.fillStyle = '#5a5e60'; for (const [a, b] of [[p.u0 + 0.006, p.w0 + 0.006], [p.u1 - 0.006, p.w0 + 0.006], [p.u0 + 0.006, p.w1 - 0.006], [p.u1 - 0.006, p.w1 - 0.006]]) { c.beginPath(); c.arc(PX(a), PZ(b), 2.5, 0, TAU); c.fill(); } }
    const lab = (t, u, w, s = 12, col = '#d8d6cc') => txt(c, t, PX(u), PZ(w), col, s);
    const P_ = n => PDD.panels.find(p => p.n === n), mid = p => [(p.u0 + p.u1) / 2, (p.w0 + p.w1) / 2];
    lab('LIAISON 1', ...mid(P_(1)), 11); lab('VHF NAV', ...mid(P_(2)), 11); lab('LIAISON 2', ...mid(P_(5)), 11); lab('INTERPHONE', ...mid(P_(30)), 9); lab('INTERPHONE', ...mid(P_(6)), 9); lab('TACAN', ...mid(P_(3)), 10);
    lab('TEMP DATUM CONTROL VALVE   SYNCHROPHASER', ...mid(P_(24)), 9); lab('TRIM', P_(22).u0 + 0.04, P_(22).w0 + 0.015, 11); lab('AUTOPILOT', ...mid(P_(13)).map((v, i) => i ? v - 0.04 : v), 11);
    lab('ENGAGE   ALT', P_(21).u0 + 0.045, P_(21).w0 + 0.015, 10); lab('FLAPS', mid(P_(16))[0], P_(16).w1 - 0.02, 13); lab('UP', mid(P_(16))[0] + 0.035, P_(16).w0 + 0.02, 11); lab('100%', mid(P_(16))[0] + 0.035, P_(16).w1 - 0.04, 11);
    lab('ADS', P_(19).u0 + 0.03, P_(19).w0 + 0.015, 12); lab('RAMP & DOOR', P_(19).u0 + 0.055, P_(19).w1 - 0.015, 9); lab('OPEN', P_(19).u0 + 0.08, P_(19).w0 + 0.04, 9); lab('CLOSE', P_(19).u0 + 0.08, P_(19).w0 + 0.075, 9);
    lab('VHF COMM', ...mid(P_(15)), 10); lab('RADIO COMPASS', ...mid(P_(17)), 9); lab('UHF COMM', ...mid(P_(20)), 10); lab('LSGI   ATO', ...mid(P_(12)), 10);
    c.fillStyle = '#2a2d2e'; c.fillRect(PX(-0.12), PZ(P_(16).w0 + 0.02), 0, 0);
    c.fillStyle = '#0c0d0e'; c.fillRect(PX(mid(P_(16))[0]) - 5, PZ(P_(16).w0 + 0.025), 10, PZ(P_(16).w1 - 0.05) - PZ(P_(16).w0 + 0.025));   // flap lever slot
    pedArt.tex.needsUpdate = true;
  }
  // the quadrant hood (the throttle and condition lever housing: a half drum across the pedestal, fig. 1-5 / 1-16)
  const QW0 = -0.15, QW1 = 0.17, QZ0 = 0.13, QZ1 = 0.43, QR = 0.15, QC = (QZ0 + QZ1) / 2;
  { const geo = new THREE.CylinderGeometry(QR, QR, QW1 - QW0, 24, 1, false, 0, Math.PI).rotateZ(Math.PI / 2); const o = new THREE.Mesh(geo, M(0x8d9396)); o.position.set((QW0 + QW1) / 2, -0.06, QC); o.scale.set(1, 0.85, 1); PED.add(o);
    for (const x of [QW0, QW1]) { const e = new THREE.Mesh(new THREE.CircleGeometry(QR, 20, 0, Math.PI).rotateY(x < 0 ? -Math.PI / 2 : Math.PI / 2).rotateX(0), M(0x7a8083, { side: THREE.DoubleSide })); e.position.set(x, -0.06, QC); e.scale.y = 0.85; PED.add(e); }
    const lab = canvasTex(256, 128), c = lab.ctx; c.fillStyle = '#18191a'; c.fillRect(0, 0, 256, 128); txt(c, 'TAKE OFF', 128, 16, '#d8d6cc', 15); txt(c, 'MOVEMENT SHALL NOT', 128, 46, '#d8d6cc', 13); txt(c, 'BE MADE IN LESS', 128, 64, '#d8d6cc', 13); txt(c, 'THAN ONE SECOND', 128, 82, '#d8d6cc', 13); txt(c, 'FLIGHT IDLE', 128, 112, '#ffd040', 15); lab.tex.needsUpdate = true;
    const lp = plane(0.075, 0.04, canvasMat(lab, 0.5), -0.09, 0.075, QC - 0.03, PED); lp.rotation.x = -1.2;
    const cl = canvasTex(256, 64); txt(cl.ctx, 'AIR START  RUN  GND STOP  FEATHER', 128, 32, '#d8d6cc', 14); cl.tex.needsUpdate = true;
    const lc = plane(0.11, 0.028, new THREE.MeshBasicMaterial({ map: cl.tex, transparent: true, toneMapped: false }), 0.1, 0.12, QC, PED); lc.rotation.set(-Math.PI / 2, 0, Math.PI / 2); }
  const pit = id => PDD.items.find(i => i.id === id).uv;
  const throttles = [0, 1, 2, 3].map(k => {   // paddle throttles pivoting under the hood; knobs side by side (fig. 1-16 item 26)
    const [u] = pit('thr' + k), piv = grp(PED, u, -0.08, QC);
    box(0.012, 0.25, 0.016, metal, 0, 0.125, 0, piv); box(0.026, 0.05, 0.035, M(0xcfcfc6), 0, 0.26, -0.005, piv);
    hit('thr' + k, 0.03, 0.07, 0.05, u, 0.17, QC, PED, `THROTTLE ${k + 1}`).userData.noClick = true; return piv;
  });
  const condLevers = [0, 1, 2, 3].map(k => {   // thin condition levers with red knobs (fig. 1-16 item 8)
    const [u] = pit('cond' + k), piv = grp(PED, u, -0.08, QC);
    box(0.008, 0.25, 0.01, metal, 0, 0.125, 0, piv); box(0.022, 0.03, 0.026, M(0xa01810), 0, 0.255, 0, piv);
    hit('cond' + k, 0.03, 0.22, 0.12, u, 0.13, QC - 0.02, PED, 'CONDITION LEVER ' + (k + 1));
    return piv;
  });
  { const [u, w] = pit('friction'); cyl(0.018, 0.018, 0.025, knobM, u, 0.07, w, PED, 0, Math.PI / 2, 12); }
  const [fu, fw] = pit('flap'), flapPiv = grp(PED, fu, -0.04, fw);
  box(0.012, 0.11, 0.012, metal, 0, 0.055, 0, flapPiv); box(0.05, 0.016, 0.03, whiteM, 0, 0.115, 0, flapPiv);   // the airfoil-shaped knob
  hit('flap', 0.07, 0.16, 0.2, fu, 0.07, fw, PED, 'FLAP LEVER');
  { const [u, w] = pit('trim'); cyl(0.02, 0.02, 0.02, knobM, u, 0.012, w, PED, 0, 0, 14); box(0.006, 0.006, 0.03, whiteM, u, 0.024, w, PED); }
  { const [u, w] = pit('apCtl'); box(0.12, 0.03, 0.09, M(0x222426), u, 0.015, w, PED); cyl(0.022, 0.022, 0.02, knobM, u, 0.04, w + 0.01, PED, 0, 0, 14); cyl(0.012, 0.012, 0.02, knobM, u - 0.04, 0.035, w + 0.025, PED); cyl(0.012, 0.012, 0.02, knobM, u + 0.04, 0.035, w + 0.025, PED); }
  const PEDF = grp(PED, 0, 0.002, 0, -Math.PI / 2);   // face-up frame for toggles: local x = u, local y = -w
  { const [u, w] = pit('ap'); toggle('ap', PEDF, u, -w, 'AUTOPILOT ENGAGE'); }
  { const [u, w] = pit('apAlt'); toggle('apAlt', PEDF, u, -w, 'ALTITUDE HOLD'); }
  { const [u, w] = pit('ramp'); toggle('ramp', PEDF, u, -w, 'RAMP AND CARGO DOOR (ADS PANEL)', { three: true }); }
  const tabInd = canvasTex(128, 128); { const [u, w] = pit('tabInd'); plane(0.045, 0.045, new THREE.MeshBasicMaterial({ map: tabInd.tex, toneMapped: false }), u + 0.045, -w, 0.003, PEDF); }

  // ---------------------------------------------------------------- overhead control panel (fig. 1-10)
  const OHD = PNL.overhead, OH = grp(g, ...DECK.OH, DECK.OH_TILT); OH.name = 'overhead';   // x right, y aft up the slope (0 at the front edge), z down toward the crew
  const ohUs = OHD.outline.map(p => p[0]), ohVs = OHD.outline.map(p => p[1]);
  const OU0 = Math.min(...ohUs), OU1 = Math.max(...ohUs), OV1 = Math.max(...ohVs), OW = OU1 - OU0;
  // the console is deep: its sides run up into the roof lining (the photographs: no daylight between it and the roof)
  { const sh = new THREE.Shape(OHD.outline.map(([u, v]) => new THREE.Vector2(u, v))); const geo = new THREE.ExtrudeGeometry(sh, { depth: 0.32, bevelEnabled: false }).translate(0, 0, -0.32);
    const ohArt = canvasTex(1024, Math.round(1024 * OV1 / OW)), X = u => (u - OU0) / OW * 1024, Y = v => (OV1 - v) / OV1 * ohArt.cv.height;
    ohArt.tex.repeat.set(1 / OW, 1 / OV1); ohArt.tex.offset.set(-OU0 / OW, 0);
    OH.add(new THREE.Mesh(geo, [new THREE.MeshLambertMaterial({ map: ohArt.tex, emissive: 0xffffff, emissiveMap: ohArt.tex, emissiveIntensity: 0.42 }), subM]));
    const c = ohArt.ctx; c.fillStyle = '#9aa092'; c.fillRect(0, 0, 1024, ohArt.cv.height);
    for (const p of OHD.panels) { c.fillStyle = '#151617'; c.fillRect(X(p.u0) + 2, Y(p.v1) + 2, X(p.u1) - X(p.u0) - 4, Y(p.v0) - Y(p.v1) - 4);
      c.fillStyle = '#5a5e60'; for (const [a, b] of [[p.u0 + 0.008, p.v0 + 0.008], [p.u1 - 0.008, p.v0 + 0.008], [p.u0 + 0.008, p.v1 - 0.008], [p.u1 - 0.008, p.v1 - 0.008]]) { c.beginPath(); c.arc(X(a), Y(b), 2.5, 0, TAU); c.fill(); } }
    // the fire emergency panel's yellow and black stripes and its legend
    { const p = OHD.panels.find(q => q.n === 7); c.save(); c.beginPath(); c.rect(X(p.u0) + 2, Y(p.v1) + 2, X(p.u1) - X(p.u0) - 4, Y(p.v0) - Y(p.v1) - 4); c.clip(); c.fillStyle = '#d8b020'; c.fillRect(X(p.u0), Y(p.v1), X(p.u1) - X(p.u0), Y(p.v0) - Y(p.v1));
      c.fillStyle = '#151617'; for (let x = X(p.u0) - 80; x < X(p.u1); x += 34) { c.beginPath(); c.moveTo(x, Y(p.v0)); c.lineTo(x + 17, Y(p.v0)); c.lineTo(x + 17 + 60, Y(p.v1)); c.lineTo(x + 60, Y(p.v1)); c.closePath(); c.fill(); }
      c.restore(); txt(c, 'FIRE EMERGENCY INSTRUCTIONS', X((p.u0 + p.u1) / 2), Y(p.v1) + 9, '#f0f0e8', 11); txt(c, 'GTC', X(0.28), Y((p.v0 + p.v1) / 2), '#f0f0e8', 16); }
    const lab = (t, u, v, s = 10, col = '#d8d6cc') => txt(c, t, X(u), Y(v), col, s);
    for (const p of OHD.panels) if (p.n !== 7) lab(p.name.toUpperCase().replace(' CONTROL PANEL', '').replace(' PANEL', ''), (p.u0 + p.u1) / 2, p.v1 - 0.012, 9, '#9a9d98');
    ['1', '2', '3', '4'].forEach((n, k) => { const it = OHD.items.find(i => i.id === 'start' + k); lab(n, it.uv[0], it.uv[1] + 0.03, 11); });
    lab('ENGINE START', -0.335, 0.012, 9); lab('AUTO', 0.0, 0.07, 9); lab('FEATHER', 0.0, 0.06, 8);
    lab('BATTERY', 0.296, 0.505, 9); lab('GTC START', -0.184, 0.86, 9); lab('BLEED AIR VALVE', -0.12, 0.81, 8);
    ['L EXT', 'L AUX', '1', '2', '3', '4', 'R AUX', 'R EXT'].forEach((t, k) => { const it = OHD.items.find(i => i.id === 'fq' + k); lab(t, it.uv[0], it.uv[1] + 0.036, 9); });
    lab('TOTAL', 0.0, 0.392, 9); lab('FUEL QUANTITY  LB x 1000', 0.0, 0.205, 9);
    for (let i = 0; i < 8; i++) { c.fillStyle = '#3a3e40'; c.fillRect(X(-0.4 + i * 0.1) - 6, Y(0.27) - 12, 12, 24); }   // boost pump switches
    for (let i = 0; i < 6; i++) { c.fillStyle = '#2a2c2e'; c.fillRect(X(-0.04 + i * 0.03) - 8, Y(0.055) - 22, 16, 44); }   // control boost switches
    ohArt.tex.needsUpdate = true; }
  const ohIt = id => OHD.items.find(i => i.id === id);
  const fireH = [0, 1, 2, 3].map(k => { const [u, v] = ohIt('fire' + k).uv, o = grp(OH, u, v, 0.0); box(0.075, 0.022, 0.02, redM, 0, 0, 0.045, o); box(0.012, 0.012, 0.04, metal, 0, 0, 0.02, o);
    hit('fire' + k, 0.09, 0.05, 0.06, u, v, 0.03, OH, 'FIRE HANDLE ' + (k + 1)); return o; });
  { const [u, v] = ohIt('fireGTC').uv; box(0.06, 0.02, 0.02, redM, u, v, 0.04, OH); }
  const fireLamps = [0, 1, 2, 3].map(k => { const [u, v] = ohIt('fire' + k).uv; return lamp(OH, 0.05, 0.016, u, v + 0.032, 0.003, 'FIRE', '#ff2010', '#300806', '#fff'); });
  const startB = [0, 1, 2, 3].map(k => { const [u, v] = ohIt('start' + k).uv; const b = cyl(0.018, 0.02, 0.022, knobM, u, v, 0.011, OH, Math.PI / 2, 0, 14); hit('start' + k, 0.045, 0.045, 0.04, u, v, 0.015, OH, 'ENGINE START ' + (k + 1)); return b; });
  { const [u, v] = ohIt('af').uv; toggle('af', OH, u, v, 'AUTOFEATHER ARM'); }
  { const [u, v] = ohIt('bat').uv; toggle('bat', OH, u, v, 'BATTERY'); }
  { const [u, v] = ohIt('gtc').uv; toggle('gtc', OH, u, v, 'GTC (APU)  START / STOP'); }
  { const [u, v] = ohIt('bleed').uv; toggle('bleed', OH, u, v, 'GTC BLEED AIR VALVE'); }
  const ohG = [];
  const ohGauge = (id, face, dyn) => { const it = ohIt(id), F = faceMesh(it.d / 2, 96, 24), o = F.mesh; o.position.set(it.uv[0], it.uv[1], 0.003); OH.add(o);
    const r = new THREE.Mesh(new THREE.RingGeometry(it.d / 2, it.d / 2 + 0.004, 24), ringM); r.position.copy(o.position); r.position.z = 0.002; OH.add(r);
    const W = F.f.W, bg = document.createElement('canvas'); bg.width = bg.height = W; face(bg.getContext('2d'), W); const G = { ...F.f, bg, dyn }; if (dyn) ohG.push(G); else paint(G, c => c.drawImage(bg, 0, 0)); return G; };
  const gtcMap = lin(0, -140, 110, 140), fqMap = lin(0, -135, 10, 135), totMap = lin(0, -140, 70, 140);
  ohGauge('gtcRpm', (c, W) => dialFace(c, W, { map: gtcMap, v0: 0, v1: 110, minor: 10, major: 50, bands: [[95, 105, '#2a8a3a']], labels: [[0, '0'], [50, '50'], [100, '100']], ls: 0.22, title: '% RPM', ty: 1.3, ts: 0.15 }), (c, W, S) => { needle(c, W / 2, gtcMap(S.gtc.N * 100), W * 0.4); hub(c, W / 2); });
  const TANK = [0.17, 0.08, 0.125, 0.125, 0.125, 0.125, 0.08, 0.17];   // share of the fuel by tank (INFERRED: KC-130R pylon, auxiliary and main tanks)
  for (let k = 0; k < 8; k++) ohGauge('fq' + k, (c, W) => dialFace(c, W, { map: fqMap, v0: 0, v1: 10, minor: 1, major: 2, labels: [[0, '0'], [2, '2'], [4, '4'], [6, '6'], [8, '8'], [10, '10']], ls: 0.2 }), (c, W, S) => { needle(c, W / 2, fqMap(S.fuel * 2.20462 * TANK[k] / 1000), W * 0.42); hub(c, W / 2); });
  ohGauge('fuel', (c, W) => dialFace(c, W, { map: totMap, v0: 0, v1: 70, minor: 5, major: 10, reds: [8], labels: [[0, '0'], [20, '20'], [40, '40'], [60, '60']], ls: 0.2, title: 'TOTAL|LB x1000', ty: 1.3, ts: 0.12 }), (c, W, S) => { needle(c, W / 2, totMap(S.fuel * 2.20462 / 1000), W * 0.42); hub(c, W / 2); });
  ohGauge('acFreq', (c, W) => dialFace(c, W, { map: lin(380, -60, 420, 60), v0: 380, v1: 420, minor: 5, major: 10, labels: [[380, '380'], [400, '400'], [420, '420']], ls: 0.16, title: 'CYCLES', ty: 1.25, ts: 0.15 }), (c, W, S) => { needle(c, W / 2, lin(380, -60, 420, 60)(S.eng.some(e => e.N > 0.9) || S.gtc.N > 0.95 ? 400 : 380), W * 0.42); hub(c, W / 2); });
  ohGauge('acVolt', (c, W) => dialFace(c, W, { map: lin(0, -60, 150, 60), v0: 0, v1: 150, minor: 10, major: 50, labels: [[0, '0'], [50, '50'], [100, '100'], [150, '150']], ls: 0.16, title: 'VOLTS AC', ty: 1.25, ts: 0.15 }), (c, W, S) => { needle(c, W / 2, lin(0, -60, 150, 60)(S.eng.some(e => e.N > 0.9) || S.gtc.N > 0.95 ? 115 : 0), W * 0.42); hub(c, W / 2); });
  ohGauge('cabRate', (c, W) => dialFace(c, W, { map: lin(-2, -170, 2, 170), v0: -2, v1: 2, minor: 0.5, major: 1, labels: [[0, '0'], [1, '1'], [2, '2'], [-1, '1'], [-2, '2']], ls: 0.18, title: 'CABIN|CLIMB', ty: 1.3, ts: 0.11 }), null);
  ohGauge('cabAltO', (c, W) => dialFace(c, W, { map: lin(0, -150, 50, 150), v0: 0, v1: 50, minor: 2.5, major: 10, labels: [[0, '0'], [10, '10'], [20, '20'], [30, '30'], [40, '40'], [50, '50']], ls: 0.17, title: 'CABIN ALT', ty: 1.3, ts: 0.12 }), null);

  // the checklist: a card clipped to the pilot's side wall, drawn from what the crew is doing (X.checklist)
  const ckT = canvasTex(320, 420); { const o = plane(0.2, 0.26, new THREE.MeshLambertMaterial({ map: ckT.tex, emissive: 0xffffff, emissiveMap: ckT.tex, emissiveIntensity: 0.45 }), -1.0, 0.36, -9.5); o.rotation.set(-Math.PI / 2 + 0.25, 0, 0.3); box(0.06, 0.012, 0.02, metal, -1.03, 0.37, -9.62); }   // clipped to the aft end of the pilot's side shelf
  let ckKey = '';
  function drawChecklist(C) {
    const key = JSON.stringify(C); if (key === ckKey) return; ckKey = key;
    const c = ckT.ctx; c.fillStyle = '#e8e2c8'; c.fillRect(0, 0, 320, 420); c.fillStyle = '#c8bf98'; c.fillRect(0, 0, 320, 44);
    txt(c, 'KC-130R CHECKLIST', 160, 14, '#222', 15); txt(c, (C && C.title) || 'CRUISE', 160, 33, '#7a1010', 15);
    (C && C.items || []).forEach(([t, done, val], i) => { const y = 64 + i * 26; c.fillStyle = '#333'; c.font = 'bold 13px ' + SANS; c.textAlign = 'left'; c.fillText(t, 10, y);
      c.textAlign = 'right'; c.fillStyle = done ? '#1a6a20' : '#888'; c.fillText(done ? (val || 'CHECK') : '. . . . .', 310, y); if (done) { c.strokeStyle = '#1a6a20'; c.lineWidth = 2; c.beginPath(); c.moveTo(6, y - 4); c.lineTo(9, y); c.lineTo(15, y - 10); c.stroke(); } });
    ckT.tex.needsUpdate = true;
  }
  drawChecklist(null);

  // ---------------------------------------------------------------- side shelves (fig. 1-8 pilot's, 1-9 copilot's)
  // outboard of each seat at arm-rest height, faces up and a little toward the seat; the pilot's carries the PARATROOP
  // panel at its forward inboard corner (jump signal, alarm bell, air deflectors) - and, a game liberty (the loadmaster
  // works them in the aircraft), the para door switches
  const shelf = (s, draw) => {
    const o = grp(g, s * 0.98, 0.3, -9.95, -Math.PI / 2, s * 0.12, 0);   // local x = airframe x, y forward, z up; tipped toward the seat
    const sh = new THREE.Shape([new THREE.Vector2(-0.3, -0.5), new THREE.Vector2(0.3, -0.5), new THREE.Vector2(0.3, 0.42), new THREE.Vector2(0.0, 0.5), new THREE.Vector2(-0.3, 0.5)]);
    const geo = new THREE.ExtrudeGeometry(sh, { depth: 0.04, bevelEnabled: false }).translate(0, 0, -0.04);
    const art = canvasTex(320, 534), X = x => (x + 0.3) / 0.6 * 320, Y = y => (0.5 - y) / 1.0 * 534;
    art.tex.repeat.set(1 / 0.6, 1); art.tex.offset.set(0.5, 0.5);
    o.add(new THREE.Mesh(geo, [new THREE.MeshLambertMaterial({ map: art.tex, emissive: 0xffffff, emissiveMap: art.tex, emissiveIntensity: 0.45 }), subM]));
    box(0.6, 0.98, 0.4, panelM, 0, 0, -0.24, o);   // the shelf's body down to the floor side wall
    const c = art.ctx; c.fillStyle = '#1b1d1e'; c.fillRect(0, 0, 320, 534); draw(c, X, Y, o, art); art.tex.needsUpdate = true; return o;
  };
  const knobs = (c, X, Y, pts) => { for (const [x, y, t] of pts) { c.fillStyle = '#0a0a0a'; c.beginPath(); c.arc(X(x), Y(y), 13, 0, TAU); c.fill(); c.strokeStyle = '#555'; c.lineWidth = 2; c.stroke(); if (t) txt(c, t, X(x), Y(y) + 22, '#cfcdc0', 9); } };
  let SC;
  shelf(-1, (c, X, Y, o) => {
    SC = o;   // PARATROOP panel (fig. 1-8 item 2) forward inboard, lighting controls aft, oxygen regulator
    c.fillStyle = '#202324'; c.fillRect(X(0.0), Y(0.48), X(0.29) - X(0.0), Y(0.12) - Y(0.48));
    txt(c, 'PARATROOP', X(0.145), Y(0.45), '#e0c040', 15); txt(c, 'JUMP SIGNAL', X(0.07), Y(0.4), '#d8d6cc', 9); txt(c, 'GREEN', X(0.07), Y(0.37), '#40e050', 9); txt(c, 'OFF', X(0.12), Y(0.33), '#d8d6cc', 9); txt(c, 'RED', X(0.07), Y(0.29), '#ff4030', 9);
    c.strokeStyle = '#d8b020'; c.lineWidth = 5; c.strokeRect(X(0.17), Y(0.41), X(0.27) - X(0.17), Y(0.33) - Y(0.41)); txt(c, 'ALARM BELL', X(0.22), Y(0.43), '#d8d6cc', 9);
    txt(c, 'AIR DEFLECTORS', X(0.22), Y(0.3), '#d8d6cc', 8); txt(c, 'PARA DOORS', X(0.145), Y(0.25), '#9a9d98', 9); txt(c, 'LEFT', X(0.07), Y(0.22), '#d8d6cc', 8); txt(c, 'RIGHT', X(0.22), Y(0.22), '#d8d6cc', 8); txt(c, '(LOADMASTER)', X(0.145), Y(0.14), '#7a7d78', 8);
    knobs(c, X, Y, [[-0.2, 0.25, 'FLT DECK DOME'], [-0.05, 0.25, ''], [-0.2, -0.05, 'RED FLOOD'], [-0.05, -0.05, 'WHITE FLOOD'], [0.12, -0.05, 'INSTRUMENT'], [0.12, 0.05, 'ENGINE INSTR']]);
    c.fillStyle = '#26292a'; c.fillRect(X(0.0), Y(-0.15), X(0.28) - X(0.0), Y(-0.38) - Y(-0.15)); txt(c, 'OXYGEN REGULATOR', X(0.14), Y(-0.17), '#d8d6cc', 9);
    c.fillStyle = '#26292a'; c.fillRect(X(-0.28), Y(-0.15), X(-0.04) - X(-0.28), Y(-0.38) - Y(-0.15)); txt(c, 'PUBLIC ADDRESS', X(-0.16), Y(-0.17), '#d8d6cc', 9);
  });
  toggle('jump', SC, 0.07 - 0.0, 0.33, 'JUMP LIGHTS', { three: true });
  const bell = cyl(0.014, 0.014, 0.012, M(0xd8a020), 0.22, 0.37, 0.006, SC, Math.PI / 2, 0, 12); hit('bell', 0.06, 0.06, 0.04, 0.22, 0.37, 0.015, SC, 'ALARM BELL  -  ABANDON: EVERYONE JUMPS');
  toggle('doorL', SC, 0.07, 0.19, 'LEFT PARA DOOR'); toggle('doorR', SC, 0.22, 0.19, 'RIGHT PARA DOOR');
  shelf(1, (c, X, Y, o) => {   // copilot's: paratroop panel, propeller controls (feather override buttons, governor switches), lighting
    c.fillStyle = '#202324'; c.fillRect(X(-0.29), Y(0.48), X(0.0) - X(-0.29), Y(0.2) - Y(0.48)); txt(c, 'PARATROOP', X(-0.145), Y(0.45), '#e0c040', 14);
    txt(c, 'PROPELLER FEATHER OVERRIDE', X(0.0), Y(0.14), '#d8d6cc', 9); for (let k = 0; k < 4; k++) { c.fillStyle = '#c03018'; c.beginPath(); c.arc(X(-0.2 + k * 0.13), Y(0.08), 11, 0, TAU); c.fill(); txt(c, String(k + 1), X(-0.2 + k * 0.13), Y(0.08), '#fff', 10); }
    txt(c, 'PROPELLER GOVERNOR CONTROL', X(0.0), Y(-0.02), '#d8d6cc', 9); for (let k = 0; k < 4; k++) { c.fillStyle = '#3a3e40'; c.fillRect(X(-0.2 + k * 0.13) - 6, Y(-0.07) - 14, 12, 28); }
    knobs(c, X, Y, [[0.15, -0.2, 'SIDE PANEL'], [-0.05, -0.2, 'INSTRUMENT'], [0.15, -0.38, 'RED FLOOD'], [-0.05, -0.38, 'OVERHEAD']]);
  });

  // ---------------------------------------------------------------- yokes, pedals, seats
  // control wheels (fig. 1-59): ram's-horn wheels on columns from the floor, a chart holder plate between the grips
  const SX = DECK.SEAT_X, yokes = [-SX, SX].map(x => {
    const col = grp(g, x, FLOOR + 0.02, -10.3);
    box(0.07, 0.82, 0.07, black, 0, 0.41, 0.06, col, 0.15); box(0.12, 0.08, 0.12, black, 0, 0.03, 0, col);
    const wheel = grp(col, 0, 0.82, 0.16);
    cyl(0.03, 0.03, 0.09, black, 0, 0, -0.03, wheel, Math.PI / 2);
    tube([V3(-0.17, 0.1, 0.02), V3(-0.18, 0.0, 0.02), V3(-0.13, -0.07, 0.02), V3(-0.04, -0.06, 0.02)], 0.017, black, wheel);
    tube([V3(0.17, 0.1, 0.02), V3(0.18, 0.0, 0.02), V3(0.13, -0.07, 0.02), V3(0.04, -0.06, 0.02)], 0.017, black, wheel);
    for (const s of [-1, 1]) cyl(0.021, 0.021, 0.1, M(0x2a2622), s * 0.175, 0.07, 0.02, wheel);   // grips
    box(0.11, 0.075, 0.006, M(0x55595c), 0, 0.03, 0.035, wheel);   // the let-down chart holder
    const em = canvasTex(64, 64); { const c = em.ctx; c.fillStyle = '#d8b020'; c.beginPath(); c.arc(32, 32, 30, 0, TAU); c.fill(); c.fillStyle = '#1a1a1a'; c.beginPath(); c.arc(32, 32, 24, 0, TAU); c.fill(); txt(c, 'C-130', 32, 36, '#c03018', 13); txt(c, 'LOCKHEED', 32, 20, '#d8d6cc', 8); em.tex.needsUpdate = true; }
    { const o = new THREE.Mesh(new THREE.CircleGeometry(0.03, 16), canvasMat(em, 0.5)); o.position.set(0, -0.045, 0.026); wheel.add(o); }
    return { col, wheel };
  });
  const PEDZ = -10.62, pedals = [-SX, SX].map(x => [-1, 1].map(s => { const p = grp(g, x + s * 0.12, FLOOR + 0.04, PEDZ); box(0.08, 0.22, 0.02, metal, 0, 0.12, 0, p, -0.35); box(0.03, 0.08, 0.2, black, 0, 0.03, 0.08, p); return p; }));
  // pilots' seats (fig. 1-86): tall back tapering to the head rest, arm rests, on floor rails
  for (const x of [-SX, SX]) {
    const z = DECK.SEAT_Z; for (const s of [-1, 1]) box(0.03, 0.03, 0.7, metal, x + s * 0.18, FLOOR + 0.015, z + 0.05);
    box(0.4, 0.3, 0.44, seatM, x, FLOOR + 0.2, z); box(0.48, 0.09, 0.48, seatM, x, FLOOR + 0.4, z); box(0.44, 0.07, 0.44, cushion, x, FLOOR + 0.47, z);
    const back = grp(g, x, FLOOR + 0.45, z + 0.24, 0.15);   // reclined aft
    const bs = new THREE.Shape([new THREE.Vector2(-0.25, 0), new THREE.Vector2(0.25, 0), new THREE.Vector2(0.14, 0.78), new THREE.Vector2(-0.14, 0.78)]);
    { const o = new THREE.Mesh(new THREE.ExtrudeGeometry(bs, { depth: 0.1, bevelEnabled: false }), seatM); back.add(o); const k = new THREE.Mesh(new THREE.ExtrudeGeometry(new THREE.Shape([new THREE.Vector2(-0.21, 0.04), new THREE.Vector2(0.21, 0.04), new THREE.Vector2(0.12, 0.7), new THREE.Vector2(-0.12, 0.7)]), { depth: 0.04, bevelEnabled: false }), cushion); k.position.z = -0.035; back.add(k); }
    box(0.22, 0.14, 0.08, cushion, 0, 0.9, 0.03, back);   // head rest
    for (const s of [-1, 1]) box(0.06, 0.06, 0.34, seatM, x + s * 0.27, FLOOR + 0.68, z - 0.04);   // arm rests
  }
  // flight engineer's seat (on the centre line behind the pilots, raised on its swivel pedestal) and the navigator's
  // station (behind the copilot, facing outboard: fig. 1-3, 1-5 text)
  const FE_Z = -9.05;
  cyl(0.09, 0.14, 0.35, metal, 0, FLOOR + 0.175, FE_Z, g, 0, 0, 12); box(0.46, 0.08, 0.46, seatM, 0, FLOOR + 0.6, FE_Z); box(0.42, 0.06, 0.42, cushion, 0, FLOOR + 0.66, FE_Z);
  { const back = grp(g, 0, FLOOR + 0.63, FE_Z + 0.22, 0.12); box(0.42, 0.6, 0.08, seatM, 0, 0.3, 0, back); box(0.2, 0.12, 0.07, cushion, 0, 0.68, 0, back); }
  const NAV = { x: 0.8, z: -8.45 };
  cyl(0.08, 0.12, 0.3, metal, NAV.x, FLOOR + 0.15, NAV.z, g, 0, 0, 12); box(0.44, 0.08, 0.44, seatM, NAV.x, FLOOR + 0.42, NAV.z); box(0.4, 0.06, 0.4, cushion, NAV.x, FLOOR + 0.48, NAV.z);
  box(0.08, 0.6, 0.42, seatM, NAV.x - 0.24, FLOOR + 0.82, NAV.z, g, 0, 0, 0.1);
  box(0.55, 0.04, 0.9, M(0x5a5e55), 1.42, FLOOR + 0.76, NAV.z);                         // navigator's table
  box(0.5, 0.7, 0.9, panelM, 1.45, FLOOR + 0.37, NAV.z);                                // his stowage cabinet (fig. 1-3 item 4)
  box(0.06, 0.62, 0.95, subM, 1.72, FLOOR + 1.15, NAV.z);                               // the instrument panel over the table
  // circuit breaker panels on the side walls behind the side shelves (fig. 1-6 / 1-7)
  const cb = canvasTex(256, 192); { const c = cb.ctx; c.fillStyle = '#26292a'; c.fillRect(0, 0, 256, 192); for (let r = 0; r < 9; r++) for (let k = 0; k < 14; k++) { c.fillStyle = '#d8d6cc'; c.beginPath(); c.arc(12 + k * 17.5, 22 + r * 19, 3.4, 0, TAU); c.fill(); } txt(c, 'ESS. DC BUS', 64, 8, '#d8d6cc', 9); txt(c, 'MAIN AC BUS', 192, 8, '#d8d6cc', 9); cb.tex.needsUpdate = true; }
  { const o = plane(0.62, 0.46, canvasMat(cb, 0.45), -1.84, FLOOR + 0.95, -8.55); o.rotation.y = Math.PI / 2 - 0.12; }
  { const o = plane(0.5, 0.42, canvasMat(cb, 0.45), 1.84, FLOOR + 0.95, -9.0); o.rotation.y = -Math.PI / 2 + 0.12; }
  // crew bunks (aft right, athwartships, upper and lower) and the galley (aft left, by the ladder)
  for (const y of [0.05, 0.8]) { box(1.4, 0.06, 0.66, seatM, 1.05, FLOOR + 0.3 + y, DECK.AFT - 0.36); box(1.36, 0.08, 0.6, M(0x5d6a52), 1.05, FLOOR + 0.37 + y, DECK.AFT - 0.36); }
  box(0.03, 1.5, 0.7, wallD, 0.33, FLOOR + 0.9, DECK.AFT - 0.36); box(1.4, 0.03, 0.7, wallD, 1.05, FLOOR + 1.62, DECK.AFT - 0.36);
  box(0.4, 0.95, 0.85, M(0x9aa096), -1.55, FLOOR + 0.48, -8.3); box(0.36, 0.02, 0.8, metal, -1.53, FLOOR + 0.96, -8.3);   // galley: hot cups, oven, water
  cyl(0.08, 0.08, 0.3, M(0x2a6a9a), -1.5, FLOOR + 1.12, -8.5); cyl(0.05, 0.05, 0.12, metal, -1.48, FLOOR + 1.03, -8.15);

  // ---------------------------------------------------------------- crew: copilot (right seat), flight engineer, navigator
  // the look-people / look-faces seated aircrew (interiors/crewfig.js, as the Huey's and the Tomcat's): sage flight suit,
  // ball cap under the headset (a 1980 transport crew in cruise: the 1966 USMC KC-130F photographs), real faces; origin
  // on the seat under the hips, turned from crewfig's +z to the seat's facing; the headset (c130model.js) fitted to the head
  const headsetM = M(0x1d1f1e);
  const crew = (arms, seed, x, y, z, yaw) => { const m = new THREE.Mesh(crewGeometry('pilot', 'seated', { arms, seed, detail: 'near' }), crewMaterial()); m.position.set(x, y, z); m.rotation.y = yaw; m.name = 'crew'; g.add(m);
    const hs = new THREE.Mesh(headsetGeometry(m.geometry), headsetM); hs.position.copy(m.position); hs.rotation.y = yaw; hs.name = 'headset'; g.add(hs); return m; };
  crew('controls', 3, SX, FLOOR + 0.505, DECK.SEAT_Z + 0.06, Math.PI);          // copilot, hands on the wheel
  crew('knees', 6, 0.0, FLOOR + 0.69, FE_Z + 0.04, Math.PI);                    // the flight engineer on his raised seat, hands on the knees in cruise (no table there: 'table' arms reached into the air)
  crew('table', 9, NAV.x, FLOOR + 0.51, NAV.z, Math.PI / 2);                    // the navigator facing outboard at his table
  box(0.012, 0.012, 0.16, M(0x2a62c8), NAV.x + 0.5, FLOOR + 0.81, NAV.z + 0.12, g, 0, 0.5 + Math.PI / 2);   // grease pencil on the chart
  // his chart, the APN-59 search radar scope (green P7 phosphor) and the APN-147 Doppler readout
  const chart = canvasTex(256, 192);
  { const c = chart.ctx; c.fillStyle = '#e4dcc4'; c.fillRect(0, 0, 256, 192); c.strokeStyle = '#b8c8d0'; c.lineWidth = 1;
    for (let i = 16; i < 256; i += 32) { c.beginPath(); c.moveTo(i, 0); c.lineTo(i, 192); c.stroke(); } for (let i = 16; i < 192; i += 32) { c.beginPath(); c.moveTo(0, i); c.lineTo(256, i); c.stroke(); }
    c.fillStyle = '#c9c294'; c.strokeStyle = '#6a6040'; c.lineWidth = 1.5;
    for (const [x, y, r] of [[70, 60, 22], [150, 110, 30], [205, 45, 16], [60, 150, 14]]) { c.beginPath(); for (let a = 0; a <= 12; a++) { const q = a / 12 * TAU, rr = r * (0.8 + 0.25 * Math.sin(q * 3 + x)); c.lineTo(x + Math.cos(q) * rr, y + Math.sin(q) * rr * 0.8); } c.closePath(); c.fill(); c.stroke(); }
    c.strokeStyle = '#1a1a1a'; c.lineWidth = 2; c.beginPath(); c.moveTo(10, 180); c.lineTo(150, 110); c.lineTo(250, 70); c.stroke();
    c.strokeStyle = '#c01810'; c.lineWidth = 2.5; c.beginPath(); c.arc(150, 110, 9, 0, TAU); c.stroke(); txt(c, 'DZ', 168, 98, '#c01810', 13);
    c.beginPath(); c.moveTo(118, 126); c.lineTo(126, 118); c.stroke(); txt(c, 'CARP', 112, 136, '#c01810', 11); txt(c, 'IP', 30, 168, '#1a1a1a', 11);
    txt(c, 'JUMP RUN 130 KIAS  800 FT AGL', 128, 182, '#2a62c8', 11); chart.tex.needsUpdate = true; }
  { const o = plane(0.42, 0.6, new THREE.MeshLambertMaterial({ map: chart.tex }), 1.4, FLOOR + 0.785, NAV.z); o.rotation.set(-Math.PI / 2, 0, Math.PI / 2); }
  const scope = canvasTex(128, 128), dop = canvasTex(160, 48);
  function txtPlate(t, x, y, z) { const tt = canvasTex(128, 24); txt(tt.ctx, t, 64, 12, '#cfcdc0', 16); tt.tex.needsUpdate = true; const o = plane(0.13, 0.025, canvasMat(tt, 0.5), x, y, z); o.rotation.y = -Math.PI / 2; o.material.transparent = true; }
  { const o = new THREE.Mesh(new THREE.CircleGeometry(0.1, 24), canvasMat(scope, 0.9)); o.position.set(1.676, FLOOR + 1.2, NAV.z - 0.15); o.rotation.y = -Math.PI / 2; g.add(o);
    cyl(0.115, 0.115, 0.03, ringM, 1.71, FLOOR + 1.2, NAV.z - 0.15, g, 0, Math.PI / 2, 20);
    const d = plane(0.2, 0.06, canvasMat(dop, 0.8), 1.686, FLOOR + 1.02, NAV.z + 0.22); d.rotation.y = -Math.PI / 2;
    txtPlate('RADAR', 1.686, FLOOR + 1.35, NAV.z - 0.15); txtPlate('DOPPLER', 1.686, FLOOR + 1.08, NAV.z + 0.22); }
  let navT = 0;
  function drawScope(t, S, X) {   // the radar sweep (one revolution in 4 s), the DZ painting as the sweep passes
    const c = t.ctx, tm = X.time || 0, R = 64; c.fillStyle = 'rgba(2,14,6,0.35)'; c.fillRect(0, 0, 128, 128);
    const swp = (tm / 4 % 1) * TAU; c.strokeStyle = '#3cff70'; c.lineWidth = 2; c.beginPath(); c.moveTo(R, R); c.lineTo(R + Math.sin(swp) * R, R - Math.cos(swp) * R); c.stroke();
    if (X.dz) { const a = X.dz.brg - S.heading, r = Math.min(0.92, X.dz.dist / 6000) * R; const da = ((swp - (-a)) % TAU + TAU) % TAU; if (da < 1.2) { c.fillStyle = `rgba(80,255,120,${1 - da / 1.2})`; c.beginPath(); c.arc(R + Math.sin(-a) * r, R - Math.cos(-a) * r, 5, 0, TAU); c.fill(); } }
    c.strokeStyle = 'rgba(80,255,120,0.25)'; c.lineWidth = 1; for (const rr of [0.33, 0.66, 1]) { c.beginPath(); c.arc(R, R, rr * R - 1, 0, TAU); c.stroke(); }
    t.tex.needsUpdate = true;
  }
  function drawNav(S, X) {
    drawScope(scope, S, X); drawScope(radScope, S, X);
    const gs = Math.hypot(S.vel.x, S.vel.z) * K_EQ * KT,   // real-equivalent knots, like the ASI and DME
      dr = Math.round(((S.track ? S.track() : S.heading) - S.heading + 3 * Math.PI) % TAU / D2R - 180);
    const d = dop.ctx; d.fillStyle = '#0c0d0e'; d.fillRect(0, 0, 160, 48); txt(d, `GS ${String(Math.round(gs)).padStart(3, '0')}`, 40, 24, '#ffb43a', 17);
    txt(d, `DA ${String(Math.abs(dr)).padStart(2, '0')}${dr < 0 ? 'L' : dr > 0 ? 'R' : ' '}`, 118, 24, '#ffb43a', 17); dop.tex.needsUpdate = true;
  }

  // hover marker
  const hovs = [0, 1].map(() => { const o = new THREE.LineSegments(new THREE.EdgesGeometry(new THREE.BoxGeometry(1, 1, 1)), new THREE.LineBasicMaterial({ color: 0xffd040, depthTest: false, transparent: true })); o.renderOrder = 9; o.visible = false; o.matrixAutoUpdate = false; g.add(o); return o; });

  // ---------------------------------------------------------------- gauge faces (the T.O.'s figures: fig. 1-20 engine stack,
  // fig. 1-76 / 1-77 flight instruments)
  // airspeed (3 ATI, "KNOTS" with 1-4 hundreds): 40-100 kt compressed, then 100 kt per 90 deg to 400
  const asiMap = v => v < 100 ? clamp(v - 40, 0, 60) / 60 * 50 : 50 + (v - 100) * 0.9;
  const asiFace = (c, W) => { dialFace(c, W, { map: asiMap, v0: 40, v1: 380, minor: 10, major: 50, labels: [[100, '1'], [200, '2'], [300, '3'], [380, '4']], ls: 0.24, lr: 0.55 }); const R = W / 2; txt(c, 'KNOTS', R, R * 1.32, '#cfcdc0', R * 0.13); txt(c, 'x100', R, R * 0.68, '#cfcdc0', R * 0.1); };
  const altFace = (c, W) => { const R = W / 2; faceBg(c, W); for (let i = 0; i < 50; i++) radial(c, R, i * 7.2, '#ecebe2', R * (i % 5 ? 0.82 : 0.72), R * 0.93, i % 5 ? R * 0.025 : R * 0.045); for (let i = 0; i < 10; i++) { const [x, y] = P2(R, R * 0.56, i * 36); txt(c, String(i), x, y, '#ecebe2', R * 0.22); } txt(c, 'ALT', R, R * 0.68, '#cfcdc0', R * 0.12); txt(c, 'FEET', R, R * 1.32, '#cfcdc0', R * 0.11); };
  const vsiMap = v => -90 + clamp(v, -6, 6) / 6 * 170;
  const vsiFace = (c, W) => dialFace(c, W, { map: vsiMap, v0: -6, v1: 6, minor: 0.5, major: 1, labels: [[0, '0'], [1, '1'], [2, '2'], [4, '4'], [6, '6'], [-1, '1'], [-2, '2'], [-4, '4'], [-6, '6']], ls: 0.15, title: 'CLIMB|1000 FT/MIN', ty: 0.7, ts: 0.1 });
  const raltMap = ft => ft < 500 ? ft / 500 * 180 : 180 + clamp((ft - 500) / 4500, 0, 1) * 150;
  const raltFace = (c, W) => dialFace(c, W, { map: raltMap, v0: 0, v1: 500, minor: 50, major: 100, labels: [[0, '0'], [100, '100'], [200, '200'], [300, '300'], [400, '400'], [500, '500']], ls: 0.13, title: 'RADAR ALT|FEET', ty: 1.3, ts: 0.1 });
  // engine stack (fig. 1-20): torque (in-lb x 1000), tachometer (% rpm with the vernier), TIT (deg C x 100), fuel flow
  // (pph x 1000), oil temperature, oil pressure (engine / gear box), oil quantity (US gal), oil cooler flap (% open)
  const tqMap = lin(-5, -150, 30, 150), titMap = lin(0, -150, 12, 150), rpmMap = lin(0, -150, 110, 150), ffMap = lin(0, -150, 3, 150);
  const otMap = lin(-50, -140, 150, 140), opMap = lin(0, -140, 100, 140), oqMap = lin(0, -130, 12, 130), ocMap = lin(0, -120, 100, 120);
  const tqFace = (c, W) => dialFace(c, W, { map: tqMap, v0: -5, v1: 30, minor: 1, major: 5, reds: [19.6], bands: [[0, 19.6, '#2a8a3a']], labels: [[0, '0'], [5, '5'], [10, '10'], [15, '15'], [20, '20'], [25, '25']], ls: 0.18, title: 'TORQUE|IN-LB x1000', ty: 1.3, ts: 0.1 });
  const titFace = (c, W) => dialFace(c, W, { map: titMap, v0: 0, v1: 12, minor: 0.5, major: 2, reds: [10.83], bands: [[2, 10.1, '#2a8a3a'], [10.1, 10.83, '#d8b020']], labels: [[0, '0'], [4, '4'], [8, '8'], [12, '12']], ls: 0.2, title: 'TEMP °C x100', ty: 1.3, ts: 0.13 });
  const rpmFace = (c, W) => { dialFace(c, W, { map: rpmMap, v0: 0, v1: 110, minor: 5, major: 20, reds: [106], bands: [[98, 102, '#2a8a3a']], labels: [[0, '0'], [40, '40'], [80, '80'], [100, '100']], ls: 0.18, title: 'PERCENT|RPM', ty: 1.3, ts: 0.11 }); const R = W / 2; c.strokeStyle = '#555'; c.lineWidth = 1; c.beginPath(); c.arc(R * 1.32, R * 0.68, R * 0.22, 0, TAU); c.stroke(); };
  const ffFace = (c, W) => dialFace(c, W, { map: ffMap, v0: 0, v1: 3, minor: 0.1, major: 0.5, labels: [[0, '0'], [1, '1'], [2, '2'], [3, '3']], ls: 0.2, title: 'FUEL FLOW|PPH x1000', ty: 1.3, ts: 0.1 });
  const otFace = (c, W) => dialFace(c, W, { map: otMap, v0: -50, v1: 150, minor: 10, major: 50, reds: [100], bands: [[60, 85, '#2a8a3a']], labels: [[0, '0'], [50, '50'], [100, '100'], [150, '150']], ls: 0.17, title: 'OIL °C', ty: 1.3, ts: 0.13 });
  const opFace = (c, W) => dialFace(c, W, { map: opMap, v0: 0, v1: 100, minor: 10, major: 50, bands: [[50, 60, '#2a8a3a']], labels: [[0, '0'], [50, '50'], [100, '100']], ls: 0.18, title: 'OIL PRESS|ENG  GEAR', ty: 1.3, ts: 0.1 });
  const oqFace = (c, W) => dialFace(c, W, { map: oqMap, v0: 0, v1: 12, minor: 1, major: 2, reds: [4], labels: [[0, '0'], [4, '4'], [8, '8'], [12, '12']], ls: 0.2, title: 'QUANTITY|U.S. GALS', ty: 1.3, ts: 0.1 });
  const ocFace = (c, W) => dialFace(c, W, { map: ocMap, v0: 0, v1: 100, minor: 10, major: 50, labels: [[0, 'CLOSED'], [50, '50'], [100, 'OPEN']], ls: 0.14, title: 'OIL COOLER|FLAP %', ty: 1.3, ts: 0.1 });
  const flapMap = lin(0, -120, 100, 120);
  const flapFace = (c, W) => dialFace(c, W, { map: flapMap, v0: 0, v1: 100, minor: 10, major: 50, labels: [[0, 'UP'], [50, '50'], [100, 'DN']], ls: 0.2, title: 'FLAPS %', ty: 1.3, ts: 0.14 });
  const hydMap = lin(0, -140, 4, 140), hydFace = t => (c, W) => dialFace(c, W, { map: hydMap, v0: 0, v1: 4, minor: 0.25, major: 1, bands: [[2.9, 3.2, '#2a8a3a']], labels: [[0, '0'], [1, '1'], [2, '2'], [3, '3'], [4, '4']], ls: 0.18, title: t + '|PSI x1000', ty: 1.3, ts: 0.11 });
  const accMap = lin(-2, -150, 4, 150), accFace = (c, W) => dialFace(c, W, { map: accMap, v0: -2, v1: 4, minor: 0.5, major: 1, reds: [3], labels: [[-2, '-2'], [0, '0'], [1, '1'], [2, '2'], [3, '3'], [4, '4']], ls: 0.17, title: 'ACCELERATION|G UNITS', ty: 1.3, ts: 0.1 });
  const compassDraw = (c, W, S) => { const R = W / 2, hdg = ((-S.heading / D2R) % 360 + 360) % 360; c.fillStyle = '#0c0d0e'; c.fillRect(0, 0, W, W); c.fillStyle = '#1a1a14'; c.fillRect(W * 0.1, W * 0.35, W * 0.8, W * 0.3);
    for (let d = -40; d <= 40; d += 5) { const v = Math.round((hdg + d) / 5) * 5, x = R + (v - hdg) * W * 0.012; if (x < W * 0.12 || x > W * 0.88) continue; c.fillStyle = '#ecebe2'; c.fillRect(x - 1, W * 0.37, 2, v % 10 ? 6 : 10); if (!(v % 30)) txt(c, ({ 0: 'N', 90: 'E', 180: 'S', 270: 'W' })[(v % 360 + 360) % 360] ?? String(((v % 360) + 360) % 360 / 10), x, W * 0.55, '#ecebe2', W * 0.14); }
    c.fillStyle = '#ffb000'; c.fillRect(R - 1, W * 0.33, 2, W * 0.34); };
  const tabDraw = (name, get) => (c, W, S) => { const R = W / 2; c.fillStyle = '#0c0d0e'; c.fillRect(0, 0, W, W); txt(c, name, R, W * 0.18, '#cfcdc0', W * 0.12); txt(c, 'TRIM TAB POS', R, W * 0.86, '#cfcdc0', W * 0.09);
    c.strokeStyle = '#ecebe2'; c.lineWidth = 2; c.beginPath(); c.moveTo(W * 0.15, R); c.lineTo(W * 0.85, R); c.stroke(); for (let i = -2; i <= 2; i++) { c.fillRect(R + i * W * 0.15 - 1, R - 6, 2, 12); }
    c.fillStyle = '#ffb000'; c.fillRect(R + clamp(get(S), -1, 1) * W * 0.3 - 4, R - 12, 8, 24); };
  function adiDraw(c, W, S) {
    const R = W / 2, att = S.attitude(), pitch = att.pitch, roll = att.roll;
    c.clearRect(0, 0, W, W); c.save(); c.beginPath(); c.arc(R, R, R * 0.97, 0, TAU); c.clip();
    c.translate(R, R); c.rotate(-roll); const k = R * 2.2, py = pitch * k;
    c.fillStyle = '#9a9a92'; c.fillRect(-W, -W * 2 + py, W * 2, W * 2); c.fillStyle = '#2a2a2a'; c.fillRect(-W, py, W * 2, W * 2);   // the period ADI: grey sky over black ground
    c.strokeStyle = '#f2f2ea'; c.lineWidth = R * 0.03; c.beginPath(); c.moveTo(-W, py); c.lineTo(W, py); c.stroke();
    for (const d of [-20, -10, -5, 5, 10, 20]) { const y = py - d * D2R * k, w = (Math.abs(d) % 10 ? 0.15 : 0.3) * R; c.strokeStyle = d > 0 ? '#1a1a1a' : '#f2f2ea'; c.lineWidth = R * 0.02; c.beginPath(); c.moveTo(-w, y); c.lineTo(w, y); c.stroke(); if (!(Math.abs(d) % 10)) { txt(c, String(Math.abs(d)), -w - R * 0.12, y, d > 0 ? '#1a1a1a' : '#f2f2ea', R * 0.12); } }
    txt(c, 'CLIMB', 0, py - R * 0.55, '#1a1a1a', R * 0.12); txt(c, 'DIVE', 0, py + R * 0.55, '#f2f2ea', R * 0.12);
    c.restore();
    for (const a of [-60, -30, -20, -10, 0, 10, 20, 30, 60]) radial(c, R, a, '#f2f2ea', R * 0.84, R * 0.95, R * (a ? 0.025 : 0.05));
    needle(c, R, -roll / D2R, R * 0.92, '#ffffff', R * 0.08, -0.82);
    c.strokeStyle = '#ffb000'; c.lineWidth = R * 0.06; c.beginPath(); c.moveTo(R * 0.35, R); c.lineTo(R * 0.78, R); c.lineTo(R * 0.86, R * 1.1); c.moveTo(R * 1.65, R); c.lineTo(R * 1.22, R); c.lineTo(R * 1.14, R * 1.1); c.stroke();
    c.fillStyle = '#ffb000'; c.beginPath(); c.arc(R, R, R * 0.04, 0, TAU); c.fill();
    // the slip ball under the sphere (the E's ADI carries it; the panel has no separate turn and slip)
    c.fillStyle = '#d8d0a0'; c.beginPath(); c.ellipse(R, R * 1.78, R * 0.34, R * 0.08, 0, 0, TAU); c.fill(); c.fillStyle = '#111'; c.beginPath(); c.arc(R + clamp(-S.ny * 2.5, -0.26, 0.26) * R, R * 1.78, R * 0.065, 0, TAU); c.fill();
    c.strokeStyle = '#333'; c.lineWidth = R * 0.05; c.beginPath(); c.arc(R, R, R * 0.97, 0, TAU); c.stroke();
  }
  const card = (c, R, hdg) => { c.save(); c.translate(R, R); c.rotate(-hdg * D2R);
    for (let d = 0; d < 360; d += 5) { const a = d * D2R, r0 = R * (d % 30 ? 0.8 : 0.72); c.strokeStyle = '#ecebe2'; c.lineWidth = d % 10 ? 1 : 2; c.beginPath(); c.moveTo(Math.sin(a) * r0, -Math.cos(a) * r0); c.lineTo(Math.sin(a) * R * 0.9, -Math.cos(a) * R * 0.9); c.stroke(); }
    for (let d = 0; d < 360; d += 30) { c.save(); c.rotate(d * D2R); txt(c, { 0: 'N', 90: 'E', 180: 'S', 270: 'W' }[d] ?? String(d / 10), 0, -R * 0.6, '#ecebe2', R * 0.14); c.restore(); }
    c.restore(); };
  const hdgOf = S => ((-S.heading / D2R) % 360 + 360) % 360, brgOf = X => X.dz ? ((-X.dz.brg / D2R) % 360 + 360) % 360 : null;
  function hsiDraw(c, W, S, G, X) {
    const R = W / 2, hdg = hdgOf(S); faceBg(c, W); card(c, R, hdg);
    const b = brgOf(X); if (b !== null) { c.save(); c.translate(R, R); c.rotate((b - hdg) * D2R); c.fillStyle = '#ffcc33'; c.fillRect(-R * 0.025, -R * 0.55, R * 0.05, R * 1.1); c.beginPath(); c.moveTo(0, -R * 0.68); c.lineTo(-R * 0.08, -R * 0.52); c.lineTo(R * 0.08, -R * 0.52); c.fill(); c.restore(); }
    c.fillStyle = '#ffb000'; c.beginPath(); c.moveTo(R, R * 0.04); c.lineTo(R - R * 0.06, R * 0.16); c.lineTo(R + R * 0.06, R * 0.16); c.fill();   // lubber
    c.strokeStyle = '#ffb000'; c.lineWidth = R * 0.04; c.beginPath(); c.moveTo(R, R * 0.8); c.lineTo(R, R * 1.25); c.moveTo(R * 0.8, R * 1.05); c.lineTo(R * 1.2, R * 1.05); c.stroke();
    c.fillStyle = '#000'; c.fillRect(R * 0.08, R * 0.08, R * 0.5, R * 0.22); txt(c, X.dz ? (X.dz.dist / 1852 * 2).toFixed(1) : '---', R * 0.33, R * 0.19, '#ff9a30', R * 0.15);   // DME, real-equivalent nm (world distance x2)
    txt(c, 'MILES', R * 0.33, R * 0.36, '#9a9d98', R * 0.09);
    c.fillStyle = '#000'; c.fillRect(R * 1.42, R * 0.08, R * 0.5, R * 0.22); txt(c, String(Math.round(b ?? hdg)).padStart(3, '0'), R * 1.67, R * 0.19, '#ecebe2', R * 0.15); txt(c, 'COURSE', R * 1.67, R * 0.36, '#9a9d98', R * 0.09);
  }
  function rmiDraw(c, W, S, G, X) {   // radio magnetic / bearing-distance-heading: the card, a bearing needle to the DZ beacon
    const R = W / 2, hdg = hdgOf(S); faceBg(c, W); card(c, R, hdg);
    const b = brgOf(X); if (b !== null) { needle(c, R, b - hdg, R * 0.85, '#ffcc33', R * 0.06, 0.85); needle(c, R, b - hdg + 8, R * 0.7, '#e8e8e0', R * 0.04, 0.7); }
    c.fillStyle = '#ffb000'; c.beginPath(); c.moveTo(R, R * 0.04); c.lineTo(R - R * 0.06, R * 0.16); c.lineTo(R + R * 0.06, R * 0.16); c.fill(); hub(c, R, 0.08);
    if (G.key.startsWith('bdhi')) { c.fillStyle = '#000'; c.fillRect(R * 0.66, R * 1.22, R * 0.68, R * 0.24); txt(c, X.dz ? (X.dz.dist / 1852 * 2).toFixed(1) : '---', R, R * 1.34, '#ff9a30', R * 0.16); txt(c, 'NAUTICAL MILES', R, R * 1.6, '#9a9d98', R * 0.08); }
  }
  function altDraw(c, W, S, G) { const R = W / 2; c.drawImage(G.bg, 0, 0); const ft = S.pos.y * FT; needle(c, R, (ft % 1000) / 1000 * 360, R * 0.85, '#f2f2ea', R * 0.08); needle(c, R, (ft % 10000) / 10000 * 360, R * 0.55, '#f2f2ea', R * 0.13); c.fillStyle = '#000'; c.fillRect(R * 1.1, R * 0.88, R * 0.6, R * 0.24); txt(c, String(Math.round(ft / 10) * 10).padStart(5, ' '), R * 1.4, R, '#ecebe2', R * 0.17); hub(c, R); }
  function asiDraw(c, W, S, G) { const R = W / 2; c.drawImage(G.bg, 0, 0); const v = S.kias; radial(c, R, asiMap(250), '#e8281a', R * 0.7, R * 0.96, R * 0.05); needle(c, R, asiMap(Math.max(0, v)), R * 0.85); hub(c, R); }
  function vsiDraw(c, W, S, G) { const R = W / 2; c.drawImage(G.bg, 0, 0); needle(c, R, vsiMap(S.vel.y * 196.85 / 1000), R * 0.85); hub(c, R); }
  function raltDraw(c, W, S, G, X) { const R = W / 2; c.drawImage(G.bg, 0, 0); const ft = (X.agl ?? 9999) * FT; needle(c, R, raltMap(Math.min(5000, Math.max(0, ft))), R * 0.85); if (ft > 5000) { c.fillStyle = '#d82a18'; c.fillRect(R * 0.7, R * 1.35, R * 0.6, R * 0.2); txt(c, 'OFF', R, R * 1.45, '#fff', R * 0.14); } hub(c, R); }
  function clkDraw(c, W, S, G, X) { const R = W / 2; faceBg(c, W); for (let i = 0; i < 12; i++) radial(c, R, i * 30, '#ecebe2', R * 0.75, R * 0.92, R * 0.05); for (let i = 1; i <= 12; i++) { const [x, y] = P2(R, R * 0.58, i * 30); txt(c, String(i), x, y, '#ecebe2', R * 0.17); } const t = (X.time || 0) + 13 * 3600 + 22 * 60; needle(c, R, (t / 3600 % 12) * 30, R * 0.5, '#f2f2ea', R * 0.1); needle(c, R, (t / 60 % 60) * 6, R * 0.8, '#f2f2ea', R * 0.07); needle(c, R, (t % 60) * 6, R * 0.85, '#ffb000', R * 0.03); hub(c, R); }
  const engDraw = (map, get) => (c, W, S, G) => { const R = W / 2; c.drawImage(G.bg, 0, 0); needle(c, R, map(get(S.eng[G.k], G.k)), R * 0.82); hub(c, R); };
  const oilT = (e, k) => { e.oilT = (e.oilT ?? (e.run ? 75 : 20)) + ((e.run ? 70 + 10 * (e.shp / 4591) + (e.oilHot || 0) : 20) - (e.oilT ?? 20)) * 0.01; return e.oilT; };   // (ngc/look-damage: + oilHot, c130damage.js)   // 60-85 C (OPS)
  function flapDraw(c, W, S, G) { const R = W / 2; c.drawImage(G.bg, 0, 0); needle(c, R, flapMap(S.flap * 100), R * 0.82); hub(c, R); }
  const hydLive = S => S.eng.some(e => e.N > 0.5);
  const hydDraw = (v, t) => (c, W, S, G) => { const R = W / 2; c.drawImage(G.bg, 0, 0); needle(c, R, hydMap(S.hydGauge ? S.hydGauge[t] ?? v : hydLive(S) ? v : 0.2), R * 0.82); hub(c, R); };   // (ngc/look-damage: S.hydGauge = the damage model's pressures)
  function accDraw(c, W, S, G) { const R = W / 2; c.drawImage(G.bg, 0, 0); needle(c, R, accMap(S.nz), R * 0.82); needle(c, R, accMap(S.nzMax ?? 1), R * 0.6, '#ffb000', R * 0.04); hub(c, R); }
  const staticFace = face => face;   // drawn once
  gauge('asi', 192, asiFace, asiDraw); gauge('adi', 256, null, adiDraw); gauge('alt', 192, altFace, altDraw); gauge('hsi', 256, null, hsiDraw);
  gauge('vsi', 160, vsiFace, vsiDraw); gauge('ralt', 160, raltFace, raltDraw); gauge('clk', 128, null, clkDraw); gauge('acc', 128, accFace, accDraw);
  gauge('rmi', 160, null, rmiDraw); gauge('bdhi', 160, null, rmiDraw); gauge('compass', 128, null, compassDraw);
  gauge('tabE', 96, null, tabDraw('ELEVATOR', S => S.trim)); gauge('tabA', 96, null, tabDraw('AILERON', () => 0)); gauge('tabR', 96, null, tabDraw('RUDDER', () => 0));
  gauge('asi2', 192, asiFace, asiDraw); gauge('adi2', 256, null, adiDraw); gauge('alt2', 192, altFace, altDraw); gauge('vsi2', 160, vsiFace, vsiDraw); gauge('hsi2', 256, null, hsiDraw);
  gauge('rmi2', 160, null, rmiDraw); gauge('bdhi2', 160, null, rmiDraw); gauge('clk2', 128, null, clkDraw); gauge('flap', 128, flapFace, flapDraw);
  gauge('cabAlt', 128, staticFace((c, W) => dialFace(c, W, { map: lin(0, -150, 50, 150), v0: 0, v1: 50, minor: 2.5, major: 10, labels: [[0, '0'], [10, '10'], [20, '20'], [30, '30'], [40, '40']], ls: 0.17, title: 'CABIN ALT|x1000 FT', ty: 1.3, ts: 0.11 })), null);
  gauge('fat', 112, staticFace((c, W) => { dialFace(c, W, { map: lin(-60, -140, 50, 140), v0: -60, v1: 50, minor: 5, major: 20, labels: [[-40, '-40'], [-20, '-20'], [0, '0'], [20, '20'], [40, '40']], ls: 0.17, title: 'FREE AIR|°C', ty: 1.3, ts: 0.11 }); needle(c, W / 2, lin(-60, -140, 50, 140)(18), W * 0.4); hub(c, W / 2); }), null);
  gauge('lox', 112, staticFace((c, W) => { dialFace(c, W, { map: lin(0, -120, 25, 120), v0: 0, v1: 25, minor: 1, major: 5, labels: [[0, '0'], [5, '5'], [10, '10'], [15, '15'], [20, '20'], [25, '25']], ls: 0.16, title: 'LIQUID OXYGEN|LITERS', ty: 1.3, ts: 0.1 }); needle(c, W / 2, lin(0, -120, 25, 120)(22), W * 0.4); hub(c, W / 2); }), null);
  [['BRAKES', 3.0], ['AUX', 3.0], ['UTILITY', 3.05], ['BOOSTER', 3.05], ['RUDDER', 1.3], ['EMER BRK', 3.0], ['RUDDER', 1.3]].forEach(([t, v], i) => gauge('hyd' + i, 96, hydFace(t), hydDraw(v, t)));
  for (let k = 0; k < 4; k++) {
    gauge('tq' + k, 112, tqFace, engDraw(tqMap, e => Math.max(-2, e.torque) / 1000)).k = k;
    gauge('rpm' + k, 112, rpmFace, engDraw(rpmMap, e => e.N * 100)).k = k;
    gauge('tit' + k, 112, titFace, engDraw(titMap, e => e.tit / 100)).k = k;
    gauge('ff' + k, 112, ffFace, engDraw(ffMap, e => e.ff / 1000)).k = k;
    gauge('oilT' + k, 96, otFace, engDraw(otMap, oilT)).k = k;
    gauge('oilP' + k, 96, opFace, engDraw(opMap, e => 55 * Math.min(1, e.N / 0.35) * (e.N > 0.05 ? 1 : 0) * (e.oilK ?? 1))).k = k;   // 50-60 psi (OPS); (ngc/look-damage: x oilK)
    gauge('oilQ' + k, 96, oqFace, engDraw(oqMap, e => 10 * (e.oilQf ?? 1))).k = k; gauge('ocf' + k, 96, ocFace, null);   // (ngc/look-damage: the quantity reads the model)
  }
  for (const G of statics) paint(G, c => { if (G.bg) c.drawImage(G.bg, 0, 0); if (G.key.startsWith('oilQ')) { needle(c, G.W / 2, oqMap(10), G.W * 0.41); hub(c, G.W / 2); } if (G.key.startsWith('ocf')) { needle(c, G.W / 2, ocMap(35), G.W * 0.41); hub(c, G.W / 2); } });
  for (const G of gauges) paint(G, c => { if (G.bg) c.drawImage(G.bg, 0, 0); });
  GA.tex.needsUpdate = true;

  // ---------------------------------------------------------------- one draw per material for everything that does not move
  // (renderkit/merge.js; the levers, wheels, pedals, switches, gauges, lamps and hit boxes stay live)
  for (const h of hits) h.userData.noMerge = true;
  const mergeRec = mergeStatic(root, { movers: [...yokes.flatMap(y => [y.col, y.wheel]), ...pedals.flat(), ...throttles, ...condLevers, flapPiv, gearPiv, ...fireH, ...startB, ...Object.values(sw)], name: 'c130deck', classes: [] });

  // ---------------------------------------------------------------- per-frame
  let rr = 0, ohRR = 0, fc = 0, apWas = false, tabLast = NaN;
  const big = gauges.filter(G => !G.atlas), small = gauges.filter(G => G.atlas); big.forEach((G, i) => G.ph = i);
  const condName = { run: 'RUN', stop: 'GND STOP', airstart: 'AIR START', feather: 'FEATHER' };
  const COND_POS = { airstart: 0, run: 1, stop: 2, feather: 3 };   // forward to aft (T.O. 1C-130B-1 p. 1-25)
  return {
    group: root, hitBoxes: hits.filter(h => !h.userData.noClick), canvases: () => [GA.cv, LA.cv, ...gauges.filter(G => !G.atlas).map(G => G.cv)], mergeRec,
    labelOf(id, S, X = {}) {
      const k = +id.slice(-1);
      if (id.startsWith('cond')) { const e = S.eng[k]; return `CONDITION LEVER ${k + 1}  -  ${condName[e.cond]}  -  CLICK: ${e.cond === 'run' ? 'FEATHER' : e.cond === 'feather' ? 'AIR START' : 'RUN'}  ·  RIGHT CLICK: GND STOP`; }
      if (id.startsWith('fire')) return `ENGINE ${k + 1} FIRE HANDLE  -  PULL: FUEL OFF, FEATHER, AGENT`;
      if (id.startsWith('start')) return `ENGINE ${k + 1} START  (CONDITION LEVER AT RUN)`;
      return {
        bat: `BATTERY  -  ${S.battery ? 'ON' : 'OFF'}`, gtc: `GTC  -  ${S.gtc.cmd ? (S.gtc.N > 0.95 ? 'ON SPEED' : 'STARTING ' + Math.round(S.gtc.N * 100) + ' %') : 'OFF'}`, bleed: `GTC BLEED AIR  -  ${S.bleedValve ? 'OPEN' : 'CLOSED'}`,
        gear: `LANDING GEAR  -  ${S.gearCmd ? 'DOWN' : 'UP'}  (G)`, flap: `FLAP LEVER  -  ${Math.round(S.flapSel * 100)} %  (CLICK STEPS 0 / 50 / 100)`, mc: 'MASTER CAUTION  -  RESET',
        ap: `AUTOPILOT  -  ${X.ap ? 'ENGAGED' : 'OFF'}  (H)`, apAlt: 'ALTITUDE HOLD (WITH THE AUTOPILOT)', af: `AUTOFEATHER  -  ${S.autoFeatherArm ? 'ARMED' : 'OFF'}`,
        jump: `JUMP LIGHTS  -  ${(X.jumpLight || 'off').toUpperCase()}  (CLICK: OFF / RED / GREEN · F = GREEN)`, bell: 'ALARM BELL  -  BAIL OUT: THE STICK GOES NOW',
        doorL: `LEFT PARA DOOR  -  ${S.doorCmd[0] ? 'OPEN' : 'CLOSED'}  (LIMIT 185 KIAS)`, doorR: `RIGHT PARA DOOR  -  ${S.doorCmd[1] ? 'OPEN' : 'CLOSED'}  (LIMIT 185 KIAS)`,
        ramp: `RAMP & CARGO DOOR  -  ${S.rampCmd ? 'OPEN' : 'CLOSED'}  (ADS PANEL, LIMIT 150 KIAS)`,
      }[id] || id;
    },
    update(S, X, dt, hover) {
      if (!g.visible) return;
      // levers, yokes, pedals: each moves the way its input does (throttle forward = more power, condition levers forward =
      // AIR START / RUN, flap lever aft = flaps down, column aft = nose up, wheel right = right roll, right pedal forward)
      for (let k = 0; k < 4; k++) {
        throttles[k].rotation.x = 0.5 - (S.eng[k].lever / 90) * 1.0;     // 0 max reverse (aft) .. 90 take-off (forward)
        condLevers[k].rotation.x = -0.36 + COND_POS[S.eng[k].cond] * 0.22;
        fireH[k].position.z = (S.eng[k].firePulled ? 0.05 : 0);
        setLamp(fireLamps[k], S.eng[k].fire && S.eng[k].fire !== 'out'); setLamp(ovht[k], S.eng[k].fire && S.eng[k].fire !== 'out');
        startB[k].position.z = S.eng[k].starter ? 0.004 : 0.011;
      }
      flapPiv.rotation.x = -0.4 + S.flapSel * 0.8;
      gearPiv.rotation.x = 0; gearPiv.position.y = items.gear.y + (S.gearCmd ? -0.03 : 0.04);
      const c = X.ctl || { pitch: 0, roll: 0, yaw: 0 };
      for (const y of yokes) { y.col.rotation.x = clamp(c.pitch || 0, -1, 1) * 0.16; y.wheel.rotation.z = -clamp(c.roll || 0, -1, 1) * 1.1; }
      for (const pr of pedals) { pr[0].position.z = PEDZ + clamp(c.yaw || 0, -1, 1) * 0.06; pr[1].position.z = PEDZ - clamp(c.yaw || 0, -1, 1) * 0.06; }
      setToggle('bat', S.battery ? 1 : -1); setToggle('gtc', S.gtc.cmd ? 1 : -1); setToggle('bleed', S.bleedValve ? 1 : -1);
      fc++; const atlasUp = fc % 3 === 0;   // the atlas goes to the GPU at a third of the frame rate, with a third of its faces redrawn
      if (atlasUp) for (let i = 0; i < 4 && ohG.length; i++) { const G = ohG[(ohRR++) % ohG.length]; paint(G, c => { c.drawImage(G.bg, 0, 0); G.dyn(c, G.W, S); }); }
      drawChecklist(X.checklist);
      navT += dt; if (navT > 0.1) { navT = 0; drawNav(S, X); }
      setToggle('ap', X.ap ? 1 : -1); setToggle('apAlt', X.ap ? 1 : -1); setToggle('af', S.autoFeatherArm ? 1 : -1);
      setToggle('jump', X.jumpSwitch === 'green' ? 1 : X.jumpSwitch === 'red' ? -1 : 0);
      setToggle('doorL', S.doorCmd[0] ? 1 : -1); setToggle('doorR', S.doorCmd[1] ? 1 : -1); setToggle('ramp', S.rampCmd ? 1 : -1);
      // lamps
      const C = X.cautions || {}, blink = ((X.time || 0) % 0.5) < 0.3;
      for (const [k, l] of cautL) setLamp(l, C[k]);
      const anyC = Object.values(C).some(Boolean) && !X.mcReset;
      setLamp(mcL, anyC && blink); setLamp(mcR, anyC && blink);
      setLamp(jrL, X.jumpLight === 'red'); setLamp(jgL, X.jumpLight === 'green' && blink); setLamp(apL, X.ap);
      setLamp(L.apOff, !X.ap && apWas && blink); if (X.ap) apWas = true;
      setLamp(L.door, S.door.some(d => d > 0.02) || S.ramp > 0.02); setLamp(L.fire, S.eng.some(e => e.fire && e.fire !== 'out'));
      setLamp(L.lowAlt, X.agl !== undefined && X.agl * FT < 200 && !S.onGround && S.gear < 0.99);
      setLamp(L.oil, S.eng.some(e => (e.oilQf ?? 1) < 0.4)); setLamp(L.propOil, !!(S.dm && S.dm.prop.some(p => p < 0.3)));   // (ngc/look-damage: low engine / prop oil quantity)
      const down = S.gear > 0.99, up = S.gear < 0.01;
      for (const gl of greens) setLamp(gl, down); setLamp(gearRed, !down && !up);
      // trim tab indicator on the pedestal
      if (S.trim !== tabLast) { tabLast = S.trim; const t = tabInd.ctx; t.fillStyle = '#0c0d0e'; t.fillRect(0, 0, 128, 128); t.strokeStyle = '#ecebe2'; t.lineWidth = 3; t.beginPath(); t.moveTo(20, 64); t.lineTo(108, 64); t.stroke(); txt(t, 'NOSE DN', 64, 18, '#cfcdc0', 14); txt(t, 'NOSE UP', 64, 112, '#cfcdc0', 14); t.fillStyle = '#ffb000'; t.fillRect(56, 64 + S.trim * 40 - 6, 16, 12); tabInd.tex.needsUpdate = true; }
      // a sixth of the live gauges per frame
      for (const G of big) if ((fc + G.ph) % 2 === 0) paint(G, c => G.dyn(c, G.W, S, G, X));
      if (atlasUp) { const n = Math.ceil(small.length / 3); for (let i = 0; i < n; i++) { const G = small[(rr + i) % small.length]; paint(G, c => G.dyn(c, G.W, S, G, X)); } rr = (rr + n) % small.length; GA.tex.needsUpdate = true; }
      // hover frame
      const hb = hover ? hitsOf[hover] || [] : [];
      for (let i = 0; i < hovs.length; i++) {
        const o = hovs[i], h = hb[i]; o.visible = !!h; if (!h) continue;
        h.updateWorldMatrix(true, false); o.matrix.copy(h.matrixWorld); const [w, hh, d] = h.userData.size; o.matrix.scale(_v.set(w, hh, d));
        g.updateWorldMatrix(true, false); o.matrix.premultiply(_mInv.copy(g.matrixWorld).invert());
      }
    },
  };
}
