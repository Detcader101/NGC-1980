// F-14A TOMCAT cockpits, 1980: analog, both seats, as 3D interiors in Tomcat-local space (x right, y up, nose -z,
// origin at the CG; units/air/tomcatmodel.js frame) so they ride with the airframe and free look finds a whole cockpit.
//
// PILOT (front):
// - AVG-12 HUD on the glare shield: 1980 symbology drawn on the combiner and projected from the pilot's eye, so it is
//   conformal: horizon and pitch bars every 5° (dashed below the horizon), velocity vector, waterline, heading scale;
//   modes T.O. / CRUISE / A/A / A/G / LDG (LDG: the AoA "E" bracket and the ICLS needles off the ALBATROSS; A/A: the
//   Sidewinder seeker circle, the Sparrow / Phoenix ASE circle and steering dot, the target diamond, the lead-computing
//   gun pipper with its range bar).
// - VDI (vertical display indicator): green CRT "contact analog" horizon with a perspective ground grid, pitch lines,
//   heading, and the ship and needles on approach. HSD (horizontal situation display): compass rose, TACAN to the
//   ALBATROSS, the selected island as the waypoint; or a repeat of the RIO's TID (click the HSD's mode button).
// - Steam gauges: AoA tape in units (15 = on speed), airspeed with a Mach window, counter-pointer altimeter, VSI,
//   standby ADI, accelerometer with max / min tell-tales, wing sweep indicator (position needle, command bug, AUTO /
//   MAN / EMER / OVER window), flap and slat indicator, TF30 RPM / TIT / fuel flow / nozzle pairs, oil pressure, fuel
//   quantity (feed tapes, totaliser, BINGO bug), clock, ALR-45 radar warning scope, gear indicator with barber poles.
// - Lights: MASTER CAUTION, WHEELS, ALT LOW, L / R FIRE (push to discharge the bottle), LAUNCH (RWR), the AoA indexer
//   on the glare shield, the caution / advisory panel (28 captions: amber cautions, green advisories) on the right knee
//   panel. Everything goes dark without the essential bus (tomcatsys.js electrics).
// - Controls you can click (hover: a frame round it and its placard + position on the hint line): gear handle, hook
//   handle, flap handle, master arm, weapon select, HUD mode buttons, FIRE lights, ACM jettison; left console: the
//   throttles' OFF / IDLE finger lifts, their sweep switch (FWD / AFT / AUTO), FUEL DUMP, STAB AUG PITCH / ROLL / YAW,
//   autopilot ENGAGE / ALT; the emergency wing sweep handle on the sill (the guard up: EMER; the handle fore / aft in
//   5° steps, past 68° on deck: OVERSWEEP); right console: L / R GEN, the 3-way ENG CRANK switch (L - OFF - R, it
//   drops out at 50% rpm), exterior lights, the canopy and parking brake handles; the ejection face curtain over your
//   head and the lower handle.
// - The stick, the two throttles (OFF behind the IDLE stop, MIL and afterburner detents), the rudder pedals and toe
//   brakes move. The RIO sits behind you (seen over either shoulder), working his TID, now and then checking six.
// RIO (back): the TID (round tactical information display: tracks, the hooked track's data, range scales), the DDD
// (detail data display: the AWG-9's pulse-doppler range / azimuth scope, the STT lock gate), the RWR repeat, the
// armament panel (PH / SP / SW, LAUNCH), standby airspeed / altimeter / clock, the hand control unit, his own
// ejection handle and the command selector (MCO: one pull ejects both, the RIO first).
import * as THREE from 'three';
import { FIG } from '../infantry/meshkit.js';
import { crewGeometry, crewMaterial } from '../../interiors/crewfig.js';
import { KT, FT, LB } from './airframe.js';
import { arch, loft as mkLoft, tube } from './meshkit.js';
import { canopyGeo, canopyHoop, canopyW, sill as sillAt, Z_BOW, Z_GLASS_END } from './tomcatgeo.js';
import { TCAT } from './tomcatmodel.js';
import { TAU, D2R, SANS, MONO, clamp, canvasTex, P2, txt, faceBg, band, radial, needle, hub, offFlag, barber, lin, dialFace, drum } from './gaugekit.js';

// (ngc/look-tomcat) the interior is built in its original frame and moved into the drawn airframe by TCAT.COCKPIT_OFFSET:
// TEYE_L are the eyes in that interior frame (the HUD projection), TEYE in the airframe's frame (cameras, world HUD)
const TEYE_L = [new THREE.Vector3(0, 1.04, -5.45), new THREE.Vector3(0, 1.22, -4.22)];   // pilot, RIO (the back seat sits higher: he sees the pilot's helmet over the headbox)
export const TEYE = TEYE_L.map(e => e.clone().add(new THREE.Vector3(...TCAT.COCKPIT_OFFSET)));
const HUD = { z: -6.12, cy: 1.05, hw: 0.13, hh: 0.12, W: 560, H: 518 };
const GRN = '#7dff8a';
const deg = r => r * 180 / Math.PI;
const units = a => clamp(deg(a) * 1.43, -2, 32);   // AoA units (15 = on speed = ~10.5°; tomcatbench / NATOPS chart, INFERRED)
const _v = new THREE.Vector3(), _w = new THREE.Vector3(), _iq = new THREE.Quaternion(), _eye = new THREE.Vector3();
// the caution / advisory panel, 7 rows of 4 (amber cautions; the green ADVISORIES do not light the MASTER CAUTION)
export const CAUTS = [
  'L GEN', 'R GEN', 'L OIL PRESS', 'R OIL PRESS', 'L OIL HOT', 'R OIL HOT', 'L FUEL PRESS', 'R FUEL PRESS',
  'L INLET', 'R INLET', 'HYD PRESS', 'EMERG GEN', 'TRANS/RECT', 'WING SWEEP', 'CADC', 'AUTO PILOT',
  'PITCH STAB', 'ROLL STAB', 'YAW STAB', 'FUEL LEAK', 'FUEL LOW', 'BINGO', 'CANOPY', 'HOOK',
  'START VALVE', 'LADDER', 'SPD BRK', 'LAUNCH BAR',
];
export const ADVS = ['START VALVE', 'LADDER', 'SPD BRK', 'LAUNCH BAR'];

export function buildTomcatCockpit() {
  const g = new THREE.Group(); g.visible = false; g.name = 'tomcatCockpit'; g.position.set(...TCAT.COCKPIT_OFFSET);
  const abs = new THREE.Group(); abs.position.set(...TCAT.COCKPIT_OFFSET).negate(); g.add(abs);   // children in the airframe frame (the drawn canopy)
  // interior: lit through the canopy, so every surface gets some self-light (like the Hornet's and the Huey's)
  const M = (c, o = {}) => new THREE.MeshLambertMaterial({ color: c, emissive: new THREE.Color(c).multiplyScalar(0.45), ...o });
  const grey = M(0x3e4449), dark = M(0x1d2023), black = M(0x0a0b0c), tubM = M(0x4a5056), suit = M(0x5b6340), glove = M(0x3a2c22);
  const yellow = M(0xd8b018), redM = M(0xb81a10), metal = M(0x7a8086), seatM = M(0x2f3336), cushion = M(0x3d4a35), helmW = M(0xe8eae4), batM = M(0xd6d6ce);
  const lit = c => new THREE.MeshBasicMaterial({ color: c, toneMapped: false });
  const box = (w, h, d, m, x, y, z, p = g, rx = 0, ry = 0, rz = 0) => { const o = new THREE.Mesh(new THREE.BoxGeometry(w, h, d), m); o.position.set(x, y, z); o.rotation.set(rx, ry, rz); p.add(o); return o; };
  const cyl = (r0, r1, h, m, x, y, z, p = g, rx = 0, rz = 0, seg = 10) => { const o = new THREE.Mesh(new THREE.CylinderGeometry(r0, r1, h, seg), m); o.position.set(x, y, z); o.rotation.set(rx, 0, rz); p.add(o); return o; };
  const plane = (w, h, mat, x, y, z, p = g, rx = 0, ry = 0) => { const o = new THREE.Mesh(new THREE.PlaneGeometry(w, h), mat); o.position.set(x, y, z); o.rotation.set(rx, ry, 0); p.add(o); return o; };
  const limb = (a, b, r, m, p = g) => { const d = new THREE.Vector3().subVectors(b, a), o = new THREE.Mesh(new THREE.CylinderGeometry(r, r * 0.9, d.length(), 7), m); o.position.copy(a).add(b).multiplyScalar(0.5); o.quaternion.setFromUnitVectors(new THREE.Vector3(0, 1, 0), d.normalize()); p.add(o); return o; };
  const V3 = (x, y, z) => new THREE.Vector3(x, y, z);

  // ================================================================ tubs (pilot z -6.45 .. -4.95, RIO -4.95 .. -3.3)
  const X = 0.55, SILL = 0.74;
  for (const s of [-1, 1]) {
    box(0.03, 1.05, 3.2, tubM, s * (X + 0.015), 0.23, -4.85);                 // side walls up to the sill
    box(0.1, 0.035, 3.2, grey, s * (X - 0.03), SILL, -4.85);                  // canopy rail
    box(0.2, 0.32, 1.45, grey, s * 0.44, 0.27, -5.5);                         // pilot's side consoles
    box(0.2, 0.32, 1.25, grey, s * 0.44, 0.31, -3.95);                        // RIO's side consoles
  }
  box(1.1, 0.03, 3.2, dark, 0, -0.2, -4.85);                                   // floor
  box(1.1, 1.0, 0.04, tubM, 0, 0.3, -3.3);                                     // aft bulkhead behind the RIO
  box(0.7, 0.5, 0.55, dark, 0, 0.0, -6.42);                                    // pilot's pedal well / under the panel
  // glare shield: a padded coaming over the panel, sloping down to the windscreen
  const hoodM = M(0x141618, { side: THREE.DoubleSide }); g.add(new THREE.Mesh(mkLoft([arch(-6.13, 0.84, 0.5, 0.76, 13), arch(-6.45, 0.82, 0.54, 0.75, 13), arch(-6.8, 0.79, 0.55, 0.73, 13)]), hoodM));   // the coaming, curved
  tube(arch(-6.13, 0.845, 0.5, 0.76), 0.012, black, g, 'hoodLip');   // padded lip toward the pilot

  // ================================================================ windscreen, canopy (inside view; the model's shell is hidden)
  const glass = new THREE.MeshBasicMaterial({ color: 0xb8dcff, transparent: true, opacity: 0.06, depthWrite: false, side: THREE.DoubleSide });
  const frameM = M(0x2b2f33);
  // the windscreen and canopy as drawn (tomcatgeo.js: the same lofts as the exterior, seen from inside), in the airframe frame
  const ws = new THREE.Mesh(canopyGeo(-8.40, Z_BOW, { n: 24 }), glass); ws.renderOrder = 5; abs.add(ws);
  tube(canopyHoop(Z_BOW, -0.02).map(p => p.toArray()), 0.035, frameM, abs, 'wsBow', 24); tube(canopyHoop(-8.36, -0.015).map(p => p.toArray()), 0.02, frameM, abs, 'wsBase', 24);
  { const top = canopyHoop(Z_BOW + 0.04, -0.045, 16)[8]; for (const x of [-0.18, 0, 0.18]) box(0.11, 0.035, 0.015, metal, x, top.y - 0.02, top.z + 0.02, abs); }   // rear-view mirrors on the bow
  const canopyG = new THREE.Group(); canopyG.position.set(...TCAT.CANOPY_HINGE); abs.add(canopyG);
  const cvv = new THREE.Group(); cvv.position.set(...TCAT.CANOPY_HINGE).negate(); canopyG.add(cvv);
  const cnp = new THREE.Mesh(canopyGeo(Z_BOW, Z_GLASS_END, { n: 28 }), glass); cnp.renderOrder = 5; cvv.add(cnp);
  cvv.add(new THREE.Mesh(canopyGeo(Z_GLASS_END, -2.95, { n: 20, off: -0.01 }), M(0x3a3e42, { side: THREE.DoubleSide })));   // the canopy's metal aft section
  tube(canopyHoop(-6.05, -0.02).map(p => p.toArray()), 0.025, frameM, cvv, 'midBow', 24);
  tube(canopyHoop(Z_GLASS_END, -0.02).map(p => p.toArray()), 0.035, frameM, cvv, 'aftBow', 24);
  for (const s of [-1, 1]) tube(Array.from({ length: 9 }, (_, i) => { const z = Z_BOW + (Z_GLASS_END - Z_BOW) * i / 8; return [s * (canopyW(z) - 0.01), sillAt(z) - 0.02, z]; }), 0.03, frameM, cvv, 'sill', 16);
  { const top = canopyHoop(-6.05, -0.06, 16)[8]; box(0.6, 0.05, 0.05, frameM, 0, top.y, top.z, cvv); }   // canopy bow handgrip bar
  // pilot's seat (GRU-7A) with the face-curtain handle over the headbox
  const seat = (z, y0) => {
    const s = new THREE.Group(); s.position.set(0, y0, z); s.name = 'seat'; g.add(s);
    box(0.5, 0.1, 0.5, seatM, 0, 0.18, -0.22, s); box(0.44, 0.06, 0.44, cushion, 0, 0.25, -0.22, s);
    box(0.52, 0.76, 0.12, seatM, 0, 0.58, 0.08, s, -0.16); box(0.44, 0.66, 0.04, cushion, 0, 0.57, 0.0, s, -0.16);
    box(0.38, 0.2, 0.24, seatM, 0, 0.88, 0.2, s, -0.16);                    // headbox (parachute): its top at the helmet's, not above it (ngc/look-tomcat-2: it walled off the RIO's view ahead)
    for (const k of [-1, 1]) box(0.05, 0.8, 0.1, metal, k * 0.27, 0.55, 0.14, s, -0.16);   // rails (to the seat back's top, not above the headrest)
    const fc = new THREE.Group(); fc.position.set(0, 1.0, 0.18); s.add(fc);       // face curtain handle: yellow / black loop
    for (let i = 0; i < 7; i++) box(0.03, 0.025, 0.025, i % 2 ? black : yellow, -0.09 + i * 0.03, 0.02, -0.12, fc);
    for (const k of [-1, 1]) box(0.025, 0.07, 0.025, yellow, k * 0.1, -0.01, -0.1, fc);
    const lh = new THREE.Group(); lh.position.set(0, 0.24, -0.5); s.add(lh);     // lower ejection handle between the knees
    for (let i = 0; i < 5; i++) box(0.03, 0.02, 0.02, i % 2 ? black : yellow, -0.06 + i * 0.03, 0.02, 0, lh);
    return s;
  };
  seat(-5.15, 0.05);   // pilot
  seat(-3.9, 0.1);     // RIO
  // the pilot as the RIO sees him: helmet and shoulders over the headbox (hidden from the front seat)
  // (ngc/qa-sweep, from Sol's patch CDX-20261106-006) RENDERKIT figures on: the shared 'jetPilot' person of crewfig.js /
  // humanfig.js - the same one tomcatmodel.js seats behind the canopy glass - on the GRU-7A pan, instead of the box and
  // the white sphere Jay Jay saw from the back seat. The seated person's origin is the seat under his hips: FIG_PILOT /
  // FIG_RIO put it on each seat's cushion (seat() pans at y0 + 0.28: 0.33 / 0.38); tomcatmodel.js's exterior crew sit
  // 5 cm lower and 3-5 cm further aft in this frame (EYE - [0, 0.84, -0.06] - COCKPIT_OFFSET = 0.20, -5.39 / 0.25, -4.16).
  const pilotFig = new THREE.Group(); g.add(pilotFig);
  const FIG_PILOT = [0, 0.25, -5.36], FIG_RIO = [0, 0.30, -4.11];
  const person = (seed, at, o = {}) => { const m = new THREE.Mesh(crewGeometry('jetPilot', 'seated', { arms: 'controls', seed, detail: 'near', ...o }), crewMaterial()); m.rotation.y = Math.PI; m.position.set(at[0], at[1], at[2]); return m; };
  if (FIG) { const f = person(2, FIG_PILOT); f.name = 'pilotPerson'; pilotFig.add(f); }
  else {
    box(0.46, 0.28, 0.3, suit, 0, 0.82, -5.2, pilotFig);
    { const h = new THREE.Mesh(new THREE.SphereGeometry(0.14, 12, 8), helmW); h.position.set(0, 1.08, -5.38); pilotFig.add(h); }
  }

  // ================================================================ the HUD (AVG-12) on the glare shield
  const hud = canvasTex(HUD.W, HUD.H);
  const hudMesh = new THREE.Mesh(new THREE.PlaneGeometry(HUD.hw * 2, HUD.hh * 2), new THREE.MeshBasicMaterial({ map: hud.tex, transparent: true, depthWrite: false, toneMapped: false }));
  hudMesh.position.set(0, HUD.cy, HUD.z); hudMesh.renderOrder = 6; g.add(hudMesh);
  const comb = new THREE.Mesh(new THREE.PlaneGeometry(HUD.hw * 2, HUD.hh * 2), new THREE.MeshBasicMaterial({ color: 0x9fe8c0, transparent: true, opacity: 0.06, depthWrite: false, side: THREE.DoubleSide }));
  comb.position.set(0, HUD.cy, HUD.z - 0.004); comb.renderOrder = 5; g.add(comb);
  for (const s of [-1, 1]) box(0.006, 0.33, 0.01, black, s * (HUD.hw + 0.004), 1.015, HUD.z);   // thin combiner frame down to the projector
  box(0.26, 0.012, 0.012, black, 0, HUD.cy - HUD.hh - 0.006, HUD.z);
  box(0.24, 0.04, 0.16, black, 0, 0.83, -6.2);                                // projector, down in the coaming

  // ================================================================ the main instrument panel (tilted back)
  const P = new THREE.Group(); P.position.set(0, 0.5, -6.22); P.rotation.x = -0.3; g.add(P);
  // (ngc/look-tomcat) TRACED from NATOPS NAVAIR 01-F14A-1 (1972) fig. 1-3, "Pilot's instrument panel and consoles" (page
  // rendered at 5x: tools/blueprint/f14a/panel-pilot.json). Item = [NATOPS no., legend, centre x, y (figure px), w, h
  // (px; a round dial has h 0)]. Scale: the 3ATI airspeed / Mach indicator (24) = 3.125 in = 139 px -> 1760 px/m; origin:
  // the VDI's centre (33) at panel (0, 0.13). The illustration is a slight perspective, so centres are good to ~1 cm.
  const PANEL_TRACE = [
    [25, 'VERTICAL VELOCITY', 1519, 1107, 94, 0], [24, 'AIRSPEED / MACH', 1652, 1092, 139, 0], [22, 'ALTIMETER', 1502, 1240, 139, 0], [23, 'RADAR ALTIMETER', 1658, 1237, 139, 0],
    [27, 'ANGLE OF ATTACK', 1774, 1162, 56, 244], [33, 'VDI', 1947, 1162, 256, 244], [32, 'AIR COMBAT MANEUVER PANEL', 1947, 925, 378, 144],
    [43, 'STANDBY ATTITUDE', 2219, 1103, 106, 0], [40, 'WING SWEEP', 2347, 1076, 100, 0], [42, 'ACCELEROMETER', 2386, 1192, 100, 0], [46, 'BDHI', 2238, 1248, 144, 0], [45, 'CLOCK', 2392, 1290, 72, 0],
    [16, 'NOZZLE POSITION', 1444, 1405, 50, 0], [16, 'NOZZLE POSITION R', 1497, 1405, 50, 0], [17, 'OIL PRESSURE', 1444, 1461, 50, 0], [18, 'HYDRAULIC PRESSURE', 1497, 1461, 50, 0],
    [19, 'RPM', 1574, 1520, 56, 256], [20, 'TIT', 1641, 1520, 56, 256], [21, 'FUEL FLOW', 1708, 1520, 56, 256], [15, 'ENGINE PRESSURE RATIO', 1461, 1603, 122, 100],
    [34, 'HSD', 1947, 1555, 222, 272], [48, 'FUEL QUANTITY', 2246, 1517, 161, 250], [49, 'LIQUID OXYGEN', 2424, 1470, 89, 0], [50, 'CABIN PRESSURE ALTIMETER', 2419, 1579, 94, 0],
  ];
  const PXM = 1760, TR = Object.fromEntries(PANEL_TRACE.map(([n, name, px, py, w, h]) => [name, { n, x: (px - 1947) / PXM, y: (1162 - py) / PXM + 0.13, w: w / PXM, h: h / PXM }]));
  const at = name => TR[name], gl = name => [at(name).x, at(name).y, at(name).w];
  const PW = 1.1, PH = 0.66;
  const art = canvasTex(1100, 660);
  // the traced outline (fig. 1-3): the main instrument panel (left, centre, right) over the two knee panels and the HSD
  // between them; every dial and display a cut-out (the dark instrument cases show through round the bezels)
  const OUT = [[-0.335, 0.03], [-0.30, 0.215], [-0.235, 0.255], [-0.125, 0.255], [-0.118, 0.33], [0.118, 0.33], [0.125, 0.255], [0.235, 0.255], [0.30, 0.215], [0.335, 0.03],
    [0.33, -0.215], [0.115, -0.215], [0.07, -0.25], [-0.07, -0.25], [-0.115, -0.215], [-0.33, -0.215]];
  const face = new THREE.Shape(OUT.map(([x, y]) => new THREE.Vector2(x, y)));
  const holeIf = (x, y, w, h) => { const p = new THREE.Path(); if (h) { p.moveTo(x - w / 2, y - h / 2); p.lineTo(x - w / 2, y + h / 2); p.lineTo(x + w / 2, y + h / 2); p.lineTo(x + w / 2, y - h / 2); p.closePath(); } else p.absarc(x, y, w / 2 - 0.002, 0, TAU, true); face.holes.push(p); };
  for (const it of Object.values(TR)) if (it.n !== 32 && it.n !== 15) holeIf(it.x, it.y, it.w, it.h);
  const faceGeo = new THREE.ShapeGeometry(face, 24); { const uv = faceGeo.attributes.uv; for (let i = 0; i < uv.count; i++) uv.setXY(i, uv.getX(i) / PW + 0.5, uv.getY(i) / PH + 0.5); }
  P.add(new THREE.Mesh(faceGeo, new THREE.MeshLambertMaterial({ map: art.tex, emissive: 0xffffff, emissiveMap: art.tex, emissiveIntensity: 0.55 })));
  const back = new THREE.Mesh(new THREE.ShapeGeometry(new THREE.Shape(OUT.map(([x, y]) => new THREE.Vector2(x, y)))), black); back.position.z = -0.035; P.add(back);   // the instrument cases' dark behind the cut-outs
  // ---- round gauges: [x, y, diameter] on the panel
  const GLV = { flap: [0, 0.075, 0.06] };   // 14 WHEELS-FLAPS POSITION on the left vertical console
  const GL = {
    vsi: gl('VERTICAL VELOCITY'), asi: gl('AIRSPEED / MACH'), alt: gl('ALTIMETER'), ralt: gl('RADAR ALTIMETER'),
    adi: gl('STANDBY ATTITUDE'), sweep: gl('WING SWEEP'), gmeter: gl('ACCELEROMETER'), bdhi: gl('BDHI'), clock: gl('CLOCK'),
    nozL: gl('NOZZLE POSITION'), nozR: gl('NOZZLE POSITION R'), oil: gl('OIL PRESSURE'), hyd: gl('HYDRAULIC PRESSURE'),
    lox: gl('LIQUID OXYGEN'), cabin: gl('CABIN PRESSURE ALTIMETER'), rwr: [0.30, 0.235, 0.05],
  };
  const gauges = [], ringM = M(0x26282a);
  const VL = new THREE.Group(), VR = new THREE.Group(); VL.position.set(-0.40, -0.04, 0.035); VL.rotation.y = 0.6; VR.position.set(0.40, -0.04, 0.035); VR.rotation.y = -0.6; P.add(VL, VR);
  for (const v of [VL, VR]) box(0.12, 0.26, 0.02, dark, 0, 0, -0.012, v);   // the left / right vertical consoles (fig. 1-3: 11-14, 51-53)
  function gauge(key, size, face, dyn, p = P, gl = GL) {
    const [x, y, d] = gl[key], t = canvasTex(size, size), o = new THREE.Mesh(new THREE.CircleGeometry(d / 2, 36), new THREE.MeshBasicMaterial({ map: t.tex, toneMapped: false, color: 0xdedede }));
    o.position.set(x, y, 0.004); p.add(o);
    const ring = new THREE.Mesh(new THREE.RingGeometry(d / 2, d / 2 + 0.006, 36), ringM); ring.position.set(x, y, 0.006); p.add(ring);
    let bg = null; if (face) { bg = document.createElement('canvas'); bg.width = bg.height = size; face(bg.getContext('2d'), size); }
    const G = { key, W: size, ...t, bg, dyn, i: gauges.length, seat: p === P || p === g ? 0 : 1 }; gauges.push(G); return G;
  }
  // rectangular instruments (tapes, indicators) on their own canvas
  const rects = [];
  function rect(key, w, h, px, x, y, dyn, p = P, seatI = 0) { const t = canvasTex(Math.round(w * px), Math.round(h * px)), o = plane(w, h, new THREE.MeshBasicMaterial({ map: t.tex, toneMapped: false, color: 0xdedede }), x, y, 0.004, p); const R = { key, ...t, dyn, mesh: o, seat: seatI }; rects.push(R); return R; }
  // CRT displays: green phosphor, a bezel
  const crt = (w, h, px, x, y, p = P) => { box(w + 0.03, h + 0.03, 0.03, black, x, y, -0.005, p); const t = canvasTex(Math.round(w * px), Math.round(h * px)); const o = plane(w, h, new THREE.MeshBasicMaterial({ map: t.tex, toneMapped: false }), x, y, 0.012, p); return { ...t, mesh: o }; };
  const vdi = crt(at('VDI').w - 0.03, at('VDI').h - 0.03, 2400, at('VDI').x, at('VDI').y), hsd = crt(at('HSD').w - 0.03, at('HSD').w - 0.03, 2400, at('HSD').x, at('HSD').y + 0.01);

  // ---- caption lamps: two pre-drawn textures (off / on), swapped by setLamp
  function lamp(parent, w, h, x, y, z, text, on, off = '#2a2420', ink = '#111', rx = 0, ry = 0) {
    const mk = litOn => { const W = Math.round(w * 2400), H = Math.round(h * 2400), t = canvasTex(W, H), c = t.ctx; c.fillStyle = litOn ? on : off; c.fillRect(0, 0, W, H); c.strokeStyle = '#000'; c.lineWidth = 4; c.strokeRect(0, 0, W, H);
      const L = text.split('|'); L.forEach((s, i) => txt(c, s, W / 2, H / 2 + (i - (L.length - 1) / 2) * H * 0.4, litOn ? ink : '#5c5650', H * (L.length > 1 ? 0.34 : 0.5))); t.tex.needsUpdate = true; return t.tex; };
    const tOff = mk(false), tOn = mk(true), o = plane(w, h, new THREE.MeshBasicMaterial({ map: tOff, toneMapped: false }), x, y, z, parent, rx, ry);
    o.userData = { tOn, tOff, on: false }; return o;
  }
  const setLamp = (o, v) => { v = !!v; if (o.userData.on !== v) { o.userData.on = v; o.material.map = v ? o.userData.tOn : o.userData.tOff; } };
  const L = {
    mc: lamp(P, 0.06, 0.026, -0.19, 0.232, 0.005, 'MASTER|CAUTION', '#ffaa18', '#2e2408'),
    wheels: lamp(P, 0.05, 0.024, -0.255, 0.232, 0.005, 'WHEELS', '#ff2a14', '#3a0e08'),
    altlo: lamp(P, 0.04, 0.022, -0.105, 0.045, 0.005, 'ALT|LOW', '#ff2a14', '#3a0e08'),
    launch: lamp(P, 0.05, 0.024, 0.19, 0.232, 0.005, 'LAUNCH', '#ff2a14', '#3a0e08'),
    acm: lamp(P, 0.04, 0.02, 0.09, 0.315, 0.005, 'ACM', '#3cff50', '#0e2410'),
    sweep: lamp(P, 0.05, 0.022, 0.25, 0.232, 0.005, 'SWEEP', '#ffaa18', '#2e2408'),
    hook: lamp(VR, 0.05, 0.022, 0, 0.1, 0.005, 'HOOK', '#ffaa18', '#2e2408'),
    fireL: lamp(g, 0.075, 0.034, -0.38, 0.875, -6.15, 'L FIRE', '#ff2a14', '#3a0e08', '#111', -0.5),
    fireR: lamp(g, 0.075, 0.034, 0.38, 0.875, -6.15, 'R FIRE', '#ff2a14', '#3a0e08', '#111', -0.5),
  };
  // AoA indexer, left of the HUD: green ˅ (slow / high AoA), amber ○ (on speed), red ˄ (fast)
  const idx = (() => {
    const mk = (draw, col) => { const t = canvasTex(64, 64); t.ctx.clearRect(0, 0, 64, 64); draw(t.ctx, col); t.tex.needsUpdate = true; return t.tex; };
    const chev = (dn) => (c, col) => { c.strokeStyle = col; c.lineWidth = 10; c.beginPath(); if (dn) { c.moveTo(8, 18); c.lineTo(32, 46); c.lineTo(56, 18); } else { c.moveTo(8, 46); c.lineTo(32, 18); c.lineTo(56, 46); } c.stroke(); };
    const ring = (c, col) => { c.strokeStyle = col; c.lineWidth = 9; c.beginPath(); c.arc(32, 32, 20, 0, TAU); c.stroke(); };
    const mkLamp = (draw, on, y) => { const tOn = mk(draw, on), tOff = mk(draw, '#222'); const o = plane(0.018, 0.018, new THREE.MeshBasicMaterial({ map: tOff, transparent: true, toneMapped: false }), -0.185, y, -6.128, g); o.userData = { tOn, tOff, on: false }; return o; };
    return { hi: mkLamp(chev(true), '#40ff50', 0.95), on: mkLamp(ring, '#ffb020', 0.93), lo: mkLamp(chev(false), '#ff3a20', 0.91) };
  })();
  box(0.026, 0.066, 0.012, black, -0.185, 0.93, -6.136);
  // caution / advisory panel on the right knee panel (a slanted face right of the main panel)
  const KP = new THREE.Group(); KP.position.set(0.525, 0.56, -5.72); KP.rotation.set(0, -Math.PI / 2 + 0.25, 0); g.add(KP);
  box(0.24, 0.232, 0.03, dark, 0, 0, -0.016, KP);
  const caut = canvasTex(480, 462); plane(0.22, 0.212, new THREE.MeshBasicMaterial({ map: caut.tex, toneMapped: false }), 0, 0, 0.001, KP);

  // ================================================================ switches, handles and their hit boxes
  const hitM = new THREE.MeshBasicMaterial({ visible: false }), hitsP = [], hitsR = [], sw = {};
  const hit = (id, w, h, d, x, y, z, p, label, list = hitsP) => { const o = new THREE.Mesh(new THREE.BoxGeometry(w, h, d), hitM); o.position.set(x, y, z); o.userData.sw = id; o.userData.label = label; p.add(o); list.push(o); return o; };
  const toggle = (id, p, x, y, label, list = hitsP, hw = 0.045) => {   // a bat on a panel (local z = out of the face)
    cyl(0.009, 0.009, 0.006, metal, x, y, 0.003, p, Math.PI / 2);
    const piv = new THREE.Group(); piv.position.set(x, y, 0.005); p.add(piv);
    cyl(0.0035, 0.005, 0.03, batM, 0, 0, 0.015, piv, Math.PI / 2);
    hit(id, hw, 0.05, 0.05, x, y, 0.02, p, label, list); sw[id] = piv; return piv;
  };
  const button = (id, p, x, y, w, h, mat, label, list = hitsP) => { const b = box(w, h, 0.012, mat, x, y, 0.006, p); hit(id, w + 0.012, h + 0.012, 0.04, x, y, 0.015, p, label, list); return b; };
  // panel: gear handle (wheel knob, red light in it), hook handle, master arm, weapon select, HUD mode buttons, ACM jett
  const gearH = new THREE.Group(); gearH.position.set(0, -0.06, 0.02); VL.add(gearH);   // 13 LANDING GEAR CONTROL on the left vertical console
  box(0.014, 0.1, 0.014, metal, 0, 0, 0, gearH); cyl(0.028, 0.028, 0.022, M(0xe8e8e0), 0, 0.055, 0, gearH, Math.PI / 2, 0, 14);
  const gearRed = new THREE.Mesh(new THREE.CircleGeometry(0.012, 10), lit(0x300808)); gearRed.position.set(0, 0.055, 0.012); gearH.add(gearRed);
  hit('gear', 0.07, 0.15, 0.08, 0, -0.04, 0.03, VL, 'LANDING GEAR');
  const hookH = new THREE.Group(); hookH.position.set(0, -0.04, 0.02); VR.add(hookH);   // 51 ARRESTING HOOK on the right vertical console
  box(0.014, 0.1, 0.014, metal, 0, 0, 0, hookH); box(0.06, 0.02, 0.03, yellow, 0, 0.055, 0.006, hookH);
  hit('hook', 0.07, 0.15, 0.08, 0, -0.02, 0.03, VR, 'ARRESTING HOOK');
  toggle('arm', P, -0.07, 0.25, 'MASTER ARM');   // the ACM panel (32) under the HUD
  button('wpn', P, 0.0, 0.25, 0.045, 0.024, M(0x50565c), 'WEAPON SELECT  SW / SP / PH / GUN');
  const MODES = ['T.O.', 'CRUISE', 'A/A', 'A/G', 'LDG'], modeB = {};
  MODES.forEach((m, i) => { modeB[m] = button('hud:' + m, P, -0.09 + i * 0.04, 0.293, 0.034, 0.018, M(0x50565c), `HUD MODE ${m}`); });
  const hsdB = button('hsdmode', P, 0.088, -0.205, 0.026, 0.018, M(0x50565c), 'HSD  NAV / TID REPEAT');
  hit('mc', 0.07, 0.035, 0.03, -0.19, 0.232, 0.01, P, 'MASTER CAUTION RESET');
  const jettB = cyl(0.014, 0.014, 0.012, redM, 0.065, 0.25, 0.008, P, Math.PI / 2, 0, 12); hit('jett', 0.04, 0.04, 0.03, 0.065, 0.25, 0.01, P, 'ACM JETTISON (STORES)');
  hit('fireL', 0.08, 0.05, 0.04, -0.38, 0.875, -6.15, g, 'L FIRE  -  PUSH TO DISCHARGE'); hit('fireR', 0.08, 0.05, 0.04, 0.38, 0.875, -6.15, g, 'R FIRE  -  PUSH TO DISCHARGE');
  // left console (flat, facing up; canvas top = forward): throttle quadrant, sweep handle, flaps, AFCS, crank
  const conL = canvasTex(440, 1520), conR = canvasTex(440, 1520); conL.ctx.scale(2, 2); conR.ctx.scale(2, 2);   // drawn in 220 x 760 units at 2x for legible placards
  const LC = new THREE.Group(); LC.position.set(-0.44, 0.432, -5.5); LC.rotation.x = -Math.PI / 2; g.add(LC);
  const RC = new THREE.Group(); RC.position.set(0.44, 0.432, -5.5); RC.rotation.x = -Math.PI / 2; g.add(RC);
  plane(0.2, 0.69, new THREE.MeshLambertMaterial({ map: conL.tex, emissive: 0xffffff, emissiveMap: conL.tex, emissiveIntensity: 0.55 }), 0, 0, 0.001, LC);
  plane(0.2, 0.69, new THREE.MeshLambertMaterial({ map: conR.tex, emissive: 0xffffff, emissiveMap: conR.tex, emissiveIntensity: 0.55 }), 0, 0, 0.001, RC);
  // console-local: x right, y forward (along -z world), z up. Throttles run along y.
  const thr = [-0.032, 0.026].map((x, i) => {   // two levers; the outboard grip carries the sweep switch, the inboard the speed brake
    const t = new THREE.Group(); t.position.set(x, 0, 0); LC.add(t); box(0.012, 0.014, 0.1, metal, 0, 0, 0.05, t);
    const grip = box(i ? 0.045 : 0.052, 0.055, 0.11, M(0x24272a), i ? 0.004 : -0.006, -0.01, 0.14, t); grip.rotation.x = 0.28;
    box(0.02, 0.012, 0.012, i ? M(0x9a9a92) : redM, i ? 0.012 : -0.03, 0.0, 0.17, t);   // switches on the grips
    return t;
  });
  box(0.075, 0.3, 0.012, black, 0, 0.0, 0.002, LC);   // throttle slot
  box(0.012, 0.006, 0.014, yellow, -0.045, 0.092, 0.008, LC); box(0.012, 0.006, 0.014, yellow, 0.045, 0.092, 0.008, LC);   // the afterburner detent (84%: -0.11 + 0.24 x 0.84)
  box(0.012, 0.006, 0.014, M(0xe0e0d8), -0.045, 0.082, 0.008, LC);   // MIL (80%)
  const sweepSw = box(0.012, 0.016, 0.012, M(0xd0d0c8), -0.04, 0.0, 0.16, thr[0]);   // thumb switch on the outboard grip
  hit('sweepFwd', 0.05, 0.035, 0.05, -0.035, 0.035, 0.15, LC, 'WING SWEEP  FWD (MAN)'); hit('sweepAft', 0.05, 0.035, 0.05, -0.035, -0.035, 0.15, LC, 'WING SWEEP  AFT (MAN)');
  hit('sweepAuto', 0.04, 0.03, 0.04, 0.03, 0.0, 0.17, LC, 'WING SWEEP  AUTO');
  // the throttles' OFF / IDLE finger lifts (lift and the lever comes back over the IDLE stop to OFF, or forward to IDLE
  // for the start), on the outboard side of each lever's base: they ride with the levers
  thr.forEach((t, i) => { box(0.018, 0.014, 0.012, M(0xe8e8e0), i ? 0.014 : -0.014, -0.03, 0.03, t); hit(i ? 'thrR' : 'thrL', 0.03, 0.045, 0.06, i ? 0.016 : -0.016, -0.03, 0.04, t, `${i ? 'RIGHT' : 'LEFT'} THROTTLE  OFF / IDLE  (FINGER LIFT)`); });
  box(0.012, 0.006, 0.014, M(0xb03020), -0.045, -0.11, 0.008, LC); box(0.012, 0.006, 0.014, M(0xb03020), 0.045, -0.11, 0.008, LC);   // the IDLE stop (OFF is behind it)
  // emergency wing sweep handle: outboard on the sill, quadrant 20 (forward) .. 68 .. OVER (aft), a red guard over the
  // slot's forward end holds it stowed at 20° (guard up = EMER: the wings follow the handle; aft past 68° on deck = OVERSWEEP)
  const EH = new THREE.Group(); EH.position.set(-0.505, 0.6, -5.5); g.add(EH);
  box(0.03, 0.02, 0.36, dark, 0, 0, 0, EH);
  for (let v = 20; v <= 76; v += 8) box(0.034, 0.003, 0.004, M(0xe6e2cf), 0, 0.011, -0.15 + 0.3 * (Math.min(v, 75) - 20) / 55, EH);   // quadrant marks
  const ehLever = new THREE.Group(); EH.add(ehLever); box(0.012, 0.1, 0.012, metal, 0, 0.05, 0, ehLever); box(0.06, 0.02, 0.025, M(0xe8e8e0), 0, 0.1, 0, ehLever);
  const ehGuard = new THREE.Group(); ehGuard.position.set(0, 0.012, -0.19); EH.add(ehGuard); box(0.04, 0.008, 0.09, redM, 0, 0, 0.045, ehGuard);
  hit('emer', 0.06, 0.06, 0.1, -0.505, 0.63, -5.64, g, 'EMERGENCY WING SWEEP  -  GUARD (UP = EMER, DOWN = AUTO)');
  hit('emerFwd', 0.06, 0.13, 0.11, -0.505, 0.65, -5.535, g, 'EMERGENCY WING SWEEP HANDLE  -  FORWARD 5°');
  hit('emerAft', 0.06, 0.13, 0.15, -0.505, 0.65, -5.405, g, 'EMERGENCY WING SWEEP HANDLE  -  AFT 5°');
  // flap handle forward on the left console; FUEL MGMT (DUMP) beside it; AFCS panel aft (three STAB AUG channels, the
  // autopilot's ENGAGE and ALT)
  const flapH = new THREE.Group(); flapH.position.set(-0.05, 0.27, 0.0); LC.add(flapH); box(0.01, 0.01, 0.07, metal, 0, 0, 0.035, flapH); box(0.04, 0.02, 0.02, M(0xe8e8e0), 0, 0, 0.075, flapH);
  hit('flaps', 0.06, 0.06, 0.1, -0.05, 0.27, 0.05, LC, 'FLAPS  UP / DN');
  toggle('dump', LC, 0.05, 0.27, 'FUEL DUMP', hitsP, 0.04);
  toggle('sasP', LC, -0.07, -0.215, 'STAB AUG  PITCH', hitsP, 0.032); toggle('sasR', LC, -0.035, -0.215, 'STAB AUG  ROLL', hitsP, 0.032); toggle('sasY', LC, 0.0, -0.215, 'STAB AUG  YAW', hitsP, 0.032);
  toggle('afcs', LC, -0.05, -0.29, 'AUTOPILOT ENGAGE  (ATTITUDE HOLD, CONTROL STICK STEERING)', hitsP, 0.04);
  toggle('alt', LC, -0.005, -0.29, 'AUTOPILOT  ALTITUDE HOLD', hitsP, 0.04);
  // right console: ELEC POWER (L / R GEN, the EMERG GEN guard), ENG START (the 3-way ENG CRANK switch: L - OFF - R), EXT
  // LIGHTS, the canopy handle, the parking brake handle; ECS and OXYGEN aft (placards)
  toggle('genL', RC, -0.055, 0.29, 'L GENERATOR  NORM / OFF', hitsP, 0.04); toggle('genR', RC, -0.015, 0.29, 'R GENERATOR  NORM / OFF', hitsP, 0.04);
  box(0.024, 0.03, 0.012, redM, 0.045, 0.29, 0.012, RC);   // emergency generator switch under its red guard
  cyl(0.011, 0.011, 0.006, metal, -0.02, 0.165, 0.003, RC, Math.PI / 2);
  const crankSw = new THREE.Group(); crankSw.position.set(-0.02, 0.165, 0.005); RC.add(crankSw); cyl(0.004, 0.006, 0.034, batM, 0, 0, 0.017, crankSw, Math.PI / 2);
  hit('crankL', 0.04, 0.05, 0.05, -0.045, 0.165, 0.02, RC, 'ENG CRANK  L  (HELD IN TO 50% RPM)'); hit('crankR', 0.04, 0.05, 0.05, 0.005, 0.165, 0.02, RC, 'ENG CRANK  R  (HELD IN TO 50% RPM)');
  box(0.022, 0.022, 0.016, black, 0.06, 0.165, 0.008, RC);   // the AIR SOURCE knob
  toggle('lights', RC, -0.05, 0.04, 'EXT LIGHTS  MASTER');
  const canH = new THREE.Group(); canH.position.set(0.04, 0.02, 0.0); RC.add(canH);   // the canopy T-handle
  box(0.008, 0.008, 0.05, metal, 0, 0, 0.025, canH); box(0.05, 0.014, 0.014, yellow, 0, 0, 0.055, canH);
  hit('canopy', 0.06, 0.05, 0.08, 0.04, 0.02, 0.04, RC, 'CANOPY HANDLE  OPEN / CLOSE');
  const pbH = new THREE.Group(); pbH.position.set(-0.02, -0.11, 0.0); RC.add(pbH);   // parking brake T-handle
  box(0.008, 0.008, 0.035, metal, 0, 0, 0.018, pbH); box(0.04, 0.012, 0.012, M(0xd04020), 0, 0, 0.04, pbH);
  hit('pbrake', 0.05, 0.04, 0.07, -0.02, -0.11, 0.035, RC, 'PARKING BRAKE');
  hit('eject', 0.24, 0.1, 0.12, 0, 1.14, -5.05, g, 'EJECT  -  FACE CURTAIN (CLICK TWICE)'); hit('eject', 0.16, 0.06, 0.1, 0, 0.3, -5.67, g, 'EJECT  -  LOWER HANDLE (CLICK TWICE)');

  // ================================================================ stick, pedals, the pilot's legs and hands
  const stickP = new THREE.Group(); stickP.position.set(0, 0.02, -5.8); g.add(stickP);
  cyl(0.07, 0.09, 0.06, black, 0, 0, 0, stickP);
  cyl(0.015, 0.018, 0.4, metal, 0, 0.21, 0, stickP);
  const grip = new THREE.Group(); grip.position.set(0, 0.45, 0); stickP.add(grip);
  box(0.045, 0.13, 0.05, black, 0, 0, 0, grip, 0.15); box(0.012, 0.03, 0.016, M(0x333333), 0, 0.02, -0.03, grip); box(0.05, 0.03, 0.06, black, 0, 0.075, -0.005, grip);
  const pedals = [-0.17, 0.17].map(x => { const p = new THREE.Group(); p.position.set(x, -0.08, -6.35); g.add(p); const pl = box(0.1, 0.2, 0.025, metal, 0, 0.06, 0, p, -0.35); box(0.02, 0.18, 0.02, dark, 0, -0.04, 0.06, p); return { p, pl }; });
  for (const s of [-1, 1]) {
    const hip = V3(s * 0.12, 0.4, -5.27), knee = V3(s * 0.2, 0.4, -5.8), ank = V3(s * 0.19, -0.05, -6.12);
    limb(hip, knee, 0.072, suit); limb(knee, ank, 0.056, suit);
    const boot = box(0.1, 0.09, 0.24, black, s * 0.19, -0.08, -6.2); boot.rotation.x = -0.35;
  }
  const handR = new THREE.Group(); grip.add(handR); box(0.075, 0.09, 0.075, glove, 0.0, -0.005, 0.01, handR); limb(V3(0.15, 0.48, -5.25), V3(0.03, 0.5, -5.7), 0.042, suit);
  const handL = new THREE.Group(); thr[0].add(handL); handL.position.set(0.02, 0.0, 0.14); box(0.07, 0.08, 0.06, glove, 0, 0, 0, handL); limb(V3(0.01, -0.02, 0.15), V3(-0.03, -0.27, 0.22), 0.04, suit, thr[0]);   // forearm back to the elbow
  const pilotSeatFig = [];   // nothing extra: the front seat is you

  // ================================================================ RIO's cockpit
  // (ngc/look-tomcat-2) TRACED from NATOPS NAVAIR 01-F14A-1 (1972) fig. 1-4 "NFO instrument panel and consoles"
  // (tools/blueprint/f14a/panel-rio.json: the page's left illustration cropped at 2x; item = [NATOPS no., legend,
  // centre x, y (trace px), w, h (px; a round dial has h 0)]). Scale: the RIO's 3ATI airspeed (14) and altimeter (13)
  // bezels 3.125 in = 160 px -> 2016 px/m (the TID then measures 0.233 m, the AWG-9's 9-inch tube); origin: the TID's
  // centre (19) at panel (0, 0). The main face (left and right instrument panels under the coaming, the TID bezel
  // running down between the knee panels) is one tilted plane; the DDD panel (17) is hooded above it, the knee panels
  // (12, 27) hang under it, the vertical consoles (11 ARMAMENT, 28 ECM DISPLAY) are angled in at its sides.
  const RIO_TRACE = /** @type {[number, string, number, number, number, number][]} */ ([
    [17, 'DDD PANEL', 880, 400, 980, 380], [17, 'DDD', 882, 418, 165, 160],
    [16, 'STANDBY ATTITUDE', 232, 690, 125, 0], [15, 'UHF REMOTE', 390, 717, 160, 75], [15, 'UHF PLACARD', 257, 607, 125, 35],
    [14, 'AIRSPEED / MACH', 150, 865, 160, 0], [13, 'ALTIMETER', 360, 865, 160, 0],
    [23, 'CLOCK', 1405, 695, 125, 0], [22, 'FUEL TOTALIZER', 1530, 695, 100, 95], [24, 'THREAT LIGHTS', 1290, 785, 70, 165], [26, 'BDHI', 1440, 850, 165, 0], [25, 'CANOPY JETTISON', 1690, 790, 50, 220],
    [11, 'ARMAMENT', 150, 1280, 260, 560], [12, 'SYSTEM TEST / POWER', 420, 1185, 240, 370],
    [18, 'NAV CONTROL / DATA READOUT', 885, 720, 600, 90], [19, 'TID', 885, 1045, 470, 0], [19, 'TID BEZEL', 887, 1045, 625, 710],
    [20, 'TID CONTROL', 880, 1340, 320, 120], [21, 'HAND CONTROL UNIT', 885, 1560, 300, 200],
    [27, 'CAUTION ADVISORY', 1345, 1255, 150, 230], [28, 'ECM DISPLAY PANEL', 1640, 1280, 320, 560], [28, 'ECM DISPLAY', 1650, 1325, 270, 0],
  ]);
  const RPX = 2016, RT = Object.fromEntries(RIO_TRACE.map(([n, name, px, py, w, h]) => [name, { n, x: (px - 885) / RPX, y: (1045 - py) / RPX, w: w / RPX, h: h / RPX }]));
  const rat = name => RT[name], rgl = name => [rat(name).x, rat(name).y, rat(name).w];
  const RP = new THREE.Group(); RP.position.set(0, 0.58, -4.78); RP.rotation.x = -0.30; g.add(RP);
  // the traced main face (its outline in trace px) with the dials and readouts cut out, the dark cases behind
  const ROUT = [[60, 480], [1740, 480], [1800, 995], [1200, 995], [1200, 1400], [575, 1400], [575, 995], [0, 995]].map(([px, py]) => [(px - 885) / RPX, (1045 - py) / RPX]);
  const RPW = 0.92, RPH = 0.5, RPY = 0.05;   // the art canvas covers x -0.46..0.46, y -0.2..0.3 (1200 px/m)
  const rart = canvasTex(1104, 600);
  const rface = new THREE.Shape(ROUT.map(([x, y]) => new THREE.Vector2(x, y)));
  for (const k of ['STANDBY ATTITUDE', 'AIRSPEED / MACH', 'ALTIMETER', 'CLOCK', 'BDHI', 'TID', 'UHF REMOTE', 'FUEL TOTALIZER', 'THREAT LIGHTS']) { const it = rat(k), p = new THREE.Path(); if (it.h) { p.moveTo(it.x - it.w / 2, it.y - it.h / 2); p.lineTo(it.x - it.w / 2, it.y + it.h / 2); p.lineTo(it.x + it.w / 2, it.y + it.h / 2); p.lineTo(it.x + it.w / 2, it.y - it.h / 2); p.closePath(); } else p.absarc(it.x, it.y, it.w / 2 - 0.002, 0, TAU, true); rface.holes.push(p); }
  const rfaceGeo = new THREE.ShapeGeometry(rface, 24); { const uv = rfaceGeo.attributes.uv; for (let i = 0; i < uv.count; i++) uv.setXY(i, uv.getX(i) / RPW + 0.5, (uv.getY(i) - RPY) / RPH + 0.5); }
  RP.add(new THREE.Mesh(rfaceGeo, new THREE.MeshLambertMaterial({ map: rart.tex, emissive: 0xffffff, emissiveMap: rart.tex, emissiveIntensity: 0.55 })));
  { const bk = new THREE.Mesh(new THREE.ShapeGeometry(new THREE.Shape(ROUT.map(([x, y]) => new THREE.Vector2(x, y)))), black); bk.position.z = -0.035; RP.add(bk); }
  box(0.94, 0.04, 0.14, hoodM, 0, rat('DDD PANEL').y - rat('DDD PANEL').h / 2 - 0.01, -0.05, RP, 0.3);   // the coaming lip over the instrument panels
  // TID (19): the 9-inch tube in its square bezel, the NAV CONTROL / DATA READOUT strip (18) above, the TID CONTROL panel (20) below
  { const b = rat('TID BEZEL'); box(b.w, b.h, 0.03, black, b.x, b.y, -0.012, RP); }
  const tidT = canvasTex(560, 560); const tidM = new THREE.Mesh(new THREE.CircleGeometry(rat('TID').w / 2, 48), new THREE.MeshBasicMaterial({ map: tidT.tex, toneMapped: false })); tidM.position.set(rat('TID').x, rat('TID').y, 0.012); RP.add(tidM);
  { const r = rat('TID').w / 2, ring = new THREE.Mesh(new THREE.RingGeometry(r, r + 0.012, 48), ringM); ring.position.set(rat('TID').x, rat('TID').y, 0.014); RP.add(ring); }
  const tid = { ...tidT, mesh: tidM };
  const NAVR = rat('NAV CONTROL / DATA READOUT'); box(NAVR.w, NAVR.h, 0.012, dark, NAVR.x, NAVR.y, 0.004, RP);
  const navRead = rect('navRead', NAVR.w - 0.03, NAVR.h - 0.012, 2400, NAVR.x, NAVR.y + 0.003, (c, W, H, S, A) => {   // six readout windows: HDG, TACAN, G/S, the hooked track's range, own lat / long
    c.fillStyle = '#1a1c1e'; c.fillRect(0, 0, W, H); const hd = Math.round((deg(A.heading()) + 360) % 360), gs = Math.round(Math.hypot(A.vel.x, A.vel.z) * 1.944), h = (S.tracks || []).find(t => t.hooked);
    const win = [['HDG', String(hd).padStart(3, '0')], ['TCN', S.carrier ? `${(S.carrier.dist / 1852).toFixed(0).padStart(3, '0')}` : '---'], ['GS', String(gs).padStart(3, '0')], ['TRK', h ? `${(h.range / 1852).toFixed(1)}` : '--.-'], ['LAT', `${(A.pos.z / 111000).toFixed(2)}`], ['LNG', `${(A.pos.x / 111000).toFixed(2)}`]];
    win.forEach(([k, v], i) => { const x = W * (0.04 + i * 0.16), w = W * 0.14; c.fillStyle = '#050505'; c.fillRect(x, H * 0.3, w, H * 0.6); txt(c, k, x + w / 2, H * 0.17, '#cfcdc0', H * 0.22); txt(c, S.power ? v : '', x + w / 2, H * 0.62, '#ffb040', H * 0.42, 'center', MONO); });
  }, RP, 1);
  for (const x of [-0.083, 0.077]) cyl(0.011, 0.012, 0.014, black, x, NAVR.y - 0.034, 0.007, RP, Math.PI / 2);   // its two knobs (trace px 718 / 1040, 785)
  const TCP = rat('TID CONTROL'); box(TCP.w, TCP.h, 0.012, dark, TCP.x, TCP.y, 0.004, RP);
  const tcpX = px => (px - 885) / RPX;
  for (const px of [790, 832, 874, 916, 958, 1000]) toggle('rio:tc' + px, RP, tcpX(px), (1045 - 1330) / RPX, 'TID CONTROL  (NOT SIMULATED)', hitsR, 0.02);   // the six display-option switches of the TID control panel
  button('rio:rng-', RP, tcpX(790), (1045 - 1400) / RPX, 0.026, 0.016, M(0x50565c), 'TID RANGE DOWN', hitsR); button('rio:rng+', RP, tcpX(975), (1045 - 1400) / RPX, 0.026, 0.016, M(0x50565c), 'TID RANGE UP', hitsR);
  button('rio:next', RP, tcpX(882), (1045 - 1400) / RPX, 0.03, 0.016, M(0x50565c), 'HOOK NEXT TRACK', hitsR);
  // DDD panel (17): hooded above the main face, the 5-inch scope in its window, the AWG-9 mode lights along the top, the radar knobs and switches as drawn
  const DDP = rat('DDD PANEL'), RD = new THREE.Group(); RD.position.set(DDP.x, DDP.y, -0.02); RD.rotation.x = 0.12; RP.add(RD);
  const ddart = canvasTex(Math.round(DDP.w * 2400), Math.round(DDP.h * 2400));
  plane(DDP.w, DDP.h, new THREE.MeshLambertMaterial({ map: ddart.tex, emissive: 0xffffff, emissiveMap: ddart.tex, emissiveIntensity: 0.55 }), 0, 0, 0, RD);
  box(DDP.w, DDP.h, 0.03, black, 0, 0, -0.016, RD);
  box(DDP.w + 0.04, 0.03, 0.16, hoodM, 0, DDP.h / 2 + 0.01, -0.06, RD, 0.15);   // the hood
  for (const s of [-1, 1]) box(0.02, DDP.h + 0.02, 0.1, hoodM, s * (DDP.w / 2 + 0.01), 0, -0.04, RD);   // and its cheeks
  const DDW = rat('DDD'), ddd = crt(DDW.w, DDW.h, 3000, DDW.x - DDP.x, DDW.y - DDP.y, RD);
  const ddX = px => (px - 880) / RPX, ddY = py => (400 - py) / RPX;
  for (const [px, py] of [[455, 265], [513, 265], [475, 378], [555, 378], [520, 448], [735, 545], [755, 340], [1035, 340], [1035, 465], [1025, 545]]) cyl(0.009, 0.011, 0.012, black, ddX(px), ddY(py), 0.006, RD, Math.PI / 2);
  for (const [px, py] of [[585, 260], [658, 260], [1105, 265], [1170, 265], [1140, 375]]) toggle('rio:dd' + px, RD, ddX(px), ddY(py), 'RADAR CONTROL  (NOT SIMULATED)', hitsR, 0.02);
  box(0.012, 0.12, 0.008, metal, ddX(650), ddY(415), 0.004, RD);   // the vertical slide control left of the scope
  const rLamps = {
    stt: lamp(RD, 0.022, 0.014, ddX(760), ddY(240), 0.002, 'STT', '#ffaa18', '#2e2408'), tws: lamp(RD, 0.022, 0.014, ddX(808), ddY(240), 0.002, 'TWS', '#3cff50', '#0e2410'),
    rws: lamp(RD, 0.022, 0.014, ddX(856), ddY(240), 0.002, 'RWS', '#3cff50', '#0e2410'), pd: lamp(RD, 0.022, 0.014, ddX(904), ddY(240), 0.002, 'PD', '#3cff50', '#0e2410'),
    pulse: lamp(RD, 0.022, 0.014, ddX(952), ddY(240), 0.002, 'PULSE', '#3cff50', '#0e2410'), acm: lamp(RD, 0.022, 0.014, ddX(1000), ddY(240), 0.002, 'ACM', '#3cff50', '#0e2410'),
  };
  // left instrument panel (13-16): standby attitude, UHF remote indicator, airspeed / Mach, altimeter
  const RGL = /** @type {any} */ ({ rasi: rgl('AIRSPEED / MACH'), ralt: rgl('ALTIMETER'), radi: rgl('STANDBY ATTITUDE'), rclk: rgl('CLOCK'), rbdhi: rgl('BDHI') });
  { const u = rat('UHF REMOTE'); rect('uhfRemote', u.w, u.h, 2400, u.x, u.y, (c, W, H, S) => { c.fillStyle = '#050505'; c.fillRect(0, 0, W, H); txt(c, S.power ? '243.00' : '', W / 2, H * 0.5, '#ffb040', H * 0.55, 'center', MONO); }, RP, 1); }
  // right instrument panel (22-26): clock, fuel quantity totalizer, threat advisory lights, BDHI, the canopy jettison handle
  { const f = rat('FUEL TOTALIZER'); rect('fuelTot', f.w, f.h, 2400, f.x, f.y, (c, W, H, S, A) => { c.fillStyle = '#16181a'; c.fillRect(0, 0, W, H); txt(c, 'TOTAL', W / 2, H * 0.14, '#cfcdc0', H * 0.14); const lb = A.fuel * LB; drum(c, W * 0.12, H * 0.3, W * 0.76, H * 0.4, Math.round(lb / 10) * 10, 5, lb < 2000 ? '#ffb040' : '#f2f2ea'); txt(c, 'LB', W / 2, H * 0.86, '#cfcdc0', H * 0.14); }, RP, 1); }
  const TL = rat('THREAT LIGHTS'), thrLamp = ['LAUNCH', 'SAM', 'AAA', 'AI', 'CW', 'MSL'].map((t, i) => lamp(RP, TL.w - 0.004, TL.h / 6 - 0.003, TL.x, TL.y + TL.h / 2 - TL.h / 12 - i * TL.h / 6, 0.004, t, i ? '#ffaa18' : '#ff2a14', i ? '#2e2408' : '#3a0e08'));
  rLamps.launch = thrLamp[0];
  { const cj = rat('CANOPY JETTISON'); const h = new THREE.Group(); h.position.set(cj.x, cj.y, 0.02); RP.add(h); box(0.012, cj.h - 0.03, 0.012, metal, 0, 0, 0, h); for (let i = 0; i < 4; i++) box(cj.w, 0.012, 0.03, i % 2 ? black : yellow, 0, cj.h / 2 - 0.02 - i * 0.012, 0.01, h); hit('rio:cjett', 0.05, cj.h, 0.06, cj.x, cj.y, 0.03, RP, 'CANOPY JETTISON HANDLE  (NOT SIMULATED)', hitsR); }
  // the knee panels: SYSTEM TEST - SYSTEM POWER (12) on the left, the CAUTION-ADVISORY panel (27, the pilot's captions repeated) on the right
  const KPL = rat('SYSTEM TEST / POWER'), KPR = rat('CAUTION ADVISORY');
  const kpArt = canvasTex(Math.round(KPL.w * 2400), Math.round(KPL.h * 2400));
  { const k = new THREE.Group(); k.position.set(KPL.x, KPL.y, 0.01); k.rotation.x = -0.2; RP.add(k); box(KPL.w, KPL.h, 0.03, dark, 0, 0, -0.016, k); plane(KPL.w, KPL.h, new THREE.MeshLambertMaterial({ map: kpArt.tex, emissive: 0xffffff, emissiveMap: kpArt.tex, emissiveIntensity: 0.55 }), 0, 0, 0.001, k);
    cyl(0.02, 0.022, 0.016, black, -0.03, 0.055, 0.008, k, Math.PI / 2); for (const x of [-0.035, 0.0, 0.035]) toggle('rio:st' + x, k, x, 0.0, 'SYSTEM POWER  (NOT SIMULATED)', hitsR, 0.02);
    const sw2 = new THREE.Group(); sw2.position.set(-0.03, -0.06, 0.006); k.add(sw2); box(0.016, 0.05, 0.016, yellow, 0, 0, 0.006, sw2); box(0.02, 0.012, 0.02, redM, 0, 0.03, 0.01, sw2); }   // the big ground-power / test selector and the guarded switch
  { const k = new THREE.Group(); k.position.set(KPR.x, KPR.y, 0.01); k.rotation.x = -0.2; RP.add(k); box(KPR.w + 0.012, KPR.h + 0.012, 0.03, dark, 0, 0, -0.016, k);
    plane(KPR.w, KPR.h - 0.028, new THREE.MeshBasicMaterial({ map: caut.tex, toneMapped: false }), 0, -0.014, 0.001, k);   // (one texture with the pilot's panel: tomcatplay lists the same captions for both seats)
    rLamps.mc = lamp(k, 0.05, 0.02, 0, KPR.h / 2 - 0.012, 0.002, 'MASTER|CAUTION', '#ffaa18', '#2e2408'); hit('mc', 0.06, 0.028, 0.03, 0, KPR.h / 2 - 0.012, 0.01, k, 'MASTER CAUTION RESET', hitsR); }
  // the vertical consoles: ARMAMENT (11) left, the ECM display (28, the ALR-45 azimuth scope repeated) right, angled in like the pilot's
  const ARM = rat('ARMAMENT'), ECM = rat('ECM DISPLAY PANEL'), ECS = rat('ECM DISPLAY');
  const VLr = new THREE.Group(), VRr = new THREE.Group(); VLr.position.set(ARM.x + 0.03, ARM.y, 0.03); VLr.rotation.y = 0.35; VRr.position.set(ECM.x - 0.035, ECM.y, 0.03); VRr.rotation.y = -0.35; RP.add(VLr, VRr);
  const armArt = canvasTex(Math.round(ARM.w * 2400), Math.round(ARM.h * 2400)), ecmArt = canvasTex(Math.round(ECM.w * 2400), Math.round(ECM.h * 2400));
  box(ARM.w, ARM.h, 0.03, dark, 0, 0, -0.016, VLr); plane(ARM.w, ARM.h, new THREE.MeshLambertMaterial({ map: armArt.tex, emissive: 0xffffff, emissiveMap: armArt.tex, emissiveIntensity: 0.55 }), 0, 0, 0.001, VLr);
  box(ECM.w, ECM.h, 0.03, dark, 0, 0, -0.016, VRr); plane(ECM.w, ECM.h, new THREE.MeshLambertMaterial({ map: ecmArt.tex, emissive: 0xffffff, emissiveMap: ecmArt.tex, emissiveIntensity: 0.55 }), 0, 0, 0.001, VRr);
  RGL.rrwr = [ECS.x - ECM.x, ECS.y - ECM.y, ECS.w];
  // armament panel: the missile type (PH / SP / SW) lights and select, STT lock, the LAUNCH button, the ACM jettison selector (drawn)
  Object.assign(rLamps, {
    ph: lamp(VLr, 0.03, 0.016, -0.04, 0.09, 0.002, 'PH', '#3cff50', '#0e2410'), sp: lamp(VLr, 0.03, 0.016, 0.0, 0.09, 0.002, 'SP', '#3cff50', '#0e2410'), sw: lamp(VLr, 0.03, 0.016, 0.04, 0.09, 0.002, 'SW', '#3cff50', '#0e2410'),
  });
  button('rio:wpn', VLr, 0.0, 0.06, 0.05, 0.016, M(0x50565c), 'WEAPON TYPE  PH / SP / SW', hitsR);
  button('rio:stt', VLr, -0.035, 0.01, 0.04, 0.018, M(0x50565c), 'STT LOCK / BREAK LOCK', hitsR);
  button('rio:launch', VLr, 0.035, 0.01, 0.034, 0.026, redM, 'MISSILE LAUNCH (RIO)', hitsR);
  cyl(0.02, 0.022, 0.016, black, -0.03, -0.05, 0.008, VLr, Math.PI / 2); cyl(0.012, 0.014, 0.012, black, 0.035, -0.05, 0.006, VLr, Math.PI / 2);
  for (const x of [-0.04, -0.013, 0.013, 0.04]) toggle('rio:arm' + x, VLr, x, -0.09, 'ARMAMENT  (NOT SIMULATED)', hitsR, 0.02);
  { const j = box(0.03, 0.03, 0.01, M(0xd0c020), -0.035, -0.12, 0.006, VLr); void j; }   // the hatched jettison selector cap
  const allLamps = [...Object.values(L), ...Object.values(rLamps), ...thrLamp, idx.hi, idx.on, idx.lo];
  // the hand control unit (21) on the pedestal between the RIO's knees, and his side consoles (items 1-10 left, 29-42 right)
  const hcu = new THREE.Group(); hcu.position.set(0, 0.36, -4.42); g.add(hcu); box(0.15, 0.1, 0.16, grey, 0, 0, 0, hcu); box(0.13, 0.012, 0.14, black, 0, 0.056, 0, hcu); box(0.04, 0.09, 0.05, black, 0, 0.1, -0.01, hcu, 0.25); box(0.02, 0.02, 0.03, M(0x9a0f0f), 0, 0.135, -0.03, hcu, 0.25);
  const RCON_W = 0.2, RCON_L = 0.6, RCON_PX = 1100;   // the console planes (console-local: x across, y forward); the canvases 220 x 660 px
  const rcon = [-1, 1].map(s => { const t = canvasTex(Math.round(RCON_W * RCON_PX), Math.round(RCON_L * RCON_PX)), p = new THREE.Group(); p.position.set(s * 0.44, 0.472, -3.95); p.rotation.x = -Math.PI / 2; g.add(p); plane(RCON_W, RCON_L, new THREE.MeshLambertMaterial({ map: t.tex, emissive: 0xffffff, emissiveMap: t.tex, emissiveIntensity: 0.55 }), 0, 0, 0.001, p); return { ...t, p, s }; });
  // fig. 1-4's key diagram: [legend, column (out / in / both / edge), from, to] as fractions of the console's length from its forward end
  const RCON_L_ITEMS = /** @type {[string, string, number, number][]} */ ([['10 EJECT CMD', 'out', 0.00, 0.08], ['9 RADAR IR/TV', 'out', 0.08, 0.30], ['8 COMPUTER ADDRESS', 'in', 0.00, 0.30], ['7 LIQ COOLING', 'out', 0.30, 0.40], ['6 TACAN', 'out', 0.40, 0.52], ['5 INTEGRATED CONTROL', 'in', 0.30, 0.66], ['4 ICS', 'out', 0.52, 0.62], ['3 COMM/NAV CMD', 'out', 0.62, 0.74], ['2 OXYGEN', 'both', 0.74, 0.87], ['1 G VALVE', 'both', 0.87, 1.00]]);
  const RCON_R_ITEMS = /** @type {[string, string, number, number][]} */ ([['30 ECM DISPLAY CTL', 'out', 0.00, 0.12], ['29 DDI', 'in', 0.00, 0.12], ['32 ECM CONTROL', 'out', 0.12, 0.26], ['31 DATA LINK / INT LT', 'in', 0.12, 0.26], ['33 DECM', 'out', 0.26, 0.36], ['35 IFF TRANSPONDER', 'in', 0.26, 0.48], ['36 CHAFF / FLARE', 'out', 0.36, 0.48], ['38 ALE-29A PROGRAMMER', 'out', 0.48, 0.62], ['37 AA1 CONTROL', 'in', 0.48, 0.62], ['39 IFF ANT TEST', 'in', 0.62, 0.70], ['40 RADAR BEACON', 'in', 0.70, 0.78], ['41 KY-28', 'out', 0.70, 0.86], ['42 ELEC PWR TEST', 'in', 0.78, 1.00]]);
  let cmWin = null;   // the CHAFF / FLARE panel's counter window (ngc/look-sams draws the counts there)
  // the command eject selector (item 10 EJECT COMMAND PANEL, forward outboard on the left console) and the defog lever (34) on the right console's edge
  const cmdSel = toggle('rio:cmd', rcon[0].p, -0.07, RCON_L / 2 - 0.025, 'COMMAND EJECT SELECTOR  MCO / RIO ONLY', hitsR, 0.03);
  { const lv = new THREE.Group(); lv.position.set(0.105, RCON_L / 2 - 0.35 * RCON_L, 0.0); rcon[1].p.add(lv); box(0.008, 0.06, 0.008, metal, 0, 0, 0.03, lv); box(0.022, 0.012, 0.012, M(0xd0d0c8), 0, 0.03, 0.055, lv); }
  hit('eject', 0.24, 0.1, 0.12, 0, 1.19, -3.8, g, 'EJECT  -  FACE CURTAIN (CLICK TWICE)', hitsR);   // the RIO's face curtain over his headbox
  // the RIO as the pilot sees him over his shoulder (hidden in the back seat: that is you): torso in the harness, the
  // white helmet with the visor down and the oxygen mask, the right hand on the hand control unit, the left on the
  // console; his head works the TID, then checks six
  const rioFig = new THREE.Group(); rioFig.name = 'rioFig'; g.add(rioFig);
  const harn = M(0x2a2c22), maskM = M(0x3a3d40), visM = new THREE.MeshLambertMaterial({ color: 0x1a2430, emissive: 0x0a1018 });
  const rioHead = new THREE.Group(); rioHead.position.set(0, 1.1, -4.06); rioFig.add(rioHead);   // the classic head's pivot (update() turns it)
  // (ngc/qa-sweep) RENDERKIT figures on: the RIO is the shared person too, and his head still works the TID and checks six:
  // crewfig bakes the head pose into the one geometry (headYaw / look), so the same man is baked at a few head poses and
  // update() shows the one nearest the old pivot's angle. Built on the first look at him (seat change), not at start.
  const rioPoses = /** @type {{ yaw: number, down: boolean, mesh: THREE.Mesh }[]} */ ([]);
  const buildRioPoses = () => {
    const mk = (headYaw, look) => { const m = person(5, FIG_RIO, { headYaw, look }); m.name = 'rioPerson'; m.visible = false; rioFig.add(m); return m; };
    rioPoses.push({ yaw: 0, down: true, mesh: mk(0, 'down') });
    for (const y of [-0.9, -0.45, 0, 0.45, 0.9]) rioPoses.push({ yaw: y, down: false, mesh: mk(y, undefined) });
  };
  if (!FIG) {
  box(0.42, 0.46, 0.26, suit, 0, 0.78, -3.97, rioFig); box(0.44, 0.1, 0.26, suit, 0, 0.98, -3.97, rioFig);   // torso, shoulders
  for (const s of [-1, 1]) box(0.05, 0.47, 0.012, harn, s * 0.1, 0.8, -4.105, rioFig);   // harness straps
  box(0.3, 0.06, 0.012, harn, 0, 0.66, -4.105, rioFig); box(0.12, 0.08, 0.06, M(0x6b6f60), 0.13, 0.84, -4.12, rioFig);   // lap belt, survival vest pocket
  limb(V3(0, 1.0, -3.98), V3(0, 1.06, -4.04), 0.055, suit, rioFig);   // neck
  { const hm = new THREE.Mesh(new THREE.SphereGeometry(0.135, 14, 10), helmW); hm.scale.set(1, 1.05, 1.12); rioHead.add(hm);
    const vz = new THREE.Mesh(new THREE.SphereGeometry(0.138, 14, 8, -Math.PI * 0.42 - Math.PI / 2, Math.PI * 0.84, Math.PI * 0.32, Math.PI * 0.26), visM); vz.scale.set(1, 1.05, 1.12); rioHead.add(vz);
    box(0.03, 0.02, 0.2, M(0xc8a020), 0, 0.13, 0.0, rioHead);   // the squadron stripe over the helmet
    cyl(0.04, 0.055, 0.08, maskM, 0, -0.06, -0.12, rioHead, -1.2); limb(V3(0, -0.09, -0.14), V3(0.06, -0.3, -0.06), 0.014, maskM, rioHead); }   // oxygen mask and hose
  for (const s of [-1, 1]) {   // arms: right to the hand control unit, left onto the console
    const sh = V3(s * 0.23, 0.96, -3.98), el = V3(s * 0.27, 0.66, -4.12), hd = s > 0 ? V3(0.03, 0.48, -4.40) : V3(-0.34, 0.52, -4.18);
    limb(sh, el, 0.045, suit, rioFig); limb(el, hd, 0.038, suit, rioFig); const gl = box(0.06, 0.05, 0.08, glove, hd.x, hd.y, hd.z, rioFig); gl.rotation.y = s * 0.3;
  }
  }   // (the classic RIO; the legs below are the back-seater's own, drawn either way)
  for (const s of [-1, 1]) { const hip = V3(s * 0.12, 0.43, -3.86), knee = V3(s * 0.16, 0.5, -4.4), ank = V3(s * 0.17, -0.08, -4.62); limb(hip, knee, 0.075, suit); limb(knee, ank, 0.058, suit); box(0.1, 0.09, 0.24, black, s * 0.17, -0.12, -4.68).rotation.x = -0.35; }

  // ================================================================ hover marker
  const hov = new THREE.LineSegments(new THREE.EdgesGeometry(new THREE.BoxGeometry(1, 1, 1)), new THREE.LineBasicMaterial({ color: 0xffd040, depthTest: false, transparent: true })); hov.renderOrder = 9; hov.visible = false; hov.matrixAutoUpdate = false; g.add(hov);

  // ================================================================ static panel art
  function drawArt() {
    const c = art.ctx, W = 1100, H = 660, px = x => (x + PW / 2) * 1000, py = y => (PH / 2 - y) * 1000;
    c.fillStyle = '#353b40'; c.fillRect(0, 0, W, H);
    // panel sections with screw heads (the F-14's grey panels), white placard lettering
    const sect = (x0, y0, x1, y1) => { c.fillStyle = '#3a4046'; c.fillRect(px(x0), py(y1), (x1 - x0) * 1000, (y1 - y0) * 1000); c.strokeStyle = '#22272b'; c.lineWidth = 3; c.strokeRect(px(x0), py(y1), (x1 - x0) * 1000, (y1 - y0) * 1000); c.fillStyle = '#80868c'; for (const [sx, sy] of [[x0 + 0.008, y0 + 0.008], [x1 - 0.008, y0 + 0.008], [x0 + 0.008, y1 - 0.008], [x1 - 0.008, y1 - 0.008]]) { c.beginPath(); c.arc(px(sx), py(sy), 3, 0, TAU); c.fill(); } };
    sect(-0.335, 0.03, -0.125, 0.255); sect(0.125, 0.03, 0.335, 0.255); sect(-0.118, 0.224, 0.118, 0.33); sect(-0.33, -0.215, -0.115, 0.03); sect(0.115, -0.215, 0.33, 0.03); sect(-0.115, -0.25, 0.115, 0.03);
    c.fillStyle = '#e6e2cf'; c.textAlign = 'center'; c.textBaseline = 'middle';
    const lab = (t, x, y, s = 12, col = '#e6e2cf') => { c.fillStyle = col; c.font = `bold ${s}px ${SANS}`; c.fillText(t, px(x), py(y)); };
    // placards by each traced item (NATOPS legend names, shortened as stencilled)
    const L1 = { 'VERTICAL VELOCITY': 'VERT VEL', 'AIRSPEED / MACH': 'AIRSPEED/MACH', 'ALTIMETER': 'ALT', 'RADAR ALTIMETER': 'RADAR ALT', 'STANDBY ATTITUDE': 'STBY ATT', 'WING SWEEP': 'WING SWEEP', 'ACCELEROMETER': 'ACCEL', 'BDHI': 'BDHI', 'CLOCK': 'CLOCK', 'NOZZLE POSITION': 'NOZ L', 'NOZZLE POSITION R': 'NOZ R', 'OIL PRESSURE': 'OIL', 'HYDRAULIC PRESSURE': 'HYD', 'RPM': 'RPM', 'TIT': 'TIT', 'FUEL FLOW': 'FF', 'ENGINE PRESSURE RATIO': 'EPR', 'LIQUID OXYGEN': 'LOX', 'CABIN PRESSURE ALTIMETER': 'CABIN ALT', 'ANGLE OF ATTACK': 'AOA' };
    for (const [k, t] of Object.entries(L1)) { const it = TR[k]; lab(t, it.x, it.y - (it.h || it.w) / 2 - 0.007, 7); }
    lab('MASTER ARM', -0.07, 0.228, 6); lab('WPN', 0.0, 0.232, 6); lab('JETT', 0.065, 0.232, 6); lab('F-14A', 0, 0.322, 8, '#cfd0c8');
    MODES.forEach((m, i) => lab(m, -0.09 + i * 0.04, 0.307, 6));
    c.fillStyle = '#2a2e32'; c.fillRect(px(-0.545), py(-0.3), 120, 26); lab('F-14A', -0.485, -0.315, 13, '#cfd0c8');
    art.tex.needsUpdate = true;
    // the side consoles: grey Dzus panels (console-local metres: x across, y forward), white placards by each control
    const cx = x => (x + 0.1) / 0.2 * 220, cy = y => (0.345 - y) / 0.69 * 760;
    const consoleArt = (cv, panels, labels) => {
      const x = cv.ctx; x.fillStyle = '#2a2e32'; x.fillRect(0, 0, 220, 760);
      for (const [y1, y0, title] of panels) {
        const a = cy(y1), b = cy(y0); x.fillStyle = '#3a4046'; x.fillRect(6, a + 3, 208, b - a - 6); x.strokeStyle = '#1c2024'; x.lineWidth = 3; x.strokeRect(6, a + 3, 208, b - a - 6);
        x.fillStyle = '#80868c'; for (const [sx, sy] of [[13, a + 10], [207, a + 10], [13, b - 10], [207, b - 10]]) { x.beginPath(); x.arc(sx, sy, 3, 0, TAU); x.fill(); }
        if (title) { x.fillStyle = '#e6e2cf'; x.font = `bold 14px ${SANS}`; x.textAlign = 'center'; x.textBaseline = 'middle'; x.fillText(title, 110, a + 16); }
      }
      for (const [t, lx, ly, s = 11] of labels) { x.fillStyle = '#e6e2cf'; x.font = `bold ${s}px ${SANS}`; x.textAlign = 'center'; x.textBaseline = 'middle'; x.fillText(t, cx(lx), cy(ly)); }
      cv.tex.needsUpdate = true;
    };
    consoleArt(conL, [[0.345, 0.2, ''], [0.2, -0.165, ''], [-0.165, -0.345, 'AFCS']], [
      ['FLAPS', -0.05, 0.325, 12], ['UP', -0.08, 0.27], ['DN', -0.08, 0.235], ['FUEL', 0.05, 0.325, 12], ['DUMP', 0.05, 0.305, 10], ['OFF', 0.05, 0.235],
      ['THROTTLES', 0, 0.185, 12], ['MAX', -0.075, 0.135, 9], ['MIL', -0.075, 0.082, 9], ['IDLE', -0.075, -0.11, 9], ['OFF', -0.075, -0.14, 9],
      ['L', -0.032, -0.155, 10], ['R', 0.026, -0.155, 10],
      ['PITCH', -0.07, -0.185, 9], ['ROLL', -0.035, -0.185, 9], ['YAW', 0.0, -0.185, 9], ['STAB AUG', -0.035, -0.248, 9], ['AUTOPILOT', -0.05, -0.322, 9], ['ALT', -0.005, -0.322, 9],
      ['VEC/PCD', 0.06, -0.215, 8], ['ACL', 0.06, -0.29, 8]]);
    consoleArt(conR, [[0.345, 0.225, 'ELEC POWER'], [0.225, 0.105, 'ENG START'], [0.105, -0.165, ''], [-0.165, -0.345, 'ECS']], [
      ['L GEN', -0.055, 0.25, 9], ['R GEN', -0.015, 0.25, 9], ['EMERG', 0.045, 0.255, 9], ['NORM', -0.035, 0.315, 9],
      ['ENG CRANK', -0.02, 0.2, 10], ['L', -0.05, 0.135, 11], ['OFF', -0.02, 0.13, 9], ['R', 0.01, 0.135, 11], ['AIR', 0.06, 0.2, 9], ['SOURCE', 0.06, 0.188, 8],
      ['EXT LTS', -0.05, 0.085, 10], ['CANOPY', 0.04, 0.085, 10], ['OPEN', 0.04, -0.015, 9], ['PARK BRAKE', -0.02, -0.07, 10],
      ['CABIN TEMP', -0.04, -0.21, 9], ['OXYGEN', 0.04, -0.21, 9], ['ON', 0.04, -0.3, 9], ['RAM AIR', -0.04, -0.3, 9]]);
    { const x = conR.ctx; for (const [kx, ky] of [[-0.04, -0.255], [0.04, -0.255]]) { x.fillStyle = '#16181a'; x.beginPath(); x.arc(cx(kx), cy(ky), 15, 0, TAU); x.fill(); x.strokeStyle = '#6a7076'; x.lineWidth = 2; x.stroke(); x.strokeStyle = '#e6e2cf'; x.beginPath(); x.moveTo(cx(kx), cy(ky)); x.lineTo(cx(kx) + 8, cy(ky) - 10); x.stroke(); } conR.tex.needsUpdate = true; }
    { const x = conL.ctx; for (const kx of [0.06]) for (const ky of [-0.235, -0.31]) { x.fillStyle = '#d6d6ce'; x.fillRect(cx(kx) - 7, cy(ky) - 5, 14, 10); } conL.tex.needsUpdate = true; }
    drawRioArt();
  }
  // (ngc/look-tomcat-2) the RIO's panel art: fig. 1-4's legends as placards on the traced faces (the main face at
  // 1200 px/m, the DDD / knee / vertical panels at 2400), the side consoles as the key diagram's Dzus panels
  function drawRioArt() {
    const sect = (c, x0, y0, x1, y1, title, ts = 12) => { c.fillStyle = '#3a4046'; c.fillRect(x0, y0, x1 - x0, y1 - y0); c.strokeStyle = '#1c2024'; c.lineWidth = 3; c.strokeRect(x0, y0, x1 - x0, y1 - y0); c.fillStyle = '#80868c'; for (const [sx, sy] of [[x0 + 8, y0 + 8], [x1 - 8, y0 + 8], [x0 + 8, y1 - 8], [x1 - 8, y1 - 8]]) { c.beginPath(); c.arc(sx, sy, 3, 0, TAU); c.fill(); } if (title) { c.fillStyle = '#e6e2cf'; c.font = `bold ${ts}px ${SANS}`; c.textAlign = 'center'; c.textBaseline = 'middle'; c.fillText(title, (x0 + x1) / 2, y0 + 14); } };
    const lab = (c, t, x, y, s = 9, col = '#e6e2cf') => { c.fillStyle = col; c.font = `bold ${s}px ${SANS}`; c.textAlign = 'center'; c.textBaseline = 'middle'; c.fillText(t, x, y); };
    const knob = (c, x, y, r = 10) => { c.fillStyle = '#16181a'; c.beginPath(); c.arc(x, y, r, 0, TAU); c.fill(); c.strokeStyle = '#6a7076'; c.lineWidth = 2; c.stroke(); c.strokeStyle = '#e6e2cf'; c.beginPath(); c.moveTo(x, y); c.lineTo(x + r * 0.7, y - r * 0.6); c.stroke(); };
    const win = (c, x, y, w, h, t, s = 9) => { c.fillStyle = '#050505'; c.fillRect(x, y, w, h); lab(c, t, x + w / 2, y + h / 2, s, '#ffb040'); };
    { const c = rart.ctx, px = x => (x + RPW / 2) * 1200, py = y => (RPY + RPH / 2 - y) * 1200; c.fillStyle = '#353b40'; c.fillRect(0, 0, 1104, 600);
      sect(c, px(-0.44), py(0.265), px(-0.17), py(0.03)); sect(c, px(0.17), py(0.265), px(0.445), py(0.03)); sect(c, px(-0.16), py(0.2), px(0.16), py(-0.18));
      const L = { 'STANDBY ATTITUDE': 'STBY ATT', 'UHF REMOTE': 'UHF REMOTE', 'AIRSPEED / MACH': 'AIRSPEED/MACH', 'ALTIMETER': 'ALT', 'CLOCK': 'CLOCK', 'FUEL TOTALIZER': 'FUEL QTY', 'THREAT LIGHTS': 'THREAT', 'BDHI': 'BDHI', 'CANOPY JETTISON': 'CANOPY JETT', 'TID': 'TID', 'NAV CONTROL / DATA READOUT': 'NAV CONTROL', 'TID CONTROL': 'TID CONTROL' };
      for (const [k, t] of Object.entries(L)) { const it = RT[k]; lab(c, t, px(it.x), py(it.y + (it.h || it.w) / 2 + 0.008), 8); }
      { const u = RT['UHF PLACARD']; c.fillStyle = '#1d2023'; c.fillRect(px(u.x - u.w / 2), py(u.y + u.h / 2), u.w * 1200, u.h * 1200); lab(c, 'UHF  AN/ARC-159', px(u.x), py(u.y), 8); }
      lab(c, 'AN/AWG-9', px(0), py(-0.19), 10, '#cfd0c8'); lab(c, 'F-14A', px(0.44), py(0.28), 8, '#cfd0c8');
      rart.tex.needsUpdate = true; }
    { const c = ddart.ctx, W = ddart.w, H = ddart.h, px = x => (x + DDP.w / 2) * 2400, py = y => (DDP.h / 2 - y) * 2400; c.fillStyle = '#2a2e32'; c.fillRect(0, 0, W, H);
      sect(c, px(-0.235), py(0.088), px(-0.06), py(-0.088), 'RADAR'); sect(c, px(-0.055), py(0.088), px(0.08), py(-0.088), 'DDD'); sect(c, px(0.085), py(0.088), px(0.235), py(-0.088), 'AWG-9');
      for (const [x, y, t] of /** @type {[number, number, string][]} */ ([[455, 265, 'ELEV'], [513, 265, 'AZ'], [475, 378, 'GAIN'], [555, 378, 'RANGE'], [520, 448, 'VIDEO'], [755, 340, 'BRT'], [735, 545, 'ASPECT'], [1035, 340, 'PRF'], [1035, 465, 'PD/PULSE'], [1025, 545, 'MLC']])) lab(c, t, px(ddX(x)), py(ddY(y) + 0.016), 8);
      for (const [x, y, t] of /** @type {[number, number, string][]} */ ([[585, 260, 'XMIT'], [658, 260, 'STBY'], [1105, 265, 'IFF'], [1170, 265, 'VC'], [1140, 375, 'JAM']])) lab(c, t, px(ddX(x)), py(ddY(y) + 0.018), 8);
      for (const [x, t] of /** @type {[number, string][]} */ ([[1150, 'TGT'], [1190, 'SZ'], [1230, 'ALT']])) { win(c, px(ddX(x)) - 16, py(ddY(500)) - 9, 32, 18, '00', 8); lab(c, t, px(ddX(x)), py(ddY(500)) - 16, 7); }
      ddart.tex.needsUpdate = true; }
    const panel = (t, title, items, knobs = []) => { const c = t.ctx, W = t.w, H = t.h; c.fillStyle = '#2a2e32'; c.fillRect(0, 0, W, H); sect(c, 4, 4, W - 4, H - 4, title, 11); for (const [tx, u, v, s = 8] of items) lab(c, tx, W * u, H * v, s); for (const [u, v, r] of knobs) knob(c, W * u, H * v, r); t.tex.needsUpdate = true; };
    panel(kpArt, 'SYSTEM TEST', [['PWR', 0.25, 0.3], ['TEST', 0.7, 0.3], ['L', 0.21, 0.42], ['R', 0.5, 0.42], ['ESS', 0.79, 0.42], ['ON', 0.5, 0.58], ['OFF', 0.5, 0.68], ['GND PWR', 0.25, 0.9], ['SYSTEM POWER', 0.5, 0.95, 7]], [[0.7, 0.25, 12]]);
    panel(armArt, 'ARMAMENT', [['MISSILE PREP', 0.5, 0.14, 8], ['PH', 0.2, 0.36], ['SP', 0.5, 0.36], ['SW', 0.8, 0.36], ['SELECT', 0.5, 0.52, 7], ['STT', 0.22, 0.6, 7], ['LAUNCH', 0.78, 0.6, 7], ['MSL MODE', 0.25, 0.72, 7], ['SELECT', 0.75, 0.72, 7], ['NORM', 0.3, 0.9, 7], ['BORE', 0.5, 0.9, 7], ['ACM', 0.7, 0.9, 7], ['JETT', 0.25, 0.95, 7]]);
    panel(ecmArt, 'ECM DISPLAY', [['ALR-45', 0.5, 0.11, 9], ['AUD', 0.2, 0.92, 8], ['BRT', 0.5, 0.92, 8], ['DIM', 0.8, 0.92, 8]], [[0.2, 0.84, 10], [0.5, 0.84, 10], [0.8, 0.84, 10]]);
    const WINS = { 6: 'CH 071X', 29: '00.0', 35: '3 / 7700', 3: '243.00', 31: 'ADR 012' };
    rcon.forEach(t => {
      const c = t.ctx, W = t.w, H = t.h, items = t.s < 0 ? RCON_L_ITEMS : RCON_R_ITEMS; c.fillStyle = '#30353a'; c.fillRect(0, 0, W, H);
      for (const [name, col, f0, f1] of items) {
        if (col === 'edge') continue;
        const out = t.s < 0 ? [2, W / 2 - 2] : [W / 2 + 2, W - 2], inn = t.s < 0 ? [W / 2 + 2, W - 2] : [2, W / 2 - 2], [x0, x1] = col === 'both' ? [2, W - 2] : col === 'out' ? out : inn, y0 = f0 * H + 2, y1 = f1 * H - 2;
        const num = name.split(' ')[0], legend = name.slice(num.length + 1), w = x1 - x0, h = y1 - y0; sect(c, x0, y0, x1, y1, legend, legend.length > 12 ? 8 : 9);
        lab(c, num, x0 + 10, y1 - 9, 7, '#9aa0a6');
        if (WINS[num]) win(c, x0 + 8, y0 + 24, w - 16, 16, WINS[num], 9);
        if (num === '36') { cmWin = { x: x0 + 8, y: y0 + 24, w: w - 16, h: 16 }; win(c, cmWin.x, cmWin.y, cmWin.w, cmWin.h, '', 9); }
        if (h > 44) { const ky = y0 + h * (WINS[num] || num === '36' ? 0.72 : 0.6); knob(c, x0 + w * 0.28, ky, Math.min(9, h * 0.14)); knob(c, x1 - w * 0.28, ky, Math.min(9, h * 0.14)); }
      }
      t.tex.needsUpdate = true;
    });
  }
  drawArt();
  let cmKey = '';   // (ngc/look-sams)

  // ================================================================ gauges (faces pre-rendered, dynamic parts drawn live)
  const V = { ias: 0, mach: 0, alt: 0, vsi: 0, g: 1, aoa: 0, sweep: 20, cmd: 20, p: 0, r: 0, rpm: [0, 0], tit: [0, 0], ff: [0, 0], noz: [0, 0], oil: [0, 0], fuel: 0, flap: 0, slat: 0 };
  const flaky = (S, i) => S.avionics < 0.4 && ((performance.now() / 700 + i * 1.7) % 3) < 1.2;
  const asiMap = v => v <= 100 ? v / 100 * 30 : v <= 400 ? 30 + (v - 100) / 300 * 180 : 210 + Math.min(v - 400, 450) / 450 * 120;   // expanded 100-400 kt
  gauge('asi', 256, (c, W) => { const R = W / 2; faceBg(c, W); for (let v = 0; v <= 850; v += 10) { const maj = v % 50 === 0; if (v > 400 && v % 50) continue; radial(c, R, asiMap(v), '#ecebe2', R * (maj ? 0.74 : 0.84), R * 0.93, maj ? R * 0.04 : R * 0.02); }
    for (const v of [100, 150, 200, 250, 300, 350, 400, 500, 600, 700, 800]) { const [x, y] = P2(R, R * 0.58, asiMap(v)); txt(c, String(v / 10), x, y, '#ecebe2', R * 0.15); }
    txt(c, 'KNOTS', R, R * 1.36, '#cfcdc0', R * 0.1); c.fillStyle = '#000'; c.fillRect(R * 0.62, R * 1.12, R * 0.76, R * 0.26); },
  (c, W, S, G) => { const R = W / 2; if (flaky(S, G.i)) { offFlag(c, W); return; } txt(c, V.mach.toFixed(2), R, R * 1.25, '#f2f2ea', R * 0.2, 'center', MONO); txt(c, 'MACH', R, R * 0.7, '#cfcdc0', R * 0.1); needle(c, R, asiMap(V.ias), R * 0.86); hub(c, R, 0.1); });
  // wing sweep: 20 .. 68 (and OVER 75) over 270°; the position needle and the command bug
  const swMap = lin(20, -120, 75, 140);
  gauge('sweep', 256, (c, W) => { const R = W / 2; faceBg(c, W); for (let v = 20; v <= 68; v += 4) radial(c, R, swMap(v), '#ecebe2', R * (v % 8 === 4 ? 0.8 : 0.72), R * 0.93, R * 0.035); for (const v of [20, 28, 36, 44, 52, 60, 68]) { const [x, y] = P2(R, R * 0.56, swMap(v)); txt(c, String(v), x, y, '#ecebe2', R * 0.15); }
    band(c, R, swMap(68.5), swMap(75), '#d8d0b0', R * 0.86, R * 0.1); const [ox, oy] = P2(R, R * 0.56, swMap(74)); txt(c, 'OV', ox, oy, '#ecebe2', R * 0.14); txt(c, 'SWEEP', R, R * 1.42, '#cfcdc0', R * 0.1); },
  (c, W, S) => { const R = W / 2, sw = S.sweep || {}; c.fillStyle = '#000'; c.fillRect(R * 0.58, R * 1.12, R * 0.84, R * 0.24); txt(c, (sw.mode || 'AUTO').toUpperCase(), R, R * 1.24, sw.mode === 'EMER' || sw.mode === 'OVER' ? '#ff6040' : sw.mode === 'MAN' ? '#ffd060' : '#f2f2ea', R * 0.16);
    const [bx, by] = P2(R, R * 0.93, swMap(V.cmd)); c.fillStyle = '#ff9a20'; c.beginPath(); c.arc(bx, by, R * 0.08, 0, TAU); c.fill(); txt(c, 'C', bx, by, '#111', R * 0.11);
    needle(c, R, swMap(V.sweep), R * 0.84); hub(c, R, 0.1); });
  // accelerometer: -4 .. +10 g, main needle and the two tell-tales (max / min since reset)
  const gMap = lin(-4, -150, 10, 150);
  gauge('gmeter', 256, (c, W) => dialFace(c, W, { map: gMap, v0: -4, v1: 10, major: 2, minor: 1, labels: [-4, -2, 0, 2, 4, 6, 8, 10].map(v => [v, String(v)]), reds: [-3, 7.5], title: 'G' , ty: 1.3 }),
    (c, W, S) => { const R = W / 2; needle(c, R, gMap(S.gmax ?? 1), R * 0.8, '#d0a040', R * 0.05, 0.1); needle(c, R, gMap(S.gmin ?? 1), R * 0.8, '#d0a040', R * 0.05, 0.1); needle(c, R, gMap(V.g), R * 0.86); hub(c, R, 0.1); });
  // flap / slat position: two vertical bars in a dial
  gauge('flap', 192, (c, W) => { const R = W / 2; faceBg(c, W); txt(c, 'SLAT', R * 0.6, R * 0.32, '#cfcdc0', R * 0.15); txt(c, 'FLAP', R * 1.4, R * 0.32, '#cfcdc0', R * 0.15); for (const x of [0.6, 1.4]) { c.strokeStyle = '#ecebe2'; c.lineWidth = 2; c.strokeRect(R * x - R * 0.13, R * 0.48, R * 0.26, R * 1.0); for (let k = 0; k <= 4; k++) { const y = R * 0.48 + k * R * 0.25; c.beginPath(); c.moveTo(R * x + R * 0.15, y); c.lineTo(R * x + R * 0.24, y); c.stroke(); } } txt(c, 'UP', R, R * 0.52, '#ecebe2', R * 0.12); txt(c, 'DN', R, R * 1.44, '#ecebe2', R * 0.12); },
    (c, W) => { const R = W / 2; c.fillStyle = '#f2f2ea'; c.fillRect(R * 0.49, R * 0.5, R * 0.22, R * 0.96 * V.slat + 2); c.fillRect(R * 1.29, R * 0.5, R * 0.22, R * 0.96 * V.flap + 2); }, VL, GLV);
  // altimeter: counter-pointer (needle = hundreds, drum = thousands)
  gauge('alt', 256, (c, W) => dialFace(c, W, { map: lin(0, 0, 1000, 360), v0: 0, v1: 980, major: 100, minor: 20, labels: [0, 1, 2, 3, 4, 5, 6, 7, 8, 9].map(k => [k * 100, String(k)]), lr: 0.6 }),
    (c, W, S, G) => { const R = W / 2; if (flaky(S, G.i)) { offFlag(c, W); return; } drum(c, R * 0.5, R * 0.72, R * 1.0, R * 0.28, Math.floor(Math.max(0, V.alt) / 100), 3); txt(c, 'FT', R, R * 1.3, '#cfcdc0', R * 0.1); needle(c, R, (Math.max(0, V.alt) % 1000) / 1000 * 360, R * 0.86); hub(c, R, 0.1); });
  // VSI: +-6000 ft/min, expanded near zero
  const vsiMap = v => { const s = Math.sign(v), a = Math.min(6000, Math.abs(v)); return -90 + s * (a <= 1000 ? a / 1000 * 70 : a <= 2000 ? 70 + (a - 1000) / 1000 * 40 : 110 + (a - 2000) / 4000 * 60); };
  gauge('vsi', 224, (c, W) => { const R = W / 2; faceBg(c, W); for (const v of [-6000, -4000, -2000, -1000, -500, 0, 500, 1000, 2000, 4000, 6000]) radial(c, R, vsiMap(v), '#ecebe2', R * 0.74, R * 0.93, R * 0.04); for (const [v, t] of [[0, '0'], [1000, '1'], [2000, '2'], [4000, '4'], [6000, '6'], [-1000, '1'], [-2000, '2'], [-4000, '4']]) { const [x, y] = P2(R, R * 0.58, vsiMap(v)); txt(c, t, x, y, '#ecebe2', R * 0.17); } txt(c, 'UP', R * 1.0, R * 0.62, '#cfcdc0', R * 0.1); txt(c, 'DN', R * 1.0, R * 1.38, '#cfcdc0', R * 0.1); txt(c, 'x1000', R * 1.35, R, '#cfcdc0', R * 0.1); },
    (c, W) => { const R = W / 2; needle(c, R, vsiMap(V.vsi), R * 0.86); hub(c, R, 0.1); });
  const adiDyn = (c, W, S, G) => {
    const R = W / 2; c.clearRect(0, 0, W, W); if (S.stbyOff) { faceBg(c, W); offFlag(c, W); return; } const ppd = R * 0.024;
    c.save(); c.beginPath(); c.arc(R, R, R * 0.97, 0, TAU); c.clip(); c.translate(R, R); c.rotate(-V.r);
    const off = clamp(V.p / D2R, -60, 60) * ppd;
    c.fillStyle = '#5a8cc0'; c.fillRect(-W, -2 * W + off, 2 * W, 2 * W); c.fillStyle = '#2a2a2a'; c.fillRect(-W, off, 2 * W, 2 * W);   // grey / black ball (1980 standby)
    c.strokeStyle = '#fff'; c.lineWidth = R * 0.03; c.beginPath(); c.moveTo(-W, off); c.lineTo(W, off); c.stroke(); c.lineWidth = R * 0.018;
    for (let p = -30; p <= 30; p += 10) if (p) { const y = off - p * ppd, w = R * 0.24; c.beginPath(); c.moveTo(-w, y); c.lineTo(w, y); c.stroke(); }
    c.restore(); c.fillStyle = '#111'; c.beginPath(); c.arc(R, R, R, 0, TAU); c.arc(R, R, R * 0.82, 0, TAU, true); c.fill();
    for (const a of [-60, -30, 30, 60]) radial(c, R, a, '#ecebe2', R * 0.82, R * 0.96, R * 0.03);
    c.strokeStyle = '#ff9a20'; c.lineWidth = R * 0.07; c.beginPath(); c.moveTo(R * 0.45, R); c.lineTo(R * 0.8, R); c.lineTo(R * 0.9, R * 1.1); c.moveTo(R * 1.55, R); c.lineTo(R * 1.2, R); c.lineTo(R * 1.1, R * 1.1); c.stroke();
  }; gauge('adi', 224, null, adiDyn);
  gauge('clock', 160, (c, W) => dialFace(c, W, { map: lin(0, 0, 60, 360), v0: 0, v1: 59, major: 5, minor: 1, labels: [[0, '12'], [15, '3'], [30, '6'], [45, '9']], ls: 0.22 }),
    (c, W) => { const R = W / 2, t = new Date(), h = t.getHours() % 12 + t.getMinutes() / 60, m = t.getMinutes() + t.getSeconds() / 60; needle(c, R, h * 30, R * 0.5, '#f2f2ea', R * 0.1); needle(c, R, m * 6, R * 0.8, '#f2f2ea', R * 0.07); needle(c, R, t.getSeconds() * 6, R * 0.85, '#e8a020', R * 0.025); hub(c, R, 0.1); });
  // engines
  const rpmMap = lin(0, -135, 110, 135), titMap = lin(0, -135, 1300, 135), ffMap = lin(0, -135, 12, 135), nozMap = lin(0, -120, 100, 120), oilMap = lin(0, -135, 100, 135);
  for (const k of [0, 1]) {
    const s = k ? 'R' : 'L';
    gauge('noz' + s, 192, (c, W) => dialFace(c, W, { map: nozMap, v0: 0, v1: 100, major: 25, minor: 12.5, labels: [[0, 'C'], [50, '1/2'], [100, 'O']], ls: 0.2 }),
      (c, W) => { const R = W / 2; needle(c, R, nozMap(V.noz[k]), R * 0.86); hub(c, R, 0.1); });
  }
  const tape = (key, lab, v0, v1, ticks, val) => { const it = TR[key]; rect('tape' + key, it.w, it.h, 2400, it.x, it.y, (c, W, H) => {
    c.fillStyle = '#0c0d0e'; c.fillRect(0, 0, W, H); const y = v => H * 0.92 - H * 0.82 * clamp((v - v0) / (v1 - v0), 0, 1);
    txt(c, lab, W / 2, H * 0.04, '#ecebe2', W * 0.22); for (const t of ticks) { c.strokeStyle = '#ecebe2'; c.lineWidth = 2; c.beginPath(); c.moveTo(W * 0.42, y(t)); c.lineTo(W * 0.58, y(t)); c.stroke(); txt(c, String(t >= 1000 ? t / 100 : t), W * 0.5, y(t) - H * 0.018, '#9a988c', W * 0.16); }
    for (const k of [0, 1]) { const yy = y(val(k)), x = k ? W * 0.62 : W * 0.38; c.fillStyle = k ? '#9fd0e8' : '#f2f2ea'; c.beginPath(); c.moveTo(x, yy); c.lineTo(k ? W * 0.96 : W * 0.04, yy - 7); c.lineTo(k ? W * 0.96 : W * 0.04, yy + 7); c.fill(); }
    txt(c, String(Math.round(val(0))) + ' ' + String(Math.round(val(1))), W / 2, H * 0.97, '#f2f2ea', W * 0.17, 'center', MONO); }); };
  tape('RPM', 'RPM', 0, 110, [0, 20, 40, 60, 80, 100], k => V.rpm[k]); tape('TIT', 'TIT', 0, 1300, [0, 400, 800, 1200], k => V.tit[k]); tape('FUEL FLOW', 'FF', 0, 12000, [0, 4000, 8000, 12000], k => V.ff[k]);
  const statDial = (key, size, lab, labels) => gauge(key, size, (c, W) => dialFace(c, W, { map: lin(0, -135, 100, 135), v0: 0, v1: 100, major: 25, minor: 12.5, labels, ls: 0.2 }), (c, W) => { const R = W / 2; txt(c, lab, R, R * 0.62, '#cfcdc0', R * 0.15); needle(c, R, lin(0, -135, 100, 135)(70), R * 0.8); hub(c, R, 0.1); });
  statDial('hyd', 128, 'HYD', [[0, '0'], [50, '1.5'], [100, '3']]); statDial('lox', 128, 'LOX', [[0, '0'], [50, '5'], [100, '10']]); statDial('cabin', 128, 'CABIN', [[0, '0'], [50, '25'], [100, '50']]);
  gauge('ralt', 224, (c, W) => dialFace(c, W, { map: lin(0, -150, 5000, 150), v0: 0, v1: 5000, major: 1000, minor: 500, labels: [[0, '0'], [1000, '1'], [2000, '2'], [3000, '3'], [4000, '4'], [5000, '5']], ls: 0.2 }), (c, W, S) => { const R = W / 2; txt(c, 'RADAR ALT', R, R * 0.62, '#cfcdc0', R * 0.12); needle(c, R, lin(0, -150, 5000, 150)(Math.min(5000, (S.agl || 0) * 3.28)), R * 0.84); hub(c, R, 0.1); });
  const bdhiFace = (c, W) => { const R = W / 2; faceBg(c, W); for (let a = 0; a < 360; a += 10) radial(c, R, a, '#cfcdc0', R * (a % 30 ? 0.86 : 0.8), R * 0.92, 2); [['N', 0], ['E', 90], ['S', 180], ['W', 270]].forEach(([t, a]) => { const [x, y] = P2(R, R * 0.68, a); txt(c, t, x, y, '#f2f2ea', R * 0.14); }); }, bdhiDyn = (c, W, S, G, A) => { const R = W / 2; needle(c, R, S.wpt ? S.wpt.brg * 180 / Math.PI : 0, R * 0.78, '#e8a020', R * 0.05); hub(c, R, 0.1); }; gauge('bdhi', 256, bdhiFace, bdhiDyn);
  gauge('oil', 160, (c, W) => dialFace(c, W, { map: oilMap, v0: 0, v1: 100, major: 25, minor: 12.5, labels: [[0, '0'], [50, '50'], [100, '100']], bands: [[25, 65, '#2db040']], ls: 0.2 }),
    (c, W) => { const R = W / 2; needle(c, R, oilMap(V.oil[0]), R * 0.8, '#f2f2ea', R * 0.08); needle(c, R, oilMap(V.oil[1]), R * 0.62, '#9fd0e8', R * 0.1); hub(c, R, 0.1); txt(c, 'L', R * 0.7, R * 1.4, '#f2f2ea', R * 0.15); txt(c, 'R', R * 1.3, R * 1.4, '#9fd0e8', R * 0.15); });
  // ALR-45 threat azimuth scope (also the RIO's repeat): green CRT, threats by relative bearing, closer = nearer the centre
  const rwrDraw = (c, W, S) => {
    const R = W / 2; c.fillStyle = '#020803'; c.beginPath(); c.arc(R, R, R, 0, TAU); c.fill(); c.strokeStyle = '#1f7a2c'; c.lineWidth = 2;
    for (const r of [0.33, 0.66, 0.95]) { c.beginPath(); c.arc(R, R, R * r, 0, TAU); c.stroke(); }
    for (let a = 0; a < 360; a += 30) radial(c, R, a, '#1f7a2c', R * 0.9, R * 0.97, 2);
    if (!S.power) return;
    for (const t of S.rwr || []) {
      const [x, y] = P2(R, R * clamp(0.25 + 0.7 * t.r, 0.2, 0.92), t.brg * 180 / Math.PI), col = t.launch ? '#ff6a40' : '#7dff8a', blink = !t.launch || (performance.now() % 300) < 180;
      if (!blink) continue; txt(c, t.sym, x, y, col, R * 0.2, 'center', MONO); if (t.lock || t.launch) { c.strokeStyle = col; c.lineWidth = 2; c.beginPath(); c.arc(x, y, R * 0.14, 0, TAU); c.stroke(); }
    }
    c.fillStyle = '#7dff8a'; c.beginPath(); c.moveTo(R, R - 6); c.lineTo(R - 5, R + 5); c.lineTo(R + 5, R + 5); c.fill();
  };
  gauge('rwr', 192, null, rwrDraw);
  // AoA tape: 0 .. 30 units with the on-speed band, a pointer that rides it
  rect('aoa', at('ANGLE OF ATTACK').w, at('ANGLE OF ATTACK').h, 2400, at('ANGLE OF ATTACK').x, at('ANGLE OF ATTACK').y, (c, W, H) => {
    c.fillStyle = '#0c0d0e'; c.fillRect(0, 0, W, H); const y = u => H - 14 - (H - 28) * clamp(u, 0, 30) / 30;
    c.fillStyle = '#2db040'; c.fillRect(W * 0.18, y(17.5), W * 0.2, y(12.5) - y(17.5)); c.fillStyle = '#e8c020'; c.fillRect(W * 0.18, y(30), W * 0.2, y(20) - y(30));
    for (let u = 0; u <= 30; u += 1) { c.strokeStyle = '#ecebe2'; c.lineWidth = u % 5 ? 1 : 2; c.beginPath(); c.moveTo(W * 0.42, y(u)); c.lineTo(W * (u % 5 ? 0.55 : 0.62), y(u)); c.stroke(); if (u % 10 === 0) txt(c, String(u), W * 0.8, y(u), '#ecebe2', W * 0.24); }
    c.fillStyle = '#ff9a20'; const yy = y(V.aoa); c.beginPath(); c.moveTo(W * 0.4, yy); c.lineTo(W * 0.04, yy - 8); c.lineTo(W * 0.04, yy + 8); c.fill();
  });
  // gear position indicator: wheels, UP, or a barber pole in transit; brake / flap advisories under it
  rect('gearInd', 0.08, 0.045, 2000, 0, -0.005, (c, W, H, S, A) => {
    c.fillStyle = '#16181a'; c.fillRect(0, 0, W, H); const dn = A.gear > 0.99, up = A.gear < 0.01;
    [[W * 0.36, 4], [W * 0.04, H * 0.48], [W * 0.68, H * 0.48]].forEach(([x, y], i) => {
      const w = W * 0.28, h = H * 0.44; if (!dn && !up) barber(c, x, y, w, h); else { c.fillStyle = '#050505'; c.fillRect(x, y, w, h); if (dn) { c.strokeStyle = '#f2f2ea'; c.lineWidth = 3; c.beginPath(); c.arc(x + w / 2, y + h / 2, h * 0.32, 0, TAU); c.stroke(); } else txt(c, 'UP', x + w / 2, y + h / 2, '#f2f2ea', h * 0.5); }
      void i;
    });
  }, VL);
  // fuel quantity: feed tapes (L / R) and the totaliser with the BINGO counter
  rect('fuel', at('FUEL QUANTITY').w, at('FUEL QUANTITY').h * 0.62, 2000, at('FUEL QUANTITY').x, at('FUEL QUANTITY').y - 0.02, (c, W, H, S, A) => {
    c.fillStyle = '#0c0d0e'; c.fillRect(0, 0, W, H); const lb = A.fuel * LB, feed = Math.min(lb / 2, 4000) / 4000;
    for (const [x, t] of [[W * 0.08, 'L'], [W * 0.78, 'R']]) { c.strokeStyle = '#ecebe2'; c.lineWidth = 2; c.strokeRect(x, H * 0.12, W * 0.14, H * 0.7); c.fillStyle = '#f2f2ea'; c.fillRect(x + 3, H * 0.12 + H * 0.7 * (1 - feed), W * 0.14 - 6, H * 0.7 * feed); txt(c, t, x + W * 0.07, H * 0.92, '#cfcdc0', H * 0.1); }
    txt(c, 'TOTAL', W * 0.5, H * 0.12, '#cfcdc0', H * 0.1); drum(c, W * 0.3, H * 0.2, W * 0.4, H * 0.24, Math.round(lb / 10) * 10, 5, lb < 2000 ? '#ffb040' : '#f2f2ea');
    txt(c, 'BINGO', W * 0.5, H * 0.58, '#cfcdc0', H * 0.1); drum(c, W * 0.34, H * 0.66, W * 0.32, H * 0.2, S.bingo || 0, 4, '#f2f2ea');
  });

  // ================================================================ CRTs
  const PH_ = { bg: '#020a04', fg: '#7dff8a', dim: '#2f9a44', faint: '#164a22', amb: '#ffd060' };
  const ctext = (c, t, x, y, s, col = PH_.fg, a = 'center') => txt(c, t, x, y, col, s, a, MONO);
  function drawVDI(A, S) {
    const c = vdi.ctx, W = vdi.w, H = vdi.h, cx = W / 2, cy = H * 0.46, ppd = H / 46;   // ~46° tall
    c.fillStyle = PH_.bg; c.fillRect(0, 0, W, H);
    if (!S.power || (S.flicker && Math.random() < 0.4)) { vdi.tex.needsUpdate = true; return; }
    const att = A.attitude(), hd = A.heading();
    c.save(); c.translate(cx, cy); c.rotate(-att.roll);
    const off = deg(att.pitch) * ppd;
    // ground: perspective lines converging on the horizon, scrolling with heading; "furrows" running toward you with speed
    c.save(); c.beginPath(); c.rect(-W, off, 2 * W, 2 * H); c.clip();
    c.fillStyle = 'rgba(30,110,50,0.18)'; c.fillRect(-W, off, 2 * W, 2 * H);
    c.strokeStyle = PH_.dim; c.lineWidth = 1.5;
    const ph = ((deg(hd) % 10) + 10) % 10;
    for (let k = -16; k <= 16; k++) { const a = (k * 10 - ph) * D2R * 0.9; c.beginPath(); c.moveTo(Math.tan(clamp(a, -1.4, 1.4)) * 30, off); c.lineTo(Math.tan(clamp(a, -1.4, 1.4)) * 900, off + 600); c.stroke(); }
    const sp = ((performance.now() / 1000) * A.tas * 0.02) % 1;
    for (let k = 1; k < 12; k++) { const d = (k - sp) ** 2 * 3 + 2, y = off + 600 / d; if (y > off + 1) { c.beginPath(); c.moveTo(-W, y); c.lineTo(W, y); c.stroke(); } }
    c.restore();
    // horizon and pitch lines (every 10°; 5° ticks)
    c.strokeStyle = PH_.fg; c.lineWidth = 3; c.beginPath(); c.moveTo(-W, off); c.lineTo(W, off); c.stroke(); c.lineWidth = 2;
    for (let p = -80; p <= 80; p += 5) if (p) { const y = off - p * ppd; if (Math.abs(y) > H) continue; const w = p % 10 ? W * 0.06 : W * 0.14; c.setLineDash(p < 0 ? [6, 5] : []); c.beginPath(); c.moveTo(-w, y); c.lineTo(w, y); c.stroke(); c.setLineDash([]); if (!(p % 10)) { ctext(c, String(Math.abs(p)), -w - 18, y, 14); ctext(c, String(Math.abs(p)), w + 18, y, 14); } }
    c.restore();
    // fixed aircraft symbol
    c.strokeStyle = PH_.fg; c.lineWidth = 4; c.beginPath(); c.moveTo(cx - 60, cy); c.lineTo(cx - 18, cy); c.lineTo(cx - 9, cy + 9); c.moveTo(cx + 60, cy); c.lineTo(cx + 18, cy); c.lineTo(cx + 9, cy + 9); c.stroke(); c.fillStyle = PH_.fg; c.fillRect(cx - 3, cy - 3, 6, 6);
    // bank pointer
    c.save(); c.translate(cx, cy); c.rotate(-att.roll); c.beginPath(); c.moveTo(0, -H * 0.4); c.lineTo(-7, -H * 0.4 + 12); c.lineTo(7, -H * 0.4 + 12); c.fill(); c.restore();
    for (const a of [-60, -45, -30, -20, -10, 0, 10, 20, 30, 45, 60]) { const r0 = H * 0.42, r1 = H * (a % 30 ? 0.445 : 0.46); c.lineWidth = 2; c.beginPath(); c.moveTo(cx + Math.sin(a * D2R) * r0, cy - Math.cos(a * D2R) * r0); c.lineTo(cx + Math.sin(a * D2R) * r1, cy - Math.cos(a * D2R) * r1); c.stroke(); }
    // approach: ICLS needles
    if (S.carrier && S.carrier.icls && S.mode === 'LDG') { const { gs, loc } = S.carrier.icls; c.setLineDash([5, 5]); c.lineWidth = 2; c.beginPath(); c.moveTo(cx - 80, cy + clamp(gs, -1.5, 1.5) * 40); c.lineTo(cx + 80, cy + clamp(gs, -1.5, 1.5) * 40); c.moveTo(cx - clamp(loc, -3, 3) * 22, cy - 70); c.lineTo(cx - clamp(loc, -3, 3) * 22, cy + 70); c.stroke(); c.setLineDash([]); }
    // heading strip at the bottom, mode at the top
    c.fillStyle = PH_.bg; c.fillRect(0, H - 34, W, 34); const h0 = (deg(hd) + 360) % 360;
    for (let a = Math.ceil((h0 - 20) / 5) * 5; a <= h0 + 20; a += 5) { const x = cx + (a - h0) * 9; c.strokeStyle = PH_.fg; c.lineWidth = 2; c.beginPath(); c.moveTo(x, H - 34); c.lineTo(x, H - (a % 10 ? 28 : 24)); c.stroke(); if (a % 10 === 0) ctext(c, String(((a + 360) % 360) / 10 | 0).padStart(2, '0'), x, H - 13, 14); }
    c.beginPath(); c.moveTo(cx, H - 36); c.lineTo(cx - 6, H - 46); c.lineTo(cx + 6, H - 46); c.fill();
    ctext(c, S.mode, 34, 14, 14, PH_.fg, 'center'); if (S.afcs && S.afcs !== 'OFF') ctext(c, S.afcs, W - 8, 14, 13, PH_.amb, 'right');
    vdi.tex.needsUpdate = true;
  }
  function drawHSD(A, S) {
    const c = hsd.ctx, W = hsd.w, cx = W / 2, cy = W / 2 + 6, R = W * 0.38;
    c.fillStyle = PH_.bg; c.fillRect(0, 0, W, W);
    if (!S.power || (S.flicker && Math.random() < 0.4)) { hsd.tex.needsUpdate = true; return; }
    if (S.hsdMode === 'TID') { drawTIDInto(c, W, A, S, 0.9); ctext(c, 'TID', 8, 14, 13, PH_.fg, 'left'); hsd.tex.needsUpdate = true; return; }
    const hd = A.heading();
    c.strokeStyle = PH_.fg; c.lineWidth = 2; c.beginPath(); c.arc(cx, cy, R, 0, TAU); c.stroke();
    for (let a = 0; a < 360; a += 5) { const t = a * D2R - hd - Math.PI / 2, l = a % 30 === 0 ? 14 : a % 10 === 0 ? 9 : 5; c.beginPath(); c.moveTo(cx + Math.cos(t) * R, cy + Math.sin(t) * R); c.lineTo(cx + Math.cos(t) * (R - l), cy + Math.sin(t) * (R - l)); c.stroke(); if (a % 30 === 0) ctext(c, a === 0 ? 'N' : a === 90 ? 'E' : a === 180 ? 'S' : a === 270 ? 'W' : String(a / 10), cx + Math.cos(t) * (R - 26), cy + Math.sin(t) * (R - 26), 15); }
    c.fillStyle = PH_.fg; c.beginPath(); c.moveTo(cx, cy - 14); c.lineTo(cx - 9, cy + 10); c.lineTo(cx, cy + 5); c.lineTo(cx + 9, cy + 10); c.fill();
    c.beginPath(); c.moveTo(cx, cy - R - 2); c.lineTo(cx - 7, cy - R - 13); c.lineTo(cx + 7, cy - R - 13); c.fill();
    const ptr = (brg, col, w, dashed) => { const t = brg - hd - Math.PI / 2; c.strokeStyle = col; c.lineWidth = w; if (dashed) c.setLineDash([8, 6]); c.beginPath(); c.moveTo(cx - Math.cos(t) * (R - 10), cy - Math.sin(t) * (R - 10)); c.lineTo(cx + Math.cos(t) * (R - 10), cy + Math.sin(t) * (R - 10)); c.stroke(); c.setLineDash([]); c.fillStyle = col; c.beginPath(); const hx = cx + Math.cos(t) * (R - 4), hy = cy + Math.sin(t) * (R - 4); c.moveTo(hx, hy); c.lineTo(hx - Math.cos(t - 0.4) * 16, hy - Math.sin(t - 0.4) * 16); c.lineTo(hx - Math.cos(t + 0.4) * 16, hy - Math.sin(t + 0.4) * 16); c.fill(); };
    if (S.wpt) ptr(S.wpt.brg, PH_.dim, 3, true);
    if (S.carrier) ptr(S.carrier.brg, PH_.fg, 4, false);
    // ground track tick
    const tr = Math.atan2(A.vel.x, -A.vel.z) - hd - Math.PI / 2; if (A.tas > 10) { c.fillStyle = PH_.fg; c.beginPath(); c.arc(cx + Math.cos(tr) * (R - 20), cy + Math.sin(tr) * (R - 20), 4, 0, TAU); c.fill(); }
    ctext(c, String(Math.round((deg(hd) + 360) % 360)).padStart(3, '0'), cx, 16, 16);
    if (S.carrier) { ctext(c, 'TCN  CV', 8, W - 40, 12, PH_.fg, 'left'); ctext(c, `${(S.carrier.dist / 1852).toFixed(1)} NM`, 8, W - 22, 14, PH_.fg, 'left'); }
    if (S.wpt) { ctext(c, S.wpt.name.slice(0, 9), W - 8, W - 40, 12, PH_.dim, 'right'); ctext(c, `${(S.wpt.dist / 1852).toFixed(1)} NM`, W - 8, W - 22, 14, PH_.dim, 'right'); }
    ctext(c, 'NAV', 8, 14, 13, PH_.fg, 'left');
    hsd.tex.needsUpdate = true;
  }
  // TID: ownship at the bottom centre (aircraft stabilised), tracks with velocity leaders, the hooked track's data
  let tidRange = 4000;
  function drawTIDInto(c, W, A, S, k = 1) {
    const cx = W / 2, cy = W * 0.86, Rpx = W * 0.78, hd = A.heading(), rng = S.tidRange || tidRange;
    c.strokeStyle = PH_.faint; c.lineWidth = 2;
    for (const f of [0.25, 0.5, 0.75, 1]) { c.beginPath(); c.arc(cx, cy, Rpx * f, -Math.PI / 2 - 1.15, -Math.PI / 2 + 1.15); c.stroke(); }
    for (const a of [-65, 0, 65]) { const t = a * D2R - Math.PI / 2; c.beginPath(); c.moveTo(cx, cy); c.lineTo(cx + Math.cos(t) * Rpx, cy + Math.sin(t) * Rpx); c.stroke(); }
    for (const t of S.tracks || []) {
      const rel = t.brg - hd, r = t.range / rng; if (r > 1.05) continue;
      const x = cx + Math.sin(rel) * r * Rpx, y = cy - Math.cos(rel) * r * Rpx, col = t.hooked ? PH_.amb : PH_.fg, s = 9 * k;
      c.strokeStyle = col; c.fillStyle = col; c.lineWidth = 2.5;
      if (t.ship) { c.beginPath(); c.moveTo(x - s, y); c.lineTo(x - s * 0.6, y + s * 0.8); c.lineTo(x + s * 0.6, y + s * 0.8); c.lineTo(x + s, y); c.stroke(); }
      else { c.beginPath(); c.moveTo(x - s, y + s * 0.4); c.lineTo(x, y - s * 0.7); c.lineTo(x + s, y + s * 0.4); c.stroke(); }   // hostile: the hat
      if (t.vrel) { c.beginPath(); c.moveTo(x, y); c.lineTo(x + Math.sin(t.vrel.hdg - hd) * t.vrel.spd * 0.18 * k, y - Math.cos(t.vrel.hdg - hd) * t.vrel.spd * 0.18 * k); c.stroke(); }
      ctext(c, String(t.n).padStart(2, '0'), x + 14 * k, y - 10 * k, 11 * k, PH_.dim, 'left');
      if (t.hooked) { c.strokeRect(x - 13 * k, y - 13 * k, 26 * k, 26 * k); if (t.locked) { c.beginPath(); c.arc(x, y, 18 * k, 0, TAU); c.stroke(); } }
    }
    c.fillStyle = PH_.fg; c.beginPath(); c.moveTo(cx, cy - 12); c.lineTo(cx - 8, cy + 8); c.lineTo(cx + 8, cy + 8); c.fill();
    ctext(c, `${(rng / 1852).toFixed(1)} NM`, W - 10, W * 0.06, 12 * k, PH_.dim, 'right');
  }
  function drawTID(A, S) {
    const c = tid.ctx, W = tid.w; c.fillStyle = PH_.bg; c.fillRect(0, 0, W, W);
    if (!S.power || (S.flicker && Math.random() < 0.4)) { tid.tex.needsUpdate = true; return; }
    drawTIDInto(c, W, A, S, 1.3);
    const h = (S.tracks || []).find(t => t.hooked);
    ctext(c, `TWS  ${(S.tracks || []).length} TRK`, W * 0.18, W * 0.1, 18, PH_.fg); ctext(c, S.lock ? 'STT' : 'RWS', W * 0.82, W * 0.16, 18, S.lock ? PH_.amb : PH_.fg);
    if (h) { const b = (deg(h.brg) + 360) % 360; ctext(c, `TRK ${String(h.n).padStart(2, '0')}  ${h.name}`, W / 2, W * 0.2, 18, PH_.amb); ctext(c, `BRG ${String(Math.round(b)).padStart(3, '0')}  RNG ${(h.range / 1852).toFixed(1)}  ALT ${h.alt}`, W / 2, W * 0.26, 16, PH_.fg); }
    ctext(c, `${S.wpn || ''}  ${S.arm ? 'ARM' : 'SAFE'}`, W / 2, W * 0.95, 16, S.arm ? PH_.amb : PH_.fg);
    tid.tex.needsUpdate = true;
  }
  // DDD: pulse-doppler B-scope (range up, azimuth across), raw returns and the STT gate
  function drawDDD(A, S) {
    const c = ddd.ctx, W = ddd.w, H = ddd.h; c.fillStyle = PH_.bg; c.fillRect(0, 0, W, H);
    if (!S.power || (S.flicker && Math.random() < 0.4)) { ddd.tex.needsUpdate = true; return; }
    const l = 30, r = W - 16, t = 14, b = H - 22, rng = S.tidRange || tidRange;
    c.strokeStyle = PH_.faint; c.lineWidth = 1; c.strokeRect(l, t, r - l, b - t);
    for (let i = 1; i < 4; i++) { const y = t + (b - t) * i / 4; c.beginPath(); c.moveTo(l, y); c.lineTo(r, y); c.stroke(); }
    for (let i = 0; i < 60; i++) { c.fillStyle = 'rgba(80,220,110,0.18)'; c.fillRect(l + Math.random() * (r - l), b - Math.random() * (b - t) * 0.25, 3, 2); }   // clutter low
    const sweep = (performance.now() / 1000 * 0.9) % 2, sx = l + (r - l) * (sweep < 1 ? sweep : 2 - sweep);
    c.strokeStyle = PH_.dim; c.beginPath(); c.moveTo(sx, t); c.lineTo(sx, b); c.stroke();
    for (const k of S.tracks || []) {
      const x = l + (r - l) * clamp((deg(k.az) + 65) / 130, 0, 1), y = b - (b - t) * clamp(k.range / rng, 0, 1);
      c.fillStyle = k.hooked ? PH_.amb : PH_.fg; c.fillRect(x - 6, y - 2, 12, 4);
      if (k.locked) { c.strokeStyle = PH_.amb; c.lineWidth = 2; c.strokeRect(x - 12, y - 8, 24, 16); c.beginPath(); c.moveTo(l, y); c.lineTo(l + 12, y); c.moveTo(r - 12, y); c.lineTo(r, y); c.stroke(); }
    }
    ctext(c, S.lock ? 'PD STT' : 'PD SRCH', l, H - 8, 12, PH_.fg, 'left'); ctext(c, `${(rng / 1852).toFixed(1)}`, r, H - 8, 12, PH_.fg, 'right');
    ddd.tex.needsUpdate = true;
  }
  function drawCaut(S) {
    const c = caut.ctx, W = 480, H = 462; c.fillStyle = '#0a0b0c'; c.fillRect(0, 0, W, H); const on = new Set(S.cautions || []);
    CAUTS.forEach((t, i) => { const x = (i % 4) * 120 + 3, y = Math.floor(i / 4) * 66 + 3, l = on.has(t) && S.ess !== false, adv = ADVS.includes(t); c.fillStyle = l ? (adv ? '#40d050' : '#e8a010') : '#1d1f1c'; c.fillRect(x, y, 114, 60); txt(c, t, x + 57, y + 31, l ? '#111' : '#55584f', t.length > 9 ? 15 : 18); });
    caut.tex.needsUpdate = true;
  }

  // ================================================================ the HUD
  const hc = hud.ctx;
  const _pr = [0, 0];
  function projLocal(d) {
    if (d.z > -1e-4) return null;
    const E = TEYE_L[0], t = (HUD.z - E.z) / d.z, x = E.x + d.x * t, y = E.y + d.y * t - HUD.cy;
    _pr[0] = HUD.W / 2 + x / HUD.hw * HUD.W / 2; _pr[1] = HUD.H / 2 - y / HUD.hh * HUD.H / 2; return _pr;
  }
  const projWorldDir = dw => { _v.copy(dw).applyQuaternion(_iq); return projLocal(_v); };
  const projWorldPt = p => { _v.copy(p).sub(_eye).applyQuaternion(_iq); if (_v.z > -0.5) return null; _v.normalize(); return projLocal(_v); };
  const onGlass = p => p && p[0] > 4 && p[0] < HUD.W - 4 && p[1] > 4 && p[1] < HUD.H - 4;
  function drawHUD(A, S) {
    const c = hc, W = HUD.W, H = HUD.H; c.clearRect(0, 0, W, H);
    if (!S.power || (S.flicker && Math.random() < 0.35)) { hud.tex.needsUpdate = true; return; }
    c.save(); c.strokeStyle = GRN; c.fillStyle = GRN; c.lineWidth = 3.2; c.shadowColor = 'rgba(80,255,110,.8)'; c.shadowBlur = 4;
    const line = (x0, y0, x1, y1) => { c.beginPath(); c.moveTo(x0, y0); c.lineTo(x1, y1); c.stroke(); };
    const T = (t, x, y, a = 'center', sz = 17) => { c.font = `bold ${Math.round(sz * 1.65)}px ${MONO}`; c.textAlign = /** @type {CanvasTextAlign} */ (a); c.textBaseline = 'alphabetic'; c.fillText(t, x, y); };
    const mode = S.mode;
    // waterline: the 1980 "W"
    const wl = projLocal(_w.set(0, 0, -1)); if (wl) { const [x, y] = wl; line(x - 16, y, x - 8, y); line(x - 8, y, x - 4, y + 7); line(x - 4, y + 7, x, y); line(x, y, x + 4, y + 7); line(x + 4, y + 7, x + 8, y); line(x + 8, y, x + 16, y); }
    let vv = null; if (A.tas > 8) { const p = projWorldDir(_w.copy(A.vel).normalize()); if (p) vv = [clamp(p[0], 20, W - 20), clamp(p[1], 20, H - 20)]; }
    const fx = vv ? vv[0] : W / 2, fy = vv ? vv[1] : H / 2;
    // pitch ladder: conformal, every 5°, solid above, dashed below (horizon long)
    const hv = A.tas > 8 ? Math.atan2(A.vel.x, -A.vel.z) : A.heading();
    for (let k = -85; k <= 85; k += 5) {
      const e = k * D2R, mk = (dpsi, o) => { const p = projWorldDir(_w.set(Math.sin(hv + dpsi) * Math.cos(e), Math.sin(e), -Math.cos(hv + dpsi) * Math.cos(e))); return p ? (o[0] = p[0], o[1] = p[1], o) : null; };
      const half = k === 0 ? 0.24 : 0.07, gap = k === 0 ? 0.03 : 0.022;
      const a0 = mk(-half, [0, 0]), a1 = mk(-gap, [0, 0]), b0 = mk(gap, [0, 0]), b1 = mk(half, [0, 0]);
      if (!a0 || !a1 || !b0 || !b1) continue; if (Math.max(a0[1], b1[1]) < -40 || Math.min(a0[1], b1[1]) > H + 40) continue;
      c.setLineDash(k < 0 ? [7, 6] : []); line(a0[0], a0[1], a1[0], a1[1]); line(b0[0], b0[1], b1[0], b1[1]); c.setLineDash([]);
      if (k !== 0 && k % 10 === 0) { T(String(Math.abs(k)), a0[0] - 12, a0[1] + 6, 'right', 13); }
    }
    // velocity vector
    c.beginPath(); c.arc(fx, fy, 7, 0, TAU); c.stroke(); line(fx - 7, fy, fx - 20, fy); line(fx + 7, fy, fx + 20, fy); line(fx, fy - 7, fx, fy - 14);
    // heading scale
    { const hd = (deg(A.heading()) + 360) % 360, cx = W / 2, y = 30; for (let a = Math.ceil((hd - 14) / 5) * 5; a <= hd + 14; a += 5) { const x = cx + (a - hd) * 11; line(x, y, x, y + (a % 10 ? 6 : 11)); if (a % 10 === 0) T(String(((a + 360) % 360) / 10 | 0).padStart(2, '0'), x, y - 4, 'center', 13); } line(cx, y + 14, cx - 5, y + 21); line(cx, y + 14, cx + 5, y + 21); }
    // airspeed (left) and altitude (right) as numbers; Mach and g under the speed
    T(String(Math.round(A.eas * KT)), 72, H / 2 - 22, 'center', 19); c.strokeRect(26, H / 2 - 54, 92, 42);
    const ftv = A.pos.y * FT; T(String(Math.round(ftv / 10) * 10), W - 76, H / 2 - 22, 'center', 19); c.strokeRect(W - 132, H / 2 - 54, 112, 42);
    if (S.agl < 300) T(`${Math.round(S.agl * FT / 10) * 10} R`, W - 76, H / 2 + 14, 'center', 14);
    T(`${A.mach.toFixed(2)}`, 72, H / 2 + 14, 'center', 14);
    if (mode === 'A/A' || A.nz > 3) T(`${A.nz.toFixed(1)}G`, 72, H / 2 + 42, 'center', 14);
    T(mode, 50, H - 18, 'center', 13);
    // landing: AoA "E" bracket against the velocity vector (on speed = VV centred in it), ICLS needles
    if (mode === 'LDG' || (mode === 'T.O.' && !A.onGround && A.gear > 0.5)) {
      const bx = fx - 34, u = units(A.alpha), by = fy - (u - 15) * 4;
      line(bx, by - 20, bx, by + 20); line(bx, by - 20, bx + 7, by - 20); line(bx, by + 20, bx + 7, by + 20); line(bx, by, bx + 7, by);
      if (S.carrier && S.carrier.icls) { const { gs, loc } = S.carrier.icls, cx = W / 2, cy = H / 2 + 10; c.setLineDash([3, 4]); line(cx - 70, cy + clamp(gs, -1.5, 1.5) * 50, cx + 70, cy + clamp(gs, -1.5, 1.5) * 50); line(cx - clamp(loc, -3, 3) * 25, cy - 70, cx - clamp(loc, -3, 3) * 25, cy + 70); c.setLineDash([]); }
    }
    if (S.carrier) { const p = projWorldPt(S.carrier.pos); if (onGlass(p)) { c.strokeRect(p[0] - 9, p[1] - 3, 18, 6); line(p[0] + 3, p[1] - 3, p[0] + 3, p[1] - 9); } }
    // weapons
    if (mode === 'A/A') {
      const w = S.wpn;
      if (w === 'SW' && S.seeker) { const p = projWorldDir(S.seeker.dir); if (p) { c.beginPath(); c.arc(p[0], p[1], S.seeker.locked ? 13 : 34, 0, TAU); c.stroke(); } }
      if ((w === 'SP' || w === 'PH') && S.tgt) {   // ASE circle (allowable steering error), steering dot toward the target
        const p = projWorldPt(S.tgt.pos), cx = W / 2, cy = H / 2; c.beginPath(); c.arc(cx, cy, 60, 0, TAU); c.stroke();
        if (p) { const dx = clamp(p[0] - cx, -80, 80), dy = clamp(p[1] - cy, -80, 80); c.beginPath(); c.arc(cx + dx * 0.75, cy + dy * 0.75, 4, 0, TAU); c.fill(); }
      }
      T(`${w}  ${S.count || 0}`, W / 2, H - 18, 'center', 14);
    } else if (mode === 'A/G') { T('GUN  A/G', W / 2, H - 18, 'center', 14); }
    if (S.tgt) {   // target diamond on the radar track, range, the IN RANGE cue
      const p = projWorldPt(S.tgt.pos);
      if (onGlass(p)) { c.beginPath(); c.moveTo(p[0], p[1] - 14); c.lineTo(p[0] + 14, p[1]); c.lineTo(p[0], p[1] + 14); c.lineTo(p[0] - 14, p[1]); c.closePath(); c.stroke(); if (S.tgt.lock) { c.beginPath(); c.arc(p[0], p[1], 20, 0, TAU); c.stroke(); } }
      T(`${(S.tgt.range / 1852).toFixed(1)}`, W - 64, H / 2 + 46, 'center', 14);
      if (S.tgt.shoot && (performance.now() % 600) < 400) T('SHOOT', W / 2, H - 46, 'center', 20);
    }
    if (S.pipper) { const p = projWorldPt(S.pipper); if (onGlass(p)) { c.beginPath(); c.arc(p[0], p[1], 22, 0, TAU); c.stroke(); c.fillRect(p[0] - 2, p[1] - 2, 4, 4); if (S.tgt) { const fr = clamp(S.tgt.range / 1200, 0, 1); c.lineWidth = 4; c.beginPath(); c.arc(p[0], p[1], 26, -Math.PI / 2, -Math.PI / 2 + fr * TAU); c.stroke(); c.lineWidth = 2.4; } } }
    // cues
    if (A.cat) T(A.cat.state === 'hold' ? 'CAT  -  MIL TO LAUNCH' : 'CAT', W / 2, H - 70, 'center', 14);
    if (A.wire) T(`WIRE ${A.trapWire}`, W / 2, H - 70, 'center', 17);
    if (S.stallCue) { if ((performance.now() % 500) < 330) T(S.stallCue, W / 2, H / 2 + 74, 'center', 17); }
    if (S.afcs && S.afcs !== 'OFF') T(S.afcs, W - 62, H - 18, 'center', 13);
    c.restore(); hud.tex.needsUpdate = true;
  }

  // ================================================================ per frame
  let t = 0, slot = 0, mcFlash = 0, seatNow = 0, lastS = null, lastA = null;
  function stateOf(id, S, A) {
    const ss = S.ss, k = id.endsWith('R') ? 1 : 0, onOff = v => v ? 'ON' : 'OFF';
    if (ss && (id === 'genL' || id === 'genR')) return `${ss.gen[k] ? 'NORM' : 'OFF'}${ss.gens[k] ? '  -  ON LINE' : ''}`;
    if (ss && (id === 'crankL' || id === 'crankR')) return `${ss.crank}${ss.cranking && ss.cranking[k] ? '  -  ' + ss.cranking[k] + ' AIR' : ''}`;
    if (ss && (id === 'thrL' || id === 'thrR')) return `${ss.thrOff[k] ? 'OFF' : 'IDLE'}  -  RPM ${Math.round(A.eng[k].n * 100)}%`;
    if (id === 'sasP' || id === 'sasR' || id === 'sasY') return onOff((S.sasCh || [])['PRY'.indexOf(id[3])]);
    const sw0 = S.sweep || {};
    switch (id) {
      case 'afcs': return S.afcs && S.afcs !== 'OFF' ? 'ENGAGED' : 'OFF';
      case 'alt': return S.afcs === 'ALT' ? 'ALT HOLD' : 'OFF';
      case 'dump': return onOff(S.dump); case 'lights': return onOff(S.lights); case 'arm': return S.arm ? 'ARM' : 'SAFE';
      case 'canopy': return A.canopyCmd ? 'OPEN' : 'CLOSED'; case 'pbrake': return S.pbrake ? 'SET' : 'OFF';
      case 'gear': return A.gearCmd ? 'DOWN' : 'UP'; case 'hook': return A.hookCmd ? 'DOWN' : 'UP'; case 'flaps': return A.flapSel ? 'DN' : 'UP';
      case 'emer': case 'emerFwd': case 'emerAft': return `${sw0.mode || 'AUTO'}  ${Math.round(sw0.mode === 'EMER' || sw0.mode === 'OVER' ? sw0.handle : A.sweep)}°`;
      case 'sweepFwd': case 'sweepAft': case 'sweepAuto': return `${sw0.mode || 'AUTO'}  ${Math.round(A.sweep)}°`;
      case 'wpn': case 'rio:wpn': return S.wpn; case 'hsdmode': return S.hsdMode; case 'rio:stt': return S.lock ? 'STT' : 'TWS';
      case 'fireL': case 'fireR': return S.fire && S.fire[k] ? 'FIRE' : '';
    }
    if (id.startsWith('hud:')) return S.mode === id.slice(4) ? 'SELECTED' : '';
    return '';
  }
  const ease = (o, k, v, r) => { o[k] += (v - o[k]) * r; };
  const C = {
    group: g, TEYE, MODES,
    get hitBoxes() { return seatNow ? hitsR : hitsP; },
    // the hint line's text for the control under the cursor: its placard plus where it is now ("[NORM]", "[OFF]" ...)
    labelOf(id) { const h = [...hitsP, ...hitsR].find(o => o.userData.sw === id), st = lastS && lastA ? stateOf(id, lastS, lastA) : ''; return (h ? h.userData.label : id) + (st ? `  [${st}]` : ''); },
    press(id) { if (id === 'mc') mcFlash = 0.2; if (id === 'rio:rng+') tidRange = Math.min(16000, tidRange * 2); if (id === 'rio:rng-') tidRange = Math.max(1000, tidRange / 2); },
    get tidRange() { return tidRange; }, set tidRange(v) { tidRange = v; },
    // A = the airframe sim, ctl = pilot inputs { pitch, roll, yaw, throttle:[l,r], brakeL, brakeR }, S = everything else (tomcatplay.js)
    update(A, ctl, dt, S) {
      t += dt; seatNow = S.seat || 0; lastS = S; lastA = A;
      const E = TEYE[0]; _eye.copy(E).applyQuaternion(A.q).add(A.pos); _iq.copy(A.q).invert();
      pilotFig.visible = seatNow === 1; rioFig.visible = seatNow === 0;
      if (seatNow === 0) {   // the RIO's head: mostly down on the TID, a look out to either side now and then, braced under g
        const ph = t % 14, look = ph < 6 ? 0 : ph < 8 ? Math.sin((ph - 6) / 2 * Math.PI) * 0.9 : ph < 10 ? 0 : ph < 12 ? -Math.sin((ph - 10) / 2 * Math.PI) * 0.8 : 0;
        if (FIG) {   // (ngc/qa-sweep) the shared person: the baked head pose nearest the pivot's angle (down on the TID, or the look out)
          if (!rioPoses.length) buildRioPoses();
          const want = look ? rioPoses.reduce((b, p) => !p.down && Math.abs(p.yaw - look) < Math.abs(b.yaw - look) ? p : b, rioPoses[1]) : rioPoses[0];
          for (const p of rioPoses) p.mesh.visible = p === want;
        } else rioHead.rotation.set(look ? 0.08 : -0.32 + clamp((A.nz - 1) * 0.04, 0, 0.25), look, 0, 'YXZ');
      }
      // moving parts
      stickP.rotation.set((ctl.pitch || 0) * 0.26, 0, -(ctl.roll || 0) * 0.26);
      const ss = S.ss || { thrOff: [false, false], crank: 'OFF', gen: [true, true] };
      thr.forEach((o, i) => { const v = clamp(ctl.throttle ? ctl.throttle[i] : 0, 0, 1); o.position.y = ss.thrOff[i] ? -0.138 : -0.11 + 0.24 * v; });
      pedals[0].p.position.z = -6.35 + (ctl.yaw || 0) * 0.07; pedals[1].p.position.z = -6.35 - (ctl.yaw || 0) * 0.07;
      pedals[0].pl.rotation.x = -0.35 - (ctl.brakeL || 0) * 0.25; pedals[1].pl.rotation.x = -0.35 - (ctl.brakeR || 0) * 0.25;
      if (S.shaker > 0.05) { const k = S.shaker * 0.004; pedals[0].p.position.x = -0.17 + (Math.random() - 0.5) * k; pedals[1].p.position.x = 0.17 + (Math.random() - 0.5) * k; }
      canopyG.rotation.x = A.canopy * TCAT.CANOPY_OPEN;
      gearH.rotation.x = A.gearCmd ? 0.0 : 0.5; gearH.position.y = A.gearCmd ? -0.19 : -0.15; hookH.position.y = A.hookCmd ? -0.19 : -0.15;
      flapH.rotation.x = A.flapSel ? -0.6 : 0.3;
      const sw0 = S.sweep || {}; ehGuard.rotation.x = sw0.mode === 'EMER' || sw0.mode === 'OVER' ? -1.4 : 0; ehLever.position.z = -0.15 + 0.3 * clamp(((sw0.handle ?? 20) - 20) / 55, 0, 1);
      sweepSw.position.y = sw0.thumb ? sw0.thumb * 0.006 : 0;
      const flip = (id, on) => { if (sw[id]) sw[id].rotation.x = on ? -0.5 : 0.5; }, sc = S.sasCh || [S.sas, S.sas, S.sas];
      flip('arm', S.arm); flip('sasP', sc[0]); flip('sasR', sc[1]); flip('sasY', sc[2]); flip('afcs', S.afcs && S.afcs !== 'OFF'); flip('alt', S.afcs === 'ALT');
      flip('genL', ss.gen[0]); flip('genR', ss.gen[1]); flip('dump', S.dump);
      crankSw.rotation.y = ss.crank === 'L' ? -0.5 : ss.crank === 'R' ? 0.5 : 0;
      flip('lights', S.lights); flip('rio:cmd', S.cmdSel !== 'RIO');
      canH.position.z = A.canopyCmd ? 0.025 : 0; pbH.position.z = S.pbrake ? 0.022 : 0;
      for (const m of MODES) modeB[m].position.z = 0.006 - (S.mode === m ? 0.005 : 0);
      void hsdB; void jettB;
      // (ngc/look-sams) the RIO's CHAFF / FLARE dispense panel (NATOPS fig. 1-4 item 36, right console): the counters
      if (S.cm && cmWin) { const k = S.cm.flare + ':' + S.cm.chaff; if (k !== cmKey) { cmKey = k; const x = rcon[1].ctx; x.fillStyle = '#050505'; x.fillRect(cmWin.x, cmWin.y, cmWin.w, cmWin.h); x.fillStyle = '#ffb040'; x.font = `bold ${cmWin.h * 0.7}px ${MONO}`; x.textAlign = 'center'; x.textBaseline = 'middle'; x.fillText(`F ${String(S.cm.flare).padStart(2, '0')}   C ${String(S.cm.chaff).padStart(2, '0')}`, cmWin.x + cmWin.w / 2, cmWin.y + cmWin.h / 2); rcon[1].tex.needsUpdate = true; } }
      // lamps
      const blink = (performance.now() % 500) < 260, u = units(A.alpha), pa = A.gear > 0.5 && !A.onGround;
      setLamp(idx.hi, pa && u > 16.5); setLamp(idx.on, pa && u >= 13.5 && u <= 16.5); setLamp(idx.lo, pa && u < 13.5);
      mcFlash -= dt;
      setLamp(L.mc, (S.masterCaution && blink) || mcFlash > 0); setLamp(L.wheels, S.wheels && blink); setLamp(L.altlo, S.altLow); setLamp(L.launch, S.rwrLaunch && blink);
      setLamp(L.acm, S.arm); setLamp(L.sweep, (S.cautions || []).includes('WING SWEEP') || sw0.mode === 'EMER'); setLamp(L.hook, A.hook > 0.01 && A.hook < 0.99 || (A.hookCmd && !A.wire && A.onGround));
      setLamp(L.fireL, S.fire && S.fire[0] && blink); setLamp(L.fireR, S.fire && S.fire[1] && blink);
      setLamp(rLamps.mc, (S.masterCaution && blink) || mcFlash > 0); setLamp(rLamps.launch, S.rwrLaunch && blink);
      setLamp(rLamps.ph, S.wpn === 'PH'); setLamp(rLamps.sp, S.wpn === 'SP'); setLamp(rLamps.sw, S.wpn === 'SW'); setLamp(rLamps.stt, S.lock); setLamp(rLamps.tws, !S.lock && S.power); setLamp(rLamps.rws, !S.lock && S.power); setLamp(rLamps.pd, S.power); setLamp(rLamps.pulse, false); setLamp(rLamps.acm, S.arm && S.power);
      gearRed.material.color.setHex(A.gear > 0.01 && A.gear < 0.99 && S.ess !== false ? 0xff2010 : 0x300808);
      if (S.ess === false) for (const o of allLamps) setLamp(o, false);   // no essential bus: every light in the cockpit dark
      // hover marker
      hov.visible = false;
      if (S.hover) { const h = C.hitBoxes.find(o => o.userData.sw === S.hover); if (h) { h.updateWorldMatrix(true, false); g.updateWorldMatrix(true, false); hov.visible = true; h.geometry.computeBoundingBox(); const bb = h.geometry.boundingBox; hov.matrix.copy(g.matrixWorld).invert().multiply(h.matrixWorld).multiply(new THREE.Matrix4().makeScale(bb.max.x - bb.min.x, bb.max.y - bb.min.y, bb.max.z - bb.min.z)); } }
      // needles: damped toward the sim
      const r = Math.min(1, dt * 8), att = A.attitude();
      ease(V, 'ias', A.eas * KT, r); ease(V, 'mach', A.mach, r); ease(V, 'alt', A.pos.y * FT, r); ease(V, 'vsi', A.vel.y * FT * 60, Math.min(1, dt * 3)); ease(V, 'g', A.nz, r); ease(V, 'aoa', units(A.alpha), r);
      ease(V, 'sweep', A.sweep, r); ease(V, 'cmd', sw0.cmd ?? A.sweep, r); V.p = att.pitch; V.r = att.roll; ease(V, 'flap', A.surf.flap, r); ease(V, 'slat', A.surf.lef, r);
      for (let k = 0; k < 2; k++) { const e = A.eng[k]; V.rpm[k] += (e.n * 100 - V.rpm[k]) * r; V.tit[k] += (e.egt * 1.25 - V.tit[k]) * r; V.ff[k] += (e.ff * 7937 - V.ff[k]) * r; V.noz[k] += ((e.ab > 0.01 ? 0.5 + 0.5 * e.ab : clamp((e.nozzle - 0.3) / 0.7, 0, 1) * 0.5) * 100 - V.noz[k]) * r; V.oil[k] += (e.oil - V.oil[k]) * r; }
      // displays: the seat you're in every frame / round robin; the other seat slowly
      if (seatNow === 0) {
        drawHUD(A, S); if ((slot & 1) === 0) drawVDI(A, S); else drawHSD(A, S);
      } else { if ((slot & 1) === 0) drawTID(A, S); else drawDDD(A, S); }
      slot = (slot + 1) % 8;
      for (let i = slot % 4; i < gauges.length; i += 4) { const G = gauges[i]; if (G.seat !== seatNow && slot > 3) continue; const cx = G.ctx; cx.clearRect(0, 0, G.W, G.W); if (G.bg) cx.drawImage(G.bg, 0, 0); G.dyn(cx, G.W, S, G); G.tex.needsUpdate = true; }
      if (slot % 4 === 1) for (const R of rects) { R.dyn(R.ctx, R.w, R.h, S, A); R.tex.needsUpdate = true; }
      if (slot % 4 === 3) drawCaut(S);
    },
  };
  // the RIO's instruments (seat 1) on the traced panel: airspeed / Mach (14), altimeter (13), standby attitude (16),
  // clock (23), BDHI (26); the ALR-45 azimuth scope repeated on the ECM display (28)
  gauge('rasi', 192, (c, W) => { const R = W / 2; faceBg(c, W); for (let v = 0; v <= 850; v += 50) radial(c, R, asiMap(v), '#ecebe2', R * 0.76, R * 0.93, R * 0.035); for (const v of [100, 200, 300, 400, 600, 800]) { const [x, y] = P2(R, R * 0.58, asiMap(v)); txt(c, String(v / 10), x, y, '#ecebe2', R * 0.16); } txt(c, 'KNOTS', R, R * 1.36, '#cfcdc0', R * 0.1); }, (c, W) => { const R = W / 2; needle(c, R, asiMap(V.ias), R * 0.86); hub(c, R, 0.1); }, RP, RGL);
  gauge('ralt', 192, (c, W) => dialFace(c, W, { map: lin(0, 0, 1000, 360), v0: 0, v1: 980, major: 100, minor: 20, labels: [0, 2, 4, 6, 8].map(k => [k * 100, String(k)]), lr: 0.6 }), (c, W) => { const R = W / 2; drum(c, R * 0.5, R * 0.72, R * 1.0, R * 0.28, Math.floor(Math.max(0, V.alt) / 100), 3); needle(c, R, (Math.max(0, V.alt) % 1000) / 1000 * 360, R * 0.86); hub(c, R, 0.1); }, RP, RGL);
  gauge('radi', 192, null, adiDyn, RP, RGL);
  gauge('rclk', 128, (c, W) => dialFace(c, W, { map: lin(0, 0, 60, 360), v0: 0, v1: 59, major: 5, minor: 5, labels: [[0, '12'], [30, '6']], ls: 0.24 }), (c, W) => { const R = W / 2, d = new Date(); needle(c, R, (d.getHours() % 12 + d.getMinutes() / 60) * 30, R * 0.5, '#f2f2ea', R * 0.1); needle(c, R, d.getMinutes() * 6, R * 0.8, '#f2f2ea', R * 0.07); hub(c, R, 0.1); }, RP, RGL);
  gauge('rbdhi', 192, bdhiFace, bdhiDyn, RP, RGL);
  gauge('rrwr', 224, null, rwrDraw, VRr, RGL);
  void pilotSeatFig; void cmdSel;
  return C;
}
