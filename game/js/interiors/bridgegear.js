// BRIDGE GEAR (ngc/look-carrier): the ALBATROSS's navigation bridge and Primary Flight Control as on USS Midway in
// 1980 - what the plain bulkhead-and-furniture geometry of shipgeo.js cannot carry: the instrument faces (canvas,
// drawn from the period instruments' real scales, live while you are up there), the four engine order telegraph
// handles of the lee helm (they move with the speed order), the false deckhead with its cableways, the fire main, the
// light boxes and the bulkhead fans, and the Pri-Fly sill console and status board.
//
// Sources (docs/ngc1980/reference/carrier/SOURCES.md): the bridge from the conning position (CC BY-SA "USS Midway
// Bridge", 2013) and on the CPO tour (PD 120827-N-KD852-192); Pri-Fly (PD 120827-N-KD852-179). Museum fit (1992) is
// later than 1980: the faces here are the 1970s analogue set (no CRT plots, no GPS) and the differences are in
// docs/ngc1980/findings/look-carrier.md (cockpit configuration table).
//
// Frames: tower frame (TX 10.5, deck 8, TZ 6) as shipint.js; everything is built in the ship frame.
//   bridgeStatic(g)            -> adds the static parts to a world-kit Geo (shipgeo.js buildShipGeo calls it)
//   createBridgeLive(INT)      -> { group, eot: [4 handles], update(u, dt, t, S) } ; S = the sky carrier's helm state or null
import * as THREE from 'three';
import { col } from '../world/kit.js';

const TX = 10.5, TZ = 6, DK = 8, FL = 9.1;   // the bridge deck (tower frame)
const X = x => TX + x, Y = y => DK + y, Z = z => TZ + z;
export const BRIDGE_DECKHEAD = 2.65;          // the false deckhead above the bridge deck (m)
export const PRIFLY_FL = 13.3;
const HATCH = [1.55, 2.45, 2.95, 3.9];        // the ladder trunk up to the roof hatch (shipint hatchR, with a margin)

// ------------------------------------------------------------------ static: deckhead, cableways, fire main, lights, fans
export function bridgeStatic(g) {
  const C = h => col(h), y = Y(FL + BRIDGE_DECKHEAD), x0 = X(-2.35), x1 = X(2.35), z0 = Z(-5.85), z1 = Z(3.85);
  const HEAD = C(0x7d8c92), CABLE = C(0x3c4044), CABLE2 = C(0x5f6a70), RED = C(0xb02a20), LAMP = C(0xf4f2e6), FAN = C(0x6a7276);
  // the deckhead plate, facing down, with the trunk round the hatch ladder left open
  const [hx0, hx1, hz0, hz1] = [X(HATCH[0]), X(HATCH[1]), Z(HATCH[2]), Z(HATCH[3])];
  const plate = (a, b, c, d) => { if (b - a > 0.01 && d - c > 0.01) g.quad([a, y, d], [a, y, c], [b, y, c], [b, y, d], HEAD); };
  plate(x0, hx0, z0, z1); plate(hx1, x1, z0, z1); plate(hx0, hx1, z0, hz0); plate(hx0, hx1, hz1, z1);
  for (const [a, b] of [[x0, hx0], [hx1, x1]]) void a, void b;
  // the trunk's walls up to the roof (the ladder climbs inside it)
  g.box((hx0 + hx1) / 2, y, hz0 - 0.02, hx1 - hx0, 13.05 - (FL + BRIDGE_DECKHEAD) + DK - DK, 0.04, HEAD, 0);
  // deck beams across, every 0.9 m (frame spacing), and the cableways along: bundles in hangers
  for (let z = z0 + 0.45; z < z1; z += 0.9) g.box((x0 + x1) / 2, y - 0.16, z, x1 - x0, 0.16, 0.1, HEAD, 1);
  for (const [cx, w, cc] of [[-1.6, 0.36, CABLE], [-0.9, 0.22, CABLE2], [0.2, 0.42, CABLE], [1.0, 0.2, CABLE2]]) {
    g.box(X(cx), y - 0.3, (z0 + z1) / 2 - 0.4, w, 0.1, z1 - z0 - 1.2, cc, 0);
    for (let z = z0 + 0.6; z < z1 - 1; z += 0.9) g.box(X(cx), y - 0.34, z, w + 0.06, 0.04, 0.03, C(0x9aa4a8), 0);   // the hangers
  }
  // the fire main: red, along the port side under the deckhead, a valve and its hose rack by the wing door
  g.push(X(-2.12), y - 0.22, (z0 + z1) / 2, 0, Math.PI / 2); g.cyl(0, -(z1 - z0) / 2, 0, 0.06, z1 - z0, 8, RED, 0); g.pop();
  g.cyl(X(-2.12), y - 0.5, Z(-2.0), 0.08, 0.3, 8, RED, 2); g.box(X(-1.2), Y(FL + 1.1), Z(3.78), 0.5, 0.5, 0.08, RED, 1);   // the valve; the hose rack on the aft bulkhead
  // fluorescent light boxes (two rows), the bulkhead fans at the forward windows' header, the 1MC / 21MC speakers
  for (const lx of [-1.2, 1.2]) for (let z = -5.0; z < 3.5; z += 2.2) { g.box(X(lx), y - 0.2, Z(z), 0.3, 0.12, 1.2, C(0x9aa0a4), 1); g.box(X(lx), y - 0.205, Z(z), 0.24, 0.01, 1.1, LAMP, 0); }
  for (const lx of [-1.7, 0, 1.7]) { const fy = Y(FL + 2.42), fz = Z(-5.62); g.cyl(X(lx), fy - 0.02, fz + 0.05, 0.03, 0.12, 6, FAN, 0); g.push(X(lx), fy - 0.14, fz + 0.14, 0, Math.PI / 2 + 0.5); g.cyl(0, 0, 0, 0.17, 0.06, 12, FAN, 2); g.pop(); }
  for (const [lx, lz] of [[-2.15, 0.6], [2.15, -2.0]]) g.box(X(lx), y - 0.45, Z(lz), 0.2, 0.28, 0.28, C(0x5a6266), 1);
  // the window frames' heavy corner posts (the photo's black-painted frames) and the sill's grab rail
  for (let i = 0; i <= 5; i++) g.box(X(-2.35 + i * 0.94), Y(FL + 1.05), Z(-5.84), 0.07, 1.32, 0.06, C(0x1e2226), 1);
  g.strut([X(-2.3), Y(FL + 1.12), Z(-5.6)], [X(2.3), Y(FL + 1.12), Z(-5.6)], 0.025, C(0x9aa4a8));
}

// ------------------------------------------------------------------ canvas faces
function face(w, h, pxPerM = 420) {
  const cv = document.createElement('canvas'); cv.width = Math.min(2048, Math.round(w * pxPerM)); cv.height = Math.round(cv.width * h / w);
  const tex = new THREE.CanvasTexture(cv); tex.colorSpace = THREE.SRGBColorSpace; tex.anisotropy = 4;
  const mesh = new THREE.Mesh(new THREE.PlaneGeometry(w, h), new THREE.MeshBasicMaterial({ map: tex, toneMapped: false }));
  mesh.renderOrder = -2; return { cv, x: cv.getContext('2d'), tex, mesh, W: cv.width, H: cv.height };
}
const deg = Math.PI / 180;
// a round instrument: bezel, black face, white scale from a0 to a1 (radians, 0 = up, clockwise) with labels
function dial(x, cx, cy, r, { a0 = -135 * deg, a1 = 135 * deg, ticks = 10, minor = 2, labels = [], title = '', sub = '', zones = [] } = {}) {
  x.save(); x.translate(cx, cy);
  x.fillStyle = '#16181a'; x.beginPath(); x.arc(0, 0, r * 1.12, 0, 7); x.fill();
  x.strokeStyle = '#6a6f72'; x.lineWidth = r * 0.06; x.stroke();
  x.fillStyle = '#060707'; x.beginPath(); x.arc(0, 0, r, 0, 7); x.fill();
  for (const [b0, b1, c] of zones) { x.strokeStyle = c; x.lineWidth = r * 0.09; x.beginPath(); x.arc(0, 0, r * 0.86, b0 - Math.PI / 2, b1 - Math.PI / 2); x.stroke(); }
  x.strokeStyle = '#e8e6dc'; x.fillStyle = '#e8e6dc';
  const n = ticks * minor;
  for (let i = 0; i <= n; i++) { const a = a0 + (a1 - a0) * i / n, big = i % minor === 0; x.lineWidth = r * (big ? 0.035 : 0.02); x.beginPath(); x.moveTo(Math.sin(a) * r * (big ? 0.72 : 0.8), -Math.cos(a) * r * (big ? 0.72 : 0.8)); x.lineTo(Math.sin(a) * r * 0.92, -Math.cos(a) * r * 0.92); x.stroke(); }
  x.font = `bold ${Math.round(r * 0.2)}px Liberation Sans, Arial, sans-serif`; x.textAlign = 'center'; x.textBaseline = 'middle';
  labels.forEach((t, i) => { if (t === '') return; const a = a0 + (a1 - a0) * i / (labels.length - 1); x.fillText(t, Math.sin(a) * r * 0.55, -Math.cos(a) * r * 0.55); });
  x.font = `bold ${Math.round(r * 0.15)}px Liberation Sans, Arial, sans-serif`; x.fillText(title, 0, r * 0.38); if (sub) { x.font = `${Math.round(r * 0.12)}px Liberation Sans, Arial, sans-serif`; x.fillText(sub, 0, r * 0.56); }
  x.restore();
}
function needle(x, cx, cy, r, a, c = '#f2f0e4', w = 0.06) { x.save(); x.translate(cx, cy); x.rotate(a); x.fillStyle = c; x.beginPath(); x.moveTo(-r * w, r * 0.12); x.lineTo(0, -r * 0.88); x.lineTo(r * w, r * 0.12); x.fill(); x.fillStyle = '#333'; x.beginPath(); x.arc(0, 0, r * 0.08, 0, 7); x.fill(); x.restore(); }
// the gyro repeater's card: 360 deg, the lubber line at the top; the card turns with the ship's head
function compass(x, cx, cy, r, hdg, title = 'GYRO REPEATER') {
  x.save(); x.translate(cx, cy);
  x.fillStyle = '#1a1b1c'; x.beginPath(); x.arc(0, 0, r * 1.12, 0, 7); x.fill(); x.fillStyle = '#d9d4c2'; x.beginPath(); x.arc(0, 0, r, 0, 7); x.fill();
  x.rotate(-hdg * deg); x.strokeStyle = '#1a1a1a'; x.fillStyle = '#1a1a1a'; x.textAlign = 'center'; x.textBaseline = 'middle';
  for (let d = 0; d < 360; d += 5) { const big = d % 10 === 0; x.lineWidth = r * (big ? 0.025 : 0.015); x.beginPath(); x.moveTo(Math.sin(d * deg) * r * (big ? 0.8 : 0.86), -Math.cos(d * deg) * r * (big ? 0.8 : 0.86)); x.lineTo(Math.sin(d * deg) * r * 0.95, -Math.cos(d * deg) * r * 0.95); x.stroke(); }
  x.font = `bold ${Math.round(r * 0.14)}px Liberation Sans, Arial, sans-serif`;
  for (let d = 0; d < 360; d += 30) { x.save(); x.rotate(d * deg); x.fillText(d === 0 ? 'N' : d === 90 ? 'E' : d === 180 ? 'S' : d === 270 ? 'W' : String(d / 10), 0, -r * 0.66); x.restore(); }
  x.restore(); x.save(); x.translate(cx, cy);
  x.fillStyle = '#c0281c'; x.beginPath(); x.moveTo(0, -r * 1.0); x.lineTo(-r * 0.06, -r * 1.12); x.lineTo(r * 0.06, -r * 1.12); x.fill();   // the lubber's mark
  x.fillStyle = '#e8e6dc'; x.font = `bold ${Math.round(r * 0.16)}px Liberation Sans, Arial, sans-serif`; x.textAlign = 'center'; x.fillText(title, 0, r * 1.32);
  x.restore();
}
const EOT = ['FLANK', 'FULL', 'STD', '2/3', '1/3', 'STOP', '1/3', '2/3', 'FULL', 'EMERG'];   // ahead (top) .. back (bottom)
const eotIndex = v => v > 0.95 ? 0 : v > 0.75 ? 1 : v > 0.55 ? 2 : v > 0.3 ? 3 : v > 0.06 ? 4 : v > -0.06 ? 5 : v > -0.15 ? 6 : v > -0.25 ? 7 : v > -0.33 ? 8 : 9;
function eotDial(x, cx, cy, r, ord, shaft) {
  // the engine order indicator: ten sectors, AHEAD to the right of STOP, BACK to the left; the order pointer
  const a0 = -150 * deg, a1 = 150 * deg, n = EOT.length, seg = (a1 - a0) / n;
  x.save(); x.translate(cx, cy); x.fillStyle = '#16181a'; x.beginPath(); x.arc(0, 0, r * 1.1, 0, 7); x.fill(); x.fillStyle = '#e6e2d2'; x.beginPath(); x.arc(0, 0, r, 0, 7); x.fill();
  for (let i = 0; i < n; i++) {
    const k = n - 1 - i, a = a0 + seg * (i + 0.5);   // EMERG back at the left .. FLANK ahead at the right
    x.fillStyle = k < 5 ? '#1a1a1a' : k === 5 ? '#7a1a12' : '#a8231b';
    x.save(); x.rotate(a); x.font = `bold ${Math.round(r * 0.14)}px Liberation Sans, Arial, sans-serif`; x.textAlign = 'center'; x.fillText(EOT[k], 0, -r * 0.7); x.restore();
    x.strokeStyle = '#555'; x.lineWidth = 1; x.beginPath(); x.moveTo(0, 0); x.lineTo(Math.sin(a0 + seg * i) * r, -Math.cos(a0 + seg * i) * r); x.stroke();
  }
  x.fillStyle = '#e6e2d2'; x.beginPath(); x.arc(0, 0, r * 0.45, 0, 7); x.fill();
  x.fillStyle = '#1a1a1a'; x.font = `bold ${Math.round(r * 0.16)}px Liberation Sans, Arial, sans-serif`; x.textAlign = 'center'; x.fillText(`NO. ${shaft}`, 0, r * 0.12);
  x.fillText(shaft <= 2 ? (shaft === 1 ? 'STBD OUTBD' : 'STBD INBD') : (shaft === 3 ? 'PORT INBD' : 'PORT OUTBD'), 0, r * 0.32);
  x.restore();
  needle(x, cx, cy, r * 0.95, a0 + seg * (n - 1 - ord + 0.5), '#c0281c', 0.05);
}

// ------------------------------------------------------------------ live parts
export function createBridgeLive(INT) {
  const group = new THREE.Group(); group.name = 'bridge-gear';
  const steel = new THREE.MeshLambertMaterial({ color: 0x9aa0a4 }), black = new THREE.MeshLambertMaterial({ color: 0x15171a }), brass = new THREE.MeshLambertMaterial({ color: 0xb08a3a });
  const place = (m, tx, ty, tz, rx = 0, ry = 0) => { m.position.set(X(tx), Y(ty), Z(tz)); m.rotation.set(rx, ry, 0, 'YXZ'); group.add(m); return m; };
  // 1. the sill console's canted face (shipgeo sillConsole at tower z -5.55, w 4.7: its panel pitched 0.61 rad)
  const sill = face(4.6, 0.4, 440);
  { const o = new THREE.Object3D(); o.position.set(X(0), Y(FL + 0.78), Z(-5.55 + 0.2)); o.rotation.x = 0.61; group.add(o); sill.mesh.position.set(0, 0.043, -0.19); sill.mesh.rotation.x = -Math.PI / 2; o.add(sill.mesh); }
  // 2. the steering stand's canted head: gyro repeater and the rudder angle indicator (helmStand at tower -0.2, -3.75)
  const helmF = face(0.56, 0.46, 700);
  { const o = new THREE.Object3D(); o.position.set(X(-0.2), Y(FL + 0.9), Z(-3.75 - 0.05)); o.rotation.x = 0.45; group.add(o); helmF.mesh.position.set(0, 0.062, 0); helmF.mesh.rotation.x = -Math.PI / 2; o.add(helmF.mesh); }
  // 3. the lee helm: the dial board (four engine order indicators) and four handles in the canted top
  const eotF = face(0.92, 0.4, 700);
  place(eotF.mesh, 0.85, FL + 0.86 + 0.2, -3.7 - 0.205);
  const eot = [];
  { const o = new THREE.Object3D(); o.position.set(X(0.85), Y(FL + 0.85), Z(-3.7 + 0.05)); o.rotation.x = 0.35; group.add(o);
    for (let i = 0; i < 4; i++) {
      const piv = new THREE.Group(); piv.position.set(-0.33 + i * 0.22, 0.05, 0); o.add(piv);
      const arm = new THREE.Mesh(new THREE.BoxGeometry(0.035, 0.24, 0.035), steel); arm.position.y = 0.12; piv.add(arm);
      const knob = new THREE.Mesh(new THREE.CylinderGeometry(0.035, 0.035, 0.09, 8).rotateZ(Math.PI / 2), black); knob.position.y = 0.25; piv.add(knob);
      const slot = new THREE.Mesh(new THREE.BoxGeometry(0.03, 0.006, 0.36), black); slot.position.y = 0.002; o.add(slot); slot.position.x = piv.position.x;
      eot.push(piv);
    } }
  // 4. the radar repeaters' scopes (shipgeo radarRepeater: scope at y 1.0, pitched -0.35, r 0.27)
  const scopes = [];
  for (const [tx, tz, yaw] of [[1.4, -1.5, -0.6], [-0.75, -1.35, 0.4]]) {   // (the port one clear of the stairwell, x -2.3..-1.25)
    const f = face(0.52, 0.52, 500), o = new THREE.Object3D(); o.position.set(X(tx), Y(FL + 1.0), Z(tz)); o.rotation.set(-0.35, yaw, 0, 'YXZ'); group.add(o);
    /** @type {any} */ (f.mesh).geometry = new THREE.CircleGeometry(0.26, 32); f.mesh.position.y = 0.084; f.mesh.rotation.x = -Math.PI / 2; o.add(f.mesh); scopes.push(f);
  }
  // 5. Pri-Fly: the sill console's face (priflyConsole at tower -3.0, 13.3, 2.6, facing port) and the status board
  const pf = face(4.1, 0.43, 440);
  { const o = new THREE.Object3D(); o.position.set(X(-3.0), Y(PRIFLY_FL + 0.6), Z(2.6)); o.rotation.set(0, -Math.PI / 2, 0, 'YXZ'); group.add(o); const p = new THREE.Object3D(); p.position.z = 0.05; p.rotation.x = 0.5; o.add(p); pf.mesh.position.set(0, 0.041, 0); pf.mesh.rotation.x = -Math.PI / 2; p.add(pf.mesh); }
  // the light boxes' diffusers lit (unlit Basic quads facing down): the bridge's two rows, Pri-Fly's three
  { const lampM = new THREE.MeshBasicMaterial({ color: 0xf2efe2, toneMapped: false }), q = new THREE.PlaneGeometry(0.24, 1.1).rotateX(Math.PI / 2);
    for (const lx of [-1.2, 1.2]) for (let z = -5.0; z < 3.5; z += 2.2) { const m = new THREE.Mesh(q, lampM); m.position.set(X(lx), Y(FL + BRIDGE_DECKHEAD) - 0.212, Z(z)); group.add(m); }
    for (const [lx, lz] of [[-2.4, 2.6], [-0.9, 1.6], [-0.9, 3.6]]) { const m = new THREE.Mesh(q, lampM); m.position.set(X(lx), Y(15.8) - 0.235, Z(lz)); group.add(m); } }
  const board = face(2.6, 1.3, 380);
  place(board.mesh, -1.65, PRIFLY_FL + 0.8 + 0.7, 4.9 - 0.22 - 0.03, 0, Math.PI);   // the after bulkhead, facing forward
  drawBoard(board);

  // ---- drawing (the static scales once per call; cheap enough at 4 Hz while somebody is up here)
  let acc = 0, sweep = 0;
  const L = { live: false };
  function draw(u, S, t) {
    const hdg = ((-(u ? u.yaw : 0) / deg) % 360 + 360) % 360, kt = Math.abs(u && u.speed ? u.speed : 0) * 1.944 * 2.3;   // the hull's 0.43 scale: show the speed she would make
    const tel = S ? S.telV : (u && u.speed > 0.5 ? 0.4 : 0), rud = S ? S.helmV : 0, rpm = Math.max(0, Math.min(1, Math.abs(tel))) * 210 * Math.sign(tel || 1);
    const wind = (u && u.speed ? kt : 0) + 12, wdir = 0;
    // the sill console: WIND, SHIP'S SPEED (pit log), SHAFT RPM x4, RUDDER ANGLE, GYRO REPEATER, CLOCK, the alarm panel
    { const x = sill.x, W = sill.W, H = sill.H, m = W / 4.6; x.fillStyle = '#23292e'; x.fillRect(0, 0, W, H); const r = H * 0.36, cy = H * 0.47;
      const at = tx => (tx + 2.3) * m;
      dial(x, at(-2.0), cy, r, { a0: 0, a1: 2 * Math.PI - 0.0001, ticks: 12, minor: 3, labels: ['0', '30', '60', '90', '120', '150', '180', '150', '120', '90', '60', '30', ''], title: 'REL WIND', sub: `${Math.round(wind)} KT` }); needle(x, at(-2.0), cy, r, wdir);
      dial(x, at(-1.45), cy, r, { ticks: 8, labels: ['0', '5', '10', '15', '20', '25', '30', '35', '40'], title: "SHIP'S SPEED", sub: 'KNOTS' }); needle(x, at(-1.45), cy, r, -135 * deg + Math.min(40, kt) / 40 * 270 * deg);
      for (let i = 0; i < 4; i++) { const cx = at(-0.95 + i * 0.36), rr = r * 0.78; dial(x, cx, cy, rr, { ticks: 5, labels: ['0', '50', '100', '150', '200', '250'], title: 'RPM', sub: `SHAFT ${i + 1}`, zones: [[-135 * deg, -135 * deg + 270 * deg * 0.85, '#2a6a2a'], [-135 * deg + 270 * deg * 0.85, 135 * deg, '#8a2a1a']] }); needle(x, cx, cy, rr, -135 * deg + Math.abs(rpm) / 250 * 270 * deg); }
      { const cx = at(0.75), rr = r * 1.15; dial(x, cx, cy, rr, { a0: -90 * deg, a1: 90 * deg, ticks: 8, minor: 2, labels: ['40', '30', '20', '10', '0', '10', '20', '30', '40'], title: 'RUDDER ANGLE', zones: [[-90 * deg, -2 * deg, '#a8231b'], [2 * deg, 90 * deg, '#2a8a3a']] }); needle(x, cx, cy, rr, Math.max(-1, Math.min(1, rud)) * 35 / 40 * 90 * deg, '#f2e070'); x.fillStyle = '#e8e6dc'; x.font = `bold ${Math.round(r * 0.18)}px Liberation Sans`; x.textAlign = 'center'; x.fillText('PORT', cx - rr * 0.55, cy + rr * 0.7); x.fillText('STBD', cx + rr * 0.55, cy + rr * 0.7); }
      compass(x, at(1.45), cy, r * 0.95, hdg);
      { const cx = at(1.95), d = new Date(1980, 4, 12, 9 + Math.floor(t / 3600) % 12, Math.floor(t / 60) % 60, Math.floor(t) % 60); dial(x, cx, cy, r * 0.8, { a0: 0, a1: 2 * Math.PI, ticks: 12, minor: 5, labels: ['12', '1', '2', '3', '4', '5', '6', '7', '8', '9', '10', '11', ''], title: '' }); needle(x, cx, cy, r * 0.55, (d.getHours() % 12 + d.getMinutes() / 60) * 30 * deg); needle(x, cx, cy, r * 0.8, d.getMinutes() * 6 * deg); }
      { const x0 = at(2.18), w = at(2.29) - x0; ['STEER', 'GYRO', 'ALARM', 'GQ'].forEach((s, i) => { x.fillStyle = i === 2 && (t % 2) < 1 && S && Math.abs(S.helmV) > 0.9 ? '#ff4a2a' : ['#2a6a2a', '#2a6a2a', '#5a1a12', '#5a1a12'][i]; x.beginPath(); x.arc(x0 + w / 2, H * (0.18 + i * 0.2), w * 0.32, 0, 7); x.fill(); }); }
      x.fillStyle = '#c8c4b0'; x.font = `bold ${Math.round(H * 0.07)}px Liberation Sans`; x.textAlign = 'center'; x.fillText('NAVIGATION BRIDGE  -  USS ALBATROSS  CV-44', W / 2, H * 0.95);
      sill.tex.needsUpdate = true; }
    // the steering stand: gyro repeater (card) and rudder angle; the helm order
    { const x = helmF.x, W = helmF.W, H = helmF.H; x.fillStyle = '#23292e'; x.fillRect(0, 0, W, H);
      compass(x, W * 0.3, H * 0.45, H * 0.28, hdg, 'SHIP\'S HEAD');
      const cx = W * 0.75, cy = H * 0.52, rr = H * 0.26; dial(x, cx, cy, rr, { a0: -90 * deg, a1: 90 * deg, ticks: 4, minor: 2, labels: ['40', '20', '0', '20', '40'], title: 'RUDDER', zones: [[-90 * deg, -2 * deg, '#a8231b'], [2 * deg, 90 * deg, '#2a8a3a']] }); needle(x, cx, cy, rr, Math.max(-1, Math.min(1, rud)) * 35 / 40 * 90 * deg, '#f2e070');
      helmF.tex.needsUpdate = true; }
    // the lee helm's indicators
    { const x = eotF.x, W = eotF.W, H = eotF.H, k = eotIndex(tel); x.fillStyle = '#2a3036'; x.fillRect(0, 0, W, H); for (let i = 0; i < 4; i++) eotDial(x, W * (0.14 + i * 0.24), H * 0.5, H * 0.4, k, 4 - i); eotF.tex.needsUpdate = true; }
    // the radar scopes (an SPA-25 PPI: range rings, the heading flash, the sweep and its fading trace)
    for (const f of scopes) { const x = f.x, W = f.W, c = W / 2; x.fillStyle = '#020803'; x.fillRect(0, 0, W, W); x.strokeStyle = 'rgba(80,220,110,0.35)'; x.lineWidth = 1.5; for (let i = 1; i <= 4; i++) { x.beginPath(); x.arc(c, c, c * i / 4.3, 0, 7); x.stroke(); }
      x.strokeStyle = 'rgba(160,255,170,0.8)'; x.beginPath(); x.moveTo(c, c); x.lineTo(c, c - c * 0.95); x.stroke();
      for (let k = 0; k < 24; k++) { const a = sweep - k * 0.04; x.strokeStyle = `rgba(90,255,120,${0.5 * (1 - k / 24)})`; x.lineWidth = 3; x.beginPath(); x.moveTo(c, c); x.lineTo(c + Math.sin(a) * c * 0.95, c - Math.cos(a) * c * 0.95); x.stroke(); }
      x.fillStyle = 'rgba(140,255,150,0.7)'; for (const [a, d] of [[0.6, 0.5], [2.3, 0.72], [4.1, 0.3], [5.2, 0.85]]) { x.beginPath(); x.arc(c + Math.sin(a) * c * d, c - Math.cos(a) * c * d, 3, 0, 7); x.fill(); }
      f.tex.needsUpdate = true; }
    // Pri-Fly's sill console: DECK STATUS lights, the rotating beacon, wind over the deck, ship's head, the clock
    { const x = pf.x, W = pf.W, H = pf.H, m = W / 4.1, at = tx => (tx + 2.05) * m, r = H * 0.36, cy = H * 0.48; x.fillStyle = '#26302a'; x.fillRect(0, 0, W, H);
      const st = (u && u.deckStatus) || 'GREEN'; [['RED', '#ff3a22'], ['AMBER', '#ffb020'], ['GREEN', '#3aff5a']].forEach(([n, c], i) => { x.fillStyle = st === n ? c : '#2a2a2a'; x.beginPath(); x.arc(at(-1.75 + i * 0.25), cy - r * 0.2, r * 0.3, 0, 7); x.fill(); x.fillStyle = '#d8d4c0'; x.font = `bold ${Math.round(r * 0.22)}px Liberation Sans`; x.textAlign = 'center'; x.fillText(n, at(-1.75 + i * 0.25), cy + r * 0.45); });
      x.fillStyle = '#d8d4c0'; x.fillText('DECK STATUS', at(-1.5), H * 0.92);
      dial(x, at(-0.6), cy, r, { a0: 0, a1: 2 * Math.PI - 0.0001, ticks: 12, minor: 3, labels: ['0', '30', '60', '90', '120', '150', '180', '150', '120', '90', '60', '30', ''], title: 'WIND OVER DECK', sub: `${Math.round(wind)} KT` }); needle(x, at(-0.6), cy, r, wdir);
      compass(x, at(0.2), cy, r * 0.95, hdg, 'BRC');
      dial(x, at(1.0), cy, r, { ticks: 8, labels: ['0', '5', '10', '15', '20', '25', '30', '35', '40'], title: 'SHIP SPEED' }); needle(x, at(1.0), cy, r, -135 * deg + Math.min(40, kt) / 40 * 270 * deg);
      x.fillStyle = '#1a1a1a'; x.fillRect(at(1.5), H * 0.15, at(1.95) - at(1.5), H * 0.6); x.fillStyle = '#c8c4b0'; x.font = `bold ${Math.round(r * 0.2)}px Liberation Sans`; x.fillText('5MC FLT DECK', at(1.72), H * 0.3); x.fillText('PRESS TO TALK', at(1.72), H * 0.5);
      pf.tex.needsUpdate = true; }
  }
  L.group = group; L.eot = eot; L.faces = { sill, helmF, eotF, scopes, pf, board };
  // u: the carrier unit, S: the sky carrier's helm state (or null), near: the camera is in the island's upper levels
  L.update = (u, dt, t, S, near) => {
    sweep += dt * 2.5; const tel = S ? S.telV : 0;
    for (const p of eot) p.rotation.x = -Math.max(-1, Math.min(1, tel)) * 0.6;   // forward (toward the bow) = ahead
    if (!near) return;
    if ((acc -= dt) > 0) return; acc = 0.25; draw(u, S, t);
  };
  draw(null, null, 0);
  return L;
}

function drawBoard(f) {
  // the Pri-Fly status board: grease pencil on a black board, a recovery in progress (1980 air wing CVW-5's types)
  const x = f.x, W = f.W, H = f.H; x.fillStyle = '#121414'; x.fillRect(0, 0, W, H); x.strokeStyle = '#e8e8e0'; x.lineWidth = 2;
  const cols = ['SIDE', 'TYPE', 'PILOT', 'FUEL', 'LAUNCH', 'RECOVER', 'STATUS'], cw = W / cols.length, rh = H / 9;
  x.font = `bold ${Math.round(rh * 0.5)}px Liberation Sans, Arial, sans-serif`; x.textAlign = 'center'; x.textBaseline = 'middle'; x.fillStyle = '#f2d24a';
  cols.forEach((c, i) => x.fillText(c, cw * (i + 0.5), rh * 0.6));
  for (let i = 1; i < cols.length; i++) { x.beginPath(); x.moveTo(cw * i, rh * 0.15); x.lineTo(cw * i, H - 4); x.stroke(); }
  x.beginPath(); x.moveTo(0, rh * 1.15); x.lineTo(W, rh * 1.15); x.stroke();
  const rows = [['100', 'F-4J', 'SMITH', '5.2', '0915', '1045', 'AIRBORNE'], ['104', 'F-4J', 'KOWALSKI', '4.8', '0915', '1045', 'AIRBORNE'], ['300', 'A-7E', 'REYES', '6.1', '0930', '1100', 'AIRBORNE'], ['501', 'A-6E', 'MILLER', '7.4', '0930', '1100', 'TANKER'], ['601', 'E-2B', 'O\'NEIL', '-', '0900', '1130', 'STATION'], ['44', 'UH-1H', 'PLAYER', '-', '-', '-', 'ON DECK']];
  x.font = `${Math.round(rh * 0.48)}px Liberation Sans, Arial, sans-serif`; x.fillStyle = '#ecece4';
  rows.forEach((r, j) => r.forEach((c, i) => x.fillText(c, cw * (i + 0.5), rh * (1.8 + j * 1.05))));
  f.tex.needsUpdate = true;
}
